-- A cloister and its Friends (GLOSSARY "Accountability", ADR 0005): starting one, invites,
-- joining, leaving at the next Workday Start (ADR 0001), removal by the Host, Host succession,
-- the cloister ending with its last Friend, and account deletion.
--
-- Clients only read these tables, and row-level security shows a cloister only to its own
-- Friends. Every change goes through public.command() (cloister.command_* below) and is
-- answered accepted/rejected with a reason code:
--   start_cloister   {display_name}          display_name_required, already_in_cloister
--   create_invite    {}                      not_a_friend
--   accept_invite    {token, display_name}   display_name_required, invite_invalid,
--                                            invite_expired, already_in_cloister, cloister_full
--   leave_cloister   {}                      not_a_friend
--   remove_friend    {account}               not_a_friend, not_host
--   dismiss_removal_notice {}
-- public.cloister_view() is the signed-in user's whole cloister; public.invite_preview(token)
-- is what an invited person sees before accepting (the same checks as accept_invite).
--
-- A Friend who leaves stays a full member until leaving_effective_at; then the membership is
-- settled (deleted) by the next call to any of the above, and a membership past its
-- leaving_effective_at is never visible meanwhile.

create table public.cloisters (
  id uuid primary key default gen_random_uuid(),
  created_at timestamptz not null default now()
);

create table public.cloister_memberships (
  -- A person belongs to at most one cloister.
  user_id uuid primary key references auth.users (id) on delete cascade,
  cloister_id uuid not null references public.cloisters (id) on delete cascade,
  display_name text not null check (length(display_name) between 1 and 40),
  joined_at timestamptz not null,
  -- Join order, for "longest-standing" when two joined at the same instant.
  joined_seq bigint generated always as identity,
  -- Set when the Friend leaves: their next Workday Start. A full member until then.
  leaving_effective_at timestamptz,
  is_host boolean not null default false
);
create index cloister_memberships_cloister_id on public.cloister_memberships (cloister_id);
create index cloister_memberships_leaving on public.cloister_memberships (leaving_effective_at)
  where leaving_effective_at is not null;
create unique index cloister_memberships_one_host on public.cloister_memberships (cloister_id)
  where is_host;

create table public.cloister_invites (
  token text primary key,
  cloister_id uuid not null references public.cloisters (id) on delete cascade,
  created_by uuid not null references auth.users (id) on delete cascade,
  created_at timestamptz not null default now(),
  expires_at timestamptz not null
);
create index cloister_invites_cloister_id on public.cloister_invites (cloister_id);
create index cloister_invites_created_by on public.cloister_invites (created_by);

-- "You were removed from your cloister", shown until dismissed or the person joins another.
create table public.cloister_removals (
  user_id uuid primary key references auth.users (id) on delete cascade,
  removed_at timestamptz not null
);

-- Whether a membership is in force at `t_at`.
create function cloister.membership_active(leaving_effective_at timestamptz, t_at timestamptz)
returns boolean
language sql immutable
set search_path = ''
as $$ select leaving_effective_at is null or leaving_effective_at > t_at $$;

-- The signed-in user's cloister now (null: none). Security definer so the policies below can
-- use it without recursing into themselves.
create function cloister.my_cloister() returns uuid
language sql stable security definer
set search_path = ''
as $$
  select m.cloister_id from public.cloister_memberships m
  where m.user_id = (select auth.uid())
    and cloister.membership_active(m.leaving_effective_at, cloister.server_now())
$$;

alter table public.cloisters enable row level security;
alter table public.cloister_memberships enable row level security;
alter table public.cloister_invites enable row level security;
alter table public.cloister_removals enable row level security;
create policy friends_select on public.cloisters for select to authenticated
  using (id = (select cloister.my_cloister()));
create policy friends_select on public.cloister_memberships for select to authenticated
  using (cloister_id = (select cloister.my_cloister())
         and cloister.membership_active(leaving_effective_at, (select cloister.server_now())));
create policy own_select on public.cloister_invites for select to authenticated
  using (created_by = (select auth.uid()) and cloister_id = (select cloister.my_cloister()));
create policy own_select on public.cloister_removals for select to authenticated
  using (user_id = (select auth.uid()));
revoke insert, update, delete, truncate on public.cloisters, public.cloister_memberships,
  public.cloister_invites, public.cloister_removals from anon, authenticated;
grant select on public.cloisters, public.cloister_memberships, public.cloister_invites,
  public.cloister_removals to authenticated;
-- None of these tables is in the Realtime publication: Realtime doesn't filter DELETE events
-- by row-level security, so a published membership table would tell every subscriber the
-- account of each Friend who leaves. Devices hear of changes through public.cloister_signals
-- (20261204090000_cat_poses_and_bells.sql), which holds nothing but a counter of their own.

-- Guards ----------------------------------------------------------------------------------

-- A new membership joins at server time, and a cloister holds at most 8 Friends.
create function cloister.membership_inserting() returns trigger
language plpgsql
set search_path = ''
as $$
declare
  now timestamptz := cloister.server_now();
begin
  new.joined_at := now;
  new.leaving_effective_at := null;
  -- Serialize joins to one cloister so two can't both take the eighth place.
  perform 1 from public.cloisters c where c.id = new.cloister_id for update;
  if (select count(*) from public.cloister_memberships m
      where m.cloister_id = new.cloister_id
        and cloister.membership_active(m.leaving_effective_at, now)) >= 8 then
    perform cloister.reject('cloister_full');
  end if;
  return new;
end
$$;
create trigger membership_inserting before insert on public.cloister_memberships
  for each row execute function cloister.membership_inserting();

-- When a membership ends (left, removed, account deleted): the Friend's invites go, the
-- longest-standing remaining Friend (preferring one who isn't leaving) becomes Host, and a
-- cloister with nobody left ends.
create function cloister.membership_ended() returns trigger
language plpgsql
set search_path = ''
as $$
declare
  now timestamptz := cloister.server_now();
begin
  if not exists (select 1 from public.cloisters c where c.id = old.cloister_id) then
    return null;  -- the cloister itself is going
  end if;
  delete from public.cloister_invites i
  where i.cloister_id = old.cloister_id and i.created_by = old.user_id;
  if not exists (select 1 from public.cloister_memberships m
                 where m.cloister_id = old.cloister_id
                   and cloister.membership_active(m.leaving_effective_at, now)) then
    delete from public.cloisters c where c.id = old.cloister_id;
    return null;
  end if;
  if old.is_host then
    update public.cloister_memberships m set is_host = true
    where m.user_id = (
      select n.user_id from public.cloister_memberships n
      where n.cloister_id = old.cloister_id
        and cloister.membership_active(n.leaving_effective_at, now)
      order by n.leaving_effective_at is not null, n.joined_at, n.joined_seq
      limit 1);
  end if;
  return null;
end
$$;
create trigger membership_ended after delete on public.cloister_memberships
  for each row execute function cloister.membership_ended();

-- End every membership whose leave has taken effect.
create function cloister.settle_cloisters() returns void
language sql
set search_path = ''
as $$
  delete from public.cloister_memberships m
  where m.leaving_effective_at is not null and m.leaving_effective_at <= cloister.server_now()
$$;

-- Helpers ---------------------------------------------------------------------------------

-- The display name a person gives, trimmed. There is no default (an email address is never
-- shown to Friends): a missing or blank one is display_name_required, and one that isn't a
-- string or is over 40 characters is invalid_command.
create function cloister.display_name(given jsonb) returns text
language plpgsql immutable
set search_path = ''
as $$
begin
  if given is null or given = 'null'::jsonb
     or (jsonb_typeof(given) = 'string' and btrim(given #>> '{}') = '') then
    perform cloister.reject('display_name_required');
  end if;
  if jsonb_typeof(given) <> 'string' or length(btrim(given #>> '{}')) > 40 then
    perform cloister.reject('invalid_command');
  end if;
  return btrim(given #>> '{}');
end
$$;

-- Add `uid` to cloister `cid`. A person is in at most one cloister: when another command of
-- theirs got there first (two Devices starting or joining at the same moment), this waits for
-- it and then rejects with already_in_cloister rather than failing on the key.
create function cloister.add_membership(uid uuid, cid uuid, name text, host boolean) returns void
language plpgsql
set search_path = ''
as $$
begin
  insert into public.cloister_memberships (user_id, cloister_id, display_name, joined_at, is_host)
  values (uid, cid, name, cloister.server_now(), host)
  on conflict (user_id) do nothing;
  if not found then
    perform cloister.reject('already_in_cloister');
  end if;
  delete from public.cloister_removals r where r.user_id = uid;
end
$$;

-- The signed-in user's active membership, or reject with not_a_friend.
create function cloister.own_membership(uid uuid) returns public.cloister_memberships
language plpgsql
set search_path = ''
as $$
declare
  m public.cloister_memberships;
begin
  select * into m from public.cloister_memberships x where x.user_id = uid for update;
  if not found then
    perform cloister.reject('not_a_friend');
  end if;
  return m;
end
$$;

-- The cloister an invite opens to `uid`, or the reason it doesn't (accept_invite's checks).
create function cloister.check_invite(uid uuid, token text) returns uuid
language plpgsql
set search_path = ''
as $$
declare
  now timestamptz := cloister.server_now();
  invite public.cloister_invites;
begin
  select * into invite from public.cloister_invites i where i.token = check_invite.token;
  if not found then
    perform cloister.reject('invite_invalid');
  end if;
  if invite.expires_at <= now then
    perform cloister.reject('invite_expired');
  end if;
  if exists (select 1 from public.cloister_memberships m where m.user_id = uid) then
    perform cloister.reject('already_in_cloister');
  end if;
  if (select count(*) from public.cloister_memberships m
      where m.cloister_id = invite.cloister_id
        and cloister.membership_active(m.leaving_effective_at, now)) >= 8 then
    perform cloister.reject('cloister_full');
  end if;
  return invite.cloister_id;
end
$$;

-- Commands (dispatched by public.command) -------------------------------------------------

create function cloister.command_start_cloister(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  name text;
  new_id uuid;
begin
  perform cloister.check_keys(cmd, array[]::text[], array['display_name']);
  name := cloister.display_name(cmd->'display_name');
  perform cloister.settle_cloisters();
  if exists (select 1 from public.cloister_memberships m where m.user_id = uid) then
    perform cloister.reject('already_in_cloister');
  end if;
  insert into public.cloisters (created_at) values (cloister.server_now()) returning cloisters.id into new_id;
  perform cloister.add_membership(uid, new_id, name, true);
end
$$;

create function cloister.command_create_invite(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  m public.cloister_memberships;
  now timestamptz := cloister.server_now();
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  perform cloister.settle_cloisters();
  m := cloister.own_membership(uid);
  -- 122 random bits from the system's secure generator.
  insert into public.cloister_invites (token, cloister_id, created_by, created_at, expires_at)
  values (replace(gen_random_uuid()::text, '-', ''), m.cloister_id, uid, now, now + interval '7 days');
end
$$;

create function cloister.command_accept_invite(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  name text;
  cid uuid;
begin
  perform cloister.check_keys(cmd, array['token'], array['display_name']);
  if jsonb_typeof(cmd->'token') <> 'string' then
    perform cloister.reject('invalid_command');
  end if;
  name := cloister.display_name(cmd->'display_name');
  perform cloister.settle_cloisters();
  cid := cloister.check_invite(uid, cmd->>'token');
  perform cloister.add_membership(uid, cid, name, false);
end
$$;

-- Leaving loosens, so it takes effect at the leaver's next Workday Start, in their own settings
-- and time zone (ADR 0001, ADR 0005); with no Workdays set, at their next local midnight.
create function cloister.command_leave_cloister(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  m public.cloister_memberships;
  now timestamptz := cloister.server_now();
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  perform cloister.settle_cloisters();
  m := cloister.own_membership(uid);
  if m.leaving_effective_at is null then
    update public.cloister_memberships x
    set leaving_effective_at = coalesce(cloister.next_workday_start(uid, now),
                                        cloister.next_day_boundary(cloister.user_time_zone(uid), now))
    where x.user_id = uid;
  end if;
end
$$;

-- The Host removes a Friend at once, and the removed Friend is told.
create function cloister.command_remove_friend(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  m public.cloister_memberships;
  target uuid;
begin
  perform cloister.check_keys(cmd, array['account'], array[]::text[]);
  if jsonb_typeof(cmd->'account') <> 'string' then
    perform cloister.reject('invalid_command');
  end if;
  target := (cmd->>'account')::uuid;
  perform cloister.settle_cloisters();
  m := cloister.own_membership(uid);
  if not m.is_host then
    perform cloister.reject('not_host');
  end if;
  if target = uid then
    perform cloister.reject('invalid_command');  -- the Host leaves instead
  end if;
  delete from public.cloister_memberships x where x.user_id = target and x.cloister_id = m.cloister_id;
  if not found then
    perform cloister.reject('not_a_friend');
  end if;
  insert into public.cloister_removals (user_id, removed_at) values (target, cloister.server_now())
  on conflict (user_id) do update set removed_at = excluded.removed_at;
end
$$;

create function cloister.command_dismiss_removal_notice(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  delete from public.cloister_removals r where r.user_id = uid;
end
$$;

-- Reads -----------------------------------------------------------------------------------

-- The signed-in user's cloister:
--   {"cloister": null | {"id", "created_at",
--                        "friends": [{"account", "display_name", "host", "you", "joined_at",
--                                     "leaving_at"}],   -- longest-standing first
--                        "invites": [{"token", "expires_at"}]},  -- your own, still open
--    "removed_at": null | when the Host last removed you (until dismissed or you join again)}
-- Later work adds Receipts, Streaks and poses to each Friend; it never carries Intents, Slot
-- labels, Depth Ratings, Loose Ends or Blocklists.
create function public.cloister_view() returns jsonb
language plpgsql security definer
set search_path = ''
as $$
declare
  uid uuid := (select auth.uid());
  now timestamptz;
  cid uuid;
begin
  if uid is null then
    return null;
  end if;
  perform cloister.settle_cloisters();
  now := cloister.server_now();
  select m.cloister_id into cid from public.cloister_memberships m where m.user_id = uid;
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
            order by m.joined_at, m.joined_seq), '[]'::jsonb)
          from public.cloister_memberships m where m.cloister_id = c.id),
        'invites', (
          select coalesce(jsonb_agg(jsonb_build_object(
            'token', i.token, 'expires_at', cloister.rfc3339(i.expires_at))
            order by i.created_at desc, i.token), '[]'::jsonb)
          from public.cloister_invites i
          where i.cloister_id = c.id and i.created_by = uid and i.expires_at > now))
      from public.cloisters c where c.id = cid),
    'removed_at', (select cloister.rfc3339(r.removed_at) from public.cloister_removals r
                   where r.user_id = uid));
end
$$;

-- What an invited person sees before accepting:
--   {"outcome": "accepted", "reason": null, "expires_at",
--    "friends": [{"display_name", "host"}]}
-- or {"outcome": "rejected", "reason": <accept_invite's rejection>}.
create function public.invite_preview(token text) returns jsonb
language plpgsql security definer
set search_path = ''
as $$
declare
  uid uuid := (select auth.uid());
  cid uuid;
begin
  if uid is null then
    return jsonb_build_object('outcome', 'rejected', 'reason', 'not_signed_in');
  end if;
  perform cloister.settle_cloisters();
  begin
    cid := cloister.check_invite(uid, token);
  exception when sqlstate 'CL001' then
    return jsonb_build_object('outcome', 'rejected', 'reason', sqlerrm);
  end;
  return jsonb_build_object(
    'outcome', 'accepted',
    'reason', null,
    'expires_at', (select cloister.rfc3339(i.expires_at) from public.cloister_invites i
                   where i.token = invite_preview.token),
    'friends', (select coalesce(jsonb_agg(jsonb_build_object(
                  'display_name', m.display_name, 'host', m.is_host)
                  order by m.joined_at, m.joined_seq), '[]'::jsonb)
                from public.cloister_memberships m where m.cloister_id = cid));
end
$$;

revoke execute on function public.cloister_view(), public.invite_preview(text) from public, anon;
grant execute on function public.cloister_view(), public.invite_preview(text) to authenticated;
revoke execute on function cloister.my_cloister() from public, anon;
grant execute on function cloister.my_cloister() to authenticated;
