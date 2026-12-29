export default function SelectDropdown({
  label = 'Group By',
  selectedLabel = 'Broker (Segment-Locked)',
  placeholder = 'Choose option…',
  state = 'default',
  showSearch = false,
  showScrollbar = true,
  width = 240,
  options = [
    { label: 'Broker (Segment-Locked)', meta: '3 active', selected: true, hovered: false },
    { label: 'Strategy Name', meta: '12 tested', selected: false, hovered: true },
    { label: 'Symbol / Instrument', meta: '42 tracked', selected: false, hovered: false },
    { label: 'Market Mood', meta: '5 moods', selected: false, hovered: false },
    { label: 'Day of Week', meta: 'Mon–Fri', selected: false, hovered: false },
  ], style,
}: {
  label?: string;
  selectedLabel?: string;
  placeholder?: string;
  state?: 'default' | 'hover' | 'open' | 'disabled';
  showSearch?: boolean;
  showScrollbar?: boolean;
  width?: number;
  options?: { label: string; meta?: string; selected?: boolean; hovered?: boolean }[];
} & { style?: React.CSSProperties }) {
  const isOpen = state === 'open';
  const borderCol = isOpen ? 'var(--color-border-focus)' : state === 'hover' ? 'var(--color-border-strong)' : 'var(--color-border-subtle)';
  return (
    <div layer-name={`Dropdown ${label}`} style={{ display: 'flex', flexDirection: 'column', gap: 5, width, flexShrink: 0, opacity: state === 'disabled' ? 0.55 : 1, ...style }}>
      {label && <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>{label}</span>}
      <div layer-name="Dropdown trigger" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, height: 34, padding: '0 10px', borderRadius: 6, backgroundColor: state === 'hover' ? 'var(--color-bg-hover)' : 'var(--color-bg-elevated)', border: `1px solid ${borderCol}`, boxShadow: isOpen ? '0 0 0 2px rgba(59,130,246,0.25)' : 'none' }}>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 500, color: selectedLabel ? 'var(--color-text-primary)' : 'var(--color-text-muted)', whiteSpace: 'nowrap' }}>{selectedLabel || placeholder}</span>
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
          {isOpen ? <path d="M4 10L8 6L12 10" stroke="#93C5FD" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" /> : <path d="M4 6L8 10L12 6" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />}
        </svg>
      </div>
      {isOpen && (
        <div layer-name="Dropdown menu popover" style={{ display: 'flex', flexDirection: 'column', borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-strong)', overflow: 'hidden' }}>
          {showSearch && (
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, padding: '7px 10px', backgroundColor: 'var(--color-bg-chrome)', borderBottom: '1px solid var(--color-border-subtle)' }}>
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><circle cx="7" cy="7" r="4.2" stroke="#6E7788" strokeWidth="1.5" /><path d="M10.2 10.2L13.5 13.5" stroke="#6E7788" strokeWidth="1.5" strokeLinecap="round" /></svg>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: 'var(--color-text-muted)' }}>Type to filter…</span>
            </div>
          )}
          <div style={{ display: 'flex', flexDirection: 'row', width: '100%' }}>
            <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minWidth: 0, padding: 4, gap: 2 }}>
              {options.map((opt, idx) => (
                <div key={`${opt.label}-${idx}`} style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, padding: '6px 8px', borderRadius: 6, backgroundColor: opt.selected ? 'var(--color-info-tint)' : opt.hovered ? 'var(--color-bg-hover)' : 'transparent' }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
                    {opt.selected ? <svg width="12" height="12" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}><path d="M3 8.5L6.2 11.7L13 4.5" stroke="#60A5FA" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg> : <div style={{ width: 12, height: 12, flexShrink: 0 }} />}
                    <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: opt.selected ? 600 : 400, color: opt.selected || opt.hovered ? 'var(--color-text-primary)' : 'var(--color-text-body)', whiteSpace: 'nowrap' }}>{opt.label}</span>
                  </div>
                  {opt.meta && <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)', whiteSpace: 'nowrap' }}>{opt.meta}</span>}
                </div>
              ))}
            </div>
            {showScrollbar && (
              <div style={{ display: 'flex', flexDirection: 'column', width: 6, padding: '6px 1px', backgroundColor: 'var(--color-scrollbar-track)', borderLeft: '1px solid var(--color-border-row)', flexShrink: 0 }}>
                <div style={{ width: 4, height: 52, borderRadius: 9999, backgroundColor: 'var(--color-scrollbar-thumb)' }} />
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
