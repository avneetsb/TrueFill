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

function EmptyStateCard({
  kind = 'empty',
  title = 'No open trades right now',
  description = 'Market opens at 09:15 IST. Active positions and waiting orders will appear here automatically once live trading begins.',
  code = 'WAITING FOR MARKET OPEN',
  ctaLabel = 'Open Option Chain', style,
}: {
  kind?: 'empty' | 'zero_winners' | 'holiday' | 'partial' | 'null_data' | 'error_widget' | 'error_route' | 'offline';
  title?: string;
  description?: string;
  code?: string;
  ctaLabel?: string;
} & { style?: React.CSSProperties }) {
  const accent: Record<string, { border: string; iconBg: string; iconFg: string; btnBg: string; btnBorder: string }> = {
    empty: { border: 'var(--color-border-strong)', iconBg: 'var(--color-bg-elevated)', iconFg: 'var(--color-text-secondary)', btnBg: 'var(--color-bg-elevated)', btnBorder: 'var(--color-border-strong)' },
    null_data: { border: 'var(--color-border-strong)', iconBg: 'var(--color-bg-elevated)', iconFg: 'var(--color-text-muted)', btnBg: 'var(--color-bg-elevated)', btnBorder: 'var(--color-border-strong)' },
    zero_winners: { border: 'var(--color-info-border)', iconBg: 'var(--color-info-tint)', iconFg: 'var(--color-info-text)', btnBg: 'var(--color-paper)', btnBorder: 'var(--color-paper-bright)' },
    holiday: { border: 'var(--color-warn-border)', iconBg: 'var(--color-warn-tint)', iconFg: 'var(--color-warn-text)', btnBg: 'var(--color-bg-elevated)', btnBorder: 'var(--color-border-strong)' },
    partial: { border: 'var(--color-warn-border)', iconBg: 'var(--color-warn-tint)', iconFg: 'var(--color-warn-text)', btnBg: '#92400E', btnBorder: 'var(--color-warn)' },
    error_widget: { border: 'var(--color-loss-border)', iconBg: 'var(--color-loss-tint)', iconFg: 'var(--color-loss-text)', btnBg: 'var(--color-live-tint)', btnBorder: 'var(--color-live)' },
    error_route: { border: 'var(--color-live)', iconBg: 'var(--color-live-tint)', iconFg: '#FB7185', btnBg: 'var(--color-live)', btnBorder: 'var(--color-live-bright)' },
    offline: { border: 'var(--color-warn)', iconBg: 'var(--color-warn-tint)', iconFg: 'var(--color-warn-text)', btnBg: '#92400E', btnBorder: 'var(--color-warn)' },
  };
  const a = accent[kind] ?? accent.empty;
  return (
    <div
      layer-name="Empty state card"
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 12,
        padding: '28px 24px',
        backgroundColor: 'var(--color-bg-surface)',
        border: `1px dashed ${a.border}`,
        borderRadius: 8,
        width: '100%', ...style,
      }}
    >
      <div
        layer-name="State icon"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          width: 40,
          height: 40,
          borderRadius: 8,
          backgroundColor: a.iconBg,
          border: `1px solid ${a.border}`,
        }}
      >
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          {kind === 'error_widget' || kind === 'error_route' ? (
            <>
              <path d="M10 2.5L18 16.5H2L10 2.5Z" stroke={a.iconFg} strokeWidth="1.6" strokeLinejoin="round" />
              <path d="M10 7.5V11.5M10 14V14.2" stroke={a.iconFg} strokeWidth="1.6" strokeLinecap="round" />
            </>
          ) : kind === 'holiday' ? (
            <>
              <rect x="3" y="4.5" width="14" height="12.5" rx="2" stroke={a.iconFg} strokeWidth="1.6" />
              <path d="M3 8.5H17M7 2.5V5.5M13 2.5V5.5" stroke={a.iconFg} strokeWidth="1.6" strokeLinecap="round" />
            </>
          ) : kind === 'offline' ? (
            <>
              <path d="M3 7.5C6.8 4 13.2 4 17 7.5M5.5 10.5C8 8.2 12 8.2 14.5 10.5M3 3L17 17" stroke={a.iconFg} strokeWidth="1.6" strokeLinecap="round" />
              <circle cx="10" cy="14" r="1.2" fill={a.iconFg} />
            </>
          ) : kind === 'partial' ? (
            <>
              <circle cx="10" cy="10" r="7" stroke={a.iconFg} strokeWidth="1.6" />
              <path d="M10 3A7 7 0 0 1 10 17Z" fill={a.iconFg} opacity="0.65" />
            </>
          ) : kind === 'null_data' ? (
            <path d="M5.5 10H14.5" stroke={a.iconFg} strokeWidth="2" strokeLinecap="round" />
          ) : (
            <>
              <rect x="3" y="3" width="14" height="14" rx="2" stroke={a.iconFg} strokeWidth="1.6" />
              <path d="M6.5 10H13.5M10 6.5V13.5" stroke={a.iconFg} strokeWidth="1.5" strokeLinecap="round" opacity="0.5" />
            </>
          )}
        </svg>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 4, maxWidth: 460 }}>
        <span
          style={{
            fontFamily: 'Inter',
            fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
            fontSize: 15,
            fontWeight: 600,
            lineHeight: '20px',
            color: 'var(--color-text-primary)',
            textAlign: 'center',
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
            lineHeight: '18px',
            color: 'var(--color-text-secondary)',
            textAlign: 'center',
          }}
        >
          {description}
        </span>
      </div>
      {code && (
        <span
          style={{
            fontFamily: 'JetBrains Mono',
            fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
            fontVariantNumeric: 'tabular-nums',
            fontSize: 11,
            fontWeight: 500,
            lineHeight: '14px',
            color: a.iconFg,
            backgroundColor: a.iconBg,
            padding: '3px 8px',
            borderRadius: 4,
          }}
        >
          {code}
        </span>
      )}
      {ctaLabel && (
        <div
          layer-name="Empty state CTA"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '7px 14px',
            backgroundColor: a.btnBg,
            border: `1px solid ${a.btnBorder}`,
            borderRadius: 6,
          }}
        >
          <span
            style={{
              fontFamily: 'Inter',
              fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
              fontSize: 12,
              fontWeight: 600,
              lineHeight: '16px',
              color: '#FFFFFF',
            }}
          >
            {ctaLabel}
          </span>
        </div>
      )}
    </div>
  );
}

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="paper" device="desktop" mtmText="₹0.00" deltaText="Delta 0" gammaText="Gamma 0.00" vegaText="Vega ₹0" marginPct="0.0%" cashRatioPct="100.0%" regimeLabel="New FY Standby" unackedAlerts={0} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="tax" collapsed={false} actionBadge={0} lifecycleBadge={0} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-5 pt-6 pb-9 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[22px] font-bold tracking-tight leading-7 inline-block text-text-primary">
                  Tax &amp; ITR — Empty, First-Time, Loading &amp; Error States
                </span>
                <StatusBadge variant="paper" label="FY 2026-27 PREVIEW" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Reference views for a brand-new financial year, first-time broker CSV import, background FIFO calculation shimmer, and recoverable CA Pack export failures.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-[6px]">
              <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                  Empty FY
                </span>
              </div>
              <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  First-Time
                </span>
              </div>
              <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                  Loading
                </span>
              </div>
              <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] [color:#FDA4AF]">
                  Export Error
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full p-[18px] rounded-md gap-4 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  1. New Financial Year — Empty State
                </span>
                <StatusBadge variant="info" label="FY 2026-27" compact={true} dot={false} />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                Apr 01, 2026 – Mar 31, 2027
              </span>
            </div>
            <EmptyStateCard kind="empty" title="No live trades yet for FY 2026-27" description={'Your new tax year opened cleanly with ₹0 turnover. Live orders across Zerodha · Stocks, Dhan · F&O, and Fyers · Commodities will populate your FIFO lot worksheet automatically as trades close.'} code="OPENING CARRY-FORWARD LOSS: ₹61,000 BROUGHT FROM FY 2025-26" ctaLabel="Open Prior Year (FY 2025-26)" />
            <div className="flex flex-col py-[14px] px-4 rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] font-bold inline-block text-[#C8D0DC] text-sm/tight">
                  FY 2026-27 Tax Calendar Timeline
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-info-text">
                  TODAY: APR 02
                </span>
              </div>
              <svg width="100%" height="84" viewBox="0 0 1080 84" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '100%', height: '84px', flexShrink: 0 }}>
                <line x1="40" y1="38" x2="1040" y2="38" stroke="#323846" strokeWidth="3" strokeLinecap="round" />
                <line x1="40" y1="38" x2="64" y2="38" stroke="#3B82F6" strokeWidth="3" strokeLinecap="round" />
                <circle cx="40" cy="38" r="7" fill="#3B82F6" stroke="#0E1014" strokeWidth="2" />
                <text x="40" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#93C5FD">{"Apr 1"}</text>
                <text x="40" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"FY Starts"}</text>
                <circle cx="215" cy="38" r="6" fill="#181B22" stroke="#6E7788" strokeWidth="2" />
                <text x="215" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#C8D0DC">{"Jun 15"}</text>
                <text x="215" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Q1 Tax (15%)"}</text>
                <circle cx="345" cy="38" r="6" fill="#181B22" stroke="#F59E0B" strokeWidth="2" />
                <text x="345" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FCD34D">{"Jul 31"}</text>
                <text x="345" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#FCD34D">{"File FY 25-26 ITR"}</text>
                <circle cx="515" cy="38" r="6" fill="#181B22" stroke="#6E7788" strokeWidth="2" />
                <text x="515" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#C8D0DC">{"Sep 15"}</text>
                <text x="515" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Q2 Tax (45%)"}</text>
                <circle cx="715" cy="38" r="6" fill="#181B22" stroke="#6E7788" strokeWidth="2" />
                <text x="715" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#C8D0DC">{"Dec 15"}</text>
                <text x="715" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Q3 Tax (75%)"}</text>
                <circle cx="920" cy="38" r="6" fill="#181B22" stroke="#6E7788" strokeWidth="2" />
                <text x="920" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#C8D0DC">{"Mar 15"}</text>
                <text x="920" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Q4 Tax (100%)"}</text>
                <circle cx="1040" cy="38" r="7" fill="#181B22" stroke="#10B981" strokeWidth="2" />
                <text x="1040" y="20" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#6EE7B7">{"Mar 31"}</text>
                <text x="1040" y="62" textAnchor="middle" fontFamily="Inter" fontSize="10" fill="#A0A8B8">{"Harvest Cutoff"}</text>
              </svg>
            </div>
          </div>
          <div className="flex flex-col w-full p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  2. First-Time Setup — Import Historical Broker Statements
                </span>
                <StatusBadge variant="paper" label="DROPZONE" compact={true} dot={false} />
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                CSV, XLSX, or digitally signed PDF · Max 25 MB each
              </span>
            </div>
            <div className="flex flex-col items-center justify-center py-7 px-6 rounded-md gap-3 [background-color:var(--color-bg-chrome)] [border-width:1.5px] border-dashed [border-color:#3B82F6]">
              <div className="flex items-center justify-center rounded-md shrink-0 bg-[#1D4ED829] border border-solid border-[#3B82F673] size-[44px]">
                <svg width="22" height="22" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '22px', height: '22px', flexShrink: 0 }}>
                  <path d="M12 16V4M12 4L7.5 8.5M12 4L16.5 8.5M4 17V19C4 20.1 4.9 21 6 21H18C19.1 21 20 20.1 20 19V17" fill="none" stroke="#93C5FD" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
              </div>
              <div className="flex flex-col items-center gap-1">
                <span className="font-['Inter',system-ui] text-md font-semibold inline-block leading-[18px] text-text-primary">
                  Drag &amp; drop broker contract notes or annual Tax P&amp;L CSV
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                  TrueFill parses fills locally on your Mac — your statements never leave this machine.
                </span>
              </div>
              <div className="flex items-center gap-2">
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#C8D0DC]">
                    Zerodha · Stocks
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#C8D0DC]">
                    Dhan · F&amp;O
                  </span>
                </div>
                <div className="py-1 px-[10px] rounded-[calc(infinity*1px)] bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#C8D0DC]">
                    Fyers · Commodities
                  </span>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <div className="py-2 px-4 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                    Browse Files
                  </span>
                </div>
                <div className="py-2 px-4 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                    Load Sample Statement
                  </span>
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between gap-[10px]">
              <div className="flex items-center grow basis-[0%] py-2 px-3 rounded-sm gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  1
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                  Pick broker format
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-2 px-3 rounded-sm gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  2
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                  Drop CSV or PDF
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-2 px-3 rounded-sm gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  3
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                  Auto-match FIFO lots
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-2 px-3 rounded-sm gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  4
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                  Verify ₹1 tolerance
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    3. Loading Skeleton — Worksheet &amp; Donut
                  </span>
                  <StatusBadge variant="neutral" label="CALCULATING" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                  FIFO LOTS
                </span>
              </div>
              <div className="flex items-center p-[14px] rounded-md gap-4 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <svg width="112" height="112" viewBox="0 0 112 112" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '112px', height: '112px' }}>
                  <circle cx="56" cy="56" r="42" fill="none" stroke="#1F242E" strokeWidth="14" />
                  <circle cx="56" cy="56" r="42" transform="rotate(-40 56 56)" fill="none" stroke="#2D3442" strokeWidth="14" strokeDasharray="90 174" />
                  <rect x="34" y="49" width="44" height="12" rx="4" fill="#1F242E" />
                </svg>
                <div className="flex flex-col grow basis-[0%] gap-[10px]">
                  <div className="h-3 w-[75%] rounded-sm shrink-0 bg-[#232833]" />
                  <div className="h-[10px] w-[92%] rounded-sm shrink-0 bg-[#1B1F28]" />
                  <div className="h-[10px] w-[64%] rounded-sm shrink-0 bg-[#232833]" />
                  <div className="h-[10px] w-[82%] rounded-sm shrink-0 bg-[#1B1F28]" />
                </div>
              </div>
              <div className="flex flex-col p-[14px] rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex pb-[6px] gap-[10px] border-b border-b-solid border-b-bg-hover">
                  <div className="h-[10px] w-[34%] rounded-xs bg-[#232833]" />
                  <div className="h-[10px] w-[20%] rounded-xs bg-[#1B1F28]" />
                  <div className="h-[10px] w-[20%] rounded-xs bg-[#1B1F28]" />
                  <div className="h-[10px] grow basis-[0%] rounded-xs bg-[#232833]" />
                </div>
                <div className="flex gap-[10px]">
                  <div className="h-[14px] w-[34%] rounded-xs bg-bg-hover" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-[#191D25]" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-[#191D25]" />
                  <div className="h-[14px] grow basis-[0%] rounded-xs bg-[#232833]" />
                </div>
                <div className="flex gap-[10px]">
                  <div className="h-[14px] w-[34%] rounded-xs bg-[#232833]" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-bg-hover" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-[#191D25]" />
                  <div className="h-[14px] grow basis-[0%] rounded-xs bg-bg-hover" />
                </div>
                <div className="flex gap-[10px]">
                  <div className="h-[14px] w-[34%] rounded-xs bg-[#191D25]" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-[#232833]" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-bg-hover" />
                  <div className="h-[14px] grow basis-[0%] rounded-xs bg-[#232833]" />
                </div>
                <div className="flex gap-[10px]">
                  <div className="h-[14px] w-[34%] rounded-xs bg-bg-hover" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-[#191D25]" />
                  <div className="h-[14px] w-[20%] rounded-xs bg-bg-hover" />
                  <div className="h-[14px] grow basis-[0%] rounded-xs bg-[#191D25]" />
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-xs text-center inline-block leading-[14px] text-text-muted">
                Matching FIFO lots &amp; checking Section 112A exemptions… usually takes under 2 seconds.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[18px] rounded-md gap-[14px] bg-bg-surface border border-solid border-live">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    4. Export Error — Recoverable Failure
                  </span>
                  <StatusBadge variant="danger" label="EXPORT PAUSED" compact={true} />
                </div>
                <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 [color:#FDA4AF]">
                  6 / 8 DONE
                </span>
              </div>
              <div className="flex flex-col items-center py-5 px-[18px] rounded-md gap-[10px] bg-[#BE123C17] border border-dashed border-[#F43F5E73]">
                <div className="flex items-center justify-center rounded-md shrink-0 bg-[#F43F5E29] border border-solid border-[#F43F5E73] size-[40px]">
                  <svg width="20" height="20" viewBox="0 0 20 20" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '20px', height: '20px', flexShrink: 0 }}>
                    <path d="M10 2.5L18 16.5H2L10 2.5Z" fill="none" stroke="#FDA4AF" strokeWidth="1.6" strokeLinejoin="round" />
                    <path d="M10 7.5V11.5M10 14V14.2" fill="none" stroke="#FDA4AF" strokeWidth="1.6" strokeLinecap="round" />
                  </svg>
                </div>
                <span className="font-['Inter',system-ui] text-md font-bold text-center inline-block leading-[18px] text-text-primary">
                  Could not finish creating CA Pack (.zip)
                </span>
                <span className="font-['Inter',system-ui] text-sm text-center leading-[18px] inline-block text-[#C8D0DC]">
                  Building <span className="[color:#FDA4AF] font-['JetBrains_Mono',system-ui]">02_Capital_Gains_FIFO_Schedule.xlsx</span> timed out. Your trades and tax figures are completely safe — nothing was changed.
                </span>
                <div className="flex items-center gap-2">
                  <div className="py-2 px-4 rounded-sm bg-live border border-solid border-[#FB7185]">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-white text-sm/tight">
                      Retry Export
                    </span>
                  </div>
                  <div className="py-2 px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-[#C8D0DC] text-sm/tight">
                      Download Ready Files (6)
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex flex-col py-3 px-[14px] rounded-md gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <div className="flex justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    01, 03, 04, 05, 06, 07
                  </span>
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    Ready ✓
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] [color:#FDA4AF]">
                    02_Capital_Gains_FIFO_Schedule.xlsx
                  </span>
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-[#FB7185]">
                    Timed out
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    08_Carry_Forward_Losses_Schedule.csv
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Waiting
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      <div className="flex items-center justify-between w-full py-3 px-5 [background-color:var(--color-bg-chrome)] border-t border-t-solid border-t-border-subtle">
        <div className="flex items-center gap-[10px]">
          <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#3B82F6] size-[7px]" />
          <span className="font-['Inter',system-ui] text-xs font-medium inline-block leading-[14px] text-text-secondary">
            Tax records permanently online &lt; 50 MB/yr · Lakehouse ~15 GB/yr live (~29 GB 5-yr)
          </span>
        </div>
        <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
          Zero data loss on retry · All past FY archives remain read-only
        </span>
      </div>
    </div>
  );
}
