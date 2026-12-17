// dbg_cmd FILE CMD...: source FILE, then run each command and print what it gives.
fn main() {
    let mut it = std::env::args().skip(1);
    let f = it.next().unwrap();
    let p = std::path::Path::new(&f);
    std::env::set_current_dir(p.parent().unwrap()).unwrap();
    let a = soar_core::embed::Agent::new();
    let _ = a.execute(&format!("source {}", p.file_name().unwrap().to_string_lossy()));
    let _ = a.take_prints();
    for c in it {
        let r = a.execute(&c);
        let pr = a.take_prints().join("");
        match r {
            Ok(x) => println!("== {}\n{}{}{}", c, x.0, x.1, pr),
            Err(e) => println!("== {} ERR {}\n{}", c, e, pr),
        }
    }
}
