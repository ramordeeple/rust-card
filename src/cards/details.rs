use super::{Card, SELECT, cache};
use crate::app::{
    App,
    error::{ApiError, Result},
};
use crate::auth::User;
use axum::{
    Json,
    extract::{Path, State},
};
use redis::aio::ConnectionManager;
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{FromRow, PgPool};

#[derive(FromRow)]
struct VersionedCard {
    #[sqlx(flatten)]
    card: Card,
    version: i64,
}

pub(crate) async fn details(
    db: &PgPool,
    mut connection: Option<&mut ConnectionManager>,
    owner: i64,
    id: i64,
) -> Result<Card> {
    if let Some(cache) = &mut connection {
        // Check ownership and version in PostgreSQL before trusting a cached card.
        let version = sqlx::query_scalar("SELECT version FROM cards WHERE id=$1 AND owner_id=$2")
            .bind(id)
            .bind(owner)
            .fetch_optional(db)
            .await?
            .ok_or_else(ApiError::missing_card)?;
        if let Some(card) = cache::get(cache, owner, id, version).await {
            return Ok(card);
        }
    }

    let row: VersionedCard = sqlx::query_as(&format!("{SELECT} WHERE c.id=$1 AND c.owner_id=$2"))
        .bind(id)
        .bind(owner)
        .fetch_optional(db)
        .await?
        .ok_or_else(ApiError::missing_card)?;
    if let Some(connection) = connection {
        cache::store(connection, owner, id, row.version, &row.card).await;
    }
    Ok(row.card)
}

pub(super) async fn get_details(
    user: User,
    State(mut app): State<App>,
    Path(id): Path<i64>,
) -> Result<Json<Card>> {
    let card = details(&app.db, app.cache.as_mut(), user.id, id).await?;
    Ok(Json(card))
}

#[derive(Serialize, FromRow)]
pub(super) struct Balance {
    id: i64,
    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    balance: Decimal,
}

pub(super) async fn balance(
    user: User,
    State(app): State<App>,
    Path(id): Path<i64>,
) -> Result<Json<Balance>> {
    sqlx::query_as("SELECT id, balance FROM cards WHERE id=$1 AND owner_id=$2")
        .bind(id)
        .bind(user.id)
        .fetch_optional(&app.db)
        .await?
        .map(Json)
        .ok_or_else(ApiError::missing_card)
}
