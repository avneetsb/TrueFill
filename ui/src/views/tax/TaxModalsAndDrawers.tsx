import { useState } from "react";
import { Lock, RotateCcw, Upload, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import type { CsvPreviewRowDto, TaxReconDiffDto } from "@/lib/api";
import { formatPaiseInr, parseInrStringToPaise } from "@/lib/api";

interface ModalShellProps {
  title: string;
  onClose: () => void;
  children: React.ReactNode;
}

function ModalShell({ title, onClose, children }: ModalShellProps) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <div className="w-full max-w-lg rounded-lg border bg-background p-5 shadow-xl">
        <div className="mb-4 flex items-center justify-between gap-2">
          <h3 className="text-base font-semibold">{title}</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 hover:bg-muted"
            aria-label="Close modal"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function ImportCsvModal({
  fyLabel,
  onClose,
  onPreview,
  onCommit,
}: {
  fyLabel: string;
  onClose: () => void;
  onPreview: (csvText: string, format: "DHAN" | "ZERODHA" | "FYERS" | "NORMALIZED") => Promise<CsvPreviewRowDto | null>;
  onCommit: (csvText: string, format: "DHAN" | "ZERODHA" | "FYERS" | "NORMALIZED") => Promise<void>;
}) {
  const [format, setFormat] = useState<"DHAN" | "ZERODHA" | "FYERS" | "NORMALIZED">("ZERODHA");
  const [csvText, setCsvText] = useState("");
  const [preview, setPreview] = useState<CsvPreviewRowDto | null>(null);
  const [busy, setBusy] = useState(false);

  const handleFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setCsvText(await file.text());
    setPreview(null);
  };

  return (
    <ModalShell title={`Import Broker CSV (${fyLabel})`} onClose={onClose}>
      <div className="space-y-3 text-xs">
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="tax-csv-format">Broker Format</Label>
            <select
              id="tax-csv-format"
              value={format}
              onChange={(e) =>
                setFormat(
                  e.target.value as "DHAN" | "ZERODHA" | "FYERS" | "NORMALIZED",
                )
              }
              className="w-full rounded border bg-background px-2 py-1.5"
            >
              <option value="ZERODHA">Zerodha Kite</option>
              <option value="DHAN">DhanHQ</option>
              <option value="FYERS">Fyers</option>
              <option value="NORMALIZED">Normalized TrueFill CSV</option>
            </select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="tax-csv-file">Choose CSV (Max 50 MiB)</Label>
            <Input id="tax-csv-file" type="file" accept=".csv,text/csv" onChange={handleFile} />
          </div>
        </div>

        <div className="space-y-1">
          <Label htmlFor="tax-csv-paste">Or Paste CSV Rows</Label>
          <textarea
            id="tax-csv-paste"
            rows={4}
            value={csvText}
            onChange={(e) => {
              setCsvText(e.target.value);
              setPreview(null);
            }}
            className="w-full rounded border bg-background p-2 font-mono text-[11px]"
            placeholder="Paste tradebook CSV content..."
          />
        </div>

        {preview && (
          <div className="rounded border bg-muted/40 p-3 space-y-1">
            <p className="font-semibold">Dry-Run Preview ({preview.detected_format})</p>
            <p>
              Rows: {preview.total_rows} · Would Insert: {preview.would_insert} · Duplicates:{" "}
              {preview.duplicate_rows} · Invalid: {preview.invalid_rows}
            </p>
            <p className="font-mono">
              Brokerage: {formatPaiseInr(preview.brokerage_paise)} · STT:{" "}
              {formatPaiseInr(preview.stt_paise)}
            </p>
            {preview.first_error && <p className="text-rose-600">{preview.first_error}</p>}
          </div>
        )}

        <div className="flex justify-end gap-2 pt-2">
          <Button
            size="sm"
            variant="outline"
            disabled={!csvText.trim() || busy}
            onClick={async () => {
              setBusy(true);
              try {
                const res = await onPreview(csvText, format);
                setPreview(res);
              } finally {
                setBusy(false);
              }
            }}
          >
            Preview Dry-Run
          </Button>
          <Button
            size="sm"
            disabled={!csvText.trim() || busy}
            onClick={async () => {
              setBusy(true);
              try {
                await onCommit(csvText, format);
                onClose();
              } finally {
                setBusy(false);
              }
            }}
          >
            <Upload className="h-3.5 w-3.5" /> Import &amp; Reconcile
          </Button>
        </div>
      </div>
    </ModalShell>
  );
}

export function AddExpenseModal({
  fyLabel,
  onClose,
  onSubmit,
}: {
  fyLabel: string;
  onClose: () => void;
  onSubmit: (payload: {
    category: "DATA_FEED" | "VPS_INTERNET" | "HARDWARE_DEPR" | "ADVISORY_CA" | "SOFTWARE" | "OTHER";
    amount_paise: number;
    incurred_date_ist: string;
    receipt_sha256: string;
    notes: string;
    vendor_name: string;
    invoice_ref: string;
  }) => Promise<void>;
}) {
  const [category, setCategory] = useState<
    "DATA_FEED" | "VPS_INTERNET" | "HARDWARE_DEPR" | "ADVISORY_CA" | "SOFTWARE" | "OTHER"
  >("DATA_FEED");
  const [rupees, setRupees] = useState("2500.00");
  const [date, setDate] = useState("2025-06-15");
  const [vendor, setVendor] = useState("");
  const [invoiceRef, setInvoiceRef] = useState("");
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string | null>(null);

  return (
    <ModalShell title={`Record Business Expense (${fyLabel})`} onClose={onClose}>
      <div className="space-y-3 text-xs">
        {error && <p className="text-rose-600">{error}</p>}
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="exp-cat">Category</Label>
            <select
              id="exp-cat"
              value={category}
              onChange={(e) =>
                setCategory(
                  e.target.value as
                    | "DATA_FEED"
                    | "VPS_INTERNET"
                    | "HARDWARE_DEPR"
                    | "ADVISORY_CA"
                    | "SOFTWARE"
                    | "OTHER",
                )
              }
              className="w-full rounded border bg-background px-2 py-1.5"
            >
              <option value="DATA_FEED">Market Data Feed</option>
              <option value="VPS_INTERNET">VPS / Internet</option>
              <option value="HARDWARE_DEPR">Hardware Depreciation</option>
              <option value="ADVISORY_CA">CA / Advisory Fee</option>
              <option value="SOFTWARE">Software License</option>
              <option value="OTHER">Other Deductible</option>
            </select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="exp-amount">Amount (₹)</Label>
            <Input id="exp-amount" value={rupees} onChange={(e) => setRupees(e.target.value)} />
          </div>
          <div className="space-y-1">
            <Label htmlFor="exp-date">Date Incurred (IST)</Label>
            <Input id="exp-date" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
          </div>
          <div className="space-y-1">
            <Label htmlFor="exp-vendor">Vendor</Label>
            <Input id="exp-vendor" value={vendor} onChange={(e) => setVendor(e.target.value)} />
          </div>
        </div>
        <div className="space-y-1">
          <Label htmlFor="exp-inv">Invoice Ref</Label>
          <Input id="exp-inv" value={invoiceRef} onChange={(e) => setInvoiceRef(e.target.value)} />
        </div>
        <div className="space-y-1">
          <Label htmlFor="exp-notes">Audit Notes</Label>
          <Input id="exp-notes" value={notes} onChange={(e) => setNotes(e.target.value)} />
        </div>
        <div className="flex justify-end gap-2 pt-2">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            size="sm"
            onClick={async () => {
              try {
                const amount_paise = parseInrStringToPaise(rupees);
                if (amount_paise <= 0) {
                  setError("Amount must be greater than ₹0.00");
                  return;
                }
                await onSubmit({
                  category,
                  amount_paise,
                  incurred_date_ist: date,
                  receipt_sha256: "0".repeat(64),
                  notes,
                  vendor_name: vendor,
                  invoice_ref: invoiceRef,
                });
                onClose();
              } catch (err) {
                setError(err instanceof Error ? err.message : "Invalid expense input");
              }
            }}
          >
            Save Expense
          </Button>
        </div>
      </div>
    </ModalShell>
  );
}

export function ResolveDiffModal({
  diff,
  onClose,
  onResolve,
}: {
  diff: TaxReconDiffDto;
  onClose: () => void;
  onResolve: (
    action: "ACCEPT_BROKER" | "KEEP_TRUEFILL" | "MARK_REVIEWED" | "REIMPORTED" | "OPENING_LOT_ADDED",
    note: string,
  ) => Promise<void>;
}) {
  const [action, setAction] = useState<
    "ACCEPT_BROKER" | "KEEP_TRUEFILL" | "MARK_REVIEWED" | "REIMPORTED" | "OPENING_LOT_ADDED"
  >("MARK_REVIEWED");
  const [note, setNote] = useState("");

  return (
    <ModalShell title={`Resolve Variance (${diff.diff_kind})`} onClose={onClose}>
      <div className="space-y-3 text-xs">
        <p className="font-mono text-sm">Variance: {formatPaiseInr(diff.delta_paise)}</p>
        <div className="space-y-1">
          <Label htmlFor="diff-action">Resolution Action</Label>
          <select
            id="diff-action"
            value={action}
            onChange={(e) =>
              setAction(
                e.target.value as
                  | "ACCEPT_BROKER"
                  | "KEEP_TRUEFILL"
                  | "MARK_REVIEWED"
                  | "REIMPORTED"
                  | "OPENING_LOT_ADDED",
              )
            }
            className="w-full rounded border bg-background px-2 py-1.5"
          >
            <option value="ACCEPT_BROKER">Accept Broker Statement</option>
            <option value="KEEP_TRUEFILL">Keep TrueFill Ledger</option>
            <option value="MARK_REVIEWED">Mark Reviewed (Minor Rounding)</option>
            <option value="REIMPORTED">Re-imported Contract Note</option>
            <option value="OPENING_LOT_ADDED">Opening Lot Added</option>
          </select>
        </div>
        <div className="space-y-1">
          <Label htmlFor="diff-note">Mandatory Audit Note</Label>
          <Input
            id="diff-note"
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="Explain why this variance is resolved..."
          />
        </div>
        <div className="flex justify-end gap-2 pt-2">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={!note.trim()}
            onClick={async () => {
              await onResolve(action, note.trim());
              onClose();
            }}
          >
            Confirm Resolution
          </Button>
        </div>
      </div>
    </ModalShell>
  );
}

export function TotpLockOrAmendModal({
  mode,
  fyLabel,
  onClose,
  onConfirm,
}: {
  mode: "lock" | "amend";
  fyLabel: string;
  onClose: () => void;
  onConfirm: (totpCode: string, reason: string, itrAckNumber?: string) => Promise<void>;
}) {
  const [code, setCode] = useState("");
  const [reason, setReason] = useState("");
  const [itrAck, setItrAck] = useState("");

  return (
    <ModalShell
      title={mode === "lock" ? `Lock ${fyLabel} Snapshot` : `Amend Locked ${fyLabel}`}
      onClose={onClose}
    >
      <div className="space-y-3 text-xs">
        <div className="space-y-1">
          <Label>6-Digit Phone Code (Authenticator App)</Label>
          <TotpCodeInput value={code} onChange={setCode} autoFocus />
        </div>
        <div className="space-y-1">
          <Label htmlFor="tax-modal-reason">Audit Reason</Label>
          <Input
            id="tax-modal-reason"
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            placeholder={
              mode === "lock" ? "FY closed & ready for CA filing" : "Explain amendment..."
            }
          />
        </div>
        {mode === "lock" && (
          <div className="space-y-1">
            <Label htmlFor="tax-itr-ack">ITR-3 Acknowledgement No. (Optional)</Label>
            <Input
              id="tax-itr-ack"
              value={itrAck}
              onChange={(e) => setItrAck(e.target.value)}
              placeholder="15-digit acknowledgement number"
            />
          </div>
        )}
        <div className="flex justify-end gap-2 pt-2">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={code.trim().length !== 6 || (mode === "amend" && !reason.trim())}
            onClick={async () => {
              await onConfirm(code.trim(), reason.trim() || "FY locked by owner", itrAck.trim() || undefined);
              onClose();
            }}
          >
            {mode === "lock" ? (
              <>
                <Lock className="h-3.5 w-3.5" /> Seal &amp; Lock {fyLabel}
              </>
            ) : (
              <>
                <RotateCcw className="h-3.5 w-3.5" /> Start Amendment
              </>
            )}
          </Button>
        </div>
      </div>
    </ModalShell>
  );
}
