mod accounts;
mod amount;
mod ledger;
mod own;
mod top_up;

use crate::app::App;
use axum::{Router, routing::post};

pub(crate) fn routes() -> Router<App> {
    Router::new()
        .route("/transfers/own", post(own::transfer))
        .route("/transfers/top-up", post(top_up::top_up))
}
