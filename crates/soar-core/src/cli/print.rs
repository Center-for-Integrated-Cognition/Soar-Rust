//! `print` (Soar 9.6.6 `cli_print.cpp`): identifiers to a depth, timetags, the goal stack.

use super::Agent;
use crate::kernel::list::NIL;
use crate::sym::{Sym, Wme};
use std::collections::HashMap;

#[derive(Default)]
struct PrintOpts {
    depth: Option<i64>,
    internal: bool,
    tree: bool,
    stack: bool,
    states: bool,
    operators: bool,
    full: bool,
    name: bool,
    defaults: bool,
    user: bool,
    templates: bool,
    chunks: bool,
    justifications: bool,
    all: bool,
    rl: bool,
    exact: bool,
    filename: bool,
    gds: bool,
    varprint: bool,
}

/// `PrintCommand::Parse`'s options, through `cli::Options::ProcessOptions`.
fn parse_opts(argv: &[String]) -> Result<(PrintOpts, Vec<String>), String> {
    const OPTS: [super::opts::Opt; 19] = [
        ('a', "all", 0),
        ('c', "chunks", 0),
        ('d', "depth", 2),
        ('D', "defaults", 0),
        ('e', "exact", 0),
        ('f', "full", 0),
        ('F', "filename", 0),
        ('g', "gds", 0),
        ('i', "internal", 0),
        ('j', "justifications", 0),
        ('n', "name", 0),
        ('o', "operators", 0),
        ('r', "rl", 0),
        ('s', "stack", 0),
        ('S', "states", 0),
        ('t', "tree", 0),
        ('T', "templates", 0),
        ('u', "user", 0),
        ('v', "varprint", 0),
    ];
    let (opts, args) = super::opts::process_options_with(argv, &OPTS, |c, a| match c {
        'd' if !matches!(a.parse::<i64>(), Ok(d) if d >= 0) => Err("Non-negative depth expected.".into()),
        _ => Ok(()),
    })?;
    let mut o = PrintOpts::default();
    for (c, a) in opts {
        match c {
            'a' => o.all = true,
            'c' => o.chunks = true,
            'd' => match a.parse::<i64>() {
                Ok(d) if d >= 0 => o.depth = Some(d),
                _ => return Err("Non-negative depth expected.".into()),
            },
            'D' => o.defaults = true,
            'f' => o.full = true,
            'i' => o.internal = true,
            'j' => o.justifications = true,
            'n' => o.name = true,
            'o' => o.operators = true,
            'r' => o.rl = true,
            'e' => o.exact = true,
            's' => o.stack = true,
            'S' => o.states = true,
            't' => o.tree = true,
            'T' => o.templates = true,
            'u' => o.user = true,
            'F' => o.filename = true,
            'g' => o.gds = true,
            _ => o.varprint = true,
        }
    }
    if (o.states || o.operators) && !o.stack {
        return Err("Options --operators (-o) and --states (-S) are only valid when printing the stack.".into());
    }
    if args.is_empty() && (o.tree || o.depth.is_some()) {
        return Err("Syntax: print [options] [production_name]\nprint [options] identifier|timetag|pattern".into());
    }
    if !args.is_empty() && (o.all || o.chunks || o.defaults || o.gds || o.justifications || o.rl || o.templates || o.user || o.stack) {
        return Err("No argument allowed when printing all/chunks/defaults/GDS/justifications/rl/template/user/stack.".into());
    }
    if o.exact && (o.tree || o.depth.is_some()) {
        return Err("No depth/tree flags allowed when printing exact.".into());
    }
    Ok((o, args))
}

/// `print --varprint`: angle brackets around what looks like an identifier (`[A-Z][0-9]+`),
/// wherever it stands.
fn varprint(t: &str) -> String {
    let b = t.as_bytes();
    let mut o = String::with_capacity(t.len() + t.len() / 4);
    let (mut i, mut done) = (0, 0);
    while i < b.len() {
        let n = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if b[i].is_ascii_uppercase() && n > 0 {
            o.push_str(&t[done..i]);
            done = i + 1 + n;
            o.push_str(&format!("<{}>", &t[i..done]));
            i = done;
        } else {
            i += 1;
        }
    }
    o + &t[done..]
}

/// `rl_valid_rule`.
fn rl_valid_rule(p: &super::PmRule) -> bool {
    // (a template is not an RL rule in the Soar-Rust build, where templates are templates)
    !(p.template && cfg!(feature = "rl")) && p.rl
}

/// `rl_valid_rule` of a whole rule.
fn rl_valid_prod(p: &crate::syntax::Production) -> bool {
    !(p.template && cfg!(feature = "rl")) && p.acts.len() == 1 && matches!(p.acts[0], crate::syntax::Action::Pref(_, _, crate::syntax::PrefKind::NumericIndiff, _, _))
}

impl Agent {
    /// A rule as Soar prints it: an RL rule whose value Soar-RL changed shows the new value.
    pub(crate) fn rl_view(&self, p: &crate::syntax::Production) -> crate::syntax::Production {
        let mut q = p.clone();
        if let Some(i) = self.kprod(&p.name) {
            if let Some(v) = self.k.prods[i as usize].rl.value {
                if let Some(crate::syntax::Action::Pref(_, _, _, _, Some(n))) = q.acts.get_mut(0) {
                    *n = crate::sym::Sym::of_float(v);
                }
            }
        }
        q
    }

    /// What a concise listing adds for an RL rule: (in delta-bar-delta mode, beta and h,)
    /// the update count and the value, each as a printed float symbol.
    fn rl_rule_info(&self, p: &crate::syntax::Production) -> String {
        let f = |x: f64| crate::sym::Sym::of_float(x).to_soar();
        let mut t = String::new();
        let r = self.kprod(&p.name).map(|i| self.k.prods[i as usize].rl.clone()).unwrap_or_default();
        if self.k.rl.p.decay_mode == crate::kernel::rl::DECAY_DBD {
            t.push_str(&format!(" {} {}", f(r.dbd_beta), f(r.dbd_h)));
        }
        t.push_str(&format!(" {}", f(r.update_count)));
        let v = match (r.value, &p.acts[0]) {
            (Some(v), _) => f(v),
            (None, crate::syntax::Action::Pref(_, _, _, _, Some(n))) => n.to_soar(),
            _ => String::new(),
        };
        t.push_str(&format!(" {}", v));
        if self.kprod(&p.name).is_some_and(|i| self.k.conf_text(i).is_some()) {
            let g = super::decide::g6;
            t.push_str(&format!("  count {} variance {} simulated {}", g(r.conf.n()), g(r.conf.var()), g(r.conf.sim.n)));
        }
        t
    }

    pub fn cmd_print(&mut self, argv: &[String]) -> Result<String, String> {
        let (o, args) = parse_opts(argv)?;
        if o.stack {
            let (s, ops) = if !o.states && !o.operators { (true, true) } else { (o.states, o.operators) };
            self.print_stack(s, ops);
            return Ok(String::new());
        }
        if o.gds {
            self.print_gds();
        }
        if o.varprint && !args.is_empty() {
            let at = self.out.len();
            self.print_with(o, args);
            let t = varprint(&self.out[at..]);
            self.out.truncate(at);
            self.out.push_str(&t);
        } else {
            self.print_with(o, args);
        }
        Ok(String::new())
    }

    /// The rest of `DoPrint`.
    fn print_with(&mut self, o: PrintOpts, args: Vec<String>) {
        let depth = o.depth.unwrap_or(self.print_depth);
        let Some(arg) = args.first() else {
            // productions by type (default, user, template), each list newest first
            let full = o.full || o.internal;
            let none = !(o.chunks || o.defaults || o.justifications || o.user || o.templates || o.rl);
            let (d, u, t, c) = if o.all || none { (true, true, true, true) } else { (o.defaults, o.user, o.templates, o.chunks) };
            let ty = |p: &super::PmRule| {
                if crate::parse::prod_meta(&p.name).default {
                    0
                } else if p.chunk {
                    3
                } else if p.template {
                    2
                } else {
                    1
                }
            };
            for (want, k) in [(d, 0), (u, 1), (t, 2)] {
                if !want {
                    continue;
                }
                let ps: Vec<crate::syntax::Production> = self.pm.iter().rev().filter(|p| ty(p) == k).map(|p| p.full()).collect();
                for p in ps {
                    self.print_one_production(&p, full, o.internal, o.filename);
                }
            }
            if o.rl {
                // (`print_rl_rules`: the default rules, then the user rules, that `rl_valid_rule`
                // accepts: one action, a numeric-indifferent preference; with their update
                // counts, always 0 here, and values)
                for k in [0, 1] {
                    let ps: Vec<crate::syntax::Production> = self.pm.iter().rev().filter(|p| ty(p) == k && rl_valid_rule(p)).map(|p| p.full()).collect();
                    for p in ps {
                        if full || o.internal {
                            self.print_one_production(&p, full, o.internal, o.filename);
                        } else {
                            if o.filename {
                                self.print_file_of(&p.name, false);
                            }
                            let t = format!("{} {}\n", crate::sym::Sym::Str(crate::sym::IStr::from(p.name.clone())).to_soar(), self.rl_rule_info(&p));
                            self.print(&t);
                        }
                    }
                }
            }
            if o.all || none || o.justifications {
                for n in self.k.live_justifications() {
                    let t = if full { self.justification_text(&n) } else { String::new() };
                    if o.filename {
                        self.print_file_of(&n, !t.is_empty());
                    }
                    if t.is_empty() {
                        self.print(&format!("{} \n", crate::sym::Sym::Str(crate::sym::IStr::from(n)).to_soar()));
                    } else {
                        self.print(&t);
                        self.print("\n");
                    }
                }
            }
            if c {
                let ps: Vec<crate::syntax::Production> = self.pm.iter().rev().filter(|p| ty(p) == 3).map(|p| p.full()).collect();
                for p in ps {
                    self.print_one_production(&p, full, o.internal, o.filename);
                }
            }
            return;
        };
        // (`DoPrint` gets the arguments joined by spaces)
        let joined = args.join(" ");
        if joined.starts_with('(') {
            self.print_pattern(&joined, depth, o.internal, o.tree, o.exact);
            return;
        }
        if let Ok(t) = arg.parse::<u64>() {
            let wm = self.k.wm_view();
            match wm.iter().find(|x| x.1 == t).map(|x| &x.0) {
                Some(w) => {
                    if o.internal && depth == 0 {
                        let s = self.wme_internal(w);
                        self.print(&s);
                        self.print("\n");
                    } else {
                        self.print_id(w.id, depth, o.internal, o.tree);
                    }
                }
                None => self.print(&format!("No wme {} in working memory.", t)),
            }
            return;
        }
        if arg.starts_with('<') && arg.ends_with('>') && arg.len() > 2 {
            match self.read_context_id(arg) {
                Ok(n) => self.print_id(n, depth, o.internal, o.tree),
                Err(m) => self.print(&m),
            }
            return;
        }
        match self.k.find_id_name(arg) {
            Some(n) => {
                self.print_id(n, depth, o.internal, o.tree);
            }
            // (`read_identifier_or_context_variable`)
            None if is_id_token(arg) => {
                self.print(&format!("There is no identifier {}.\n", arg.to_uppercase()));
            }
            None => {
                if let Some(t) = arg.strip_prefix('@') {
                    // semantic memory: all of it, or one LTI (by number or alias)
                    let d = self.k.smem();
                    let n = if t.is_empty() {
                        None
                    } else {
                        let k = t.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u64>().unwrap_or(0);
                        let n = if k != 0 { Some(k).filter(|k| d.ltis.contains(k)) } else { d.cli_lti(&crate::parse::CliVal::Alias(t.to_string())) };
                        if n.is_none() {
                            self.print(&format!("LTI {} not found in semantic memory.", arg));
                            return;
                        }
                        n
                    };
                    self.smem_params.connected = true;
                    let s = match n {
                        None => self.k.smem().print_store(),
                        Some(n) => self.k.smem().print_object(n, depth.max(0) as u64),
                    };
                    self.print(&s);
                    return;
                }
                match self.pm.iter().find(|p| p.name == *arg).map(|p| p.full()) {
                    Some(p) => self.print_one_production(&p, !o.name, o.internal, o.filename),
                    None => self.print(&format!("No production named {}\n", arg)),
                }
            }
        }
    }

    /// `print --filename`: the file a rule was sourced from.
    fn print_file_of(&mut self, name: &str, full: bool) {
        let f = self.pm.iter().find(|p| p.name == name).map_or(0, |p| p.file);
        let f = if f == 0 { "_unknown_" } else { &self.src_files[f as usize - 1] };
        let t = if full { format!("# source file: {}\n", f) } else { format!("{}: ", f) };
        self.print(&t);
    }

    /// `print_gds`: the elements in a goal dependency set, then each goal's set.
    fn print_gds(&mut self) {
        const RULE: &str = "************************************************************\n";
        let k = &self.k;
        let mut o = String::from("********************* Current GDS **************************\nstepping thru all wmes in rete, looking for any that are in a gds...\n");
        for (w, _, h) in k.wm_view() {
            let g = k.wmes.get(h).gds;
            if g != NIL {
                match k.gdss.get(g).goal {
                    NIL => o.push_str("  Old GDS value "),
                    s => o.push_str(&format!("  For Goal  {}  ", k.sname(&k.ssym(s)))),
                }
                o.push_str(&self.wme_plain(&w));
                o.push('\n');
            }
        }
        o.push_str(RULE);
        for g in k.goal_stack() {
            o.push_str(&format!("  For Goal  {}  ", k.sname(&k.ssym(g))));
            match k.idd(g).gds {
                NIL => o.push_str(": No GDS for this goal.\n"),
                d => {
                    o.push('\n');
                    let mut w = k.gdss.get(d).wmes.first;
                    while w != NIL {
                        o.push_str(&format!("                {}\n", self.wme_plain(&k.view_wme(w))));
                        w = k.wmes.get(w).glink.next;
                    }
                }
            }
        }
        o.push_str(RULE);
        self.print(&o);
    }

    /// An element with its timetag.
    fn wme_plain(&self, w: &Wme) -> String {
        format!("({}: {} ^{} {}{})", self.disp_tt(w), self.k.gname(w.id), self.k.sname(&w.attr), self.k.sname(&w.val), if w.acc { " +" } else { "" })
    }

    /// `do_print_for_production`.
    fn print_one_production(&mut self, p: &crate::syntax::Production, full: bool, internal: bool, file: bool) {
        if file {
            self.print_file_of(&p.name, full || internal);
        }
        let p = &self.rl_view(p);
        if full || internal {
            let t = self.production_text(p, internal);
            self.print(&t);
        } else {
            let mut t = format!("{} ", crate::sym::Sym::Str(crate::sym::IStr::from(p.name.clone())).to_soar());
            // (a Soar-RL rule also shows its update count and value)
            if rl_valid_prod(p) {
                t.push_str(&self.rl_rule_info(p));
            }
            self.print(&t);
        }
        self.print("\n");
    }

    /// `print_stack_trace`.
    fn print_stack(&mut self, states: bool, ops: bool) {
        let dc = self.soar_dc().to_string();
        for g in self.k.goal_stack() {
            let lv = self.k.idd(g).level as usize;
            let ind = 3 * (lv - 1);
            let level = (lv as i64 - 1).to_string();
            let gname = self.k.gname(self.k.idd(g).gnum);
            if states {
                let (a, i) = (self.k.values_of(g, self.k.pre.attribute), self.k.values_of(g, self.k.pre.impasse));
                let what = match (&a, &i) {
                    (Some(a), Some(i)) => format!("({} {})", a, i),
                    _ => String::new(),
                };
                // (`print_stack_trace_xml`: the command's structured result)
                let mut e = crate::xml::XEl::new("state").att("stack_level", &level).att("decision_cycle_count", &dc).att("current_state_id", &gname);
                if let (Some(a), Some(i)) = (&a, &i) {
                    e = e.att("impasse_object", a).att("impasse_type", i);
                }
                self.print_xml.push(e);
                let s = format!("      : {}==>S: {} {}\n", " ".repeat(ind), gname, what);
                self.print(&s);
            }
            if ops {
                let op = self.k.selected_op(g);
                if op != crate::kernel::list::NIL {
                    let on = self.k.sname(self.k.syms.sym(op));
                    let name = self.k.values_of(op, self.k.pre.name);
                    let mut e = crate::xml::XEl::new("operator").att("stack_level", &level).att("decision_cycle_count", &dc).att("current_operator_id", &on);
                    if let Some(n) = &name {
                        e = e.att("name", n);
                    }
                    self.print_xml.push(e);
                    let tail = name.map(|n| format!("({})", n)).unwrap_or_default();
                    let s = format!("      : {}   O: {} {}\n", " ".repeat(ind), on, tail);
                    self.print(&s);
                }
            }
        }
    }

    /// `print_wme`: `(timetag: id ^attr value [+])`.
    /// `read_pattern_component`: `Ok(None)` for `*`, `Ok(Some(sym))` (NIL when Soar finds no
    /// such symbol), or the error text.
    fn pattern_component(&self, t: &str) -> Result<Option<crate::kernel::sym::Sym>, String> {
        use crate::kernel::list::NIL;
        if t == "*" {
            return Ok(None);
        }
        if t.starts_with('<') && t.ends_with('>') && t.len() > 2 {
            return match self.read_context_id(t) {
                Ok(g) => Ok(Some(self.k.gsym(g))),
                Err(m) => Err(m),
            };
        }
        if t.is_empty() || t == "^" || t == ")" || t == "(" {
            return Err("Expected identifier or constant in wme pattern\n".into());
        }
        if is_id_token(t) {
            return Ok(Some(self.k.find_id_name(t).map(|g| self.k.gsym(g)).unwrap_or(NIL)));
        }
        Ok(Some(self.k.syms.find(&crate::parse::const_of(t))))
    }

    /// `print_symbol` for a wme pattern (`read_pattern_and_get_matching_wmes`).
    fn print_pattern(&mut self, pat: &str, depth: i64, internal: bool, tree: bool, exact: bool) {
        use crate::kernel::list::NIL;
        // (the pattern's lexemes: parentheses and `^` stand alone)
        let mut toks: Vec<String> = vec![];
        let mut cur = String::new();
        for c in pat.chars() {
            if c == '(' || c == ')' || c == '^' || c.is_whitespace() {
                if !cur.is_empty() {
                    toks.push(std::mem::take(&mut cur));
                }
                if !c.is_whitespace() {
                    toks.push(c.to_string());
                }
            } else {
                cur.push(c);
            }
        }
        if !cur.is_empty() {
            toks.push(cur);
        }
        let mut it = toks.iter().map(|s| s.as_str()).peekable();
        let first = it.next().unwrap_or("");
        if first != "(" {
            self.print(&format!("Expected '(' to begin wme pattern not string '{}'\n", first));
            return;
        }
        let id = match self.pattern_component(it.next().unwrap_or("")) {
            Ok(x) => x,
            Err(m) => return self.print(&m),
        };
        if it.next() != Some("^") {
            return self.print("Expected ^ in wme pattern\n");
        }
        let attr = match self.pattern_component(it.next().unwrap_or("")) {
            Ok(x) => x,
            Err(m) => return self.print(&m),
        };
        let val = match self.pattern_component(it.next().unwrap_or("")) {
            Ok(x) => x,
            Err(m) => return self.print(&m),
        };
        let mut acc = false;
        if it.peek() == Some(&"+") {
            acc = true;
            it.next();
        }
        if it.next() != Some(")") {
            return self.print("Expected ')' to end wme pattern\n");
        }
        let m = |p: Option<crate::kernel::sym::Sym>, s: crate::kernel::sym::Sym| match p {
            None => true,
            Some(x) => x != NIL && x == s,
        };
        // (`push` onto the list: the last element of all_wmes_in_rete first)
        let mut ws: Vec<u32> = vec![];
        let mut w = self.k.all_wmes.first;
        while w != NIL {
            let x = self.k.wmes.get(w);
            if m(id, x.id) && m(attr, x.attr) && m(val, x.val) && acc == x.acc {
                ws.push(w);
            }
            w = x.rete.next;
        }
        ws.reverse();
        if exact {
            let mut groups: Vec<(u64, Vec<u32>)> = vec![];
            for &w in &ws {
                let g = self.k.idd(self.k.wmes.get(w).id).gnum;
                match groups.iter_mut().find(|x| x.0 == g) {
                    Some(x) => x.1.push(w),
                    None => groups.push((g, vec![w])),
                }
            }
            for (g, ws) in groups {
                let mut o = String::new();
                if !internal {
                    o.push_str(&format!("({}", self.k.gname(g)));
                }
                for w in ws {
                    let v = self.k.view_wme(w);
                    if internal {
                        o.push_str(&self.wme_internal(&v));
                        o.push('\n');
                    } else {
                        o.push_str(&format!(" ^{} {}{}", self.k.sname(&v.attr), self.k.sname(&v.val), if v.acc { " +" } else { "" }));
                    }
                }
                if !internal {
                    o.push_str(")\n");
                }
                self.print(&o);
            }
            return;
        }
        for w in ws {
            let v = self.k.view_wme(w);
            if internal && depth == 0 {
                let s = self.wme_internal(&v);
                self.print(&s);
                self.print("\n");
            } else {
                self.print_id(v.id, depth, internal, tree);
            }
        }
    }

    pub(super) fn wme_internal(&self, w: &Wme) -> String {
        let tt = self.disp_tt(w);
        format!(
            "({}: {} ^{} {}{}{})",
            tt,
            self.k.gname(w.id),
            self.k.sname(&w.attr),
            self.k.sname(&w.val),
            self.k.wma_suffix_by_tt(tt).unwrap_or_default(),
            if w.acc { " +" } else { "" }
        )
    }

    /// An identifier's augmentations as Soar lists them: each list (impasse and input
    /// elements, a slot's elements, its acceptable-preference elements) holds the newest first,
    /// and the list is sorted stably by the printed attribute (`compare_attr`).
    pub(super) fn augs_sorted(&self, wm: &WmIx, n: u64) -> Vec<Wme> {
        let mut res: Vec<Wme> = wm.get(&n).cloned().unwrap_or_default();
        // (attribute name, acceptable flag, newest timetag first; stable)
        res.sort_by_cached_key(|w| (self.k.sname(&w.attr), w.acc, std::cmp::Reverse(self.disp_tt(w))));
        res
    }

    /// `do_print_for_identifier`: mark depths, then print.
    pub fn print_id(&mut self, n: u64, depth: i64, intern: bool, tree: bool) {
        // (working memory indexed by identifier, in `wm_view` order)
        let mut wm: WmIx = HashMap::new();
        for (w, _, _) in self.k.wm_view() {
            wm.entry(w.id).or_default().push(w);
        }
        let mut marks: HashMap<u64, i64> = HashMap::new();
        self.mark_depths(&wm, n, depth, &mut marks);
        let mut printed: HashMap<u64, ()> = HashMap::new();
        self.print_augs(&wm, n, depth, depth, intern, tree, &marks, &mut printed);
    }

    /// `mark_depths_augs_of_id`: each identifier reachable from `n` gets the most depth left
    /// on any path to it (`depth` less its shortest distance). Soar's recursive walk revisits an
    /// identifier each time it finds a shorter path; a breadth-first walk over the index visits
    /// each once, which keeps `print` fast when identifiers link to each other.
    pub(super) fn mark_depths(&self, wm: &WmIx, n: u64, depth: i64, marks: &mut HashMap<u64, i64>) {
        let mut q = std::collections::VecDeque::new();
        marks.insert(n, depth);
        q.push_back((n, depth));
        while let Some((id, d)) = q.pop_front() {
            if d <= 1 {
                continue;
            }
            for w in wm.get(&id).map(|v| v.as_slice()).unwrap_or(&[]) {
                for y in [&w.attr, &w.val] {
                    if let Sym::Id(m) = y {
                        if marks.get(m).map_or(true, |&old| old < d - 1) {
                            marks.insert(*m, d - 1);
                            q.push_back((*m, d - 1));
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn print_augs(
        &mut self,
        wm: &WmIx,
        n: u64,
        depth: i64,
        maxdepth: i64,
        intern: bool,
        tree: bool,
        marks: &HashMap<u64, i64>,
        printed: &mut HashMap<u64, ()>,
    ) {
        if printed.contains_key(&n) {
            return;
        }
        let md = marks.get(&n).copied().unwrap_or(depth);
        if md > depth {
            return;
        }
        let depth = md;
        let indent = ((maxdepth - depth) * 2).max(0) as usize;
        printed.insert(n, ());
        let list = self.augs_sorted(wm, n);
        let ids = |w: &Wme| -> Vec<u64> {
            let mut v = vec![];
            if let Sym::Id(m) = w.attr {
                v.push(m);
            }
            if let Sym::Id(m) = w.val {
                v.push(m);
            }
            v
        };
        if tree {
            for w in &list {
                self.print(&" ".repeat(indent));
                let s = if intern {
                    self.wme_internal(w)
                } else {
                    format!("({} ^{} {}{})", self.k.gname(w.id), self.k.sname(&w.attr), self.k.sname(&w.val), if w.acc { " +" } else { "" })
                };
                self.print(&s);
                self.print("\n");
                if depth > 1 {
                    for m in ids(w) {
                        self.print_augs(wm, m, depth - 1, maxdepth, intern, tree, marks, printed);
                    }
                }
            }
        } else {
            if intern {
                for w in &list {
                    self.print(&" ".repeat(indent));
                    let s = self.wme_internal(w);
                    self.print(&s);
                    self.print("\n");
                }
            } else if !list.is_empty() {
                // (`xml_object` for each element: the command's structured result)
                let mut obj = crate::xml::XEl::new("id").att("id", &self.k.gname(n));
                for w in &list {
                    let mut e = crate::xml::XEl::new("wme").att("id", &self.k.gname(w.id)).att("attr", &self.k.sname(&w.attr)).att("value", &self.k.sname(&w.val));
                    e = e.att("valtype", crate::agent::trace::valtype(&w.val));
                    e = e.att("tag", &self.disp_tt(w).to_string());
                    if w.acc {
                        e = e.att("preference", "+");
                    }
                    obj = obj.kid(e);
                }
                self.print_xml.push(obj);
                self.print(&" ".repeat(indent));
                let head = format!("({}", self.k.gname(n));
                self.print(&head);
                for w in &list {
                    // (`to_string(true, true)`: an identifier linked to long-term memory shows its link)
                    let lti = |y: &Sym| -> String {
                        let t = self.k.sname(y);
                        match y {
                            Sym::Id(n) => match self.k.syms.get(self.k.gsym(*n)).lti {
                                0 => t,
                                k => format!("{} (@{})", t, k),
                            },
                            _ => t,
                        }
                    };
                    let buf = format!(" ^{} {}{}", lti(&w.attr), lti(&w.val), if w.acc { " +" } else { "" });
                    // Soar counts columns from 1
                    if self.col + 1 + buf.chars().count() >= 80 {
                        self.fresh_line();
                        self.print(&" ".repeat(indent + 6));
                    }
                    self.print(&buf);
                }
                self.print(")\n");
            }
            if depth > 1 {
                for w in &list {
                    for m in ids(w) {
                        self.print_augs(wm, m, depth - 1, maxdepth, intern, tree, marks, printed);
                    }
                }
            }
        }
    }
}

/// Working memory by identifier.
pub(super) type WmIx = HashMap<u64, Vec<Wme>>;

fn is_id_token(t: &str) -> bool {
    let mut cs = t.chars();
    matches!(cs.next(), Some(c) if c.is_ascii_alphabetic()) && t.len() > 1 && t[1..].chars().all(|c| c.is_ascii_digit())
}


impl Agent {
    /// `get_context_var_info`: `None` when `v` is not a context variable,
    /// else the current value of the slot it names (if any).
    pub fn context_var(&self, v: &str) -> Option<Option<Sym>> {
        let gs = self.k.goal_stack();
        let up = match v {
            "<s>" | "<o>" => 0,
            "<ss>" | "<so>" => 1,
            "<sss>" | "<sso>" => 2,
            "<ts>" | "<to>" => gs.len().saturating_sub(1),
            _ => return None,
        };
        let op = v.ends_with("o>");
        let g = match gs.len().checked_sub(1 + up).map(|i| gs[i]) {
            Some(g) => g,
            None => return Some(None),
        };
        if op {
            let o = self.k.selected_op(g);
            return Some(if o == crate::kernel::list::NIL { None } else { Some(self.k.syms.sym(o).clone()) });
        }
        Some(Some(Sym::Id(self.k.idd(g).gnum)))
    }

    /// `read_identifier_or_context_variable` for a variable token: the id,
    /// or the message Soar prints.
    pub fn read_context_id(&self, v: &str) -> Result<u64, String> {
        match self.context_var(v) {
            None => Err("Expected identifier (or context variable)\n".into()),
            Some(None) => Err(format!("There is no current {}.\n", v)),
            Some(Some(Sym::Id(n))) => Ok(n),
            Some(Some(y)) => Err(format!("The current {} ({}) is not an identifier.\n", v, self.k.sname(&y))),
        }
    }

    /// An element's timetag.
    pub fn disp_tt(&self, w: &Wme) -> u64 {
        let stamp = (self.k.current_timetag, self.k.num_wmes_in_rete, self.k.wme_removal_count, self.k.init_count);
        let mut c = self.tt_cache.borrow_mut();
        if c.as_ref().map(|x| x.0) != Some(stamp) {
            let m: HashMap<Wme, u64> = self.k.wm_view().into_iter().map(|x| (x.0, x.1)).collect();
            *c = Some((stamp, m));
        }
        c.as_ref().unwrap().1.get(w).copied().unwrap_or(0)
    }
}
