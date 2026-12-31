//! Whether VineMix is light or dark, and Windows' own appearance settings:
//! contrast themes, light or dark apps, and whether the taskbar is light. The
//! tray window hears about changes and refreshes them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Gdi::{GetSysColor, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, SYS_COLOR_INDEX};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

use crate::platform::wide;

/// Settings > Color mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorMode {
    Light,
    Dark,
    /// Whatever Windows uses for apps.
    #[default]
    System,
}

impl ColorMode {
    /// In the order Settings lists them.
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }

    pub fn is_light(self) -> bool {
        match self {
            Self::Light => true,
            Self::Dark => false,
            Self::System => LIGHT_APPS.load(Ordering::Acquire),
        }
    }
}

/// The colours of the contrast theme in use, as red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContrastTheme {
    pub window: [u8; 3],
    pub text: [u8; 3],
    pub highlight: [u8; 3],
    pub highlight_text: [u8; 3],
}

impl ContrastTheme {
    /// White on black and black on white, for tests and the preview.
    pub const DARK: Self = Self { window: [0; 3], text: [255; 3], highlight: [0x1A, 0xEB, 0xFF], highlight_text: [0; 3] };
    pub const LIGHT: Self = Self { window: [255; 3], text: [0; 3], highlight: [0x37, 0, 0x6E], highlight_text: [255; 3] };

    pub fn is_light(&self) -> bool {
        brightness(self.window) >= 128
    }
}

/// Windows uses light apps. Dark until [`refresh`] has read the setting.
static LIGHT_APPS: AtomicBool = AtomicBool::new(false);
static CONTRAST: Mutex<Option<ContrastTheme>> = Mutex::new(None);
/// The preview shows one fixed theme whatever Windows uses.
static FIXED: AtomicBool = AtomicBool::new(false);

/// The contrast theme in use, or `None` for VineMix's own colours.
pub fn contrast() -> Option<ContrastTheme> {
    *CONTRAST.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shows `theme` regardless of the Windows setting.
pub fn fix(theme: ContrastTheme) {
    FIXED.store(true, Ordering::Release);
    *CONTRAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(theme);
}

/// Reads the contrast theme and light or dark apps again. Returns whether
/// either changed.
pub fn refresh() -> bool {
    let light = personalize("AppsUseLightTheme").unwrap_or(true);
    let apps_changed = LIGHT_APPS.swap(light, Ordering::AcqRel) != light;
    if FIXED.load(Ordering::Acquire) {
        return apps_changed;
    }
    let next = read_contrast();
    let mut current = CONTRAST.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::replace(&mut *current, next) != next || apps_changed
}

fn read_contrast() -> Option<ContrastTheme> {
    let mut setting = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    // SAFETY: `setting` is a valid structure of the size it states.
    let read = unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, setting.cbSize, Some((&raw mut setting).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    if read.is_err() || !setting.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return None;
    }
    Some(ContrastTheme {
        window: system_color(COLOR_WINDOW),
        text: system_color(COLOR_WINDOWTEXT),
        highlight: system_color(COLOR_HIGHLIGHT),
        highlight_text: system_color(COLOR_HIGHLIGHTTEXT),
    })
}

fn system_color(index: SYS_COLOR_INDEX) -> [u8; 3] {
    // SAFETY: no preconditions. The result is 0x00BBGGRR.
    let [red, green, blue, _] = unsafe { GetSysColor(index) }.to_le_bytes();
    [red, green, blue]
}

fn brightness([red, green, blue]: [u8; 3]) -> u32 {
    (u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114) / 1000
}

/// Whether the taskbar and notification area are light, so that their icons
/// need dark ink.
pub fn taskbar_is_light() -> bool {
    if let Some(theme) = read_contrast() {
        return theme.is_light();
    }
    personalize("SystemUsesLightTheme").unwrap_or(false)
}

/// One of the switches under Settings > Personalization > Colors, or `None`
/// where it was never set. Windows' own apps are light then, and the taskbar
/// is dark.
fn personalize(name: &str) -> Option<bool> {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide(name);
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: NUL-terminated names and a four-byte buffer for one DWORD.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    (read == ERROR_SUCCESS).then_some(value != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ui.json` holds these words, so they stay.
    #[test]
    fn color_modes_keep_their_saved_names() {
        for (mode, saved) in ColorMode::ALL.into_iter().zip([r#""light""#, r#""dark""#, r#""system""#]) {
            assert_eq!(serde_json::to_string(&mode).unwrap(), saved);
            assert_eq!(serde_json::from_str::<ColorMode>(saved).unwrap(), mode);
        }
        assert!(ColorMode::Light.is_light() && !ColorMode::Dark.is_light());
    }

    #[test]
    fn a_theme_is_light_or_dark_by_its_window() {
        assert!(ContrastTheme::LIGHT.is_light());
        assert!(!ContrastTheme::DARK.is_light());
        // Windows' "Desert" and "Dusk" windows.
        assert!(ContrastTheme { window: [0xFF, 0xFA, 0xEF], ..ContrastTheme::DARK }.is_light());
        assert!(!ContrastTheme { window: [0x2D, 0x32, 0x36], ..ContrastTheme::DARK }.is_light());
    }
}
