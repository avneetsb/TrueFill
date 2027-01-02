import React from "react";

/** Paper Design Snapshot: 12.7 · Symbol Picker — Pin/Exclude & Disk (1440px, artboard `aP3T`). */
export default function Screen12_7() {
  const diskRows = [
    { label: "NIFTY (Dhan F&O · Tier-A)", size: "3.8 GB (5-yr)", badge: "Pinned · Open Trade", pinned: true },
    { label: "BANKNIFTY (Dhan F&O · Tier-A)", size: "3.2 GB (5-yr)", badge: "Auto-Ranked #2", pinned: false },
    { label: "RELIANCE (Zerodha EQ · Tier-A)", size: "0.9 GB (5-yr)", badge: "Pinned · Open Trade", pinned: true },
    { label: "GOLDM (Fyers MCX · Tier-A)", size: "1.1 GB (5-yr)", badge: "Auto-Ranked #1 MCX", pinned: false },
  ];

  return (
    <div
      id="aP3T"
      data-paper-screen="12.7"
      data-viewport="1440px"
      className="flex min-h-screen w-[1440px] flex-col overflow-clip bg-bg-canvas font-sans text-text-primary"
    >
      <header className="flex h-12 items-center justify-between border-b border-border-subtle bg-bg-surface px-6 text-xs">
        <span className="font-semibold text-text-primary">TrueFill · Live Mode</span>
        <span className="rounded bg-bg-surface-raised px-2 py-0.5 font-mono text-text-secondary">
          12.7 · Desktop 1440px
        </span>
      </header>
      <div className="flex w-full flex-1">
        <aside className="hidden w-56 shrink-0 border-r border-border-subtle bg-bg-surface p-4 text-xs text-text-secondary md:block">
          <div className="rounded bg-bg-surface-raised px-3 py-2 font-medium text-text-primary">
            Symbol Picker
          </div>
        </aside>
        <main className="flex grow flex-col gap-4 bg-bg-canvas px-6 py-5">
          <div className="flex items-center justify-between gap-4">
            <div className="flex flex-col gap-1">
              <h1 className="text-[20px] font-bold text-text-primary">
                Symbol Picker — Pin / Exclude Action, Open-Trade Lock Guard &amp; Per-Symbol Disk Budget
              </h1>
              <p className="text-sm text-text-secondary">
                Control Tier-A / Tier-B universe safely — symbols holding an open position or pending approval are automatically locked
              </p>
            </div>
            <span className="shrink-0 rounded-full border border-profit-text/30 bg-bg-surface-raised px-3 py-1 text-xs font-medium text-profit-text">
              42 Active · 28.4 / 45 GB
            </span>
          </div>

          <div className="flex gap-4">
            <section className="flex grow flex-col gap-3 rounded-xl border border-border-subtle bg-bg-surface p-4">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-text-primary">
                    Per-Symbol 5-Year Storage Footprint &amp; Pin Status
                  </h2>
                  <p className="text-xs text-text-secondary">
                    Transparent disk impact per tracked underlying (~15 GB/yr live cap)
                  </p>
                </div>
                <span className="rounded bg-bg-surface-raised px-2 py-0.5 text-xs text-text-body">
                  Tier-A (12) + Tier-B (30)
                </span>
              </div>
              <div className="flex flex-col gap-2">
                {diskRows.map((row) => (
                  <div
                    key={row.label}
                    className="flex items-center justify-between rounded-sm bg-bg-surface-raised p-2"
                  >
                    <span className="font-mono text-xs text-text-body">{row.label}</span>
                    <span className="font-mono text-xs text-text-body">{row.size}</span>
                    <span
                      className={`rounded px-2 py-0.5 text-[11px] font-medium ${
                        row.pinned
                          ? "bg-amber-500/15 text-amber-300"
                          : "bg-emerald-500/15 text-profit-text"
                      }`}
                    >
                      {row.badge}
                    </span>
                  </div>
                ))}
              </div>
            </section>

            <section className="flex w-[500px] shrink-0 flex-col gap-3 rounded-xl border border-amber-500/40 bg-bg-surface p-4">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-text-primary">
                    Cannot Exclude RELIANCE Right Now
                  </h2>
                  <p className="text-xs text-text-secondary">
                    Open-position &amp; approval safety lock prevents stranding active risk
                  </p>
                </div>
                <span className="rounded bg-amber-500/20 px-2 py-0.5 text-[11px] font-medium text-amber-300">
                  Lock Protected
                </span>
              </div>
              <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-200">
                <div className="font-semibold">Active Position Holds Lock (340 Shares Open)</div>
                <p className="mt-1 text-text-body">
                  RELIANCE currently has an open Zerodha EQ MIS position (+₹3,098). TrueFill blocks exclusion until the trade closes flat.
                </p>
              </div>
            </section>
          </div>
        </main>
      </div>
    </div>
  );
}
