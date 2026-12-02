use crate::support::*;
use anyhow::Result;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test]
async fn transfer_cannot_debit_foreign_card(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let (stranger, _) = f.stranger().await?;
    let err = stranger
        .expect_error(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 10.0, "foreign"),
            400,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    assert_eq!(err["details"]["side"], "FROM");
    f.assert_state("100", "100", 0).await?;
    Ok(())
}

#[sqlx::test]
async fn foreign_user_cannot_replay_owners_transfer(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let (stranger, _) = f.stranger().await?;
    let request = payment(f.from, f.to, 10.0, "owner-only");
    f.owner
        .ok("POST", "/transfers/own", request.clone())
        .await?;
    stranger
        .expect_error(
            "POST",
            "/transfers/own",
            request,
            400,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    f.assert_state("90", "110", 1).await?;
    Ok(())
}

#[sqlx::test]
async fn foreign_recipient_and_top_up_are_rejected(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let (stranger, stranger_id) = f.stranger().await?;
    let foreign = f.admin.card(stranger_id, "4000000000003333").await?;
    sqlx::query("UPDATE cards SET balance=100 WHERE id=$1")
        .bind(foreign)
        .execute(&f.db)
        .await?;
    let err = f
        .owner
        .expect_error(
            "POST",
            "/transfers/own",
            payment(f.from, foreign, 10.0, "foreign"),
            400,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    assert_eq!(err["details"]["side"], "TO");
    f.owner
        .expect_error(
            "POST",
            "/transfers/top-up",
            top_up(foreign, json!(10), "foreign-top"),
            404,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    assert_eq!(stranger.balance(foreign).await?, 100.0);
    f.assert_state("100", "100", 0).await?;
    Ok(())
}
