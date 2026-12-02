use super::{
    accounts::{change_balance, lock_pair, validate_transfer},
    amount::Amount,
    ledger::{Receipt, lock_request_and_find_transfer, receipt, record},
};
use crate::{
    app::{
        App,
        error::{Body, Result},
    },
    auth::User,
    cards::evict,
};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Transfer {
    from_card_id: i64,
    to_card_id: i64,
    amount: Amount,
    request_id: String,
}

pub(super) async fn transfer(
    user: User,
    State(mut app): State<App>,
    Body(input): Body<Transfer>,
) -> Result<Json<Receipt>> {
    let amount = input.amount.parse()?;
    let mut tx = app.db.begin().await?;

    if let Some(id) = lock_request_and_find_transfer(&mut tx, &input.request_id).await? {
        let saved = receipt(&mut tx, id, user.id).await?;
        tx.commit().await?;
        return Ok(Json(saved));
    }
    let (from, to) = lock_pair(&mut tx, user.id, input.from_card_id, input.to_card_id).await?;
    validate_transfer(&from, &to, amount)?;
    change_balance(&mut tx, from.id, -amount).await?;
    change_balance(&mut tx, to.id, amount).await?;
    let (id, created_at) = record(&mut tx, Some(from.id), to.id, amount, &input.request_id).await?;
    tx.commit().await?;
    evict(
        app.cache.as_mut(),
        user.id,
        &[(from.id, from.version), (to.id, to.version)],
    )
    .await;
    Ok(Json(Receipt {
        id,
        from_masked: format!("**** **** **** {}", from.last4),
        to_masked: format!("**** **** **** {}", to.last4),
        amount,
        created_at: created_at.and_utc(),
    }))
}
