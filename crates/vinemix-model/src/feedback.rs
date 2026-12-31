//! Feedback that leaves the graph through a virtual cable and comes back in.
//!
//! A graph never contains a circle of its own (`compile_graph`), but a
//! virtual cable joins a playback endpoint to a recording endpoint outside
//! it: a Microphone node that records the cable a Virtual output plays into
//! hears VineMix itself. If its sound can reach that output again, the level
//! climbs until it clips.
//!
//! The engine and the desktop use this one rule. It reports only what the
//! device inventory proves. Sound that another program or a mixer such as
//! Voicemeeter sends back is not visible from here.

use crate::config::{AudioGraph, GraphNode};
use crate::identity;
use crate::status::Endpoint;

/// A capture node that hears an output it feeds. Both are node IDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CableLoop {
    pub source: String,
    pub sink: String,
}

/// The endpoint `node` uses, or used when it was last present.
fn endpoint_of<'a>(node: &GraphNode, devices: &'a [Endpoint], direction: &str) -> Option<&'a Endpoint> {
    if !node.device.assigned() {
        return None;
    }
    identity::resolve(devices, &node.device, direction).active().or_else(|| identity::exact(devices, &node.device, direction))
}

/// The number in a Virtual Audio Cable endpoint description ("Line 2").
fn line_number(description: &str) -> Option<u32> {
    let (word, number) = description.trim().split_once(' ')?;
    if word.eq_ignore_ascii_case("line") { number.trim().parse().ok() } else { None }
}

/// Whether what is played into `render` arrives at `capture` unchanged.
fn same_cable(devices: &[Endpoint], render: &Endpoint, capture: &Endpoint) -> bool {
    let interface = &render.interface_name;
    if !render.is_virtual || !capture.is_virtual || interface.is_empty() || !interface.eq_ignore_ascii_case(&capture.interface_name) {
        return false;
    }
    match (render.transport.as_str(), capture.transport.as_str()) {
        ("vbCable", "vbCable") => true,
        ("vacLite", "vacLite") => {
            // The full Virtual Audio Cable has several independent lines on
            // one interface. Without their numbers only a single line is
            // certain to be the same cable.
            match (line_number(&render.description), line_number(&capture.description)) {
                (Some(a), Some(b)) => a == b,
                _ => devices.iter().filter(|e| e.direction == "render" && e.interface_name.eq_ignore_ascii_case(interface)).count() == 1,
            }
        }
        // Another plain cable ("VB-Audio Hi-Fi Cable"). A virtual mixer has
        // its own routing, so its endpoints prove nothing.
        ("otherVirtual", "otherVirtual") => {
            let name = interface.to_ascii_lowercase();
            name.contains("cable") && !name.contains("voicemeeter")
        }
        _ => false,
    }
}

/// Every capture node whose sound returns to it through a virtual cable.
/// Mute and bypass do not matter: either can be switched at any time. A
/// trigger cable carries no sound into the output, so it never closes a loop.
pub fn cable_loops(graph: &AudioGraph, devices: &[Endpoint]) -> Vec<CableLoop> {
    let nodes = &graph.nodes;
    let of = |kinds: [&str; 2], direction: &'static str| -> Vec<(usize, &Endpoint)> {
        let nodes = nodes.iter().enumerate().filter(|(_, n)| kinds.contains(&n.kind.as_str()));
        nodes.filter_map(|(i, n)| endpoint_of(n, devices, direction).map(|e| (i, e))).filter(|(_, e)| e.is_virtual).collect()
    };
    let sources = of(["microphone", "virtualInput"], "capture");
    let sinks = of(["output", "virtualOutput"], "render");
    let mut cables: Vec<(usize, usize)> = Vec::new(); // (sink, source)
    for &(sink, render) in &sinks {
        cables.extend(sources.iter().filter(|(_, capture)| same_cable(devices, render, capture)).map(|&(source, _)| (sink, source)));
    }
    let mut found = Vec::new();
    for &(source, _) in &sources {
        if !cables.iter().any(|&(_, fed)| fed == source) {
            continue;
        }
        let mut seen = vec![false; nodes.len()];
        let mut pending = vec![source];
        'search: while let Some(at) = pending.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            for &(sink, fed) in cables.iter().filter(|&&(sink, _)| sink == at) {
                if fed == source {
                    found.push(CableLoop { source: nodes[source].id.clone(), sink: nodes[sink].id.clone() });
                    break 'search;
                }
                pending.push(fed);
            }
            for edge in graph.edges.iter().filter(|e| e.kind == "audio" && e.from == nodes[at].id) {
                pending.extend(nodes.iter().position(|n| n.id == edge.to));
            }
        }
    }
    found
}

/// Why changing `before` into `after` is refused: it would close a loop that
/// is not there yet. A workspace that already contains one stays editable,
/// so that it can be repaired.
pub fn new_loop_error(before: &AudioGraph, after: &AudioGraph, devices: &[Endpoint]) -> Option<String> {
    let loops = cable_loops(after, devices);
    if loops.is_empty() {
        return None;
    }
    let known = cable_loops(before, devices);
    let added = loops.iter().find(|l| !known.iter().any(|k| k.source == l.source))?;
    let name = |id: &str, fallback: &str| {
        let name = after.nodes.iter().find(|n| n.id == id).map_or("", |n| n.name.trim());
        if name.is_empty() { fallback.to_owned() } else { format!("\u{201c}{name}\u{201d}") }
    };
    let (source, sink) = (name(&added.source, "the input"), name(&added.sink, "the output"));
    Some(format!(
        "This would cause feedback: {source} records the cable that {sink} plays into."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DeviceBinding, GraphEdge};

    fn endpoint(id: &str, direction: &str, transport: &str, interface: &str, description: &str) -> Endpoint {
        Endpoint {
            id: id.into(),
            direction: direction.into(),
            state: "Active".into(),
            is_virtual: transport != "physical",
            transport: transport.into(),
            interface_name: interface.into(),
            description: description.into(),
            ..Endpoint::default()
        }
    }

    fn inventory() -> Vec<Endpoint> {
        vec![
            endpoint("vac-out", "render", "vacLite", "Virtual Audio Cable", "Line 1"),
            endpoint("vac-in", "capture", "vacLite", "Virtual Audio Cable", "Line 1"),
            endpoint("vb-out", "render", "vbCable", "VB-Audio Virtual Cable", "CABLE Input"),
            endpoint("vb-in", "capture", "vbCable", "VB-Audio Virtual Cable", "CABLE Output"),
            endpoint("hifi-out", "render", "otherVirtual", "VB-Audio Hi-Fi Cable", "Hi-Fi Cable Input"),
            endpoint("hifi-in", "capture", "otherVirtual", "VB-Audio Hi-Fi Cable", "Hi-Fi Cable Output"),
            endpoint("vm-out", "render", "otherVirtual", "VB-Audio Voicemeeter VAIO", "Voicemeeter Input"),
            endpoint("vm-in", "capture", "otherVirtual", "VB-Audio Voicemeeter VAIO", "Voicemeeter Out B1"),
            endpoint("desk-out", "render", "physical", "Example USB Audio", "Speakers"),
            endpoint("desk-in", "capture", "physical", "Example USB Audio", "Microphone"),
        ]
    }

    fn node(id: &str, kind: &str, device: &str) -> GraphNode {
        let mut node = GraphNode::new(id, kind, id, 0.0, 0.0);
        node.device = DeviceBinding { id: device.into(), ..DeviceBinding::default() };
        node
    }

    fn graph(nodes: Vec<GraphNode>, cables: &[(&str, &str)]) -> AudioGraph {
        let edges = cables.iter().map(|(from, to)| GraphEdge::audio(&format!("{from}-{to}"), from, to)).collect();
        AudioGraph { nodes, edges, ..AudioGraph::default() }
    }

    fn sources(graph: &AudioGraph) -> Vec<String> {
        cable_loops(graph, &inventory()).into_iter().map(|l| l.source).collect()
    }

    #[test]
    fn a_microphone_on_the_virtual_output_cable_is_a_loop() {
        let direct = graph(vec![node("mic", "microphone", "vac-in"), node("send", "virtualOutput", "vac-out")], &[("mic", "send")]);
        assert_eq!(sources(&direct), ["mic"]);
        let mut through = graph(
            vec![node("mic", "microphone", "vac-in"), node("mix", "mix", ""), node("send", "virtualOutput", "vac-out")],
            &[("mic", "mix"), ("mix", "send")],
        );
        assert_eq!(sources(&through), ["mic"], "through processing");
        through.nodes[1].muted = true;
        assert_eq!(sources(&through), ["mic"], "mute is one click from sound");
        through.edges.pop();
        assert!(sources(&through).is_empty(), "no path, no loop");
        through.edges.push(GraphEdge { kind: "sidechain".into(), ..GraphEdge::audio("t", "mix", "send") });
        assert!(sources(&through).is_empty(), "a trigger carries no sound");
    }

    #[test]
    fn loops_across_two_cables_and_shared_outputs_are_found() {
        // Out through the Hi-Fi cable, back in, out through VAC, back in.
        let two = graph(
            vec![
                node("a", "microphone", "vac-in"),
                node("x", "output", "hifi-out"),
                node("b", "microphone", "hifi-in"),
                node("y", "virtualOutput", "vac-out"),
            ],
            &[("a", "x"), ("b", "y")],
        );
        assert_eq!(sources(&two), ["a", "b"]);
        let second_output = graph(
            vec![node("mic", "microphone", "vac-in"), node("one", "virtualOutput", "vac-out"), node("two", "virtualOutput", "vac-out"), node("desk", "microphone", "desk-in")],
            &[("desk", "one"), ("mic", "two")],
        );
        assert_eq!(sources(&second_output), ["mic"], "two output nodes on one cable");
    }

    #[test]
    fn ordinary_virtual_device_workflows_are_not_loops() {
        let usual = graph(
            vec![
                node("cable", "virtualInput", "vb-in"),
                node("desk", "microphone", "desk-in"),
                node("send", "virtualOutput", "vac-out"),
                node("listen", "output", "desk-out"),
            ],
            &[("cable", "listen"), ("cable", "send"), ("desk", "send"), ("desk", "listen")],
        );
        assert!(sources(&usual).is_empty());
        let monitor = graph(vec![node("hear", "microphone", "vac-in"), node("listen", "output", "desk-out"), node("send", "virtualOutput", "vac-out"), node("desk", "microphone", "desk-in")], &[("hear", "listen"), ("desk", "send")]);
        assert!(sources(&monitor).is_empty(), "listening to the send is allowed");
        let mixer = graph(vec![node("in", "microphone", "vm-in"), node("out", "output", "vm-out")], &[("in", "out")]);
        assert!(sources(&mixer).is_empty(), "a virtual mixer's routing is unknown");
    }

    #[test]
    fn separate_lines_of_one_driver_are_separate_cables() {
        let mut devices = inventory();
        devices.push(endpoint("vac2-in", "capture", "vacLite", "Virtual Audio Cable", "Line 2"));
        devices.push(endpoint("vac2-out", "render", "vacLite", "Virtual Audio Cable", "Line 2"));
        let across = graph(vec![node("mic", "microphone", "vac2-in"), node("send", "virtualOutput", "vac-out")], &[("mic", "send")]);
        assert!(cable_loops(&across, &devices).is_empty());
        let same = graph(vec![node("mic", "microphone", "vac2-in"), node("send", "virtualOutput", "vac2-out")], &[("mic", "send")]);
        assert_eq!(cable_loops(&same, &devices).len(), 1);
        // Renamed endpoints: certain only while the driver has one line.
        let mut renamed = inventory();
        renamed[0].description = "Send".into();
        let one = graph(vec![node("mic", "microphone", "vac-in"), node("send", "virtualOutput", "vac-out")], &[("mic", "send")]);
        assert_eq!(cable_loops(&one, &renamed).len(), 1);
        devices[0].description = "Send".into();
        assert!(cable_loops(&one, &devices).is_empty());
    }

    #[test]
    fn a_disconnected_cable_still_counts_and_an_unknown_one_does_not() {
        let looped = graph(vec![node("mic", "microphone", "vac-in"), node("send", "virtualOutput", "vac-out")], &[("mic", "send")]);
        let mut devices = inventory();
        devices[1].state = "Disabled".into();
        assert_eq!(cable_loops(&looped, &devices).len(), 1);
        assert!(cable_loops(&looped, &[]).is_empty());
    }

    #[test]
    fn only_a_new_loop_is_refused() {
        let devices = inventory();
        let safe = graph(vec![node("Room mic", "microphone", "vac-in"), node("Send", "virtualOutput", "vac-out")], &[]);
        let looped = graph(safe.nodes.clone(), &[("Room mic", "Send")]);
        let error = new_loop_error(&safe, &looped, &devices).expect("closing the loop is refused");
        assert!(error.ends_with("\u{201c}Room mic\u{201d} records the cable that \u{201c}Send\u{201d} plays into."), "{error}");
        let mut edited = looped.clone();
        edited.nodes[0].gain_db = -6.0;
        assert_eq!(new_loop_error(&looped, &edited, &devices), None, "a saved loop can still be edited");
        assert_eq!(new_loop_error(&looped, &safe, &devices), None, "and removed");
    }
}
