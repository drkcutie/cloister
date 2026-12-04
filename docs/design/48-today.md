# 48 · Today shows the day

Design pass for #48 (spec #42), made with the frontend-design skill. Agreed for now; the owner
reviews it afterwards. It stays inside Cloister's identity (`theme.rs`) and the sidebar of #47:
the depth ramp, brass for records, EB Garamond for display, Source Sans 3 for what you operate,
Source Code Pro for figures, square controls (2 px), tone and a line instead of shadows.

## Idea

Today is a page you read in two seconds: the date, the day drawn as one line, and what's left.
**The day line** is the one memorable element: a single 8 px band from Workday Start to
Shutdown Time, with each Slot laid on it (deep Slots in `depth(4)`, other Slots in `line`), and
a 2 px `accent` tick for now. Everything else is quiet text. No cards for figures, no rings, no
percentages, no gauges.

## Layout (content column, max 760 px, left-aligned, `S12` side padding, 44 px top)

```
  Monday 5 January                                   Display 48/52, serif
  Shutdown Time in 2h 15m, at 17:00.  ·  Streak 4    Body ink_2; streak Label ink_3

  [warning]   only when something is wrong            ui::notice, one per warning

  ├──────■■■■■■■■■──────■■■────────|───────────────┤  the day line (8 px, sunk)
  09:00                                        17:00  Figure 12, ink_3

  1.5  of 3 Deep Hours planned today                  Figure 32 + Body ink_2
  6    of 15 this week                                Figure 20 + Body ink_2

  Today's plan                          Edit plan     Heading; quiet underlined link
  ─────────────────────────────────────────────────
  09:00 – 11:00   Draft the methods section   Deep    Figure 14 / Body / tag
                  Starts its Deep Session at 09:00 on its own.   Label ink_3
  11:00 – 12:00   Email                                ink_2
  ...

  [ Begin a Deep Session ]                            the one primary button (depth(4))
```

- Rows: 48 px min height, 1 px `line` between them. A deep Slot carries the brass-less
  "Deep" tag (as on the Day Plan editor) and its line "Starts its Deep Session at HH:MM on its
  own." so it's plain that nothing needs pressing. A Slot that is under way reads "Under way";
  a past one is drawn in `ink_3` with "Done".
- The two figures are the record of the day, set in Source Code Pro so digits don't shift.
  "of 3 Deep Hours planned today" uses Planned Deep Minutes; "none planned" when there are none.
- The Streak is a Label in `ink_3` beside the Shutdown line, shown only from 1 (never "0").
- "Begin a Deep Session" opens the existing Begin form in place for now (#49 turns it into a
  dialog over Today).

## States

- **Empty** (no saved plan and no Schedule draft): the day line is drawn empty, and in place
  of the rows the Dachshund's `curious` clip (ADR 0011: it tilts their head once as it
  arrives, and again under the pointer; reduce-motion shows the still), the question "What
  matters today?" in the serif, and a muted line "Plan a deep Slot, and Biscuit will keep you
  company." with their name. No button of its own: Up next's "Plan today" opens the editor.
- **Editing**: "Edit plan" / "Plan today" open the Day Plan editor (timeline, Today/Tomorrow,
  the ratchet's notices) in the content column, with "Back to Today" above it. Its rules are
  unchanged: a started deep Slot can't change; Planned Deep Minutes only go up.
- **After Shutdown Time** (Evening Lockdown, Rest Days; Night theme): "Evening Lockdown" or the Rest Day tag, "The workday has ended.", the next Workday Start,
  then **"Tomorrow's plan"** (or "Monday's plan") read-only: the same rows, no edit link, no
  Begin. Under it, while the ritual is due, the link "Begin the Shutdown Ritual"; once done, a
  brass "Shutdown complete." line. No plan yet: the same dog asking "What matters tomorrow?"
  (or "on Monday?"), over "Nothing is planned for Tue 6 Jan yet. It's written in the Shutdown
  Ritual."
- **Warnings** (each a `ui::notice`, what-is-so, never alarming red): the service isn't
  running; a Depth Rating is owed (the rating card itself follows, so it can be given here);
  this Device is offline. None when nothing is wrong.
- **Running Deep Session**: takes over Today as before. Its "Day Plan" link becomes
  "Today's plan" and opens the editor; "Back to Today" returns to the session.

## Motion

- The page fades in with the existing 240 ms `motion::FADE`. Nothing else moves but the empty
  plan's dog (its one 2.7 s `curious` play, see States): the now tick steps with the one-second
  tick, without animation.

- **Before Workday Start** (Evening Lockdown in the morning): today's plan, read-only until
  the workday begins.

## Components (CONTRIBUTING ▸ gpui-kit components first)

- "Begin a Deep Session" is gpui-kit's `Button` (primary); "Plan today" is `Button` (outline),
  in Up next only;
  "Edit plan", "Back to Today" and "Begin the Shutdown Ritual" are `Button` (link). They take
  Cloister's look from `theme.rs`, which sets gpui-kit's primary (`depth(4)`, `depth(5)` on
  hover, `on_deep` text) and link colours (#50 did this; Today uses it as is).
- Hand-drawn, because no component covers them: **the day line** (a proportional band of Slots
  with a now tick; gpui-kit's progress bar has a single fill), the Slot rows (plain text on a
  line, too light for a table or list component), the Deep tag (the same as the editor's), and
  nothing else. The warnings reuse `ui::notice`, and the Depth Rating card is the existing one.
- Later passes could move the Slot rows to gpui-kit's description list and the tag to its `Tag`.

## Sidebar

- The Day Plan entry and its `calendar-check` icon go: Today, Schedule (#50), Weekly Review,
  Garden, Cloister, Settings. The Cat (#51) keeps company at the bottom of the sidebar, so
  Today draws no Cat of its own; it perks up when Begin is hovered.
