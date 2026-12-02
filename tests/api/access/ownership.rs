use crate::support::*;
use anyhow::{Context, Result};
use redis::AsyncCommands;
use serde_json::Value;
use sqlx::PgPool;

#[sqlx::test]
async fn foreign_card_details_must_be_denied_on_cold_cache(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    let (stranger, _) = f.stranger().await?;
    assert!(!redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    stranger
        .expect_error(
            "GET",
            &format!("/api/v1/cards/{}", f.from),
            Value::Null,
            404,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    assert!(!redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    Ok(())
}

#[sqlx::test]
async fn foreign_card_details_must_be_denied_on_warm_cache(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    let (stranger, _) = f.stranger().await?;
    f.owner.details(f.from).await?;
    assert!(redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    stranger
        .expect_error(
            "GET",
            &format!("/api/v1/cards/{}", f.from),
            Value::Null,
            404,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    Ok(())
}

#[sqlx::test]
async fn foreign_balance_is_denied(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let (stranger, _) = f.stranger().await?;
    stranger
        .expect_error(
            "GET",
            &format!("/api/v1/cards/{}/balance", f.from),
            Value::Null,
            404,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    Ok(())
}

#[sqlx::test]
async fn card_list_contains_only_owned_cards(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let (_, stranger_id) = f.stranger().await?;
    f.admin.card(stranger_id, "4000000000003333").await?;
    let page = f
        .owner
        .ok("GET", "/api/v1/cards?sort=id,asc", Value::Null)
        .await?;
    assert_eq!(page["totalElements"], 2);
    let ids: Vec<_> = page["content"]
        .as_array()
        .context("missing card page content")?
        .iter()
        .map(|card| card["id"].as_i64().context("missing card ID"))
        .collect::<Result<_>>()?;
    assert_eq!(ids, [f.from, f.to]);
    Ok(())
}

#[sqlx::test]
async fn foreign_card_cannot_be_blocked_or_used_for_load_test(db: PgPool) -> Result<()> {
    let f = Fixture::dev(db).await?;
    let (stranger, _) = f.stranger().await?;
    for path in [
        format!("/api/v1/cards/{}/block", f.from),
        format!("/api/v1/cards/load-test/{}", f.from),
    ] {
        stranger
            .expect_error(
                "POST",
                &path,
                Value::Null,
                404,
                "CARD_NOT_FOUND_OR_NOT_OWNED",
            )
            .await?;
    }
    assert_eq!(f.owner.details(f.from).await?["status"], "ACTIVE");
    Ok(())
}

#[sqlx::test]
async fn diagnostics_are_unavailable_without_dev_profile(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let load_path = format!("/api/v1/cards/load-test/{}", f.from);
    let (status, _) = f.owner.call("POST", &load_path, Value::Null).await?;
    assert_eq!(status, 404);

    // Without the dev route, the normal card-details route rejects a nonnumeric ID.
    let (status, _) = f
        .owner
        .call("GET", "/api/v1/cards/thread-test", Value::Null)
        .await?;
    assert_eq!(status, 400);
    Ok(())
}
