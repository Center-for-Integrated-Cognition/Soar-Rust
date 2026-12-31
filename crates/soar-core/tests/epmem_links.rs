//! Episodes keep which long-term memory an object stood for when another object takes its place
//! under the same attribute between two episodes. Soar 9.6.6 goes on recording the first link.
#![cfg(feature = "epmem")]

use soar_core::embed::Agent;

const SETUP: [&str; 9] = [
    "smem --set learning on",
    "smem --add {\n (@1 ^kind apple)\n (@2 ^kind pear)\n}",
    "epmem --set learning on",
    "epmem --set trigger dc",
    "epmem --set phase selection",
    "sp {propose (state <s> ^superstate nil ^step <n>) --> (<s> ^operator <o> + =) (<o> ^name step ^num <n>)}",
    "sp {step (state <s> ^operator <o> ^step <n>) (<o> ^name step ^num <n>) --> (<s> ^step <n> - (+ <n> 1))}",
    "sp {found (state <s> ^epmem.result.memory-id <m>) --> (write (crlf) |FOUND | <m> (crlf))}",
    "sp {score (state <s> ^epmem.result.match-score <m>) --> (write (crlf) |SCORE | <m> (crlf))}",
];

fn out(a: &Agent, c: &str) -> String {
    let (p, r) = a.execute(c).unwrap_or_else(|e| panic!("{c}: {e:?}"));
    p + &r + &a.take_prints().concat()
}

fn agent(rules: &[&str]) -> Agent {
    let a = Agent::new();
    for c in SETUP.iter().chain(rules) {
        out(&a, c);
    }
    a
}

/// What `^fruit` holds in each of the episodes 1 to `n`: a memory, `new` for an object that
/// stands for none, or `-`.
fn fruit(a: &Agent, n: usize) -> Vec<String> {
    (1..=n)
        .map(|t| {
            let e = out(a, &format!("epmem --print {t}"));
            match e.split("^fruit ").nth(1) {
                Some(x) if x.starts_with('@') => x.split(|c: char| c.is_whitespace() || c == ')').next().unwrap().to_string(),
                Some(_) => "new".into(),
                None => "-".into(),
            }
        })
        .collect()
}

const FIRST: &str = "sp {init (state <s> ^superstate nil) --> (<s> ^step 1 ^world <w>) (<w> ^fruit <f>) (link-stm-to-ltm <f> 1)}";
const SECOND: &str = "sp {change (state <s> ^operator.num 2 ^world <w>) (<w> ^fruit <f>) --> (<w> ^fruit <f> - ^fruit <g>) (link-stm-to-ltm <g> 2)}";

#[test]
fn another_memory_in_its_place() {
    let a = agent(&[FIRST, SECOND]);
    out(&a, "run 5");
    assert_eq!(fruit(&a, 5), ["@1", "@1", "@2", "@2", "@2"]);
}

#[test]
fn back_to_the_first_and_then_gone() {
    let a = agent(&[
        FIRST,
        SECOND,
        "sp {back (state <s> ^operator.num 4 ^world <w>) (<w> ^fruit <f>) --> (<w> ^fruit <f> - ^fruit <g>) (link-stm-to-ltm <g> 1)}",
        "sp {gone (state <s> ^operator.num 6 ^world <w>) (<w> ^fruit <f>) --> (<w> ^fruit <f> -)}",
    ]);
    out(&a, "run 8");
    assert_eq!(fruit(&a, 8), ["@1", "@1", "@2", "@2", "@1", "@1", "-", "-"]);
}

#[test]
fn between_a_memory_and_a_plain_object() {
    let a = agent(&[FIRST, "sp {change (state <s> ^operator.num 2 ^world <w>) (<w> ^fruit <f>) --> (<w> ^fruit <f> - ^fruit <g>) (<g> ^ripe yes)}"]);
    out(&a, "run 4");
    assert_eq!(fruit(&a, 4), ["@1", "@1", "new", "new"]);
    let a = agent(&["sp {init (state <s> ^superstate nil) --> (<s> ^step 1 ^world <w>) (<w> ^fruit <f>) (<f> ^ripe no)}", SECOND]);
    out(&a, "run 4");
    assert_eq!(fruit(&a, 4), ["new", "new", "@2", "@2"]);
}

/// A retrieval brings back the link, and a query finds the same episode as with no links at all.
#[test]
fn retrievals_and_queries() {
    let kind = "sp {kind (state <s> ^operator.num 4 ^world.fruit <f>) --> (<f> ^seen yes)}";
    let get = "sp {get (state <s> ^operator.num 6 ^epmem.command <c>) --> (<c> ^retrieve 3)}";
    let a = agent(&[FIRST, SECOND, get, "sp {is-second (state <s> ^epmem.result.retrieved.world.fruit @ 2) --> (write |SECOND|)}"]);
    assert!(out(&a, "run 9").contains("SECOND"));

    // (a fruit seen only in the episodes from 5 on; the linked object is there from episode 3)
    for ask in ["^query.world.fruit <x> ^before 5", "^query.world.fruit <x> ^neg-query.step 6", "^query <q> ^prohibit 6) (<q> ^step 1 ^world.fruit <x>", "^query.world.fruit.seen yes ^before 6"] {
        let ask = format!("sp {{ask (state <s> ^operator.num 6 ^epmem.command <c>) --> (<c> {ask})}}");
        let plain = agent(&[
            "sp {init (state <s> ^superstate nil) --> (<s> ^step 1 ^world <w>) (<w> ^fruit <f>)}",
            "sp {change (state <s> ^operator.num 2 ^world <w>) (<w> ^fruit <f>) --> (<w> ^fruit <f> - ^fruit <g>)}",
            kind,
            &ask,
        ]);
        let linked = agent(&[FIRST, SECOND, kind, &ask]);
        let pick = |t: String| t.lines().filter(|l| l.contains("FOUND") || l.contains("SCORE")).map(str::to_string).collect::<Vec<_>>();
        let (p, l) = (pick(out(&plain, "run 9")), pick(out(&linked, "run 9")));
        assert_eq!(p, l, "{ask}");
        assert_eq!(p.len(), 2, "{ask}: {p:?}");
    }
}

/// The links are the same after the store is written to a file and read back.
#[test]
fn kept_in_a_file() {
    let f = std::env::temp_dir().join(format!("epmem_links_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&f);
    let file = |append: &str| [format!("epmem --set path {}", f.display()), "epmem --set database file".into(), format!("epmem --set append {append}")];
    let a = Agent::new();
    for c in file("off") {
        out(&a, &c);
    }
    for c in SETUP.iter().chain(&[FIRST, SECOND]) {
        out(&a, c);
    }
    out(&a, "run 5");
    let first = fruit(&a, 5);
    out(&a, "epmem --close");
    drop(a);
    let b = Agent::new();
    out(&b, SETUP[1]);
    for c in file("on") {
        out(&b, &c);
    }
    out(&b, "epmem --init");
    assert_eq!(first, ["@1", "@1", "@2", "@2", "@2"]);
    assert_eq!(fruit(&b, 5), first);
    drop(b);
    let _ = std::fs::remove_file(&f);
}
