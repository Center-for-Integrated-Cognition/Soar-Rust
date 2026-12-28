//! Forgetting RL rules that say nothing (Soar-Rust pilot; docs/confidence.md).
//!
//! An RL template makes a rule for each operator proposed in each situation, also in imagined
//! ones. Most of these operators are never tried, so their rules only hold the value that they
//! started with. Such a rule is taken out once its situation is gone. If the situation comes back, the
//! template makes the rule again, as it was.
//!
//! What stays is the rule's number and its starting value, since the one-step records of other rules
//! (`onestep.rs`) name what there was to choose from next by the numbers of the RL rules. The rule gets its
//! old number and name back. So the agent acts as if nothing had been forgotten.

use super::core::*;
use super::list::NIL;

/// So many of them there may be at least (`Confidence::forget`). Often a situation comes back soon, and making its rules
/// again takes time.
pub const MANY: usize = 4096;

#[derive(Clone, Debug, Default)]
pub struct Forget {
    /// Rules made by templates that were not updated when last looked at.
    young: Vec<u32>,
    /// How many of them there may be before they are looked through again.
    limit: usize,
    /// Rules forgotten, and made again after that.
    pub count: (u64, u64),
}

impl Kernel {
    /// A template made this rule.
    pub fn forget_note(&mut self, prod: u32) {
        if self.conf.impasse && self.conf.forget > 0 {
            self.conf.old.young.push(prod);
        }
    }

    /// Are there enough new rules to look through? (`kept`: the agent's rules. They are gone through when some
    /// are forgotten, so the work for each new rule is the same however many there are.)
    pub fn forget_due(&self, kept: usize) -> bool {
        self.conf.forget > 0 && self.conf.old.young.len() >= self.conf.old.limit.max(self.conf.forget).max(kept / 4)
    }

    /// Forget the rules that do not match now, and that nothing was learned about.
    pub fn forget(&mut self) {
        let mut young = std::mem::take(&mut self.conf.old.young);
        young.retain(|&p| {
            if self.prods[p as usize].excised || self.forget_learned(p) {
                return false;
            }
            let gone = !self.forget_in_use(p);
            if gone {
                self.forget_one(p);
            }
            !gone
        });
        self.conf.old.limit = 2 * young.len();
        self.conf.old.young = young;
    }

    /// Has the rule more to say than when it was made?
    fn forget_learned(&self, prod: u32) -> bool {
        let r = &self.prods[prod as usize].rl;
        r.update_count != 0.0 || r.conf.n() != 0.0 || r.outcomes.is_some() || r.value.is_some() || r.conf.said[0] != 0.0
    }

    /// Does it match, or is its operator one that an update is still to come for?
    fn forget_in_use(&self, prod: u32) -> bool {
        let p = &self.prods[prod as usize];
        if p.p_node == NIL || p.insts.first != NIL || p.tentative_assertions.first != NIL || p.tentative_retractions.first != NIL {
            return true;
        }
        if self.nodes[p.p_node as usize].tokens.first != NIL || p.rl.ref_count != 0 {
            return true;
        }
        let mut g = self.top_goal;
        while g != NIL {
            let d = self.idd(g);
            if d.rl.as_ref().is_some_and(|d| d.traces.iter().any(|t| t.0 == prod)) {
                return true;
            }
            g = d.lower_goal;
        }
        false
    }

    fn forget_one(&mut self, prod: u32) {
        self.excise_from_rete(prod);
        let p = &mut self.prods[prod as usize];
        p.excised = true;
        p.rcs = Default::default();
        p.actions = Default::default();
        // (the value stays, where it is not what a rule without data has)
        if p.rl.ecr + p.rl.efr == 0.0 {
            p.rl = Default::default();
        }
        self.conf.old.count.0 += 1;
    }

    /// The template's match `key` made this rule, and it was forgotten.
    pub fn forgotten(&self, key: u128) -> Option<u32> {
        let q = *self.tmpl_seen.get(&key)?;
        let p = &self.prods[q as usize];
        // (a rule that the user excised is made anew)
        (p.excised && p.actions.is_empty()).then_some(q)
    }
}
