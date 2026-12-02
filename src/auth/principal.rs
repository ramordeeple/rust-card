use crate::app::{
    App,
    error::{ApiError, Result},
};
use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header, request::Parts},
};
use serde::Serialize;

#[derive(sqlx::FromRow, Serialize)]
pub(crate) struct User {
    pub id: i64,
    pub username: String,
    pub role: String,
}

impl FromRequestParts<App> for User {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "))
            .ok_or_else(ApiError::unauthorized)?;
        let username = app.tokens.subject(token)?;
        sqlx::query_as("SELECT id, username, role FROM users WHERE username=$1 AND enabled")
            .bind(username)
            .fetch_optional(&app.db)
            .await?
            .ok_or_else(ApiError::unauthorized)
    }
}

pub(crate) struct Admin(pub User);

impl FromRequestParts<App> for Admin {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self> {
        let user = User::from_request_parts(parts, app).await?;
        if user.role != "ADMIN" {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Administrator role required",
            ));
        }
        Ok(Self(user))
    }
}
