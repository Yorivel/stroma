//! The sign-in's one-time secrets (RFC 7636): a random verifier that only Stroma knows, its SHA-256 challenge sent
//! with the sign-in, and a random state that ties the browser's answer to this sign-in.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// A PKCE verifier and its S256 challenge.
pub struct Pkce {
    /// Sent only with the code exchange.
    pub verifier: String,
    /// Sent with the sign-in.
    pub challenge: String,
}

impl Pkce {
    /// A new random verifier (32 random bytes: 43 characters) and its challenge.
    ///
    /// # Errors
    ///
    /// When Windows has no random numbers to give (practically never).
    pub fn new() -> Result<Self> {
        let verifier = random_token()?;
        Ok(Self { challenge: challenge_for(&verifier), verifier })
    }
}

/// The S256 challenge of a verifier: base64url (no padding) of its SHA-256.
pub fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// 32 random bytes as base64url: a verifier, or the sign-in's state.
///
/// # Errors
///
/// When Windows has no random numbers to give.
pub fn random_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| Error::nexus("signing in", format!("no random numbers: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_matches_the_rfc_example() {
        // RFC 7636, appendix B.
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn verifiers_are_long_enough_and_differ() {
        let (a, b) = (Pkce::new().expect("random"), Pkce::new().expect("random"));
        assert_eq!(a.verifier.len(), 43);
        assert_ne!(a.verifier, b.verifier);
        assert!(a.verifier.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }
}
