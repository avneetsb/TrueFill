export default function DateRangePicker({
  label = 'Date Range (IST)',
  rangeText = '01 Nov — 30 Nov 2026',
  activePreset = '30d',
  open = false,
  showHolidayDots = true, style,
}: {
  label?: string;
  rangeText?: string;
  activePreset?: 'today' | '7d' | '30d' | 'fy' | 'custom';
  open?: boolean;
  showHolidayDots?: boolean;
} & { style?: React.CSSProperties }) {
  const presets = [
    { id: 'today', label: 'Today' },
    { id: '7d', label: '7D' },
    { id: '30d', label: '30D' },
    { id: 'fy', label: 'FY 25-26' },
  ];
  const weeks = [
    ['', '', '', '', '', '', '1'],
    ['2', '3', '4', '5', '6', '7', '8'],
    ['9', '10', '11', '12', '13', '14', '15'],
    ['16', '17', '18', '19', '20', '21', '22'],
    ['23', '24', '25', '26', '27', '28', '29'],
  ];
  const holidays = ['5', '24'];
  return (
    <div layer-name="Date range picker" style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0, ...style }}>
      {label && <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>{label}</span>}
      <div layer-name="Date picker trigger" style={{ display: 'flex', alignItems: 'center', gap: 8, height: 34, padding: '0 10px', borderRadius: 6, backgroundColor: 'var(--color-bg-elevated)', border: `1px solid ${open ? 'var(--color-border-focus)' : 'var(--color-border-subtle)'}`, boxShadow: open ? '0 0 0 2px rgba(59,130,246,0.25)' : 'none', width: 'fit-content' }}>
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
          <rect x="2" y="3.5" width="12" height="10.5" rx="2" stroke="#93C5FD" strokeWidth="1.4" />
          <path d="M2 6.8H14M5.5 2V4.5M10.5 2V4.5" stroke="#93C5FD" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
        <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-primary)', whiteSpace: 'nowrap' }}>{rangeText}</span>
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none"><path d="M4 6L8 10L12 6" stroke="#A0A8B8" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" /></svg>
      </div>
      {open && (
        <div layer-name="Date picker popover" style={{ display: 'flex', flexDirection: 'row', width: 344, borderRadius: 12, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-strong)', overflow: 'hidden' }}>
          <div style={{ display: 'flex', flexDirection: 'column', width: 92, padding: 10, gap: 4, backgroundColor: 'var(--color-bg-chrome)', borderRight: '1px solid var(--color-border-subtle)' }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 700, color: 'var(--color-text-muted)', letterSpacing: '0.06em', padding: '2px 6px' }}>PRESETS</span>
            {presets.map((p) => {
              const active = p.id === activePreset;
              return (
                <div key={p.id} style={{ padding: '6px 8px', borderRadius: 6, backgroundColor: active ? 'var(--color-info-tint)' : 'transparent', border: `1px solid ${active ? 'var(--color-info-border)' : 'transparent'}` }}>
                  <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: active ? 700 : 500, color: active ? 'var(--color-info-text)' : 'var(--color-text-secondary)' }}>{p.label}</span>
                </div>
              );
            })}
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', flex: 1, padding: 12, gap: 8 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 700, color: 'var(--color-text-primary)' }}>November 2026</span>
              <div style={{ display: 'flex', gap: 4 }}>
                <div style={{ width: 22, height: 22, borderRadius: 6, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}><svg width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M7.5 2.5L4 6L7.5 9.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg></div>
                <div style={{ width: 22, height: 22, borderRadius: 6, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}><svg width="10" height="10" viewBox="0 0 12 12" fill="none"><path d="M4.5 2.5L8 6L4.5 9.5" stroke="#A0A8B8" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" /></svg></div>
              </div>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between' }}>
              {['M', 'T', 'W', 'T', 'F', 'S', 'S'].map((d, i) => (<div key={i} style={{ width: 28, display: 'flex', justifyContent: 'center' }}><span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)' }}>{d}</span></div>))}
            </div>
            {weeks.map((wk, wi) => (
              <div key={wi} style={{ display: 'flex', justifyContent: 'space-between' }}>
                {wk.map((day, di) => {
                  const num = Number(day);
                  const isEdge = day === '9' || day === '26';
                  const inBand = num > 9 && num < 26;
                  const isHol = showHolidayDots && holidays.includes(day);
                  return (
                    <div key={di} style={{ width: 28, height: 26, display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', borderRadius: isEdge ? 6 : 4, backgroundColor: isEdge ? 'var(--color-paper)' : inBand ? 'var(--color-info-tint)' : 'transparent', border: day === '18' ? '1px solid var(--color-border-focus)' : '1px solid transparent', gap: 1 }}>
                      <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 11, fontWeight: isEdge ? 700 : 500, color: !day ? 'transparent' : isEdge ? '#FFFFFF' : di >= 5 ? 'var(--color-text-muted)' : 'var(--color-text-body)', lineHeight: '12px' }}>{day || '0'}</span>
                      {isHol && <div style={{ width: 4, height: 4, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />}
                    </div>
                  );
                })}
              </div>
            ))}
            {showHolidayDots && (
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, paddingTop: 6, borderTop: '1px solid var(--color-border-row)' }}>
                <div style={{ width: 5, height: 5, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />
                <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>Exchange holiday (excluded from gaps)</span>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
