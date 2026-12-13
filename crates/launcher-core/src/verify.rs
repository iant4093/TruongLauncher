//! Signature and checksum checks. A download is installed only after it passes one of these.
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use sha2::{Digest, Sha256};

/// A Tauri updater public key: base64 of a minisign public key file.
pub struct MinisignKey(minisign_verify::PublicKey);

/// A Tauri updater signature from `latest.json`: base64 of a minisign signature file.
pub struct MinisignSignature(minisign_verify::Signature);

fn base64_text(value: &str) -> Result<String, String> {
    let bytes = STANDARD
        .decode(value.trim())
        .map_err(|e| format!("not base64: {e}"))?;
    String::from_utf8(bytes).map_err(|_| "not text".to_string())
}

impl MinisignKey {
    pub fn from_tauri_base64(value: &str) -> Result<Self, String> {
        let text = base64_text(value)?;
        minisign_verify::PublicKey::decode(&text)
            .map(Self)
            .map_err(|e| format!("bad public key: {e}"))
    }

    /// Starts a check that is fed the file as it downloads, so a large installer is never held
    /// in memory. Only pre-hashed signatures (what Tauri writes) are accepted.
    pub fn stream<'a>(
        &'a self,
        signature: &'a MinisignSignature,
    ) -> Result<minisign_verify::StreamVerifier<'a>, crate::Error> {
        self.0
            .verify_stream(&signature.0)
            .map_err(|_| crate::Error::BadSignature)
    }

    pub fn verify(&self, data: &[u8], signature: &MinisignSignature) -> bool {
        self.0.verify(data, &signature.0, false).is_ok()
    }
}

impl MinisignSignature {
    pub fn from_tauri_base64(value: &str) -> Result<Self, String> {
        let text = base64_text(value)?;
        minisign_verify::Signature::decode(&text)
            .map(Self)
            .map_err(|e| format!("bad signature: {e}"))
    }
}

/// A raw Ed25519 public key, as used by TruongCleaner's signed `SHA256SUMS`.
pub struct Ed25519Key(ed25519_compact::PublicKey);

impl Ed25519Key {
    pub fn from_base64(value: &str) -> Result<Self, String> {
        let bytes = STANDARD
            .decode(value.trim())
            .map_err(|e| format!("not base64: {e}"))?;
        ed25519_compact::PublicKey::from_slice(&bytes)
            .map(Self)
            .map_err(|e| format!("bad public key: {e}"))
    }

    /// `signature_b64` is the base64 of a 64-byte signature over `data`.
    pub fn verify(&self, data: &[u8], signature_b64: &str) -> bool {
        let Ok(bytes) = STANDARD.decode(signature_b64.trim()) else {
            return false;
        };
        let Ok(signature) = ed25519_compact::Signature::from_slice(&bytes) else {
            return false;
        };
        self.0.verify(data, &signature).is_ok()
    }
}

/// True when `data` carries a valid signature from any of `keys`.
pub fn verify_sums(data: &[u8], signature_b64: &str, keys: &[&str]) -> bool {
    keys.iter()
        .filter_map(|k| Ed25519Key::from_base64(k).ok())
        .any(|key| key.verify(data, signature_b64))
}

/// A SHA-256 fed as the file downloads.
#[derive(Default)]
pub struct Sha256Stream(Sha256);

impl Sha256Stream {
    pub fn update(&mut self, chunk: &[u8]) {
        self.0.update(chunk);
    }

    pub fn finish_hex(self) -> String {
        hex::encode(self.0.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ed25519_round_trip() {
        let pair = ed25519_compact::KeyPair::from_seed(ed25519_compact::Seed::new([7; 32]));
        let data = b"abc  file.zip\n";
        let sig = STANDARD.encode(pair.sk.sign(data, None).as_ref());
        let pk = STANDARD.encode(pair.pk.as_ref());
        assert!(verify_sums(data, &sig, &[&pk]));
        assert!(!verify_sums(b"other", &sig, &[&pk]));
        assert!(!verify_sums(data, "not-base64!", &[&pk]));
        assert!(!verify_sums(data, &sig, &[]));
    }

    #[test]
    fn sha256_matches_known_value() {
        let mut s = Sha256Stream::default();
        s.update(b"ab");
        s.update(b"c");
        assert_eq!(
            s.finish_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
