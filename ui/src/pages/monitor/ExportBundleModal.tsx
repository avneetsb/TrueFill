import { useState } from "react";
import { formatStorageBytes } from "@/lib/api";

export interface ExportBundleModalProps {
  open: boolean;
  exporting: boolean;
  availableServices: string[];
  lastDigest: string | null;
  lastSizeBytes?: number | null;
  error?: string | null;
  onClose: () => void;
  onConfirmExport: (opts: { windowMins: number; services: string[] }) => void;
}

const WINDOW_OPTIONS = [
  { mins: 15, label: "Last 15 minutes" },
  { mins: 30, label: "Last 30 minutes" },
  { mins: 60, label: "Last 1 hour" },
  { mins: 180, label: "Last 3 hours" },
];

export function ExportBundleModal({
  open,
  exporting,
  availableServices,
  lastDigest,
  lastSizeBytes = null,
  error = null,
  onClose,
  onConfirmExport,
}: ExportBundleModalProps) {
  const [windowMins, setWindowMins] = useState(30);
  const [selectedServices, setSelectedServices] = useState<string[]>([]);

  if (!open) return null;

  const toggleService = (svc: string) => {
    setSelectedServices((prev) =>
      prev.includes(svc) ? prev.filter((item) => item !== svc) : [...prev, svc],
    );
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="export-bundle-title"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
      data-testid="export-bundle-modal"
    >
      <div className="w-full max-w-lg space-y-4 rounded-2xl border border-[#2C3340] bg-[#12151C] p-5 text-xs text-[#F3F5F8] shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h3 id="export-bundle-title" className="text-base font-semibold">
              Export Scrubbed Support Bundle (.json)
            </h3>
            <p className="mt-0.5 text-[#A0A8B8]">
              Generates a dual-pass scrubbed diagnostic snapshot (&lt;= 10 MB) with verified
              integrity digest and zero credentials.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close export modal"
            className="rounded-lg border border-[#323846] px-2.5 py-1 text-[#A0A8B8] hover:text-white"
          >
            Close
          </button>
        </div>

        <div className="space-y-2">
          <div className="font-medium text-[#D5DCE6]">Time Window</div>
          <div className="grid grid-cols-2 gap-2">
            {WINDOW_OPTIONS.map((opt) => (
              <button
                key={opt.mins}
                type="button"
                onClick={() => setWindowMins(opt.mins)}
                className={`rounded-lg border px-3 py-2 text-left font-medium transition-colors ${
                  windowMins === opt.mins
                    ? "border-blue-500/60 bg-blue-950/40 text-blue-100"
                    : "border-[#232730] bg-[#0E1014] text-[#A0A8B8] hover:text-white"
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <span className="font-medium text-[#D5DCE6]">Services Included</span>
            <span className="text-[11px] text-[#6E7788]">
              {selectedServices.length === 0 ? "All services" : `${selectedServices.length} selected`}
            </span>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {availableServices.map((svc) => {
              const active = selectedServices.includes(svc);
              return (
                <button
                  key={svc}
                  type="button"
                  onClick={() => toggleService(svc)}
                  className={`rounded-full border px-2.5 py-1 font-mono text-[11px] ${
                    active
                      ? "border-emerald-500/50 bg-emerald-950/50 text-emerald-200"
                      : "border-[#323846] bg-[#0E1014] text-[#A0A8B8] hover:text-white"
                  }`}
                >
                  {svc}
                </button>
              );
            })}
          </div>
        </div>

        <div className="rounded-lg border border-emerald-500/30 bg-emerald-950/25 p-3 text-[11px] text-emerald-200">
          <div className="font-semibold">Dual-Pass Secret Redaction Enabled</div>
          <p className="mt-0.5 text-emerald-200/85">
            API keys, session cookies, tokens, vault recovery shares, passwords, and personal IDs
            are stripped before leaving the server.
          </p>
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-lg border border-rose-500/40 bg-rose-950/40 px-3 py-2 text-rose-200"
          >
            {error}
          </div>
        )}

        {lastDigest && (
          <div className="rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2 font-mono text-[11px]">
            <div className="text-emerald-300">Cryptographic Digest Verified</div>
            <div className="mt-0.5 break-all text-[#D5DCE6]">{lastDigest}</div>
            {lastSizeBytes !== null && (
              <div className="mt-0.5 text-[#6E7788]">Size: {formatStorageBytes(lastSizeBytes)}</div>
            )}
          </div>
        )}

        <div className="flex items-center justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[#323846] px-3.5 py-2 font-medium text-[#A0A8B8] hover:text-white"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => onConfirmExport({ windowMins, services: selectedServices })}
            disabled={exporting}
            className="rounded-lg bg-blue-600 px-4 py-2 font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
          >
            {exporting ? "Building Scrubbed Bundle..." : "Download Support Bundle"}
          </button>
        </div>
      </div>
    </div>
  );
}
