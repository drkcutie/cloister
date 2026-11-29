//! The local Supabase database, as the database owner, for tests that talk to Postgres
//! directly (`backend/scripts/test.sh` sets `CLOISTER_DB_URL`).
#![allow(dead_code)]

use postgres::{Client, NoTls, Transaction};
use serde_json::json;

pub fn connect() -> Client {
    let url = std::env::var("CLOISTER_DB_URL")
        .unwrap_or_else(|_| "postgresql://postgres:postgres@127.0.0.1:56422/postgres".into());
    Client::connect(&url, NoTls).unwrap_or_else(|e| {
        panic!(
            "can't reach the local Supabase database at {url} ({e}); run backend/scripts/test.sh"
        )
    })
}

/// A fresh account (an `auth.users` row); its id.
pub fn new_account(tx: &mut Transaction, email: &str) -> String {
    tx.query_one(
        "insert into auth.users (id, email) values (gen_random_uuid(), $1) returning id::text",
        &[&email],
    )
    .unwrap()
    .get(0)
}

/// Sign in as `user_id` for the rest of the transaction (the claims PostgREST sets).
pub fn act_as(tx: &mut Transaction, user_id: &str) {
    tx.batch_execute("reset role").unwrap();
    let claims = json!({ "sub": user_id, "role": "authenticated" }).to_string();
    tx.execute(
        "select set_config('request.jwt.claims', $1, true)",
        &[&claims],
    )
    .unwrap();
    tx.batch_execute("set local role authenticated").unwrap();
}
