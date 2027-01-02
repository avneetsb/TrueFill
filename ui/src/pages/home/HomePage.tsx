import { useCallback, useEffect, useState } from "react";
import {
  api,
  formatBpsPct,
  formatPaiseCompactInr,
  formatPaiseInr,
  type HeaderSnapshotDto,
  type HomeSystemStatusDto,
  type OmsOrderDto,
  type PortfolioPnlDto,
  type PortfolioPositionsPageDto,
  type PositionSummaryDto,
  type PremarketPlanRespDto,
  type Top20QueueRespDto,
} from "@/lib/api";
import { WidgetErrorBoundary } from "@/shell/ErrorBoundaries";
import { BrokerCards } from "./HomeBrokerCards";
import {
  BalanceHistoryDrawer,
  ClosePositionModal,
  ModeSwitchModal,
  PositionDrawer,
  RiskLimitsDrawer,
  TightenStopModal,
} from "./HomeModalsAndDrawers";
import {
  ErrorState,
  HaltedPanel,
  LoadingSkeleton,
  MarketClosedPanel,
  ModeBanner,
  OnboardingChecklist,
  PaperSummary,
  PremarketPanel,
  SystemStrip,
  Top20Matrix,
} from "./HomeOperationalViews";
import { OrdersPanel, PositionsPanel } from "./HomePositionsAndOrders";
import { CapitalDonut, PnlCurve } from "./HomeSvgCharts";

export interface HomeData {
  header: HeaderSnapshotDto;
  status: HomeSystemStatusDto | null;
  pnl: PortfolioPnlDto | null;
  positions: PortfolioPositionsPageDto | null;
  orders: OmsOrderDto[];
  premarket: PremarketPlanRespDto | null;
  top20: Top20QueueRespDto | null;
}

type Overlay =
  | { kind: "mode" }
  | { kind: "close"; position: PositionSummaryDto }
  | { kind: "tighten"; position: PositionSummaryDto }
  | { kind: "details"; position: PositionSummaryDto }
  | { kind: "limits" }
  | { kind: "history" }
  | null;

const REFRESH_MS = 3_000;

async function loadHome(): Promise<HomeData> {
  const header = await api.headerSnapshot();
  const mode = header.safety_state === "LIVE" ? "LIVE" : "PAPER";
  const settled = await Promise.allSettled([
    api.homeSystemStatus(),
    api.portfolioPnl(),
    api.portfolioPositions(),
    api.homeOrders(mode),
    api.premarketPlan(),
    api.top20Queue(),
  ]);
  const val = <T,>(r: PromiseSettledResult<T>): T | null => (r.status === "fulfilled" ? r.value : null);
  return {
    header,
    status: val(settled[0]),
    pnl: val(settled[1]),
    positions: val(settled[2]),
    orders: val(settled[3])?.items ?? [],
    premarket: val(settled[4]),
    top20: val(settled[5]),
  };
}

function Kpi({ label, value, tone }: { label: string; value: string; tone?: "up" | "down" }) {
  return (
    <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-3">
      <p className="text-[11px] text-[#A0A8B8]">{label}</p>
      <p className={`font-mono text-lg font-semibold ${tone === "down" ? "text-rose-400" : tone === "up" ? "text-emerald-400" : "text-[#F3F5F8]"}`}>
        {value}
      </p>
    </div>
  );
}

export interface HomeViewProps {
  data: HomeData;
  onNavigate: (view: string) => void;
  onRefresh: () => void;
  onToast: (message: string) => void;
}

/** Pure presentation of all Home screen states; every state is derived from the server snapshot. */
export function HomeView({ data, onNavigate, onRefresh, onToast }: HomeViewProps) {
  const [overlay, setOverlay] = useState<Overlay>(null);
  const { header, status, pnl, positions, orders, premarket, top20 } = data;
  const halted = header.safety_state === "KILLED";
  const closed = header.market_session_phase === "MARKET_CLOSED_HOLIDAY";
  const preMarket = header.market_session_phase === "PRE_MARKET_CAS" || header.market_session_phase === "CAS_LOCKOUT";
  const mode: "PAPER" | "LIVE" = header.safety_state === "LIVE" ? "LIVE" : "PAPER";
  const done = (message: string) => {
    setOverlay(null);
    onToast(message);
    onRefresh();
  };
  const net = pnl?.net_paise ?? header.net_mtm_paise;

  return (
    <div data-testid="home-page" className="space-y-4">
      {!halted && <ModeBanner header={header} onSwitch={() => setOverlay({ kind: "mode" })} />}
      {halted && <HaltedPanel header={header} status={status} />}
      {closed && <MarketClosedPanel header={header} status={status} />}
      {preMarket && <PremarketPanel header={header} plan={premarket} />}
      {status && <OnboardingChecklist status={status} onNavigate={onNavigate} />}

      <section aria-label="Today" className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Kpi label="Today (after fees)" value={formatPaiseInr(net)} tone={net < 0 ? "down" : net > 0 ? "up" : undefined} />
        <Kpi label="Realized" value={formatPaiseInr(pnl?.realized_paise ?? header.realized_pnl_paise)} />
        <Kpi label="Open result" value={formatPaiseInr(pnl?.unrealized_paise ?? header.open_pnl_paise)} />
        <Kpi label="Loss room left today" value={pnl ? `${formatPaiseCompactInr(pnl.loss_left_paise)} · ${formatBpsPct(pnl.loss_left_bps)}` : formatPaiseCompactInr(header.premarket_remaining_loss_paise)} />
        {pnl && (
          <>
            <Kpi label="Fees & taxes" value={formatPaiseInr(pnl.fees_paise)} />
            <Kpi label="Free to use" value={`${formatPaiseCompactInr(pnl.free_margin_paise)} · ${formatBpsPct(pnl.free_margin_bps)}`} />
            <Kpi label="Margin used" value={formatBpsPct(pnl.used_margin_bps)} />
            <Kpi label="Biggest dip" value={formatPaiseInr(pnl.max_dip_paise)} tone="down" />
          </>
        )}
      </section>

      {pnl && (
        <section className="grid gap-3 md:grid-cols-[2fr_1fr]">
          <WidgetErrorBoundary label="Profit and loss curve">
            <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
              <h2 className="mb-1 text-sm font-semibold text-[#F3F5F8]">Today&apos;s curve</h2>
              <PnlCurve points={pnl.intraday_curve ?? []} />
            </div>
          </WidgetErrorBoundary>
          <WidgetErrorBoundary label="Capital split">
            <div className="flex items-center gap-3 rounded-xl border border-[#232730] bg-[#0E1014] p-4 text-[#F3F5F8]">
              <CapitalDonut slices={pnl.capital_split ?? []} />
              <div className="text-xs">
                <h2 className="mb-1 text-sm font-semibold">Where your money is</h2>
                <ul className="space-y-0.5">
                  {(pnl.capital_split ?? []).map((s) => (
                    <li key={s.label}>{s.label} {formatBpsPct(s.share_bps)}</li>
                  ))}
                </ul>
                <p className="mt-1 text-[11px] text-[#A0A8B8]">{pnl.capital_split_explainer}</p>
              </div>
            </div>
          </WidgetErrorBoundary>
        </section>
      )}

      <WidgetErrorBoundary label="Brokers">
        <BrokerCards
          brokers={header.brokers ?? []}
          onOpenHub={() => onNavigate("brokers")}
          onOpenHistory={() => setOverlay({ kind: "history" })}
        />
      </WidgetErrorBoundary>

      <WidgetErrorBoundary label="Positions">
        <PositionsPanel
          positions={positions?.items ?? []}
          totalOpenPnlPaise={positions?.total_open_pnl_paise ?? 0}
          onClose={(p) => setOverlay({ kind: "close", position: p })}
          onTighten={(p) => setOverlay({ kind: "tighten", position: p })}
          onDetails={(p) => setOverlay({ kind: "details", position: p })}
        />
      </WidgetErrorBoundary>

      <WidgetErrorBoundary label="Orders">
        <OrdersPanel
          orders={orders}
          onCancel={(o) => {
            void api
              .cancelOrder(mode, o.order_id)
              .then(() => done(`Order ${o.display_order_ref} cancelled.`))
              .catch(() => onToast("Could not cancel that order."));
          }}
        />
      </WidgetErrorBoundary>

      {mode === "PAPER" && pnl && <PaperSummary pnl={pnl} />}
      <Top20Matrix queue={top20} />
      {status && <SystemStrip status={status} onTightenLimits={() => setOverlay({ kind: "limits" })} />}

      {overlay?.kind === "mode" && <ModeSwitchModal current={mode} onClose={() => setOverlay(null)} onDone={done} />}
      {overlay?.kind === "close" && <ClosePositionModal position={overlay.position} onClose={() => setOverlay(null)} onDone={done} />}
      {overlay?.kind === "tighten" && <TightenStopModal position={overlay.position} onClose={() => setOverlay(null)} onDone={done} />}
      {overlay?.kind === "details" && <PositionDrawer position={overlay.position} onClose={() => setOverlay(null)} />}
      {overlay?.kind === "limits" && (
        <RiskLimitsDrawer
          currentCapPaise={status?.daily_loss_cap_paise ?? 0}
          currentSlippageBps={status?.max_slippage_bps ?? 0}
          onClose={() => setOverlay(null)}
          onDone={done}
        />
      )}
      {overlay?.kind === "history" && <BalanceHistoryDrawer onClose={() => setOverlay(null)} />}
    </div>
  );
}

export interface HomePageProps {
  onNavigate: (view: string) => void;
  onToast?: (message: string) => void;
  /** Test/SSR injection; skips the initial load state. */
  initialData?: HomeData;
}

/** Home · Operator Command Center (`02.1`–`02.11`): loads, refreshes every 3 s, and renders `HomeView`. */
export function HomePage({ onNavigate, onToast, initialData }: HomePageProps) {
  const [data, setData] = useState<HomeData | null>(initialData ?? null);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const refresh = useCallback(() => {
    loadHome()
      .then((d) => {
        setData(d);
        setError(null);
      })
      .catch(() => setError("We could not reach the trading service. Your positions are unaffected."));
  }, []);

  useEffect(() => {
    refresh();
    const t = window.setInterval(refresh, REFRESH_MS);
    const onPush = (ev: Event) => {
      const detail = (ev as CustomEvent<HeaderSnapshotDto>).detail;
      if (detail) setData((prev) => (prev ? { ...prev, header: detail } : prev));
    };
    window.addEventListener("tf:header-snapshot", onPush);
    return () => {
      window.clearInterval(t);
      window.removeEventListener("tf:header-snapshot", onPush);
    };
  }, [refresh]);

  const showToast = (m: string) => {
    setToast(m);
    onToast?.(m);
    window.setTimeout(() => setToast(null), 4_000);
  };

  if (!data) return error ? <ErrorState message={error} onRetry={refresh} /> : <LoadingSkeleton />;
  return (
    <>
      {error && (
        <p role="status" className="mb-2 rounded bg-amber-500/10 p-2 text-xs text-amber-200">
          Showing the last known figures — reconnecting…
        </p>
      )}
      <HomeView data={data} onNavigate={onNavigate} onRefresh={refresh} onToast={showToast} />
      {toast && (
        <div role="status" className="fixed bottom-20 left-1/2 z-50 -translate-x-1/2 rounded bg-[#262C38] px-4 py-2 text-xs text-white shadow-lg md:bottom-6">
          {toast}
        </div>
      )}
    </>
  );
}
