import { formatPaiseCompactInr, type PortfolioPnlDto } from "@/lib/api";

const W = 640;
const H = 160;

function clamp(n: bigint, lo: bigint, hi: bigint): bigint {
  return n < lo ? lo : n > hi ? hi : n;
}

/** Map integer-paise points to SVG coordinates using BigInt scaling only (no float money math). */
export function curveCoordinates(values: number[], width = W, height = H): Array<[number, number]> {
  if (values.length === 0) return [];
  const big = values.map((v) => BigInt(Math.trunc(v)));
  let min = big[0] as bigint;
  let max = big[0] as bigint;
  for (const v of big) {
    if (v < min) min = v;
    if (v > max) max = v;
  }
  if (min > 0n) min = 0n;
  if (max < 0n) max = 0n;
  const span = max - min === 0n ? 1n : max - min;
  const last = BigInt(Math.max(values.length - 1, 1));
  return big.map((v, i) => {
    const x = Number((BigInt(i) * BigInt(width)) / last);
    const y = Number(clamp(BigInt(height) - ((v - min) * BigInt(height)) / span, 0n, BigInt(height)));
    return [x, y];
  });
}

export interface PnlCurveProps {
  points: PortfolioPnlDto["intraday_curve"];
}

/** Intraday net P&L curve (`02.1`). Empty state is a flat baseline with a plain-English note. */
export function PnlCurve({ points }: PnlCurveProps) {
  const coords = curveCoordinates(points.map((p) => p.net_pnl_paise));
  if (coords.length === 0) {
    return (
      <p data-testid="pnl-curve-empty" className="py-8 text-center text-xs text-[#A0A8B8]">
        No trades yet today — the curve starts with your first closed trade.
      </p>
    );
  }
  const d = coords.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x},${y}`).join(" ");
  const lastPoint = points[points.length - 1];
  const up = (lastPoint?.net_pnl_paise ?? 0) >= 0;
  return (
    <svg
      role="img"
      aria-label={`Today's profit and loss curve, now ${formatPaiseCompactInr(lastPoint?.net_pnl_paise ?? 0)}`}
      viewBox={`0 0 ${W} ${H}`}
      className="h-40 w-full"
      data-testid="pnl-curve"
    >
      <line x1="0" y1={H} x2={W} y2={H} stroke="#232730" />
      <path d={d} fill="none" stroke={up ? "#22c55e" : "#f43f5e"} strokeWidth="2" />
    </svg>
  );
}

const SLICE_COLORS: Record<string, string> = {
  blue: "#3b82f6",
  emerald: "#10b981",
  amber: "#f59e0b",
  violet: "#8b5cf6",
  rose: "#f43f5e",
  cash: "#3b82f6",
  collateral: "#a855f7",
  used: "#f59e0b",
  free: "#22c55e",
  buffer: "#64748b",
};

export interface CapitalDonutProps {
  slices: PortfolioPnlDto["capital_split"];
}

/** Capital split donut: integer `share_bps` drives `stroke-dasharray` over a 10 000-unit path. */
export function CapitalDonut({ slices }: CapitalDonutProps) {
  let offset = 0;
  return (
    <svg
      role="img"
      aria-label="Capital split"
      viewBox="0 0 42 42"
      className="h-36 w-36"
      data-testid="capital-donut"
    >
      <circle cx="21" cy="21" r="15.9155" fill="none" stroke="#181B22" strokeWidth="6" />
      {slices.map((s, i) => {
        const el = (
          <circle
            key={`${s.label}-${i}`}
            cx="21"
            cy="21"
            r="15.9155"
            fill="none"
            stroke={SLICE_COLORS[s.color_token] ?? "#64748b"}
            strokeWidth="6"
            pathLength={10_000}
            strokeDasharray={`${s.share_bps} ${10_000 - s.share_bps}`}
            strokeDashoffset={-offset}
            transform="rotate(-90 21 21)"
          />
        );
        offset += s.share_bps;
        return el;
      })}
    </svg>
  );
}

export interface SparkBarsProps {
  /** Integer paise values (e.g. free margin per day). */
  values: number[];
  label: string;
}

/** Tiny bar sparkline for balance history. */
export function SparkBars({ values, label }: SparkBarsProps) {
  const coords = curveCoordinates(values, 120, 32);
  return (
    <svg role="img" aria-label={label} viewBox="0 0 120 32" className="h-8 w-28">
      {coords.map(([x, y], i) => (
        <rect key={i} x={x} y={y} width="3" height={32 - y} fill="#3b82f6" />
      ))}
    </svg>
  );
}
