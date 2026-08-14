use super::AuthProvider;
use crate::{
    config::AccountConfig,
    jwt::JwtService,
    model::{LoginRequest, LoginResult},
};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use async_trait::async_trait;
use std::{collections::HashMap, sync::Arc};

pub struct Simple {
    pub(super) accounts: Arc<HashMap<String, AccountConfig>>,
}

#[async_trait]
impl AuthProvider for Simple {
    async fn login(&self, jwt: &JwtService, request: LoginRequest) -> LoginResult {
        match request.factor.as_str() {
            "userpass" => {
                let (Some(username), Some(password)) = (request.username, request.password) else {
                    return LoginResult::Failure;
                };
                let Some(account) = self.accounts.get(&username) else {
                    return LoginResult::Failure;
                };
                if !verify_password(&password, &account.password_hash) {
                    return LoginResult::Failure;
                }
                if account.totp.is_some() {
                    let Some(token) = jwt
                        .sign(&username, "mfa", (), crate::config::MFA_TTL_SECONDS)
                        .ok()
                    else {
                        return LoginResult::Failure;
                    };
                    return LoginResult::NeedMfa { token };
                }
                let Some(token) = jwt
                    .sign(&username, "session", (), crate::config::SESSION_TTL_SECONDS)
                    .ok()
                else {
                    return LoginResult::Failure;
                };
                LoginResult::Success { token: Some(token) }
            }
            "otp" => {
                let Some(token) = request.mfa_token else {
                    return LoginResult::Failure;
                };
                let Some(claims) = jwt.verify::<()>(&token, "mfa") else {
                    return LoginResult::Failure;
                };
                let Some(account) = self.accounts.get(&claims.sub) else {
                    return LoginResult::Failure;
                };
                let Some(otp) = request.otp.or(request.otp_token) else {
                    return LoginResult::Failure;
                };
                if account
                    .totp
                    .as_ref()
                    .is_some_and(|totp| totp.check_current(&otp).is_some())
                {
                    let Some(token) = jwt
                        .sign(
                            &claims.sub,
                            "session",
                            (),
                            crate::config::SESSION_TTL_SECONDS,
                        )
                        .ok()
                    else {
                        return LoginResult::Failure;
                    };
                    LoginResult::Success { token: Some(token) }
                } else {
                    LoginResult::Failure
                }
            }
            _ => LoginResult::Failure,
        }
    }
}

fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(hash) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok()
}
