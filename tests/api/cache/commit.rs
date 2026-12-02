use crate::support::*;
use anyhow::{Context, Result};
use sqlx::PgPool;
use std::time::Duration;

use super::{assert_keys, warm_both};
enum CommitOutcome {
    Commit,
    Rollback,
}

async fn check_commit_boundary(db: PgPool, outcome: CommitOutcome) -> Result<()> {
    let (f, mut redis) = Fixture::cached(db).await?;
    warm_both(&f, &mut redis).await?;
    install_gate(&f.db, &outcome).await?;
    let mut gate = f.db.begin().await?;
    let (pid, _): (i32, ()) =
        sqlx::query_as("SELECT pg_backend_pid(),pg_advisory_xact_lock(501,17)")
            .fetch_one(&mut *gate)
            .await?;
    let request = payment(f.from, f.to, 10.0, "at-commit");
    let transfer = f.owner.call("POST", "/transfers/own", request);
    let check_pending_commit = async {
        wait_for_waiter(&f.db, pid).await?;
        f.assert_state("100", "100", 0).await?;
        assert_keys(&f, &mut redis, 0, true).await?;
        gate.commit().await?;
        Ok(())
    };
    let ((status, error), ()) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(transfer, check_pending_commit)
    })
    .await
    .context("transfer did not finish after releasing the commit gate")??;
    match outcome {
        CommitOutcome::Commit => {
            assert_eq!(status, 200, "{error}");
            f.assert_state("90", "110", 1).await?;
            assert_keys(&f, &mut redis, 0, false).await?;
        }
        CommitOutcome::Rollback => {
            assert_eq!(status, 500);
            f.assert_state("100", "100", 0).await?;
            assert_keys(&f, &mut redis, 0, true).await?;
            assert_keys(&f, &mut redis, 1, false).await?;
            for id in [f.from, f.to] {
                assert_eq!(f.owner.details(id).await?["balance"].as_f64(), Some(100.0));
            }
        }
    }
    Ok(())
}

async fn install_gate(db: &PgPool, outcome: &CommitOutcome) -> Result<()> {
    // A deferred trigger runs after both balances and the ledger row have been written.
    // Park the application's real COMMIT there while a separate connection checks visibility.
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION pause_commit() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            PERFORM pg_advisory_xact_lock(501, 17);
            IF TG_ARGV[0] = 'rollback' THEN
                RAISE EXCEPTION 'intentional deferred failure';
            END IF;
            RETURN NULL;
        END $$;
    "#,
    )
    .execute(db)
    .await?;
    let trigger = match outcome {
        CommitOutcome::Commit => {
            "CREATE CONSTRAINT TRIGGER gate AFTER INSERT ON transfers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION pause_commit('commit')"
        }
        CommitOutcome::Rollback => {
            "CREATE CONSTRAINT TRIGGER gate AFTER INSERT ON transfers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION pause_commit('rollback')"
        }
    };
    sqlx::query(trigger).execute(db).await?;
    Ok(())
}

#[sqlx::test]
async fn eviction_is_deferred_until_outer_transaction_commits(db: PgPool) -> Result<()> {
    check_commit_boundary(db, CommitOutcome::Commit).await?;
    Ok(())
}

#[sqlx::test]
async fn rollback_preserves_cache_and_balances(db: PgPool) -> Result<()> {
    check_commit_boundary(db, CommitOutcome::Rollback).await?;
    Ok(())
}
