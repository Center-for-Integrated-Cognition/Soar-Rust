//! Semantic memory: hash-indexed long-term store (`SMemDB`), first-class hyperedges
//! (`(@parent ^@attr_lti @val)`), activation (recency, frequency, base-level, prohibits),
//! Soar candidate-ordered queries with cue-variable unification, and spreading activation:
//!   - Working-memory contents (`in_wm`, optionally WMA-weighted) as sources `s`
//!   - Spread along LTI-valued and LTI-attributed hyperedges
//!   - Hebbian edge-weight updating (`sp_edge_upd`) across hyperedge endpoints
//!   - Compressed Sparse Row (`SparseHyperCsr`) transition & fingerprint matrix multiplications
//!   - Personalized PageRank (`SpMode::PprMatrix` & `SpMode::MonteCarlo` random-walk
//!     fingerprinting with O(1) inverted hash-index walk suffix repair, plus `SpMode::Deterministic`
//!     for exact Soar 9.6.6 trace parity).

use crate::config::{BaseUpdate, SMemConfig, SpMode};
use crate::kernel::fx::{self, FxMap, FxSet};
use crate::lean::{dedup_first, erase_dups, qsort};
use crate::parse::{AddAttr, AddClause, AddRef, CliAttr, CliVal, SMemOp};
use crate::sym::Sym;

/// `LVal`: the value of a long-term augmentation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LVal {
    Const(Sym),
    Lti(u64),
}

impl LVal {
    #[inline]
    pub fn is_lti(&self) -> bool {
        matches!(self, LVal::Lti(_))
    }
}

/// `Edge`: a long-term augmentation (or 3-node hyperedge when `attr` is `Sym::Id(attr_lti)`),
/// with its row number, cached parent activation, value-LTI transition weight, and attribute-LTI
/// hyperedge transition weight.
#[derive(Clone, Debug)]
pub struct Edge {
    pub row: u64,
    pub lti: u64,
    pub attr: Sym,
    pub val: LVal,
    pub act: f64,
    pub weight: f64,
    pub attr_weight: f64,
}

impl Edge {
    #[inline]
    pub fn attr_lti(&self) -> Option<u64> {
        match self.attr {
            Sym::Id(a) if a != 0 => Some(a),
            _ => None,
        }
    }

    #[inline]
    pub fn val_lti(&self) -> Option<u64> {
        match self.val {
            LVal::Lti(v) if v != 0 => Some(v),
            _ => None,
        }
    }

    #[inline]
    pub fn lti_slot_count(&self) -> u64 {
        (self.attr_lti().is_some() as u64) + (self.val_lti().is_some() as u64)
    }
}

/// `actLow`.
pub const ACT_LOW: f64 = -1000000000.0;
/// `SMemDB.actMax`.
pub const ACT_MAX: f64 = 9223372036854775807u64 as f64;

/// `Fake`: the row of an LTI receiving spread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fake {
    pub base: f64,
    pub spread: f64,
    pub value: f64,
}

/// Compressed Sparse Row (CSR) hyperedge transition matrix `W` over LTIs.
/// Row `i` (`nodes[i]`) holds outgoing hyperedge transitions `(col_idx[k], weights[k])`
/// and cumulative weights `cdf[k]` for O(log deg) Monte Carlo walk sampling and O(nnz) SpMV.
#[derive(Clone, Debug, Default)]
pub struct SparseHyperCsr {
    pub nodes: Vec<u64>,
    pub node_to_dense: FxMap<u64, u32>,
    pub row_ptr: Vec<u32>,
    pub col_idx: Vec<u32>,
    pub col_lti: Vec<u64>,
    pub weights: Vec<f64>,
    pub cdf: Vec<f64>,
    pub dirty: bool,
    pub dirty_rows: FxSet<u64>,
}

impl SparseHyperCsr {
    /// Sparse matrix-vector step `y = alpha * W^T * x` (row-push over nonzeros of `x`),
    /// pruning contributions below `min_mass`.
    pub fn spmv_transpose_step(&self, alpha: f64, min_mass: f64, x: &[(u32, f64)], scratch: &mut FxMap<u32, f64>) -> Vec<(u32, f64)> {
        scratch.clear();
        for &(row, mass) in x {
            let scaled = alpha * mass;
            if scaled <= min_mass {
                continue;
            }
            let r = row as usize;
            let (start, end) = (self.row_ptr[r] as usize, self.row_ptr[r + 1] as usize);
            for k in start..end {
                let w = self.weights[k];
                let contrib = scaled * w;
                if contrib > min_mass {
                    *scratch.entry(self.col_idx[k]).or_insert(0.0) += contrib;
                }
            }
        }
        let mut next: Vec<(u32, f64)> = scratch.drain().collect();
        next.sort_unstable_by_key(|p| p.0);
        next
    }
}

/// Compressed Sparse Row matrix of active source-to-recipient normalized fingerprints `Pi_WM`,
/// multiplying working-memory source vector `s_wm` via `y = Pi_WM^T * s_wm`.
#[derive(Clone, Debug, Default)]
pub struct ActiveFpCsr {
    pub sources: Vec<u64>,
    pub row_ptr: Vec<u32>,
    pub recip_lti: Vec<u64>,
    pub norm_prob: Vec<f64>,
    pub dirty: bool,
}

impl ActiveFpCsr {
    /// Sparse matrix-vector multiply `y = Pi_WM^T * s_wm` returning accumulated spread mass per recipient.
    pub fn multiply_sources(&self, f_of: &dyn Fn(u64) -> f64, off: f64) -> FxMap<u64, f64> {
        let mut out: FxMap<u64, f64> = fx::map();
        for (ri, &src) in self.sources.iter().enumerate() {
            let s_val = f_of(src);
            let (start, end) = (self.row_ptr[ri] as usize, self.row_ptr[ri + 1] as usize);
            for k in start..end {
                let raw = s_val * self.norm_prob[k];
                let add = if raw > off { raw } else { off };
                *out.entry(self.recip_lti[k]).or_insert(0.0) += add;
            }
        }
        out
    }
}

/// Deterministic SplitMix64 PRNG for reproducible Monte Carlo random-walk fingerprinting.
#[derive(Clone, Copy, Debug)]
struct SplitMix64(u64);

impl SplitMix64 {
    #[inline]
    fn seeded(source: u64, walk_id: u32, salt: u64) -> Self {
        let s = source
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ ((walk_id as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9))
            ^ salt.wrapping_mul(0x94d0_49bb_1331_11eb);
        SplitMix64(s ^ 0x517c_c1b7_2722_0a95)
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    #[inline]
    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

/// `Spread`: hash-indexed spreading activation state, CSR hyperedge operator, and
/// Monte Carlo / PPR fingerprint tables.
#[derive(Clone, Debug, Default)]
pub struct Spread {
    pub in_wm: FxMap<u64, u64>,
    pub snap: Vec<(u64, u64)>,
    pub links: Vec<(u64, u64)>,
    pub adds: FxSet<u64>,
    pub rems: FxSet<u64>,
    pub traj: FxMap<u64, Vec<(Vec<u64>, bool)>>,
    /// Inverted hash index: intermediate LTI `p` -> set of fingerprinted source LTIs whose trajectories traverse `p`.
    pub traj_walkers: FxMap<u64, FxSet<u64>>,
    pub like: FxMap<u64, Vec<(u64, f64)>>,
    pub traj_num: FxMap<u64, f64>,
    /// Hash-indexed active spread: recipient `r` -> sorted `Vec<(source, n, n_n)>`.
    pub cur_by_recip: FxMap<u64, Vec<(u64, f64, f64)>>,
    /// Hash-indexed reverse map: source `s` -> recipients currently fed by `s`.
    pub cur_by_src: FxMap<u64, Vec<u64>>,
    pub recip_cnt: FxMap<u64, u64>,
    pub spread_to: FxSet<u64>,
    pub fake: FxMap<u64, Fake>,
    pub edge_upd: FxMap<u64, Vec<(u64, f64, u64)>>,
    pub invalid: FxSet<u64>,
    /// Monte Carlo random-walk fingerprint store: `source -> K walks` (each walk starts with `source`).
    pub mc_walks: FxMap<u64, Vec<Vec<u64>>>,
    /// Inverted hash index for O(1) incremental walk repair: `node -> {(source, walk_idx)}`.
    pub mc_node_walkers: FxMap<u64, FxSet<(u64, u32)>>,
    /// Pivot nodes whose outgoing hyperedge weights changed and whose traversing walks need suffix resampling.
    pub mc_dirty_nodes: FxSet<u64>,
    pub mc_gen: u64,
    /// CSR sparse hyperedge transition matrix `W`.
    pub csr: SparseHyperCsr,
    /// CSR sparse active-source fingerprint matrix `Pi_WM`.
    pub active_fp_csr: ActiveFpCsr,
}

/// Secondary hash indices over `SMemDB` so queries, expansions, and activation updates run in O(1).
#[derive(Clone, Debug, Default)]
pub struct SMemIndex {
    pub lti_set: FxSet<u64>,
    pub sym_rank: FxMap<Sym, u64>,
    pub by_lti: FxMap<u64, Vec<usize>>,
    pub by_attr: FxMap<Sym, Vec<usize>>,
    pub by_attr_ltis: FxMap<Sym, FxSet<u64>>,
    pub by_attr_val: FxMap<(Sym, LVal), Vec<usize>>,
    pub by_val: FxMap<LVal, Vec<usize>>,
    pub by_last_access: FxMap<u64, FxSet<u64>>,
}

/// `SMemDB`: the hash-indexed semantic store.
#[derive(Clone, Debug)]
pub struct SMemDB {
    pub edges: Vec<Edge>,
    pub next_row_id: u64,
    pub ltis: Vec<u64>,
    pub counter: u64,
    pub clock: u64,
    pub syms: Vec<Sym>,
    pub lti_act: FxMap<u64, f64>,
    pub activate_on_query: bool,
    pub activate_on_add: bool,
    pub frequency: bool,
    pub accesses: FxMap<u64, u64>,
    pub aliases: Vec<(String, u64)>,
    pub alias_map: FxMap<String, u64>,
    pub base_level: bool,
    pub base_decay: f64,
    pub base_update: BaseUpdate,
    pub base_threshes: Vec<u64>,
    pub base_offset: u64,
    pub base_inhibition: bool,
    pub thresh: u64,
    pub acc_times: FxMap<u64, (u64, u64)>,
    pub history: FxMap<u64, Vec<u64>>,
    pub prohib: FxMap<u64, bool>,
    pub prohib_rows: FxSet<u64>,
    pub lti_base: FxMap<u64, f64>,
    pub spreading: bool,
    pub sp_baseline: f64,
    pub sp_continue: f64,
    pub sp_limit: u64,
    pub sp_depth: u64,
    pub sp_loop: bool,
    pub sp_wma_source: bool,
    pub sp_edge_upd: bool,
    pub sp_edge_factor: f64,
    pub sp_mode: SpMode,
    pub sp_walks: u64,
    pub spread: Spread,
    pub idx: SMemIndex,
}

impl Default for SMemDB {
    fn default() -> Self {
        let mut s = Spread::default();
        s.csr.dirty = true;
        s.active_fp_csr.dirty = true;
        SMemDB {
            edges: vec![],
            next_row_id: 1,
            ltis: vec![],
            counter: 0,
            clock: 1,
            syms: vec![],
            lti_act: fx::map(),
            activate_on_query: true,
            activate_on_add: false,
            frequency: false,
            accesses: fx::map(),
            aliases: vec![],
            alias_map: fx::map(),
            base_level: false,
            base_decay: 0.5,
            base_update: BaseUpdate::Stable,
            base_threshes: vec![10],
            base_offset: 0,
            base_inhibition: false,
            thresh: 100,
            acc_times: fx::map(),
            history: fx::map(),
            prohib: fx::map(),
            prohib_rows: fx::set(),
            lti_base: fx::map(),
            spreading: false,
            sp_baseline: 0.0001,
            sp_continue: 0.9,
            sp_limit: 300,
            sp_depth: 10,
            sp_loop: false,
            sp_wma_source: false,
            sp_edge_upd: false,
            sp_edge_factor: 0.99,
            sp_mode: SpMode::default_from_env(),
            sp_walks: 300,
            spread: s,
            idx: SMemIndex::default(),
        }
    }
}

#[inline]
fn nf(n: u64) -> f64 {
    n as f64
}

impl SMemDB {
    /// Rebuilds all hash indices from `edges`, `ltis`, `syms`, `aliases`, `acc_times`, and `spread.traj`.
    pub fn rebuild_index(&mut self) {
        let mut idx = SMemIndex::default();
        for &l in &self.ltis {
            idx.lti_set.insert(l);
        }
        for (i, sym) in self.syms.iter().enumerate() {
            idx.sym_rank.entry(sym.clone()).or_insert(i as u64 + 1);
        }
        let mut max_row = 0u64;
        for (ei, e) in self.edges.iter().enumerate() {
            if e.row > max_row {
                max_row = e.row;
            }
            idx.by_lti.entry(e.lti).or_default().push(ei);
            idx.by_attr.entry(e.attr.clone()).or_default().push(ei);
            idx.by_attr_ltis.entry(e.attr.clone()).or_default().insert(e.lti);
            idx.by_attr_val.entry((e.attr.clone(), e.val.clone())).or_default().push(ei);
            idx.by_val.entry(e.val.clone()).or_default().push(ei);
        }
        self.next_row_id = max_row + 1;
        for (&lti, &(last, _)) in &self.acc_times {
            if last > 0 {
                idx.by_last_access.entry(last).or_default().insert(lti);
            }
        }
        self.alias_map.clear();
        for (a, l) in &self.aliases {
            self.alias_map.insert(a.clone(), *l);
        }
        self.spread.traj_walkers.clear();
        for (&src, rows) in &self.spread.traj {
            for (path, valid) in rows {
                if *valid {
                    for &node in path.iter().take(10).take(path.len().saturating_sub(1)) {
                        self.spread.traj_walkers.entry(node).or_default().insert(src);
                    }
                }
            }
        }
        self.spread.csr.dirty = true;
        self.spread.active_fp_csr.dirty = true;
        self.idx = idx;
    }

    fn index_pushed_edge(&mut self, ei: usize) {
        let e = &self.edges[ei];
        self.idx.by_lti.entry(e.lti).or_default().push(ei);
        self.idx.by_attr.entry(e.attr.clone()).or_default().push(ei);
        self.idx.by_attr_ltis.entry(e.attr.clone()).or_default().insert(e.lti);
        self.idx.by_attr_val.entry((e.attr.clone(), e.val.clone())).or_default().push(ei);
        self.idx.by_val.entry(e.val.clone()).or_default().push(ei);
    }

    fn rebuild_edge_indices(&mut self) {
        self.idx.by_lti.clear();
        self.idx.by_attr.clear();
        self.idx.by_attr_ltis.clear();
        self.idx.by_attr_val.clear();
        self.idx.by_val.clear();
        for (ei, e) in self.edges.iter().enumerate() {
            self.idx.by_lti.entry(e.lti).or_default().push(ei);
            self.idx.by_attr.entry(e.attr.clone()).or_default().push(ei);
            self.idx.by_attr_ltis.entry(e.attr.clone()).or_default().insert(e.lti);
            self.idx.by_attr_val.entry((e.attr.clone(), e.val.clone())).or_default().push(ei);
            self.idx.by_val.entry(e.val.clone()).or_default().push(ei);
        }
    }

    #[inline]
    pub fn has_lti(&self, n: u64) -> bool {
        self.idx.lti_set.contains(&n)
    }

    #[inline]
    pub fn has_sym(&self, s: &Sym) -> bool {
        match s {
            Sym::Id(n) => self.has_lti(*n),
            _ => self.idx.sym_rank.contains_key(s),
        }
    }

    #[inline]
    pub fn act_of(&self, n: u64) -> f64 {
        self.lti_act.get(&n).copied().unwrap_or(0.0)
    }

    #[inline]
    pub fn effective_act(&self, n: u64) -> f64 {
        match self.spread.fake.get(&n) {
            Some(f) => f.value,
            None => self.act_of(n),
        }
    }

    #[inline]
    pub fn spread_of(&self, n: u64) -> f64 {
        self.spread.fake.get(&n).map(|f| f.spread).unwrap_or(0.0)
    }

    #[inline]
    pub fn alias_of(&self, name: &str) -> Option<u64> {
        self.alias_map.get(name).copied()
    }

    pub fn register_sym(&mut self, s: Sym) {
        if matches!(s, Sym::Id(_)) {
            return;
        }
        if !self.idx.sym_rank.contains_key(&s) {
            let rank = self.syms.len() as u64 + 1;
            self.idx.sym_rank.insert(s.clone(), rank);
            self.syms.push(s);
        }
    }

    pub fn next_row(&mut self) -> u64 {
        let r = self.next_row_id;
        self.next_row_id += 1;
        r
    }

    /// `newLti`.
    pub fn new_lti(&mut self) -> u64 {
        let mut n = self.counter + 1;
        while self.idx.lti_set.contains(&n) {
            n += 1;
        }
        self.counter = n;
        self.ltis.push(n);
        self.idx.lti_set.insert(n);
        n
    }

    pub fn ensure_lti(&mut self, n: u64) {
        if n != 0 && self.idx.lti_set.insert(n) {
            self.ltis.push(n);
        }
    }

    pub fn edges_of(&self, n: u64) -> Vec<&Edge> {
        match self.idx.by_lti.get(&n) {
            Some(ixs) => ixs.iter().map(|&i| &self.edges[i]).collect(),
            None => vec![],
        }
    }

    pub fn n_edges(&self, n: u64) -> u64 {
        self.idx.by_lti.get(&n).map(|v| v.len() as u64).unwrap_or(0)
    }

    /// `setActs`.
    pub fn set_acts(&mut self, n: u64, a: f64) {
        if let Some(ixs) = self.idx.by_lti.get(&n) {
            for &i in ixs {
                self.edges[i].act = a;
            }
        }
    }

    /// `spOffset`.
    pub fn sp_offset(&self) -> f64 {
        let p = self.sp_continue;
        let mut bd = p;
        for _ in 0..self.sp_depth {
            bd = bd + bd * p;
        }
        self.sp_baseline / bd
    }

    /// `ageBase`.
    pub fn age_base(&self, t: u64) -> f64 {
        let x = nf(t + self.base_offset).powf(-self.base_decay);
        (x / (1.0 + x)).ln()
    }

    pub fn hist_of(&self, n: u64) -> Option<Vec<u64>> {
        self.history.get(&n).cloned()
    }
    pub fn set_hist(&mut self, n: u64, h: Vec<u64>) {
        self.history.insert(n, h);
    }
    pub fn hist_add(&mut self, n: u64, t: u64) {
        self.history.entry(n).or_insert_with(|| vec![t]);
    }
    pub fn hist_push(&mut self, n: u64, t: u64) {
        if let Some(h) = self.history.get_mut(&n) {
            h.insert(0, t);
            h.truncate(10);
        }
    }
    pub fn hist_remove(&mut self, n: u64) {
        if let Some(h) = self.history.get_mut(&n) {
            if !h.is_empty() {
                h.remove(0);
            }
        }
    }
    pub fn hist_head(&self, n: u64) -> u64 {
        match self.history.get(&n) {
            Some(h) if !h.is_empty() => 1,
            _ => 0,
        }
    }
    pub fn prohib_of(&self, n: u64) -> Option<bool> {
        self.prohib.get(&n).copied()
    }
    /// `accOf`: (accesses, last, first).
    pub fn acc_of(&self, n: u64) -> (u64, u64, u64) {
        let c = self.accesses.get(&n).copied().unwrap_or(0);
        let (l, f) = self.acc_times.get(&n).copied().unwrap_or((0, 0));
        (c, l, f)
    }
    pub fn set_acc(&mut self, n: u64, c: u64, l: u64, f: u64) {
        if let Some(&(old_l, _)) = self.acc_times.get(&n) {
            if old_l != l && old_l > 0 {
                if let Some(s) = self.idx.by_last_access.get_mut(&old_l) {
                    s.remove(&n);
                    if s.is_empty() {
                        self.idx.by_last_access.remove(&old_l);
                    }
                }
            }
        }
        if l > 0 {
            self.idx.by_last_access.entry(l).or_default().insert(n);
        }
        self.accesses.insert(n, c);
        self.acc_times.insert(n, (l, f));
    }

    /// `calcBase`.
    pub fn calc_base(&self, n: u64, time_now: u64, n_acc: u64, first: u64) -> f64 {
        let d = self.base_decay;
        let empty = Vec::new();
        let hist = self.history.get(&n).unwrap_or(&empty);
        let avail = hist.len() as u64;
        let mut sum0 = 0.0;
        for t in hist {
            sum0 += nf(time_now.saturating_sub(*t)).powf(-d);
        }
        let recent = match hist.first() {
            Some(t) => {
                if n_acc > 0 {
                    time_now.saturating_sub(*t)
                } else {
                    0
                }
            }
            None => 0,
        };
        let sum = if n_acc > avail && avail == 10 {
            let tn = time_now.saturating_sub(first);
            let tk = time_now.saturating_sub(*hist.last().unwrap());
            if tn != tk {
                sum0 + (nf(n_acc - 10) * (nf(tn).powf(1.0 - d) - nf(tk).powf(1.0 - d))) / ((1.0 - d) * nf(tn.saturating_sub(tk)))
            } else {
                sum0 + nf(n_acc - avail) * nf(tn).powf(-d)
            }
        } else {
            sum0
        };
        if sum > 0.0 {
            let b = (sum / (1.0 + sum)).ln();
            if recent != 0 && self.base_inhibition {
                let odds = (1.0 + (nf(recent) / 10.0).powf(-1.0)).powf(-1.0);
                b + (odds / (1.0 + odds)).ln()
            } else {
                b
            }
        } else {
            ACT_LOW
        }
    }

    /// `finishHist`.
    fn finish_hist(&mut self, n: u64, time_now: u64, prev1: u64, access: bool, prohibited: bool) {
        if self.base_level && access {
            if prev1 == 0 && !prohibited {
                self.hist_add(n, time_now)
            } else {
                self.hist_push(n, time_now)
            }
        }
    }

    /// `finishTail`.
    fn finish_tail(&mut self, n: u64, v: f64, num_edges: u64) -> f64 {
        let base = if v == ACT_LOW || v == 0.0 {
            let b = nf(self.clock + self.base_offset).powf(-self.base_decay);
            (b / (1.0 + b)).ln()
        } else {
            v
        };
        if self.spreading && self.spread.spread_to.contains(&n) {
            let sp = self.spread.fake.get(&n).map(|f| f.spread).unwrap_or(0.0);
            let off = self.sp_offset();
            let m = if sp == 0.0 || sp < off { 0.0 } else { sp.ln() - off.ln() };
            self.spread.fake.insert(n, Fake { base: v, spread: sp, value: base + m });
            return base + m;
        }
        self.lti_act.insert(n, base);
        self.lti_base.insert(n, v);
        self.set_acts(n, if num_edges < self.thresh { base } else { ACT_MAX });
        base
    }

    /// `finish`.
    #[allow(clippy::too_many_arguments)]
    fn finish(&mut self, n: u64, time_now: u64, prev_n: u64, prev_t: u64, prev1: u64, access: bool, prohibited: bool, num_edges: u64) -> f64 {
        let n_new = prev_n + if access { 1 } else { 0 };
        self.set_acc(
            n,
            n_new,
            if access { time_now } else { prev_t },
            if prev_n == 0 {
                if access {
                    time_now
                } else {
                    0
                }
            } else {
                prev1
            },
        );
        self.finish_hist(n, time_now, prev1, access, prohibited);
        let v = if self.base_level {
            self.calc_base(n, time_now + if access { 1 } else { 0 }, n_new, prev1)
        } else if self.frequency {
            nf(n_new)
        } else {
            nf(time_now)
        };
        self.finish_tail(n, v, num_edges)
    }

    /// `activateNA`.
    pub fn activate_na(&mut self, n: u64, num_edges: u64) -> f64 {
        let (prev_n0, prev_t, prev1) = self.acc_of(n);
        let (prev_n, prohibited) = match self.prohib_of(n) {
            Some(true) => {
                let k = self.hist_head(n);
                self.hist_remove(n);
                self.prohib.insert(n, false);
                (prev_n0.saturating_sub(k), true)
            }
            Some(false) => (prev_n0, true),
            None => (prev_n0, false),
        };
        let clock = self.clock;
        self.finish(n, clock, prev_n, prev_t, prev1, false, prohibited, num_edges)
    }

    /// `refreshIncr` — O(1) lookup via `idx.by_last_access` instead of linear `acc_times` scan.
    fn refresh_incr(&mut self, time_now: u64) {
        if !(self.base_level && self.base_update == BaseUpdate::Incremental) {
            return;
        }
        let threshes = self.base_threshes.clone();
        for b in threshes {
            if b > 0 && time_now > b {
                let target_last = time_now - b;
                if let Some(set) = self.idx.by_last_access.get(&target_last) {
                    let mut ids: Vec<u64> = set.iter().copied().collect();
                    ids.sort_unstable();
                    for m in ids {
                        let ne = self.n_edges(m);
                        self.activate_na(m, ne);
                    }
                }
            }
        }
    }

    /// `activateA`.
    pub fn activate_a(&mut self, n: u64, num_edges: u64) -> f64 {
        let (prev_n0, prev_t, prev1) = self.acc_of(n);
        let time_now = self.clock;
        let (prev_n, prohibited) = match self.prohib_of(n) {
            Some(dirty) => {
                let k = if dirty { self.hist_head(n) } else { 0 };
                if dirty {
                    self.hist_remove(n);
                }
                self.prohib.remove(&n);
                (prev_n0.saturating_sub(k), true)
            }
            None => (prev_n0, false),
        };
        self.clock = time_now + 1;
        self.refresh_incr(time_now);
        self.finish(n, time_now, prev_n, prev_t, prev1, true, prohibited, num_edges)
    }

    /// `activate`.
    pub fn activate(&mut self, n: u64, access: bool, num_edges: u64) -> f64 {
        if access {
            self.activate_a(n, num_edges)
        } else {
            self.activate_na(n, num_edges)
        }
    }

    /// `lowAct`.
    pub fn low_act(&mut self, n: u64) {
        self.set_acts(n, ACT_LOW);
    }

    /// `appendEdge`.
    pub fn append_edge(&mut self, n: u64, a: f64, xv: (Sym, LVal)) -> usize {
        let row = self.next_row();
        let ei = self.edges.len();
        self.edges.push(Edge { row, lti: n, attr: xv.0, val: xv.1, act: a, weight: 0.0, attr_weight: 0.0 });
        self.index_pushed_edge(ei);
        ei
    }

    /// `invalidateFrom` — O(affected) via inverted `traj_walkers` and `mc_node_walkers` hash indices.
    pub fn invalidate_from(&mut self, p: u64) {
        let is_ppr = self.sp_mode == SpMode::PprMatrix;
        if let Some(sources) = self.spread.traj_walkers.remove(&p) {
            let follows = |path: &Vec<u64>| path.iter().take(10).enumerate().any(|(i, x)| *x == p && i + 1 < path.len());
            for src in sources {
                if let Some(rows) = self.spread.traj.get_mut(&src) {
                    for (path, v) in rows.iter_mut() {
                        *v = *v && !(is_ppr || follows(path));
                    }
                }
            }
        }
        self.mc_invalidate_node(p);
        self.spread.csr.dirty_rows.insert(p);
        self.spread.active_fp_csr.dirty = true;
    }

    /// `write`: `LTM_to_DB` with hash-index maintenance and hyperedge incidence fan-out.
    pub fn write(&mut self, n: u64, aug: &[(Sym, LVal)], remove_old: bool, act: bool) {
        self.ensure_lti(n);
        let had_old_lti_edges = if remove_old {
            let had = self.edges_of(n).iter().any(|e| e.lti_slot_count() > 0);
            if self.n_edges(n) > 0 {
                self.edges.retain(|e| e.lti != n);
                self.rebuild_edge_indices();
            }
            had
        } else {
            false
        };
        let existing: Vec<Edge> = self.edges_of(n).into_iter().cloned().collect();
        let existing_lti_slots: u64 = existing.iter().map(|e| e.lti_slot_count()).sum();
        let aug: Vec<(Sym, LVal)> = erase_dups(aug)
            .into_iter()
            .filter(|(a, v)| !existing.iter().any(|e| e.attr == *a && e.val == *v))
            .collect();
        let new_lti_slots: u64 = aug
            .iter()
            .map(|(a, v)| (matches!(a, Sym::Id(x) if *x != 0) as u64) + (v.is_lti() as u64))
            .sum();
        let added_edges = new_lti_slots > 0;
        let total_lti_slots = existing_lti_slots + new_lti_slots;
        let fan = if total_lti_slots > 0 { 1.0 / nf(total_lti_slots) } else { 0.0 };

        let mut aug2: Vec<(Sym, LVal)> = aug.iter().filter(|(a, v)| !a.is_id() && !v.is_lti()).cloned().collect();
        aug2.extend(aug.iter().filter(|(a, v)| a.is_id() || v.is_lti()).cloned());
        let aug = aug2;

        let total = existing.len() as u64 + aug.len() as u64;
        let above = total >= self.thresh;
        if (existing.len() as u64) < self.thresh && above {
            self.low_act(n);
        }
        let pa = if act {
            let aoa = self.activate_on_add;
            self.activate(n, aoa, total)
        } else {
            ACT_LOW
        };
        let web_act = if act && !above { pa } else { ACT_LOW };
        self.prohib_rows.insert(n);

        for (x, v) in &aug {
            if let Sym::Id(ma) = x {
                self.ensure_lti(*ma);
            } else {
                self.register_sym(x.clone());
            }
            match v {
                LVal::Const(c) => self.register_sym(c.clone()),
                LVal::Lti(mv) => self.ensure_lti(*mv),
            }
        }

        let ex_rows: FxSet<u64> = existing.iter().map(|e| e.row).collect();
        for xv in aug {
            self.append_edge(n, web_act, xv);
        }
        if let Some(ixs) = self.idx.by_lti.get(&n).cloned() {
            for ei in ixs {
                let e = &mut self.edges[ei];
                let touch = added_edges || !ex_rows.contains(&e.row);
                if touch {
                    if e.val_lti().is_some() {
                        e.weight = fan;
                    }
                    if e.attr_lti().is_some() {
                        e.attr_weight = fan;
                    }
                }
            }
        }
        if added_edges || had_old_lti_edges {
            self.spread.csr.dirty = true;
        }
        if self.spreading && (added_edges || had_old_lti_edges) {
            self.invalidate_from(n);
        }
    }
}

// ---------------------------------------------------------------- queries

/// `MathCond`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MathCond {
    Less(f64),
    Greater(f64),
    LessEq(f64),
    GreaterEq(f64),
    Max,
    Min,
}

/// `CueAttr`: exact constant/LTI attribute or wildcard variable attribute on hyperedges.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CueAttr {
    Exact(Sym),
    Any,
}

/// `CueKind`.
#[derive(Clone, Debug, PartialEq)]
pub enum CueKind {
    Any,
    Const(Sym),
    Lti(u64),
    Math(MathCond),
}

/// `CueEl`.
#[derive(Clone, Debug, PartialEq)]
pub struct CueEl {
    pub attr: CueAttr,
    pub kind: CueKind,
    pub pos: bool,
    pub attr_var: Option<u64>,
    pub val_var: Option<u64>,
    pub attr_is_root: bool,
    pub val_is_root: bool,
}

impl CueEl {
    pub fn exact(attr: Sym, kind: CueKind, pos: bool) -> Self {
        CueEl {
            attr: CueAttr::Exact(attr),
            kind,
            pos,
            attr_var: None,
            val_var: None,
            attr_is_root: false,
            val_is_root: false,
        }
    }

    #[inline]
    pub fn has_var_constraints(&self) -> bool {
        self.attr_var.is_some() || self.val_var.is_some() || self.attr_is_root || self.val_is_root
    }
}

/// libstdc++'s binary heap (`heapUp`): `lt a b` means `a` has lower priority.
pub fn heap_up<T: Clone>(lt: &dyn Fn(&T, &T) -> bool, h: &mut [T], hole0: usize, top: usize, v: T) {
    let mut hole = hole0;
    for _ in 0..64 {
        if hole > top {
            let parent = (hole - 1) / 2;
            if lt(&h[parent], &v) {
                h[hole] = h[parent].clone();
                hole = parent;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    h[hole] = v;
}

/// `heapPush`.
pub fn heap_push<T: Clone>(lt: &dyn Fn(&T, &T) -> bool, h: &mut Vec<T>, v: T) {
    let n = h.len();
    h.push(v.clone());
    heap_up(lt, h, n, 0, v);
}

/// `heapPop`: the top element (the heap keeps the rest).
pub fn heap_pop<T: Clone>(lt: &dyn Fn(&T, &T) -> bool, h: &mut Vec<T>) -> Option<T> {
    if h.is_empty() {
        return None;
    }
    let top = h[0].clone();
    if h.len() == 1 {
        h.clear();
        return Some(top);
    }
    let len = h.len() - 1;
    let v = h[len].clone();
    h[len] = top.clone();
    let mut hole = 0usize;
    let mut second = 0usize;
    for _ in 0..64 {
        if second < (len - 1) / 2 {
            second = 2 * (second + 1);
            if lt(&h[second], &h[second - 1]) {
                second -= 1;
            }
            h[hole] = h[second].clone();
            hole = second;
        } else {
            break;
        }
    }
    if len % 2 == 0 && second == (len - 2) / 2 {
        second = 2 * (second + 1);
        h[hole] = h[second - 1].clone();
        hole = second - 1;
    }
    heap_up(lt, h, hole, 0, v);
    h.pop();
    Some(top)
}

/// `heapOrder`.
pub fn heap_order<T: Clone>(lt: &dyn Fn(&T, &T) -> bool, xs: Vec<T>) -> Vec<T> {
    let n = xs.len();
    let mut h: Vec<T> = Vec::new();
    for x in xs {
        heap_push(lt, &mut h, x);
    }
    let mut out = vec![];
    for _ in 0..n + 1 {
        match heap_pop(lt, &mut h) {
            Some(x) => out.push(x),
            None => break,
        }
    }
    out
}

/// `actLess`.
fn act_less(x: &(f64, u64), y: &(f64, u64)) -> bool {
    y.0 > x.0
}

#[derive(Clone, Copy, Debug, Default)]
struct Bound {
    committed: Option<f64>,
    staged: Option<f64>,
}

fn best_above(is_max: bool, v: f64, b: Option<f64>) -> bool {
    match b {
        None => true,
        Some(b) => {
            if is_max {
                v > b
            } else {
                v < b
            }
        }
    }
}

fn stage(is_max: bool, v: f64, b: Option<f64>) -> Option<f64> {
    match b {
        None => Some(v),
        Some(b) => {
            if if is_max { v > b } else { v < b } {
                Some(v)
            } else {
                Some(b)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum BoundSym {
    Lti(u64),
    Const(Sym),
}

impl SMemDB {
    /// `weight` — O(1) via hash indices `by_attr_val`, `by_attr_ltis`, and `by_val`.
    pub fn weight(&self, el: &CueEl) -> u64 {
        match (&el.attr, &el.kind) {
            (CueAttr::Exact(a), CueKind::Const(c)) => self
                .idx
                .by_attr_val
                .get(&(a.clone(), LVal::Const(c.clone())))
                .map(|v| v.len() as u64)
                .unwrap_or(0),
            (CueAttr::Exact(a), CueKind::Lti(n)) => self
                .idx
                .by_attr_val
                .get(&(a.clone(), LVal::Lti(*n)))
                .map(|v| v.len() as u64)
                .unwrap_or(0),
            (CueAttr::Exact(a), _) => self.idx.by_attr_ltis.get(a).map(|s| s.len() as u64).unwrap_or(0),
            (CueAttr::Any, CueKind::Const(c)) => self.idx.by_val.get(&LVal::Const(c.clone())).map(|v| v.len() as u64).unwrap_or(0),
            (CueAttr::Any, CueKind::Lti(n)) => self.idx.by_val.get(&LVal::Lti(*n)).map(|v| v.len() as u64).unwrap_or(0),
            (CueAttr::Any, _) => self.idx.by_lti.len() as u64,
        }
    }

    /// `rowsFor` — O(1) hash-indexed slice lookup.
    pub fn rows_for(&self, el: &CueEl) -> Vec<&Edge> {
        let base_edges: Vec<&Edge> = match (&el.attr, &el.kind) {
            (CueAttr::Exact(a), CueKind::Const(c)) => self
                .idx
                .by_attr_val
                .get(&(a.clone(), LVal::Const(c.clone())))
                .map(|ixs| ixs.iter().map(|&i| &self.edges[i]).collect())
                .unwrap_or_default(),
            (CueAttr::Exact(a), CueKind::Lti(n)) => self
                .idx
                .by_attr_val
                .get(&(a.clone(), LVal::Lti(*n)))
                .map(|ixs| ixs.iter().map(|&i| &self.edges[i]).collect())
                .unwrap_or_default(),
            (CueAttr::Exact(a), _) => self
                .idx
                .by_attr
                .get(a)
                .map(|ixs| ixs.iter().map(|&i| &self.edges[i]).collect())
                .unwrap_or_default(),
            (CueAttr::Any, CueKind::Const(c)) => self
                .idx
                .by_val
                .get(&LVal::Const(c.clone()))
                .map(|ixs| ixs.iter().map(|&i| &self.edges[i]).collect())
                .unwrap_or_default(),
            (CueAttr::Any, CueKind::Lti(n)) => self
                .idx
                .by_val
                .get(&LVal::Lti(*n))
                .map(|ixs| ixs.iter().map(|&i| &self.edges[i]).collect())
                .unwrap_or_default(),
            (CueAttr::Any, _) => self.edges.iter().collect(),
        };
        if !el.attr_is_root && !el.val_is_root && !(el.attr_var.is_some() && el.attr_var == el.val_var) {
            return base_edges;
        }
        base_edges
            .into_iter()
            .filter(|e| Self::edge_matches_self_constraints(e, e.lti, el))
            .collect()
    }

    fn edge_matches_self_constraints(e: &Edge, cand: u64, el: &CueEl) -> bool {
        if el.attr_is_root && e.attr != Sym::Id(cand) {
            return false;
        }
        if el.val_is_root && e.val != LVal::Lti(cand) {
            return false;
        }
        if let (Some(va), Some(vv)) = (el.attr_var, el.val_var) {
            if va == vv {
                let sa = match &e.attr {
                    Sym::Id(l) => BoundSym::Lti(*l),
                    c => BoundSym::Const(c.clone()),
                };
                let sv = match &e.val {
                    LVal::Lti(l) => BoundSym::Lti(*l),
                    LVal::Const(c) => BoundSym::Const(c.clone()),
                };
                if sa != sv {
                    return false;
                }
            }
        }
        true
    }

    fn verify_cue_var_bindings(&self, cand: u64, pos_els: &[&CueEl]) -> bool {
        let constrained: Vec<&CueEl> = pos_els.iter().copied().filter(|e| e.has_var_constraints()).collect();
        if constrained.is_empty() {
            return true;
        }
        let cand_edges = self.edges_of(cand);
        let mut bindings: FxMap<u64, BoundSym> = fx::map();
        Self::match_var_els(&cand_edges, cand, &constrained, 0, &mut bindings)
    }

    fn match_var_els(edges: &[&Edge], cand: u64, els: &[&CueEl], idx: usize, bindings: &mut FxMap<u64, BoundSym>) -> bool {
        if idx >= els.len() {
            return true;
        }
        let el = els[idx];
        for &e in edges {
            if let CueAttr::Exact(a) = &el.attr {
                if &e.attr != a {
                    continue;
                }
            }
            match &el.kind {
                CueKind::Const(c) if e.val != LVal::Const(c.clone()) => continue,
                CueKind::Lti(l) if e.val != LVal::Lti(*l) => continue,
                CueKind::Math(m) => {
                    let Some(v) = (match &e.val {
                        LVal::Const(c) => c.num(),
                        _ => None,
                    }) else {
                        continue;
                    };
                    let ok = match m {
                        MathCond::Less(x) => v < *x,
                        MathCond::Greater(x) => v > *x,
                        MathCond::LessEq(x) => v <= *x,
                        MathCond::GreaterEq(x) => v >= *x,
                        MathCond::Max | MathCond::Min => true,
                    };
                    if !ok {
                        continue;
                    }
                }
                _ => {}
            }
            if !Self::edge_matches_self_constraints(e, cand, el) {
                continue;
            }
            let mut added_a = false;
            if let Some(va) = el.attr_var {
                let sym_a = match &e.attr {
                    Sym::Id(l) => BoundSym::Lti(*l),
                    c => BoundSym::Const(c.clone()),
                };
                if let Some(prev) = bindings.get(&va) {
                    if *prev != sym_a {
                        continue;
                    }
                } else {
                    bindings.insert(va, sym_a);
                    added_a = true;
                }
            }
            let mut added_v = false;
            if let Some(vv) = el.val_var {
                let sym_v = match &e.val {
                    LVal::Lti(l) => BoundSym::Lti(*l),
                    LVal::Const(c) => BoundSym::Const(c.clone()),
                };
                if let Some(prev) = bindings.get(&vv) {
                    if *prev != sym_v {
                        if added_a {
                            bindings.remove(&el.attr_var.unwrap());
                        }
                        continue;
                    }
                } else {
                    bindings.insert(vv, sym_v);
                    added_v = true;
                }
            }
            if Self::match_var_els(edges, cand, els, idx + 1, bindings) {
                return true;
            }
            if added_v {
                bindings.remove(&el.val_var.unwrap());
            }
            if added_a {
                bindings.remove(&el.attr_var.unwrap());
            }
        }
        false
    }

    /// `numsOf` — O(deg(cand)) via `by_lti`.
    pub fn nums_of(&self, cand: u64, attr: &CueAttr) -> Vec<f64> {
        let Some(ixs) = self.idx.by_lti.get(&cand) else { return vec![] };
        ixs.iter()
            .filter_map(|&i| {
                let e = &self.edges[i];
                if let CueAttr::Exact(a) = attr {
                    if &e.attr != a {
                        return None;
                    }
                }
                match &e.val {
                    LVal::Const(c) => c.num(),
                    _ => None,
                }
            })
            .collect()
    }

    /// `weighted`.
    pub fn weighted(&self, els: &[CueEl]) -> Vec<CueEl> {
        let xs: Vec<(u64, CueEl)> = els.iter().map(|e| (self.weight(e), e.clone())).collect();
        heap_order(&|a: &(u64, CueEl), b: &(u64, CueEl)| a.0 > b.0, xs).into_iter().map(|x| x.1).collect()
    }

    /// `candOrder` — O(1) hash lookups for `fake` and `lti_act`.
    pub fn cand_order(&self, rows: Vec<&Edge>) -> Vec<u64> {
        let mut rows = rows;
        qsort(&mut rows, &|a: &&Edge, b: &&Edge| a.act > b.act || (a.act == b.act && a.row > b.row));
        let (sp_rows, rows): (Vec<&Edge>, Vec<&Edge>) = if self.spreading {
            let mut sp: Vec<&Edge> = rows.iter().filter(|e| self.spread.fake.contains_key(&e.lti)).copied().collect();
            sp.reverse();
            (sp, rows.iter().filter(|e| !self.spread.fake.contains_key(&e.lti)).copied().collect())
        } else {
            (vec![], rows)
        };
        let nbig = rows.iter().take_while(|e| e.act == ACT_MAX).count();
        let mut q: Vec<(f64, u64)> = vec![];
        for e in &rows[..nbig] {
            heap_push(&act_less, &mut q, (self.act_of(e.lti), e.lti));
        }
        for e in &sp_rows {
            heap_push(&act_less, &mut q, (self.spread.fake.get(&e.lti).map(|f| f.value).unwrap_or(0.0), e.lti));
        }
        let rest = &rows[nbig..];
        let mut out = vec![];
        let mut i = 0;
        for _ in 0..rows.len() + sp_rows.len() + 1 {
            let top = q.first().cloned();
            match (rest.get(i), top) {
                (None, None) => break,
                (Some(r), None) => {
                    out.push(r.lti);
                    i += 1;
                }
                (None, Some(_)) => {
                    let t = heap_pop(&act_less, &mut q).unwrap();
                    out.push(t.1);
                }
                (Some(r), Some(t)) => {
                    if r.act > t.0 {
                        out.push(r.lti);
                        i += 1;
                    } else {
                        heap_pop(&act_less, &mut q);
                        out.push(t.1);
                    }
                }
            }
        }
        dedup_first(&out)
    }

    /// `query`: the retrieved LTI, if any.
    pub fn query(&self, els: &[CueEl], prohibit: &[u64], full: bool) -> Option<u64> {
        self.query_n(els, prohibit, full, 1).last().copied()
    }

    /// The query's matches in the order found, stopping after `limit` unless `full`.
    pub fn query_n(&self, els: &[CueEl], prohibit: &[u64], full: bool, limit: usize) -> Vec<u64> {
        let sorted = self.weighted(els);
        let Some(ci) = sorted.iter().position(|e| e.pos) else { return vec![] };
        let mut found: Vec<u64> = vec![];
        let cands = self.cand_order(self.rows_for(&sorted[ci]));
        let feats: Vec<FxSet<u64>> = sorted.iter().map(|el| self.rows_for(el).iter().map(|e| e.lti).collect()).collect();
        let pos_refs: Vec<&CueEl> = sorted.iter().filter(|e| e.pos).collect();
        let need_var_check = pos_refs.iter().any(|e| e.has_var_constraints());
        let mut matched = false;
        let mut prohib: FxSet<u64> = prohibit.iter().copied().collect();
        let mut first = false;
        let mut bounds: Vec<Bound> = vec![Bound::default(); sorted.len()];
        for cand in cands {
            if (!full && matched && found.len() >= limit) || prohib.contains(&cand) {
                continue;
            }
            let mut ok = true;
            let mut bs = bounds.clone();
            for (i, el) in sorted.iter().enumerate() {
                if !ok {
                    break;
                }
                let is_math = matches!(el.kind, CueKind::Math(_));
                if i == ci && !is_math {
                    continue;
                }
                match &el.kind {
                    CueKind::Math(m) => {
                        let vs = self.nums_of(cand, &el.attr);
                        let mut b = bs[i];
                        let mut met = false;
                        for v in vs {
                            match m {
                                MathCond::Less(x) => met = met || v < *x,
                                MathCond::Greater(x) => met = met || v > *x,
                                MathCond::LessEq(x) => met = met || v <= *x,
                                MathCond::GreaterEq(x) => met = met || v >= *x,
                                MathCond::Max => {
                                    if best_above(true, v, b.committed) {
                                        met = true;
                                        b.staged = stage(true, v, b.staged);
                                    }
                                }
                                MathCond::Min => {
                                    if best_above(false, v, b.committed) {
                                        met = true;
                                        b.staged = stage(false, v, b.staged);
                                    }
                                }
                            }
                        }
                        bs[i] = b;
                        ok = met;
                    }
                    _ => ok = if el.pos { feats[i].contains(&cand) } else { !feats[i].contains(&cand) },
                }
            }
            if ok && need_var_check && !self.verify_cue_var_bindings(cand, &pos_refs) {
                ok = false;
            }
            if ok {
                for b in &mut bs {
                    b.committed = b.staged;
                }
                bounds = bs;
                matched = true;
                found.push(cand);
                prohib.insert(cand);
                first = true;
            } else if first {
                for b in &mut bs {
                    b.staged = b.committed;
                }
                bounds = bs;
            } else {
                bounds = bs;
            }
        }
        found
    }

    /// `candElem`.
    pub fn cand_elem(&self, els: &[CueEl]) -> Option<CueEl> {
        let sorted = self.weighted(els);
        sorted.iter().position(|e| e.pos).map(|i| sorted[i].clone())
    }

    /// `markProhibits`.
    pub fn mark_prohibits(&mut self, ps: &[u64]) {
        for &p in ps {
            if self.prohib_rows.contains(&p) {
                self.prohib.entry(p).or_insert(true);
            }
        }
    }

    /// `naiveUpdate`.
    pub fn naive_update(&mut self, els: &[CueEl]) {
        if !(self.base_level && self.base_update == BaseUpdate::Naive) {
            return;
        }
        if let Some(cs) = self.cand_elem(els) {
            let ls: Vec<u64> = self.rows_for(&cs).iter().map(|e| e.lti).collect();
            let mut ids = erase_dups(&ls);
            ids.sort_unstable();
            for m in ids {
                let ne = self.n_edges(m);
                self.activate_na(m, ne);
            }
        }
    }

    /// An LTI's augmentations in the row order of Soar's `web_expand` query:
    /// LTI-attributed hyperedges first (ordered by `-attr_lti`), then constant attributes
    /// ordered by their `sym_rank` (O(1) hash lookup), with LTI values before constant values.
    pub fn expand_soar(&self, n: u64) -> Vec<(Sym, LVal)> {
        let attr_key = |s: &Sym| -> (u8, u64) {
            match s {
                Sym::Id(l) => (0, u64::MAX - *l),
                _ => (1, self.idx.sym_rank.get(s).copied().unwrap_or(u64::MAX)),
            }
        };
        let const_rank = |s: &Sym| self.idx.sym_rank.get(s).copied().unwrap_or(u64::MAX);
        let mut kids = self.expand(n);
        kids.sort_by_key(|(a, v)| match v {
            LVal::Lti(l) => (attr_key(a), 0u8, *l),
            LVal::Const(c) => (attr_key(a), 1u8, const_rank(c)),
        });
        kids
    }

    /// `expand`: an LTI's augmentations in row order via O(1) `by_lti`.
    pub fn expand(&self, n: u64) -> Vec<(Sym, LVal)> {
        self.edges_of(n).into_iter().map(|e| (e.attr.clone(), e.val.clone())).collect()
    }
}

// ---------------------------------------------------------------- spreading activation:
// hyperedges + Hebbian plasticity + CSR sparse matrix + Personalized PageRank + Monte Carlo fingerprinting

/// `mset`: association lists kept in increasing key order.
pub fn mset(m: &mut Vec<(u64, f64)>, k: u64, v: f64) {
    match m.binary_search_by_key(&k, |e| e.0) {
        Ok(i) => m[i].1 = v,
        Err(i) => m.insert(i, (k, v)),
    }
}

type HeapItem = (f64, Vec<(u64, f64)>);

impl SMemDB {
    /// Records a WMA-driven Hebbian touch on edge `(parent -> child)` at cycle `t`.
    pub fn record_edge_upd(&mut self, parent: u64, child: u64, touches: f64, cycle: u64) {
        if !self.sp_edge_upd || parent == 0 || child == 0 {
            return;
        }
        self.spread.edge_upd.entry(parent).or_default().push((child, touches, cycle));
        self.spread.invalid.insert(parent);
    }

    /// `spChildren` — O(deg(x)) via `by_lti`, emitting both value-LTI and attribute-LTI hyperedge endpoints.
    pub fn sp_children(&self, x: u64) -> Vec<(u64, f64)> {
        let Some(ixs) = self.idx.by_lti.get(&x) else { return vec![] };
        let mut rows: Vec<(u64, f64, u64, u8)> = Vec::with_capacity(ixs.len() * 2);
        for &ei in ixs {
            let e = &self.edges[ei];
            if let LVal::Lti(c) = e.val {
                if c != 0 {
                    rows.push((c, e.weight, e.row, 0));
                }
            }
            if let Sym::Id(a) = e.attr {
                if a != 0 {
                    rows.push((a, e.attr_weight, e.row, 1));
                }
            }
        }
        qsort(&mut rows, &|a, b| {
            a.0 < b.0 || (a.0 == b.0 && (a.1 < b.1 || (a.1 == b.1 && (a.2 < b.2 || (a.2 == b.2 && a.3 < b.3)))))
        });
        rows.into_iter().map(|(c, w, _, _)| (c, w)).collect()
    }

    /// `applyEdgeUpd` — O(deg(p)) Hebbian reinforcement & multiplicative sibling decay across
    /// both value-LTI and attribute-LTI hyperedge incidences of `p`.
    pub fn apply_edge_upd(&mut self, p: u64) {
        let Some(us) = self.spread.edge_upd.remove(&p) else { return };
        let u = self.sp_edge_factor;
        let fin = |old: &FxMap<u64, f64>, upd: &FxMap<u64, f64>, tt: f64| -> FxMap<u64, f64> {
            let mut o2: FxMap<u64, f64> = fx::map();
            let mut sum = 0.0;
            let decay = u.powf(tt);
            for (&ch, &w) in old {
                let w2 = match upd.get(&ch) {
                    None => decay * w,
                    Some(&d) => w + d,
                };
                o2.insert(ch, w2);
                sum += w2;
            }
            if sum > 0.0 {
                for v in o2.values_mut() {
                    *v /= sum;
                }
            }
            o2
        };

        let kids = self.sp_children(p);
        let mut slot_counts: FxMap<u64, u32> = fx::map();
        let mut init_weights: FxMap<u64, f64> = fx::map();
        for &(c, w) in &kids {
            *slot_counts.entry(c).or_insert(0) += 1;
            *init_weights.entry(c).or_insert(0.0) += w;
        }

        let mut old: FxMap<u64, f64> = fx::map();
        let mut upd: FxMap<u64, f64> = fx::map();
        let mut tt = 0.0;
        let mut first = true;
        let mut prev_t = 0u64;
        for (ch, n, t) in us {
            if t != prev_t && !first {
                old = fin(&old, &upd, tt);
                upd.clear();
                tt = 0.0;
            }
            if first {
                for (&c, &w) in &init_weights {
                    old.insert(c, w);
                    upd.insert(c, 0.0);
                }
            }
            tt += n;
            let nn = if n >= 0.0 { n as u64 } else { 0 };
            let oldv = old.get(&ch).copied().unwrap_or(0.0);
            old.entry(ch).or_insert(0.0);
            for k in 1..=nn {
                if (k as f64) <= n {
                    let delta = (1.0 - oldv) * (1.0 - u) * u.powf(k as f64 - 1.0);
                    *upd.entry(ch).or_insert(0.0) += delta;
                }
            }
            first = false;
            prev_t = t;
        }
        let updated = fin(&old, &upd, tt);
        if let Some(ixs) = self.idx.by_lti.get(&p).cloned() {
            for ei in ixs {
                let e = &mut self.edges[ei];
                if let LVal::Lti(c) = e.val {
                    if let Some(&w_tot) = updated.get(&c) {
                        let mult = slot_counts.get(&c).copied().unwrap_or(1) as f64;
                        e.weight = w_tot / mult;
                    }
                }
                if let Sym::Id(a) = e.attr {
                    if let Some(&w_tot) = updated.get(&a) {
                        let mult = slot_counts.get(&a).copied().unwrap_or(1) as f64;
                        e.attr_weight = w_tot / mult;
                    }
                }
            }
        }
        self.spread.csr.dirty_rows.insert(p);
    }

    fn flush_all_edge_updates(&mut self) {
        if self.spread.edge_upd.is_empty() {
            return;
        }
        let mut pending: Vec<u64> = self.spread.edge_upd.keys().copied().collect();
        pending.sort_unstable();
        for p in pending {
            self.apply_edge_upd(p);
        }
    }

    fn compute_row_weights(&self, u: u64, row_accum: &mut FxMap<u64, f64>) {
        row_accum.clear();
        let b = self.sp_baseline;
        let avoid_self = self.sp_loop;
        if let Some(ixs) = self.idx.by_lti.get(&u) {
            for &ei in ixs {
                let e = &self.edges[ei];
                if let LVal::Lti(c) = e.val {
                    if c != 0 && !(avoid_self && c == u) {
                        let w = if e.weight >= b { e.weight } else { 0.0 };
                        *row_accum.entry(c).or_insert(0.0) += w;
                    }
                }
                if let Sym::Id(a) = e.attr {
                    if a != 0 && !(avoid_self && a == u) {
                        let w = if e.attr_weight >= b { e.attr_weight } else { 0.0 };
                        *row_accum.entry(a).or_insert(0.0) += w;
                    }
                }
            }
        }
    }

    /// Rebuilds the Compressed Sparse Row hyperedge transition matrix `W` when structurally dirty,
    /// or updates only Hebbian-modified rows in place in `O(deg(u))`.
    pub fn ensure_csr(&mut self) {
        self.flush_all_edge_updates();
        if !self.spread.csr.dirty {
            if self.spread.csr.dirty_rows.is_empty() {
                return;
            }
            let dirty_rows: Vec<u64> = self.spread.csr.dirty_rows.drain().collect();
            let mut row_accum: FxMap<u64, f64> = fx::map();
            for u in dirty_rows {
                let Some(&ri) = self.spread.csr.node_to_dense.get(&u) else { continue };
                let (start, end) = (self.spread.csr.row_ptr[ri as usize] as usize, self.spread.csr.row_ptr[ri as usize + 1] as usize);
                if start >= end {
                    continue;
                }
                self.compute_row_weights(u, &mut row_accum);
                let mut row_sum = 0.0;
                for k in start..end {
                    let c_lti = self.spread.csr.col_lti[k];
                    let w = row_accum.get(&c_lti).copied().unwrap_or(0.0);
                    self.spread.csr.weights[k] = w;
                    row_sum += w;
                }
                let mut running = 0.0;
                if row_sum > 0.0 {
                    for k in start..end {
                        let prob = self.spread.csr.weights[k] / row_sum;
                        running += prob;
                        self.spread.csr.weights[k] = prob;
                        self.spread.csr.cdf[k] = running;
                    }
                } else {
                    for k in start..end {
                        self.spread.csr.weights[k] = 0.0;
                        self.spread.csr.cdf[k] = 0.0;
                    }
                }
            }
            return;
        }
        let mut nodes = self.ltis.clone();
        nodes.sort_unstable();
        let mut node_to_dense: FxMap<u64, u32> = fx::map();
        for (i, &lti) in nodes.iter().enumerate() {
            node_to_dense.insert(lti, i as u32);
        }
        let mut row_ptr: Vec<u32> = Vec::with_capacity(nodes.len() + 1);
        let mut col_idx: Vec<u32> = Vec::new();
        let mut col_lti: Vec<u64> = Vec::new();
        let mut weights: Vec<f64> = Vec::new();
        let mut cdf: Vec<f64> = Vec::new();
        row_ptr.push(0);

        let mut row_accum: FxMap<u64, f64> = fx::map();

        for &u in &nodes {
            self.compute_row_weights(u, &mut row_accum);
            let mut entries: Vec<(u32, u64, f64)> = row_accum
                .iter()
                .filter_map(|(&c, &w)| node_to_dense.get(&c).map(|&ci| (ci, c, w)))
                .collect();
            entries.sort_unstable_by_key(|x| x.0);
            let row_sum: f64 = entries.iter().map(|x| x.2).sum();
            let mut running = 0.0;
            for (ci, c_lti, w) in entries {
                let prob = if row_sum > 0.0 { w / row_sum } else { 0.0 };
                running += prob;
                col_idx.push(ci);
                col_lti.push(c_lti);
                weights.push(prob);
                cdf.push(running);
            }
            row_ptr.push(col_idx.len() as u32);
        }

        self.spread.csr = SparseHyperCsr {
            nodes,
            node_to_dense,
            row_ptr,
            col_idx,
            col_lti,
            weights,
            cdf,
            dirty: false,
            dirty_rows: fx::set(),
        };
    }

    // ---------------------------------------------------------------- Mode 1: Deterministic (Soar 9.6.6 exact parity over hash-indexed DB)

    /// `construct`: deterministic priority-first bounded walk from source `s`.
    pub fn construct(&mut self, s: u64) {
        let p = self.sp_continue;
        let b = self.sp_baseline;
        let dl = self.sp_depth;
        let lm = self.sp_limit;
        let lt = |x: &HeapItem, y: &HeapItem| y.0 > x.0;
        let mut h: Vec<HeapItem> = vec![(1.0, vec![(s, 1.0)])];
        let mut count = 0u64;
        let mut sp: Vec<(u64, f64)> = vec![];
        let mut rows: Vec<Vec<u64>> = vec![];
        for _ in 0..lm + 2 {
            if h.is_empty() || count >= lm {
                break;
            }
            let (prio, path) = h[0].clone();
            let cur = path.last().map(|x| x.0).unwrap_or(s);
            self.apply_edge_upd(cur);
            let kids = self.sp_children(cur);
            let ia = p * prio;
            heap_pop(&lt, &mut h);
            for (c, w) in kids {
                if !(count < lm && ia > b) {
                    break;
                }
                let good = if self.sp_loop { !path.iter().any(|(i, x)| *i == c && *x == w) } else { c != 0 && !(w < b) };
                if !good {
                    continue;
                }
                let mut newp = path.clone();
                newp.push((c, w));
                let contrib = ia * w;
                let cur_v = sp.binary_search_by_key(&c, |e| e.0).ok().map(|i| sp[i].1).unwrap_or(0.0);
                mset(&mut sp, c, cur_v + contrib);
                rows.push(newp.iter().map(|x| x.0).take(11).collect());
                count += 1;
                if (newp.len() as u64) < dl + 1 && count < lm && (p * ia) * w > b {
                    heap_push(&lt, &mut h, (ia * w, newp));
                }
            }
        }
        let rows: Vec<(Vec<u64>, bool)> = if rows.is_empty() { vec![(vec![s], true)] } else { rows.into_iter().map(|r| (r, true)).collect() };
        for (path, _) in &rows {
            for &node in path.iter().take(10).take(path.len().saturating_sub(1)) {
                self.spread.traj_walkers.entry(node).or_default().insert(s);
            }
        }
        self.spread.traj.insert(s, rows);
        self.spread.like.insert(s, sp);
        self.spread.active_fp_csr.dirty = true;
    }

    // ---------------------------------------------------------------- Mode 2: Monte Carlo Personalized PageRank Fingerprinting

    fn sample_mc_walk_suffix(&self, walk: &mut Vec<u64>, rng: &mut SplitMix64) {
        let alpha = self.sp_continue;
        let max_len = (self.sp_depth as usize) + 1;
        let avoid_loops = self.sp_loop;
        let csr = &self.spread.csr;
        while walk.len() < max_len {
            if rng.next_f64() >= alpha {
                break;
            }
            let cur = *walk.last().unwrap();
            let Some(&ri) = csr.node_to_dense.get(&cur) else { break };
            let (start, end) = (csr.row_ptr[ri as usize] as usize, csr.row_ptr[ri as usize + 1] as usize);
            if start >= end {
                break;
            }
            let total_mass = csr.cdf[end - 1];
            if total_mass <= 0.0 {
                break;
            }
            let target = rng.next_f64() * total_mass;
            let rel = csr.cdf[start..end].partition_point(|&c| c < target).min(end - start - 1);
            let next_lti = csr.col_lti[start + rel];
            if avoid_loops && walk.contains(&next_lti) {
                break;
            }
            walk.push(next_lti);
        }
    }

    fn register_mc_walk(&mut self, s: u64, walk_idx: u32, walk: &[u64]) {
        for &node in walk.iter().take(walk.len().saturating_sub(1)) {
            self.spread.mc_node_walkers.entry(node).or_default().insert((s, walk_idx));
        }
    }

    fn build_mc_fingerprint(&mut self, s: u64) {
        self.ensure_csr();
        if let Some(old_walks) = self.spread.mc_walks.remove(&s) {
            for (wi, w) in old_walks.iter().enumerate() {
                for &node in w.iter().take(w.len().saturating_sub(1)) {
                    if let Some(set) = self.spread.mc_node_walkers.get_mut(&node) {
                        set.remove(&(s, wi as u32));
                    }
                }
            }
        }
        let k_walks = self.sp_walks.max(1) as u32;
        let gen = self.spread.mc_gen;
        let mut walks: Vec<Vec<u64>> = Vec::with_capacity(k_walks as usize);
        for wi in 0..k_walks {
            let mut rng = SplitMix64::seeded(s, wi, gen);
            let mut w = Vec::with_capacity((self.sp_depth as usize).min(16) + 1);
            w.push(s);
            self.sample_mc_walk_suffix(&mut w, &mut rng);
            walks.push(w);
        }
        for (wi, w) in walks.iter().enumerate() {
            self.register_mc_walk(s, wi as u32, w);
        }
        self.spread.mc_walks.insert(s, walks);
        self.recompute_mc_like_from_walks(s);
    }

    fn recompute_mc_like_from_walks(&mut self, s: u64) {
        let mut counts: FxMap<u64, u64> = fx::map();
        if let Some(walks) = self.spread.mc_walks.get(&s) {
            for w in walks {
                for &r in w.iter().skip(1) {
                    *counts.entry(r).or_insert(0) += 1;
                }
            }
        }
        let k_norm = self.sp_walks.max(1) as f64;
        let mut sp: Vec<(u64, f64)> = counts.into_iter().map(|(r, c)| (r, (c as f64) / k_norm)).collect();
        sp.sort_unstable_by_key(|x| x.0);
        let total: f64 = sp.iter().map(|x| x.1).sum();
        if total > 0.0 {
            self.spread.traj_num.insert(s, total);
        } else {
            self.spread.traj_num.remove(&s);
        }
        self.spread.like.insert(s, sp);
        self.spread.active_fp_csr.dirty = true;
    }

    fn mc_invalidate_node(&mut self, p: u64) {
        if self.spread.mc_node_walkers.contains_key(&p) {
            self.spread.mc_dirty_nodes.insert(p);
        }
    }

    fn mc_repair_dirty_nodes(&mut self) {
        if self.spread.mc_dirty_nodes.is_empty() {
            return;
        }
        self.ensure_csr();
        self.spread.mc_gen = self.spread.mc_gen.wrapping_add(1);
        let gen = self.spread.mc_gen;
        let mut changed_pivots: Vec<u64> = self.spread.mc_dirty_nodes.drain().collect();
        changed_pivots.sort_unstable();
        let mut touched_sources: FxSet<u64> = fx::set();

        for p in changed_pivots {
            let Some(affected) = self.spread.mc_node_walkers.remove(&p) else { continue };
            let mut pairs: Vec<(u64, u32)> = affected.into_iter().collect();
            pairs.sort_unstable();
            for (s, wi) in pairs {
                let Some(pos_and_tail) = self.spread.mc_walks.get(&s).and_then(|ws| {
                    let w = ws.get(wi as usize)?;
                    let pos = w.iter().position(|&x| x == p)?;
                    if pos + 1 >= w.len() {
                        return None;
                    }
                    Some((pos, w[pos + 1..].to_vec()))
                }) else {
                    continue;
                };
                let (pos, old_tail) = pos_and_tail;
                for &old_node in &old_tail {
                    if old_node != p {
                        if let Some(set) = self.spread.mc_node_walkers.get_mut(&old_node) {
                            set.remove(&(s, wi));
                        }
                    }
                }
                let mut resampled = {
                    let w = &self.spread.mc_walks[&s][wi as usize];
                    w[..=pos].to_vec()
                };
                let mut rng = SplitMix64::seeded(s, wi, gen ^ p);
                // `walk[pos] == p` was already reached; sample at least the step out of `p`
                // directly from the updated row of `p`, then continue geometrically with `alpha`.
                let alpha = self.sp_continue;
                let max_len = (self.sp_depth as usize) + 1;
                let avoid_loops = self.sp_loop;
                let mut first_from_pivot = true;
                while resampled.len() < max_len {
                    if !first_from_pivot && rng.next_f64() >= alpha {
                        break;
                    }
                    first_from_pivot = false;
                    let cur = *resampled.last().unwrap();
                    let Some(&ri) = self.spread.csr.node_to_dense.get(&cur) else { break };
                    let (start, end) = (self.spread.csr.row_ptr[ri as usize] as usize, self.spread.csr.row_ptr[ri as usize + 1] as usize);
                    if start >= end {
                        break;
                    }
                    let total_mass = self.spread.csr.cdf[end - 1];
                    if total_mass <= 0.0 {
                        break;
                    }
                    let target = rng.next_f64() * total_mass;
                    let rel = self.spread.csr.cdf[start..end].partition_point(|&c| c < target).min(end - start - 1);
                    let next_lti = self.spread.csr.col_lti[start + rel];
                    if avoid_loops && resampled.contains(&next_lti) {
                        break;
                    }
                    resampled.push(next_lti);
                }
                for &node in resampled[pos..].iter().take(resampled[pos..].len().saturating_sub(1)) {
                    self.spread.mc_node_walkers.entry(node).or_default().insert((s, wi));
                }
                if let Some(ws) = self.spread.mc_walks.get_mut(&s) {
                    ws[wi as usize] = resampled;
                }
                touched_sources.insert(s);
            }
        }

        for s in touched_sources {
            self.recompute_mc_like_from_walks(s);
            if self.spread.in_wm.contains_key(&s) {
                self.refresh_active_source_row(s);
            }
        }
    }

    // ---------------------------------------------------------------- Mode 3: CSR Sparse Matrix Personalized PageRank (`SpMode::PprMatrix`)

    fn build_ppr_matrix_fingerprint(&mut self, s: u64) {
        self.ensure_csr();
        let Some(&s_dense) = self.spread.csr.node_to_dense.get(&s) else {
            self.spread.like.insert(s, vec![]);
            self.spread.traj_num.remove(&s);
            return;
        };
        let alpha = self.sp_continue;
        let min_mass = self.sp_baseline;
        let max_depth = self.sp_depth;
        let mut frontier: Vec<(u32, f64)> = vec![(s_dense, 1.0)];
        let mut accum: FxMap<u32, f64> = fx::map();
        let mut visited_interiors: FxSet<u64> = fx::set();
        let mut scratch: FxMap<u32, f64> = fx::map();

        for _ in 0..max_depth {
            if frontier.is_empty() {
                break;
            }
            for &(u_dense, _) in &frontier {
                visited_interiors.insert(self.spread.csr.nodes[u_dense as usize]);
            }
            frontier = self.spread.csr.spmv_transpose_step(alpha, min_mass, &frontier, &mut scratch);
            for &(v_dense, mass) in &frontier {
                *accum.entry(v_dense).or_insert(0.0) += mass;
            }
        }

        for node in visited_interiors {
            self.spread.traj_walkers.entry(node).or_default().insert(s);
        }
        let mut sp: Vec<(u64, f64)> = accum
            .into_iter()
            .map(|(di, mass)| (self.spread.csr.nodes[di as usize], mass))
            .collect();
        sp.sort_unstable_by_key(|x| x.0);
        let total: f64 = sp.iter().map(|x| x.1).sum();
        if total > 0.0 {
            self.spread.traj_num.insert(s, total);
        } else {
            self.spread.traj_num.remove(&s);
        }
        self.spread.traj.insert(s, vec![(vec![s], true)]);
        self.spread.like.insert(s, sp);
        self.spread.active_fp_csr.dirty = true;
    }

    fn refresh_active_source_row(&mut self, s: u64) {
        if let Some(old_rs) = self.spread.cur_by_src.remove(&s) {
            for r in old_rs {
                if let Some(v) = self.spread.cur_by_recip.get_mut(&r) {
                    v.retain(|x| x.0 != s);
                    if v.is_empty() {
                        self.spread.cur_by_recip.remove(&r);
                    }
                }
                self.sp_remove_reach(r);
            }
        }
        if let Some(&n_n) = self.spread.traj_num.get(&s) {
            if let Some(lk) = self.spread.like.get(&s).cloned() {
                for (r, n) in lk {
                    self.sp_enter_row(s, n_n, r, n);
                }
            }
        }
        self.spread.active_fp_csr.dirty = true;
    }

    fn ensure_active_fp_csr(&mut self) {
        if !self.spread.active_fp_csr.dirty {
            return;
        }
        let mut sources: Vec<u64> = self.spread.cur_by_src.keys().copied().collect();
        sources.sort_unstable();
        let mut row_ptr: Vec<u32> = Vec::with_capacity(sources.len() + 1);
        let mut recip_lti: Vec<u64> = Vec::new();
        let mut norm_prob: Vec<f64> = Vec::new();
        row_ptr.push(0);
        for &s in &sources {
            if let (Some(&n_n), Some(lk)) = (self.spread.traj_num.get(&s), self.spread.like.get(&s)) {
                if n_n > 0.0 {
                    for &(r, n) in lk {
                        if n > 0.0 {
                            recip_lti.push(r);
                            norm_prob.push(n / n_n);
                        }
                    }
                }
            }
            row_ptr.push(recip_lti.len() as u32);
        }
        self.spread.active_fp_csr = ActiveFpCsr {
            sources,
            row_ptr,
            recip_lti,
            norm_prob,
            dirty: false,
        };
    }

    /// Precalculates CSR hyperedge transition weights and source fingerprints across all LTIs.
    pub fn precalculate(&mut self) {
        let mut all = self.ltis.clone();
        all.sort_unstable();
        match self.sp_mode {
            SpMode::Deterministic => {
                for s in all {
                    if self.n_edges(s) > 0 {
                        self.sp_fingerprint1(s);
                    }
                }
            }
            SpMode::MonteCarlo => {
                self.ensure_csr();
                for s in all {
                    if self.n_edges(s) > 0 {
                        self.build_mc_fingerprint(s);
                    }
                }
            }
            SpMode::PprMatrix => {
                self.ensure_csr();
                for s in all {
                    if self.n_edges(s) > 0 {
                        self.build_ppr_matrix_fingerprint(s);
                    }
                }
            }
        }
    }

    /// `spInvalidate`.
    pub fn sp_invalidate(&mut self) {
        if self.spread.invalid.is_empty() {
            return;
        }
        let mut inv: Vec<u64> = self.spread.invalid.drain().collect();
        inv.sort_unstable();
        for p in inv {
            self.invalidate_from(p);
        }
    }

    /// `spAdds`.
    pub fn sp_adds(&self) -> Vec<u64> {
        let mut a: Vec<u64> = self.spread.adds.iter().copied().collect();
        a.sort_unstable();
        a
    }

    fn sp_fp_num(&mut self, s: u64) {
        let Some(lk) = self.spread.like.get(&s) else { return };
        if lk.is_empty() {
            return;
        }
        let t: f64 = lk.iter().map(|(_, v)| *v).sum();
        self.spread.traj_num.insert(s, t);
    }

    /// `spFingerprint1`.
    fn sp_fingerprint1(&mut self, s: u64) {
        match self.sp_mode {
            SpMode::Deterministic => {
                let (was_invalid, no_traj) = match self.spread.traj.get(&s) {
                    Some(rows) => (rows.iter().any(|r| !r.1), !rows.iter().any(|r| r.1)),
                    None => (false, true),
                };
                if was_invalid || no_traj {
                    if was_invalid {
                        self.spread.like.remove(&s);
                        self.spread.traj_num.remove(&s);
                    }
                    self.construct(s);
                    self.sp_fp_num(s);
                }
            }
            SpMode::MonteCarlo => {
                if !self.spread.mc_walks.contains_key(&s) {
                    self.build_mc_fingerprint(s);
                }
            }
            SpMode::PprMatrix => {
                let needs = match self.spread.traj.get(&s) {
                    Some(rows) => rows.iter().any(|r| !r.1) || !rows.iter().any(|r| r.1),
                    None => true,
                };
                if needs {
                    self.build_ppr_matrix_fingerprint(s);
                }
            }
        }
    }

    /// `spEnterRow`.
    fn sp_enter_row(&mut self, s: u64, n_n: f64, r: u64, n: f64) {
        let sp = &mut self.spread;
        let recip_vec = sp.cur_by_recip.entry(r).or_default();
        if let Err(pos) = recip_vec.binary_search_by_key(&s, |x| x.0) {
            recip_vec.insert(pos, (s, n, n_n));
        } else {
            return;
        }
        let rs = sp.cur_by_src.entry(s).or_default();
        if !rs.contains(&r) {
            rs.push(r);
        }
        *sp.recip_cnt.entry(r).or_insert(0) += 1;
        sp.active_fp_csr.dirty = true;
    }

    /// `spEnter`.
    fn sp_enter(&mut self, adds: &[u64]) {
        for &s in adds {
            if let Some(&n_n) = self.spread.traj_num.get(&s) {
                if let Some(lk) = self.spread.like.get(&s).cloned() {
                    for (r, n) in lk {
                        self.sp_enter_row(s, n_n, r, n);
                    }
                }
            }
        }
        self.spread.adds.clear();
    }

    /// `spMigrate`.
    fn sp_migrate(&mut self, r: u64, augs: bool) {
        let pb = self.spread.fake.remove(&r).map(|f| f.base).unwrap_or(0.0);
        self.spread.spread_to.remove(&r);
        self.lti_base.insert(r, if pb == 0.0 { ACT_LOW } else { pb });
        self.lti_act.insert(r, pb);
        if augs {
            self.set_acts(r, pb);
        }
    }

    /// `spRemoveReach`.
    fn sp_remove_reach(&mut self, r: u64) {
        let c = self.spread.recip_cnt.get(&r).copied().unwrap_or(0);
        if c <= 1 {
            self.spread.recip_cnt.remove(&r);
            if self.spread.spread_to.contains(&r) {
                self.sp_migrate(r, true);
            }
        } else if let Some(cnt) = self.spread.recip_cnt.get_mut(&r) {
            *cnt = cnt.saturating_sub(1);
        }
    }

    /// `spRemove` — O(deg_fp(s)) via `cur_by_src` & `cur_by_recip`.
    fn sp_remove(&mut self) {
        if self.spread.rems.is_empty() {
            return;
        }
        let mut rems: Vec<u64> = self.spread.rems.drain().collect();
        rems.sort_unstable();
        for s in rems {
            if let Some(mut rs) = self.spread.cur_by_src.remove(&s) {
                rs.sort_unstable();
                for r in rs {
                    if let Some(v) = self.spread.cur_by_recip.get_mut(&r) {
                        if let Ok(pos) = v.binary_search_by_key(&s, |x| x.0) {
                            v.remove(pos);
                        }
                        if v.is_empty() {
                            self.spread.cur_by_recip.remove(&r);
                        }
                    }
                    self.sp_remove_reach(r);
                }
            }
        }
        self.spread.active_fp_csr.dirty = true;
    }

    /// `spCand1` — O(active sources reaching `c`) via `cur_by_recip`.
    fn sp_cand1(&mut self, off: f64, age: f64, f_of: &dyn Fn(u64) -> f64, c: u64) {
        if self.spread.spread_to.contains(&c) {
            self.sp_migrate(c, false);
        }
        let Some(rows) = self.spread.cur_by_recip.get(&c).cloned() else { return };
        let mut stop = false;
        let mut updated = false;
        for (s, n, n_n) in rows {
            if stop || n == 0.0 {
                stop = true;
                continue;
            }
            let (prev_base, spr0) = if self.spread.spread_to.contains(&c) {
                let f = self.spread.fake.get(&c).copied();
                (f.map(|f| f.base).unwrap_or(0.0), f.map(|f| f.spread).unwrap_or(0.0))
            } else {
                (self.lti_base.get(&c).copied().unwrap_or(0.0), 0.0)
            };
            let spr0 = if updated { spr0 } else { 0.0 };
            let raw = f_of(s) * (n / n_n);
            let add = if raw > off { raw } else { off };
            let spr = if spr0 == 0.0 { add } else { add + spr0 };
            let m = spr.ln() - off.ln();
            let nb = if prev_base == ACT_LOW || prev_base == 0.0 { age } else { prev_base };
            let stored = if prev_base == 0.0 { ACT_LOW } else { prev_base };
            let f = Fake { base: stored, spread: spr, value: m + nb };
            self.spread.spread_to.insert(c);
            self.spread.fake.insert(c, f);
            updated = true;
        }
    }

    /// `spCands`: in `MonteCarlo` and `PprMatrix` modes, evaluates spread via CSR sparse
    /// matrix-vector multiplication `Pi_WM^T * s_wm` (`ActiveFpCsr::multiply_sources`), while
    /// `Deterministic` preserves Soar 9.6.6's exact candidate loop.
    pub fn sp_cands(&mut self, cands: &[u64], pre: &dyn Fn(u64) -> Option<f64>) {
        let off = self.sp_offset();
        let age = self.age_base(self.clock);
        let clock = self.clock;
        let bo = self.base_offset;
        let bd = self.base_decay;
        let f_of = |s: u64| -> f64 {
            let dflt = || {
                let y = nf(clock + bo).powf(-bd);
                y / (1.0 + y)
            };
            match pre(s) {
                Some(x) => {
                    if x == 0.0 {
                        dflt()
                    } else {
                        x / (1.0 + x)
                    }
                }
                None => dflt(),
            }
        };
        let mut cs = erase_dups(cands);
        cs.sort_unstable();
        if self.sp_mode == SpMode::Deterministic {
            for c in cs {
                self.sp_cand1(off, age, &f_of, c);
            }
            return;
        }

        self.ensure_active_fp_csr();
        let sp_vec = self.spread.active_fp_csr.multiply_sources(&f_of, off);
        let off_ln = off.ln();
        for c in cs {
            if self.spread.spread_to.contains(&c) {
                self.sp_migrate(c, false);
            }
            let Some(&spr) = sp_vec.get(&c) else { continue };
            if spr <= 0.0 {
                continue;
            }
            let prev_base = self.lti_base.get(&c).copied().unwrap_or(0.0);
            let m = (spr.ln() - off_ln).max(0.0);
            let nb = if prev_base == ACT_LOW || prev_base == 0.0 { age } else { prev_base };
            let stored = if prev_base == 0.0 { ACT_LOW } else { prev_base };
            self.spread.spread_to.insert(c);
            self.spread.fake.insert(c, Fake { base: stored, spread: spr, value: m + nb });
        }
    }

    /// `calcSpread`.
    pub fn calc_spread(&mut self, cands: &[u64], pre: &dyn Fn(u64) -> Option<f64>, crawl: Option<&CueEl>) {
        self.sp_invalidate();
        if self.sp_mode == SpMode::MonteCarlo {
            self.mc_repair_dirty_nodes();
        } else if self.sp_mode == SpMode::PprMatrix {
            let stale_active: Vec<u64> = self
                .spread
                .in_wm
                .keys()
                .copied()
                .filter(|s| self.spread.traj.get(s).map(|rs| rs.iter().any(|r| !r.1)).unwrap_or(false))
                .collect();
            for s in stale_active {
                self.build_ppr_matrix_fingerprint(s);
                self.refresh_active_source_row(s);
            }
        }
        let adds = self.sp_adds();
        for &s in &adds {
            self.sp_fingerprint1(s);
        }
        self.sp_enter(&adds);
        self.sp_remove();
        let cands: Vec<u64> = match crawl {
            Some(cs) => {
                let feat: FxSet<u64> = self.rows_for(cs).iter().map(|e| e.lti).collect();
                self.spread.cur_by_recip.keys().copied().filter(|l| feat.contains(l)).collect()
            }
            None => cands.to_vec(),
        };
        self.sp_cands(&cands, pre);
    }

    /// `spreadPrep`.
    pub fn spread_prep(&mut self, els: &[CueEl], pre: &dyn Fn(u64) -> Option<f64>) {
        if !self.spreading {
            return;
        }
        let Some(cs) = self.cand_elem(els) else { return };
        let mut rows = self.rows_for(&cs);
        qsort(&mut rows, &|a: &&Edge, b: &&Edge| a.act > b.act || (a.act == b.act && a.row > b.row));
        rows.truncate(400);
        let ltis: Vec<u64> = rows.iter().map(|e| e.lti).collect();
        if ltis.len() >= 400 {
            self.calc_spread(&[], pre, Some(&cs));
        } else if ltis.len() >= 2 {
            self.calc_spread(&ltis, pre, None);
        }
    }

    /// `spSync`: working-memory hooks (`working-memory-contents-as-sources`).
    pub fn sp_sync(&mut self, now: &[(u64, u64)], lti_of: &dyn Fn(u64) -> u64) {
        let mut sp = std::mem::take(&mut self.spread);
        let old_links: FxMap<u64, u64> = sp.links.iter().copied().collect();
        let mut per_id: FxMap<u64, u64> = fx::map();
        for &(_, i) in &sp.snap {
            *per_id.entry(i).or_insert(0) += 1;
        }
        let mut id_keys: Vec<u64> = per_id.keys().copied().collect();
        id_keys.sort_unstable();
        for i in id_keys {
            let n = per_id[&i];
            let o = old_links.get(&i).copied().unwrap_or(0);
            let l = lti_of(i);
            if o != l {
                sp_count(&mut sp, o, -(n as i64));
                sp_count(&mut sp, l, n as i64);
            }
        }
        let mut now_s: Vec<(u64, u64)> = now.to_vec();
        now_s.sort_unstable_by_key(|a| a.0);
        let (mut added, mut removed) = (vec![], vec![]);
        let (mut i, mut j) = (0, 0);
        while i < now_s.len() || j < sp.snap.len() {
            if i == now_s.len() {
                removed.push(sp.snap[j]);
                j += 1;
            } else if j == sp.snap.len() {
                added.push(now_s[i]);
                i += 1;
            } else if now_s[i].0 == sp.snap[j].0 {
                i += 1;
                j += 1;
            } else if now_s[i].0 < sp.snap[j].0 {
                added.push(now_s[i]);
                i += 1;
            } else {
                removed.push(sp.snap[j]);
                j += 1;
            }
        }
        let ids: Vec<u64> = erase_dups(&now_s.iter().map(|x| x.1).collect::<Vec<_>>());
        let links: Vec<(u64, u64)> = ids.into_iter().map(|i| (i, lti_of(i))).collect();
        if added.is_empty() && removed.is_empty() {
            sp.links = links;
            self.spread = sp;
            return;
        }
        for (_, i) in &added {
            let l = lti_of(*i);
            if l != 0 {
                sp_count(&mut sp, l, 1);
            }
        }
        for (_, i) in &removed {
            let l = lti_of(*i);
            if l != 0 {
                sp_count(&mut sp, l, -1);
            }
        }
        sp.snap = now_s;
        sp.links = links;
        self.spread = sp;
    }
}

/// `spCount` — O(1) hash-indexed working-memory source reference counting.
pub fn sp_count(sp: &mut Spread, l: u64, delta: i64) {
    if l == 0 || delta == 0 {
        return;
    }
    let c = sp.in_wm.get(&l).copied().unwrap_or(0);
    if delta > 0 {
        let d = delta as u64;
        if c == 0 {
            sp.in_wm.insert(l, d);
            sp.adds.insert(l);
            sp.rems.remove(&l);
        } else {
            sp.in_wm.insert(l, c + d);
        }
    } else if c == 0 {
    } else if c <= (-delta) as u64 {
        sp.in_wm.remove(&l);
        if !sp.adds.remove(&l) {
            sp.rems.insert(l);
        }
    } else {
        sp.in_wm.insert(l, c - (-delta) as u64);
    }
}

// ---------------------------------------------------------------- command-line operations

impl SMemDB {
    /// `smemInit`: the empty store with the settings read from the file.
    pub fn init(cfg: &SMemConfig) -> SMemDB {
        SMemDB {
            activate_on_query: cfg.activate_on_query,
            frequency: cfg.frequency,
            base_level: cfg.base_level,
            base_decay: cfg.base_decay,
            base_update: cfg.base_update,
            base_threshes: cfg.base_threshes.clone(),
            base_offset: cfg.base_offset,
            base_inhibition: cfg.base_inhibition,
            thresh: cfg.thresh,
            activate_on_add: cfg.activate_on_add,
            spreading: cfg.spreading,
            sp_baseline: cfg.sp_baseline,
            sp_continue: cfg.sp_continue,
            sp_limit: cfg.sp_limit,
            sp_depth: cfg.sp_depth,
            sp_loop: cfg.sp_loop,
            sp_wma_source: cfg.sp_wma_source,
            sp_edge_upd: cfg.sp_edge_upd,
            sp_edge_factor: cfg.sp_edge_factor,
            sp_mode: cfg.sp_mode,
            sp_walks: cfg.sp_walks,
            ..SMemDB::default()
        }
    }

    /// `addClauses`: `smem --add` (including LTI/variable/alias hyperedge attributes).
    pub fn add_clauses(&mut self, cls: &[AddClause]) {
        let mut names: FxMap<String, u64> = fx::map();
        for cl in cls {
            let mut refs: Vec<&AddRef> = vec![&cl.id];
            for (p, a, v) in &cl.augs {
                refs.push(p);
                if let AddAttr::Ref(ar) = a {
                    refs.push(ar);
                }
                refs.push(v);
            }
            for r in refs {
                if let AddRef::Alias(a) = r {
                    if !self.alias_map.contains_key(a) {
                        let n = self.new_lti();
                        self.aliases.push((a.clone(), n));
                        self.alias_map.insert(a.clone(), n);
                    }
                }
            }
            let mut order: Vec<&AddRef> = Vec::new();
            for (_, a, v) in &cl.augs {
                if let AddAttr::Ref(ar) = a {
                    order.push(ar);
                }
                order.push(v);
            }
            order.push(&cl.id);
            for r in order {
                match r {
                    AddRef::Var(v) => {
                        if !names.contains_key(v) {
                            let n = self.new_lti();
                            names.insert(v.clone(), n);
                        }
                    }
                    AddRef::Lti(n) => self.ensure_lti(*n),
                    _ => {}
                }
            }
            let resolve_val = |db: &SMemDB, r: &AddRef| -> Option<LVal> {
                match r {
                    AddRef::Var(v) => names.get(v).map(|&id| LVal::Lti(id)),
                    AddRef::Lti(n) => Some(LVal::Lti(*n)),
                    AddRef::Alias(a) => db.alias_of(a).map(LVal::Lti),
                    AddRef::Const(c) => Some(LVal::Const(c.clone())),
                }
            };
            let resolve_attr = |db: &SMemDB, a: &AddAttr| -> Option<Sym> {
                match a {
                    AddAttr::Const(c) => Some(c.clone()),
                    AddAttr::Ref(r) => match resolve_val(db, r)? {
                        LVal::Lti(id) => Some(Sym::Id(id)),
                        LVal::Const(c) => Some(c),
                    },
                }
            };
            let parents = erase_dups(&cl.augs.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
            for par in parents {
                if let Some(LVal::Lti(n)) = resolve_val(self, &par) {
                    let augs: Vec<(Sym, LVal)> = cl
                        .augs
                        .iter()
                        .filter(|x| x.0 == par)
                        .filter_map(|(_, a, v)| Some((resolve_attr(self, a)?, resolve_val(self, v)?)))
                        .collect();
                    self.write(n, &augs, false, false);
                }
            }
        }
    }

    /// `cliLti`.
    pub fn cli_lti(&self, v: &CliVal) -> Option<u64> {
        match v {
            CliVal::Lti(n) => Some(*n),
            CliVal::Alias(a) => self.alias_of(a),
            _ => None,
        }
    }

    pub fn cli_attr_sym(&self, a: &CliAttr) -> Option<Option<Sym>> {
        match a {
            CliAttr::Const(c) => Some(Some(c.clone())),
            CliAttr::Any => Some(None),
            CliAttr::Lti(n) => self.has_lti(*n).then_some(Some(Sym::Id(*n))),
            CliAttr::Alias(s) => self.alias_of(s).filter(|&n| self.has_lti(n)).map(|n| Some(Sym::Id(n))),
        }
    }

    /// `cliRemove`: `smem --remove`.
    pub fn cli_remove(&mut self, r: &CliVal, attrs: &[(CliAttr, Vec<CliVal>)], agent_sym: &dyn Fn(&Sym) -> bool) {
        let Some(n) = self.cli_lti(r) else { return };
        if !self.has_lti(n) {
            return;
        }
        let mut ch: Vec<(Sym, LVal)> = if attrs.is_empty() { vec![] } else { self.expand(n) };
        let erase = |ch: &mut Vec<(Sym, LVal)>, x: (Sym, LVal)| {
            if let Some(i) = ch.iter().position(|y| *y == x) {
                ch.remove(i);
            }
        };
        for (a_raw, vs) in attrs {
            let Some(a_opt) = self.cli_attr_sym(a_raw) else { return };
            let Some(a) = a_opt else {
                if vs.is_empty() {
                    ch.clear();
                }
                continue;
            };
            if !matches!(a, Sym::Id(_)) && !agent_sym(&a) && !ch.iter().any(|x| x.0 == a) {
                return;
            }
            if vs.is_empty() {
                ch.retain(|x| x.0 != a);
            } else {
                for v in vs {
                    match v {
                        CliVal::Const(c) => erase(&mut ch, (a.clone(), LVal::Const(c.clone()))),
                        v => {
                            if let Some(m) = self.cli_lti(v) {
                                erase(&mut ch, (a.clone(), LVal::Lti(m)));
                            }
                        }
                    }
                }
            }
        }
        self.write(n, &ch, true, false);
    }

    /// `cliQuery`: `smem --query`.
    pub fn cli_query(&mut self, els: &[(CliAttr, CliVal, bool)]) {
        let bad_lti = els.iter().any(|(a, v, _)| {
            let bad_v = match v {
                CliVal::Lti(_) | CliVal::Alias(_) => !self.cli_lti(v).map(|m| self.has_lti(m)).unwrap_or(false),
                _ => false,
            };
            let bad_a = matches!(a, CliAttr::Lti(_) | CliAttr::Alias(_)) && self.cli_attr_sym(a).is_none();
            bad_v || bad_a
        });
        if bad_lti {
            return;
        }
        let el = |a: &CliAttr, v: &CliVal, pos: bool| -> Option<CueEl> {
            let ca = match self.cli_attr_sym(a)? {
                Some(sym) => {
                    if !self.has_sym(&sym) {
                        return None;
                    }
                    CueAttr::Exact(sym)
                }
                None => CueAttr::Any,
            };
            let kind = match v {
                CliVal::Any => CueKind::Any,
                CliVal::Const(c) => CueKind::Const(c.clone()),
                v => CueKind::Lti(self.cli_lti(v)?),
            };
            Some(CueEl {
                attr: ca,
                kind,
                pos,
                attr_var: None,
                val_var: None,
                attr_is_root: false,
                val_is_root: false,
            })
        };
        let pos_els: Vec<Option<CueEl>> = els
            .iter()
            .filter(|x| x.2)
            .map(|(a, v, _)| el(a, v, true).filter(|e| self.weight(e) > 0))
            .collect();
        if pos_els.is_empty() || pos_els.iter().any(|x| x.is_none()) {
            return;
        }
        let neg_els: Vec<CueEl> = els
            .iter()
            .filter(|x| !x.2)
            .filter_map(|(a, v, _)| {
                el(a, v, false).filter(|e| {
                    (match &e.kind {
                        CueKind::Const(c) => self.has_sym(c),
                        _ => true,
                    }) && self.weight(e) > 0
                })
            })
            .collect();
        let mut all: Vec<CueEl> = pos_els.into_iter().flatten().collect();
        all.extend(neg_els);
        self.naive_update(&all);
    }

    /// `clearStore`.
    pub fn clear_store(&mut self) {
        self.edges.clear();
        self.next_row_id = 1;
        self.ltis.clear();
        self.counter = 0;
        self.clock = 1;
        self.syms.clear();
        self.lti_act.clear();
        self.accesses.clear();
        self.aliases.clear();
        self.alias_map.clear();
        self.acc_times.clear();
        self.history.clear();
        self.prohib.clear();
        self.prohib_rows.clear();
        self.lti_base.clear();
        let mut s = Spread::default();
        s.csr.dirty = true;
        s.active_fp_csr.dirty = true;
        self.spread = s;
        self.idx = SMemIndex::default();
    }

    /// `runOp`.
    pub fn run_op(&mut self, agent_sym: &dyn Fn(&Sym) -> bool, op: &SMemOp) {
        match op {
            SMemOp::Add(cls) => self.add_clauses(cls),
            SMemOp::Remove(r, attrs) => self.cli_remove(r, attrs, agent_sym),
            SMemOp::Query(els) => self.cli_query(els),
            SMemOp::Clear => self.clear_store(),
            SMemOp::Backup(_) | SMemOp::Init => {}
        }
    }

    /// `reopen`: the store a new agent finds in a file database with `append` on.
    pub fn reopen(stored: &SMemDB, fresh: &SMemDB) -> SMemDB {
        let m = stored.ltis.iter().copied().fold(0, u64::max);
        let mut out = SMemDB {
            edges: stored.edges.clone(),
            next_row_id: stored.next_row_id,
            ltis: stored.ltis.clone(),
            counter: if m > 1 { m } else { 0 },
            clock: stored.clock,
            syms: stored.syms.clone(),
            lti_act: stored.lti_act.clone(),
            accesses: stored.accesses.clone(),
            aliases: stored.aliases.clone(),
            alias_map: stored.alias_map.clone(),
            acc_times: stored.acc_times.clone(),
            history: stored.history.clone(),
            prohib: stored.prohib.clone(),
            prohib_rows: stored.prohib_rows.clone(),
            lti_base: stored.lti_base.clone(),
            thresh: stored.thresh,
            frequency: stored.frequency,
            base_level: stored.base_level,
            spread: Spread {
                traj: stored.spread.traj.clone(),
                like: stored.spread.like.clone(),
                traj_num: stored.spread.traj_num.clone(),
                invalid: stored.spread.invalid.clone(),
                mc_walks: stored.spread.mc_walks.clone(),
                mc_node_walkers: stored.spread.mc_node_walkers.clone(),
                mc_dirty_nodes: stored.spread.mc_dirty_nodes.clone(),
                mc_gen: stored.spread.mc_gen,
                ..Spread::default()
            },
            ..fresh.clone()
        };
        out.rebuild_index();
        out
    }
}
