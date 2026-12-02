use super::{
    Card, SELECT,
    page::{Page, order_by},
};
use crate::app::{
    App,
    error::{ApiError, Result},
};
use crate::auth::User;
use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Filter {
    last4: Option<String>,
    status: Option<String>,
    expiry_year: Option<i32>,
    page: i32,
    size: Option<i32>,
}

pub(super) async fn list(
    user: User,
    State(app): State<App>,
    Query(mut filter): Query<Filter>,
    Query(params): Query<Vec<(String, String)>>,
) -> Result<Json<Value>> {
    if filter
        .status
        .as_deref()
        .is_some_and(|s| !matches!(s, "ACTIVE" | "BLOCKED" | "EXPIRED"))
    {
        return Err(ApiError::bad("TYPE_MISMATCH", "Invalid card status"));
    }
    filter.last4 = filter.last4.filter(|s| !s.trim().is_empty());

    let order = order_by(&params)?;
    let page = Page::new(
        filter.page,
        filter.size,
        params.iter().any(|(key, _)| key == "sort"),
    );
    let (rows, total) = matching_cards(&app.db, user.id, &filter, &order, &page).await?;
    Ok(Json(page.response(rows, total)))
}

async fn matching_cards(
    db: &PgPool,
    owner: i64,
    filter: &Filter,
    order: &str,
    page: &Page,
) -> Result<(Vec<Card>, i64)> {
    let predicate = "WHERE c.owner_id=$1 AND ($2::varchar IS NULL OR c.last4=$2)
        AND ($3::varchar IS NULL OR c.status=$3) AND ($4::int IS NULL OR c.expiry_year=$4)";
    let mut tx = db.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM cards c {predicate}"))
        .bind(owner)
        .bind(&filter.last4)
        .bind(&filter.status)
        .bind(filter.expiry_year)
        .fetch_one(&mut *tx)
        .await?;
    let rows: Vec<Card> = sqlx::query_as(&format!(
        "{SELECT} {predicate} ORDER BY {order} LIMIT $5 OFFSET $6"
    ))
    .bind(owner)
    .bind(&filter.last4)
    .bind(&filter.status)
    .bind(filter.expiry_year)
    .bind(page.size)
    .bind(page.offset())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((rows, total))
}
