//! Chunks that rest on an uncertain pick, judged by their result (Soar-Rust pilot; only with
//! `chunk allow-uncertain-operators confident`).
//!
//! - The result is a numeric preference: it is evidence, not a commitment. It is chunked with
//!   its evidence, and a later result of the same rule for the same operator updates that chunk.
//! - Otherwise the rule is held back with the operators selected on the way to its result. When
//!   the same result later comes about in a situation the held rule matches, and without the
//!   pick in question, the pick did not matter and the rule is learned.
//! - When the result is what an equivalent pick does, and each of the operators has had its turn,
//!   they are learned as operators of the state above that compete by RL values: experience may
//!   show that they were not equivalent after all.
//! - When equivalent picks each prefer their own operator, neither preference is learned by
//!   itself: the rule prefers both and makes them indifferent.

use super::chunk::{ERhs, Rf};
use super::confidence::{ChunkFilter, RlConf};
use super::core::*;
use super::fx::{FxMap, FxSet};
use super::list::NIL;
use super::sym::Sym;
use crate::kernel::rl::DECAY_EXP;
use crate::sym::Sym as SSym;
use crate::syntax::{Cond, Pat, Production, RelOp, STest, Term};

pub type Act = (u8, [Option<ERhs>; 4]);
type Binds = Vec<(std::rc::Rc<str>, Sym)>;

/// Held rules kept for each kind of result.
const HELD: usize = 200;
/// Occasions of one result that are remembered.
const ROUTES: usize = 16;

/// An operator selection in a substate.
#[derive(Clone, Debug)]
pub struct Pick {
    /// The error probability (0: it is certain).
    pub err: f64,
    /// What tells the operator from some other candidate (hashes of its augmentations and of
    /// those of the objects it refers to).
    pub marks: Vec<u64>,
    /// The operators it was picked from are equivalent, as far as is known.
    pub equal: bool,
    /// The marks of every candidate, this one's too.
    pub options: Vec<Vec<u64>>,
    /// What sets the operator apart, to be read.
    pub label: String,
    /// Its numeric value, and the evidence if one RL rule gave it.
    pub value: f64,
    pub conf: RlConf,
}

/// What stands for the agent's own random numbers among the uncertain selections.
pub const RANDOM: u64 = u64::MAX;

/// A rule held back: its result may depend on a pick.
#[derive(Clone, Debug)]
pub struct Held {
    conds: Vec<Cond>,
    acts: Vec<Act>,
    /// The augmentations of the operators selected before the result, one set for each of the
    /// last times it came about.
    routes: std::collections::VecDeque<FxSet<u64>>,
    /// Every pick it rests on was between equivalent operators.
    equal: bool,
    /// In a situation it matches, its result did not come about.
    differs: bool,
    learned: bool,
    /// The one pick it rests on, if there is only one and always the same.
    by: Option<Pick>,
}

/// Another operator that was preferred in the same situation for no better reason.
#[derive(Clone, Debug)]
pub enum Rival {
    /// The rule being learned prefers it as well.
    Same,
    /// A held rule prefers it.
    Op(Sym),
}

/// A result that a held rule leads to expect in a substate.
#[derive(Clone, Debug)]
pub struct Expect {
    held: (u64, usize),
    by: (u64, usize),
    binds: Binds,
}

#[derive(Clone, Debug, Default)]
pub struct Picks {
    /// Operator selections in substates by the operator element's timetag.
    pub sel: FxMap<u64, Pick>,
    /// The augmentations of the operators selected in each substate and the ones below it.
    pub log: FxMap<Sym, FxSet<u64>>,
    /// Uncertain selections behind the justifications learned for want of a rule.
    pub inherited: FxMap<u64, Vec<u64>>,
    held: FxMap<u64, Vec<Held>>,
    expect: FxMap<Sym, Vec<Expect>>,
    /// The kinds of result each choice (by its candidates) has had.
    kinds: FxMap<u64, FxSet<u64>>,
    /// Choices learned as competing operators.
    lifted: FxSet<u64>,
    /// Levels of the states that have had a reward.
    pub rewarded: FxSet<i32>,
    /// Choices learned as competing operators, and single operators given a value.
    pub lifts: [u64; 2],
    /// Rules learned although a pick was uncertain: the pick did not matter, a numeric
    /// preference, a numeric result that updated a rule, indifference.
    pub stats: [u64; 4],
}

fn hash(x: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = super::fx::FxHasher::default();
    x.hash(&mut h);
    h.finish()
}

/// For each pick, how many times the held rule's result came about without it.
fn without(free: &mut [usize], picks: &[Pick], h: &Held) {
    for (f, p) in free.iter_mut().zip(picks) {
        if !p.marks.is_empty() {
            *f += h.routes.iter().filter(|r| !p.marks.iter().any(|m| r.contains(m))).count();
        }
    }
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

fn look(b: &Binds, v: &str) -> Option<Sym> {
    b.iter().find(|x| &*x.0 == v).map(|x| x.1)
}

impl Kernel {
    /// The constants on an operator, on what it refers to, and on what that refers to (the
    /// item of an operator in a tie is an operator with an object), as hashes with their paths.
    fn pick_marks(&self, op: Sym) -> FxSet<u64> {
        const DEPTH: usize = 3;
        const MOST: usize = 500;
        let mut out = FxSet::default();
        let mut front = vec![(op, 0u64)];
        for _ in 0..DEPTH {
            for (id, path) in std::mem::take(&mut front) {
                for w in self.id_wmes(id) {
                    let w = self.wmes.get(w);
                    let path = hash((path, self.sym_str(w.attr)));
                    if !self.is_id(w.val) {
                        out.insert(hash((path, self.sym_str(w.val))));
                    } else if !self.isa_goal(w.val) {
                        front.push((w.val, path));
                    }
                }
                if out.len() + front.len() > MOST {
                    return out;
                }
            }
        }
        out
    }

    /// The candidate chosen among these: note what sets it apart. (Whatever they share, such
    /// as the number of the trial, may change from one occasion to the next.)
    pub fn pick_note(&mut self, slot: u32, chosen: u32, candidates: u32) {
        self.conf.note = None;
        if self.conf.filter != ChunkFilter::Confident || self.conf.err == 0.0 {
            return;
        }
        let mut all: Vec<(u32, FxSet<u64>)> = vec![];
        let mut c = candidates;
        while c != NIL {
            all.push((c, self.pick_marks(self.prefs.get(c).value)));
            c = self.prefs.get(c).next_candidate;
        }
        let own = |m: &FxSet<u64>| -> Vec<u64> {
            let mut v: Vec<u64> = m.iter().filter(|x| !all.iter().all(|o| o.1.contains(x))).copied().collect();
            v.sort_unstable();
            v
        };
        let Some(marks) = all.iter().find(|x| x.0 == chosen).map(|x| own(&x.1)) else { return };
        let mut options: Vec<Vec<u64>> = all.iter().map(|x| own(&x.1)).collect();
        options.sort();
        // (constants of the operator itself that some other candidate does not have)
        let consts = |c: u32| -> Vec<String> {
            let ws = self.id_wmes(self.prefs.get(c).value);
            ws.iter().map(|&w| self.wmes.get(w)).filter(|w| !self.is_id(w.val)).map(|w| self.sym_str(w.val)).collect()
        };
        let others: Vec<Vec<String>> = all.iter().filter(|x| x.0 != chosen).map(|x| consts(x.0)).collect();
        let mut label: Vec<String> = consts(chosen).into_iter().filter(|x| !others.iter().all(|o| o.contains(x))).collect();
        label.sort();
        let label: String = label.join("-").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
        let value = self.candidate_value(slot, chosen);
        let (cv, mut conf, mut n) = (self.prefs.get(chosen).value, RlConf::NONE, 0);
        let mut p = self.slots.get(slot).prefs[NUMERIC_INDIFFERENT as usize].first;
        while p != NIL {
            let x = self.prefs.get(p);
            if x.value == cv {
                n += 1;
                let i = if x.inst != NIL { self.insts.get(x.inst).prod } else { NIL };
                conf = if i != NIL { self.prods[i as usize].rl.conf } else { RlConf::NONE };
            }
            p = x.tlink.next;
        }
        if n != 1 {
            conf = RlConf::NONE;
        }
        self.conf.note = Some(Pick { err: self.conf.err, marks, equal: self.conf.equal, options, label, value, conf });
    }

    /// The operator selected in a substate.
    pub fn pick_selected(&mut self, goal: Sym, w: u32) {
        let (tt, op) = (self.wmes.get(w).tt, self.wmes.get(w).val);
        let c = &mut self.conf;
        if c.err > 0.0 {
            let none = Pick { err: c.err, marks: vec![], equal: false, options: vec![], label: String::new(), value: 0.0, conf: RlConf::NONE };
            let p = c.note.take().unwrap_or(none);
            c.picks.sel.insert(tt, p);
            trim(&mut c.picks.sel);
        }
        if self.conf.filter != ChunkFilter::Confident {
            return;
        }
        let marks = self.pick_marks(op);
        let mut g = goal;
        while g != NIL && self.level(g) > TOP_GOAL_LEVEL {
            self.conf.picks.log.entry(g).or_default().extend(marks.iter().copied());
            g = self.idd(g).higher_goal;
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
                } else if let Some(p) = self.conf.picks.sel.get(&tt) {
                    self.conf.seen.insert(tt, p.err);
                }
            }
        }
    }

    pub fn pick_inherit(&mut self, i_id: u64, seen: Vec<u64>) {
        self.conf.picks.inherited.insert(i_id, seen);
        trim(&mut self.conf.picks.inherited);
    }

    /// A substate goes away: what was expected of it and did not come about never will.
    pub fn pick_goal_removed(&mut self, goal: Sym) {
        let p = &mut self.conf.picks;
        p.log.remove(&goal);
        for e in p.expect.remove(&goal).unwrap_or_default() {
            for (k, i) in [e.held, e.by] {
                if let Some(h) = p.held.get_mut(&k).and_then(|v| v.get_mut(i)) {
                    h.differs = true;
                }
            }
        }
    }

    pub fn pick_reset(&mut self) {
        let p = &mut self.conf.picks;
        p.sel.clear();
        p.log.clear();
        p.inherited.clear();
        p.expect.clear();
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
        self.conf.picks.stats[2] += 1;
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
        self.note_outcome(p, real, v, &[], 0.0);
        let r = &mut self.prods[p as usize].rl;
        let old = r.ecr + r.efr;
        r.efr += a * (v - old);
        r.update_count += 1.0;
        if let Some(v) = self.conf_update_rule(p, real, a, v - old, old, (0.0, 0.0)) {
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

    /// Results of the substate that were expected have come about.
    pub fn pick_results_came(&mut self, goal: Sym) {
        let Some(v) = self.conf.picks.expect.remove(&goal) else { return };
        let left: Vec<Expect> = v
            .into_iter()
            .filter(|e| {
                let acts = &self.conf.picks.held[&e.held.0][e.held.1].acts;
                !self.pick_same_results(acts, &e.binds)
            })
            .collect();
        if !left.is_empty() {
            self.conf.picks.expect.insert(goal, left);
        }
    }

    /// May this rule be learned although it rests on uncertain picks (`seen`)? If not, it is
    /// held. `Err(Some(..))`: the pick is the result, and another operator was as good.
    pub fn pick_judge(&mut self, goal: Sym, conds: &[Cond], acts: &[Act], seen: &[u64]) -> Result<(), Option<Rival>> {
        let picks: Vec<Pick> = seen.iter().filter_map(|t| self.conf.picks.sel.get(t).cloned()).collect();
        if picks.len() != seen.len() {
            return Err(None);
        }
        let route = self.conf.picks.log.get(&goal).cloned().unwrap_or_default();
        let equal = picks.iter().all(|p| p.equal);
        let mut kinds: Vec<(u8, String)> = acts.iter().map(|a| (a.0, a.1[1].as_ref().map_or(String::new(), |v| self.pick_rhs_text(v)))).collect();
        kinds.sort();
        let key = hash(&kinds);
        let mut rules = self.conf.picks.held.remove(&key).unwrap_or_default();
        let mut own = rules.iter().position(|h| h.conds == conds && format!("{:?}", h.acts_text()) == format!("{:?}", acts_text(acts)));
        if own.is_none() && rules.len() < HELD {
            own = Some(rules.len());
            rules.push(Held { conds: conds.to_vec(), acts: acts.to_vec(), routes: Default::default(), equal, differs: false, learned: false, by: None });
        }
        let mut free = vec![0; picks.len()];
        let (mut blocked, mut other, mut expect) = (false, None, vec![]);
        for i in 0..rules.len() {
            let h = &rules[i];
            if Some(i) == own {
                blocked |= h.differs;
                let mut other_pick = vec![0; picks.len()];
                without(&mut other_pick, &picks, h);
                if equal && h.equal && other_pick.iter().any(|&n| n > 0) && self.pick_prefers_another(h, goal) {
                    other = Some(Rival::Same);
                }
                if !self.pick_ambiguous(h, goal) {
                    without(&mut free, &picks, h);
                }
                continue;
            }
            let Some((b, same)) = self.pick_match(h, goal) else { continue };
            if same {
                blocked |= h.differs;
                if !self.pick_ambiguous(h, goal) {
                    without(&mut free, &picks, h);
                }
            } else {
                if equal && h.equal {
                    other = other.or(self.pick_rival(&h.acts, &b).map(Rival::Op));
                }
                if let Some(o) = own.filter(|_| !h.learned && !self.pick_present(&h.acts, &b)) {
                    expect.push(Expect { held: (key, i), by: (key, o), binds: b });
                }
            }
        }
        if let Some(o) = own {
            let h = &mut rules[o];
            h.equal &= equal;
            h.by = match (&h.by, &picks[..]) {
                (None, [p]) if h.routes.is_empty() => Some(p.clone()),
                (Some(q), [p]) if q.marks == p.marks => Some(p.clone()),
                _ => None,
            };
            h.routes.push_back(route);
            if h.routes.len() > ROUTES {
                h.routes.pop_front();
            }
        }
        let left: f64 = picks.iter().zip(&free).filter(|x| *x.1 < self.conf.agree).map(|x| x.0.err).sum();
        let ok = !blocked && left <= self.conf.max_error;
        if let Some(o) = own {
            rules[o].learned |= ok;
        }
        self.conf.picks.held.insert(key, rules);
        let level = self.level(goal);
        if let [p] = &picks[..] {
            self.conf.picks.kinds.entry(hash((&p.options, level))).or_default().insert(key);
        }
        if !expect.is_empty() {
            self.conf.picks.expect.entry(goal).or_default().extend(expect);
        }
        if ok { Ok(()) } else { Err(other) }
    }

    /// The result is what the one uncertain pick does. When every candidate has had its turn in
    /// this situation, and always did the same, the candidates become operators of the state
    /// above in place of the one that led to the substate: copies of it, each marked with its
    /// ^choice, with a value that RL adjusts, and with the result as its application.
    /// (`p`: the rule that would have been learned, its conditions in order.)
    pub fn pick_lift(&mut self, goal: Sym, inst: u32, p: &Production, conds: &[Cond], acts: &[Act], seen: &[u64]) {
        use crate::syntax::{smallvec, Action, PrefKind, RVal};
        let [tt] = seen else { return };
        let Some(pick) = self.conf.picks.sel.get(tt).cloned() else { return };
        let above = self.idd(goal).higher_goal;
        let rewarded = self.conf.picks.rewarded.contains(&self.level(above));
        // (without that the values would never change; and while the agent still learns which
        // one is better below, waiting for that is the better course)
        if pick.marks.is_empty() || !(pick.equal || rewarded) {
            return;
        }
        let Some(b) = self.pick_match_conds(conds, goal) else { return };
        let konst = |t: &[STest], s: &str| matches!(t, [STest::Const(SSym::Str(x))] if &**x == s);
        let var = |t: &[STest]| t.iter().find_map(|t| if let STest::Var(v) = t { Some(v.to_string()) } else { None });
        if acts.len() == 1 && acts[0].0 != ACCEPTABLE && acts[0].0 != REJECT {
            // a preference for one of the operators above: give that operator the pick's value
            if acts[0].0 != BEST || pick.equal {
                return;
            }
            let [Action::Pref(s, o, _, _, _)] = &p.acts[..] else { return };
            let v = Action::Pref(s.clone(), o.clone(), PrefKind::NumericIndiff, None, Some(SSym::of_float(pick.value)));
            if self.pick_learn(p, conds.to_vec(), vec![v], inst, Some(&pick)) {
                self.conf.picks.lifts[1] += 1;
            }
            return;
        }
        // the operator above that the substate applies
        let at = conds.iter().position(|c| match c {
            Cond::Pos(q) => !q.acc && konst(&q.attr, "operator") && var(&q.id).and_then(|v| look(&b, &v)) == Some(above) && var(&q.val).is_some(),
            _ => false,
        });
        let Some(at) = at else { return };
        let Cond::Pos(q) = &conds[at] else { return };
        let (s, o) = (var(&q.id).unwrap(), var(&q.val).unwrap());
        let Some(op) = look(&b, &o) else { return };
        let mut kinds: Vec<(u8, String)> = acts.iter().map(|a| (a.0, a.1[1].as_ref().map_or(String::new(), |v| self.pick_rhs_text(v)))).collect();
        kinds.sort();
        let key = hash(&kinds);
        let choice = hash((&pick.options, format!("{:?}", conds)));
        // (one pick with several results: separate choices could contradict each other)
        if self.conf.picks.lifted.contains(&choice) || self.conf.picks.kinds.get(&hash((&pick.options, self.level(goal)))).is_none_or(|k| k.len() != 1) {
            return;
        }
        let Some(rules) = self.conf.picks.held.get(&key) else { return };
        let mut alts: Vec<Held> = vec![];
        for m in &pick.options {
            let mut of = rules.iter().filter(|h| h.by.as_ref().is_some_and(|p| p.marks == *m) && h.conds == conds);
            match (of.next(), of.next()) {
                (Some(h), None) if h.routes.len() >= self.conf.agree && (rewarded || h.equal) => alts.push(h.clone()),
                _ => return,
            }
        }
        // the operator's augmentations, all of which the copies have
        let fresh = |k: usize| if let Some(x) = o.strip_suffix('>') { format!("{}*{}>", x, k) } else { format!("{}*{}", o, k) };
        let (mut more, mut copy): (Vec<Cond>, Vec<(RVal, RVal)>) = (vec![], vec![]);
        for (k, w) in self.id_wmes(op).into_iter().enumerate() {
            let w = self.wmes.get(w);
            if self.is_id(w.attr) || self.syms.sym(w.attr) == &SSym::str("choice") {
                return;
            }
            let attr = self.syms.sym(w.attr).clone();
            let (val, r) = if self.is_id(w.val) {
                let v = b.iter().find(|x| x.1 == w.val).map_or_else(|| fresh(k), |x| x.0.to_string());
                (STest::Var(v.as_str().into()), RVal::Var(v))
            } else {
                (STest::Const(self.syms.sym(w.val).clone()), RVal::Sym(self.syms.sym(w.val).clone()))
            };
            copy.push((RVal::Sym(attr.clone()), r));
            let c = Cond::Pos(Pat { id: smallvec![STest::Var(o.as_str().into())], attr: smallvec![STest::Const(attr)], val: smallvec![val], acc: false, goal: false });
            if !conds.contains(&c) {
                more.push(c);
            }
        }
        self.conf.picks.lifted.insert(choice);
        let group = self.conf.picks.lifted.len();
        let mark = |t: STest| Pat { id: smallvec![STest::Var(o.as_str().into())], attr: smallvec![STest::Const(SSym::str("choice"))], val: smallvec![t], acc: false, goal: false };
        let mut proposed = conds.to_vec();
        if let Cond::Pos(q) = &mut proposed[at] {
            q.acc = true;
        }
        let tag = |k: usize, h: &Held| {
            let l = &h.by.as_ref().unwrap().label;
            SSym::str(&if l.is_empty() { format!("pick{}*{}", k + 1, group) } else { format!("{}*{}", l, group) })
        };
        let mut tags: Vec<SSym> = alts.iter().enumerate().map(|(k, h)| tag(k, h)).collect();
        if (1..tags.len()).any(|i| tags[..i].contains(&tags[i])) {
            tags = (0..tags.len()).map(|k| SSym::str(&format!("pick{}*{}", k + 1, group))).collect();
        }
        // one rule proposes them all and takes back the original
        let mut c = proposed.clone();
        c.extend(more);
        c.push(Cond::Neg(vec![mark(STest::Var(fresh(900).as_str().into()))]));
        let mut a = vec![Action::Pref(s.clone(), RVal::Var(o.clone()), PrefKind::Reject, None, None)];
        for (k, t) in tags.iter().enumerate() {
            let n = fresh(1000 + k);
            a.push(Action::Pref(s.clone(), RVal::Var(n.clone()), PrefKind::Acceptable, None, None));
            a.extend(copy.iter().map(|(x, y)| Action::Make(n.clone(), x.clone(), y.clone())));
            a.push(Action::Make(n, RVal::Sym(SSym::str("choice")), RVal::Sym(t.clone())));
        }
        if !self.pick_learn(p, c, a, inst, None) {
            return;
        }
        for (t, h) in tags.iter().zip(&alts) {
            let by = h.by.as_ref().unwrap();
            let mut c = proposed.clone();
            c.push(Cond::Pos(mark(STest::Const(t.clone()))));
            let v = Action::Pref(s.clone(), RVal::Var(o.clone()), PrefKind::NumericIndiff, None, Some(SSym::of_float(by.value)));
            self.pick_learn(p, c, vec![v], inst, Some(by));
            let mut c = conds.to_vec();
            c.push(Cond::Pos(mark(STest::Const(t.clone()))));
            let acts: Option<Vec<Action>> = h.acts.iter().map(|x| self.ebc_action(x)).collect();
            if let Some(acts) = acts {
                self.pick_learn(p, c, acts, inst, None);
            }
        }
        self.conf.picks.lifts[0] += 1;
    }

    /// Add a rule made from the one being learned. `by`: it is an RL rule with this evidence.
    fn pick_learn(&mut self, p: &Production, conds: Vec<Cond>, acts: Vec<crate::syntax::Action>, inst: u32, by: Option<&Pick>) -> bool {
        let mut q = p.clone();
        q.name = self.generate_name_for_new_rule(true, inst);
        q.conds = conds;
        q.acts = acts;
        let mut n = 0;
        let order = q
            .conds
            .iter()
            .map(|c| {
                let pos = matches!(c, Cond::Pos(_));
                n += pos as usize;
                (pos.then(|| n - 1), c.clone())
            })
            .collect();
        let Ok(pi) = self.add_production_rhs_checked(&q, order, ProdType::Chunk) else { return false };
        if let Some(by) = by {
            self.mark_rl_rule(&q, pi, ProdType::Chunk);
            let r = &mut self.prods[pi as usize].rl;
            r.conf = RlConf { said: [0.0; 3], ..by.conf };
            r.update_count = by.conf.n();
            self.conf_note_bias(pi, false);
        }
        self.tr_learning(&q.name);
        self.ebc.stat_chunks += 1;
        self.chunks_new.push(q);
        true
    }

    fn pick_rhs_text(&self, v: &ERhs) -> String {
        match v {
            ERhs::S { r: Rf::S(s), .. } => self.sym_str(*s),
            // (a variable's name says nothing across rules)
            _ => "<>".into(),
        }
    }

    /// Both prefer their own operator for the same state: the held rule's operator.
    fn pick_rival(&self, acts: &[Act], b: &Binds) -> Option<Sym> {
        if acts.len() != 1 || self.ebc.results.len() != 1 {
            return None;
        }
        let x = self.prefs.get(self.ebc.results[0]);
        let v = |k: usize| self.pick_value(acts[0].1[k].as_ref()?, b);
        if acts[0].0 != x.ty || x.attr != self.pre.operator || v(0) != Some(x.id) || v(1) != Some(x.attr) {
            return None;
        }
        let o = v(2)?;
        match x.ty {
            BEST if o != x.value => Some(o),
            BETTER | WORSE if o == x.referent && v(3) == Some(x.value) => Some(o),
            _ => None,
        }
    }

    /// The rule prefers another operator too in this situation.
    fn pick_prefers_another(&self, h: &Held, goal: Sym) -> bool {
        self.pick_match_from(&h.conds, self.level(goal), &mut vec![], &mut |k, b| k.pick_rival(&h.acts, b).is_some())
    }

    /// The rule has other results in this situation as well, so an earlier use of it may have
    /// been for one of those: say, a rule that answers with whatever is picked.
    fn pick_ambiguous(&self, h: &Held, goal: Sym) -> bool {
        self.pick_match_from(&h.conds, self.level(goal), &mut vec![], &mut |k, b| !k.pick_same_results(&h.acts, b))
    }

    fn pick_value(&self, v: &ERhs, b: &Binds) -> Option<Sym> {
        match v {
            ERhs::S { r: Rf::S(s), .. } => Some(*s),
            ERhs::S { r: Rf::V(n), .. } => look(b, n),
            _ => None,
        }
    }

    /// The held rule's elements are in working memory already.
    fn pick_present(&self, acts: &[Act], b: &Binds) -> bool {
        acts.iter().all(|a| {
            let v = |k: usize| a.1[k].as_ref().and_then(|x| self.pick_value(x, b));
            let (Some(id), Some(at)) = (v(0), v(1)) else { return false };
            a.0 == ACCEPTABLE && self.id_wmes(id).iter().any(|&w| {
                let w = self.wmes.get(w);
                // (an identifier the rule would make: any one counts)
                w.attr == at && !w.acc && v(2).is_none_or(|x| x == w.val)
            })
        })
    }

    /// The held rule's actions are the present results; an identifier it would make stands for
    /// any one that is new.
    fn pick_same_results(&self, acts: &[Act], b: &Binds) -> bool {
        let rs = &self.ebc.results;
        acts.len() == rs.len() && self.pick_pair(acts, &mut b.clone(), &mut vec![false; rs.len()])
    }

    fn pick_pair(&self, acts: &[Act], b: &mut Binds, used: &mut Vec<bool>) -> bool {
        let Some((a, rest)) = acts.split_first() else { return true };
        for k in 0..used.len() {
            let x = self.prefs.get(self.ebc.results[k]);
            if used[k] || x.ty != a.0 {
                continue;
            }
            let n = b.len();
            let ok = [x.id, x.attr, x.value, x.referent].iter().zip(&a.1).all(|(&s, v)| match v {
                None => true,
                Some(ERhs::S { r: Rf::S(c), .. }) => *c == s,
                Some(ERhs::S { r: Rf::V(v), .. }) => match look(b, v) {
                    Some(y) => y == s,
                    None => {
                        let fresh = self.is_id(s) && !b.iter().any(|x| x.1 == s);
                        b.push((v.clone(), s));
                        fresh
                    }
                },
                _ => false,
            });
            if ok {
                used[k] = true;
                if self.pick_pair(rest, b, used) {
                    return true;
                }
                used[k] = false;
            }
            b.truncate(n);
        }
        false
    }

    /// The held rule matched against working memory above the substate: with its actions the
    /// present results (true), or else its first match.
    fn pick_match(&self, h: &Held, goal: Sym) -> Option<(Binds, bool)> {
        let mut first: Option<Binds> = None;
        let same = self.pick_match_from(&h.conds, self.level(goal), &mut vec![], &mut |k, b| {
            let same = k.pick_same_results(&h.acts, b);
            if same || first.is_none() {
                first = Some(b.clone());
            }
            same
        });
        first.map(|b| (b, same))
    }

    fn pick_match_conds(&self, conds: &[Cond], goal: Sym) -> Option<Binds> {
        let mut out = None;
        self.pick_match_from(conds, self.level(goal), &mut vec![], &mut |_, b| {
            out = Some(b.clone());
            true
        });
        out
    }

    fn pick_match_from(&self, conds: &[Cond], below: i32, b: &mut Binds, then: &mut dyn FnMut(&Self, &mut Binds) -> bool) -> bool {
        let Some((c, rest)) = conds.split_first() else { return then(self, b) };
        match c {
            Cond::Pos(p) => self.pick_pat(p, below, b, &mut |k, b| k.pick_match_from(rest, below, b, then)),
            Cond::Neg(ps) => !self.pick_all(ps, below, &mut b.clone()) && self.pick_match_from(rest, below, b, then),
            // (nested negations: such a rule never counts as matched)
            _ => false,
        }
    }

    fn pick_all(&self, ps: &[Pat], below: i32, b: &mut Binds) -> bool {
        let Some((p, rest)) = ps.split_first() else { return true };
        self.pick_pat(p, below, b, &mut |k, b| k.pick_all(rest, below, b))
    }

    /// The matches of one pattern, until `then` accepts one.
    fn pick_pat(&self, p: &Pat, below: i32, b: &mut Binds, then: &mut dyn FnMut(&Self, &mut Binds) -> bool) -> bool {
        let bound = p.id.iter().find_map(|t| match t {
            STest::Var(v) => look(b, v),
            STest::Const(s) => Some(self.syms.find(s)),
            _ => None,
        });
        let ids = match bound {
            Some(s) => vec![s],
            None => {
                let mut v = vec![];
                let mut g = self.top_goal;
                while g != NIL && self.level(g) < below {
                    v.push(g);
                    g = self.idd(g).lower_goal;
                }
                v
            }
        };
        for id in ids {
            if id == NIL || !self.is_id(id) || (p.goal && !self.isa_goal(id)) {
                continue;
            }
            for w in self.id_wmes(id) {
                let w = self.wmes.get(w);
                let n = b.len();
                if w.acc == p.acc && self.pick_test(&p.id, id, b) && self.pick_test(&p.attr, w.attr, b) && self.pick_test(&p.val, w.val, b) && then(self, b) {
                    return true;
                }
                b.truncate(n);
            }
        }
        false
    }

    fn pick_test(&self, t: &[STest], s: Sym, b: &mut Binds) -> bool {
        t.iter().all(|t| match t {
            STest::Var(v) => match look(b, v) {
                Some(x) => x == s,
                None => {
                    b.push((v.to_string().into(), s));
                    true
                }
            },
            STest::Const(c) => self.syms.sym(s) == c,
            STest::Disj(v) => v.contains(self.syms.sym(s)),
            STest::Rel(op, r) => {
                let r = match r {
                    Term::Sym(x) => x.clone(),
                    Term::Var(v) => match look(b, v) {
                        Some(x) => self.syms.sym(x).clone(),
                        None => return false,
                    },
                };
                rel(*op, self.syms.sym(s), &r)
            }
            _ => false,
        })
    }

    /// The rule that the two operators are as good, in place of the one that prefers one of
    /// them. (A rule that prefers both already only has to make them indifferent.) `var`: the
    /// variable of the other one in the rule's conditions, without which there is no such rule.
    pub fn pick_indifference(&mut self, p: &Production, order: Vec<(Option<usize>, Cond)>, acts: &[Act], rival: Rival, var: Option<std::rc::Rc<str>>, inst: u32) {
        use crate::syntax::{Action, PrefKind, RVal};
        let v = |v: &Option<ERhs>| match v {
            Some(ERhs::S { r: Rf::V(v), .. }) => Some(v.to_string()),
            _ => None,
        };
        let (Some(s), Some(o)) = (v(&acts[0].1[0]), v(&acts[0].1[2])) else { return };
        let pref = |x: &str, k: PrefKind, y: Option<&str>| Action::Pref(s.clone(), RVal::Var(x.into()), k, y.map(|y| RVal::Var(y.into())), None);
        let mut q = p.clone();
        q.acts = match (rival, var) {
            (Rival::Same, _) => {
                let mut a = p.acts.clone();
                a.push(pref(&o, PrefKind::UnaryIndiff, None));
                a
            }
            (Rival::Op(_), Some(y)) if acts[0].0 == BEST => {
                vec![pref(&o, PrefKind::Best, None), pref(&y, PrefKind::Best, None), pref(&o, PrefKind::BinaryIndiff, Some(&y))]
            }
            (Rival::Op(_), Some(y)) => vec![pref(&o, PrefKind::BinaryIndiff, Some(&y))],
            _ => return,
        };
        q.name = self.generate_name_for_new_rule(true, inst);
        if self.add_production_rhs_checked(&q, order, ProdType::Chunk).is_ok() {
            self.tr_learning(&q.name);
            self.ebc.stat_chunks += 1;
            self.conf.picks.stats[3] += 1;
            self.chunks_new.push(q);
        }
    }
}

fn rel(op: RelOp, a: &SSym, b: &SSym) -> bool {
    use std::cmp::Ordering::*;
    let num = |s: &SSym| match s {
        SSym::Int(i) => Some(i.get() as f64),
        SSym::Float(f) => Some(f64::from_bits(*f)),
        _ => None,
    };
    let ord = match (a, b) {
        (SSym::Str(x), SSym::Str(y)) => Some(x.to_string().cmp(&y.to_string())),
        _ => num(a).zip(num(b)).and_then(|(x, y)| x.partial_cmp(&y)),
    };
    match op {
        RelOp::Ne => a != b,
        RelOp::SameType => std::mem::discriminant(a) == std::mem::discriminant(b),
        RelOp::Lt => ord == Some(Less),
        RelOp::Le => matches!(ord, Some(Less | Equal)),
        RelOp::Gt => ord == Some(Greater),
        RelOp::Ge => matches!(ord, Some(Greater | Equal)),
        RelOp::ConstMatch => a == b && !matches!(a, SSym::Id(_)),
    }
}

/// An action's symbols, without the identities (which differ from one learning to the next).
fn acts_text(a: &[Act]) -> Vec<String> {
    a.iter()
        .map(|(t, v)| {
            let mut o = t.to_string();
            for x in v.iter().flatten() {
                match x {
                    ERhs::S { r, .. } => o.push_str(&format!(" {:?}", r)),
                    // (never the same: such a rule is not confirmed)
                    x => o.push_str(&format!(" {:?}", x)),
                }
            }
            o
        })
        .collect()
}

impl Held {
    fn acts_text(&self) -> Vec<String> {
        acts_text(&self.acts)
    }
}
