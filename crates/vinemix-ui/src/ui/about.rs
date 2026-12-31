//! About VineMix, and Credits and licenses with the notices this build
//! carries.

use crate::ui::widgets::Tip as _;
use eframe::egui::{self, Id, Rect, Sense, Stroke, Ui, Vec2};

use super::dialog::{self, Spec, Variant};
use super::theme::{self, font_size, space, Weight};

pub const REPOSITORY: &str = "https://github.com/GRNFLDco/VineMix";
pub const ATTRIBUTION: &str = "https://vinemix.app/attribution";

const LICENSE: &str = include_str!("../../../../LICENSE");
const ATTRIBUTION_TEXT: &str = include_str!("../../../../ATTRIBUTION.md");
const NOTICES: &str = include_str!("../../../../THIRD_PARTY_NOTICES.md");

/// The embedded distribution notices, by file name.
pub const NOTICE_FILES: [&str; 3] = ["LICENSE", "ATTRIBUTION.md", "THIRD_PARTY_NOTICES.md"];

/// A notice's exact embedded text.
pub fn notice_text(name: &str) -> Option<&'static str> {
    match name {
        "LICENSE" => Some(LICENSE),
        "ATTRIBUTION.md" => Some(ATTRIBUTION_TEXT),
        "THIRD_PARTY_NOTICES.md" => Some(NOTICES),
        _ => None,
    }
}

/// What this executable was built from, as recorded when it was compiled
/// (`build.rs`). The release script supplies a verified commit, a digest of
/// every build input and the build time, then checks that the finished
/// executable reports the same values. Any other build reports the commit
/// with a `local` label and no digest.
pub fn build_identity() -> serde_json::Value {
    serde_json::json!({
        "sourceRevision": option_env!("VINEMIX_SOURCE_REVISION"),
        "sourceSnapshotSha256": option_env!("VINEMIX_SOURCE_SNAPSHOT_SHA256"),
        "builtUtc": option_env!("VINEMIX_BUILD_TIMESTAMP"),
        "rustc": option_env!("VINEMIX_RUSTC_VERSION"),
    })
}

/// The title bar and About identify personal builds even when built from a clean commit.
pub(crate) fn display_version() -> &'static str {
    #[cfg(feature = "development-build")]
    {
        static VERSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
            format!("{} · Development build", vinemix_platform::release::DISPLAY_VERSION)
        });
        &VERSION
    }
    #[cfg(not(feature = "development-build"))]
    { vinemix_platform::release::DISPLAY_VERSION }
}

/// Version and build information for bug reports.
pub fn full_information() -> String {
    let revision = option_env!("VINEMIX_SOURCE_REVISION").unwrap_or("unavailable");
    let build = match option_env!("VINEMIX_SOURCE_REVISION") {
        Some(revision) => format!("{}+{revision}", vinemix_platform::release::VERSION),
        None => vinemix_platform::release::VERSION.to_owned(),
    };
    let platform = match std::env::consts::ARCH {
        "x86_64" => "X64",
        "aarch64" => "Arm64",
        "x86" => "X86",
        other => other,
    };
    format!(
        "VineMix {}
Release: {}
File version: {}
Build: {build}
Source revision: {revision}
Source snapshot SHA-256: {}
Built at (UTC): {}
Configuration: {}
Distribution: {}
Platform: Windows {platform}
Rust: {}",
        display_version(),
        vinemix_platform::release::VERSION,
        vinemix_platform::release::NUMERIC_VERSION,
        option_env!("VINEMIX_SOURCE_SNAPSHOT_SHA256").unwrap_or("unavailable"),
        option_env!("VINEMIX_BUILD_TIMESTAMP").unwrap_or("unavailable"),
        if cfg!(debug_assertions) { "Debug" } else { "Release" },
        crate::runtime::build_mode(),
        option_env!("VINEMIX_RUSTC_VERSION").unwrap_or("stable"),
    )
}

/// The short commit and any label after it (`a1b2c3d-local`), or `None`
/// when the build recorded no revision.
fn short_revision() -> Option<String> {
    let revision = option_env!("VINEMIX_SOURCE_REVISION")?;
    let commit = revision.get(..40).filter(|c| c.bytes().all(|b| b.is_ascii_hexdigit()));
    Some(match commit {
        Some(commit) => format!("{}{}", &commit[..7], &revision[40..]),
        None => revision.to_owned(),
    })
}

/// "Windows x64" and the like.
fn platform() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "Windows x64",
        "aarch64" => "Windows Arm64",
        "x86" => "Windows x86",
        _ => "Windows",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutAction {
    None,
    Close,
    Credits,
    Updates,
}

/// About while it is open.
#[derive(Clone, Copy, Debug, Default)]
pub struct AboutState {
    /// When version information was copied: the button reads Copied for two
    /// seconds.
    pub(super) copied_at: Option<f64>,
    details: bool,
}

const COPIED_SECONDS: f64 = 2.0;

/// About VineMix: identity, version and update state first, build details on
/// request, then credit and links. `update` is the update line and the label
/// of its link (`UpdatesUi::about_line`). The complete build report stays
/// one click away on the clipboard for bug reports.
pub fn show_about(ui: &mut Ui, area: Rect, state: &mut AboutState, wordmark: &mut super::brand::Wordmark, update: &(String, &'static str)) -> AboutAction {
    let mut action = AboutAction::None;
    let now = ui.input(|i| i.time);
    let copied = match state.copied_at {
        Some(at) if now - at < COPIED_SECONDS => {
            ui.ctx().request_repaint_after_secs((COPIED_SECONDS - (now - at)) as f32);
            true
        }
        _ => {
            state.copied_at = None;
            false
        }
    };
    let caption = font_size::CAPTION;
    let mut details = state.details;
    let mut copy = false;
    let closed = dialog::show(
        ui,
        area,
        Spec::new("about", dialog::SMALL),
        |ui| {
            let (mark, _) = ui.allocate_exact_size(Vec2::new(148.0, 28.0), Sense::hover());
            wordmark.paint(ui, mark, theme::text());
            dialog::subtitle(ui, "Local audio routing");
            ui.add_space(space::L);
            dialog::text(ui, &format!("Version {}", display_version()), font_size::BODY, Weight::Regular, theme::text(), None);
            ui.add_space(space::XS);
            dialog::inline_row(ui, |ui| {
                dialog::inline_text(ui, &update.0, caption, theme::muted());
                dialog::inline_text(ui, "  ·  ", caption, theme::muted());
                if dialog::link(ui, update.1, caption).tip("Opens Updates.").clicked() {
                    action = AboutAction::Updates;
                }
            });
            ui.add_space(space::XS);
            dialog::text(ui, &format!("{} · {}", crate::runtime::build_mode(), platform()), caption, Weight::Regular, theme::muted(), None);
            ui.add_space(space::L);
            if dialog::disclosure(ui, Id::unique("about-details"), "Build details", &mut details) {
                dialog::invalidate(ui.ctx(), "about");
            }
            if details {
                ui.add_space(space::S);
                let built = option_env!("VINEMIX_BUILD_TIMESTAMP").and_then(crate::update::model::UtcTime::parse).map(|t| t.local_date());
                let rust = option_env!("VINEMIX_RUSTC_VERSION").map(|v| v.split_whitespace().next().unwrap_or(v).to_owned());
                let mut rows = vec![
                    ("Revision", short_revision().unwrap_or_else(|| "Not recorded".into()), option_env!("VINEMIX_SOURCE_REVISION")),
                    ("Built", built.unwrap_or_else(|| "Not recorded".into()), None),
                    ("Rust", rust.unwrap_or_else(|| "Not recorded".into()), None),
                ];
                if cfg!(debug_assertions) {
                    rows.push(("Configuration", "Debug".into(), None));
                }
                for (label, value, full) in rows {
                    let height = 18.0;
                    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
                    let painter = ui.painter();
                    painter.text(egui::pos2(row.left() + space::L, row.center().y), egui::Align2::LEFT_CENTER, label, theme::font(caption, Weight::Regular), theme::muted());
                    let shown = painter.text(egui::pos2(row.left() + space::L + 96.0, row.center().y), egui::Align2::LEFT_CENTER, &value, theme::font(font_size::MONO, Weight::Mono), theme::text());
                    if let Some(full) = full {
                        let _ = ui.interact(shown, Id::unique(("about-detail", label)), Sense::hover()).tip(full);
                    }
                    ui.add_space(space::XXS);
                }
            }
            ui.add_space(space::L);
            let top = ui.cursor().top();
            ui.painter().hline(ui.max_rect().x_range(), top + 0.5, Stroke::new(1.0, theme::border()));
            ui.add_space(1.0 + space::M);
            dialog::text(ui, "By GRNFLDco · MIT license", caption, Weight::Regular, theme::muted(), None);
            ui.add_space(space::XS);
            dialog::inline_row(ui, |ui| {
                if dialog::link(ui, "Website", font_size::BODY).tip(super::app::WEBSITE).clicked() {
                    let _ = crate::platform::shell_open(super::app::WEBSITE);
                }
                dialog::inline_text(ui, "  ·  ", font_size::BODY, theme::muted());
                if dialog::link(ui, "Source code", font_size::BODY).tip(REPOSITORY).clicked() {
                    let _ = crate::platform::shell_open(REPOSITORY);
                }
                dialog::inline_text(ui, "  ·  ", font_size::BODY, theme::muted());
                if dialog::link(ui, "Credits and licenses", font_size::BODY)
                    .tip("Read the MIT license, attribution policy and third-party notices offline.")
                    .clicked()
                {
                    action = AboutAction::Credits;
                }
            });
        },
        |ui| {
            let label = if copied { "Copied" } else { "Copy version info" };
            if dialog::button_with_id(ui, Id::unique("about-copy"), label, "Copy version info", Variant::Secondary, true)
                .tip("Copies the full version and build details for a bug report.")
                .clicked()
            {
                copy = true;
            }
        },
    );
    state.details = details;
    if copy {
        ui.ctx().copy_text(full_information());
        state.copied_at = Some(now);
    }
    if action == AboutAction::None && closed {
        AboutAction::Close
    } else {
        action
    }
}

/// Markdown simplified for plain reading.
pub fn display_text(name: &str) -> String {
    let source = match name {
        "LICENSE" => return LICENSE.to_owned(),
        "ATTRIBUTION.md" => ATTRIBUTION_TEXT,
        _ => NOTICES,
    };
    let mut lines: Vec<String> = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            continue;
        }
        let mut text = line.to_owned();
        let hashes = text.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && text[hashes..].starts_with(' ') {
            text = text[hashes..].trim_start().to_owned();
        }
        if let Some(rest) = text.strip_prefix("> ") {
            text = rest.to_owned();
        } else if let Some(rest) = text.strip_prefix('>') {
            text = rest.to_owned();
        }
        // [label](url) → label (url)
        let mut out = String::new();
        let mut rest = text.as_str();
        while let Some(start) = rest.find('[') {
            let Some(close) = rest[start..].find("](") else { break };
            let label_end = start + close;
            let Some(url_end) = rest[label_end + 2..].find(')') else { break };
            out.push_str(&rest[..start]);
            out.push_str(&rest[start + 1..label_end]);
            out.push_str(" (");
            out.push_str(&rest[label_end + 2..label_end + 2 + url_end]);
            out.push(')');
            rest = &rest[label_end + 2 + url_end + 1..];
        }
        out.push_str(rest);
        text = out.replace('`', "");
        if text.trim_start().starts_with('|') {
            let inner = text.trim().trim_matches('|');
            if inner.chars().all(|c| matches!(c, ' ' | ':' | '|' | '-')) {
                continue;
            }
            for cell in inner.split('|') {
                lines.push(cell.trim().to_owned());
            }
            lines.push(String::new());
            continue;
        }
        lines.push(text);
    }
    // Join soft-wrapped paragraph lines.
    let mut joined: Vec<String> = Vec::new();
    for line in lines {
        let continues = !line.is_empty() && !line.starts_with('-') && !line.starts_with('|');
        match joined.last_mut() {
            Some(previous) if continues && !previous.is_empty() && !previous.starts_with('-') => {
                previous.push(' ');
                previous.push_str(&line);
            }
            _ => joined.push(line),
        }
    }
    joined.join("\n").trim().to_owned()
}

/// Credits and licenses; returns true when closed.
pub fn show_credits(ui: &mut Ui, area: Rect, selected: &mut usize) -> bool {
    let spec = Spec { height: Some(680.0), ..Spec::new("credits", dialog::LARGE) };
    dialog::show(
        ui,
        area,
        spec,
        |ui| {
            dialog::heading(ui, "Credits and licenses");
            dialog::subtitle(ui, "These notices are included with VineMix and can be read offline.");
            ui.add_space(space::M);
            dialog::inline_row(ui, |ui| {
                for (index, (label, url)) in [("Website", super::app::WEBSITE), ("Source code", REPOSITORY), ("Attribution online", ATTRIBUTION)].into_iter().enumerate() {
                    if index > 0 {
                        dialog::inline_text(ui, "  ·  ", font_size::BODY, theme::muted());
                    }
                    if dialog::link(ui, label, font_size::BODY).tip(url).clicked() {
                        let _ = crate::platform::shell_open(url);
                    }
                }
            });
            ui.add_space(space::L);
            dialog::tabs(ui, Id::unique("vinemix-notice"), &["MIT license", "Attribution policy", "Third-party notices"], selected);
            ui.add_space(space::M);
            let file = NOTICE_FILES[*selected];
            let text = display_text(file);
            let body = Rect::from_min_max(ui.cursor().min, ui.max_rect().right_bottom());
            ui.painter().rect(body, theme::RADIUS_CONTROL, theme::well(), Stroke::new(1.0, theme::border()), egui::StrokeKind::Inside);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(1.0 + space::M)));
            dialog::text_scroll_style(&mut inner);
            egui::ScrollArea::vertical().auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).id_salt(file).show(&mut inner, |ui| {
                dialog::selectable(ui, &text, font_size::BODY, theme::text());
            });
            ui.advance_cursor_after_rect(body);
        },
        |_| {},
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn notices_render() {
        let text = super::display_text("ATTRIBUTION.md");
        assert!(text.contains("Crediting VineMix"));
        assert!(!text.contains("]("));
        assert!(super::display_text("LICENSE").starts_with("MIT License"));
    }

    /// Only the release script may report a bare commit hash: it is the one
    /// build that checked the source tree against what was compiled, and it
    /// always supplies the input digest too. Every other build, this test
    /// run included, is labelled `local` (RUST-REV-023).
    #[test]
    fn a_build_without_a_verified_source_snapshot_says_it_is_local() {
        let identity = super::build_identity();
        let text = super::full_information();
        let revision = text.lines().find_map(|line| line.strip_prefix("Source revision: ")).expect("the revision line");
        match identity["sourceRevision"].as_str() {
            None => assert_eq!(revision, "unavailable"),
            Some(embedded) => {
                assert_eq!(revision, embedded);
                let commit = &embedded[..embedded.len().min(40)];
                assert!(embedded.len() >= 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "{embedded}");
                if identity["sourceSnapshotSha256"].is_null() {
                    assert!(embedded[40..].starts_with("-local"), "an unverified build claimed the plain revision {embedded}");
                    assert!(text.contains("Source snapshot SHA-256: unavailable"));
                } else {
                    assert!(matches!(&embedded[40..], "" | "-dirty"), "{embedded}");
                }
            }
        }
        let compiler = text.lines().find_map(|line| line.strip_prefix("Rust: ")).expect("the compiler line");
        assert!(compiler.chars().next().is_some_and(|c| c.is_ascii_digit()), "the compiler version is recorded: {compiler}");
    }
}
