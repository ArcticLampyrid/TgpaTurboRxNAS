#!/bin/bash
set -Eeuo pipefail

readonly APP_DIR=/opt/tgpa
readonly DATA_DIR="${DATA_PATH:-/var/lib/tgpa}"
readonly RUNTIME_DIR=/run/tgpa
readonly BACKEND="${APP_DIR}/bin/mtgpa_server"
readonly GATEWAY="${APP_DIR}/bin/tgpa-gateway"
readonly WEB_BRIDGE=/usr/local/bin/web-bridge
readonly WEB_BRIDGE_CONFIG=${DATA_DIR}/web-bridge-config.yaml

mkdir -p "${DATA_DIR}" "${RUNTIME_DIR}"
rm -f "${TGPA_GATEWAY_SOCKET:-${RUNTIME_DIR}/tgpa-gateway.sock}"

backend_pid=''
gateway_pid=''
web_pid=''

shutdown() {
    trap - INT TERM HUP
    [[ -n "${web_pid}" ]] && kill -TERM "${web_pid}" 2>/dev/null || true
    [[ -n "${gateway_pid}" ]] && kill -TERM "${gateway_pid}" 2>/dev/null || true
    [[ -n "${backend_pid}" ]] && kill -TERM "${backend_pid}" 2>/dev/null || true
    wait 2>/dev/null || true
}

trap shutdown INT TERM HUP

# Start the backend first so the gateway can proxy requests immediately.
"${BACKEND}" &
backend_pid=$!
"${GATEWAY}" &
gateway_pid=$!

for _ in {1..50}; do
    [[ -S "${TGPA_GATEWAY_SOCKET}" ]] && break
    kill -0 "${gateway_pid}" 2>/dev/null || break
    sleep 0.1
done
if [[ ! -S "${TGPA_GATEWAY_SOCKET}" ]]; then
    echo "Gateway socket was not created: ${TGPA_GATEWAY_SOCKET}" >&2
    shutdown
    exit 1
fi

# fnOS normally publishes the gateway socket and marks authenticated admin
# requests. The bridge supplies both pieces of that platform contract.
web_bridge_args=(
    --bind "[::]:${TGPA_GATEWAY_PORT}"
    --app-unix-socket "${TGPA_GATEWAY_SOCKET}"
    --app-route '/app/com-tencent-tgpa-turborxnas'
)
if [[ -f "${WEB_BRIDGE_CONFIG}" ]]; then
    web_bridge_args+=(--config-file "${WEB_BRIDGE_CONFIG}")
fi
"${WEB_BRIDGE}" "${web_bridge_args[@]}" &
web_pid=$!

set +e
wait -n "${backend_pid}" "${gateway_pid}" "${web_pid}"
status=$?
set -e
shutdown
exit "${status}"
