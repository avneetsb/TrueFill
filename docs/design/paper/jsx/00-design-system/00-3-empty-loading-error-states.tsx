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

function ToastBanner({
  tone = 'stale',
  title = 'LIVE DATA PAUSED — RECONNECTING (3.4s)',
  message = 'No fresh price update received yet. Profit numbers are dimmed and new entries are paused until your brokers reply again.',
  actionLabel = 'Retry Now', style,
}: {
  tone?: 'p0' | 'warn' | 'stale' | 'info' | 'success' | 'partial';
  title?: string;
  message?: string;
  actionLabel?: string;
} & { style?: React.CSSProperties }) {
  const styles: Record<string, { bg: string; border: string; rail: string; fg: string; btnBg: string; btnBorder: string }> = {
    p0: { bg: 'var(--color-live-tint)', border: 'var(--color-live-border)', rail: 'var(--color-live-bright)', fg: 'var(--color-live-text)', btnBg: 'var(--color-live)', btnBorder: '#FB7185' },
    warn: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', rail: 'var(--color-warn)', fg: 'var(--color-warn-text)', btnBg: '#92400E', btnBorder: 'var(--color-warn)' },
    stale: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', rail: 'var(--color-warn)', fg: 'var(--color-warn-text)', btnBg: '#B45309', btnBorder: 'var(--color-warn)' },
    partial: { bg: 'var(--color-warn-tint)', border: 'var(--color-warn-border)', rail: 'var(--color-warn)', fg: 'var(--color-warn-text)', btnBg: '#92400E', btnBorder: 'var(--color-warn)' },
    info: { bg: 'var(--color-info-tint)', border: 'var(--color-info-border)', rail: 'var(--color-paper-bright)', fg: 'var(--color-info-text)', btnBg: 'var(--color-paper)', btnBorder: 'var(--color-paper-bright)' },
    success: { bg: 'var(--color-profit-tint)', border: 'var(--color-profit-border)', rail: 'var(--color-profit)', fg: 'var(--color-profit-text)', btnBg: '#047857', btnBorder: 'var(--color-profit)' },
  };
  const s = styles[tone] ?? styles.info;
  return (
    <div
      layer-name="Toast banner"
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 12,
        padding: '10px 14px',
        backgroundColor: s.bg,
        border: `1px solid ${s.border}`,
        borderLeft: `3px solid ${s.rail}`,
        borderRadius: 8,
        width: '100%', ...style,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0, flex: 1 }}>
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
          {tone === 'success' ? (
            <path d="M3 8.5L6.5 12L13 4.5" stroke={s.fg} strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
          ) : tone === 'info' ? (
            <>
              <circle cx="8" cy="8" r="6.5" stroke={s.fg} strokeWidth="1.5" />
              <path d="M8 7V11.5M8 4.8V5" stroke={s.fg} strokeWidth="1.6" strokeLinecap="round" />
            </>
          ) : tone === 'partial' ? (
            <>
              <circle cx="8" cy="8" r="6" stroke={s.fg} strokeWidth="1.5" />
              <path d="M8 2A6 6 0 0 1 8 14Z" fill={s.fg} opacity="0.65" />
            </>
          ) : (
            <>
              <path d="M8 2L14.5 13.5H1.5L8 2Z" stroke={s.fg} strokeWidth="1.5" strokeLinejoin="round" />
              <path d="M8 6.2V9.4M8 11.4V11.6" stroke={s.fg} strokeWidth="1.5" strokeLinecap="round" />
            </>
          )}
        </svg>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 12,
              fontWeight: 700,
              lineHeight: '16px',
              letterSpacing: '0.03em',
              color: s.fg,
            }}
          >
            {title}
          </span>
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 12,
              fontWeight: 400,
              lineHeight: '16px',
              color: 'var(--color-text-body)',
            }}
          >
            {message}
          </span>
        </div>
      </div>
      {actionLabel && (
        <div
          layer-name="Banner action"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '6px 12px',
            backgroundColor: s.btnBg,
            border: `1px solid ${s.btnBorder}`,
            borderRadius: 6,
            flexShrink: 0,
          }}
        >
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 12,
              fontWeight: 600,
              lineHeight: '14px',
              color: '#FFFFFF',
              whiteSpace: 'nowrap',
            }}
          >
            {actionLabel}
          </span>
        </div>
      )}
    </div>
  );
}

function EmptyStateCard({
  kind = 'empty',
  title = 'No open trades right now',
  description = 'Market opens at 09:15 IST. Active positions and waiting orders will appear here automatically once live trading begins.',
  code = 'WAITING FOR MARKET OPEN',
  ctaLabel = 'Open Option Chain', style,
}: {
  kind?: 'empty' | 'zero_winners' | 'holiday' | 'partial' | 'null_data' | 'error_widget' | 'error_route' | 'offline';
  title?: string;
  description?: string;
  code?: string;
  ctaLabel?: string;
} & { style?: React.CSSProperties }) {
  const accent: Record<string, { border: string; iconBg: string; iconFg: string; btnBg: string; btnBorder: string }> = {
    empty: { border: 'var(--color-border-strong)', iconBg: 'var(--color-bg-elevated)', iconFg: 'var(--color-text-secondary)', btnBg: 'var(--color-bg-elevated)', btnBorder: 'var(--color-border-strong)' },
    null_data: { border: 'var(--color-border-strong)', iconBg: 'var(--color-bg-elevated)', iconFg: 'var(--color-text-muted)', btnBg: 'var(--color-bg-elevated)', btnBorder: 'var(--color-border-strong)' },
    zero_winners: { border: 'var(--color-info-border)', iconBg: 'var(--color-info-tint)', iconFg: 'var(--color-info-text)', btnBg: 'var(--color-paper)', btnBorder: 'var(--color-paper-bright)' },
    holiday: { border: 'var(--color-warn-border)', iconBg: 'var(--color-warn-tint)', iconFg: 'var(--color-warn-text)', btnBg: 'var(--color-bg-elevated)', btnBorder: 'var(--color-border-strong)' },
    partial: { border: 'var(--color-warn-border)', iconBg: 'var(--color-warn-tint)', iconFg: 'var(--color-warn-text)', btnBg: '#92400E', btnBorder: 'var(--color-warn)' },
    error_widget: { border: 'var(--color-loss-border)', iconBg: 'var(--color-loss-tint)', iconFg: 'var(--color-loss-text)', btnBg: 'var(--color-live-tint)', btnBorder: 'var(--color-live)' },
    error_route: { border: 'var(--color-live)', iconBg: 'var(--color-live-tint)', iconFg: '#FB7185', btnBg: 'var(--color-live)', btnBorder: 'var(--color-live-bright)' },
    offline: { border: 'var(--color-warn)', iconBg: 'var(--color-warn-tint)', iconFg: 'var(--color-warn-text)', btnBg: '#92400E', btnBorder: 'var(--color-warn)' },
  };
  const a = accent[kind] ?? accent.empty;
  return (
    <div
      layer-name="Empty state card"
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 12,
        padding: '28px 24px',
        backgroundColor: 'var(--color-bg-surface)',
        border: `1px dashed ${a.border}`,
        borderRadius: 8,
        width: '100%', ...style,
      }}
    >
      <div
        layer-name="State icon"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          width: 40,
          height: 40,
          borderRadius: 8,
          backgroundColor: a.iconBg,
          border: `1px solid ${a.border}`,
        }}
      >
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          {kind === 'error_widget' || kind === 'error_route' ? (
            <>
              <path d="M10 2.5L18 16.5H2L10 2.5Z" stroke={a.iconFg} strokeWidth="1.6" strokeLinejoin="round" />
              <path d="M10 7.5V11.5M10 14V14.2" stroke={a.iconFg} strokeWidth="1.6" strokeLinecap="round" />
            </>
          ) : kind === 'holiday' ? (
            <>
              <rect x="3" y="4.5" width="14" height="12.5" rx="2" stroke={a.iconFg} strokeWidth="1.6" />
              <path d="M3 8.5H17M7 2.5V5.5M13 2.5V5.5" stroke={a.iconFg} strokeWidth="1.6" strokeLinecap="round" />
            </>
          ) : kind === 'offline' ? (
            <>
              <path d="M3 7.5C6.8 4 13.2 4 17 7.5M5.5 10.5C8 8.2 12 8.2 14.5 10.5M3 3L17 17" stroke={a.iconFg} strokeWidth="1.6" strokeLinecap="round" />
              <circle cx="10" cy="14" r="1.2" fill={a.iconFg} />
            </>
          ) : kind === 'partial' ? (
            <>
              <circle cx="10" cy="10" r="7" stroke={a.iconFg} strokeWidth="1.6" />
              <path d="M10 3A7 7 0 0 1 10 17Z" fill={a.iconFg} opacity="0.65" />
            </>
          ) : kind === 'null_data' ? (
            <path d="M5.5 10H14.5" stroke={a.iconFg} strokeWidth="2" strokeLinecap="round" />
          ) : (
            <>
              <rect x="3" y="3" width="14" height="14" rx="2" stroke={a.iconFg} strokeWidth="1.6" />
              <path d="M6.5 10H13.5M10 6.5V13.5" stroke={a.iconFg} strokeWidth="1.5" strokeLinecap="round" opacity="0.5" />
            </>
          )}
        </svg>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 4, maxWidth: 460 }}>
        <span
          style={{
            fontFamily: 'Inter',
            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 15,
            fontWeight: 600,
            lineHeight: '20px',
            color: 'var(--color-text-primary)',
            textAlign: 'center',
          }}
        >
          {title}
        </span>
        <span
          style={{
            fontFamily: 'Inter',
            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 12,
            fontWeight: 400,
            lineHeight: '18px',
            color: 'var(--color-text-secondary)',
            textAlign: 'center',
          }}
        >
          {description}
        </span>
      </div>
      {code && (
        <span
          style={{
            fontFamily: 'JetBrains Mono',
            fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
            fontVariantNumeric: 'tabular-nums',
            fontSize: 11,
            fontWeight: 500,
            lineHeight: '14px',
            color: a.iconFg,
            backgroundColor: a.iconBg,
            padding: '3px 8px',
            borderRadius: 4,
          }}
        >
          {code}
        </span>
      )}
      {ctaLabel && (
        <div
          layer-name="Empty state CTA"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '7px 14px',
            backgroundColor: a.btnBg,
            border: `1px solid ${a.btnBorder}`,
            borderRadius: 6,
          }}
        >
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 12,
              fontWeight: 600,
              lineHeight: '16px',
              color: '#FFFFFF',
            }}
          >
            {ctaLabel}
          </span>
        </div>
      )}
    </div>
  );
}

function InfoCallout({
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
    <div
      layer-name={`Info callout · ${tone}`}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 12,
        padding: '10px 14px',
        borderRadius: 8,
        backgroundColor: p.bg,
        border: `1px solid ${p.border}`,
        borderLeft: `3px solid ${p.rail}`,
        width: '100%', ...style,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 10, flex: 1, minWidth: 0 }}>
        <svg width="15" height="15" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0, marginTop: 1 }}>
          {tone === 'success' ? (
            <path d="M3 8.5L6.5 12L13 4.5" stroke={p.fg} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
          ) : tone === 'warn' || tone === 'error' ? (
            <>
              <path d="M8 2L14.5 13.5H1.5L8 2Z" stroke={p.fg} strokeWidth="1.4" strokeLinejoin="round" />
              <path d="M8 6.2V9.4M8 11.4V11.6" stroke={p.fg} strokeWidth="1.5" strokeLinecap="round" />
            </>
          ) : tone === 'partial' ? (
            <>
              <circle cx="8" cy="8" r="6" stroke={p.fg} strokeWidth="1.4" />
              <path d="M8 2A6 6 0 0 1 8 14Z" fill={p.fg} opacity="0.65" />
            </>
          ) : (
            <>
              <circle cx="8" cy="8" r="6.2" stroke={p.fg} strokeWidth="1.4" />
              <path d="M8 7V11.2M8 4.8V5" stroke={p.fg} strokeWidth="1.5" strokeLinecap="round" />
            </>
          )}
        </svg>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0, flex: 1 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, lineHeight: '16px', color: p.fg }}>
            {title}
          </span>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 400, lineHeight: '17px', color: 'var(--color-text-body)' }}>
            {message}
          </span>
        </div>
      </div>
      {actionLabel && (
        <div style={{ padding: '5px 11px', borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: `1px solid ${p.border}`, flexShrink: 0 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: p.fg, whiteSpace: 'nowrap' }}>
            {actionLabel}
          </span>
        </div>
      )}
    </div>
  );
}

function SkeletonBlock({
  variant = 'kpi_row',
  label = 'Loading live broker snapshots…',
  rows = 3, style,
}: {
  variant?: 'kpi_row' | 'chart' | 'table' | 'card' | 'partial_inline';
  label?: string;
  rows?: number;
} & { style?: React.CSSProperties }) {
  if (variant === 'partial_inline') {
    return (
      <div layer-name="Partial inline skeleton" style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 10px', borderRadius: 6, backgroundColor: 'var(--color-warn-tint)', border: '1px dashed var(--color-warn-border)', ...style }}>
        <div style={{ width: 6, height: 6, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />
        <div style={{ width: 72, height: 9, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-warn-text)', whiteSpace: 'nowrap' }}>
          {label || 'Syncing 3rd broker…'}
        </span>
      </div>
    );
  }
  return (
    <div
      layer-name={`Skeleton ${variant}`}
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        padding: '14px 16px',
        gap: 12,
        borderRadius: 8,
        backgroundColor: 'var(--color-bg-surface)',
        border: '1px solid var(--color-border-subtle)', ...style,
      }}
    >
      {label && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <div style={{ width: 8, height: 8, borderRadius: 9999, backgroundColor: 'var(--color-paper-bright)' }} />
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-secondary)' }}>
              {label}
            </span>
          </div>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>
            Layout reserved · 0 jump
          </span>
        </div>
      )}
      {variant === 'kpi_row' && (
        <div style={{ display: 'flex', gap: 12 }}>
          {[0, 1, 2, 3].map((i) => (
            <div key={i} style={{ display: 'flex', flexDirection: 'column', flex: 1, padding: 12, gap: 8, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-row)' }}>
              <div style={{ width: '56%', height: 9, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
              <div style={{ width: '44%', height: 20, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
              <div style={{ width: '78%', height: 8, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
            </div>
          ))}
        </div>
      )}
      {variant === 'chart' && (
        <div style={{ display: 'flex', flexDirection: 'column', padding: 12, gap: 8, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)' }}>
          <div style={{ display: 'flex', alignItems: 'flex-end', gap: 10, height: 88 }}>
            {[36, 52, 44, 68, 60, 80, 56, 72, 64, 84, 74, 62].map((h, i) => (
              <div key={i} style={{ flex: 1, height: h, borderRadius: 4, backgroundColor: i % 3 === 0 ? 'var(--color-bg-active)' : 'var(--color-border-subtle)' }} />
            ))}
          </div>
          <div style={{ width: '100%', height: 6, borderRadius: 4, backgroundColor: 'var(--color-border-row)' }} />
        </div>
      )}
      {variant === 'table' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <div style={{ width: '100%', height: 26, borderRadius: 6, backgroundColor: 'var(--color-bg-surface-raised)' }} />
          {Array.from({ length: Math.max(1, rows) }).map((_, i) => (
            <div key={i} style={{ display: 'flex', gap: 10, padding: '8px 10px', borderRadius: 6, backgroundColor: i % 2 === 0 ? 'var(--color-bg-elevated)' : 'var(--color-bg-chrome)' }}>
              <div style={{ width: '28%', height: 10, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
              <div style={{ width: '20%', height: 10, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
              <div style={{ width: '18%', height: 10, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
              <div style={{ flex: 1, height: 10, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
            </div>
          ))}
        </div>
      )}
      {variant === 'card' && (
        <div style={{ display: 'flex', flexDirection: 'column', padding: 12, gap: 8, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)' }}>
          <div style={{ width: '64%', height: 12, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
          <div style={{ width: '92%', height: 9, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
          <div style={{ width: '76%', height: 9, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
        </div>
      )}
    </div>
  );
}

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <div className="flex flex-col w-full pt-7 pb-[40px] gap-6 px-8 bg-bg-canvas">
        <div className="flex items-start justify-between pb-[18px] gap-4 border-b border-b-solid border-b-border-subtle">
          <div className="flex flex-col gap-2">
            <div className="flex items-center gap-[10px]">
              <StatusBadge variant="partial" label="00.3 · STATES CATALOG" compact={true} />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-sm/tight">
                Zero Blank Screens · Honest Loading, Partial, Null &amp; Error Fallbacks
              </span>
            </div>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
              Empty, Null, Partial, Loading &amp; Error States
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-base/normal">
              Every screen handles missing values, partial broker syncs, loading reservations, holiday closures, and isolated errors cleanly.
            </span>
          </div>
          <StatusBadge variant="ok" label="FAIL-SAFE UI STANDARD" compact={true} />
        </div>
        <div className="flex flex-col gap-[10px]">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
            1. Alert &amp; Notification Banners (All 6 Tones incl. Partial)
          </span>
          <ToastBanner tone="p0" title="EMERGENCY STOP ACTIVE — ALL NEW ORDERS BLOCKED" message="Open positions are exiting safely across Zerodha, Dhan, and Fyers. Open the resume checklist when ready." actionLabel="Open Checklist" />
          <ToastBanner tone="stale" title="LIVE DATA PAUSED — RECONNECTING (3.4s)" message="No fresh price update received yet. Profit figures are dimmed and new entries are blocked until brokers reply." actionLabel="Retry Now" />
          <ToastBanner tone="partial" title="PARTIAL DATA LOADED — 2 OF 3 BROKERS SYNCED" message="Zerodha and Dhan are live. Fyers commodities is still syncing historical margin — cash totals show a dashed amber tag." actionLabel="Retry Fyers" />
          <ToastBanner tone="warn" title="BROKER BALANCE OUTDATED (>30s)" message="Zerodha cash balance was last checked 42 seconds ago. New equity entries pause until fresh cash is fetched." actionLabel="Refresh Balance" />
          <ToastBanner tone="info" title="PAPER PRACTICE MODE ACTIVE" message="Orders are simulated with live market quotes and zero real money risk. Switch to Live only after all checks pass." actionLabel="View Readiness" />
          <ToastBanner tone="success" title={'ALL 3 BROKERS LOGGED IN & VERIFIED'} message={'Zerodha · Stocks, Dhan · F&O, and Fyers · Commodities refreshed 4s ago. All 11 SEBI safety rules pass.'} actionLabel="Dismiss" />
        </div>
        <div className="flex flex-col gap-3">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
            2. Empty, Holiday, Zero-Winners, Partial, Null, Offline &amp; Error Cards (All 8 Kinds)
          </span>
          <div className="flex gap-[14px]">
            <EmptyStateCard kind="empty" title="No open trades right now" description="You are flat across all 3 brokers. New entries appear here automatically once a strategy triggers." code="TOP-20 QUEUE READY" ctaLabel="Browse Symbol Picker" />
            <EmptyStateCard kind="holiday" title={'NSE & BSE Closed — Holiday'} description="Market reopens tomorrow at 09:15 IST. Commodity evening session opens at 16:45 IST." code="HOLIDAY CALENDAR" ctaLabel="View Holiday List" />
            <EmptyStateCard kind="zero_winners" title="No strategies cleared safety" description="Tested 14 candidates after realistic fees and drawdown buffers. None beat your minimum threshold." code="PROTECTING CAPITAL" ctaLabel="Adjust Filters" />
            <EmptyStateCard kind="partial" title="Partial Option Chain (17/21)" description="4 far out-of-the-money strikes had zero broker quotes today. Pricing excludes thin outer strikes safely." code="PARTIAL COVERAGE" ctaLabel="Fill Missing Quotes" />
          </div>
          <div className="flex gap-[14px]">
            <EmptyStateCard kind="null_data" title="No benchmark recorded yet" description="Metrics that have not happened yet display a calm em-dash (—) instead of a misleading ₹0.00." code="NULL SAFE · EM-DASH —" ctaLabel="Learn How It Works" />
            <EmptyStateCard kind="error_widget" title="This chart failed to load" description="Only this panel is affected. Live trading, broker links, and Emergency Stop work normally." code="ISOLATED PANEL ERROR" ctaLabel="Retry Panel" />
            <EmptyStateCard kind="error_route" title="Could not open this view" description="Your saved positions and safety locks are intact. Return Home or reload this section safely." code="SAFE RECOVERY" ctaLabel="Back to Home" />
            <EmptyStateCard kind="offline" title="Showing Last Saved Snapshot" description="Internet dropped at 11:04:12 IST. Numbers below are read-only until connection returns." code="OFFLINE READ-ONLY" ctaLabel="Reconnect Now" />
          </div>
        </div>
        <div className="flex flex-col gap-3">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
            3. Partial / Incomplete &amp; Null Value Formatting Rules
          </span>
          <div className="flex gap-[14px]">
            <InfoCallout tone="partial" title="Partial Fill · 40 / 100 Qty" message="Always show filled vs remaining qty with a horizontal progress bar and amber half-dot badge — never mark as Completed until 100/100 fills." />
            <InfoCallout tone="info" title="Null vs Zero Rule (— vs ₹0.00)" message={'Render ₹0.00 only for a real zero balance or flat P&L. Render an em-dash (—) when a trade, fee, or broker snapshot does not exist yet.'} />
            <InfoCallout tone="warn" title="Outdated Row Rule (>3s or >30s)" message="Dim text to 45% opacity, apply a subtle strikethrough on prices, and show an amber age tag (e.g. OLD 42s) while keeping stop exits unlocked." />
          </div>
        </div>
        <div className="flex flex-col gap-3">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
            4. Standardized Loading Skeletons (Zero Layout Jump)
          </span>
          <div className="flex gap-[14px]">
            <div className="flex flex-col grow basis-[0%] gap-3">
              <SkeletonBlock variant="kpi_row" label="Loading live broker KPIs…" />
              <SkeletonBlock variant="partial_inline" label="Syncing Fyers commodities (2/3 ready)…" />
            </div>
            <div className="flex grow basis-[0%]">
              <SkeletonBlock variant="table" label="Loading trade ledger rows…" rows={3} />
            </div>
            <div className="flex grow-[0.9] basis-[0%]">
              <SkeletonBlock variant="chart" label="Loading intraday equity curve…" />
            </div>
          </div>
        </div>
        <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-muted">
            TrueFill Design System · 00.3 · States Catalog
          </span>
          <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs inline-block leading-[14px] text-text-muted">
            Empty · Null (—) · Partial · Loading · Warning · Error
          </span>
        </div>
      </div>
    </div>
  );
}
