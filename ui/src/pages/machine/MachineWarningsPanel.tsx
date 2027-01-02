import { useState } from "react";
import { AlertTriangle, LockKeyhole, ShieldAlert } from "lucide-react";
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
import type { HostSessionLockDto, HostWarningDto } from "@/lib/api";

export interface MachineWarningsPanelProps {
  warnings: HostWarningDto[];
  sessionLock: HostSessionLockDto;
  busy?: boolean;
  onTakeover: (reason: string, confirmPreviousOff: boolean, totpCode: string) => Promise<void>;
}

const TONE_VARIANT: Record<string, "default" | "secondary" | "destructive" | "outline"> = {
  danger: "destructive",
  warn: "outline",
  info: "secondary",
  neutral: "secondary",
};

export function MachineWarningsPanel({
  warnings,
  sessionLock,
  busy = false,
  onTakeover,
}: MachineWarningsPanelProps) {
  const [reason, setReason] = useState("Previous laptop powered off before moving TrueFill here");
  const [confirmOff, setConfirmOff] = useState(false);
  const [totpCode, setTotpCode] = useState("");
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!confirmOff) {
      setError("Confirm the previous machine is turned off first.");
      return;
    }
    if (!/^\d{6}$/.test(totpCode.trim())) {
      setError("Enter a valid 6-Digit Phone Code (Authenticator App).");
      return;
    }
    await onTakeover(reason.trim() || "Owner-verified host takeover", confirmOff, totpCode.trim());
    setTotpCode("");
  };

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <AlertTriangle className="h-4 w-4 text-amber-500" />
            Edge &amp; Backup Alerts
          </CardTitle>
          <CardDescription>
            Plain-English safety rules automatically triggered when drives, power, or host hardware change.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Condition</TableHead>
                <TableHead>Status</TableHead>
                <TableHead>What TrueFill Does Automatically</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {warnings.map((w) => (
                <TableRow key={w.id}>
                  <TableCell className="font-medium">{w.condition}</TableCell>
                  <TableCell>
                    <Badge variant={TONE_VARIANT[w.tone] ?? "secondary"}>
                      {w.status_label}
                    </Badge>
                  </TableCell>
                  <TableCell className="text-xs text-muted-foreground">{w.safety_behavior}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card className={sessionLock.conflict_detected ? "border-destructive/60 bg-destructive/5" : ""}>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            {sessionLock.conflict_detected ? (
              <ShieldAlert className="h-4 w-4 text-destructive" />
            ) : (
              <LockKeyhole className="h-4 w-4 text-emerald-500" />
            )}
            Single-Machine Lock &amp; Safe Takeover
          </CardTitle>
          <CardDescription>
            Prevents two computers from running live trading at the same time.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap items-center gap-3 text-xs">
            <Badge variant={sessionLock.conflict_detected ? "destructive" : "default"}>
              {sessionLock.lock_state}
            </Badge>
            <span className="font-mono">Epoch #{sessionLock.lock_epoch}</span>
            <span className="text-muted-foreground">
              Holder: <code className="font-mono">{sessionLock.holder_host_id}</code>
            </span>
          </div>

          <form onSubmit={(e) => void handleSubmit(e)} className="grid gap-3 md:grid-cols-2">
            <div className="space-y-1.5 md:col-span-2">
              <Label htmlFor="takeover-reason">Reason for Takeover</Label>
              <Input
                id="takeover-reason"
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                placeholder="Explain why you are moving TrueFill to this machine"
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="takeover-totp">6-Digit Phone Code (Authenticator App)</Label>
              <Input
                id="takeover-totp"
                inputMode="numeric"
                maxLength={6}
                value={totpCode}
                onChange={(e) => setTotpCode(e.target.value.replace(/\D/g, ""))}
                placeholder="123456"
              />
            </div>

            <div className="flex items-end">
              <label className="flex items-center gap-2 text-xs">
                <input
                  type="checkbox"
                  checked={confirmOff}
                  onChange={(e) => setConfirmOff(e.target.checked)}
                />
                <span>I confirm the previous computer is turned off</span>
              </label>
            </div>

            {error && <p className="text-xs text-destructive md:col-span-2">{error}</p>}

            <div className="md:col-span-2">
              <Button type="submit" variant="outline" disabled={busy}>
                Take Over Lock on This Machine
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}
