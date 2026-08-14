mod assets;
mod auth;
mod config;
mod error;
mod jwt;
mod model;
mod providers;
mod proxy;
mod routes;

use crate::{
    auth::AuthService,
    config::load,
    error::BoxError,
    providers::from_config,
    proxy::ProxyService,
    routes::{app_proxy, app_route, login, me, AppState},
};
use axum::{response::Redirect, routing::any, routing::get, routing::post, Router};
use clap::Parser;
use std::{net::SocketAddr, path::PathBuf, sync::Arc};

#[derive(Debug, Parser)]
#[command(name = "web-bridge", about = "Authenticated web bridge")]
struct Cli {
    /// TCP bind address, for example [::]:18080
    #[arg(long, value_name = "ADDR")]
    bind: SocketAddr,

    /// Unix socket exposed by app gateway
    #[arg(long, value_name = "PATH")]
    app_unix_socket: PathBuf,

    /// Application route served by app gateway
    #[arg(long, value_name = "PATH", value_parser = parse_app_route)]
    app_route: String,

    /// Optional authentication configuration YAML file; TrustAll is used when omitted
    #[arg(long, value_name = "PATH")]
    config_file: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    let cli = Cli::parse();
    let auth_config = load(cli.config_file.as_deref()).await?;
    let auth = AuthService::new(from_config(auth_config));
    let listener = tokio::net::TcpListener::bind(cli.bind).await?;
    println!("WebUI listening on http://{}/", cli.bind);
    let state = AppState {
        auth,
        app_route: Arc::from(cli.app_route),
        proxy: ProxyService::new(cli.app_unix_socket),
    };
    let app_path = state.app_route.to_string();
    let app_path_with_slash = format!("{app_path}/");
    let app = Router::new()
        .route("/bridge-api/login", post(login))
        .route("/bridge-api/me", get(me))
        .route("/bridge-api/app-route", get(app_route))
        .route(
            &app_path,
            any(async move || Redirect::permanent(&app_path_with_slash)),
        )
        .route(&format!("{app_path}/"), any(app_proxy))
        .route(&format!("{app_path}/{{*path}}"), any(app_proxy))
        .fallback_service(assets::serve())
        .with_state(state);
    axum::serve(listener, app).await?;
    Ok(())
}

fn parse_app_route(value: &str) -> Result<String, String> {
    if value.is_empty()
        || !value.starts_with('/')
        || value.starts_with("//")
        || value.ends_with('/')
        || value.contains(['?', '#', '\n', '\r'])
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.'))
    {
        return Err(
            "must be an absolute ASCII path without query, fragment, or trailing slash".into(),
        );
    }
    Ok(value.to_owned())
}
