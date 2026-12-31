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
        <SidebarNav activeRoute="screener" collapsed={false} actionBadge={2} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between w-full gap-4">
            <div className="flex flex-col min-w-[0px] gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
                  Symbol Picker
                </span>
                <StatusBadge variant="ok" label="ACTIVE LIST LOCKED" compact={true} />
                <StatusBadge variant="info" label="UPDATED 4s AGO" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] text-base leading-[19px] inline-block text-text-secondary">
                The 12 highest-quality markets TrueFill watches every day, split strictly across your 3 broker segments. Changes only happen at the Saturday 09:00 IST review.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                  <path d="M2 4H14M4 8H12M6 12H10" fill="none" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block text-[#E2E8F0] text-sm/tight">
                  Edit Weights
                </span>
              </div>
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-paper border border-solid [border-color:#3B82F6]">
                <svg width="14" height="14" viewBox="0 0 16 16" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '14px', height: '14px', flexShrink: 0 }}>
                  <path d="M13 8A5 5 0 1 1 11.2 4.1M13 2.5V5.5H10" fill="none" stroke="#FFFFFF" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Preview Sat Review
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="TOP ACTIVE PICKS" value="12 / 12" delta="LOCKED" subtext={'4 Dhan F&O · 5 Zerodha Stocks · 3 Fyers Comm.'} tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="WATCHLIST BACKUPS" value="30" delta="READY" subtext=">180d history auto-aged to compact summary" tone="paper" />
            <KpiMetricTile label="STORAGE BUDGET" value="~15 GB/yr" delta="ON TRACK" subtext="~11.8 GB prices + ~2.0 GB summ." tone="neutral" />
            <KpiMetricTile label="NEXT REVIEW" value="Sat 09:00" delta="IN 2d 18h" subtext="IST weekly check · zero mid-week surprises" tone="warn" />
          </div>
          <div className="flex w-full gap-3">
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-[#3B82F661]">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981] size-2" />
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Dhan · F&amp;O
                  </span>
                </div>
                <StatusBadge variant="ok" label="CAN FUND? YES" compact={true} />
              </div>
              <div className="flex items-baseline justify-between">
                <span className="font-['JetBrains_Mono',system-ui] text-[22px] font-bold [font-variant-numeric:tabular-nums] inline-block leading-7 text-info-text">
                  4 Top Picks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                  Top-20 Queue
                </span>
              </div>
              <div className="flex flex-col py-2 px-[10px] rounded-sm gap-1 bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Active trade right now
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    NIFTY 50
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Available cash
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    ₹4,82,000
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Daily data · Updated
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    24.8 MB/d · 4s ago
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-muted text-xs/tight">
                Index &amp; stock options/futures ONLY route through Dhan (MIS intraday). Up to 20 ranked conviction ideas allocated by live funds.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-[#10B98157]">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981] size-2" />
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Zerodha · Stocks
                  </span>
                </div>
                <StatusBadge variant="ok" label="CAN FUND? YES" compact={true} />
              </div>
              <div className="flex items-baseline justify-between">
                <span className="font-['JetBrains_Mono',system-ui] text-[22px] font-bold [font-variant-numeric:tabular-nums] inline-block leading-7 text-profit-text">
                  5 Top Picks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                  Top-20 Queue
                </span>
              </div>
              <div className="flex flex-col py-2 px-[10px] rounded-sm gap-1 bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Active trade right now
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    RELIANCE
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Available cash
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    ₹6,15,400
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Daily data · Updated
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    18.2 MB/d · 4s ago
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-muted text-xs/tight">
                NSE cash stocks ONLY route through Zerodha. Keeps tax records clean and broker risk isolated.
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-[#F59E0B57]">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <div className="rounded-[calc(infinity*1px)] shrink-0 [background-color:#10B981] size-2" />
                  <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                    Fyers · Commodities
                  </span>
                </div>
                <StatusBadge variant="ok" label="CAN FUND? YES" compact={true} />
              </div>
              <div className="flex items-baseline justify-between">
                <span className="font-['JetBrains_Mono',system-ui] text-[22px] font-bold [font-variant-numeric:tabular-nums] inline-block leading-7 text-warn-text">
                  3 Top Picks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                  Top-20 Queue
                </span>
              </div>
              <div className="flex flex-col py-2 px-[10px] rounded-sm gap-1 bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Active trade right now
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    GOLDM
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Available cash
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    ₹3,40,000
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Daily data · Updated
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    12.4 MB/d · 4s ago
                  </span>
                </div>
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-muted text-xs/tight">
                MCX metals &amp; energy ONLY route through Fyers. Evening session tracked through 23:30 IST.
              </span>
            </div>
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col w-[420px] shrink-0 py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Market Selection Funnel
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  How TrueFill narrows India's markets down to 12 daily picks
                </span>
              </div>
              <svg width="380" height="218" viewBox="0 0 380 218" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '380px', height: '218px', flexShrink: '0' }}>
                <line x1="0" y1="54" x2="380" y2="54" stroke="#1C2029" />
                <line x1="0" y1="116" x2="380" y2="116" stroke="#1C2029" />
                <line x1="0" y1="178" x2="380" y2="178" stroke="#1C2029" />
                <path d="M12 14H368L318 68H62L12 14Z" fill="#182235" stroke="#3B82F6" strokeWidth="1.2" />
                <text x="190" y="38" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="16" fontWeight="700" fill="#F3F5F8">{"2,400+ Market"}</text>
                <text x="190" y="55" textAnchor="middle" fontFamily="Inter" fontSize="11" fill="#93C5FD">{"PCA / T2T / ASM / Agri Permanently Excluded"}</text>
                <path d="M68 78H312L264 132H116L68 78Z" fill="#132A24" stroke="#10B981" strokeWidth="1.2" />
                <text x="190" y="102" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="16" fontWeight="700" fill="#F3F5F8">{"<= 52 Active"}</text>
                <text x="190" y="119" textAnchor="middle" fontFamily="Inter" fontSize="11" fill="#6EE7B7">{"20 EQ · 4 Idx + 16 Stk F&O · 12 MCX"}</text>
                <path d="M122 142H258L232 198H148L122 142Z" fill="#2A1F12" stroke="#F59E0B" strokeWidth="1.4" />
                <text x="190" y="167" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="15" fontWeight="700" fill="#F3F5F8">{"Top-20 / Broker"}</text>
                <text x="190" y="184" textAnchor="middle" fontFamily="Inter" fontSize="10.5" fill="#FCD34D">{"Ranked MIS Ideas · Decreasing Conviction"}</text>
              </svg>
              <div className="flex justify-between py-2 px-[10px] rounded-sm bg-bg-elevated">
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Remaining 30 backups
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                  &gt;180d auto-compact
                </span>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between gap-3">
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                    Quality Score Breakdown (All 12 Active Picks)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Higher bars = cleaner fills, healthier swings, and lower hidden spread cost
                  </span>
                </div>
                <div className="flex items-center shrink-0 gap-3">
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 [background-color:#3B82F6] size-2" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Liquidity
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 [background-color:#10B981] size-2" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Volatility
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 [background-color:#F59E0B] size-2" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Tight Spreads
                    </span>
                  </div>
                  <div className="flex items-center gap-1">
                    <div className="rounded-xs shrink-0 bg-[#A78BFA] size-2" />
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Clean Trend
                    </span>
                  </div>
                </div>
              </div>
              <svg width="700" height="232" viewBox="0 0 700 232" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '700px', height: '232px', flexShrink: 0 }}>
                <line x1="36" y1="20" x2="690" y2="20" stroke="#1C2029" />
                <line x1="36" y1="60" x2="690" y2="60" stroke="#1C2029" />
                <line x1="36" y1="100" x2="690" y2="100" stroke="#1C2029" />
                <line x1="36" y1="140" x2="690" y2="140" stroke="#1C2029" />
                <line x1="36" y1="180" x2="690" y2="180" stroke="#323846" />
                <text x="28" y="24" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"100"}</text>
                <text x="28" y="64" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"75"}</text>
                <text x="28" y="104" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"50"}</text>
                <text x="28" y="144" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"25"}</text>
                <text x="28" y="184" textAnchor="end" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"0"}</text>
                <rect x="48" y="126" width="32" height="54" fill="#3B82F6" />
                <rect x="48" y="88" width="32" height="38" fill="#10B981" />
                <rect x="48" y="58" width="32" height="30" fill="#F59E0B" />
                <rect x="48" y="30" width="32" height="28" fill="#A78BFA" />
                <rect x="102" y="128" width="32" height="52" fill="#3B82F6" />
                <rect x="102" y="90" width="32" height="38" fill="#10B981" />
                <rect x="102" y="61" width="32" height="29" fill="#F59E0B" />
                <rect x="102" y="35" width="32" height="26" fill="#A78BFA" />
                <rect x="156" y="129" width="32" height="51" fill="#3B82F6" />
                <rect x="156" y="92" width="32" height="37" fill="#10B981" />
                <rect x="156" y="64" width="32" height="28" fill="#F59E0B" />
                <rect x="156" y="38" width="32" height="26" fill="#A78BFA" />
                <rect x="210" y="131" width="32" height="49" fill="#3B82F6" />
                <rect x="210" y="95" width="32" height="36" fill="#10B981" />
                <rect x="210" y="68" width="32" height="27" fill="#F59E0B" />
                <rect x="210" y="42" width="32" height="26" fill="#A78BFA" />
                <rect x="264" y="132" width="32" height="48" fill="#3B82F6" />
                <rect x="264" y="97" width="32" height="35" fill="#10B981" />
                <rect x="264" y="70" width="32" height="27" fill="#F59E0B" />
                <rect x="264" y="45" width="32" height="25" fill="#A78BFA" />
                <rect x="318" y="134" width="32" height="46" fill="#3B82F6" />
                <rect x="318" y="99" width="32" height="35" fill="#10B981" />
                <rect x="318" y="73" width="32" height="26" fill="#F59E0B" />
                <rect x="318" y="48" width="32" height="25" fill="#A78BFA" />
                <rect x="372" y="135" width="32" height="45" fill="#3B82F6" />
                <rect x="372" y="101" width="32" height="34" fill="#10B981" />
                <rect x="372" y="76" width="32" height="25" fill="#F59E0B" />
                <rect x="372" y="51" width="32" height="25" fill="#A78BFA" />
                <rect x="426" y="136" width="32" height="44" fill="#3B82F6" />
                <rect x="426" y="103" width="32" height="33" fill="#10B981" />
                <rect x="426" y="78" width="32" height="25" fill="#F59E0B" />
                <rect x="426" y="54" width="32" height="24" fill="#A78BFA" />
                <rect x="480" y="138" width="32" height="42" fill="#3B82F6" />
                <rect x="480" y="105" width="32" height="33" fill="#10B981" />
                <rect x="480" y="80" width="32" height="25" fill="#F59E0B" />
                <rect x="480" y="57" width="32" height="23" fill="#A78BFA" />
                <rect x="534" y="139" width="32" height="41" fill="#3B82F6" />
                <rect x="534" y="107" width="32" height="32" fill="#10B981" />
                <rect x="534" y="83" width="32" height="24" fill="#F59E0B" />
                <rect x="534" y="59" width="32" height="24" fill="#A78BFA" />
                <rect x="588" y="140" width="32" height="40" fill="#3B82F6" />
                <rect x="588" y="109" width="32" height="31" fill="#10B981" />
                <rect x="588" y="85" width="32" height="24" fill="#F59E0B" />
                <rect x="588" y="61" width="32" height="24" fill="#A78BFA" />
                <rect x="642" y="141" width="32" height="39" fill="#3B82F6" />
                <rect x="642" y="111" width="32" height="30" fill="#10B981" />
                <rect x="642" y="87" width="32" height="24" fill="#F59E0B" />
                <rect x="642" y="62" width="32" height="25" fill="#A78BFA" />
                <text x="64" y="24" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"94"}</text>
                <text x="118" y="29" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"91"}</text>
                <text x="172" y="32" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"89"}</text>
                <text x="226" y="36" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"86"}</text>
                <text x="280" y="39" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"84"}</text>
                <text x="334" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"82"}</text>
                <text x="388" y="45" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"81"}</text>
                <text x="442" y="48" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"79"}</text>
                <text x="496" y="51" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"77"}</text>
                <text x="550" y="53" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"76"}</text>
                <text x="604" y="55" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"75"}</text>
                <text x="658" y="56" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="9.5" fontWeight="700" fill="#F3F5F8">{"74"}</text>
                <text x="64" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"NIFTY"}</text>
                <text x="118" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"BANKN"}</text>
                <text x="172" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"RELI"}</text>
                <text x="226" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"HDFC"}</text>
                <text x="280" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"GOLDM"}</text>
                <text x="334" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"ICICI"}</text>
                <text x="388" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"FINNF"}</text>
                <text x="442" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"SILVM"}</text>
                <text x="496" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"INFY"}</text>
                <text x="550" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"MIDCP"}</text>
                <text x="604" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"CRUDE"}</text>
                <text x="658" y="198" textAnchor="middle" fontFamily="Inter" fontSize="9.5" fill="#A0A8B8">{"TCS"}</text>
                <text x="36" y="220" fontFamily="Inter" fontSize="10" fill="#6E7788">{"Weighting: Liquidity 35% · Volatility 25% · Tight Spreads 20% · Clean Trend 20%"}</text>
              </svg>
            </div>
          </div>
          <div className="flex flex-col w-full py-[18px] px-5 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
                  All 12 Active Picks — Ranked by Quality
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Click any row to inspect daily storage cost, spreads, lot margin &amp; plain-English explanation. Row #1 expanded below.
                </span>
              </div>
              <div className="flex gap-[6px]">
                <StatusBadge variant="info" label={'4 DHAN F&O'} compact={true} />
                <StatusBadge variant="ok" label="5 ZERODHA STOCKS" compact={true} />
                <StatusBadge variant="warn" label="3 FYERS COMM." compact={true} />
              </div>
            </div>
            <div className="flex flex-col rounded-md overflow-clip min-h-[0px] border border-solid border-border-subtle">
              <div className="flex items-center py-[10px] px-[14px] gap-2 bg-bg-elevated border-b border-b-solid border-b-border-subtle">
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[34px] inline-block shrink-0 leading-3 text-text-muted">
                  #
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[170px] inline-block shrink-0 leading-3 text-text-muted">
                  SYMBOL
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[160px] inline-block shrink-0 leading-3 text-text-muted">
                  BROKER · SEGMENT
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-rail inline-block shrink-0 leading-3 text-text-muted">
                  SCORE
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[95px] inline-block shrink-0 leading-3 text-text-muted">
                  LIQUIDITY
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[82px] inline-block shrink-0 leading-3 text-text-muted">
                  SPREAD
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[78px] inline-block shrink-0 leading-3 text-text-muted">
                  WIN RATE
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[86px] inline-block shrink-0 leading-3 text-text-muted">
                  DATA / DAY
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  SLOT STATUS
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[80px] inline-block shrink-0 leading-3 text-text-muted">
                  ACTION
                </span>
              </div>
              <div className="flex flex-col bg-[#1D4ED814] border-b border-b-solid [border-bottom-color:#3B82F6]">
                <div className="flex items-center py-[11px] px-[14px] gap-2">
                  <span className="font-['JetBrains_Mono',system-ui] font-bold w-[34px] inline-block shrink-0 text-info-text text-sm/tight">
                    01
                  </span>
                  <div className="flex flex-col w-[170px] shrink-0">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-base/tight">
                      NIFTY 50
                    </span>
                    <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Index Options · Lot 75
                    </span>
                  </div>
                  <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-info-text text-sm/tight">
                    Dhan · F&amp;O
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-profit-text text-base/tight">
                    94
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                    ₹42,800 Cr
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-profit-text text-sm/tight">
                    0.9 bps
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-profit-text text-sm/tight">
                    64.2%
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                    6.8 MB
                  </span>
                  <div className="grow basis-[0%]">
                    <StatusBadge variant="pinned" label="TOP-20 MIS QUEUE" compact={true} />
                  </div>
                  <span className="font-['Inter',system-ui] text-xs font-semibold w-[80px] inline-block shrink-0 leading-[14px] text-info-text">
                    Collapse ▴
                  </span>
                </div>
                <div className="flex flex-col pt-3 pb-[14px] gap-[10px] px-[18px] [background-color:var(--color-bg-chrome)] border-t border-t-solid border-t-border-subtle">
                  <div className="flex gap-3">
                    <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[3px] bg-bg-surface border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-text-muted">
                        DAILY STORAGE COST
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                        6.8 MB / day
                      </span>
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        ~1.7 GB/yr compressed · 250 trading days
                      </span>
                    </div>
                    <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[3px] bg-bg-surface border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-text-muted">
                        SPREAD VS MARKET AVG
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-profit-text">
                        0.9 bps (68% tighter)
                      </span>
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                        Saves ~₹210 slippage per round-trip lot
                      </span>
                    </div>
                    <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[3px] bg-bg-surface border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-text-muted">
                        LOT MARGIN NEEDED
                      </span>
                      <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-info-text">
                        ₹1,14,500 / lot
                      </span>
                      <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                        Can Fund? YES (Dhan free ₹4,82,000)
                      </span>
                    </div>
                    <div className="flex flex-col w-sidebar py-[10px] px-3 rounded-sm gap-1 shrink-0 bg-bg-surface border border-solid border-border-subtle">
                      <span className="font-['Inter',system-ui] text-[10px] font-bold inline-block leading-3 text-text-muted">
                        12-MONTH WIN HISTORY
                      </span>
                      <svg width="194" height="24" viewBox="0 0 194 24" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '194px', height: '24px', flexShrink: 0 }}>
                        <rect x="0" y="10" width="12" height="14" rx="2" fill="#10B981" />
                        <rect x="16" y="6" width="12" height="18" rx="2" fill="#10B981" />
                        <rect x="32" y="14" width="12" height="10" rx="2" fill="#F43F5E" />
                        <rect x="48" y="8" width="12" height="16" rx="2" fill="#10B981" />
                        <rect x="64" y="4" width="12" height="20" rx="2" fill="#10B981" />
                        <rect x="80" y="11" width="12" height="13" rx="2" fill="#10B981" />
                        <rect x="96" y="16" width="12" height="8" rx="2" fill="#F43F5E" />
                        <rect x="112" y="7" width="12" height="17" rx="2" fill="#10B981" />
                        <rect x="128" y="9" width="12" height="15" rx="2" fill="#10B981" />
                        <rect x="144" y="13" width="12" height="11" rx="2" fill="#F59E0B" />
                        <rect x="160" y="5" width="12" height="19" rx="2" fill="#10B981" />
                        <rect x="176" y="8" width="12" height="16" rx="2" fill="#10B981" />
                      </svg>
                      <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                        9 green · 1 flat · 2 red months
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center justify-between py-2 px-3 rounded-sm bg-[#3B82F61A]">
                    <span className="font-['Inter',system-ui] inline-block text-[#DBEAFE] text-sm/tight">
                      <span className="text-info-text font-bold">What this means:</span> NIFTY 50 is India's easiest option market to enter and exit cleanly. Huge volume keeps trading costs tiny even during fast news moves.
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-info-text">
                      Verified: 14:22:04 IST
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  02
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    BANKNIFTY
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Bank Index Options · Lot 30
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-info-text text-sm/tight">
                  Dhan · F&amp;O
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-profit-text text-sm/tight">
                  91
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹29,400 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-profit-text text-sm/tight">
                  1.4 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-profit-text text-sm/tight">
                  61.5%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  6.4 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  03
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    RELIANCE
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Energy &amp; Telecom · Cash
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-profit-text text-sm/tight">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-profit-text text-sm/tight">
                  89
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹2,180 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-profit-text text-sm/tight">
                  1.6 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-profit-text text-sm/tight">
                  60.8%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  4.1 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="pinned" label="TOP-20 MIS QUEUE" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  04
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    HDFCBANK
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Private Banking · Cash
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-profit-text text-sm/tight">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-profit-text text-sm/tight">
                  86
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹1,940 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-profit-text text-sm/tight">
                  1.8 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  59.4%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  3.8 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  05
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    GOLDM
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Gold Mini Futures · MCX
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-warn-text text-sm/tight">
                  Fyers · Commodities
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-profit-text text-sm/tight">
                  84
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹4,620 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-profit-text text-sm/tight">
                  2.2 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  58.9%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  4.5 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="pinned" label="TOP-20 MIS QUEUE" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  06
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    ICICIBANK
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Private Banking · Cash
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-profit-text text-sm/tight">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  82
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹1,510 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  2.3 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  57.6%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  3.6 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  07
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    FINNIFTY
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Financial Index Options
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-info-text text-sm/tight">
                  Dhan · F&amp;O
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  81
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹11,200 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  2.4 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  56.8%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  6.0 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  08
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    SILVERM
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Silver Mini Futures · MCX
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-warn-text text-sm/tight">
                  Fyers · Commodities
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  79
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹3,190 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  2.9 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  56.1%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  4.1 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  09
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    INFY
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    IT Services · Cash
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-profit-text text-sm/tight">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  77
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹1,120 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  2.8 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  55.4%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  3.6 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  10
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    MIDCPNIFTY
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Midcap Index Options
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-info-text text-sm/tight">
                  Dhan · F&amp;O
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  76
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹7,840 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  3.1 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  54.9%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  5.6 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  11
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    CRUDEOIL
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Crude Oil Futures · MCX
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-warn-text text-sm/tight">
                  Fyers · Commodities
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-warn-text text-sm/tight">
                  75
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹5,410 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-warn-text text-sm/tight">
                  3.4 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  54.2%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  3.8 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="READY · STANDBY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 bg-[#F59E0B0F]">
                <span className="font-['JetBrains_Mono',system-ui] w-[34px] inline-block shrink-0 text-warn-text text-sm/tight">
                  12
                </span>
                <div className="flex flex-col w-[170px] shrink-0">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    TCS
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-warn-text">
                    IT Services · Swap Queued
                  </span>
                </div>
                <span className="font-['Inter',system-ui] w-[160px] inline-block shrink-0 text-profit-text text-sm/tight">
                  Zerodha · Stocks
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-bold w-rail inline-block shrink-0 text-warn-text text-sm/tight">
                  74
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[95px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  ₹980 Cr
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[82px] inline-block shrink-0 text-warn-text text-sm/tight">
                  4.8 bps
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[78px] inline-block shrink-0 text-warn-text text-sm/tight">
                  51.3%
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[86px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  3.1 MB
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="pending_demotion" label="OUT → TATAMOTORS" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-warn-text">
                  Review ▸
                </span>
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[74%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                12 active picks · Sticky columns
              </span>
            </div>
          </div>
          <div className="flex flex-col py-4 px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Watchlist Backups (30 Symbols)
                </span>
                <StatusBadge variant="info" label=">180d AUTO-COMPACT" compact={true} />
              </div>
              <div className="flex items-center gap-2">
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  12 Zerodha · 10 Dhan · 8 Fyers
                </span>
                <div className="py-[5px] px-[10px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                    Open Full Drawer (30) ▸
                  </span>
                </div>
              </div>
            </div>
            <div className="flex gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-[#10B98114] border border-solid border-[#10B98159]">
                <span className="font-['Inter',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                  TATAMOTORS
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-[#E2E8F0]">
                  Score 86 · IN Sat
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  BHARTIARTL
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Score 73 · 142d
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  BANKEX
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Score 73 · 118d
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  NATURALGAS
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Score 72 · 95d
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                  SENSEX FUT
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Score 72 · 131d
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[2px] bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-bold inline-block text-text-secondary text-sm/tight">
                  +25 More
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                  &gt;180d compact
                </span>
              </div>
            </div>
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
              What this means: Outer strikes (&gt;90 days) and backup symbols (&gt;180 days) shrink automatically so live disk stays ~15 GB/yr (~29 GB 5-yr).
            </span>
            <div className="flex items-center w-full pt-[6px] gap-[10px] px-[2px]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[62%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                Swipe / scroll horizontal backup strip
              </span>
            </div>
          </div>
          <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill Operator Center · Symbol Picker · 3 Segment-Locked Brokers (Zerodha · Stocks, Dhan · F&amp;O, Fyers · Commodities)
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              Updated 14:22:04 IST · Single-Host Local Storage
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
