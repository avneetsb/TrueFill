export interface TrueFillLogoProps {
  mode?: "LIVE" | "PAPER" | "KILLED" | "PARTIAL";
  size?: number;
  className?: string;
}

const STROKE_BY_MODE: Record<NonNullable<TrueFillLogoProps["mode"]>, string> = {
  LIVE: "#BE123C",
  PAPER: "#1D4ED8",
  KILLED: "#BE123C",
  PARTIAL: "#F59E0B",
};

/**
 * Canonical TrueFill brand mark matching Paper `02.1` (`20×20` rounded dark badge with mode border and crisp `T`).
 */
export function TrueFillLogo({ mode = "PAPER", size = 20, className }: TrueFillLogoProps) {
  const stroke = STROKE_BY_MODE[mode];
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill="none"
      aria-hidden="true"
      className={className}
    >
      <rect x="1.5" y="1.5" width="17" height="17" rx="4" fill="#181B22" stroke={stroke} strokeWidth="1.5" />
      <path d="M5.5 6.5H14.5M10 6.5V14.5" stroke="#F3F5F8" strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
}
