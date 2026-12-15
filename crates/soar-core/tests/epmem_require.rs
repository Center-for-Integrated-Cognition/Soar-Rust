//! Experimental `^require` on an episodic-memory query: an episode is a candidate only if it
//! satisfies every cue element under the required node.
#![cfg(feature = "epmem")]

use soar_core::embed::Agent;

/// Two stored episodes: one with `^act.action close` and three matching `^extra` values (the
/// better partial match), one with `^act.action open` and one matching `^extra`. The cue asks
/// for `^act.action open ^extra 1 2 3`, with or without `^require` on the `^act` node.
fn retrieved(require: bool, cue_action: &str) -> String {
    let a = Agent::new();
    let require_wme = if require { " ^require <qa>" } else { "" };
    let rules = [
        "epmem --set learning on".to_string(),
        "epmem --set trigger dc".to_string(),
        "sp {init (state <s> ^superstate nil -^step) --> (<s> ^operator <o> + >) (<o> ^name init)}".to_string(),
        "sp {apply-init (state <s> ^operator.name init) --> (<s> ^step 1)}".to_string(),
        "sp {propose (state <s> ^superstate nil ^step <n>) --> (<s> ^operator <o> + =) (<o> ^name tick ^step <n>)}".to_string(),
        "sp {apply (state <s> ^operator <o> ^step <n>) (<o> ^name tick ^step <n>) --> (<s> ^step <n> - (+ <n> 1))}".to_string(),
        "sp {ep-close (state <s> ^superstate nil ^step 2) --> (<s> ^act <a> ^extra 1 2 3) (<a> ^action close)}".to_string(),
        "sp {ep-open (state <s> ^superstate nil ^step 4) --> (<s> ^act <a> ^extra 1) (<a> ^action open)}".to_string(),
        format!(
            "sp {{query (state <s> ^superstate nil ^step >= 6 ^epmem.command <c>) --> (<c> ^query <q>{require_wme}) (<q> ^act <qa> ^extra 1 2 3) (<qa> ^action {cue_action})}}"
        ),
        "sp {report (state <s> ^superstate nil ^step 7 ^epmem.result <r>) (<r> ^retrieved.act.action <x>) --> (write |RETRIEVED | <x>)}".to_string(),
        "sp {report-failure (state <s> ^superstate nil ^step 7 ^epmem.result.failure) --> (write |RETRIEVED failure|)}".to_string(),
        "sp {report-bad (state <s> ^superstate nil ^step 7 ^epmem.result.status bad-cmd) --> (write |RETRIEVED bad-cmd|)}".to_string(),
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
    out.lines()
        .find_map(|l| l.split("RETRIEVED ").nth(1).map(|x| x.trim().to_string()))
        .unwrap_or_else(|| panic!("no result in: {out}"))
}

#[test]
fn without_require_the_best_partial_match_wins() {
    assert_eq!(retrieved(false, "open"), "close");
}

#[test]
fn with_require_only_episodes_meeting_it_are_candidates() {
    assert_eq!(retrieved(true, "open"), "open");
}

#[test]
fn with_require_and_no_episode_meeting_it_the_query_fails() {
    assert_eq!(retrieved(true, "paint"), "failure");
}
