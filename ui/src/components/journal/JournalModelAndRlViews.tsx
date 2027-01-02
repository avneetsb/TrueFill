import { Badge } from "@/components/ui/badge";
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
import { formatSignedPaise, humanStrategy, pnlColor } from "./journalFormatters";

export interface ModelComparisonView {
  model_id: string;
  is_rule_only_baseline: boolean;
  trade_count: number;
  win_rate_bps: number;
  net_pnl_paise: number;
  ml_alpha_over_rule_only_paise: number;
}

export interface RlEvolutionView {
  generation_num: number;
  version_label: string;
  eval_window_end: string;
  win_rate_bps: number;
  rl_episodes_trained: number;
  net_pnl_paise: number;
  top_learned_adjustments: string[];
}

export interface JournalModelAndRlViewsProps {
  models: ModelComparisonView[];
  rlSnapshots: RlEvolutionView[];
}

/**
 * Covers Paper screens 08.12 (Model vs Rules-Only Comparison) & 08.13 (Adaptive Learning Timeline).
 */
export function JournalModelAndRlViews({
  models,
  rlSnapshots,
}: JournalModelAndRlViewsProps) {
  return (
    <div className="grid gap-4 lg:grid-cols-2" data-testid="journal-model-rl-views">
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Assistant Models vs Rules-Only Baseline</CardTitle>
          <CardDescription>
            Shows exact rupee value added over pure rule-based trading after all fees.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Model</TableHead>
                <TableHead>Trades</TableHead>
                <TableHead>Win Rate</TableHead>
                <TableHead>Net Profit</TableHead>
                <TableHead className="text-right">Lift vs Rules</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {models.map((m) => (
                <TableRow key={m.model_id}>
                  <TableCell className="text-xs font-medium">
                    {humanStrategy(m.model_id)}
                    {m.is_rule_only_baseline && (
                      <Badge variant="outline" className="ml-2 text-[10px]">
                        Baseline
                      </Badge>
                    )}
                  </TableCell>
                  <TableCell className="font-mono text-xs">{m.trade_count}</TableCell>
                  <TableCell className="font-mono text-xs">
                    {formatBpsPct(m.win_rate_bps)}
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {formatPaiseInr(m.net_pnl_paise)}
                  </TableCell>
                  <TableCell
                    className="text-right font-mono text-xs font-semibold"
                    style={{ color: pnlColor(m.ml_alpha_over_rule_only_paise) }}
                  >
                    {m.is_rule_only_baseline
                      ? "—"
                      : formatSignedPaise(m.ml_alpha_over_rule_only_paise)}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Learning Progress Over Time</CardTitle>
          <CardDescription>
            Every updated policy must clear confidence and calibration checks across all market moods
            before paper probation.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3">
          {rlSnapshots.map((s) => (
            <div key={`${s.generation_num}-${s.version_label}`} className="rounded-lg border p-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="text-xs font-semibold">
                  {s.version_label} · Through {s.eval_window_end}
                </div>
                <Badge variant="success" className="font-mono text-[10px]">
                  Win {formatBpsPct(s.win_rate_bps)} · {formatPaiseInr(s.net_pnl_paise)}
                </Badge>
              </div>
              <div className="mt-1 text-[11px] text-muted-foreground">
                Trained on {s.rl_episodes_trained.toLocaleString("en-IN")} practice sessions
              </div>
              <ul className="mt-2 list-disc space-y-1 pl-4 text-xs">
                {s.top_learned_adjustments.map((adj) => (
                  <li key={adj}>{adj}</li>
                ))}
              </ul>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}
