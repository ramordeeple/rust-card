use crate::support::*;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test]
async fn anonymous_user_cannot_read_cards(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .anonymous()
        .expect_error(
            "GET",
            &format!("/api/v1/cards/{}", f.from),
            Value::Null,
            401,
            "UNAUTHORIZED",
        )
        .await?;
    Ok(())
}

#[sqlx::test]
async fn admin_endpoints_should_be_forbidden_for_user(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .expect_error("POST", "/api/v1/admin/cards", Value::Null, 403, "FORBIDDEN")
        .await?;
    f.owner
        .expect_error("POST", "/api/v1/admin/users", Value::Null, 403, "FORBIDDEN")
        .await?;
    Ok(())
}

#[sqlx::test]
async fn admin_endpoints_should_be_accessible_for_admin(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let card=f.admin.ok("POST","/api/v1/admin/cards",json!({"ownerId":f.owner_id,"number":"4111111111114242","expiryMonth":10,"expiryYear":2040})).await?;
    assert_eq!(card["maskedNumber"], "**** **** **** 4242");
    assert_eq!(
        f.owner
            .details(card["id"].as_i64().context("missing card ID")?)
            .await?,
        card
    );
    Ok(())
}

#[sqlx::test]
async fn anonymous_user_cannot_access_admin_endpoints(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .anonymous()
        .expect_error(
            "POST",
            "/api/v1/admin/cards",
            Value::Null,
            401,
            "UNAUTHORIZED",
        )
        .await?;
    Ok(())
}

#[sqlx::test]
async fn user_cannot_block_activate_or_delete_cards_as_admin(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let path = format!("/api/v1/admin/cards/{}", f.from);
    for (method, route) in [
        ("POST", format!("{path}/block")),
        ("POST", format!("{path}/activate")),
        ("DELETE", path),
    ] {
        f.owner
            .expect_error(method, &route, Value::Null, 403, "FORBIDDEN")
            .await?;
    }
    assert_eq!(f.owner.details(f.from).await?["status"], "ACTIVE");
    Ok(())
}

#[sqlx::test]
async fn disabled_account_loses_access_with_existing_token(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    sqlx::query("UPDATE users SET enabled=false WHERE id=$1")
        .bind(f.owner_id)
        .execute(&f.db)
        .await?;
    f.owner
        .expect_error(
            "GET",
            &format!("/api/v1/cards/{}", f.from),
            Value::Null,
            401,
            "UNAUTHORIZED",
        )
        .await?;
    Ok(())
}
