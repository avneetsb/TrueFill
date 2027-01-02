import { useMemo, useState } from "react";
import { Grid3X3, Info, Layers, RotateCcw, Search } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { fetchRegistryTrial, invalidateRegistryBucket } from "@/lib/api";
import type { RegistryTrialDetail } from "@/pages/strategy/types";
import { StepUpReAuthModal } from "@/shell/StepUpReAuthModal";

export type CoverageCellStatus =
  | "UNEXPLORED"
  | "EXPLORING"
  | "WINNER_FOUND"
  | "EXHAUSTED_DEAD"
  | "RETIRED_ONLY";

export interface CoverageCellItem {
  cell_id: string;
  underlying: string;
  timeframe_sec: number;
  strategy_family: string;
  feature_set_id: string;
  ml_model_family: string;
  regime_profile_id: string;
  pos_mgmt_family: string;
  status: CoverageCellStatus;
  trials_tested: number;
  holdout_touches: number;
  best_dsr_bps: number;
  latest_trial_id?: string;
}

export interface MemoCacheStatsItem {
  used_gib_hundredths: number;
  cap_gib_hundredths: number;
  hit_rate_bps: number;
  cached_entries: number;
}

export interface CoverageMatrixPanelProps {
  cells: CoverageCellItem[];
  cumulativeUniqueTrialsN: number;
  memoStats: MemoCacheStatsItem;
  colorblindPalette?: boolean;
  onInspectTrial?: (trialId: string) => void;
  onNotify?: (msg: string) => void;
}

const STATUS_LABELS: Record<CoverageCellStatus, string> = {
  UNEXPLORED: "Unexplored",
  EXPLORING: "Exploring",
  WINNER_FOUND: "Winner Found",
  EXHAUSTED_DEAD: "Exhausted Dead",
  RETIRED_ONLY: "Retired Only (180d Lock)",
};

function statusClasses(status: CoverageCellStatus, colorblind: boolean): string {
  if (colorblind) {
    switch (status) {
      case "WINNER_FOUND":
        return "border-sky-500/60 bg-sky-500/20 text-sky-900 dark:text-sky-200";
      case "EXPLORING":
        return "border-amber-500/60 bg-amber-500/20 text-amber-900 dark:text-amber-200";
      case "EXHAUSTED_DEAD":
        return "border-orange-600/60 bg-orange-600/20 text-orange-950 dark:text-orange-200";
      case "RETIRED_ONLY":
        return "border-purple-500/60 bg-purple-500/20 text-purple-950 dark:text-purple-200";
      default:
        return "border-muted bg-muted/40 text-muted-foreground";
    }
  }
  switch (status) {
    case "WINNER_FOUND":
      return "border-emerald-500/60 bg-emerald-500/15 text-emerald-800 dark:text-emerald-200";
    case "EXPLORING":
      return "border-blue-500/60 bg-blue-500/15 text-blue-800 dark:text-blue-200";
    case "EXHAUSTED_DEAD":
      return "border-rose-500/60 bg-rose-500/15 text-rose-800 dark:text-rose-200";
    case "RETIRED_ONLY":
      return "border-amber-500/60 bg-amber-500/15 text-amber-800 dark:text-amber-200";
    default:
      return "border-muted bg-muted/40 text-muted-foreground";
  }
}

function formatHundredths(val: number): string {
  const whole = Math.trunc(val / 100);
  const frac = Math.abs(Math.trunc(val % 100));
  return `${whole}.${String(frac).padStart(2, "0")}`;
}

export function CoverageMatrixPanel({
  cells,
  cumulativeUniqueTrialsN,
  memoStats,
  colorblindPalette = false,
  onInspectTrial,
  onNotify,
}: CoverageMatrixPanelProps) {
  const [underlyingFilter, setUnderlyingFilter] = useState<string>("ALL");
  const [familyFilter, setFamilyFilter] = useState<string>("ALL");
  const [regimeFilter, setRegimeFilter] = useState<string>("ALL");
  const [posMgmtFilter, setPosMgmtFilter] = useState<string>("ALL");
  const [cbMode, setCbMode] = useState<boolean>(colorblindPalette);
  const [selectedCell, setSelectedCell] = useState<CoverageCellItem | null>(null);
  const [liveTrial, setLiveTrial] = useState<RegistryTrialDetail | null>(null);
  const [trialLoading, setTrialLoading] = useState(false);
  const [invalidateOpen, setInvalidateOpen] = useState(false);
  const [invalidateStatus, setInvalidateStatus] = useState<string | null>(null);

  const underlyings = useMemo(
    () => Array.from(new Set(cells.map((c) => c.underlying))).sort(),
    [cells],
  );
  const families = useMemo(
    () => Array.from(new Set(cells.map((c) => c.strategy_family))).sort(),
    [cells],
  );
  const regimes = useMemo(
    () => Array.from(new Set(cells.map((c) => c.regime_profile_id))).sort(),
    [cells],
  );
  const posMgmts = useMemo(
    () => Array.from(new Set(cells.map((c) => c.pos_mgmt_family))).sort(),
    [cells],
  );

  const filtered = useMemo(
    () =>
      cells.filter(
        (c) =>
          (underlyingFilter === "ALL" || c.underlying === underlyingFilter) &&
          (familyFilter === "ALL" || c.strategy_family === familyFilter) &&
          (regimeFilter === "ALL" || c.regime_profile_id === regimeFilter) &&
          (posMgmtFilter === "ALL" || c.pos_mgmt_family === posMgmtFilter),
      ),
    [cells, underlyingFilter, familyFilter, regimeFilter, posMgmtFilter],
  );

  return (
    <Card>
      <CardHeader>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2">
              <Grid3X3 className="h-5 w-5" />
              Search-Space Coverage Matrix (7 Dimensions)
            </CardTitle>
            <CardDescription>
              Tracks tested idea combinations, dead-zone exclusions, and 180-day retired locks to prevent duplicate research.
            </CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="secondary" className="font-mono">
              Total Unique Trials: {cumulativeUniqueTrialsN.toLocaleString("en-IN")}
            </Badge>
            <Badge variant="outline" className="font-mono">
              Cache: {formatHundredths(memoStats.used_gib_hundredths)} /{" "}
              {formatHundredths(memoStats.cap_gib_hundredths)} GiB · Hit{" "}
              {formatHundredths(memoStats.hit_rate_bps)}%
            </Badge>
            <Button
              size="sm"
              variant={cbMode ? "default" : "outline"}
              onClick={() => setCbMode((v) => !v)}
            >
              Colorblind Palette: {cbMode ? "On" : "Off"}
            </Button>
          </div>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <label className="space-y-1 text-xs">
            <span className="text-muted-foreground">Underlying</span>
            <select
              aria-label="Filter by Underlying"
              className="w-full rounded-md border bg-background px-2 py-1.5 text-sm"
              value={underlyingFilter}
              onChange={(e) => setUnderlyingFilter(e.target.value)}
            >
              <option value="ALL">All Underlyings</option>
              {underlyings.map((u) => (
                <option key={u} value={u}>
                  {u}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1 text-xs">
            <span className="text-muted-foreground">Strategy Family</span>
            <select
              aria-label="Filter by Strategy Family"
              className="w-full rounded-md border bg-background px-2 py-1.5 text-sm"
              value={familyFilter}
              onChange={(e) => setFamilyFilter(e.target.value)}
            >
              <option value="ALL">All Families</option>
              {families.map((f) => (
                <option key={f} value={f}>
                  {f}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1 text-xs">
            <span className="text-muted-foreground">Market Mood Profile</span>
            <select
              aria-label="Filter by Market Mood Profile"
              className="w-full rounded-md border bg-background px-2 py-1.5 text-sm"
              value={regimeFilter}
              onChange={(e) => setRegimeFilter(e.target.value)}
            >
              <option value="ALL">All Profiles</option>
              {regimes.map((r) => (
                <option key={r} value={r}>
                  {r}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1 text-xs">
            <span className="text-muted-foreground">Position Management</span>
            <select
              aria-label="Filter by Position Management"
              className="w-full rounded-md border bg-background px-2 py-1.5 text-sm"
              value={posMgmtFilter}
              onChange={(e) => setPosMgmtFilter(e.target.value)}
            >
              <option value="ALL">All Playbooks</option>
              {posMgmts.map((p) => (
                <option key={p} value={p}>
                  {p}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="flex flex-wrap gap-2 text-xs">
          {(Object.keys(STATUS_LABELS) as CoverageCellStatus[]).map((st) => (
            <span
              key={st}
              data-status-legend={st}
              className={`rounded-md border px-2 py-0.5 font-medium ${statusClasses(st, cbMode)}`}
            >
              {STATUS_LABELS[st]}
            </span>
          ))}
        </div>

        <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
          {filtered.map((cell) => (
            <button
              key={cell.cell_id}
              type="button"
              onClick={() => {
                setSelectedCell(cell);
                setLiveTrial(null);
                setInvalidateStatus(null);
                if (cell.latest_trial_id) {
                  onInspectTrial?.(cell.latest_trial_id);
                  setTrialLoading(true);
                  fetchRegistryTrial(cell.latest_trial_id)
                    .then((detail) => setLiveTrial(detail))
                    .catch(() => setLiveTrial(null))
                    .finally(() => setTrialLoading(false));
                }
              }}
              data-cell-status={cell.status}
              className={`flex flex-col gap-1.5 rounded-lg border p-3 text-left transition hover:opacity-90 ${statusClasses(cell.status, cbMode)}`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold">
                  {cell.underlying} · {cell.timeframe_sec}s
                </span>
                <Badge variant="outline" className="text-[10px]">
                  {STATUS_LABELS[cell.status]}
                </Badge>
              </div>
              <div className="text-xs opacity-90">
                {cell.strategy_family} · {cell.feature_set_id} · {cell.ml_model_family}
              </div>
              <div className="flex items-center justify-between text-[11px] font-mono opacity-80">
                <span>
                  {cell.regime_profile_id} / {cell.pos_mgmt_family}
                </span>
                <span>
                  {cell.trials_tested} trials · {cell.holdout_touches} holdout
                </span>
              </div>
            </button>
          ))}
        </div>

        {selectedCell && (
          <div
            role="region"
            aria-label="Trial Inspector Drawer"
            className="rounded-lg border bg-muted/30 p-4 text-sm"
          >
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 font-medium">
                <Search className="h-4 w-4" />
                Trial Inspector: {selectedCell.underlying} ({selectedCell.strategy_family})
              </div>
              <div className="flex items-center gap-1.5">
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setInvalidateOpen(true)}
                >
                  <RotateCcw className="h-3.5 w-3.5 mr-1" />
                  Mark Stale
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setSelectedCell(null)}>
                  Close
                </Button>
              </div>
            </div>
            <div className="mt-2 grid gap-2 text-xs sm:grid-cols-3">
              <div>
                <span className="text-muted-foreground">Status:</span>{" "}
                <strong>{STATUS_LABELS[selectedCell.status]}</strong>
              </div>
              <div>
                <span className="text-muted-foreground">Best Deflated Sharpe:</span>{" "}
                <strong className="font-mono">
                  {formatHundredths(selectedCell.best_dsr_bps)}%
                </strong>
              </div>
              <div>
                <span className="text-muted-foreground">Latest Trial ID:</span>{" "}
                <code className="font-mono">{selectedCell.latest_trial_id ?? "None yet"}</code>
              </div>
            </div>
            {trialLoading ? (
              <p className="mt-2 text-xs text-muted-foreground">Loading trial details…</p>
            ) : liveTrial ? (
              <div className="mt-2 rounded border bg-background/60 p-2 text-xs font-mono flex flex-wrap gap-3">
                <span>Verdict: {liveTrial.verdict}</span>
                <span>Trades: {liveTrial.trade_count ?? "n/a"}</span>
                <span>Stale: {liveTrial.is_stale ? "Yes" : "No"}</span>
                <span>ID: {liveTrial.fingerprint_hex.slice(0, 12)}</span>
              </div>
            ) : null}
            {invalidateStatus ? (
              <p className="mt-2 text-xs text-emerald-400">{invalidateStatus}</p>
            ) : null}
          </div>
        )}

        <StepUpReAuthModal
          open={invalidateOpen}
          actionLabel={`Mark ${selectedCell?.underlying ?? "bucket"} stale`}
          onCancel={() => setInvalidateOpen(false)}
          onConfirm={(code) => {
            setInvalidateOpen(false);
            if (!selectedCell) return;
            invalidateRegistryBucket(
              {
                underlying: selectedCell.underlying,
                reason: `Operator marked ${selectedCell.underlying} (${selectedCell.strategy_family}) stale for re-check.`,
              },
              code,
            )
              .then((ack) => {
                const msg = `Marked ${ack.trials_invalidated} checks stale (${ack.cache_keys_purged} cached slices cleared). Total count never decreases.`;
                setInvalidateStatus(msg);
                onNotify?.(msg);
              })
              .catch((err) => {
                setInvalidateStatus(
                  err instanceof Error ? err.message : "Could not mark bucket stale.",
                );
              });
          }}
        />

        <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <Info className="h-3.5 w-3.5" />
          <Layers className="h-3.5 w-3.5" />
          Cached evaluations: {memoStats.cached_entries.toLocaleString("en-IN")} reusable slices.
        </p>
      </CardContent>
    </Card>
  );
}
