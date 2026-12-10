import { useEffect, useMemo, useState } from 'react';
import { calculate, normalizeInput, type CalcInput, type Experience } from '@gains/core';

export type Units = 'metric' | 'imperial';
export interface CalcState extends CalcInput { units: Units }

const KEY = 'gains:calc:v1';
const EXP: readonly Experience[] = ['beginner', 'intermediate', 'advanced'];
const DEFAULTS: CalcState = { ...normalizeInput({}), units: 'metric' };

/** A shared link carries the inputs in the hash: #u=m&s=m&a=26&w=62&h=170&r=2&e=1&p=50&g=5&m=4 */
function fromHash(): Partial<CalcState> | null {
  const p = new URLSearchParams(location.hash.slice(1));
  if (!p.has('w')) return null;
  const n = (k: string) => (p.has(k) ? Number(p.get(k)) : undefined);
  const pace = n('p');
  return {
    units: p.get('u') === 'i' ? 'imperial' : 'metric',
    sex: p.get('s') === 'f' ? 'female' : 'male',
    age: n('a'), weightKg: n('w'), heightCm: n('h'), activity: n('r'),
    experience: EXP[n('e') ?? 1], pace: pace === undefined ? undefined : pace / 100,
    goalKg: n('g'), meals: n('m'),
  };
}

export function toHash(s: CalcState): string {
  const p = new URLSearchParams({
    u: s.units === 'imperial' ? 'i' : 'm', s: s.sex === 'female' ? 'f' : 'm', a: String(s.age), w: String(s.weightKg),
    h: String(s.heightCm), r: String(s.activity), e: String(EXP.indexOf(s.experience)), p: String(Math.round(s.pace * 100)),
    g: String(s.goalKg), m: String(s.meals),
  });
  return '#' + p.toString();
}

function load(): CalcState {
  let stored: Partial<CalcState> | null = null;
  try { stored = JSON.parse(localStorage.getItem(KEY) || 'null'); } catch { /* private mode or junk: use defaults */ }
  const src = fromHash() ?? stored ?? {};
  return { ...normalizeInput(src), units: src.units === 'imperial' ? 'imperial' : 'metric' };
}

export function useCalcState() {
  const [state, setState] = useState<CalcState>(load);
  const set = (patch: Partial<CalcState>) =>
    setState(s => ({ ...normalizeInput({ ...s, ...patch }), units: patch.units ?? s.units }));

  useEffect(() => {
    try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* storage unavailable: nothing to persist */ }
  }, [state]);

  // a shared link pasted into an already-open tab only changes the hash, without a reload
  useEffect(() => {
    const onHash = () => { const h = fromHash(); if (h) setState({ ...normalizeInput(h), units: h.units === 'imperial' ? 'imperial' : 'metric' }); };
    addEventListener('hashchange', onHash);
    return () => removeEventListener('hashchange', onHash);
  }, []);

  const result = useMemo(() => calculate(state), [state]);
  const reset = () => { setState(DEFAULTS); history.replaceState(null, '', location.pathname + location.search); };
  return { state, set, result, reset };
}
