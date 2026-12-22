-- 002: every user's streak numbers, worked out in one place.
-- /api/stats reads one row of this view; /api/leaderboard reads the opted-in rows.
--
-- "today" is each user's own today (their timezone). Days after it are ignored.
-- Streak runs use "gaps and islands": inside a run of consecutive days, day - row_number()
-- stays the same, so grouping by it gives one row per run.
-- The lateral joins run per user, so `where user_id = $1` only touches that user's check-ins.

create view user_streaks as
select
  u.id                                                       as user_id,
  t.today,
  coalesce(r.current_streak, 0)                              as current_streak,
  coalesce(r.best_streak, 0)                                 as best_streak,
  coalesce(r.total_days, 0)                                  as total_days,
  coalesce(r.days_logged30, 0)                               as days_logged30,
  round(coalesce(r.days_logged30, 0) * 100.0 / 30)::int      as consistency,
  r.last_logged
from users u
cross join lateral (select (now() at time zone u.timezone)::date as today) t
cross join lateral (
  select
    max(len) filter (where last_day >= t.today - 1)          as current_streak,
    max(len)                                                 as best_streak,
    sum(len)::int                                            as total_days,
    sum(in30)::int                                           as days_logged30,
    max(last_day)                                            as last_logged
  from (
    select max(day) as last_day,
           count(*)::int as len,
           count(*) filter (where day > t.today - 30) as in30
      from (
        select day, day - (row_number() over (order by day))::int as grp
          from checkins c
         where c.user_id = u.id and c.day <= t.today
      ) d
     group by grp
  ) runs
) r;
