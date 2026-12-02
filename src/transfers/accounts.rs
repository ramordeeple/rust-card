use crate::app::error::{ApiError, Result};
use axum::http::StatusCode;
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::json;
use sqlx::{FromRow, PgConnection};

#[derive(FromRow)]
pub(super) struct Account {
    pub id: i64,
    pub last4: String,
    status: String,
    balance: Decimal,
    pub version: i64,
}

impl Account {
    fn active(&self, side: &str) -> Result<()> {
        if self.status != "ACTIVE" {
            return Err(
                ApiError::new(StatusCode::CONFLICT, "CARD_NOT_ACTIVE", "Card is inactive")
                    .details(json!({"cardId":self.id,"side":side,"status":self.status})),
            );
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shortfall {
    card_id: i64,
    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    available: Decimal,
    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    requested_amount: Decimal,
}

fn missing(side: &str) -> ApiError {
    ApiError::bad("CARD_NOT_FOUND_OR_NOT_OWNED", "Card not found").details(json!({"side":side}))
}

pub(super) async fn lock_pair(
    db: &mut PgConnection,
    owner: i64,
    from_id: i64,
    to_id: i64,
) -> Result<(Account, Account)> {
    // All transfers acquire both row locks in the same order, including reverse transfers.
    let mut cards: Vec<Account> = sqlx::query_as(
        "SELECT id,last4,status,balance,version FROM cards
        WHERE owner_id=$1 AND id IN ($2,$3) ORDER BY id FOR UPDATE",
    )
    .bind(owner)
    .bind(from_id)
    .bind(to_id)
    .fetch_all(db)
    .await?;

    let source = cards
        .iter()
        .position(|card| card.id == from_id)
        .ok_or_else(|| missing("FROM"))?;
    if from_id == to_id {
        return Err(
            ApiError::bad("SAME_CARD", "Cannot transfer to the same card")
                .details(json!({"cardId":from_id})),
        );
    }
    let from = cards.swap_remove(source);
    let to = cards
        .into_iter()
        .find(|card| card.id == to_id)
        .ok_or_else(|| missing("TO"))?;
    Ok((from, to))
}

pub(super) fn validate_transfer(from: &Account, to: &Account, amount: Decimal) -> Result<()> {
    from.active("FROM")?;
    to.active("TO")?;
    if amount > from.balance {
        let details = Shortfall {
            card_id: from.id,
            available: from.balance,
            requested_amount: amount,
        };
        return Err(
            ApiError::bad("INSUFFICIENT_FUNDS", "Insufficient funds").details(json!(details))
        );
    }
    Ok(())
}

pub(super) async fn change_balance(db: &mut PgConnection, id: i64, delta: Decimal) -> Result<()> {
    sqlx::query("UPDATE cards SET balance=balance+$2,version=version+1 WHERE id=$1")
        .bind(id)
        .bind(delta)
        .execute(db)
        .await
        .map_err(|e| {
            if e.as_database_error().and_then(|e| e.code()).as_deref() == Some("22003") {
                ApiError::bad("AMOUNT_INVALID", "Balance exceeds supported range")
            } else {
                e.into()
            }
        })?;
    Ok(())
}
