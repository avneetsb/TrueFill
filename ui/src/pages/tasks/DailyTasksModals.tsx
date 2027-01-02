import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  FileText,
  Lock,
  Play,
  RefreshCw,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  formatStorageBytes,
  type AutonomousRuleLedgerEntryDto,
  type DailyTasksDlqItemDto,
  type JobLogsTailDto,
  type StorageCleanupExecuteAckDto,
  type StorageCleanupPreviewDto,
} from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface ProgressRingSvgProps {
  pct: number;
  size?: number;
  strokeWidth?: number;
  tone?: "emerald" | "indigo" | "amber" | "crimson" | "muted";
  label?: string;
}

const RING_COLOR_MAP: Record<NonNullable<ProgressRingSvgProps["tone"]>, string> = {
  emerald: "#10b981",
  indigo: "#6366f1",
  amber: "#f59e0b",
  crimson: "#ef4444",
  muted: "#64748b",
};

/** Compact accessible SVG progress ring (`06.1`, `06.4`). */
export function ProgressRingSvg({
  pct,
  size = 24,
  strokeWidth = 3,
  tone = "emerald",
  label,
}: ProgressRingSvgProps) {
  const clamped = Math.max(0, Math.min(100, Math.round(pct)));
  const r = (size - strokeWidth) / 2;
  const circ = 2 * Math.PI * r;
  const dash = circ - (clamped / 100) * circ;
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      role="img"
      aria-label={label ?? `${clamped}% complete`}
      className="shrink-0 -rotate-90"
    >
      <circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        stroke="currentColor"
        strokeOpacity={0.18}
        strokeWidth={strokeWidth}
      />
      <circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        stroke={RING_COLOR_MAP[tone]}
        strokeWidth={strokeWidth}
        strokeLinecap="round"
        strokeDasharray={circ}
        strokeDashoffset={dash}
      />
    </svg>
  );
}

export interface TaskDetailRetryModalProps {
  open: boolean;
  item: DailyTasksDlqItemDto | null;
  busy?: boolean;
  onClose: () => void;
  onRetry: (dlqId: string, preserveCheckpoint: boolean) => Promise<void> | void;
  onOpenLogs?: (jobId: string) => void;
}

/** Task failure detail & safe retry popup (Paper `06.4`). */
export function TaskDetailRetryModal({
  open,
  item,
  busy = false,
  onClose,
  onRetry,
  onOpenLogs,
}: TaskDetailRetryModalProps) {
  const [preserveCheckpoint, setPreserveCheckpoint] = useState(true);
  if (!open || !item) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="task-retry-modal-title"
    >
      <div className="w-full max-w-lg rounded-xl border border-border bg-card text-card-foreground shadow-2xl">
        <div className="flex items-start justify-between border-b border-border px-5 py-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <AlertTriangle className="size-4 text-amber-400" />
              <h2 id="task-retry-modal-title" className="text-base font-semibold">
                {item.job_name}
              </h2>
            </div>
            <p className="text-xs text-muted-foreground">
              {item.last_attempt_ist} · Retries today {item.retries_today}/{item.max_retries}
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close popup">
            <X className="size-4" />
          </Button>
        </div>

        <div className="space-y-4 px-5 py-4 text-sm">
          <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-200">
            <div className="font-semibold">What happened</div>
            <p className="mt-1 leading-relaxed">{item.error_summary}</p>
          </div>

          <div className="space-y-1.5 rounded-lg border border-border bg-muted/30 p-3 text-xs">
            <div className="font-medium text-foreground">In plain English</div>
            <p className="leading-relaxed text-muted-foreground">{item.plain_explainer}</p>
          </div>

          <div className="grid grid-cols-2 gap-3 text-xs">
            <div className="rounded-lg border border-border bg-background/60 p-3">
              <div className="text-muted-foreground">Risk to open trades</div>
              <div className="mt-1 font-medium text-emerald-400">{item.risk_to_open_trades}</div>
            </div>
            <div className="rounded-lg border border-border bg-background/60 p-3">
              <div className="text-muted-foreground">Saved checkpoint</div>
              <div className="mt-1 font-medium text-foreground">{item.last_checkpoint_summary}</div>
            </div>
          </div>

          <label className="flex cursor-pointer items-center gap-2.5 rounded-lg border border-border px-3 py-2.5 text-xs">
            <input
              type="checkbox"
              checked={preserveCheckpoint}
              onChange={(e) => setPreserveCheckpoint(e.target.checked)}
              className="size-4 accent-emerald-500"
            />
            <span>Resume from last saved checkpoint instead of restarting from zero</span>
          </label>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-5 py-3.5">
          <Button
            variant="outline"
            size="sm"
            onClick={() => onOpenLogs?.(item.dlq_id)}
            disabled={!onOpenLogs}
          >
            <FileText className="size-3.5" />
            View Log
          </Button>
          <div className="flex items-center gap-2">
            <Button variant="ghost" size="sm" onClick={onClose}>
              Cancel
            </Button>
            <Button
              size="sm"
              disabled={busy || item.replayed}
              onClick={() => void onRetry(item.dlq_id, preserveCheckpoint)}
            >
              <Play className="size-3.5" />
              {item.replayed ? "Already Queued" : busy ? "Queuing..." : "Retry Now (Safe)"}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

export interface StorageCleanupPreviewModalProps {
  open: boolean;
  preview: StorageCleanupPreviewDto | null;
  busy?: boolean;
  lastResult?: StorageCleanupExecuteAckDto | null;
  onClose: () => void;
  onExecute: (opts: {
    clear_raw_buffer: boolean;
    clear_losing_trials: boolean;
    age_tier_b_unpinned: boolean;
  }) => Promise<void> | void;
}

/** Cleanup preview & safe execute popup with tax/core protection badges (Paper `06.4`). */
export function StorageCleanupPreviewModal({
  open,
  preview,
  busy = false,
  lastResult = null,
  onClose,
  onExecute,
}: StorageCleanupPreviewModalProps) {
  const [clearRawBuffer, setClearRawBuffer] = useState(true);
  const [clearLosingTrials, setClearLosingTrials] = useState(true);
  const [ageTierBUnpinned, setAgeTierBUnpinned] = useState(false);
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="cleanup-preview-title"
    >
      <div className="w-full max-w-2xl rounded-xl border border-border bg-card text-card-foreground shadow-2xl">
        <div className="flex items-start justify-between border-b border-border px-5 py-4">
          <div>
            <h2 id="cleanup-preview-title" className="text-base font-semibold">
              Storage Cleanup Preview
            </h2>
            <p className="mt-0.5 text-xs text-muted-foreground">
              Review exactly what will be freed. Tax ledgers, active strategies, and pinned snapshots are locked.
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close popup">
            <X className="size-4" />
          </Button>
        </div>

        <div className="space-y-4 px-5 py-4">
          <div className="grid grid-cols-3 gap-3 text-xs">
            <div className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 p-3">
              <div className="text-emerald-200/80">Reclaimable now</div>
              <div className="mt-1 font-mono text-base font-semibold tabular-nums text-emerald-300">
                {formatStorageBytes(preview?.total_reclaimable_bytes ?? 0)}
              </div>
            </div>
            <div className="rounded-lg border border-border bg-muted/30 p-3">
              <div className="text-muted-foreground">Tax records touched</div>
              <div className="mt-1 flex items-center gap-1.5 font-semibold text-emerald-400">
                <ShieldCheck className="size-3.5" />
                {formatStorageBytes(preview?.tax_protected_bytes_removed ?? 0)}
              </div>
            </div>
            <div className="rounded-lg border border-border bg-muted/30 p-3">
              <div className="text-muted-foreground">Pinned snapshots</div>
              <div className="mt-1 flex items-center gap-1.5 font-semibold text-indigo-300 tabular-nums">
                <Lock className="size-3.5" />
                {preview?.pinned_snapshot_count ?? 0} locked
              </div>
            </div>
          </div>

          <div className="max-h-60 space-y-2 overflow-y-auto pr-1">
            {(preview?.items ?? []).map((item) => (
              <div
                key={item.item_key}
                className="flex items-start justify-between gap-3 rounded-lg border border-border bg-background/50 px-3 py-2.5 text-xs"
              >
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium text-foreground">{item.label}</span>
                    {item.protected ? (
                      <Badge variant="outline" className="border-emerald-500/40 text-emerald-400">
                        PROTECTED
                      </Badge>
                    ) : (
                      <Badge variant="secondary">RECLAIMABLE</Badge>
                    )}
                  </div>
                  <p className="text-muted-foreground">{item.note}</p>
                </div>
                <div className="shrink-0 font-mono font-semibold tabular-nums text-foreground">
                  {formatStorageBytes(item.bytes)}
                </div>
              </div>
            ))}
          </div>

          <div className="grid gap-2 rounded-lg border border-border bg-muted/20 p-3 text-xs sm:grid-cols-3">
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={clearRawBuffer}
                onChange={(e) => setClearRawBuffer(e.target.checked)}
                className="size-4 accent-emerald-500"
              />
              <span>Clear raw buffer</span>
            </label>
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={clearLosingTrials}
                onChange={(e) => setClearLosingTrials(e.target.checked)}
                className="size-4 accent-emerald-500"
              />
              <span>Prune losing trials</span>
            </label>
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={ageTierBUnpinned}
                onChange={(e) => setAgeTierBUnpinned(e.target.checked)}
                className="size-4 accent-emerald-500"
              />
              <span>Archive unpinned old data</span>
            </label>
          </div>

          {lastResult ? (
            <div className="flex items-center gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-300">
              <CheckCircle2 className="size-4 shrink-0" />
              <span>
                Freed {formatStorageBytes(lastResult.freed_bytes)}. Tax records, active strategies, and pinned snapshots were not touched.
              </span>
            </div>
          ) : null}
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-border px-5 py-3.5">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Close
          </Button>
          <Button
            size="sm"
            disabled={busy || (!clearRawBuffer && !clearLosingTrials && !ageTierBUnpinned)}
            onClick={() =>
              void onExecute({
                clear_raw_buffer: clearRawBuffer,
                clear_losing_trials: clearLosingTrials,
                age_tier_b_unpinned: ageTierBUnpinned,
              })
            }
          >
            <Trash2 className="size-3.5" />
            {busy ? "Cleaning..." : "Confirm Safe Cleanup"}
          </Button>
        </div>
      </div>
    </div>
  );
}

export interface RuleReviewModalProps {
  open: boolean;
  entry: AutonomousRuleLedgerEntryDto | null;
  mode: "approve" | "reject";
  busy?: boolean;
  error?: string | null;
  onClose: () => void;
  onApprove: (entryId: string, totpCode: string) => Promise<void> | void;
  onReject: (entryId: string, reason: string) => Promise<void> | void;
}

/** Staged exchange circular approval (6-digit phone code) or reasoned rejection popup (`06.5`). */
export function RuleReviewModal({
  open,
  entry,
  mode,
  busy = false,
  error = null,
  onClose,
  onApprove,
  onReject,
}: RuleReviewModalProps) {
  const [totpCode, setTotpCode] = useState("");
  const [reason, setReason] = useState("");
  if (!open || !entry) return null;

  const canApprove = totpCode.replace(/\D/g, "").length === 6;
  const canReject = reason.trim().length >= 5;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="rule-review-modal-title"
    >
      <div className="w-full max-w-md rounded-xl border border-border bg-card text-card-foreground shadow-2xl">
        <div className="flex items-start justify-between border-b border-border px-5 py-4">
          <div>
            <h2 id="rule-review-modal-title" className="text-base font-semibold">
              {mode === "approve" ? "Approve Rule Change" : "Reject Rule Change"}
            </h2>
            <p className="mt-0.5 text-xs text-muted-foreground">
              {entry.exchange} · Effective {entry.effective_date_ist}
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close popup">
            <X className="size-4" />
          </Button>
        </div>

        <div className="space-y-4 px-5 py-4 text-xs">
          <div className="rounded-lg border border-border bg-muted/30 p-3">
            <div className="font-semibold text-foreground">{entry.title}</div>
            <p className="mt-1 text-muted-foreground">{entry.detail}</p>
            <div className="mt-2 font-mono text-[10px] text-muted-foreground">
              Digest: {entry.diff_sha256_hex.slice(0, 20)}...
            </div>
          </div>

          {mode === "approve" ? (
            <TotpCodeInput
              value={totpCode}
              onChange={setTotpCode}
              label="Enter 6-Digit Phone Code"
              helperText="Required to activate new exchange rules safely"
              autoFocus
            />
          ) : (
            <div className="space-y-1.5">
              <label htmlFor="rule-reject-reason" className="font-medium text-foreground">
                Reason for rejection
              </label>
              <textarea
                id="rule-reject-reason"
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                placeholder="Explain why this circular update should not be activated..."
                rows={3}
                className="w-full rounded-md border border-border bg-background px-3 py-2 text-xs text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-1 focus:ring-ring"
              />
            </div>
          )}

          {error ? (
            <div className="rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-red-300">
              {error}
            </div>
          ) : null}
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-border px-5 py-3.5">
          <Button variant="ghost" size="sm" onClick={onClose}>
            Cancel
          </Button>
          {mode === "approve" ? (
            <Button
              size="sm"
              disabled={busy || !canApprove}
              onClick={() => void onApprove(entry.entry_id, totpCode)}
            >
              <ShieldCheck className="size-3.5" />
              {busy ? "Verifying..." : "Approve & Activate"}
            </Button>
          ) : (
            <Button
              variant="destructive"
              size="sm"
              disabled={busy || !canReject}
              onClick={() => void onReject(entry.entry_id, reason.trim())}
            >
              {busy ? "Saving..." : "Reject Change"}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

export interface LiveLogSlideOverDrawerProps {
  open: boolean;
  logs: JobLogsTailDto | null;
  loading?: boolean;
  levelFilter: string;
  onLevelFilterChange: (level: string) => void;
  onRefresh: () => void;
  onClose: () => void;
}

/** Right-hand slide-over scrubbed task log drawer (Paper `06.4`, `06.7`). */
export function LiveLogSlideOverDrawer({
  open,
  logs,
  loading = false,
  levelFilter,
  onLevelFilterChange,
  onRefresh,
  onClose,
}: LiveLogSlideOverDrawerProps) {
  if (!open) return null;
  const levels = ["ALL", "INFO", "WARN", "ERROR"];

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-[1px]">
      <div
        className="flex h-full w-full max-w-xl flex-col border-l border-border bg-card text-card-foreground shadow-2xl"
        role="dialog"
        aria-modal="true"
        aria-label="Live task log drawer"
      >
        <div className="flex items-start justify-between border-b border-border px-5 py-4">
          <div className="space-y-1">
            <h2 className="text-base font-semibold">{logs?.job_name ?? "Task Log"}</h2>
            <p className="text-xs text-muted-foreground">
              {logs?.checkpoint_summary ?? "Secrets and keys are automatically scrubbed"}
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            <Button variant="outline" size="icon" onClick={onRefresh} aria-label="Refresh logs">
              <RefreshCw className={`size-3.5 ${loading ? "animate-spin" : ""}`} />
            </Button>
            <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close drawer">
              <X className="size-4" />
            </Button>
          </div>
        </div>

        <div className="flex items-center justify-between gap-2 border-b border-border px-5 py-2.5">
          <div className="flex items-center gap-1">
            {levels.map((lvl) => (
              <Button
                key={lvl}
                size="sm"
                variant={levelFilter === lvl ? "default" : "ghost"}
                onClick={() => onLevelFilterChange(lvl)}
              >
                {lvl}
              </Button>
            ))}
          </div>
          <span className="text-[11px] text-muted-foreground">
            {logs?.egress_note ?? "Outbound requests restricted"}
          </span>
        </div>

        <div className="flex-1 overflow-y-auto bg-[#070a10] p-4 font-mono text-xs leading-relaxed">
          {(logs?.lines ?? []).length === 0 ? (
            <div className="py-10 text-center text-muted-foreground">
              {loading ? "Loading scrubbed log lines..." : "No log lines match this filter."}
            </div>
          ) : (
            <ul className="space-y-1.5">
              {(logs?.lines ?? []).map((line, idx) => (
                <li key={`${line.ts_ist}-${idx}`} className="flex gap-2.5">
                  <span className="shrink-0 text-slate-500 tabular-nums">{line.ts_ist}</span>
                  <span
                    className={
                      line.level === "ERROR"
                        ? "shrink-0 font-semibold text-red-400"
                        : line.level === "WARN"
                          ? "shrink-0 font-semibold text-amber-400"
                          : "shrink-0 font-semibold text-emerald-400"
                    }
                  >
                    {line.level}
                  </span>
                  <span className="min-w-0 break-words text-slate-200">{line.message}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </div>
  );
}
