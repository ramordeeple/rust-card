use super::Card;
use redis::{AsyncCommands, aio::ConnectionManager};

const TTL_SECONDS: u64 = 300;

fn key(owner: i64, id: i64, version: i64) -> String {
    format!("rust-card:cards:{owner}:{id}:{version}")
}

pub(super) async fn get(
    cache: &mut ConnectionManager,
    owner: i64,
    id: i64,
    version: i64,
) -> Option<Card> {
    match cache
        .get::<_, Option<String>>(key(owner, id, version))
        .await
    {
        Ok(Some(value)) => match serde_json::from_str(&value) {
            Ok(card) => Some(card),
            Err(error) => {
                tracing::debug!(kind = ?error.classify(), "cached card could not be decoded");
                None
            }
        },
        Ok(None) => None,
        Err(error) => {
            tracing::debug!(kind = ?error.kind(), "card cache read failed");
            None
        }
    }
}

pub(super) async fn store(
    cache: &mut ConnectionManager,
    owner: i64,
    id: i64,
    version: i64,
    card: &Card,
) {
    let value = match serde_json::to_string(card) {
        Ok(value) => value,
        Err(error) => {
            tracing::debug!(kind = ?error.classify(), "card could not be encoded for cache");
            return;
        }
    };
    if let Err(error) = cache
        .set_ex::<_, _, ()>(key(owner, id, version), value, TTL_SECONDS)
        .await
    {
        tracing::debug!(kind = ?error.kind(), "card cache write failed");
    }
}

/// Call after the database commits. The card version also makes old entries unreachable.
pub(crate) async fn evict(cache: Option<&mut ConnectionManager>, owner: i64, cards: &[(i64, i64)]) {
    let Some(cache) = cache else { return };
    let keys: Vec<_> = cards
        .iter()
        .map(|&(id, version)| key(owner, id, version))
        .collect();
    if let Err(error) = cache.del::<_, usize>(keys).await {
        tracing::debug!(kind = ?error.kind(), "card cache eviction failed");
    }
}
