-- The cloister feels alive (GLOSSARY "Accountability", ADR 0005): each Friend's Cat takes a pose
-- worked out from what the backend recorded, a Friend can ring the Bell once on a Fell Off
-- Receipt, and every Friend's Devices hear over Realtime that the cloister changed.
--
-- Pose, in priority order (the first that holds), pinned by fixtures/receipts/poses.json:
--   deep    in a Deep Session now (a deep Block, or a deep Slot of the plan): the only live
--           signal, and it tells nothing else (no Intent, no timer, no end time);
--   belled  a Friend rang their Bell within the last 2 hours (cloister.bell_window());
--   asleep  a Rest Day, or Evening Lockdown while today's ritual isn't completed (Evening
--           Lockdown always covers a completed ritual, so calm would otherwise never show);
--   calm    today's (local) ritual is completed;
--   away    their latest Receipt the viewer sees is Fell Off;
--   idle    otherwise.
-- (20261206090000_cat.sql redefines cloister.pose with calm before asleep, and public.garth()'s
-- Cat takes its pose from it too: that is the order in force.)
--
-- The Bell: ring_bell {friend, date} (a Friend's account and the local date of their Receipt)
-- is accepted once per ringer and Receipt, only on a Fell Off Receipt the ringer sees.
-- Rejections: invalid_command (malformed, or your own Receipt), not_a_friend (you or they
-- aren't in the same cloister), bell_not_allowed (a Locked In or Rest Day Receipt, or no such
-- Receipt in view), bell_already_rung.
--
-- Realtime: public.cloister_signals holds one row per account, bumped (seq + 1) whenever
-- something that account's cloister view shows may have changed because of a record: a Deep
-- Session started (or reached the backend late), a deep Block deleted with its account, a ritual completed (a new Receipt), a Bell rung, a Friend
-- joining, leaving or being removed. A row says nothing but "read the view again" (no time,
-- no cause), and only its owner can read it, so it fits the sync channel's user_id filter.
-- Changes that come from the clock alone (a Missed Ritual posting at the next Workday Start, a
-- planned deep Slot starting, a Bell's window ending) aren't signalled: clients also re-read
-- the view every minute while it is open. Breaches and Shutdown Delays are never signalled,
-- so neither becomes a live alert.

-- Bells --------------------------------------------------------------------------------------

create table public.bells (
  ringer uuid not null references auth.users (id) on delete cascade,
  -- Whose Receipt it is (the Receipt's account).
  recipient uuid not null references auth.users (id) on delete cascade,
  -- The Receipt's date (the recipient's local date).
  date date not null,
  rung_at timestamptz not null,
  primary key (ringer, recipient, date)
);
create index bells_recipient on public.bells (recipient, rung_at);
alter table public.bells enable row level security;
create policy own_select on public.bells for select to authenticated
  using (ringer = (select auth.uid()) or recipient = (select auth.uid()));
revoke insert, update, delete, truncate on public.bells from anon, authenticated;
grant select on public.bells to authenticated;

-- How long a Bell keeps its Cat's ears up.
create function cloister.bell_window() returns interval
language sql immutable
set search_path = ''
as $$ select interval '2 hours' $$;

-- Poses ------------------------------------------------------------------------------------

-- Whether the account is in a Deep Session at `t_at`: a deep Block running, or a deep Slot of
-- its saved Day Plan or Schedule.
create function cloister.in_deep_session(uid uuid, t_at timestamptz) returns boolean
language sql stable
set search_path = ''
as $$
  select exists (select 1 from public.blocks b
                 where b.user_id = uid and b.deep and b.starts_at <= t_at and t_at < b.ends_at)
      or cloister.planned_deep_session_active(uid, t_at)
$$;

-- The account's Cat's pose at `t_at`, given the latest Receipt the viewer sees (null: none).
create function cloister.pose(uid uuid, latest_receipt jsonb, t_at timestamptz) returns text
language plpgsql stable
set search_path = ''
as $$
declare
  today date := (t_at at time zone cloister.user_time_zone(uid))::date;
  lockdown text := cloister.lockdown(uid, t_at);
  ritual_done boolean := exists (select 1 from public.rituals r
                                 where r.user_id = uid and r.date = today and r.completed_at <= t_at);
begin
  if cloister.in_deep_session(uid, t_at) then
    return 'deep';
  end if;
  if exists (select 1 from public.bells b
             where b.recipient = uid and b.rung_at <= t_at
               and b.rung_at > t_at - cloister.bell_window()) then
    return 'belled';
  end if;
  if lockdown = 'rest_day' or (lockdown = 'evening_lockdown' and not ritual_done) then
    return 'asleep';
  end if;
  if ritual_done then
    return 'calm';
  end if;
  if latest_receipt->>'verdict' = 'fell_off' then
    return 'away';
  end if;
  return 'idle';
end
$$;

-- The first local date of `m`'s Receipts that a Friend who joined at `viewer_joined` sees
-- (as in cloister.friend_days).
create function cloister.visible_from(m public.cloister_memberships, viewer_joined timestamptz)
returns date
language sql stable
set search_path = ''
as $$
  select (greatest(m.joined_at, viewer_joined) at time zone cloister.user_time_zone(m.user_id))::date
$$;

-- Ringing the Bell -------------------------------------------------------------------------

create function cloister.command_ring_bell(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  now timestamptz;
  me public.cloister_memberships;
  them public.cloister_memberships;
  target uuid;
  d date;
  today date;
  r record;
begin
  perform cloister.check_keys(cmd, array['friend', 'date'], array[]::text[]);
  if jsonb_typeof(cmd->'friend') <> 'string' or jsonb_typeof(cmd->'date') <> 'string' then
    perform cloister.reject('invalid_command');
  end if;
  target := (cmd->>'friend')::uuid;
  d := (cmd->>'date')::date;
  perform cloister.settle_cloisters();
  now := cloister.server_now();
  me := cloister.own_membership(uid);
  if target = uid then
    perform cloister.reject('invalid_command');
  end if;
  select * into them from public.cloister_memberships m
  where m.user_id = target and m.cloister_id = me.cloister_id
    and cloister.membership_active(m.leaving_effective_at, now);
  if not found then
    perform cloister.reject('not_a_friend');
  end if;
  -- Only a Receipt the ringer sees: from the later join date, among the last 14 days.
  today := (now at time zone cloister.user_time_zone(target))::date;
  if d < greatest(cloister.visible_from(them, me.joined_at), today - 13) or d > today then
    perform cloister.reject('bell_not_allowed');
  end if;
  select * into r from cloister.receipt(target, d, now);
  if not found or r.rest_day or r.verdict <> 'fell_off' then
    perform cloister.reject('bell_not_allowed');
  end if;
  insert into public.bells (ringer, recipient, date, rung_at) values (uid, target, d, now)
  on conflict do nothing;
  if not found then
    perform cloister.reject('bell_already_rung');
  end if;
end
$$;

-- Realtime signals -------------------------------------------------------------------------

create table public.cloister_signals (
  -- Whose view may have changed. Not a foreign key, so a signal raised while an account is
  -- being deleted can't get in the way; nobody can read a deleted account's row.
  user_id uuid primary key,
  seq bigint not null default 1
);
alter table public.cloister_signals enable row level security;
create policy own_select on public.cloister_signals for select to authenticated
  using (user_id = (select auth.uid()));
revoke insert, update, delete, truncate on public.cloister_signals from anon, authenticated;
grant select on public.cloister_signals to authenticated;
alter publication supabase_realtime add table public.cloister_signals;

-- Tell every Friend of cloister `cid` (null: none), and `also` (null: nobody more), to re-read.
create function cloister.signal(cid uuid, also uuid) returns void
language sql
set search_path = ''
as $$
  insert into public.cloister_signals as s (user_id)
  select m.user_id from public.cloister_memberships m where m.cloister_id = cid
  union
  select also where also is not null
  on conflict (user_id) do update set seq = s.seq + 1
$$;

-- After a record of `uid`'s that Friends see changed: signal their cloister.
create function cloister.signal_friends_of(uid uuid) returns void
language sql
set search_path = ''
as $$
  select cloister.signal(m.cloister_id, null)
  from public.cloister_memberships m where m.user_id = uid
$$;

create function cloister.record_signalled() returns trigger
language plpgsql security definer
set search_path = ''
as $$
begin
  perform cloister.signal_friends_of(new.user_id);
  return null;
end
$$;

create function cloister.bell_signalled() returns trigger
language plpgsql security definer
set search_path = ''
as $$
begin
  perform cloister.signal_friends_of(new.recipient);
  return null;
end
$$;

create function cloister.record_deleted_signalled() returns trigger
language plpgsql security definer
set search_path = ''
as $$
begin
  perform cloister.signal_friends_of(old.user_id);
  return null;
end
$$;

-- A Deep Session started (or reached the backend late): the deep pose. A Block can't be
-- cancelled; it is only ever deleted along with its account, which takes the pose away.
create trigger deep_session_signalled after insert on public.blocks
  for each row when (new.deep) execute function cloister.record_signalled();
create trigger deep_block_deleted_signalled after delete on public.blocks
  for each row when (old.deep) execute function cloister.record_deleted_signalled();
-- A ritual completed: a new Receipt and the calm pose.
create trigger ritual_signalled after insert or update on public.rituals
  for each row execute function cloister.record_signalled();
-- A Bell: the belled pose, and the recipient's notification.
create trigger bell_signalled after insert on public.bells
  for each row execute function cloister.bell_signalled();

-- A Friend joined, chose to leave, left or was removed: everyone in the cloister, and them.
create function cloister.membership_signalled() returns trigger
language plpgsql security definer
set search_path = ''
as $$
begin
  if tg_op in ('INSERT', 'UPDATE') then
    perform cloister.signal(new.cloister_id, new.user_id);
  end if;
  if tg_op in ('UPDATE', 'DELETE') then
    perform cloister.signal(old.cloister_id, old.user_id);
  end if;
  return null;
end
$$;
create trigger membership_signalled after insert or update or delete on public.cloister_memberships
  for each row execute function cloister.membership_signalled();

-- The view -----------------------------------------------------------------------------------

-- The signed-in user's whole cloister, as in 20261203090000_receipts.sql, with each Friend's
-- Cat pose and the Bells you rang them, and the Bells rung on your own Receipts:
--   friends: [{..., "pose": "deep" | "belled" | "asleep" | "calm" | "away" | "idle",
--              "you_rang": ["2026-01-09"]}]   -- dates of their Receipts you rang, newest first
--   bells: [{"by", "date", "rung_at"}]         -- on your Receipts of the last 14 days, by
--                                              -- Friends in your cloister now, newest first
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
            || x.days
            || jsonb_build_object(
                 'pose', cloister.pose(m.user_id, x.days->'receipts'->0, now),
                 'you_rang', coalesce((
                   select jsonb_agg(to_char(b.date, 'YYYY-MM-DD') order by b.date desc)
                   from public.bells b
                   where b.ringer = uid and b.recipient = m.user_id
                     and b.date >= cloister.visible_from(m, me.joined_at)), '[]'::jsonb))
            order by m.joined_at, m.joined_seq), '[]'::jsonb)
          from public.cloister_memberships m,
               lateral (select cloister.friend_days(m, me.joined_at, now) as days) x
          where m.cloister_id = c.id),
        'invites', (
          select coalesce(jsonb_agg(jsonb_build_object(
            'token', i.token, 'expires_at', cloister.rfc3339(i.expires_at))
            order by i.created_at desc, i.token), '[]'::jsonb)
          from public.cloister_invites i
          where i.cloister_id = c.id and i.created_by = uid and i.expires_at > now))
      from public.cloisters c where c.id = me.cloister_id),
    'bells', coalesce((
      select jsonb_agg(jsonb_build_object(
               'by', m.display_name, 'date', to_char(b.date, 'YYYY-MM-DD'),
               'rung_at', cloister.rfc3339(b.rung_at))
             order by b.rung_at desc, m.display_name)
      from public.bells b
      join public.cloister_memberships m on m.user_id = b.ringer and m.cloister_id = me.cloister_id
      where b.recipient = uid
        and b.rung_at >= greatest(m.joined_at, me.joined_at)
        and b.date >= (now at time zone cloister.user_time_zone(uid))::date - 13), '[]'::jsonb),
    'removed_at', (select cloister.rfc3339(r.removed_at) from public.cloister_removals r
                   where r.user_id = uid));
end
$$;
