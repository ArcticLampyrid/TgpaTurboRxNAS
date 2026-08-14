use crate::error::{BoxError, BridgeError};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::Rng;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const ALGORITHM: Algorithm = Algorithm::HS256;
const ISSUER: &str = "web-bridge";

#[derive(Clone)]
pub struct JwtService {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims<T> {
    pub iss: String,
    pub sub: String,
    pub exp: u64,
    pub iat: u64,
    pub kind: String,
    pub data: T,
}

impl JwtService {
    pub fn random() -> Self {
        let mut secret = [0_u8; 32];
        rand::rng().fill_bytes(&mut secret);
        Self {
            encoding: EncodingKey::from_secret(&secret),
            decoding: DecodingKey::from_secret(&secret),
        }
    }

    pub fn sign<T: Serialize>(
        &self,
        subject: &str,
        kind: &str,
        data: T,
        ttl_seconds: u64,
    ) -> Result<String, BoxError> {
        let now = now()?;
        let claims = Claims {
            iss: ISSUER.to_owned(),
            sub: subject.to_owned(),
            exp: now.saturating_add(ttl_seconds),
            iat: now,
            kind: kind.to_owned(),
            data,
        };
        encode(&Header::new(ALGORITHM), &claims, &self.encoding)
            .map_err(|error| BridgeError::Auth(format!("cannot sign token: {error}")).into())
    }

    pub fn verify<T: DeserializeOwned>(
        &self,
        token: &str,
        expected_kind: &str,
    ) -> Option<Claims<T>> {
        let mut validation = Validation::new(ALGORITHM);
        validation.set_issuer(&[ISSUER]);
        validation.set_required_spec_claims(&["exp", "iss", "sub"]);
        let claims = decode::<Claims<T>>(token, &self.decoding, &validation)
            .ok()?
            .claims;
        (claims.kind == expected_kind).then_some(claims)
    }
}

fn now() -> Result<u64, BoxError> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| BridgeError::Auth(format!("system clock is before Unix epoch: {error}")))?
        .as_secs())
}
