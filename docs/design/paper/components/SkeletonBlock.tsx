export default function SkeletonBlock({
  variant = 'kpi_row',
  label = 'Loading live broker snapshots…',
  rows = 3, style,
}: {
  variant?: 'kpi_row' | 'chart' | 'table' | 'card' | 'partial_inline';
  label?: string;
  rows?: number;
} & { style?: React.CSSProperties }) {
  if (variant === 'partial_inline') {
    return (
      <div layer-name="Partial inline skeleton" style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 10px', borderRadius: 6, backgroundColor: 'var(--color-warn-tint)', border: '1px dashed var(--color-warn-border)', ...style }}>
        <div style={{ width: 6, height: 6, borderRadius: 9999, backgroundColor: 'var(--color-warn)' }} />
        <div style={{ width: 72, height: 9, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-warn-text)', whiteSpace: 'nowrap' }}>{label || 'Syncing 3rd broker…'}</span>
      </div>
    );
  }
  return (
    <div layer-name={`Skeleton ${variant}`} style={{ display: 'flex', flexDirection: 'column', width: '100%', padding: '14px 16px', gap: 12, borderRadius: 8, backgroundColor: 'var(--color-bg-surface)', border: '1px solid var(--color-border-subtle)', ...style }}>
      {label && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <div style={{ width: 8, height: 8, borderRadius: 9999, backgroundColor: 'var(--color-paper-bright)' }} />
            <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-secondary)' }}>{label}</span>
          </div>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, color: 'var(--color-text-muted)' }}>Layout reserved · 0 jump</span>
        </div>
      )}
      {variant === 'kpi_row' && (
        <div style={{ display: 'flex', gap: 12 }}>
          {[0, 1, 2, 3].map((i) => (
            <div key={i} style={{ display: 'flex', flexDirection: 'column', flex: 1, padding: 12, gap: 8, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-row)' }}>
              <div style={{ width: '56%', height: 9, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
              <div style={{ width: '44%', height: 20, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
              <div style={{ width: '78%', height: 8, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
            </div>
          ))}
        </div>
      )}
      {variant === 'chart' && (
        <div style={{ display: 'flex', flexDirection: 'column', padding: 12, gap: 8, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)' }}>
          <div style={{ display: 'flex', alignItems: 'flex-end', gap: 10, height: 88 }}>
            {[36, 52, 44, 68, 60, 80, 56, 72, 64, 84, 74, 62].map((h, i) => (<div key={i} style={{ flex: 1, height: h, borderRadius: 4, backgroundColor: i % 3 === 0 ? 'var(--color-bg-active)' : 'var(--color-border-subtle)' }} />))}
          </div>
          <div style={{ width: '100%', height: 6, borderRadius: 4, backgroundColor: 'var(--color-border-row)' }} />
        </div>
      )}
      {variant === 'table' && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <div style={{ width: '100%', height: 26, borderRadius: 6, backgroundColor: 'var(--color-bg-surface-raised)' }} />
          {Array.from({ length: Math.max(1, rows) }).map((_, i) => (
            <div key={i} style={{ display: 'flex', gap: 10, padding: '8px 10px', borderRadius: 6, backgroundColor: i % 2 === 0 ? 'var(--color-bg-elevated)' : 'var(--color-bg-chrome)' }}>
              <div style={{ width: '28%', height: 10, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
              <div style={{ width: '20%', height: 10, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
              <div style={{ width: '18%', height: 10, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
              <div style={{ flex: 1, height: 10, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
            </div>
          ))}
        </div>
      )}
      {variant === 'card' && (
        <div style={{ display: 'flex', flexDirection: 'column', padding: 12, gap: 8, borderRadius: 8, backgroundColor: 'var(--color-bg-elevated)' }}>
          <div style={{ width: '64%', height: 12, borderRadius: 4, backgroundColor: 'var(--color-bg-active)' }} />
          <div style={{ width: '92%', height: 9, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
          <div style={{ width: '76%', height: 9, borderRadius: 4, backgroundColor: 'var(--color-border-subtle)' }} />
        </div>
      )}
    </div>
  );
}
