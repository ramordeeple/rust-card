use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use sqlx::postgres::PgConnectOptions;
use std::{env, num::NonZeroU32};

pub(super) fn secret(name: &str) -> Result<Vec<u8>> {
    STANDARD
        .decode(env::var(name).with_context(|| format!("Missing {name}"))?)
        .with_context(|| format!("Invalid base64 in {name}"))
}

pub(super) fn db_max_connections() -> Result<u32> {
    match env::var("DB_MAX_CONNECTIONS") {
        Ok(value) => value
            .parse::<NonZeroU32>()
            .map(NonZeroU32::get)
            .context("DB_MAX_CONNECTIONS must be a positive integer"),
        Err(env::VarError::NotPresent) => Ok(50),
        Err(error) => Err(error).context("read DB_MAX_CONNECTIONS"),
    }
}

pub(super) fn db_options() -> Result<PgConnectOptions> {
    if let Ok(url) = env::var("DATABASE_URL") {
        return Ok(url.parse()?);
    }
    let url = env::var("DB_URL").context("Set DATABASE_URL or DB_URL")?;
    let mut options: PgConnectOptions = url.trim_start_matches("jdbc:").parse()?;

    if let Ok(username) = env::var("DB_USERNAME") {
        options = options.username(&username);
    }

    if let Ok(password) = env::var("DB_PASSWORD") {
        options = options.password(&password);
    }
    Ok(options)
}
