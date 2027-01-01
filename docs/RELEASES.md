# VineMix releases

Download the Windows Setup or standalone EXE from the
[latest release](https://github.com/GRNFLDco/VineMix/releases/latest).
Update to 0.7.2 by hand. From then on, update from **Settings → Check for
updates**, or download updates automatically when **Settings → Automatically
download updates** is on.

| Version | Notes | Highlights |
| --- | --- | --- |
| **0.7.2** | [Release notes](releases/0.7.2.md) | A new way of installing updates, after Microsoft Defender quarantined the old one. A failed update cannot keep VineMix from opening. |
| **0.7.1** | [Release notes](releases/0.7.1.md) | Smaller programs, and one company name across every file. |
| **0.7.0** | [Release notes](releases/0.7.0.md) | A new project page, where updates now come from. |
| **0.6.3** | [Release notes](releases/0.6.3.md) | Direct listening outputs kept out of screen shares, a light mode, automatic update downloads, RNNoise as the only denoiser and audio, update and interface fixes. |
| **0.6.2** | [Release notes](releases/0.6.2.md) | Standalone updates replace a launcher marked Read-only. |
| **0.6.1** | [Release notes](releases/0.6.1.md) | Device visibility filters inside Settings and an unobstructed minimap. |
| **0.6.0** | [Release notes](releases/0.6.0.md) | The desktop, audio engine and standalone launcher move to Rust. |

Downloads for versions before 0.7.2 are retired, and their notes are kept here
for reference. 0.7.0 and 0.7.1 were withdrawn on 1 January 2027, because 0.7.0
went on offering 0.7.1 through the old updater ([ISSUE-075](KNOWN_ISSUES.md#issue-075)).
To move from 0.6.3 or earlier, follow
[upgrading from 0.6.3 or earlier](INSTALLATION_AND_UPDATES.md#upgrading-from-063-or-earlier).

Each release includes `SHA256SUMS.txt` and signed
`VineMix-<version>-Update-v2.json`, which binds the executable versions, names,
lengths and hashes. The project update signature is separate from Windows
Authenticode signing. Known issues and unperformed hardware checks are listed
with the affected version.

The original code is [MIT licensed](../LICENSE). Fonts, libraries, runtimes and
optional audio drivers retain their own notices and terms. Each release's
source ZIP is the exact tagged source.
