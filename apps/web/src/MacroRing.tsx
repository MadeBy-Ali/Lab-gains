import { AnimatedNumber } from './ui.tsx';

const R = 92, C = 2 * Math.PI * R, GAP = 5;

/** The day's calories as a ring, split into protein, carbohydrates and fat. */
export function MacroRing({ target, maintenance, proteinKcal, carbsKcal, fatKcal }:
  { target: number; maintenance: number; proteinKcal: number; carbsKcal: number; fatKcal: number }) {
  const above = maintenance > 0 ? ((target - maintenance) / maintenance) * 100 : 0;
  const total = proteinKcal + carbsKcal + fatKcal || 1;
  const parts = [
    { key: 'pro', kcal: proteinKcal },
    { key: 'carb', kcal: carbsKcal },
    { key: 'fat', kcal: fatKcal },
  ];
  let offset = 0;
  return (
    <div className="ring">
      <svg viewBox="0 0 220 220" role="img" aria-label={`${target} kilocalories a day`}>
        <circle className="ring-track" cx="110" cy="110" r={R} />
        {parts.map(p => {
          const len = Math.max(0, (p.kcal / total) * C - GAP);
          const el = (
            <circle key={p.key} className={'ring-arc ' + p.key} cx="110" cy="110" r={R}
              strokeDasharray={`${len} ${C - len}`} strokeDashoffset={-offset} />
          );
          offset += (p.kcal / total) * C;
          return el;
        })}
      </svg>
      <div className="ring-center">
        <span className="ring-num">+<AnimatedNumber value={above} format={n => n.toFixed(1)} />%</span>
        <span className="ring-unit">above maintenance</span>
      </div>
    </div>
  );
}
