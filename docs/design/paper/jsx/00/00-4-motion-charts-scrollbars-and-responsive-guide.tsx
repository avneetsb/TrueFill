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
      <div className="flex flex-col w-full pt-7 pb-[40px] gap-6 px-8 bg-bg-canvas">
        <div className="flex items-start justify-between pb-[18px] gap-4 border-b border-b-solid border-b-border-subtle">
          <div className="flex flex-col gap-2">
            <div className="flex items-center gap-[10px]">
              <StatusBadge variant="info" label={'00.4 · MOTION & STANDARDS'} compact={true} />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-sm/tight">
                Calm Motion · Charting &amp; Gradients · Scrollbars · Responsive Reflow
              </span>
            </div>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
              Motion, Charting, Scrollbars &amp; Responsive Guide
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-base/normal">
              Unified chart styling, colorblind-safe palettes, subtle scrollbars, responsive rules, and full 13-view keyboard navigation.
            </span>
          </div>
          <StatusBadge variant="ok" label="REDUCED MOTION SUPPORTED" compact={true} />
        </div>
        <div className="flex gap-4">
          <div className="flex flex-col grow-[1.25] basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
                1. Charting &amp; Gradient Design Language
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-profit-text">
                Dashed #1C2029 grid · Area fade
              </span>
            </div>
            <div className="flex items-center gap-[14px]">
              <svg width="460" height="148" viewBox="0 0 460 148" xmlns="http://www.w3.org/2000/svg" style={{ flexGrow: '1', flexBasis: '0%', height: '148px', display: 'inline-block', width: '460px' }}>
                <defs><linearGradient id="_aKO1_dsGradGreen" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#10B981" stopOpacity="0.28" /><stop offset="100%" stopColor="#10B981" stopOpacity="0.01" /></linearGradient><linearGradient id="_aKO1_dsGradBlue" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#3B82F6" stopOpacity="0.22" /><stop offset="100%" stopColor="#3B82F6" stopOpacity="0.01" /></linearGradient></defs>
                <line x1="0" y1="24" x2="460" y2="24" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="0" y1="68" x2="460" y2="68" stroke="#1C2029" strokeDasharray="3 3" />
                <line x1="0" y1="112" x2="460" y2="112" stroke="#323846" />
                <path d="M0 106L72 90L148 96L220 72L296 60L372 40L460 22L460 112L0 112Z" fill="url(#_aKO1_dsGradGreen)" />
                <path d="M0 106L72 90L148 96L220 72L296 60L372 40L460 22" fill="none" stroke="#10B981" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
                <path d="M0 108L72 102L148 94L220 88L296 80L372 68L460 58" fill="none" stroke="#3B82F6" strokeWidth="1.6" strokeLinecap="round" strokeDasharray="4 3" />
                <line x1="296" y1="14" x2="296" y2="112" stroke="#3B82F6" strokeDasharray="3 3" />
                <circle cx="296" cy="60" r="4.5" fill="#10B981" stroke="#F3F5F8" strokeWidth="1.5" />
                <text x="0" y="134" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"09:15"}</text>
                <text x="205" y="134" fontFamily="JetBrains Mono" fontSize="10" fill="#6E7788">{"12:30"}</text>
                <text x="424" y="134" fontFamily="JetBrains Mono" fontSize="10" fill="#93C5FD">{"15:30"}</text>
              </svg>
              <TooltipPopover title="Hover Crosshair Spec" accent="profit" arrow="left" metricLabel={'Net P&L'} metricValue="+₹1,04,200" secondaryLabel="Model Baseline" secondaryValue="+₹62,800" description="Always show plain takeaway below chart." timestamp="12:42:08 IST" width={215} />
            </div>
            <div className="flex gap-2">
              <div className="flex items-center grow basis-[0%] py-[5px] px-2 rounded-sm gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                <div className="shrink-0 rounded-[calc(infinity*1px)] [background-color:#10B981] size-2" />
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                  Series 1 · Profit
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-[5px] px-2 rounded-sm gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                <div className="shrink-0 rounded-[calc(infinity*1px)] [background-color:#3B82F6] size-2" />
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                  Series 2 · Model
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-[5px] px-2 rounded-sm gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                <div className="shrink-0 rounded-[calc(infinity*1px)] [background-color:#F59E0B] size-2" />
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                  Series 3 · Warning
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-[5px] px-2 rounded-sm gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                <div className="shrink-0 rounded-[calc(infinity*1px)] bg-chart-series-violet size-2" />
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                  Series 4 · Compare
                </span>
              </div>
              <div className="flex items-center grow basis-[0%] py-[5px] px-2 rounded-sm gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                <div className="shrink-0 rounded-[calc(infinity*1px)] bg-loss size-2" />
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block whitespace-pre leading-3 text-text-secondary">
                  Series 5 · Loss
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col grow-[0.85] basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
              2. Custom Scrollbar Specification
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-sm leading-[17px] inline-block text-text-secondary">
              Every scrollable table, option chain, log viewer, dropdown, and drawer shows sleek 6px dark scrollbars — never harsh white OS bars.
            </span>
            <div className="flex p-[14px] rounded-md gap-[14px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="flex items-center gap-[10px]">
                <div className="flex flex-col w-2 h-[84px] py-1 px-px rounded-[calc(infinity*1px)] shrink-0 [background-color:var(--color-scrollbar-track)] border border-solid [border-color:var(--color-border-row)]">
                  <div className="w-[6px] h-[34px] rounded-[calc(infinity*1px)] shrink-0 [background-color:var(--color-scrollbar-thumb)]" />
                </div>
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    Default Thumb
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                    #323846 · 6px
                  </span>
                </div>
              </div>
              <div className="flex items-center gap-[10px]">
                <div className="flex flex-col w-2 h-[84px] py-1 px-px rounded-[calc(infinity*1px)] shrink-0 [background-color:var(--color-scrollbar-track)] border border-solid [border-color:var(--color-border-row)]">
                  <div className="w-[6px] h-[34px] rounded-[calc(infinity*1px)] shrink-0 bg-scrollbar-thumb-hover" />
                </div>
                <div className="flex flex-col gap-[2px]">
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                    Hover / Drag
                  </span>
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                    #475569 · 6px
                  </span>
                </div>
              </div>
            </div>
            <div className="flex flex-col gap-[6px]">
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-semibold inline-block leading-[14px] text-text-secondary">
                Horizontal Table Scroll Track
              </span>
              <div className="flex items-center w-full h-2 py-px px-[6px] rounded-[calc(infinity*1px)] shrink-0 [background-color:var(--color-scrollbar-track)] border border-solid [border-color:var(--color-border-row)]">
                <div className="w-[48%] h-[6px] rounded-[calc(infinity*1px)] bg-scrollbar-thumb-hover" />
              </div>
            </div>
          </div>
        </div>
        <div className="flex gap-4">
          <div className="flex flex-col grow basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
              3. Motion Timing &amp; Price Tick Flash
            </span>
            <div className="flex gap-[10px]">
              <div className="flex flex-col grow basis-[0%] p-[10px] rounded-sm gap-1 bg-bg-elevated border-t-2 [border-top-color:var(--color-profit)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  Price Flash
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  350ms tint fade
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] p-[10px] rounded-sm gap-1 bg-bg-elevated border-t-2 [border-top-color:var(--color-paper-bright)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  Row Expand
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  200ms ease-out
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] p-[10px] rounded-sm gap-1 bg-bg-elevated border-t-2 border-t-chart-series-violet border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  Drawer Slide
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  220ms cubic
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] p-[10px] rounded-sm gap-1 bg-bg-elevated border-t-2 [border-top-color:var(--color-warn)] border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  Stale Dim
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  300ms to 45%
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] p-[10px] rounded-sm gap-1 bg-bg-elevated border-t-2 border-t-live-bright border-l border-b border-b-border-subtle border-r border-solid border-x-border-subtle">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                  Emergency Stop
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  0ms instant
                </span>
              </div>
            </div>
          </div>
          <div className="flex flex-col grow basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
              4. Responsive Reflow Contract (3 Breakpoints)
            </span>
            <div className="flex gap-[10px]">
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs font-bold inline-block leading-[14px] text-info-text">
                  Desktop · 1440px
                </span>
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                  220px sidebar · 24px pad · full tables &amp; charts
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 [color:var(--color-live-text)]">
                  Min touch: 36px Stop
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs font-bold inline-block leading-[14px] text-info-text">
                  Tablet · 768px
                </span>
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                  64px icon rail · 20px pad · 2-col grids
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 [color:var(--color-live-text)]">
                  Min touch: 40px Stop
                </span>
              </div>
              <div className="flex flex-col grow basis-[0%] py-[10px] px-3 rounded-sm gap-1 bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs font-bold inline-block leading-[14px] text-info-text">
                  Mobile · 390px
                </span>
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                  4-tab bottom bar · 12px pad · stacked cards
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 [color:var(--color-live-text)]">
                  Min touch: 44px Stop
                </span>
              </div>
            </div>
          </div>
        </div>
        <div className="flex flex-col py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
            5. Complete 13-View Keyboard Shortcut Map
          </span>
          <div className="flex flex-wrap gap-2">
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  ⌘K
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Quick Search
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 [color:var(--color-live-text)]">
                  ⇧Esc
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Emergency Stop
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  ⇧C
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Colorblind Mode
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  1
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Home
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  2
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Option Chain
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  3
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Approvals
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  4
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Risk &amp; Rules
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  5
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Daily Tasks
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  6
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Strategy Discovery
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  7
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Trade Journal
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  8
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                AI &amp; Mood
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  9
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Live Promotions
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  0
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Tax &amp; ITR
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  S
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Symbol Picker
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  M
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                This Machine
              </span>
            </div>
            <div className="flex items-center py-[6px] px-[10px] rounded-sm gap-[6px] bg-bg-elevated border border-solid border-border-subtle">
              <div className="py-[2px] px-[6px] rounded-xs [background-color:var(--color-bg-chrome)] border border-solid [border-color:var(--color-border-strong)]">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-info-text">
                  D
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-body">
                Data Analytics
              </span>
            </div>
          </div>
        </div>
        <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-muted">
            TrueFill Design System · 00.4 · Motion, Charting, Scrollbars &amp; Accessibility
          </span>
          <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs inline-block leading-[14px] text-text-muted">
            6-Digit Phone Code (Authenticator App) · Never SMS OTP
          </span>
        </div>
      </div>
    </div>
  );
}
