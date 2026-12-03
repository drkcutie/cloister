# The Daily Target is a Device preference, not a rule

Today's graph measures the day against a **Daily Target**: the Deep Hours you aim for in one
day, 4 to 8 whole hours (default 4). It is kept per Device in a small JSON file, like the
graph's period and the 12/24-hour clock, and is never sent to the backend.

It only changes what the graph draws: the bar's length, where its target mark sits, the
celebration when today's Deep Hours reach it, and the brass mark on past days that met it. It
blocks nothing, unlocks nothing, and no Receipt, Streak, Verdict or Garden growth depends on
it. The weekly target stays the one Deep Hours number with rules (raising applies now,
lowering next week, ADR 0004).

## Why

- **It isn't an Unbreakable Rule.** ADR 0004 puts rules in the backend so no Device can cheat
  them. Nothing can be cheated with a number that only decides when a bar lights up.
- **It ships without a migration.** A synced setting needs a column, a command, the three
  engines (SQL, Rust, Kotlin), fixtures and the mirror. That cost buys nothing until another
  feature depends on the value.
- **Raising and lowering are both harmless,** so it needs none of the weekly target's delays.

## Considered options

- **A synced account setting with the weekly target's rules.** Rejected for now: the cost
  above, for a value nothing else reads. Revisit if a Receipt, nudge or Friend ever shows it.
- **Derived from the weekly target** (target ÷ Workdays). Rejected: people plan uneven weeks,
  and the owner asked for a number people set themselves.

## Consequences

- Two Devices can show different targets until each is set; the default (4h) keeps a new
  Device sensible.
- Moving it to the backend later is a migration of one value per Device into the account,
  with the Device file as the fallback while it lands.
