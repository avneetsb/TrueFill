export default function AppButton({
  variant = 'primary',
  size = 'md',
  state = 'default',
  label = 'Apply Filter',
  shortcut = '',
  icon = 'none', style,
}: {
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'success' | 'subtle';
  size?: 'sm' | 'md' | 'lg';
  state?: 'default' | 'hover' | 'active' | 'focus' | 'loading' | 'disabled';
  label?: string;
  shortcut?: string;
  icon?: 'none' | 'refresh' | 'download' | 'plus' | 'filter' | 'stop' | 'check' | 'search';
} & { style?: React.CSSProperties }) {
  const palette: Record<string, { bg: string; hover: string; active: string; border: string; fg: string }> = {
    primary: { bg: 'var(--color-paper)', hover: '#2563EB', active: '#1E40AF', border: 'var(--color-paper-bright)', fg: '#FFFFFF' },
    secondary: { bg: 'var(--color-bg-elevated)', hover: 'var(--color-bg-hover)', active: 'var(--color-bg-active)', border: 'var(--color-border-strong)', fg: 'var(--color-text-primary)' },
    ghost: { bg: 'transparent', hover: 'var(--color-bg-hover)', active: 'var(--color-bg-active)', border: 'transparent', fg: 'var(--color-text-secondary)' },
    danger: { bg: 'var(--color-live)', hover: 'var(--color-live-bright)', active: '#9F1239', border: '#FB7185', fg: '#FFFFFF' },
    success: { bg: '#047857', hover: '#059669', active: '#065F46', border: 'var(--color-profit)', fg: '#FFFFFF' },
    subtle: { bg: 'var(--color-info-tint)', hover: 'rgba(29,78,216,0.26)', active: 'rgba(29,78,216,0.34)', border: 'var(--color-info-border)', fg: 'var(--color-info-text)' },
  };
  const p = palette[variant] ?? palette.primary;
  const padMap = { sm: '5px 10px', md: '7px 14px', lg: '10px 18px' };
  const hMap = { sm: 28, md: 34, lg: 40 };
  const fsMap = { sm: 11, md: 12, lg: 13 };
  const bg = state === 'hover' ? p.hover : state === 'active' ? p.active : state === 'disabled' ? 'var(--color-bg-elevated)' : p.bg;
  const fg = state === 'disabled' ? 'var(--color-text-disabled)' : p.fg;
  const border = state === 'focus' ? '#60A5FA' : state === 'disabled' ? 'var(--color-border-subtle)' : p.border;
  const shadow = state === 'focus' ? '0 0 0 2px rgba(59,130,246,0.35)' : 'none';
  return (
    <div
      layer-name={`Button ${label}`}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 6,
        height: hMap[size],
        padding: padMap[size],
        backgroundColor: bg,
        border: `1px solid ${border}`,
        borderRadius: 6,
        boxShadow: shadow,
        opacity: state === 'disabled' ? 0.65 : state === 'loading' ? 0.88 : 1,
        flexShrink: 0, ...style,
      }}
    >
      {state === 'loading' ? (
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
          <circle cx="8" cy="8" r="6" stroke={fg} strokeWidth="2" opacity="0.25" />
          <path d="M8 2A6 6 0 0 1 14 8" stroke={fg} strokeWidth="2" strokeLinecap="round" />
        </svg>
      ) : icon !== 'none' ? (
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
          {icon === 'refresh' && <path d="M13 8A5 5 0 1 1 11.5 4.4M13 2.5V5.5H10" stroke={fg} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />}
          {icon === 'download' && <path d="M8 2.5V10.5M5 7.5L8 10.5L11 7.5M3 13H13" stroke={fg} strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />}
          {icon === 'plus' && <path d="M8 3V13M3 8H13" stroke={fg} strokeWidth="1.7" strokeLinecap="round" />}
          {icon === 'filter' && <path d="M2.5 3.5H13.5L9.5 8.2V12.5L6.5 11V8.2L2.5 3.5Z" stroke={fg} strokeWidth="1.4" strokeLinejoin="round" />}
          {icon === 'stop' && <path d="M8 2V7.5M4.6 4.1C3.3 5 2.5 6.4 2.5 8C2.5 11 5 13.5 8 13.5C11 13.5 13.5 11 13.5 8C13.5 6.4 12.7 5 11.4 4.1" stroke={fg} strokeWidth="1.6" strokeLinecap="round" />}
          {icon === 'check' && <path d="M3 8.5L6.2 11.7L13 4.5" stroke={fg} strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />}
          {icon === 'search' && <><circle cx="7" cy="7" r="4.2" stroke={fg} strokeWidth="1.5" /><path d="M10.2 10.2L13.5 13.5" stroke={fg} strokeWidth="1.5" strokeLinecap="round" /></>}
        </svg>
      ) : null}
      <span
        style={{
          fontFamily: 'Inter',
          fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1',
          fontSize: fsMap[size],
          fontWeight: 600,
          lineHeight: '14px',
          color: fg,
          whiteSpace: 'nowrap',
        }}
      >
        {state === 'loading' ? `${label}…` : label}
      </span>
      {shortcut && (
        <div
          style={{
            padding: '1px 5px',
            borderRadius: 4,
            backgroundColor: variant === 'secondary' || variant === 'ghost' ? 'var(--color-bg-chrome)' : 'rgba(255,255,255,0.16)',
            border: '1px solid rgba(255,255,255,0.18)',
          }}
        >
          <span
            style={{
              fontFamily: 'JetBrains Mono',
              fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1',
              fontSize: 10,
              fontWeight: 600,
              lineHeight: '12px',
              color: fg,
            }}
          >
            {shortcut}
          </span>
        </div>
      )}
    </div>
  );
}
