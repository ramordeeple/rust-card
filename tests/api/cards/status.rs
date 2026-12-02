use crate::support::*;
use anyhow::Result;
use serde_json::Value;
use sqlx::PgPool;

#[sqlx::test]
async fn request_block_card_success(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let response = f
        .owner
        .call(
            "POST",
            &format!("/api/v1/cards/{}/block", f.from),
            Value::Null,
        )
        .await?;
    assert_eq!(response, (axum::http::StatusCode::NO_CONTENT, Value::Null));
    assert_eq!(f.owner.details(f.from).await?["status"], "BLOCKED");
    Ok(())
}

#[sqlx::test]
async fn request_block_card_already_blocked_fails(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let path = format!("/api/v1/cards/{}/block", f.from);
    f.owner.ok("POST", &path, Value::Null).await?;
    let error = f
        .owner
        .expect_error("POST", &path, Value::Null, 400, "CARD_ALREADY_BLOCKED")
        .await?;
    assert_eq!(error["details"]["cardId"], f.from);
    assert_eq!(f.owner.details(f.from).await?["status"], "BLOCKED");
    Ok(())
}
