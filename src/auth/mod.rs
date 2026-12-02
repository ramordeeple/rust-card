mod login;
pub(crate) mod password;
mod principal;
mod tokens;
use crate::app::App;
use axum::{
    Json, Router,
    routing::{get, post},
};
pub(crate) use login::Credentials;
pub(crate) use principal::{Admin, User};
pub use tokens::Tokens;

pub(crate) fn routes() -> Router<App> {
    Router::new()
        .route("/api/v1/auth/login", post(login::login))
        .route("/api/v1/auth/me", get(|user: User| async { Json(user) }))
}
