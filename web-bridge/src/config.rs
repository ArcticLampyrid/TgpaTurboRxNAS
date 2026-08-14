use crate::error::{BoxError, BridgeError};
use serde::Deserialize;
use serde_yaml::Value;
use std::{collections::HashMap, path::Path, sync::Arc};

pub const BRIDGE_TOKEN_COOKIE: &str = "bridge_token";
pub const MAX_LOGIN_BODY: usize = 1024 * 1024;
pub const SESSION_TTL_SECONDS: u64 = 12 * 60 * 60;
pub const MFA_TTL_SECONDS: u64 = 5 * 60;

#[derive(Clone, Debug)]
pub enum AuthConfig {
    TrustAll,
    Simple(SimpleConfig),
    TrueNas(TrueNasConfig),
}

#[derive(Clone, Debug)]
pub struct SimpleConfig {
    pub accounts: Arc<HashMap<String, AccountConfig>>,
}

#[derive(Clone, Debug)]
pub struct AccountConfig {
    pub password_hash: Arc<str>,
    pub totp: Option<totp_rs::Totp>,
}

#[derive(Clone, Debug)]
pub struct TrueNasConfig {
    pub endpoint: Arc<str>,
    pub requires_roles: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    auth: Option<AuthFileConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthFileConfig {
    #[serde(rename = "none")]
    none: Option<Value>,
    simple: Option<SimpleFileConfig>,
    truenas: Option<TrueNasFileConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SimpleFileConfig {
    accounts: Vec<AccountFileConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountFileConfig {
    username: String,
    password_hash: String,
    totp_secret: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrueNasFileConfig {
    endpoint: String,
    #[serde(default)]
    requires_roles: Vec<String>,
}

pub async fn load(path: Option<&Path>) -> Result<AuthConfig, BoxError> {
    let Some(path) = path else {
        return Ok(AuthConfig::TrustAll);
    };
    let contents = match tokio::fs::read_to_string(path).await {
        Ok(contents) => contents,
        Err(error) => {
            return Err(
                BridgeError::Config(format!("cannot read {}: {error}", path.display())).into(),
            )
        }
    };
    parse(&contents)
}

pub fn parse(contents: &str) -> Result<AuthConfig, BoxError> {
    let config: ConfigFile = serde_yaml::from_str(contents)?;
    if config.auth.is_none() {
        return Ok(AuthConfig::TrustAll);
    }
    let auth = config.auth.unwrap();
    let selected = usize::from(auth.none.is_some())
        + usize::from(auth.simple.is_some())
        + usize::from(auth.truenas.is_some());
    if selected > 1 {
        return Err(BridgeError::Config("auth must select exactly one mode".into()).into());
    }
    if auth.none.is_some() {
        return Ok(AuthConfig::TrustAll);
    }
    if let Some(simple) = auth.simple {
        let mut accounts = HashMap::new();
        for account in simple.accounts {
            if account.username.is_empty() || account.password_hash.is_empty() {
                return Err(BridgeError::Config(
                    "simple accounts require username and password_hash".into(),
                )
                .into());
            }
            let totp = account
                .totp_secret
                .filter(|secret| !secret.trim().is_empty())
                .map(|secret| {
                    let secret = totp_rs::Secret::try_from_base32(secret).map_err(|error| {
                        BridgeError::Config(format!("invalid TOTP secret: {error}"))
                    })?;
                    totp_rs::Builder::new()
                        .with_secret(secret)
                        .with_algorithm(totp_rs::Algorithm::SHA1)
                        .with_digits(6)
                        .with_skew(1)
                        .with_step_duration(30)
                        .build()
                        .map_err(|error| {
                            BridgeError::Config(format!("invalid TOTP secret: {error}"))
                        })
                })
                .transpose()?;
            if accounts
                .insert(
                    account.username,
                    AccountConfig {
                        password_hash: Arc::from(account.password_hash),
                        totp,
                    },
                )
                .is_some()
            {
                return Err(BridgeError::Config(
                    "simple accounts contain a duplicate username".into(),
                )
                .into());
            }
        }
        if accounts.is_empty() {
            return Err(
                BridgeError::Config("simple auth requires at least one account".into()).into(),
            );
        }
        return Ok(AuthConfig::Simple(SimpleConfig {
            accounts: Arc::new(accounts),
        }));
    }
    if let Some(truenas) = auth.truenas {
        if !(truenas.endpoint.starts_with("ws://") || truenas.endpoint.starts_with("wss://")) {
            return Err(
                BridgeError::Config("truenas endpoint must use ws:// or wss://".into()).into(),
            );
        }
        if truenas.requires_roles.iter().any(|role| role.is_empty()) {
            return Err(BridgeError::Config(
                "truenas requires_roles entries must not be empty".into(),
            )
            .into());
        }
        return Ok(AuthConfig::TrueNas(TrueNasConfig {
            endpoint: Arc::from(truenas.endpoint),
            requires_roles: truenas.requires_roles,
        }));
    }
    return Err(BridgeError::Config("auth must select exactly one mode".into()).into());
}
