import { useEffect, useState } from "react";

export interface AppFooterProps {
  projectName?: string;
  environment?: string;
  healthStatus?: string;
  activeLabel?: string;
  activeShortcut?: string;
}

function formatIstClock(date: Date): string {
  try {
    return new Intl.DateTimeFormat("en-IN", {
      timeZone: "Asia/Kolkata",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    }).format(date);
  } catch {
    return date.toISOString().slice(11, 19);
  }
}

/**
 * Compact single-line Paper operator footer anchored below the workspace canvas.
 */
export function AppFooter({
  projectName = "TrueFill",
  environment = "dev",
  healthStatus = "ok",
  activeLabel = "Home",
  activeShortcut = "g h",
}: AppFooterProps) {
  const [clock, setClock] = useState(() => formatIstClock(new Date()));

  useEffect(() => {
    const id = window.setInterval(() => setClock(formatIstClock(new Date())), 1000);
    return () => window.clearInterval(id);
  }, []);

  const isHealthy = healthStatus === "ok";

  return (
    <footer
      data-testid="app-footer"
      className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-t border-[#1C2029] bg-[#0E1014] px-4 py-2 text-[11px] text-[#6E7788] sm:px-6"
    >
      <div className="flex flex-wrap items-center gap-2.5">
        <span className="inline-flex items-center gap-1.5 font-medium text-[#A0A8B8]">
          <span
            className={`inline-block h-1.5 w-1.5 rounded-full ${
              isHealthy ? "bg-[#10B981]" : "bg-[#F59E0B]"
            }`}
            aria-hidden="true"
          />
          {projectName}
        </span>
        <span className="rounded border border-[#232730] bg-[#15181E] px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-[#A0A8B8]">
          {environment}
        </span>
        <span className="hidden sm:inline text-[#6E7788]">Automated Only — Intraday MIS</span>
      </div>

      <div className="flex items-center gap-3">
        <span className="hidden md:inline font-mono text-[10px] text-[#6E7788]">
          ⌘K Search · [ Sidebar · {activeShortcut} {activeLabel}
        </span>
        <span className="font-mono text-[11px] tabular-nums text-[#A0A8B8]">{clock} IST</span>
      </div>
    </footer>
  );
}
