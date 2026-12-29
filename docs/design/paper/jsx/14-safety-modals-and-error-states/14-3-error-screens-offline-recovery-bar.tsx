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
      <SafetyHeader mode="fallback_raw" device="desktop" />
      <div className="flex items-center justify-between w-full py-[7px] px-7 bg-[#1C0D12] border-b border-b-solid border-b-[#4C1D2A]">
        <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
          Above: Simplified Recovery Safety Bar shown automatically if the main top bar ever crashes — Emergency Stop still works in one click with zero extra code.
        </span>
        <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#FCA5A5]">
          Always visible on every screen
        </span>
      </div>
      <div className="flex items-center justify-between w-full pt-5 pb-[14px] px-7 [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
        <div className="flex flex-col gap-1">
          <div className="flex items-center gap-[10px]">
            <span className="font-['Inter',system-ui] text-[20px] font-bold tracking-tight inline-block [line-height:24px] text-text-primary">
              14.3 · Error Screens, Offline Mode &amp; Recovery Bar
            </span>
            <StatusBadge variant="warn" label="SAFE DEGRADED VIEWS" compact={true} />
            <StatusBadge variant="ok" label="DATA NEVER SILENTLY LOST" compact={true} />
          </div>
          <span className="font-['Inter',system-ui] text-base leading-[19px] inline-block text-text-secondary">
            Plain-English fallbacks when a single chart breaks, a whole page fails to load, internet drops, or your login expires — brokers keep running safely with clear retry controls.
          </span>
        </div>
        <div className="flex items-center py-2 px-3 rounded-md gap-2 bg-bg-elevated border border-solid [border-color:#323846]">
          <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
            Local Auto-Save: Active
          </span>
          <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
            Last snapshot 14:20 IST
          </span>
        </div>
      </div>
      <div className="flex w-full pt-[14px] px-7">
        <ToastBanner tone="stale" title="LIVE DATA PAUSED — RECONNECTING (3.4s)" message={'Waiting for fresh quotes from Zerodha · Stocks, Dhan · F&O, and Fyers · Commodities. Old numbers stay dimmed so you never mistake outdated prices for live trades.'} actionLabel="Check Connections" />
      </div>
      <div className="flex w-full pt-5 gap-5 px-7">
        <div className="flex flex-col grow basis-[0%] gap-[10px]">
          <div className="flex items-center justify-between">
            <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] [color:#FDA4AF]">
              1 · ISOLATED WIDGET ERROR (REST OF PAGE STAYS LIVE)
            </span>
            <StatusBadge variant="danger" label="CONTAINED" compact={true} />
          </div>
          <div className="flex flex-col p-[14px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                Option Greek Heatmap — Paused
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                Other 11 widgets working
              </span>
            </div>
            <EmptyStateCard kind="error_widget" title="This chart couldn't draw right now" description="A formatting error stopped only this chart. Your orders, Emergency Stop, and all other cards keep working normally." code="ERROR ID · UI-CHART-04 · 14:21 IST" ctaLabel="Reload Just This Card" />
            <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Broker positions still updating live
              </span>
              <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                Copy Details for Notes
              </span>
            </div>
          </div>
        </div>
        <div className="flex flex-col grow basis-[0%] gap-[10px]">
          <div className="flex items-center justify-between">
            <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-[#FB7185]">
              2 · FULL PAGE COULD-NOT-LOAD SCREEN
            </span>
            <StatusBadge variant="killed" label="SAFETY BAR ON TOP" compact={true} />
          </div>
          <div className="flex flex-col p-[14px] rounded-md gap-[10px] bg-bg-surface border border-solid border-live">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                Screen: Strategy Discovery
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                Retry 1 of 3
              </span>
            </div>
            <EmptyStateCard kind="error_route" title="We couldn't open this page" description="Something unexpected happened while loading Strategy Discovery. Your trading engine and brokers are unaffected — switch back to Home or retry." code="SAVED SNAPSHOT AVAILABLE · 14:20 IST" ctaLabel="Go Back to Home" />
            <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Red Emergency Stop bar stayed pinned above
              </span>
              <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                Try Reloading Page
              </span>
            </div>
          </div>
        </div>
      </div>
      <div className="flex w-full pt-5 gap-5 px-7">
        <div className="flex flex-col grow basis-[0%] gap-[10px]">
          <div className="flex items-center justify-between">
            <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-[#FDE68A]">
              3 · NO INTERNET — SAVED READ-ONLY VIEW
            </span>
            <StatusBadge variant="stale" label="OFFLINE · READ-ONLY" compact={true} />
          </div>
          <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-3 bg-bg-surface border border-solid border-[#D97706]">
            <EmptyStateCard kind="offline" title="You're offline — showing your last saved view" description="Internet connection dropped at 14:21:44 IST. All prices and balances below are read-only from your last good sync. New orders are paused automatically until brokers reply." code="LAST SYNCED · 14:21:44 IST · USB VAULT OK" ctaLabel="Reconnect Now" />
            <div className="flex gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[11px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-warn-text text-sm/tight">
                  Saved 14:21 IST
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[11px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Dhan · F&amp;O
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-warn-text text-sm/tight">
                  Saved 14:21 IST
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[11px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Fyers · Commodities
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-warn-text text-sm/tight">
                  Saved 14:21 IST
                </span>
              </div>
            </div>
          </div>
        </div>
        <div className="flex flex-col w-[580px] shrink-0 gap-[10px]">
          <div className="flex items-center justify-between">
            <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-info-text">
              4 · SESSION EXPIRED — QUICK SIGN-IN MODAL
            </span>
            <StatusBadge variant="info" label="LOCAL ACCESS LOCK" compact={true} />
          </div>
          <ModalShell variant="totp" title="Your session timed out" subtitle="For your safety, we lock editing after 15 minutes away. Your running brokers were not stopped." badgeText="SIGN IN AGAIN" width={580} footer={<div className="flex items-center justify-between w-full">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                Emergency Stop still works behind this window
              </span>
              <div className="py-2 px-4 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-bold inline-block text-white text-sm/tight">
                  Unlock Console
                </span>
              </div>
            </div>}>
            <div key="aFYN" className="flex flex-col gap-2">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-[#CBD5E1] text-sm/tight">
                Operator Passphrase
              </span>
              <div className="flex items-center justify-between py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-[14px] tracking-[0.18em] inline-block leading-[18px] text-text-secondary">
                  ••••••••••••
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Stored locally only
                </span>
              </div>
            </div>
            <div key="aFYS" className="flex flex-col gap-[6px]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-[#CBD5E1] text-sm/tight">
                  6-Digit Phone Code (Authenticator App)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  Offline 30s code
                </span>
              </div>
              <div className="flex gap-2">
                <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    2
                  </span>
                </div>
                <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    9
                  </span>
                </div>
                <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    4
                  </span>
                </div>
                <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    0
                  </span>
                </div>
                <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    6
                  </span>
                </div>
                <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    1
                  </span>
                </div>
              </div>
            </div>
            <div key="aFZ9" className="flex items-center justify-between py-[9px] px-3 rounded-sm bg-[#10B98114] border border-solid border-[#10B98147]">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#D1FAE5]">
                Open trades &amp; broker safety caps kept running normally.
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                3/3 OK
              </span>
            </div>
          </ModalShell>
        </div>
      </div>
      <div className="flex flex-col w-full pt-[22px] pb-7 gap-[14px] px-7">
        <div className="flex items-center justify-between">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-info-text">
            5 · AUTOMATIC CONNECTION-RETRY TIMELINE (CALM BACKOFF, NO SPAM)
          </span>
          <StatusBadge variant="ok" label="STAYS READ-ONLY UNTIL FRESH" compact={true} />
        </div>
        <div className="flex flex-col w-full py-[18px] px-5 rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
          <svg width="1344" height="72" viewBox="0 0 1344 72" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '72px', flexShrink: 0 }}>
            <line x1="80" y1="30" x2="1264" y2="30" stroke="#232730" strokeWidth="4" />
            <line x1="80" y1="30" x2="720" y2="30" stroke="#F59E0B" strokeWidth="4" />
            <line x1="720" y1="30" x2="1040" y2="30" stroke="#F43F5E" strokeWidth="4" strokeDasharray="8 6" />
            <line x1="1040" y1="30" x2="1264" y2="30" stroke="#3B82F6" strokeWidth="4" />
            <circle cx="80" cy="30" r="10" fill="#F43F5E" stroke="#FDA4AF" strokeWidth="2" />
            <text x="80" y="14" fontFamily="Inter" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"Signal Lost"}</text>
            <text x="80" y="56" fontFamily="JetBrains Mono" fontSize="11" textAnchor="middle" fill="#A0A8B8">{"0s"}</text>
            <circle cx="290" cy="30" r="10" fill="#F59E0B" stroke="#FDE68A" strokeWidth="2" />
            <text x="290" y="14" fontFamily="Inter" fontSize="11" fontWeight="600" textAnchor="middle" fill="#FCD34D">{"Retry #1"}</text>
            <text x="290" y="56" fontFamily="JetBrains Mono" fontSize="11" textAnchor="middle" fill="#A0A8B8">{"+1s"}</text>
            <circle cx="510" cy="30" r="10" fill="#F59E0B" stroke="#FDE68A" strokeWidth="2" />
            <text x="510" y="14" fontFamily="Inter" fontSize="11" fontWeight="600" textAnchor="middle" fill="#FCD34D">{"Retry #2"}</text>
            <text x="510" y="56" fontFamily="JetBrains Mono" fontSize="11" textAnchor="middle" fill="#A0A8B8">{"+3s"}</text>
            <circle cx="720" cy="30" r="11" fill="#D97706" stroke="#FDE68A" strokeWidth="2" />
            <text x="720" y="14" fontFamily="Inter" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDE68A">{"Dim Prices"}</text>
            <text x="720" y="56" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"+7s"}</text>
            <circle cx="1040" cy="30" r="10" fill="#BE123C" stroke="#FDA4AF" strokeWidth="2" />
            <text x="1040" y="14" fontFamily="Inter" fontSize="11" fontWeight="600" textAnchor="middle" fill="#FDA4AF">{"Pause New Orders"}</text>
            <text x="1040" y="56" fontFamily="JetBrains Mono" fontSize="11" textAnchor="middle" fill="#FDA4AF">{"+15s"}</text>
            <circle cx="1264" cy="30" r="12" fill="#1D4ED8" stroke="#93C5FD" strokeWidth="2" />
            <text x="1264" y="14" fontFamily="Inter" fontSize="11" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"Manual / Fresh"}</text>
            <text x="1264" y="56" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"Resume"}</text>
          </svg>
          <div className="flex gap-3">
            <div className="flex flex-col grow basis-[0%] py-[11px] px-3 rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] font-bold inline-block text-warn-text text-sm/tight">
                0s – 7s · Quiet Auto-Retry
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Yellow badge shows age in seconds. Small network blips heal automatically without alarming you.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] py-[11px] px-3 rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] font-bold inline-block [color:#FDA4AF] text-sm/tight">
                7s – 15s · Dimmed &amp; Safe
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Outdated profit numbers are dimmed &amp; crossed out. New orders pause automatically; exits stay active.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] py-[11px] px-3 rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                When Back Online · Verify
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Fetches fresh funds &amp; positions from all 3 brokers before un-dimming prices and showing green OK.
              </span>
            </div>
          </div>
          <div className="flex gap-[10px]">
            <div className="flex items-center justify-between grow basis-[0%] py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                  OK · 14ms · Last reply 2s ago
                </span>
              </div>
              <StatusBadge variant="ok" label="FRESH" compact={true} />
            </div>
            <div className="flex items-center justify-between grow basis-[0%] py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Dhan · F&amp;O
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                  Retrying #2 · 3.4s ago
                </span>
              </div>
              <StatusBadge variant="stale" label="PAUSED" compact={true} />
            </div>
            <div className="flex items-center justify-between grow basis-[0%] py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Fyers · Commodities
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                  OK · 22ms · Last reply 1s ago
                </span>
              </div>
              <StatusBadge variant="ok" label="FRESH" compact={true} />
            </div>
          </div>
        </div>
        <div className="flex items-center justify-between py-[10px] px-4 rounded-md [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
          <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
            SINGLE HOST · M5 Max · 128 GB · Auto-Tuned · ~15 GB/yr live · USB Vault OK
          </span>
          <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
            Emergency Stop bar stays usable even when screens crash or internet drops
          </span>
        </div>
      </div>
    </div>
  );
}
