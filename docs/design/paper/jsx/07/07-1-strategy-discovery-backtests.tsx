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
      <SafetyHeader mode="paper" device="desktop" mtmText="+₹42,680.00" deltaText="Delta +38" gammaText="Gamma -0.02" vegaText="Vega +₹6.2k" marginPct="38.4%" cashRatioPct="61.6%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="strategy-lab" actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-1">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
                  Strategy Discovery
                </span>
                <StatusBadge variant="paper" label="BACKTEST RESULTS · PAPER" compact={true} />
                <StatusBadge variant="ok" label="RUN COMPLETE · 06:14 IST" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Overnight search tested 420 rule ideas across 3 segment-locked brokers using realistic brokerage, STT, taxes, and fill slippage.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center py-[7px] px-3 rounded-sm gap-[6px] bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
                  Last run: 28 Dec 2026 · 06:14 IST
                </span>
              </div>
              <div className="flex items-center py-[7px] px-[14px] rounded-sm gap-[6px] bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Run New Search
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="IDEAS TESTED (7D)" value="420" delta="1,284 skipped" subtext="Duplicates skipped via saved fingerprints" tone="neutral" importance="primary" infoHint={true} />
            <KpiMetricTile label="PASSED REAL FEES" value="18" delta="4.3% pass rate" subtext={'Beat brokerage, taxes & 1.5x slippage'} tone="paper" />
            <KpiMetricTile label="READY FOR PAPER" value="3" delta="2 fundable now" subtext="1 per broker max · 1 needs more Dhan cash" tone="profit" />
            <KpiMetricTile label={'STORAGE & CACHE'} value="8.4 GB" delta="~15 GB/yr live" subtext="11.8 GB/yr prices + 2.0 GB/yr summaries" tone="warn" />
          </div>
          <div className="flex flex-col py-4 px-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-semibold inline-block leading-[18px] text-text-primary">
                  Screening Funnel — From Raw Ideas to Paper-Ready
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Every idea must survive strict fees, sudden volatility checks, and unseen future-month data before showing up here.
                </span>
              </div>
              <div className="flex items-center gap-2">
                <span className="inline-block py-[3px] px-2 rounded-xs bg-[#10B9811F] border border-solid border-[#10B98159]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                    3 / 420 SURVIVED (0.71%)
                  </span>
                </span>
              </div>
            </div>
            <svg width="1136" height="126" viewBox="0 0 1136 126" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1136px', height: '126px', flexShrink: 0 }}>
              <line x1="0" y1="20" x2="1136" y2="20" stroke="#1C2029" />
              <line x1="0" y1="64" x2="1136" y2="64" stroke="#1C2029" />
              <line x1="0" y1="108" x2="1136" y2="108" stroke="#1C2029" />
              <rect x="4" y="18" width="212" height="72" rx="6" fill="#181B22" stroke="#323846" />
              <rect x="4" y="18" width="212" height="4" rx="2" fill="#6E7788" />
              <text x="18" y="42" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"1. RAW IDEAS TESTED"}</text>
              <text x="18" y="70" fontFamily="JetBrains Mono" fontSize="24" fontWeight="700" fill="#F3F5F8">{"420"}</text>
              <text x="82" y="69" fontFamily="JetBrains Mono" fontSize="11" fill="#6E7788">{"100.0%"}</text>
              <text x="18" y="83" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Across 3 broker segments"}</text>
              <path d="M220 54 L236 54 M231 48 L237 54 L231 60" fill="none" stroke="#323846" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
              <rect x="242" y="24" width="206" height="60" rx="6" fill="#181B22" stroke="#323846" />
              <rect x="242" y="24" width="164" height="4" rx="2" fill="#3B82F6" />
              <text x="256" y="46" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#93C5FD">{"2. BEAT FEES & SLIPPAGE"}</text>
              <text x="256" y="71" fontFamily="JetBrains Mono" fontSize="22" fontWeight="700" fill="#F3F5F8">{"112"}</text>
              <text x="314" y="70" fontFamily="JetBrains Mono" fontSize="11" fill="#6E7788">{"26.7%"}</text>
              <path d="M452 54 L468 54 M463 48 L469 54 L463 60" fill="none" stroke="#323846" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
              <rect x="474" y="29" width="206" height="50" rx="6" fill="#181B22" stroke="#323846" />
              <rect x="474" y="29" width="110" height="4" rx="2" fill="#F59E0B" />
              <text x="488" y="50" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#FCD34D">{"3. SURVIVED UNSEEN DATA"}</text>
              <text x="488" y="70" fontFamily="JetBrains Mono" fontSize="20" fontWeight="700" fill="#F3F5F8">{"18"}</text>
              <text x="530" y="69" fontFamily="JetBrains Mono" fontSize="11" fill="#6E7788">{"4.3% (no luck bias)"}</text>
              <path d="M684 54 L700 54 M695 48 L701 54 L695 60" fill="none" stroke="#323846" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
              <rect x="706" y="33" width="200" height="42" rx="6" fill="#181B22" stroke="rgb(16 185 129 / 45%)" />
              <rect x="706" y="33" width="60" height="4" rx="2" fill="#10B981" />
              <text x="720" y="53" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#6EE7B7">{"4. LOW WORST DROP"}</text>
              <text x="720" y="68" fontFamily="JetBrains Mono" fontSize="17" fontWeight="700" fill="#F3F5F8">{"7"}</text>
              <text x="744" y="68" fontFamily="JetBrains Mono" fontSize="11" fill="#6E7788">{"Max drop < 10%"}</text>
              <path d="M910 54 L926 54 M921 48 L927 54 L921 60" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
              <rect x="932" y="24" width="200" height="60" rx="6" fill="rgb(16 185 129 / 12%)" stroke="#10B981" strokeWidth="1.5" />
              <text x="946" y="45" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#6EE7B7">{"5. READY FOR PAPER"}</text>
              <text x="946" y="72" fontFamily="JetBrains Mono" fontSize="24" fontWeight="700" fill="#10B981">{"3"}</text>
              <text x="974" y="70" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"1 per broker slot"}</text>
              <text x="18" y="116" fontFamily="Inter" fontSize="11" fill="#6E7788">{"Dropped 308: killed by brokerage, STT & slippage  ·  Dropped 94: failed unseen test months  ·  Dropped 11: too shaky during sharp swings  ·  Dropped 4: duplicate behavior"}</text>
            </svg>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-semibold inline-block leading-[18px] text-text-primary">
                    Yearly Return vs Worst Drop
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Best ideas sit top-left: higher return with smaller peak-to-trough drop.
                  </span>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <div className="flex items-center gap-1">
                    <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981] size-2" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                      Ready (3)
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#3B82F6] size-[7px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                      Passed (15)
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-[calc(infinity*1px)] shrink-0 bg-[#4B5563] size-[6px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-text-muted">
                      Rejected
                    </span>
                  </div>
                </div>
              </div>
              <svg width="530" height="236" viewBox="0 0 530 236" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', height: '236px', flexShrink: '0', display: 'inline-block' }}>
                <defs><linearGradient id="_aKTO_sweetSpotGrad" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stopColor="#10B981" stopOpacity="0.14" /><stop offset="100%" stopColor="#10B981" stopOpacity="0.02" /></linearGradient></defs>
                <rect x="44" y="12" width="218" height="106" rx="4" fill="url(#_aKTO_sweetSpotGrad)" stroke="#10B98140" strokeDasharray="3 3" />
                <text x="52" y="25" fontFamily="Inter" fontSize="9" fontWeight="700" fill="#6EE7B7">{"SWEET SPOT (HIGH RETURN · LOW DROP)"}</text>
                <line x1="44" y1="12" x2="516" y2="12" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="44" y1="65" x2="516" y2="65" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="44" y1="118" x2="516" y2="118" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="44" y1="171" x2="516" y2="171" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="44" y1="208" x2="516" y2="208" stroke="#323846" />
                <line x1="44" y1="12" x2="44" y2="208" stroke="#323846" />
                <line x1="162" y1="12" x2="162" y2="208" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="280" y1="12" x2="280" y2="208" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="398" y1="12" x2="398" y2="208" stroke="#1C2029" strokeDasharray="3 3" />
                <text x="6" y="16" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"+40%"}</text>
                <text x="6" y="69" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"+25%"}</text>
                <text x="6" y="122" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"+10%"}</text>
                <text x="16" y="175" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"0%"}</text>
                <text x="10" y="210" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"-10%"}</text>
                <text x="40" y="226" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"0%"}</text>
                <text x="150" y="226" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"-5%"}</text>
                <text x="266" y="226" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"-10%"}</text>
                <text x="382" y="226" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"-15%"}</text>
                <text x="492" y="226" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"-20%"}</text>
                <circle cx="195" cy="148" r="3" fill="#4B5563" />
                <circle cx="230" cy="162" r="3" fill="#4B5563" />
                <circle cx="268" cy="138" r="3" fill="#4B5563" />
                <circle cx="310" cy="154" r="3" fill="#4B5563" />
                <circle cx="342" cy="176" r="3" fill="#4B5563" />
                <circle cx="385" cy="128" r="3" fill="#4B5563" />
                <circle cx="420" cy="164" r="3" fill="#4B5563" />
                <circle cx="456" cy="186" r="3" fill="#4B5563" />
                <circle cx="290" cy="112" r="3" fill="#4B5563" />
                <circle cx="364" cy="96" r="3" fill="#4B5563" />
                <circle cx="408" cy="144" r="3" fill="#4B5563" />
                <circle cx="478" cy="152" r="3" fill="#4B5563" />
                <circle cx="242" cy="190" r="3" fill="#4B5563" />
                <circle cx="318" cy="184" r="3" fill="#4B5563" />
                <circle cx="440" cy="110" r="3" fill="#4B5563" />
                <circle cx="176" cy="170" r="3" fill="#4B5563" />
                <circle cx="155" cy="98" r="4" fill="#3B82F6D1" />
                <circle cx="188" cy="88" r="4" fill="#3B82F6D1" />
                <circle cx="212" cy="96" r="4" fill="#3B82F6D1" />
                <circle cx="172" cy="110" r="4" fill="#3B82F6D1" />
                <circle cx="234" cy="80" r="4" fill="#3B82F6D1" />
                <circle cx="204" cy="114" r="4" fill="#3B82F6D1" />
                <circle cx="140" cy="112" r="4" fill="#3B82F6D1" />
                <circle cx="122" cy="60" r="6.5" fill="#10B981" stroke="#F3F5F8" strokeWidth="1.5" />
                <circle cx="178" cy="42" r="6.5" fill="#10B981" stroke="#062016" strokeWidth="1.5" />
                <circle cx="148" cy="80" r="6.5" fill="#10B981" stroke="#062016" strokeWidth="1.5" />
                <path d="M128 57L278 32" fill="none" stroke="#10B981" strokeDasharray="2 2" />
                <path d="M185 43L278 52" fill="none" stroke="#10B981" strokeDasharray="2 2" />
                <path d="M155 80L278 72" fill="none" stroke="#10B981" strokeDasharray="2 2" />
                <rect x="278" y="18" width="232" height="66" rx="6" fill="#181B22" stroke="#323846" />
                <circle cx="290" cy="32" r="4" fill="#10B981" />
                <text x="300" y="35" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6EE7B7">{"Opening-Range Pullback (Z) · +28.4%"}</text>
                <circle cx="290" cy="52" r="4" fill="#10B981" />
                <text x="300" y="55" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6EE7B7">{"NIFTY Iron Condor (D) · +32.1%"}</text>
                <circle cx="290" cy="72" r="4" fill="#10B981" />
                <text x="300" y="75" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6EE7B7">{"Gold Breakout (F) · +21.7%"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-semibold inline-block leading-[18px] text-text-primary">
                    Search Coverage Map
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Tracks which rule families and time windows have already been checked.
                  </span>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-info-text">
                  68% explored
                </span>
              </div>
              <svg width="530" height="198" viewBox="0 0 530 198" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '530px', height: '198px', flexShrink: 0 }}>
                <text x="116" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"9:15-10:30"}</text>
                <text x="196" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"10:30-12:00"}</text>
                <text x="284" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"12:00-13:30"}</text>
                <text x="372" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"13:30-15:15"}</text>
                <text x="462" y="14" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"MCX Eve"}</text>
                <text x="4" y="45" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Trend Pullback"}</text>
                <rect x="110" y="26" width="76" height="28" rx="4" fill="#10B981D9" />
                <text x="128" y="44" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#062016">{"WINNER"}</text>
                <rect x="194" y="26" width="76" height="28" rx="4" fill="#3B82F68C" />
                <rect x="278" y="26" width="76" height="28" rx="4" fill="#232730" />
                <rect x="362" y="26" width="76" height="28" rx="4" fill="#181B22" stroke="#232730" />
                <rect x="446" y="26" width="76" height="28" rx="4" fill="#3B82F68C" />
                <text x="4" y="81" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Option Income"}</text>
                <rect x="110" y="62" width="76" height="28" rx="4" fill="#F43F5E73" />
                <rect x="194" y="62" width="76" height="28" rx="4" fill="#10B981D9" />
                <text x="212" y="80" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#062016">{"WINNER"}</text>
                <rect x="278" y="62" width="76" height="28" rx="4" fill="#3B82F68C" />
                <rect x="362" y="62" width="76" height="28" rx="4" fill="#F43F5E73" />
                <rect x="446" y="62" width="76" height="28" rx="4" fill="#181B22" stroke="#232730" />
                <text x="4" y="117" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Range Breakout"}</text>
                <rect x="110" y="98" width="76" height="28" rx="4" fill="#F43F5E73" />
                <rect x="194" y="98" width="76" height="28" rx="4" fill="#232730" />
                <rect x="278" y="98" width="76" height="28" rx="4" fill="#181B22" stroke="#232730" />
                <rect x="362" y="98" width="76" height="28" rx="4" fill="#3B82F68C" />
                <rect x="446" y="98" width="76" height="28" rx="4" fill="#10B981D9" />
                <text x="464" y="116" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#062016">{"WINNER"}</text>
                <text x="4" y="153" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Mean Reversion"}</text>
                <rect x="110" y="134" width="76" height="28" rx="4" fill="#F43F5E73" />
                <rect x="194" y="134" width="76" height="28" rx="4" fill="#F43F5E73" />
                <rect x="278" y="134" width="76" height="28" rx="4" fill="#3F4452" />
                <rect x="362" y="134" width="76" height="28" rx="4" fill="#3F4452" />
                <rect x="446" y="134" width="76" height="28" rx="4" fill="#181B22" stroke="#232730" />
                <text x="4" y="187" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Gap Fade"}</text>
                <rect x="110" y="168" width="76" height="26" rx="4" fill="#3F4452" />
                <rect x="194" y="168" width="76" height="26" rx="4" fill="#181B22" stroke="#232730" />
                <rect x="278" y="168" width="76" height="26" rx="4" fill="#181B22" stroke="#232730" />
                <rect x="362" y="168" width="76" height="26" rx="4" fill="#232730" />
                <rect x="446" y="168" width="76" height="26" rx="4" fill="#181B22" stroke="#232730" />
              </svg>
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-3">
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 bg-bg-elevated border border-solid [border-color:#323846] size-[10px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Unexplored
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 bg-[#3B82F68C] size-[10px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Testing
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 [background-color:#10B981] size-[10px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Winner
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 bg-[#F43F5E73] size-[10px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Dead End
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 bg-[#3F4452] size-[10px]" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Retired
                    </span>
                  </div>
                </div>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Next focus: Range Breakout midday
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-[10px]">
              <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                3 Top Paper-Ready Strategies
              </span>
              <StatusBadge variant="ok" label="TOP-20 MIS / BROKER" compact={true} />
            </div>
            <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
              Broker cash fetched live at 06:12 IST · includes 2.5× worst-drop safety buffer
            </span>
          </div>
          <div className="flex w-full gap-3">
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface [border-width:1.5px] border-solid [border-color:#3B82F6]">
              <div className="flex items-center justify-between">
                <StatusBadge variant="pinned" label="ZERODHA · STOCKS" compact={true} />
                <StatusBadge variant="ok" label="CAN FUND? YES" compact={true} />
              </div>
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Opening-Range Pullback · v4
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Symbol: RELIANCE · Zerodha MIS · Intraday only (flat 15:10 IST)
                </span>
              </div>
              <svg width="340" height="58" viewBox="0 0 340 58" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '340px', height: '58px', flexShrink: 0 }}>
                <line x1="0" y1="46" x2="340" y2="46" stroke="#1C2029" />
                <path d="M2 48 L36 42 L72 45 L108 33 L144 36 L180 26 L216 29 L252 17 L288 20 L338 6" fill="none" stroke="#10B981" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
                <path d="M2 48 L36 42 L72 45 L108 33 L144 36 L180 26 L216 29 L252 17 L288 20 L338 6 L338 56 L2 56 Z" fill="#10B9811A" />
              </svg>
              <div className="flex gap-2">
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    YEARLY NET
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] [color:#10B981]">
                    +28.4%
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    WORST DROP
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    -4.8%
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    WIN RATE
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    58%
                  </span>
                </div>
              </div>
              <div className="flex flex-col py-2 px-[10px] rounded-sm gap-1 bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Min Required + 2.5× Buffer
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    ₹2,40,000
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Live Zerodha Cash
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                    ₹4,15,000
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                  Expanded below ↓
                </span>
                <div className="py-[6px] px-3 rounded-sm bg-paper">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-white">
                    Send to Paper
                  </span>
                </div>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <StatusBadge variant="warn" label={'DHAN · F&O'} compact={true} />
                <StatusBadge variant="danger" label="CAN FUND? NO" compact={true} />
              </div>
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  NIFTY Iron Condor · Weekly
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Symbol: NIFTY · Dhan MIS · Defined risk (flat 15:05 expiry)
                </span>
              </div>
              <svg width="340" height="58" viewBox="0 0 340 58" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '340px', height: '58px', flexShrink: 0 }}>
                <line x1="0" y1="46" x2="340" y2="46" stroke="#1C2029" />
                <path d="M2 46 L42 40 L84 36 L126 39 L168 29 L210 25 L252 28 L294 14 L338 9" fill="none" stroke="#10B981" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
                <path d="M2 46 L42 40 L84 36 L126 39 L168 29 L210 25 L252 28 L294 14 L338 9 L338 56 L2 56 Z" fill="#10B9811A" />
              </svg>
              <div className="flex gap-2">
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    YEARLY NET
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] [color:#10B981]">
                    +32.1%
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    WORST DROP
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    -6.4%
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    WIN RATE
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    71%
                  </span>
                </div>
              </div>
              <div className="flex flex-col py-2 px-[10px] rounded-sm gap-1 bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Min Required + 2.5× Buffer
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    ₹4,80,000
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Live Dhan Cash (short ₹1.7L)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-[#FB7185]">
                    ₹3,10,000
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Inspect Rules
                </span>
                <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    Paper Only
                  </span>
                </div>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <StatusBadge variant="info" label="FYERS · COMMODITIES" compact={true} />
                <StatusBadge variant="ok" label="CAN FUND? YES" compact={true} />
              </div>
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Gold Evening Breakout · v2
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Symbol: GOLDM · Fyers MIS · Non-agri (flat 23:00 IST)
                </span>
              </div>
              <svg width="340" height="58" viewBox="0 0 340 58" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '340px', height: '58px', flexShrink: 0 }}>
                <line x1="0" y1="46" x2="340" y2="46" stroke="#1C2029" />
                <path d="M2 50 L48 44 L96 42 L144 46 L192 31 L240 27 L288 22 L338 14" fill="none" stroke="#10B981" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
                <path d="M2 50 L48 44 L96 42 L144 46 L192 31 L240 27 L288 22 L338 14 L338 56 L2 56 Z" fill="#10B9811A" />
              </svg>
              <div className="flex gap-2">
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    YEARLY NET
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] [color:#10B981]">
                    +21.7%
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    WORST DROP
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    -5.3%
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] gap-px">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    WIN RATE
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    54%
                  </span>
                </div>
              </div>
              <div className="flex flex-col py-2 px-[10px] rounded-sm gap-1 bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Min Required + 2.5× Buffer
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    ₹1,85,000
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Live Fyers Cash
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                    ₹2,60,000
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Inspect Rules
                </span>
                <div className="py-[6px] px-3 rounded-sm bg-paper">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-white">
                    Send to Paper
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col p-5 rounded-md gap-4 bg-bg-surface [border-width:1.5px] border-solid [border-color:#3B82F6]">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[3px]">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                    Expanded View: Opening-Range Pullback · v4
                  </span>
                  <StatusBadge variant="pinned" label="ZERODHA · STOCKS · RELIANCE" compact={true} />
                  <StatusBadge variant="ok" label="PASSED ALL 5 GATES" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Plain-English entry, exit, and stop rules tested across 36 months (Jan 2024 – Dec 2026) with live brokerage &amp; tax rates.
                </span>
              </div>
              <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  Collapse ▲
                </span>
              </div>
            </div>
            <div className="flex flex-col p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] font-semibold inline-block text-info-text text-sm/tight">
                How This Strategy Decides Each Trade (Plain-English Flow)
              </span>
              <svg width="1090" height="106" viewBox="0 0 1090 106" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1090px', height: '106px', flexShrink: 0 }}>
                <rect x="4" y="16" width="212" height="72" rx="6" fill="#181B22" stroke="#323846" />
                <text x="16" y="36" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#6E7788">{"1. WAIT (09:15–09:30 IST)"}</text>
                <text x="16" y="56" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#F3F5F8">{"Record first 15-min high/low"}</text>
                <text x="16" y="74" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Skip if opening gap > 2.0%"}</text>
                <path d="M220 52 L242 52 M236 46 L243 52 L236 58" fill="none" stroke="#3B82F6" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                <rect x="248" y="16" width="224" height="72" rx="6" fill="rgb(29 78 216 / 16%)" stroke="#3B82F6" />
                <text x="260" y="36" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#93C5FD">{"2. ENTRY CHECK"}</text>
                <text x="260" y="56" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#F3F5F8">{"Breaks high, then dips to mid"}</text>
                <text x="260" y="74" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Buy 1 lot size · Volume > 1.2x avg"}</text>
                <path d="M476 52 L500 52 M494 46 L501 52 L494 58" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                <rect x="506" y="4" width="268" height="44" rx="6" fill="rgb(16 185 129 / 12%)" stroke="#10B981" />
                <text x="518" y="23" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#6EE7B7">{"3A. PROFIT TARGET"}</text>
                <text x="518" y="39" fontFamily="Inter" fontSize="11" fill="#F3F5F8">{"Exit at +2.1× stop distance (avg +₹6,420)"}</text>
                <rect x="506" y="56" width="268" height="44" rx="6" fill="rgb(244 63 94 / 12%)" stroke="#F43F5E" />
                <text x="518" y="75" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#FDA4AF">{"3B. HARD STOP-LOSS"}</text>
                <text x="518" y="91" fontFamily="Inter" fontSize="11" fill="#F3F5F8">{"Exit at -0.8× day swing (max -₹3,050)"}</text>
                <path d="M778 52 L804 52 M798 46 L805 52 L798 58" fill="none" stroke="#F59E0B" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                <rect x="810" y="16" width="272" height="72" rx="6" fill="#181B22" stroke="#D97706" />
                <text x="822" y="36" fontFamily="Inter" fontSize="10" fontWeight="700" fill="#FCD34D">{"4. DAILY SAFETY EXIT"}</text>
                <text x="822" y="56" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#F3F5F8">{"Flat by 15:10 IST no matter what"}</text>
                <text x="822" y="74" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Max 2 trades/day · Stops after 2 losses"}</text>
              </svg>
            </div>
            <div className="flex gap-4">
              <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-2 bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                  Fee &amp; Slippage Realism Scorecard
                </span>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Gross Yearly Profit (before costs)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-text-primary text-sm/tight">
                    +₹1,02,400
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Brokerage, STT, GST &amp; Stamp Duty
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block [color:#FDA4AF] text-sm/tight">
                    -₹18,620
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Assumed 1.5× Slippage Penalty (3.1 bps)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block [color:#FDA4AF] text-sm/tight">
                    -₹15,540
                  </span>
                </div>
                <div className="flex justify-between pt-[6px] border-t border-t-solid border-t-border-subtle">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                    Realistic Net Yearly Profit
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-base/tight">
                    +₹68,240 (+28.4%)
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Even if actual fills are 2× worse than normal, yearly profit stays +₹52,700.
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-2 bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-base/tight">
                  Unseen Future-Month Test Bars (No Peeking)
                </span>
                <svg width="490" height="106" viewBox="0 0 490 106" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '490px', height: '106px', flexShrink: 0 }}>
                  <line x1="0" y1="68" x2="490" y2="68" stroke="#323846" />
                  <line x1="0" y1="22" x2="490" y2="22" stroke="#1C2029" />
                  <rect x="18" y="34" width="58" height="34" rx="3" fill="#10B981D9" />
                  <text x="27" y="29" fontFamily="JetBrains Mono" fontSize="10" fill="#6EE7B7">{"+4.1%"}</text>
                  <text x="24" y="84" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Jul 26"}</text>
                  <rect x="96" y="42" width="58" height="26" rx="3" fill="#10B981D9" />
                  <text x="105" y="37" fontFamily="JetBrains Mono" fontSize="10" fill="#6EE7B7">{"+2.9%"}</text>
                  <text x="102" y="84" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Aug 26"}</text>
                  <rect x="174" y="68" width="58" height="14" rx="3" fill="#F43F5ED9" />
                  <text x="182" y="96" fontFamily="JetBrains Mono" fontSize="10" fill="#FDA4AF">{"-1.2%"}</text>
                  <text x="182" y="61" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Sep 26"}</text>
                  <rect x="252" y="26" width="58" height="42" rx="3" fill="#10B981D9" />
                  <text x="261" y="21" fontFamily="JetBrains Mono" fontSize="10" fill="#6EE7B7">{"+5.4%"}</text>
                  <text x="260" y="84" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Oct 26"}</text>
                  <rect x="330" y="38" width="58" height="30" rx="3" fill="#10B981D9" />
                  <text x="339" y="33" fontFamily="JetBrains Mono" fontSize="10" fill="#6EE7B7">{"+3.6%"}</text>
                  <text x="338" y="84" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Nov 26"}</text>
                  <rect x="408" y="48" width="58" height="20" rx="3" fill="#10B981D9" />
                  <text x="417" y="43" fontFamily="JetBrains Mono" fontSize="10" fill="#6EE7B7">{"+2.2%"}</text>
                  <text x="416" y="84" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Dec 26"}</text>
                </svg>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                  5 of 6 unseen months profitable · worst month only -1.2%.
                </span>
              </div>
            </div>
            <div className="flex items-center py-3 px-[14px] rounded-md gap-3 bg-[#1D4ED81F] border border-solid border-[#3B82F659]">
              <div className="w-[6px] h-[34px] shrink-0 rounded-xs [background-color:#3B82F6]" />
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.04em] inline-block leading-[14px] text-info-text">
                  WHAT THIS MEANS
                </span>
                <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#E2E8F0]">
                  This idea trades calmly in the morning, caps every loss at ~₹3,050, and made money in 5 of the last 6 months it had never seen before. Next step: run 20 days in Paper Practice before considering real money.
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between py-[14px] px-[18px] rounded-md gap-4 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex flex-col gap-[3px]">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                  Already-Tested Duplicate Savings
                </span>
                <span className="inline-block py-[2px] px-[7px] rounded-xs bg-[#10B9811F]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    1,284 SKIPPED · SAVED 4.2 HRS
                  </span>
                </span>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Search cache: 8.4 GB of 2–16 GB cap · 90d old losing traces auto-trimmed (hashes &amp; scores kept forever so nothing is re-tested).
              </span>
            </div>
            <div className="flex flex-col w-sidebar shrink-0 gap-1">
              <div className="flex justify-between">
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Cache usage
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-primary">
                  8.4 / 16 GB
                </span>
              </div>
              <div className="w-sidebar h-2 flex rounded-xs overflow-clip min-h-[0px] shrink-0 bg-bg-elevated">
                <div className="w-[116px] h-2 rounded-xs shrink-0 [background-color:#3B82F6]" />
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · Strategy Discovery · ~15 GB/yr live (~29 GB 5-yr bootstrap · &lt;= 45 GB cap)
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              M5 Max · 128 GB · Auto-Tuned · 28 Dec 2026 06:14 IST
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
