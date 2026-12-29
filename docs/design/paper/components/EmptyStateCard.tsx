export default function EmptyStateCard({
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
