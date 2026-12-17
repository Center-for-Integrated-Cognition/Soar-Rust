// timing of a join on the value field (rete_value_hash): cargo run --release --example vh_bench --features soar-rust -- FILE
fn main() {
    let f = std::env::args().nth(1).unwrap();
    let a = soar_core::embed::Agent::new();
    let t = std::time::Instant::now();
    println!("{:?}", a.execute(&format!("source {}", f)).map(|x| x.0.len()));
    a.execute("run 3").unwrap();
    println!("{:.2} s", t.elapsed().as_secs_f64());
    println!("{}", a.execute("print -d 1 s1").map(|x| x.0.matches("found").count()).unwrap_or(0));
}
