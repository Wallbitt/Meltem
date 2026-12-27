//! Some tests clear the cache of a browser that may really be open on the PC they run on.

use cleanup_core::clear::{Cleared, Refused};
use std::io::Write;
use std::process::Command;
use std::thread;
use std::time::Duration;

/// Clears again for a while if a real program with this name is open. The PC the tests run on can have a Firefox
/// that starts by itself to look for updates, and then Meltem is right to leave its cache alone.
pub fn once_closed(program: &str, clear: impl Fn() -> Cleared) -> Cleared {
    let mut cleared = clear();
    for _ in 0..30 {
        if cleared.refused != Some(Refused::Open) {
            break;
        }
        let ask = format!("Get-CimInstance Win32_Process -Filter \"Name = '{program}'\" | ForEach-Object CommandLine");
        let open = Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output();
        let open = open.map_or_else(|e| e.to_string(), |o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
        // Straight to the log, also when the test passes in the end.
        let _ = writeln!(std::io::stderr(), "a real {program} is open: {open}");
        thread::sleep(Duration::from_secs(1));
        cleared = clear();
    }
    cleared
}
