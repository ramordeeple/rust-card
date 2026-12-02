use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

pub(crate) struct Client {
    app: Router,
    token: String,
}

impl Client {
    pub(super) fn guest(app: Router) -> Self {
        Self {
            app,
            token: String::new(),
        }
    }

    pub fn anonymous(&self) -> Self {
        Self::guest(self.app.clone())
    }

    pub async fn call(&self, method: &str, path: &str, body: Value) -> Result<(StatusCode, Value)> {
        let mut request = Request::builder().method(method).uri(path);
        if !self.token.is_empty() {
            request = request.header("Authorization", format!("Bearer {}", self.token));
        }
        let request = request
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string()))
            .with_context(|| format!("build {method} {path} request"))?;
        let response = self.app.clone().oneshot(request).await?;
        let status = response.status();
        let is_json = response
            .headers()
            .get("content-type")
            .is_some_and(|value| value.as_bytes().starts_with(b"application/json"));
        let bytes = to_bytes(response.into_body(), 1 << 20)
            .await
            .with_context(|| format!("read {method} {path} response"))?;
        let body = if bytes.is_empty() {
            Value::Null
        } else if is_json {
            serde_json::from_slice(&bytes)
                .with_context(|| format!("decode {method} {path} response"))?
        } else {
            Value::String(String::from_utf8_lossy(&bytes).into_owned())
        };
        Ok((status, body))
    }

    pub async fn ok(&self, method: &str, path: &str, body: Value) -> Result<Value> {
        let (status, result) = self.call(method, path, body).await?;
        ensure!(status.is_success(), "{method} {path}: {status} {result}");
        Ok(result)
    }

    pub async fn login(&self, name: &str) -> Result<Self> {
        let result = self
            .ok(
                "POST",
                "/api/v1/auth/login",
                json!({"username": name, "password": "password123"}),
            )
            .await?;
        let token = result["token"].as_str().context("missing login token")?;
        Ok(Self {
            app: self.app.clone(),
            token: token.to_owned(),
        })
    }

    pub async fn card(&self, owner: i64, number: &str) -> Result<i64> {
        let card = self
            .ok(
                "POST",
                "/api/v1/admin/cards",
                json!({"ownerId": owner, "number": number, "expiryMonth": 12, "expiryYear": 2034}),
            )
            .await?;
        assert_eq!(
            card["maskedNumber"],
            format!("**** **** **** {}", &number[12..])
        );
        assert!(!card.to_string().contains(number));
        card["id"].as_i64().context("missing issued card ID")
    }

    pub async fn balance(&self, id: i64) -> Result<f64> {
        let response = self
            .ok("GET", &format!("/api/v1/cards/{id}/balance"), Value::Null)
            .await?;
        response["balance"].as_f64().context("missing card balance")
    }

    pub async fn details(&self, id: i64) -> Result<Value> {
        self.ok("GET", &format!("/api/v1/cards/{id}"), Value::Null)
            .await
    }

    pub async fn expect_error(
        &self,
        method: &str,
        path: &str,
        payload: Value,
        status: u16,
        code: &str,
    ) -> Result<Value> {
        let (actual, error) = self.call(method, path, payload).await?;
        assert_eq!(actual.as_u16(), status, "{method} {path}: {error}");
        assert_eq!(error["code"], code, "{error}");
        Ok(error)
    }
}
