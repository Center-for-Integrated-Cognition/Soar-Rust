//! Past episodes in place of an action model, and model elements compiled to rules
//! (library/recall.soar and elements.soar; docs/confidence.md).
#![cfg(all(feature = "rl", feature = "chunking", feature = "epmem"))]

use soar_core::embed::Agent;
use std::sync::Mutex;

static ONE: Mutex<()> = Mutex::new(());

/// A world whose rules work only on the real state: from `a` to `b` or `c`, and on to the end,
/// which is worth something after `b`. How many rewards a lookahead saw.
fn imagined_rewards(recall: bool) -> u32 {
    small_world(recall, &[]).0
}

/// ... the rules learned, and semantic memory. `more`: commands after the task's.
fn small_world(recall: bool, more: &[&str]) -> (u32, Vec<String>, String) {
    // (agents of one process share the random numbers: one at a time, so that a run can be repeated)
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let a = Agent::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut task = vec![
        "decide srand 3".to_string(),
        "rl --set learning on".into(),
        "rl --set decay-mode exp".into(),
        "rl --set temporal-extension off".into(),
        "rl --set learning-policy q-learning".into(),
        "decide indifferent-selection --epsilon-greedy".into(),
        "decide confidence impasse on".into(),
        // (these tests need the same thing simulated again and again)
        "decide confidence calm 0".into(),
        format!("source {dir}/library/lookahead.soar"),
        format!("source {dir}/library/rewards.soar"),
        // (the agent works out itself when it is done and what that is worth)
        "epmem --set exclusions done".into(),
        "epmem --set exclusions reward".into(),
        "sp {w*init (state <s> ^superstate nil) --> (<s> ^name w ^at a)}".into(),
        "sp {w*go (state <s> ^name w ^at { <a> << a b c >> }) --> (<s> ^operator <o1> + ^operator <o2> +) (<o1> ^name go ^way left ^from <a>) (<o2> ^name go ^way right ^from <a>)}".into(),
        "sp {w*rl :template (state <s> ^name w ^operator <o> +) (<o> ^name go ^way <w> ^from <a>) --> (<s> ^operator <o> = 0.0)}".into(),
        "sp {w*left (state <s> ^superstate nil ^operator <o> ^at a) (<o> ^name go ^way left ^from a) --> (<s> ^at a - ^at b)}".into(),
        "sp {w*right (state <s> ^superstate nil ^operator <o> ^at a) (<o> ^name go ^way right ^from a) --> (<s> ^at a - ^at c)}".into(),
        "sp {w*on*b (state <s> ^superstate nil ^operator <o> ^at b) (<o> ^name go ^from b) --> (<s> ^at b - ^at good)}".into(),
        "sp {w*on*c (state <s> ^superstate nil ^operator <o> ^at c) (<o> ^name go ^from c) --> (<s> ^at c - ^at bad)}".into(),
        "sp {w*good (state <s> ^name w ^at good) --> (<s> ^done yes ^reward 1)}".into(),
        "sp {w*bad (state <s> ^name w ^at bad) --> (<s> ^done yes ^reward 0)}".into(),
        "sp {w*again (state <s> ^superstate nil ^done yes) --> (<s> ^operator.name again)}".into(),
        "sp {w*again*a (state <s> ^superstate nil ^operator.name again ^at <x>) --> (<s> ^at <x> - ^at a)}".into(),
    ];
    if recall {
        task.push(format!("source {dir}/library/recall.soar"));
    }
    task.extend(more.iter().map(|c| c.replace("DIR", dir)));
    for c in &task {
        a.execute(c).unwrap();
    }
    // (an impasse in which only one operator can be simulated yet lasts for its whole budget)
    a.execute("run 12000").unwrap();
    let (p, r) = a.execute("decide confidence").unwrap();
    let t = format!("{p}{r}");
    let l = t.lines().find(|l| l.starts_with("Rewards in substates: ")).unwrap();
    let n = l.split(" real, ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    let rules = format!("{p}{r}").split("sp {").skip(1).map(str::to_string).collect();
    let (p, r) = a.execute("print -d 1 @").unwrap();
    (n, rules, format!("{p}{r}"))
}

#[test]
fn past_episodes_stand_in_for_a_model() {
    assert_eq!(imagined_rewards(false), 0);
    assert!(imagined_rewards(true) > 10);
}

/// (this world is settled too soon for 3 confirmations)
const ELEMENTS: [&str; 4] = [
    "source DIR/library/elements.soar",
    "excise elements*elaborate*confirmations",
    "sp {confirmations (state <s> ^name recall) --> (<s> ^confirmations 1)}",
    "chunk only",
];

#[test]
fn confirmed_elements_become_rules() {
    let (n, rules, _) = small_world(true, &ELEMENTS);
    assert!(n > 10);
    // (the situation and the operator as constants, only for imagined states, and nothing of the search)
    let r = rules.iter().find(|r| r.contains("(<s1> ^at c)")).unwrap_or_else(|| panic!("{rules:?}"));
    assert!(r.contains("^at a") && r.contains("^imagined yes") && r.contains("^way right"), "{r}");
    assert!(rules.iter().all(|r| !r.contains("confirm") && !r.contains("smem") && !r.contains("epmem")), "{rules:?}");
}

#[test]
fn chance_is_not_compiled() {
    // from `a`, left leads to `b` or `c` by chance
    // (with the 3 confirmations of the library: after 1, the first toss would be compiled)
    let mut more = vec!["source DIR/library/elements.soar", "chunk only"];
    more.push("decide confidence margin 0.01");
    more.push("excise w*left");
    // (the coin is on a structure, which is not compared)
    more.push("sp {w*toss (state <s> ^superstate nil ^operator.name again) --> (<s> ^coin <c>) (<c> ^up (rand-int 1))}");
    more.push("sp {w*toss*first (state <s> ^superstate nil ^operator.name go -^coin) --> (<s> ^coin <c>) (<c> ^up (rand-int 1))}");
    more.push("sp {w*toss*used (state <s> ^superstate nil ^operator.name again ^coin <c>) --> (<s> ^coin <c> -)}");
    more.push("sp {w*toss*0 (state <s> ^superstate nil ^operator <o> ^at a ^coin.up 0) (<o> ^name go ^way left ^from a) --> (<s> ^at a - ^at b)}");
    more.push("sp {w*toss*1 (state <s> ^superstate nil ^operator <o> ^at a ^coin.up 1) (<o> ^name go ^way left ^from a) --> (<s> ^at a - ^at c)}");
    let (_, rules, elements) = small_world(true, &more);
    assert!(elements.contains("^status unreliable"), "{elements}");
    assert!(rules.iter().all(|r| !(r.contains("^at a") && r.contains("^way left"))), "{rules:?}");
}

/// Four places and a robot, in objects and relations (docs/confidence.md): `go` works from every place to every
/// other one, and only the last place is worth something. The rules learned, with the first random seed with which
/// `found` holds for them. (The world is small: with some seeds the agent has settled what to do before a rule is due.)
fn places(more: &[&str], found: impl Fn(&[String]) -> bool) -> Vec<String> {
    let mut rules = vec![];
    for seed in 1..=10 {
        rules = places_with(seed, more);
        if found(&rules) {
            break;
        }
    }
    rules
}

fn places_with(seed: u32, more: &[&str]) -> Vec<String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let a = Agent::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut task = vec![
        format!("decide srand {seed}"),
        "rl --set learning on".into(),
        "rl --set decay-mode exp".into(),
        "rl --set temporal-extension off".into(),
        "rl --set learning-policy q-learning".into(),
        "decide indifferent-selection --epsilon-greedy".into(),
        "decide confidence impasse on".into(),
        "chunk only".into(),
        "chunk allow-uncertain-operators confident".into(),
        "epmem --set exclusions done".into(),
        "epmem --set exclusions reward".into(),
    ];
    task.extend(["rewards", "lookahead", "world", "recall", "models", "explore"].map(|l| format!("source {dir}/library/{l}.soar")));
    task.extend(
        [
            "sp {p*init (state <s> ^superstate nil) --> (<s> ^name places ^world <w>) (<w> ^objects <os> ^at <r>) \
             (<os> ^object <b> <p1> <p2> <p3> <p4>) (<b> ^object-handle robot ^type robot) (<p1> ^object-handle one ^type place) \
             (<p2> ^object-handle two ^type place) (<p3> ^object-handle three ^type place) (<p4> ^object-handle four ^type place) \
             (<r> ^argument1 <b> ^argument2 <p1>)}",
            "sp {p*space (state <s> ^name places) --> (<s> ^problem-space <p>) (<p> ^name places ^copy-relation at)}",
            "sp {p*go (state <s> ^name places ^world <w> -^done yes) (<w> ^objects.object <p> ^at.argument2 <> <p>) (<p> ^type place) \
             --> (<s> ^operator <o> +) (<o> ^name go ^task-operator true ^argument1 <p>)}",
            "sp {p*rl :template (state <s> ^name places ^world.at.argument2.object-handle <x> ^operator <o> +) \
             (<o> ^name go ^argument1.object-handle <h>) --> (<s> ^operator <o> = 0.0)}",
            // (what the world does: only for the real state)
            "sp {p*world (state <s> ^superstate nil ^operator <o> ^world.at <r>) (<o> ^name go ^argument1 <p>) \
             (<r> ^argument2 { <> <p> <q> }) --> (<r> ^argument2 <q> - <p>)}",
            "sp {p*done (state <s> ^name places ^world.at.argument2.object-handle four) --> (<s> ^done yes ^reward 1)}",
            "sp {p*again (state <s> ^superstate nil ^done yes) --> (<s> ^operator.name again)}",
            "sp {p*again*a (state <s> ^superstate nil ^operator.name again ^world <w>) (<w> ^at <r> ^objects.object <p>) \
             (<p> ^object-handle one) (<r> ^argument2 { <> <p> <q> }) --> (<r> ^argument2 <q> - <p>)}",
        ]
        .map(String::from),
    );
    task.extend(more.iter().map(|c| c.to_string()));
    for c in &task {
        a.execute(c).unwrap();
    }
    a.execute("run 3000").unwrap();
    let (p, r) = a.execute("print --chunks -f").unwrap();
    format!("{p}{r}").split("sp {").skip(1).map(str::to_string).collect()
}

#[test]
fn one_general_element_for_all_places() {
    // (this world is settled before the third confirmation)
    // (the robot goes from where it is to argument1, whatever the places are called)
    let goes = |r: &&String| r.contains("^argument2 <") && r.contains("- ^second <");
    let rules = places(
        &["excise models*elaborate*confirmations", "sp {confirmations (state <s> ^name recall) --> (<s> ^confirmations 1)}"],
        |rules| rules.iter().any(|r| goes(&r)),
    );
    let r = rules.iter().find(goes).unwrap_or_else(|| panic!("{rules:?}"));
    assert!(r.contains("^imagined yes") && r.contains("^name go"), "{r}");
    for p in ["one", "two", "three", "four"] {
        assert!(!r.contains(&format!("object-handle {p}")) && !r.contains(&format!("^{p} <")), "{r}");
    }
    assert!(rules.iter().all(|r| !r.contains("confirm") && !r.contains("smem") && !r.contains("epmem")), "{rules:?}");
}

#[test]
fn elements_name_the_next_place_and_a_value() {
    // (places never change, and each has a next one and a color; `go` to a place ends at the next one; a robot with no paint takes the color)
    // (with one confirmation a rule for the first place is learned as well. The robot has no paint only at `one`, so that may be a condition
    // of what paints it: no episode tells that the place does not matter)
    let moves = |r: &&String| r.contains("^next") && r.contains("- ^second <") && !r.contains("object-handle one");
    let paints = |r: &&String| r.contains("^color <") && r.contains("^paint <");
    let rules = places(&[
        "excise models*elaborate*confirmations",
        "sp {confirmations (state <s> ^name recall) --> (<s> ^confirmations 1)}",
        "excise p*init",
        "sp {p*init (state <s> ^superstate nil) --> (<s> ^name places ^world <w>) (<w> ^objects <os> ^at <r> ^next <n1> <n2> <n3> <n4>) \
         (<os> ^object <b> <p1> <p2> <p3> <p4>) (<b> ^object-handle robot ^type robot ^paint none) \
         (<p1> ^object-handle one ^type place ^static true ^color red) (<p2> ^object-handle two ^type place ^static true ^color blue) \
         (<p3> ^object-handle three ^type place ^static true ^color green) (<p4> ^object-handle four ^type place ^static true ^color gray) \
         (<n1> ^argument1 <p1> ^argument2 <p2>) (<n2> ^argument1 <p2> ^argument2 <p3>) (<n3> ^argument1 <p3> ^argument2 <p4>) \
         (<n4> ^argument1 <p4> ^argument2 <p1>) (<r> ^argument1 <b> ^argument2 <p1>)}",
        "sp {p*shared (state <s> ^name places ^problem-space <p>) --> (<p> ^share-relation next)}",
        "excise p*go",
        "sp {p*go (state <s> ^name places ^world <w> -^done yes) (<w> ^at.argument2 <x> ^next <n>) (<n> ^argument1 <p> ^argument2 <> <x>) \
         --> (<s> ^operator <o> +) (<o> ^name go ^task-operator true ^argument1 <p>)}",
        "excise p*world",
        "sp {p*world :o-support (state <s> ^superstate nil ^operator <o> ^world <w>) (<o> ^name go ^argument1 <p> -^over) (<w> ^at <r> ^next <n>) \
         (<n> ^argument1 <p> ^argument2 <q>) (<r> ^argument2 <x>) --> (<r> ^argument2 <x> - <q>) (<o> ^over yes)}",
        "sp {p*world*paint (state <s> ^superstate nil ^operator <o> ^world.objects.object <b>) (<o> ^name go ^argument1.color <c>) (<b> ^paint none) \
         --> (<b> ^paint none - <c>)}",
        "sp {p*again*paint (state <s> ^superstate nil ^operator.name again ^world.objects.object <b>) (<b> ^paint { <> none <c> }) --> (<b> ^paint <c> - none)}",
    ], |rules| rules.iter().any(|r| moves(&r)) && rules.iter().any(|r| paints(&r)));
    for (r, start) in [(rules.iter().find(moves), "-"), (rules.iter().find(paints), "one")] {
        let r = r.unwrap_or_else(|| panic!("{rules:#?}"));
        for p in ["one", "two", "three", "four", "red", "blue", "green", "gray"] {
            assert!((p == start || !r.contains(&format!("object-handle {p}"))) && !r.contains(&format!("^color {p}")) && !r.contains(&format!("^{p} <")), "{r}");
        }
    }
}

#[test]
fn elements_say_a_sum() {
    // (each place has a number of things, and `go` takes those of the place left along to the place reached, where they are added.
    // Only ten at the last place are worth something)
    // (what is added is a number of this situation, and so is what it is added to. With one confirmation a rule for one
    // place may be learned as well)
    let adds = |r: &&String| r.contains("^things (+ <") && !["one", "two", "three", "four"].iter().any(|p| r.contains(&format!("object-handle {p}")));
    let rules = places(&[
        "excise models*elaborate*confirmations",
        "sp {confirmations (state <s> ^name recall) --> (<s> ^confirmations 1)}",
        "excise p*done",
        "sp {p*done (state <s> ^name places ^world.objects.object <p>) (<p> ^object-handle four ^things >= 10) --> (<s> ^done yes ^reward 1)}",
        "excise p*init",
        "sp {p*init (state <s> ^superstate nil) --> (<s> ^name places ^world <w>) (<w> ^objects <os> ^at <r>) \
         (<os> ^object <b> <p1> <p2> <p3> <p4>) (<b> ^object-handle robot ^type robot) \
         (<p1> ^object-handle one ^type place ^things 1) (<p2> ^object-handle two ^type place ^things 2) \
         (<p3> ^object-handle three ^type place ^things 3) (<p4> ^object-handle four ^type place ^things 5) \
         (<r> ^argument1 <b> ^argument2 <p1>)}",
        "excise p*go",
        "sp {p*go (state <s> ^name places ^world <w> -^done yes) (<w> ^objects.object { <p> <> <q> } ^at.argument2 <q>) (<p> ^type place) \
         --> (<s> ^operator <o> +) (<o> ^name go ^task-operator true ^argument1 <q> ^argument2 <p>)}",
        "excise p*rl",
        "sp {p*rl :template (state <s> ^name places ^operator <o> +) (<o> ^name go ^argument1.object-handle <h> ^argument2.object-handle <g>) \
         --> (<s> ^operator <o> = 0.0)}",
        "excise p*world",
        "sp {p*world (state <s> ^superstate nil ^operator <o> ^world.at <r>) (<o> ^name go ^argument2 <p>) \
         (<r> ^argument2 { <> <p> <q> }) --> (<r> ^argument2 <q> - <p>)}",
        "sp {p*world*things :o-support (state <s> ^superstate nil ^operator <o>) (<o> ^name go ^argument1 <q> ^argument2 <p> -^over) \
         (<q> ^things <n>) (<p> ^things <m>) --> (<q> ^things <n> - 0) (<p> ^things <m> - (+ <m> <n>)) (<o> ^over yes)}",
        // (the next episode starts with other numbers)
        "sp {p*again*things :o-support (state <s> ^superstate nil ^operator <o> ^world.objects.object <p>) (<o> ^name again) (<p> ^type place ^things <n>) (<o> -^over <p>) \
         --> (<p> ^things <n> - (+ 1 (rand-int 6))) (<o> ^over <p>)}",
    ], |rules| rules.iter().any(|r| adds(&r)));
    assert!(rules.iter().any(|r| adds(&r)), "{rules:#?}");
}

#[test]
fn equal_predictions_make_one_relation() {
    // (two compiled rules that say the same, or one with two matches: a relation for each would double the matches of the next
    // move imagined, and so on, until the memory is full)
    let lib = concat!(env!("CARGO_MANIFEST_DIR"), "/../../library/world.soar");
    let a = Agent::new();
    for c in [
        "trace 0".to_string(),
        format!("source {lib}"),
        "sp {q*init (state <s> ^superstate nil) --> (<s> ^imagined yes ^name q ^problem-space <ps> ^world <w> ^operator <o> +) \
         (<o> ^name move) (<ps> ^copy-relation clear between) (<w> ^objects <os> ^on <r> ^between <q>) (<q> ^argument1 <c> ^argument2 <b> ^argument3 <a>) (<os> ^object <a> <b> <c>) (<a> ^object-handle a) (<b> ^object-handle b) \
         (<c> ^object-handle c) (<r> ^argument1 <a> ^argument2 <b>)}".to_string(),
        "sp {q*predict (state <s> ^superstate <t>) (<t> ^superstate nil) --> (<s> ^imagined-state <t> ^operator <o> +) (<o> ^predict <p>) \
         (<p> ^effect <e1> <e2> <e3> <e4> <e5> <e6> <e7> <e8>) \
         (<e1> ^change add ^kind relation ^name clear ^argument1 b ^argument2 none ^argument3 none) \
         (<e2> ^change add ^kind relation ^name clear ^argument1 b ^argument2 none ^argument3 none) \
         (<e3> ^change add ^kind relation ^name on ^argument1 c ^argument2 b ^argument3 none) \
         (<e4> ^change add ^kind relation ^name on ^argument1 c ^argument2 b ^argument3 none) \
         (<e5> ^change add ^kind relation ^name between ^argument1 a ^argument2 b ^argument3 c) \
         (<e6> ^change add ^kind relation ^name between ^argument1 a ^argument2 b ^argument3 c) \
         (<e7> ^change remove ^kind relation ^name between ^argument1 c ^argument2 b ^argument3 a) \
         (<e8> ^change add ^kind relation ^name between ^argument1 a ^argument2 c ^argument3 b)}".to_string(),
    ] {
        a.execute(&c).unwrap();
    }
    a.execute("run 4").unwrap();
    let count = |n: &str| {
        let (x, y) = a.execute("print -i w1").unwrap();
        format!("{x}{y}").matches(&format!("W1 ^{n} ")).count()
    };
    assert_eq!((count("clear"), count("on"), count("between")), (1, 2, 2));
}
