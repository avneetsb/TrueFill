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

function ModalShell({
  variant = 'default',
  title = 'Approve Strategy for Live Money',
  subtitle = 'Confirm with your 6-digit phone code before anything goes live',
  badgeText = 'CODE REQUIRED',
  width = 480,
  scrollable = false,
  children = [
    <div key="body" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 13, color: 'var(--color-text-secondary)', lineHeight: '20px' }}>
        Check every safety rule, live broker funds, and worst-case drawdown before starting real-money trading.
      </span>
    </div>,
  ],
  footer = (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'flex-end', gap: 8, width: '100%' }}>
      <div style={{ padding: '8px 14px', borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-strong)' }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-secondary)' }}>Cancel</span>
      </div>
      <div style={{ padding: '8px 14px', borderRadius: 6, backgroundColor: 'var(--color-paper)', border: '1px solid var(--color-paper-bright)' }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: '#FFFFFF' }}>Confirm</span>
      </div>
    </div>
  ), style,
}: {
  variant?: 'default' | 'danger' | 'totp' | 'drawer' | 'info' | 'warn';
  title?: string;
  subtitle?: string;
  badgeText?: string;
  /**
   * Modal width
   * @min 300
   * @max 680
   * @unit px
   */
  width?: number;
  scrollable?: boolean;
  children?: JSX.Element[];
  footer?: JSX.Element;
} & { style?: React.CSSProperties }) {
  const borderCol = variant === 'danger' ? 'var(--color-live)' : (variant === 'totp' || variant === 'info') ? 'var(--color-paper-bright)' : variant === 'warn' ? 'var(--color-warn)' : 'var(--color-border-strong)';
  const badgeBg = variant === 'danger' ? 'var(--color-live-tint)' : (variant === 'totp' || variant === 'info') ? 'var(--color-info-tint)' : variant === 'warn' ? 'var(--color-warn-tint)' : 'var(--color-bg-elevated)';
  const badgeFg = variant === 'danger' ? 'var(--color-live-text)' : (variant === 'totp' || variant === 'info') ? 'var(--color-info-text)' : variant === 'warn' ? 'var(--color-warn-text)' : 'var(--color-text-secondary)';
  const headerBg = variant === 'danger' ? 'var(--color-live-tint)' : variant === 'warn' ? 'var(--color-warn-tint)' : variant === 'info' ? 'var(--color-info-tint)' : 'var(--color-bg-surface-raised)';
  return (
    <div
      layer-name="Modal shell"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width,
        backgroundColor: 'var(--color-bg-surface)',
        border: `1px solid ${borderCol}`,
        borderRadius: variant === 'drawer' ? '12px 0 0 12px' : 12,
        overflow: 'hidden',
        flexShrink: 0, ...style,
      }}
    >
      <div
        layer-name="Modal header"
        style={{
          display: 'flex',
          alignItems: 'flex-start',
          justifyContent: 'space-between',
          gap: 12,
          padding: '16px 18px',
          backgroundColor: headerBg,
          borderBottom: '1px solid var(--color-border-subtle)',
        }}
      >
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, minWidth: 0 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 15, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '20px' }}>{title}</span>
            {badgeText && (
              <div style={{ padding: '2px 8px', borderRadius: 4, backgroundColor: badgeBg, border: `1px solid ${borderCol}` }}>
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, letterSpacing: '0.06em', color: badgeFg }}>{badgeText}</span>
              </div>
            )}
          </div>
          {subtitle && (
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, color: 'var(--color-text-secondary)', lineHeight: '16px' }}>{subtitle}</span>
          )}
        </div>
        <div style={{ width: 26, height: 26, borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0 }}>
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none">
            <path d="M2 2L8 8M8 2L2 8" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', width: '100%' }}>
        <div layer-name="Modal body" style={{ display: 'flex', flexDirection: 'column', gap: 12, padding: '16px 18px', flex: 1, minWidth: 0 }}>
          {children}
        </div>
        {scrollable && (
          <div
            layer-name="Modal scrollbar"
            style={{
              display: 'flex',
              flexDirection: 'column',
              width: 8,
              padding: '8px 2px',
              backgroundColor: 'var(--color-scrollbar-track)',
              borderLeft: '1px solid var(--color-border-row)',
              flexShrink: 0,
            }}
          >
            <div style={{ width: 4, height: 56, borderRadius: 9999, backgroundColor: 'var(--color-scrollbar-thumb)' }} />
          </div>
        )}
      </div>
      <div
        layer-name="Modal footer"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'flex-end',
          padding: '12px 18px',
          backgroundColor: 'var(--color-bg-chrome)',
          borderTop: '1px solid var(--color-border-subtle)',
        }}
      >
        {footer}
      </div>
    </div>
  );
}

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="tax" collapsed={true} actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-5 pt-6 pb-9 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-[22px] font-bold tracking-tight leading-7 inline-block text-text-primary">
                  Tax &amp; ITR — Popups, Hidden Drawers &amp; Interactions
                </span>
                <StatusBadge variant="info" label="64PX RAIL ACTIVE" compact={true} />
                <StatusBadge variant="neutral" label="4 OVERLAYS + MOTION SPEC" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[18px] inline-block text-text-secondary">
                Collapsed navigation rail showing the Lock Financial Year modal, Broker Contract-Note CSV upload popup, Deductible Expense drawer, carry-forward loss ledger, and progress bar animation timing.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-[6px]">
              <div className="py-[6px] px-[11px] rounded-sm bg-[#1D4ED82E] border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block whitespace-pre leading-[14px] text-info-text">
                  ⌘K Quick Actions
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-start justify-between w-full gap-5">
            <div className="flex flex-col grow basis-[0%] gap-2">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-info-text">
                1 · LOCK COMPLETED FINANCIAL YEAR MODAL
              </span>
              <ModalShell variant="totp" title="Lock FY 2025-26 as Read-Only" subtitle={'Freezes all trades, FIFO matches & expenses after ITR filing'} badgeText="CODE REQUIRED" width={610} footer={<div className="flex items-center justify-end w-full gap-2">
                  <div className="py-2 px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                      Cancel
                    </span>
                  </div>
                  <div className="py-2 px-[14px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                      Lock FY 2025-26
                    </span>
                  </div>
                </div>}>
                <div key="aHZG" className="flex flex-col p-3 rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                  <div className="flex items-center gap-2">
                    <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                      <path d="M3 8.5L6.5 12L13 4.5" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                    <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                      All 3 brokers reconciled within ±₹1.00
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                      <path d="M3 8.5L6.5 12L13 4.5" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                    <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                      8-file CA Pack exported (4.8 MB · verified intact)
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                      <path d="M3 8.5L6.5 12L13 4.5" fill="none" stroke="#10B981" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                    <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                      ITR-3 acknowledgement number recorded
                    </span>
                  </div>
                </div>
                <div key="aHZT" className="flex flex-col p-[14px] rounded-md gap-2 bg-[#1D4ED814] border border-solid border-[#3B82F659]">
                  <div className="flex items-center justify-between">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                      6-Digit Phone Code (Authenticator App)
                    </span>
                    <div className="flex items-center gap-[5px]">
                      <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '16px', height: '16px', flexShrink: 0 }}>
                        <circle cx="8" cy="8" r="6" fill="none" stroke="#1F242E" strokeWidth="2" />
                        <circle cx="8" cy="8" r="6" transform="rotate(-90 8 8)" fill="none" stroke="#3B82F6" strokeWidth="2" strokeDasharray="26 12" />
                      </svg>
                      <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                        21s
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="flex items-center justify-center w-[46px] h-[48px] rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                        4
                      </span>
                    </div>
                    <div className="flex items-center justify-center w-[46px] h-[48px] rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                        8
                      </span>
                    </div>
                    <div className="flex items-center justify-center w-[46px] h-[48px] rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                        2
                      </span>
                    </div>
                    <div className="w-2 h-[2px] shrink-0 [background-color:#323846]" />
                    <div className="flex items-center justify-center w-[46px] h-[48px] rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                        9
                      </span>
                    </div>
                    <div className="flex items-center justify-center w-[46px] h-[48px] rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] border border-solid [border-color:#3B82F6]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-text-primary">
                        1
                      </span>
                    </div>
                    <div className="flex items-center justify-center w-[46px] h-[48px] rounded-sm shrink-0 [background-color:var(--color-bg-chrome)] [border-width:1.5px] border-solid border-[#60A5FA]">
                      <span className="font-['JetBrains_Mono',system-ui] text-[20px] font-bold inline-block [line-height:24px] text-[#60A5FA]">
                        _
                      </span>
                    </div>
                  </div>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Offline 30s code from your authenticator app — never SMS OTP.
                  </span>
                </div>
                <div key="aI0G" className="flex items-center py-2 px-[10px] rounded-sm gap-2 bg-[#F59E0B1F] border border-solid border-[#F59E0B59]">
                  <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ flexShrink: '0', display: 'inline-block', width: '14px', height: '14px' }}>
                    <path d="M8 2L14.5 13.5H1.5L8 2Z" fill="none" stroke="#FCD34D" strokeWidth="1.4" strokeLinejoin="round" />
                    <path d="M8 6V9.2M8 11.2V11.4" fill="none" stroke="#FCD34D" strokeWidth="1.4" strokeLinecap="round" />
                  </svg>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#FDE68A]">
                    Locked years stay permanently read-only for audit safety and cannot be edited.
                  </span>
                </div>
              </ModalShell>
            </div>
            <div className="flex flex-col grow basis-[0%] gap-2">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-[#C8D0DC]">
                2 · UPLOAD BROKER CONTRACT-NOTE CSV POPUP
              </span>
              <ModalShell variant="default" title="Upload Broker Contract Note" subtitle={'Reconcile fills, STT, brokerage & GST against official broker records'} badgeText="CSV / PDF" width={610} footer={<div className="flex items-center justify-end w-full gap-2">
                  <div className="py-2 px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                      Cancel
                    </span>
                  </div>
                  <div className="py-2 px-[14px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                      Import &amp; Reconcile
                    </span>
                  </div>
                </div>}>
                <div key="aI0Q" className="flex flex-col gap-[6px]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    SELECT BROKER
                  </span>
                  <div className="flex gap-2">
                    <div className="grow basis-[0%] flex justify-center py-2 px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Zerodha · Stocks
                      </span>
                    </div>
                    <div className="grow basis-[0%] flex justify-center py-2 px-[10px] rounded-sm bg-[#1D4ED833] border border-solid [border-color:#3B82F6]">
                      <span className="font-['Inter',system-ui] font-bold inline-block text-info-text text-sm/tight">
                        Dhan · F&amp;O
                      </span>
                    </div>
                    <div className="grow basis-[0%] flex justify-center py-2 px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                        Fyers · Commodities
                      </span>
                    </div>
                  </div>
                </div>
                <div key="aI0Z" className="flex items-center justify-between py-[14px] px-4 rounded-md [background-color:var(--color-bg-chrome)] [border-width:1.5px] border-dashed [border-color:#10B981]">
                  <div className="flex items-center gap-[10px]">
                    <div className="flex items-center justify-center rounded-sm shrink-0 bg-[#10B98129] size-8">
                      <svg width="16" height="16" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '16px', height: '16px', flexShrink: 0 }}>
                        <path d="M4 2H10L13 5V14H4V2ZM6 8.5H11M6 11H9.5" fill="none" stroke="#6EE7B7" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </div>
                    <div className="flex flex-col gap-[2px]">
                      <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                        Dhan_FnO_Contract_Feb2026.csv
                      </span>
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                        184 KB · Parsed locally · Ready to compare
                      </span>
                    </div>
                  </div>
                  <StatusBadge variant="ok" label="READY" compact={true} />
                </div>
                <div key="aI18" className="flex gap-2">
                  <div className="grow basis-[0%] flex flex-col py-2 px-[10px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      FILLS FOUND
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      142
                    </span>
                  </div>
                  <div className="grow basis-[0%] flex flex-col py-2 px-[10px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      BROKERAGE
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      ₹4,120
                    </span>
                  </div>
                  <div className="grow basis-[0%] flex flex-col py-2 px-[10px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      STT
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                      ₹7,840
                    </span>
                  </div>
                  <div className="grow basis-[0%] flex flex-col py-2 px-[10px] rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                      DUPLICATES
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-profit-text">
                      0
                    </span>
                  </div>
                </div>
                <span key="aI1L" className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  Files matching existing fills are skipped automatically. Differences above ₹1 appear on the alerts screen.
                </span>
              </ModalShell>
            </div>
          </div>
          <div className="flex items-start justify-between w-full gap-5">
            <div className="flex flex-col w-[580px] shrink-0 gap-2">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-[#C8D0DC]">
                3 · ADD DEDUCTIBLE EXPENSE DRAWER
              </span>
              <ModalShell variant="drawer" title="Add Deductible Expense" subtitle={'Counts against F&O & MCX business profit for FY 2025-26'} badgeText="EXPENSE" width={580} footer={<div className="flex items-center justify-end w-full gap-2">
                  <div className="py-2 px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-text-secondary text-sm/tight">
                      Save Draft
                    </span>
                  </div>
                  <div className="py-2 px-[14px] rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                    <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                      Add Expense
                    </span>
                  </div>
                </div>}>
                <div key="aIQD" className="flex flex-col gap-[6px]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    CATEGORY
                  </span>
                  <div className="flex flex-wrap gap-[6px]">
                    <div className="py-[6px] px-[10px] rounded-sm bg-[#1D4ED833] border border-solid [border-color:#3B82F6]">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                        Data Feed / Software
                      </span>
                    </div>
                    <div className="py-[6px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        CA / Audit Fee
                      </span>
                    </div>
                    <div className="py-[6px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Internet &amp; Power
                      </span>
                    </div>
                    <div className="py-[6px] px-[10px] rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Hardware Depreciation
                      </span>
                    </div>
                  </div>
                </div>
                <div key="aIQO" className="flex gap-[10px]">
                  <div className="grow basis-[0%] flex flex-col gap-1">
                    <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                      AMOUNT (INR)
                    </span>
                    <div className="py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                      <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-base/tight">
                        ₹12,000.00
                      </span>
                    </div>
                  </div>
                  <div className="grow basis-[0%] flex flex-col gap-1">
                    <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                      INVOICE DATE
                    </span>
                    <div className="py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid [border-color:#323846]">
                      <span className="font-['JetBrains_Mono',system-ui] inline-block text-[#C8D0DC] text-base/tight">
                        12 Mar 2026
                      </span>
                    </div>
                  </div>
                </div>
                <div key="aIQX" className="flex flex-col gap-1">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                    VENDOR &amp; RECEIPT
                  </span>
                  <div className="flex items-center justify-between py-[9px] px-3 rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                    <span className="font-['Inter',system-ui] inline-block text-text-primary text-sm/tight">
                      NSE Market Data Feed · INV-4410
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                      invoice_mar26.pdf ✓
                    </span>
                  </div>
                </div>
                <div key="aIR2" className="flex items-center justify-between py-[10px] px-3 rounded-sm bg-[#10B9811A] border border-solid border-[#10B98159]">
                  <span className="font-['Inter',system-ui] inline-block text-[#C8D0DC] text-sm/tight">
                    Estimated tax saving (20% slab)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    -₹2,400
                  </span>
                </div>
              </ModalShell>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-2">
              <span className="font-['Inter',system-ui] text-xs font-bold tracking-wide inline-block leading-[14px] text-[#C8D0DC]">
                4 · HIDDEN CARRY-FORWARD LOSS LEDGER &amp; 8-FILE PREVIEW
              </span>
              <div className="flex flex-col p-4 rounded-md gap-3 bg-bg-surface border border-solid [border-color:#323846]">
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                    Carry-Forward Loss Ledger
                  </span>
                  <StatusBadge variant="paper" label="₹61,000 ACTIVE" compact={true} />
                </div>
                <div className="flex flex-col gap-[6px]">
                  <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                    <div className="flex flex-col gap-px">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        FY 2022-23 · Speculative Loss
                      </span>
                      <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-warn-text">
                        Expires FY 2026-27 (4-year limit)
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-warn-text text-sm/tight">
                      ₹18,400
                    </span>
                  </div>
                  <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                    <div className="flex flex-col gap-px">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        FY 2023-24 · Short-Term Capital Loss
                      </span>
                      <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                        Expires FY 2031-32 (8-year limit)
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-info-text text-sm/tight">
                      ₹42,600
                    </span>
                  </div>
                  <div className="flex items-center justify-between py-2 px-[10px] rounded-sm [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                    <div className="flex flex-col gap-px">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                        FY 2024-25 · F&amp;O Business Loss
                      </span>
                      <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                        Filed on time · No loss carried forward
                      </span>
                    </div>
                    <span className="font-['JetBrains_Mono',system-ui] inline-block text-text-muted text-sm/tight">
                      ₹0
                    </span>
                  </div>
                </div>
                <div className="h-px shrink-0 bg-border-subtle" />
                <div className="flex items-center justify-between">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-[#C8D0DC] text-sm/tight">
                    8-File CA Pack Quick Preview
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    4.8 MB · Verified
                  </span>
                </div>
                <div className="flex flex-wrap gap-[6px]">
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      1. ITR3_Summary.pdf
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      2. FIFO_Schedule.xlsx
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      3. Turnover_44AB.xlsx
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      4. Intraday.csv
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      5. Expenses_GST.xlsx
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      6. Broker_Match.pdf
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      7. AIS_Challan.pdf
                    </span>
                  </div>
                  <div className="py-1 px-2 rounded-xs bg-bg-elevated border border-solid border-border-subtle">
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-[#C8D0DC]">
                      8. Loss_Ledger.csv
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col w-full p-[18px] rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  5 · Progress Fill Animation Spec (Advance Tax &amp; Audit Bars)
                </span>
                <StatusBadge variant="neutral" label="520MS EASE-OUT" compact={true} dot={false} />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                cubic-bezier(0.22, 1, 0.36, 1)
              </span>
            </div>
            <svg width="100%" height="142" viewBox="0 0 1160 142" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '100%', height: '142px', flexShrink: 0 }}>
              <text x="0" y="20" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"0ms · Initial"}</text>
              <rect x="150" y="9" width="420" height="14" rx="7" fill="#1F242E" />
              <rect x="150" y="9" width="8" height="14" rx="4" fill="#3B82F6" />
              <text x="590" y="20" fontFamily="JetBrains Mono" fontSize="11" fill="#6E7788">{"0%"}</text>
              <text x="0" y="50" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"180ms · Fast lift"}</text>
              <rect x="150" y="39" width="420" height="14" rx="7" fill="#1F242E" />
              <rect x="150" y="39" width="176" height="14" rx="7" fill="#3B82F6" />
              <text x="590" y="50" fontFamily="JetBrains Mono" fontSize="11" fill="#93C5FD">{"42%"}</text>
              <text x="0" y="80" fontFamily="JetBrains Mono" fontSize="11" fontWeight="600" fill="#A0A8B8">{"380ms · Ease settle"}</text>
              <rect x="150" y="69" width="420" height="14" rx="7" fill="#1F242E" />
              <rect x="150" y="69" width="328" height="14" rx="7" fill="#2563EB" />
              <text x="590" y="80" fontFamily="JetBrains Mono" fontSize="11" fill="#93C5FD">{"78%"}</text>
              <text x="0" y="110" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#F3F5F8">{"520ms · Complete"}</text>
              <rect x="150" y="99" width="420" height="14" rx="7" fill="#1F242E" />
              <rect x="150" y="99" width="343" height="14" rx="7" fill="#10B981" />
              <line x1="493" y1="95" x2="493" y2="117" stroke="#6EE7B7" strokeWidth="2" strokeLinecap="round" />
              <text x="590" y="110" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#6EE7B7">{"81.7% + settle tick"}</text>
              <text x="0" y="136" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Reduced motion fallback: instant snap to final width (0ms transition) when OS Reduce Motion is enabled."}</text>
              <rect x="760" y="8" width="380" height="114" rx="8" fill="#0E1014" stroke="#232730" />
              <text x="778" y="28" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#A0A8B8">{"EASING CURVE (0.22, 1, 0.36, 1)"}</text>
              <line x1="785" y1="106" x2="1110" y2="106" stroke="#323846" />
              <line x1="785" y1="42" x2="785" y2="106" stroke="#323846" />
              <path d="M 785 106 C 856 42, 902 42, 1110 42" fill="none" stroke="#3B82F6" strokeWidth="2.5" />
              <circle cx="785" cy="106" r="4" fill="#3B82F6" />
              <circle cx="1110" cy="42" r="4" fill="#10B981" />
              <text x="785" y="118" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"0ms"}</text>
              <text x="1084" y="118" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"520ms"}</text>
            </svg>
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
          Lock actions require 6-Digit Phone Code (Authenticator App) · Offline 30s code
        </span>
      </div>
    </div>
  );
}
