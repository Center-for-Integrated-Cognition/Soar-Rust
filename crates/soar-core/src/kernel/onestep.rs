//! One-step outcomes of an RL rule's operator: the reward, and the operators there were to
//! choose from next. The model behind simulated experience is judged by them (`confidence.rs`).
//! Averaged long-run values will not do: most simulation is done early, while the values of
//! what follows are still poor, so its average trails behind the real one under a perfect model
//! too. Here both kinds of outcome are valued with the same, present values.

use super::core::*;
use super::list::NIL;

/// Different situations kept apart for each kind; what comes after is valued once, then.
const MOST: usize = 64;
/// Outcomes whose squared difference is more than this are not the same.
const SURPRISE: f64 = 1e-9;

/// The operators to choose from: for each its numeric preferences, the RL rules' and the sum of
/// the others. It stands for the situation. Empty: nothing followed.
pub type Next = Vec<(f64, Vec<u32>)>;

/// Outcomes with the same situation after them.
#[derive(Clone, Debug)]
struct Outcome {
    next: Next,
    n: f64,
    /// Sums of the reward, of its square, and of the discount.
    r: f64,
    r2: f64,
    g: f64,
}

/// Real and simulated outcomes.
#[derive(Clone, Debug, Default)]
pub struct Outcomes([Vec<Outcome>; 2]);

impl Outcomes {
    fn add(&mut self, real: bool, next: &[(f64, Vec<u32>)], n: f64, r: f64, r2: f64, g: f64) {
        let v = &mut self.0[real as usize];
        match v.iter_mut().find(|o| o.next == next) {
            Some(o) => {
                o.n += n;
                o.r += r;
                o.r2 += r2;
                o.g += g;
            }
            None => v.push(Outcome { next: next.to_vec(), n, r, r2, g }),
        }
    }
}

/// The sum of the squared deviations from the mean (of `Kernel::sums`).
fn off(k: &(f64, f64, f64)) -> f64 {
    (k.2 - k.1 * k.1 / k.0).max(0.0)
}

impl Kernel {
    /// The operators in slot `s` with numeric preferences that can be selected: a rejected operator's
    /// value (0, as it is never tried) says nothing about what the situation is worth.
    pub fn next_situation(&self, s: u32) -> Next {
        let mut v: Vec<(super::sym::Sym, f64, Vec<u32>)> = vec![];
        let mut out = vec![];
        for ty in [REJECT, PROHIBIT] {
            let mut p = self.slots.get(s).prefs[ty as usize].first;
            while p != NIL {
                let x = self.prefs.get(p);
                out.push(x.value);
                p = x.tlink.next;
            }
        }
        let mut p = self.slots.get(s).prefs[NUMERIC_INDIFFERENT as usize].first;
        while p != NIL {
            let x = self.prefs.get(p);
            if out.contains(&x.value) {
                p = x.tlink.next;
                continue;
            }
            let i = match v.iter().position(|e| e.0 == x.value) {
                Some(i) => i,
                None => {
                    v.push((x.value, 0.0, vec![]));
                    v.len() - 1
                }
            };
            let pr = if x.inst != NIL { self.insts.get(x.inst).prod } else { NIL };
            if pr != NIL && self.prods[pr as usize].rl.rule {
                v[i].2.push(pr);
            } else {
                v[i].1 += self.sym_number(x.referent);
            }
            p = x.tlink.next;
        }
        let mut o: Next = v
            .into_iter()
            .map(|(_, c, mut r)| {
                r.sort_unstable();
                (c, r)
            })
            .collect();
        o.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.total_cmp(&b.0)));
        o
    }

    /// The present value of a situation: its best operator's.
    fn situation_value(&self, next: &[(f64, Vec<u32>)]) -> f64 {
        let v = |e: &(f64, Vec<u32>)| {
            let s: f64 = e.1.iter().map(|&p| self.prods[p as usize].rl.ecr + self.prods[p as usize].rl.efr).sum();
            let k = if self.explore.avg { e.1.len().max(1) as f64 } else { 1.0 };
            e.0 + s / k
        };
        next.iter().map(v).reduce(f64::max).unwrap_or(0.0)
    }

    /// The rule's operator led to `reward` and then `next` (discount `g`). Evidence the rule had
    /// before (loaded, or inherited by a learned rule) counts as outcomes with nothing after
    /// them.
    pub fn note_outcome(&mut self, prod: u32, real: bool, reward: f64, next: &[(f64, Vec<u32>)], g: f64) {
        let mut o = self.prods[prod as usize].rl.outcomes.take().unwrap_or_else(|| self.outcomes_of_evidence(prod));
        let k = self.sums(&o.0[real as usize]);
        let r = reward + g * self.situation_value(next);
        self.conf.worth |= r != 0.0;
        if k.0 > 0.0 && self.conf.worth {
            let d = r - k.1 / k.0;
            self.conf.unsurprised = if d * d > SURPRISE { 0.0 } else { self.conf.unsurprised + 1.0 };
        }
        let full = o.0[real as usize].len() >= MOST && !o.0[real as usize].iter().any(|x| x.next == next);
        if full {
            o.add(real, &[], 1.0, r, r * r, 0.0);
        } else {
            o.add(real, next, 1.0, reward, reward * reward, if next.is_empty() { 0.0 } else { g });
        }
        self.prods[prod as usize].rl.outcomes = Some(o);
    }

    /// Count, sum, and sum of squares of the outcomes, by present values.
    fn sums(&self, o: &[Outcome]) -> (f64, f64, f64) {
        o.iter().fold((0.0, 0.0, 0.0), |(n, m, q), x| {
            let v = if x.next.is_empty() { 0.0 } else { x.g / x.n * self.situation_value(&x.next) };
            (n + x.n, m + x.r + x.n * v, q + x.r2 + 2.0 * v * x.r + x.n * v * v)
        })
    }

    /// The squared error of the situation's value (its best operator's), and the fixed part.
    fn situation_se2(&self, next: &[(f64, Vec<u32>)]) -> (f64, f64) {
        let one = std::slice::from_ref;
        let Some(b) = next.iter().max_by(|a, b| self.situation_value(one(*a)).total_cmp(&self.situation_value(one(*b)))) else { return (0.0, 0.0) };
        let e = b.1.iter().map(|&p| self.conf_se2(p)).fold((0.0, 0.0), |a, e| (a.0 + e.0, a.1 + e.1));
        let k = if self.explore.avg { (b.1.len().max(1) as f64).powi(2) } else { 1.0 };
        let most = self.conf.variance;
        ((e.0 / k).min(most), (e.1 / k).min(most))
    }

    /// Work the rule's value out again from its outcomes, by present values. The usual update
    /// averages in the next values as they were at the time, so along a chain of operators a
    /// value takes many repetitions to arrive, which its standard error does not show.
    pub fn refresh_value(&mut self, prod: u32) {
        let Some(o) = self.prods[prod as usize].rl.outcomes.take() else { return };
        for (i, x) in o.0.iter().enumerate() {
            let k = self.sums(x);
            if k.0 == 0.0 {
                continue;
            }
            let (mut carried, mut fixed) = (0.0, 0.0);
            for x in x.iter().filter(|x| !x.next.is_empty()) {
                let (e, w) = (self.situation_se2(&x.next), x.n / k.0 * (x.g / x.n).powi(2));
                carried += w * e.0;
                fixed += w * e.1;
            }
            let c = &mut self.prods[prod as usize].rl.conf;
            let e = if i == 1 { &mut c.real } else { &mut c.sim };
            e.q = k.1 / k.0;
            e.var = if k.0 > 1.0 { off(&k) / (k.0 - 1.0) } else { 0.0 };
            e.carried = carried;
            e.fixed = fixed;
        }
        self.prods[prod as usize].rl.outcomes = Some(o);
        self.conf_note_bias(prod, false);
        let v = self.conf_combined(prod);
        let r = &mut self.prods[prod as usize].rl;
        r.efr = v - r.ecr;
        self.rl_set_rule_value(prod);
    }

    fn outcomes_of_evidence(&self, prod: u32) -> Box<Outcomes> {
        let c = &self.prods[prod as usize].rl.conf;
        let mut o = Box::<Outcomes>::default();
        for (real, e) in [(true, &c.real), (false, &c.sim)] {
            if e.n > 0.0 {
                o.add(real, &[], e.n, e.n * e.q, e.n * (e.var + e.q * e.q), 0.0);
            }
        }
        o
    }

    /// How far apart the rule's real and simulated outcomes are by present values: the squared
    /// difference of their means, and the squared error of that difference. None: fewer than two
    /// of either kind.
    pub fn outcomes_apart(&self, prod: u32, prior: f64) -> Option<(f64, f64)> {
        let made;
        let o = match &self.prods[prod as usize].rl.outcomes {
            Some(o) => o,
            None => {
                made = self.outcomes_of_evidence(prod);
                &made
            }
        };
        let k = [0, 1].map(|i| self.sums(&o.0[i]));
        if k[0].0 < 2.0 || k[1].0 < 2.0 {
            return None;
        }
        let n = k[0].0 + k[1].0;
        // (the variance is taken to be the same for both, as in `RlConf::own`)
        let var = (off(&k[0]) + off(&k[1]) + prior) / (n - 1.0);
        Some(((k[0].1 / k[0].0 - k[1].1 / k[1].0).powi(2), var * (1.0 / k[0].0 + 1.0 / k[1].0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rule 0 is the one judged; rule 1 gives the value of what follows it.
    fn kernel() -> Kernel {
        let mut k = Kernel::new();
        for n in ["one", "two"] {
            k.prods.push(Prod::new(n.into(), NIL, crate::kernel::core::ProdType::User));
        }
        k
    }

    #[test]
    fn a_right_model_is_not_blamed_for_old_values() {
        let mut k = kernel();
        let next = vec![(0.0, vec![1])];
        // (simulated while the next value was 0, and real once it was 1)
        for _ in 0..200 {
            k.note_outcome(0, false, 0.0, &next, 1.0);
        }
        k.prods[1].rl.ecr = 1.0;
        for _ in 0..200 {
            k.note_outcome(0, true, 0.0, &next, 1.0);
        }
        assert_eq!(k.outcomes_apart(0, 1.0).unwrap().0, 0.0);
    }

    #[test]
    fn a_surprise_ends_the_calm() {
        let mut k = kernel();
        for _ in 0..31 {
            k.note_outcome(0, false, 1.0, &[], 1.0);
        }
        assert_eq!(k.conf_prior(), 0.5);
        k.note_outcome(0, false, 0.0, &[], 1.0);
        assert_eq!(k.conf_prior(), 1.0);
        // (the first of an operator is no surprise)
        k.note_outcome(1, false, 0.3, &[], 1.0);
        k.note_outcome(1, false, 0.3, &[], 1.0);
        assert!(k.conf_prior() < 1.0);
    }

    #[test]
    fn nothing_yet_is_no_calm() {
        let mut k = kernel();
        // (before any outcome was worth something, all being the same tells nothing)
        for _ in 0..100 {
            k.note_outcome(0, false, 0.0, &[], 1.0);
        }
        assert_eq!(k.conf_prior(), 1.0);
        k.note_outcome(1, false, 1.0, &[], 1.0);
        for _ in 0..30 {
            k.note_outcome(1, false, 1.0, &[], 1.0);
        }
        assert_eq!(k.conf_prior(), 0.5);
    }

    #[test]
    fn a_wrong_model_shows_in_how_often_things_follow() {
        let mut k = kernel();
        k.prods[1].rl.ecr = 1.0;
        for i in 0..200 {
            let next = |yes: bool| if yes { vec![(0.0, vec![1])] } else { vec![] };
            k.note_outcome(0, false, 0.0, &next(i % 10 != 0), 1.0);
            k.note_outcome(0, true, 0.0, &next(i % 2 != 0), 1.0);
        }
        let (d2, s2) = k.outcomes_apart(0, 1.0).unwrap();
        assert!((d2 - 0.16).abs() < 1e-9 && d2 > 16.0 * s2, "{} {}", d2, s2);
    }
}
