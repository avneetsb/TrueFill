export interface PendingApprovalItem {
  order_id: string;
  mode: "LIVE" | "PAPER";
  strategy_name: string;
  broker_label?: string;
  symbol: string;
  side: "BUY" | "SELL";
  qty: number;
  original_qty?: number;
  lot_size?: number;
  limit_price_1e4: number;
  fresh_price_1e4?: number;
  expires_in_secs: number;
  ttl_secs?: number;
  max_loss_paise?: number;
  max_gain_paise?: number;
  required_capital_paise?: number;
  auto_stop_loss_paise?: number;
  est_fees_stt_paise?: number;
  est_slippage_bps?: number;
  breakeven_range?: string;
  plain_explainer?: string;
  safety_checks_passed?: number;
  safety_checks_total?: number;
  conviction_pct?: number;
  intent?: string;
  decision_reason?: string | null;
  status: string;
}

export interface InboundWebhookLogItem {
  id: string;
  source_id: string;
  delivery_id?: string | null;
  received_at: string;
  verified_hmac: boolean;
  http_status?: number;
  outcome?: string;
  payload_sha256?: string;
  blocked_reason?: string | null;
  broker_rule_note?: string | null;
  summary: string;
}

export interface ReconDiffItem {
  id: string;
  broker: string;
  symbol: string;
  local_qty: number;
  broker_qty: number;
  expected_value_paise?: number;
  observed_value_paise?: number;
  severity?: string;
  status: string;
}

export interface UnackedAlertItem {
  id: string;
  severity: "P0" | "P1" | "P2" | "P3";
  plain_category?: "URGENT" | "ACTION_NEEDED" | "HEADS_UP" | "DAILY_SUMMARY";
  broker_channel?: string;
  title: string;
  detail: string;
  created_at: string;
  acked: boolean;
  muted?: boolean;
}

export interface NotificationChannelCard {
  channel_key: string;
  display_name: string;
  status: string;
  tier_label: string;
  description: string;
}

export interface NotificationRuleItem {
  rule_key: string;
  display_name: string;
  description: string;
  severity: string;
  primary_channels: string[];
  backup_channels: string[];
  enabled: boolean;
  bypass_quiet_hours: boolean;
  quiet_hours_start_ist: string;
  quiet_hours_end_ist: string;
}

export interface DecisionAuditItem {
  audit_id: string;
  action_label: string;
  target_label: string;
  outcome: string;
  verification_method: string;
  actor: string;
  mode: string;
  entity_id: string;
  impact_paise?: number | null;
  reason_redacted: string;
  entry_sha256: string;
  created_at: string;
}

export interface HourlyActivityBucket {
  hour_ist: string;
  urgent: number;
  action_needed: number;
  info: number;
}

export interface CompletedTodayNode {
  time_ist: string;
  label: string;
  outcome: string;
  summary: string;
}

export interface RecoveryStepNode {
  step: number;
  title: string;
  status: "DONE" | "ACTIVE" | "PENDING" | string;
  detail: string;
}

export interface ActionCenterOverviewData {
  waiting_approvals: number;
  expiring_soon: number;
  proposed_risk_total_paise: number;
  daily_risk_cap_paise: number;
  free_broker_margin_paise: number;
  broker_capital_age_secs: number;
  broker_balance_stale: boolean;
  trading_halted: boolean;
  totp_cooldown_secs: number;
  totp_lockout_secs: number;
  unread_total: number;
  unread_urgent: number;
  unread_action: number;
  alerts_by_priority: {
    urgent: number;
    action_needed: number;
    heads_up: number;
    daily_summary: number;
    total: number;
    unread: number;
  };
  hourly_activity: HourlyActivityBucket[];
  completed_today: CompletedTodayNode[];
  recovery_steps: RecoveryStepNode[];
  latest_webhook_mismatch?: {
    source: string;
    blocked_reason?: string | null;
    broker_rule_note?: string | null;
    summary_redacted: string;
    received_at: string;
  } | null;
  execution_protection_summary: string;
  clean_discipline_streak_days: number;
  updated_at_ist: string;
}

export type ActionCenterTab = "queue" | "alerts" | "audit" | "webhooks" | "edge";

export interface ActionCenterViewProps {
  initialApprovals?: PendingApprovalItem[];
  initialWebhooks?: InboundWebhookLogItem[];
  initialReconDiffs?: ReconDiffItem[];
  initialAlerts?: UnackedAlertItem[];
  initialAuditEntries?: DecisionAuditItem[];
  initialChannels?: NotificationChannelCard[];
  initialRules?: NotificationRuleItem[];
  initialTab?: ActionCenterTab;
  initialHalted?: boolean;
  initialStaleBalanceSecs?: number;
  initialCooldownSecs?: number;
  initialLoading?: boolean;
  initialError?: string | null;
  initialOffline?: boolean;
  liveMode?: boolean;
  onNotify?: (msg: string) => void;
  onOpenResumeChecklist?: () => void;
}
