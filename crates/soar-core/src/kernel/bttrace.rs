//! The trace of a learned rule's dependency analysis (`trace --backtracing`):
//! ebc_backtrace.cpp's and ebc_build.cpp's lines, print.cpp's `print_condition_list` for the
//! negated conditions. Nothing is built unless the trace is on.

use super::core::*;
use super::list::NIL;
use crate::agent::trace::{l, TP};
use crate::agent::Ev;

/// `trace --backtracing`.
pub const TR_BACKTRACE: u32 = 1 << 25;

/// Soar's COLUMNS_PER_LINE.
const COLUMNS: usize = 80;

/// A negated condition with its tests as text.
pub enum NegText {
    /// Whether it is negated, its three tests, and whether it tests an acceptable preference.
    Pat(bool, [String; 3], bool),
    Ncc(Vec<NegText>),
}

/// A test's text from its parts in Soar's order (`test_to_string`); `{ <x> $$ <x> }` prints
/// as `$ <x>`.
pub fn join_tests(mut v: Vec<String>) -> String {
    if v.len() == 1 {
        return v.pop().unwrap();
    }
    if let [a, b] = v.as_slice() {
        for (m, e) in [(a, b), (b, a)] {
            if m.strip_prefix("$$ ") == Some(e.as_str()) {
                return format!("$ {}", e);
            }
        }
    }
    format!("{{ {} }}", v.join(" "))
}

/// The variables in a condition's text.
fn vars_of(c: &NegText, out: &mut Vec<String>) {
    match c {
        NegText::Pat(_, f, _) => out.extend(f.iter().flat_map(|t| t.split(' ')).filter(|w| w.len() > 2 && w.starts_with('<') && w.ends_with('>')).map(String::from)),
        NegText::Ncc(v) => v.iter().for_each(|x| vars_of(x, out)),
    }
}

/// The conditions inside a conjunctive negation as the reorderer left them: each negation as
/// soon as the variables it shares with the positive conditions are bound (our rules keep
/// them after the positive ones, which matches the same).
pub fn place_negations(cs: Vec<NegText>) -> Vec<NegText> {
    let (pos, neg): (Vec<_>, Vec<_>) = cs.into_iter().partition(|c| matches!(c, NegText::Pat(false, ..)));
    if neg.is_empty() {
        return pos;
    }
    let mut shared = vec![];
    pos.iter().for_each(|c| vars_of(c, &mut shared));
    let mut neg: Vec<(Vec<String>, NegText)> = neg
        .into_iter()
        .map(|c| {
            let mut v = vec![];
            vars_of(&c, &mut v);
            v.retain(|x| shared.contains(x));
            (v, c)
        })
        .collect();
    let mut bound: Vec<String> = vec![];
    let mut out = vec![];
    for c in pos {
        while let Some(k) = neg.iter().rposition(|(v, _)| v.iter().all(|x| bound.contains(x))) {
            out.push(neg.remove(k).1);
        }
        vars_of(&c, &mut bound);
        out.push(c);
    }
    out.extend(neg.into_iter().rev().map(|x| x.1));
    out
}

/// Text with the column it has reached (1 at the start of a line, as Soar counts).
struct Pen {
    parts: Vec<TP>,
    col: usize,
}

impl Pen {
    fn put(&mut self, s: &str) {
        match s.rfind('\n') {
            Some(i) => self.col = 1 + s[i + 1..].chars().count(),
            None => self.col += s.chars().count(),
        }
        self.parts.push(l(s));
    }

    /// `print_condition_list` (internal).
    fn conds(&mut self, cs: &[NegText], indent: usize) {
        for (k, c) in cs.iter().enumerate() {
            if k > 0 {
                self.put(&format!("\n{}", " ".repeat(indent)));
            }
            match c {
                NegText::Ncc(v) => {
                    self.put("-{");
                    self.parts.push(TP::XB("conjunctive-negation-condition"));
                    self.conds(v, indent + 2);
                    self.parts.push(TP::XE);
                    self.put("}");
                }
                NegText::Pat(neg, f, acc) => {
                    self.put(" (");
                    self.put(&f[0]);
                    self.parts.push(TP::XB("condition"));
                    self.parts.push(TP::XA("id", f[0].clone()));
                    let t = format!(" {}^{} {}{}", if *neg { "-" } else { "" }, f[1], f[2], if *acc { " +" } else { "" });
                    if self.col + t.chars().count() >= COLUMNS {
                        self.put(&format!("\n{}", " ".repeat(indent + 6)));
                    }
                    self.put(&t);
                    self.parts.push(TP::XA("condition", t));
                    self.put(")");
                    self.parts.push(TP::XE);
                }
            }
        }
    }
}

impl Kernel {
    fn bt_push(&mut self, parts: Vec<TP>) {
        self.events.push(Ev::Tr(parts));
    }

    /// The head of an instantiation's analysis.
    pub(super) fn tr_bt_inst(&mut self, inst: u32) {
        if !self.tr_on(TR_BACKTRACE) {
            return;
        }
        let n = if self.insts.get(inst).prod == NIL { "Architecture".to_string() } else { self.inst_name(inst) };
        self.bt_push(vec![l("... BT through instantiation of "), TP::Prod(n.clone()), l("\n"), TP::XB("backtrace"), TP::XP("prodname", n)]);
    }

    pub(super) fn tr_bt_already(&mut self) {
        if self.tr_on(TR_BACKTRACE) {
            self.bt_push(vec![l("(We already backtraced through this instantiation.)\n"), TP::XA("already-backtraced", "true".into()), TP::XE]);
        }
    }

    /// The grounds, locals and negated conditions found (each list with its newest last).
    pub(super) fn tr_bt_lists(&mut self, grounds: &[u32], locals: &[u32], negs: &[NegText]) {
        let mut v = vec![];
        for (head, tag, ws) in [("  -->Grounds:\n", "grounds", grounds), ("  -->Locals:\n", "locals", locals)] {
            v.push(l(head));
            v.push(TP::XB(tag));
            for &w in ws.iter().rev() {
                v.push(l("     "));
                v.extend(self.wme_parts(w));
            }
            v.push(TP::XE);
            v.push(l("\n"));
        }
        v.push(l("  -->Negated:\n"));
        v.push(TP::XB("negated"));
        let mut p = Pen { parts: v, col: 1 };
        for c in negs.iter().rev() {
            if p.col >= COLUMNS - 20 {
                p.put("\n      ");
            }
            p.conds(std::slice::from_ref(c), 0);
        }
        p.parts.push(TP::XE);
        p.put("\n");
        p.parts.push(TP::XE);
        self.bt_push(p.parts);
    }

    /// `For result preference` and `Tracing through OSK preference`.
    pub(super) fn tr_bt_pref(&mut self, pref: u32, osk: bool) {
        if !self.tr_on(TR_BACKTRACE) {
            return;
        }
        let mut v = if osk { vec![l("     Tracing through OSK preference: "), TP::XB("osk-preference")] } else { vec![l("\nFor result preference "), TP::XB("result")] };
        v.extend(self.pref_parts(pref));
        v.push(l(if osk { "\n" } else { "\n " }));
        self.bt_push(v);
    }

    /// The end of a part of the XML trace.
    pub(super) fn tr_bt_end(&mut self) {
        if self.tr_on(TR_BACKTRACE) {
            self.bt_push(vec![TP::XE]);
        }
    }

    pub(super) fn tr_bt_locals(&mut self) {
        if self.tr_on(TR_BACKTRACE) {
            self.bt_push(vec![l("\n\n*** Tracing Locals ***\n"), TP::XB("locals")]);
        }
    }

    pub(super) fn tr_bt_local(&mut self, w: u32) {
        if self.tr_on(TR_BACKTRACE) {
            let mut v = vec![l("\nFor local "), TP::XB("local")];
            v.extend(self.wme_parts(w));
            v.push(l(" "));
            self.bt_push(v);
        }
    }

    pub(super) fn tr_bt_no_trace(&mut self) {
        if self.tr_on(TR_BACKTRACE) {
            self.bt_push(vec![l("...no trace, can't BT"), TP::XB("backtrace"), TP::XE, TP::XE]);
        }
    }

    pub(super) fn tr_bt_negated(&mut self) {
        if self.tr_on(TR_BACKTRACE) {
            self.bt_push(vec![l("\n\n*** Adding Grounded Negated Conditions ***\n")]);
        }
    }

    pub(super) fn tr_bt_grounded(&mut self, c: NegText) {
        let mut p = Pen { parts: vec![], col: 1 };
        p.put("\n-->Moving to grounds: ");
        p.conds(&[c], 0);
        self.bt_push(p.parts);
    }
}
