use anyhow::Context;
use axum::{Json, Router, extract::State, routing::post};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    app::App,
    app::error::{ApiError, Body, Result},
    auth::{Admin, Credentials, password},
};

async fn insert(db: &PgPool, username: &str, password: String, role: &str) -> Result<Option<i64>> {
    if username.trim().is_empty() || username.chars().count() > 64 {
        return Err(ApiError::field("username", "Use 1 to 64 characters"));
    }
    if password.trim().is_empty() || password.len() > 72 {
        return Err(ApiError::field(
            "password",
            "Use a nonblank password of at most 72 bytes",
        ));
    }
    let hash = password::hash(password).await?;
    let user_id = sqlx::query_scalar(
        "INSERT INTO users(username,password_hash,role)
         VALUES ($1,$2,$3) ON CONFLICT (username) DO NOTHING RETURNING id",
    )
    .bind(username)
    .bind(hash)
    .bind(role)
    .fetch_optional(db)
    .await?;
    Ok(user_id)
}

pub async fn bootstrap(
    db: &PgPool,
    username: String,
    password: String,
    role: &str,
) -> anyhow::Result<()> {
    insert(db, &username, password, role)
        .await
        .with_context(|| format!("could not bootstrap {role} account"))?;
    Ok(())
}

async fn create(
    _: Admin,
    State(app): State<App>,
    Body(input): Body<Credentials>,
) -> Result<Json<Value>> {
    if input.password.chars().count() < 8 {
        return Err(ApiError::field("password", "Use at least eight characters"));
    }
    let Credentials { username, password } = input;
    let id = insert(&app.db, &username, password, "USER")
        .await?
        .ok_or_else(|| {
            ApiError::bad("USERNAME_TAKEN", "Username already exists")
                .details(json!({"username": username}))
        })?;
    Ok(Json(
        json!({"id":id, "username":username, "role":"USER", "enabled":true}),
    ))
}

pub(crate) fn routes() -> Router<App> {
    Router::new().route("/api/v1/admin/users", post(create))
}
