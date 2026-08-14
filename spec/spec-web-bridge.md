# Web Bridge Design Spec
<!-- If the situation changes, update this document accordingly -->

## Overview

`web-bridge` provides a mock fnOS environment for the Tgpa TurboRX NAS Web App. It is implemented in Rust and runs as a standalone HTTP server. The bridge serves an embedded top-level document and login page, provides the fnOS host abilities, handles authentication, and proxies application requests to the `tgpa-gateway` Unix socket.

## Request Architecture

fnOS applications are exposed by the gateway through a Unix socket, which browsers cannot access directly. `web-bridge` provides a browser-facing HTTP endpoint with three groups of routes:

- Embedded static resources, including `/` and `/login.html`.
- Bridge APIs under `/bridge-api/`.
- The configured application route and its descendants, proxied to the gateway.

## Static Frontend

Frontend resources live in `web-bridge/assets/`:

- `index.html` is the top-level document. It checks login state, loads the application iframe only after that check succeeds, and implements the fnOS iframe message bridge.
- `login.html` provides the username/password form and the second-stage MFA form.
- `penpal.min.js` is the local Penpal 5 browser build used to communicate with `@trimjs/web-app`.

`assets.rs` embeds the complete directory with `tower-embed`'s `Embed` derive and serves it through `ServeEmbed`. Static content is therefore supplied from the compiled binary with MIME type handling, `GET`/`HEAD` support, directory indexes, and cache-aware responses.

## fnOS Host Abilities
The top-level document wraps the application in an iframe and uses `Penpal.connectToChild` from the bundled `penpal.min.js` to establish the iframe connection.

- Messages must originate from the iframe's `contentWindow`, and the iframe origin must match the top-level document origin.
- The bridge exposes `getPlatformConfig`, `setTitle`, and the other fnOS Host abilities expected by the SDK. Unsupported methods fail explicitly or use a no-op only where the SDK expects one.
- Mobile WebView and `trimjs-extension-host` protocols are outside the scope of this bridge.

## Authentication
If `--config-file` is specified, the `auth` section of the YAML file determines the authentication provider. Omitting `--config-file` selects `None (TrustAll)` without loading a configuration file.

### None (TrustAll)

```yaml
auth:
  none:
```

`none` does not require a browser session and treats application requests as authorized.

### Simple

```yaml
auth:
  simple:
    accounts:
    - username: <Username>
      password_hash: <Argon2id PHC string>
      totp_secret: <RFC4648 base32, optional>
```

The `simple` provider has the following behavior:

- Passwords are verified against Argon2id PHC password hashes; plaintext passwords are never stored.
- Optional TOTP secrets use RFC 4648 Base32. TOTP uses SHA-1, six digits, a 30-second step, and a skew of one step in either direction.
- Without TOTP, successful username/password authentication immediately issues a session JWT.
- With TOTP, successful username/password authentication issues an MFA JWT. A valid OTP and MFA JWT are then required to issue the session JWT.

### TrueNAS

```yaml
auth:
  truenas:
    endpoint: ws://[::1]:8080/api/current
    requires_roles:
    - APP_WRITE
```

The `TrueNAS` provider has the following behavior:

- `endpoint` must be a `ws://` or `wss://` WebSocket URL.
- `requires_roles` is optional. When configured, the user must have every listed role in `user_info.privilege.roles.$set` returned by TrueNAS.
- The first stage invokes `auth.login_ex` with the `PASSWORD_PLAIN` mechanism.
- A `SUCCESS` response issues a session JWT after role validation.
- An `OTP_REQUIRED` response issues a `truenas-mfa` JWT and stores the short-lived WebSocket state in a `moka::future::Cache`, keyed by that JWT.
- Pending TrueNAS MFA state has a five-minute TTL. The second stage consumes it and invokes `auth.login_ex_continue` with the `OTP_TOKEN` mechanism and the submitted `otp_token`.
- Establishing the WebSocket and waiting for each RPC response have independent ten-second timeouts. Upstream error details are not returned to the browser.

TrueNAS API reference: <https://api.truenas.com/v25.10/api_methods_auth.login_ex.html>

## JWTs and Sessions

All bridge tokens are issued by `jwt.rs::JwtService` through `jsonwebtoken`:

- Tokens use HS256.
- A random 256-bit signing key is generated on each bridge process start and retained only in memory. Restarting the process invalidates all existing tokens.
- `iss` is fixed to `web-bridge`.
- `sub` contains the local username or TrueNAS login subject.
- `iat` and `exp` define and enforce the token lifetime.
- `kind` distinguishes `session`, `mfa`, and `truenas-mfa`; verification requires the expected kind.
- Session tokens are valid for 12 hours.
- MFA tokens are valid for five minutes and remain only in login-page JavaScript memory; they are never written to cookies.

Successful authentication returns the session JWT in this cookie:

```text
bridge_token=<JWT>; Path=/; HttpOnly; SameSite=Lax
```

## Bridge API
- `GET /bridge-api/me` returns `401` when protected mode has no valid session. It otherwise returns `200` and the current `requires_auth` and `username` values.
- `GET /bridge-api/app-route` returns the gateway application route supplied through the CLI.
- `POST /bridge-api/login` performs username/password or OTP authentication and does not require an existing session. Request bodies are limited to 1 MiB.
- Unmatched `/bridge-api/*` paths fall through to `ServeEmbed` and return its static-resource `404` response.

## Gateway Proxy

The proxy connects to `--app-unix-socket` through `hyperlocal::UnixClientExt::unix()` and streams both request and response bodies without buffering them in full.
- The route of `/${app-route}/` and its descendants are proxied to the gateway, preserving the path and query. Specifically, `/${app-route}` is redirected to `/${app-route}/`.
- The original method, path, query, headers, and body are preserved except for connection-specific headers and the administrator header described below.
- A client-supplied `X-Trim-Isadmin` header is always removed before forwarding.
- If the application request is authorized, the proxy adds `X-Trim-Isadmin: true`. In protected modes this requires a valid session; `none` authorizes every request.
- Gateway connection failures return `502 Bad Gateway`.
- If an upstream read fails after a streaming response has started, the downstream connection terminates rather than replacing the partial response with a new HTTP error.

## CLI

```text
--bind <ADDR>
--app-unix-socket <PATH>
--app-route <PATH>
--config-file <PATH>  # optional
```

### Constraints

- `--bind`, `--app-unix-socket`, and `--app-route` are required.
- `--bind` must be a valid `SocketAddr`, for example `[::]:18080`.
- `--app-unix-socket` specifies the gateway Unix socket path.
- `--app-route` must be an ASCII path starting with exactly one `/`, without a query, fragment, or trailing `/`.
- `--config-file` specifies the authentication YAML file. If omitted, `TrustAll` is used.

## Build

Build the release binary with:

```sh
cargo build --manifest-path web-bridge/Cargo.toml --release
```
