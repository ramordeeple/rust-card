use crate::support::*;
use anyhow::{Context, Result};
use rust_decimal::Decimal;
use sqlx::PgPool;

#[sqlx::test]
async fn should_transfer_funds_and_persist(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    sqlx::query("UPDATE cards SET balance=10 WHERE id=$1")
        .bind(f.to)
        .execute(&f.db)
        .await?;
    let receipt = f
        .owner
        .ok(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 30.0, "rid-1"),
        )
        .await?;
    f.assert_state("70", "40", 1).await?;
    let entry: (i64, i64, Decimal, String) = sqlx::query_as(
        "SELECT from_card_id,to_card_id,amount,request_id FROM transfers WHERE id=$1",
    )
    .bind(receipt["id"].as_i64().context("missing card ID")?)
    .fetch_one(&f.db)
    .await?;
    assert_eq!(entry, (f.from, f.to, Decimal::from(30), "rid-1".into()));
    assert_eq!(receipt["fromMasked"], "**** **** **** 1111");
    assert_eq!(receipt["toMasked"], "**** **** **** 2222");
    Ok(())
}

#[sqlx::test]
async fn should_return_existing_transfer_when_idempotent(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let pay = payment(f.from, f.to, 30.0, "rid-2");
    let original = f.owner.ok("POST", "/transfers/own", pay.clone()).await?;
    let replay = f.owner.ok("POST", "/transfers/own", pay).await?;
    assert_eq!(replay, original);
    f.assert_state("70", "130", 1).await?;
    Ok(())
}

#[sqlx::test]
async fn should_fail_when_source_card_not_found_or_not_owned(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let err = f
        .owner
        .expect_error(
            "POST",
            "/transfers/own",
            payment(-1, f.to, 10.0, "missing"),
            400,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    assert_eq!(err["details"]["side"], "FROM");
    f.assert_state("100", "100", 0).await?;
    Ok(())
}
