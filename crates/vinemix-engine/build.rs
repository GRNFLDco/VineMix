//! Embeds the version resource read by release and update checks, and the
//! application icon that Task Manager and the volume mixer show.

include!("../../tools/winres.rs");

fn main() {
    winres::embed("VineMix audio engine", "VineMix.Engine", "VineMix.Engine.exe", Some("../vinemix-ui/assets/branding/app.ico"), false);
}
