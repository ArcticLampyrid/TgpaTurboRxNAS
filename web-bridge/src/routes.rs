use crate::{
    auth::AuthService,
    config::MAX_LOGIN_BODY,
    model::{AppRouteResponse, LoginRequest, MeResponse},
    proxy::ProxyService,
};
use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::{header, Request, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub auth: AuthService,
    pub app_route: Arc<str>,
    pub proxy: ProxyService,
}

pub async fn login(State(state): State<AppState>, request: Request<Body>) -> Response {
    let body = match to_bytes(request.into_body(), MAX_LOGIN_BODY).await {
        Ok(body) => body,
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                serde_json::json!({ "status": "fail", "message": "request body too large" }),
            )
        }
    };
    let request = match serde_json::from_slice::<LoginRequest>(&body) {
        Ok(request) => request,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                serde_json::json!({ "status": "fail", "message": "invalid JSON" }),
            )
        }
    };
    let (status, body, cookie) = AuthService::response(state.auth.login(request).await);
    let mut response = (status, body).into_response();
    if let Some(cookie) = cookie {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    response
}

pub async fn me(State(state): State<AppState>, request: Request<Body>) -> Response {
    let requires_auth = state.auth.requires_auth();
    let username = state.auth.username(cookie_header(&request));
    if requires_auth && username.is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    (
        StatusCode::OK,
        Json(MeResponse {
            requires_auth,
            username,
        }),
    )
        .into_response()
}

pub async fn app_route(State(state): State<AppState>) -> Json<AppRouteResponse> {
    Json(AppRouteResponse {
        route: state.app_route.to_string(),
    })
}

pub async fn app_proxy(State(state): State<AppState>, request: Request<Body>) -> Response {
    let admin = state.auth.authorized(cookie_header(&request));
    state.proxy.forward(request, admin).await
}

fn cookie_header(request: &Request<Body>) -> Option<&str> {
    request
        .headers()
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
}

fn json_response(status: StatusCode, value: serde_json::Value) -> Response {
    (status, Json(value)).into_response()
}
