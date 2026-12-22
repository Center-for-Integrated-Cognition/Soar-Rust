//! The `explain` command and `chunk stats` (cli_explain.cpp `DoExplain`; explain_print.cpp,
//! instantiation_record.cpp, identity_record.cpp's printing), in the Soar-Rust build. The
//! records it prints are `kernel::explain`'s.

use super::prodprint::{join_tests, RuleAct};
use super::Agent;
use crate::kernel::explain::*;

const FAILED: &str = "command failed (see return string for details)\n";
const NO_CHUNK: &str = "Please first specify the chunk you want to discuss with the command 'explain chunk [chunk-name | chunk ID]'.";
const BAD_ARG: &str = "Invalid argument for explain command. Use 'explain ?' to see a list of valid sub-commands and settings.";
const RULE84: &str = "------------------------------------------------------------------------------------\n";
const RULE117: &str = "---------------------------------------------------------------------------------------------------------------------\n";

const PARAMS: [&str; 17] = [
    "all", "justifications", "only-chunk-identities", "list-chunks", "list-justifications", "record", "chunk", "instantiations", "contributors",
    "explanation-trace", "wm-trace", "formation", "constraints", "identity", "stats", "help", "?",
];

fn soar_name(n: &str) -> String {
    crate::sym::Sym::Str(n.into()).to_soar()
}

fn cap(b: bool) -> &'static str {
    if b {
        "[ ON | off ]"
    } else {
        "[ on | OFF ]"
    }
}

fn pref_char(t: u8) -> char {
    crate::kernel::trace::pref_char(t)
}

/// The names a prefix of a parameter's name could mean (`print_ambiguous_commands`).
pub(crate) fn ambiguous(names: &mut [&str]) -> String {
    names.sort();
    let mut o = String::from("%?  Did you mean");
    for (i, n) in names.iter().enumerate() {
        if i + 1 == names.len() {
            o.push_str(&format!(", or {}?\n", n));
        } else {
            o.push_str(&format!(" {}", n));
        }
    }
    o
}

impl Agent {
    /// `reset_column_indents`, then `set_column_indent` from the first.
    pub(crate) fn set_stops(&mut self, reset: bool, stops: &[usize]) {
        if reset {
            self.stops = [0; 10];
        }
        self.stops[..stops.len()].copy_from_slice(stops);
    }

    /// `printa_sf`, with a tab where the format has `%-`: spaces up to the first column stop
    /// past the text so far.
    pub(crate) fn printf(&mut self, t: &str) {
        let mut o = String::with_capacity(t.len() + 32);
        for (i, part) in t.split('\t').enumerate() {
            if i > 0 {
                let at = self.col + 1 + o.len();
                if let Some(s) = self.stops.iter().find(|&&s| at < s) {
                    o.push_str(&" ".repeat(s - at));
                }
            }
            o.push_str(part);
        }
        self.print(&o);
    }

    pub(crate) fn cmd_explain(&mut self, argv: &[String]) -> Result<String, String> {
        let args = &argv[1..];
        if args.len() > 2 {
            return Err("Too many arguments for the 'explain' command.".into());
        }
        let Some(a1) = args.first() else {
            self.explain_summary();
            return Ok(String::new());
        };
        // (`param_container::get`: a name, or a prefix of one name only)
        let mut hint = String::new();
        let mut name = PARAMS.iter().copied().find(|p| p == a1);
        if name.is_none() {
            let mut m: Vec<&str> = PARAMS.iter().copied().filter(|p| p.starts_with(a1.as_str())).collect();
            match m.len() {
                0 => {}
                1 => name = Some(m[0]),
                _ => hint = ambiguous(&mut m),
            }
        }
        let a2 = args.get(1);
        let done = |ok: bool| Ok(if ok { String::new() } else { FAILED.to_string() });
        let Some(name) = name else {
            let hinted = !hint.is_empty();
            if hinted {
                self.print(&hint);
            }
            // (a rule's name or number: explained, though 9.6.6 then says the command failed)
            if self.explain_chunk(a1) {
                return done(false);
            }
            return Err("Invalid explain sub-command.  Use 'explain ?' to see a list of valid sub-commands and settings.".into());
        };
        let on_off = |v: &str| match v {
            "on" => Ok(true),
            "off" => Ok(false),
            _ => Err(BAD_ARG.to_string()),
        };
        let discussing = self.k.explain.discussed.is_some();
        if !discussing && matches!(name, "instantiations" | "contributors" | "explanation-trace" | "wm-trace" | "formation" | "constraints" | "identity" | "stats") {
            return Err(NO_CHUNK.into());
        }
        let not = |b: bool| if b { " " } else { " not " };
        match (name, a2) {
            ("all", None) => {
                let t = format!("The explainer is{}currently recording all rules formed.\n", not(self.k.explain.all));
                self.print(&t);
            }
            ("all", Some(v)) => {
                self.k.explain.all = on_off(v)?;
                let t = if self.k.explain.all { "Will monitor all chunks created.\n" } else { "Will only monitor specific chunks.\n" };
                self.print(t);
            }
            ("justifications", None) => {
                let t = format!("The explainer is{}currently recording justifications created.\n", not(self.k.explain.justifications));
                self.print(&t);
            }
            ("justifications", Some(v)) => {
                self.k.explain.justifications = on_off(v)?;
                let t = if self.k.explain.justifications { "Will record justifications created.\n" } else { "Will not record justifications created.\n" };
                self.print(t);
            }
            ("only-chunk-identities", None) => {
                let t = if self.k.explain.only_chunk_ids { "only for identities that appear in the chunk" } else { "for all identities involved in problem-solving" };
                self.print(&format!("The explainer is currently showing identity analysis {}.\n", t));
            }
            ("only-chunk-identities", Some(v)) => {
                let b = on_off(v)?;
                self.k.explain.only_chunk_ids = b;
                // (9.6.6 switches the recording of justifications with it)
                self.k.explain.justifications = b;
                self.print(if b { "Will only print identities that appear in the chunk.\n" } else { "Will print all identities involved in problem-solving.\n" });
            }
            ("list-chunks", _) | ("list-justifications", _) => {
                self.set_stops(true, &[4]);
                self.explain_list(0, name == "list-chunks", true);
            }
            ("record", None) => {
                self.set_stops(true, &[4]);
                self.print("Rules watched:\n");
                self.explain_watched(0);
            }
            ("record", Some(r)) => {
                let known = self.kprod(r).or_else(|| self.k.live_justification(r));
                let Some(i) = known else {
                    self.print(&format!("Could not find a rule named {} to watch.\nType 'print' to see a list of all rules.\n", r));
                    return done(false);
                };
                self.explain_watch(i);
            }
            ("chunk", None) => return Err("Please specify the chunk using either the chunk's name or its ID.".into()),
            ("chunk", Some(c)) => return done(self.explain_chunk(c)),
            ("instantiations", None) => return Err("Please specify the instantiation id that you'd like explained.".into()),
            ("instantiations", Some(i)) => {
                let n: u64 = match i.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse() {
                    Ok(n) => n,
                    Err(_) => {
                        self.print("The instantiation ID must be a number.\n");
                        0
                    }
                };
                return done(self.explain_inst(n));
            }
            ("contributors", _) => return done(false),
            ("explanation-trace", _) | ("wm-trace", _) => {
                self.k.explain.explanation_trace = name == "explanation-trace";
                match self.k.explain.last_printed {
                    0 => self.explain_print_chunk(),
                    n => {
                        self.explain_inst(n);
                    }
                }
            }
            ("formation", _) => self.explain_formation(),
            ("constraints", _) => {
                let c = self.k.explain.discussed_rec().unwrap();
                let t = format!("\nConstraint analysis of problem-solving behind rule {} (c {}):\n\n", soar_name(&c.name), c.id);
                self.print(&t);
            }
            ("identity", _) => self.explain_identity(),
            ("stats", _) => self.explain_rule_stats(),
            _ => self.explain_settings(),
        }
        done(true)
    }

    /// `toggle_production_watch`.
    pub(crate) fn explain_watch(&mut self, i: u32) {
        let p = &mut self.k.prods[i as usize];
        p.explain_chunks = !p.explain_chunks;
        let (on, n) = (p.explain_chunks, soar_name(&p.name));
        if on {
            self.k.explain.num_watched += 1;
            self.fresh_line();
            self.print(&format!("Now watching any chunks formed by rule '{}'\n", n));
        } else {
            self.k.explain.num_watched -= 1;
            self.print(&format!("No longer watching any chunks formed by rule '{}'\n", n));
        }
    }

    /// `Explanation_Memory::explain_chunk`.
    fn explain_chunk(&mut self, a: &str) -> bool {
        let digits: String = a.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(id) = digits.parse::<u64>() {
            let Some(n) = self.k.explain.chunks.get(&id).map(|c| c.name.clone()) else {
                self.print(&format!("Could not find a rule name or id {}.\nType 'explain list-chunks' or 'explain list-justifications' to see a list of rule formations Soar has recorded.\n", a));
                return false;
            };
            self.k.explain.discuss(&n);
            self.print(&format!("Now explaining {}.\n", soar_name(&n)));
            self.explain_print_chunk();
            return true;
        }
        if self.kprod(a).is_none() && self.k.live_justification(a).is_none() {
            return false;
        }
        if !self.k.explain.by_name.contains_key(a) {
            self.print(&format!("Soar has not recorded an explanation for {}.\nType 'explain list-chunks' or 'explain list-justifications' to see a list of rule formations Soar has recorded.\n", a));
            return false;
        }
        self.k.explain.discuss(a);
        self.print(&format!("Now explaining {}.\n\n", soar_name(a)));
        self.explain_print_chunk();
        true
    }

    /// `print_instantiation_explanation_for_id`.
    fn explain_inst(&mut self, id: u64) -> bool {
        let Some(r) = self.k.explain.insts.get(&id).map(|r| self.explain_named(r)) else {
            self.print(&format!("Could not find an instantiation with ID {}.\n", id));
            return false;
        };
        self.k.explain.last_printed = id;
        self.explain_print_inst(&r, true);
        true
    }

    fn explain_print_inst(&mut self, r: &InstRec, footer: bool) {
        if self.k.explain.explanation_trace {
            self.explain_trace(r, false, footer);
        } else {
            self.explain_wm_trace(r, footer);
        }
    }

    /// `print_chunk_explanation`.
    fn explain_print_chunk(&mut self) {
        let e = &self.k.explain;
        let Some(r) = e.discussed_rec().and_then(|c| e.insts.get(&c.inst)).map(|r| self.explain_named(r)) else { return };
        if self.k.explain.explanation_trace {
            self.explain_trace(&r, true, false);
        } else {
            self.explain_wm_trace(&r, false);
        }
    }

    /// A recorded instantiation as its rule prints: the members of a conjunctive negation in
    /// the rule's order (the kernel's has a nested negation last), and the rule's variables for
    /// the fields that test nothing bound (`^attr` alone in a negation; the record numbers its
    /// own).
    pub(super) fn explain_named(&self, r: &InstRec) -> InstRec {
        let mut r = r.clone();
        let Some((lines, _)) = self.explain_rule_lines(&r) else { return r };
        let ids: Vec<u64> = r.conds.iter().map(|c| c.id).collect();
        let fits = |c: &CondRec, l: &[String; 3]| (1..3).all(|f| l[f].starts_with('<') && !l[f].starts_with("<<") || l[f] == c.f[f].text(true));
        for i in 0..r.conds.len().min(lines.len()) {
            let c = &r.conds[i];
            if c.kind == 2 && !fits(c, &lines[i]) {
                if let Some(j) = (i + 1..r.conds.len()).find(|&j| r.conds[j].kind == 2 && r.conds[j].group == c.group && fits(&r.conds[j], &lines[i])) {
                    r.conds[i..=j].rotate_right(1);
                }
            }
        }
        // (a condition's number goes with its place)
        for (c, id) in r.conds.iter_mut().zip(ids) {
            c.id = id;
        }
        for (c, l) in r.conds.iter_mut().zip(&lines) {
            for (f, t) in c.f.iter_mut().zip(l) {
                for p in f.parts.iter_mut().filter(|p| p.text.starts_with('<') && p.text.contains('*')) {
                    let v = t.trim_end_matches(" }").rsplit(' ').next().unwrap();
                    if p.id == 0 && v.starts_with('<') && v.contains('*') {
                        p.text = v.to_string();
                    }
                }
            }
        }
        r
    }

    /// A recorded instantiation's rule as text, while it is still in the Rete.
    fn explain_rule_lines(&self, r: &InstRec) -> Option<(Vec<[String; 3]>, Vec<RuleAct>)> {
        let (c, a) = self.explain_rule_parts(r)?;
        Some((c.iter().map(|f| [join_tests(&f[0]), join_tests(&f[1]), join_tests(&f[2])]).collect(), a))
    }

    /// The same with each field's tests one by one.
    pub(super) fn explain_rule_parts(&self, r: &InstRec) -> Option<(Vec<[Vec<String>; 3]>, Vec<RuleAct>)> {
        let i = self.k.explain_prod(r)?;
        if self.k.prods[i as usize].ty == crate::kernel::core::ProdType::Justification {
            let p = self.k.justification_production(i);
            return Some(self.with_id_names(&p, |a| a.rule_lines(&p)));
        }
        let p = self.pm.iter().rev().find(|p| p.name == r.name)?.full();
        Some(self.rule_lines(&self.rl_view(&p)))
    }

    /// The columns after a condition's tests: whether it was operational, and what made it.
    fn explain_creator(&mut self, r: &InstRec, c: &CondRec) {
        let sup = r.level > 0 && c.level < r.level;
        self.print(if sup { "    Yes" } else { "    No" });
        match c.parent.and_then(|p| self.k.explain.insts.get(&p)) {
            Some(p) => {
                let t = format!("\ti {} ({})\t", p.i_id, soar_name(&p.name));
                self.printf(&t);
            }
            None if c.kind == 0 => self.printf(if sup { "\tHigher-level Problem Space\t" } else { "\tSoar Architecture\t" }),
            None => self.printf("\tN/A\t"),
        }
    }

    /// `print_path_to_base`.
    fn explain_path(&mut self, path: &Option<Vec<u64>>, last: bool, only: &str, header: &str) {
        let Some(p) = path.as_ref().filter(|p| !p.is_empty()) else { return };
        if p.len() < if last { 1 } else { 2 } {
            self.print(only);
            return;
        }
        let t: Vec<String> = p.iter().rev().map(|i| format!("i {}", i)).collect();
        self.print(&format!("{}{}", header, t.join(" -> ")));
    }

    /// `print_for_explanation_trace`.
    fn explain_trace(&mut self, r: &InstRec, chunk: bool, footer: bool) {
        if r.conds.is_empty() {
            self.print("No conditions on left-hand-side\n");
            return;
        }
        let Some((lines, acts)) = self.explain_rule_lines(r) else {
            let t = format!("Explanation trace of instantiation # {} \t(match of rule {} at level {})\n", r.i_id, soar_name(&r.name), r.level);
            self.printf(&t);
            self.print("\nWarning:  Cannot print explanation trace for this instantiation because no underlying\n            rule found in RETE.  Printing working memory trace instead.\n\n");
            self.explain_arch_trace(r, footer);
            return;
        };
        if chunk {
            self.set_stops(false, &[7, 60, 110]);
            self.printf("                  \tUsing variable identity IDs   \tShortest Path to Result Instantiation\n\n");
            self.print(&format!("sp {{{}\n", soar_name(&r.name)));
        } else {
            self.set_stops(false, &[7, 57, 100, 115]);
            let t = format!("Explanation trace of instantiation # {} \t(match of rule {} at level {})\n\n", r.i_id, soar_name(&r.name), r.level);
            self.printf(&t);
            self.printf("\t \tIdentities instead of variables \tOperational \tCreator\n\n");
        }
        let mut in_ncc = false;
        for (k, c) in r.conds.iter().enumerate() {
            if !in_ncc && c.kind == 2 {
                self.print("     -{\n");
                in_ncc = true;
            }
            self.printf(&format!("{}:\t", k + 1));
            let (neg, acc) = (if c.kind == 1 { " -" } else { " " }, if c.acc { " +" } else { "" });
            // (a deep copy tests more than its rule's conditions)
            let own = [c.f[0].text(true), c.f[1].text(true), c.f[2].text(true)];
            let l = lines.get(k).unwrap_or(&own);
            self.printf(&format!("({}{}^{} {}{})\t", l[0], neg, l[1], l[2], acc));
            self.printf(&format!("({}{}^{} {}{})\t", c.f[0].ids(), neg, c.f[1].ids(), c.f[2].ids(), acc));
            if chunk {
                self.explain_path(&c.path, true, "", "");
            } else {
                self.explain_creator(r, c);
            }
            // (the last member of the conjunctive negation)
            if in_ncc && !(r.conds.get(k + 1).is_some_and(|n| n.kind == 2 && n.group == c.group)) {
                self.print("\n     }");
                in_ncc = false;
            }
            self.print("\n");
        }
        self.print("   -->\n");
        self.explain_actions(&r.acts, Some(&acts));
        self.explain_path(
            &r.path,
            false,
            "\nThis instantiation produced results in a superstate.",
            "\nShortest path from this instantiation to an instantiation that produced a result: ",
        );
        self.print("\n");
        if !chunk {
            self.explain_inst_maps(r.i_id);
        }
    }

    /// `print_arch_inst_for_explanation_trace`: no rule in the Rete to print.
    fn explain_arch_trace(&mut self, r: &InstRec, footer: bool) {
        self.set_stops(false, &[7, 57, 100, 115]);
        let t = format!("Explanation trace of instantiation # {} \t(match of rule {} at level {})\n", r.i_id, soar_name(&r.name), r.level);
        self.printf(&t);
        self.explain_path(&r.path, false, " (produced chunk result)", "- Shortest path to a result: ");
        self.printf("\n\t \tIdentities instead of variables \tOperational \tCreator\n\n");
        let mut in_ncc = false;
        for (k, c) in r.conds.iter().enumerate() {
            if !in_ncc && c.kind == 2 {
                self.print("     -{\n");
                in_ncc = true;
            } else if in_ncc && c.kind != 2 {
                self.print("\n     }");
                in_ncc = false;
            }
            self.printf(&format!("{}:\t", k + 1));
            let (neg, acc) = (if c.kind == 1 { " -" } else { " " }, if c.acc { " +" } else { "" });
            self.printf(&format!("({}{}^{} {}{})\t", c.f[0].text(true), neg, c.f[1].text(true), c.f[2].text(true), acc));
            self.printf(&format!("({}{}^{} {}{})\t", c.f[0].ids(), neg, c.f[1].ids(), c.f[2].ids(), acc));
            self.explain_creator(r, c);
            self.print("\n");
        }
        if in_ncc {
            self.print("     }\n");
        }
        self.print("   -->\n");
        self.explain_actions(&r.acts, None);
        self.print("\n");
        self.explain_inst_maps(r.i_id);
        if footer {
            // (with the explanation trace off for the moment, as 9.6.6 has it here)
            self.explain_footer(false);
        }
    }

    /// `print_for_wme_trace`.
    fn explain_wm_trace(&mut self, r: &InstRec, footer: bool) {
        if r.conds.is_empty() {
            self.print("No conditions on left-hand-side\n");
            return;
        }
        self.set_stops(false, &[7, 57, 72]);
        let t = format!("Working memory trace of instantiation # {} \t(match of rule {} at level {})\n", r.i_id, soar_name(&r.name), r.level);
        self.printf(&t);
        self.printf("\t \tOperational \tCreator\n\n");
        let mut in_ncc = false;
        for (k, c) in r.conds.iter().enumerate() {
            if in_ncc && c.kind != 2 {
                self.print("     }\n");
                in_ncc = false;
            } else if !in_ncc && c.kind == 2 {
                self.print("     -{\n");
                in_ncc = true;
            }
            self.printf(&format!("{}:\t", k + 1));
            let (neg, acc) = (if c.kind == 1 { " -" } else { " " }, if c.acc { " +" } else { "" });
            self.printf(&format!("({}{}^{} {}{})\t", c.f[0].text(false), neg, c.f[1].text(true), c.f[2].text(true), acc));
            self.explain_creator(r, c);
            self.print("\n");
        }
        if in_ncc {
            self.print("     }\n");
        }
        self.print("   -->\n");
        self.explain_actions(&r.acts, None);
        if footer {
            self.explain_footer(false);
        }
    }

    /// `print_instantiation_actions`: beside the rule's actions, or the preferences only.
    fn explain_actions(&mut self, recs: &[ActRec], rule: Option<&[RuleAct]>) {
        if recs.is_empty() {
            self.print("No actions on right-hand-side\n");
            return;
        }
        let mut n = 0;
        let mut rhs = rule.unwrap_or(&[]).iter().peekable();
        for a in recs {
            n += 1;
            let own: Vec<String> = a.sym.iter().map(|s| s.clone().unwrap_or_default()).collect();
            if rule.is_none() {
                let mut t = format!("{}:\t({} ^{} {}) {}", n, own[0], own[1], own[2], pref_char(a.ty));
                if a.sym[3].is_some() {
                    t.push_str(&format!(" {}", own[3]));
                }
                self.printf(&t);
                self.print("\n");
                continue;
            }
            while let Some(RuleAct::Call(t)) = rhs.peek() {
                self.printf(&format!("{}:\t{}\n", n, t));
                n += 1;
                rhs.next();
            }
            // (a deep copy makes more than its rule's actions)
            let made = RuleAct::Make(a.sym.clone(), pref_char(a.ty));
            let RuleAct::Make(s, ch) = rhs.next().unwrap_or(&made) else { unreachable!() };
            let g = |k: usize| s[k].clone().unwrap_or_default();
            let id = |k: usize| match &a.funcs[k] {
                Some(f) => format!("[{}]", f.all),
                None if a.own[k] != 0 => format!("[{}->{}]", a.own[k], a.inst[k]),
                None if a.inst[k] != 0 => format!("[{}]", a.inst[k]),
                None => format!("[{}]", g(k)),
            };
            let (r1, r2) = if s[3].is_some() { (g(3), id(3)) } else { Default::default() };
            self.printf(&format!("{}:\t({} ^{} {} {}{})\t({} ^{} {} {}{})\n", n, g(0), g(1), g(2), ch, r1, id(0), id(1), id(2), ch, r2));
            while let Some(RuleAct::Call(t)) = rhs.peek() {
                self.printf(&format!("{}:\t{}\n", n, t));
                n += 1;
                rhs.next();
            }
        }
    }

    /// `print_footer`.
    fn explain_footer(&mut self, _all: bool) {
        self.print(RULE117);
        self.set_stops(false, &[0, 16, 70, 83]);
        if self.k.explain.explanation_trace && _all {
            self.printf("- explain f \tExplain initial formation of chunk \texplain w \tSwitch to working memory trace    -\n");
        } else {
            self.printf("- explain f \tExplain initial formation of chunk \texplain e \tSwitch to explanation trace       -\n");
        }
        self.printf("- explain c \tExplain constraints required by problem-solving \texplain i \tExplain identity analysis         -\n");
        self.printf("- explain s \tPrint chunk statistics \tchunk stats \tPrint overall chunk statistics    -\n");
        self.print(RULE117);
    }

    /// `print_formation_explanation`.
    fn explain_formation(&mut self) {
        let e = &self.k.explain;
        let c = e.discussed_rec().unwrap().clone();
        let get = |i: &u64| e.insts.get(i).map(|r| self.explain_named(r));
        let base = get(&c.base);
        let results: Vec<InstRec> = c.results.iter().filter_map(get).collect();
        let bt: Vec<(u64, String)> = c.backtraced.iter().filter_map(|i| e.insts.get(i)).map(|r| (r.i_id, soar_name(&r.name))).collect();
        self.print(RULE84);
        self.print(&format!("The formation of chunk '{}' (c {}) \n", soar_name(&c.name), c.id));
        self.print(RULE84);
        self.print("\n");
        if !results.is_empty() {
            self.print(&format!("The following {} instantiations fired to produce results...\n\n------\n\n", results.len() + 1));
        }
        if let Some(b) = base {
            self.print(&format!(
                "Initial base instantiation (i {}) that fired when {} matched at level {} at time {}:\n\n",
                b.i_id,
                soar_name(&b.name),
                b.level,
                c.time
            ));
            self.explain_print_inst(&b, false);
        }
        if !results.is_empty() {
            self.print(&format!(
                "\n{} instantiation(s) that created extra results indirectly because they were connected to the results of the base instantiation:\n\n",
                results.len() - 1
            ));
            for r in &results {
                self.explain_print_inst(r, false);
            }
        }
        self.print("\n");
        self.print(&format!("This chunk summarizes the problem-solving involved in the following {} rule firings:\n\n", bt.len()));
        for (i, n) in bt {
            self.print(&format!("   i {} ({})\n", i, n));
        }
        self.print("\n");
        self.explain_footer(true);
    }

    /// `print_identity_set_explanation`.
    fn explain_identity(&mut self) {
        let c = self.k.explain.discussed_rec().unwrap().clone();
        self.print(&format!("\nIdentity analysis of problem-solving behind rule {} (c {}):\n\n", soar_name(&c.name), c.id));
        let ids: String = c.identities.keys().map(|i| format!("{} ", i)).collect();
        self.print(&format!("\nLearned rule contained {} identities: {}\n", c.identities.len(), ids));
        self.set_stops(false, &[4, 14, 20, 37]);
        if c.maps.is_empty() {
            self.print("No identity unifications occurred during backtracing.\n");
            return;
        }
        self.print("Identity set unifications:\n\n");
        for lit in [false, true] {
            for (i, m) in &c.maps {
                self.explain_map_list(&c, m, lit, &format!(" in instantiation {}", i));
            }
        }
    }

    /// `print_instantiation_mappings`.
    fn explain_inst_maps(&mut self, i: u64) {
        let Some(c) = self.k.explain.discussed_rec().cloned() else { return };
        match c.maps.get(&i) {
            None => self.print(&format!("No identity set unifications for instantiation {}.\n", i)),
            Some(m) => {
                self.print("Identity operations:\n\n");
                self.explain_map_list(&c, m, false, "");
                self.explain_map_list(&c, m, true, "");
            }
        }
    }

    /// `print_mapping_list`: the joins, or the literalizations.
    fn explain_map_list(&mut self, c: &ChunkRec, maps: &[Mapping], literalized: bool, tail: &str) {
        self.set_stops(true, &[0, 3, 33]);
        for m in maps.iter().filter(|m| (m.to == 0) == literalized) {
            if m.to != 0 {
                self.printf(&format!("\t{} merged with {}", m.from, m.to));
            } else {
                self.printf(&format!("\t{} literalized", m.from));
            }
            if let Some(v) = c.identities.get(&m.to) {
                self.print(&format!(" {}", v));
            }
            self.printf(match m.ty {
                MapTy::Join => "\t| Two identities propagated into the same variable",
                MapTy::Singleton => "\t| Tested a super-state singleton WME previously tested by another rule",
                MapTy::LhsLiteral => "\t| Literal value in another rule compared against RHS variable",
                MapTy::RhsLiteral => "\t| Variable in another rule compared against literal RHS value",
                MapTy::FunctionArg => "\t| Variable was used as argument in a RHS function",
                MapTy::FunctionCompare => "\t| Variable in another rule tested result of RHS function",
                MapTy::ConstantMatch => "\t| Variable literalized due to constant match test ($)",
            });
            self.print(&format!("{}\n", tail));
        }
    }

    /// `print_explain_summary`.
    fn explain_summary(&mut self) {
        self.set_stops(false, &[55]);
        self.fresh_line();
        self.print("=======================================================\n                   Explainer Summary\n=======================================================\n");
        let yn = |b: bool| if b { "Yes" } else { "No" };
        let (all, just, n) = (self.k.explain.all, self.k.explain.justifications, self.k.explain.num_watched);
        self.printf(&format!("Watch all chunk formations        \t{}\n", yn(all)));
        self.printf(&format!("Explain justifications            \t{}\n", yn(just)));
        self.printf(&format!("Number of specific rules watched  \t{}\n", n));
        if !all {
            self.print("Rules watched:");
            self.explain_watched(10);
        }
        self.print("\n");
        match self.k.explain.discussed_rec().map(|c| format!("Current rule being explained: \t{} (c {})\n\n", c.name, c.id)) {
            Some(t) => self.printf(&t),
            None => self.print("No rule is currently being explained.\n"),
        }
        self.explain_list(10, true, false);
        self.print("\n");
        self.explain_list(10, false, false);
        self.print("\n");
        self.print("-------------------------------------------------------\n\nUse 'explain chunk [ <chunk-name> | id ]' to explore the formation of that chunk.\nUse 'explain ?' to learn more about explain's sub-command and settings.\n");
    }

    /// `list_explained_rules`, in the order they were learned (Soar's is by address).
    fn explain_list(&mut self, max: usize, chunks: bool, newline: bool) {
        let kind = if chunks { "chunks" } else { "justifications" };
        let e = &self.k.explain;
        let all = e.chunks.len();
        let l: Vec<String> = e
            .chunks
            .values()
            .filter(|c| c.chunk == chunks)
            .take(if max == 0 { usize::MAX } else { max })
            .map(|c| format!("\t{} (c {})\n", soar_name(&c.name), c.id))
            .collect();
        if l.is_empty() {
            self.print(&format!("No {} have been recorded.", kind));
            return;
        }
        let head = if chunks { "Chunks available for explanation:" } else { "Justifications available for explanation:" };
        self.print(&format!("{}{}", head, if newline { "\n" } else { " " }));
        for t in &l {
            self.printf(t);
        }
        if max != 0 && l.len() < all {
            // (a full list stops counting at its last line)
            self.print(&format!(
                "\n* Note:  Only listed the first {} {} recorded.  Type 'explain list-{}' to see the other {} {}.\n",
                max,
                kind,
                kind,
                all - l.len(),
                kind
            ));
        }
    }

    /// `print_rules_watched` (each type's list newest first).
    fn explain_watched(&mut self, max: usize) {
        use crate::kernel::core::ProdType;
        let ps = &self.k.prods;
        let ty = |i: usize| match ps[i].ty {
            ProdType::User => 0,
            ProdType::Chunk => 1,
            ProdType::Justification => 2,
            ProdType::Default => 3,
            _ => 4,
        };
        let mut live: Vec<usize> = (0..ps.len()).filter(|&i| ps[i].explain_chunks && !ps[i].excised).collect();
        live.sort_by_key(|&i| (ty(i), std::cmp::Reverse((ps[i].seq, i))));
        let (n, shown) = (live.len(), if max == 0 { live.len() } else { live.len().min(max) });
        let l: Vec<String> = live[..shown].iter().map(|&i| format!("\t\t{}\n", soar_name(&ps[i].name))).collect();
        for t in l {
            self.printf(&t);
        }
        if n > shown {
            self.print(&format!("\n* Note:  Only printed the first {} rules.  Type 'explain watch' to see the other {} rules.\n", max, 0));
        }
    }

    /// `print_chunk_stats`.
    fn explain_rule_stats(&mut self) {
        self.set_stops(false, &[72]);
        let e = &self.k.explain;
        let c = e.discussed_rec().unwrap().clone();
        let s = &c.stats;
        let name = |i: &u64| e.insts.get(i).map(|r| soar_name(&r.name)).unwrap_or_default();
        let (nc, na) = e.insts.get(&c.inst).map(|r| (r.conds.len(), r.acts.len())).unwrap_or((0, 0));
        let yn = |b: bool| if b { "Yes" } else { "No" };
        let rule = "---------------------------------------------------------------------------\n";
        let mut l = vec![
            format!("\nStatistics for learned rule {} (c {}):\n\n", soar_name(&c.name), c.id),
            format!("Number of conditions:           \t{}\n", nc),
            format!("- Operational constraints:              \t{}\n", s.operational_constraints),
            format!("- Non-operational constraints detected: \t{}\n", s.constraints_collected),
            format!("- Non-operational constraints enforced: \t{}\n\n", s.constraints_attached),
            format!("Number of actions:              \t{}\n", na),
            format!("Base instantiation:             \ti {} ({})\n", c.base, name(&c.base)),
        ];
        if !c.results.is_empty() {
            l.push(format!("Number of child result instantiations:  \t{}\n", c.results.len()));
            l.push("Child result instantiations: ".into());
            l.extend(c.results.iter().map(|i| format!("\ti {} ({})\n", i, name(i))));
        }
        l.extend([
            format!("\n{}                            Work Performed\n{}", rule, rule),
            format!("Number of rule firings analyzed during backtracing:     \t{}\n", s.backtraced),
            format!("Duplicates chunks later created:                        \t{}\n", s.duplicates),
            format!("\nConditions merged:                                    \t {}\n", s.merged_conditions),
            format!("Disjunction tests merged:                               \t{}\n", s.merged_disjunctions),
            format!("\n{}                           Identity Analysis\n{}", rule, rule),
            format!("Identities created in rule's sub-state:                             \t{}\n", s.identities_created),
            format!("Distinct identities in learned rules:                               \t{}\n", s.identities_participated),
            format!("Identities joined:                                                  \t{}\n", s.identities_joined),
            format!("Identities literalized:                                             \t{}\n", s.identities_literalized),
            format!("\n{}                    Problem-Solving Characteristics\n{}", rule, rule),
            format!("Used negated reasoning about sub-state:              \t{}\n", yn(s.tested_local_negation)),
            format!("Tested ^quiescence true:                             \t{}\n", yn(s.tested_quiescence)),
            format!("Tested knowledge retrieved from long-term memory:    \t{}\n", yn(s.tested_ltm)),
            format!("Added conditions to repair unconnected conditions or actions:    \t{}\n", yn(s.repaired)),
        ]);
        for t in l {
            self.printf(&t);
        }
    }

    /// `chunk stats` (`print_EBC_stats`).
    pub(crate) fn chunk_stats(&mut self) {
        self.set_stops(false, &[72]);
        let s = self.k.explain.stats.clone();
        let (just, tried, fired) = (self.k.stat_justifications, self.k.stat_chunks_attempted, self.k.instantiation_count);
        let rule = "---------------------------------------------------------------------------\n";
        let dbl = "===========================================================================\n";
        let l = [
            format!("{}                  Explanation-Based Chunking Statistics\n{}", dbl, dbl),
            format!("Rules learned                                          \t{}\n", self.k.ebc.stat_chunks),
            format!("Justifications learned                                 \t{}\n", just),
            format!("\n{}                               Work Performed\n{}", rule, rule),
            format!("Sub-states analyzed                                    \t{}\n", tried),
            format!("Number of rules fired in substates analyzed            \t{}\n", fired),
            format!("Number of rule firings analyzed during backtracing     \t{}\n", s.backtraced),
            format!("\nConditions merged                                    \t {}\n", s.merged_conditions),
            format!("Disjunction tests merged                               \t{}\n", s.merged_disjunctions),
            format!("Operational constraints                                \t{}\n", s.operational_constraints),
            format!("Non-operational constraints detected                   \t{}\n", s.constraints_collected),
            format!("Non-operational constraints enforced                   \t{}\n", s.constraints_attached),
            format!("\n{}                     Problem-Solving Characteristics\n{}", rule, rule),
            format!("Rules repaired that had unconnected conditions or actions          \t{}\n", s.repaired),
            format!("Chunk used negated reasoning about sub-state                       \t{}\n", s.tested_local_negation),
            format!("Chunk tested knowledge retrieved from long-term memory             \t{}\n", s.tested_ltm),
            format!("Justification used negated reasoning about sub-state               \t{}\n", s.tested_local_negation_just),
            format!("Justification tested knowledge retrieved from long-term memory     \t{}\n", s.tested_ltm_just),
            format!("\n{}                           Identity Analysis\n{}", rule, rule),
            format!("Identities created                                                 \t{}\n", s.identities_created),
            format!("Distinct identities in learned rules                               \t{}\n", s.identities_participated),
            format!("Identity propagations                                              \t{}\n", s.propagations),
            format!("Identity propagations blocked                                      \t{}\n", s.propagations_blocked),
            format!("Identities joined                                                  \t{}\n", s.identities_joined),
            format!("Identities literalized                                             \t{}\n", s.identities_literalized),
            format!("\n{}                      Learning Skipped or Unsuccessful\n{}", rule, rule),
            format!("Ignored duplicate of existing rule                                 \t{}\n", s.duplicates),
            format!("Skipped because problem-solving tested ^quiescence true            \t{}\n", s.tested_quiescence),
            format!("Skipped because no super-state knowledge tested                    \t{}\n", s.no_grounds),
            format!("Skipped because MAX-CHUNKS exceeded in a decision cycle            \t{}\n", s.max_chunks),
            format!("Skipped because MAX-DUPES exceeded for rule this decision cycle    \t{}\n", s.max_dupes),
        ];
        for t in &l {
            self.printf(t);
        }
    }

    /// `print_explanation_settings`.
    fn explain_settings(&mut self) {
        self.set_stops(true, &[40, 55]);
        let e = &self.k.explain;
        let l = [
            "========= Explainer Commands and Settings =========\n".to_string(),
            "explain ? \t\tPrint this help listing\n".into(),
            "------------------ What to Record -----------------\n".into(),
            format!("all                        \t{}\tWhether to record all rules that are learned\n", cap(e.all)),
            format!("justifications             \t{}\tWhether to record justifications\n", cap(e.justifications)),
            "record <chunk-name>        \t\tRecord any chunks formed from a specific rule\n".into(),
            "list-chunks                \t\tList all rules learned\n".into(),
            "list-justifications        \t\tList all justifications learned\n".into(),
            "------------- Starting an Explanation -------------\n".into(),
            "chunk [<chunk name> | <chunk id> ]     \t\tStart discussing chunk\n".into(),
            "formation                  \t\tDescribe initial formation of chunk\n".into(),
            "------------- Browsing an Explanation -------------\n".into(),
            "instantiation <inst id>    \t\tExplain instantiation\n".into(),
            "explanation-trace          \t\tSwitch to explanation trace inspection\n".into(),
            "wm-trace                   \t\tSwitch to working memory trace inspection\n".into(),
            "-------------- Supporting Analysis ----------------\n".into(),
            "constraints                \t\tDisplay extra transitive constraints required by problem-solving\n".into(),
            "identity                   \t\tDisplay identity to identity set mappings\n".into(),
            "stats                      \t\tDisplay statistics about currently discussed chunk\n".into(),
            format!("only-chunk-identities      \t{}\tIdentity analysis only prints identities sets found in chunk\n", cap(e.only_chunk_ids)),
            "---------------------------------------------------\n".into(),
            "\nTo change a setting: \t\t explain <setting> [<value>]\n".into(),
            "For a detailed explanation of these settings:  \t\thelp explain\n".into(),
        ];
        for t in &l {
            self.printf(t);
        }
    }
}
