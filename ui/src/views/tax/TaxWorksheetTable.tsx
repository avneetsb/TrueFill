import { useMemo, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { BrokerBreakdownDto, TaxExpenseItemDto } from "@/lib/api";
import { formatPaiseInr } from "@/lib/api";

interface TaxWorksheetTableProps {
  fyLabel: string;
  brokerBreakdowns: BrokerBreakdownDto[];
  expenses: TaxExpenseItemDto[];
  onOpenAddExpense: () => void;
}

export function TaxWorksheetTable({
  fyLabel,
  brokerBreakdowns,
  expenses,
  onOpenAddExpense,
}: TaxWorksheetTableProps) {
  const [query, setQuery] = useState("");
  const needle = query.trim().toLowerCase();

  const filteredExpenses = useMemo(
    () =>
      expenses.filter(
        (e) =>
          !needle ||
          e.category.toLowerCase().includes(needle) ||
          e.vendor_name.toLowerCase().includes(needle) ||
          e.notes.toLowerCase().includes(needle) ||
          e.invoice_ref.toLowerCase().includes(needle),
      ),
    [expenses, needle],
  );

  return (
    <div className="grid gap-4 lg:grid-cols-2" data-testid="tax-worksheet-section">
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">Broker Turnover Breakdown ({fyLabel})</CardTitle>
          <CardDescription>
            Exact integer totals across Dhan (F&amp;O), Zerodha (EQ), and Fyers (MCX).
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Broker</TableHead>
                <TableHead className="text-right">Trades</TableHead>
                <TableHead className="text-right">Turnover</TableHead>
                <TableHead className="text-right">Charges</TableHead>
                <TableHead className="text-right">Net P&amp;L</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {brokerBreakdowns.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={5} className="text-center text-xs text-muted-foreground">
                    Import broker CSVs or sync live fills to populate broker-by-broker totals.
                  </TableCell>
                </TableRow>
              ) : (
                brokerBreakdowns.map((b) => (
                  <TableRow key={b.broker_id}>
                    <TableCell className="text-xs font-medium">{b.broker_name}</TableCell>
                    <TableCell className="text-right font-mono text-xs">{b.trade_count}</TableCell>
                    <TableCell className="text-right font-mono text-xs">
                      {formatPaiseInr(b.icai_turnover_paise)}
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs">
                      {formatPaiseInr(b.charges_paise)}
                    </TableCell>
                    <TableCell
                      className={`text-right font-mono text-xs font-semibold ${
                        b.net_pnl_paise < 0 ? "text-rose-600" : "text-emerald-600"
                      }`}
                    >
                      {formatPaiseInr(b.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-2 pb-2">
          <div>
            <CardTitle className="text-base">Deductible Business Expenses</CardTitle>
            <CardDescription>Data feeds, VPS/internet, hardware, CA advisory, software.</CardDescription>
          </div>
          <button
            type="button"
            onClick={onOpenAddExpense}
            className="rounded border px-2.5 py-1 text-xs font-medium hover:bg-muted"
          >
            + Add Expense
          </button>
        </CardHeader>
        <CardContent className="space-y-2">
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by category, vendor, or invoice..."
            className="h-8 text-xs"
          />
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Category</TableHead>
                <TableHead>Vendor / Date</TableHead>
                <TableHead>Status</TableHead>
                <TableHead className="text-right">Amount</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {filteredExpenses.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={4} className="text-center text-xs text-muted-foreground">
                    No business expenses recorded for {fyLabel}.
                  </TableCell>
                </TableRow>
              ) : (
                filteredExpenses.map((e) => (
                  <TableRow key={e.expense_id}>
                    <TableCell className="text-xs font-medium">{e.category.replaceAll("_", " ")}</TableCell>
                    <TableCell className="text-xs text-muted-foreground">
                      {e.vendor_name || "—"} · {e.incurred_date_ist}
                    </TableCell>
                    <TableCell>
                      <Badge variant={e.status === "DRAFT" ? "secondary" : "success"}>
                        {e.status}
                      </Badge>
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs">
                      {formatPaiseInr(e.amount_paise)}
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
