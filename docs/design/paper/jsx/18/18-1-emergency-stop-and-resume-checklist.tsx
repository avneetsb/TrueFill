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
      <SafetyHeader mode="killed" device="desktop" mtmText="+₹41,220.00" deltaText="Delta 0" gammaText="Gamma 0.00" vegaText="Vega ₹0" marginPct="12.4%" cashRatioPct="87.6%" regimeLabel="Halted · Safe Lock" unackedAlerts={3} killBannerText={'TRADING HALTED — ALL NEW ORDERS BLOCKED & CLOSING REMAINING OPEN TRADES'} />
      <div className="flex items-center justify-between w-full pt-5 pb-[14px] px-7 [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
        <div className="flex flex-col gap-1">
          <div className="flex items-center gap-[10px]">
            <span className="font-['Inter',system-ui] text-[20px] font-bold tracking-tight inline-block [line-height:24px] text-text-primary">
              14.1 · Emergency Stop &amp; Resume Checklist
            </span>
            <StatusBadge variant="killed" label="ZERO PHONE CODE TO STOP" compact={true} />
            <StatusBadge variant="info" label="3 SEGMENT-LOCKED BROKERS" compact={true} />
          </div>
          <span className="font-['Inter',system-ui] text-base leading-[19px] inline-block text-text-secondary">
            One tap or ⇧Esc stops new orders right away, cancels waiting orders across Zerodha, Dhan, and Fyers, closes active trades, and unlocks only after a 2-step safety check.
          </span>
        </div>
        <div className="flex items-center py-2 px-[14px] rounded-md gap-[10px] bg-bg-elevated border border-solid [border-color:#323846]">
          <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '16px', height: '16px', flexShrink: 0 }}>
            <rect x="1.5" y="1.5" width="13" height="13" rx="3" fill="none" stroke="#10B981" strokeWidth="1.4" />
            <path d="M5 8.2L7.1 10.3L11.2 6" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          <div className="flex flex-col gap-px">
            <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
              M5 Max · 128 GB · Auto-Tuned
            </span>
            <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
              ~15 GB/yr live · USB Vault OK
            </span>
          </div>
        </div>
      </div>
      <div className="flex w-full pt-[14px] px-7">
        <ToastBanner tone="p0" title="SAFETY FIRST: STOPPING NEVER ASKS FOR A PHONE CODE" message="Pressing Emergency Stop or tightening a loss limit runs instantly with zero delay. Your 6-Digit Phone Code (Authenticator App) is only needed later when you unlock trading again." actionLabel="View Shortcut: ⇧Esc" />
      </div>
      <div className="flex w-full pt-5 gap-5 px-7">
        <div className="flex flex-col w-[620px] shrink-0 gap-2">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] [color:#FDA4AF]">
            STEP A · CONFIRMATION DIALOG (INSTANT — NO PHONE CODE)
          </span>
          <ModalShell variant="danger" title="Confirm Emergency Stop" subtitle="Stops all new orders right away, cancels waiting orders, and closes open trades" badgeText="NO CODE NEEDED" width={620} footer={<div className="flex items-center justify-between w-full gap-3">
              <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                Shortcut: Press ⇧Esc anytime · No waiting period
              </span>
              <div className="flex items-center gap-[10px]">
                <div className="py-[9px] px-[14px] rounded-sm shrink-0 bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-[#CBD5E1] text-sm/tight">
                    Keep Trading
                  </span>
                </div>
                <div className="flex items-center py-[9px] px-[14px] rounded-sm gap-[7px] shrink-0 bg-live border border-solid border-[#FB7185]">
                  <svg width="13" height="13" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '13px', height: '13px', flexShrink: 0 }}>
                    <path d="M8 2V7.5" fill="none" stroke="#FFFFFF" strokeWidth="1.9" strokeLinecap="round" />
                    <path d="M4.6 4.1C3.3 5 2.5 6.4 2.5 8C2.5 11 5 13.5 8 13.5C11 13.5 13.5 11 13.5 8C13.5 6.4 12.7 5 11.4 4.1" fill="none" stroke="#FFFFFF" strokeWidth="1.7" strokeLinecap="round" />
                  </svg>
                  <span className="font-['Inter',system-ui] font-bold tracking-[0.03em] inline-block whitespace-pre text-white text-sm/tight">
                    STOP ALL TRADING NOW
                  </span>
                </div>
              </div>
            </div>}>
            <div key="aFCJ" className="flex items-center py-[10px] px-3 rounded-sm gap-[10px] bg-[#BE123C24] border border-solid border-[#FB718559]">
              <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                <path d="M8 1.5L15 13.5H1L8 1.5Z" fill="none" stroke="#FB7185" strokeWidth="1.5" strokeLinejoin="round" />
                <path d="M8 6V9.2M8 11.2V11.5" fill="none" stroke="#FB7185" strokeWidth="1.6" strokeLinecap="round" />
              </svg>
              <span className="font-['Inter',system-ui] text-sm leading-[17px] inline-block text-[#FECDD3]">
                Zero phone code required. Your open positions will be sent market exit orders across all 3 segment-locked brokers immediately.
              </span>
            </div>
            <div key="aFCO" className="flex flex-col gap-2">
              <div className="flex items-center justify-between px-1">
                <span className="font-['Inter',system-ui] text-xs font-semibold tracking-[0.05em] inline-block leading-[14px] text-text-muted">
                  WHAT WILL BE CANCELLED &amp; CLOSED
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Est. completion: &lt; 3 seconds
                </span>
              </div>
              <div className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                    Zerodha · Stocks
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Active MIS · RELIANCE (40 shares)
                  </span>
                </div>
                <div className="flex items-center gap-[10px]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                    Cancel 2 orders
                  </span>
                  <StatusBadge variant="danger" label="CLOSE 1 TRADE" compact={true} />
                </div>
              </div>
              <div className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                    Dhan · F&amp;O
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Active MIS · NIFTY 24500 CE (2 lots)
                  </span>
                </div>
                <div className="flex items-center gap-[10px]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                    Cancel 3 orders
                  </span>
                  <StatusBadge variant="danger" label="CLOSE 1 TRADE" compact={true} />
                </div>
              </div>
              <div className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                    Fyers · Commodities
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Active MIS · CRUDEOILM (1 lot)
                  </span>
                </div>
                <div className="flex items-center gap-[10px]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                    Cancel 1 order
                  </span>
                  <StatusBadge variant="danger" label="CLOSE 1 TRADE" compact={true} />
                </div>
              </div>
            </div>
            <div key="aFDD" className="flex items-center justify-between py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  Total Orders to Cancel
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-warn-text">
                  6 waiting
                </span>
              </div>
              <div className="w-px h-7 shrink-0 bg-border-subtle" />
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  Open Trades to Close
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-[#FB7185]">
                  3 active
                </span>
              </div>
              <div className="w-px h-7 shrink-0 bg-border-subtle" />
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  Max Estimated Slippage
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                  ~₹1,850
                </span>
              </div>
            </div>
          </ModalShell>
        </div>
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-2">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-profit-text">
            STEP B · TRADING HALTED — LIVE 3-BROKER CLOSING PROGRESS
          </span>
          <div className="flex flex-col justify-between grow basis-[0%] py-[18px] px-5 rounded-md gap-[14px] bg-bg-surface border border-solid border-live">
            <div className="flex items-start justify-between gap-3">
              <div className="flex flex-col gap-1">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                    Trading Halted — Locked
                  </span>
                  <StatusBadge variant="killed" label="NEW ORDERS BLOCKED" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Halted at 14:22:08 IST · Triggered by Operator button press · Recorded in Trade Journal
                </span>
              </div>
              <div className="py-[6px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-warn-text">
                  Elapsed: 1.8s
                </span>
              </div>
            </div>
            <div className="flex flex-col p-[14px] rounded-md gap-3 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-text-secondary">
                LIVE CLOSING PROGRESS BY BROKER
              </span>
              <div className="flex flex-col gap-[5px]">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Zerodha · Stocks — 2/2 cancelled · RELIANCE closed
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#10B981]">
                    100% FLAT
                  </span>
                </div>
                <svg width="680" height="12" viewBox="0 0 680 12" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '12px', flexShrink: 0 }}>
                  <rect x="0" y="1" width="680" height="10" rx="5" fill="#181B22" stroke="#232730" />
                  <rect x="1" y="2" width="678" height="8" rx="4" fill="#10B981" />
                </svg>
              </div>
              <div className="flex flex-col gap-[5px]">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Dhan · F&amp;O — 3/3 cancelled · Exiting NIFTY 24500 CE
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#F59E0B]">
                    88% CLOSING
                  </span>
                </div>
                <svg width="680" height="12" viewBox="0 0 680 12" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '12px', flexShrink: 0 }}>
                  <rect x="0" y="1" width="680" height="10" rx="5" fill="#181B22" stroke="#232730" />
                  <rect x="1" y="2" width="596" height="8" rx="4" fill="#F59E0B" />
                </svg>
              </div>
              <div className="flex flex-col gap-[5px]">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Fyers · Commodities — 1/1 cancelled · CRUDEOILM closed
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#10B981]">
                    100% FLAT
                  </span>
                </div>
                <svg width="680" height="12" viewBox="0 0 680 12" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '12px', flexShrink: 0 }}>
                  <rect x="0" y="1" width="680" height="10" rx="5" fill="#181B22" stroke="#232730" />
                  <rect x="1" y="2" width="678" height="8" rx="4" fill="#10B981" />
                </svg>
              </div>
            </div>
            <div className="flex gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[3px] bg-bg-elevated border border-solid border-profit-border">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] inline-block leading-3 text-text-muted">
                  ORDERS CANCELLED
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-profit-text">
                  6 / 6
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Broker confirmed
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[3px] bg-bg-elevated border border-solid border-[#F59E0B59]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] inline-block leading-3 text-text-muted">
                  OPEN TRADES LEFT
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-warn-text">
                  1 closing
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  2 of 3 brokers flat
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[3px] bg-bg-elevated border border-solid border-[#BE123C73]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] inline-block leading-3 text-text-muted">
                  SAFETY LOCK
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-[#FB7185]">
                  LOCKED
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Survives app restart
                </span>
              </div>
            </div>
            <div className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-[#10B98114] border border-solid border-[#10B98147]">
              <span className="font-['Inter',system-ui] inline-block text-[#D1FAE5] text-sm/tight">
                Saved to permanent daily record · Ready for Trade Journal &amp; USB Vault backup.
              </span>
              <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                Download Receipt PDF
              </span>
            </div>
          </div>
        </div>
      </div>
      <div className="flex flex-col w-full pt-[22px] gap-[10px] px-7">
        <div className="flex items-center justify-between">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-info-text">
            STEP C · 2-STEP RESUME CHECKLIST (REQUIRED TO UNLOCK TRADING)
          </span>
          <StatusBadge variant="info" label="6-DIGIT PHONE CODE REQUIRED" compact={true} />
        </div>
        <div className="flex flex-col w-full rounded-md overflow-clip min-h-[0px] bg-bg-surface border border-solid [border-color:#3B82F6]">
          <div className="flex items-center justify-between py-[14px] px-5 bg-bg-surface-raised border-b border-b-solid border-b-border-subtle">
            <div className="flex items-center gap-3">
              <div className="flex items-center justify-center rounded-[calc(infinity*1px)] shrink-0 bg-paper size-[26px]">
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-white text-sm/tight">
                  1
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                Verify All 3 Brokers Are Fresh &amp; Safe
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-muted text-sm/tight">
                →
              </span>
              <div className="flex items-center justify-center rounded-[calc(infinity*1px)] shrink-0 bg-[#3B82F633] border border-solid [border-color:#3B82F6] size-[26px]">
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-info-text text-sm/tight">
                  2
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-[14px] font-semibold inline-block leading-[18px] text-[#CBD5E1]">
                Write Reason + Enter 6-Digit Phone Code (Authenticator App)
              </span>
            </div>
            <StatusBadge variant="ok" label="STEP 1: 6/6 PASSED" compact={true} />
          </div>
          <div className="flex w-full py-[18px] px-5 gap-5">
            <div className="flex flex-col grow basis-[0%] gap-2">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-profit-text">
                STEP 1 · AUTOMATIC SAFETY CHECKS (ALL 6 PASSED)
              </span>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm gap-[10px] bg-bg-elevated border border-solid border-[#10B98140]">
                <div className="flex items-center min-w-[0px] gap-[9px]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="7" fill="rgb(16 185 129 / 16%)" stroke="#10B981" strokeWidth="1.2" />
                    <path d="M5 8.1L7 10.1L11.2 5.9" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <div className="flex flex-col gap-px">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Zerodha · Stocks
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Replied 2s ago · 0 open orders · ₹8,40,000 free cash
                    </span>
                  </div>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold shrink-0 inline-block leading-3 text-profit-text">
                  PASS
                </span>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm gap-[10px] bg-bg-elevated border border-solid border-[#10B98140]">
                <div className="flex items-center min-w-[0px] gap-[9px]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="7" fill="rgb(16 185 129 / 16%)" stroke="#10B981" strokeWidth="1.2" />
                    <path d="M5 8.1L7 10.1L11.2 5.9" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <div className="flex flex-col gap-px">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Dhan · F&amp;O
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Replied 3s ago · 0 open orders · ₹9,10,000 free cash
                    </span>
                  </div>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold shrink-0 inline-block leading-3 text-profit-text">
                  PASS
                </span>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm gap-[10px] bg-bg-elevated border border-solid border-[#10B98140]">
                <div className="flex items-center min-w-[0px] gap-[9px]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="7" fill="rgb(16 185 129 / 16%)" stroke="#10B981" strokeWidth="1.2" />
                    <path d="M5 8.1L7 10.1L11.2 5.9" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <div className="flex flex-col gap-px">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Fyers · Commodities
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Replied 2s ago · 0 open orders · ₹6,25,000 free cash
                    </span>
                  </div>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold shrink-0 inline-block leading-3 text-profit-text">
                  PASS
                </span>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm gap-[10px] bg-bg-elevated border border-solid border-[#10B98140]">
                <div className="flex items-center min-w-[0px] gap-[9px]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="7" fill="rgb(16 185 129 / 16%)" stroke="#10B981" strokeWidth="1.2" />
                    <path d="M5 8.1L7 10.1L11.2 5.9" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <div className="flex flex-col gap-px">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Daily Loss Cap Room
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      ₹42,000 remaining inside today’s safety limit
                    </span>
                  </div>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold shrink-0 inline-block leading-3 text-profit-text">
                  PASS
                </span>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm gap-[10px] bg-bg-elevated border border-solid border-[#10B98140]">
                <div className="flex items-center min-w-[0px] gap-[9px]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="7" fill="rgb(16 185 129 / 16%)" stroke="#10B981" strokeWidth="1.2" />
                    <path d="M5 8.1L7 10.1L11.2 5.9" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <div className="flex flex-col gap-px">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Free Cash Buffer
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      54.2% free cash (above 50% required minimum)
                    </span>
                  </div>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold shrink-0 inline-block leading-3 text-profit-text">
                  PASS
                </span>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm gap-[10px] bg-bg-elevated border border-solid border-[#10B98140]">
                <div className="flex items-center min-w-[0px] gap-[9px]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="7" fill="rgb(16 185 129 / 16%)" stroke="#10B981" strokeWidth="1.2" />
                    <path d="M5 8.1L7 10.1L11.2 5.9" fill="none" stroke="#10B981" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <div className="flex flex-col gap-px">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Machine &amp; USB Vault
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      M5 Max · 128 GB · Auto-Tuned · USB Vault OK
                    </span>
                  </div>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold shrink-0 inline-block leading-3 text-profit-text">
                  PASS
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] gap-3">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-info-text">
                STEP 2 · REASON, START MODE &amp; 6-DIGIT PHONE CODE
              </span>
              <div className="flex flex-col gap-[5px]">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-[#CBD5E1] text-sm/tight">
                    Why are you resuming now?
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    114 / 200 chars · Saved to Journal
                  </span>
                </div>
                <div className="flex py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#E2E8F0]">
                    Confirmed sudden volatility spike has passed. NIFTY spreads are back to 0.8 pt. Resuming in Paper Practice first before considering live trades.
                  </span>
                </div>
              </div>
              <div className="flex gap-[10px]">
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-[#1D4ED829] [border-width:1.5px] border-solid [border-color:#3B82F6]">
                  <div className="flex items-center justify-between">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-[#BFDBFE] text-sm/tight">
                      Resume in Paper Practice
                    </span>
                    <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#3B82F6] size-[10px]" />
                  </div>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-info-text">
                    Recommended · No real money at risk
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid [border-color:#323846]">
                  <div className="flex items-center justify-between">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-[#CBD5E1] text-sm/tight">
                      Resume Live Real Money
                    </span>
                    <div className="rounded-[calc(infinity*1px)] shrink-0 [border-width:1.5px] border-solid border-text-muted size-[10px]" />
                  </div>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Real broker orders resume immediately
                  </span>
                </div>
              </div>
              <div className="flex flex-col p-3 rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    6-Digit Phone Code (Authenticator App)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                    21s left · Offline
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                      4
                    </span>
                  </div>
                  <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                      8
                    </span>
                  </div>
                  <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                      2
                    </span>
                  </div>
                  <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border-2 border-solid [border-color:#3B82F6]">
                    <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                      ·
                    </span>
                  </div>
                  <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                      ·
                    </span>
                  </div>
                  <div className="flex items-center justify-center grow basis-[0%] h-[42px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                      ·
                    </span>
                  </div>
                </div>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Offline 30-second rolling code from your phone app — never sent by SMS OTP.
                </span>
              </div>
              <div className="flex items-center justify-end gap-[10px]">
                <div className="py-[9px] px-4 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                    Stay Halted
                  </span>
                </div>
                <div className="opacity-65 py-[9px] px-[18px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-white text-sm/tight">
                    Unlock &amp; Resume Paper Mode
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div className="flex flex-col w-full pt-[22px] pb-7 gap-[14px] px-7">
        <div className="flex items-center justify-between">
          <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.07em] inline-block leading-[14px] text-warn-text">
            STEP D · PULSE, LOCK &amp; RESET ANIMATION STORYBOARD (0 ms → MANUAL RESUME)
          </span>
          <StatusBadge variant="neutral" label="5-STAGE SAFETY TRANSITION" compact={true} />
        </div>
        <div className="flex flex-col w-full py-[18px] px-5 rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
          <svg width="1344" height="58" viewBox="0 0 1344 58" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '58px', flexShrink: 0 }}>
            <line x1="90" y1="26" x2="1254" y2="26" stroke="#323846" strokeWidth="3" strokeDasharray="6 6" />
            <line x1="90" y1="26" x2="960" y2="26" stroke="#BE123C" strokeWidth="3" />
            <line x1="960" y1="26" x2="1254" y2="26" stroke="#10B981" strokeWidth="3" />
            <circle cx="90" cy="26" r="18" fill="rgb(190 18 60 / 20%)" stroke="#FB7185" strokeWidth="2" />
            <circle cx="90" cy="26" r="8" fill="#FB7185" />
            <text x="90" y="54" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"0 ms"}</text>
            <circle cx="380" cy="26" r="14" fill="rgb(190 18 60 / 25%)" stroke="#E11D48" strokeWidth="2" />
            <circle cx="380" cy="26" r="6" fill="#FFFFFF" />
            <text x="380" y="54" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"120 ms"}</text>
            <circle cx="672" cy="26" r="14" fill="rgb(245 158 11 / 22%)" stroke="#F59E0B" strokeWidth="2" />
            <circle cx="672" cy="26" r="6" fill="#FCD34D" />
            <text x="672" y="54" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"400 ms"}</text>
            <circle cx="964" cy="26" r="14" fill="rgb(16 185 129 / 22%)" stroke="#10B981" strokeWidth="2" />
            <circle cx="964" cy="26" r="6" fill="#6EE7B7" />
            <text x="964" y="54" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"1.8 s"}</text>
            <circle cx="1254" cy="26" r="14" fill="rgb(59 130 246 / 22%)" stroke="#3B82F6" strokeWidth="2" />
            <circle cx="1254" cy="26" r="6" fill="#93C5FD" />
            <text x="1254" y="54" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"Manual"}</text>
          </svg>
          <div className="flex w-full gap-3">
            <div className="flex flex-col grow basis-[0%] p-3 rounded-sm gap-[5px] bg-bg-elevated [border-top-width:3px] border-t-[#FB7185] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-[#FB7185]">
                1 · Pulse Ring
              </span>
              <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                Button Pressed (⇧Esc)
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Red ripple expands from STOP button. Zero network delay — instant local feedback.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-3 rounded-sm gap-[5px] bg-bg-elevated [border-top-width:3px] border-t-live-bright border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-live-bright">
                2 · Lock Ribbon
              </span>
              <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                Orders Blocked
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Top ribbon drops in red. Every Buy, Sell, and Add button disables in place.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-3 rounded-sm gap-[5px] bg-bg-elevated [border-top-width:3px] [border-top-color:#F59E0B] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 [color:#F59E0B]">
                3 · Parallel Sweep
              </span>
              <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                3 Brokers Cancelling
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Zerodha, Dhan, and Fyers progress bars sweep independently every 200 ms.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-3 rounded-sm gap-[5px] bg-bg-elevated [border-top-width:3px] [border-top-color:#10B981] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 [color:#10B981]">
                4 · Solid Green Seal
              </span>
              <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                All 3 Brokers Flat
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Soft chime + checkmark confirm 0 open orders and 0 open positions left.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-3 rounded-sm gap-[5px] bg-bg-elevated [border-top-width:3px] [border-top-color:#3B82F6] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 [color:#3B82F6]">
                5 · Key Unlock
              </span>
              <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                2-Step Safe Resume
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Verify checks → written note → 6-Digit Phone Code (Authenticator App).
              </span>
            </div>
          </div>
        </div>
        <div className="flex items-center justify-between py-[10px] px-4 rounded-md [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
          <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
            SINGLE HOST · M5 Max · 128 GB · Auto-Tuned · ~15 GB/yr live · USB Vault OK
          </span>
          <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
            Brokers: Zerodha · Stocks | Dhan · F&amp;O | Fyers · Commodities (Top-20 MIS queue each)
          </span>
        </div>
      </div>
    </div>
  );
}
