-- Frictionless Blocklists (#40), mirroring the Rust and Kotlin rules engines and pinned by
-- fixtures/rules (blocklist-pasted-urls, blocklist-default-list, blocklist-move-between-lists):
--   - a domain added to or removed from a Blocklist may be pasted as a URL;
--   - add_blocklist_entry without a Blocklist goes to the catalog's default one.
-- Block extras keep the stricter domain form (cloister.normalize_entry).

-- A pasted site as a Blocklist entry: drops a leading `scheme://`, credentials, a port, a path,
-- query or fragment, then normalizes as a domain and drops a leading `www.` unless only one
-- label would be left. Null when what is left isn't a domain.
create function cloister.normalize_site(input text) returns text
language plpgsql immutable
set search_path = ''
as $$
declare
  v text := regexp_replace(coalesce(input, ''), '^\s+|\s+$', '', 'g');
begin
  v := regexp_replace(v, '^[A-Za-z][A-Za-z0-9+.-]*://', '');
  v := substring(v from '^[^/?#]*');
  v := regexp_replace(v, '^.*@', '');
  v := substring(v from '^[^:]*');
  v := cloister.normalize_entry('domain', v);
  if v like 'www.%' and position('.' in substr(v, 5)) > 0 then
    v := substr(v, 5);
  end if;
  return v;
end
$$;

-- A Blocklist entry as added or removed.
create function cloister.normalize_listed_entry(kind text, input text) returns text
language sql immutable
set search_path = ''
as $$
  select case when kind = 'domain' then cloister.normalize_site(input)
              else cloister.normalize_entry(kind, input) end
$$;

-- The default Blocklist lives in the catalog --------------------------------------------------
alter table public.blocklists add column is_default boolean not null default false;

create or replace function cloister.load_catalog(doc jsonb) returns void
language plpgsql
set search_path = ''
as $$
begin
  delete from public.blocklists where true;
  delete from public.related_domains where true;
  insert into public.blocklists (id, kind, domains, apps, position, is_default)
  select l->>'id', l->>'kind',
         array(select jsonb_array_elements_text(l->'domains')),
         array(select jsonb_array_elements_text(l->'apps')),
         ord::int,
         l->>'id' = doc->>'default_blocklist'
  from jsonb_array_elements(doc->'blocklists') with ordinality as t(l, ord);
  insert into public.related_domains (domain, related)
  select key, array(select jsonb_array_elements_text(value))
  from jsonb_each(doc->'related_domains');
end
$$;

create or replace function public.catalog() returns jsonb
language sql stable
set search_path = ''
as $$
  select jsonb_build_object(
    'default_blocklist', (select id from public.blocklists where is_default),
    'blocklists', coalesce((
      select jsonb_agg(jsonb_build_object('id', id, 'kind', kind, 'domains', to_jsonb(domains),
                                          'apps', to_jsonb(apps)) order by position)
      from public.blocklists), '[]'::jsonb),
    'related_domains', coalesce((
      select jsonb_object_agg(domain, to_jsonb(related)) from public.related_domains), '{}'::jsonb))
$$;

-- Commands ------------------------------------------------------------------------------------

create or replace function cloister.command_add_blocklist_entry(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  v_kind text;
  v_list text;
  v_entry text;
begin
  perform cloister.check_keys(cmd, array['kind', 'entry'], array['blocklist']);
  if not cmd ? 'blocklist' then
    cmd := cmd || jsonb_build_object('blocklist', (select b.id from public.blocklists b where b.is_default));
  end if;
  v_kind := cloister.entry_kind(cmd);
  v_list := cmd->>'blocklist';
  perform cloister.check_blocklist(v_list);
  v_entry := cloister.normalize_listed_entry(v_kind, cmd->>'entry');
  if v_entry is null then
    perform cloister.reject('invalid_entry');
  end if;
  delete from public.blocklist_removals r
  where r.user_id = uid and r.blocklist = v_list and r.kind = v_kind and r.entry = v_entry;
  -- Listed before any removal (built-in or added already): nothing to add.
  if not cloister.entry_listed(uid, v_list, v_kind, v_entry, '-infinity') then
    insert into public.blocklist_entries (user_id, blocklist, kind, entry)
    values (uid, v_list, v_kind, v_entry);
  end if;
end
$$;

create or replace function cloister.command_remove_blocklist_entry(uid uuid, cmd jsonb) returns void
language plpgsql
set search_path = ''
as $$
declare
  v_kind text;
  v_list text := cmd->>'blocklist';
  v_entry text;
begin
  perform cloister.check_keys(cmd, array['blocklist', 'kind', 'entry'], array[]::text[]);
  v_kind := cloister.entry_kind(cmd);
  perform cloister.check_blocklist(v_list);
  v_entry := cloister.normalize_listed_entry(v_kind, cmd->>'entry');
  if v_entry is null then
    perform cloister.reject('invalid_entry');
  end if;
  if not cloister.entry_listed(uid, v_list, v_kind, v_entry, cloister.server_now()) then
    perform cloister.reject('unknown_entry');
  end if;
  insert into public.blocklist_removals (user_id, blocklist, kind, entry, effective_at)
  values (uid, v_list, v_kind, v_entry, 'infinity')
  on conflict do nothing;  -- already pending: its date stays
end
$$;
