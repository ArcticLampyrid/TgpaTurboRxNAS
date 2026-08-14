# TGPA TurboRX NAS container
<!-- If the situation changes, update this document accordingly -->

This image runs Tencent TGPA TurboRX NAS (NAS 腾讯手游加速器) package on Debian slim beyond [fnOS](https://fnnas.com/).

## Prebuilt image

A multi-architecture image for `linux/amd64` and `linux/arm64` is published to
GHCR when a `v*` Git tag is pushed:

```sh
docker pull ghcr.io/arcticlampyrid/tgpa-turborxnas:v1.1.2-190
```

The `latest` tag points to the most recently published release. The prebuilt
image can be used in the run command below in place of the locally built image.

## Build

Run this from the directory containing the `.fpk` file:

```sh
docker build -t tgpa-turborxnas:1.1.2-190 .
```

## Run

Host networking is intentional. It allows UDP multicast and LAN discovery to
use the NAS network interfaces:

```sh
docker run -d \
  --name tgpa-turborxnas \
  --restart unless-stopped \
  --network host \
  -v tgpa-data:/var/lib/tgpa \
  -v tgpa-files:/opt/tgpa/files \
  tgpa-turborxnas:1.1.2-190
```

Open `http://NAS_ADDRESS:18080/` for the WebUI.

## Configuration
### Listening ports
The default ports are TCP `18080`, `31027`, and `42025`, plus UDP `52025`.

The defaults can be overridden with `docker run -e` options. Useful variables
include `TGPA_GATEWAY_PORT`, `TGPA_BACKEND_PORT`, `TGPA_AUX_TCP_PORT`, and
`TGPA_UDP_PORT`.

### Authentication
By default all access is allowed, but you can restrict it by editing authentication configuration (usually located at `/var/lib/tgpa/web-bridge-config.yaml`).

#### None (TrustAll)
As the name implies, this mode trusts all requests and does not require authentication. It is suitable for a private network or when the NAS is behind a firewall.

```yaml
auth:
  none:
```

#### Simple
This mode requires a username and password, and optionally supports two-factor authentication (TOTP). The configuration file should look like this:

```yaml
auth:
  simple:
    accounts:
    - username: <Username>
      password_hash: <Argon2id PHC string>
      totp_secret: <RFC4648 base32, optional>
```

- Use <https://argon2.online/> to generate the Argon2id PHC string for your password.
- Use <https://randomkeygen.com/totp-secret> to generate the RFC4648 base32 TOTP secret if you want to enable two-factor authentication.

#### TrueNAS
When integrated with TrueNAS, the bridge can share access control with the TrueNAS system. The configuration file should look like this:

```yaml
auth:
  truenas:
    endpoint: ws://[::1]:8080/api/current
    requires_roles:
    - APP_WRITE
```

- `endpoint` must point to JSON-RPC 2.0 over WebSocket API of TrueNAS.
- `requires_roles` is optional. When configured, the user must have every listed role.
