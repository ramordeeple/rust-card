mod diagnostics;
mod docs;
mod metrics;
mod seed;
use crate::app::App;
use axum::Router;
pub(crate) use docs::spec;
pub(crate) use metrics::Metrics;

pub(crate) fn routes(dev: bool) -> Router<App> {
    let router = docs::routes().merge(metrics::routes());
    if dev {
        router.merge(diagnostics::routes()).merge(seed::routes())
    } else {
        router
    }
}
