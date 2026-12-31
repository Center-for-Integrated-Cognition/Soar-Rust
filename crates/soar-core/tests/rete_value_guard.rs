//! The guard of value joins (kernel/rete.rs, "guarded value joins"): random rules in random orders
//! of their conditions, over a random working memory that changes, have the same matches, each
//! once, as in a network without value joins and in the model of Soar's network (rete.rs). And the join of a value that many elements share gives no
//! tokens for the elements that nothing links to the match.
//! (One test: the reorderer's setting is the process's.)

use soar_core::kernel::rete::Kind;
use soar_core::kernel::Kernel;
use soar_core::matching::{self, reorder::set_value_order};
use soar_core::rete::Net;
use soar_core::sym::{Sym, Wme};
use soar_core::syntax::*;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
}

fn kernel(value: bool) -> Kernel {
    let mut k = Kernel::new();
    k.track = true;
    k.rete_value_hash = value;
    let s = k.syms.intern(&Sym::Id(1));
    k.syms.get_mut(s).goal = true;
    k
}

fn conds(text: &str) -> Vec<Cond> {
    matching::rete_conds(&soar_core::parse::parse_lhs_text(text).unwrap_or_else(|e| panic!("{:?}: {}", e, text)))
}

fn var(t: &Test) -> Option<String> {
    t.iter().find_map(|x| if let STest::Var(v) = x { Some(v.to_string()) } else { None })
}

/// A random order in which each condition has its identifier or its value bound (value first where
/// it can), and each negation the variables it shares with the positive conditions.
fn shuffled(r: &mut Rng, cs: &[Cond]) -> Vec<(Option<usize>, Cond)> {
    let pos: Vec<(usize, Pat)> = cs.iter().filter_map(|c| if let Cond::Pos(p) = c { Some(p.clone()) } else { None }).enumerate().collect();
    let mut left = pos.clone();
    let mut bound: Vec<String> = vec![];
    let mut out = vec![];
    while !left.is_empty() {
        let ok = |t: &Test, b: &[String]| var(t).is_some_and(|v| b.contains(&v));
        let by_value: Vec<usize> = (0..left.len()).filter(|&i| ok(&left[i].1.val, &bound) && !ok(&left[i].1.id, &bound)).collect();
        let by_id: Vec<usize> = (0..left.len()).filter(|&i| ok(&left[i].1.id, &bound)).collect();
        let i = if out.is_empty() {
            0
        } else if !by_value.is_empty() && (by_id.is_empty() || r.below(3) > 0) {
            by_value[r.below(by_value.len())]
        } else {
            by_id[r.below(by_id.len())]
        };
        let (n, p) = left.remove(i);
        for t in [&p.id, &p.attr, &p.val] {
            bound.extend(var(t));
        }
        out.push((Some(n), Cond::Pos(p)));
    }
    // (every variable is bound at the end of the positive conditions)
    out.extend(cs.iter().filter(|c| !matches!(c, Cond::Pos(_))).map(|c| (None, c.clone())));
    out
}

fn rule(r: &mut Rng) -> String {
    let mut vars = vec!["<s>".to_string()];
    let mut s = String::new();
    let cond = |r: &mut Rng, vars: &mut Vec<String>, fresh: bool| {
        let i = vars[r.below(vars.len())].clone();
        let a = ["a", "b", "c", "a", "b", "c", "a", "<at>"][r.below(8)];
        let v = match r.below(6) {
            0 => ["x", "y"][r.below(2)].to_string(),
            1 | 2 => vars[r.below(vars.len())].clone(),
            _ if fresh => {
                vars.push(format!("<v{}>", vars.len()));
                vars.last().unwrap().clone()
            }
            _ => vars[r.below(vars.len())].clone(),
        };
        // (a variable attribute has its own name each time, so that it joins nothing)
        let a = if a == "<at>" { format!("<at{}>", r.below(1000)) } else { a.to_string() };
        format!("({} ^{} {}{})", i, a, v, if r.below(12) == 0 { " +" } else { "" })
    };
    s.push_str("(state <s> ^a <v1>) (<s> ^b <v2>)");
    vars.extend(["<v1>".to_string(), "<v2>".to_string()]);
    for _ in 0..2 + r.below(5) {
        s.push_str(&cond(r, &mut vars, true));
    }
    let mut inner = vars.clone();
    match r.below(4) {
        0 => s.push_str(&format!("-{}", cond(r, &mut inner, false))),
        1 => {
            let c = format!("{} {} {}", cond(r, &mut inner, true), cond(r, &mut inner, true), cond(r, &mut inner, true));
            s.push_str(&format!("-{{{}}}", c));
        }
        _ => {}
    }
    s
}

/// The matches, and that each has one token.
fn matches(k: &Kernel) -> Vec<(u32, Vec<u64>)> {
    let mut v: Vec<_> = k.live.keys().cloned().collect();
    v.sort();
    let mut toks = 0;
    for n in k.nodes.iter().filter(|n| n.kind == Kind::P) {
        let mut t = n.tokens.first;
        while t != u32::MAX {
            toks += 1;
            t = k.toks.get(t).nlink.next;
        }
    }
    assert_eq!(toks, v.len(), "a match has two tokens");
    v
}

#[test]
fn guarded_joins_lose_nothing_and_make_little() {
    let (mut guards, mut found) = (0, 0);
    for seed in 1..=400u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (mut plain, mut with) = (kernel(false), kernel(true));
        let mut net = Net::default();
        net.goals = vec![1];
        let mut texts = vec![];
        let add = |r: &mut Rng, texts: &mut Vec<String>, plain: &mut Kernel, with: &mut Kernel, net: &mut Net| {
            let t = rule(r);
            let cs = conds(&t);
            let name = format!("r{}", texts.len());
            let mut n = 0;
            let ordered: Vec<_> = cs.iter().map(|c| (matches!(c, Cond::Pos(_)).then(|| { n += 1; n - 1 }), c.clone())).collect();
            set_value_order(false);
            plain.add_prod(&name, &ordered);
            net.add_prod(&name, &ordered);
            set_value_order(true);
            with.add_prod(&name, &shuffled(r, &cs));
            texts.push(t);
        };
        for _ in 0..3 {
            add(&mut r, &mut texts, &mut plain, &mut with, &mut net);
        }
        let mut wm: Vec<(u64, u64, usize, Sym, bool, u32, u32)> = vec![];
        for tt in 1..=120u64 {
            if wm.len() > 25 && r.below(2) == 0 {
                let x = wm.swap_remove(r.below(wm.len()));
                plain.remove_wme(x.5);
                with.remove_wme(x.6);
                net.remove_wme(x.0);
            } else {
                let (i, a) = (1 + r.below(5) as u64, r.below(3));
                let v = if r.below(5) == 0 { Sym::Str(["x", "y"][r.below(2)].into()) } else { Sym::Id(1 + r.below(5) as u64) };
                let acc = r.below(12) == 0;
                if wm.iter().any(|x| (x.1, x.2, &x.3, x.4) == (i, a, &v, acc)) {
                    continue;
                }
                let at = Sym::Str(["a", "b", "c"][a].into());
                let p = plain.make_wme_s(&Sym::Id(i), &at, &v, acc, tt);
                let w = with.make_wme_s(&Sym::Id(i), &at, &v, acc, tt);
                plain.add_wme(p);
                with.add_wme(w);
                net.add_wme(tt, Wme { id: i, attr: at, val: v.clone(), acc, dup: 0 });
                wm.push((tt, i, a, v, acc, p, w));
            }
            if tt == 60 {
                add(&mut r, &mut texts, &mut plain, &mut with, &mut net);
            }
            let (a, b) = (matches(&plain), matches(&with));
            assert_eq!(a, b, "seed {} step {}\n{:?}", seed, tt, wm);
            let mut m: Vec<(u32, Vec<u64>)> = net.live.keys().map(|k| (k.0[1..].parse().unwrap(), k.1.clone())).collect();
            m.sort();
            assert_eq!(a, m, "against the model: seed {} step {}\n{:?}", seed, tt, texts);
            found += a.len();
        }
        guards += with.nodes.iter().filter(|n| n.kind == Kind::Guard).count();
        // (the rules go one by one, and the network with them)
        while let Some(p) = with.nodes.iter().position(|n| n.kind == Kind::P) {
            with.excise_p_node(p as u32);
        }
        assert!(with.nodes.iter().all(|n| matches!(n.kind, Kind::Dummy | Kind::Dead)), "seed {}: nodes left", seed);
        assert_eq!(with.token_count(), 0);
    }
    assert!(guards > 300 && found > 10_000, "guards {} matches {}", guards, found);

    // 40 operators' desireds each link one object; the 40 objects share one handle. The join by
    // handle gives each desired its own object only (without the guard, 1,600 tokens).
    let mut k = kernel(true);
    let cs = conds("(state <s> ^handle <h>) (<s> ^desired <d>) (<o> ^handle <h>) (<d> ^object <o>) (<o> ^n <n>)");
    let ordered: Vec<_> = cs.into_iter().enumerate().map(|(i, c)| (Some(i), c)).collect();
    set_value_order(true);
    k.add_prod("shared-value", &ordered);
    let str = |s: &str| Sym::Str(s.into());
    let mut tt = 0;
    let mut add = |k: &mut Kernel, i: u64, a: &str, v: Sym| {
        tt += 1;
        let w = k.make_wme_s(&Sym::Id(i), &str(a), &v, false, tt);
        k.add_wme(w);
    };
    add(&mut k, 1, "handle", str("Mug1"));
    for i in 0..40 {
        add(&mut k, 1, "desired", Sym::Id(100 + i));
        // (the link first in one half, last in the other)
        if i % 2 == 0 {
            add(&mut k, 100 + i, "object", Sym::Id(200 + i));
        }
        add(&mut k, 200 + i, "handle", str("Mug1"));
        add(&mut k, 200 + i, "n", str("1"));
        if i % 2 == 1 {
            add(&mut k, 100 + i, "object", Sym::Id(200 + i));
        }
    }
    assert_eq!(matches(&k).len(), 40);
    assert!(k.token_count() < 250, "{} tokens", k.token_count());
}
