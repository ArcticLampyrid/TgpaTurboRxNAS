use super::AuthProvider;
use crate::{
    config::TrueNasConfig,
    error::{BoxError, BridgeError},
    jwt::JwtService,
    model::{LoginRequest, LoginResult},
};
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use moka::future::Cache;
use rand::Rng;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

type TrueNasSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct PendingTrueNas {
    socket: Mutex<Option<TrueNasSocket>>,
}

pub struct TrueNas {
    pub(super) config: TrueNasConfig,
    pending: Cache<String, Arc<PendingTrueNas>>,
}

impl TrueNas {
    pub(super) fn new(config: TrueNasConfig) -> Self {
        Self {
            config,
            pending: Cache::builder()
                .max_capacity(1024)
                .time_to_live(Duration::from_secs(crate::config::MFA_TTL_SECONDS))
                .build(),
        }
    }
}

#[async_trait]
impl AuthProvider for TrueNas {
    async fn login(&self, jwt: &JwtService, request: LoginRequest) -> LoginResult {
        match request.factor.as_str() {
            "userpass" => self.userpass(jwt, request).await,
            "otp" => self.otp(jwt, request).await,
            _ => LoginResult::Failure,
        }
    }
}

impl TrueNas {
    async fn userpass(&self, jwt: &JwtService, request: LoginRequest) -> LoginResult {
        let (Some(username), Some(password)) = (request.username, request.password) else {
            return LoginResult::Failure;
        };
        let connection = timeout(
            Duration::from_secs(10),
            connect_async(self.config.endpoint.as_ref()),
        )
        .await;
        let (mut socket, _) = match connection {
            Ok(Ok(connection)) => connection,
            _ => return LoginResult::Failure,
        };
        let result = match rpc(
            &mut socket,
            "auth.login_ex",
            json!({
                "mechanism": "PASSWORD_PLAIN",
                "username": username,
                "password": password,
                "login_options": { "user_info": true },
            }),
        )
        .await
        {
            Ok(result) => result,
            Err(_) => return LoginResult::Failure,
        };
        match response_type(&result).as_deref() {
            Some("SUCCESS") => {
                if !has_required_roles(&result, &self.config.requires_roles) {
                    return LoginResult::Failure;
                }
                let Some(token) = jwt
                    .sign(&username, "session", (), crate::config::SESSION_TTL_SECONDS)
                    .ok()
                else {
                    return LoginResult::Failure;
                };
                LoginResult::Success { token: Some(token) }
            }
            Some("OTP_REQUIRED") => {
                let token = jwt
                    .sign(&username, "truenas-mfa", (), crate::config::MFA_TTL_SECONDS)
                    .ok();
                if let Some(token) = token {
                    self.pending
                        .insert(
                            token.clone(),
                            Arc::new(PendingTrueNas {
                                socket: tokio::sync::Mutex::new(Some(socket)),
                            }),
                        )
                        .await;
                    LoginResult::NeedMfa { token }
                } else {
                    LoginResult::Failure
                }
            }
            _ => LoginResult::Failure,
        }
    }

    async fn otp(&self, jwt: &JwtService, request: LoginRequest) -> LoginResult {
        let Some(token) = request.mfa_token else {
            return LoginResult::Failure;
        };
        let Some(claims) = jwt.verify::<()>(&token, "truenas-mfa") else {
            return LoginResult::Failure;
        };
        let Some(pending) = self.pending.get(&token).await else {
            return LoginResult::Failure;
        };
        let Some(mut socket) = pending.socket.lock().await.take() else {
            return LoginResult::Failure;
        };
        self.pending.invalidate(&token).await;
        let Some(otp) = request.otp.or(request.otp_token) else {
            return LoginResult::Failure;
        };
        let result = match rpc(
            &mut socket,
            "auth.login_ex_continue",
            json!({
                "mechanism": "OTP_TOKEN", "otp_token": otp,
                "login_options": { "user_info": true },
            }),
        )
        .await
        {
            Ok(result) => result,
            Err(_) => return LoginResult::Failure,
        };
        if response_type(&result).as_deref() == Some("SUCCESS") {
            if !has_required_roles(&result, &self.config.requires_roles) {
                return LoginResult::Failure;
            }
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
}

async fn rpc(socket: &mut TrueNasSocket, method: &str, params: Value) -> Result<Value, BoxError> {
    socket
        .send(Message::Text(
            json!({ "jsonrpc": "2.0", "id": request_id(), "method": method, "params": [params] })
                .to_string()
                .into(),
        ))
        .await?;
    loop {
        let message = match timeout(Duration::from_secs(10), socket.next()).await {
            Ok(Some(Ok(message))) => message,
            Ok(Some(Err(error))) => return Err(error.into()),
            Ok(None) => return Err(BridgeError::Auth("TrueNAS closed the WebSocket".into()).into()),
            Err(error) => return Err(error.into()),
        };
        let text = match message {
            Message::Text(text) => text.to_string(),
            Message::Binary(bytes) => String::from_utf8(bytes.to_vec())?,
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
            Message::Close(_) => {
                return Err(BridgeError::Auth("TrueNAS closed the WebSocket".into()).into())
            }
        };
        let response: Value = serde_json::from_str(&text)?;
        if response.get("error").is_some() {
            return Err(BridgeError::Auth("TrueNAS RPC failed".into()).into());
        }
        if response.get("result").is_some() {
            return Ok(response["result"].clone());
        }
    }
}

fn response_type(value: &Value) -> Option<String> {
    value
        .get("response_type")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            value
                .as_bool()
                .and_then(|ok| ok.then(|| "SUCCESS".to_owned()))
        })
}

fn has_required_roles(value: &Value, required_roles: &[String]) -> bool {
    if required_roles.is_empty() {
        return true;
    }
    value
        .get("user_info")
        .and_then(|user_info| user_info.get("privilege"))
        .and_then(|privilege| privilege.get("roles"))
        .and_then(|roles| roles.get("$set"))
        .and_then(Value::as_array)
        .is_some_and(|roles| {
            required_roles.iter().all(|required_role| {
                roles
                    .iter()
                    .any(|role| role.as_str() == Some(required_role.as_str()))
            })
        })
}

fn request_id() -> String {
    let mut bytes = [0_u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
