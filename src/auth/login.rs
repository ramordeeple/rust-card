use super::{User, password};
use crate::app::{
    App,
    error::{ApiError, Body, Result},
};
use axum::{Json, extract::State, http::StatusCode};
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{num::NonZeroU32, sync::LazyLock};

static LOGIN_RATE: LazyLock<DefaultDirectRateLimiter> = LazyLock::new(|| {
    let requests_per_second = NonZeroU32::MIN.saturating_add(49);
    RateLimiter::direct(Quota::per_second(requests_per_second))
});

#[derive(Deserialize)]
pub(crate) struct Credentials {
    pub username: String,
    pub password: String,
}

pub(super) async fn login(
    State(app): State<App>,
    Body(input): Body<Credentials>,
) -> Result<Json<Value>> {
    if input.username.trim().is_empty() || input.password.trim().is_empty() {
        return Err(ApiError::bad(
            "VALIDATION_ERROR",
            "Username and password are required",
        ));
    }
    LOGIN_RATE.check().map_err(|_| {
        ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "LOGIN_RATE_LIMIT",
            "Too many login requests. Retry shortly.",
        )
    })?;
    let invalid = || ApiError::bad("INVALID_CREDENTIALS", "Incorrect credentials");
    let row: Option<(i64, String, String, bool)> =
        sqlx::query_as("SELECT id, role, password_hash, enabled FROM users WHERE username=$1")
            .bind(&input.username)
            .fetch_optional(&app.db)
            .await?;
    let (id, role, hash, enabled) = row.ok_or_else(invalid)?;
    if !password::verify(input.password, hash).await? {
        return Err(invalid());
    }
    if !enabled {
        return Err(ApiError::bad("USER_DISABLED", "User account is disabled"));
    }
    let token = app.tokens.issue(&User {
        id,
        username: input.username,
        role,
    })?;
    Ok(Json(json!({"token": token, "type":"Bearer"})))
}
