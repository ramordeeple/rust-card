use crate::{
    app::{
        App,
        error::{ApiError, Result},
    },
    auth::{Admin, User},
    cards::{self, IssueCard},
};
use axum::{
    Router,
    extract::{Query, State},
    routing::post,
};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seed {
    user_id: Option<i64>,
    count: Option<u32>,
}

fn seed_pan(index: u32) -> String {
    let digits = format!("400000{index:09}");
    let sum: u32 = digits
        .bytes()
        .enumerate()
        .map(|(i, b)| {
            let digit = u32::from(b - b'0');
            if i % 2 == 0 {
                let d = digit * 2;
                if d > 9 { d - 9 } else { d }
            } else {
                digit
            }
        })
        .sum();
    format!("{digits}{}", (10 - sum % 10) % 10)
}

async fn seed(
    app: &App,
    admin: User,
    params: Seed,
    mode: &str,
    concurrency: usize,
) -> Result<String> {
    let owner = params.user_id.unwrap_or(admin.id);
    let username: String = sqlx::query_scalar("SELECT username FROM users WHERE id=$1")
        .bind(owner)
        .fetch_optional(&app.db)
        .await?
        .ok_or_else(|| ApiError::field("userId", "User not found"))?;
    let count = params.count.unwrap_or(10_000);
    if count > 1_000_000_000 {
        return Err(ApiError::field("count", "Index exceeds card number length"));
    }
    stream::iter(0..count)
        .map(Ok)
        .try_for_each_concurrent(concurrency, |i| seed_card(app, owner, i, mode))
        .await?;
    Ok(format!("Seeded {count} cards for {username} ({mode})"))
}

async fn seed_card(app: &App, owner: i64, i: u32, mode: &str) -> Result<()> {
    tokio::time::sleep(Duration::from_millis(10)).await;
    sqlx::query("SELECT id FROM cards WHERE owner_id=$1 ORDER BY id LIMIT 10")
        .bind(owner)
        .fetch_all(&app.db)
        .await?;
    app.metrics.reads.inc();
    cards::issue(
        app,
        IssueCard {
            number: seed_pan(i),
            expiry_month: 12,
            expiry_year: 2034,
            owner_id: owner,
        },
    )
    .await?;
    app.metrics.seeded.with_label_values(&[mode]).inc();
    Ok(())
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route(
            "/api/v1/admin/debug/seed-modern",
            post(
                |Admin(admin): Admin, State(app): State<App>, Query(params)| async move {
                    seed(&app, admin, params, "modern", 50).await
                },
            ),
        )
        .route(
            "/api/v1/admin/debug/seed-classic",
            post(
                |Admin(admin): Admin, State(app): State<App>, Query(params)| async move {
                    seed(&app, admin, params, "classic", 20).await
                },
            ),
        )
}
