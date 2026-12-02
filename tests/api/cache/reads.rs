use crate::support::*;
use anyhow::Result;
use redis::AsyncCommands;
use serde_json::{Value, json};
use sqlx::PgPool;

use super::{assert_keys, warm_both};

#[sqlx::test]
async fn context_loads(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    assert_eq!(
        f.owner.ok("GET", "/actuator/health", Value::Null).await?["status"],
        "UP"
    );
    f.owner.details(f.from).await?;
    let ttl: i64 = redis.ttl(f.key(f.from, 0)).await?;
    assert!((1..=300).contains(&ttl), "card cache TTL {ttl}");
    Ok(())
}

#[sqlx::test]
async fn committed_transfer_must_refresh_redis_card_details(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    warm_both(&f, &mut redis).await?;
    f.owner
        .ok(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 10.0, "committed"),
        )
        .await?;
    f.assert_state("90", "110", 1).await?;
    assert_keys(&f, &mut redis, 0, false).await?;
    assert_eq!(
        f.owner.details(f.from).await?["balance"].as_f64(),
        Some(90.0)
    );
    assert_eq!(
        f.owner.details(f.to).await?["balance"].as_f64(),
        Some(110.0)
    );
    assert_keys(&f, &mut redis, 1, true).await?;
    Ok(())
}

#[sqlx::test]
async fn top_up_must_commit_and_invalidate_redis(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    f.owner.details(f.from).await?;
    assert!(redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    f.owner
        .ok(
            "POST",
            "/transfers/top-up",
            top_up(f.from, json!(10), "top"),
        )
        .await?;
    f.assert_state("110", "100", 1).await?;
    assert!(!redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    assert_eq!(
        f.owner.details(f.from).await?["balance"].as_f64(),
        Some(110.0)
    );
    assert!(redis.exists::<_, bool>(f.key(f.from, 1)).await?);
    Ok(())
}

#[sqlx::test]
async fn late_cache_fill_cannot_make_next_read_return_old_balance(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    f.owner.details(f.from).await?;
    let old_key = f.key(f.from, 0);
    let delayed_value: String = redis.get(&old_key).await?;
    f.owner
        .ok(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 10.0, "change"),
        )
        .await?;
    // Replay the exact Redis SET from a reader that loaded the old snapshot before commit.
    let _: () = redis.set_ex(&old_key, delayed_value, 300).await?;
    assert_eq!(
        f.owner.details(f.from).await?["balance"].as_f64(),
        Some(90.0)
    );
    assert!(redis.exists::<_, bool>(f.key(f.from, 1)).await?);
    Ok(())
}
