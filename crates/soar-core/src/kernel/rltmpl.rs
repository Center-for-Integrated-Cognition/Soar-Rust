//! Soar-RL templates (`rl_build_template_instantiation`): a `:template` rule's match makes a
//! new RL rule, `rl*TEMPLATE*N`, from the instantiated conditions, its identifiers turned
//! into variables.
//!
//! Soar builds the conditions from the Rete with `WM_Trace_w_Inequalities`: a positive
//! condition tests the matched element's symbols, plus a `<>` test against each identifier a
//! variable inequality of the template compared with; a negated condition (or one inside a
//! conjunctive negation) keeps the alpha-memory constants, its variable names, the bound
//! identifier its identifier test joins on, and the `=`/`<>` variable tests whose referent is
//! an identifier or a variable (the other relational tests and disjunctions are dropped).
//! Goal tests go on the first positive condition of each state; then every identifier
//! becomes a variable (`sti_variablize_test`), the rule is reordered as any sourced rule,
//! and a rule the Rete already holds (same conditions and action) is dropped with its number.

use super::core::*;
use super::fx::FxMap;
use super::list::NIL;
use super::rete::RC;
use super::sym::Sym;
use crate::sym::{IStr, Sym as SSym};
use crate::syntax::*;

struct Gen<'a> {
    k: &'a Kernel,
    /// Template variable -> the symbol it is bound to in this match.
    binds: FxMap<IStr, Sym>,
    /// Identifier -> its new variable (`m_sym_to_var_map`).
    vars: FxMap<Sym, IStr>,
    used: std::collections::HashSet<String>,
    counters: [u64; 26],
}

impl<'a> Gen<'a> {
    /// `sti_variablize_test`'s variable for an identifier.
    fn var_of(&mut self, s: Sym) -> IStr {
        if let Some(v) = self.vars.get(&s) {
            return v.clone();
        }
        let d = self.k.idd(s);
        let mut c = (d.letter as char).to_ascii_lowercase();
        if (c == 's' && !self.k.isa_goal(s)) || (c == 'o' && d.isa_operator == 0) {
            c = 'c';
        }
        let first = if c.is_ascii_alphabetic() { c } else { 'v' };
        let name = loop {
            let i = (first as u8 - b'a') as usize;
            let n = format!("<{}{}>", c, self.counters[i]);
            self.counters[i] += 1;
            if !self.used.contains(&n) {
                break IStr::from(n);
            }
        };
        self.vars.insert(s, name.clone());
        name
    }

    /// A symbol in a condition: identifiers become variables.
    fn term(&mut self, s: Sym) -> STest {
        if self.k.is_id(s) {
            STest::Var(self.var_of(s))
        } else {
            STest::Const(self.k.syms.sym(s).clone())
        }
    }

    /// A positive condition: the element's symbols, with the inequalities against identifiers.
    fn pos(&mut self, q: &Pat, c: &ICond) -> Pat {
        let field = |g: &mut Self, t: &Test, v: Sym| -> Test {
            let mut out = vec![g.term(v)];
            for x in t {
                if let STest::Rel(RelOp::Ne, Term::Var(n)) = x {
                    if let Some(&b) = g.binds.get(n.as_str()) {
                        if g.k.is_id(b) {
                            let tv = g.var_of(b);
                            out.push(STest::Rel(RelOp::Ne, Term::Var(tv)));
                        }
                    }
                }
            }
            crate::syntax::Test::from_vec(out)
        };
        Pat { id: field(self, &q.id, c.id), attr: field(self, &q.attr, c.attr), val: field(self, &q.val, c.val), acc: c.acc, goal: false }
    }

    /// A condition inside a negation: constants, local variables, bound identifiers.
    fn neg(&mut self, q: &Pat) -> Pat {
        let field = |g: &mut Self, t: &Test, is_id: bool| -> Test {
            let mut out: Test = smallvec::smallvec![];
            for x in t {
                match x {
                    STest::Const(c) => out.push(STest::Const(c.clone())),
                    STest::Var(n) => match g.binds.get(n.as_str()).copied() {
                        // (the id field joins on the bound symbol, whatever it is; the others
                        // keep a bound identifier, and lose a bound constant)
                        Some(b) if is_id || g.k.is_id(b) => out.push(g.term(b)),
                        _ => out.push(STest::Var(n.clone())),
                    },
                    STest::Rel(RelOp::Ne, Term::Var(n)) => match g.binds.get(n.as_str()).copied() {
                        Some(b) if g.k.is_id(b) => {
                            let tv = g.var_of(b);
                            out.push(STest::Rel(RelOp::Ne, Term::Var(tv)));
                        }
                        Some(_) => {}
                        None => out.push(x.clone()),
                    },
                    _ => {}
                }
            }
            out
        };
        Pat { id: field(self, &q.id, true), attr: field(self, &q.attr, false), val: field(self, &q.val, false), acc: q.acc, goal: false }
    }
}

/// The variables a test binds by equality.
fn eq_var(t: &Test) -> Option<&crate::sym::IStr> {
    t.iter().find_map(|x| if let STest::Var(v) = x { Some(v) } else { None })
}

fn all_vars(t: &Test, out: &mut std::collections::HashSet<String>) {
    for x in t {
        match x {
            STest::Var(v) | STest::Rel(_, Term::Var(v)) | STest::LtiRel(_, Term::Var(v)) => {
                out.insert(v.clone().to_string());
            }
            _ => {}
        }
    }
}

fn rc_vars(rc: &RC, out: &mut std::collections::HashSet<String>) {
    match rc {
        RC::Pos(p) | RC::Neg(p) => {
            all_vars(&p.id, out);
            all_vars(&p.attr, out);
            all_vars(&p.val, out);
        }
        RC::Ncc(v) => v.iter().for_each(|r| rc_vars(r, out)),
    }
}

/// A 128-bit hash (two of 64 bits, with different seeds).
struct Key([std::hash::DefaultHasher; 2]);

impl Key {
    fn new(prod: u32) -> Key {
        use std::hash::Hasher;
        let mut h = [std::hash::DefaultHasher::new(), std::hash::DefaultHasher::new()];
        h[0].write_u64(prod as u64);
        h[1].write_u64(!(prod as u64));
        Key(h)
    }
    fn push(&mut self, x: u64) {
        use std::hash::Hasher;
        self.0.iter_mut().for_each(|h| h.write_u64(x));
    }
    fn done(self) -> u128 {
        use std::hash::Hasher;
        (self.0[0].finish() as u128) << 64 | self.0[1].finish() as u128
    }
}

impl Kernel {
    /// `rl_build_template_instantiation`: the new rule as source, or None (no numeric value, or
    /// a duplicate). The rule's name number is taken from the template counter.
    pub fn rl_template_rule(&mut self, inst: u32, tok: u32, w: u32, act: Option<RAction>) -> Option<Production> {
        let prod = self.insts.get(inst).prod;
        // the action's symbols (`variablize_rl_action`)
        let Some(RAction::Make { id, value, referent: Some(r), .. }) = act else {
            return None;
        };
        let mut nobind = vec![];
        let id_sym = self.rhs_sym_of(&id, tok, w, &mut nobind);
        let val_sym = self.rhs_sym_of(&value, tok, w, &mut nobind);
        let ref_sym = self.rhs_sym_of(&r, tok, w, &mut nobind);
        if ref_sym == NIL || !matches!(self.syms.sym(ref_sym), SSym::Int(_) | SSym::Float(_)) || id_sym == NIL || val_sym == NIL {
            return None;
        }
        // (a match the Rete already holds the rule of: a duplicate, dropped here)
        let key = self.tmpl_match_key(prod, &self.insts.get(inst).conds);
        if self.tmpl_seen.get(&key).is_some_and(|&q| !self.prods[q as usize].excised) {
            return None;
        }
        let again = self.forgotten(key);
        self.tmpl_key = (key, again);
        let tname = self.prods[prod as usize].name.to_string();
        let rcs = self.prods[prod as usize].rcs.get().into_owned();
        let conds = self.insts.get(inst).conds.clone();
        // the bindings of the template's variables in this match
        let mut binds: FxMap<IStr, Sym> = FxMap::default();
        for (rc, c) in rcs.iter().zip(conds.iter()) {
            if let RC::Pos(q) = rc {
                for (t, v) in [(&q.id, c.id), (&q.attr, c.attr), (&q.val, c.val)] {
                    if let Some(n) = eq_var(t) {
                        binds.entry(n.clone()).or_insert(v);
                    }
                }
            }
        }
        // the unique name (last, as it takes a search)
        let name = loop {
            if let Some(q) = again {
                break self.prods[q as usize].name.to_string();
            }
            let id = self.rl.template_count;
            self.rl.template_count += 1;
            let n = format!("rl*{}*{}", tname, id);
            if !self.str_constant_in_use(&n) {
                break n;
            }
        };
        let init = self.sym_number(ref_sym);
        let mut used = std::collections::HashSet::new();
        for rc in &rcs {
            if !matches!(rc, RC::Pos(_)) {
                rc_vars(rc, &mut used);
            }
        }
        let mut g = Gen { k: self, binds, vars: FxMap::default(), used, counters: [1; 26] };
        let mut out: Vec<Cond> = vec![];
        let mut goals_done: Vec<Sym> = vec![];
        for (rc, c) in rcs.iter().zip(conds.iter()) {
            match rc {
                RC::Pos(q) => {
                    let mut p = g.pos(q, c);
                    if g.k.isa_goal(c.id) && !goals_done.contains(&c.id) {
                        goals_done.push(c.id);
                        p.goal = true;
                    }
                    out.push(Cond::Pos(p));
                }
                RC::Neg(q) => {
                    let p = g.neg(q);
                    out.push(Cond::Neg(vec![p]));
                }
                RC::Ncc(v) => {
                    // (a conjunctive negation of positive conditions; nested negations keep
                    // their shape)
                    let mut ps = vec![];
                    let mut ns: Vec<Vec<Pat>> = vec![];
                    for r in v {
                        match r {
                            RC::Pos(q) => ps.push(g.neg(q)),
                            RC::Neg(q) => ns.push(vec![g.neg(q)]),
                            RC::Ncc(inner) => ns.push(inner.iter().filter_map(|x| if let RC::Pos(q) = x { Some(g.neg(q)) } else { None }).collect()),
                        }
                    }
                    if ns.is_empty() {
                        out.push(Cond::Neg(ps));
                    } else {
                        out.push(Cond::Ncc(ps, ns));
                    }
                }
            }
        }
        let rid = g.term(id_sym);
        let rval = g.term(val_sym);
        drop(g);
        let STest::Var(rid) = rid else {
            self.tmpl_uncount();
            return None;
        };
        let rval = match rval {
            STest::Var(v) => RVal::Var(v.to_string()),
            STest::Const(c) => RVal::Sym(c),
            _ => unreachable!(),
        };
        let num = self.syms.sym(ref_sym).clone();
        let _ = init;
        Some(Production { name, conds: out, acts: vec![Action::Pref(rid.to_string(), rval, PrefKind::NumericIndiff, None, Some(num))], lits: vec![], support: None, template: false, chunk: false, src: Default::default() })
    }

    /// What a template's new rule is made from: the template, and the positive conditions'
    /// symbols with each identifier replaced by its first place and what names its variable
    /// (letter, goal, operator). Two matches with the same key make the same rule. The key is a 128-bit
    /// hash of all this, as there may be a hundred symbols in it.
    fn tmpl_match_key(&self, prod: u32, conds: &[ICond]) -> u128 {
        let mut key = Key::new(prod);
        let mut seen: Vec<Sym> = vec![];
        for c in conds {
            if c.kind != 0 {
                continue;
            }
            for s in [c.id, c.attr, c.val] {
                if self.is_id(s) {
                    let k = match seen.iter().position(|&x| x == s) {
                        Some(i) => i as u64,
                        None => {
                            seen.push(s);
                            (seen.len() - 1) as u64
                        }
                    };
                    let d = self.idd(s);
                    let cls = (d.letter as u64) | ((self.isa_goal(s) as u64) << 8) | (((d.isa_operator != 0) as u64) << 9);
                    key.push((1 << 63) | (k << 16) | cls);
                } else {
                    key.push(s as u64);
                }
            }
            key.push((1 << 62) | c.acc as u64);
        }
        key.done()
    }

    /// An RHS value's symbol in this match (no new identifiers).
    fn rhs_sym_of(&mut self, v: &RhsV, tok: u32, w: u32, _b: &mut Vec<Sym>) -> Sym {
        match v {
            RhsV::Sym(s) => *s,
            RhsV::Loc(up, f) => self.sym_from_rete_loc(*up, *f, tok, w),
            _ => NIL,
        }
    }

    /// Add a template's new rule, ordered as a sourced rule is; false (and its number given
    /// back) when the Rete already holds the same rule.
    /// The number of the rule being made was not needed, if it got a new one.
    fn tmpl_uncount(&mut self) {
        if self.tmpl_key.1.is_none() {
            self.rl.template_count -= 1;
        }
    }

    pub fn rl_add_template_rule(&mut self, p: &Production) -> bool {
        let Some(ord) = self.tmpl_ord.take() else {
            self.tmpl_uncount();
            return false;
        };
        let o = crate::agent::matchglue::place_goals(crate::cli::prodprint::OrdView { ord: &ord }.soar_net_order_kept(&mut self.ord_shapes, p));
        self.tmpl_ord = Some(ord);
        let (key, again) = self.tmpl_key;
        let n = again.unwrap_or(self.prods.len() as u32);
        let i = self.add_production_dup_checked(p, o, ProdType::User);
        // (a justification's number is used again once it is gone, so none is kept)
        let (Ok(q) | Err(q)) = i;
        if self.prods[q as usize].ty != ProdType::Justification {
            self.tmpl_seen.insert(key, q);
        }
        let Ok(i) = i else {
            if again.is_none() {
                self.rl.template_count -= 1;
            }
            return false;
        };
        debug_assert_eq!(i, n);
        self.conf.old.count.1 += again.is_some() as u64;
        // (the rule's starting value is the template's)
        let r = &mut self.prods[i as usize].rl;
        r.ecr = 0.0;
        r.gql = 0.0;
        self.forget_note(i);
        self.tmpl_new.push(p.clone());
        true
    }
}
