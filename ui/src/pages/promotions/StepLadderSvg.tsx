import { STEP_LADDER_STAGES } from "./types";

interface StepLadderSvgProps {
  countsByStage: Record<string, number>;
}

/**
 * Plain-English 5-step promotion ladder (`10.1` desktop horizontal / `10.8` mobile compact funnel).
 */
export function StepLadderSvg({ countsByStage }: StepLadderSvgProps) {
  const counts = STEP_LADDER_STAGES.map((s) => ({
    key: s.key,
    label: s.label,
    count:
      s.key === "PAPER_SHADOW"
        ? (countsByStage.PAPER_SHADOW ?? 0) +
          (countsByStage.CANDIDATE ?? 0) +
          (countsByStage.DEMOTED_TO_SHADOW ?? 0)
        : (countsByStage[s.key] ?? 0),
  }));

  return (
    <div
      className="grid grid-cols-2 gap-2 sm:grid-cols-5"
      aria-label="Promotion stage ladder"
    >
      {counts.map((step, idx) => (
        <div
          key={step.key}
          className="relative flex flex-col justify-between rounded-lg border border-border/70 bg-card/80 px-3 py-2.5"
        >
          <div className="flex items-center justify-between text-[11px] text-muted-foreground">
            <span>Step {idx + 1}</span>
            {step.key === "PENDING_GATE" && step.count > 0 ? (
              <span className="h-2 w-2 rounded-full bg-amber-400" />
            ) : null}
          </div>
          <div className="mt-1 text-xl font-semibold tabular-nums text-foreground">
            {step.count}
          </div>
          <div className="mt-0.5 text-xs text-muted-foreground">{step.label}</div>
        </div>
      ))}
    </div>
  );
}
