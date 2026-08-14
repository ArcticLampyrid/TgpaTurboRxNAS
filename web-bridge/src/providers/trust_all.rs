use super::AuthProvider;
use crate::{
    jwt::JwtService,
    model::{LoginRequest, LoginResult},
};
use async_trait::async_trait;

pub struct TrustAll;

#[async_trait]
impl AuthProvider for TrustAll {
    async fn login(&self, _jwt: &JwtService, _request: LoginRequest) -> LoginResult {
        LoginResult::Success { token: None }
    }

    fn requires_auth(&self) -> bool {
        false
    }
}
