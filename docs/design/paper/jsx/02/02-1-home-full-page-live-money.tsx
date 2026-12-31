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

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full">
        <SidebarNav activeRoute="live" collapsed={false} actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-end justify-between gap-4">
            <div className="flex flex-col gap-1">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  Home — Live Money Overview
                </span>
                <div className="py-[2px] px-2 rounded-[calc(infinity*1px)] bg-[#10B98124] border border-solid border-[#10B98166]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                    Fetched 4s ago
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Thursday, 28 Dec 2026 · 14:42:18 IST · Top-20 conviction queues active · Zero CAS · All SEBI checks passing
              </span>
            </div>
            <div className="flex items-center gap-2">
              <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-[#E2E8F0] text-sm/tight">
                  Refresh Balances
                </span>
              </div>
              <div className="py-[7px] px-3 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Switch to Paper
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[10px]">
            <KpiMetricTile label={'TODAY\'S P&L'} value="+₹1,24,850" delta="+4.99%" subtext="Booked ₹82.4k · Open ₹42.5k" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="FREE MARGIN" value="₹10,45,000" delta="37.6%" subtext="Across 3 brokers · Fetched 4s ago" tone="neutral" importance="primary" infoHint={true} />
            <KpiMetricTile label="USED MARGIN" value="₹17,35,000" delta="62.4%" subtext="Req cap ₹14.9L · Buffer ₹2.4L" tone="neutral" infoHint={false} />
            <KpiMetricTile label="CASH (50:50)" value="54.2%" delta="PASS" subtext="Cash ₹9.4L · Collateral ₹7.9L" tone="paper" importance="primary" infoHint={true} />
            <KpiMetricTile label="LOSS LEFT" value="₹1,00,150" delta="20%" subtext="Hard daily stop -₹1,25,000" tone="profit" infoHint={false} />
            <KpiMetricTile label="DRAWDOWN BUFFER" value="2.8×" delta="SAFE" subtext="Target minimum 2.5× cushion" tone="profit" infoHint={false} />
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow-[1.55] basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    Intraday P&amp;L Curve (Net After Fees)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Combined live profit &amp; loss across Zerodha, Dhan, and Fyers · Exact IST timestamps
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  <div className="py-[3px] px-2 rounded-xs bg-[#10B98124] border border-solid border-[#10B98161]">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block whitespace-pre leading-3 text-profit-text">
                      Peak +₹1,38,400 · 13:55 IST
                    </span>
                  </div>
                  <div className="py-[3px] px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                      Max dip -₹14,200
                    </span>
                  </div>
                </div>
              </div>
              <svg width="690" height="215" viewBox="0 0 690 215" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '215px', flexShrink: 0 }}>
                <rect x="0" y="0" width="690" height="215" rx="6" fill="#0E1014" stroke="#1C2029" />
                <line x1="56" y1="30" x2="674" y2="30" stroke="#1C2029" />
                <line x1="56" y1="70" x2="674" y2="70" stroke="#1C2029" />
                <line x1="56" y1="110" x2="674" y2="110" stroke="#1C2029" />
                <line x1="56" y1="150" x2="674" y2="150" stroke="#1C2029" />
                <line x1="56" y1="182" x2="674" y2="182" stroke="#1C2029" />
                <line x1="56" y1="20" x2="56" y2="182" stroke="#1C2029" />
                <line x1="179" y1="20" x2="179" y2="182" stroke="#1C2029" />
                <line x1="303" y1="20" x2="303" y2="182" stroke="#1C2029" />
                <line x1="427" y1="20" x2="427" y2="182" stroke="#1C2029" />
                <line x1="550" y1="20" x2="550" y2="182" stroke="#1C2029" />
                <line x1="674" y1="20" x2="674" y2="182" stroke="#1C2029" />
                <line x1="56" y1="150" x2="674" y2="150" stroke="#475569" strokeDasharray="4 4" />
                <path d="M56 150 L92 142 L128 164 L164 138 L205 126 L248 134 L290 108 L335 112 L378 86 L422 92 L468 62 L512 72 L556 42 L598 54 L640 50 L674 48 L674 150 Z" fill="rgb(16 185 129 / 16%)" />
                <path d="M56 150 L92 142 L128 164 L164 138 L205 126 L248 134 L290 108 L335 112 L378 86 L422 92 L468 62 L512 72 L556 42 L598 54 L640 50 L674 48" fill="none" stroke="#10B981" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
                <circle cx="556" cy="42" r="4" fill="#10B981" stroke="#0E1014" strokeWidth="2" />
                <circle cx="674" cy="48" r="5" fill="#6EE7B7" stroke="#10B981" strokeWidth="2" />
                <text x="10" y="34" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"+₹1.5L"}</text>
                <text x="10" y="74" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"+₹1.0L"}</text>
                <text x="10" y="114" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"+₹50k"}</text>
                <text x="24" y="154" fontSize="10" fontFamily="JetBrains Mono" fill="#94A3B8">{"₹0"}</text>
                <text x="14" y="185" fontSize="10" fontFamily="JetBrains Mono" fill="#F43F5E">{"-₹50k"}</text>
                <text x="44" y="202" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"09:15"}</text>
                <text x="166" y="202" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"10:30"}</text>
                <text x="288" y="202" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"11:45"}</text>
                <text x="412" y="202" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"13:00"}</text>
                <text x="536" y="202" fontSize="10" fontFamily="JetBrains Mono" fill="#6E7788">{"14:15"}</text>
                <text x="646" y="202" fontSize="10" fontFamily="JetBrains Mono" fill="#93C5FD">{"14:42"}</text>
              </svg>
              <div className="flex justify-end w-full pt-1">
                <TooltipPopover title={'14:15 IST · Intraday P&L'} accent="profit" arrow="bottom" metricLabel="Net Profit" metricValue="+₹1,24,850" secondaryLabel="Peak Drawdown" secondaryValue="-₹18,400" description="All 3 broker feeds fresh. NIFTY call spread contributed 62% of today's gain." timestamp="28 Dec · 14:15:08 IST" width={256} />
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Capital Split &amp; Safety Cushion
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Total live buying power: ₹27,80,000 (after haircut)
                </span>
              </div>
              <div className="flex items-center gap-4">
                <svg width="156" height="156" viewBox="0 0 156 156" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '156px', height: '156px' }}>
                  <circle cx="78" cy="78" r="56" fill="none" stroke="#1C2029" strokeWidth="18" />
                  <circle cx="78" cy="78" r="56" transform="rotate(-90 78 78)" fill="none" stroke="#3B82F6" strokeWidth="18" strokeDasharray="119 352" />
                  <circle cx="78" cy="78" r="56" transform="rotate(-90 78 78)" fill="none" stroke="#10B981" strokeWidth="18" strokeDasharray="100 352" strokeDashoffset="-119" />
                  <circle cx="78" cy="78" r="56" transform="rotate(-90 78 78)" fill="none" stroke="#F59E0B" strokeWidth="18" strokeDasharray="76 352" strokeDashoffset="-219" />
                  <circle cx="78" cy="78" r="56" transform="rotate(-90 78 78)" fill="none" stroke="#475569" strokeWidth="18" strokeDasharray="57 352" strokeDashoffset="-295" />
                  <text x="78" y="73" textAnchor="middle" fontSize="16" fontWeight="700" fontFamily="JetBrains Mono" fill="#F3F5F8">{"₹27.8L"}</text>
                  <text x="78" y="91" textAnchor="middle" fontSize="10" fontFamily="Inter" fill="#6E7788">{"Total Power"}</text>
                </svg>
                <div className="flex flex-col grow basis-[0%] gap-[9px]">
                  <div className="flex items-center justify-between gap-[6px]">
                    <div className="flex items-center gap-[6px]">
                      <div className="rounded-xs shrink-0 [background-color:#3B82F6] size-2" />
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                        Live Cash Used
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹9.40L (33.8%)
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-[6px]">
                    <div className="flex items-center gap-[6px]">
                      <div className="rounded-xs shrink-0 [background-color:#10B981] size-2" />
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                        Pledged Collateral
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹7.95L (28.6%)
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-[6px]">
                    <div className="flex items-center gap-[6px]">
                      <div className="rounded-xs shrink-0 [background-color:#F59E0B] size-2" />
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                        Free Margin Ready
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹6.05L (21.8%)
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-[6px]">
                    <div className="flex items-center gap-[6px]">
                      <div className="rounded-xs shrink-0 bg-[#64748B] size-2" />
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                        Drawdown Buffer 2.5×
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹4.40L (15.8%)
                    </span>
                  </div>
                </div>
              </div>
              <div className="py-2 px-[10px] rounded-sm bg-[#1D4ED81A] border border-solid border-[#3B82F652]">
                <span className="font-['Inter',system-ui] text-xs leading-[15px] inline-block text-[#CBD5E1]">
                  <span className="text-info-text font-bold">What this means:</span> Even after haircut deductions, ₹4.40L stays untouched as a shock buffer so a rough swing never triggers forced broker liquidation.
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full gap-[10px]">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                  Active Broker Accounts (Segment-Locked · Top-20 Conviction Queue Each · MIS Intraday)
                </span>
                <span className="inline-block py-[2px] px-[7px] rounded-[calc(infinity*1px)] bg-[#10B9811F] border border-solid border-[#10B98159]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    3/3 Connected · Fetched 4s ago
                  </span>
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Multi-leg hedges stay paired · Hedge leg fills before short leg
              </span>
            </div>
            <div className="flex w-full gap-3">
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[14px] rounded-md gap-[10px] bg-bg-surface [border-top-width:3px] [border-top-color:#3B82F6] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <div className="flex items-center justify-between">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      Zerodha · Stocks
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      NSE Equity Cash
                    </span>
                  </div>
                  <div className="flex flex-col items-end gap-[3px]">
                    <div className="py-[2px] px-[7px] rounded-[calc(infinity*1px)] bg-[#1D4ED829] border border-solid [border-color:#3B82F6]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-text-primary">
                        Top-20 MIS queue
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#10B981]">
                      RELIANCE · +₹26,400
                    </span>
                  </div>
                </div>
                <div className="flex items-center py-2 px-[10px] rounded-md gap-3 [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-row)]">
                  <div className="flex flex-col items-center gap-[2px]">
                    <svg width="64" height="64" viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '64px', height: '64px', flexShrink: 0 }}>
                      <circle cx="32" cy="32" r="26" fill="none" stroke="#1C2029" strokeWidth="7" />
                      <circle cx="32" cy="32" r="26" transform="rotate(-90 32 32)" fill="none" stroke="#3B82F6" strokeWidth="7" strokeLinecap="round" strokeDasharray="101 163" />
                      <text x="32" y="36" textAnchor="middle" fontSize="13" fontWeight="700" fontFamily="JetBrains Mono" fill="#F3F5F8">{"62%"}</text>
                    </svg>
                    <span className="font-['Inter',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Margin Used
                    </span>
                  </div>
                  <div className="flex flex-col items-center gap-[2px]">
                    <svg width="64" height="44" viewBox="0 0 64 44" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '64px', height: '44px', flexShrink: 0 }}>
                      <path d="M8 38 A24 24 0 0 1 56 38" fill="none" stroke="#1C2029" strokeWidth="6" strokeLinecap="round" />
                      <path d="M8 38 A24 24 0 0 1 50 22" fill="none" stroke="#10B981" strokeWidth="6" strokeLinecap="round" />
                      <text x="32" y="36" textAnchor="middle" fontSize="11" fontWeight="700" fontFamily="JetBrains Mono" fill="#6EE7B7">{"78%"}</text>
                    </svg>
                    <span className="font-['Inter',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Conviction
                    </span>
                  </div>
                  <div className="flex flex-col grow basis-[0%] gap-1">
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                        Scaling Meter
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-primary">
                        68%
                      </span>
                    </div>
                    <div className="w-full h-[7px] rounded-xs overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                      <div className="w-[68%] h-full rounded-xs [background-color:#3B82F6]" />
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Fetched 4s ago
                    </span>
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Live Cash
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹4,20,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Pledged Collateral
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      ₹1,80,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Haircut Deducted
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#F59E0B]">
                      -₹27,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Required Capital
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      ₹3,10,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Used Margin
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                      ₹3,60,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Free Margin Left
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                      ₹2,13,000
                    </span>
                  </div>
                </div>
                <div className="flex flex-wrap gap-[5px]">
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      50:50 Cash Rule OK
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Stock Ban Clear
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Price Band OK
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Limit Protection
                    </span>
                  </div>
                </div>
                <div className="py-[7px] px-[9px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-[#CBD5E1]">
                    <span className="text-info-text font-bold">What this means:</span> Steady accumulation above yesterday high. Holding ₹50k cushion above required equity margin.
                  </span>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[14px] rounded-md gap-[10px] bg-bg-surface [border-top-width:3px] [border-top-color:#10B981] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <div className="flex items-center justify-between">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      Dhan · F&amp;O
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Index Options (2-Leg Hedge)
                    </span>
                  </div>
                  <div className="flex flex-col items-end gap-[3px]">
                    <div className="py-[2px] px-[7px] rounded-[calc(infinity*1px)] bg-[#1D4ED829] border border-solid [border-color:#10B981]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-text-primary">
                        Top-20 MIS queue
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#10B981]">
                      NIFTY · +₹78,950
                    </span>
                  </div>
                </div>
                <div className="flex items-center py-2 px-[10px] rounded-md gap-3 [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-row)]">
                  <div className="flex flex-col items-center gap-[2px]">
                    <svg width="64" height="64" viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '64px', height: '64px', flexShrink: 0 }}>
                      <circle cx="32" cy="32" r="26" fill="none" stroke="#1C2029" strokeWidth="7" />
                      <circle cx="32" cy="32" r="26" transform="rotate(-90 32 32)" fill="none" stroke="#10B981" strokeWidth="7" strokeLinecap="round" strokeDasharray="103 163" />
                      <text x="32" y="36" textAnchor="middle" fontSize="13" fontWeight="700" fontFamily="JetBrains Mono" fill="#F3F5F8">{"63%"}</text>
                    </svg>
                    <span className="font-['Inter',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Margin Used
                    </span>
                  </div>
                  <div className="flex flex-col items-center gap-[2px]">
                    <svg width="64" height="44" viewBox="0 0 64 44" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '64px', height: '44px', flexShrink: 0 }}>
                      <path d="M8 38 A24 24 0 0 1 56 38" fill="none" stroke="#1C2029" strokeWidth="6" strokeLinecap="round" />
                      <path d="M8 38 A24 24 0 0 1 50 22" fill="none" stroke="#10B981" strokeWidth="6" strokeLinecap="round" />
                      <text x="32" y="36" textAnchor="middle" fontSize="11" fontWeight="700" fontFamily="JetBrains Mono" fill="#6EE7B7">{"86%"}</text>
                    </svg>
                    <span className="font-['Inter',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Conviction
                    </span>
                  </div>
                  <div className="flex flex-col grow basis-[0%] gap-1">
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                        Scaling Meter
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-primary">
                        76%
                      </span>
                    </div>
                    <div className="w-full h-[7px] rounded-xs overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                      <div className="w-[76%] h-full rounded-xs [background-color:#10B981]" />
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Fetched 4s ago
                    </span>
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Live Cash
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹3,80,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Pledged Collateral
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      ₹4,90,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Haircut Deducted
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#F59E0B]">
                      -₹58,800
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Required Capital
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      ₹8,40,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Used Margin
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                      ₹9,85,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Free Margin Left
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                      ₹5,76,200
                    </span>
                  </div>
                </div>
                <div className="flex flex-wrap gap-[5px]">
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      50:50 Cash Rule OK
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Peak Margin Safe
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Limit Protection
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Ban N/A (Index)
                    </span>
                  </div>
                </div>
                <div className="py-[7px] px-[9px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-[#CBD5E1]">
                    What this means: Defined-risk call credit spread executes hedge-first (BUY wing confirmed before SELL short leg) under Dhan MIS intraday margin.
                  </span>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[14px] rounded-md gap-[10px] bg-bg-surface [border-top-width:3px] [border-top-color:#F59E0B] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <div className="flex items-center justify-between">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      Fyers · Commodities
                    </span>
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      MCX Mini Gold Futures
                    </span>
                  </div>
                  <div className="flex flex-col items-end gap-[3px]">
                    <div className="py-[2px] px-[7px] rounded-[calc(infinity*1px)] bg-[#1D4ED829] border border-solid [border-color:#F59E0B]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-text-primary">
                        Top-20 MIS queue
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#10B981]">
                      GOLDM · +₹19,500
                    </span>
                  </div>
                </div>
                <div className="flex items-center py-2 px-[10px] rounded-md gap-3 [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-row)]">
                  <div className="flex flex-col items-center gap-[2px]">
                    <svg width="64" height="64" viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '64px', height: '64px', flexShrink: 0 }}>
                      <circle cx="32" cy="32" r="26" fill="none" stroke="#1C2029" strokeWidth="7" />
                      <circle cx="32" cy="32" r="26" transform="rotate(-90 32 32)" fill="none" stroke="#F59E0B" strokeWidth="7" strokeLinecap="round" strokeDasharray="98 163" />
                      <text x="32" y="36" textAnchor="middle" fontSize="13" fontWeight="700" fontFamily="JetBrains Mono" fill="#F3F5F8">{"60%"}</text>
                    </svg>
                    <span className="font-['Inter',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Margin Used
                    </span>
                  </div>
                  <div className="flex flex-col items-center gap-[2px]">
                    <svg width="64" height="44" viewBox="0 0 64 44" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '64px', height: '44px', flexShrink: 0 }}>
                      <path d="M8 38 A24 24 0 0 1 56 38" fill="none" stroke="#1C2029" strokeWidth="6" strokeLinecap="round" />
                      <path d="M8 38 A24 24 0 0 1 50 22" fill="none" stroke="#10B981" strokeWidth="6" strokeLinecap="round" />
                      <text x="32" y="36" textAnchor="middle" fontSize="11" fontWeight="700" fontFamily="JetBrains Mono" fill="#6EE7B7">{"71%"}</text>
                    </svg>
                    <span className="font-['Inter',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Conviction
                    </span>
                  </div>
                  <div className="flex flex-col grow basis-[0%] gap-1">
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                        Scaling Meter
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-primary">
                        58%
                      </span>
                    </div>
                    <div className="w-full h-[7px] rounded-xs overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                      <div className="w-[58%] h-full rounded-xs [background-color:#F59E0B]" />
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[9px] inline-block leading-3 text-text-muted">
                      Fetched 4s ago
                    </span>
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Live Cash
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹1,40,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Pledged Collateral
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      ₹2,10,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Haircut Deducted
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#F59E0B]">
                      -₹21,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Required Capital
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#CBD5E1]">
                      ₹3,40,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Used Margin
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                      ₹3,90,000
                    </span>
                  </div>
                  <div className="flex justify-between py-[2px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Free Margin Left
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                      ₹2,55,800
                    </span>
                  </div>
                </div>
                <div className="flex flex-wrap gap-[5px]">
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Peak Margin Safe
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Price Band OK
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      MCX Open 09:00–23:30
                    </span>
                  </div>
                  <div className="py-[2px] px-[6px] rounded-xs bg-[#10B9811A] border border-solid border-[#10B98152]">
                    <span className="font-['Inter',system-ui] text-[10px] font-medium inline-block leading-3 text-profit-text">
                      Limit Protection
                    </span>
                  </div>
                </div>
                <div className="py-[7px] px-[9px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-[#CBD5E1]">
                    <span className="text-info-text font-bold">What this means:</span> Evening session remains active until 23:30 IST. Drawdown buffer holds 2.6× above historical swings.
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full gap-4">
            <div className="flex flex-col w-full rounded-md overflow-clip min-h-[0px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between py-3 px-4 bg-bg-surface-raised border-b border-b-solid border-b-border-subtle">
                <div className="flex items-center gap-[10px]">
                  <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    Open Positions (3 Active · 1 Multi-Leg Expanded)
                  </span>
                  <span className="inline-block py-[2px] px-[7px] rounded-xs bg-[#10B9811F]">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      Total Open P&amp;L: +₹42,450
                    </span>
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Click any row to inspect legs, Greeks, stop-loss, and slippage
                </span>
              </div>
              <div className="flex items-center py-2 px-4 gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[230px] shrink-0 inline-block leading-3 text-text-muted">
                  SYMBOL &amp; BROKER
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[130px] shrink inline-block leading-3 text-text-muted">
                  DIRECTION / QTY
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[100px] shrink inline-block leading-3 text-text-muted">
                  AVG ENTRY
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[100px] shrink inline-block leading-3 text-text-muted">
                  LIVE PRICE
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[145px] shrink inline-block leading-3 text-text-muted">
                  STOP / TARGET
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[95px] shrink inline-block leading-3 text-text-muted">
                  SLIPPAGE
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[110px] shrink inline-block leading-3 text-text-muted">
                  OPEN P&amp;L
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-[0.05em] w-[120px] shrink inline-block leading-3 text-text-muted">
                  ACTION
                </span>
              </div>
              <div className="flex items-center py-[11px] px-4 gap-3 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <div className="flex flex-col w-[230px] shrink-0 gap-px">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    ▸ RELIANCE (EQ)
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Zerodha · Stocks · Top-20 MIS queue
                  </span>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[130px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
                  BUY · 140 sh
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  ₹2,918.40
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold w-[100px] inline-block shrink-0 leading-[14px] text-text-primary">
                  ₹2,944.10
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[145px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  ₹2,880 / ₹3,010
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-profit-text">
                  ₹12 · 2.1 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-[110px] inline-block shrink-0 [color:#10B981] text-sm/tight">
                  +₹3,598
                </span>
                <div className="w-[120px] flex shrink-0">
                  <div className="py-1 px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#E2E8F0]">
                      Close Position
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex items-center py-[11px] px-4 gap-3 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <div className="flex flex-col w-[230px] shrink-0 gap-px">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    ▸ GOLDM JAN FUT
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Fyers · Commodities · Top-20 MIS queue
                  </span>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[130px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
                  BUY · 2 lots
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  ₹76,420
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold w-[100px] inline-block shrink-0 leading-[14px] text-text-primary">
                  ₹76,580
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[145px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  ₹75,900 / ₹77,400
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-profit-text">
                  ₹35 · 2.8 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-[110px] inline-block shrink-0 [color:#10B981] text-sm/tight">
                  +₹16,000
                </span>
                <div className="w-[120px] flex shrink-0">
                  <div className="py-1 px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#E2E8F0]">
                      Close Position
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex items-center py-[11px] px-4 gap-3 bg-[#1D4ED81F] border-b border-b-solid border-b-[#3B82F659]">
                <div className="flex flex-col w-[230px] shrink-0 gap-px">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-info-text text-sm/tight">
                    ▾ NIFTY 24500/24700 Call Spread
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-info-text">
                    Dhan · F&amp;O · 2-Leg Hedge (counts as 1 slot)
                  </span>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[130px] inline-block shrink-0 leading-[14px] text-text-primary">
                  CREDIT · 2 lots
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
                  ₹142.80 net
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold w-[100px] inline-block shrink-0 leading-[14px] text-text-primary">
                  ₹68.40 net
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[145px] inline-block shrink-0 leading-[14px] text-[#CBD5E1]">
                  ₹210 / ₹28 net
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-profit-text">
                  ₹48 · 3.4 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-[110px] inline-block shrink-0 [color:#10B981] text-sm/tight">
                  +₹22,852
                </span>
                <div className="w-[120px] flex shrink-0">
                  <div className="py-1 px-[10px] rounded-sm bg-live border border-solid border-[#FB7185]">
                    <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-white">
                      Close Both Legs
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex flex-col py-[14px] px-5 gap-[10px] [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
                <div className="flex gap-3">
                  <div className="flex flex-col grow-[1.5] basis-[0%] p-3 rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                      Entry Legs Breakdown (Opened 09:41:12 IST · Weekly Expiry 02 Jan)
                    </span>
                    <div className="flex justify-between py-[5px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                        SELL 24500 CE · 150 qty
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                        Entry ₹184.20 → Live ₹92.10
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] [color:#10B981]">
                        +₹13,815
                      </span>
                    </div>
                    <div className="flex justify-between py-[5px]">
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                        BUY 24700 CE · 150 qty (Hedge)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                        Entry ₹41.40 → Live ₹23.70
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-loss">
                        -₹2,655
                      </span>
                    </div>
                  </div>
                  <div className="flex flex-col grow basis-[0%] p-3 rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                      Spread Greeks &amp; Safety
                    </span>
                    <div className="flex flex-wrap gap-2">
                      <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#E2E8F0]">
                          Delta -0.18
                        </span>
                      </div>
                      <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#E2E8F0]">
                          Theta +₹4,820/d
                        </span>
                      </div>
                      <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#E2E8F0]">
                          Vega -₹1,940
                        </span>
                      </div>
                      <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#E2E8F0]">
                          Max Risk -₹19,920
                        </span>
                      </div>
                    </div>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-[#94A3B8]">
                      Protective hedge leg exits 2nd so your account never carries naked risk.
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex items-center py-2 px-[14px] rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
                <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                  <div className="w-[42%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                  Showing 6 of 14 rows · Scrollable
                </span>
              </div>
            </div>
            <div className="flex gap-[14px]">
              <div className="flex flex-col grow-[1.4] basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Today's Working Orders &amp; Execution Lifecycle
                </span>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      ORD-8841 · NIFTY 24500 CE SELL · Dhan
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      ₹48 · 3.4 bps · 09:41:12 → 09:41:13 IST
                    </span>
                  </div>
                  <div className="flex items-center gap-[6px]">
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Created
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Sent
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Ack
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Partial
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Filled
                        </span>
                      </div>
                    </div>
                  </div>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Filled cleanly in 420ms
                  </span>
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      ORD-8844 · RELIANCE BUY 140 · Zerodha
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      ₹12 · 2.1 bps · 11:18:04 → 11:18:05 IST
                    </span>
                  </div>
                  <div className="flex items-center gap-[6px]">
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Created
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Sent
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Ack
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Partial
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                          Filled
                        </span>
                      </div>
                    </div>
                  </div>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Partial 100/140 filled · resting
                  </span>
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      ORD-8847 · GOLDM LIMIT BUY · Fyers
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      Limit ₹76,490 · 14:22:30 IST
                    </span>
                  </div>
                  <div className="flex items-center gap-[6px]">
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Created
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Sent
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs bg-[#10B9812E] border border-solid [border-color:#10B981]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-profit-text">
                          Ack
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                          Partial
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center grow basis-[0%] gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] py-[3px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                        <span className="font-['JetBrains_Mono',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                          Filled
                        </span>
                      </div>
                    </div>
                  </div>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Exchange confirmed · waiting price
                  </span>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Today's Broker Balance History
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Free margin snapshots verified directly from broker APIs
                </span>
                <svg width="420" height="145" viewBox="0 0 420 145" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '145px', flexShrink: 0 }}>
                  <rect x="0" y="0" width="420" height="145" rx="6" fill="#0E1014" stroke="#1C2029" />
                  <line x1="20" y1="30" x2="400" y2="30" stroke="#1C2029" />
                  <line x1="20" y1="68" x2="400" y2="68" stroke="#1C2029" />
                  <line x1="20" y1="106" x2="400" y2="106" stroke="#1C2029" />
                  <g>
                    <rect x="46" y="42" width="38" height="72" rx="4" fill="#3B82F6" style={{ opacity: '0.82' }} />
                    <text x="65" y="36" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#CBD5E1">{"₹12.8L"}</text>
                    <text x="65" y="132" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"09:00"}</text>
                  </g>
                  <g>
                    <rect x="120" y="56" width="38" height="58" rx="4" fill="#3B82F6" style={{ opacity: '0.82' }} />
                    <text x="139" y="50" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#CBD5E1">{"₹10.1L"}</text>
                    <text x="139" y="132" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"10:30"}</text>
                  </g>
                  <g>
                    <rect x="194" y="50" width="38" height="64" rx="4" fill="#3B82F6" style={{ opacity: '0.82' }} />
                    <text x="213" y="44" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#CBD5E1">{"₹10.6L"}</text>
                    <text x="213" y="132" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"12:00"}</text>
                  </g>
                  <g>
                    <rect x="268" y="54" width="38" height="60" rx="4" fill="#3B82F6" style={{ opacity: '0.82' }} />
                    <text x="287" y="48" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#CBD5E1">{"₹10.2L"}</text>
                    <text x="287" y="132" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"13:30"}</text>
                  </g>
                  <g>
                    <rect x="342" y="48" width="38" height="66" rx="4" fill="#3B82F6" style={{ opacity: '0.82' }} />
                    <text x="361" y="42" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#CBD5E1">{"₹10.5L"}</text>
                    <text x="361" y="132" textAnchor="middle" fontSize="9" fontFamily="JetBrains Mono" fill="#6E7788">{"14:42"}</text>
                  </g>
                </svg>
                <div className="flex justify-between py-2 px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#CBD5E1]">
                    Last Balance Sync
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                    Fetched 4s ago · Zero drift
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between pt-[14px] border-t border-t-solid border-t-border-subtle">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                TrueFill · 01.1 Home — Live Money · M5 Max · 128 GB · Auto-Tuned · Only 1 computer runs at a time · Move safely with encrypted USB backup
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                Storage: ~15 GB/yr live · ~29 GB 5-yr bootstrap · &lt;= 45 GB cap on 256 GB SSD
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
