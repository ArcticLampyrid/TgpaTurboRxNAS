mod simple;
mod truenas;
mod trust_all;

use crate::{
    config::AuthConfig,
    jwt::JwtService,
    model::{LoginRequest, LoginResult},
};
use async_trait::async_trait;
use std::sync::Arc;

pub use simple::Simple;
pub use truenas::TrueNas;
pub use trust_all::TrustAll;

#[async_trait]
pub trait AuthProvider: Send + Sync {
    async fn login(&self, jwt: &JwtService, request: LoginRequest) -> LoginResult;

    fn requires_auth(&self) -> bool {
        true
    }
}

pub fn from_config(config: AuthConfig) -> Arc<dyn AuthProvider> {
    match config {
        AuthConfig::TrustAll => Arc::new(TrustAll),
        AuthConfig::Simple(simple) => Arc::new(Simple {
            accounts: simple.accounts,
        }),
        AuthConfig::TrueNas(truenas) => Arc::new(TrueNas::new(truenas)),
    }
}
