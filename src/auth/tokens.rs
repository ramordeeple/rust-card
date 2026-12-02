use super::User;
use crate::app::error::{ApiError, Result};
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Deserialize, Serialize)]
struct Claims<S, R> {
    sub: S,
    role: R,
    iat: i64,
    exp: i64,
}

#[derive(Clone)]
pub struct Tokens {
    signing: EncodingKey,
    verifying: DecodingKey,
    algorithm: Algorithm,
    ttl: chrono::Duration,
}

impl Tokens {
    pub fn new(key: &[u8], ttl: Duration) -> anyhow::Result<Self> {
        // JJWT selects its HMAC algorithm by key length.
        let algorithm = match key.len() {
            0..32 => anyhow::bail!("JWT key requires at least 32 bytes"),
            32..48 => Algorithm::HS256,
            48..64 => Algorithm::HS384,
            _ => Algorithm::HS512,
        };
        let ttl = chrono::Duration::from_std(ttl)?;
        anyhow::ensure!(
            ttl.num_seconds() >= 1 && Utc::now().checked_add_signed(ttl).is_some(),
            "Invalid JWT lifetime"
        );
        Ok(Self {
            signing: EncodingKey::from_secret(key),
            verifying: DecodingKey::from_secret(key),
            algorithm,
            ttl,
        })
    }

    pub(super) fn issue(&self, user: &User) -> Result<String> {
        let now = Utc::now();
        let claims = Claims {
            sub: user.username.as_str(),
            role: [user.role.as_str()],
            iat: now.timestamp(),
            exp: now
                .checked_add_signed(self.ttl)
                .ok_or_else(ApiError::internal)?
                .timestamp(),
        };
        encode(&Header::new(self.algorithm), &claims, &self.signing).map_err(|error| {
            tracing::error!(kind = ?error.kind(), "could not encode JWT");
            ApiError::internal()
        })
    }

    pub(super) fn subject(&self, token: &str) -> Result<String> {
        let mut policy = Validation::new(self.algorithm);
        policy.leeway = 0;
        decode::<Claims<String, Vec<String>>>(token, &self.verifying, &policy)
            .map(|data| data.claims.sub)
            .map_err(|_| ApiError::unauthorized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_algorithm_matches_jjwt_and_rejects_wrong_keys_and_expired_tokens() -> anyhow::Result<()>
    {
        for (size, alg) in [
            (32, Algorithm::HS256),
            (48, Algorithm::HS384),
            (64, Algorithm::HS512),
        ] {
            let tokens = Tokens::new(&vec![4; size], Duration::from_secs(60))?;
            let user = User {
                id: 1,
                username: "alice".into(),
                role: "USER".into(),
            };
            let token = tokens.issue(&user)?;
            assert_eq!(jsonwebtoken::decode_header(&token)?.alg, alg);
            assert_eq!(tokens.subject(&token)?, "alice");
            let other = Tokens::new(&vec![5; size], Duration::from_secs(60))?;
            assert!(other.subject(&token).is_err());
            let expired = Claims {
                sub: "alice",
                role: ["USER"],
                iat: 1,
                exp: 2,
            };
            let token = encode(&Header::new(alg), &expired, &tokens.signing)?;
            assert!(tokens.subject(&token).is_err());
        }
        Ok(())
    }
}
