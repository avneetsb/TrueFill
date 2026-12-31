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
      <SafetyHeader mode="stale" mtmText="+₹1,24,850.50" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Feed Paused · 3.4s" unackedAlerts={4} staleAgeSec="3.4s" />
      <div className="flex w-full">
        <SidebarNav activeRoute="live" collapsed={false} actionBadge={4} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex flex-col gap-1">
            <div className="flex items-center gap-2">
              <div className="py-[2px] px-2 rounded-xs bg-[#F59E0B2E] border border-solid [border-color:#F59E0B]">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-warn-text">
                  01.2 · EDGE CASES &amp; WARNINGS
                </span>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-muted text-sm/tight">
                Every degraded &amp; alternate Home state stacked cleanly for review
              </span>
            </div>
            <span className="font-['Inter',system-ui] text-[22px] font-bold tracking-tight inline-block leading-7 text-text-primary">
              Home — Edge Cases, Warnings &amp; Degraded States
            </span>
          </div>
          <ToastBanner tone="stale" title="LIVE DATA PAUSED — RECONNECTING (3.4s)" message="Prices stopped ticking at 14:42:14 IST. Profit figures are dimmed and new entries are locked until fresh quotes resume. Emergency Stop still works." actionLabel="Retry Feed Now" />
          <div className="flex flex-col p-4 rounded-md gap-[10px] bg-bg-surface border border-solid [border-color:#F59E0B]">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-[#FDE68A]">
                Case A · Live Feed Paused (3.4s Gap &amp; Dimmed KPIs)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                Entries Blocked · Exits Open
              </span>
            </div>
            <div className="flex gap-[10px]">
              <KpiMetricTile label={'TODAY\'S P&L'} value="+₹1,24,850" delta="3.4s" subtext="Last quote 14:42:14 IST" tone="warn" stale={true} />
              <KpiMetricTile label="USED MARGIN" value="₹17,35,000" delta="3.4s" subtext="Broker snapshot still valid" tone="warn" stale={true} />
              <KpiMetricTile label="NET DELTA" value="+142" delta="3.4s" subtext="Paused until quote ticks" tone="warn" stale={true} />
              <KpiMetricTile label="FEED HEALTH" value="RECONNECTING" delta="Try #2" subtext="Auto retry every 1.5s" tone="warn" />
            </div>
            <svg width="1100" height="110" viewBox="0 0 1100 110" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '110px', flexShrink: 0 }}>
              <rect x="0" y="0" width="1100" height="110" rx="6" fill="#0E1014" stroke="#1C2029" />
              <line x1="20" y1="55" x2="1080" y2="55" stroke="#1C2029" />
              <path d="M24 84 L120 76 L220 68 L320 58 L420 48 L520 50 L620 34 L720 38" fill="none" stroke="#10B981" strokeWidth="2.4" strokeLinecap="round" />
              <rect x="720" y="14" width="356" height="82" rx="4" fill="rgb(245 158 11 / 8%)" stroke="#F59E0B" strokeDasharray="5 4" />
              <line x1="720" y1="38" x2="1070" y2="38" stroke="#F59E0B" strokeWidth="2" strokeDasharray="6 5" />
              <circle cx="720" cy="38" r="5" fill="#F59E0B" />
              <text x="742" y="60" fontSize="11" fontWeight="700" fontFamily="JetBrains Mono" fill="#FDE68A">{"FLATLINE GAP · 3.4s WITHOUT LIVE TICKS"}</text>
              <text x="742" y="78" fontSize="10" fontFamily="Inter" fill="#A0A8B8">{"Never draws fake interpolated prices — new entries pause automatically"}</text>
            </svg>
          </div>
          <div className="flex gap-[14px]">
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-paper">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-info-text">
                  Case B · Paper Practice Mode
                </span>
                <div className="py-[2px] px-2 rounded-[calc(infinity*1px)] bg-paper">
                  <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-white">
                    ZERO REAL MONEY
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#CBD5E1]">
                Entire screen border shifts cobalt blue so you can never mistake practice fills for real money. Real broker orders stay physically locked off.
              </span>
              <div className="flex gap-[10px]">
                <KpiMetricTile label={'SIMULATED P&L'} value="+₹48,320" delta="+1.93%" subtext="Includes ₹1,180 mock fees" tone="paper" />
                <KpiMetricTile label="FILL QUALITY" value="REAL QUOTES" delta="LIVE" subtext="Delayed 0ms market book" tone="paper" />
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Case C · Before Market Opens (08:45 IST)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  30m to NSE Open
                </span>
              </div>
              <div className="flex flex-col gap-[6px]">
                <div className="flex items-center justify-between py-[7px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-[#10B98152]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-primary">
                    1. Zerodha · Stocks daily login
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                    DONE · 08:32 IST
                  </span>
                </div>
                <div className="flex items-center justify-between py-[7px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-[#10B98152]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-primary">
                    2. Dhan · F&amp;O daily login
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                    DONE · 08:34 IST
                  </span>
                </div>
                <div className="flex items-center justify-between py-[7px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#F59E0B]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-primary">
                    3. Fyers · Commodities daily login
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-warn-text">
                    NEEDED · Click to sign in
                  </span>
                </div>
                <div className="flex items-center justify-between py-[7px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#F59E0B]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-primary">
                    4. Morning broker balance &amp; 50:50 check
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-warn-text">
                    WAITING FOR FYERS
                  </span>
                </div>
              </div>
              <svg width="520" height="44" viewBox="0 0 520 44" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '44px', flexShrink: 0 }}>
                <rect x="0" y="14" width="520" height="10" rx="5" fill="#181B22" />
                <rect x="20" y="14" width="60" height="10" rx="5" fill="#3B82F6" />
                <rect x="90" y="14" width="210" height="10" rx="5" fill="#10B981" />
                <rect x="300" y="14" width="190" height="10" rx="5" fill="#F59E0B" style={{ opacity: '0.65' }} />
                <text x="12" y="38" fontSize="9" fontFamily="JetBrains Mono" fill="#93C5FD">{"08:45 Prep"}</text>
                <text x="108" y="38" fontSize="9" fontFamily="JetBrains Mono" fill="#6EE7B7">{"09:15–15:30 NSE / F&O"}</text>
                <text x="328" y="38" fontSize="9" fontFamily="JetBrains Mono" fill="#FCD34D">{"17:00–23:30 MCX Evening"}</text>
              </svg>
            </div>
          </div>
          <div className="flex gap-[14px]">
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-dashed [border-color:#F59E0B]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-[#FDE68A]">
                  Case D · Broker Balance Outdated (&gt;30s)
                </span>
                <div className="py-[2px] px-2 rounded-[calc(infinity*1px)] bg-[#F59E0B33] border border-solid [border-color:#F59E0B]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-[#FDE68A]">
                    NEW ENTRIES BLOCKED
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#CBD5E1]">
                Zerodha · Stocks cash balance was last verified 46 seconds ago. Until a fresh balance arrives, new RELIANCE entries pause automatically so you never breach peak margin or the 50:50 cash rule.
              </span>
              <div className="flex justify-between py-[10px] px-3 rounded-sm bg-bg-elevated">
                <span className="font-['JetBrains_Mono',system-ui] inline-block [text-underline-position:from-font] [text-decoration:line-through_1px] text-text-muted text-sm/tight">
                  Free Margin: ₹2,13,000
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-warn-text">
                  OUTDATED 46s · Retrying...
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-[#F43F5E73]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] [color:#FDA4AF]">
                  Case E · Single Broker Degraded Fallback
                </span>
                <div className="py-[2px] px-2 rounded-[calc(infinity*1px)] bg-[#F43F5E33] border border-solid border-loss">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 [color:#FDA4AF]">
                    FYERS SLOW
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#CBD5E1]">
                Only Fyers · Commodities is experiencing slow responses (1.8s reply time). Zerodha · Stocks and Dhan · F&amp;O keep running normally with no interruption. Because brokers are segment-locked, orders never cross-route.
              </span>
              <ToastBanner tone="warn" title="FYERS RESPONSE SLOW — COMMODITIES PROTECTED" message="New GOLDM entries paused until reply speed returns below 400ms. Existing stop-loss orders remain live at MCX." actionLabel="Check Fyers" />
            </div>
          </div>
          <div className="flex items-center justify-between pt-[14px] border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · 01.2 Home Edge Cases, Warnings &amp; Degraded States · Plain-English Recovery
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              M5 Max · 128 GB · Auto-Tuned · ~15 GB/yr live · ~29 GB 5-yr · 3 Brokers
            </span>
          </div>
          <div className="flex flex-col w-full gap-[10px]">
            <InfoCallout tone="partial" title="PARTIAL DATA — 2 OF 3 BROKERS LIVE" message="Dhan and Zerodha margins are verified and fresh. Fyers commodity balance is still catching up after a brief reset — numbers below show confirmed brokers only." actionLabel="Refresh Fyers" />
            <SkeletonBlock variant="partial_inline" label="Syncing Fyers commodity balance… (2 of 3 brokers confirmed)" />
          </div>
        </div>
      </div>
    </div>
  );
}
