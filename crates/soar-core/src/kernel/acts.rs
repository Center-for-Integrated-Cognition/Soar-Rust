//! A production's actions. Most rules of a large set never fire in a run, so the actions of a
//! rule read from a file are kept packed until something looks at them.

use super::core::{RAction, RhsV};
use super::press::{put, take, Pressed};
use std::sync::OnceLock;

/// `prod->action_list`.
#[derive(Clone, Debug)]
pub enum Acts {
    Open(Box<[RAction]>),
    /// (with the actions, once they have been looked at)
    Packed(Pressed, OnceLock<Box<[RAction]>>),
}

impl Default for Acts {
    fn default() -> Acts {
        Acts::Open(Box::new([]))
    }
}

impl From<Vec<RAction>> for Acts {
    fn from(v: Vec<RAction>) -> Acts {
        Acts::Open(v.into())
    }
}

impl std::ops::Deref for Acts {
    type Target = [RAction];
    #[inline]
    fn deref(&self) -> &[RAction] {
        match self {
            Acts::Open(v) => v,
            Acts::Packed(p, v) => v.get_or_init(|| unpack(p)),
        }
    }
}

impl Acts {
    /// Pack the actions, if a file is loading (one or two stay as they are: they are small,
    /// and a Soar-RL rule's value changes).
    pub fn pack(&mut self) {
        let Acts::Open(v) = self else { return };
        if v.len() < 3 {
            return;
        }
        let mut b = Vec::with_capacity(v.len() * 12);
        put(&mut b, v.len());
        v.iter().for_each(|a| act(&mut b, a));
        if let Some(p) = super::rccodec::press_acts(&b) {
            *self = Acts::Packed(p, OnceLock::new());
        }
    }
    /// The memory the actions take (not what their function calls point to).
    pub fn bytes(&self) -> usize {
        match self {
            Acts::Open(v) => std::mem::size_of_val(&v[..]),
            Acts::Packed(p, v) => p.len() + v.get().map_or(0, |v| std::mem::size_of_val(&v[..])),
        }
    }
    /// The actions, to change or to use for good: unpacked from now on.
    pub fn open(&mut self) -> &mut [RAction] {
        if let Acts::Packed(p, v) = self {
            let v = v.take().unwrap_or_else(|| unpack(p));
            *self = Acts::Open(v);
        }
        match self {
            Acts::Open(v) => v,
            Acts::Packed(..) => &mut [],
        }
    }
    /// `f` of each action (packed ones stay packed).
    pub fn each(&self, f: &mut dyn FnMut(&RAction)) {
        match self {
            Acts::Packed(p, v) if v.get().is_none() => unpack(p).iter().for_each(f),
            _ => self.iter().for_each(f),
        }
    }
}

fn value(b: &mut Vec<u8>, v: &RhsV) {
    match v {
        RhsV::Sym(s) => {
            b.push(0);
            put(b, *s as usize);
        }
        RhsV::Loc(u, f) => {
            b.extend_from_slice(&[1, *f]);
            put(b, *u as usize);
        }
        RhsV::Unbound(i, l) => {
            b.extend_from_slice(&[2, *l]);
            put(b, *i as usize);
        }
        RhsV::Call(c) => {
            b.push(3);
            put(b, c.0.len());
            b.extend_from_slice(c.0.as_bytes());
            put(b, c.1.len());
            c.1.iter().for_each(|x| value(b, x));
        }
    }
}

fn act(b: &mut Vec<u8>, a: &RAction) {
    match a {
        RAction::Make { id, attr, value: v, ty, referent, support } => {
            b.extend_from_slice(&[referent.is_some() as u8, *ty, *support]);
            for x in [Some(id), Some(attr), Some(v), referent.as_ref()].into_iter().flatten() {
                value(b, x);
            }
        }
        RAction::Call(v) => {
            b.push(2);
            value(b, v);
        }
    }
}

fn unpack(p: &Pressed) -> Box<[RAction]> {
    let b = p.get();
    let mut i = 0;
    let n = take(&b, &mut i);
    (0..n).map(|_| read_act(&b, &mut i)).collect()
}

fn byte(b: &[u8], i: &mut usize) -> u8 {
    *i += 1;
    b[*i - 1]
}

fn read_value(b: &[u8], i: &mut usize) -> RhsV {
    match byte(b, i) {
        0 => RhsV::Sym(take(b, i) as u32),
        k @ (1 | 2) => {
            let c = byte(b, i);
            let n = take(b, i) as u32;
            if k == 1 { RhsV::Loc(n, c) } else { RhsV::Unbound(n, c) }
        }
        _ => {
            let n = take(b, i);
            let f = String::from_utf8_lossy(&b[*i..*i + n]).into_owned();
            *i += n;
            let n = take(b, i);
            RhsV::call(f, (0..n).map(|_| read_value(b, i)).collect())
        }
    }
}

fn read_act(b: &[u8], i: &mut usize) -> RAction {
    let k = byte(b, i);
    if k == 2 {
        return RAction::Call(read_value(b, i));
    }
    let (ty, support) = (byte(b, i), byte(b, i));
    let (id, attr, value) = (read_value(b, i), read_value(b, i), read_value(b, i));
    RAction::Make { id, attr, value, ty, referent: (k == 1).then(|| read_value(b, i)), support }
}
