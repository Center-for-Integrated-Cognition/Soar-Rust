//! `chunk allow-uncertain-operators confident`: over a pick by RL values only a
//! numeric preference is chunked (docs/confidence.md).
#![cfg(all(feature = "rl", feature = "chunking"))]

use soar_core::embed::Agent;

/// The rules learned after `n` decisions of an agent in tools/confidence/agents.
fn learned(file: &str, setup: &[&str], n: u32) -> Vec<String> {
    let a = Agent::new();
    let path = format!("{}/../../tools/confidence/agents/{}", env!("CARGO_MANIFEST_DIR"), file);
    for c in ["trace 0", "chunk always", "decide srand 1", &format!("source {}", path)].iter().chain(setup) {
        a.execute(c).unwrap();
    }
    a.execute(&format!("run {}", n)).unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    format!("{p}{r}").split("sp {").skip(1).map(|s| s.to_string()).collect()
}

const CONFIDENT: &str = "chunk allow-uncertain-operators confident";

fn actions(rules: &[String]) -> Vec<&str> {
    rules.iter().map(|r| r.split("-->").nth(1).unwrap()).collect()
}

#[test]
fn an_application_over_an_uncertain_pick_is_not_learned() {
    let on = learned("sum.soar", &[], 2000);
    assert!(actions(&on).iter().any(|a| a.contains("^hand")));
    let c = learned("sum.soar", &[CONFIDENT], 2000);
    assert!(c.is_empty(), "{c:?}");
}

#[test]
fn a_result_by_chance_is_not_learned() {
    let c = learned("chance.soar", &[CONFIDENT], 3000);
    assert!(!actions(&c).iter().any(|a| a.contains("^hand")));
}

#[test]
fn evidence_after_the_value_is_read_and_printed() {
    let a = Agent::new();
    let sp = |v: &str| format!("sp {{r (state <s> ^superstate nil ^operator <o> +) --> (<s> ^operator <o> = {})}}", v);
    let print = |a: &Agent| {
        let (p, r) = a.execute("print r").unwrap();
        format!("{p}{r}")
    };
    a.execute(&sp("0.30, 12, 0.04")).unwrap();
    let t = print(&a);
    assert!(t.contains("= 0.300000, 12, 0.04)") && t.contains("# value, count, variance"), "{}", t);
    let b = Agent::new();
    let f = std::env::temp_dir().join(format!("evidence-{}.soar", std::process::id()));
    std::fs::write(&f, &t).unwrap();
    b.execute(&format!("source {}", f.display())).unwrap();
    std::fs::remove_file(&f).unwrap();
    assert_eq!(print(&b), t);
    b.execute("decide confidence evidence off").unwrap();
    assert!(print(&b).contains("= 0.300000)"));
}

#[test]
fn a_numeric_result_updates_its_chunk() {
    let rl = ["rl --set learning on", "rl --set decay-mode exp", "rl --set temporal-extension off", "rl --set discount-rate 0", "decide confidence impasse on", CONFIDENT];
    let c = learned("imagine.soar", &rl, 2000);
    // (one rule for each different pay, near the pay itself)
    assert_eq!(c.len(), 5);
    let v = |pay: &str| -> f64 {
        let r = c.iter().find(|r| r.contains(&format!(" {})", pay))).unwrap();
        r.rsplit('=').next().unwrap().split([',', ')']).next().unwrap().trim().parse().unwrap()
    };
    assert!((v("65") - 0.65).abs() < 0.1 && (v("70") - 0.7).abs() < 0.1);
}

/// The counts (all, simulated) of the RL rule in a substate that is rewarded by `reward`.
fn counts(reward: &str) -> (f64, f64) {
    let a = Agent::new();
    for c in [
        "trace 0",
        "rl --set learning on",
        "decide confidence impasse on",
        "sp {top (state <s> ^superstate nil) --> (<s> ^pay 0.5 ^operator <o> +) (<o> ^name wait)}",
        "sp {top*reward (state <s> ^superstate nil ^pay <p> ^reward-link <r>) --> (<r> ^reward.value <p>)}",
        "sp {sub*mine (state <s> ^superstate.pay <p>) --> (<s> ^pay <p>)}",
        "sp {sub*start (state <s> ^superstate.operator) --> (<s> ^n 0)}",
        "sp {sub*propose (state <s> ^superstate <ss> ^n <n>) --> (<s> ^operator <o> +) (<o> ^name think ^n <n>)}",
        "sp {sub*apply (state <s> ^superstate <ss> ^operator <o> ^n <n>) (<o> ^name think) --> (<s> ^n <n> - ^n (+ <n> 1))}",
        "sp {sub*value (state <s> ^superstate <ss> ^operator <o> +) (<o> ^name think) --> (<s> ^operator <o> = 0.0)}",
        reward,
    ] {
        a.execute(c).unwrap();
    }
    a.execute("run 20").unwrap();
    let (p, r) = a.execute("decide confidence rules").unwrap();
    let t = format!("{p}{r}");
    let l = t.lines().find(|l| l.starts_with("sub*value ")).unwrap_or_else(|| panic!("{}", t));
    let n = |k: &str| l.split(k).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    (n("updates"), n("simulated"))
}

#[test]
fn a_reward_is_real_if_it_comes_from_the_top_states() {
    // (passed down from the top state's reward-link, through another element)
    let (n, sim) = counts("sp {sub*reward (state <s> ^superstate.reward-link.reward.value <v> ^reward-link <r>) --> (<s> ^felt <v>) (<r> ^reward.value <v>)}");
    assert!(n > 0.0 && sim == 0.0, "{} {}", n, sim);
    // (worked out in the substate from the same facts)
    let (n, sim) = counts("sp {sub*reward (state <s> ^superstate <ss> ^pay <v> ^reward-link <r>) --> (<r> ^reward.value <v>)}");
    assert!(n > 0.0 && sim == n, "{} {}", n, sim);
}

#[test]
fn both_kinds_of_evidence_are_written() {
    let a = Agent::new();
    a.execute("sp {r (state <s> ^superstate nil ^operator <o> +) --> (<s> ^operator <o> = 0.5, 30, 0.04, 0.0333333, 0, 20, 0.6, 0.3)}").unwrap();
    let (p, r) = a.execute("print r").unwrap();
    let t = format!("{p}{r}");
    assert!(t.contains(", 20, 0.6, 0.3)") && t.contains("simulated count, simulated value, real value"), "{}", t);
}

#[test]
fn evidence_can_be_counted_as_one_kind() {
    let rl = ["rl --set learning on", "rl --set decay-mode exp", "rl --set temporal-extension off", "rl --set discount-rate 0", "decide confidence impasse on", CONFIDENT];
    let on = learned("imagine.soar", &rl, 500);
    assert!(on.iter().any(|r| r.contains("simulated count")));
    let off = learned("imagine.soar", &[&rl[..], &["decide confidence kinds off"]].concat(), 500);
    assert!(!off.is_empty() && !off.iter().any(|r| r.contains("simulated count")));
}

#[test]
fn a_result_is_a_starting_value_where_more_follows() {
    let rl = |discount: &'static str| ["rl --set learning on", "rl --set decay-mode exp", "rl --set temporal-extension off", discount, "decide confidence impasse on", CONFIDENT];
    // (nothing that follows counts, so what is imagined is the value, and is evidence for it)
    let whole = learned("imagine.soar", &rl("rl --set discount-rate 0"), 4);
    assert!(!whole.is_empty() && whole.iter().all(|r| r.contains("simulated count")), "{:?}", whole);
    let start = learned("imagine.soar", &rl("rl --set discount-rate 0.9"), 4);
    assert!(!start.is_empty() && !start.iter().any(|r| r.contains("count")), "{:?}", start);
}

#[test]
fn the_impasse_name_outlives_the_impasses() {
    // (no rule names the impasse, so between two of them nothing else refers to `uncertain`,
    // and unused symbols are freed now and then)
    let a = Agent::new();
    for c in [
        "trace 0",
        "decide srand 2",
        "rl --set learning on",
        "rl --set decay-mode exp",
        "rl --set temporal-extension off",
        "rl --set discount-rate 0",
        "decide confidence impasse on",
        "sp {init (state <s> ^superstate nil) --> (<s> ^trial 0)}",
        "sp {deal (state <s> ^superstate nil -^thing) --> (<s> ^operator.name deal)}",
        "sp {deal*apply (state <s> ^operator.name deal) --> (<s> ^thing.side (rand-int 1))}",
        "sp {use (state <s> ^superstate nil ^thing) --> (<s> ^operator <a> + ^operator <b> +) (<a> ^is 0) (<b> ^is 1)}",
        "sp {rl*0 (state <s> ^operator <o> +) (<o> ^is 0) --> (<s> ^operator <o> = 0.0)}",
        "sp {rl*1 (state <s> ^operator <o> +) (<o> ^is 1) --> (<s> ^operator <o> = 0.0)}",
        "sp {right (state <s> ^operator.is <x> ^thing.side <x> ^trial <t> ^reward-link <r>) --> (<r> ^reward <w>) (<w> ^value 1 ^for <t>)}",
        "sp {next (state <s> ^operator.is ^thing <i> ^trial <t>) --> (<s> ^thing <i> - ^trial <t> - ^trial (+ <t> 1))}",
        "sp {forget (state <s> ^operator.name deal ^reward-link <r>) (<r> ^reward <w>) (<w> ^for) --> (<r> ^reward <w> -)}",
        "run 6000",
    ] {
        a.execute(c).unwrap();
    }
    let (p, r) = a.execute("decide confidence").unwrap();
    let t = format!("{p}{r}");
    let n: u32 = t.split("Uncertain impasses: ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!(n >= 2, "{t}");
}

/// What an agent learns over a random pick in a substate between `left` and `right`, whose
/// preferences are `prefs` (and `more` rules).
fn over_a_pick(prefs: &str, more: &[&str]) -> usize {
    let a = Agent::new();
    let sub = format!("sp {{q*sub (state <s> ^impasse no-change ^attribute operator ^superstate.operator.name go) --> (<s> ^name sub ^operator <a> + ^operator <b> + {prefs}) (<a> ^name left) (<b> ^name right)}}");
    let rules = [
        "trace 0",
        "chunk always",
        CONFIDENT,
        "sp {p*go (state <s> ^superstate nil -^done) --> (<s> ^operator.name go)}",
        &sub,
        "sp {q*result (state <s> ^operator.name <n> ^superstate <ss>) (<ss> ^operator.name go) --> (<ss> ^done <n>)}",
    ];
    for c in rules.iter().chain(more) {
        a.execute(c).unwrap();
    }
    a.execute("run 6").unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    format!("{p}{r}").matches("^done ").count()
}

/// Indifference that the agent states is knowledge: such a pick is chunked as in Soar 9.6.6. A pick by the values of
/// RL rules is not.
#[test]
fn only_picks_by_rl_values_are_uncertain() {
    let rl = "sp {q*rl (state <s> ^name sub ^operator <o> +) (<o> ^name << left right >>) --> (<s> ^operator <o> = 0.0)}";
    // (an RL rule for one of them only)
    let rl_left = "sp {q*rl (state <s> ^name sub ^operator <o> +) (<o> ^name left) --> (<s> ^operator <o> = 0.0)}";
    assert_eq!(over_a_pick("^operator <a> = ^operator <b> =", &[]), 1);
    assert_eq!(over_a_pick("^operator <a> = <b>", &[]), 1);
    assert_eq!(over_a_pick("^operator <a> = 0.5 ^operator <b> = 0.5", &[]), 1);
    assert_eq!(over_a_pick("", &[rl]), 0);
    assert_eq!(over_a_pick("^operator <a> = ^operator <b> =", &[rl_left]), 0);
}

/// A number that a rule draws in the substate is still not learned.
#[test]
fn a_random_number_is_not_learned() {
    let a = Agent::new();
    for c in [
        "trace 0",
        "chunk always",
        CONFIDENT,
        "sp {p*roll (state <s> ^superstate nil -^done) --> (<s> ^operator.name roll)}",
        "sp {q*roll (state <s> ^impasse no-change ^attribute operator ^superstate.operator.name roll) --> (<s> ^die (rand-int 5))}",
        "sp {q*result (state <s> ^die <n> ^superstate <ss>) (<ss> ^operator.name roll) --> (<ss> ^done <n>)}",
        "run 6",
    ] {
        a.execute(c).unwrap();
    }
    let (p, r) = a.execute("print --chunks -f").unwrap();
    assert!(!format!("{p}{r}").contains("^done"));
}
