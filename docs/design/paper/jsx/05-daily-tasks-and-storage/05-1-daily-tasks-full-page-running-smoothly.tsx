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
        <SidebarNav activeRoute="jobs" actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  Daily Tasks &amp; Storage
                </span>
                <StatusBadge variant="ok" label="RUNNING SMOOTHLY" />
                <StatusBadge variant="info" label="62× COMPRESSION" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-base/normal">
                Automated morning-to-night checklists and ultra-lean Mac storage keeping 8+ years of clean market history on a 256 GB SSD.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="py-2 px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Hardware Speed Test
                </span>
              </div>
              <div className="py-2 px-3 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Cleanup Preview
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="YEARLY STORAGE" value="~15 GB/yr" delta="62× smaller" subtext="11.8 GB prices · 2.0 GB summaries" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="TRACKED SYMBOLS" value="Top-20 × 3" delta="Tier-B >180d aged" subtext="Compact summary after 6 months" tone="paper" />
            <KpiMetricTile label="DAILY TASKS TODAY" value="14 / 16 Done" delta="2 scheduled" subtext="Next run: 23:30 IST backup" tone="profit" />
            <KpiMetricTile label="THIS MACHINE" value="M5 Max · 128 GB" delta="Auto-Tuned" subtext="8+ yrs (256 GB) · 16+ yrs (512 GB)" tone="neutral" />
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col w-[470px] shrink-0 p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex justify-between items-center">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Annual Storage Breakdown (~15 GB/yr live · ~29 GB 5-yr)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Ultra-lean design · Tax records stay safe forever
                  </span>
                </div>
                <StatusBadge variant="ok" label="LEAN" compact={true} dot={false} />
              </div>
              <div className="flex items-center gap-[18px]">
                <svg width="144" height="144" viewBox="0 0 144 144" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '144px', height: '144px' }}>
                  <circle cx="72" cy="72" r="52" fill="none" stroke="#1C2029" strokeWidth="18" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#3B82F6" strokeWidth="18" strokeDasharray="244 83" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#10B981" strokeWidth="18" strokeDasharray="46 281" strokeDashoffset="-244" />
                  <circle cx="72" cy="72" r="52" transform="rotate(-90 72 72)" fill="none" stroke="#F59E0B" strokeWidth="18" strokeDasharray="34 293" strokeDashoffset="-290" />
                  <text x="72" y="68" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="18" fontWeight="700" fill="#F3F5F8">{"~14"}</text>
                  <text x="72" y="84" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"GB / YEAR"}</text>
                </svg>
                <div className="flex flex-col grow basis-[0%] gap-[9px]">
                  <div className="flex justify-between items-center gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 [background-color:#3B82F6] size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                          Price History
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                          Top-20 × 3 Brokers
                        </span>
                      </div>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                      ~11.8 GB/yr
                    </span>
                  </div>
                  <div className="flex justify-between items-center gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 [background-color:#10B981] size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                          Compact Summaries
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                          Aged &gt;180d Tier-B
                        </span>
                      </div>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                      ~2.0 GB/yr
                    </span>
                  </div>
                  <div className="flex justify-between items-center gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 bg-info-text size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                          Permanent Records (Tax · Journal · Analytics)
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                          Kept permanently
                        </span>
                      </div>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                      &lt; 120 MB/yr
                    </span>
                  </div>
                  <div className="flex justify-between items-center gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 [background-color:#F59E0B] size-2" />
                      <div className="flex flex-col">
                        <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                          Search Cache
                        </span>
                        <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                          90d losing-trial cleanup
                        </span>
                      </div>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                      2–16 GB cap
                    </span>
                  </div>
                </div>
              </div>
            </div>
            <div className="flex flex-col justify-between grow basis-[0%] p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex flex-col gap-1">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Compression Efficiency &amp; SSD Longevity
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Raw market feeds shrink 62× smaller automatically without losing price precision or tax records
                </span>
              </div>
              <div className="flex flex-col gap-[10px]">
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-text-secondary">
                      Uncompressed Raw Feed (1 year)
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] inline-block leading-[14px] [color:#FDA4AF]">
                      ~880 GB/yr
                    </span>
                  </div>
                  <div className="h-[14px] w-full rounded-sm overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                    <div className="w-full h-[14px] opacity-72 bg-loss" />
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-profit-text">
                      TrueFill Ultra-Lean Storage (62× smaller)
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] [color:#10B981]">
                      ~15 GB/yr live
                    </span>
                  </div>
                  <div className="h-[14px] w-full rounded-sm overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                    <div className="w-[5%] h-[14px] [background-color:#10B981]" />
                  </div>
                </div>
              </div>
              <div className="flex gap-[10px]">
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-md gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    256 GB Mac SSD
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    8+ Years
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    Comfortable headroom
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-md gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    512 GB Mac SSD
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    16+ Years
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    Full decade local
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-md gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Raw Temp Buffer
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    7d / 14d / 30d
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    Auto-trims oldest
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full rounded-md overflow-clip bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between py-[14px] px-[18px] border-b border-b-solid border-b-border-subtle">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                Per-Symbol Annual Storage (Top-20 Intraday Universe / Broker · &lt;= 52 Active)
              </span>
              <StatusBadge variant="info" label="TIER-B >180d COMPACT SUMMARY" compact={true} />
            </div>
            <div className="flex py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-sidebar inline-block shrink-0 leading-3 text-text-muted">
                SYMBOL GROUP
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[150px] inline-block shrink-0 leading-3 text-text-muted">
                BROKER
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                PRICE HISTORY
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                SUMMARIES
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[120px] inline-block shrink-0 leading-3 text-text-muted">
                ANNUAL TOTAL
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold grow basis-[0%] inline-block leading-3 text-text-muted">
                AGING POLICY
              </span>
            </div>
            <div className="flex items-center py-[10px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-sidebar inline-block shrink-0 leading-[14px] text-text-primary">
                NIFTY · BANKNIFTY · FINNIFTY
              </span>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Dhan · F&amp;O
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-info-text text-sm/tight">
                4.7 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                0.6 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold w-[120px] inline-block shrink-0 text-text-primary text-sm/tight">
                5.3 GB/yr
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Full detail kept (Top Index F&amp;O)
              </span>
            </div>
            <div className="flex items-center py-[10px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-sidebar inline-block shrink-0 leading-[14px] text-text-primary">
                RELIANCE · TCS · HDFCBANK · INFY
              </span>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Zerodha · Stocks
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-info-text text-sm/tight">
                2.5 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                0.4 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold w-[120px] inline-block shrink-0 text-text-primary text-sm/tight">
                2.9 GB/yr
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Full detail kept (Core Stocks)
              </span>
            </div>
            <div className="flex items-center py-[10px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-sidebar inline-block shrink-0 leading-[14px] text-text-primary">
                ICICIBANK · SBIN · ITC · LT
              </span>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Zerodha · Stocks
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-info-text text-sm/tight">
                1.6 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                0.3 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold w-[120px] inline-block shrink-0 text-text-primary text-sm/tight">
                1.9 GB/yr
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Full detail kept (Core Stocks)
              </span>
            </div>
            <div className="flex items-center py-[10px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-sidebar inline-block shrink-0 leading-[14px] text-text-primary">
                GOLDM (MCX Active Commodity)
              </span>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                Fyers · MCX
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-info-text text-sm/tight">
                1.4 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                0.2 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold w-[120px] inline-block shrink-0 text-text-primary text-sm/tight">
                1.6 GB/yr
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Full detail kept (Evening session)
              </span>
            </div>
            <div className="flex items-center py-[10px] px-[18px] gap-3 bg-bg-surface">
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-sidebar inline-block shrink-0 leading-[14px] text-text-primary">
                30 Watchlist Backup Symbols
              </span>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                All 3 Brokers
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-info-text text-sm/tight">
                1.6 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                0.5 GB
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold w-[120px] inline-block shrink-0 text-text-primary text-sm/tight">
                2.1 GB/yr
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Ages to compact summary after 180d
              </span>
            </div>
          </div>
          <div className="flex flex-col p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex justify-between items-center">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Daily Task Schedule Gantt (08:30 → 23:45 IST)
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Green = Completed · Blue = Running/Scheduled · Light tasks run silently while markets trade
                </span>
              </div>
              <StatusBadge variant="ok" label="14 / 16 DONE" compact={true} />
            </div>
            <svg width="1104" height="196" viewBox="0 0 1104 196" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1104px', height: '196px', flexShrink: 0 }}>
              <g>
                <line x1="180" y1="24" x2="180" y2="176" stroke="#1C2029" />
                <text x="180" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"08:30"}</text>
              </g>
              <g>
                <line x1="330" y1="24" x2="330" y2="176" stroke="#1C2029" />
                <text x="330" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"11:00"}</text>
              </g>
              <g>
                <line x1="480" y1="24" x2="480" y2="176" stroke="#1C2029" />
                <text x="480" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"13:30"}</text>
              </g>
              <g>
                <line x1="630" y1="24" x2="630" y2="176" stroke="#1C2029" />
                <text x="630" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"15:30"}</text>
              </g>
              <g>
                <line x1="780" y1="24" x2="780" y2="176" stroke="#1C2029" />
                <text x="780" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"18:00"}</text>
              </g>
              <g>
                <line x1="930" y1="24" x2="930" y2="176" stroke="#1C2029" />
                <text x="930" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"21:00"}</text>
              </g>
              <g>
                <line x1="1080" y1="24" x2="1080" y2="176" stroke="#1C2029" />
                <text x="1080" y="16" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"23:45"}</text>
              </g>
              <g>
                <text x="168" y="49" textAnchor="end" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#C8D0DC">{"Pre-Market Sync"}</text>
                <rect x="182" y="34" width="68" height="22" rx="5" fill="#10B981" style={{ opacity: '0.88', width: '88px' }} />
                <text x="190" y="48.5" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#05131E">{"08:30–08:55"}</text>
              </g>
              <g>
                <text x="168" y="77" textAnchor="end" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#C8D0DC">{"Broker Fund Checks"}</text>
                <rect x="245" y="62" width="410" height="22" rx="5" fill="#10B981" style={{ opacity: '0.88' }} />
                <text x="253" y="76.5" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#05131E">{"09:15–15:30 (every 4s)"}</text>
              </g>
              <g>
                <text x="168" y="105" textAnchor="end" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#C8D0DC">{"MCX Evening Session"}</text>
                <rect x="645" y="90" width="300" height="22" rx="5" fill="#10B981" style={{ opacity: '0.88' }} />
                <text x="653" y="104.5" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#05131E">{"16:30–23:30 active"}</text>
              </g>
              <g>
                <text x="168" y="133" textAnchor="end" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#C8D0DC">{"Compress & Tax Pack"}</text>
                <rect x="680" y="118" width="96" height="22" rx="5" fill="#10B981" style={{ opacity: '0.88' }} />
                <text x="688" y="132.5" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#05131E">{"16:00–16:45"}</text>
              </g>
              <g>
                <text x="168" y="161" textAnchor="end" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#C8D0DC">{"Nightly Backup & Trim"}</text>
                <rect x="968" y="146" width="112" height="22" rx="5" fill="#3B82F6" style={{ opacity: '0.88' }} />
                <text x="976" y="160.5" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#05131E">{"23:30–23:45 next"}</text>
              </g>
            </svg>
          </div>
          <div className="flex flex-col w-full rounded-md overflow-clip bg-bg-surface border border-solid border-border-subtle">
            <div className="flex justify-between items-center py-[14px] px-[18px] border-b border-b-solid border-b-border-subtle">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                Full 16-Task Daily Checklist (1 Row Expanded)
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Click any row to inspect duration, retry safety &amp; plain-English purpose
              </span>
            </div>
            <div className="flex flex-col py-[14px] px-[18px] gap-[10px] bg-[#1D4ED814] border-b border-b-solid [border-bottom-color:#3B82F6]">
              <div className="flex justify-between items-center">
                <div className="flex items-center gap-[10px]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                    #12
                  </span>
                  <span className="font-['Inter',system-ui] text-[13.5px] font-bold inline-block leading-[18px] text-text-primary">
                    Compress Today’s Price History (62× Lean Pack)
                  </span>
                  <StatusBadge variant="ok" label="DONE · EXPANDED" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] inline-block leading-[14px] text-profit-text">
                  16:04 IST · 38s · 0 retries
                </span>
              </div>
              <div className="flex gap-3">
                <div className="flex flex-col grow basis-[0%] py-2 px-[10px] rounded-sm gap-[2px] bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Duration
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                    38 seconds
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-2 px-[10px] rounded-sm gap-[2px] bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Last Run
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                    Today 16:04:12 IST
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-2 px-[10px] rounded-sm gap-[2px] bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Space Saved
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                    3.1 GB → 50 MB
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-2 px-[10px] rounded-sm gap-[2px] bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Retry Count
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-text-primary">
                    0 / 3
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-[#E2E8F0]">
                What this means: Packs today’s ticks for Top-20 ranked ideas/broker into lean summaries so a 256 GB Mac holds 5+ years inside the 45 GB cap. Tax logs (&lt; 50 MB/yr) are never compressed away.
              </span>
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #01
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Verify Host Hardware (M5 Max · 128 GB)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                08:30 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #02
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Check Broker Login Sessions (Zerodha / Dhan / Fyers)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                08:35 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #03
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Download NSE/MCX Exchange Holidays &amp; Ban List
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                08:38 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #04
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Sync Pre-Market Opening Funds &amp; Haircuts
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                08:45 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #05
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Run 11-Item Pre-Trade Safety Check
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                09:00 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #06
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Verify Option Chain &amp; Top-20 Conviction Queues (3/3)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                09:10 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #07
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Monitor Live Broker Balances (Every 4s)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                09:15 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #08
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Mid-Day Margin &amp; Volatility Cushion Check
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                12:30 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #09
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Equity &amp; F&amp;O Market Close Summary
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                15:32 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #10
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Match Broker Contract Notes &amp; Fill Prices
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                15:45 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #11
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Update FY Tax &amp; ITR Ledger (&lt;50 MB/yr tax)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                15:55 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #13
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Age Tier-B Watchlist (&gt;180d) to Compact Summary
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                16:15 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #14
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Verify MCX Evening GOLDM Session Sync
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                17:00 IST
              </span>
              <StatusBadge variant="ok" label="DONE" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #15
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Trim Raw Temp Buffer (7d) &amp; Losing Trials (90d)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                23:30 IST
              </span>
              <StatusBadge variant="info" label="SCHEDULED" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 bg-bg-surface">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-8 inline-block shrink-0 leading-[14px] text-text-muted">
                #16
              </span>
              <span className="font-['Inter',system-ui] grow basis-[0%] inline-block text-[#E2E8F0] text-sm/tight">
                Nightly Encrypted Backup Snapshot Check
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                23:45 IST
              </span>
              <StatusBadge variant="info" label="SCHEDULED" compact={true} />
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[66%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                16 daily jobs · Scrollable log
              </span>
            </div>
          </div>
          <div className="flex flex-col w-full py-4 px-[18px] rounded-md gap-3 bg-bg-surface border-t-2 [border-top-color:var(--color-paper-bright)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold leading-[18px] inline-block text-text-primary">
                  Segregated Broker Feed Lanes &amp; Smart Disk Aging
                </span>
                <span className="font-['Inter',system-ui] text-xs leading-[15px] inline-block text-text-secondary">
                  Separate connections protect live trading; outer strikes (&gt;90d) and cold files (&gt;180d) compress automatically (~15 GB/yr live).
                </span>
              </div>
              <div className="flex items-center py-1 px-[10px] rounded-sm gap-[6px] bg-info-tint border border-solid border-info-border">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  8+ YRS / 256 GB · 16+ YRS / 512 GB
                </span>
              </div>
            </div>
            <div className="flex w-full gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                  FAST TRADE FEED
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  3/3 Active · 0 Drops
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Dedicated live &amp; order sockets
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold inline-block leading-3 text-info-text">
                  BACKUP WATCH FEED
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  &lt; 50 ms Failover
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Cross-broker standby quotes
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-body">
                  HISTORY RECORDER
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  Sheds First · 62× Pack
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  12 active + 30 backup chains
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold inline-block leading-3 text-warn-text">
                  OFF-PEAK FETCH
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  Z≤2 · D≤3 · F≤4 /sec
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Auto-pauses on reconnect
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between pt-[14px] border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · Single-host on M5 Max · 128 GB · Auto-Tuned · ~15 GB/yr live / ~29 GB 5-yr
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              8+ yrs on 256 GB SSD · 16+ yrs on 512 GB SSD · Tax logs permanent
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
