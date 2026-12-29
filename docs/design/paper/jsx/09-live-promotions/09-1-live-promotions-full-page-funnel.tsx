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
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" cashBreach={false} regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="lifecycle" collapsed={false} actionBadge={2} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-center justify-between gap-4">
            <div className="flex flex-col min-w-[0px] gap-[5px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
                  Live Promotions
                </span>
                <StatusBadge variant="warn" label="1 READY FOR REVIEW" dot={true} />
                <StatusBadge variant="neutral" label="TOP-20 MIS / BROKER" compact={true} dot={false} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Move proven practice strategies up to real money one careful step at a time. Stepping up needs your 6-digit phone code; stepping down is instant.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-surface border border-solid [border-color:#323846]">
                <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                  <path d="M2.5 4.5H13.5M2.5 8H10.5M2.5 11.5H8.5" fill="none" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-text-primary text-sm/tight">
                  Promotion Rules
                </span>
              </div>
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                  <path d="M3 5.5H12.5M10 3L12.5 5.5L10 8M13 10.5H3.5M6 8L3.5 10.5L6 13" fill="none" stroke="#93C5FD" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-info-text text-sm/tight">
                  Switch Broker
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="READY FOR REVIEW" value="1" delta="10/10 PASSED" subtext="Nifty Iron Fly · awaiting phone code" tone="warn" importance="primary" infoHint={true} />
            <KpiMetricTile label="LIVE BROKER SLOTS" value="3 / 3" delta="ALL ACTIVE" subtext="Top-20 ranked MIS ideas/broker" tone="live" />
            <KpiMetricTile label="PRACTICE TRACKING" value="6" delta="+2 THIS WK" subtext={'Need 30+ days & 60+ trades'} tone="paper" />
            <KpiMetricTile label="LIVE CASH BUFFER" value="₹8,42,000" delta="2.7× AVG" subtext="Target buffer: 2.5× min required" tone="profit" />
          </div>
          <div className="flex flex-col py-4 px-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold [line-height:20px] inline-block text-text-primary">
                  9-Stage Paper-to-Live Step Ladder
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Every strategy climbs slowly with a phone code and can step down instantly if performance cools off.
                </span>
              </div>
              <div className="flex items-center shrink-0 gap-[14px]">
                <div className="flex items-center gap-[6px]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#3B82F6] size-2" />
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Phone code to move up
                  </span>
                </div>
                <div className="flex items-center gap-[6px]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#F59E0B] size-2" />
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    No code to step down
                  </span>
                </div>
              </div>
            </div>
            <svg width="1140" height="242" viewBox="0 0 1140 242" xmlns="http://www.w3.org/2000/svg" style={{ width: '100%', display: 'inline-block', height: '242px', flexShrink: 0 }}>
              <rect x="1" y="1" width="1138" height="240" rx="8" fill="#0E1014" stroke="#232730" />
              <text x="18" y="24" fontFamily="Inter" fontSize="10" fontWeight="600" letterSpacing="0.8" fill="#6E7788">{"FORWARD CLIMB PATH (REQUIRES 6-DIGIT PHONE CODE)"}</text>
              <line x1="168" y1="66" x2="220" y2="66" stroke="#3B82F6" strokeWidth="2" />
              <polygon points="216,61 226,66 216,71" fill="#3B82F6" />
              <line x1="398" y1="66" x2="450" y2="66" stroke="#10B981" strokeWidth="2" />
              <polygon points="446,61 456,66 446,71" fill="#10B981" />
              <line x1="628" y1="66" x2="680" y2="66" stroke="#10B981" strokeWidth="2" />
              <polygon points="676,61 686,66 676,71" fill="#10B981" />
              <line x1="858" y1="66" x2="910" y2="66" stroke="#E11D48" strokeWidth="2" />
              <polygon points="906,61 916,66 906,71" fill="#E11D48" />
              <path d="M1017 96 L1017 116 L126 116 L126 154" fill="none" stroke="#F59E0B" strokeWidth="1.6" strokeDasharray="5 4" />
              <polygon points="121,150 126,159 131,150" fill="#F59E0B" />
              <rect x="462" y="106" width="188" height="19" rx="9" fill="#0E1014" stroke="#D97706" />
              <text x="556" y="119" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fontWeight="600" fill="#FCD34D">{"If results dip → step down safely"}</text>
              <text x="150" y="148" fontFamily="Inter" fontSize="10" fontWeight="600" letterSpacing="0.8" fill="#6E7788">{"SLOW DOWN, PROTECT & EXIT PATH (NO PHONE CODE NEEDED)"}</text>
              <line x1="234" y1="190" x2="288" y2="190" stroke="#F59E0B" strokeWidth="2" />
              <polygon points="284,185 294,190 284,195" fill="#F59E0B" />
              <line x1="484" y1="190" x2="538" y2="190" stroke="#6E7788" strokeWidth="2" />
              <polygon points="534,185 544,190 534,195" fill="#6E7788" />
              <line x1="734" y1="190" x2="788" y2="190" stroke="#6E7788" strokeWidth="2" />
              <polygon points="784,185 794,190 784,195" fill="#6E7788" />
              <rect x="18" y="36" width="150" height="60" rx="8" fill="#121A2B" stroke="#1D4ED8" strokeWidth="1.5" />
              <circle cx="148" cy="54" r="11" fill="#1D4ED8" />
              <text x="148" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FFFFFF">{"6"}</text>
              <text x="30" y="58" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#93C5FD">{"Practice"}</text>
              <text x="30" y="73" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#93C5FD">{"Tracking"}</text>
              <text x="30" y="88" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 1 · Fake money"}</text>
              <rect x="228" y="36" width="170" height="60" rx="8" fill="#211A0E" stroke="#F59E0B" strokeWidth="2" />
              <circle cx="378" cy="54" r="11" fill="#F59E0B" />
              <text x="378" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#0A0B0D">{"1"}</text>
              <text x="240" y="58" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#FDE68A">{"Ready for Review"}</text>
              <text x="240" y="74" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#F59E0B">{"10/10 checks passed"}</text>
              <text x="240" y="88" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Stage 2 · Needs code"}</text>
              <rect x="458" y="36" width="170" height="60" rx="8" fill="#101E1A" stroke="#10B981" strokeWidth="1.5" />
              <circle cx="608" cy="54" r="11" fill="#10B981" />
              <text x="608" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#0A0B0D">{"1"}</text>
              <text x="470" y="58" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#6EE7B7">{"Small Live"}</text>
              <text x="470" y="74" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"25% size · Fyers"}</text>
              <text x="470" y="88" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 3 · Live starter"}</text>
              <rect x="688" y="36" width="170" height="60" rx="8" fill="#101E1A" stroke="#10B981" strokeWidth="1.5" />
              <circle cx="838" cy="54" r="11" fill="#10B981" />
              <text x="838" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#0A0B0D">{"1"}</text>
              <text x="700" y="58" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#6EE7B7">{"Medium Live"}</text>
              <text x="700" y="74" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"50% size · Dhan"}</text>
              <text x="700" y="88" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 4 · Scaling up"}</text>
              <rect x="918" y="36" width="198" height="60" rx="8" fill="#261119" stroke="#E11D48" strokeWidth="2" />
              <circle cx="1096" cy="54" r="11" fill="#BE123C" />
              <text x="1096" y="58" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FFFFFF">{"1"}</text>
              <text x="930" y="58" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#FDA4AF">{"Full Live"}</text>
              <text x="930" y="74" fontFamily="Inter" fontSize="10" fill="#E2E8F0">{"100% size · Zerodha"}</text>
              <text x="930" y="88" fontFamily="Inter" fontSize="10" fill="#FB7185">{"Stage 5 · Real money peak"}</text>
              <rect x="18" y="160" width="216" height="60" rx="8" fill="#211A0E" stroke="#D97706" strokeWidth="1.5" />
              <circle cx="214" cy="178" r="11" fill="#D97706" />
              <text x="214" y="182" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#0A0B0D">{"1"}</text>
              <text x="30" y="182" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#FCD34D">{"Watchlist"}</text>
              <text x="30" y="198" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Size cut in half automatically"}</text>
              <text x="30" y="212" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 6 · Monitoring dip"}</text>
              <rect x="294" y="160" width="190" height="60" rx="8" fill="#181B22" stroke="#D97706" strokeWidth="1.2" strokeDasharray="4 3" />
              <circle cx="464" cy="178" r="11" fill="#323846" />
              <text x="464" y="182" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#F3F5F8">{"0"}</text>
              <text x="306" y="182" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#FDE68A">{"Winding Down"}</text>
              <text x="306" y="198" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"No new entries · close open"}</text>
              <text x="306" y="212" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 7 · Safe exit"}</text>
              <rect x="544" y="160" width="190" height="60" rx="8" fill="#141822" stroke="#3B82F6" strokeWidth="1.2" />
              <circle cx="714" cy="178" r="11" fill="#1D4ED8" />
              <text x="714" y="182" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FFFFFF">{"2"}</text>
              <text x="556" y="182" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#93C5FD">{"Back to Practice"}</text>
              <text x="556" y="198" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Re-testing w/ fake money"}</text>
              <text x="556" y="212" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 8 · Reset clock"}</text>
              <rect x="794" y="160" width="190" height="60" rx="8" fill="#14161B" stroke="#323846" strokeWidth="1.2" />
              <circle cx="964" cy="178" r="11" fill="#232730" />
              <text x="964" y="182" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#A0A8B8">{"4"}</text>
              <text x="806" y="182" fontFamily="Inter" fontSize="12" fontWeight="700" fill="#C8D0DC">{"Retired"}</text>
              <text x="806" y="198" fontFamily="Inter" fontSize="10" fill="#6E7788">{"14-day cooldown · archived"}</text>
              <text x="806" y="212" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Stage 9 · Parked safely"}</text>
              <rect x="1000" y="160" width="122" height="60" rx="8" fill="#121418" stroke="#232730" />
              <text x="1061" y="183" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"TOTAL TRACKED"}</text>
              <text x="1061" y="206" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="20" fontWeight="700" fill="#F3F5F8">{"17"}</text>
            </svg>
          </div>
          <div className="flex w-full gap-4">
            <div className="flex items-center w-[470px] shrink-0 py-[18px] px-5 rounded-md gap-5 bg-bg-surface border border-solid border-border-subtle">
              <svg width="168" height="168" viewBox="0 0 168 168" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '168px', height: '168px' }}>
                <circle cx="84" cy="84" r="68" fill="none" stroke="#1F242E" strokeWidth="14" />
                <circle cx="84" cy="84" r="68" transform="rotate(-90 84 84)" fill="none" stroke="#10B981" strokeWidth="14" strokeDasharray="36 6.72" />
                <circle cx="84" cy="84" r="52" fill="#0E1014" stroke="#232730" />
                <text x="84" y="76" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="28" fontWeight="700" fill="#10B981">{"10/10"}</text>
                <text x="84" y="96" textAnchor="middle" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#F3F5F8">{"CHECKS PASSED"}</text>
                <text x="84" y="112" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="500" fill="#6EE7B7">{"100% Ready for Live"}</text>
              </svg>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-2">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-profit-text">
                    UP NEXT FOR PROMOTION
                  </span>
                  <span className="font-['Inter',system-ui] text-[17px] font-bold inline-block leading-[22px] text-text-primary">
                    Nifty Iron Fly
                  </span>
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Practice Tracking → Small Live (25% size)
                  </span>
                </div>
                <div className="flex flex-col pt-1 gap-[5px]">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Practice days
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      42 / 30 days
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Completed trades
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      84 / 60 min
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Worst dip
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#10B981] text-sm/tight">
                      -4.2% (max -8%)
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Broker cash buffer
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#10B981] text-sm/tight">
                      2.9× (min 2.5×)
                    </span>
                  </div>
                </div>
              </div>
            </div>
            <div className="flex flex-col justify-between grow basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between gap-3">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Active Broker Slots &amp; Safety Cash Rule
                  </span>
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Up to 20 ranked MIS intraday ideas per broker, executed in decreasing conviction order inside live capital &amp; correlation caps.
                  </span>
                </div>
                <StatusBadge variant="ok" label="3 / 3 BROKERS LINKED" compact={true} />
              </div>
              <div className="flex gap-[10px]">
                <div className="flex flex-col grow basis-[0%] p-3 rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex justify-between items-center">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                      Zerodha · Stocks
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 [color:#FDA4AF]">
                      Top-20/20
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] [color:#10B981]">
                    ₹4,12,000
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    3.1× cushion · YES
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] p-3 rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex justify-between items-center">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                      Dhan · F&amp;O
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 [color:#FDA4AF]">
                      Top-20/20
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] [color:#10B981]">
                    ₹2,66,000
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    2.6× cushion · YES
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] p-3 rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-[#F59E0B73]">
                  <div className="flex justify-between items-center">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                      Fyers · Commodities
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-warn-text">
                      Top-20/20
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-md font-bold inline-block leading-[18px] [color:#F59E0B]">
                    ₹1,64,000
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                    1.8× cushion · TOP UP
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-2 px-3 rounded-sm bg-[#1D4ED81F] border border-solid border-info-border">
                <span className="font-['Inter',system-ui] inline-block text-[#BFDBFE] text-sm/tight">
                  Promoting <span className="font-bold">Nifty Iron Fly</span> will queue on Dhan · F&amp;O or let you swap out the current symbol.
                </span>
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block whitespace-pre leading-[14px] text-info-text">
                  Plan Swap →
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col gap-[10px]">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                Active Strategy Lifecycle Cards (3 / 3 Brokers)
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Top-20 conviction queue per broker · Live cash checked at 08:45 IST &amp; every 60s
              </span>
            </div>
            <div className="flex w-full gap-[14px]">
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-live">
                <div className="flex justify-between items-start gap-2">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                      HDFCBANK Trend Rider
                    </span>
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Zerodha · Stocks · Top-20 MIS
                    </span>
                  </div>
                  <StatusBadge variant="live" label="FULL LIVE" compact={true} />
                </div>
                <div className="flex items-center gap-1">
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs bg-live-bright" />
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Min Required Capital
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      ₹1,32,000
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Live Broker Cash
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-sm/tight">
                      ₹4,12,000
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      2.5× Buffer Check
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                      3.1× · Can Fund? YES
                    </span>
                  </div>
                </div>
                <div className="flex justify-between items-center">
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#10B981] text-sm/tight">
                    +₹48,200 (30d)
                  </span>
                  <div className="flex gap-[6px]">
                    <div className="py-[5px] px-[9px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                        Switch
                      </span>
                    </div>
                    <div className="py-[5px] px-[9px] rounded-sm bg-[#BE123C2E] border border-solid border-live">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                        Wind Down
                      </span>
                    </div>
                  </div>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-[#10B98173]">
                <div className="flex justify-between items-start gap-2">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                      Nifty Range Strangle
                    </span>
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Dhan · F&amp;O · Top-20 MIS
                    </span>
                  </div>
                  <StatusBadge variant="ok" label="MEDIUM LIVE" compact={true} />
                </div>
                <div className="flex items-center gap-1">
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs bg-border-subtle" />
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Min Required Capital
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      ₹1,02,000
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Live Broker Cash
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-sm/tight">
                      ₹2,66,000
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      2.5× Buffer Check
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                      2.6× · Can Fund? YES
                    </span>
                  </div>
                </div>
                <div className="flex justify-between items-center">
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block [color:#10B981] text-sm/tight">
                    +₹24,650 (30d)
                  </span>
                  <div className="flex gap-[6px]">
                    <div className="py-[5px] px-[9px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                        Switch
                      </span>
                    </div>
                    <div className="py-[5px] px-[9px] rounded-sm bg-[#BE123C2E] border border-solid border-live">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                        Wind Down
                      </span>
                    </div>
                  </div>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-[#F59E0B85]">
                <div className="flex justify-between items-start gap-2">
                  <div className="flex flex-col gap-[2px]">
                    <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                      Crude Oil Trend Follow
                    </span>
                    <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                      Fyers · Commodities · Top-20 MIS
                    </span>
                  </div>
                  <StatusBadge variant="warn" label="SMALL LIVE" compact={true} />
                </div>
                <div className="flex items-center gap-1">
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#10B981]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs [background-color:#F59E0B]" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs bg-border-subtle" />
                  <div className="h-[5px] grow basis-[0%] rounded-xs bg-border-subtle" />
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-warn-border">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Min Required Capital
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      ₹90,000
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      Live Broker Cash
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#F59E0B] text-sm/tight">
                      ₹1,64,000
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      2.5× Buffer Check
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#FDA4AF] text-sm/tight">
                      1.8× · Can Fund? NO
                    </span>
                  </div>
                </div>
                <div className="flex justify-between items-center">
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-warn-text text-sm/tight">
                    Add ₹61,000 to scale
                  </span>
                  <div className="flex gap-[6px]">
                    <div className="py-[5px] px-[9px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                        Switch
                      </span>
                    </div>
                    <div className="py-[5px] px-[9px] rounded-sm bg-[#BE123C2E] border border-solid border-live">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                        Wind Down
                      </span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full p-5 rounded-lg gap-4 bg-bg-surface [border-width:1.5px] border-solid [border-color:#3B82F6]">
            <div className="flex items-center justify-between pb-3 gap-3 border-b border-b-solid border-b-border-subtle">
              <div className="flex flex-col gap-1">
                <div className="flex items-center gap-[10px]">
                  <span className="font-['Inter',system-ui] text-lg font-bold inline-block leading-[22px] text-text-primary">
                    Promotion Review Drawer — Nifty Iron Fly
                  </span>
                  <StatusBadge variant="ok" label="10 / 10 CHECKS GREEN" compact={true} />
                  <StatusBadge variant="paper" label="PRACTICE → SMALL LIVE" compact={true} dot={false} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Target broker: Dhan · F&amp;O (Top-20 MIS queue — approves into decreasing-conviction allocation)
                </span>
              </div>
              <div className="flex items-center py-[5px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  Close Drawer
                </span>
              </div>
            </div>
            <div className="flex w-full gap-5">
              <div className="flex flex-col grow-[1.35] basis-[0%] min-w-[0px] gap-[7px]">
                <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-profit-text">
                  ALL 10 PLAIN-ENGLISH SAFETY CHECKS PASSED
                </span>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      1. Practiced at least 30 full trading days
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    42 days
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      2. Completed at least 60 practice trades
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    84 trades
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      3. Profitable after real brokerage, taxes &amp; fees
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    +₹38,420
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      4. Worst drop stayed safely under 8% limit
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    -4.2%
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      5. Real-world order price slip factored in safely
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    0.04% avg
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      6. Live broker cash covers 2.5× safety buffer
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    2.9× ready
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      7. Earned steadily across calm and choppy weeks
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    6 / 7 wks green
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      8. No single bad day caused over 25% of losses
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    14% max
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      9. Zero missed stop-loss exits in practice runs
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    0 missed
                  </span>
                </div>
                <div className="flex items-center justify-between py-2 px-3 rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border border-solid border-[#10B98147]">
                  <div className="flex items-center min-w-[0px] gap-[9px]">
                    <div className="flex items-center justify-center shrink-0 rounded-[calc(infinity*1px)] bg-[#10B9812E] size-[18px]">
                      <svg width="11" height="11" viewBox="0 0 12 12" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '11px', height: '11px', flexShrink: 0 }}>
                        <path d="M2.5 6.2L5 8.8L9.5 3.2" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <span className="font-['Inter',system-ui] inline-block text-[#E2E8F0] text-sm/tight">
                      10. Daily order limits verified with live broker
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block whitespace-pre text-profit-text text-sm/tight">
                    Confirmed
                  </span>
                </div>
              </div>
              <div className="flex flex-col justify-between grow basis-[0%] min-w-[0px] gap-3">
                <div className="flex flex-col gap-3">
                  <div className="flex flex-col p-[14px] rounded-md gap-[6px] bg-[#1D4ED81F] border border-solid border-[#3B82F659]">
                    <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-info-text">
                      WHAT THIS MEANS
                    </span>
                    <span className="font-['Inter',system-ui] text-[12.5px] leading-[19px] inline-block text-text-primary">
                      This strategy has proven it can earn steadily even after taxes and price slips. Approving moves it to <span className="text-profit-text font-bold">Small Live (25% size · 1 lot)</span> so real risk starts gentle. If it ever dips 6% from its peak, TrueFill automatically cuts it in half without waiting for you.
                    </span>
                  </div>
                  <div className="flex flex-col p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-text-secondary">
                      STARTING LIVE LIMITS
                    </span>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Starting trade size
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                        25% · 1 lot
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Daily loss cap
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#F59E0B] text-sm/tight">
                        ₹4,500 / day
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Cash cushion check
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                        ₹2,66,000 (2.9×)
                      </span>
                    </div>
                    <div className="flex justify-between">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Can Fund?
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block [color:#10B981] text-sm/tight">
                        YES
                      </span>
                    </div>
                  </div>
                  <div className="flex flex-col py-3 px-[14px] rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                    <div className="flex justify-between items-center">
                      <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-text-primary">
                        6-Digit Phone Code (Authenticator App)
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-info-text">
                        Offline 30s code
                      </span>
                    </div>
                    <div className="flex gap-[6px]">
                      <div className="flex items-center justify-center grow basis-[0%] h-[38px] rounded-sm bg-bg-surface border border-solid [border-color:#323846]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                          7
                        </span>
                      </div>
                      <div className="flex items-center justify-center grow basis-[0%] h-[38px] rounded-sm bg-bg-surface border border-solid [border-color:#323846]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                          3
                        </span>
                      </div>
                      <div className="flex items-center justify-center grow basis-[0%] h-[38px] rounded-sm bg-bg-surface border border-solid [border-color:#323846]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                          9
                        </span>
                      </div>
                      <div className="flex items-center justify-center grow basis-[0%] h-[38px] rounded-sm bg-bg-surface border border-solid [border-color:#323846]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                          0
                        </span>
                      </div>
                      <div className="flex items-center justify-center grow basis-[0%] h-[38px] rounded-sm bg-bg-surface border border-solid [border-color:#323846]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                          4
                        </span>
                      </div>
                      <div className="flex items-center justify-center grow basis-[0%] h-[38px] rounded-sm bg-bg-surface border border-solid [border-color:#323846]">
                        <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                          2
                        </span>
                      </div>
                    </div>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Uses your paired offline phone app — never SMS OTP.
                    </span>
                  </div>
                </div>
                <div className="flex flex-col gap-2">
                  <div className="flex items-center justify-center py-[11px] px-4 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                    <span className="font-['Inter',system-ui] text-[12.5px] font-bold inline-block [line-height:16px] text-white">
                      Approve w/ 6-Digit Phone Code (Authenticator App)
                    </span>
                  </div>
                  <div className="flex items-center justify-center py-[9px] px-4 rounded-sm bg-[#BE123C29] border border-solid border-live">
                    <span className="font-['Inter',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                      Send to Winding Down (no code needed)
                    </span>
                  </div>
                </div>
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] rounded-sm gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[60%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                Review drawer · Scrollable checks
              </span>
            </div>
          </div>
          <div className="flex flex-col py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                Broker Swap History Timeline
              </span>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Every promotion, pause, and broker change logged in plain English
              </span>
            </div>
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between py-[10px] px-[14px] rounded-md gap-[14px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center min-w-[0px] grow basis-[0%] gap-3">
                  <div className="shrink-0 rounded-[calc(infinity*1px)] [background-color:#F59E0B] size-[10px]" />
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[138px] shrink-0 inline-block leading-[14px] text-text-muted">
                    Dec 27 · 09:05 IST
                  </span>
                  <div className="flex flex-col min-w-[0px] gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                      BankNifty Opening Drive moved to Watchlist (Dhan · F&amp;O)
                    </span>
                    <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-text-secondary">
                      Auto-halved from 4 lots to 2 lots after 6 losing trades in a row.
                    </span>
                  </div>
                </div>
                <StatusBadge variant="warn" label="NO CODE" compact={true} dot={false} />
              </div>
              <div className="flex items-center justify-between py-[10px] px-[14px] rounded-md gap-[14px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center min-w-[0px] grow basis-[0%] gap-3">
                  <div className="shrink-0 rounded-[calc(infinity*1px)] [background-color:#10B981] size-[10px]" />
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[138px] shrink-0 inline-block leading-[14px] text-text-muted">
                    Dec 21 · 16:12 IST
                  </span>
                  <div className="flex flex-col min-w-[0px] gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                      Nifty Range Strangle promoted to Medium Live (Dhan · F&amp;O)
                    </span>
                    <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-text-secondary">
                      Verified 2.6× cash cushion and 10/10 safety checks passed.
                    </span>
                  </div>
                </div>
                <StatusBadge variant="info" label="PHONE CODE" compact={true} dot={false} />
              </div>
              <div className="flex items-center justify-between py-[10px] px-[14px] rounded-md gap-[14px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center min-w-[0px] grow basis-[0%] gap-3">
                  <div className="shrink-0 rounded-[calc(infinity*1px)] [background-color:#3B82F6] size-[10px]" />
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[138px] shrink-0 inline-block leading-[14px] text-text-muted">
                    Dec 14 · 15:48 IST
                  </span>
                  <div className="flex flex-col min-w-[0px] gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                      Crude Oil Trend Follow assigned to Fyers · Commodities
                    </span>
                    <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-text-secondary">
                      Replaced retired Silver Mini strategy after flat close. Started Small Live.
                    </span>
                  </div>
                </div>
                <StatusBadge variant="info" label="PHONE CODE" compact={true} dot={false} />
              </div>
              <div className="flex items-center justify-between py-[10px] px-[14px] rounded-md gap-[14px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center min-w-[0px] grow basis-[0%] gap-3">
                  <div className="shrink-0 rounded-[calc(infinity*1px)] bg-live-bright size-[10px]" />
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[138px] shrink-0 inline-block leading-[14px] text-text-muted">
                    Dec 02 · 11:20 IST
                  </span>
                  <div className="flex flex-col min-w-[0px] gap-[2px]">
                    <span className="font-['Inter',system-ui] text-[12.5px] font-semibold inline-block [line-height:16px] text-text-primary">
                      HDFCBANK Trend Rider promoted to Full Live (Zerodha · Stocks)
                    </span>
                    <span className="font-['Inter',system-ui] text-[11.5px] inline-block leading-[14px] text-text-secondary">
                      Held 3.1× buffer and 28 steady live days before reaching 100% size.
                    </span>
                  </div>
                </div>
                <StatusBadge variant="info" label="PHONE CODE" compact={true} dot={false} />
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between py-3 px-4 rounded-md [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · Live Promotions · Zerodha · Stocks · Dhan · F&amp;O · Fyers · Commodities
            </span>
            <div className="flex items-center gap-4">
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Storage: ~15 GB/yr live
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                M5 Max · 128 GB · Auto-Tuned
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
