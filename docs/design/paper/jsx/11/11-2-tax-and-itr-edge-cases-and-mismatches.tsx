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

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={4} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="tax" collapsed={false} actionBadge={4} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-5 pt-6 pb-9 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[22px] font-bold tracking-tight leading-7 inline-block text-text-primary">
                  Tax &amp; ITR — Edge Cases &amp; Reconciliation Alerts
                </span>
                <StatusBadge variant="danger" label="1 MISMATCH" compact={true} />
                <StatusBadge variant="warn" label="2 WARNINGS" compact={true} />
                <StatusBadge variant="neutral" label="1 LOCKED FY" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Every statement difference above ₹1, approaching audit thresholds, missing contract notes, and advance tax deadlines in one place.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-text-primary text-sm/tight">
                  Re-run Broker Check
                </span>
              </div>
              <div className="py-[7px] px-3 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-white text-sm/tight">
                  Download Exception Log
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-live">
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-[10px]">
                <div className="flex items-center justify-center shrink-0 rounded-md bg-[#BE123C33] border border-solid border-live size-[34px]">
                  <svg width="18" height="18" viewBox="0 0 18 18" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '18px', height: '18px', flexShrink: 0 }}>
                    <path d="M9 2L16.5 15H1.5L9 2Z" fill="none" stroke="#FB7185" strokeWidth="1.6" strokeLinejoin="round" />
                    <path d="M9 6.5V10M9 12.4V12.6" fill="none" stroke="#FB7185" strokeWidth="1.6" strokeLinecap="round" />
                  </svg>
                </div>
                <div className="flex flex-col gap-[2px]">
                  <div className="flex items-center gap-2">
                    <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                      Statement Mismatch &gt; ₹1 Flagged
                    </span>
                    <StatusBadge variant="danger" label="DIFF ₹168.15" compact={true} />
                    <StatusBadge variant="neutral" label={'Dhan · F&O'} compact={true} dot={false} />
                  </div>
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Contract note #DN-2026-0412 revised stamp &amp; STT rounding. Fix or accept broker figure before exporting your CA Pack.
                  </span>
                </div>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block whitespace-pre leading-[14px] [color:#FDA4AF]">
                Tolerance: ±₹1.00
              </span>
            </div>
            <div className="flex w-full gap-3">
              <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-info-text">
                    BROKER STATEMENT · DHAN F&amp;O
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Feb 2026 CSV
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Gross Realised P&amp;L
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    +₹10,01,460.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Brokerage
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    ₹24,180.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    STT (Securities Tax)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-warn-text text-sm/tight">
                    ₹49,812.50
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    GST (18%)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-warn-text text-sm/tight">
                    ₹7,845.65
                  </span>
                </div>
                <div className="h-px shrink-0 bg-border-subtle" />
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    Net Profit After Charges
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    +₹9,19,621.85
                  </span>
                </div>
              </div>
              <div className="flex flex-col grow basis-[0%] p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-text-secondary">
                    TRUEFILL LEDGER
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Computed from fills
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Gross Realised P&amp;L
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    +₹10,01,460.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Brokerage
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    ₹24,180.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    STT (Securities Tax)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    ₹49,670.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    GST (18%)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    ₹7,820.00
                  </span>
                </div>
                <div className="h-px shrink-0 bg-border-subtle" />
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    Net Profit After Charges
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    +₹9,19,790.00
                  </span>
                </div>
              </div>
              <div className="flex flex-col w-sidebar shrink-0 p-[14px] rounded-md gap-2 bg-[#BE123C1A] border border-solid border-[#F43F5E6B]">
                <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] [color:#FDA4AF]">
                  DIFFERENCE
                </span>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    Gross P&amp;L
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-profit-text text-sm/tight">
                    ₹0.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    Brokerage
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-profit-text text-sm/tight">
                    ₹0.00
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    STT
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-[#FB7185] text-sm/tight">
                    +₹142.50
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    GST
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-[#FB7185] text-sm/tight">
                    +₹25.65
                  </span>
                </div>
                <div className="h-px shrink-0 bg-[#F43F5E59]" />
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] font-bold inline-block [color:#FDA4AF] text-sm/tight">
                    Total Gap
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-[#FB7185] text-base/tight">
                    ₹168.15
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between gap-3">
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Recommended: Accept Broker Statement figure so CA Pack matches Dhan's official annual tax P&amp;L.
              </span>
              <div className="flex items-center gap-2">
                <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    Re-import Contract Note
                  </span>
                </div>
                <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                    Mark Reviewed
                  </span>
                </div>
                <div className="py-[7px] px-[14px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                    Accept Broker Figure
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex items-center w-full p-[18px] rounded-md gap-6 bg-bg-surface border border-solid border-[#D97706]">
            <svg width="280" height="174" viewBox="0 0 280 174" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '280px', height: '174px' }}>
              <path d="M 42 120 A 98 98 0 0 1 238 120" fill="none" stroke="#1F242E" strokeWidth="20" strokeLinecap="round" />
              <path d="M 42 120 A 98 98 0 0 1 197.6 40.7" fill="none" stroke="#10B981" strokeWidth="20" strokeLinecap="round" style={{ opacity: '0.82' }} />
              <path d="M 203.2 45.6 A 98 98 0 0 1 233.6 91.6" fill="none" stroke="#F59E0B" strokeWidth="20" />
              <path d="M 235.6 97 A 98 98 0 0 1 238 120" fill="none" stroke="#F43F5E" strokeWidth="20" strokeLinecap="round" />
              <line x1="140" y1="120" x2="210.5" y2="90.0" stroke="#FDE68A" strokeWidth="3.5" strokeLinecap="round" />
              <circle cx="140" cy="120" r="8" fill="#FDE68A" />
              <circle cx="140" cy="120" r="3.5" fill="#0A0B0D" />
              <text x="42" y="139" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"₹0"}</text>
              <text x="140" y="14" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"₹5 Cr"}</text>
              <text x="238" y="139" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#FDA4AF">{"₹10 Cr"}</text>
              <text x="140" y="154" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="22" fontWeight="700" fill="#F59E0B">{"₹8.72 Cr"}</text>
              <text x="140" y="170" textAnchor="middle" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"87.2% of ₹10 Cr Limit"}</text>
            </svg>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-[10px]">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                  Approaching ₹10 Cr Section 44AB Tax Audit Limit
                </span>
                <StatusBadge variant="warn" label="AMBER ZONE · 87.2%" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-base/normal">
                Example scenario: At current trading pace, projected year-end F&amp;O &amp; MCX turnover reaches <span className="text-warn-text font-['JetBrains_Mono',system-ui] font-bold">₹9.64 Cr</span>. Crossing ₹10 Cr makes a mandatory Chartered Accountant tax audit apply under Section 44AB.
              </span>
              <div className="flex w-full gap-[10px]">
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide inline-block leading-3 text-text-muted">
                    BUFFER REMAINING
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-warn-text">
                    ₹1.28 Cr
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide inline-block leading-3 text-text-muted">
                    PROJECTED MAR 31
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                    ₹9.64 Cr
                  </span>
                </div>
                <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] font-semibold tracking-wide inline-block leading-3 text-text-muted">
                    DIGITAL SHARE
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-profit-text">
                    99.4%
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-[#F59E0B6B]">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Missing Contract-Note CSV
                  </span>
                  <StatusBadge variant="warn" label="2 DAYS MISSING" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                  Fyers · Commodities
                </span>
              </div>
              <span className="font-['Inter',system-ui] text-sm leading-[18px] inline-block text-[#C8D0DC]">
                Contract notes for <span className="text-text-primary font-['JetBrains_Mono',system-ui]">18 Feb 2026</span> and <span className="text-text-primary font-['JetBrains_Mono',system-ui]">24 Feb 2026</span> have not been uploaded yet (1 CRUDEOIL position affected). Exact CTT &amp; stamp duty cannot be finalised until imported.
              </span>
              <div className="flex flex-col p-3 rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    Zerodha · Stocks
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                    12 / 12 months ✓
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    Dhan · F&amp;O
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                    12 / 12 (1 diff)
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    Fyers · Commodities
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                    10 / 12 months
                  </span>
                </div>
              </div>
              <div className="flex justify-end gap-2">
                <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                    Remind Later
                  </span>
                </div>
                <div className="py-[7px] px-[14px] rounded-sm bg-[#B45309] border border-solid [border-color:#F59E0B]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                    Upload Fyers CSV
                  </span>
                </div>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-[#3B82F673]">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Advance Tax Due in 5 Days
                  </span>
                  <StatusBadge variant="warn" label="DUE 15 MAR" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-warn-text">
                  Q4 · 100%
                </span>
              </div>
              <div className="flex items-baseline justify-between">
                <span className="font-['JetBrains_Mono',system-ui] text-[26px] font-bold inline-block leading-8 text-text-primary">
                  ₹62,680
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Remaining of ₹3,42,680 total
                </span>
              </div>
              <svg width="100%" height="34" viewBox="0 0 460 34" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '100%', height: '34px', flexShrink: 0 }}>
                <rect x="0" y="4" width="460" height="12" rx="6" fill="#1F242E" />
                <rect x="0" y="4" width="376" height="12" rx="6" fill="#3B82F6" />
                <rect x="376" y="4" width="84" height="12" rx="6" fill="#F59E0B" style={{ opacity: '0.55' }} />
                <text x="0" y="30" fontFamily="JetBrains Mono" fontSize="10" fill="#93C5FD">{"81.7% Paid (₹2,80,000)"}</text>
                <text x="460" y="30" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#FCD34D">{"18.3% Due"}</text>
              </svg>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                Paying on or before 15 Mar avoids 1% monthly interest under Sections 234B &amp; 234C. Keep Challan 280 PDF for your CA Pack.
              </span>
              <div className="flex justify-end gap-2">
                <div className="py-[7px] px-[14px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                    Open Challan Checklist
                  </span>
                </div>
              </div>
            </div>
          </div>
          <ToastBanner tone="info" title="VIEWING LOCKED FINANCIAL YEAR — FY 2024-25 IS READ-ONLY" message="ITR-3 was filed on 24 Jul 2025 (Ack #94821048219) and locked on 02 Aug 2025. Editing trades, lot matches, or expenses is permanently disabled to keep your audit archive intact." actionLabel="Download Filed CA Pack" />
          <div className="flex items-center justify-between w-full py-4 px-[18px] rounded-md bg-bg-surface border border-solid [border-color:#323846]">
            <div className="flex items-center gap-3">
              <div className="flex items-center justify-center shrink-0 rounded-md bg-bg-elevated border border-solid [border-color:#323846] size-[38px]">
                <svg width="18" height="18" viewBox="0 0 18 18" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '18px', height: '18px', flexShrink: 0 }}>
                  <rect x="3.5" y="8" width="11" height="7.5" rx="1.5" fill="none" stroke="#A0A8B8" strokeWidth="1.5" />
                  <path d="M6 8V5.5C6 3.84 7.34 2.5 9 2.5C10.66 2.5 12 3.84 12 5.5V8" fill="none" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
                </svg>
              </div>
              <div className="flex flex-col gap-[2px]">
                <div className="flex items-center gap-2">
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    FY 2024-25 · LOCKED ARCHIVE
                  </span>
                  <StatusBadge variant="neutral" label="READ-ONLY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  Net profit ₹12,51,900 · Tax paid ₹2,68,400 · CA Pack size 4.2 MB · Stored permanently online
                </span>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-[#C8D0DC] text-sm/tight">
                  View Audit Trail
                </span>
              </div>
              <div className="py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-text-muted text-sm/tight">
                  Edit Disabled
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div className="flex items-center justify-between w-full py-3 px-5 [background-color:var(--color-bg-chrome)] border-t border-t-solid border-t-border-subtle">
        <div className="flex items-center gap-[10px]">
          <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#F59E0B] size-[7px]" />
          <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
            Tax records permanently online &lt; 50 MB/yr · Lakehouse ~15 GB/yr live (~29 GB 5-yr)
          </span>
        </div>
        <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
          Mismatch tolerance ₹1.00 · Auto-checks run after every broker statement upload
        </span>
      </div>
    </div>
  );
}
