# 61 · Begin a Deep Session fullscreen, like getting ready for a run

Agreed with the owner in a grilling session (2026-12-04). It supersedes the begin dialog of doc 49
on desktop and the begin form on Android. Only the **get-ready** screen and its hand-off into
the running state are designed here; the running screen and the Depth Rating at the end are a
later design.

## Idea

Strava's record screen, translated: one fullscreen view that is mostly a picture, a row of
icons for the options, and one big round button at the bottom. Cloister's "map" is **today**:
a timeline from Workday Start to Shutdown Time with this session drawn on it as a band from
now to its end, and the dachshund sitting at "now". You see where the session lands in your
day before you commit to it. The only thing you type is the Intent.

## Platforms and "fullscreen"

- **Desktop (GPUI)**: Begin fills the whole Cloister window: no sidebar, no Today behind it.
  The window is not put into macOS fullscreen (that is the Shutdown Ritual's kind of takeover).
- **Android**: a full screen route, edge to edge.
- One layout for both, scaled to the window.

## Layout

```
  ✕                                                                     (notice line, if any)

          I will  ______________________________________                Intent, focused on open
                  What will you produce?   (or the deep Slot's label as placeholder)

   ┌─ today ─────────────────────────────────────────────────────────────────┐
   │ 9:00   ░ Slot ░        [🐕]████████████████▶|  ░ next Slot ░   │ 17:00 │   the timeline
   │                        now               ends 11:30          Shutdown  │
   └─────────────────────────────────────────────────────────────────────────┘

                       11:30          1h 30m          +1.5 Deep Hours      big figures
              Runs 20 min into "Admin".                                     one line, only on overlap

                     [⏱ 90m]     [◐ Deep]     [⊕ 2]                         icon row
                                  (  HOLD  )                                 round hold button
```

### The centre graphic follows the session being set

- **Deep Session** (default): the dachshund on its cushion, hood ready; the band in the depth
  colour, and the longer the session, the deeper the band reads (45 min light, 2 h deep).
- **Plain Block**: the dachshund awake and watching the door; the band in neutral ink with a
  lock mark, no depth colour (a plain Block doesn't count toward Deep Hours). The Intent line
  is hidden, as a plain Block has none.

### The timeline

- Spans today's Workday Start to Shutdown Time, with the Day Plan's Slots drawn faintly behind.
- The band's right edge is draggable, snapping to 5 minutes; the end time, length and
  Deep Hours figures update live. Keyboard: ←/→ moves the end 5 minutes, Shift 15 minutes.
- **Collisions are shown, never refused**: where the band overlaps the next Slot or runs past
  Shutdown Time, the overlap is hatched and named in one line ("Runs 20 min past Shutdown
  Time"). No new rule; refusing would need an ADR.

### The icon row (each opens a small sheet)

- **⏱ Length**: presets 45 / 60 / 90 / 120 and Other (minutes field). Over 4 hours, the
  "I understand this Block can't be undone" confirmation lives here.
- **◐ Kind**: Deep Session or plain Block. Changes the graphic, the band and the title read by
  screen readers ("Begin a Deep Session" / "Begin a Block").
- **⊕ Extras**: sites and apps for this Block only, with a count badge so extras are never a
  surprise.
- The **Quit-Social Block** leaves this screen and moves to Settings ▸ Blocking.

### The hold button

- Large and round, bottom centre. Hold two seconds; it fills in the depth colour (ink for a
  plain Block). No 3‑2‑1 countdown after: the hold is the countdown.
- Disabled with one line saying what's missing ("Write an Intent to begin").
- Over 4 hours without confirmation it reads "Confirm the length" and opens the ⏱ sheet.

## Entry points

The existing ones only: Today's Begin button, Up Next's "Begin a Deep Session now", and on
Android the home screen and the notification. No tray item or hotkey (a separate feature).

**From a current deep Slot**: the length is pre-filled to run until the Slot ends; the Slot's
label is the Intent's placeholder, not its text (a label like "Writing" doesn't say what the
work will produce).

## States

- **Leaving without starting**: ✕, Escape or Android back returns to Today; nothing starts.
  Intent, length, kind and extras are kept for next time; a ticked long-Block confirmation is
  not (`BeginForm::dismiss`).
- **Unreachable / refused**: one notice line across the top; the hold button disabled; the
  timeline stays visible.
- **Begun**: no cut. The screen stays fullscreen, the controls fade, the band begins filling
  from now and the dachshund plays `hood-up` (doc 56) → `deep-focus`. It ends on a fullscreen
  running view, designed later.

## Motion and accessibility

- The band glides as its length changes; the dachshund's pose crossfades when the kind changes.
- **Reduced motion**: the dachshund is a still, the band jumps, the hand-off into running is a
  crossfade.
- Every icon has a text label for screen readers and a tooltip on desktop; the hold button
  activates at once for screen readers, as `HoldToCommit` does today.

## Components (CONTRIBUTING ▸ gpui-kit components first)

- gpui-kit: `Input` (Intent, minutes, extras), `Button` / `ButtonGroup` (icon row, presets),
  `Switch` or `ButtonGroup` (kind), `Checkbox` (long-Block confirmation), popover / sheet for
  the icon sheets.
- Hand-drawn: the timeline with its draggable band, and the round hold button.
