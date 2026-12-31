//! `chunk allow-opaque confident`: chunks only over recalls that are certain. For semantic memory
//! that is a recall by link, or a query that one memory alone matches; for episodic memory a
//! recall by episode number, or a query that the episode matches exactly.
#![cfg(all(feature = "chunking", feature = "epmem"))]

use soar_core::embed::Agent;

fn out(a: &Agent, c: &str) -> String {
    let (p, r) = a.execute(c).unwrap_or_else(|e| panic!("{c}: {e:?}"));
    p + &r + &a.take_prints().concat()
}

fn agent(setting: &str, rules: &[&str]) -> Agent {
    let a = Agent::new();
    out(&a, "chunk always");
    out(&a, &format!("chunk allow-opaque {setting}"));
    for c in rules {
        out(&a, c);
    }
    a
}

fn refused(a: &Agent) -> u32 {
    let t = out(a, "chunk");
    t.split("uncertain recalls").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap()
}

const FRUIT: &str = "smem --add {
 (@1 ^kind apple ^color red ^size 3 ^sort old)
 (@2 ^kind apple ^color green ^size 5)
 (@3 ^kind pear ^color yellow ^size 5)}";

/// The chunks (0 or 1) learned from one recall from semantic memory with this command.
fn smem(setting: &str, command: &str, result: &str) -> (usize, u32) {
    let a = agent(
        setting,
        &[
            "smem --set learning on",
            FRUIT,
            "sp {init (state <s> ^superstate nil) --> (<s> ^link <l> ^kind apple ^pear pear ^none plum ^four 4) (link-stm-to-ltm <l> 1)}",
            &format!("sp {{cue (state <s> ^superstate <ss> ^smem.command <c>) (<ss> ^link <l> ^kind <k> ^pear <p> ^none <n> ^four <f>) --> (<c> {command})}}"),
            &format!("sp {{result (state <s> ^superstate <ss> ^smem.result.{result}) --> (<ss> ^answer yes)}}"),
        ],
    );
    out(&a, "run 3");
    let n = out(&a, "print --chunks").matches("chunk*").count();
    (n, if setting == "confident" { refused(&a) } else { 0 })
}

#[test]
fn semantic_memory() {
    let got = "retrieved.color";
    for (command, result, sure) in [
        ("^retrieve <l>", got, true),
        ("^query.kind <p>", got, true),
        ("^query.kind <k>", got, false),
        ("^query <q>) (<q> ^kind <k> ^color red", got, true),
        ("^query.kind <k> ^neg-query.sort old", got, true),
        ("^query.kind <k> ^prohibit <l>", got, true),
        ("^query.kind <n>", "failure", false),
        // the largest apple is one, the largest fruit are two
        ("^query.kind <k> ^math-query.size.max <x>", got, true),
        ("^query.size <any> ^math-query.size.max <x>", got, false),
        ("^query.size <any> ^math-query.size.min <x>", got, true),
        ("^query.size <any> ^math-query.size.less <f>", got, true),
        ("^query.size <any> ^math-query.size.greater <f>", got, false),
    ] {
        assert_eq!(smem("on", command, result).0, 1, "{command}");
        assert_eq!(smem("off", command, result).0, 0, "{command}");
        let (n, no) = smem("confident", command, result);
        assert_eq!(n, sure as usize, "{command}");
        assert_eq!(no > 0, !sure, "{command}");
    }
}

/// The same from episodic memory: episodes 1 and 2 hold a red apple on the shelf, 3 and later a green one.
fn epmem(setting: &str, command: &str, result: &str) -> usize {
    let a = agent(
        setting,
        &[
            "epmem --set learning on",
            "epmem --set trigger dc",
            "epmem --set phase selection",
            "sp {init (state <s> ^superstate nil) --> (<s> ^step 1 ^fruit <f> ^kind apple ^two 2 ^ninety 90) (<f> ^kind apple ^place shelf ^color red)}",
            "sp {propose (state <s> ^superstate nil ^step { <n> < 5 }) --> (<s> ^operator <o> + =) (<o> ^name step ^num <n>)}",
            "sp {step (state <s> ^operator <o> ^step <n>) (<o> ^name step ^num <n>) --> (<s> ^step <n> - (+ <n> 1))}",
            "sp {change (state <s> ^operator.num 2 ^fruit <f>) --> (<f> ^color red - ^color green)}",
            &format!("sp {{cue (state <s> ^superstate <ss> ^epmem.command <c>) (<ss> ^step 5 ^kind <k> ^two <t> ^ninety <n>) --> (<c> {command})}}"),
            &format!("sp {{result (state <s> ^superstate <ss> ^epmem.result.{result}) --> (<ss> ^answer yes)}}"),
        ],
    );
    out(&a, "run 7");
    out(&a, "print --chunks").matches("chunk*").count()
}

#[test]
fn episodic_memory() {
    let got = "retrieved.fruit.color";
    for (command, result, sure) in [
        ("^retrieve <t>", got, true),
        ("^retrieve <n>", "retrieved no-memory", false),
        ("^query.fruit.kind <k>", got, true),
        ("^query.fruit <f>) (<f> ^kind <k> ^place shelf ^color red", got, true),
        ("^query.fruit <f>) (<f> ^kind <k> ^place table", got, false),
        ("^query.fruit.kind pear", "failure", false),
        ("^query.fruit.kind <k> ^neg-query.fruit.color green", got, true),
        ("^query.fruit.kind <k> ^neg-query.fruit.place shelf", got, false),
    ] {
        assert_eq!(epmem("on", command, result), 1, "{command}");
        assert_eq!(epmem("off", command, result), 0, "{command}");
        assert_eq!(epmem("confident", command, result), sure as usize, "{command}");
    }
}

/// A recall two states down, whose answer the state between passes up: that state's rule is
/// learned over the justification, or not at all.
#[test]
fn through_a_state_between() {
    for (kind, sure) in [("pear", true), ("apple", false)] {
        let a = agent(
            "confident",
            &[
                "smem --set learning on",
                FRUIT,
                &format!("sp {{init (state <s> ^superstate nil) --> (<s> ^kind {kind})}}"),
                "sp {cue (state <s> ^superstate <ss> ^smem.command <c>) (<ss> ^superstate.kind <k>) --> (<c> ^query.kind <k>)}",
                "sp {result (state <s> ^superstate <ss> ^smem.result.retrieved.color <x>) (<ss> ^superstate.kind) --> (<ss> ^color <x>)}",
                "sp {up (state <s> ^superstate <ss> ^color <x>) (<ss> ^kind) --> (<ss> ^answer <x>)}",
            ],
        );
        out(&a, "run 6");
        let t = out(&a, "print --chunks");
        assert_eq!(t.contains("chunk*up"), sure, "{kind}: {t}");
        assert!(out(&a, "print s1").contains("^answer"), "{kind}");
    }
}

#[test]
fn the_setting() {
    let a = Agent::new();
    assert!(out(&a, "chunk allow-opaque").contains("is on"));
    assert!(!out(&a, "chunk").contains("uncertain recalls"));
    out(&a, "chunk allow-opaque confident");
    let _ = a.execute("chunk allow-opaque maybe");
    assert!(out(&a, "chunk allow-opaque").contains("is confident"));
    assert!(out(&a, "chunk ?").contains("allow-opaque               [ on | off | CONFIDENT ]"));
    out(&a, "chunk allow-opaque on");
    assert!(out(&a, "chunk allow-opaque").contains("is on"));
}
