use super::{Card, SELECT};
use crate::app::{
    App,
    error::{ApiError, Result},
};
use crate::{app::error::Body, auth::Admin};
use axum::{Json, extract::State};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IssueCard {
    pub number: String,
    pub expiry_month: i32,
    pub expiry_year: i32,
    pub owner_id: i64,
}

pub(crate) async fn issue(app: &App, input: IssueCard) -> Result<Card> {
    input.validate()?;
    let encrypted = app.pan_key.encrypt(&input.number)?;
    let mut tx = app.db.begin().await?;
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO cards(card_number_enc,last4,expiry_month,expiry_year,owner_id)
        SELECT $1,$2,$3,$4,id FROM users WHERE id=$5 RETURNING id",
    )
    .bind(encrypted)
    .bind(&input.number[12..])
    .bind(input.expiry_month)
    .bind(input.expiry_year)
    .bind(input.owner_id)
    .fetch_optional(&mut *tx)
    .await?;
    let id = id.ok_or_else(|| ApiError::field("ownerId", "User not found"))?;
    let card = sqlx::query_as(&format!("{SELECT} WHERE c.id=$1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(card)
}

pub(super) async fn create(
    _: Admin,
    State(app): State<App>,
    Body(input): Body<IssueCard>,
) -> Result<Json<Card>> {
    issue(&app, input).await.map(Json)
}

impl IssueCard {
    fn validate(&self) -> Result<()> {
        if self.number.len() != 16 || !self.number.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ApiError::field("number", "Expected 16 digits"));
        }
        if !(1..=12).contains(&self.expiry_month) {
            return Err(ApiError::field("expiryMonth", "Expected 1 to 12"));
        }
        if self.expiry_year < 2024 {
            return Err(ApiError::field("expiryYear", "Expected 2024 or later"));
        }
        Ok(())
    }
}
