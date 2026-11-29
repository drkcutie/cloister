-- Sharing your Garth with your cloister (GLOSSARY "Reward", ADR 0006), pinned by
-- fixtures/garth/seen-by-the-cloister-only-when-shared.json.
--
-- Off by default. Two commands through public.command(), both applied at once:
--   share_garth         {}
--   stop_sharing_garth  {}
-- Stopping is a tightening; starting loosens only who can look, not any commitment, so ADR 0001
-- doesn't hold it back to tomorrow.
--
-- A shared Garth isn't added to public.cloister_view(): a Friend opens it on its own, from
-- their name, through public.friend_garth(account), so one Garth is ever shown at a time and
-- never next to another (ADR 0006). The cloister view and the Receipts don't change.

-- A row while the account shares its Garth; none (the default) while it doesn't.
create table public.garth_shares (
  user_id uuid primary key references auth.users (id) on delete cascade,
  shared_at timestamptz not null
);

-- Whether `account` is an active Friend in the signed-in user's cloister right now.
create function cloister.is_friend_now(account uuid) returns boolean
language sql stable security definer
set search_path = ''
as $$
  select exists (
    select 1 from public.cloister_memberships m
    where m.user_id = account
      and m.cloister_id = cloister.my_cloister()
      and cloister.membership_active(m.leaving_effective_at, cloister.server_now()))
$$;
revoke execute on function cloister.is_friend_now(uuid) from public, anon;
grant execute on function cloister.is_friend_now(uuid) to authenticated;

-- Your own row, and the rows of the Friends in your cloister now: so a client knows whose name
-- opens a Garth, and an account outside the cloister (a former Friend too) sees nobody's.
alter table public.garth_shares enable row level security;
create policy own_or_friends_select on public.garth_shares for select to authenticated
  using (user_id = (select auth.uid()) or cloister.is_friend_now(user_id));
revoke insert, update, delete, truncate on public.garth_shares from anon, authenticated;
grant select on public.garth_shares to authenticated;
alter publication supabase_realtime add table public.garth_shares;

create function cloister.command_share_garth(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  insert into public.garth_shares (user_id, shared_at) values (uid, cloister.server_now())
  on conflict (user_id) do nothing;
end
$$;

create function cloister.command_stop_sharing_garth(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  perform cloister.check_keys(cmd, array[]::text[], array[]::text[]);
  delete from public.garth_shares s where s.user_id = uid;
end
$$;

-- `account`'s Garth (public.garth()'s form) for the signed-in user, at server time, or null
-- unless it is your own or that of a Friend in your cloister now who shares it. Security definer
-- to read another account's records; it decides who may, and returns only the Garth.
create function public.friend_garth(account uuid) returns jsonb
language sql stable security definer
set search_path = ''
as $$
  select case
    when (select auth.uid()) is null then null
    when account = (select auth.uid())
         or (cloister.is_friend_now(account)
             and exists (select 1 from public.garth_shares s where s.user_id = account))
      then cloister.garth(account, cloister.server_now())
  end
$$;
revoke execute on function public.friend_garth(uuid) from public, anon;
grant execute on function public.friend_garth(uuid) to authenticated;
