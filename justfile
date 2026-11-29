# Cloister developer shortcuts. Run `just` to list them.

export PATH := env_var('HOME') + "/.cargo/bin:/opt/homebrew/opt/openjdk@17/bin:" + env_var('PATH')
export CARGO_TARGET_DIR := env_var_or_default('CARGO_TARGET_DIR', env_var('HOME') + "/.cache/cloister-target")
export DEVELOPER_DIR := "/Applications/Xcode.app/Contents/Developer"
export JAVA_HOME := "/opt/homebrew/opt/openjdk@17"
export ANDROID_HOME := env_var('HOME') + "/Library/Android/sdk"

socket := "/tmp/cloister.sock"
state := "/tmp/cloister-state.json"
dns := "127.0.0.1:5353"

# List the shortcuts
default:
    @just --list

# Run the service (dry run: blocks nothing) and the app together. Quitting the app stops the service.
dev:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build -q -p cloister-enforcer --bin cloisterd -p cloister-app
    "$CARGO_TARGET_DIR/debug/cloisterd" run --dry-run --dns {{dns}} --socket {{socket}} --state {{state}} &
    service=$!
    trap 'kill $service 2>/dev/null || true' EXIT
    sleep 1
    CLOISTER_SOCKET={{socket}} CLOISTER_ONBOARDING=off cargo run -q -p cloister-app

# Run only the enforcement service, in dry run (safe: never touches DNS, pf or hosts)
service:
    cargo run -q -p cloister-enforcer --bin cloisterd -- run --dry-run --dns {{dns}} --socket {{socket}} --state {{state}}

# Run only the app (needs `just service` running in another terminal)
app:
    CLOISTER_SOCKET={{socket}} CLOISTER_ONBOARDING=off cargo run -q -p cloister-app

# Run the app with first-run onboarding
onboarding:
    CLOISTER_SOCKET={{socket}} CLOISTER_ONBOARDING=always cargo run -q -p cloister-app

# Start a Block from the command line (it can't be cancelled, even in dry run)
block minutes="5":
    CLOISTER_SOCKET={{socket}} cargo run -q -p cloister-cli -- block start --minutes {{minutes}}

# Show the service's current state
status:
    CLOISTER_SOCKET={{socket}} cargo run -q -p cloister-cli -- status

# Check that a domain is blocked by the dry-run DNS filter
dig domain="m.youtube.com":
    dig @127.0.0.1 -p 5353 {{domain}} +short

# Forget the dry-run state (ends dry-run Blocks; never affects a real install)
reset:
    rm -f {{state}} {{socket}}

# Rust tests
test:
    cargo test --workspace -q

# Kotlin rules engine against the shared fixtures
test-android:
    cd android && ./gradlew -q :core:test

# Backend tests on a local Supabase (needs Docker)
test-backend:
    backend/scripts/test.sh --stop

# Every test suite
test-all: test test-android test-backend

# Format and lint
check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -q -- -D warnings
