import { expect, test, type Page } from "@playwright/test";

const procEnv =
  (globalThis as { process?: { env?: Record<string, string | undefined> } }).process?.env ?? {};
const BASE_URL = procEnv.QA_URL || "http://127.0.0.1:8080/";
const SHOT_DIR = procEnv.HOME_SHOT_DIR || "test-results/home";

const FORBIDDEN_MANUAL_RE = /\b(Buy Call|Sell Call|Place Manual Order|Quick Trade|Place Order)\b|NRML|CNC/i;
const FORBIDDEN_JARGON_RE = /\bC(?:0[1-9]|1[0-9]|2[0-7])\b|RACE-|ARCH-|BLAKE3|Valkey|NATS/;

const broker = (id: number, label: string, seg: string) => ({
  active_symbols: [], broker_id: id, capital_stale: false, compliance_badges: ["Static IP OK"],
  conviction_pct: 80, current_scale_step: "Step 2", display_label: label, free_margin_paise: 5_000_000,
  haircut_deducted_paise: 0, house_money_locked: false, last_tick_age_ms: 20, live_cash_paise: 9_000_000,
  margin_used_bps: 3_000, min_required_capital_paise: 1, open_pnl_paise: 12_300, pledged_collateral_paise: 0,
  plain_explainer: "Segment-locked broker.", required_capital_paise: 1, scaling_pct: 50, segment_label: seg,
  short_code: label.toUpperCase(), status: "CONNECTED", used_margin_paise: 1, ws_rtt_ms: 14,
});

const header = {
  brokers: [broker(1, "Dhan", "Futures & Options"), broker(2, "Zerodha", "Equities"), broker(3, "Fyers", "Commodities")],
  cas_lockout_active: false, cas_lockout_message: "Auto-flat armed: 15:00 IST", cash_collateral_ratio_bps: 6_000,
  feed_age_ms: 100, margin_used_bps: 3_000, market_mood_label: "Calm Trend", market_session_phase: "LIVE_TRADING",
  net_delta_1e4: 1_200, net_gamma_1e4: -400, net_mtm_paise: 123_456, net_vega_paise: 185_000, open_pnl_paise: 1,
  partial_sync_count: 0, pending_approvals_count: 1, premarket_remaining_loss_paise: 10_770_000,
  premarket_risk_status: "DERIVED", realized_pnl_paise: 0, regime_prob_bps: 7_000, return_bps: 10,
  safety_state: "PAPER", server_ts_ist: "", server_ts_ms: 0, unacked_p0_count: 0, unacked_p1_count: 0,
};

async function mockApi(page: Page, overrides: Record<string, unknown> = {}) {
  await page.route("**/api/v1/**", (route) => route.fulfill({ json: {} }));
  const json = (pattern: string, body: unknown) =>
    page.route(pattern, (route) => route.fulfill({ json: body }));
  await json("**/api/v1/auth/bootstrap-state", {
    setup_required: false, vault_sealed: false, webauthn_rp_id: "localhost",
    idle_lock_minutes: 15, max_session_hours: 12, is_production: false,
  });
  await json("**/api/v1/auth/me", { authenticated: true, subject: "owner", method: "session", username: "owner", totp_enabled: true });
  await json("**/api/v1/system/header-snapshot", { ...header, ...overrides });
  await json("**/api/v1/system/status", {
    daily_loss_cap_paise: 15_000_000,
    drawdown_buffer_1e2: 650,
    feeds_ok: 3,
    flatten_receipts: [
      { broker_id: 1, broker_label: "Dhan", open_count: 0, pending_orders: 0, summary: "Flat — no open positions" },
      { broker_id: 2, broker_label: "Zerodha", open_count: 0, pending_orders: 0, summary: "Flat — no open positions" },
      { broker_id: 3, broker_label: "Fyers", open_count: 0, pending_orders: 0, summary: "Flat — no open positions" },
    ],
    host_profile_label: "Single Host · Auto-Tuned",
    kill_active: overrides.safety_state === "KILLED",
    max_slippage_bps: 15,
    mode: overrides.safety_state === "LIVE" ? "LIVE" : "PAPER",
    next_open_label: "Monday 09:15 IST",
    next_session_steps: [
      { status: "Scheduled", time_ist: "08:45 IST", title: "Morning safety plan" },
      { status: "Scheduled", time_ist: "09:15 IST", title: "Continuous session opens" },
    ],
    onboarding_checklist: [
      { done: true, label: "Phone code enabled", step_id: "totp", target_view: "security" },
      { done: true, label: "Three brokers linked", step_id: "brokers", target_view: "brokers" },
    ],
    open_positions_count: 0,
    overnight_candidates_tested: 124,
    overnight_research_pct: 78,
    overnight_research_status: "Running",
    regime_label: "Calm Trend",
    rules_watchers_ok: 18,
    rules_watchers_total: 18,
    storage_summary: {
      baseline_ssd_gb: 256,
      bootstrap_5yr_gb: 29,
      live_gb_yr: 15,
      ssd_cap_gb: 45,
      summary_label: "~15 GB/yr live · ~29 GB 5-yr bootstrap · <= 45 GB cap on 256 GB SSD",
    },
    ts_ist: "2027-01-02 12:15:00 IST",
    usb_vault_status: "Tamper check passed · Encrypted OK",
    working_orders_count: 0,
  });
  await json("**/api/v1/portfolio/pnl", {
    capital_split: [
      { amount_paise: 9_000_000, color_token: "cash", label: "Cash", share_bps: 6_000 },
      { amount_paise: 3_000_000, color_token: "collateral", label: "Pledged", share_bps: 2_000 },
      { amount_paise: 3_000_000, color_token: "free", label: "Buffer", share_bps: 2_000 },
    ],
    capital_split_explainer: "Healthy cash cushion above the 50% rule.",
    cash_paise: 9_000_000,
    cash_ratio_bps: 6_000,
    collateral_paise: 3_000_000,
    daily_loss_cap_paise: 15_000_000,
    drawdown_buffer_1e2: 650,
    drawdown_buffer_target_1e2: 1_000,
    fees_paise: 45_200,
    free_margin_bps: 7_000,
    free_margin_paise: 10_500_000,
    intraday_curve: [
      { net_pnl_paise: 0, note: "Open", peak_drawdown_paise: 0, ts_ist: "09:15" },
      { net_pnl_paise: 62_000, note: "Morning", peak_drawdown_paise: 0, ts_ist: "10:15" },
      { net_pnl_paise: 48_000, note: "Pullback", peak_drawdown_paise: -14_000, ts_ist: "11:00" },
      { net_pnl_paise: 123_456, note: "Now", peak_drawdown_paise: 0, ts_ist: "12:15" },
    ],
    loss_left_bps: 10_000,
    loss_left_paise: 15_000_000,
    margin_buffer_paise: 3_000_000,
    max_dip_paise: -14_000,
    max_slippage_bps_cap: 15,
    mode: "PAPER",
    net_paise: 123_456,
    paper_summary: {
      mock_fees_paise: 45_200,
      pools_count: 3,
      rate_limit_rejects: 0,
      ready_for_promotion_count: 2,
      simulated_capital_paise: 15_000_000,
      simulated_day_pnl_paise: 123_456,
      simulated_return_bps: 82,
    },
    peak_paise: 123_456,
    peak_ts_ist: "12:15",
    realized_paise: 123_456,
    required_cap_paise: 15_000_000,
    return_bps: 82,
    total_buying_power_paise: 15_000_000,
    unrealized_paise: 0,
    used_margin_bps: 3_000,
    used_margin_paise: 4_500_000,
  });
  await json("**/api/v1/risk/premarket-plan", {
    auto_flat_cutoffs_ist: ["15:00 IST (Equity)", "15:05 IST (F&O)", "22:55 IST (Commodities)"],
    brokers: [
      { broker_name: "Dhan", cash_paise: 9_000_000, cash_ratio_bps: 6_200, collateral_paise: 3_000_000, daily_loss_cap_paise: 7_000_000, deployable_margin_paise: 10_000_000, derivation_state: "DERIVED", remaining_loss_headroom_paise: 7_000_000 },
      { broker_name: "Zerodha", cash_paise: 6_000_000, cash_ratio_bps: 7_000, collateral_paise: 2_000_000, daily_loss_cap_paise: 5_000_000, deployable_margin_paise: 6_500_000, derivation_state: "DERIVED", remaining_loss_headroom_paise: 5_000_000 },
      { broker_name: "Fyers", cash_paise: 4_000_000, cash_ratio_bps: 6_500, collateral_paise: 1_500_000, daily_loss_cap_paise: 3_000_000, deployable_margin_paise: 4_500_000, derivation_state: "DERIVED", remaining_loss_headroom_paise: 3_000_000 },
    ],
    cas_banner_message: "Auto-flat armed: 15:00 IST (Equity) · 15:05 IST (F&O) · 22:55 IST (Commodities)",
    cas_lockout_active: false,
    derived_at_ist: "08:45:00",
    trading_date_ist: "2027-01-02",
  });
  await json("**/api/v1/allocation/top20-queue", {
    above_floor_count: 3,
    conviction_floor_bps: 7_500,
    correlation_cap_bps: 6_500,
    max_rank_cap: 20,
    product_rule: "100% MIS",
    queue: [
      { allocated_margin_paise: 4_500_000, broker_name: "Dhan", conviction_bps: 8_840, market_mood: "Steady Uptrend", rank: 1, short_margin_badge: "+2% Expiry ELM", status: "ALLOCATED", strategy_label: "NIFTY Credit Spread MIS", symbol: "NIFTY27JAN24500CE" },
      { allocated_margin_paise: 3_200_000, broker_name: "Zerodha", conviction_bps: 8_420, market_mood: "Calm Trend", rank: 2, short_margin_badge: "20% EQ Floor", status: "ALLOCATED", strategy_label: "RELIANCE Opening Range MIS", symbol: "RELIANCE-EQ" },
      { allocated_margin_paise: 0, broker_name: "Fyers", conviction_bps: 7_810, market_mood: "Quiet Drift", rank: 3, short_margin_badge: "MCX Tender Buffer", status: "SKIPPED_CORRELATION", strategy_label: "GOLDM Range Fade MIS", symbol: "GOLDM27FEB" },
    ],
    trading_date_ist: "2027-01-02",
    universe_total: 52,
  });
  await json("**/api/v1/portfolio/positions*", { items: [], has_more: false, mode: "PAPER", total_open_count: 0, total_open_pnl_paise: 0 });
  await json("**/api/v1/oms/*/orders*", { items: [], has_more: false, mode: "PAPER" });
}

for (const [label, viewport] of [
  ["desktop-1440", { width: 1440, height: 900 }],
  ["tablet-768", { width: 768, height: 1024 }],
  ["mobile-390", { width: 390, height: 844 }],
] as const) {
  test(`Home renders live practice state without manual-trade controls or jargon (${label})`, async ({ browser }) => {
    const context = await browser.newContext({ viewport });
    const page = await context.newPage();
    await mockApi(page);
    await page.goto(BASE_URL, { waitUntil: "networkidle" });

    await expect(page.getByTestId("home-page")).toBeVisible();
    await expect(page.getByTestId("mode-banner")).toContainText(/Practice mode/i);
    await expect(page.getByTestId("broker-card-1")).toBeVisible();
    await expect(page.getByTestId("broker-card-2")).toBeVisible();
    await expect(page.getByTestId("broker-card-3")).toBeVisible();
    await expect(page.getByTestId("positions-empty")).toBeVisible();

    const body = await page.locator("body").innerText();
    expect(body).not.toMatch(FORBIDDEN_MANUAL_RE);
    expect(body).not.toMatch(FORBIDDEN_JARGON_RE);

    const stop = page.getByTestId("kill-switch-button");
    await expect(stop).toBeVisible();
    await expect(stop).toContainText(/EMERGENCY STOP/);
    const box = await stop.boundingBox();
    expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);

    const storageKeys = await page.evaluate(() => [...Object.keys(localStorage), ...Object.keys(sessionStorage)]);
    for (const k of storageKeys) expect(["theme", "colorblind"]).toContain(k);

    await page.screenshot({ path: `${SHOT_DIR}/home-${label}.png`, fullPage: true });
    await context.close();
  });
}

test("Emergency stop modal opens with Shift+Escape and Home shows the halted panel when stopped", async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  await mockApi(page);
  await page.goto(BASE_URL, { waitUntil: "networkidle" });
  await page.keyboard.press("Shift+Escape");
  await expect(page.getByRole("dialog", { name: /Emergency Stop Controls/i })).toBeVisible();
  await page.keyboard.press("Escape");
  await context.close();

  const ctx2 = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const p2 = await ctx2.newPage();
  await mockApi(p2, { safety_state: "KILLED", killed_reason: "Operator stop" });
  await p2.goto(BASE_URL, { waitUntil: "networkidle" });
  await expect(p2.getByTestId("halted-panel")).toBeVisible();
  await expect(p2.getByTestId("resume-trading-button")).toBeVisible();
  await p2.screenshot({ path: `${SHOT_DIR}/home-halted.png`, fullPage: true });
  await ctx2.close();
});

test("Market-closed holiday state", async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  await mockApi(page, { market_session_phase: "MARKET_CLOSED_HOLIDAY", holiday_label: "Diwali" });
  await page.goto(BASE_URL, { waitUntil: "networkidle" });
  await expect(page.getByTestId("market-closed-panel")).toContainText(/Diwali/);
  await context.close();
});
