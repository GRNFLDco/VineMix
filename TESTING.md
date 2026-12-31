# VineMix testing

Use [the Rust build guide](docs/RUST_BUILD.md) to prepare the pinned compiler,
Windows target and reference sources, then run `scripts/verify-rust.ps1`.
Release candidates require every gate, including parity, Clippy and the
cross-language update serializer checks. Keep the verification report with
the exact source commit and candidate hashes.

On a disposable Windows installation, qualify both the previous published Setup
and standalone distributions against the new signed update. Follow the
[delivered update procedure](docs/UPDATE_RELEASES.md#qualify-a-delivered-update)
for discovery, saved-workspace continuity, audio, interrupted handoffs, rollback
and a second launch.
Hardware, installed upgrade and listening checks need separate evidence.

Results for a release are added here once its published downloads have been
checked.
