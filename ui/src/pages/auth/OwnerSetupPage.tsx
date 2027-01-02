import React, { useMemo, useState } from "react";
import { Check, Copy, Download, ShieldCheck } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";
import { QrCodeSvg } from "./QrCodeSvg";
import { TotpCodeInput } from "./TotpCodeInput";

export interface OwnerSetupPageProps {
  onComplete?: (username: string) => void;
}

function passwordScore(pw: string): { score: number; label: string; valid: boolean } {
  let score = 0;
  if (pw.length >= 12) score += 1;
  if (/[A-Z]/.test(pw)) score += 1;
  if (/[a-z]/.test(pw)) score += 1;
  if (/\d/.test(pw)) score += 1;
  if (/[^A-Za-z0-9]/.test(pw)) score += 1;
  const labels = ["Very weak", "Weak", "Fair", "Good", "Strong", "Very strong"];
  const valid = pw.length >= 12 && /[A-Z]/.test(pw) && /[a-z]/.test(pw) && /\d/.test(pw);
  return { score, label: labels[score] ?? "Weak", valid };
}

export function OwnerSetupPage({ onComplete }: OwnerSetupPageProps) {
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [username, setUsername] = useState("owner");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [idleLockMinutes, setIdleLockMinutes] = useState(15);
  const [maxSessionHours, setMaxSessionHours] = useState(12);
  const [setupToken, setSetupToken] = useState<string | null>(null);
  const [totpBase32, setTotpBase32] = useState<string>("");
  const [totpUri, setTotpUri] = useState<string>("");
  const [verifyCode, setVerifyCode] = useState("");
  const [savedOffline, setSavedOffline] = useState(false);
  const [enrolledCodes, setEnrolledCodes] = useState<string[] | null>(null);
  const [copiedSecret, setCopiedSecret] = useState(false);
  const [copiedCodes, setCopiedCodes] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const strength = useMemo(() => passwordScore(password), [password]);

  const handleStep1 = async (e: React.FormEvent) => {
    e.preventDefault();
    if (username.trim().length < 3) {
      setError("Account name must be at least 3 characters.");
      return;
    }
    if (!strength.valid) {
      setError("Use at least 12 characters with uppercase, lowercase, and numbers.");
      return;
    }
    if (password !== confirmPassword) {
      setError("Master passwords do not match.");
      return;
    }
    setError(null);
    setBusy(true);
    try {
      const init = await api.setupInit(username.trim());
      setSetupToken(init.setup_token);
      setTotpBase32(init.totp_base32);
      setTotpUri(init.totp_otpauth_uri);
      setStep(2);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Failed to start authenticator setup.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handleStep2 = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleanCode = verifyCode.replace(/\D/g, "");
    if (cleanCode.length !== 6) {
      setError("Scan the QR code and enter the 6-digit code shown on your phone.");
      return;
    }
    setError(null);
    setBusy(true);
    try {
      const res = await api.setupComplete({
        username: username.trim(),
        password,
        idle_lock_minutes: idleLockMinutes,
        max_session_hours: maxSessionHours,
        setup_token: setupToken ?? undefined,
        totp_code: cleanCode,
      });
      setPassword("");
      setConfirmPassword("");
      setEnrolledCodes(res.recovery_codes);
      setStep(3);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Could not complete owner setup.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handleCopySecret = async () => {
    try {
      await navigator.clipboard.writeText(totpBase32);
      setCopiedSecret(true);
      window.setTimeout(() => setCopiedSecret(false), 2000);
    } catch {
      // Ignore clipboard permission errors
    }
  };

  const handleCopyCodes = async () => {
    if (!enrolledCodes) return;
    try {
      await navigator.clipboard.writeText(enrolledCodes.join("\n"));
      setCopiedCodes(true);
      window.setTimeout(() => setCopiedCodes(false), 2000);
    } catch {
      // Ignore clipboard errors
    }
  };

  const handleDownloadCodes = () => {
    if (!enrolledCodes) return;
    const text = [
      "TrueFill One-Time Recovery Codes",
      `Account: ${username.trim()}`,
      `Generated: ${new Date().toISOString()}`,
      "Keep these offline in a safe place. Each code works only once.",
      "",
      ...enrolledCodes.map((c, i) => `${String(i + 1).padStart(2, " ")}. ${c}`),
    ].join("\n");
    const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "truefill-recovery-codes.txt";
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-[#0A0B0D] px-4 py-8 text-[#F3F5F8]">
      <section
        aria-label="First-Time Owner Setup"
        className="w-full max-w-xl rounded-2xl border border-[#232730] bg-[#0F141C] p-6 shadow-2xl sm:p-7"
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-emerald-500/40 bg-emerald-500/15 text-emerald-300">
              <ShieldCheck className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-lg font-semibold">First-Time Owner Setup</h1>
              <p className="text-xs text-[#A0A8B8]">
                Create your single-owner account, pair your phone app, and save backup codes.
              </p>
            </div>
          </div>
          <span className="shrink-0 rounded-full border border-[#323846] bg-[#15181E] px-2.5 py-0.5 font-mono text-[11px] text-[#A0A8B8]">
            Step {step} / 3
          </span>
        </div>

        <div className="mt-4 grid grid-cols-3 gap-1.5">
          {[1, 2, 3].map((n) => (
            <div
              key={n}
              className={`h-1.5 rounded-full ${step >= n ? "bg-[#2563EB]" : "bg-[#1C2029]"}`}
            />
          ))}
        </div>

        {error && (
          <div
            role="alert"
            className="mt-4 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </div>
        )}

        {step === 1 && (
          <form onSubmit={(e) => void handleStep1(e)} className="mt-5 space-y-3.5">
            <label className="block text-xs font-medium text-[#A0A8B8]">
              Owner Username
              <input
                aria-label="Owner Username"
                autoComplete="username"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8] outline-none focus:border-[#3B82F6]"
              />
            </label>
            <label className="block text-xs font-medium text-[#A0A8B8]">
              Master Password (12+ chars)
              <input
                aria-label="Master Password"
                type="password"
                autoComplete="new-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8] outline-none focus:border-[#3B82F6]"
              />
            </label>
            <div className="space-y-1">
              <div className="flex justify-between text-[11px] text-[#A0A8B8]">
                <span>Password Strength</span>
                <span>{strength.label}</span>
              </div>
              <div className="grid grid-cols-5 gap-1">
                {[1, 2, 3, 4, 5].map((i) => (
                  <div
                    key={i}
                    className={`h-1 rounded-full ${
                      strength.score >= i
                        ? strength.score >= 4
                          ? "bg-emerald-500"
                          : "bg-amber-500"
                        : "bg-[#1C2029]"
                    }`}
                  />
                ))}
              </div>
            </div>
            <label className="block text-xs font-medium text-[#A0A8B8]">
              Confirm Master Password
              <input
                aria-label="Confirm Master Password"
                type="password"
                autoComplete="new-password"
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8] outline-none focus:border-[#3B82F6]"
              />
            </label>
            <div className="grid grid-cols-2 gap-3">
              <label className="block text-xs font-medium text-[#A0A8B8]">
                Auto-Lock After Idle
                <select
                  aria-label="Auto-Lock Minutes"
                  value={idleLockMinutes}
                  onChange={(e) => setIdleLockMinutes(Number(e.target.value))}
                  className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-2.5 py-2 text-xs text-[#F3F5F8]"
                >
                  <option value={5}>5 minutes</option>
                  <option value={15}>15 minutes (recommended)</option>
                  <option value={30}>30 minutes</option>
                  <option value={60}>60 minutes</option>
                </select>
              </label>
              <label className="block text-xs font-medium text-[#A0A8B8]">
                Max Sign-In Duration
                <select
                  aria-label="Max Session Hours"
                  value={maxSessionHours}
                  onChange={(e) => setMaxSessionHours(Number(e.target.value))}
                  className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-2.5 py-2 text-xs text-[#F3F5F8]"
                >
                  <option value={8}>8 hours</option>
                  <option value={12}>12 hours (recommended)</option>
                  <option value={24}>24 hours</option>
                </select>
              </label>
            </div>
            <button
              type="submit"
              disabled={busy}
              className="mt-2 w-full rounded-lg bg-[#2563EB] px-4 py-2.5 text-sm font-semibold text-white hover:bg-[#1D4ED8] disabled:opacity-50"
            >
              {busy ? "Preparing Phone Setup..." : "Create Owner Account & Pair Phone App"}
            </button>
          </form>
        )}

        {step === 2 && (
          <form onSubmit={(e) => void handleStep2(e)} className="mt-5 space-y-4">
            <div className="flex flex-col items-center gap-4 rounded-xl border border-[#232730] bg-[#090C11] p-4 sm:flex-row">
              <div className="shrink-0">
                <QrCodeSvg value={totpUri} size={160} label="Scan with your authenticator app" />
              </div>
              <div className="w-full space-y-2 text-xs">
                <p className="font-semibold text-[#F3F5F8]">
                  Scan this QR code in your authenticator app
                </p>
                <p className="text-[#A0A8B8]">
                  Works offline with Google Authenticator, 1Password, Apple Passwords, or Ente Auth.
                  SMS codes are never used.
                </p>
                <div className="rounded-lg border border-[#323846] bg-[#0F141C] p-2">
                  <p className="text-[10px] uppercase tracking-wider text-[#6E7788]">
                    Manual Setup Key
                  </p>
                  <div className="mt-1 flex items-center justify-between gap-2">
                    <code className="break-all font-mono text-[11px] text-[#93C5FD]">
                      {totpBase32}
                    </code>
                    <button
                      type="button"
                      onClick={() => void handleCopySecret()}
                      className="shrink-0 rounded border border-[#323846] px-2 py-1 text-[10px] text-[#D5DCE6] hover:bg-[#1F242E]"
                    >
                      {copiedSecret ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <TotpCodeInput
              label="Enter First 6-Digit Code to Confirm"
              inputAriaLabel="Verify Pairing 6-Digit Code"
              value={verifyCode}
              onChange={setVerifyCode}
              autoFocus={true}
            />

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setStep(1)}
                className="rounded-lg border border-[#323846] px-4 py-2.5 text-xs text-[#A0A8B8] hover:bg-[#181B22]"
              >
                Back
              </button>
              <button
                type="submit"
                disabled={busy || verifyCode.length !== 6}
                className="flex-1 rounded-lg bg-[#2563EB] px-4 py-2.5 text-sm font-semibold text-white hover:bg-[#1D4ED8] disabled:opacity-50"
              >
                {busy ? "Enrolling Account..." : "Verify & Generate Recovery Codes"}
              </button>
            </div>
          </form>
        )}

        {step === 3 && enrolledCodes && (
          <div className="mt-5 space-y-4">
            <div className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200">
              <p className="font-semibold text-amber-100">
                Save these 10 one-time recovery codes offline now.
              </p>
              <p className="mt-0.5 text-[11px] text-amber-200/85">
                They will never be shown again. Store them in a printed note or offline password
                manager.
              </p>
            </div>
            <ul className="grid grid-cols-2 gap-2 font-mono text-xs">
              {enrolledCodes.map((code) => (
                <li
                  key={code}
                  className="rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-center tracking-wider text-[#F3F5F8]"
                >
                  {code}
                </li>
              ))}
            </ul>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={handleDownloadCodes}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[#323846] bg-[#181B22] px-3 py-2 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
              >
                <Download className="h-3.5 w-3.5" />
                Download .txt
              </button>
              <button
                type="button"
                onClick={() => void handleCopyCodes()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-[#323846] bg-[#181B22] px-3 py-2 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
              >
                {copiedCodes ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                {copiedCodes ? "Copied!" : "Copy All"}
              </button>
            </div>
            <label className="flex items-center gap-2 text-xs text-[#D5DCE6]">
              <input
                type="checkbox"
                checked={savedOffline}
                onChange={(e) => setSavedOffline(e.target.checked)}
              />
              I have saved my recovery codes offline
            </label>
            <button
              type="button"
              disabled={!savedOffline}
              onClick={() => onComplete?.(username.trim())}
              className="w-full rounded-lg bg-emerald-600 px-4 py-2.5 text-sm font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
            >
              Continue to Command Center
            </button>
          </div>
        )}
      </section>
    </div>
  );
}
