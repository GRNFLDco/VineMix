//! Live check of application capture: how often does the mixer run out of an
//! application's audio, starting on an empty queue (as up to 0.6.2) and
//! starting with a reserve in hand?
//!
//! Captures one running application twice and reads each copy on the
//! mixer's 5 ms clock, one with a bare `pop` and one through
//! `CaptureBufferReader`. Observation only: nothing is played or saved.
//!
//! ```text
//! app_capture_probe --pid <process id> [--seconds 30]
//! ```

use std::time::{Duration, Instant};

use vinemix_model::config::ProcessBinding;
use vinemix_rt::{frame_queue, CaptureBufferReader, Frame, QUANTUM_FRAMES};
use vinemix_wasapi::process::{enumerate_audio_applications, ProcessCaptureWorker};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| arguments.iter().position(|a| a == name).and_then(|i| arguments.get(i + 1));
    let pid: u32 = option("--pid").and_then(|v| v.parse().ok()).expect("--pid <process id>");
    let seconds: u64 = option("--seconds").and_then(|v| v.parse().ok()).unwrap_or(30).clamp(2, 600);
    let application = enumerate_audio_applications().into_iter().find(|a| a.process_id == pid).expect("an application with that process id");
    let binding = ProcessBinding { process_id: pid, executable_path: application.executable_path, name: application.name };

    let mut paths: Vec<_> = (0..2)
        .map(|_| {
            let (producer, consumer, monitor) = frame_queue(9600);
            let worker = ProcessCaptureWorker::new(producer, monitor.clone()).expect("capture worker");
            worker.configure(binding.clone());
            (worker, consumer, monitor)
        })
        .collect();
    let mut reader = CaptureBufferReader::default();
    let _mmcss = vinemix_wasapi::worker::mmcss_task("Pro Audio");
    let mut block = [Frame::SILENT; QUANTUM_FRAMES];
    // Blocks that held some of the application's sound but not all of it, or
    // silence between two that did: gaps a listener could hear.
    let mut gaps = [0u64; 2];
    let mut heard = [0u64; 2];
    let mut quiet = [u64::MAX; 2];
    let start = Instant::now();
    for tick in 1..=seconds * 200 {
        for (i, (worker, consumer, _)) in paths.iter_mut().enumerate() {
            block.fill(Frame::SILENT);
            let count = if i == 0 {
                consumer.pop(&mut block)
            } else {
                reader.read(consumer, &mut block, worker.ready(), worker.period_frames() as usize, worker.target_queue_frames() as usize)
            };
            if count == QUANTUM_FRAMES {
                // Up to a quarter second of silence is a gap; more is a pause.
                gaps[i] += u64::from((1..50).contains(&quiet[i]));
                quiet[i] = 0;
                heard[i] += 1;
            } else {
                quiet[i] = quiet[i].saturating_add(1);
            }
        }
        let due = start + Duration::from_millis(5 * tick);
        while let Some(left) = due.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) {
            if left > Duration::from_millis(2) {
                std::thread::sleep(left - Duration::from_millis(1));
            } else {
                std::hint::spin_loop();
            }
        }
    }
    for (i, name) in ["empty start", "reserve first"].iter().enumerate() {
        let status = paths[i].0.status();
        println!(
            "{name:13}: {:5.1} s of sound, {} gaps, worker counted {} underruns, queue {:.1} ms (target {:.1} ms)",
            heard[i] as f64 / 200.0,
            gaps[i],
            status.underruns,
            status.queue_ms,
            status.target_queue_ms
        );
    }
}
