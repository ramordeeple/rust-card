use anyhow::{Context, Result};

mod client;
mod fixture;
pub(crate) use client::Client;
pub(crate) use fixture::Fixture;
use rust_card::{PanKey, Tokens, bootstrap, router};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;

pub(super) async fn clients(
    db: &PgPool,
    cache: Option<redis::aio::ConnectionManager>,
    dev: bool,
) -> Result<(Client, Client, i64)> {
    bootstrap(db, "admin".into(), "password123".into(), "ADMIN").await?;
    let app = router(
        db.clone(),
        cache,
        Tokens::new(&[2; 48], Duration::from_secs(600))?,
        PanKey::new(vec![1; 32])?,
        dev,
    )?;
    let guest = Client::guest(app);
    assert_eq!(
        guest.call("GET", "/api/v1/cards", Value::Null).await?.0,
        401
    );
    let admin = guest.login("admin").await?;
    let user = admin
        .ok(
            "POST",
            "/api/v1/admin/users",
            json!({"username":"user","password":"password123"}),
        )
        .await?;
    let owner = guest.login("user").await?;
    let id = user["id"].as_i64().context("missing owner account ID")?;
    assert_eq!(
        owner.ok("GET", "/api/v1/auth/me", Value::Null).await?["id"],
        id
    );
    Ok((admin, owner, id))
}

pub(super) fn payment(from: i64, to: i64, amount: f64, key: &str) -> Value {
    json!({"fromCardId":from,"toCardId":to,"amount":amount,"requestId":key})
}
pub(super) fn top_up(id: i64, amount: Value, key: &str) -> Value {
    json!({"cardId":id,"amount":amount,"requestId":key})
}

/// Wait for a PostgreSQL backend to reach a lock held by the test.
pub(super) async fn wait_for_waiter(db: &PgPool, blocker: i32) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (
                     SELECT FROM pg_stat_activity
                     WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid))
                 )",
            )
            .bind(blocker)
            .fetch_one(db)
            .await?;
            if waiting {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .context("application never reached the expected PostgreSQL lock")?
}
