/**
 * Paper Mirror: `09.8 · AI — Mobile Mood & Practice Funnel` (Artboard `aORQ`, 390px).
 * Matches the live Paper design in `01MAYYT75FV1GRP7ZD07TTWTFZ` (`Page 09 · AI & Market Mood`).
 */
export function Paper098AiMobileMoodAndPracticeFunnel() {
  return (
    <div
      className="mx-auto min-h-screen w-[390px] bg-[#0a0e16] text-slate-100 flex flex-col justify-between border-x border-slate-800"
      data-paper-artboard="aORQ"
    >
      <div className="p-4 space-y-4">
        <header className="flex items-center justify-between border-b border-slate-800 pb-3">
          <div>
            <p className="text-[11px] text-slate-400">SafetyHeader · Live Guards On</p>
            <h1 className="text-lg font-semibold">AI &amp; Market Mood</h1>
          </div>
          <span className="rounded-full bg-emerald-500/15 px-2.5 py-1 text-xs font-medium text-emerald-300">
            Uptrend · 82%
          </span>
        </header>

        <section className="rounded-xl border border-slate-800 bg-[#0f141e] p-4 space-y-3">
          <h2 className="text-sm font-semibold">Live Market Mood Probabilities</h2>
          {[
            { label: "Steady Uptrend", pct: "82%", width: "82%", color: "bg-emerald-500" },
            { label: "Calm Range", pct: "14%", width: "14%", color: "bg-blue-500" },
            { label: "Shock / High Vol", pct: "4% (Safe)", width: "4%", color: "bg-amber-500" },
          ].map((row) => (
            <div key={row.label} className="space-y-1 text-xs">
              <div className="flex justify-between">
                <span>{row.label}</span>
                <span className="font-mono font-semibold">{row.pct}</span>
              </div>
              <div className="h-2 rounded-full bg-slate-800 overflow-hidden">
                <div className={`h-full rounded-full ${row.color}`} style={{ width: row.width }} />
              </div>
            </div>
          ))}
        </section>

        <section className="rounded-xl border border-slate-800 bg-[#0f141e] p-4 space-y-2">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold">Overnight AI Funnel</h2>
            <span className="rounded border border-slate-700 px-2 py-0.5 font-mono text-[11px]">
              6 / 10 Slots
            </span>
          </div>
          <p className="text-xs text-slate-300">
            1,420 Explored → 18 Passed → 6 Practice → 1 Ready
          </p>
        </section>
      </div>

      <nav className="grid grid-cols-4 border-t border-slate-800 bg-[#0f141e] py-3 text-center text-[11px] text-slate-400">
        <span>Home</span>
        <span className="font-semibold text-blue-400">AI Mood</span>
        <span>Discovery</span>
        <span>Risk</span>
      </nav>
    </div>
  );
}
