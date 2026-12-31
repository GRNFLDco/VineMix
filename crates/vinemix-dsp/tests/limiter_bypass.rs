//! ISSUE-066: a limiter that comes back from bypass, or from Compress mode,
//! starts from the reduction that was still audible, not from an old one.

use vinemix_dsp::GraphProcessor;
use vinemix_model::config::{AudioGraph, GraphEdge, GraphNode};
use vinemix_model::plan::{compile_graph, GraphPlan};
use vinemix_rt::{Frame, QUANTUM_FRAMES};

const CEILING: f64 = 0.501_187_233_627_272_2; // -6 dBFS

struct Bench {
    graph: AudioGraph,
    plan: GraphPlan,
    processor: GraphProcessor,
    frame: u64,
}

impl Bench {
    /// `kind` is the Limiter node or a Compressor in Limit mode.
    fn new(kind: &str, release_ms: f64) -> Self {
        let mut node = GraphNode::new("lim", kind, "", 0.0, 0.0);
        node.compressor.mode = "limit".into();
        node.compressor.ceiling_db = -6.0;
        node.compressor.release_ms = release_ms;
        let graph = AudioGraph {
            nodes: vec![GraphNode::new("mic", "microphone", "", 0.0, 0.0), node, GraphNode::new("out", "output", "", 0.0, 0.0)],
            edges: vec![GraphEdge::audio("a", "mic", "lim"), GraphEdge::audio("b", "lim", "out")],
            ..AudioGraph::default()
        };
        let plan = compile_graph(&graph).unwrap();
        let mut processor = GraphProcessor::new();
        processor.prepare(&plan);
        Self { graph, plan, processor, frame: 0 }
    }

    fn edit(&mut self, change: impl FnOnce(&mut GraphNode)) {
        change(&mut self.graph.nodes[1]);
        let plan = compile_graph(&self.graph).unwrap();
        self.processor.retarget(&self.plan, &plan);
        self.plan = plan;
    }

    /// Runs a 200 Hz tone at `level` and returns the limiter's output.
    fn run(&mut self, milliseconds: usize, level: f64) -> Vec<f64> {
        let mut output = Vec::new();
        for _ in 0..milliseconds / 5 {
            let mut block = [Frame::SILENT; QUANTUM_FRAMES];
            for frame in &mut block {
                let sample = (level * (std::f64::consts::TAU * 200.0 * self.frame as f64 / 48_000.0).sin()) as f32;
                *frame = Frame::new(sample, sample);
                self.frame += 1;
            }
            let views: [&[Frame]; 32] = std::array::from_fn(|i| if i == 0 { &block[..] } else { &[][..] });
            self.processor.process(&self.plan, &views, true);
            output.extend(self.processor.output(1).iter().map(|f| f64::from(f.left)));
        }
        output
    }
}

fn peak(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0, |a, b| a.max(b.abs()))
}

/// The largest step between neighbouring samples; a click is a large one.
fn step(samples: &[f64]) -> f64 {
    samples.windows(2).fold(0.0, |a, w| a.max((w[1] - w[0]).abs()))
}

const TONE_STEP: f64 = std::f64::consts::TAU * 200.0 / 48_000.0;

#[test]
fn a_quieter_programme_returns_at_its_own_level() {
    for kind in ["limiter", "compressor"] {
        for release in [5.0, 120.0, 2000.0] {
            let mut bench = Bench::new(kind, release);
            let loud = bench.run(200, 0.95);
            assert!(peak(&loud) <= CEILING + 1e-6, "{kind}: limiting");
            bench.edit(|n| n.bypass = true);
            bench.run(50, 0.2);
            bench.edit(|n| n.bypass = false);
            let back = bench.run(20, 0.2);
            assert!((peak(&back) - 0.2).abs() < 1e-4, "{kind}, release {release}: {} instead of 0.2", peak(&back));
        }
    }
}

#[test]
fn a_loud_programme_is_limited_from_its_first_sample_back() {
    for kind in ["limiter", "compressor"] {
        let mut bench = Bench::new(kind, 120.0);
        bench.run(200, 0.95);
        bench.edit(|n| n.bypass = true);
        let bypassed = bench.run(50, 0.95);
        assert!(peak(&bypassed) > 0.9, "bypass passes the programme");
        bench.edit(|n| n.bypass = false);
        assert!(peak(&bench.run(50, 0.95)) <= CEILING + 1e-6, "{kind}");
    }
}

#[test]
fn repeated_switching_adds_no_clicks() {
    // At any moment, including half way through the 10 ms fade.
    for gap in [5, 10, 15, 50] {
        let mut bench = Bench::new("limiter", 500.0);
        let mut output = bench.run(200, 0.95);
        output.drain(..480); // the source's own start
        for _ in 0..10 {
            bench.edit(|n| n.bypass = true);
            output.extend(bench.run(gap, 0.4));
            bench.edit(|n| n.bypass = false);
            output.extend(bench.run(gap, 0.4));
        }
        // Allow the tone's own slope at the loud level plus the 10 ms fade.
        let allowed = TONE_STEP * 0.95 + 0.6 / 480.0 + 0.002;
        let quiet = &output[200 * 48 - 480 + 1..];
        assert!(step(quiet) < allowed, "gap {gap} ms: step {}", step(quiet));
    }
}

#[test]
fn a_mode_change_leaves_no_old_reduction_behind() {
    let mut bench = Bench::new("compressor", 2000.0);
    bench.run(200, 0.95);
    bench.edit(|n| {
        n.compressor.mode = "compress".into();
        n.compressor.threshold_db = 0.0;
    });
    bench.run(50, 0.2);
    bench.edit(|n| n.compressor.mode = "limit".into());
    bench.run(15, 0.2);
    let back = bench.run(20, 0.2);
    assert!((peak(&back) - 0.2).abs() < 1e-3, "{}", peak(&back));
}
