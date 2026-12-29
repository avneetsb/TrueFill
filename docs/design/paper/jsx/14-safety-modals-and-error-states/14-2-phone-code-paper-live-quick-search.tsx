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

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex items-center justify-between w-full pt-5 pb-[14px] px-7 [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
        <div className="flex flex-col gap-1">
          <div className="flex items-center gap-[10px]">
            <span className="font-['Inter',system-ui] text-[20px] font-bold tracking-tight inline-block [line-height:24px] text-text-primary">
              14.2 · 6-Digit Phone Code, Paper to Live &amp; Quick Search
            </span>
            <StatusBadge variant="info" label="OFFLINE AUTHENTICATOR APP" compact={true} />
            <StatusBadge variant="ok" label="NOT SMS OTP" compact={true} />
          </div>
          <span className="font-['Inter',system-ui] text-base leading-[19px] inline-block text-text-secondary">
            Every high-risk action uses a rolling 30-second code generated offline inside your phone's Authenticator App — works even with zero mobile signal.
          </span>
        </div>
        <div className="flex items-center py-2 px-3 rounded-md gap-2 bg-[#1D4ED824] border border-solid border-[#3B82F666]">
          <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '16px', height: '16px', flexShrink: 0 }}>
            <rect x="4" y="1.5" width="8" height="13" rx="1.8" fill="none" stroke="#93C5FD" strokeWidth="1.4" />
            <path d="M6.5 12H9.5" fill="none" stroke="#93C5FD" strokeWidth="1.4" strokeLinecap="round" />
            <circle cx="8" cy="6.8" r="1.8" fill="none" stroke="#93C5FD" strokeWidth="1.3" />
          </svg>
          <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#BFDBFE]">
            Offline 30s rolling code · Never sent by SMS
          </span>
        </div>
      </div>
      <div className="flex flex-col w-full pt-5 gap-4 px-7">
        <div className="flex items-center justify-between py-3 px-4 rounded-md gap-4 bg-[#1D4ED81F] border border-solid border-[#3B82F661]">
          <div className="flex items-center gap-3">
            <div className="flex items-center justify-center shrink-0 rounded-md bg-[#3B82F633] border border-solid [border-color:#3B82F6] size-[34px]">
              <svg width="18" height="18" viewBox="0 0 18 18" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '18px', height: '18px', flexShrink: 0 }}>
                <rect x="4.5" y="1.5" width="9" height="15" rx="2" fill="none" stroke="#93C5FD" strokeWidth="1.5" />
                <path d="M7.5 13.5H10.5" fill="none" stroke="#93C5FD" strokeWidth="1.5" strokeLinecap="round" />
                <path d="M7 6.5L8.6 8.1L11.5 5.2" fill="none" stroke="#6EE7B7" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
              </svg>
            </div>
            <div className="flex flex-col gap-[2px]">
              <span className="font-['Inter',system-ui] font-bold inline-block text-[#BFDBFE] text-base/tight">
                What is the 6-Digit Phone Code? (Offline Authenticator App — NOT SMS OTP)
              </span>
              <span className="font-['Inter',system-ui] text-sm leading-[17px] inline-block text-[#CBD5E1]">
                It refreshes every 30 seconds inside Google Authenticator, Apple Passwords, or 1Password right on your phone. Works in airplane mode — never delayed by telecom networks or exposed to SIM swaps.
              </span>
            </div>
          </div>
          <StatusBadge variant="info" label="30s ROLLING CODE" compact={true} />
        </div>
        <div className="flex w-full gap-4">
          <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-3 bg-bg-surface border border-solid [border-color:#3B82F6]">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                State 1 · Ready to Enter
              </span>
              <StatusBadge variant="ok" label="READY" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
              Open your Authenticator App and type the current 6 digits for TrueFill.
            </span>
            <div className="flex items-center justify-center py-[6px] gap-[7px]">
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                  4
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                  8
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                  2
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                  9
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 [background-color:var(--color-bg-chrome)] border-2 border-solid [border-color:#3B82F6]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                  ·
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                  ·
                </span>
              </div>
            </div>
            <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center gap-[6px]">
                <svg width="18" height="18" viewBox="0 0 18 18" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '18px', height: '18px', flexShrink: 0 }}>
                  <circle cx="9" cy="9" r="7" fill="none" stroke="#232730" strokeWidth="2.5" />
                  <path d="M9 2 A7 7 0 1 1 2.4 11.5" fill="none" stroke="#10B981" strokeWidth="2.5" strokeLinecap="round" />
                </svg>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                  21s left before refresh
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                Auto-closes in 52s
              </span>
            </div>
            <div className="flex items-center justify-center opacity-65 p-[9px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                Verify &amp; Continue (Enter 2 more)
              </span>
            </div>
          </div>
          <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-loss">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                State 2 · Wrong Code
              </span>
              <StatusBadge variant="danger" label="30s COOLDOWN" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] inline-block [color:#FDA4AF] text-sm/tight">
              That code didn't match. Wait 30 seconds before trying again (attempt 2 of 5).
            </span>
            <div className="flex items-center justify-center py-[6px] gap-[7px]">
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-[#F43F5E1F] border border-solid border-loss">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#FDA4AF]">
                  1
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-[#F43F5E1F] border border-solid border-loss">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#FDA4AF]">
                  0
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-[#F43F5E1F] border border-solid border-loss">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#FDA4AF]">
                  4
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-[#F43F5E1F] border border-solid border-loss">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#FDA4AF]">
                  7
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-[#F43F5E1F] border border-solid border-loss">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#FDA4AF]">
                  2
                </span>
              </div>
              <div className="flex items-center justify-center w-[44px] h-[50px] rounded-md shrink-0 bg-[#F43F5E1F] border border-solid border-loss">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#FDA4AF]">
                  8
                </span>
              </div>
            </div>
            <div className="flex items-center justify-between py-2 px-[10px] rounded-sm bg-[#F43F5E1A] border border-solid border-[#F43F5E59]">
              <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                Retry locked for 24s
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                Tip: Check phone clock sync
              </span>
            </div>
            <div className="flex items-center justify-center p-[9px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-text-muted text-sm/tight">
                Wait 24s to Retry
              </span>
            </div>
          </div>
          <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-[#D97706]">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                State 3 · Auto-Closed
              </span>
              <StatusBadge variant="warn" label="60s TIMEOUT" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] inline-block text-[#FDE68A] text-sm/tight">
              No code was entered within 60 seconds, so this prompt closed automatically. Nothing was changed.
            </span>
            <div className="flex flex-col items-center justify-center h-[62px] rounded-md gap-[6px] shrink-0 [background-color:var(--color-bg-chrome)] border border-dashed border-[#D97706]">
              <svg width="20" height="20" viewBox="0 0 20 20" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '20px', height: '20px', flexShrink: 0 }}>
                <circle cx="10" cy="10" r="7.5" fill="none" stroke="#F59E0B" strokeWidth="1.5" />
                <path d="M10 6V10L12.8 11.8" fill="none" stroke="#F59E0B" strokeWidth="1.5" strokeLinecap="round" />
              </svg>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                Safe default: action cancelled
              </span>
            </div>
            <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Broker state unchanged
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                Zero risk taken
              </span>
            </div>
            <div className="flex items-center justify-center p-[9px] rounded-sm bg-bg-elevated border border-solid border-[#D97706]">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-warn-text text-sm/tight">
                Re-open &amp; Start Fresh
              </span>
            </div>
          </div>
        </div>
      </div>
      <div className="flex w-full pt-5 gap-5 px-7">
        <div className="flex flex-col w-[690px] shrink-0 gap-2">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] [color:#FDA4AF]">
            SWITCH PAPER TO LIVE — FINAL CONFIRMATION &amp; CASH-VS-LOSS CHECK
          </span>
          <ModalShell variant="danger" title="Switch NIFTY Breakout from Paper to Live Money?" subtitle={'Real money strategy promotes into Dhan · F&O Top-20 MIS queue. Double-check cash buffer and worst-case loss.'} badgeText="CODE REQUIRED" width={690} footer={<div className="flex items-center justify-between w-full">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                12-day paper track record · +₹28,400 · 62% win rate
              </span>
              <div className="flex items-center gap-[10px]">
                <div className="py-2 px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                    Keep in Paper
                  </span>
                </div>
                <div className="py-2 px-4 rounded-sm bg-live border border-solid border-[#FB7185]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-white text-sm/tight">
                    Verify Code &amp; Go Live
                  </span>
                </div>
              </div>
            </div>}>
            <div key="aFWT" className="flex flex-col p-[14px] rounded-md gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  Proportional Cash vs Worst-Case Loss (Dhan · F&amp;O)
                </span>
                <StatusBadge variant="ok" label="WELL WITHIN SAFE CAP" compact={true} />
              </div>
              <svg width="626" height="106" viewBox="0 0 626 106" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '106px', flexShrink: 0 }}>
                <text x="0" y="14" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"Available Free Cash (₹9,10,000)"}</text>
                <text x="626" y="14" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="end" fill="#6EE7B7">{"100%"}</text>
                <rect x="0" y="21" width="626" height="18" rx="5" fill="#181B22" stroke="#232730" />
                <rect x="1" y="22" width="624" height="16" rx="4" fill="#10B981" style={{ opacity: '0.85' }} />
                <text x="0" y="55" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"Required Margin for 2 Lots (₹2,45,000)"}</text>
                <text x="626" y="55" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="end" fill="#93C5FD">{"26.9%"}</text>
                <rect x="0" y="62" width="626" height="14" rx="4" fill="#181B22" stroke="#232730" />
                <rect x="1" y="63" width="168" height="12" rx="3" fill="#3B82F6" />
                <text x="0" y="92" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"Worst-Case Daily Loss Stop (₹18,000 cap)"}</text>
                <text x="626" y="92" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="end" fill="#FDA4AF">{"1.98% of cash"}</text>
                <rect x="0" y="97" width="626" height="8" rx="4" fill="#181B22" stroke="#232730" />
                <rect x="1" y="98" width="14" height="6" rx="3" fill="#F43F5E" />
              </svg>
              <div className="flex justify-between pt-1">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Cash Buffer After Entry: <span className="text-profit-text font-bold">73.1% free</span> (rule: min 50%)
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Auto-stop triggers at <span className="[color:#FDA4AF] font-bold">-₹18,000</span>
                </span>
              </div>
            </div>
            <div key="aFXD" className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Enter 6-Digit Phone Code (Authenticator App)
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Offline 30s app code · Not SMS OTP
                </span>
              </div>
              <div className="flex gap-[6px]">
                <div className="flex items-center justify-center w-8 h-9 rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    7
                  </span>
                </div>
                <div className="flex items-center justify-center w-8 h-9 rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    3
                  </span>
                </div>
                <div className="flex items-center justify-center w-8 h-9 rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    5
                  </span>
                </div>
                <div className="flex items-center justify-center w-8 h-9 rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    1
                  </span>
                </div>
                <div className="flex items-center justify-center w-8 h-9 rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    9
                  </span>
                </div>
                <div className="flex items-center justify-center w-8 h-9 rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    2
                  </span>
                </div>
              </div>
            </div>
          </ModalShell>
        </div>
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-2">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-info-text">
            ⌘K QUICK SEARCH — PLAIN-ENGLISH ACTIONS &amp; SHORTCUTS
          </span>
          <div className="flex flex-col grow basis-[0%] rounded-md overflow-clip min-h-[0px] bg-bg-surface border border-solid [border-color:#323846]">
            <div className="flex items-center justify-between py-[14px] px-4 gap-[10px] bg-bg-elevated border-b border-b-solid border-b-border-subtle">
              <div className="flex items-center gap-[10px]">
                <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '16px', height: '16px', flexShrink: 0 }}>
                  <circle cx="7" cy="7" r="5" fill="none" stroke="#93C5FD" strokeWidth="1.5" />
                  <path d="M11 11L14.5 14.5" fill="none" stroke="#93C5FD" strokeWidth="1.5" strokeLinecap="round" />
                </svg>
                <span className="font-['Inter',system-ui] text-[14px] inline-block leading-[18px] text-text-primary">
                  stop or switch broker…
                </span>
              </div>
              <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                  ESC
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] py-3 px-[14px] gap-[6px]">
              <span className="inline-block px-1">
                <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-[0.07em] inline-block leading-3 text-text-muted">
                  SAFETY &amp; IMMEDIATE ACTIONS
                </span>
              </span>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm bg-[#BE123C29] border border-solid border-[#BE123C73]">
                <div className="flex flex-col gap-px">
                  <span className="font-['Inter',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                    Emergency Stop — Halt All Trading Now
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    No phone code needed
                  </span>
                </div>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#CBD5E1]">
                    ⇧Esc
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <div className="flex flex-col gap-px">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-profit-text text-sm/tight">
                    Lower Today’s Daily Loss Limit
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Tighten limit (instant)
                  </span>
                </div>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#CBD5E1]">
                    R L
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <div className="flex flex-col gap-px">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-warn-text text-sm/tight">
                    Pause New Entries on Dhan · F&amp;O
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Keeps exits working
                  </span>
                </div>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#CBD5E1]">
                    P D
                  </span>
                </div>
              </div>
              <span className="inline-block pt-[6px] px-1">
                <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-[0.07em] inline-block leading-3 text-text-muted">
                  JUMP TO VIEW
                </span>
              </span>
              <div className="flex items-center justify-between py-2 px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                  Open Option Chain (NIFTY / BANKNIFTY)
                </span>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    2
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-2 px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                  Open Approvals &amp; Alerts (3 pending)
                </span>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    3
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-2 px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                  Open Tax &amp; ITR Summary
                </span>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    0
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-2 px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                  Open This Machine &amp; Backup (M5 Max · 128 GB)
                </span>
                <div className="py-[2px] px-[7px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    M
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between py-[9px] px-4 [background-color:var(--color-bg-chrome)] border-t border-t-solid border-t-border-subtle">
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                ↑↓ Navigate · ↵ Open · ⌘K Toggle
              </span>
              <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-info-text">
                Zero jargon search
              </span>
            </div>
          </div>
        </div>
      </div>
      <div className="flex flex-col w-full pt-[22px] pb-7 gap-[14px] px-7">
        <div className="flex items-center justify-between">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-profit-text">
            WHICH ACTIONS NEED YOUR 6-DIGIT PHONE CODE (AUTHENTICATOR APP)?
          </span>
          <StatusBadge variant="ok" label="STOPPING IS ALWAYS INSTANT" compact={true} />
        </div>
        <div className="flex flex-col w-full rounded-md overflow-clip min-h-[0px] bg-bg-surface border border-solid border-border-subtle">
          <div className="flex items-center py-[10px] px-4 bg-bg-surface-raised border-b border-b-solid border-b-border-subtle">
            <span className="font-['Inter',system-ui] text-xs font-bold w-[360px] inline-block shrink-0 leading-[14px] text-text-muted">
              ACTION
            </span>
            <span className="font-['Inter',system-ui] text-xs font-bold w-sidebar inline-block shrink-0 leading-[14px] text-text-muted">
              PHONE CODE NEEDED?
            </span>
            <span className="font-['Inter',system-ui] text-xs font-bold grow basis-[0%] inline-block leading-[14px] text-text-muted">
              WHY THIS RULE EXISTS
            </span>
            <span className="font-['Inter',system-ui] text-xs font-bold text-right w-[140px] inline-block shrink-0 leading-[14px] text-text-muted">
              SPEED
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-bg-surface border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Emergency Stop (Cancel all &amp; close)
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="ok" label="NO CODE" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Safety must never wait for a phone when markets move fast.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              Instant (&lt; 120ms)
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-[#14171D] border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Lower / tighten daily loss limit
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="ok" label="NO CODE" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Reducing your risk is always safer — zero friction allowed.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              Instant
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-bg-surface border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Pause new entries on one broker
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="ok" label="NO CODE" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Lets you cool down Zerodha, Dhan, or Fyers immediately.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              Instant
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-[#14171D] border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Reduce position size or exit early
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="ok" label="NO CODE" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Shrinking risk never waits for extra verification.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              Instant
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-bg-surface border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Unlock trading after Emergency Stop
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="info" label="CODE REQUIRED" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Prevents accidental restarts before checks and reason are logged.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              2-Step Checklist
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-[#14171D] border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Switch strategy Paper → Live Money
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="danger" label="CODE REQUIRED" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Confirms real broker funds and worst-case loss cap with you.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              Final Confirm
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-bg-surface border-b border-b-solid border-b-[#1C2028]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Raise daily loss limit or risk cap
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="warn" label="CODE REQUIRED" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Prevents hasty limit increases during a losing streak.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              Logged + Audit
            </span>
          </div>
          <div className="flex items-center py-[11px] px-4 bg-[#14171D]">
            <span className="font-['Inter',system-ui] font-semibold w-[360px] inline-block shrink-0 text-text-primary text-sm/tight">
              Approve new AI / Strategy live trade
            </span>
            <div className="flex w-sidebar shrink-0">
              <StatusBadge variant="info" label="CODE REQUIRED" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-text-secondary text-sm/tight">
              Keeps you as the final decision-maker on real money.
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[140px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
              60s Auto-Close
            </span>
          </div>
        </div>
        <div className="flex items-center justify-between py-[10px] px-4 rounded-md [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
          <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
            6-Digit Phone Code (Authenticator App) · Offline 30s rolling code · Never SMS OTP
          </span>
          <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
            M5 Max · 128 GB · Auto-Tuned · USB Vault OK
          </span>
        </div>
      </div>
    </div>
  );
}
