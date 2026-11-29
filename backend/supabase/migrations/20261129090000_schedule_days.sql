-- A Schedule holds any days of the week, so its `weekdays` are `days` now (#17). The functions
-- that read the column are redefined as they stood, with the new name. `put_schedule` still
-- takes the old `weekdays` key from clients that predate the rename.

alter table public.schedules rename column weekdays to days;

CREATE OR REPLACE FUNCTION cloister.day_plan_command(uid uuid, cmd jsonb)
 RETURNS boolean
 LANGUAGE plpgsql
 SET search_path TO ''
AS $function$
declare
  kind text := cmd->>'type';
  plan_date date;
  iso_days smallint[];
begin
  case kind
  when 'write_day_plan' then
    perform cloister.check_keys(cmd, array['date', 'starts_at', 'ends_at', 'slots'], array[]::text[]);
    plan_date := (cmd->>'date')::date;
    if exists (select 1 from public.day_plans p where p.user_id = uid and p.date = plan_date) then
      update public.day_plans p
      set starts_at = (cmd->>'starts_at')::timestamptz, ends_at = (cmd->>'ends_at')::timestamptz,
          slots = cloister.command_slots(cmd->'slots')
      where p.user_id = uid and p.date = plan_date;
    else
      insert into public.day_plans (user_id, date, starts_at, ends_at, slots)
      values (uid, plan_date, (cmd->>'starts_at')::timestamptz, (cmd->>'ends_at')::timestamptz,
              cloister.command_slots(cmd->'slots'));
    end if;
  when 'put_schedule' then
    -- Clients from before the rename send the days as `weekdays`.
    if cmd ? 'weekdays' and not cmd ? 'days' then
      cmd := (cmd - 'weekdays') || jsonb_build_object('days', cmd->'weekdays');
    end if;
    perform cloister.check_keys(cmd, array['schedule_id', 'time_zone', 'days', 'starts', 'ends', 'slots'],
                                array[]::text[]);
    if jsonb_typeof(cmd->'days') <> 'array' or jsonb_typeof(cmd->'slots') <> 'array'
       or jsonb_typeof(cmd->'schedule_id') <> 'string' or jsonb_typeof(cmd->'time_zone') <> 'string'
       or jsonb_typeof(cmd->'starts') <> 'string' or jsonb_typeof(cmd->'ends') <> 'string'
       or exists (select 1 from jsonb_array_elements(cmd->'days') d where jsonb_typeof(d) <> 'number')
       or exists (select 1 from jsonb_array_elements(cmd->'slots') x
                  where jsonb_typeof(x) <> 'object'
                     or exists (select 1 from jsonb_object_keys(x) k
                                where k not in ('starts', 'ends', 'label', 'deep'))
                     or not (x ? 'starts' and x ? 'ends' and x ? 'label')
                     or jsonb_typeof(x->'starts') <> 'string' or jsonb_typeof(x->'ends') <> 'string'
                     or jsonb_typeof(x->'label') <> 'string'
                     or jsonb_typeof(coalesce(x->'deep', 'false')) <> 'boolean') then
      perform cloister.reject('invalid_command');
    end if;
    -- Clamped so any out-of-range number reads as out of range, not as an overflow.
    iso_days := array(select least(greatest(d::numeric, -1), 99)::smallint
                  from jsonb_array_elements_text(cmd->'days') d);
    if exists (select 1 from public.schedules s where s.user_id = uid and s.id = cmd->>'schedule_id') then
      update public.schedules s
      set time_zone = cmd->>'time_zone', days = iso_days,
          starts = cmd->>'starts', ends = cmd->>'ends', slots = cmd->'slots'
      where s.user_id = uid and s.id = cmd->>'schedule_id';
    else
      insert into public.schedules (user_id, id, time_zone, days, starts, ends, slots)
      values (uid, cmd->>'schedule_id', cmd->>'time_zone', iso_days,
              cmd->>'starts', cmd->>'ends', cmd->'slots');
    end if;
  else
    return false;
  end case;
  return true;
end
$function$;

CREATE OR REPLACE FUNCTION cloister.schedule_plan(uid uuid, d date)
 RETURNS jsonb
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
  select cloister.schedule_plan_of(s, d)
  from public.schedules s
  where s.user_id = uid and extract(isodow from d)::smallint = any (s.days)
  order by s.id
  limit 1
$function$;

CREATE OR REPLACE FUNCTION cloister.schedule_plan_in_force(uid uuid, d date, t_at timestamp with time zone)
 RETURNS jsonb
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
  select cloister.schedule_plan_of(s, d)
  from public.schedules s
  where s.user_id = uid and extract(isodow from d)::smallint = any (s.days)
    and (t_at at time zone s.time_zone)::date >= d
  order by s.id
  limit 1
$function$;

CREATE OR REPLACE FUNCTION cloister.schedule_writing()
 RETURNS trigger
 LANGUAGE plpgsql
 SET search_path TO ''
AS $function$
declare
  now timestamptz := cloister.server_now();
  today date;
  plan jsonb;
  new_minutes int;
begin
  if not exists (select 1 from pg_catalog.pg_timezone_names where name = new.time_zone) then
    perform cloister.reject('unknown_time_zone');
  end if;
  if not cloister.is_hhmm(new.starts) or not cloister.is_hhmm(new.ends) or new.ends <= new.starts
     or exists (select 1 from unnest(new.days) d where d is null or d not between 1 and 7)
     or cardinality(new.days) <> (select count(distinct d) from unnest(new.days) d) then
    perform cloister.reject('invalid_schedule');
  end if;
  if jsonb_typeof(new.slots) <> 'array' then
    perform cloister.reject('invalid_command');
  end if;
  if exists (select 1 from jsonb_array_elements(new.slots) x
             where not cloister.is_hhmm(x->>'starts') or not cloister.is_hhmm(x->>'ends')
                or cloister.trim_label(x->>'label') = '' or x->>'ends' <= x->>'starts'
                or x->>'starts' < new.starts or x->>'ends' > new.ends) then
    perform cloister.reject('invalid_slot');
  end if;
  new.slots := coalesce((
    select jsonb_agg(jsonb_build_object('starts', x->>'starts', 'ends', x->>'ends',
                                        'label', cloister.trim_label(x->>'label'),
                                        'deep', coalesce((x->>'deep')::boolean, false))
                     order by x->>'starts')
    from jsonb_array_elements(new.slots) x), '[]'::jsonb);
  if exists (select 1 from (
               select x->>'starts' as starts, lag(x->>'ends') over (order by x->>'starts') as prev_end
               from jsonb_array_elements(new.slots) x) y
             where y.starts < y.prev_end) then
    perform cloister.reject('slots_overlap');
  end if;
  if exists (select 1 from public.schedules s
             where s.user_id = new.user_id and s.id <> new.id and s.days && new.days) then
    perform cloister.reject('schedules_overlap');
  end if;
  new.days := array(select d from unnest(new.days) d order by d);
  if tg_op = 'UPDATE' then
    new.user_id := old.user_id;
    new.id := old.id;
    new.created_at := old.created_at;
    -- Today on the old Schedule keeps its plan when it is running, or when the change would cut
    -- its deep time: save it as its Day Plan.
    today := (now at time zone old.time_zone)::date;
    if extract(isodow from today)::smallint = any (old.days)
       and not exists (select 1 from public.day_plans p
                       where p.user_id = old.user_id and p.date = today) then
      plan := cloister.schedule_plan_of(old, today);
      new_minutes := case when extract(isodow from today)::smallint = any (new.days)
                          then (cloister.schedule_plan_of(new, today)->>'planned_deep_minutes')::int
                          else 0 end;
      if now < (plan->>'ends_at')::timestamptz
         and ((plan->>'starts_at')::timestamptz <= now
              or new_minutes < (plan->>'planned_deep_minutes')::int) then
        perform set_config('cloister.keeping_schedule_plan', 'on', true);
        insert into public.day_plans (user_id, date, starts_at, ends_at, slots)
        values (old.user_id, today, (plan->>'starts_at')::timestamptz,
                (plan->>'ends_at')::timestamptz, plan->'slots');
        perform set_config('cloister.keeping_schedule_plan', '', true);
      end if;
    end if;
  else
    new.created_at := now;
  end if;
  return new;
end
$function$;

CREATE OR REPLACE FUNCTION cloister.state_part_day_plans(uid uuid)
 RETURNS jsonb
 LANGUAGE sql
 STABLE
 SET search_path TO ''
AS $function$
  select coalesce((
      select jsonb_build_object('day_plans', jsonb_agg(jsonb_build_object(
        'date', to_char(date, 'YYYY-MM-DD'),
        'starts_at', cloister.rfc3339(starts_at),
        'ends_at', cloister.rfc3339(ends_at),
        'planned_deep_minutes', planned_deep_minutes,
        'slots', slots) order by date))
      from public.day_plans where user_id = uid
      having count(*) > 0), '{}'::jsonb)
  || coalesce((
      select jsonb_build_object('schedules', jsonb_agg(jsonb_build_object(
        'id', id, 'time_zone', time_zone, 'days', to_jsonb(days),
        'starts', starts, 'ends', ends, 'slots', slots) order by id collate "C"))
      from public.schedules where user_id = uid
      having count(*) > 0), '{}'::jsonb)
$function$;
