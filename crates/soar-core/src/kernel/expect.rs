//! The impasse after a failed expectation (Soar-Rust pilot, `decide confidence expectation on`;
//! docs/confidence.md).
//!
//! RL works out at each update how far a reward, with what follows it, is from the value its
//! operator had. When it falls short by more than the margin, the RL rules behind that value may
//! be too general. The next time one of them speaks for a candidate there is an impasse
//! (`^impasse failed-expectation`), whose substate can look for something more to test, and return
//! a numeric preference from which chunking makes a more specific RL rule. While expectations are
//! met this costs nothing.
//!
//! It stops by itself. A candidate for whose RL rules the substate found nothing new is not
//! asked about again, unless a rule learned since then speaks for it too, or it has fewer RL rules
//! than were found not to leave anything to add.

use super::core::*;
use super::fx::FxMap;
use super::list::NIL;
use super::sym::Sym;
use crate::sym::Sym as SSym;

/// The constants of the impasse, made when it is first turned on.
#[derive(Clone, Copy, Debug)]
pub struct Syms {
    pub impasse: Sym,
    failed: Sym,
    rule: Sym,
    first: Sym,
    test: Sym,
    next: Sym,
    id: Sym,
    value: Sym,
    kind: Sym,
    constant: Sym,
    identifier: Sym,
    size: Sym,
}

impl Default for Syms {
    fn default() -> Self {
        Syms { impasse: NIL, failed: NIL, rule: NIL, first: NIL, test: NIL, next: NIL, id: NIL, value: NIL, kind: NIL, constant: NIL, identifier: NIL, size: NIL }
    }
}

impl Syms {
    pub fn all(&self) -> [Sym; 12] {
        [self.impasse, self.failed, self.rule, self.first, self.test, self.next, self.id, self.value, self.kind, self.constant, self.identifier, self.size]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Expectation {
    pub syms: Syms,
    /// The impasse is there, or about to be made.
    pub open: bool,
    /// The RL rules behind the last expectation that failed.
    pub failed: Vec<u32>,
    /// The operators the impasse is about, each with the RL rules that speak for it.
    items: Vec<(Sym, Vec<u32>)>,
    /// An uncertain impasse came first, since the last failure.
    thought: bool,
    /// RL rules learned in this impasse.
    pub learned: u32,
    /// RL rules for which nothing new was found, and the fewest RL rules that spoke for the
    /// operator then.
    pub tried: FxMap<u32, u32>,
    /// Impasses made, and how many of them led to no new RL rule.
    pub stats: [u64; 2],
}

impl Kernel {
    pub fn expect_turn(&mut self, on: bool) {
        self.conf.expect = on;
        self.conf.exp.failed.clear();
        if on && self.conf.exp.syms.impasse == NIL {
            let mut s = |t: &str| self.syms.intern(&SSym::str(t));
            self.conf.exp.syms = Syms {
                impasse: s("failed-expectation"),
                failed: s("failed"),
                rule: s("rule"),
                first: s("first"),
                test: s("test"),
                next: s("next"),
                id: s("id"),
                value: s("value"),
                kind: s("kind"),
                constant: s("constant"),
                identifier: s("identifier"),
                size: s("size"),
            };
        }
    }

    /// The RL rules that give a candidate its value, with their instantiations.
    pub fn expect_rules_for(&self, s: u32, op: Sym) -> Vec<(u32, u32)> {
        let mut v = vec![];
        let mut p = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while p != NIL {
            let x = self.prefs.get(p);
            if x.value == op && x.inst != NIL {
                let pr = self.insts.get(x.inst).prod;
                if pr != NIL && self.prods[pr as usize].rl.rule {
                    v.push((pr, x.inst));
                }
            }
            p = x.tlink.next;
        }
        v
    }

    /// With uncertain impasses on, an unresolved decision goes to one of these first, once after a
    /// failure: if the agent has a model of its operators, that says more than a guess at what to test.
    pub fn expect_think_first(&mut self, s: u32, candidates: u32) -> bool {
        if !self.conf.impasse || self.conf.exp.failed.is_empty() || self.conf.exp.thought {
            return false;
        }
        let first = self.conf_assess(s, candidates) == super::confidence::Standing::Unresolved && !self.conf.stuck;
        self.conf.exp.thought = first;
        first
    }

    /// Is there a candidate whose RL rules failed to say what would come, and might be too
    /// general? Then the impasse is opened.
    pub fn expect_failed(&mut self, s: u32, candidates: u32) -> bool {
        if !self.conf.expect || self.predicting || self.conf.budget == 0 || self.conf.exp.failed.is_empty() {
            return false;
        }
        let (mut met, mut items) = (false, vec![]);
        let trusted = self.conf_bias2() <= self.conf.margin.powi(2);
        let mut c = candidates;
        while c != NIL {
            let op = self.prefs.get(c).value;
            let r: Vec<u32> = self.expect_rules_for(s, op).iter().map(|x| x.0).collect();
            let n = r.len() as u32;
            // (a model that is right so far speaks for what to expect here, chance included, and
            // its simulations already make rules that test what it depends on)
            if trusted && r.iter().any(|&p| self.prods[p as usize].rl.conf.sim.n > 0.0) {
                met = true;
                c = self.prefs.get(c).next_candidate;
                continue;
            }
            if r.iter().any(|p| self.conf.exp.failed.contains(p)) {
                met = true;
                if r.iter().any(|p| self.conf.exp.tried.get(p).is_none_or(|&m| n < m)) {
                    items.push((op, r));
                }
            }
            c = self.prefs.get(c).next_candidate;
        }
        let e = &mut self.conf.exp;
        if met {
            e.thought = false;
            e.failed.clear();
        }
        if items.is_empty() {
            return false;
        }
        e.open = true;
        e.items = items;
        e.learned = 0;
        e.stats[0] += 1;
        true
    }

    /// The substate has nothing left to do.
    pub fn expect_close(&mut self) {
        let e = &mut self.conf.exp;
        e.open = false;
        if e.learned == 0 {
            e.stats[1] += 1;
            for (_, r) in &e.items {
                let n = r.len() as u32;
                for &p in r {
                    e.tried.entry(p).and_modify(|m| *m = n.min(*m)).or_insert(n);
                }
            }
        }
    }

    /// The results being chunked only say what an operator's value starts from. (Which property
    /// they test was a choice of what to try, and why it was made is not a condition of it.)
    pub fn expect_result(&self) -> bool {
        self.conf.exp.open && self.ebc.results.iter().all(|&p| self.prefs.get(p).ty == NUMERIC_INDIFFERENT)
    }

    /// The impasse's own augmentations: the operators in question, and what each RL rule that
    /// speaks for them tested, as a list. They say nothing that is not in the rules, and go with
    /// the substate.
    ///
    /// (<s> ^failed <o> ^rule <r>)
    /// (<r> ^item <o> ^size 1 ^test <t1> ^test <t2> ^first <c1>)
    /// (<c1> ^test <t1> ^next <c2>) (<c2> ^test <t2> ^next nil)
    /// (<t1> ^id <x> ^attribute color ^value red ^kind constant)
    /// (<t2> ^id <y> ^attribute on ^value <z> ^kind identifier)
    ///
    /// `^size` counts the constants. Rules that tested the same thing share its `^test`.
    pub fn expect_describe(&mut self, goal: Sym, s: u32) {
        let y = self.conf.exp.syms;
        let (item, attribute, nil, op_attr) = (self.pre.item, self.pre.attribute, self.pre.nil, self.pre.operator);
        let level = self.level(goal);
        let mut tests: FxMap<(Sym, Sym, Sym), Sym> = Default::default();
        for (o, _) in self.conf.exp.items.clone() {
            self.add_module_wme(goal, y.failed, o);
            for (_, inst) in self.expect_rules_for(s, o) {
                let mut ws: Vec<(Sym, Sym, Sym)> = vec![];
                for c in &self.insts.get(inst).conds {
                    let w = (c.id, c.attr, c.val);
                    if c.kind == 0 && !(c.acc && c.attr == op_attr) && !ws.contains(&w) {
                        ws.push(w);
                    }
                }
                let r = self.make_id(b'R', level);
                self.add_module_wme(goal, y.rule, r);
                self.add_module_wme(r, item, o);
                let n = ws.iter().filter(|w| !self.is_id(w.2)).count() as i64;
                let n = self.int_sym(n);
                self.add_module_wme(r, y.size, n);
                let mut next = nil;
                for w in ws.into_iter().rev() {
                    let t = match tests.get(&w) {
                        Some(&t) => t,
                        None => {
                            let t = self.make_id(b'T', level);
                            self.add_module_wme(t, y.id, w.0);
                            self.add_module_wme(t, attribute, w.1);
                            self.add_module_wme(t, y.value, w.2);
                            let k = if self.is_id(w.2) { y.identifier } else { y.constant };
                            self.add_module_wme(t, y.kind, k);
                            tests.insert(w, t);
                            t
                        }
                    };
                    self.add_module_wme(r, y.test, t);
                    let c = self.make_id(b'C', level);
                    self.add_module_wme(c, y.test, t);
                    self.add_module_wme(c, y.next, next);
                    next = c;
                }
                self.add_module_wme(r, y.first, next);
            }
        }
    }
}
