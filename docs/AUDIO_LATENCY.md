# Audio latency

The engine requests shorter supported Windows shared-audio periods and keeps
smaller, device-aware application queues. This reduces avoidable buffering while
retaining the existing 48 kHz processing, 240-frame graph blocks, sinc resampling
and effect algorithms. It does not promise a particular microphone-to-headphone
latency on unmeasured hardware.

## Device opening and fallback

Physical microphones, virtual inputs and physical listening outputs use
event-driven shared WASAPI. When IAudioClient3 is available, the engine requests
the shortest legal period for the endpoint's existing mix format. Periods round
up to a multiple of the driver's fundamental period within its supported range.
The sample format, sample rate and processing category are preserved.

If initialization rejects that period, the engine tries the supported default
period, then legacy shared initialization. Each failed initialization releases
all client interfaces before a replacement is activated. Missing interfaces or
invalid period ranges go directly to the legacy path; retries are bounded.

Three observed capture discontinuities or playback supply underruns within ten
seconds, after a one-second startup grace, reopen that path using default timing.
The conservative preference lasts until a device selection or explicit Retry
Audio; reconnecting alone does not repeatedly select an unstable short period.
This is a software safeguard, not proof that all hardware glitches are detected.

The exclusive VAC Lite virtual-microphone send retains its format, buffer and
isolation policy. It never falls back to shared playback.

## Application queues and scheduling

All queue budgets below use 48 kHz graph frames, including with 44.1 or 96 kHz
devices. They describe application queues, not total audible delay.

- Capture's initial drift target is 360 frames / 7.5 ms for device periods up
  to 5 ms. A longer period uses the period plus 120 frames, at most 960 / 20 ms
  (600 frames / 12.5 ms at the usual 10 ms), because such a device delivers in
  lumps. Any second with a running-stream shortfall adds one block, up to the
  ceiling. See [recovery](#recovering-added-delay) for how it comes back down.
  Its consumer waits for the larger of a graph block and a device period, plus
  that reserve, before delivery starts or resumes after starvation. Priming
  silence is not counted as an
  underrun. This builds the reserve promptly rather than waiting seconds for
  tiny clock-drift corrections to fill an empty queue.
- Application process-loopback capture primes the same way, with 720 frames /
  15 ms in reserve because Windows delivers it in 10 ms packets without a device
  clock. Only gaps of up to 50 ms raise it, to at most 1200 frames / 25 ms. A
  longer gap is the app pausing, which no reserve would cover.
- Playback's initial target is `max(device period, 240) + 240 + 64` graph frames.
  A period at or below 5 ms uses 544 frames / approximately 11.33 ms instead of
  15 ms. Longer periods retain sufficient callback and scheduling headroom.
  Priming counts both the external queue and pending resampler input, and leaves
  scheduling/converter reserve beyond the current callback's complete demand.
- Genuine playback shortfalls increase the reserve by one graph block, up to a
  ceiling for each stream. Capture recovery primes against the increased reserve
  immediately; feedback time advances once when a late callback drains several
  packets.
- Ring capacities and stale-audio flush limits remain bounded. A stopped or
  returning source clears stale audio and primes from current capture.
- The mixer preserves its absolute 5 ms timeline after short scheduling delays.
  It allows at most two immediate catch-up blocks and rebases after a long stall
  or sustained overload, avoiding both cumulative slowdown and unbounded bursts.

### Recovering added delay

After ten minutes without a shortfall, a raised target steps back by one graph
block (5 ms), and again after each further calm period, never below its starting
value. Drift correction drains the queue to the new target, so no audio is
dropped. If a step back is followed by a shortfall, the target rises again and
the wait before the next attempt doubles, up to four hours. A path that needs
the reserve therefore settles instead of alternating.

A reopened stream keeps the target and the waiting time its predecessor learned.
Selecting the device again, **Retry audio**, an engine restart, another sample
rate or a shorter device period starts afresh.

Buffer targets are sampled at different points: capture before producing a
packet, playback before consuming a callback. Adding the targets does not yield
an exact round-trip latency. Resampler filter history and Windows/hardware
buffers also contribute.

## Effects and monitoring

The denoiser retains its measured node delay: RNNoise 30 ms.
Bypass and zero neural mix preserve the time-aligned dry signal. Changing device
timing does not remove those delays. EQ and dynamics retain their existing
processing quality, control smoothing and no-lookahead behavior.

For the fastest existing listening route, connect the microphone to a separate
headphone branch before the denoiser. The outgoing virtual-microphone branch can
still use denoising. Avoid recombining differently delayed copies of the same
voice at one output.

## Diagnostics and verification

Device path snapshots add `periodMs` (requested period, or the legacy default),
`bufferMs` (allocated WASAPI buffer), `targetQueueMs` and `resamplerPendingMs`.
Existing `queueMs` remains external ring occupancy. None is an acoustic latency
measurement; resampler pending input also excludes filter history.

`engine.log` in `%LOCALAPPDATA%\VineMix` explains gaps after the event. Counts
in a report cover the time since that path's previous report:

| Line | Meaning |
| --- | --- |
| `glitches since the last report` | Underruns (nothing was ready), overruns (too much arrived) and clipped blocks for one path, with its kind, queue, target and device period. |
| `buffer target 12.5 -> 17.5 ms` | The path's reserve grew after a shortfall, or shrank after a calm period. |
| `exclusive playback timing` | For the Virtual output and Direct outputs: late device events, the longest wait between them and how close the device came to running out. |
| `Mixer since the last report` | Blocks that took over 5 ms to process, blocks that finished late because Windows woke the mixer late, and blocks held up behind one of those. Long processing points to the workspace; late wakes point to the rest of the computer. |
| `Windows did not grant audio priority` | The mixer thread runs without its Pro Audio priority, so other programs can delay it. |

`scripts/verify-rust.ps1` runs the Rust suites that replaced the 0.5 checks,
including:

- the mixer deadline, catch-up, overload and resume tests and the queue-budget
  tests in `crates/vinemix-rt`;
- the resampler, denoiser and graph comparisons against the 0.5 reference
  (`crates/vinemix-oracle`);
- the engine lifecycle and desktop suites.

Offline checks open no real audio endpoints or personal settings. Physical
microphone-to-headphone measurement, listening under load, hotplug and endurance
remain manual qualification. The existing virtual probe cannot measure calibrated
physical round-trip latency. Follow [testing guidance](../TESTING.md) before any
audible or live-routing session.

## Primary references

Checked 20 October 2026:

- [Microsoft low-latency audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)
- [Supported shared-engine periods](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient3-getsharedmodeengineperiod)
- [Initializing a shared stream](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclient3-initializesharedaudiostream)

These document the API's period constraints and capabilities. The queue budgets
and recovery thresholds above are project implementation choices, verified
synthetically rather than claims about a particular device's performance.
