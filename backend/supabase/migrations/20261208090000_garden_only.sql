-- The Garden rename (GLOSSARY "Reward", ADR 0006), the contract step. No client calls the old
-- names any more (20261207090000_garden.sql added the Garden ones beside them), so they are
-- dropped, and the internals take the Garden's name too. Nothing a client sees changes:
-- public.garden(), public.friend_garden(), share_garden, stop_sharing_garden and
-- public.garden_shares answer as before (fixtures/garden, the cloister_garden Seam 2 tests).
--
-- Dropped: public.garth(), public.friend_garth(uuid), the share_garth and stop_sharing_garth
-- commands (public.command() now refuses them as invalid_command, like any unknown type) and
-- the read-only public.garth_shares view.
drop function public.garth();
drop function public.friend_garth(uuid);
drop function cloister.command_share_garth(uuid, jsonb);
drop function cloister.command_stop_sharing_garth(uuid, jsonb);
drop view public.garth_shares;

-- The record of earned pieces keeps its rows, its row-level security (no policy: no client
-- reads or writes it) and its grants under the new name.
alter table public.garth_pieces rename to garden_pieces;
alter table public.garden_pieces rename constraint garth_pieces_pkey to garden_pieces_pkey;
alter table public.garden_pieces rename constraint garth_pieces_user_id_fkey
  to garden_pieces_user_id_fkey;
alter table public.garden_shares rename constraint garth_shares_pkey to garden_shares_pkey;
alter table public.garden_shares rename constraint garth_shares_user_id_fkey
  to garden_shares_user_id_fkey;

-- The internals are renamed, keeping their grants (cloister.garden is executable by no
-- client), and those that call one another are restated with the new names. Their bodies are
-- otherwise those of 20261204090100.
alter function cloister.garth_piece_id(int) rename to garden_piece_id;
alter function cloister.garth_milestones() rename to garden_milestones;
alter function cloister.garth_since(uuid) rename to garden_since;
alter function cloister.garth_sessions(uuid, timestamptz) rename to garden_sessions;
alter function cloister.garth_growth(uuid, timestamptz) rename to garden_growth;
alter function cloister.garth_milestones_reached(uuid, timestamptz)
  rename to garden_milestones_reached;
alter function cloister.garth_derived(uuid, timestamptz) rename to garden_derived;
alter function cloister.garth(uuid, timestamptz) rename to garden;

create or replace function cloister.garden_sessions(uid uuid, t_at timestamptz)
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
  from z, cloister.deep_sessions(uid, coalesce(cloister.garden_since(uid), t_at), t_at) s
  where s.starts_at < t_at
  order by s.starts_at, s.id collate "C"
$$;

create or replace function cloister.garden_growth(uid uuid, t_at timestamptz,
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
  for s in select * from cloister.garden_sessions(uid, t_at) loop
    while deep_minutes + s.minutes >= n * 60 loop
      pieces := pieces || jsonb_build_object(
        'id', cloister.garden_piece_id(n),
        'earned_at', s.starts_at + make_interval(mins => n * 60 - deep_minutes));
      n := n + 1;
    end loop;
    deep_minutes := deep_minutes + s.minutes;
  end loop;
end
$$;

create or replace function cloister.garden_milestones_reached(uid uuid, t_at timestamptz) returns jsonb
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
                           (coalesce(cloister.garden_since(uid), t_at) at time zone tz)::date - 1,
                           (t_at at time zone tz)::date, t_at) x
    where not x.rest_day
    order by x.day
  loop
    run := case when r.verdict = 'locked_in' then run + 1 else 0 end;
    select * into m from cloister.garden_milestones() g where g.streak = run;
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

create or replace function cloister.garden_derived(uid uuid, t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with g as (select * from cloister.garden_growth(uid, t_at)),
  m as (select cloister.garden_milestones_reached(uid, t_at) as reached),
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

create or replace function cloister.garden(uid uuid, t_at timestamptz) returns jsonb
language plpgsql security definer
set search_path = ''
as $$
declare
  d jsonb := cloister.garden_derived(uid, t_at);
  tz text := cloister.user_time_zone(uid);
  monday date;
begin
  insert into public.garden_pieces (user_id, id, earned_at, milestone_streak, milestone_date)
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
                        from public.garden_pieces g
                        where g.user_id = uid and g.earned_at <= t_at), '[]'::jsonb),
    'milestones', coalesce((select jsonb_agg(jsonb_build_object(
                                     'streak', g.milestone_streak, 'piece', g.id,
                                     'date', to_char(g.milestone_date, 'YYYY-MM-DD'),
                                     'earned_at', cloister.rfc3339(g.earned_at))
                                   order by g.milestone_streak)
                            from public.garden_pieces g
                            where g.user_id = uid and g.earned_at <= t_at
                              and g.milestone_streak is not null), '[]'::jsonb),
    'this_week', coalesce((select jsonb_agg(g.id order by g.earned_at, g.id collate "C")
                           from public.garden_pieces g
                           where g.user_id = uid and g.earned_at <= t_at
                             and g.earned_at >= cloister.local_day_start(tz, monday)
                             and g.earned_at < cloister.local_day_start(tz, monday + 7)),
                          '[]'::jsonb));
end
$$;

-- public.garden() and public.friend_garden() call the renamed cloister.garden(); otherwise as
-- in 20261207090000. Their grants are kept (authenticated only).
create or replace function public.garden() returns jsonb
language sql security definer
set search_path = ''
as $$
  select case when (select auth.uid()) is not null
              then cloister.garden((select auth.uid()), cloister.server_now())
                   || jsonb_build_object('cat', jsonb_build_object(
                        'name', (select a.cat_name from public.accounts a
                                 where a.user_id = (select auth.uid())),
                        'pose', cloister.pose((select auth.uid()),
                                              cloister.own_latest_receipt((select auth.uid()),
                                                                          cloister.server_now()),
                                              cloister.server_now())))
         end
$$;

create or replace function public.friend_garden(account uuid) returns jsonb
language sql security definer
set search_path = ''
as $$
  select case
    when (select auth.uid()) is null then null
    when account = (select auth.uid())
         or (cloister.is_friend_now(account)
             and exists (select 1 from public.garden_shares s where s.user_id = account))
      then cloister.garden(account, cloister.server_now())
  end
$$;
