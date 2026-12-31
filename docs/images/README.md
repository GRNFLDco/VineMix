# Documentation screenshots

These images show the 0.6.3 interface in its design preview, which uses example
devices, plays no audio and reads no saved workspace. They were captured on
31 December 2026 in dark mode at an interface size of 200%.

- `workspace.png`: the seven-node voice starter with example devices chosen and
  both outputs muted.
- `first-run.png`: the same starter before a microphone or headphones are chosen.
- `echo.png` and `reverb.png`: each node with its second audio output.

To make them again, write the example workspaces and open one in the preview:

```powershell
cargo run --locked -p vinemix-ui --example design_fixtures -- <new directory>
cargo run --locked -p vinemix-ui --bin vinemix -- --preview --dark --preview-fixture <new directory>\workspace.json
```

The fixtures are `workspace.json`, `first-run.json`, `node-echo.json` and
`node-reverb.json`. Update these images when a release changes how they look.
