//! Checks every built-in drive and prints the result. Pass a file name to save it as JSON too.
//! It only reads.

use cleanup_core::{check, pc::Pc, scan::Progress};

fn main() {
    let pc = Pc::this().expect("Windows didn't say where its folders are");
    let report = check(&pc, &Progress::default()).expect("not cancelled");
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;

    println!(
        "{} files, {:.0} GB, {} unreadable folders, {:.1} s",
        report.scanned_files,
        gb(report.scanned_bytes),
        report.unreadable,
        report.seconds
    );
    for f in &report.findings {
        println!(
            "{:7.2} GB  {:<5} {:<17} {:<10} {}  {}{}{}",
            gb(f.size),
            format!("{:?}", f.verdict),
            format!("{:?}", f.kind),
            f.how.map(|h| format!("{h:?}")).unwrap_or_default(),
            f.name,
            f.paths[0].display(),
            if f.cautions.is_empty() { String::new() } else { format!("  {:?}", f.cautions) },
            f.unpacked_to.as_ref().map(|p| format!("  -> {}", p.display())).unwrap_or_default(),
        );
    }
    println!("\nGames");
    for g in &report.games {
        println!("{:7.1} GB  {:<7} {}  {}", gb(g.size), format!("{:?}", g.launcher), g.name, g.path.display());
    }
    println!("\nApps");
    for a in &report.apps {
        println!("{:7.1} GB  {}  {}", gb(a.size), a.name, a.path.display());
    }

    if let Some(file) = std::env::args_os().nth(1) {
        std::fs::write(file, serde_json::to_vec(&report).expect("report is plain data")).expect("could not save the report");
    }
}
