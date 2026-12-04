#!/usr/bin/env bash
# `just dev`: run the enforcement service for real (as root, so Blocks really block) and the app.
# Quitting the app (or Ctrl-C) stops the service and puts DNS, pf and /etc/hosts back via
# scripts/dev-undo.sh. If this terminal is killed outright, run `just dev-undo`.
#
# `just up` passes --service-only: the service runs until Ctrl-C and the app is started (and
# restarted as often as you like) from another terminal with `just app`, without undoing anything.
#
# The backend comes from CLOISTER_API_URL / CLOISTER_ANON_KEY in the environment (see
# scripts/dev-backend-env.sh); sudo would drop them, so they are handed to the service explicitly.
set -euo pipefail

service_only=
[ "${1:-}" = --service-only ] && service_only=1

[ "$(uname)" = Darwin ] || { echo "dev-live: macOS only; use \`just dev-dry\` elsewhere" >&2; exit 1; }

root=$(cd "$(dirname "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
socket=${CLOISTER_DEV_SOCKET:-/tmp/cloister.sock}
# Its own folder: the service writes clock.json, account.json etc. next to the state, as root,
# and those must not collide with the dry-run files `just dev-dry` writes as you.
live=/tmp/cloister-live
backup=$live/dns-backup.tsv

cargo build -p cloister-enforcer --bin cloisterd
[ -n "$service_only" ] || cargo build -p cloister-app

# A live cloisterd already running is either owned by another `just dev` / `just up` that is still
# going (leave it alone), or left behind by one whose terminal was killed (clean it up and go on).
live_service() {
    pgrep -f "$target/debug/cloisterd run" | while read -r pid; do
        ps -o command= -p "$pid" | grep -q -- --dry-run || echo "$pid"
    done
}
# Other dev-live.sh processes: not this one, nor its own subshells (they share its command line).
other_owner() {
    ps -A -o pid=,ppid=,command= | awk -v me=$$ '$1 != me && $2 != me && /scripts\/dev-live\.sh/ && !/awk/ { print $1 }'
}
if [ -n "$(live_service)" ]; then
    owner=$(other_owner)
    if [ -n "$owner" ]; then
        if ps -o command= -p $owner | grep -q -- --service-only; then
            echo "dev-live: \`just up\` is already running in another terminal: just run \`just app\`." >&2
        else
            echo "dev-live: \`just dev\` is running in another terminal: quit its app (or Ctrl-C there) first." >&2
        fi
        exit 1
    fi
    echo "dev-live: a live service from an earlier run was left behind (its terminal was closed); cleaning it up"
    "$root/scripts/dev-undo.sh"
fi

echo "dev-live: sudo is needed to point DNS at the filter, load pf rules and edit /etc/hosts."
sudo -v
sudo mkdir -p "$live"

# Remember each network service's DNS before the service changes it, unless an earlier run
# that was killed already did (its backup holds the true originals).
if ! sudo test -s "$backup"; then
    networksetup -listallnetworkservices | tail -n +2 | sed 's/^\*//' | while IFS= read -r svc; do
        [ -n "$svc" ] || continue
        # 127.0.0.1 is the filter itself, left behind by an earlier run: not worth restoring.
        servers=$( (networksetup -getdnsservers "$svc" | grep -v -e "aren't any DNS Servers" -e '^127\.0\.0\.1$' || true) | tr '\n' ' ' | sed 's/ *$//')
        printf '%s\t%s\n' "$svc" "${servers:-Empty}"
    done | sudo tee "$backup" >/dev/null
fi

sudo rm -f "$socket"
sudo env CLOISTER_API_URL="${CLOISTER_API_URL:-}" CLOISTER_ANON_KEY="${CLOISTER_ANON_KEY:-}" \
    "$target/debug/cloisterd" run \
    --dns 127.0.0.1:53 \
    --socket "$socket" \
    --state "$live/state.json" \
    --ritual-flag "$live/ritual-due" &
service=$!

cleanup() {
    trap - EXIT INT TERM
    echo "dev-live: stopping the service and restoring DNS, pf and /etc/hosts"
    sudo kill "$service" 2>/dev/null || true
    wait "$service" 2>/dev/null || true
    "$root/scripts/dev-undo.sh"
}
trap cleanup EXIT INT TERM

for _ in $(seq 1 50); do
    [ -S "$socket" ] && break
    kill -0 "$service" 2>/dev/null || { echo "dev-live: the service exited" >&2; exit 1; }
    sleep 0.2
done

if [ -n "$service_only" ]; then
    echo "dev-live: the service is up on $socket (backend: ${CLOISTER_API_URL:-none})."
    echo "dev-live: start the app from another terminal with \`just app\`. Ctrl-C here stops the service and restores DNS, pf and /etc/hosts."
    wait "$service" || true
else
    CLOISTER_SOCKET="$socket" CLOISTER_ONBOARDING=off "$target/debug/cloister-app"
fi
