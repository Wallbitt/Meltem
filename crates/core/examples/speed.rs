//! Times the full and the quick check, six runs each. It only reads, and prints no file names.

use cleanup_core::{check, pc::Pc, quick_check, scan::Progress, Report};

fn main() {
    let pc = Pc::this().expect("Windows didn't say where its folders are");
    time("Quick check", || quick_check(&pc, &Progress::default()));
    time("Full check", || check(&pc, &Progress::default()));
}

fn time(what: &str, look: impl Fn() -> Option<Report>) {
    let mut seconds = Vec::new();
    let mut files = 0;
    for _ in 0..6 {
        let report = look().expect("not cancelled");
        seconds.push(report.seconds);
        files = report.scanned_files;
    }
    let first = seconds.remove(0);
    let runs: Vec<String> = seconds.iter().map(|s| format!("{s:.1}")).collect();
    seconds.sort_by(f64::total_cmp);
    println!("{what}: first {first:.1} s, then a middle of {:.1} s ({}), {files} files", seconds[seconds.len() / 2], runs.join(", "));
}
