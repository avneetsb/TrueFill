import type { EgressIpCheckResponseDto } from "@/lib/api";

export interface EgressIpStatusBannerProps {
  ipCheck: EgressIpCheckResponseDto;
  vaultDevMemoryMode?: boolean;
  verifying?: boolean;
  onVerify: () => void;
  onOpenVault?: () => void;
}

export function EgressIpStatusBanner({
  ipCheck,
  vaultDevMemoryMode = false,
  verifying = false,
  onVerify,
  onOpenVault,
}: EgressIpStatusBannerProps) {
  return (
    <div className="space-y-2.5" data-testid="egress-ip-banner">
      {!ipCheck.is_match ? (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#E11D48]/50 bg-[#BE123C]/15 px-4 py-3 text-xs text-[#FDA4AF]"
        >
          <div className="space-y-0.5">
            <div className="text-sm font-semibold text-[#FDA4AF]">
              SEBI STATIC IP MISMATCH DETECTED — ALL LIVE NEW ORDERS BLOCKED AUTOMATICALLY
            </div>
            <p className="text-xs text-[#F3F5F8]/85">
              Expected whitelisted IP{" "}
              <span className="font-mono font-semibold">{ipCheck.expected_sebi_ipv4}</span>, but
              outbound proxy reported{" "}
              <span className="font-mono font-semibold">
                {ipCheck.observed_ipv4 || "consensus unavailable"}
              </span>
              . Read-only price feeds remain active and existing positions can still close safely.
            </p>
          </div>
          <button
            type="button"
            onClick={onVerify}
            disabled={verifying}
            className="shrink-0 rounded-lg border border-[#E11D48]/60 bg-[#BE123C] px-3 py-1.5 text-xs font-semibold text-white hover:bg-[#E11D48] disabled:opacity-50"
          >
            {verifying ? "Checking IP..." : "Inspect Egress Proxy"}
          </button>
        </div>
      ) : (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#10B981]/35 bg-[#10B981]/10 px-4 py-2.5 text-xs text-[#6EE7B7]">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-semibold">
              SEBI Whitelisted Static IP:{" "}
              <span className="font-mono text-[#F3F5F8]">{ipCheck.observed_ipv4}</span>
            </span>
            <span className="rounded-full border border-[#10B981]/40 bg-[#10B981]/15 px-2 py-0.5 font-mono text-[10px] font-semibold">
              Verified Match
            </span>
            <span className="text-[#A0A8B8]">
              Dual-source: <span className="font-mono">{ipCheck.source_a_ip}</span> &amp;{" "}
              <span className="font-mono">{ipCheck.source_b_ip}</span>
            </span>
          </div>
          <button
            type="button"
            onClick={onVerify}
            disabled={verifying}
            className="rounded-lg border border-[#10B981]/40 px-2.5 py-1 text-[11px] font-medium text-[#6EE7B7] hover:bg-[#10B981]/15 disabled:opacity-50"
          >
            {verifying ? "Checking IP..." : "Run Live IP Check"}
          </button>
        </div>
      )}

      {vaultDevMemoryMode && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#F59E0B]/45 bg-[#F59E0B]/12 px-4 py-2.5 text-xs text-[#FCD34D]"
        >
          <div>
            <div className="font-semibold">
              Temporary Development Vault Active — Running in In-Memory Mode
            </div>
            <p className="text-[11px] text-[#F3F5F8]/80">
              Broker secrets stored right now will clear on restart. Live real-money broker
              promotion stays blocked until persistent encrypted disk storage is enabled.
            </p>
          </div>
          {onOpenVault && (
            <button
              type="button"
              onClick={onOpenVault}
              className="shrink-0 rounded-lg border border-[#F59E0B]/60 bg-[#F59E0B]/20 px-3 py-1.5 text-xs font-semibold text-[#FCD34D] hover:bg-[#F59E0B]/30"
            >
              Open Secret Vault
            </button>
          )}
        </div>
      )}
    </div>
  );
}
