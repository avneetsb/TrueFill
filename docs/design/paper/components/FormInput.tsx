export default function FormInput({
  kind = 'text',
  state = 'default',
  label = 'Daily Loss Limit',
  value = '',
  placeholder = 'Enter amount…',
  prefix = '',
  suffix = '',
  helperText = '',
  errorText = '',
  width = 280, style,
}: {
  kind?: 'text' | 'rupee' | 'search' | 'phone_code' | 'textarea';
  state?: 'default' | 'hover' | 'focus' | 'filled' | 'error' | 'warn' | 'disabled';
  label?: string;
  value?: string;
  placeholder?: string;
  prefix?: string;
  suffix?: string;
  helperText?: string;
  errorText?: string;
  width?: number;
} & { style?: React.CSSProperties }) {
  const borderCol =
    state === 'focus' ? 'var(--color-border-focus)' :
    state === 'error' ? 'var(--color-loss)' :
    state === 'warn' ? 'var(--color-warn)' :
    state === 'hover' ? 'var(--color-border-strong)' :
    'var(--color-border-subtle)';
  const shadow =
    state === 'focus' ? '0 0 0 2px rgba(59,130,246,0.28)' :
    state === 'error' ? '0 0 0 2px rgba(244,63,94,0.20)' :
    'none';
  const showValue = value || (state === 'filled' ? '₹25,000' : '');
  const isMono = kind === 'rupee' || kind === 'phone_code';

  if (kind === 'phone_code') {
    const digits = (value || '4829').padEnd(6, '·').slice(0, 6).split('');
    return (
      <div layer-name="Input phone code" style={{ display: 'flex', flexDirection: 'column', gap: 6, width, flexShrink: 0, ...style }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
          <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-info-text)', letterSpacing: '0.02em' }}>
            {label || '6-Digit Phone Code (Authenticator App)'}
          </span>
          <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)' }}>
            21s left
          </span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          {digits.map((d, i) => {
            const active = i === 4 && state !== 'error' && state !== 'disabled';
            return (
              <div key={i} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flex: 1, height: 40, borderRadius: 6, backgroundColor: 'var(--color-bg-chrome)', border: `1px solid ${state === 'error' ? 'var(--color-loss)' : active ? 'var(--color-border-focus)' : 'var(--color-border-strong)'}`, boxShadow: active ? '0 0 0 2px rgba(59,130,246,0.28)' : 'none' }}>
                <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 16, fontWeight: 700, color: d === '·' ? 'var(--color-text-disabled)' : 'var(--color-text-primary)' }}>{d}</span>
              </div>
            );
          })}
        </div>
        <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: state === 'error' ? 'var(--color-loss-text)' : 'var(--color-text-muted)', lineHeight: '14px' }}>
          {state === 'error' ? (errorText || 'Code did not match. Wait for the next 30s code.') : (helperText || 'Offline 30s rolling code · Never SMS OTP')}
        </span>
      </div>
    );
  }

  return (
    <div layer-name={`Input ${label}`} style={{ display: 'flex', flexDirection: 'column', gap: 5, width, flexShrink: 0, opacity: state === 'disabled' ? 0.6 : 1, ...style }}>
      {label && <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, fontWeight: 600, color: 'var(--color-text-secondary)', lineHeight: '14px' }}>{label}</span>}
      <div style={{ display: 'flex', alignItems: kind === 'textarea' ? 'flex-start' : 'center', gap: 8, height: kind === 'textarea' ? 68 : 34, padding: kind === 'textarea' ? '8px 10px' : '0 10px', borderRadius: 6, backgroundColor: state === 'disabled' ? 'var(--color-bg-surface)' : 'var(--color-bg-chrome)', border: `1px solid ${borderCol}`, boxShadow: shadow }}>
        {kind === 'search' && (
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" style={{ flexShrink: 0 }}>
            <circle cx="7" cy="7" r="4.2" stroke="#6E7788" strokeWidth="1.5" />
            <path d="M10.2 10.2L13.5 13.5" stroke="#6E7788" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        )}
        {(prefix || kind === 'rupee') && <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 12, fontWeight: 600, color: 'var(--color-text-muted)' }}>{prefix || '₹'}</span>}
        <span style={{ fontFamily: isMono ? 'JetBrains Mono' : 'Inter', fontFeatureSettings: isMono ? '"tnum" 1, "calt" 1, "zero" 1' : '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 12, fontWeight: showValue ? 500 : 400, color: showValue ? 'var(--color-text-primary)' : 'var(--color-text-muted)', flex: 1, minWidth: 0, lineHeight: '16px', whiteSpace: kind === 'textarea' ? 'normal' : 'nowrap' }}>
          {showValue || placeholder}
        </span>
        {suffix && <span style={{ fontFamily: 'JetBrains Mono', fontFeatureSettings: '"tnum" 1, "calt" 1, "zero" 1', fontSize: 10, fontWeight: 600, color: 'var(--color-text-muted)', padding: '2px 5px', borderRadius: 4, backgroundColor: 'var(--color-bg-elevated)', border: '1px solid var(--color-border-subtle)' }}>{suffix}</span>}
      </div>
      {(errorText || helperText) && <span style={{ fontFamily: 'Inter', fontFeatureSettings: '"tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1', fontSize: 11, color: state === 'error' ? 'var(--color-loss-text)' : state === 'warn' ? 'var(--color-warn-text)' : 'var(--color-text-muted)', lineHeight: '14px' }}>{state === 'error' ? (errorText || helperText) : helperText}</span>}
    </div>
  );
}
