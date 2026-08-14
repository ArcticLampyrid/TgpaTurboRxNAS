use crate::error::BridgeError;
use axum::{
    body::Body,
    response::{IntoResponse, Response},
};
use hyper::{header, Request, StatusCode};
use hyper_util::client::legacy::Client;
use hyperlocal::{UnixClientExt, Uri};
use std::path::PathBuf;

#[derive(Clone)]
pub struct ProxyService {
    socket: PathBuf,
    client: Client<hyperlocal::UnixConnector, Body>,
}

impl ProxyService {
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            client: Client::unix(),
        }
    }

    pub async fn forward(&self, request: Request<Body>, admin: bool) -> Response {
        let Some(path) = request.uri().path_and_query().map(ToString::to_string) else {
            return StatusCode::BAD_REQUEST.into_response();
        };
        let uri: hyper::Uri = Uri::new(&self.socket, &path).into();
        let (parts, body) = request.into_parts();
        let mut builder = hyper::Request::builder().method(parts.method).uri(uri);
        let headers = builder.headers_mut().expect("request builder has headers");
        for (name, value) in &parts.headers {
            if name != header::HOST && name != header::CONNECTION {
                headers.append(name, value.clone());
            }
        }
        headers.remove("x-trim-isadmin");
        if admin {
            headers.insert(
                "x-trim-isadmin",
                hyper::header::HeaderValue::from_static("true"),
            );
        }
        let outgoing = match builder.body(body) {
            Ok(request) => request,
            Err(_) => return StatusCode::BAD_REQUEST.into_response(),
        };
        let incoming = match self.client.request(outgoing).await {
            Ok(response) => response,
            Err(error) => {
                eprintln!("gateway request failed: {error}");
                return BridgeError::GatewayUnavailable.into_response();
            }
        };
        let status = incoming.status();
        let headers = incoming.headers().clone();
        let mut response = Response::new(Body::new(incoming.into_body()));
        *response.status_mut() = status;
        for (name, value) in &headers {
            if name != header::CONNECTION {
                response.headers_mut().append(name, value.clone());
            }
        }
        response
    }
}
