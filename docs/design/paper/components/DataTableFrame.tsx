function StatusBadge({
  variant = 'live',
  label = 'LIVE REAL MONEY',
  compact = false,
  dot = true, style,
}: {
  /** Visual semantic state of the pill badge */
  variant?: 'live' | 'paper' | 'killed' | 'ok' | 'warn' | 'danger' | 'info' | 'neutral' | 'stale' | 'pinned' | 'pending_demotion' | 'partial';
  label?: string;
  compact?: boolean;
  dot?: boolean;
} & { style?: React.CSSProperties }) {
  const palette: Record<string, { bg: string; border: string; fg: string; dotColor: string; half?: boolean }> = {
    live: { bg: 'var(--color-live-tint)', border: 'var(--color-live)', fg: 'var(--color-live-text)', dotColor: '#FB7185' },
    paper: { bg: 'var(--color-info-tint)', border: 'var(--color-paper)', fg: 'var(--color-info-text)', dotColor: '#60A5FA' },
    killed: { bg: 'var(--color-live)', border: '#FB7185', fg: '#FFFFFF', dotColor: '#FFFFFF' },
    ok: { bg: 'var(--color-profit-tint)', border: 'var(--color-profit-border)', fg: 'var(--color-profit-text)', dotColor: 'var(--color-profit)' },
    warn: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', fg: 'var(--color-warn-text)', dotColor: 'var(--color-warn)' },
    danger: { bg: 'var(--color-loss-tint)', border: 'var(--color-loss-border)', fg: 'var(--color-loss-text)', dotColor: 'var(--color-loss)' },
    info: { bg: 'var(--color-info-tint)', border: 'var(--color-info-border)', fg: 'var(--color-info-text)', dotColor: 'var(--color-paper-bright)' },
    neutral: { bg: 'var(--color-bg-elevated)', border: 'var(--color-border-strong)', fg: 'var(--color-text-secondary)', dotColor: 'var(--color-text-muted)' },
    stale: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn)', fg: 'var(--color-warn-text)', dotColor: 'var(--color-warn)' },
    pinned: { bg: 'var(--color-info-tint)', border: 'var(--color-paper-bright)', fg: '#BFDBFE', dotColor: '#60A5FA' },
    pending_demotion: { bg: 'var(--color-warn-tint)', border: '#D97706', fg: 'var(--color-warn-text)', dotColor: 'var(--color-warn)' },
    partial: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', fg: 'var(--color-warn-text)', dotColor: 'var(--color-warn)', half: true },
  };
  const c = palette[variant] ?? palette.neutral;
  const dotSize = compact ? 5 : 6;
  return (
    <div
      layer-name="Status badge"
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: compact ? 5 : 6,
        padding: compact ? '2px 8px' : '4px 10px',
        backgroundColor: c.bg,
        border: `1px solid ${c.border}`,
        borderRadius: 9999,
        width: 'fit-content',
        flexShrink: 0, ...style,
      }}
    >
      {dot && (
        <div
          layer-name="Status dot"
          style={{
            width: dotSize,
            height: dotSize,
            borderRadius: 9999,
            backgroundColor: c.half ? 'transparent' : c.dotColor,
            border: c.half ? `1.5px solid ${c.dotColor}` : 'none',
            flexShrink: 0,
            backgroundImage: c.half ? `linear-gradient(90deg, ${c.dotColor} 50%, transparent 50%)` : 'none',
          }}
        />
      )}
      <span
        layer-name="Status label"
        style={{
          fontFamily: 'Inter',
          fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
          fontSize: compact ? 10 : 11,
          fontWeight: 600,
          lineHeight: compact ? '12px' : '14px',
          letterSpacing: '0.06em',
          color: c.fg,
          whiteSpace: 'nowrap',
        }}
      >
        {label}
      </span>
    </div>
  );
}

export default function DataTableFrame({
  title = 'Scrollable Execution Ledger',
  subtitle = 'Sticky column headers with smooth dark vertical & horizontal scrollbars',
  rowCountLabel = 'Showing 18 of 142 rows',
  partialNotice = '',
  showVerticalScrollbar = true,
  showHorizontalScrollbar = true,
  scrollbarThumbHover = false,
  headerEnd,
  children = [
    <div key="hdr" style={{ display: 'flex', padding: '9px 14px', backgroundColor: 'var(--color-bg-surface-raised)', borderBottom: '1px solid var(--color-border-subtle)', gap: 12 }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, letterSpacing: '0.06em', color: 'var(--color-text-muted)', width: 170, flexShrink: 0 }}>SYMBOL &amp; BROKER</span>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, letterSpacing: '0.06em', color: 'var(--color-text-muted)', width: 100, flexShrink: 0 }}>ENTRY</span>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, letterSpacing: '0.06em', color: 'var(--color-text-muted)', width: 100, flexShrink: 0 }}>SLIPPAGE</span>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, letterSpacing: '0.06em', color: 'var(--color-text-muted)', flex: 1 }}>NET P&amp;L</span>
    </div>,
    <div key="r1" style={{ display: 'flex', alignItems: 'center', padding: '10px 14px', borderBottom: '1px solid var(--color-border-row)', gap: 12 }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-primary)', width: 170, flexShrink: 0 }}>NIFTY 24500 CE · Dhan</span>
      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, color: 'var(--color-text-body)', width: 100, flexShrink: 0 }}>₹142.40</span>
      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, color: 'var(--color-text-secondary)', width: 100, flexShrink: 0 }}>1.4 bps</span>
      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 700, color: 'var(--color-profit-text)', flex: 1 }}>+₹22,520.00</span>
    </div>,
    <div key="r2" style={{ display: 'flex', alignItems: 'center', padding: '10px 14px', backgroundColor: 'var(--color-bg-hover)', gap: 12 }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-primary)', width: 170, flexShrink: 0 }}>RELIANCE · Zerodha</span>
      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, color: 'var(--color-text-body)', width: 100, flexShrink: 0 }}>₹2,918.40</span>
      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, color: 'var(--color-text-secondary)', width: 100, flexShrink: 0 }}>2.1 bps</span>
      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 700, color: 'var(--color-profit-text)', flex: 1 }}>+₹3,598.00</span>
    </div>,
  ],
  footer, style,
}: {
  title?: string;
  subtitle?: string;
  rowCountLabel?: string;
  partialNotice?: string;
  showVerticalScrollbar?: boolean;
  showHorizontalScrollbar?: boolean;
  scrollbarThumbHover?: boolean;
  headerEnd?: JSX.Element;
  children?: JSX.Element[];
  footer?: JSX.Element;
} & { style?: React.CSSProperties }) {
  const thumbCol = scrollbarThumbHover ? 'var(--color-scrollbar-thumb-hover)' : 'var(--color-scrollbar-thumb)';
  return (
    <div
      layer-name={`Data table · ${title}`}
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        borderRadius: 8,
        backgroundColor: 'var(--color-bg-surface)',
        border: '1px solid var(--color-border-subtle)',
        overflow: 'hidden', ...style,
      }}
    >
      {(title || rowCountLabel || partialNotice || headerEnd) && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, padding: '12px 16px', backgroundColor: 'var(--color-bg-surface)', borderBottom: '1px solid var(--color-border-subtle)' }}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              {title && (
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 14, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '18px' }}>
                  {title}
                </span>
              )}
              {partialNotice && <StatusBadge variant="partial" label={partialNotice} compact={true} />}
            </div>
            {subtitle && (
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>
                {subtitle}
              </span>
            )}
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexShrink: 0 }}>
            {rowCountLabel && (
              <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, color: 'var(--color-text-muted)', whiteSpace: 'nowrap' }}>
                {rowCountLabel}
              </span>
            )}
            {headerEnd}
          </div>
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', width: '100%' }}>
        <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0 }}>
          {children}
        </div>
        {showVerticalScrollbar && (
          <div
            layer-name="Vertical scrollbar"
            style={{
              display: 'flex',
              flexDirection: 'column',
              width: 8,
              padding: '4px 1px',
              backgroundColor: 'var(--color-scrollbar-track)',
              borderLeft: '1px solid var(--color-border-row)',
              flexShrink: 0,
            }}
          >
            <div style={{ width: 6, height: 52, borderRadius: 9999, backgroundColor: thumbCol }} />
          </div>
        )}
      </div>
      {showHorizontalScrollbar && (
        <div
          layer-name="Horizontal scrollbar"
          style={{
            display: 'flex',
            alignItems: 'center',
            height: 8,
            padding: '1px 16px 1px 6px',
            backgroundColor: 'var(--color-scrollbar-track)',
            borderTop: '1px solid var(--color-border-row)',
            width: '100%',
          }}
        >
          <div style={{ width: '42%', height: 6, borderRadius: 9999, backgroundColor: thumbCol }} />
        </div>
      )}
      {footer && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '10px 16px', backgroundColor: 'var(--color-bg-chrome)', borderTop: '1px solid var(--color-border-subtle)', width: '100%' }}>
          {footer}
        </div>
      )}
    </div>
  );
}
