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
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Choppy Sideways · 61%" unackedAlerts={4} />
      <div className="flex w-full min-h-[900px]">
        <SidebarNav activeRoute="journal" collapsed={false} actionBadge={4} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between w-full gap-4">
            <div className="flex flex-col gap-1">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[22px] font-bold tracking-tight leading-7 inline-block text-text-primary">
                  Timing Leaks, Exceptions &amp; Reconciliation
                </span>
                <StatusBadge variant="warn" label="5 ITEMS NEED REVIEW" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Every mistake, slippage spike, skipped signal, unclosed evening commodity trade, and broker statement mismatch is flagged here in plain English.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-[#E2E8F0] text-sm/tight">
                  Re-sync Statements
                </span>
              </div>
              <div className="py-[7px] px-3 rounded-sm bg-live border border-solid border-[#FB7185]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Review All 5 Alerts
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[10px]">
            <KpiMetricTile label="TIMING LEAKS FOUND" value="₹18,640" delta="7 trades" subtext={'Chased entries & early exits'} tone="warn" />
            <KpiMetricTile label="IF FOLLOWED PLAN" value="+₹1,43,490" delta="+₹18,640" subtext="Actual ₹1,24,850 vs plan" tone="profit" />
            <KpiMetricTile label="SLIPPAGE SPIKES" value="2.4×" delta="1 alert" subtext="Dhan opening burst at 09:16" tone="loss" />
            <KpiMetricTile label="STATEMENT DIFF" value="₹4.50" delta="> ₹1 THRESH" subtext="Zerodha contract note mismatch" tone="live" />
            <KpiMetricTile label="EVENING MCX OPEN" value="1 Trade" delta="AWAITING" subtext="Fyers GOLDM closes at 23:30 IST" tone="paper" />
          </div>
          <ToastBanner tone="warn" title="CHASED ENTRY LEAK — #TF-2039 · BANKNIFTY 52200 PE (ENTRY SCORE 52 / 100)" message="Filled 4 min 15 sec after the breakout signal when option premium was already +14.8% higher. Entering at the planned limit saved ₹4,920 on this trade alone." actionLabel="Inspect Timing Curve" />
          <ToastBanner tone="p0" title="BROKER STATEMENT DIFF > ₹1 — ZERODHA · STOCKS (#TF-2041 · RELIANCE)" message={'TrueFill logged ₹7,840.00 net profit vs Zerodha contract note ₹7,835.50 (diff ₹4.50). Likely round-off in Stamp Duty & GST on split partial fills.'} actionLabel="Open Contract Note Diff" />
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-[#F43F5E73]">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Premature Exit Leak
                  </span>
                  <StatusBadge variant="danger" label="EXIT SCORE 38 / 100" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#FDA4AF] text-sm/tight">
                  −₹8,950 left behind
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-sm leading-[17px] inline-block text-text-secondary">
                <span className="text-text-primary font-semibold">#TF-2043 · BANKNIFTY 52200 PE · Dhan · F&amp;O</span> — Exited manually 14 min early after a brief red candle, even though your trailing stop was never touched. Holding +15 min captured +₹8,950 more.
              </span>
              <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Giveback vs Best Peak: <span className="[color:#FDA4AF] font-semibold">68% missed</span>
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-warn-text">
                  Tag: #PanicExit · Lesson logged
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-[#F59E0B73]">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Slippage Spike Alert
                  </span>
                  <StatusBadge variant="warn" label="2.4× EXPECTED" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-warn-text text-sm/tight">
                  14.9 bps vs 6.2 bps avg
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-sm leading-[17px] inline-block text-text-secondary">
                <span className="text-text-primary font-semibold">#TF-2037 · NIFTY 24500 CE · Dhan · F&amp;O</span> — Market order fired at 09:16:04 IST inside opening spread widening. Suggested fix: switch opening-minute orders to protective limit orders.
              </span>
              <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Extra slippage cost: <span className="text-warn-text font-semibold">₹2,180</span>
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                  Suggested Rule: Limit +1.0 pt cap
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between w-full py-[14px] px-[18px] rounded-md gap-4 bg-bg-surface border border-solid border-[#3B82F673]">
            <div className="flex items-center gap-3">
              <div className="flex items-center justify-center shrink-0 rounded-md bg-[#1D4ED82E] border border-solid [border-color:#3B82F6] size-[38px]">
                <svg width="18" height="18" viewBox="0 0 20 20" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '18px', height: '18px', flexShrink: 0 }}>
                  <circle cx="10" cy="10" r="7.5" fill="none" stroke="#93C5FD" strokeWidth="1.6" />
                  <path d="M10 6V10L13 12" fill="none" stroke="#93C5FD" strokeWidth="1.6" strokeLinecap="round" />
                </svg>
              </div>
              <div className="flex flex-col gap-[3px]">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    #TF-2047 · GOLDM FUT · Fyers · Commodities
                  </span>
                  <StatusBadge variant="info" label="AWAITING CLOSE" compact={true} />
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                    Session ends 23:30 IST
                  </span>
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Long 2 lots entered at ₹76,840 (18:42 IST). Timing scores &amp; final contract-note fees calculate automatically once the evening commodity session closes.
                </span>
              </div>
            </div>
            <div className="flex items-center shrink-0 gap-3">
              <div className="flex flex-col items-end gap-[2px]">
                <span className="font-['Inter',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                  OPEN P&amp;L (UNCONFIRMED)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] text-profit-text">
                  +₹3,400
                </span>
              </div>
              <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#E2E8F0]">
                  View Live Risk
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow-[1.4] basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Skipped-Signal Counterfactual
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Winners Missed vs Losses Dodged across 14 blocked or skipped signals this month
                  </span>
                </div>
                <StatusBadge variant="ok" label="NET FILTER VALUE +₹14,200" compact={true} />
              </div>
              <svg width="640" height="176" viewBox="0 0 640 176" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '176px', display: 'inline-block', flexShrink: 0 }}>
                <line x1="56" y1="88" x2="620" y2="88" stroke="#323846" strokeWidth="1.2" />
                <line x1="56" y1="36" x2="620" y2="36" stroke="#1C2029" />
                <line x1="56" y1="140" x2="620" y2="140" stroke="#1C2029" />
                <text x="50" y="40" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#6EE7B7">{"+₹24k"}</text>
                <text x="50" y="92" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#E2E8F0">{"₹0"}</text>
                <text x="50" y="144" fontFamily="JetBrains Mono" fontSize="9.5" textAnchor="end" fill="#FDA4AF">{"−₹24k"}</text>
                <rect x="86" y="46" width="84" height="42" rx="4" fill="#10B981" />
                <text x="128" y="40" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹18,400"}</text>
                <text x="128" y="106" fontFamily="Inter" fontSize="10.5" fontWeight="600" textAnchor="middle" fill="#E2E8F0">{"Losses Dodged"}</text>
                <text x="128" y="119" fontFamily="Inter" fontSize="9.5" textAnchor="middle" fill="#6E7788">{"6 risk-blocked"}</text>
                <rect x="218" y="64" width="84" height="24" rx="4" fill="rgb(16 185 129 / 70%)" />
                <text x="260" y="58" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#6EE7B7">{"+₹9,600"}</text>
                <text x="260" y="106" fontFamily="Inter" fontSize="10.5" fontWeight="600" textAnchor="middle" fill="#E2E8F0">{"Dodged (Spread)"}</text>
                <text x="260" y="119" fontFamily="Inter" fontSize="9.5" textAnchor="middle" fill="#6E7788">{"3 wide-book"}</text>
                <rect x="350" y="88" width="84" height="22" rx="4" fill="rgb(245 158 11 / 85%)" />
                <text x="392" y="124" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#FCD34D">{"−₹8,100"}</text>
                <text x="392" y="76" fontFamily="Inter" fontSize="10.5" fontWeight="600" textAnchor="middle" fill="#E2E8F0">{"Winners Missed"}</text>
                <text x="392" y="64" fontFamily="Inter" fontSize="9.5" textAnchor="middle" fill="#6E7788">{"3 slot-locked"}</text>
                <rect x="482" y="88" width="84" height="16" rx="4" fill="rgb(244 63 94 / 80%)" />
                <text x="524" y="118" fontFamily="JetBrains Mono" fontSize="10.5" fontWeight="700" textAnchor="middle" fill="#FDA4AF">{"−₹5,700"}</text>
                <text x="524" y="76" fontFamily="Inter" fontSize="10.5" fontWeight="600" textAnchor="middle" fill="#E2E8F0">{"Manual Skips"}</text>
                <text x="524" y="64" fontFamily="Inter" fontSize="9.5" textAnchor="middle" fill="#6E7788">{"2 hesitation"}</text>
                <text x="340" y="164" fontFamily="JetBrains Mono" fontSize="10" fontWeight="600" textAnchor="middle" fill="#6EE7B7">{"Dodged ₹28,000 − Missed ₹13,800 = Net Protection Value +₹14,200"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                What-If-Followed-Plan Readout
              </span>
              <span className="font-['Inter',system-ui] text-[11.5px] [line-height:16px] inline-block text-text-secondary">
                Compares actual monthly results against removing the 7 flagged discipline mistakes:
              </span>
              <div className="flex flex-col p-3 rounded-md gap-[7px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Actual Net Profit
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    +₹1,24,850
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Fix Chased Entries (3 trades)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-warn-text text-sm/tight">
                    +₹7,510
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Fix Early Exits (3 trades)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                    +₹8,950
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Opening Limit Rule (1 trade)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-info-text text-sm/tight">
                    +₹2,180
                  </span>
                </div>
                <div className="w-full h-px shrink-0 bg-border-subtle" />
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-[12.5px] font-bold inline-block [line-height:16px] text-profit-text">
                    Plan-Disciplined Net Profit
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[13.5px] font-bold inline-block leading-[18px] [color:#10B981]">
                    +₹1,43,490
                  </span>
                </div>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-[10.5px] inline-block leading-[14px] text-text-muted">
                Exact check: 1,24,850 + 7,510 + 8,950 + 2,180 = ₹1,43,490
              </span>
            </div>
          </div>
          <div className="flex items-center justify-between w-full py-3 px-4 rounded-md [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-row)]">
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              Journal Rollups &amp; Timing: &lt; 20 MB/yr · Lakehouse: ~15 GB/yr live (~29 GB 5-yr) · M5 Max · 128 GB
            </span>
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill Trade Journal · 07.2 Exceptions &amp; Reconciliation
            </span>
          </div>
          <InfoCallout tone="partial" title="PARTIAL DAY — 1 EVENING TRADE STILL OPEN" message="Today's stock and index trades are fully settled and scored. 1 MCX Crude Oil position closes at 23:30 IST, so final daily fees and timing grades update automatically after settlement." actionLabel="View Open Trade" />
        </div>
      </div>
    </div>
  );
}
