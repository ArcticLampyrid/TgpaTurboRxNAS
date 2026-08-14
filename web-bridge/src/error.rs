use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;
use thiserror::Error;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("configuration error: {0}")]
    Config(String),
    #[error("authentication provider error: {0}")]
    Auth(String),
    #[error("gateway is unavailable")]
    GatewayUnavailable,
}

impl IntoResponse for BridgeError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::GatewayUnavailable => (StatusCode::BAD_GATEWAY, "gateway unavailable"),
            Self::Config(_) | Self::Auth(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "bridge service error")
            }
        };
        (
            status,
            axum::Json(json!({ "status": "fail", "message": message })),
        )
            .into_response()
    }
}
