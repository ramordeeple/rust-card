use crate::support::*;
use anyhow::{Context, Result};
use futures_util::future::try_join_all;
use serde_json::json;
use sqlx::PgPool;
use std::time::Duration;

#[sqlx::test]
async fn reverse_transfer_locks_cards_in_ascending_id_order(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let mut blocker = f.db.begin().await?;
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid() FROM cards WHERE id=$1 FOR UPDATE")
        .bind(f.from)
        .fetch_one(&mut *blocker)
        .await?;
    let request = payment(f.to, f.from, 30.0, "reverse");
    let transfer = f.owner.ok("POST", "/transfers/own", request);
    let check_lock_order = async {
        wait_for_waiter(&f.db, pid).await?;
        // The transfer is waiting on the low ID. It must not hold the high ID yet.
        sqlx::query("SELECT id FROM cards WHERE id=$1 FOR UPDATE NOWAIT")
            .bind(f.to)
            .execute(&f.db)
            .await
            .context("higher card ID should still be unlocked")?;
        blocker.commit().await?;
        Ok(())
    };
    tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(transfer, check_lock_order)
    })
    .await
    .context("reverse transfer did not finish")??;
    f.assert_state("130", "70", 1).await?;
    Ok(())
}

#[sqlx::test]
async fn concurrent_withdrawals_do_not_create_negative_balance(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let result = tokio::try_join!(
        f.owner
            .call("POST", "/transfers/own", payment(f.from, f.to, 80.0, "one")),
        f.owner
            .call("POST", "/transfers/own", payment(f.from, f.to, 80.0, "two"))
    )?;
    let mut responses = [result.0, result.1];
    responses.sort_by_key(|r| r.0);
    assert_eq!(responses[0].0, 200);
    assert_eq!(responses[1].0, 400);
    assert_eq!(responses[1].1["code"], "INSUFFICIENT_FUNDS");
    f.assert_state("20", "180", 1).await?;
    Ok(())
}

#[sqlx::test]
async fn opposite_transfers_must_complete_without_deadlock(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let workers = (0..8).map(|worker| {
        let owner = &f.owner;
        let (from, to) = if worker % 2 == 0 {
            (f.from, f.to)
        } else {
            (f.to, f.from)
        };
        async move {
            for n in 0..10 {
                owner
                    .ok(
                        "POST",
                        "/transfers/own",
                        payment(from, to, 1.0, &format!("batch-{worker}-{n}")),
                    )
                    .await?;
            }
            Ok::<_, anyhow::Error>(())
        }
    });
    tokio::time::timeout(Duration::from_secs(30), try_join_all(workers))
        .await
        .context("opposing transfers timed out")??;
    f.assert_state("100", "100", 80).await?;
    Ok(())
}

#[sqlx::test]
async fn simultaneous_top_ups_do_not_lose_money(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let calls = (0..8).map(|n| {
        f.owner.ok(
            "POST",
            "/transfers/top-up",
            top_up(f.from, json!(10), &format!("top-{n}")),
        )
    });
    tokio::time::timeout(Duration::from_secs(30), try_join_all(calls))
        .await
        .context("simultaneous top-ups timed out")??;
    f.assert_state("180", "100", 8).await?;
    Ok(())
}

#[sqlx::test]
async fn concurrent_transfer_replays_identical_receipt(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let pay = payment(f.from, f.to, 80.0, "retry");
    let (a, b) = tokio::try_join!(
        f.owner.ok("POST", "/transfers/own", pay.clone()),
        f.owner.ok("POST", "/transfers/own", pay)
    )?;
    assert_eq!(a, b);
    f.assert_state("20", "180", 1).await?;
    Ok(())
}

#[sqlx::test]
async fn concurrent_duplicate_top_up_credits_once(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let top = top_up(f.from, json!(10), "duplicate");
    let (a, b) = tokio::try_join!(
        f.owner.call("POST", "/transfers/top-up", top.clone()),
        f.owner.call("POST", "/transfers/top-up", top)
    )?;
    let mut responses = [a, b];
    responses.sort_by_key(|r| r.0);
    assert_eq!(responses[0].0, 200);
    assert_eq!(responses[1].0, 400);
    assert_eq!(responses[1].1["code"], "DUPLICATE_REQUEST");
    f.assert_state("110", "100", 1).await?;
    Ok(())
}
