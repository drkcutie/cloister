-- Your Cat (GLOSSARY "Reward", ADR 0006), pinned by fixtures/receipts/poses.json,
-- fixtures/garth (cat-pose) and the cloister_garth Seam 2 tests:
--   set_cat_name {name}   name: a string of 1 to 40 characters (trimmed), or null or blank to
--                         clear it.                                      invalid_cat_name
-- public.garth() gains the signed-in account's Cat: {"name", "pose"}. There is one pose
-- derivation, cloister.pose (20261204090000_cat_poses_and_bells.sql), serving both the cloister
-- view and public.garth(); it is redefined here with calm before asleep. The pose is worked out
-- from what Cloister recorded, never sent up by a client, and is never negative. In priority
-- order (the first that holds), pinned by fixtures/receipts/poses.json:
--   deep    in a Deep Session now (a deep Block, or a deep Slot of the plan);
--   belled  a Friend rang their Bell within the last 2 hours (cloister.bell_window());
--   calm    today's (local) ritual is completed: from its completion until local midnight;
--   asleep  a Rest Day, or Evening Lockdown (after midnight, or before the ritual is done);
--   away    the latest Receipt (the viewer sees) is Fell Off: the Cat is simply out of view;
--   idle    otherwise.
-- The name lives with the account, so it is the same on every Device. Only the account
-- itself reads it (public.accounts' row-level security); the cloister view doesn't carry it.

alter table public.accounts
  add column cat_name text check (cat_name is null or char_length(cat_name) between 1 and 40);

create function cloister.command_set_cat_name(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  v_name text;
begin
  perform cloister.check_keys(cmd, array['name'], array[]::text[]);
  if jsonb_typeof(cmd->'name') not in ('string', 'null') then
    perform cloister.reject('invalid_command');
  end if;
  v_name := nullif(btrim(cmd->>'name', E' \t\n\r'), '');
  if char_length(v_name) > 40 then
    perform cloister.reject('invalid_cat_name');
  end if;
  update public.accounts a set cat_name = v_name where a.user_id = uid;
end
$$;

-- The account's Cat's pose at `t_at` (above), given the latest Receipt the viewer sees (null:
-- none). The one pose derivation.
create or replace function cloister.pose(uid uuid, latest_receipt jsonb, t_at timestamptz) returns text
language plpgsql stable
set search_path = ''
as $$
declare
  today date := (t_at at time zone cloister.user_time_zone(uid))::date;
begin
  if cloister.in_deep_session(uid, t_at) then
    return 'deep';
  end if;
  if exists (select 1 from public.bells b
             where b.recipient = uid and b.rung_at <= t_at
               and b.rung_at > t_at - cloister.bell_window()) then
    return 'belled';
  end if;
  if exists (select 1 from public.rituals r
             where r.user_id = uid and r.date = today and r.completed_at <= t_at) then
    return 'calm';
  end if;
  if cloister.lockdown(uid, t_at) is not null then
    return 'asleep';
  end if;
  if latest_receipt->>'verdict' = 'fell_off' then
    return 'away';
  end if;
  return 'idle';
end
$$;

-- The account's own latest Receipt of the last 14 local days at `t_at` (null: none), as the
-- account sees its own: what cloister.pose takes for public.garth()'s Cat.
create function cloister.own_latest_receipt(uid uuid, t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with today as (select (t_at at time zone cloister.user_time_zone(uid))::date as d)
  select jsonb_build_object('rest_day', r.rest_day, 'verdict', r.verdict)
  from today, cloister.receipts(uid, today.d - 13, today.d, t_at) r
  order by r.day desc
  limit 1
$$;

-- The signed-in user's own Garth with their Cat, at server time. It runs as the caller and
-- only ever for auth.uid(), so no account can read another's.
create or replace function public.garth() returns jsonb
language sql stable
set search_path = ''
as $$
  select case when (select auth.uid()) is not null
              then cloister.garth((select auth.uid()), cloister.server_now())
                   || jsonb_build_object('cat', jsonb_build_object(
                        'name', (select a.cat_name from public.accounts a
                                 where a.user_id = (select auth.uid())),
                        'pose', cloister.pose((select auth.uid()),
                                              cloister.own_latest_receipt((select auth.uid()),
                                                                          cloister.server_now()),
                                              cloister.server_now())))
         end
$$;
