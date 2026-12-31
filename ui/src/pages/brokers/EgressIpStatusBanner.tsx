import type { EgressIpCheckResponseDto } from "@/lib/api";

export interface EgressIpStatusBannerProps {
  ipCheck: EgressIpCheckResponseDto;
  vaultDevMemoryMode?: boolean;
  verifying?: boolean;
  onVerify: () => void;
}

export function EgressIpStatusBanner({
  ipCheck,
  vaultDevMemoryMode = false,
  verifying = false,
  onVerify,
}: EgressIpStatusBannerProps) {
  return (
    <div className="space-y-2" data-testid="egress-ip-banner">
      <div
        className={`flex flex-wrap items-center justify-between gap-3 rounded-xl border px-4 py-3 text-sm ${
          ipCheck.is_match
            ? "border-emerald-500/40 bg-emerald-950/30 text-emerald-200"
            : "border-rose-500/50 bg-rose-950/40 text-rose-200"
        }`}
      >
        <div className="space-y-0.5">
          <div className="font-semibold">
            SEBI Whitelisted Static IP:{" "}
            <span className="font-mono">{ipCheck.observed_ipv4}</span>{" "}
            <span className="ml-2 rounded-full border border-current/40 px-2 py-0.5 text-xs">
              {ipCheck.is_match ? "Verified Match" : "IP Mismatch Alert"}
            </span>
          </div>
          <p className="text-xs opacity-80">
            Expected <span className="font-mono">{ipCheck.expected_sebi_ipv4}</span> · Dual-source
            checks: <span className="font-mono">{ipCheck.source_a_ip}</span> &amp;{" "}
            <span className="font-mono">{ipCheck.source_b_ip}</span>
          </p>
        </div>
        <button
          type="button"
          onClick={onVerify}
          disabled={verifying}
          className="rounded-lg border border-current/40 px-3 py-1.5 text-xs font-medium hover:bg-white/10 disabled:opacity-50"
        >
          {verifying ? "Checking IP..." : "Re-Verify Static IP"}
        </button>
      </div>

      {vaultDevMemoryMode && (
        <div
          role="alert"
          className="rounded-xl border border-amber-500/50 bg-amber-950/40 px-4 py-2.5 text-xs text-amber-200"
        >
          <strong>Temporary Development Vault Active:</strong> Secret Vault is running in temporary
          in-memory mode. Live real-money broker promotion stays blocked until persistent encrypted
          disk storage is enabled.
        </div>
      )}
    </div>
  );
}
