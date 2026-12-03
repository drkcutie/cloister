//! Seam A against the backend: runs every shared JSON scenario in `fixtures/rules` through the
//! Postgres rules (the `command` function and the triggers on `blocks`) on a local Supabase, and
//! every scoreboard scenario in `fixtures/review` through `public.week_summary()`, every
//! Receipt scenario in `fixtures/receipts` through `public.cloister_view()`, and every Garden
//! scenario in `fixtures/garden` through `public.garden()` (a Friend's, through
//! `public.friend_garden()`), and every Dachshund length scenario in `fixtures/length` through
//! `public.garden()`'s `length`.
//!
//! Needs a running local Supabase with the migrations applied (`backend/scripts/test.sh` does
//! everything). The database URL comes from `CLOISTER_DB_URL`, defaulting to the local stack.
//!
//! Each scenario runs as a fresh user inside one transaction that is rolled back. Server time
//! is pinned per step with the `cloister.server_time` setting, which the backend honours only
//! for the database owner (a client can't set it).

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cloister_core::{Command, EntryKind, State};
use common::db::{act_as, connect, new_account};
use postgres::{Client, Transaction};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    #[allow(dead_code)]
    description: String,
    initial_state: Value,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    server_time: String,
    #[serde(default)]
    command: Option<Value>,
    expect: Expect,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Expect {
    outcome: Option<String>,
    reason: Option<String>,
    state: Option<Value>,
    enforcement: Option<ExpectEnforcement>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ExpectEnforcement {
    blocked_domains: Option<Vec<String>>,
    #[serde(default)]
    blocked_domains_include: Vec<String>,
    #[serde(default)]
    blocked_domains_exclude: Vec<String>,
    blocked_apps: Option<Vec<String>>,
    ritual: Option<String>,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn query_json(
    tx: &mut Transaction,
    sql: &str,
    params: &[&(dyn postgres::types::ToSql + Sync)],
) -> Value {
    tx.query_one(sql, params).unwrap().get::<_, Value>(0)
}

/// Become a fresh signed-in user with `initial_state` already in the database.
fn sign_in_with_state(tx: &mut Transaction, scenario: &str, initial_state: &Value) {
    let user_id = new_account(tx, &format!("{scenario}@fixtures.test"));
    let state: State = serde_json::from_value(initial_state.clone()).expect("initial_state");
    write_records(tx, &user_id, &state, true);
    act_as(tx, &user_id);
}

/// Write `state`'s records for `user_id` as the database owner. With `account`, also the
/// account's time zone (a later batch of records leaves it as it is).
fn write_records(tx: &mut Transaction, user_id: &str, state: &State, account: bool) {
    let user_id = &user_id.to_string();
    tx.batch_execute("reset role").unwrap();
    // History is written as-is: a scenario's state is a given, not a command.
    tx.batch_execute("set local session_replication_role = replica")
        .unwrap();
    for block in &state.blocks {
        tx.execute(
            "insert into public.blocks
               (user_id, id, starts_at, ends_at, blocklists, deep, intent, depth_rating,
                extra_domains, extra_apps, quit_social)
             values ($1::text::uuid, $2, $3::text::timestamptz, $4::text::timestamptz, $5, $6, $7,
                     $8::int::smallint, $9, $10, $11)",
            &[
                &user_id,
                &block.id,
                &block.starts_at.to_rfc3339(),
                &block.ends_at.to_rfc3339(),
                &block.blocklists,
                &block.deep,
                &block.intent,
                &block.depth_rating.map(i32::from),
                &block.extra_domains,
                &block.extra_apps,
                &block.quit_social,
            ],
        )
        .unwrap();
    }
    if account {
        tx.execute(
            "update public.accounts set time_zone = $2 where user_id = $1::text::uuid",
            &[&user_id, &state.time_zone],
        )
        .unwrap();
    }
    let kind = |k: EntryKind| {
        serde_json::to_value(k)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    };
    for e in &state.blocklist_entries {
        tx.execute(
            "insert into public.blocklist_entries (user_id, blocklist, kind, entry)
             values ($1::text::uuid, $2, $3, $4)",
            &[&user_id, &e.blocklist, &kind(e.kind), &e.entry],
        )
        .unwrap();
    }
    for r in &state.blocklist_removals {
        tx.execute(
            "insert into public.blocklist_removals (user_id, blocklist, kind, entry, effective_at)
             values ($1::text::uuid, $2, $3, $4, $5::text::timestamptz)",
            &[
                &user_id,
                &r.blocklist,
                &kind(r.kind),
                &r.entry,
                &r.effective_at.to_rfc3339(),
            ],
        )
        .unwrap();
    }
    for plan in &state.day_plans {
        tx.execute(
            "insert into public.day_plans
               (user_id, date, starts_at, ends_at, planned_deep_minutes, slots)
             values ($1::text::uuid, $2::text::date, $3::text::timestamptz, $4::text::timestamptz,
                     $5::int, $6)",
            &[
                &user_id,
                &plan.date.to_string(),
                &plan.starts_at.to_rfc3339(),
                &plan.ends_at.to_rfc3339(),
                &(plan.planned_deep_minutes as i32),
                &serde_json::to_value(&plan.slots).unwrap(),
            ],
        )
        .unwrap();
    }
    for o in &state.blocklist_opt_outs {
        tx.execute(
            "insert into public.blocklist_opt_outs (user_id, blocklist, effective_at)
             values ($1::text::uuid, $2, $3::text::timestamptz)",
            &[&user_id, &o.blocklist, &o.effective_at.to_rfc3339()],
        )
        .unwrap();
    }
    for schedule in &state.schedules {
        let days: Vec<i16> = schedule.days.iter().map(|&d| d.into()).collect();
        tx.execute(
            "insert into public.schedules (user_id, id, time_zone, days, starts, ends, slots)
             values ($1::text::uuid, $2, $3, $4, $5, $6, $7)",
            &[
                &user_id,
                &schedule.id,
                &schedule.time_zone,
                &days,
                &schedule.starts,
                &schedule.ends,
                &serde_json::to_value(&schedule.slots).unwrap(),
            ],
        )
        .unwrap();
    }
    for b in &state.breaches {
        tx.execute(
            "insert into public.breaches (user_id, id, kind, occurred_at)
             values ($1::text::uuid, $2, $3, $4::text::timestamptz)",
            &[
                &user_id,
                &b.id,
                &serde_json::to_value(b.kind).unwrap().as_str().unwrap(),
                &b.occurred_at.to_rfc3339(),
            ],
        )
        .unwrap();
    }
    if let Some(settings) = &state.settings {
        let days = |d: &[u8]| d.iter().map(|&d| i16::from(d)).collect::<Vec<i16>>();
        let pending = state.pending_settings.as_ref();
        tx.execute(
            "insert into public.settings
               (user_id, workdays, workday_start, shutdown_time, pending_workdays,
                pending_workday_start, pending_shutdown_time, pending_effective_at,
                settings_since, past_settings)
             values ($1::text::uuid, $2, $3, $4, $5, $6, $7, $8::text::timestamptz,
                     $9::text::timestamptz, $10)",
            &[
                &user_id,
                &days(&settings.workdays),
                &settings.workday_start,
                &settings.shutdown_time,
                &pending.map(|p| days(&p.workdays)),
                &pending.map(|p| p.workday_start.clone()),
                &pending.map(|p| p.shutdown_time.clone()),
                &pending.map(|p| p.effective_at.to_rfc3339()),
                &state.settings_since.map(|t| t.to_rfc3339()),
                &serde_json::to_value(&state.past_settings).unwrap(),
            ],
        )
        .unwrap();
    }
    if let Some(target) = &state.weekly_target {
        let pending = state.pending_weekly_target.as_ref();
        tx.execute(
            "insert into public.weekly_targets (user_id, hours, pending_hours, pending_effective_at)
             values ($1::text::uuid, $2::int::smallint, $3::int::smallint, $4::text::timestamptz)",
            &[
                &user_id,
                &i32::from(target.hours),
                &pending.map(|p| i32::from(p.hours)),
                &pending.map(|p| p.effective_at.to_rfc3339()),
            ],
        )
        .unwrap();
    }
    for l in &state.loose_ends {
        tx.execute(
            "insert into public.loose_ends (user_id, id, text, captured_at)
             values ($1::text::uuid, $2, $3, $4::text::timestamptz)",
            &[&user_id, &l.id, &l.text, &l.captured_at.to_rfc3339()],
        )
        .unwrap();
    }
    for r in &state.rituals {
        tx.execute(
            "insert into public.rituals (user_id, date, completed_at)
             values ($1::text::uuid, $2::text::date, $3::text::timestamptz)",
            &[&user_id, &r.date.to_string(), &r.completed_at.to_rfc3339()],
        )
        .unwrap();
    }
    for d in &state.shutdown_delays {
        tx.execute(
            "insert into public.shutdown_delays (user_id, date, used_at)
             values ($1::text::uuid, $2::text::date, $3::text::timestamptz)",
            &[&user_id, &d.date.to_string(), &d.used_at.to_rfc3339()],
        )
        .unwrap();
    }
    tx.batch_execute("set local session_replication_role = origin")
        .unwrap();
}

fn run(client: &mut Client, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let scenario: Scenario = serde_json::from_str(&text).map_err(|e| format!("parse: {e}"))?;
    let mut tx = client.transaction().map_err(|e| e.to_string())?;
    sign_in_with_state(&mut tx, &scenario.name, &scenario.initial_state);
    for (i, step) in scenario.steps.iter().enumerate() {
        let at = |msg: String| format!("{} step {i}: {msg}", scenario.name);
        tx.execute(
            "select set_config('cloister.server_time', $1, true)",
            &[&step.server_time],
        )
        .unwrap();
        if let Some(command) = &step.command {
            // Same parse as the Rust engine, so a typo in a fixture fails here too.
            serde_json::from_value::<Command>(command.clone())
                .map_err(|e| at(format!("command: {e}")))?;
            let before = query_json(&mut tx, "select public.state()", &[]);
            let result = query_json(&mut tx, "select public.command($1)", &[command]);
            let outcome = result["outcome"].as_str().unwrap_or_default().to_string();
            let reason = result["reason"].as_str().map(str::to_string);
            let want = step
                .expect
                .outcome
                .as_deref()
                .ok_or_else(|| at("a step with a command must expect an outcome".into()))?;
            if outcome != want || reason != step.expect.reason {
                return Err(at(format!(
                    "expected {want} {:?}, got {result}",
                    step.expect.reason
                )));
            }
            if outcome == "rejected" && query_json(&mut tx, "select public.state()", &[]) != before
            {
                return Err(at("a rejected command changed the state".into()));
            }
        }
        if let Some(want) = &step.expect.state {
            let got = query_json(&mut tx, "select public.state()", &[]);
            if &got != want {
                return Err(at(format!("state mismatch\n want {want}\n  got {got}")));
            }
        }
        if let Some(want) = &step.expect.enforcement {
            let got = query_json(&mut tx, "select public.enforcement()", &[]);
            check_enforcement(&got, want).map_err(at)?;
        }
    }
    tx.rollback().map_err(|e| e.to_string())
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn check_enforcement(got: &Value, want: &ExpectEnforcement) -> Result<(), String> {
    let domains = strings(&got["blocked_domains"]);
    if let Some(exact) = &want.blocked_domains {
        let mut exact = exact.clone();
        exact.sort();
        if exact != domains {
            return Err(format!("blocked_domains: want {exact:?}, got {domains:?}"));
        }
    }
    for d in &want.blocked_domains_include {
        if !domains.contains(d) {
            return Err(format!("{d} should be blocked, got {domains:?}"));
        }
    }
    for d in &want.blocked_domains_exclude {
        if domains.contains(d) {
            return Err(format!("{d} should not be blocked"));
        }
    }
    if let Some(apps) = &want.blocked_apps {
        let mut apps = apps.clone();
        apps.sort();
        let got_apps = strings(&got["blocked_apps"]);
        if apps != got_apps {
            return Err(format!("blocked_apps: want {apps:?}, got {got_apps:?}"));
        }
    }
    if let Some(ritual) = &want.ritual {
        if got["ritual"] != Value::String(ritual.clone()) {
            return Err(format!("ritual: want {ritual}, got {}", got["ritual"]));
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn every_shared_fixture_passes_against_postgres() {
    let mut paths: Vec<_> = std::fs::read_dir(repo_root().join("fixtures/rules"))
        .expect("fixtures/rules exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixtures found");
    let mut client = connect();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|p| run(&mut client, p).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} fixture(s) failed against Postgres:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewScenario {
    name: String,
    #[allow(dead_code)]
    description: String,
    state: Value,
    at: String,
    expect: Value,
}

fn run_review(client: &mut Client, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let scenario: ReviewScenario =
        serde_json::from_str(&text).map_err(|e| format!("parse: {e}"))?;
    let mut tx = client.transaction().map_err(|e| e.to_string())?;
    sign_in_with_state(&mut tx, &scenario.name, &scenario.state);
    tx.execute(
        "select set_config('cloister.server_time', $1, true)",
        &[&scenario.at],
    )
    .unwrap();
    let got = tx
        .query_one("select public.week_summary()", &[])
        .map_err(|e| {
            let detail = e
                .as_db_error()
                .map_or(e.to_string(), |d| d.message().to_string());
            format!("{}: {detail}", scenario.name)
        })?
        .get::<_, Value>(0);
    if got != scenario.expect {
        return Err(format!(
            "{}:\n want {}\n  got {got}",
            scenario.name, scenario.expect
        ));
    }
    // A Receipt's deep minutes done is one day of this counting.
    let by_day: Vec<i32> = tx
        .query(
            "select cloister.deep_minutes_on((select auth.uid()), $1::text::date + n,
                                            cloister.server_now())
             from generate_series(0, 6) n order by n",
            &[&scenario.expect["week_start"].as_str().unwrap_or_default()],
        )
        .map_err(|e| format!("{}: {e}", scenario.name))?
        .iter()
        .map(|r| r.get(0))
        .collect();
    if serde_json::to_value(&by_day).unwrap() != scenario.expect["deep_minutes_by_day"] {
        return Err(format!(
            "{}: deep_minutes_on gives {by_day:?}, want {}",
            scenario.name, scenario.expect["deep_minutes_by_day"]
        ));
    }
    tx.rollback().map_err(|e| e.to_string())
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn every_review_scenario_passes_against_postgres() {
    let mut paths: Vec<_> = std::fs::read_dir(repo_root().join("fixtures/review"))
        .expect("fixtures/review exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no review fixtures found");
    let mut client = connect();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|p| run_review(&mut client, p).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} review scenario(s) failed against Postgres:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// A Dachshund length scenario (`fixtures/length`): the review form, asked of
/// `public.garden()`'s `length`.
fn run_length(client: &mut Client, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let scenario: ReviewScenario =
        serde_json::from_str(&text).map_err(|e| format!("parse: {e}"))?;
    let mut tx = client.transaction().map_err(|e| e.to_string())?;
    sign_in_with_state(&mut tx, &scenario.name, &scenario.state);
    tx.execute(
        "select set_config('cloister.server_time', $1, true)",
        &[&scenario.at],
    )
    .unwrap();
    let got = tx
        .query_one("select public.garden()->'length'", &[])
        .map_err(|e| format!("{}: {}", scenario.name, db_message(e)))?
        .get::<_, Value>(0);
    if got != scenario.expect {
        return Err(format!(
            "{}:\n want {}\n  got {got}",
            scenario.name, scenario.expect
        ));
    }
    tx.rollback().map_err(|e| e.to_string())
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn every_length_scenario_passes_against_postgres() {
    let mut paths: Vec<_> = std::fs::read_dir(repo_root().join("fixtures/length"))
        .expect("fixtures/length exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no length fixtures found");
    let mut client = connect();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|p| run_length(&mut client, p).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} length scenario(s) failed against Postgres:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn the_backend_catalog_matches_the_shared_blocklists() {
    let shared: Value = serde_json::from_str(
        &std::fs::read_to_string(repo_root().join("shared/blocklists.json")).unwrap(),
    )
    .unwrap();
    let mut client = connect();
    let got: Value = client
        .query_one("select public.catalog()", &[])
        .unwrap()
        .get(0);
    assert_eq!(got["blocklists"], shared["blocklists"]);
    assert_eq!(got["related_domains"], shared["related_domains"]);
    assert_eq!(got["default_blocklist"], shared["default_blocklist"]);
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReceiptScenario {
    name: String,
    #[allow(dead_code)]
    description: String,
    friends: Vec<ReceiptFriend>,
    steps: Vec<ReceiptStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReceiptFriend {
    name: String,
    joined_at: String,
    state: Value,
    /// The Friend's Cat's name, set by their own `set_cat_name` before the first step.
    cat_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReceiptStep {
    at: String,
    viewer: String,
    #[serde(default)]
    records: BTreeMap<String, Value>,
    /// Bells rung at `at`, before the view is read, with the reason each is refused (or null).
    #[serde(default)]
    ring: Vec<Ring>,
    /// The Bells on the viewer's own Receipts, exactly.
    bells: Option<Value>,
    expect: BTreeMap<String, ExpectFriend>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ring {
    by: String,
    friend: String,
    date: String,
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectFriend {
    cat_name: Option<Value>,
    streak: Option<Value>,
    receipts: Option<Value>,
    week: Option<Value>,
    pose: Option<Value>,
    you_rang: Option<Value>,
}

/// Everything a Friend entry may hold (fixtures/README.md): a pose and nothing more about
/// what they're doing now.
const FRIEND_KEYS: &[&str] = &[
    "account",
    "display_name",
    "host",
    "you",
    "joined_at",
    "leaving_at",
    "cat_name",
    "streak",
    "receipts",
    "week",
    "pose",
    "you_rang",
];

/// The poses a Cat takes, in priority order (fixtures/README.md).
const POSES: &[&str] = &["deep", "belled", "calm", "asleep", "away", "idle"];

/// The copy keys a Workday Receipt's `line` comes from, for its verdict (fixtures/README.md).
fn line_keys(verdict: &str) -> Vec<String> {
    let n = match verdict {
        "locked_in" | "fell_off" => 6,
        _ => 0,
    };
    (1..=n).map(|i| format!("{verdict}_{i}")).collect()
}

/// Keys that would carry something private (fixtures/README.md, "Who sees what").
const PRIVATE_KEYS: &[&str] = &[
    "intent",
    "label",
    "depth_rating",
    "depth_trend",
    "loose_ends",
    "text",
    "blocklists",
    "blocklist",
    "entry",
    "extra_domains",
    "extra_apps",
    "slots",
    "blocks",
    "starts_at",
    "ends_at",
    "completed_at",
    "used_at",
    "occurred_at",
    "kind",
];

/// Every private string in a State: Intents, Slot labels, Loose Ends, Blocklist entries and
/// extras, Breach ids and kinds, Block, Slot and Loose End ids.
fn private_strings(state: &Value, out: &mut Vec<String>) {
    let list = |k: &str| state[k].as_array().cloned().unwrap_or_default();
    let mut found: Vec<Value> = Vec::new();
    for b in list("blocks") {
        found.extend([b["id"].clone(), b["intent"].clone()]);
        found.extend(b["extra_domains"].as_array().cloned().unwrap_or_default());
        found.extend(b["extra_apps"].as_array().cloned().unwrap_or_default());
    }
    for p in list("day_plans") {
        for s in p["slots"].as_array().cloned().unwrap_or_default() {
            found.extend([s["id"].clone(), s["label"].clone()]);
        }
    }
    for p in list("schedules") {
        for s in p["slots"].as_array().cloned().unwrap_or_default() {
            found.push(s["label"].clone());
        }
    }
    for l in list("loose_ends") {
        found.extend([l["id"].clone(), l["text"].clone()]);
    }
    for e in list("blocklist_entries") {
        found.push(e["entry"].clone());
    }
    for b in list("breaches") {
        found.extend([b["id"].clone(), b["kind"].clone()]);
    }
    out.extend(found.iter().filter_map(|v| v.as_str().map(str::to_string)));
}

fn check_private(v: &Value, private: &[String], path: &str) -> Result<(), String> {
    match v {
        Value::Object(map) => {
            for (k, x) in map {
                if PRIVATE_KEYS.contains(&k.as_str()) {
                    return Err(format!("private key {path}.{k} in the view"));
                }
                check_private(x, private, &format!("{path}.{k}"))?;
            }
        }
        Value::Array(xs) => {
            for (i, x) in xs.iter().enumerate() {
                check_private(x, private, &format!("{path}[{i}]"))?;
            }
        }
        Value::String(s) if private.contains(s) => {
            return Err(format!("private value {s:?} at {path} in the view"));
        }
        _ => {}
    }
    Ok(())
}

fn db_message(e: postgres::Error) -> String {
    e.as_db_error()
        .map_or(e.to_string(), |d| d.message().to_string())
}

fn run_receipts(client: &mut Client, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let scenario: ReceiptScenario =
        serde_json::from_str(&text).map_err(|e| format!("parse: {e}"))?;
    let name = &scenario.name;
    let mut tx = client.transaction().map_err(|e| e.to_string())?;
    let mut ids = BTreeMap::new();
    let mut private = Vec::new();
    let cloister: String = tx
        .query_one(
            "insert into public.cloisters (created_at) values ('2026-01-01T00:00:00Z')
             returning id::text",
            &[],
        )
        .unwrap()
        .get(0);
    for (i, friend) in scenario.friends.iter().enumerate() {
        let state: State = serde_json::from_value(friend.state.clone())
            .map_err(|e| format!("{name}: {}: state: {e}", friend.name))?;
        private_strings(&friend.state, &mut private);
        let id = new_account(&mut tx, &format!("{name}-{}@fixtures.test", friend.name));
        write_records(&mut tx, &id, &state, true);
        // Written as-is, like the records: the join is a given.
        tx.batch_execute("set local session_replication_role = replica")
            .unwrap();
        tx.execute(
            "insert into public.cloister_memberships
               (user_id, cloister_id, display_name, joined_at, is_host)
             values ($1::text::uuid, $2::text::uuid, $3, $4::text::timestamptz, $5)",
            &[&id, &cloister, &friend.name, &friend.joined_at, &(i == 0)],
        )
        .unwrap();
        tx.batch_execute("set local session_replication_role = origin")
            .unwrap();
        if let Some(cat_name) = &friend.cat_name {
            act_as(&mut tx, &id);
            let cmd = json!({ "type": "set_cat_name", "name": cat_name });
            let answer = query_json(&mut tx, "select public.command($1)", &[&cmd]);
            if answer["outcome"] != "accepted" {
                return Err(format!("{name}: {} set_cat_name: {answer}", friend.name));
            }
            tx.batch_execute("reset role").unwrap();
        }
        ids.insert(friend.name.clone(), id);
    }
    // Each Receipt's line, by friend, date and verdict: the same for every viewer at every step
    // (a late record may change the verdict, and so the line).
    let mut lines: BTreeMap<(String, String), String> = BTreeMap::new();
    for (i, step) in scenario.steps.iter().enumerate() {
        let at = |msg: String| format!("{name} step {i}: {msg}");
        for (friend, records) in &step.records {
            let id = ids
                .get(friend)
                .ok_or_else(|| at(format!("records for unknown friend {friend}")))?;
            let state: State =
                serde_json::from_value(records.clone()).map_err(|e| at(format!("records: {e}")))?;
            private_strings(records, &mut private);
            write_records(&mut tx, id, &state, false);
        }
        let viewer = ids
            .get(&step.viewer)
            .ok_or_else(|| at(format!("unknown viewer {}", step.viewer)))?
            .clone();
        for ring in &step.ring {
            let (by, friend) = match (ids.get(&ring.by), ids.get(&ring.friend)) {
                (Some(by), Some(friend)) => (by.clone(), friend.clone()),
                _ => return Err(at(format!("ring: unknown {} or {}", ring.by, ring.friend))),
            };
            act_as(&mut tx, &by);
            tx.execute(
                "select set_config('cloister.server_time', $1, true)",
                &[&step.at],
            )
            .unwrap();
            let cmd = json!({ "type": "ring_bell", "friend": friend, "date": ring.date });
            let answer: Value = tx
                .query_one("select public.command($1)", &[&cmd])
                .map_err(|e| at(db_message(e)))?
                .get(0);
            let got = answer["reason"].as_str().map(str::to_string);
            if got != ring.reason || (got.is_none() && answer["outcome"] != "accepted") {
                return Err(at(format!(
                    "{} rings {} {}: want {:?}, got {answer}",
                    ring.by, ring.friend, ring.date, ring.reason
                )));
            }
        }
        act_as(&mut tx, &viewer);
        tx.execute(
            "select set_config('cloister.server_time', $1, true)",
            &[&step.at],
        )
        .unwrap();
        let view = tx
            .query_one("select public.cloister_view()", &[])
            .map_err(|e| at(db_message(e)))?
            .get::<_, Value>(0);
        check_private(&view, &private, "view").map_err(at)?;
        if let Some(want) = &step.bells {
            if &view["bells"] != want {
                return Err(at(format!("bells:\n want {want}\n  got {}", view["bells"])));
            }
        }
        let friends = view["cloister"]["friends"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut got_names: Vec<String> = friends
            .iter()
            .map(|f| f["display_name"].as_str().unwrap_or_default().to_string())
            .collect();
        got_names.sort();
        let want_names: Vec<String> = step.expect.keys().cloned().collect();
        if want_names != got_names {
            return Err(at(format!(
                "friends: want {want_names:?}, got {got_names:?}"
            )));
        }
        for f in &friends {
            let friend = f["display_name"].as_str().unwrap_or_default().to_string();
            let want = &step.expect[&friend];
            let keys: Vec<&String> = f
                .as_object()
                .map(|o| o.keys().collect())
                .unwrap_or_default();
            if let Some(k) = keys.iter().find(|k| !FRIEND_KEYS.contains(&k.as_str())) {
                return Err(at(format!("{friend}: unexpected key {k} in the view")));
            }
            if !f["pose"].as_str().is_some_and(|p| POSES.contains(&p)) {
                return Err(at(format!("{friend}: pose {}", f["pose"])));
            }
            // There is one pose derivation: where a step pins the viewer's own pose, their own
            // Cat in public.garden() takes the same one.
            if f["you"] == true && want.pose.is_some() {
                let garden = tx
                    .query_one("select public.garden()", &[])
                    .map_err(|e| at(db_message(e)))?
                    .get::<_, Value>(0);
                if garden["cat"]["pose"] != f["pose"] {
                    return Err(at(format!(
                        "{friend}: the view's pose {} but public.garden()'s Cat is {}",
                        f["pose"], garden["cat"]["pose"]
                    )));
                }
            }
            let mut receipts = f["receipts"].as_array().cloned().unwrap_or_default();
            for r in &mut receipts {
                let date = r["date"].as_str().unwrap_or_default().to_string();
                if r["rest_day"] == true {
                    // A Rest Day has no verdict, so no line (the expected Receipt has none).
                    continue;
                }
                let kind = r["verdict"].as_str().unwrap_or_default().to_string();
                let line = r
                    .as_object_mut()
                    .and_then(|o| o.remove("line"))
                    .and_then(|l| l.as_str().map(str::to_string))
                    .unwrap_or_default();
                if !line_keys(&kind).contains(&line) {
                    return Err(at(format!("{friend} {date}: line {line:?} for {kind}")));
                }
                let seen = lines
                    .entry((friend.clone(), format!("{date} {kind}")))
                    .or_insert_with(|| line.clone());
                if *seen != line {
                    return Err(at(format!(
                        "{friend} {date}: line changed from {seen} to {line}"
                    )));
                }
            }
            let got = json!({
                "cat_name": f["cat_name"],
                "streak": f["streak"],
                "receipts": receipts,
                "week": f["week"],
                "pose": f["pose"],
                "you_rang": f["you_rang"],
            });
            for (key, want) in [
                ("cat_name", &want.cat_name),
                ("streak", &want.streak),
                ("receipts", &want.receipts),
                ("week", &want.week),
                ("pose", &want.pose),
                ("you_rang", &want.you_rang),
            ] {
                if let Some(want) = want {
                    if &got[key] != want {
                        return Err(at(format!(
                            "{friend} {key}:\n want {want}\n  got {}",
                            got[key]
                        )));
                    }
                }
            }
        }
    }
    tx.rollback().map_err(|e| e.to_string())
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn every_receipt_scenario_passes_against_postgres() {
    let mut paths: Vec<_> = std::fs::read_dir(repo_root().join("fixtures/receipts"))
        .expect("fixtures/receipts exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no receipt fixtures found");
    let mut client = connect();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|p| run_receipts(&mut client, p).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} receipt scenario(s) failed against Postgres:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GardenScenario {
    name: String,
    #[allow(dead_code)]
    description: String,
    accounts: Vec<GardenAccount>,
    steps: Vec<GardenStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GardenAccount {
    name: String,
    state: Value,
    /// In the scenario's one cloister from then (the first such account is its Host).
    joined_at: Option<String>,
    /// Shares its Garden with its cloister from the start (by its own `share_garden`).
    #[serde(default)]
    shares_garden: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GardenStep {
    at: String,
    #[serde(default)]
    records: BTreeMap<String, Value>,
    /// Commands each account sends now, every one expected to be accepted.
    #[serde(default)]
    commands: BTreeMap<String, Vec<Value>>,
    #[serde(default)]
    expect: BTreeMap<String, ExpectGarden>,
    /// viewer -> account -> that account's Garden as the viewer reads it: null when hidden.
    #[serde(default)]
    seen_by: BTreeMap<String, BTreeMap<String, Option<ExpectGarden>>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ExpectGarden {
    deep_minutes: Option<Value>,
    pieces: Option<Value>,
    milestones: Option<Value>,
    this_week: Option<Value>,
    cat: Option<Value>,
}

fn piece_ids(garden: &Value) -> Vec<String> {
    garden["pieces"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter_map(|p| p["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn run_garden(client: &mut Client, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let scenario: GardenScenario =
        serde_json::from_str(&text).map_err(|e| format!("parse: {e}"))?;
    let name = &scenario.name;
    let mut tx = client.transaction().map_err(|e| e.to_string())?;
    let mut ids = BTreeMap::new();
    let mut cloister: Option<String> = None;
    for account in &scenario.accounts {
        let state: State = serde_json::from_value(account.state.clone())
            .map_err(|e| format!("{name}: {}: state: {e}", account.name))?;
        let id = new_account(&mut tx, &format!("{name}-{}@fixtures.test", account.name));
        write_records(&mut tx, &id, &state, true);
        if let Some(joined_at) = &account.joined_at {
            let cloister = cloister.get_or_insert_with(|| {
                tx.query_one(
                    "insert into public.cloisters (created_at) values ('2026-01-01T00:00:00Z')
                     returning id::text",
                    &[],
                )
                .unwrap()
                .get::<_, String>(0)
            });
            // Written as-is, like the records: the join is a given.
            tx.batch_execute("set local session_replication_role = replica")
                .unwrap();
            tx.execute(
                "insert into public.cloister_memberships
                   (user_id, cloister_id, display_name, joined_at, is_host)
                 values ($1::text::uuid, $2::text::uuid, $3, $4::text::timestamptz,
                         not exists (select 1 from public.cloister_memberships m
                                     where m.cloister_id = $2::text::uuid))",
                &[&id, &*cloister, &account.name, joined_at],
            )
            .unwrap();
            tx.batch_execute("set local session_replication_role = origin")
                .unwrap();
        }
        if account.shares_garden {
            act_as(&mut tx, &id);
            let answer = query_json(
                &mut tx,
                "select public.command($1)",
                &[&json!({"type": "share_garden"})],
            );
            if answer["outcome"] != "accepted" {
                return Err(format!("{name}: {} share_garden: {answer}", account.name));
            }
            tx.batch_execute("reset role").unwrap();
        }
        ids.insert(account.name.clone(), id);
    }
    // Every account's pieces so far: a later step must still hold every one (it never shrinks).
    let mut held: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (i, step) in scenario.steps.iter().enumerate() {
        let at = |msg: String| format!("{name} step {i}: {msg}");
        for (account, records) in &step.records {
            let id = ids
                .get(account)
                .ok_or_else(|| at(format!("records for unknown account {account}")))?;
            let state: State =
                serde_json::from_value(records.clone()).map_err(|e| at(format!("records: {e}")))?;
            write_records(&mut tx, id, &state, false);
        }
        let named = step
            .expect
            .keys()
            .chain(step.commands.keys())
            .chain(step.seen_by.keys())
            .chain(step.seen_by.values().flat_map(|v| v.keys()));
        if let Some(unknown) = named.into_iter().find(|a| !ids.contains_key(*a)) {
            return Err(at(format!("unknown account {unknown}")));
        }
        for (account, commands) in &step.commands {
            act_as(&mut tx, &ids[account]);
            tx.execute(
                "select set_config('cloister.server_time', $1, true)",
                &[&step.at],
            )
            .unwrap();
            for command in commands {
                let answer = query_json(&mut tx, "select public.command($1)", &[command]);
                if answer["outcome"] != "accepted" {
                    return Err(at(format!("{account} {command}: {answer}")));
                }
            }
        }
        // Every account's own Garden this step, to compare with what Friends are shown.
        let mut own: BTreeMap<String, Value> = BTreeMap::new();
        for (account, id) in &ids {
            act_as(&mut tx, id);
            tx.execute(
                "select set_config('cloister.server_time', $1, true)",
                &[&step.at],
            )
            .unwrap();
            let garden = tx
                .query_one("select public.garden()", &[])
                .map_err(|e| at(db_message(e)))?
                .get::<_, Value>(0);
            let now = piece_ids(&garden);
            if let Some(lost) = held
                .get(account)
                .and_then(|before| before.iter().find(|p| !now.contains(p)))
            {
                return Err(at(format!("{account} lost the piece {lost}: {garden}")));
            }
            held.insert(account.clone(), now);
            if let Some(want) = step.expect.get(account) {
                check_garden(&garden, want).map_err(|e| at(format!("{account} {e}")))?;
            }
            // A shared Garden is the Garden alone: your Cat comes with public.garden() only.
            let mut garden = garden;
            if let Some(g) = garden.as_object_mut() {
                g.remove("cat");
            }
            own.insert(account.clone(), garden);
        }
        for (viewer, seen) in &step.seen_by {
            act_as(&mut tx, &ids[viewer]);
            tx.execute(
                "select set_config('cloister.server_time', $1, true)",
                &[&step.at],
            )
            .unwrap();
            // The cloister view never carries a Garden, shared or not: it is opened on its own.
            let view = query_json(&mut tx, "select public.cloister_view()", &[]);
            if view.to_string().contains("\"pieces\"") {
                return Err(at(format!("a Garden in {viewer}'s cloister view: {view}")));
            }
            for (account, want) in seen {
                let got = tx
                    .query_one(
                        "select public.friend_garden($1::text::uuid)",
                        &[&ids[account]],
                    )
                    .map_err(|e| at(db_message(e)))?
                    .get::<_, Option<Value>>(0);
                let who = format!("{account}'s Garden seen by {viewer}");
                match (want, got) {
                    (None, None) => {}
                    (None, Some(got)) => return Err(at(format!("{who}: want hidden, got {got}"))),
                    (Some(_), None) => return Err(at(format!("{who}: want shown, got hidden"))),
                    (Some(want), Some(got)) => {
                        // Shared means the very Garden its owner sees, nothing more or less.
                        if got != own[account] {
                            return Err(at(format!(
                                "{who}:\n {got}\n is not their own\n {}",
                                own[account]
                            )));
                        }
                        check_garden(&got, want).map_err(|e| at(format!("{who} {e}")))?;
                    }
                }
            }
        }
    }
    tx.rollback().map_err(|e| e.to_string())
}

/// The keys `want` holds, compared exactly.
fn check_garden(garden: &Value, want: &ExpectGarden) -> Result<(), String> {
    for (key, want) in [
        ("deep_minutes", &want.deep_minutes),
        ("pieces", &want.pieces),
        ("milestones", &want.milestones),
        ("this_week", &want.this_week),
        ("cat", &want.cat),
    ] {
        if let Some(want) = want {
            if &garden[key] != want {
                return Err(format!("{key}:\n want {want}\n  got {}", garden[key]));
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a local Supabase; run backend/scripts/test.sh"]
fn every_garden_scenario_passes_against_postgres() {
    let mut paths: Vec<_> = std::fs::read_dir(repo_root().join("fixtures/garden"))
        .expect("fixtures/garden exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no Garden fixtures found");
    let mut client = connect();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|p| run_garden(&mut client, p).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} Garden scenario(s) failed against Postgres:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
