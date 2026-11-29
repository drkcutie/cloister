-- The Garth (GLOSSARY "Reward", ADR 0006), pinned by fixtures/garth.
--
-- Nothing here is sent up by a client: the Garth is derived from the records the backend
-- already holds (ADR 0004), and what it has earned is kept:
--   - Growth: every whole Deep Hour ever, counted as the Weekly Review counts deep minutes
--     (cloister.deep_sessions: deep Blocks and deep Slots, never plain Blocks, a session over
--     midnight split by local day), adds the next piece in a fixed, app-owned order. The Depth
--     Rating is never an input.
--   - Milestones: the first time the Streak reaches one of a fixed set of lengths, that
--     Milestone's piece is added for good; a later Streak reset doesn't take it away.
--   - Kept: a past day without a saved Day Plan counts its deep Slots from the Schedule as it
--     is now, so a later Schedule edit can lower what the past counts. Every piece and Milestone
--     is therefore recorded the first time it is derived (public.garth_pieces, append-only) and
--     the Garth is what is recorded plus whatever is newly derived: it can only grow
--     (fixtures/garth/kept-after-a-schedule-edit.json).

-- The app-owned order of growth pieces: the kit, repeated. Piece n is `<kind>_<lap>`, so the
-- first lap is flagstone_1, herb_bed_1, ... and the 13th piece is flagstone_2.
create function cloister.garth_piece_id(n int) returns text
language sql immutable
set search_path = ''
as $$
  select k.kit[(n - 1) % cardinality(k.kit) + 1] || '_' || ((n - 1) / cardinality(k.kit) + 1)
  from (select array['flagstone', 'herb_bed', 'bench', 'lantern', 'climbing_rose', 'birdbath',
                     'lemon_tree', 'sundial', 'archway', 'well', 'olive_tree', 'fountain'] as kit) k
$$;

-- The Milestones: Streak lengths, each with its rare piece.
create function cloister.garth_milestones() returns table (streak int, piece text)
language sql immutable
set search_path = ''
as $$ select s, 'milestone_' || s from unnest(array[7, 30, 100]) s $$;

-- Where the account's history starts: its first Block, Day Plan or settings, or its creation.
-- Fixed by the records, so a later read never counts less of the past.
create function cloister.garth_since(uid uuid) returns timestamptz
language sql stable
set search_path = ''
as $$
  select least(
    (select a.created_at from public.accounts a where a.user_id = uid),
    (select s.settings_since from public.settings s where s.user_id = uid),
    (select min(b.starts_at) from public.blocks b where b.user_id = uid),
    (select min(p.starts_at) from public.day_plans p where p.user_id = uid))
$$;

-- Every Deep Session up to `t_at` with the deep minutes it counts (whole minutes inside each
-- local day, as cloister.deep_minutes_on counts them), in order of start.
create function cloister.garth_sessions(uid uuid, t_at timestamptz)
returns table (id text, starts_at timestamptz, minutes int)
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(uid) as tz)
  select s.id, s.starts_at, (
    select coalesce(sum(greatest(0, floor(extract(epoch from
             least(s.ends_at, t_at, cloister.local_day_start(z.tz, d::date + 1))
             - greatest(s.starts_at, cloister.local_day_start(z.tz, d::date))) / 60))), 0)::int
    from generate_series((s.starts_at at time zone z.tz)::date,
                         (least(s.ends_at, t_at) at time zone z.tz)::date, interval '1 day') d)
  from z, cloister.deep_sessions(uid, coalesce(cloister.garth_since(uid), t_at), t_at) s
  where s.starts_at < t_at
  order by s.starts_at, s.id collate "C"
$$;

-- The growth pieces as of `t_at`: piece n is earned the moment the account's deep minutes ever
-- reach n hours, in the session that reaches them.
create function cloister.garth_growth(uid uuid, t_at timestamptz,
                                      out deep_minutes int, out pieces jsonb)
language plpgsql stable
set search_path = ''
as $$
declare
  s record;
  n int := 1;
begin
  deep_minutes := 0;
  pieces := '[]';
  for s in select * from cloister.garth_sessions(uid, t_at) loop
    while deep_minutes + s.minutes >= n * 60 loop
      pieces := pieces || jsonb_build_object(
        'id', cloister.garth_piece_id(n),
        'earned_at', s.starts_at + make_interval(mins => n * 60 - deep_minutes));
      n := n + 1;
    end loop;
    deep_minutes := deep_minutes + s.minutes;
  end loop;
end
$$;

-- The Milestones reached by `t_at`: walking the account's Workday Receipts in order, the first
-- date the Streak reaches each length, earned when that day's ritual was completed.
create function cloister.garth_milestones_reached(uid uuid, t_at timestamptz) returns jsonb
language plpgsql stable
set search_path = ''
as $$
declare
  tz text := cloister.user_time_zone(uid);
  r record;
  run int := 0;
  m record;
  reached jsonb := '[]';
begin
  for r in
    select x.day, x.verdict
    from cloister.receipts(uid,
                           (coalesce(cloister.garth_since(uid), t_at) at time zone tz)::date - 1,
                           (t_at at time zone tz)::date, t_at) x
    where not x.rest_day
    order by x.day
  loop
    run := case when r.verdict = 'locked_in' then run + 1 else 0 end;
    select * into m from cloister.garth_milestones() g where g.streak = run;
    if found and not reached @> jsonb_build_array(jsonb_build_object('streak', m.streak)) then
      reached := reached || jsonb_build_object(
        'streak', m.streak,
        'piece', m.piece,
        'date', to_char(r.day, 'YYYY-MM-DD'),
        'earned_at', (select cloister.rfc3339(x.completed_at) from public.rituals x
                      where x.user_id = uid and x.date = r.day));
    end if;
  end loop;
  return reached;
end
$$;

-- The account's Garth as derived from its records as of `t_at`, in the fixtures/garth JSON form:
--   {"deep_minutes": total ever,
--    "pieces": [{"id", "earned_at"}],                -- growth and Milestone pieces, by earn time
--    "milestones": [{"streak", "piece", "date", "earned_at"}],
--    "this_week": [piece ids]}                       -- earned in the local ISO week of `t_at`
create function cloister.garth_derived(uid uuid, t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with g as (select * from cloister.garth_growth(uid, t_at)),
  m as (select cloister.garth_milestones_reached(uid, t_at) as reached),
  all_pieces as (
    select p->>'id' as id, (p->>'earned_at')::timestamptz as earned_at
    from g, jsonb_array_elements(g.pieces) p
    union all
    select x->>'piece', (x->>'earned_at')::timestamptz
    from m, jsonb_array_elements(m.reached) x
  ),
  w as (
    select cloister.local_day_start(z.tz, l.monday) as week_from,
           cloister.local_day_start(z.tz, l.monday + 7) as week_to
    from (select cloister.user_time_zone(uid) as tz) z,
         lateral (select (t_at at time zone z.tz)::date
                         - (extract(isodow from (t_at at time zone z.tz)::date)::int - 1) as monday) l
  )
  select jsonb_build_object(
    'deep_minutes', g.deep_minutes,
    'pieces', coalesce((select jsonb_agg(jsonb_build_object(
                                 'id', a.id, 'earned_at', cloister.rfc3339(a.earned_at))
                               order by a.earned_at, a.id collate "C")
                        from all_pieces a), '[]'::jsonb),
    'milestones', m.reached,
    'this_week', coalesce((select jsonb_agg(a.id order by a.earned_at, a.id collate "C")
                           from all_pieces a
                           where a.earned_at >= w.week_from
                             and a.earned_at < w.week_to), '[]'::jsonb))
  from g, m, w
$$;

-- Every piece the account's Garth has earned, recorded the first time it was derived and never
-- updated or deleted: a Milestone's piece also keeps its Streak length and date. Clients neither
-- read nor write it; they see it through public.garth() and public.friend_garth().
create table public.garth_pieces (
  user_id uuid not null references auth.users (id) on delete cascade,
  id text not null,
  earned_at timestamptz not null,
  milestone_streak int,
  milestone_date date,
  primary key (user_id, id)
);
alter table public.garth_pieces enable row level security;
revoke all on public.garth_pieces from anon, authenticated;

-- The account's Garth as of `t_at`, in the fixtures/garth JSON form (as cloister.garth_derived):
-- every piece recorded by `t_at` together with whatever is newly derived, which is recorded now.
-- A piece keeps the earn time it was first recorded with. `deep_minutes` is the derived total.
-- Security definer to record; only public.garth() and public.friend_garth() call it.
create function cloister.garth(uid uuid, t_at timestamptz) returns jsonb
language plpgsql security definer
set search_path = ''
as $$
declare
  d jsonb := cloister.garth_derived(uid, t_at);
  tz text := cloister.user_time_zone(uid);
  monday date;
begin
  insert into public.garth_pieces (user_id, id, earned_at, milestone_streak, milestone_date)
  select uid, p->>'id', (p->>'earned_at')::timestamptz, (m->>'streak')::int, (m->>'date')::date
  from jsonb_array_elements(d->'pieces') p
  left join jsonb_array_elements(d->'milestones') m on m->>'piece' = p->>'id'
  where p->>'earned_at' is not null
  on conflict (user_id, id) do nothing;
  monday := (t_at at time zone tz)::date - (extract(isodow from (t_at at time zone tz)::date)::int - 1);
  return jsonb_build_object(
    'deep_minutes', d->'deep_minutes',
    'pieces', coalesce((select jsonb_agg(jsonb_build_object(
                                 'id', g.id, 'earned_at', cloister.rfc3339(g.earned_at))
                               order by g.earned_at, g.id collate "C")
                        from public.garth_pieces g
                        where g.user_id = uid and g.earned_at <= t_at), '[]'::jsonb),
    'milestones', coalesce((select jsonb_agg(jsonb_build_object(
                                     'streak', g.milestone_streak, 'piece', g.id,
                                     'date', to_char(g.milestone_date, 'YYYY-MM-DD'),
                                     'earned_at', cloister.rfc3339(g.earned_at))
                                   order by g.milestone_streak)
                            from public.garth_pieces g
                            where g.user_id = uid and g.earned_at <= t_at
                              and g.milestone_streak is not null), '[]'::jsonb),
    'this_week', coalesce((select jsonb_agg(g.id order by g.earned_at, g.id collate "C")
                           from public.garth_pieces g
                           where g.user_id = uid and g.earned_at <= t_at
                             and g.earned_at >= cloister.local_day_start(tz, monday)
                             and g.earned_at < cloister.local_day_start(tz, monday + 7)),
                          '[]'::jsonb));
end
$$;
revoke execute on function cloister.garth(uuid, timestamptz) from public, anon, authenticated;
