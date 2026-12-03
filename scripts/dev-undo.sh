#!/usr/bin/env bash
# `just dev-undo`: put this Mac's DNS, pf and /etc/hosts back after `just dev`. Safe to run twice.
set -euo pipefail

[ "$(uname)" = Darwin ] || { echo "dev-undo: macOS only" >&2; exit 1; }
[ "$(id -u)" -eq 0 ] || exec sudo "$0" "$@"

socket=${CLOISTER_DEV_SOCKET:-/tmp/cloister.sock}
live=/tmp/cloister-live
backup=$live/dns-backup.tsv

root=$(cd "$(dirname "$0")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}

# A live service left running by a killed `just dev` would just undo this again. Only the one
# built here, never an installed service and never a dry run.
for pid in $(pgrep -f "$target/debug/cloisterd run" || true); do
    if ! ps -o command= -p "$pid" | grep -q -- --dry-run; then
        kill "$pid" 2>/dev/null || true
    fi
done
sleep 0.5

# DNS: the settings saved before `just dev`; without them, clear every service pointed at the filter.
if [ -s "$backup" ]; then
    while IFS=$'\t' read -r svc servers; do
        # shellcheck disable=SC2086 # one argument per server
        networksetup -setdnsservers "$svc" $servers || echo "dev-undo: couldn't restore DNS for $svc" >&2
    done <"$backup"
    rm -f "$backup"
else
    networksetup -listallnetworkservices | tail -n +2 | sed 's/^\*//' | while IFS= read -r svc; do
        [ -n "$svc" ] || continue
        if [ "$(networksetup -getdnsservers "$svc")" = 127.0.0.1 ]; then
            networksetup -setdnsservers "$svc" Empty
        fi
    done
fi

# pf: empty Cloister's anchor (pf itself stays as it was; the stock pf.conf just references it).
pfctl -q -a com.apple/cloister -F all 2>/dev/null || true

# /etc/hosts: drop the section between Cloister's markers (desktop/crates/cloister-enforcer/src/hosts.rs).
if grep -q '^# BEGIN cloister' /etc/hosts; then
    tmp=$(mktemp)
    awk '/^# BEGIN cloister/{skip=1; next} skip && /^# END cloister$/{skip=0; next} !skip' /etc/hosts >"$tmp"
    cat "$tmp" >/etc/hosts
    rm -f "$tmp"
fi

dscacheutil -flushcache
killall -HUP mDNSResponder 2>/dev/null || true
rm -f "$socket" "$live/ritual-due" /var/run/cloister-ritual-due
echo "dev-undo: DNS, pf and /etc/hosts are back"
