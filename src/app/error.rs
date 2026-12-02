use axum::{
    Json,
    extract::{FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::fmt;

pub(crate) type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
    details: Option<Value>,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self {
            status,
            code,
            message,
            details: None,
        }
    }

    pub fn bad(code: &'static str, message: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    pub fn details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn field(field: &str, message: &'static str) -> Self {
        Self::bad("VALIDATION_ERROR", "Invalid request").details(json!({(field): message}))
    }

    pub fn missing_card() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
            "Card not found",
        )
    }

    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "Valid bearer token required",
        )
    }

    pub fn busy() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_BUSY",
            "Service is busy. Retry shortly.",
        )
    }

    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "UNKNOWN_ERROR",
            "Internal server error",
        )
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for ApiError {}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        // Database error details can contain submitted values.
        let sqlstate = error.as_database_error().and_then(|error| error.code());
        if matches!(error, sqlx::Error::PoolTimedOut)
            || matches!(sqlstate.as_deref(), Some("55P03" | "57014"))
        {
            tracing::debug!(code = ?sqlstate, "database operation timed out");
            return Self::busy();
        }
        tracing::error!(
            kind = ?std::mem::discriminant(&error),
            code = ?sqlstate,
            "database operation failed"
        );
        Self::internal()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({"timestamp": chrono::Utc::now(), "code": self.code,
            "message": self.message, "details": self.details})),
        )
            .into_response()
    }
}

pub(crate) struct Body<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = ApiError;
    async fn from_request(req: Request, state: &S) -> Result<Self> {
        Json::<T>::from_request(req, state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(|_| ApiError::bad("VALIDATION_ERROR", "Invalid JSON request"))
    }
}
