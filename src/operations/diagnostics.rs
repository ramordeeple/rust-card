use crate::{
    app::{
        App,
        error::{ApiError, Result},
    },
    auth::User,
    cards,
};
use axum::{
    Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use futures_util::{TryStreamExt, stream};
use tokio::sync::Semaphore;

static LOAD_TEST_SLOT: Semaphore = Semaphore::const_new(1);

async fn load(user: User, State(mut app): State<App>, Path(id): Path<i64>) -> Result<StatusCode> {
    cards::details(&app.db, app.cache.as_mut(), user.id, id).await?;
    let _permit = LOAD_TEST_SLOT.try_acquire().map_err(|_| ApiError::busy())?;
    stream::iter((0..10_000).map(Ok::<_, ApiError>))
        .try_for_each_concurrent(50, |_| async {
            let mut connection = app.cache.clone();
            cards::details(&app.db, connection.as_mut(), user.id, id).await?;
            app.metrics.reads.inc();
            Ok(())
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route(
            "/api/v1/cards/thread-test",
            get(|_: User| async { format!("{:?}", std::thread::current().id()) }),
        )
        .route("/api/v1/cards/load-test/{id}", post(load))
}
