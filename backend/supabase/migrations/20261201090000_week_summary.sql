-- The scoreboard and Weekly Review figures in Postgres, counted as the engines' week_summary
-- (Rust) / Review.weekSummary (Kotlin) do and pinned by the same fixtures/review scenarios.
-- Receipts are built on this counting: it lives in the backend so nobody can fake their figures
-- (ADR 0004).
--
-- These run as the caller (row-level security applies): from a client they only ever see the
-- caller's own rows. A function that shows one account's figures to another must be security
-- definer and decide itself what may be shown.

-- The start of local date `d` in time zone `tz` (a skipped midnight maps to the first instant
-- after it, as in the engines).
create function cloister.local_day_start(tz text, d date) returns timestamptz
language sql stable
set search_path = ''
as $$ select d::timestamp at time zone tz $$;

-- Every Deep Session known around `[from_at, to_at)`: deep Blocks, and deep Slots of the saved or
-- Schedule-filled Day Plans of the local dates from the day before `from_at` to `to_at`. Plain
-- Blocks and plain Slots don't count. Sorted by start then id, a session id counts once
-- (engine: deep_sessions).
create function cloister.deep_sessions(uid uuid, from_at timestamptz, to_at timestamptz)
returns table (id text, starts_at timestamptz, ends_at timestamptz, depth_rating int)
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(uid) as tz),
  plans as (
    select coalesce((select p.slots from public.day_plans p where p.user_id = uid and p.date = g.d),
                    cloister.schedule_plan(uid, g.d)->'slots') as slots
    from z,
         lateral (select ((from_at at time zone z.tz)::date - 1 + n) as d
                  from generate_series(0, (to_at at time zone z.tz)::date
                                          - (from_at at time zone z.tz)::date + 1) n) g
  ),
  sessions as (
    select b.id, b.starts_at, b.ends_at, b.depth_rating::int as depth_rating
    from public.blocks b where b.user_id = uid and b.deep
    union all
    select s.id, s.starts_at, s.ends_at, s.depth_rating
    from plans, cloister.slots_of(plans.slots) s where s.deep
  )
  select x.id, x.starts_at, x.ends_at, x.depth_rating
  from (select s.*, lag(s.id) over (order by s.starts_at, s.id collate "C") as prev
        from sessions s) x
  where x.prev is distinct from x.id
  order by x.starts_at, x.id collate "C"
$$;

-- Deep minutes worked on local date `d`, counted up to `t_at`: each Deep Session's whole minutes
-- inside that day (a session over midnight splits across the two days). The figure a Receipt
-- shows as deep minutes done; the scoreboard's deep_minutes_by_day for that date.
create function cloister.deep_minutes_on(uid uuid, d date, t_at timestamptz) returns int
language sql stable
set search_path = ''
as $$
  select coalesce(sum(greatest(0, floor(extract(epoch from
           least(s.ends_at, b.to_at, t_at) - greatest(s.starts_at, b.from_at)) / 60)))::int, 0)
  from (select cloister.local_day_start(tz, d) as from_at,
               cloister.local_day_start(tz, d + 1) as to_at
        from (select cloister.user_time_zone(uid) as tz) z) b,
       cloister.deep_sessions(uid, b.from_at, b.to_at) s
$$;

-- Whether the ritual of local date `d` lapsed by `t_at` with no completion (a Missed Ritual):
-- it became due, nothing completed it, and the next Workday Start after it has come.
create function cloister.is_missed_ritual(uid uuid, d date, t_at timestamptz) returns boolean
language sql stable
set search_path = ''
as $$
  select coalesce((
    select r.due <= t_at
           and not exists (select 1 from public.rituals x where x.user_id = uid and x.date = d)
           and cloister.next_workday_start(uid, r.due) <= t_at
    from (select cloister.ritual_due_at(uid, d, t_at) as due) r
    where r.due is not null), false)
$$;

-- The scoreboard for the ISO week (local) holding `t_at`, counting time up to `t_at`, in the
-- fixtures/review JSON form.
create function cloister.week_summary(uid uuid, t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(uid) as tz),
  w as (
    select z.tz, l.d - (extract(isodow from l.d)::int - 1) as monday
    from z, lateral (select (t_at at time zone z.tz)::date as d) l
  ),
  b as (
    select cloister.local_day_start(w.tz, w.monday) as week_from,
           cloister.local_day_start(w.tz, w.monday + 7) as week_to
    from w
  ),
  days as (
    select n, w.monday + n as d,
           cloister.local_day_start(w.tz, w.monday + n) as from_at,
           cloister.local_day_start(w.tz, w.monday + n + 1) as to_at
    from w, generate_series(0, 6) n
  ),
  sessions as (select s.* from b, cloister.deep_sessions(uid, b.week_from, b.week_to) s),
  by_day as (
    select days.n, coalesce((
      select sum(greatest(0, floor(extract(epoch from
               least(s.ends_at, days.to_at, t_at) - greatest(s.starts_at, days.from_at)) / 60)))
      from sessions s), 0)::int as minutes
    from days
  ),
  trend as (
    select s.depth_rating, s.starts_at, s.id
    from cloister.deep_sessions(uid, t_at - interval '30 days', t_at) s
    where s.starts_at between t_at - interval '30 days' and t_at and s.depth_rating is not null
    order by s.starts_at desc, s.id collate "C" desc
    limit 10
  )
  select jsonb_build_object(
    'week_start', to_char(w.monday, 'YYYY-MM-DD'),
    'target_hours', cloister.weekly_target_at(uid, t_at),
    'next_week_target_hours', cloister.weekly_target_at(uid, b.week_to),
    'deep_minutes_by_day', (select jsonb_agg(minutes order by n) from by_day),
    'deep_minutes', (select sum(minutes) from by_day),
    'depth_trend', coalesce((select jsonb_agg(depth_rating order by starts_at, id collate "C")
                             from trend), '[]'::jsonb),
    'missed_rituals', coalesce((select jsonb_agg(to_char(days.d, 'YYYY-MM-DD') order by days.n)
                                from days where cloister.is_missed_ritual(uid, days.d, t_at)),
                               '[]'::jsonb),
    'shutdown_delays', coalesce((select jsonb_agg(to_char(x.date, 'YYYY-MM-DD') order by x.date)
                                 from public.shutdown_delays x
                                 where x.user_id = uid and x.date between w.monday and w.monday + 6),
                                '[]'::jsonb),
    'breaches', coalesce((select jsonb_agg(jsonb_build_object(
                                   'id', x.id, 'kind', x.kind,
                                   'occurred_at', cloister.rfc3339(x.occurred_at))
                                 order by x.occurred_at, x.id collate "C")
                          from public.breaches x
                          where x.user_id = uid and x.occurred_at >= b.week_from
                            and x.occurred_at < b.week_to),
                         '[]'::jsonb))
  from w, b
$$;

-- The signed-in user's scoreboard for this week, at server time.
create function public.week_summary() returns jsonb
language sql stable
set search_path = ''
as $$ select cloister.week_summary((select auth.uid()), cloister.server_now()) $$;
revoke execute on function public.week_summary() from public, anon;
grant execute on function public.week_summary() to authenticated;
