//! `run` (Soar 9.6.6 `cli_run.cpp`, `SoarDecider::get_run_result_string`) and the decision
//! trace (trace level 1).

use super::Agent;
use crate::agent::trace::TP;
use crate::agent::Ev;

/// The top-level phase the agent does next (Soar's `current_phase`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPos {
    Input,
    Propose,
    Decision,
    Apply,
    Output,
}

/// A run in progress (`run_begin` .. `run_end`).
#[derive(Debug, Clone, Copy)]
pub struct RunCtl {
    pub count: Option<i64>,
    pub unit: char,
    pub n: u64,
    pub sched: u64,
    pub k: u64,
    pub start_dc: u64,
    pub start_fc: u64,
    pub start_cl: usize,
    pub was_halted: bool,
    pub stop_at: RunPos,
    pub requested: bool,
}

/// How a step of `sched_step` ended (`AgentSML::Step`): the agent halted, was interrupted
/// for too deep a goal stack, completed the step (and was interrupted at its end), or was
/// interrupted before completing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchedRes {
    Halted,
    Deep,
    Completed,
    CompletedInterrupted,
    Interrupted,
}

/// What the SML kernel is told while the agent runs (`RunScheduler`, `run_soar.cpp`'s
/// callbacks): the run starts (`smlEVENT_SYSTEM_START`), a step of the scheduler begins
/// (`smlEVENT_INTERRUPT_CHECK` every `interrupt_rate` steps), a top-level phase begins or ends
/// (`smlEVENT_BEFORE_*_PHASE`, `smlEVENT_AFTER_*_PHASE`, Soar's phase numbers), an output phase
/// is over (output, the XML trace, `smlEVENT_AFTER_ALL_OUTPUT_PHASES`), the run ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEv {
    Start,
    Interrupt,
    BeforePhase(u8),
    AfterPhase(u8),
    AfterOutput,
    /// `init-soar` reinitialized the agent (its new top state's trace is pending).
    Reinit,
    /// A kernel setting changed (`smlEVENT_SYSTEM_PROPERTY_CHANGED`: the stop phase).
    PropertyChanged,
    /// `init-soar` is about to reinitialize the agent.
    BeforeReinit,
    /// The whole system stops (`smlEVENT_SYSTEM_STOP`), after `End`.
    Stop,
    End,
}

impl RunPos {
    /// `Output_Manager::phase_to_string`.
    pub fn name(self) -> &'static str {
        match self {
            RunPos::Input => "input",
            RunPos::Propose => "propose",
            RunPos::Decision => "decision",
            RunPos::Apply => "apply",
            RunPos::Output => "output",
        }
    }

    /// The `soar stop-phase` setting.
    pub fn of_stop_phase(s: &str) -> RunPos {
        match s {
            "input" => RunPos::Input,
            "proposal" | "propose" => RunPos::Propose,
            "decision" | "decide" => RunPos::Decision,
            "output" => RunPos::Output,
            _ => RunPos::Apply,
        }
    }
}

impl Agent {
    /// Soar's decision count (`d_cycle_count`): it starts at 1 and counts at the end of each
    /// output phase; the model counts at each input phase.
    pub fn soar_dc(&self) -> u64 {
        self.k.d_cycle_count
    }

    /// The top-level phase the agent does next.
    pub fn pos(&self) -> RunPos {
        use crate::kernel::core::Phase;
        match self.k.current_phase {
            Phase::Input => RunPos::Input,
            Phase::Propose => RunPos::Propose,
            Phase::Decide => RunPos::Decision,
            Phase::Apply => RunPos::Apply,
            _ => RunPos::Output,
        }
    }

    pub fn cmd_run(&mut self, argv: &[String]) -> Result<String, String> {
        let t0 = std::time::Instant::now();
        let r = self.cmd_run_inner(argv);
        self.timer_total += t0.elapsed().as_secs_f64();
        r
    }

    fn cmd_run_inner(&mut self, argv: &[String]) -> Result<String, String> {
        let (count, unit) = self.run_args(argv)?;
        let mut ctl = self.run_begin(count, unit);
        while !self.run_step(&mut ctl) {}
        Ok(self.run_end(ctl))
    }

    /// `run_args` of a command line (its aliases expanded).
    pub fn run_args_line(&self, line: &str) -> Result<(Option<i64>, char), String> {
        let mut argv = super::tokenize(line);
        if argv.is_empty() {
            return Err("Run failed.".into());
        }
        self.expand_alias(&mut argv);
        self.run_args(&argv)
    }

    /// `run_args_line`, with `--self` and the `--interleave` step size (e, p, d or o).
    pub fn run_opts_line(&self, line: &str) -> Result<(Option<i64>, char, bool, Option<char>), String> {
        let mut argv = super::tokenize(line);
        if argv.is_empty() {
            return Err("Run failed.".into());
        }
        self.expand_alias(&mut argv);
        let (count, unit) = self.run_args(&argv)?;
        let mut me = false;
        let mut inter = None;
        let mut it = argv[1..].iter();
        while let Some(a) = it.next() {
            let f = match a.as_str() {
                "--self" => "s",
                "--interleave" => "i",
                x if x.starts_with('-') && !x.starts_with("--") => &x[1..],
                _ => continue,
            };
            if f.contains('s') {
                me = true;
            }
            if f.contains('i') {
                inter = it.next().and_then(|v| v.chars().next());
            }
        }
        Ok((count, unit, me, inter))
    }

    /// `run`'s count (None: forever) and step unit (d, e, p or o).
    pub fn run_args(&self, argv: &[String]) -> Result<(Option<i64>, char), String> {
        let mut count: Option<i64> = None;
        let mut unit = 'd';
        let mut unit_given = false;
        let mut inter: Option<char> = None;
        let mut it = argv[1..].iter();
        while let Some(a) = it.next() {
            // (the long forms of the options)
            let long = match a.as_str() {
                "--decision" => Some("-d"),
                "--elaboration" => Some("-e"),
                "--goal" => Some("-g"),
                "--noupdate" => Some("-n"),
                "--output" => Some("-o"),
                "--phase" => Some("-p"),
                "--self" => Some("-s"),
                "--update" => Some("-u"),
                "--interleave" => Some("-i"),
                _ => None,
            };
            let a = long.unwrap_or(a.as_str());
            if let Some(l) = a.strip_prefix("--") {
                return Err(format!("No such option: {}", l));
            }
            if let Some(f) = a.strip_prefix('-') {
                if f.parse::<i64>().is_ok() {
                    return Err("Count must be positive.".into());
                }
                // (`--interleave` takes the step size each agent runs between the others)
                if f.contains('i') {
                    inter = it.next().and_then(|v| v.chars().next());
                }
                for c in f.chars().filter(|c| *c != 'i') {
                    match c {
                        'd' | 'e' | 'p' | 'o' => {
                            unit = c;
                            unit_given = true;
                        }
                        's' | 'u' | 'n' | 'g' => {}
                        'f' => count = None,
                        _ => return Err(format!("No such option: {}", c)),
                    }
                }
            } else {
                count = Some(a.parse::<i64>().map_err(|_| "Integer count expected.".to_string())?);
            }
        }
        // (`DoRun`: a step size without a count runs one step; only a run without either
        // goes on forever)
        if count.is_none() && unit_given {
            count = Some(1);
        }
        // (`DoRun`: `RunScheduler::VerifyStepSizeForRunType`)
        if let Some(i) = inter {
            let ok = if count.is_none() {
                "pedo".contains(i)
            } else {
                match unit {
                    'p' => i == 'p',
                    'e' => i == 'e',
                    'd' => "ped".contains(i),
                    _ => "pedo".contains(i),
                }
            };
            if !ok {
                return Err("Run type and interleave setting incompatible.".into());
            }
        }
        Ok((count, unit))
    }

    /// The start of a run (`RunScheduledAgents` up to its loop, for this agent).
    pub fn run_begin(&mut self, count: Option<i64>, unit: char) -> RunCtl {
        // `SoarDecider::before_run`: Soar's decision count starts at 1, so a run that begins
        // after only one decision counts from 0
        let start_dc = if self.soar_dc() > 1 { self.soar_dc() } else { 0 };
        let start_fc = self.k.production_firing_count;
        let start_cl = self.n_chunks();
        let n = match count {
            Some(c) if c >= 0 => c as u64,
            _ => u64::MAX,
        };
        self.emit_events();
        let was_halted = self.k.system_halted;
        let stop_at = RunPos::of_stop_phase(&self.soar_params.stop_phase);
        // (`RunScheduledAgents`: a run by decisions that starts away from the stop phase counts
        // one decision less, and the run to the stop phase that ends it crosses into the next
        // cycle: from past the stop phase, a run of n reaches the stop phase n - 1 times, at
        // least once)
        let n = if unit == 'd' && count.is_some() && n > 1 && (self.pos() as u8) > (stop_at as u8) { n - 1 } else { n };
        // (the run scheduler's steps: by decision, phase, elaboration or output; a run that
        // starts away from the stop phase reaches it in an extra pass without a check)
        let sched = if unit == 'd' && count.is_some() && n >= 1 && self.pos() != stop_at && (self.pos() as u8) < (stop_at as u8) { n - 1 } else { n };
        self.run_forever = count.is_none();
        self.counted_run = unit == 'd' && count.is_some();
        self.sched_steps = 0;
        self.running = true;
        self.defer_out = unit != 'd' && !self.run_forever;
        // (`RunScheduler::InitializeRunCounters`: each run counts output phases without output
        // afresh)
        self.out_nil = 0;
        self.pending_out = false;
        self.hook(RunEv::Start);
        // (a stop the host or `soar stop` asked for ends the run as completed: SML's
        // `sml_STOP_AFTER_DECISION_CYCLE` interrupt)
        RunCtl { count, unit, n, sched, k: 0, start_dc, start_fc, start_cl, was_halted, stop_at, requested: false }
    }

    /// One step of a run (one pass of `RunScheduledAgents`' loop for this agent: a decision
    /// to the stop phase, a phase, an elaboration or a run to output). Returns true, having
    /// done nothing, once the run is over.
    pub fn run_step(&mut self, ctl: &mut RunCtl) -> bool {
        if ctl.k >= ctl.n {
            return true;
        }
        // (`AgentSML::Step`: a stop asked for in a run by phases or elaborations interrupts it
        // once a step ends at the stop phase)
        if self.stop_pending && (!matches!(ctl.unit, 'p' | 'e') || self.pos() == ctl.stop_at) {
            self.stop_pending = false;
            self.k.stop_soar = true;
            ctl.requested = true;
        }
        if self.k.system_halted || self.k.stop_soar {
            return true;
        }
        if !self.run_forever && ctl.k < ctl.sched {
            if ctl.k % self.interrupt_rate.max(1) == 0 {
                self.hook(RunEv::Interrupt);
            }
            if self.k.stop_soar {
                return true;
            }
        }
        let stop_next = std::mem::take(&mut self.stop_next);
        match ctl.unit {
            // (the SML scheduler runs each decision on to the stop phase)
            'd' => loop {
                self.step_phase(false);
                if self.pos() == ctl.stop_at || self.k.system_halted || self.k.stop_soar {
                    break;
                }
            },
            'p' => self.step_phase(false),
            'e' => self.step_phase(true),
            _ => {
                // (`run_generated_output_count`: output phases that changed the output link,
                // or that reached max-nil-output-cycles without a change)
                let target = self.out_gen + 1;
                while self.out_gen < target && !self.k.system_halted && !self.k.stop_soar {
                    self.step_phase(false);
                }
            }
        }
        ctl.k += 1;
        self.stop_pending |= stop_next;
        self.emit_events();
        // (`TestForFiringUpdateWorldEvents` after each step; a run by phases, elaborations
        // or outputs has its agent's run end first when this was its last step)
        if self.pending_out && ctl.k < ctl.n && !self.k.system_halted && !self.k.stop_soar {
            self.pending_out = false;
            self.hook(RunEv::AfterOutput);
        }
        false
    }

    /// The end of a run: its notices, events and result text.
    pub fn run_end(&mut self, ctl: RunCtl) -> String {
        let RunCtl { start_dc, start_fc, start_cl, was_halted, requested, .. } = ctl;
        self.emit_events();
        // `do_one_top_level_phase`'s reason for stopping, then the SML run's notices
        // (`AgentSML::Step`): an interrupt, then a halt (a halt from too deep a goal stack is
        // reported as a second interrupt)
        let mut tail = "";
        if self.k.system_halted && !was_halted {
            // (too deep a goal stack halts, but the SML run turns that into an interrupt and
            // lets the agent run on)
            let deep = self.k.goal_stack_depth_exceeded;
            self.simple_xml("Interrupt received.");
            if deep {
                self.simple_xml("Interrupt received.");
                self.k.system_halted = false;
                self.k.goal_stack_depth_exceeded = false;
                tail = "\nRun stopped (interrupted).";
            } else {
                self.simple_xml("This Agent halted.");
                tail = "\nAn agent halted during the run.";
            }
        } else if self.k.system_halted {
            // (every later run reports the halt again)
            tail = "\nAn agent halted during the run.";
        } else if self.k.stop_soar {
            self.simple_xml("Interrupt received.");
            if !requested {
                tail = "\nRun stopped (interrupted).";
            }
        }
        self.k.stop_soar = false;
        self.stop_pending = false;
        self.stop_next = false;
        self.counted_run = false;
        self.k.reason_for_stopping.clear();
        // (`AgentSML::FireRunEvent(smlEVENT_AFTER_RUN_ENDS)` sends the XML trace)
        self.xml_flush();
        self.running = false;
        self.hook(RunEv::End);
        if self.pending_out {
            self.pending_out = false;
            self.hook(RunEv::AfterOutput);
        }
        self.defer_out = false;
        self.hook(RunEv::Stop);
        // (Soar's fresh-line test reads a column it does not keep up to date here, so the
        // newline comes whatever was printed last)
        let nl = "\n";
        let dcs = self.soar_dc() - start_dc;
        let fcs = self.k.production_firing_count - start_fc;
        let mut r = format!("{}\n--> {}{}", nl, dcs, if dcs > 1 { " decision cycles executed. " } else { " decision cycle executed. " });
        if fcs > 0 {
            r.push_str(&format!("{}{}", fcs, if fcs > 1 { " rules fired. " } else { " rule fired. " }));
        } else {
            r.push_str("No rules fired. ");
        }
        let cl = self.n_chunks().saturating_sub(start_cl);
        if cl > 0 {
            r.push_str(&format!("{}{}", cl, if cl > 1 { " new rules learned." } else { " new rule learned." }));
        }
        r.push_str(tail);
        self.last_dc = self.soar_dc();
        self.last_fc = self.k.production_firing_count;
        r
    }

    /// The counter a run by `unit` counts (`AgentSML::GetRunCounter`): phases, elaborations,
    /// decision cycles or outputs.
    pub fn sched_counter(&self, unit: char) -> u64 {
        match unit {
            'p' => self.k.run_phase_count,
            'e' => self.k.run_elaboration_count,
            'o' => self.out_gen,
            _ => self.soar_dc(),
        }
    }

    /// The start of a run of several agents (soar-sml's port of `RunScheduledAgents`), for an
    /// agent scheduled to run: `before_run`, `ResetLastOutputCount` and its before-run-starts
    /// event. The scheduler steps the agent with `sched_unit`.
    pub fn sched_begin(&mut self) -> RunCtl {
        let ctl = self.sched_mark();
        self.emit_events();
        self.run_forever = false;
        self.sched_steps = 0;
        self.running = true;
        self.defer_out = false;
        self.out_nil = 0;
        self.pending_out = false;
        self.stop_pending = false;
        self.hook(RunEv::Start);
        ctl
    }

    /// The counts a run's result is measured from (`SoarDecider::before_run`).
    pub fn sched_mark(&self) -> RunCtl {
        let start_dc = if self.soar_dc() > 1 { self.soar_dc() } else { 0 };
        let start_fc = self.k.production_firing_count;
        let start_cl = self.n_chunks();
        let was_halted = self.k.system_halted;
        let stop_at = RunPos::of_stop_phase(&self.soar_params.stop_phase);
        RunCtl { count: None, unit: 'd', n: 0, sched: 0, k: 0, start_dc, start_fc, start_cl, was_halted, stop_at, requested: false }
    }

    /// `AgentSML::Step` for an agent that is stopped (not halted or interrupted): one step
    /// of `unit`, then how it ended. `stop_dc` is a pending `soar stop`
    /// (`sml_STOP_AFTER_DECISION_CYCLE`), which interrupts the agent once it is at the stop
    /// phase.
    pub fn sched_step(&mut self, unit: char, stop_dc: bool) -> SchedRes {
        let start = self.sched_counter(unit);
        self.sched_unit(unit);
        let mut interrupted = self.k.stop_soar;
        let stop_at = RunPos::of_stop_phase(&self.soar_params.stop_phase);
        if (stop_dc || self.stop_pending) && (self.pos() == stop_at || unit == 'o') {
            interrupted = true;
        }
        if interrupted {
            self.simple_xml("Interrupt received.");
        }
        if self.k.system_halted {
            if self.k.goal_stack_depth_exceeded {
                // (too deep a goal stack: every agent is interrupted, and this one may run on)
                self.k.system_halted = false;
                self.k.goal_stack_depth_exceeded = false;
                self.simple_xml("Interrupt received.");
                SchedRes::Deep
            } else {
                self.simple_xml("This Agent halted.");
                SchedRes::Halted
            }
        } else if self.sched_counter(unit) >= start + 1 {
            if interrupted {
                SchedRes::CompletedInterrupted
            } else {
                SchedRes::Completed
            }
        } else {
            SchedRes::Interrupted
        }
    }

    /// One step of `AgentSML::Step`: a phase, an elaboration, a decision cycle
    /// (`run_for_n_decision_cycles`, on to the next input phase) or a run to the next output
    /// (`run_for_n_modifications_of_output`).
    pub fn sched_unit(&mut self, unit: char) {
        self.k.stop_soar = false;
        self.k.reason_for_stopping.clear();
        match unit {
            'e' => self.step_phase(true),
            'p' => self.step_phase(false),
            'd' => {
                let d0 = self.soar_dc().max(1);
                while self.soar_dc() == d0 && !self.k.system_halted && !self.k.stop_soar {
                    self.step_phase(false);
                }
            }
            _ => {
                let target = self.out_gen + 1;
                while self.out_gen < target && !self.k.system_halted && !self.k.stop_soar {
                    self.step_phase(false);
                }
            }
        }
        self.emit_events();
    }

    /// The agent's run is over (`FireRunEvent(smlEVENT_AFTER_RUN_ENDS)`, which sends the XML
    /// trace).
    pub fn sched_run_ends(&mut self) {
        self.emit_events();
        self.xml_flush();
        self.hook(RunEv::End);
    }

    /// After a run of several agents: the agent stops running.
    pub fn sched_finish(&mut self) {
        self.emit_events();
        self.k.stop_soar = false;
        self.stop_pending = false;
        self.k.reason_for_stopping.clear();
        self.running = false;
        self.defer_out = false;
    }

    /// The commanding agent's result text (`get_run_result_string`, then `DoRun`'s notices).
    pub fn sched_result(&mut self, ctl: RunCtl, interrupted: bool, halted: bool) -> String {
        let dcs = self.soar_dc() - ctl.start_dc;
        let fcs = self.k.production_firing_count - ctl.start_fc;
        let mut r = format!("\n\n--> {}{}", dcs, if dcs > 1 { " decision cycles executed. " } else { " decision cycle executed. " });
        if fcs > 0 {
            r.push_str(&format!("{}{}", fcs, if fcs > 1 { " rules fired. " } else { " rule fired. " }));
        } else {
            r.push_str("No rules fired. ");
        }
        let cl = self.n_chunks().saturating_sub(ctl.start_cl);
        if cl > 0 {
            r.push_str(&format!("{}{}", cl, if cl > 1 { " new rules learned." } else { " new rule learned." }));
        }
        if interrupted {
            r.push_str("\nRun stopped (interrupted).");
        }
        if halted {
            r.push_str("\nAn agent halted during the run.");
        }
        self.last_dc = self.soar_dc();
        self.last_fc = self.k.production_firing_count;
        r
    }

    /// A rule just learned, as `print_production` prints it (`trace --learning fullprint`).
    fn learned_rule_text(&self, name: &str) -> String {
        let p = self.pm.iter().rev().find(|p| p.name == name).map(|p| p.full()).or_else(|| self.k.chunks_new.iter().rev().find(|p| p.name == name).cloned());
        match p {
            Some(p) => self.production_text(&p, false),
            None => self.justification_text(name),
        }
    }

    /// The chunks in production memory (`num_productions_of_type[CHUNK_PRODUCTION_TYPE]`).
    pub fn n_chunks(&self) -> usize {
        if !cfg!(feature = "chunking") {
            return 0;
        }
        self.k.prods.iter().filter(|p| !p.excised && p.ty == crate::kernel::core::ProdType::Chunk).count()
    }

    /// One top-level phase from where the agent is (`do_one_top_level_phase`), or with
    /// `elab` one elaboration cycle of a proposal or application phase (`run -e`).
    fn step_phase(&mut self, elab: bool) {
        let prev = self.pos();
        // (a run forever steps the scheduler phase by phase)
        if self.run_forever && self.run_hook.is_some() {
            if self.sched_steps % self.interrupt_rate.max(1) == 0 {
                self.hook(RunEv::Interrupt);
            }
            self.sched_steps += 1;
            if self.k.stop_soar {
                return;
            }
        }
        let starting = !self.in_phase;
        if starting && self.run_hook.is_some() {
            self.hook(RunEv::BeforePhase(prev as u8));
        }
        let dc0 = self.soar_dc();
        let (wc0, fc0) = (self.wm_changes(), self.k.production_firing_count);
        if starting && prev == RunPos::Input {
            self.before_input_phase();
        }
        if prev == RunPos::Decision {
            self.dec_phases += 1;
        }
        self.k.go_elaboration = elab;
        let t0 = std::time::Instant::now();
        // (Soar-RL templates order the rules they make with the agent's ordering data)
        let tmpl = (cfg!(feature = "rl") && self.k.n_templates > 0) || self.k.ebc_ids_on();
        if tmpl {
            let spare = self.ord_spare.take().unwrap_or_else(|| Box::new(crate::agent::St::init()));
            self.k.tmpl_ord = Some(Box::new(std::mem::replace(&mut self.ord, *spare)));
        }
        self.k.do_one_top_level_phase();
        if tmpl {
            let real = self.k.tmpl_ord.take().unwrap();
            self.ord_spare = Some(Box::new(std::mem::replace(&mut self.ord, *real)));
            for p in std::mem::take(&mut self.k.tmpl_new) {
                self.pm.push(super::PmRule { made: true, ..super::PmRule::new(p, None) });
            }
            for p in std::mem::take(&mut self.k.chunks_new) {
                self.pm.push(super::PmRule::new(p, None));
            }
            if self.k.forget_due(self.pm.len()) {
                self.k.forget();
                self.pm.retain(|p| !p.made || self.k.prod_ix.contains_key(p.name.as_str()));
            }
        }
        self.timer_kernel += t0.elapsed().as_secs_f64();
        self.k.go_elaboration = false;
        if self.k.sml_interrupt {
            self.k.sml_interrupt = false;
            self.k.stop_soar = true;
        }
        let now = self.pos();
        // (a proposal or application phase run by elaborations is not over until the phase
        // moves on)
        self.in_phase = (prev == RunPos::Propose || prev == RunPos::Apply) && now == prev;
        if prev == RunPos::Apply && now == RunPos::Output {
            self.after_apply_phase();
        }
        if prev == RunPos::Output && now == RunPos::Input {
            // (the cycle's working-memory changes and firings, for `stats --max`)
            let _ = (dc0, wc0, fc0);
            let (wc, fc) = (self.wm_changes(), self.k.production_firing_count);
            let m = &mut self.maxs;
            if wc - m.start_wm > m.wm.0 {
                m.wm = (wc - m.start_wm, dc0);
            }
            if fc - m.start_fire > m.fire.0 {
                m.fire = (fc - m.start_fire, dc0);
            }
            let (dwm, dfire) = (wc - m.start_wm, fc - m.start_fire);
            m.start_wm = wc;
            m.start_fire = fc;
            // (`stats --track`: a cycle already in the table, after init-soar, is not stored
            // again, as Soar's insert under the same key fails)
            if let Some(t) = &mut self.track {
                let us = ((self.timer_kernel - self.track_t0).max(0.0) * 1e6) as u64;
                t.entry(dc0).or_insert([us, dwm, dfire, self.k.live_tokens()]);
            }
            self.track_t0 = self.timer_kernel;
            if let Some(f) = &self.graph_fn {
                if let Some(h) = self.k.ext_rhs.clone() {
                    let _ = (h.borrow_mut())(f, &format!("addvalue {} {} tokens 1 {}", dc0, dc0, self.k.live_tokens()));
                }
            }
            // (`output_link_changed`: an element added on the output link since the last
            // output phase)
            let out = self.output_wmes();
            let changed = out != self.last_out && {
                let last: std::collections::HashSet<_> = self.last_out.iter().collect();
                out.iter().any(|w| !last.contains(w))
            };
            self.last_out = out;
            if changed || {
                self.out_nil += 1;
                self.out_nil as i64 >= self.soar_params.max_nil_output_cycles
            } {
                self.out_nil = 0;
                self.out_gen += 1;
            }
            self.after_output_phase();
            if self.defer_out {
                self.pending_out = true;
            } else {
                self.hook(RunEv::AfterOutput);
            }
        }
        if now != prev && self.run_hook.is_some() {
            self.hook(RunEv::AfterPhase(prev as u8));
        }
    }

    /// The output link's elements (the output link's identifier and those reachable from
    /// it).
    pub fn output_wmes(&self) -> Vec<crate::sym::Wme> {
        self.k.output_link_wmes().into_iter().map(|w| self.k.view_wme(w)).collect()
    }

    /// Tell the SML kernel (`run_hook`), with the trace so far printed.
    pub(crate) fn hook(&mut self, e: RunEv) {
        self.snap_on_event(&e);
        if let Some(mut h) = self.run_hook.take() {
            self.emit_events();
            h(self, e);
            self.xml.off = !self.xml_on;
            if self.run_hook.is_none() {
                self.run_hook = Some(h);
            }
        }
    }

    /// The trace of the decisions just made (trace level 1 and up).
    pub(crate) fn emit_events(&mut self) {
        let evs = std::mem::take(&mut self.k.events);
        let justs = self.k.just_print.len();
        let mut snaps: std::collections::VecDeque<crate::kernel::Kernel> = std::mem::take(&mut self.k.cmd_snaps).into();
        // (at trace 0 the kernel's warnings, markers and `write` output still print)
        let quiet = self.trace == 0 && self.k.tflags == 0;
        for e in evs {
            let line = match e {
                Ev::Tr(p) if quiet && !matches!(p.first(), Some(TP::XB("warning"))) => continue,
                Ev::XFlush => {
                    self.xml_flush();
                    continue;
                }
                Ev::Xml(parts) => {
                    self.xml_parts(&parts);
                    continue;
                }
                Ev::Tr(parts) => {
                    self.xml_parts(&parts);
                    let mut s = String::new();
                    for p in parts {
                        match p {
                            TP::L(t) => s.push_str(&t),
                            TP::S(y) => s.push_str(&self.k.sname(&y)),
                            TP::Fresh => {
                                let at0 = if s.is_empty() { self.col == 0 } else { s.ends_with('\n') };
                                if !at0 {
                                    s.push('\n');
                                }
                            }
                            TP::Prod(n) => {
                                                                s.push_str(&crate::sym::Sym::Str(crate::sym::IStr::from(n)).to_soar());
                            }
                            TP::FullProd(n) => {
                                let t = self.learned_rule_text(&n);
                                s.push_str(&t);
                            }
                            _ => {}
                        }
                    }
                    self.print(&s);
                    continue;
                }
                Ev::Op { .. } | Ev::State { .. } if self.trace == 0 => continue,
                Ev::Always(t) => {
                    self.print(&t);
                    continue;
                }
                Ev::Text(t) => {
                    // (`output warnings off` silences the kernel's warnings)
                    if self.output_params.warnings || !(t.starts_with("\nWarning:") || t.starts_with("WARNING:  Operator elab")) {
                        self.print(&t);
                        if let Some(w) = t.strip_prefix("\nWarning: reached max-elaborations") {
                            self.xml.object("warning", "string", &format!("Warning: reached max-elaborations{}", w));
                        }
                    }
                    continue;
                }
                Ev::Write(vs) => {
                    let mut snap = if vs.iter().any(|v| matches!(v, crate::sym::Sym::Str(t) if t.starts_with('\u{2}'))) {
                        snaps.pop_front()
                    } else {
                        None
                    };
                    // (a `cmd` action on its own: the command runs, and what it gives is dropped)
                    if matches!(vs.first(), Some(crate::sym::Sym::Str(t)) if t == "\u{6}") {
                        if let Some(crate::sym::Sym::Str(t)) = vs.get(1) {
                            if let Some(c) = t.strip_prefix('\u{2}') {
                                let saved = std::mem::take(&mut self.out);
                                let _ = self.execute(c);
                                self.out = saved;
                            }
                        }
                        continue;
                    }
                    // (`output agent-writes off` silences `write`, not the functions' messages)
                    let is_msg = matches!(vs.first(), Some(crate::sym::Sym::Str(t)) if t.starts_with('\u{1}') || t.starts_with('\u{5}'));
                    if !self.output_params.agent_writes && !is_msg {
                        continue;
                    }
                    if let Some(crate::sym::Sym::Str(t)) = vs.first() {
                        if let Some(f) = t.strip_prefix('\u{4}') {
                            self.log_trace_fn(f, &vs[1..], snap.as_mut());
                            continue;
                        }
                    }
                    let mut s = String::new();
                    for v in &vs {
                        if let crate::sym::Sym::Str(t) = v {
                            if let Some(r) = t.strip_prefix('\u{5}') {
                                s.push_str(r);
                                continue;
                            }
                            if t == "\u{3}" {
                                continue;
                            }
                            if let Some(c) = t.strip_prefix('\u{2}') {
                                let r = self.rhs_cmd(c, snap.as_mut());
                                s.push_str(&r);
                                continue;
                            }
                            if let Some(r) = t.strip_prefix('\u{1}') {
                                if self.col != 0 && s.is_empty() {
                                    s.push('\n');
                                }
                                s.push_str(r);
                                continue;
                            }
                        }
                        match v {
                            crate::sym::Sym::Str(t) => s.push_str(t),
                            crate::sym::Sym::Id(n) => s.push_str(&self.k.gname(*n)),
                            x => s.push_str(&x.to_soar()),
                        }
                    }
                    self.print(&s);
                    let skipped = matches!(vs.first(), Some(crate::sym::Sym::Str(t)) if t == "\u{3}");
                    if !is_msg && !skipped {
                        self.xml.object("rhs_write", "string", &s);
                    }
                    continue;
                }
                Ev::Op { dc, level, op, name } => {
                    // (the trace format `%o %ifdef[(%v[name])]`: nothing for a nameless one)
                    let nameless = matches!(&op, crate::sym::Sym::Id(n) if name == format!("#{}", n));
                    // (`print_stack_trace_xml`)
                    self.xml.begin("operator");
                    self.xml.att("stack_level", &(level as i64 - 1).to_string());
                    self.xml.att("decision_cycle_count", &dc.to_string());
                    self.xml.att("current_operator_id", &self.k.sname(&op));
                    if !nameless {
                        self.xml.att("name", &name);
                    }
                    self.xml.end();
                    let tail = if nameless { String::new() } else { format!("({})", name) };
                    format!("{:>6}: {}O: {} {}", dc, " ".repeat(3 * level as usize), self.k.sname(&op), tail)
                }
                Ev::State { dc, level, id, what } => {
                    self.xml.begin("state");
                    self.xml.att("stack_level", &(level as i64 - 1).to_string());
                    self.xml.att("decision_cycle_count", &dc.to_string());
                    self.xml.att("current_state_id", &self.k.gname(id));
                    if let Some((o, t)) = what.split_once(' ') {
                        self.xml.att("impasse_object", o);
                        self.xml.att("impasse_type", t);
                    }
                    self.xml.end();
                    let tail = if what.is_empty() { String::new() } else { format!("({})", what) };
                    format!("{:>6}: {}==>S: {} {}", dc, " ".repeat(3 * (level as usize).saturating_sub(1)), self.k.gname(id), tail)
                }
            };
            self.print("\n");
            self.print(&line);
        }
        // (their text is printed)
        self.k.just_print.drain(..justs.min(self.k.just_print.len()));
    }
}

impl Agent {
    /// The `cmd` right-hand-side function's command, run as Soar runs it during the firing:
    /// its result (its printing goes to the print stream first). `snap` is the kernel as it
    /// was at the firing, for a `print` to see.
    fn rhs_cmd(&mut self, c: &str, snap: Option<&mut crate::kernel::Kernel>) -> String {
        let mut snap = snap;
        // (the command's printing goes to the print stream first)
        let saved = std::mem::take(&mut self.out);
        // (an identifier argument is passed by its Soar name)
        let c: String = c
            .split(' ')
            .map(|w| match w.strip_prefix("#ID").and_then(|d| d.parse::<u64>().ok()) {
                // (named as at the firing: the identifier may be gone now)
                Some(n) => match snap.as_ref() {
                    Some(sn) => sn.gname(n),
                    None => self.k.gname(n),
                },
                None => w.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ");
        // (Soar runs it during the firing: a `print` sees working memory as
        // it was then; other commands act on the agent as it is)
        let mut argv: Vec<String> = c.split_whitespace().map(String::from).collect();
        if !argv.is_empty() {
            self.expand_alias(&mut argv);
        }
        let r = match snap.as_mut() {
            Some(sn) if argv.first().map(String::as_str) == Some("print") => {
                std::mem::swap(&mut self.k, sn);
                let r = self.execute(&c);
                std::mem::swap(&mut self.k, sn);
                r
            }
            _ => self.execute(&c),
        };
        self.out = saved;
        r
    }

    /// The `log` and `trace` right-hand-side functions (`log_rhs_function_code`,
    /// `trace_rhs_function_code`): the arguments after the channel, printed as `write` prints
    /// them, if the channel (log) or trace setting (trace) is on.
    fn log_trace_fn(&mut self, f: &str, vs: &[crate::sym::Sym], mut snap: Option<&mut crate::kernel::Kernel>) {
        use crate::agent::trace::*;
        use crate::sym::Sym;
        let ch = match &vs[0] {
            Sym::Int(i) => Some(i.get()),
            _ => None,
        };
        let (lo, hi) = if f == "log" { (1, 100) } else { (0, 5) };
        let Some(ch) = ch.filter(|c| (lo..=hi).contains(c)) else {
            let y = match &vs[0] {
                Sym::Id(n) => self.k.gname(*n),
                x => x.to_soar(),
            };
            let m = if f == "log" {
                format!("Error: First argument of agent's (log) rhs-function must be an integer channel number between 1 and 100.  {} is invalid.\n", y)
            } else {
                format!("Error: First argument of agent's (trace) rhs-function must be an integer trace level between 0 and 5.  {} is invalid.\n", y)
            };
            if self.col != 0 {
                self.print("\n");
            }
            self.print(&m);
            return;
        };
        let on = if f == "log" {
            !self.output_params.logs_off.contains(&(ch as usize))
        } else {
            // (`trace_settings[ch]`: 1 decisions, 2 phases, 3–5 firings of user rules,
            // default rules and chunks)
            match ch {
                1 => self.trace >= 1,
                2 => self.k.tr_on(TR_PHASES),
                3 => self.k.tr_on(TR_FIRINGS),
                4 => self.k.tr_on(TR_FIRE_DEFAULT),
                5 => self.k.tr_on(TR_FIRE_JUST),
                _ => false,
            }
        };
        if !on {
            return;
        }
        let mut s = String::new();
        for v in &vs[1..] {
            match v {
                // (a `cmd` argument gives the command's result, as in `write`)
                Sym::Str(t) if t.starts_with('\u{2}') => {
                    let r = self.rhs_cmd(&t[1..], snap.as_deref_mut());
                    s.push_str(&r);
                }
                Sym::Str(t) => s.push_str(t),
                Sym::Id(n) => s.push_str(&self.k.gname(*n)),
                x => s.push_str(&x.to_soar()),
            }
        }
        self.print(&s);
        self.xml.object("rhs_write", "string", &s);
    }

    /// Run the XML parts of a trace line into the XML trace.
    pub(crate) fn xml_parts(&mut self, parts: &[TP]) {
        for p in parts {
            match p {
                TP::XB(t) => self.xml.begin(t),
                TP::XE => self.xml.end(),
                TP::XA(k, v) => self.xml.att(k, v),
                TP::XS(k, y) => {
                    let v = self.k.sname(y);
                    self.xml.att(k, &v);
                }
                TP::XP(k, n) => {
                    let n = n.clone();
                    self.xml.att(k, &crate::sym::Sym::Str(crate::sym::IStr::from(n)).to_soar());
                }
                TP::XT(k, ps) => {
                    let mut s = String::new();
                    for q in ps {
                        match q {
                            TP::L(t) => s.push_str(t),
                            TP::S(y) => s.push_str(&self.k.sname(y)),
                            TP::Prod(n) => s.push_str(&crate::sym::Sym::Str(crate::sym::IStr::from(n.clone())).to_soar()),
                            _ => {}
                        }
                    }
                    self.xml.att(k, &s);
                }
                _ => {}
            }
        }
    }

    /// `AgentSML::FireSimpleXML`: a line printed and sent as `<message>`.
    pub fn simple_xml(&mut self, m: &str) {
        self.print(m);
        self.xml.object("message", "string", m);
    }

    /// `xml_invoke_callback`: the XML trace so far, as a message for its listeners.
    pub fn xml_flush(&mut self) {
        if !self.xml.is_empty() {
            let e = self.xml.take();
            if self.xml_on {
                self.xml_msgs.push(e.to_xml());
            }
        }
    }
}

/// `stats --max`: the most working-memory changes and firings in one decision cycle (value,
/// cycle), and the counts where the current cycle began.
#[derive(Clone, Debug, Default)]
pub struct MaxStats {
    pub wm: (u64, u64),
    pub fire: (u64, u64),
    pub start_wm: u64,
    pub start_fire: u64,
}

impl Agent {
    /// Print something of a justification: its identifiers as their names, its conditions in
    /// the order they were built.
    pub(crate) fn with_id_names<T>(&self, p: &crate::syntax::Production, f: impl FnOnce(&Self) -> T) -> T {
        // (its identifiers print as their names)
        let mut ids = std::collections::HashMap::new();
        let mut note = |t: &crate::syntax::Test| {
            for x in t {
                if let crate::syntax::STest::Const(crate::sym::Sym::Id(g)) = x {
                    ids.insert(*g, self.k.gname(*g));
                }
            }
        };
        for c in &p.conds {
            let pats: Vec<&crate::syntax::Pat> = match c {
                crate::syntax::Cond::Pos(q) => vec![q],
                crate::syntax::Cond::Neg(qs) => qs.iter().collect(),
                crate::syntax::Cond::Ncc(qs, ns) => qs.iter().chain(ns.iter().flatten()).collect(),
                crate::syntax::Cond::Nccg(ns) => ns.iter().flat_map(|(_, qs)| qs.iter()).collect(),
            };
            for q in pats {
                note(&q.id);
                note(&q.attr);
                note(&q.val);
            }
        }
        for a in &p.acts {
            let rv = match a {
                crate::syntax::Action::Make(_, x, y) | crate::syntax::Action::Remove(_, x, y) => vec![x.clone(), y.clone()],
                crate::syntax::Action::Pref(_, o, _, r, _) => std::iter::once(o.clone()).chain(r.iter().cloned()).collect(),
                _ => vec![],
            };
            for v in rv {
                if let crate::syntax::RVal::Sym(crate::sym::Sym::Id(g)) = v {
                    ids.insert(g, self.k.gname(g));
                }
            }
        }
        crate::sym::ID_NAMES.with(|m| *m.borrow_mut() = ids);
        super::prodprint::AS_BUILT.with(|a| *a.borrow_mut() = true);
        let t = f(self);
        super::prodprint::AS_BUILT.with(|a| *a.borrow_mut() = false);
        crate::sym::ID_NAMES.with(|m| m.borrow_mut().clear());
        t
    }

    /// A justification as `print_production` prints it (`:justification ;# not reloadable`).
    pub(crate) fn justification_text(&self, name: &str) -> String {
        let p = match self.k.just_print.iter().rev().find(|p| p.name == name) {
            Some(p) => std::borrow::Cow::Borrowed(p),
            None => match self.k.live_justification(name) {
                Some(i) => std::borrow::Cow::Owned(self.k.justification_production(i)),
                None => return String::new(),
            },
        };
        let p = &*p;
        let t = self.with_id_names(p, |a| a.production_text(p, false));
        match t.find('\n') {
            Some(k) => format!("{}    :justification ;# not reloadable\n{}", &t[..k + 1], &t[k + 1..]),
            None => t,
        }
    }
}
