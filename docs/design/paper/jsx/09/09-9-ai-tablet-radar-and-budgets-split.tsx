/**
 * Paper Mirror: `09.9 · AI — Tablet Radar & Budgets Split` (Artboard `aORR`, 768px).
 * Matches the live Paper design in `01MAYYT75FV1GRP7ZD07TTWTFZ` (`Page 09 · AI & Market Mood`).
 */
export function Paper099AiTabletRadarAndBudgetsSplit() {
  return (
    <div
      className="mx-auto flex min-h-screen w-[768px] bg-[#0a0e16] text-slate-100 border-x border-slate-800"
      data-paper-artboard="aORR"
    >
      <aside className="w-16 shrink-0 border-r border-slate-800 bg-[#0f141e] flex flex-col items-center py-4 gap-4 text-[10px] text-slate-400">
        <span>Home</span>
        <span className="rounded bg-blue-600/20 px-2 py-1 text-blue-300">AI</span>
        <span>Lab</span>
        <span>Risk</span>
      </aside>

      <main className="flex-1 p-5 space-y-5">
        <header className="flex items-center justify-between border-b border-slate-800 pb-3">
          <div>
            <p className="text-[11px] text-slate-400">SafetyHeader · All Guards Active</p>
            <h1 className="text-lg font-semibold">AI &amp; Market Mood · Tablet</h1>
          </div>
          <button
            type="button"
            className="rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-1.5 text-xs font-medium text-amber-300"
          >
            Pause Discovery
          </button>
        </header>

        <div className="grid grid-cols-2 gap-4">
          <section className="rounded-xl border border-slate-800 bg-[#0f141e] p-4 space-y-3">
            <h2 className="text-sm font-semibold">Market Mood Radar</h2>
            <div className="flex items-center justify-between text-xs">
              <span>Steady</span>
              <span className="font-mono font-semibold text-emerald-300">82%</span>
            </div>
            <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-3 text-xs">
              <p className="text-slate-400">Shock Alert Meter</p>
              <p className="mt-1 font-mono text-base font-semibold text-emerald-300">Low (0.04)</p>
            </div>
          </section>

          <section className="rounded-xl border border-slate-800 bg-[#0f141e] p-4 space-y-3">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-semibold">AI Helpers vs Simple Rules</h2>
              <span className="rounded bg-emerald-500/15 px-2 py-0.5 font-mono text-[11px] text-emerald-300">
                +14% Edge
              </span>
            </div>
            <ul className="space-y-2 text-xs text-slate-300">
              <li className="flex justify-between rounded border border-slate-800 px-3 py-2">
                <span>Regime Classifier v4</span>
                <span className="text-emerald-300">Active</span>
              </li>
              <li className="flex justify-between rounded border border-slate-800 px-3 py-2">
                <span>Exit Timing RL Critic</span>
                <span className="font-mono text-blue-300">+11% PF</span>
              </li>
              <li className="flex justify-between rounded border border-slate-800 px-3 py-2">
                <span>Active Practice Slots</span>
                <span className="font-mono">6 / 10</span>
              </li>
            </ul>
          </section>
        </div>
      </main>
    </div>
  );
}
