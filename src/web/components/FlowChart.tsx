import { useLayoutEffect, useRef, useState } from 'react';
import { ResponsiveContainer, Sankey, Tooltip } from 'recharts';
import { withoutItems, type Flow, type FlowNode } from '../../domain';
import { formatChf } from '../format';
import { categoryColor } from './colors';

const NODE_WIDTH = 10;
const ROW_HEIGHT = 46;
const MIN_HEIGHT = 320;
/** Below this width, the diagram shows categories only so it fits without scrolling sideways. */
const COMPACT_BELOW = 640;

const nodeColor = (node: FlowNode): string => {
  switch (node.kind) {
    case 'income':
    case 'hub':
      return 'var(--income)';
    case 'unassigned':
      return 'var(--series-neutral)';
    case 'deficit':
      return 'var(--critical)';
    default:
      return categoryColor(node.categoryIndex);
  }
};

interface NodeProps {
  compact: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  payload: FlowNode & { value: number };
}

const FlowNodeShape = ({ compact, x, y, width, height, payload }: NodeProps) => {
  // Compact: every label sits right of its node; sources are labelled near their top edge.
  const isSource = payload.kind === 'income' || payload.kind === 'deficit';
  const labelLeft = isSource && !compact;
  const textX = labelLeft ? x - 8 : x + width + 8;
  const centerY = compact && isSource ? y + Math.min(height / 2, 18) : y + height / 2;
  return (
    <g>
      <rect x={x} y={y} width={width} height={Math.max(height, 1)} rx={2} fill={nodeColor(payload)} />
      <text x={textX} y={centerY - 1} textAnchor={labelLeft ? 'end' : 'start'} className="flow__label">{payload.name}</text>
      <text x={textX} y={centerY + 13} textAnchor={labelLeft ? 'end' : 'start'} className="flow__value">{formatChf(payload.value)}</text>
    </g>
  );
};

interface LinkProps {
  sourceX: number;
  targetX: number;
  sourceY: number;
  targetY: number;
  sourceControlX: number;
  targetControlX: number;
  linkWidth: number;
  payload: { target: FlowNode };
}

const FlowLinkShape = ({ sourceX, targetX, sourceY, targetY, sourceControlX, targetControlX, linkWidth, payload }: LinkProps) => (
  <path
    d={`M${sourceX},${sourceY} C${sourceControlX},${sourceY} ${targetControlX},${targetY} ${targetX},${targetY}`}
    fill="none"
    stroke={nodeColor(payload.target)}
    strokeOpacity={0.28}
    strokeWidth={Math.max(linkWidth, 1)}
  />
);

/** Width of an element, updated on resize. */
const useWidth = () => {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState<number>();
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry!.contentRect.width));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return [ref, width] as const;
};

/** Sankey diagram: where the monthly income goes (rendered inside BudgetChart). */
export const FlowChart = ({ flow: fullFlow }: { flow: Flow }) => {
  const [ref, width] = useWidth();
  const compact = width !== undefined && width < COMPACT_BELOW;
  const flow = compact ? withoutItems(fullFlow) : fullFlow;
  const leaves = flow.nodes.filter((_, i) => !flow.links.some((l) => l.source === i)).length;
  const height = Math.max(compact ? 260 : MIN_HEIGHT, leaves * ROW_HEIGHT);
  const margin = compact ? { top: 16, right: 120, bottom: 28, left: 4 } : { top: 16, right: 170, bottom: 28, left: 130 };
  const hasItems = fullFlow.nodes.some((n) => n.kind === 'item');

  return (
    <div ref={ref} className={compact ? 'flow--compact' : 'flow-scroll'}>
      {width !== undefined && (
        <div className="flow">
          <ResponsiveContainer width="100%" height={height}>
            <Sankey
              data={flow}
              nodeWidth={NODE_WIDTH}
              nodePadding={compact ? 24 : 30}
              iterations={64}
              sort={false}
              margin={margin}
              node={(props: unknown) => <FlowNodeShape {...(props as NodeProps)} compact={compact} />}
              link={(props: unknown) => <FlowLinkShape {...(props as LinkProps)} />}
            >
              <Tooltip
                formatter={(value) => formatChf(Number(value))}
                contentStyle={{ background: 'var(--surface-1)', border: '1px solid var(--border)', borderRadius: 8, color: 'var(--text-primary)' }}
                itemStyle={{ color: 'var(--text-primary)' }}
              />
            </Sankey>
          </ResponsiveContainer>
        </div>
      )}
      {compact && hasItems && <p className="flow__note">Die einzelnen Positionen findest du in der Tabelle unten.</p>}
    </div>
  );
};
