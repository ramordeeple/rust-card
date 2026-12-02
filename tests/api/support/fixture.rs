use super::{Client, clients};
use anyhow::{Context, Result};
use redis::{AsyncCommands, aio::ConnectionManager};
use serde_json::json;
use sqlx::PgPool;

async fn cache_connection() -> Result<ConnectionManager> {
    let url = std::env::var("TEST_REDIS_URL")
        .context("Set TEST_REDIS_URL to a disposable Redis database or run scripts/test")?;
    redis::Client::open(url)?
        .get_connection_manager()
        .await
        .context("connect to test Redis")
}

pub(crate) struct Fixture {
    pub db: PgPool,
    pub admin: Client,
    pub owner: Client,
    pub owner_id: i64,
    pub from: i64,
    pub to: i64,
}

impl Fixture {
    pub async fn new(db: PgPool) -> Result<Self> {
        Self::setup(db, None, false).await
    }

    pub async fn dev(db: PgPool) -> Result<Self> {
        Self::setup(db, None, true).await
    }

    pub async fn cached(db: PgPool) -> Result<(Self, ConnectionManager)> {
        let mut cache = cache_connection().await?;
        // SQLx isolates PostgreSQL per test. Reserve a separate range of owner IDs
        // in shared Redis so parallel runs cannot read each other's cached cards.
        let range: i64 = cache.incr("rust-card:tests:owner-range", 1).await?;
        sqlx::query("SELECT setval(pg_get_serial_sequence('users','id'),$1)")
            .bind(range * 100)
            .execute(&db)
            .await?;
        let fixture = Self::setup(db, Some(cache.clone()), false).await?;
        Ok((fixture, cache))
    }

    async fn setup(db: PgPool, cache: Option<ConnectionManager>, dev: bool) -> Result<Self> {
        let (admin, owner, owner_id) = clients(&db, cache, dev).await?;
        let from = admin.card(owner_id, "4000000000001111").await?;
        let to = admin.card(owner_id, "4000000000002222").await?;
        // Opening balances are fixtures, so the ledger starts empty.
        sqlx::query("UPDATE cards SET balance=100 WHERE owner_id=$1")
            .bind(owner_id)
            .execute(&db)
            .await?;
        Ok(Self {
            db,
            admin,
            owner,
            owner_id,
            from,
            to,
        })
    }

    pub async fn stranger(&self) -> Result<(Client, i64)> {
        let account = self
            .admin
            .ok(
                "POST",
                "/api/v1/admin/users",
                json!({"username":"stranger","password":"password123"}),
            )
            .await?;
        let id = account["id"]
            .as_i64()
            .context("missing stranger account ID")?;
        Ok((self.owner.login("stranger").await?, id))
    }

    pub fn key(&self, id: i64, version: i64) -> String {
        format!("rust-card:cards:{}:{id}:{version}", self.owner_id)
    }

    pub async fn assert_state(&self, from: &str, to: &str, entries: i64) -> Result<()> {
        use rust_decimal::Decimal;
        let balances: Vec<Decimal> =
            sqlx::query_scalar("SELECT balance FROM cards WHERE id IN ($1,$2) ORDER BY id")
                .bind(self.from)
                .bind(self.to)
                .fetch_all(&self.db)
                .await?;
        assert_eq!(balances, [from.parse::<Decimal>()?, to.parse()?]);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM transfers")
            .fetch_one(&self.db)
            .await?;
        assert_eq!(count, entries);
        Ok(())
    }
}
