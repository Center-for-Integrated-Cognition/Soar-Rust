//! A rule's conditions as the Rete was built from them (`Prod::rcs`), kept packed: a byte
//! string plus the rule's distinct strings. A rule's conditions are read only when an
//! instantiation of it is explained (justifications, chunks) or it is an RL template, so the
//! kernel keeps them packed and unpacks them on use (memory: about a tenth of the tree).

use super::press::{put, take, Press, Pressed};
use super::rete::RC;
use crate::sym::{IStr, Sym, I128};
use crate::syntax::{Pat, RelOp, STest, Term, Test};
use std::borrow::Cow;

/// `Prod::rcs`: the conditions, unpacked or packed.
#[derive(Clone, Debug)]
pub enum Rcs {
    Open(Vec<RC>),
    Packed(Packed),
}

impl Default for Rcs {
    fn default() -> Rcs {
        Rcs::Open(vec![])
    }
}

/// For a rule read from a file, its strings' places in `DICT`; then the conditions.
#[derive(Clone, Debug)]
pub struct Packed {
    b: Pressed,
    /// How many conditions.
    n: u32,
    /// The distinct strings of a rule that is not from a file (they go with it).
    own: Option<std::sync::Arc<[IStr]>>,
    /// A number no other packing gets (the key of `RcCache`).
    key: u64,
}

/// The strings of the rules read from files: kept for good, as reading a file again finds
/// them here.
static DICT: std::sync::RwLock<Vec<IStr>> = std::sync::RwLock::new(Vec::new());
static DICT_IX: std::sync::Mutex<Option<std::collections::HashMap<IStr, u32>>> = std::sync::Mutex::new(None);

/// Recently unpacked conditions by packing key: the rules whose instantiations are being
/// explained are unpacked once (bounded: cleared past `CACHE_MAX` rules).
pub type RcCache = std::cell::RefCell<crate::kernel::fx::FxMap<u64, std::sync::Arc<[RC]>>>;
const CACHE_MAX: usize = 256;

/// `Rcs::get_cached`'s result.
pub enum RcsRef<'a> {
    B(&'a [RC]),
    A(std::sync::Arc<[RC]>),
}

impl std::ops::Deref for RcsRef<'_> {
    type Target = [RC];
    fn deref(&self) -> &[RC] {
        match self {
            RcsRef::B(v) => v,
            RcsRef::A(a) => a,
        }
    }
}

impl Rcs {
    pub fn new(v: Vec<RC>) -> Rcs {
        Rcs::Open(v)
    }
    /// The conditions (unpacked for the caller when packed).
    pub fn get(&self) -> Cow<'_, [RC]> {
        match self {
            Rcs::Open(v) => Cow::Borrowed(v),
            Rcs::Packed(p) => Cow::Owned(unpack(p)),
        }
    }
    /// The conditions, unpacked through `cache`.
    pub fn get_cached(&self, cache: &RcCache) -> RcsRef<'_> {
        match self {
            Rcs::Open(v) => RcsRef::B(v),
            Rcs::Packed(p) => {
                let mut c = cache.borrow_mut();
                if let Some(a) = c.get(&p.key) {
                    return RcsRef::A(a.clone());
                }
                if c.len() >= CACHE_MAX {
                    c.clear();
                }
                let a: std::sync::Arc<[RC]> = unpack(p).into();
                c.insert(p.key, a.clone());
                RcsRef::A(a)
            }
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Rcs::Open(v) => v.len(),
            Rcs::Packed(p) => p.n as usize,
        }
    }
    /// The memory the conditions take (unpacked: their patterns, not what those point to).
    pub fn bytes(&self) -> usize {
        match self {
            Rcs::Packed(p) => p.b.len(),
            Rcs::Open(v) => std::mem::size_of_val(&v[..]),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Pack the conditions.
    pub fn pack(&mut self) {
        let Rcs::Open(v) = self else { return };
        let p = pack(v);
        if std::env::var_os("KRCCHK").is_some() {
            assert!(unpack(&p) == *v, "rccodec round trip");
        }
        *self = Rcs::Packed(p);
    }
}

// ---- encoding ----

struct Enc {
    b: Vec<u8>,
    strs: Vec<IStr>,
}

impl Enc {
    fn uv(&mut self, mut x: u64) {
        loop {
            let c = (x & 0x7f) as u8;
            x >>= 7;
            if x == 0 {
                self.b.push(c);
                return;
            }
            self.b.push(c | 0x80);
        }
    }
    fn s(&mut self, s: &IStr) {
        // (most are the parser's one copy of a text)
        let at = s.as_str().as_ptr();
        let i = match self.strs.iter().position(|t| t.as_str().as_ptr() == at).or_else(|| self.strs.iter().position(|t| t == s)) {
            Some(i) => i,
            None => {
                self.strs.push(s.clone());
                self.strs.len() - 1
            }
        };
        self.uv(i as u64);
    }
    fn sym(&mut self, y: &Sym) {
        match y {
            Sym::Id(n) => {
                self.b.push(0);
                self.uv(*n);
            }
            Sym::Str(s) => {
                self.b.push(1);
                self.s(s);
            }
            Sym::Int(i) => {
                let v = i.get();
                if let Ok(w) = i64::try_from(v) {
                    self.b.push(2);
                    self.uv(((w << 1) ^ (w >> 63)) as u64);
                } else {
                    self.b.push(4);
                    self.b.extend_from_slice(&v.to_le_bytes());
                }
            }
            Sym::Float(f) => {
                self.b.push(3);
                self.b.extend_from_slice(&f.to_le_bytes());
            }
        }
    }
    fn term(&mut self, t: &Term) {
        match t {
            Term::Var(v) => {
                self.b.push(0);
                self.s(v);
            }
            Term::Sym(y) => {
                self.b.push(1);
                self.sym(y);
            }
        }
    }
    fn test(&mut self, t: &Test) {
        self.uv(t.len() as u64);
        for st in t {
            match st {
                STest::Var(v) => {
                    self.b.push(0);
                    self.s(v);
                }
                STest::Const(y) => {
                    self.b.push(1);
                    self.sym(y);
                }
                STest::Rel(op, t) => {
                    self.b.push(2);
                    self.b.push(op_code(*op));
                    self.term(t);
                }
                STest::Disj(ys) => {
                    self.b.push(3);
                    self.uv(ys.len() as u64);
                    for y in ys {
                        self.sym(y);
                    }
                }
                STest::Lti(b) => {
                    self.b.push(4);
                    self.b.push(*b as u8);
                }
                STest::LtiRel(b, t) => {
                    self.b.push(5);
                    self.b.push(*b as u8);
                    self.term(t);
                }
            }
        }
    }
    fn pat(&mut self, p: &Pat) {
        self.b.push(p.acc as u8 | (p.goal as u8) << 1);
        self.test(&p.id);
        self.test(&p.attr);
        self.test(&p.val);
    }
    fn rc(&mut self, r: &RC) {
        match r {
            RC::Pos(p) => {
                self.b.push(0);
                self.pat(p);
            }
            RC::Neg(p) => {
                self.b.push(1);
                self.pat(p);
            }
            RC::Ncc(v) => {
                self.b.push(2);
                self.uv(v.len() as u64);
                for x in v {
                    self.rc(x);
                }
            }
        }
    }
}

fn op_code(op: RelOp) -> u8 {
    match op {
        RelOp::Ne => 0,
        RelOp::SameType => 1,
        RelOp::Lt => 2,
        RelOp::Le => 3,
        RelOp::Ge => 4,
        RelOp::Gt => 5,
        RelOp::ConstMatch => 6,
    }
}

fn op_of(c: u8) -> RelOp {
    match c {
        0 => RelOp::Ne,
        1 => RelOp::SameType,
        2 => RelOp::Lt,
        3 => RelOp::Le,
        4 => RelOp::Ge,
        5 => RelOp::Gt,
        _ => RelOp::ConstMatch,
    }
}

/// What packing the rules of a file keeps while it loads.
#[derive(Default)]
struct Shared {
    conds: Press,
    acts: Press,
    text: Press,
    /// Places in `DICT` by the strings' addresses (the parser keeps one copy of each, held
    /// here so that its address stays its own).
    dict: crate::kernel::fx::FxMap<usize, (u32, IStr)>,
}

thread_local! {
    static SHARED: std::cell::RefCell<Option<Shared>> = const { std::cell::RefCell::new(None) };
}

/// Press a rule's actions, if a file is loading.
pub fn press_acts(b: &[u8]) -> Option<Pressed> {
    SHARED.with(|t| t.borrow_mut().as_mut().map(|t| t.acts.press(b)))
}

/// Press a rule's text.
pub fn press_text(b: &str) -> Pressed {
    SHARED.with(|t| match t.borrow_mut().as_mut() {
        Some(t) => t.text.press(b.as_bytes()),
        None => Pressed::plain(b.as_bytes()),
    })
}

/// Run `f` with the records of the rules it reads pressed.
pub fn with_sharing<T>(f: impl FnOnce() -> T) -> T {
    let was = SHARED.with(|t| t.borrow().is_some());
    if !was {
        SHARED.with(|t| *t.borrow_mut() = Some(Default::default()));
    }
    let r = f();
    if !was {
        SHARED.with(|t| *t.borrow_mut() = None);
    }
    r
}

/// A string's place in `DICT` (added when it is new).
fn dict_place(near: &mut crate::kernel::fx::FxMap<usize, (u32, IStr)>, s: &IStr) -> u32 {
    let at = s.as_str().as_ptr() as usize;
    if let Some(x) = near.get(&at) {
        return x.0;
    }
    let mut ix = DICT_IX.lock().unwrap_or_else(|e| e.into_inner());
    let ix = ix.get_or_insert_with(Default::default);
    let i = match ix.get(s) {
        Some(i) => *i,
        None => {
            let mut d = DICT.write().unwrap_or_else(|e| e.into_inner());
            d.push(s.clone());
            ix.insert(s.clone(), d.len() as u32 - 1);
            d.len() as u32 - 1
        }
    };
    near.insert(at, (i, s.clone()));
    i
}

fn pack(v: &[RC]) -> Packed {
    let mut e = Enc { b: Vec::with_capacity(v.len() * 24), strs: Vec::with_capacity(32) };
    for r in v {
        e.rc(r);
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let key = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut b = Vec::with_capacity(e.b.len() + 2 * e.strs.len() + 2);
    let n = v.len() as u32;
    SHARED.with(|t| {
        let mut t = t.borrow_mut();
        let Some(t) = t.as_mut() else {
            b.extend_from_slice(&e.b);
            return Packed { b: Pressed::plain(&b), n, own: Some(e.strs.into()), key };
        };
        put(&mut b, e.strs.len());
        for s in &e.strs {
            put(&mut b, dict_place(&mut t.dict, s) as usize);
        }
        b.extend_from_slice(&e.b);
        Packed { b: t.conds.press(&b), n, own: None, key }
    })
}

// ---- decoding ----

struct Dec<'a> {
    b: &'a [u8],
    i: usize,
    strs: &'a [IStr],
}

impl Dec<'_> {
    fn u8(&mut self) -> u8 {
        let c = self.b[self.i];
        self.i += 1;
        c
    }
    fn uv(&mut self) -> u64 {
        let mut x = 0u64;
        let mut sh = 0;
        loop {
            let c = self.u8();
            x |= ((c & 0x7f) as u64) << sh;
            if c & 0x80 == 0 {
                return x;
            }
            sh += 7;
        }
    }
    fn s(&mut self) -> IStr {
        let i = self.uv() as usize;
        self.strs[i].clone()
    }
    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        let mut a = [0u8; N];
        a.copy_from_slice(&self.b[self.i..self.i + N]);
        self.i += N;
        a
    }
    fn sym(&mut self) -> Sym {
        match self.u8() {
            0 => Sym::Id(self.uv()),
            1 => Sym::Str(self.s()),
            2 => {
                let u = self.uv();
                let w = ((u >> 1) as i64) ^ -((u & 1) as i64);
                Sym::Int(I128::from(w as i128))
            }
            4 => Sym::Int(I128::from(i128::from_le_bytes(self.bytes::<16>()))),
            _ => Sym::Float(u64::from_le_bytes(self.bytes::<8>())),
        }
    }
    fn term(&mut self) -> Term {
        match self.u8() {
            0 => Term::Var(self.s()),
            _ => Term::Sym(self.sym()),
        }
    }
    fn test(&mut self) -> Test {
        let n = self.uv() as usize;
        let mut t = Test::with_capacity(n);
        for _ in 0..n {
            t.push(match self.u8() {
                0 => STest::Var(self.s()),
                1 => STest::Const(self.sym()),
                2 => {
                    let op = op_of(self.u8());
                    STest::Rel(op, self.term())
                }
                3 => {
                    let k = self.uv() as usize;
                    STest::Disj((0..k).map(|_| self.sym()).collect())
                }
                4 => STest::Lti(self.u8() != 0),
                _ => {
                    let b = self.u8() != 0;
                    STest::LtiRel(b, self.term())
                }
            });
        }
        t
    }
    fn pat(&mut self) -> Pat {
        let f = self.u8();
        let id = self.test();
        let attr = self.test();
        let val = self.test();
        Pat { id, attr, val, acc: f & 1 != 0, goal: f & 2 != 0 }
    }
    fn rc(&mut self) -> RC {
        match self.u8() {
            0 => RC::Pos(self.pat()),
            1 => RC::Neg(self.pat()),
            _ => {
                let k = self.uv() as usize;
                RC::Ncc((0..k).map(|_| self.rc()).collect())
            }
        }
    }
}

fn unpack(p: &Packed) -> Vec<RC> {
    let b = p.b.get();
    let mut i = 0;
    let v;
    let strs = match &p.own {
        Some(s) => &s[..],
        None => {
            let d = DICT.read().unwrap_or_else(|e| e.into_inner());
            v = (0..take(&b, &mut i)).map(|_| d[take(&b, &mut i)].clone()).collect::<Vec<_>>();
            &v[..]
        }
    };
    let mut d = Dec { b: &b, i, strs };
    (0..p.n).map(|_| d.rc()).collect()
}
