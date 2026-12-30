//! Right-hand-side functions that make text get an identifier by its name, as in Soar 9.6.6
//! (whose values these are); `concat` gave `#ID12`.
use soar_core::embed::Agent;

#[test]
fn identifiers_by_name() {
    let a = Agent::new();
    for r in [
        "sp {a (state <s> ^superstate nil) --> (<s> ^x <d>) (<d> ^h (concat |U| <d>))}",
        "sp {b (state <s> ^x <d>) --> (<s> ^y (concat |V| <s>) ^cc (concat (concat a <d>) |b c| 3 4.5))}",
        "sp {c (state <s> ^x <d>) --> (<s> ^m (make-constant-symbol |M| <d>))}",
        "sp {d (state <s> ^x <d>) --> (<s> ^str (string <d>) ^len (strlen <d>))}",
    ] {
        a.execute(r).unwrap();
    }
    a.execute("run 1").unwrap();
    let (o, r) = a.execute("print --depth 2 s1").unwrap();
    let t = o + &r;
    for w in ["^h UD1", "^y VS1", "^cc |aD1b c34.500000|", "^m MD11", "^str |D1|", "^len 2"] {
        assert!(t.split_whitespace().collect::<Vec<_>>().join(" ").contains(w), "{} not in {}", w, t);
    }
}
