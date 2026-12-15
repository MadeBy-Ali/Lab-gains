-- 001: accounts, sessions, saved calculator inputs and the daily log.
-- Usernames and emails are stored lowercase (the checks enforce it), so plain `text` + unique is enough.

create table users (
  id                  uuid primary key default gen_random_uuid(),
  username            text not null unique check (username ~ '^[a-z0-9_]{3,20}$'),
  display_name        text not null check (char_length(display_name) between 1 and 40),
  email               text unique check (email = lower(email)),   -- optional, only for password recovery
  password_hash       text,                                         -- null for Google-only accounts (phase 3)
  google_sub          text unique,                                  -- Google account id (phase 3)
  timezone            text not null default 'Asia/Jakarta',         -- decides where "today" starts for streaks
  show_on_leaderboard boolean not null default false,               -- opt-in (phase 4)
  created_at          timestamptz not null default now()
);

create table sessions (
  -- sha256 (hex) of the random token in the cookie. The raw token is never stored,
  -- so a leaked database can't be used to sign in as anyone.
  id          text primary key,
  user_id     uuid not null references users(id) on delete cascade,
  created_at  timestamptz not null default now(),
  expires_at  timestamptz not null
);
create index sessions_user_id_idx on sessions(user_id);
create index sessions_expires_at_idx on sessions(expires_at);

-- the calculator inputs a signed-in user saved
create table profiles (
  user_id     uuid primary key references users(id) on delete cascade,
  sex         text not null check (sex in ('male', 'female')),
  age         int  not null check (age between 15 and 80),
  weight_kg   double precision not null check (weight_kg between 35 and 200),
  height_cm   int  not null check (height_cm between 130 and 220),
  activity    int  not null check (activity between 0 and 4),
  experience  text not null check (experience in ('beginner', 'intermediate', 'advanced')),
  pace        double precision not null check (pace between 0 and 1),
  goal_kg     double precision not null check (goal_kg between 1 and 20),
  meals       int  not null check (meals between 2 and 6),
  units       text not null default 'metric' check (units in ('metric', 'imperial')),
  updated_at  timestamptz not null default now()
);

-- one row per user per day. Body numbers are private info, never ranked.
create table checkins (
  user_id     uuid not null references users(id) on delete cascade,
  day         date not null,
  weight_kg   double precision check (weight_kg between 35 and 200),
  calories    int check (calories between 0 and 15000),
  protein_g   int check (protein_g between 0 and 1000),
  note        text check (char_length(note) <= 280),
  created_at  timestamptz not null default now(),
  updated_at  timestamptz not null default now(),
  primary key (user_id, day)
);
