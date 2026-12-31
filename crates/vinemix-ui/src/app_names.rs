//! Running apps by the names people know them by: "Google Chrome" rather
//! than "chrome".
//!
//! The name is the file description in the program's own version details. It
//! is only ever shown: saved workspaces and the engine keep identifying an
//! app by its path and its original name. A background thread reads each
//! program once, so no list or frame waits for a disk.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use vinemix_model::status::ApplicationInfo;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

/// Programs remembered at once. Far more than run at a time; the limit is
/// for a session that stays open for weeks.
const MOST_KEPT: usize = 512;
/// Version details are a few kilobytes. Anything near this size is not one.
const LARGEST_DETAILS: usize = 1024 * 1024;
/// A longer description is a sentence, not a name.
const LONGEST_NAME: usize = 60;

/// Descriptions of what an app was built with, left in place by its makers.
const NOT_A_NAME: [&str; 5] = ["Application", "BootstrapPackagedGame", "Electron", "UnrealGame", "Unity Player"];

#[derive(Default)]
struct Names {
    /// By executable path. Nothing for a program that is still to be read or
    /// has no usable name, so that it is not read again either.
    known: HashMap<String, Option<String>>,
    waiting: Vec<String>,
    /// A thread is working through `waiting`.
    reading: bool,
}

impl Names {
    /// Queues the programs seen for the first time.
    fn want(&mut self, running: &[ApplicationInfo]) {
        let wanted: HashSet<&str> = running.iter().map(|app| app.executable_path.as_str()).filter(|path| is_local(path)).collect();
        if self.known.len() >= MOST_KEPT {
            self.known.retain(|path, _| wanted.contains(path.as_str()));
        }
        for path in wanted {
            if self.known.len() < MOST_KEPT && !self.known.contains_key(path) {
                self.known.insert(path.to_owned(), None);
                self.waiting.push(path.to_owned());
            }
        }
    }

    fn display_name(&self, path: &str, name: &str) -> String {
        self.known.get(path).and_then(Option::as_deref).unwrap_or(name).to_owned()
    }
}

static NAMES: LazyLock<Mutex<Names>> = LazyLock::new(Mutex::default);
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn names() -> MutexGuard<'static, Names> {
    NAMES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Looks up the names of these apps in the background, once each.
pub fn resolve(running: &[ApplicationInfo]) {
    let mut names = names();
    names.want(running);
    if names.waiting.is_empty() || names.reading {
        return;
    }
    names.reading = std::thread::Builder::new().name("vinemix-app-names".into()).spawn(read_waiting).is_ok();
}

/// Grows whenever a name has been found: a list built before then is out of
/// date.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// What to call the app at `path`; `name` until something better is known.
pub fn display_name(path: &str, name: &str) -> String {
    names().display_name(path, name)
}

/// Makes `name` known for the program at `path` without reading it.
#[cfg(test)]
pub(crate) fn remember(path: &str, name: &str) {
    names().known.insert(path.to_owned(), Some(name.to_owned()));
}

fn read_waiting() {
    loop {
        let path = {
            let mut names = names();
            let Some(path) = names.waiting.pop() else {
                names.reading = false;
                return;
            };
            path
        };
        if let Some(description) = file_description(&path) {
            if let Some(known) = names().known.get_mut(&path) {
                *known = Some(description);
            }
            GENERATION.fetch_add(1, Ordering::Release);
        }
    }
}

/// A path on a drive of this computer (`C:\…`). Reading `\\server\share\…`
/// could wait on, and sign in to, another computer.
fn is_local(path: &str) -> bool {
    matches!(path.as_bytes(), [drive, b':', b'\\', ..] if drive.is_ascii_alphabetic())
}

/// The file description in a program's version details, if it is a name.
fn file_description(path: &str) -> Option<String> {
    let path = crate::platform::wide(path);
    // SAFETY: a null-terminated path that outlives the call.
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None) };
    if size == 0 || size as usize > LARGEST_DETAILS {
        return None;
    }
    let mut details = vec![0u8; size as usize];
    // SAFETY: the path is as above and the buffer has the size given.
    unsafe { GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, details.as_mut_ptr().cast()) }.ok()?;
    let languages = value(&details, "\\VarFileInfo\\Translation", 1).unwrap_or_default();
    string_tables(languages)
        .into_iter()
        .find_map(|table| sensible(&text(value(&details, &format!("\\StringFileInfo\\{table}\\FileDescription"), 2)?)))
}

/// One value of the version details, whose length Windows counts in elements
/// of `unit` bytes. Damaged details can state a length that runs past them.
fn value<'a>(details: &'a [u8], name: &str, unit: usize) -> Option<&'a [u8]> {
    let name = crate::platform::wide(name);
    let mut found: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: `details` was filled in by GetFileVersionInfoW and the outputs
    // are valid for the call. `found` is only used as an address below.
    if !unsafe { VerQueryValueW(details.as_ptr().cast(), PCWSTR(name.as_ptr()), &mut found, &mut length) }.as_bool() {
        return None;
    }
    let start = (found as usize).checked_sub(details.as_ptr() as usize)?;
    let end = start.checked_add((length as usize).checked_mul(unit)?)?;
    details.get(start..end)
}

/// The tables to look for a description in: those the program lists, then
/// the US English and language-neutral ones many use without listing them.
fn string_tables(languages: &[u8]) -> Vec<String> {
    let listed = languages.chunks_exact(4).take(16).map(|entry| {
        let (language, code_page) = (u16::from_le_bytes([entry[0], entry[1]]), u16::from_le_bytes([entry[2], entry[3]]));
        format!("{language:04x}{code_page:04x}")
    });
    listed.chain(["040904b0", "040904e4", "000004b0"].map(str::to_owned)).collect()
}

fn text(utf16: &[u8]) -> String {
    let units: Vec<u16> = utf16.chunks_exact(2).map(|unit| u16::from_le_bytes([unit[0], unit[1]])).take_while(|unit| *unit != 0).collect();
    String::from_utf16_lossy(&units)
}

/// `description` as a name to show, unless it is no better than the file's.
fn sensible(description: &str) -> Option<String> {
    let name = description.split_whitespace().collect::<Vec<_>>().join(" ");
    // Characters that are invisible or turn the text around them.
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFFD}');
    let lower = name.to_lowercase();
    let placeholder = lower.starts_with("todo:") || lower.ends_with(".exe") || lower.ends_with(".dll") || NOT_A_NAME.iter().any(|known| known.eq_ignore_ascii_case(&name));
    (name.chars().any(char::is_alphanumeric) && !name.chars().any(hidden) && name.chars().count() <= LONGEST_NAME && !placeholder).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str) -> ApplicationInfo {
        ApplicationInfo { process_id: 100, executable_path: path.into(), name: "example".into(), has_audio_session: true }
    }

    #[test]
    fn descriptions_that_are_names_are_shown() {
        for (description, name) in [
            ("Google Chrome", "Google Chrome"),
            ("  Example\tMusic \r\n Player ", "Example Music Player"),
            ("Проигрыватель", "Проигрыватель"),
            ("7-Zip File Manager", "7-Zip File Manager"),
        ] {
            assert_eq!(sensible(description).as_deref(), Some(name));
        }
    }

    #[test]
    fn descriptions_that_are_not_names_are_not() {
        for description in ["", "   ", "...", "TODO: <File description>", "electron", "Application", "Example.exe", "Example\u{202E}exe", "Bell\u{7}", "bad\u{FFFD}"] {
            assert_eq!(sensible(description), None, "{description:?}");
        }
        assert_eq!(sensible(&"a".repeat(LONGEST_NAME + 1)), None);
        assert!(sensible(&"a".repeat(LONGEST_NAME)).is_some());
    }

    #[test]
    fn the_programs_own_languages_come_first() {
        let german_then_english = [0x07, 0x04, 0xB0, 0x04, 0x09, 0x04, 0xE4, 0x04, 0xFF];
        assert_eq!(string_tables(&german_then_english), ["040704b0", "040904e4", "040904b0", "040904e4", "000004b0"]);
        assert_eq!(string_tables(&[]).len(), 3);
    }

    #[test]
    fn text_ends_at_its_terminator() {
        let bytes: Vec<u8> = "Player\0junk".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(text(&bytes), "Player");
        assert_eq!(text(&[0x41]), "", "half a character is dropped");
    }

    #[test]
    fn only_programs_on_this_computer_are_read() {
        assert!(is_local(r"C:\Example\player.exe") && is_local(r"d:\player.exe"));
        for path in ["", "C:", "player.exe", r"\\server\share\player.exe", r"\\?\C:\player.exe", r"C:player.exe", "https://example.com"] {
            assert!(!is_local(path), "{path}");
        }
    }

    #[test]
    fn each_program_is_read_once_and_the_memory_is_bounded() {
        let mut names = Names::default();
        let (player, remote) = (app(r"C:\Example\player.exe"), app(r"\\server\share\player.exe"));
        names.want(&[player.clone(), player.clone(), remote.clone()]);
        assert_eq!(names.waiting, std::slice::from_ref(&player.executable_path));
        names.waiting.clear();
        names.want(&[player.clone(), remote]);
        assert!(names.waiting.is_empty(), "a program is not read twice, even without a name");
        assert_eq!(names.display_name(&player.executable_path, "player"), "player");
        names.known.insert(player.executable_path.clone(), Some("Example Player".into()));
        assert_eq!(names.display_name(&player.executable_path, "player"), "Example Player");

        for index in 0..MOST_KEPT * 2 {
            names.want(&[player.clone(), app(&format!(r"C:\Example\{index}.exe"))]);
        }
        assert!(names.known.len() <= MOST_KEPT);
        assert_eq!(names.display_name(&player.executable_path, "player"), "Example Player", "an app that still runs is kept");
    }

    #[test]
    fn version_details_are_read_from_a_real_file() {
        let windows = std::env::var("SystemRoot").unwrap();
        assert!(file_description(&format!(r"{windows}\System32\kernel32.dll")).is_some());
        assert_eq!(file_description(&format!(r"{windows}\System32\no-such-program.exe")), None);
        assert_eq!(file_description(&format!(r"{windows}\win.ini")), None, "a file without version details");
    }
}
