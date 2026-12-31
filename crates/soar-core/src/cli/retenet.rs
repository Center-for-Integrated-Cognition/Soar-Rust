//! `save rete-network` and `load rete-network` (`DoReteNet`), and the statistics of the Rete
//! and of memory (`stats --rete`, `stats --memory`). The file's format is in
//! `kernel::retefile`. A rule of a file becomes text again, which production memory keeps as
//! it does a sourced rule's, and its network is built as the file has it.

use super::prodprint::PC;
use super::{Agent, PmRule, RuleText};
use crate::kernel::core::ProdType;
use crate::kernel::list::NIL;
use crate::kernel::rete::{Kind, RC};
use crate::kernel::retefile::{self as rf, Arg, Extra, FAct, FNode, FProd, FVal, Join, Names};
use crate::sym::{IStr, Sym};
use crate::syntax::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A condition on the way down a file's network.
enum C {
    One { join: Join, hash: Option<(u8, u16)>, neg: bool },
    Ncc(Vec<Rc<C>>),
}

type FileRule = (FProd, Vec<Rc<C>>);

/// The rules of a file's network, in its order, with their conditions.
fn rules_of(nodes: Vec<FNode>, path: &mut Vec<Rc<C>>, out: &mut Vec<FileRule>) {
    fn under(c: C, kids: Vec<FNode>, path: &mut Vec<Rc<C>>, out: &mut Vec<FileRule>) {
        path.push(Rc::new(c));
        rules_of(kids, path, out);
        path.pop();
    }
    for n in nodes {
        match n {
            FNode::Mem(hash, joins) => joins.into_iter().for_each(|(join, kids)| under(C::One { join, hash, neg: false }, kids, path, out)),
            FNode::Mp(hash, join, kids) => under(C::One { join, hash, neg: false }, kids, path, out),
            FNode::Neg(hash, join, kids) => under(C::One { join, hash, neg: true }, kids, path, out),
            FNode::Cnp(k, kids) => {
                let inner = path.split_off(path.len() - k as usize);
                under(C::Ncc(inner.clone()), kids, path, out);
                path.extend(inner);
            }
            FNode::P(p) => out.push((*p, path.clone())),
        }
    }
}

/// A rule of a file made into text and patterns.
struct Rebuild {
    /// The variables each field binds, condition by condition from the first (those of a
    /// conjunctive negation in its place).
    names: Vec<Names>,
    /// A variable that each field read so far is equal to.
    vars: Vec<[Option<String>; 3]>,
    unbound: Vec<String>,
    used: HashSet<String>,
    /// The last number given to a letter's new variable.
    last: HashMap<char, usize>,
    /// The conditions above the one being read, a conjunctive negation as `None`.
    above: Vec<Option<usize>>,
    /// How many simple conditions have been read, and whether each positive one's join was
    /// left-unlinked.
    seen: usize,
    unlinked: Vec<bool>,
}

fn text_of(s: &Sym) -> String {
    rf::float_text(s)
}

impl Rebuild {
    fn fresh(&mut self, letter: char) -> String {
        let l = if letter.is_ascii_alphabetic() { letter.to_ascii_lowercase() } else { 'v' };
        let n = self.last.entry(l).or_default();
        let v = loop {
            *n += 1;
            let v = format!("{}{}", l, n);
            if !self.used.contains(&v) {
                break v;
            }
        };
        self.used.insert(v.clone());
        v
    }
    /// The variable of a field so many levels up (named now if the file does not name it).
    fn at(&mut self, field: u8, up: u16) -> Result<String, String> {
        let i = self.above.len().checked_sub(1 + up as usize).and_then(|i| self.above[i]);
        let Some(i) = i else { return Err("a test refers to a condition that is not there".into()) };
        // (a field that only repeats an earlier variable has no names in the file)
        if let Some(v) = self.vars.get(i).and_then(|v| v[field as usize].clone()) {
            return Ok(v);
        }
        if self.names[i][field as usize].is_empty() {
            let v = self.fresh(['s', 'a', 'v'][field as usize]);
            self.names[i][field as usize].push(v);
        }
        Ok(self.names[i][field as usize][0].clone())
    }
    fn pattern(&mut self, join: &Join, hash: Option<(u8, u16)>) -> Result<Pat, String> {
        let i = self.seen;
        self.seen += 1;
        self.above.push(Some(i));
        let mut goal = false;
        let mut fields: [Test; 3] = Default::default();
        for (f, t) in fields.iter_mut().enumerate() {
            t.extend(join.am.0[f].clone().map(STest::Const));
            t.extend(self.names[i][f].iter().map(|v| STest::Var(v.as_str().into())));
            if let (0, Some((hf, up))) = (f, hash) {
                t.push(STest::Var(self.at(hf, up)?.into()));
            }
        }
        for x in &join.tests {
            let term = match &x.arg {
                Arg::Sym(s) => Some(Term::Sym(s.clone())),
                Arg::Loc(f, up) => Some(Term::Var(self.at(*f, *up)?.into())),
                _ => None,
            };
            let t = match (x.ty, &x.arg, term) {
                (rf::GOAL, ..) => {
                    goal = true;
                    continue;
                }
                (rf::DISJUNCTION, Arg::Disj(v), _) => STest::Disj(v.clone()),
                (rf::SMEM_LINK_UNARY, ..) => STest::Lti(true),
                (rf::SMEM_LINK_UNARY_NOT, ..) => STest::Lti(false),
                (ty, _, Some(term)) => match (ty & 0x0f, term) {
                    (rf::EQUAL, Term::Sym(s)) => STest::Const(s),
                    (rf::EQUAL, Term::Var(v)) => STest::Var(v),
                    (rf::SMEM_LINK, t) => STest::LtiRel(true, t),
                    (rf::SMEM_LINK_NOT, t) => STest::LtiRel(false, t),
                    (k, t) => STest::Rel(rf::RELS.iter().find(|r| r.1 == k).ok_or("a test is of an unknown kind")?.0, t),
                },
                _ => return Err("a test for an impasse is not supported".into()),
            };
            fields[x.field as usize].push(t);
        }
        // (a field that names nothing: Soar gives it a variable too)
        for f in 0..3 {
            if !fields[f].iter().any(|t| matches!(t, STest::Var(_) | STest::Const(_))) {
                let l = match (f, crate::matching::eq_term(&fields[1])) {
                    (0, _) => 's',
                    (1, _) => 'a',
                    (_, Some(Term::Sym(Sym::Str(t)))) => t.chars().next().unwrap_or('v'),
                    _ => 'v',
                };
                if self.names[i][f].is_empty() {
                    let v = self.fresh(l);
                    self.names[i][f].push(v);
                }
                fields[f].insert(0, STest::Var(self.names[i][f][0].as_str().into()));
            }
        }
        self.vars.push([0, 1, 2].map(|f| {
            fields[f].iter().find_map(|t| if let STest::Var(v) = t { Some(v.to_string()) } else { None })
        }));
        let [id, attr, val] = fields;
        Ok(Pat { id, attr, val, acc: join.am.1, goal })
    }
    fn conds(&mut self, cs: &[Rc<C>]) -> Result<Vec<RC>, String> {
        let mut out = vec![];
        for c in cs {
            out.push(match &**c {
                C::One { join, hash, neg } => {
                    let p = self.pattern(join, *hash)?;
                    if *neg {
                        RC::Neg(p)
                    } else {
                        self.unlinked.push(join.unlinked);
                        RC::Pos(p)
                    }
                }
                C::Ncc(v) => {
                    let n = self.above.len();
                    let v = self.conds(v)?;
                    self.above.truncate(n);
                    self.above.push(None);
                    RC::Ncc(v)
                }
            });
        }
        Ok(out)
    }
    fn val(&mut self, v: &FVal) -> Result<String, String> {
        Ok(match v {
            FVal::Sym(s) => text_of(s),
            FVal::Loc(f, up) => format!("<{}>", self.at(*f, *up)?),
            FVal::Unbound(i) => {
                let i = *i as usize;
                if i > 100_000 {
                    return Err("a variable's number is too large".into());
                }
                while self.unbound.len() <= i {
                    let v = self.fresh('n');
                    self.unbound.push(v);
                }
                format!("<{}>", self.unbound[i])
            }
            FVal::Call(f, args) => {
                let mut t = if matches!(f.as_str(), "+" | "-") { f.clone() } else { Sym::Str(f.as_str().into()).to_soar() };
                for a in args {
                    t.push(' ');
                    t.push_str(&self.val(a)?);
                }
                format!("({})", t)
            }
        })
    }
    fn act(&mut self, a: &FAct, evidence: &str) -> Result<String, String> {
        match a {
            FAct::Call(c) => self.val(c),
            FAct::Make { id, attr, value, ty, referent, .. } => {
                const PREFS: [&str; 14] = [" +", " !", " -", " ~", " @", " =", " &", " >", " <", " =", " &", " >", " <", " ="];
                let mut t = format!("({} ^{} {}", self.val(id)?, self.val(attr)?, self.val(value)?);
                t.push_str(PREFS.get(*ty as usize).ok_or("a preference is of an unknown kind")?);
                if let Some(r) = referent {
                    t.push(' ');
                    t.push_str(&self.val(r)?);
                    t.push_str(evidence);
                }
                Ok(t + ")")
            }
        }
    }
}

fn test_text(t: &Test) -> String {
    let one = |s: &STest| match s {
        STest::Const(c) | STest::Rel(_, Term::Sym(c)) | STest::LtiRel(_, Term::Sym(c)) if matches!(c, Sym::Float(_)) => {
            let n = text_of(c);
            match s {
                STest::Rel(r, _) => format!("{} {}", r.to_soar(), n),
                STest::LtiRel(b, _) => format!("{}{}", if *b { "@ " } else { "!@ " }, n),
                _ => n,
            }
        }
        STest::Disj(v) => format!("<< {} >>", v.iter().map(text_of).collect::<Vec<_>>().join(" ")),
        s => s.to_soar(),
    };
    match t.as_slice() {
        [s] => one(s),
        v => format!("{{ {} }}", v.iter().map(one).collect::<Vec<_>>().join(" ")),
    }
}

fn cond_text(c: &RC, out: &mut String) {
    match c {
        RC::Pos(p) | RC::Neg(p) => {
            let neg = if matches!(c, RC::Neg(_)) { "-" } else { "" };
            let state = if p.goal { "state " } else { "" };
            out.push_str(&format!(" {}({}{} ^{} {}{})\n", neg, state, test_text(&p.id), test_text(&p.attr), test_text(&p.val), if p.acc { " +" } else { "" }));
        }
        RC::Ncc(v) => {
            out.push_str(" -{\n");
            v.iter().for_each(|c| cond_text(c, out));
            out.push_str(" }\n");
        }
    }
}

/// A rule of a file, ready to be added.
struct Ready {
    rule: Production,
    text: String,
    ty: ProdType,
    rcs: Vec<RC>,
    unlinked: Vec<bool>,
}

/// The tests of each field of a positive condition in the order in which it keeps them, which
/// is the other way.
fn turn(cs: &mut [RC]) {
    for c in cs {
        match c {
            RC::Pos(p) => [&mut p.id, &mut p.attr, &mut p.val].into_iter().for_each(|t| t.reverse()),
            RC::Neg(_) => {}
            RC::Ncc(v) => turn(v),
        }
    }
}

/// The conditions for `compile_actions`: a place for each level, the positive ones read.
fn levels(rcs: &[RC]) -> Vec<(Option<usize>, Cond)> {
    rcs.iter().map(|c| (None, if let RC::Pos(p) = c { Cond::Pos(p.clone()) } else { Cond::Neg(vec![]) })).collect()
}

fn count(cs: &[Rc<C>]) -> usize {
    cs.iter().map(|c| if let C::Ncc(v) = &**c { count(v) } else { 1 }).sum()
}

fn ready(p: &FProd, conds: &[Rc<C>], tok: &mut dyn FnMut(&crate::parse::Tok)) -> Result<Ready, String> {
    let mut names: Vec<Names> = p.names.clone().unwrap_or_else(|| vec![Names::default(); count(conds)]);
    names.reverse();
    let mut used: HashSet<String> = names.iter().flatten().flatten().cloned().collect();
    used.extend(p.unbound.iter().cloned());
    let mut b = Rebuild { names, vars: vec![], unbound: p.unbound.clone(), used, last: HashMap::new(), above: vec![], seen: 0, unlinked: vec![] };
    let ty = match p.ty {
        0 => ProdType::User,
        1 => ProdType::Default,
        2 => ProdType::Chunk,
        4 => ProdType::Template,
        _ => return Err("it is a justification".into()),
    };
    // (twice: the first time names what the file has no name for)
    let (mut rcs, mut acts) = (vec![], vec![]);
    for _ in 0..2 {
        (b.seen, b.above, b.unlinked) = (0, vec![], vec![]);
        b.vars.clear();
        rcs = b.conds(conds)?;
        acts = p.acts.iter().map(|a| b.act(a, &p.extra.evidence)).collect::<Result<Vec<_>, _>>()?;
    }
    turn(&mut rcs);
    let mut t = format!("{}\n", p.name);
    if let Some(d) = &p.doc {
        t.push_str(&format!(" \"{}\"\n", d.replace('\\', "\\\\").replace('"', "\\\"")));
    }
    let flags = [
        (ty == ProdType::Default, ":default"),
        (ty == ProdType::Chunk, ":chunk"),
        (ty == ProdType::Template, ":template"),
        (p.support == 1, ":o-support"),
        (p.support == 2, ":i-support"),
        (p.extra.interrupt, ":interrupt"),
    ];
    flags.iter().filter(|f| f.0).for_each(|f| t.push_str(&format!(" {}\n", f.1)));
    rcs.iter().for_each(|c| cond_text(c, &mut t));
    t.push_str("-->\n");
    acts.iter().for_each(|a| t.push_str(&format!(" {}\n", a)));
    let (_, r) = crate::parse::parse_rule_block(t.as_bytes(), false, tok);
    Ok(Ready { rule: r?, text: t, ty, rcs, unlinked: b.unlinked })
}

fn pats<'a>(cs: &'a [RC], out: &mut Vec<&'a Pat>) {
    for c in cs {
        match c {
            RC::Pos(p) | RC::Neg(p) => out.push(p),
            RC::Ncc(v) => pats(v, out),
        }
    }
}

fn pc_pats<'a>(cs: &'a [PC], out: &mut Vec<&'a Pat>) {
    for c in cs {
        match c {
            PC::Pat(p, _) => out.push(p),
            PC::Ncc(v) => pc_pats(v, out),
        }
    }
}

/// The variables that the fields of each condition bind (`get_nvn_for_condition_list`), from
/// the first condition. `name` gives a variable its name, `free` one for a field that has no
/// equality test.
fn names_of(cs: &[RC], name: &dyn Fn(&IStr) -> String, free: &mut dyn FnMut(usize, usize) -> String, bound: &mut HashSet<String>, seen: &mut usize, out: &mut Vec<Names>) {
    for c in cs {
        match c {
            RC::Pos(p) | RC::Neg(p) => {
                let mut here = Names::default();
                let mut new = vec![];
                for (f, t) in [&p.id, &p.attr, &p.val].into_iter().enumerate() {
                    for s in t {
                        if let STest::Var(v) = s {
                            let v = name(v);
                            if bound.insert(v.clone()) {
                                here[f].push(v.clone());
                                new.push(v);
                            }
                        }
                    }
                    if !t.iter().any(|s| matches!(s, STest::Var(_) | STest::Const(_))) {
                        here[f].push(free(*seen, f));
                    }
                }
                if matches!(c, RC::Neg(_)) {
                    bound.retain(|v| !new.contains(v));
                }
                *seen += 1;
                out.push(here);
            }
            RC::Ncc(v) => names_of(v, name, free, &mut bound.clone(), seen, out),
        }
    }
}

impl Agent {
    /// The rules in the Rete as a file has them.
    fn net_rules(&mut self) -> HashMap<u32, FProd> {
        let by_name: HashMap<String, usize> = self.pm.iter().enumerate().map(|(i, p)| (p.name.clone(), i)).collect();
        let mut out = HashMap::new();
        for i in 0..self.k.prods.len() as u32 {
            let q = &self.k.prods[i as usize];
            if q.excised || q.p_node == NIL {
                continue;
            }
            let Some(&at) = by_name.get(q.name.as_str()) else { continue };
            let p = self.pm[at].full();
            let ty = self.k.prods[i as usize].ty;
            let rcs = self.k.prods[i as usize].rcs.get().into_owned();
            let (_, unbound) = self.k.compile_actions(&p, &levels(&rcs), ty);
            let meta = crate::parse::prod_meta(&p.name);
            let q = &self.k.prods[i as usize];
            let mut f = FProd {
                name: p.name.clone(),
                doc: meta.doc,
                ty: match ty {
                    ProdType::User => 0,
                    ProdType::Default => 1,
                    ProdType::Chunk => 2,
                    ProdType::Justification => 3,
                    ProdType::Template => 4,
                },
                support: q.declared_support,
                acts: q.actions.iter().map(|a| rf::act_of(&self.k, a)).collect(),
                extra: Extra { interrupt: meta.interrupt, evidence: self.k.conf_text(i).filter(|_| q.rl.rule).map_or(String::new(), |t| t.0) },
                ..Default::default()
            };
            // (a chunk's names are not kept: `discard_chunk_varnames`)
            if ty != ProdType::Chunk {
                let (pcs, map) = self.soar_pcs_named(&p);
                let (mut a, mut b) = (vec![], vec![]);
                pats(&rcs, &mut a);
                pc_pats(&pcs, &mut b);
                // (the two lists go together unless a nested negation is in another order)
                let attr = |p: &Pat| crate::matching::eq_term(&p.attr).filter(|t| matches!(t, Term::Sym(_)));
                if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| attr(x) != attr(y) || x.acc != y.acc) {
                    b.clear();
                }
                // (the reorderer's own variables take the names that `print` shows)
                let mut own: HashMap<String, String> = HashMap::new();
                for (x, y) in a.iter().zip(&b) {
                    for (s, t) in [(&x.id, &y.id), (&x.attr, &y.attr), (&x.val, &y.val)] {
                        if let (Some(Term::Var(s)), Some(Term::Var(t))) = (crate::matching::eq_term(s), crate::matching::eq_term(t)) {
                            if crate::matching::reorder::is_dummy_var(&s) && !crate::matching::reorder::is_dummy_var(&t) {
                                own.insert(s.to_string(), t.to_string());
                            }
                        }
                    }
                }
                let name = |v: &str| match map.get(v).or(own.get(v)) {
                    Some(v) => v.clone(),
                    None if crate::matching::reorder::is_dummy_var(v) => format!("v*{}", v.trim_start_matches('·')),
                    None => v.to_string(),
                };
                let mut used: HashSet<String> = unbound.iter().map(|v| name(v)).collect();
                for t in a.iter().chain(b.iter()).flat_map(|p| [&p.id, &p.attr, &p.val]).flatten() {
                    if let STest::Var(v) = t {
                        used.insert(name(v));
                    }
                }
                let mut given = HashSet::new();
                let mut free = |i: usize, field: usize| {
                    // (as `print` names it, if the two lists of conditions go together)
                    let shown = b.get(i).and_then(|p| match crate::matching::eq_term([&p.id, &p.attr, &p.val][field]) {
                        Some(Term::Var(v)) => Some(v.to_string()),
                        _ => None,
                    });
                    let v = match shown.filter(|v| !given.contains(v) && !a.iter().any(|p| crate::matching::eq_vars(p).iter().any(|x| name(x) == *v))) {
                        Some(v) => v,
                        None => {
                            let l = match attr(a[i]) {
                                Some(Term::Sym(Sym::Str(t))) if field == 2 => t.chars().next().filter(|c| c.is_ascii_alphabetic()).unwrap_or('v'),
                                _ => 'v',
                            };
                            (1..).map(|k| format!("{}*{}", l.to_ascii_lowercase(), k)).find(|v| !used.contains(v)).unwrap()
                        }
                    };
                    used.insert(v.clone());
                    given.insert(v.clone());
                    v
                };
                let mut names = vec![];
                names_of(&rcs, &|v| name(v), &mut free, &mut HashSet::new(), &mut 0, &mut names);
                names.reverse();
                f.names = Some(names);
                f.unbound = unbound.iter().map(|v| name(v)).collect();
            }
            out.insert(i, f);
        }
        out
    }

    /// `save_rete_net`.
    pub(super) fn save_net(&mut self, path: &str) -> Result<String, String> {
        if self.k.prods.iter().any(|p| p.ty == ProdType::Justification && !p.excised && p.p_node != NIL) {
            self.print("Internal error: save_rete_net() with justifications present.\n");
            return Err("Rete save operation failed. (Justifications can't be saved: `init-soar` removes them.)".into());
        }
        let rules = self.net_rules();
        let b = rf::write(&self.k.net_tree(&mut |i| rules.get(&i).cloned().unwrap_or_default()));
        std::fs::write(path, b).map_err(|_| "Open file failed.".to_string())?;
        Ok(String::new())
    }

    /// `load_rete_net`: the agent starts over with the rules of the file alone. (Soar has
    /// already emptied the agent when it finds that it can't read a file; here the file is
    /// read first.)
    pub(super) fn load_net(&mut self, path: &str) -> Result<String, String> {
        let b = std::fs::read(path).map_err(|_| "Open file failed.".to_string())?;
        const FAILED: &str = "Rete load operation failed.";
        let (top, mut extra) = rf::read(&b).map_err(|e| {
            self.print(&e);
            FAILED.to_string()
        })?;
        drop(b);
        let mut rules = vec![];
        rules_of(top, &mut vec![], &mut rules);
        let mut consts: Vec<Sym> = vec![];
        let mut known: HashSet<Sym> = HashSet::new();
        let mut names = HashSet::new();
        let mut add = vec![];
        for (mut p, conds) in rules {
            p.extra = extra.remove(&p.name).unwrap_or_default();
            let r = if names.insert(p.name.clone()) {
                ready(&p, &conds, &mut |t| {
                    crate::config::tok_const(t, &mut |y| {
                        if known.insert(y.clone()) {
                            consts.push(y);
                        }
                    })
                })
            } else {
                Err("its name is used twice".into())
            };
            match r {
                Ok(r) => add.push(r),
                Err(e) => {
                    self.print(&format!("Rule {} can't be read: {}.\n", p.name, e));
                    // (parsing the agent's own rules again brings back what is noted by name)
                    self.pm.iter().filter(|q| names.contains(&q.name)).for_each(|q| drop(q.full()));
                    return Err(FAILED.into());
                }
            }
        }
        self.reinitialize(&mut |a| {
            for i in 0..a.k.prods.len() as u32 {
                if !a.k.prods[i as usize].excised {
                    a.k.excise_production(i);
                }
            }
            let old = std::mem::take(&mut a.pm);
            a.print(&"#".repeat(old.len()));
            old.iter().for_each(|q| a.prod_loaded(&q.name, false));
            a.ord.note_constants(&std::mem::take(&mut consts));
            crate::kernel::rccodec::with_sharing(|| {
                for r in add.drain(..) {
                    // (its notes by name, as the rule it takes the place of may have cleared them)
                    a.prod_loaded(&r.rule.name, true);
                    a.ord.pnet.insert(r.rule.name.clone());
                    let i = a.k.add_production_from_net(&r.rule, levels(&r.rcs), r.ty, r.rcs, r.unlinked);
                    a.sync_prod_flags(i);
                    let text = RuleText::Sp(crate::kernel::rccodec::press_text(&r.text));
                    a.pm.push(PmRule::new(r.rule, Some(text)));
                }
            });
        });
        self.fresh = false;
        Ok(String::new())
    }

    /// `GetReteStats` (the counts of nodes; Soar 9.6.6 is built without the counts of
    /// activations and always prints 0 for them: here the live tokens stand instead).
    pub(super) fn rete_stats(&self) -> String {
        let ns = &self.k.nodes;
        let n = |k: Kind, hashed: bool| ns.iter().filter(|x| x.kind == k && (if k == Kind::Pos { ns[x.parent as usize].hash } else { x.hash }).is_some() == hashed).count();
        let all = |k: Kind| ns.iter().filter(|x| x.kind == k).count();
        let mut rows = vec![];
        for (h, u) in [(false, "unhashed "), (true, "")] {
            rows.push((format!("{}memory", u), n(Kind::Mem, h), n(Kind::Mem, h) + n(Kind::Mp, h)));
        }
        for (h, u) in [(false, "unhashed "), (true, "")] {
            rows.push((format!("{}mem-pos", u), n(Kind::Mp, h), 0));
        }
        for (h, u) in [(false, "unhashed "), (true, "")] {
            rows.push((format!("{}negative", u), n(Kind::Neg, h), n(Kind::Neg, h)));
        }
        for (h, u) in [(false, "unhashed "), (true, "")] {
            rows.push((format!("{}positive", u), n(Kind::Pos, h), n(Kind::Pos, h) + n(Kind::Mp, h)));
        }
        for (t, k) in [("dummy top", Kind::Dummy), ("conj. neg.", Kind::Cn), ("conj. neg. partner", Kind::Cnp), ("production", Kind::P)] {
            rows.push((t.to_string(), all(k), all(k)));
            if k == Kind::Dummy {
                rows.push(("dummy matches".into(), 0, 0));
            }
        }
        let line = "---------------------  ----------  -------------\n";
        let row = |t: &str, a: usize, b: usize| format!("{:>21}  {:>10}  {:>13}\n", t, a, b);
        let mut o = format!("      Node Type            Actual  If no merging\n{}", line);
        rows.iter().for_each(|r| o.push_str(&row(&r.0, r.1, r.2)));
        o.push_str(line);
        o.push_str(&row("Total", rows.iter().map(|r| r.1).sum(), rows.iter().map(|r| r.2).sum()));
        o.push_str(&format!("\nTokens: {}\n", self.k.live_tokens()));
        o
    }

    /// `GetMemoryStats`, of what this kernel keeps.
    pub(super) fn memory_stats(&self) -> String {
        let m = self.k.memory_use();
        let pools: usize = m.pools.iter().map(|p| (p.1 + p.2) * p.3).sum();
        let mut o = String::new();
        for (n, t) in [
            (pools + m.strings + m.tables + m.other, "bytes total memory allocated"),
            (m.strings, "bytes for strings"),
            (m.tables, "bytes for hash tables"),
            (pools, "bytes for various memory pools"),
            (m.other, "bytes for miscellaneous other things"),
        ] {
            o.push_str(&format!("{:>8} {}\n", n, t));
        }
        o.push_str("Memory pool statistics:\n\nPool Name        Used Items  Free Items  Item Size  Total Bytes\n---------------  ----------  ----------  ---------  -----------\n");
        for (name, used, free, size) in &m.pools {
            o.push_str(&format!("{:>15}  {:>10}  {:>10}  {:>9}  {:>11}\n", name, used, free, size, (used + free) * size));
        }
        o.push_str("\n(What the kernel holds; the texts of rules and semantic and episodic memory are not counted.)\n");
        o
    }
}
