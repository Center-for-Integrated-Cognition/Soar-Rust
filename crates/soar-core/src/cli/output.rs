//! `output` (Soar 9.6.6 `cli_output.cpp`, `output_settings.cpp`): print settings, the agent's
//! write and log channels, logging to a file.

use super::Agent;

#[derive(Clone, Debug)]
pub struct OutputParams {
    pub enabled: bool,
    pub console: bool,
    pub callbacks: bool,
    pub agent_writes: bool,
    pub warnings: bool,
    pub echo_commands: bool,
    /// Agent log channels switched off (1-based).
    pub logs_off: Vec<usize>,
    /// The file `output log` copies output to.
    pub log: Option<String>,
    /// What `output enabled|console|callbacks` report: 9.6.6's parameters, which start off
    /// and follow the settings only when set or when `output` (enabled) or `output ?` (all
    /// three) shows them.
    pub shown: [bool; 3],
}

impl Default for OutputParams {
    fn default() -> Self {
        OutputParams { enabled: true, console: false, callbacks: true, agent_writes: true, warnings: true, echo_commands: false, logs_off: vec![], log: None, shown: [false; 3] }
    }
}

fn onoff(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

fn just(a: &str, b: &str, w: usize) -> String {
    format!("{}{}{}", a, " ".repeat(w.saturating_sub(a.len() + b.len()).max(1)), b)
}

const NAMES: [&str; 13] =
    ["print-depth", "echo-commands", "warnings", "agent-writes", "agent-logs", "enabled", "console", "callbacks", "command-to-file", "log", "help", "?", "ctf"];

/// The output command's line after a failed `output log` or `command-to-file`.
const OUTPUT_USAGE: &str = "Use 'output ?' and 'help output' to learn more about the output command.";

impl Agent {
    fn channels(&self) -> String {
        let off = &self.output_params.logs_off;
        if off.is_empty() {
            return "All agent log channels enabled.".into();
        }
        let mut v = off.clone();
        v.sort();
        // (Soar leaves channel 100 out of the list unless it is the first one off)
        let shown: Vec<String> = v.iter().enumerate().filter(|(k, c)| *k == 0 || **c != 100).map(|(_, c)| c.to_string()).collect();
        format!("All agent log channels enabled except {}.", shown.join(", "))
    }

    fn output_get(&self, k: &str) -> String {
        let p = &self.output_params;
        match k {
            "print-depth" => self.print_depth.to_string(),
            "echo-commands" => onoff(p.echo_commands).into(),
            "warnings" => onoff(p.warnings).into(),
            "agent-writes" => onoff(p.agent_writes).into(),
            "enabled" => onoff(p.shown[0]).into(),
            "console" => onoff(p.shown[1]).into(),
            "callbacks" => onoff(p.shown[2]).into(),
            _ => "on".into(),
        }
    }

    pub fn cmd_output(&mut self, argv: &[String]) -> Result<String, String> {
        let mut a: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
        // (`--on`/`--enable`/`-e` and `--off`/`--disable`/`-d` stand for the value, as in
        // the old `warnings --off`)
        if !matches!(a.first().copied(), Some("log" | "clog" | "command-to-file" | "ctf")) {
            let mut val = None;
            a.retain(|w| match *w {
                "-e" | "--enable" | "--on" => {
                    val = Some("on");
                    false
                }
                "-d" | "--disable" | "--off" => {
                    val = Some("off");
                    false
                }
                _ => true,
            });
            if let Some(v) = val {
                a.truncate(1);
                a.push(v);
            }
        }
        let Some(k) = a.first().copied() else {
            let p = &mut self.output_params;
            p.shown[0] = p.enabled;
            return Ok(self.output_summary());
        };
        match k {
            "log" | "clog" => return self.output_log(&a[1..]),
            "command-to-file" | "ctf" => return self.output_ctf(&a[1..]),
            _ => {}
        }
        if !NAMES.contains(&k) {
            return Err("Invalid output sub-command.  Use 'output ?' to see a list of valid sub-commands and settings.".into());
        }
        if k == "?" || k == "help" {
            let p = &mut self.output_params;
            p.shown = [p.enabled, p.console, p.callbacks];
            return Ok(self.output_settings_screen());
        }
        if k == "agent-logs" {
            let Some(ch) = a.get(1) else { return Ok(format!("{}\n", self.channels())) };
            let Some(v) = a.get(2) else { return Err("Wrong number of arguments to output agent-trace command.".into()) };
            if *v != "on" && *v != "off" {
                return Err("Agent trace channel setting must be 'on' or 'off'. Use 'output ?' to see a list of valid sub-commands.".into());
            }
            let n = match ch.parse::<usize>() {
                Ok(n) if (1..=100).contains(&n) => n,
                _ => return Err("Agent trace channel must be an integer between 1 and 100.".into()),
            };
            self.output_params.logs_off.retain(|x| *x != n);
            if *v == "off" {
                self.output_params.logs_off.push(n);
            }
            return Ok(String::new());
        }
        let Some(v) = a.get(1) else { return Ok(format!("{} is {}\n", k, self.output_get(k))) };
        let ok = if k == "print-depth" { v.parse::<i64>().map(|x| x >= 1).unwrap_or(false) } else { *v == "on" || *v == "off" };
        if !ok {
            return Err("Invalid argument for output command. Use 'output ?' to see a list of valid sub-commands.".into());
        }
        let on = *v == "on";
        let p = &mut self.output_params;
        match k {
            "print-depth" => self.print_depth = v.parse().unwrap_or(1),
            "echo-commands" => p.echo_commands = on,
            "warnings" => p.warnings = on,
            "agent-writes" => p.agent_writes = on,
            "enabled" => {
                p.enabled = on;
                p.shown[0] = on;
            }
            "console" => {
                p.console = on;
                p.shown[1] = on;
            }
            "callbacks" => {
                p.callbacks = on;
                p.shown[2] = on;
            }
            _ => {}
        }
        Ok(format!("{} is now {}\n", k, v))
    }

    /// `output log ...` with arguments (`ParseClog`, `DoCLog`): `<file>` or `-A <file>`
    /// opens the log, `--add <text>` writes to it, `--close` closes it. A bare `output log`
    /// is the `log` setting (`DoOutput`). A failure ends with the output command's usage line.
    fn output_log(&mut self, a: &[&str]) -> Result<String, String> {
        if a.is_empty() {
            return Ok("log is on\n".into());
        }
        self.clog(a).map_err(|e| format!("{}\n{}", e, OUTPUT_USAGE))
    }

    fn clog(&mut self, a: &[&str]) -> Result<String, String> {
        // (the options anywhere, as `OptionsData` reads them; the mode is the last one given)
        let mut mode = 'n';
        let mut rest: Vec<&str> = vec![];
        let mut opts_done = false;
        for w in a {
            match *w {
                "--" if !opts_done => opts_done = true,
                "-a" | "--add" if !opts_done => mode = 'a',
                "-c" | "--close" if !opts_done => mode = 'c',
                "-A" | "--append" if !opts_done => mode = 'A',
                x if !opts_done && x.starts_with('-') && x.len() > 1 => {
                    return Err(if x.starts_with("--") { format!("No such option: {}", &x[2..]) } else { format!("No such option: {}", &x[1..2]) });
                }
                x => rest.push(x),
            }
        }
        match mode {
            'a' => {
                if rest.is_empty() {
                    return Err("Provide a string to add.".into());
                }
                let t: String = rest.iter().map(|w| format!("{} ", w)).collect();
                let Some(f) = self.log_file.as_mut() else { return Err("Log is not open.".into()) };
                use std::io::Write;
                let _ = writeln!(f, "{}", t);
                Ok(String::new())
            }
            'A' | 'n' => {
                if rest.len() > 1 {
                    return Err(if mode == 'A' { "Filename expected, enclose filename in quotes if there are spaces in the path." } else { "Filename or nothing expected, enclose filename in quotes if there are spaces in the path." }.into());
                }
                let Some(name) = rest.first() else {
                    if mode == 'A' {
                        return Err("Please provide a filename.".into());
                    }
                    return Ok(self.log_state());
                };
                self.open_log(name, mode == 'A')?;
                Ok(self.log_state())
            }
            _ => {
                if !rest.is_empty() {
                    return Err("No arguments when querying log status.".into());
                }
                if self.log_file.take().is_none() {
                    return Err("Log is not open.".into());
                }
                self.output_params.log = None;
                Ok(self.log_state())
            }
        }
    }

    /// `DoCLog`'s `LOG_NEW`/`LOG_NEWAPPEND`.
    fn open_log(&mut self, name: &str, append: bool) -> Result<(), String> {
        if let Some(f) = &self.output_params.log {
            return Err(format!("Log already open: {}", f));
        }
        let h = std::fs::OpenOptions::new().write(true).create(true).append(append).truncate(!append).open(name).map_err(|_| format!("Failed to open {}", name))?;
        self.log_file = Some(h);
        self.output_params.log = Some(name.to_string());
        Ok(())
    }

    /// `DoCLog`'s result: the log's state.
    fn log_state(&self) -> String {
        match &self.output_params.log {
            Some(f) => format!("Log file '{}' open.", f),
            None => "Log file closed.".into(),
        }
    }

    /// `output command-to-file [-a] <file> <command…>` (`DoCommandToFile`): the command runs,
    /// then what it gave goes to the file (through the log, so not while a log is open).
    fn output_ctf(&mut self, a: &[&str]) -> Result<String, String> {
        let (append, rest) = match a.first() {
            Some(&"-a") | Some(&"--append") => (true, &a[1..]),
            _ => (false, a),
        };
        if rest.len() < 2 {
            return Err(format!("Syntax: output command-to-file [-a] <filename> command [args]\n{}", OUTPUT_USAGE));
        }
        let f = rest[0];
        let cmd = rest[1..].join(" ");
        let saved = std::mem::take(&mut self.out);
        let (o, r) = self.execute_parts(&cmd);
        let failed = self.last_err;
        self.out = saved;
        let mut res = o + &r;
        if failed {
            if let Some(x) = res.strip_suffix("Error while sourcing file\n") {
                res = x.to_string();
            }
        }
        if !res.is_empty() {
            res.push('\n');
        }
        res.push('\n');
        self.open_log(f, append).map_err(|e| format!("{}\n{}", e, OUTPUT_USAGE))?;
        self.log_write(&res);
        self.log_file = None;
        self.output_params.log = None;
        if failed {
            return Err(OUTPUT_USAGE.into());
        }
        Ok(String::new())
    }

    fn output_summary(&self) -> String {
        let p = &self.output_params;
        let mut o = String::new();
        o.push_str("=======================================================\n");
        o.push_str("-                   Output Status                     -\n");
        o.push_str("=======================================================\n");
        o.push_str(&format!("{}   \n", just("Printing enabled", if p.enabled { "Yes" } else { "No" }, 55)));
        if p.console {
            o.push_str(&format!("{}   \n", just("Printing to std::out", "Yes", 55)));
        }
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&format!("{}   \n", just("Agent RHS write output", onoff(p.agent_writes), 55)));
        o.push_str(&self.channels());
        o.push('\n');
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&format!("{}   \n", just("Warnings", onoff(p.warnings), 55)));
        o.push_str("-------------------------------------------------------\n\n");
        o.push_str("To enable specific types of trace messages, use the 'trace' command.\n");
        o.push_str("Use 'output ?' for a command overview or 'help output' for the manual page.");
        o
    }

    fn output_settings_screen(&self) -> String {
        let p = &self.output_params;
        let l = |a: &str, b: &str, c: &str| format!("{}   {}\n", just(a, b, 55), c);
        let mut o = String::new();
        o.push_str("=======================================================\n");
        o.push_str("-           Output Sub-Commands and Options           -\n");
        o.push_str("=======================================================\n");
        o.push_str(&l("output ?", " ", ""));
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&l("output enabled", onoff(p.enabled), "Globally turn off all output"));
        o.push_str(&l("output console", onoff(p.console), "Send output to std::out for debugging"));
        o.push_str(&l("output callbacks", onoff(p.callbacks), "Send output to standard agent print callback"));
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&l("output agent-logs", "<channel-number> [on | off]", "Controls whether agent trace channel prints"));
        o.push_str(&l("output agent-writes", onoff(p.agent_writes), "Print output from RHS (write) function"));
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&l("output log", "[--append | -A] <filename>", "Log all output to file"));
        o.push_str(&l("output log", "--add <string>", ""));
        o.push_str(&l("output log", "[--close]", ""));
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&l("output command-to-file", "[-a] <file> <cmd> [args]", "Log execution of single command"));
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&l("output echo-commands", onoff(p.echo_commands), "Echo commands to debugger"));
        o.push_str(&l("output print-depth", &self.print_depth.to_string(), "Default print depth for 'print'"));
        o.push_str(&l("output warnings", onoff(p.warnings), "Print all warnings"));
        o.push_str("-------------------------------------------------------\n\n");
        o.push_str(&format!("{:<58}output <setting> [<value>]\n", "To view/change a setting: "));
        o.push_str(&format!("{:<58}help output\n", "For a detailed explanation of these settings:  "));
        o
    }
}

impl Agent {
    /// Whether the agent's printing reaches anyone: 9.6.6's `print_enabled` and, for an SML
    /// host, `callback_mode` (`output enabled off` or `output callbacks off` silence it).
    pub fn printing(&self) -> bool {
        self.output_params.enabled && self.output_params.callbacks
    }

    /// With printing off, whether a command's output is lost: the commands that print
    /// through 9.6.6's Output_Manager (`printa`) rather than return their text.
    pub(crate) fn printed_by_om(argv: &[String], res: &str) -> bool {
        let a1 = argv.get(1).map(|s| s.as_str());
        match argv[0].as_str() {
            "print" | "preferences" | "matches" | "production-find" | "explain" => true,
            "visualize" => matches!(a1, Some("?" | "help")),
            "output" | "soar" => matches!(a1, None | Some("?" | "help")),
            "smem" => matches!(a1, None | Some("?" | "help" | "-a" | "--add")),
            // (a setting's query is returned; its summaries, help, statistics and the
            // notice of a change are printed)
            "chunk" => !(argv.len() == 2 && res.contains(" is ")),
            _ => false,
        }
    }
}
