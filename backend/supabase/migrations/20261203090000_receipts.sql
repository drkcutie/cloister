-- Receipts, Streaks, decoration levels and the weekly view of a cloister (GLOSSARY
-- "Accountability", ADR 0005), pinned by fixtures/receipts.
--
-- Nothing here is stored or sent up by a client: a Receipt is derived from the records the
-- backend already holds (Blocks, Day Plans, Schedules, rituals, Shutdown Delays, Breaches,
-- settings) every time the view is read (ADR 0004), so records that reach the backend late (a
-- Device that was offline) correct it. Deep minutes are counted as the Weekly Review counts
-- them (cloister.deep_minutes_on, 20261201090000_week_summary.sql).
--
-- These helpers run as the caller like the week_summary ones; public.cloister_view() (security
-- definer) decides which Friend's days a viewer may see, and only ever returns dates, counts,
-- verdicts and copy keys: never an Intent, Slot label, Depth Rating, Loose End, Blocklist,
-- Breach detail or Block time.

-- Planned Deep Minutes of local date `d`: the saved Day Plan's, else the Schedule's, else 0.
create function cloister.planned_deep_minutes_on(uid uuid, d date) returns int
language sql stable
set search_path = ''
as $$
  select coalesce(
    (select p.planned_deep_minutes::int from public.day_plans p where p.user_id = uid and p.date = d),
    (cloister.schedule_plan(uid, d)->>'planned_deep_minutes')::int,
    0)
$$;

-- The Receipt of local date `d` as of `t_at`, or no row while that day hasn't closed:
--   a Workday closes when its ritual is completed, or at the next Workday Start once it became
--   a Missed Ritual; a Rest Day closes at the end of the local day. Days before the account's
--   first settings have none (a Workday needs a ritual, a Rest Day must end after them).
-- Locked In: at least 1 deep minute planned, at least 80% of them done, the ritual completed.
create function cloister.receipt(uid uuid, d date, t_at timestamptz)
returns table (day date, rest_day boolean, verdict text, deep_minutes int,
               planned_deep_minutes int, ritual text, shutdown_delay boolean)
language plpgsql stable
set search_path = ''
as $$
declare
  tz text := cloister.user_time_zone(uid);
  ends timestamptz := cloister.local_day_start(tz, d + 1);
  since timestamptz;
  due timestamptz;
  completed boolean;
  planned int;
  done int;
begin
  select s.settings_since into since from public.settings s where s.user_id = uid;
  if not found then
    return;
  end if;
  due := cloister.ritual_due_at(uid, d, t_at);
  if due is null then
    if ends > t_at or ends <= coalesce(since, '-infinity'::timestamptz) then
      return;
    end if;
    if exists (select 1 from cloister.workday_settings(uid, d, t_at) w
               where not (extract(isodow from d)::smallint = any (w.workdays))) then
      return query select d, true, null::text, null::int, null::int, null::text, false;
    end if;
    return;
  end if;
  completed := exists (select 1 from public.rituals r
                       where r.user_id = uid and r.date = d and r.completed_at <= t_at);
  if not completed
     and (due > t_at or coalesce(cloister.next_workday_start(uid, due) > t_at, true)) then
    return;
  end if;
  planned := cloister.planned_deep_minutes_on(uid, d);
  done := cloister.deep_minutes_on(uid, d, t_at);
  return query select
    d, false,
    case when completed and planned >= 1 and done * 5 >= planned * 4 then 'locked_in'
         else 'fell_off' end,
    done, planned,
    case when completed then 'completed' else 'missed' end,
    exists (select 1 from public.shutdown_delays x where x.user_id = uid and x.date = d);
end
$$;

-- The Receipts of the local dates `from_d` to `to_d`, oldest first.
create function cloister.receipts(uid uuid, from_d date, to_d date, t_at timestamptz)
returns table (day date, rest_day boolean, verdict text, deep_minutes int,
               planned_deep_minutes int, ritual text, shutdown_delay boolean)
language sql stable
set search_path = ''
as $$
  select r.*
  from generate_series(from_d, to_d, interval '1 day') g,
       lateral cloister.receipt(uid, g::date, t_at) r
  order by r.day
$$;

-- The account's own record, whatever cloister it is in: its Streak (consecutive Locked In
-- Workdays ending at the latest Workday Receipt; Rest Days are skipped, a Fell Off day resets
-- it) and its Locked In days ever. Only a completed ritual can make a day Locked In, so those
-- are counted over every ritual the account has completed, however long ago: the total, and
-- so the decoration level, never goes down.
create function cloister.track_record(uid uuid, t_at timestamptz,
                                      out streak int, out locked_in_days int)
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(uid) as tz),
  span as (
    select coalesce((s.settings_since at time zone z.tz)::date - 1,
                    (t_at at time zone z.tz)::date - 400) as first_d,
           (t_at at time zone z.tz)::date as last_d
    from z, public.settings s where s.user_id = uid
  ),
  r as (
    select x.day, x.verdict
    from span, lateral cloister.receipts(uid, span.first_d, span.last_d, t_at) x
    where not x.rest_day
  )
  select (select count(*) from r
          where r.day > coalesce((select max(f.day) from r f where f.verdict = 'fell_off'),
                                 '-infinity'::date))::int,
         (select count(*) from public.rituals x, lateral cloister.receipt(uid, x.date, t_at) y
          where x.user_id = uid and x.completed_at <= t_at and y.verdict = 'locked_in')::int
$$;

-- The decoration level for a total of Locked In days: how many of these it has reached. It
-- only ever grows, because the total does.
create function cloister.decoration_level(locked_in_days int) returns int
language sql immutable
set search_path = ''
as $$
  select count(*)::int from unnest(array[1, 3, 7, 14, 30, 60, 100, 200, 365]) t
  where locked_in_days >= t
$$;

-- A Workday Receipt's playful line for its verdict: a copy key from a fixed set (the wording
-- lives in the clients), chosen from the account and date so every Friend sees the same one.
-- A Rest Day has no verdict, so it has no line.
create function cloister.receipt_line(uid uuid, d date, verdict text) returns text
language sql immutable
set search_path = ''
as $$
  select verdict || '_' || (get_byte(decode(md5(uid::text || ':' || d::text), 'hex'), 0) % 6 + 1)
$$;

-- The account's ISO week (local) holding `t_at`, counting only the dates from `visible_from`:
-- Locked In days, Workdays (with a ritual, future ones too), Missed Rituals, Shutdown Delays,
-- and Breaches as a count only.
create function cloister.receipt_week(uid uuid, visible_from date, t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(uid) as tz),
  w as (
    select z.tz, l.d - (extract(isodow from l.d)::int - 1) as monday
    from z, lateral (select (t_at at time zone z.tz)::date as d) l
  ),
  days as (
    select w.monday + n as d from w, generate_series(0, 6) n where w.monday + n >= visible_from
  )
  select jsonb_build_object(
    'week_start', to_char(w.monday, 'YYYY-MM-DD'),
    'locked_in', (select count(*) from days, lateral cloister.receipt(uid, days.d, t_at) r
                  where r.verdict = 'locked_in'),
    'workdays', (select count(*) from days where cloister.ritual_due_at(uid, days.d, t_at) is not null),
    'missed_rituals', (select count(*) from days where cloister.is_missed_ritual(uid, days.d, t_at)),
    'shutdown_delays', (select count(*) from public.shutdown_delays x
                        where x.user_id = uid and x.date in (select days.d from days)),
    'breaches', (select count(*) from public.breaches x
                 where x.user_id = uid
                   and x.occurred_at >= greatest(cloister.local_day_start(w.tz, w.monday),
                                                 cloister.local_day_start(w.tz, visible_from))
                   and x.occurred_at < cloister.local_day_start(w.tz, w.monday + 7)))
  from w
$$;

-- What `viewer` (joined at `viewer_joined`) sees of Friend `m`'s days: their Streak and
-- decoration level (theirs alone, whole), their Receipts of the last 14 local days and their
-- week, both only from the later of the two join dates (in the Friend's own time zone).
create function cloister.friend_days(m public.cloister_memberships, viewer_joined timestamptz,
                                     t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(m.user_id) as tz),
  v as (
    select (greatest(m.joined_at, viewer_joined) at time zone z.tz)::date as visible_from,
           (t_at at time zone z.tz)::date as today
    from z
  ),
  t as (select * from cloister.track_record(m.user_id, t_at))
  select jsonb_build_object(
    'streak', t.streak,
    'decoration_level', cloister.decoration_level(t.locked_in_days),
    'receipts', coalesce((
      select jsonb_agg(case
               when r.rest_day then jsonb_build_object(
                 'date', to_char(r.day, 'YYYY-MM-DD'), 'rest_day', true)
               else jsonb_build_object(
                 'date', to_char(r.day, 'YYYY-MM-DD'), 'rest_day', false,
                 'verdict', r.verdict,
                 'line', cloister.receipt_line(m.user_id, r.day, r.verdict),
                 'deep_minutes', r.deep_minutes,
                 'planned_deep_minutes', r.planned_deep_minutes,
                 'ritual', r.ritual,
                 'shutdown_delay', r.shutdown_delay) end
             order by r.day desc)
      from cloister.receipts(m.user_id, greatest(v.visible_from, v.today - 13), v.today, t_at) r),
      '[]'::jsonb),
    'week', cloister.receipt_week(m.user_id, v.visible_from, t_at))
  from v, t
$$;

-- The signed-in user's whole cloister, as in 20261202090000_cloister_membership.sql, with each
-- Friend's days (cloister.friend_days):
--   friends: [{"account", "display_name", "host", "you", "joined_at", "leaving_at",
--              "streak", "decoration_level",
--              "receipts": [{"date", "rest_day", "verdict", "line", "deep_minutes",
--                            "planned_deep_minutes", "ritual", "shutdown_delay"}],  -- newest first
--              "week": {"week_start", "locked_in", "workdays", "missed_rituals",
--                       "shutdown_delays", "breaches"}}]
create or replace function public.cloister_view() returns jsonb
language plpgsql security definer
set search_path = ''
as $$
declare
  uid uuid := (select auth.uid());
  now timestamptz;
  me public.cloister_memberships;
begin
  if uid is null then
    return null;
  end if;
  perform cloister.settle_cloisters();
  now := cloister.server_now();
  select * into me from public.cloister_memberships m where m.user_id = uid;
  return jsonb_build_object(
    'cloister', (
      select jsonb_build_object(
        'id', c.id,
        'created_at', cloister.rfc3339(c.created_at),
        'friends', (
          select coalesce(jsonb_agg(jsonb_build_object(
            'account', m.user_id,
            'display_name', m.display_name,
            'host', m.is_host,
            'you', m.user_id = uid,
            'joined_at', cloister.rfc3339(m.joined_at),
            'leaving_at', cloister.rfc3339(m.leaving_effective_at))
            || cloister.friend_days(m, me.joined_at, now)
            order by m.joined_at, m.joined_seq), '[]'::jsonb)
          from public.cloister_memberships m where m.cloister_id = c.id),
        'invites', (
          select coalesce(jsonb_agg(jsonb_build_object(
            'token', i.token, 'expires_at', cloister.rfc3339(i.expires_at))
            order by i.created_at desc, i.token), '[]'::jsonb)
          from public.cloister_invites i
          where i.cloister_id = c.id and i.created_by = uid and i.expires_at > now))
      from public.cloisters c where c.id = me.cloister_id),
    'removed_at', (select cloister.rfc3339(r.removed_at) from public.cloister_removals r
                   where r.user_id = uid));
end
$$;
