import React, { useState } from "react";
import type {
  MonitorAlertItemDto,
  MonitorBookmarkDto,
  MonitorGrafanaStatusDto,
} from "@/lib/api";

export interface AlertsBundleTabProps {
  alerts: MonitorAlertItemDto[];
  bookmarks?: MonitorBookmarkDto[];
  grafanaStatus: MonitorGrafanaStatusDto;
  exportingBundle?: boolean;
  bundleDigest?: string | null;
  silenceError?: string | null;
  onSilenceAlert: (alertId: string, severity: string, durationMins: number, comment: string) => void;
  onExportBundle: () => void;
  onOpenBookmark?: (bookmark: MonitorBookmarkDto) => void;
  onDeleteBookmark?: (bookmarkId: string) => void;
}

export function AlertsBundleTab({
  alerts,
  bookmarks = [],
  grafanaStatus,
  exportingBundle = false,
  bundleDigest = null,
  silenceError = null,
  onSilenceAlert,
  onExportBundle,
  onOpenBookmark,
  onDeleteBookmark,
}: AlertsBundleTabProps) {
  const [silencingId, setSilencingId] = useState<string | null>(null);
  const [silenceMins, setSilenceMins] = useState("30");
  const [silenceReason, setSilenceReason] = useState("");

  const activeSilenceAlert = alerts.find((a) => a.alert_id === silencingId) ?? null;
  const grafanaEnabled = grafanaStatus.enabled ?? grafanaStatus.sso_enabled ?? true;
  const grafanaDeepLink = grafanaStatus.deep_link_url ?? grafanaStatus.deep_link_path ?? "/grafana/";

  const handleConfirmSilence = (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeSilenceAlert) return;
    const mins = Math.min(240, Math.max(5, Number.parseInt(silenceMins, 10) || 30));
    onSilenceAlert(
      activeSilenceAlert.alert_id,
      activeSilenceAlert.severity,
      mins,
      silenceReason.trim() || "Operator acknowledged",
    );
    setSilencingId(null);
    setSilenceReason("");
  };

  return (
    <div className="space-y-4 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#12151C] p-4">
        <div>
          <h3 className="text-sm font-semibold text-[#F3F5F8]">
            1-Click Scrubbed Diagnostic Support Bundle &amp; Grafana SSO
          </h3>
          <p className="text-[#A0A8B8]">
            Exports a dual-scrubbed &lt;= 10 MiB snapshot with integrity digest and zero secret
            credentials.
          </p>
          {bundleDigest && (
            <p className="mt-1 font-mono text-[11px] text-emerald-300">
              Latest Bundle Digest: {bundleDigest}
            </p>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {grafanaEnabled && (
            <a
              href={grafanaDeepLink}
              target="_blank"
              rel="noopener noreferrer"
              className="rounded-lg border border-[#323846] bg-[#0E1014] px-3 py-2 font-semibold text-[#D5DCE6] hover:bg-[#1F242E]"
            >
              Open Full Grafana Dashboards (SSO)
            </a>
          )}
          <button
            type="button"
            onClick={onExportBundle}
            disabled={exportingBundle}
            className="rounded-lg bg-blue-600 px-3.5 py-2 font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
          >
            {exportingBundle ? "Building Scrubbed Bundle..." : "Download Support Bundle"}
          </button>
        </div>
      </div>

      {silenceError && (
        <div
          role="alert"
          className="rounded-lg border border-rose-500/50 bg-rose-950/40 px-4 py-2.5 text-rose-200"
        >
          {silenceError}
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-3">
        <div className="space-y-2 rounded-xl border border-[#232730] bg-[#12151C] p-4 lg:col-span-2">
          <h3 className="text-sm font-semibold text-[#F3F5F8]">
            Active Safety &amp; Operations Alerts ({alerts.length})
          </h3>
          {alerts.length === 0 ? (
            <p className="rounded-lg border border-dashed border-[#323846] bg-[#0E1014] p-6 text-center text-[#A0A8B8]">
              No active alerts right now. All monitored systems look steady.
            </p>
          ) : (
            alerts.map((alert) => {
              const isP0 =
                alert.severity.toUpperCase() === "P0" || alert.silenceable === false;
              const title = alert.title || alert.name || alert.alert_id;
              return (
                <div
                  key={alert.alert_id}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-[#232730] bg-[#0E1014] p-3"
                >
                  <div className="space-y-0.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className={`rounded-full px-2 py-0.5 font-mono text-[11px] font-semibold ${
                          isP0
                            ? "bg-rose-950/70 text-rose-300"
                            : "bg-amber-950/70 text-amber-300"
                        }`}
                      >
                        {alert.severity}
                      </span>
                      <span className="font-semibold text-[#F3F5F8]">{title}</span>
                      <span className="font-mono text-[#6E7788]">{alert.service}</span>
                      {alert.state.toUpperCase() === "SILENCED" ||
                      alert.state.toUpperCase() === "SUPPRESSED" ? (
                        <span className="rounded bg-[#1F242E] px-1.5 py-0.5 text-[10px] text-[#A0A8B8]">
                          Silenced
                        </span>
                      ) : null}
                    </div>
                    <p className="text-[#A0A8B8]">{alert.summary}</p>
                  </div>
                  {isP0 ? (
                    <span className="rounded-lg border border-rose-500/40 bg-rose-950/40 px-2.5 py-1 text-[11px] font-semibold text-rose-200">
                      Critical Safety (P0 — Cannot Be Silenced)
                    </span>
                  ) : (
                    <button
                      type="button"
                      onClick={() => setSilencingId(alert.alert_id)}
                      className="rounded-lg border border-[#323846] px-2.5 py-1 text-[11px] font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
                    >
                      Silence (up to 4h)
                    </button>
                  )}
                </div>
              );
            })
          )}

          {activeSilenceAlert && (
            <form
              onSubmit={handleConfirmSilence}
              className="mt-3 flex flex-wrap items-end gap-3 rounded-lg border border-amber-500/40 bg-[#0A0B0D] p-3"
            >
              <div className="space-y-1">
                <label htmlFor="silence-mins" className="text-[#A0A8B8]">
                  Silence Duration (minutes, max 240)
                </label>
                <input
                  id="silence-mins"
                  type="number"
                  min={5}
                  max={240}
                  value={silenceMins}
                  onChange={(e) => setSilenceMins(e.target.value)}
                  className="w-28 rounded border border-[#323846] bg-[#12151C] px-2 py-1 font-mono"
                />
              </div>
              <div className="min-w-48 flex-1 space-y-1">
                <label htmlFor="silence-reason" className="text-[#A0A8B8]">
                  Reason for Silencing {activeSilenceAlert.title || activeSilenceAlert.name}
                </label>
                <input
                  id="silence-reason"
                  value={silenceReason}
                  onChange={(e) => setSilenceReason(e.target.value)}
                  placeholder="Planned maintenance window..."
                  className="w-full rounded border border-[#323846] bg-[#12151C] px-2 py-1"
                />
              </div>
              <button
                type="submit"
                className="rounded-lg bg-amber-600 px-3 py-1.5 font-semibold text-white"
              >
                Confirm Silence
              </button>
              <button
                type="button"
                onClick={() => setSilencingId(null)}
                className="rounded-lg border border-[#323846] px-2.5 py-1.5 text-[#A0A8B8]"
              >
                Cancel
              </button>
            </form>
          )}
        </div>

        <div
          className="space-y-2 rounded-xl border border-[#232730] bg-[#12151C] p-4"
          data-testid="saved-bookmarks-card"
        >
          <h3 className="text-sm font-semibold text-[#F3F5F8]">
            Saved Log &amp; Trace Bookmarks ({bookmarks.length})
          </h3>
          {bookmarks.length === 0 ? (
            <p className="rounded-lg border border-dashed border-[#323846] bg-[#0E1014] p-4 text-center text-[#6E7788]">
              Bookmark any log entry, order trace, or metric window to keep quick links here.
            </p>
          ) : (
            <div className="space-y-2">
              {bookmarks.map((bm) => (
                <div
                  key={bm.bookmark_id}
                  className="flex items-start justify-between gap-2 rounded-lg border border-[#232730] bg-[#0E1014] p-2.5"
                >
                  <button
                    type="button"
                    onClick={() => onOpenBookmark?.(bm)}
                    className="min-w-0 flex-1 text-left"
                  >
                    <div className="truncate font-semibold text-[#F3F5F8] hover:text-blue-300">
                      {bm.title}
                    </div>
                    <div className="mt-0.5 text-[10px] uppercase tracking-wider text-[#6E7788]">
                      {bm.kind.replace("_", " ")}
                    </div>
                    {bm.note && <div className="mt-1 truncate text-[#A0A8B8]">{bm.note}</div>}
                  </button>
                  {onDeleteBookmark && (
                    <button
                      type="button"
                      aria-label={`Delete bookmark ${bm.title}`}
                      onClick={() => onDeleteBookmark(bm.bookmark_id)}
                      className="rounded px-1.5 py-0.5 text-[#6E7788] hover:text-rose-300"
                    >
                      &times;
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
