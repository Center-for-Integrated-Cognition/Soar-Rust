//! Experimental `^mapping true` on an episodic-memory query: the cue's identifiers mapped onto
//! the retrieved episode, for partial matches too, with `^ambiguous true` when another
//! assignment is as good (branch `epmem-action-models`).
#![cfg(feature = "epmem")]

use soar_core::embed::Agent;

/// The stored world: A (red) on B (blue), and C (red). The cue (the right-hand side for
/// `<q>`, built at step 4) is queried; each mapped cue object is reported by its colour in the
/// cue and the name of the object it maps to.
fn run(cue: &str, mapping: bool) -> Vec<String> {
    run_with(cue, mapping, &[])
}

fn run_with(cue: &str, mapping: bool, pre: &[&str]) -> Vec<String> {
    let a = Agent::new();
    for c in pre {
        a.execute(c).unwrap();
    }
    let m = if mapping { " ^mapping true" } else { "" };
    let rules = [
        "epmem --set learning on".to_string(),
        "epmem --set trigger dc".to_string(),
        "sp {init (state <s> ^superstate nil -^step) --> (<s> ^operator <o> + >) (<o> ^name init)}".to_string(),
        "sp {apply-init (state <s> ^operator.name init) --> (<s> ^step 1 ^world <w>) (<w> ^obj <a> <b> <c>) (<a> ^name a ^color red ^on <b>) (<b> ^name b ^color blue) (<c> ^name c ^color red)}".to_string(),
        "sp {propose (state <s> ^superstate nil ^step <n>) --> (<s> ^operator <o> + =) (<o> ^name tick ^step <n>)}".to_string(),
        "sp {apply (state <s> ^operator <o> ^step <n>) (<o> ^name tick ^step <n>) --> (<s> ^step <n> - (+ <n> 1))}".to_string(),
        format!("sp {{query (state <s> ^operator <o> ^epmem.command <c>) (<o> ^name tick ^step 4) --> (<c> ^query <q>{m}) (<q> ^world <w>) {cue}}}"),
        "sp {report (state <s> ^step 6 ^epmem.command.query.world.obj <x> ^epmem.result.mapping.node <n>) (<x> ^color <k>) (<n> ^cue <x> ^retrieved.name <r>) --> (write (crlf) |MAP | <k> | | <r>)}".to_string(),
        "sp {report-ambiguous (state <s> ^step 6 ^epmem.result.mapping.ambiguous true) --> (write (crlf) |AMBIGUOUS|)}".to_string(),
        "sp {report-count (state <s> ^step 6 ^epmem.result.mapping.match-count <k>) --> (write (crlf) |COUNT | <k>)}".to_string(),
        "sp {report-incomplete (state <s> ^step 6 ^epmem.result.mapping.complete false) --> (write (crlf) |INCOMPLETE|)}".to_string(),
        "sp {report-gm (state <s> ^step 6 ^epmem.result.graph-match <g>) --> (write (crlf) |GM | <g>)}".to_string(),
        "sp {stop (state <s> ^superstate nil ^step 8) --> (halt)}".to_string(),
    ];
    for r in &rules {
        let (p, res) = a.execute(r).expect(r);
        assert!(!p.contains("rror") && !res.contains("rror"), "{r}: {p}{res}");
    }
    let (p, r) = a.execute("run 20").unwrap();
    let mut out = format!("{p}{r}");
    for t in a.take_prints() {
        out.push_str(&t);
    }
    let mut v: Vec<String> = out
        .lines()
        .map(|l| l.trim())
        .filter(|l| ["MAP", "AMBIGUOUS", "COUNT", "INCOMPLETE", "GM"].iter().any(|k| l.starts_with(k)))
        .map(|l| l.to_string())
        .collect();
    v.sort();
    v
}

fn lines(xs: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = xs.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

const FULL: &str = "(<w> ^obj <x> <y>) (<x> ^color red ^on <y>) (<y> ^color blue)";
const PARTIAL: &str = "(<w> ^obj <x> <y>) (<x> ^color red ^on <y> ^near <z>) (<y> ^color blue) (<z> ^color yellow)";
const AMBIGUOUS: &str = "(<w> ^obj <x>) (<x> ^color red)";

#[test]
fn full_match() {
    // graph match succeeds: its mapping, with the count added; one way only (C is not on B)
    assert_eq!(run(FULL, true), lines(&["COUNT 6", "GM 1", "MAP blue b", "MAP red a"]));
}

#[test]
fn partial_match() {
    // ^near and the yellow object (reached only through ^near) match nothing: no entry for it
    assert_eq!(run(PARTIAL, true), lines(&["COUNT 6", "GM 0", "MAP blue b", "MAP red a"]));
}

#[test]
fn ambiguous_match() {
    // a red object: A or C equally
    let got = run(AMBIGUOUS, true);
    assert!(got.contains(&"AMBIGUOUS".to_string()), "{got:?}");
    assert!(got.contains(&"COUNT 3".to_string()), "{got:?}");
    assert_eq!(got.iter().filter(|l| l.starts_with("MAP red")).count(), 1, "{got:?}");
}

#[test]
fn without_mapping_unchanged() {
    // without ^mapping: Soar's result (graph match's mapping only for a full match)
    assert_eq!(run(FULL, false), lines(&["GM 1", "MAP blue b", "MAP red a"]));
    assert_eq!(run(PARTIAL, false), lines(&["GM 0"]));
}

#[test]
fn step_limit() {
    // within the default limit the search finishes; with a limit of one step it says it did not
    assert!(!run(AMBIGUOUS, true).contains(&"INCOMPLETE".to_string()));
    let got = run_with(FULL, true, &["epmem --set mapping-limit 1"]);
    assert!(got.contains(&"INCOMPLETE".to_string()), "{got:?}");
}
