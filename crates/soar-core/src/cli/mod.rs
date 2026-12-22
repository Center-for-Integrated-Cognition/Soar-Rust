//! The user command set (Soar 9.6.6 `Core/CLI`): an agent driven by command lines, with
//! Soar's command names, default aliases, partial matching of command names and output
//! formats. Commands for excluded features (chunking, RL, episodic memory, WMA, SVS) are
//! parsed and answer with a warning; commands about C++ internals report unsupported.

pub mod names;
pub mod print;
pub mod run;
pub mod trace;
pub mod opts;
pub mod loadsave;
pub mod excluded;
pub mod explaincmd;
pub mod rlcmd;
pub mod wmacmd;
pub mod epmemcmd;
pub mod chunkcmd;
pub mod svscmd;
pub mod debug;
pub mod visualize;
mod vizcolors;
pub mod wm;
pub mod production;
pub mod pfind;
pub mod prefs;
pub mod prodprint;
pub mod smemcli;
pub mod smemcmd;
pub mod soarcmd;
pub mod gp;
pub mod output;
pub mod fs;
pub mod help_text;
pub mod source;
pub mod decide;
pub mod snapshot;

use crate::agent::St;
use crate::kernel::Kernel;
use crate::loader;
use crate::session::{self, Built, DbDir};
use crate::sym::Wme;
use crate::syntax::Production;

/// The commands Soar 9.6.6 registers (`cli_CommandLineInterface.cpp`), in its map's order.
pub const COMMANDS: [&str; 32] = [
    "alias", "cd", "chunk", "debug", "decide", "dirs", "echo", "epmem", "explain", "gp", "help", "learn", "load", "ls",
    "output", "popd", "preferences", "print", "production", "pushd", "pwd", "rl", "run", "save", "smem", "soar", "sp",
    "stats", "svs", "trace", "visualize", "wm",
];

/// The default aliases (`cli_Aliases.h`), in the order Soar defines them.
pub const DEFAULT_ALIASES: &[&str] = &[
    "? help", "a alias", "aw wm add", "chdir cd", "ctf output command-to-file", "d run -d", "dir ls", "e run -e",
    "ex production excise", "fc production firing-counts", "gds_print print --gds", "inds decide indifferent-selection",
    "init soar init", "interrupt soar stop", "is soar init", "man help", "p print", "pc print --chunks", "ps print --stack",
    "pw production watch", "quit exit", "r run", "rn load rete-network", "rw wm remove", "s run 1",
    "set-default-depth output print-depth", "ss soar stop", "st stats", "step run -d", "stop soar stop", "topd pwd",
    "un alias -r", "varprint print -v -d 100", "w trace", "wmes print -depth 0 -internal", "cs chunk stats",
    "c explain chunk", "ef explain formation", "ei explain identities", "es explain stats", "i explain instantiation",
    "wt explain wm-trace", "et explain explanation-trace", "unalias alias -r",
    "indifferent-selection decide indifferent-selection", "numeric-indifferent-mode decide numeric-indifferent-mode",
    "predict decide predict", "select decide select", "srand decide srand", "replay-input load percepts",
    "rete-net load rete-network", "load-library load library", "source load file", "capture-input save percepts",
    "pbreak production break", "excise production excise", "production-find production find",
    "firing-counts production firing-counts", "matches production matches", "memories production memory-usage",
    "multi-attributes production optimize-attribute", "pwatch production watch", "add-wme wm add", "wma wm activation",
    "remove-wme wm remove", "watch-wmes wm watch", "allocate debug allocate", "internal-symbols debug internal-symbols",
    "port debug port", "time debug time", "init-soar soar init", "stop-soar soar stop", "gp-max soar max-gp",
    "max-dc-time soar max-dc-time", "max-elaborations soar max-elaborations", "max-goal-depth soar max-goal-depth",
    "max-memory-usage soar max-memory-usage", "max-nil-output-cycles soar max-nil-output-cycles",
    "set-stop-phase soar stop-phase", "soarnews soar", "cli soar tcl", "tcl soar tcl", "timers soar timers",
    "version soar version", "waitsnc soar wait-snc", "chunk-name-format chunk naming-style", "max-chunks chunk max-chunks",
    "clog output log", "command-to-file output command-to-file", "default-wme-depth output print-depth",
    "echo-commands output echo-commands", "verbose trace -A", "warnings output warnings", "watch trace",
];

/// An agent ending closes its episodic store (a file database is written then).
impl Drop for Agent {
    fn drop(&mut self) {
        self.k.ep_close();
    }
}

/// An agent driven by commands.
pub struct Agent {
    /// The Soar kernel the commands drive.
    pub k: Kernel,
    /// What orders a rule's conditions (`St::rete_order_of`: symbol ranks, multi-attribute
    /// declarations) and the rules' command-line flags (`production watch`/`break`,
    /// `:interrupt`), kept as the specification port keeps them.
    pub ord: St,
    /// A spare ordering state, swapped in while the kernel borrows `ord` (Soar-RL templates).
    pub ord_spare: Option<Box<St>>,
    pub pm: Vec<PmRule>,
    pub built: Option<Built>,
    pub db: DbDir,
    /// Soar's trace level (`trace N`, 0–5); 1 by default.
    pub trace: u32,
    /// The individual trace settings.
    pub tset: trace::TraceSet,
    /// The default print depth (`output print-depth`).
    pub print_depth: i64,
    /// The column of the print stream (Soar wraps printed augmentations at 80 columns, counting
    /// from where the previous output ended).
    pub col: usize,
    /// Column stops of the explainer's and chunker's output (`m_column_indent`: a command
    /// keeps the ones it does not set).
    pub(crate) stops: [usize; 10],
    /// The files rules were sourced from (`PmRule::file`).
    pub(crate) src_files: Vec<std::sync::Arc<str>>,
    /// `visualize`'s settings.
    pub(crate) viz: visualize::Viz,
    /// `preferences`' source detail for this call (`print_preference_and_source`).
    pub pref_src: Option<u8>,
    /// `timers_kernel` and `timers_cpu` (seconds, wall clock): the kernel's phases, and the
    /// run commands.
    pub timer_kernel: f64,
    pub timer_total: f64,
    /// The structured result of the last command (`print`'s identifiers), for SML clients
    /// that ask for XML output.
    pub print_xml: Vec<crate::xml::XEl>,
    /// A run by phases, elaborations or outputs: the after-output update waits for the end of
    /// its scheduler step (`pending_out`).
    pub defer_out: bool,
    pub pending_out: bool,
    /// Aliases, kept sorted by name (a `std::map`).
    pub aliases: Vec<(String, Vec<String>)>,
    /// The decision count when the last run ended (`SoarDecider::last_dc`) and the firing count.
    pub last_dc: u64,
    pub last_fc: u64,
    /// Output to the print stream not yet returned.
    pub out: String,
    pub settings: Vec<String>,
    /// A proposal or application phase stopped between elaboration cycles (`run -e`).
    pub in_phase: bool,
    pub last_out: Vec<Wme>,
    /// While sourcing: the hash of each loaded rule's body (conditions and actions) to the
    /// names of rules with that hash (some may be stale), for the duplicate check.
    pub src_body_ix: std::collections::HashMap<u128, Vec<String>>,
    /// A file is being sourced command by command and a part of it has loaded.
    pub src_seq: bool,
    /// Nothing has been sourced yet, nor any typed command run whose state a first load's
    /// `configure_kernel` would overwrite (smem contents, max-elaborations, max-goal-depth,
    /// wait-snc, keep-all-top-oprefs): only such an agent takes the whole-file first load.
    pub fresh: bool,
    /// The agent a sourced file's settings commands are tried on first (`src_executes`).
    pub src_scratch: Option<Box<Agent>>,
    /// `production optimize-attribute --whole-file`: a sourced file's multi-attribute
    /// declarations apply to all of its rules (Soar: only to the rules after them).
    pub ma_first: bool,
    /// The rules the file being sourced added.
    pub src_added: std::collections::HashSet<String>,
    /// The last load's rules went to the kernel as they were parsed (`stream_first_load`).
    streamed: bool,
    /// Rules sourced since a file of the `source` last ended (`m_NumProductionsSourced`).
    pub src_pending: u64,
    /// The rules sourced, excised and ignored since a sourced file last ended (`source --all`).
    pub src_since: source::SrcCounts,
    /// The options of the `source` being run (`m_pSourceOptions`).
    pub src_opts: source::SrcOpts,
    /// The result an `init-soar` in a sourced file is writing over.
    pub src_over: Option<String>,
    /// The file being sourced is not the agent's first: its settings commands run as typed.
    pub src_live: bool,
    /// While sourcing: names that may be among the rules (a superset).
    pub src_names: std::collections::HashSet<String>,
    pub out_nil: u64,
    /// Decision phases run since the agent was made or reinitialized.
    pub dec_phases: u64,
    pub out_gen: u64,
    /// `stats --max`: the most working-memory changes and firings in one decision cycle,
    /// with the cycle, and the counts where the current cycle began.
    pub maxs: run::MaxStats,
    /// `stats --track`: each decision cycle's kernel time (usec), working-memory changes,
    /// firings and live Rete tokens, by cycle (Soar's stats database; None = not tracking).
    pub track: Option<std::collections::BTreeMap<u64, [u64; 4]>>,
    /// The kernel timer at the start of the tracked cycle.
    pub track_t0: f64,
    /// `stats --graph FN`: after each decision cycle, the live Rete token count goes to the
    /// host's right-hand-side function FN as a bar-chart value (the Java debugger's chart
    /// view: `addvalue <dc> <dc> tokens 1 <count>`).
    pub graph_fn: Option<String>,
    /// Elements added with `wm add` (they take timetags but are not counted as additions).
    pub cli_adds: u64,
    /// Elements added with `wm add`, kept as input until removed.
    pub cli_wmes: Vec<Wme>,
    /// The host's shared state when the agent is embedded (`crate::embed`).
    pub io: Option<crate::embed::IoRef>,
    /// The state of `load percepts` in an agent with no host.
    pub(crate) percept_io: Option<crate::embed::IoRef>,
    /// The host's handler for the update event (after every output phase).
    pub update_hook: Option<Box<dyn FnMut()>>,
    pub input_hook: Option<Box<dyn FnMut()>>,
    /// The host's agent events around `init-soar` (true before, false after).
    pub reinit_hook: Option<Box<dyn FnMut(bool)>>,
    /// The host asked the run to stop (`StopSelf`): it stops after the run's current step
    /// (SML's scheduler checks for interrupts between steps).
    pub stop_pending: bool,
    /// The pending stop is `soar stop` for every agent (`InterruptAllAgents`), not `--self`.
    pub stop_all: bool,
    /// Whether the last command line (`execute_parts`) failed (`GetLastCommandLineResult`).
    pub last_err: bool,
    /// `output log`'s open file (`m_pLogFile`); its name is `output_params.log`.
    pub log_file: Option<std::fs::File>,
    /// The agent's name, as the log writes it before each command line.
    pub agent_name: String,
    /// Command lines being run inside one another (`execute_parts`): only the outermost is
    /// logged, as `DoCommand` logs the line a client sent.
    pub exec_depth: u32,
    /// The XML trace being built (`xml_trace`), whether anyone listens to it, and the messages
    /// flushed for the listeners.
    pub xml: crate::xml::XmlTrace,
    pub xml_on: bool,
    pub xml_msgs: Vec<String>,
    /// The SML kernel's run events (`crate::cli::run::RunEv`), given the agent; `None` when
    /// nothing listens.
    pub run_hook: Option<Box<dyn FnMut(&mut Agent, run::RunEv)>>,
    /// Copies of the agent by decision, for stepping back (`snapshot`).
    pub snaps: snapshot::Snapshots,
    /// `set_interrupt_check_rate`: steps of the run scheduler between interrupt checks.
    pub interrupt_rate: u64,
    /// Whether a run is going on (`is_running`, and a `run` inside a run is refused).
    pub running: bool,
    pub run_forever: bool,
    pub sched_steps: u64,
    /// `decide select`: the identifier named (Soar keeps the text until a decision uses it).
    /// While sourcing: a copy of the semantic store that follows the file's `smem`
    /// commands, and the agent's symbols (for their messages).
    pub shadow: Option<(crate::smem::SMemDB, std::collections::HashSet<crate::sym::Sym>)>,
    /// The `smem` command's settings.
    pub smem_params: smemcmd::SMemParams,
    pub soar_params: soarcmd::SoarParams,
    pub output_params: output::OutputParams,
    /// `pushd`'s directory stack, most recent first.
    pub dir_stack: Vec<String>,
    /// Timetags of working memory as last read (for printing).
    pub tt_cache: std::cell::RefCell<Option<((u64, u64, u64, u64), std::collections::HashMap<Wme, u64>)>>,
}

impl Default for Agent {
    fn default() -> Self {
        Agent::new()
    }
}

/// A new kernel with its top state (`create_soar_agent` ends with `init_agent_memory`).
pub fn new_kernel() -> Kernel {
    let mut k = Kernel::new();
    k.rete_only = false;
    k.tflags = crate::kernel::trace::TR_DECISIONS;
    k.init_agent_memory();
    k.events.clear();
    k.cmd_now = Some(cmd_value);
    k
}

/// A `cmd` whose result is a value (`Kernel::cmd_now`): run on a copy of the kernel as it is
/// at the firing, with the command line's default settings. An identifier argument is passed
/// by its Soar name.
pub fn cmd_value(k: &Kernel, c: &str) -> String {
    let mut a = Agent::new();
    a.k = k.clone();
    a.k.events.clear();
    a.k.cmd_snaps.clear();
    let c: String = c
        .split(' ')
        .map(|w| match w.strip_prefix("#ID").and_then(|d| d.parse::<u64>().ok()) {
            Some(n) => k.gname(n),
            None => w.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ");
    a.execute(&c)
}

/// Split a command line into words (Soar's `soar::tokenizer`: whitespace separates words;
/// `"…"` and `{…}` group, `|…|` stays one word with its bars; `#` starts a comment).
pub fn tokenize(line: &str) -> Vec<String> {
    let cs: Vec<char> = line.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // (a word starting with `#` begins a comment that runs to the end of the line)
        if c == '#' {
            break;
        }
        let mut w = String::new();
        if c == '"' {
            i += 1;
            while i < cs.len() && cs[i] != '"' {
                if cs[i] == '\\' && i + 1 < cs.len() {
                    i += 1;
                }
                w.push(cs[i]);
                i += 1;
            }
            i += 1;
            out.push(w);
            continue;
        }
        if c == '{' {
            let mut depth = 0;
            i += 1;
            while i < cs.len() {
                if cs[i] == '{' {
                    depth += 1;
                } else if cs[i] == '}' {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                w.push(cs[i]);
                i += 1;
            }
            i += 1;
            out.push(w);
            continue;
        }
        let mut bar = false;
        while i < cs.len() && (bar || !cs[i].is_whitespace()) {
            // (`read_normal_word`: `#` ends the word and the line)
            if cs[i] == '#' && !bar {
                if !w.is_empty() {
                    out.push(w);
                }
                return out;
            }
            if cs[i] == '|' {
                bar = !bar;
            }
            w.push(cs[i]);
            i += 1;
        }
        out.push(w);
    }
    out
}

impl Agent {
    pub fn new() -> Agent {
        let mut aliases: Vec<(String, Vec<String>)> = vec![];
        for a in DEFAULT_ALIASES.iter() {
            let ws: Vec<String> = a.split(' ').map(|x| x.to_string()).collect();
            set_alias(&mut aliases, &ws);
        }
        Agent {
            k: new_kernel(),
            ord: St::init(),
            ord_spare: None,
            pm: vec![],
            built: None,
            db: DbDir::default(),
            trace: 1,
            tset: trace::TraceSet::default(),
            print_depth: 1,
            // (a new Soar 9.6.6 agent's print column is 18, counting from 1; measured through
            // SML, as the first wrapped print of a fresh agent shows)
            col: 17,
            stops: [0; 10],
            viz: Default::default(),
            src_files: vec![],
            pref_src: None,
            timer_kernel: 0.0,
            timer_total: 0.0,
            print_xml: vec![],
            defer_out: false,
            pending_out: false,
            tt_cache: Default::default(),
            shadow: None,
            smem_params: Default::default(),
            soar_params: Default::default(),
            output_params: Default::default(),
            dir_stack: vec![],
            aliases,
            last_dc: 0,
            last_fc: 0,
            out: String::new(),
            settings: vec![],
            in_phase: false,
            last_out: vec![],
            src_body_ix: Default::default(),
            src_seq: false,
            fresh: true,
            src_scratch: None,
            ma_first: std::env::var("KMAFIRST").map_or(true, |v| v != "0"),
            src_added: Default::default(),
            streamed: false,
            src_pending: 0,
            src_since: Default::default(),
            src_opts: Default::default(),
            src_over: None,
            src_live: false,
            src_names: Default::default(),
            out_nil: 0,
            dec_phases: 0,
            out_gen: 0,
            maxs: run::MaxStats::default(),
            track: None,
            track_t0: 0.0,
            graph_fn: None,
            cli_adds: 0,
            cli_wmes: vec![],
            io: None,
            percept_io: None,
            update_hook: None,
            input_hook: None,
            reinit_hook: None,
            stop_pending: false,
            stop_all: false,
            last_err: false,
            log_file: None,
            agent_name: "soar".into(),
            exec_depth: 0,
            xml: Default::default(),
            xml_on: false,
            xml_msgs: vec![],
            run_hook: None,
            snaps: snapshot::Snapshots::new(),
            interrupt_rate: 10,
            running: false,
            run_forever: false,
            sched_steps: 0,
        }
    }

    /// Write to the print stream, keeping track of the column.
    pub fn print(&mut self, s: &str) {
        // (`output enabled off`: nothing is printed, and the column is not moved)
        if s.is_empty() || !self.printing() {
            return;
        }
        self.out.push_str(s);
        match s.rfind('\n') {
            Some(k) => self.col = s[k + 1..].chars().count(),
            None => self.col += s.chars().count(),
        }
    }

    /// `start_fresh_line`.
    pub fn fresh_line(&mut self) {
        if self.col != 0 {
            self.print("\n");
        }
    }

    /// Run one command line; returns what it printed and its result text.
    /// A command line as SML's `ExecuteCommandLine` gives it: what it printed (the print
    /// events), and its result.
    /// A command line for the SML kernel (`HandleCommandLine`): what a run printed (the print
    /// event's), the result, and whether the command failed (`<error>`). A failure ends with
    /// "Error while sourcing file", as 9.6.6's does (not an unknown command).
    pub fn execute_sml(&mut self, line: &str) -> (String, String, bool) {
        self.print_xml.clear();
        self.xml.off = !self.xml_on;
        if crate::loader::brace_delta(line) > 0 {
            return (String::new(), "unexpected eof, unmatched opening brace\n".into(), true);
        }
        let mut argv = tokenize(line);
        if argv.is_empty() {
            return (String::new(), String::new(), false);
        }
        self.expand_alias(&mut argv);
        self.last_err = false;
        let (cmd, res) = match partial_match(&argv[0]) {
            Err(e) => return (std::mem::take(&mut self.out), format!("{}\n", e), true),
            Ok(cmd) => (cmd, self.dispatch(cmd, &argv)),
        };
        let mut o = std::mem::take(&mut self.out);
        let (r, err) = match res {
            // (a command that failed but gives its text as the result: `source`)
            Ok(r) => (r, self.last_err),
            Err(e) => {
                let mut r = e.clone();
                if !e.ends_with('\n') {
                    r.push('\n');
                }
                // (9.6.6's SML result for a failed command ends as a sourced one does: John
                // 2026-12-15, after CIC's report on 0.0.4)
                let fail = !e.starts_with("Warning: ");
                if fail {
                    r.push_str("Error while sourcing file\n");
                }
                (r, fail)
            }
        };
        if cmd == "run" {
            (o, r, err)
        } else {
            o.push_str(&r);
            (String::new(), o, err)
        }
    }

    /// A command line, and what it printed and gave (`CommandLineInterface::DoCommand`). With
    /// a log open, the outermost line goes to it as `NAME> LINE`, then what it printed and
    /// gave (the print events the command trapped and its result).
    pub fn execute_parts(&mut self, line: &str) -> (String, String) {
        let top = self.exec_depth == 0;
        if top {
            let head = format!("{}> {}\n", self.agent_name, line);
            self.log_write(&head);
        }
        self.exec_depth += 1;
        let (o, r) = self.execute_parts_inner(line);
        self.exec_depth -= 1;
        if top && self.log_file.is_some() {
            let t = format!("{}{}\n", o, r);
            self.log_write(&t);
        }
        (o, r)
    }

    /// Text to the open log file, if any.
    pub(crate) fn log_write(&mut self, t: &str) {
        if let Some(f) = self.log_file.as_mut() {
            use std::io::Write;
            let _ = f.write_all(t.as_bytes());
        }
    }

    fn execute_parts_inner(&mut self, line: &str) -> (String, String) {
        // (the XML trace is built only for a listener)
        self.xml.off = !self.xml_on;
        // (the tokenizer's own error: `Source` reports it alone)
        if crate::loader::brace_delta(line) > 0 {
            self.last_err = true;
            return (String::new(), "unexpected eof, unmatched opening brace\n".into());
        }
        let mut argv = tokenize(line);
        if argv.is_empty() {
            return (String::new(), String::new());
        }
        self.expand_alias(&mut argv);
        self.last_err = false;
        let res = match partial_match(&argv[0]) {
            // (an unknown command fails before the command runs, without the source error)
            Err(e) => {
                self.last_err = true;
                return (std::mem::take(&mut self.out), format!("{}\n", e));
            }
            Ok(cmd) => (cmd, self.dispatch(cmd, &argv)),
        };
        let (cmd, mut res) = res;
        if !self.printing() {
            if let Ok(r) = &res {
                if Self::printed_by_om(&argv, r) {
                    res = Ok(String::new());
                }
            }
        }
        let mut o = std::mem::take(&mut self.out);
        let r = match res {
            // a command's result is returned, not printed: the print stream's column stays
            Ok(r) => r,
            // (an error goes through `CommandLineInterface::Source`, which adds its own line)
            Err(e) => {
                let mut r = e.clone();
                if !e.ends_with('\n') {
                    r.push('\n');
                }
                if !e.starts_with("Warning: ") {
                    self.last_err = true;
                    r.push_str("Error while sourcing file\n");
                }
                r
            }
        };
        // (Soar's commands return what they print as their result; only a run prints, through
        // the print event, what the agent does)
        let r = if cmd == "run" {
            r
        } else {
            o.push_str(&r);
            std::mem::take(&mut o)
        };
        (o, r)
    }

    pub fn execute(&mut self, line: &str) -> String {
        self.print_xml.clear();
        let (mut o, r) = self.execute_parts(line);
        o.push_str(&r);
        o
    }

    /// `Aliases::Expand`.
    pub(crate) fn expand_alias(&self, argv: &mut Vec<String>) {
        if let Some((_, cmd)) = self.aliases.iter().find(|(n, _)| *n == argv[0]) {
            let mut v = cmd.clone();
            v.extend(argv.drain(1..));
            *argv = v;
        }
    }

    /// `soar stop` (`Interrupt(sml_STOP_AFTER_DECISION_CYCLE)`): a running agent stops when
    /// the run's current step ends.
    fn request_stop(&mut self, all: bool) {
        self.stop_all = all;
        if self.running {
            self.stop_pending = true;
        } else {
            self.k.stop_soar = true;
        }
    }

    pub(crate) fn dispatch(&mut self, cmd: &str, argv: &[String]) -> Result<String, String> {
        self.snap_note_command(cmd, argv);
        match cmd {
            "snapshot" => self.cmd_snapshot(argv),
            "alias" => self.cmd_alias(argv),
            "echo" => Ok(self.cmd_echo(argv)),
            "load" => self.cmd_load(argv),
            "save" => self.cmd_save(argv),
            "debug" => self.cmd_debug(argv),
            "visualize" => self.cmd_visualize(argv),
            "print" => self.cmd_print(argv),
            "run" => self.cmd_run(argv),
            "trace" => self.cmd_trace(argv),
            "soar" => self.cmd_soar(argv),
            "rete" => self.cmd_rete(argv),
            "levels" => self.cmd_levels(argv),
            "stats" if std::env::var("KMEM").is_ok() => Ok(self.k.mem_report()),
            "stats" => self.cmd_stats(argv),
            "wm" => self.cmd_wm(argv),
            "production" => self.cmd_production(argv),
            "preferences" => self.cmd_preferences(argv),
            "decide" => self.cmd_decide(argv),
            "sp" => self.cmd_sp(argv),
            "gp" => self.cmd_gp(argv),
            "output" => self.cmd_output(argv),
            "help" => self.cmd_help(argv),
            "cd" | "pwd" | "dirs" | "pushd" | "popd" | "ls" => self.cmd_fs(argv),
            "smem" => self.cmd_smem(argv),
            "rl" if cfg!(feature = "rl") => self.cmd_rl(argv),
            "epmem" if cfg!(feature = "epmem") => self.cmd_epmem(argv),
            "chunk" if cfg!(feature = "chunking") => self.cmd_chunk(argv),
            "explain" if cfg!(feature = "chunking") => self.cmd_explain(argv),
            "learn" if cfg!(feature = "chunking") => self.cmd_learn(argv),
            "svs" if cfg!(feature = "svs") => self.cmd_svs(argv),
            "chunk" | "learn" | "rl" | "epmem" | "svs" | "explain" => self.cmd_excluded(cmd, argv),
            _ => Err(format!("Warning: '{}' is not yet implemented in {}.\n", cmd, crate::PRODUCT)),
        }
    }

    /// `alias` (`-r` removes).
    fn cmd_alias(&mut self, argv: &[String]) -> Result<String, String> {
        let args: Vec<String> = argv[1..].to_vec();
        if args.is_empty() {
            if self.aliases.is_empty() {
                return Ok("No aliases found.".into());
            }
            let mut o = format!("{}\n{:^43}\n{}\n", "=".repeat(43), " Soar Aliases ", "=".repeat(43));
            for (n, c) in &self.aliases {
                o.push_str(&format!("{} = {}\n", n, c.join(" ")));
            }
            return Ok(o);
        }
        if args[0] == "-r" || args[0] == "--remove" {
            if args.len() != 2 {
                return Err("Expected alias to remove.".into());
            }
            if !self.aliases.iter().any(|(n, _)| *n == args[1]) {
                return Err(format!("Alias not found: {}", args[1]));
            }
            set_alias(&mut self.aliases, &args[1..2]);
            return Ok(String::new());
        }
        if args.len() == 1 {
            return match self.aliases.iter().find(|(n, _)| *n == args[0]) {
                Some((n, c)) => Ok(format!("{} = \"{}\"\n", n, c.join(" "))),
                None => Err(format!("Alias not found: {}", args[0])),
            };
        }
        set_alias(&mut self.aliases, &args);
        Ok(String::new())
    }

    /// `echo [--nonewline] words…`.
    fn cmd_echo(&mut self, argv: &[String]) -> String {
        let mut nl = true;
        let mut ws = vec![];
        for a in &argv[1..] {
            if a == "-n" || a == "--nonewline" {
                nl = false;
            } else {
                ws.push(a.clone());
            }
        }
        let mut s = ws.join(" ");
        if nl {
            s.push('\n');
        }
        s
    }

    /// `load file F` (`source`): load a program into a fresh agent, as soar-lean does with its
    /// whole file (rules, settings and load-time commands). A second `source` adds its rules.
    pub(crate) fn cmd_load_file(&mut self, argv: &[String]) -> Result<String, String> {
        let r = crate::sym::with_interning(|| crate::parse::with_parse_cache(|| self.cmd_load_file_inner(argv)));
        // (a `source` that fails before it starts says so as one that an error stopped does,
        // through SML too, and fails: `GetLastCommandLineResult` is false)
        let r = match r {
            Err(e) if !e.starts_with("Warning: ") => {
                self.last_err = true;
                Ok(format!("{}{}Error while sourcing file\n", e, if e.ends_with('\n') { "" } else { "\n" }))
            }
            r => r,
        };
        if env_flag("LOADPROF") {
            eprintln!("LOADPROF {} MB done", Self::heap_mb());
            if std::env::var("LOADPROF").as_deref() == Ok("3") {
                std::process::exit(0);
            }
            if std::env::var("LOADPROF").as_deref() == Ok("2") {
                let pm = std::mem::take(&mut self.pm);
                drop(pm);
                eprintln!("LOADPROF {} MB without pm", Self::heap_mb());
                let k = std::mem::replace(&mut self.k, crate::kernel::core::Kernel::new());
                drop(k);
                eprintln!("LOADPROF {} MB without kernel", Self::heap_mb());
                std::process::exit(0);
            }
        }
        r
    }

    fn cmd_load_file_inner(&mut self, argv: &[String]) -> Result<String, String> {
        let (file, opts) = source::load_file_args(argv)?;
        let file = &file;
        self.src_opts = opts;
        self.src_since = Default::default();
        let r = self.load_file_run(file);
        self.src_opts = Default::default();
        r
    }

    fn load_file_run(&mut self, file: &str) -> Result<String, String> {
        let mut out = String::new();
        let mut tot = source::SrcCounts::default();
        self.src_pending = 0;
        self.src_scratch = None;
        // (a file with commands that act on the agent, such as `run` or `print`, is sourced
        // command by command, as Soar does; otherwise the whole file loads at once)
        let ok = if self.src_has_exec(file, 0) {
            let dir = loader::path_parent(file).unwrap_or_else(|| ".".into());
            let mut dirs = (dir, vec![]);
            let r = self.seq_file(file, &mut dirs, &mut out, &mut tot);
            self.src_seq = false;
            r?
        } else {
            self.load_part(file, false, &mut out, &mut tot)?
        };
        self.src_scratch = None;
        // (no spare room left in the tables a load filled)
        self.pm.shrink_to_fit();
        self.k.shrink_tables();
        Self::source_total(&mut out, &tot, ok, self.src_opts);
        // (a source that an error stopped fails: `DoSource` returns false, so the client's
        // `GetLastCommandLineResult` is false; its text is the result as it stands)
        if !ok {
            self.last_err = true;
        }
        Ok(source::src_overwrite(out, self.src_over.take()))
    }

    /// Load `file` (or the part of it that `loader::with_override` gives) and add what
    /// sourcing it prints to `out`. Returns false when an error stopped the sourcing.
    pub(crate) fn load_part(&mut self, file: &str, seg: bool, out: &mut String, tot: &mut source::SrcCounts) -> Result<bool, String> {
        let r = self.load_part_inner(file, seg, out, tot);
        // (a later source keeps what this one made: its settings act as typed)
        self.fresh = false;
        r
    }

    fn load_part_inner(&mut self, file: &str, seg: bool, out: &mut String, tot: &mut source::SrcCounts) -> Result<bool, String> {
        let t0 = std::time::Instant::now();
        let lp = env_flag("LOADPROF");
        let (src, warnings) = loader::load_text(file)?;
        // (a first load adds each rule to the kernel as it is parsed, so the parsed rules are
        // never all held: the peak memory of loading a large rule set)
        self.streamed = false;
        let parsed = self.stream_first_load(&src);
        if self.streamed {
            self.streamed = false;
            if lp { eprintln!("LOADPROF {} MB streamed {:?}", Self::heap_mb(), t0.elapsed()); }
            let ok = self.load_tail(file, vec![], None, seg, out, tot);
            if lp { eprintln!("LOADPROF {} MB output {:?}", Self::heap_mb(), t0.elapsed()); }
            return Ok(ok);
        }
        let mut ld = loader::load_parsed(src, warnings, parsed);
        if lp { eprintln!("LOADPROF {} MB load {:?}", Self::heap_mb(), t0.elapsed()); }
        let b = session::build_with(&ld.src, &self.settings, &self.db, ld.prods.take())?;
        if lp { eprintln!("LOADPROF {} MB build {:?}", Self::heap_mb(), t0.elapsed()); }
        let before: Vec<crate::parse::SrcInfo> = self.pm.iter().map(|q| q.info()).collect();
        // (a rule whose conditions and actions match a rule the agent already holds under
        // another name is ignored, as `add_production_to_rete` does; a file's own duplicates
        // are gone already)
        let mut dups: std::collections::HashSet<String> = Default::default();
        if !before.is_empty() {
            let newn: std::collections::HashSet<&str> = b.pm.iter().map(|p| p.name.as_str()).collect();
            let mut have: std::collections::HashMap<u128, &str> = Default::default();
            for q in &before {
                if !newn.contains(q.name.as_str()) {
                    have.entry(q.body).or_insert(q.name.as_str());
                }
            }
            for p in &b.pm {
                match have.get(&crate::parse::body_key_of(p)) {
                    Some(n) if *n != p.name => {
                        dups.insert(p.name.clone());
                    }
                    _ => {}
                }
            }
        }
        let mut b = b;
        if !dups.is_empty() {
            b.pm.retain(|p| !dups.contains(&p.name));
        }
        let added: Vec<String> = b.pm.iter().map(|p| p.name.clone()).collect();
        let first = self.fresh && self.pm.is_empty() && !self.src_seq;
        self.src_live = !first;
        if first {
            // (soar-lean's whole-file model: the file's settings apply to the agent)
            self.ord = b.st.clone();
            self.configure_kernel(&b.st);
        } else {
            self.ord.note_constants(&b.st.sym_rank);
        }
        for n in &added {
            self.prod_loaded(n, true);
        }
        // (Soar orders each rule with the multi-attribute declarations made before it)
        let init = if first { vec![] } else { self.ord.multi.clone() };
        self.rete_from_src(&ld.src);
        let (byp, fin) = crate::config::multi_attributes_by_prod(&ld.src, &init);
        for p in &b.pm {
            // (`multi-attributes --whole-file on`: every rule of the file is ordered with all
            // of the file's declarations)
            if self.ma_first {
                self.ord.pmulti.remove(&p.name);
                continue;
            }
            if let Some(m) = byp.get(&p.name) {
                if **m != fin {
                    self.ord.pmulti.insert(p.name.clone(), m.clone());
                } else {
                    self.ord.pmulti.remove(&p.name);
                }
            }
        }
        self.ord.multi = fin;
        let names: std::collections::HashSet<&str> = added.iter().map(|n| n.as_str()).collect();
        self.pm.retain(|q| !names.contains(q.name.as_str()));
        self.src_added = added.iter().cloned().collect();
        // (the built agent itself is not kept: its rules move to `pm`, its settings went into
        // `ord` and the kernel)
        if lp { eprintln!("LOADPROF {} MB multi {:?}", Self::heap_mb(), t0.elapsed()); }
        // (the smem commands of a first load look at the rules' symbols: those rules are kept
        // whole until the store starts; production memory is just the file's rules then)
        let cfg = if before.is_empty() { crate::config::smem_config(&ld.src).ok() } else { None };
        let keep = cfg.as_ref().is_some_and(|c| !c.ops.is_empty());
        let mut added = vec![];
        for mut p in b.pm {
            // (a rule that `pm` keeps as text gives its conditions to the kernel)
            if !keep && p.src.0.is_some() && !env_flag("KPMFULL") && !env_flag("KPMCHK") {
                if p.src.1 == 0 {
                    p.src.1 = crate::parse::body_key_of(&p);
                }
                let conds = std::mem::take(&mut p.conds);
                self.kadd_with(&p, conds);
            } else {
                self.kadd(&p);
            }
            if keep {
                added.push(p);
            } else {
                self.pm.push(PmRule::new(p));
            }
        }
        if lp { eprintln!("LOADPROF {} MB kadd {:?}", Self::heap_mb(), t0.elapsed()); }
        let ok = self.load_tail(file, before, cfg.map(|c| (c, added)), seg, out, tot);
        if lp { eprintln!("LOADPROF {} MB output {:?}", Self::heap_mb(), t0.elapsed()); }
        Ok(ok)
    }

    /// The end of `load_part`: the semantic store's shadow for the file's smem commands, the
    /// rules kept whole for them, and the output pass.
    fn load_tail(&mut self, file: &str, before: Vec<crate::parse::SrcInfo>, smem: Option<(crate::config::SMemConfig, Vec<Production>)>, seg: bool, out: &mut String, tot: &mut source::SrcCounts) -> bool {
        self.shadow = None;
        let added = match smem {
            Some((cfg, added)) => {
                self.shadow = session::smem_start(&cfg, &added, &self.db).ok();
                added
            }
            None => vec![],
        };
        self.pm.extend(added.into_iter().map(PmRule::new));
        let ok = self.source_body(file, before, seg, out, tot);
        self.shadow = None;
        self.src_live = false;
        self.src_added.clear();
        ok
    }

    /// A first load that adds each rule to the kernel as it is parsed (`load_part`'s steps,
    /// in the same order for each rule), once the file has shown itself large: its first
    /// `STREAM_AFTER` rules are held as parsed, then the agent is saved (small before a first
    /// load) and the rules go to the kernel one at a time. None or Some(Err): the file takes
    /// the whole-file path with that parse (None: parse again) and the agent is as it was
    /// (a small file; not a first load; smem commands that look at the rules; a name given
    /// twice; a parse error).
    fn stream_first_load(&mut self, src: &str) -> Option<Result<Vec<Production>, String>> {
        const STREAM_AFTER: usize = 256;
        let first = self.fresh && self.pm.is_empty() && !self.src_seq;
        if !first || env_flag("KPMFULL") || env_flag("KPMCHK") || env_flag("KNOSTREAM") {
            return None;
        }
        let cfg = crate::config::smem_config(src).ok()?;
        if !cfg.ops.is_empty() {
            return None;
        }
        // (the file's settings and per-rule multi-attributes, made once it is known to be large)
        let mut byp = Default::default();
        let mut fin = vec![];
        let mut bad = false;
        let mut buf: Vec<(Production, u128)> = Vec::new();
        let mut saved: Option<(crate::kernel::core::Kernel, St)> = None;
        let mut hold = false;
        let mut names: std::collections::HashSet<String> = Default::default();
        let mut bodies: std::collections::HashMap<u128, Vec<usize>> = Default::default();
        let force = env_flag("KSTREAMALL");
        let r = crate::parse::parse_file_stream(src, &mut |p, kp| {
            if saved.is_none() {
                buf.push((p, kp));
                if hold || (buf.len() < STREAM_AFTER && !force) {
                    return true;
                }
                // (a name given twice among them: the whole-file path)
                if buf.iter().any(|(q, _)| !names.insert(q.name.clone())) {
                    hold = true;
                    return true;
                }
                let b = match session::build_with(src, &self.settings, &self.db, Some(vec![])) {
                    Ok(b) => b,
                    Err(_) => {
                        bad = true;
                        return false;
                    }
                };
                self.rete_from_src(src);
                (byp, fin) = crate::config::multi_attributes_by_prod(src, &[]);
                saved = Some((self.k.clone(), self.ord.clone()));
                self.src_live = false;
                self.ord = b.st;
                let st = self.ord.clone();
                self.configure_kernel(&st);
                self.ord.multi = fin.clone();
                for (p, kp) in std::mem::take(&mut buf) {
                    self.stream_add(p, kp, &mut bodies, &byp, &fin);
                }
                return true;
            }
            // (a later rule of a name replaces the earlier one in the whole-file parse)
            if !names.insert(p.name.clone()) {
                return false;
            }
            self.stream_add(p, kp, &mut bodies, &byp, &fin);
            true
        });
        if bad {
            return None;
        }
        match (saved, r) {
            (None, Ok(_)) => Some(Ok(crate::parse::dedup_prods(buf))),
            (None, Err(e)) => Some(Err(e)),
            (Some(_), Ok(true)) => {
                self.streamed = true;
                Some(Ok(vec![]))
            }
            (Some((k, ord)), r) => {
                (self.k, self.ord) = (k, ord);
                self.pm.clear();
                self.src_added.clear();
                match r {
                    Err(e) => Some(Err(e)),
                    _ => None,
                }
            }
        }
    }

    /// One rule of a streamed first load to the kernel and production memory.
    fn stream_add(&mut self, mut p: Production, kp: u128, bodies: &mut std::collections::HashMap<u128, Vec<usize>>, byp: &std::collections::HashMap<String, std::sync::Arc<Vec<(String, u64)>>>, fin: &Vec<(String, u64)>) {
        // (a rule identical to an earlier one is dropped)
        if let Some(v) = bodies.get(&kp) {
            if v.iter().any(|&i| {
                let q = self.pm[i].full();
                q.conds == p.conds && q.acts == p.acts
            }) {
                return;
            }
        }
        bodies.entry(kp).or_default().push(self.pm.len());
        self.prod_loaded(&p.name, true);
        if self.ma_first {
            self.ord.pmulti.remove(&p.name);
        } else if let Some(m) = byp.get(&p.name) {
            if **m != *fin {
                self.ord.pmulti.insert(p.name.clone(), m.clone());
            } else {
                self.ord.pmulti.remove(&p.name);
            }
        }
        if p.src.1 == 0 {
            p.src.1 = crate::parse::body_key_of(&p);
        }
        self.src_added.insert(p.name.clone());
        let conds = std::mem::take(&mut p.conds);
        self.kadd_with(&p, conds);
        self.pm.push(PmRule::new(p));
    }

    /// Live heap bytes in MB (glibc's malloc only; LOADPROF diagnostics).
#[allow(dead_code)]
fn heap_mb() -> usize {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        #[repr(C)]
        struct Mi([usize; 10]);
        extern "C" {
            fn mallinfo2() -> Mi;
        }
        // (uordblks + hblkhd: bytes in use, small and mmapped)
        let m = unsafe { mallinfo2() };
        (m.0[7] + m.0[4]) >> 20
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    0
}

/// The settings a loaded file gives the agent (`session::build`'s).
    fn configure_kernel(&mut self, st: &St) {
        let k = &mut self.k;
        k.max_elaborations = st.max_elab;
        k.max_goal_depth = st.max_goal_depth;
        k.waitsnc = st.wait_snc;
        k.keep_top_oprefs = st.keep_top_oprefs;
        k.explore = st.explore;
        // (the process's generator, if the agent shares it, stays shared; a seed in the
        // file reseeds it)
        let shared = k.rstate.rng.shared.take();
        k.rstate = crate::rhs::RState::new(st.rng.clone());
        if shared.is_some() {
            k.rstate.rng.shared = shared;
            if st.rng_seeded {
                k.rstate.rng.set_state(&st.rng);
            }
        }
        k.smem_on = st.smem_on;
        k.smem_db = Some(Box::new(st.smem.clone()));
    }

    /// Add a rule to the kernel (`add_production_to_rete`), replacing one of the same name.
    pub(crate) fn kadd(&mut self, p: &Production) {
        self.kadd_with(p, p.conds.clone())
    }

    /// `kadd` with the rule's conditions given apart (`p.conds` is not read).
    pub(crate) fn kadd_with(&mut self, p: &Production, conds: Vec<crate::syntax::Cond>) {
        if let Some(i) = self.kprod(&p.name) {
            self.k.excise_production(i);
        }
        use crate::kernel::core::ProdType;
        let o = crate::agent::matchglue::place_goals(if env_flag("KSPECORD") {
            self.ord.rete_order_of(&Production { conds, ..p.clone() })
        } else {
            crate::cli::prodprint::OrdView { ord: &self.ord }.soar_net_order_owned(&p.name, conds)
        });
        static KORD: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        if KORD.get_or_init(|| std::env::var("KORD").ok()).as_deref() == Some(p.name.as_str()) {
            for c in &o {
                eprintln!("KORD {:?}", c);
            }
        }
        let ty = if crate::parse::prod_meta(&p.name).default {
            ProdType::Default
        } else if p.template && cfg!(feature = "rl") {
            ProdType::Template
        } else if p.chunk {
            ProdType::Chunk
        } else {
            ProdType::User
        };
        let i = self.k.add_production(p, o, ty);
        self.sync_prod_flags(i);
    }

    /// The kernel's rule of a name.
    pub fn kprod(&self, name: &str) -> Option<u32> {
        let r = self.kprod_fast(name);
        if env_flag("KPRODCHK") {
            let slow = self.k.prods.iter().rposition(|q| q.name == name && !q.excised && q.ty != crate::kernel::core::ProdType::Justification).map(|i| i as u32);
            assert_eq!(r, slow, "kprod {}", name);
        }
        r
    }

    /// The live rule of a name, through the Rete's name index.
    fn kprod_fast(&self, name: &str) -> Option<u32> {
        let &pi = self.k.prod_ix.get(name)?;
        let i = self.k.pinfo[pi as usize].prod;
        if i == crate::kernel::list::NIL {
            return None;
        }
        let q = &self.k.prods[i as usize];
        (q.name == name && !q.excised && q.ty != crate::kernel::core::ProdType::Justification).then_some(i)
    }

    /// Give a kernel rule its command-line flags (`production watch`, `:interrupt`/`break`).
    pub(crate) fn sync_prod_flags(&mut self, i: u32) {
        let name = self.k.prods[i as usize].name.clone();
        let q = &mut self.k.prods[i as usize];
        q.trace_firings = self.ord.pwatch.contains(&name);
        let on = self.ord.int_prods.contains_key(&name);
        if !on {
            q.interrupt = 0;
        } else if q.interrupt == 0 {
            q.interrupt = 1;
        }
    }

    /// `soar init` / `soar stop` (the others come later).
    fn cmd_soar(&mut self, argv: &[String]) -> Result<String, String> {
        // (a negative number is a value, not an option: the option parser passes it through)
        if argv[1..].iter().any(|a| a.starts_with('-') && !(a.len() > 1 && a[1..].parse::<f64>().is_ok())) {
            // (`SoarCommand::Parse`: the old set-stop-phase / waitsnc options name the value)
            const OPTS: [opts::Opt; 12] = [
                ('e', "enable", 0),
                ('e', "on", 0),
                ('d', "disable", 0),
                ('d', "off", 0),
                ('A', "AfterPhaseIgnored", 0),
                ('B', "BeforePhaseIgnored", 0),
                ('a', "apply", 0),
                ('d', "decide", 0),
                ('i', "input", 0),
                ('o', "output", 0),
                ('p', "propose", 0),
                ('s', "self", 0),
            ];
            let (os, non) = opts::process_options(argv, &OPTS).map_err(|e| format!("{}\nUse 'soar ?' and 'help soar' to learn more about the soar command.", e))?;
            let mut val: Option<(&str, &str)> = None;
            for (c, _) in &os {
                match c {
                    'e' => val = Some(("on", "")),
                    'a' => val = Some(("apply", "")),
                    'd' => val = Some(("decide", "off")),
                    'i' => val = Some(("input", "")),
                    'o' => val = Some(("output", "")),
                    'p' => val = Some(("propose", "")),
                    's' => {
                        self.request_stop(false);
                        return Ok(String::new());
                    }
                    _ => {}
                }
            }
            let mut a: Vec<String> = vec![argv[0].clone()];
            a.extend(non.iter().cloned());
            if let Some((v, alt)) = val {
                a.truncate(2);
                if a.len() < 2 {
                    a.push(String::new());
                }
                a.push(v.to_string());
                a.push(alt.to_string());
            }
            return self.cmd_soar(&a);
        }
        match argv.get(1).map(|s| s.as_str()) {
            Some("init") => {
                self.hook(run::RunEv::BeforeReinit);
                self.reinit_event(true);
                // (a `wm watch` filter keeps the old identifier, which no new one matches)
                for f in self.k.wme_filters.iter_mut() {
                    for y in [&mut f.0, &mut f.1, &mut f.2] {
                        if matches!(y, crate::sym::Sym::Id(_)) {
                            *y = crate::sym::Sym::Id(u64::MAX);
                        }
                    }
                }
                self.emit_events();
                // `AgentSML::Reinitialize`; `reset_hash_table(MP_identifier)` reports the
                // identifiers a refcount leak kept (here the `smem --remove` instances)
                let leaked = std::mem::take(&mut self.k.smem_leaked).len();
                if leaked > 0 && self.output_params.warnings {
                    self.print(&format!("{} identifiers still exist.  Forcing deletion.\n", leaked));
                }
                self.k.reinitialize_soar();
                self.k.events.clear();
                self.k.init_agent_memory();
                self.last_dc = 0;
                self.last_fc = 0;
                self.in_phase = false;
                self.last_out = vec![];
                self.out_nil = 0;
                self.dec_phases = 0;
                // (`reset_statistics` resets the timers)
                self.timer_kernel = 0.0;
                self.timer_total = 0.0;
                self.out_gen = 0;
                self.maxs = run::MaxStats::default();
                self.cli_wmes.clear();
                // (the trace of the new top state goes out through the print and XML events,
                // not in the command's result)
                self.emit_events();
                if let Some(io) = &self.percept_io {
                    io.borrow_mut().reinit();
                }
                if let Some(io) = self.io.clone() {
                    io.borrow_mut().reinit();
                    // (a host sees the new top state's trace through the print event)
                    if self.run_hook.is_none() && !self.out.is_empty() {
                        let t = std::mem::take(&mut self.out);
                        io.borrow_mut().prints.push(t);
                    }
                }
                self.hook(run::RunEv::Reinit);
                self.reinit_event(false);
                self.xml_flush();
                Ok("\nAgent reinitialized.\n".into())
            }
            Some("stop") => {
                self.request_stop(true);
                Ok(String::new())
            }
            _ => self.cmd_soar_settings(argv),
        }
    }

    /// `trace N` / `watch N` (levels only, so far).
    /// `stats` (`GetSystemStats`; the timers are not kept, so they read 0.000).
    fn cmd_stats(&mut self, argv: &[String]) -> Result<String, String> {
        const OPTS: [opts::Opt; 14] = [
            ('d', "decision", 0),
            ('l', "learning", 0),
            ('m', "memory", 0),
            ('M', "max", 0),
            ('r', "rete", 0),
            ('s', "system", 0),
            ('R', "reset", 0),
            ('t', "track", 0),
            ('T', "stop-track", 0),
            ('c', "cycle", 0),
            ('C', "cycle-csv", 0),
            ('S', "sort", 2),
            ('a', "agent", 0),
            ('g', "graph", 2),
        ];
        let (os, non) = opts::process_options(argv, &OPTS)?;
        // (Soar-Rust: the token count to a chart, each decision cycle)
        if let Some((_, f)) = os.iter().rev().find(|o| o.0 == 'g') {
            // (no `--clear` here: the chart view clears at its next update, which would drop
            // the values sent before it)
            self.graph_fn = if f == "off" { None } else { Some(f.clone()) };
            return Ok(String::new());
        }
        let has = |c: char| os.iter().any(|o| o.0 == c);
        for (c, a) in &os {
            if *c == 'S' && a.parse::<i64>().is_err() {
                return Err("Integer expected".into());
            }
        }
        if !non.is_empty() {
            return Err("Syntax: stats [options]".into());
        }
        if has('a') {
            // (no `dc` counters: Soar-Lite has none of the features that keep them)
            return Ok("Agent counters:\nCounter          Value\n---------------- -----------\n".into());
        }
        if has('l') {
            return Ok(format!("Warning: chunking statistics are not supported in {} (the feature is excluded).\n", crate::PRODUCT));
        }
        if has('d') {
            return Ok(self.k.decision_phases_count.to_string());
        }
        // (`--cycle-csv` and `--cycle` read the per-cycle tracking table; with none (never
        // tracked, or stopped) Soar stops with what it has printed. Soar-Rust adds a column:
        // the live Rete tokens at the end of the cycle)
        if has('C') {
            let Some(t) = &self.track else { return Ok(String::new()) };
            let mut o = String::from("dc,time,wm_changes,firing_count,tokens\n");
            for (dc, r) in t {
                o.push_str(&format!("{},{},{},{},{}\n", dc, r[0], r[1], r[2], r[3]));
            }
            return Ok(o);
        }
        if has('m') || has('r') {
            return Err(format!("Warning: memory and Rete statistics are Soar kernel internals, not supported in {}.", crate::PRODUCT));
        }
        let mut o = String::new();
        if has('M') {
            let m = &self.maxs;
            o.push_str("Single decision cycle maximums:\nStat             Value       Cycle\n---------------- ----------- -----------\n");
            o.push_str(&format!("{:>16}{:>11.6} {:>11}\n", "Time (sec)", 0.0, 0));
            o.push_str(&format!("{:>16}{:>11.6} {:>11}\n", "EpMem Time (sec)", 0.0, 0));
            o.push_str(&format!("{:>16}{:>11.6} {:>11}\n", "SMem Time (sec)", 0.0, 0));
            o.push_str(&format!("{:>16}{:>11} {:>11}\n", "WM changes", m.wm.0, m.wm.1));
            o.push_str(&format!("{:>16}{:>11} {:>11}\n", "Firing count", m.fire.0, m.fire.1));
        }
        if has('c') {
            if let Some(t) = &self.track {
                let sort: i64 = os.iter().rev().find(|x| x.0 == 'S').map_or(0, |x| x.1.parse().unwrap_or(0));
                let col = match sort.unsigned_abs() {
                    2 => 0,
                    3 => 1,
                    4 => 2,
                    5 => 3,
                    _ => 9,
                };
                let mut rows: Vec<(u64, [u64; 4])> = t.iter().map(|(d, r)| (*d, *r)).collect();
                if col < 4 {
                    rows.sort_by_key(|(d, r)| (r[col], *d));
                }
                if sort < 0 {
                    rows.reverse();
                }
                for (n, (dc, r)) in rows.iter().enumerate() {
                    if n % 20 == 0 {
                        o.push_str("\n----------- ----------- ----------- ----------- -----------\n");
                        o.push_str("DC          Time (sec)  WM Changes  Firing Cnt  Tokens     \n");
                        o.push_str("----------- ----------- ----------- ----------- -----------\n");
                    }
                    o.push_str(&format!("{:>11} {:>11.3} {:>11} {:>11} {:>11}\n", dc, r[0] as f64 / 1e6, r[1], r[2], r[3]));
                }
            }
        }
        if has('t') {
            if self.track.is_none() {
                self.track = Some(Default::default());
            }
        }
        if has('T') {
            self.track = None;
        }
        if has('c') || has('S') || has('t') {
            return Ok(o);
        }
        if has('s') || !(has('T') || has('M') || has('R')) {
            o.push_str(&self.system_stats());
        }
        if has('R') {
            let st = (self.maxs.start_wm, self.maxs.start_fire);
            self.maxs = run::MaxStats { start_wm: st.0, start_fire: st.1, ..Default::default() };
        }
        Ok(o)
    }


    fn system_stats(&self) -> String {
        use crate::kernel::core::ProdType;
        let k = &self.k;
        let count = |t: ProdType| k.prods.iter().filter(|p| p.ty == t && !p.excised).count();
        let (nd, nu, nj, nc) = (count(ProdType::Default), count(ProdType::User), count(ProdType::Justification), count(ProdType::Chunk));
        let dcs = k.decision_phases_count;
        let ec = k.e_cycle_count;
        let f3 = |x: f64| format!("{:.3}", x);
        let mut o = String::new();
        o.push_str(&format!("{} on {} at {}\n\n", crate::product_version(), crate::host_name(), crate::now_ctime_utc()));
        o.push_str(&format!("{} productions ({} default, {} user, {} chunks)\n", nd + nu + nc, nd, nu, nc));
        o.push_str(&format!("   + {} justifications\n", nj));
        o.push_str("                                                        |   Computed\n");
        o.push_str("Phases:      Input   Propose   Decide   Apply    Output |     Totals\n");
        o.push_str("========================================================|===========\n");
        o.push_str("Kernel:      0.000    0.000    0.000    0.000    0.000  |      0.000\n");
        o.push_str("========================================================|===========\n");
        o.push_str("Input fn:    0.000                                      |      0.000\n");
        o.push_str("========================================================|===========\n");
        o.push_str("Outpt fn:                                        0.000  |      0.000\n");
        o.push_str("========================================================|===========\n");
        o.push_str("Callbcks:    0.000    0.000    0.000    0.000    0.000  |      0.000\n");
        o.push_str("========================================================|===========\n");
        o.push_str("Computed------------------------------------------------+-----------\n");
        o.push_str("Totals:      0.000    0.000    0.000    0.000    0.000  |      0.000\n\n");
        o.push_str(&format!("Values from single timers:\n Kernel CPU Time: {:>11.3} sec. \n Total  CPU Time: {:>11.3} sec.\n\n", self.timer_kernel, self.timer_total));
        let kms = self.timer_kernel * 1000.0;
        let per = |n: u64| f3(if n > 0 { kms / n as f64 } else { 0.0 });
        o.push_str(&format!("{} decisions ({} msec/decision)\n", dcs, per(dcs)));
        o.push_str(&format!("{} elaboration cycles ({} ec's per dc, {} msec/ec)\n", ec, f3(if dcs > 0 { ec as f64 / dcs as f64 } else { 0.0 }), per(ec)));
        o.push_str(&format!("{} inner elaboration cycles\n", k.inner_e_cycle_count));
        o.push_str(&format!(
            "{} p-elaboration cycles ({} pe's per dc, {} msec/pe)\n",
            k.pe_cycle_count,
            f3(if dcs > 0 { k.pe_cycle_count as f64 / dcs as f64 } else { 0.0 }),
            per(k.pe_cycle_count)
        ));
        o.push_str(&format!(
            "{} production firings ({} pf's per ec, {} msec/pf)\n",
            k.production_firing_count,
            f3(if ec > 0 { k.production_firing_count as f64 / ec as f64 } else { 0.0 }),
            per(k.production_firing_count)
        ));
        let (adds, rems) = (k.wme_addition_count, k.wme_removal_count);
        o.push_str(&format!("{} wme changes ({} additions, {} removals)\n", adds + rems, adds, rems));
        let mean = if k.num_wm_sizes_accumulated > 0 { k.cumulative_wm_size / k.num_wm_sizes_accumulated as f64 } else { 0.0 };
        o.push_str(&format!("WM size: {} current, {} mean, {} maximum\n\n", k.num_wmes_in_rete, f3(mean), k.max_wm_size));
        o
    }

    /// Working-memory changes so far (additions and removals).
    pub(crate) fn wm_changes(&self) -> u64 {
        self.k.wme_addition_count + self.k.wme_removal_count
    }
}

/// `Aliases::SetAlias` on a sorted list.
pub fn set_alias(aliases: &mut Vec<(String, Vec<String>)>, argv: &[String]) {
    if argv.is_empty() {
        return;
    }
    let name = argv[0].clone();
    match aliases.binary_search_by(|(n, _)| n.as_str().cmp(name.as_str())) {
        Ok(k) => {
            if argv.len() == 1 {
                aliases.remove(k);
            } else {
                aliases[k].1 = argv[1..].to_vec();
            }
        }
        Err(k) => {
            if argv.len() > 1 {
                aliases.insert(k, (name, argv[1..].to_vec()));
            }
        }
    }
}

/// `Parser::PartialMatch`: a command by a unique prefix (an exact match wins once a second
/// letter has been compared).
pub fn partial_match(w: &str) -> Result<&'static str, String> {
    // (commands that Soar 9.6.6 lacks are matched only in full, so that the abbreviations of
    // Soar's own commands stay as they are: `snapshot`, and the extensions `rete` and `levels`)
    if w == "snapshot" {
        return Ok("snapshot");
    }
    if w == "rete" {
        return Ok("rete");
    }
    if w == "levels" {
        return Ok("levels");
    }
    let wb = w.as_bytes();
    let mut poss: Vec<&'static str> = vec![];
    for index in 0..wb.len() {
        if index == 0 {
            poss = COMMANDS.iter().copied().filter(|c| c.as_bytes().first() == Some(&wb[0])).collect();
        } else {
            let mut keep = vec![];
            for c in poss {
                if c.as_bytes().get(index) != Some(&wb[index]) {
                    continue;
                }
                if w == c {
                    return Ok(c);
                }
                keep.push(c);
            }
            poss = keep;
        }
        if poss.is_empty() {
            return Err(format!("No such command: {}", w));
        }
    }
    if poss.len() != 1 {
        let mut e = String::from("Ambiguous command, possibilities: ");
        for c in &poss {
            e.push_str(&format!("'{}' ", c));
        }
        return Err(e);
    }
    Ok(poss[0])
}

/// Soar's reorderer check: the identifiers that are only ever in the id slot (roots) must
/// each have a condition testing for a state.
pub(super) fn unconnected_roots(p: &crate::syntax::Production) -> Vec<String> {
    use crate::syntax::{Cond, STest};
    fn var(t: &crate::syntax::Test) -> Option<&str> {
        t.iter().find_map(|s| match s {
            STest::Var(v) => Some(v.as_str()),
            _ => None,
        })
    }
    let has = |l: &[&str], v: &str| l.iter().any(|x| crate::sym::str_eq(x, v));
    let pos: Vec<&crate::syntax::Pat> = p.conds.iter().filter_map(|c| if let Cond::Pos(q) = c { Some(q) } else { None }).collect();
    let vals: Vec<&str> = pos.iter().filter_map(|q| var(&q.val)).collect();
    let mut roots: Vec<&str> = vec![];
    for q in &pos {
        if let Some(v) = var(&q.id) {
            if !has(&vals, v) && !has(&roots, v) {
                roots.push(v);
            }
        }
    }
    roots
        .into_iter()
        .filter(|r| !pos.iter().any(|q| q.goal && var(&q.id).is_some_and(|v| crate::sym::str_eq(v, r))))
        .map(|r| r.to_string())
        .collect()
}

/// The reorderer's warnings for unconnected roots. (Soar appends each to the same string and
/// prints the whole string each time, so the k-th root repeats the ones before it.)
pub(crate) fn connect_warnings(p: &crate::syntax::Production) -> String {
    let mut acc = String::new();
    let mut out = String::new();
    for v in unconnected_roots(p) {
        acc.push_str(&format!("\nWarning: On the LHS of production {}, identifier <{}> is not connected to any goal or impasse.\n", p.name, v));
        out.push_str(&acc);
    }
    out
}

/// A debugging switch from the environment, read once.
fn env_flag(name: &'static str) -> bool {
    thread_local! {
        static FLAGS: std::cell::RefCell<Vec<(&'static str, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    FLAGS.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(x) = m.iter().find(|x| crate::sym::str_eq(x.0, name)) {
            return x.1;
        }
        let b = std::env::var_os(name).is_some();
        m.push((name, b));
        b
    })
}


/// A rule of production memory. A rule parsed from source text keeps only its header (name,
/// flags) and that text, and `full` parses the text again when the conditions or actions are
/// needed (printing, `production-find` and the like): the kernel holds the rule as it matches.
#[derive(Clone, Debug)]
pub struct PmRule {
    pub name: String,
    pub template: bool,
    pub chunk: bool,
    /// The rule (without its name, kept above); its conditions, actions and literals are
    /// empty while `lazy`.
    head: Production,
    lazy: bool,
    /// `parse::body_key` of the rule.
    pub body: u128,
    /// A Soar-RL rule: one numeric-indifferent preference action.
    pub rl: bool,
    /// The file it was sourced from (`Agent::src_files`, counted from 1; 0: none).
    pub file: u32,
}

impl PmRule {
    pub fn new(mut p: Production) -> PmRule {
        let body = crate::parse::body_key_of(&p);
        let rl = p.acts.len() == 1 && matches!(p.acts[0], crate::syntax::Action::Pref(_, _, crate::syntax::PrefKind::NumericIndiff, _, _));
        let lazy = p.src.0.is_some() && !env_flag("KPMFULL");
        if lazy {
            if env_flag("KPMCHK") {
                let q = crate::parse::reparse(p.src.0.as_deref().unwrap_or("")).expect("reparse");
                assert!(q.conds == p.conds && q.acts == p.acts && q.lits == p.lits && q.name == p.name && q.support == p.support && q.template == p.template && q.chunk == p.chunk, "reparse of {}", p.name);
            }
            p.conds = Vec::new();
            p.acts = Vec::new();
            p.lits = Vec::new();
        }
        let name = std::mem::take(&mut p.name);
        PmRule { name, template: p.template, chunk: p.chunk, head: p, lazy, body, rl, file: 0 }
    }
    /// What the duplicate check of sourcing needs of it.
    pub fn info(&self) -> crate::parse::SrcInfo {
        crate::parse::SrcInfo { name: self.name.clone(), body: self.body, warn: String::new() }
    }
    /// The whole rule.
    pub fn full(&self) -> Production {
        if self.lazy {
            if let Ok(mut p) = crate::parse::reparse(self.head.src.0.as_deref().unwrap_or("")) {
                // (the text, without the parser's body key: the caller may change the rule)
                p.src = crate::syntax::SrcText(self.head.src.0.clone(), 0);
                return p;
            }
        }
        Production { name: self.name.clone(), ..self.head.clone() }
    }
}

impl Agent {
    /// `rete value-joins [on|off]` (an extension to Soar, on by default since 0.0.8): joins on the value
    /// field through an index, and a reorderer that places such a join where a condition with
    /// a variable attribute or a declared multi-attribute of 8 or more would otherwise bind the
    /// variable. It applies to rules loaded after it is turned on; in a file, it applies to all
    /// the rules sourced with it (`rete_from_src`).
    /// `off` stops the reorderer using it for rules loaded later (rules already compiled keep
    /// their joins). The reorderer's setting is shared by every agent of the process.
    /// `levels fast [on|off|check]` (an extension to Soar, on by default since 0.0.8): a cheaper update of
    /// identifier levels after links are removed, while there is one goal. Each identifier
    /// records one identifier that links to it; when a link to it is removed and the chain of
    /// recorded linkers still leads to the goal, it is reachable and nothing is walked.
    /// Otherwise the reachable identifiers are found inside the marked set, not by a walk over
    /// all of working memory. With substates Soar's own walk is used. `check` runs both and
    /// counts disagreements (Soar's result is used). It can be switched at any time.
    pub(crate) fn cmd_levels(&mut self, argv: &[String]) -> Result<String, String> {
        let rest: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
        match rest.as_slice() {
            [] | ["fast"] => {}
            ["fast", "on"] => self.k.fast_levels = 1,
            ["fast", "off"] => self.k.fast_levels = 0,
            ["fast", "check"] => self.k.fast_levels = 2,
            _ => return Err("levels fast [on|off|check]".into()),
        }
        let k = &self.k;
        Ok(format!(
            "levels fast is {}; phases with one goal {}, settled without a walk {}, disagreements with Soar's walk {}\n",
            ["off", "on", "check"][k.fast_levels.min(2) as usize],
            k.fast_levels_phases,
            k.fast_levels_skipped,
            k.fast_levels_mismatch
        ))
    }

    /// A load compiles its rules together, so `rete value-joins on` anywhere in the files
    /// sourced together applies to all of their rules.
    pub(crate) fn rete_from_src(&mut self, src: &str) {
        if src.lines().any(|l| l.split_whitespace().collect::<Vec<_>>() == ["rete", "value-joins", "on"]) {
            self.k.rete_value_hash_on();
            crate::matching::reorder::set_value_order(true);
        }
    }

    pub(crate) fn cmd_rete(&mut self, argv: &[String]) -> Result<String, String> {
        let rest: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
        let state = |k: &crate::kernel::core::Kernel| {
            format!(
                "value-joins is {} (index {}); conditions joined on a value {}\n",
                if crate::matching::reorder::value_order() { "on" } else { "off" },
                if k.rete_value_hash { "kept" } else { "not kept" },
                k.value_join_conds
            )
        };
        match rest.as_slice() {
            [] | ["value-joins"] => Ok(state(&self.k)),
            ["value-joins", "on"] => {
                self.k.rete_value_hash_on();
                crate::matching::reorder::set_value_order(true);
                Ok(state(&self.k))
            }
            ["value-joins", "off"] => {
                crate::matching::reorder::set_value_order(false);
                Ok(state(&self.k))
            }
            _ => Err("rete value-joins [on|off]".into()),
        }
    }
}
