import { useState } from "react";
import { ArrowRight, Compass } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { formatBpsPct, formatPaiseInr } from "@/lib/api";
import { humanStrategy, pnlColor, similarityMatchPct } from "./journalFormatters";

export interface SimilarSetupNeighbor {
  decision_id: string;
  mode: string;
  strategy_id: string;
  instrument_id: string;
  provenance_code: number;
  distance: number;
  net_pnl_paise: number;
  mae_bps: number;
  mfe_bps: number;
  exit_regret_paise: number;
}

export interface SimilarSetupsPanelProps {
  activeHeaderMode?: "LIVE" | "PAPER";
  modeFilter?: "ALL" | "LIVE" | "PAPER" | "SHADOW";
  minCoveragePct?: number;
  k?: number;
  winRateBps: number;
  medianNetPaise: number;
  queryLatencyMs: number;
  neighbors: SimilarSetupNeighbor[];
  onFilterChange?: (params: {
    modeFilter: "ALL" | "LIVE" | "PAPER" | "SHADOW";
    minCoveragePct: number;
    k: number;
  }) => void;
  onSelectNeighbor?: (decisionId: string) => void;
}

function provenanceLabel(code: number): string {
  switch (code) {
    case 1:
      return "Live Real";
    case 2:
      return "Historical Real";
    case 3:
      return "Backfill";
    default:
      return "Synthetic";
  }
}

export function SimilarSetupsPanel({
  activeHeaderMode = "PAPER",
  modeFilter: initialModeFilter,
  minCoveragePct: initialMinCov = 98.0,
  k: initialK = 20,
  winRateBps,
  medianNetPaise,
  queryLatencyMs,
  neighbors,
  onFilterChange,
  onSelectNeighbor,
}: SimilarSetupsPanelProps) {
  const [modeFilter, setModeFilter] = useState<"ALL" | "LIVE" | "PAPER" | "SHADOW">(
    initialModeFilter ?? activeHeaderMode,
  );
  const [minCoveragePct, setMinCoveragePct] = useState<number>(initialMinCov);
  const [k, setK] = useState<number>(Math.min(100, Math.max(1, initialK)));

  const isCrossMode = modeFilter === "ALL" || modeFilter !== activeHeaderMode;

  const emitChange = (
    nextMode: "ALL" | "LIVE" | "PAPER" | "SHADOW",
    nextCov: number,
    nextK: number,
  ) => {
    const clampedK = Math.min(100, Math.max(1, nextK));
    setModeFilter(nextMode);
    setMinCoveragePct(nextCov);
    setK(clampedK);
    onFilterChange?.({ modeFilter: nextMode, minCoveragePct: nextCov, k: clampedK });
  };

  return (
    <Card>
      <CardHeader>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2">
              <Compass className="h-5 w-5" />
              Similar Past Setups (Top {k} Analogues)
            </CardTitle>
            <CardDescription>
              Closest matching past market setups filtered by data quality and trading mode.
            </CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="success" className="font-mono">
              Win Rate: {formatBpsPct(winRateBps)}
            </Badge>
            <Badge variant="secondary" className="font-mono">
              Median Net: {formatPaiseInr(medianNetPaise)}
            </Badge>
            <Badge variant="outline" className="font-mono">
              Latency: {queryLatencyMs} ms
            </Badge>
            {isCrossMode && <Badge variant="warning">Cross-Mode Analogues Included</Badge>}
          </div>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="flex flex-wrap items-center gap-3 text-xs">
          <div className="flex items-center gap-1">
            {(["ALL", "LIVE", "PAPER", "SHADOW"] as const).map((m) => (
              <Button
                key={m}
                size="sm"
                variant={modeFilter === m ? "default" : "outline"}
                onClick={() => emitChange(m, minCoveragePct, k)}
              >
                {m}
              </Button>
            ))}
          </div>
          <label className="flex items-center gap-1.5">
            <span className="text-muted-foreground">Min Coverage %</span>
            <input
              aria-label="Minimum Coverage Percentage"
              type="number"
              min={0}
              max={100}
              step={0.5}
              value={minCoveragePct}
              onChange={(e) => emitChange(modeFilter, Number(e.target.value), k)}
              className="w-20 rounded-md border bg-background px-2 py-1 font-mono text-xs"
            />
          </label>
          <label className="flex items-center gap-1.5">
            <span className="text-muted-foreground">Neighbors (max 100)</span>
            <input
              aria-label="Neighbor Count"
              type="number"
              min={1}
              max={100}
              value={k}
              onChange={(e) => emitChange(modeFilter, minCoveragePct, Number(e.target.value))}
              className="w-20 rounded-md border bg-background px-2 py-1 font-mono text-xs"
            />
          </label>
        </div>

        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Symbol &amp; Mode</TableHead>
              <TableHead>Match</TableHead>
              <TableHead>Net P&amp;L</TableHead>
              <TableHead>Dip / Peak</TableHead>
              <TableHead>Post-Exit Leftover</TableHead>
              <TableHead>Data Source</TableHead>
              <TableHead className="text-right">Compare</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {neighbors.map((n) => (
              <TableRow key={n.decision_id}>
                <TableCell className="font-medium">
                  <div>{n.instrument_id}</div>
                  <div className="text-xs text-muted-foreground">
                    {n.mode} · {humanStrategy(n.strategy_id)}
                  </div>
                </TableCell>
                <TableCell className="font-mono text-xs">{similarityMatchPct(n.distance)}</TableCell>
                <TableCell
                  className="font-mono font-semibold"
                  style={{ color: pnlColor(n.net_pnl_paise) }}
                >
                  {formatPaiseInr(n.net_pnl_paise)}
                </TableCell>
                <TableCell className="font-mono text-xs">
                  -{formatBpsPct(n.mae_bps)} / +{formatBpsPct(n.mfe_bps)}
                </TableCell>
                <TableCell className="font-mono text-xs">
                  {formatPaiseInr(n.exit_regret_paise)}
                </TableCell>
                <TableCell>
                  <Badge variant="outline">{provenanceLabel(n.provenance_code)}</Badge>
                </TableCell>
                <TableCell className="text-right">
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => onSelectNeighbor?.(n.decision_id)}
                  >
                    Side-by-Side <ArrowRight className="h-3.5 w-3.5" />
                  </Button>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </CardContent>
    </Card>
  );
}
