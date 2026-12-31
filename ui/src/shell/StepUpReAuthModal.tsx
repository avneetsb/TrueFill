import { useState } from "react";

export interface StepUpReAuthModalProps {
  open: boolean;
  actionLabel: string;
  onCancel: () => void;
  onConfirm: (code: string) => void;
}

export function StepUpReAuthModal({
  open,
  actionLabel,
  onCancel,
  onConfirm,
}: StepUpReAuthModalProps) {
  const [code, setCode] = useState("");
  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-label="Phone Code Confirmation"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-sm rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8]">
        <h2 className="text-base font-semibold">Confirm With 6-Digit Phone Code</h2>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Extra verification is required before: {actionLabel}
        </p>
        <input
          aria-label="Step-Up 6-Digit Code"
          inputMode="numeric"
          maxLength={6}
          value={code}
          onChange={(e) => setCode(e.target.value)}
          placeholder="000000"
          className="mt-3 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 font-mono text-sm text-[#F3F5F8]"
        />
        <div className="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="rounded-lg border border-[#323846] px-3 py-1.5 text-xs text-[#A0A8B8]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={code.trim().length !== 6}
            onClick={() => {
              onConfirm(code.trim());
              setCode("");
            }}
            className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white disabled:opacity-50"
          >
            Confirm Action
          </button>
        </div>
      </div>
    </div>
  );
}
