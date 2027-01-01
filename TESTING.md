# VineMix testing

Use [the Rust build guide](docs/RUST_BUILD.md) to prepare the pinned compiler,
Windows target and reference sources, then run `scripts/verify-rust.ps1`.
Release candidates require every gate, including parity and Clippy. Keep the verification report with
the exact source commit and candidate hashes.

On a disposable Windows installation, qualify both the previous published Setup
and standalone distributions against the new signed update. Follow the
[delivered update procedure](docs/UPDATE_RELEASES.md#qualify-a-delivered-update)
for discovery, saved-workspace continuity, audio, interrupted handoffs, rollback
and a second launch.
Hardware, installed upgrade and listening checks need separate evidence.

Results for a release are added here once its published downloads have been
checked.

For 0.7.2, all 609 qualifying Rust tests passed on the release commit `8122e6d`,
with 20 expected ignores across 32 suites, and so did the lint gate, the parity
comparisons and the
[Windows checks on GitHub](https://github.com/GRNFLDco/VineMix/actions/runs/53101821573).
There are fewer tests than in 0.7.1 because the old updater and its tests are gone.
The released Setup passed all 203 installer checks, including an update that waits
for the running copy and opens it again. It upgraded a published 0.7.1 Setup
installation in an isolated folder: all 24 payload files matched the build and the
upgraded app passed its smoke check. It also replaced an installed 0.7.1 in daily
use; see [ISSUE-075](docs/KNOWN_ISSUES.md#issue-075).

After publication on 1 January 2027, the 0.7.2 downloads matched the staged files
by SHA-256. The update code found 0.7.2 and verified its signature when given
version 0.7.1, and reported 0.7.2 as up to date. The 0.7.1 update code refused
0.7.2, as intended. A complete update from inside 0.7.2 needs a later release.
VirusTotal results are in [ISSUE-074](docs/KNOWN_ISSUES.md#issue-074).

For 0.7.1, all 629 qualifying Rust tests passed on the release commit `815a130`,
with 22 expected ignores across 32 suites, and so did the lint gate, the parity
comparisons, the 0.5 update-record cross-check and the
[Windows checks on GitHub](https://github.com/GRNFLDco/VineMix/actions/runs/52972181718).
The released Setup passed all 199 installer checks and upgraded a published 0.7.0
Setup installation in an isolated folder: all 25 installed files matched the build
and the upgraded app passed its smoke check.

After publication on 31 December 2026, the 0.7.1 downloads matched the staged files
by SHA-256. The update code found 0.7.1 and verified its signature when given
version 0.7.0, and reported 0.7.1 as up to date. A complete update from inside an
installed 0.7.0 is now possible and has not been run. On 31 December one VirusTotal
engine flagged each package. Microsoft has since removed its detection of the standalone
EXE; see [ISSUE-074](docs/KNOWN_ISSUES.md#issue-074).

For 0.7.0, all 629 qualifying Rust tests passed on the release commit `268031e`,
with 22 expected ignores across 32 suites. The lint gate, the parity comparisons
and the 0.5 update-record cross-check passed too, and so did the
[Windows checks on GitHub](https://github.com/GRNFLDco/VineMix/actions/runs/52909904619).
The released Setup passed all 199 installer checks. It also upgraded a published
0.6.3 Setup installation in an isolated folder: all 25 installed files matched
the build and the upgraded app passed its smoke check.

After publication on 31 December 2026, all five GitHub downloads matched the
staged files by SHA-256. The 0.7.0 update code found the release and verified its
signature when given version 0.6.3, and reported 0.7.0 as up to date. A complete
update from inside an installed 0.7.0 needed a later release. See [ISSUE-007](docs/KNOWN_ISSUES.md#issue-007).
