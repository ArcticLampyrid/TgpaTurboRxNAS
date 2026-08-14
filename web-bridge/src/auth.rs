use crate::jwt::JwtService;
use crate::{
    config::BRIDGE_TOKEN_COOKIE,
    model::{LoginRequest, LoginResponse, LoginResult},
    providers::AuthProvider,
};
use axum::http::HeaderValue;
use std::sync::Arc;

#[derive(Clone)]
pub struct AuthService {
    provider: Arc<dyn AuthProvider>,
    jwt: JwtService,
}

impl AuthService {
    pub fn new(provider: Arc<dyn AuthProvider>) -> Self {
        Self {
            provider,
            jwt: JwtService::random(),
        }
    }

    pub fn requires_auth(&self) -> bool {
        self.provider.requires_auth()
    }

    pub fn username(&self, cookie: Option<&str>) -> Option<String> {
        if !self.requires_auth() {
            return None;
        }
        let token = cookie_value(cookie, BRIDGE_TOKEN_COOKIE)?;
        self.jwt
            .verify::<()>(token, "session")
            .map(|claims| claims.sub)
    }

    pub fn authorized(&self, cookie: Option<&str>) -> bool {
        !self.requires_auth() || self.username(cookie).is_some()
    }

    pub async fn login(&self, request: LoginRequest) -> LoginResult {
        self.provider.login(&self.jwt, request).await
    }

    pub fn response(
        result: LoginResult,
    ) -> (
        axum::http::StatusCode,
        axum::Json<LoginResponse>,
        Option<HeaderValue>,
    ) {
        match result {
            LoginResult::Success { token } => {
                let cookie = token.and_then(|token| {
                    HeaderValue::from_str(&format!(
                        "{BRIDGE_TOKEN_COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax"
                    ))
                    .ok()
                });
                (
                    axum::http::StatusCode::OK,
                    axum::Json(LoginResponse {
                        status: "success",
                        mfa_token: None,
                        available_factors: None,
                        message: None,
                    }),
                    cookie,
                )
            }
            LoginResult::NeedMfa { token } => (
                axum::http::StatusCode::OK,
                axum::Json(LoginResponse {
                    status: "need_mfa",
                    mfa_token: Some(token),
                    available_factors: Some(vec!["otp"]),
                    message: None,
                }),
                None,
            ),
            LoginResult::Failure => (
                axum::http::StatusCode::UNAUTHORIZED,
                axum::Json(LoginResponse {
                    status: "fail",
                    mfa_token: None,
                    available_factors: None,
                    message: Some("invalid credentials"),
                }),
                None,
            ),
        }
    }
}

fn cookie_value<'a>(header_value: Option<&'a str>, name: &str) -> Option<&'a str> {
    header_value?.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        (key == name).then_some(value)
    })
}
