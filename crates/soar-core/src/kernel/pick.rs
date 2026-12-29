//! Chunks that rest on an uncertain pick (Soar-Rust pilot; only with `chunk allow-uncertain-operators confident`).
//!
//! - The result is a numeric preference: it is evidence, not a commitment. It is chunked with
//!   its evidence, and a later result of the same rule for the same operator updates that chunk.
//! - Any other result gives a justification, as with `off`, and the substate's work is done again next time.
//!
//! Nothing is kept of a chunk that is not learned. (Until 2026-12-29 it was held back, with what was picked on the
//! way, to see whether the pick mattered. John: the kernel should not remember the structure of a task.)

use super::confidence::{ChunkFilter, RlConf};
use super::core::*;
use super::fx::FxMap;
use super::list::NIL;
use crate::kernel::rl::DECAY_EXP;

/// What stands for the agent's own random numbers among the uncertain selections.
pub const RANDOM: u64 = u64::MAX;

#[derive(Clone, Debug, Default)]
pub struct Picks {
    /// The error probability of the uncertain selections in substates, by the operator element's timetag.
    pub sel: FxMap<u64, f64>,
    /// Uncertain selections behind the justifications learned for want of a rule.
    pub inherited: FxMap<u64, Vec<u64>>,
    /// Numeric preferences learned over an uncertain selection, and numeric results that updated a chunk.
    pub stats: [u64; 2],
}

fn random_action(a: &RAction) -> bool {
    fn call(v: &RhsV) -> bool {
        matches!(v, RhsV::Call(c) if c.0 == "rand-int" || c.0 == "rand-float" || c.1.iter().any(call))
    }
    match a {
        RAction::Make { id, attr, value, referent, .. } => call(id) || call(attr) || call(value) || referent.as_ref().is_some_and(call),
        RAction::Call(_) => false,
    }
}

fn trim<T>(m: &mut FxMap<u64, T>) {
    if m.len() > 1 << 16 {
        // (timetags and instantiation numbers grow: the older half is long gone)
        let mut v: Vec<u64> = m.keys().copied().collect();
        let mid = v.len() / 2;
        let cut = *v.select_nth_unstable(mid).1;
        m.retain(|&t, _| t >= cut);
    }
}

impl Kernel {
    /// The operator selected in a substate.
    pub fn pick_selected(&mut self, w: u32) {
        let c = &mut self.conf;
        if c.err > 0.0 {
            c.picks.sel.insert(self.wmes.get(w).tt, c.err);
            trim(&mut c.picks.sel);
        }
    }

    /// The backtrace goes through a justification that rests on uncertain picks.
    pub fn pick_backtraced_inst(&mut self, inst: u32) {
        if self.conf.filter == ChunkFilter::Confident {
            let p = self.insts.get(inst).prod;
            if p != NIL && self.prods[p as usize].actions.iter().any(random_action) {
                self.conf.seen.insert(RANDOM, 1.0);
            }
        }
        if self.conf.picks.inherited.is_empty() {
            return;
        }
        if let Some(v) = self.conf.picks.inherited.get(&self.insts.get(inst).i_id) {
            for &tt in v {
                if tt == RANDOM {
                    self.conf.seen.insert(tt, 1.0);
                } else if let Some(&p) = self.conf.picks.sel.get(&tt) {
                    self.conf.seen.insert(tt, p);
                }
            }
        }
    }

    pub fn pick_inherit(&mut self, i_id: u64, seen: Vec<u64>) {
        self.conf.picks.inherited.insert(i_id, seen);
        trim(&mut self.conf.picks.inherited);
    }

    pub fn pick_reset(&mut self) {
        let p = &mut self.conf.picks;
        p.sel.clear();
        p.inherited.clear();
    }

    /// The results are one numeric preference for an operator that a rule learned from the same
    /// source already gives a value: the result is one more observation of that value.
    pub fn pick_update_numeric(&mut self, inst: u32) -> bool {
        if self.conf.filter != ChunkFilter::Confident || self.ebc.results.len() != 1 {
            return false;
        }
        let r = self.ebc.results[0];
        let x = self.prefs.get(r).clone();
        let iprod = self.insts.get(inst).prod;
        if x.ty != NUMERIC_INDIFFERENT || iprod == NIL || x.attr != self.pre.operator || !self.isa_goal(x.id) {
            return false;
        }
        let origin = self.original_rule_name(iprod);
        let s = self.idd(x.id).operator_slot;
        let mut q = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while q != NIL {
            let y = self.prefs.get(q);
            let (next, i) = (y.tlink.next, y.inst);
            if y.value == x.value && i != NIL && i != inst {
                let p = self.insts.get(i).prod;
                if p != NIL && self.prods[p as usize].ty == ProdType::Chunk && self.prods[p as usize].rl.rule && self.original_rule_name(p) == origin {
                    self.pick_absorb(r, q, p);
                    return true;
                }
            }
            q = next;
        }
        false
    }

    /// A numeric result is one more observation for the learned rule `p`, whose preference for
    /// the same operator is `q`. (As with a chunk's own result, one of the two counts.)
    fn pick_absorb(&mut self, r: u32, q: u32, p: u32) {
        self.pick_observe(p, self.sym_number(self.prefs.get(r).referent));
        self.conf.picks.stats[1] += 1;
        let mut head = q;
        while self.prefs.get(head).prev_clone != NIL {
            head = self.prefs.get(head).prev_clone;
        }
        if self.prefs.get(r).next_clone == NIL {
            self.prefs.get_mut(r).next_clone = head;
            self.prefs.get_mut(head).prev_clone = r;
        }
    }

    /// A numeric chunk has the conditions of the rule `dup`: its value goes into that rule.
    pub fn pick_duplicate_numeric(&mut self, dup: &str) {
        if self.conf.filter != ChunkFilter::Confident || !self.pick_numeric_result() {
            return;
        }
        let r = self.ebc.results[0];
        let x = self.prefs.get(r).clone();
        let s = self.idd(x.id).operator_slot;
        let mut q = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while q != NIL {
            let y = self.prefs.get(q);
            let p = if y.inst != NIL { self.insts.get(y.inst).prod } else { NIL };
            if y.value == x.value && p != NIL && q != r && self.prods[p as usize].rl.rule && &*self.prods[p as usize].name == dup {
                self.pick_absorb(r, q, p);
                return;
            }
            q = self.prefs.get(q).tlink.next;
        }
    }

    /// The preference is a substate's result, and the learned rule's copy of it is there. (Soar
    /// 9.6.6 adds up both for as long as the substate lasts.)
    pub fn pick_has_higher_clone(&self, p: u32) -> bool {
        let x = self.prefs.get(p);
        let l = self.insts.get(x.inst).match_goal_level;
        let above = |mut c: u32, next: bool| {
            while c != NIL {
                let y = self.prefs.get(c);
                if self.insts.get(y.inst).match_goal_level < l {
                    return true;
                }
                c = if next { y.next_clone } else { y.prev_clone };
            }
            false
        };
        above(x.next_clone, true) || above(x.prev_clone, false)
    }

    fn pick_observe(&mut self, p: u32, v: f64) {
        if !self.conf_whole() {
            // (a mean of starting values, until there is evidence)
            let r = &mut self.prods[p as usize].rl;
            if r.conf.n() == 0.0 && r.update_count == 0.0 {
                r.conf.starts = r.conf.starts.max(1.0) + 1.0;
                r.efr += (v - r.ecr - r.efr) / r.conf.starts;
                self.rl_set_rule_value(p);
            }
            return;
        }
        let r = &mut self.prods[p as usize].rl;
        // (it is worked out inside the agent, so it counts as simulated)
        let real = !self.conf.kinds;
        let a = 1.0 / (if real { r.conf.real.n } else { r.conf.sim.n } + 1.0);
        self.conf_note_surprise(p, real, v);
        let r = &mut self.prods[p as usize].rl;
        let old = r.ecr + r.efr;
        r.efr += a * (v - old);
        r.update_count += 1.0;
        if let Some(v) = self.conf_update_rule(p, real, a, v - old, old, 0.0) {
            let r = &mut self.prods[p as usize].rl;
            r.efr = v - r.ecr;
        }
        self.rl_set_rule_value(p);
    }

    /// A chunk that is an RL rule starts from one observation, if its result is one.
    pub fn pick_new_rl_chunk(&mut self, p: u32) {
        if !self.conf_whole() {
            return;
        }
        let exp = self.rl.p.decay_mode == DECAY_EXP;
        let r = &mut self.prods[p as usize].rl;
        if r.rule && r.conf == RlConf::NONE {
            let q = r.ecr + r.efr;
            let e = if self.conf.kinds { &mut r.conf.sim } else { &mut r.conf.real };
            e.n = 1.0;
            e.q = q;
            if exp {
                // (the step after it is 1/2, not 1, which would forget the chunk's own value)
                r.update_count = 1.0;
            }
        }
    }

    /// The results are one numeric preference for an operator.
    pub fn pick_numeric_result(&self) -> bool {
        self.ebc.results.len() == 1 && {
            let x = self.prefs.get(self.ebc.results[0]);
            x.ty == NUMERIC_INDIFFERENT && x.attr == self.pre.operator
        }
    }
}
