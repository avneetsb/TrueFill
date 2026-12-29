export default function SegmentedControl({
  items = ['Daily', 'Weekly', 'Monthly', 'Yearly'],
  activeIndex = 2,
  hoveredIndex = -1,
  size = 'md', style,
}: {
  items?: string[];
  activeIndex?: number;
  hoveredIndex?: number;
  size?: 'sm' | 'md';
} & { style?: React.CSSProperties }) {
  const pad = size === 'sm' ? '4px 10px' : '6px 12px';
  const fs = size === 'sm' ? 11 : 12;
  return (
    <div layer-name="Segmented control" style={{ display: 'flex', alignItems: 'center', gap: 2, padding: 3, borderRadius: 6, backgroundColor: 'var(--color-bg-chrome)', border: '1px solid var(--color-border-subtle)', width: 'fit-content', flexShrink: 0, ...style }}>
      {items.map((label, idx) => {
        const active = idx === activeIndex;
        const hovered = !active && idx === hoveredIndex;
        return (
          <div key={`${label}-${idx}`} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', padding: pad, borderRadius: 4, backgroundColor: active ? 'var(--color-info-tint)' : hovered ? 'var(--color-bg-hover)' : 'transparent', border: `1px solid ${active ? 'var(--color-info-border)' : 'transparent'}` }}>
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: fs, fontWeight: active ? 700 : 500, lineHeight: '14px', color: active ? 'var(--color-info-text)' : hovered ? 'var(--color-text-primary)' : 'var(--color-text-secondary)', whiteSpace: 'nowrap' }}>{label}</span>
          </div>
        );
      })}
    </div>
  );
}
