//! `source` in one pass, as Soar does it (`CommandLineInterface::Source` over the
//! tokenizer's commands): each command of the file acts on the agent where it stands. A rule
//! is parsed, ordered and added to the Rete, and its mark printed, before the next is read.

use super::source::*;
use super::{Agent, PmRule, RuleText};
use crate::loader;
use crate::parse;
use crate::syntax::Production;

/// The commands of a source text one at a time, with the line each starts on: each starts on
/// a line at brace depth 0 and runs until the braces close; comment and blank lines are
/// skipped.
struct Commands<'a> {
    text: &'a str,
    at: usize,
    line: usize,
}

impl<'a> Iterator for Commands<'a> {
    type Item = (usize, &'a str);
    fn next(&mut self) -> Option<(usize, &'a str)> {
        let mut start: Option<(usize, usize)> = None;
        let mut depth: i64 = 0;
        let mut end = self.at;
        while self.at <= self.text.len() {
            let rest = &self.text[self.at..];
            let l = &rest[..rest.find('\n').unwrap_or(rest.len())];
            self.at += l.len() + 1;
            self.line += 1;
            if start.is_none() {
                let t = l.trim_start();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                start = Some((self.line, self.at - l.len() - 1));
            }
            end = self.at - 1;
            depth += loader::brace_delta(l);
            if depth <= 0 {
                break;
            }
        }
        start.map(|(n, s)| (n, &self.text[s..end]))
    }
}

impl Agent {
    /// Source `file` with all it sources. Returns false when an error stopped it.
    pub(crate) fn load_one_pass(&mut self, file: &str, out: &mut String, tot: &mut SrcCounts) -> Result<bool, String> {
        if self.fresh && self.pm.is_empty() {
            // (the agent as its `--settings` commands leave it)
            let b = crate::session::build_with("", &self.settings, &self.db, Some(vec![]))?;
            self.ord = b.st;
            let st = self.ord.clone();
            self.configure_kernel(&st);
        }
        self.fresh = false;
        let ahead = self.src_ahead(file, 0);
        if !ahead.is_empty() {
            self.rete_from_src(&ahead);
            if self.ma_first {
                self.ord.multi = crate::config::multi_attributes_by_prod(&ahead, &self.ord.multi).1;
            }
        }
        let dir = loader::path_parent(file).unwrap_or_else(|| ".".into());
        self.source_one(file, &mut (dir, vec![]), out, tot, 0)
    }

    /// The commands of `path` and the files it sources that apply to all the rules sourced
    /// with them (`multi-attributes` with `--whole-file` on, `rete value-joins on`), a line
    /// each.
    fn src_ahead(&mut self, path: &str, depth: usize) -> String {
        let mut o = String::new();
        let Ok(text) = loader::read_source(path) else { return o };
        // (most files have no line that starts with one of them)
        let one = |l: &str| ["multi-attributes", "production", "rete", "source"].iter().any(|k| l.starts_with(k));
        if depth > 64 || !text.split('\n').any(|l| one(l.trim_ascii_start())) {
            return o;
        }
        let mut dirs = (loader::path_parent(path).unwrap_or_else(|| ".".into()), vec![]);
        for (_, c) in (Commands { text: &text, at: 0, line: 0 }) {
            match first_word(c) {
                "multi-attributes" | "production" | "rete" => {
                    o.push_str(c);
                    o.push('\n');
                }
                "source" => {
                    if let Ok(f) = source_line_file(c) {
                        o.push_str(&self.src_ahead(&loader::path_join(&dirs.0, &f), depth + 1));
                    }
                }
                "pushd" | "popd" | "cd" => {
                    let _ = dir_cmd(&mut dirs, c);
                }
                _ => {}
            }
        }
        o
    }

    /// The file and line of a command that failed.
    fn src_fail(path: &str, line: usize, out: &mut String) {
        out.push_str(&format!("\t{}:{}\n\n", full_path(path), line));
    }

    fn src_error(path: &str, line: usize, e: &str, out: &mut String) {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(e);
        // (Soar's message for an unknown command has no newline of its own)
        if !e.starts_with("No such command") && !e.ends_with('\n') {
            out.push('\n');
        }
        Self::src_fail(path, line, out);
    }

    fn source_one(&mut self, path: &str, dirs: &mut (String, Vec<String>), out: &mut String, tot: &mut SrcCounts, depth: usize) -> Result<bool, String> {
        if depth > 64 {
            return Err(format!("source nested too deeply at {}", path));
        }
        let Ok(text) = loader::read_source(path) else {
            out.push_str(&format!("Failed to open file for reading: {}\n", path));
            return Ok(false);
        };
        self.src_verbose_start(path, out);
        let saved_dir = dirs.0.clone();
        dirs.0 = loader::path_parent(path).unwrap_or_else(|| dirs.0.clone());
        let mut ok = true;
        let mut file = 0;
        let mut last = "";
        for (line, c) in (Commands { text: &text, at: 0, line: 0 }) {
            let w = first_word(c);
            if (last == "sp" && w != "sp") || (last == "gp" && w != "gp") {
                out.push_str(" \n");
            }
            match w {
                "sp" | "gp" => {
                    if file == 0 {
                        file = self.src_file_index(path);
                    }
                    if !self.src_rules(c, w == "gp", file, out) {
                        out.push_str("Production addition failed.\n");
                        Self::src_fail(path, line, out);
                        ok = false;
                    }
                }
                "source" => match source_line_file(c) {
                    Ok(written) => {
                        let f = loader::path_join(&dirs.0, &written);
                        // (`DoSource` fails with the path as written; `Source` adds the line)
                        if !std::path::Path::new(&f).is_file() {
                            Self::src_error(path, line, &format!("Failed to open file for reading: {}", written), out);
                            ok = false;
                        } else {
                            ok = self.source_one(&f, dirs, out, tot, depth + 1)?;
                            if !ok {
                                Self::src_fail(path, line, out);
                            }
                        }
                    }
                    Err(e) => {
                        Self::src_error(path, line, &e, out);
                        ok = false;
                    }
                },
                "pushd" | "popd" | "cd" => {
                    if let Err(e) = dir_cmd(dirs, c) {
                        Self::src_error(path, line, &e, out);
                        ok = false;
                    }
                }
                _ => {
                    ok = self.src_command(path, line, c, out);
                }
            }
            if !ok {
                break;
            }
            last = w;
        }
        // (one count for the whole `source`, cleared as each file ends: a file's newline also
        // covers the rules its parent added before sourcing it)
        self.src_file_summary(path, out, tot);
        Self::src_file_end(out, &mut self.src_pending);
        dirs.0 = saved_dir;
        Ok(ok)
    }

    /// A command of a sourced file other than rules, `source` and the directory commands.
    fn src_command(&mut self, path: &str, line: usize, c: &str, out: &mut String) -> bool {
        // (`init-soar` puts back the result so far with `str()`, so its message and what
        // follows overwrite that result from the start: Soar 9.6.6's
        // `CommandLineInterface::DoSoar`)
        if self.src_is_init(c) {
            let old = src_overwrite(std::mem::take(out), self.src_over.take());
            self.src_over = Some(old);
        }
        // (words of settings count as constants made here, as the specification has it)
        crate::config::text_constants(c, &mut |y| self.ord.note_constants(std::slice::from_ref(&y)));
        let excise = matches!(first_word(c), "excise" | "production");
        let before: Vec<String> = if excise { self.pm.iter().map(|q| q.name.clone()).collect() } else { vec![] };
        let r = self.src_replay(c).map_err(|e| {
            // (`SetError` with a message that ends its own line, then `Source`'s newline)
            if first_word(c) == "smem" && e.ends_with('\n') { e + "\n" } else { e }
        });
        if excise && before.len() > self.pm.len() {
            // (the excise callback counts each rule for the summary)
            let left: std::collections::HashSet<&str> = self.pm.iter().map(|q| q.name.as_str()).collect();
            self.src_since.excised.extend(before.into_iter().filter(|n| !left.contains(n.as_str())));
        }
        match r {
            Ok(m) => {
                out.push_str(&m);
                true
            }
            Err(e) => {
                Self::src_error(path, line, &e, out);
                false
            }
        }
    }

    /// The rules of an `sp` or `gp` command. Returns false when one could not be added (its
    /// messages are in `out`).
    pub(super) fn src_rules(&mut self, c: &str, gp: bool, file: u32, out: &mut String) -> bool {
        fn each(a: &mut Agent, t: &str, file: u32, out: &mut String) -> bool {
            let mut ok = true;
            parse::sp_blocks_each(t.as_bytes(), &mut |b: Vec<u8>| {
                ok = a.src_rule(b.trim_ascii_start(), None, file, out);
                ok
            });
            ok
        }
        if !gp {
            return each(self, c, file, out);
        }
        let mut go = true;
        let r = parse::expand_gp_with(c, &mut |x| {
            let (true, parse::GpOut::Gen(t, gp, k)) = (go, x) else { return };
            // (nearly always one block, which production memory can make again)
            let (b, end) = parse::brace_scan(t.as_bytes(), 4);
            go = if end + 1 == t.len() {
                self.src_rule(b.trim_ascii_start(), Some(RuleText::Gp(gp.clone(), k as u32)), file, out)
            } else {
                each(self, t, file, out)
            };
        });
        if let Err(e) = r {
            let name = c.split('{').nth(1).and_then(|r| r.split_whitespace().next()).unwrap_or("").to_string();
            out.push_str(&soar_parse_error(&e));
            out.push_str(&format!("(Ignoring production {})\n\n", name));
            return false;
        }
        go
    }

    /// One rule's block (`text`: what production memory keeps of it if not the block's text).
    fn src_rule(&mut self, raw: &[u8], text: Option<RuleText>, file: u32, out: &mut String) -> bool {
        let syms = &mut self.src_syms;
        let ord = &mut self.ord;
        let (name, r) = parse::parse_rule_block(raw, text.is_none(), &mut |t| {
            // (each name is one shared text while a file loads)
            if let parse::Tok::Sym(x) = t {
                if !syms.insert(x.as_str().as_ptr() as usize) {
                    return;
                }
            }
            crate::config::tok_const(t, &mut |y| ord.note_constants(std::slice::from_ref(&y)));
        });
        match r {
            Ok(mut p) => {
                let text = text.or_else(|| p.src.0.take().map(|t| RuleText::Sp(crate::kernel::rccodec::press_text(&t))));
                if let Some(d) = self.add_rule_live(p, text, file, out) {
                    out.push_str(&format!("\nIgnoring {} because it is a duplicate of {} ", name, d));
                    self.src_since.ignored += 1;
                    self.src_pending += 1;
                } else {
                    out.push('*');
                    self.src_since.sourced += 1;
                    self.src_pending += 1;
                }
                true
            }
            Err(e) => {
                // (the old production of the name is excised before the new one fails)
                if self.pm_remove(&name) {
                    out.push('#');
                    self.src_since.excised.push(name.clone());
                }
                let e = e.split(": ").skip(1).collect::<Vec<_>>().join(": ");
                out.push_str(&soar_parse_error(&e));
                // (a name the lexer does not read as a symbol has no rule to ignore)
                if e != parse::BAD_NAME {
                    out.push_str(&format!("(Ignoring production {})\n\n", name));
                }
                false
            }
        }
    }

    /// Excise the rule of a name, if there is one.
    fn pm_remove(&mut self, name: &str) -> bool {
        let Some(i) = self.kprod(name) else { return false };
        self.k.excise_production(i);
        if let Some(k) = self.pm.iter().position(|q| q.name == name) {
            self.pm.remove(k);
        }
        self.prod_loaded(name, false);
        true
    }

    /// Add a parsed rule to the agent: its warnings, `#` when it replaces one of its name
    /// (`make_production`, `add_production_to_rete`). Returns the name of the rule it
    /// duplicates, when it does (it is not added).
    fn add_rule_live(&mut self, mut p: Production, text: Option<RuleText>, file: u32, out: &mut String) -> Option<String> {
        parse::with_prod_meta(&p.name, |m| {
            for w in &m.warnings {
                out.push_str(w);
            }
        });
        if self.output_params.warnings {
            super::connect_warnings(&p, out);
        }
        if self.pm_remove(&p.name) {
            out.push('#');
            self.src_since.excised.push(p.name.clone());
        }
        self.prod_loaded(&p.name, true);
        let conds = if text.is_some() { std::mem::take(&mut p.conds) } else { p.conds.clone() };
        if let Err(d) = self.kadd_checked(&p, conds) {
            self.prod_loaded(&p.name, false);
            return Some(d);
        }
        let mut q = PmRule::new(p, text);
        q.file = file;
        crate::kernel::list::room(&mut self.pm);
        self.pm.push(q);
        None
    }
}
