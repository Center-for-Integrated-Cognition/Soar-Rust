//! `decide` (Soar 9.6.6 `cli_decide.cpp`): the exploration policy and its parameters, the
//! numeric-indifferent mode, the random seed.

use super::Agent;
use crate::config::{self, ExploreCfg, Policy, Reducible, Reduction};

/// C++ `operator<<` on a double (6 significant digits, `%g`).
pub fn g6(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let e = x.abs().log10().floor() as i32;
    let s = if !(-5..6).contains(&e) {
        let sci = format!("{:.5e}", x);
        let (m, ex) = sci.split_once('e').unwrap();
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.').to_string() } else { m.to_string() };
        let ex: i32 = ex.parse().unwrap();
        format!("{}e{}{:02}", m, if ex < 0 { '-' } else { '+' }, ex.abs())
    } else {
        let t = format!("{:.*}", (5 - e).max(0) as usize, x);
        if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
    };
    s
}

fn policy_name(p: Policy) -> &'static str {
    match p {
        Policy::First => "first",
        Policy::Last => "last",
        Policy::Softmax => "softmax",
        Policy::EpsilonGreedy => "epsilon-greedy",
        Policy::Boltzmann => "boltzmann",
    }
}

fn red_name(r: Reduction) -> &'static str {
    match r {
        Reduction::Exponential => "exponential",
        Reduction::Linear => "linear",
    }
}

const INVALID: &str = "Invalid parameter value.";

impl Agent {
    pub fn cmd_decide(&mut self, argv: &[String]) -> Result<String, String> {
        let a: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
        let x = self.k.explore;
        match a.get(1).copied() {
            None => Ok(self.decide_summary()),
            Some("srand" | "set-random-seed") => {
                let seed: u32 = match a.get(2) {
                    Some(s) => s.parse().unwrap_or(0),
                    None => return Ok("Random number generator seed set to new random value.\n".into()),
                };
                if a.len() > 3 {
                    return Err("Syntax: decide set-random-seed [seed]".into());
                }
                self.k.rstate.rng.reseed(seed);
                self.settings.push(format!("srand {}", seed));
                Ok(format!("Random number generator seed set to {}\n", seed))
            }
            Some("indifferent-selection") => {
                let opts = &a[2..];
                let name = |o: &str| -> Option<char> {
                    Some(match o {
                        "-b" | "--boltzmann" => 'b',
                        "-g" | "--epsilon-greedy" => 'g',
                        "-f" | "--first" => 'f',
                        "-l" | "--last" => 'l',
                        "-x" | "--softmax" => 'x',
                        "-e" | "--epsilon" => 'e',
                        "-t" | "--temperature" => 't',
                        "-a" | "--auto-reduce" => 'a',
                        "-p" | "--reduction-policy" => 'p',
                        "-r" | "--reduction-rate" => 'r',
                        "-s" | "--stats" => 's',
                        _ => return None,
                    })
                };
                let flags: Vec<char> = opts.iter().filter(|o| o.starts_with('-')).filter_map(|o| name(o)).collect();
                if let Some(bad) = opts.iter().find(|o| o.starts_with('-') && name(o).is_none()) {
                    return Err(format!("No such option: {}\n{}", bad.trim_start_matches('-'), DECIDE_USE));
                }
                if flags.len() > 1 {
                    return Err("indifferent-selection takes only one option at a time.".into());
                }
                let args: Vec<&str> = opts.iter().filter(|o| !o.starts_with('-')).copied().collect();
                let Some(op) = flags.first().copied() else {
                    if !args.is_empty() {
                        return Err("Too many args.".into());
                    }
                    return Ok(policy_name(x.policy).into());
                };
                let param = |w: &str| -> Option<(&Reducible, &str)> {
                    match w {
                        "epsilon" => Some((&x.epsilon, "epsilon")),
                        "temperature" => Some((&x.temperature, "temperature")),
                        _ => None,
                    }
                };
                let set = |this: &mut Agent, line: String| -> Result<String, String> {
                    this.apply_explore(&line);
                    Ok(String::new())
                };
                let line = argv.join(" ");
                match op {
                    'b' | 'g' | 'f' | 'l' | 'x' => {
                        if !args.is_empty() {
                            return Err("Too many arguments.".into());
                        }
                        let pol = match op {
                            'b' => "--boltzmann",
                            'g' => "--epsilon-greedy",
                            'f' => "--first",
                            'l' => "--last",
                            _ => "--softmax",
                        };
                        set(self, format!("decide indifferent-selection {}", pol))
                    }
                    'e' | 't' => {
                        let r = if op == 'e' { &x.epsilon } else { &x.temperature };
                        match args.first() {
                            None => Ok(g6(r.value)),
                            Some(v) => {
                                let v: f64 = v.parse().map_err(|_| INVALID.to_string())?;
                                let ok = if op == 'e' { (0.0..=1.0).contains(&v) } else { v > 0.0 };
                                if !ok {
                                    return Err(INVALID.into());
                                }
                                set(self, format!("decide indifferent-selection --{} {}", if op == 'e' { "epsilon" } else { "temperature" }, args[0]))
                            }
                        }
                    }
                    'a' => match args.first() {
                        None => Ok((if x.auto_reduce { "on" } else { "off" }).into()),
                        Some(&"on") | Some(&"off") => set(self, format!("decide indifferent-selection --auto-reduce {}", args[0])),
                        _ => Err(INVALID.into()),
                    },
                    'p' => {
                        let Some((r, pn)) = args.first().and_then(|w| param(w)) else {
                            return Err(INVALID.into());
                        };
                        match args.get(1) {
                            None => Ok(red_name(r.policy).into()),
                            Some(&"linear") | Some(&"exponential") => {
                                set(self, format!("decide indifferent-selection --reduction-policy {} {}", pn, args[1]))
                            }
                            _ => Err(INVALID.into()),
                        }
                    }
                    'r' => {
                        let Some((r, pn)) = args.first().and_then(|w| param(w)) else {
                            return Err(INVALID.into());
                        };
                        let lin = match args.get(1) {
                            Some(&"linear") => true,
                            Some(&"exponential") => false,
                            _ => return Err(INVALID.into()),
                        };
                        match args.get(2) {
                            None => Ok(g6(if lin { r.lin_rate } else { r.exp_rate })),
                            Some(v) => {
                                let v: f64 = v.parse().map_err(|_| INVALID.to_string())?;
                                let ok = if lin { v >= 0.0 } else { (0.0..=1.0).contains(&v) };
                                if !ok {
                                    return Err(INVALID.into());
                                }
                                set(self, format!("decide indifferent-selection --reduction-rate {} {} {}", pn, args[1], args[2]))
                            }
                        }
                    }
                    's' => {
                        let mut o = format!(
                            "Exploration Policy: {}\nAutomatic Policy Parameter Reduction: {}\n\n",
                            policy_name(x.policy),
                            if x.auto_reduce { "on" } else { "off" }
                        );
                        for (n, r) in [("epsilon", &x.epsilon), ("temperature", &x.temperature)] {
                            o.push_str(&format!(
                                "{}: {}\n{} Reduction Policy: {}\n{} Reduction Rate (exponential/linear): {}/{}\n\n",
                                n,
                                g6(r.value),
                                n,
                                red_name(r.policy),
                                n,
                                g6(r.exp_rate),
                                g6(r.lin_rate)
                            ));
                        }
                        let _ = line;
                        Ok(o)
                    }
                    _ => unreachable!(),
                }
            }
            Some("numeric-indifferent-mode") => {
                let opts = &a[2..];
                let mut mode: Option<bool> = None;
                for o in opts {
                    match *o {
                        "-a" | "--average" | "--avg" => mode = Some(true),
                        "-s" | "--sum" => mode = Some(false),
                        o if o.starts_with('-') => return Err(format!("No such option: {}\n{}", o.trim_start_matches('-'), DECIDE_USE)),
                        _ => return Err("Too many arguments.".into()),
                    }
                }
                match mode {
                    None => Ok(format!(
                        "Current numeric indifferent mode: Soar will use the {} of numeric preferences.",
                        if x.avg { "average" } else { "sum" }
                    )),
                    Some(avg) => {
                        self.apply_explore(&format!("decide numeric-indifferent-mode {}", if avg { "--avg" } else { "--sum" }));
                        Ok(String::new())
                    }
                }
            }
            Some("predict") => {
                if a.len() != 2 {
                    return Err("predict takes no arguments.".into());
                }
                Ok(self.predict())
            }
            Some("select") => match a.len() {
                2 => Ok(match &self.k.select_operator {
                    Some(o) => o.clone(),
                    None => "No operator selected.".into(),
                }),
                3 => {
                    let mut t = a[2].to_string();
                    if let Some(c) = t.get(..1) {
                        t = c.to_uppercase() + &t[1..];
                    }
                    self.k.select_operator = Some(t);
                    Ok(format!("Operator {} will be selected.", a[2]))
                }
                _ => Err("Syntax: decide select <id>".into()),
            },
            Some("confidence") => self.decide_confidence(&a[2..]),
            Some("?" | "help") => Ok(self.decide_summary()),
            Some(_) => Err("Invalid decide command.  Use 'decide ?' to see a list of valid settings.".into()),
        }
    }

    /// `decide confidence` (Soar-Rust pilot): the uncertain impasse and its settings.
    fn decide_confidence(&mut self, a: &[&str]) -> Result<String, String> {
        use crate::kernel::confidence::Results;
        const USE: &str = "Syntax: decide confidence [impasse|expectation on|off | evidence|kinds|records|judge|spread|forget on|off | forget <count> | margin|z|variance|calm|budget|max-error|agree <value> | results auto|whole|start | rules]";
        if a == ["rules"] {
            let mut o = String::new();
            for (i, p) in self.k.prods.iter().enumerate().filter(|(_, p)| p.rl.rule && p.rl.conf.n() > 0.0) {
                let r = &p.rl;
                o.push_str(&format!("{}  value {}  error {}  updates {}  simulated {}\n", p.name, g6(r.ecr + r.efr), g6(self.k.conf_se2(i as u32).0.sqrt()), g6(r.conf.n()), g6(r.conf.sim.n)));
            }
            return Ok(o);
        }
        if let [name, v] = a {
            let x: Option<f64> = v.parse().ok().filter(|x: &f64| x.is_finite() && *x >= 0.0);
            let k = &mut self.k;
            match (*name, *v, x) {
                ("impasse", "on", _) => {
                    k.conf.sym = k.syms.intern(&crate::sym::Sym::str("uncertain"));
                    k.conf.impasse = true;
                }
                ("impasse", "off", _) => k.conf.impasse = false,
                ("expectation", "on" | "off", _) => k.expect_turn(*v == "on"),
                ("evidence", "on", _) => k.conf.plain = false,
                ("evidence", "off", _) => k.conf.plain = true,
                ("results", "auto", _) => k.conf.results = Results::Auto,
                ("results", "whole", _) => k.conf.results = Results::Whole,
                ("results", "start", _) => k.conf.results = Results::Start,
                ("kinds", "on" | "off", _) => k.conf.kinds = *v == "on",
                ("records", "on" | "off", _) => k.conf.records = *v == "on",
                ("judge", "on" | "off", _) => k.conf.judge = *v == "on",
                ("spread", "on" | "off", _) => k.conf.spread = *v == "on",
                ("forget", "on", _) => k.conf.forget = crate::kernel::forget::MANY,
                ("forget", "off", _) => k.conf.forget = 0,
                ("forget", _, Some(x)) => k.conf.forget = x as usize,
                ("margin", _, Some(x)) => k.conf.margin = x,
                ("z", _, Some(x)) => k.conf.z = x,
                ("variance", _, Some(x)) => k.conf.variance = x,
                ("calm", _, Some(x)) => k.conf.calm = x.max(0.0),
                ("budget", _, Some(x)) => k.conf.budget = x as u32,
                ("max-error", _, Some(x)) => k.conf.max_error = x,
                ("agree", _, Some(x)) => k.conf.agree = x as usize,
                _ => return Err(USE.into()),
            }
            return Ok(format!("confidence {} is now {}\n", name, v));
        }
        if !a.is_empty() {
            return Err(USE.into());
        }
        let c = &self.k.conf;
        let [made, better, equal, out, stuck] = c.stats;
        Ok(format!(
            "Decision confidence (Soar-Rust, not in Soar 9.6.6)\n  impasse    {}\n  expectation  {} (an impasse when a reward falls short)\n  margin     {}\n  z          {}\n  variance   {}\n  calm       {} ({} outcomes since the last surprise)\n  budget     {}\n  max-error  {}\n  agree      {}\n  evidence   {} (in printed and saved rules)\n  kinds      {} (real and simulated evidence apart)\n  records    {} (values from the one-step records)\n  judge      {} (the model, by its one-step outcomes)\n  spread     {} (imagined walks take the least tried of equally good operators)\n  forget     {} (RL rules from templates that were never updated, {} at least at a time: {} forgotten, {} made again)\n  results    {} (what a numeric result says of a value)\n  chunk allow-uncertain-operators  {}\nUncertain impasses: {} (ended better {}, equivalent {}, undecided {}, model no help {})\nFailed expectations: {} impasses, {} of them with nothing new to test\nRewards in substates: {} real, {} simulated; error of the model {}\nRules refused for uncertain selections: {}\nLearned over an uncertain selection: {} (same result either way), {} (numeric preference), {} (indifference), {} (competing operators), {} (a value)\nNumeric results that updated a chunk: {}\n",
            if c.impasse { "on" } else { "off" },
            if c.expect { "on" } else { "off" },
            g6(c.margin),
            g6(c.z),
            g6(c.variance),
            g6(c.calm),
            g6(c.unsurprised),
            c.budget,
            g6(c.max_error),
            c.agree,
            if c.plain { "off" } else { "on" },
            if c.kinds { "on" } else { "off" },
            if c.records { "on" } else { "off" },
            if c.judge { "on" } else { "off" },
            if c.spread { "on" } else { "off" },
            if c.forget > 0 { "on" } else { "off" },
            c.forget,
            c.old.count.0,
            c.old.count.1,
            match c.results {
                Results::Auto => "auto",
                Results::Whole => "whole",
                Results::Start => "start",
            },
            self.chunk_param_value("allow-uncertain-operators"),
            made,
            better,
            equal,
            out,
            stuck,
            c.exp.stats[0],
            c.exp.stats[1],
            c.traced[0],
            c.traced[1],
            g6(self.k.conf_bias2().sqrt()),
            c.refused,
            c.picks.stats[0],
            c.picks.stats[1],
            c.picks.stats[3],
            c.picks.lifts[0],
            c.picks.lifts[1],
            c.picks.stats[2]
        ))
    }

    /// Apply one exploration setting: to the settings a later `source` builds with, and to the
    /// agent's current exploration parameters (only the field the setting names).
    fn apply_explore(&mut self, line: &str) {
        let before = config::explore_config(&self.settings.join("\n")).0;
        self.settings.push(line.to_string());
        let after = config::explore_config(&self.settings.join("\n")).0;
        let e: &mut ExploreCfg = &mut self.k.explore;
        if before.policy != after.policy {
            e.policy = after.policy;
        }
        if before.auto_reduce != after.auto_reduce {
            e.auto_reduce = after.auto_reduce;
        }
        if before.avg != after.avg {
            e.avg = after.avg;
        }
        for (b, a, r) in [(before.epsilon, after.epsilon, &mut e.epsilon), (before.temperature, after.temperature, &mut e.temperature)] {
            if b.value != a.value {
                r.value = a.value;
            }
            if b.policy != a.policy {
                r.policy = a.policy;
            }
            if b.exp_rate != a.exp_rate {
                r.exp_rate = a.exp_rate;
            }
            if b.lin_rate != a.lin_rate {
                r.lin_rate = a.lin_rate;
            }
        }
    }

    fn decide_summary(&self) -> String {
        let x = self.k.explore;
        let line = |k: &str, v: &str| format!("{}{}{}\n", k, " ".repeat(55usize.saturating_sub(k.len() + v.len())), v);
        let mut o = String::new();
        o.push_str("=======================================================\n");
        o.push_str("                     Decide Summary\n");
        o.push_str("=======================================================\n");
        o.push_str(&line("Numeric indifference mode:", if x.avg { "avg" } else { "sum" }));
        o.push_str("-------------------------------------------------------\n");
        o.push_str(&line("Exploration Policy:", policy_name(x.policy)));
        o.push_str(&line("Automatic Policy Parameter Reduction:", if x.auto_reduce { "on" } else { "off" }));
        o.push_str(&line("Epsilon:", &format!("{:.6}", x.epsilon.value)));
        o.push_str(&line("Epsilon Reduction Policy:", red_name(x.epsilon.policy)));
        o.push_str(&line("Temperature:", &format!("{:.6}", x.temperature.value)));
        o.push_str(&line("Temperature Reduction Policy:", red_name(x.temperature.policy)));
        o.push_str("-------------------------------------------------------\n\n");
        o.push_str("Use 'decide ?' for a command overview or 'help decide' for the manual page.\n");
        o
    }
}

impl Agent {
    /// `predict_get`.
    fn predict(&mut self) -> String {
        self.k.predict_get()
    }
}

/// The line Soar's option parser adds to an unknown option of `decide`.
const DECIDE_USE: &str = "Use 'decide ?' or 'help decide' to learn more about the decide command.";
