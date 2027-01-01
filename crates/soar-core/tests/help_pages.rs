//! `help` and `chunk ?` where Soar-Rust has more than Soar 9.6.6 (cli/help_rust.rs).
#![cfg(feature = "chunking")]
use soar_core::embed::Agent;

fn out(a: &Agent, c: &str) -> String {
    let (p, r) = a.execute(c).unwrap_or_else(|e| panic!("{c}: {e:?}"));
    p + &r + &a.take_prints().concat()
}

#[test]
fn own_commands_have_pages() {
    let a = Agent::new();
    let list = out(&a, "help");
    for c in ["levels", "rete", "snapshot"] {
        assert!(list.lines().any(|l| l == c), "{c} is not listed");
        let page = out(&a, &format!("help {c}"));
        assert!(page.contains("(Soar-Rust only)"), "{page}");
        assert_eq!(out(&a, &format!("{c} ?")), page);
    }
}

#[test]
fn differences_are_on_the_pages() {
    let a = Agent::new();
    for (c, what) in [("decide", "budget"), ("epmem", "^require"), ("rl", "corrected"), ("production", "--whole-file"), ("save", "rete-network"), ("load", "rete-network"), ("stats", "--memory")] {
        if (c == "epmem" && !cfg!(feature = "epmem")) || (["decide", "rl"].contains(&c) && !cfg!(feature = "rl")) {
            continue;
        }
        let page = out(&a, &format!("help {c}"));
        let (_, ours) = page.split_once("\nIn Soar-Rust\n").expect(c);
        assert!(ours.contains(what), "{c}");
    }
    let page = out(&a, "help chunk");
    assert!(!page.contains("* disabled") && !page.contains("not yet enabled"));
    // the old name of a command leads to the same page
    assert!(out(&a, "help learn").starts_with(&page));
}

#[test]
fn chunk_settings_list_uncertain_operators() {
    let a = Agent::new();
    for (v, shown) in [("on", "[ ON | off | confident ]"), ("off", "[ on | OFF | confident ]"), ("confident", "[ on | off | CONFIDENT ]")] {
        out(&a, &format!("chunk allow-uncertain-operators {v}"));
        assert!(out(&a, "chunk ?").contains(&format!("allow-uncertain-operators  {shown}")), "{v}");
    }
}
