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

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <div className="flex flex-col w-full bg-bg-canvas">
        <SafetyHeader mode="live" mtmText="+₹18,420.00" deltaText="Delta +68" gammaText="Gamma -0.02" vegaText="Vega +₹9.1k" marginPct="48.2%" cashRatioPct="58.4%" regimeLabel="Steady Uptrend · 84%" unackedAlerts={1} />
        <div className="flex w-full">
          <SidebarNav activeRoute="journal" nodeProfile="M5 Max · 128 GB" />
          <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-5 pb-7 gap-4 px-6">
            <div className="flex justify-between items-center gap-3">
              <div className="flex flex-col gap-1">
                <div className="flex items-center gap-[10px]">
                  <span className="font-['Inter',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                    Trade Journal — Daily Period View
                  </span>
                  <StatusBadge variant="ok" label="MON 28 DEC 2026 · ALL MIS FLAT 15:08" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Intraday timeline, exact post-Budget-2026 fee &amp; slippage waterfall, and entry/exit grading. Zero overnight holds.
                </span>
              </div>
              <div className="flex items-center gap-[10px]">
                <SegmentedControl items={['Daily', 'Weekly', 'Monthly', 'Yearly']} activeIndex={0} size="sm" />
                <SegmentedControl items={['All', 'Broker', 'Strategy', 'Symbol']} activeIndex={0} size="sm" />
              </div>
            </div>
            <div className="flex w-full gap-3">
              <KpiMetricTile label={'DAY NET P&L'} value="+₹18,420" delta="+1.42%" subtext="Gross +₹22,190 · Costs -₹3,770" tone="profit" importance="primary" />
              <KpiMetricTile label="TRADES TAKEN" value="6 MIS" delta="4W / 2L" subtext="34 ideas scored · 28 skipped (<75%)" tone="paper" />
              <KpiMetricTile label="AVG CONVICTION" value="83.4%" delta="HIGH" subtext="Floor 75% · Ranked Top-20/broker" tone="profit" />
              <KpiMetricTile label={'COSTS & SLIPPAGE'} value="-₹3,770" delta="17.0%" subtext="2026 STT ₹2,110 · Fees ₹1,040 · Slip ₹620" tone="warn" />
              <KpiMetricTile label="CAS COMPLIANCE" value="100%" delta="ZERO" subtext={'09:20–15:10 EQ/F&O · 09:10–23:00 MCX'} tone="profit" />
            </div>
            <div className="flex w-full gap-[14px]">
              <div className="flex flex-col grow-[1.4] basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Intraday Cumulative P&amp;L Timeline (IST Contiguous Window)
                </span>
                <svg width="680" height="210" viewBox="0 0 680 210" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '210px', display: 'inline-block', flexShrink: 0 }}>
                  <rect x="0" y="0" width="60" height="175" fill="rgb(245 158 11 / 8%)" />
                  <text x="30" y="18" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9" fill="#FCD34D">{"CAS"}</text>
                  <rect x="615" y="0" width="65" height="175" fill="rgb(245 158 11 / 8%)" />
                  <text x="647" y="18" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9" fill="#FCD34D">{"CAS"}</text>
                  <line x1="60" y1="140" x2="615" y2="140" stroke="#232730" strokeDasharray="4 4" />
                  <line x1="60" y1="90" x2="615" y2="90" stroke="#1C2029" />
                  <line x1="60" y1="40" x2="615" y2="40" stroke="#1C2029" />
                  <path d="M70 140 L140 116 L210 124 L290 88 L370 68 L445 78 L525 46 L595 52 L595 140 Z" fill="rgb(16 185 129 / 14%)" />
                  <path d="M70 140 L140 116 L210 124 L290 88 L370 68 L445 78 L525 46 L595 52" fill="none" stroke="#10B981" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" />
                  <circle cx="140" cy="116" r="4" fill="#10B981" />
                  <circle cx="290" cy="88" r="4" fill="#10B981" />
                  <circle cx="445" cy="78" r="4" fill="#F43F5E" />
                  <circle cx="525" cy="46" r="5" fill="#6EE7B7" />
                  <text x="70" y="194" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"09:20"}</text>
                  <text x="200" y="194" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"11:00"}</text>
                  <text x="340" y="194" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"12:45"}</text>
                  <text x="480" y="194" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"14:15"}</text>
                  <text x="580" y="194" fontFamily="JetBrains Mono" fontSize="10" fill="#FCD34D">{"15:10"}</text>
                </svg>
              </div>
              <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Exact Cost &amp; Slippage Waterfall (2026 Rules)
                </span>
                <svg width="460" height="210" viewBox="0 0 460 210" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '210px', display: 'inline-block', flexShrink: 0 }}>
                  <rect x="20" y="26" width="66" height="140" rx="4" fill="#10B981" />
                  <text x="53" y="18" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6EE7B7">{"+22.2k"}</text>
                  <rect x="102" y="26" width="66" height="28" rx="4" fill="#F43F5E" />
                  <text x="135" y="18" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#FDA4AF">{"-2.1k"}</text>
                  <rect x="184" y="54" width="66" height="16" rx="4" fill="#F59E0B" />
                  <text x="217" y="46" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#FCD34D">{"-1.0k"}</text>
                  <rect x="266" y="70" width="66" height="10" rx="4" fill="#EA580C" />
                  <text x="299" y="62" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#FDBA74">{"-0.6k"}</text>
                  <rect x="348" y="80" width="82" height="86" rx="4" fill="#3B82F6" />
                  <text x="389" y="72" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#93C5FD">{"+18.4k"}</text>
                  <text x="53" y="188" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Gross"}</text>
                  <text x="135" y="188" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"STT/CTT"}</text>
                  <text x="217" y="188" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Exch/GST"}</text>
                  <text x="299" y="188" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Slippage"}</text>
                  <text x="389" y="188" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#F3F5F8">{"Net P&L"}</text>
                </svg>
              </div>
            </div>
            <div className="flex flex-col p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                Today’s Closed Intraday MIS Trades (6 Executed · Sorted by Entry Time)
              </span>
              <div className="flex py-2 px-[10px] rounded-xs [background-color:var(--color-bg-chrome)]">
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[95px] inline-block shrink-0 leading-[14px] text-text-muted">
                  TIME (IST)
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-muted">
                  BROKER · SYMBOL
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[190px] inline-block shrink-0 leading-[14px] text-text-muted">
                  STRATEGY
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[85px] inline-block shrink-0 leading-[14px] text-text-muted">
                  CONV.
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[110px] inline-block shrink-0 leading-[14px] text-text-muted">
                  ENTRY GRADE
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[110px] inline-block shrink-0 leading-[14px] text-text-muted">
                  EXIT GRADE
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[110px] inline-block shrink-0 leading-[14px] text-text-muted">
                  FEES+SLIP
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold text-right grow basis-[0%] inline-block leading-[14px] text-text-muted">
                  NET P&amp;L
                </span>
              </div>
              <div className="flex items-center p-[10px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  09:32–10:14
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Dhan · NIFTY 24500 CE
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[190px] inline-block shrink-0 leading-[14px] text-text-body">
                  Trend Breakout MIS
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[85px] inline-block shrink-0 leading-[14px] text-profit-text">
                  88%
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Optimal (94)
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Good (81)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-warn-text">
                  -₹780
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs text-right font-bold grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  +₹6,420
                </span>
              </div>
              <div className="flex items-center p-[10px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  09:44–11:02
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Zerodha · RELIANCE
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[190px] inline-block shrink-0 leading-[14px] text-text-body">
                  Opening Range Short
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[85px] inline-block shrink-0 leading-[14px] text-profit-text">
                  84%
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Good (82)
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Optimal (91)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-warn-text">
                  -₹410
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs text-right font-bold grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  +₹4,190
                </span>
              </div>
              <div className="flex items-center p-[10px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  10:22–11:18
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Fyers · CRUDEOILM
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[190px] inline-block shrink-0 leading-[14px] text-text-body">
                  Momentum Pullback
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[85px] inline-block shrink-0 leading-[14px] text-profit-text">
                  81%
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Early (-6m)
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Good (79)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-warn-text">
                  -₹640
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs text-right font-bold grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  +₹2,880
                </span>
              </div>
              <div className="flex items-center p-[10px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  11:40–12:25
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Dhan · BANKNIFTY FUT
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[190px] inline-block shrink-0 leading-[14px] text-text-body">
                  VWAP Reclaim Long
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[85px] inline-block shrink-0 leading-[14px] text-profit-text">
                  79%
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Good (80)
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Early (-11m)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-warn-text">
                  -₹890
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs text-right font-bold grow basis-[0%] inline-block leading-[14px] [color:#FDA4AF]">
                  -₹1,420
                </span>
              </div>
              <div className="flex items-center p-[10px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  13:05–14:12
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Zerodha · HDFCBANK
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[190px] inline-block shrink-0 leading-[14px] text-text-body">
                  Mean Reversion MIS
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[85px] inline-block shrink-0 leading-[14px] text-profit-text">
                  86%
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Optimal (92)
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Optimal (89)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-warn-text">
                  -₹360
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs text-right font-bold grow basis-[0%] inline-block leading-[14px] text-profit-text">
                  +₹7,110
                </span>
              </div>
              <div className="flex items-center p-[10px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[95px] inline-block shrink-0 leading-[14px] text-text-secondary">
                  13:30–15:02
                </span>
                <span className="font-['Inter',system-ui] text-xs font-semibold w-[145px] inline-block shrink-0 leading-[14px] text-text-primary">
                  Fyers · GOLDM
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[190px] inline-block shrink-0 leading-[14px] text-text-body">
                  Range Fade Short
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[85px] inline-block shrink-0 leading-[14px] text-profit-text">
                  82%
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Late (+4m)
                </span>
                <span className="font-['Inter',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-text-body">
                  Good (77)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-warn-text">
                  -₹690
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs text-right font-bold grow basis-[0%] inline-block leading-[14px] [color:#FDA4AF]">
                  -₹760
                </span>
              </div>
            </div>
            <InfoCallout tone="info" title="What this day shows" message={'All 6 trades stayed strictly inside contiguous intraday windows (09:20–15:10 IST EQ/F&O, 09:10–23:00 IST MCX). Post-Budget-2026 STT consumed ₹2,110 (56% of total costs). Skipping 28 sub-75% ideas saved an estimated ₹9,400 in choppy churn.'} />
            <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
              Daily Journal · Read-Only Review · Manual Custom Trades Disabled · ~15 GB/yr live (~29 GB 5-yr)
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
