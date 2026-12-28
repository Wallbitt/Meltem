//! Shows where the time of a check goes. Set RAYON_NUM_THREADS to try another number of threads. It only reads.

use cleanup_core::{check, pc::Pc, places::program, scan, scan::Progress};
use std::time::Instant;

fn main() {
    let started = Instant::now();
    let pc = Pc::this().expect("Windows didn't say where its folders are");
    println!("asking Windows about the PC: {:.2} s", started.elapsed().as_secs_f64());
    for drive in &pc.drives {
        let started = Instant::now();
        let dir = scan::scan(&drive.path, &Progress::default());
        println!("scan {}: {} files in {:.1} s", drive.path.display(), dir.files, started.elapsed().as_secs_f64());
    }
    if std::env::args().nth(1).is_some() {
        for _ in 0..2 {
            let report = check(&pc, &Progress::default()).expect("not cancelled");
            println!("whole check, read before: {:.1} s", report.seconds);
        }
        println!("no folder known for:");
        for app in pc.apps.iter().filter(|a| !a.is_part && a.folder.as_ref().is_none_or(|f| f.as_os_str().is_empty())) {
            println!("  {}  | icon {} | uninstall {}", app.name, app.icon, app.uninstall);
        }
        println!("chrome: {:?}", program("chrome.exe"));
    }
}
