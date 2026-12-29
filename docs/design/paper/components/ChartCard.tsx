export default function ChartCard({
  title = 'Intraday Net Profit Curve',
  subtitle = 'Combined across Dhan, Zerodha & Fyers · Exact IST timestamps',
  emphasis = 'default',
  accent = 'profit',
  summaryMetric = '+₹1,24,850.50',
  summaryDelta = 'Peak +₹1,39,400 · Max Dip -₹14,200',
  legendA = 'Live Net P&L',
  legendB = 'Zero Line',
  takeawayText = 'Smooth upward trend held after 11:00 IST with tight drawdowns inside your daily cap.',
  children,
  style,
}: {
  title?: string;
  subtitle?: string;
  emphasis?: 'hero' | 'default';
  accent?: 'profit' | 'info' | 'warn' | 'loss';
  summaryMetric?: string;
  summaryDelta?: string;
  legendA?: string;
  legendB?: string;
  takeawayText?: string;
  children?: JSX.Element[];
} & { style?: React.CSSProperties }) {
  const accentColor: Record<string, string> = {
    profit: 'var(--color-profit)',
    info: 'var(--color-paper-bright)',
    warn: 'var(--color-warn)',
    loss: 'var(--color-loss)',
  };
  const col = accentColor[accent] ?? accentColor.profit;
  const isHero = emphasis === 'hero';
  return (
    <div layer-name={`Chart card · ${title}`} style={{ display: 'flex', flexDirection: 'column', width: '100%', borderRadius: 8, backgroundColor: isHero ? 'var(--color-bg-surface-raised)' : 'var(--color-bg-surface)', border: `1px solid ${isHero ? 'var(--color-border-strong)' : 'var(--color-border-subtle)'}`, overflow: 'hidden', ...style }}>
      <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: 12, padding: '14px 18px 10px', backgroundImage: isHero ? 'linear-gradient(180deg, rgba(16,185,129,0.08) 0%, rgba(18,20,24,0) 100%)' : 'none' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 14, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '18px' }}>{title}</span>
          {subtitle && <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>{subtitle}</span>}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end', gap: 2, flexShrink: 0 }}>
          {summaryMetric && <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 16, fontWeight: 700, color: col, lineHeight: '20px' }}>{summaryMetric}</span>}
          {summaryDelta && <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', lineHeight: '14px' }}>{summaryDelta}</span>}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', padding: '0 18px 12px', gap: 8 }}>
        {children}
        {(legendA || legendB) && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
            {legendA && <div style={{ display: 'flex', alignItems: 'center', gap: 5 }}><div style={{ width: 8, height: 3, borderRadius: 9999, backgroundColor: col }} /><span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-secondary)' }}>{legendA}</span></div>}
            {legendB && <div style={{ display: 'flex', alignItems: 'center', gap: 5 }}><div style={{ width: 8, height: 2, borderRadius: 9999, backgroundColor: 'var(--color-border-strong)' }} /><span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>{legendB}</span></div>}
          </div>
        )}
      </div>
      {takeawayText && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '9px 18px', backgroundColor: 'var(--color-bg-chrome)', borderTop: '1px solid var(--color-border-row)' }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: 'var(--color-info-text)', whiteSpace: 'nowrap' }}>Takeaway:</span>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>{takeawayText}</span>
        </div>
      )}
    </div>
  );
}
