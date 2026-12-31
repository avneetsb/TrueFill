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
  LogOut,
  Moon,
  Palette,
  ReceiptIndianRupee,
  RefreshCw,
  Search,
  ShieldAlert,
  SlidersHorizontal,
  Sun,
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
import { SafetyHeaderErrorBoundary } from "@/shell/ErrorBoundaries";
import { SafetyHeader } from "@/shell/SafetyHeader";
import { ActionCenterView } from "@/views/ActionCenterView";
import {
  Coverage5YrAndWsLanesPanel,
  ScreenerExclusionsPanel,
} from "@/views/AnalyticsExclusionsTaxPanels";
import { BrokerFeedHealth } from "@/views/BrokerFeedHealth";
import { DataAnalytics } from "@/views/DataAnalytics";
import { DecisionReplay } from "@/views/DecisionReplay";
import { ItrTaxDesk } from "@/views/ItrTaxDesk";
import { JobsPipeline } from "@/views/JobsPipeline";
import { JournalPermutationsPanel } from "@/views/JournalPermutationsPanel";
import { L5OptionChain } from "@/views/L5OptionChain";
import { LifecycleMatrixView } from "@/views/LifecycleMatrixView";
import { LocalAiEnginePanel } from "@/views/LocalAiEnginePanel";
import { MlRegimeAutoFactory } from "@/views/MlRegimeAutoFactory";
import { RiskTop20RulesView } from "@/views/RiskTop20RulesView";
import { RmsPolicyView } from "@/views/RmsPolicyView";
import { ScreenerUniverse } from "@/views/ScreenerUniverse";
import { StrategyLab } from "@/views/StrategyLab";
import { BrokerHubPage } from "@/pages/brokers/BrokerHubPage";
import { LogsMonitorPage } from "@/pages/monitor/LogsMonitorPage";
import { GlobalCommandPalette17 } from "@/pages/responsive/GlobalCommandPalette17";
import { OperationalStateOverlays } from "@/pages/responsive/OperationalStateOverlays";
import { SecuritySessionsPage } from "@/pages/security/SecuritySessionsPage";
import { SecretVaultPage } from "@/pages/vault/SecretVaultPage";
// FACTORY_ANCHOR:ui_imports
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { api, type EmbedResponse, type HealthStatus, type PlatformMeta } from "@/lib/api";

function hasSessionHintCookie(): boolean {
  if (typeof document === "undefined") return false;
  return /(?:^|;\s*)(?:app_csrf|tf_csrf)=[^;]+/.test(document.cookie);
}

export function App() {
  const [dark, setDark] = useState<boolean>(() => {
    try {
      return localStorage.getItem("theme") !== "light";
    } catch {
      return true;
    }
  });
  const [authedUser, setAuthedUser] = useState<string | null>(null);
  const [authChecked, setAuthChecked] = useState(false);
  const [signingIn, setSigningIn] = useState(false);
  const [loginUser, setLoginUser] = useState("");
  const [loginPass, setLoginPass] = useState("");
  const [meta, setMeta] = useState<PlatformMeta | null>(null);
  const [health, setHealth] = useState<HealthStatus | null>(null);
  const [activeTab, setActiveTab] = useState<string>("overview");
  const [totalItems, setTotalItems] = useState(0);
  const [reloadToken, setReloadToken] = useState(0);
  const [models, setModels] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [isOnline, setIsOnline] = useState<boolean>(() =>
    typeof navigator === "undefined" ? true : navigator.onLine,
  );
  const [colorblind, setColorblind] = useState<boolean>(() => {
    try {
      return localStorage.getItem("colorblind") === "okabe-ito";
    } catch {
      return false;
    }
  });
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [showWebhookDrawer, setShowWebhookDrawer] = useState(false);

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
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(null), 4000);
    return () => window.clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    const metaTheme = document.querySelector('meta[name="theme-color"]');
    if (metaTheme) {
      metaTheme.setAttribute("content", dark ? "#09090b" : "#ffffff");
    }
    try {
      localStorage.setItem("theme", dark ? "dark" : "light");
    } catch {
      // Ignore storage errors (private browsing / strict policies).
    }
  }, [dark]);

  useEffect(() => {
    const onUnauthorized = () => {
      setAuthedUser(null);
      setError("Your session expired. Please sign in again.");
    };
    window.addEventListener("app:unauthorized", onUnauthorized);
    return () => window.removeEventListener("app:unauthorized", onUnauthorized);
  }, []);

  useEffect(() => {
    try {
      localStorage.setItem("colorblind", colorblind ? "okabe-ito" : "standard");
    } catch {
      // Ignore storage errors (private browsing / strict policies).
    }
  }, [colorblind]);

  const mapNavViewToTab = useCallback((viewId: string) => {
    const map: Record<string, string> = {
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
      analytics: "analytics",
      machine: "storage",
      brokers: "brokers",
      vault: "vault",
      monitor: "monitor",
    };
    setActiveTab(map[viewId] ?? "overview");
  }, []);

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
        if (k === "6") setActiveTab("strategy-lab");
        else if (k === "7") setActiveTab("journal");
        else if (k === "8") setActiveTab("ml");
        else if (k === "0") setActiveTab("tax");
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

  const refresh = useCallback(async (forceAuthProbe = false) => {
    if (!forceAuthProbe && !hasSessionHintCookie()) {
      setAuthedUser(null);
      setAuthChecked(true);
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const me = await api.me();
      setAuthedUser(me.subject);
      setAuthChecked(true);
    } catch (err) {
      setAuthedUser(null);
      setAuthChecked(true);
      const msg = err instanceof Error ? err.message : "Authentication required";
      if (!msg.toLowerCase().includes("authentication") && !msg.includes("401")) {
        setError(msg);
      }
      setLoading(false);
      return;
    }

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
  }, []);

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSigningIn(true);
    try {
      const res = await api.login(loginUser, loginPass);
      setAuthedUser(res.subject);
      setLoginPass("");
      await refresh(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Invalid credentials");
    } finally {
      setSigningIn(false);
    }
  };

  const handleLogout = async () => {
    await api.logout();
    setAuthedUser(null);
  };

  useEffect(() => {
    void refresh();
  }, [refresh]);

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

  if (!authChecked) {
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

  if (!authedUser) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-background p-4 text-foreground">
        <Card className="w-full max-w-sm">
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Lock className="h-5 w-5" />
              Owner Sign In
            </CardTitle>
            <CardDescription>
              Protected by single-owner <code>app-auth</code> session cookies.
            </CardDescription>
          </CardHeader>
          <CardContent>
            {error && (
              <Alert variant="destructive" className="mb-4">
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            <form onSubmit={(e) => void handleLogin(e)} className="space-y-4">
              <div className="space-y-1.5">
                <Label htmlFor="login-user">Username</Label>
                <Input
                  id="login-user"
                  value={loginUser}
                  onChange={(e) => setLoginUser(e.target.value)}
                  placeholder="OWNER_USERNAME from .env"
                  autoComplete="username"
                  required
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="login-pass">Password</Label>
                <Input
                  id="login-pass"
                  type="password"
                  value={loginPass}
                  onChange={(e) => setLoginPass(e.target.value)}
                  placeholder="OWNER_PASSWORD from .env"
                  autoComplete="current-password"
                  required
                />
              </div>
              <Button type="submit" disabled={signingIn} className="w-full">
                {signingIn ? "Signing in..." : "Sign In"}
              </Button>
            </form>
          </CardContent>
        </Card>
      </div>
    );
  }

  return (
    <div
      data-colorblind={colorblind ? "okabe-ito" : "standard"}
      className="min-h-screen bg-background text-foreground"
    >
      <SafetyHeaderErrorBoundary>
        <SafetyHeader />
      </SafetyHeaderErrorBoundary>
      <GlobalCommandPalette17
        open={paletteOpen}
        colorblindPalette={colorblind}
        onSelectView={mapNavViewToTab}
        onToggleColorblind={() => setColorblind((c) => !c)}
        onClose={() => setPaletteOpen(false)}
      />
      <header className="sticky top-12 z-40 border-b bg-background/95 backdrop-blur">
        <div className="mx-auto flex h-14 max-w-6xl items-center justify-between px-4 sm:px-6">
          <div className="flex items-center gap-3">
            <Box className="h-5 w-5" />
            <span className="font-semibold tracking-tight">{projectName}</span>
            <Badge variant="secondary">{meta?.environment ?? "dev"}</Badge>
            <Badge variant={health?.status === "ok" ? "success" : "warning"}>
              {health?.status ?? "loading"}
            </Badge>
          </div>
          <div className="flex items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              aria-label="Open command search"
              onClick={() => setPaletteOpen(true)}
            >
              <Search className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Search (⌘K)</span>
            </Button>
            <Button
              variant="outline"
              size="sm"
              aria-label="Toggle colorblind palette"
              onClick={() => setColorblind((c) => !c)}
            >
              <Palette className="h-3.5 w-3.5" />
              <span className="hidden md:inline">{colorblind ? "Okabe-Ito" : "Standard"}</span>
            </Button>
            <Button
              variant="outline"
              size="sm"
              aria-label="Refresh console data"
              onClick={() => void refresh(true)}
              disabled={loading}
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
              Refresh
            </Button>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Toggle theme"
              onClick={() => setDark((d) => !d)}
            >
              {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              aria-label="Sign out"
              onClick={() => void handleLogout()}
            >
              <LogOut className="h-3.5 w-3.5" />
              {authedUser}
            </Button>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-6xl space-y-6 px-4 py-6 sm:px-6">
        <OperationalStateOverlays
          offline={!isOnline}
          showWebhookAuditDrawer={showWebhookDrawer}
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
          <TabsList className="flex flex-wrap">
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
              <FlaskConical className="h-4 w-4" /> Strategy Lab
            </TabsTrigger>
            <TabsTrigger value="journal">
              <BookOpen className="h-4 w-4" /> Trade Journal
            </TabsTrigger>
            <TabsTrigger value="brokers">
              <Wifi className="h-4 w-4" /> Broker Health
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
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
              {(health?.checks ?? []).map((chk) => (
                <Card key={chk.name}>
                  <CardHeader className="pb-2">
                    <CardDescription className="uppercase">{chk.name}</CardDescription>
                    <CardTitle className="flex items-center justify-between text-xl">
                      <span>{chk.ok ? "Ready" : "Down"}</span>
                      <Badge variant={chk.ok ? "success" : "destructive"}>
                        {chk.ok ? "OK" : "ERR"}
                      </Badge>
                    </CardTitle>
                  </CardHeader>
                  <CardContent>
                    <p className="text-xs text-muted-foreground">
                      {chk.detail ?? "Pooled & healthy"}
                    </p>
                  </CardContent>
                </Card>
              ))}
            </div>

            <div className="grid gap-6 md:grid-cols-2">
              <Card>
                <CardHeader>
                  <CardTitle>Dynamic Microservice Topology</CardTitle>
                  <CardDescription>
                    Container names derive automatically from <code>PROJECT_NAME</code> &amp;
                    service names.
                  </CardDescription>
                </CardHeader>
                <CardContent>
                  <Table>
                    <TableHeader>
                      <TableRow>
                        <TableHead>Role</TableHead>
                        <TableHead>Configured Name</TableHead>
                        <TableHead>Container</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {meta &&
                        Object.entries(meta.services).map(([role, name]) => (
                          <TableRow key={role}>
                            <TableCell className="font-medium">{role}</TableCell>
                            <TableCell className="font-mono text-xs">{name}</TableCell>
                            <TableCell className="font-mono text-xs text-muted-foreground">
                              {meta.project_name}-{name}
                            </TableCell>
                          </TableRow>
                        ))}
                    </TableBody>
                  </Table>
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <CardTitle>Registered ML Models</CardTitle>
                  <CardDescription>
                    Served by the isolated pure-Rust ML microservice.
                  </CardDescription>
                </CardHeader>
                <CardContent className="space-y-2">
                  {models.map((m) => (
                    <div
                      key={m}
                      className="flex items-center justify-between rounded-md border px-3 py-2 text-sm"
                    >
                      <span className="font-mono">{m}</span>
                      <Badge variant="success">Active</Badge>
                    </div>
                  ))}
                  {models.length === 0 && (
                    <p className="text-sm text-muted-foreground">No models loaded.</p>
                  )}
                </CardContent>
              </Card>
            </div>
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
            <ActionCenterView onNotify={notify} />
          </TabsContent>

          <TabsContent value="rms">
            <RmsPolicyView onNotify={notify} />
          </TabsContent>

          <TabsContent value="risk-top20">
            <RiskTop20RulesView />
          </TabsContent>

          <TabsContent value="lifecycle">
            <LifecycleMatrixView onNotify={notify} />
          </TabsContent>

          <TabsContent value="strategy-lab">
            <StrategyLab onNotify={notify} />
          </TabsContent>

          <TabsContent value="journal" className="space-y-6">
            <JournalPermutationsPanel />
            <DecisionReplay onNotify={notify} />
          </TabsContent>

          <TabsContent value="brokers" className="space-y-6">
            <BrokerHubPage onNotify={notify} />
            <BrokerFeedHealth onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="chain">
            <L5OptionChain onError={setError} />
          </TabsContent>

          <TabsContent value="pipeline">
            <JobsPipeline onError={setError} onNotify={notify} />
          </TabsContent>

          <TabsContent value="screener" className="space-y-6">
            <ScreenerUniverse onError={setError} onNotify={notify} />
            <ScreenerExclusionsPanel />
          </TabsContent>

          <TabsContent value="analytics" className="space-y-6">
            <Coverage5YrAndWsLanesPanel />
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
            <MlRegimeAutoFactory onNotify={notify} />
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
          </TabsContent>

          <TabsContent value="tax">
            <ItrTaxDesk onNotify={notify} />
          </TabsContent>

          <TabsContent value="local-ai">
            <LocalAiEnginePanel onNotify={notify} />
          </TabsContent>

          <TabsContent value="security">
            <SecuritySessionsPage
              colorblindPalette={colorblind}
              onToggleColorblind={() => setColorblind((c) => !c)}
            />
          </TabsContent>

          <TabsContent value="vault">
            <SecretVaultPage />
          </TabsContent>

          <TabsContent value="monitor">
            <LogsMonitorPage onNotify={notify} />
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
      <MobileBottomNav activeTab={activeTab} onSelectTab={setActiveTab} />
    </div>
  );
}
