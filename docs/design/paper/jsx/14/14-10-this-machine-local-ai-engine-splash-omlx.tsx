{"file":{"id":"01MAYYT75FV1GRP7ZD07TTWTFZ","name":"TrueFill — Operator Command Center"},"contentHash":{"tokens":"951061fe"}}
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

function SidebarNav({
  activeRoute = 'live',
  hoveredRoute = '',
  collapsed = false,
  actionBadge = 3,
  lifecycleBadge = 1,
  brokerBadge = 0,
  vaultBadge = 0,
  monitorBadge = 0,
  showBrokerHub = true,
  nodeProfile = 'M5 Max · 128 GB',
  showScrollbar = true, style,
}: {
  activeRoute?: 'live' | 'chain' | 'action-center' | 'rms' | 'jobs' | 'strategy-lab' | 'journal' | 'ml-autofactory' | 'lifecycle' | 'tax' | 'screener' | 'fleet' | 'data-analytics' | 'brokers' | 'vault' | 'monitor' | 'security';
  hoveredRoute?: string;
  collapsed?: boolean;
  actionBadge?: number;
  lifecycleBadge?: number;
  brokerBadge?: number;
  vaultBadge?: number;
  monitorBadge?: number;
  showBrokerHub?: boolean;
  nodeProfile?: string;
  showScrollbar?: boolean;
} & { style?: React.CSSProperties }) {
  const taxAndSetupItems = [
    { id: 'tax', name: 'Tax & ITR', key: '0', badge: 0 },
    { id: 'screener', name: 'Symbol Picker', key: 'S', badge: 0 },
    { id: 'data-analytics', name: 'Data Analytics', key: 'D', badge: 0 },
    { id: 'fleet', name: 'This Machine & Backup', key: 'M', badge: 0 },
  ];
  if (showBrokerHub) {
    taxAndSetupItems.push(
      { id: 'brokers', name: 'Broker Hub', key: 'B', badge: brokerBadge },
      { id: 'vault', name: 'Secret Vault', key: 'V', badge: vaultBadge },
      { id: 'monitor', name: 'Logs & Monitor', key: 'L', badge: monitorBadge },
      { id: 'security', name: 'Security & Sessions', key: 'K', badge: 0 },
    );
  }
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
      items: taxAndSetupItems,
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
                          {item.id === 'brokers' && <path d="M6.2 9.8L9.8 6.2M5.2 12.2L3.8 10.8C2.9 9.9 2.9 8.4 3.8 7.5L5.5 5.8C6.4 4.9 7.9 4.9 8.8 5.8M10.8 3.8L12.2 5.2C13.1 6.1 13.1 7.6 12.2 8.5L10.5 10.2C9.6 11.1 8.1 11.1 7.2 10.2" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.45" strokeLinecap="round" strokeLinejoin="round" />}
                          {item.id === 'vault' && <path d="M4.5 7.5V5.5C4.5 3.6 6 2 8 2C10 2 11.5 3.6 11.5 5.5V7.5M3.5 7.5H12.5V13.5H3.5V7.5ZM8 10V11.5" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />}
                          {item.id === 'monitor' && <path d="M2.5 3.5H13.5V11H2.5V3.5ZM5.5 13.5H10.5M4.5 7.8H6.5L7.5 5.5L8.8 9.2L10 7.2H11.5" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />}
                          {item.id === 'security' && <path d="M8 2.2L12.8 4.2V7.8C12.8 10.8 10.7 13 8 13.8C5.3 13 3.2 10.8 3.2 7.8V4.2L8 2.2ZM6.3 8.1L7.5 9.3L9.8 6.8" stroke={active ? '#93C5FD' : hovered ? '#F3F5F8' : '#6E7788'} strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />}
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

function SectionCard({
  emphasis = 'default',
  title = 'Active Broker Accounts',
  subtitle = 'One active symbol slot per broker · Live capital fetched automatically',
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

export default function () {
  return (
    <div className="flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas [font-synthesis:none] wrap-anywhere font-['Inter',system-ui] text-[16px] text-black antialiased">
      <div className="flex flex-col w-full grow shrink basis-[0%] min-h-[0px] bg-bg-canvas">
        <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" cashBreach={false} regimeLabel="Steady Uptrend · 82%" unackedAlerts={1} />
        <div className="flex grow shrink basis-[0%] min-h-[0px] w-full">
          <SidebarNav activeRoute="fleet" collapsed={false} actionBadge={1} lifecycleBadge={1} brokerBadge={0} vaultBadge={0} monitorBadge={0} showBrokerHub={true} nodeProfile="M5 Max · 128 GB" showScrollbar={true} />
          <div className="flex flex-col grow shrink basis-[0%] min-w-[0px] py-5 px-6 gap-4 bg-bg-canvas">
            <div className="flex items-center justify-between w-full gap-4">
              <div className="flex flex-col min-w-[0px] gap-1">
                <div className="flex items-center flex-wrap gap-[10px]">
                  <span className="font-['Inter',system-ui] text-[20px] font-bold [line-height:24px] tracking-tight inline-block text-text-primary">
                    Local AI Engine Setup (Host-Native)
                  </span>
                  <StatusBadge variant="ok" label="HOST ENGINE CONNECTED" compact={true} />
                  <StatusBadge variant="info" label="ZERO CLOUD COST" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Connect TrueFill directly to fast Apple Silicon engines (Splash or oMLX) on your Mac — no Docker Ollama required, zero live-order access.
                </span>
              </div>
              <div className="flex items-center shrink-0 gap-2">
                <AppButton variant="secondary" size="sm" label="Test Connection" />
                <AppButton variant="primary" size="sm" label="Save Engine Settings" />
              </div>
            </div>
            <div className="flex w-full gap-3">
              <KpiMetricTile label="ACTIVE ENGINE" value="Splash (Host)" delta="200 OK" subtext="OpenAI-compatible · 127.0.0.1:8000/v1" tone="profit" importance="primary" style={{ flex: 1, minWidth: 0 }} />
              <KpiMetricTile label="LOADED MODEL" value="Qwen3.6-35B-A3B" delta="6-BIT MLX" subtext="3B active params · DFlash2 drafter ON" tone="paper" importance="primary" style={{ flex: 1, minWidth: 0 }} />
              <KpiMetricTile label="DECODE SPEED" value="224 tok/s" delta="TTFT 118ms" subtext="Apple M5 Max Metal · ~28 GB RAM" tone="profit" importance="secondary" style={{ flex: 1, minWidth: 0 }} />
              <KpiMetricTile label="LIVE SAFETY BOUNDARY" value="Off-Hot-Path" delta="ISOLATED" subtext="Never places orders or sees broker keys" tone="neutral" importance="secondary" style={{ flex: 1, minWidth: 0 }} />
            </div>
            <div className="flex w-full gap-4">
              <div className="flex flex-col grow shrink basis-[0%] min-w-[0px]">
                <SectionCard emphasis="hero" title="Host AI Engine Connection" subtitle="Direct OpenAI-compatible link to your Mac — Docker workers auto-bridge via host.docker.internal" badgeLabel="Connected · 200 OK" badgeVariant="ok" style={{ flexBasis: '0%', flexGrow: 1, flexShrink: 1 }}>
                  {[<div key="aPOK" className="flex flex-col w-full gap-3">
                    <div className="flex flex-col gap-[5px]">
                      <span className="font-['Inter',system-ui] text-xs font-semibold leading-[14px] inline-block text-text-secondary">
                        Engine Preset
                      </span>
                      <SegmentedControl items={['Splash (M3+ Fastest)', 'oMLX (All Macs)', 'Custom OpenAI', 'Off (Pure Rust)']} activeIndex={0} size="sm" />
                    </div>
                    <FormInput kind="text" label="Local OpenAI-Compatible Endpoint URL" value="http://127.0.0.1:8000/v1" helperText="Docker workers automatically reach this via host.docker.internal:8000/v1" width={614} />
                    <SelectDropdown label="Active Model (Auto-Discovered via GET /v1/models)" selectedLabel="mlx-community/Qwen3.6-35B-A3B-6bit" state="default" width={614} />
                    <div className="flex w-full gap-[10px]">
                      <FormInput kind="text" label="Optional Local Key" value="(blank — keyless loopback)" width={294} />
                      <FormInput kind="text" label="Rate Limit" value="60 req/min" width={150} />
                      <FormInput kind="text" label="Timeout" value="120 sec" width={150} />
                    </div>
                    <div className="flex flex-wrap pt-[2px] gap-2">
                      <StatusBadge variant="ok" label="STRIP <THINK> TAGS · ON" compact={true} />
                      <StatusBadge variant="ok" label="STRICT JSON SCHEMA · ON" compact={true} />
                      <StatusBadge variant="info" label="PURE-RUST FALLBACK · ALWAYS ON" compact={true} />
                    </div>
                  </div>]}
                </SectionCard>
              </div>
              <div className="flex flex-col w-[500px] shrink-0">
                <SectionCard emphasis="default" title="Recommended Shared Checkpoints" subtitle="Exact same MLX weights run on both Splash and oMLX (zero duplicate disk)" badgeLabel="M5 Max 128 GB" badgeVariant="info" style={{ flexBasis: '0%', flexGrow: 1, flexShrink: 1 }}>
                  {[<div key="aPP6" className="flex flex-col w-full gap-[10px]">
                    <div className="flex flex-col py-[10px] px-3 rounded-md gap-1 bg-profit-tint border border-solid border-profit-border">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-['Inter',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                          128 GB M5 Max (This Mac)
                        </span>
                        <StatusBadge variant="ok" label="RECOMMENDED" compact={true} />
                      </div>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold leading-[14px] inline-block text-text-primary">
                        mlx-community/Qwen3.6-35B-A3B-6bit
                      </span>
                      <span className="font-['Inter',system-ui] text-xs leading-[14px] inline-block text-text-secondary">
                        ~28 GB · Splash + DFlash2 (~224 tok/s) &amp; oMLX
                      </span>
                    </div>
                    <div className="flex flex-col py-[10px] px-3 rounded-md gap-1 bg-bg-elevated border border-solid border-border-subtle">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                          36–48 GB Apple Silicon
                        </span>
                        <StatusBadge variant="info" label="4-BIT MLX" compact={true} />
                      </div>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold leading-[14px] inline-block text-text-body">
                        mlx-community/Qwen3.6-35B-A3B-4bit
                      </span>
                      <span className="font-['Inter',system-ui] text-xs leading-[14px] inline-block text-text-secondary">
                        ~20 GB · Alt: Qwen3-Coder-30B-A3B-4bit (~18 GB)
                      </span>
                    </div>
                    <div className="flex flex-col py-[10px] px-3 rounded-md gap-1 bg-bg-elevated border border-solid border-border-subtle">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                          16–24 GB Laptop (oMLX)
                        </span>
                        <StatusBadge variant="neutral" label="COMPACT" compact={true} />
                      </div>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold leading-[14px] inline-block text-text-body">
                        mlx-community/Qwen3.5-9B-Instruct-4bit
                      </span>
                      <span className="font-['Inter',system-ui] text-xs leading-[14px] inline-block text-text-secondary">
                        ~5.5 GB · Fast summaries without Docker bloat
                      </span>
                    </div>
                    <div className="flex flex-col py-[10px] px-3 rounded-sm gap-1 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide leading-3 inline-block text-text-muted">
                        QUICK START ON HOST
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] inline-block text-info-text [white-space-collapse:preserve] text-xs/tight">
                        Splash: splash serve --model mlx-community/Qwen3.6-35B-A3B-6bit<br />oMLX:{'   '}omlx serve --model-dir ~/models --port 8000
                      </span>
                    </div>
                  </div>]}
                </SectionCard>
              </div>
            </div>
            <div className="flex w-full gap-4">
              <div className="flex flex-col grow shrink basis-[0%] min-w-[0px]">
                <SectionCard emphasis="default" title="3 Guardrailed Off-Market Jobs Using This Engine" subtitle="Every output is checked by deterministic Rust compilers or ground-truth SQL before saving" badgeLabel="Zero Live-Trade Access" badgeVariant="ok" style={{ flexBasis: '0%', flexGrow: 1, flexShrink: 1 }}>
                  {[<div key="aPPD" className="flex flex-col w-full rounded-sm overflow-clip border border-solid border-border-subtle">
                    <div className="flex items-center py-[10px] px-3 gap-[10px] bg-bg-surface-raised border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] font-semibold w-[215px] shrink-0 inline-block text-text-primary text-sm/tight">
                        Strategy Idea Helper (Overnight)
                      </span>
                      <span className="font-['Inter',system-ui] text-xs leading-[15px] grow shrink basis-[0%] min-w-[0px] inline-block text-text-secondary">
                        Typed JSON StrategyIr + 2-retry compiler check
                      </span>
                      <div className="w-[88px] shrink-0 flex justify-end">
                        <StatusBadge variant="ok" label="ENABLED" compact={true} />
                      </div>
                    </div>
                    <div className="flex items-center py-[10px] px-3 gap-[10px] bg-bg-surface-raised border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] font-semibold w-[215px] shrink-0 inline-block text-text-primary text-sm/tight">
                        Daily &amp; Weekend Trade Review
                      </span>
                      <span className="font-['Inter',system-ui] text-xs leading-[15px] grow shrink basis-[0%] min-w-[0px] inline-block text-text-secondary">
                        Hallucination Guard checks every ₹ &amp; trade ID
                      </span>
                      <div className="w-[88px] shrink-0 flex justify-end">
                        <StatusBadge variant="ok" label="ENABLED" compact={true} />
                      </div>
                    </div>
                    <div className="flex items-center py-[10px] px-3 gap-[10px] bg-bg-surface-raised">
                      <span className="font-['Inter',system-ui] font-semibold w-[215px] shrink-0 inline-block text-text-primary text-sm/tight">
                        Exchange Circular Draft Reader
                      </span>
                      <span className="font-['Inter',system-ui] text-xs leading-[15px] grow shrink basis-[0%] min-w-[0px] inline-block text-text-secondary">
                        Draft only — requires 6-digit phone code to save
                      </span>
                      <div className="w-[88px] shrink-0 flex justify-end">
                        <StatusBadge variant="ok" label="ENABLED" compact={true} />
                      </div>
                    </div>
                  </div>]}
                </SectionCard>
              </div>
              <div className="flex flex-col w-[500px] shrink-0 gap-3">
                <InfoCallout tone="explain" title="What happens if Splash or oMLX is closed?" message="TrueFill automatically continues in 100% pure-Rust mode — evolutionary strategy search, live intraday trading, risk limits, and emergency stop never depend on any LLM." />
                <InfoCallout tone="warn" title={'Battery & Thermal Guard'} message="On portable Macs running on battery power, overnight AI hypothesis generation pauses automatically while live protection stays active." />
              </div>
            </div>
            <div className="flex items-center justify-between w-full pt-[6px] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <span className="font-['Inter',system-ui] text-xs leading-[14px] inline-block text-text-muted">
                TrueFill Operator Center · Host-Native Local AI (Splash / oMLX) · OpenAI-Compatible · $0 Cloud Cost
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs leading-[14px] inline-block text-text-muted">
                Skip Docker Ollama · Pure-Rust Fallback Always Ready
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
