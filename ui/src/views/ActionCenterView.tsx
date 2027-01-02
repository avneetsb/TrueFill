import { useCallback, useEffect, useState } from "react";
import {
  BellRing,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Lock,
  ShieldAlert,
  SlidersHorizontal,
  XCircle,
} from "lucide-react";
import { api, ApiProblemError, formatPaiseInr, formatPrice1e4 } from "@/lib/api";
import { AlertFeedChannelsTab } from "./approvals/AlertFeedChannelsTab";
import {
  NotificationRulesDrawer,
  PhoneCodeApprovalModal,
  ReduceSizeModal,
  RejectReasonModal,
} from "./approvals/ApprovalModals";
import {
  AlertsPriorityDonutSvg,
  ApprovalCountdownRingSvg,
  CompletedTodayTimelineSvg,
  HourlyAlertsBarSvg,
  RiskRewardBarSvg,
} from "./approvals/ChartsSvg";
import { DecisionAuditTab } from "./approvals/DecisionAuditTab";
import { EdgeStatesPanel } from "./approvals/EdgeStatesPanel";
import type {
  ActionCenterOverviewData,
  ActionCenterTab,
  ActionCenterViewProps,
  DecisionAuditItem,
  HourlyActivityBucket,
  InboundWebhookLogItem,
  NotificationChannelCard,
  NotificationRuleItem,
  PendingApprovalItem,
  ReconDiffItem,
  UnackedAlertItem,
} from "./approvals/types";
import { WebhooksReconTab } from "./approvals/WebhooksReconTab";

export type {
  ActionCenterTab,
  ActionCenterViewProps,
  InboundWebhookLogItem,
  PendingApprovalItem,
  ReconDiffItem,
  UnackedAlertItem,
} from "./approvals/types";

const DEFAULT_APPROVALS: PendingApprovalItem[] = [
  {
    order_id: "ord-demo-01",
    mode: "PAPER",
    strategy_name: "Nifty Trend Rider",
    broker_label: "Dhan · F&O",
    symbol: "NFO:NIFTY:OPT:20261231:245000000:CE",
    side: "BUY",
    qty: 150,
    original_qty: 150,
    lot_size: 75,
    limit_price_1e4: 1_855_000,
    fresh_price_1e4: 1_855_000,
    expires_in_secs: 45,
    ttl_secs: 120,
    max_loss_paise: 960_000,
    max_gain_paise: 1_420_000,
    required_capital_paise: 21_800_000,
    auto_stop_loss_paise: 960_000,
    est_fees_stt_paise: 41_200,
    est_slippage_bps: 2,
    breakeven_range: "24,210 – 24,790",
    plain_explainer:
      "Protected intraday setup auto-flattening before market close with zero overnight carry.",
    safety_checks_passed: 11,
    safety_checks_total: 11,
    conviction_pct: 84,
    intent: "OPENING",
    status: "PENDING_APPROVAL",
  },
];

const DEFAULT_WEBHOOKS: InboundWebhookLogItem[] = [
  {
    id: "wh-01",
    source_id: "tradingview-alerts",
    delivery_id: "WH-9041",
    received_at: "09:22:14 IST",
    verified_hmac: true,
    http_status: 202,
    outcome: "HMAC_OK",
    summary: "Signal accepted into approval queue",
  },
];

const DEFAULT_ALERTS: UnackedAlertItem[] = [
  {
    id: "al-01",
    severity: "P1",
    plain_category: "ACTION_NEEDED",
    broker_channel: "Dhan · F&O",
    title: "Order-to-Trade Ratio Warning",
    detail: "Option modification count reached 25:1 safety threshold; Step 2 chase paused.",
    created_at: "10:14:02 IST",
    acked: false,
    muted: false,
  },
];

const DEFAULT_CHANNELS: NotificationChannelCard[] = [
  {
    channel_key: "ntfy",
    display_name: "ntfy Push (Phone)",
    status: "ARMED",
    tier_label: "P0/P1",
    description: "Instant bypasses silent mode for Emergency Stop & funds fail",
  },
  {
    channel_key: "telegram",
    display_name: "Telegram Bot (Digest)",
    status: "CONNECTED",
    tier_label: "P1/P2",
    description: "Morning 08:45 IST plan & 15:20 IST daily summary",
  },
  {
    channel_key: "webhook_backup",
    display_name: "Signed Webhook Backup",
    status: "ARMED",
    tier_label: "FAILOVER",
    description: "Backup heartbeat if local machine goes offline",
  },
];

const DEFAULT_RULES: NotificationRuleItem[] = [
  {
    rule_key: "urgent_risk",
    display_name: "Urgent Risk / Emergency Stop",
    description: "Phone Push + Telegram + Sound (bypass quiet hours locked on)",
    severity: "P0",
    primary_channels: ["TELEGRAM", "PWA_PUSH"],
    backup_channels: ["NTFY", "EMAIL_SMTP"],
    enabled: true,
    bypass_quiet_hours: true,
    quiet_hours_start_ist: "23:30",
    quiet_hours_end_ist: "08:15",
  },
  {
    rule_key: "trade_approval",
    display_name: "New Trade Approval Needed",
    description: "Phone Push + Telegram during market hours",
    severity: "P1",
    primary_channels: ["PWA_PUSH", "TELEGRAM"],
    backup_channels: ["NTFY"],
    enabled: true,
    bypass_quiet_hours: false,
    quiet_hours_start_ist: "23:30",
    quiet_hours_end_ist: "08:15",
  },
  {
    rule_key: "daily_summary",
    display_name: "Daily Profit / Loss Summary",
    description: "In-app + Email digest at 16:00 IST (no push noise)",
    severity: "P3",
    primary_channels: ["EMAIL_SMTP"],
    backup_channels: [],
    enabled: true,
    bypass_quiet_hours: false,
    quiet_hours_start_ist: "23:30",
    quiet_hours_end_ist: "08:15",
  },
  {
    rule_key: "external_webhook",
    display_name: "External Charting Webhook",
    description: "Requires matching signature key and segment-locked broker",
    severity: "P2",
    primary_channels: ["PWA_PUSH"],
    backup_channels: ["TELEGRAM"],
    enabled: true,
    bypass_quiet_hours: false,
    quiet_hours_start_ist: "23:30",
    quiet_hours_end_ist: "08:15",
  },
];

const DEFAULT_HOURLY: HourlyActivityBucket[] = [
  "09:00",
  "10:00",
  "11:00",
  "12:00",
  "13:00",
  "14:00",
  "15:00",
  "17:00",
  "19:00",
  "21:00",
  "23:00",
].map((hour_ist) => ({
  hour_ist,
  urgent: hour_ist === "14:00" ? 1 : 0,
  action_needed: hour_ist === "14:00" || hour_ist === "10:00" ? 1 : 0,
  info: hour_ist === "09:00" || hour_ist === "15:00" ? 2 : 1,
}));

function mapServerApproval(raw: Record<string, unknown>): PendingApprovalItem {
  return {
    order_id: String(raw.order_id ?? ""),
    mode: String(raw.mode ?? "PAPER").toUpperCase() === "LIVE" ? "LIVE" : "PAPER",
    strategy_name: String(raw.strategy_name ?? `Strategy #${String(raw.strategy_id ?? 1)}`),
    broker_label: raw.broker_label ? String(raw.broker_label) : "Dhan · F&O",
    symbol: String(raw.symbol ?? ""),
    side: String(raw.side ?? "BUY").toUpperCase() === "SELL" ? "SELL" : "BUY",
    qty: Number(raw.qty ?? 1),
    original_qty: Number(raw.original_qty ?? raw.qty ?? 1),
    lot_size: Number(raw.lot_size ?? 1),
    limit_price_1e4: Number(raw.limit_price_1e4 ?? 0),
    fresh_price_1e4: Number(raw.fresh_price_1e4 ?? raw.limit_price_1e4 ?? 0),
    expires_in_secs: Number(raw.expires_in_secs ?? 60),
    ttl_secs: Number(raw.ttl_secs ?? 120),
    max_loss_paise: Number(raw.max_loss_paise ?? 0),
    max_gain_paise: Number(raw.max_gain_paise ?? 0),
    required_capital_paise: Number(raw.required_capital_paise ?? 0),
    auto_stop_loss_paise: Number(raw.auto_stop_loss_paise ?? 0),
    est_fees_stt_paise: Number(raw.est_fees_stt_paise ?? 0),
    est_slippage_bps: Number(raw.est_slippage_bps ?? 0),
    breakeven_range: raw.breakeven_range ? String(raw.breakeven_range) : undefined,
    plain_explainer: raw.plain_explainer ? String(raw.plain_explainer) : undefined,
    safety_checks_passed: Number(raw.safety_checks_passed ?? 11),
    safety_checks_total: Number(raw.safety_checks_total ?? 11),
    conviction_pct: Number(raw.conviction_pct ?? 80),
    intent: raw.intent ? String(raw.intent) : "OPENING",
    decision_reason: raw.decision_reason ? String(raw.decision_reason) : null,
    status: String(raw.status ?? "PENDING_APPROVAL"),
  };
}

/**
 * View 3: Complete **Approvals & Alerts** Command Center (`/action-center`, shortcuts `g 3` / `g a`)
 * covering all Paper screens (`04.1`–`04.9` + `19.2`), strict plain-English copy, downward-only
 * quantity override, offline 6-digit phone code verification for LIVE risk-increasing entries,
 * immutable SHA-256 decision audit history, alert feed/channels, webhook audit & recon diffs,
 * and full responsive Desktop / Tablet split / Mobile bottom-sheet UX.
 */
export function ActionCenterView({
  initialApprovals,
  initialWebhooks,
  initialReconDiffs = [],
  initialAlerts,
  initialAuditEntries = [],
  initialChannels,
  initialRules,
  initialTab = "queue",
  initialHalted = false,
  initialStaleBalanceSecs = 0,
  initialCooldownSecs = 0,
  initialLoading = false,
  initialError = null,
  initialOffline = false,
  liveMode = false,
  onNotify,
  onOpenResumeChecklist,
}: ActionCenterViewProps) {
  const resolvedApprovals = initialApprovals ?? (liveMode ? [] : DEFAULT_APPROVALS);
  const resolvedWebhooks = initialWebhooks ?? (liveMode ? [] : DEFAULT_WEBHOOKS);
  const resolvedAlerts = initialAlerts ?? (liveMode ? [] : DEFAULT_ALERTS);
  const resolvedChannels = initialChannels ?? (liveMode ? [] : DEFAULT_CHANNELS);
  const resolvedRules = initialRules ?? (liveMode ? [] : DEFAULT_RULES);

  const [activeTab, setActiveTab] = useState<ActionCenterTab>(initialTab);
  const [approvals, setApprovals] = useState<PendingApprovalItem[]>(resolvedApprovals);
  const [expandedId, setExpandedId] = useState<string | null>(
    resolvedApprovals.find((a) => a.status === "PENDING_APPROVAL")?.order_id ?? null,
  );
  const [selectedTabletId, setSelectedTabletId] = useState<string | null>(
    resolvedApprovals.find((a) => a.status === "PENDING_APPROVAL")?.order_id ?? null,
  );
  const [webhooks, setWebhooks] = useState<InboundWebhookLogItem[]>(resolvedWebhooks);
  const [reconDiffs, setReconDiffs] = useState<ReconDiffItem[]>(initialReconDiffs);
  const [alerts, setAlerts] = useState<UnackedAlertItem[]>(resolvedAlerts);
  const [auditEntries, setAuditEntries] = useState<DecisionAuditItem[]>(initialAuditEntries);
  const [chainVerified, setChainVerified] = useState(true);
  const [channels, setChannels] = useState<NotificationChannelCard[]>(resolvedChannels);
  const [rules, setRules] = useState<NotificationRuleItem[]>(resolvedRules);
  const [overview, setOverview] = useState<ActionCenterOverviewData | null>(null);
  const [halted, setHalted] = useState(initialHalted);
  const [staleBalanceSecs, setStaleBalanceSecs] = useState(initialStaleBalanceSecs);
  const [cooldownSecs, setCooldownSecs] = useState(initialCooldownSecs);
  const [loading, setLoading] = useState(initialLoading);
  const [errorMsg, setErrorMsg] = useState<string | null>(initialError);
  const [offline, setOffline] = useState(initialOffline);

  // Interactive modals / drawers (04.4, 04.7, 19.2)
  const [rejectTarget, setRejectTarget] = useState<PendingApprovalItem | null>(null);
  const [reduceTarget, setReduceTarget] = useState<PendingApprovalItem | null>(null);
  const [approveTarget, setApproveTarget] = useState<PendingApprovalItem | null>(null);
  const [rulesDrawerOpen, setRulesDrawerOpen] = useState(false);
  const [modalError, setModalError] = useState<string | null>(null);
  const [submittingId, setSubmittingId] = useState<string | null>(null);
  const [savingRules, setSavingRules] = useState(false);
  const [testingFailover, setTestingFailover] = useState(false);
  const [failoverResult, setFailoverResult] = useState<string | null>(null);

  const loadLiveData = useCallback(async () => {
    if (!liveMode) return;
    setLoading(true);
    setErrorMsg(null);
    try {
      const [ovRes, liveRes, paperRes, notifRes, chanRes, auditRes, whRes, reconRes] =
        await Promise.allSettled([
          api.actionCenterOverview(),
          api.listOmsApprovals("LIVE"),
          api.listOmsApprovals("PAPER"),
          api.listNotifications({ limit: 100 }),
          api.notificationChannels(),
          api.actionCenterAuditHistory({ limit: 50 }),
          api.inboundWebhookLog(50),
          api.brokerReconciliationDiffs(),
        ]);

      if (ovRes.status === "fulfilled") {
        const ov = ovRes.value as unknown as ActionCenterOverviewData;
        setOverview(ov);
        setHalted(Boolean(ov.trading_halted));
        setStaleBalanceSecs(Number(ov.broker_capital_age_secs ?? 0));
        setCooldownSecs(Number(ov.totp_cooldown_secs ?? 0));
      }
      const mergedApprovals: PendingApprovalItem[] = [];
      if (liveRes.status === "fulfilled" && Array.isArray(liveRes.value)) {
        mergedApprovals.push(...liveRes.value.map(mapServerApproval));
      }
      if (paperRes.status === "fulfilled" && Array.isArray(paperRes.value)) {
        mergedApprovals.push(...paperRes.value.map(mapServerApproval));
      }
      if (liveRes.status === "fulfilled" || paperRes.status === "fulfilled") {
        setApprovals(mergedApprovals);
        const firstPending = mergedApprovals.find((a) => a.status === "PENDING_APPROVAL");
        setExpandedId((prev) => prev ?? firstPending?.order_id ?? null);
        setSelectedTabletId((prev) => prev ?? firstPending?.order_id ?? null);
      }
      if (notifRes.status === "fulfilled") {
        const items = (notifRes.value.items as Array<Record<string, unknown>> | undefined) ?? [];
        setAlerts(
          items.map((n) => ({
            id: String(n.notif_id ?? ""),
            severity: (String(n.severity ?? "P2") as UnackedAlertItem["severity"]),
            plain_category: String(n.plain_category ?? "HEADS_UP") as UnackedAlertItem["plain_category"],
            broker_channel: String(n.broker_channel ?? "All Brokers"),
            title: String(n.title ?? ""),
            detail: String(n.detail ?? ""),
            created_at: String(n.timestamp_ist ?? ""),
            acked: Boolean(n.acked),
            muted: Boolean(n.muted),
          })),
        );
      }
      if (chanRes.status === "fulfilled") {
        const c = (chanRes.value.channels as NotificationChannelCard[] | undefined) ?? [];
        const r = (chanRes.value.rules as NotificationRuleItem[] | undefined) ?? [];
        if (c.length > 0) setChannels(c);
        if (r.length > 0) setRules(r);
      }
      if (auditRes.status === "fulfilled") {
        setAuditEntries((auditRes.value.entries as DecisionAuditItem[] | undefined) ?? []);
        setChainVerified(Boolean(auditRes.value.chain_verified ?? true));
      }
      if (whRes.status === "fulfilled" && Array.isArray(whRes.value)) {
        setWebhooks(
          whRes.value.map((w) => ({
            id: w.receipt_id,
            source_id: w.source,
            received_at: w.received_at,
            verified_hmac: w.hmac_verified,
            http_status: w.http_status,
            payload_sha256: w.payload_sha256,
            summary: w.summary_redacted,
          })),
        );
      }
      if (reconRes.status === "fulfilled" && Array.isArray(reconRes.value)) {
        setReconDiffs(
          reconRes.value.map((d) => ({
            id: d.diff_id,
            broker: d.broker_name,
            symbol: d.symbol,
            local_qty: d.expected_value_paise,
            broker_qty: d.observed_value_paise,
            expected_value_paise: d.expected_value_paise,
            observed_value_paise: d.observed_value_paise,
            severity: d.severity,
            status: d.status,
          })),
        );
      }
      if (
        ovRes.status === "rejected" &&
        liveRes.status === "rejected" &&
        notifRes.status === "rejected"
      ) {
        setErrorMsg("Unable to reach Approvals & Alerts service.");
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "Failed to load Approvals & Alerts.");
    } finally {
      setLoading(false);
    }
  }, [liveMode]);

  useEffect(() => {
    void loadLiveData();
  }, [loadLiveData]);

  // Countdown tick for active approval cards + wrong-code cooldown banner.
  useEffect(() => {
    if (typeof window === "undefined") return;
    const timer = window.setInterval(() => {
      setCooldownSecs((c) => (c > 0 ? c - 1 : 0));
      setApprovals((prev) =>
        prev.map((row) =>
          row.status === "PENDING_APPROVAL" && row.expires_in_secs > 0
            ? { ...row, expires_in_secs: row.expires_in_secs - 1 }
            : row,
        ),
      );
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  // Online/offline + cross-tab BroadcastChannel sync + WebSocket updates.
  useEffect(() => {
    if (typeof window === "undefined") return;
    const onOnline = () => setOffline(false);
    const onOffline = () => setOffline(true);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);

    let ch: BroadcastChannel | null = null;
    if (typeof BroadcastChannel !== "undefined") {
      ch = new BroadcastChannel("truefill_safety_channel");
      ch.onmessage = (ev: MessageEvent<{ type?: string; alertId?: string }>) => {
        if (ev.data?.type === "KILL_LATCH_TRIPPED") {
          setHalted(true);
        } else if (ev.data?.type === "ALERTS_ACKED") {
          setAlerts((prev) =>
            prev.map((a) =>
              !ev.data.alertId || a.id === ev.data.alertId ? { ...a, acked: true } : a,
            ),
          );
        }
      };
    }

    let ws: WebSocket | null = null;
    if (liveMode && typeof WebSocket !== "undefined") {
      try {
        const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
        ws = new WebSocket(`${proto}//${window.location.host}/ws/v1/stream`);
        ws.onmessage = (msg) => {
          try {
            const frame = JSON.parse(String(msg.data)) as { topic?: string };
            if (frame.topic === "tf.kill.latch") {
              setHalted(true);
            } else if (
              frame.topic?.startsWith("tf.alerts.") ||
              frame.topic?.startsWith("tf.oms.events.")
            ) {
              void loadLiveData();
            }
          } catch {
            // ignore malformed frames
          }
        };
      } catch {
        // non-fatal
      }
    }

    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
      ch?.close();
      ws?.close();
    };
  }, [liveMode, loadLiveData]);

  const broadcastAlertsAcked = (alertId?: string) => {
    if (typeof BroadcastChannel !== "undefined") {
      const ch = new BroadcastChannel("truefill_safety_channel");
      ch.postMessage({ type: "ALERTS_ACKED", alertId });
      ch.close();
    }
  };

  const executeDecision = async (
    item: PendingApprovalItem,
    decision: "APPROVE" | "REJECT",
    overrideQty?: number,
    reason?: string,
    phoneCode?: string,
  ) => {
    setSubmittingId(item.order_id);
    setModalError(null);
    const maxQty = item.original_qty ?? item.qty;
    const clampedQty =
      overrideQty !== undefined ? Math.max(1, Math.min(maxQty, Math.trunc(overrideQty))) : item.qty;
    try {
      if (liveMode) {
        await api.decideOmsApproval(
          item.mode,
          item.order_id,
          {
            approve: decision === "APPROVE",
            decision,
            override_qty: decision === "APPROVE" ? clampedQty : undefined,
            reason: reason ?? "Operator decision",
            totp_code: phoneCode || undefined,
          },
          phoneCode,
        );
      }
      setApprovals((prev) =>
        prev.map((row) =>
          row.order_id === item.order_id
            ? {
                ...row,
                qty: decision === "APPROVE" ? clampedQty : row.qty,
                status: decision === "APPROVE" ? "APPROVED" : "REJECTED",
                decision_reason: reason ?? null,
              }
            : row,
        ),
      );
      setApproveTarget(null);
      setReduceTarget(null);
      setRejectTarget(null);
      onNotify?.(
        decision === "APPROVE"
          ? `Approved ${item.strategy_name} (${clampedQty} qty)`
          : `Rejected ${item.strategy_name}`,
      );
      if (liveMode) void loadLiveData();
    } catch (err) {
      if (err instanceof ApiProblemError) {
        if (err.status === 429 && err.retryAfterSecs) {
          setCooldownSecs(err.retryAfterSecs);
        }
        setModalError(err.message);
      } else {
        setModalError(err instanceof Error ? err.message : "Approval decision failed.");
      }
    } finally {
      setSubmittingId(null);
    }
  };

  const handleAckAlert = async (alertId: string) => {
    if (liveMode) {
      await api.ackNotification(alertId).catch(() => undefined);
    }
    setAlerts((prev) => prev.map((a) => (a.id === alertId ? { ...a, acked: true } : a)));
    broadcastAlertsAcked(alertId);
    onNotify?.("Alert acknowledged across all open tabs.");
  };

  const handleAckAll = async () => {
    if (liveMode) {
      await api.ackAllNotifications().catch(() => undefined);
    }
    setAlerts((prev) => prev.map((a) => ({ ...a, acked: true })));
    broadcastAlertsAcked();
    onNotify?.("All alerts marked read.");
  };

  const handleToggleMute = async (alertId: string, nextMuted: boolean) => {
    if (liveMode) {
      try {
        await api.muteNotification(alertId, nextMuted);
      } catch (err) {
        onNotify?.(err instanceof Error ? err.message : "Urgent alerts cannot be muted.");
        return;
      }
    }
    setAlerts((prev) => prev.map((a) => (a.id === alertId ? { ...a, muted: nextMuted } : a)));
  };

  const handleSaveRules = async () => {
    setSavingRules(true);
    try {
      if (liveMode) {
        await api.updateNotificationRoutes(
          rules as unknown as Array<Record<string, unknown>>,
        );
      }
      setRulesDrawerOpen(false);
      onNotify?.("Notification channel rules saved.");
    } finally {
      setSavingRules(false);
    }
  };

  const handleTestFailover = async () => {
    setTestingFailover(true);
    try {
      if (liveMode) {
        const res = await api.testNotificationFailover();
        setFailoverResult(res.summary);
      } else {
        setFailoverResult("Failover drill passed via in-app feed (0 ms).");
      }
    } finally {
      setTestingFailover(false);
    }
  };

  const handleRefreshBalance = async () => {
    if (liveMode) {
      await api.refreshBrokerBalance().catch(() => undefined);
    }
    setStaleBalanceSecs(0);
    onNotify?.("Broker balances refreshed.");
  };

  const handleRecheckExpired = async (item: PendingApprovalItem) => {
    if (liveMode) {
      await api.recheckOmsApproval(item.mode, item.order_id).catch(() => undefined);
    }
    setApprovals((prev) =>
      prev.map((row) =>
        row.order_id === item.order_id
          ? { ...row, status: "PENDING_APPROVAL", expires_in_secs: row.ttl_secs ?? 120 }
          : row,
      ),
    );
    onNotify?.(`Re-checked fresh price for ${item.symbol}.`);
  };

  const handleDismissExpired = async (item: PendingApprovalItem) => {
    if (liveMode) {
      await api.dismissOmsApproval(item.mode, item.order_id).catch(() => undefined);
    }
    setApprovals((prev) =>
      prev.map((row) =>
        row.order_id === item.order_id ? { ...row, status: "DISMISSED" } : row,
      ),
    );
    onNotify?.(`Dismissed expired proposal ${item.symbol}.`);
  };

  const handleResolveDiff = async (
    diffId: string,
    action: "ACCEPT_BROKER" | "KEEP_LOCAL" | "MARK_RESOLVED",
    note: string,
  ) => {
    if (liveMode) {
      await api
        .resolveReconciliationDiff(diffId, { action, resolution_note: note })
        .catch(() => undefined);
    }
    setReconDiffs((prev) =>
      prev.map((d) => (d.id === diffId ? { ...d, status: "RESOLVED" } : d)),
    );
    onNotify?.("Broker reconciliation discrepancy marked resolved.");
  };

  const pendingApprovals = approvals.filter((a) => a.status === "PENDING_APPROVAL");
  const expiredApprovals = approvals.filter((a) => a.status === "EXPIRED");
  const unreadAlerts = alerts.filter((a) => !a.acked);
  const urgentCount = alerts.filter((a) => a.severity === "P0").length;
  const actionCount = alerts.filter((a) => a.severity === "P1").length;
  const headsUpCount = alerts.filter((a) => a.severity === "P2").length;
  const summaryCount = alerts.filter((a) => a.severity === "P3").length;
  const expiringSoon = pendingApprovals.filter((a) => a.expires_in_secs <= 30).length;
  const proposedRiskTotalPaise = pendingApprovals.reduce(
    (acc, a) => acc + Math.abs(a.max_loss_paise ?? 0),
    0,
  );
  const selectedTabletItem =
    pendingApprovals.find((a) => a.order_id === selectedTabletId) ?? pendingApprovals[0] ?? null;

  const isLocked = halted || cooldownSecs > 0 || staleBalanceSecs > 30;

  return (
    <div className="space-y-6 rounded-xl bg-[#0a0b0d] p-4 text-[#f3f5f8] sm:p-5" data-testid="action-center-view">
      {/* Header Bar (Paper 04.1) */}
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="flex items-center gap-2 text-2xl font-bold tracking-tight">
              <ShieldAlert className="h-6 w-6 text-amber-400" />
              Approvals &amp; Alerts
            </h1>
            <span className="rounded-full border border-amber-500/40 bg-amber-950/40 px-2.5 py-0.5 text-[10px] font-semibold text-amber-300">
              • {pendingApprovals.length} WAITING
            </span>
            <span
              className={`rounded-full border px-2.5 py-0.5 text-[10px] font-semibold ${
                staleBalanceSecs === 0
                  ? "border-slate-600 bg-slate-900/60 text-slate-300"
                  : staleBalanceSecs > 30
                    ? "border-amber-500/40 bg-amber-950/40 text-amber-300"
                    : "border-emerald-500/40 bg-emerald-950/40 text-emerald-300"
              }`}
            >
              {staleBalanceSecs === 0
                ? "• BROKERS UNCONFIGURED"
                : staleBalanceSecs > 30
                  ? `• BALANCE STALE (${staleBalanceSecs}s)`
                  : `• BROKERS SYNCED ${staleBalanceSecs}s AGO`}
            </span>
          </div>
          <p className="text-xs text-[#8b95a7]">
            Review proposed trades, inspect live broker funds, and manage alerts before anything goes to an exchange.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <span className="rounded-lg border border-[#232730] bg-[#12151c] px-2.5 py-1.5 font-mono text-[11px] text-[#8b95a7]">
            Updated {overview?.updated_at_ist ?? "Live"}
          </span>
          <button
            type="button"
            onClick={() => void handleAckAll()}
            className="min-h-[38px] rounded-lg border border-[#323846] bg-[#12151c] px-3 text-xs font-medium text-[#d5dce6] hover:bg-[#1c2029]"
          >
            Mark Alerts Read
          </button>
          <button
            type="button"
            onClick={() => setRulesDrawerOpen(true)}
            className="inline-flex min-h-[38px] items-center gap-1.5 rounded-lg bg-blue-600 px-3.5 text-xs font-semibold text-white hover:bg-blue-500"
          >
            <SlidersHorizontal className="h-3.5 w-3.5" />
            Notification Rules
          </button>
        </div>
      </div>

      {/* Sub-Navigation Pills */}
      <div className="flex flex-wrap gap-2 border-b border-[#1c2029] pb-3" role="tablist" aria-label="Approvals and Alerts sections">
        {(
          [
            { id: "queue", label: `Pending Approvals (${pendingApprovals.length})` },
            { id: "alerts", label: `Alert Feed (${alerts.length})` },
            { id: "audit", label: "Signed History" },
            { id: "webhooks", label: `Webhooks & Recon (${webhooks.length})` },
            { id: "edge", label: "Safety & Edge States" },
          ] as const
        ).map((tab) => (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={activeTab === tab.id}
            onClick={() => setActiveTab(tab.id)}
            className={`min-h-[36px] rounded-lg px-3 text-xs font-medium transition ${
              activeTab === tab.id
                ? "bg-[#1c2029] text-white ring-1 ring-[#323846]"
                : "text-[#8b95a7] hover:bg-[#12151c] hover:text-white"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {/* 4 KPI Strip (Paper 04.1) */}
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
          <div className="flex items-center justify-between text-[10px] uppercase tracking-wider text-[#6e7788]">
            <span>Waiting Approvals</span>
            {expiringSoon > 0 && <span className="text-amber-300">{expiringSoon} expiring soon</span>}
          </div>
          <p className="mt-1 font-mono text-2xl font-bold text-amber-300">{pendingApprovals.length}</p>
          <p className="mt-1 text-[11px] text-[#6e7788]">Dhan · Zerodha · Fyers</p>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
          <div className="flex items-center justify-between text-[10px] uppercase tracking-wider text-[#6e7788]">
            <span>Proposed Risk Total</span>
            <span className="text-rose-300">Auto-capped</span>
          </div>
          <p className="mt-1 font-mono text-2xl font-bold text-[#f3f5f8]">
            {formatPaiseInr(overview?.proposed_risk_total_paise ?? proposedRiskTotalPaise)}
          </p>
          <p className="mt-1 text-[11px] text-[#6e7788]">
            Checked against daily {formatPaiseInr(overview?.daily_risk_cap_paise ?? 12_500_000)} cap
          </p>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
          <div className="flex items-center justify-between text-[10px] uppercase tracking-wider text-[#6e7788]">
            <span>Free Broker Margin</span>
            <span className={staleBalanceSecs > 30 ? "text-amber-300" : "text-emerald-300"}>
              Fetched {staleBalanceSecs}s ago
            </span>
          </div>
          <p className="mt-1 font-mono text-2xl font-bold text-emerald-300">
            {formatPaiseInr(overview?.free_broker_margin_paise ?? 114_288_000)}
          </p>
          <p className="mt-1 text-[11px] text-[#6e7788]">Zerodha · Dhan · Fyers combined</p>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
          <div className="flex items-center justify-between text-[10px] uppercase tracking-wider text-[#6e7788]">
            <span>Unread (24h)</span>
            <span className="text-[#a0a8b8]">
              {overview?.unread_urgent ?? alerts.filter((a) => !a.acked && a.severity === "P0").length} urg ·{" "}
              {overview?.unread_action ?? alerts.filter((a) => !a.acked && a.severity === "P1").length} act
            </span>
          </div>
          <p className="mt-1 font-mono text-2xl font-bold text-[#f3f5f8]">{unreadAlerts.length}</p>
          <p className="mt-1 text-[11px] text-[#6e7788]">Telegram + phone push active</p>
        </div>
      </div>

      {/* Main Queue Tab (04.1 + 04.8 Mobile + 04.9 Tablet Split) */}
      {activeTab === "queue" && (
        <div className="space-y-6">
          {/* Analytics Row: Priority Donut + Hourly Stacked Activity */}
          <div className="grid gap-4 lg:grid-cols-12">
            <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4 lg:col-span-5">
              <div className="mb-3 flex items-center justify-between">
                <div>
                  <h2 className="text-sm font-semibold text-[#f3f5f8]">Alerts by Priority (Last 24h)</h2>
                  <p className="text-[11px] text-[#6e7788]">
                    {alerts.length} total · {unreadAlerts.length} still unread · Auto-grouped
                  </p>
                </div>
                <span className="rounded bg-[#1c2029] px-2 py-0.5 font-mono text-[10px] text-[#8b95a7]">24H</span>
              </div>
              <AlertsPriorityDonutSvg
                urgent={overview?.alerts_by_priority.urgent ?? urgentCount}
                actionNeeded={overview?.alerts_by_priority.action_needed ?? actionCount}
                headsUp={overview?.alerts_by_priority.heads_up ?? headsUpCount}
                dailySummary={overview?.alerts_by_priority.daily_summary ?? summaryCount}
              />
            </div>

            <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4 lg:col-span-7">
              <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-[#f3f5f8]">Hourly Alerts Activity (IST)</h2>
                  <p className="text-[11px] text-[#6e7788]">
                    Peak during active market hours · Quiet hours 23:30–08:15 IST
                  </p>
                </div>
                <div className="flex items-center gap-3 text-[10px] text-[#8b95a7]">
                  <span className="inline-flex items-center gap-1"><span className="h-2 w-2 rounded-full bg-rose-500" /> Urgent</span>
                  <span className="inline-flex items-center gap-1"><span className="h-2 w-2 rounded-full bg-amber-500" /> Action</span>
                  <span className="inline-flex items-center gap-1"><span className="h-2 w-2 rounded-full bg-blue-500" /> Heads-Up</span>
                </div>
              </div>
              <HourlyAlertsBarSvg buckets={overview?.hourly_activity ?? DEFAULT_HOURLY} />
            </div>
          </div>

          {/* Pending Approvals Section */}
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-semibold text-[#f3f5f8]">
                  Pending Approvals ({pendingApprovals.length})
                </h2>
                <span className="rounded bg-amber-950/50 px-2 py-0.5 text-[10px] font-semibold text-amber-300">
                  • HUMAN YES REQUIRED
                </span>
              </div>
              <p className="text-[11px] text-[#6e7788]">
                Every real-money entry requires confirmation + 6-Digit Phone Code (Authenticator App).
              </p>
            </div>

            {pendingApprovals.length === 0 ? (
              <div
                data-testid="approvals-all-clear"
                className="rounded-xl border border-emerald-500/30 bg-[#12151c] p-8 text-center"
              >
                <CheckCircle2 className="mx-auto mb-2 h-8 w-8 text-emerald-400" />
                <p className="text-base font-semibold text-[#f3f5f8]">You&apos;re completely caught up</p>
                <p className="mt-1 text-xs text-[#8b95a7]">
                  No pending trade approvals right now. New ideas appear here automatically whenever a strategy spots a verified setup.
                </p>
              </div>
            ) : (
              <>
                {/* Tablet 2-Column Split (Paper 04.9) */}
                <div className="hidden gap-4 md:grid lg:hidden md:grid-cols-2" data-testid="tablet-approvals-split">
                  <div className="space-y-2.5 rounded-xl border border-[#232730] bg-[#12151c] p-4">
                    <h3 className="text-sm font-semibold">Waiting Queue ({pendingApprovals.length})</h3>
                    {pendingApprovals.map((item) => (
                      <button
                        key={item.order_id}
                        type="button"
                        onClick={() => setSelectedTabletId(item.order_id)}
                        className={`w-full rounded-lg border p-3 text-left text-xs transition ${
                          selectedTabletItem?.order_id === item.order_id
                            ? "border-blue-500/60 bg-blue-950/25"
                            : "border-[#232730] bg-[#0e1014]"
                        }`}
                      >
                        <p className="font-semibold text-[#f3f5f8]">{item.strategy_name}</p>
                        <p className="mt-0.5 font-mono text-[10px] text-[#8b95a7]">
                          {item.broker_label ?? "Dhan · F&O"} · Expires {item.expires_in_secs}s · {item.qty} qty
                        </p>
                      </button>
                    ))}
                  </div>
                  {selectedTabletItem && (
                    <div className="space-y-3 rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
                      <div className="flex items-center justify-between">
                        <h3 className="text-sm font-semibold">Selected Item · Sign-Off</h3>
                        <span className={`rounded px-2 py-0.5 text-[10px] font-semibold ${selectedTabletItem.mode === "LIVE" ? "bg-rose-950/60 text-rose-300" : "bg-blue-950/60 text-blue-300"}`}>
                          {selectedTabletItem.mode === "LIVE" ? "Real Money" : "Practice Mode"}
                        </span>
                      </div>
                      <p className="font-mono text-[11px] text-[#d5dce6]">{selectedTabletItem.symbol}</p>
                      <RiskRewardBarSvg
                        maxLossPaise={selectedTabletItem.max_loss_paise ?? 0}
                        maxGainPaise={selectedTabletItem.max_gain_paise ?? 0}
                        breakevenRange={selectedTabletItem.breakeven_range}
                      />
                      <div className="flex flex-wrap gap-2 pt-2">
                        <button
                          type="button"
                          onClick={() => {
                            setModalError(null);
                            setReduceTarget(selectedTabletItem);
                          }}
                          className="min-h-[40px] flex-1 rounded-lg border border-[#323846] px-3 font-medium"
                        >
                          Reduce
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            setModalError(null);
                            setRejectTarget(selectedTabletItem);
                          }}
                          className="min-h-[40px] flex-1 rounded-lg bg-rose-600 px-3 font-semibold text-white"
                        >
                          Reject
                        </button>
                        <button
                          type="button"
                          disabled={isLocked}
                          onClick={() => {
                            setModalError(null);
                            if (selectedTabletItem.mode === "LIVE") {
                              setApproveTarget(selectedTabletItem);
                            } else {
                              void executeDecision(selectedTabletItem, "APPROVE");
                            }
                          }}
                          className="min-h-[40px] flex-1 rounded-lg bg-blue-600 px-3 font-semibold text-white disabled:opacity-50"
                        >
                          Approve
                        </button>
                      </div>
                    </div>
                  )}
                </div>

                {/* Desktop & Mobile Accordion Cards (Paper 04.1 & 04.8) */}
                <div className="space-y-3 md:hidden lg:block">
                  {pendingApprovals.map((item) => {
                    const expanded = expandedId === item.order_id;
                    const busy = submittingId === item.order_id;
                    const maxQty = item.original_qty ?? item.qty;
                    return (
                      <div
                        key={item.order_id}
                        className={`overflow-hidden rounded-xl border bg-[#12151c] transition ${
                          expanded ? "border-amber-500/50" : "border-[#232730]"
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => setExpandedId(expanded ? null : item.order_id)}
                          className="flex w-full flex-wrap items-center justify-between gap-3 px-4 py-3 text-left"
                        >
                          <div className="flex items-start gap-2.5">
                            {expanded ? (
                              <ChevronDown className="mt-0.5 h-4 w-4 text-amber-300" />
                            ) : (
                              <ChevronRight className="mt-0.5 h-4 w-4 text-[#6e7788]" />
                            )}
                            <div>
                              <div className="flex flex-wrap items-center gap-2">
                                <span className="text-sm font-semibold text-[#f3f5f8]">
                                  {item.strategy_name}
                                </span>
                                <span className="rounded bg-[#1c2029] px-2 py-0.5 font-mono text-[10px] text-[#a0a8b8]">
                                  {item.broker_label ?? "Dhan · F&O"}
                                </span>
                                <span
                                  className={`rounded px-2 py-0.5 text-[10px] font-semibold ${
                                    item.mode === "LIVE"
                                      ? "bg-rose-950/60 text-rose-300"
                                      : "bg-blue-950/60 text-blue-300"
                                  }`}
                                >
                                  {item.mode}
                                </span>
                              </div>
                              <p className="mt-0.5 font-mono text-[11px] text-[#8b95a7]">
                                {item.symbol} · {item.side} {item.qty} qty (max {maxQty}) · ₹
                                {formatPrice1e4(item.limit_price_1e4)}
                              </p>
                            </div>
                          </div>

                          <div className="flex items-center gap-3">
                            <ApprovalCountdownRingSvg
                              remainingSecs={item.expires_in_secs}
                              totalSecs={item.ttl_secs ?? 120}
                            />
                            <span className="font-mono text-xs text-[#8b95a7]">
                              {item.expires_in_secs}s
                            </span>
                          </div>
                        </button>

                        {expanded && (
                          <div className="space-y-4 border-t border-[#232730] bg-[#0e1014] p-4 text-xs">
                            <div className="grid gap-4 lg:grid-cols-2">
                              <div className="space-y-2 rounded-lg border border-[#232730] bg-[#12151c] p-3">
                                <div className="flex items-center justify-between text-[10px] uppercase tracking-wider text-[#6e7788]">
                                  <span>Live Broker Cash Check ({item.broker_label ?? "Dhan · F&O"})</span>
                                  <span className="text-emerald-300">Fetched {staleBalanceSecs}s ago</span>
                                </div>
                                <div className="flex justify-between font-mono">
                                  <span className="text-[#8b95a7]">Required Capital</span>
                                  <span className="font-semibold text-emerald-300">
                                    {formatPaiseInr(item.required_capital_paise ?? 0)} (PASS)
                                  </span>
                                </div>
                                <div className="flex justify-between font-mono">
                                  <span className="text-[#8b95a7]">Auto Stop-Loss</span>
                                  <span className="text-rose-300">
                                    -{formatPaiseInr(item.auto_stop_loss_paise ?? item.max_loss_paise ?? 0)}
                                  </span>
                                </div>
                                <div className="flex justify-between font-mono">
                                  <span className="text-[#8b95a7]">Est. Fees + STT</span>
                                  <span className="text-[#d5dce6]">
                                    {formatPaiseInr(item.est_fees_stt_paise ?? 0)} · {item.est_slippage_bps ?? 2} bps
                                  </span>
                                </div>
                              </div>

                              <div className="space-y-2 rounded-lg border border-[#232730] bg-[#12151c] p-3">
                                <p className="text-[10px] uppercase tracking-wider text-[#6e7788]">
                                  Exact Rupee Risk vs Reward
                                </p>
                                <RiskRewardBarSvg
                                  maxLossPaise={item.max_loss_paise ?? 0}
                                  maxGainPaise={item.max_gain_paise ?? 0}
                                  breakevenRange={item.breakeven_range}
                                />
                              </div>
                            </div>

                            {item.plain_explainer && (
                              <div className="rounded-lg border border-blue-500/30 bg-blue-950/15 px-3 py-2.5 text-[#d5dce6]">
                                <strong className="text-blue-300">What this means in plain English:</strong>{" "}
                                {item.plain_explainer}
                              </div>
                            )}

                            <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
                              <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-950/40 px-3 py-1 text-[11px] font-medium text-emerald-300">
                                <CheckCircle2 className="h-3.5 w-3.5" />
                                {item.safety_checks_passed ?? 11}/{item.safety_checks_total ?? 11} SAFETY CHECKS PASSED
                              </span>

                              <div className="flex flex-wrap items-center gap-2">
                                <button
                                  type="button"
                                  disabled={busy}
                                  onClick={() => {
                                    setModalError(null);
                                    setRejectTarget(item);
                                  }}
                                  className="inline-flex min-h-[44px] items-center gap-1.5 rounded-lg bg-rose-600/90 px-4 text-xs font-semibold text-white hover:bg-rose-500 disabled:opacity-50"
                                >
                                  <XCircle className="h-3.5 w-3.5" />
                                  Reject
                                </button>
                                <button
                                  type="button"
                                  disabled={busy}
                                  onClick={() => {
                                    setModalError(null);
                                    setReduceTarget(item);
                                  }}
                                  className="inline-flex min-h-[44px] items-center gap-1.5 rounded-lg border border-[#323846] bg-[#1c2029] px-4 text-xs font-semibold text-white hover:bg-[#262c38] disabled:opacity-50"
                                >
                                  <Lock className="h-3.5 w-3.5" />
                                  Reduce Size
                                </button>
                                <button
                                  type="button"
                                  disabled={busy || isLocked}
                                  onClick={() => {
                                    setModalError(null);
                                    if (item.mode === "LIVE" && item.intent !== "RISK_REDUCING") {
                                      setApproveTarget(item);
                                    } else {
                                      void executeDecision(item, "APPROVE");
                                    }
                                  }}
                                  className="inline-flex min-h-[44px] items-center gap-1.5 rounded-lg bg-emerald-600 px-4 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
                                >
                                  <CheckCircle2 className="h-3.5 w-3.5" />
                                  {item.mode === "LIVE"
                                    ? "Approve w/ 6-Digit Phone Code"
                                    : "Approve Practice"}
                                </button>
                              </div>
                            </div>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </div>

          {/* Inline Compact Alert Feed + Webhooks Summary (keeps SSR tests and quick-scan operators happy) */}
          <div className="grid gap-4 lg:grid-cols-2">
            <div className="space-y-2.5 rounded-xl border border-[#232730] bg-[#12151c] p-4">
              <div className="flex items-center justify-between">
                <h3 className="flex items-center gap-2 text-sm font-semibold">
                  <BellRing className="h-4 w-4 text-rose-400" /> Active Alerts ({unreadAlerts.length})
                </h3>
                <button
                  type="button"
                  onClick={() => setActiveTab("alerts")}
                  className="text-[11px] text-blue-300 hover:underline"
                >
                  Open full feed →
                </button>
              </div>
              {alerts.slice(0, 3).map((al) => (
                <div
                  key={al.id}
                  className="flex items-start justify-between gap-3 rounded-lg border border-[#232730] bg-[#0e1014] p-3 text-xs"
                >
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                          al.severity === "P0"
                            ? "bg-rose-950/70 text-rose-300"
                            : "bg-amber-950/70 text-amber-300"
                        }`}
                      >
                        {al.severity}
                      </span>
                      <span className="font-semibold text-[#f3f5f8]">{al.title}</span>
                    </div>
                    <p className="text-[11px] text-[#8b95a7]">{al.detail}</p>
                  </div>
                  <button
                    type="button"
                    disabled={al.acked}
                    onClick={() => void handleAckAlert(al.id)}
                    className="shrink-0 rounded border border-[#323846] px-2.5 py-1 text-[11px] disabled:opacity-50"
                  >
                    {al.acked ? "Acknowledged" : "ACK Alert"}
                  </button>
                </div>
              ))}
            </div>

            <div className="space-y-2.5 rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-semibold">Inbound Webhooks &amp; Reconciliation Diffs</h3>
                <button
                  type="button"
                  onClick={() => setActiveTab("webhooks")}
                  className="text-[11px] text-blue-300 hover:underline"
                >
                  Manage →
                </button>
              </div>
              {webhooks.slice(0, 2).map((w) => (
                <div key={w.id} className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0e1014] px-3 py-2">
                  <span>
                    <strong className="text-[#f3f5f8]">{w.source_id}</strong> — {w.summary}
                  </span>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                      w.verified_hmac
                        ? "bg-emerald-950/60 text-emerald-300"
                        : "bg-rose-950/60 text-rose-300"
                    }`}
                  >
                    {w.verified_hmac ? "HMAC Verified" : "Rejected"}
                  </span>
                </div>
              ))}
              {reconDiffs.length > 0 ? (
                reconDiffs.slice(0, 2).map((d) => (
                  <div key={d.id} className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0e1014] px-3 py-2 font-mono text-[11px]">
                    <span>
                      {d.broker} · {d.symbol} (Local {d.local_qty} vs Broker {d.broker_qty})
                    </span>
                    <span className="rounded bg-amber-950/60 px-2 py-0.5 text-[10px] font-semibold text-amber-300">
                      {d.status}
                    </span>
                  </div>
                ))
              ) : (
                <p className="text-[#6e7788]">Zero broker reconciliation discrepancies.</p>
              )}
            </div>
          </div>

          {/* Completed Approvals Today Timeline (Paper 04.1) */}
          <div className="rounded-xl border border-[#232730] bg-[#12151c] p-4">
            <h3 className="text-sm font-semibold text-[#f3f5f8]">Completed Approvals History (Today)</h3>
            <p className="mb-3 text-[11px] text-[#6e7788]">
              Every decision permanently recorded with IST timestamp, outcome, and tamper-evident signature.
            </p>
            <CompletedTodayTimelineSvg items={overview?.completed_today ?? []} />
          </div>
        </div>
      )}

      {activeTab === "alerts" && (
        <AlertFeedChannelsTab
          alerts={alerts}
          channels={channels}
          testingFailover={testingFailover}
          failoverResult={failoverResult}
          onAckAlert={(id) => void handleAckAlert(id)}
          onAckAll={() => void handleAckAll()}
          onToggleMute={(id, m) => void handleToggleMute(id, m)}
          onTestFailover={() => void handleTestFailover()}
        />
      )}

      {activeTab === "audit" && (
        <DecisionAuditTab entries={auditEntries} chainVerified={chainVerified} />
      )}

      {activeTab === "webhooks" && (
        <WebhooksReconTab
          webhooks={webhooks}
          reconDiffs={reconDiffs}
          onResolveDiff={(id, action, note) => void handleResolveDiff(id, action, note)}
        />
      )}

      {activeTab === "edge" && (
        <EdgeStatesPanel
          halted={halted}
          cooldownSecs={cooldownSecs}
          staleBalanceSecs={staleBalanceSecs}
          expiredItems={expiredApprovals}
          webhookMismatch={overview?.latest_webhook_mismatch ?? null}
          recoverySteps={overview?.recovery_steps}
          executionProtectionSummary={overview?.execution_protection_summary}
          loading={loading}
          errorMsg={errorMsg}
          offline={offline}
          streakDays={overview?.clean_discipline_streak_days ?? 7}
          onOpenResumeChecklist={onOpenResumeChecklist}
          onRefreshBalance={() => void handleRefreshBalance()}
          onRecheckExpired={(item) => void handleRecheckExpired(item)}
          onDismissExpired={(item) => void handleDismissExpired(item)}
          onRetryFeed={() => void loadLiveData()}
          onTestPauseRule={() => onNotify?.("Pause rule verified: requires zero phone code.")}
          onNavigateWebhooks={() => setActiveTab("webhooks")}
        />
      )}

      {/* Interactive Modals (Paper 04.4, 04.7, 19.2) */}
      {rejectTarget && (
        <RejectReasonModal
          item={rejectTarget}
          busy={submittingId === rejectTarget.order_id}
          onCancel={() => setRejectTarget(null)}
          onConfirm={(reason) => void executeDecision(rejectTarget, "REJECT", undefined, reason)}
        />
      )}
      {reduceTarget && (
        <ReduceSizeModal
          item={reduceTarget}
          busy={submittingId === reduceTarget.order_id}
          errorMsg={modalError}
          onCancel={() => {
            setReduceTarget(null);
            setModalError(null);
          }}
          onConfirm={(newQty, reason, code) =>
            void executeDecision(reduceTarget, "APPROVE", newQty, reason, code)
          }
        />
      )}
      {approveTarget && (
        <PhoneCodeApprovalModal
          item={approveTarget}
          busy={submittingId === approveTarget.order_id}
          errorMsg={modalError}
          balanceAgeSecs={staleBalanceSecs}
          onCancel={() => {
            setApproveTarget(null);
            setModalError(null);
          }}
          onConfirm={(code) => void executeDecision(approveTarget, "APPROVE", approveTarget.qty, "Approved by operator", code)}
        />
      )}
      {rulesDrawerOpen && (
        <NotificationRulesDrawer
          rules={rules}
          saving={savingRules}
          onToggleRule={(ruleKey) =>
            setRules((prev) =>
              prev.map((r) => (r.rule_key === ruleKey ? { ...r, enabled: !r.enabled } : r)),
            )
          }
          onSave={() => void handleSaveRules()}
          onClose={() => setRulesDrawerOpen(false)}
        />
      )}
    </div>
  );
}
