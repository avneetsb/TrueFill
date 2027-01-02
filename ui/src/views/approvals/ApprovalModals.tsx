import { useEffect, useState } from "react";
import { Lock, Minus, ShieldCheck, X } from "lucide-react";
import { formatPaiseInr } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import type { NotificationRuleItem, PendingApprovalItem } from "./types";

const REJECT_PRESETS = [
  "Event risk / news coming soon",
  "Volatility feels too low",
  "Already enough exposure today",
  "Price moved too far",
];

/** Paper 04.4: Reject With Reason Modal (NO CODE NEEDED). */
export function RejectReasonModal({
  item,
  busy,
  onCancel,
  onConfirm,
}: {
  item: PendingApprovalItem;
  busy: boolean;
  onCancel: () => void;
  onConfirm: (reason: string) => void;
}) {
  const [selected, setSelected] = useState(REJECT_PRESETS[0] ?? "Operator rejected");
  const [note, setNote] = useState("");

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Reject With Reason"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md space-y-4 rounded-xl border border-rose-500/40 bg-[#12151c] p-5 text-[#f3f5f8] shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-semibold">Reject With Reason</h3>
              <span className="rounded bg-rose-500/15 px-2 py-0.5 text-[10px] font-semibold text-rose-300">
                NO CODE NEEDED
              </span>
            </div>
            <p className="mt-0.5 text-xs text-[#8b95a7]">
              Saved to your journal so you learn what you skip.
            </p>
          </div>
          <button type="button" onClick={onCancel} aria-label="Close reject dialog" className="text-[#8b95a7] hover:text-white">
            <X className="h-4 w-4" />
          </button>
        </div>

        <p className="font-mono text-xs text-[#d5dce6]">
          {item.strategy_name} · {item.symbol}
        </p>

        <div className="space-y-2">
          {REJECT_PRESETS.map((preset) => (
            <label
              key={preset}
              className={`flex cursor-pointer items-center gap-2.5 rounded-lg border px-3 py-2 text-xs transition ${
                selected === preset
                  ? "border-rose-500/60 bg-rose-950/30 text-white"
                  : "border-[#232730] bg-[#0e1014] text-[#a0a8b8] hover:border-[#323846]"
              }`}
            >
              <input
                type="radio"
                name="reject-preset"
                checked={selected === preset}
                onChange={() => setSelected(preset)}
              />
              {preset}
            </label>
          ))}
        </div>

        <input
          type="text"
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder="Optional note: Waiting for RBI speech at 15:00 IST..."
          className="w-full rounded-lg border border-[#323846] bg-[#0e1014] px-3 py-2 text-xs text-[#f3f5f8] outline-none focus:border-rose-400"
        />

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="min-h-[40px] rounded-lg border border-[#323846] px-3.5 text-xs text-[#a0a8b8]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => onConfirm(note.trim() ? `${selected} — ${note.trim()}` : selected)}
            className="min-h-[40px] rounded-lg bg-rose-600 px-4 text-xs font-semibold text-white hover:bg-rose-500 disabled:opacity-50"
          >
            {busy ? "Rejecting..." : "Reject Trade"}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Paper 04.4 & 04.7: Reduce Quantity Only Drawer/Modal (CAN ONLY LOWER). */
export function ReduceSizeModal({
  item,
  busy,
  errorMsg,
  onCancel,
  onConfirm,
}: {
  item: PendingApprovalItem;
  busy: boolean;
  errorMsg?: string | null;
  onCancel: () => void;
  onConfirm: (newQty: number, reason: string, phoneCode: string) => void;
}) {
  const maxQty = item.original_qty ?? item.qty;
  const lotSize = Math.max(1, item.lot_size ?? 1);
  const maxLots = Math.max(1, Math.floor(maxQty / lotSize));
  const [lots, setLots] = useState(Math.max(1, maxLots - (maxLots > 1 ? 1 : 0)));
  const [note, setNote] = useState("");
  const [phoneCode, setPhoneCode] = useState("");

  const newQty = Math.min(maxQty, lots * lotSize);
  const scale = maxQty > 0 ? newQty / maxQty : 1;
  const adjLoss = Math.round((item.max_loss_paise ?? 0) * scale);
  const adjCap = Math.round((item.required_capital_paise ?? 0) * scale);
  const needsCode = item.mode === "LIVE" && item.intent !== "RISK_REDUCING";

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Reduce Quantity Only"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md space-y-4 rounded-xl border border-blue-500/40 bg-[#12151c] p-5 text-[#f3f5f8] shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-sm font-semibold">Reduce Quantity Only</h3>
              <span className="rounded bg-blue-500/20 px-2 py-0.5 text-[10px] font-semibold text-blue-300">
                CAN ONLY LOWER
              </span>
            </div>
            <p className="mt-0.5 text-xs text-[#8b95a7]">
              Safety rule: you can shrink a trade, never increase it here.
            </p>
          </div>
          <button type="button" onClick={onCancel} aria-label="Close reduce size dialog" className="text-[#8b95a7] hover:text-white">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-2 rounded-lg border border-[#232730] bg-[#0e1014] p-3">
          <div className="flex items-center justify-between text-xs">
            <span className="text-[#8b95a7]">Proposed: {maxLots} lot(s) ({maxQty} qty)</span>
            <span className="font-mono font-semibold text-blue-300">
              New: {lots} lot(s) ({newQty} qty)
            </span>
          </div>
          <input
            type="range"
            min={1}
            max={maxLots}
            value={lots}
            onChange={(e) => setLots(Math.min(maxLots, Math.max(1, Number(e.target.value))))}
            aria-label="Reduced lot size slider"
            className="w-full accent-blue-500"
          />
          <div className="flex items-center justify-between pt-1">
            <button
              type="button"
              onClick={() => setLots((l) => Math.max(1, l - 1))}
              className="inline-flex min-h-[36px] items-center gap-1 rounded border border-[#323846] px-2.5 text-xs hover:bg-[#1c2029]"
            >
              <Minus className="h-3 w-3" /> 1 Lot
            </button>
            <span className="inline-flex items-center gap-1 rounded border border-[#232730] bg-[#15181e] px-2.5 py-1 text-[11px] text-[#6e7788]">
              <Lock className="h-3 w-3" /> +1 Locked (Max {maxLots})
            </span>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3 rounded-lg border border-[#232730] bg-[#0e1014] p-3 text-xs font-mono">
          <div>
            <p className="text-[10px] text-[#6e7788]">NEW MAX LOSS</p>
            <p className="font-semibold text-emerald-300">-{formatPaiseInr(adjLoss)}</p>
          </div>
          <div>
            <p className="text-[10px] text-[#6e7788]">NEW CAPITAL</p>
            <p className="font-semibold text-[#f3f5f8]">{formatPaiseInr(adjCap)}</p>
          </div>
        </div>

        {needsCode && (
          <TotpCodeInput
            value={phoneCode}
            onChange={setPhoneCode}
            label="6-Digit Phone Code (Real Money Approval)"
            inputAriaLabel="Reduce Size 6-Digit Phone Code"
          />
        )}

        <input
          type="text"
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder="Optional reduction note (saved to audit log)..."
          className="w-full rounded-lg border border-[#323846] bg-[#0e1014] px-3 py-2 text-xs text-[#f3f5f8] outline-none focus:border-blue-400"
        />

        {errorMsg && (
          <p role="alert" className="rounded border border-rose-500/40 bg-rose-950/40 px-3 py-1.5 text-xs text-rose-200">
            {errorMsg}
          </p>
        )}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="min-h-[40px] rounded-lg border border-[#323846] px-3.5 text-xs text-[#a0a8b8]"
          >
            Keep {maxLots} Lot(s)
          </button>
          <button
            type="button"
            disabled={busy || (needsCode && phoneCode.length < 6)}
            onClick={() => onConfirm(newQty, note.trim() || `Reduced to ${newQty} qty`, phoneCode)}
            className="min-h-[40px] rounded-lg bg-blue-600 px-4 text-xs font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
          >
            {busy ? "Applying..." : `Apply ${lots} Lot(s)`}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Paper 04.4 & 19.2: Desktop Modal + Mobile Slide-Up Bottom Sheet for 6-Digit Phone Code Approval. */
export function PhoneCodeApprovalModal({
  item,
  busy,
  errorMsg,
  balanceAgeSecs = 4,
  onCancel,
  onConfirm,
}: {
  item: PendingApprovalItem;
  busy: boolean;
  errorMsg?: string | null;
  balanceAgeSecs?: number;
  onCancel: () => void;
  onConfirm: (phoneCode: string) => void;
}) {
  const [phoneCode, setPhoneCode] = useState("");
  const [secondsLeft, setSecondsLeft] = useState(60);

  // Auto-close after 60s safety timeout and clear code digits.
  useEffect(() => {
    const timer = window.setInterval(() => {
      setSecondsLeft((s) => {
        if (s <= 1) {
          setPhoneCode("");
          onCancel();
          return 0;
        }
        return s - 1;
      });
    }, 1000);
    return () => window.clearInterval(timer);
  }, [onCancel]);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Confirm with Phone Code"
      className="fixed inset-0 z-50 flex items-end justify-center bg-black/75 p-0 sm:items-center sm:p-4"
    >
      <div className="w-full max-w-md space-y-4 rounded-t-2xl border border-blue-500/40 bg-[#12151c] p-5 text-[#f3f5f8] shadow-2xl sm:rounded-xl">
        <div className="mx-auto mb-1 h-1 w-10 rounded-full bg-[#323846] sm:hidden" />
        <div className="flex items-start justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold">Confirm with Phone Code</h3>
            <p className="mt-0.5 text-xs text-[#8b95a7]">
              Approving <strong className="text-white">{item.strategy_name}</strong> ({item.qty} qty) on{" "}
              {item.broker_label ?? "Dhan · F&O"}.
            </p>
          </div>
          <span className="rounded-full bg-blue-950/70 px-2.5 py-0.5 font-mono text-[10px] text-blue-300">
            {secondsLeft}s left
          </span>
        </div>

        <TotpCodeInput
          value={phoneCode}
          onChange={setPhoneCode}
          autoFocus
          label="6-Digit Phone Code (Authenticator App)"
          inputAriaLabel="Approve 6-Digit Phone Code"
          helperText="Offline 30s rolling code from Google Authenticator / 1Password / Apple Passwords. Never SMS OTP."
        />

        <div className="flex items-center justify-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-950/30 px-3 py-1 text-[11px] font-medium text-emerald-300">
          <ShieldCheck className="h-3.5 w-3.5" />
          FREE MARGIN VERIFIED {balanceAgeSecs}s AGO
        </div>

        {errorMsg && (
          <p role="alert" className="rounded border border-rose-500/40 bg-rose-950/40 px-3 py-1.5 text-xs text-rose-200">
            {errorMsg}
          </p>
        )}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={() => {
              setPhoneCode("");
              onCancel();
            }}
            className="min-h-[44px] flex-1 rounded-lg border border-[#323846] px-3.5 text-xs text-[#a0a8b8] sm:flex-none"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy || phoneCode.length < 6}
            onClick={() => onConfirm(phoneCode)}
            className="min-h-[44px] flex-1 rounded-lg bg-emerald-600 px-4 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50 sm:flex-none"
          >
            {busy ? "Verifying..." : "Verify & Approve"}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Paper 04.4: Notification Rules & Quiet Hours Drawer. */
export function NotificationRulesDrawer({
  rules,
  saving,
  onToggleRule,
  onSave,
  onClose,
}: {
  rules: NotificationRuleItem[];
  saving: boolean;
  onToggleRule: (ruleKey: string) => void;
  onSave: () => void;
  onClose: () => void;
}) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Notification Rules"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-2xl space-y-4 rounded-xl border border-[#323846] bg-[#12151c] p-5 text-[#f3f5f8] shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold">Notification &amp; Channel Rules</h3>
            <p className="text-xs text-[#8b95a7]">
              Choose which alerts wake your phone vs stay silent in your daily digest. Quiet hours: 23:30–08:15 IST.
            </p>
          </div>
          <button type="button" onClick={onClose} aria-label="Close notification rules" className="text-[#8b95a7] hover:text-white">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          {rules.map((r) => {
            const lockedP0 = r.severity === "P0";
            return (
              <div
                key={r.rule_key}
                className="flex items-start justify-between gap-3 rounded-lg border border-[#232730] bg-[#0e1014] p-3"
              >
                <div className="space-y-1">
                  <p className="text-xs font-semibold text-[#f3f5f8]">{r.display_name}</p>
                  <p className="text-[11px] text-[#8b95a7]">{r.description}</p>
                  {lockedP0 && (
                    <span className="inline-block rounded bg-rose-950/50 px-1.5 py-0.5 text-[10px] font-medium text-rose-300">
                      Always bypasses quiet hours
                    </span>
                  )}
                </div>
                <button
                  type="button"
                  role="switch"
                  aria-checked={r.enabled}
                  disabled={lockedP0}
                  onClick={() => onToggleRule(r.rule_key)}
                  className={`h-6 w-11 shrink-0 rounded-full border p-0.5 transition ${
                    r.enabled
                      ? "border-emerald-500 bg-emerald-600/80"
                      : "border-[#323846] bg-[#1c2029]"
                  } ${lockedP0 ? "cursor-not-allowed opacity-70" : ""}`}
                >
                  <span
                    className={`block h-4 w-4 rounded-full bg-white transition-transform ${
                      r.enabled ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>
            );
          })}
        </div>

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="min-h-[38px] rounded-lg border border-[#323846] px-3.5 text-xs text-[#a0a8b8]"
          >
            Close
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={onSave}
            className="min-h-[38px] rounded-lg bg-blue-600 px-4 text-xs font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
          >
            {saving ? "Saving..." : "Save Rules"}
          </button>
        </div>
      </div>
    </div>
  );
}
