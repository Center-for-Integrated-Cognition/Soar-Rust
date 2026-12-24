//! Operators that simulation says nothing about (Soar-Rust pilot; docs/confidence.md).
//!
//! The substate of an uncertain impasse can only settle what it can bring evidence on. An agent
//! may have no model at all, or a model of some of its operators. An operator that got no
//! evidence although the substate had its chance is *silent*: its part of the comparison's error
//! cannot be reduced by thinking, so it is counted with the model's error, which already
//! keeps uncertain impasses from arising where they cannot help.
//!
//! The same holds further on in a simulation, where an operator comes up that nothing applies: what
//! the values before it inherit from its error cannot be reduced by thinking either.
//!
//! This is kept by RL rule, and tried again after 8, 16, 32, ... decisions, since a model may
//! cover some situations and not others, or be learned later.

use super::core::*;
use super::fx::FxMap;
use super::list::NIL;
use super::sym::Sym;

/// Each operator is given this many chances: if the substate picks at random, one that it can
/// simulate is missed once in about 1,000 times.
const CHANCES: f64 = 7.0;
/// The first number of decisions before it is tried again.
const FIRST: u32 = 8;

#[derive(Clone, Debug, Default)]
pub struct Silent {
    /// RL rules of silent operators: decisions left, and the length of this period.
    rules: FxMap<u32, (u32, u32)>,
    /// The candidates when the uncertain impasse began, with the evidence of their RL rules and
    /// the number of them.
    begun: Vec<(Sym, f64, usize)>,
}

impl Silent {
    pub fn forget(&mut self, prod: u32) {
        self.rules.remove(&prod);
    }

    pub fn clear(&mut self) {
        self.begun.clear();
    }
}

impl Kernel {
    /// The evidence that the RL rules for a candidate have, how many there are, and whether some of it
    /// is simulated.
    fn silent_evidence(&self, s: u32, op: Sym) -> (f64, usize, bool) {
        let r = self.expect_rules_for(s, op);
        let (mut n, mut sim) = (0.0, false);
        for &(p, _) in &r {
            let c = &self.prods[p as usize].rl.conf;
            n += c.n() + c.sim.n;
            sim |= c.sim.n > 0.0;
        }
        (n, r.len(), sim)
    }

    /// An uncertain impasse begins.
    pub fn silent_begin(&mut self, s: u32, candidates: u32) {
        let mut v = vec![];
        let mut c = candidates;
        while c != NIL {
            let op = self.prefs.get(c).value;
            let (n, k, _) = self.silent_evidence(s, op);
            v.push((op, n, k));
            c = self.prefs.get(c).next_candidate;
        }
        self.conf.silent.begun = v;
    }

    /// Has the substate brought nothing on this candidate, although it had its chance?
    /// (`over`: it has nothing left to do.)
    fn silent_now(&self, s: u32, op: Sym, over: bool) -> bool {
        let begun = &self.conf.silent.begun;
        let gain = |x: &(Sym, f64, usize)| {
            let (n, k, _) = self.silent_evidence(s, x.0);
            // (a new RL rule for it says something too)
            (n - x.1).max(0.0) + k.saturating_sub(x.2) as f64
        };
        match begun.iter().find(|x| x.0 == op) {
            Some(x) if gain(x) == 0.0 => over || begun.iter().map(gain).sum::<f64>() >= CHANCES * begun.len() as f64,
            _ => false,
        }
    }

    /// Can thinking not reduce this candidate's error?
    pub fn silent(&self, s: u32, op: Sym) -> bool {
        if self.conf.silent.rules.is_empty() && self.conf.silent.begun.is_empty() {
            return false;
        }
        let marked = self.expect_rules_for(s, op).iter().any(|x| self.conf.silent.rules.get(&x.0).is_some_and(|m| m.0 > 0));
        (marked || self.silent_now(s, op, false)) && !self.silent_evidence(s, op).2
    }

    /// An uncertain impasse ends: note the silent candidates.
    pub fn silent_end(&mut self, s: u32, over: bool) {
        let mut mark = vec![];
        for x in &self.conf.silent.begun {
            if self.silent_now(s, x.0, over) && !self.silent_evidence(s, x.0).2 {
                mark.extend(self.expect_rules_for(s, x.0).iter().map(|x| x.0));
            }
        }
        self.silent_mark(mark);
        self.conf.silent.begun.clear();
    }

    fn silent_mark(&mut self, mut mark: Vec<u32>) {
        mark.sort_unstable();
        mark.dedup();
        for p in mark {
            let m = self.conf.silent.rules.entry(p).or_insert((0, FIRST / 2));
            // (one that is still waiting was not what was tried)
            if m.0 == 0 {
                m.1 = m.1.saturating_mul(2);
                m.0 = m.1;
            }
        }
    }

    /// Is this the rule of an operator that is waiting to be tried again?
    pub fn silent_rule(&self, prod: u32) -> bool {
        self.conf.silent.rules.get(&prod).is_some_and(|m| m.0 > 0) && self.prods[prod as usize].rl.conf.sim.n == 0.0
    }

    /// Is this a state in a simulation whose operator is at an impasse where nothing is left to do?
    pub fn silent_unanswered(&self, goal: Sym) -> bool {
        if !self.conf.impasse {
            return false;
        }
        let below = self.idd(goal).lower_goal;
        if below == NIL || self.idd(below).impasse_type != ONC_IMPASSE {
            return false;
        }
        let last = self.idd(below).lower_goal;
        last != NIL && self.idd(last).impasse_type == SNC_IMPASSE
    }

    /// The state goes, and its last operator got no outcome.
    pub fn silent_mark_last(&mut self, goal: Sym) {
        let v = self.idd(goal).rl.as_ref().map_or(vec![], |d| d.prev_rules.clone());
        let v = v.into_iter().filter(|&p| self.prods[p as usize].rl.conf.sim.n == 0.0).collect();
        self.silent_mark(v);
    }

    /// A decision goes by among these candidates.
    pub fn silent_wait(&mut self, s: u32, candidates: u32) {
        if self.conf.silent.rules.is_empty() {
            return;
        }
        let mut seen = vec![];
        let mut c = candidates;
        while c != NIL {
            seen.extend(self.expect_rules_for(s, self.prefs.get(c).value).iter().map(|x| x.0));
            c = self.prefs.get(c).next_candidate;
        }
        seen.sort_unstable();
        seen.dedup();
        for p in seen {
            if let Some(m) = self.conf.silent.rules.get_mut(&p) {
                m.0 = m.0.saturating_sub(1);
            }
        }
    }
}
