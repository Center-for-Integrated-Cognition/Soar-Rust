//! Writing the semantic store to a file (Lean `Soar/Store.lean`; the episodic store is out of
//! scope). `smem --set database file` keeps a store in a file between agents as soar-lean's own
//! token format: numbers in decimal, real numbers as the bits of their IEEE 754 value, strings
//! as the hexadecimal of their UTF-8 bytes (with a leading `x`).

use crate::lean::float_to_bits;
use crate::smem::{Edge, LVal, SMemDB};
use crate::sym::Sym;

/// `Ser`: a value written as tokens and read back from them.
pub trait Ser: Sized {
    fn put(&self, a: &mut Vec<String>);
    fn get(ts: &[String], i: &mut usize) -> Option<Self>;
}

fn tok<'a>(ts: &'a [String], i: &mut usize) -> Option<&'a str> {
    let t = ts.get(*i)?;
    *i += 1;
    Some(t.as_str())
}

/// `String.toNat?` (digits, `_` separators allowed by Lean, none written here).
fn to_nat(t: &str) -> Option<u64> {
    crate::lean::to_nat(t)
}

impl Ser for u64 {
    fn put(&self, a: &mut Vec<String>) {
        a.push(self.to_string());
    }
    fn get(ts: &[String], i: &mut usize) -> Option<u64> {
        to_nat(tok(ts, i)?)
    }
}

impl Ser for i128 {
    fn put(&self, a: &mut Vec<String>) {
        a.push(self.to_string());
    }
    fn get(ts: &[String], i: &mut usize) -> Option<i128> {
        let t = tok(ts, i)?;
        match t.strip_prefix('-') {
            Some(r) => to_nat(r).map(|n| -(n as i128)),
            None => to_nat(t).map(|n| n as i128),
        }
    }
}

impl Ser for bool {
    fn put(&self, a: &mut Vec<String>) {
        a.push(if *self { "1" } else { "0" }.into());
    }
    fn get(ts: &[String], i: &mut usize) -> Option<bool> {
        match tok(ts, i)? {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        }
    }
}

impl Ser for f64 {
    fn put(&self, a: &mut Vec<String>) {
        a.push(float_to_bits(*self).to_string());
    }
    fn get(ts: &[String], i: &mut usize) -> Option<f64> {
        to_nat(tok(ts, i)?).map(f64::from_bits)
    }
}

/// `hexOf`.
pub fn hex_of(s: &str) -> String {
    let mut o = String::from("x");
    for b in s.as_bytes() {
        o.push_str(&format!("{:02x}", b));
    }
    o
}

/// `unhex`.
pub fn unhex(t: &str) -> Option<String> {
    let cs: Vec<char> = t.chars().skip(1).collect();
    if cs.len() % 2 != 0 {
        return None;
    }
    let hv = |c: char| -> Option<u8> {
        match c {
            '0'..='9' => Some(c as u8 - b'0'),
            'a'..='f' => Some(c as u8 - b'a' + 10),
            _ => None,
        }
    };
    let mut bs = vec![];
    for p in cs.chunks(2) {
        bs.push(hv(p[0])? * 16 + hv(p[1])?);
    }
    String::from_utf8(bs).ok()
}

impl Ser for String {
    fn put(&self, a: &mut Vec<String>) {
        a.push(hex_of(self));
    }
    fn get(ts: &[String], i: &mut usize) -> Option<String> {
        unhex(tok(ts, i)?)
    }
}

impl<A: Ser, B: Ser> Ser for (A, B) {
    fn put(&self, a: &mut Vec<String>) {
        self.0.put(a);
        self.1.put(a);
    }
    fn get(ts: &[String], i: &mut usize) -> Option<(A, B)> {
        let x = A::get(ts, i)?;
        let y = B::get(ts, i)?;
        Some((x, y))
    }
}

impl<A: Ser> Ser for Vec<A> {
    fn put(&self, a: &mut Vec<String>) {
        a.push(self.len().to_string());
        for x in self {
            x.put(a);
        }
    }
    fn get(ts: &[String], i: &mut usize) -> Option<Vec<A>> {
        let n = u64::get(ts, i)?;
        let mut v = vec![];
        for _ in 0..n {
            v.push(A::get(ts, i)?);
        }
        Some(v)
    }
}

impl Ser for Sym {
    fn put(&self, a: &mut Vec<String>) {
        match self {
            Sym::Id(n) => {
                a.push("i".into());
                n.put(a)
            }
            Sym::Str(s) => {
                a.push("s".into());
                s.to_string().put(a)
            }
            Sym::Int(n) => {
                a.push("n".into());
                n.get().put(a)
            }
            Sym::Float(b) => {
                a.push("f".into());
                b.put(a)
            }
        }
    }
    fn get(ts: &[String], i: &mut usize) -> Option<Sym> {
        match tok(ts, i)? {
            "i" => u64::get(ts, i).map(Sym::Id),
            "s" => String::get(ts, i).map(|s| Sym::Str(s.into())),
            "n" => i128::get(ts, i).map(Sym::int),
            "f" => u64::get(ts, i).map(Sym::Float),
            _ => None,
        }
    }
}

impl Ser for LVal {
    fn put(&self, a: &mut Vec<String>) {
        match self {
            LVal::Const(c) => {
                a.push("c".into());
                c.put(a)
            }
            LVal::Lti(n) => {
                a.push("l".into());
                n.put(a)
            }
        }
    }
    fn get(ts: &[String], i: &mut usize) -> Option<LVal> {
        match tok(ts, i)? {
            "c" => Sym::get(ts, i).map(LVal::Const),
            "l" => u64::get(ts, i).map(LVal::Lti),
            _ => None,
        }
    }
}

impl Ser for Edge {
    fn put(&self, a: &mut Vec<String>) {
        self.row.put(a);
        self.lti.put(a);
        self.attr.put(a);
        self.val.put(a);
        self.act.put(a);
        self.weight.put(a);
    }
    fn get(ts: &[String], i: &mut usize) -> Option<Edge> {
        let row = u64::get(ts, i)?;
        let lti = u64::get(ts, i)?;
        let attr = Sym::get(ts, i)?;
        let val = LVal::get(ts, i)?;
        let act = f64::get(ts, i)?;
        let weight = f64::get(ts, i)?;
        let attr_weight = if matches!(attr, Sym::Id(n) if n != 0) { weight } else { 0.0 };
        Some(Edge { row, lti, attr, val, act, weight, attr_weight })
    }
}

fn sorted_kv<V: Clone>(m: &crate::kernel::fx::FxMap<u64, V>) -> Vec<(u64, V)> {
    let mut v: Vec<(u64, V)> = m.iter().map(|(&k, val)| (k, val.clone())).collect();
    v.sort_unstable_by_key(|x| x.0);
    v
}

fn sorted_set(s: &crate::kernel::fx::FxSet<u64>) -> Vec<u64> {
    let mut v: Vec<u64> = s.iter().copied().collect();
    v.sort_unstable();
    v
}

/// `putSMem`.
pub fn put_smem(db: &SMemDB) -> Vec<String> {
    let mut a: Vec<String> = vec!["soar-lean-smem".into(), "1".into()];
    db.edges.put(&mut a);
    db.ltis.put(&mut a);
    db.counter.put(&mut a);
    db.clock.put(&mut a);
    db.syms.put(&mut a);
    sorted_kv(&db.lti_act).put(&mut a);
    sorted_kv(&db.accesses).put(&mut a);
    db.aliases.put(&mut a);
    sorted_kv(&db.acc_times).put(&mut a);
    sorted_kv(&db.history).put(&mut a);
    sorted_kv(&db.prohib).put(&mut a);
    sorted_set(&db.prohib_rows).put(&mut a);
    sorted_kv(&db.lti_base).put(&mut a);
    db.thresh.put(&mut a);
    db.frequency.put(&mut a);
    db.base_level.put(&mut a);
    let sp = &db.spread;
    sorted_kv(&sp.traj).put(&mut a);
    sorted_kv(&sp.like).put(&mut a);
    sorted_kv(&sp.traj_num).put(&mut a);
    sorted_set(&sp.invalid).put(&mut a);
    // Optional trailing extension block for independent hyperedge attr_weights & MC walks
    let has_hyper = db.edges.iter().any(|e| e.attr_lti().is_some());
    if has_hyper || !sp.mc_walks.is_empty() {
        a.push("hyper-mc-v1".into());
        let aw: Vec<f64> = db.edges.iter().map(|e| e.attr_weight).collect();
        aw.put(&mut a);
        sorted_kv(&sp.mc_walks).put(&mut a);
        sp.mc_gen.put(&mut a);
    }
    a
}

/// `getSMem`: `None` if the tokens are not a soar-lean semantic store.
pub fn get_smem(ts: &[String]) -> Option<SMemDB> {
    if ts.len() < 2 || ts[0] != "soar-lean-smem" || ts[1] != "1" {
        return None;
    }
    let mut i = 2usize;
    let i = &mut i;
    let edges: Vec<Edge> = Ser::get(ts, i)?;
    let ltis: Vec<u64> = Ser::get(ts, i)?;
    let counter: u64 = Ser::get(ts, i)?;
    let clock: u64 = Ser::get(ts, i)?;
    let syms: Vec<Sym> = Ser::get(ts, i)?;
    let lti_act_v: Vec<(u64, f64)> = Ser::get(ts, i)?;
    let accesses_v: Vec<(u64, u64)> = Ser::get(ts, i)?;
    let aliases: Vec<(String, u64)> = Ser::get(ts, i)?;
    let acc_times_v: Vec<(u64, (u64, u64))> = Ser::get(ts, i)?;
    let history_v: Vec<(u64, Vec<u64>)> = Ser::get(ts, i)?;
    let prohib_v: Vec<(u64, bool)> = Ser::get(ts, i)?;
    let prohib_rows_v: Vec<u64> = Ser::get(ts, i)?;
    let lti_base_v: Vec<(u64, f64)> = Ser::get(ts, i)?;
    let thresh: u64 = Ser::get(ts, i)?;
    let frequency: bool = Ser::get(ts, i)?;
    let base_level: bool = Ser::get(ts, i)?;
    let traj_v: Vec<(u64, Vec<(Vec<u64>, bool)>)> = Ser::get(ts, i)?;
    let like_v: Vec<(u64, Vec<(u64, f64)>)> = Ser::get(ts, i)?;
    let traj_num_v: Vec<(u64, f64)> = Ser::get(ts, i)?;
    let invalid_v: Vec<u64> = Ser::get(ts, i)?;

    let mut db = SMemDB {
        edges,
        ltis,
        counter,
        clock,
        syms,
        lti_act: lti_act_v.into_iter().collect(),
        accesses: accesses_v.into_iter().collect(),
        aliases,
        acc_times: acc_times_v.into_iter().collect(),
        history: history_v.into_iter().collect(),
        prohib: prohib_v.into_iter().collect(),
        prohib_rows: prohib_rows_v.into_iter().collect(),
        lti_base: lti_base_v.into_iter().collect(),
        thresh,
        frequency,
        base_level,
        ..SMemDB::default()
    };
    db.spread.traj = traj_v.into_iter().collect();
    db.spread.like = like_v.into_iter().collect();
    db.spread.traj_num = traj_num_v.into_iter().collect();
    db.spread.invalid = invalid_v.into_iter().collect();

    if ts.get(*i).map(|s| s.as_str()) == Some("hyper-mc-v1") {
        *i += 1;
        if let Some(aw) = Vec::<f64>::get(ts, i) {
            for (e, w) in db.edges.iter_mut().zip(aw.into_iter()) {
                e.attr_weight = w;
            }
        }
        if let Some(mc_v) = Vec::<(u64, Vec<Vec<u64>>)>::get(ts, i) {
            for (s, walks) in mc_v {
                for (wi, w) in walks.iter().enumerate() {
                    for &node in w.iter().take(w.len().saturating_sub(1)) {
                        db.spread.mc_node_walkers.entry(node).or_default().insert((s, wi as u32));
                    }
                }
                db.spread.mc_walks.insert(s, walks);
            }
        }
        if let Some(gen) = u64::get(ts, i) {
            db.spread.mc_gen = gen;
        }
    }

    db.rebuild_index();
    Some(db)
}

/// `tokens`.
pub fn tokens(s: &str) -> Vec<String> {
    s.replace('\n', " ").split(' ').filter(|t| !t.is_empty()).map(|t| t.to_string()).collect()
}

/// `render`: tokens written ten to a line.
pub fn render(a: &[String]) -> String {
    a.chunks(10).map(|c| c.join(" ")).collect::<Vec<_>>().join("\n")
}
