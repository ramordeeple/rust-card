use anyhow::{Context, Result};
use rust_card::{PanKey, Tokens, bootstrap};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{env, time::Duration};
mod config;

pub fn load_dotenv() -> Result<()> {
    match dotenvy::dotenv() {
        Ok(_) => Ok(()),
        Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(dotenvy::Error::Io(error)) => Err(error).context("read .env"),
        Err(_) => anyhow::bail!("could not parse .env"),
    }
}

pub async fn database() -> Result<PgPool> {
    let options = config::db_options()?;
    let max_connections = config::db_max_connections()?;
    migrate(&options).await?;
    let db = PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(2))
        .connect_with(options.options([("lock_timeout", "2s"), ("statement_timeout", "5s")]))
        .await
        .context("connect to PostgreSQL")?;
    bootstrap_accounts(&db).await?;
    Ok(db)
}

async fn migrate(options: &PgConnectOptions) -> Result<()> {
    // Startup migrations can hold locks longer than an API request should wait.
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options.clone())
        .await
        .context("connect to PostgreSQL for migrations")?;
    sqlx::migrate!()
        .run(&db)
        .await
        .context("apply PostgreSQL migrations")?;
    db.close().await;
    Ok(())
}

async fn bootstrap_accounts(db: &PgPool) -> Result<()> {
    for (name, password, role) in [
        ("ADMIN_NAME", "ADMIN_PASSWORD", "ADMIN"),
        ("TEST_USERNAME", "TEST_USER_PASSWORD", "USER"),
    ] {
        match (env::var(name).ok(), env::var(password).ok()) {
            (Some(n), Some(p)) => bootstrap(db, n, p, role).await?,
            (None, None) => {}
            _ => anyhow::bail!("Set {name} and {password} together"),
        }
    }
    Ok(())
}

pub fn keys() -> Result<(Tokens, PanKey)> {
    let ttl = env::var("SECURITY_JWT_EXPIRATION")
        .unwrap_or_else(|_| "86400000".into())
        .parse()
        .context("SECURITY_JWT_EXPIRATION must be a duration in milliseconds")?;
    let tokens = Tokens::new(
        &config::secret("SECURITY_JWT_SECRET")?,
        Duration::from_millis(ttl),
    )?;
    let pan_key = PanKey::new(config::secret("SECURITY_ENC_KEY")?)?;
    Ok((tokens, pan_key))
}

pub async fn cache() -> Result<Option<redis::aio::ConnectionManager>> {
    let redis_url = env::var("REDIS_URL").ok().or_else(|| {
        env::var("SPRING_REDIS_HOST").ok().map(|host| {
            format!(
                "redis://{host}:{}",
                env::var("REDIS_PORT").unwrap_or_else(|_| "6379".into())
            )
        })
    });
    let cache = match redis_url {
        Some(url) => Some(
            redis::Client::open(url)
                .context("configure Redis")?
                .get_connection_manager_with_config(
                    redis::aio::ConnectionManagerConfig::new()
                        .set_connection_timeout(Duration::from_secs(1))
                        .set_response_timeout(Duration::from_millis(500)),
                )
                .await
                .context("connect to Redis")?,
        ),
        None => None,
    };
    Ok(cache)
}

pub fn dev_profile() -> bool {
    env::var("SPRING_PROFILES_ACTIVE")
        .unwrap_or_default()
        .split(',')
        .any(|p| p.trim() == "dev")
}
