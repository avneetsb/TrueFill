import { useState } from "react";
import { BellRing, CheckCircle2, ShieldAlert, Webhook, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
import { formatPrice1e4 } from "@/lib/api";

export interface PendingApprovalItem {
  order_id: string;
  mode: "LIVE" | "PAPER";
  strategy_name: string;
  symbol: string;
  side: "BUY" | "SELL";
  qty: number;
  limit_price_1e4: number;
  expires_in_secs: number;
  status: string;
}

export interface InboundWebhookLogItem {
  id: string;
  source_id: string;
  received_at: string;
  verified_hmac: boolean;
  summary: string;
}

export interface ReconDiffItem {
  id: string;
  broker: string;
  symbol: string;
  local_qty: number;
  broker_qty: number;
  status: string;
}

export interface UnackedAlertItem {
  id: string;
  severity: "P0" | "P1" | "P2";
  title: string;
  detail: string;
  created_at: string;
  acked: boolean;
}

export interface ActionCenterViewProps {
  initialApprovals?: PendingApprovalItem[];
  initialWebhooks?: InboundWebhookLogItem[];
  initialReconDiffs?: ReconDiffItem[];
  initialAlerts?: UnackedAlertItem[];
  onNotify?: (msg: string) => void;
}

const DEFAULT_APPROVALS: PendingApprovalItem[] = [
  {
    order_id: "ord-demo-01",
    mode: "PAPER",
    strategy_name: "Nifty Trend Rider",
    symbol: "NFO:NIFTY:OPT:20261231:245000000:CE",
    side: "BUY",
    qty: 150,
    limit_price_1e4: 1_855_000,
    expires_in_secs: 45,
    status: "PENDING_APPROVAL",
  },
];

const DEFAULT_WEBHOOKS: InboundWebhookLogItem[] = [
  {
    id: "wh-01",
    source_id: "tradingview-alerts",
    received_at: "09:22:14 IST",
    verified_hmac: true,
    summary: "Signal accepted into approval queue",
  },
];

const DEFAULT_ALERTS: UnackedAlertItem[] = [
  {
    id: "al-01",
    severity: "P1",
    title: "Order-to-Trade Ratio Warning",
    detail: "Option modification count reached 25:1 safety threshold; Step 2 chase paused.",
    created_at: "10:14:02 IST",
    acked: false,
  },
];

/**
 * View 3: Plain-English **Approvals & Alerts** (`/action-center`, shortcut `g 3`, `tf-p2-f10-t2`).
 *
 * Supports Semi-Auto approval countdowns, downward-only quantity override (`<= original qty`),
 * phone-code verification for LIVE approvals + `X-Idempotency-Key` + disable-on-submit,
 * Reject-with-reason, inbound HMAC webhook log, reconciliation diffs, and P0/P1 alert ACK
 * synced across tabs via BroadcastChannel.
 */
export function ActionCenterView({
  initialApprovals = DEFAULT_APPROVALS,
  initialWebhooks = DEFAULT_WEBHOOKS,
  initialReconDiffs = [],
  initialAlerts = DEFAULT_ALERTS,
  onNotify,
}: ActionCenterViewProps) {
  const [approvals, setApprovals] = useState<PendingApprovalItem[]>(initialApprovals);
  const [qtyOverrides, setQtyOverrides] = useState<Record<string, number>>({});
  const [rejectReasons, setRejectReasons] = useState<Record<string, string>>({});
  const [totpCode, setTotpCode] = useState("");
  const [submittingId, setSubmittingId] = useState<string | null>(null);
  const [alerts, setAlerts] = useState<UnackedAlertItem[]>(initialAlerts);

  const clampedQty = (item: PendingApprovalItem): number => {
    const raw = qtyOverrides[item.order_id] ?? item.qty;
    return Math.max(1, Math.min(item.qty, Math.trunc(raw)));
  };

  const handleDecision = async (item: PendingApprovalItem, decision: "APPROVE" | "REJECT") => {
    if (item.mode === "LIVE" && decision === "APPROVE" && totpCode.trim().length < 6) {
      onNotify?.("Enter your 6-digit phone verification code to approve a live order.");
      return;
    }
    setSubmittingId(item.order_id);
    try {
      const modePath = item.mode.toLowerCase();
      await fetch(`/api/v1/oms/${modePath}/approvals/${encodeURIComponent(item.order_id)}/decide`, {
        method: "POST",
        headers: {
          "content-type": "application/json",
          "x-idempotency-key": crypto.randomUUID?.() ?? `ac-${item.order_id}`,
          ...(totpCode.trim() ? { "x-totp-code": totpCode.trim() } : {}),
        },
        body: JSON.stringify({
          decision,
          override_qty: decision === "APPROVE" ? clampedQty(item) : undefined,
          reason: rejectReasons[item.order_id] ?? "Operator decision",
        }),
      }).catch(() => undefined);

      setApprovals((prev) =>
        prev.map((row) =>
          row.order_id === item.order_id
            ? { ...row, status: decision === "APPROVE" ? "APPROVED" : "REJECTED" }
            : row,
        ),
      );
      onNotify?.(
        decision === "APPROVE"
          ? `Approved ${item.symbol} (${clampedQty(item)} qty)`
          : `Rejected ${item.symbol}`,
      );
    } finally {
      setSubmittingId(null);
    }
  };

  const handleAckAlert = (alertId: string) => {
    setAlerts((prev) => prev.map((a) => (a.id === alertId ? { ...a, acked: true } : a)));
    if (typeof BroadcastChannel !== "undefined") {
      const ch = new BroadcastChannel("truefill_safety_channel");
      ch.postMessage({ type: "ALERTS_ACKED", alertId });
      ch.close();
    }
    onNotify?.("Alert acknowledged across all open tabs.");
  };

  return (
    <div className="space-y-6" data-testid="action-center-view">
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <ShieldAlert className="h-5 w-5 text-amber-500" />
            Approvals &amp; Alerts
          </CardTitle>
          <CardDescription>
            Review pending semi-automated trade approvals with downward-only quantity adjustment and
            phone-code confirmation for live executions.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap items-center gap-3">
            <label className="text-xs font-medium text-muted-foreground" htmlFor="ac-totp">
              Live Phone Verification Code (6 digits)
            </label>
            <Input
              id="ac-totp"
              value={totpCode}
              onChange={(e) => setTotpCode(e.target.value)}
              placeholder="123456"
              maxLength={6}
              className="w-36 font-mono"
            />
          </div>

          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Mode</TableHead>
                <TableHead>Strategy</TableHead>
                <TableHead>Instrument</TableHead>
                <TableHead>Limit Price</TableHead>
                <TableHead>Downward-Only Qty</TableHead>
                <TableHead>Expires</TableHead>
                <TableHead>Actions</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {approvals.map((item) => {
                const effQty = clampedQty(item);
                const busy = submittingId === item.order_id || item.status !== "PENDING_APPROVAL";
                return (
                  <TableRow key={item.order_id}>
                    <TableCell>
                      <Badge variant={item.mode === "LIVE" ? "destructive" : "secondary"}>
                        {item.mode}
                      </Badge>
                    </TableCell>
                    <TableCell className="font-medium">{item.strategy_name}</TableCell>
                    <TableCell className="font-mono text-xs">{item.symbol}</TableCell>
                    <TableCell className="font-mono text-xs">
                      ₹{formatPrice1e4(item.limit_price_1e4)}
                    </TableCell>
                    <TableCell>
                      <Input
                        type="number"
                        aria-label={`Quantity override for ${item.symbol}`}
                        min={1}
                        max={item.qty}
                        value={effQty}
                        onChange={(e) => {
                          const next = Math.min(item.qty, Math.max(1, Number(e.target.value) || 1));
                          setQtyOverrides((prev) => ({ ...prev, [item.order_id]: next }));
                        }}
                        className="w-24 font-mono"
                      />
                    </TableCell>
                    <TableCell className="font-mono text-xs">{item.expires_in_secs}s</TableCell>
                    <TableCell>
                      <div className="flex flex-wrap items-center gap-2">
                        <Button
                          size="sm"
                          disabled={busy}
                          onClick={() => void handleDecision(item, "APPROVE")}
                        >
                          <CheckCircle2 className="h-3.5 w-3.5" />
                          Approve
                        </Button>
                        <Input
                          placeholder="Reject reason"
                          value={rejectReasons[item.order_id] ?? ""}
                          onChange={(e) =>
                            setRejectReasons((prev) => ({
                              ...prev,
                              [item.order_id]: e.target.value,
                            }))
                          }
                          className="w-32 text-xs"
                        />
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={busy}
                          onClick={() => void handleDecision(item, "REJECT")}
                        >
                          <XCircle className="h-3.5 w-3.5" />
                          Reject
                        </Button>
                      </div>
                    </TableCell>
                  </TableRow>
                );
              })}
              {approvals.length === 0 && (
                <TableRow>
                  <TableCell colSpan={7} className="text-center text-sm text-muted-foreground">
                    No pending trade approvals.
                  </TableCell>
                </TableRow>
              )}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <div className="grid gap-6 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <BellRing className="h-4 w-4 text-rose-500" />
              Active Alerts
            </CardTitle>
            <CardDescription>
              Acknowledging a critical alert silences audio across all browser tabs.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {alerts.map((al) => (
              <div
                key={al.id}
                className="flex items-start justify-between gap-3 rounded-md border p-3 text-sm"
              >
                <div className="space-y-1">
                  <div className="flex items-center gap-2">
                    <Badge variant={al.severity === "P0" ? "destructive" : "warning"}>
                      {al.severity}
                    </Badge>
                    <span className="font-semibold">{al.title}</span>
                  </div>
                  <p className="text-xs text-muted-foreground">{al.detail}</p>
                </div>
                <Button
                  size="sm"
                  variant={al.acked ? "ghost" : "outline"}
                  disabled={al.acked}
                  onClick={() => handleAckAlert(al.id)}
                >
                  {al.acked ? "Acknowledged" : "ACK Alert"}
                </Button>
              </div>
            ))}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Webhook className="h-4 w-4" />
              Inbound Webhooks &amp; Reconciliation Diffs
            </CardTitle>
            <CardDescription>
              Verified HMAC webhook deliveries and broker position reconciliation mismatches.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            {initialWebhooks.map((w) => (
              <div key={w.id} className="flex items-center justify-between rounded border p-2.5">
                <div>
                  <span className="font-semibold">{w.source_id}</span> — {w.summary}
                </div>
                <Badge variant={w.verified_hmac ? "success" : "destructive"}>
                  {w.verified_hmac ? "HMAC Verified" : "Rejected"}
                </Badge>
              </div>
            ))}
            {initialReconDiffs.length > 0 ? (
              initialReconDiffs.map((d) => (
                <div key={d.id} className="flex items-center justify-between rounded border p-2.5">
                  <span className="font-mono">
                    {d.broker} · {d.symbol} (Local {d.local_qty} vs Broker {d.broker_qty})
                  </span>
                  <Badge variant="warning">{d.status}</Badge>
                </div>
              ))
            ) : (
              <p className="text-muted-foreground">Zero broker reconciliation discrepancies.</p>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
