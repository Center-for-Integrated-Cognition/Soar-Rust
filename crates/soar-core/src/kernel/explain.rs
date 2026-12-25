//! The explainer's records (Soar 9.6.6's `explanation_memory/*`): while the chunker learns a
//! rule that is being recorded, the instantiations it backtraced through are kept with their
//! conditions, actions and identities, for the `explain` command. The chunker's statistics
//! (`chunk stats`) are counted here too, recorded or not.
//!
//! Records hold text and numbers only, so they outlive the working-memory elements, symbols
//! and rules they describe. With the explainer off nothing is recorded: a learned rule costs
//! one test of `Explain::any_enabled`, and the counters.

use super::chunk::{ECond, EField, ERhs, ETest, Rf, LIT, TT};
use super::core::*;
use super::fx::FxMap;
use super::list::NIL;
use super::sym::Sym;
use std::collections::BTreeMap;

/// `Explanation_Memory::stats`.
#[derive(Clone, Debug, Default)]
pub struct EbcStats {
    pub duplicates: u64,
    pub no_grounds: u64,
    pub max_chunks: u64,
    pub max_dupes: u64,
    pub tested_local_negation: u64,
    pub tested_quiescence: u64,
    pub tested_ltm: u64,
    pub tested_local_negation_just: u64,
    pub tested_ltm_just: u64,
    pub merged_conditions: u64,
    pub merged_disjunctions: u64,
    pub backtraced: u64,
    pub constraints_attached: u64,
    pub constraints_collected: u64,
    pub repaired: u64,
    pub identities_created: u64,
    pub identities_joined: u64,
    pub identities_literalized: u64,
    pub identities_participated: u64,
    pub propagations: u64,
    pub propagations_blocked: u64,
    pub operational_constraints: u64,
}

/// One learned rule's statistics (`chunk_stats`).
#[derive(Clone, Debug, Default)]
pub struct RuleStats {
    pub backtraced: u64,
    pub duplicates: u64,
    pub tested_local_negation: bool,
    pub tested_quiescence: bool,
    pub tested_ltm: bool,
    pub merged_conditions: u64,
    pub merged_disjunctions: u64,
    pub constraints_attached: u64,
    pub constraints_collected: u64,
    pub identities_created: u64,
    pub identities_joined: u64,
    pub identities_literalized: u64,
    pub identities_participated: u64,
    pub operational_constraints: u64,
    pub repaired: bool,
}

/// `IDSet_Mapping_Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapTy {
    Join,
    Singleton,
    LhsLiteral,
    RhsLiteral,
    FunctionArg,
    FunctionCompare,
    ConstantMatch,
}

/// `identity_mapping`: `to` 0 is a literalization.
#[derive(Clone, Debug)]
pub struct Mapping {
    pub from: u64,
    pub to: u64,
    pub ty: MapTy,
}

/// One test of a recorded condition: its text, and the identity shown for it (`id`; `own` is
/// the test's identity before it was joined, when that is another one).
#[derive(Clone, Debug)]
pub struct TPart {
    pub ty: TT,
    pub text: String,
    pub id: u64,
    pub own: u64,
}

/// A field's tests in Soar's conjunct order.
#[derive(Clone, Debug, Default)]
pub struct TestRec {
    pub goal: bool,
    pub parts: Vec<TPart>,
}

/// `test_type_to_string`.
pub fn tt_str(t: TT) -> &'static str {
    match t {
        TT::Eq => "",
        TT::Ne => "<>",
        TT::Lt => "<",
        TT::Gt => ">",
        TT::Le => "<=",
        TT::Ge => ">=",
        TT::Same => "<=>",
        TT::CMatch => "$$",
        TT::Disj => "<< >>",
        TT::Lti(true) => "@+",
        TT::Lti(false) => "@-",
        TT::LtiRel(true) => "@",
        TT::LtiRel(false) => "!@",
    }
}

impl TestRec {
    fn join(mut v: Vec<String>) -> String {
        if v.len() == 1 {
            v.pop().unwrap()
        } else {
            format!("{{ {} }}", v.join(" "))
        }
    }
    /// `%t`.
    pub fn text(&self, with_goal: bool) -> String {
        let mut v: Vec<String> = vec![];
        if with_goal && self.goal {
            v.push("state".into());
        }
        if let (true, [a, b]) = (v.is_empty(), &self.parts[..]) {
            // (`{ x $$ x }` prints as `$ x`)
            let (e, m) = if a.ty == TT::Eq { (a, b) } else { (b, a) };
            if e.ty == TT::Eq && m.ty == TT::CMatch && m.text.strip_prefix("$$ ") == Some(e.text.as_str()) {
                return format!("$ {}", e.text);
            }
        }
        v.extend(self.parts.iter().map(|p| p.text.clone()));
        TestRec::join(v)
    }
    /// `%g`: identities for the tests that have one.
    pub fn ids(&self) -> String {
        let one = self.parts.len() + self.goal as usize == 1;
        let mut v: Vec<String> = vec![];
        if self.goal {
            v.push("state".into());
        }
        for p in &self.parts {
            v.push(if p.id == LIT {
                p.text.clone()
            } else if p.ty == TT::Eq {
                format!("[{}]", p.id)
            } else if one {
                format!("{}[{}]", tt_str(p.ty), p.id)
            } else {
                format!("{} [{}]", tt_str(p.ty), p.id)
            });
        }
        TestRec::join(v)
    }
}

/// `condition_record`.
#[derive(Clone, Debug)]
pub struct CondRec {
    pub id: u64,
    /// 0 positive, 1 negative, 2 a member of a conjunctive negation.
    pub kind: u8,
    /// The instantiation's condition it belongs to (the members of one negation share it).
    pub group: usize,
    pub f: [TestRec; 3],
    pub acc: bool,
    /// `wme_level_at_firing`.
    pub level: i32,
    /// `parent_instantiation`: the record of the instantiation that made what it tested.
    pub parent: Option<u64>,
    /// The action of `parent` that made it.
    pub parent_action: Option<u64>,
    /// `my_instantiation` (a learned rule's condition: the instantiation it came from).
    pub mine: Option<u64>,
    pub path: Option<Vec<u64>>,
}

/// `action_record`: the preference an action made.
#[derive(Clone, Debug)]
pub struct ActRec {
    pub id: u64,
    pref: u32,
    pub ty: u8,
    /// Its id, attribute, value and referent.
    pub sym: [Option<String>; 4],
    pub inst: [u64; 4],
    pub own: [u64; 4],
    pub funcs: [Option<ERhsRec>; 4],
}

/// A right-hand-side function's value with its identities, as text: with every symbol, and
/// with only the ones that have an identity.
#[derive(Clone, Debug)]
pub struct ERhsRec {
    pub all: String,
    pub only_ids: String,
}

/// `instantiation_record`.
#[derive(Clone, Debug)]
pub struct InstRec {
    pub i_id: u64,
    pub name: String,
    /// The rule: its index and creation order (a justification's slot is used again).
    pub prod: Option<(u32, u64)>,
    pub level: i32,
    pub conds: Vec<CondRec>,
    pub acts: Vec<ActRec>,
    /// `path_to_base`.
    pub path: Option<Vec<u64>>,
    /// `explain_tc_num`: the backtrace that last updated it.
    tc: u64,
}

/// `chunk_record`.
#[derive(Clone, Debug, Default)]
pub struct ChunkRec {
    pub id: u64,
    pub name: String,
    pub chunk: bool,
    pub time: u64,
    pub inst: u64,
    pub base: u64,
    pub results: Vec<u64>,
    pub backtraced: Vec<u64>,
    pub stats: RuleStats,
    /// `identities_in_chunk`, with the variable each became (`idset_to_var_map`).
    pub identities: BTreeMap<u64, String>,
    /// `instantiation_mappings`.
    pub maps: BTreeMap<u64, Vec<Mapping>>,
    /// Instantiations backtraced and results' instantiations, while it is recorded.
    bt: Vec<u32>,
    res: Vec<u32>,
}

/// `Explanation_Memory`.
#[derive(Clone, Debug)]
pub struct Explain {
    pub all: bool,
    pub justifications: bool,
    pub only_chunk_ids: bool,
    /// Rules whose chunks are recorded (`explain record`).
    pub num_watched: i64,
    /// `print_explanation_trace`.
    pub explanation_trace: bool,
    pub last_printed: u64,
    pub discussed: Option<String>,
    /// How often another rule replaced `discussed` (`visualize` then colors identities anew).
    pub changed: u64,
    pub stats: EbcStats,
    pub chunks: BTreeMap<u64, ChunkRec>,
    pub by_name: std::collections::HashMap<String, u64>,
    pub insts: FxMap<u64, InstRec>,
    chunk_id_count: u64,
    cond_id_count: u64,
    act_id_count: u64,
    rec: Option<Box<ChunkRec>>,
    /// Identities made in each live goal while the explainer is on.
    goal_ids: FxMap<Sym, u64>,
    /// `preferences_cached`: preferences freed before their instantiation, newest last.
    pub cached: FxMap<u32, Vec<Pref>>,
}

impl Default for Explain {
    fn default() -> Self {
        Explain {
            all: false,
            justifications: false,
            only_chunk_ids: true,
            num_watched: 0,
            explanation_trace: true,
            last_printed: 0,
            discussed: None,
            changed: 0,
            stats: Default::default(),
            chunks: Default::default(),
            by_name: Default::default(),
            insts: Default::default(),
            chunk_id_count: 1,
            cond_id_count: 0,
            act_id_count: 0,
            rec: None,
            goal_ids: Default::default(),
            cached: Default::default(),
        }
    }
}

/// Count a statistic for every rule and for the one being recorded.
macro_rules! count {
    ($name:ident, $f:ident) => {
        #[inline]
        pub fn $name(&mut self, n: u64) {
            self.stats.$f += n;
            if let Some(r) = self.rec.as_mut() {
                r.stats.$f += n;
            }
        }
    };
}

impl Explain {
    #[inline]
    pub fn any_enabled(&self) -> bool {
        self.all || self.num_watched > 0
    }
    #[inline]
    pub fn recording(&self) -> bool {
        self.rec.is_some()
    }
    count!(n_merged_conditions, merged_conditions);
    count!(n_merged_disjunctions, merged_disjunctions);
    count!(n_constraints_attached, constraints_attached);
    count!(n_constraints_collected, constraints_collected);
    count!(n_identities_joined, identities_joined);
    count!(n_operational_constraints, operational_constraints);

    /// `re_init` (init-soar): the settings and the watched rules stay.
    pub fn reinit(&mut self) {
        *self = Explain {
            all: self.all,
            justifications: self.justifications,
            only_chunk_ids: self.only_chunk_ids,
            num_watched: self.num_watched,
            explanation_trace: self.explanation_trace,
            last_printed: self.last_printed,
            ..Default::default()
        };
    }

    /// An identity was made in a goal (`increment_stat_identities_created`, `add_identity`).
    #[inline]
    pub fn new_identity(&mut self, goal: Sym) {
        self.stats.identities_created += 1;
        if self.any_enabled() {
            *self.goal_ids.entry(goal).or_insert(0) += 1;
        }
    }

    /// `clear_identity_sets_for_goal`.
    pub fn goal_removed(&mut self, goal: Sym) {
        if !self.goal_ids.is_empty() {
            self.goal_ids.remove(&goal);
        }
    }

    /// `add_chunk_record`.
    pub fn start(&mut self, watched: bool) {
        self.rec = None;
        if self.all || watched {
            self.rec = Some(Box::new(ChunkRec { id: self.chunk_id_count, ..Default::default() }));
            self.chunk_id_count += 1;
        }
    }

    /// `cancel_chunk_record`, `end_chunk_record`.
    pub fn stop(&mut self) {
        self.rec = None;
    }

    /// `add_bt_instantiation`.
    #[inline]
    pub fn backtraced(&mut self, inst: u32) {
        self.stats.backtraced += 1;
        if let Some(r) = self.rec.as_mut() {
            r.stats.backtraced += 1;
            r.bt.push(inst);
        }
    }

    pub fn repaired(&mut self) {
        self.stats.repaired += 1;
        if let Some(r) = self.rec.as_mut() {
            r.stats.repaired = true;
        }
    }

    /// The correctness flags of a rule about to be learned.
    pub fn tested(&mut self, chunk: bool, local_negation: bool, ltm: bool, quiescence: bool) {
        let s = &mut self.stats;
        let neg = if chunk { &mut s.tested_local_negation } else { &mut s.tested_local_negation_just };
        *neg += local_negation as u64;
        let l = if chunk { &mut s.tested_ltm } else { &mut s.tested_ltm_just };
        *l += ltm as u64;
        s.tested_quiescence += quiescence as u64;
        if let Some(r) = self.rec.as_mut() {
            r.stats.tested_local_negation = local_negation;
            r.stats.tested_ltm = ltm;
            r.stats.tested_quiescence = quiescence;
        }
    }

    /// `increment_stat_duplicates`.
    pub fn duplicate(&mut self, of: &str) {
        self.stats.duplicates += 1;
        if self.rec.is_some() {
            if let Some(c) = self.by_name.get(of).and_then(|i| self.chunks.get_mut(i)) {
                c.stats.duplicates += 1;
            }
        }
    }

    /// `add_result_instantiations`.
    pub fn result_inst(&mut self, inst: u32) {
        if let Some(r) = self.rec.as_mut() {
            if !r.res.contains(&inst) {
                r.res.push(inst);
            }
        }
    }

    /// `add_identity_mapping` (only called while recording).
    pub fn map(&mut self, i_id: u64, ty: MapTy, from: u64, to: u64) {
        let Some(r) = self.rec.as_mut() else { return };
        r.maps.entry(i_id).or_default().push(Mapping { from, to, ty });
        if !matches!(ty, MapTy::Join | MapTy::Singleton) {
            self.stats.identities_literalized += 1;
            r.stats.identities_literalized += 1;
        }
    }

    /// A recorded rule's or instantiation's name stays a symbol in use.
    pub fn name_in_use(&self, n: &str) -> bool {
        !self.chunks.is_empty() && (self.by_name.contains_key(n) || self.insts.values().any(|i| i.name == n))
    }

    /// `discuss_chunk`: make a recorded rule the one the other sub-commands are about.
    pub fn discuss(&mut self, name: &str) {
        if self.discussed.as_deref() != Some(name) {
            self.changed += self.discussed.is_some() as u64;
            if let Some(old) = self.discussed.as_ref().and_then(|n| self.by_name.get(n)) {
                // `clear_chunk_from_instantiations`
                for i in &self.chunks[old].backtraced {
                    if let Some(p) = self.insts.get_mut(i).and_then(|r| r.path.as_mut()) {
                        p.clear();
                    }
                }
            }
            self.discussed = Some(name.to_string());
            self.dependency_paths();
        }
        self.last_printed = 0;
    }

    pub fn discussed_rec(&self) -> Option<&ChunkRec> {
        self.discussed.as_ref().and_then(|n| self.by_name.get(n)).and_then(|i| self.chunks.get(i))
    }

    /// `generate_dependency_paths`.
    fn dependency_paths(&mut self) {
        let Some(c) = self.discussed_rec() else { return };
        let (ci, mut from) = (c.inst, vec![c.base]);
        from.extend(c.results.iter().copied());
        from.push(ci);
        for i in from {
            self.identity_paths(i);
        }
        let paths: Vec<Option<Vec<u64>>> = match self.insts.get(&ci) {
            Some(r) => r.conds.iter().map(|c| c.mine.and_then(|m| self.insts.get(&m)).and_then(|m| m.path.clone())).collect(),
            None => return,
        };
        for (c, p) in self.insts.get_mut(&ci).unwrap().conds.iter_mut().zip(paths) {
            if p.is_some() {
                c.path = p;
            }
        }
    }

    /// `create_identity_paths`, from an empty path (depth first, with a stack of its own).
    fn identity_paths(&mut self, start: u64) {
        let mut work: Vec<(u64, Vec<u64>)> = vec![(start, vec![])];
        while let Some((i, path)) = work.pop() {
            let Some(r) = self.insts.get_mut(&i) else { continue };
            // (a path that was cleared counts as the shortest there is, as in 9.6.6)
            if r.path.as_ref().is_some_and(|p| p.len() <= path.len()) {
                continue;
            }
            let mut np = path;
            np.push(i);
            r.path = Some(np.clone());
            let (lvl, r) = (r.level, &self.insts[&i]);
            // (reversed: the first condition's parent is followed first)
            for c in r.conds.iter().rev() {
                if let Some(p) = c.parent {
                    if self.insts.get(&p).is_some_and(|x| x.level == lvl) {
                        work.push((p, np.clone()));
                    }
                }
            }
        }
    }
}

/// `simplify_identity_in_test`: the identity shown for a test.
fn shown_id(k: &Kernel, t: &ETest, chunk: bool) -> (u64, u64) {
    if matches!(t.ty, TT::Disj | TT::Lti(_)) {
        return (LIT, LIT);
    }
    if chunk {
        return (t.cinst, LIT);
    }
    if t.ident != NIL {
        let (j, own) = k.identity_ids(t.ident);
        return (j, if own != j { own } else { LIT });
    }
    (t.inst, LIT)
}

impl Kernel {
    fn rf_text(&self, r: &Rf) -> String {
        match r {
            Rf::S(s) => self.sym_str(*s),
            Rf::V(v) => format!("<{}>", v),
            Rf::None => "#".into(),
        }
    }

    fn xp_test(&self, f: &EField, goal: bool, chunk: bool) -> TestRec {
        let part = |t: &ETest| {
            let text = match t.ty {
                TT::Eq => self.rf_text(&t.r),
                TT::Disj => format!("<< {} >>", t.disj.iter().map(|s| self.sym_str(*s)).collect::<Vec<_>>().join(" ")),
                TT::Lti(_) => tt_str(t.ty).to_string(),
                _ => format!("{} {}", tt_str(t.ty), self.rf_text(&t.r)),
            };
            let (id, own) = shown_id(self, t, chunk);
            TPart { ty: t.ty, text, id, own }
        };
        // (Soar's conjunct list has the last test added first)
        TestRec { goal, parts: f.iter().rev().map(part).collect() }
    }

    fn xp_conds(&mut self, out: &mut Vec<CondRec>, c: &ECond, goal: bool, chunk: bool, level: i32, trace: u32, mine: Option<u64>, neg: bool) {
        if c.kind == 2 {
            for x in &c.ncc {
                self.xp_conds(out, x, false, chunk, 0, NIL, mine, true);
            }
            return;
        }
        self.explain.cond_id_count += 1;
        let level = if level != 0 {
            level
        } else {
            match c.f[0].iter().find(|t| t.ty == TT::Eq).map(|t| &t.r) {
                Some(Rf::S(s)) if self.is_id(*s) => self.level(*s),
                _ => 0,
            }
        };
        let (parent, parent_action) = self.xp_parent(trace);
        out.push(CondRec {
            id: self.explain.cond_id_count,
            kind: if neg { 2 } else { c.kind },
            group: 0,
            f: [self.xp_test(&c.f[0], goal, chunk), self.xp_test(&c.f[1], false, chunk), self.xp_test(&c.f[2], false, chunk)],
            acc: c.acc,
            level,
            parent,
            parent_action: if chunk { None } else { parent_action },
            mine,
            path: None,
        });
    }

    /// The recorded instantiation that made a preference, and its action.
    fn xp_parent(&self, trace: u32) -> (Option<u64>, Option<u64>) {
        if trace == NIL {
            return (None, None);
        }
        let i = self.prefs.get(trace).inst;
        if i == NIL {
            return (None, None);
        }
        let id = self.insts.get(i).i_id;
        match self.explain.insts.get(&id) {
            Some(r) => (Some(id), r.acts.iter().find(|a| a.pref == trace).map(|a| a.id)),
            None => (None, None),
        }
    }

    /// A negated condition as the backtracing trace prints it.
    pub(super) fn neg_text_ec(&self, c: &ECond) -> super::bttrace::NegText {
        use super::bttrace::{join_tests, NegText};
        if c.kind == 2 {
            return NegText::Ncc(super::bttrace::place_negations(c.ncc.iter().map(|x| self.neg_text_ec(x)).collect()));
        }
        let f = |k: usize| join_tests(self.xp_test(&c.f[k], false, false).parts.into_iter().map(|p| p.text).collect());
        NegText::Pat(c.kind == 1, [f(0), f(1), f(2)], c.acc)
    }

    /// `simplify_identity_in_rhs_value` and `rhs_value_to_string` (identities, not symbols).
    fn xp_rhs(&self, v: &ERhs, chunk: bool) -> ERhsRec {
        match v {
            ERhs::Call(f, a) => {
                let xs: Vec<ERhsRec> = a.iter().map(|x| self.xp_rhs(x, chunk)).collect();
                let name = if f == "+" || f == "-" { f.clone() } else { crate::sym::Sym::Str(f.as_str().into()).to_soar() };
                let mk = |g: &dyn Fn(&ERhsRec) -> &str| {
                    let mut s = format!("({}", name);
                    for x in &xs {
                        s.push(' ');
                        s.push_str(g(x));
                    }
                    s.push(')');
                    s
                };
                ERhsRec { all: mk(&|x| &x.all), only_ids: mk(&|x| &x.only_ids) }
            }
            ERhs::S { r, inst, cv, ident, .. } => {
                let (mut id, mut own) = (LIT, LIT);
                if *ident != NIL {
                    let (j, o) = self.identity_ids(*ident);
                    id = if j != LIT { j } else { *inst };
                    if !chunk && o != id {
                        own = o;
                    }
                }
                if id == LIT && own == LIT {
                    return ERhsRec { all: self.rf_text(r), only_ids: String::new() };
                }
                let t = if own != LIT { format!("[{}->v{}c{}]", own, id, cv) } else { format!("[v{}c{}]", id, cv) };
                ERhsRec { all: t.clone(), only_ids: t }
            }
        }
    }

    /// `add_result`: an action's record, with `simplify_identity_in_preference`.
    fn xp_act(&mut self, pref: u32, x: &Pref, chunk: bool) -> ActRec {
        self.explain.act_id_count += 1;
        let binary = pref_is_binary(x.ty);
        let mut a = ActRec {
            id: self.explain.act_id_count,
            pref,
            ty: x.ty,
            sym: [Some(self.sym_str(x.id)), Some(self.sym_str(x.attr)), Some(self.sym_str(x.value)), binary.then(|| self.sym_str(x.referent))],
            inst: [LIT; 4],
            own: [LIT; 4],
            funcs: Default::default(),
        };
        let Some(e) = x.ebc.as_deref() else { return a };
        for f in 0..4 {
            let (mut i, mut c) = (e.inst[f], e.cinst[f]);
            if f < 3 || binary {
                if e.ident[f] != NIL {
                    let (j, own) = self.identity_ids(e.ident[f]);
                    if f == 3 {
                        i = j;
                        if !chunk && own != j {
                            c = own;
                        }
                    } else if chunk {
                        i = c;
                        c = LIT;
                    } else {
                        i = j;
                        c = if own != j { own } else { LIT };
                    }
                } else if c != LIT {
                    let t = i;
                    i = c;
                    c = if chunk || t == i { LIT } else { t };
                }
            }
            a.inst[f] = i;
            a.own[f] = c;
            a.funcs[f] = e.funcs[f].as_ref().map(|v| self.xp_rhs(v, chunk));
        }
        a
    }

    /// `add_instantiation`: false when it was recorded before (then only its links change).
    fn xp_add_inst(&mut self, inst: u32, chunk: bool) -> bool {
        let id = self.insts.get(inst).i_id;
        let tc = self.ebc.backtrace_number;
        if let Some(r) = self.explain.insts.get_mut(&id) {
            r.tc = tc;
            return false;
        }
        let mut acts = vec![];
        // (recorded from the last action to the first, and numbered so)
        for p in self.inst_prefs(inst) {
            let x = self.prefs.get(p).clone();
            acts.push(self.xp_act(p, &x, chunk));
        }
        for p in self.explain.cached.get(&inst).cloned().unwrap_or_default().iter().rev() {
            acts.push(self.xp_act(NIL, p, chunk));
        }
        acts.reverse();
        let x = self.insts.get(inst);
        let (prod, level) = (x.prod, x.match_goal_level);
        let r = InstRec {
            i_id: id,
            name: self.inst_name(inst),
            prod: (prod != NIL).then(|| (prod, self.prods[prod as usize].seq)),
            level,
            conds: vec![],
            acts,
            path: None,
            tc,
        };
        self.explain.insts.insert(id, r);
        true
    }

    /// Mark the conditions of a learned rule's instantiation that test a state (`(state <s>
    /// ...)`): from the rule, or as `add_goal_or_impasse_tests` marks a justification's. (The
    /// instantiation of a rule that fired does not keep those tests.)
    pub fn explain_goal_tests(&mut self, inst: u32, lhs: &[ECond]) {
        let eq = |c: &ECond, f: usize| c.f[f].iter().find(|t| t.ty == TT::Eq).map(|t| t.r.clone());
        let p = &self.prods[self.insts.get(inst).prod as usize];
        let goals: Vec<bool> = if p.ty == ProdType::Justification {
            let mut seen: Vec<Sym> = vec![];
            lhs.iter()
                .map(|c| match eq(c, 0) {
                    Some(Rf::S(s)) if c.kind == 0 && self.is_id(s) && self.isa_goal(s) && !seen.contains(&s) => {
                        seen.push(s);
                        true
                    }
                    _ => false,
                })
                .collect()
        } else {
            // (`remove_isa_state_tests_for_non_roots`: not a state another condition leads to)
            let vals: Vec<_> = lhs.iter().filter(|c| c.kind == 0).map(|c| eq(c, 2)).collect();
            let rcs = p.rcs.get_cached(&self.rc_cache);
            rcs.iter().zip(lhs).map(|(r, c)| matches!(r, super::rete::RC::Pos(q) if q.goal) && !vals.contains(&eq(c, 0))).collect()
        };
        for (c, g) in self.insts.get_mut(inst).ec.make_mut().iter_mut().zip(goals) {
            c.goal = g;
        }
    }

    /// `record_instantiation_contents`; `mine`: for a learned rule's, the
    /// instantiation each condition came from.
    fn xp_fill_inst(&mut self, inst: u32, mine: Option<&[Option<u64>]>) {
        let chunk = mine.is_some();
        let x = self.insts.get(inst);
        let id = x.i_id;
        let conds = x.conds.clone();
        let mut ec = x.ec.to_vec();
        if ec.is_empty() {
            // (it fired while learning was off: its working-memory elements only)
            for c in &conds {
                let mut e = ECond { kind: c.kind, acc: c.acc, ..Default::default() };
                for (k, s) in [c.id, c.attr, c.val].into_iter().enumerate() {
                    e.f[k].push(ETest::new(TT::Eq, if s != NIL { Rf::S(s) } else { Rf::None }, LIT));
                }
                ec.push(e);
            }
        }
        let mut out = vec![];
        for (k, c) in ec.iter().enumerate() {
            let (level, trace) = conds.get(k).map(|c| (c.level, c.trace)).unwrap_or((0, NIL));
            let m = match mine {
                // (the members of a conjunctive negation count as the learned rule's own)
                Some(_) if c.kind == 2 => Some(id),
                Some(m) => m.get(k).copied().flatten().filter(|i| self.explain.insts.contains_key(i)),
                None => Some(id),
            };
            let n = out.len();
            self.xp_conds(&mut out, c, c.goal, chunk, level, trace, m, false);
            out[n..].iter_mut().for_each(|r| r.group = k);
        }
        if let Some(r) = self.explain.insts.get_mut(&id) {
            r.conds = out;
        }
    }

    /// `update_instantiation_contents`: an instantiation another rule's record has already.
    fn xp_update_inst(&mut self, inst: u32) {
        let x = self.insts.get(inst);
        let id = x.i_id;
        let traces: Vec<u32> = x.conds.iter().map(|c| c.trace).collect();
        let links: Vec<_> = traces.into_iter().map(|t| self.xp_parent(t)).collect();
        if let Some(r) = self.explain.insts.get_mut(&id) {
            // (9.6.6 walks the recorded conditions, where a conjunctive negation is one for
            // each member, beside the instantiation's)
            for (c, (p, a)) in r.conds.iter_mut().zip(links) {
                c.parent = p;
                c.parent_action = a;
                c.path = None;
            }
        }
    }

    /// `record_chunk_contents`: the learned rule `name` with its instantiation `ci`, built
    /// from `lhs`; `mine` has the instantiation each of its conditions came from.
    pub fn explain_record(&mut self, name: &str, chunk: bool, lhs: &[ECond], ci: u32, base: u32, mine: &[Option<u64>]) {
        let Some(mut rec) = self.explain.rec.take() else { return };
        rec.name = name.to_string();
        rec.chunk = chunk;
        rec.time = self.d_cycle_count;
        rec.inst = self.insts.get(ci).i_id;
        rec.base = self.insts.get(base).i_id;
        let bt = self.ebc.backtrace_number;
        // records first (their actions), then conditions, which refer to them
        self.xp_add_inst(ci, true);
        let mut insts = std::mem::take(&mut rec.bt);
        // (Soar keeps them in address order: here in the order they fired)
        insts.sort_by_key(|&i| self.insts.get(i).i_id);
        let new: Vec<bool> = insts
            .iter()
            .map(|&i| {
                let id = self.insts.get(i).i_id;
                debug_assert!(self.explain.insts.get(&id).is_none_or(|r| r.tc <= bt));
                self.xp_add_inst(i, false)
            })
            .collect();
        for (&i, n) in insts.iter().zip(new) {
            if n {
                self.xp_fill_inst(i, None);
            } else {
                self.xp_update_inst(i);
            }
            rec.backtraced.push(self.insts.get(i).i_id);
        }
        let mut res: Vec<u64> = std::mem::take(&mut rec.res).into_iter().map(|i| self.insts.get(i).i_id).collect();
        res.sort_unstable();
        rec.results = res;
        self.xp_fill_inst(ci, Some(mine));
        // `analyze_chunk_identities`
        fn walk(k: &Kernel, lhs: &[ECond], out: &mut BTreeMap<u64, String>) {
            for c in lhs {
                if c.kind == 2 {
                    walk(k, &c.ncc, out);
                    continue;
                }
                for f in &c.f {
                    if let Some(t) = f.iter().find(|t| t.ty == TT::Eq) {
                        if t.inst != LIT {
                            out.entry(t.inst).or_insert_with(|| k.rf_text(&t.r));
                        }
                    }
                }
            }
        }
        walk(self, lhs, &mut rec.identities);
        let n = rec.identities.len() as u64;
        self.explain.stats.identities_participated += n;
        rec.stats.identities_participated += n;
        rec.stats.identities_created = self.explain.goal_ids.get(&self.insts.get(base).match_goal).copied().unwrap_or(0);
        self.explain.by_name.insert(rec.name.clone(), rec.id);
        self.explain.chunks.insert(rec.id, (*rec).clone());
        // (still the current record until the chunker cleans up)
        self.explain.rec = Some(rec);
    }

    /// `cache_preference_if_necessary`: a preference about to be freed stays with its
    /// instantiation while the explainer is on.
    pub fn explain_cache_pref(&mut self, p: u32) {
        let x = self.prefs.get(p);
        if x.inst != NIL && self.insts.get(x.inst).match_goal_level != TOP_GOAL_LEVEL {
            let (i, c) = (x.inst, x.clone());
            self.explain.cached.entry(i).or_default().push(c);
        }
    }

    /// A recorded instantiation's rule, if it is still in the Rete (`get_production`).
    pub fn explain_prod(&self, r: &InstRec) -> Option<u32> {
        let (i, seq) = r.prod?;
        let p = self.prods.get(i as usize)?;
        (!p.excised && p.p_node != NIL && p.seq == seq && p.name == r.name).then_some(i)
    }
}
