-- Your Cat (GLOSSARY "Reward", ADR 0006), pinned by fixtures/garth (cat-pose) and the
-- cloister_garth Seam 2 tests:
--   set_cat_name {name}   name: a string of 1 to 40 characters (trimmed), or null or blank to
--                         clear it.                                      invalid_cat_name
-- public.garth() gains the signed-in account's Cat: {"name", "pose"}. The pose is worked out
-- here from what Cloister recorded, never sent up by a client, and is never negative. In
-- priority order (#23's, with `away` in place of `fell_off`; `belled` joins with the Bell):
--   deep    a Deep Session is running now
--   asleep  a Rest Day or Evening Lockdown
--   calm    today's ritual is done
--   away    the latest Receipt is Fell Off: the Cat is simply out of view
--   idle    otherwise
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

-- The Cat's pose at `t_at` (above).
create function cloister.cat_pose(uid uuid, t_at timestamptz) returns text
language sql stable
set search_path = ''
as $$
  with z as (select cloister.user_time_zone(uid) as tz),
  today as (select (t_at at time zone z.tz)::date as d from z)
  select case
    when exists (select 1 from cloister.deep_sessions(uid, t_at - interval '25 hours', t_at) s
                 where s.starts_at <= t_at and t_at < s.ends_at) then 'deep'
    when cloister.lockdown(uid, t_at) is not null then 'asleep'
    when exists (select 1 from public.rituals r, today
                 where r.user_id = uid and r.date = today.d and r.completed_at <= t_at) then 'calm'
    when (select r.verdict from today, cloister.receipts(uid, today.d - 14, today.d, t_at) r
          order by r.day desc limit 1) = 'fell_off' then 'away'
    else 'idle'
  end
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
                        'pose', cloister.cat_pose((select auth.uid()), cloister.server_now())))
         end
$$;
