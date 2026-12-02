use crate::support::*;
use anyhow::Result;
use redis::AsyncCommands;
use serde_json::Value;
use sqlx::PgPool;

#[sqlx::test]
async fn user_block_persists_and_invalidates_cached_status(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    f.owner.details(f.from).await?;
    assert!(redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    assert_eq!(
        f.owner
            .call(
                "POST",
                &format!("/api/v1/cards/{}/block", f.from),
                Value::Null
            )
            .await?
            .0,
        204
    );
    assert!(!redis.exists::<_, bool>(f.key(f.from, 0)).await?);
    let status: String = sqlx::query_scalar("SELECT status FROM cards WHERE id=$1")
        .bind(f.from)
        .fetch_one(&f.db)
        .await?;
    assert_eq!(status, "BLOCKED");
    assert_eq!(f.owner.details(f.from).await?["status"], "BLOCKED");
    Ok(())
}

#[sqlx::test]
async fn admin_status_changes_and_deletion_invalidate_cache(db: PgPool) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    let path = format!("/api/v1/admin/cards/{}", f.from);
    f.owner.details(f.from).await?;
    for (version, action, status) in [(0, "block", "BLOCKED"), (1, "activate", "ACTIVE")] {
        assert!(redis.exists::<_, bool>(f.key(f.from, version)).await?);
        f.admin
            .ok("POST", &format!("{path}/{action}"), Value::Null)
            .await?;
        assert!(!redis.exists::<_, bool>(f.key(f.from, version)).await?);
        assert_eq!(f.owner.details(f.from).await?["status"], status);
    }
    assert!(redis.exists::<_, bool>(f.key(f.from, 2)).await?);
    f.admin.ok("DELETE", &path, Value::Null).await?;
    assert!(!redis.exists::<_, bool>(f.key(f.from, 2)).await?);
    f.owner
        .expect_error(
            "GET",
            &format!("/api/v1/cards/{}", f.from),
            Value::Null,
            404,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    Ok(())
}
