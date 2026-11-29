//! Several accounts in one database transaction, for the cloister rules that depend on time
//! (invite expiry, leaving at the next Workday Start) and on many accounts at once (the cap of
//! 8). Each account is a fresh `auth.users` row; [`Accounts::act_as`] signs in as one of them
//! (the same JWT claims PostgREST sets) and [`Accounts::at`] pins server time. Everything is
//! rolled back when the [`Accounts`] is dropped, so these tests leave nothing behind.
//!
//! Only the public interface is used: `public.command`, `public.cloister_view`,
//! `public.invite_preview`, `public.garden` and `public.friend_garden` (or their Garth names,
//! see [`GardenNames`]), and plain `select`s that row-level security filters.
#![allow(dead_code)]

use std::collections::HashMap;

use postgres::{Client, Transaction};
use serde_json::{json, Value};

pub use super::db::connect;
use super::db::{act_as, new_account};
use super::garden::{GardenNames, GARDEN};

pub struct Accounts<'a> {
    tx: Transaction<'a>,
    /// Who `act_as` last signed in as (None: the database owner).
    current: Option<String>,
    /// Each account's name, the display name it starts or joins a cloister with.
    names: HashMap<String, String>,
    /// The names `garden`, `friend_garden` and [`Accounts::garden_names`] use.
    garden: GardenNames,
}

/// The signed-in account's view of `name`: their Friend entry (null when not there).
pub fn friend(view: &Value, name: &str) -> Value {
    view["cloister"]["friends"]
        .as_array()
        .and_then(|fs| fs.iter().find(|f| f["display_name"] == name).cloned())
        .unwrap_or(Value::Null)
}

impl<'a> Accounts<'a> {
    pub fn begin(client: &'a mut Client) -> Self {
        Accounts {
            tx: client.transaction().unwrap(),
            current: None,
            names: HashMap::new(),
            garden: GARDEN,
        }
    }

    /// Read and share Gardens through `garden`'s names (the Garden ones by default).
    pub fn with_garden_names(mut self, garden: GardenNames) -> Self {
        self.garden = garden;
        self
    }

    /// The names this test reads and shares Gardens through.
    pub fn garden_names(&self) -> GardenNames {
        self.garden
    }

    /// Keep everything done so far, for tests about concurrent transactions. The accounts are
    /// then real: delete them with [`Committed`].
    pub fn commit(self) {
        self.tx.commit().unwrap();
    }

    /// A new account called `name`: the display name it starts or joins a cloister with.
    pub fn new_account(&mut self, name: &str) -> String {
        self.as_owner();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = new_account(&mut self.tx, &format!("{name}@{nanos}.friends.test"));
        self.names.insert(id.clone(), name.to_string());
        id
    }

    /// Mon–Fri 09:00–17:00 UTC from Sunday 4 January 2026 for `account`, with an hour of deep
    /// work planned every Workday by a Schedule (so a completed ritual is Locked In).
    pub fn workdays(&mut self, account: &str) {
        self.at("2026-01-04T12:00:00Z");
        self.settings(account, "UTC", &[1, 2, 3, 4, 5], "09:00", "17:00");
        self.expect(
            json!({
                "type": "put_schedule", "schedule_id": "weekdays", "time_zone": "UTC",
                "days": [1, 2, 3, 4, 5], "starts": "09:00", "ends": "17:00",
                "slots": [
                    {"starts": "09:00", "ends": "10:00", "label": "Deep work", "deep": true},
                    {"starts": "10:00", "ends": "17:00", "label": "Shallow work"}
                ]
            }),
            None,
        );
    }

    /// Give `account` settings (as its own `change_settings` command would).
    pub fn settings(
        &mut self,
        account: &str,
        time_zone: &str,
        workdays: &[u8],
        start: &str,
        shutdown: &str,
    ) {
        self.act_as(account);
        let answer = self.command(json!({
            "type": "change_settings", "workdays": workdays, "workday_start": start,
            "shutdown_time": shutdown, "time_zone": time_zone,
        }));
        assert_eq!(answer["outcome"], "accepted", "settings: {answer}");
    }

    /// Record that `account` completed the ritual of local `date` at `completed_at`, as a given
    /// (completing it by command needs a whole day of Loose Ends and Day Plans).
    pub fn ritual_completed(&mut self, account: &str, date: &str, completed_at: &str) {
        let role = self.current.clone();
        self.as_owner();
        self.tx
            .batch_execute("set local session_replication_role = replica")
            .unwrap();
        self.tx
            .execute(
                "insert into public.rituals (user_id, date, completed_at)
                 values ($1::text::uuid, $2::text::date, $3::text::timestamptz)",
                &[&account, &date, &completed_at],
            )
            .unwrap();
        self.tx
            .batch_execute("set local session_replication_role = origin")
            .unwrap();
        if let Some(id) = role {
            self.act_as(&id);
        }
    }

    /// Pin server time (RFC 3339) for everything that follows.
    pub fn at(&mut self, time: &str) {
        let role = self.current.clone();
        self.as_owner();
        self.tx
            .execute(
                "select set_config('cloister.server_time', $1, true)",
                &[&time],
            )
            .unwrap();
        if let Some(id) = role {
            self.act_as(&id);
        }
    }

    /// Sign in as `account`.
    pub fn act_as(&mut self, account: &str) {
        act_as(&mut self.tx, account);
        self.current = Some(account.to_string());
    }

    fn as_owner(&mut self) {
        self.tx.batch_execute("reset role").unwrap();
        self.current = None;
    }

    /// Delete `account` as the account owner would (the auth user goes).
    pub fn delete_account(&mut self, account: &str) {
        let role = self.current.clone();
        self.as_owner();
        self.tx
            .execute(
                "delete from auth.users where id = $1::text::uuid",
                &[&account],
            )
            .unwrap();
        if let Some(id) = role.filter(|id| id != account) {
            self.act_as(&id);
        }
    }

    pub fn command(&mut self, cmd: Value) -> Value {
        self.tx
            .query_one("select public.command($1)", &[&cmd])
            .unwrap()
            .get(0)
    }

    /// The signed-in account's command, expecting `reason` (None: accepted).
    pub fn expect(&mut self, cmd: Value, reason: Option<&str>) {
        let answer = self.command(cmd.clone());
        match reason {
            None => assert_eq!(answer["outcome"], "accepted", "{cmd}: {answer}"),
            Some(r) => {
                assert_eq!(answer["outcome"], "rejected", "{cmd}: {answer}");
                assert_eq!(answer["reason"], r, "{cmd}: {answer}");
            }
        }
    }

    pub fn view(&mut self) -> Value {
        self.tx
            .query_one("select public.cloister_view()", &[])
            .unwrap()
            .get(0)
    }

    /// The signed-in account's own Garden (`public.garden`).
    pub fn garden(&mut self) -> Value {
        let sql = format!("select public.{}()", self.garden.own);
        self.tx.query_one(&sql, &[]).unwrap().get(0)
    }

    /// `account`'s Garden as the signed-in account reads it (`public.friend_garden`): None when
    /// hidden.
    pub fn friend_garden(&mut self, account: &str) -> Option<Value> {
        let sql = format!("select public.{}($1::text::uuid)", self.garden.friend);
        self.tx.query_one(&sql, &[&account]).unwrap().get(0)
    }

    pub fn preview(&mut self, token: &str) -> Value {
        self.tx
            .query_one("select public.invite_preview($1)", &[&token])
            .unwrap()
            .get(0)
    }

    fn name(&self, account: &str) -> String {
        self.names
            .get(account)
            .cloned()
            .expect("an account of this test")
    }

    /// `host` starts a cloister under their name.
    pub fn start(&mut self, host: &str) {
        self.act_as(host);
        let name = self.name(host);
        self.expect(
            json!({"type": "start_cloister", "display_name": name}),
            None,
        );
    }

    /// `host` starts a cloister and creates an invite; returns its token.
    pub fn start_with_invite(&mut self, host: &str) -> String {
        self.start(host);
        self.invite(host)
    }

    /// `friend` creates an invite to their cloister; returns its token.
    pub fn invite(&mut self, friend: &str) -> String {
        self.act_as(friend);
        let before: Vec<String> = tokens(&self.view());
        self.expect(json!({"type": "create_invite"}), None);
        tokens(&self.view())
            .into_iter()
            .find(|t| !before.contains(t))
            .expect("a new invite in the view")
    }

    /// The accept_invite command for `account` and `token`, under their name.
    pub fn accept(&self, account: &str, token: &str) -> Value {
        json!({"type": "accept_invite", "token": token, "display_name": self.name(account)})
    }

    /// `account` accepts the invite `token`.
    pub fn join(&mut self, account: &str, token: &str) {
        self.act_as(account);
        let accept = self.accept(account, token);
        self.expect(accept, None);
    }

    /// The display names in the signed-in account's cloister, in the view's order.
    pub fn friend_names(&mut self) -> Vec<String> {
        let view = self.view();
        view["cloister"]["friends"]
            .as_array()
            .map(|fs| {
                fs.iter()
                    .map(|f| f["display_name"].as_str().unwrap().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The Host's display name in the signed-in account's cloister.
    pub fn host_name(&mut self) -> Option<String> {
        let view = self.view();
        view["cloister"]["friends"].as_array().and_then(|fs| {
            fs.iter()
                .find(|f| f["host"] == true)
                .map(|f| f["display_name"].as_str().unwrap().to_string())
        })
    }

    /// Run `sql` in a savepoint as the signed-in account; the SQLSTATE if it failed.
    pub fn refused(&mut self, sql: &str) -> Option<String> {
        let mut sp = self.tx.transaction().unwrap();
        match sp.batch_execute(sql) {
            Ok(()) => {
                sp.commit().unwrap();
                None
            }
            Err(e) => Some(
                e.as_db_error()
                    .expect("a database error")
                    .code()
                    .code()
                    .to_string(),
            ),
        }
    }

    /// Run `sql` (one row, one bigint) in a savepoint as the signed-in account: its value, or
    /// the SQLSTATE if it was refused.
    pub fn count(&mut self, sql: &str) -> Result<i64, String> {
        let mut sp = self.tx.transaction().unwrap();
        match sp.query_one(sql, &[]) {
            Ok(row) => {
                let n = row.get(0);
                sp.commit().unwrap();
                Ok(n)
            }
            Err(e) => Err(e
                .as_db_error()
                .expect("a database error")
                .code()
                .code()
                .to_string()),
        }
    }

    /// The text column of every row `sql` returns, as the signed-in account.
    pub fn strings(&mut self, sql: &str) -> Vec<String> {
        self.tx
            .query(sql, &[])
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect()
    }

    /// How many rows the signed-in account can see in `table` (row-level security).
    pub fn visible_rows(&mut self, table: &str) -> i64 {
        self.tx
            .query_one(&format!("select count(*) from public.{table}"), &[])
            .unwrap()
            .get(0)
    }
}

fn tokens(view: &Value) -> Vec<String> {
    view["cloister"]["invites"]
        .as_array()
        .map(|is| {
            is.iter()
                .map(|i| i["token"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// Accounts committed for real by [`Accounts::commit`], deleted (and so their cloisters ended)
/// when this is dropped, even when the test fails.
pub struct Committed(pub Vec<String>);

impl Drop for Committed {
    fn drop(&mut self) {
        let mut client = connect();
        client
            .execute(
                "delete from auth.users where id = any($1::text[]::uuid[])",
                &[&self.0],
            )
            .unwrap();
        client
            .execute(
                "delete from public.cloister_signals where user_id = any($1::text[]::uuid[])",
                &[&self.0],
            )
            .unwrap();
    }
}

/// A command `account` sends from a Device of its own (a connection and transaction of its
/// own), committed when the backend answers. Run on another thread, it reports its backend
/// process id on `pid` first, so the test can see it waiting.
pub fn command_from_another_device(
    account: &str,
    cmd: Value,
    pid: std::sync::mpsc::Sender<i32>,
) -> Result<Value, String> {
    let mut client = connect();
    let mut tx = client.transaction().unwrap();
    let id: i32 = tx.query_one("select pg_backend_pid()", &[]).unwrap().get(0);
    pid.send(id).unwrap();
    act_as(&mut tx, account);
    let answer = tx
        .query_one("select public.command($1)", &[&cmd])
        .map_err(|e| e.to_string())?
        .get(0);
    tx.commit().map_err(|e| e.to_string())?;
    Ok(answer)
}

/// Wait until backend process `pid` is waiting on a lock (another transaction holds it).
pub fn wait_until_blocked(pid: i32) {
    let mut client = connect();
    for _ in 0..200 {
        let waiting: bool = client
            .query_one(
                "select exists (select 1 from pg_stat_activity
                                where pid = $1 and wait_event_type = 'Lock')",
                &[&pid],
            )
            .unwrap()
            .get(0);
        if waiting {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("process {pid} never waited for the other transaction");
}

/// `account`'s command in an open transaction on `client`, not committed yet.
pub fn command_uncommitted<'c>(
    client: &'c mut Client,
    account: &str,
    cmd: Value,
) -> (Transaction<'c>, Value) {
    let mut tx = client.transaction().unwrap();
    act_as(&mut tx, account);
    let answer = tx
        .query_one("select public.command($1)", &[&cmd])
        .unwrap()
        .get(0);
    (tx, answer)
}
