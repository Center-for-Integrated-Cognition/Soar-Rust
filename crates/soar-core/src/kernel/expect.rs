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
}

impl Default for Syms {
    fn default() -> Self {
        Syms { impasse: NIL, failed: NIL }
    }
}

impl Syms {
    pub fn all(&self) -> [Sym; 2] {
        [self.impasse, self.failed]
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

    /// The impasse's own augmentations: the operators in question, `(<s> ^failed <o>)`. (Not what
    /// the RL rules that speak for them test: what rules contain is never shown to the agent.)
    pub fn expect_describe(&mut self, goal: Sym) {
        let failed = self.conf.exp.syms.failed;
        for (o, _) in self.conf.exp.items.clone() {
            self.add_module_wme(goal, failed, o);
        }
    }
}
