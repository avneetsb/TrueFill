import { AlertTriangle, CheckCircle2 } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { TaxReconDiffDto } from "@/lib/api";
import { formatPaiseInr } from "@/lib/api";

interface TaxReconciliationAlertsProps {
  fyLabel: string;
  diffs: TaxReconDiffDto[];
  onSelectDiffToResolve: (diff: TaxReconDiffDto) => void;
}

function brokerLabel(brokerId: number): string {
  if (brokerId === 1) return "Dhan (F&O)";
  if (brokerId === 2) return "Zerodha (EQ)";
  if (brokerId === 3) return "Fyers (MCX)";
  return `Broker #${brokerId}`;
}

export function TaxReconciliationAlerts({
  fyLabel,
  diffs,
  onSelectDiffToResolve,
}: TaxReconciliationAlertsProps) {
  const unresolved = diffs.filter((d) => !d.resolved);

  return (
    <div className="space-y-3" data-testid="tax-reconciliation-alerts">
      {unresolved.length > 0 ? (
        <Alert variant="destructive">
          <AlertTriangle className="h-4 w-4" />
          <AlertTitle>
            {unresolved.length} Unresolved Reconciliation Variance(s) Blocking {fyLabel} Lock
          </AlertTitle>
          <AlertDescription>
            Review and record an audit resolution note for every variance above ₹1.00 before locking
            this Financial Year.
          </AlertDescription>
        </Alert>
      ) : (
        <Alert>
          <CheckCircle2 className="h-4 w-4 text-emerald-600" />
          <AlertTitle>Clean Reconciliation ({fyLabel})</AlertTitle>
          <AlertDescription>
            Zero unresolved broker vs TrueFill discrepancies exceed ±₹1.00.
          </AlertDescription>
        </Alert>
      )}

      {diffs.length > 0 && (
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Broker</TableHead>
              <TableHead>Issue</TableHead>
              <TableHead className="text-right">Difference</TableHead>
              <TableHead>Status</TableHead>
              <TableHead className="text-right">Action</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {diffs.map((d) => (
              <TableRow key={d.diff_id} className={!d.resolved ? "bg-rose-500/10" : undefined}>
                <TableCell className="text-xs font-medium">{brokerLabel(d.broker_id)}</TableCell>
                <TableCell className="font-mono text-xs">{d.diff_kind}</TableCell>
                <TableCell className="text-right font-mono text-xs">
                  {formatPaiseInr(d.delta_paise)}
                </TableCell>
                <TableCell>
                  {d.resolved ? (
                    <Badge variant="success">{d.resolution_action || "Resolved"}</Badge>
                  ) : (
                    <Badge variant="destructive">Blocking</Badge>
                  )}
                </TableCell>
                <TableCell className="text-right">
                  {!d.resolved ? (
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => onSelectDiffToResolve(d)}
                    >
                      Resolve
                    </Button>
                  ) : (
                    <span className="text-[11px] text-muted-foreground">
                      {d.resolved_by_note || "Logged"}
                    </span>
                  )}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </div>
  );
}
