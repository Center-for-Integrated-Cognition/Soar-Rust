//! Soar's rete-network files (`save_rete_net`, `load_rete_net`: rete.cpp, section 17), format
//! versions 3 (32-bit counts) and 4 (64-bit): the network as a tree of nodes, each production
//! node with its rule's actions and variable names.
//!
//! What Soar-Rust adds stands after the network, where Soar stops reading (`Extra`).
//! Joins on the value field (`rete value-joins`) are not in Soar's Rete: a file has them as
//! unhashed nodes that test the value.

use super::core::{Kernel, RAction, RhsV};
use super::list::NIL;
use super::rete::{KRef, KTest, Kind};
use crate::sym::Sym as SSym;
use crate::syntax::RelOp;
use std::collections::HashMap;

const MAGIC: &str = "SoarCompactReteNet\n";
const EXTRA: &str = "SoarRustRules1";

const UNHASHED_MEMORY: u8 = 0x02;
const MEMORY: u8 = 0x03;
const UNHASHED_MP: u8 = 0x06;
const MP: u8 = 0x07;
const UNHASHED_NEGATIVE: u8 = 0x08;
const NEGATIVE: u8 = 0x09;
const UNHASHED_POSITIVE: u8 = 0x14;
const POSITIVE: u8 = 0x15;
const CN_PARTNER: u8 = 0x43;
const P_NODE: u8 = 0x44;

/// Kinds of Rete tests: these for a constant, with `VARIABLE` for a bound field.
pub const EQUAL: u8 = 0;
pub const SMEM_LINK: u8 = 7;
pub const SMEM_LINK_NOT: u8 = 8;
pub const VARIABLE: u8 = 0x10;
pub const DISJUNCTION: u8 = 0x20;
pub const GOAL: u8 = 0x30;
pub const IMPASSE: u8 = 0x31;
pub const SMEM_LINK_UNARY: u8 = 0x40;
pub const SMEM_LINK_UNARY_NOT: u8 = 0x41;

/// The kinds of preference `=` with a referent makes.
const INDIFFERENT: u8 = 9;
const NUMERIC: u8 = 13;

/// `test_type_to_relational_test_type`.
pub const RELS: [(RelOp, u8); 7] =
    [(RelOp::Ne, 1), (RelOp::Lt, 2), (RelOp::Gt, 3), (RelOp::Le, 4), (RelOp::Ge, 5), (RelOp::SameType, 6), (RelOp::ConstMatch, 9)];

/// How deep a file's nodes or function calls may nest, and what a file's counts may not pass
/// (a damaged file ends in an error, not in a full stack or memory).
const DEEPEST: usize = 20_000;
const DEEPEST_CALL: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    None,
    Sym(SSym),
    /// (field, levels up)
    Loc(u8, u16),
    Disj(Vec<SSym>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FTest {
    pub ty: u8,
    pub field: u8,
    pub arg: Arg,
}

/// An alpha memory: identifier, attribute and value (`None`: any), and whether for acceptable
/// preferences.
pub type FAm = ([Option<SSym>; 3], bool);

/// A positive or negative node's test of an element.
#[derive(Clone, Debug)]
pub struct Join {
    pub am: FAm,
    /// The tests in the order the rule has them (Soar's list has the last first).
    pub tests: Vec<FTest>,
    pub unlinked: bool,
}

#[derive(Clone, Debug)]
pub enum FNode {
    /// A memory (its hashed field and levels up) with the joins under it.
    Mem(Option<(u8, u16)>, Vec<(Join, Vec<FNode>)>),
    /// Memory and join in one node.
    Mp(Option<(u8, u16)>, Join, Vec<FNode>),
    Neg(Option<(u8, u16)>, Join, Vec<FNode>),
    /// The partner of a conjunctive negation: how many conditions it has; the nodes under the
    /// negation.
    Cnp(u64, Vec<FNode>),
    P(Box<FProd>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum FVal {
    Sym(SSym),
    Call(String, Vec<FVal>),
    Loc(u8, u16),
    Unbound(u64),
}

#[derive(Clone, Debug)]
pub enum FAct {
    Call(FVal),
    Make { id: FVal, attr: FVal, value: FVal, ty: u8, referent: Option<FVal>, support: u8 },
}

/// The variables each field of a condition binds.
pub type Names = [Vec<String>; 3];

#[derive(Clone, Debug, Default)]
pub struct FProd {
    pub name: String,
    pub doc: Option<String>,
    /// `ProductionType`: 0 user, 1 default, 2 chunk, 3 justification, 4 template.
    pub ty: u8,
    pub support: u8,
    pub acts: Vec<FAct>,
    pub unbound: Vec<String>,
    /// For each condition of the rule from the last to the first (those of a conjunctive
    /// negation in its place), the names its fields bind; `None` for a chunk.
    pub names: Option<Vec<Names>>,
    pub extra: Extra,
}

/// What Soar's format has no place for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra {
    pub interrupt: bool,
    /// What a Soar-RL rule's value rests on (`conf_text`).
    pub evidence: String,
}

// ---- writing ----

/// The symbols of a file, numbered from 1: string constants, variables, integers, floats.
#[derive(Default)]
struct Table {
    kinds: [(Vec<String>, HashMap<String, u64>); 4],
}

fn sym_text(s: &SSym) -> (usize, String) {
    match s {
        SSym::Str(t) => (0, t.to_string()),
        SSym::Int(i) => (2, i.get().to_string()),
        SSym::Float(_) => (3, float_text(s)),
        // (only a justification has identifiers, and it can't be saved)
        SSym::Id(n) => (0, format!("#ID{}", n)),
    }
}

/// A float with all its digits, as a number of the rule language.
pub fn float_text(s: &SSym) -> String {
    let SSym::Float(b) = s else { return s.to_soar() };
    let mut t = format!("{}", f64::from_bits(*b));
    if t.bytes().all(|c| c.is_ascii_digit() || c == b'-') {
        t.push_str(".0");
    }
    t
}

struct Writer {
    out: Vec<u8>,
    syms: Table,
    ams: (Vec<FAm>, HashMap<FAm, u64>),
    /// The first pass, which only collects the symbols and alpha memories.
    collect: bool,
}

impl Writer {
    fn b1(&mut self, x: u8) {
        self.out.push(x);
    }
    fn b2(&mut self, x: usize) {
        self.out.extend((x as u16).to_le_bytes());
    }
    fn b8(&mut self, x: u64) {
        self.out.extend(x.to_le_bytes());
    }
    fn text(&mut self, t: &str) {
        self.out.extend(t.bytes().filter(|b| *b != 0));
        self.out.push(0);
    }
    fn named(&mut self, kind: usize, t: &str) {
        if self.collect {
            let (v, m) = &mut self.syms.kinds[kind];
            if !m.contains_key(t) {
                v.push(t.to_string());
                m.insert(t.to_string(), v.len() as u64);
            }
            return;
        }
        let before: usize = self.syms.kinds[..kind].iter().map(|k| k.0.len()).sum();
        let i = before as u64 + self.syms.kinds[kind].1[t];
        self.b8(i);
    }
    fn sym(&mut self, s: &SSym) {
        let (k, t) = sym_text(s);
        self.named(k, &t);
    }
    fn var(&mut self, v: &str) {
        self.named(1, &format!("<{}>", v));
    }
    fn am(&mut self, am: &FAm) {
        if self.collect {
            if !self.ams.1.contains_key(am) {
                am.0.iter().flatten().for_each(|s| self.sym(s));
                self.ams.0.push(am.clone());
                self.ams.1.insert(am.clone(), self.ams.0.len() as u64);
            }
            return;
        }
        let i = self.ams.1[am];
        self.b8(i);
    }
    fn join(&mut self, j: &Join) {
        self.am(&j.am);
        self.b2(j.tests.len());
        for t in j.tests.iter().rev() {
            self.b1(t.ty);
            self.b1(t.field);
            match &t.arg {
                Arg::None => {}
                Arg::Sym(s) => self.sym(s),
                Arg::Loc(f, up) => {
                    self.b1(*f);
                    self.b2(*up as usize);
                }
                Arg::Disj(v) => {
                    self.b2(v.len());
                    v.iter().for_each(|s| self.sym(s));
                }
            }
        }
    }
    fn hash(&mut self, h: &Option<(u8, u16)>, plain: u8, hashed: u8) {
        match h {
            None => self.b1(plain),
            Some((f, up)) => {
                self.b1(hashed);
                self.b1(*f);
                self.b2(*up as usize);
            }
        }
    }
    fn nodes(&mut self, v: &[FNode]) {
        self.b8(v.len() as u64);
        v.iter().for_each(|n| self.node(n));
    }
    fn node(&mut self, n: &FNode) {
        match n {
            FNode::Mem(h, joins) => {
                self.hash(h, UNHASHED_MEMORY, MEMORY);
                self.b8(joins.len() as u64);
                for (j, kids) in joins {
                    self.b1(if h.is_some() { POSITIVE } else { UNHASHED_POSITIVE });
                    self.join(j);
                    self.b1(j.unlinked as u8);
                    self.nodes(kids);
                }
            }
            FNode::Mp(h, j, kids) => {
                self.hash(h, UNHASHED_MP, MP);
                self.join(j);
                self.b1(j.unlinked as u8);
                self.nodes(kids);
            }
            FNode::Neg(h, j, kids) => {
                self.hash(h, UNHASHED_NEGATIVE, NEGATIVE);
                self.join(j);
                self.nodes(kids);
            }
            FNode::Cnp(k, kids) => {
                self.b1(CN_PARTNER);
                self.b8(*k);
                self.nodes(kids);
            }
            FNode::P(p) => {
                self.b1(P_NODE);
                self.prod(p);
                self.b8(0);
            }
        }
    }
    fn prod(&mut self, p: &FProd) {
        self.named(0, &p.name);
        self.b1(p.doc.is_some() as u8);
        if let Some(d) = &p.doc {
            self.text(d);
        }
        self.b1(p.ty);
        self.b1(p.support);
        self.b8(p.acts.len() as u64);
        for a in &p.acts {
            match a {
                FAct::Call(c) => {
                    self.out.extend([1, 0, 0]);
                    self.val(c);
                }
                FAct::Make { id, attr, value, ty, referent, support } => {
                    self.out.extend([0, *ty, *support]);
                    [Some(id), Some(attr), Some(value), referent.as_ref()].into_iter().flatten().for_each(|v| self.val(v));
                }
            }
        }
        self.b8(p.unbound.len() as u64);
        p.unbound.iter().for_each(|v| self.var(v));
        self.b1(p.names.is_some() as u8);
        for v in p.names.iter().flatten().flatten() {
            match v.as_slice() {
                [] => self.b1(0),
                [x] => {
                    self.b1(1);
                    self.var(x);
                }
                v => {
                    self.b1(2);
                    self.b8(v.len() as u64);
                    v.iter().for_each(|x| self.var(x));
                }
            }
        }
    }
    fn val(&mut self, v: &FVal) {
        match v {
            FVal::Sym(s) => {
                self.b1(0);
                self.sym(s);
            }
            FVal::Call(f, args) => {
                self.b1(1);
                self.named(0, f);
                self.b8(args.len() as u64);
                args.iter().for_each(|a| self.val(a));
            }
            FVal::Loc(f, up) => {
                self.b1(2);
                self.b1(*f);
                self.b2(*up as usize);
            }
            FVal::Unbound(i) => {
                self.b1(3);
                self.b8(*i);
            }
        }
    }
}

fn prods<'a>(v: &'a [FNode], f: &mut dyn FnMut(&'a FProd)) {
    for n in v {
        match n {
            FNode::Mem(_, js) => js.iter().for_each(|j| prods(&j.1, f)),
            FNode::Mp(_, _, k) | FNode::Neg(_, _, k) | FNode::Cnp(_, k) => prods(k, f),
            FNode::P(p) => f(p),
        }
    }
}

/// `save_rete_net` (version 4).
pub fn write(top: &[FNode]) -> Vec<u8> {
    let mut w = Writer { out: vec![], syms: Table::default(), ams: Default::default(), collect: true };
    w.nodes(top);
    w.collect = false;
    w.out.clear();
    w.text(MAGIC);
    w.b1(4);
    let kinds: Vec<Vec<String>> = w.syms.kinds.iter().map(|k| k.0.clone()).collect();
    kinds.iter().for_each(|k| w.b8(k.len() as u64));
    kinds.iter().flatten().for_each(|t| w.text(t));
    let ams = w.ams.0.clone();
    w.b8(ams.len() as u64);
    for (fields, acc) in &ams {
        for s in fields {
            match s {
                Some(s) => w.sym(s),
                None => w.b8(0),
            }
        }
        w.b1(*acc as u8);
    }
    w.nodes(top);
    let mut extra = vec![];
    prods(top, &mut |p| {
        if p.extra != Extra::default() {
            extra.push(p);
        }
    });
    if !extra.is_empty() {
        w.text(EXTRA);
        w.b8(extra.len() as u64);
        for p in extra {
            w.text(&p.name);
            w.b1(p.extra.interrupt as u8);
            w.text(&p.extra.evidence);
        }
    }
    w.out
}

// ---- reading ----

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
    wide: bool,
    /// The symbols, a variable as `Err` of its name.
    syms: Vec<Result<SSym, String>>,
    ams: Vec<FAm>,
    /// How many conditions (those inside negations too) each level above the node being read
    /// has.
    path: Vec<usize>,
}

type R<T> = Result<T, String>;

fn bad<T>(what: &str) -> R<T> {
    Err(format!("The file is damaged: {}.\n", what))
}

impl Reader<'_> {
    fn b1(&mut self) -> R<u8> {
        let Some(x) = self.b.get(self.at) else { return bad("it ends too early") };
        self.at += 1;
        Ok(*x)
    }
    fn le(&mut self, n: usize) -> R<u64> {
        let mut x = 0;
        for i in 0..n {
            x |= (self.b1()? as u64) << (8 * i);
        }
        Ok(x)
    }
    fn b2(&mut self) -> R<u16> {
        Ok(self.le(2)? as u16)
    }
    fn b8(&mut self) -> R<u64> {
        self.le(if self.wide { 8 } else { 4 })
    }
    /// A count of things that take a byte or more each.
    fn count(&mut self) -> R<usize> {
        let n = self.b8()? as usize;
        if n > self.b.len() - self.at { bad("a count is too large") } else { Ok(n) }
    }
    fn text(&mut self) -> R<String> {
        let Some(n) = self.b[self.at..].iter().position(|c| *c == 0) else { return bad("it ends too early") };
        let t = String::from_utf8_lossy(&self.b[self.at..self.at + n]).into_owned();
        self.at += n + 1;
        Ok(t)
    }
    fn index(&mut self) -> R<Option<&Result<SSym, String>>> {
        match self.b8()? as usize {
            0 => Ok(None),
            i if i <= self.syms.len() => Ok(Some(&self.syms[i - 1])),
            _ => bad("a symbol's number is too large"),
        }
    }
    fn sym(&mut self) -> R<SSym> {
        match self.index()? {
            Some(Ok(s)) => Ok(s.clone()),
            _ => bad("a constant is missing"),
        }
    }
    fn str(&mut self) -> R<String> {
        match self.sym()? {
            SSym::Str(t) => Ok(t.to_string()),
            _ => bad("a name is missing"),
        }
    }
    fn var(&mut self) -> R<String> {
        match self.index()? {
            Some(Err(v)) => Ok(v.clone()),
            _ => bad("a variable is missing"),
        }
    }
    fn field(&mut self) -> R<u8> {
        let f = self.b1()?;
        if f > 2 { bad("an element has three fields") } else { Ok(f) }
    }
    fn loc(&mut self) -> R<(u8, u16)> {
        Ok((self.field()?, self.b2()?))
    }
    fn join(&mut self, flag: bool) -> R<Join> {
        let i = self.b8()? as usize;
        let Some(am) = self.ams.get(i.wrapping_sub(1)).cloned() else { return bad("an alpha memory's number is too large") };
        let mut tests = vec![];
        for _ in 0..self.b2()? {
            let ty = self.b1()?;
            let field = self.field()?;
            let arg = match ty {
                0..=9 => Arg::Sym(self.sym()?),
                0x10..=0x19 => {
                    let (f, up) = self.loc()?;
                    Arg::Loc(f, up)
                }
                DISJUNCTION => Arg::Disj((0..self.b2()?).map(|_| self.sym()).collect::<R<_>>()?),
                GOAL | IMPASSE | SMEM_LINK_UNARY | SMEM_LINK_UNARY_NOT => Arg::None,
                _ => return bad("a test is of an unknown kind"),
            };
            tests.push(FTest { ty, field, arg });
        }
        tests.reverse();
        Ok(Join { am, tests, unlinked: flag && self.b1()? != 0 })
    }
    fn nodes(&mut self, depth: usize) -> R<Vec<FNode>> {
        if depth > DEEPEST {
            return bad("its nodes are nested too deeply");
        }
        (0..self.count()?).map(|_| self.node(depth)).collect()
    }
    /// The nodes under a node that is a condition of its own.
    fn under(&mut self, conds: usize, depth: usize) -> R<Vec<FNode>> {
        self.path.push(conds);
        let v = self.nodes(depth + 1);
        self.path.pop();
        v
    }
    fn node(&mut self, depth: usize) -> R<FNode> {
        let ty = self.b1()?;
        let hash = if matches!(ty, MEMORY | MP | NEGATIVE) { Some(self.loc()?) } else { None };
        Ok(match ty {
            MEMORY | UNHASHED_MEMORY => {
                let mut joins = vec![];
                for _ in 0..self.count()? {
                    let t = self.b1()?;
                    if t != if hash.is_some() { POSITIVE } else { UNHASHED_POSITIVE } {
                        return bad("a memory has something else than joins under it");
                    }
                    let j = self.join(true)?;
                    joins.push((j, self.under(1, depth)?));
                }
                FNode::Mem(hash, joins)
            }
            MP | UNHASHED_MP => {
                let j = self.join(true)?;
                FNode::Mp(hash, j, self.under(1, depth)?)
            }
            NEGATIVE | UNHASHED_NEGATIVE => {
                let j = self.join(false)?;
                FNode::Neg(hash, j, self.under(1, depth)?)
            }
            CN_PARTNER => {
                let n = self.b8()?;
                if n == 0 || n as usize > self.path.len() {
                    return bad("a conjunctive negation has too many conditions");
                }
                let inner = self.path.split_off(self.path.len() - n as usize);
                let kids = self.under(inner.iter().sum(), depth);
                self.path.extend(inner);
                FNode::Cnp(n, kids?)
            }
            P_NODE => {
                let p = self.prod()?;
                if self.b8()? != 0 {
                    return bad("a rule's node has nodes under it");
                }
                FNode::P(Box::new(p))
            }
            _ => return bad("a node is of an unknown kind"),
        })
    }
    fn prod(&mut self) -> R<FProd> {
        let name = self.str()?;
        let doc = if self.b1()? != 0 { Some(self.text()?) } else { None };
        let (ty, support) = (self.b1()?, self.b1()?);
        let mut acts = vec![];
        for _ in 0..self.count()? {
            let (call, ty, support) = (self.b1()?, self.b1()?, self.b1()?);
            acts.push(if call == 1 {
                FAct::Call(self.val(0)?)
            } else {
                let (id, attr, value) = (self.val(0)?, self.val(0)?, self.val(0)?);
                let referent = if super::core::pref_is_binary(ty) { Some(self.val(0)?) } else { None };
                FAct::Make { id, attr, value, ty, referent, support }
            });
        }
        let unbound = (0..self.count()?).map(|_| self.var()).collect::<R<_>>()?;
        let mut names = None;
        if self.b1()? != 0 {
            let mut v = vec![];
            for _ in 0..self.path.iter().sum() {
                let mut c = Names::default();
                for f in c.iter_mut() {
                    *f = match self.b1()? {
                        0 => vec![],
                        1 => vec![self.var()?],
                        _ => (0..self.count()?).map(|_| self.var()).collect::<R<_>>()?,
                    };
                }
                v.push(c);
            }
            names = Some(v);
        }
        Ok(FProd { name, doc, ty, support, acts, unbound, names, extra: Extra::default() })
    }
    fn val(&mut self, depth: usize) -> R<FVal> {
        if depth > DEEPEST_CALL {
            return bad("its function calls are nested too deeply");
        }
        Ok(match self.b1()? {
            0 => FVal::Sym(self.sym()?),
            1 => {
                let f = self.str()?;
                FVal::Call(f, (0..self.count()?).map(|_| self.val(depth + 1)).collect::<R<_>>()?)
            }
            2 => {
                let (f, up) = self.loc()?;
                FVal::Loc(f, up)
            }
            3 => FVal::Unbound(self.b8()?),
            _ => return bad("a value is of an unknown kind"),
        })
    }
}

/// The network of a file (`load_rete_net`), with what Soar-Rust added to it by rule name.
pub fn read(b: &[u8]) -> R<(Vec<FNode>, HashMap<String, Extra>)> {
    let mut r = Reader { b, at: 0, wide: true, syms: vec![], ams: vec![], path: vec![] };
    if !b.starts_with(MAGIC.as_bytes()) || b.get(MAGIC.len()) != Some(&0) {
        return Err("This file isn't a Soar fastsave file.\n".into());
    }
    r.at = MAGIC.len() + 1;
    match r.b1()? {
        3 => r.wide = false,
        4 => {}
        v => return Err(format!("This file is in a format (version {}) I don't understand.\n", v)),
    }
    let mut n = [0; 4];
    for k in &mut n {
        *k = r.count()?;
    }
    for (kind, k) in n.into_iter().enumerate() {
        for _ in 0..k {
            let t = r.text()?;
            r.syms.push(match kind {
                0 => Ok(SSym::Str(t.into())),
                1 => Err(t.strip_prefix('<').and_then(|t| t.strip_suffix('>')).unwrap_or(&t).to_string()),
                2 => match t.parse::<i64>() {
                    Ok(i) => Ok(SSym::int(i as i128)),
                    Err(_) => return bad("an integer can't be read"),
                },
                _ => match t.parse::<f64>() {
                    Ok(f) => Ok(SSym::of_float(f)),
                    Err(_) => return bad("a number can't be read"),
                },
            });
        }
    }
    for _ in 0..r.count()? {
        let mut am: FAm = Default::default();
        for f in &mut am.0 {
            *f = match r.index()? {
                None => None,
                Some(Ok(s)) => Some(s.clone()),
                Some(Err(_)) => return bad("an alpha memory tests a variable"),
            };
        }
        am.1 = r.b1()? != 0;
        r.ams.push(am);
    }
    let top = r.nodes(0)?;
    let mut extra = HashMap::new();
    if r.b[r.at..].starts_with(EXTRA.as_bytes()) {
        r.text()?;
        for _ in 0..r.count()? {
            let name = r.text()?;
            extra.insert(name, Extra { interrupt: r.b1()? != 0, evidence: r.text()? });
        }
    }
    if r.at < r.b.len() {
        return bad("something follows its rules");
    }
    Ok((top, extra))
}

// ---- the kernel's network ----

fn loc_of(r: &KRef, k: &Kernel) -> (u8, Arg) {
    match r {
        KRef::Sym(s) => (0, Arg::Sym(k.syms.sym(*s).clone())),
        KRef::Loc(up, f) => (VARIABLE, Arg::Loc(*f, *up as u16)),
    }
}

impl Kernel {
    /// The network, with each rule as `rule` gives it (`retesave_children_of_node`).
    pub fn net_tree(&self, rule: &mut dyn FnMut(u32) -> FProd) -> Vec<FNode> {
        let mut top = self.net_under(0, rule);
        nearest(&mut top, &mut vec![]);
        top
    }

    fn net_join(&self, node: u32) -> (Join, bool) {
        let n = &self.nodes[node as usize];
        let am = &self.ams[n.am as usize];
        let sym = |s: u32| (s != NIL).then(|| self.syms.sym(s).clone());
        let mut tests: Vec<FTest> = n
            .tests
            .iter()
            .map(|t| match t {
                KTest::Eq(f, r) => {
                    let (v, arg) = loc_of(r, self);
                    FTest { ty: v + EQUAL, field: *f, arg }
                }
                KTest::Rel(f, op, r) => {
                    let (v, arg) = loc_of(r, self);
                    FTest { ty: v + RELS.iter().find(|x| x.0 == *op).unwrap().1, field: *f, arg }
                }
                KTest::LtiRel(f, pos, r) => {
                    let (v, arg) = loc_of(r, self);
                    FTest { ty: v + if *pos { SMEM_LINK } else { SMEM_LINK_NOT }, field: *f, arg }
                }
                KTest::Disj(f, cs) => FTest { ty: DISJUNCTION, field: *f, arg: Arg::Disj(cs.iter().map(|c| self.syms.sym(*c).clone()).collect()) },
                KTest::Goal => FTest { ty: GOAL, field: 0, arg: Arg::None },
                KTest::Lti(f, pos) => FTest { ty: if *pos { SMEM_LINK_UNARY } else { SMEM_LINK_UNARY_NOT }, field: *f, arg: Arg::None },
                KTest::LtiNum(f, pos, c) => FTest { ty: if *pos { SMEM_LINK } else { SMEM_LINK_NOT }, field: *f, arg: Arg::Sym(SSym::int(**c as i128)) },
                KTest::LtiNone(pos) => FTest { ty: if *pos { SMEM_LINK } else { SMEM_LINK_NOT }, field: 0, arg: Arg::Sym(SSym::Str("none".into())) },
            })
            .collect();
        let by_value = n.hf == 2;
        if by_value {
            let hash = if n.kind == Kind::Pos { self.nodes[n.parent as usize].hash } else { n.hash };
            if let Some((up, f)) = hash {
                tests.push(FTest { ty: VARIABLE + EQUAL, field: 2, arg: Arg::Loc(f, up as u16) });
            }
        }
        // (a positive condition keeps the tests of a field in the other order)
        for f in (0..3).filter(|_| n.kind != Kind::Neg) {
            let mine = |t: &FTest| t.field == f && t.ty != GOAL;
            let mut back: Vec<FTest> = tests.iter().filter(|t| mine(t)).cloned().collect();
            tests.iter_mut().filter(|t| mine(t)).for_each(|t| *t = back.pop().unwrap());
        }
        (Join { am: ([sym(am.id), sym(am.attr), sym(am.val)], am.acc), tests, unlinked: n.l_unl }, by_value)
    }

    /// The nodes under a node, the first made first.
    fn net_under(&self, node: u32, rule: &mut dyn FnMut(u32) -> FProd) -> Vec<FNode> {
        let mut kids: Vec<u32> = self.kids(node).filter(|c| self.nodes[*c as usize].kind != Kind::Cn).collect();
        kids.reverse();
        let mut out = vec![];
        // (the joins on a value go under one unhashed memory, in the place of the first)
        let mut plain: Vec<(Join, Vec<FNode>)> = vec![];
        let mut at = None;
        for c in kids {
            let n = &self.nodes[c as usize];
            let hash = n.hash.map(|(up, f)| (f, up as u16));
            match n.kind {
                Kind::Mem => {
                    let mut joins: Vec<u32> = self.kids(c).collect();
                    joins.reverse();
                    let mut here = vec![];
                    for j in joins {
                        let (join, by_value) = self.net_join(j);
                        let kids = self.net_under(j, rule);
                        if by_value { &mut plain } else { &mut here }.push((join, kids));
                    }
                    if hash.is_none() {
                        plain.extend(here);
                    } else if here.len() == 1 {
                        let (j, k) = here.pop().unwrap();
                        out.push(FNode::Mp(hash, j, k));
                    } else if !here.is_empty() {
                        out.push(FNode::Mem(hash, here));
                    }
                }
                Kind::Mp => {
                    let (join, by_value) = self.net_join(c);
                    let kids = self.net_under(c, rule);
                    if by_value || hash.is_none() {
                        plain.push((join, kids));
                    } else {
                        out.push(FNode::Mp(hash, join, kids));
                    }
                }
                Kind::Neg => {
                    let (join, by_value) = self.net_join(c);
                    let hash = if by_value { None } else { hash };
                    out.push(FNode::Neg(hash, Join { unlinked: false, ..join }, self.net_under(c, rule)));
                }
                Kind::Cnp => {
                    let cn = n.partner;
                    let top = self.nodes[cn as usize].parent;
                    let (mut x, mut k) = (self.real_parent(c), 0);
                    while x != top {
                        x = self.real_parent(x);
                        k += 1;
                    }
                    out.push(FNode::Cnp(k, self.net_under(cn, rule)));
                }
                Kind::P => out.push(FNode::P(Box::new(rule(self.pinfo[n.prod as usize].prod)))),
                _ => {}
            }
            if at.is_none() && !plain.is_empty() {
                at = Some(out.len());
            }
        }
        if plain.len() == 1 {
            let (j, k) = plain.pop().unwrap();
            out.insert(at.unwrap(), FNode::Mp(None, j, k));
        } else if !plain.is_empty() {
            out.insert(at.unwrap(), FNode::Mem(None, plain));
        }
        out
    }
}

/// Where the value of each field of the conditions above was first met: (condition, field).
/// A negative condition or a conjunctive negation, which binds nothing, has `None`.
type Met = Vec<Option<[(usize, u8); 3]>>;

/// The last field that has the value of the field so many levels up.
fn last_with(met: &Met, field: &mut u8, up: &mut u16, depth: usize) {
    let Some(Some(at)) = (depth.checked_sub(*up as usize)).and_then(|i| met.get(i)) else { return };
    let value = at[*field as usize];
    for (i, fields) in met.iter().enumerate().rev() {
        if let Some(f) = fields.and_then(|x| (0..3u8).rev().find(|f| x[*f as usize] == value)) {
            (*field, *up) = (f, (depth - i) as u16);
            return;
        }
    }
}

/// Makes every reference to a variable name the last place where it is bound, as Soar's do
/// (`find_var_location`; this kernel's name the first). Soar compares these places when it
/// looks for a node to share and for a duplicate of a rule.
fn nearest(nodes: &mut [FNode], met: &mut Met) {
    fn cond(hash: &mut Option<(u8, u16)>, join: &mut Join, met: &mut Met) {
        let d = met.len();
        let mut own = [(d, 0), (d, 1), (d, 2)];
        let place = |own: &[(usize, u8); 3], f: u8, up: u16| match up {
            0 => own[f as usize],
            _ => met.get(d.wrapping_sub(up as usize)).copied().flatten().map_or((usize::MAX, 0), |x| x[f as usize]),
        };
        if let Some((f, up)) = *hash {
            own[0] = place(&own, f, up);
        }
        for t in &join.tests {
            if let (VARIABLE, Arg::Loc(f, up)) = (t.ty, &t.arg) {
                own[t.field as usize] = place(&own, *f, *up);
            }
        }
        if let Some((f, up)) = hash {
            last_with(met, f, up, d);
        }
        for t in &mut join.tests {
            if let Arg::Loc(f, up) = &mut t.arg {
                if *up > 0 {
                    last_with(met, f, up, d);
                }
            }
        }
        met.push(Some(own));
    }
    fn value(v: &mut FVal, met: &Met) {
        match v {
            FVal::Loc(f, up) => last_with(met, f, up, met.len().saturating_sub(1)),
            FVal::Call(_, args) => args.iter_mut().for_each(|a| value(a, met)),
            _ => {}
        }
    }
    for n in nodes {
        match n {
            FNode::Mem(hash, joins) => {
                let from = *hash;
                for (join, kids) in joins {
                    *hash = from;
                    cond(hash, join, met);
                    nearest(kids, met);
                    met.pop();
                }
            }
            FNode::Mp(hash, join, kids) => {
                cond(hash, join, met);
                nearest(kids, met);
                met.pop();
            }
            FNode::Neg(hash, join, kids) => {
                cond(hash, join, met);
                *met.last_mut().unwrap() = None;
                nearest(kids, met);
                met.pop();
            }
            FNode::Cnp(k, kids) => {
                let inner = met.split_off(met.len() - *k as usize);
                met.push(None);
                nearest(kids, met);
                met.pop();
                met.extend(inner);
            }
            FNode::P(p) => {
                for a in &mut p.acts {
                    match a {
                        FAct::Call(v) => value(v, met),
                        FAct::Make { id, attr, value: v, referent, .. } => [id, attr, v].into_iter().chain(referent).for_each(|v| value(v, met)),
                    }
                }
            }
        }
    }
}

/// A value of an action as a file has it.
pub fn val_of(k: &Kernel, v: &RhsV) -> FVal {
    match v {
        RhsV::Sym(s) => FVal::Sym(k.syms.sym(*s).clone()),
        RhsV::Loc(up, f) => FVal::Loc(*f, *up as u16),
        RhsV::Unbound(i, _) => FVal::Unbound(*i as u64),
        RhsV::Call(c) => FVal::Call(c.0.clone(), c.1.iter().map(|a| val_of(k, a)).collect()),
    }
}

/// An action as a file has it.
pub fn act_of(k: &Kernel, a: &RAction) -> FAct {
    match a {
        // (`cmd` run for its effect: `compile_actions` puts it in a `write` marked so)
        RAction::Call(RhsV::Call(c)) if c.0 == "write" && c.1.len() == 2 && matches!(&c.1[0], RhsV::Sym(s) if *k.syms.sym(*s) == SSym::Str("\u{6}".into())) => {
            FAct::Call(val_of(k, &c.1[1]))
        }
        RAction::Call(c) => FAct::Call(val_of(k, c)),
        RAction::Make { id, attr, value, ty, referent, support } => {
            let referent = referent.as_ref().map(|r| val_of(k, r));
            // (an indifferent preference for a number has its own kind in Soar)
            let number = matches!(referent, Some(FVal::Sym(SSym::Int(_) | SSym::Float(_))));
            let ty = if *ty == INDIFFERENT && number { NUMERIC } else { *ty };
            FAct::Make { id: val_of(k, id), attr: val_of(k, attr), value: val_of(k, value), ty, referent, support: *support }
        }
    }
}
