//! Eligibility traces as in Soar 9.6.6, and corrected (`rl --set eligibility-trace-mode corrected`; docs/confidence.md).
#![cfg(feature = "rl")]

use soar_core::embed::Agent;

/// Values and update counts of the RL rules of a chain of four moves, the last of which pays 1, after some tries in one top state.
fn chain(mode: &str, decay: &str, tries: usize) -> Vec<(f64, f64)> {
    let a = Agent::new();
    for c in ["trace 0", "rl --set learning on", "rl --set temporal-extension off", "rl --set learning-policy q-learning", "rl --set discount-rate 0.9",
              "rl --set eligibility-trace-decay-rate 0.9", "decide indifferent-selection --epsilon-greedy", "decide indifferent-selection --epsilon 0"] {
        a.execute(c).unwrap();
    }
    a.execute(&format!("rl --set decay-mode {decay}")).unwrap();
    a.execute(&format!("rl --set eligibility-trace-mode {mode}")).unwrap();
    let mut rs = vec![
        "sp {c*init (state <s> ^superstate nil) --> (<s> ^name c)}".to_string(),
        "sp {c*start (state <s> ^name c -^at) --> (<s> ^operator.name start)}".into(),
        "sp {c*start*a (state <s> ^operator.name start) --> (<s> ^at 0)}".into(),
        "sp {c*go (state <s> ^name c ^at { <p> < 4 }) --> (<s> ^operator <o> +) (<o> ^name go ^from <p>)}".into(),
        "sp {c*reward (state <s> ^at 4 ^reward-link <r>) --> (<r> ^reward.value 1.0)}".into(),
        "sp {c*end (state <s> ^at 4) --> (<s> ^operator.name end)}".into(),
        "sp {c*end*a (state <s> ^operator.name end) --> (<s> ^at 4 -)}".into(),
    ];
    for i in 0..4 {
        rs.push(format!("sp {{c*a{i} (state <s> ^operator <o>) (<o> ^name go ^from {i}) --> (<s> ^at {i} - ^at {})}}", i + 1));
        rs.push(format!("sp {{rl*{i} (state <s> ^name c ^operator <o> +) (<o> ^name go ^from {i}) --> (<s> ^operator <o> = 0.0)}}"));
    }
    for r in rs {
        a.execute(&r).unwrap();
    }
    a.execute(&format!("run {}", 6 * tries)).unwrap();
    let t = { let (o, r) = a.execute("print --rl").unwrap(); o + &r };
    (0..4)
        .map(|i| {
            let l = t.lines().find(|l| l.contains(&format!("rl*{i} "))).unwrap_or_else(|| panic!("{t}"));
            let f: Vec<f64> = l.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
            (f[1], f[0])
        })
        .collect()
}

/// Q(lambda) as in the textbook, with a constant step.
fn textbook(tries: usize) -> Vec<f64> {
    let (step, g, l) = (0.3, 0.9, 0.9);
    let mut q = vec![0.0; 4];
    for _ in 0..tries {
        let mut e = vec![0.0; 4];
        for t in 0..4 {
            e.iter_mut().for_each(|x| *x *= g * l);
            e[t] += 1.0;
            let d = if t == 3 { 1.0 } else { g * q[t + 1] } - q[t];
            (0..4).for_each(|i| q[i] += step * e[i] * d);
        }
    }
    q
}

#[test]
fn corrected_traces_are_the_textbooks() {
    for (x, y) in chain("corrected", "normal", 3).iter().zip(textbook(3)) {
        assert!((x.0 - y).abs() < 1e-6 && x.1 == 3.0, "{x:?} {y}");
    }
    // (in Soar 9.6.6 the traces go on into the next try, and each update counts)
    let s = chain("soar", "normal", 3);
    assert!(s[0].0 > textbook(3)[0] + 0.05 && s[0].1 == 12.0, "{s:?}");
}

#[test]
fn with_decay_mode_exp_a_value_is_the_average_return() {
    // (`print --rl` shows seven digits)
    // (the first try alone brings the reward back over the whole chain: 0.81 for each step)
    let c = chain("corrected", "exp", 1);
    for (i, x) in c.iter().enumerate() {
        assert!((x.0 - 0.81f64.powi(3 - i as i32)).abs() < 1e-6 && x.1 == 1.0, "{c:?}");
    }
    // (nothing in the chain is worth more than 1; Soar 9.6.6 learns more)
    assert!(chain("corrected", "exp", 9).iter().all(|x| x.0 <= 1.0 + 1e-9));
    assert!(chain("soar", "exp", 9).iter().any(|x| x.0 > 1.1));
}

/// Two moves, the second of which loses all, with a rule for each. What the first one is worth after the first try.
fn first_move(policy: &str, other: bool) -> f64 {
    let a = Agent::new();
    for c in ["trace 0", "rl --set learning on", "rl --set temporal-extension off", &format!("rl --set learning-policy {policy}"), "rl --set decay-mode exp",
              "rl --set eligibility-trace-decay-rate 0.9", "rl --set eligibility-trace-mode corrected", "decide indifferent-selection --epsilon-greedy",
              "decide indifferent-selection --epsilon 0", "decide indifferent-selection --first"] {
        a.execute(c).unwrap();
    }
    let way = if other { "sp {f*other (state <s> ^name f ^at 1) --> (<s> ^operator <o> +) (<o> ^name wait)}" } else { "sp {f*nothing (state <s> ^name none) --> (<s> ^x y)}" };
    for r in [
        "sp {f*init (state <s> ^superstate nil) --> (<s> ^name f)}",
        "sp {f*start (state <s> ^name f -^at) --> (<s> ^operator.name start)}",
        "sp {f*start*a (state <s> ^operator.name start) --> (<s> ^at 0)}",
        "sp {f*go (state <s> ^name f ^at { <p> < 2 }) --> (<s> ^operator <o> +) (<o> ^name go ^from <p>)}",
        way,
        "sp {f*a0 (state <s> ^operator <o>) (<o> ^name go ^from 0) --> (<s> ^at 0 - ^at 1)}",
        "sp {f*a1 (state <s> ^operator <o>) (<o> ^name go ^from 1) --> (<s> ^at 1 - ^at 2)}",
        "sp {f*reward (state <s> ^at 2 ^reward-link <r>) --> (<r> ^reward.value -1.0)}",
        "sp {f*end (state <s> ^at 2) --> (<s> ^operator.name end)}",
        "sp {f*end*halt (state <s> ^operator.name end) --> (halt)}",
        "sp {rl*0 (state <s> ^name f ^operator <o> +) (<o> ^name go ^from 0) --> (<s> ^operator <o> = 0.0)}",
        "sp {rl*1 (state <s> ^name f ^operator <o> +) (<o> ^name go ^from 1) --> (<s> ^operator <o> = 0.0)}",
        "sp {rl*w (state <s> ^name f ^operator <o> +) (<o> ^name wait) --> (<s> ^operator <o> = 0.0)}",
    ] {
        a.execute(r).unwrap();
    }
    a.execute("run 20").unwrap();
    let t = { let (o, r) = a.execute("print --rl").unwrap(); o + &r };
    let v = |n: &str| t.lines().find(|l| l.contains(n)).and_then(|l| l.split_whitespace().last()).and_then(|x| x.parse::<f64>().ok()).unwrap();
    assert_eq!(v("rl*1 "), -1.0, "the losing move was made: {t}");
    v("rl*0 ")
}

#[test]
fn a_loss_that_another_operator_avoids_is_not_passed_back() {
    for p in ["q-learning", "sarsa"] {
        assert!((first_move(p, false) + 0.81).abs() < 1e-9, "{p}");
        assert_eq!(first_move(p, true), 0.0, "{p}");
    }
}

#[test]
fn the_default_rate_goes_with_the_learning_policy() {
    let a = Agent::new();
    let rate = || a.execute("rl --get eligibility-trace-decay-rate").map(|(o, r)| (o + &r).trim().to_string()).unwrap();
    let policy = |p: &str| a.execute(&format!("rl --set learning-policy {p}")).map(|_| rate()).unwrap();
    // (with KETRACE=0 it is 0 for all, as in Soar 9.6.6)
    let on = if std::env::var("KETRACE").as_deref() == Ok("0") { "0" } else { "0.8" };
    assert_eq!(rate(), on);
    assert_eq!(policy("off-policy-gq-lambda"), "0");
    assert_eq!(policy("q-learning"), on);
    a.execute("rl --set eligibility-trace-decay-rate 0.5").unwrap();
    assert_eq!(policy("on-policy-gq-lambda"), "0.5");
}

#[test]
fn recent_outcomes_count_more_with_recency() {
    // (one operator, paid 1, 0, 0: 1/n gives 1/3; with H = 3 the steps are 1, 4/5, 4/6)
    let value = |h: &str| {
        let a = Agent::new();
        for c in ["trace 0", "rl --set learning on", "rl --set temporal-extension off", "rl --set learning-policy q-learning", "rl --set decay-mode exp"] {
            a.execute(c).unwrap();
        }
        a.execute(&format!("rl --set decay-mode-recency {h}")).unwrap();
        for r in [
            "sp {r*init (state <s> ^superstate nil) --> (<s> ^name r ^n 0)}",
            "sp {r*go (state <s> ^name r ^n { <n> < 3 } -^paid <n>) --> (<s> ^operator <o> +) (<o> ^name go ^n <n>)}",
            "sp {r*rl (state <s> ^name r ^operator <o> +) (<o> ^name go) --> (<s> ^operator <o> = 0.0)}",
            "sp {r*a (state <s> ^operator <o>) (<o> ^name go ^n <n>) --> (<s> ^paid <n>)}",
            "sp {r*reward (state <s> ^n 0 ^paid 0 ^reward-link <r>) --> (<r> ^reward.value 1.0)}",
            "sp {r*next (state <s> ^name r ^n <n> ^paid <n>) --> (<s> ^operator.name next)}",
            "sp {r*next*a (state <s> ^operator.name next ^n <n>) --> (<s> ^n <n> - ^n (+ <n> 1))}",
        ] {
            a.execute(r).unwrap();
        }
        a.execute("run 12").unwrap();
        let (o, r) = a.execute("print --rl").unwrap();
        (o + &r).lines().find(|l| l.contains("r*rl ")).and_then(|l| l.split_whitespace().last()).unwrap().parse::<f64>().unwrap()
    };
    assert!((value("0") - 1.0 / 3.0).abs() < 1e-5, "{}", value("0"));
    assert!((value("3") - 0.2 / 3.0).abs() < 1e-5, "{}", value("3"));
}
