//! `epmem --set append memory`: init-soar keeps the episodes of a memory database.
#![cfg(feature = "epmem")]

use soar_core::embed::Agent;

/// What an agent finds in its second life of what it saw in the first, and the number of the
/// newest episode then.
fn second_life(append: &str) -> (String, u64) {
    let a = Agent::new();
    for c in [
        "epmem --set learning on",
        "epmem --set trigger dc",
        &format!("epmem --set append {append}"),
        "sp {first (state <s> ^superstate nil ^epmem.present-id < 4 -^late) --> (<s> ^seen red)}",
        "sp {o (state <s> ^superstate nil) --> (<s> ^operator <o> + =) (<o> ^name wait)}",
        "sp {next (state <s> ^superstate nil ^operator.name wait) --> (<s> ^x (rand-int 1000000))}",
    ] {
        a.execute(c).unwrap();
    }
    a.execute("run 6").unwrap();
    a.execute("init-soar").unwrap();
    a.execute("excise first").unwrap();
    a.execute("sp {ask (state <s> ^superstate nil ^epmem.command <c>) --> (<c> ^query.seen red)}").unwrap();
    a.execute("run 3").unwrap();
    let (p, r) = a.execute("print e1 --depth 3").unwrap();
    let (q, t) = a.execute("epmem --stats time").unwrap();
    (format!("{p}{r}"), format!("{q}{t}").trim().parse().unwrap())
}

#[test]
fn episodes_are_kept_only_on_request() {
    let (found, time) = second_life("memory");
    assert!(found.contains("^success") && time >= 8, "{found} {time}");
    // (as in Soar 9.6.6, which takes no notice of `append on` without a file)
    for append in ["off", "on"] {
        let (found, time) = second_life(append);
        assert!(found.contains("^failure") && time < 6, "{append}: {found} {time}");
    }
}
