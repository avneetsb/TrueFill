export default function TooltipPopover({
  title = 'NIFTY 24500 CE · Dhan',
  accent = 'profit',
  arrow = 'bottom',
  metricLabel = 'Net Profit',
  metricValue = '+₹22,520',
  secondaryLabel = 'Slippage',
  secondaryValue = '1.4 bps',
  description = 'Entry caught the pullback cleanly with tight ₹1.00 spread.',
  timestamp = '14 Nov · 10:14:22 IST',
  width = 236, style,
}: {
  title?: string;
  accent?: 'info' | 'profit' | 'warn' | 'loss' | 'neutral';
  arrow?: 'top' | 'bottom' | 'left' | 'right';
  metricLabel?: string;
  metricValue?: string;
  secondaryLabel?: string;
  secondaryValue?: string;
  description?: string;
  timestamp?: string;
  width?: number;
} & { style?: React.CSSProperties }) {
  const accentMap: Record<string, string> = {
    info: 'var(--color-paper-bright)',
    profit: 'var(--color-profit)',
    warn: 'var(--color-warn)',
    loss: 'var(--color-loss)',
    neutral: 'var(--color-border-strong)',
  };
  const col = accentMap[accent] ?? accentMap.info;
  const box = (
    <div style={{ display: 'flex', flexDirection: 'column', width, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-strong)', borderTop: `2px solid ${col}`, padding: '10px 12px', gap: 6 }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '14px' }}>{title}</span>
      {(metricLabel || metricValue) && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)' }}>{metricLabel}</span>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 700, color: accent === 'neutral' ? 'var(--color-text-primary)' : col }}>{metricValue}</span>
        </div>
      )}
      {(secondaryLabel || secondaryValue) && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)' }}>{secondaryLabel}</span>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-body)' }}>{secondaryValue}</span>
        </div>
      )}
      {description && <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>{description}</span>}
      {timestamp && <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', paddingTop: 4, borderTop: '1px solid var(--color-border-row)' }}>{timestamp}</span>}
    </div>
  );
  if (arrow === 'left') return <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, ...style }}><svg width="7" height="12" viewBox="0 0 7 12" fill="none"><path d="M7 0L0 6L7 12Z" fill="#323846" /></svg>{box}</div>;
  if (arrow === 'right') return <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, ...style }}>{box}<svg width="7" height="12" viewBox="0 0 7 12" fill="none"><path d="M0 0L7 6L0 12Z" fill="#323846" /></svg></div>;
  if (arrow === 'top') return <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, ...style }}><svg width="12" height="7" viewBox="0 0 12 7" fill="none"><path d="M0 7L6 0L12 7Z" fill={col} /></svg>{box}</div>;
  return <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, ...style }}>{box}<svg width="12" height="7" viewBox="0 0 12 7" fill="none"><path d="M0 0L6 7L12 0Z" fill="#323846" /></svg></div>;
}
