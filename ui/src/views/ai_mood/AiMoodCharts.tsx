import type {
  CalibrationPoint,
  FunnelStageCount,
  ModelFeatureImportance,
  MoodTimelinePoint,
  ShockCurvePoint,
} from "./types";

/**
 * 60-day stacked Market Mood Timeline SVG (Paper `09.1`).
 * Uses canonical CSS tokens so Okabe-Ito colorblind overrides apply automatically.
 */
export function MarketMoodTimelineSvg({ points }: { points: MoodTimelinePoint[] }) {
  const width = 620;
  const height = 168;
  const padL = 32;
  const padR = 12;
  const padT = 14;
  const padB = 26;
  const innerW = width - padL - padR;
  const innerH = height - padT - padB;

  if (points.length === 0) {
    return (
      <div className="flex h-40 items-center justify-center rounded-md border border-dashed text-xs text-muted-foreground">
        Mood history is warming up. At least 1 session is needed to draw the timeline.
      </div>
    );
  }

  const xAt = (i: number) =>
    points.length === 1 ? padL + innerW / 2 : padL + (i / (points.length - 1)) * innerW;

  const yAt = (pct: number) => padT + innerH - (Math.min(100, Math.max(0, pct)) / 100) * innerH;

  const buildArea = (
    topFn: (p: MoodTimelinePoint) => number,
    botFn: (p: MoodTimelinePoint) => number,
  ) => {
    const top = points.map((p, i) => `${xAt(i).toFixed(1)},${yAt(topFn(p)).toFixed(1)}`);
    const bot = [...points]
      .reverse()
      .map((p, i) => {
        const idx = points.length - 1 - i;
        return `${xAt(idx).toFixed(1)},${yAt(botFn(p)).toFixed(1)}`;
      });
    return `M${top.join(" L")} L${bot.join(" L")} Z`;
  };

  const uptrendPath = buildArea(
    (p) => p.uptrend_pct,
    () => 0,
  );
  const choppyPath = buildArea(
    (p) => p.uptrend_pct + p.choppy_pct,
    (p) => p.uptrend_pct,
  );
  const fearPath = buildArea(
    (p) => p.uptrend_pct + p.choppy_pct + p.fear_pct,
    (p) => p.uptrend_pct + p.choppy_pct,
  );
  const dropPath = buildArea(
    (p) => Math.min(100, p.uptrend_pct + p.choppy_pct + p.fear_pct + p.drop_pct),
    (p) => p.uptrend_pct + p.choppy_pct + p.fear_pct,
  );

  const labelIndices =
    points.length <= 4
      ? points.map((_, i) => i)
      : [
          0,
          Math.floor(points.length * 0.33),
          Math.floor(points.length * 0.66),
          points.length - 1,
        ];

  return (
    <div className="space-y-2">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="h-[172px] w-full overflow-visible transition-opacity duration-400"
        role="img"
        aria-label="60-day stacked market mood probability timeline"
      >
        {/* Horizontal guide lines */}
        {[0, 50, 100].map((v) => (
          <g key={v}>
            <line
              x1={padL}
              y1={yAt(v)}
              x2={width - padR}
              y2={yAt(v)}
              stroke="var(--color-border-subtle, #272e3a)"
              strokeDasharray="3 4"
            />
            <text
              x={padL - 6}
              y={yAt(v) + 4}
              textAnchor="end"
              fontSize="10"
              fill="var(--color-text-muted, #64748b)"
              fontFamily="var(--font-mono, monospace)"
            >
              {v}%
            </text>
          </g>
        ))}

        {/* Stacked mood bands (400ms smooth cross-fade on updates) */}
        <path
          d={dropPath}
          fill="var(--color-loss, #ef4444)"
          fillOpacity="0.6"
          style={{ transition: "d 400ms ease, opacity 400ms ease" }}
        />
        <path
          d={fearPath}
          fill="var(--color-warn, #f59e0b)"
          fillOpacity="0.58"
          style={{ transition: "d 400ms ease, opacity 400ms ease" }}
        />
        <path
          d={choppyPath}
          fill="var(--color-paper-bright, #3b82f6)"
          fillOpacity="0.5"
          style={{ transition: "d 400ms ease, opacity 400ms ease" }}
        />
        <path
          d={uptrendPath}
          fill="var(--color-profit, #10b981)"
          fillOpacity="0.72"
          style={{ transition: "d 400ms ease, opacity 400ms ease" }}
        />

        {/* Notable annotations */}
        {points.map((p, i) =>
          p.event_note ? (
            <g key={`${p.date_label}-${i}`}>
              <line
                x1={xAt(i)}
                y1={padT}
                x2={xAt(i)}
                y2={padT + innerH}
                stroke="var(--color-text-primary, #f8fafc)"
                strokeOpacity="0.35"
                strokeDasharray="2 2"
              />
              <text
                x={Math.min(width - 42, Math.max(padL + 18, xAt(i)))}
                y={padT - 3}
                textAnchor="middle"
                fontSize="9"
                fill="var(--color-text-secondary, #cbd5e1)"
              >
                {p.event_note}
              </text>
            </g>
          ) : null,
        )}

        {/* X-axis dates */}
        {labelIndices.map((idx) => (
          <text
            key={idx}
            x={xAt(idx)}
            y={height - 6}
            textAnchor={idx === 0 ? "start" : idx === points.length - 1 ? "end" : "middle"}
            fontSize="10"
            fill="var(--color-text-muted, #64748b)"
            fontFamily="var(--font-mono, monospace)"
          >
            {points[idx]?.date_label}
          </text>
        ))}
      </svg>

      <div className="flex flex-wrap items-center gap-4 text-[11px] text-muted-foreground">
        <span className="inline-flex items-center gap-1.5">
          <span
            className="h-2.5 w-2.5 rounded-xs"
            style={{ backgroundColor: "var(--color-profit, #10b981)" }}
          />
          Steady Uptrend
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span
            className="h-2.5 w-2.5 rounded-xs"
            style={{ backgroundColor: "var(--color-paper-bright, #3b82f6)" }}
          />
          Choppy Range
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span
            className="h-2.5 w-2.5 rounded-xs"
            style={{ backgroundColor: "var(--color-warn, #f59e0b)" }}
          />
          High Fear
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span
            className="h-2.5 w-2.5 rounded-xs"
            style={{ backgroundColor: "var(--color-loss, #ef4444)" }}
          />
          Sharp Drop
        </span>
      </div>
    </div>
  );
}

/**
 * Calibration / Honesty curve comparing stated confidence against actual win rate (Paper `09.1`).
 */
export function ModelCalibrationCurveSvg({ points }: { points: CalibrationPoint[] }) {
  const width = 320;
  const height = 160;
  const padL = 32;
  const padR = 12;
  const padT = 12;
  const padB = 26;
  const innerW = width - padL - padR;
  const innerH = height - padT - padB;
  const xAt = (p: number) => padL + (Math.min(100, Math.max(0, p)) / 100) * innerW;
  const yAt = (p: number) => padT + innerH - (Math.min(100, Math.max(0, p)) / 100) * innerH;

  const poly = points.map((p) => `${xAt(p.predicted_pct).toFixed(1)},${yAt(p.actual_pct).toFixed(1)}`).join(" ");

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="h-[160px] w-full"
      role="img"
      aria-label="Model accuracy and honesty calibration curve"
    >
      {[0, 50, 100].map((v) => (
        <g key={v}>
          <line
            x1={padL}
            y1={yAt(v)}
            x2={width - padR}
            y2={yAt(v)}
            stroke="var(--color-border-subtle, #272e3a)"
            strokeDasharray="3 4"
          />
          <text
            x={padL - 6}
            y={yAt(v) + 4}
            textAnchor="end"
            fontSize="9"
            fill="var(--color-text-muted, #64748b)"
            fontFamily="var(--font-mono, monospace)"
          >
            {v}%
          </text>
          <text
            x={xAt(v)}
            y={height - 8}
            textAnchor={v === 0 ? "start" : v === 100 ? "end" : "middle"}
            fontSize="9"
            fill="var(--color-text-muted, #64748b)"
            fontFamily="var(--font-mono, monospace)"
          >
            {v}%
          </text>
        </g>
      ))}
      {/* Ideal diagonal */}
      <line
        x1={xAt(0)}
        y1={yAt(0)}
        x2={xAt(100)}
        y2={yAt(100)}
        stroke="var(--color-text-muted, #64748b)"
        strokeDasharray="4 4"
        strokeWidth="1.2"
      />
      {points.length > 1 && (
        <polyline
          fill="none"
          stroke="var(--color-profit, #10b981)"
          strokeWidth="2.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          points={poly}
        />
      )}
      {points.map((p) => (
        <circle
          key={p.predicted_pct}
          cx={xAt(p.predicted_pct)}
          cy={yAt(p.actual_pct)}
          r="3.2"
          fill="var(--color-profit, #10b981)"
          stroke="var(--color-bg-surface, #0f141e)"
          strokeWidth="1.2"
        />
      ))}
    </svg>
  );
}

/**
 * Semi-circular Sudden Shift Watch gauge SVG (Paper `09.1` & `09.9`).
 */
export function SuddenShiftGaugeSvg({
  probabilityPct,
  thresholdPct = 65,
}: {
  probabilityPct: number;
  thresholdPct?: number;
}) {
  const clamped = Math.min(100, Math.max(0, probabilityPct));
  const toneColor =
    clamped >= thresholdPct
      ? "var(--color-loss, #ef4444)"
      : clamped >= 35
        ? "var(--color-warn, #f59e0b)"
        : "var(--color-profit, #10b981)";

  const radius = 58;
  const cx = 80;
  const cy = 78;
  const circumference = Math.PI * radius;
  const dashOffset = circumference * (1 - clamped / 100);
  const thrAngle = Math.PI - (thresholdPct / 100) * Math.PI;
  const tx = cx + radius * Math.cos(thrAngle);
  const ty = cy - radius * Math.sin(thrAngle);

  return (
    <div className="flex flex-col items-center">
      <svg
        viewBox="0 0 160 94"
        className="h-[96px] w-[164px]"
        role="img"
        aria-label={`Sudden shift probability ${clamped} percent`}
      >
        <path
          d={`M ${cx - radius} ${cy} A ${radius} ${radius} 0 0 1 ${cx + radius} ${cy}`}
          fill="none"
          stroke="var(--color-border-subtle, #272e3a)"
          strokeWidth="12"
          strokeLinecap="round"
        />
        <path
          d={`M ${cx - radius} ${cy} A ${radius} ${radius} 0 0 1 ${cx + radius} ${cy}`}
          fill="none"
          stroke={toneColor}
          strokeWidth="12"
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={dashOffset}
          style={{ transition: "stroke-dashoffset 400ms ease" }}
        />
        {/* Safe-mode trigger marker */}
        <circle cx={tx} cy={ty} r="3.5" fill="var(--color-text-primary, #f8fafc)" />
        <text
          x={cx}
          y={cy - 12}
          textAnchor="middle"
          fontSize="24"
          fontWeight="700"
          fill="var(--color-text-primary, #f8fafc)"
          fontFamily="var(--font-mono, monospace)"
        >
          {clamped}%
        </text>
        <text
          x={cx}
          y={cy + 6}
          textAnchor="middle"
          fontSize="9.5"
          fill="var(--color-text-muted, #94a3b8)"
        >
          Safe switch at {thresholdPct}%
        </text>
      </svg>
    </div>
  );
}

/**
 * 2-hour sudden-shift trigger curve SVG (Paper `09.2`).
 */
export function SuddenShiftTriggerCurveSvg({
  points,
  thresholdPct = 65,
}: {
  points: ShockCurvePoint[];
  thresholdPct?: number;
}) {
  const width = 460;
  const height = 148;
  const padL = 32;
  const padR = 14;
  const padT = 12;
  const padB = 26;
  const innerW = width - padL - padR;
  const innerH = height - padT - padB;
  const xAt = (i: number) =>
    points.length <= 1 ? padL + innerW / 2 : padL + (i / (points.length - 1)) * innerW;
  const yAt = (v: number) => padT + innerH - (Math.min(100, Math.max(0, v)) / 100) * innerH;

  if (points.length === 0) {
    return (
      <div className="flex h-36 items-center justify-center rounded-md border border-dashed text-xs text-muted-foreground">
        No shift trace recorded yet.
      </div>
    );
  }

  const linePts = points.map((p, i) => `${xAt(i).toFixed(1)},${yAt(p.shock_pct).toFixed(1)}`).join(" ");
  const thrY = yAt(thresholdPct);

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="h-[150px] w-full"
      role="img"
      aria-label="Two-hour sudden shift probability trace"
    >
      <line
        x1={padL}
        y1={thrY}
        x2={width - padR}
        y2={thrY}
        stroke="var(--color-loss, #ef4444)"
        strokeDasharray="4 4"
        strokeWidth="1.4"
      />
      <text
        x={width - padR}
        y={thrY - 4}
        textAnchor="end"
        fontSize="9"
        fill="var(--color-loss, #ef4444)"
      >
        Safe-mode trigger ({thresholdPct}%)
      </text>
      <polyline
        fill="none"
        stroke="var(--color-warn, #f59e0b)"
        strokeWidth="2.4"
        strokeLinejoin="round"
        points={linePts}
      />
      {points.map((p, i) => (
        <g key={`${p.time_ist}-${i}`}>
          <circle cx={xAt(i)} cy={yAt(p.shock_pct)} r="3" fill="var(--color-warn, #f59e0b)" />
          {(i === 0 || i === points.length - 1 || i === Math.floor(points.length / 2)) && (
            <text
              x={xAt(i)}
              y={height - 6}
              textAnchor={i === 0 ? "start" : i === points.length - 1 ? "end" : "middle"}
              fontSize="9.5"
              fill="var(--color-text-muted, #64748b)"
              fontFamily="var(--font-mono, monospace)"
            >
              {p.time_ist}
            </text>
          )}
        </g>
      ))}
    </svg>
  );
}

/**
 * Horizontal feature importance bars for expandable AI helper scorecards (Paper `09.1`).
 */
export function FeatureImportanceBarsSvg({
  items,
}: {
  items: ModelFeatureImportance[];
}) {
  if (items.length === 0) {
    return (
      <p className="text-xs text-muted-foreground">
        Driver weights will appear after the next weekend training run.
      </p>
    );
  }
  const colorFor = (tok: string) => {
    switch (tok) {
      case "profit":
        return "var(--color-profit, #10b981)";
      case "warn":
        return "var(--color-warn, #f59e0b)";
      case "loss":
        return "var(--color-loss, #ef4444)";
      case "muted":
        return "var(--color-text-muted, #64748b)";
      default:
        return "var(--color-paper-bright, #3b82f6)";
    }
  };

  return (
    <div className="space-y-2" aria-label="What drives this helper">
      {items.map((f) => (
        <div key={f.label} className="space-y-1">
          <div className="flex items-center justify-between text-xs">
            <span className="text-foreground/90">{f.label}</span>
            <span className="font-mono tabular-nums text-muted-foreground">{f.pct}%</span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
            <div
              className="h-full rounded-full transition-all duration-300"
              style={{ width: `${Math.min(100, Math.max(0, f.pct))}%`, backgroundColor: colorFor(f.color_token) }}
            />
          </div>
        </div>
      ))}
    </div>
  );
}

/**
 * 7-stage horizontal discovery funnel visualization (Paper `09.1` & `09.8`).
 */
export function DiscoveryFunnelBars({ stages }: { stages: FunnelStageCount[] }) {
  const maxCount = Math.max(1, ...stages.map((s) => s.count));
  return (
    <div className="space-y-2.5" aria-label="7-stage overnight discovery funnel">
      {stages.map((s, idx) => {
        const widthPct = Math.max(4, Math.round((s.count / maxCount) * 100));
        const fill =
          idx === stages.length - 1
            ? "var(--color-profit, #10b981)"
            : idx >= stages.length - 2
              ? "var(--color-paper-bright, #3b82f6)"
              : "var(--color-text-secondary, #64748b)";
        return (
          <div key={s.stage} className="space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-foreground/90">
                {s.stage} · {s.label}
              </span>
              <span className="font-mono font-semibold tabular-nums">
                {s.count.toLocaleString("en-IN")}
              </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
              <div
                className="h-full rounded-full transition-all duration-300"
                style={{ width: `${widthPct}%`, backgroundColor: fill }}
              />
            </div>
          </div>
        );
      })}
    </div>
  );
}
