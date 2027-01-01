//! Update installation. VineMix checks the signed download, saves the
//! workspace, stops its engine and hands over in the open: the installed app
//! starts the downloaded Setup, the standalone app puts the new EXE in place.
//! There is no helper process, no copy of VineMix run from another folder and
//! no sign-in entry.

pub mod files;
pub mod prune;
pub mod session;
pub mod time;
