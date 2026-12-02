use crate::support::*;
use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
use anyhow::{Context, Result};
use base64::Engine;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test]
async fn create_card_success(db: PgPool) -> Result<()> {
    let (admin, _, id) = clients(&db, None, false).await?;
    let pan = "1234567890123456";
    let card = admin.card(id, pan).await?;
    let (cipher, last4): (String, String) =
        sqlx::query_as("SELECT card_number_enc,last4 FROM cards WHERE id=$1")
            .bind(card)
            .fetch_one(&db)
            .await?;
    assert_eq!(last4, "3456");
    let payload = base64::engine::general_purpose::STANDARD.decode(cipher)?;
    let (iv, ciphertext) = payload
        .split_at_checked(12)
        .context("missing encrypted PAN nonce")?;
    let plaintext = Aes256Gcm::new_from_slice(&[1; 32])
        .map_err(|_| anyhow::anyhow!("could not construct test AES cipher"))?
        .decrypt(iv.into(), ciphertext)
        .map_err(|_| anyhow::anyhow!("encrypted PAN failed authentication"))?;
    assert_eq!(plaintext, pan.as_bytes());
    Ok(())
}

#[sqlx::test]
async fn missing_card_has_no_dto(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    let error = f
        .owner
        .expect_error(
            "GET",
            "/api/v1/cards/999999",
            Value::Null,
            404,
            "CARD_NOT_FOUND_OR_NOT_OWNED",
        )
        .await?;
    assert!(error.get("maskedNumber").is_none());
    Ok(())
}

#[sqlx::test]
async fn to_dto_masks_number_and_copies_basic_fields(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    sqlx::query("UPDATE cards SET balance=100.50 WHERE id=$1")
        .bind(f.from)
        .execute(&f.db)
        .await?;
    let card = f.owner.details(f.from).await?;
    assert_eq!(
        card,
        json!({"id":f.from,"ownerUsername":"user","expiryMonth":12,"expiryYear":2034,"status":"ACTIVE",
    "balance":serde_json::from_str::<Value>("100.50")?,"maskedNumber":"**** **** **** 1111"})
    );
    Ok(())
}

#[sqlx::test]
async fn to_dto_masks_unknown_last4_as_question_marks(db: PgPool) -> Result<()> {
    let f = Fixture::new(db).await?;
    // The Java mapper accepts null in memory. Allow that input only in this test database.
    sqlx::query("ALTER TABLE cards ALTER COLUMN last4 DROP NOT NULL")
        .execute(&f.db)
        .await?;
    sqlx::query("UPDATE cards SET last4=NULL WHERE id=$1")
        .bind(f.from)
        .execute(&f.db)
        .await?;
    assert_eq!(
        f.owner.details(f.from).await?["maskedNumber"],
        "**** **** **** ????"
    );
    Ok(())
}
