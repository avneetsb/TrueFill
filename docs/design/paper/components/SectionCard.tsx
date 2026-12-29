export default function SectionCard({
  emphasis = 'default',
  title = 'Active Broker Accounts',
  subtitle = 'Top-20 ranked intraday MIS ideas per broker · Live capital fetched 08:45 IST',
  badgeLabel = '3 / 3 CONNECTED',
  badgeVariant = 'ok',
  headerEnd,
  children,
  footer,
  style,
}: {
  emphasis?: 'hero' | 'default' | 'muted';
  title?: string;
  subtitle?: string;
  badgeLabel?: string;
  badgeVariant?: 'ok' | 'warn' | 'danger' | 'info' | 'neutral' | 'live' | 'paper' | 'partial';
  headerEnd?: JSX.Element;
  children?: JSX.Element[];
  footer?: JSX.Element;
} & { style?: React.CSSProperties }) {
  const isHero = emphasis === 'hero';
  const isMuted = emphasis === 'muted';
  const badgeColors: Record<string, { bg: string; border: string; fg: string }> = {
    ok: { bg: 'var(--color-profit-tint)', border: 'var(--color-profit-border)', fg: 'var(--color-profit-text)' },
    warn: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', fg: 'var(--color-warn-text)' },
    partial: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', fg: 'var(--color-warn-text)' },
    danger: { bg: 'var(--color-loss-tint)', border: 'var(--color-loss-border)', fg: 'var(--color-loss-text)' },
    info: { bg: 'var(--color-info-tint)', border: 'var(--color-info-border)', fg: 'var(--color-info-text)' },
    live: { bg: 'var(--color-live-tint)', border: 'var(--color-live)', fg: 'var(--color-live-text)' },
    paper: { bg: 'var(--color-info-tint)', border: 'var(--color-paper)', fg: 'var(--color-info-text)' },
    neutral: { bg: 'var(--color-bg-elevated)', border: 'var(--color-border-strong)', fg: 'var(--color-text-secondary)' },
  };
  const b = badgeColors[badgeVariant] ?? badgeColors.neutral;
  return (
    <div
      layer-name={`Section card · ${title}`}
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        padding: '18px 20px',
        gap: 14,
        borderRadius: 8,
        backgroundColor: isHero ? 'var(--color-bg-surface-raised)' : isMuted ? 'var(--color-bg-chrome)' : 'var(--color-bg-surface)',
        backgroundImage: isHero ? 'linear-gradient(180deg, rgba(59,130,246,0.06) 0%, rgba(18,20,24,0) 48%)' : 'none',
        border: `1px solid ${isHero ? 'var(--color-border-strong)' : 'var(--color-border-subtle)'}`,
        borderTop: isHero ? '2px solid var(--color-paper-bright)' : '1px solid var(--color-border-subtle)', ...style,
      }}
    >
      <div layer-name="Section card header" style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: 12, width: '100%' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 3, minWidth: 0, flex: 1 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: isHero ? 16 : 15, fontWeight: 700, lineHeight: '20px', color: isMuted ? 'var(--color-text-secondary)' : 'var(--color-text-primary)' }}>
              {title}
            </span>
            {badgeLabel && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 5, padding: '2px 8px', borderRadius: 9999, backgroundColor: b.bg, border: `1px solid ${b.border}` }}>
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, letterSpacing: '0.06em', color: b.fg }}>{badgeLabel}</span>
              </div>
            )}
          </div>
          {subtitle && (
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 400, lineHeight: '16px', color: 'var(--color-text-secondary)' }}>
              {subtitle}
            </span>
          )}
        </div>
        {headerEnd}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12, width: '100%' }}>{children}</div>
      {footer && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', paddingTop: 10, borderTop: '1px solid var(--color-border-row)', width: '100%' }}>{footer}</div>
      )}
    </div>
  );
}
