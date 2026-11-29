# Cloister

Cross-device deep-work blocker (Rust + GPUI desktop, Kotlin Android, Supabase backend).
Read `GLOSSARY.md` and `docs/adr/` before working.

## Coding standards

See `CONTRIBUTING.md` ▸ Coding standards. Desktop UI: use gpui-kit components (`gpui_kit::component`) first and edit from there; hand-draw only what no component covers.

## Commits

Commits are authored by the repo owner only. Never add `Co-Authored-By` or other AI attribution lines to commits or PRs.

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues for drkcutie/cloister (via `gh`). See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: root `GLOSSARY.md` + `docs/adr/`. See `docs/agents/domain.md`.
