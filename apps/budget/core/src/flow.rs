//! Flow diagram (Sankey) of a budget: incomes → (total income) → categories → items.
//! With a single income, the income itself is the hub. Unassigned income
//! flows into «Nicht verteilt»; a deficit enters as «Fehlbetrag».

use spaces_core::lang::tr;
use std::collections::HashMap;

use crate::budget::Budget;
use crate::summary::BudgetSummary;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowNodeKind {
    Income,
    Hub,
    Category,
    Item,
    Unassigned,
    Deficit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowNode {
    pub name: String,
    pub kind: FlowNodeKind,
    pub value: f64,
    /// Position of the category, so colours stay stable; None for other nodes.
    pub category_index: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowLink {
    pub source: usize,
    pub target: usize,
    pub value: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub nodes: Vec<FlowNode>,
    pub links: Vec<FlowLink>,
}

impl Flow {
    fn add_node(&mut self, name: &str, kind: FlowNodeKind, value: f64, category_index: Option<usize>) -> usize {
        self.nodes.push(FlowNode { name: name.to_owned(), kind, value, category_index });
        self.nodes.len() - 1
    }

    fn link(&mut self, source: usize, target: usize, value: f64) {
        if value > 0.0 {
            self.links.push(FlowLink { source, target, value });
        }
    }
}

pub fn build_flow(budget: &Budget, summary: &BudgetSummary) -> Flow {
    let mut flow = Flow::default();
    let incomes: Vec<_> = budget.incomes.iter().filter(|i| i.amount > 0.0).collect();
    let deficit = (-summary.unassigned).max(0.0);
    let needs_hub = incomes.len() != 1 || deficit > 0.0;

    let hub = if needs_hub {
        let mut sources: Vec<(usize, f64)> = incomes
            .iter()
            .map(|income| (flow.add_node(&income.name, FlowNodeKind::Income, income.amount, None), income.amount))
            .collect();
        if deficit > 0.0 {
            sources.push((flow.add_node(tr("Fehlbetrag", "Shortfall"), FlowNodeKind::Deficit, deficit, None), deficit));
        }
        let hub = flow.add_node("Budget", FlowNodeKind::Hub, summary.income + deficit, None);
        for (source, value) in sources {
            flow.link(source, hub, value);
        }
        hub
    } else {
        let income = incomes[0];
        flow.add_node(&income.name, FlowNodeKind::Income, income.amount, None)
    };

    for (category_index, category) in summary.categories.iter().enumerate() {
        if category.total <= 0.0 {
            continue;
        }
        let node = flow.add_node(&category.name, FlowNodeKind::Category, category.total, Some(category_index));
        flow.link(hub, node, category.total);
        for item in category.items.iter().filter(|item| item.amount > 0.0) {
            let item_node = flow.add_node(&item.name, FlowNodeKind::Item, item.amount, Some(category_index));
            flow.link(node, item_node, item.amount);
        }
    }

    if summary.unassigned > 0.0 {
        let node =
            flow.add_node(tr("Nicht verteilt", "Not allocated"), FlowNodeKind::Unassigned, summary.unassigned, None);
        flow.link(hub, node, summary.unassigned);
    }

    // Drop nodes without any flow (e.g. an income of 0 when nothing else is entered).
    prune(&flow, |_| true)
}

/// Keeps the nodes matching `keep` that still have a link, and re-indexes the links.
fn prune(flow: &Flow, keep: impl Fn(&FlowNode) -> bool) -> Flow {
    let links: Vec<&FlowLink> =
        flow.links.iter().filter(|l| keep(&flow.nodes[l.source]) && keep(&flow.nodes[l.target])).collect();
    let mut remap = HashMap::new();
    let mut nodes = Vec::new();
    for (index, node) in flow.nodes.iter().enumerate() {
        if links.iter().any(|l| l.source == index || l.target == index) {
            remap.insert(index, nodes.len());
            nodes.push(node.clone());
        }
    }
    let links =
        links.iter().map(|l| FlowLink { source: remap[&l.source], target: remap[&l.target], value: l.value }).collect();
    Flow { nodes, links }
}

/// The flow down to category level only, for narrow screens.
pub fn without_items(flow: &Flow) -> Flow {
    prune(flow, |node| node.kind != FlowNodeKind::Item)
}
