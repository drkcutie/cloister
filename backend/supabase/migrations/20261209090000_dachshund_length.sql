-- The Dachshund's length (ADR 0007, GLOSSARY "Dachshund"): 30 cm to start, plus 1 cm for every
-- Deep Hour ever, whatever the Depth Rating. The backend works it out from the Deep Sessions it
-- has recorded (ADR 0004), so it is the same on every Device and a modified client can't
-- inflate it. A Fell Off day or a Breach changes nothing. Pinned by fixtures/length, which the
-- Rust (cloister_core::length) and Kotlin (Review.length) engines run too.
--
-- public.garden() and public.friend_garden() carry it as `length`:
--   { "mm": 338, "today_mm": 15 }   -- 33.8 cm long, and today's (local) deep minutes added 1.5 cm
-- Millimetres, one for every whole 6 deep minutes. The deep minutes are the Garden's
-- (cloister.garden_growth); today's are cloister.deep_minutes_on for today's local date.

create function cloister.dachshund_length(uid uuid, t_at timestamptz) returns jsonb
language sql stable
set search_path = ''
as $$
  with m as (
    select g.deep_minutes as total,
           cloister.deep_minutes_on(uid, (t_at at time zone cloister.user_time_zone(uid))::date,
                                    t_at) as today
    from cloister.garden_growth(uid, t_at) g
  )
  select jsonb_build_object(
    'mm', 300 + m.total / 6,
    'today_mm', (300 + m.total / 6) - (300 + greatest(0, m.total - m.today) / 6))
  from m
$$;

revoke execute on function cloister.dachshund_length(uuid, timestamptz)
  from public, anon, authenticated;

-- As in 20261208090000, with the length beside the Garden and the Cat.
create or replace function public.garden() returns jsonb
language sql security definer
set search_path = ''
as $$
  select case when (select auth.uid()) is not null
              then cloister.garden((select auth.uid()), cloister.server_now())
                   || jsonb_build_object(
                        'length', cloister.dachshund_length((select auth.uid()),
                                                            cloister.server_now()),
                        'cat', jsonb_build_object(
                          'name', (select a.cat_name from public.accounts a
                                   where a.user_id = (select auth.uid())),
                          'pose', cloister.pose((select auth.uid()),
                                                cloister.own_latest_receipt((select auth.uid()),
                                                                            cloister.server_now()),
                                                cloister.server_now())))
         end
$$;

-- As in 20261208090000: a shared Garden shows the Dachshund's length too, as its owner sees it.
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
           || jsonb_build_object('length', cloister.dachshund_length(account,
                                                                     cloister.server_now()))
  end
$$;
