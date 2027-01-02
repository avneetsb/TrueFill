import React, { useEffect, useRef, useState } from "react";

export interface TotpCodeInputProps {
  value: string;
  onChange: (value: string) => void;
  label?: string;
  inputAriaLabel?: string;
  id?: string;
  disabled?: boolean;
  autoFocus?: boolean;
  showCountdown?: boolean;
  helperText?: string;
}

function secondsLeftInWindow(): number {
  const sec = Math.floor(Date.now() / 1000) % 30;
  return 30 - sec;
}

/**
 * 6-digit offline authenticator code input (`inputMode="numeric"`, paste-friendly)
 * with live 30-second UTC window countdown bar (Paper `01.1`, `01.2`, `01.3`, `18.5`).
 */
export function TotpCodeInput({
  value,
  onChange,
  label = "6-Digit Phone Code",
  inputAriaLabel = "6-Digit Phone Code",
  id,
  disabled = false,
  autoFocus = false,
  showCountdown = true,
  helperText = "Offline 30s rolling code · Never SMS OTP",
}: TotpCodeInputProps) {
  const [remaining, setRemaining] = useState<number>(secondsLeftInWindow);
  const boxRefs = useRef<Array<HTMLInputElement | null>>([]);
  const clean = value.replace(/\D/g, "").slice(0, 6);

  useEffect(() => {
    if (!showCountdown) return;
    const timer = window.setInterval(() => {
      setRemaining(secondsLeftInWindow());
    }, 1000);
    return () => window.clearInterval(timer);
  }, [showCountdown]);

  const setDigitAt = (index: number, raw: string) => {
    const digits = raw.replace(/\D/g, "");
    if (digits.length > 1) {
      const merged = (clean.slice(0, index) + digits).slice(0, 6);
      onChange(merged);
      const nextIdx = Math.min(5, merged.length);
      boxRefs.current[nextIdx]?.focus();
      return;
    }
    const chars = Array.from({ length: 6 }, (_, i) => clean[i] ?? "");
    chars[index] = digits;
    const joined = chars.join("").replace(/\s/g, "").slice(0, 6);
    onChange(joined);
    if (digits && index < 5) {
      boxRefs.current[index + 1]?.focus();
    }
  };

  const handleKeyDown = (index: number, e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Backspace" && !clean[index] && index > 0) {
      boxRefs.current[index - 1]?.focus();
    } else if (e.key === "ArrowLeft" && index > 0) {
      boxRefs.current[index - 1]?.focus();
    } else if (e.key === "ArrowRight" && index < 5) {
      boxRefs.current[index + 1]?.focus();
    }
  };

  const pct = Math.round((remaining / 30) * 100);
  const barColor = remaining <= 6 ? "#f59e0b" : "#3b82f6";

  return (
    <div className="space-y-1.5" data-testid="totp-code-input">
      <div className="flex items-center justify-between gap-2 text-xs">
        <label htmlFor={id ?? undefined} className="font-medium text-[#A0A8B8]">
          {label}
        </label>
        {showCountdown && (
          <span
            className={`font-mono text-[11px] tabular-nums ${
              remaining <= 6 ? "text-amber-300" : "text-[#93C5FD]"
            }`}
          >
            {remaining}s left
          </span>
        )}
      </div>

      {/* Primary accessible input mirrored by 6 crisp OTP cells on desktop */}
      <input
        id={id}
        aria-label={inputAriaLabel}
        inputMode="numeric"
        autoComplete="one-time-code"
        maxLength={6}
        autoFocus={autoFocus}
        disabled={disabled}
        value={clean}
        placeholder="000000"
        onChange={(e) => onChange(e.target.value.replace(/\D/g, "").slice(0, 6))}
        className="sr-only"
      />

      <div className="grid grid-cols-6 gap-2" role="group" aria-label={label}>
        {Array.from({ length: 6 }, (_, idx) => (
          <input
            key={idx}
            ref={(el) => {
              boxRefs.current[idx] = el;
            }}
            type="text"
            inputMode="numeric"
            autoComplete={idx === 0 ? "one-time-code" : "off"}
            maxLength={6}
            disabled={disabled}
            aria-label={`${inputAriaLabel} digit ${idx + 1}`}
            value={clean[idx] ?? ""}
            onChange={(e) => setDigitAt(idx, e.target.value)}
            onKeyDown={(e) => handleKeyDown(idx, e)}
            onPaste={(e) => {
              const pasted = e.clipboardData.getData("text").replace(/\D/g, "").slice(0, 6);
              if (pasted) {
                e.preventDefault();
                onChange(pasted);
                boxRefs.current[Math.min(5, pasted.length - 1)]?.focus();
              }
            }}
            className="h-10 w-full rounded-lg border border-[#323846] bg-[#090C11] text-center font-mono text-base font-semibold text-[#F3F5F8] outline-none transition-colors focus:border-[#3B82F6] focus:ring-1 focus:ring-[#3B82F6] disabled:opacity-50"
          />
        ))}
      </div>

      {showCountdown && (
        <div className="h-1 w-full overflow-hidden rounded-full bg-[#1C2029]">
          <div
            className="h-full transition-all duration-1000 ease-linear"
            style={{ width: `${pct}%`, backgroundColor: barColor }}
          />
        </div>
      )}
      {helperText && <p className="text-[11px] text-[#6E7788]">{helperText}</p>}
    </div>
  );
}
