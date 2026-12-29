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

function TooltipPopover({
  title = 'NIFTY 24500 CE · Dhan',
  accent = 'profit',
  arrow = 'bottom',
  metricLabel = 'Net Profit',
  metricValue = '+₹22,520',
  secondaryLabel = 'Slippage',
  secondaryValue = '1.4 bps',
  description = 'Entry caught the pullback cleanly with tight ₹1.00 spread.',
  timestamp = '14 Nov · 10:14:22 IST',
  width = 236, style,
}: {
  title?: string;
  accent?: 'info' | 'profit' | 'warn' | 'loss' | 'neutral';
  arrow?: 'top' | 'bottom' | 'left' | 'right';
  metricLabel?: string;
  metricValue?: string;
  secondaryLabel?: string;
  secondaryValue?: string;
  description?: string;
  timestamp?: string;
  width?: number;
} & { style?: React.CSSProperties }) {
  const accentMap: Record<string, string> = {
    info: 'var(--color-paper-bright)',
    profit: 'var(--color-profit)',
    warn: 'var(--color-warn)',
    loss: 'var(--color-loss)',
    neutral: 'var(--color-border-strong)',
  };
  const col = accentMap[accent] ?? accentMap.info;
  const box = (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width,
        borderRadius: 8,
        backgroundColor: 'var(--color-bg-elevated)',
        border: '1px solid var(--color-border-strong)',
        borderTop: `2px solid ${col}`,
        padding: '10px 12px',
        gap: 6,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6 }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 700, color: 'var(--color-text-primary)', lineHeight: '14px' }}>
          {title}
        </span>
      </div>
      {(metricLabel || metricValue) && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)' }}>{metricLabel}</span>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 700, color: accent === 'neutral' ? 'var(--color-text-primary)' : col }}>{metricValue}</span>
        </div>
      )}
      {(secondaryLabel || secondaryValue) && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)' }}>{secondaryLabel}</span>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-body)' }}>{secondaryValue}</span>
        </div>
      )}
      {description && (
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-secondary)', lineHeight: '15px' }}>
          {description}
        </span>
      )}
      {timestamp && (
        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', paddingTop: 4, borderTop: '1px solid var(--color-border-row)' }}>
          {timestamp}
        </span>
      )}
    </div>
  );

  if (arrow === 'left') {
    return (
      <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, ...style }}>
        <svg width="7" height="12" viewBox="0 0 7 12" fill="none"><path d="M7 0L0 6L7 12Z" fill="#323846" /></svg>
        {box}
      </div>
    );
  }
  if (arrow === 'right') {
    return (
      <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, ...style }}>
        {box}
        <svg width="7" height="12" viewBox="0 0 7 12" fill="none"><path d="M0 0L7 6L0 12Z" fill="#323846" /></svg>
      </div>
    );
  }
  if (arrow === 'top') {
    return (
      <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, ...style }}>
        <svg width="12" height="7" viewBox="0 0 12 7" fill="none"><path d="M0 7L6 0L12 7Z" fill={col} /></svg>
        {box}
      </div>
    );
  }
  return (
    <div layer-name="Tooltip popover" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, ...style }}>
      {box}
      <svg width="12" height="7" viewBox="0 0 12 7" fill="none"><path d="M0 0L6 7L12 0Z" fill="#323846" /></svg>
    </div>
  );
}

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={2} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="data-analytics" actionBadge={3} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-5 pt-6 pb-9 px-7 bg-bg-canvas">
          <div className="flex items-center justify-between gap-3">
            <div className="flex flex-col gap-1">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  Data Analytics &amp; Pipeline Readiness
                </span>
                <StatusBadge variant="ok" label="4/4 STAGES READY" compact={true} />
                <StatusBadge variant="info" label="ZERO DUPLICATED TICKS" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                Verify what market history is present, spot missing gaps per symbol, and confirm every stage is safe to run across Zerodha, Dhan, and Fyers.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex py-[7px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-text-primary text-sm/tight">
                  Re-Check Readiness
                </span>
              </div>
              <div className="flex py-[7px] px-3 rounded-sm bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-white text-sm/tight">
                  Fill All 3 Gaps
                </span>
              </div>
              <div className="flex py-[7px] px-3 rounded-sm bg-bg-surface border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] font-semibold inline-block whitespace-pre text-text-secondary text-sm/tight">
                  Export Audit CSV
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="OVERALL COVERAGE" value="99.64%" delta="+0.18% wk" subtext="Top-20/broker (<= 52) · 2021–2026 rules · 252 days/yr" tone="profit" importance="primary" infoHint={true} />
            <KpiMetricTile label="OPEN DATA GAPS" value="3 gaps" delta="11 min total" subtext="0 urgent live gaps · 3 minor history blips" tone="warn" importance="primary" infoHint={true} />
            <KpiMetricTile label="PIPELINE READINESS" value="4 / 4 PASS" delta="08:40 IST" subtext="Backtest · Training · Paper · Live all green" tone="profit" />
            <KpiMetricTile label="TOTAL FOOTPRINT" value="~15 GB/yr" delta="< 15 MB meta" subtext="8+ yrs on 256 GB SSD · 0 duplicated ticks" tone="neutral" />
          </div>
          <div className="flex flex-col p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  4-Stage Enablement Gates — Can Each Mode Run Safely Right Now?
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Every engine checks its stage gate automatically before starting. If a check fails, that stage blocks itself to protect your money.
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                Last checked 08:40:02 IST
              </span>
            </div>
            <div className="flex w-full gap-3">
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-elevated border border-solid border-[#10B98157]">
                <div className="flex items-center justify-between gap-[6px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    1 · Strategy Backtesting
                  </span>
                  <StatusBadge variant="ok" label="PASS" compact={true} />
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] [color:#10B981]">
                    99.4%
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    All checks green
                  </span>
                </div>
                <div className="flex h-[5px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-border-subtle">
                  <div className="w-[99.4%] h-full [background-color:#10B981]" />
                </div>
                <div className="flex flex-col gap-[3px]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ Coverage 99.6% (min 95%)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ Real quotes 98.9% (min 85%)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ Option strikes 97.4% · 0 bad files
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-muted">
                  What this means: Safe to run historical discovery &amp; strategy tests.
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-elevated border border-solid border-[#10B98157]">
                <div className="flex items-center justify-between gap-[6px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    2 · AI Model Training
                  </span>
                  <StatusBadge variant="ok" label="PASS" compact={true} />
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] [color:#10B981]">
                    99.1%
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    All checks green
                  </span>
                </div>
                <div className="flex h-[5px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-border-subtle">
                  <div className="w-[99.1%] h-full [background-color:#10B981]" />
                </div>
                <div className="flex flex-col gap-[3px]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ 252–504 trading days loaded
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ 5/5 market moods represented
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ 0 extreme-value clips · 12% skipped
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-muted">
                  What this means: Balanced data ready for model &amp; self-learning runs.
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-elevated border border-solid border-[#10B98157]">
                <div className="flex items-center justify-between gap-[6px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    3 · Paper Practice
                  </span>
                  <StatusBadge variant="ok" label="PASS" compact={true} />
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] [color:#10B981]">
                    100%
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    All checks green
                  </span>
                </div>
                <div className="flex h-[5px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-border-subtle">
                  <div className="[background-color:#10B981] size-full" />
                </div>
                <div className="flex flex-col gap-[3px]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ 3/3 live broker feeds connected
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ Today holiday &amp; ban rules fresh
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ Quote age 0.14s (limit 3.0s)
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-muted">
                  What this means: Real-time quotes &amp; fill realism ready for practice.
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-elevated border border-solid border-[#10B98157]">
                <div className="flex items-center justify-between gap-[6px]">
                  <span className="font-['Inter',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                    4 · Live Real Money
                  </span>
                  <StatusBadge variant="ok" label="PASS" compact={true} />
                </div>
                <div className="flex items-baseline justify-between">
                  <span className="font-['JetBrains_Mono',system-ui] text-lg font-bold inline-block leading-[22px] [color:#10B981]">
                    100%
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-profit-text">
                    All checks green
                  </span>
                </div>
                <div className="flex h-[5px] w-full rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 bg-border-subtle">
                  <div className="[background-color:#10B981] size-full" />
                </div>
                <div className="flex flex-col gap-[3px]">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ All 3 broker cash checks 4s old
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ 11/11 SEBI safety rules verified
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    ✓ 0 urgent gaps · Prev day recon OK
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-muted">
                  What this means: Cleared for live MIS intraday trading (Top-20 conviction queue per broker).
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow-[1.35] basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Per-Symbol Multi-Year Coverage Calendar (2021–2026 Top-20 Intraday Universe)
                </span>
                <div className="flex items-center gap-[10px]">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 [color:#10B981]">
                    ■ 99.5%+ Full
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 [color:#F59E0B]">
                    ■ 95–99.4% Minor Gap
                  </span>
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-loss">
                    ■ Missing
                  </span>
                </div>
              </div>
              <svg width="650" height="218" viewBox="0 0 650 218" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '650px', height: '218px', flexShrink: 0 }}>
                <rect x="0" y="0" width="650" height="218" rx="6" fill="#0E1014" stroke="#1C2029" />
                <g>
                  <text x="10" y="20" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"NIFTY (Dhan)"}</text>
                  <rect x="148" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="166.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="185" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="203.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="222" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="240.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="259" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="277.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="296" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="314.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="333" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="351.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="370" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="388.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="407" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="425.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="444" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="462.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="481" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="499.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="518" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="536.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="555" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="573.5" y="10" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <text x="598" y="20" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="36.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"BANKNIFTY (Dhan)"}</text>
                  <rect x="148" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="166.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="185" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="203.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="222" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="240.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="259" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="277.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="296" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="314.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="333" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="351.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="370" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="388.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="407" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="425.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="444" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="462.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="481" y="26.5" width="14" height="11" rx="2" fill="#F59E0B" style={{ opacity: '0.9' }} />
                  <rect x="499.5" y="26.5" width="14" height="11" rx="2" fill="#F43F5E" style={{ opacity: '0.95' }} />
                  <rect x="518" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="536.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="555" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="573.5" y="26.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <text x="598" y="36.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#FCD34D">{"98.9%"}</text>
                </g>
                <g>
                  <text x="10" y="53" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"FINNIFTY (Dhan)"}</text>
                  <rect x="148" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="166.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="185" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="203.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="222" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="240.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="259" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="277.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="296" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="314.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="333" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="351.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="370" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="388.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="407" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="425.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="444" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="462.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="481" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="499.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="518" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="536.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="555" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="573.5" y="43" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <text x="598" y="53" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="69.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"MIDCPNIFTY (Dhan)"}</text>
                  <rect x="148" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="166.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="185" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="203.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="222" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="240.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="259" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="277.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="296" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="314.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="333" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="351.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="370" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="388.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="407" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="425.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="444" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="462.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="481" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="499.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="518" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="536.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="555" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="573.5" y="59.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <text x="598" y="69.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="86" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"RELIANCE (Zerodha)"}</text>
                  <rect x="148" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="166.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="185" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="203.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="222" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="240.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="259" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="277.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="296" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="314.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="333" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="351.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="370" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="388.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="407" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="425.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="444" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="462.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="481" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="499.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="518" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="536.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="555" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="573.5" y="76" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <text x="598" y="86" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="102.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"HDFCBANK (Zerodha)"}</text>
                  <rect x="148" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="166.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="185" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="203.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="222" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="240.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="259" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="277.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="296" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="314.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="333" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="351.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="370" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="388.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="407" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="425.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="444" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="462.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="481" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="499.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="518" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="536.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="555" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="573.5" y="92.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <text x="598" y="102.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="119" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"ICICIBANK (Zerodha)"}</text>
                  <rect x="148" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="166.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="185" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="203.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="222" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="240.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="259" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="277.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="296" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="314.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="333" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="351.5" y="109" width="14" height="11" rx="2" fill="#F59E0B" style={{ opacity: '0.9' }} />
                  <rect x="370" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="388.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="407" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="425.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="444" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="462.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="481" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="499.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="518" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="536.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="555" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="573.5" y="109" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <text x="598" y="119" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="135.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"INFY (Zerodha)"}</text>
                  <rect x="148" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="166.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="185" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="203.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="222" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="240.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="259" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="277.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="296" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="314.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="333" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="351.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="370" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="388.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="407" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="425.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="444" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="462.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="481" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="499.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="518" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="536.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="555" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="573.5" y="125.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <text x="598" y="135.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="152" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"TCS (Zerodha)"}</text>
                  <rect x="148" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="166.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="185" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="203.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="222" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="240.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="259" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="277.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="296" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="314.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="333" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="351.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="370" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="388.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="407" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="425.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="444" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="462.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="481" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="499.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="518" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="536.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="555" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="573.5" y="142" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <text x="598" y="152" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="168.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"GOLDM (Fyers)"}</text>
                  <rect x="148" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="166.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="185" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="203.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="222" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="240.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="259" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="277.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="296" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="314.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="333" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="351.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="370" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="388.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="407" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="425.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="444" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="462.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="481" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="499.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="518" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="536.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="555" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="573.5" y="158.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <text x="598" y="168.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
                <g>
                  <text x="10" y="185" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"CRUDEOIL (Fyers)"}</text>
                  <rect x="148" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="166.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="185" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="203.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="222" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="240.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="259" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="277.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="296" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="314.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="333" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="351.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="370" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="388.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="407" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="425.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="444" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="462.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="481" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="499.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="518" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="536.5" y="175" width="14" height="11" rx="2" fill="#F59E0B" style={{ opacity: '0.9' }} />
                  <rect x="555" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="573.5" y="175" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <text x="598" y="185" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.4%"}</text>
                </g>
                <g>
                  <text x="10" y="201.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"SILVERM (Fyers)"}</text>
                  <rect x="148" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="166.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="185" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="203.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="222" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="240.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="259" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="277.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="296" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="314.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="333" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="351.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="370" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="388.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="407" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="425.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="444" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="462.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="481" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="499.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <rect x="518" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.91' }} />
                  <rect x="536.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.55' }} />
                  <rect x="555" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.67' }} />
                  <rect x="573.5" y="191.5" width="14" height="11" rx="2" fill="#10B981" style={{ opacity: '0.79' }} />
                  <text x="598" y="201.5" fontFamily="JetBrains Mono" fontSize="9.5" fill="#6EE7B7">{"99.9%"}</text>
                </g>
              </svg>
              <div className="flex justify-end w-full pt-1">
                <TooltipPopover title="14 Nov 2026 · BANKNIFTY" accent="info" arrow="bottom" metricLabel="Price Coverage" metricValue="99.84%" secondaryLabel="Missing Window" secondaryValue="2 min (feed reset)" description="Auto-filled gap verified against exchange close before strategy testing." timestamp="Checked 08:42 IST" width={256} />
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                Data Source Quality Mix (By Broker)
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Live captured &amp; real historical quotes dominate; estimated fills stay under 1.2%.
              </span>
              <svg width="450" height="185" viewBox="0 0 450 185" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '450px', height: '185px', flexShrink: 0 }}>
                <rect x="0" y="0" width="450" height="185" rx="6" fill="#0E1014" stroke="#1C2029" />
                <g>
                  <text x="14" y="26" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#F3F5F8">{"Dhan · F&O (4)"}</text>
                  <text x="436" y="26" fontFamily="JetBrains Mono" fontSize="10" textAnchor="end" fill="#6EE7B7">{"98.9% real"}</text>
                  <rect x="14" y="33" width="310" height="12" rx="2" fill="#10B981" />
                  <rect x="324" y="33" width="95" height="12" fill="#3B82F6" />
                  <rect x="419" y="33" width="10" height="12" fill="#F59E0B" />
                  <rect x="429" y="33" width="5" height="12" rx="2" fill="#F43F5E" />
                </g>
                <g>
                  <text x="14" y="65" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#F3F5F8">{"Zerodha · Stocks (5)"}</text>
                  <text x="436" y="65" fontFamily="JetBrains Mono" fontSize="10" textAnchor="end" fill="#6EE7B7">{"99.5% real"}</text>
                  <rect x="14" y="72" width="332" height="12" rx="2" fill="#10B981" />
                  <rect x="346" y="72" width="80" height="12" fill="#3B82F6" />
                  <rect x="426" y="72" width="5" height="12" fill="#F59E0B" />
                  <rect x="431" y="72" width="3" height="12" rx="2" fill="#F43F5E" />
                </g>
                <g>
                  <text x="14" y="104" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#F3F5F8">{"Fyers · MCX (3)"}</text>
                  <text x="436" y="104" fontFamily="JetBrains Mono" fontSize="10" textAnchor="end" fill="#6EE7B7">{"99.1% real"}</text>
                  <rect x="14" y="111" width="298" height="12" rx="2" fill="#10B981" />
                  <rect x="312" y="111" width="110" height="12" fill="#3B82F6" />
                  <rect x="422" y="111" width="8" height="12" fill="#F59E0B" />
                  <rect x="430" y="111" width="4" height="12" rx="2" fill="#F43F5E" />
                </g>
                <g>
                  <text x="14" y="143" fontFamily="Inter" fontSize="11" fontWeight="600" fill="#F3F5F8">{"30 Watchlist Backups"}</text>
                  <text x="436" y="143" fontFamily="JetBrains Mono" fontSize="10" textAnchor="end" fill="#6EE7B7">{"97.8% real"}</text>
                  <rect x="14" y="150" width="240" height="12" rx="2" fill="#10B981" />
                  <rect x="254" y="150" width="162" height="12" fill="#3B82F6" />
                  <rect x="416" y="150" width="12" height="12" fill="#F59E0B" />
                  <rect x="428" y="150" width="6" height="12" rx="2" fill="#F43F5E" />
                </g>
                <text x="14" y="176" fontFamily="Inter" fontSize="9.5" fill="#6EE7B7">{"■ Live Real (74%)"}</text>
                <text x="122" y="176" fontFamily="Inter" fontSize="9.5" fill="#93C5FD">{"■ Historical Real (25%)"}</text>
                <text x="256" y="176" fontFamily="Inter" fontSize="9.5" fill="#FCD34D">{"■ Estimated (0.8%)"}</text>
                <text x="366" y="176" fontFamily="Inter" fontSize="9.5" fill="#FDA4AF">{"■ Missing (0.2%)"}</text>
              </svg>
            </div>
          </div>
          <div className="flex w-full gap-[14px]">
            <div className="flex flex-col grow-[1.15] basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Option Chain Strike Completeness (ATM ± 10 Strikes × Expiries)
                </span>
                <StatusBadge variant="ok" label="IV FIT ERROR 0.14%" compact={true} />
              </div>
              <svg width="560" height="148" viewBox="0 0 560 148" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '560px', height: '148px', flexShrink: 0 }}>
                <rect x="0" y="0" width="560" height="148" rx="6" fill="#0E1014" stroke="#1C2029" />
                <g>
                  <text x="10" y="28" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"NIFTY Weekly"}</text>
                  <rect x="144" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="163" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="182" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="201" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="220" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="239" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="258" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="277" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="296" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="315" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="334" y="16" width="15" height="15" rx="2" fill="#10B981" stroke="#FFFFFF" strokeWidth="1.2" />
                  <rect x="353" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="372" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="391" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="410" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="429" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="448" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="467" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="486" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="505" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="524" y="16" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                </g>
                <g>
                  <text x="10" y="52" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"NIFTY Monthly"}</text>
                  <rect x="144" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="163" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="182" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="201" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="220" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="239" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="258" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="277" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="296" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="315" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="334" y="40" width="15" height="15" rx="2" fill="#10B981" stroke="#FFFFFF" strokeWidth="1.2" />
                  <rect x="353" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="372" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="391" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="410" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="429" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="448" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="467" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="486" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="505" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="524" y="40" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                </g>
                <g>
                  <text x="10" y="76" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"BANKNIFTY Monthly"}</text>
                  <rect x="144" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="163" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="182" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="201" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="220" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="239" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="258" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="277" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="296" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="315" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="334" y="64" width="15" height="15" rx="2" fill="#10B981" stroke="#FFFFFF" strokeWidth="1.2" />
                  <rect x="353" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="372" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="391" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="410" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="429" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="448" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="467" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="486" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="505" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="524" y="64" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                </g>
                <g>
                  <text x="10" y="100" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"FINNIFTY Monthly"}</text>
                  <rect x="144" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="163" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="182" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="201" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="220" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="239" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="258" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="277" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="296" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="315" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="334" y="88" width="15" height="15" rx="2" fill="#10B981" stroke="#FFFFFF" strokeWidth="1.2" />
                  <rect x="353" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="372" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="391" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="410" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="429" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="448" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="467" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="486" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="505" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="524" y="88" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                </g>
                <g>
                  <text x="10" y="124" fontFamily="JetBrains Mono" fontSize="9.5" fill="#A0A8B8">{"GOLDM Options"}</text>
                  <rect x="144" y="112" width="15" height="15" rx="2" fill="#F59E0B" style={{ opacity: '0.75' }} />
                  <rect x="163" y="112" width="15" height="15" rx="2" fill="#F59E0B" style={{ opacity: '0.75' }} />
                  <rect x="182" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="201" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="220" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="239" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="258" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="277" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="296" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="315" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="334" y="112" width="15" height="15" rx="2" fill="#10B981" stroke="#FFFFFF" strokeWidth="1.2" />
                  <rect x="353" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="372" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="391" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="410" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="429" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="448" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="467" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="486" y="112" width="15" height="15" rx="2" fill="#10B981" style={{ opacity: '0.72' }} />
                  <rect x="505" y="112" width="15" height="15" rx="2" fill="#F59E0B" style={{ opacity: '0.75' }} />
                  <rect x="524" y="112" width="15" height="15" rx="2" fill="#F59E0B" style={{ opacity: '0.75' }} />
                </g>
                <text x="144" y="140" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"-10 OTM"}</text>
                <text x="334" y="140" fontFamily="JetBrains Mono" fontSize="9" fontWeight="700" fill="#F3F5F8">{"ATM"}</text>
                <text x="506" y="140" fontFamily="JetBrains Mono" fontSize="9" fill="#6E7788">{"+10 OTM"}</text>
              </svg>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Feed Health &amp; Cross-Broker Check (30 Days)
                </span>
                <StatusBadge variant="ok" label="0 CORRUPTIONS" compact={true} />
              </div>
              <div className="flex flex-wrap gap-2">
                <div className="flex flex-col w-[48%] py-2 px-[10px] rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Out-of-Order Quotes
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    0
                  </span>
                </div>
                <div className="flex flex-col w-[48%] py-2 px-[10px] rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Crossed Bid/Ask Errors
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    0
                  </span>
                </div>
                <div className="flex flex-col w-[48%] py-2 px-[10px] rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Extreme-Value Clips
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    0
                  </span>
                </div>
                <div className="flex flex-col w-[48%] py-2 px-[10px] rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Cross-Broker Price Diff
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    0.02%
                  </span>
                </div>
                <div className="flex flex-col w-[48%] py-2 px-[10px] rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Dhan / Zerodha / Fyers RTT
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-profit-text text-base/tight">
                    28 / 34 / 36 ms
                  </span>
                </div>
                <div className="flex flex-col w-[48%] py-2 px-[10px] rounded-sm gap-[3px] bg-bg-elevated border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-[10px] inline-block leading-3 text-text-muted">
                    Stale Episodes (&gt;3s)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-warn-text text-base/tight">
                    2 (auto-recovered)
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col p-4 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                Open Missing Data &amp; Gaps (3 Minor Blips · 0 Blocking Live)
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Market holidays are auto-excluded using the Indian exchange calendar.
              </span>
            </div>
            <div className="flex flex-col gap-2">
              <div className="flex flex-col p-3 rounded-md gap-[10px] bg-bg-elevated border border-solid border-[#F59E0B73]">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-[10px]">
                    <StatusBadge variant="warn" label="EXPANDED · GAP #1" compact={true} />
                    <span className="font-['JetBrains_Mono',system-ui] font-bold inline-block text-text-primary text-sm/tight">
                      BANKNIFTY · Dhan · F&amp;O
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                      14 Jan · 11:18:04 → 11:21:12 IST (3m 08s missing)
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <div className="py-[5px] px-[11px] rounded-sm bg-paper">
                      <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-white">
                        Fill Missing Data Now
                      </span>
                    </div>
                  </div>
                </div>
                <div className="flex p-[10px] rounded-sm gap-[14px] bg-bg-surface border border-solid border-border-subtle">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-[#C8D0DC]">
                    Cause: Brief broker feed reconnect (3.1 min)
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-warn-text">
                    Est. Missing Quotes: ~1,420
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-profit-text">
                    Impact: None on Live · Backfill pulls exact exchange history in ~4s
                  </span>
                </div>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm bg-bg-surface-raised border border-solid border-border-subtle">
                <div className="flex items-center gap-3">
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    ICICIBANK · Zerodha · Stocks
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    09 Jan · 13:42 → 13:46 IST (4m)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Thin midday pause · Historical backfill ready
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                  Expand / Fill ▸
                </span>
              </div>
              <div className="flex items-center justify-between py-[9px] px-3 rounded-sm bg-bg-surface-raised border border-solid border-border-subtle">
                <div className="flex items-center gap-3">
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-text-primary text-sm/tight">
                    CRUDEOIL · Fyers · Commodities
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    19 Jan · 21:05 → 21:09 IST (4m)
                  </span>
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                    Evening session blip · Historical backfill ready
                  </span>
                </div>
                <span className="font-['Inter',system-ui] text-xs font-semibold inline-block leading-[14px] text-info-text">
                  Expand / Fill ▸
                </span>
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[44%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                3 open gaps · Scroll full archive log
              </span>
            </div>
          </div>
          <div className="flex flex-col w-full py-4 px-[18px] rounded-md gap-3 bg-bg-surface border-t-2 [border-top-color:var(--color-paper-bright)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
            <div className="flex items-center justify-between gap-3">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[14px] font-bold leading-[18px] inline-block text-text-primary">
                  Segregated Broker Feed Lanes (Load-Distributed)
                </span>
                <span className="font-['Inter',system-ui] text-xs leading-[15px] inline-block text-text-secondary">
                  Live trading quotes never share a connection with heavy history downloads or background recording.
                </span>
              </div>
              <div className="flex items-center py-1 px-[10px] rounded-sm gap-[6px] bg-profit-tint border border-solid border-profit-border">
                <div className="rounded-full shrink-0 [background-color:var(--color-profit)] size-[6px]" />
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-profit-text">
                  4 / 4 LANES ISOLATED
                </span>
              </div>
            </div>
            <div className="flex w-full gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid border-profit-border">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-profit-text">
                  1 · Fast Trade Feed
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Dedicated to active live &amp; paper symbols + order updates. Zero drops allowed.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-semibold inline-block leading-3 text-text-primary">
                  Dhan 18ms · Zerodha 24ms · Fyers 29ms
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid border-info-border">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-info-text">
                  2 · Backup Watch Feed
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Cross-broker standby feed ready to take over under 50 ms if primary stalls.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-semibold inline-block leading-3 text-text-primary">
                  Standby 3/3 synced · 0 takeovers
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid border-border-subtle">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-text-body">
                  3 · Background History Recorder
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Saves 12 active + 30 backup option chains. Pauses first if computer gets busy.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-semibold inline-block leading-3 text-text-primary">
                  20-Depth + Option Chains · Sheds First
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-[6px] bg-bg-surface-raised border border-solid border-warn-border">
                <span className="font-['Inter',system-ui] text-xs font-bold inline-block leading-[14px] text-warn-text">
                  4 · Off-Peak History Fetch
                </span>
                <span className="font-['Inter',system-ui] text-[10px] leading-[14px] inline-block text-text-secondary">
                  Safe rate-limited backfill outside peak trading bursts. Respects broker caps.
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-semibold inline-block leading-3 text-text-primary">
                  Z ≤2/s · D ≤3/s · F ≤4/s (Std)
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between py-3 px-4 rounded-md bg-bg-surface border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
              Storage: ~15 GB/yr live · ~29 GB 5-yr · M5 Max · 128 GB · Auto-Tuned
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block whitespace-pre leading-3 text-text-muted">
              M5 Max · 128 GB · Nightly 02:45 IST · Morning 08:40 IST
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
