//! The `visualize` command (cli_visualize.cpp; the kernel's `GraphViz_Visualizer`,
//! `WM_Visualization_Map`, `epmem_visualize_episode` and the explainer's `viz_` routines):
//! working memory, the long-term memories and the explainer's analysis as GraphViz files.
//!
//! The files are Soar 9.6.6's, but for some slips there that keep GraphViz from drawing its
//! graphs, or draw them wrong: its `<FONTCOLOR=` is `<FONT COLOR=` here, an action's preference is
//! inside its table cell, an arrow's end at a condition whose identifier has several tests is at
//! that cell, and with `rule-format name` the learned rule's node has the name
//! its edges use. A constant's node (`memory-format node`) has a `#` before its number, without
//! which `1` and `12` could share a name. Text is also escaped where a symbol's name would break the file.

use super::print::WmIx;
use super::vizcolors::COLORS;
use super::Agent;
use crate::kernel::list::NIL;
use crate::smem::LVal;
use crate::sym::Sym;
use std::collections::HashMap;
use std::process::Command;

const INTRO: &str = "Visualize creates graphical representations of Soar's memory systems and past learning events.\n\nUse 'visualize ?' and 'help visualize' to learn more about the visualize command.\n";
const TABLE: &str = "<TABLE BORDER=\"0\" CELLBORDER=\"1\" CELLSPACING=\"0\" CELLPADDING=\"4\">\n";

const PARAMS: [&str; 23] = [
    "memory-format", "rule-format", "line-style", "separate_states", "architectural-wmes", "use-joined-identities", "color-identities", "file-name",
    "use-same-file", "generate-image", "image-type", "viewer-launch", "editor-launch", "print", "wm", "smem", "epmem", "last-item-printed",
    "instantiations", "ebc_analysis", "identity_graph", "help", "?",
];

/// `Viz_Parameters`, and what the visualizer keeps between graphs.
#[derive(Clone, Debug)]
pub struct Viz {
    node: bool,
    name_only: bool,
    line_style: String,
    separate_states: bool,
    arch: bool,
    joined: bool,
    color: bool,
    file: String,
    same_file: bool,
    image: bool,
    image_type: String,
    viewer: bool,
    editor: bool,
    print: bool,
    file_count: u64,
    unique: u64,
    next_color: usize,
    colors: HashMap<u64, usize>,
    /// `Explain::changed` when `colors` was last used.
    changed: u64,
}

impl Default for Viz {
    fn default() -> Self {
        Viz {
            node: false,
            name_only: false,
            line_style: "polyline".into(),
            separate_states: true,
            arch: false,
            joined: true,
            color: false,
            file: "soar_viz".into(),
            same_file: false,
            image: true,
            image_type: "svg".into(),
            viewer: true,
            editor: false,
            print: false,
            file_count: 0,
            unique: 0,
            next_color: 0,
            colors: HashMap::new(),
            changed: 0,
        }
    }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

impl Viz {
    fn flag(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "separate_states" => &mut self.separate_states,
            "architectural-wmes" => &mut self.arch,
            "use-joined-identities" => &mut self.joined,
            "color-identities" => &mut self.color,
            "use-same-file" => &mut self.same_file,
            "generate-image" => &mut self.image,
            "viewer-launch" => &mut self.viewer,
            "editor-launch" => &mut self.editor,
            "print" => &mut self.print,
            _ => return None,
        })
    }

    fn get(&mut self, name: &str) -> String {
        match name {
            "memory-format" => if self.node { "node" } else { "record" }.into(),
            "rule-format" => if self.name_only { "name" } else { "full" }.into(),
            "line-style" => self.line_style.clone(),
            "file-name" => self.file.clone(),
            "image-type" => self.image_type.clone(),
            _ => on_off(self.flag(name).is_some_and(|b| *b)).into(),
        }
    }

    /// Whether the value is one the setting takes.
    fn set(&mut self, name: &str, v: &str) -> bool {
        match (name, v) {
            ("memory-format", "node" | "record") => self.node = v == "node",
            ("rule-format", "name" | "full") => self.name_only = v == "name",
            ("line-style", _) => self.line_style = v.into(),
            ("file-name", _) => self.file = v.into(),
            ("image-type", _) => self.image_type = v.into(),
            (_, "on" | "off") => match self.flag(name) {
                Some(b) => *b = v == "on",
                None => return false,
            },
            _ => return false,
        }
        true
    }

    /// `print_visualization_settings`.
    fn settings(&self) -> String {
        let row = |name: &str, val: String, text: &str| {
            let l = format!("{}{}{}", name, " ".repeat(51usize.saturating_sub(name.len() + val.len()).max(1)), val);
            format!("{}{}{}\n", l, " ".repeat(54usize.saturating_sub(l.len()).max(1)), text)
        };
        let two = |b: bool, x: &str, y: &str| {
            format!("[ {} | {}]", if b { x.to_uppercase() } else { x.into() }, if b { y.into() } else { y.to_uppercase() })
        };
        let sw = |b: bool| if b { "[ ON | off ]" } else { "[ on | OFF ]" }.to_string();
        let mut o = String::from("======= Visualization Commands and Settings =======\n");
        o += &row("visualize ?", String::new(), "Print this help listing");
        o += &row("visualize [wm | smem | epmem] [id] [depth]", String::new(), "Visualize contents of memory system");
        o += &row("visualize [ identity_graph | ebc_analysis]", String::new(), "Visualize EBC explainer analysis");
        o += "------------------ Presentation -------------------\n";
        o += &row("rule-format", two(self.name_only, "name", "full"), "Print all conditions and actions or just the rule name");
        o += &row("memory-format", two(self.node, "node", "record"), "Print memories as records or just simple nodes");
        o += &row("line-style", self.line_style.clone(), "GraphViz line style that will be used");
        o += &row("separate-states", sw(self.separate_states), "Create links between different goal states");
        o += &row("architectural-wmes", sw(self.arch), "Include WMEs created by the Soar architecture");
        o += &row("color-identities", sw(self.color), "Color identities differently");
        o += &row("use-joined-identities", sw(self.joined), "Color using final joined identities");
        o += "------------------ File Handling ------------------\n";
        o += &row("file-name", self.file.clone(), "");
        o += &row("use-same-file", sw(self.same_file), "Whether to create new files each time");
        o += &row("generate-image", sw(self.image), "Whether an image should be created");
        o += &row("image-type", self.image_type.clone(), "Image type that will be generated");
        o += "------------------ Post Actions -------------------\n";
        o += &row("viewer-launch", sw(self.viewer), "Launch image in viewer");
        o += &row("editor-launch", sw(self.editor), "Open data file in editor");
        o += &row("print-debug", sw(self.print), "Print data file to screen for debugging");
        o += "\n";
        o += &row("To change a setting:", String::new(), "visualize <setting> [<value>]");
        o += &row("For a detailed explanation of these settings:", String::new(), "help visualize");
        o
    }

    /// `get_next_filename`.
    fn next_file(&mut self) -> String {
        if self.same_file {
            return self.file.clone();
        }
        loop {
            self.file_count += 1;
            let f = format!("{}{}", self.file, self.file_count);
            if !std::path::Path::new(&format!("{}.gv", f)).exists() {
                return f;
            }
        }
    }

    /// `get_color_for_id`: a cell's color attribute for an identity (0: none).
    fn color_of(&mut self, id: u64) -> String {
        if id == 0 || !self.color {
            return " ".into();
        }
        let next = &mut self.next_color;
        let c = *self.colors.entry(id).or_insert_with(|| {
            let c = *next;
            *next = if c + 1 == COLORS.len() { 1 } else { c + 1 };
            c
        });
        format!(" BGCOLOR=\"#{:06x}\" ", COLORS[c])
    }

    fn start(&self, left_right: bool) -> String {
        format!(
            "digraph g {{\n   node [shape = \"box\" fontsize = \"16\"];\n   edge [];\n   graph [ rankdir = \"{}\" splines = \"{}\"];\n",
            if left_right { "LR" } else { "TD" },
            quoted(&self.line_style)
        )
    }
}

/// Text in an HTML-like label.
fn html(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Text in a quoted string.
fn quoted(t: &str) -> String {
    html(t).replace('\\', "\\\\").replace('"', "\\\"")
}

/// A symbol as it is, without the bars that would make it read back the same.
fn plain(y: &Sym) -> String {
    match y {
        Sym::Str(s) => s.to_string(),
        _ => y.to_soar(),
    }
}

/// A row of an attribute and its value.
fn row(g: &mut String, a: &str, v: &str) {
    g.push_str(&format!("                <TR> <TD  > {}</TD><TD  > {}</TD> </TR>\n", html(a), html(v)));
}

/// `viz_id_and_augs`: the start and end of a memory object's table.
fn record_start(g: &mut String, id: &str) {
    g.push_str(&format!(
        "   \"{}\" [\n      colorscheme=\"X11\"\n      penwidth = \"0\"\n      label = <{}                <TR> <TD COLSPAN=\"3\">{}</TD> </TR>\n",
        quoted(id),
        TABLE,
        html(id)
    ));
}

const RECORD_END: &str = "              </TABLE>\n              >\n   ];\n\n";

fn edge(from: &str, to: &str, label: &str) -> String {
    format!("\"{}\":s -> \"{}\":n [label = \"{}\"]\n", quoted(from), quoted(to), quoted(label))
}

/// `viz_wme`, `viz_wme_terminal`: a node of its own.
fn node(g: &mut String, name: &str, shape: &str, label: &str) {
    g.push_str(&format!("   \"{}\" [\n      colorscheme=\"X11\"\n      shape = \"{}\"\n      label = \"{}\"\n   ];\n\n\n", quoted(name), shape, quoted(label)));
}

impl Agent {
    /// `visualize` (`DoVisualize`).
    pub(crate) fn cmd_visualize(&mut self, argv: &[String]) -> Result<String, String> {
        let args = &argv[1..];
        if args.len() > 3 {
            return Err("Too many arguments for the 'visualize' command.".into());
        }
        let Some(a1) = args.first() else { return Ok(INTRO.into()) };
        // (`param_container::get`: a name, or a prefix of one name only)
        let mut name = PARAMS.iter().copied().find(|p| p == a1);
        if name.is_none() {
            let mut m: Vec<&str> = PARAMS.iter().copied().filter(|p| p.starts_with(a1.as_str())).collect();
            match m.len() {
                0 => {}
                1 => name = Some(m[0]),
                _ => self.print(&super::explaincmd::ambiguous(&mut m)),
            }
        }
        let Some(name) = name else {
            return Err("Invalid visualize sub-command.  Use 'soar ?' to see a list of valid sub-commands and settings.".into());
        };
        let (a2, a3) = (args.get(1).map(|s| s.as_str()), args.get(2).map(|s| s.as_str()));
        let graph = match name {
            "wm" => {
                let bad_id = || "Invalid identifier specified to visualize".to_string();
                let id = a2.map(|t| self.k.find_id_name(t).ok_or_else(bad_id)).transpose()?;
                let depth = match a3 {
                    None => 1,
                    Some(d) => d.trim().parse::<i32>().ok().filter(|d| *d >= 1).ok_or("Invalid depth specified to visualize")?,
                };
                self.viz_wm(id, depth as i64)
            }
            "smem" => {
                self.smem_params.connected = true;
                let lti = a2.map(|t| self.viz_lti(t)).transpose()?;
                let depth = match a3 {
                    None => 1,
                    Some(d) => d.trim().parse::<i32>().ok().filter(|d| *d >= 0).ok_or("Invalid depth parameter for visualize command.")?,
                };
                self.viz_smem(lti, depth as u64)
            }
            "epmem" => {
                let t = a2.and_then(|t| t.trim().parse::<u64>().ok()).filter(|t| *t >= 1).ok_or("Please specify a valid episode id.")?;
                self.print("========================================\n    Visualization of Episodic Memory    \n========================================\n");
                self.k.viz_episode(t)
            }
            "last-item-printed" | "instantiations" | "ebc_analysis" | "identity_graph" => {
                if a2.is_some() {
                    return Err("Explanation visualization cannot take an additional argument.\n\n".into());
                }
                if self.k.explain.discussed_rec().is_none() {
                    return Err("Please first specify the chunk you want to visualize with the command 'explain [chunk-name]' or 'explain chunk [chunk ID]'.\n\n".into());
                }
                self.viz_explain(name)
            }
            "help" | "?" => return Ok(self.viz.settings()),
            _ => {
                return match a2 {
                    None => Ok(format!("{} is {}\n", name, self.viz.get(name))),
                    Some(v) if self.viz.set(name, v) => Ok(format!("{} is now {}\n", name, v)),
                    Some(_) => Err("Invalid argument for visualize command. Use 'visualize ?' to see a list of valid sub-commands.".into()),
                }
            }
        };
        if graph.is_empty() {
            return Err("Visualization produced nothing.".into());
        }
        self.print("Generating visualization...\n");
        self.viz_files(&graph)?;
        Ok(if self.viz.print { graph + "\n" } else { String::new() })
    }

    /// The graph's file, its image, and the programs that show them.
    fn viz_files(&mut self, graph: &str) -> Result<(), String> {
        let mut file = self.viz.next_file();
        if file.starts_with('-') {
            // (not an option of the programs it is given to)
            file.insert_str(0, "./");
        }
        let gv = format!("{}.gv", file);
        std::fs::write(&gv, graph).map_err(|_| "Error:  Could not open visualization file!\n\n")?;
        let image = format!("{}.{}", file, self.viz.image_type);
        if self.viz.image || self.viz.viewer {
            let done = Command::new("dot").arg(format!("-T{}", self.viz.image_type)).args([&gv, "-o", &image]).status();
            if !done.is_ok_and(|s| s.success()) {
                return Err("Error: Could not generate visualization image because `dot` command failed. Do you have GraphViz installed?!\n\n".into());
            }
        }
        if self.viz.viewer && !open_file(&image) {
            return Err("Error: Could not generate visualization image because failed to open file generated by `dot` command.\n\n".into());
        }
        if self.viz.editor && !open_file(&gv) {
            return Err("Error: Could not open .gv file for editing.\n\n".into());
        }
        Ok(())
    }

    /// `visualize_wm`: the elements Soar's `WM_Visualization_Map` collects, by identifier in
    /// the order the identifiers were made (Soar: of their addresses).
    fn viz_wm(&mut self, root: Option<u64>, depth: i64) -> String {
        let mut augs: std::collections::BTreeMap<u64, Vec<(Sym, Sym)>> = Default::default();
        let view = self.k.wm_view();
        let arch = self.viz.arch;
        match root {
            None => {
                for (w, _, h) in view {
                    if arch || !self.viz_arch_wme(h) {
                        augs.entry(w.id).or_default().push((w.attr, w.val));
                    }
                }
            }
            Some(n) => {
                let mut wm: WmIx = HashMap::new();
                let mut hidden = std::collections::HashSet::new();
                for (w, tt, h) in view {
                    if !arch && self.viz_arch_wme(h) {
                        hidden.insert(tt);
                    }
                    wm.entry(w.id).or_default().push(w);
                }
                let mut marks = HashMap::new();
                self.mark_depths(&wm, n, depth, &mut marks);
                // (`add_wmes_of_id`, depth first)
                let mut seen = std::collections::HashSet::new();
                let mut stack = vec![(n, depth)];
                while let Some((id, d)) = stack.pop() {
                    let md = marks.get(&id).copied().unwrap_or(d);
                    if md > d || !seen.insert(id) {
                        continue;
                    }
                    let mut next = vec![];
                    for w in self.augs_sorted(&wm, id) {
                        if md > 1 {
                            next.extend([&w.attr, &w.val].into_iter().filter_map(|y| if let Sym::Id(m) = y { Some((*m, md - 1)) } else { None }));
                        }
                        if !hidden.contains(&self.disp_tt(&w)) {
                            augs.entry(id).or_default().push((w.attr, w.val));
                        }
                    }
                    stack.extend(next.into_iter().rev());
                }
            }
        }
        let is_state = |k: &crate::kernel::core::Kernel, n: u64| {
            let s = k.gsym(n);
            s != NIL && (k.isa_goal(s) || k.idd(s).isa_impasse)
        };
        let mut g = self.viz.start(false);
        let mut links = String::new();
        for (id, list) in augs {
            let id = self.k.gname(id);
            if self.viz.node {
                node(&mut g, &id, "circle", &id);
                for (a, v) in list {
                    let to = match &v {
                        Sym::Id(n) => {
                            if self.viz.separate_states && is_state(&self.k, *n) {
                                continue;
                            }
                            self.k.gname(*n)
                        }
                        _ => {
                            self.viz.unique += 1;
                            let label = plain(&v);
                            let name = format!("{}#{}", label, self.viz.unique);
                            node(&mut g, &name, "box", &label);
                            name
                        }
                    };
                    g.push_str(&edge(&id, &to, &self.k.sname(&a)));
                    g.push('\n');
                }
            } else {
                record_start(&mut g, &id);
                for (a, v) in list {
                    let (a, t) = (self.k.sname(&a), self.k.sname(&v));
                    match v {
                        Sym::Id(n) if !(self.viz.separate_states && is_state(&self.k, n)) => links.push_str(&edge(&id, &t, &a)),
                        _ => row(&mut g, &a, &t),
                    }
                }
                g.push_str(RECORD_END);
                g.push('\n');
            }
        }
        g + &links + "}\n"
    }

    /// An element with no instantiation behind it, a rule's or one that stands for a memory
    /// retrieval or an impasse's candidate (`w->preference->inst->prod_name`).
    fn viz_arch_wme(&self, h: u32) -> bool {
        let p = self.k.wmes.get(h).pref;
        p == NIL || self.k.prefs.get(p).inst == NIL
    }

    /// The long-term identifier an argument names (`@3`, `3` or an alias).
    fn viz_lti(&self, t: &str) -> Result<u64, String> {
        let t = t.trim();
        let b = t.strip_prefix('@').unwrap_or(t).trim_start();
        if b.is_empty() {
            return Err(if t.is_empty() { "Value not found." } else { "Nothing found after @" }.into());
        }
        let db = self.k.smem();
        let v = match b.parse::<u64>() {
            Ok(n) => crate::parse::CliVal::Lti(n),
            _ => crate::parse::CliVal::Alias(b.trim_matches('|').into()),
        };
        db.cli_lti(&v).filter(|n| db.ltis.contains(n)).ok_or_else(|| "Invalid long-term identifier for visualize command.".into())
    }

    /// `visualize_smem`: the whole store, or an identifier and what it links to (breadth
    /// first; depth 0 is no limit).
    fn viz_smem(&self, root: Option<u64>, depth: u64) -> String {
        let db = self.k.smem();
        let mut ids = vec![];
        match root {
            None => {
                ids = db.ltis.clone();
                ids.sort();
            }
            Some(n) => {
                let mut seen = std::collections::HashSet::new();
                let mut q = std::collections::VecDeque::from([(n, 0)]);
                while let Some((x, d)) = q.pop_front() {
                    if !ids.contains(&x) {
                        ids.push(x);
                    }
                    for (_, v) in db.expand(x) {
                        if let LVal::Lti(m) = v {
                            if seen.insert(m) && (depth == 0 || d + 1 < depth) {
                                q.push_back((m, d + 1));
                            }
                        }
                    }
                }
            }
        }
        let mut g = self.viz.start(false);
        let mut links = String::new();
        for n in ids {
            let id = format!("@{}", n);
            record_start(&mut g, &id);
            // (an attribute's values together)
            let mut slots: Vec<(Sym, Vec<LVal>)> = vec![];
            for (a, v) in db.expand(n) {
                match slots.iter_mut().find(|s| s.0 == a) {
                    Some(s) => s.1.push(v),
                    None => slots.push((a, vec![v])),
                }
            }
            for (a, vs) in slots {
                for v in vs {
                    match v {
                        LVal::Lti(m) => links.push_str(&edge(&id, &format!("@{}", m), &a.to_soar())),
                        LVal::Const(c) => row(&mut g, &a.to_soar(), &c.to_soar()),
                    }
                }
            }
            g.push_str(RECORD_END);
            g.push('\n');
        }
        g + &links + "}\n"
    }
}

/// Show a file in the program the system has for it.
fn open_file(f: &str) -> bool {
    if cfg!(windows) {
        // (Explorer's exit code says nothing)
        return Command::new("explorer").arg(f.replace('/', "\\")).spawn().is_ok();
    }
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    Command::new(opener).arg(f).status().is_ok_and(|s| s.success())
}

impl crate::kernel::core::Kernel {
    /// `epmem_visualize_episode` (nothing for an episode there is not).
    fn viz_episode(&mut self, t: u64) -> String {
        self.ep_attach();
        let Some(db) = self.ep.db.as_ref().filter(|db| db.valid_ep(t as i64)) else { return String::new() };
        let (ids, consts) = db.episode_edges_seq(t);
        let text = |h: u32| plain(db.rhash(h)).replace('\\', "\\\\").replace('"', "\\\"");
        let mut stis = std::collections::BTreeSet::from([0]);
        let mut ltis = std::collections::BTreeMap::new();
        for e in &ids {
            if e.3 == 0 {
                stis.insert(e.2);
            } else {
                ltis.entry(e.2).or_insert(e.3);
            }
        }
        let mut g = String::from("digraph epmem {\nnode [ shape = circle ];\n");
        for n in stis {
            g.push_str(&format!("ID_{} ", n));
        }
        g.push_str(";\nnode [ shape = doublecircle ];\n");
        for (n, l) in ltis {
            g.push_str(&format!("ID_{} [ label=\"@{}\" ];\n", n, l));
        }
        g.push('\n');
        for (p, a, c, _) in ids {
            g.push_str(&format!("ID_{} -> ID_{} [ label=\"{}\" ];\n", p, c, text(a)));
        }
        g.push_str("node [ shape = plaintext ];\n");
        for (k, _, _, v) in &consts {
            g.push_str(&format!("C_{} [ label=\"{}\" ];\n", k, text(*v)));
        }
        for (k, p, a, _) in &consts {
            g.push_str(&format!("ID_{} -> C_{} [ label=\"{}\" ];\n", p, k, text(*a)));
        }
        g + "\n}\n"
    }
}

/// The explainer's graphs.
mod rules {
    use super::*;
    use crate::cli::prodprint::RuleAct;
    use crate::kernel::explain::*;
    use crate::kernel::trace::pref_char;

    /// The identity a cell is colored by.
    fn color_id(v: &Viz, id: u64, own: u64) -> u64 {
        if v.joined || own == 0 {
            id
        } else {
            own
        }
    }

    fn cell_start(border: bool, attrs: &str, port: Option<(char, u64, char)>) -> String {
        let port = port.map_or(String::new(), |(t, id, side)| format!("PORT=\"{}_{}_{}\"", t, id, side));
        format!("<TD{}{}{}> ", if border { " BORDER=\"3\"" } else { " " }, attrs, port)
    }

    /// One test's cell: its text and identity.
    #[allow(clippy::too_many_arguments)]
    fn test_cell(v: &mut Viz, text: &str, p: Option<&TPart>, hat: &str, port: Option<(char, u64, char)>, acc: bool, sup: bool, color: bool) -> String {
        let (id, own) = p.map_or((0, 0), |p| (p.id, p.own));
        let c = v.color_of(if id == 0 || !color { 0 } else { color_id(v, id, own) });
        let ids = match (id, own) {
            (0, 0) => " ".into(),
            (_, 0) => format!(" [{}]", id),
            _ => format!(" [{}->{}]", own, id),
        };
        format!("{}{}{}{}{}</TD>", cell_start(sup, &c, port), hat, html(text), html(&ids), if acc { "+ " } else { "" })
    }

    /// `viz_combo_test` and `viz_matched_test`: a condition's field, `parts` the texts of its
    /// tests and `ids` what holds their identities, matched up by place as 9.6.6 does.
    /// Without its rule (`matched`), only equality tests are colored.
    #[allow(clippy::too_many_arguments)]
    fn field(v: &mut Viz, parts: &[String], ids: &[Option<&TPart>], c: &CondRec, f: usize, sup: bool, matched: bool) -> String {
        let acc = c.acc && f == 2;
        let color = |p: Option<&TPart>| !matched || p.is_some_and(|p| p.ty == crate::kernel::chunk::TT::Eq);
        let hat = match (f, c.kind) {
            (1, 1) => "-^",
            (1, _) => "^",
            _ => "",
        };
        if let [t] = parts {
            // (a rule's plain test for a field that the instantiation tested more: no identity)
            let p = if ids.len() == 1 { ids[0] } else { None };
            let port = if f == 1 { None } else { Some(('c', c.id, if f == 0 { 'l' } else { 'r' })) };
            return test_cell(v, t, p, hat, port, acc, sup, color(p));
        }
        // (colored by its equality test)
        let eq = ids.iter().flatten().find(|p| p.ty == crate::kernel::chunk::TT::Eq);
        let col = eq.map_or(0, |p| if p.id == 0 { 0 } else { color_id(v, p.id, p.own) });
        let col = v.color_of(col);
        let mut g = format!("\n                {}{}", cell_start(sup, &col, (f == 0).then_some(('c', c.id, 'l'))), TABLE);
        for (i, t) in parts.iter().enumerate() {
            let p = if ids.len() > 1 && i < ids.len() {
                ids[i]
            } else {
                // (its one test, or its last, goes with every test of a variable)
                let r = t.rsplit(' ').next().unwrap();
                ids.last().copied().flatten().filter(|_| r.starts_with('<') && r.ends_with('>') && !t.starts_with("<<"))
            };
            g.push_str(&format!("                <TR> {} </TR>\n", test_cell(v, t, p, "", None, acc, sup, color(p))));
        }
        g + "              </TABLE>\n</TD>\n"
    }

    fn table_start(r: &InstRec, chunk: bool) -> String {
        if chunk {
            format!(
                "   chunk{} [\n      style = \"dashed, bold, rounded\"\n      colorscheme=\"X11\"\n      label = <{}                <TR> <TD COLSPAN=\"3\" BGCOLOR=\"BLUE\"> <FONT COLOR=\"YELLOW\">{} (i {})</FONT></TD> </TR>\n",
                r.i_id, TABLE, html(&r.name), r.i_id
            )
        } else {
            format!(
                "   rule{} [\n      colorscheme=\"X11\"\n      penwidth = \"0\"\n      \n      label = <{}                <TR> <TD COLSPAN=\"3\" BGCOLOR=\"BLACK\"> <FONT COLOR=\"WHITE\">Instantiation (i {}) of rule<BR/>{}</FONT></TD></TR>\n",
                r.i_id, TABLE, r.i_id, html(&r.name)
            )
        }
    }

    /// `viz_preference`.
    fn preference(a: &ActRec) -> String {
        let s = |k: usize| html(a.sym[k].as_deref().unwrap_or(""));
        let ch = html(&pref_char(a.ty).to_string());
        let port = |side| cell_start(false, " ", Some(('a', a.id, side)));
        let plain = cell_start(false, " ", None);
        let mut g = format!("                <TR> {}{}</TD>{}{}</TD>", port('l'), s(0), plain, s(1));
        if a.sym[3].is_some() {
            g.push_str(&format!("{}{}</TD>{} {} {}</TD>", plain, s(2), port('r'), ch, s(3)));
        } else {
            g.push_str(&format!("{} {} {}</TD>", port('r'), s(2), ch));
        }
        g + " </TR>"
    }

    /// `viz_action`, for an action that makes a preference.
    fn action(v: &mut Viz, a: &ActRec, s: &[Option<String>; 4], ch: char) -> String {
        let mut cell = |k: usize, side: Option<char>, more: &str| {
            let c = v.color_of(color_id(v, a.inst[k], a.own[k]));
            let ids = match &a.funcs[k] {
                Some(f) if !f.only_ids.is_empty() => format!(" [{} ]", f.only_ids),
                _ if a.own[k] != 0 => format!(" [{}->{}]", a.own[k], a.inst[k]),
                _ if a.inst[k] != 0 => format!(" [{}]", a.inst[k]),
                _ => String::new(),
            };
            format!("{}{}{}{}</TD>", cell_start(false, &c, side.map(|x| ('a', a.id, x))), html(s[k].as_deref().unwrap_or("")), html(&ids), html(more))
        };
        let g = cell(0, Some('l'), "") + &cell(1, None, "");
        let g = if s[3].is_some() { g + &cell(2, None, &format!(" {}", ch)) + &cell(3, Some('r'), "") } else { g + &cell(2, Some('r'), &format!(" {}", ch)) };
        format!("                <TR> {} </TR>", g)
    }

    fn connect(from: u64, c: &ChunkRec, name_only: bool) -> String {
        format!("   rule{} -> {}{}[style = \"dashed\"  penwidth = \"2\"]\n", from, if name_only { "rule" } else { "chunk" }, c.inst)
    }

    impl Agent {
        pub(super) fn viz_explain(&mut self, what: &str) -> String {
            if self.viz.changed != self.k.explain.changed {
                self.viz.changed = self.k.explain.changed;
                self.viz.colors.clear();
            }
            let mut g = self.viz.start(true);
            let c = self.k.explain.discussed_rec().unwrap().clone();
            let last = self.k.explain.last_printed;
            match what {
                "identity_graph" => {
                    for m in c.maps.values().flatten().filter(|m| m.to != 0) {
                        g.push_str(&format!("   Identity_{} -> Identity_{}[style = \"dashed\"  penwidth = \"2\"]\n", m.from, m.to));
                    }
                }
                "last-item-printed" if last != 0 => self.viz_inst(&mut g, last, false),
                "last-item-printed" => self.viz_chunk(&mut g, &c),
                _ => {
                    for &i in &c.backtraced {
                        self.viz_inst(&mut g, i, false);
                    }
                    for r in c.backtraced.iter().filter_map(|i| self.k.explain.insts.get(i)) {
                        for k in r.conds.iter().filter(|k| k.level == r.level) {
                            let Some(p) = k.parent else { continue };
                            g.push_str(&if self.viz.name_only {
                                format!("   rule{}:e-> rule{}:w\n", p, k.mine.unwrap_or(r.i_id))
                            } else {
                                format!("   rule{}:a_{}_r -> rule{}:c_{}_l\n", p, k.parent_action.unwrap_or(0), k.mine.unwrap_or(r.i_id), k.id)
                            });
                        }
                    }
                    if what == "ebc_analysis" {
                        self.viz_chunk(&mut g, &c);
                    }
                }
            }
            g + "}\n"
        }

        /// `chunk_record::visualize`.
        fn viz_chunk(&mut self, g: &mut String, c: &ChunkRec) {
            self.viz_inst(g, c.inst, true);
            for from in std::iter::once(c.base).chain(c.results.iter().copied()) {
                g.push_str(&connect(from, c, self.viz.name_only));
            }
        }

        /// `instantiation_record::visualize`.
        fn viz_inst(&mut self, g: &mut String, id: u64, chunk: bool) {
            let Some(r) = self.k.explain.insts.get(&id).map(|r| self.explain_named(r)) else { return };
            if self.viz.name_only {
                g.push_str(&format!(
                    "   rule{} [\n      colorscheme=\"X11\"\n      shape = \"box\" style = \"rounded\"\n      label = \"{} (i {})\"\n   ];\n\n",
                    id,
                    quoted(&r.name),
                    id
                ));
                return;
            }
            if r.conds.is_empty() {
                return;
            }
            // (without its rule, or for the working memory trace, as it matched)
            let rule = if self.k.explain.explanation_trace { self.explain_rule_parts(&r) } else { None };
            g.push_str(&table_start(&r, chunk));
            let mut in_ncc = false;
            for (i, c) in r.conds.iter().enumerate() {
                if i > 0 {
                    g.push('\n');
                }
                if rule.is_none() && in_ncc && c.kind != 2 {
                    g.push_str("                <TR> <TD COLSPAN=\"3\" ALIGN=\"LEFT\"> } </TD> </TR>\n");
                    in_ncc = false;
                }
                if !in_ncc && c.kind == 2 {
                    g.push_str("                <TR> <TD COLSPAN=\"3\" ALIGN=\"LEFT\"> -{ </TD> </TR>\n");
                    in_ncc = true;
                }
                let sup = r.level > 0 && c.level < r.level;
                g.push_str("                <TR> ");
                let line = rule.as_ref().map(|(l, _)| l.get(i));
                for f in 0..3 {
                    let t = &c.f[f];
                    let own: Vec<String> = t.parts.iter().map(|p| p.text.clone()).collect();
                    let mut ids: Vec<Option<&TPart>> = t.parts.iter().map(Some).collect();
                    let with_state = |mut v: Vec<String>| {
                        v.insert(0, "state".into());
                        v
                    };
                    let (parts, sup) = match line {
                        Some(Some(l)) => {
                            if t.goal {
                                ids.insert(0, None);
                            }
                            (l[f].clone(), sup)
                        }
                        // (a deep copy tests more than its rule's conditions)
                        Some(None) if t.goal => {
                            ids.insert(0, None);
                            (with_state(own), false)
                        }
                        Some(None) => (own, false),
                        None => (own, sup),
                    };
                    g.push_str(&field(&mut self.viz, &parts, &ids, c, f, sup, !matches!(line, Some(Some(_)))));
                }
                g.push_str(" </TR>");
                // (the last member of the conjunctive negation)
                if rule.is_some() && in_ncc && !r.conds.get(i + 1).is_some_and(|n| n.kind == 2 && n.group == c.group) {
                    g.push_str("                <TR> <TD COLSPAN=\"3\" ALIGN=\"LEFT\"> } </TD> </TR>\n");
                    in_ncc = false;
                }
            }
            g.push_str(if in_ncc { "                <TR> <TD COLSPAN=\"3\" ALIGN=\"LEFT\"> } </TD> </TR>\n" } else { "\n" });
            g.push_str("                <TR> <TD COLSPAN=\"3\"> ----&gt; </TD> </TR>");
            if r.acts.is_empty() {
                g.push_str("<TR><TD> Empty RHS </TD></TR>");
            }
            let mut rhs = rule.as_ref().map_or(&[][..], |(_, a)| a).iter().peekable();
            for a in &r.acts {
                g.push('\n');
                let calls = |g: &mut String, rhs: &mut std::iter::Peekable<std::slice::Iter<RuleAct>>| {
                    while let Some(RuleAct::Call(t)) = rhs.peek() {
                        g.push_str(&format!("                <TR> {}{}</TD> </TR>", cell_start(false, "COLSPAN=\"3\" ", Some(('a', a.id, 'l'))), html(t)));
                        rhs.next();
                    }
                };
                calls(g, &mut rhs);
                match rhs.next() {
                    Some(RuleAct::Make(s, ch)) => g.push_str(&action(&mut self.viz, a, s, *ch)),
                    // (a deep copy makes more than its rule's actions)
                    _ => g.push_str(&preference(a)),
                }
                calls(g, &mut rhs);
            }
            g.push('\n');
            g.push_str(RECORD_END);
        }
    }
}
