use super::evict;
use crate::app::{
    App,
    error::{ApiError, Result},
};
use crate::auth::{Admin, User};
use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use serde_json::json;

async fn change_status(app: &mut App, id: i64, owner: Option<i64>, status: &str) -> Result<()> {
    let mut tx = app.db.begin().await?;
    let (owner_id, old_status, version): (i64, String, i64) = sqlx::query_as(
        "SELECT owner_id, status, version
         FROM cards
         WHERE id=$1 AND ($2::bigint IS NULL OR owner_id=$2)
         FOR UPDATE",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::missing_card)?;
    if old_status == status && owner.is_some() {
        return Err(
            ApiError::bad("CARD_ALREADY_BLOCKED", "Card is already blocked")
                .details(json!({"cardId":id})),
        );
    }
    sqlx::query("UPDATE cards SET status=$2, version=version+1 WHERE id=$1")
        .bind(id)
        .bind(status)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    evict(app.cache.as_mut(), owner_id, &[(id, version)]).await;
    Ok(())
}

pub(super) async fn block_own(
    user: User,
    State(mut app): State<App>,
    Path(id): Path<i64>,
) -> Result<StatusCode> {
    change_status(&mut app, id, Some(user.id), "BLOCKED").await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn block(_: Admin, State(mut app): State<App>, Path(id): Path<i64>) -> Result<()> {
    change_status(&mut app, id, None, "BLOCKED").await
}

pub(super) async fn activate(
    _: Admin,
    State(mut app): State<App>,
    Path(id): Path<i64>,
) -> Result<()> {
    change_status(&mut app, id, None, "ACTIVE").await
}
