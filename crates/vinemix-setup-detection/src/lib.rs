//! Read-only detection for Setup, run as `VineMix.Engine.exe --setup-detect`.
//! It never installs or removes drivers, changes devices, terminates
//! processes or changes settings; it writes only the requested INI report.
//!
//! ```text
//! VineMix.Engine.exe --setup-detect --output <file> [--install-dir <directory>]
//! VineMix.Engine.exe --setup-self-test
//! ```
//!
//! Exit codes: 0 complete detection, 2 conservative partial detection (the
//! INI is still written), 1 invalid arguments or a failed report.
//!
//! Until 0.7.1 this was a program of its own, `VineMix.SetupHelper.exe`.

#![cfg(windows)]

mod detect;
mod inf;
mod policy;

use std::path::PathBuf;
use std::process::ExitCode;

use policy::{DriverFamily, DriverResult};

fn usage() -> ExitCode {
    eprintln!("Usage: VineMix.Engine --setup-detect --output <file> [--install-dir <directory>]");
    ExitCode::from(1)
}

/// Printable ASCII only: values can never inject INI lines.
pub fn sanitize(value: &str) -> String {
    value.chars().map(|c| if (' '..='~').contains(&c) { c } else { ' ' }).collect()
}

fn write(text: &mut String, key: &str, value: &str) {
    text.push_str(key);
    text.push('=');
    text.push_str(&sanitize(value));
    text.push_str("\r\n");
}

fn flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

fn write_driver(text: &mut String, section: &str, result: &DriverResult) {
    text.push_str(&format!("[{section}]\r\n"));
    write(text, "DetectSucceeded", flag(result.succeeded));
    write(text, "Installed", flag(result.installed));
    write(text, "State", &result.state);
    write(text, "Detail", &result.detail);
    write(text, "Version", &result.version);
}

/// Checks the detection and path rules against made-up evidence.
pub fn self_test() -> ExitCode {
    finish(policy::self_tests().map(|checks| {
        println!("PASS: {checks} setup detection checks. No devices or running processes changed.");
        ExitCode::SUCCESS
    }))
}

/// Writes the report `arguments` ask for.
pub fn detect(arguments: &[String]) -> ExitCode {
    finish(run(arguments))
}

fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let (mut output, mut install_directory): (Option<PathBuf>, Option<PathBuf>) = (None, None);
    let mut index = 0;
    while index < arguments.len() {
        if index + 1 >= arguments.len() {
            return Ok(usage());
        }
        match arguments[index].as_str() {
            "--output" if output.is_none() => output = Some(PathBuf::from(&arguments[index + 1])),
            "--install-dir" if install_directory.is_none() => {
                install_directory = Some(std::path::absolute(&arguments[index + 1]).map_err(|e| e.to_string())?);
            }
            _ => return Ok(usage()),
        }
        index += 2;
    }
    let Some(output) = output.filter(|o| !o.as_os_str().is_empty()) else { return Ok(usage()) };
    let devices = detect::read_devices();
    let packages = detect::read_packages();
    let vb = policy::evaluate(DriverFamily::VBCable, &devices, &packages);
    let vac = policy::evaluate(DriverFamily::Vac, &devices, &packages);
    let application = detect::read_application(install_directory.as_deref())?;
    let mut text = String::from("; VineMix read-only setup detection. No devices or processes were changed.\r\n");
    write_driver(&mut text, "VBCable", &vb);
    write_driver(&mut text, "VAC", &vac);
    text.push_str("[Application]\r\n");
    write(&mut text, "DetectSucceeded", flag(application.succeeded));
    write(&mut text, "Running", flag(application.running));
    write(&mut text, "RunningInstalled", flag(application.running_installed));
    write(&mut text, "InstallPathSafe", flag(application.install_path_safe));
    write(&mut text, "State", if application.running { "Running" } else if application.succeeded { "Stopped" } else { "DetectionFailed" });
    write(&mut text, "Detail", &application.detail);
    let destination = std::path::absolute(&output).map_err(|e| e.to_string())?;
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    write_report(&destination, &text).map_err(|e| e.to_string())?;
    Ok(if vb.succeeded && vac.succeeded && application.succeeded { ExitCode::SUCCESS } else { ExitCode::from(2) })
}

fn report_temporary(destination: &std::path::Path) -> PathBuf {
    PathBuf::from(format!("{}.{}.tmp", destination.display(), std::process::id()))
}

fn write_report(destination: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let temporary = report_temporary(destination);
    // The name is predictable. `create_new` refuses a file or link already
    // there instead of writing through it; that file is then left alone.
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let written = file.write_all(text.as_bytes());
    drop(file);
    let written = written.and_then(|()| std::fs::rename(&temporary, destination));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

fn finish(result: Result<ExitCode, String>) -> ExitCode {
    match result {
        Ok(code) => code,
        Err(error) => {
            // A detection failure must never become permission to install a second driver.
            eprintln!("Setup detection could not finish ({error}).");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// N-30: a file already at the report's temporary name is neither
    /// written through nor removed, and no report is produced from it.
    #[test]
    fn the_report_never_writes_through_an_existing_temporary_file() {
        let directory = std::env::temp_dir().join(format!("vinemix-setup-detection-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let destination = directory.join("detect.ini");
        write_report(&destination, "[VBCable]\r\n").unwrap();
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "[VBCable]\r\n");
        assert!(!report_temporary(&destination).exists());

        std::fs::write(report_temporary(&destination), b"planted").unwrap();
        let error = write_report(&destination, "[VAC]\r\n").unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(report_temporary(&destination)).unwrap(), b"planted");
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "[VBCable]\r\n");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
