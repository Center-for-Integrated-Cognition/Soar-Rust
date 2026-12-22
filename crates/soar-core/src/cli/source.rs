//! What `source` prints (Soar 9.6.6 `CommandLineInterface::DoSource` and the tokenizer): a
//! `*` for each production added (`#` first when it replaces one of the same name), the
//! parser's and reorderer's warnings, the messages of the file's other commands in order,
//! `echo " "` after a run of `sp`/`gp` commands, a newline after each file that added
//! productions, and the summary line.
//!
//! The files themselves are read in `onepass`.

use super::Agent;
use crate::loader;
use crate::parse;

#[derive(Default)]
pub struct SrcCounts {
    pub sourced: u64,
    pub excised: Vec<String>,
    pub ignored: u64,
}

/// `source`'s options (`cli::SourceBitset`): they act only for a typed `source`, through
/// every file it sources.
#[derive(Clone, Copy, Default, Debug)]
pub struct SrcOpts {
    pub all: bool,
    pub disable: bool,
    pub verbose: bool,
}

/// The file and options of `load file …` (`CommandLineInterface::ParseSource`): options may
/// stand anywhere; the file is the first word after `file` that is not an option.
pub fn load_file_args(argv: &[String]) -> Result<(String, SrcOpts), String> {
    let (opts, non) = super::opts::process_options(argv, &[('a', "all", 0), ('d', "disable", 0), ('v', "verbose", 0)])?;
    let mut o = SrcOpts::default();
    for (c, _) in opts {
        match c {
            'a' => o.all = true,
            'd' => o.disable = true,
            _ => o.verbose = true,
        }
    }
    if non.len() < 2 {
        return Err("Syntax: load file [--all | --disable | --verbose] <filename>".into());
    }
    if non.len() > 3 {
        return Err("Please supply one file to source. If there are spaces in the path, enclose it in quotes.".into());
    }
    Ok((non[1].clone(), o))
}

/// The file of a `source …` command in a file (`source` is `load file`: `LoadCommand::Parse`
/// checks the options first, then `ParseSource`).
pub fn source_line_file(c: &str) -> Result<String, String> {
    let words = super::tokenize(c);
    let mut argv: Vec<String> = vec!["load".into(), "file".into()];
    argv.extend(words.into_iter().skip(1));
    super::loadsave::check_load_options(&argv)?;
    load_file_args(&argv).map(|(f, _)| f)
}

/// Soar's parser message for an error the specification's parser reports.
pub(super) fn soar_parse_error(e: &str) -> String {
    if e == parse::BAD_NAME {
        format!("{}\n", e)
    } else if e.contains("found Soar.Parse.Tok.dot") || e.contains("expected a right-hand-side value") {
        "Illegal value for RHS value\n".into()
    } else if e.contains("attribute-value test after the state/impasse test") {
        "Error: Expected attribute-value test after state/impasse test. Did you forget to add \"^type state\" or \"^superstate nil\"?\n".into()
    } else {
        format!("Error: {}\n", e)
    }
}

/// (without `.` and `..`, as the directory's own name has it)
pub(super) fn full_path(path: &str) -> String {
    let p = if loader::is_abs_path(path) {
        path.to_string()
    } else {
        format!("{}/{}", std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(), path)
    };
    if !p.split('/').any(|x| x == "." || x == "..") {
        return p;
    }
    let mut parts: Vec<&str> = vec![];
    for x in p.split('/') {
        match x {
            "." => {}
            ".." if parts.len() > 1 => {
                parts.pop();
            }
            _ => parts.push(x),
        }
    }
    parts.join("/")
}

/// A result written over an earlier one from its start (an `ostringstream` after `str(old)`).
pub fn src_overwrite(new: String, old: Option<String>) -> String {
    match old {
        Some(o) if o.len() > new.len() => {
            let mut b = new.into_bytes();
            b.extend_from_slice(&o.as_bytes()[b.len()..]);
            String::from_utf8_lossy(&b).into_owned()
        }
        _ => new,
    }
}

/// `pushd`/`popd`/`cd` in a sourced file: the directory its `source`s are read from.
pub(super) fn dir_cmd(dirs: &mut (String, Vec<String>), c: &str) -> Result<(), String> {
    let argv = super::tokenize(c);
    let word = argv.first().map(|s| s.as_str());
    super::fs::dir_args(&argv)?;
    let into = |d: &str| {
        let nd = loader::path_join(&dirs.0, d);
        if std::path::Path::new(&nd).is_dir() { Ok(nd) } else { Err(format!("Error changing to {}", d)) }
    };
    match (word, argv.get(1)) {
        (Some("pushd"), Some(d)) if !d.is_empty() => {
            let nd = into(d)?;
            dirs.1.insert(0, std::mem::replace(&mut dirs.0, nd));
        }
        (Some("popd"), _) => {
            if dirs.1.is_empty() {
                return Err("Directory stack is empty.".into());
            }
            dirs.0 = dirs.1.remove(0);
        }
        (Some("cd"), Some(d)) => dirs.0 = into(d)?,
        _ => {}
    }
    Ok(())
}

pub(super) fn first_word(c: &str) -> &str {
    c.split_whitespace().next().unwrap_or("")
}

impl Agent {
    /// A sourced file's place in `src_files`.
    pub(super) fn src_file_index(&mut self, path: &str) -> u32 {
        let full = full_path(path);
        // (Soar's is the directory it moved to, then the file name)
        #[cfg(not(windows))]
        let full = match full.rsplit_once('/').map(|(d, f)| (std::fs::canonicalize(if d.is_empty() { "/" } else { d }), f)) {
            Some((Ok(d), f)) => format!("{}/{}", d.display().to_string().trim_end_matches('/'), f),
            _ => full,
        };
        let i = self.src_files.iter().position(|f| **f == *full).unwrap_or_else(|| {
            self.src_files.push(full.into());
            self.src_files.len() - 1
        });
        i as u32 + 1
    }

    /// The end of a sourced file: a newline if rules were sourced since a file last ended.
    pub(super) fn src_file_end(out: &mut String, pending: &mut u64) {
        if *pending > 0 {
            out.push('\n');
        }
        *pending = 0;
    }

    /// The summary line of `source`.
    pub fn source_total(out: &mut String, tot: &SrcCounts, ok: bool, o: SrcOpts) {
        // (the progress marks and the summary are the command's result: the print stream's
        // column stays)
        if !o.disable {
            Self::source_summary(out, "Total", tot, o.verbose);
        }
        if !ok {
            out.push_str("Error while sourcing file\n");
        }
    }

    /// `PrintSourceSummary`: `LABEL: N productions sourced.` with the excised and ignored
    /// counts (and, with `--verbose`, the excised rules' names).
    fn source_summary(out: &mut String, label: &str, c: &SrcCounts, verbose: bool) {
        out.push_str(&format!("{}: {} production{}sourced.", label, c.sourced, if c.sourced == 1 { " " } else { "s " }));
        if !c.excised.is_empty() {
            let n = c.excised.len();
            out.push_str(&format!(" {} production{}excised.", n, if n == 1 { " " } else { "s " }));
            if verbose {
                out.push_str("\nExcised productions:");
                for e in &c.excised {
                    out.push_str(&format!("\n\t{}", e));
                }
            }
        }
        if c.ignored > 0 {
            out.push_str(&format!(" {} production{}ignored.", c.ignored, if c.ignored == 1 { " " } else { "s " }));
        }
        out.push('\n');
    }

    /// `source --verbose`: `Sourcing FILE.` as each file opens.
    pub(super) fn src_verbose_start(&mut self, path: &str, out: &mut String) {
        if self.src_opts.verbose {
            let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
            out.push_str(&format!("Sourcing {}.\n", name));
        }
    }

    /// The end of a file: with `source --all`, its summary (the counts since a file last
    /// ended, as Soar keeps them); the counts start again.
    pub(super) fn src_file_summary(&mut self, path: &str, out: &mut String, tot: &mut SrcCounts) {
        let since = std::mem::take(&mut self.src_since);
        tot.sourced += since.sourced;
        tot.ignored += since.ignored;
        tot.excised.extend(since.excised.iter().cloned());
        if self.src_opts.all {
            // (Soar's label is the directory it moved to, then the file name: no `.` steps)
            let mut label = full_path(path);
            while let Some(i) = label.find("/./") {
                label.replace_range(i..i + 2, "");
            }
            Self::source_summary(out, &label, &since, self.src_opts.verbose);
        }
    }

    pub(super) fn src_is_init(&self, c: &str) -> bool {
        let mut argv = super::tokenize(c);
        if argv.is_empty() {
            return false;
        }
        self.expand_alias(&mut argv);
        super::partial_match(&argv[0]) == Ok("soar") && argv.get(1).map(|s| s.as_str()) == Some("init")
    }

    /// Run a command of a sourced file: what it prints stays in the print stream for a run
    /// (its trace) and joins the result otherwise.
    pub(crate) fn exec_in_source(&mut self, c: &str) -> Result<String, String> {
        let mut argv = super::tokenize(c);
        if argv.is_empty() {
            return Ok(String::new());
        }
        self.expand_alias(&mut argv);
        let cmd = super::partial_match(&argv[0])?;
        // (a run's trace and the new top state of `init-soar` go to the print stream)
        if cmd == "run" || (cmd == "soar" && argv.get(1).map(|s| s.as_str()) == Some("init")) {
            return self.dispatch(cmd, &argv);
        }
        let saved = std::mem::take(&mut self.out);
        let r = self.dispatch(cmd, &argv);
        let o = std::mem::replace(&mut self.out, saved);
        r.map(|r| o + &r)
    }

    /// `sp {…}` typed at the command line: the parser's messages, `#` and `*` (printed), or
    /// the failure.
    pub fn cmd_sp(&mut self, argv: &[String]) -> Result<String, String> {
        let Some(body) = argv.get(1) else { return Err("Production addition failed.".into()) };
        let mut out = String::new();
        self.src_syms.clear();
        let ok = self.src_rules(&format!("sp {{{}}}", body), false, 0, &mut out);
        self.src_syms.clear();
        self.src_since = Default::default();
        self.src_pending = 0;
        // (`*` is the command's result; the rest goes to the print stream)
        let star = ok && out.ends_with('*');
        if star {
            out.pop();
        }
        self.print(&out);
        if !ok {
            return Err("Production addition failed.".into());
        }
        Ok(if star { "*".into() } else { String::new() })
    }

    /// Run a sourced file's command: what it adds to the result of `source`.
    pub(crate) fn src_replay(&mut self, c: &str) -> Result<String, String> {
        let mut argv = super::tokenize(c);
        if argv.is_empty() {
            return Ok(String::new());
        }
        self.expand_alias(&mut argv);
        argv[0] = super::partial_match(&argv[0])?.to_string();
        let a: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
        Ok(match a.as_slice() {
            ["chunk", ..] if cfg!(feature = "chunking") => return self.cmd_chunk_src(&argv, true),
            // (Soar-Lite: a file's settings of components it leaves out print as Soar's do)
            ["epmem", "--set" | "-s", k, v, ..] if !cfg!(feature = "epmem") => format!("{} is now {}\n", k, v),
            ["learn", "-d" | "--disable" | "--off"] if !cfg!(feature = "chunking") => {
                "learn is now never\nWarning:  'learn' has been deprecated.  New corresponding command is: chunk never\n".into()
            }
            ["chunk", "never" | "always" | "only" | "all-except", ..] => format!("Learns rules in states: {}\n", a[1]),
            ["chunk", x, ..] if ["on", "off", "all", "none", "flagged", "unflagged", "enabled", "disabled"].contains(x) => {
                format!("Learns rules in states: {}\n\n", x)
            }
            ["chunk" | "learn", ..] if !cfg!(feature = "chunking") => String::new(),
            ["epmem", ..] if !cfg!(feature = "epmem") => String::new(),
            ["rl", ..] if !cfg!(feature = "rl") => String::new(),
            ["svs", ..] if !cfg!(feature = "svs") => String::new(),
            ["explain", ..] if !cfg!(feature = "chunking") => String::new(),
            ["wm", "activation", ..] if !cfg!(feature = "wma") => String::new(),
            ["trace" | "echo", ..] | ["production", "break" | "watch", ..] | ["wm", "watch", ..] => {
                // (what the command prints joins the result; a run's trace so far stays)
                let saved = std::mem::take(&mut self.out);
                let mut m = self.execute(c);
                self.out = saved;
                if !m.is_empty() && !m.ends_with('\n') {
                    m.push('\n');
                }
                m
            }
            _ => {
                drop(a);
                drop(argv);
                return self.exec_in_source(c);
            }
        })
    }

    /// What a command-line query leaves in the agent (`SMem_Manager::parse_cues`): a
    /// timetag for each cue element and the identifiers of the cue (two for its root, one for
    /// each other variable, lettered `I`, and one for each long-term identifier, lettered `L`).
    pub(crate) fn query_effects(&mut self, text: &str, els: &[(crate::sym::Sym, parse::CliVal, bool)]) {
        // (each cue element takes a timetag)
        self.k.current_timetag += els.len() as u64;
        let mut vars: Vec<String> = vec![];
        let b = text.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'<' {
                if let Some(j) = text[i..].find('>') {
                    let v = text[i..i + j + 1].to_string();
                    if !vars.contains(&v) {
                        vars.push(v);
                    }
                    i += j + 1;
                    continue;
                }
            }
            i += 1;
        }
        let letter = |c: char| -> char {
            if c.is_ascii_alphabetic() {
                let u = c.to_ascii_uppercase();
                if u == 'S' { 'I' } else { u }
            } else {
                'I'
            }
        };
        if let Some(root) = vars.first() {
            let c = letter(root.chars().nth(1).unwrap_or('I'));
            self.k.letter_counts[(c as u8 - b'A') as usize] += 2;
        }
        self.k.letter_counts[(b'I' - b'A') as usize] += vars.len().saturating_sub(1) as u64;
        let ltis = els.iter().filter(|e| matches!(e.1, parse::CliVal::Lti(_))).count() as u64;
        self.k.letter_counts[(b'L' - b'A') as usize] += ltis;
    }

}

