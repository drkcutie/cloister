#!/usr/bin/env bash
# Print the dev backend's settings as `export ...` lines, for `eval "$(scripts/dev-backend-env.sh)"`.
#
#   CLOISTER_BACKEND=local (the default): the local Supabase stack in Docker (backend/supabase).
#       --start starts it if needed and applies migrations added since it last ran (data is kept;
#       `just db-reset` wipes it). Without --start it must already be running (`just up`).
#       The app gets its own mirror under target/dev-local, so a local sign-in never mixes with
#       the hosted one in ~/Library/Application Support/Cloister.
#   CLOISTER_BACKEND=remote: the hosted project in CLOISTER_API_URL / CLOISTER_ANON_KEY (.env).
#
# Progress goes to stderr; only the exports go to stdout.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
start=
[ "${1:-}" = --start ] && start=1
die() { echo "dev-backend: $*" >&2; exit 1; }

case "${CLOISTER_BACKEND:-local}" in
remote)
    [ -n "${CLOISTER_API_URL:-}" ] && [ -n "${CLOISTER_ANON_KEY:-}" ] ||
        die "CLOISTER_BACKEND=remote needs CLOISTER_API_URL and CLOISTER_ANON_KEY (put them in .env)"
    printf 'export CLOISTER_API_URL=%q CLOISTER_ANON_KEY=%q\n' "$CLOISTER_API_URL" "$CLOISTER_ANON_KEY"
    ;;
local)
    command -v supabase >/dev/null || die "needs the Supabase CLI: brew install supabase/tap/supabase"
    cd "$root/backend"
    if ! supabase status >/dev/null 2>&1; then
        [ -n "$start" ] || die "the local backend isn't running: \`just up\` (or \`just db-up\`) starts it"
        docker info >/dev/null 2>&1 || die "Docker isn't running: start Docker Desktop (or OrbStack / colima)"
        echo "dev-backend: starting the local Supabase stack in Docker" >&2
        # Studio stays (http://127.0.0.1:56423); what Cloister doesn't use is left out.
        supabase start -x storage-api,imgproxy,edge-runtime,logflare,vector,supavisor </dev/null >&2
    fi
    if [ -n "$start" ]; then
        supabase migration up --local </dev/null >&2
    fi
    eval "$(supabase status -o env 2>/dev/null | grep -E '^(API_URL|ANON_KEY)=')"
    [ -n "${API_URL:-}" ] && [ -n "${ANON_KEY:-}" ] || die "couldn't read the local API URL and anon key from \`supabase status\`"
    mirror="$root/target/dev-local/mirror.sqlite"
    mkdir -p "$(dirname "$mirror")"
    printf 'export CLOISTER_API_URL=%q CLOISTER_ANON_KEY=%q CLOISTER_MIRROR=%q\n' "$API_URL" "$ANON_KEY" "$mirror"
    ;;
*)
    die "CLOISTER_BACKEND is '${CLOISTER_BACKEND}': use local or remote"
    ;;
esac
