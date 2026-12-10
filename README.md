# Gains

A bulking calculator and daily tracker, with a leaderboard that rewards consistency, never body numbers.
Part of the [limvoid](https://limvoid.com) Lab. Planned home: `gains.limvoid.com`.

## Layout

```
packages/core   pure, tested logic shared by the app and the API (bulking formulas; later, streaks)
apps/web        the website (React + Vite + TypeScript)
apps/api        the backend (planned: Node + Fastify + Postgres)
```

## Run it

```bash
npm install
npm run dev        # http://localhost:4180
npm test           # formula tests
npm run typecheck
npm run build      # production files in apps/web/dist
```

## How the numbers work

- Maintenance: Mifflin-St Jeor resting energy × activity factor.
- Surplus: a range per training age (beginner 300–500, intermediate 200–350, advanced 100–250 kcal); the pace slider picks a point inside it.
- Macros: protein 2.0 g/kg, fat 0.9 g/kg, carbohydrates fill the rest.
- Timeline: typical monthly lean-mass rates as a share of body weight.

Estimates for healthy adults. Not medical advice.

## Roadmap

1. Calculator ✅
2. Accounts (username + password, optional email for recovery) and the daily log
3. Google sign-in
4. Streaks, badges and the consistency leaderboard
5. Privacy page, data export and account deletion
6. Deploy to the VPS (Docker, Caddy, `gains.limvoid.com`)
