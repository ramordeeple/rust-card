use crate::support::*;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test]
async fn find_my_cards_with_filter_and_pagination(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    // Each decoy fails exactly one predicate.
    for (last4, month, year, status) in [
        ("1111", 1, 2035, "ACTIVE"),
        ("1111", 2, 2034, "BLOCKED"),
        ("1111", 3, 2034, "ACTIVE"),
    ] {
        sqlx::query("INSERT INTO cards(owner_id,card_number_enc,last4,expiry_month,expiry_year,status) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(f.owner_id).bind(format!("decoy-{month}")).bind(last4).bind(month).bind(year).bind(status).execute(&f.db).await?;
    }
    let page = f
        .owner
        .ok(
            "GET",
            "/api/v1/cards?last4=1111&status=ACTIVE&expiryYear=2034&page=1&size=1&sort=id,desc",
            Value::Null,
        )
        .await?;
    assert_eq!(page["totalElements"], 2);
    assert_eq!(page["totalPages"], 2);
    assert_eq!(
        page["content"]
            .as_array()
            .context("missing card page content")?
            .len(),
        1
    );
    assert_eq!(page["content"][0]["id"], f.from);
    assert_eq!(page["content"][0]["maskedNumber"], "**** **** **** 1111");
    Ok(())
}

#[sqlx::test]
async fn get_balance_success(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    assert_eq!(
        f.owner
            .ok(
                "GET",
                &format!("/api/v1/cards/{}/balance", f.from),
                Value::Null
            )
            .await?,
        json!({"id":f.from,"balance":serde_json::from_str::<Value>("100.00")?})
    );
    Ok(())
}

#[sqlx::test]
async fn should_return_paged_cards(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let page = f
        .owner
        .ok(
            "GET",
            "/api/v1/cards?size=1&sort=id,desc&sort=expiryYear,asc",
            Value::Null,
        )
        .await?;
    assert_eq!(page["totalElements"], 2);
    assert_eq!(
        page["content"]
            .as_array()
            .context("missing card page content")?
            .len(),
        1
    );
    assert_eq!(page["content"][0]["id"], f.to);
    assert_eq!(page["number"], 0);
    assert_eq!(page["pageable"]["pageSize"], 1);
    Ok(())
}
