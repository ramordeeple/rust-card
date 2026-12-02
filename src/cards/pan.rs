use crate::app::error::{ApiError, Result};
use aes_gcm::{
    Aes128Gcm, Aes256Gcm, AesGcm, KeyInit,
    aead::{Aead, AeadCore, OsRng, consts::U12},
    aes::Aes192,
};
use axum::body::Bytes;
use base64::{Engine, engine::general_purpose::STANDARD};

/// Java-compatible encoding: base64(nonce || ciphertext || authentication tag).
#[derive(Clone)]
pub struct PanKey(Bytes);

impl PanKey {
    pub fn new(key: Vec<u8>) -> anyhow::Result<Self> {
        anyhow::ensure!(matches!(key.len(), 16 | 24 | 32), "Invalid AES key length");
        Ok(Self(key.into()))
    }

    pub(super) fn encrypt(&self, number: &str) -> Result<String> {
        match self.0.len() {
            16 => seal::<Aes128Gcm>(&self.0, number.as_bytes()),
            24 => seal::<AesGcm<Aes192, U12>>(&self.0, number.as_bytes()),
            _ => seal::<Aes256Gcm>(&self.0, number.as_bytes()),
        }
    }
}

fn seal<C: KeyInit + Aead + AeadCore<NonceSize = U12>>(key: &[u8], pan: &[u8]) -> Result<String> {
    let cipher = C::new_from_slice(key).map_err(|_| ApiError::internal())?;
    let nonce = C::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, pan)
        .map_err(|_| ApiError::internal())?;

    let mut payload = nonce.to_vec();

    payload.extend(ciphertext);

    Ok(STANDARD.encode(payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    #[test]
    fn pan_round_trips_in_java_wire_format_with_fresh_nonce() -> anyhow::Result<()> {
        let key = PanKey::new(vec![42; 32])?;
        let pan = "4111111111114242";
        let a = key.encrypt(pan)?;

        assert_ne!(a, key.encrypt(pan)?);

        let bytes = STANDARD.decode(a)?;

        let (iv, encrypted) = bytes
            .split_at_checked(12)
            .context("missing encrypted PAN nonce")?;
        assert_eq!(
            Aes256Gcm::new_from_slice(&key.0)
                .map_err(|_| anyhow::anyhow!("could not construct test AES cipher"))?
                .decrypt(iv.into(), encrypted)
                .map_err(|_| anyhow::anyhow!("encrypted PAN failed authentication"))?,
            pan.as_bytes()
        );

        Ok(())
    }
}
