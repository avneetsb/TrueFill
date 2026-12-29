export default function InfoCallout({
  tone = 'explain',
  title = 'What this means in plain English',
  message = 'After normal haircuts, ₹4.65L stays untouched in cash as a safety buffer so a rough swing never triggers a broker forced exit.',
  actionLabel = '', style,
}: {
  tone?: 'explain' | 'info' | 'warn' | 'error' | 'success' | 'partial';
  title?: string;
  message?: string;
  actionLabel?: string;
} & { style?: React.CSSProperties }) {
  const palette: Record<string, { bg: string; border: string; rail: string; fg: string }> = {
    explain: { bg: 'var(--color-info-tint)', border: 'var(--color-info-border)', rail: 'var(--color-paper-bright)', fg: 'var(--color-info-text)' },
    info: { bg: 'var(--color-bg-elevated)', border: 'var(--color-border-strong)', rail: 'var(--color-paper-bright)', fg: 'var(--color-info-text)' },
    warn: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', rail: 'var(--color-warn)', fg: 'var(--color-warn-text)' },
    partial: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', rail: 'var(--color-warn)', fg: 'var(--color-warn-text)' },
    error: { bg: 'var(--color-loss-tint)', border: 'var(--color-loss-border)', rail: 'var(--color-loss)', fg: 'var(--color-loss-text)' },
    success: { bg: 'var(--color-profit-tint)', border: 'var(--color-profit-border)', rail: 'var(--color-profit)', fg: 'var(--color-profit-text)' },
  };
  const p = palette[tone] ?? palette.explain;
  return (
    <div layer-name={`Info callout · ${tone}`} style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, padding: '10px 14px', borderRadius: 8, backgroundColor: p.bg, border: `1px solid ${p.border}`, borderLeft: `3px solid ${p.rail}`, width: '100%', ...style }}>
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 10, flex: 1, minWidth: 0 }}>
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0, marginTop: 1 }}>
          {tone === 'success' ? <path d="M3 8.5L6.5 12L13 4.5" stroke={p.fg} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" /> : tone === 'warn' || tone === 'error' ? <><path d="M8 2L14.5 13.5H1.5L8 2Z" stroke={p.fg} strokeWidth="1.4" strokeLinejoin="round" /><path d="M8 6.2V9.4M8 11.4V11.6" stroke={p.fg} strokeWidth="1.5" strokeLinecap="round" /></> : tone === 'partial' ? <><circle cx="8" cy="8" r="6" stroke={p.fg} strokeWidth="1.4" /><path d="M8 2A6 6 0 0 1 8 14Z" fill={p.fg} opacity="0.65" /></> : <><circle cx="8" cy="8" r="6.2" stroke={p.fg} strokeWidth="1.4" /><path d="M8 7V11.2M8 4.8V5" stroke={p.fg} strokeWidth="1.5" strokeLinecap="round" /></>}
        </svg>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0, flex: 1 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, lineHeight: '16px', color: p.fg }}>{title}</span>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 400, lineHeight: '17px', color: 'var(--color-text-body)' }}>{message}</span>
        </div>
      </div>
      {actionLabel && (
        <div style={{ padding: '5px 11px', borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: `1px solid ${p.border}`, flexShrink: 0 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: p.fg, whiteSpace: 'nowrap' }}>{actionLabel}</span>
        </div>
      )}
    </div>
  );
}
