//! Soar's Mersenne Twister (Lean `Soar/Rand.lean`: `MT`, Soar `MTRand`, MT19937).

const N: usize = 624;
const M: usize = 397;

#[derive(Clone, Debug)]
pub struct Mt {
    pub st: Vec<u32>,
    pub idx: usize,
    /// Set when the generator is the process's one (`Mt::join_process`): draws and seeds go
    /// to it, as every agent in a Soar 9.6.6 process draws from the one static `gSoarRand`.
    pub shared: Option<std::sync::Arc<std::sync::Mutex<(Vec<u32>, usize)>>>,
}

/// The process's generator (Soar's `static MTRand gSoarRand`), made on first use with the
/// seed a new agent's generator has (0).
fn process_rng() -> std::sync::Arc<std::sync::Mutex<(Vec<u32>, usize)>> {
    static P: std::sync::OnceLock<std::sync::Arc<std::sync::Mutex<(Vec<u32>, usize)>>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let m = Mt::seed(0);
        std::sync::Arc::new(std::sync::Mutex::new((m.st, m.idx)))
    })
    .clone()
}

#[inline]
fn twist(m: u32, s0: u32, s1: u32) -> u32 {
    let mix = (s0 & 0x8000_0000) | (s1 & 0x7fff_ffff);
    m ^ (mix >> 1) ^ (0u32.wrapping_sub(s1 & 1) & 0x9908_b0df)
}

/// `MTRand::reload`.
fn reload(a: &mut [u32]) {
    for i in 0..N - M {
        a[i] = twist(a[i + M], a[i], a[i + 1]);
    }
    for i in N - M..N - 1 {
        a[i] = twist(a[i + M - N], a[i], a[i + 1]);
    }
    a[N - 1] = twist(a[M - 1], a[N - 1], a[0]);
}

impl Mt {
    /// `MTRand::seed(uint32)`.
    pub fn seed(s: u32) -> Mt {
        let mut a = Vec::with_capacity(N);
        a.push(s);
        for i in 1..N {
            let r = a[i - 1];
            a.push(1812433253u32.wrapping_mul(r ^ (r >> 30)).wrapping_add(i as u32));
        }
        reload(&mut a);
        Mt { st: a, idx: 0, shared: None }
    }
    /// A placeholder generator with no state (not for drawing numbers).
    pub fn empty() -> Mt {
        Mt { st: Vec::new(), idx: N, shared: None }
    }
    /// From now on, draw from and seed the process's generator, shared by every agent that
    /// joins it (soar-sml and the embedding interface: Soar 9.6.6's `gSoarRand`).
    pub fn join_process(&mut self) {
        self.shared = Some(process_rng());
    }
    /// `SoarSeedRNG(s)`: this generator (the process's, if joined) starts again from `s`.
    pub fn reseed(&mut self, s: u32) {
        let m = Mt::seed(s);
        match &self.shared {
            Some(p) => *p.lock().unwrap_or_else(|e| e.into_inner()) = (m.st, m.idx),
            None => (self.st, self.idx) = (m.st, m.idx),
        }
    }
    /// This generator (the process's, if joined) takes `m`'s state.
    pub fn set_state(&mut self, m: &Mt) {
        match &self.shared {
            Some(p) => *p.lock().unwrap_or_else(|e| e.into_inner()) = (m.st.clone(), m.idx),
            None => (self.st, self.idx) = (m.st.clone(), m.idx),
        }
    }
    /// `MTRand::randInt()`.
    pub fn rand_int(&mut self) -> u32 {
        if let Some(p) = &self.shared {
            let mut g = p.lock().unwrap_or_else(|e| e.into_inner());
            let (st, idx) = &mut *g;
            return Self::draw(st, idx);
        }
        Self::draw(&mut self.st, &mut self.idx)
    }
    fn draw(st: &mut [u32], idx: &mut usize) -> u32 {
        if *idx >= N {
            reload(st);
            *idx = 0;
        }
        let mut y = st[*idx];
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        *idx += 1;
        y ^ (y >> 18)
    }
    /// `MTRand::randInt(n)`: an integer in [0, n] (at most 64 tries, as the specification).
    pub fn rand_int_n(&mut self, n: u32) -> u32 {
        let mut used = n;
        used |= used >> 1;
        used |= used >> 2;
        used |= used >> 4;
        used |= used >> 8;
        used |= used >> 16;
        let mut out = 0;
        for _ in 0..64 {
            out = self.rand_int() & used;
            if out <= n {
                break;
            }
        }
        out
    }
    /// `MTRand::rand()`: a real number in [0, 1].
    pub fn rand(&mut self) -> f64 {
        let i = self.rand_int();
        i as f64 * (1.0 / 4294967295.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_values() {
        // MT19937 reference: seed 5489 gives 3499211612 first
        let mut m = Mt::seed(5489);
        assert_eq!(m.rand_int(), 3499211612);
    }
}

/// The same sequence as tools/lean MtCheck (seeds 0, 42, 5489, 2^32-1): 1300 `randInt`,
/// 300 `randInt(k % 17)`, 300 `rand` bit patterns each.
pub fn check_sequence() -> Vec<String> {
    let mut out = Vec::new();
    for s in [0u32, 42, 5489, 4294967295] {
        let mut m = Mt::seed(s);
        for _ in 0..1300 {
            out.push(m.rand_int().to_string());
        }
        for k in 0..300u32 {
            out.push(m.rand_int_n(k % 17).to_string());
        }
        for _ in 0..300 {
            out.push(m.rand().to_bits().to_string());
        }
    }
    out
}
