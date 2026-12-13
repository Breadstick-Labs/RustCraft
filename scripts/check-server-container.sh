#!/bin/sh
# Test a local release image using the standalone Compose file. Without an
# image argument, build from the checkout and exercise the source override.
set -eu
cd "$(dirname "$0")/.."
umask 077
fixture=$(mktemp -d "${TMPDIR:-/tmp}/rustcraft-smoke.XXXXXXXX")
project=$(basename "$fixture" | tr '[:upper:].' '[:lower:]-')
# --env-file alone leaves exported server settings in scope. Keep real invites,
# admin credentials and host config directories out of this disposable test.
for setting in $(sed -n 's/^      \(RUSTCRAFT_[A-Z_]*\):.*/\1/p' compose.yaml); do
    unset "$setting"
done
unset RUSTCRAFT_CONFIG_DIR
export RUSTCRAFT_WEB_PORT=0 RUSTCRAFT_PORT=0 RUSTCRAFT_QUERY_PORT=0
export RUSTCRAFT_BIND_IP=127.0.0.1 RUSTCRAFT_WEB_BIND_IP=127.0.0.1 RUSTCRAFT_QUERY_BIND_IP=127.0.0.1
export RUSTCRAFT_IMAGE="${1:-rustcraft-server:local}"
export COMPOSE_FILE=compose.yaml
if [ "$#" -eq 0 ]; then
    COMPOSE_FILE=compose.yaml:compose.override.yaml
fi
compose() {
    docker compose --env-file /dev/null --project-name "$project" "$@"
}
cleanup() {
    # Only remove this smoke test's randomly named project and disposable saves.
    compose down --volumes >/dev/null
    rm -rf -- "$fixture"
}
trap cleanup EXIT
trap 'exit 1' INT TERM

if [ "$#" -eq 0 ]; then
    compose build server
fi
cargo build --locked --profile desktop -p rustcraft-net --example check_server
for phase in play restore configured; do
    if [ "$phase" = configured ]; then
        # A second world in the test volume should use only its own certificate.
        # The image health probe must follow the changed world path as well.
        export RUSTCRAFT_WORLD=/data/second RUSTCRAFT_JOIN_CODE_FILE=/data/join-code
        export RUSTCRAFT_CAPACITY=1 RUSTCRAFT_SEED=64 RUSTCRAFT_CREATIVE=true
        export RUSTCRAFT_NO_STRUCTURES=true RUSTCRAFT_WEB=off RUSTCRAFT_QUERY=0.0.0.0:25565
    fi
    compose up -d --no-build --pull never --wait --wait-timeout 90
    container=$(compose ps -q server)
    config=$(docker inspect --format '{{.Config.User}} {{.HostConfig.ReadonlyRootfs}} {{len .HostConfig.PortBindings}}' "$container")
    test "$config" = '10001:10001 true 3'
    browser=$(compose port --protocol tcp server 45211)
    case "$browser" in
        127.0.0.1:*) RUSTCRAFT_WEB_PORT=${browser##*:} ;;
        *) echo "Expected a loopback-only browser port" >&2; exit 1 ;;
    esac
    case "$(compose port --protocol udp server 25565)" in
        127.0.0.1:*) ;;
        *) echo "Expected a loopback-only query port" >&2; exit 1 ;;
    esac
    address=$(compose port --protocol udp server 45210)
    case "$address" in
        127.0.0.1:*) RUSTCRAFT_PORT=${address##*:} ;;
        *) echo "Expected a loopback-only game port" >&2; exit 1 ;;
    esac
    compose exec -T server cat /data/join-code > "$fixture/$phase.code"
    if [ "$phase" = play ]; then
        cp "$fixture/play.code" "$fixture/join-code"
    else
        cmp "$fixture/play.code" "$fixture/$phase.code"
        compose exec -T server test -s /data/level.rcnet
    fi
    cargo run --locked --profile desktop -p rustcraft-net --example check_server -- "$address" "$fixture" "$phase"
    compose stop server
    test "$(docker inspect --format '{{.State.ExitCode}}' "$container")" = 0
    compose logs --no-color server > "$fixture/server.log"
    if [ "$phase" = configured ]; then
        grep -Fq 'Query listening on 0.0.0.0:25565' "$fixture/server.log"
        if grep -Fq 'Browser WebSocket listening' "$fixture/server.log"; then
            echo "RUSTCRAFT_WEB=off was ignored" >&2
            exit 1
        fi
    fi
    if grep -Fq -f "$fixture/join-code" "$fixture/server.log"; then
        echo "Server exposed the private invite in its logs" >&2
        exit 1
    fi
    compose down
done
echo "Private joins, chat, authorization, clean shutdown, world recovery and environment settings passed."
