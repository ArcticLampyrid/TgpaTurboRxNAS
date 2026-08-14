FROM debian:bookworm-slim AS unpack

ARG TARGETARCH

WORKDIR /src
COPY com.tencent.tgpa.turborxnas-1.1.2-190-x86_64.fpk \
     com.tencent.tgpa.turborxnas-1.1.2-190-arm64.fpk ./

RUN case "${TARGETARCH}" in \
        amd64) fpk_arch=x86_64 ;; \
        arm64) fpk_arch=arm64 ;; \
        *) echo "Unsupported target architecture: ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
    && mkdir /opt/tgpa \
    && tar -xzf "com.tencent.tgpa.turborxnas-1.1.2-190-${fpk_arch}.fpk" -C /tmp \
    && tar -xzf /tmp/app.tgz -C /opt/tgpa \
    && chmod 0755 /opt/tgpa/bin/mtgpa_server /opt/tgpa/bin/tgpa-gateway


FROM lukemathwalker/cargo-chef:latest-rust-slim-bookworm AS bridge-planner
WORKDIR /app
COPY web-bridge/. .
RUN cargo chef prepare --recipe-path recipe.json

FROM lukemathwalker/cargo-chef:latest-rust-slim-bookworm AS bridge-builder
WORKDIR /app
COPY --from=bridge-planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY web-bridge/. .
RUN cargo build --release
RUN strip target/release/web-bridge

FROM debian:bookworm-slim AS runtime

ENV DATA_PATH=/var/lib/tgpa \
    TGPA_GATEWAY_PORT=18080 \
    TGPA_GATEWAY_SOCKET=/run/tgpa/tgpa-gateway.sock \
    TGPA_STATIC_ROOT=/opt/tgpa/static \
    TGPA_BACKEND_HOST=127.0.0.1 \
    TGPA_BACKEND_PORT=42025 \
    TGPA_AUX_TCP_PORT=31027 \
    TGPA_UDP_PORT=52025 \
    LD_LIBRARY_PATH=/opt/tgpa/lib

WORKDIR /opt/tgpa
COPY --from=unpack /opt/tgpa /opt/tgpa
COPY --from=bridge-builder /app/target/release/web-bridge /usr/local/bin/web-bridge
COPY docker-entrypoint.sh /usr/local/bin/tgpa-entrypoint

RUN chmod 0755 /usr/local/bin/tgpa-entrypoint \
    && mkdir -p /var/lib/tgpa /run/tgpa \
    && apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates hostname \
    && rm -rf /var/lib/apt/lists/*

VOLUME ["/var/lib/tgpa", "/opt/tgpa/files"]

# Host networking is required for LAN discovery and multicast. These document
# the ports used when the container is run without --network host.
EXPOSE 18080/tcp 31027/tcp 42025/tcp 52025/udp

ENTRYPOINT ["/usr/local/bin/tgpa-entrypoint"]
