//! Chunks over semantic memory test what the retrieval depended on: which memory the cue named and
//! the values of a math query (`chunk smem-cue-tests`; Soar 9.6.6 leaves both out).
#![cfg(feature = "chunking")]

use soar_core::embed::Agent;

const FRUIT: &str = "smem --add {
 (@1 ^kind apple ^color red ^size 3 ^grower @10)
 (@2 ^kind pear ^color green ^size 5 ^grower @11)
 (@3 ^kind plum ^color blue ^size 7 ^grower @11)
 (@10 ^country france ^name anna)
 (@11 ^country spain ^name juan)}";

/// Things to answer one at a time, each in a substate that asks semantic memory.
const TASK: [&str; 5] = [
    "sp {propose (state <s> ^superstate nil ^todo <t>) (<t> ^nr <n> -^done) -{(<s> ^todo <u>) (<u> ^nr < <n> -^done)} --> (<s> ^operator <o> +) (<o> ^name work ^thing <t>)}",
    "sp {apply (state <s> ^operator <o>) (<o> ^name work ^thing <t>) (<t> ^answer <a>) --> (<t> ^done yes) (write (crlf) |ANSWER | <a> (crlf))}",
    "sp {elaborate (state <s> ^superstate.operator <o>) (<o> ^name work ^thing <t>) --> (<s> ^thing <t>)}",
    "sp {answer (state <s> ^thing <t> ^smem.result.retrieved.color <c>) --> (<t> ^answer <c>)}",
    "sp {no-answer (state <s> ^thing <t> ^smem.result.failure) --> (<t> ^answer none)}",
];

/// The answers in order, the number of substates and the chunks.
fn run(tests: bool, rules: &[&str]) -> (Vec<String>, usize, String) {
    let a = Agent::new();
    let out = |c: &str| {
        let (p, r) = a.execute(c).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        p + &r
    };
    let mut all = vec!["smem --set learning on", "chunk always", if tests { "chunk smem-cue-tests on" } else { "chunk smem-cue-tests off" }, FRUIT];
    all.extend(TASK);
    all.extend(rules);
    for c in all {
        out(c);
    }
    let t = out("run 30") + &a.take_prints().concat();
    let ans = t.split("ANSWER ").skip(1).map(|x| x.split_whitespace().next().unwrap().to_string()).collect();
    (ans, t.matches("(operator no-change)").count(), out("print --chunks -f"))
}

/// Three things that know which memory stands for them: the third the same as the first.
const LINKED: &str = "sp {init (state <s> ^superstate nil) -->
 (<s> ^todo <t1> <t2> <t3>) (<t1> ^nr 1 ^object <x1>) (<t2> ^nr 2 ^object <x2>) (<t3> ^nr 3 ^object <x3>)
 (<x1> ^seen yes) (<x2> ^seen yes) (<x3> ^seen yes)
 (link-stm-to-ltm <x1> 1) (link-stm-to-ltm <x2> 2) (link-stm-to-ltm <x3> 1)}";

#[test]
fn retrieve_tests_which_memory() {
    let ask = "sp {ask (state <s> ^thing.object <x> ^smem.command <c>) --> (<c> ^retrieve <x>)}";
    let (ans, subs, chunks) = run(true, &[LINKED, ask]);
    assert_eq!(ans, ["red", "green", "red"], "{chunks}");
    assert_eq!(subs, 2, "the chunk of the first answers the third\n{chunks}");
    assert!(chunks.contains("@ 1 ") && chunks.contains("@ 2 "), "{chunks}");
    // (as Soar: whatever the object is, it is red)
    let (ans, _, chunks) = run(false, &[LINKED, ask]);
    assert_eq!(ans, ["red", "red", "red"], "{chunks}");
    assert!(!chunks.contains('@'), "{chunks}");
}

/// The rules print in a form that loads again and tests the same.
#[test]
fn chunks_load_again() {
    let ask = "sp {ask (state <s> ^thing.object <x> ^smem.command <c>) --> (<c> ^retrieve <x>)}";
    let (_, _, chunks) = run(true, &[LINKED, ask]);
    let rules: Vec<String> = chunks.split("\n}").filter(|r| r.contains("sp {")).map(|r| format!("{}\n}}", r.trim()).replace(":chunk\n", "\n")).collect();
    assert_eq!(rules.len(), 2);
    let mut all: Vec<&str> = vec![LINKED];
    all.extend(rules.iter().map(|r| r.as_str()));
    let (ans, subs, _) = run(true, &all);
    assert_eq!((ans, subs), (vec!["red".to_string(), "green".into(), "red".into()], 0));
}

/// A memory as a value of the query's cue, and in what the query must not find.
#[test]
fn linked_cue_values() {
    let who = "sp {init (state <s> ^superstate nil) -->
 (<s> ^todo <t1> <t2>) (<t1> ^nr 1 ^object <x1>) (<t2> ^nr 2 ^object <x2>) (<x1> ^seen yes) (<x2> ^seen yes)
 (link-stm-to-ltm <x1> 10) (link-stm-to-ltm <x2> 11)}";
    let ask = "sp {ask (state <s> ^thing.object <x> ^smem.command <c>) --> (<c> ^query.grower <x>)}";
    let (ans, _, chunks) = run(true, &[who, ask]);
    assert_eq!(ans[0], "red");
    assert!(ans[1] == "green" || ans[1] == "blue", "{ans:?}\n{chunks}");
    assert_eq!(run(false, &[who, ask]).0, ["red", "red"]);

    let not = "sp {ask (state <s> ^thing.object <x> ^smem.command <c>) --> (<c> ^query.size <any> ^neg-query.grower <x>)}";
    let (ans, _, chunks) = run(true, &[who, not]);
    assert!(ans[0] != "red" && ans[1] == "red", "{ans:?}\n{chunks}");
}

#[test]
fn prohibit_tests_which_memory() {
    let who = "sp {init (state <s> ^superstate nil) -->
 (<s> ^todo <t1> <t2>) (<t1> ^nr 1 ^object <x1>) (<t2> ^nr 2 ^object <x2>) (<x1> ^seen yes) (<x2> ^seen yes)
 (link-stm-to-ltm <x1> 2) (link-stm-to-ltm <x2> 3)}";
    let ask = "sp {ask (state <s> ^thing.object <x> ^smem.command <c>) --> (<c> ^query.grower.x <any> ^prohibit <x>)}";
    let ask = ask.replace("query.grower.x <any>", "query <q>").replace(")}", ") (<q> ^grower <any>) (<c> ^math-query.size.greater 4)}");
    let (ans, _, chunks) = run(true, &[who, &ask]);
    assert_eq!(ans, ["blue", "green"], "{chunks}");
    assert_eq!(run(false, &[who, &ask]).0, ["blue", "blue"]);
}

/// An identifier with no memory in a cue matches any value; one with a memory does not.
#[test]
fn unlinked_cue_value() {
    let who = "sp {init (state <s> ^superstate nil) -->
 (<s> ^todo <t1> <t2>) (<t1> ^nr 1 ^object <x1>) (<t2> ^nr 2 ^object <x2>) (<x1> ^seen yes) (<x2> ^seen yes)
 (link-stm-to-ltm <x2> 10)}";
    let ask = "sp {ask (state <s> ^thing.object <x> ^smem.command <c>) --> (<c> ^query <q>) (<q> ^grower <x>) (<c> ^math-query.size.max <any>)}";
    let (ans, _, chunks) = run(true, &[who, ask]);
    assert_eq!(ans, ["blue", "red"], "{chunks}");
    assert!(chunks.contains("@-"), "{chunks}");
    assert_eq!(run(false, &[who, ask]).0, ["blue", "blue"]);
}

#[test]
fn math_query_tests_its_values() {
    let who = "sp {init (state <s> ^superstate nil) -->
 (<s> ^todo <t1> <t2> <t3>) (<t1> ^nr 1 ^limit 4) (<t2> ^nr 2 ^limit 2) (<t3> ^nr 3 ^limit 4)}";
    let ask = "sp {ask (state <s> ^thing.limit <l> ^smem.command <c>) --> (<c> ^query.color <any> ^math-query.size.less <l>)}";
    let (ans, subs, chunks) = run(true, &[who, ask]);
    assert_eq!(ans, ["red", "none", "red"], "{chunks}");
    assert_eq!(subs, 2, "{chunks}");
    assert_eq!(run(false, &[who, ask]).0, ["red", "red", "red"]);
}

/// Retrievals in a row: only what the first cue took from the superstate is tested, not the
/// memories met on the way.
#[test]
fn chain_of_retrievals() {
    let who = "sp {init (state <s> ^superstate nil) -->
 (<s> ^todo <t1> <t2> <t3>) (<t1> ^nr 1 ^kind apple) (<t2> ^nr 2 ^kind pear) (<t3> ^nr 3 ^kind apple)}";
    let rules = [
        who,
        "sp {ask (state <s> ^thing.kind <k> ^smem.command <c> -^fruit) --> (<c> ^query.kind <k>)}",
        "sp {p-next (state <s> ^thing <t> ^smem.result.retrieved <f> -^fruit) (<f> ^grower <g>) --> (<s> ^operator <o> +) (<o> ^name next ^grower <g>)}",
        "sp {a-next (state <s> ^operator <o>) (<o> ^name next ^grower <g>) --> (<s> ^fruit <g>)}",
        "sp {ask2 (state <s> ^fruit <g> ^smem.command <c>) --> (<c> ^retrieve <g>)}",
        "excise answer",
        "sp {answer2 (state <s> ^thing <t> ^smem.result.retrieved.country <c>) --> (<t> ^answer <c>)}",
    ];
    let (ans, subs, chunks) = run(true, &rules);
    assert_eq!(ans, ["france", "spain", "france"], "{chunks}");
    assert!(!chunks.contains('@'), "{chunks}");
    assert_eq!(chunks.matches("sp {").count(), 2, "{chunks}");
    assert!(subs < 8);
}

/// The recall two substates down: the test passes through the chunk of the lower one.
#[test]
fn through_two_levels() {
    let rules = [
        LINKED,
        "excise answer",
        "excise no-answer",
        "excise elaborate",
        "sp {name (state <s> ^superstate.operator <o>) (<o> ^name { <n> << work ask >> } ^thing <t>) --> (<s> ^name <n> ^thing <t>)}",
        "sp {p-ask (state <s> ^name work ^thing <t>) (<t> -^found) --> (<s> ^operator <o> +) (<o> ^name ask ^thing <t>)}",
        "sp {ask (state <s> ^name ask ^thing.object <x> ^smem.command <c>) --> (<c> ^retrieve <x>)}",
        "sp {found (state <s> ^name ask ^thing <t> ^smem.result.retrieved.color <c>) --> (<t> ^found <c>)}",
        "sp {answer2 (state <s> ^name work ^thing <t>) (<t> ^found <c>) --> (<t> ^answer <c>)}",
    ];
    let (ans, _, chunks) = run(true, &rules);
    assert_eq!(ans, ["red", "green", "red"], "{chunks}");
    // (a chunk for each of the two states, over each of the two memories)
    assert_eq!(chunks.matches("@ ").count(), 4, "{chunks}");
    // the same with the recall's result kept in the middle state
    let mut r = rules.to_vec();
    r[7] = "sp {found (state <s> ^name ask ^superstate <ss> ^smem.result.retrieved.color <c>) --> (<ss> ^found <c>)}";
    r[8] = "sp {answer2 (state <s> ^name work ^thing <t> ^found <c>) --> (<t> ^answer <c>)}";
    let (ans, _, chunks) = run(true, &r);
    assert_eq!(ans, ["red", "green", "red"], "{chunks}");
    assert_eq!(chunks.matches("@ ").count(), 4, "{chunks}");
}

/// A walk over a map in semantic memory: the chunks take the place of its recalls.
#[test]
fn walk() {
    let go = |learn: &str| {
        let a = Agent::new();
        for c in ["chunk add-ltm-links on", concat!("source ", env!("CARGO_MANIFEST_DIR"), "/../../tools/smemcue/waypoints.soar")] {
            a.execute(c).unwrap();
        }
        a.execute(&format!("chunk {learn}")).unwrap();
        let (p, r) = a.execute("run 1000").unwrap();
        let t = p + &r + &a.take_prints().concat();
        (t.lines().filter_map(|l| l.trim().strip_prefix("AT ")).collect::<Vec<_>>().join(" "), t.matches("RECALL").count(), t.contains("DONE"))
    };
    let (path, n, done) = go("never");
    assert!(done, "{path}");
    assert_eq!((path.split(' ').count(), n), (23, 125));
    assert_eq!(go("always"), (path, 21, true));
}

/// Counting through memories linked one to the next (as arithmetic-smem's digits): each chunk tests all the
/// memories before it, and looks at each as soon as it has a candidate, not at all their combinations.
#[test]
fn memories_tested_early() {
    let a = Agent::new();
    let out = |c: &str| {
        let (p, r) = a.execute(c).unwrap_or_else(|e| panic!("{c}: {e:?}"));
        p + &r
    };
    let facts: String = (0..12).map(|i| if i < 11 { format!("(<n{i}> ^digit {i} ^then <n{}>)", i + 1) } else { "(<n11> ^digit 11 ^then nil)".into() }).collect();
    for c in [
        "smem --set learning on",
        "chunk always",
        &format!("smem --add {{ {facts} }}"),
        "sp {init (state <s> ^superstate nil ^smem.command <c>) --> (<s> ^digits <d>) (<c> ^query.digit 0)}",
        "sp {first (state <s> ^superstate nil ^digits <d> ^smem.result.retrieved <r>) --> (<d> ^digit <r>)}",
        "sp {p-count (state <s> ^superstate nil ^digits <d>) (<d> ^digit.digit 0 -^all) --> (<s> ^operator <o> +) (<o> ^name count)}",
        "sp {current (state <s> ^superstate <ss> -^at) (<ss> ^operator.name count ^digits.digit <r>) (<r> ^digit 0) --> (<s> ^operator.start <r>)}",
        "sp {a-current (state <s> ^operator.start <r>) --> (<s> ^at <r>)}",
        "sp {p-next (state <s> ^at <r>) -(<r> ^then nil) --> (<s> ^operator <o> +) (<o> ^name next ^of <r>)}",
        "sp {ask (state <s> ^operator <o> ^smem.command <c>) (<o> ^name next ^of.then <n>) --> (<c> ^retrieve <n>)}",
        "sp {found (state <s> ^operator <o> ^at <r> ^superstate.digits <d> ^smem <m>) (<o> ^name next ^of <r>) (<m> ^command <c> ^result.retrieved <x>) (<c> ^retrieve <n>) (<r> ^then <n>) --> (<s> ^at <r> - ^at <x>) (<d> ^digit <x>) (<c> ^retrieve <n> -)}",
        "sp {all (state <s> ^at.then nil ^superstate.digits <d>) --> (<d> ^all yes)}",
        "run 21",
    ] {
        out(c);
    }
    let chunks = out("print --chunks -f");
    assert!(chunks.matches(" @ ").count() >= 9, "{chunks}");
    // (the partial matches of the longest chunk, without it 12 times more for each digit)
    let last = chunks.split("sp {").find(|c| c.starts_with("chunk*found")).unwrap().split_whitespace().next().unwrap().to_string();
    let m = out(&format!("matches {last}"));
    let most = m.lines().filter_map(|l| l.split_whitespace().next()?.parse::<u64>().ok()).max().unwrap();
    assert!((2..=12).contains(&most), "{m}");
    out("run 15");
    let w = out("print --depth 3 s1");
    assert!(w.contains("^all yes") && w.contains("^digit 11"), "{w}");
}
