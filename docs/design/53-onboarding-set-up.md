# 53: Onboarding's Set up stage, two panes and a live ✓ for the Service

Design pass for #53 (made with the frontend-design skill). Agreed for now; the owner reviews it.
It continues `docs/design/52-onboarding-learn.md`: same shell, same two panes, same tokens from
`desktop/crates/cloister-app/src/theme.rs` (Day palette). No new tokens.

## Point of view

In Learn the right pane is a picture of Cloister working. In Set up it becomes a **mirror**: it
draws what you are setting, live, as you set it. Type a Workday Start and the week on the right
moves; type a name and the Cat is called it. The one memorable moment of the stage is the
Service's ✓: a square that fills and ticks itself the moment the Service answers, with nothing
to press. Everything else stays as quiet as Learn.

## Layout (every Set up step)

```
+------------------------------------+-------------------------------------------+
|                                    |                                           |
|  2 of 4                 Label ink_2|                                           |
|  Blocks hold when the              |          the mirror (right pane)          |
|  app is closed.          Display   |          `sunk` ground, centred           |
|                                    |                                           |
|  A small background service …      |                                           |
|                          Body ink_2|                                           |
|  (the step's controls)             |                                           |
|  (notice, when there is one)       |                                           |
|  [Back]          [Continue]        |                                           |
+------------------------------------+-------------------------------------------+
   left 44 %, text max 440, S16 inset      right 56 %, S8 padding
```

- "n of 4" counts the Set up steps (Sign-in, Service, Workdays, your Cat): a real sequence, so
  numbered like Learn's "n of 4". The number comes from the app model (`OnboardingStep::number`).
- Title `Type::Display`, body `Type::Body` in `ink_2`, controls under the body with `S6` gaps.
  Fields keep today's underlined gpui-kit `Input` (no box). Left-aligned throughout.
- Buttons are gpui-kit `Button`s, styled to Cloister: primary is a `p.accent` fill with
  `on_deep` text, hover `depth(3)`; quiet is a 1 px `ink_3` outline, hover border `depth(3)`.
  Both `space::TARGET` high, `radius::CONTROL`. Disabled primary: `sunk` fill, `ink_3` text.
  Quiet hover is the `sunk` ground (gpui-kit's custom variant tints the ground, not the line).
  While the administrator prompt is open the Install button reads "Installing" and can't be
  pressed (not gpui-kit's `loading` spinner: its icon isn't served, see below).
- The Workday toggles are gpui-kit `Button`s too (a toggle row): on is `depth(1)` ground with a
  `depth(4)` line, off is a 1 px `line` outline.
- No skip, and no "check again". Continue only appears where a step needs one.

## The four steps

1. **Sign-in.** "One account, every Device." Email field, "Send sign-in email", "Continue with
   Google", then the 6-digit code once sent. There is no Continue: signing in moves on by itself.
   (A build without a backend says so in a notice, and Continue goes on.)
   *Mirror:* two Devices side by side, a laptop (surface, 1 px `line`, 280 x 180) and a phone
   (96 x 180), each with the same `depth(4)` band reading "Block · 25 min" in `on_deep`, joined
   by a hairline in `line`. Under them in `Label ink_2`: "This computer" and "Your phone".

2. **The Service.** "Blocks hold when the app is closed." Body names the one administrator
   prompt for this OS. One button: "Install the Service" ("Installing" while the prompt is
   open). No Continue and no "Not now": the step advances by itself. (Back on a step already
   ticked shows the ✓ and a Continue.)
   *Mirror (the memorable thing):* a 96 px square, centred.
   - Watching: 2 px `ink_3` outline, empty; under it `Label ink_2` "Waiting for the Service".
   - Installing: same square, `Label` "Installing. Answer the administrator prompt."
   - Running: the square fills `depth(4)` and a ✓ in `on_deep` (`Type::Figure(56.)`) fades in
     (`motion::FADE`); under it `Heading ink` "The Service is running". The ✓ holds for a beat
     (900 ms) so it is seen, then the walk moves to Workdays.
   The app asks the Service every second (`ServiceWatch::EVERY`), from the moment the step is
   shown, so a Service installed by hand or in a terminal ticks too.

3. **Workdays.** "When work happens, and when it stops." Seven day toggles, Workday Start and
   Shutdown Time fields, and the model's summary line ("Mon to Fri, 09:00 to 17:00. Evening
   Lockdown starts at 17:00.") in `ink_2`. Continue saves; a bad time is a calm notice.
   *Mirror:* the week as seven columns (`surface`, 1 px `line`, 44 wide, 240 high, gaps `S2`),
   day names in `Label` above. The day runs 06:00 to 24:00 top to bottom. On a Workday, work
   is a `depth(2)` block from Workday Start to Shutdown Time and Evening Lockdown below it is
   `depth(5)`; a Rest Day is all `depth(5)` with "Rest" in `on_deep`. It redraws on every key.

4. **Your Cat.** "Name your Cat." Optional: Continue reads "Skip" while the field is empty.
   *Mirror:* the Cat (`cat::figure`, 160) on the art cushion, the typed name under it in
   `Type::Title`, or "Unnamed, for now" in `Title ink_3`. Illustrated surface (ADR 0006).

## Hand-drawn, and why

The mirrors are illustrations (ADR 0006 surfaces): the Devices, the Service square, the week and
the Cat are pictures, and no gpui-kit component draws them. The ✓ is a glyph in the square
rather than gpui-kit's `Checkbox`: it is a status you watch, not a control you press, and the
app's asset source serves only the vendored Phosphor icons, so gpui-kit's own check and
spinner icons would not load.

## Motion

As in Learn: each step's content fades in (`ui::fade_in`) when the step changes. The one extra
moment is the ✓ fading in when the Service answers. Nothing else moves.

## States

- Sign-in: no backend (notice + Continue), email empty (send disabled), sent (code field).
- Service: watching, installing, install refused (calm notice, still watching), running (✓).
- Workdays: valid, invalid time / no Workday (notice on Continue), Rest Days in the mirror.
- Cat: empty ("Skip", "Unnamed, for now"), named ("Continue", the name under the Cat).
