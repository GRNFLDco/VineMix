# Preparing signed update releases

The updater reads GitHub releases from `GRNFLDco/VineMix`, using tags `v<version>`.
Each release carries notes, checksums, matching source and signed update
metadata. The updater uses anonymous requests and never embeds a repository
credential. This preparation tool itself does not upload, change visibility, install a candidate or restart the application/audio engine.

The updater finds the repository by its permanent GitHub number (`REPOSITORY_ID`
in `crates/vinemix-update/src/lib.rs`), and takes
download addresses from the release it finds there. Renaming the account or the
repository does not stop it.
0.7.0 is the first version with the present number; earlier versions cannot find
this repository. See [ISSUE-073](KNOWN_ISSUES.md#issue-073).
Deleting and recreating the repository changes its number and would cut off
every version.

Build Setup and standalone candidates together with `build-rust-release.ps1`
from a clean checkout and the authoritative `release.json` (see
[RUST_BUILD.md](RUST_BUILD.md)). Keep its `VineMix-<version>-build-receipt.json`.
Write concise UTF-8 release notes.

Each executable's textual Windows `FileVersion` must be the four-part
`numericVersion`, matching its fixed resource fields; `ProductVersion` retains
the semantic release version. Already-shipped update workers parse that text.
`build-rust-release.ps1` and `verify-installer.ps1` (through
`assert-release-file-version.ps1`) enforce this contract on actual binaries;
regression fixtures run with `test-release-file-version.ps1`. A valid manifest/signature or matching `--version`
output alone does not establish updater compatibility.

Use PowerShell 7.3 or later:

```powershell
./scripts/prepare-update-release.ps1 `
  -InstallerPath '<candidate>/VineMix-<version>-Setup-x64.exe' `
  -StandalonePath '<standalone>/VineMix-<version>-Standalone-x64.exe' `
  -PrivateKeyPath '<private signing directory>/updates-key.pem' `
  -RustReceiptPath '<candidate>/VineMix-<version>-build-receipt.json' `
  -NotesPath '<private preparation directory>/release-notes.txt' `
  -OutputDirectory '<new release staging directory>'
```

The key must remain outside the checkout and output directory. It must match
exactly one RSA public key in `updates/release-trust.json`. Keep private signing
material in private storage owned by and accessible only to the maintainer. The tool
requires RSA3072 or stronger and never copies a private key or raw build receipt
into release output.
Keep a separate protected backup of the signing key. Losing every copy prevents
signing releases trusted by existing builds; replacing trust then requires a
manually supplied build or a planned key rotation signed by a still-trusted key.

Preparation checks package names, embedded product/version metadata, receipt
lengths/hashes, matching source snapshots, and current checkout identity. It
copies the two verified packages into a fresh output directory and creates
`VineMix-<version>-Update-v2.json` with an RSA-PSS/SHA-256 signature over the exact
UTF-8 manifest bytes, stored as Base64 in the envelope. The actual updater parser verifies that envelope.
The fourth output, `preparation-receipt.json`, contains sanitized local provenance;
it is not a release asset. A source change during preparation invalidates the
output metadata, and the candidates must be rebuilt.

Publish the two canonical `.exe` files, the matching `Update-v2.json`, a matching
source ZIP and `SHA256SUMS.txt` together on the same `v<version>` release.
Checksums must cover the two executables, signed update metadata and source ZIP. Mark prereleases consistently with their semantic version. Upload and
publication are separate release operations. Review archive contents, notices,
metadata and privacy before distribution, then verify public discovery/download
and the complete update/rollback flow on isolated installations.

These manifest signatures authenticate package hashes for VineMix. They do not
claim a Windows Authenticode certificate, SmartScreen reputation, or completion
of end-to-end update testing. Never publish a private key or add credentials to
the updater.

## Qualify a delivered update

Test the update from the previous published release to the new one, using the
unmodified packages from GitHub. Open **Settings → Check for updates** in the older version, once with Setup and
once with the standalone EXE. This can only be done after the new release is
published, because the updater reads published releases. The first release this
applies to is the one after 0.7.0. Do not relabel existing files, bypass version
checks or publish a dummy version to get a passing result. Signed metadata
verification and isolated worker tests remain separate evidence.

Use an authorized separate Windows account or machine, with no personal workspace.
`--settings` alone leaves the updater storage, uninstall registration and session
coordination shared with the current user. Retain raw logs and backups outside
the source checkout and record only sanitized results.

For each distribution, retain the old and new executable hashes, versions,
matching source identities, verified release envelope and the actual scenario
outcome:

1. Install or open the exact older delivered client normally. Create a small
   example workspace, deliberately assign available test devices, wait for Saved,
   then quit and reopen to establish its baseline. Record the complete workspace
   and its physical settings path from an open file handle.
2. Use **Check for updates** against the real release channel. Confirm the newer
   version and release notes. **Download update** must retain audio and verify the
   signed artifact. Declining installation must leave the old app usable.
3. Choose **Install and restart**. Confirm a saved final edit, normal UI/engine
   shutdown, unchanged drivers and startup preference, and exactly one replacement
   session. For Setup, check the existing directory and owned uninstall entry;
   for standalone, check that the original launcher path now has the new bytes.
4. Confirm the candidate version, the same physical workspace, routing, effects,
   assignments, positions, camera and preferences. Editing must resume only after
   candidate health commits. Check advancing engine frames and actual audio;
   an inert smoke result or a surviving process is insufficient. Quit and reopen
   again using the original shortcut or launcher.
5. On fresh disposable copies, exercise failed candidate health and interrupted
   handoffs at the supported journal checkpoints. Verify safe rollback reopens
   the exact previous bytes, newer settings remain intact and no process is killed.
   An ambiguous installed-Setup postimage must preserve its backup and request
   manual repair instead of overwriting unfamiliar files. Preserve the observed
   journals and actual failure evidence; do not simulate success by writing health
   markers from a fixture.

Leave each unperformed branch pending. The delivered updater's installed and
standalone success, rollback and interruption cases must be reported separately.
Physical resize, headset, clean-machine and sustained-use checks have their own
scope and are not established by this procedure.

Run `./scripts/test-update-release-tools.ps1` for isolated synthetic preparation
checks. Research checked 21 October 2026:
[RSA.SignData](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.rsa.signdata)
supports explicit SHA-256/PSS signing, and
[Inno Setup's product text version](https://jrsoftware.org/ishelp/topic_setup_versioninfoproducttextversion.htm)
supplies the semantic product version used by the executable metadata check.
