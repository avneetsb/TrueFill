import React, { useEffect, useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";

export interface OAuthReconnectModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  healthyPeers?: BrokerHubCardDto[];
  errorMessage?: string | null;
  stateExpiresAt?: string | null;
  onStartBrowserSignIn: (brokerSlug: string) => void;
  onCompleteManualPaste: (brokerSlug: string, pastedUrlOrCode: string) => void;
  onClose: () => void;
}

export function OAuthReconnectModal({
  open,
  broker,
  healthyPeers = [],
  errorMessage = null,
  stateExpiresAt = null,
  onStartBrowserSignIn,
  onCompleteManualPaste,
  onClose,
}: OAuthReconnectModalProps) {
  const [pastedValue, setPastedValue] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [mode, setMode] = useState<"browser" | "paste">("browser");
  const [remainingSecs, setRemainingSecs] = useState<number>(300);

  useEffect(() => {
    if (!open || !stateExpiresAt) return;
    const update = () => {
      const diff = Math.max(0, Math.floor((new Date(stateExpiresAt).getTime() - Date.now()) / 1000));
      setRemainingSecs(diff);
    };
    update();
    const id = window.setInterval(update, 1000);
    return () => window.clearInterval(id);
  }, [open, stateExpiresAt]);

  if (!open || !broker) return null;

  const mins = String(Math.floor(remainingSecs / 60)).padStart(2, "0");
  const secs = String(remainingSecs % 60).padStart(2, "0");

  const handleManualSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!pastedValue.trim()) {
      setErrorMsg("Paste the full redirect web address or session code from your browser.");
      return;
    }
    setErrorMsg(null);
    onCompleteManualPaste(broker.provider_slug, pastedValue.trim());
    setPastedValue("");
  };

  const displayError = errorMsg ?? errorMessage;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-[#050609]/80 p-4 backdrop-blur-xs">
      <div
        role="dialog"
        aria-label={`Daily Morning Sign-In for ${broker.display_name}`}
        className="my-auto w-full max-w-3xl rounded-xl border border-[#323846] bg-[#121418] p-5 text-[#F3F5F8] shadow-2xl"
      >
        <div className="mb-3 flex flex-wrap items-start justify-between gap-2 border-b border-[#232730] pb-2.5">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-base font-semibold">
                Daily Morning Broker Sign-In — {broker.display_name}
              </h3>
              <span className="rounded-full border border-[#F59E0B]/45 bg-[#F59E0B]/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#FCD34D]">
                ZERO RESTART
              </span>
            </div>
            <p className="mt-0.5 text-xs text-[#A0A8B8]">
              Indian broker sessions reset daily at 06:00 IST. Renew before 08:45 IST with zero
              service restarts.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-[#323846] px-2.5 py-1 text-xs text-[#A0A8B8] hover:text-white"
          >
            Close
          </button>
        </div>

        <div className="grid gap-4 md:grid-cols-5">
          {/* Left: Healthy Peers & Anti-CAPTCHA Explanation */}
          <div className="space-y-3 md:col-span-2">
            <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-3">
              <div className="mb-2 flex items-center justify-between text-xs font-semibold">
                <span>Healthy Peer Brokers</span>
                <span className="font-mono text-[10px] text-[#6EE7B7]">
                  {healthyPeers.length} ONLINE
                </span>
              </div>
              <div className="space-y-1.5 text-[11px]">
                {healthyPeers.length === 0 ? (
                  <p className="text-[#6E7788]">Other brokers stay isolated during sign-in.</p>
                ) : (
                  healthyPeers.map((peer) => (
                    <div
                      key={peer.provider_slug}
                      className="flex items-center justify-between rounded border border-[#10B981]/30 bg-[#10B981]/10 px-2.5 py-1.5"
                    >
                      <span className="font-medium text-[#F3F5F8]">{peer.display_name}</span>
                      <span className="font-mono text-[10px] text-[#6EE7B7]">
                        ONLINE · {peer.last_latency_ms || 30}ms
                      </span>
                    </div>
                  ))
                )}
              </div>
            </div>

            <div className="rounded-lg border border-[#3B82F6]/30 bg-[#1D4ED8]/10 p-3 text-[11px] text-[#93C5FD]">
              <div className="mb-1 font-semibold">Why TrueFill never retries login puzzles</div>
              <p className="text-[#D5DCE6]/85">
                Retrying an automated login against a broker security check can lock your account
                for the full trading day. TrueFill halts immediately (0 retries) and resumes live
                streaming automatically after you complete 1-click sign-in.
              </p>
            </div>
          </div>

          {/* Right: 1-Click & Manual Fallback */}
          <div className="space-y-3 md:col-span-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex rounded-lg border border-[#232730] bg-[#0E1014] p-0.5 text-xs">
                <button
                  type="button"
                  onClick={() => setMode("browser")}
                  className={`rounded-md px-2.5 py-1 font-medium ${
                    mode === "browser" ? "bg-[#1D4ED8] text-white" : "text-[#A0A8B8]"
                  }`}
                >
                  One-Click Browser Login
                </button>
                <button
                  type="button"
                  onClick={() => setMode("paste")}
                  className={`rounded-md px-2.5 py-1 font-medium ${
                    mode === "paste" ? "bg-[#F59E0B]/25 text-[#FCD34D]" : "text-[#A0A8B8]"
                  }`}
                >
                  Paste Redirect URL / Code
                </button>
              </div>
              <span className="rounded-full border border-[#3B82F6]/40 bg-[#1D4ED8]/15 px-2.5 py-0.5 font-mono text-[10px] text-[#93C5FD]">
                LINK VALID · {mins}:{secs} LEFT
              </span>
            </div>

            {mode === "browser" && (
              <div className="space-y-3 rounded-lg border border-[#F59E0B]/35 bg-[#F59E0B]/10 p-3.5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="text-xs">
                    <div className="font-semibold text-[#FCD34D]">
                      Option 1: 1-Click Browser Sign-In
                    </div>
                    <p className="text-[#D5DCE6]/85">
                      Opens your broker sign-in page with a 5-minute single-use security check.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => onStartBrowserSignIn(broker.provider_slug)}
                    className="rounded-lg bg-[#1D4ED8] px-3.5 py-2 text-xs font-semibold text-white hover:bg-[#3B82F6]"
                  >
                    Start 1-Click Daily Sign-In
                  </button>
                </div>

                <div className="grid grid-cols-3 gap-2 pt-1 text-[10px] font-mono">
                  <div className="rounded border border-[#10B981]/35 bg-[#10B981]/10 px-2 py-1 text-[#6EE7B7]">
                    1. CHECK READY
                  </div>
                  <div className="rounded border border-[#F59E0B]/35 bg-[#F59E0B]/10 px-2 py-1 text-[#FCD34D]">
                    2. BROKER SIGN-IN
                  </div>
                  <div className="rounded border border-[#323846] bg-[#121418] px-2 py-1 text-[#A0A8B8]">
                    3. LIVE RESUME
                  </div>
                </div>
              </div>
            )}

            <form
              onSubmit={handleManualSubmit}
              className="space-y-2.5 rounded-lg border border-[#232730] bg-[#0E1014] p-3.5"
            >
              <div className="text-xs font-semibold text-[#FCD34D]">
                Option 2: CAPTCHA / Manual Redirect Paste Fallback
              </div>
              <p className="text-xs text-[#A0A8B8]">
                If your broker showed a CAPTCHA or did not redirect automatically, copy the full
                address bar URL or session code and paste it below.
              </p>
              {displayError && (
                <p
                  role="alert"
                  className="rounded-md bg-[#BE123C]/20 px-3 py-1.5 text-xs text-[#FDA4AF]"
                >
                  {displayError}
                </p>
              )}
              <label htmlFor="manual-redirect-paste" className="sr-only">
                Pasted Broker Redirect URL or Session Code
              </label>
              <input
                id="manual-redirect-paste"
                value={pastedValue}
                onChange={(e) => setPastedValue(e.target.value)}
                placeholder="Paste full redirect URL or broker session code..."
                className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-2 font-mono text-xs"
              />
              <button
                type="submit"
                className="rounded-lg border border-[#F59E0B]/45 bg-[#F59E0B]/20 px-3.5 py-2 text-xs font-semibold text-[#FCD34D] hover:bg-[#F59E0B]/30"
              >
                Complete Manual Sign-In
              </button>
            </form>
          </div>
        </div>
      </div>
    </div>
  );
}
