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
use crate::kernel::fx::{FxMap as HashMap, FxSet as HashSet};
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
    /// A variable got its name here.
    named: bool,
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
        self.named = true;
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
    /// A variable that only the actions have.
    fn new_var(&mut self, i: u64) -> Result<String, String> {
        let i = i as usize;
        if i > 100_000 {
            return Err("a variable's number is too large".into());
        }
        while self.unbound.len() <= i {
            let v = self.fresh('n');
            self.unbound.push(v);
        }
        Ok(self.unbound[i].clone())
    }
    /// A value that is no function call.
    fn plain(&mut self, v: &FVal) -> Result<Option<RVal>, String> {
        Ok(Some(match v {
            FVal::Sym(s) => RVal::Sym(s.clone()),
            FVal::Loc(f, up) => RVal::Var(self.at(*f, *up)?),
            FVal::Unbound(i) => RVal::Var(self.new_var(*i)?),
            FVal::Call(..) => return Ok(None),
        }))
    }
    /// The actions as the parser makes them of their text, each with its kind of preference.
    /// `None`: one is of a kind that is left to the parser.
    fn plain_acts(&mut self, acts: &[FAct]) -> Result<Option<Vec<(Action, u8)>>, String> {
        let mut out = Vec::with_capacity(acts.len());
        for a in acts {
            let FAct::Make { id, attr, value, ty, referent, .. } = a else { return Ok(None) };
            let (Some(RVal::Var(id)), Some(attr), Some(value)) = (self.plain(id)?, self.plain(attr)?, self.plain(value)?) else { return Ok(None) };
            let r = match referent {
                Some(r) => match self.plain(r)? {
                    Some(r) => Some(r),
                    None => return Ok(None),
                },
                None => None,
            };
            use PrefKind::*;
            let op = matches!(&attr, RVal::Sym(Sym::Str(s)) if s == "operator");
            let act = match (op, *ty, r) {
                (false, 0, None) => Action::Make(id, attr, value),
                (false, 2, None) => Action::Remove(id, attr, value),
                (true, k @ (0..=3 | 5 | 7 | 8), None) => {
                    let k = [Acceptable, Require, Reject, Prohibit, Acceptable, UnaryIndiff, Acceptable, Best, Worst][k as usize];
                    Action::Pref(id, value, k, None, None)
                }
                (true, k @ (9 | 11 | 12), Some(r @ RVal::Var(_))) => Action::Pref(id, value, [BinaryIndiff, Better, Worse][(k as usize).saturating_sub(10)], Some(r), None),
                (true, 13, Some(RVal::Sym(n @ (Sym::Int(_) | Sym::Float(_))))) => Action::Pref(id, value, NumericIndiff, None, Some(n)),
                _ => return Ok(None),
            };
            out.push((act, *ty));
        }
        Ok(Some(out))
    }
    fn val(&mut self, v: &FVal) -> Result<String, String> {
        Ok(match v {
            FVal::Sym(s) => text_of(s),
            FVal::Loc(f, up) => format!("<{}>", self.at(*f, *up)?),
            FVal::Unbound(i) => format!("<{}>", self.new_var(*i)?),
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

/// The sign of each kind of preference (`PreferenceType`).
const PREFS: [&str; 14] = [" +", " !", " -", " ~", " @", " =", " &", " >", " <", " =", " &", " >", " <", " ="];

/// Writes the text of a rule whose conditions and actions are of the common kinds, and notes its
/// constants as the loader of a text does. Each method is `false` for what it leaves to the
/// parser: a file can hold what no text says.
struct Plain<'a> {
    out: String,
    consts: &'a mut dyn FnMut(&Sym),
}

impl Plain<'_> {
    fn var(&mut self, v: &str) -> bool {
        self.out.push('<');
        self.out.push_str(v);
        self.out.push('>');
        crate::parse::sym_chars(v)
    }
    fn sym(&mut self, s: &Sym) -> bool {
        use std::fmt::Write;
        match s {
            Sym::Str(t) => {
                let t: &str = t;
                let letter = t.as_bytes().first().is_some_and(|c| c.is_ascii_alphabetic());
                if letter && t.bytes().all(|c| c.is_ascii_alphabetic()) {
                    self.out.push_str(t);
                } else {
                    let plain = |c: u8| c.is_ascii_alphanumeric() || b" -_*$%&/?:+!.,;()".contains(&c);
                    if !t.bytes().any(|c| c.is_ascii_alphanumeric()) || !t.bytes().all(plain) {
                        return false;
                    }
                    if crate::sym::needs_quote(t) {
                        self.out.push('|');
                        self.out.push_str(t);
                        self.out.push('|');
                    } else if letter && crate::parse::sym_chars(t) {
                        self.out.push_str(t);
                    } else {
                        return false;
                    }
                }
                if t == "sp" {
                    return true;
                }
            }
            Sym::Int(i) => write!(self.out, "{}", i).unwrap(),
            Sym::Float(b) if f64::from_bits(*b).is_finite() => self.out.push_str(&text_of(s)),
            _ => return false,
        }
        (self.consts)(s);
        true
    }
    fn term(&mut self, t: &Term) -> bool {
        match t {
            Term::Var(v) => self.var(v),
            Term::Sym(s) => self.sym(s),
        }
    }
    fn test(&mut self, t: &Test) -> bool {
        if t.len() > 1 {
            self.out.push_str("{ ");
        }
        for (i, s) in t.iter().enumerate() {
            if i > 0 {
                self.out.push(' ');
            }
            let ok = match s {
                STest::Var(v) => self.var(v),
                STest::Const(c) => self.sym(c),
                STest::Rel(r, x) => {
                    self.out.push_str(r.to_soar());
                    if *r == RelOp::ConstMatch {
                        (self.consts)(&Sym::Str("$$".into()));
                    }
                    self.out.push(' ');
                    self.term(x)
                }
                STest::Disj(v) if !v.is_empty() => {
                    self.out.push_str("<<");
                    let ok = v.iter().all(|c| {
                        self.out.push(' ');
                        self.sym(c)
                    });
                    self.out.push_str(" >>");
                    ok
                }
                _ => false,
            };
            if !ok {
                return false;
            }
        }
        if t.len() > 1 {
            self.out.push_str(" }");
        }
        !t.is_empty()
    }
    fn cond(&mut self, c: &RC) -> bool {
        match c {
            RC::Pos(p) | RC::Neg(p) => {
                self.out.push_str(if matches!(c, RC::Neg(_)) { " -(" } else { " (" });
                if p.goal {
                    self.out.push_str("state ");
                    (self.consts)(&Sym::Str("state".into()));
                }
                if !matches!(p.id.as_slice(), [STest::Var(_)]) || !self.test(&p.id) {
                    return false;
                }
                self.out.push_str(" ^");
                if !self.test(&p.attr) {
                    return false;
                }
                self.out.push(' ');
                if !self.test(&p.val) {
                    return false;
                }
                self.out.push_str(if p.acc { " +)\n" } else { ")\n" });
                true
            }
            RC::Ncc(v) => {
                self.out.push_str(" -{\n");
                let ok = !v.is_empty() && v.iter().all(|c| self.cond(c));
                self.out.push_str(" }\n");
                ok
            }
        }
    }
    fn val(&mut self, v: &RVal) -> bool {
        match v {
            RVal::Var(v) => self.var(v),
            RVal::Sym(s) => self.sym(s),
            RVal::Call(..) => false,
        }
    }
    fn act(&mut self, a: &Action, ty: u8) -> bool {
        let op = RVal::Sym(Sym::Str("operator".into()));
        let (id, attr, v, r) = match a {
            Action::Make(i, a, v) | Action::Remove(i, a, v) => (i, a, v, None),
            Action::Pref(i, v, _, r, n) => (i, &op, v, r.clone().or(n.clone().map(RVal::Sym))),
            _ => return false,
        };
        self.out.push_str(" (");
        if !self.var(id) {
            return false;
        }
        self.out.push_str(" ^");
        if !self.val(attr) {
            return false;
        }
        self.out.push(' ');
        if !self.val(v) {
            return false;
        }
        self.out.push_str(PREFS[ty as usize]);
        if let Some(r) = r {
            self.out.push(' ');
            if !self.val(&r) {
                return false;
            }
        }
        self.out.push_str(")\n");
        true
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

/// The rule and its text, if it is made of what is most common (`Plain`): then it does not have to be
/// written and parsed.
fn plain_rule(p: &FProd, ty: ProdType, rcs: &[RC], acts: Vec<(Action, u8)>, consts: &mut dyn FnMut(&Sym)) -> Option<(Production, String)> {
    let doc_ok = |d: &String| d.bytes().all(|c| (b' '..=b'~').contains(&c) && c != b'"' && c != b'\\');
    let name_ok = crate::parse::sym_chars(&p.name) && p.name.as_bytes()[0].is_ascii_alphabetic() && crate::parse::soar_name_ok(&p.name);
    if ty == ProdType::Template || !name_ok || !p.extra.evidence.is_empty() || !p.doc.iter().all(doc_ok) || (ty == ProdType::Chunk && !cfg!(feature = "chunking")) {
        return None;
    }
    // (the constants are noted only once the whole rule is known to be plain)
    let mut seen: Vec<Sym> = vec![];
    let mut note = |s: &Sym| seen.push(s.clone());
    let mut w = Plain { out: head(p, ty), consts: &mut note };
    if !rcs.iter().all(|c| w.cond(c)) {
        return None;
    }
    w.out.push_str("-->\n");
    if !acts.iter().all(|(a, k)| w.act(a, *k)) {
        return None;
    }
    let text = w.out;
    crate::config::tok_const(&crate::parse::Tok::Sym(p.name.as_str().into()), &mut |y| consts(&y));
    seen.iter().for_each(consts);
    let meta = crate::parse::ProdMeta { doc: p.doc.clone(), default: ty == ProdType::Default, interrupt: p.extra.interrupt, ..Default::default() };
    crate::parse::set_prod_meta(&p.name, meta);
    let rule = Production {
        name: p.name.clone(),
        conds: vec![],
        acts: acts.into_iter().map(|a| a.0).collect(),
        lits: vec![],
        support: [None, Some(true), Some(false)].get(p.support as usize).copied().flatten(),
        template: false,
        chunk: ty == ProdType::Chunk,
        src: Default::default(),
    };
    Some((rule, text))
}

/// A rule's text up to its conditions.
fn head(p: &FProd, ty: ProdType) -> String {
    let mut t = String::with_capacity(256);
    t.push_str(&p.name);
    t.push('\n');
    if let Some(d) = &p.doc {
        t.push_str(&format!(" \"{}\"\n", d.replace('\\', "\\\\").replace('"', "\\\"")));
    }
    let flags = [
        (ty == ProdType::Default, " :default\n"),
        (ty == ProdType::Chunk, " :chunk\n"),
        (ty == ProdType::Template, " :template\n"),
        (p.support == 1, " :o-support\n"),
        (p.support == 2, " :i-support\n"),
        (p.extra.interrupt, " :interrupt\n"),
    ];
    flags.iter().filter(|f| f.0).for_each(|f| t.push_str(f.1));
    t
}

/// `parse`: only by way of the text, as every rule can go. (The conditions of `Ready::rule` are
/// not read: `rcs` has them.)
fn ready(p: &FProd, conds: &[Rc<C>], parse: bool, consts: &mut dyn FnMut(&Sym)) -> Result<Ready, String> {
    let mut names: Vec<Names> = p.names.clone().unwrap_or_else(|| vec![Names::default(); count(conds)]);
    names.reverse();
    let mut used: HashSet<String> = names.iter().flatten().flatten().cloned().collect();
    used.extend(p.unbound.iter().cloned());
    let mut b = Rebuild { names, vars: vec![], unbound: p.unbound.clone(), used, last: HashMap::default(), above: vec![], seen: 0, unlinked: vec![], named: false };
    let ty = match p.ty {
        0 => ProdType::User,
        1 => ProdType::Default,
        2 => ProdType::Chunk,
        4 => ProdType::Template,
        _ => return Err("it is a justification".into()),
    };
    // (again if something got a name on the way: what came before it lacks that name)
    let (mut rcs, mut plain, mut acts) = (vec![], None, vec![]);
    for _ in 0..2 {
        (b.seen, b.above, b.unlinked, b.named) = (0, vec![], vec![], false);
        b.vars.clear();
        rcs = b.conds(conds)?;
        plain = if parse { None } else { b.plain_acts(&p.acts)? };
        if plain.is_none() {
            acts = p.acts.iter().map(|a| b.act(a, &p.extra.evidence)).collect::<Result<Vec<_>, _>>()?;
        }
        if !b.named {
            break;
        }
    }
    turn(&mut rcs);
    if let Some(a) = plain {
        if let Some((rule, text)) = plain_rule(p, ty, &rcs, a, consts) {
            return Ok(Ready { rule, text, ty, rcs, unlinked: b.unlinked });
        }
        acts = p.acts.iter().map(|a| b.act(a, &p.extra.evidence)).collect::<Result<Vec<_>, _>>()?;
    }
    let mut t = head(p, ty);
    rcs.iter().for_each(|c| cond_text(c, &mut t));
    t.push_str("-->\n");
    acts.iter().for_each(|a| t.push_str(&format!(" {}\n", a)));
    let (_, r) = crate::parse::parse_rule_block(t.as_bytes(), false, &mut |t| crate::config::tok_const(t, &mut |y| consts(&y)));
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
        let mut out = HashMap::default();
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
                let mut own: HashMap<String, String> = HashMap::default();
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
                let mut given = HashSet::default();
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
                names_of(&rcs, &|v| name(v), &mut free, &mut HashSet::default(), &mut 0, &mut names);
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
        let mut known: HashSet<Sym> = HashSet::default();
        let mut names = HashSet::default();
        let mut add = vec![];
        for (mut p, conds) in rules {
            p.extra = extra.remove(&p.name).unwrap_or_default();
            let r = if names.insert(p.name.clone()) {
                let mut note = |y: &Sym| {
                    if !known.contains(y) {
                        known.insert(y.clone());
                        consts.push(y.clone());
                    }
                };
                ready(&p, &conds, false, &mut note)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A rule that is not written and parsed is the same as one that is: its text, actions, notes and
    /// constants, and a rule that the parser is left to is one with something it is needed for.
    #[test]
    fn plain_rules_are_the_parsed_ones() {
        let rules = [
            (true, r#"{a1b "a doc" (state <s> ^superstate nil ^io.input-link <i>) --> (<s> ^x 1 ^|y z| 2.5 ^S1 |S1| ^foo <f> ^sp sp ^b -3) (<f> ^|1| |2.5| ^<s> x)}"#),
            (true, "{b2b :default (state <s> ^x { <x> > 0 <=> 1.5 << 2.25 a |b c| >> } ^{ <> io <a> } <x>) -(<s> ^y { <> <x> < 0 }) -{(<s> ^f <f>) -{(<f> ^n <x>)}} --> (<s> ^x <x> - ^<a> z)}"),
            (true, "{c3c :i-support (state <s> ^operator <o> + ^operator { <> <o> <p> } + ^v { $$ <v> <v> }) --> (<s> ^operator <o> + ! ~ > < = ^operator <o> > <p> ^operator <o> < <p> ^operator <o> = <p> ^operator <p> = 0.1 ^operator <p> - )}"),
            (true, "{d4d :o-support :interrupt (state <s> ^operator.name go) --> (<s> ^operator <n> + = 2) (<n> ^name |a b|)}"),
            (false, "{e5e (state <s> ^x <x>) --> (<s> ^y (+ <x> 1)) (write |a|)}"),
            (false, "{f6f :template (state <s> ^operator <o> + ^x <x>) --> (<s> ^operator <o> = 0.5)}"),
            (false, "{g7g (state <s> ^x { <x> @+ }) --> (<s> ^y <x>)}"),
            (false, r#"{h8h "a \"b\" c" (state <s> ^x |a\|b|) --> (<s> ^y |#|)}"#),
        ];
        let a = crate::embed::Agent::new();
        for (_, r) in &rules {
            a.execute(&format!("sp {r}")).unwrap();
        }
        let path = std::env::temp_dir().join(format!("soar-plain-{}.rete", std::process::id()));
        a.execute(&format!("save rete-network -s {}", path.display())).unwrap();
        let (top, mut extra) = rf::read(&std::fs::read(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        let mut found = vec![];
        rules_of(top, &mut vec![], &mut found);
        assert_eq!(found.len(), rules.len());
        for (mut p, conds) in found {
            p.extra = extra.remove(&p.name).unwrap_or_default();
            let get = |parse: bool| {
                let mut consts: Vec<Sym> = vec![];
                let r = ready(&p, &conds, parse, &mut |s| {
                    if !consts.contains(s) {
                        consts.push(s.clone());
                    }
                });
                (r.unwrap(), crate::parse::prod_meta(&p.name), consts)
            };
            let (x, y) = (get(false), get(true));
            let plain = rules.iter().find(|r| r.1[1..].starts_with(&p.name)).unwrap().0;
            assert_eq!(x.0.rule.conds.is_empty(), plain, "{}", p.name);
            assert_eq!(x.0.text, y.0.text);
            assert_eq!((&x.0.rule.acts, x.0.rule.support, x.0.rule.template, x.0.rule.chunk), (&y.0.rule.acts, y.0.rule.support, y.0.rule.template, y.0.rule.chunk), "{}", p.name);
            assert!(x.0.rcs == y.0.rcs && x.0.ty == y.0.ty && x.0.unlinked == y.0.unlinked);
            assert_eq!((x.1, x.2), (y.1, y.2), "{}", p.name);
        }
    }
}
