<p align="center">
  <img src="desktop/crates/cloister-app/assets/logo/app-icon-512.png" width="104" height="104" alt="Cloister app icon">
</p>

<h1 align="center">Cloister</h1>

<p align="center">
  <strong>The deep-work blocker you can audit.</strong><br>
  Focus is unavoidable during the day. Rest is unavoidable after it.
</p>

<p align="center">
  <a href="https://github.com/drkcutie/cloister/actions/workflows/rust.yml"><img src="https://github.com/drkcutie/cloister/actions/workflows/rust.yml/badge.svg" alt="Rust CI"></a>
  <a href="https://github.com/drkcutie/cloister/actions/workflows/android.yml"><img src="https://github.com/drkcutie/cloister/actions/workflows/android.yml/badge.svg" alt="Android CI"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux%20%C2%B7%20Android-2b3a38" alt="Platforms: macOS, Windows, Linux, Android">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2b3a38" alt="MIT License"></a>
</p>

<p align="center">
  <img src="docs/images/app-begin.png" width="840" alt="The Cloister desktop app: beginning a 90-minute Deep Session with the Intent “Draft the methods section, start to finish.”">
</p>

---

Cloister makes focused work unavoidable during the day, and once the day ends it makes not working unavoidable too. It's built on Cal Newport's *Deep Work* and runs on macOS, Windows, Linux and Android.

A blocker needs a lot of trust: a root service, a DNS filter, firewall rules, an Android VPN and accessibility access. Cloister's code is all here, so you don't have to take our word for what it does with them.

> **Status: alpha.** The rules engine, the enforcement service on all three desktops, the desktop app, the Android app and Supabase sync all work and are tested. There are no signed release builds yet. Until there are, build from source (below).

## What it does

- **Deep Sessions.** Before you start, you write an Intent: what this stretch of work will produce. Distracting sites and apps are then blocked on every Device until the timer ends. There's no stop button, and quitting the app, deleting it or rebooting doesn't end the block. Strictness is on a par with [SelfControl](https://selfcontrolapp.com/). When it ends, you give a Depth Rating, and the time adds to your weekly **Deep Hours**.
- **Blocked by default.** The built-in Distraction List covers social media, news, video, shopping and forums. Blocking applies to whole domains, including subdomains, and to desktop and Android apps.
- **Day Plan.** Each evening you divide tomorrow into Slots. Deep Slots automatically become Deep Sessions. You can move them during the day, but the day's planned deep minutes can only go up.
- **Shutdown Ritual.** At Shutdown Time an unskippable full-screen ritual takes over every Device: capture Loose Ends, review today, plan tomorrow, then type *"Shutdown complete"*. You get one 30-minute delay per week.
- **Evening Lockdown and Rest Days.** After Shutdown Time, and on non-workdays, your work tools (chat, email, code hosting) are blocked as well. Rest is enforced too.
- **Quit-Social Block.** A 30-day experiment in going without social media.
- **Weekly Review.** Part of the last ritual of each week: Deep Hours against target, depth trend, missed rituals, delays used, and breaches.
- **Tighten now, loosen tomorrow.** Any change that makes a rule stricter applies immediately. Any change that loosens one waits until the next day.

## Platforms

| Platform | Stack | Enforcement |
| --- | --- | --- |
| macOS, Windows, Linux | Rust + [GPUI](https://www.gpui.rs/) | Root service: local DNS filter, firewall, app blocker, kiosk-mode ritual window |
| Android | Kotlin + Jetpack Compose | VPN DNS filter, accessibility-based app blocker, lock overlay, optional Device Owner *Hardcore Mode* |
| Sync | Supabase | Postgres enforces the rules on the server; Devices keep enforcing offline |

## Try it (safely)

The dry-run service runs the real DNS filter on a high port and never touches your system DNS, firewall or hosts file.

```sh
# needs Rust (rustup), just, and on macOS full Xcode for GPUI's Metal shaders
just dev        # dry-run service + desktop app
just test       # Rust tests
just            # every shortcut
```

Android, the backend and real installs are covered in [`android/README.md`](android/README.md), [`backend/README.md`](backend/README.md) and [`desktop/README.md`](desktop/README.md).

## Repository layout

| Path | Contents |
| --- | --- |
| `desktop/` | Rust workspace crates: rules engine, enforcement service, desktop app, sync, CLI. See [`desktop/README.md`](desktop/README.md). |
| `android/` | Kotlin app: rules engine, sync, VPN, app blocker. See [`android/README.md`](android/README.md). |
| `backend/` | Supabase project: schema, row-level security, the rules as triggers. See [`backend/README.md`](backend/README.md). |
| `fixtures/rules/` | Shared JSON rule scenarios run by every rules engine. See [`fixtures/README.md`](fixtures/README.md). |
| `shared/` | Data shared by every platform, such as the built-in Blocklists. |
| `assets/` | Master art: the logo and the dachshund's animations. How they're made: [`assets/dachshund/README.md`](assets/dachshund/README.md). |
| `scripts/` | Install scripts and root-only smoke tests. |

## Contributing

Contributions are welcome. Start with [`CONTRIBUTING.md`](CONTRIBUTING.md). The easiest first contribution is a Blocklist change in [`shared/blocklists.json`](shared/blocklists.json); no Rust or Kotlin is needed.

- [`GLOSSARY.md`](GLOSSARY.md): the project's vocabulary. Please use these terms.
- [`docs/adr/`](docs/adr/): architecture decisions and the reasoning behind them.
- Found a way to bypass a Block, or a security problem? See [`SECURITY.md`](SECURITY.md) and report it privately.

## Supporting Cloister

Cloister is free and open source, and it always will be: you can build it and self-host the backend yourself. Signed, auto-updating builds and a hosted sync service are planned as the paid way to use it, and that pays for the project. Until then, you can [sponsor the project on GitHub](https://github.com/sponsors/drkcutie).

## License

The code is under the [MIT License](LICENSE). The name "Cloister" and its logo aren't covered by that license; see [`TRADEMARKS.md`](TRADEMARKS.md) if you plan to distribute a fork.
