//! Where the main window was, so the next start can put it back.
//!
//! Everything here is in physical pixels of the Windows desktop. That is the
//! one unit that means the same on every monitor: points change with the
//! interface size, and Windows' own scaling differs from monitor to monitor.

use std::time::Duration;

use eframe::egui;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};

use crate::ui::app::TITLE_BAR_HEIGHT;

/// No desktop reaches this far; a saved number beyond it is damage. It also
/// keeps every sum below from overflowing.
const FARTHEST: i32 = 100_000;

/// How much of the title bar, in points, must be on a monitor for the window
/// to be put back there: enough to see it and drag it.
const REACHABLE_WIDTH: f32 = 120.0;

/// A rectangle on the desktop. Monitors left of or above the main one have
/// negative coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PixelRect {
    /// `rect`, measured in points of `pixels_per_point` pixels each.
    pub fn from_points(rect: egui::Rect, pixels_per_point: f32) -> Option<Self> {
        let pixel = |points: f32| (points * pixels_per_point).round() as i32;
        let (x, y) = (pixel(rect.min.x), pixel(rect.min.y));
        let found = Self { x, y, width: pixel(rect.max.x).saturating_sub(x), height: pixel(rect.max.y).saturating_sub(y) };
        (rect.is_finite() && pixels_per_point.is_finite() && found.is_plausible()).then_some(found)
    }

    fn is_plausible(&self) -> bool {
        let place = -FARTHEST..=FARTHEST;
        let size = 1..=FARTHEST;
        place.contains(&self.x) && place.contains(&self.y) && size.contains(&self.width) && size.contains(&self.height)
    }

    /// The width and height the two share.
    fn shared(&self, other: &Self) -> (i32, i32) {
        let along = |start: i32, length: i32, other_start: i32, other_length: i32| {
            ((start + length).min(other_start + other_length) - start.max(other_start)).max(0)
        };
        (along(self.x, self.width, other.x, other.width), along(self.y, self.height, other.y, other.height))
    }
}

/// The window's place as `ui.json` keeps it: where it is when it is an
/// ordinary window, and whether it was maximized.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub maximized: bool,
}

impl WindowPlacement {
    pub fn new(frame: PixelRect, maximized: bool) -> Self {
        Self { x: frame.x, y: frame.y, width: frame.width, height: frame.height, maximized }
    }

    pub fn frame(&self) -> PixelRect {
        PixelRect { x: self.x, y: self.y, width: self.width, height: self.height }
    }

    /// This place, or the middle of `frame` when that is on another monitor:
    /// a maximized window can be sent there without being restored first.
    fn on_the_monitor_of(self, frame: PixelRect) -> Self {
        let (x, y) = (self.x + self.width / 2, self.y + self.height / 2);
        if (frame.x..frame.x + frame.width).contains(&x) && (frame.y..frame.y + frame.height).contains(&y) {
            return self;
        }
        let (width, height) = (self.width.min(frame.width), self.height.min(frame.height));
        Self { x: frame.x + (frame.width - width) / 2, y: frame.y + (frame.height - height) / 2, width, height, ..self }
    }

    /// A saved placement, or nothing if any part of it cannot be right.
    pub fn from_json(value: serde_json::Value) -> Option<Self> {
        serde_json::from_value::<Self>(value).ok().filter(|saved| saved.frame().is_plausible())
    }
}

/// A monitor as window placement sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    /// The part the taskbar leaves free.
    pub work: PixelRect,
    /// Windows' scaling for this monitor: 1.5 is 150%.
    pub scale: f32,
}

impl Monitor {
    /// The monitor whose top left corner is at (`x`, `y`).
    pub fn at(x: i32, y: i32, scale: f32) -> Option<Self> {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: the structure is valid for the call and states its own size.
        let found = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut info) }.as_bool();
        let work = PixelRect {
            x: info.rcWork.left,
            y: info.rcWork.top,
            width: info.rcWork.right - info.rcWork.left,
            height: info.rcWork.bottom - info.rcWork.top,
        };
        (found && work.is_plausible() && scale.is_finite() && scale > 0.0).then_some(Self { work, scale })
    }

    /// The smallest window here at this interface size: 900 x 580 at 100%,
    /// and room for the title bar and toolbar (680 x 420 points) above that.
    /// Never more than the monitor holds.
    fn smallest_window(&self, interface_size: f32) -> (i32, i32) {
        let pixels = |least: f32, points: f32| (least.max(points * interface_size) * self.scale).round() as i32;
        (pixels(900.0, 680.0).min(self.work.width), pixels(580.0, 420.0).min(self.work.height))
    }
}

/// Where a window saved at `saved` goes on today's monitors: kept whole on
/// the monitor that shows most of its title bar, and never smaller than the
/// window can be. `None` when no monitor shows enough of the title bar to
/// drag the window by, as after a monitor was unplugged or moved.
pub fn fit(saved: PixelRect, monitors: &[Monitor], interface_size: f32) -> Option<PixelRect> {
    let on = |monitor: &Monitor| {
        let title = PixelRect { height: (TITLE_BAR_HEIGHT * interface_size * monitor.scale).round() as i32, ..saved };
        (title.shared(&monitor.work), title.height)
    };
    let (monitor, ((wide, tall), title_height)) =
        monitors.iter().map(|monitor| (monitor, on(monitor))).max_by_key(|(_, ((wide, tall), _))| i64::from(*wide) * i64::from(*tall))?;
    let reachable = ((REACHABLE_WIDTH * interface_size * monitor.scale).round() as i32).min(saved.width);
    if wide == 0 || wide < reachable || tall * 2 < title_height {
        return None;
    }
    let (least_width, least_height) = monitor.smallest_window(interface_size);
    let width = saved.width.max(least_width).min(monitor.work.width);
    let height = saved.height.max(least_height).min(monitor.work.height);
    Some(PixelRect {
        x: saved.x.clamp(monitor.work.x, monitor.work.x + monitor.work.width - width),
        y: saved.y.clamp(monitor.work.y, monitor.work.y + monitor.work.height - height),
        width,
        height,
    })
}

/// Whether this session keeps the window's place. A separate `--settings`
/// workspace and a scripted run always open at the standard size, so what
/// they check does not depend on where a window was left.
pub fn is_kept_here() -> bool {
    let scripted = vinemix_platform::development_instance().is_some() && std::env::var_os("VINEMIX_UI_AUTOMATION").is_some();
    !scripted && crate::paths::custom_settings().is_none_or(|settings| is_ordinary_workspace(&settings))
}

/// The updater starts the new version with `--settings` and the path of the
/// ordinary workspace, as Windows resolves it.
fn is_ordinary_workspace(settings: &std::path::Path) -> bool {
    let ordinary = crate::paths::data_directory().join("settings.json");
    crate::update::files::same_path(settings, &ordinary)
        || vinemix_platform::physical_path(&ordinary).is_ok_and(|physical| crate::update::files::same_path(settings, &physical))
}

/// What to do about the window's place after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// Look again after this long, in case no frame comes sooner.
    Wait(Duration),
    Save(WindowPlacement),
}

/// Notices when the window has been moved, resized, maximized or restored,
/// and asks for one save once it has settled.
#[derive(Debug, Default)]
pub struct Tracker {
    /// When the window was first seen.
    since: Option<Duration>,
    placement: Option<WindowPlacement>,
    /// When the change still to be saved was made.
    changed: Option<Duration>,
}

impl Tracker {
    /// How long the window keeps still before its place is saved.
    pub const STILL: Duration = Duration::from_secs(1);
    /// Just after it opens, the app itself still adjusts the window (to the
    /// minimum of a large interface size, say). That is not the user moving
    /// it, and must not replace a place on a monitor that is only away.
    const OPENING: Duration = Duration::from_millis(500);

    /// One frame of a window that is on screen. `held` is true while a mouse
    /// button is down, as it is throughout a drag. `saved` is what `ui.json`
    /// holds: the ordinary place of a window that opened maximized.
    pub fn observe(&mut self, frame: PixelRect, maximized: bool, held: bool, saved: Option<WindowPlacement>, now: Duration) -> Step {
        let placement = if maximized {
            let Some(ordinary) = self.placement.or(saved) else { return Step::Nothing };
            WindowPlacement { maximized: true, ..ordinary.on_the_monitor_of(frame) }
        } else {
            WindowPlacement::new(frame, false)
        };
        let since = *self.since.get_or_insert(now);
        let opening = !held && now.saturating_sub(since) < Self::OPENING;
        if self.placement != Some(placement) {
            let first = self.placement.replace(placement).is_none();
            if !first && !(opening && self.changed.is_none()) {
                self.changed = Some(now);
            }
        }
        let Some(changed) = self.changed else { return Step::Nothing };
        if held {
            self.changed = Some(now);
            return Step::Nothing;
        }
        let still = now.saturating_sub(changed);
        if still < Self::STILL {
            return Step::Wait(Self::STILL - still);
        }
        self.changed = None;
        Step::Save(placement)
    }

    /// A change that has not been saved yet, for a save that cannot wait for
    /// the window to settle (quitting).
    pub fn take_unsaved(&mut self) -> Option<WindowPlacement> {
        self.changed.take().and(self.placement)
    }

    pub fn has_unsaved(&self) -> bool {
        self.changed.is_some()
    }
}

/// Gives a window of this thread, named by its handle, exactly this place.
pub fn place(window: u64, frame: PixelRect) {
    let window = HWND(window as usize as *mut core::ffi::c_void);
    // Twice: when the first move takes the window to a monitor with another
    // scaling, Windows and winit resize it to match on the way. The second
    // starts on that monitor, so the size stays as asked.
    for _ in 0..2 {
        // SAFETY: plain values and a window handle; a handle that is no
        // longer valid only makes the call fail.
        let _ = unsafe { SetWindowPos(window, None, frame.x, frame.y, frame.width, frame.height, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

/// Runs `change` on a window that is still hidden, without it being seen.
/// Windows shows a window in order to maximize it; cloaked, the window
/// manager leaves it out of the picture until it is hidden again.
pub fn unseen(window: u64, change: impl FnOnce()) {
    let window = HWND(window as usize as *mut core::ffi::c_void);
    let cloak = |on: bool| {
        let value = i32::from(on);
        // SAFETY: `value` outlives the call and is the 4-byte BOOL that
        // DWMWA_CLOAK takes; an invalid handle only makes the call fail.
        unsafe { DwmSetWindowAttribute(window, DWMWA_CLOAK, (&raw const value).cast(), std::mem::size_of::<i32>() as u32) }.is_ok()
    };
    let cloaked = cloak(true);
    change();
    if cloaked {
        cloak(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rect(x: i32, y: i32, width: i32, height: i32) -> PixelRect {
        PixelRect { x, y, width, height }
    }

    /// Three example monitors in a row, the main one in the middle, each
    /// with a 48-pixel taskbar at the bottom.
    const ROW: [Monitor; 3] = [
        Monitor { work: rect(0, 0, 2560, 1392), scale: 1.0 },
        Monitor { work: rect(-2560, 0, 2560, 1392), scale: 1.0 },
        Monitor { work: rect(2560, 0, 2560, 1392), scale: 1.0 },
    ];

    #[test]
    fn a_window_that_still_fits_goes_back_exactly() {
        for saved in [rect(100, 80, 1400, 900), rect(-2400, 40, 1280, 800), rect(3000, 500, 1500, 850), rect(0, 0, 2560, 1392)] {
            assert_eq!(fit(saved, &ROW, 1.0), Some(saved), "{saved:?}");
        }
    }

    #[test]
    fn a_window_on_a_monitor_that_is_gone_is_not_restored() {
        // The left monitor is unplugged.
        assert_eq!(fit(rect(-2400, 40, 1280, 800), &[ROW[0], ROW[2]], 1.0), None);
        // Above every monitor: the body would show, but nothing to drag it by.
        assert_eq!(fit(rect(200, -600, 1280, 800), &ROW, 1.0), None);
        // Only a sliver at the edge of the desktop.
        assert_eq!(fit(rect(5100, 100, 1280, 800), &ROW, 1.0), None);
        assert_eq!(fit(rect(100, 100, 1280, 800), &[], 1.0), None, "no monitor is known");
    }

    #[test]
    fn a_window_partly_off_its_monitor_is_moved_inside() {
        assert_eq!(fit(rect(4400, 900, 1280, 800), &ROW, 1.0), Some(rect(3840, 592, 1280, 800)));
        // Across two monitors: whole on the one that shows most of the title.
        assert_eq!(fit(rect(-300, 100, 1280, 800), &ROW, 1.0), Some(rect(0, 100, 1280, 800)));
        assert_eq!(fit(rect(-1000, 100, 1280, 800), &ROW, 1.0), Some(rect(-1280, 100, 1280, 800)));
    }

    #[test]
    fn an_oversized_window_is_cut_to_the_work_area() {
        assert_eq!(fit(rect(-20, -8, 4000, 3000), &ROW[..1], 1.0), Some(rect(0, 0, 2560, 1392)));
    }

    #[test]
    fn a_window_below_the_minimum_grows_to_it() {
        assert_eq!(fit(rect(100, 100, 300, 200), &ROW, 1.0), Some(rect(100, 100, 900, 580)));
        // It grows into the monitor, not past its edge.
        assert_eq!(fit(rect(2200, 1200, 300, 200), &ROW, 1.0), Some(rect(1660, 812, 900, 580)));
    }

    /// At 200% the title bar and toolbar need 680 x 420 points, which are
    /// 1360 x 840 pixels, and twice that again on a monitor scaled to 200%.
    #[test]
    fn the_minimum_follows_the_interface_size_and_the_monitor_scale() {
        assert_eq!(fit(rect(100, 100, 1000, 600), &ROW, 2.0), Some(rect(100, 100, 1360, 840)));
        let saved = rect(100, 100, 1500, 900);
        assert_eq!(fit(saved, &ROW, 2.0), Some(saved), "a size that is large enough is kept in pixels");
        let scaled = [Monitor { work: rect(0, 0, 3840, 2064), scale: 2.0 }];
        assert_eq!(fit(rect(100, 100, 1000, 600), &scaled, 2.0), Some(rect(100, 100, 2720, 1680)));
        // A small monitor: the window gives way rather than hang off it.
        let small = [Monitor { work: rect(0, 0, 1280, 672), scale: 1.0 }];
        assert_eq!(fit(rect(0, 0, 1280, 672), &small, 2.0), Some(rect(0, 0, 1280, 672)));
    }

    #[test]
    fn points_become_pixels_at_any_interface_size() {
        let wanted = rect(-2560, 37, 1861, 1045);
        for pixels_per_point in [0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 2.5, 4.0] {
            let points = egui::Rect::from_min_size(
                egui::pos2(wanted.x as f32, wanted.y as f32) / pixels_per_point,
                egui::vec2(wanted.width as f32, wanted.height as f32) / pixels_per_point,
            );
            assert_eq!(PixelRect::from_points(points, pixels_per_point), Some(wanted), "{pixels_per_point}");
        }
        assert_eq!(PixelRect::from_points(egui::Rect::NOTHING, 1.0), None);
        assert_eq!(PixelRect::from_points(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::ZERO), 1.0), None);
    }

    #[test]
    fn damaged_saved_places_are_ignored() {
        let read = |json: &str| WindowPlacement::from_json(serde_json::from_str(json).unwrap());
        assert_eq!(read(r#"{"x":-10,"y":5,"width":900,"height":600}"#), Some(WindowPlacement::new(rect(-10, 5, 900, 600), false)));
        for damaged in [
            "null",
            "true",
            "[true]",
            "{}",
            r#"{"x":0,"y":0,"width":900}"#,
            r#"{"x":0,"y":0,"width":0,"height":600}"#,
            r#"{"x":0,"y":0,"width":-900,"height":600}"#,
            r#"{"x":0.5,"y":0,"width":900,"height":600}"#,
            r#"{"x":"0","y":0,"width":900,"height":600}"#,
            r#"{"x":-2147483648,"y":0,"width":900,"height":600}"#,
            r#"{"x":0,"y":0,"width":99999999999,"height":600}"#,
            r#"{"x":0,"y":0,"width":900,"height":600,"maximized":"yes"}"#,
        ] {
            assert_eq!(read(damaged), None, "{damaged}");
        }
    }

    const AT: PixelRect = rect(100, 100, 1280, 800);
    const MOVED: PixelRect = rect(400, 200, 1280, 800);

    fn seconds(value: f64) -> Duration {
        Duration::from_secs_f64(value)
    }

    #[test]
    fn a_move_is_saved_once_after_the_window_is_still() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.observe(AT, false, false, None, seconds(0.0)), Step::Nothing);
        assert_eq!(tracker.observe(AT, false, false, None, seconds(5.0)), Step::Nothing, "an untouched window is never saved");
        // Dragged for three seconds, then let go.
        for tick in 0..30 {
            let along = rect(100 + tick * 10, 100, 1280, 800);
            assert_eq!(tracker.observe(along, false, true, None, seconds(6.0 + f64::from(tick) / 10.0)), Step::Nothing, "never while it is dragged");
        }
        assert_eq!(tracker.observe(MOVED, false, false, None, seconds(9.0)), Step::Wait(seconds(1.0)));
        assert_eq!(tracker.observe(MOVED, false, false, None, seconds(9.75)), Step::Wait(seconds(0.25)));
        assert!(tracker.has_unsaved());
        assert_eq!(tracker.observe(MOVED, false, false, None, seconds(10.0)), Step::Save(WindowPlacement::new(MOVED, false)));
        assert_eq!(tracker.observe(MOVED, false, false, None, seconds(10.1)), Step::Nothing, "once");
        assert_eq!(tracker.take_unsaved(), None);
    }

    #[test]
    fn a_maximized_window_keeps_its_ordinary_place() {
        let mut tracker = Tracker::default();
        let screen = rect(0, 0, 2560, 1392);
        tracker.observe(AT, false, false, None, seconds(0.0));
        assert_eq!(tracker.observe(screen, true, false, None, seconds(2.0)), Step::Wait(Tracker::STILL));
        let kept = WindowPlacement::new(AT, true);
        assert_eq!(tracker.observe(screen, true, false, None, seconds(3.0)), Step::Save(kept));

        // Opened maximized: its ordinary place is the saved one.
        let mut tracker = Tracker::default();
        assert_eq!(tracker.observe(screen, true, false, Some(kept), seconds(0.0)), Step::Nothing);
        assert_eq!(tracker.observe(AT, false, false, Some(kept), seconds(4.0)), Step::Wait(Tracker::STILL));
        assert_eq!(tracker.take_unsaved(), Some(WindowPlacement::new(AT, false)), "quitting does not wait");
        assert!(!tracker.has_unsaved());
        // With no saved place there is nothing to keep it with.
        assert_eq!(Tracker::default().observe(screen, true, false, None, seconds(0.0)), Step::Nothing);
    }

    /// Windows+Shift+arrow sends a maximized window to the next monitor.
    #[test]
    fn a_maximized_window_sent_to_another_monitor_reopens_there() {
        let (first, second) = (rect(-8, -8, 2576, 1408), rect(2552, -8, 2576, 1408));
        let mut tracker = Tracker::default();
        let saved = Some(WindowPlacement::new(AT, true));
        assert_eq!(tracker.observe(first, true, false, saved, seconds(0.0)), Step::Nothing);
        assert_eq!(tracker.observe(second, true, false, saved, seconds(5.0)), Step::Wait(Tracker::STILL));
        let kept = WindowPlacement::new(rect(3200, 296, 1280, 800), true);
        assert_eq!(tracker.observe(second, true, false, saved, seconds(6.0)), Step::Save(kept));
        assert_eq!(fit(kept.frame(), &ROW, 1.0), Some(kept.frame()), "it goes back to the second monitor");
        assert_eq!(tracker.observe(second, true, false, Some(kept), seconds(9.0)), Step::Nothing, "once");
    }

    #[test]
    fn the_updaters_path_to_the_ordinary_workspace_is_not_a_separate_one() {
        let ordinary = crate::paths::data_directory().join("settings.json");
        assert!(is_ordinary_workspace(&ordinary));
        assert!(is_ordinary_workspace(&vinemix_platform::physical_path(&ordinary).unwrap()));
        assert!(!is_ordinary_workspace(&ordinary.with_file_name("other.json")));
        assert!(!is_ordinary_workspace(&std::env::temp_dir().join("settings.json")));
    }

    #[test]
    fn the_app_settling_its_own_window_is_not_a_move() {
        let mut tracker = Tracker::default();
        tracker.observe(AT, false, false, None, seconds(0.0));
        let grown = rect(100, 100, 1360, 840);
        assert_eq!(tracker.observe(grown, false, false, None, seconds(0.1)), Step::Nothing);
        assert_eq!(tracker.observe(grown, false, false, None, seconds(5.0)), Step::Nothing);
        // A drag in the same moment is the user's.
        let mut tracker = Tracker::default();
        tracker.observe(AT, false, false, None, seconds(0.0));
        tracker.observe(MOVED, false, true, None, seconds(0.2));
        assert_eq!(tracker.observe(MOVED, false, false, None, seconds(0.3)), Step::Wait(seconds(0.9)));
    }
}
