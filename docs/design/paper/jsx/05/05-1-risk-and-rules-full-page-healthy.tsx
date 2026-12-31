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
      <SafetyHeader mode="live" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={3} />
      <div className="flex w-full">
        <SidebarNav activeRoute="rms" actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  Risk &amp; Rules
                </span>
                <StatusBadge variant="ok" label="11/11 SAFETY CHECKS PASSED" />
                <StatusBadge variant="ok" label="FUNDS FETCHED 4s AGO" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-base/normal">
                Live cash, pledged collateral, haircuts, stress-test losses, and all 11 SEBI pre-trade safety rules across your 3 segment-locked brokers.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="py-2 px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  What-If Simulator
                </span>
              </div>
              <div className="py-2 px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Tighten Limits (Instant)
                </span>
              </div>
              <div className="py-2 px-3 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Fee &amp; Lot Log
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="COMBINED FREE MARGIN" value="₹11,42,800" delta="Fetched 4s ago" subtext="Total capital ₹25,00,000 · 3 brokers" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="CASH : COLLATERAL SPLIT" value="54.2% : 45.8%" delta="Above 50% rule" subtext="Exchange safe cushion active" tone="profit" />
            <KpiMetricTile label="DAILY LOSS USED" value="₹6,240 / ₹35,000" delta="17.8% of cap" subtext="₹28,760 headroom left today" tone="neutral" />
            <KpiMetricTile label="ACTIVE SYMBOLS" value="<= 52 Active" delta="Top-20 per broker" subtext="RELIANCE · NIFTY · GOLDM" tone="paper" />
          </div>
          <div className="flex flex-col w-full gap-3">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                Live Capital by Broker (3 Segment-Locked Accounts)
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Top-20 MIS queue per broker · Pre-market live capital fetched at 08:45 IST
              </span>
            </div>
            <div className="flex w-full gap-[14px]">
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      Zerodha · Stocks
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                      RELIANCE (Top-20 EQ MIS)
                    </span>
                  </div>
                  <StatusBadge variant="ok" label="4s AGO" compact={true} />
                </div>
                <div className="flex items-center gap-[14px]">
                  <svg width="88" height="88" viewBox="0 0 88 88" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '88px', height: '88px' }}>
                    <circle cx="44" cy="44" r="36" fill="none" stroke="#1C2029" strokeWidth="10" />
                    <circle cx="44" cy="44" r="36" transform="rotate(-90 44 44)" fill="none" stroke="#3B82F6" strokeWidth="10" strokeLinecap="round" strokeDasharray="98 130" />
                    <text x="44" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#F3F5F8">{"58.2%"}</text>
                    <text x="44" y="54" textAnchor="middle" fontFamily="Inter" fontSize="9" fill="#6E7788">{"CASH"}</text>
                  </svg>
                  <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-1">
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Cash
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        ₹4,20,000
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Collateral
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                        ₹2,60,000
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Haircut
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                        -₹26,000 (10%)
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Used
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                        ₹2,98,400
                      </span>
                    </div>
                    <div className="flex justify-between pt-[3px] border-t border-t-solid border-t-border-subtle">
                      <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                        Free Margin
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-sm/tight">
                        ₹3,55,600
                      </span>
                    </div>
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      50:50 Cash Rule Split
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      58.2% Cash · 41.8% Collateral
                    </span>
                  </div>
                  <div className="flex h-[7px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                    <div className="w-[58.2%] h-[7px] [background-color:#10B981]" />
                    <div className="w-[41.8%] h-[7px] [background-color:#3B82F6]" />
                    <div className="w-[2px] h-[7px] shrink-0 bg-white" />
                  </div>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      Dhan · F&amp;O
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                      NIFTY (Top-20 F&amp;O MIS)
                    </span>
                  </div>
                  <StatusBadge variant="ok" label="4s AGO" compact={true} />
                </div>
                <div className="flex items-center gap-[14px]">
                  <svg width="88" height="88" viewBox="0 0 88 88" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '88px', height: '88px' }}>
                    <circle cx="44" cy="44" r="36" fill="none" stroke="#1C2029" strokeWidth="10" />
                    <circle cx="44" cy="44" r="36" transform="rotate(-90 44 44)" fill="none" stroke="#10B981" strokeWidth="10" strokeLinecap="round" strokeDasharray="67 161" />
                    <text x="44" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#F3F5F8">{"54.2%"}</text>
                    <text x="44" y="54" textAnchor="middle" fontFamily="Inter" fontSize="9" fill="#6E7788">{"CASH"}</text>
                  </svg>
                  <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-1">
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Cash
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        ₹4,85,200
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Collateral
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                        ₹4,57,800
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Haircut
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                        -₹45,800 (10%)
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Used
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                        ₹2,64,500
                      </span>
                    </div>
                    <div className="flex justify-between pt-[3px] border-t border-t-solid border-t-border-subtle">
                      <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                        Free Margin
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-sm/tight">
                        ₹6,32,700
                      </span>
                    </div>
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      50:50 Cash Rule Split
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      54.2% Cash · 45.8% Collateral
                    </span>
                  </div>
                  <div className="flex h-[7px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                    <div className="w-[54.2%] h-[7px] [background-color:#10B981]" />
                    <div className="w-[45.8%] h-[7px] [background-color:#3B82F6]" />
                    <div className="w-[2px] h-[7px] shrink-0 bg-white" />
                  </div>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      Fyers · Commodities
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                      GOLDM (Top-20 MCX MIS)
                    </span>
                  </div>
                  <StatusBadge variant="ok" label="4s AGO" compact={true} />
                </div>
                <div className="flex items-center gap-[14px]">
                  <svg width="88" height="88" viewBox="0 0 88 88" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '88px', height: '88px' }}>
                    <circle cx="44" cy="44" r="36" fill="none" stroke="#1C2029" strokeWidth="10" />
                    <circle cx="44" cy="44" r="36" transform="rotate(-90 44 44)" fill="none" stroke="#F59E0B" strokeWidth="10" strokeLinecap="round" strokeDasharray="84 144" />
                    <text x="44" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#F3F5F8">{"66.2%"}</text>
                    <text x="44" y="54" textAnchor="middle" fontFamily="Inter" fontSize="9" fill="#6E7788">{"CASH"}</text>
                  </svg>
                  <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-1">
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Cash
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        ₹1,62,000
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Collateral
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                        ₹92,000
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Haircut
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                        -₹9,200 (10%)
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Used
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                        ₹90,300
                      </span>
                    </div>
                    <div className="flex justify-between pt-[3px] border-t border-t-solid border-t-border-subtle">
                      <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                        Free Margin
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-sm/tight">
                        ₹1,54,500
                      </span>
                    </div>
                  </div>
                </div>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      50:50 Cash Rule Split
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      66.2% Cash · 33.8% Collateral
                    </span>
                  </div>
                  <div className="flex h-[7px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-bg-active">
                    <div className="w-[66.2%] h-[7px] [background-color:#10B981]" />
                    <div className="w-[33.8%] h-[7px] [background-color:#3B82F6]" />
                    <div className="w-[2px] h-[7px] shrink-0 bg-white" />
                  </div>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Stress-Test Matrix (Estimated Rupee Gain / Loss)
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Market move (-10% to +10%) × Volatility swing (-20% to +20%) · Worst cell -₹48,200 stays inside your safety buffer
                </span>
              </div>
              <StatusBadge variant="ok" label="2.5× BUFFER HOLDS" compact={true} />
            </div>
            <svg width="1104" height="246" viewBox="0 0 1104 246" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1104px', height: '246px', flexShrink: 0 }}>
              <text x="86" y="24" textAnchor="end" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"VOL \\ SPOT"}</text>
              <text x="166" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"-10%"}</text>
              <text x="308" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"-5%"}</text>
              <text x="450" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"-2%"}</text>
              <text x="592" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"0%"}</text>
              <text x="734" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"+2%"}</text>
              <text x="876" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"+5%"}</text>
              <text x="1018" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"+10%"}</text>
              <g>
                <text x="86" y="58" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="600" fill="#A0A8B8">{"+20% Vol"}</text>
                <g>
                  <rect x="100" y="36" width="134" height="34" rx="6" fill="rgb(190 18 60 / 52%)" stroke="#1C2029" />
                  <text x="167" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFE4E6">{"-₹48.2k"}</text>
                </g>
                <g>
                  <rect x="242" y="36" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="309" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹24.6k"}</text>
                </g>
                <g>
                  <rect x="384" y="36" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="451" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹11.4k"}</text>
                </g>
                <g>
                  <rect x="526" y="36" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="593" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹8.2k"}</text>
                </g>
                <g>
                  <rect x="668" y="36" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="735" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹6.1k"}</text>
                </g>
                <g>
                  <rect x="810" y="36" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="877" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹19.8k"}</text>
                </g>
                <g>
                  <rect x="952" y="36" width="134" height="34" rx="6" fill="rgb(190 18 60 / 52%)" stroke="#1C2029" />
                  <text x="1019" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFE4E6">{"-₹41.5k"}</text>
                </g>
              </g>
              <g>
                <text x="86" y="98" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="600" fill="#A0A8B8">{"+10% Vol"}</text>
                <g>
                  <rect x="100" y="76" width="134" height="34" rx="6" fill="rgb(190 18 60 / 52%)" stroke="#1C2029" />
                  <text x="167" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFE4E6">{"-₹39.4k"}</text>
                </g>
                <g>
                  <rect x="242" y="76" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="309" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹18.2k"}</text>
                </g>
                <g>
                  <rect x="384" y="76" width="134" height="34" rx="6" fill="rgb(190 18 60 / 52%)" stroke="#1C2029" />
                  <text x="451" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFE4E6">{"-₹4.8k"}</text>
                </g>
                <g>
                  <rect x="526" y="76" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="593" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹1.9k"}</text>
                </g>
                <g>
                  <rect x="668" y="76" width="134" height="34" rx="6" fill="rgb(16 185 129 / 16%)" stroke="#1C2029" />
                  <text x="735" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹0.8k"}</text>
                </g>
                <g>
                  <rect x="810" y="76" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="877" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹12.4k"}</text>
                </g>
                <g>
                  <rect x="952" y="76" width="134" height="34" rx="6" fill="rgb(190 18 60 / 52%)" stroke="#1C2029" />
                  <text x="1019" y="98" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFE4E6">{"-₹34.0k"}</text>
                </g>
              </g>
              <g>
                <text x="86" y="138" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="600" fill="#A0A8B8">{"0% (Now)"}</text>
                <g>
                  <rect x="100" y="116" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="167" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹28.8k"}</text>
                </g>
                <g>
                  <rect x="242" y="116" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="309" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹9.4k"}</text>
                </g>
                <g>
                  <rect x="384" y="116" width="134" height="34" rx="6" fill="rgb(16 185 129 / 16%)" stroke="#1C2029" />
                  <text x="451" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹6.2k"}</text>
                </g>
                <g>
                  <rect x="526" y="116" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#F3F5F8" strokeWidth="2" />
                  <text x="593" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹14.2k"}</text>
                </g>
                <g>
                  <rect x="668" y="116" width="134" height="34" rx="6" fill="rgb(16 185 129 / 16%)" stroke="#1C2029" />
                  <text x="735" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹8.1k"}</text>
                </g>
                <g>
                  <rect x="810" y="116" width="134" height="34" rx="6" fill="rgb(190 18 60 / 52%)" stroke="#1C2029" />
                  <text x="877" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFE4E6">{"-₹4.2k"}</text>
                </g>
                <g>
                  <rect x="952" y="116" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="1019" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹24.8k"}</text>
                </g>
              </g>
              <g>
                <text x="86" y="178" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="600" fill="#A0A8B8">{"-10% Vol"}</text>
                <g>
                  <rect x="100" y="156" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="167" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹21.0k"}</text>
                </g>
                <g>
                  <rect x="242" y="156" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="309" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹2.8k"}</text>
                </g>
                <g>
                  <rect x="384" y="156" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="451" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹11.8k"}</text>
                </g>
                <g>
                  <rect x="526" y="156" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="593" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹19.4k"}</text>
                </g>
                <g>
                  <rect x="668" y="156" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="735" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹13.2k"}</text>
                </g>
                <g>
                  <rect x="810" y="156" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="877" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹1.4k"}</text>
                </g>
                <g>
                  <rect x="952" y="156" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="1019" y="178" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹16.5k"}</text>
                </g>
              </g>
              <g>
                <text x="86" y="218" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="600" fill="#A0A8B8">{"-20% Vol"}</text>
                <g>
                  <rect x="100" y="196" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="167" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹15.2k"}</text>
                </g>
                <g>
                  <rect x="242" y="196" width="134" height="34" rx="6" fill="rgb(16 185 129 / 16%)" stroke="#1C2029" />
                  <text x="309" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹3.1k"}</text>
                </g>
                <g>
                  <rect x="384" y="196" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="451" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹16.4k"}</text>
                </g>
                <g>
                  <rect x="526" y="196" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="593" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹24.0k"}</text>
                </g>
                <g>
                  <rect x="668" y="196" width="134" height="34" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#1C2029" />
                  <text x="735" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹17.8k"}</text>
                </g>
                <g>
                  <rect x="810" y="196" width="134" height="34" rx="6" fill="rgb(16 185 129 / 16%)" stroke="#1C2029" />
                  <text x="877" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#A7F3D0">{"+₹6.8k"}</text>
                </g>
                <g>
                  <rect x="952" y="196" width="134" height="34" rx="6" fill="rgb(244 63 94 / 20%)" stroke="#1C2029" />
                  <text x="1019" y="218" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FDA4AF">{"-₹11.2k"}</text>
                </g>
              </g>
            </svg>
            <div className="flex justify-end w-full pt-1">
              <TooltipPopover title={'-4% Gap & +20% Fear Shock'} accent="warn" arrow="top" metricLabel="Est. Loss" metricValue="-₹2,18,500" secondaryLabel="Cash Left" secondaryValue="₹4,65,200" description="Stays safely inside your 2× emergency cushion without forced broker exits." timestamp="Stress scenario · Live margin" width={264} />
            </div>
          </div>
          <div className="flex flex-col w-full rounded-md overflow-clip bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between py-[14px] px-[18px] border-b border-b-solid border-b-border-subtle">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Complete 11-Item SEBI Pre-Trade Safety Checklist
                </span>
                <StatusBadge variant="ok" label="11 / 11 GREEN" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Every single trade passes all 11 checks automatically before reaching your broker
              </span>
            </div>
            <div className="flex items-center py-2 px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-7 inline-block shrink-0 leading-3 text-text-muted">
                #
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[215px] inline-block shrink-0 leading-3 text-text-muted">
                SAFETY RULE
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[145px] inline-block shrink-0 leading-3 text-text-muted">
                RIGHT NOW
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[140px] inline-block shrink-0 leading-3 text-text-muted">
                YOUR LIMIT
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-semibold grow basis-[0%] inline-block leading-3 text-text-muted">
                WHAT THIS MEANS
              </span>
              <span className="text-right font-['Inter',system-ui] text-[10px] font-semibold w-[76px] inline-block shrink-0 leading-3 text-text-muted">
                STATUS
              </span>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                01
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Live Cash Cushion (50:50)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                54.2% Cash
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                ≥ 50.0% Cash
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Keeps enough cash so brokers never charge penalty interest.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                02
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Daily Loss Limit
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                ₹6,240 used
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                Max ₹35,000
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Stops all new trades if today drops to this rupee loss.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                03
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Single-Trade Risk Cap
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                ₹9,600 max
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                Max ₹12,500
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                No single trade can take a big bite out of your account.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                04
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Order Rate Limit (Per Sec)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                1 order/sec
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                ≤ 8 orders/sec
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Prevents runaway loops and stays well under exchange rules.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                05
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Symbol Price Band Guard
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                0.18% away
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                ≤ 2.0% band
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Rejects freak-price limit orders caused by bad quotes.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                06
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Duplicate Order Protection
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                0 duplicates
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                Strict unique
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Ensures a flaky click or retry never doubles your position.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                07
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Fresh Broker Balance (&lt;30s)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                4s ago
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                ≤ 30s old
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Blocks entries if cash figures haven’t refreshed recently.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                08
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Exchange Ban-List Check
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                Clear (0 hits)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                &lt; 95% OI limit
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Blocks new trades in stocks banned by the exchange today.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 bg-bg-surface border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                09
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Top-20 Ranked Ideas / Broker
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                3 / 3 slots
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                1 per broker
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Zerodha Stocks, Dhan F&amp;O, Fyers MCX stay cleanly isolated.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 [background-color:var(--color-bg-chrome)] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                10
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                2.5× Safety Margin Buffer
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                2.9× covered
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                ≥ 2.5× free
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Extra breathing room if margins spike suddenly.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-[9px] px-[18px] gap-3 bg-bg-surface">
              <span className="font-['JetBrains_Mono',system-ui] text-xs w-7 inline-block shrink-0 leading-[14px] text-text-muted">
                11
              </span>
              <span className="font-['Inter',system-ui] font-semibold w-[215px] inline-block shrink-0 text-text-primary text-sm/tight">
                Static IP &amp; Broker Login Valid
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-profit-text">
                Verified 08:45
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] w-[140px] inline-block shrink-0 leading-[14px] text-text-secondary">
                Daily login
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                Matches registered exchange login session and approved IP.
              </span>
              <div className="w-[76px] flex justify-end shrink-0">
                <StatusBadge variant="ok" label="PASS" compact={true} />
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[82%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                11 of 11 checks · Sticky header
              </span>
            </div>
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col w-[470px] shrink-0 p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                Daily Loss Cap Gauge &amp; Drawdown Slider
              </span>
              <svg width="430" height="144" viewBox="0 0 430 144" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '430px', height: '144px', flexShrink: 0 }}>
                <path d="M95 124 A 120 120 0 0 1 335 124" fill="none" stroke="#1C2029" strokeWidth="18" strokeLinecap="round" />
                <path d="M95 124 A 120 120 0 0 1 142 36" fill="none" stroke="#10B981" strokeWidth="18" strokeLinecap="round" />
                <text x="215" y="96" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="24" fontWeight="700" fill="#F3F5F8">{"17.8%"}</text>
                <text x="215" y="116" textAnchor="middle" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"₹6,240 used of ₹35,000 daily cap"}</text>
                <text x="76" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"₹0"}</text>
                <text x="354" y="138" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#FDA4AF">{"₹35k"}</text>
              </svg>
              <div className="flex flex-col gap-[6px]">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-text-secondary">
                    Monthly Max Drawdown Brake
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-[#60A5FA] text-sm/tight">
                    -3.0% (₹75,000)
                  </span>
                </div>
                <div className="flex h-2 w-full rounded-[calc(infinity*1px)] shrink-0 bg-bg-active">
                  <div className="w-[38%] h-2 rounded-[calc(infinity*1px)] [background-color:#3B82F6]" />
                </div>
                <span className="font-['Inter',system-ui] text-[10.5px] inline-block leading-[14px] text-text-muted">
                  Lowering this slider is instant. Raising it needs your 6-Digit Phone Code (Authenticator App).
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                Upcoming Exchange Holidays &amp; Rule Notices
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                TrueFill adjusts expiry &amp; margin checks automatically before each date
              </span>
              <svg width="610" height="104" viewBox="0 0 610 104" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '610px', height: '104px', flexShrink: 0 }}>
                <line x1="40" y1="42" x2="570" y2="42" stroke="#232730" strokeWidth="3" strokeLinecap="round" />
                <g>
                  <text x="65" y="22" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"25 Apr"}</text>
                  <circle cx="65" cy="42" r="8" fill="#121418" stroke="#3B82F6" strokeWidth="3" />
                  <text x="65" y="70" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"NIFTY Weekly"}</text>
                  <text x="65" y="88" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#3B82F6">{"Expiry 15:30"}</text>
                </g>
                <g>
                  <text x="215" y="22" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"01 May"}</text>
                  <circle cx="215" cy="42" r="8" fill="#121418" stroke="#F59E0B" strokeWidth="3" />
                  <text x="215" y="70" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"Maharashtra Day"}</text>
                  <text x="215" y="88" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#F59E0B">{"NSE/MCX Morn Closed"}</text>
                </g>
                <g>
                  <text x="375" y="22" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"05 May"}</text>
                  <circle cx="375" cy="42" r="8" fill="#121418" stroke="#10B981" strokeWidth="3" />
                  <text x="375" y="70" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"GOLDM Expiry"}</text>
                  <text x="375" y="88" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#10B981">{"Fyers roll alert"}</text>
                </g>
                <g>
                  <text x="535" y="22" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"15 May"}</text>
                  <circle cx="535" cy="42" r="8" fill="#121418" stroke="#93C5FD" strokeWidth="3" />
                  <text x="535" y="70" textAnchor="middle" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"Margin Refresh"}</text>
                  <text x="535" y="88" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#93C5FD">{"Quarterly check"}</text>
                </g>
              </svg>
            </div>
          </div>
          <div className="flex flex-col w-full py-4 px-[18px] rounded-md gap-3 bg-bg-surface border-t-2 [border-top-color:var(--color-profit)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold leading-[18px] inline-block text-text-primary">
                  Execution Protection &amp; Bad-Fill Safety Guards
                </span>
                <span className="font-['Inter',system-ui] text-xs leading-[15px] inline-block text-text-secondary">
                  Protects every open trade from internet drops, wide spreads, partial fills, freak prices, and excessive order chatter.
                </span>
              </div>
              <div className="flex items-center py-1 px-[10px] rounded-sm gap-[6px] bg-profit-tint border border-solid border-profit-border">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-profit-text">
                  ALL 7 GUARDS ACTIVE
                </span>
              </div>
            </div>
            <div className="flex w-full gap-2">
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  EXCHANGE BACKUP STOP
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:var(--color-profit)] text-sm/tight">
                  100% Covered
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  PRICE COLLAR (NO MKT)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:var(--color-profit)] text-sm/tight">
                  Active · SEBI OK
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  ORDER-TO-TRADE RATIO
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  4.2:1 (Cap 35:1)
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  PARTIAL-FILL CHASE
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-info-text text-sm/tight">
                  Max 3 Steps
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  CLOCK SYNC
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:var(--color-profit)] text-sm/tight">
                  4 ms OK
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  SLIPPAGE CIRCUIT
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:var(--color-profit)] text-sm/tight">
                  Normal (1.1×)
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[9px] px-[10px] rounded-sm gap-[3px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[9px] font-semibold inline-block leading-3 text-text-muted">
                  DISCONNECT SURVIVAL
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:var(--color-profit)] text-sm/tight">
                  Ready
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between pt-[14px] border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · Single-host on M5 Max · 128 GB · Auto-Tuned · Live funds checked every 4 seconds
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              11/11 SEBI pre-trade checks active · 6-Digit Phone Code (Authenticator App)
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
