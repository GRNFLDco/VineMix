//! Installing a verified download and telling the user, at the next start,
//! when an update did not finish.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::files;
use crate::link::EngineLink;
use crate::platform;

/// The update that was last handed over. Removed by the next start.
pub(crate) const ATTEMPT: &str = "attempt.json";
/// The mutex a running VineMix Setup holds (`SetupMutex` in `VineMix.iss`).
const SETUP_MUTEX: &str = r"Local\VineMix.Setup";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Attempt {
    from: String,
    to: String,
    standalone: bool,
}

/// `%LOCALAPPDATA%\VineMix\updates`.
pub fn root() -> PathBuf {
    crate::paths::data_directory().join("updates")
}

/// What a start does about an earlier update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    /// Nothing to say: no update was under way, or it worked.
    Clear,
    /// Setup is replacing the program right now and will open it afterwards.
    Installing,
    /// The earlier version is still the one running.
    Unfinished(String),
}

/// Read at every ordinary start. An update record never stops VineMix from
/// opening: the worst one can do is show a message.
/// `reopened`: Setup or the previous standalone EXE started this process.
pub fn pending(reopened: bool) -> Pending {
    // Development instances never install updates.
    if vinemix_platform::development_instance().is_some() {
        return Pending::Clear;
    }
    settle(&root(), vinemix_platform::release::VERSION, !reopened && platform::mutex_exists(SETUP_MUTEX))
}

fn settle(root: &Path, running: &str, installing: bool) -> Pending {
    let path = root.join(ATTEMPT);
    if !path.exists() {
        return Pending::Clear;
    }
    let attempt: Option<Attempt> = files::read_json(&path, 64 * 1024).ok();
    if installing && attempt.as_ref().is_some_and(|attempt| attempt.to != running) {
        return Pending::Installing;
    }
    let _ = std::fs::remove_file(&path);
    match attempt {
        Some(attempt) if attempt.from == running && attempt.to != running => Pending::Unfinished(format!(
            "The update to VineMix {} did not finish, so you still have {running}. Your workspace and settings are unchanged. Try again from About & updates, or download it from the VineMix website.",
            attempt.to
        )),
        _ => Pending::Clear,
    }
}

/// Waits for the process that started this one to close, so that two copies
/// never run at once. An ID of zero, or one that has already gone, is fine.
pub fn wait_for_previous(pid: u32) {
    if pid != 0 && let Some(process) = platform::Process::open(pid) {
        process.wait(Duration::from_secs(30));
    }
}

/// Installs a verified download. On success the engine has stopped and the
/// caller closes the window; on failure this version carries on.
pub fn install(link: &Arc<EngineLink>, download: &vinemix_update::Downloaded, offer: &vinemix_update::Offer) -> Result<(), String> {
    let snapshot = link.prepare_for_update()?;
    let result = (|| -> Result<(), String> {
        if snapshot.engine_pid == 0 {
            return Err("The audio engine could not be confirmed for updating.".into());
        }
        let application = std::env::current_exe().map_err(|e| format!("The VineMix folder could not be found. {e}"))?;
        // Held open so the checked file cannot be changed before it is used.
        let _held = hold(&download.file)?;
        files::verify_asset(&download.file, &download.asset)?;
        let root = root();
        files::create_private_directory(&root)?;
        let standalone = crate::runtime::standalone();
        // Writing the new EXE beside this one comes before audio stops: a
        // full disk or a read-only folder leaves the session untouched.
        let replacement = standalone.then(|| Replacement::stage(&application, &download.file, &download.asset)).transpose()?;
        let attempt = Attempt { from: vinemix_platform::release::VERSION.into(), to: offer.manifest.version.clone(), standalone };
        files::write_json(&root.join(ATTEMPT), &attempt)?;
        let handed_over = link.shutdown_for_update(&snapshot).and_then(|()| match &replacement {
            Some(replacement) => replacement.put_in_place().and_then(|()| {
                open_standalone(&application).inspect_err(|_| replacement.put_back())
            }),
            None => start_setup(&download.file, &application, &root),
        });
        if handed_over.is_err() {
            let _ = std::fs::remove_file(root.join(ATTEMPT));
        }
        handed_over
    })();
    if result.is_err() {
        link.resume_after_update_preparation();
    }
    result
}

/// Opens a file so that others can read and run it but not write, rename or
/// delete it.
fn hold(path: &Path) -> Result<File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    files::no_reparse(path)?;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).map_err(|e| format!("The downloaded update could not be opened. {e}"))
}

/// Setup's options for an update. `/UPDATE=1` makes it wait for VineMix to
/// close and open it again afterwards, whether or not the files were replaced.
fn setup_arguments(directory: &Path, root: &Path) -> Vec<String> {
    vec![
        "/SILENT".into(),
        "/SUPPRESSMSGBOXES".into(),
        "/NORESTART".into(),
        "/ACCEPTTERMS=1".into(),
        "/DRIVERS=none".into(),
        "/UPDATE=1".into(),
        format!("/DIR={}", directory.display()),
        format!("/LOG={}", root.join("setup.log").display()),
    ]
}

fn start_setup(setup: &Path, application: &Path, root: &Path) -> Result<(), String> {
    let directory = application.parent().ok_or("The VineMix folder could not be found.")?;
    let process = platform::launch(setup, &setup_arguments(directory, root), directory).map_err(|e| format!("Setup could not be started. {e}"))?;
    // Setup waits for this window to close. One that has already gone refused
    // to run or was stopped.
    if process.wait(Duration::from_secs(2)) {
        return Err("Setup closed before it could install the update. Download it from the VineMix website and run it yourself.".into());
    }
    Ok(())
}

/// The standalone EXE, the new one staged beside it, and the name the old one
/// has until the new one has started.
#[derive(Clone, Debug)]
struct Replacement {
    application: PathBuf,
    staged: PathBuf,
    previous: PathBuf,
}

/// `VineMix.previous.exe` beside `VineMix.exe`: still a program the user can
/// open if the new one does not work.
pub(crate) fn previous_standalone(application: &Path) -> PathBuf {
    application.with_extension("previous.exe")
}

impl Replacement {
    fn stage(application: &Path, source: &Path, asset: &vinemix_update::Asset) -> Result<Self, String> {
        files::no_reparse(application)?;
        let replacement = Self { application: application.to_path_buf(), staged: application.with_extension("update"), previous: previous_standalone(application) };
        for leftover in [&replacement.staged, &replacement.previous] {
            if leftover.exists() {
                std::fs::remove_file(leftover).map_err(|e| format!("{} could not be replaced. {e}", leftover.display()))?;
            }
        }
        files::copy_checked(source, &replacement.staged, asset.size, &asset.sha256).inspect_err(|_| {
            let _ = std::fs::remove_file(&replacement.staged);
        })?;
        Ok(replacement)
    }

    fn put_in_place(&self) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("The new VineMix file could not be put in place. {e}");
        std::fs::rename(&self.application, &self.previous).map_err(|e| {
            let _ = std::fs::remove_file(&self.staged);
            failed(e)
        })?;
        std::fs::rename(&self.staged, &self.application).map_err(|e| {
            self.put_back();
            failed(e)
        })
    }

    /// Gives this version its name back.
    fn put_back(&self) {
        if self.previous.exists() {
            let _ = std::fs::remove_file(&self.application);
            let _ = std::fs::rename(&self.previous, &self.application);
        }
        let _ = std::fs::remove_file(&self.staged);
    }
}

/// Opens the new standalone EXE the way a double-click would and waits until
/// Windows shows it running.
fn open_standalone(application: &Path) -> Result<(), String> {
    let directory = application.parent().ok_or("The VineMix folder could not be found.")?;
    let name = application.file_name().ok_or("The VineMix file could not be found.")?.to_string_lossy().into_owned();
    let own = platform::current_process_id();
    let arguments = ["--after-update".to_owned(), own.to_string()];
    platform::open_from_shell(application, &arguments, directory).map_err(|e| format!("The new version could not be opened. {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        let running = platform::processes_named(&name).into_iter().filter(|pid| *pid != own).any(|pid| {
            platform::Process::open(pid).and_then(|process| process.image_path()).is_some_and(|image| files::same_path(&image, application))
        });
        if running {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("The new version did not open.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("vinemix-session-{name}-{}", platform::random_hex_id()));
        files::create_private_directory(&root).unwrap();
        root
    }

    fn record(root: &Path, from: &str, to: &str) {
        files::write_json(&root.join(ATTEMPT), &Attempt { from: from.into(), to: to.into(), standalone: false }).unwrap();
    }

    /// ISSUE-075: whatever an earlier update left behind, VineMix opens.
    #[test]
    fn an_unfinished_update_is_reported_once_and_never_blocks_a_start() {
        let root = folder("settle");
        assert_eq!(settle(&root, "0.7.2", false), Pending::Clear);

        record(&root, "0.7.2", "0.7.3");
        let Pending::Unfinished(message) = settle(&root, "0.7.2", false) else { panic!("the update did not happen") };
        assert!(message.contains("0.7.3") && message.contains("still have 0.7.2"), "{message}");
        assert_eq!(settle(&root, "0.7.2", false), Pending::Clear, "said once");

        record(&root, "0.7.2", "0.7.3");
        assert_eq!(settle(&root, "0.7.3", false), Pending::Clear, "the update worked");
        assert!(!root.join(ATTEMPT).exists());

        // A later version installed by hand.
        record(&root, "0.7.2", "0.7.3");
        assert_eq!(settle(&root, "0.8.0", false), Pending::Clear);

        // While Setup runs, the old program steps aside; the new one opens.
        record(&root, "0.7.2", "0.7.3");
        assert_eq!(settle(&root, "0.7.2", true), Pending::Installing);
        assert_eq!(settle(&root, "0.7.3", true), Pending::Clear);

        // Damaged records, and the folders the 0.7.1 updater left.
        files::write_bytes(&root.join(ATTEMPT), b"{ not json").unwrap();
        files::create_private_directory(&root.join(platform::random_hex_id())).unwrap();
        for installing in [true, false] {
            assert_eq!(settle(&root, "0.7.2", installing), Pending::Clear);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    fn asset(bytes: &[u8]) -> vinemix_update::Asset {
        let sha256 = vinemix_update::crypto::hex(&vinemix_update::crypto::sha256(bytes).unwrap());
        vinemix_update::Asset { file_name: "new.exe".into(), url: String::new(), size: bytes.len() as u64, sha256 }
    }

    #[test]
    fn a_standalone_exe_is_replaced_in_place_and_can_be_put_back() {
        let root = folder("standalone");
        let application = root.join("VineMix-Standalone.exe");
        let source = root.join("download.exe");
        std::fs::write(&application, b"old").unwrap();
        std::fs::write(&source, b"new").unwrap();
        // Left by an earlier attempt.
        std::fs::write(previous_standalone(&application), b"older").unwrap();

        let replacement = Replacement::stage(&application, &source, &asset(b"new")).unwrap();
        assert_eq!(std::fs::read(&application).unwrap(), b"old", "staging changes nothing");
        replacement.put_in_place().unwrap();
        assert_eq!(std::fs::read(&application).unwrap(), b"new");
        assert_eq!(std::fs::read(root.join("VineMix-Standalone.previous.exe")).unwrap(), b"old");
        replacement.put_back();
        assert_eq!(std::fs::read(&application).unwrap(), b"old");
        assert!(!previous_standalone(&application).exists() && !replacement.staged.exists());

        // A download that is not the signed file is never put in place.
        assert!(Replacement::stage(&application, &source, &asset(b"something else")).is_err());
        assert_eq!(std::fs::read(&application).unwrap(), b"old");
        assert!(!replacement.staged.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_checked_download_cannot_be_changed_while_it_is_held() {
        let root = folder("held");
        let file = root.join("setup.exe");
        std::fs::write(&file, b"checked").unwrap();
        let held = hold(&file).unwrap();
        files::verify_asset(&file, &asset(b"checked")).unwrap();
        assert!(std::fs::write(&file, b"changed").is_err());
        assert!(std::fs::remove_file(&file).is_err() && std::fs::rename(&file, root.join("other.exe")).is_err());
        drop(held);
        assert!(std::fs::write(&file, b"changed").is_ok());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn setup_is_asked_to_wait_and_reopen_and_never_to_install_drivers() {
        let arguments = setup_arguments(Path::new(r"C:\Apps\Vine Mix"), Path::new(r"C:\Data\updates"));
        for expected in ["/SILENT", "/UPDATE=1", "/DRIVERS=none", "/NORESTART", r"/DIR=C:\Apps\Vine Mix", r"/LOG=C:\Data\updates\setup.log"] {
            assert!(arguments.iter().any(|argument| argument == expected), "{expected}");
        }
        // Progress stays visible: an update is not installed behind the user's back.
        assert!(!arguments.iter().any(|argument| argument == "/VERYSILENT"));
    }
}
