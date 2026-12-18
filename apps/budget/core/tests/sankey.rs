mod common;

use budget_core::sankey::{Margin, SankeyOptions, layout, leaf_count};
use budget_core::{Budget, build_flow, summarize_budget, without_items};
use common::{deficit_budget, income, test_budget};

const OPTIONS: SankeyOptions = SankeyOptions {
    width: 900.0,
    height: 400.0,
    margin: Margin { top: 16.0, right: 170.0, bottom: 28.0, left: 130.0 },
    node_width: 10.0,
    node_padding: 30.0,
    iterations: 64,
};

fn flow_of(budget: &Budget) -> budget_core::Flow {
    build_flow(budget, &summarize_budget(budget))
}

fn assert_fits(budget: &Budget) {
    let flow = flow_of(budget);
    let result = layout(&flow, &OPTIONS);
    assert_eq!(result.nodes.len(), flow.nodes.len());
    assert_eq!(result.bands.len(), flow.links.len());
    let (top, bottom) = (OPTIONS.margin.top, OPTIONS.height - OPTIONS.margin.bottom);
    let (left, right) = (OPTIONS.margin.left, OPTIONS.width - OPTIONS.margin.right);
    for node in &result.nodes {
        assert!(node.y >= top - 1e-6 && node.y + node.height <= bottom + 1e-6, "{node:?} outside");
        assert!(node.x >= left - 1e-6 && node.x + node.width <= right + 1e-6, "{node:?} outside");
    }
    // Nodes in one column keep their order and do not overlap.
    for (a, first) in result.nodes.iter().enumerate() {
        for second in result.nodes.iter().skip(a + 1) {
            if first.x == second.x {
                assert!(first.y + first.height <= second.y + 1e-6, "{first:?} overlaps {second:?}");
            }
        }
    }
    // Band widths add up to the node heights on both ends.
    for (index, node) in result.nodes.iter().enumerate() {
        let outgoing: f64 = result.bands.iter().filter(|b| b.source == index).map(|b| b.width).sum();
        let incoming: f64 = result.bands.iter().filter(|b| b.target == index).map(|b| b.width).sum();
        assert!((outgoing.max(incoming) - node.height).abs() < 1e-6);
    }
}

#[test]
fn lays_out_budgets_inside_the_drawing() {
    assert_fits(&test_budget());
    assert_fits(&deficit_budget());
    let mut two_incomes = test_budget();
    two_incomes.incomes.push(income("income-2", "Nebenjob", 800.0));
    assert_fits(&two_incomes);
}

#[test]
fn puts_sources_left_and_end_points_in_the_last_column() {
    let flow = flow_of(&test_budget());
    let result = layout(&flow, &OPTIONS);
    let x_of = |name: &str| result.nodes[flow.nodes.iter().position(|n| n.name == name).unwrap()].x;
    assert_eq!(x_of("Lohn"), OPTIONS.margin.left);
    let last = OPTIONS.width - OPTIONS.margin.right - OPTIONS.node_width;
    // «Wohnen» has no items, so it ends in the last column like the items.
    for name in ["Wohnen", "Handy", "ETF", "Nicht verteilt"] {
        assert!((x_of(name) - last).abs() < 1e-6, "{name}");
    }
    assert!(x_of("Abos") > x_of("Lohn") && x_of("Abos") < last);
    assert_eq!(leaf_count(&flow), 5);
    assert_eq!(leaf_count(&without_items(&flow)), 4);
}

#[test]
fn draws_bands_from_source_to_target() {
    let flow = flow_of(&test_budget());
    let result = layout(&flow, &OPTIONS);
    let band = result.bands[0];
    assert!(band.target_x > band.source_x);
    assert!(band.path().starts_with('M'));
    assert_eq!(layout(&flow_of(&Budget::default()), &OPTIONS), Default::default());
}
