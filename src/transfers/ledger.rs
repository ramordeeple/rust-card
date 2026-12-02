use crate::app::error::{ApiError, Result};
use chrono::{DateTime, NaiveDateTime, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{FromRow, PgConnection};

#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Receipt {
    pub id: i64,
    pub from_masked: String,
    pub to_masked: String,
    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    pub amount: Decimal,
    pub created_at: DateTime<Utc>,
}

pub(super) async fn lock_request_and_find_transfer(
    db: &mut PgConnection,
    key: &str,
) -> Result<Option<i64>> {
    if key.trim().is_empty() || key.chars().count() > 64 {
        return Err(ApiError::field("requestId", "Expected 1 to 64 characters"));
    }
    // Serialize first attempts and retries even before the ledger row exists.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(key)
        .execute(&mut *db)
        .await?;
    Ok(
        sqlx::query_scalar("SELECT id FROM transfers WHERE request_id=$1")
            .bind(key)
            .fetch_optional(db)
            .await?,
    )
}

pub(super) async fn record(
    db: &mut PgConnection,
    from: Option<i64>,
    to: i64,
    amount: Decimal,
    request: &str,
) -> Result<(i64, NaiveDateTime)> {
    Ok(sqlx::query_as(
        "INSERT INTO transfers(from_card_id,to_card_id,amount,request_id,created_at)
        VALUES($1,$2,$3,$4,CURRENT_TIMESTAMP AT TIME ZONE 'UTC') RETURNING id,created_at",
    )
    .bind(from)
    .bind(to)
    .bind(amount)
    .bind(request)
    .fetch_one(db)
    .await?)
}

pub(super) async fn receipt(db: &mut PgConnection, id: i64, owner: i64) -> Result<Receipt> {
    sqlx::query_as(
        "SELECT t.id, '**** **** **** ' || f.last4 AS from_masked,
             '**** **** **** ' || d.last4 AS to_masked, t.amount, t.created_at AT TIME ZONE 'UTC' AS created_at
         FROM transfers t JOIN cards f ON f.id=t.from_card_id JOIN cards d ON d.id=t.to_card_id
         WHERE t.id=$1 AND f.owner_id=$2 AND d.owner_id=$2")
        .bind(id)
    .bind(owner)
    .fetch_optional(db)
    .await?
        .ok_or_else(||ApiError::bad("CARD_NOT_FOUND_OR_NOT_OWNED","Transfer not owned by user"))
}
