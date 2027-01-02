/**
 * Paper Mirror: `09.7 · AI — Pause Discovery, Budgets & Reset` (Artboard `aORP`, 1440px).
 * Matches the live Paper design in `01MAYYT75FV1GRP7ZD07TTWTFZ` (`Page 09 · AI & Market Mood`).
 */
export function Paper097AiPauseDiscoveryBudgetsAndReset() {
  return (
    <div className="min-h-screen bg-[#0a0e16] text-slate-100 p-6 space-y-6" data-paper-artboard="aORP">
      <header className="flex flex-wrap items-center justify-between gap-4 border-b border-slate-800 pb-4">
        <div>
          <h1 className="text-xl font-semibold">
            AI &amp; Market Mood — Pause Overnight Discovery, Nightly Budgets &amp; Reset Paused Helper
          </h1>
          <p className="text-xs text-slate-400">
            Off-market discovery controls stay isolated from live orders, risk limits, and Emergency Stop.
          </p>
        </div>
        <span className="rounded-full border border-emerald-500/40 bg-emerald-500/10 px-3 py-1 text-xs font-medium text-emerald-300">
          Live Trading Isolated
        </span>
      </header>

      <section className="rounded-xl border border-slate-800 bg-[#0f141e] p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold">Overnight Discovery Control &amp; Nightly Budgets</h2>
          <span className="rounded-full bg-amber-500/15 px-3 py-1 text-xs text-amber-300">
            Paused Independently
          </span>
        </div>

        <div className="flex items-center justify-between rounded-lg border border-amber-500/40 bg-amber-500/10 p-4">
          <div>
            <p className="text-sm font-semibold text-amber-200">Pause Overnight Discovery</p>
            <p className="text-xs text-amber-100/80">
              New idea searches are stopped while existing practice slots and live trading keep running safely.
            </p>
          </div>
          <span className="rounded bg-amber-500/25 px-2.5 py-1 font-mono text-xs font-semibold text-amber-200">
            PAUSED
          </span>
        </div>

        <div className="grid gap-4 sm:grid-cols-3">
          <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-3">
            <p className="text-xs text-slate-400">Max Nightly Trials</p>
            <p className="mt-1 font-mono text-lg font-semibold">2,500</p>
          </div>
          <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-3">
            <p className="text-xs text-slate-400">Max GPU Hours</p>
            <p className="mt-1 font-mono text-lg font-semibold">4.0 hrs</p>
          </div>
          <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-3">
            <p className="text-xs text-slate-400">Practice Slot Cap</p>
            <p className="mt-1 font-mono text-lg font-semibold">10 Active Max</p>
          </div>
        </div>

        <div className="flex justify-end">
          <button
            type="button"
            className="rounded-lg bg-blue-600 px-4 py-2 text-xs font-semibold text-white hover:bg-blue-500"
          >
            Save Budget Limits
          </button>
        </div>
      </section>

      <section className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-blue-500/30 bg-blue-500/5 p-4 text-xs">
        <div>
          <p className="font-semibold text-blue-200">Host Local AI Engine · Splash (:8000/v1)</p>
          <p className="text-slate-300">
            mlx-community/Qwen3.6-35B-A3B-6bit (~224 tok/s · $0/day · oMLX compatible)
          </p>
        </div>
        <span className="font-medium text-blue-300">Configure in This Machine →</span>
      </section>

      <section className="max-w-md rounded-xl border border-slate-700 bg-[#0f141e] p-5 space-y-3 shadow-2xl">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold">Reset Paused AI Helper (6-Digit Phone Code)</h3>
          <span className="rounded bg-emerald-500/15 px-2 py-0.5 text-[11px] text-emerald-300">
            Drift Cleared
          </span>
        </div>
        <label className="block text-xs text-slate-400">
          6-Digit Phone Code (Authenticator App)
        </label>
        <div className="grid grid-cols-6 gap-2 font-mono text-center text-sm">
          {["•", "•", "•", "•", "•", "•"].map((d, i) => (
            <div key={i} className="rounded border border-slate-700 bg-slate-900 py-2">
              {d}
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
