use crate::support::*;
use anyhow::Result;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn reject_invalid_transfer(db: PgPool, amount: Value) -> Result<()> {
    let f = Fixture::new(db).await?;
    let request =
        json!({"fromCardId":f.from,"toCardId":f.to,"amount":amount,"requestId":"invalid"});
    f.owner
        .expect_error("POST", "/transfers/own", request, 400, "VALIDATION_ERROR")
        .await?;
    f.assert_state("100", "100", 0).await?;
    Ok(())
}

#[sqlx::test]
async fn insufficient_funds_roll_back_both_balances_and_ledger(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .expect_error(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 101.0, "overdraft"),
            400,
            "INSUFFICIENT_FUNDS",
        )
        .await?;
    f.assert_state("100", "100", 0).await?;
    Ok(())
}

#[sqlx::test]
async fn transfer_to_same_card_is_rejected(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .expect_error(
            "POST",
            "/transfers/own",
            payment(f.from, f.from, 10.0, "same"),
            400,
            "SAME_CARD",
        )
        .await?;
    f.assert_state("100", "100", 0).await?;
    Ok(())
}

#[sqlx::test]
async fn invalid_amount_null(db: PgPool) -> Result<()> {
    reject_invalid_transfer(db, Value::Null).await?;
    Ok(())
}

#[sqlx::test]
async fn invalid_amount_zero(db: PgPool) -> Result<()> {
    reject_invalid_transfer(db, serde_json::from_str("0.00")?).await?;
    Ok(())
}

#[sqlx::test]
async fn invalid_amount_negative(db: PgPool) -> Result<()> {
    reject_invalid_transfer(db, serde_json::from_str("-1.00")?).await?;
    Ok(())
}

#[sqlx::test]
async fn invalid_amount_fractional_cent(db: PgPool) -> Result<()> {
    reject_invalid_transfer(db, serde_json::from_str("0.015")?).await?;
    Ok(())
}

#[sqlx::test]
async fn transfer_with_fraction_of_cent_is_rejected_by_service(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    // Decimal strings and JSON numbers both reach the same exact-amount validator.
    let request =
        json!({"fromCardId":f.from,"toCardId":f.to,"amount":"0.015","requestId":"fraction"});
    let error = f
        .owner
        .expect_error("POST", "/transfers/own", request, 400, "VALIDATION_ERROR")
        .await?;
    assert!(error["details"].get("amount").is_some());
    f.assert_state("100", "100", 0).await?;
    Ok(())
}

#[sqlx::test]
async fn top_up_with_fraction_of_cent_is_rejected_by_service(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let error = f
        .owner
        .expect_error(
            "POST",
            "/transfers/top-up",
            top_up(f.from, json!(0.015), "fraction"),
            400,
            "VALIDATION_ERROR",
        )
        .await?;
    assert!(error["details"].get("amount").is_some());
    f.assert_state("100", "100", 0).await?;
    Ok(())
}

#[sqlx::test]
async fn blocked_card_rejects_transfers(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .ok(
            "POST",
            &format!("/api/v1/cards/{}/block", f.from),
            Value::Null,
        )
        .await?;
    f.owner
        .expect_error(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 1.0, "blocked"),
            409,
            "CARD_NOT_ACTIVE",
        )
        .await?;
    f.assert_state("100", "100", 0).await?;
    Ok(())
}
