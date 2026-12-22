//! Decision confidence (Soar-Rust pilot, not in Soar 9.6.6; everything here is off by default).
//!
//! Each RL rule keeps, beside its value, how much evidence the value rests on (`RlConf`). When
//! a decision comes down to numeric preferences, the best candidate is compared with each of
//! the others: it is confidently better (the interval around the difference excludes zero),
//! confidently equivalent (the interval lies inside the margin), or the comparison is
//! unresolved. With `decide confidence impasse on` an unresolved decision makes an
//! `^impasse uncertain` substate. `chunk allow-uncertain-operators` uses the same assessment to
//! say which operator selections a chunk may depend on.

use super::core::*;
use super::list::NIL;
use super::sym::Sym;

/// Which operator selections chunks may depend on (`chunk allow-uncertain-operators`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum ChunkFilter {
    /// Any (Soar 9.6.6).
    #[default]
    On,
    /// None made by a numeric or random choice.
    Off,
    /// Numeric choices whose combined error probability is at most `max_error`.
    Confident,
}

/// The least step of the carried error.
const CARRY: f64 = 0.1;

/// The evidence behind an RL rule's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RlConf {
    /// Updates seen while tracking was on.
    pub n: f64,
    /// The sum of the squared weights of the updates in the value (1 / effective sample size).
    pub w2: f64,
    /// The mean squared temporal-difference error, less the value's own error.
    pub var: f64,
    /// Squared error inherited from the values of the operators that followed.
    pub carried: f64,
}

impl RlConf {
    pub const NONE: RlConf = RlConf { n: 0.0, w2: 1.0, var: 0.0, carried: 0.0 };

    /// The squared standard error of the value. `prior` counts as one observation of the
    /// variance, so a few identical outcomes do not look certain.
    pub fn se2(&self, prior: f64) -> f64 {
        if self.n == 0.0 {
            return f64::INFINITY;
        }
        (self.var * (self.n - 1.0) + prior) / self.n * self.w2 + self.carried
    }

    /// One update with step `a`, temporal-difference error `delta`, and next value error
    /// `next` (already discounted).
    pub fn update(&mut self, a: f64, delta: f64, next: f64) {
        let a = a.clamp(0.0, 1.0);
        if a == 0.0 {
            return;
        }
        if self.n > 0.0 {
            self.var += (delta * delta / (1.0 + self.w2) - self.var) / self.n;
        }
        self.n += 1.0;
        self.w2 = (1.0 - a) * (1.0 - a) * self.w2 + a * a;
        // (the followers' errors as they are now, not as they were at first)
        self.carried += a.max(CARRY) * (next - self.carried);
    }
}

#[derive(Clone, Debug)]
pub struct Confidence {
    /// `decide confidence impasse`.
    pub impasse: bool,
    pub filter: ChunkFilter,
    /// Value differences within this are equivalent.
    pub margin: f64,
    /// The half-width of the interval, in standard errors.
    pub z: f64,
    /// The variance assumed of one outcome before there is evidence.
    pub variance: f64,
    /// Decision cycles an uncertain impasse may last.
    pub budget: u32,
    /// The error probability a chunk may carry.
    pub max_error: f64,
    /// How often a result must have come about without a pick before the pick is taken not to
    /// matter.
    pub agree: usize,
    /// Print (and save) rules without the evidence, as Soar 9.6.6 can read them.
    pub plain: bool,
    /// `uncertain`, made when the impasse is first turned on (so that symbol order is
    /// otherwise as in Soar 9.6.6).
    pub sym: Sym,
    /// Decision cycles spent in the current uncertain impasse.
    pub age: u32,
    /// The squared error of the value the next RL update bootstraps from.
    pub next_se2: f64,
    /// The error probability of the selection being made (0: it is certain).
    pub err: f64,
    /// The selection being made is among equivalent operators, and what is noted of it.
    pub equal: bool,
    pub note: Option<super::pick::Pick>,
    /// The operators found equivalent to the best one, with it.
    eq: Vec<u32>,
    pub picks: super::pick::Picks,
    /// Uncertain selections the current backtrace reached.
    pub seen: super::fx::FxMap<u64, f64>,
    /// Impasses made, and how they ended: better, equivalent, out of budget.
    pub stats: [u64; 4],
    /// Rules not learned because of an uncertain selection.
    pub refused: u64,
}

impl Default for Confidence {
    fn default() -> Self {
        Confidence {
            impasse: false,
            filter: ChunkFilter::On,
            margin: 0.1,
            z: 2.0,
            variance: 1.0,
            budget: 500,
            max_error: 0.001,
            agree: 6,
            plain: false,
            sym: NIL,
            age: 0,
            next_se2: 0.0,
            err: 0.0,
            equal: false,
            note: None,
            eq: vec![],
            picks: Default::default(),
            seen: Default::default(),
            stats: [0; 4],
            refused: 0,
        }
    }
}

/// How a numeric decision stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Standing {
    /// The candidate is better than every other; the error probability.
    Better(u32, f64),
    Equivalent,
    Unresolved,
}

/// The upper tail of the standard normal distribution (Abramowitz and Stegun 26.2.17).
fn tail(z: f64) -> f64 {
    if z == f64::INFINITY {
        return 0.0;
    }
    let t = 1.0 / (1.0 + 0.2316419 * z);
    let p = t * (0.319381530 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    p * (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

impl Kernel {
    /// Evidence is tracked.
    #[inline]
    pub fn conf_on(&self) -> bool {
        self.conf.impasse || self.conf.filter != ChunkFilter::On
    }

    /// The evidence written after an RL rule's value: count, variance, the sum of the squared
    /// weights (1/count unless given) and the inherited error.
    pub fn conf_from_text(&mut self, p: &crate::syntax::Production, pi: u32) {
        let e = crate::parse::with_prod_meta(&p.name, |m| m.evidence.clone());
        let Some(&n) = e.first() else { return };
        let r = &mut self.prods[pi as usize].rl;
        // (RL's own count of updates goes on from it: with `decay-mode exp` it sets the rate)
        r.update_count = n;
        r.conf = RlConf::NONE;
        if n > 0.0 {
            let var = e.get(1).copied().unwrap_or(self.conf.variance);
            r.conf = RlConf { n, var, w2: e.get(2).copied().unwrap_or(1.0 / n), carried: e.get(3).copied().unwrap_or(0.0) };
        }
    }

    /// The evidence as it is written after the value, if there is any: the numbers, and what
    /// they are.
    pub fn conf_text(&self, prod: u32) -> Option<(String, &'static str)> {
        let c = &self.prods[prod as usize].rl.conf;
        if self.conf.plain || c.n == 0.0 {
            return None;
        }
        let f = crate::cli::decide::g6;
        let mut o = format!(", {}, {}", f(c.n), f(c.var));
        let mut what = "value, count, variance";
        // (the last two only when they are not what they would be taken to be)
        if c.carried > 1e-9 {
            o.push_str(&format!(", {}, {}", f(c.w2), f(c.carried)));
            what = "value, count, variance, weight, inherited error";
        } else if (c.w2 * c.n - 1.0).abs() > 1e-6 {
            o.push_str(&format!(", {}", f(c.w2)));
            what = "value, count, variance, weight";
        }
        Some((o, what))
    }

    /// Selection knowledge is collected (`chunk add-osk`, which confident chunks need).
    #[inline]
    pub fn osk_on(&self) -> bool {
        self.add_osk || self.conf.filter == ChunkFilter::Confident
    }

    /// A candidate's value and its squared standard error. A numeric preference that is not
    /// from an RL rule is exact; a candidate with no numeric preference is unknown.
    pub fn conf_value(&mut self, s: u32, cand: u32) -> (f64, f64) {
        let cv = self.prefs.get(cand).value;
        // (with learning off an RL rule's value is not an estimate: nothing will change it)
        let learning = self.rl_on();
        let (mut n, mut se2) = (0u32, 0.0);
        let mut p = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while p != NIL {
            let x = self.prefs.get(p);
            if x.value == cv {
                n += 1;
                if learning && x.inst != NIL {
                    let pr = self.insts.get(x.inst).prod;
                    if pr != NIL && self.prods[pr as usize].rl.rule {
                        se2 += self.prods[pr as usize].rl.conf.se2(self.conf.variance);
                    }
                }
            }
            p = x.tlink.next;
        }
        if n == 0 {
            se2 = f64::INFINITY;
        } else if self.explore.avg {
            se2 /= (n * n) as f64;
        }
        (self.candidate_value(s, cand), se2)
    }

    /// Where the decision among these (mutually indifferent) candidates stands.
    pub fn conf_assess(&mut self, s: u32, candidates: u32) -> Standing {
        let mut v = vec![];
        let mut c = candidates;
        while c != NIL {
            let (q, e) = self.conf_value(s, c);
            v.push((c, q, e));
            c = self.prefs.get(c).next_candidate;
        }
        let top = v.iter().copied().reduce(|a, b| if b.1 > a.1 { b } else { a }).unwrap();
        self.conf.eq.clear();
        self.conf.eq.push(top.0);
        let (mut err, mut equal) = (0.0, false);
        for x in v.iter().filter(|x| x.0 != top.0) {
            let d = top.1 - x.1;
            let se = (top.2 + x.2).sqrt();
            if se == f64::INFINITY {
                return Standing::Unresolved;
            }
            if d - self.conf.z * se > 0.0 {
                err += tail(if se == 0.0 { f64::INFINITY } else { d / se });
            } else if d + self.conf.z * se <= self.conf.margin {
                equal = true;
                self.conf.eq.push(x.0);
            } else {
                return Standing::Unresolved;
            }
        }
        if equal { Standing::Equivalent } else { Standing::Better(top.0, err) }
    }

    /// The candidate of the highest value (only looked at when confidence is on).
    pub fn conf_top(&self, s: u32, candidates: u32) -> u32 {
        if !self.conf_on() {
            return NIL;
        }
        let (mut best, mut c) = (candidates, candidates);
        while c != NIL {
            if self.candidate_value(s, c) > self.candidate_value(s, best) {
                best = c;
            }
            c = self.prefs.get(c).next_candidate;
        }
        best
    }

    /// An uncertain impasse may be made here: not inside another one (whose substates work
    /// with the values as they are).
    fn conf_may_impasse(&self, goal: Sym) -> bool {
        let mut g = goal;
        while g != NIL {
            if self.idd(g).impasse_type == UNCERTAIN_IMPASSE {
                return false;
            }
            g = self.idd(g).higher_goal;
        }
        true
    }

    /// The numeric decision in this slot. `None`: make (or keep) an uncertain impasse;
    /// `Some(x)`: decide, by the exploration policy unless `x` is a candidate.
    pub fn conf_decide(&mut self, s: u32, candidates: u32) -> Option<u32> {
        let goal = self.slots.get(s).id;
        let lg = self.idd(goal).lower_goal;
        let there = lg != NIL && self.idd(lg).impasse_type == UNCERTAIN_IMPASSE;
        let may = self.conf.impasse && (there || self.conf_may_impasse(goal));
        if there {
            self.conf.age += 1;
            // (an operator at work in the substate is left to finish)
            if self.idd(lg).lower_goal != NIL && self.conf.age <= self.conf.budget {
                return None;
            }
        }
        let st = self.conf_assess(s, candidates);
        if may && st == Standing::Unresolved {
            if !there && self.conf.budget > 0 {
                self.conf.age = 0;
                self.conf.stats[0] += 1;
                self.conf_update_before_impasse(s, candidates, goal);
                return None;
            }
            if there && self.conf.age <= self.conf.budget {
                return None;
            }
        }
        if there {
            self.conf.stats[match st {
                Standing::Better(..) => 1,
                Standing::Equivalent => 2,
                Standing::Unresolved => 3,
            }] += 1;
        }
        match st {
            Standing::Better(c, e) => {
                self.conf.err = e;
                self.conf.eq.clear();
                Some(if self.conf.impasse { c } else { NIL })
            }
            _ => {
                self.conf.err = 1.0;
                if st == Standing::Unresolved {
                    self.conf.eq.clear();
                }
                Some(NIL)
            }
        }
    }

    /// The previous operator's update, before the substate: its rewards are otherwise
    /// collected again at every decision below. It uses the best present value.
    fn conf_update_before_impasse(&mut self, s: u32, candidates: u32, goal: Sym) {
        if !self.rl_on() {
            return;
        }
        let (mut best, mut c) = (candidates, candidates);
        while c != NIL {
            self.compute_value_of_candidate(c, s, 0.0);
            if self.prefs.get(c).numeric_value > self.prefs.get(best).numeric_value {
                best = c;
            }
            c = self.prefs.get(c).next_candidate;
        }
        self.rl_tabulate_reward_values();
        self.conf_set_next(s, best);
        let (v, r) = (self.prefs.get(best).numeric_value, self.prefs.get(best).rl_contribution);
        self.rl_perform_update(v, r, goal, true);
        self.conf.next_se2 = 0.0;
        self.rl_clear_refs(goal);
    }

    /// The error of the value the coming RL update bootstraps from.
    pub fn conf_set_next(&mut self, s: u32, cand: u32) {
        if self.conf_on() {
            let e = self.conf_value(s, cand).1;
            // (an operator without numeric preferences ends the sequence with value 0)
            let known = self.prefs.get(cand).rl_contribution;
            self.conf.next_se2 = if known { e.min(self.conf.variance) } else { 0.0 };
        }
    }

    /// Before a decision phase: a state with an uncertain impasse is decided again.
    pub fn conf_reopen(&mut self) {
        let mut g = self.top_goal;
        while g != NIL {
            let lg = self.idd(g).lower_goal;
            if lg != NIL && self.idd(lg).impasse_type == UNCERTAIN_IMPASSE {
                let s = self.idd(g).operator_slot;
                self.slots.get_mut(s).changed = true;
                let h = self.highest_goal_whose_context_changed;
                if h == NIL || self.level(h) > self.level(g) {
                    self.highest_goal_whose_context_changed = g;
                }
            }
            g = lg;
        }
    }

    /// The selected operator's element: remember how certain the selection was.
    pub fn conf_selected(&mut self, goal: Sym, w: u32) {
        if self.conf.filter != ChunkFilter::On && self.level(goal) > TOP_GOAL_LEVEL {
            self.pick_selected(goal, w);
        }
    }

    /// `chosen` is one of the operators that are equivalent.
    pub fn conf_among_equals(&self, chosen: u32) -> bool {
        self.conf.eq.contains(&chosen)
    }

    /// A backtraced condition on a selected operator of the substate.
    pub fn conf_backtraced(&mut self, w: u32) {
        if self.conf.picks.sel.is_empty() || w == NIL || self.wmes.get(w).attr != self.pre.operator {
            return;
        }
        let tt = self.wmes.get(w).tt;
        if let Some(e) = self.conf.picks.sel.get(&tt).map(|p| p.err) {
            self.conf.seen.insert(tt, e);
        }
    }

    /// The uncertain selections the backtrace reached, if they are too uncertain for a rule.
    pub fn conf_uncertain(&mut self) -> Vec<u64> {
        let e: f64 = self.conf.seen.values().sum();
        let no = match self.conf.filter {
            ChunkFilter::On => false,
            ChunkFilter::Off => !self.conf.seen.is_empty(),
            ChunkFilter::Confident => e > self.conf.max_error,
        };
        let seen = std::mem::take(&mut self.conf.seen);
        if no { seen.into_keys().collect() } else { vec![] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averaging_gives_the_usual_standard_error() {
        // outcomes 1, 0, 1, 0, ... averaged with step 1/n
        let (mut c, mut q) = (RlConf::NONE, 0.0);
        for i in 0..1000 {
            let r = if i % 2 == 0 { 1.0 } else { 0.0 };
            let a = 1.0 / (i as f64 + 1.0);
            c.update(a, r - q, 0.0);
            q += a * (r - q);
        }
        let se2 = c.se2(1.0);
        assert!((se2 - 0.25 / 1000.0).abs() < 0.02 * 0.25 / 1000.0, "{}", se2);
    }

    #[test]
    fn constant_rate_stops_gaining_certainty() {
        let mut c = RlConf::NONE;
        for _ in 0..1000 {
            c.update(0.3, 1.0, 0.0);
        }
        assert!((1.0 / c.w2 - (2.0 - 0.3) / 0.3).abs() < 1e-9);
    }

    #[test]
    fn tail_values() {
        assert!((tail(0.0) - 0.5).abs() < 1e-6);
        assert!((tail(3.0) - 0.0013499).abs() < 1e-6);
    }
}
