//! `load` and `save` (`cli_load_save.h`, `cli_load_save.cpp`): files of Soar commands, the
//! agent's rules, semantic memory and settings, rete-network files (`retenet`) and percept
//! streams. `load library` parses as Soar's does and then says that it is not supported.

use super::opts::{process_options, Opt};
use super::Agent;
use crate::smem::LVal;

const LOAD_HELP: &str = "============================================================\n-               Load Sub-Commands and Options              -\n============================================================\nload                            [? | help]\n------------------------------------------------------------\nload file                       [--all --disable] <filename>\nload file                       [--verbose]     ]\n------------------------------------------------------------\nload library                    <filename> <args...>\n------------------------------------------------------------\nload rete-network               --load <filename>\n------------------------------------------------------------\nload percepts                   --open <filename>\nload percepts                   --close\n------------------------------------------------------------\n\nFor a detailed explanation of sub-commands:        help load\n";
const SAVE_HELP: &str = "======================================================\n-            Save Sub-Commands and Options           -\n======================================================\nsave [? | help]\n------------------------------------------------------\nsave agent                           <filename>\nsave chunks                          <filename>\n------------------------------------------------------\nsave percepts                        --open <filename>\nsave percepts                        [--close --flush]\n------------------------------------------------------\nsave rete-network                    --save <filename>\n------------------------------------------------------\n\nFor a detailed explanation of sub-commands:  help save\n";

/// The options `load` and `save` accept before their sub-command is known.
const OUTER: [Opt; 9] =
    [('c', "close", 0), ('f', "flush", 0), ('o', "open", 2), ('l', "load", 2), ('r', "restore", 2), ('s', "save", 2), ('a', "all", 0), ('d', "disable", 0), ('v', "verbose", 0)];

/// `LoadCommand::Parse`'s check of the options before the sub-command is known.
pub(crate) fn check_load_options(argv: &[String]) -> Result<(), String> {
    process_options(argv, &OUTER).map(|_| ()).map_err(|e| format!("{}\nUse 'load ?' or 'help load' to learn more about the load command.", e))
}

/// The sub-command, after `LoadCommand::Parse` / `SaveCommand::Parse` checked the options.
fn sub_command(argv: &[String], what: &str) -> Result<String, String> {
    let syntax = format!("Use '{0} ?' or 'help {0}' to learn more about the {0} command.", what);
    let (_, non) = process_options(argv, &OUTER).map_err(|e| format!("{}\n{}", e, syntax))?;
    match non.first() {
        Some(c) => Ok(c.clone()),
        None => Err(format!("File type is required. \n\n{}", syntax)),
    }
}

/// `ParseReteLoad`, `ParseReteSave`: whether to save, and the file.
fn rete_net(argv: &[String]) -> Result<(bool, String), String> {
    let mut v = vec!["rete-net".to_string()];
    v.extend(argv.iter().skip(2).cloned());
    let (opts, non) = process_options(&v, &[('l', "load", 2), ('r', "restore", 2), ('s', "save", 2)])?;
    // (the last option counts, as in Soar)
    let Some((c, file)) = opts.into_iter().next_back() else {
        return Err("Invalid syntax for that command.".into());
    };
    if !non.is_empty() || file.is_empty() {
        return Err("Please specify a file name.".into());
    }
    Ok((c == 's', file))
}

impl Agent {
    /// `load`.
    pub(crate) fn cmd_load(&mut self, argv: &[String]) -> Result<String, String> {
        match sub_command(argv, "load")?.as_str() {
            "file" => self.cmd_load_file(argv),
            "library" => {
                if argv.len() < 3 {
                    return Err("Syntax: load library <filename>".into());
                }
                // (Soar's message where no such library is found; one that is found can't be
                // loaded here)
                let name = &argv[2];
                let found = [format!("lib{}.so", name), format!("{}.so", name), name.clone()].iter().any(|p| std::path::Path::new(p).is_file());
                if !found {
                    return Err("load library failed: Library not found.".into());
                }
                Err(format!("Warning: shared-library extensions are not supported in {}.", crate::PRODUCT))
            }
            "rete-network" => {
                let (save, file) = rete_net(argv)?;
                if save { self.save_net(&file) } else { self.load_net(&file) }
            }
            "percepts" => self.percepts(argv, false),
            "help" | "?" => Ok(format!("{}command failed (see return string for details)\n", LOAD_HELP)),
            _ => Err("Invalid load command.  Use 'load ?' to see a list of valid settings.".into()),
        }
    }

    /// `load percepts` / `save percepts` (`ParseReplayInput`, `ParseCaptureInput`).
    fn percepts(&mut self, argv: &[String], save: bool) -> Result<String, String> {
        let table: &[Opt] = if save { &[('c', "close", 0), ('f', "flush", 0), ('o', "open", 2), ('q', "query", 0)] } else { &[('c', "close", 0), ('o', "open", 2), ('q', "query", 0)] };
        let (opts, _) = process_options(argv, table)?;
        let (mut mode, mut path, mut flush) = ('q', String::new(), false);
        for (c, a) in opts {
            match c {
                'f' => flush = true,
                'o' => (mode, path) = (c, a),
                _ => mode = c,
            }
        }
        let open = self.io.as_ref().or(self.percept_io.as_ref()).is_some_and(|io| {
            let p = &io.borrow().percepts;
            if save { p.capturing() } else { p.replaying() }
        });
        match mode {
            'c' if !open => Err("File is not open.".into()),
            'c' => {
                let io = self.percept_io();
                let p = &mut io.borrow_mut().percepts;
                if !save {
                    p.stop_replay();
                } else if !p.stop_capture() {
                    return Err("Error closing file.".into());
                }
                Ok(String::new())
            }
            'o' if open => Err("File is already open.".into()),
            'o' if path.is_empty() => Err(if save { "File name required." } else { "No filename given." }.into()),
            'o' if save => {
                let seed = self.k.rstate.rng.rand_int();
                if !self.percept_io().borrow_mut().percepts.start_capture(&path, flush, seed) {
                    return Err("Error opening file.".into());
                }
                self.k.rstate.rng.reseed(seed);
                Ok(format!("Capturing input with random seed: {}", seed))
            }
            'o' => {
                let Some((seed, n)) = self.percept_io().borrow_mut().percepts.start_replay(&path) else {
                    return Err("Open file failed.".into());
                };
                self.k.rstate.rng.reseed(seed);
                Ok(format!("Loaded {} actions.", n))
            }
            _ => Ok(if open { "open" } else { "closed" }.into()),
        }
    }

    /// `save`.
    pub(crate) fn cmd_save(&mut self, argv: &[String]) -> Result<String, String> {
        match sub_command(argv, "save")?.as_str() {
            "agent" => {
                if argv.len() != 3 {
                    return Err("Syntax: save agent <filename>".into());
                }
                let text = self.agent_text()?;
                std::fs::write(&argv[2], text).map_err(|_| "Error opening file.".to_string())?;
                Ok("Procedural memory, semantic memory and settings written to file.\n".into())
            }
            "chunks" => {
                if argv.len() != 3 {
                    return Err("Syntax: save chunks <filename>".into());
                }
                let text = self.printed("-cf") + "\n";
                std::fs::write(&argv[2], text).map_err(|_| "Error opening file.".to_string())?;
                Ok(format!("Chunks written to file {}.\n", argv[2]))
            }
            "rete-network" => {
                let (save, file) = rete_net(argv)?;
                if save { self.save_net(&file) } else { self.load_net(&file) }
            }
            "percepts" => self.percepts(argv, true),
            "help" | "?" => Ok(format!("{}command failed (see return string for details)\n", SAVE_HELP)),
            _ => Err("Invalid save command.  Use 'save ?' to see a list of valid settings.".into()),
        }
    }

    /// What `print` prints with these options (rules, as `DoCommandToFile` writes them, end
    /// with one more newline).
    fn printed(&mut self, opts: &str) -> String {
        let saved = std::mem::take(&mut self.out);
        let r = self.cmd_print(&["print".to_string(), opts.to_string()]);
        let mut t = std::mem::replace(&mut self.out, saved) + &r.unwrap_or_default();
        if !t.is_empty() {
            t.push('\n');
        }
        t
    }

    /// What `save agent` writes: the settings, the rules (`print -fcDrTu`) and semantic memory.
    fn agent_text(&mut self) -> Result<String, String> {
        let mut o = String::from("# Settings\n\n");
        let smem_on = self.smem_params.get("learning") == "on";
        if smem_on {
            o.push_str("smem -e\n");
        }
        if cfg!(feature = "epmem") && self.k.ep.p.learning {
            o.push_str("epmem -e\n");
        }
        o.push_str(&format!("chunk {}\n", self.chunk_param_value("learn")));
        for p in ["bottom-only", "add-osk", "allow-local-negations", "add-ltm-links", "max-chunks", "max-dupes"] {
            o.push_str(&format!("chunk {} {}\n", p, self.chunk_param_value(p)));
        }
        o.push_str(&format!(
            "soar max-elaborations {}\nsoar max-goal-depth {}\nsoar wait-snc {}\n",
            self.k.max_elaborations,
            self.k.max_goal_depth,
            if self.k.waitsnc { "on" } else { "off" }
        ));
        o.push_str("\n# Procedural Memory\n\n");
        o.push_str(&self.printed("-fcDrTu"));
        o.push('\n');
        // (an enabled semantic memory is connected to be saved)
        if smem_on {
            self.smem_params.connected = true;
        }
        if self.smem_params.connected && !self.k.smem().ltis.is_empty() {
            o.push_str("# Semantic Memory\n\n");
            o.push_str(&self.smem_export(None));
            o.push('\n');
        } else {
            o.push_str("# Semantic memory is not enabled.  Did not save.\n");
        }
        Ok(o)
    }

    /// `SMem_Manager::export_smem`: `smem --add` clauses for every long-term identifier with
    /// augmentations, or for one and all it reaches. (Soar orders the identifiers and the
    /// attributes by their addresses; here by identifier and by the store's symbol order.)
    pub(crate) fn smem_export(&self, root: Option<u64>) -> String {
        let d = self.k.smem();
        let ids: Vec<u64> = match root {
            None => {
                let mut v = d.ltis.clone();
                v.sort();
                v
            }
            Some(r) => {
                let mut seen = vec![r];
                let mut k = 0;
                while k < seen.len() {
                    for (_, v) in d.expand_soar(seen[k]) {
                        if let LVal::Lti(l) = v {
                            if !seen.contains(&l) {
                                seen.push(l);
                            }
                        }
                    }
                    k += 1;
                }
                seen
            }
        };
        let mut o = String::from("smem --add {\n");
        for n in ids {
            let kids = d.expand_soar(n);
            if kids.is_empty() {
                continue;
            }
            let mut slots: Vec<(crate::sym::Sym, Vec<String>)> = vec![];
            for (a, v) in kids {
                let s = match v {
                    LVal::Lti(l) => format!("@{}", l),
                    LVal::Const(c) => c.to_soar(),
                };
                match slots.iter_mut().find(|x| x.0 == a) {
                    Some(x) => x.1.push(s),
                    None => slots.push((a, vec![s])),
                }
            }
            o.push_str(&format!("(@{}", n));
            for (a, vs) in slots {
                o.push_str(&format!(" ^{}", a.to_soar()));
                for v in vs {
                    o.push(' ');
                    o.push_str(&v);
                }
            }
            o.push_str(")\n");
        }
        o.push_str("}\n");
        o
    }
}
