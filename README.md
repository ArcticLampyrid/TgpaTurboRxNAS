# TGPA TurboRX NAS container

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

The standalone bridge replaces fnOS's authenticated application gateway, so
the WebUI has no login layer of its own. Only expose port `18080` on a trusted
LAN.

The default ports are TCP `18080`, `31027`, and `42025`, plus UDP `52025`.

## Configuration

The defaults can be overridden with `docker run -e` options. Useful variables
include `TGPA_GATEWAY_PORT`, `TGPA_BACKEND_PORT`, `TGPA_AUX_TCP_PORT`, and
`TGPA_UDP_PORT`.
