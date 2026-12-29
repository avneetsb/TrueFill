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
      <SafetyHeader mode="live" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={3} />
      <div className="flex w-full">
        <SidebarNav activeRoute="action-center" actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
                  Approvals &amp; Alerts
                </span>
                <StatusBadge variant="warn" label="3 WAITING" compact={false} />
                <StatusBadge variant="ok" label="BROKERS SYNCED 4s AGO" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-base/normal">
                Review proposed real-money trades, inspect live broker funds, and manage alerts before anything goes to an exchange.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-surface border border-solid border-border-subtle">
                <svg width="13" height="13" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '13px', height: '13px', flexShrink: 0 }}>
                  <path d="M8 2.5V8L11.5 10" fill="none" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
                  <circle cx="8" cy="8" r="6" fill="none" stroke="#A0A8B8" strokeWidth="1.4" />
                </svg>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#C8D0DC]">
                  Updated 14:22:08 IST
                </span>
              </div>
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Mark Alerts Read
                </span>
              </div>
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Notification Rules
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="WAITING APPROVALS" value="3" delta="1 expiring soon" subtext={'NIFTY F&O · RELIANCE · GOLDM'} tone="warn" importance="primary" infoHint={true} />
            <KpiMetricTile label="PROPOSED RISK TOTAL" value="₹18,450" delta="0.74% of equity" subtext="Checked against daily ₹35,000 cap" tone="live" />
            <KpiMetricTile label="FREE BROKER MARGIN" value="₹11,42,800" delta="Fetched 4s ago" subtext="Zerodha · Dhan · Fyers combined" tone="profit" />
            <KpiMetricTile label="UNREAD (24H)" value="7" delta="1 urg · 2 act" subtext="Telegram + phone push active" tone="neutral" />
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col w-[420px] shrink-0 p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Alerts by Priority (Last 24h)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    18 total · 7 still unread · Auto-grouped
                  </span>
                </div>
                <StatusBadge variant="neutral" label="24H" compact={true} dot={false} />
              </div>
              <div className="flex items-center gap-5">
                <svg width="144" height="144" viewBox="0 0 144 144" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '144px', height: '144px' }}>
                  <circle cx="72" cy="72" r="52" fill="none" stroke="#1C2029" strokeWidth="18" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#F43F5E" strokeWidth="18" strokeDasharray="36 291" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#F59E0B" strokeWidth="18" strokeDasharray="73 254" strokeDashoffset="-36" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#3B82F6" strokeWidth="18" strokeDasharray="127 200" strokeDashoffset="-109" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#10B981" strokeWidth="18" strokeDasharray="91 236" strokeDashoffset="-236" />
                  <text x="72" y="68" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="24" fontWeight="700" fill="#F3F5F8">{"18"}</text>
                  <text x="72" y="86" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"ALERTS"}</text>
                </svg>
                <div className="flex flex-col grow basis-[0%] gap-[10px]">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="shrink-0 rounded-xs bg-loss size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] text-sm font-semibold leading-[15px] inline-block text-text-primary">
                          Urgent
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] leading-[13px] inline-block text-text-muted">
                          Act now
                        </span>
                      </div>
                    </div>
                    <div className="flex items-baseline gap-[5px]">
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                        2
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                        11%
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="shrink-0 rounded-xs [background-color:#F59E0B] size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] text-sm font-semibold leading-[15px] inline-block text-text-primary">
                          Action Needed
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] leading-[13px] inline-block text-text-muted">
                          Review trade
                        </span>
                      </div>
                    </div>
                    <div className="flex items-baseline gap-[5px]">
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                        4
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                        22%
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="shrink-0 rounded-xs [background-color:#3B82F6] size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] text-sm font-semibold leading-[15px] inline-block text-text-primary">
                          Heads-Up
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] leading-[13px] inline-block text-text-muted">
                          FYI only
                        </span>
                      </div>
                    </div>
                    <div className="flex items-baseline gap-[5px]">
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                        7
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                        39%
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="shrink-0 rounded-xs [background-color:#10B981] size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] text-sm font-semibold leading-[15px] inline-block text-text-primary">
                          Daily Summary
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] leading-[13px] inline-block text-text-muted">
                          Digests
                        </span>
                      </div>
                    </div>
                    <div className="flex items-baseline gap-[5px]">
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                        5
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                        28%
                      </span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Hourly Alerts Activity (IST)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Peak at 14:00 IST during afternoon index move · Quiet hours 23:30–08:15
                  </span>
                </div>
                <div className="flex items-center gap-3">
                  <div className="flex items-center gap-[5px]">
                    <div className="rounded-xs shrink-0 bg-loss size-2" />
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Urgent
                    </span>
                  </div>
                  <div className="flex items-center gap-[5px]">
                    <div className="rounded-xs shrink-0 [background-color:#F59E0B] size-2" />
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Action
                    </span>
                  </div>
                  <div className="flex items-center gap-[5px]">
                    <div className="rounded-xs shrink-0 [background-color:#3B82F6] size-2" />
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Heads-Up
                    </span>
                  </div>
                </div>
              </div>
              <svg width="690" height="150" viewBox="0 0 690 150" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '690px', height: '150px', flexShrink: 0 }}>
                <line x1="32" y1="20" x2="676" y2="20" stroke="#1C2029" />
                <line x1="32" y1="55" x2="676" y2="55" stroke="#1C2029" />
                <line x1="32" y1="90" x2="676" y2="90" stroke="#1C2029" />
                <line x1="32" y1="125" x2="676" y2="125" stroke="#232730" />
                <text x="24" y="24" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"6"}</text>
                <text x="24" y="59" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"4"}</text>
                <text x="24" y="94" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"2"}</text>
                <text x="24" y="129" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"0"}</text>
                <g>
                  <rect x="36" y="90" width="32" height="35" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <rect x="36" y="72" width="32" height="18" rx="3" fill="#F59E0B" style={{ opacity: '0.92' }} />
                  <text x="52" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"09:00"}</text>
                </g>
                <g>
                  <rect x="96" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <text x="112" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"10:00"}</text>
                </g>
                <g>
                  <rect x="156" y="90" width="32" height="35" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <text x="172" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"11:00"}</text>
                </g>
                <g>
                  <rect x="216" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <rect x="216" y="89" width="32" height="18" rx="3" fill="#F59E0B" style={{ opacity: '0.92' }} />
                  <text x="232" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"12:00"}</text>
                </g>
                <g>
                  <rect x="276" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <rect x="276" y="89" width="32" height="18" rx="3" fill="#F59E0B" style={{ opacity: '0.92' }} />
                  <rect x="276" y="71" width="32" height="18" rx="3" fill="#F43F5E" />
                  <text x="292" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"13:00"}</text>
                </g>
                <g>
                  <rect x="336" y="90" width="32" height="35" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <rect x="336" y="55" width="32" height="35" rx="3" fill="#F59E0B" style={{ opacity: '0.92' }} />
                  <rect x="336" y="37" width="32" height="18" rx="3" fill="#F43F5E" />
                  <text x="352" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"14:00"}</text>
                </g>
                <g>
                  <rect x="396" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <text x="412" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"15:00"}</text>
                </g>
                <g>
                  <rect x="456" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <text x="472" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"17:00"}</text>
                </g>
                <g>
                  <rect x="516" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <rect x="516" y="89" width="32" height="18" rx="3" fill="#F59E0B" style={{ opacity: '0.92' }} />
                  <text x="532" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"19:00"}</text>
                </g>
                <g>
                  <rect x="576" y="107" width="32" height="18" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <text x="592" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"21:00"}</text>
                </g>
                <g>
                  <rect x="634" y="113" width="32" height="12" rx="3" fill="#3B82F6" style={{ opacity: '0.85' }} />
                  <text x="650" y="142" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"23:00"}</text>
                </g>
              </svg>
            </div>
          </div>
          <div className="flex flex-col w-full gap-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                  Pending Approvals (3)
                </span>
                <StatusBadge variant="warn" label="HUMAN YES REQUIRED" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Every real-money entry requires your confirmation + 6-Digit Phone Code (Authenticator App).
              </span>
            </div>
            <div className="flex flex-col w-full rounded-md overflow-clip min-h-[0px] bg-bg-surface border border-solid border-[#D97706]">
              <div className="flex items-center justify-between py-[14px] px-[18px] gap-3 bg-[#F59E0B14] border-b border-b-solid border-b-border-subtle">
                <div className="flex items-center gap-3">
                  <div className="flex items-center justify-center rounded-sm shrink-0 bg-[#F59E0B2E] border border-solid border-[#D97706] size-7">
                    <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                      <path d="M4 6L8 10L12 6" fill="none" stroke="#FCD34D" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                  </div>
                  <div className="flex flex-col gap-[3px]">
                    <div className="flex items-center gap-2">
                      <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                        NIFTY 24,500 Iron Condor · Sell 2 Lots (150 qty)
                      </span>
                      <StatusBadge variant="live" label={'DHAN · F&O · TOP-20 MIS'} compact={true} />
                      <StatusBadge variant="warn" label="EXPANDED" compact={true} dot={false} />
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Weekly expiry Thu 25 Apr · Strategy: Range Income v4 · Proposed at 14:19:42 IST
                    </span>
                  </div>
                </div>
                <div className="flex items-center shrink-0 gap-[14px]">
                  <div className="flex items-center gap-2">
                    <svg width="40" height="40" viewBox="0 0 40 40" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '40px', height: '40px', flexShrink: 0 }}>
                      <circle cx="20" cy="20" r="16" fill="none" stroke="#232730" strokeWidth="3.5" />
                      <circle cx="20" cy="20" r="16" transform="rotate(-90 20 20)" fill="none" stroke="#F59E0B" strokeWidth="3.5" strokeLinecap="round" strokeDasharray="62 101" />
                      <text x="20" y="23.5" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fontWeight="700" fill="#FCD34D">{"1:48"}</text>
                    </svg>
                    <div className="flex flex-col">
                      <span className="font-['Inter',system-ui] text-[10px] font-semibold inline-block leading-3 text-warn-text">
                        EXPIRES IN
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        108s left
                      </span>
                    </div>
                  </div>
                </div>
              </div>
              <div className="flex flex-col p-[18px] gap-4">
                <div className="flex w-full gap-[14px]">
                  <div className="flex flex-col grow basis-[0%] py-3 px-[14px] rounded-md gap-2 bg-bg-elevated border border-solid border-border-subtle">
                    <div className="flex items-center justify-between">
                      <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.05em] inline-block leading-[14px] text-info-text">
                        LIVE BROKER CASH CHECK (DHAN · F&amp;O)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                        Fetched 4s ago
                      </span>
                    </div>
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Cash Available
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                        ₹4,85,200
                      </span>
                    </div>
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Pledged Collateral (after 10% haircut)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-[#C8D0DC] text-sm/tight">
                        ₹4,12,000
                      </span>
                    </div>
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Already Used Margin
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                        ₹2,64,500
                      </span>
                    </div>
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Free Margin Right Now
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#10B981] text-sm/tight">
                        ₹6,32,700
                      </span>
                    </div>
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Required Capital + 2.5× Safety Buffer
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-profit-text text-sm/tight">
                        ₹2,18,000 (PASS)
                      </span>
                    </div>
                  </div>
                  <div className="flex flex-col grow basis-[0%] py-3 px-[14px] rounded-md gap-[10px] bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.05em] inline-block leading-[14px] text-text-primary">
                      EXACT RUPEE RISK VS REWARD
                    </span>
                    <svg width="480" height="62" viewBox="0 0 480 62" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '480px', height: '62px', flexShrink: 0 }}>
                      <text x="0" y="14" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FDA4AF">{"Max Loss: -₹9,600"}</text>
                      <text x="480" y="14" textAnchor="end" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#6EE7B7">{"Max Gain: +₹14,200"}</text>
                      <rect x="0" y="24" width="480" height="16" rx="8" fill="#1C2029" />
                      <rect x="0" y="24" width="194" height="16" rx="8" fill="#F43F5E" style={{ opacity: '0.85' }} />
                      <rect x="200" y="24" width="280" height="16" rx="8" fill="#10B981" style={{ opacity: '0.9' }} />
                      <line x1="197" y1="19" x2="197" y2="46" stroke="#F3F5F8" strokeWidth="2" />
                      <text x="197" y="58" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Break-even: 24,210 – 24,790"}</text>
                    </svg>
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Reward / Risk: <span className="text-text-primary font-['JetBrains_Mono',system-ui] font-bold">1.48 : 1</span>
                      </span>
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Auto Stop-Loss: <span className="[color:#FDA4AF] font-['JetBrains_Mono',system-ui] font-bold">-₹9,600</span>
                      </span>
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Est. Fees + STT: <span className="text-text-primary font-['JetBrains_Mono',system-ui] font-bold">₹412</span>
                      </span>
                    </div>
                  </div>
                </div>
                <div className="flex items-start py-3 px-[14px] rounded-md gap-[10px] bg-[#1D4ED81A] border border-solid border-[#3B82F652]">
                  <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', marginTop: '2px', display: 'inline-block', width: '16px', height: '16px' }}>
                    <circle cx="8" cy="8" r="6.5" fill="none" stroke="#60A5FA" strokeWidth="1.4" />
                    <path d="M8 7V11.2M8 4.8V5" fill="none" stroke="#60A5FA" strokeWidth="1.6" strokeLinecap="round" />
                  </svg>
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-info-text text-sm/tight">
                      What this means in plain English
                    </span>
                    <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#E2E8F0]">
                      You earn up to ₹14,200 intraday if NIFTY stays between 24,210 and 24,790 by 15:05 IST auto-flat. Protective wing options cap worst-case loss at ₹9,600 (zero overnight carry). Dhan keeps ₹4,14,700 free margin afterwards.
                    </span>
                  </div>
                </div>
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <StatusBadge variant="ok" label="11/11 SAFETY CHECKS PASSED" compact={true} />
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                      Uses offline 30s rolling code · Never SMS OTP
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="py-2 px-[14px] rounded-sm bg-[#F43F5E24] border border-solid border-[#F43F5E73]">
                      <span className="font-['Inter',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                        Reject
                      </span>
                    </div>
                    <div className="py-2 px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                      <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                        Reduce Size
                      </span>
                    </div>
                    <div className="py-2 px-4 rounded-sm [background-color:#10B981] border border-solid border-profit-text">
                      <span className="font-['Inter',system-ui] font-bold inline-block text-[#052E1C] text-sm/tight">
                        Approve w/ 6-Digit Phone Code
                      </span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between py-[14px] px-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center gap-3">
                <div className="flex items-center justify-center rounded-sm shrink-0 bg-bg-elevated border border-solid border-border-subtle size-7">
                  <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                    <path d="M6 4L10 8L6 12" fill="none" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                </div>
                <div className="flex flex-col gap-[3px]">
                  <div className="flex items-center gap-2">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      RELIANCE · Buy 120 Shares (Mean Reversion Entry)
                    </span>
                    <StatusBadge variant="info" label="ZERODHA · STOCKS · TOP-20 MIS" compact={true} />
                  </div>
                  <span className="font-['Inter',system-ui] inline-block text-text-muted text-sm/tight">
                    Cash delivery swing · Stop ₹2,812 · Target ₹2,990 · Proposed 14:15:10 IST
                  </span>
                </div>
              </div>
              <div className="flex items-center shrink-0 gap-4">
                <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                  -₹5,400 risk
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                  ₹3,42,840 required
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                  6:12 left
                </span>
                <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Review
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between py-[14px] px-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center gap-3">
                <div className="flex items-center justify-center rounded-sm shrink-0 bg-bg-elevated border border-solid border-border-subtle size-7">
                  <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                    <path d="M6 4L10 8L6 12" fill="none" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                </div>
                <div className="flex flex-col gap-[3px]">
                  <div className="flex items-center gap-2">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      GOLDM Mini · Sell 1 Lot Protective Call Spread
                    </span>
                    <StatusBadge variant="paper" label="FYERS · COMMODITIES · TOP-20 MIS" compact={true} />
                  </div>
                  <span className="font-['Inter',system-ui] inline-block text-text-muted text-sm/tight">
                    MCX evening session · Expiry 05 May · Proposed 14:08:55 IST
                  </span>
                </div>
              </div>
              <div className="flex items-center shrink-0 gap-4">
                <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                  -₹3,450 risk
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                  ₹84,200 required
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                  11:40 left
                </span>
                <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Review
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full rounded-md overflow-clip bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between py-[14px] px-[18px] border-b border-b-solid border-b-border-subtle">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Full Alert Feed
                </span>
                <StatusBadge variant="neutral" label="18 TODAY" compact={true} dot={false} />
              </div>
              <div className="flex gap-[6px]">
                <div className="py-[5px] px-[10px] rounded-sm bg-[#1D4ED838] border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                    All (18)
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    Urgent (2)
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    Action Needed (4)
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    Heads-Up (7)
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    Daily Summary (5)
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
              <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide w-[92px] inline-block shrink-0 leading-3 text-text-muted">
                TIME (IST)
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide w-[126px] inline-block shrink-0 leading-3 text-text-muted">
                PRIORITY
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide grow basis-[0%] inline-block leading-3 text-text-muted">
                WHAT HAPPENED (PLAIN ENGLISH)
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide w-[145px] inline-block shrink-0 leading-3 text-text-muted">
                BROKER / CHANNEL
              </span>
              <span className="text-right font-['Inter',system-ui] text-[10px] font-semibold tracking-wide w-[88px] inline-block shrink-0 leading-3 text-text-muted">
                MUTE
              </span>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                14:19:42
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="warn" label="Action Needed" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                NIFTY 24,500 Iron Condor needs approval before 14:24 IST
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Dhan · F&amp;O
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 justify-end p-[2px] rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                14:15:10
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="warn" label="Action Needed" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                RELIANCE 120 shares ready for entry review (cash delivery)
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Zerodha · Stocks
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 justify-end p-[2px] rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                14:04:18
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="danger" label="Urgent" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                Market volatility jumped +14% in 10 minutes — auto-widened check ran
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                All Brokers
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 justify-end p-[2px] rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                13:48:05
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="info" label="Heads-Up" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                Daily profit passed ₹1,00,000 (+4.0%) across active trades
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Telegram + App
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 justify-end p-[2px] rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                13:12:30
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="danger" label="Urgent" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                External webhook blocked: unknown secret key &amp; wrong broker rule
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Security Guard
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 justify-end p-[2px] rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                11:45:00
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="info" label="Heads-Up" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                Dhan cash cushion steady at 54.2% (above 50% exchange rule)
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Dhan · F&amp;O
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 p-[2px] rounded-[calc(infinity*1px)] shrink-0 bg-border-subtle">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                09:15:02
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="ok" label="Daily Summary" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                Morning broker funds synced · 11/11 safety checks green
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                All Brokers
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 justify-end p-[2px] rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-[11px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)]">
              <span className="font-['JetBrains_Mono',system-ui] w-[92px] inline-block shrink-0 text-text-secondary text-sm/tight">
                08:40:11
              </span>
              <div className="w-[126px] shrink-0">
                <StatusBadge variant="ok" label="Daily Summary" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-[12.5px] grow basis-[0%] inline-block [line-height:16px] text-[#E2E8F0]">
                Pre-market price history &amp; rules ledger synced cleanly (Top-20 × 3 brokers)
              </span>
              <span className="font-['Inter',system-ui] w-[145px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Daily Tasks
              </span>
              <div className="w-[88px] flex justify-end shrink-0">
                <div className="flex items-center w-[38px] h-5 p-[2px] rounded-[calc(infinity*1px)] shrink-0 bg-border-subtle">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-white size-4" />
                </div>
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[48%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                Showing 8 of 19 alerts · Scrollable
              </span>
            </div>
          </div>
          <div className="flex flex-col p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Completed Approvals History (Today)
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Every decision permanently recorded with IST timestamp, broker reply, and rupee outcome
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                4 Approved · 1 Reduced · 1 Rejected · 1 Expired
              </span>
            </div>
            <svg width="1100" height="122" viewBox="0 0 1100 122" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1100px', height: '122px', flexShrink: 0 }}>
              <line x1="60" y1="54" x2="1040" y2="54" stroke="#232730" strokeWidth="3" strokeLinecap="round" />
              <g>
                <text x="90" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"09:22"}</text>
                <circle cx="90" cy="54" r="9" fill="#121418" stroke="#10B981" strokeWidth="3.5" />
                <text x="90" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"TCS Buy 60"}</text>
                <text x="90" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#10B981">{"Approved · +₹4,120"}</text>
              </g>
              <g>
                <text x="248" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"10:05"}</text>
                <circle cx="248" cy="54" r="9" fill="#121418" stroke="#10B981" strokeWidth="3.5" />
                <text x="248" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"NIFTY Put Sprd"}</text>
                <text x="248" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#10B981">{"Approved · +₹8,650"}</text>
              </g>
              <g>
                <text x="406" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"10:48"}</text>
                <circle cx="406" cy="54" r="9" fill="#121418" stroke="#3B82F6" strokeWidth="3.5" />
                <text x="406" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"SILVERM Hedge"}</text>
                <text x="406" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#3B82F6">{"Reduced 2→1 lot"}</text>
              </g>
              <g>
                <text x="564" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"11:30"}</text>
                <circle cx="564" cy="54" r="9" fill="#121418" stroke="#F43F5E" strokeWidth="3.5" />
                <text x="564" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"INFY Swing"}</text>
                <text x="564" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#F43F5E">{"Rejected (Event risk)"}</text>
              </g>
              <g>
                <text x="722" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"12:18"}</text>
                <circle cx="722" cy="54" r="9" fill="#121418" stroke="#10B981" strokeWidth="3.5" />
                <text x="722" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"CRUDEOIL Mini"}</text>
                <text x="722" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#10B981">{"Approved · +₹2,980"}</text>
              </g>
              <g>
                <text x="880" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"13:52"}</text>
                <circle cx="880" cy="54" r="9" fill="#121418" stroke="#6E7788" strokeWidth="3.5" />
                <text x="880" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"BANKNIFTY Sprd"}</text>
                <text x="880" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Expired (Price moved)"}</text>
              </g>
              <g>
                <text x="1020" y="30" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"14:19"}</text>
                <circle cx="1020" cy="54" r="9" fill="#121418" stroke="#F59E0B" strokeWidth="3.5" />
                <text x="1020" y="84" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"NIFTY Condor"}</text>
                <text x="1020" y="102" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#F59E0B">{"Waiting now"}</text>
              </g>
            </svg>
          </div>
          <div className="flex items-center justify-between pt-[14px] border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · Single-host on M5 Max · 128 GB · Auto-Tuned · Brokers: Zerodha · Stocks · Dhan · F&amp;O · Fyers · Commodities
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              All timestamps IST · 6-Digit Phone Code (Authenticator App) · Never SMS OTP
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
