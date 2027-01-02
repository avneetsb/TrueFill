interface ReadinessDonutSvgProps {
  passed: number;
  total: number;
}

/**
 * Compact SVG readiness donut visualizing passed vs total safety checks (`10.1` / `10.7`).
 */
export function ReadinessDonutSvg({ passed, total }: ReadinessDonutSvgProps) {
  const safeTotal = Math.max(total, 1);
  const ratio = Math.min(Math.max(passed / safeTotal, 0), 1);
  const radius = 26;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - ratio);
  const allPassed = passed >= safeTotal;

  return (
    <div className="relative inline-flex h-16 w-16 items-center justify-center">
      <svg
        width="64"
        height="64"
        viewBox="0 0 64 64"
        className="-rotate-90"
        aria-label={`${passed} of ${total} safety checks passed`}
      >
        <circle
          cx="32"
          cy="32"
          r={radius}
          fill="none"
          stroke="currentColor"
          strokeWidth="6"
          className="text-muted/40"
        />
        <circle
          cx="32"
          cy="32"
          r={radius}
          fill="none"
          stroke={allPassed ? "#10b981" : "#f59e0b"}
          strokeWidth="6"
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={dashOffset}
        />
      </svg>
      <span className="absolute text-xs font-semibold tabular-nums">
        {passed}/{total}
      </span>
    </div>
  );
}
