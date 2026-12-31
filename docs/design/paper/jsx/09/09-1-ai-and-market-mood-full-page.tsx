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
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="ml-autofactory" actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-1">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  AI &amp; Market Mood
                </span>
                <StatusBadge variant="ok" label="RADAR LIVE · 15:30 IST" compact={true} />
                <StatusBadge variant="paper" label="LOCAL AI HELPER: ON" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-base/tight">
                Tracks overall market mood, checks whether helper models still beat simple rules, and falls back to safe mode automatically if markets shift suddenly.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="py-[7px] px-3 rounded-sm bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                  M5 Max · 128 GB · Auto-Tuned
                </span>
              </div>
            </div>
          </div>
          <div className="flex gap-3">
            <KpiMetricTile label="CURRENT MARKET MOOD" value="Steady Uptrend" delta="82% sure" subtext="Calm swings · favors pullback rules" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="SUDDEN SHIFT RISK" value="18%" delta="SAFE (< 65%)" subtext="Auto-switches to simple rules at 65%" tone="paper" />
            <KpiMetricTile label="ACTIVE MODELS" value="3 / 3" delta="All healthy" subtext="Beating simple rules by +3.8% net" tone="profit" />
            <KpiMetricTile label="PRACTICE SLOTS USED" value="4 / 10" delta="6 slots free" subtext="Zero real money until you approve" tone="neutral" />
          </div>
          <div className="flex flex-col py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-semibold inline-block leading-[18px] text-text-primary">
                  Market Mood Timeline (Last 60 Trading Days)
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Stacked probability across 4 easy-to-read market moods — sums to 100% each day.
                </span>
              </div>
              <div className="flex items-center gap-3">
                <div className="flex items-center gap-1">
                  <div className="rounded-xs shrink-0 [background-color:#10B981] size-2" />
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Steady Uptrend
                  </span>
                </div>
                <div className="flex items-center gap-1">
                  <div className="rounded-xs shrink-0 [background-color:#3B82F6] size-2" />
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Choppy Range
                  </span>
                </div>
                <div className="flex items-center gap-1">
                  <div className="rounded-xs shrink-0 [background-color:#F59E0B] size-2" />
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    High Fear
                  </span>
                </div>
                <div className="flex items-center gap-1">
                  <div className="rounded-xs shrink-0 bg-loss size-2" />
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Sharp Drop
                  </span>
                </div>
              </div>
            </div>
            <svg width="1136" height="178" viewBox="0 0 1136 178" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1136px', height: '178px', flexShrink: 0 }}>
              <line x1="40" y1="16" x2="1120" y2="16" stroke="#1C2029" />
              <line x1="40" y1="50" x2="1120" y2="50" stroke="#1C2029" />
              <line x1="40" y1="84" x2="1120" y2="84" stroke="#1C2029" />
              <line x1="40" y1="118" x2="1120" y2="118" stroke="#1C2029" />
              <line x1="40" y1="152" x2="1120" y2="152" stroke="#323846" />
              <path d="M40 152 L40 16 L1120 16 L1120 152 Z" fill="#F43F5E52" />
              <path d="M40 152 L40 24 L220 26 L400 32 L580 54 L760 28 L940 20 L1120 19 L1120 152 Z" fill="#F59E0B7A" />
              <path d="M40 152 L40 46 L220 42 L400 68 L580 96 L760 58 L940 36 L1120 28 L1120 152 Z" fill="#3B82F69E" />
              <path d="M40 152 L40 94 L220 78 L400 108 L580 128 L760 88 L940 52 L1120 41 L1120 152 Z" fill="#10B981D1" />
              <text x="6" y="20" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"100%"}</text>
              <text x="12" y="88" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"50%"}</text>
              <text x="18" y="154" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"0%"}</text>
              <text x="40" y="170" fontFamily="Inter" fontSize="10" fill="#6E7788">{"06 Oct"}</text>
              <text x="300" y="170" fontFamily="Inter" fontSize="10" fill="#6E7788">{"28 Oct"}</text>
              <text x="560" y="170" fontFamily="Inter" fontSize="10" fill="#FCD34D">{"18 Nov (Fear blip)"}</text>
              <text x="840" y="170" fontFamily="Inter" fontSize="10" fill="#6E7788">{"08 Dec"}</text>
              <text x="1068" y="170" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6EE7B7">{"Today 28 Dec"}</text>
            </svg>
          </div>
          <div className="flex gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-semibold inline-block leading-[18px] text-text-primary">
                    Model Accuracy &amp; Honesty Curve
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    When a model says "70% sure", it should actually be right ~70% of the time.
                  </span>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  Well calibrated
                </span>
              </div>
              <svg width="530" height="196" viewBox="0 0 530 196" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '530px', height: '196px', flexShrink: 0 }}>
                <line x1="48" y1="16" x2="496" y2="16" stroke="#1C2029" />
                <line x1="48" y1="56" x2="496" y2="56" stroke="#1C2029" />
                <line x1="48" y1="96" x2="496" y2="96" stroke="#1C2029" />
                <line x1="48" y1="136" x2="496" y2="136" stroke="#1C2029" />
                <line x1="48" y1="166" x2="496" y2="166" stroke="#323846" />
                <line x1="48" y1="16" x2="48" y2="166" stroke="#323846" />
                <line x1="48" y1="166" x2="496" y2="16" stroke="#6E7788" strokeWidth="1.2" strokeDasharray="5 4" />
                <path d="M48 162 L138 136 L228 104 L318 76 L408 42 L496 22" fill="none" stroke="#10B981" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
                <circle cx="138" cy="136" r="4" fill="#10B981" />
                <circle cx="228" cy="104" r="4" fill="#10B981" />
                <circle cx="318" cy="76" r="4" fill="#10B981" />
                <circle cx="408" cy="42" r="4" fill="#10B981" />
                <circle cx="496" cy="22" r="4" fill="#10B981" />
                <text x="8" y="20" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"100%"}</text>
                <text x="14" y="96" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"50%"}</text>
                <text x="20" y="168" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"0%"}</text>
                <text x="48" y="184" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"0% predicted"}</text>
                <text x="248" y="184" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"50%"}</text>
                <text x="438" y="184" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"100% sure"}</text>
                <text x="64" y="34" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Dashed line = perfect honesty · Green = actual model"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-[14px] font-semibold inline-block leading-[18px] text-text-primary">
                    Sudden Shift Alert Meter
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Watches for unexpected jumps in price swings or correlation breaks.
                  </span>
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                  18% · CALM
                </span>
              </div>
              <svg width="530" height="196" viewBox="0 0 530 196" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '530px', height: '196px', flexShrink: 0 }}>
                <path d="M125 148 A140 140 0 0 1 265 8 A140 140 0 0 1 405 148" fill="none" stroke="#1C2029" strokeWidth="22" strokeLinecap="round" />
                <path d="M125 148 A140 140 0 0 1 224 14" fill="none" stroke="#10B981" strokeWidth="22" strokeLinecap="round" />
                <path d="M236 11 A140 140 0 0 1 358 46" fill="none" stroke="#F59E0B" strokeWidth="22" />
                <path d="M366 54 A140 140 0 0 1 405 148" fill="none" stroke="#F43F5E" strokeWidth="22" strokeLinecap="round" />
                <line x1="265" y1="148" x2="158" y2="74" stroke="#F3F5F8" strokeWidth="3.5" strokeLinecap="round" />
                <circle cx="265" cy="148" r="10" fill="#F3F5F8" stroke="#0E1014" strokeWidth="3" />
                <text x="234" y="118" fontFamily="JetBrains Mono" fontSize="28" fontWeight="700" fill="#10B981">{"18%"}</text>
                <text x="216" y="176" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"AUTO-FALLBACK AT 65%"}</text>
                <text x="86" y="168" fontFamily="Inter" fontSize="10" fill="#6EE7B7">{"Calm"}</text>
                <text x="242" y="34" fontFamily="Inter" fontSize="10" fill="#FCD34D">{"Watch"}</text>
                <text x="418" y="168" fontFamily="Inter" fontSize="10" fill="#FDA4AF">{"Shift!"}</text>
              </svg>
            </div>
          </div>
          <div className="flex items-center justify-between">
            <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
              3 Active AI Helper Models
            </span>
            <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
              Every model must beat plain simple rules net of fees — otherwise it auto-pauses.
            </span>
          </div>
          <div className="flex gap-3">
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-2 bg-bg-surface [border-width:1.5px] border-solid [border-color:#3B82F6]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Market Mood Detector · v3
                </span>
                <StatusBadge variant="ok" label="HEALTHY" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Classifies Uptrend / Choppy / Fear / Drop every 5 min
              </span>
              <div className="flex justify-between pt-1">
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-profit-text text-sm/tight">
                  71% accurate
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-info-text text-sm/tight">
                  +3.8% vs simple
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                Expanded below ↓
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Fill-Slippage Estimator · v4
                </span>
                <StatusBadge variant="ok" label="HEALTHY" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Predicts real brokerage execution gap by broker &amp; hour
              </span>
              <div className="flex justify-between pt-1">
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-profit-text text-sm/tight">
                  ±0.3 bps error
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-info-text text-sm/tight">
                  +₹11.2k saved
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                View details
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-2 bg-bg-surface border border-solid border-[#F59E0B73]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Option Skew Helper · v2
                </span>
                <StatusBadge variant="warn" label="WATCH DRIFT" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Flags expensive put/call wing pricing on Dhan · F&amp;O
              </span>
              <div className="flex justify-between pt-1">
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-warn-text text-sm/tight">
                  58% accurate
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-text-secondary text-sm/tight">
                  +1.1% vs simple
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                Retraining Sunday
              </span>
            </div>
          </div>
          <div className="flex flex-col py-[18px] px-5 rounded-md gap-[14px] bg-bg-surface [border-width:1.5px] border-solid [border-color:#3B82F6]">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Expanded: Market Mood Detector · v3
                </span>
                <StatusBadge variant="ok" label="DRIFT LOW (0.14)" compact={true} />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                Last trained: 21 Dec 2026 · 04:12 IST
              </span>
            </div>
            <div className="flex gap-[18px]">
              <div className="flex flex-col grow basis-[0%] gap-2">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  What Drives Its Decisions (Feature Importance)
                </span>
                <svg width="520" height="122" viewBox="0 0 520 122" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '520px', height: '122px', flexShrink: 0 }}>
                  <text x="0" y="18" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Recent price swing speed"}</text>
                  <rect x="190" y="6" width="250" height="16" rx="3" fill="#3B82F6" />
                  <text x="448" y="18" fontFamily="JetBrains Mono" fontSize="10" fill="#F3F5F8">{"38%"}</text>
                  <text x="0" y="48" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Index fear gauge (India VIX)"}</text>
                  <rect x="190" y="36" width="172" height="16" rx="3" fill="#10B981" />
                  <text x="370" y="48" fontFamily="JetBrains Mono" fontSize="10" fill="#F3F5F8">{"26%"}</text>
                  <text x="0" y="78" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Opening gap vs prev close"}</text>
                  <rect x="190" y="66" width="132" height="16" rx="3" fill="#F59E0B" />
                  <text x="330" y="78" fontFamily="JetBrains Mono" fontSize="10" fill="#F3F5F8">{"20%"}</text>
                  <text x="0" y="108" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Stock vs index agreement"}</text>
                  <rect x="190" y="96" width="104" height="16" rx="3" fill="#6E7788" />
                  <text x="302" y="108" fontFamily="JetBrains Mono" fontSize="10" fill="#F3F5F8">{"16%"}</text>
                </svg>
              </div>
              <div className="flex flex-col grow basis-[0%] gap-3">
                <div className="flex flex-col p-3 rounded-md gap-[5px] bg-bg-elevated">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Drift Meter (Safe &lt; 0.35)
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                      0.14 · STABLE
                    </span>
                  </div>
                  <div className="flex w-full h-[10px] rounded-sm overflow-clip min-h-[0px] shrink-0 bg-border-subtle">
                    <div className="w-[28%] h-[10px] [background-color:#10B981]" />
                  </div>
                </div>
                <div className="flex flex-col p-3 rounded-md gap-[5px] bg-bg-elevated">
                  <div className="flex justify-between">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                      Value Over Simple Rules Proof
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                      +3.8% Net Edge
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="font-['Inter',system-ui] text-[10px] w-[92px] inline-block shrink-0 leading-3 text-text-secondary">
                      Simple rules
                    </span>
                    <div className="w-[170px] h-[10px] rounded-xs shrink-0 bg-text-muted" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      +18.2%
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="font-['Inter',system-ui] text-[10px] w-[92px] inline-block shrink-0 leading-3 text-profit-text">
                      With AI helper
                    </span>
                    <div className="w-[210px] h-[10px] rounded-xs shrink-0 [background-color:#10B981]" />
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      +22.0%
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </div>
          <div className="flex gap-[14px]">
            <div className="flex flex-col grow basis-[0%] py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Active Practice Slots
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-info-text text-sm/tight">
                  4 / 10 slots used
                </span>
              </div>
              <div className="flex gap-[6px]">
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs [background-color:#3B82F6] border border-solid border-[#60A5FA]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-white">
                    1
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs [background-color:#3B82F6] border border-solid border-[#60A5FA]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-white">
                    2
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs [background-color:#3B82F6] border border-solid border-[#60A5FA]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-white">
                    3
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs [background-color:#3B82F6] border border-solid border-[#60A5FA]">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-white">
                    4
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                    5
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                    6
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                    7
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                    8
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                    9
                  </span>
                </div>
                <div className="grow basis-[0%] h-[22px] flex items-center justify-center rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-muted">
                    10
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Slots 1–4 shadow-trade live quotes with zero real money for 20 days before qualifying for promotion.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] py-4 px-[18px] rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Auto-Research &amp; Local AI Helper
                  </span>
                  <StatusBadge variant="ok" label="M5 MAX · 128 GB · ON" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                  18 / 28 hrs wk
                </span>
              </div>
              <div className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-bg-elevated">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Pause Overnight Discovery Only
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                    Stops 23:00–06:00 search without touching live trading or mood radar.
                  </span>
                </div>
                <div className="w-[42px] h-6 flex items-center shrink-0 p-[3px] rounded-[calc(infinity*1px)] [background-color:#323846]">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 bg-text-secondary size-[18px]" />
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full py-4 px-[18px] rounded-md gap-3 bg-bg-surface border-t-2 [border-top-color:var(--color-profit)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold leading-[18px] inline-block text-text-primary">
                  Autonomous Self-Learning Loop (3 Safety-Gated Loops)
                </span>
                <span className="font-['Inter',system-ui] text-xs leading-[15px] inline-block text-text-secondary">
                  Real live fills, paper runs, and journal timing lessons continuously sharpen your backtester and models — never auto-promoting without proof.
                </span>
              </div>
              <div className="flex items-center gap-[6px]">
                <span className="inline-block py-[3px] px-2 rounded-sm bg-info-tint border border-solid border-info-border">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-info-text">
                    Backtest → Paper: -0.08R gap
                  </span>
                </span>
                <span className="inline-block py-[3px] px-2 rounded-sm bg-profit-tint border border-solid border-profit-border">
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                    Paper → Live: -0.03R gap
                  </span>
                </span>
              </div>
            </div>
            <div className="flex w-full gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  1 · Weekly Backtest Realism Calibration
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Compares simulated vs paper vs live slippage, fill delays, and queue drops every Saturday so tests stay brutally honest.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 [color:var(--color-profit)]">
                  Last run: Sat 06:00 IST · Error 8.4%
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                  2 · Safe Offline Policy Learning
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Weighted lessons from Live (1.0×), Paper (0.65×), Journal missed moves (0.40×), and ≥5% skipped trades prevent survivor bias.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 [color:var(--color-profit)]">
                  Skipped mix: 12.4% · Tail-safe penalty ON
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-row)]">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-warn-text">
                  3 · 5-Mood Check &amp; 20-Day Probation
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Every new challenger must clear all 5 market moods (max -5% drop), statistical safety, and 20 days in Paper before your phone code approves it.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-text-primary">
                  5/5 moods GREEN · Instant rollback ready
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill · AI &amp; Market Mood · Local AI Helper ON only when &gt;= 64 GB RAM · Always Safe Fallback
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              M5 Max · 128 GB · Auto-Tuned · 28 Dec 2026 15:30 IST
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
