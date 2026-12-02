use crate::support::*;
use anyhow::Result;
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};

#[sqlx::test]
async fn card_with_ledger_history_cannot_be_deleted(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    f.owner
        .ok(
            "POST",
            "/transfers/own",
            payment(f.from, f.to, 1.0, "history"),
        )
        .await?;
    f.admin
        .expect_error(
            "DELETE",
            &format!("/api/v1/admin/cards/{}", f.from),
            Value::Null,
            500,
            "UNKNOWN_ERROR",
        )
        .await?;
    f.assert_state("99", "101", 1).await?;
    Ok(())
}

#[sqlx::test]
async fn failed_credit_rolls_back_debit_and_request_id_can_be_retried(db: PgPool) -> Result<()> {
    let (admin, owner, id) = clients(&db, None, false).await?;
    let debit = admin.card(id, "4000000000000001").await?;
    let credit = admin.card(id, "4000000000000002").await?;
    let top = |id, amount, key| json!({"cardId":id, "amount":amount,"requestId":key});
    owner
        .ok("POST", "/transfers/top-up", top(debit, "1.00", "debit"))
        .await?;
    owner
        .ok(
            "POST",
            "/transfers/top-up",
            top(credit, "9999999999999.99", "credit"),
        )
        .await?;
    let request = payment(debit, credit, 0.01, "retry-after-failure");
    assert_eq!(
        owner
            .call("POST", "/transfers/own", request.clone())
            .await?
            .1["code"],
        "AMOUNT_INVALID"
    );
    assert_eq!(owner.balance(debit).await?, 1.0);
    let logged: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM transfers WHERE request_id='retry-after-failure')",
    )
    .fetch_one(&db)
    .await?;
    assert!(!logged);
    owner
        .ok(
            "POST",
            "/transfers/own",
            payment(credit, debit, 0.01, "make-room"),
        )
        .await?;
    owner.ok("POST", "/transfers/own", request).await?;
    assert_eq!(owner.balance(debit).await?, 1.0);
    Ok(())
}

#[sqlx::test]
async fn transfer_lock_timeout_rolls_back_and_can_be_retried(db: PgPool) -> Result<()> {
    let options = db.connect_options().as_ref().clone();
    let timed_pool = PgPoolOptions::new()
        .connect_with(options.options([("lock_timeout", "100ms")]))
        .await?;
    let f = Fixture::new(timed_pool).await?;
    let mut blocker = db.begin().await?;
    sqlx::query("SELECT id FROM cards WHERE id=$1 FOR UPDATE")
        .bind(f.from)
        .execute(&mut *blocker)
        .await?;

    let request = payment(f.from, f.to, 10.0, "locked-card");
    f.owner
        .expect_error(
            "POST",
            "/transfers/own",
            request.clone(),
            503,
            "SERVICE_BUSY",
        )
        .await?;

    blocker.rollback().await?;
    f.assert_state("100", "100", 0).await?;
    f.owner.ok("POST", "/transfers/own", request).await?;
    f.assert_state("90", "110", 1).await?;
    Ok(())
}
