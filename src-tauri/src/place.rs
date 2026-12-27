//! Remembers where the window was, and opens it there next time.

use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::WebviewWindow;

/// Where the window is when it's not maximised. In real pixels, as Windows counts them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Place {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    /// How much bigger the screen it was on shows things.
    scale: f64,
    maximised: bool,
}

/// The part of a screen that windows can use.
#[derive(Debug, Clone, Copy)]
struct Screen {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scale: f64,
}

/// How much of the window's top has to be in view to be able to grab it.
const GRIP: (f64, f64) = (160.0, 36.0);

/// Moves the window back to where it was, and shows it.
pub fn restore(window: &WebviewWindow, file: &Path) {
    let saved = std::fs::read(file).ok().and_then(|s| serde_json::from_slice::<Place>(&s).ok());
    let screens: Vec<Screen> = window.available_monitors().unwrap_or_default().iter().map(screen).collect();
    if let Some(main) = window.primary_monitor().ok().flatten().map(|m| screen(&m)) {
        let usual = window.inner_size().unwrap_or_default();
        let scale = window.scale_factor().unwrap_or(1.0);
        let usual = Place { x: i32::MIN, y: i32::MIN, width: usual.width as i32, height: usual.height as i32, scale, maximised: false };
        let place = saved.unwrap_or(usual);
        put(window, fit(place, &screens, main));
        if place.maximised {
            let _ = window.maximize();
        }
    }
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn save(window: &WebviewWindow, file: &Path) {
    let Some(place) = place_of(window) else { return };
    let Ok(text) = serde_json::to_vec(&place) else { return };
    // Forgetting where the window was isn't worth bothering anyone about.
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(file, text);
}

fn screen(monitor: &tauri::Monitor) -> Screen {
    let area = monitor.work_area();
    Screen { x: area.position.x, y: area.position.y, width: area.size.width as i32, height: area.size.height as i32, scale: monitor.scale_factor() }
}

/// The same place if its top can still be reached, otherwise the middle of the main screen.
fn fit(place: Place, screens: &[Screen], main: Screen) -> Place {
    let sized = |on: Screen| {
        let size = |pixels: i32, most: i32| ((f64::from(pixels) / place.scale.max(0.1) * on.scale).round() as i32).clamp(1, most);
        (size(place.width, on.width), size(place.height, on.height))
    };
    let shared = |a: i32, long: i32, b: i32, other: i32| {
        (a.saturating_add(long).min(b.saturating_add(other))).saturating_sub(a.max(b))
    };
    let holds = |s: &&Screen| {
        let grip = (GRIP.0 * s.scale) as i32;
        let top = (GRIP.1 * s.scale) as i32;
        shared(place.x, sized(**s).0, s.x, s.width) >= grip && shared(place.y, top, s.y, s.height) >= top / 2
    };
    if let Some(on) = screens.iter().find(holds) {
        let (width, height) = sized(*on);
        return Place { width, height, scale: on.scale, ..place };
    }
    let (width, height) = sized(main);
    Place { x: main.x + (main.width - width) / 2, y: main.y + (main.height - height) / 2, width, height, scale: main.scale, ..place }
}

#[cfg(windows)]
fn put(window: &WebviewWindow, place: Place) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    let Ok(handle) = window.hwnd() else { return };
    // Moving to a screen with another scale resizes the window, so the size is set once more.
    for _ in 0..2 {
        // SAFETY: the handle belongs to our own window, which is open.
        unsafe { SetWindowPos(handle.0, std::ptr::null_mut(), place.x, place.y, place.width, place.height, SWP_NOACTIVATE | SWP_NOZORDER) };
    }
}

#[cfg(windows)]
fn place_of(window: &WebviewWindow) -> Option<Place> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, GetWindowRect, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED};
    let handle = window.hwnd().ok()?.0;
    let scale = window.scale_factor().ok()?;
    let is_maximised = window.is_maximized().ok()?;
    let is_minimised = window.is_minimized().ok()?;
    let place = |r: RECT, maximised| Place { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top, scale, maximised };
    if !is_maximised && !is_minimised {
        let mut rect = RECT::default();
        // SAFETY: the handle belongs to our own window, and `rect` is ours to fill in.
        return (unsafe { GetWindowRect(handle, &raw mut rect) } != 0).then(|| place(rect, false));
    }
    let mut info = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: the same, and Windows is told the real size of `info`.
    if unsafe { GetWindowPlacement(handle, &raw mut info) } == 0 {
        return None;
    }
    let mut normal = place(info.rcNormalPosition, is_maximised || info.flags & WPF_RESTORETOMAXIMIZED != 0);
    // Windows leaves the taskbar out of these numbers when it's at the top or the left.
    if let Some(main) = window.primary_monitor().ok().flatten() {
        normal.x += main.work_area().position.x - main.position().x;
        normal.y += main.work_area().position.y - main.position().y;
    }
    Some(normal)
}

#[cfg(not(windows))]
fn put(_: &WebviewWindow, _: Place) {}

#[cfg(not(windows))]
fn place_of(_: &WebviewWindow) -> Option<Place> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Screen = Screen { x: 0, y: 0, width: 1920, height: 1040, scale: 1.0 };
    const LEFT: Screen = Screen { x: -2560, y: 0, width: 2560, height: 1400, scale: 1.0 };
    const SHARP: Screen = Screen { x: 1920, y: 0, width: 3840, height: 2100, scale: 2.0 };

    fn at(x: i32, y: i32, width: i32, height: i32) -> Place {
        Place { x, y, width, height, scale: 1.0, maximised: false }
    }

    #[test]
    fn a_place_in_view_is_kept() {
        for place in [at(100, 80, 1200, 820), at(-2000, 300, 1200, 820), at(1500, 900, 900, 600), at(-700, 10, 900, 600), at(0, -8, 900, 600)] {
            assert_eq!(fit(place, &[MAIN, LEFT], MAIN), place);
        }
    }

    #[test]
    fn a_place_out_of_view_becomes_the_middle_of_the_main_screen() {
        // A screen that's gone, a top above the screen or below it, only a sliver left, and nothing saved.
        for (x, y) in [(-2000, 300), (100, -300), (100, 1030), (1900, 100), (-1150, 100), (i32::MIN, i32::MIN), (i32::MAX, i32::MAX)] {
            assert_eq!(fit(at(x, y, 1200, 820), &[MAIN], MAIN), at(360, 110, 1200, 820), "{x} {y}");
        }
    }

    #[test]
    fn it_never_gets_bigger_than_the_screen() {
        let small = Screen { x: 0, y: 0, width: 1366, height: 720, scale: 1.0 };
        assert_eq!(fit(at(i32::MIN, i32::MIN, 2000, 820), &[small], small), at(0, 0, 1366, 720));
        assert_eq!(fit(at(50, 50, 2000, 820), &[small], small), at(50, 50, 1366, 720));
    }

    #[test]
    fn it_looks_the_same_size_on_a_screen_with_another_scale() {
        let was = Place { x: 2000, y: 100, width: 1000, height: 700, scale: 1.0, maximised: true };
        let now = Place { width: 2000, height: 1400, scale: 2.0, ..was };
        assert_eq!(fit(was, &[MAIN, SHARP], MAIN), now);
        assert_eq!(fit(now, &[MAIN, SHARP], MAIN), now);
        // The sharp screen is gone.
        assert_eq!(fit(now, &[MAIN], MAIN), Place { x: 460, y: 170, width: 1000, height: 700, scale: 1.0, maximised: true });
    }
}
