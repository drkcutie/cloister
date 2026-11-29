//! Several accounts in one database transaction, for the cloister rules that depend on time
//! (invite expiry, leaving at the next Workday Start) and on many accounts at once (the cap of
//! 8). Each account is a fresh `auth.users` row; [`Accounts::act_as`] signs in as one of them
//! (the same JWT claims PostgREST sets) and [`Accounts::at`] pins server time. Everything is
//! rolled back when the [`Accounts`] is dropped, so these tests leave nothing behind.
//!
//! Only the public interface is used: `public.command`, `public.cloister_view`,
//! `public.invite_preview`, `public.garth`, `public.friend_garth`, and plain `select`s that
//! row-level security filters.
#![allow(dead_code)]

use postgres::{Client, NoTls, Transaction};
use serde_json::{json, Value};

pub fn connect() -> Client {
    let url = std::env::var("CLOISTER_DB_URL")
        .unwrap_or_else(|_| "postgresql://postgres:postgres@127.0.0.1:56422/postgres".into());
    Client::connect(&url, NoTls).expect("local Supabase database (run backend/scripts/test.sh)")
}

pub struct Accounts<'a> {
    tx: Transaction<'a>,
    /// Who `act_as` last signed in as (None: the database owner).
    current: Option<String>,
}

impl<'a> Accounts<'a> {
    pub fn begin(client: &'a mut Client) -> Self {
        Accounts {
            tx: client.transaction().unwrap(),
            current: None,
        }
    }

    /// A new account; `name` is the local part of its email (and so its default display name).
    pub fn new_account(&mut self, name: &str) -> String {
        self.as_owner();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id: String = self
            .tx
            .query_one(
                "insert into auth.users (id, email) values (gen_random_uuid(), $1) returning id::text",
                &[&format!("{name}@{nanos}.friends.test")],
            )
            .unwrap()
            .get(0);
        id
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
        self.tx.batch_execute("reset role").unwrap();
        let claims = json!({ "sub": account, "role": "authenticated" }).to_string();
        self.tx
            .execute(
                "select set_config('request.jwt.claims', $1, true)",
                &[&claims],
            )
            .unwrap();
        self.tx
            .batch_execute("set local role authenticated")
            .unwrap();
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

    /// The signed-in account's own Garth (`public.garth`).
    pub fn garth(&mut self) -> Value {
        self.tx
            .query_one("select public.garth()", &[])
            .unwrap()
            .get(0)
    }

    /// `account`'s Garth as the signed-in account reads it (`public.friend_garth`): None when
    /// hidden.
    pub fn friend_garth(&mut self, account: &str) -> Option<Value> {
        self.tx
            .query_one("select public.friend_garth($1::text::uuid)", &[&account])
            .unwrap()
            .get(0)
    }

    pub fn preview(&mut self, token: &str) -> Value {
        self.tx
            .query_one("select public.invite_preview($1)", &[&token])
            .unwrap()
            .get(0)
    }

    /// The signed-in account starts a cloister and creates an invite; returns its token.
    pub fn start_with_invite(&mut self, host: &str) -> String {
        self.act_as(host);
        self.expect(json!({"type": "start_cloister"}), None);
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

    /// `account` accepts the invite `token`.
    pub fn join(&mut self, account: &str, token: &str) {
        self.act_as(account);
        self.expect(json!({"type": "accept_invite", "token": token}), None);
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
