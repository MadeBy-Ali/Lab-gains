import { useState, type CSSProperties } from 'react';
import { ACTIVITY, EXPERIENCE, LIMITS, cmToFtIn, ftInToCm, kgToLb, lbToKg, type Experience } from '@gains/core';
import { useCalcState, toHash } from './useCalcState.ts';
import { AnimatedNumber, NumberField, Segmented } from './ui.tsx';
import { MacroRing } from './MacroRing.tsx';

const kcal = (n: number) => Math.round(n).toLocaleString('en-US');
const months = (m: number) => (m >= 24 ? `${(m / 12).toFixed(1).replace(/\.0$/, '')} years` : `${Math.round(m)} months`);
const paceName = (p: number) => (p < 0.34 ? 'Gentle' : p < 0.67 ? 'Steady' : 'Fast');

export function App() {
  const { state: s, set, result: r, reset } = useCalcState();
  const imperial = s.units === 'imperial';
  const exp = EXPERIENCE[s.experience];
  const [copied, setCopied] = useState(false);

  const share = async () => {
    const url = location.origin + location.pathname + toHash(s);
    history.replaceState(null, '', toHash(s));
    try { await navigator.clipboard.writeText(url); setCopied(true); setTimeout(() => setCopied(false), 1800); } catch { /* the link is still in the address bar */ }
  };

  const { macros: m } = r;
  const macroTotal = m.proteinKcal + m.carbsKcal + m.fatKcal || 1;
  const fast = r.monthsToGoal[0], slow = r.monthsToGoal[1];
  const scaleMax = Math.max(12, Math.ceil((slow * 1.15) / 6) * 6);
  const ft = cmToFtIn(s.heightCm);

  return (
    <div className="page">
      <div className="bg" aria-hidden="true">
        <svg className="bg-ring" viewBox="0 0 200 200" fill="none">
          {[92, 74, 56, 38].map(rr => <circle key={rr} cx="100" cy="100" r={rr} strokeDasharray={rr === 74 ? '2 6' : undefined} />)}
          {Array.from({ length: 24 }, (_, k) => {
            const a = (k / 24) * Math.PI * 2;
            return <line key={k} x1={100 + Math.cos(a) * 92} y1={100 + Math.sin(a) * 92} x2={100 + Math.cos(a) * 98} y2={100 + Math.sin(a) * 98} />;
          })}
        </svg>
      </div>

      <header className="top wrap">
        <a className="brand" href="https://limvoid.com">limvoid <span>lab</span></a>
        <span className="crumb">01 · Gains</span>
      </header>

      <main className="wrap">
        <section className="intro">
          <p className="eyebrow">Bulking calculator</p>
          <h1>Eat for growth, <em>not guesswork.</em></h1>
          <p className="lede">Find your maintenance, choose a sensible surplus for your training age, and see what a realistic bulk looks like. Everything updates as you go.</p>
        </section>

        <div className="grid">
          {/* ---------------- inputs ---------------- */}
          <section className="card inputs" aria-label="Your details">
            <div className="sec-head"><h2>About you</h2>
              <Segmented small label="Units" value={s.units} onChange={u => set({ units: u })}
                options={[{ value: 'metric', label: 'kg · cm' }, { value: 'imperial', label: 'lb · ft' }]} />
            </div>

            <Segmented label="Sex" value={s.sex} onChange={v => set({ sex: v })}
              options={[{ value: 'male', label: 'Male' }, { value: 'female', label: 'Female' }]} />

            <NumberField label="Age" unit="years" value={s.age} min={LIMITS.age[0]} max={LIMITS.age[1]} onChange={v => set({ age: v })} />

            {imperial ? (
              <NumberField label="Weight" unit="lb" value={Math.round(kgToLb(s.weightKg))}
                min={Math.ceil(kgToLb(LIMITS.weightKg[0]))} max={Math.floor(kgToLb(LIMITS.weightKg[1]))}
                onChange={v => set({ weightKg: lbToKg(v) })} />
            ) : (
              <NumberField label="Weight" unit="kg" decimals={1} step={0.5} value={s.weightKg}
                min={LIMITS.weightKg[0]} max={LIMITS.weightKg[1]} onChange={v => set({ weightKg: v })} />
            )}

            {imperial ? (
              <NumberField label="Height" unit="in" value={Math.round(s.heightCm / 2.54)}
                min={Math.ceil(LIMITS.heightCm[0] / 2.54)} max={Math.floor(LIMITS.heightCm[1] / 2.54)}
                onChange={v => set({ heightCm: ftInToCm(0, v) })}
                hint={<>That’s {ft.ft}′ {ft.inch}″</>} />
            ) : (
              <NumberField label="Height" unit="cm" value={s.heightCm}
                min={LIMITS.heightCm[0]} max={LIMITS.heightCm[1]} onChange={v => set({ heightCm: v })} />
            )}

            <div className="sec-head"><h2>How you train</h2></div>
            <div className="acts" role="radiogroup" aria-label="Activity level">
              {ACTIVITY.map((a, i) => (
                <button key={a.key} type="button" role="radio" aria-checked={s.activity === i}
                  className={'act' + (s.activity === i ? ' on' : '')} onClick={() => set({ activity: i })}>
                  <span className="act-name">{a.label}</span>
                  <span className="act-hint">{a.hint}</span>
                  <span className="act-x">×{a.factor}</span>
                </button>
              ))}
            </div>

            <Segmented label="Training experience" value={s.experience} onChange={(v: Experience) => set({ experience: v })}
              options={(['beginner', 'intermediate', 'advanced'] as const).map(e => ({ value: e, label: EXPERIENCE[e].label }))} />
            <p className="hint">{exp.hint}</p>

            <div className="sec-head"><h2>Your plan</h2></div>
            <div className="field">
              <div className="field-top">
                <label htmlFor="pace">Pace</label>
                <span className="pace-val"><b>{paceName(s.pace)}</b> · +{r.surplus} kcal</span>
              </div>
              <input id="pace" type="range" min={0} max={1} step={0.01} value={s.pace}
                style={{ '--p': s.pace * 100 + '%' } as CSSProperties} onChange={e => set({ pace: Number(e.target.value) })} />
              <div className="scale"><span>+{r.surplusRange[0]}</span><span>+{r.surplusRange[1]} kcal</span></div>
            </div>

            <NumberField label="Lean mass to add" unit="kg" decimals={1} step={0.5} value={s.goalKg}
              min={LIMITS.goalKg[0]} max={LIMITS.goalKg[1]} onChange={v => set({ goalKg: v })} />
          </section>

          {/* ---------------- results ---------------- */}
          <section className="results" aria-label="Your plan" aria-live="polite">
            <div className="card hero">
              <MacroRing target={r.target} maintenance={r.tdee} proteinKcal={m.proteinKcal} carbsKcal={m.carbsKcal} fatKcal={m.fatKcal} />
              <div className="hero-side">
                <p className="eyebrow">Daily target</p>
                <p className="big"><AnimatedNumber value={r.target} /><span> kcal</span></p>
                <div className="sum">
                  <div><span>Maintenance</span><b><AnimatedNumber value={r.tdee} /></b></div>
                  <div className="plus">+</div>
                  <div><span>Surplus</span><b>+<AnimatedNumber value={r.surplus} /></b></div>
                </div>
                <div className="chips">
                  <span className="chip">BMR {kcal(r.bmr)} kcal</span>
                  <span className="chip">≈ {imperial ? (r.weeklyGainKg / 0.4536).toFixed(2) + ' lb' : r.weeklyGainKg.toFixed(2) + ' kg'} a week on the scale</span>
                </div>
              </div>
            </div>

            <div className="card why">
              <p><b>Why +{r.surplusRange[0]}–{r.surplusRange[1]} kcal for {exp.label.toLowerCase()} lifters?</b> {exp.why}</p>
            </div>

            <div className="card macros">
              <div className="sec-head"><h2>Macros</h2>
                <Segmented small label="Meals a day" value={s.meals} onChange={v => set({ meals: v })}
                  options={[3, 4, 5, 6].map(n => ({ value: n, label: `${n} meals` }))} />
              </div>
              <div className="macro-bar" aria-hidden="true">
                <i className="pro" style={{ flexGrow: m.proteinKcal / macroTotal }} />
                <i className="carb" style={{ flexGrow: m.carbsKcal / macroTotal }} />
                <i className="fat" style={{ flexGrow: m.fatKcal / macroTotal }} />
              </div>
              <div className="macro-grid">
                {([
                  ['pro', 'Protein', m.proteinG, m.proteinKcal, r.perMeal.proteinG, '2.0 g per kg of body weight'],
                  ['carb', 'Carbohydrates', m.carbsG, m.carbsKcal, r.perMeal.carbsG, 'The rest of the day’s energy'],
                  ['fat', 'Fat', m.fatG, m.fatKcal, r.perMeal.fatG, '0.9 g per kg of body weight'],
                ] as const).map(([k, name, g, kc, per, note]) => (
                  <div key={k} className={'macro ' + k}>
                    <span className="macro-name"><i />{name}</span>
                    <span className="macro-g"><AnimatedNumber value={g} />g</span>
                    <span className="macro-sub">{kcal(kc)} kcal · {Math.round((kc / macroTotal) * 100)}%</span>
                    <span className="macro-meal">≈ {per}g per meal</span>
                    <span className="macro-note">{note}</span>
                  </div>
                ))}
              </div>
              <p className="per-meal">Each of your {s.meals} meals: about <b>{kcal(r.perMeal.kcal)} kcal</b>, {r.perMeal.proteinG}g protein.</p>
            </div>

            <div className="card timeline">
              <div className="sec-head"><h2>Timeline</h2></div>
              <p className="tl-head">
                <b>{months(fast)} – {months(slow)}</b> to add {s.goalKg} kg of lean mass
              </p>
              <div className="tl-bar">
                <i style={{ left: (fast / scaleMax) * 100 + '%', width: (Math.min(slow, scaleMax) - fast) / scaleMax * 100 + '%' }} />
              </div>
              <div className="scale"><span>Now</span><span>{months(scaleMax / 2)}</span><span>{months(scaleMax)}</span></div>
              <p className="hint">At your level, expect roughly {r.monthlyLeanKg[0]}–{r.monthlyLeanKg[1]} kg of lean mass a month with steady training. Real progress slows the longer you train.</p>
            </div>

            <div className="actions">
              <button type="button" className="btn" onClick={share}>{copied ? 'Link copied' : 'Copy link to this plan'}</button>
              <button type="button" className="btn ghost" onClick={reset}>Reset</button>
            </div>

            <div className="card soon">
              <p className="eyebrow">Coming next</p>
              <p>A daily log to track your weight and calories, streaks that reward showing up, and a leaderboard for consistency, never for body numbers.</p>
            </div>
          </section>
        </div>

        <section className="notes">
          <h2>How it works</h2>
          <ul>
            <li><b>Maintenance</b> uses the Mifflin-St Jeor equation for resting energy, multiplied by your activity level.</li>
            <li><b>Surplus</b> comes from a range for your training age. The pace slider picks a point inside it.</li>
            <li><b>Macros</b> set protein at 2.0 g/kg and fat at 0.9 g/kg. Carbohydrates fill the rest.</li>
            <li><b>Timeline</b> uses typical monthly lean-mass rates as a share of body weight. Treat it as a rough guide.</li>
          </ul>
          <p className="fine">Estimates for healthy adults. Not medical advice. If you have a health condition, are pregnant, or have a history of disordered eating, talk to a professional first.</p>
        </section>
      </main>

      <footer className="wrap foot"><span>Gains · part of the <a href="https://limvoid.com">limvoid</a> lab</span><span>Free to use</span></footer>

      <div className="mini" aria-hidden="true">
        <span><b>{kcal(r.target)}</b> kcal</span>
        <span className="mini-m"><i className="pro" />{m.proteinG}g <i className="carb" />{m.carbsG}g <i className="fat" />{m.fatG}g</span>
      </div>
    </div>
  );
}
