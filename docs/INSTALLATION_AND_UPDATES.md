# VineMix installation and updates

VineMix runs on Windows 11 x64. Download the installer or standalone
executable, source and checksums from [GitHub Releases](https://github.com/GRNFLDco/VineMix/releases).

## Upgrading from 0.6.3 or earlier

VineMix has moved to a new project page, so 0.6.3 and earlier cannot find newer
versions from inside the app. Upgrade by hand once. You can go straight to the
latest version, and later updates install from **Settings → Check for updates**.

1. Wait for your workspace to show **Saved**, then choose **Quit VineMix** in
   Settings or from the tray. This stops the audio engine.
2. Download the Setup or standalone EXE from
   [vinemix.app](https://vinemix.app/#download), whichever you already use.
3. Run Setup in the existing installation folder without uninstalling first, or
   replace your standalone launcher at its original path.
4. Open VineMix and check your microphone, listening output and virtual output.

Your workspace, device assignments and settings carry over. Keep virtual audio
drivers that already work.

If Windows says the standalone launcher cannot be replaced, open its
**Properties** in File Explorer, clear **Read-only** and select **Apply**.

## Packages and files

The Windows 11 x64 Setup installs the matched desktop and engine together under
`%LOCALAPPDATA%\Programs\VineMix`, creates shortcuts, and registers an uninstall
entry. The single standalone EXE prepares its bundled runtime files automatically
without registering an application installation. Both include the Rust engine and third-party notices.

Both launch the same app and use `%LOCALAPPDATA%\VineMix` for workspace,
preferences, backups and logs. They coordinate one desktop and engine session for
the Windows user. Opening another copy should activate the current desktop rather
than run a competing mixer. A launch from a shortcut, a
folder or Windows sign-in runs where it is. Any other launch, including one from
a packaged tool, asks the Windows shell to open VineMix before loading settings or
starting an engine. This prevents redirected AppData from selecting a different
personal workspace.

At first launch, existing AudioMixer data is copied to the new data directory
without deleting its sources. A journal makes interrupted copying restartable;
conflicting legacy copies require a deliberate source choice. An existing VineMix
workspace takes precedence. A malformed or missing established workspace requires
visible recovery before normal editing and audio starts. Recovery archives the
originals before restoring a backup or creating the muted starter.

A taskbar pin made before the rename keeps its old file name, `AudioMixer.lnk`,
and Windows shows that name when you point at the pin. It still opens VineMix.
VineMix does not edit your pins: Windows keeps its own list of them and does not
follow a renamed file. To correct the name, right-click the pin, choose **Unpin
from taskbar**, then pin VineMix again from the Start menu. Updates leave the
new pin alone.

## Optional drivers

The 0.5.0 Beta installer selects both missing eligible drivers by
default, labels their Virtual input/output roles and runs VAC Lite before
VB-CABLE. Separate vendor consent remains required, and restart guidance says
to finish VineMix Setup first. Clear either selection if you do not need the driver.

Setup detects VB-CABLE and VAC by their driver/package identities, including
installed but disabled or nonpresent devices. It offers original vendor setup
only for confirmed missing packages, with separate acceptance and usage terms.
Driver installation can require elevation and a restart. Setup does not remove
shared audio drivers during app uninstall. The standalone EXE requires separate
driver installation for virtual routes. Physical microphone and listening routes
do not require these virtual drivers.

VB-Audio bundling permission has been obtained for the current integrated flow.
VAC Lite still carries private-home/non-income usage restrictions. Preserve the
complete original vendor packages and their notices; see
[distribution conditions](DISTRIBUTION.md) and [installer implementation](../installer/README.md).

## Manual updates and removal

Updating from 0.4.0 preserves existing workspaces. A workspace edited with
0.5.0-only nodes, ports or lower zoom may not load in an older app. Unsupported
data enters recovery without being rewritten; do not choose Start fresh to work
around a downgrade. Reinstall the newer version or deliberately restore a
compatible backup.

Use **Quit VineMix** at the bottom of Settings or from the tray. It saves first
and offers retry/recovery/cancel choices if that save fails. Closing the main
window only hides it and leaves audio running. Run the newer supplied Setup, or
open the newer standalone EXE after the older copy quits. Do not combine payload
files from separate versions or force replacement while a target is in use.

Setup repairs or upgrades its application files while retaining personal data.
Uninstall removes its owned application files and shortcuts, retaining workspace,
preferences, backups, logs and shared drivers. Unknown user files are not owned
by the installer. Start-at-login is an app preference and should only be removed
when its value belongs to the removed copy.

The current app, engine and Setup are not Windows Authenticode signed. Verified
vendor driver signatures do not sign or certify VineMix. Signing, package
checksums, clean-machine installation and audible reliability are separate
qualification checks. Follow only checksums supplied for the exact beta file;
historical installer hashes do not describe the current package.

## Workspace recovery

VineMix keeps the workspace in `%LOCALAPPDATA%\VineMix\settings.json`, its last
good backup in `settings.json.bak` and interface preferences in `ui.json`. If the
workspace is damaged, unreadable or missing, **Workspace recovery** opens before
editing or audio starts:

- **Retry** reads the files again. Use it once a temporary problem is fixed.
- **Restore backup** returns to the last good backup, which can predate your most
  recent edits.
- **Start fresh · preserve originals** opens the seven-node starter with both
  outputs muted.

Restoring and starting fresh first copy the existing files into a
`settings.json.recovery-…` folder beside them. If none of the buttons work, quit
VineMix, back up the whole data folder and
[open an issue](https://github.com/GRNFLDco/VineMix/issues/new/choose). Do not
overwrite a newer workspace with an older copy to clear the message.

If an audio device is missing, reconnect it, check that Windows lists it, then
choose **Settings → Retry assigned devices**.

## In-app updates

From 0.6.3, turn on **Settings → Automatically download updates**
to check on a foreground cold start and daily while VineMix is running. This
option defaults to off. Existing check-only preferences continue to discover
releases until you opt into downloads. You can also check and download manually
in **Settings → Check for updates**.

When the download passes verification, **Restart to update** appears beside the
layout lock in the header. Choose it when you can briefly pause audio. You can
keep working and return to the button after reopening VineMix. The Updates
window shows the version, download progress and check result.

Opening the desktop after quitting shows the VineMix logo during engine and
workspace startup. Reopening an existing desktop from the tray returns directly
to the mixer. A slow update service leaves audio startup free to proceed.

**Download update** verifies signed release metadata and the exact package hash
while the current session remains available. **Install and restart** then:

1. saves pending edits and confirms the workspace on disk;
2. checks the download once more and keeps it locked against changes;
3. stops the audio engine;
4. starts Setup, or puts the new standalone EXE in place under the same name;
5. closes VineMix, which opens again in the new version.

Setup shows its progress and installs into the same folder. It does not change
drivers, shortcuts or sign-in settings. Audio pauses until VineMix is open again.

If an update does not finish, VineMix opens in the version you have and says so.
Your workspace is not part of the update. Try again, or download the package and
install it by hand. For the standalone EXE, the version you had stays beside the
new one as `<name>.previous.exe` until the new one has connected to its engine.

VineMix 0.7.1 and earlier updated through a second program that Microsoft
Defender can quarantine together with VineMix. They do not offer 0.7.2 or later:
update those by hand once. See [ISSUE-075](KNOWN_ISSUES.md#issue-075).

Downloads that no restart offer points to are removed after a day. Records of
finished updates from 0.7.1 and earlier go after 30 days, except the most recent
one. An unfinished one is kept, because it can hold a backup of your workspace:
they are under `%LOCALAPPDATA%\VineMix\updates`. The standalone build's runtime
caches of other releases go once nothing has started from them for 30 days.

The project signature authenticates update metadata and package hashes; it is
separate from Windows Authenticode signing. If the update service is unavailable,
retry later or use the matching GitHub release for a manual update. The client
never contains a repository credential.

[Release testing](../TESTING.md) describes the checks for each distribution.
