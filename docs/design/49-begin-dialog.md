# 49 · Begin a Deep Session in a dialog over Today

> **Superseded** by [61 · Begin fullscreen](61-begin-fullscreen.md) (2026-12-04).

Design pass for #49 (spec #42), made with the frontend-design skill. Agreed for now; the owner
reviews it afterwards. It stays inside Cloister's identity (`theme.rs`) and Today's page (#48):
the depth ramp, EB Garamond for display, Source Sans 3 for what you operate, Source Code Pro for
figures, square controls (2 px), tone and a line instead of shadows.

## Idea

Beginning is one sentence you finish: **"I will ___ for 90 minutes."** The dialog is a small
sheet of paper laid over Today: the Intent is the headline you write, set large in the Intent
face on a single ink rule, and everything else is quiet and below it. The memorable thing is
that the first keystroke lands in the Intent; nothing else competes for the eye. The commit
stays the existing hold-to-begin (two seconds), the one place depth colour fills.

## Layout (gpui-kit `Dialog`, 560 px wide, 10 % from the top, `ground` surface, 4 px radius)

```
  Begin a Deep Session                                    Display 32/36 serif  [x]

  ____________________________________________            Intent face on an ink rule
  What will you produce?                                  Label ink_3

  [45m] [60m] [90m] [120m] [Other]                        ButtonGroup, outline; selected = depth(4)
        Other: [  75 ] minutes                            only when Other is chosen
  [ ] Over 4 hours. I understand this Block can't be undone.   only when long (Checkbox)

  (o) Counts as deep work                                 Switch; its line in ink_3 explains

  More  · 2 sites                                         link Button; summary in ink_3
    ┌ Sites and apps for this Block only  [ example.com ][Add site][Add app]
    │ steam.com Remove · Discord Remove
    └ Quit-Social Block (30 days)  [Start a Quit-Social Block] -> its confirmation

  ─────────────────────────────────────────────
  Ends 11:30 · 1.5 Deep Hours after       [   Hold to begin   ]   Figure 14 + the hold button
  Write an Intent to begin.                                  Label ink_3: what's missing
```

- Title follows the switch: "Begin a Deep Session" / "Begin a Block". With the switch off the
  Intent is hidden (a plain Block has none).
- Length: the four presets and **Other**, one gpui-kit `ButtonGroup` (outline, the selected one
  in the primary colour). Other reveals the minutes field, focused, under the group.
- The long-Block confirmation is gpui-kit's `Checkbox`, shown only over 4 hours, as before.
- **More** is a gpui-kit `Collapsible` behind a link `Button`. Closed, it says what it holds
  ("2 sites, 1 app") so extras are never hidden by surprise; it opens on its own when there are
  extras. Inside: the extras field (gpui-kit `Input`, outline `Button`s "Add site" / "Add app",
  each extra with a "Remove" link) and the Quit-Social Block with its existing two-step
  confirmation ("30 days. Can't be undone." then "Begin the Quit-Social Block" / "Not now"), or
  "Running. Ends ..." while one runs.
- Footer: the summary as one line of figures (Ends, Deep Hours after), the missing-thing line,
  and the hold-to-begin button (hand-drawn, as before: no component fills over two seconds).
- The Depth Rating card is not repeated here; Today shows it under its warning.

## States

- **Opening**: "Begin a Deep Session" on Today opens it; the Intent is focused.
- **Closing without starting**: Escape, the close button, or a click on the backdrop. Nothing
  starts; the Intent, length and extras are kept for next time, but a ticked long-Block
  confirmation is not (`BeginForm::dismiss`).
- **Begun**: the hold completes, the Block starts, the dialog closes and the running Deep
  Session takes over Today. The Cat settles.
- **Unreachable / refused**: the service notice and any refusal show at the top of the dialog
  as `ui::notice`, and Hold to begin is disabled.
- Enter in the dialog never closes it: on the hold button it holds, as Space does.

## Motion

- gpui-kit's `Fade` entrance (no slide), the backdrop dimmed by the theme overlay. Reduced
  motion shows it at once. More opens with the Collapsible's measured reveal.
- The hold fill sinks over two seconds, linear, as before. Hovering it perks the Cat up.

## Components (CONTRIBUTING ▸ gpui-kit components first)

- gpui-kit: `Dialog` (window dialog layer: Escape, backdrop, focus trap), `Button` / `ButtonGroup`
  (presets, Other, More, Add, Remove, Quit-Social), `Switch` (counts as deep work), `Checkbox`
  (long-Block confirmation), `Input` (Intent, minutes, extras), `Collapsible` (More).
- Hand-drawn: the hold-to-begin button only, because its two-second sinking fill is the commit
  rule (no component press-and-hold exists).
