import { Calendar } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatPaiseCompactInr } from "@/lib/api";
import { LOSS_COLOR, PROFIT_COLOR, formatSignedPaise, pnlColor } from "./journalFormatters";

export interface CalendarHeatmapDay {
  date: string;
  trade_count: number;
  net_pnl_paise: number;
}

export interface JournalCalendarHeatmapProps {
  days: CalendarHeatmapDay[];
  selectedDate: string | null;
  onSelectDate: (date: string | null) => void;
}

export function JournalCalendarHeatmap({
  days,
  selectedDate,
  onSelectDate,
}: JournalCalendarHeatmapProps) {
  return (
    <Card data-testid="journal-calendar-heatmap">
      <CardHeader>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Calendar className="h-4 w-4" />
              Daily Profit &amp; Loss Calendar
            </CardTitle>
            <CardDescription>
              Tap any trading day to inspect trades, taxes, and execution timing for that date.
            </CardDescription>
          </div>
          {selectedDate && (
            <Badge variant="outline" className="cursor-pointer" onClick={() => onSelectDate(null)}>
              Filtered: {selectedDate} (Clear)
            </Badge>
          )}
        </div>
      </CardHeader>
      <CardContent>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4 md:grid-cols-6">
          {days.map((d) => {
            const isSelected = selectedDate === d.date;
            const accent = d.net_pnl_paise >= 0 ? PROFIT_COLOR : LOSS_COLOR;
            return (
              <button
                key={d.date}
                type="button"
                onClick={() => onSelectDate(isSelected ? null : d.date)}
                aria-pressed={isSelected}
                className="rounded-lg border p-2.5 text-left transition-colors"
                style={{
                  borderColor: isSelected ? accent : "var(--color-border, #232730)",
                  backgroundColor: isSelected ? "rgba(255,255,255,0.05)" : "transparent",
                }}
              >
                <div className="text-[11px] text-muted-foreground">{d.date}</div>
                <div
                  className="mt-0.5 font-mono text-xs font-semibold"
                  style={{ color: pnlColor(d.net_pnl_paise) }}
                >
                  {formatSignedPaise(d.net_pnl_paise, true)}
                </div>
                <div className="text-[10px] text-muted-foreground">
                  {d.trade_count} {d.trade_count === 1 ? "trade" : "trades"} ·{" "}
                  {formatPaiseCompactInr(Math.abs(d.net_pnl_paise))}
                </div>
              </button>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
}
