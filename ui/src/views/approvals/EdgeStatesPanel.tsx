import {
  AlertTriangle,
  CheckCircle2,
  Lock,
  RefreshCw,
  ShieldAlert,
  WifiOff,
} from "lucide-react";
import { formatPaiseInr, formatPrice1e4 } from "@/lib/api";
import { SafetyRecoveryTimelineSvg } from "./ChartsSvg";
import type { PendingApprovalItem, RecoveryStepNode } from "./types";

const DEFAULT_RECOVERY_STEPS: RecoveryStepNode[] = [
  { step: 1, title: "Halt Active", status: "ACTIVE", detail: "New orders blocked" },
  { step: 2, title: "Brokers Verified", status: "DONE", detail: "0 stray orders open" },
  { step: 3, title: "Cooldown Ended", status: "DONE", detail: "Ready" },
  { step: 4, title: "Phone Code Check", status: "PENDING", detail: "6-digit rolling code" },
  { step: 5, title: "Ready to Trade", status: "PENDING", detail: "Manual resume click" },
];

/** Paper 04.2 & 04.3: Locked, Edge, Cooldown, Empty, Loading, Error & Offline States. */
export function EdgeStatesPanel({
  halted,
  cooldownSecs,
  staleBalanceSecs,
  expiredItems,
  webhookMismatch,
  recoverySteps = DEFAULT_RECOVERY_STEPS,
  executionProtectionSummary,
  loading,
  errorMsg,
  offline,
  streakDays = 7,
  onOpenResumeChecklist,
  onRefreshBalance,
  onRecheckExpired,
  onDismissExpired,
  onRetryFeed,
  onTestPauseRule,
  onNavigateWebhooks,
}: {
  halted: boolean;
  cooldownSecs: number;
  staleBalanceSecs: number;
  expiredItems: PendingApprovalItem[];
  webhookMismatch?: {
    source: string;
    blocked_reason?: string | null;
    broker_rule_note?: string | null;
    summary_redacted: string;
    received_at: string;
  } | null;
  recoverySteps?: RecoveryStepNode[];
  executionProtectionSummary?: string;
  loading?: boolean;
  errorMsg?: string | null;
  offline?: boolean;
  streakDays?: number;
  onOpenResumeChecklist?: () => void;
  onRefreshBalance: () => void;
  onRecheckExpired: (item: PendingApprovalItem) => void;
  onDismissExpired: (item: PendingApprovalItem) => void;
  onRetryFeed: () => void;
  onTestPauseRule?: () => void;
  onNavigateWebhooks?: () => void;
}) {
  return (
    <div className="space-y-4" data-testid="edge-states-panel">
      {/* 04.2: Wrong 6-digit phone code cooldown banner */}
      {cooldownSecs > 0 && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-rose-500/50 bg-rose-950/35 px-4 py-3 text-xs text-rose-100"
        >
          <div className="flex items-start gap-2.5">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
            <div>
              <p className="font-semibold uppercase tracking-wide">
                Wrong 6-Digit Phone Code — 30s Cooldown Active ({cooldownSecs}s left)
              </p>
              <p className="text-rose-200/80">
                Three incorrect codes paused approvals temporarily. Emergency Stop and tightening limits never need a code.
              </p>
            </div>
          </div>
          <span className="rounded-lg border border-rose-400/50 bg-rose-950/60 px-3 py-1.5 font-mono font-semibold text-rose-200">
            Wait {cooldownSecs}s
          </span>
        </div>
      )}

      {/* 04.3: Offline banner */}
      {offline && (
        <div
          role="alert"
          data-testid="approvals-offline-banner"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed border-amber-500/50 bg-amber-950/20 px-4 py-4 text-center text-xs text-amber-100 sm:text-left"
        >
          <div className="flex items-center gap-3">
            <WifiOff className="h-5 w-5 text-amber-400" />
            <div>
              <p className="font-semibold">Offline — approvals queued safely</p>
              <p className="text-amber-200/80">
                No internet connection detected. TrueFill pauses new trade approvals until live broker quotes return.
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onRetryFeed}
            className="min-h-[38px] rounded-lg bg-amber-600 px-3.5 text-xs font-semibold text-white hover:bg-amber-500"
          >
            Check Connection
          </button>
        </div>
      )}

      {/* 04.3: Loading skeletons */}
      {loading && (
        <div className="space-y-3" data-testid="approvals-loading-skeleton">
          {[1, 2, 3].map((i) => (
            <div key={i} className="h-20 animate-pulse rounded-xl border border-[#232730] bg-[#12151c]" />
          ))}
        </div>
      )}

      {/* 04.3: Feed error card */}
      {errorMsg && (
        <div
          role="alert"
          data-testid="approvals-error-card"
          className="rounded-xl border border-dashed border-rose-500/40 bg-rose-950/15 p-5 text-center text-xs"
        >
          <AlertTriangle className="mx-auto mb-2 h-5 w-5 text-rose-400" />
          <p className="text-sm font-semibold text-[#f3f5f8]">Couldn&apos;t load the alert history feed</p>
          <p className="mt-1 text-[#8b95a7]">{errorMsg} — your open trades and Emergency Stop continue running safely.</p>
          <button
            type="button"
            onClick={onRetryFeed}
            className="mt-3 min-h-[38px] rounded-lg bg-rose-700 px-4 text-xs font-semibold text-white hover:bg-rose-600"
          >
            Retry Alert Feed
          </button>
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        {/* 04.2: Trading Halted — Approvals Locked */}
        <div
          className={`rounded-xl border p-4 text-xs ${
            halted
              ? "border-rose-500/50 bg-[#12151c]"
              : "border-[#232730] bg-[#12151c]"
          }`}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-semibold text-[#f3f5f8]">
                {halted ? "Trading Halted — Approvals Locked" : "Trading Gate — Armed & Healthy"}
              </h3>
              <span
                className={`rounded px-2 py-0.5 text-[10px] font-semibold ${
                  halted
                    ? "bg-rose-950/70 text-rose-300"
                    : "bg-emerald-950/60 text-emerald-300"
                }`}
              >
                {halted ? "LOCKED" : "OPEN"}
              </span>
            </div>
            {halted && onOpenResumeChecklist && (
              <button
                type="button"
                onClick={onOpenResumeChecklist}
                className="rounded-lg border border-[#323846] px-2.5 py-1 text-[11px] font-medium text-[#f3f5f8] hover:bg-[#1c2029]"
              >
                View Safe Resume Steps
              </button>
            )}
          </div>
          <p className="mt-2 text-[#8b95a7]">
            {halted
              ? "Emergency Stop is active. All pending buy/sell approvals stay disabled until every broker balance matches and you complete the resume checklist."
              : "What you CAN still do anytime: reject items, close leftover positions, download logs, or tighten limits with no phone code needed."}
          </p>
        </div>

        {/* 04.2: Stale Broker Balance (>30s) */}
        <div
          className={`rounded-xl border p-4 text-xs ${
            staleBalanceSecs > 30
              ? "border-amber-500/50 bg-[#12151c]"
              : "border-[#232730] bg-[#12151c]"
          }`}
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-semibold text-[#f3f5f8]">
                {staleBalanceSecs > 30
                  ? "Broker Balance Outdated (>30s)"
                  : "Broker Balances Fresh"}
              </h3>
              <span
                className={`rounded px-2 py-0.5 font-mono text-[10px] font-semibold ${
                  staleBalanceSecs > 30
                    ? "bg-amber-950/70 text-amber-300"
                    : "bg-emerald-950/60 text-emerald-300"
                }`}
              >
                {staleBalanceSecs}s OLD
              </span>
            </div>
            <button
              type="button"
              onClick={onRefreshBalance}
              className="inline-flex min-h-[36px] items-center gap-1.5 rounded-lg bg-amber-600 px-3 text-xs font-semibold text-white hover:bg-amber-500"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Refresh Balance
            </button>
          </div>
          <p className="mt-2 text-[#8b95a7]">
            TrueFill refuses to approve live entries using balances older than 30 seconds.
          </p>
        </div>
      </div>

      {/* 04.2: Expired Approval Cards + Webhook Mismatch Alert */}
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="space-y-2 rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
          <div className="flex items-center gap-2">
            <h3 className="text-sm font-semibold text-[#f3f5f8]">Expired Approvals</h3>
            <span className="rounded bg-[#1c2029] px-2 py-0.5 font-mono text-[10px] text-[#8b95a7]">
              {expiredItems.length}
            </span>
          </div>
          {expiredItems.length === 0 ? (
            <p className="text-[#6e7788]">No expired proposals awaiting dismiss or price re-check.</p>
          ) : (
            expiredItems.map((exp) => (
              <div key={exp.order_id} className="space-y-2 rounded-lg border border-blue-500/30 bg-[#0e1014] p-3">
                <p className="font-semibold text-[#f3f5f8]">
                  {exp.strategy_name} · <span className="font-mono text-[#a0a8b8]">{exp.symbol}</span>
                </p>
                <p className="text-[11px] text-[#8b95a7]">
                  Old quote ₹{formatPrice1e4(exp.limit_price_1e4)} → Current ₹
                  {formatPrice1e4(exp.fresh_price_1e4 ?? exp.limit_price_1e4)}. Auto-cancelled so you never chase a stale entry.
                </p>
                <div className="flex justify-end gap-2">
                  <button
                    type="button"
                    onClick={() => onDismissExpired(exp)}
                    className="min-h-[34px] rounded-lg border border-[#323846] px-3 text-[11px] text-[#a0a8b8]"
                  >
                    Dismiss
                  </button>
                  <button
                    type="button"
                    onClick={() => onRecheckExpired(exp)}
                    className="min-h-[34px] rounded-lg bg-blue-600 px-3 text-[11px] font-semibold text-white hover:bg-blue-500"
                  >
                    Re-Check Fresh Price
                  </button>
                </div>
              </div>
            ))
          )}
        </div>

        <div className="space-y-2 rounded-xl border border-rose-500/30 bg-[#12151c] p-4 text-xs">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 text-rose-400" />
              <h3 className="text-sm font-semibold text-[#f3f5f8]">Incoming Webhook Security Guard</h3>
            </div>
            {onNavigateWebhooks && (
              <button
                type="button"
                onClick={onNavigateWebhooks}
                className="rounded border border-[#323846] px-2 py-0.5 text-[10px] text-[#a0a8b8] hover:text-white"
              >
                Open Log
              </button>
            )}
          </div>
          {webhookMismatch ? (
            <div className="space-y-1.5 rounded-lg border border-rose-500/40 bg-rose-950/20 p-3">
              <p className="font-semibold text-rose-200">
                BLOCKED · {webhookMismatch.source}
              </p>
              <p className="text-[#d5dce6]">{webhookMismatch.summary_redacted}</p>
              {webhookMismatch.blocked_reason && (
                <p className="text-[11px] text-rose-300">Reason: {webhookMismatch.blocked_reason}</p>
              )}
              {webhookMismatch.broker_rule_note && (
                <p className="text-[11px] text-emerald-300">Rule: {webhookMismatch.broker_rule_note}</p>
              )}
              <p className="font-mono text-[10px] text-[#8b95a7]">Orders placed: 0 (Safe)</p>
            </div>
          ) : (
            <p className="text-emerald-300/90">
              Zero unauthorized or wrong-broker webhook mismatches detected today.
            </p>
          )}
        </div>
      </div>

      {/* 04.2: What never needs a 6-digit phone code */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-amber-500/35 bg-amber-950/15 px-4 py-3 text-xs">
        <div className="flex items-start gap-2.5">
          <Lock className="mt-0.5 h-4 w-4 text-amber-400" />
          <div>
            <p className="font-semibold text-amber-200">
              WHAT NEVER NEEDS A 6-DIGIT PHONE CODE
            </p>
            <p className="text-[#a0a8b8]">
              Emergency Stop, pausing a strategy, rejecting a trade, and tightening any loss limit always work instantly with one click.
            </p>
          </div>
        </div>
        {onTestPauseRule && (
          <button
            type="button"
            onClick={onTestPauseRule}
            className="min-h-[36px] rounded-lg border border-amber-500/40 px-3 text-xs font-medium text-amber-200 hover:bg-amber-950/40"
          >
            Test Pause Rule
          </button>
        )}
      </div>

      {/* 04.2: Safety Lock & Cooldown Recovery Timeline */}
      <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
        <h3 className="text-sm font-semibold text-[#f3f5f8]">Safety Lock &amp; Cooldown Recovery Timeline</h3>
        <p className="mb-4 text-xs text-[#8b95a7]">
          Every locked state clears step by step — never automatically bypassing human review.
        </p>
        <SafetyRecoveryTimelineSvg steps={recoverySteps} />
      </div>

      {/* 04.3: 7-Day Clean Discipline Streak + First-Time Setup */}
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-[#f3f5f8]">7-Day Clean Discipline Streak</h3>
            <span className="font-mono font-semibold text-emerald-300">{streakDays} / 7 days</span>
          </div>
          <div className="mt-3 grid grid-cols-7 gap-2">
            {["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map((d, idx) => (
              <div
                key={d}
                className={`flex flex-col items-center gap-1 rounded-lg border py-2 ${
                  idx < streakDays
                    ? "border-emerald-500/40 bg-emerald-950/25 text-emerald-300"
                    : "border-[#232730] bg-[#0e1014] text-[#6e7788]"
                }`}
              >
                <CheckCircle2 className="h-3.5 w-3.5" />
                <span className="text-[10px]">{d}</span>
              </div>
            ))}
          </div>
        </div>

        <div className="space-y-2 rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
          <h3 className="text-sm font-semibold text-[#f3f5f8]">First-Time Alert Setup</h3>
          <div className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0e1014] px-3 py-2">
            <div>
              <p className="font-medium text-[#f3f5f8]">Telegram Private Bot</p>
              <p className="text-[10px] text-[#6e7788]">Instant push for approvals &amp; Emergency Stop</p>
            </div>
            <span className="rounded bg-blue-600/20 px-2 py-0.5 text-[10px] font-semibold text-blue-300">Ready</span>
          </div>
          <div className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0e1014] px-3 py-2">
            <div>
              <p className="font-medium text-[#f3f5f8]">Phone Push (Companion App)</p>
              <p className="text-[10px] text-[#6e7788]">Works over Wi-Fi or mobile data with quiet hours</p>
            </div>
            <span className="rounded bg-[#1c2029] px-2 py-0.5 text-[10px] font-semibold text-[#a0a8b8]">Optional</span>
          </div>
          <div className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0e1014] px-3 py-2">
            <div>
              <p className="font-medium text-[#f3f5f8]">Authenticator App (6-Digit Code)</p>
              <p className="text-[10px] text-[#6e7788]">Offline 30s rolling code — never SMS OTP</p>
            </div>
            <span className="rounded bg-emerald-950/60 px-2 py-0.5 text-[10px] font-semibold text-emerald-300">Verified</span>
          </div>
        </div>
      </div>

      {/* 04.2: Execution Protection Strip */}
      <div className="rounded-xl border border-amber-500/30 bg-[#12151c] px-4 py-3 text-xs">
        <p className="font-semibold text-amber-200">
          Execution Protection — Handling Bad Fills &amp; Drops Safely
        </p>
        <p className="mt-1 font-mono text-[11px] text-emerald-300">
          {executionProtectionSummary ??
            `Backup Stop: Active · Free Margin Safety Check: Enabled · Sample Floor: ${formatPaiseInr(0)}`}
        </p>
      </div>
    </div>
  );
}
