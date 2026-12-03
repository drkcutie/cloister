-- The Dachshund's length never shrinks (ADR 0007), not even when a Schedule edit lowers past deep
-- minutes: the Deep Sessions of a day with no saved Day Plan are its Schedule's deep Slots, so a
-- Schedule that loses a deep Slot counts those past days afresh with less.
--
-- The backend keeps a per-account high-water mark of the length and shows the greater of it and
-- the length worked out now. The mark is raised whenever the length is worked out (every
-- public.garden() and public.friend_garden() read) and just before any change to the account's
-- Schedules, so a length is kept even if no Device read it before the edit. `today_mm` is still
-- what today's deep minutes added to the length worked out now.
--
-- The shared fixtures (fixtures/length) pin the length worked out from a state; the mark is the
-- backend's alone, tested in desktop/crates/cloister-sync/tests/cloister_garden.rs.

-- The length for `deep_minutes` ever, in millimetres: 30 cm, plus one for every whole 6 deep
-- minutes (1 cm a Deep Hour). The one place the formula is written.
create function cloister.length_mm(deep_minutes int) returns int
language sql immutable
set search_path = ''
as $$
  select 300 + greatest(0, deep_minutes) / 6
$$;

-- The longest each account's Dachshund has been, in millimetres. Clients neither read nor write
-- it; they see it through public.garden() and public.friend_garden().
create table public.dachshund_length_marks (
  user_id uuid primary key references auth.users (id) on delete cascade,
  mm int not null
);
alter table public.dachshund_length_marks enable row level security;
revoke all on public.dachshund_length_marks from anon, authenticated;

-- The length at `t_at`, in the fixtures/length JSON form: the greater of the mark and the length
-- worked out now, which raises the mark. Security definer to record; only public.garden(),
-- public.friend_garden() and the Schedule trigger call it.
create or replace function cloister.dachshund_length(uid uuid, t_at timestamptz) returns jsonb
language plpgsql volatile security definer
set search_path = ''
as $$
declare
  total int;
  today int;
  worked int;
  kept int;
begin
  select g.deep_minutes into total from cloister.garden_growth(uid, t_at) g;
  today := cloister.deep_minutes_on(uid, (t_at at time zone cloister.user_time_zone(uid))::date,
                                    t_at);
  worked := cloister.length_mm(total);
  insert into public.dachshund_length_marks as m (user_id, mm) values (uid, worked)
  on conflict (user_id) do update set mm = greatest(m.mm, excluded.mm)
  returning m.mm into kept;
  return jsonb_build_object(
    'mm', kept,
    'today_mm', worked - cloister.length_mm(total - today));
end
$$;

revoke execute on function cloister.dachshund_length(uuid, timestamptz)
  from public, anon, authenticated;

-- Before a Schedule changes, keep the length as it stands.
create function cloister.keep_length_before_schedule_change() returns trigger
language plpgsql security definer
set search_path = ''
as $$
begin
  if tg_op = 'DELETE' then
    perform cloister.dachshund_length(old.user_id, cloister.server_now());
    return old;
  end if;
  perform cloister.dachshund_length(new.user_id, cloister.server_now());
  return new;
end
$$;

revoke execute on function cloister.keep_length_before_schedule_change()
  from public, anon, authenticated;

create trigger keep_length_before_schedule_change
  before insert or update or delete on public.schedules
  for each row execute function cloister.keep_length_before_schedule_change();
