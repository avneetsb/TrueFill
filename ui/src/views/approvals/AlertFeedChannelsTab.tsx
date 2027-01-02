import { useState } from "react";
import { BellRing, Check, Send, Volume2, VolumeX } from "lucide-react";
import type { NotificationChannelCard, UnackedAlertItem } from "./types";

const FILTER_OPTIONS = [
  { id: "ALL", label: "All" },
  { id: "URGENT", label: "Urgent" },
  { id: "ACTION_NEEDED", label: "Action Needed" },
  { id: "HEADS_UP", label: "Heads-Up" },
  { id: "DAILY_SUMMARY", label: "Daily Summary" },
] as const;

function categoryOf(al: UnackedAlertItem): string {
  if (al.plain_category) return al.plain_category;
  switch (al.severity) {
    case "P0":
      return "URGENT";
    case "P1":
      return "ACTION_NEEDED";
    case "P2":
      return "HEADS_UP";
    default:
      return "DAILY_SUMMARY";
  }
}

/** Paper 04.5: Alert Feed & Notification Channels. */
export function AlertFeedChannelsTab({
  alerts,
  channels,
  testingFailover,
  failoverResult,
  onAckAlert,
  onAckAll,
  onToggleMute,
  onTestFailover,
}: {
  alerts: UnackedAlertItem[];
  channels: NotificationChannelCard[];
  testingFailover?: boolean;
  failoverResult?: string | null;
  onAckAlert: (id: string) => void;
  onAckAll: () => void;
  onToggleMute: (id: string, nextMuted: boolean) => void;
  onTestFailover: () => void;
}) {
  const [filter, setFilter] = useState<string>("ALL");
  const filtered = alerts.filter((a) => filter === "ALL" || categoryOf(a) === filter);

  return (
    <div className="space-y-5" data-testid="alert-feed-channels-tab">
      {/* 3 Primary Channel Cards */}
      <div className="grid gap-3 md:grid-cols-3">
        {channels.slice(0, 3).map((ch) => (
          <div key={ch.channel_key} className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-sm font-semibold text-[#f3f5f8]">{ch.display_name}</h3>
              <span
                className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                  ch.status === "CONNECTED" || ch.status === "VERIFIED"
                    ? "bg-emerald-950/60 text-emerald-300"
                    : "bg-amber-950/60 text-amber-300"
                }`}
              >
                {ch.status}
              </span>
            </div>
            <p className="mt-1 font-mono text-[10px] text-[#6e7788]">{ch.tier_label}</p>
            <p className="mt-2 text-xs text-[#8b95a7]">{ch.description}</p>
          </div>
        ))}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#12151c] px-4 py-3 text-xs">
        <div>
          <p className="font-semibold text-[#f3f5f8]">Synthetic Failover Drill</p>
          <p className="text-[#8b95a7]">
            {failoverResult ?? "Verify ordered alert delivery without waking external trading systems."}
          </p>
        </div>
        <button
          type="button"
          disabled={testingFailover}
          onClick={onTestFailover}
          className="inline-flex min-h-[38px] items-center gap-1.5 rounded-lg border border-[#323846] bg-[#0e1014] px-3.5 text-xs font-medium text-[#f3f5f8] hover:bg-[#1c2029] disabled:opacity-50"
        >
          <Send className="h-3.5 w-3.5" />
          {testingFailover ? "Testing..." : "Test Failover"}
        </button>
      </div>

      {/* Chronological Alert Feed */}
      <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <BellRing className="h-4 w-4 text-amber-400" />
            <h3 className="text-sm font-semibold text-[#f3f5f8]">
              Full Alert Feed ({filtered.length})
            </h3>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {FILTER_OPTIONS.map((opt) => (
              <button
                key={opt.id}
                type="button"
                onClick={() => setFilter(opt.id)}
                className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
                  filter === opt.id
                    ? "bg-blue-600 text-white"
                    : "border border-[#232730] bg-[#0e1014] text-[#8b95a7] hover:text-white"
                }`}
              >
                {opt.label}
              </button>
            ))}
            <button
              type="button"
              onClick={onAckAll}
              className="rounded-lg border border-[#323846] px-2.5 py-1 text-[11px] font-medium text-[#d5dce6] hover:bg-[#1c2029]"
            >
              Mark Alerts Read
            </button>
          </div>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full min-w-[640px] text-left text-xs">
            <thead>
              <tr className="border-b border-[#232730] text-[10px] uppercase tracking-wider text-[#6e7788]">
                <th className="py-2 pr-3">Time (IST)</th>
                <th className="py-2 pr-3">Priority</th>
                <th className="py-2 pr-3">What Happened (Plain English)</th>
                <th className="py-2 pr-3">Broker / Channel</th>
                <th className="py-2 text-right">Ack / Mute</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#1c2029]">
              {filtered.map((al) => {
                const cat = categoryOf(al);
                const badgeCls =
                  cat === "URGENT"
                    ? "bg-rose-950/60 text-rose-300"
                    : cat === "ACTION_NEEDED"
                      ? "bg-amber-950/60 text-amber-300"
                      : cat === "HEADS_UP"
                        ? "bg-blue-950/60 text-blue-300"
                        : "bg-emerald-950/60 text-emerald-300";
                const lockedMute = al.severity === "P0" && !al.acked;
                return (
                  <tr key={al.id} className="hover:bg-[#15181e]">
                    <td className="py-2.5 pr-3 font-mono text-[11px] text-[#8b95a7]">{al.created_at}</td>
                    <td className="py-2.5 pr-3">
                      <span className={`inline-flex rounded-full px-2 py-0.5 text-[10px] font-semibold ${badgeCls}`}>
                        {cat === "URGENT"
                          ? "Urgent"
                          : cat === "ACTION_NEEDED"
                            ? "Action Needed"
                            : cat === "HEADS_UP"
                              ? "Heads-Up"
                              : "Daily Summary"}
                      </span>
                    </td>
                    <td className="py-2.5 pr-3">
                      <p className="font-medium text-[#f3f5f8]">{al.title}</p>
                      <p className="text-[11px] text-[#8b95a7]">{al.detail}</p>
                    </td>
                    <td className="py-2.5 pr-3 text-[#a0a8b8]">{al.broker_channel ?? "All Brokers"}</td>
                    <td className="py-2.5 text-right">
                      <div className="inline-flex items-center gap-2">
                        <button
                          type="button"
                          disabled={al.acked}
                          onClick={() => onAckAlert(al.id)}
                          className={`inline-flex min-h-[32px] items-center gap-1 rounded border px-2.5 text-[11px] ${
                            al.acked
                              ? "border-[#232730] text-[#6e7788]"
                              : "border-[#323846] text-[#f3f5f8] hover:bg-[#1c2029]"
                          }`}
                        >
                          <Check className="h-3 w-3" />
                          {al.acked ? "Acknowledged" : "ACK Alert"}
                        </button>
                        <button
                          type="button"
                          disabled={lockedMute}
                          aria-label={lockedMute ? "Urgent alert cannot be muted" : `Toggle mute for ${al.title}`}
                          onClick={() => onToggleMute(al.id, !al.muted)}
                          className={`inline-flex h-8 w-8 items-center justify-center rounded border ${
                            lockedMute
                              ? "cursor-not-allowed border-[#232730] text-[#4b5363]"
                              : al.muted
                                ? "border-amber-500/40 bg-amber-950/30 text-amber-300"
                                : "border-[#323846] text-[#a0a8b8] hover:text-white"
                          }`}
                        >
                          {al.muted ? <VolumeX className="h-3.5 w-3.5" /> : <Volume2 className="h-3.5 w-3.5" />}
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
              {filtered.length === 0 && (
                <tr>
                  <td colSpan={5} className="py-6 text-center text-[#6e7788]">
                    No alerts matching this filter.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* 04.5: Zero alert fatigue note */}
      <div className="rounded-xl border border-blue-500/25 bg-blue-950/15 px-4 py-3 text-xs text-blue-100">
        <strong>Zero alert fatigue:</strong> Routine fills and skipped low-confidence ideas stay silently inside the Trade Journal. Only safety, regulatory, or promotion decisions interrupt your phone.
      </div>
    </div>
  );
}
