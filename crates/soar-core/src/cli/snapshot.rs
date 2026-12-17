//! `snapshot`: copies of the agent kept by decision, so that a debugger can step back.
//!
//! Soar 9.6.6 has no such command. A debugger that runs the kernel in its own process can copy
//! the kernel itself; one that talks to `soar-sml` over SML cannot, so the kernel keeps the
//! copies and restores one when asked.
//!
//! ```text
//! snapshot                         settings and the decisions that have a snapshot
//! snapshot --on [--every N] [--keep N]
//!                                  take snapshots during runs: where each run starts (or
//!                                  after a command changed the agent) and at the end of every
//!                                  Nth decision; keep at most N, thinning the older ones
//! snapshot --off                   stop, and drop the snapshots
//! snapshot --take                  a snapshot now
//! snapshot --list                  the decisions that have a snapshot, oldest first
//! snapshot --restore D             the agent as it was at the end of decision D: the latest
//!                                  snapshot at or before D is copied back and run on, without
//!                                  trace or events, to D; later snapshots are dropped
//! snapshot --clear                 drop the snapshots
//! ```
//!
//! A snapshot copies what a run depends on: the kernel (working memory, preferences, the rete,
//! the random-number generator), the rule-ordering data, production memory and the run
//! counters. Settings the user chose (trace, print depth, aliases) and the host's hooks stay as
//! they are. Input an SML client added between snapshots is not replayed: a restore that runs on
//! from an earlier snapshot reaches decision D with the input of that snapshot. (New input does
//! not make a run take a new snapshot where it starts, so that a client that runs one decision
//! at a time with new input each time does not copy the kernel at every decision.)

use super::run::{RunEv, RunPos};
use super::Agent;
use crate::agent::St;
use crate::kernel::Kernel;
use crate::sym::Wme;

/// What a snapshot holds.
#[derive(Clone)]
pub struct SnapState {
    k: Kernel,
    ord: St,
    pm: Vec<super::PmRule>,
    last_dc: u64,
    last_fc: u64,
    dec_phases: u64,
    out_gen: u64,
    out_nil: u64,
    cli_adds: u64,
    cli_wmes: Vec<Wme>,
    last_out: Vec<Wme>,
    in_phase: bool,
    maxs: super::run::MaxStats,
    pending_out: bool,
    defer_out: bool,
    /// The process's random-number generator, when the agent draws from it (soar-sml and
    /// the embedding interface): the kernel copy shares it rather than holds it.
    process_rng: Option<(Vec<u32>, usize)>,
}

impl SnapState {
    fn of(a: &Agent) -> SnapState {
        let mut k = a.k.clone();
        k.events.clear();
        k.cmd_snaps.clear();
        SnapState {
            k,
            ord: a.ord.clone(),
            pm: a.pm.clone(),
            last_dc: a.last_dc,
            last_fc: a.last_fc,
            dec_phases: a.dec_phases,
            out_gen: a.out_gen,
            out_nil: a.out_nil,
            cli_adds: a.cli_adds,
            cli_wmes: a.cli_wmes.clone(),
            last_out: a.last_out.clone(),
            in_phase: a.in_phase,
            maxs: a.maxs.clone(),
            pending_out: a.pending_out,
            defer_out: a.defer_out,
            process_rng: a.k.rstate.rng.shared.as_ref().map(|p| p.lock().unwrap_or_else(|e| e.into_inner()).clone()),
        }
    }

    fn put(&self, a: &mut Agent) {
        // (the host's hooks into the kernel stay the agent's own)
        let pre_input = a.k.pre_input.take();
        let ext_rhs = a.k.ext_rhs.take();
        // (two settings the user chose stay as they are too: the cheaper update of identifier
        // levels, and the index for joins on a value, which a restored kernel must keep if the
        // reorderer goes on placing such joins)
        let (fast_levels, value_hash) = (a.k.fast_levels, a.k.rete_value_hash);
        a.k = self.k.clone();
        a.k.pre_input = pre_input;
        a.k.ext_rhs = ext_rhs;
        a.k.fast_levels = fast_levels;
        if value_hash {
            a.k.rete_value_hash_on();
        }
        a.ord = self.ord.clone();
        a.pm = self.pm.clone();
        a.last_dc = self.last_dc;
        a.last_fc = self.last_fc;
        a.dec_phases = self.dec_phases;
        a.out_gen = self.out_gen;
        a.out_nil = self.out_nil;
        a.cli_adds = self.cli_adds;
        a.cli_wmes = self.cli_wmes.clone();
        a.last_out = self.last_out.clone();
        a.in_phase = self.in_phase;
        a.maxs = self.maxs.clone();
        a.pending_out = self.pending_out;
        a.defer_out = self.defer_out;
        a.tt_cache.replace(None);
        if let (Some(p), Some(saved)) = (&a.k.rstate.rng.shared, &self.process_rng) {
            *p.lock().unwrap_or_else(|e| e.into_inner()) = saved.clone();
        }
    }
}

/// An agent's snapshots, oldest first.
#[derive(Default)]
pub struct Snapshots {
    /// Snapshots are taken during runs.
    pub on: bool,
    /// A snapshot at the end of every this many decisions.
    pub every: u64,
    /// At most this many are kept.
    pub keep: usize,
    /// A command changed the agent since the last snapshot.
    pub dirty: bool,
    /// A restore is running on to its decision.
    replaying: bool,
    list: Vec<(u64, SnapState)>,
}

impl Snapshots {
    pub fn new() -> Snapshots {
        Snapshots { on: false, every: 1, keep: 200, dirty: true, replaying: false, list: vec![] }
    }

    /// The decisions that have a snapshot, oldest first.
    pub fn decisions(&self) -> Vec<u64> {
        self.list.iter().map(|(d, _)| *d).collect()
    }

    fn has(&self, d: u64) -> bool {
        self.list.iter().any(|(s, _)| *s == d)
    }

    fn take(&mut self, a: &Agent) {
        let d = a.dec_phases;
        self.list.retain(|(s, _)| *s != d);
        let i = self.list.partition_point(|(s, _)| *s < d);
        self.list.insert(i, (d, SnapState::of(a)));
        self.dirty = false;
        if self.list.len() > self.keep.max(2) {
            // (thin the older half: keep its first, drop every other one)
            let half = self.list.len() / 2;
            let mut i = 0;
            self.list.retain(|_| {
                let keep = i == 0 || i >= half || i % 2 == 0;
                i += 1;
                keep
            });
        }
    }
}

/// Commands that leave the agent's state as it is: no new snapshot is needed after them.
fn read_only(cmd: &str, argv: &[String]) -> bool {
    match cmd {
        "print" | "echo" | "help" | "stats" | "pwd" | "dirs" | "ls" | "cd" | "pushd" | "popd" | "alias" | "trace"
        | "output" | "preferences" | "snapshot" | "run" => true,
        "soar" => matches!(argv.get(1).map(String::as_str), None | Some("version") | Some("stop") | Some("timers")),
        "production" => matches!(
            argv.get(1).map(String::as_str),
            Some("matches") | Some("find") | Some("firing-counts") | Some("memory-usage") | Some("watch") | Some("break")
        ),
        _ => false,
    }
}

impl Agent {
    /// Before a command runs: one that may change the agent marks the snapshots out of date,
    /// so the next run takes a new one where it starts.
    pub(crate) fn snap_note_command(&mut self, cmd: &str, argv: &[String]) {
        if self.snaps.on && !read_only(cmd, argv) {
            self.snaps.dirty = true;
        }
    }

    /// A run event's snapshot: where a run starts, and at the end of every Nth decision.
    pub(crate) fn snap_on_event(&mut self, e: &RunEv) {
        if !self.snaps.on {
            return;
        }
        match e {
            RunEv::Start => {
                if self.snaps.dirty || !self.snaps.has(self.dec_phases) {
                    let mut s = std::mem::take(&mut self.snaps);
                    s.take(self);
                    self.snaps = s;
                }
            }
            RunEv::AfterOutput => {
                let every = self.snaps.every.max(1);
                if self.dec_phases % every == 0 && !self.snaps.has(self.dec_phases) {
                    let mut s = std::mem::take(&mut self.snaps);
                    s.take(self);
                    self.snaps = s;
                }
            }
            // (`init-soar` starts the decisions again)
            RunEv::Reinit if !self.snaps.replaying => {
                self.snaps.list.clear();
                self.snaps.dirty = true;
            }
            _ => {}
        }
    }

    /// `snapshot`.
    pub fn cmd_snapshot(&mut self, argv: &[String]) -> Result<String, String> {
        let mut i = 1;
        let num = |i: usize, what: &str| -> Result<u64, String> {
            argv.get(i).and_then(|x| x.parse::<u64>().ok()).ok_or_else(|| format!("snapshot: {} needs a number.", what))
        };
        if argv.len() == 1 {
            let ds = self.snaps.decisions();
            let ds: Vec<String> = ds.iter().map(|d| d.to_string()).collect();
            return Ok(format!(
                "Snapshots are {} (every {} decisions, keep {}).\nDecisions with a snapshot: {}\n",
                if self.snaps.on { "on" } else { "off" },
                self.snaps.every.max(1),
                self.snaps.keep,
                if ds.is_empty() { "none".to_string() } else { ds.join(" ") }
            ));
        }
        match argv[1].as_str() {
            "--on" | "-o" => {
                i += 1;
                while i < argv.len() {
                    match argv[i].as_str() {
                        "--every" | "-e" => {
                            self.snaps.every = num(i + 1, "--every")?.max(1);
                            i += 2;
                        }
                        "--keep" | "-k" => {
                            self.snaps.keep = (num(i + 1, "--keep")? as usize).max(2);
                            i += 2;
                        }
                        x => return Err(format!("snapshot: unknown option {}.", x)),
                    }
                }
                self.snaps.on = true;
                self.snaps.dirty = true;
                Ok(String::new())
            }
            "--off" => {
                self.snaps.on = false;
                self.snaps.list.clear();
                Ok(String::new())
            }
            "--clear" | "-c" => {
                self.snaps.list.clear();
                self.snaps.dirty = true;
                Ok(String::new())
            }
            "--take" | "-t" => {
                let mut s = std::mem::take(&mut self.snaps);
                s.take(self);
                self.snaps = s;
                Ok(format!("{}\n", self.dec_phases))
            }
            "--list" | "-l" => {
                let ds: Vec<String> = self.snaps.decisions().iter().map(|d| d.to_string()).collect();
                Ok(format!("{}\n", ds.join(" ")))
            }
            "--restore" | "-r" => {
                let d = num(2, "--restore")?;
                self.snap_restore(d).map(|d| format!("{}\n", d))
            }
            x => Err(format!("snapshot: unknown option {}.", x)),
        }
    }

    /// The agent as it was at the end of decision `d` (where its output phase ends and the next
    /// input phase would begin).
    pub fn snap_restore(&mut self, d: u64) -> Result<u64, String> {
        let now = self.dec_phases;
        if d > now || (d == now && self.pos() != RunPos::Input) {
            return Err(format!("snapshot: decision {} has not ended yet (the agent is at {}).", d, now));
        }
        let from = match self.snaps.list.iter().rev().find(|(s, _)| *s <= d) {
            Some((s, snap)) => {
                let (s, snap) = (*s, snap.clone());
                snap.put(self);
                s
            }
            None => return Err(format!("snapshot: no snapshot at or before decision {}.", d)),
        };
        self.snaps.list.retain(|(x, _)| *x <= d);
        self.snaps.dirty = false;
        // (run on quietly: no trace, no XML, no host events, nothing in the log)
        let hook = self.run_hook.take();
        let log = self.log_file.take();
        let (trace, tflags, xml_on) = (self.trace, self.k.tflags, self.xml_on);
        let saved_out = std::mem::take(&mut self.out);
        self.trace = 0;
        self.k.tflags = 0;
        self.xml_on = false;
        self.xml.off = true;
        self.k.stop_soar = false;
        self.snaps.replaying = true;
        if from < d {
            let _ = self.execute(&format!("run -d {}", d - from));
        }
        // (on to the end of the decision's cycle: a run by decisions stops before apply)
        for _ in 0..8 {
            if self.pos() == RunPos::Input || self.k.system_halted {
                break;
            }
            let _ = self.execute("run -p 1");
        }
        self.snaps.replaying = false;
        self.k.events.clear();
        self.k.cmd_snaps.clear();
        self.xml_msgs.clear();
        self.print_xml.clear();
        self.out = saved_out;
        self.trace = trace;
        self.k.tflags = tflags;
        self.xml_on = xml_on;
        self.xml.off = !xml_on;
        self.log_file = log;
        self.run_hook = hook;
        let reached = self.dec_phases;
        if reached != d {
            return Err(format!("snapshot: the run from decision {} stopped at {}, not {}.", from, reached, d));
        }
        Ok(reached)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = r#"
sp {init (state <s> ^superstate nil -^count) --> (<s> ^operator <o> + =) (<o> ^name init)}
sp {apply-init (state <s> ^operator.name init) --> (<s> ^count 0)}
sp {propose-a (state <s> ^count <n>) --> (<s> ^operator <o> + =) (<o> ^name a ^n <n>)}
sp {propose-b (state <s> ^count <n>) --> (<s> ^operator <o> + =) (<o> ^name b ^n <n>)}
sp {apply (state <s> ^operator <o> ^count <n>) (<o> ^n <n> ^name <nm>)
   --> (<s> ^count <n> - (+ <n> 1) ^seen (concat <nm> (rand-int 1000)))}
"#;

    fn agent() -> Agent {
        let mut a = Agent::new();
        for r in RULES.split("\nsp ").filter(|r| !r.trim().is_empty()) {
            let r = if r.trim_start().starts_with("sp ") { r.to_string() } else { format!("sp {}", r) };
            let _ = a.execute(&r);
        }
        let _ = a.execute("watch 0");
        a
    }

    fn state(a: &mut Agent) -> String {
        // (the line breaks depend on the print column)
        a.execute("print --depth 2 s1").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn restore_replays_exactly() {
        let mut a = agent();
        let _ = a.execute("snapshot --on --every 5");
        let _ = a.execute("run 12 -d");
        // (at the end of decision 12)
        while a.pos() != RunPos::Input {
            let _ = a.execute("run -p 1");
        }
        let at12 = state(&mut a);
        let _ = a.execute("run 12 -d");
        let at24 = state(&mut a);
        assert!(at12 != at24);
        assert_eq!(a.execute("snapshot --restore 12").trim(), "12");
        assert_eq!(state(&mut a), at12);
        // (the random-number generator was restored too: the same decisions follow)
        let _ = a.execute("run 12 -d");
        assert_eq!(state(&mut a), at24);
        // (no snapshot after the restored decision survives the restore)
        let _ = a.execute("snapshot --restore 3");
        assert!(a.snaps.decisions().iter().all(|d| *d <= 3));
        // (`init-soar` drops them)
        let _ = a.execute("init-soar");
        assert!(a.snaps.decisions().is_empty());
    }

    #[test]
    fn restore_replays_the_process_generator() {
        let mut a = agent();
        a.k.rstate.rng.join_process();
        let _ = a.execute("snapshot --on --every 5");
        let _ = a.execute("run 12 -d");
        while a.pos() != RunPos::Input {
            let _ = a.execute("run -p 1");
        }
        let _ = a.execute("run 12 -d");
        let at24 = state(&mut a);
        assert_eq!(a.execute("snapshot --restore 12").trim(), "12");
        let _ = a.execute("run 12 -d");
        assert_eq!(state(&mut a), at24);
    }

    #[test]
    fn command_after_snapshot_takes_a_new_one() {
        let mut a = agent();
        let _ = a.execute("snapshot --on");
        let _ = a.execute("run 3 -d");
        let _ = a.execute("sp {extra (state <s> ^count 4) --> (<s> ^four yes)}");
        assert!(a.snaps.dirty);
        let _ = a.execute("run 3 -d");
        assert!(!a.snaps.dirty);
        let _ = a.execute("print s1");
        assert!(!a.snaps.dirty);
    }
}
