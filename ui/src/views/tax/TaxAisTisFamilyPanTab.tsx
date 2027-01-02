import { useRef } from "react";
import { Plus, Upload } from "lucide-react";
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
import type { AisTisVarianceRowDto, TaxEntityDto } from "@/lib/api";
import { formatPaiseInr } from "@/lib/api";

interface TaxAisTisFamilyPanTabProps {
  fyLabel: string;
  entities: TaxEntityDto[];
  activeEntityCode: string;
  aisRows: AisTisVarianceRowDto[];
  reconciledClean: boolean;
  onSelectEntity: (code: string) => void;
  onOpenCreateEntity: () => void;
  onUploadAisTisFile: (jsonText: string) => void;
}

export function TaxAisTisFamilyPanTab({
  fyLabel,
  entities,
  activeEntityCode,
  aisRows,
  reconciledClean,
  onSelectEntity,
  onOpenCreateEntity,
  onUploadAisTisFile,
}: TaxAisTisFamilyPanTabProps) {
  const fileRef = useRef<HTMLInputElement>(null);

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    onUploadAisTisFile(text);
    e.target.value = "";
  };

  return (
    <div className="grid gap-4 lg:grid-cols-2" data-testid="tax-ais-tis-family-tab">
      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-2 pb-2">
          <div>
            <CardTitle className="text-base">Offline AIS / TIS Reconciliation</CardTitle>
            <CardDescription>
              Offline ITD JSON comparison (±₹1.00 highlight) for {fyLabel}.
            </CardDescription>
          </div>
          <div className="flex items-center gap-2">
            <Badge variant={reconciledClean ? "success" : "destructive"}>
              {reconciledClean ? "Clean" : "Variance"}
            </Badge>
            <input
              ref={fileRef}
              type="file"
              accept=".json,application/json"
              className="hidden"
              onChange={handleFileChange}
            />
            <Button size="sm" variant="outline" onClick={() => fileRef.current?.click()}>
              <Upload className="h-3.5 w-3.5" /> Upload JSON
            </Button>
          </div>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Category</TableHead>
                <TableHead className="text-right">AIS Reported</TableHead>
                <TableHead className="text-right">TrueFill Books</TableHead>
                <TableHead className="text-right">Variance</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {aisRows.map((row) => (
                <TableRow
                  key={row.category}
                  className={row.exceeds_1_inr ? "bg-rose-500/10" : undefined}
                >
                  <TableCell className="text-xs font-medium">{row.category}</TableCell>
                  <TableCell className="text-right font-mono text-xs">
                    {formatPaiseInr(row.ais_reported_paise)}
                  </TableCell>
                  <TableCell className="text-right font-mono text-xs">
                    {formatPaiseInr(row.truefill_booked_paise)}
                  </TableCell>
                  <TableCell className="text-right font-mono text-xs">
                    <Badge variant={row.exceeds_1_inr ? "destructive" : "success"}>
                      {formatPaiseInr(row.delta_paise)}
                    </Badge>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-2 pb-2">
          <div>
            <CardTitle className="text-base">Family / HUF PAN Entities (Masked Only)</CardTitle>
            <CardDescription>
              Raw PANs are hashed and vaulted — never stored in Postgres, logs, or exports.
            </CardDescription>
          </div>
          <Button size="sm" variant="outline" onClick={onOpenCreateEntity}>
            <Plus className="h-3.5 w-3.5" /> Add Entity
          </Button>
        </CardHeader>
        <CardContent className="space-y-2">
          {entities.map((ent) => {
            const active = ent.entity_code === activeEntityCode;
            return (
              <button
                key={ent.pan_entity_id}
                type="button"
                onClick={() => onSelectEntity(ent.entity_code)}
                className={`flex w-full items-center justify-between rounded border px-3 py-2 text-left text-xs transition ${
                  active ? "border-primary bg-primary/5" : "hover:bg-muted/60"
                }`}
              >
                <div>
                  <p className="font-semibold">
                    {ent.display_label}{" "}
                    <span className="font-mono text-muted-foreground">({ent.masked_pan})</span>
                  </p>
                  <p className="text-[11px] text-muted-foreground">
                    {ent.entity_type} · {ent.default_tax_regime === "OLD" ? "Old Regime" : "New 115BAC"}
                  </p>
                </div>
                <Badge variant={active ? "default" : "secondary"}>
                  {active ? "Active" : ent.entity_code}
                </Badge>
              </button>
            );
          })}
        </CardContent>
      </Card>
    </div>
  );
}
