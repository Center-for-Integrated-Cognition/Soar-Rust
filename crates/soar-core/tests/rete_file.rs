//! `save rete-network` and `load rete-network`: an agent with the rules of a file does what
//! the agent that saved them does, and a file that is no good leaves an agent as it was.

use soar_core::embed::Agent;
use std::path::PathBuf;

struct File(PathBuf);

impl File {
    fn new(name: &str) -> File {
        File(std::env::temp_dir().join(format!("soar-rete-{}-{}", std::process::id(), name)))
    }
    fn bytes(&self) -> Vec<u8> {
        std::fs::read(&self.0).unwrap()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn run(a: &Agent, c: &str) -> String {
    let (p, r) = a.execute(c).unwrap_or_else(|e| panic!("{c}: {e:?}"));
    format!("{p}{r}")
}

fn save(a: &Agent, f: &File) {
    run(a, &format!("save rete-network -s {}", f.0.display()));
}

/// What is printed, or `Err` of it when the command fails.
fn load(a: &Agent, f: &File) -> Result<String, String> {
    let (p, r, failed) = a.execute_ok(&format!("load rete-network -l {}", f.0.display())).unwrap();
    let t = format!("{p}{r}");
    if failed { Err(t) } else { Ok(t) }
}

const RULES: [&str; 13] = [
    "sp {stop :interrupt (state <s> ^never <x>) --> (<s> ^x <x>)}",
    r#"sp {doc "a \"b\" c" (state <s> ^superstate nil ^io.input-link <il>) --> (<s> ^x 1 ^y 2.123456789 ^foo <f>) (<f> ^n |a b| ^n nil)}"#,
    "sp {tests (state <s> ^x <x> ^y { <y> <> <x> > 0 <=> 1.5 << 2.123456789 3 >> }) --> (<s> ^tests <y>)}",
    "sp {negs (state <s> ^x <x>) -(<s> ^y { <> <x> < 0 }) -{(<s> ^foo <f>) (<f> ^n <n> -^n nil)} --> (<s> ^negs yes)}",
    "sp {nested (state <s> ^foo <f>) -{(<f> ^n <n>) -{(<f> ^m <m>) (<s> ^x <m>)}} --> (<s> ^nested yes)}",
    "sp {join (state <s> ^x <x> ^foo <f>) (<g> ^{ <a> <> io } <x>) (<f> ^n nil) --> (<s> ^join <a>)}",
    "sp {propose (state <s> ^x <x> -^done t) --> (<s> ^operator <o> + = 0.25 ^operator <o> <) (<o> ^name go ^value (+ <x> 1 (strlen |abc|)))}",
    "sp {apply (state <s> ^operator <o>) (<o> ^name go ^value <v>) --> (<s> ^done t ^got <v> ^x 9 -) (write |went | <v> (crlf))}",
    "sp {template :template (state <s> ^operator <o> +) (<o> ^value <v>) --> (<s> ^operator <o> = 0.5)}",
    "sp {default :default (state <s> ^superstate nil) --> (<s> ^made-by default)}",
    "sp {inst :i-support (state <s> ^operator.name go) --> (<s> ^inst yes)}",
    "sp {accept (state <s> ^operator <o> + ^{ << superstate foo >> <a> } <v>) --> (<s> ^accept <a>)}",
    "sp {sub (state <s> ^superstate <ss> ^impasse no-change) (<ss> ^got <v>) --> (<s> ^sub <v>)}",
];

fn agent(rules: &[&str]) -> Agent {
    let a = Agent::new();
    run(&a, "trace 3");
    for r in rules {
        run(&a, r);
    }
    a
}

/// What an agent prints of its rules and of a run.
fn behaviour(a: &Agent) -> String {
    ["print -f -a", "stats --rete", "run 5", "print -d 3 s1", "print s2", "print --rl"].map(|c| run(a, c)).join("\n")
}

#[test]
fn a_loaded_agent_does_the_same() {
    let (f, g) = (File::new("same"), File::new("same2"));
    let a = agent(&RULES);
    save(&a, &f);
    // (an agent that already has rules and has run)
    let b = agent(&["sp {old (state <s> ^superstate nil) --> (<s> ^old t)}"]);
    run(&b, "run 2");
    load(&b, &f).unwrap();
    assert!(!run(&b, "print").contains("old"));
    save(&b, &g);
    assert!(f.bytes() == g.bytes(), "the second file differs from the first");
    let c = agent(&[]);
    load(&c, &g).unwrap();
    let (x, y) = (behaviour(&b), behaviour(&c));
    assert_eq!(x, y);
    for t in ["^got 5", "^tests 2.12", "^negs yes", "^sub 5", ":interrupt", ":template", ":default", ":i-support", "\"a \\\"b\\\" c\""] {
        assert!(x.contains(t), "no {t} in {x}");
    }
    // the same rules, whatever their order (inside a negation with a negation the network has
    // its positive conditions first, and a file has the order of the network)
    let sorted = |a: &Agent| {
        let mut v: Vec<String> = run(a, "print -f -a").split("\n\n").map(|s| s.trim().to_string()).collect();
        v.retain(|r| !r.starts_with("sp {ne"));
        v.sort();
        v
    };
    assert_eq!(sorted(&agent(&RULES)), sorted(&{
        let d = agent(&[]);
        load(&d, &f).unwrap();
        d
    }));
}

#[test]
fn a_loaded_rule_is_known_as_a_duplicate() {
    let f = File::new("dup");
    save(&agent(&RULES), &f);
    let b = agent(&[]);
    load(&b, &f).unwrap();
    for i in [3, 5, 7] {
        let again = RULES[i].replacen("sp {", "sp {again-", 1);
        let said = run(&b, &again);
        assert!(said.contains("duplicate"), "{said}");
    }
}

#[cfg(all(feature = "rl", feature = "chunking"))]
#[test]
fn learned_rules_and_values_are_kept() {
    let (f, g) = (File::new("learned"), File::new("learned2"));
    let a = agent(&[]);
    run(&a, "trace 0");
    run(&a, "chunk always");
    run(&a, &format!("source {}/../../tools/confidence/agents/grid.soar", env!("CARGO_MANIFEST_DIR")));
    run(&a, "run 400");
    run(&a, "init-soar");
    save(&a, &f);
    let b = agent(&[]);
    load(&b, &f).unwrap();
    save(&b, &g);
    assert!(f.bytes() == g.bytes(), "the second file differs from the first");
    let values = |a: &Agent| {
        let mut v: Vec<String> = run(a, "print --rl").lines().map(|l| l.to_string()).collect();
        v.sort();
        v
    };
    assert!(values(&a).len() > 3);
    assert_eq!(values(&a), values(&b));
}

#[test]
fn a_bad_file_leaves_the_agent_as_it_was() {
    let f = File::new("bad");
    save(&agent(&RULES), &f);
    let good = f.bytes();
    let b = agent(&["sp {old (state <s> ^superstate nil) --> (<s> ^old t)}"]);
    run(&b, "run 1");
    // (every start of the file; without all that only this kernel writes it is a Soar file)
    let soars = good.windows(14).position(|w| w == b"SoarRustRules1").unwrap();
    for n in (0..good.len()).step_by(7).filter(|n| *n != soars) {
        std::fs::write(&f.0, &good[..n]).unwrap();
        assert!(load(&b, &f).is_err(), "{n} bytes of {} were taken", good.len());
        assert!(run(&b, "print s1").contains("^old t"));
    }
    // (a changed byte is either found or makes other rules, and never a crash)
    let mut seed = 7u64;
    let n = std::env::var("RETE_FUZZ").map_or(100, |n| n.parse().unwrap());
    for _ in 0..n {
        let mut x = good.clone();
        for _ in 0..2 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let at = (seed >> 33) as usize % x.len();
            x[at] = (seed >> 20) as u8;
        }
        std::fs::write(&f.0, &x).unwrap();
        let c = Agent::new();
        if load(&c, &f).is_ok() {
            run(&c, "print -f -a");
            run(&c, "run 3");
        }
    }
}
