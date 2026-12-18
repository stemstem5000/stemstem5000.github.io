//! Geometry of the flow diagram (Sankey): positions of nodes and bands.
//!
//! The same layout the TypeScript app got from Recharts: columns by depth with
//! all end points (nodes without outflow) in the last column, node heights
//! proportional to their value, and a few rounds of relaxation that move each
//! node towards the nodes it is connected to, without changing the order
//! within a column.

use crate::flow::Flow;
use crate::math::sum;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margin {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SankeyOptions {
    /// Size of the whole drawing, margins included.
    pub width: f64,
    pub height: f64,
    pub margin: Margin,
    pub node_width: f64,
    /// Vertical gap between nodes of one column.
    pub node_padding: f64,
    pub iterations: usize,
}

/// A node as a rectangle in drawing coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A band from the right edge of its source to the left edge of its target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub source: usize,
    pub target: usize,
    /// Thickness of the band.
    pub width: f64,
    pub source_x: f64,
    pub source_y: f64,
    pub target_x: f64,
    pub target_y: f64,
}

impl Band {
    /// SVG path along the centre line of the band (stroke it with `width`).
    pub fn path(&self) -> String {
        let control_x = (self.source_x + self.target_x) / 2.0;
        format!(
            "M{:.2},{:.2} C{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}",
            self.source_x,
            self.source_y,
            control_x,
            self.source_y,
            control_x,
            self.target_y,
            self.target_x,
            self.target_y
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SankeyLayout {
    /// Same order as the flow's nodes.
    pub nodes: Vec<NodeBox>,
    /// Same order as the flow's links.
    pub bands: Vec<Band>,
}

/// Nodes without outgoing links: the end points that need a row each.
pub fn leaf_count(flow: &Flow) -> usize {
    (0..flow.nodes.len()).filter(|i| !flow.links.iter().any(|l| l.source == *i)).count()
}

struct Node {
    value: f64,
    depth: usize,
    x: f64,
    y: f64,
    dy: f64,
    incoming: Vec<usize>,
    outgoing: Vec<usize>,
}

impl Node {
    fn center(&self) -> f64 {
        self.y + self.dy / 2.0
    }
}

fn set_depth_of_targets(nodes: &mut [Node], links: &[crate::flow::FlowLink], index: usize) {
    for link in nodes[index].outgoing.clone() {
        let target = links[link].target;
        if nodes[target].depth <= nodes[index].depth {
            nodes[target].depth = nodes[index].depth + 1;
            set_depth_of_targets(nodes, links, target);
        }
    }
}

pub fn layout(flow: &Flow, options: &SankeyOptions) -> SankeyLayout {
    let links = &flow.links;
    let inner_width = (options.width - options.margin.left - options.margin.right).max(0.0);
    let inner_height = (options.height - options.margin.top - options.margin.bottom).max(0.0);
    let padding = options.node_padding;

    let mut nodes: Vec<Node> = (0..flow.nodes.len())
        .map(|i| {
            let incoming: Vec<usize> = (0..links.len()).filter(|l| links[*l].target == i).collect();
            let outgoing: Vec<usize> = (0..links.len()).filter(|l| links[*l].source == i).collect();
            let value_in = sum(incoming.iter().map(|l| links[*l].value));
            let value_out = sum(outgoing.iter().map(|l| links[*l].value));
            Node { value: value_in.max(value_out), depth: 0, x: 0.0, y: 0.0, dy: 0.0, incoming, outgoing }
        })
        .collect();

    // Columns: depth from the sources; end points move to the last column.
    for i in 0..nodes.len() {
        if nodes[i].incoming.is_empty() {
            set_depth_of_targets(&mut nodes, links, i);
        }
    }
    let max_depth = nodes.iter().map(|n| n.depth).max().unwrap_or(0);
    let column_width = if max_depth > 0 { (inner_width - options.node_width) / max_depth as f64 } else { 0.0 };
    for node in &mut nodes {
        if node.outgoing.is_empty() {
            node.depth = max_depth;
        }
        node.x = node.depth as f64 * column_width;
    }
    let columns: Vec<Vec<usize>> = (0..=max_depth)
        .map(|depth| (0..nodes.len()).filter(|i| nodes[*i].depth == depth).collect::<Vec<_>>())
        .filter(|column| !column.is_empty())
        .collect();

    // One scale for all columns, so that the fullest column fits the height.
    let scale = columns
        .iter()
        .map(|column| {
            let total = sum(column.iter().map(|i| nodes[*i].value));
            let free = inner_height - (column.len() as f64 - 1.0) * padding;
            if total > 0.0 { free / total } else { f64::INFINITY }
        })
        .fold(f64::INFINITY, f64::min);
    let scale = if scale.is_finite() { scale.max(0.0) } else { 0.0 };
    for column in &columns {
        for (position, &i) in column.iter().enumerate() {
            nodes[i].y = position as f64;
            nodes[i].dy = nodes[i].value * scale;
        }
    }
    let link_width: Vec<f64> = links.iter().map(|l| l.value * scale).collect();

    let resolve_collisions = |nodes: &mut [Node]| {
        for column in &columns {
            let mut y0 = 0.0;
            for &i in column {
                let overlap = y0 - nodes[i].y;
                if overlap > 0.0 {
                    nodes[i].y += overlap;
                }
                y0 = nodes[i].y + nodes[i].dy + padding;
            }
            // Push back up from the bottom edge if the column overflows.
            let mut y0 = inner_height + padding;
            for &i in column.iter().rev() {
                let overflow = nodes[i].y + nodes[i].dy + padding - y0;
                if overflow > 0.0 {
                    nodes[i].y -= overflow;
                    y0 = nodes[i].y;
                } else {
                    break;
                }
            }
        }
    };
    // Moves each node towards the weighted centre of its neighbours on one side.
    let relax = |nodes: &mut [Node], alpha: f64, towards_targets: bool| {
        let order: Box<dyn Iterator<Item = &Vec<usize>>> =
            if towards_targets { Box::new(columns.iter().rev()) } else { Box::new(columns.iter()) };
        for column in order {
            for &i in column {
                let connected = if towards_targets { &nodes[i].outgoing } else { &nodes[i].incoming };
                if connected.is_empty() {
                    continue;
                }
                let other = |l: usize| if towards_targets { links[l].target } else { links[l].source };
                let total = sum(connected.iter().map(|l| links[*l].value));
                let weighted = sum(connected.iter().map(|l| nodes[other(*l)].center() * links[*l].value));
                if total > 0.0 {
                    let shift = (weighted / total - nodes[i].center()) * alpha;
                    nodes[i].y += shift;
                }
            }
        }
    };

    resolve_collisions(&mut nodes);
    let mut alpha = 1.0;
    for _ in 0..options.iterations {
        alpha *= 0.99;
        relax(&mut nodes, alpha, true);
        resolve_collisions(&mut nodes);
        relax(&mut nodes, alpha, false);
        resolve_collisions(&mut nodes);
    }

    // Stack the bands at both ends, ordered by the position of the other end.
    let mut source_offset = vec![0.0; links.len()];
    let mut target_offset = vec![0.0; links.len()];
    for node in &nodes {
        let mut outgoing = node.outgoing.clone();
        outgoing.sort_by(|a, b| nodes[links[*a].target].y.total_cmp(&nodes[links[*b].target].y));
        let mut offset = 0.0;
        for l in outgoing {
            source_offset[l] = offset;
            offset += link_width[l];
        }
        let mut incoming = node.incoming.clone();
        incoming.sort_by(|a, b| nodes[links[*a].source].y.total_cmp(&nodes[links[*b].source].y));
        let mut offset = 0.0;
        for l in incoming {
            target_offset[l] = offset;
            offset += link_width[l];
        }
    }

    let (left, top) = (options.margin.left, options.margin.top);
    SankeyLayout {
        nodes: nodes
            .iter()
            .map(|n| NodeBox { x: left + n.x, y: top + n.y, width: options.node_width, height: n.dy })
            .collect(),
        bands: links
            .iter()
            .enumerate()
            .map(|(l, link)| {
                let (source, target) = (&nodes[link.source], &nodes[link.target]);
                Band {
                    source: link.source,
                    target: link.target,
                    width: link_width[l],
                    source_x: left + source.x + options.node_width,
                    source_y: top + source.y + source_offset[l] + link_width[l] / 2.0,
                    target_x: left + target.x,
                    target_y: top + target.y + target_offset[l] + link_width[l] / 2.0,
                }
            })
            .collect(),
    }
}
