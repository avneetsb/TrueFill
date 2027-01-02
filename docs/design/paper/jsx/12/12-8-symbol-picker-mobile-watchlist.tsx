import React from "react";

/** Paper Design Snapshot: 12.8 · Symbol Picker — Mobile Watchlist (390px, artboard `aP3U`). */
export default function Screen12_8() {
  const rows = [
    { label: "#1 NIFTY · Score 94", badge: "Pinned", tone: "pinned" as const },
    { label: "#2 RELIANCE · Score 89", badge: "Open Lock", tone: "pinned" as const },
    { label: "#3 GOLDM · Score 86", badge: "Tier-A", tone: "ok" as const },
    { label: "ZEEL · F&O Ban", badge: "Blocked", tone: "danger" as const },
  ];

  return (
    <div
      id="aP3U"
      data-paper-screen="12.8"
      data-viewport="390px"
      className="flex min-h-screen w-[390px] flex-col overflow-clip bg-bg-canvas font-sans text-text-primary"
    >
      <header className="flex h-11 items-center justify-between border-b border-border-subtle bg-bg-surface px-3 text-xs">
        <span className="font-semibold text-text-primary">TrueFill · Live</span>
        <span className="font-mono text-text-secondary">12.8 · Mobile</span>
      </header>
      <main className="flex flex-1 flex-col gap-[10px] p-3">
        <div className="flex items-center justify-between">
          <h1 className="text-base font-bold text-text-primary">Symbol Picker</h1>
          <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[11px] font-medium text-profit-text">
            42 Active
          </span>
        </div>
        <div className="flex flex-col gap-[7px] rounded-[10px] border border-solid border-border-subtle bg-bg-surface p-3">
          {rows.map((row) => (
            <div key={row.label} className="flex items-center justify-between gap-2">
              <span
                className={`text-sm ${
                  row.tone === "danger"
                    ? "text-text-secondary"
                    : "font-semibold text-text-primary"
                }`}
              >
                {row.label}
              </span>
              <span
                className={`rounded px-2 py-0.5 text-[11px] font-medium ${
                  row.tone === "pinned"
                    ? "bg-amber-500/15 text-amber-300"
                    : row.tone === "danger"
                      ? "bg-red-500/15 text-red-300"
                      : "bg-emerald-500/15 text-profit-text"
                }`}
              >
                {row.badge}
              </span>
            </div>
          ))}
        </div>
      </main>
      <nav className="flex h-14 items-center justify-around border-t border-border-subtle bg-bg-surface text-[11px] text-text-secondary">
        <span>Home</span>
        <span>Actions (3)</span>
        <span>Alerts (2)</span>
        <span className="font-semibold text-text-primary">More</span>
      </nav>
    </div>
  );
}
