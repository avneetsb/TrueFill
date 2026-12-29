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

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full">
        <SidebarNav activeRoute="chain" collapsed={false} actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-center justify-between gap-3">
            <div className="flex flex-col gap-[3px]">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  Option Chain — NIFTY Live
                </span>
                <div className="py-[2px] px-2 rounded-[calc(infinity*1px)] bg-[#10B98124] border border-solid border-[#10B98166]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-profit-text">
                    Dhan · F&amp;O · Top-20 MIS queue
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Weekly Expiry: 02 Jan 2027 (5 days left) · Live quotes fetched 1s ago · Balance fetched 4s ago
              </span>
            </div>
            <div className="flex items-center gap-2">
              <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#3B82F6]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  NIFTY ▾
                </span>
              </div>
              <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-primary">
                  02 Jan ▾
                </span>
              </div>
              <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                  15 Strikes
                </span>
              </div>
              <div className="py-[6px] px-3 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-white">
                  Payoff Preview
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[10px]">
            <KpiMetricTile label="NIFTY SPOT" value="24,482.35" delta="+0.72%" subtext="Prev close 24,308.10" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="ATM IV" value="13.4%" delta="-0.6%" subtext="IV Rank: 38th percentile" tone="paper" />
            <KpiMetricTile label="PUT-CALL RATIO" value="1.14" delta="BULLISH" subtext="Call OI 8.2Cr · Put OI 9.3Cr" tone="profit" />
            <KpiMetricTile label="MAX PAIN" value="24,450" delta="-32 pts" subtext="High pin magnet zone" tone="warn" />
            <KpiMetricTile label="EXPECTED MOVE" value="±318 pts" delta="±1.3%" subtext="Range: 24,164 – 24,800" tone="neutral" />
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex justify-between items-center">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Expiry Payoff Curve (Active 24500/24700 Call Spread)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block shrink-0 whitespace-pre leading-3 text-profit-text">
                  Max Profit +₹21.4k · Max Loss -₹19.9k
                </span>
              </div>
              <svg width="540" height="165" viewBox="0 0 540 165" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '165px', flexShrink: 0 }}>
                <rect x="0" y="0" width="540" height="165" rx="6" fill="#0E1014" stroke="#1C2029" />
                <line x1="44" y1="28" x2="520" y2="28" stroke="#1C2029" />
                <line x1="44" y1="62" x2="520" y2="62" stroke="#1C2029" />
                <line x1="44" y1="96" x2="520" y2="96" stroke="#1C2029" />
                <line x1="44" y1="130" x2="520" y2="130" stroke="#1C2029" />
                <line x1="44" y1="16" x2="44" y2="140" stroke="#1C2029" />
                <line x1="163" y1="16" x2="163" y2="140" stroke="#1C2029" />
                <line x1="282" y1="16" x2="282" y2="140" stroke="#1C2029" />
                <line x1="401" y1="16" x2="401" y2="140" stroke="#1C2029" />
                <line x1="520" y1="16" x2="520" y2="140" stroke="#1C2029" />
                <line x1="44" y1="84" x2="520" y2="84" stroke="#475569" strokeDasharray="4 4" />
                <line x1="274" y1="16" x2="274" y2="140" stroke="#3B82F6" strokeWidth="1.4" strokeDasharray="3 3" />
                <path d="M44 42 L262 42 L286 84 L318 128 L520 128 L520 84 L44 84 Z" fill="rgb(16 185 129 / 8%)" />
                <path d="M44 42 L262 42 L286 84 L318 128 L520 128" fill="none" stroke="#10B981" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
                <path d="M44 52 C140 54, 240 66, 286 86 C335 108, 420 116, 520 120" fill="none" stroke="#3B82F6" strokeWidth="1.8" strokeDasharray="5 4" />
                <circle cx="286" cy="84" r="4" fill="#F59E0B" />
                <text x="292" y="76" fontSize="9" fontFamily="JetBrains Mono" fill="#FCD34D">{"BE 24,571"}</text>
                <text x="234" y="28" fontSize="9" fontFamily="JetBrains Mono" fill="#93C5FD">{"Spot 24,482"}</text>
                <text x="10" y="46" fontSize="9" fontFamily="JetBrains Mono" fill="#6EE7B7">{"+₹21k"}</text>
                <text x="22" y="88" fontSize="9" fontFamily="JetBrains Mono" fill="#94A3B8">{"₹0"}</text>
                <text x="10" y="132" fontSize="9" fontFamily="JetBrains Mono" fill="#FDA4AF">{"-₹20k"}</text>
                <text x="44" y="155" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"24,100"}</text>
                <text x="256" y="155" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"24,500"}</text>
                <text x="492" y="155" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"24,900"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex justify-between items-center">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Volatility Smile (IV % by Strike)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-info-text">
                  Put Skew: +2.8% steeper
                </span>
              </div>
              <svg width="540" height="165" viewBox="0 0 540 165" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '165px', flexShrink: 0 }}>
                <rect x="0" y="0" width="540" height="165" rx="6" fill="#0E1014" stroke="#1C2029" />
                <line x1="44" y1="28" x2="520" y2="28" stroke="#1C2029" />
                <line x1="44" y1="62" x2="520" y2="62" stroke="#1C2029" />
                <line x1="44" y1="96" x2="520" y2="96" stroke="#1C2029" />
                <line x1="44" y1="130" x2="520" y2="130" stroke="#1C2029" />
                <line x1="44" y1="16" x2="44" y2="140" stroke="#1C2029" />
                <line x1="163" y1="16" x2="163" y2="140" stroke="#1C2029" />
                <line x1="282" y1="16" x2="282" y2="140" stroke="#1C2029" />
                <line x1="401" y1="16" x2="401" y2="140" stroke="#1C2029" />
                <line x1="520" y1="16" x2="520" y2="140" stroke="#1C2029" />
                <path d="M52 38 C130 74, 210 108, 282 112 C354 114, 434 94, 512 68" fill="none" stroke="#F59E0B" strokeWidth="2.4" strokeLinecap="round" />
                <path d="M52 48 C130 82, 210 112, 282 118 C354 120, 434 102, 512 78" fill="none" stroke="#3B82F6" strokeWidth="1.6" strokeDasharray="4 4" />
                <circle cx="282" cy="112" r="4.5" fill="#F59E0B" stroke="#0E1014" strokeWidth="1.5" />
                <text x="290" y="106" fontSize="9" fontFamily="JetBrains Mono" fill="#FDE68A">{"ATM 13.4%"}</text>
                <text x="58" y="34" fontSize="9" fontFamily="JetBrains Mono" fill="#FCD34D">{"Put Fear 17.8%"}</text>
                <text x="434" y="60" fontSize="9" fontFamily="JetBrains Mono" fill="#93C5FD">{"Call 15.1%"}</text>
                <text x="12" y="32" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"18%"}</text>
                <text x="12" y="76" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"15%"}</text>
                <text x="12" y="120" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"12%"}</text>
                <text x="44" y="155" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"24,150"}</text>
                <text x="256" y="155" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"24,500"}</text>
                <text x="492" y="155" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"24,850"}</text>
              </svg>
            </div>
          </div>
          <div className="flex items-center py-[10px] px-4 rounded-md gap-4 bg-bg-surface border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] font-bold inline-block whitespace-pre text-text-primary text-sm/tight">
              Dealer Hedging Pressure
            </span>
            <svg width="560" height="26" viewBox="0 0 560 26" xmlns="http://www.w3.org/2000/svg" style={{ flexGrow: '1', flexBasis: '0%', display: 'inline-block', width: '560px', height: '26px' }}>
              <rect x="0" y="6" width="560" height="14" rx="7" fill="#1C2029" />
              <rect x="280" y="6" width="168" height="14" rx="4" fill="#10B981" />
              <rect x="208" y="6" width="72" height="14" rx="4" fill="#F43F5E" style={{ opacity: '0.5' }} />
              <line x1="280" y1="2" x2="280" y2="24" stroke="#F3F5F8" strokeWidth="2" />
              <text x="12" y="17" fontSize="9" fontFamily="JetBrains Mono" fill="#FDA4AF">{"Sellers Cushion"}</text>
              <text x="458" y="17" fontSize="9" fontFamily="JetBrains Mono" fill="#6EE7B7">{"Long Gamma +62%"}</text>
            </svg>
            <span className="font-['Inter',system-ui] text-xs inline-block whitespace-pre leading-[14px] text-text-secondary">
              What this means: Large dealer hedges dampen sharp midday swings around 24,500.
            </span>
          </div>
          <div className="flex flex-col w-full rounded-md overflow-clip bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between py-[10px] px-[14px] bg-bg-surface-raised border-b border-b-solid border-b-border-subtle">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  15-Strike Option Ladder (Calls | Strike | Puts)
                </span>
                <span className="inline-block py-[2px] px-[6px] rounded-xs bg-[#1D4ED82E]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-info-text">
                    Spot 24,482.35
                  </span>
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                Emerald bars = Put support · Rose bars = Call resistance · Click strike to expand
              </span>
            </div>
            <div className="flex items-center py-[7px] px-[10px] [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] w-[94px] inline-block shrink-0 leading-3 [color:#FDA4AF]">
                CALL OI
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] w-[58px] inline-block shrink-0 leading-3 text-text-muted">
                VOL
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] w-[48px] inline-block shrink-0 leading-3 text-text-muted">
                IV
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] w-[46px] inline-block shrink-0 leading-3 text-text-muted">
                DELTA
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                BID / ASK
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] w-rail inline-block shrink-0 leading-3 text-text-primary">
                LTP
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-center grow basis-[0%] inline-block leading-3 text-info-text">
                STRIKE
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-right w-rail inline-block shrink-0 leading-3 text-text-primary">
                LTP
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-right w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                BID / ASK
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-right w-[46px] inline-block shrink-0 leading-3 text-text-muted">
                DELTA
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-right w-[48px] inline-block shrink-0 leading-3 text-text-muted">
                IV
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-right w-[58px] inline-block shrink-0 leading-3 text-text-muted">
                VOL
              </span>
              <span className="font-['Inter',system-ui] text-[9px] font-bold tracking-[0.05em] text-right w-[94px] inline-block shrink-0 leading-3 text-profit-text">
                PUT OI
              </span>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[10px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  21.4L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                1.8L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                15.2%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.82
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                396 / 399
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                397.4
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,150
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                51.2
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                51 / 52
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.18
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                16.8%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                9.4L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  68.2L
                </span>
                <div className="w-[30px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[13px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  28.9L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                2.4L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.8%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.78
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                354 / 356
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                355.1
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,200
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                62.8
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                62 / 63
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.22
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                16.2%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                11.2L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  74.5L
                </span>
                <div className="w-[33px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[14px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  31.2L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                3.1L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.5%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.73
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                314 / 316
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                315.0
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,250
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                75.4
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                75 / 76
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.27
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                15.7%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                12.6L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  59.1L
                </span>
                <div className="w-[26px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[19px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  44.6L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                5.8L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.1%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.68
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                276 / 278
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                277.2
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,300
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                91.6
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                91 / 92
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.32
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                15.1%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                18.4L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  88.4L
                </span>
                <div className="w-[38px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[17px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  38.1L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                6.2L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.9%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.63
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                242 / 243
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                242.5
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,350
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                110.2
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                110 / 111
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.37
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.6%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                14.9L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  64.3L
                </span>
                <div className="w-7 h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-6 h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  56.4L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                10.4L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.6%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.59
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                211 / 212
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                211.8
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,400
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                132.4
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                132 / 133
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.41
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.1%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                21.8L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  96.2L
                </span>
                <div className="w-[40px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[27px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  62.8L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                12.9L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.5%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.55
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                192 / 193
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                192.6
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,450
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                146.9
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                146 / 147
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.45
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.8%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                19.5L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  82.1L
                </span>
                <div className="w-[35px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-[#1D4ED82E] border-t border-t-solid [border-top-color:#3B82F6] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[39px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  89.4L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                24.6L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.4%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.51
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                184 / 185
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                184.2
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  24,500
                </span>
                <div className="py-px px-[5px] rounded-xs bg-paper">
                  <span className="font-['Inter',system-ui] text-[8px] font-bold inline-block leading-[10px] text-white">
                    ATM
                  </span>
                </div>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                161.4
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                161 / 162
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.49
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.6%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                26.2L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  94.1L
                </span>
                <div className="w-[40px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-7 h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  64.2L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                13.8L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.5%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.46
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                154 / 155
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                154.7
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,550
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                184.8
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                184 / 185
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.54
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.5%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                11.4L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  48.2L
                </span>
                <div className="w-[21px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[34px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  78.5L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                19.2L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.7%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.41
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                126 / 127
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                126.5
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,600
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                211.2
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                210 / 212
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.59
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.6%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                9.6L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  41.8L
                </span>
                <div className="w-[18px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[21px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  49.1L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                9.8L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.9%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.36
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                101 / 102
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                101.8
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,650
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                241.0
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                240 / 242
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.64
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                13.8%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                5.4L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  28.9L
                </span>
                <div className="w-[13px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[40px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  92.6L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                22.4L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.2%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.31
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                41 / 42
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                41.4
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,700
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                274.5
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                273 / 276
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.69
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.1%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                4.1L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  22.4L
                </span>
                <div className="w-[10px] h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[18px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  42.8L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                7.6L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.6%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.25
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                31 / 32
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                31.5
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,750
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                312.1
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                310 / 314
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.75
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.5%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                2.2L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  16.1L
                </span>
                <div className="w-2 h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[29px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  68.4L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                11.2L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                15.0%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.20
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                22 / 23
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                22.4
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,800
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                352.6
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                350 / 355
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.80
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                14.9%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                1.6L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  12.4L
                </span>
                <div className="opacity-78 rounded-xs shrink-0 [background-color:#10B981] size-[6px]" />
              </div>
            </div>
            <div className="flex items-center py-[5px] px-[10px] bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex items-center w-[94px] gap-[5px] shrink-0">
                <div className="w-[15px] h-[6px] opacity-78 rounded-xs shrink-0 bg-loss" />
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  34.2L
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                5.1L
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                15.4%
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                +0.15
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                14 / 15
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                14.8
              </span>
              <div className="grow basis-[0%] flex items-center justify-center gap-[5px]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  24,850
                </span>
              </div>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-primary">
                395.2
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[106px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                393 / 398
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[46px] inline-block shrink-0 leading-3 text-[#CBD5E1]">
                -0.85
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[48px] inline-block shrink-0 leading-3 text-text-secondary">
                15.3%
              </span>
              <span className="text-right font-['JetBrains_Mono',system-ui] text-[10px] w-[58px] inline-block shrink-0 leading-3 text-text-secondary">
                0.9L
              </span>
              <div className="flex items-center justify-end w-[94px] gap-[5px] shrink-0">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  8.2L
                </span>
                <div className="w-1 h-[6px] opacity-78 rounded-xs shrink-0 [background-color:#10B981]" />
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[58%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                15 of 26 strikes · Scroll more
              </span>
            </div>
          </div>
          <div className="flex flex-col w-full gap-[14px]">
            <div className="flex w-full gap-[14px]">
              <div className="flex flex-col grow-[1.35] basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid [border-color:#3B82F6]">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-info-text">
                      ▾ Expanded Strike Detail — NIFTY 24,500 CE (ATM)
                    </span>
                    <span className="inline-block py-[2px] px-[6px] rounded-xs bg-[#10B98124]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                        Liquidity Score 96/100
                      </span>
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[6px] bg-info-tint border border-solid border-info-border">
                      <span className="font-['Inter',system-ui] text-xs font-semibold leading-[14px] inline-block text-info-text">
                        Autonomous MIS Only · Manual Trade Disabled
                      </span>
                    </div>
                    <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[6px] bg-warn-tint border border-solid border-warn-border">
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold leading-[14px] inline-block text-warn-text">
                        Short Margin: SPAN+ELM
                      </span>
                    </div>
                  </div>
                </div>
                <div className="flex items-center gap-3">
                  <div className="flex flex-col grow basis-[0%] gap-[6px]">
                    <div className="flex justify-between py-[3px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Delta (Price Speed)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        +0.51
                      </span>
                    </div>
                    <div className="flex justify-between py-[3px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Gamma (Accel.)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        +0.0014
                      </span>
                    </div>
                    <div className="flex justify-between py-[3px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Theta (Time Decay)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        -₹14.20 / day
                      </span>
                    </div>
                    <div className="flex justify-between py-[3px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Vega (IV Move)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        +₹12.80 / 1% IV
                      </span>
                    </div>
                    <div className="flex justify-between py-[3px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Bid-Ask Spread
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        ₹1.00 (0.54%) · Tight
                      </span>
                    </div>
                    <div className="flex justify-between py-[3px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        50:50 Margin Impact
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        PASS · ₹1,18,400
                      </span>
                    </div>
                  </div>
                  <div className="flex flex-col grow basis-[0%] gap-1">
                    <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      Theta Time-Decay Curve (5 Days to Expiry)
                    </span>
                    <svg width="280" height="118" viewBox="0 0 280 118" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '118px', flexShrink: 0 }}>
                      <rect x="0" y="0" width="280" height="118" rx="6" fill="#0E1014" stroke="#1C2029" />
                      <line x1="20" y1="24" x2="264" y2="24" stroke="#1C2029" />
                      <line x1="20" y1="54" x2="264" y2="54" stroke="#1C2029" />
                      <line x1="20" y1="84" x2="264" y2="84" stroke="#1C2029" />
                      <path d="M24 22 C86 24, 150 38, 200 62 C232 78, 250 92, 260 100" fill="none" stroke="#F59E0B" strokeWidth="2.4" strokeLinecap="round" />
                      <circle cx="24" cy="22" r="4" fill="#F59E0B" />
                      <text x="34" y="25" fontSize="9" fontFamily="JetBrains Mono" fill="#FDE68A">{"Today ₹184"}</text>
                      <text x="200" y="110" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"02 Jan Exp"}</text>
                    </svg>
                  </div>
                </div>
                <div className="py-[7px] px-[10px] rounded-sm bg-[#1D4ED81A] border border-solid border-[#3B82F652]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                    <span className="text-info-text font-bold">What this means:</span> Tight ₹1 spread makes this strike clean to enter and exit. Time decay speeds up sharply during the final 2 days.
                  </span>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
                <div className="flex justify-between items-center">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    5-Level Market Depth (Dhan · F&amp;O)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    Live 1s
                  </span>
                </div>
                <div className="flex justify-between pb-1 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                  <span className="font-['Inter',system-ui] text-[9px] font-bold inline-block leading-3 text-text-muted">
                    BUY QTY
                  </span>
                  <span className="font-['Inter',system-ui] text-[9px] font-bold inline-block leading-3 text-text-muted">
                    BID
                  </span>
                  <span className="font-['Inter',system-ui] text-[9px] font-bold inline-block leading-3 text-text-muted">
                    ASK
                  </span>
                  <span className="font-['Inter',system-ui] text-[9px] font-bold inline-block leading-3 text-text-muted">
                    SELL QTY
                  </span>
                </div>
                <div className="flex items-center justify-between py-1 gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                  <div className="flex items-center w-[100px] gap-[5px] shrink-0">
                    <div className="w-[27.9px] h-[10px] rounded-xs shrink-0 bg-[#10B98173]" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      2,250
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    184.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                    185.00
                  </span>
                  <div className="flex items-center justify-end w-[100px] gap-[5px] shrink-0">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                      1,800
                    </span>
                    <div className="w-[22.5px] h-[10px] rounded-xs shrink-0 bg-[#F43F5E73]" />
                  </div>
                </div>
                <div className="flex items-center justify-between py-1 gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                  <div className="flex items-center w-[100px] gap-[5px] shrink-0">
                    <div className="w-[38.7px] h-[10px] rounded-xs shrink-0 bg-[#10B98173]" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      3,450
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    183.90
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                    185.15
                  </span>
                  <div className="flex items-center justify-end w-[100px] gap-[5px] shrink-0">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                      2,625
                    </span>
                    <div className="w-[31.5px] h-[10px] rounded-xs shrink-0 bg-[#F43F5E73]" />
                  </div>
                </div>
                <div className="flex items-center justify-between py-1 gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                  <div className="flex items-center w-[100px] gap-[5px] shrink-0">
                    <div className="w-[19.8px] h-[10px] rounded-xs shrink-0 bg-[#10B98173]" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      1,650
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    183.80
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                    185.25
                  </span>
                  <div className="flex items-center justify-end w-[100px] gap-[5px] shrink-0">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                      3,900
                    </span>
                    <div className="w-[42.3px] h-[10px] rounded-xs shrink-0 bg-[#F43F5E73]" />
                  </div>
                </div>
                <div className="flex items-center justify-between py-1 gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                  <div className="flex items-center w-[100px] gap-[5px] shrink-0">
                    <div className="w-[32.4px] h-[10px] rounded-xs shrink-0 bg-[#10B98173]" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      2,850
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    183.70
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                    185.40
                  </span>
                  <div className="flex items-center justify-end w-[100px] gap-[5px] shrink-0">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                      2,100
                    </span>
                    <div className="w-[26.1px] h-[10px] rounded-xs shrink-0 bg-[#F43F5E73]" />
                  </div>
                </div>
                <div className="flex items-center justify-between py-1 gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                  <div className="flex items-center w-[100px] gap-[5px] shrink-0">
                    <div className="w-[44.1px] h-[10px] rounded-xs shrink-0 bg-[#10B98173]" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      4,125
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    183.55
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                    185.50
                  </span>
                  <div className="flex items-center justify-end w-[100px] gap-[5px] shrink-0">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                      1,425
                    </span>
                    <div className="w-[18px] h-[10px] rounded-xs shrink-0 bg-[#F43F5E73]" />
                  </div>
                </div>
                <div className="flex justify-between pt-1">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    Total Buy: 14,325
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                    Total Sell: 11,850
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between pt-[14px] border-t border-t-solid border-t-border-subtle">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                TrueFill · 02.1 Option Chain — NIFTY Live · M5 Max · 128 GB · Auto-Tuned · Only 1 computer runs at a time
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                Storage: ~15 GB/yr live · ~29 GB 5-yr · &lt;= 45 GB cap on 256 GB SSD
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
