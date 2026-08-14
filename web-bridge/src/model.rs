use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub factor: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub otp: Option<String>,
    pub otp_token: Option<String>,
    pub mfa_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfa_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available_factors: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct AppRouteResponse {
    pub route: String,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub requires_auth: bool,
    pub username: Option<String>,
}

pub enum LoginResult {
    Success { token: Option<String> },
    NeedMfa { token: String },
    Failure,
}
