import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  Award,
  BarChart3,
  BookOpen,
  Box,
  Brain,
  Clock,
  Compass,
  Database,
  FileCode2,
  FlaskConical,
  HardDrive,
  Layers,
  Lock,
  Palette,
  ReceiptIndianRupee,
  ShieldAlert,
  SlidersHorizontal,
  Terminal,
  Wand2,
  Wifi,
  X,
} from "lucide-react";
import { DesignSystemView } from "@/components/DesignSystemView";
import { FactoryStudioView } from "@/components/FactoryStudioView";
import { ItemsView } from "@/components/ItemsView";
import { JobsView } from "@/components/JobsView";
import { StorageView } from "@/components/StorageView";
import { MobileBottomNav } from "@/responsive/MobileBottomNav";
import { RouteErrorBoundary, SafetyHeaderErrorBoundary } from "@/shell/ErrorBoundaries";
import { HomePage } from "@/pages/home/HomePage";
import { AppFooter } from "@/shell/AppFooter";
import { SidebarNav, SEVENTEEN_VIEW_NAV } from "@/shell/SidebarNav";
import { ConflatedStreamClient } from "@/ws/ConflatedStreamClient";
import { HEADER_SNAPSHOT_EVENT } from "@/shell/SafetyHeader";
import { SafetyHeader } from "@/shell/SafetyHeader";
import type { HeaderSnapshotDto } from "@/lib/api";
import { SessionExpiredReAuthModal } from "@/shell/StepUpReAuthModal";
import { AuthProvider, useAuth } from "@/pages/auth/AuthContext";
import { IdleLockPage } from "@/pages/auth/IdleLockPage";
import { LoginPage } from "@/pages/auth/LoginPage";
import { OwnerSetupPage } from "@/pages/auth/OwnerSetupPage";
import { ActionCenterView } from "@/views/ActionCenterView";
import { BrokerFeedHealth } from "@/views/BrokerFeedHealth";
import { DataAnalytics } from "@/views/DataAnalytics";
import { DecisionReplay } from "@/views/DecisionReplay";
import { ItrTaxDesk } from "@/views/ItrTaxDesk";
import { JobsPipeline } from "@/views/JobsPipeline";
import { L5OptionChain } from "@/views/L5OptionChain";
import { LifecycleMatrixView } from "@/views/LifecycleMatrixView";
import { LocalAiEnginePanel } from "@/views/LocalAiEnginePanel";
import { MlRegimeAutoFactory } from "@/views/MlRegimeAutoFactory";
import { RiskTop20RulesView } from "@/views/RiskTop20RulesView";
import { RiskRulesPage } from "@/pages/risk/RiskRulesPage";
import { ScreenerUniverse } from "@/views/ScreenerUniverse";
import { StrategyLab } from "@/views/StrategyLab";
import { BrokerHubPage } from "@/pages/brokers/BrokerHubPage";
import { LogsMonitorPage } from "@/pages/monitor/LogsMonitorPage";
import { GlobalCommandPalette17 } from "@/pages/responsive/GlobalCommandPalette17";
import { OperationalStateOverlays } from "@/pages/responsive/OperationalStateOverlays";
import { SecuritySessionsPage } from "@/pages/security/SecuritySessionsPage";
import { SecretVaultPage } from "@/pages/vault/SecretVaultPage";
import { ThisMachineBackupPage } from "@/pages/machine/ThisMachineBackupPage";
// FACTORY_ANCHOR:ui_imports
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Textarea } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { api, type EmbedResponse, type HealthStatus, type InboundWebhookReceiptDto, type PlatformMeta } from "@/lib/api";

const NAV_VIEW_TO_TAB: Record<string, string> = {
  security: "security",
  overview: "overview",
  "option-chain": "chain",
  approvals: "action-center",
  risk: "rms",
  tasks: "pipeline",
  "strategy-lab": "strategy-lab",
  journal: "journal",
  ml: "ml",
  promotions: "lifecycle",
  tax: "tax",
  screener: "screener",
  "12": "screener",
  symbols: "screener",
  analytics: "analytics",
  machine: "machine",
  brokers: "brokers",
  vault: "vault",
  monitor: "monitor",
  "17": "monitor",
};
const TAB_TO_NAV_VIEW: Record<string, string> = Object.fromEntries(
  Object.entries(NAV_VIEW_TO_TAB).map(([view, tab]) => [tab, view]),
);

export function App() {
  return (
    <AuthProvider>
      <AppShell />
    </AuthProvider>
  );
}

function AppShell() {
  const {
    screenState,
    username: authUsername,
    me: authMe,
    vaultSealed,
    setVaultSealed,
    colorblindPalette: colorblind,
    lockoutSeconds,
    sessionExpiredModalOpen,
    setSessionExpiredModalOpen,
    setLockoutSeconds,
    toggleColorblindPalette,
    refreshAuth,
    lockNow,
    signOut,
    emergencyStopTriggered,
    triggerEmergencyStop,
  } = useAuth();
  const [dark, setDark] = useState<boolean>(() => {
    try {
      return localStorage.getItem("theme") !== "light";
    } catch {
      return true;
    }
  });
  const [meta, setMeta] = useState<PlatformMeta | null>(null);
  const [health, setHealth] = useState<HealthStatus | null>(null);
  const [activeTab, setActiveTab] = useState<string>(() => {
    if (typeof window === "undefined") return "overview";
    const path = window.location.pathname;
    if (path === "/brokers" || path.startsWith("/brokers/")) return "brokers";
    const params = new URLSearchParams(window.location.search);
    if (params.has("connected") || params.has("oauth_error")) return "brokers";
    return "overview";
  });
  const [brokerOAuthNotice] = useState<{
    connectedSlug?: string;
    error?: string;
  } | null>(() => {
    if (typeof window === "undefined") return null;
    const params = new URLSearchParams(window.location.search);
    const connected = params.get("connected");
    if (connected) return { connectedSlug: connected };
    const oauthError = params.get("oauth_error");
    if (oauthError) return { error: oauthError };
    return null;
  });
  const [totalItems, setTotalItems] = useState(0);
  const [reloadToken, setReloadToken] = useState(0);
  const [models, setModels] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [isOnline, setIsOnline] = useState<boolean>(() =>
    typeof navigator === "undefined" ? true : navigator.onLine,
  );
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [showWebhookDrawer, setShowWebhookDrawer] = useState(false);
  const [webhookReceipts, setWebhookReceipts] = useState<InboundWebhookReceiptDto[] | undefined>(
    undefined,
  );
  const [railCompact, setRailCompact] = useState(false);
  const [mobileDrawerOpen, setMobileDrawerOpen] = useState(false);
  const [alertCount, setAlertCount] = useState(0);

  // ML state
  const [mlTextA, setMlTextA] = useState("rust docker vector database");
  const [mlTextB, setMlTextB] = useState("containerized rust postgres pgvector");
  const [embedA, setEmbedA] = useState<EmbedResponse | null>(null);
  const [similarity, setSimilarity] = useState<number | null>(null);

  // API & metrics preview
  const [openApiPreview, setOpenApiPreview] = useState<string>("");
  const [metricsPreview, setMetricsPreview] = useState<string>("");

  const notify = useCallback((msg: string) => {
    setToast(msg);
  }, []);

  useEffect(() => {
    if (!showWebhookDrawer || screenState !== "authenticated") return;
    let cancelled = false;
    api
      .inboundWebhookLog(25)
      .then((receipts) => {
        if (!cancelled) {
          setWebhookReceipts(receipts);
        }
      })
      .catch(() => {
        // Keep previous or default receipts if the log request fails transiently.
      });
    return () => {
      cancelled = true;
    };
  }, [showWebhookDrawer, screenState]);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(null), 4000);
    return () => window.clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    const metaTheme = document.querySelector('meta[name="theme-color"]');
    if (metaTheme) {
      metaTheme.setAttribute("content", dark ? "#0a0b0d" : "#ffffff");
    }
    try {
      localStorage.setItem("theme", dark ? "dark" : "light");
    } catch {
      // Ignore storage errors (private browsing / strict policies).
    }
  }, [dark]);

  useEffect(() => {
    if (typeof window === "undefined" || !brokerOAuthNotice) return;
    const url = new URL(window.location.href);
    if (url.searchParams.has("connected") || url.searchParams.has("oauth_error")) {
      url.searchParams.delete("connected");
      url.searchParams.delete("oauth_error");
      window.history.replaceState({}, "", url.pathname + url.search + url.hash);
    }
  }, [brokerOAuthNotice]);

  const mapNavViewToTab = useCallback((viewId: string) => {
    setActiveTab(NAV_VIEW_TO_TAB[viewId] ?? "overview");
  }, []);

  // Live stream: pushes header snapshots to Home/SafetyHeader and trips the 0 ms kill latch.
  useEffect(() => {
    if (screenState !== "authenticated") return;
    void api
      .headerSnapshot()
      .then((snap) => {
        setAlertCount(snap.unacked_p0_count + snap.unacked_p1_count + snap.pending_approvals_count);
        window.dispatchEvent(new CustomEvent(HEADER_SNAPSHOT_EVENT, { detail: snap }));
      })
      .catch(() => {
        // Keep current alert count until stream reconnects.
      });
    void api
      .actionCenterOverview()
      .then((ov) => {
        const realCount =
          Number(ov.unread_urgent ?? 0) +
          Number(ov.unread_action ?? 0) +
          Number(ov.pending_approvals ?? 0);
        if (realCount > 0) setAlertCount(realCount);
      })
      .catch(() => {
        // Ignore if action-center overview is temporarily unavailable.
      });
    const client = new ConflatedStreamClient({
      topics: ["tf.kill.latch", "tf.alerts.ack", "tf.broker.health.*"],
      onSnapshot: (payload) => {
        const snap = payload as HeaderSnapshotDto;
        setAlertCount(snap.unacked_p0_count + snap.unacked_p1_count + snap.pending_approvals_count);
        window.dispatchEvent(new CustomEvent(HEADER_SNAPSHOT_EVENT, { detail: snap }));
      },
      onKill: () => {
        void api.headerSnapshot().then((snap) => {
          window.dispatchEvent(new CustomEvent(HEADER_SNAPSHOT_EVENT, { detail: snap }));
        });
      },
    });
    client.start();
    return () => client.stop();
  }, [screenState]);

  // Global keyboard chords (`Cmd/Ctrl+K` 17-View Command Palette, plus `g *` shortcuts).
  useEffect(() => {
    let awaitingG = false;
    let timer: number | undefined;
    const onKeyDown = (ev: KeyboardEvent) => {
      if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "k") {
        ev.preventDefault();
        setPaletteOpen((open) => !open);
        return;
      }
      if (ev.key === "Escape" && paletteOpen) {
        setPaletteOpen(false);
        return;
      }
      const target = ev.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }
      if (ev.key === "Escape") {
        setMobileDrawerOpen(false);
        return;
      }
      if (ev.shiftKey && ev.key.toLowerCase() === "c" && !ev.metaKey && !ev.ctrlKey && !ev.altKey) {
        setActiveTab("chain");
        return;
      }
      if (ev.key === "[" && !ev.metaKey && !ev.ctrlKey && !ev.altKey) {
        setRailCompact((c) => !c);
        return;
      }
      if (!awaitingG && ev.key.toLowerCase() === "g" && !ev.metaKey && !ev.ctrlKey && !ev.altKey) {
        awaitingG = true;
        window.clearTimeout(timer);
        timer = window.setTimeout(() => {
          awaitingG = false;
        }, 1000);
        return;
      }
      if (awaitingG) {
        awaitingG = false;
        window.clearTimeout(timer);
        const k = ev.key.toLowerCase();
        if (k === "1") setActiveTab("overview");
        else if (k === "2") setActiveTab("chain");
        else if (k === "3") setActiveTab("action-center");
        else if (k === "4") setActiveTab("rms");
        else if (k === "5") setActiveTab("positions");
        else if (k === "6") setActiveTab("strategy-lab");
        else if (k === "7") setActiveTab("journal");
        else if (k === "8") setActiveTab("ml");
        else if (k === "9") setActiveTab("lifecycle");
        else if (k === "0") setActiveTab("tax");
        else if (k === "m") setActiveTab("machine");
        else if (k === "k") setActiveTab("security");
        else if (k === "v") setActiveTab("vault");
        else if (k === "b") setActiveTab("brokers");
        else if (k === "l") setActiveTab("monitor");
        else if (k === "h") setActiveTab("overview");
        else if (k === "c") setActiveTab("chain");
        else if (k === "a") setActiveTab("action-center");
        else if (k === "r") setActiveTab("rms");
        else if (k === "d") setActiveTab("pipeline");
        else if (k === "p") setActiveTab("lifecycle");
        else if (k === "s") setActiveTab("screener");
        else if (k === "n") setActiveTab("analytics");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.clearTimeout(timer);
    };
  }, [paletteOpen]);

  const refresh = useCallback(async () => {
    if (screenState !== "authenticated") return;
    setLoading(true);
    setError(null);
    try {
      const [mRes, hRes, modRes] = await Promise.allSettled([
        api.meta(),
        api.readyz(),
        api.listModels(),
      ]);
      const warnings: string[] = [];
      if (mRes.status === "fulfilled") {
        setMeta(mRes.value);
        document.title = `${mRes.value.project_name} — ${mRes.value.services.ui}`;
      } else {
        warnings.push("platform metadata");
      }
      if (hRes.status === "fulfilled") {
        setHealth(hRes.value);
      } else {
        warnings.push("readiness checks");
      }
      if (modRes.status === "fulfilled") {
        setModels(modRes.value.models);
      } else {
        warnings.push("ml-service");
      }
      if (warnings.length > 0) {
        setError(`Degraded services (still signed in): ${warnings.join(", ")}`);
      }
      setReloadToken((n) => n + 1);
    } finally {
      setLoading(false);
    }
  }, [screenState]);

  const handleLogout = async () => {
    await signOut();
  };

  useEffect(() => {
    if (screenState === "authenticated") {
      void refresh();
    }
  }, [refresh, screenState]);

  useEffect(() => {
    const onOnline = () => setIsOnline(true);
    const onOffline = () => setIsOnline(false);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  }, []);

  const handleRunMl = async () => {
    setError(null);
    try {
      const [a, b] = await Promise.all([
        api.embed(mlTextA, models[0]),
        api.embed(mlTextB, models[0]),
      ]);
      setEmbedA(a);
      const sim = await api.similarity(a.embedding, b.embedding);
      setSimilarity(sim.cosine_similarity);
      notify(`Computed similarity (${sim.cosine_similarity.toFixed(4)}).`);
    } catch (err) {
      setError(err instanceof Error ? err.message : "ML flow failed");
    }
  };

  const handleLoadOpenApi = async (path: "/openapi.json" | "/openapi/ml.json") => {
    setError(null);
    try {
      const doc = await api.openApi(path);
      setOpenApiPreview(JSON.stringify(doc, null, 2));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to fetch OpenAPI spec");
    }
  };

  const handleLoadMetrics = async () => {
    setError(null);
    try {
      setMetricsPreview(await api.metricsText());
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to fetch metrics");
    }
  };

  const projectName = meta?.project_name ?? "truefill";

  if (screenState === "checking") {
    return (
      <div className="flex min-h-screen items-center justify-center bg-background p-4 text-foreground">
        <Card className="w-full max-w-sm">
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Box className="h-5 w-5" />
              Checking session...
            </CardTitle>
            <CardDescription>Connecting securely to the platform gateway.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <Skeleton className="h-4 w-3/4" />
            <Skeleton className="h-4 w-1/2" />
            <Skeleton className="h-9 w-full" />
          </CardContent>
        </Card>
      </div>
    );
  }

  if (screenState === "setup_required") {
    return (
      <OwnerSetupPage
        onComplete={() => {
          void refreshAuth();
        }}
      />
    );
  }

  if (screenState === "signed_out") {
    return (
      <LoginPage
        vaultSealed={vaultSealed}
        lockoutSeconds={lockoutSeconds}
        onLockout={(secs) => setLockoutSeconds(secs)}
        onSignedIn={() => {
          void refreshAuth();
        }}
      />
    );
  }

  if (screenState === "idle_locked") {
    return (
      <IdleLockPage
        username={authUsername}
        emergencyStopped={emergencyStopTriggered}
        onEmergencyStop={() => void triggerEmergencyStop()}
        onUnlock={() => {
          void refreshAuth();
        }}
        onSignOut={() => void signOut()}
      />
    );
  }

  return (
    <div
      data-colorblind={colorblind ? "okabe-ito" : "standard"}
      className="min-h-screen bg-background text-foreground"
    >
      <SafetyHeaderErrorBoundary>
        <SafetyHeader
          live
          screenLockedLabel={null}
          onOpenAlerts={() => setActiveTab("action-center")}
          onOpenSearch={() => setPaletteOpen(true)}
          onOpenMobileMenu={() => setMobileDrawerOpen(true)}
          colorblind={colorblind}
          onToggleColorblind={toggleColorblindPalette}
          onRefresh={() => void refresh()}
          refreshing={loading}
          onLockScreen={() => void lockNow()}
          dark={dark}
          onToggleTheme={() => setDark((d) => !d)}
          username={authUsername}
          onSignOut={() => void handleLogout()}
        />
      </SafetyHeaderErrorBoundary>
      {mobileDrawerOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Navigation menu"
          data-testid="mobile-sidebar-drawer"
          className="fixed inset-0 z-[60] flex lg:hidden"
        >
          <div
            className="fixed inset-0 bg-black/65 backdrop-blur-[1px]"
            onClick={() => setMobileDrawerOpen(false)}
            aria-hidden="true"
          />
          <div className="relative z-10 flex h-full w-[260px] max-w-[85vw] flex-col border-r border-[#232730] bg-[#0E1014] shadow-2xl">
            <div className="flex h-[54px] shrink-0 items-center justify-between border-b border-[#232730] px-3.5">
              <span className="text-sm font-bold tracking-tight text-[#F3F5F8]">
                {projectName}
              </span>
              <button
                type="button"
                aria-label="Close navigation menu"
                onClick={() => setMobileDrawerOpen(false)}
                className="flex h-8 w-8 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto">
              <SidebarNav
                inDrawer
                activeView={TAB_TO_NAV_VIEW[activeTab] ?? "overview"}
                onSelect={(id) => {
                  mapNavViewToTab(id);
                  setMobileDrawerOpen(false);
                }}
              />
            </div>
            <div className="flex shrink-0 items-center justify-between border-t border-[#232730] px-3 py-2.5">
              <span className="truncate text-xs text-[#A0A8B8]">{authUsername}</span>
              <button
                type="button"
                onClick={() => {
                  setMobileDrawerOpen(false);
                  void handleLogout();
                }}
                className="rounded-md border border-[#232730] bg-[#181B22] px-2.5 py-1 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
              >
                Sign out
              </button>
            </div>
          </div>
        </div>
      )}
      <SessionExpiredReAuthModal
        open={sessionExpiredModalOpen}
        username={authUsername}
        onRestored={() => {
          setSessionExpiredModalOpen(false);
          void refreshAuth();
        }}
        onSignOut={() => void signOut()}
      />
      <GlobalCommandPalette17
        open={paletteOpen}
        colorblindPalette={colorblind}
        onSelectView={mapNavViewToTab}
        onToggleColorblind={toggleColorblindPalette}
        onClose={() => setPaletteOpen(false)}
      />

      <div className="flex min-h-[calc(100vh-84px)] w-full">
        <aside className="hidden shrink-0 lg:block" aria-label="Views">
          <SidebarNav
            activeView={TAB_TO_NAV_VIEW[activeTab] ?? "overview"}
            onSelect={mapNavViewToTab}
            compact={railCompact}
            onToggleCompact={() => setRailCompact((c) => !c)}
          />
        </aside>
        <div className="flex min-w-0 flex-1 flex-col">
          <main className="mx-auto w-full max-w-[1440px] flex-1 space-y-5 px-4 py-5 pb-24 sm:px-6 lg:pb-6">
        <OperationalStateOverlays
          offline={!isOnline}
          showWebhookAuditDrawer={showWebhookDrawer}
          webhookReceipts={webhookReceipts}
          onCloseWebhookDrawer={() => setShowWebhookDrawer(false)}
        />
        {toast && (
          <div
            role="status"
            aria-live="polite"
            className="flex items-center justify-between rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-4 py-2.5 text-sm text-emerald-700 dark:text-emerald-300"
          >
            <span>{toast}</span>
            <Button
              size="sm"
              variant="ghost"
              aria-label="Dismiss notification"
              onClick={() => setToast(null)}
            >
              <X className="h-3.5 w-3.5" />
            </Button>
          </div>
        )}
        {error && (
          <Alert variant="destructive">
            <AlertTitle>Operation Error</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}

        <Tabs value={activeTab} onValueChange={setActiveTab}>
          <TabsList className="sr-only">
            <TabsTrigger value="overview">
              <Activity className="h-4 w-4" /> Overview
            </TabsTrigger>
            <TabsTrigger value="action-center">
              <ShieldAlert className="h-4 w-4" /> Approvals &amp; Alerts
            </TabsTrigger>
            <TabsTrigger value="rms">
              <SlidersHorizontal className="h-4 w-4" /> Risk &amp; Rules
            </TabsTrigger>
            <TabsTrigger value="risk-top20">
              <SlidersHorizontal className="h-4 w-4" /> Top-20 &amp; Pre-Market
            </TabsTrigger>
            <TabsTrigger value="lifecycle">
              <Award className="h-4 w-4" /> Live Promotions
            </TabsTrigger>
            <TabsTrigger value="strategy-lab">
              <FlaskConical className="h-4 w-4" /> Strategy Discovery
            </TabsTrigger>
            <TabsTrigger value="journal">
              <BookOpen className="h-4 w-4" /> Trade Journal
            </TabsTrigger>
            <TabsTrigger value="brokers">
              <Wifi className="h-4 w-4" /> Broker Hub
            </TabsTrigger>
            <TabsTrigger value="chain">
              <Layers className="h-4 w-4" /> Option Chain
            </TabsTrigger>
            <TabsTrigger value="pipeline">
              <Clock className="h-4 w-4" /> Daily Tasks &amp; Storage
            </TabsTrigger>
            <TabsTrigger value="screener">
              <Compass className="h-4 w-4" /> Symbol Picker
            </TabsTrigger>
            <TabsTrigger value="analytics">
              <BarChart3 className="h-4 w-4" /> Data Analytics
            </TabsTrigger>
            <TabsTrigger value="items">
              <Database className="h-4 w-4" /> Items ({totalItems})
            </TabsTrigger>
            <TabsTrigger value="jobs">
              <Clock className="h-4 w-4" /> Jobs
            </TabsTrigger>
            <TabsTrigger value="storage">
              <HardDrive className="h-4 w-4" /> Storage
            </TabsTrigger>
            <TabsTrigger value="ml">
              <Brain className="h-4 w-4" /> AI &amp; Market Mood
            </TabsTrigger>
            <TabsTrigger value="tax">
              <ReceiptIndianRupee className="h-4 w-4" /> Tax &amp; ITR
            </TabsTrigger>
            <TabsTrigger value="local-ai">
              <Brain className="h-4 w-4" /> Local AI Engine
            </TabsTrigger>
            <TabsTrigger value="security">
              <Lock className="h-4 w-4" /> Auth &amp; Security
            </TabsTrigger>
            <TabsTrigger value="vault">
              <ShieldAlert className="h-4 w-4" /> Secret Vault
            </TabsTrigger>
            <TabsTrigger value="monitor">
              <Terminal className="h-4 w-4" /> Logs &amp; Monitor
            </TabsTrigger>
            <TabsTrigger value="api">
              <FileCode2 className="h-4 w-4" /> API &amp; Metrics
            </TabsTrigger>
            <TabsTrigger value="design">
              <Palette className="h-4 w-4" /> Design System
            </TabsTrigger>
            <TabsTrigger value="studio">
              <Wand2 className="h-4 w-4" /> Factory Studio
            </TabsTrigger>
            {/* FACTORY_ANCHOR:ui_tabs */}
          </TabsList>

          <TabsContent value="overview" className="space-y-6">
            <RouteErrorBoundary label="Home" resetKey={activeTab}>
              <HomePage onNavigate={mapNavViewToTab} onToast={setToast} />
            </RouteErrorBoundary>
          </TabsContent>

          <TabsContent value="action-center" className="space-y-4">
            <div className="flex justify-end">
              <Button
                variant="outline"
                size="sm"
                onClick={() => setShowWebhookDrawer((open) => !open)}
              >
                {showWebhookDrawer ? "Hide Inbound Webhook Audit" : "Inbound Webhook Audit Log"}
              </Button>
            </div>
            <ActionCenterView
              liveMode={screenState === "authenticated"}
              onNotify={notify}
              onOpenResumeChecklist={() => setActiveTab("overview")}
            />
          </TabsContent>

          <TabsContent value="rms">
            <RiskRulesPage onNotify={notify} />
          </TabsContent>

          <TabsContent value="risk-top20">
            <RiskTop20RulesView />
          </TabsContent>

          <TabsContent value="lifecycle">
            <LifecycleMatrixView onNotify={notify} />
          </TabsContent>

          <TabsContent value="strategy-lab">
            <StrategyLab liveMode={true} colorblindPalette={colorblind} onNotify={notify} />
          </TabsContent>

          <TabsContent value="journal" className="space-y-6">
            <DecisionReplay liveMode={true} onNotify={notify} />
          </TabsContent>

          <TabsContent value="brokers" className="space-y-6">
            <BrokerHubPage
              liveMode={true}
              oauthCallbackNotice={brokerOAuthNotice}
              onNavigateView={mapNavViewToTab}
              onNotify={notify}
            />
            <BrokerFeedHealth onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="chain">
            <RouteErrorBoundary label="Option Chain" resetKey={activeTab}>
              <L5OptionChain
                onError={setError}
                onOpenApprovals={() => setActiveTab("action-center")}
              />
            </RouteErrorBoundary>
          </TabsContent>

          <TabsContent value="pipeline">
            <JobsPipeline onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="screener" className="space-y-6">
            <ScreenerUniverse onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="analytics" className="space-y-6">
            <DataAnalytics onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="items">
            <ItemsView
              onTotalChange={setTotalItems}
              onError={setError}
              onNotify={notify}
              reloadToken={reloadToken}
            />
          </TabsContent>

          <TabsContent value="jobs">
            <JobsView onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="storage">
            <StorageView onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="ml" className="space-y-6">
            <MlRegimeAutoFactory
              onNotify={notify}
              onNavigateToMachine={() => setActiveTab("local-ai")}
              onNavigateToDiscovery={() => setActiveTab("strategy-lab")}
            />
            <details className="rounded-lg border p-3">
              <summary className="cursor-pointer text-xs font-medium text-muted-foreground">
                Developer Diagnostics: Text Similarity Utility
              </summary>
              <div className="mt-3">
                <Card>
                  <CardHeader>
                    <CardTitle>Embeddings &amp; Cosine Similarity</CardTitle>
                    <CardDescription>
                      Executes pure-Rust inference flows through <code>/ml/api/v1/embed</code> and{" "}
                      <code>/ml/api/v1/similarity</code>.
                    </CardDescription>
                  </CardHeader>
                  <CardContent className="space-y-4">
                    <div className="grid gap-4 md:grid-cols-2">
                      <div className="space-y-1.5">
                        <Label htmlFor="ml-a">Text A</Label>
                        <Textarea
                          id="ml-a"
                          value={mlTextA}
                          onChange={(e) => setMlTextA(e.target.value)}
                        />
                      </div>
                      <div className="space-y-1.5">
                        <Label htmlFor="ml-b">Text B</Label>
                        <Textarea
                          id="ml-b"
                          value={mlTextB}
                          onChange={(e) => setMlTextB(e.target.value)}
                        />
                      </div>
                    </div>
                    <Button onClick={() => void handleRunMl()}>
                      <Brain className="h-4 w-4" /> Compute Embeddings &amp; Similarity
                    </Button>

                    {similarity !== null && (
                      <div className="space-y-4 rounded-lg border p-4">
                        <div className="flex items-center justify-between">
                          <span className="text-sm font-medium">Cosine Similarity Score</span>
                          <Badge variant="default" className="font-mono text-sm">
                            {similarity.toFixed(4)}
                          </Badge>
                        </div>
                        {embedA && (
                          <div className="space-y-2">
                            <p className="text-xs text-muted-foreground">
                              Vector A ({embedA.dimension}d, model: {embedA.model})
                            </p>
                            <div className="grid grid-cols-8 gap-1.5 sm:grid-cols-16">
                              {embedA.embedding.map((val, idx) => (
                                <div key={idx} className="flex flex-col items-center gap-1">
                                  <div className="flex h-16 w-full items-end rounded bg-muted p-0.5">
                                    <div
                                      className={`w-full rounded-xs ${val >= 0 ? "bg-primary" : "bg-destructive"}`}
                                      style={{ height: `${Math.min(100, Math.abs(val) * 140)}%` }}
                                    />
                                  </div>
                                  <span className="font-mono text-[10px] text-muted-foreground">
                                    {idx}
                                  </span>
                                </div>
                              ))}
                            </div>
                          </div>
                        )}
                      </div>
                    )}
                  </CardContent>
                </Card>
              </div>
            </details>
          </TabsContent>

          <TabsContent value="tax">
            <ItrTaxDesk onNotify={notify} />
          </TabsContent>

          <TabsContent value="local-ai">
            <LocalAiEnginePanel onNotify={notify} />
          </TabsContent>

          <TabsContent value="machine">
            <RouteErrorBoundary label="This Machine & Backup" resetKey={activeTab}>
              <ThisMachineBackupPage onNotify={notify} />
            </RouteErrorBoundary>
          </TabsContent>

          <TabsContent value="security">
            <SecuritySessionsPage
              username={authUsername}
              liveMode={true}
              needsTotpRepair={Boolean(authMe?.needs_totp_repair)}
              failedLogins7d={authMe?.failed_logins_7d ?? 0}
              idleLockMinutes={authMe?.idle_lock_minutes ?? 15}
              maxSessionHours={authMe?.max_session_hours ?? 12}
              colorblindPalette={colorblind}
              onToggleColorblind={toggleColorblindPalette}
              onNotify={notify}
            />
          </TabsContent>

          <TabsContent value="vault">
            <SecretVaultPage
              liveMode={true}
              onNotify={notify}
              onOpenBrokerHub={() => setActiveTab("brokers")}
              onVaultSealChange={setVaultSealed}
            />
          </TabsContent>

          <TabsContent value="monitor">
            <LogsMonitorPage liveMode={true} onNotify={notify} />
          </TabsContent>

          <TabsContent value="api" className="space-y-6">
            <Card>
              <CardHeader>
                <CardTitle>OpenAPI 3.1 Contracts &amp; Prometheus Metrics</CardTitle>
                <CardDescription>
                  Inspect live machine-readable specs from the running microservices.
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-4">
                <div className="flex flex-wrap gap-2">
                  <Button variant="outline" onClick={() => void handleLoadOpenApi("/openapi.json")}>
                    Load API Gateway OpenAPI
                  </Button>
                  <Button
                    variant="outline"
                    onClick={() => void handleLoadOpenApi("/openapi/ml.json")}
                  >
                    Load ML Service OpenAPI
                  </Button>
                  <Button variant="outline" onClick={() => void handleLoadMetrics()}>
                    Load /metrics
                  </Button>
                </div>
                {openApiPreview && (
                  <pre className="max-h-96 overflow-auto rounded-lg border bg-muted p-4 font-mono text-xs">
                    {openApiPreview}
                  </pre>
                )}
                {metricsPreview && (
                  <pre className="max-h-72 overflow-auto rounded-lg border bg-muted p-4 font-mono text-xs">
                    {metricsPreview}
                  </pre>
                )}
              </CardContent>
            </Card>
          </TabsContent>

          <TabsContent value="design">
            <DesignSystemView dark={dark} onToggleDark={setDark} />
          </TabsContent>


          <TabsContent value="studio">
            <FactoryStudioView health={health} />
          </TabsContent>
          {/* FACTORY_ANCHOR:ui_tab_contents */}
        </Tabs>
      </main>
          <AppFooter
            projectName={projectName}
            environment={meta?.environment ?? "dev"}
            healthStatus={health?.status ?? "loading"}
            activeLabel={
              SEVENTEEN_VIEW_NAV.find((n) => n.id === (TAB_TO_NAV_VIEW[activeTab] ?? "overview"))
                ?.label ?? "Home"
            }
            activeShortcut={
              SEVENTEEN_VIEW_NAV.find((n) => n.id === (TAB_TO_NAV_VIEW[activeTab] ?? "overview"))
                ?.shortcut ?? "g h"
            }
          />
        </div>
      </div>
      <MobileBottomNav
        activeTab={activeTab}
        alertCount={alertCount}
        onSelectTab={(id) => {
          if (id === "alerts") setActiveTab("action-center");
          else if (id === "overview" || id === "action-center") setActiveTab(id);
          else mapNavViewToTab(id);
        }}
      />
    </div>
  );
}
