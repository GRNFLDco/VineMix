# Changelog

## 0.7.2

- Updates are installed by Setup, started from VineMix. The old updater ran a second copy of VineMix in the background, and Microsoft Defender quarantined both during an update. Update to 0.7.2 by hand from every earlier version.
- An update that did not finish no longer keeps VineMix from opening.
- Setup no longer carries a separate helper program.
- The interface and Windows libraries are up to date.
- See the [0.7.2 release notes](docs/releases/0.7.2.md).

## 0.7.1

- The programs are smaller. They no longer carry a table of internal function names that nothing uses.
- Every VineMix program, Setup included, now names GRNFLD as its company in Windows file properties. The copyright notice and credits use the same name.
- See the [0.7.1 release notes](docs/releases/0.7.1.md).

## 0.7.0

- VineMix has a new project page, and updates now come from there. 0.6.3 and earlier look at the old address, so download 0.7.0 once from [vinemix.app](https://vinemix.app/#download). Later updates install from inside VineMix as before.
- Updates no longer depend on the project's name on GitHub, only on its permanent number.
- See the [0.7.0 release notes](docs/releases/0.7.0.md).

## 0.6.3

- Keep a Listening output out of screen shares with **Direct**, and let updates download themselves with **Settings → Automatically download updates**.
- Choose **Light**, **Dark** or **System** under **Settings → Color mode**. System changes with Windows. Updated workspaces stay dark until you choose.
- Choose **Settings → Interface size**. Ctrl+plus and Ctrl+minus now zoom only the canvas. Settings, Help, About and other windows share one clearer style.
- Duplicate nodes with Ctrl+D and cut them with Ctrl+X. Escape cancels a dial, equalizer or Voice Color drag, Enter works in every search box, and VineMix reopens at its last size and position.
- Reduce audio gaps in long sessions. App capture starts with sound in reserve, and extra delay added after a gap is given back once audio has been steady.
- Refuse connections that would feed VineMix's own sound back into itself through a virtual cable.
- Return from Limiter bypass without a drop in volume.
- Follow Windows contrast themes and light or dark taskbars. Windows Volume Mixer shows VineMix's name and icon.
- Right-click a dial for fine steps. Bypass is a smaller button.
- Open in one process from shortcuts and at sign-in, and ask the desktop to open VineMix otherwise. The earlier relaunch resembled malware and may have contributed to a Microsoft Defender detection of 0.6.0.
- Update checks no longer depend on the name in the project's GitHub address.
- Uninstall says why when it has to stop.
- The Denoiser always uses RNNoise. Nodes that used SpeexDSP open as RNNoise and keep their Mix.
- Only the Rust application is built and distributed. Downloads for versions before 0.6 are retired.
- See the [0.6.3 release notes](docs/releases/0.6.3.md).

## 0.6.2

- Standalone updates handle a launcher marked Read-only. Other replacement failures include the Windows error in the recovery record.
- See the [in-app update instructions for earlier versions](docs/releases/0.6.2.md).

## 0.6.1

- Expand **Audio device visibility** directly inside Settings. The three device filters sit together in a shaded group and appear in search.
- Hovering over the minimap leaves the graph unobstructed. Click or drag the minimap to move around the graph.
- See the [0.6.1 release notes](docs/releases/0.6.1.md).

## 0.6.0

- Move the Windows desktop, audio engine and Setup helper to Rust. Retain the
  familiar app identity, Windows installer registration, standalone launcher
  and saved workspace format.
- See [upgrade instructions and release notes](docs/releases/0.6.0.md).

## Before 0.6

The 0.2 to 0.5 betas used a C# desktop and a C++ engine. They are no longer
available.
