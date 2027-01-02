import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MlRegimeAutoFactory } from "./MlRegimeAutoFactory";

const INTERNAL_SPEC_CODE_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|RACE-\d+|ARCH-\d+|TFWL|BLAKE3|pgvector|HNSW|BOCPD|CompactL5|Float16|Valkey|NATS|AngelOne|Upstox|META_GBDT|SURVIVAL_EXIT|FALLBACK_DEGRADED|WARN_PSI|DR-OPE)\b/;
const FORBIDDEN_MANUAL_TRADE_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade/i;

describe("MlRegimeAutoFactory", () => {
  it("renders Paper 09.1 overview with mood radar, calibration curve, sudden shift gauge, 3-loop summary, and zero jargon", () => {
    const html = renderToStaticMarkup(<MlRegimeAutoFactory disableLiveFetch />);

    expect(html).toContain("AI &amp; Market Mood");
    expect(html).toContain("Market Mood Radar");
    expect(html).toContain("AI Helpers vs Simple Rules");
    expect(html).toContain("Accuracy &amp; Honesty Curve");
    expect(html).toContain("Top Decision Drivers");
    expect(html).toContain("3-Loop Self-Learning Health");
    expect(html).toContain("Splash (Host Mac · $0)");
    expect(html).toContain("var(--color-profit");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });

  it("renders Paper 09.5 Market Structure tab with compatibility matrix and correlation cap", () => {
    const html = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialTab="structure" />,
    );

    expect(html).toContain("Market Mood Compatibility Matrix");
    expect(html).toContain("Portfolio Allocation &amp; Correlation Guard");
    expect(html).toContain("Underserved Market Moods Guiding Overnight Discovery");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });

  it("renders Paper 09.6 Training & Safety Gate tab with 5-mood retention and instant rollback", () => {
    const html = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialTab="training" />,
    );

    expect(html).toContain("Active Trained Helper Models");
    expect(html).toContain("Offline Safety Evaluations &amp; 5-Mood Retention");
    expect(html).toContain("Weekly Learning Directives");
    expect(html).toContain("Instant Safe Rollback");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });

  it("renders Paper 09.2 & 09.7 Budgets & Fallbacks tab with 64 GB RAM gate and recovery actions", () => {
    const html = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialTab="budgets" initialShockActive />,
    );

    expect(html).toContain("Sudden Shift Safeguard Active");
    expect(html).toContain("Sudden Shift Protection Trace");
    expect(html).toContain("Local Machine Memory Gate");
    expect(html).toContain("Overnight Discovery Control &amp; Nightly Budgets");
    expect(html).toContain("Reset Paused AI Helper");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("renders Paper 09.3 operational states (loading, warmup, idle_slots, error) cleanly", () => {
    const loadingHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialViewState="loading" />,
    );
    expect(loadingHtml).toContain("ai-mood-loading-state");

    const warmupHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialViewState="warmup" />,
    );
    expect(warmupHtml).toContain("Collecting History");

    const idleHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialViewState="idle_slots" />,
    );
    expect(idleHtml).toContain("idle-slots-empty-state");

    const errHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialViewState="error" />,
    );
    expect(errHtml).toContain("Could not load AI &amp; Market Mood");
  });

  it("renders Paper 09.4 modals and drawers cleanly", () => {
    const resetHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialOpenModal="reset" />,
    );
    expect(resetHtml).toContain("reset-paused-helper-modal");
    expect(resetHtml).toContain("6-Digit Phone Code (Authenticator App)");

    const budgetHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialOpenModal="budget" />,
    );
    expect(budgetHtml).toContain("edit-nightly-budget-modal");

    const historyHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialOpenModal="history" />,
    );
    expect(historyHtml).toContain("training-history-drawer");

    const shiftHtml = renderToStaticMarkup(
      <MlRegimeAutoFactory disableLiveFetch initialOpenModal="shift_log" />,
    );
    expect(shiftHtml).toContain("shift-log-drawer");
  });
});
