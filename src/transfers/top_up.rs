use super::{
    accounts::change_balance,
    amount::Amount,
    ledger::{lock_request_and_find_transfer, record},
};
use crate::app::error::ApiError;
use crate::{
    app::{
        App,
        error::{Body, Result},
    },
    auth::User,
    cards::evict,
};
use axum::extract::State;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TopUp {
    card_id: i64,
    amount: Amount,
    request_id: String,
}

pub(super) async fn top_up(
    user: User,
    State(mut app): State<App>,
    Body(input): Body<TopUp>,
) -> Result<()> {
    let amount = input.amount.parse()?;
    let mut tx = app.db.begin().await?;
    if lock_request_and_find_transfer(&mut tx, &input.request_id)
        .await?
        .is_some()
    {
        return Err(ApiError::bad("DUPLICATE_REQUEST", "Duplicated request ID"));
    }
    let version =
        sqlx::query_scalar("SELECT version FROM cards WHERE id=$1 AND owner_id=$2 FOR UPDATE")
            .bind(input.card_id)
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(ApiError::missing_card)?;
    change_balance(&mut tx, input.card_id, amount).await?;
    record(&mut tx, None, input.card_id, amount, &input.request_id).await?;
    tx.commit().await?;
    evict(app.cache.as_mut(), user.id, &[(input.card_id, version)]).await;
    Ok(())
}
