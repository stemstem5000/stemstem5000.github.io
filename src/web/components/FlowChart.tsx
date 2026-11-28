import { ResponsiveContainer, Sankey, Tooltip } from 'recharts';
import type { Flow, FlowNode } from '../../domain';
import { formatChf } from '../format';
import { categoryColor } from './colors';

const NODE_WIDTH = 10;
const ROW_HEIGHT = 46;
const MIN_HEIGHT = 320;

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
  x: number;
  y: number;
  width: number;
  height: number;
  payload: FlowNode & { value: number };
}

const FlowNodeShape = ({ x, y, width, height, payload }: NodeProps) => {
  const labelLeft = payload.kind === 'income' || payload.kind === 'deficit';
  const textX = labelLeft ? x - 8 : x + width + 8;
  const centerY = y + height / 2;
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

/** Sankey diagram: where the monthly income goes. */
export const FlowChart = ({ flow }: { flow: Flow }) => {
  const leaves = flow.nodes.filter((_, i) => !flow.links.some((l) => l.source === i)).length;
  const height = Math.max(MIN_HEIGHT, leaves * ROW_HEIGHT);

  return (
    <section className="card">
      <h2>Flussdiagramm</h2>
      <p className="muted">Wohin dein Einkommen jeden Monat fliesst</p>
      {flow.links.length === 0 ? (
        <p className="empty">Trage unter «Eingaben» ein Einkommen und Kategorien ein, dann erscheint hier das Diagramm.</p>
      ) : (
        <div className="flow-scroll">
          <div className="flow">
            <ResponsiveContainer width="100%" height={height}>
              <Sankey
                data={flow}
                nodeWidth={NODE_WIDTH}
                nodePadding={30}
                iterations={64}
                sort={false}
                margin={{ top: 16, right: 170, bottom: 28, left: 130 }}
                node={(props: unknown) => <FlowNodeShape {...(props as NodeProps)} />}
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
        </div>
      )}
    </section>
  );
};
