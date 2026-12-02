use super::evict;
use crate::app::{
    App,
    error::{ApiError, Result},
};
use crate::auth::Admin;
use axum::extract::{Path, State};

pub(super) async fn remove(
    _: Admin,
    State(mut app): State<App>,
    Path(id): Path<i64>,
) -> Result<()> {
    let row: Option<(i64, i64)> =
        sqlx::query_as("DELETE FROM cards WHERE id=$1 RETURNING owner_id,version")
            .bind(id)
            .fetch_optional(&app.db)
            .await?;
    let (owner, version) = row.ok_or_else(ApiError::missing_card)?;
    evict(app.cache.as_mut(), owner, &[(id, version)]).await;
    Ok(())
}
