import { describe, expect, it } from 'vitest';
import { bmr, calculate, normalizeInput, kgToLb, lbToKg, cmToFtIn, ftInToCm } from './calc.ts';

const base = { sex: 'male', age: 26, weightKg: 62, heightCm: 170, activity: 2, experience: 'intermediate', pace: 0.5, goalKg: 5, meals: 4 } as const;

describe('bmr (Mifflin-St Jeor)', () => {
  it('matches the formula by hand for a man', () => {
    // 10*62 + 6.25*170 - 5*26 + 5 = 620 + 1062.5 - 130 + 5
    expect(bmr('male', 62, 170, 26)).toBe(1557.5);
  });
  it('uses -161 for a woman', () => {
    expect(bmr('female', 62, 170, 26)).toBe(1391.5);
  });
});

describe('calculate', () => {
  const r = calculate(base);

  it('scales BMR by the activity factor for maintenance', () => {
    expect(r.bmr).toBe(1558);
    expect(r.tdee).toBe(Math.round(1557.5 * 1.55)); // 2414
  });

  it('picks the middle of the intermediate surplus at pace 0.5, rounded to 5', () => {
    expect(r.surplusRange).toEqual([200, 350]);
    expect(r.surplus).toBe(275);
    expect(r.target).toBe(r.tdee + 275);
  });

  it('spans the whole range from pace 0 to pace 1', () => {
    expect(calculate({ ...base, pace: 0 }).surplus).toBe(200);
    expect(calculate({ ...base, pace: 1 }).surplus).toBe(350);
    expect(calculate({ ...base, experience: 'beginner', pace: 1 }).surplus).toBe(500);
    expect(calculate({ ...base, experience: 'advanced', pace: 0 }).surplus).toBe(100);
  });

  it('sets protein and fat per kg, carbs fill the rest', () => {
    expect(r.macros.proteinG).toBe(124);
    expect(r.macros.fatG).toBe(56);
    const carbs = Math.round((r.target - 124 * 4 - 56 * 9) / 4);
    expect(r.macros.carbsG).toBe(carbs);
    // the three macros land within a few kcal of the target (grams are rounded)
    const total = r.macros.proteinKcal + r.macros.fatKcal + r.macros.carbsKcal;
    expect(Math.abs(total - r.target)).toBeLessThanOrEqual(4);
  });

  it('never returns negative carbs', () => {
    const tiny = calculate({ ...base, weightKg: 200, heightCm: 130, age: 80, sex: 'female', activity: 0, experience: 'advanced', pace: 0 });
    expect(tiny.macros.carbsG).toBeGreaterThanOrEqual(0);
  });

  it('estimates lean mass per month from body weight and training age', () => {
    expect(r.monthlyLeanKg).toEqual([0.31, 0.62]);
  });

  it('turns the goal into a [fastest, slowest] month range', () => {
    expect(r.monthsToGoal[0]).toBeCloseTo(5 / 0.62, 1);
    expect(r.monthsToGoal[1]).toBeCloseTo(5 / 0.31, 1);
    expect(r.monthsToGoal[0]).toBeLessThan(r.monthsToGoal[1]);
  });

  it('gives a scale-weight estimate per week from the surplus', () => {
    expect(r.weeklyGainKg).toBe(0.25); // 275 * 7 / 7700
  });

  it('splits the day across meals', () => {
    expect(r.perMeal.kcal).toBe(Math.round(r.target / 4));
    expect(calculate({ ...base, meals: 3 }).perMeal.proteinG).toBe(Math.round(124 / 3));
  });
});

describe('normalizeInput', () => {
  it('clamps values from forms or shared links into safe ranges', () => {
    const n = normalizeInput({ age: 3, weightKg: 9999, heightCm: -5, activity: 42, pace: 7, goalKg: 0, meals: 50 });
    expect(n.age).toBe(15);
    expect(n.weightKg).toBe(200);
    expect(n.heightCm).toBe(130);
    expect(n.activity).toBe(4);
    expect(n.pace).toBe(1);
    expect(n.goalKg).toBe(1);
    expect(n.meals).toBe(6);
  });
  it('falls back to defaults for junk', () => {
    const n = normalizeInput({ sex: 'robot' as never, experience: 'wizard' as never, age: Number.NaN });
    expect(n.sex).toBe('male');
    expect(n.experience).toBe('intermediate');
    expect(n.age).toBe(26);
  });
});

describe('units', () => {
  it('round-trips kg and lb', () => {
    expect(lbToKg(kgToLb(62))).toBeCloseTo(62, 10);
    expect(kgToLb(100)).toBeCloseTo(220.46, 2);
  });
  it('converts cm to feet and inches and back', () => {
    expect(cmToFtIn(170)).toEqual({ ft: 5, inch: 7 });
    expect(ftInToCm(5, 7)).toBeCloseTo(170.18, 2);
  });
});
