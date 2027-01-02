import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ActionCenterView } from "./ActionCenterView";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-7])\b|\bRACE-\d+\b|\bARCH-\d+\b/;
const FORBIDDEN_MANUAL_TRADE_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade|Place Order/i;

describe("ActionCenterView (Paper 04.1-04.9 + 19.2)", () => {
  it("renders pending queue (04.1), priority donut, hourly chart, countdown ring, risk/reward bar, alerts, webhooks, recon diffs, and zero jargon", () => {
    const html = renderToStaticMarkup(
      <ActionCenterView
        initialApprovals={[
          {
            order_id: "ord-1",
            mode: "LIVE",
            strategy_name: "Nifty Iron Condor",
            broker_label: "Dhan · F&O",
            symbol: "NFO:NIFTY:OPT:20261231:242000000:CE",
            side: "SELL",
            qty: 150,
            original_qty: 150,
            lot_size: 75,
            limit_price_1e4: 2_100_000,
            expires_in_secs: 38,
            ttl_secs: 120,
            max_loss_paise: 960_000,
            max_gain_paise: 1_420_000,
            required_capital_paise: 21_800_000,
            breakeven_range: "24,210 – 24,790",
            plain_explainer: "Protected intraday spread with zero overnight carry.",
            safety_checks_passed: 11,
            safety_checks_total: 11,
            status: "PENDING_APPROVAL",
          },
        ]}
        initialReconDiffs={[
          {
            id: "diff-1",
            broker: "Dhan",
            symbol: "NIFTY",
            local_qty: 75,
            broker_qty: 150,
            status: "MISMATCH",
          },
        ]}
      />,
    );

    expect(html).toContain("Approvals &amp; Alerts");
    expect(html).toContain("Nifty Iron Condor");
    expect(html).toContain("data-testid=\"alerts-priority-donut\"");
    expect(html).toContain("data-testid=\"hourly-alerts-chart\"");
    expect(html).toContain("data-testid=\"approval-countdown-ring\"");
    expect(html).toContain("data-testid=\"risk-reward-bar\"");
    expect(html).toContain("data-testid=\"tablet-approvals-split\"");
    expect(html).toContain("38s");
    expect(html).toContain("HMAC Verified");
    expect(html).toContain("ACK Alert");
    expect(html).toContain("MISMATCH");
    expect(html).toContain("Reduce Size");
    expect(html).toContain("Approve w/ 6-Digit Phone Code");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });

  it("renders alert feed & channels tab (04.5) with zero alert fatigue banner and locked P0 mute", () => {
    const html = renderToStaticMarkup(
      <ActionCenterView
        initialTab="alerts"
        initialAlerts={[
          {
            id: "al-p0",
            severity: "P0",
            plain_category: "URGENT",
            broker_channel: "Security Guard",
            title: "Emergency Stop Active",
            detail: "New orders locked safely.",
            created_at: "14:04:18 IST",
            acked: false,
            muted: false,
          },
        ]}
      />,
    );

    expect(html).toContain("data-testid=\"alert-feed-channels-tab\"");
    expect(html).toContain("ntfy Push (Phone)");
    expect(html).toContain("Telegram Bot (Digest)");
    expect(html).toContain("Test Failover");
    expect(html).toContain("Urgent alert cannot be muted");
    expect(html).toContain("Zero alert fatigue");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("renders immutable decision audit history tab (04.6)", () => {
    const html = renderToStaticMarkup(
      <ActionCenterView
        initialTab="audit"
        initialAuditEntries={[
          {
            audit_id: "aud-1",
            action_label: "Promote Paper → Live",
            target_label: "NIFTY Trend Breakout",
            outcome: "APPROVED",
            verification_method: "6-Digit Code · SHA-256",
            actor: "owner",
            mode: "LIVE",
            entity_id: "ord-1",
            reason_redacted: "Verified",
            entry_sha256: "abcdef0123456789",
            created_at: "2026-12-31T08:12:00Z",
          },
        ]}
      />,
    );

    expect(html).toContain("data-testid=\"decision-audit-tab\"");
    expect(html).toContain("Promote Paper → Live");
    expect(html).toContain("6-Digit Code · SHA-256");
    expect(html).toContain("Append-only governance log");
    expect(html).toContain("Export CSV");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("renders webhooks & recon tab (04.7) with broker difference bar and resolve action", () => {
    const html = renderToStaticMarkup(
      <ActionCenterView
        initialTab="webhooks"
        initialReconDiffs={[
          {
            id: "diff-2",
            broker: "Dhan",
            symbol: "NIFTY",
            local_qty: 75,
            broker_qty: 150,
            status: "MISMATCH",
          },
        ]}
      />,
    );

    expect(html).toContain("data-testid=\"webhooks-recon-tab\"");
    expect(html).toContain("Incoming Signal Webhook Log");
    expect(html).toContain("Broker Reconciliation Diffs");
    expect(html).toContain("Resolve");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("renders edge, halted, cooldown, stale balance, expired, loading, error, offline & recovery timeline states (04.2 & 04.3)", () => {
    const html = renderToStaticMarkup(
      <ActionCenterView
        initialTab="edge"
        initialHalted
        initialCooldownSecs={24}
        initialStaleBalanceSecs={47}
        initialLoading
        initialError="Gateway timeout"
        initialOffline
        initialApprovals={[
          {
            order_id: "ord-exp-1",
            mode: "LIVE",
            strategy_name: "BANKNIFTY Bull Put Spread",
            symbol: "NFO:BANKNIFTY:OPT:20261231:51800:PE",
            side: "SELL",
            qty: 30,
            limit_price_1e4: 1_142_000,
            fresh_price_1e4: 1_318_500,
            expires_in_secs: 0,
            status: "EXPIRED",
          },
        ]}
      />,
    );

    expect(html).toContain("data-testid=\"edge-states-panel\"");
    expect(html).toContain("30s Cooldown Active");
    expect(html).toContain("Trading Halted — Approvals Locked");
    expect(html).toContain("Broker Balance Outdated (&gt;30s)");
    expect(html).toContain("Re-Check Fresh Price");
    expect(html).toContain("Dismiss");
    expect(html).toContain("data-testid=\"approvals-loading-skeleton\"");
    expect(html).toContain("data-testid=\"approvals-error-card\"");
    expect(html).toContain("data-testid=\"approvals-offline-banner\"");
    expect(html).toContain("data-testid=\"safety-recovery-timeline\"");
    expect(html).toContain("7-Day Clean Discipline Streak");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });

  it("renders all-clear empty queue (04.3) when zero pending approvals exist", () => {
    const html = renderToStaticMarkup(<ActionCenterView initialApprovals={[]} />);
    expect(html).toContain("data-testid=\"approvals-all-clear\"");
    expect(html).toContain("You&#x27;re completely caught up");
  });
});
