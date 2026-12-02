use crate::app::error::{ApiError, Result};
use std::{sync::LazyLock, thread::available_parallelism};
use tokio::{sync::Semaphore, task::spawn_blocking};

static PASSWORD_SLOTS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(available_parallelism().map_or(1, |count| count.get())));

pub(crate) async fn hash(password: String) -> Result<String> {
    run(move || bcrypt::hash(password, 10)).await
}

pub(super) async fn verify(password: String, hash: String) -> Result<bool> {
    run(move || bcrypt::verify(password, &hash)).await
}

async fn run<T: Send + 'static>(
    work: impl FnOnce() -> bcrypt::BcryptResult<T> + Send + 'static,
) -> Result<T> {
    let permit = PASSWORD_SLOTS.try_acquire().map_err(|_| ApiError::busy())?;
    let result = spawn_blocking(move || {
        // A cancelled HTTP request can leave blocking work running.
        let _permit = permit;
        work()
    })
    .await
    .map_err(|error| {
        tracing::error!(cancelled = error.is_cancelled(), "password worker failed");
        ApiError::internal()
    })?;
    result.map_err(|_| {
        tracing::error!("bcrypt operation failed");
        ApiError::internal()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use axum::{http::StatusCode, response::IntoResponse};
    use std::time::Duration;

    #[tokio::test]
    async fn password_work_is_rejected_when_workers_are_busy() -> anyhow::Result<()> {
        let permits = PASSWORD_SLOTS.available_permits().try_into()?;
        let _busy = PASSWORD_SLOTS.try_acquire_many(permits)?;
        let error =
            tokio::time::timeout(Duration::from_secs(1), verify(String::new(), String::new()))
                .await?
                .err()
                .context("verification should fail with all workers occupied")?;
        assert_eq!(
            error.into_response().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        Ok(())
    }
}
