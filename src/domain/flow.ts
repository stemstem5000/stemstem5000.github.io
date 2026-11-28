import type { BudgetSummary } from './summary';
import type { Budget } from './budget';

/**
 * Flow diagram (Sankey) of a budget: incomes → (total income) → categories → items.
 * With a single income, the income itself is the hub. Unassigned income
 * flows into «Nicht verteilt»; a deficit enters as «Fehlbetrag».
 */

export type FlowNodeKind = 'income' | 'hub' | 'category' | 'item' | 'unassigned' | 'deficit';

export interface FlowNode {
  name: string;
  kind: FlowNodeKind;
  value: number;
  /** Position of the category, so colours stay stable; -1 for other nodes. */
  categoryIndex: number;
}

export interface FlowLink {
  source: number;
  target: number;
  value: number;
}

export interface Flow {
  nodes: FlowNode[];
  links: FlowLink[];
}

export const buildFlow = (budget: Budget, summary: BudgetSummary): Flow => {
  const nodes: FlowNode[] = [];
  const links: FlowLink[] = [];
  const addNode = (node: FlowNode): number => nodes.push(node) - 1;
  const link = (source: number, target: number, value: number) => {
    if (value > 0) links.push({ source, target, value });
  };

  const incomes = budget.incomes.filter((i) => i.amount > 0);
  const deficit = Math.max(0, -summary.unassigned);
  const needsHub = incomes.length !== 1 || deficit > 0;

  let hub: number;
  if (needsHub) {
    const sources = incomes.map((income) => ({ index: addNode({ name: income.name, kind: 'income', value: income.amount, categoryIndex: -1 }), value: income.amount }));
    if (deficit > 0) sources.push({ index: addNode({ name: 'Fehlbetrag', kind: 'deficit', value: deficit, categoryIndex: -1 }), value: deficit });
    hub = addNode({ name: 'Budget', kind: 'hub', value: summary.income + deficit, categoryIndex: -1 });
    sources.forEach((s) => link(s.index, hub, s.value));
  } else {
    const [income] = incomes;
    hub = addNode({ name: income!.name, kind: 'income', value: income!.amount, categoryIndex: -1 });
  }

  summary.categories.forEach((category, categoryIndex) => {
    if (category.total <= 0) return;
    const node = addNode({ name: category.name, kind: 'category', value: category.total, categoryIndex });
    link(hub, node, category.total);
    category.items.forEach((item) => {
      if (item.amount <= 0) return;
      link(node, addNode({ name: item.name, kind: 'item', value: item.amount, categoryIndex }), item.amount);
    });
  });

  if (summary.unassigned > 0) {
    link(hub, addNode({ name: 'Nicht verteilt', kind: 'unassigned', value: summary.unassigned, categoryIndex: -1 }), summary.unassigned);
  }

  // Drop nodes without any flow (e.g. an income of 0 when nothing else is entered).
  const used = new Set(links.flatMap((l) => [l.source, l.target]));
  const remap = new Map<number, number>();
  const kept = nodes.filter((_, i) => used.has(i) && remap.set(i, remap.size));
  return { nodes: kept, links: links.map((l) => ({ ...l, source: remap.get(l.source)!, target: remap.get(l.target)! })) };
};
