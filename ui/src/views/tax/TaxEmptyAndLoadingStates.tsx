import { FileSpreadsheet, Upload } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

export function TaxLoadingSkeleton() {
  return (
    <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4" aria-busy="true">
      {[1, 2, 3, 4].map((i) => (
        <Card key={i}>
          <CardHeader className="pb-2">
            <div className="h-3 w-28 animate-pulse rounded bg-muted" />
            <div className="mt-2 h-6 w-36 animate-pulse rounded bg-muted" />
          </CardHeader>
          <CardContent>
            <div className="h-3 w-40 animate-pulse rounded bg-muted" />
          </CardContent>
        </Card>
      ))}
    </div>
  );
}

interface TaxEmptyOnboardingProps {
  fyLabel: string;
  onImportClick: () => void;
}

export function TaxEmptyOnboarding({ fyLabel, onImportClick }: TaxEmptyOnboardingProps) {
  return (
    <Card className="border-dashed" data-testid="tax-empty-onboarding">
      <CardHeader className="items-center text-center">
        <FileSpreadsheet className="h-8 w-8 text-muted-foreground" />
        <CardTitle className="text-base">No Live Trades Imported for {fyLabel}</CardTitle>
        <CardDescription className="max-w-md">
          Upload your Dhan, Zerodha, or Fyers tradebook CSV (up to 50 MiB) to compute exact Indian
          FIFO capital gains, ICAI turnover, and a signed 8-file CA pack.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex justify-center">
        <Button size="sm" onClick={onImportClick}>
          <Upload className="h-3.5 w-3.5" /> Import Broker CSV
        </Button>
      </CardContent>
    </Card>
  );
}
