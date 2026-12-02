mod commit;
mod reads;
mod status;

use crate::support::Fixture;
use anyhow::Result;
use redis::{AsyncCommands, aio::ConnectionManager};

pub(super) async fn assert_keys(
    f: &Fixture,
    redis: &mut ConnectionManager,
    version: i64,
    expected: bool,
) -> Result<()> {
    for card in [f.from, f.to] {
        let key = f.key(card, version);
        assert_eq!(redis.exists::<_, bool>(&key).await?, expected, "{key}");
    }
    Ok(())
}

pub(super) async fn warm_both(f: &Fixture, redis: &mut ConnectionManager) -> Result<()> {
    for id in [f.from, f.to] {
        assert_eq!(f.owner.details(id).await?["balance"].as_f64(), Some(100.0));
    }
    assert_keys(f, redis, 0, true).await
}
