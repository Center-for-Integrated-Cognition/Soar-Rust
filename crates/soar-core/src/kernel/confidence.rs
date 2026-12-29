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

/// An impasse is left once this much of the error is the model's own.
const STUCK: f64 = 0.8;

/// How many standard errors a rule's real and simulated outcomes must be apart for the model to
/// be doubted on that rule's own evidence. (It is looked at after every update, so a lower bar
/// is passed by chance too often.)
const CLEARLY: f64 = 4.0;

/// How many standard deviations the disagreements of all rules together must be above what a
/// right model gives.
const CHANCE: f64 = 2.0;

/// One kind of evidence for an RL rule's value: from real rewards, or from simulated ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evidence {
    /// Updates seen while tracking was on.
    pub n: f64,
    /// The sum of the squared weights of the updates in the value (1 / effective sample size).
    pub w2: f64,
    /// The mean squared temporal-difference error, less the value's own error.
    pub var: f64,
    /// Squared error inherited from the values of the operators that followed.
    pub carried: f64,
    /// The part of `carried` that more simulation would not remove.
    pub fixed: f64,
    /// The value by this evidence alone.
    pub q: f64,
}

impl Evidence {
    const NONE: Evidence = Evidence { n: 0.0, w2: 1.0, var: 0.0, carried: 0.0, fixed: 0.0, q: 0.0 };

    /// One update towards `target` with step `a`; `next` is the next value's squared error and
    /// the part of it that is fixed (already discounted).
    fn update(&mut self, a: f64, target: f64, next: (f64, f64)) {
        let delta = target - self.q;
        self.q += a * delta;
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
        self.carried += a.max(CARRY) * (next.0 - self.carried);
        self.fixed += a.max(CARRY) * (next.1 - self.fixed);
    }
}

/// The evidence behind an RL rule's value. Real and simulated experience are kept apart, so
/// that where they disagree the real one can win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RlConf {
    pub real: Evidence,
    pub sim: Evidence,
    /// What this rule says about the model's error (`Confidence::bias`): weight, weighted
    /// squared error, and the variance of that if the model were right.
    pub said: [f64; 3],
    /// How far apart the real and the simulated outcomes are (`Kernel::outcomes_apart`).
    pub apart: (f64, f64),
    /// Results the value started from (without evidence yet).
    pub starts: f64,
}

impl RlConf {
    pub const NONE: RlConf = RlConf { real: Evidence::NONE, sim: Evidence::NONE, said: [0.0; 3], apart: (0.0, 0.0), starts: 0.0 };

    pub fn n(&self) -> f64 {
        self.real.n + self.sim.n
    }

    pub fn mixed(&self) -> bool {
        self.real.n > 0.0 && self.sim.n > 0.0
    }

    fn kind(&mut self, real: bool) -> &mut Evidence {
        if real { &mut self.real } else { &mut self.sim }
    }

    /// The variance of an outcome, over both kinds.
    pub fn var(&self) -> f64 {
        if self.n() == 0.0 { 0.0 } else { (self.real.var * self.real.n + self.sim.var * self.sim.n) / self.n() }
    }

    /// The squared standard errors of the two values, without what they inherit. The variance
    /// of an outcome is taken to be the same for both (a few lucky real outcomes would
    /// otherwise look more certain than many simulated ones), and `prior` counts as one
    /// observation of it, so a few identical outcomes do not look certain.
    fn own(&self, prior: f64) -> (f64, f64) {
        let v = (self.var() * (self.n() - 1.0) + prior) / self.n();
        let e = |k: &Evidence| if k.n == 0.0 { f64::INFINITY } else { v * k.w2 };
        (e(&self.real), e(&self.sim))
    }

    /// The model's squared error for this rule: `bias2` as over all rules, or more where its
    /// simulated and real outcomes clearly differ.
    fn bias2(&self, bias2: f64) -> f64 {
        let (d2, s2) = self.apart;
        if d2 > CLEARLY * CLEARLY * s2 { bias2.max(d2 - s2) } else { bias2 }
    }

    /// The share of the real value in the combined one (weights by precision, where the
    /// simulated value's error includes the model's).
    fn share(&self, prior: f64, bias2: f64) -> f64 {
        if self.sim.n == 0.0 {
            return 1.0;
        }
        if self.real.n == 0.0 {
            return 0.0;
        }
        let (r, m) = self.own(prior);
        let m = m + self.bias2(bias2);
        if r + m == 0.0 { 0.5 } else { m / (r + m) }
    }

    /// The combined value.
    fn value(&self, prior: f64, bias2: f64) -> f64 {
        let w = self.share(prior, bias2);
        w * self.real.q + (1.0 - w) * self.sim.q
    }

    /// The squared standard error of the value, and what would be left of it after endless
    /// simulation.
    pub fn se2(&self, prior: f64, bias2: f64) -> (f64, f64) {
        if self.n() == 0.0 {
            return (f64::INFINITY, 0.0);
        }
        let b = self.bias2(bias2);
        let both = |r: f64, m: f64| match (r, m) {
            (f64::INFINITY, m) => m,
            (r, f64::INFINITY) => r,
            (r, m) if r + m == 0.0 => 0.0,
            (r, m) => r * m / (r + m),
        };
        let w = self.share(prior, bias2);
        let (r, m) = self.own(prior);
        (
            both(r, m + b) + w * self.real.carried + (1.0 - w) * self.sim.carried,
            both(r, b) + w * self.real.fixed + (1.0 - w) * self.sim.fixed,
        )
    }

    /// One update, from a real or a simulated reward: step `a`, temporal-difference error
    /// `delta` of the value `old`, and the next value's error.
    pub fn update(&mut self, real: bool, a: f64, delta: f64, old: f64, next: (f64, f64)) {
        let e = self.kind(real);
        if e.n == 0.0 {
            e.q = old;
        }
        e.update(a, old + delta, next);
    }

    /// The sum of the squared weights over both kinds (their effective sample sizes add up).
    fn w2(&self) -> f64 {
        let s = |e: &Evidence| if e.n == 0.0 { 0.0 } else { 1.0 / e.w2 };
        1.0 / (s(&self.real) + s(&self.sim))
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
    /// So many outcomes in a row without a surprise halve the variance that is assumed (0: it stays).
    pub calm: f64,
    /// Outcomes since the last surprise: one unlike the others of its RL rule and kind.
    pub unsurprised: f64,
    /// Some outcome was worth something. Until then nothing is a surprise, and that tells nothing.
    pub worth: bool,
    /// In an imagined walk, take the least tried of the operators that are equally good so far.
    pub spread: bool,
    /// Forget RL rules made by templates that were never updated, once they no longer match and there are
    /// so many (0: never).
    pub forget: usize,
    pub old: super::forget::Forget,
    /// Decision cycles an uncertain impasse may last.
    pub budget: u32,
    /// The error probability a chunk may carry.
    pub max_error: f64,
    /// How often a result must have come about without a pick before the pick is taken not to
    /// matter.
    pub agree: usize,
    /// Print (and save) rules without the evidence, as Soar 9.6.6 can read them.
    pub plain: bool,
    /// Real and simulated evidence are kept apart (off: all counts as real).
    pub kinds: bool,
    /// Values are worked out again from the one-step records (off: RL's usual update).
    pub records: bool,
    /// The model is judged by its one-step outcomes (off: it is taken to be right).
    pub judge: bool,
    /// Make an impasse after a failed expectation (`kernel/expect.rs`).
    pub expect: bool,
    pub exp: super::expect::Expectation,
    pub silent: super::silent::Silent,
    /// `uncertain`, made when the impasse is first turned on (so that symbol order is
    /// otherwise as in Soar 9.6.6).
    pub sym: Sym,
    /// Decision cycles spent in the current uncertain impasse.
    pub age: u32,
    /// The squared error of the value the next RL update bootstraps from, and the fixed part.
    pub next_se2: (f64, f64),
    /// The situation the next RL update bootstraps from.
    pub next: super::onestep::Next,
    /// The model's squared error over all RL rules with both real and simulated evidence:
    /// sums of what they say (`RlConf::said`).
    bias: [f64; 3],
    /// The unresolved decision is one that more simulation would not settle.
    pub stuck: bool,
    /// Rewards of substates that came from a real one, and that did not.
    pub traced: [u64; 2],
    /// The error probability of the selection being made (0: it is certain).
    pub err: f64,
    /// The selection being made is among equivalent operators, and what is noted of it.
    pub equal: bool,
    pub note: Option<super::pick::Pick>,
    /// The operators found equivalent to the best one, with it.
    eq: Vec<u32>,
    /// The operators found worse than the best one: with the impasse on they are not explored.
    pub worse: Vec<u32>,
    pub picks: super::pick::Picks,
    /// Uncertain selections the current backtrace reached.
    pub seen: super::fx::FxMap<u64, f64>,
    /// Impasses made, and how they ended: better, equivalent, out of budget, or no use because
    /// what is left of the error is the model's.
    pub stats: [u64; 5],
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
            calm: 30.0,
            unsurprised: 0.0,
            worth: false,
            spread: true,
            forget: super::forget::MANY,
            old: Default::default(),
            budget: 500,
            max_error: 0.001,
            agree: 6,
            plain: false,
            kinds: true,
            records: true,
            judge: true,
            expect: false,
            exp: Default::default(),
            silent: Default::default(),
            sym: NIL,
            age: 0,
            next_se2: (0.0, 0.0),
            next: vec![],
            bias: [0.0; 3],
            stuck: false,
            traced: [0; 2],
            err: 0.0,
            equal: false,
            note: None,
            eq: vec![],
            worse: vec![],
            picks: Default::default(),
            seen: Default::default(),
            stats: [0; 5],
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
    /// Impasses are made over numeric decisions: uncertain ones, or after a failed expectation.
    #[inline]
    pub fn conf_impasses(&self) -> bool {
        self.conf.impasse || self.conf.expect
    }

    /// The variance assumed of outcomes. In a world without surprises a few outcomes tell enough; one surprise, and
    /// it is what it was at first.
    pub fn conf_prior(&self) -> f64 {
        let c = &self.conf;
        if c.calm > 0.0 { c.variance * c.calm / (c.calm + c.unsurprised) } else { c.variance }
    }

    /// Evidence is tracked.
    #[inline]
    pub fn conf_on(&self) -> bool {
        self.conf_impasses() || self.conf.filter != ChunkFilter::On
    }

    /// The model's squared error, by the RL rules that have both kinds of evidence. A rule
    /// counts for more the better its two values are known; differences within the margin do
    /// not matter. The model is trusted until the evidence is against it: more than chance would
    /// give, and one such rule's worth.
    pub fn conf_bias2(&self) -> f64 {
        let m = self.conf.margin.max(1e-3);
        let [w, x, v] = self.conf.bias;
        ((x - CHANCE * v.max(0.0).sqrt()) / (w + m.powi(-4))).max(0.0)
    }

    /// The rule's evidence has changed (or, with `gone`, no longer counts).
    pub fn conf_note_bias(&mut self, prod: u32, gone: bool) {
        let (prior, m) = (self.conf_prior(), self.conf.margin.max(1e-3));
        let apart = if gone || !self.conf.judge { None } else { self.outcomes_apart(prod, prior) };
        if gone {
            self.prods[prod as usize].rl.outcomes = None;
        }
        let (mut said, mut far) = ([0.0; 3], (0.0, 0.0));
        if let Some((d2, s2)) = apart {
            let w = 1.0 / (s2 + m * m).powi(2);
            // (the square of a normal difference has the variance 2 s2^2)
            said = [w, w * (d2 - s2), 2.0 * (w * s2).powi(2)];
            far = (d2, s2);
        }
        let c = &mut self.prods[prod as usize].rl.conf;
        c.apart = far;
        let old = std::mem::replace(&mut c.said, said);
        for (b, (x, y)) in self.conf.bias.iter_mut().zip(said.iter().zip(old)) {
            *b += x - y;
        }
        self.conf.bias[0] = self.conf.bias[0].max(0.0);
    }

    /// An RL rule's update as evidence. Returns the rule's value if it has both kinds.
    pub fn conf_update_rule(&mut self, prod: u32, real: bool, a: f64, delta: f64, old: f64, next: (f64, f64)) -> Option<f64> {
        self.prods[prod as usize].rl.conf.update(real, a, delta, old, next);
        if !self.prods[prod as usize].rl.conf.mixed() {
            return None;
        }
        self.conf_note_bias(prod, false);
        Some(self.conf_combined(prod))
    }

    /// The rule's value by both kinds of evidence.
    pub fn conf_combined(&self, prod: u32) -> f64 {
        self.prods[prod as usize].rl.conf.value(self.conf_prior(), self.conf_bias2())
    }

    /// The squared standard error of the rule's value, and the part simulation cannot remove.
    pub fn conf_se2(&self, prod: u32) -> (f64, f64) {
        let e = self.prods[prod as usize].rl.conf.se2(self.conf_prior(), self.conf_bias2());
        if self.silent_rule(prod) { (e.0, e.0) } else { e }
    }

    /// The reward (these elements) on a substate's reward-link is real if it was made from a reward on the
    /// top state's reward-link; anything else is the agent's own (a simulation's, for one).
    pub fn conf_reward_is_real(&mut self, ws: &[u32]) -> bool {
        let Some(top) = self.idd(self.top_goal).rl.as_ref().map(|d| d.link) else { return false };
        self.ebc_backtrace_number += 1;
        let bt = self.ebc_backtrace_number;
        let mut left: Vec<u32> = ws.iter().map(|&w| self.wmes.get(w).pref).collect();
        while let Some(p) = left.pop() {
            let i = if p == NIL { NIL } else { self.prefs.get(p).inst };
            if i == NIL || self.insts.get(i).freed || self.insts.get(i).backtrace_number == bt {
                continue;
            }
            self.insts.get_mut(i).backtrace_number = bt;
            for c in self.insts.get(i).conds.iter().filter(|c| c.kind == 0) {
                if c.id == top && c.attr == self.pre.reward {
                    self.conf.traced[0] += 1;
                    return true;
                }
                if c.level > TOP_GOAL_LEVEL {
                    left.push(c.trace);
                }
            }
        }
        self.conf.traced[1] += 1;
        false
    }

    /// The evidence written after an RL rule's value: count, variance, the sum of the squared
    /// weights (1/count unless given), the inherited error, the simulated part of the count, and
    /// if there are both kinds the simulated and the real value.
    pub fn conf_from_text(&mut self, p: &crate::syntax::Production, pi: u32) {
        let e = crate::parse::with_prod_meta(&p.name, |m| m.evidence.clone());
        let Some(&n) = e.first() else { return };
        let r = &mut self.prods[pi as usize].rl;
        // (RL's own count of updates goes on from it: with `decay-mode exp` it sets the rate)
        r.update_count = n;
        r.conf = RlConf::NONE;
        if n > 0.0 {
            let v = r.ecr + r.efr;
            let at = |i: usize, or: f64| e.get(i).copied().unwrap_or(or);
            let (var, w2, carried) = (at(1, self.conf.variance), at(2, 1.0 / n), at(3, 0.0));
            let sim = at(4, 0.0).min(n);
            let part = |k: f64, q: f64| if k > 0.0 { Evidence { n: k, var, w2: (w2 * n / k).min(1.0), carried, fixed: 0.0, q } } else { Evidence::NONE };
            r.conf.sim = part(sim, at(5, v));
            r.conf.real = part(n - sim, at(6, v));
            self.conf_note_bias(pi, false);
        }
    }

    /// The evidence as it is written after the value, if there is any: the numbers, and what
    /// they are.
    pub fn conf_text(&self, prod: u32) -> Option<(String, String)> {
        let c = &self.prods[prod as usize].rl.conf;
        if self.conf.plain || c.n() == 0.0 {
            return None;
        }
        let w = c.share(self.conf_prior(), self.conf_bias2());
        let carried = w * c.real.carried + (1.0 - w) * c.sim.carried;
        let mut v = vec![("count", c.n()), ("variance", c.var()), ("weight", c.w2()), ("inherited error", carried), ("simulated count", c.sim.n), ("simulated value", c.sim.q), ("real value", c.real.q)];
        // (the last ones only when they are not what they would be taken to be)
        v.truncate(if c.mixed() {
            7
        } else if c.sim.n > 0.0 {
            5
        } else if carried > 1e-9 {
            4
        } else if (c.w2() * c.n() - 1.0).abs() > 1e-6 {
            3
        } else {
            2
        });
        let f = crate::cli::decide::g6;
        let o = v.iter().map(|x| format!(", {}", f(x.1))).collect();
        Some((o, format!("value, {}", v.iter().map(|x| x.0).collect::<Vec<_>>().join(", "))))
    }

    /// Selection knowledge is collected (`chunk add-osk`, which confident chunks need).
    #[inline]
    pub fn osk_on(&self) -> bool {
        self.add_osk || self.conf.filter == ChunkFilter::Confident
    }

    /// A candidate's value, its squared standard error, and the part of that which simulation
    /// cannot remove. A numeric preference that is not
    /// from an RL rule is exact; a candidate with no numeric preference is unknown.
    pub fn conf_value(&mut self, s: u32, cand: u32) -> (f64, (f64, f64)) {
        let cv = self.prefs.get(cand).value;
        // (with learning off an RL rule's value is not an estimate: nothing will change it)
        let learning = self.rl_on();
        let (mut n, mut se2) = (0u32, (0.0, 0.0));
        let mut p = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while p != NIL {
            let x = self.prefs.get(p);
            if x.value == cv {
                n += 1;
                if learning && x.inst != NIL {
                    let pr = self.insts.get(x.inst).prod;
                    if pr != NIL && self.prods[pr as usize].rl.rule {
                        let e = self.conf_se2(pr);
                        se2 = (se2.0 + e.0, se2.1 + e.1);
                    }
                }
            }
            p = x.tlink.next;
        }
        if n == 0 {
            se2.0 = f64::INFINITY;
        } else if self.explore.avg {
            let k = (n * n) as f64;
            se2 = (se2.0 / k, se2.1 / k);
        }
        (self.candidate_value(s, cand), se2)
    }

    /// Where the decision among these (mutually indifferent) candidates stands.
    pub fn conf_assess(&mut self, s: u32, candidates: u32) -> Standing {
        let mut v = vec![];
        let mut c = candidates;
        while c != NIL {
            let (q, mut e) = self.conf_value(s, c);
            if self.conf.impasse && self.silent(s, self.prefs.get(c).value) {
                e.1 = e.0;
            }
            v.push((c, q, e));
            c = self.prefs.get(c).next_candidate;
        }
        let top = v.iter().copied().reduce(|a, b| if b.1 > a.1 { b } else { a }).unwrap();
        self.conf.eq.clear();
        self.conf.eq.push(top.0);
        let z = self.conf.z;
        self.conf.worse = v.iter().filter(|x| top.1 - x.1 > z * (top.2 .0 + x.2 .0).sqrt()).map(|x| x.0).collect();
        let (mut err, mut equal, mut open) = (0.0, false, false);
        self.conf.stuck = true;
        for x in v.iter().filter(|x| x.0 != top.0) {
            let d = top.1 - x.1;
            let (e, fixed) = (top.2 .0 + x.2 .0, top.2 .1 + x.2 .1);
            let se = e.sqrt();
            if se == f64::INFINITY {
                if fixed == f64::INFINITY {
                    open = true;
                    continue;
                }
                self.conf.stuck = false;
                return Standing::Unresolved;
            }
            if d - self.conf.z * se > 0.0 {
                err += tail(if se == 0.0 { f64::INFINITY } else { d / se });
            } else if d + self.conf.z * se <= self.conf.margin {
                equal = true;
                self.conf.eq.push(x.0);
            } else {
                open = true;
                self.conf.stuck &= fixed >= STUCK * e;
            }
        }
        if open {
            return Standing::Unresolved;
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

    /// Some numeric preference in this slot is an RL rule's: an estimate, not a statement.
    pub fn conf_estimated(&self, s: u32) -> bool {
        let mut p = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while p != NIL {
            let x = self.prefs.get(p);
            if x.inst != NIL {
                let pr = self.insts.get(x.inst).prod;
                if pr != NIL && self.prods[pr as usize].rl.rule {
                    return true;
                }
            }
            p = x.tlink.next;
        }
        false
    }

    /// An uncertain impasse may be made here: not inside another one (whose substates work
    /// with the values as they are).
    fn conf_may_impasse(&self, goal: Sym) -> bool {
        !self.conf_cut_off(goal)
    }

    /// The state goes because an uncertain impasse, its own or one above it, is over: what it was
    /// doing was cut off, and nothing can be said of what would have followed.
    pub fn conf_cut_off(&self, goal: Sym) -> bool {
        let mut g = goal;
        while g != NIL {
            if self.idd(g).impasse_type == UNCERTAIN_IMPASSE {
                return true;
            }
            g = self.idd(g).higher_goal;
        }
        false
    }

    /// A numeric result is an estimate of all that follows its operator, and so evidence for the
    /// value. Otherwise it is only what the value starts from.
    pub fn conf_whole(&self) -> bool {
        // (after a failed expectation the substate says what to test, not what to expect)
        // (and with a discount rate above 0 the value has more to it than the substate has said)
        !self.conf.exp.open && self.rl.p.discount_rate == 0.0
    }

    /// The numeric decision in this slot. `None`: make (or keep) an uncertain impasse;
    /// `Some(x)`: decide, by the exploration policy unless `x` is a candidate.
    pub fn conf_decide(&mut self, s: u32, candidates: u32) -> Option<u32> {
        let goal = self.slots.get(s).id;
        let lg = self.idd(goal).lower_goal;
        let there = lg != NIL && self.idd(lg).impasse_type == UNCERTAIN_IMPASSE;
        let may = self.conf_impasses() && (there || self.conf_may_impasse(goal));
        if there {
            self.conf.age += 1;
            // (an operator at work in the substate is left to finish)
            if self.idd(lg).lower_goal != NIL && self.conf.age <= self.conf.budget {
                return None;
            }
        }
        let after = there && self.conf.exp.open;
        if after {
            // (it lasts until there is a new RL rule, or the substate has nothing left to do)
            if self.conf.age <= self.conf.budget && self.conf.exp.learned == 0 {
                return None;
            }
            self.expect_close();
        } else if !there && may && !self.expect_think_first(s, candidates) && self.expect_failed(s, candidates) {
            self.conf.age = 0;
            self.conf_update_before_impasse(s, candidates, goal);
            return None;
        }
        let may = may && self.conf.impasse;
        if may && !there {
            self.conf.silent.wait();
        }
        let st = self.conf_assess(s, candidates);
        if may && st == Standing::Unresolved && !self.conf.stuck {
            if !there && self.conf.budget > 0 {
                self.conf.age = 0;
                self.conf.stats[0] += 1;
                self.conf_update_before_impasse(s, candidates, goal);
                self.silent_begin(s, candidates);
                return None;
            }
            // (after a failed expectation it decides; the next decision may be an uncertain one)
            if there && !after && self.conf.age <= self.conf.budget {
                return None;
            }
        }
        if there && !after {
            self.silent_end(s, self.conf.age > self.conf.budget);
            self.conf.stats[match st {
                Standing::Better(..) => 1,
                Standing::Equivalent => 2,
                Standing::Unresolved if self.conf.stuck => 4,
                Standing::Unresolved => 3,
            }] += 1;
        }
        if !self.conf.impasse {
            self.conf.worse.clear();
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
        self.conf.next_se2 = (0.0, 0.0);
        self.conf.next.clear();
        self.rl_clear_refs(goal);
    }

    /// The error of the value the coming RL update bootstraps from.
    pub fn conf_set_next(&mut self, s: u32, cand: u32) {
        if self.conf_on() {
            let e = self.conf_value(s, cand).1;
            // (an operator without numeric preferences ends the sequence with value 0)
            let known = self.prefs.get(cand).rl_contribution;
            let m = self.conf.variance;
            self.conf.next = if known { self.next_situation(s) } else { vec![] };
            self.conf.next_se2 = if known { (e.0.min(m), e.1.min(m)) } else { (0.0, 0.0) };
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
            c.update(true, a, r - q, q, (0.0, 0.0));
            q += a * (r - q);
        }
        let se2 = c.se2(1.0, 0.0).0;
        assert!((se2 - 0.25 / 1000.0).abs() < 0.02 * 0.25 / 1000.0, "{}", se2);
    }

    #[test]
    fn constant_rate_stops_gaining_certainty() {
        let mut c = RlConf::NONE;
        for _ in 0..1000 {
            c.update(true, 0.3, 1.0, 0.0, (0.0, 0.0));
        }
        assert!((1.0 / c.w2() - (2.0 - 0.3) / 0.3).abs() < 1e-9);
    }

    #[test]
    fn real_evidence_wins_over_a_wrong_model() {
        let mut c = RlConf::NONE;
        for i in 0..1000 {
            c.update(false, 1.0 / (i as f64 + 1.0), 1.0 - c.sim.q, c.sim.q, (0.0, 0.0));
        }
        assert!((c.value(1.0, 0.0) - 1.0).abs() < 1e-9);
        for i in 0..20 {
            let v = c.value(1.0, 0.0);
            c.update(true, 1.0 / (i as f64 + 1.0), -v, v, (0.0, 0.0));
            // (as the kernel works it out from the outcomes, which have nothing after them)
            let (r, m) = c.own(1.0);
            c.apart = ((c.real.q - c.sim.q).powi(2), r + m);
        }
        assert!(c.value(1.0, 0.0) < 0.1, "{}", c.value(1.0, 0.0));
        // (with a model known to be off by 0.5, more simulation is no use)
        c.real = Evidence::NONE;
        let (e, fixed) = c.se2(1.0, 0.25);
        assert!(fixed / e > 0.99);
    }

    #[test]
    fn tail_values() {
        assert!((tail(0.0) - 0.5).abs() < 1e-6);
        assert!((tail(3.0) - 0.0013499).abs() < 1e-6);
    }
}
