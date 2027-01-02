import { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, Filter, Pause, Play } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatPaiseCompactInr, formatPaiseInr } from "@/lib/api";
import { formatSignedPaise, humanSkipReason, pnlColor } from "./journalFormatters";

export interface SkippedCounterfactualSummary {
  losses_dodged_paise: number;
  dodged_spread_paise: number;
  winners_missed_paise: number;
  manual_skips_paise: number;
  net_filter_value_paise: number;
}

export interface ReplayTick {
  label: string;
  price_1e4: number;
  ghost_pnl_paise: number;
}

export interface JournalSkippedAndReplayProps {
  skippedSummary: SkippedCounterfactualSummary;
  skippedCount: number;
  ticks: ReplayTick[];
  blockReasons?: Array<{ reason: string; count: number }>;
}

/**
 * Covers Paper screens 08.14 (Skipped Signals Counterfactuals) & 08.11 (Interactive Replay Scrubber
 * with working playback timer loop & 1x/2x/4x speed controls).
 */
export function JournalSkippedAndReplay({
  skippedSummary,
  skippedCount,
  ticks,
  blockReasons = [
    { reason: "SPREAD_TOO_WIDE", count: 14 },
    { reason: "DAILY_LOSS_CAP", count: 3 },
    { reason: "CAS_WINDOW", count: 2 },
  ],
}: JournalSkippedAndReplayProps) {
  const [idx, setIdx] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState<1 | 2 | 4>(1);

  useEffect(() => {
    if (!playing || ticks.length <= 1) return;
    const ms = Math.round(900 / speed);
    const id = window.setInterval(() => {
      setIdx((cur) => {
        if (cur + 1 >= ticks.length) {
          setPlaying(false);
          return cur;
        }
        return cur + 1;
      });
    }, ms);
    return () => window.clearInterval(id);
  }, [playing, speed, ticks.length]);

  const active = ticks[idx] ?? ticks[0];

  return (
    <div className="grid gap-4 lg:grid-cols-2" data-testid="journal-skipped-replay">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <Filter className="h-4 w-4" />
            Skipped Trade Signals (What We Dodged)
          </CardTitle>
          <CardDescription>
            Tracks the rupee outcome of {skippedCount} filtered-out signals so guardrails stay honest.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <div className="grid grid-cols-2 gap-2.5">
            <div className="rounded-lg border p-2.5">
              <div className="text-muted-foreground">Losses Dodged</div>
              <div
                className="mt-0.5 font-mono text-sm font-semibold"
                style={{ color: "var(--color-profit)" }}
              >
                {formatSignedPaise(skippedSummary.losses_dodged_paise, true)}
              </div>
            </div>
            <div className="rounded-lg border p-2.5">
              <div className="text-muted-foreground">Winners Missed</div>
              <div
                className="mt-0.5 font-mono text-sm font-semibold"
                style={{ color: "var(--color-loss)" }}
              >
                {formatSignedPaise(skippedSummary.winners_missed_paise, true)}
              </div>
            </div>
            <div className="rounded-lg border p-2.5">
              <div className="text-muted-foreground">Wide Spread Guard</div>
              <div className="mt-0.5 font-mono text-sm font-semibold">
                {formatPaiseCompactInr(skippedSummary.dodged_spread_paise)}
              </div>
            </div>
            <div className="rounded-lg border p-2.5">
              <div className="text-muted-foreground">Net Filter Value</div>
              <div
                className="mt-0.5 font-mono text-sm font-semibold"
                style={{ color: pnlColor(skippedSummary.net_filter_value_paise) }}
              >
                {formatSignedPaise(skippedSummary.net_filter_value_paise, true)}
              </div>
            </div>
          </div>
          <div className="space-y-1.5">
            {blockReasons.map((br) => (
              <div key={br.reason} className="flex items-center justify-between rounded border px-2.5 py-1.5">
                <span>{humanSkipReason(br.reason)}</span>
                <Badge variant="outline" className="font-mono">
                  {br.count} skipped
                </Badge>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Step-by-Step Trade Replay</CardTitle>
              <CardDescription>Scrub through entry, exit, and post-exit price action.</CardDescription>
            </div>
            <div className="flex items-center gap-1">
              {([1, 2, 4] as const).map((s) => (
                <Button
                  key={s}
                  size="sm"
                  variant={speed === s ? "default" : "outline"}
                  onClick={() => setSpeed(s)}
                  className="h-7 px-2 text-xs font-mono"
                >
                  {s}×
                </Button>
              ))}
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-3">
          {active && (
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border p-3">
              <div>
                <div className="text-[11px] text-muted-foreground">Current Frame</div>
                <div className="font-mono text-sm font-semibold">{active.label}</div>
              </div>
              <div className="text-right">
                <div className="text-[11px] text-muted-foreground">Simulated P&amp;L</div>
                <div
                  className="font-mono text-sm font-semibold"
                  style={{ color: pnlColor(active.ghost_pnl_paise) }}
                >
                  {formatPaiseInr(active.ghost_pnl_paise)}
                </div>
              </div>
            </div>
          )}

          <input
            aria-label="Replay Timeline Scrubber"
            type="range"
            min={0}
            max={Math.max(0, ticks.length - 1)}
            value={idx}
            onChange={(e) => {
              setPlaying(false);
              setIdx(Number(e.target.value));
            }}
            className="w-full"
          />

          <div className="flex items-center justify-between gap-2">
            <Button
              size="sm"
              variant="outline"
              disabled={idx <= 0}
              onClick={() => {
                setPlaying(false);
                setIdx((v) => Math.max(0, v - 1));
              }}
            >
              <ChevronLeft className="h-4 w-4" /> Prev
            </Button>
            <Button
              size="sm"
              onClick={() => {
                if (idx + 1 >= ticks.length) setIdx(0);
                setPlaying((p) => !p);
              }}
            >
              {playing ? (
                <>
                  <Pause className="mr-1 h-4 w-4" /> Pause
                </>
              ) : (
                <>
                  <Play className="mr-1 h-4 w-4" /> Play ({speed}×)
                </>
              )}
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={idx + 1 >= ticks.length}
              onClick={() => {
                setPlaying(false);
                setIdx((v) => Math.min(ticks.length - 1, v + 1));
              }}
            >
              Next <ChevronRight className="h-4 w-4" />
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
