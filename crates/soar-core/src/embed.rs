//! The embedding interface: an agent driven from a host program as Soar 9.6.6's SML client
//! drives one (`sml::Kernel`, `sml::Agent`, `sml::Identifier`, `sml::WMElement`).
//!
//! Input follows `AgentSML`: the client's changes are buffered and made at the next input
//! phase, in the order the client made them (`InputListener::ProcessPendingInput`); a new
//! identifier is named with the upper-cased first letter of its attribute (`I` if that is not
//! a letter: `AgentSML::AddIdInputWME`); an update is a removal and an addition with a new
//! timetag (`WorkingMemory::UpdateString` with blink-if-no-change on). Output follows the
//! client's change tracking: the output link's elements are read after each output phase, and
//! the commands are the identifiers just added on the output link since the changes were last
//! cleared (cleared after each apply phase by default: `SetOutputLinkChangeTracking`).
//! Events: print text, and the update event after every output phase
//! (`smlEVENT_AFTER_ALL_OUTPUT_PHASES`).

use crate::agent::{INPUT_LINK, OUTPUT_LINK};
use crate::cli::Agent as Cli;
use crate::sym::{Sym, Wme};
use std::collections::{HashMap, HashSet};


/// An identifier as the client knows it: one in the kernel, or one the client made that the
/// next input phase will make.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cid {
    K(u64),
    New(u64),
}

/// A value the client gives an element.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Str(String),
    Int(i64),
    Float(f64),
    /// An identifier: a new one (made with the element) or a shared one.
    Id(Cid),
}

#[derive(Clone, Debug)]
pub enum Op {
    Add { h: u64, id: Cid, attr: String, val: Val },
    Remove { h: u64 },
}

/// An element on the output link as the client sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct OutWme {
    pub id: u64,
    pub attr: String,
    pub val: Sym,
    pub timetag: u64,
    /// The identifier's name and the value as Soar prints them.
    pub id_name: String,
    pub val_text: String,
}

/// The shared state behind a lock, so a host may make input changes and read output from
/// another thread while the agent runs (the guards are short-lived: never held while the
/// kernel or a host callback runs).
pub struct IoCell(std::sync::Mutex<Io>);

pub type IoRef = std::sync::Arc<IoCell>;

impl IoCell {
    pub fn new(io: Io) -> IoCell {
        IoCell(std::sync::Mutex::new(io))
    }
    pub fn borrow(&self) -> std::sync::MutexGuard<'_, Io> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn borrow_mut(&self) -> std::sync::MutexGuard<'_, Io> {
        self.borrow()
    }
    pub fn shared() -> IoRef {
        std::sync::Arc::new(IoCell::new(Io::default()))
    }
}

/// The state the host shares with the running agent.
#[derive(Default)]
pub struct Io {
    pub pending: Vec<Op>,
    next_handle: u64,
    next_new: u64,
    /// Client identifiers made by the client, once the kernel has made them.
    pub kmap: HashMap<u64, u64>,
    /// The timetags of the client's elements, by handle.
    pub wmes: HashMap<u64, u64>,
    /// The kernel's element for each handle (as SML's `AgentSML` keeps the `wme*`): an element
    /// added in this input phase is still buffered (`wmes_to_add`), so a removal in the same
    /// batch can't find it by timetag in working memory.
    kwmes: HashMap<u64, u32>,
    /// The output link's elements after the last output phase.
    pub output: Vec<OutWme>,
    seen_out: HashSet<u64>,
    /// Timetags of the output link's top-level elements added since the changes were cleared.
    pub just_added: Vec<u64>,
    /// Text printed since the host last took it.
    pub prints: Vec<String>,
    pub stop_requested: bool,
    /// The names the kernel gave the client's identifiers.
    pub knames: HashMap<u64, String>,
    /// init-soar commands done (the host's agent events).
    pub reinits: u64,
    /// SGEL sent since the last input phase.
    pub svs: Vec<String>,
    /// The recording or replay of the input (`save percepts`, `load percepts`).
    pub percepts: crate::percepts::Percepts,
}

impl Io {
    pub fn handle(&mut self) -> u64 {
        self.next_handle += 1;
        self.next_handle
    }

    /// A new client identifier.
    pub fn new_id(&mut self) -> Cid {
        self.next_new += 1;
        Cid::New(self.next_new)
    }

    /// The element of a handle, no longer the host's: the kernel's element and its timetag.
    pub(crate) fn take_wme(&mut self, h: u64) -> Option<(u32, u64)> {
        let tt = self.wmes.remove(&h)?;
        Some((self.kwmes.remove(&h)?, tt))
    }

    pub fn resolve(&self, c: Cid) -> Option<u64> {
        match c {
            Cid::K(n) => Some(n),
            Cid::New(k) => self.kmap.get(&k).copied(),
        }
    }

    /// The commands: identifiers just added on the output link, in the order they came.
    pub fn commands(&self) -> Vec<&OutWme> {
        self.just_added
            .iter()
            .filter_map(|t| self.output.iter().find(|w| w.timetag == *t && w.id == OUTPUT_LINK && matches!(w.val, Sym::Id(_))))
            .collect()
    }

    pub fn clear_output_changes(&mut self) {
        self.just_added.clear();
    }

    /// After `init-soar`: the client's elements are gone from working memory (the client adds
    /// them again: SML's `WorkingMemory::Refresh`), and so is the output link.
    pub fn reinit(&mut self) {
        self.pending.clear();
        self.kmap.clear();
        self.knames.clear();
        self.wmes.clear();
        self.kwmes.clear();
        self.output.clear();
        self.seen_out.clear();
        self.just_added.clear();
        self.percepts.reset();
    }
}

/// The client's input in the input phase (the kernel's `pre_input` hook). First (`ops` false)
/// the SGEL it sent (`Agent::SendSVSInput`), for SVS's input callback; then its buffered
/// changes (`ProcessPendingInput`, with `add_input_wme` and `remove_input_wme`); the input
/// cycle that follows does the buffered working-memory changes, and the identifiers the input
/// no longer links to the top state lose their input elements there (`garbage_collect_id`).
pub(crate) fn apply_input(k: &mut crate::kernel::core::Kernel, io: &IoCell, ops: bool) {
    if !ops {
        let svs = std::mem::take(&mut io.borrow_mut().svs);
        for t in svs {
            k.svs_add_input(&t);
        }
        return;
    }
    let ops = std::mem::take(&mut io.borrow_mut().pending);
    if k.top_state == crate::kernel::list::NIL {
        return;
    }
    Io::apply_ops(k, io, ops);
    if io.borrow().percepts.replaying() {
        crate::percepts::replay(k, io);
    }
}

impl Io {
    fn apply_ops(k: &mut crate::kernel::core::Kernel, io: &IoCell, ops: Vec<Op>) {
        let record = io.borrow().percepts.capturing();
        for op in ops {
            match op {
                Op::Add { h, id: cid, attr, val } => {
                    let Some(id) = io.borrow().resolve(cid) else { continue };
                    let kid = k.gsym(id);
                    if kid == crate::kernel::list::NIL {
                        continue;
                    }
                    let given = record.then(|| val.clone());
                    let v = match val {
                        Val::Str(s) => k.syms.intern(&Sym::Str(crate::sym::IStr::from(s))),
                        Val::Int(i) => k.syms.intern(&Sym::int(i as i128)),
                        Val::Float(f) => k.syms.intern(&Sym::of_float(f)),
                        Val::Id(c) => {
                            let known = io.borrow().resolve(c).map(|n| k.gsym(n)).filter(|s| *s != crate::kernel::list::NIL);
                            match (known, c) {
                                (Some(s), _) => s,
                                (None, Cid::New(cn)) => {
                                    let s = crate::percepts::new_input_id(k, &attr);
                                    let g = k.idd(s).gnum;
                                    let nm = k.gname(g);
                                    let mut b = io.borrow_mut();
                                    b.kmap.insert(cn, g);
                                    b.knames.insert(cn, nm);
                                    s
                                }
                                (None, Cid::K(_)) => continue,
                            }
                        }
                    };
                    if let Some(val) = given {
                        crate::percepts::record_add(k, &mut io.borrow_mut(), h, cid, &attr, &val);
                    }
                    let a = k.syms.intern(&Sym::Str(crate::sym::IStr::from(attr)));
                    let w = k.add_input_wme(kid, a, v);
                    let tt = k.wmes.get(w).tt;
                    let mut b = io.borrow_mut();
                    b.wmes.insert(h, tt);
                    b.kwmes.insert(h, w);
                }
                Op::Remove { h } => {
                    let (tt, kw) = {
                        let mut b = io.borrow_mut();
                        (b.wmes.remove(&h), b.kwmes.remove(&h))
                    };
                    if let Some(tt) = tt {
                        // the slot still holds this element (timetags are never reused);
                        // remove_input_wme checks it is still one of the id's input elements
                        let w = kw.filter(|&w| (w as usize) < k.wmes.items.len() && k.wmes.get(w).tt == tt).or_else(|| k.wme_by_tt(tt));
                        if let Some(w) = w {
                            if k.remove_input_wme(w) && record {
                                crate::percepts::record_remove(k, &mut io.borrow_mut(), h);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Cli {
    /// Share `io` with a host: its input is made in each input phase.
    pub fn attach_io(&mut self, io: IoRef) {
        self.io = Some(io.clone());
        self.k.pre_input = Some(std::rc::Rc::new(move |k: &mut crate::kernel::core::Kernel, ops: bool| apply_input(k, &io, ops)));
    }

    /// Where a recording or replay of the input is kept: with the host's input, or with none.
    pub(crate) fn percept_io(&mut self) -> IoRef {
        if let Some(io) = self.io.as_ref().or(self.percept_io.as_ref()) {
            return io.clone();
        }
        let io = IoCell::shared();
        self.percept_io = Some(io.clone());
        let hook = io.clone();
        self.k.pre_input = Some(std::rc::Rc::new(move |k: &mut crate::kernel::core::Kernel, ops: bool| apply_input(k, &hook, ops)));
        io
    }

    /// Before an input phase: the host's run event (`smlEVENT_BEFORE_INPUT_PHASE`). A stop
    /// the host asks for here (`StopSelf`) stops the run once this decision ends (a counted
    /// run by decisions: once the next one does).
    pub(crate) fn before_input_phase(&mut self) {
        if let Some(mut h) = self.input_hook.take() {
            h();
            self.input_hook = Some(h);
        }
        if let Some(io) = self.io.clone() {
            let stop = std::mem::take(&mut io.borrow_mut().stop_requested);
            if stop && self.counted_run {
                self.stop_next = true;
            } else if stop {
                self.stop_pending = true;
            }
        }
    }

    /// The host's agent events around `init-soar` (`smlEVENT_BEFORE_AGENT_REINITIALIZED`,
    /// `smlEVENT_AFTER_AGENT_REINITIALIZED`).
    pub(crate) fn reinit_event(&mut self, before: bool) {
        if let Some(mut h) = self.reinit_hook.take() {
            h(before);
            if self.reinit_hook.is_none() {
                self.reinit_hook = Some(h);
            }
        }
    }

    /// After an output phase: the decision's trace printed, the output link read, and the
    /// host's update handler run.
    pub(crate) fn after_output_phase(&mut self) {
        let Some(io) = self.io.clone() else { return };
        self.emit_events();
        let ows = self.k.output_link_wmes();
        let out: Vec<Wme> = ows.iter().map(|&w| self.k.view_wme(w)).collect();
        let tts: HashMap<Wme, u64> = ows.iter().map(|&w| (self.k.view_wme(w), self.k.wmes.get(w).tt)).collect();
        {
            let mut b = io.borrow_mut();
            let printed = std::mem::take(&mut self.out);
            if !printed.is_empty() {
                b.prints.push(printed);
            }
            let mut ow: Vec<OutWme> = out
                .iter()
                .map(|w| OutWme {
                    id: w.id,
                    attr: match &w.attr {
                        Sym::Str(t) => t.clone().to_string(),
                        a => self.k.sname(a),
                    },
                    val: w.val.clone(),
                    timetag: tts.get(w).copied().unwrap_or(0),
                    id_name: self.k.gname(w.id),
                    val_text: match &w.val {
                        Sym::Str(t) => t.clone().to_string(),
                        v => self.k.sname(v),
                    },
                })
                .collect();
            // (Soar 9.6.6's order: `get_io_wmes_for_output_link`'s, which SML sends a
            // client, so the client's children come in it; anything else after, by timetag)
            let rank: HashMap<u64, usize> = self.k.output_tc_order().into_iter().enumerate().map(|(i, w)| (self.k.wmes.get(w).tt, i)).collect();
            ow.sort_by_key(|w| (rank.get(&w.timetag).copied().unwrap_or(usize::MAX), w.timetag));
            let fresh: Vec<u64> = ow.iter().filter(|w| w.id == OUTPUT_LINK && !b.seen_out.contains(&w.timetag)).map(|w| w.timetag).collect();
            b.seen_out = ow.iter().map(|w| w.timetag).collect();
            b.just_added.extend(fresh);
            b.output = ow;
        }
        if let Some(mut h) = self.update_hook.take() {
            h();
            self.update_hook = Some(h);
        }
        let stop = std::mem::take(&mut io.borrow_mut().stop_requested);
        if stop {
            self.stop_pending = true;
        }
    }

    /// After an apply phase: the output-link changes cleared (the client's automatic change
    /// tracking).
    pub(crate) fn after_apply_phase(&mut self) {
        if let Some(io) = &self.io {
            io.borrow_mut().clear_output_changes();
        }
    }

    /// The identifier of the input link.
    pub fn input_link(&self) -> u64 {
        INPUT_LINK
    }
}


/// An embedded agent for Rust hosts: the command-driven agent and the state it shares with
/// the host. The update handler runs after every output phase while the agent runs; it may use
/// every method but `execute` (input changes and output reads use only the shared state).
pub struct Agent {
    cli: std::cell::RefCell<Cli>,
    io: IoRef,
    /// A run of several agents in progress: the counts its result is measured from.
    sched_ctl: std::cell::Cell<Option<crate::cli::run::RunCtl>>,
}

impl Default for Agent {
    fn default() -> Self {
        Self::new()
    }
}

impl Agent {
    pub fn new() -> Agent {
        let io = IoCell::shared();
        let mut cli = Cli::new();
        cli.attach_io(io.clone());
        // (every agent of the process draws from one random generator, as 9.6.6's gSoarRand)
        cli.k.rstate.rng.join_process();
        Agent { cli: std::cell::RefCell::new(cli), io, sched_ctl: std::cell::Cell::new(None) }
    }

    // -- a run of several agents (a host's port of `RunScheduler::RunScheduledAgents`, as
    // soar-sml's `run_sched`) --

    fn cli_mut(&self) -> Result<std::cell::RefMut<'_, Cli>, String> {
        self.cli.try_borrow_mut().map_err(|_| "the agent is running".to_string())
    }

    /// A run command's options: (count, None forever; unit; --self; interleave).
    pub fn run_opts(&self, line: &str) -> Result<Result<(Option<i64>, char, bool, Option<char>), String>, String> {
        Ok(self.cli_mut()?.run_opts_line(line))
    }

    /// The counter a run by `unit` counts.
    pub fn sched_counter(&self, unit: char) -> Result<u64, String> {
        Ok(self.cli_mut()?.sched_counter(unit))
    }

    /// The commanding agent's counts, which its result is measured from.
    pub fn sched_mark(&self) -> Result<(), String> {
        let ctl = self.cli_mut()?.sched_mark();
        self.sched_ctl.set(Some(ctl));
        Ok(())
    }

    /// The start of the run for an agent scheduled to run.
    pub fn sched_begin(&self) -> Result<(), String> {
        self.cli_mut()?.sched_begin();
        Ok(())
    }

    /// One interleave step: (0 halted, 1 too deep, 2 completed, 3 completed and interrupted,
    /// 4 interrupted; a stop asked for; whether for all agents).
    pub fn sched_step(&self, unit: char, stop_dc: bool) -> Result<(u8, bool, bool), String> {
        let mut c = self.cli_mut()?;
        use crate::cli::run::SchedRes;
        let r = match c.sched_step(unit, stop_dc) {
            SchedRes::Halted => 0,
            SchedRes::Deep => 1,
            SchedRes::Completed => 2,
            SchedRes::CompletedInterrupted => 3,
            SchedRes::Interrupted => 4,
        };
        let stop = std::mem::take(&mut c.stop_pending);
        Ok((r, stop, c.stop_all))
    }

    /// The agent's run is over: the text it printed since its last output phase.
    pub fn sched_run_ends(&self) -> Result<String, String> {
        let mut c = self.cli_mut()?;
        c.sched_run_ends();
        Ok(std::mem::take(&mut c.out))
    }

    pub fn sched_finish(&self) -> Result<(), String> {
        let mut c = self.cli_mut()?;
        if c.running {
            c.sched_finish();
        }
        Ok(())
    }

    /// The commanding agent's (printed text, result).
    pub fn sched_result(&self, interrupted: bool, halted: bool) -> Result<(String, String), String> {
        let mut c = self.cli_mut()?;
        let ctl = self.sched_ctl.take().unwrap_or_else(|| c.sched_mark());
        let r = c.sched_result(ctl, interrupted, halted);
        Ok((std::mem::take(&mut c.out), r))
    }

    /// (where the agent is, its stop phase: 0 input .. 4 output; outputs generated; halted)
    pub fn sched_state(&self) -> Result<(u8, u8, u64, bool), String> {
        let c = self.cli_mut()?;
        let stop = crate::cli::run::RunPos::of_stop_phase(&c.soar_params.stop_phase);
        Ok((c.pos() as u8, stop as u8, c.out_gen, c.k.system_halted))
    }

    /// The agent's name (used by `output log`, which writes "NAME> line").
    pub fn set_name(&self, name: &str) {
        self.cli.borrow_mut().agent_name = name.to_string();
    }

    /// A command line, as SML's `ExecuteCommandLine`: (text printed through the print event,
    /// result). Fails while the agent runs.
    pub fn execute(&self, line: &str) -> Result<(String, String), String> {
        self.execute_ok(line).map(|(o, r, _)| (o, r))
    }

    /// `execute`, and whether the command line failed (`GetLastCommandLineResult`).
    pub fn execute_ok(&self, line: &str) -> Result<(String, String, bool), String> {
        let mut c = self.cli.try_borrow_mut().map_err(|_| "the agent is running".to_string())?;
        // (no SML client reads the XML print objects here)
        c.print_xml.clear();
        let (o, r) = c.execute_parts(line);
        c.print_xml.clear();
        Ok((o, r, c.last_err))
    }

    /// The host's right-hand-side functions (`exec`): called with the function's name and
    /// argument; None when the host has no function of that name.
    pub fn set_rhs_handler(&self, f: Option<Box<dyn FnMut(&str, &str) -> Option<String>>>) -> Result<(), String> {
        let mut c = self.cli.try_borrow_mut().map_err(|_| "the agent is running".to_string())?;
        c.k.ext_rhs = f.map(|f| std::rc::Rc::new(std::cell::RefCell::new(f)));
        Ok(())
    }

    /// The handler called before (true) and after (false) each `init-soar` (None to remove it).
    pub fn set_reinit_handler(&self, f: Option<Box<dyn FnMut(bool)>>) -> Result<(), String> {
        let mut c = self.cli.try_borrow_mut().map_err(|_| "the agent is running".to_string())?;
        c.reinit_hook = f;
        Ok(())
    }

    /// Text printed while the agent ran, since last taken.
    pub fn take_prints(&self) -> Vec<String> {
        std::mem::take(&mut self.io.borrow_mut().prints)
    }

    /// The handler called before every input phase while the agent runs (None to remove it).
    pub fn set_input_handler(&self, f: Option<Box<dyn FnMut()>>) -> Result<(), String> {
        let mut c = self.cli.try_borrow_mut().map_err(|_| "the agent is running".to_string())?;
        c.input_hook = f;
        Ok(())
    }

    /// `Agent::SVSQuery`: a query on the top state's scene (empty while SVS is off, or while
    /// the agent runs).
    pub fn svs_query(&self, q: &str) -> String {
        match self.cli.try_borrow() {
            Ok(c) if c.k.svs_on() => c.k.svs_query(q),
            _ => String::new(),
        }
    }

    /// `Agent::SendSVSInput`: SGEL for SVS's next input phase.
    pub fn send_svs_input(&self, text: &str) {
        self.io.borrow_mut().svs.push(text.to_string());
    }

    pub fn set_update_handler(&self, f: Option<Box<dyn FnMut()>>) -> Result<(), String> {
        let mut c = self.cli.try_borrow_mut().map_err(|_| "the agent is running".to_string())?;
        c.update_hook = f;
        Ok(())
    }

    pub fn input_link(&self) -> Cid {
        Cid::K(INPUT_LINK)
    }

    pub fn output_link(&self) -> Cid {
        Cid::K(OUTPUT_LINK)
    }

    /// The name the kernel gave an identifier (None before the input phase that makes it, or
    /// while the agent runs).
    pub fn id_name(&self, c: Cid) -> Option<String> {
        if let Cid::New(n) = c {
            if let Some(nm) = self.io.borrow().knames.get(&n) {
                return Some(nm.clone());
            }
        }
        let k = self.io.borrow().resolve(c)?;
        let cli = self.cli.try_borrow().ok()?;
        Some(cli.k.gname(k))
    }

    /// A new client identifier, to give as the value of an element (`CreateIdWME`).
    pub fn new_id(&self) -> Cid {
        self.io.borrow_mut().new_id()
    }

    /// Buffer an element for the next input phase; returns its handle.
    pub fn add(&self, id: Cid, attr: &str, val: Val) -> u64 {
        let mut io = self.io.borrow_mut();
        let h = io.handle();
        io.pending.push(Op::Add { h, id, attr: attr.to_string(), val });
        h
    }

    /// Buffer a removal for the next input phase.
    pub fn remove(&self, h: u64) {
        self.io.borrow_mut().pending.push(Op::Remove { h });
    }

    /// The timetag the kernel gave an element (0 before the input phase that adds it).
    pub fn timetag(&self, h: u64) -> u64 {
        let t = self.io.borrow().wmes.get(&h).copied();
        match (t, self.cli.try_borrow()) {
            (Some(t), Ok(c)) if c.k.wme_by_tt(t).is_some() => t,
            _ => 0,
        }
    }

    /// The timetag the kernel gave an element, whether or not it is still in working memory.
    pub fn given_timetag(&self, h: u64) -> u64 {
        self.io.borrow().wmes.get(&h).copied().unwrap_or(0)
    }

    /// Timetags of the output link's top-level elements added since the changes were cleared.
    pub fn just_added(&self) -> Vec<u64> {
        self.io.borrow().just_added.clone()
    }

    /// The output link's elements after the last output phase.
    pub fn output(&self) -> Vec<OutWme> {
        self.io.borrow().output.clone()
    }

    /// The commands: identifiers just added on the output link.
    pub fn commands(&self) -> Vec<OutWme> {
        self.io.borrow().commands().into_iter().cloned().collect()
    }

    pub fn clear_output_changes(&self) {
        self.io.borrow_mut().clear_output_changes();
    }

    /// Whether the agent has halted (`GetRunState` = `sml_RUNSTATE_HALTED`).
    pub fn halted(&self) -> bool {
        self.cli.try_borrow().map(|c| c.k.system_halted).unwrap_or(false)
    }

    /// Ask a running agent to stop: after the run's current step (a run by decisions stops at
    /// the stop phase).
    pub fn stop(&self) {
        self.io.borrow_mut().stop_requested = true;
    }
}
