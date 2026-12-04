# Contributing to Cloister

Thanks for helping. Cloister is small and opinionated, so a few minutes reading this will save you a rejected pull request.

## Before you start

1. **Read [`GLOSSARY.md`](GLOSSARY.md).** Code, UI text, issues and commits all use its terms: a *Block*, not a "session"; a *Blocklist*, not a "filter". Pull requests that use the avoided words will be asked to change them.
2. **Skim [`docs/adr/`](docs/adr/).** Most "why doesn't it just..." questions are answered there. The key ones are ADR 0001 (*tighten now, loosen tomorrow*) and ADR 0004 (the backend enforces the rules).
3. **For anything bigger than a small fix, open an issue first.** Cloister deliberately leaves things out: no stop button, no streaks, no percentages. A quick discussion saves you building something that won't be merged.

## Good first contributions

- **Blocklists.** Add or fix domains and apps in [`shared/blocklists.json`](shared/blocklists.json). A domain always covers its subdomains, so add `example.com`, not `www.example.com`. Apps are macOS bundle ids or Android package names. When the catalog changes, also add a migration:
  ```sh
  backend/scripts/catalog-migration.sh > "backend/supabase/migrations/$(date -u +%Y%m%d%H%M%S)_builtin_blocklists.sql"
  ```
- **Rule scenarios.** A new JSON scenario in [`fixtures/rules/`](fixtures/README.md) that pins down an edge case.
- Issues labelled [`good first issue`](https://github.com/drkcutie/cloister/labels/good%20first%20issue).

## Setting up

You only need the parts you're working on.

| Part | Needs | Test |
| --- | --- | --- |
| Rust (rules engine, service, CLI) | [rustup](https://rustup.rs/), [just](https://github.com/casey/just) | `just test` |
| Desktop app (GPUI) | the above; on macOS full Xcode (not just the Command Line Tools); Docker and the Supabase CLI for the local backend | `just up` + `just app` |
| Android | JDK 17; the Android SDK for the app module only | `just test-android` (no SDK needed) |
| Backend | Docker and the [Supabase CLI](https://supabase.com/docs/guides/local-development) | `just test-backend` |

`just` finds Homebrew's `openjdk@17`, Xcode and the Android SDK in their usual places. If yours are elsewhere, set `JAVA_HOME`, `DEVELOPER_DIR` or `ANDROID_HOME` yourself.

### Day-to-day loop

Two terminals, so restarting the app never means undoing DNS:

```sh
just up          # terminal 1: local Supabase in Docker + the real service (sudo). Leave it running.
just app         # terminal 2: the app. Quit and rerun as often as you like.
just app-watch   # or: rebuild and restart the app on every save (brew install watchexec)
```

`just up-dry` is `just up` without root (dry run, blocks nothing). Ctrl-C in terminal 1 stops the service and puts DNS, pf and `/etc/hosts` back; the Docker containers stay up until `just down`, and keep their data across restarts.

The backend is the local Supabase stack (`backend/supabase`, in Docker) unless `.env` sets `CLOISTER_BACKEND=remote`. `just up` applies new migrations and keeps your data; `just db-reset` wipes it. Sign-in emails land in Mailpit (`just mail`); `just studio` opens the database. The app keeps its local sign-in in `target/dev-local/`, apart from the hosted one. `just test-backend` resets the same database, so expect to sign in again afterwards.

### Developing safely

**`just dev` really blocks, while it runs.** It starts the service as root (sudo asks for your password), so a Block points your Mac's DNS at the filter, loads pf rules and edits `/etc/hosts`. Quitting the app or pressing Ctrl-C puts all of that back. If the terminal is killed outright, run `just dev-undo`. A Block can't be cancelled, so start short ones (`just block 5`); `just reset` forgets the dev state.

**`just dev-dry` and `just service` run in dry-run mode.** The DNS filter listens on `127.0.0.1:15353` (not 5353, which mDNS holds; set `CLOISTER_DEV_DNS` to change it) and nothing on your system changes; check blocking with `just dig`.

The scripts under `scripts/*/smoke-test.*` and `cloisterd install` **really block your machine** and need root. Don't run them on a computer you need for the next few minutes. On Linux, `scripts/linux/docker-smoke-test.sh` runs everything in a container instead.

## Changing the rules

A rule exists in three places: the Rust engine (`desktop/crates/cloister-core`), the Kotlin engine (`android/core`) and the Postgres triggers (`backend/supabase/migrations`). A rule change is done when **all three pass the same fixtures** in `fixtures/rules`. See [`fixtures/README.md`](fixtures/README.md). Add a new migration for each change; never edit one that has been applied.

## Coding standards

### Desktop UI: gpui-kit components first

The desktop app is built on [gpui-kit](https://gpui-kit.com) (`gpui-kit` in `desktop/crates/cloister-app/Cargo.toml`), which ships GPUI Component as `gpui_kit::component`.

- **Start from a gpui-kit component, then edit from there.** Before drawing a control yourself, look for one in `gpui_kit::component`: sidebar, tabs, dialog, button, switch, checkbox, radio, select, input, stepper, tooltip, popover, notification, progress, skeleton, form and setting rows, and others. Use it, then style it to Cloister's look through the theme and the component's own styling options.
- **Theme it, don't fork it.** Cloister's colours and type come from `theme.rs`, applied to gpui-kit's theme. Override a component's style where the design needs it, rather than rebuilding it from divs.
- **Hand-draw only what no component covers**, such as the Cat, the Garden and illustrated scenes. When you do, say why in the screen's design note (`docs/design/`).
- **Icons are Phosphor**, vendored in `desktop/crates/cloister-app/assets/icons/phosphor/`, and rendered through gpui-kit's icon element.
- The app model still decides and the GPUI layer only draws: picking a component never moves a decision into the UI.

## Pull requests

- Keep each pull request to one change, with a description of what changed and why.
- Run `just check` (fmt + clippy) and the tests for what you touched.
- New behaviour comes with a test. A rule change comes with a fixture.
- Changes that loosen enforcement need a strong reason and will get a careful review. Changes that make it harder to bypass are very welcome.

## Reporting bugs and bypasses

- Bugs: open an issue with the bug template.
- **A way to end or get around a Block, or any security problem: don't open a public issue.** Follow [`SECURITY.md`](SECURITY.md).

## License

By contributing, you agree that your contribution is licensed under the project's [MIT License](LICENSE).
