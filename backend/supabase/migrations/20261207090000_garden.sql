-- The Garth is renamed Garden (GLOSSARY "Reward", ADR 0006): the expand step. The Garden names
-- are added beside the Garth ones and do the work; the Garth names become thin aliases of them,
-- so a client still on the Garth names reads and changes the very same Garden. Pinned by
-- fixtures/garden and the cloister_garden Seam 2 tests, which run against both names. A later
-- migration drops the Garth names once no client calls them.
--
--   public.garden()                 (was public.garth())
--   public.friend_garden(account)   (was public.friend_garth(account))
--   share_garden, stop_sharing_garden commands (were share_garth, stop_sharing_garth)
--   public.garden_shares            (was public.garth_shares, now a view of it)
--
-- Nothing else changes: a Garden only grows, and sharing or stopping applies at once. The
-- internals (cloister.garth*, public.garth_pieces) keep their names; no client sees them.

-- The sharing switch: a row while the account shares its Garden, none (the default) while it
-- doesn't. Renaming keeps its rows, its row-level security (your own row and those of the
-- Friends in your cloister now), its grants (select only) and its place in the
-- supabase_realtime publication.
alter table public.garth_shares rename to garden_shares;

-- The old name, for clients that still read it: the same rows, filtered by the same row-level
-- security as the reader (security_invoker), and read-only. A view isn't in the Realtime
-- publication; no client listens on garth_shares.
create view public.garth_shares with (security_invoker = true) as
  select s.user_id, s.shared_at from public.garden_shares s;
revoke all on public.garth_shares from public, anon, authenticated;
grant select on public.garth_shares to authenticated;

-- share_garden {} and stop_sharing_garden {}, through public.command(), both applied at once
-- (stopping is a tightening; starting loosens only who can look, so ADR 0001 doesn't hold it
-- back). Repeating either changes nothing.
create function cloister.command_share_garden(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  insert into public.garden_shares (user_id, shared_at) values (uid, cloister.server_now())
  on conflict (user_id) do nothing;
end
$$;

create function cloister.command_stop_sharing_garden(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  delete from public.garden_shares s where s.user_id = uid;
end
$$;

create or replace function cloister.command_share_garth(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.command_share_garden(uid, cmd);
end
$$;

create or replace function cloister.command_stop_sharing_garth(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.command_stop_sharing_garden(uid, cmd);
end
$$;

-- The signed-in user's own Garden (cloister.garth) with their Cat, at server time. Security
-- definer so that cloister.garth can record what it earned; it only ever reads auth.uid()'s, so
-- no account can read another's.
create function public.garden() returns jsonb
language sql security definer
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
revoke execute on function public.garden() from public, anon;
grant execute on function public.garden() to authenticated;

-- `account`'s Garden (public.garden()'s form, without the Cat) for the signed-in user, at server
-- time, or null unless it is your own or that of a Friend in your cloister now who shares it.
-- Security definer to read another account's records; it decides who may, and returns only the
-- Garden. A shared Garden isn't in public.cloister_view(): it is opened on its own (ADR 0006).
create function public.friend_garden(account uuid) returns jsonb
language sql security definer
set search_path = ''
as $$
  select case
    when (select auth.uid()) is null then null
    when account = (select auth.uid())
         or (cloister.is_friend_now(account)
             and exists (select 1 from public.garden_shares s where s.user_id = account))
      then cloister.garth(account, cloister.server_now())
  end
$$;
revoke execute on function public.friend_garden(uuid) from public, anon;
grant execute on function public.friend_garden(uuid) to authenticated;

-- The Garth names answer with the Garden ones. Their grants are kept (authenticated only).
create or replace function public.garth() returns jsonb
language sql
set search_path = ''
as $$ select public.garden() $$;

create or replace function public.friend_garth(account uuid) returns jsonb
language sql
set search_path = ''
as $$ select public.friend_garden(account) $$;
