# 60 · The Deep Hours graph

The Deep Hours tile on Today (desktop) and the Scoreboard (Android), redesigned over six rounds
of prototypes in this folder (`round-1.html` … `round-5.html`, then `index.html`, round 6).
Spec: #69. The Daily Target it measures against: `GLOSSARY.md`, ADR 0012.

## Decided

- **Four tabs, Today first:** Today, Week, Month, Year. The tab chosen is kept per Device.
- **Today** is not a tally. A large `Xh MMm` figure, one line saying how far the day is from
  the Daily Target (or when it was met and how much more since), and a bar of one segment per
  hour up to the target or past it, with hour labels and "Nh target" under it. Hours past the
  target fill in brass.
- **Ignition** (round 6's pick): when the target is met while Today is on screen, a band of
  light runs along the bar once, the line turns brass italic, and the `goal-met` dachshund
  arrives and hops (doc 56, ADR 0011). The dog appears only once the target is met. Opening
  the app on a day already met shows it met and still.
- **Week, Month, Year** are tally rows: a day, a week (from its first day in the month) or a
  month per row, its hours as tally marks (four strokes and a brass fifth across them, a half
  stroke for half an hour or more), a brass dot on a day that met the Daily Target, today's
  row tinted. Month and Year rows say on how many days the target was met.
- No pills and no GitHub-style squares (the round-1 complaint), no percentages, no streak.

## Departures from the prototype

- The prototype's always-running sheen on the bar is dropped: Today moves when something
  arrives or changes, once, then is still (doc 59).
- Its coloured glow shadow became a 3 px lift: shadows stay tokens (ADR 0009).

## Hand-drawn on desktop

The tabs are gpui-kit's `TabBar` and the Settings control is a `ButtonGroup`. No component
covers the rest, so it is drawn in `screens/today/graph.rs`: the hour bar and its labels, the
embers (a canvas of 40 fixed dots), and the tally marks (canvas strokes).
