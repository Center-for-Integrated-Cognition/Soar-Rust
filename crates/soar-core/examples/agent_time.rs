// Loads a Soar file and runs it: prints seconds for load and run, and the stats lines, for
// comparing settings (e.g. SOAR_RETE_VALUE_HASH). agent_time FILE [DECISIONS]
use std::io::Write;
fn main() {
    let f = std::env::args().nth(1).unwrap();
    let n = std::env::args().nth(2).unwrap_or("5000".into());
    let p = std::path::Path::new(&f);
    if let Some(d) = p.parent() {
        if !d.as_os_str().is_empty() {
            std::env::set_current_dir(d).unwrap();
        }
    }
    let name = p.file_name().unwrap().to_string_lossy().to_string();
    let a = soar_core::embed::Agent::new();
    let t0 = std::time::Instant::now();
    let ok = a.execute(&format!("source {}", name)).is_ok();
    let load = t0.elapsed().as_secs_f64();
    let t1 = std::time::Instant::now();
    let _ = a.execute(&format!("run {}", n));
    let run = t1.elapsed().as_secs_f64();
    let _ = a.take_prints();
    let st = match a.execute("stats") { Ok(x) => format!("{}\n{}\n{}", x.0, x.1, a.take_prints().join("\n")), Err(e) => e };
    if std::env::var_os("AT_SHOW").is_some() { println!("{}", st); }
    let pick = |k: &str| -> String {
        st.lines().find(|l| l.contains(k)).map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default()
    };
    let out = std::io::stdout();
    let mut o = out.lock();
    writeln!(o, "RESULT\t{}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}", ok, load, run, pick("decisions"), pick("production firings"), pick("wme changes"), soar_core::kernel::rete::VALUE_HASH_CONDS.load(std::sync::atomic::Ordering::Relaxed)).unwrap();
}
