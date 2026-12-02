use anyhow::{Context, Result};
use sqlx::PgPool;

#[sqlx::test]
async fn fresh_database_rejects_deleting_card_owners(db: PgPool) -> Result<()> {
    let owner = insert_owner_with_card(&db).await?;
    assert_owner_delete_is_blocked(&db, owner).await
}

#[sqlx::test(migrations = false)]
async fn migrated_legacy_database_rejects_deleting_card_owners(db: PgPool) -> Result<()> {
    sqlx::raw_sql(include_str!("../migrations/0001_bankcards.sql"))
        .execute(&db)
        .await?;
    sqlx::raw_sql(
        "ALTER TABLE cards DROP CONSTRAINT cards_owner_id_fkey,
         ADD CONSTRAINT fk_cards_owner FOREIGN KEY (owner_id) REFERENCES users(id) ON DELETE CASCADE",
    )
    .execute(&db)
    .await?;
    let owner = insert_owner_with_card(&db).await?;

    sqlx::migrate!().run(&db).await?;
    assert_owner_delete_is_blocked(&db, owner).await
}

async fn insert_owner_with_card(db: &PgPool) -> Result<i64> {
    let owner = sqlx::query_scalar(
        "INSERT INTO users (username, password_hash, role)
         VALUES ('fixture-owner', 'unused-test-hash', 'USER') RETURNING id",
    )
    .fetch_one(db)
    .await?;
    sqlx::query(
        "INSERT INTO cards (owner_id, card_number_enc, last4, expiry_month, expiry_year)
         VALUES ($1, 'fixture-ciphertext', '4242', 12, 2034)",
    )
    .bind(owner)
    .execute(db)
    .await?;
    Ok(owner)
}

async fn assert_owner_delete_is_blocked(db: &PgPool, owner: i64) -> Result<()> {
    let result = sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(owner)
        .execute(db)
        .await;

    let Err(sqlx::Error::Database(error)) = result else {
        anyhow::bail!("expected a foreign-key error when deleting the owner, got {result:?}");
    };
    assert!(error.is_foreign_key_violation());

    let saved_owner: i64 = sqlx::query_scalar(
        "SELECT u.id FROM users u JOIN cards c ON c.owner_id=u.id WHERE u.id=$1",
    )
    .bind(owner)
    .fetch_optional(db)
    .await?
    .context("owner and card must survive the rejected delete")?;
    assert_eq!(saved_owner, owner);
    Ok(())
}
