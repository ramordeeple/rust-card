mod cache;
mod delete;
mod details;
mod issue;
mod list;
mod page;
mod pan;
mod status;
pub(crate) use cache::evict;
pub(crate) use details::details;
pub(crate) use issue::{IssueCard, issue};
pub use pan::PanKey;

use crate::app::App;
use axum::{
    Router,
    routing::{delete, get, post},
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(FromRow, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Card {
    id: i64,
    masked_number: String,
    owner_username: String,
    expiry_month: i32,
    expiry_year: i32,
    status: String,
    #[serde(with = "rust_decimal::serde::arbitrary_precision")]
    balance: Decimal,
}

const SELECT: &str = "SELECT c.id, '**** **** **** ' || COALESCE(c.last4, '????') AS masked_number,
    u.username AS owner_username, c.expiry_month, c.expiry_year, c.status, c.balance, c.version
    FROM cards c JOIN users u ON u.id=c.owner_id";

pub(crate) fn routes() -> Router<App> {
    Router::new()
        .route("/api/v1/cards", get(list::list))
        .route("/api/v1/cards/{id}", get(details::get_details))
        .route("/api/v1/cards/{id}/balance", get(details::balance))
        .route("/api/v1/cards/{id}/block", post(status::block_own))
        .route("/api/v1/admin/cards", post(issue::create))
        .route("/api/v1/admin/cards/{id}", delete(delete::remove))
        .route("/api/v1/admin/cards/{id}/block", post(status::block))
        .route("/api/v1/admin/cards/{id}/activate", post(status::activate))
}
