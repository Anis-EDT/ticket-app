//! JWT issue / verify (spec: payload `sub`, `role`, `exp`; 8 h; secret in `JWT_SECRET`).
//!
//! HS256 = HMAC-SHA256 with one shared secret: the same key signs and verifies, which is
//! all we need since only this server reads its tokens.
//!
//! The token only says *who* the caller is. Permissions are always decided from the user
//! reloaded from the database (see `auth.rs`), so a deactivation or a role change applies
//! immediately even though the old token is still cryptographically valid. The `role`
//! claim is informative (handy for debugging), never trusted.

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{errors::ErrorKind, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::AppError, models::Role};

pub const TOKEN_LIFETIME_HOURS: i64 = 8;
/// HS256 is only as strong as its secret: refuse short ones at startup.
pub const MIN_SECRET_LEN: usize = 32;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    /// User id.
    pub sub: Uuid,
    pub role: Role,
    /// Issued at / expires at, in seconds since 1970 (the JWT standard).
    pub iat: i64,
    pub exp: i64,
}

/// Signing + verifying keys, built once at startup.
///
/// Rust note: the keys sit in an `Arc` so `AppState` (cloned for every request) only
/// copies a pointer, not the key bytes.
#[derive(Clone)]
pub struct JwtKeys {
    inner: Arc<Keys>,
}

struct Keys {
    encoding: EncodingKey,
    decoding: DecodingKey,
    validation: Validation,
}

/// Why a token was refused. Both become a 401; the message differs so the front can say
/// "session expirée" rather than a generic error.
#[derive(Debug, PartialEq, Eq)]
pub enum TokenError {
    Expired,
    Invalid,
}

impl JwtKeys {
    pub fn new(secret: &str) -> Result<Self, String> {
        if secret.len() < MIN_SECRET_LEN {
            return Err(format!(
                "JWT_SECRET must be at least {MIN_SECRET_LEN} characters \
                 (e.g. `openssl rand -base64 48`)"
            ));
        }
        let bytes = secret.as_bytes();
        let mut validation = Validation::new(Algorithm::HS256);
        // Default leeway is 60 s of tolerated clock skew; we only have one server.
        validation.leeway = 0;
        Ok(Self {
            inner: Arc::new(Keys {
                encoding: EncodingKey::from_secret(bytes).map_err(|e| e.to_string())?,
                decoding: DecodingKey::from_secret(bytes).map_err(|e| e.to_string())?,
                validation,
            }),
        })
    }

    /// Reads `JWT_SECRET`; a missing or short secret stops the server at startup.
    pub fn from_env() -> Result<Self, String> {
        let secret = std::env::var("JWT_SECRET")
            .map_err(|_| "JWT_SECRET is not set (see .env.example)".to_string())?;
        Self::new(&secret)
    }

    /// Returns the token and its expiry date.
    pub fn issue(&self, user_id: Uuid, role: Role) -> Result<(String, DateTime<Utc>), AppError> {
        self.issue_at(user_id, role, Utc::now())
    }

    /// Same, with an explicit "now": lets tests create already-expired tokens.
    pub fn issue_at(
        &self,
        user_id: Uuid,
        role: Role,
        now: DateTime<Utc>,
    ) -> Result<(String, DateTime<Utc>), AppError> {
        let expires_at = now + Duration::hours(TOKEN_LIFETIME_HOURS);
        let claims = Claims {
            sub: user_id,
            role,
            iat: now.timestamp(),
            exp: expires_at.timestamp(),
        };
        // `Header::default()` = HS256.
        let token = jsonwebtoken::encode(&Header::default(), &claims, &self.inner.encoding)
            .map_err(|e| AppError::Internal(format!("JWT encoding failed: {e}")))?;
        Ok((token, expires_at))
    }

    /// Checks signature, algorithm and expiry, then returns the claims.
    pub fn verify(&self, token: &str) -> Result<Claims, TokenError> {
        jsonwebtoken::decode::<Claims>(token, &self.inner.decoding, &self.inner.validation)
            .map(|data| data.claims)
            .map_err(|e| match e.kind() {
                ErrorKind::ExpiredSignature => TokenError::Expired,
                _ => TokenError::Invalid,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn short_secret_is_refused() {
        assert!(JwtKeys::new("trop-court").is_err());
        assert!(JwtKeys::new(SECRET).is_ok());
    }

    #[test]
    fn roundtrip_and_eight_hour_lifetime() {
        let keys = JwtKeys::new(SECRET).unwrap();
        let id = Uuid::new_v4();
        let (token, expires_at) = keys.issue(id, Role::Agent).unwrap();
        let claims = keys.verify(&token).unwrap();
        assert_eq!(claims.sub, id);
        assert_eq!(claims.role, Role::Agent);
        assert_eq!(claims.exp - claims.iat, 8 * 3600);
        assert_eq!(claims.exp, expires_at.timestamp());
    }

    #[test]
    fn expired_tampered_or_foreign_tokens_are_refused() {
        let keys = JwtKeys::new(SECRET).unwrap();
        let id = Uuid::new_v4();

        let nine_hours_ago = Utc::now() - Duration::hours(9);
        let (old, _) = keys.issue_at(id, Role::Admin, nine_hours_ago).unwrap();
        assert_eq!(keys.verify(&old).unwrap_err(), TokenError::Expired);

        let other = JwtKeys::new("another-secret-another-secret-xx").unwrap();
        let (foreign, _) = other.issue(id, Role::Admin).unwrap();
        assert_eq!(keys.verify(&foreign).unwrap_err(), TokenError::Invalid);

        let (good, _) = keys.issue(id, Role::Agent).unwrap();
        let mut tampered = good.clone();
        tampered.pop(); // break the signature
        assert_eq!(keys.verify(&tampered).unwrap_err(), TokenError::Invalid);
        assert_eq!(keys.verify("pas.un.jwt").unwrap_err(), TokenError::Invalid);
    }
}
