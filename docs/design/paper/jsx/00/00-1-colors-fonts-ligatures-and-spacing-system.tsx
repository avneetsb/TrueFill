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

export default function () {
  return (
    <div className="[font-synthesis:none] wrap-anywhere flex overflow-clip w-[1440px] h-fit flex-col bg-bg-canvas antialiased text-sm/tight">
      <div className="flex flex-col w-full pt-7 pb-[40px] gap-6 px-8 bg-bg-canvas">
        <div className="flex items-start justify-between pb-[18px] gap-4 border-b border-b-solid border-b-border-subtle">
          <div className="flex flex-col gap-2">
            <div className="flex items-center gap-[10px]">
              <StatusBadge variant="info" label="00.1 · DESIGN SYSTEM" compact={true} />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] font-medium inline-block text-text-secondary text-sm/tight">
                TrueFill Operator Command Center · Plain-English Visual Grammar
              </span>
            </div>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xl font-bold tracking-tight leading-[30px] inline-block text-text-primary">
              Colors, Fonts, Ligatures &amp; Spacing System
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-base/normal">
              93 semantic tokens, strict 5-step radii, OpenType ligatures, tabular rupees, and unmistakable live-versus-paper safety colors.
            </span>
          </div>
          <div className="flex flex-col items-end shrink-0 gap-[6px]">
            <div className="py-[6px] px-3 rounded-sm bg-bg-elevated border border-solid [border-color:var(--color-border-strong)]">
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs font-semibold inline-block leading-[14px] text-text-primary">
                Theme: Anodized Carbon Dark
              </span>
            </div>
            <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
              93 Tokens · 20 Common Parts · 13 Views
            </span>
          </div>
        </div>
        <div className="flex flex-col gap-3">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
            1. Surfaces, Borders &amp; Text Ink Hierarchy
          </span>
          <div className="flex gap-[10px]">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-canvas border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Canvas
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #0A0B0D
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                App ground
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 [background-color:#0E1014] border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Chrome
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #0E1014
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Header &amp; rail
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-surface border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Surface
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #121418
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Cards &amp; tables
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-surface-raised border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Raised
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #15181E
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Hero &amp; sticky
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-elevated border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Elevated
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #181B22
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Inputs &amp; chips
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-hover border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Hover
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #1F242E
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Row hover
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-active border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Active
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #262C38
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Pressed state
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-bg-active border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Row Line
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #1C2029
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Grid &amp; rows
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 bg-border-subtle border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Subtle
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #232730
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Default border
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 [background-color:#323846] border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Strong
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #323846
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Card &amp; modal
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-[10px] rounded-md gap-[6px] bg-bg-surface border border-solid border-border-subtle">
              <div className="w-full h-[34px] rounded-sm shrink-0 [background-color:#3B82F6] border border-solid [border-color:var(--color-border-strong)]" />
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-primary">
                Focus
              </span>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-info-text">
                #3B82F6
              </span>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                Key ring
              </span>
            </div>
          </div>
        </div>
        <div className="flex flex-col gap-3">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold inline-block [line-height:20px] text-text-primary">
            2. Semantic 4-Step Color Ramps &amp; Subtle Gradients
          </span>
          <div className="flex gap-3">
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-surface bg-origin-border border-t-2 border-t-live border-l border-b border-b-[#E11D4873] border-r border-solid border-x-[#E11D4873]" style={{ backgroundImage: 'linear-gradient(in oklab 180deg, #BE123C29 0%, #12141800 68%)' }}>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] font-bold tracking-wide inline-block leading-3 [color:#FDA4AF]">
                LIVE / DANGER
              </span>
              <div className="flex gap-1">
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-live" />
                <div className="grow basis-[0%] h-[18px] rounded-xs [background-color:#FDA4AF]" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-[#BE123C29] border border-solid border-[#E11D4873]" />
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                Real money &amp; Emergency Stop
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-surface bg-origin-border border-t-2 border-t-paper border-l border-b border-b-[#3B82F673] border-r border-solid border-x-[#3B82F673]" style={{ backgroundImage: 'linear-gradient(in oklab 180deg, #1D4ED829 0%, #12141800 68%)' }}>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] font-bold tracking-wide inline-block leading-3 text-info-text">
                PAPER / INFO
              </span>
              <div className="flex gap-1">
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-paper" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-info-text" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-[#1D4ED829] border border-solid border-[#3B82F673]" />
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                Practice mode &amp; primary action
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-surface bg-origin-border border-t-2 [border-top-color:#10B981] border-l border-b border-b-[#10B98166] border-r border-solid border-x-[#10B98166]" style={{ backgroundImage: 'linear-gradient(in oklab 180deg, #10B9811F 0%, #12141800 68%)' }}>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] font-bold tracking-wide inline-block leading-3 text-profit-text">
                PROFIT / PASS
              </span>
              <div className="flex gap-1">
                <div className="grow basis-[0%] h-[18px] rounded-xs [background-color:#10B981]" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-profit-text" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-[#10B9811F] border border-solid border-[#10B98166]" />
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                Gains, healthy &amp; green checks
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-surface bg-origin-border border-t-2 border-t-loss border-l border-b border-b-[#F43F5E6B] border-r border-solid border-x-[#F43F5E6B]" style={{ backgroundImage: 'linear-gradient(in oklab 180deg, #F43F5E24 0%, #12141800 68%)' }}>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] font-bold tracking-wide inline-block leading-3 [color:#FDA4AF]">
                LOSS / BREACH
              </span>
              <div className="flex gap-1">
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-loss" />
                <div className="grow basis-[0%] h-[18px] rounded-xs [background-color:#FDA4AF]" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-[#F43F5E24] border border-solid border-[#F43F5E6B]" />
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                Drawdowns &amp; urgent blocks
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-surface bg-origin-border border-t-2 [border-top-color:#F59E0B] border-l border-b border-b-[#F59E0B6B] border-r border-solid border-x-[#F59E0B6B]" style={{ backgroundImage: 'linear-gradient(in oklab 180deg, #F59E0B24 0%, #12141800 68%)' }}>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] font-bold tracking-wide inline-block leading-3 text-warn-text">
                WARN / PARTIAL
              </span>
              <div className="flex gap-1">
                <div className="grow basis-[0%] h-[18px] rounded-xs [background-color:#F59E0B]" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-warn-text" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-[#F59E0B24] border border-solid border-[#F59E0B6B]" />
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                Paused feeds &amp; partial sync
              </span>
            </div>
            <div className="flex flex-col grow basis-[0%] min-w-[0px] p-3 rounded-md gap-2 bg-bg-surface bg-origin-border border-t-2 border-t-cb-pos border-l border-b border-b-[#EA580C73] border-r border-solid border-x-[#EA580C73]" style={{ backgroundImage: 'linear-gradient(in oklab 180deg, #2563EB29 0%, #12141800 68%)' }}>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] font-bold tracking-wide inline-block leading-3 text-cb-neg">
                COLORBLIND PAIR
              </span>
              <div className="flex gap-1">
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-cb-pos" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-cb-neg" />
                <div className="grow basis-[0%] h-[18px] rounded-xs bg-[#2563EB29] border border-solid border-[#EA580C73]" />
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs leading-[15px] inline-block text-text-secondary">
                Alt blue/orange chart mode
              </span>
            </div>
          </div>
        </div>
        <div className="flex gap-4">
          <div className="flex flex-col grow-[1.35] basis-[0%] min-w-[0px] py-[18px] px-5 rounded-md gap-3 bg-bg-surface border border-solid border-border-subtle">
            <div className="flex items-center justify-between">
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
                3. Typography Scale (Inter + JetBrains Mono)
              </span>
              <StatusBadge variant="neutral" label="EXACT PIXEL SCALE" compact={true} />
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Display KPI
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  24px · Bold · -0.02em · 30px
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[22px] font-bold [line-height:24px] inline-block text-text-primary">
                +₹1,24,850.50
              </span>
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Page Title
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  24px · Bold · -0.02em · 30px
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[20px] font-bold [line-height:24px] inline-block text-text-primary">
                Home — Live Money
              </span>
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Section Heading
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  18px · Bold · 24px
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[16px] font-bold [line-height:24px] inline-block text-text-primary">
                Active Broker Accounts
              </span>
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Card Title
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  15px · SemiBold · 20px
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[14px] font-semibold [line-height:24px] inline-block text-text-primary">
                Dhan · F&amp;O — NIFTY
              </span>
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Body / Explainer
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  13px · Regular · 19px
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-primary text-base/relaxed">
                Free margin stays untouched above ₹4.65L.
              </span>
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Table Number
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  12px · Medium · Tabular
                </span>
              </div>
              <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] font-medium inline-block text-text-primary text-sm/relaxed">
                ₹24,482.35 · 09:42:18 IST
              </span>
            </div>
            <div className="flex items-center pb-2 gap-[14px] border-b border-b-solid [border-bottom-color:var(--color-border-row)]">
              <div className="flex flex-col w-[180px] shrink-0 gap-px">
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs font-bold inline-block leading-[14px] text-text-secondary">
                  Micro Label
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  11px · SemiBold · +0.06em
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] font-semibold inline-block text-text-primary text-xs/relaxed">
                PRE-MARKET FUNDS SYNCED · TOP-20 QUEUE READY
              </span>
            </div>
          </div>
          <div className="flex flex-col grow basis-[0%] min-w-[0px] gap-4">
            <div className="flex flex-col py-[18px] px-5 rounded-md gap-[10px] bg-bg-surface-raised border border-solid [border-color:var(--color-border-strong)]">
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
                OpenType Ligatures &amp; Tabular Numerals
              </span>
              <div className="flex flex-col py-[10px] px-3 rounded-sm gap-[6px] [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[16px] font-bold inline-block [line-height:20px] text-profit-text">
                  +₹1,24,850.50
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[16px] font-bold inline-block [line-height:20px] [color:var(--color-loss-text)]">
                  -₹0,18,400.00
                </span>
                <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-muted">
                  Decimal points lock vertically with tnum enabled — numbers never jitter on live updates.
                </span>
              </div>
              <div className="flex justify-between py-2 px-3 rounded-sm bg-bg-elevated border border-solid border-border-subtle">
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] font-semibold inline-block text-info-text text-base/tight">
                  0 vs O · 1 vs l · -&gt; &gt;= &lt;= == !=
                </span>
                <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] inline-block leading-3 text-text-muted">
                  calt · zero
                </span>
              </div>
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] inline-block text-text-secondary text-xs/tight">
                Inter enables cv02, cv03, cv04, cv11 and tabular numerals for crisp 1/4/6/9 readability at 11–13px density.
              </span>
            </div>
            <div className="flex flex-col py-[18px] px-5 rounded-md gap-[10px] bg-bg-surface border border-solid border-border-subtle">
              <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-md font-bold inline-block leading-[18px] text-text-primary">
                4. Strict 5-Step Radii &amp; 4px Spacing Scale
              </span>
              <div className="flex gap-[10px]">
                <div className="flex flex-col items-center grow basis-[0%] py-[10px] px-[6px] rounded-md gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="w-8 h-[22px] rounded-xs shrink-0 bg-info-tint border border-solid border-info-border" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-text-primary">
                    4px
                  </span>
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                    Tags
                  </span>
                </div>
                <div className="flex flex-col items-center grow basis-[0%] py-[10px] px-[6px] rounded-md gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="w-8 h-[22px] rounded-sm shrink-0 bg-info-tint border border-solid border-info-border" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-text-primary">
                    6px
                  </span>
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                    Inputs
                  </span>
                </div>
                <div className="flex flex-col items-center grow basis-[0%] py-[10px] px-[6px] rounded-md gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="w-8 h-[22px] rounded-md shrink-0 bg-info-tint border border-solid border-info-border" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-text-primary">
                    8px
                  </span>
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                    Cards
                  </span>
                </div>
                <div className="flex flex-col items-center grow basis-[0%] py-[10px] px-[6px] rounded-md gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="w-8 h-[22px] rounded-lg shrink-0 bg-info-tint border border-solid border-info-border" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-text-primary">
                    12px
                  </span>
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                    Modals
                  </span>
                </div>
                <div className="flex flex-col items-center grow basis-[0%] py-[10px] px-[6px] rounded-md gap-[5px] bg-bg-elevated border border-solid border-border-subtle">
                  <div className="w-8 h-[22px] rounded-[calc(infinity*1px)] shrink-0 bg-info-tint border border-solid border-info-border" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[10px] font-bold inline-block leading-3 text-text-primary">
                    9999px
                  </span>
                  <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-[10px] inline-block leading-3 text-text-muted">
                    Pills
                  </span>
                </div>
              </div>
              <div className="flex justify-between pt-[6px]">
                <div className="flex flex-col items-center gap-1">
                  <div className="rounded-xs shrink-0 [background-color:var(--color-paper-bright)] size-2" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    4px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-4 h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    8px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-6 h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    12px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-8 h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    16px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-[40px] h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    20px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-[48px] h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    24px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-header h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    28px
                  </span>
                </div>
                <div className="flex flex-col items-center gap-1">
                  <div className="w-rail h-2 rounded-xs shrink-0 [background-color:var(--color-paper-bright)]" />
                  <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-[9px] inline-block leading-3 text-text-muted">
                    32px
                  </span>
                </div>
              </div>
            </div>
          </div>
        </div>
        <div className="flex gap-4">
          <div className="flex flex-col grow basis-[0%] py-4 px-5 rounded-md gap-2 bg-bg-surface-raised border-t-2 [border-top-color:var(--color-profit)] border-l border-b [border-bottom-color:var(--color-border-strong)] border-r border-solid border-x-border-strong">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] font-bold inline-block text-profit-text text-base/tight">
              Primary Decision Info (High Contrast)
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-sm leading-[18px] inline-block text-text-body">
              Live P&amp;L, Emergency Stop, 50:50 Cash Cushion, active broker slot, readiness verdicts, and pending approvals use raised surfaces, top semantic accents, bold tabular numerals, and Titanium white text (#F3F5F8).
            </span>
          </div>
          <div className="flex flex-col grow basis-[0%] py-4 px-5 rounded-md gap-2 bg-bg-surface border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] font-bold inline-block text-text-secondary text-base/tight">
              Secondary Context Info (Calm &amp; Quiet)
            </span>
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-sm leading-[18px] inline-block text-text-muted">
              Timestamps, keyboard keycaps, helper captions, option Greeks clusters, and historical footnotes stay quiet in #A0A8B8 / #6E7788 so urgent numbers never compete for attention during live sessions.
            </span>
          </div>
          <div className="flex flex-col grow basis-[0%] py-4 px-5 rounded-md gap-2 [background-color:var(--color-bg-chrome)] border border-solid border-border-subtle">
            <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] font-bold inline-block text-info-text text-base/tight">
              3-Breakpoint Layout Contract
            </span>
            <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs leading-[18px] inline-block text-text-secondary">
              Desktop 1440px (24px pad · 220px rail) · Tablet 768px (20px · 64px rail) · Mobile 390px (12px · 4-tab nav)
            </span>
          </div>
        </div>
        <div className="flex items-center justify-between pt-3 border-t border-t-solid border-t-border-subtle">
          <span className="font-['Inter',system-ui] font-features-['tnum','cv02','cv03','cv04','cv11'] text-xs inline-block leading-[14px] text-text-muted">
            TrueFill Design System · 00.1 · Plain-English Dark Operator Grammar
          </span>
          <span className="font-['JetBrains_Mono',system-ui] font-features-['tnum','calt','zero'] text-xs inline-block leading-[14px] text-text-muted">
            93 Tokens · Strict 5-Step Radii · Zero Jargon
          </span>
        </div>
      </div>
    </div>
  );
}
