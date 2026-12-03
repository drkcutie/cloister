#!/usr/bin/env bash
# `just dev`: run the enforcement service for real (as root, so Blocks really block) and the app.
# Quitting the app (or Ctrl-C) stops the service and puts DNS, pf and /etc/hosts back via
# scripts/dev-undo.sh. If this terminal is killed outright, run `just dev-undo`.
set -euo pipefail

[ "$(uname)" = Darwin ] || { echo "dev-live: macOS only; use \`just dev-dry\` elsewhere" >&2; exit 1; }

root=$(cd "$(dirname "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
socket=${CLOISTER_DEV_SOCKET:-/tmp/cloister.sock}
# Its own folder: the service writes clock.json, account.json etc. next to the state, as root,
# and those must not collide with the dry-run files `just dev-dry` writes as you.
live=/tmp/cloister-live
backup=$live/dns-backup.tsv

cargo build -p cloister-enforcer --bin cloisterd
cargo build -p cloister-app

if pgrep -f "$target/debug/cloisterd run" | xargs -r ps -o command= -p 2>/dev/null | grep -qv -- --dry-run; then
    echo "dev-live: a live cloisterd from an earlier run is still going (it holds port 53)." >&2
    echo "dev-live: run \`just dev-undo\` first, then \`just dev\` again." >&2
    exit 1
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
sudo "$target/debug/cloisterd" run \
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

CLOISTER_SOCKET="$socket" CLOISTER_ONBOARDING=off "$target/debug/cloister-app"
