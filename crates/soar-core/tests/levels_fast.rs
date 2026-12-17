//! Experimental `levels fast`: identifier levels after link removals without Soar's walk over
//! working memory, while there is one goal. Garbage in cycles must still go, and what is still
//! linked must stay; `check` compares every phase with Soar's walk.

use soar_core::embed::Agent;

const RULES: &[&str] = &[
        "sp {init (state <s> ^superstate nil -^step) --> (<s> ^operator <o> + >) (<o> ^name init)}",
        "sp {init*apply (state <s> ^operator.name init) --> (<s> ^step 1)}",
        "sp {tick*propose (state <s> ^superstate nil ^step <n> < 12) --> (<s> ^operator <o> + =) (<o> ^name tick ^n <n>)}",
        "sp {tick*apply (state <s> ^operator <o> ^step <n>) (<o> ^name tick ^n <n>) --> (<s> ^step <n> - (+ <n> 1))}",
        // a cycle a <-> b linked from the state by ^ring and, separately, by ^keep through c
        "sp {build (state <s> ^operator.name tick ^step 1) --> (<s> ^ring <a> ^keep <c> ^hub <h>) (<a> ^next <b> ^tag a) (<b> ^next <a> ^tag b) (<c> ^holds <b> ^tag c) (<h> ^item <a> <b> <c>)}",
        // step 3: the hub goes (links to a, b, c removed; all still linked)
        "sp {drop-hub (state <s> ^operator.name tick ^step 3 ^hub <h>) --> (<s> ^hub <h> -)}",
        // step 5: ^ring goes; the cycle is still held through ^keep
        "sp {drop-ring (state <s> ^operator.name tick ^step 5 ^ring <a>) --> (<s> ^ring <a> -)}",
        // step 7: c lets go of b; the cycle a <-> b is now garbage, c stays
        "sp {drop-holds (state <s> ^operator.name tick ^step 7 ^keep <c>) (<c> ^holds <b>) --> (<c> ^holds <b> -)}",
        // a second cycle that links back to the state itself
        "sp {build2 (state <s> ^operator.name tick ^step 8) --> (<s> ^loop <x>) (<x> ^up <s> ^peer <y>) (<y> ^peer <x>)}",
        "sp {drop-loop (state <s> ^operator.name tick ^step 10 ^loop <x>) --> (<s> ^loop <x> -)}",
        "sp {see (state <s> ^superstate nil ^step <n>) (<q> ^tag <t>) (state <s> ^<< ring keep >> <r>) (<r> ^<< next holds tag >> <z>) --> (write |SEE | <n> | | <t> (crlf))}",
];

fn run(mode: &str) -> (String, String) {
    let a = Agent::new();
    if mode != "off" {
        a.execute(&format!("levels fast {mode}")).unwrap();
    }
    let rules = RULES;
    for &r in rules {
        a.execute(r).unwrap();
    }
    a.execute("run 14").unwrap();
    let _ = a.take_prints();
    let wm = a.execute("print -d 4 s1").map(|x| format!("{}{}{}", x.0, x.1, a.take_prints().join(""))).unwrap();
    let st = a.execute("levels").map(|x| format!("{}{}{}", x.0, x.1, a.take_prints().join(""))).unwrap();
    let count = wm.lines().filter(|l| l.contains('^')).count().to_string();
    (count + &wm.matches("^tag").count().to_string(), st)
}

#[test]
fn garbage_in_cycles_goes_and_the_rest_stays() {
    let (off, _) = run("off");
    let (check, st) = run("check");
    assert!(st.contains("disagreements with Soar's walk 0"), "{}", st);
    let (on, st_on) = run("on");
    assert_eq!(off, check);
    assert_eq!(off, on);
    assert!(st_on.contains("levels fast is on"), "{}", st_on);
    assert!(!st_on.contains("phases with one goal 0,"), "{}", st_on);
    assert!(off.len() >= 2 && !off.ends_with('0'), "{}", off);
}

/// With `snapshot`: a restore keeps the setting, and the run after it ends as a plain run does.
#[test]
fn a_restore_keeps_the_setting() {
    let (off, _) = run("off");
    let a = Agent::new();
    a.execute("levels fast check").unwrap();
    a.execute("snapshot --on").unwrap();
    for r in RULES {
        a.execute(r).unwrap();
    }
    a.execute("run 9").unwrap();
    a.execute("snapshot --restore 4").unwrap();
    a.execute("run 10").unwrap();
    let _ = a.take_prints();
    let wm = a.execute("print -d 4 s1").map(|x| format!("{}{}{}", x.0, x.1, a.take_prints().join(""))).unwrap();
    let st = a.execute("levels").map(|x| format!("{}{}{}", x.0, x.1, a.take_prints().join(""))).unwrap();
    assert!(st.contains("levels fast is check"), "{}", st);
    assert!(st.contains("disagreements with Soar's walk 0"), "{}", st);
    let count = wm.lines().filter(|l| l.contains('^')).count().to_string();
    assert_eq!(off, count + &wm.matches("^tag").count().to_string());
}
