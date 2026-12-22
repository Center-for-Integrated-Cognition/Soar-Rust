//! Recording and replaying a host's input (`save percepts`, `load percepts`; Soar 9.6.6's
//! `AgentSML::StartCaptureInput` and `ReplayInputWMEs`). The file is Soar's: the seed of the
//! random numbers, then a line for each input element added or removed, with the decision
//! cycle it was made in and the element's client timetag:
//!
//! ```text
//! 1791095397
//! 0 -2 add-wme I2 eater e1 id
//! 0 -3 add-wme e1 x 1 int
//! 1 -3 remove-wme
//! ```
//!
//! An identifier the host made has a lower-case letter and the host's number for it; others
//! have their kernel names. A space inside an attribute or a value is written `\ `.
//!
//! One difference from 9.6.6: there `load percepts --close` drops the actions but leaves the
//! stream open, so it warns in every later input phase and can't be opened again until
//! `init-soar`. Here it is closed. (And `init-soar` after the end of a replay does not repeat
//! the warning that it has ended.)

use crate::embed::{Cid, Io, IoCell, Val};
use crate::kernel::core::{Kernel, TOP_GOAL_LEVEL};
use crate::kernel::list::NIL;
use crate::kernel::sym::Sym as KSym;
use crate::sym::{IStr, Sym};
use std::collections::{HashMap, VecDeque};
use std::io::Write;

/// A recording under way.
struct Capture {
    file: std::fs::File,
    /// Each line is written at once (`--flush`); otherwise all at the end.
    flush: bool,
    text: String,
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.file.write_all(self.text.as_bytes());
    }
}

/// An element a recording adds.
struct Added {
    id: String,
    attr: String,
    val: String,
    ty: Ty,
}

#[derive(Clone, Copy)]
enum Ty {
    Id,
    Int,
    Double,
    Str,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Id => "id",
            Ty::Int => "int",
            Ty::Double => "double",
            Ty::Str => "string",
        }
    }
}

struct Action {
    dc: u64,
    tag: i64,
    /// None: a removal.
    add: Option<Added>,
}

/// A replay under way.
struct Replay {
    actions: VecDeque<Action>,
    /// The identifiers it made, by their names in the file.
    ids: HashMap<String, u64>,
    /// The elements it added, by client timetag: the kernel's element and its timetag.
    wmes: HashMap<i64, (u32, u64)>,
}

#[derive(Default)]
pub struct Percepts {
    capture: Option<Capture>,
    replay: Option<Replay>,
}

impl Percepts {
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }
    pub fn replaying(&self) -> bool {
        self.replay.is_some()
    }
    /// `ResetCaptureReplay`: both are over (what was recorded is written).
    pub fn reset(&mut self) {
        *self = Percepts::default();
    }

    /// `StartCaptureInput`.
    pub fn start_capture(&mut self, path: &str, flush: bool, seed: u32) -> bool {
        if self.capturing() || self.replaying() {
            return false;
        }
        let Ok(mut file) = std::fs::File::create(path) else { return false };
        if writeln!(file, "{}", seed).is_err() {
            return false;
        }
        self.capture = Some(Capture { file, flush, text: String::new() });
        true
    }

    /// `StopCaptureInput`: whether everything was written.
    pub fn stop_capture(&mut self) -> bool {
        match self.capture.take() {
            Some(mut c) => {
                let t = std::mem::take(&mut c.text);
                c.file.write_all(t.as_bytes()).is_ok()
            }
            None => false,
        }
    }

    /// `StartReplayInput`: the seed and the number of actions, or None if the file can't be
    /// replayed.
    pub fn start_replay(&mut self, path: &str) -> Option<(u32, usize)> {
        if self.capturing() || self.replaying() {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        let mut lines = text.split_terminator('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
        let seed = lines.next()?.trim().parse().ok()?;
        let actions: VecDeque<Action> = lines.map(parse_action).collect::<Option<_>>()?;
        let n = actions.len();
        self.replay = Some(Replay { actions, ids: HashMap::new(), wmes: HashMap::new() });
        Some((seed, n))
    }

    pub fn stop_replay(&mut self) {
        self.replay = None;
    }

    /// `CaptureInputWME`.
    fn record(&mut self, line: std::fmt::Arguments) {
        use std::fmt::Write as _;
        if let Some(c) = &mut self.capture {
            let _ = writeln!(c.text, "{}", line);
            if c.flush {
                let _ = c.file.write_all(c.text.as_bytes());
                c.text.clear();
            }
        }
    }
}

/// `escapeDelims`.
fn escape(t: &str) -> String {
    t.replace(' ', "\\ ")
}

/// The text up to the next space that is not escaped (its escapes undone), and what follows.
fn field(t: &str) -> Option<(String, &str)> {
    let b = t.as_bytes();
    let end = (0..b.len()).find(|&i| b[i] == b' ' && (i == 0 || b[i - 1] != b'\\'))?;
    Some((t[..end].replace("\\ ", " "), &t[end + 1..]))
}

fn parse_action(line: &str) -> Option<Action> {
    let (dc, t) = line.split_once(' ')?;
    let (tag, t) = t.split_once(' ')?;
    let (dc, tag) = (dc.parse().ok()?, tag.parse().ok()?);
    let (what, t) = t.split_once(' ').unwrap_or((t, ""));
    let add = match what {
        "remove-wme" => None,
        "add-wme" => {
            let (id, t) = t.split_once(' ')?;
            let (attr, t) = field(t)?;
            let (val, t) = field(t)?;
            let ty = [Ty::Id, Ty::Int, Ty::Double, Ty::Str].into_iter().find(|y| y.name() == t)?;
            Some(Added { id: id.into(), attr, val, ty })
        }
        _ => return None,
    };
    Some(Action { dc, tag, add })
}

/// The name a recording gives an identifier.
fn client_name(k: &Kernel, io: &Io, c: Cid) -> String {
    match c {
        Cid::K(g) => k.gname(g),
        Cid::New(n) => {
            let l = io.knames.get(&n).and_then(|s| s.chars().next()).unwrap_or('I');
            format!("{}{}", l.to_ascii_lowercase(), n)
        }
    }
}

/// Record an element the host adds (`h`: its handle).
pub(crate) fn record_add(k: &Kernel, io: &mut Io, h: u64, id: Cid, attr: &str, val: &Val) {
    let (v, ty) = match val {
        Val::Str(s) => (escape(s), Ty::Str),
        Val::Int(i) => (i.to_string(), Ty::Int),
        Val::Float(f) => (format!("{:.17}", f), Ty::Double),
        Val::Id(c) => (client_name(k, io, *c), Ty::Id),
    };
    let id = client_name(k, io, id);
    io.percepts.record(format_args!("{} -{} add-wme {} {} {} {}", k.d_cycle_count, h, id, escape(attr), v, ty.name()));
}

/// Record that the host removed an element.
pub(crate) fn record_remove(k: &Kernel, io: &mut Io, h: u64) {
    io.percepts.record(format_args!("{} -{} remove-wme", k.d_cycle_count, h));
}

/// `ReplayInputWMEs`: the recorded changes of this decision cycle.
pub(crate) fn replay(k: &mut Kernel, io: &IoCell) {
    let Some(mut r) = io.borrow_mut().percepts.replay.take() else { return };
    if r.actions.is_empty() {
        warn(k, "\n\nWarning: end of replay has been reached.\n");
    }
    while r.actions.front().is_some_and(|a| a.dc == k.d_cycle_count) {
        let Some(a) = r.actions.pop_front() else { break };
        match a.add {
            Some(w) => {
                if !replay_add(k, io, &mut r, a.tag, w) {
                    warn(k, "\n\nWarning: replay add-wme failed.\n");
                }
            }
            None => {
                // (an element the host itself added before the replay is known by its handle)
                let w = r.wmes.remove(&a.tag).or_else(|| io.borrow_mut().take_wme(a.tag.unsigned_abs()));
                let live = w.filter(|(w, tt)| (*w as usize) < k.wmes.items.len() && k.wmes.get(*w).tt == *tt);
                if !live.is_some_and(|(w, _)| k.remove_input_wme(w)) {
                    warn(k, "\n\nWarning: replay remove-wme failed.\n");
                }
            }
        }
    }
    io.borrow_mut().percepts.replay = Some(r);
}

/// The identifier of this name: one the replay made, one the host made, or a kernel one.
fn lookup(k: &Kernel, io: &IoCell, r: &Replay, name: &str) -> Option<KSym> {
    let g = r.ids.get(name).copied().or_else(|| {
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            k.find_id_name(name)
        } else {
            name.get(1..)?.parse().ok().and_then(|n| io.borrow().resolve(Cid::New(n)))
        }
    })?;
    Some(k.gsym(g)).filter(|s| *s != NIL)
}

fn replay_add(k: &mut Kernel, io: &IoCell, r: &mut Replay, tag: i64, w: Added) -> bool {
    let Some(id) = lookup(k, io, r, &w.id) else { return false };
    let v = match w.ty {
        Ty::Str => k.syms.intern(&Sym::Str(IStr::from(w.val))),
        Ty::Int => k.syms.intern(&Sym::int(w.val.parse::<i64>().unwrap_or(0) as i128)),
        Ty::Double => k.syms.intern(&Sym::of_float(w.val.parse().unwrap_or(0.0))),
        Ty::Id => match lookup(k, io, r, &w.val) {
            Some(s) => s,
            None if w.val.starts_with(|c: char| c.is_ascii_lowercase()) => {
                let s = new_input_id(k, &w.attr);
                let g = k.idd(s).gnum;
                r.ids.insert(w.val, g);
                s
            }
            None => return false,
        },
    };
    let a = k.syms.intern(&Sym::Str(IStr::from(w.attr)));
    let x = k.add_input_wme(id, a, v);
    r.wmes.insert(tag, (x, k.wmes.get(x).tt));
    true
}

/// A new identifier for the value of an input element: the attribute's first letter names it
/// (`AddIdInputWME`).
pub(crate) fn new_input_id(k: &mut Kernel, attr: &str) -> KSym {
    let letter = attr.bytes().next().filter(|c| c.is_ascii_alphabetic()).unwrap_or(b'I');
    k.make_id(letter, TOP_GOAL_LEVEL)
}

fn warn(k: &mut Kernel, t: &str) {
    k.events.push(crate::agent::Ev::Tr(vec![crate::agent::trace::TP::L(t.into())]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_with_spaces() {
        let a = parse_action("3 -12 add-wme e4 two\\ words a\\ b\\ c string").unwrap();
        assert_eq!((a.dc, a.tag), (3, -12));
        let w = a.add.unwrap();
        assert_eq!((w.id.as_str(), w.attr.as_str(), w.val.as_str()), ("e4", "two words", "a b c"));
        assert!(parse_action("3 -12 remove-wme").unwrap().add.is_none());
        assert!(parse_action("3 -12 add-wme e4 x 1 number").is_none());
        assert!(parse_action("3 -12").is_none());
    }
}
