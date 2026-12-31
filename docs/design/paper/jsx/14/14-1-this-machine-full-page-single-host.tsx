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
      <SafetyHeader mode="live" device="desktop" mtmText="+₹1,24,850.50" deltaText="Delta +142" gammaText="Gamma -0.04" vegaText="Vega +₹18.4k" marginPct="62.4%" cashRatioPct="54.2%" regimeLabel="Steady Uptrend · 82%" unackedAlerts={1} />
      <div className="flex w-full bg-bg-canvas">
        <SidebarNav activeRoute="fleet" collapsed={false} actionBadge={1} lifecycleBadge={1} nodeProfile="M5 Max · 128 GB" />
        <div className="flex flex-col grow basis-[0%] min-w-[0px] pt-6 pb-9 gap-5 px-7 bg-bg-canvas">
          <div className="flex items-start justify-between w-full gap-4">
            <div className="flex flex-col gap-[6px]">
              <div className="flex items-center gap-[10px]">
                <span className="font-['Inter',system-ui] text-xl font-bold tracking-tight inline-block leading-[30px] text-text-primary">
                  This Machine &amp; Backup
                </span>
                <StatusBadge variant="ok" label="SINGLE HOST ACTIVE" compact={true} />
                <StatusBadge variant="info" label="AUTO-DETECTED" compact={true} />
              </div>
              <span className="font-['Inter',system-ui] inline-block text-text-secondary text-base/tight">
                Hardware specs, ultra-lean storage budget, encrypted USB backup, and optional Google Drive copy — all designed so TrueFill stays 100% under your control.
              </span>
            </div>
            <div className="flex items-center shrink-0 gap-2">
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-bg-elevated border border-solid [border-color:#323846]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-[#E2E8F0] text-sm/tight">
                  Re-Check Hardware
                </span>
              </div>
              <div className="flex items-center py-2 px-3 rounded-sm gap-[6px] bg-paper border border-solid [border-color:#3B82F6]">
                <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                  Export USB Backup
                </span>
              </div>
            </div>
          </div>
          <div className="flex items-center justify-between py-[14px] px-[18px] rounded-md gap-4 bg-[#1D4ED81F] border border-solid border-[#3B82F66B]">
            <div className="flex items-center gap-3">
              <div className="flex items-center justify-center shrink-0 rounded-md bg-[#1D4ED83D] border border-solid [border-color:#3B82F6] size-[38px]">
                <svg width="20" height="20" viewBox="0 0 20 20" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '20px', height: '20px', flexShrink: 0 }}>
                  <rect x="3" y="4" width="14" height="10" rx="2" fill="none" stroke="#93C5FD" strokeWidth="1.6" />
                  <path d="M7 17H13M10 14V17" fill="none" stroke="#93C5FD" strokeWidth="1.6" strokeLinecap="round" />
                </svg>
              </div>
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Only 1 computer runs TrueFill at a time · Hardware auto-detected on startup
                </span>
                <span className="font-['Inter',system-ui] inline-block text-[#BFDBFE] text-sm/tight">
                  Zero confusing multi-Mac network syncing. Runs smoothly on a 24 GB Mac, a 128 GB Mac, or a future Cloud Linux Server — move anytime with your encrypted USB drive.
                </span>
              </div>
            </div>
            <span className="inline-block py-[5px] px-[10px] rounded-sm whitespace-nowrap bg-[#10B98124] border border-solid border-[#10B98161]">
              <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block whitespace-pre leading-[14px] text-profit-text">
                Verified 09:01 IST
              </span>
            </span>
          </div>
          <div className="flex w-full gap-3">
            <KpiMetricTile label="CURRENT COMPUTER" value="128 GB Mac" delta="AUTO" subtext="16-core CPU · macOS 26 · Local AI Helper ON" tone="paper" importance="primary" infoHint={true} />
            <KpiMetricTile label="ULTRA-LEAN STORAGE" value="~15 GB/yr" delta="LEAN" subtext="~11.8 GB prices + ~2.0 GB summaries" tone="profit" />
            <KpiMetricTile label="SSD LONGEVITY" value="8+ yrs" delta="256 GB SSD" subtext="16+ yrs on 512 GB SSD · Tax <50 MB/yr forever" tone="neutral" />
            <KpiMetricTile label="LAST VERIFIED BACKUP" value="2h ago" delta="USB OK" subtext="TrueFill Vault · Google Drive optional copy ON" tone="profit" />
          </div>
          <div className="flex w-full gap-4">
            <div className="flex items-center grow basis-[0%] py-[18px] px-5 rounded-md gap-[18px] bg-bg-surface border border-solid border-border-subtle">
              <svg width="88" height="88" viewBox="0 0 88 88" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '88px', height: '88px', flexShrink: 0 }}>
                <circle cx="44" cy="44" r="36" fill="none" stroke="#1C2029" strokeWidth="9" />
                <circle cx="44" cy="44" r="36" transform="rotate(-90 44 44)" fill="none" stroke="#10B981" strokeWidth="9" strokeLinecap="round" strokeDasharray="226.2" strokeDashoffset="165" />
                <text x="44" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="18" fontWeight="700" fill="#F3F5F8">{"27%"}</text>
                <text x="44" y="56" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"CPU"}</text>
              </svg>
              <div className="flex flex-col gap-1">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Processor Headroom
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-profit-text text-sm/tight">
                  4.3 / 16 cores busy
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                  Plenty of spare speed for instant order exits and evening strategy backtests.
                </span>
              </div>
            </div>
            <div className="flex items-center grow basis-[0%] py-[18px] px-5 rounded-md gap-[18px] bg-bg-surface border border-solid border-border-subtle">
              <svg width="88" height="88" viewBox="0 0 88 88" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '88px', height: '88px', flexShrink: 0 }}>
                <circle cx="44" cy="44" r="36" fill="none" stroke="#1C2029" strokeWidth="9" />
                <circle cx="44" cy="44" r="36" transform="rotate(-90 44 44)" fill="none" stroke="#3B82F6" strokeWidth="9" strokeLinecap="round" strokeDasharray="226.2" strokeDashoffset="117" />
                <text x="44" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="18" fontWeight="700" fill="#F3F5F8">{"48%"}</text>
                <text x="44" y="56" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"RAM"}</text>
              </svg>
              <div className="flex flex-col gap-1">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Memory Usage
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-info-text text-sm/tight">
                  61.4 / 128 GB used
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                  Includes 16 GB search cache &amp; local AI helper. Auto-scales down cleanly on 24 GB Macs.
                </span>
              </div>
            </div>
            <div className="flex items-center grow basis-[0%] py-[18px] px-5 rounded-md gap-[18px] bg-bg-surface border border-solid border-border-subtle">
              <svg width="88" height="88" viewBox="0 0 88 88" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '88px', height: '88px', flexShrink: 0 }}>
                <circle cx="44" cy="44" r="36" fill="none" stroke="#1C2029" strokeWidth="9" />
                <circle cx="44" cy="44" r="36" transform="rotate(-90 44 44)" fill="none" stroke="#F59E0B" strokeWidth="9" strokeLinecap="round" strokeDasharray="226.2" strokeDashoffset="188" />
                <text x="44" y="42" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="18" fontWeight="700" fill="#F3F5F8">{"17%"}</text>
                <text x="44" y="56" textAnchor="middle" fontFamily="Inter" fontSize="10" fontWeight="600" fill="#6E7788">{"SSD"}</text>
              </svg>
              <div className="flex flex-col gap-1">
                <span className="font-['Inter',system-ui] text-[14px] font-bold inline-block leading-[18px] text-text-primary">
                  Free Disk Space
                </span>
                <span className="font-['JetBrains_Mono',system-ui] inline-block text-warn-text text-sm/tight">
                  425 GB free of 512 GB
                </span>
                <span className="font-['Inter',system-ui] inline-block text-text-secondary text-xs/tight">
                  At ~15 GB/yr live (~29 GB 5-yr bootstrap), even a 256 GB Mac holds 5+ yrs inside the 45 GB cap.
                </span>
              </div>
            </div>
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Auto-Scaling by Machine Size
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Same app, zero manual config — TrueFill tunes buffers &amp; AI helper automatically
                </span>
              </div>
              <div className="flex flex-col gap-[10px]">
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[5px] bg-bg-elevated">
                  <div className="flex justify-between items-center">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-[#E2E8F0] text-sm/tight">
                      24 GB Laptop (e.g. MacBook Pro / Air)
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Buffer 7d · Cache 2 GB · AI Helper OFF
                    </span>
                  </div>
                  <div className="flex h-[10px] rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 [background-color:var(--color-bg-chrome)]">
                    <div className="w-[26%] h-[10px] [background-color:#3B82F6]" />
                  </div>
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[5px] bg-[#10B98114] border border-solid border-[#10B9816B]">
                  <div className="flex justify-between items-center">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-profit-text text-sm/tight">
                      128 GB Desktop (THIS MAC · ACTIVE)
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] font-semibold inline-block leading-3 text-profit-text">
                      Buffer 30d · Cache 16 GB · AI Helper ON
                    </span>
                  </div>
                  <div className="flex h-[10px] rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 [background-color:var(--color-bg-chrome)]">
                    <div className="w-[82%] h-[10px] [background-color:#10B981]" />
                  </div>
                </div>
                <div className="flex flex-col py-[10px] px-3 rounded-md gap-[5px] bg-bg-elevated">
                  <div className="flex justify-between items-center">
                    <span className="font-['Inter',system-ui] font-bold inline-block text-[#E2E8F0] text-sm/tight">
                      Future Cloud Linux Server
                    </span>
                    <span className="font-['JetBrains_Mono',system-ui] text-[10px] inline-block leading-3 text-text-secondary">
                      Buffer 14d · Cache 8 GB · CPU Mode ON
                    </span>
                  </div>
                  <div className="flex h-[10px] rounded-[calc(infinity*1px)] overflow-clip min-h-[0px] shrink-0 [background-color:var(--color-bg-chrome)]">
                    <div className="w-[58%] h-[10px] [background-color:#F59E0B]" />
                  </div>
                </div>
              </div>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
                Container memory limits resize on startup: 12 GB on 24 GB Macs, 64 GB on 128 GB Macs, 28 GB on typical Cloud Linux servers.
              </span>
            </div>
            <div className="flex flex-col w-[520px] shrink-0 py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
              <div className="flex justify-between items-baseline">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Annual Storage Tier Breakdown
                </span>
                <span className="font-['JetBrains_Mono',system-ui] text-[14px] font-bold inline-block leading-[18px] text-profit-text">
                  ~15.0 GB/yr live
                </span>
              </div>
              <svg width="480" height="86" viewBox="0 0 480 86" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '480px', height: '86px', flexShrink: '0' }}>
                <rect x="0" y="12" width="380" height="32" rx="4" fill="#3B82F6" />
                <rect x="382" y="12" width="90" height="32" rx="4" fill="#10B981" />
                <rect x="474" y="12" width="6" height="32" rx="2" fill="#F59E0B" />
                <text x="190" y="33" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="11.5" fontWeight="700" fill="#FFFFFF">{"~12.6 GB/yr Live Price History (84%)"}</text>
                <text x="427" y="32" textAnchor="middle" fontFamily="JetBrains Mono" fontSize="10" fontWeight="700" fill="#0A0B0D">{"~2.4"}</text>
                <line x1="0" y1="58" x2="480" y2="58" stroke="#1C2029" />
                <text x="0" y="74" fontFamily="Inter" fontSize="11" fill="#93C5FD">{"Live Prices ~12.6 GB/yr"}</text>
                <text x="165" y="74" fontFamily="Inter" fontSize="11" fill="#6EE7B7">{"Summaries ~2.4 GB/yr"}</text>
                <text x="325" y="74" fontFamily="Inter" fontSize="11" fill="#FCD34D">{"Rules & Tax <145 MB"}</text>
              </svg>
              <div className="flex flex-col py-[10px] px-3 rounded-md gap-[6px] bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    256 GB SSD capacity
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    5+ years comfortably
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    512 GB SSD capacity
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs font-semibold inline-block leading-[14px] text-profit-text">
                    10+ years comfortably
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                    Search cache &amp; cleanup
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-info-text">
                    2–16 GB · 90d losing-trial cleanup
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col py-[18px] px-5 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex justify-between items-center">
              <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                3-Step Safe Move to Another Computer
              </span>
              <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                Move from 24 GB Mac → 128 GB Mac → Cloud Linux Server anytime
              </span>
            </div>
            <svg width="1110" height="106" viewBox="0 0 1110 106" xmlns="http://www.w3.org/2000/svg" style={{ display: 'inline-block', width: '1110px', height: '106px', flexShrink: '0' }}>
              <rect x="0" y="10" width="330" height="84" rx="10" fill="#181B22" stroke="#3B82F6" strokeWidth="1.2" />
              <text x="20" y="34" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#93C5FD">{"STEP 1 · OLD COMPUTER"}</text>
              <text x="20" y="56" fontFamily="Inter" fontSize="14" fontWeight="700" fill="#F3F5F8">{"Export Encrypted USB"}</text>
              <text x="20" y="76" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Saves ~15 GB/yr live (~29 GB 5-yr) + tax ledger"}</text>
              <path d="M338 52H382M382 52L372 44M382 52L372 60" fill="none" stroke="#3B82F6" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
              <rect x="390" y="10" width="330" height="84" rx="10" fill="#181B22" stroke="#F59E0B" strokeWidth="1.2" />
              <text x="410" y="34" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#FCD34D">{"STEP 2 · HANDOFF"}</text>
              <text x="410" y="56" fontFamily="Inter" fontSize="14" fontWeight="700" fill="#F3F5F8">{"Unplug & Carry Offline"}</text>
              <text x="410" y="76" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Zero cloud needed · safely locks old session"}</text>
              <path d="M728 52H772M772 52L762 44M772 52L762 60" fill="none" stroke="#10B981" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
              <rect x="780" y="10" width="330" height="84" rx="10" fill="#181B22" stroke="#10B981" strokeWidth="1.2" />
              <text x="800" y="34" fontFamily="JetBrains Mono" fontSize="11" fontWeight="700" fill="#6EE7B7">{"STEP 3 · NEW COMPUTER"}</text>
              <text x="800" y="56" fontFamily="Inter" fontSize="14" fontWeight="700" fill="#F3F5F8">{"Open on New Computer"}</text>
              <text x="800" y="76" fontFamily="Inter" fontSize="11" fill="#A0A8B8">{"Auto-tunes RAM & buffers + 6-digit phone code"}</text>
            </svg>
          </div>
          <div className="flex w-full gap-4">
            <div className="flex flex-col grow basis-[0%] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-[#10B98166]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Encrypted USB Drive — TrueFill Vault
                </span>
                <StatusBadge variant="ok" label={'PLUGGED IN & VERIFIED'} compact={true} />
              </div>
              <div className="flex flex-col py-[10px] px-3 rounded-md gap-[5px] bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Free capacity
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-profit-text text-sm/tight">
                    94 GB free / 128 GB SSD stick
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Last full export
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-text-primary text-sm/tight">
                    Today 12:18 IST (19.8 GB)
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Protection
                  </span>
                  <span className="font-['Inter',system-ui] inline-block text-info-text text-sm/tight">
                    Locked with your passphrase
                  </span>
                </div>
              </div>
              <div className="flex gap-2">
                <div className="py-[7px] px-[14px] rounded-sm bg-[#047857] border border-solid [border-color:#10B981]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-white text-sm/tight">
                    Export Now
                  </span>
                </div>
                <div className="py-[7px] px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-[#E2E8F0] text-sm/tight">
                    Verify All Files
                  </span>
                </div>
              </div>
            </div>
            <div className="flex flex-col grow basis-[0%] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-[#3B82F65C]">
              <div className="flex items-center justify-between">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Optional Google Drive (20 TB)
                </span>
                <StatusBadge variant="info" label="EASY TO DISCONNECT" compact={true} />
              </div>
              <div className="flex flex-col py-[10px] px-3 rounded-md gap-[5px] bg-bg-elevated">
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Cloud copy status
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-semibold inline-block text-info-text text-sm/tight">
                    Nightly 01:00 IST · 19.8 GB stored
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Space remaining
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] inline-block text-text-primary text-sm/tight">
                    19.98 TB free of 20 TB
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="font-['Inter',system-ui] inline-block text-text-secondary text-sm/tight">
                    Lock-in guarantee
                  </span>
                  <span className="font-['Inter',system-ui] inline-block text-profit-text text-sm/tight">
                    Encrypted locally · Leave anytime
                  </span>
                </div>
              </div>
              <div className="flex gap-2">
                <div className="py-[7px] px-[14px] rounded-sm bg-bg-elevated border border-solid [border-color:#323846]">
                  <span className="font-['Inter',system-ui] font-semibold inline-block text-[#E2E8F0] text-sm/tight">
                    Download Local Copy
                  </span>
                </div>
                <div className="py-[7px] px-[14px] rounded-sm bg-bg-elevated border border-solid border-live">
                  <span className="font-['Inter',system-ui] font-semibold inline-block [color:#FDA4AF] text-sm/tight">
                    Disconnect Anytime
                  </span>
                </div>
              </div>
            </div>
          </div>
          <div className="flex flex-col py-[18px] px-5 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <div className="flex flex-col gap-[2px]">
                <span className="font-['Inter',system-ui] text-md font-bold inline-block leading-[18px] text-text-primary">
                  Hardware Probe Log &amp; Startup History
                </span>
                <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-secondary">
                  Every time TrueFill starts, it checks your computer and picks safe memory &amp; disk limits automatically.
                </span>
              </div>
              <StatusBadge variant="ok" label="LATEST CHECK PASSED" compact={true} />
            </div>
            <div className="flex flex-col rounded-md overflow-clip min-h-[0px] border border-solid border-border-subtle">
              <div className="flex py-[9px] px-[14px] gap-2 bg-bg-elevated border-b border-b-solid border-b-border-subtle">
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[150px] inline-block shrink-0 leading-3 text-text-muted">
                  TIME (IST)
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[190px] inline-block shrink-0 leading-3 text-text-muted">
                  COMPUTER / OS
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[120px] inline-block shrink-0 leading-3 text-text-muted">
                  CPU / RAM
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                  FREE SSD
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[130px] inline-block shrink-0 leading-3 text-text-muted">
                  RAW BUFFER
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold grow basis-[0%] inline-block leading-3 text-text-muted">
                  LOCAL AI HELPER
                </span>
                <span className="font-['Inter',system-ui] text-[10px] font-bold w-[80px] inline-block shrink-0 leading-3 text-text-muted">
                  DETAIL
                </span>
              </div>
              <div className="flex flex-col bg-[#1D4ED814] border-b border-b-solid [border-bottom-color:#3B82F6]">
                <div className="flex items-center py-[10px] px-[14px] gap-2">
                  <span className="font-['JetBrains_Mono',system-ui] font-bold w-[150px] inline-block shrink-0 text-info-text text-sm/tight">
                    Today 09:01:04
                  </span>
                  <span className="font-['Inter',system-ui] font-bold w-[190px] inline-block shrink-0 text-text-primary text-sm/tight">
                    Mac Studio · macOS 26
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[120px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                    16c · 128 GB
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-profit-text text-sm/tight">
                    425 GB / 512 GB
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                    30 days full
                  </span>
                  <div className="grow basis-[0%]">
                    <StatusBadge variant="ok" label="ON · GPU READY" compact={true} />
                  </div>
                  <span className="font-['Inter',system-ui] text-xs font-semibold w-[80px] inline-block shrink-0 leading-[14px] text-info-text">
                    Collapse ▴
                  </span>
                </div>
                <div className="flex items-center justify-between py-[10px] px-4 [background-color:var(--color-bg-chrome)] border-t border-t-solid border-t-border-subtle">
                  <span className="font-['Inter',system-ui] inline-block text-[#DBEAFE] text-sm/tight">
                    <span className="text-info-text font-bold">What this means:</span> Detected 16 cores, 128 GB RAM, and 425 GB free SSD. Search cache automatically set to 16 GB (90d losing-trial cleanup ON), raw buffer 30d, and TrueFill Vault USB detected cleanly.
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block whitespace-pre leading-[14px] text-profit-text">
                    Startup check: 1.4s
                  </span>
                </div>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  Yesterday 09:00
                </span>
                <span className="font-['Inter',system-ui] w-[190px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  Mac Studio · macOS 26
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[120px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  16c · 128 GB
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  426 GB / 512 GB
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  30 days full
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="ok" label="ON · GPU READY" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2 border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
                <span className="font-['JetBrains_Mono',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  24 Dec 18:42
                </span>
                <span className="font-['Inter',system-ui] w-[190px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  MacBook Pro · macOS 26
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[120px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  12c · 24 GB
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  164 GB / 512 GB
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  7 days auto
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="neutral" label="PAUSED (24 GB)" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
              <div className="flex items-center py-[10px] px-[14px] gap-2">
                <span className="font-['JetBrains_Mono',system-ui] w-[150px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  19 Dec 11:15
                </span>
                <span className="font-['Inter',system-ui] w-[190px] inline-block shrink-0 text-[#E2E8F0] text-sm/tight">
                  Cloud Test · Linux x86
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[120px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  8c · 64 GB
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  15.0 GB / 256 GB (5-yr ~29 GB)
                </span>
                <span className="font-['JetBrains_Mono',system-ui] w-[130px] inline-block shrink-0 text-text-secondary text-sm/tight">
                  14 days auto
                </span>
                <div className="grow basis-[0%]">
                  <StatusBadge variant="warn" label="CPU MODE" compact={true} />
                </div>
                <span className="font-['Inter',system-ui] text-xs w-[80px] inline-block shrink-0 leading-[14px] text-text-muted">
                  Expand ▾
                </span>
              </div>
            </div>
            <div className="flex items-center py-2 px-[14px] gap-[10px] [background-color:var(--color-bg-chrome)] border-t border-t-solid [border-top-color:var(--color-border-row)]">
              <div className="flex items-center grow basis-[0%] h-[6px] rounded-full overflow-clip min-w-[0px] [background-color:var(--color-scrollbar-track)]">
                <div className="w-[56%] h-[6px] rounded-full [background-color:var(--color-scrollbar-thumb)]" />
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-medium shrink-0 inline-block whitespace-pre leading-3 text-text-muted">
                Recent hardware checks · Scrollable
              </span>
            </div>
          </div>
          <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
            <span className="font-['Inter',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              TrueFill Operator Center · Single Active Host · Offline USB Vault + Optional Google Drive (Zero Lock-In)
            </span>
            <span className="font-['JetBrains_Mono',system-ui] text-xs inline-block leading-[14px] text-text-muted">
              Last checked 09:01:04 IST · Tax &lt;50 MB/yr permanently online
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
