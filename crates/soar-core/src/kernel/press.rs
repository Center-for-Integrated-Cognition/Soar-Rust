//! Compact storage of the records that rules are kept as (texts, packed conditions and
//! actions): the rules of a file are much alike, so each record is written as the pieces it
//! repeats from a sample of earlier records, or from itself, and the bytes in between. Records
//! are read back one at a time.

use std::borrow::Cow;
use std::sync::Arc;

/// A record; `base` is the sample it refers to (none: the bytes as they are).
#[derive(Clone, Debug)]
pub struct Pressed {
    base: Option<Arc<Vec<u8>>>,
    b: Box<[u8]>,
}

/// The sample's size: places in it take two bytes.
const BASE: usize = 1 << 14;
/// The least record text between two samples (each stays while a record refers to it).
const STRETCH: usize = 1 << 17;
const HASH_BITS: u32 = 13;
const LEAST: usize = 5;

/// Presses the records of one kind while a file loads.
#[derive(Default)]
pub struct Press {
    base: Arc<Vec<u8>>,
    /// The latest record bytes: the next sample.
    late: Vec<u8>,
    /// Bytes taken and bytes written since the sample was made.
    taken: usize,
    written: usize,
    /// Places (from 1) in the sample followed by the record, by the hash of what is there.
    at: Vec<u32>,
    out: Vec<u8>,
}

#[inline(always)]
fn four(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

#[inline(always)]
fn hash(x: u32) -> usize {
    (x.wrapping_mul(0x9e37_79b1) >> (32 - HASH_BITS)) as usize
}

pub(super) fn put(b: &mut Vec<u8>, mut x: usize) {
    while x > 0x7f {
        b.push(x as u8 | 0x80);
        x >>= 7;
    }
    b.push(x as u8);
}

pub(super) fn take(b: &[u8], i: &mut usize) -> usize {
    let (mut x, mut sh) = (0, 0);
    loop {
        let c = b[*i];
        *i += 1;
        x |= ((c & 0x7f) as usize) << sh;
        if c & 0x80 == 0 {
            return x;
        }
        sh += 7;
    }
}

impl Pressed {
    /// The bytes as they are.
    pub fn plain(r: &[u8]) -> Pressed {
        Pressed { base: None, b: r.into() }
    }

    /// How long the record is (without the sample it may refer to).
    pub fn len(&self) -> usize {
        self.b.len()
    }
    pub fn get(&self) -> Cow<'_, [u8]> {
        let Some(base) = &self.base else { return Cow::Borrowed(&self.b) };
        let mut out: Vec<u8> = Vec::with_capacity(self.b.len() * 4 + 64);
        let mut i = 0;
        while i < self.b.len() {
            let n = take(&self.b, &mut i);
            out.extend_from_slice(&self.b[i..i + n]);
            i += n;
            if i == self.b.len() {
                break;
            }
            let n = take(&self.b, &mut i) + LEAST;
            let from = take(&self.b, &mut i);
            if from < base.len() {
                out.extend_from_slice(&base[from..from + n]);
            } else {
                // (the piece can run into what it makes: then it repeats)
                let from = from - base.len();
                let mut left = n;
                while left > 0 {
                    let k = left.min(out.len() - from);
                    out.extend_from_within(from..from + k);
                    left -= k;
                }
            }
        }
        Cow::Owned(out)
    }
}

impl Press {
    pub fn press(&mut self, r: &[u8]) -> Pressed {
        // (a new sample once there is one to take, then when the one in use fits badly)
        let poor = if self.base.is_empty() { self.late.len() >= BASE } else { self.taken >= STRETCH && self.written * 3 > self.taken };
        if poor {
            let from = self.late.len().saturating_sub(BASE);
            self.base = Arc::new(self.late[from..].to_vec());
            (self.taken, self.written) = (0, 0);
            self.at.clear();
            self.at.resize(1 << HASH_BITS, 0);
            for i in 0..self.base.len().saturating_sub(3) {
                self.at[hash(four(&self.base, i))] = i as u32 + 1;
            }
        }
        if self.late.len() >= 4 * BASE {
            self.late.drain(..3 * BASE);
        }
        self.late.extend_from_slice(r);
        // (the records before the first sample are few: as they are)
        if self.base.is_empty() {
            return Pressed::plain(r);
        }
        let nb = self.base.len();
        self.out.clear();
        let (mut i, mut lit) = (0, 0);
        while i + LEAST <= r.len() {
            let x = four(r, i);
            let h = &mut self.at[hash(x)];
            let p = *h as usize;
            // (the sample's places stay: records come and go)
            if p == 0 || p > nb {
                *h = (nb + i) as u32 + 1;
            }
            let p = p.wrapping_sub(1);
            // (a place an earlier record left is as good if the bytes agree)
            let n = if p < nb {
                self.base[p..].iter().zip(&r[i..]).take_while(|(a, b)| a == b).count()
            } else if p != usize::MAX && p - nb < i {
                r[p - nb..].iter().zip(&r[i..]).take_while(|(a, b)| a == b).count()
            } else {
                0
            };
            if n < LEAST {
                // (faster over bytes that repeat nothing)
                i += 1 + (i - lit) / 16;
                continue;
            }
            put(&mut self.out, i - lit);
            self.out.extend_from_slice(&r[lit..i]);
            put(&mut self.out, n - LEAST);
            put(&mut self.out, p);
            i += n;
            lit = i;
        }
        if lit < r.len() {
            put(&mut self.out, r.len() - lit);
            self.out.extend_from_slice(&r[lit..]);
        }
        self.taken += r.len();
        self.written += self.out.len();
        Pressed { base: Some(self.base.clone()), b: self.out.as_slice().into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut p = Press::default();
        let mut x = 7u32;
        let mut all = vec![];
        for k in 0..4000usize {
            let mut r: Vec<u8> = vec![];
            while r.len() < k % 300 {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                match (x >> 16) % 5 {
                    0 => r.extend_from_slice(b"(state <s> ^operator <o> +)"),
                    1 => r.extend_from_slice(b"aaaaaaaaaaaaaaaaaaaa"),
                    2 => r.extend_from_slice(format!("^name x{}", k / 500).as_bytes()),
                    _ => r.push((x >> 20) as u8),
                }
            }
            all.push((p.press(&r), r));
        }
        for (a, r) in &all {
            assert_eq!(&*a.get(), &r[..]);
        }
        assert!(all.iter().map(|a| a.0.b.len()).sum::<usize>() < all.iter().map(|a| a.1.len()).sum::<usize>() / 2);
    }
}
