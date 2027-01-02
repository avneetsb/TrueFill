import { useState } from "react";
import { BatteryCharging, CheckCircle2, Cpu, PlugZap, ShieldCheck, Terminal } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

export type LocalAiPreset = "splash" | "omlx" | "openai_compatible" | "disabled";

export interface LocalAiEnginePanelProps {
  initialPreset?: LocalAiPreset;
  initialBaseUrl?: string;
  initialModel?: string;
  initialReachable?: boolean;
  initialLoadedModels?: string[];
  onProbe?: (preset: LocalAiPreset, baseUrl: string) => Promise<{
    reachable: boolean;
    latency_ms: number;
    loaded_models: string[];
    detail: string;
  }>;
  onSave?: (cfg: {
    preset: LocalAiPreset;
    base_url: string;
    model: string;
    strip_thinking: boolean;
    strict_json_schema: boolean;
  }) => Promise<void> | void;
  onNotify?: (msg: string) => void;
}

const RECOMMENDED_TIERS = [
  {
    tier: "64 GB+ Mac (e.g., 128 GB M5 Max)",
    checkpoint: "mlx-community/Qwen3.6-35B-A3B-6bit",
    ram: "~28 GB",
    engine: "Splash (M3+ with DFlash2 drafter) or oMLX",
  },
  {
    tier: "36–63 GB Apple Silicon",
    checkpoint: "mlx-community/Qwen3.6-35B-A3B-4bit",
    ram: "~20 GB",
    engine: "Splash (M3+) or oMLX",
  },
  {
    tier: "16–35 GB Portable Mac",
    checkpoint: "mlx-community/Qwen3.5-9B-Instruct-4bit",
    ram: "~5.5 GB",
    engine: "oMLX (zero Docker RAM bloat)",
  },
];

const GUARDRAILED_JOBS = [
  {
    job: "Offline Strategy Rule Co-Pilot",
    guardrail: "Typed rule checker + 6-stage anti-overfit scorecard",
    fallback: "Seeded genetic rule evolution runs in pure Rust",
  },
  {
    job: "Daily & Weekly Trade Review",
    guardrail: "Verified Facts Shield rejects any altered rupee or trade ID",
    fallback: "Deterministic Rust summary always ships on time",
  },
  {
    job: "Exchange Circular Rule Drafts",
    guardrail: "Draft-only review queue requiring owner approval",
    fallback: "Pure-Rust PDF rule extractor remains active",
  },
];

export function ActiveLocalAiCallout({
  preset,
  model,
  reachable,
  baseUrl,
  ramGb,
  onConfigure,
}: {
  preset: LocalAiPreset;
  model: string;
  reachable: boolean;
  baseUrl?: string;
  ramGb?: number;
  onConfigure?: () => void;
}) {
  const label =
    preset === "splash"
      ? "Splash (Host Mac · $0)"
      : preset === "omlx"
        ? "oMLX (Host Mac · $0)"
        : preset === "openai_compatible"
          ? "Custom Local OpenAI ($0)"
          : "Pure-Rust Deterministic Mode";

  return (
    <div
      role="status"
      aria-label="Active Local AI Engine Callout"
      className="flex flex-wrap items-center justify-between gap-2 rounded-lg border bg-muted/30 px-4 py-3 text-sm"
    >
      <div className="flex flex-wrap items-center gap-2">
        <Cpu className="h-4 w-4 text-primary" />
        <span className="font-medium">Local AI Engine: {label}</span>
        {baseUrl && <span className="font-mono text-xs text-muted-foreground">{baseUrl}</span>}
        {preset !== "disabled" && <code className="font-mono text-xs">{model}</code>}
        {typeof ramGb === "number" && ramGb > 0 && (
          <Badge variant="outline">{ramGb} GB RAM</Badge>
        )}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Badge variant={reachable && preset !== "disabled" ? "success" : "secondary"}>
          {reachable && preset !== "disabled" ? "Connected on Host" : "Pure-Rust Fallback Ready"}
        </Badge>
        <Badge variant="outline">Off-Market Only · Zero Live Order Access</Badge>
        {onConfigure && (
          <button
            type="button"
            onClick={onConfigure}
            className="text-xs font-medium text-primary underline-offset-4 hover:underline"
          >
            Configure in This Machine →
          </button>
        )}
      </div>
    </div>
  );
}

export function LocalAiEnginePanel({
  initialPreset = "splash",
  initialBaseUrl = "http://127.0.0.1:8000/v1",
  initialModel = "mlx-community/Qwen3.6-35B-A3B-6bit",
  initialReachable = false,
  initialLoadedModels = [
    "mlx-community/Qwen3.6-35B-A3B-6bit",
    "mlx-community/Qwen3.6-35B-A3B-4bit",
    "mlx-community/Qwen3.5-9B-Instruct-4bit",
  ],
  onProbe,
  onSave,
  onNotify,
}: LocalAiEnginePanelProps) {
  const [preset, setPreset] = useState<LocalAiPreset>(initialPreset);
  const [baseUrl, setBaseUrl] = useState<string>(initialBaseUrl);
  const [model, setModel] = useState<string>(initialModel);
  const [loadedModels, setLoadedModels] = useState<string[]>(initialLoadedModels);
  const [reachable, setReachable] = useState<boolean>(initialReachable);
  const [probeMessage, setProbeMessage] = useState<string | null>(null);
  const [stripThinking, setStripThinking] = useState<boolean>(true);
  const [strictJsonSchema, setStrictJsonSchema] = useState<boolean>(true);
  const [busy, setBusy] = useState<boolean>(false);

  const handleTestConnection = async () => {
    setBusy(true);
    try {
      if (onProbe) {
        const res = await onProbe(preset, baseUrl);
        setReachable(res.reachable);
        if (res.loaded_models.length > 0) {
          setLoadedModels(res.loaded_models);
        }
        setProbeMessage(`${res.detail} (${res.latency_ms} ms)`);
      } else {
        setProbeMessage(
          preset === "disabled"
            ? "Local AI is Off — 100% pure-Rust deterministic mode active."
            : "Connection test routes strictly through the TrueFill server gateway.",
        );
      }
    } finally {
      setBusy(false);
    }
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    try {
      await onSave?.({
        preset,
        base_url: baseUrl,
        model,
        strip_thinking: stripThinking,
        strict_json_schema: strictJsonSchema,
      });
      onNotify?.("Saved local AI engine preferences.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-6">
      <ActiveLocalAiCallout preset={preset} model={model} reachable={reachable} />

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <PlugZap className="h-5 w-5" />
            Local AI Engine Setup (Splash &amp; oMLX · $0 On-Device)
          </CardTitle>
          <CardDescription>
            Connect TrueFill to a host-native Apple Silicon server with zero paid cloud keys and zero live trading access.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4" role="radiogroup" aria-label="Engine Preset Selector">
            {(
              [
                ["splash", "Splash (M3+ Fastest)"],
                ["omlx", "oMLX (All Macs)"],
                ["openai_compatible", "Custom OpenAI"],
                ["disabled", "Off (Pure Rust)"],
              ] as const
            ).map(([key, title]) => (
              <Button
                key={key}
                type="button"
                variant={preset === key ? "default" : "outline"}
                onClick={() => setPreset(key)}
              >
                {title}
              </Button>
            ))}
          </div>

          <form onSubmit={(e) => void handleSave(e)} className="grid gap-4 md:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="ai-base-url">Host Engine Endpoint URL</Label>
              <Input
                id="ai-base-url"
                value={baseUrl}
                disabled={preset === "disabled"}
                onChange={(e) => setBaseUrl(e.target.value)}
                placeholder="http://127.0.0.1:8000/v1"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="ai-model-select">Loaded Model (/v1/models)</Label>
              <select
                id="ai-model-select"
                disabled={preset === "disabled"}
                className="w-full rounded-md border bg-background px-3 py-2 font-mono text-xs"
                value={model}
                onChange={(e) => setModel(e.target.value)}
              >
                {loadedModels.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </div>

            <div className="flex flex-wrap items-center gap-4 text-xs md:col-span-2">
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={stripThinking}
                  onChange={(e) => setStripThinking(e.target.checked)}
                />
                <span>Strip hidden reasoning tags before JSON verification</span>
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={strictJsonSchema}
                  onChange={(e) => setStrictJsonSchema(e.target.checked)}
                />
                <span>Require strict JSON Schema responses</span>
              </label>
            </div>

            <div className="flex flex-wrap gap-2 md:col-span-2">
              <Button
                type="button"
                variant="outline"
                disabled={busy}
                onClick={() => void handleTestConnection()}
              >
                Test Connection
              </Button>
              <Button type="submit" disabled={busy}>
                <CheckCircle2 className="h-4 w-4" />
                Save Engine Settings
              </Button>
            </div>
          </form>

          {probeMessage && (
            <Alert>
              <AlertTitle>Connection Check</AlertTitle>
              <AlertDescription>{probeMessage}</AlertDescription>
            </Alert>
          )}

          <div className="grid gap-3 md:grid-cols-2">
            <div className="rounded-lg border bg-muted/20 p-3 text-xs">
              <div className="flex items-center gap-1.5 font-semibold">
                <ShieldCheck className="h-4 w-4 text-emerald-600" />
                Pure-Rust Fallback Always Armed
              </div>
              <p className="mt-1 text-muted-foreground">
                If Splash or oMLX is stopped, TrueFill seamlessly falls back to pure-Rust rule evolution, deterministic trade summaries, and PDF extraction with zero disruption.
              </p>
            </div>
            <div className="rounded-lg border bg-muted/20 p-3 text-xs">
              <div className="flex items-center gap-1.5 font-semibold">
                <BatteryCharging className="h-4 w-4 text-amber-600" />
                Battery &amp; Market-Hours Safety
              </div>
              <p className="mt-1 text-muted-foreground">
                Offline AI tasks automatically pause on battery power and never run during live market order execution.
              </p>
            </div>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <Terminal className="h-4 w-4" />
            Shared MLX Checkpoint Tiers &amp; Quick-Start Commands
          </CardTitle>
          <CardDescription>
            Splash and oMLX load the exact same local weights on disk so zero storage is duplicated.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Mac Memory Tier</TableHead>
                <TableHead>Shared MLX Checkpoint</TableHead>
                <TableHead>RAM</TableHead>
                <TableHead>Recommended Engine</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {RECOMMENDED_TIERS.map((row) => (
                <TableRow key={row.tier}>
                  <TableCell className="font-medium">{row.tier}</TableCell>
                  <TableCell className="font-mono text-xs">{row.checkpoint}</TableCell>
                  <TableCell className="font-mono text-xs">{row.ram}</TableCell>
                  <TableCell className="text-xs">{row.engine}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>

          <pre className="overflow-auto rounded-lg border bg-muted p-3 font-mono text-xs">
{`# Splash (M3+ with DFlash2 speculative decoding)
splash serve --model mlx-community/Qwen3.6-35B-A3B-6bit --drafter incoai/Qwen3.6-35B-A3B-DFlash2 --port 8000

# oMLX (All Apple Silicon Macs, reusing identical weights)
omlx serve --model mlx-community/Qwen3.6-35B-A3B-6bit --port 8000`}
          </pre>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Guardrailed Off-Market AI Jobs</CardTitle>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Background Job</TableHead>
                <TableHead>Deterministic Guardrail</TableHead>
                <TableHead>Pure-Rust Fallback</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {GUARDRAILED_JOBS.map((row) => (
                <TableRow key={row.job}>
                  <TableCell className="font-medium">{row.job}</TableCell>
                  <TableCell className="text-xs">{row.guardrail}</TableCell>
                  <TableCell className="text-xs text-muted-foreground">{row.fallback}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
