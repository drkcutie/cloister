# Shared rules scenarios (Seam A)

Every file in `fixtures/rules/*.json` is a scenario for the **rules engine**. The same files are run
against every implementation of the rules:

| Implementation | Runner |
| --- | --- |
| Rust (`desktop/crates/cloister-core`) | `desktop/crates/cloister-core/tests/fixtures.rs` (`cargo test -p cloister-core`) |
| Kotlin (Android) | `android/core/src/test/kotlin/dev/cloister/core/SharedFixturesTest.kt` (`cd android && ./gradlew :core:test`) |
| Postgres triggers (Supabase) | `desktop/crates/cloister-sync/tests/postgres_fixtures.rs` (`backend/scripts/test.sh`, needs Docker) |

A rule is done when every runner agrees on every scenario. Don't copy fixtures into other
directories: point each runner at this directory.

The built-in Blocklists and the related-domain map that the scenarios rely on live in
[`shared/blocklists.json`](../shared/blocklists.json); every engine loads the same file.

## Scenario format

```jsonc
{
  "name": "block-cannot-be-shortened",      // unique, matches the file name
  "description": "One sentence: the rule this scenario pins down.",
  "initial_state": { "blocks": [] },         // a State, in the engine's JSON form (below)
  "steps": [
    {
      "server_time": "2026-01-05T09:00:00Z", // RFC 3339, UTC. The only clock the engine sees.
      "command": { "type": "start_block", "block_id": "b1", "minutes": 60 }, // optional
      "expect": {
        "outcome": "accepted",               // or "rejected"; required when there is a command
        "reason": null,                      // the rejection code when "rejected"
        "state": { "blocks": [ ... ] },      // optional: the whole state after this step
        "enforcement": { ... }               // optional: see below
      }
    },
    {
      "server_time": "2026-01-05T10:00:00Z", // a step with no command just asks
      "expect": { "enforcement": { "blocked_domains": [] } } // "what is enforced now?"
    }
  ]
}
```

Runner semantics, which every runner must follow:

1. Start from `initial_state`.
2. For each step in order: if it has a `command`, call `decide(state, command, server_time)`,
   check `outcome`/`reason`, and carry the returned state forward. Without a command, call
   `enforcement(state, server_time)`.
3. A rejected command must leave the state unchanged (runners assert this on every rejection).
4. `expect.state` is compared as JSON, exactly (key order doesn't matter).
5. Unknown keys anywhere in a scenario are an error, so typos fail loudly.

### Enforcement expectations

All keys are optional; only the ones present are checked.

| Key | Meaning |
| --- | --- |
| `blocked_domains` | Exact set of blocked domains (order ignored). |
| `blocked_domains_include` | These domains must be in the set. |
| `blocked_domains_exclude` | These domains must not be in the set. |
| `blocked_apps` | Exact set of blocked apps (order ignored). |
| `ritual` | Ritual screen state: `none`, `due`, `delayed`, `completed` or `missed`. |

A blocked domain always covers its subdomains, so `youtube.com` in the set blocks
`m.youtube.com`. Related domains (`youtu.be`, `googlevideo.com`...) are listed explicitly.

## JSON forms

**State**

```json
{
  "blocks": [
    {
      "id": "b1",
      "starts_at": "2026-01-05T09:00:00Z",
      "ends_at": "2026-01-05T10:00:00Z",
      "blocklists": ["forums", "news", "shopping", "social", "video"],
      "deep": true,
      "intent": "Draft chapter 3",
      "depth_rating": 4
    }
  ]
}
```

`intent` and `depth_rating` are omitted when absent (a plain Block, or a Deep Session not yet rated).

`day_plans` and `schedules` are omitted when empty, so a state with only Blocks reads as above:

```json
{
  "blocks": [],
  "day_plans": [
    {
      "date": "2026-01-05",
      "starts_at": "2026-01-05T08:00:00Z",
      "ends_at": "2026-01-05T17:00:00Z",
      "planned_deep_minutes": 150,
      "slots": [
        { "id": "s1", "starts_at": "2026-01-05T08:00:00Z", "ends_at": "2026-01-05T10:30:00Z",
          "label": "Draft chapter 3", "deep": true, "depth_rating": 4 },
        { "id": "s2", "starts_at": "2026-01-05T11:00:00Z", "ends_at": "2026-01-05T12:00:00Z",
          "label": "Email and chat", "deep": false }
      ]
    }
  ],
  "schedules": [
    {
      "id": "weekdays", "time_zone": "UTC", "days": [1, 2, 3, 4, 5],
      "starts": "08:00", "ends": "17:00",
      "slots": [ { "starts": "08:00", "ends": "11:00", "label": "Deep work", "deep": true } ]
    }
  ]
}
```

- Day Plans are sorted by `date`, their Slots by start; Schedules by `id`, their Slots by start
  and `days` ascending (ISO: 1 = Monday ... 7 = Sunday). Labels are trimmed. Before the rename
  `days` was `weekdays`; every engine still reads that name in state and in `put_schedule`.
- A Day Plan's `starts_at`/`ends_at` are the Workday's bounds. Without settings they are given with the
  plan; with settings they must match them (see **Settings and Evening Lockdown**).
- `planned_deep_minutes` is the total length of the deep Slots, in minutes.
- A deep Slot **is** a Deep Session from its start to its end: it blocks the Distraction List
  (like a deep Block with no extra Blocklists) and takes a Depth Rating by its Slot id. It is
  not copied into `blocks`.
- A date with no saved Day Plan runs on the Schedule covering its weekday. Times in a Schedule
  are local to its `time_zone` (IANA); the Schedule's plan for a date has Slot ids
  `<schedule id>-<date>-<n>` (n from 1, in order of start). Enforcement uses, for each
  Schedule, the current date in its time zone.

`blocklists` is sorted. Blocks are kept after they end (they are history, and later rules need them).

A Block may also have `extra_domains` and `extra_apps` (sorted; omitted when empty) and `quit_social: true`
(omitted when false). The state may also have (each omitted when empty / UTC):

```json
{
  "time_zone": "America/New_York",
  "blocklist_entries": [{ "blocklist": "work", "kind": "domain", "entry": "figma.com" }],
  "blocklist_removals": [{ "blocklist": "forums", "kind": "domain", "entry": "reddit.com", "effective_at": "2026-01-06T05:00:00Z" }],
  "blocklist_opt_outs": [{ "blocklist": "news", "effective_at": "2026-01-06T05:00:00Z" }]
}
```

Breaches are listed as `"breaches": [{ "id": "phone-1", "kind": "vpn_turned_off", "occurred_at": "..." }]`
(omitted when empty), sorted by `occurred_at`, then `id`.

**Settings** (each omitted until first set):

```json
{
  "settings": { "workdays": [1, 2, 3, 4, 5], "workday_start": "09:00", "shutdown_time": "17:00" },
  "pending_settings": { "workdays": [1, 2, 3, 4, 5, 6], "workday_start": "08:00", "shutdown_time": "17:00",
                        "effective_at": "2026-01-07T05:00:00Z" }
}
```

`"settings_since": "2026-01-05T14:00:00Z"` (omitted when unknown) is when the first settings were made; `change_settings`
records it with the first settings and never changes it. A ritual due before it doesn't exist (see **Shutdown Ritual**).
Without it, every Workday counts.

`"past_settings": [{ "workdays": [1, 2, 3, 4, 5], "workday_start": "09:00", "shutdown_time": "17:00", "until": "..." }]`
(omitted when empty) is the settings history, sorted by `until`: each entry was in force from the previous entry's `until`
(or always, for the first) until its own. `change_settings` appends to it when it replaces the settings in force: first,
if pending settings had taken effect and differ from the stored `settings`, the stored ones until the pending
`effective_at`; then, if the new settings differ from the ones in force, those until server time (an entry is not added
when the last one already ends at or after that time). The settings in force at a time `t` are the first history entry
with `until > t`, else as below.

`workdays` are ISO weekdays, sorted; times are local `HH:MM` in the state's `time_zone`. `settings` are the ones
in force as of the last `change_settings`; `pending_settings`, once `effective_at` has passed, replace them (an
engine computes this from the time; nothing rewrites the state until the next `change_settings`).

**Shutdown Ritual records** (each omitted when empty):

```json
{
  "loose_ends": [{ "id": "l1", "text": "Send the invoice", "captured_at": "2026-01-05T17:02:00Z" }],
  "rituals": [{ "date": "2026-01-05", "completed_at": "2026-01-05T17:10:00Z" }],
  "shutdown_delays": [{ "date": "2026-01-05", "used_at": "2026-01-05T16:00:00Z" }]
}
```

**Weekly Deep Hours target** (each omitted until set):

```json
{
  "weekly_target": { "hours": 20 },
  "pending_weekly_target": { "hours": 15, "effective_at": "2026-01-12T05:00:00Z" }
}
```

`weekly_target` is the target in force as of the last change; `pending_weekly_target`, once `effective_at` has
passed, replaces it (computed from the time, like `pending_settings`).

`loose_ends` are sorted by `(captured_at, id)`; `rituals` (completed ones only) and `shutdown_delays` by `date`, the
local Workday they belong to.

Entries and removals are sorted by `(blocklist, kind, entry)` in byte order (`app` before `domain`), opt-outs by
`blocklist`. Removals and opt-outs stay after they take effect; adding the entry again (or opting in) deletes them.

**Commands** (`type` selects the command; unknown fields are errors)

| `type` | Fields | Notes |
| --- | --- | --- |
| `start_block` | `block_id`, `minutes`, `deep` (default `true`), `blocklists` (extra lists, default `[]`), `confirm_long` (default `false`), `client_time` (optional, ignored), `intent` (optional) | Starts at `server_time`. The Distraction List is always included. The Intent is trimmed; a blank one is dropped. |
| `extend_block` | `block_id`, `ends_at` | Moves the end of an active Block later. The 24-hour cap still applies to the whole Block. |
| `cancel_block` | `block_id` | Always rejected: a Block can't be cancelled. |
| `record_depth_rating` | `block_id`, `rating` | Records a Deep Session's Depth Rating (1 to 5), once, at or after its end. `block_id` may be a deep Slot's id. |
| `write_day_plan` | `date`, `starts_at`, `ends_at`, `slots` (each `id`, `starts_at`, `ends_at`, `label`, `deep` (default `false`)) | Saves the Day Plan for `date`, replacing a saved one. Depth Ratings of unchanged Slots are kept. |
| `put_schedule` | `schedule_id`, `time_zone`, `days`, `starts`, `ends`, `slots` (each `starts`, `ends`, `label`, `deep` (default `false`)) | Creates or replaces a Schedule. If today (in the old Schedule's time zone) runs on the old Schedule with no saved plan and its plan hasn't ended, that plan is first saved as today's Day Plan when it has started, or when the new Schedule would give today fewer Planned Deep Minutes (none if it no longer covers today). So a change never cuts today's deep time; it applies from the next day. |
| `add_blocklist_entry` | `blocklist` (optional), `kind` (`domain` or `app`), `entry` | Adds to a Blocklist; without `blocklist`, to the catalog's `default_blocklist` (Social). Applies immediately, also to running Blocks. Cancels a removal of the same entry. Adding an entry already listed changes nothing. There is no move: moving an entry is an addition to the new list (now) plus a removal from the old one (tomorrow). |
| `remove_blocklist_entry` | `blocklist`, `kind`, `entry` | Stores a removal that takes effect at the next day boundary. Removing an entry whose removal is pending changes nothing (the date stays). |
| `opt_out_of_blocklist` | `blocklist` | Distraction List categories only. From the next day boundary, new Blocks leave the category out. A running Block keeps it. |
| `opt_in_to_blocklist` | `blocklist` | Drops an opt-out, pending or in force. Applies immediately, also to running Blocks. |
| `change_settings` | `workdays`, `workday_start`, `shutdown_time`, `time_zone` (optional) | See **Settings and Evening Lockdown** below. |
| `capture_loose_end` | `loose_end_id`, `text` | Adds a Loose End at server time. The text is trimmed and must be 1 to 500 characters. |
| `close_loose_end` | `loose_end_id` | Removes a Loose End from the list. |
| `use_shutdown_delay` | (none) | See **Shutdown Ritual** below. |
| `complete_ritual` | `typed`, `weekly_target` (optional, hours) | Completes the due ritual. See **Shutdown Ritual** below. |
| `set_weekly_target` | `hours` | See **Weekly Deep Hours target** below. |
| `start_quit_social_block` | `block_id`, `confirm_long` (default `false`, must be `true`) | A 30-day plain Block of the Social list only (`quit_social: true`): the one exception to the 24-hour cap. Can't be extended (any end past 24 hours is `block_too_long`). |
| `record_breach` | `breach_id`, `kind` (`vpn_turned_off` or `app_blocker_turned_off`), `client_time` (optional, ignored) | Records a Breach at server time. The same `breach_id` again changes nothing, so a Device can resend it. Enforcement is unchanged: recording is the only consequence. |

`start_block` also takes `extra_domains` and `extra_apps` (default `[]`): sites and apps blocked for that Block only.
Domains are trimmed, lower-cased and lose a trailing dot; they need two or more labels of `a-z`, `0-9` and inner `-`
(at most 63 characters each, 253 in all). Apps are trimmed and 1 to 200 characters. Extras are deduplicated and sorted.

A domain given to `add_blocklist_entry` or `remove_blocklist_entry` may be a pasted URL. After trimming, it loses a
leading `scheme://` (a letter, then letters, digits, `+`, `-` or `.`), everything from the first `/`, `?` or `#`,
credentials up to the last `@`, and a port (everything from the first `:`). It is then normalized as above, and a
leading `www.` is dropped when what is left still has two labels (`www.com` stays). Block extras keep the form above.

**Day boundary.** A loosening change made at server time `t` takes effect at the first local midnight after `t` in
the state's `time_zone` (IANA, default `UTC`). A midnight skipped by a clock change maps to the first instant after it.

**What a Block enforces.** For each active Block: its `blocklists`, plus (unless it is the Quit-Social Block) every
Distraction List category not opted out at that moment, plus its extras. For each of those Blocklists: the built-in
entries and `blocklist_entries`, minus removals whose `effective_at` has passed. Then related domains are added. A running deep Slot counts as a
deep Block started at the Slot's start: the categories not opted out then (and, like any Block, those not opted out now).

**Settings and Evening Lockdown.** `change_settings` first works out the settings in force now (the pending ones
if their `effective_at` has passed). Without any, the requested settings apply at once. Otherwise the new
`settings` are the stricter of the two field by field: Workdays in both, the later Workday Start, the earlier
Shutdown Time; but if that Workday Start is not before that Shutdown Time, the times in force are kept (only the
Workdays tighten now), so every Workday keeps working time and a ritual that lapses. If that differs from the
request, the request becomes `pending_settings` from the next day boundary (replacing any earlier pending ones);
otherwise there are no pending settings. `time_zone` is taken only while no settings exist; after that a
different one is `time_zone_cannot_change`.

With settings in force at time `t`, local to `time_zone`: if the date isn't a Workday it is a **Rest Day**;
else, before Workday Start or from Shutdown Time on, it is **Evening Lockdown**. During either, every Blocklist of
kind `work` and every Distraction List category in force are enforced (as if a Block held them), and
`start_block` with `deep: true` is rejected (`rest_day` or `evening_lockdown`; checked after `duplicate_block`).
A plain Block still starts. Deep Slots and running Blocks are untouched.

**Which settings a date uses** (its Workday and bounds, for `write_day_plan`, the ritual and the next Workday Start):
a date whose local midnight is after server time uses the settings in force at that midnight. A date that has begun
uses the settings in force at its local midnight (from `past_settings`), except that today uses the settings in force
now when they keep it a Workday. So removing a Workday makes today a Rest Day for Evening Lockdown at once, but today's
ritual and past Missed Rituals stay.

With settings, `write_day_plan` for a Rest Day is `rest_day`, and its `starts_at`/`ends_at` must equal that
date's Workday Start and Shutdown Time (else `invalid_day_plan`), using the settings that date uses (above). These checks come before the other Day Plan checks.

**Shutdown Ritual.** Every Workday (under the settings, as `write_day_plan` sees them) has a ritual, due at its
Shutdown Time, or 30 minutes later if a Shutdown Delay was used for that date. The ritual in question at time `t` is
the latest one due at or before `t` (looking back 15 days). It **lapses** at the first Workday Start after it became
due (the next Workday Start). Its screen state (`ritual` in Enforcement), checked in this order:

1. `delayed`: a Shutdown Delay was used for today (local) at or before `t`, and today's ritual isn't due yet.
2. `none`: no ritual has become due, or the latest one was completed and has lapsed.
3. `completed`: the latest one was completed and hasn't lapsed.
4. `due`: it wasn't completed and hasn't lapsed.
5. `missed`: it wasn't completed and has lapsed: a **Missed Ritual** (only completions are stored; a Missed Ritual is
   a Workday whose ritual lapsed with none). The day then runs on its saved Day Plan or its Schedule, as always.

A ritual is only a ritual if it becomes due at or after `settings_since` (when present), so a new account
never starts with a Missed Ritual; Evening Lockdown still runs on the clock.

`complete_ritual` checks, in order: a ritual has become due and hasn't lapsed (`ritual_not_due`), it isn't completed
(`ritual_already_completed`, checked before the lapse), a Loose End was captured at or after it became due
(`loose_end_required`), then for the Workday of the next Workday Start (skipped if there is none in two weeks): a saved
Day Plan (`day_plan_required`) with at least one deep Slot (`deep_slot_required`) whose Slots run end to end from its
`starts_at` to its `ends_at` (`workday_not_covered`); then the **Weekly Review**: if the ritual's date is the
last Workday of its ISO week (no later day of that week is a Workday, as `write_day_plan` sees them),
`weekly_target` is required (`weekly_review_required`), otherwise it is refused (`weekly_review_not_due`), and it
must be 1 to 100 (`invalid_weekly_target`); finally `typed` is exactly `Shutdown complete`
(`confirmation_mismatch`). It records `{date, completed_at}`, then applies `weekly_target` as `set_weekly_target`
would.

`use_shutdown_delay` checks: settings exist (`no_shutdown_time`); today (local) is a Workday (`rest_day`) and the time
is from its Workday Start until 30 minutes after its Shutdown Time (`evening_lockdown`), so it can also be used from
the ritual; today's ritual isn't completed (`ritual_already_completed`); and no delay yet in the ISO week of today's
local date (`shutdown_delay_used`). It records `{date: today (local), used_at}`. That day, Evening Lockdown starts 30
minutes after Shutdown Time (local wall time, so it may run past midnight) and the ritual is due then; used after
Shutdown Time, it lifts Evening Lockdown until then. Deep Sessions may start in those 30 minutes. A Loose End for the
ritual must then be captured after the new due time.

**Weekly Deep Hours target.** `set_weekly_target` takes `hours` from 1 to 100 (`invalid_weekly_target`). Without a
target in force it applies at once. Otherwise the new `weekly_target` is the higher of the one in force and the
request (raising applies now); if that differs from the request, the request becomes `pending_weekly_target` from the
next **week boundary** (the first local Monday midnight after server time, in `time_zone`), replacing any earlier
pending one; otherwise there is none.

**The ratchet** (`write_day_plan`). The plan in force for the date is the saved one, or the
Schedule's once the date has begun in the Schedule's time zone (local midnight; before that the Schedule is only a draft). Against
it, checked in this order after the shape checks: every deep Slot that has started must appear
unchanged (`deep_session_has_started`); a deep Slot starting before server time must be an
unchanged deep Slot (`slot_in_the_past`); Planned Deep Minutes must not go down
(`slot_cannot_be_removed`).

**Rejection reasons** (stable codes; UI copy is mapped from these, never shown raw)

| Code | When |
| --- | --- |
| `invalid_length` | `minutes` is zero or negative. |
| `block_too_long` | The Block would be longer than 24 hours. |
| `confirmation_required` | The Block is longer than 4 hours and `confirm_long` is not `true`. |
| `duplicate_block` | A Block with this `block_id` already exists. |
| `unknown_block` | No Block has this `block_id`. |
| `unknown_blocklist` | An extra Blocklist id isn't in the catalog. |
| `block_cannot_be_shortened` | `extend_block` would move the end earlier. The same end is accepted and changes nothing. |
| `block_has_ended` | `extend_block` on a Block that has already ended. |
| `block_cannot_be_cancelled` | Any `cancel_block`. |
| `not_a_deep_session` | `record_depth_rating` on a plain Block. |
| `deep_session_not_ended` | `record_depth_rating` before the Deep Session's end. |
| `invalid_depth_rating` | `rating` is outside 1 to 5. |
| `depth_rating_already_recorded` | The Deep Session already has a Depth Rating. |
| `invalid_entry` | A Blocklist entry or a Block extra isn't a valid domain or app. Checked after `unknown_blocklist`, before `duplicate_block` / `unknown_entry`. |
| `unknown_entry` | `remove_blocklist_entry` of an entry the Blocklist doesn't hold now (never listed, or already removed). |
| `cannot_opt_out` | `opt_out_of_blocklist` of a Blocklist that isn't a Distraction List category (the Work List). |
| `invalid_day_plan` | The Day Plan ends at or before its start, or is longer than 24 hours. |
| `invalid_slot` | A Slot's label is blank, it ends at or before its start, or it lies outside its day (for a Schedule: a time that isn't `HH:MM`). |
| `slots_overlap` | Two Slots overlap (touching is fine). |
| `duplicate_slot` | A Slot id repeats, or is used by a Slot of another day or by a Block. (`start_block` with a Slot's id is `duplicate_block`.) |
| `deep_session_has_started` | A deep Slot that has started would change or go. |
| `slot_in_the_past` | A new or changed deep Slot would start before server time. |
| `slot_cannot_be_removed` | Planned Deep Minutes would go down. |
| `invalid_schedule` | Weekdays outside 1 to 7 or repeated, `starts`/`ends` not `HH:MM` (00:00 to 23:59), or the day ends at or before its start. |
| `unknown_time_zone` | `time_zone` isn't an IANA time zone. |
| `schedules_overlap` | Another Schedule already covers one of the weekdays. |
| `evening_lockdown` | `start_block` of a Deep Session during Evening Lockdown. |
| `rest_day` | `start_block` of a Deep Session on a Rest Day, or `write_day_plan` for a Rest Day. |
| `invalid_settings` | Workdays outside 1 to 7 or repeated, a time that isn't `HH:MM`, or Workday Start not before Shutdown Time. |
| `invalid_loose_end` | A Loose End's text is blank or over 500 characters (after trimming), or its id is blank. |
| `duplicate_loose_end` | A Loose End with this id exists. |
| `unknown_loose_end` | No Loose End has this id. |
| `no_shutdown_time` | `use_shutdown_delay` before any settings exist. |
| `shutdown_delay_used` | A Shutdown Delay was already used in this ISO week. |
| `ritual_not_due` | `complete_ritual` with no ritual due (none yet, or it lapsed). |
| `ritual_already_completed` | `complete_ritual` when the latest ritual is completed. |
| `loose_end_required` | No Loose End captured since the ritual became due. |
| `day_plan_required` | The next Workday has no saved Day Plan. |
| `deep_slot_required` | The next Workday's Day Plan has no deep Slot. |
| `workday_not_covered` | The next Workday's Slots leave a gap, or don't reach its start or end. |
| `confirmation_mismatch` | `typed` isn't exactly `Shutdown complete`. |
| `invalid_weekly_target` | A weekly target outside 1 to 100 hours. |
| `weekly_review_required` | `complete_ritual` on the last Workday of the week without `weekly_target`. |
| `weekly_review_not_due` | `complete_ritual` with `weekly_target` on another day. |
| `time_zone_cannot_change` | `change_settings` with a different `time_zone` once settings exist. |

`change_settings` checks: time zone known, then the settings' shape, then a time zone change.
Checks run in this order: day bounds, Slots, overlap, ids, then the ratchet; for Schedules:
time zone, weekdays and times, Slots, overlap, other Schedules.

## Scoreboard scenarios (`fixtures/review`)

`fixtures/review/*.json` pin the scoreboard and Weekly Review figures (`week_summary` in Rust, `Review.weekSummary` in
Kotlin, `public.week_summary()` in Postgres, which Receipts are counted with). Each file is `{name, description, state, at, expect}`; `expect` is the
summary for the ISO week (local) holding `at`, compared as JSON exactly:

| Key | Meaning |
| --- | --- |
| `week_start` | The Monday (local date). |
| `target_hours` / `next_week_target_hours` | The target in force at `at` / at the next week boundary; `null` when none. |
| `deep_minutes_by_day` | Seven local days, Monday first: minutes of deep Blocks and deep Slots (saved or Schedule-filled plans) inside each day, up to `at`. A session's id counts once. |
| `deep_minutes` | Their sum. |
| `depth_trend` | Depth Ratings of the rated Deep Sessions started in the 30 days up to `at`, oldest first, the last 10. |
| `missed_rituals` | Dates of this week whose ritual lapsed by `at` with no completion. |
| `shutdown_delays` | Dates of this week with a Shutdown Delay. |
| `breaches` | Breaches recorded in this week, as in the state. |

| Implementation | Runner |
| --- | --- |
| Rust (`desktop/crates/cloister-core`) | `desktop/crates/cloister-core/tests/review.rs` (`cargo test -p cloister-core`) |
| Kotlin (Android) | `android/core/src/test/.../ReviewFixturesTest.kt` (`cd android && ./gradlew :core:test`) |
| Postgres (Supabase) | `desktop/crates/cloister-sync/tests/postgres_fixtures.rs` (`backend/scripts/test.sh`, needs Docker): server time pinned to `at`, the account signed in with `state`; it also checks each day of `deep_minutes_by_day` against `cloister.deep_minutes_on`, the per-day count a Receipt uses. |

## Dachshund length scenarios (`fixtures/length`)

`fixtures/length/*.json` pin the Dachshund's length (ADR 0007, GLOSSARY "Dachshund"), in the scoreboard's form
`{name, description, state, at, expect}`. `expect` is compared as JSON exactly:

```json
{ "mm": 338, "today_mm": 15 }
```

- `mm`: 300 (30 cm to start) plus 10 for every Deep Hour ever, one for every whole 6 deep minutes. The deep minutes
  are every one up to `at`, counted as `fixtures/review` counts them (deep Blocks and deep Slots of saved or
  Schedule-filled plans, never plain Blocks, a session over midnight split by local day, whatever the Depth Rating),
  from the account's first Block, Day Plan or settings.
- `today_mm`: what today's (local) deep minutes added: `mm` less the length without them.
- Nothing takes length away: a Fell Off day or a Breach changes nothing.

The backend's figure is the one the apps show (ADR 0004): `public.garden()` carries it as `length` (a shared Garden
through `public.friend_garden()` too). The engines work it out the same way so the rule has one definition.

**High-water mark (backend only).** A Schedule edit can lower past deep minutes (a past day with no saved Day Plan
counts its Schedule's deep Slots), and the length must still never shrink (ADR 0007). So the backend keeps the
longest length each account has had (`public.dachshund_length_marks`, raised every time the length is worked out and
just before any change to the account's Schedules) and `mm` is the greater of that mark and the length worked out
from the state; `today_mm` is still what today's deep minutes added to the latter. These scenarios pin only the length
worked out from a state (each runs on a fresh account, so the mark never differs from it); the engines stay as they
are. The mark is tested in `desktop/crates/cloister-sync/tests/cloister_garden.rs`
(`a_schedule_edit_never_shrinks_the_dachshund`).

| Implementation | Runner |
| --- | --- |
| Rust (`desktop/crates/cloister-core`, `length`) | `desktop/crates/cloister-core/tests/length.rs` (`cargo test -p cloister-core`) |
| Kotlin (Android, `Review.length`) | `android/core/src/test/.../LengthFixturesTest.kt` (`cd android && ./gradlew :core:test`) |
| Postgres (Supabase, `cloister.dachshund_length`) | `desktop/crates/cloister-sync/tests/postgres_fixtures.rs` (`backend/scripts/test.sh`, needs Docker): server time pinned to `at`, the account signed in with `state`, asked of `public.garden()->'length'`. |

## Receipt scenarios (`fixtures/receipts`)

`fixtures/receipts/*.json` pin what a cloister shows of each Friend's days (GLOSSARY "Accountability"):
**Receipts**, **Streaks** and the weekly view. Receipts are derived by the backend from what it
has recorded (ADR 0004), so there is one implementation and one runner:

| Implementation | Runner |
| --- | --- |
| Postgres (Supabase) | `desktop/crates/cloister-sync/tests/postgres_fixtures.rs` (`backend/scripts/test.sh`, needs Docker), through `public.cloister_view()` |

```jsonc
{
  "name": "streak",                        // unique, matches the file name
  "description": "One sentence: the rule this scenario pins down.",
  "friends": [                              // everyone in one cloister, in join order
    { "name": "ana",                        // also the Friend's display name
      "joined_at": "2026-01-05T00:00:00Z",
      "cat_name": "Pumpkin",                // optional: named by their own set_cat_name before the first step
      "state": { ... } }                    // that account's records, in the State form above
  ],
  "steps": [
    { "at": "2026-01-12T18:00:00Z",         // server time
      "viewer": "ana",                      // whose cloister view is read
      "records": { "ana": { ... } },        // optional: records reaching the backend now (State form, e.g. a late
                                            // Deep Session or a ritual completion queued offline), kept for later steps
      "ring": [                             // optional: Bells rung at `at` by command (ring_bell), before the view is
        { "by": "ben", "friend": "ana", "date": "2026-01-12", "reason": null } ],   // read; reason: the refusal, or null
      "bells": [ ... ],                     // optional: the Bells on the viewer's own Receipts, compared exactly
      "expect": {                           // every Friend in the cloister, by name
        "ana": { "cat_name": "Pumpkin", "streak": 6, "receipts": [ ... ], "week": { ... },
                 "pose": "away", "you_rang": ["2026-01-12"] }
      } }
  ]
}
```

Within a Friend, only the keys present are checked; `receipts` and `week` are compared exactly. A state is a given,
not a command, so it is written as-is (a Day Plan may state more `planned_deep_minutes` than its deep Slots hold, to
stand for planned deep time that wasn't done).

**Receipt** (newest first; the Friend's local dates of the last 14 days, today included):

```json
{ "date": "2026-01-05", "rest_day": false, "verdict": "locked_in", "line": "locked_in_3",
  "deep_minutes": 80, "planned_deep_minutes": 100, "ritual": "completed", "shutdown_delay": false }
{ "date": "2026-01-10", "rest_day": true }
```

- A Receipt exists for each local date of the Friend once it has closed, under the Friend's own Workdays, settings
  and time zone (as `write_day_plan` sees them): a **Workday** when its ritual is completed (`ritual: "completed"`),
  or at the next Workday Start when it became a Missed Ritual (`"missed"`); a **Rest Day** at the end of that local
  day. Days before `settings_since` have none (a Workday needs a ritual; a Rest Day must end after it).
- `deep_minutes` is `cloister.deep_minutes_on` for the date up to server time (as in `fixtures/review`: deep Blocks
  and deep Slots, not plain Blocks; a session over midnight split by local day), so a posted Receipt still counts
  the rest of its day. `planned_deep_minutes` is the saved Day Plan's, else the Schedule's for the date, else 0.
- `verdict`: `locked_in` when `planned_deep_minutes >= 1`, `deep_minutes >= 80%` of it and the ritual was
  completed; otherwise `fell_off`. A client shows "nothing planned" when `planned_deep_minutes` is 0.
- `line` (Workday Receipts only: a Rest Day has no verdict, so no line) is a copy key from a fixed set for the
  verdict, chosen from (account, date) so every viewer sees the same one: `locked_in_1` to `locked_in_6`,
  `fell_off_1` to `fell_off_6`. The wording lives in each client's copy layer and is about the day, never the
  person. Scenarios leave `line` out; the runner checks it is a key of the Receipt's verdict and the same for every
  viewer and step while the verdict stays.

**Streak**: the consecutive Locked In Workday Receipts ending at the latest one; Rest Days are skipped and a Fell
Off day resets it to 0. It doesn't depend on the cloister or on join dates. (There is no decoration level: the
**Garden** replaced it, `fixtures/garden`.)

**week**: the Friend's ISO week (local) holding server time:

```json
{ "week_start": "2026-01-05", "locked_in": 2, "workdays": 5, "missed_rituals": 1, "shutdown_delays": 0, "breaches": 0 }
```

`workdays` counts the week's Workdays that have a ritual (future ones too); `missed_rituals`, `shutdown_delays` and
`breaches` count as in `fixtures/review`. Breaches appear only as this count.

**cat_name**: the Friend's Cat's name, or null while it has none. Only their cloister sees it (and the account
itself, in `public.garden()`).

**pose**: what the Friend's Cat is doing at server time, the first that holds of the list below. This is the one
pose derivation (`cloister.pose`): `public.garden()`'s `cat.pose` is the same, for the account's own Cat and its own
latest Receipt. `poses.json` pins each pose and the order between them, and the runner checks that the viewer's own
pose in the view is their `public.garden()` Cat's pose. The Cat never looks disappointed (ADR 0006).

1. `deep`: in a Deep Session now, a deep Block or a deep Slot of the saved Day Plan or Schedule. The only live signal,
   and it says nothing more: no Intent, no timer, no end time.
2. `belled`: a Friend rang their Bell within the last 2 hours (rung at or before server time, and more than 2 hours
   before it is too late).
3. `calm`: today's (local) ritual is completed, from its completion until local midnight, Evening Lockdown or not.
4. `asleep`: a Rest Day, or Evening Lockdown (after midnight, or before the ritual is completed).
5. `away`: their latest Receipt the viewer sees is Fell Off. The Cat is simply out of view, never anything worse; the
   Receipt says Fell Off in words.
6. `idle`: otherwise.

**you_rang**: the dates of this Friend's Receipts the viewer rang the Bell on (from the later join date), newest first.

**The Bell.** `ring_bell` `{"friend": <account>, "date": "YYYY-MM-DD"}` rings a Friend's Receipt of that local date.
It is checked in this order: `invalid_command` (malformed, or your own), `not_a_friend` (either of you isn't an active
Friend of the same cloister), `bell_not_allowed` (no such Receipt among the 14 days the ringer sees, or it is Locked In
or a Rest Day), `bell_already_rung` (this ringer already rang this Receipt). The viewer's `bells` are those rung on
their Receipts of the last 14 days by Friends in their cloister now, newest first:
`{ "by": "ben", "date": "2026-01-05", "rung_at": "2026-01-05T18:00:00Z" }` (`by` is the display name).

**Who sees what.** A viewer sees a Friend's Receipts and weekly figures only for that Friend's local dates on or
after the later of their two `joined_at` (their own from their own). The Streak is always whole.
The view never holds an Intent, Slot label, Depth Rating, Loose End, Blocklist, Breach detail or Block time: on
every step the runner checks that no key such as `intent`, `label`, `depth_rating`, `starts_at`, `blocklists` or
`text` appears and that no string from the Friends' states (Intents, labels, Loose Ends, entries, ids) does, and
that each Friend entry holds only `account`, `display_name`, `host`, `you`, `joined_at`, `leaving_at`, `cat_name`,
`streak`, `receipts`, `week`, `pose` and `you_rang`.

## Garden scenarios (`fixtures/garden`)

`fixtures/garden/*.json` pin the signed-in account's own **Garden** (GLOSSARY "Reward", ADR 0006). Like a Receipt, the
Garden is derived by the backend from what it has recorded (ADR 0004), so there is one implementation and one runner:

| Implementation | Runner |
| --- | --- |
| Postgres (Supabase) | `desktop/crates/cloister-sync/tests/postgres_fixtures.rs` (`backend/scripts/test.sh`, needs Docker), through `public.garden()` (a Friend's, through `public.friend_garden()`) |

```jsonc
{
  "name": "growth-with-deep-hours",          // unique, matches the file name
  "description": "One sentence: the rule this scenario pins down.",
  "accounts": [ { "name": "ana", "state": { ... } } ],   // State form above; each its own account
  "steps": [
    { "at": "2026-03-04T12:00:00Z",          // server time
      "records": { "ana": { ... } },          // optional: records reaching the backend now (e.g. a late Deep Session)
      "expect": {                             // by account; only the keys present are checked, exactly
        "ana": { "deep_minutes": 255, "pieces": [ ... ], "milestones": [ ... ], "this_week": [ ... ] } } }
  ]
}
```

On every step the runner reads every account's Garden, signed in as that account, and fails if any piece an
account held at an earlier step is gone: the Garden never shrinks.

```json
{ "deep_minutes": 540,
  "pieces": [ { "id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z" },
              { "id": "milestone_7", "earned_at": "2026-01-13T17:10:00Z" } ],
  "milestones": [ { "streak": 7, "piece": "milestone_7", "date": "2026-01-13", "earned_at": "2026-01-13T17:10:00Z" } ],
  "this_week": ["milestone_7"] }
```

- `deep_minutes`: every deep minute ever up to server time, counted as in `fixtures/review` (deep Blocks and deep
  Slots of saved or Schedule-filled plans, never plain Blocks; a session over midnight split by local day; the
  Depth Rating never counts), from the account's first Block, Day Plan, settings or creation.
- **Growth pieces**: one for every whole 60 of those minutes, in a fixed app-owned order: the kit `flagstone`,
  `herb_bed`, `bench`, `lantern`, `climbing_rose`, `birdbath`, `lemon_tree`, `sundial`, `archway`, `well`,
  `olive_tree`, `fountain`, repeated, piece n being `<kind>_<lap>` (`flagstone_1` ... `fountain_1`, `flagstone_2`).
  Taking the Deep Sessions in order of start, piece n is earned the moment the running total reaches n hours. A
  late record (a Deep Session synced from an offline Device) is counted in its place in time.
- **Milestones**: walking the account's Workday Receipts in date order (as `fixtures/receipts` derives them), the
  first date the Streak reaches 7, 30 or 100 adds `milestone_7`, `milestone_30` or `milestone_100`, earned when that
  day's ritual was completed. A later Streak reset never removes it.
- **Kept**: a piece or Milestone, once the Garden has shown it, is kept as it was earned, whatever is later recorded
  or edited. A past day without a saved Day Plan counts its deep Slots from the Schedule as it is now, so a later
  Schedule edit can lower `deep_minutes`, but never removes a piece or Milestone
  (`kept-after-a-schedule-edit.json`).
- `pieces`: growth and Milestone pieces together, by `earned_at` then id. `this_week`: the ids of those earned in
  the account's local ISO week holding server time, in the same order.

**Sharing with the cloister.** A Garden is hidden from everyone else until its owner shares it (off by default).
A scenario may put accounts in one cloister and have them share, and ask what each sees of another's Garden:

```jsonc
{
  "accounts": [
    { "name": "ana", "joined_at": "2026-01-05T00:00:00Z",  // optional: in the scenario's one cloister from then
      "shares_garden": true,                                // optional: shares from the start (its own share_garden)
      "state": { ... } }
  ],
  "steps": [
    { "at": "2026-01-06T09:00:00Z",
      "commands": { "ana": [{ "type": "stop_sharing_garden" }] },  // optional: sent now, each must be accepted
      "seen_by": {                                          // viewer -> account -> what the viewer reads
        "ben": { "ana": null,                               // null: hidden
                 "cy": { "deep_minutes": 60 } } } }         // shown: only the keys present are checked
  ]
}
```

- The commands are `share_garden` and `stop_sharing_garden` (no other keys). Both apply at once and repeating either
  changes nothing.
- A viewer reads another account's Garden through `public.friend_garden(account)`. It is shown only while that account
  is a Friend in the viewer's cloister (a membership past its leave isn't) and shares it; then it is exactly the
  Garden its owner reads, which the runner checks. Anyone outside the cloister reads null, shared or not.
- The cloister view (`public.cloister_view()`, so every Receipt scenario) never carries a Garden; the runner checks
  it holds no `pieces` for each viewer.

## Celebration scenarios (`fixtures/celebrations`)

`fixtures/celebrations/*.json` pin which celebration (ADR 0006) a Device owes at a moment, from the Garden the
backend gives and what that Device has already celebrated, and the words it plays with. The backend keeps no
celebration state, so this is the clients' rule, written twice:

| Implementation | Runner |
| --- | --- |
| Rust (`desktop/crates/cloister-app-model`, `Celebrations`) | `desktop/crates/cloister-app-model/tests/celebration_fixtures.rs` (`cargo test -p cloister-app-model`) |
| Kotlin (`android/core`, `Celebrations`) | `android/core/src/test/kotlin/dev/cloister/core/CelebrationFixturesTest.kt` (`cd android && ./gradlew :core:test`) |

```jsonc
{
  "name": "once-per-device",               // unique, matches the file name
  "description": "One sentence: the rule this scenario pins down.",
  "steps": [
    { "device": "laptop",                  // optional (default "this"): each named Device keeps its own record
      "reopen": true,                      // optional: the app opens afresh on that Device (its record is kept)
      "moment": {                          // optional, every key optional: what is on screen
        "block_running": false, "rating_pending": false,
        "ritual_completed": "2026-01-05",  // the ritual of this date was just completed, here or elsewhere
        "weekly_review": "2026-01-05",     // the Weekly Review of the week from this Monday is open
        "reduce_motion": false },
      "garden": { ... },                   // optional: public.garden()'s form; a step without one reads the last
      "owed": {                            // null: nothing is owed now
        "kind": "deep_session_ended",      // or "shutdown_complete", "weekly_review", "milestone_reached"
        "pieces": ["herb_bed_1"],          // the ids it reveals, in order (always checked)
        "day": null,                       // optional from here on, checked when present
        "motion": "full",                  // or "fade"
        "headline": "A herb bed settles into your Garden.",
        "words": "Good, deep work.",
        "announcement": "Deep Session ended. A herb bed was added to your Garden." },
      "play": true }                       // optional (default true): what is owed is played, then never owed again
  ]
}
```

- **The first read counts as celebrated.** The first Garden a Device reads is its starting point: nothing is owed
  then, whatever the moment, and what grew before it never plays.
- **Once per Device.** A piece, a ritual date's Shutdown complete or a week's Weekly Review plays at most once on each
  Device, across restarts. One owed by work on another Device plays on this one the next time it reads the Garden.
- **Never during a Block or before the Depth Rating.** With `block_running` or `rating_pending` nothing is owed; it
  waits.
- **Highest first**: a Milestone reached (only the Milestone pieces), then a Deep Session ended (the new growth
  pieces), then Shutdown complete (`day`: the ritual's date), then the Weekly Review (`day`: its Monday; the Garden's
  `this_week`, and nothing when it is empty).
- `motion` is `fade` when the system asks for reduced motion.
- **Copy.** A piece's label is its kind with `_` as a space, capitalised ("Olive tree"), a Milestone's "A Streak of
  7"; in a sentence it takes "a" or "an" ("an olive tree", "a Streak of 7"), and several are listed "a, b and c".
  - Deep Session ended: "\<A piece\> settles into your Garden." (more than one: "\<n\> new pieces settle into your
    Garden."), "Good, deep work.", "Deep Session ended. \<Pieces\> was (were) added to your Garden."
  - Milestone reached: "\<A Streak of 7\>.", "A rare piece joins your Garden, and it stays for good.", "Milestone
    reached: \<a Streak of 7\>. A rare piece was added to your Garden."
  - Shutdown complete: "Shutdown complete. The lamps are lit.", "\<Cat\> settles in for the night. Well done today.",
    "Shutdown complete. The lamps in your Garden are lit and \<Cat\> settles in." (\<Cat\>: its name, else "Your
    Cat" / "your Cat").
  - Weekly Review: "Your Garden grew by \<n\> piece(s) this week.", "A week of deep work, and every piece of it
    stays.", "Weekly Review. This week your Garden gained \<pieces\>."

## Adding a scenario

1. Name the rule in one sentence; that is the `description`.
2. Write the file in `fixtures/rules/<name>.json` with expected values worked out by hand from the
   spec, never by running the engine.
3. Run every runner. A new command or reason must be added to the tables above and to every
   engine in the same change.
