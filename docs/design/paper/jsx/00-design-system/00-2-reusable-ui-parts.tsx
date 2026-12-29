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

function BrokerHealthStrip({
  compact = false,
  zerodhaStatus = 'ok',
  dhanStatus = 'ok',
  fyersStatus = 'ok',
  showSegment = false,
  showLatency = false, style,
}: {
  compact?: boolean;
  zerodhaStatus?: 'ok' | 'degraded' | 'offline';
  dhanStatus?: 'ok' | 'degraded' | 'offline';
  fyersStatus?: 'ok' | 'degraded' | 'offline';
  showSegment?: boolean;
  showLatency?: boolean;
} & { style?: React.CSSProperties }) {
  const brokers = [
    { key: 'Zerodha', short: 'Z · EQ', name: 'Zerodha · Stocks', status: zerodhaStatus, latency: '34ms' },
    { key: 'Dhan', short: 'D · F&O', name: 'Dhan · F&O', status: dhanStatus, latency: '28ms' },
    { key: 'Fyers', short: 'F · MCX', name: 'Fyers · Commodities', status: fyersStatus, latency: '36ms' },
  ];
  const colorMap: Record<string, string> = {
    ok: 'var(--color-profit)',
    degraded: 'var(--color-warn)',
    offline: 'var(--color-loss)',
  };
  const okCount = brokers.filter((b) => b.status === 'ok').length;
  if (compact) {
    return (
      <div
        layer-name="Broker health pill"
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: 6,
          padding: '4px 10px',
          backgroundColor: 'var(--color-bg-elevated)',
          border: `1px solid ${okCount === 3 ? 'var(--color-border-subtle)' : 'var(--color-warn-border)'}`,
          borderRadius: 6,
          flexShrink: 0, ...style,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 3 }}>
          {brokers.map((b) => (
            <div
              key={b.key}
              style={{
                width: 6,
                height: 6,
                borderRadius: 9999,
                backgroundColor: colorMap[b.status] ?? 'var(--color-text-muted)',
              }}
            />
          ))}
        </div>
        <span
          style={{
            fontFamily: 'JetBrains Mono',
            fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
            fontVariantNumeric: 'tabular-nums',
            fontSize: 11,
            fontWeight: 600,
            color: okCount === 3 ? 'var(--color-profit-text)' : 'var(--color-warn-text)',
            lineHeight: '14px',
            whiteSpace: 'nowrap',
          }}
        >
          {okCount}/3 OK
        </span>
      </div>
    );
  }
  return (
    <div
      layer-name="Broker health strip"
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: 10,
        padding: '4px 10px',
        backgroundColor: 'var(--color-bg-elevated)',
        border: '1px solid var(--color-border-subtle)',
        borderRadius: 6,
        flexShrink: 0, ...style,
      }}
    >
      {brokers.map((b) => (
        <div key={b.key} layer-name={`Broker ${b.name}`} style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
          <div
            style={{
              width: 6,
              height: 6,
              borderRadius: 9999,
              backgroundColor: colorMap[b.status] ?? 'var(--color-text-muted)',
              flexShrink: 0,
            }}
          />
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 11,
              fontWeight: 600,
              color: 'var(--color-text-body)',
              lineHeight: '14px',
              whiteSpace: 'nowrap',
            }}
          >
            {showSegment ? b.name : b.short}
          </span>
          {showLatency && (
            <span
              style={{
                fontFamily: 'JetBrains Mono',
                fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
                fontVariantNumeric: 'tabular-nums',
                fontSize: 10,
                fontWeight: 500,
                color: b.status === 'ok' ? 'var(--color-text-muted)' : 'var(--color-warn-text)',
                lineHeight: '14px',
                whiteSpace: 'nowrap',
              }}
            >
              {b.status === 'offline' ? 'OFF' : b.latency}
            </span>
          )}
        </div>
      ))}
    </div>
  );
}

function SafetyHeader({
  mode = 'live',
  device = 'desktop',
  mtmText = '+₹1,24,850.50',
  deltaText = 'Delta +142',
  gammaText = 'Gamma -0.04',
  vegaText = 'Vega +₹18.4k',
  marginPct = '62.4%',
  cashRatioPct = '54.2%',
  cashBreach = false,
  regimeLabel = 'Steady Uptrend · 82%',
  unackedAlerts = 2,
  killBannerText = 'TRADING HALTED — ALL NEW ORDERS BLOCKED & EXITING OPEN TRADES',
  staleAgeSec = '3.4s', style,
}: {
  mode?: 'live' | 'paper' | 'killed' | 'stale' | 'partial' | 'fallback_raw';
  device?: 'desktop' | 'tablet' | 'mobile';
  mtmText?: string;
  deltaText?: string;
  gammaText?: string;
  vegaText?: string;
  marginPct?: string;
  cashRatioPct?: string;
  cashBreach?: boolean;
  regimeLabel?: string;
  unackedAlerts?: number;
  killBannerText?: string;
  staleAgeSec?: string;
} & { style?: React.CSSProperties }) {
  if (mode === 'fallback_raw') {
    return (
      <div
        layer-name="Raw HTML Kill Fallback"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 12,
          padding: '10px 16px',
          backgroundColor: '#3B0815',
          borderBottom: '2px solid #FB7185',
          width: '100%',
          height: 56, ...style,
        }}
      >
        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 700, color: '#FECDD3', lineHeight: '16px' }}>
          SAFETY BAR RECOVERY MODE — EMERGENCY STOP REMAINS ACTIVE
        </span>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 8,
            padding: '8px 16px',
            backgroundColor: 'var(--color-live)',
            border: '2px solid #FFFFFF',
            borderRadius: 6,
          }}
        >
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, color: '#FFFFFF', letterSpacing: '0.06em' }}>
            EMERGENCY STOP
          </span>
        </div>
      </div>
    );
  }

  const isKilled = mode === 'killed';
  const isStale = mode === 'stale';
  const isPartial = mode === 'partial';
  const isLive = mode === 'live' || isKilled || isStale || isPartial;
  const topBorder = isPartial ? 'var(--color-warn)' : isLive ? 'var(--color-live)' : 'var(--color-paper)';
  const badgeBg = isPartial ? 'var(--color-warn-tint)' : isKilled ? 'var(--color-live)' : isLive ? 'var(--color-live)' : 'var(--color-paper)';
  const badgeFg = isPartial ? 'var(--color-warn-text)' : '#FFFFFF';
  const badgeBorder = isPartial ? '1px solid var(--color-warn-border)' : '1px solid transparent';
  const badgeLabel = isKilled ? 'TRADING HALTED' : isPartial ? 'PARTIAL SYNC · 2/3' : isLive ? 'LIVE REAL MONEY' : 'PAPER PRACTICE';
  const badgeShort = isKilled ? 'HALTED' : isPartial ? '2/3 SYNC' : isLive ? 'LIVE' : 'PAPER';

  if (device === 'mobile') {
    return (
      <div
        layer-name="Safety header mobile"
        style={{
          display: 'flex',
          flexDirection: 'column',
          width: '100%',
          backgroundColor: 'var(--color-bg-chrome)',
          borderTop: `2px solid ${topBorder}`,
          borderBottom: '1px solid var(--color-border-subtle)', ...style,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', height: 52, padding: '0 12px', gap: 8 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 5,
                padding: '4px 8px',
                backgroundColor: badgeBg,
                border: badgeBorder,
                borderRadius: 6,
                flexShrink: 0,
              }}
            >
              <div style={{ width: 6, height: 6, borderRadius: 9999, backgroundColor: badgeFg }} />
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: badgeFg, letterSpacing: '0.06em', lineHeight: '14px' }}>
                {badgeShort}
              </span>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 1, minWidth: 0 }}>
              <span
                style={{
                  fontFamily: 'JetBrains Mono',
                  fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
                  fontSize: 13,
                  fontWeight: 700,
                  color: isStale ? 'var(--color-text-muted)' : mtmText.startsWith('-') ? 'var(--color-loss)' : 'var(--color-profit)',
                  textDecoration: isStale ? 'line-through' : 'none',
                  fontVariantNumeric: 'tabular-nums',
                  lineHeight: '16px',
                  whiteSpace: 'nowrap',
                }}
              >
                {mtmText}
              </span>
              {(isStale || isPartial) && (
                <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-warn-text)', lineHeight: '12px' }}>
                  {isPartial ? '2/3 OK' : `OLD ${staleAgeSec}`}
                </span>
              )}
            </div>
          </div>
          <div
            layer-name="Mobile kill button"
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              minWidth: 68,
              height: 44,
              padding: '0 12px',
              backgroundColor: 'var(--color-live)',
              border: '1px solid #FB7185',
              borderRadius: 6,
              flexShrink: 0,
            }}
          >
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: '#FFFFFF', letterSpacing: '0.06em' }}>
              STOP
            </span>
          </div>
        </div>
        {isKilled && (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', padding: '5px 10px', backgroundColor: '#881337' }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, color: '#FFFFFF', letterSpacing: '0.04em' }}>
              HALTED — NEW ORDERS BLOCKED
            </span>
          </div>
        )}
      </div>
    );
  }

  return (
    <div
      layer-name="Safety header"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        backgroundColor: 'var(--color-bg-chrome)',
        borderTop: `2px solid ${topBorder}`,
        borderBottom: '1px solid var(--color-border-subtle)',
        flexShrink: 0, ...style,
      }}
    >
      <div
        layer-name="Safety header row"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          height: 54,
          padding: '0 14px',
          gap: 8,
          width: '100%',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 7, flexShrink: 0 }}>
            <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
              <rect x="1.5" y="1.5" width="17" height="17" rx="4" fill="#181B22" stroke={isPartial ? '#F59E0B' : isLive ? '#BE123C' : '#1D4ED8'} strokeWidth="1.5" />
              <path d="M5.5 6.5H14.5M10 6.5V14.5" stroke="#F3F5F8" strokeWidth="2" strokeLinecap="round" />
            </svg>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 13, fontWeight: 700, color: 'var(--color-text-primary)', letterSpacing: '-0.01em' }}>
              TrueFill
            </span>
          </div>
          <div
            layer-name="Mode badge"
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 6,
              padding: '3px 8px',
              backgroundColor: badgeBg,
              border: badgeBorder,
              borderRadius: 6,
              flexShrink: 0,
            }}
          >
            <div style={{ width: 6, height: 6, borderRadius: 9999, backgroundColor: badgeFg }} />
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, color: badgeFg, letterSpacing: '0.06em', lineHeight: '14px', whiteSpace: 'nowrap' }}>
              {device === 'tablet' ? badgeShort : badgeLabel}
            </span>
          </div>
          <div style={{ width: 1, height: 22, backgroundColor: 'var(--color-border-subtle)', flexShrink: 0 }} />
          <div style={{ display: 'flex', alignItems: 'center', gap: 5, flexShrink: 0 }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)', letterSpacing: '0.06em' }}>
              P&amp;L
            </span>
            <span
              style={{
                fontFamily: 'JetBrains Mono',
                fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
                fontSize: 14,
                fontWeight: 700,
                color: isStale ? 'var(--color-text-muted)' : mtmText.startsWith('-') ? 'var(--color-loss)' : 'var(--color-profit)',
                textDecoration: isStale ? 'line-through' : 'none',
                fontVariantNumeric: 'tabular-nums',
                whiteSpace: 'nowrap',
              }}
            >
              {mtmText}
            </span>
          </div>
          {device === 'desktop' && (
            <>
              <div style={{ width: 1, height: 22, backgroundColor: 'var(--color-border-subtle)', flexShrink: 0 }} />
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, opacity: isStale ? 0.45 : 1, flexShrink: 0 }}>
                <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 500, color: 'var(--color-text-muted)', fontVariantNumeric: 'tabular-nums', whiteSpace: 'nowrap' }}>{deltaText}</span>
                <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 500, color: 'var(--color-text-muted)', fontVariantNumeric: 'tabular-nums', whiteSpace: 'nowrap' }}>{gammaText}</span>
                <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 500, color: 'var(--color-text-muted)', fontVariantNumeric: 'tabular-nums', whiteSpace: 'nowrap' }}>{vegaText}</span>
              </div>
            </>
          )}
          <div style={{ width: 1, height: 22, backgroundColor: 'var(--color-border-subtle)', flexShrink: 0 }} />
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)', letterSpacing: '0.04em' }}>Margin</span>
              <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-primary)', fontVariantNumeric: 'tabular-nums' }}>{marginPct}</span>
            </div>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 4,
                padding: '2px 7px',
                borderRadius: 6,
                backgroundColor: cashBreach ? 'var(--color-live-tint)' : 'var(--color-profit-tint)',
                border: `1px solid ${cashBreach ? 'var(--color-live)' : 'var(--color-profit-border)'}`,
              }}
            >
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: cashBreach ? 'var(--color-live-text)' : 'var(--color-profit-text)', letterSpacing: '0.04em' }}>
                Cash
              </span>
              <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: 700, color: cashBreach ? '#FB7185' : 'var(--color-profit-text)', fontVariantNumeric: 'tabular-nums' }}>
                {cashRatioPct}
              </span>
            </div>
          </div>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
          {device === 'desktop' && (
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 5,
                padding: '3px 7px',
                backgroundColor: 'var(--color-bg-elevated)',
                border: '1px solid var(--color-border-subtle)',
                borderRadius: 6,
                flexShrink: 0,
              }}
            >
              <div style={{ width: 5, height: 5, borderRadius: 9999, backgroundColor: 'var(--color-paper-bright)' }} />
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-info-text)', whiteSpace: 'nowrap' }}>
                {regimeLabel}
              </span>
            </div>
          )}
          <BrokerHealthStrip compact={device === 'tablet'} fyersStatus={isPartial ? 'degraded' : 'ok'} />
          {isStale && (
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 5,
                padding: '3px 7px',
                backgroundColor: 'var(--color-warn-tint)',
                border: '1px solid var(--color-warn)',
                borderRadius: 6,
              }}
            >
              <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 700, color: 'var(--color-warn-text)', whiteSpace: 'nowrap' }}>
                {`OLD ${staleAgeSec}`}
              </span>
            </div>
          )}
          <div
            layer-name="Alert bell"
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 4,
              padding: '5px 8px',
              backgroundColor: unackedAlerts > 0 ? 'var(--color-warn-tint)' : 'var(--color-bg-elevated)',
              border: `1px solid ${unackedAlerts > 0 ? 'var(--color-warn-border)' : 'var(--color-border-subtle)'}`,
              borderRadius: 6,
            }}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
              <path d="M8 2C5.5 2 4 3.8 4 6.2V9.5L2.5 11.5H13.5L12 9.5V6.2C12 3.8 10.5 2 8 2Z" stroke={unackedAlerts > 0 ? '#FCD34D' : '#A0A8B8'} strokeWidth="1.4" strokeLinejoin="round" />
              <path d="M6.5 12.5C6.7 13.4 7.3 14 8 14C8.7 14 9.3 13.4 9.5 12.5" stroke={unackedAlerts > 0 ? '#FCD34D' : '#A0A8B8'} strokeWidth="1.4" strokeLinecap="round" />
            </svg>
            <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: 700, color: unackedAlerts > 0 ? 'var(--color-warn-text)' : 'var(--color-text-muted)' }}>
              {unackedAlerts}
            </span>
          </div>
          <div
            layer-name="Kill switch button"
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              gap: 6,
              height: device === 'tablet' ? 40 : 34,
              padding: '0 11px',
              backgroundColor: 'var(--color-live)',
              border: '1px solid #FB7185',
              borderRadius: 6,
              flexShrink: 0,
            }}
          >
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
              <path d="M8 2V7.5" stroke="#FFFFFF" strokeWidth="1.8" strokeLinecap="round" />
              <path d="M4.6 4.1C3.3 5 2.5 6.4 2.5 8C2.5 11 5 13.5 8 13.5C11 13.5 13.5 11 13.5 8C13.5 6.4 12.7 5 11.4 4.1" stroke="#FFFFFF" strokeWidth="1.7" strokeLinecap="round" />
            </svg>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: '#FFFFFF', letterSpacing: '0.05em', whiteSpace: 'nowrap' }}>
              {device === 'tablet' ? 'STOP' : 'EMERGENCY STOP'}
            </span>
          </div>
        </div>
      </div>
      {isKilled && (
        <div
          layer-name="Killed lock ribbon"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            padding: '7px 16px',
            backgroundColor: '#881337',
            borderTop: '1px solid #FB7185',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <div style={{ width: 8, height: 8, borderRadius: 9999, backgroundColor: '#FFFFFF' }} />
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, color: '#FFFFFF', letterSpacing: '0.04em' }}>
              {killBannerText}
            </span>
          </div>
          <div style={{ display: 'flex', padding: '4px 10px', backgroundColor: 'rgba(255,255,255,0.16)', border: '1px solid rgba(255,255,255,0.45)', borderRadius: 6 }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: '#FFFFFF' }}>
              Open Resume Checklist
            </span>
          </div>
        </div>
      )}
    </div>
  );
}

function AppButton({
  variant = 'primary',
  size = 'md',
  state = 'default',
  label = 'Apply Filter',
  shortcut = '',
  icon = 'none', style,
}: {
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'success' | 'subtle';
  size?: 'sm' | 'md' | 'lg';
  state?: 'default' | 'hover' | 'active' | 'focus' | 'loading' | 'disabled';
  label?: string;
  shortcut?: string;
  icon?: 'none' | 'refresh' | 'download' | 'plus' | 'filter' | 'stop' | 'check' | 'search';
} & { style?: React.CSSProperties }) {
  const palette: Record<string, { bg: string; hover: string; active: string; border: string; fg: string }> = {
    primary: { bg: 'var(--color-paper)', hover: '#2563EB', active: '#1E40AF', border: 'var(--color-paper-bright)', fg: '#FFFFFF' },
    secondary: { bg: 'var(--color-bg-elevated)', hover: 'var(--color-bg-hover)', active: 'var(--color-bg-active)', border: 'var(--color-border-strong)', fg: 'var(--color-text-primary)' },
    ghost: { bg: 'transparent', hover: 'var(--color-bg-hover)', active: 'var(--color-bg-active)', border: 'transparent', fg: 'var(--color-text-secondary)' },
    danger: { bg: 'var(--color-live)', hover: 'var(--color-live-bright)', active: '#9F1239', border: '#FB7185', fg: '#FFFFFF' },
    success: { bg: '#047857', hover: '#059669', active: '#065F46', border: 'var(--color-profit)', fg: '#FFFFFF' },
    subtle: { bg: 'var(--color-info-tint)', hover: 'rgba(29,78,216,0.26)', active: 'rgba(29,78,216,0.34)', border: 'var(--color-info-border)', fg: 'var(--color-info-text)' },
  };
  const p = palette[variant] ?? palette.primary;
  const padMap = { sm: '5px 10px', md: '7px 14px', lg: '10px 18px' };
  const hMap = { sm: 28, md: 34, lg: 40 };
  const fsMap = { sm: 11, md: 12, lg: 13 };
  const bg = state === 'hover' ? p.hover : state === 'active' ? p.active : state === 'disabled' ? 'var(--color-bg-elevated)' : p.bg;
  const fg = state === 'disabled' ? 'var(--color-text-disabled)' : p.fg;
  const border = state === 'focus' ? '#60A5FA' : state === 'disabled' ? 'var(--color-border-subtle)' : p.border;
  const shadow = state === 'focus' ? '0 0 0 2px rgba(59,130,246,0.35)' : 'none';
  return (
    <div
      layer-name={`Button ${label}`}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 6,
        height: hMap[size],
        padding: padMap[size],
        backgroundColor: bg,
        border: `1px solid ${border}`,
        borderRadius: 6,
        boxShadow: shadow,
        opacity: state === 'disabled' ? 0.65 : state === 'loading' ? 0.88 : 1,
        flexShrink: 0, ...style,
      }}
    >
      {state === 'loading' ? (
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
          <circle cx="8" cy="8" r="6" stroke={fg} strokeWidth="2" opacity="0.25" />
          <path d="M8 2A6 6 0 0 1 14 8" stroke={fg} strokeWidth="2" strokeLinecap="round" />
        </svg>
      ) : icon !== 'none' ? (
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
          {icon === 'refresh' && <path d="M13 8A5 5 0 1 1 11.5 4.4M13 2.5V5.5H10" stroke={fg} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />}
          {icon === 'download' && <path d="M8 2.5V10.5M5 7.5L8 10.5L11 7.5M3 13H13" stroke={fg} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />}
          {icon === 'plus' && <path d="M8 3V13M3 8H13" stroke={fg} strokeWidth="1.7" strokeLinecap="round" />}
          {icon === 'filter' && <path d="M2.5 3.5H13.5L9.5 8.2V12.5L6.5 11V8.2L2.5 3.5Z" stroke={fg} strokeWidth="1.4" strokeLinejoin="round" />}
          {icon === 'stop' && <path d="M8 2V7.5M4.6 4.1C3.3 5 2.5 6.4 2.5 8C2.5 11 5 13.5 8 13.5C11 13.5 13.5 11 13.5 8C13.5 6.4 12.7 5 11.4 4.1" stroke={fg} strokeWidth="1.6" strokeLinecap="round" />}
          {icon === 'check' && <path d="M3 8.5L6.2 11.7L13 4.5" stroke={fg} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />}
          {icon === 'search' && <><circle cx="7" cy="7" r="4.2" stroke={fg} strokeWidth="1.5" /><path d="M10.2 10.2L13.5 13.5" stroke={fg} strokeWidth="1.5" strokeLinecap="round" /></>}
        </svg>
      ) : null}
      <span
        style={{
          fontFamily: 'Inter',
          fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
          fontSize: fsMap[size],
          fontWeight: 600,
          lineHeight: '14px',
          color: fg,
          whiteSpace: 'nowrap',
        }}
      >
        {state === 'loading' ? `${label}…` : label}
      </span>
      {shortcut && (
        <div
          style={{
            padding: '1px 5px',
            borderRadius: 4,
            backgroundColor: variant === 'secondary' || variant === 'ghost' ? 'var(--color-bg-chrome)' : 'rgba(255,255,255,0.16)',
            border: '1px solid rgba(255,255,255,0.18)',
          }}
        >
          <span
            style={{
              fontFamily: 'JetBrains Mono',
              fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
              fontSize: 10,
              fontWeight: 600,
              lineHeight: '12px',
              color: fg,
            }}
          >
            {shortcut}
          </span>
        </div>
      )}
    </div>
  );
}

function KpiMetricTile({
  label = "TODAY'S P&L (LIVE)",
  value = '+₹1,24,850.50',
  delta = '+4.99% day',
  subtext = 'Booked ₹82,400 · Open ₹42,450',
  tone = 'profit',
  importance = 'secondary',
  stale = false,
  partial = false,
  infoHint = false, style,
}: {
  label?: string;
  value?: string;
  delta?: string;
  subtext?: string;
  tone?: 'neutral' | 'profit' | 'loss' | 'warn' | 'live' | 'paper' | 'cb_pos' | 'cb_neg';
  importance?: 'primary' | 'secondary';
  stale?: boolean;
  partial?: boolean;
  infoHint?: boolean;
} & { style?: React.CSSProperties }) {
  const toneColor: Record<string, string> = {
    neutral: 'var(--color-text-primary)',
    profit: 'var(--color-profit)',
    loss: 'var(--color-loss)',
    warn: 'var(--color-warn)',
    live: '#FB7185',
    paper: '#60A5FA',
    cb_pos: 'var(--color-cb-pos)',
    cb_neg: 'var(--color-cb-neg)',
  };
  const accentBorder: Record<string, string> = {
    neutral: 'var(--color-border-subtle)',
    profit: 'var(--color-profit-border)',
    loss: 'var(--color-loss-border)',
    warn: 'var(--color-warn-border)',
    live: 'var(--color-live-border)',
    paper: 'var(--color-info-border)',
    cb_pos: 'var(--color-info-border)',
    cb_neg: 'var(--color-warn-border)',
  };
  const tintTop: Record<string, string> = {
    neutral: 'rgba(243,245,248,0.04)',
    profit: 'rgba(16,185,129,0.10)',
    loss: 'rgba(244,63,94,0.10)',
    warn: 'rgba(245,158,11,0.10)',
    live: 'rgba(190,18,60,0.12)',
    paper: 'rgba(29,78,216,0.12)',
    cb_pos: 'rgba(37,99,235,0.12)',
    cb_neg: 'rgba(234,88,12,0.12)',
  };
  const isHero = importance === 'primary';
  const valCol = stale ? 'var(--color-text-muted)' : (toneColor[tone] ?? 'var(--color-text-primary)');
  const borderCol = stale ? 'var(--color-warn)' : partial ? 'var(--color-warn-border)' : (accentBorder[tone] ?? 'var(--color-border-subtle)');
  const bgImage = isHero && !stale
    ? `linear-gradient(180deg, ${tintTop[tone] ?? tintTop.neutral} 0%, rgba(18,20,24,0) 64%)`
    : 'none';
  return (
    <div
      layer-name="KPI metric tile"
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: isHero ? 7 : 6,
        padding: isHero ? '14px 14px' : '12px 14px',
        backgroundColor: isHero ? 'var(--color-bg-surface-raised)' : 'var(--color-bg-surface)',
        backgroundImage: bgImage,
        border: `1px ${partial ? 'dashed' : 'solid'} ${isHero && !stale && !partial ? 'var(--color-border-strong)' : borderCol}`,
        borderTop: isHero && !stale ? `2px solid ${valCol}` : `1px ${partial ? 'dashed' : 'solid'} ${borderCol}`,
        borderRadius: 8,
        opacity: stale ? 0.65 : 1,
        flex: 1,
        minWidth: 0, ...style,
      }}
    >
      <div layer-name="KPI header" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 4, minWidth: 0, flex: 1, overflow: 'hidden' }}>
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 10,
              fontWeight: 600,
              lineHeight: '14px',
              letterSpacing: '0.05em',
              color: isHero ? 'var(--color-text-secondary)' : 'var(--color-text-muted)',
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              whiteSpace: 'nowrap',
            }}
          >
            {label}
          </span>
          {infoHint && (
            <svg width="11" height="11" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
              <circle cx="8" cy="8" r="6" stroke="#6E7788" strokeWidth="1.4" />
              <path d="M8 7.2V11M8 5V5.3" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
            </svg>
          )}
        </div>
        {(delta || partial || stale) && (
          <span
            style={{
              fontFamily: 'JetBrains Mono',
              fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
              fontSize: 10,
              fontWeight: 600,
              lineHeight: '14px',
              color: stale || partial ? 'var(--color-warn-text)' : valCol,
              fontVariantNumeric: 'tabular-nums',
              flexShrink: 0,
              whiteSpace: 'nowrap',
            }}
          >
            {stale ? 'OUTDATED' : partial ? 'PARTIAL' : delta}
          </span>
        )}
      </div>
      <span
        layer-name="KPI value"
        style={{
          fontFamily: 'JetBrains Mono',
          fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
          fontSize: isHero ? 23 : 20,
          fontWeight: 700,
          lineHeight: isHero ? '28px' : '25px',
          letterSpacing: '-0.02em',
          color: valCol,
          fontVariantNumeric: 'tabular-nums',
          textDecoration: stale ? 'line-through' : 'none',
          whiteSpace: 'nowrap',
        }}
      >
        {value}
      </span>
      {subtext && (
        <span
          layer-name="KPI subtext"
          style={{
            fontFamily: 'Inter',
            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 11,
            fontWeight: 400,
            lineHeight: '15px',
            color: 'var(--color-text-secondary)',
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: 'nowrap',
          }}
        >
          {subtext}
        </span>
      )}
    </div>
  );
}

function SidebarNav({
  activeRoute = 'live',
  hoveredRoute = '',
  collapsed = false,
  actionBadge = 3,
  lifecycleBadge = 1,
  nodeProfile = 'M5 Max · 128 GB',
  showScrollbar = true, style,
}: {
  activeRoute?: 'live' | 'chain' | 'action-center' | 'rms' | 'jobs' | 'strategy-lab' | 'journal' | 'ml-autofactory' | 'lifecycle' | 'tax' | 'screener' | 'fleet' | 'data-analytics';
  hoveredRoute?: string;
  collapsed?: boolean;
  actionBadge?: number;
  lifecycleBadge?: number;
  nodeProfile?: string;
  showScrollbar?: boolean;
} & { style?: React.CSSProperties }) {
  const sections = [
    {
      label: 'TRADING',
      items: [
        { id: 'live', name: 'Home', key: '1', badge: 0 },
        { id: 'chain', name: 'Option Chain', key: '2', badge: 0 },
        { id: 'action-center', name: 'Approvals & Alerts', key: '3', badge: actionBadge },
        { id: 'rms', name: 'Risk & Rules', key: '4', badge: 0 },
        { id: 'jobs', name: 'Daily Tasks & Storage', key: '5', badge: 0 },
      ],
    },
    {
      label: 'IDEAS & AI',
      items: [
        { id: 'strategy-lab', name: 'Strategy Discovery', key: '6', badge: 0 },
        { id: 'journal', name: 'Trade Journal', key: '7', badge: 0 },
        { id: 'ml-autofactory', name: 'AI & Market Mood', key: '8', badge: 0 },
        { id: 'lifecycle', name: 'Live Promotions', key: '9', badge: lifecycleBadge },
      ],
    },
    {
      label: 'TAX & SETUP',
      items: [
        { id: 'tax', name: 'Tax & ITR', key: '0', badge: 0 },
        { id: 'screener', name: 'Symbol Picker', key: 'S', badge: 0 },
        { id: 'fleet', name: 'This Machine & Backup', key: 'M', badge: 0 },
        { id: 'data-analytics', name: 'Data Analytics', key: 'D', badge: 0 },
      ],
    },
  ];

  return (
    <div
      layer-name="Sidebar nav"
      style={{
        display: 'flex',
        flexDirection: 'row',
        width: collapsed ? 64 : 220,
        backgroundColor: 'var(--color-bg-chrome)',
        borderRight: '1px solid var(--color-border-subtle)',
        flexShrink: 0, ...style,
      }}
    >
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          justifyContent: 'space-between',
          flex: 1,
          minWidth: 0,
          padding: collapsed ? '12px 6px 12px 8px' : '12px 6px 12px 10px',
          gap: 12,
        }}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div
            layer-name="Sidebar utility bar"
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: collapsed ? 'center' : 'space-between',
              padding: collapsed ? '0 0 6px' : '0 4px 6px 8px',
              borderBottom: '1px solid var(--color-border-row)',
            }}
          >
            {!collapsed && (
              <span
                style={{
                  fontFamily: 'Inter',
                  fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
                  fontSize: 10,
                  fontWeight: 700,
                  letterSpacing: '0.08em',
                  color: 'var(--color-text-muted)',
                  lineHeight: '14px',
                }}
              >
                NAVIGATION
              </span>
            )}
            <div
              layer-name="Collapse rail toggle"
              style={{
                width: 24,
                height: 24,
                borderRadius: 6,
                backgroundColor: 'var(--color-bg-elevated)',
                border: '1px solid var(--color-border-subtle)',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                flexShrink: 0,
              }}
            >
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
                {collapsed ? (
                  <path d="M5.5 3.5L10 8L5.5 12.5M9.5 3.5L14 8L9.5 12.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                ) : (
                  <path d="M10.5 3.5L6 8L10.5 12.5M6.5 3.5L2 8L6.5 12.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                )}
              </svg>
            </div>
          </div>

          {sections.map((sec) => (
            <div key={sec.label} layer-name={`Nav group ${sec.label}`} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
              {!collapsed && (
                <span
                  style={{
                    fontFamily: 'Inter',
                    fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
                    fontSize: 10,
                    fontWeight: 600,
                    letterSpacing: '0.08em',
                    color: 'var(--color-text-muted)',
                    padding: '0 8px 4px',
                    lineHeight: '14px',
                  }}
                >
                  {sec.label}
                </span>
              )}
              {sec.items.map((item) => {
                const active = item.id === activeRoute;
                const hovered = !active && item.id === hoveredRoute;
                return (
                  <div
                    key={item.id}
                    layer-name={`Nav ${item.name}`}
                    style={{
                      position: 'relative',
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: collapsed ? 'center' : 'space-between',
                      gap: 8,
                      padding: collapsed ? '8px 0' : '6px 8px',
                      borderRadius: 6,
                      backgroundColor: active ? 'var(--color-info-tint)' : hovered ? 'var(--color-bg-hover)' : 'transparent',
                      border: `1px solid ${active ? 'var(--color-info-border)' : hovered ? 'var(--color-border-strong)' : 'transparent'}`,
                      borderLeft: active ? '3px solid #3B82F6' : `1px solid ${hovered ? 'var(--color-border-strong)' : 'transparent'}`,
                    }}
                  >
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                      <div
                        style={{
                          width: 16,
                          height: 16,
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'center',
                          flexShrink: 0,
                        }}
                      >
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
                          {item.id === 'live' && <path d="M2 10H5L7 4L9.5 12L11.5 8H14" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />}
                          {item.id === 'chain' && <path d="M2.5 4H13.5M2.5 8H13.5M2.5 12H13.5M8 4V12" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinecap="round" />}
                          {item.id === 'action-center' && <path d="M3 8.5L6.2 11.7L13 4.5" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />}
                          {item.id === 'rms' && <path d="M8 2L13 4.2V8.2C13 11.2 10.8 13.4 8 14.3C5.2 13.4 3 11.2 3 8.2V4.2L8 2Z" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinejoin="round" />}
                          {item.id === 'jobs' && <path d="M3 4H7V8H3V4ZM9 8H13V12H9V8ZM7 6H11V8" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinejoin="round" />}
                          {item.id === 'strategy-lab' && <path d="M3 12L6.5 7.5L9.5 9.5L13 4" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />}
                          {item.id === 'journal' && <path d="M3 3.5H13V12.5H3V3.5ZM6 7H10M6 9.5H9" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinecap="round" />}
                          {item.id === 'ml-autofactory' && <path d="M8 2.5L13.5 5.5V10.5L8 13.5L2.5 10.5V5.5L8 2.5Z" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinejoin="round" />}
                          {item.id === 'lifecycle' && <path d="M4 12V6M8 12V3.5M12 12V8.5" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.6" strokeLinecap="round" />}
                          {item.id === 'tax' && <path d="M4 2.5H10.5L12.5 4.5V13.5H4V2.5ZM6.5 7.5H10M6.5 10H10" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinecap="round" />}
                          {item.id === 'screener' && <path d="M2.5 3.5H13.5L9.5 8.5V12.5L6.5 11V8.5L2.5 3.5Z" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinejoin="round" />}
                          {item.id === 'fleet' && <path d="M2.5 4H13.5V7.5H2.5V4ZM2.5 9.5H13.5V12.5H2.5V9.5Z" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinejoin="round" />}
                          {item.id === 'data-analytics' && <path d="M2.5 12.5H13.5M4.5 10V6.5M8 10V3.5M11.5 10V5.5" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.5" strokeLinecap="round" />}
                        </svg>
                      </div>
                      {!collapsed && (
                        <span
                          style={{
                            fontFamily: 'Inter',
                            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
                            fontSize: 12,
                            fontWeight: active ? 600 : 500,
                            color: active || hovered ? 'var(--color-text-primary)' : 'var(--color-text-secondary)',
                            lineHeight: '16px',
                            whiteSpace: 'nowrap',
                          }}
                        >
                          {item.name}
                        </span>
                      )}
                    </div>
                    {!collapsed && (
                      item.badge > 0 ? (
                        <div style={{ padding: '1px 6px', borderRadius: 9999, backgroundColor: 'var(--color-live)' }}>
                          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 700, color: '#FFFFFF', lineHeight: '14px' }}>{item.badge}</span>
                        </div>
                      ) : (
                        <div
                          style={{
                            padding: '1px 5px',
                            borderRadius: 4,
                            backgroundColor: active ? 'var(--color-bg-elevated)' : 'var(--color-bg-surface)',
                            border: '1px solid var(--color-border-subtle)',
                          }}
                        >
                          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 500, color: active ? 'var(--color-info-text)' : 'var(--color-text-muted)', lineHeight: '12px' }}>{item.key}</span>
                        </div>
                      )
                    )}
                    {collapsed && hovered && (
                      <div
                        layer-name="Rail hover tooltip"
                        style={{
                          position: 'absolute',
                          left: 54,
                          top: 2,
                          display: 'flex',
                          alignItems: 'center',
                          gap: 8,
                          padding: '6px 10px',
                          backgroundColor: 'var(--color-bg-elevated)',
                          border: '1px solid var(--color-border-strong)',
                          borderRadius: 6,
                          zIndex: 20,
                        }}
                      >
                        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-primary)', whiteSpace: 'nowrap' }}>{item.name}</span>
                        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-info-text)' }}>{item.key}</span>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          ))}
        </div>

        {!collapsed && (
          <div
            layer-name="This machine badge"
            style={{
              display: 'flex',
              flexDirection: 'column',
              gap: 4,
              padding: '10px',
              backgroundColor: 'var(--color-bg-surface)',
              border: '1px solid var(--color-border-subtle)',
              borderRadius: 8,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6 }}>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: 'var(--color-profit-text)', whiteSpace: 'nowrap' }}>{nodeProfile}</span>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 9, fontWeight: 600, color: 'var(--color-info-text)', whiteSpace: 'nowrap' }}>AUTO</span>
            </div>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-muted)', lineHeight: '14px' }}>
              Single-host · Search ⌘K · Stop ⇧Esc
            </span>
          </div>
        )}
      </div>
      {showScrollbar && (
        <div
          layer-name="Sidebar scrollbar track"
          style={{
            display: 'flex',
            flexDirection: 'column',
            width: 4,
            backgroundColor: 'var(--color-scrollbar-track)',
            padding: '10px 0',
            flexShrink: 0,
          }}
        >
          <div style={{ width: 4, height: 180, borderRadius: 9999, backgroundColor: 'var(--color-scrollbar-thumb)' }} />
        </div>
      )}
    </div>
  );
}

function FormInput({
  kind = 'text',
  state = 'default',
  label = 'Daily Loss Limit',
  value = '',
  placeholder = 'Enter amount…',
  prefix = '',
  suffix = '',
  helperText = '',
  errorText = '',
  width = 280, style,
}: {
  kind?: 'text' | 'rupee' | 'search' | 'phone_code' | 'textarea';
  state?: 'default' | 'hover' | 'focus' | 'filled' | 'error' | 'warn' | 'disabled';
  label?: string;
  value?: string;
  placeholder?: string;
  prefix?: string;
  suffix?: string;
  helperText?: string;
  errorText?: string;
  /**
   * Field width
   * @min 180
   * @max 560
   * @unit px
   */
  width?: number;
} & { style?: React.CSSProperties }) {
  const borderCol =
    state === 'focus' ? 'var(--color-border-focus)' :
    state === 'error' ? 'var(--color-loss)' :
    state === 'warn' ? 'var(--color-warn)' :
    state === 'hover' ? 'var(--color-border-strong)' :
    'var(--color-border-subtle)';
  const shadow =
    state === 'focus' ? '0 0 0 2px rgba(59,130,246,0.28)' :
    state === 'error' ? '0 0 0 2px rgba(244,63,94,0.20)' :
    'none';
  const showValue = value || (state === 'filled' ? '₹25,000' : '');
  const isMono = kind === 'rupee' || kind === 'phone_code';

  if (kind === 'phone_code') {
    const digits = (value || '4829').padEnd(6, '·').slice(0, 6).split('');
    return (
      <div layer-name="Input phone code" style={{ display: 'flex', flexDirection: 'column', gap: 6, width, flexShrink: 0, ...style }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-info-text)', letterSpacing: '0.02em' }}>
            {label || '6-Digit Phone Code (Authenticator App)'}
          </span>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)' }}>
            21s left
          </span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          {digits.map((d, i) => {
            const active = i === 4 && state !== 'error' && state !== 'disabled';
            return (
              <div
                key={i}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  flex: 1,
                  height: 40,
                  borderRadius: 6,
                  backgroundColor: 'var(--color-bg-chrome)',
                  border: `1px solid ${state === 'error' ? 'var(--color-loss)' : active ? 'var(--color-border-focus)' : 'var(--color-border-strong)'}`,
                  boxShadow: active ? '0 0 0 2px rgba(59,130,246,0.28)' : 'none',
                }}
              >
                <span
                  style={{
                    fontFamily: 'JetBrains Mono',
                    fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
                    fontSize: 16,
                    fontWeight: 700,
                    color: d === '·' ? 'var(--color-text-disabled)' : 'var(--color-text-primary)',
                  }}
                >
                  {d}
                </span>
              </div>
            );
          })}
        </div>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: state === 'error' ? 'var(--color-loss-text)' : 'var(--color-text-muted)', lineHeight: '14px' }}>
          {state === 'error' ? (errorText || 'Code did not match. Wait for the next 30s code.') : (helperText || 'Offline 30s rolling code · Never SMS OTP')}
        </span>
      </div>
    );
  }

  return (
    <div layer-name={`Input ${label}`} style={{ display: 'flex', flexDirection: 'column', gap: 5, width, flexShrink: 0, opacity: state === 'disabled' ? 0.6 : 1, ...style }}>
      {label && (
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>
          {label}
        </span>
      )}
      <div
        style={{
          display: 'flex',
          alignItems: kind === 'textarea' ? 'flex-start' : 'center',
          gap: 8,
          height: kind === 'textarea' ? 68 : 34,
          padding: kind === 'textarea' ? '8px 10px' : '0 10px',
          borderRadius: 6,
          backgroundColor: state === 'disabled' ? 'var(--color-bg-surface)' : 'var(--color-bg-chrome)',
          border: `1px solid ${borderCol}`,
          boxShadow: shadow,
        }}
      >
        {kind === 'search' && (
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
            <circle cx="7" cy="7" r="4.2" stroke="#6E7788" strokeWidth="1.5" />
            <path d="M10.2 10.2L13.5 13.5" stroke="#6E7788" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        )}
        {(prefix || kind === 'rupee') && (
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-muted)' }}>
            {prefix || '₹'}
          </span>
        )}
        <span
          style={{
            fontFamily: isMono ? 'JetBrains Mono' : 'Inter',
            fontFeatureSettings: isMono ? '"tnum" 1, "calt" 1, "zero" 1' : '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 12,
            fontWeight: showValue ? 500 : 400,
            color: showValue ? 'var(--color-text-primary)' : 'var(--color-text-muted)',
            flex: 1,
            minWidth: 0,
            lineHeight: '16px',
            whiteSpace: kind === 'textarea' ? 'normal' : 'nowrap',
          }}
        >
          {showValue || placeholder}
        </span>
        {suffix && (
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)', padding: '2px 5px', borderRadius: 4, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-subtle)' }}>
            {suffix}
          </span>
        )}
      </div>
      {(errorText || helperText) && (
        <span
          style={{
            fontFamily: 'Inter',
            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 11,
            color: state === 'error' ? 'var(--color-loss-text)' : state === 'warn' ? 'var(--color-warn-text)' : 'var(--color-text-muted)',
            lineHeight: '14px',
          }}
        >
          {state === 'error' ? (errorText || helperText) : helperText}
        </span>
      )}
    </div>
  );
}

function SegmentedControl({
  items = ['Daily', 'Weekly', 'Monthly', 'Yearly'],
  activeIndex = 2,
  hoveredIndex = -1,
  size = 'md', style,
}: {
  items?: string[];
  activeIndex?: number;
  hoveredIndex?: number;
  size?: 'sm' | 'md';
} & { style?: React.CSSProperties }) {
  const pad = size === 'sm' ? '4px 10px' : '6px 12px';
  const fs = size === 'sm' ? 11 : 12;
  return (
    <div
      layer-name="Segmented control"
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: 2,
        padding: 3,
        borderRadius: 6,
        backgroundColor: 'var(--color-bg-chrome)',
        border: '1px solid var(--color-border-subtle)',
        width: 'fit-content',
        flexShrink: 0, ...style,
      }}
    >
      {items.map((label, idx) => {
        const active = idx === activeIndex;
        const hovered = !active && idx === hoveredIndex;
        return (
          <div
            key={`${label}-${idx}`}
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              padding: pad,
              borderRadius: 4,
              backgroundColor: active ? 'var(--color-info-tint)' : hovered ? 'var(--color-bg-hover)' : 'transparent',
              border: `1px solid ${active ? 'var(--color-info-border)' : 'transparent'}`,
            }}
          >
            <span
              style={{
                fontFamily: 'Inter',
                fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
                fontSize: fs,
                fontWeight: active ? 700 : 500,
                lineHeight: '14px',
                color: active ? 'var(--color-info-text)' : hovered ? 'var(--color-text-primary)' : 'var(--color-text-secondary)',
                whiteSpace: 'nowrap',
              }}
            >
              {label}
            </span>
          </div>
        );
      })}
    </div>
  );
}

function SelectDropdown({
  label = 'Group By',
  selectedLabel = 'Broker (Segment-Locked)',
  placeholder = 'Choose option…',
  state = 'default',
  showSearch = false,
  showScrollbar = true,
  width = 240,
  options = [
    { label: 'Broker (Segment-Locked)', meta: '3 active', selected: true, hovered: false },
    { label: 'Strategy Name', meta: '12 tested', selected: false, hovered: true },
    { label: 'Symbol / Instrument', meta: '42 tracked', selected: false, hovered: false },
    { label: 'Market Mood', meta: '5 moods', selected: false, hovered: false },
    { label: 'Day of Week', meta: 'Mon–Fri', selected: false, hovered: false },
  ], style,
}: {
  label?: string;
  selectedLabel?: string;
  placeholder?: string;
  state?: 'default' | 'hover' | 'open' | 'disabled';
  showSearch?: boolean;
  showScrollbar?: boolean;
  width?: number;
  options?: { label: string; meta?: string; selected?: boolean; hovered?: boolean }[];
} & { style?: React.CSSProperties }) {
  const isOpen = state === 'open';
  const borderCol = isOpen ? 'var(--color-border-focus)' : state === 'hover' ? 'var(--color-border-strong)' : 'var(--color-border-subtle)';
  return (
    <div layer-name={`Dropdown ${label}`} style={{ display: 'flex', flexDirection: 'column', gap: 5, width, flexShrink: 0, opacity: state === 'disabled' ? 0.55 : 1, ...style }}>
      {label && (
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>
          {label}
        </span>
      )}
      <div
        layer-name="Dropdown trigger"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 8,
          height: 34,
          padding: '0 10px',
          borderRadius: 6,
          backgroundColor: state === 'hover' ? 'var(--color-bg-hover)' : 'var(--color-bg-elevated)',
          border: `1px solid ${borderCol}`,
          boxShadow: isOpen ? '0 0 0 2px rgba(59,130,246,0.25)' : 'none',
        }}
      >
        <span
          style={{
            fontFamily: 'Inter',
            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 12,
            fontWeight: 500,
            color: selectedLabel ? 'var(--color-text-primary)' : 'var(--color-text-muted)',
            whiteSpace: 'nowrap',
          }}
        >
          {selectedLabel || placeholder}
        </span>
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
          {isOpen ? (
            <path d="M4 10L8 6L12 10" stroke="#93C5FD" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
          ) : (
            <path d="M4 6L8 10L12 6" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
          )}
        </svg>
      </div>
      {isOpen && (
        <div
          layer-name="Dropdown menu popover"
          style={{
            display: 'flex',
            flexDirection: 'column',
            borderRadius: 8,
            backgroundColor: 'var(--color-bg-elevated)',
            border: '1px solid var(--color-border-strong)',
            overflow: 'hidden',
          }}
        >
          {showSearch && (
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, padding: '7px 10px', backgroundColor: 'var(--color-bg-chrome)', borderBottom: '1px solid var(--color-border-subtle)' }}>
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
                <circle cx="7" cy="7" r="4.2" stroke="#6E7788" strokeWidth="1.5" />
                <path d="M10.2 10.2L13.5 13.5" stroke="#6E7788" strokeWidth="1.5" strokeLinecap="round" />
              </svg>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-muted)' }}>
                Type to filter…
              </span>
            </div>
          )}
          <div style={{ display: 'flex', flexDirection: 'row', width: '100%' }}>
            <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0, padding: 4, gap: 2 }}>
              {options.map((opt, idx) => (
                <div
                  key={`${opt.label}-${idx}`}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                    padding: '6px 8px',
                    borderRadius: 6,
                    backgroundColor: opt.selected ? 'var(--color-info-tint)' : opt.hovered ? 'var(--color-bg-hover)' : 'transparent',
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
                    {opt.selected ? (
                      <svg width="12" height="12" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
                        <path d="M3 8.5L6.2 11.7L13 4.5" stroke="#60A5FA" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    ) : (
                      <div style={{ width: 12, height: 12, flexShrink: 0 }} />
                    )}
                    <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: opt.selected ? 600 : 400, color: opt.selected ? 'var(--color-text-primary)' : opt.hovered ? 'var(--color-text-primary)' : 'var(--color-text-body)', whiteSpace: 'nowrap' }}>
                      {opt.label}
                    </span>
                  </div>
                  {opt.meta && (
                    <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', whiteSpace: 'nowrap' }}>
                      {opt.meta}
                    </span>
                  )}
                </div>
              ))}
            </div>
            {showScrollbar && (
              <div style={{ display: 'flex', flexDirection: 'column', width: 6, padding: '6px 1px', backgroundColor: 'var(--color-scrollbar-track)', borderLeft: '1px solid var(--color-border-row)', flexShrink: 0 }}>
                <div style={{ width: 4, height: 52, borderRadius: 9999, backgroundColor: 'var(--color-scrollbar-thumb)' }} />
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function DateRangePicker({
  label = 'Date Range (IST)',
  rangeText = '01 Nov — 30 Nov 2026',
  activePreset = '30d',
  open = false,
  showHolidayDots = true, style,
}: {
  label?: string;
  rangeText?: string;
  activePreset?: 'today' | '7d' | '30d' | 'fy' | 'custom';
  open?: boolean;
  showHolidayDots?: boolean;
} & { style?: React.CSSProperties }) {
  const presets = [
    { id: 'today', label: 'Today' },
    { id: '7d', label: '7D' },
    { id: '30d', label: '30D' },
    { id: 'fy', label: 'FY 25-26' },
  ];
  const weeks = [
    ['', '', '', '', '', '', '1'],
    ['2', '3', '4', '5', '6', '7', '8'],
    ['9', '10', '11', '12', '13', '14', '15'],
    ['16', '17', '18', '19', '20', '21', '22'],
    ['23', '24', '25', '26', '27', '28', '29'],
  ];
  const holidays = ['5', '24'];
  return (
    <div layer-name="Date range picker" style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0, ...style }}>
      {label && (
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>
          {label}
        </span>
      )}
      <div
        layer-name="Date picker trigger"
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: 8,
          height: 34,
          padding: '0 10px',
          borderRadius: 6,
          backgroundColor: 'var(--color-bg-elevated)',
          border: `1px solid ${open ? 'var(--color-border-focus)' : 'var(--color-border-subtle)'}`,
          boxShadow: open ? '0 0 0 2px rgba(59,130,246,0.25)' : 'none',
          width: 'fit-content',
        }}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
          <rect x="2" y="3.5" width="12" height="10.5" rx="2" stroke="#93C5FD" strokeWidth="1.4" />
          <path d="M2 6.8H14M5.5 2V4.5M10.5 2V4.5" stroke="#93C5FD" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-primary)', whiteSpace: 'nowrap' }}>
          {rangeText}
        </span>
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
          <path d="M4 6L8 10L12 6" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </div>
      {open && (
        <div
          layer-name="Date picker popover"
          style={{
            display: 'flex',
            flexDirection: 'row',
            width: 344,
            borderRadius: 12,
            backgroundColor: 'var(--color-bg-elevated)',
            border: '1px solid var(--color-border-strong)',
            overflow: 'hidden',
          }}
        >
          <div style={{ display: 'flex', flexDirection: 'column', width: 92, padding: 10, gap: 4, backgroundColor: 'var(--color-bg-chrome)', borderRight: '1px solid var(--color-border-subtle)' }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, color: 'var(--color-text-muted)', letterSpacing: '0.06em', padding: '2px 6px' }}>
              PRESETS
            </span>
            {presets.map((p) => {
              const active = p.id === activePreset;
              return (
                <div
                  key={p.id}
                  style={{
                    padding: '6px 8px',
                    borderRadius: 6,
                    backgroundColor: active ? 'var(--color-info-tint)' : 'transparent',
                    border: `1px solid ${active ? 'var(--color-info-border)' : 'transparent'}`,
                  }}
                >
                  <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: active ? 700 : 500, color: active ? 'var(--color-info-text)' : 'var(--color-text-secondary)' }}>
                    {p.label}
                  </span>
                </div>
              );
            })}
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', flex: 1, padding: 12, gap: 8 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, color: 'var(--color-text-primary)' }}>
                November 2026
              </span>
              <div style={{ display: 'flex', gap: 4 }}>
                <div style={{ width: 22, height: 22, borderRadius: 6, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
                  <svg width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M7.5 2.5L4 6L7.5 9.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg>
                </div>
                <div style={{ width: 22, height: 22, borderRadius: 6, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
                  <svg width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M4.5 2.5L8 6L4.5 9.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg>
                </div>
              </div>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              {['M', 'T', 'W', 'T', 'F', 'S', 'S'].map((d, i) => (
                <div key={i} style={{ width: 28, display: 'flex', justifyContent: 'center' }}>
                  <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)' }}>{d}</span>
                </div>
              ))}
            </div>
            {weeks.map((wk, wi) => (
              <div key={wi} style={{ display: 'flex', justifyContent: 'space-between' }}>
                {wk.map((day, di) => {
                  const num = Number(day);
                  const isEdge = day === '9' || day === '26';
                  const inBand = num > 9 && num < 26;
                  const isHol = showHolidayDots && holidays.includes(day);
                  return (
                    <div
                      key={di}
                      style={{
                        width: 28,
                        height: 26,
                        display: 'flex',
                        flexDirection: 'column',
                        alignItems: 'center',
                        justifyContent: 'center',
                        borderRadius: isEdge ? 6 : 4,
                        backgroundColor: isEdge ? 'var(--color-paper)' : inBand ? 'var(--color-info-tint)' : 'transparent',
                        border: day === '18' ? '1px solid var(--color-border-focus)' : '1px solid transparent',
                        gap: 1,
                      }}
                    >
                      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: isEdge ? 700 : 500, color: !day ? 'transparent' : isEdge ? '#FFFFFF' : di >= 5 ? 'var(--color-text-muted)' : 'var(--color-text-body)', lineHeight: '12px' }}>
                        {day || '0'}
                      </span>
                      {isHol && <div style={{ width: 4, height: 4, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />}
                    </div>
                  );
                })}
              </div>
            ))}
            {showHolidayDots && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, paddingTop: 6, borderTop: '1px solid var(--color-border-row)' }}>
                <div style={{ width: 5, height: 5, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>
                  Exchange holiday (excluded from gaps)
                </span>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function TooltipPopover({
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
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width,
        borderRadius: 8,
        backgroundColor: 'var(--color-bg-elevated)',
        border: '1px solid var(--color-border-strong)',
        borderTop: `2px solid ${col}`,
        padding: '10px 12px',
        gap: 6,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6 }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '14px' }}>
          {title}
        </span>
      </div>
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
      {description && (
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>
          {description}
        </span>
      )}
      {timestamp && (
        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', paddingTop: 4, borderTop: '1px solid var(--color-border-row)' }}>
          {timestamp}
        </span>
      )}
    </div>
  );

  if (arrow === 'left') {
    return (
      <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, ...style }}>
        <svg width="7" height="12" viewBox="0 0 7 12" fill="none"><path d="M7 0L0 6L7 12Z" fill="#323846" /></svg>
        {box}
      </div>
    );
  }
  if (arrow === 'right') {
    return (
      <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, ...style }}>
        {box}
        <svg width="7" height="12" viewBox="0 0 7 12" fill="none"><path d="M0 0L7 6L0 12Z" fill="#323846" /></svg>
      </div>
    );
  }
  if (arrow === 'top') {
    return (
      <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, ...style }}>
        <svg width="12" height="7" viewBox="0 0 12 7" fill="none"><path d="M0 7L6 0L12 7Z" fill={col} /></svg>
        {box}
      </div>
    );
  }
  return (
    <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, ...style }}>
      {box}
      <svg width="12" height="7" viewBox="0 0 12 7" fill="none"><path d="M0 0L6 7L12 0Z" fill="#323846" /></svg>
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

function DataTableFrame({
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

function ChartCard({
  title = 'Intraday Net Profit Curve',
  subtitle = 'Combined across Dhan, Zerodha & Fyers · Exact IST timestamps',
  emphasis = 'default',
  accent = 'profit',
  summaryMetric = '+₹1,24,850.50',
  summaryDelta = 'Peak +₹1,39,400 · Max Dip -₹14,200',
  legendA = 'Live Net P&L',
  legendB = 'Zero Line',
  takeawayText = 'Smooth upward trend held after 11:00 IST with tight drawdowns inside your daily cap.',
  children = [
    <svg key="chart" width="520" height="128" viewBox="0 0 520 128" fill="none" style={{ width: '100%', height: 128, flexShrink: 0 }}>
      <defs>
        <linearGradient id="tfChartFill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#10B981" stopOpacity="0.28" />
          <stop offset="100%" stopColor="#10B981" stopOpacity="0.01" />
        </linearGradient>
      </defs>
      <line x1="0" y1="24" x2="520" y2="24" stroke="#1C2029" strokeDasharray="3 3" />
      <line x1="0" y1="64" x2="520" y2="64" stroke="#1C2029" strokeDasharray="3 3" />
      <line x1="0" y1="104" x2="520" y2="104" stroke="#323846" />
      <path d="M0 98L68 88L142 94L214 66L286 58L356 42L432 34L520 20L520 104L0 104Z" fill="url(#tfChartFill)" />
      <path d="M0 98L68 88L142 94L214 66L286 58L356 42L432 34L520 20" stroke="#10B981" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
      <line x1="356" y1="12" x2="356" y2="104" stroke="#3B82F6" strokeWidth="1" strokeDasharray="3 3" />
      <circle cx="356" cy="42" r="4.5" fill="#10B981" stroke="#F3F5F8" strokeWidth="1.5" />
    </svg>,
  ], style,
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
    <div
      layer-name={`Chart card · ${title}`}
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        borderRadius: 8,
        backgroundColor: isHero ? 'var(--color-bg-surface-raised)' : 'var(--color-bg-surface)',
        border: `1px solid ${isHero ? 'var(--color-border-strong)' : 'var(--color-border-subtle)'}`,
        overflow: 'hidden', ...style,
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'flex-start',
          justifyContent: 'space-between',
          gap: 12,
          padding: '14px 18px 10px',
          backgroundImage: isHero ? 'linear-gradient(180deg, rgba(16,185,129,0.08) 0%, rgba(18,20,24,0) 100%)' : 'none',
        }}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 14, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '18px' }}>
            {title}
          </span>
          {subtitle && (
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>
              {subtitle}
            </span>
          )}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end', gap: 2, flexShrink: 0 }}>
          {summaryMetric && (
            <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 16, fontWeight: 700, color: col, lineHeight: '20px' }}>
              {summaryMetric}
            </span>
          )}
          {summaryDelta && (
            <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', lineHeight: '14px' }}>
              {summaryDelta}
            </span>
          )}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', padding: '0 18px 12px', gap: 8 }}>
        {children}
        {(legendA || legendB) && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
            {legendA && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                <div style={{ width: 8, height: 3, borderRadius: 9999, backgroundColor: col }} />
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-secondary)' }}>{legendA}</span>
              </div>
            )}
            {legendB && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                <div style={{ width: 8, height: 2, borderRadius: 9999, backgroundColor: 'var(--color-border-strong)' }} />
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>{legendB}</span>
              </div>
            )}
          </div>
        )}
      </div>
      {takeawayText && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '9px 18px', backgroundColor: 'var(--color-bg-chrome)', borderTop: '1px solid var(--color-border-row)' }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: 'var(--color-info-text)', whiteSpace: 'nowrap' }}>
            Takeaway:
          </span>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>
            {takeawayText}
          </span>
        </div>
      )}
    </div>
  );
}

function SectionCard({
  emphasis = 'default',
  title = 'Active Broker Accounts',
  subtitle = 'Top-20 ranked intraday MIS ideas per broker · Live capital fetched 08:45 IST',
  badgeLabel = '3 / 3 CONNECTED',
  badgeVariant = 'ok',
  headerEnd,
  children = [
    <div key="sample" style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: '12px 14px', borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-subtle)' }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, color: 'var(--color-text-body)', lineHeight: '18px' }}>
        Drop tables, charts, broker rows, or controls inside this standardized surface card.
      </span>
    </div>,
  ],
  footer, style,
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
            <span
              style={{
                fontFamily: 'Inter',
                fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
                fontSize: isHero ? 16 : 15,
                fontWeight: 700,
                lineHeight: '20px',
                color: isMuted ? 'var(--color-text-secondary)' : 'var(--color-text-primary)',
              }}
            >
              {title}
            </span>
            {badgeLabel && <StatusBadge variant={badgeVariant} label={badgeLabel} compact={true} />}
          </div>
          {subtitle && (
            <span
              style={{
                fontFamily: 'Inter',
                fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
                fontSize: 12,
                fontWeight: 400,
                lineHeight: '16px',
                color: 'var(--color-text-secondary)',
              }}
            >
              {subtitle}
            </span>
          )}
        </div>
        {headerEnd}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12, width: '100%' }}>
        {children}
      </div>
      {footer && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', paddingTop: 10, borderTop: '1px solid var(--color-border-row)', width: '100%' }}>
          {footer}
        </div>
      )}
    </div>
  );
}

function ModalShell({
  variant = 'default',
  title = 'Approve Strategy for Live Money',
  subtitle = 'Confirm with your 6-digit phone code before anything goes live',
  badgeText = 'CODE REQUIRED',
  width = 480,
  scrollable = false,
  children = [
    <div key="body" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 13, color: 'var(--color-text-secondary)', lineHeight: '20px' }}>
        Check every safety rule, live broker funds, and worst-case drawdown before starting real-money trading.
      </span>
    </div>,
  ],
  footer = (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'flex-end', gap: 8, width: '100%' }}>
      <div style={{ padding: '8px 14px', borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-strong)' }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-secondary)' }}>Cancel</span>
      </div>
      <div style={{ padding: '8px 14px', borderRadius: 6, backgroundColor: 'var(--color-paper)', border: '1px solid var(--color-paper-bright)' }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: '#FFFFFF' }}>Confirm</span>
      </div>
    </div>
  ), style,
}: {
  variant?: 'default' | 'danger' | 'totp' | 'drawer' | 'info' | 'warn';
  title?: string;
  subtitle?: string;
  badgeText?: string;
  /**
   * Modal width
   * @min 300
   * @max 680
   * @unit px
   */
  width?: number;
  scrollable?: boolean;
  children?: JSX.Element[];
  footer?: JSX.Element;
} & { style?: React.CSSProperties }) {
  const borderCol = variant === 'danger' ? 'var(--color-live)' : (variant === 'totp' || variant === 'info') ? 'var(--color-paper-bright)' : variant === 'warn' ? 'var(--color-warn)' : 'var(--color-border-strong)';
  const badgeBg = variant === 'danger' ? 'var(--color-live-tint)' : (variant === 'totp' || variant === 'info') ? 'var(--color-info-tint)' : variant === 'warn' ? 'var(--color-warn-tint)' : 'var(--color-bg-elevated)';
  const badgeFg = variant === 'danger' ? 'var(--color-live-text)' : (variant === 'totp' || variant === 'info') ? 'var(--color-info-text)' : variant === 'warn' ? 'var(--color-warn-text)' : 'var(--color-text-secondary)';
  const headerBg = variant === 'danger' ? 'var(--color-live-tint)' : variant === 'warn' ? 'var(--color-warn-tint)' : variant === 'info' ? 'var(--color-info-tint)' : 'var(--color-bg-surface-raised)';
  return (
    <div
      layer-name="Modal shell"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width,
        backgroundColor: 'var(--color-bg-surface)',
        border: `1px solid ${borderCol}`,
        borderRadius: variant === 'drawer' ? '12px 0 0 12px' : 12,
        overflow: 'hidden',
        flexShrink: 0, ...style,
      }}
    >
      <div
        layer-name="Modal header"
        style={{
          display: 'flex',
          alignItems: 'flex-start',
          justifyContent: 'space-between',
          gap: 12,
          padding: '16px 18px',
          backgroundColor: headerBg,
          borderBottom: '1px solid var(--color-border-subtle)',
        }}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, minWidth: 0 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 15, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '20px' }}>{title}</span>
            {badgeText && (
              <div style={{ padding: '2px 8px', borderRadius: 4, backgroundColor: badgeBg, border: `1px solid ${borderCol}` }}>
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, letterSpacing: '0.06em', color: badgeFg }}>{badgeText}</span>
              </div>
            )}
          </div>
          {subtitle && (
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, color: 'var(--color-text-secondary)', lineHeight: '16px' }}>{subtitle}</span>
          )}
        </div>
        <div style={{ width: 26, height: 26, borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0 }}>
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none">
            <path d="M2 2L8 8M8 2L2 8" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', width: '100%' }}>
        <div layer-name="Modal body" style={{ display: 'flex', flexDirection: 'column', gap: 12, padding: '16px 18px', flex: 1, minWidth: 0 }}>
          {children}
        </div>
        {scrollable && (
          <div
            layer-name="Modal scrollbar"
            style={{
              display: 'flex',
              flexDirection: 'column',
              width: 8,
              padding: '8px 2px',
              backgroundColor: 'var(--color-scrollbar-track)',
              borderLeft: '1px solid var(--color-border-row)',
              flexShrink: 0,
            }}
          >
            <div style={{ width: 4, height: 56, borderRadius: 9999, backgroundColor: 'var(--color-scrollbar-thumb)' }} />
          </div>
        )}
      </div>
      <div
        layer-name="Modal footer"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'flex-end',
          padding: '12px 18px',
          backgroundColor: 'var(--color-bg-chrome)',
          borderTop: '1px solid var(--color-border-subtle)',
        }}
      >
        {footer}
      </div>
    </div>
  );
}

function MobileBottomNav({
  activeTab = 'live',
  actionCount = 3,
  alertCount = 2, style,
}: {
  activeTab?: 'live' | 'actions' | 'alerts' | 'more';
  actionCount?: number;
  alertCount?: number;
} & { style?: React.CSSProperties }) {
  const tabs = [
    { id: 'live', label: 'Home', badge: 0 },
    { id: 'actions', label: 'Approvals', badge: actionCount },
    { id: 'alerts', label: 'Alerts', badge: alertCount },
    { id: 'more', label: 'More', badge: 0 },
  ];
  return (
    <div
      layer-name="Mobile bottom nav"
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-around',
        height: 64,
        padding: '0 8px 10px',
        backgroundColor: 'var(--color-bg-chrome)',
        borderTop: '1px solid var(--color-border-subtle)',
        width: '100%', ...style,
      }}
    >
      {tabs.map((t) => {
        const active = t.id === activeTab;
        const fg = active ? '#60A5FA' : 'var(--color-text-muted)';
        return (
          <div key={t.id} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'space-between', minWidth: 68, height: 52, paddingBottom: 2 }}>
            <div style={{ width: 28, height: 3, borderRadius: 9999, backgroundColor: active ? '#3B82F6' : 'transparent' }} />
            <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 3 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                <svg width="18" height="18" viewBox="0 0 18 18" fill="none">
                  {t.id === 'live' && <path d="M2 11H5.5L7.5 4.5L10.5 13.5L12.5 9H16" stroke={fg} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />}
                  {t.id === 'actions' && <path d="M3.5 9.5L7 13L14.5 5" stroke={fg} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />}
                  {t.id === 'alerts' && <path d="M9 2.5C6.3 2.5 4.5 4.5 4.5 7.2V10.8L3 13H15L13.5 10.8V7.2C13.5 4.5 11.7 2.5 9 2.5Z" stroke={fg} strokeWidth="1.5" strokeLinejoin="round" />}
                  {t.id === 'more' && <path d="M3 5H15M3 9H15M3 13H15" stroke={fg} strokeWidth="1.6" strokeLinecap="round" />}
                </svg>
                {t.badge > 0 && (
                  <div style={{ padding: '1px 5px', borderRadius: 9999, backgroundColor: t.id === 'alerts' ? '#D97706' : 'var(--color-live)' }}>
                    <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 700, color: '#FFFFFF' }}>{t.badge}</span>
                  </div>
                )}
              </div>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: active ? 600 : 500, color: fg, lineHeight: '14px' }}>
                {t.label}
              </span>
            </div>
          </div>
        );
      })}
    </div>
  );
}

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <div className="flex flex-col w-full pt-7 pb-[40px] gap-[22px] px-8 bg-bg-canvas">
        <div className="flex items-start justify-between pb-[18px] gap-4 border-b border-b-solid border-b-border-subtle">
          <div className="flex flex-col gap-2">
            <div className="flex items-center gap-[10px]">
              <StatusBadge variant="ok" label="00.2 · COMPONENT LIBRARY" compact={true} />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-sm/tight">
                Live Token-Bound Shared Parts · Reused Across All 13 Views &amp; 64 Screens
              </span>
            </div>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
              Reusable Common Component Library (20 Parts)
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-base/normal">
              Every button, input, dropdown, calendar picker, tooltip, table scrollbar, chart card, modal, sidebar, and safety header shares one unified system.
            </span>
          </div>
          <StatusBadge variant="info" label="20 SHARED COMPONENTS" compact={true} />
        </div>
        <div className="flex flex-col gap-[10px]">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
            1. Top Safety Header — 3-Zone Architecture (All 6 Modes incl. Partial Sync)
          </span>
          <SafetyHeader mode="live" device="desktop" />
          <SafetyHeader mode="paper" device="desktop" mtmText="+₹42,320.00" cashRatioPct="100.0%" />
          <SafetyHeader mode="partial" device="desktop" mtmText="+₹84,120.00" cashRatioPct="58.1%" unackedAlerts={1} />
          <SafetyHeader mode="stale" device="desktop" staleAgeSec="3.4s" />
          <SafetyHeader mode="killed" device="desktop" mtmText="-₹18,400.00" cashRatioPct="47.8%" cashBreach={true} />
          <SafetyHeader mode="fallback_raw" device="desktop" />
        </div>
        <div className="flex gap-4">
          <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-[10px]">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
              2. Status Badges (All 12 Variants incl. Partial) &amp; Broker Strip
            </span>
            <div className="flex flex-wrap p-[14px] rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
              <StatusBadge variant="live" label="LIVE REAL MONEY" />
              <StatusBadge variant="paper" label="PAPER PRACTICE" />
              <StatusBadge variant="killed" label="TRADING HALTED" />
              <StatusBadge variant="ok" label="SEBI RULES OK" />
              <StatusBadge variant="partial" label="PARTIAL 2/3 SYNC" />
              <StatusBadge variant="warn" label="WIDE SPREAD" />
              <StatusBadge variant="danger" label="LIMIT BREACHED" />
              <StatusBadge variant="info" label="AUTO-TUNED" />
              <StatusBadge variant="neutral" label="IDLE · FLAT" />
              <StatusBadge variant="stale" label="OUTDATED 3.4s" />
              <StatusBadge variant="pinned" label="PINNED" />
              <StatusBadge variant="pending_demotion" label="REVIEW NEEDED" />
            </div>
            <div className="flex flex-wrap items-center p-[14px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <BrokerHealthStrip showSegment={true} showLatency={true} />
              <BrokerHealthStrip fyersStatus="degraded" showSegment={true} showLatency={true} />
              <BrokerHealthStrip compact={true} />
              <BrokerHealthStrip compact={true} fyersStatus="offline" />
            </div>
          </div>
          <div className="flex flex-col grow-[1.05] basis-[0%] min-w-[0px] gap-[10px]">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
              3. Buttons — Variants, Sizes &amp; All 6 Interactive States
            </span>
            <div className="flex flex-col p-[14px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex flex-wrap gap-2">
                <AppButton variant="primary" label="Save Changes" icon="check" />
                <AppButton variant="secondary" label="Refresh" shortcut="R" icon="refresh" />
                <AppButton variant="subtle" label="Export CSV" icon="download" />
                <AppButton variant="success" label="Approve" icon="check" />
                <AppButton variant="danger" label="Emergency Stop" icon="stop" />
                <AppButton variant="ghost" label="Filter" icon="filter" />
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <AppButton variant="primary" size="sm" state="default" label="Default" />
                <AppButton variant="primary" size="sm" state="hover" label="Hover" />
                <AppButton variant="primary" size="sm" state="active" label="Active" />
                <AppButton variant="primary" size="sm" state="focus" label="Focus" />
                <AppButton variant="primary" size="sm" state="loading" label="Saving" />
                <AppButton variant="primary" size="sm" state="disabled" label="Locked" />
              </div>
            </div>
          </div>
        </div>
        <div className="flex flex-col gap-[10px]">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
            4. KPI Metric Tiles — Primary Hero Gradient vs Secondary, Partial, Outdated &amp; Colorblind
          </span>
          <div className="flex gap-3">
            <KpiMetricTile label={'TODAY\'S P&L (LIVE)'} value="+₹1,24,850.50" delta="+4.99%" subtext="Booked ₹82,400 · Open ₹42,450" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="CASH BUFFER (50:50)" value="54.2%" delta="PASS" subtext="₹9.4L cash · Floor 50.0%" tone="paper" importance="primary" infoHint={true} />
            <KpiMetricTile label="BROKER MARGIN" value="₹14,20,000" delta="62.4%" subtext="Free ₹8,55,000 · Synced 2/3" tone="warn" importance="secondary" partial={true} />
            <KpiMetricTile label="MAX DAY LOSS LEFT" value="-₹24,800" delta="19.8%" subtext="Daily cap -₹1,25,000" tone="loss" importance="secondary" />
            <KpiMetricTile label="OUTDATED FEED" value="+₹1,24,850" subtext="Paused — waiting for quote" tone="profit" importance="secondary" stale={true} />
          </div>
        </div>
        <div className="flex items-start gap-4">
          <div className="flex shrink-0 gap-[14px]">
            <SidebarNav activeRoute="journal" hoveredRoute="strategy-lab" collapsed={false} />
            <SidebarNav activeRoute="journal" hoveredRoute="data-analytics" collapsed={true} />
          </div>
          <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-4">
            <div className="flex flex-col gap-[10px]">
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
                5. Input Boxes, 6-Digit Phone Code, Dropdowns, Date Range &amp; Segmented Controls
              </span>
              <div className="flex flex-wrap p-4 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
                <FormInput kind="search" label="Quick Search" placeholder="Search symbol, trade or alert…" suffix="⌘K" width={235} />
                <FormInput kind="rupee" state="focus" label="Max Daily Loss (Focus)" value="25,000" helperText="Lowering needs zero phone code" width={220} />
                <FormInput kind="rupee" state="error" label="Single Trade Risk (Error)" value="90,000" errorText="Exceeds ₹50,000 safety limit" width={220} />
                <FormInput kind="text" state="disabled" label="Active Broker Lock" value="NIFTY (Top-20 MIS)" width={200} />
                <FormInput kind="phone_code" label="6-Digit Phone Code (Authenticator App)" value="4829" width={285} />
                <SegmentedControl items={['Daily', 'Weekly', 'Monthly', 'Yearly']} activeIndex={2} hoveredIndex={1} />
              </div>
              <div className="flex items-start p-4 rounded-md gap-4 bg-bg-surface border border-solid border-border-subtle">
                <SelectDropdown state="open" showSearch={true} showScrollbar={true} width={272} />
                <DateRangePicker activePreset="30d" open={true} showHolidayDots={true} />
                <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-3">
                  <TooltipPopover title="NIFTY 24500 CE · Hover Point" arrow="bottom" metricLabel="Net Profit" metricValue="+₹22,520" secondaryLabel="Slippage" secondaryValue="1.4 bps" description="Spread ₹1.00 · Tight fill in 180ms." />
                  <InfoCallout tone="explain" title="What this means" message="All dropdowns, calendars, and tooltips share #181B22 elevated surfaces, #323846 borders, and 6px dark scrollbars." />
                </div>
              </div>
            </div>
            <div className="flex gap-[14px]">
              <div className="flex grow basis-[0%] min-w-[0px]">
                <DataTableFrame title="Scrollable Data Table Frame" subtitle={'Sticky header + vertical & horizontal dark scrollbars'} rowCountLabel="Showing 3 of 142" partialNotice="2/3 SYNC" showVerticalScrollbar={true} showHorizontalScrollbar={true} scrollbarThumbHover={true} />
              </div>
              <div className="flex grow basis-[0%] min-w-[0px]">
                <ChartCard title="Standardized Chart Card" subtitle="Smooth vertical area fade + crosshair hover" emphasis="hero" summaryMetric="+₹1,24,850" summaryDelta="Peak +₹1.39L" />
              </div>
            </div>
          </div>
        </div>
        <div className="flex items-start gap-4">
          <div className="flex grow basis-[0%] min-w-[0px]">
            <SectionCard emphasis="hero" title="Hero Section Card" subtitle="Top cobalt sheen + crisp structural border for main operator decisions" badgeLabel="PRIMARY FOCUS" badgeVariant="info">
              {[<InfoCallout key="aKNE" tone="success" title="Clear Hierarchy" message="Use Hero emphasis once or twice per page; use Default for supporting panels and Muted for footnotes." />]}
            </SectionCard>
          </div>
          <ModalShell variant="totp" title="Scrollable Dialog Frame" subtitle="12px radius + optional dark scrollbar" badgeText="CODE REQUIRED" width={420} scrollable={true} />
          <div className="flex flex-col w-[390px] shrink-0 rounded-lg overflow-clip min-w-[0px] border border-solid [border-color:var(--color-border-strong)]">
            <MobileBottomNav activeTab="live" actionCount={3} alertCount={2} />
          </div>
        </div>
        <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-muted">
            TrueFill Design System · 00.2 · 20 Shared Common Components
          </span>
          <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs inline-block leading-[14px] text-text-muted">
            100% Token-Bound · Zero Hardcoded Drift
          </span>
        </div>
      </div>
    </div>
  );
}
