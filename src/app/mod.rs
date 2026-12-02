pub(crate) mod error;
use crate::{PanKey, Tokens, auth, cards, operations, transfers, users};
use axum::{Router, body::Bytes};
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

#[derive(Clone)]
pub(crate) struct App {
    pub(crate) db: PgPool,
    // Axum clones state per request. Share the prepared JWT keys across those clones.
    pub(crate) tokens: Arc<Tokens>,
    pub(crate) pan_key: PanKey,
    pub(crate) cache: Option<ConnectionManager>,
    pub(crate) metrics: operations::Metrics,
    pub(crate) openapi: Bytes,
}

pub fn router(
    db: PgPool,
    cache: Option<ConnectionManager>,
    tokens: Tokens,
    pan_key: PanKey,
    dev: bool,
) -> anyhow::Result<Router> {
    let app = App {
        db,
        cache,
        tokens: Arc::new(tokens),
        pan_key,
        metrics: operations::Metrics::new()?,
        openapi: operations::spec()?,
    };

    Ok(auth::routes()
        .merge(users::routes())
        .merge(cards::routes())
        .merge(transfers::routes())
        .merge(operations::routes(dev))
        .layer(CorsLayer::very_permissive().max_age(std::time::Duration::from_secs(3600)))
        .with_state(app))
}
