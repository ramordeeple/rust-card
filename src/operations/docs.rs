use crate::app::App;
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::header,
    response::{Html, Redirect},
    routing::get,
};
use serde_json::Value;

const SPEC: &str = include_str!("../../docs/openapi.yaml");
const SWAGGER: &str = r##"<!doctype html><html lang="en"><meta charset="utf-8"><title>Bankcards API</title>
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5.18.2/swagger-ui.css">
<div id="swagger-ui"></div><script src="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5.18.2/swagger-ui-bundle.js"></script>
<script>SwaggerUIBundle({url:"/v3/api-docs",dom_id:"#swagger-ui"})</script></html>"##;
pub(super) fn routes() -> Router<App> {
    Router::new()
        .route(
            "/v3/api-docs",
            get(|State(app): State<App>| async move {
                ([(header::CONTENT_TYPE, "application/json")], app.openapi)
            }),
        )
        .route(
            "/v3/api-docs.yaml",
            get(|| async { ([(header::CONTENT_TYPE, "application/yaml")], SPEC) }),
        )
        .route(
            "/swagger-ui",
            get(|| async { Redirect::temporary("/swagger-ui/index.html") }),
        )
        .route(
            "/swagger-ui.html",
            get(|| async { Redirect::temporary("/swagger-ui/index.html") }),
        )
        .route("/swagger-ui/index.html", get(|| async { Html(SWAGGER) }))
}

pub(crate) fn spec() -> anyhow::Result<Bytes> {
    let document: Value = serde_yaml_ng::from_str(SPEC)?;
    Ok(serde_json::to_vec(&document)?.into())
}
