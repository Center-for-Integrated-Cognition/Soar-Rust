//! Input changed or removed before the next input phase (THOR-Soar bug 1, Soar-Rust 0.0.4).
use soar_core::embed::{Agent, Val};

fn il(a: &Agent) -> String {
    { let (o, r) = a.execute("print i2").unwrap(); o + &r }
}

#[test]
fn update_and_destroy_before_input_phase() {
    let a = Agent::new();
    let w = a.add(a.input_link(), "v", Val::Str("1".into()));
    a.remove(w); // Update = remove + add
    a.add(a.input_link(), "v", Val::Str("2".into()));
    let d = a.add(a.input_link(), "gone", Val::Str("x".into()));
    a.remove(d);
    a.execute("run 1").unwrap();
    assert_eq!(il(&a).trim(), "(I2 ^v |2|)");
}

#[test]
fn two_updates_of_existing_element() {
    let a = Agent::new();
    let w = a.add(a.input_link(), "v", Val::Str("1".into()));
    a.execute("run 1").unwrap();
    a.remove(w);
    let w2 = a.add(a.input_link(), "v", Val::Str("2".into()));
    a.remove(w2);
    a.add(a.input_link(), "v", Val::Str("3".into()));
    a.execute("run 1").unwrap();
    assert_eq!(il(&a).trim(), "(I2 ^v |3|)");
}
