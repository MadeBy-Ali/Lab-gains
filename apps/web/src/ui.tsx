import { useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from 'react';

const reduceMotion = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** A number that eases to its new value instead of jumping. */
export function AnimatedNumber({ value, format = n => Math.round(n).toLocaleString('en-US'), duration = 550 }:
  { value: number; format?: (n: number) => string; duration?: number }) {
  const [shown, setShown] = useState(value);
  const current = useRef(value);
  useEffect(() => {
    if (reduceMotion()) { current.current = value; setShown(value); return; }
    const from = current.current, start = performance.now();
    let raf = 0;
    const tick = (t: number) => {
      const k = Math.min(1, (t - start) / duration), e = 1 - Math.pow(1 - k, 3);
      current.current = from + (value - from) * e; setShown(current.current);
      if (k < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [value, duration]);
  return <>{format(shown)}</>;
}

/** Pill-style single choice with a sliding highlight. */
export function Segmented<T extends string | number>({ label, value, options, onChange, small }:
  { label: string; value: T; options: { value: T; label: ReactNode }[]; onChange: (v: T) => void; small?: boolean }) {
  const i = Math.max(0, options.findIndex(o => o.value === value));
  return (
    <div className={'seg' + (small ? ' small' : '')} role="radiogroup" aria-label={label}
      style={{ '--n': options.length, '--i': i } as CSSProperties}>
      {options.map(o => (
        <button key={String(o.value)} type="button" role="radio" aria-checked={o.value === value} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** A number you can type or slide. Typing is free-form; the value commits when it's in range, and clamps on blur. */
export function NumberField({ label, value, onChange, min, max, step = 1, unit, decimals = 0, hint }:
  { label: string; value: number; onChange: (v: number) => void; min: number; max: number; step?: number; unit: string; decimals?: number; hint?: ReactNode }) {
  const id = useId();
  const fmt = (v: number) => v.toFixed(decimals).replace(/\.0+$/, '');
  const [text, setText] = useState(fmt(value));
  const focused = useRef(false);
  useEffect(() => { if (!focused.current) setText(fmt(value)); }, [value]); // eslint-disable-line react-hooks/exhaustive-deps
  const parse = (raw: string) => Number(raw.replace(',', '.'));
  const pct = ((clamp(value, min, max) - min) / (max - min)) * 100;
  return (
    <div className="field">
      <div className="field-top">
        <label htmlFor={id}>{label}</label>
        <div className="num">
          <input id={id} inputMode="decimal" autoComplete="off" value={text}
            onFocus={e => { focused.current = true; e.target.select(); }}
            onChange={e => { setText(e.target.value); const v = parse(e.target.value); if (e.target.value.trim() && Number.isFinite(v) && v >= min && v <= max) onChange(v); }}
            onBlur={e => { focused.current = false; const raw = e.target.value; const v = parse(raw); const next = Number.isFinite(v) && raw.trim() ? clamp(v, min, max) : value; onChange(next); setText(fmt(next)); }}
            onKeyDown={e => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); }} />
          <span className="unit">{unit}</span>
        </div>
      </div>
      <input type="range" min={min} max={max} step={step} value={clamp(value, min, max)} aria-label={label}
        style={{ '--p': pct + '%' } as CSSProperties} onChange={e => onChange(Number(e.target.value))} />
      {hint && <p className="hint">{hint}</p>}
    </div>
  );
}
