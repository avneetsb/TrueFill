import React from "react";

/** Paper Design Snapshot: 12.9 · Symbol Picker — Tablet Ranks & Locks (768px, artboard `aP3V`). */
export default function Screen12_9() {
  const brokers = [
    { label: "Dhan F&O: NIFTY / BANKNIFTY", score: "94 / 91" },
    { label: "Zerodha EQ: RELIANCE / TCS", score: "89 / 85" },
    { label: "Fyers MCX: GOLDM / CRUDEOILM", score: "86 / 83" },
  ];
  const blocked = ["ZEEL · NSE F&O Ban", "IDEA · ASM Stage 4"];

  return (
    <div
      id="aP3V"
      data-paper-screen="12.9"
      data-viewport="768px"
      className="flex min-h-screen w-[768px] flex-col overflow-clip bg-bg-canvas font-sans text-text-primary"
    >
      <header className="flex h-12 items-center justify-between border-b border-border-subtle bg-bg-surface px-4 text-xs">
        <span className="font-semibold text-text-primary">TrueFill · Live</span>
        <span className="font-mono text-text-secondary">12.9 · Tablet 768px</span>
      </header>
      <div className="flex w-full flex-1">
        <aside className="w-14 shrink-0 border-r border-border-subtle bg-bg-surface p-2 text-center text-[10px] text-text-secondary">
          SP
        </aside>
        <main className="flex grow flex-col gap-3 px-4 py-[14px]">
          <div className="flex items-center justify-between">
            <h1 className="text-lg font-bold text-text-primary">Symbol Picker · Tablet</h1>
            <span className="rounded-full bg-emerald-500/15 px-3 py-1 text-xs font-medium text-profit-text">
              12 Tier-A · 30 Tier-B
            </span>
          </div>
          <div className="flex gap-3">
            <section className="flex grow flex-col gap-2 rounded-xl border border-border-subtle bg-bg-surface p-4">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-text-primary">Top Ranked Per Broker</h2>
                  <p className="text-xs text-text-secondary">7-factor integer bps score</p>
                </div>
                <span className="rounded bg-bg-surface-raised px-2 py-0.5 text-[11px] text-text-body">
                  Auto-Refreshed
                </span>
              </div>
              <div className="flex flex-col gap-[7px]">
                {brokers.map((row) => (
                  <div key={row.label} className="flex items-center justify-between gap-2">
                    <span className="font-mono text-xs text-text-body">{row.label}</span>
                    <span className="font-mono text-xs text-profit-text">{row.score}</span>
                  </div>
                ))}
              </div>
            </section>

            <section className="flex grow flex-col gap-2 rounded-xl border border-border-subtle bg-bg-surface p-4">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-text-primary">
                    Auto-Excluded &amp; Ban Guard
                  </h2>
                  <p className="text-xs text-text-secondary">SEBI PCA / T2T / F&amp;O Ban list</p>
                </div>
                <span className="rounded bg-amber-500/20 px-2 py-0.5 text-[11px] font-medium text-amber-300">
                  6 Blocked
                </span>
              </div>
              <div className="flex flex-col gap-[7px]">
                {blocked.map((label) => (
                  <div key={label} className="flex items-center justify-between gap-2">
                    <span className="text-xs text-text-body">{label}</span>
                    <span className="rounded bg-red-500/15 px-2 py-0.5 text-[11px] font-medium text-red-300">
                      Blocked
                    </span>
                  </div>
                ))}
              </div>
            </section>
          </div>
        </main>
      </div>
    </div>
  );
}
