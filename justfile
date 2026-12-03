# Cloister developer shortcuts. Run `just` to list them.

# Machine-local overrides live in .env (gitignored); see .env.example.
set dotenv-load

# Toolchains: your own JAVA_HOME / DEVELOPER_DIR / ANDROID_HOME win; otherwise the usual install places,
# otherwise left empty (Gradle then uses `java` from PATH).
export JAVA_HOME := env_var_or_default('JAVA_HOME', `[ -d /opt/homebrew/opt/openjdk@17 ] && echo /opt/homebrew/opt/openjdk@17 || true`)
export ANDROID_HOME := env_var_or_default('ANDROID_HOME', `for d in "$HOME/Library/Android/sdk" "$HOME/Android/Sdk"; do [ -d "$d" ] && echo "$d" && break; done; true`)
# GPUI compiles Metal shaders on macOS, which needs full Xcode, not just the Command Line Tools.
export DEVELOPER_DIR := env_var_or_default('DEVELOPER_DIR', if os() == "macos" { `[ -d /Applications/Xcode.app ] && echo /Applications/Xcode.app/Contents/Developer || xcode-select -p` } else { "" })
export PATH := env_var('HOME') + "/.cargo/bin:" + (if JAVA_HOME != "" { JAVA_HOME + "/bin:" } else { "" }) + env_var('PATH')
export CARGO_TARGET_DIR := env_var_or_default('CARGO_TARGET_DIR', justfile_directory() + "/target")

socket := env_var_or_default("CLOISTER_DEV_SOCKET", "/tmp/cloister.sock")
state := env_var_or_default("CLOISTER_DEV_STATE", "/tmp/cloister-state.json")
# 5353 is mDNS (avahi/systemd-resolved hold it on most Linux desktops), so the dry-run filter uses 15353.
# Override with CLOISTER_DEV_DNS=127.0.0.1:<port> if that is taken too.
dns := env_var_or_default("CLOISTER_DEV_DNS", "127.0.0.1:15353")

# List the shortcuts
default:
    @just --list

# Run the service for real (as root: Blocks really block) and the app. Quitting the app stops the service and restores DNS, pf and /etc/hosts.
dev:
    CLOISTER_DEV_SOCKET={{socket}} scripts/dev-live.sh

# Put this Mac's DNS, pf and /etc/hosts back after `just dev` (if its terminal was killed)
dev-undo:
    CLOISTER_DEV_SOCKET={{socket}} scripts/dev-undo.sh

# Run the service in dry run (blocks nothing, no root) and the app together
dev-dry:
    #!/usr/bin/env bash
    set -euo pipefail
    # Build both before starting anything (the first app build compiles GPUI and takes a few minutes).
    # Two builds: `--bin cloisterd` would otherwise also filter out the app's binary.
    cargo build -p cloister-enforcer --bin cloisterd
    cargo build -p cloister-app
    "$CARGO_TARGET_DIR/debug/cloisterd" run --dry-run --dns {{dns}} --socket {{socket}} --state {{state}} &
    service=$!
    trap 'kill $service 2>/dev/null || true' EXIT
    sleep 1
    CLOISTER_SOCKET={{socket}} CLOISTER_ONBOARDING=off "$CARGO_TARGET_DIR/debug/cloister-app"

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
    dig @{{replace_regex(dns, ":[0-9]+$", "")}} -p {{replace_regex(dns, "^.*:", "")}} {{domain}} +short

# Forget the dry-run state (ends dry-run Blocks; never affects a real install)
reset:
    rm -f {{state}} {{socket}} 2>/dev/null || sudo rm -f {{state}} {{socket}}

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

# Re-render the sausage progress bar's frames in Blender and shrink them (doc 58)
render-sausage:
    rm -rf desktop/crates/cloister-app/assets/dachshund/frames/sausage android/app/src/main/assets/sausage
    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P scripts/render-sausage.py -- render
    python3 scripts/shrink-pngs.py desktop/crates/cloister-app/assets/dachshund/frames/sausage
    cp -R desktop/crates/cloister-app/assets/dachshund/frames/sausage android/app/src/main/assets/sausage

# Rebuild the dachshund Lottie from the traced logo, test it, and copy it into both apps (ADR 0008)
dachshund:
    python3 assets/dachshund/build.py
    cd assets/dachshund && python3 -m unittest test_build
    mkdir -p android/app/src/main/res/raw
    cp assets/dachshund/dachshund.json desktop/crates/cloister-app/assets/dachshund/dachshund.json
    cp assets/dachshund/dachshund.json android/app/src/main/res/raw/dachshund.json

# Re-trace the logo into the dachshund's vector parts (needs numpy, scipy, Pillow, OpenCV), then rebuild
dachshund-trace:
    python3 assets/dachshund/trace.py
    just dachshund
