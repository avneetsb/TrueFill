import { useState } from "react";
import { History, Search, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  api,
  type PolicyChangeLogDto,
  type RulesAsOfRespDto,
  type RulesHistoryEntryDto,
} from "@/lib/api";

export interface RulesHistoryDrawerProps {
  open: boolean;
  onClose: () => void;
  rulesHistory: RulesHistoryEntryDto[];
  policyHistory: PolicyChangeLogDto[];
  onOverrideCreated: (message: string) => void;
}

/**
 * Slide-over drawer for Fee & Lot Log, Signed Policy Change History,
 * Point-in-Time Rule Inspector, and Audited Manual Rule Override Form.
 */
export function RulesHistoryDrawer({
  open,
  onClose,
  rulesHistory,
  policyHistory,
  onOverrideCreated,
}: RulesHistoryDrawerProps) {
  const [tab, setTab] = useState<"rules" | "policy" | "asof" | "override">("rules");
  const [exchange, setExchange] = useState("NSE");
  const [segment, setSegment] = useState("FNO");
  const [symbol, setSymbol] = useState("NIFTY");
  const [asOfResult, setAsOfResult] = useState<RulesAsOfRespDto | null>(null);
  const [overrideVal, setOverrideVal] = useState("");
  const [overrideType, setOverrideType] = useState("LOT_SIZE");
  const [overrideReason, setOverrideReason] = useState("");
  const [overrideTotp, setOverrideTotp] = useState("");
  const [message, setMessage] = useState<string | null>(null);

  if (!open) return null;

  const handleLookup = async () => {
    setMessage(null);
    try {
      const resp = await api.rulesAsOf({
        exchange,
        segment,
        symbol: symbol.trim() || undefined,
      });
      setAsOfResult(resp);
    } catch (e) {
      setMessage(e instanceof Error ? e.message : "Lookup failed.");
    }
  };

  const handleOverride = async () => {
    setMessage(null);
    if (!/^\d{6}$/.test(overrideTotp.trim())) {
      setMessage("Enter a valid 6-digit phone code to submit a manual rule override.");
      return;
    }
    if (overrideReason.trim().length < 8) {
      setMessage("Provide a clear reason (at least 8 characters).");
      return;
    }
    try {
      await api.rulesCreateOverride(
        {
          exchange,
          segment,
          symbol: symbol.trim().toUpperCase(),
          rule_type: overrideType,
          value: overrideVal.trim(),
          effective_from: new Date().toISOString(),
          reason: overrideReason.trim(),
        },
        overrideTotp.trim(),
      );
      setOverrideTotp("");
      setOverrideVal("");
      setOverrideReason("");
      onOverrideCreated("Manual rule override recorded with audit signature.");
      setMessage("Override recorded.");
    } catch (e) {
      setMessage(e instanceof Error ? e.message : "Override rejected.");
    }
  };

  const safeRulesHistory = Array.isArray(rulesHistory)
    ? rulesHistory
    : Array.isArray((rulesHistory as unknown as { items?: Record<string, unknown>[] })?.items)
      ? (rulesHistory as unknown as { items: Record<string, unknown>[] }).items
      : [];
  const safePolicyHistory = Array.isArray(policyHistory)
    ? policyHistory
    : Array.isArray((policyHistory as unknown as { items?: Record<string, unknown>[] })?.items)
      ? (policyHistory as unknown as { items: Record<string, unknown>[] }).items
      : Array.isArray((policyHistory as unknown as { history?: Record<string, unknown>[] })?.history)
        ? (policyHistory as unknown as { history: Record<string, unknown>[] }).history
        : [];
  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/70 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="Fee and Lot Log"
      data-testid="rules-history-drawer"
    >
      <div className="flex h-full w-full max-w-xl flex-col border-l border-[#232730] bg-[#0E1014] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[#1C2029] px-5 py-4">
          <div className="flex items-center gap-2">
            <History className="h-4 w-4 text-sky-400" />
            <h2 className="text-base font-semibold text-[#F3F5F8]">
              Fee &amp; Lot Log
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close drawer"
            className="rounded-md p-1 text-[#8B93A7] hover:bg-[#1C2029] hover:text-[#F3F5F8]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex gap-1 border-b border-[#1C2029] px-5 py-2">
          {[
            { id: "rules", label: "Rules Log" },
            { id: "policy", label: "Limit Changes" },
            { id: "asof", label: "Point-in-Time" },
            { id: "override", label: "Manual Override" },
          ].map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id as typeof tab)}
              className={`rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors ${
                tab === t.id
                  ? "bg-[#1C2029] text-[#F3F5F8]"
                  : "text-[#8B93A7] hover:text-[#F3F5F8]"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        <div className="flex-1 overflow-y-auto p-5 text-xs">
          {message && (
            <div className="mb-3 rounded-lg border border-sky-500/40 bg-sky-950/30 px-3 py-2 text-sky-100">
              {message}
            </div>
          )}

          {tab === "rules" && (
            <div className="space-y-2.5">
              {safeRulesHistory.length === 0 ? (
                <p className="text-[#8B93A7]">No rule history entries loaded yet.</p>
              ) : (
                safeRulesHistory.map((item, idx) => (
                  <div
                    key={String(item.event_id ?? idx)}
                    className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-semibold text-[#F3F5F8]">
                        {String(item.category ?? "Rule Update")}
                      </span>
                      <Badge variant="secondary" className="text-[10px]">
                        {String(item.exchange ?? "NSE")}
                      </Badge>
                    </div>
                    <p className="mt-1 text-[11px] text-[#A0A8B8]">
                      {String(item.summary ?? "")}
                    </p>
                    <div className="mt-1 font-mono text-[10px] text-[#8B93A7]">
                      {String(item.effective_date_ist ?? "")} ·{" "}
                      {String(item.status ?? "APPLIED")}
                    </div>
                  </div>
                ))
              )}
            </div>
          )}

          {tab === "policy" && (
            <div className="space-y-2.5">
              {safePolicyHistory.length === 0 ? (
                <p className="text-[#8B93A7]">No limit change audit entries recorded yet.</p>
              ) : (
                safePolicyHistory.map((entry, idx) => (
                  <div
                    key={String(entry.log_id ?? idx)}
                    className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono font-semibold text-[#F3F5F8]">
                        v{String(entry.from_version ?? "—")} → v{String(entry.to_version ?? "?")}
                      </span>
                      <Badge
                        variant={
                          entry.outcome === "APPLIED"
                            ? "success"
                            : entry.outcome === "SCHEDULED"
                              ? "warning"
                              : "destructive"
                        }
                        className="text-[10px]"
                      >
                        {String(entry.outcome ?? "RECORDED")}
                      </Badge>
                    </div>
                    <p className="mt-1 text-[11px] text-[#D1D5DB]">
                      {String(entry.reason ?? "Operator policy change")}
                    </p>
                    <div className="mt-1 font-mono text-[10px] text-[#8B93A7]">
                      {String(entry.created_at ?? "")} ·{" "}
                      {entry.is_loosening ? "Loosened" : "Tightened"}
                    </div>
                  </div>
                ))
              )}
            </div>
          )}

          {tab === "asof" && (
            <div className="space-y-3">
              <div className="grid grid-cols-3 gap-2">
                <Input value={exchange} onChange={(e) => setExchange(e.target.value.toUpperCase())} placeholder="NSE" className="h-9 font-mono text-xs" />
                <Input value={segment} onChange={(e) => setSegment(e.target.value.toUpperCase())} placeholder="FNO" className="h-9 font-mono text-xs" />
                <Input value={symbol} onChange={(e) => setSymbol(e.target.value.toUpperCase())} placeholder="NIFTY" className="h-9 font-mono text-xs" />
              </div>
              <Button size="sm" onClick={() => void handleLookup()} className="gap-1.5 text-xs">
                <Search className="h-3.5 w-3.5" /> Inspect Active Rule
              </Button>
              {asOfResult && (
                <pre className="overflow-x-auto rounded-lg border border-[#1C2029] bg-[#14171E] p-3 font-mono text-[11px] text-[#D1D5DB]">
                  {JSON.stringify(asOfResult, null, 2)}
                </pre>
              )}
            </div>
          )}

          {tab === "override" && (
            <div className="space-y-3">
              <p className="text-[11px] text-[#8B93A7]">
                Emergency manual rule overrides are logged permanently and require your 6-digit phone code.
              </p>
              <div className="grid grid-cols-2 gap-2">
                <Input value={exchange} onChange={(e) => setExchange(e.target.value.toUpperCase())} placeholder="Exchange (NSE)" className="h-9 font-mono text-xs" />
                <Input value={symbol} onChange={(e) => setSymbol(e.target.value.toUpperCase())} placeholder="Symbol (NIFTY)" className="h-9 font-mono text-xs" />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <Input value={overrideType} onChange={(e) => setOverrideType(e.target.value)} placeholder="LOT_SIZE" className="h-9 font-mono text-xs" />
                <Input value={overrideVal} onChange={(e) => setOverrideVal(e.target.value)} placeholder="New value (e.g. 75)" className="h-9 font-mono text-xs" />
              </div>
              <Input value={overrideReason} onChange={(e) => setOverrideReason(e.target.value)} placeholder="Audit reason (min 8 chars)" className="h-9 text-xs" />
              <Input
                value={overrideTotp}
                onChange={(e) => setOverrideTotp(e.target.value.replace(/\D/g, "").slice(0, 6))}
                placeholder="6-digit phone code"
                inputMode="numeric"
                maxLength={6}
                className="h-9 font-mono text-xs"
              />
              <Button size="sm" onClick={() => void handleOverride()} className="text-xs">
                Submit Audited Override
              </Button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
