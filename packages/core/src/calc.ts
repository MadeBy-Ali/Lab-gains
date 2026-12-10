// The bulking math. Pure functions, no UI, no I/O, so the web app and the API share one tested source of truth.
//
// Energy:   BMR by Mifflin-St Jeor, maintenance (TDEE) = BMR x activity factor.
// Surplus:  a range per training age; the "pace" slider picks a point inside it.
// Macros:   protein 2.0 g/kg, fat 0.9 g/kg, carbohydrates fill the remaining calories.
// Progress: lean-mass rates per month as a % of body weight by training age (common coaching ranges).
// Everything here is an estimate for healthy adults, not medical advice.

export type Sex = 'male' | 'female';
export type Experience = 'beginner' | 'intermediate' | 'advanced';

export const ACTIVITY = [
  { key: 'sedentary', label: 'Mostly seated', factor: 1.2, hint: 'Little or no exercise' },
  { key: 'light', label: 'Lightly active', factor: 1.375, hint: 'Training 1–3 days a week' },
  { key: 'moderate', label: 'Moderately active', factor: 1.55, hint: 'Training 3–5 days a week' },
  { key: 'very', label: 'Very active', factor: 1.725, hint: 'Hard training 6–7 days a week' },
  { key: 'athlete', label: 'Athlete', factor: 1.9, hint: 'Twice a day, or a physical job plus training' },
] as const;

export const EXPERIENCE: Record<Experience, {
  label: string; hint: string; surplus: readonly [number, number]; leanPctPerMonth: readonly [number, number]; why: string;
}> = {
  beginner: {
    label: 'Beginner', hint: 'Under a year of consistent training',
    surplus: [300, 500], leanPctPerMonth: [1.0, 1.5],
    why: 'New lifters build muscle fastest, so a larger surplus is put to good use.',
  },
  intermediate: {
    label: 'Intermediate', hint: '1–3 years of consistent training',
    surplus: [200, 350], leanPctPerMonth: [0.5, 1.0],
    why: 'Gains slow after the first year. A moderate surplus feeds growth without much extra fat.',
  },
  advanced: {
    label: 'Advanced', hint: '3+ years of consistent training',
    surplus: [100, 250], leanPctPerMonth: [0.25, 0.5],
    why: 'Close to your potential, muscle comes slowly. A small surplus keeps fat gain in check.',
  },
};

export const PROTEIN_G_PER_KG = 2.0;
export const FAT_G_PER_KG = 0.9;
/** Rough energy in one kilogram of body tissue gained, used for a scale-weight estimate. */
export const KCAL_PER_KG_GAIN = 7700;

export const LIMITS = {
  age: [15, 80],
  weightKg: [35, 200],
  heightCm: [130, 220],
  goalKg: [1, 20],
  meals: [2, 6],
} as const;

export interface CalcInput {
  sex: Sex;
  age: number;
  weightKg: number;
  heightCm: number;
  /** Index into ACTIVITY (0–4). */
  activity: number;
  experience: Experience;
  /** 0 = gentlest surplus in the range, 1 = the top of the range. */
  pace: number;
  /** Lean mass the user wants to add, in kg (drives the timeline). */
  goalKg: number;
  /** Meals per day (drives the per-meal split). */
  meals: number;
}

export interface CalcResult {
  bmr: number;
  tdee: number;
  surplus: number;
  surplusRange: readonly [number, number];
  target: number;
  macros: {
    proteinG: number; fatG: number; carbsG: number;
    proteinKcal: number; fatKcal: number; carbsKcal: number;
  };
  /** Upper-bound scale gain from the surplus alone, kg per week. */
  weeklyGainKg: number;
  /** Lean mass per month, kg, [low, high]. */
  monthlyLeanKg: readonly [number, number];
  /** Months to reach goalKg of lean mass, [fastest, slowest]. */
  monthsToGoal: readonly [number, number];
  perMeal: { kcal: number; proteinG: number; carbsG: number; fatG: number };
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const round = (v: number, step = 1) => Math.round(v / step) * step;
const round2 = (v: number) => Math.round(v * 100) / 100;

/** Basal metabolic rate, Mifflin-St Jeor. */
export function bmr(sex: Sex, weightKg: number, heightCm: number, age: number): number {
  return 10 * weightKg + 6.25 * heightCm - 5 * age + (sex === 'male' ? 5 : -161);
}

/** Clamp and sanitise anything that came from a form, storage or a shared link. */
export function normalizeInput(input: Partial<CalcInput>): CalcInput {
  const num = (v: unknown, fallback: number) => (typeof v === 'number' && Number.isFinite(v) ? v : fallback);
  const exp: Experience = input.experience === 'beginner' || input.experience === 'advanced' ? input.experience : 'intermediate';
  return {
    sex: input.sex === 'female' ? 'female' : 'male',
    age: round(clamp(num(input.age, 26), ...LIMITS.age)),
    weightKg: round(clamp(num(input.weightKg, 62), ...LIMITS.weightKg), 0.1),
    heightCm: round(clamp(num(input.heightCm, 170), ...LIMITS.heightCm)),
    activity: round(clamp(num(input.activity, 2), 0, ACTIVITY.length - 1)),
    experience: exp,
    pace: clamp(num(input.pace, 0.5), 0, 1),
    goalKg: round(clamp(num(input.goalKg, 5), ...LIMITS.goalKg), 0.5),
    meals: round(clamp(num(input.meals, 4), ...LIMITS.meals)),
  };
}

export function calculate(raw: Partial<CalcInput>): CalcResult {
  const i = normalizeInput(raw);
  const exp = EXPERIENCE[i.experience];
  const factor = ACTIVITY[i.activity]?.factor ?? 1.55;

  const b = bmr(i.sex, i.weightKg, i.heightCm, i.age);
  const tdee = Math.round(b * factor);
  const [lo, hi] = exp.surplus;
  const surplus = round(lo + (hi - lo) * i.pace, 5);
  const target = tdee + surplus;

  const proteinG = Math.round(PROTEIN_G_PER_KG * i.weightKg);
  const fatG = Math.round(FAT_G_PER_KG * i.weightKg);
  const proteinKcal = proteinG * 4;
  const fatKcal = fatG * 9;
  const carbsG = Math.max(0, Math.round((target - proteinKcal - fatKcal) / 4));
  const carbsKcal = carbsG * 4;

  const monthlyLeanKg = [
    round2((i.weightKg * exp.leanPctPerMonth[0]) / 100),
    round2((i.weightKg * exp.leanPctPerMonth[1]) / 100),
  ] as const;
  const monthsToGoal = [
    Math.round((i.goalKg / monthlyLeanKg[1]) * 10) / 10,
    Math.round((i.goalKg / monthlyLeanKg[0]) * 10) / 10,
  ] as const;

  return {
    bmr: Math.round(b),
    tdee,
    surplus,
    surplusRange: exp.surplus,
    target,
    macros: { proteinG, fatG, carbsG, proteinKcal, fatKcal, carbsKcal },
    weeklyGainKg: round2((surplus * 7) / KCAL_PER_KG_GAIN),
    monthlyLeanKg,
    monthsToGoal,
    perMeal: {
      kcal: Math.round(target / i.meals),
      proteinG: Math.round(proteinG / i.meals),
      carbsG: Math.round(carbsG / i.meals),
      fatG: Math.round(fatG / i.meals),
    },
  };
}

/* ---------- units ---------- */
export const KG_PER_LB = 0.45359237;
export const kgToLb = (kg: number) => kg / KG_PER_LB;
export const lbToKg = (lb: number) => lb * KG_PER_LB;
export function cmToFtIn(cm: number): { ft: number; inch: number } {
  const totalIn = Math.round(cm / 2.54);
  return { ft: Math.floor(totalIn / 12), inch: totalIn % 12 };
}
export const ftInToCm = (ft: number, inch: number) => (ft * 12 + inch) * 2.54;
