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

function DateRangePicker({
  label = 'Date Range (IST)',
  rangeText = '01 Nov — 30 Nov 2026',
  activePreset = '30d',
  open = false,
  showHolidayDots = true, style,
}: {
  label?: string;
  rangeText?: string;
  activePreset?: 'today' | '7d' | '30d' | 'fy' | 'custom';
  open?: boolean;
  showHolidayDots?: boolean;
} & { style?: React.CSSProperties }) {
  const presets = [
    { id: 'today', label: 'Today' },
    { id: '7d', label: '7D' },
    { id: '30d', label: '30D' },
    { id: 'fy', label: 'FY 25-26' },
  ];
  const weeks = [
    ['', '', '', '', '', '', '1'],
    ['2', '3', '4', '5', '6', '7', '8'],
    ['9', '10', '11', '12', '13', '14', '15'],
    ['16', '17', '18', '19', '20', '21', '22'],
    ['23', '24', '25', '26', '27', '28', '29'],
  ];
  const holidays = ['5', '24'];
  return (
    <div layer-name="Date range picker" style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0, ...style }}>
      {label && (
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>
          {label}
        </span>
      )}
      <div
        layer-name="Date picker trigger"
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: 8,
          height: 34,
          padding: '0 10px',
          borderRadius: 6,
          backgroundColor: 'var(--color-bg-elevated)',
          border: `1px solid ${open ? 'var(--color-border-focus)' : 'var(--color-border-subtle)'}`,
          boxShadow: open ? '0 0 0 2px rgba(59,130,246,0.25)' : 'none',
          width: 'fit-content',
        }}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
          <rect x="2" y="3.5" width="12" height="10.5" rx="2" stroke="#93C5FD" strokeWidth="1.4" />
          <path d="M2 6.8H14M5.5 2V4.5M10.5 2V4.5" stroke="#93C5FD" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-primary)', whiteSpace: 'nowrap' }}>
          {rangeText}
        </span>
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
          <path d="M4 6L8 10L12 6" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </div>
      {open && (
        <div
          layer-name="Date picker popover"
          style={{
            display: 'flex',
            flexDirection: 'row',
            width: 344,
            borderRadius: 12,
            backgroundColor: 'var(--color-bg-elevated)',
            border: '1px solid var(--color-border-strong)',
            overflow: 'hidden',
          }}
        >
          <div style={{ display: 'flex', flexDirection: 'column', width: 92, padding: 10, gap: 4, backgroundColor: 'var(--color-bg-chrome)', borderRight: '1px solid var(--color-border-subtle)' }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, color: 'var(--color-text-muted)', letterSpacing: '0.06em', padding: '2px 6px' }}>
              PRESETS
            </span>
            {presets.map((p) => {
              const active = p.id === activePreset;
              return (
                <div
                  key={p.id}
                  style={{
                    padding: '6px 8px',
                    borderRadius: 6,
                    backgroundColor: active ? 'var(--color-info-tint)' : 'transparent',
                    border: `1px solid ${active ? 'var(--color-info-border)' : 'transparent'}`,
                  }}
                >
                  <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: active ? 700 : 500, color: active ? 'var(--color-info-text)' : 'var(--color-text-secondary)' }}>
                    {p.label}
                  </span>
                </div>
              );
            })}
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', flex: 1, padding: 12, gap: 8 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, color: 'var(--color-text-primary)' }}>
                November 2026
              </span>
              <div style={{ display: 'flex', gap: 4 }}>
                <div style={{ width: 22, height: 22, borderRadius: 6, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
                  <svg width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M7.5 2.5L4 6L7.5 9.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg>
                </div>
                <div style={{ width: 22, height: 22, borderRadius: 6, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
                  <svg width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M4.5 2.5L8 6L4.5 9.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg>
                </div>
              </div>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              {['M', 'T', 'W', 'T', 'F', 'S', 'S'].map((d, i) => (
                <div key={i} style={{ width: 28, display: 'flex', justifyContent: 'center' }}>
                  <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)' }}>{d}</span>
                </div>
              ))}
            </div>
            {weeks.map((wk, wi) => (
              <div key={wi} style={{ display: 'flex', justifyContent: 'space-between' }}>
                {wk.map((day, di) => {
                  const num = Number(day);
                  const isEdge = day === '9' || day === '26';
                  const inBand = num > 9 && num < 26;
                  const isHol = showHolidayDots && holidays.includes(day);
                  return (
                    <div
                      key={di}
                      style={{
                        width: 28,
                        height: 26,
                        display: 'flex',
                        flexDirection: 'column',
                        alignItems: 'center',
                        justifyContent: 'center',
                        borderRadius: isEdge ? 6 : 4,
                        backgroundColor: isEdge ? 'var(--color-paper)' : inBand ? 'var(--color-info-tint)' : 'transparent',
                        border: day === '18' ? '1px solid var(--color-border-focus)' : '1px solid transparent',
                        gap: 1,
                      }}
                    >
                      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: isEdge ? 700 : 500, color: !day ? 'transparent' : isEdge ? '#FFFFFF' : di >= 5 ? 'var(--color-text-muted)' : 'var(--color-text-body)', lineHeight: '12px' }}>
                        {day || '0'}
                      </span>
                      {isHol && <div style={{ width: 4, height: 4, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />}
                    </div>
                  );
                })}
              </div>
            ))}
            {showHolidayDots && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, paddingTop: 6, borderTop: '1px solid var(--color-border-row)' }}>
                <div style={{ width: 5, height: 5, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>
                  Exchange holiday (excluded from gaps)
                </span>
              </div>
            )}
          </div>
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
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full min-h-[900px]">
        <SidebarNav activeRoute="journal" collapsed={false} actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between w-full gap-4">
            <div className="flex flex-col gap-1">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
                  Trade Journal &amp; Timing Coach
                </span>
                <StatusBadge variant="ok" label="SYNCED WITH 3 BROKERS" compact={true} />
                <StatusBadge variant="info" label="FY 2026–27 · NOV 2026" compact={true} dot={false} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Every filled trade is auto-logged with entry &amp; exit timing checks, exact rupee fees, real slippage, and lessons that feed the next strategy update.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center py-[7px] px-3 rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <svg width="13" height="13" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '13px', height: '13px', flexShrink: 0 }}>
                  <path d="M8 2.5V10.5M4.5 7.5L8 11L11.5 7.5M3 13.5H13" fill="none" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-[#E2E8F0] text-sm/tight">
                  Export CSV / PDF
                </span>
              </div>
              <div className="flex items-center py-[7px] px-3 rounded-sm gap-[6px] bg-paper border border-solid [border-color:#3B82F6]">
                <svg width="13" height="13" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '13px', height: '13px', flexShrink: 0 }}>
                  <path d="M8 3V13M3 8H13" fill="none" stroke="#FFFFFF" strokeWidth="1.6" strokeLinecap="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-white text-sm/tight">
                  Tag Rule Break
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full py-3 px-[14px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between w-full gap-3">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xs font-semibold tracking-wide inline-block leading-[14px] text-text-muted">
                  PERIOD
                </span>
                <div className="flex items-center p-[3px] rounded-sm gap-[2px] bg-bg-canvas border border-solid border-border-subtle">
                  <div className="py-1 px-[10px] rounded-xs">
                    <span className="font-['Inter',system-ui] font-medium inline-block text-text-secondary text-sm/tight">
                      Daily
                    </span>
                  </div>
                  <div className="py-1 px-[10px] rounded-xs">
                    <span className="font-['Inter',system-ui] font-medium inline-block text-text-secondary text-sm/tight">
                      Weekly
                    </span>
                  </div>
                  <div className="py-1 px-[10px] rounded-xs bg-[#1D4ED83D] border border-solid [border-color:#3B82F6]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                      Monthly
                    </span>
                  </div>
                  <div className="py-1 px-[10px] rounded-xs">
                    <span className="font-['Inter',system-ui] font-medium inline-block text-text-secondary text-sm/tight">
                      Yearly
                    </span>
                  </div>
                </div>
                <div className="w-px h-5 shrink-0 bg-border-subtle" />
                <span className="font-['Inter',system-ui] text-xs font-semibold tracking-wide inline-block leading-[14px] text-text-muted">
                  CALENDAR
                </span>
                <div className="flex items-center p-[3px] rounded-sm gap-[2px] bg-bg-canvas border border-solid border-border-subtle">
                  <div className="py-1 px-[10px] rounded-xs bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      Financial Year
                    </span>
                  </div>
                  <div className="py-1 px-[10px] rounded-xs">
                    <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-muted">
                      Calendar Year
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
                  <svg width="12" height="12" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '12px', height: '12px', flexShrink: 0 }}>
                    <rect x="2" y="3.5" width="12" height="10.5" rx="1.5" fill="none" stroke="#A0A8B8" strokeWidth="1.4" />
                    <path d="M2 7H14M5.5 1.8V4.5M10.5 1.8V4.5" fill="none" stroke="#A0A8B8" strokeWidth="1.4" strokeLinecap="round" />
                  </svg>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-medium inline-block leading-[14px] text-[#E2E8F0]">
                    01 Nov – 30 Nov 2026
                  </span>
                </div>
                <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[5px] bg-[#10B9811F] border border-solid border-[#10B98159]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    53 Trades · 3 Brokers
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center w-full gap-2">
              <span className="font-['Inter',system-ui] text-xs font-semibold tracking-wide shrink-0 inline-block leading-[14px] text-text-muted">
                GROUP BY
              </span>
              <div className="flex items-center flex-wrap gap-[6px]">
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-[#3B82F633] border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                    Broker
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-[#3B82F633] border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                    Strategy
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-[#C8D0DC]">
                    Symbol
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
                    Market Mood
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
                    Day
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
                    Hour
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
                    Playbook
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
                    Mistake
                  </span>
                </div>
              </div>
            </div>
            <DateRangePicker label="" rangeText="01 Dec — 28 Dec 2026" activePreset="30d" open={false} showHolidayDots={true} />
          </div>
          <div className="flex w-full gap-[10px]">
            <KpiMetricTile label="NET PROFIT" value="+₹1,24,850" delta="+4.99% mo" subtext="Gross ₹1,58,200 − Drag ₹33,350" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="WIN RATE" value="64.2%" delta="+6.1% vs Oct" subtext="34 wins · 19 losses (53 trades)" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="PROFIT FACTOR" value="2.41" delta="+0.38" subtext="₹2.41 won per ₹1.00 lost" tone="profit" />
            <KpiMetricTile label="ENTRY SCORE" value="84/100" delta="GOOD" subtext="Median fill within 0.8s of signal" tone="paper" />
            <KpiMetricTile label="EXIT SCORE" value="76/100" delta="+18 pts" subtext="Kept 82% of peak move on avg" tone="warn" />
            <KpiMetricTile label="TOTAL DRAG" value="₹33,350" delta="21.1% gross" subtext="Fees ₹7,620 + Slippage ₹25,730" tone="loss" />
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between w-full">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Monthly Calendar P&amp;L Heatmap
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    November 2026 · Net rupees after all fees &amp; slippage · Click any day to zoom
                  </span>
                </div>
                <div className="flex items-center gap-[6px]">
                  <div className="py-[2px] px-[7px] rounded-xs bg-[#10B98129] border border-solid border-[#10B98166]">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                      16 Green
                    </span>
                  </div>
                  <div className="py-[2px] px-[7px] rounded-xs bg-[#F43F5E29] border border-solid border-[#F43F5E66]">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 [color:#FDA4AF]">
                      4 Red
                    </span>
                  </div>
                </div>
              </div>
              <svg width="560" height="264" viewBox="0 0 560 264" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '264px', display: 'inline-block', flexShrink: 0 }}>
                <text x="50" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6E7788">{"MON"}</text>
                <text x="148" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6E7788">{"TUE"}</text>
                <text x="246" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6E7788">{"WED"}</text>
                <text x="344" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6E7788">{"THU"}</text>
                <text x="442" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6E7788">{"FRI"}</text>
                <text x="525" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6E7788">{"WEEK"}</text>
                <rect x="4" y="24" width="92" height="42" rx="6" fill="rgb(16 185 129 / 20%)" stroke="rgb(16 185 129 / 45%)" />
                <text x="12" y="37" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"02"}</text>
                <text x="50" y="51" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹6,400"}</text>
                <text x="50" y="61" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="102" y="24" width="92" height="42" rx="6" fill="rgb(16 185 129 / 14%)" stroke="rgb(16 185 129 / 35%)" />
                <text x="110" y="37" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"03"}</text>
                <text x="148" y="51" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹4,150"}</text>
                <text x="148" y="61" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="200" y="24" width="92" height="42" rx="6" fill="rgb(244 63 94 / 18%)" stroke="rgb(244 63 94 / 42%)" />
                <text x="208" y="37" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"04"}</text>
                <text x="246" y="51" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"−₹2,800"}</text>
                <text x="246" y="61" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="298" y="24" width="92" height="42" rx="6" fill="rgb(16 185 129 / 28%)" stroke="rgb(16 185 129 / 58%)" />
                <text x="306" y="37" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"05"}</text>
                <text x="344" y="51" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹9,200"}</text>
                <text x="344" y="61" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="396" y="24" width="92" height="42" rx="6" fill="rgb(16 185 129 / 18%)" stroke="rgb(16 185 129 / 40%)" />
                <text x="404" y="37" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"06"}</text>
                <text x="442" y="51" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹5,300"}</text>
                <text x="442" y="61" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <text x="525" y="49" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹22.3k"}</text>
                <rect x="4" y="72" width="92" height="42" rx="6" fill="rgb(16 185 129 / 34%)" stroke="#10B981" />
                <text x="12" y="85" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"09"}</text>
                <text x="50" y="99" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹11,400"}</text>
                <text x="50" y="109" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="102" y="72" width="92" height="42" rx="6" fill="rgb(244 63 94 / 28%)" stroke="#F43F5E" />
                <text x="110" y="85" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"10"}</text>
                <text x="148" y="99" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FFE4E6">{"−₹5,600"}</text>
                <text x="148" y="109" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="200" y="72" width="92" height="42" rx="6" fill="rgb(16 185 129 / 22%)" stroke="rgb(16 185 129 / 48%)" />
                <text x="208" y="85" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"11"}</text>
                <text x="246" y="99" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹7,800"}</text>
                <text x="246" y="109" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="298" y="72" width="92" height="42" rx="6" fill="rgb(16 185 129 / 14%)" stroke="rgb(16 185 129 / 34%)" />
                <text x="306" y="85" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"12"}</text>
                <text x="344" y="99" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹3,950"}</text>
                <text x="344" y="109" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="396" y="72" width="92" height="42" rx="6" fill="rgb(16 185 129 / 25%)" stroke="rgb(16 185 129 / 52%)" />
                <text x="404" y="85" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"13"}</text>
                <text x="442" y="99" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹8,100"}</text>
                <text x="442" y="109" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <text x="525" y="97" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹25.7k"}</text>
                <rect x="4" y="120" width="92" height="42" rx="6" fill="rgb(16 185 129 / 18%)" stroke="rgb(16 185 129 / 42%)" />
                <text x="12" y="133" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"16"}</text>
                <text x="50" y="147" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹6,250"}</text>
                <text x="50" y="157" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="102" y="120" width="92" height="42" rx="6" fill="rgb(16 185 129 / 38%)" stroke="#10B981" />
                <text x="110" y="133" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"17"}</text>
                <text x="148" y="147" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹14,100"}</text>
                <text x="148" y="157" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"4 trades"}</text>
                <rect x="200" y="120" width="92" height="42" rx="6" fill="rgb(244 63 94 / 22%)" stroke="rgb(244 63 94 / 50%)" />
                <text x="208" y="133" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"18"}</text>
                <text x="246" y="147" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"−₹3,900"}</text>
                <text x="246" y="157" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="298" y="120" width="92" height="42" rx="6" fill="rgb(16 185 129 / 25%)" stroke="rgb(16 185 129 / 52%)" />
                <text x="306" y="133" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"19"}</text>
                <text x="344" y="147" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹8,450"}</text>
                <text x="344" y="157" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="396" y="120" width="92" height="42" rx="6" fill="rgb(244 63 94 / 14%)" stroke="rgb(244 63 94 / 36%)" />
                <text x="404" y="133" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"20"}</text>
                <text x="442" y="147" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"−₹1,800"}</text>
                <text x="442" y="157" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"1 trade"}</text>
                <text x="525" y="145" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹23.1k"}</text>
                <rect x="4" y="168" width="92" height="42" rx="6" fill="rgb(16 185 129 / 18%)" stroke="rgb(16 185 129 / 42%)" />
                <text x="12" y="181" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"23"}</text>
                <text x="50" y="195" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹5,800"}</text>
                <text x="50" y="205" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="102" y="168" width="92" height="42" rx="6" fill="rgb(16 185 129 / 48%)" stroke="#3B82F6" strokeWidth="2" />
                <text x="110" y="181" fontFamily="JetBrains Mono" fontSize="9" fontWeight="700" fill="#DBEAFE">{"24 ★"}</text>
                <text x="148" y="195" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#FFFFFF">{"+₹22,520"}</text>
                <text x="148" y="205" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#DBEAFE">{"3 trades"}</text>
                <rect x="200" y="168" width="92" height="42" rx="6" fill="rgb(16 185 129 / 16%)" stroke="rgb(16 185 129 / 38%)" />
                <text x="208" y="181" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"25"}</text>
                <text x="246" y="195" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹4,930"}</text>
                <text x="246" y="205" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"2 trades"}</text>
                <rect x="298" y="168" width="92" height="42" rx="6" fill="rgb(16 185 129 / 28%)" stroke="rgb(16 185 129 / 58%)" />
                <text x="306" y="181" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"26"}</text>
                <text x="344" y="195" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹9,600"}</text>
                <text x="344" y="205" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"3 trades"}</text>
                <rect x="396" y="168" width="92" height="42" rx="6" fill="rgb(16 185 129 / 32%)" stroke="#10B981" />
                <text x="404" y="181" fontFamily="JetBrains Mono" fontSize="9" fill="#A0A8B8">{"27"}</text>
                <text x="442" y="195" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹11,000"}</text>
                <text x="442" y="205" fontFamily="Inter" fontSize="8.5" textAnchor="middle" fill="#94A3B8">{"4 trades"}</text>
                <text x="525" y="193" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#D1FAE5">{"+₹53.9k"}</text>
                <rect x="4" y="216" width="92" height="40" rx="6" fill="#181B22" stroke="#323846" strokeDasharray="3 3" />
                <text x="12" y="229" fontFamily="JetBrains Mono" fontSize="9" fill="#93C5FD">{"30"}</text>
                <text x="50" y="244" fontFamily="Inter" fontSize="10" fontWeight="600" textAnchor="middle" fill="#93C5FD">{"LIVE · OPEN"}</text>
                <rect x="102" y="216" width="92" height="40" rx="6" fill="#0E1014" stroke="#1C2029" />
                <text x="110" y="229" fontFamily="JetBrains Mono" fontSize="9" fill="#475569">{"01 Dec"}</text>
                <rect x="200" y="216" width="92" height="40" rx="6" fill="#0E1014" stroke="#1C2029" />
                <text x="208" y="229" fontFamily="JetBrains Mono" fontSize="9" fill="#475569">{"02 Dec"}</text>
                <rect x="298" y="216" width="92" height="40" rx="6" fill="#0E1014" stroke="#1C2029" />
                <text x="306" y="229" fontFamily="JetBrains Mono" fontSize="9" fill="#475569">{"03 Dec"}</text>
                <rect x="396" y="216" width="92" height="40" rx="6" fill="#0E1014" stroke="#1C2029" />
                <text x="404" y="229" fontFamily="JetBrains Mono" fontSize="9" fill="#475569">{"04 Dec"}</text>
                <text x="525" y="240" fontFamily="JetBrains Mono" fontSize="10" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹1.25L"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between w-full">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Cumulative Net Equity &amp; Drawdown
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Net profit growth (emerald) · Worst drop from peak (crimson underwater fill)
                  </span>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block whitespace-pre leading-[14px] [color:#10B981]">
                    End +₹1,24,850
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block whitespace-pre leading-[14px] text-loss">
                    Max Drop −₹5,600
                  </span>
                </div>
              </div>
              <svg width="560" height="264" viewBox="0 0 560 264" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '264px', display: 'inline-block', flexShrink: 0 }}>
                <defs><linearGradient id="_aJ2P_eqFill" x1="0" y1="20" x2="0" y2="178" gradientUnits="userSpaceOnUse"><stop offset="0%" stopColor="#10B981" stopOpacity="0.28" /><stop offset="100%" stopColor="#10B981" stopOpacity="0.01" /></linearGradient><linearGradient id="_aJ2P_ddFill" x1="0" y1="192" x2="0" y2="246" gradientUnits="userSpaceOnUse"><stop offset="0%" stopColor="#F43F5E" stopOpacity="0.1" /><stop offset="100%" stopColor="#F43F5E" stopOpacity="0.45" /></linearGradient></defs>
                <line x1="52" y1="28" x2="544" y2="28" stroke="#1C2029" />
                <line x1="52" y1="68" x2="544" y2="68" stroke="#1C2029" />
                <line x1="52" y1="108" x2="544" y2="108" stroke="#1C2029" />
                <line x1="52" y1="148" x2="544" y2="148" stroke="#1C2029" />
                <line x1="52" y1="178" x2="544" y2="178" stroke="#2A303C" />
                <text x="46" y="32" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+1.3L"}</text>
                <text x="46" y="72" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+90k"}</text>
                <text x="46" y="112" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+50k"}</text>
                <text x="46" y="152" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+20k"}</text>
                <text x="46" y="181" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"₹0"}</text>
                <path d="M52 178 L78 168 L104 162 L130 166 L156 153 L182 145 L208 128 L234 136 L260 125 L286 119 L312 108 L338 98 L364 78 L390 84 L416 72 L442 74 L468 66 L494 38 L520 34 L544 30 L544 178 Z" fill="url(#_aJ2P_eqFill)" />
                <path d="M52 178 L78 168 L104 162 L130 166 L156 153 L182 145 L208 128 L234 136 L260 125 L286 119 L312 108 L338 98 L364 78 L390 84 L416 72 L442 74 L468 66 L494 38 L520 34 L544 30" fill="none" stroke="#10B981" strokeWidth="2.4" strokeLinejoin="round" />
                <circle cx="544" cy="30" r="4.5" fill="#10B981" stroke="#0A0B0D" strokeWidth="2" />
                <circle cx="494" cy="38" r="4" fill="#3B82F6" stroke="#0A0B0D" strokeWidth="1.5" />
                <text x="488" y="25" fontFamily="Inter" fontSize="9" fontWeight="600" textAnchor="end" fill="#93C5FD">{"24 Nov #TF-2046"}</text>
                <line x1="52" y1="196" x2="544" y2="196" stroke="#2A303C" />
                <text x="46" y="199" fontFamily="JetBrains Mono" fontSize="9" textAnchor="end" fill="#6E7788">{"0%"}</text>
                <text x="46" y="238" fontFamily="JetBrains Mono" fontSize="9" textAnchor="end" fill="#FDA4AF">{"−5.6k"}</text>
                <path d="M52 196 L104 196 L130 214 L156 196 L208 196 L234 236 L260 202 L286 196 L364 196 L390 224 L416 196 L442 208 L468 196 L544 196 Z" fill="url(#_aJ2P_ddFill)" />
                <path d="M52 196 L104 196 L130 214 L156 196 L208 196 L234 236 L260 202 L286 196 L364 196 L390 224 L416 196 L442 208 L468 196 L544 196" fill="none" stroke="#F43F5E" strokeWidth="1.6" strokeLinejoin="round" />
                <text x="52" y="258" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6E7788">{"02 Nov"}</text>
                <text x="176" y="258" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6E7788">{"09 Nov"}</text>
                <text x="304" y="258" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6E7788">{"16 Nov"}</text>
                <text x="432" y="258" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6E7788">{"23 Nov"}</text>
                <text x="544" y="258" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"27 Nov"}</text>
              </svg>
            </div>
          </div>
          <div className="flex flex-col w-full p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between w-full">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Grouped Performance Breakdown
                </span>
                <StatusBadge variant="ok" label="EACH GROUP SUMS TO +₹1,24,850" compact={true} dot={false} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Top-20 ranked ideas per broker segment (executed in decreasing conviction)
              </span>
            </div>
            <svg width="1136" height="148" viewBox="0 0 1136 148" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '148px', display: 'inline-block', flexShrink: 0 }}>
              <text x="8" y="18" fontFamily="Inter" fontSize="10.5" fontWeight="700" letterSpacing="0.06em" fill="#6E7788">{"BY BROKER (SEGMENT-LOCKED)"}</text>
              <text x="8" y="44" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#E2E8F0">{"Dhan · F&O"}</text>
              <rect x="134" y="32" width="158" height="18" rx="4" fill="#10B981" />
              <text x="298" y="45" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#6EE7B7">{"+₹68,400"}</text>
              <text x="8" y="76" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#E2E8F0">{"Zerodha · Stocks"}</text>
              <rect x="134" y="64" width="84" height="18" rx="4" fill="#3B82F6" />
              <text x="224" y="77" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#93C5FD">{"+₹36,250"}</text>
              <text x="8" y="108" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#E2E8F0">{"Fyers · Commodities"}</text>
              <rect x="134" y="96" width="47" height="18" rx="4" fill="#F59E0B" />
              <text x="187" y="109" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FCD34D">{"+₹20,200"}</text>
              <text x="8" y="136" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"Win: 68.2% / 63.2% / 58.3% · 53 trades total"}</text>
              <line x1="382" y1="10" x2="382" y2="140" stroke="#232730" />
              <text x="398" y="18" fontFamily="Inter" fontSize="10.5" fontWeight="700" letterSpacing="0.06em" fill="#6E7788">{"BY STRATEGY"}</text>
              <text x="398" y="44" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#E2E8F0">{"Nifty Opening Drive"}</text>
              <rect x="526" y="32" width="158" height="18" rx="4" fill="#10B981" />
              <text x="690" y="45" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#6EE7B7">{"+₹68,400"}</text>
              <text x="398" y="76" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#E2E8F0">{"Reliance Pullback"}</text>
              <rect x="526" y="64" width="84" height="18" rx="4" fill="#3B82F6" />
              <text x="616" y="77" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#93C5FD">{"+₹36,250"}</text>
              <text x="398" y="108" fontFamily="Inter" fontSize="11.5" fontWeight="600" fill="#E2E8F0">{"Gold Trend Follow"}</text>
              <rect x="526" y="96" width="47" height="18" rx="4" fill="#F59E0B" />
              <text x="579" y="109" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FCD34D">{"+₹20,200"}</text>
              <text x="398" y="136" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"Avg Slippage: 6.2 bps · All beat rules baseline"}</text>
              <line x1="772" y1="10" x2="772" y2="140" stroke="#232730" />
              <text x="788" y="18" fontFamily="Inter" fontSize="10.5" fontWeight="700" letterSpacing="0.06em" fill="#6E7788">{"BY TOP SYMBOL"}</text>
              <text x="788" y="41" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#E2E8F0">{"NIFTY 24500 CE"}</text>
              <rect x="920" y="30" width="132" height="14" rx="3" fill="#10B981" />
              <text x="1058" y="41" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" fill="#6EE7B7">{"+₹44,600"}</text>
              <text x="788" y="67" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#E2E8F0">{"RELIANCE EQ"}</text>
              <rect x="920" y="56" width="107" height="14" rx="3" fill="#3B82F6" />
              <text x="1033" y="67" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" fill="#93C5FD">{"+₹36,250"}</text>
              <text x="788" y="93" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#E2E8F0">{"BANKNIFTY 52200 PE"}</text>
              <rect x="920" y="82" width="70" height="14" rx="3" fill="#34D399" />
              <text x="996" y="93" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" fill="#6EE7B7">{"+₹23,800"}</text>
              <text x="788" y="119" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#E2E8F0">{"GOLDM FUT"}</text>
              <rect x="920" y="108" width="60" height="14" rx="3" fill="#F59E0B" />
              <text x="986" y="119" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" fill="#FCD34D">{"+₹20,200"}</text>
              <text x="788" y="139" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"Sum: ₹44.6k+₹36.25k+₹23.8k+₹20.2k = ₹1,24,850"}</text>
            </svg>
          </div>
          <div className="flex flex-col w-full p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid [border-color:#3B82F6]">
            <div className="flex items-center justify-between w-full pb-3 gap-3 border-b border-b-solid border-b-border-subtle">
              <div className="flex flex-col gap-[5px]">
                <div className="flex items-center gap-2">
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-info-text text-base/tight">
                    #TF-2046
                  </span>
                  <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                    NIFTY 24500 CE · Dhan · F&amp;O
                  </span>
                  <StatusBadge variant="ok" label="LONG · 10 LOTS (250 QTY)" compact={true} />
                  <StatusBadge variant="paper" label="EXPANDED REVIEW" compact={true} dot={false} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Tue 24 Nov 2026 · 09:28:14 → 10:14:42 IST (46m 28s) · Entry ₹142.40 · Exit ₹241.60 · Original Stop ₹118.00
                </span>
              </div>
              <div className="flex flex-col items-end shrink-0 gap-[3px]">
                <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] [color:#10B981]">
                  +₹22,520 Net
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Gross +₹24,800 · Fees −₹820 · Slip −₹1,460
                </span>
              </div>
            </div>
            <div className="flex items-center justify-between w-full gap-[10px]">
              <div className="flex items-center flex-wrap gap-2">
                <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-text-muted">
                    ENTRY REASON
                  </span>
                  <span className="font-['Inter',system-ui] text-[11.5px] font-semibold inline-block leading-[14px] text-profit-text">
                    VWAP Reclaim + Strong Buying
                  </span>
                </div>
                <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-text-muted">
                    EXIT REASON
                  </span>
                  <span className="font-['Inter',system-ui] text-[11.5px] font-semibold inline-block leading-[14px] text-info-text">
                    Trailing Stop Hit
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-[calc(infinity*1px)] bg-[#3B82F624] border border-solid border-[#3B82F666]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                    #MorningBreakout
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-[calc(infinity*1px)] bg-[#10B98124] border border-solid border-[#10B98166]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    Mistake: None · Followed Plan
                  </span>
                </div>
              </div>
              <div className="shrink-0 py-[6px] px-[11px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#E2E8F0]">
                  Open Tick Replay
                </span>
              </div>
            </div>
            <div className="flex flex-col w-full p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center justify-between w-full">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[13.5px] font-bold inline-block leading-[18px] text-text-primary">
                    Was Entry Perfect?
                  </span>
                  <StatusBadge variant="ok" label="84 / 100 · GOOD" compact={true} />
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Rupee change vs actual entry if entered earlier or later
                  </span>
                </div>
                <div className="flex items-center gap-[10px]">
                  <div className="flex items-center gap-[5px]">
                    <div className="rounded-[calc(infinity*1px)] shrink-0 bg-loss size-2" />
                    <span className="font-['Inter',system-ui] text-[10.5px] inline-block leading-[14px] [color:#FDA4AF]">
                      STOP = Would have hit ₹118 stop early
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    Best: −1m (+₹900)
                  </span>
                </div>
              </div>
              <svg width="1100" height="178" viewBox="0 0 1100 178" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '178px', display: 'inline-block', flexShrink: 0 }}>
                <line x1="48" y1="24" x2="1084" y2="24" stroke="#1C2029" />
                <line x1="48" y1="62" x2="1084" y2="62" stroke="#1C2029" />
                <line x1="48" y1="98" x2="1084" y2="98" stroke="#323846" strokeWidth="1.2" />
                <line x1="48" y1="134" x2="1084" y2="134" stroke="#1C2029" />
                <text x="42" y="28" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+₹2k"}</text>
                <text x="42" y="66" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+₹1k"}</text>
                <text x="42" y="101" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="end" fill="#E2E8F0">{"₹0"}</text>
                <text x="42" y="138" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"−₹2k"}</text>
                <rect x="64" y="98" width="44" height="42" rx="3" fill="rgb(244 63 94 / 65%)" />
                <circle cx="86" cy="148" r="5" fill="#F43F5E" />
                <text x="86" y="160" fontFamily="Inter" fontSize="8" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"STOP"}</text>
                <text x="86" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−2.1k"}</text>
                <rect x="142" y="98" width="44" height="34" rx="3" fill="rgb(244 63 94 / 55%)" />
                <circle cx="164" cy="140" r="5" fill="#F43F5E" />
                <text x="164" y="152" fontFamily="Inter" fontSize="8" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"STOP"}</text>
                <text x="164" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−1.7k"}</text>
                <rect x="220" y="98" width="44" height="18" rx="3" fill="rgb(244 63 94 / 50%)" />
                <text x="242" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−₹850"}</text>
                <rect x="298" y="80" width="44" height="18" rx="3" fill="rgb(16 185 129 / 65%)" />
                <text x="320" y="75" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#6EE7B7">{"+₹420"}</text>
                <rect x="376" y="64" width="44" height="34" rx="3" fill="#10B981" />
                <text x="398" y="59" fontFamily="JetBrains Mono" fontSize="9" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹900"}</text>
                <rect x="454" y="84" width="44" height="14" rx="3" fill="rgb(16 185 129 / 60%)" />
                <text x="476" y="79" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#6EE7B7">{"+₹310"}</text>
                <rect x="530" y="34" width="48" height="64" rx="4" fill="rgb(59 130 246 / 22%)" stroke="#3B82F6" strokeWidth="1.5" strokeDasharray="3 2" />
                <circle cx="554" cy="98" r="6" fill="#3B82F6" stroke="#0E1014" strokeWidth="2" />
                <text x="554" y="28" fontFamily="Inter" fontSize="9" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"ACTUAL"}</text>
                <text x="554" y="64" fontFamily="JetBrains Mono" fontSize="9" fontWeight="700" textAnchor="middle" fill="#F3F5F8">{"₹142.4"}</text>
                <rect x="610" y="98" width="44" height="10" rx="3" fill="rgb(244 63 94 / 45%)" />
                <text x="632" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−₹260"}</text>
                <rect x="688" y="98" width="44" height="17" rx="3" fill="rgb(244 63 94 / 52%)" />
                <text x="710" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−₹640"}</text>
                <rect x="766" y="98" width="44" height="24" rx="3" fill="rgb(244 63 94 / 60%)" />
                <text x="788" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−₹1.1k"}</text>
                <rect x="844" y="98" width="44" height="32" rx="3" fill="rgb(244 63 94 / 72%)" />
                <text x="866" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−₹1.6k"}</text>
                <rect x="922" y="98" width="44" height="44" rx="3" fill="rgb(244 63 94 / 82%)" />
                <text x="944" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FDA4AF">{"−₹2.4k"}</text>
                <rect x="1000" y="98" width="44" height="50" rx="3" fill="#F43F5E" />
                <text x="1022" y="92" fontFamily="JetBrains Mono" fontSize="8.5" textAnchor="middle" fill="#FFE4E6">{"−₹3.1k"}</text>
                <text x="86" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−15m"}</text>
                <text x="164" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−10m"}</text>
                <text x="242" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−5m"}</text>
                <text x="320" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−2m"}</text>
                <text x="398" y="172" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"−1m"}</text>
                <text x="476" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−30s"}</text>
                <text x="554" y="172" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"ACTUAL"}</text>
                <text x="632" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+30s"}</text>
                <text x="710" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+1m"}</text>
                <text x="788" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+2m"}</text>
                <text x="866" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+5m"}</text>
                <text x="944" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+10m"}</text>
                <text x="1022" y="172" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+15m"}</text>
              </svg>
            </div>
            <div className="flex flex-col w-full p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center justify-between w-full">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[13.5px] font-bold inline-block leading-[18px] text-text-primary">
                    Was Exit Perfect?
                  </span>
                  <StatusBadge variant="warn" label="76 / 100 · GOOD" compact={true} />
                  <StatusBadge variant="ok" label="EDGE RATIO 2.4×" compact={true} dot={false} />
                  <StatusBadge variant="info" label="GIVEBACK 18%" compact={true} dot={false} />
                </div>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Risk-bounded inside ₹118 stop envelope · Worst Dip vs Best Peak
                </span>
              </div>
              <svg width="1100" height="172" viewBox="0 0 1100 172" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '172px', display: 'inline-block', flexShrink: 0 }}>
                <line x1="48" y1="24" x2="1084" y2="24" stroke="#1C2029" />
                <line x1="48" y1="62" x2="1084" y2="62" stroke="#1C2029" />
                <line x1="48" y1="98" x2="1084" y2="98" stroke="#1C2029" />
                <line x1="48" y1="136" x2="1084" y2="136" stroke="#323846" />
                <text x="42" y="28" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+₹28k"}</text>
                <text x="42" y="66" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+₹22k"}</text>
                <text x="42" y="102" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+₹14k"}</text>
                <text x="42" y="140" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6E7788">{"+₹6k"}</text>
                <path d="M72 132 L146 122 L220 108 L294 90 L368 72 L442 58 L516 46 L590 36 L664 28 L738 40 L812 52 L886 68 L960 88 L1034 114 L1034 136 L72 136 Z" fill="rgb(16 185 129 / 12%)" />
                <path d="M72 132 L146 122 L220 108 L294 90 L368 72 L442 58 L516 46 L590 36 L664 28 L738 40 L812 52 L886 68 L960 88 L1034 114" fill="none" stroke="#10B981" strokeWidth="2.4" strokeLinejoin="round" />
                <line x1="442" y1="20" x2="442" y2="138" stroke="#3B82F6" strokeWidth="1.5" strokeDasharray="4 3" />
                <circle cx="442" cy="58" r="6" fill="#3B82F6" stroke="#0E1014" strokeWidth="2" />
                <text x="442" y="16" fontFamily="Inter" fontSize="9" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"ACTUAL +₹22,520"}</text>
                <circle cx="664" cy="28" r="6" fill="#F59E0B" stroke="#0E1014" strokeWidth="2" />
                <text x="664" y="17" fontFamily="Inter" fontSize="9" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"PEAK +₹27,460 (+5m)"}</text>
                <text x="72" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−15m"}</text>
                <text x="146" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−10m"}</text>
                <text x="220" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−5m"}</text>
                <text x="294" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−2m"}</text>
                <text x="368" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"−1m"}</text>
                <text x="442" y="158" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"ACTUAL"}</text>
                <text x="516" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+1m"}</text>
                <text x="590" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+2m"}</text>
                <text x="664" y="158" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"+5m"}</text>
                <text x="738" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+10m"}</text>
                <text x="812" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+15m"}</text>
                <text x="886" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+30m"}</text>
                <text x="960" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"+60m"}</text>
                <text x="1034" y="158" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="middle" fill="#A0A8B8">{"EOD"}</text>
              </svg>
              <div className="flex w-full gap-[10px]">
                <div className="flex items-center justify-between grow basis-[0%] py-2 px-3 rounded-sm bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Worst Dip (lowest point while open)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] [color:#FDA4AF]">
                    −11.2% · −₹2,800 (well above −₹6,100 stop)
                  </span>
                </div>
                <div className="flex items-center justify-between grow basis-[0%] py-2 px-3 rounded-sm bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Best Peak (highest profit while open)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-profit-text">
                    +₹27,460 at 10:08:22 · Kept 82% of move
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Execution Efficiency Quadrant
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Entry Score (X) vs Exit Score (Y) across 53 November trades
                  </span>
                </div>
                <StatusBadge variant="ok" label="64% IN OPTIMAL" compact={true} dot={false} />
              </div>
              <svg width="480" height="248" viewBox="0 0 480 248" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '248px', display: 'inline-block', flexShrink: 0 }}>
                <rect x="44" y="14" width="210" height="104" fill="rgb(245 158 11 / 6%)" />
                <rect x="254" y="14" width="210" height="104" fill="rgb(16 185 129 / 9%)" />
                <rect x="44" y="118" width="210" height="104" fill="rgb(244 63 94 / 7%)" />
                <rect x="254" y="118" width="210" height="104" fill="rgb(59 130 246 / 7%)" />
                <rect x="44" y="14" width="420" height="208" rx="6" fill="none" stroke="#232730" />
                <line x1="254" y1="14" x2="254" y2="222" stroke="#323846" strokeWidth="1.2" strokeDasharray="4 4" />
                <line x1="44" y1="118" x2="464" y2="118" stroke="#323846" strokeWidth="1.2" strokeDasharray="4 4" />
                <text x="54" y="30" fontFamily="Inter" fontSize="9.5" fontWeight="700" fill="#FCD34D">{"CHASED ENTRY / RESCUE"}</text>
                <text x="454" y="30" fontFamily="Inter" fontSize="9.5" fontWeight="700" textAnchor="end" fill="#6EE7B7">{"OPTIMAL EXECUTION"}</text>
                <text x="54" y="212" fontFamily="Inter" fontSize="9.5" fontWeight="700" fill="#FDA4AF">{"EARLY / PREMATURE"}</text>
                <text x="454" y="212" fontFamily="Inter" fontSize="9.5" fontWeight="700" textAnchor="end" fill="#93C5FD">{"GOOD ENTRY / LEAKY EXIT"}</text>
                <circle cx="388" cy="52" r="5" fill="#10B981" style={{ opacity: '0.85' }} />
                <circle cx="412" cy="44" r="4.5" fill="#10B981" style={{ opacity: '0.85' }} />
                <circle cx="348" cy="70" r="6" fill="#10B981" style={{ opacity: '0.8' }} />
                <circle cx="332" cy="84" r="4.5" fill="#10B981" style={{ opacity: '0.75' }} />
                <circle cx="372" cy="64" r="8" fill="#3B82F6" stroke="#FFFFFF" strokeWidth="1.8" />
                <text x="372" y="50" fontFamily="JetBrains Mono" fontSize="8.5" fontWeight="700" textAnchor="middle" fill="#FFFFFF">{"#2046"}</text>
                <circle cx="402" cy="88" r="5" fill="#10B981" style={{ opacity: '0.85' }} />
                <circle cx="302" cy="56" r="5" fill="#10B981" style={{ opacity: '0.75' }} />
                <circle cx="284" cy="96" r="4" fill="#10B981" style={{ opacity: '0.7' }} />
                <circle cx="356" cy="100" r="4.5" fill="#10B981" style={{ opacity: '0.75' }} />
                <circle cx="192" cy="62" r="4.5" fill="#F59E0B" style={{ opacity: '0.8' }} />
                <circle cx="218" cy="78" r="4" fill="#F59E0B" style={{ opacity: '0.75' }} />
                <circle cx="148" cy="88" r="4.5" fill="#F59E0B" style={{ opacity: '0.8' }} />
                <circle cx="318" cy="148" r="4.5" fill="#3B82F6" style={{ opacity: '0.75' }} />
                <circle cx="364" cy="166" r="5" fill="#3B82F6" style={{ opacity: '0.75' }} />
                <circle cx="288" cy="176" r="4" fill="#3B82F6" style={{ opacity: '0.7' }} />
                <circle cx="142" cy="162" r="5" fill="#F43F5E" style={{ opacity: '0.85' }} />
                <circle cx="182" cy="184" r="5.5" fill="#F43F5E" style={{ opacity: '0.85' }} />
                <circle cx="106" cy="144" r="4.5" fill="#F43F5E" style={{ opacity: '0.75' }} />
                <text x="182" y="174" fontFamily="JetBrains Mono" fontSize="8" textAnchor="middle" fill="#FDA4AF">{"#2043"}</text>
                <text x="254" y="240" fontFamily="Inter" fontSize="10" textAnchor="middle" fill="#A0A8B8">{"Entry Score (0 → 100) · Median 84"}</text>
                <text x="18" y="118" fontFamily="Inter" fontSize="10" textAnchor="middle" transform="rotate(-90 18 118)" fill="#A0A8B8">{"Exit Score (0 → 100)"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow-[1.35] basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Itemized Fees &amp; Slippage Waterfall (All 53 Trades)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Exact rupee bridge: Gross +₹1,58,200 − Drag ₹33,350 = Net +₹1,24,850
                  </span>
                </div>
                <StatusBadge variant="ok" label="EXACT TO THE RUPEE" compact={true} dot={false} />
              </div>
              <svg width="650" height="196" viewBox="0 0 650 196" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '196px', display: 'inline-block', flexShrink: 0 }}>
                <line x1="18" y1="158" x2="638" y2="158" stroke="#323846" />
                <line x1="18" y1="90" x2="638" y2="90" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="18" y1="24" x2="638" y2="24" stroke="#1C2029" strokeDasharray="3 3" />
                <rect x="24" y="24" width="46" height="134" rx="3" fill="#10B981" />
                <text x="47" y="17" fontFamily="JetBrains Mono" fontSize="8.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"158.2k"}</text>
                <text x="47" y="173" fontFamily="Inter" fontSize="8.5" fontWeight="600" textAnchor="middle" fill="#E2E8F0">{"Gross"}</text>
                <rect x="84" y="24" width="40" height="3" rx="1" fill="#F43F5E" />
                <text x="104" y="18" fontFamily="JetBrains Mono" fontSize="7.8" textAnchor="middle" fill="#FDA4AF">{"−120"}</text>
                <text x="104" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#A0A8B8">{"Broker"}</text>
                <rect x="140" y="27" width="40" height="14" rx="2" fill="#F43F5E" />
                <text x="160" y="52" fontFamily="JetBrains Mono" fontSize="7.8" textAnchor="middle" fill="#FDA4AF">{"−4,680"}</text>
                <text x="160" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#A0A8B8">{"STT/CTT"}</text>
                <rect x="196" y="41" width="40" height="7" rx="2" fill="#F43F5E" />
                <text x="216" y="36" fontFamily="JetBrains Mono" fontSize="7.8" textAnchor="middle" fill="#FDA4AF">{"−1,940"}</text>
                <text x="216" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#A0A8B8">{"Exch"}</text>
                <rect x="252" y="48" width="40" height="3" rx="1" fill="#F43F5E" />
                <text x="272" y="62" fontFamily="JetBrains Mono" fontSize="7.8" textAnchor="middle" fill="#FDA4AF">{"−180"}</text>
                <text x="272" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#A0A8B8">{"SEBI"}</text>
                <rect x="308" y="51" width="40" height="4" rx="1" fill="#F43F5E" />
                <text x="328" y="44" fontFamily="JetBrains Mono" fontSize="7.8" textAnchor="middle" fill="#FDA4AF">{"−310"}</text>
                <text x="328" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#A0A8B8">{"Stamp"}</text>
                <rect x="364" y="55" width="40" height="4" rx="1" fill="#F43F5E" />
                <text x="384" y="70" fontFamily="JetBrains Mono" fontSize="7.8" textAnchor="middle" fill="#FDA4AF">{"−390"}</text>
                <text x="384" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#A0A8B8">{"GST"}</text>
                <rect x="422" y="59" width="44" height="36" rx="2" fill="#F59E0B" />
                <text x="444" y="53" fontFamily="JetBrains Mono" fontSize="7.8" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"−15,820"}</text>
                <text x="444" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#FCD34D">{"Arrival"}</text>
                <text x="444" y="184" fontFamily="Inter" fontSize="7.5" textAnchor="middle" fill="#6E7788">{"Slip"}</text>
                <rect x="484" y="95" width="44" height="22" rx="2" fill="#EA580C" />
                <text x="506" y="89" fontFamily="JetBrains Mono" fontSize="7.8" fontWeight="700" textAnchor="middle" fill="#FDBA74">{"−9,910"}</text>
                <text x="506" y="173" fontFamily="Inter" fontSize="8.2" textAnchor="middle" fill="#FDBA74">{"Impact"}</text>
                <text x="506" y="184" fontFamily="Inter" fontSize="7.5" textAnchor="middle" fill="#6E7788">{"Slip"}</text>
                <rect x="556" y="52" width="64" height="106" rx="3" fill="#3B82F6" />
                <text x="588" y="44" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"+₹1,24,850"}</text>
                <text x="588" y="173" fontFamily="Inter" fontSize="9" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"Net Profit"}</text>
              </svg>
              <div className="flex justify-between py-[7px] px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  Taxes &amp; Fees: ₹7,620 (4.8% gross)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-warn-text">
                  Slippage: ₹25,730 (16.3% gross)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-bold inline-block leading-3 text-profit-text">
                  Total Drag: ₹33,350
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full py-[14px] px-4 rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between pb-[6px]">
              <span className="font-['Inter',system-ui] text-[13.5px] font-bold inline-block leading-[18px] text-text-primary">
                Recent Trades (Collapsed Rows · Click Any Row to Expand)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                Showing 3 of 52 remaining
              </span>
            </div>
            <div className="flex items-center justify-between py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center gap-[10px]">
                <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-info-text">
                  #TF-2045
                </span>
                <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                  RELIANCE EQ · Zerodha · Stocks
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Long 120 shares · #PullbackBuy
                </span>
              </div>
              <div className="flex items-center gap-2">
                <StatusBadge variant="ok" label="ENTRY 88" compact={true} dot={false} />
                <StatusBadge variant="ok" label="EXIT 82" compact={true} dot={false} />
                <span className="font-['JetBrains_Mono',system-ui] text-[12.5px] font-bold text-right w-[92px] inline-block shrink-0 [line-height:16px] [color:#10B981]">
                  +₹7,840
                </span>
              </div>
            </div>
            <div className="flex items-center justify-between py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center gap-[10px]">
                <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] text-info-text">
                  #TF-2044
                </span>
                <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                  GOLDM FUT · Fyers · Commodities
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Short 2 lots · #TrendFollow
                </span>
              </div>
              <div className="flex items-center gap-2">
                <StatusBadge variant="ok" label="ENTRY 79" compact={true} dot={false} />
                <StatusBadge variant="warn" label="EXIT 71" compact={true} dot={false} />
                <span className="font-['JetBrains_Mono',system-ui] text-[12.5px] font-bold text-right w-[92px] inline-block shrink-0 [line-height:16px] [color:#10B981]">
                  +₹5,420
                </span>
              </div>
            </div>
            <div className="flex items-center justify-between py-[10px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-loss-border">
              <div className="flex items-center gap-[10px]">
                <span className="font-['JetBrains_Mono',system-ui] text-[11.5px] font-bold inline-block leading-[14px] [color:#FDA4AF]">
                  #TF-2043
                </span>
                <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                  BANKNIFTY 52200 PE · Dhan · F&amp;O
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                  Long 4 lots · Exited Early
                </span>
              </div>
              <div className="flex items-center gap-2">
                <StatusBadge variant="warn" label="ENTRY 62" compact={true} dot={false} />
                <StatusBadge variant="danger" label="EXIT 54" compact={true} dot={false} />
                <span className="font-['JetBrains_Mono',system-ui] text-[12.5px] font-bold text-right w-[92px] inline-block shrink-0 [line-height:16px] text-loss">
                  −₹4,180
                </span>
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[34%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                Showing 4 of 48 trades · Scrollable
              </span>
            </div>
          </div>
          <div className="flex flex-col w-full p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Self-Learning &amp; Evolution Timeline (v1 → v4)
                </span>
                <StatusBadge variant="ok" label="IMPROVED EVERY UPDATE" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Every journal lesson directly improved the next strategy release
              </span>
            </div>
            <svg width="1136" height="128" viewBox="0 0 1136 128" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '128px', display: 'inline-block', flexShrink: 0 }}>
              <line x1="120" y1="62" x2="1016" y2="62" stroke="#2A303C" strokeWidth="3" />
              <line x1="120" y1="62" x2="1016" y2="62" stroke="#10B981" strokeWidth="2" strokeDasharray="6 4" />
              <rect x="8" y="8" width="248" height="112" rx="8" fill="#0E1014" stroke="#323846" />
              <circle cx="32" cy="30" r="10" fill="#181B22" stroke="#A0A8B8" strokeWidth="1.6" />
              <text x="32" y="34" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#F3F5F8">{"v1"}</text>
              <text x="50" y="34" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#A0A8B8">{"AUG 2026 · BASELINE"}</text>
              <text x="22" y="60" fontFamily="JetBrains Mono" fontSize="11" fill="#E2E8F0">{"Win 54% · PF 1.50"}</text>
              <text x="22" y="78" fontFamily="JetBrains Mono" fontSize="10.5" fill="#A0A8B8">{"Exit 58 · Slip 11.0 bps"}</text>
              <text x="22" y="103" fontFamily="Inter" fontSize="10" fill="#FCD34D">{"Lesson: Cut chased opens"}</text>
              <rect x="298" y="8" width="248" height="112" rx="8" fill="#0E1014" stroke="rgb(59 130 246 / 50%)" />
              <circle cx="322" cy="30" r="10" fill="rgb(29 78 216 / 25%)" stroke="#3B82F6" strokeWidth="1.6" />
              <text x="322" y="34" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#93C5FD">{"v2"}</text>
              <text x="340" y="34" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#93C5FD">{"SEP 2026 · LIMIT ORDERS"}</text>
              <text x="312" y="60" fontFamily="JetBrains Mono" fontSize="11" fill="#E2E8F0">{"Win 58% · PF 1.82"}</text>
              <text x="312" y="78" fontFamily="JetBrains Mono" fontSize="10.5" fill="#93C5FD">{"Exit 64 · Slip 8.6 bps"}</text>
              <text x="312" y="103" fontFamily="Inter" fontSize="10" fill="#6EE7B7">{"Lesson: Wait for 1m dip"}</text>
              <rect x="588" y="8" width="248" height="112" rx="8" fill="#0E1014" stroke="rgb(245 158 11 / 50%)" />
              <circle cx="612" cy="30" r="10" fill="rgb(245 158 11 / 20%)" stroke="#F59E0B" strokeWidth="1.6" />
              <text x="612" y="34" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"v3"}</text>
              <text x="630" y="34" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#FCD34D">{"OCT 2026 · TRAIL EXITS"}</text>
              <text x="602" y="60" fontFamily="JetBrains Mono" fontSize="11" fill="#E2E8F0">{"Win 61% · PF 2.08"}</text>
              <text x="602" y="78" fontFamily="JetBrains Mono" fontSize="10.5" fill="#FCD34D">{"Exit 71 · Slip 7.1 bps"}</text>
              <text x="602" y="103" fontFamily="Inter" fontSize="10" fill="#6EE7B7">{"Lesson: Stop early panic exits"}</text>
              <rect x="878" y="8" width="250" height="112" rx="8" fill="#0E1014" stroke="#10B981" strokeWidth="1.5" />
              <circle cx="902" cy="30" r="10" fill="rgb(16 185 129 / 25%)" stroke="#10B981" strokeWidth="1.6" />
              <text x="902" y="34" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"v4"}</text>
              <text x="920" y="34" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#6EE7B7">{"NOV 2026 · ACTIVE LIVE"}</text>
              <text x="892" y="60" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#10B981">{"Win 64.2% · PF 2.41"}</text>
              <text x="892" y="78" fontFamily="JetBrains Mono" fontSize="10.5" fill="#6EE7B7">{"Exit 76 · Slip 6.2 bps"}</text>
              <text x="892" y="103" fontFamily="Inter" fontSize="10" fill="#93C5FD">{"Next: Test calm-day filter"}</text>
            </svg>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow-[1.1] basis-[0%] min-w-[0px] p-4 rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-[13.5px] font-bold inline-block leading-[18px] text-text-primary">
                Model Comparison Table
              </span>
              <div className="flex py-[6px] px-2 rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)]">
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[120px] inline-block shrink-0 leading-3 text-text-muted">
                  MODEL
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  WIN
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  PF
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  SHARPE
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  DROP
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow-[1.2] basis-[0%] inline-block leading-3 text-text-muted">
                  NET ₹
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[78px] inline-block shrink-0 leading-3 text-text-muted">
                  CHECK
                </span>
              </div>
              <div className="flex items-center py-[7px] px-2 gap-[6px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[11.5px] font-semibold w-[120px] inline-block shrink-0 leading-[14px] text-profit-text">
                  Model A (Active)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  64.2%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  2.41
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  2.18
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  −5.6k
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold grow-[1.2] basis-[0%] inline-block leading-[14px] [color:#10B981]">
                  +₹1,24,850
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[78px] inline-block shrink-0 leading-3 text-profit-text">
                  PASSED
                </span>
              </div>
              <div className="flex items-center py-[7px] px-2 gap-[6px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[11.5px] font-semibold w-[120px] inline-block shrink-0 leading-[14px] text-info-text">
                  Model B (Test)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  66.0%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  2.58
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  2.24
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-warn-text">
                  −6.9k
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold grow-[1.2] basis-[0%] inline-block leading-[14px] text-info-text">
                  +₹1,31,400
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[78px] inline-block shrink-0 leading-3 text-warn-text">
                  WATCH
                </span>
              </div>
              <div className="flex items-center py-[7px] px-2 gap-[6px]">
                <span className="font-['Inter',system-ui] text-[11.5px] w-[120px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  Simple Rules
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                  51.8%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                  1.48
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                  1.12
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] [color:#FDA4AF]">
                  −12.4k
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow-[1.2] basis-[0%] inline-block leading-[14px] text-text-secondary">
                  +₹74,200
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[78px] inline-block shrink-0 leading-3 text-text-muted">
                  BASELINE
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-[13.5px] font-bold inline-block leading-[18px] text-text-primary">
                Strategy Comparison Table
              </span>
              <div className="flex py-[6px] px-2 rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)]">
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[134px] inline-block shrink-0 leading-3 text-text-muted">
                  STRATEGY
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  RETURN
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  SHARPE
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  FEE DRAG
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  SLIP
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[88px] inline-block shrink-0 leading-3 text-text-muted">
                  BEST MOOD
                </span>
              </div>
              <div className="flex items-center py-[7px] px-2 gap-[6px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[11.5px] font-semibold w-[134px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Nifty Opening Drive
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold grow basis-[0%] inline-block leading-[14px] [color:#10B981]">
                  +6.8%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  2.45
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-warn-text">
                  5.1%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                  6.8 bps
                </span>
                <span className="font-['Inter',system-ui] text-[10.5px] w-[88px] inline-block shrink-0 leading-[14px] text-profit-text">
                  Steady Up
                </span>
              </div>
              <div className="flex items-center py-[7px] px-2 gap-[6px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-[11.5px] font-semibold w-[134px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Reliance Pullback
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold grow basis-[0%] inline-block leading-[14px] [color:#10B981]">
                  +3.6%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  2.08
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  3.8%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  4.2 bps
                </span>
                <span className="font-['Inter',system-ui] text-[10.5px] w-[88px] inline-block shrink-0 leading-[14px] text-info-text">
                  Calm Range
                </span>
              </div>
              <div className="flex items-center py-[7px] px-2 gap-[6px]">
                <span className="font-['Inter',system-ui] text-[11.5px] font-semibold w-[134px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Gold Trend Follow
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold grow basis-[0%] inline-block leading-[14px] [color:#10B981]">
                  +2.0%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-primary">
                  1.84
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-warn-text">
                  5.6%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs grow basis-[0%] inline-block leading-[14px] text-text-secondary">
                  7.4 bps
                </span>
                <span className="font-['Inter',system-ui] text-[10.5px] w-[88px] inline-block shrink-0 leading-[14px] text-warn-text">
                  Trending
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full py-[14px] px-4 rounded-md gap-[10px] bg-bg-surface border-t-2 border-t-info-text border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
            <div className="flex items-center justify-between gap-[10px]">
              <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                How This Journal Trains Next Week's System (3 Safe Closed Loops)
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                Live 1.0× · Paper 0.65× · Journal Lessons 0.40×
              </span>
            </div>
            <div className="flex w-full gap-[10px]">
              <span className="font-['Inter',system-ui] text-xs leading-[15px] grow basis-[0%] inline-block text-text-secondary">
                1 · Weekly realism check calibrates backtest slippage &amp; fill delays against actual fills.
              </span>
              <span className="font-['Inter',system-ui] text-xs leading-[15px] grow basis-[0%] inline-block text-text-secondary">
                2 · Entry/exit timing lessons + ≥5% skipped trades train safer models offline.
              </span>
              <span className="font-['Inter',system-ui] text-xs leading-[15px] grow basis-[0%] inline-block text-text-secondary">
                3 · Challengers pass 5 market moods + 20-day Paper run before phone-code approval.
              </span>
            </div>
          </div>
          <div className="flex items-center justify-between w-full py-3 px-4 rounded-md [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-row)]">
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              Journal Rollups &amp; Timing: &lt; 20 MB/yr · Lakehouse: ~15 GB/yr live (~29 GB 5-yr) · M5 Max · 128 GB
            </span>
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill Trade Journal · 07.1 Full Page (Periods, Grouping, Timing &amp; Self-Learning)
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
