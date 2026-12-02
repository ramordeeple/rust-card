use crate::app::{
    App,
    error::{ApiError, Result},
};
use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    routing::get,
};
use prometheus::{Encoder, IntCounter, IntCounterVec, Opts, Registry, TextEncoder};
use serde_json::{Value, json};

#[derive(Clone)]
pub(crate) struct Metrics {
    registry: Registry,
    pub(super) seeded: IntCounterVec,
    pub(super) reads: IntCounter,
}

impl Metrics {
    pub fn new() -> anyhow::Result<Self> {
        let registry = Registry::new();
        let seeded = IntCounterVec::new(
            Opts::new(
                "cards_seeded_total",
                "Cards issued by the development seeder",
            ),
            &["type"],
        )?;
        let reads = IntCounter::new(
            "test_read_operations_total",
            "Successful development test reads",
        )?;
        registry.register(Box::new(seeded.clone()))?;
        registry.register(Box::new(reads.clone()))?;
        Ok(Self {
            registry,
            seeded,
            reads,
        })
    }
}

async fn health(State(app): State<App>) -> (StatusCode, Json<Value>) {
    if let Err(error) = sqlx::query("SELECT 1").execute(&app.db).await {
        let sqlstate = error.as_database_error().and_then(|error| error.code());
        tracing::debug!(code = ?sqlstate, "database health check failed");
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "DOWN"})),
        );
    }
    (StatusCode::OK, Json(json!({"status": "UP"})))
}

async fn metrics(
    State(app): State<App>,
) -> Result<([(axum::http::HeaderName, &'static str); 1], Vec<u8>)> {
    let mut data = Vec::new();
    TextEncoder::new()
        .encode(&app.metrics.registry.gather(), &mut data)
        .map_err(|error| {
            tracing::error!(%error, "could not encode metrics");
            ApiError::internal()
        })?;
    Ok(([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], data))
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route("/actuator/health", get(health))
        .route("/actuator/prometheus", get(metrics))
        .route(
            "/actuator/metrics",
            get(|| async {
                Json(json!({"names":["cards_seeded_total","test_read_operations_total"]}))
            }),
        )
}
