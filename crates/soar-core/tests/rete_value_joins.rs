//! `rete value-joins` (on by default since 0.0.8): joins on the value field through an index, with the
//! reorderer placing such a join where a variable-attribute condition would bind the variable.
//! The matches must be the same with it on and off.

use soar_core::embed::Agent;

fn found(on: bool) -> (usize, u64) {
    let a = Agent::new();
    // (on by default since 0.0.8; set either way here)
    let r = a.execute(if on { "rete value-joins on" } else { "rete value-joins off" }).unwrap();
    let r = format!("{}{}{}", r.0, r.1, a.take_prints().join(""));
    assert!(r.contains(if on { "value-joins is on" } else { "value-joins is off" }), "{:?}", r);
    let mut init = String::from("sp {init (state <s> ^superstate nil -^done) --> (<s> ^done true ^holder <h>)");
    for i in 0..40 {
        init.push_str(&format!(" (<s> ^item <o{i}>) (<o{i}> ^n {i}) (<h> ^rel <r{i}>) (<r{i}> ^argument1 <o{i}> ^k {i})"));
    }
    init.push('}');
    a.execute(&init).unwrap();
    a.execute("sp {join (state <s> ^item <o> ^holder <h>) (<h> ^<a> <r>) (<r> ^argument1 <o> ^k <k>) (<o> ^n <k>) --> (write |FOUND | <k> (crlf))}").unwrap();
    // (a rule loaded later and a retraction: the item goes, its match goes)
    a.execute("sp {drop (state <s> ^item <o> ^done true) (<o> ^n 7) --> (<s> ^item <o> -)}").unwrap();
    a.execute("sp {count (state <s> ^item <o> ^holder <h>) (<h> ^<a> <r>) (<r> ^argument1 <o>) --> (<s> ^seen <r>)}").unwrap();
    a.execute("run 3").unwrap();
    let out = a.take_prints().join("");
    let n = out.matches("FOUND ").count();
    let seen = a.execute("print -d 1 s1").map(|x| format!("{}{}{}", x.0, x.1, a.take_prints().join(""))).unwrap_or_default();
    let st = a.execute("rete").map(|x| format!("{}{}{}", x.0, x.1, a.take_prints().join(""))).unwrap();
    let used: u64 = st.rsplit("joined on a value ").next().unwrap().trim().parse().unwrap();
    (n * 1000 + seen.matches("^seen").count().max(seen.matches("seen ").count()), used)
}

#[test]
fn the_same_matches_on_and_off() {
    // (off first: the reorderer's setting is the process's)
    let (off, used_off) = found(false);
    let (on, used_on) = found(true);
    assert_eq!(used_off, 0);
    assert!(used_on >= 2, "no condition was joined through the value index");
    assert_eq!(off, on);
    assert!(off >= 40 * 1000, "{}", off);
}
