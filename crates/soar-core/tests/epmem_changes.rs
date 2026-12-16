//! Experimental episodic-memory additions on the `epmem-action-models` branch:
//! `^changes update|only` on `^next`/`^previous` (with `^changes-root`, `^changes-exclude`) and
//! `epmem --set retrieval on` (answering commands while storage is off).
#![cfg(feature = "epmem")]

use soar_core::embed::Agent;

/// The world, one operator per decision. Decision k applies `tick ^step k`:
///  step 3: A moves from B to C (`^on` and `^status` change);
///  step 5: object D is created;
///  step 7: object B is removed.
/// Every step also changes the top state's `^step`, the world's `^clock` and the operator.
const WORLD: &[&str] = &[
    "epmem --set learning on",
    "epmem --set trigger dc",
    "sp {init (state <s> ^superstate nil -^step) --> (<s> ^operator <o> + >) (<o> ^name init)}",
    "sp {apply-init (state <s> ^operator.name init) --> (<s> ^step 1 ^name top ^world <w>) (<w> ^name world ^clock 1 ^obj <a> <b> <c>) (<a> ^name a ^on <b> ^status at-b) (<b> ^name b) (<c> ^name c)}",
    "sp {propose (state <s> ^superstate nil ^step <n>) --> (<s> ^operator <o> + =) (<o> ^name tick ^step <n>)}",
    "sp {apply (state <s> ^operator <o> ^step <n> ^world <w>) (<o> ^name tick ^step <n>) (<w> ^clock <k>) --> (<s> ^step <n> - (+ <n> 1)) (<w> ^clock <k> - (+ <k> 1))}",
    "sp {move (state <s> ^operator <o> ^world <w>) (<o> ^name tick ^step 3) (<w> ^obj <a> <b> <c>) (<a> ^name a ^on <b> ^status at-b) (<c> ^name c) --> (<a> ^on <b> - <c> ^status at-b - at-c)}",
    "sp {create (state <s> ^operator <o> ^world <w>) (<o> ^name tick ^step 5) --> (<w> ^obj <d>) (<d> ^name d)}",
    "sp {remove (state <s> ^operator <o> ^world <w>) (<o> ^name tick ^step 7) (<w> ^obj <b>) (<b> ^name b) --> (<w> ^obj <b> -)}",
    // reports, at the step after a result arrives
    "sp {report-changed (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes.changed <x>) (<x> ^id.name <i> ^attribute <a> ^old <o> ^new <v>) (<x> ^attribute { <> on <> obj }) --> (write (crlf) |CHANGED | <i> | | <a> | | <o> | | <v> (crlf))}",
    "sp {report-changed-ids (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes.changed <x>) (<x> ^id.name <i> ^attribute on ^old.name <o> ^new.name <v>) --> (write (crlf) |CHANGED-NAMES | <i> | on | <o> | | <v> (crlf))}",
    "sp {report-added (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes.added <x>) (<x> ^id.name <i> ^attribute { <a> <> on <> obj } ^value <v>) --> (write (crlf) |ADDED | <i> | | <a> | | <v> (crlf))}",
    "sp {report-added-id (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes.added <x>) (<x> ^id.name <i> ^attribute <a> ^value.name <v>) --> (write (crlf) |ADDED | <i> | | <a> | | <v> (crlf))}",
    "sp {report-removed (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes.removed <x>) (<x> ^id.name <i> ^attribute { <a> <> on <> obj } ^value <v>) --> (write (crlf) |REMOVED | <i> | | <a> | | <v> (crlf))}",
    "sp {report-removed-id (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes.removed <x>) (<x> ^id.name <i> ^attribute <a> ^value.name <v>) --> (write (crlf) |REMOVED | <i> | | <a> | | <v> (crlf))}",
    "sp {report-failure (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.failure <f>) --> (write (crlf) |FAILURE | <f> (crlf))}",
    "sp {report-range (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.changes <c>) (<c> ^from-episode <f> ^to-episode <t>) --> (write (crlf) |RANGE | (- <t> <f>) (crlf))}",
    "sp {report-a (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result.retrieved.world.obj <o>) (<o> ^name a ^on.name <v>) --> (write (crlf) |A-ON | <v> (crlf))}",
    "sp {report-same-a (state <s> ^superstate nil ^report-step <n> ^step <n> ^epmem.result <r>) (<r> ^retrieved.world.obj <o> ^changes.changed <x>) (<o> ^name a) (<x> ^id <o>) --> (write (crlf) |SAME-A| (crlf))}",
    "sp {stop (state <s> ^superstate nil ^step 16) --> (halt)}",
];

/// The command at step `k` of `cmds` (each `(step, rhs for <c>)`; the previous command's
/// elements are removed), reports at `report` step. Returns the sorted report lines.
fn run(cmds: &[(u32, &str)], report: u32, extra: &[&str]) -> Vec<String> {
    run_world(WORLD, cmds, report, extra)
}

fn run_world(world: &[&str], cmds: &[(u32, &str)], report: u32, extra: &[&str]) -> Vec<String> {
    let a = Agent::new();
    let mut rules: Vec<String> = world.iter().map(|s| s.to_string()).collect();
    for (i, (k, rhs)) in cmds.iter().enumerate() {
        // remove whichever earlier command elements exist, then add the new ones
        rules.push(format!(
            "sp {{cmd-{i} (state <s> ^operator <o> ^epmem.command <c>) (<o> ^name tick ^step {k}) --> {rhs}}}"
        ));
        if i > 0 {
            for (attr, var) in [("query", "q"), ("neg-query", "q"), ("next", "x"), ("previous", "x"), ("changes", "m"), ("changes-root", "r"), ("changes-exclude", "e")] {
                rules.push(format!(
                    "sp {{cmd-{i}-clear-{attr} (state <s> ^operator <o> ^epmem.command <c>) (<o> ^name tick ^step {k}) (<c> ^{attr} <{var}>) --> (<c> ^{attr} <{var}> -)}}"
                ));
            }
        }
    }
    rules.push(format!("sp {{report-at (state <s> ^superstate nil ^name top) --> (<s> ^report-step {report})}}"));
    for r in extra {
        rules.push(r.to_string());
    }
    for r in &rules {
        let (p, res) = a.execute(r).expect(r);
        assert!(!p.contains("rror") && !res.contains("rror"), "{r}: {p}{res}");
    }
    let (p, r) = a.execute("run 30").unwrap();
    let mut out = format!("{p}{r}");
    for t in a.take_prints() {
        out.push_str(&t);
    }
    let mut v: Vec<String> = out
        .lines()
        .map(|l| l.trim())
        .filter(|l| ["CHANGED", "ADDED", "REMOVED", "FAILURE", "RANGE", "A-ON", "SAME-A", "RETRIEVED"].iter().any(|k| l.starts_with(k)))
        .map(|l| l.to_string())
        .collect();
    v.sort();
    v
}

/// The episode just before A moved (the newest one with A at B).
const QUERY_BEFORE_MOVE: &str = "(<c> ^query <q>) (<q> ^world <w>) (<w> ^obj <x>) (<x> ^name a ^status at-b)";
/// The episode just before D was created (the newest one without D: A at C, B present).
const QUERY_BEFORE_CREATE: &str = "(<c> ^query <q> ^neg-query <n>) (<q> ^world <w>) (<w> ^obj <x> <y>) (<x> ^name a ^status at-c) (<y> ^name b) (<n> ^world.obj.name d)";
/// The episode just before B was removed (the newest one with B).
const QUERY_BEFORE_REMOVE: &str = "(<c> ^query <q>) (<q> ^world <w>) (<w> ^obj <y>) (<y> ^name b)";

fn lines(xs: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = xs.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

// 6: one step forward, update mode, scoped to the world: the move and the clock, as ^changed;
// the same identifier for A before and after (SAME-A: once per change to A); the structure now
// shows A on C.
#[test]
fn changes_one_step_update() {
    let got = run(&[(10, QUERY_BEFORE_MOVE), (12, "(<c> ^next <x> ^changes update) (<x> ^n 1)")], 14, &[
        // the root is the retrieved world: given by a rule that reads it from the result
        "sp {root (state <s> ^operator <o> ^epmem <e>) (<o> ^name tick ^step 12) (<e> ^command <c> ^result.retrieved.world <r>) --> (<c> ^changes-root <r>)}",
    ]);
    // (the rhs above names <r> unbound, so the root comes from the separate rule)
    assert_eq!(
        got,
        lines(&[
            "A-ON c",
            "CHANGED a status at-b at-c",
            "CHANGED world clock 3 4",
            "CHANGED-NAMES a on b c",
            "RANGE 1",
            "SAME-A",
            "SAME-A",
        ]),
        "{got:?}"
    );
}

// 7: only mode: the same changes, the structure is not changed (A still on B).
#[test]
fn changes_one_step_only() {
    let got = run(&[(10, QUERY_BEFORE_MOVE), (12, "(<c> ^next <x> ^changes only) (<x> ^n 1)")], 14, &[
        "sp {root (state <s> ^operator <o> ^epmem <e>) (<o> ^name tick ^step 12) (<e> ^command <c> ^result.retrieved.world <r>) --> (<c> ^changes-root <r>)}",
    ]);
    assert_eq!(
        got,
        lines(&["A-ON b", "CHANGED a status at-b at-c", "CHANGED world clock 3 4", "CHANGED-NAMES a on b c", "RANGE 1", "SAME-A", "SAME-A"]),
        "{got:?}"
    );
}

// 8: previous after next (update): the move undone.
#[test]
fn changes_previous() {
    let got = run(
        &[
            (9, QUERY_BEFORE_MOVE),
            (11, "(<c> ^next <x> ^changes update) (<x> ^n 1)"),
            (13, "(<c> ^previous <x> ^changes update ^changes-exclude clock step operator |operator*|) (<x> ^n 2)"),
        ],
        15,
        &[],
    );
    assert_eq!(got, lines(&["A-ON b", "CHANGED a status at-c at-b", "CHANGED-NAMES a on c b", "RANGE -1", "SAME-A", "SAME-A"]), "{got:?}");
}

// 9: an object created (update mode: the new object is installed with a new identifier) and
// one removed (only mode, so the removed object keeps its name in the structure).
#[test]
fn changes_created_and_removed_objects() {
    let excl = "^changes-exclude clock step operator |operator*|";
    let got = run(&[(10, QUERY_BEFORE_CREATE), (12, &format!("(<c> ^next <x> ^changes update {excl}) (<x> ^n 1)"))], 14, &[]);
    assert_eq!(got, lines(&["A-ON c", "ADDED d name d", "ADDED world obj d", "RANGE 1"]), "{got:?}");
    let got = run(&[(10, QUERY_BEFORE_REMOVE), (12, &format!("(<c> ^next <x> ^changes only {excl}) (<x> ^n 1)"))], 14, &[]);
    assert_eq!(got, lines(&["A-ON c", "RANGE 1", "REMOVED b name b", "REMOVED world obj b"]), "{got:?}");
}

// 10: without root or exclusions, the top state's ^step and the operator change too; excluding
// them leaves the world's changes; excluding clock as well leaves the move.
#[test]
fn changes_scope_and_exclusions() {
    let all = run(&[(10, QUERY_BEFORE_MOVE), (12, "(<c> ^next <x> ^changes only) (<x> ^n 1)")], 14, &[]);
    assert!(all.contains(&"CHANGED top step 3 4".to_string()), "{all:?}");
    let got = run(&[(10, QUERY_BEFORE_MOVE), (12, "(<c> ^next <x> ^changes only ^changes-exclude clock step operator |operator*|) (<x> ^n 1)")], 14, &[]);
    assert_eq!(got, lines(&["A-ON b", "CHANGED a status at-b at-c", "CHANGED-NAMES a on b c", "RANGE 1", "SAME-A", "SAME-A"]), "{got:?}");
}

// 12: ^changes with no earlier reconstruction fails and changes nothing.
#[test]
fn changes_without_prior_retrieval() {
    let got = run(&[(10, "(<c> ^next <x> ^changes update) (<x> ^n 1)")], 12, &[]);
    assert_eq!(got, lines(&["FAILURE no-prior-retrieval"]), "{got:?}");
}

/// `retrieval on`: a query is answered while storage is off; with the default it is not.
fn query_with_storage_off(retrieval_on: bool) -> Vec<String> {
    let a = Agent::new();
    for r in &WORLD[..9] {
        a.execute(r).unwrap();
    }
    a.execute("sp {q (state <s> ^operator <o> ^epmem.command <c>) (<o> ^name tick ^step 10) --> (<c> ^query <q>) (<q> ^world.obj.status at-b)}").unwrap();
    a.execute("sp {r (state <s> ^superstate nil ^epmem.result.retrieved.world.obj <o>) (<o> ^name a ^status <x>) --> (write (crlf) |RETRIEVED | <x> (crlf))}").unwrap();
    a.execute("sp {stop (state <s> ^superstate nil ^step 13) --> (halt)}").unwrap();
    a.execute("run 6").unwrap();
    a.execute("epmem --set learning off").unwrap();
    if retrieval_on {
        a.execute("epmem --set retrieval on").unwrap();
    }
    let (p, r) = a.execute("run 20").unwrap();
    let mut out = format!("{p}{r}");
    for t in a.take_prints() {
        out.push_str(&t);
    }
    out.lines().map(|l| l.trim()).filter(|l| l.starts_with("RETRIEVED")).map(|l| l.to_string()).collect()
}

#[test]
fn retrieval_with_storage_off() {
    assert_eq!(query_with_storage_off(false), Vec::<String>::new());
    assert_eq!(query_with_storage_off(true), vec!["RETRIEVED at-b".to_string()]);
}

/// A durative action: at step 3 a command object (`move`) appears with `^status running` and A
/// starts moving (start to first); at step 4 A reaches second; at step 5 A reaches end and the command is
/// complete. The report rules are the first world's.
fn durative_world() -> Vec<&'static str> {
    let mut w: Vec<&'static str> = vec![
        "epmem --set learning on",
        "epmem --set trigger dc",
        "sp {init (state <s> ^superstate nil -^step) --> (<s> ^operator <o> + >) (<o> ^name init)}",
        "sp {apply-init (state <s> ^operator.name init) --> (<s> ^step 1 ^name top ^world <w>) (<w> ^name world ^clock 1 ^obj <a>) (<a> ^name a ^pos start)}",
        "sp {propose (state <s> ^superstate nil ^step <n>) --> (<s> ^operator <o> + =) (<o> ^name tick ^step <n>)}",
        "sp {apply (state <s> ^operator <o> ^step <n> ^world <w>) (<o> ^name tick ^step <n>) (<w> ^clock <k>) --> (<s> ^step <n> - (+ <n> 1)) (<w> ^clock <k> - (+ <k> 1))}",
        "sp {start (state <s> ^operator <o> ^world <w>) (<o> ^name tick ^step 3) (<w> ^obj <a>) (<a> ^name a ^pos start) --> (<w> ^obj <c>) (<c> ^name move ^status running) (<a> ^pos start - first)}",
        "sp {go (state <s> ^operator <o> ^world <w>) (<o> ^name tick ^step 4) (<w> ^obj <a>) (<a> ^name a ^pos first) --> (<a> ^pos first - second)}",
        "sp {finish (state <s> ^operator <o> ^world <w>) (<o> ^name tick ^step 5) (<w> ^obj <a> <c>) (<a> ^name a ^pos second) (<c> ^name move ^status running) --> (<a> ^pos second - end) (<c> ^status running - complete)}",
    ];
    w.extend_from_slice(&WORLD[9..]);
    w
}

const QUERY_BEFORE_START: &str = "(<c> ^query <q>) (<q> ^world <w>) (<w> ^obj <x>) (<x> ^name a ^pos start)";
const ROOT_WORLD: &str = "sp {root (state <s> ^operator <o> ^epmem <e>) (<o> ^name tick ^step 12) (<e> ^command <c> ^result.retrieved.world <r>) --> (<c> ^changes-root <r>)}";

// 11: ^until the command is complete: the net changes over the three steps (A from start to
// end, the command object with its final status; the intermediate first, second and running are not
// reported); with ^max-steps 2 it is not found and nothing changes.
#[test]
fn changes_until() {
    let w = durative_world();
    let got = run_world(&w, &[(10, QUERY_BEFORE_START), (12, "(<c> ^next <x> ^changes update ^until <u> ^changes-exclude clock) (<x> ^n 1) (<u> ^world.obj.status complete)")], 14, &[ROOT_WORLD]);
    assert_eq!(
        got,
        lines(&["ADDED move name move", "ADDED move status complete", "ADDED world obj move", "CHANGED a pos start end", "RANGE 3", "SAME-A"]),
        "{got:?}"
    );
    let got = run_world(&w, &[(10, QUERY_BEFORE_START), (12, "(<c> ^next <x> ^changes update ^until <u> ^max-steps 2) (<x> ^n 1) (<u> ^world.obj.status complete)")], 14, &[ROOT_WORLD]);
    assert_eq!(got, lines(&["FAILURE until-not-found"]), "{got:?}");
}
