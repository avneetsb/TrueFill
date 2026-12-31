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
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="tax" collapsed={false} actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-5 pt-6 pb-9 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[6px] flex-wrap">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight leading-[30px] inline-block whitespace-pre text-text-primary">
                  Tax &amp; ITR — Yearly Profit &amp; CA Pack
                </span>
                <StatusBadge variant="ok" label="ITR-3 READY" compact={false} />
                <StatusBadge variant="info" label="3/3 BROKERS MATCHED" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                FIFO lot matching across Zerodha · Stocks, Dhan · F&amp;O, and Fyers · Commodities with ready-to-file Section 44AB &amp; 112A schedules.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center p-[3px] rounded-sm gap-[2px] bg-bg-surface border border-solid border-border-subtle">
                <div className="py-[5px] px-[10px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block whitespace-pre leading-[14px] text-white">
                    FY 2025-26
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-sm">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-medium inline-block whitespace-pre leading-[14px] text-text-secondary">
                    FY 2024-25
                  </span>
                </div>
                <div className="py-[5px] px-[10px] rounded-sm">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-medium inline-block whitespace-pre leading-[14px] text-text-muted">
                    FY 2023-24
                  </span>
                </div>
              </div>
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                  <path d="M8 10.5V2.5M8 2.5L5 5.5M8 2.5L11 5.5M2.5 11.5V13.5H13.5V11.5" fill="none" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-text-primary text-sm/tight">
                  Upload CSV
                </span>
              </div>
              <div className="flex items-center py-2 px-[14px] rounded-sm gap-[6px] bg-paper border border-solid [border-color:#3B82F6]">
                <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                  <path d="M8 2.5V10.5M8 10.5L5 7.5M8 10.5L11 7.5M2.5 12.5H13.5" fill="none" stroke="#FFFFFF" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-white text-sm/tight">
                  Download CA Pack
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="NET TAXABLE PROFIT" value="+₹14,82,450" delta="+18.4% YoY" subtext="After ₹1,64,210 deductible expenses" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="ESTIMATED TAX LIABILITY" value="₹3,42,680" delta="New Regime" subtext="₹2,80,000 paid · ₹62,680 due Mar 15" tone="warn" />
            <KpiMetricTile label={'F&O AUDIT TURNOVER'} value="₹3.84 Cr" delta="38.4% of ₹10 Cr" subtext="Section 44AB · Safe digital limit" tone="neutral" />
            <KpiMetricTile label="TAX-LOSS HARVEST" value="₹48,500" delta="Save ~₹9,700" subtext="2 equity lots eligible before Mar 31" tone="paper" />
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between gap-2">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    Capital Gains Split
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Gross realised profit by tax head
                  </span>
                </div>
                <StatusBadge variant="neutral" label="FY 2025-26" compact={true} dot={false} />
              </div>
              <div className="flex items-center gap-4">
                <svg width="144" height="144" viewBox="0 0 144 144" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '144px', height: '144px' }}>
                  <circle cx="72" cy="72" r="56" fill="none" stroke="#1F242E" strokeWidth="18" />
                  <circle cx="72" cy="72" r="56" transform="rotate(-90 72 72)" fill="none" stroke="#3B82F6" strokeWidth="18" strokeDasharray="211.5 140.4" />
                  <circle cx="72" cy="72" r="56" transform="rotate(-90 72 72)" fill="none" stroke="#10B981" strokeWidth="18" strokeDasharray="64.5 287.4" strokeDashoffset="-214" />
                  <circle cx="72" cy="72" r="56" transform="rotate(-90 72 72)" fill="none" stroke="#8B5CF6" strokeWidth="18" strokeDasharray="50.8 301.1" strokeDashoffset="-281" />
                  <circle cx="72" cy="72" r="56" transform="rotate(-90 72 72)" fill="none" stroke="#F59E0B" strokeWidth="18" strokeDasharray="15.8 336.1" strokeDashoffset="-334" />
                  <text x="72" y="68" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"GROSS PROFIT"}</text>
                  <text x="72" y="86" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="16" fontWeight="700" fill="#F3F5F8">{"₹16.47L"}</text>
                </svg>
                <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-[9px]">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 [background-color:#3B82F6] size-2" />
                      <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                        F&amp;O Business
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹10,01,460
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 [background-color:#10B981] size-2" />
                      <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                        Short-Term (20%)
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹3,12,400
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 bg-chart-series-violet size-2" />
                      <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                        Long-Term (12.5%)
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹2,48,600
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-[7px]">
                      <div className="rounded-xs shrink-0 [background-color:#F59E0B] size-2" />
                      <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                        Speculative
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      ₹84,200
                    </span>
                  </div>
                  <div className="h-px w-full shrink-0 bg-border-subtle" />
                  <div className="flex items-center justify-between">
                    <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                      Expenses deducted
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                      -₹1,64,210
                    </span>
                  </div>
                </div>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between gap-2">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    Broker Turnover Breakdown
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Total ₹3.84 Cr across 3 connected brokers
                  </span>
                </div>
                <StatusBadge variant="ok" label="3/3 SYNCED" compact={true} />
              </div>
              <svg width="100%" height="142" viewBox="0 0 340 142" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '100%', height: '142px', flexShrink: 0 }}>
                <text x="0" y="18" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#C8D0DC">{"Dhan · F&O"}</text>
                <text x="340" y="18" textAnchor="end" fontFamily="JetBrains Mono" fontSize="12" fontWeight="700" fill="#F3F5F8">{"₹2.68 Cr (69.9%)"}</text>
                <rect x="0" y="26" width="340" height="12" rx="6" fill="#1F242E" />
                <rect x="0" y="26" width="238" height="12" rx="6" fill="#3B82F6" />
                <text x="0" y="49" fontFamily="Inter" fontSize="10" fill="#6E7788">{"NIFTY active · 418 lots · Charges ₹1,02,410"}</text>
                <text x="0" y="72" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#C8D0DC">{"Zerodha · Stocks"}</text>
                <text x="340" y="72" textAnchor="end" fontFamily="JetBrains Mono" fontSize="12" fontWeight="700" fill="#F3F5F8">{"₹0.74 Cr (19.3%)"}</text>
                <rect x="0" y="80" width="340" height="12" rx="6" fill="#1F242E" />
                <rect x="0" y="80" width="66" height="12" rx="6" fill="#10B981" />
                <text x="0" y="103" fontFamily="Inter" fontSize="10" fill="#6E7788">{"RELIANCE active · 64 fills · Charges ₹29,600"}</text>
                <text x="0" y="124" fontFamily="Inter" fontSize="12" fontWeight="600" fill="#C8D0DC">{"Fyers · MCX"}</text>
                <text x="340" y="124" textAnchor="end" fontFamily="JetBrains Mono" fontSize="12" fontWeight="700" fill="#F3F5F8">{"₹0.42 Cr (10.8%)"}</text>
                <rect x="0" y="131" width="340" height="11" rx="5.5" fill="#1F242E" />
                <rect x="0" y="131" width="37" height="11" rx="5.5" fill="#F59E0B" />
              </svg>
            </div>
            <div className="flex flex-col w-[320px] shrink-0 p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    Tax Audit Turnover Gauge
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Section 44AB digital limit
                  </span>
                </div>
                <StatusBadge variant="ok" label="SAFE" compact={true} />
              </div>
              <div className="flex justify-center w-full">
                <svg width="260" height="162" viewBox="0 0 260 162" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '260px', height: '162px', flexShrink: 0 }}>
                  <path d="M 34 114 A 96 96 0 0 1 226 114" fill="none" stroke="#1F242E" strokeWidth="18" strokeLinecap="round" />
                  <path d="M 34 114 A 96 96 0 0 1 186.4 36.3" fill="none" stroke="#10B981" strokeWidth="18" strokeLinecap="round" style={{ opacity: '0.88' }} />
                  <path d="M 192 41.2 A 96 96 0 0 1 222 88" fill="none" stroke="#F59E0B" strokeWidth="18" style={{ opacity: '0.88' }} />
                  <path d="M 223.8 93 A 96 96 0 0 1 226 114" fill="none" stroke="#F43F5E" strokeWidth="18" strokeLinecap="round" style={{ opacity: '0.95' }} />
                  <line x1="130" y1="114" x2="105.5" y2="49.5" stroke="#F3F5F8" strokeWidth="3.5" strokeLinecap="round" />
                  <circle cx="130" cy="114" r="7" fill="#F3F5F8" />
                  <circle cx="130" cy="114" r="3" fill="#0A0B0D" />
                  <text x="34" y="131" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"₹0"}</text>
                  <text x="130" y="14" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"₹5 Cr"}</text>
                  <text x="226" y="131" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#FDA4AF">{"₹10 Cr"}</text>
                  <text x="130" y="148" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="20" fontWeight="700" fill="#10B981">{"₹3.84 Cr"}</text>
                  <text x="130" y="160" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"38.4% of ₹10 Cr limit"}</text>
                </svg>
              </div>
              <span className="font-['Inter',system-ui] text-center inline-block text-text-secondary text-xs/tight">
                ₹6.16 Cr buffer left before audit trigger. 99.4% digital trades qualify for ₹10 Cr limit.
              </span>
            </div>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow-[1.3] basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between gap-2">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    Advance Tax Quarterly Progress
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Total ₹3,42,680 required · ₹2,80,000 paid via Challan 280
                  </span>
                </div>
                <StatusBadge variant="warn" label="₹62,680 DUE MAR 15" compact={true} />
              </div>
              <svg width="100%" height="128" viewBox="0 0 600 128" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '100%', height: '128px', flexShrink: 0 }}>
                <text x="0" y="20" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"Jun 15 (15%)"}</text>
                <rect x="115" y="10" width="320" height="12" rx="6" fill="#1F242E" />
                <rect x="115" y="10" width="320" height="12" rx="6" fill="#10B981" />
                <text x="450" y="20" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#6EE7B7">{"₹51,402 / ₹51,402 ✓"}</text>
                <text x="0" y="52" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"Sep 15 (45%)"}</text>
                <rect x="115" y="42" width="320" height="12" rx="6" fill="#1F242E" />
                <rect x="115" y="42" width="320" height="12" rx="6" fill="#10B981" />
                <text x="450" y="52" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#6EE7B7">{"₹1,54,206 / ₹1,54,206 ✓"}</text>
                <text x="0" y="84" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"Dec 15 (75%)"}</text>
                <rect x="115" y="74" width="320" height="12" rx="6" fill="#1F242E" />
                <rect x="115" y="74" width="320" height="12" rx="6" fill="#10B981" />
                <text x="450" y="84" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#6EE7B7">{"₹2,80,000 / ₹2,57,010 ✓"}</text>
                <text x="0" y="116" fontFamily="Inter" fontSize="11" fontWeight="700" fill="#F3F5F8">{"Mar 15 (100%)"}</text>
                <rect x="115" y="106" width="320" height="12" rx="6" fill="#1F242E" />
                <rect x="115" y="106" width="261" height="12" rx="6" fill="#3B82F6" />
                <rect x="376" y="106" width="59" height="12" rx="6" fill="#F59E0B" style={{ opacity: '0.45' }} />
                <text x="450" y="116" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FCD34D">{"₹2,80,000 / ₹3,42,680"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow-[0.9] basis-[0%] min-w-[0px] p-4 rounded-md gap-3 bg-bg-surface border border-solid border-[#3B82F657]">
              <div className="flex items-center justify-between gap-2">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    Tax-Loss Harvesting Opportunity
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Offset FY 2025-26 Short-Term Gains before Mar 31
                  </span>
                </div>
                <StatusBadge variant="paper" label="EST. SAVE ₹9,700" compact={true} />
              </div>
              <svg width="100%" height="58" viewBox="0 0 380 58" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '100%', height: '58px', flexShrink: 0 }}>
                <text x="0" y="14" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"STCG Before Harvest: ₹3,12,400"}</text>
                <text x="380" y="14" textAnchor="end" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#93C5FD">{"After: ₹2,63,900"}</text>
                <rect x="0" y="24" width="380" height="16" rx="6" fill="#1F242E" />
                <rect x="0" y="24" width="321" height="16" rx="6" fill="#10B981" />
                <rect x="321" y="24" width="59" height="16" rx="6" fill="#3B82F6" />
                <text x="14" y="54" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6EE7B7">{"Remaining taxable ₹2,63,900"}</text>
                <text x="380" y="54" textAnchor="end" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#93C5FD">{"Harvestable loss -₹48,500"}</text>
              </svg>
              <div className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                  2 unrealised losing lots in <span className="text-text-primary font-semibold">Zerodha · Stocks</span>
                </span>
                <div className="py-[5px] px-[10px] rounded-sm bg-paper">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block whitespace-pre leading-[14px] text-white">
                    Review Lots
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full rounded-md overflow-clip bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between py-[14px] px-[18px] bg-bg-surface-raised border-b border-b-solid border-b-border-subtle">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Detailed Tax Worksheet
                </span>
                <StatusBadge variant="ok" label="NET +₹14,82,450" compact={true} />
              </div>
              <div className="flex items-center gap-[6px]">
                <div className="py-1 px-[10px] rounded-sm bg-[#1D4ED833] border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                    All Sections
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    F&amp;O / MCX
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Capital Gains
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Expenses
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center py-[10px] px-[18px] gap-[10px] [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-border-subtle">
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide w-[250px] inline-block shrink-0 leading-3 text-text-muted">
                TAX HEAD &amp; RULE
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide w-[150px] inline-block shrink-0 leading-3 text-text-muted">
                BROKER
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide text-right w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                TURNOVER
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide text-right w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                GROSS P&amp;L
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide text-right w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                EXPENSES
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide text-right grow basis-[0%] inline-block leading-3 text-text-muted">
                TAXABLE NET
              </span>
              <span className="font-['Inter',system-ui] text-[10px] font-bold tracking-wide text-right w-[90px] inline-block shrink-0 leading-3 text-text-muted">
                LOT VIEW
              </span>
            </div>
            <div className="flex items-center py-3 px-[18px] gap-[10px] border-b border-b-solid border-b-border-subtle">
              <div className="w-[250px] flex flex-col gap-[2px] shrink-0">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Non-Speculative Business (F&amp;O)
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Section 43(5) · Slab rate
                </span>
              </div>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                Dhan · F&amp;O
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                ₹2,68,40,000
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                +₹8,83,460
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 [color:#FDA4AF] text-sm/tight">
                -₹1,02,410
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold text-right grow basis-[0%] inline-block [color:#10B981] text-sm/tight">
                +₹7,81,050
              </span>
              <span className="font-['Inter',system-ui] text-xs text-right w-[90px] inline-block shrink-0 leading-[14px] text-text-muted">
                Show ▸
              </span>
            </div>
            <div className="flex items-center py-3 px-[18px] gap-[10px] bg-[#1D4ED814] border-b border-b-solid border-b-[#3B82F659]">
              <div className="w-[250px] flex flex-col gap-[2px] shrink-0">
                <span className="font-['Inter',system-ui] font-bold inline-block text-info-text text-sm/tight">
                  Short-Term Capital Gains (STCG)
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-info-text">
                  Section 111A · 20% flat · FIFO matched
                </span>
              </div>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-text-primary text-sm/tight">
                Zerodha · Stocks
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                ₹52,60,000
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                +₹3,12,400
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 [color:#FDA4AF] text-sm/tight">
                -₹18,200
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold text-right grow basis-[0%] inline-block [color:#10B981] text-sm/tight">
                +₹2,94,200
              </span>
              <span className="font-['Inter',system-ui] text-xs font-bold text-right w-[90px] inline-block shrink-0 leading-[14px] text-info-text">
                Hide ▾
              </span>
            </div>
            <div className="flex flex-col py-[14px] px-[22px] gap-[10px] [background-color:var(--color-bg-chrome)] border-b border-b-solid border-b-[#3B82F659]">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-xs font-bold tracking-[0.05em] inline-block leading-[14px] text-info-text">
                    EXPANDED FIFO LOT MATCH · RELIANCE (ZERODHA · STOCKS)
                  </span>
                  <StatusBadge variant="ok" label="MATCHED TO STATEMENT" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Sell: 14 Feb 2026 · 100 qty @ ₹3,040.00
                </span>
              </div>
              <div className="flex flex-col rounded-sm overflow-clip min-h-[0px] bg-bg-surface border border-solid border-border-subtle">
                <div className="flex py-[7px] px-3 gap-2 bg-bg-elevated border-b border-b-solid border-b-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[110px] inline-block shrink-0 leading-3 text-text-muted">
                    BUY DATE
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold w-[70px] inline-block shrink-0 leading-3 text-text-muted">
                    QTY
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold text-right w-[110px] inline-block shrink-0 leading-3 text-text-muted">
                    BUY PRICE
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold text-right w-[110px] inline-block shrink-0 leading-3 text-text-muted">
                    SELL PRICE
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold text-right w-[100px] inline-block shrink-0 leading-3 text-text-muted">
                    HOLD DAYS
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold text-right w-[110px] inline-block shrink-0 leading-3 text-text-muted">
                    STT &amp; FEES
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold text-right grow basis-[0%] inline-block leading-3 text-text-muted">
                    LOT GAIN (STCG)
                  </span>
                </div>
                <div className="flex py-2 px-3 gap-2 border-b border-b-solid border-b-bg-hover">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    12 Sep 2025
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[70px] inline-block shrink-0 leading-[14px] text-text-primary">
                    50
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    ₹2,810.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    ₹3,040.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                    155d
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] [color:#FDA4AF]">
                    -₹340.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold text-right grow basis-[0%] inline-block leading-[14px] text-profit-text">
                    +₹11,160.00
                  </span>
                </div>
                <div className="flex py-2 px-3 gap-2 border-b border-b-solid border-b-bg-hover">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    04 Nov 2025
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[70px] inline-block shrink-0 leading-[14px] text-text-primary">
                    30
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    ₹2,895.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    ₹3,040.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                    102d
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] [color:#FDA4AF]">
                    -₹210.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold text-right grow basis-[0%] inline-block leading-[14px] text-profit-text">
                    +₹4,140.00
                  </span>
                </div>
                <div className="flex py-2 px-3 gap-2">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    19 Dec 2025
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs w-[70px] inline-block shrink-0 leading-[14px] text-text-primary">
                    20
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    ₹2,940.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] text-[#C8D0DC]">
                    ₹3,040.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[100px] inline-block shrink-0 leading-[14px] text-text-secondary">
                    57d
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs text-right w-[110px] inline-block shrink-0 leading-[14px] [color:#FDA4AF]">
                    -₹150.00
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold text-right grow basis-[0%] inline-block leading-[14px] text-profit-text">
                    +₹1,850.00
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center py-3 px-[18px] gap-[10px] border-b border-b-solid border-b-border-subtle">
              <div className="w-[250px] flex flex-col gap-[2px] shrink-0">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Long-Term Capital Gains (LTCG)
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-[#A78BFA]">
                  Section 112A · ₹1,25,000 exempt applied
                </span>
              </div>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                Zerodha · Stocks
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                ₹16,80,000
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                +₹2,48,600
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-[#A78BFA] text-sm/tight">
                -₹1,25,000 ex.
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold text-right grow basis-[0%] inline-block [color:#10B981] text-sm/tight">
                +₹1,23,600*
              </span>
              <span className="font-['Inter',system-ui] text-xs text-right w-[90px] inline-block shrink-0 leading-[14px] text-text-muted">
                Show ▸
              </span>
            </div>
            <div className="flex items-center py-3 px-[18px] gap-[10px] border-b border-b-solid border-b-border-subtle">
              <div className="w-[250px] flex flex-col gap-[2px] shrink-0">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Speculative Intraday Equity
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Section 43(5) · Same-day trades
                </span>
              </div>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                Zerodha · Stocks
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                ₹21,40,000
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                +₹84,200
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 [color:#FDA4AF] text-sm/tight">
                -₹11,400
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold text-right grow basis-[0%] inline-block [color:#10B981] text-sm/tight">
                +₹72,800
              </span>
              <span className="font-['Inter',system-ui] text-xs text-right w-[90px] inline-block shrink-0 leading-[14px] text-text-muted">
                Show ▸
              </span>
            </div>
            <div className="flex items-center py-3 px-[18px] gap-[10px] border-b border-b-solid border-b-border-subtle">
              <div className="w-[250px] flex flex-col gap-[2px] shrink-0">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                  Commodities Business (MCX)
                </span>
                <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  Non-Speculative · Slab rate
                </span>
              </div>
              <span className="font-['Inter',system-ui] w-[150px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                Fyers · MCX
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-[#C8D0DC] text-sm/tight">
                ₹42,10,000
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                +₹1,18,000
              </span>
              <span className="font-['JetBrains_Mono',system-ui] text-right w-[130px] inline-block shrink-0 [color:#FDA4AF] text-sm/tight">
                -₹32,200
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-bold text-right grow basis-[0%] inline-block [color:#10B981] text-sm/tight">
                +₹85,800
              </span>
              <span className="font-['Inter',system-ui] text-xs text-right w-[90px] inline-block shrink-0 leading-[14px] text-text-muted">
                Show ▸
              </span>
            </div>
            <div className="flex items-center justify-between py-[11px] px-[18px] gap-3 bg-bg-surface-raised">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                <span className="text-text-primary font-semibold">Deductible Charges (₹1,64,210):</span> Brokerage ₹41,280 · STT/CTT ₹78,640 · GST ₹12,490 · Stamp &amp; Exchange ₹19,800 · Data/Tools ₹12,000
              </span>
              <span className="font-['Inter',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-[#A78BFA]">
                *₹1,25,000 Sec 112A exemption reduces LTCG tax only
              </span>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[50%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                Showing 7 of 32 tax lots · Scrollable
              </span>
            </div>
          </div>
          <div className="flex flex-col w-full p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-[#10B9816B]">
            <div className="flex items-center justify-between gap-4">
              <div className="flex flex-col gap-[3px]">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    8-File CA Pack Manifest
                  </span>
                  <StatusBadge variant="ok" label="ITR-3 READY" compact={true} />
                  <StatusBadge variant="neutral" label="4.8 MB TOTAL" compact={true} dot={false} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Everything your Chartered Accountant needs to file ITR-3 — tamper-proof check passed and verified against all 3 brokers.
                </span>
              </div>
              <div className="flex items-center shrink-0 gap-2">
                <div className="py-2 px-[13px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-text-primary text-sm/tight">
                    Email Draft to CA
                  </span>
                </div>
                <div className="flex items-center py-2 px-4 rounded-sm gap-[6px] bg-[#047857] border border-solid [border-color:#10B981]">
                  <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                    <path d="M8 2.5V10.5M8 10.5L5 7.5M8 10.5L11 7.5M2.5 12.5H13.5" fill="none" stroke="#FFFFFF" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  <span className="font-['Inter',system-ui] font-bold inline-block whitespace-pre text-white text-sm/tight">
                    Download CA Pack (.zip)
                  </span>
                </div>
              </div>
            </div>
            <div className="flex w-full gap-3">
              <div className="flex flex-col grow basis-[0%] gap-2">
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      01_ITR3_Summary_FY25-26.pdf
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Complete tax worksheet &amp; slab summary
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    410 KB ✓
                  </span>
                </div>
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      02_Capital_Gains_FIFO_Schedule.xlsx
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      STCG, LTCG &amp; Sec 112A lot matches
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    1.2 MB ✓
                  </span>
                </div>
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      03_FnO_MCX_Turnover_44AB.xlsx
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Absolute profit/loss audit turnover log
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    940 KB ✓
                  </span>
                </div>
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      04_Intraday_Speculative_Ledger.csv
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Same-day equity buy/sell pairs
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    310 KB ✓
                  </span>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] gap-2">
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      05_Expenses_STT_GST_Register.xlsx
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Brokerage, STT, GST, stamp &amp; bills
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    520 KB ✓
                  </span>
                </div>
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      06_Broker_Reconciliation_Report.pdf
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Zerodha, Dhan &amp; Fyers match sheet
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    640 KB ✓
                  </span>
                </div>
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      07_AIS_TIS_Advance_Tax_Check.pdf
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      Challan 280 receipts &amp; dividends
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    580 KB ✓
                  </span>
                </div>
                <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex flex-col gap-px">
                    <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                      08_Carry_Forward_Losses_Schedule.csv
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      8-year STCL, LTCL &amp; F&amp;O loss ledger
                    </span>
                  </div>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    200 KB ✓
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div className="flex items-center justify-between w-full py-3 px-5 [background-color:var(--color-bg-chrome)] border-t border-t-solid border-t-border-subtle">
        <div className="flex items-center gap-[10px]">
          <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981] size-[7px]" />
          <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
            Tax records permanently online &lt; 50 MB/yr · Lakehouse ~15 GB/yr live (~29 GB 5-yr)
          </span>
        </div>
        <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
          FY 2025-26 · Last matched today 08:42 IST · Estimates only, verify with your CA
        </span>
      </div>
    </div>
  );
}
