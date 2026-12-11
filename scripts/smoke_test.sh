#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

NO_CACHE=false
KEEP_RUNNING=false

for arg in "$@"; do
    case "$arg" in
        --no-cache) NO_CACHE=true ;;
        --keep) KEEP_RUNNING=true ;;
        -h|--help)
            echo "uso: ./scripts/smoke_test.sh [--no-cache] [--keep]"
            exit 0
            ;;
        *)
            echo "opcion invalida: $arg" >&2
            exit 1
            ;;
    esac
done

if [[ -f .env ]]; then
    set -a
    source .env
    set +a
fi

FRONTEND_PORT="${FRONTEND_PORT:-8080}"
BACKEND_PORT="${BACKEND_PORT:-3000}"
FRONTEND_URL="http://localhost:${FRONTEND_PORT}"
BACKEND_URL="http://localhost:${BACKEND_PORT}"
TIMEOUT="${SMOKE_TIMEOUT_SECS:-90}"

cleanup() {
    local code=$?
    if [[ "$KEEP_RUNNING" == "false" ]]; then
        docker compose down >/dev/null 2>&1 || true
    fi
    if [[ $code -eq 0 ]]; then
        echo "smoke test OK"
    else
        echo "smoke test FALLO" >&2
    fi
}
trap cleanup EXIT

wait_healthy() {
    local svc="$1"
    local elapsed=0

    while (( elapsed < TIMEOUT )); do
        local cid
        cid="$(docker compose ps -q "$svc" 2>/dev/null || true)"
        if [[ -n "$cid" ]]; then
            local st
            st="$(docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$cid" 2>/dev/null || true)"
            if [[ "$st" == "healthy" ]]; then
                echo "[ok] $svc healthy"
                return 0
            fi
            if [[ "$st" == "exited" || "$st" == "dead" ]]; then
                echo "[fail] $svc se cayo ($st)" >&2
                docker compose logs --tail=50 "$svc" >&2 || true
                return 1
            fi
        fi
        sleep 2
        elapsed=$((elapsed + 2))
    done

    echo "[fail] timeout esperando a $svc" >&2
    docker compose ps >&2 || true
    docker compose logs --tail=50 "$svc" >&2 || true
    return 1
}

check_get() {
    local name="$1"
    local url="$2"
    local want_code="$3"
    local want_text="$4"

    local res body code
    res="$(curl -sS -w $'\n%{http_code}' "$url")"
    code="${res##*$'\n'}"
    body="${res%$'\n'*}"

    if [[ "$code" != "$want_code" ]]; then
        echo "[fail] $name -> esperaba $want_code, devolvio $code ($url)" >&2
        return 1
    fi
    if [[ -n "$want_text" && "$body" != *"$want_text"* ]]; then
        echo "[fail] $name -> respuesta inesperada: $body" >&2
        return 1
    fi
    echo "[ok] $name ($code)"
}

if [[ "$NO_CACHE" == "true" ]]; then
    docker compose build --no-cache
    docker compose up -d
else
    docker compose up --build -d
fi

wait_healthy backend
wait_healthy frontend

check_get "backend /health" "${BACKEND_URL}/health" "200" '"status":"ok"'
check_get "frontend /" "${FRONTEND_URL}/" "200" "Simulador Web De Reactores"
check_get "frontend /healthz" "${FRONTEND_URL}/healthz" "200" "ok"
check_get "proxy /health" "${FRONTEND_URL}/health" "200" '"status":"ok"'
check_get "sala default A1B2" "${FRONTEND_URL}/api/rooms/A1B2/info" "200" '"room_id":"A1B2"'

res="$(curl -sS -w $'\n%{http_code}' -X POST "${FRONTEND_URL}/api/rooms" \
    -H "Content-Type: application/json" \
    -d '{"reactor_type":"pfr","seed":77,"guest_policy":"editor_or_viewer"}')"
code="${res##*$'\n'}"
body="${res%$'\n'*}"
if [[ "$code" != "201" ]]; then
    echo "[fail] crear sala -> HTTP $code ($body)" >&2
    exit 1
fi

room_id="$(printf '%s' "$body" | sed -n 's/.*"room_id":"\([^"]*\)".*/\1/p')"
if [[ -z "$room_id" ]]; then
    echo "[fail] no vino room_id en $body" >&2
    exit 1
fi
echo "[ok] sala creada: $room_id"

join_code="$(curl -sS -o /dev/null -w '%{http_code}' -X POST "${FRONTEND_URL}/api/rooms/${room_id}/join" \
    -H "Content-Type: application/json" \
    -d '{"user_name":"Tester","role":"teacher"}')"
if [[ "$join_code" != "200" ]]; then
    echo "[fail] join a $room_id -> HTTP $join_code" >&2
    exit 1
fi
echo "[ok] join a $room_id"
