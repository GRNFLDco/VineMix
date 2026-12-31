//! Application queue budgets (port of `native/include/am/audio_timing.hpp`).
//!
//! Queue budgets use the graph's 48 kHz frames, including on non-48 kHz
//! devices. This is application buffering only; it does not estimate
//! end-to-end latency. Growth belongs to a real, running stream shortfall,
//! never silent priming, and is given back after a long stretch without one.

use crate::frame_queue::Consumer;
use crate::{Frame, QUANTUM_FRAMES, SAMPLE_RATE};

/// Returned when a device reports a zero sample rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZeroDeviceRate;

impl std::fmt::Display for ZeroDeviceRate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Audio device rate must be positive")
    }
}
impl std::error::Error for ZeroDeviceRate {}

/// What a stream learned about its device, for the stream that replaces it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LearnedBuffer {
    device_rate: u32,
    period_frames: usize,
    target_frames: usize,
    recovery_seconds: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct StreamBufferPolicy {
    device_rate: u32,
    capture: bool,
    period_frames: usize,
    base_frames: usize,
    target_frames: usize,
    maximum_target_frames: usize,
    /// Running time since the last shortfall or change of target.
    calm_seconds: f64,
    /// Calm time that earns one step back towards the base.
    recovery_seconds: f64,
    /// The last change was a step back, so a shortfall now says it was wrong.
    on_trial: bool,
}

impl StreamBufferPolicy {
    pub const RESAMPLER_RESERVE_FRAMES: usize = 64;
    pub const CAPTURE_RESERVE_FRAMES: usize = QUANTUM_FRAMES + QUANTUM_FRAMES / 2;
    /// Shortfalls come in clusters, so extra delay is kept well past one.
    pub const RECOVERY_SECONDS: f64 = 600.0;
    /// Each step back that turns out too low doubles the wait for the next,
    /// so a stream that needs the reserve settles instead of alternating.
    pub const MAXIMUM_RECOVERY_SECONDS: f64 = 4.0 * 3600.0;

    /// `period_device_frames == 0` means the device exposes no negotiated
    /// period; a conservative 10 ms is assumed until demand is measured.
    pub fn new(device_rate: u32, period_device_frames: u32, capture: bool) -> Result<Self, ZeroDeviceRate> {
        if device_rate == 0 {
            return Err(ZeroDeviceRate);
        }
        let mut policy = Self {
            device_rate,
            capture,
            period_frames: 0,
            base_frames: 0,
            target_frames: 0,
            maximum_target_frames: 0,
            calm_seconds: 0.0,
            recovery_seconds: Self::RECOVERY_SECONDS,
            on_trial: false,
        };
        let sample_rate = SAMPLE_RATE as usize;
        policy.period_frames = if period_device_frames != 0 {
            policy.device_frames_to_engine_frames(period_device_frames)
        } else {
            sample_rate / 100
        };
        policy.target_frames = if capture {
            // The reserve is what is left just before a packet lands. A long
            // period delivers in lumps, so one late packet costs a whole
            // period: keep half a block more than that in hand, up to 20 ms.
            Self::CAPTURE_RESERVE_FRAMES.max((policy.period_frames + QUANTUM_FRAMES / 2).min(sample_rate / 50))
        } else {
            policy.period_frames.max(QUANTUM_FRAMES) + QUANTUM_FRAMES + Self::RESAMPLER_RESERVE_FRAMES
        };
        policy.base_frames = policy.target_frames;
        // Step back toward legacy buffering after actual shortfalls, with a
        // finite ceiling. Very long device periods still need their base budget.
        policy.maximum_target_frames = policy
            .target_frames
            .max((sample_rate / 20).min(sample_rate * 15 / 1000 + policy.period_frames));
        Ok(policy)
    }

    /// Converts device-rate frames to graph frames, rounding up.
    pub fn device_frames_to_engine_frames(&self, frames: u32) -> usize {
        let rate = u64::from(self.device_rate);
        ((u64::from(frames) * u64::from(SAMPLE_RATE) + rate - 1) / rate) as usize
    }

    pub fn target_frames(&self) -> usize {
        self.target_frames
    }

    pub fn maximum_target_frames(&self) -> usize {
        self.maximum_target_frames
    }

    /// Demand is the current callback size in graph frames. Readiness must
    /// count both the external queue and pending converter input.
    pub fn prime_frames(&self, demand_engine_frames: usize) -> usize {
        if self.capture {
            return self.target_frames;
        }
        let reserve = (QUANTUM_FRAMES + Self::RESAMPLER_RESERVE_FRAMES).min(usize::MAX - demand_engine_frames);
        self.target_frames.max(demand_engine_frames + reserve)
    }

    /// Raises the base of a source that needs more in hand than its period
    /// suggests. Call before [`Self::resume`].
    #[must_use]
    pub fn with_minimum(mut self, frames: usize) -> Self {
        self.base_frames = self.base_frames.max(frames).min(self.maximum_target_frames);
        self.target_frames = self.target_frames.max(self.base_frames);
        self
    }

    /// Starts from a target an earlier stream on the same assignment had
    /// grown to, so a reopen does not relearn it through audible shortfalls.
    /// Never goes below this stream's own base or above its ceiling. A device
    /// that now runs at another rate or a shorter period starts afresh.
    pub fn resume(&mut self, learned: Option<LearnedBuffer>) {
        let Some(learned) = learned.filter(|l| l.device_rate == self.device_rate && l.period_frames <= self.period_frames) else { return };
        self.target_frames = learned.target_frames.clamp(self.base_frames, self.maximum_target_frames);
        self.recovery_seconds = learned.recovery_seconds;
    }

    pub fn learned(&self) -> LearnedBuffer {
        LearnedBuffer {
            device_rate: self.device_rate,
            period_frames: self.period_frames,
            target_frames: self.target_frames,
            recovery_seconds: self.recovery_seconds,
        }
    }

    /// Returns whether the target grew. The owner decides which events are
    /// genuine shortfalls and carries the target over when reopening a stream.
    pub fn observe_underrun(&mut self) -> bool {
        let increase = QUANTUM_FRAMES.min(self.maximum_target_frames - self.target_frames);
        self.target_frames += increase;
        self.calm_seconds = 0.0;
        if std::mem::take(&mut self.on_trial) {
            self.recovery_seconds = (self.recovery_seconds * 2.0).min(Self::MAXIMUM_RECOVERY_SECONDS);
        }
        increase != 0
    }

    /// Counts running time without a shortfall, and after enough of it lowers
    /// a grown target by one block. Returns whether it did. Only the target
    /// moves: drift correction drains the queue to it inaudibly slowly, so
    /// no audio is dropped.
    pub fn observe_stable(&mut self, seconds: f64) -> bool {
        if !(seconds.is_finite() && seconds > 0.0) {
            return false;
        }
        self.calm_seconds += seconds;
        if self.calm_seconds < self.recovery_seconds {
            return false;
        }
        self.calm_seconds = 0.0;
        // A step that lasted the whole wait has proved itself.
        self.on_trial = self.target_frames > self.base_frames;
        self.target_frames = self.target_frames.saturating_sub(QUANTUM_FRAMES).max(self.base_frames);
        self.on_trial
    }
}

/// Consumer-owned capture startup/recovery. Waiting for the requested block
/// plus the capture reserve avoids building the initial queue through tiny
/// drift corrections over several seconds. Priming silence is not an underrun.
#[derive(Clone, Copy, Debug, Default)]
pub struct CaptureBufferReader {
    primed: bool,
}

impl CaptureBufferReader {
    pub fn read(
        &mut self,
        queue: &mut Consumer,
        output: &mut [Frame],
        ready: bool,
        period_engine_frames: usize,
        reserve_engine_frames: usize,
    ) -> usize {
        output.fill(Frame::SILENT);
        let block = output.len().max(period_engine_frames);
        let reserve = StreamBufferPolicy::CAPTURE_RESERVE_FRAMES.max(reserve_engine_frames);
        let prime = block.saturating_add(reserve).min(queue.capacity());
        // A long-period endpoint may deliver a whole period at once. Allow
        // one such packet above the priming target before discarding backlog.
        let stale = (SAMPLE_RATE as usize / 10).max(prime.saturating_add(block)).min(queue.capacity());
        if !ready || queue.clear_pending() || queue.size() > stale {
            queue.clear();
            self.reset();
            return 0;
        }
        if output.is_empty() {
            return 0;
        }
        if !self.primed {
            if queue.size() < prime {
                return 0;
            }
            self.primed = true;
        }
        let count = queue.pop(output);
        if count != output.len() {
            self.reset();
        }
        count
    }

    pub fn reset(&mut self) {
        self.primed = false;
    }

    pub fn primed(&self) -> bool {
        self.primed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_queue::frame_queue;

    #[test]
    fn capture_primes_with_short_and_long_device_periods() {
        for period in [240, 480, 4800] {
            for reserve in [360, 720] {
                let (mut producer, mut consumer, _) = frame_queue(9600);
                let mut reader = CaptureBufferReader::default();
                let packet = vec![Frame::new(0.25, 0.5); period];
                let mut block = [Frame::SILENT; QUANTUM_FRAMES];
                // Periods arrive as complete device packets.
                while producer.size() < period + reserve {
                    assert_eq!(producer.push(&packet), period);
                }
                assert_eq!(reader.read(&mut consumer, &mut block, true, period, reserve), QUANTUM_FRAMES);
                assert_eq!(block[0], packet[0]);
            }
        }
    }

    #[test]
    fn documented_budgets() {
        // docs/AUDIO_LATENCY.md: capture starts at 360 frames (7.5 ms) for
        // periods up to 5 ms, and at the period plus 120 frames above that.
        for period in [128, 240] {
            assert_eq!(StreamBufferPolicy::new(48_000, period, true).unwrap().target_frames(), 360);
        }
        let capture = StreamBufferPolicy::new(48_000, 480, true).unwrap();
        assert_eq!(capture.target_frames(), 600);
        // Very long periods stop at 20 ms, well inside the 9600-frame queue.
        assert_eq!(StreamBufferPolicy::new(48_000, 4800, true).unwrap().target_frames(), 960);
        // A period at or below 5 ms uses 544 frames (about 11.33 ms).
        let short = StreamBufferPolicy::new(48_000, 240, false).unwrap();
        assert_eq!(short.target_frames(), 544);
        let shorter = StreamBufferPolicy::new(48_000, 128, false).unwrap();
        assert_eq!(shorter.target_frames(), 544);
        // Unknown legacy period assumes 10 ms.
        let legacy = StreamBufferPolicy::new(44_100, 0, false).unwrap();
        assert_eq!(legacy.target_frames(), 480 + 240 + 64);
    }

    #[test]
    fn rate_conversion_rounds_up() {
        let policy = StreamBufferPolicy::new(44_100, 441, false).unwrap();
        assert_eq!(policy.device_frames_to_engine_frames(441), 480);
        assert_eq!(policy.device_frames_to_engine_frames(1), 2);
        assert_eq!(StreamBufferPolicy::new(0, 0, false).unwrap_err(), ZeroDeviceRate);
    }

    #[test]
    fn underrun_growth_is_bounded() {
        let mut policy = StreamBufferPolicy::new(48_000, 240, false).unwrap();
        let ceiling = policy.maximum_target_frames();
        assert_eq!(ceiling, 2400.min(720 + 240).max(544));
        let mut grown = 0;
        while policy.observe_underrun() {
            grown += 1;
            assert!(grown < 100);
        }
        assert_eq!(policy.target_frames(), ceiling);
        assert!(!policy.observe_underrun());
    }

    #[test]
    fn a_reopened_stream_resumes_the_learned_target_within_its_bounds() {
        let mut first = StreamBufferPolicy::new(48_000, 480, true).unwrap();
        while first.observe_underrun() {}
        let learned = first.learned();
        let mut reopened = StreamBufferPolicy::new(48_000, 480, true).unwrap();
        reopened.resume(None);
        assert_eq!(reopened.target_frames(), 600, "nothing learned yet");
        reopened.resume(Some(learned));
        assert_eq!(reopened.target_frames(), first.target_frames());
        // Reopened with the device's longer default period: still wanted, but
        // held to this stream's own range.
        let mut longer = StreamBufferPolicy::new(48_000, 960, true).unwrap();
        longer.resume(Some(learned));
        assert_eq!(longer.target_frames(), 1200);
        // A shorter period or another rate is a different configuration.
        for (rate, period) in [(48_000, 240), (44_100, 480)] {
            let mut other = StreamBufferPolicy::new(rate, period, true).unwrap();
            let base = other.target_frames();
            other.resume(Some(learned));
            assert_eq!(other.target_frames(), base, "{rate} {period}");
        }
    }

    #[test]
    fn a_raised_minimum_stays_the_floor() {
        let mut policy = StreamBufferPolicy::new(48_000, 480, true).unwrap().with_minimum(720);
        assert_eq!((policy.target_frames(), policy.maximum_target_frames()), (720, 1200));
        assert!(!policy.observe_stable(1e9), "already at the base");
        assert!(policy.observe_underrun());
        assert!(policy.observe_stable(1e9));
        assert_eq!(policy.target_frames(), 720);
    }

    /// Runs `policy` for `seconds` in one-second steps; returns the times at
    /// which its target came down.
    fn calm(policy: &mut StreamBufferPolicy, seconds: u32) -> Vec<u32> {
        (1..=seconds).filter(|_| policy.observe_stable(1.0)).collect()
    }

    #[test]
    fn grown_delay_is_given_back_one_block_at_a_time() {
        let mut policy = StreamBufferPolicy::new(48_000, 240, false).unwrap();
        let base = policy.target_frames();
        policy.observe_underrun();
        policy.observe_underrun();
        let grown = policy.target_frames();
        assert_eq!(calm(&mut policy, 599), []);
        assert_eq!(policy.target_frames(), grown, "ten minutes have not passed");
        // A shortfall starts the wait again.
        policy.observe_underrun();
        assert_eq!(calm(&mut policy, 599), []);
        assert_eq!(calm(&mut policy, 1), [1]);
        assert!(policy.target_frames() >= policy.maximum_target_frames() - QUANTUM_FRAMES);
        calm(&mut policy, 3600);
        assert_eq!(policy.target_frames(), base);
        calm(&mut policy, 36_000);
        assert_eq!(policy.target_frames(), base, "never below the safe base");
    }

    #[test]
    fn a_stream_that_needs_the_reserve_settles_on_it() {
        let mut policy = StreamBufferPolicy::new(48_000, 480, true).unwrap();
        policy.observe_underrun();
        // Every step back to the base runs short within a second.
        let mut shortfalls = 0;
        for _ in 0..24 * 3600 {
            if policy.observe_stable(1.0) {
                assert!(policy.observe_underrun());
                shortfalls += 1;
            }
        }
        // 10, 20, 40, 80, 160 and then 240 minutes apart, not 144 times.
        assert_eq!(shortfalls, 9);
        // The wait survives a reopened stream.
        let mut reopened = StreamBufferPolicy::new(48_000, 480, true).unwrap();
        reopened.resume(Some(policy.learned()));
        assert_eq!(calm(&mut reopened, 3 * 3600), []);
        assert_eq!(calm(&mut reopened, 3600), [3600]);
    }

    #[test]
    fn idle_or_invalid_time_earns_nothing() {
        let mut policy = StreamBufferPolicy::new(48_000, 480, true).unwrap();
        policy.observe_underrun();
        for seconds in [0.0, -1e9, f64::NAN, f64::INFINITY] {
            assert!(!policy.observe_stable(seconds));
        }
    }

    #[test]
    fn render_priming_covers_demand_plus_reserve() {
        let policy = StreamBufferPolicy::new(48_000, 240, false).unwrap();
        assert_eq!(policy.prime_frames(0), 544);
        assert_eq!(policy.prime_frames(1000), 1000 + 240 + 64);
        assert_eq!(policy.prime_frames(usize::MAX), usize::MAX);
    }

    #[test]
    fn capture_reader_primes_then_streams() {
        let (mut producer, mut consumer, _) = frame_queue(9600);
        let mut reader = CaptureBufferReader::default();
        let mut block = [Frame::new(1.0, 1.0); QUANTUM_FRAMES];
        let ones = [Frame::new(0.5, 0.5); 1000];

        producer.push(&ones[..500]);
        assert_eq!(reader.read(&mut consumer, &mut block, true, 0, 0), 0, "240 + 360 needed");
        assert!(block.iter().all(|f| *f == Frame::SILENT), "priming outputs silence");
        producer.push(&ones[..100]);
        assert_eq!(reader.read(&mut consumer, &mut block, true, 0, 0), QUANTUM_FRAMES);
        assert!(reader.primed());

        // A not-ready stream clears and re-primes.
        assert_eq!(reader.read(&mut consumer, &mut block, false, 0, 0), 0);
        assert!(!reader.primed());
        assert_eq!(consumer.size(), 0);
    }

    #[test]
    fn capture_reader_flushes_stale_backlog() {
        let (mut producer, mut consumer, _) = frame_queue(9600);
        let mut reader = CaptureBufferReader::default();
        let mut block = [Frame::SILENT; QUANTUM_FRAMES];
        let many = vec![Frame::new(0.1, 0.1); 4801];
        producer.push(&many);
        assert_eq!(reader.read(&mut consumer, &mut block, true, 0, 0), 0);
        assert_eq!(consumer.size(), 0, "more than 100 ms queued is discarded, never replayed");
    }
}
