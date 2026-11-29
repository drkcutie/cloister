# 54: Onboarding's Try it stage, a 1-minute Block and "Well done!"

Design pass for #54 (made with the frontend-design skill). Agreed for now; the owner reviews it.
It finishes the walk begun in `docs/design/52-onboarding-learn.md` and
`docs/design/53-onboarding-set-up.md`: same shell, same two panes, same tokens from
`desktop/crates/cloister-app/src/theme.rs` (Day palette). No new tokens.

## Point of view

Learn showed a picture of a site failing to load. Try it makes that picture true. The right
pane is the same browser window as Learn's first scene, but live: its address bar holds the
site that really just opened in your browser, and the "Blocked by Cloister" square stays an
empty outline until the enforcer says the domain is filtered, then fills and ticks. One
memorable moment, the ✓, as in the Service step; everything else stays quiet. The walk ends on
a reward, not a form: "Well done!" and the Cat waking.

## Layout

The two panes of Set up (left 44 %, text max 440, `S16` inset; right 56 %, `sunk` ground).
Try it is one step with three states; no "n of m" (it is not a sequence).

```
+------------------------------------+-------------------------------------------+
|  See it work.            Display   |   +-----------------------------------+   |
|                                    |   | ● ● ●  [ x.com                  ] |   |
|  Start a 1-minute Block. …  Body   |   |▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀░░░░░░░| <- the minute (gpui-kit Progress)
|                                    |   |                                   |   |
|  [Back]   [Start a 1-minute Block] |   |   This site can't be reached       |   |
|                                    |   |   [✓] Blocked by Cloister          |   |
+------------------------------------+-------------------------------------------+
```

### 1. Ready

- Title "See it work." Body: "Start a 1-minute Block. It isn't a Deep Session, and it holds
  on every Device. Cloister then opens x.com in your browser. Like every Block, it can't be
  cancelled, so it runs the whole minute."
- Back (quiet) to the Cat's name, and the primary "Start a 1-minute Block" (gpui-kit
  `Button` via `onboarding/controls.rs`). The Cat in the corner is not shown here.
- *Picture:* the browser window, address bar showing the site, page empty (`surface`), no
  square yet: nothing has happened.

### 2. Blocking (the minute)

- Title "x.com is blocked." Body: "Your browser says it can't reach x.com. That's Cloister."
  When another Device is signed in, a second paragraph in `ink_2`: "It's blocked on your phone
  for the minute too." (the other Device's name when there is exactly one, "your other
  Devices" for more). Never shown when this is the only Device.
- Under the body, `Type::Label ink_2`: "The Block ends in 0:42." Until the enforcer confirms:
  "Waiting for Cloister to block x.com."
- No Back, no Continue, no cancel: the Block can't be cancelled. Quit (top bar) still quits;
  the Block keeps running, and reopening resumes here (the Block's id is in the journal).
- *Picture:* the page reads "This site can't be reached" in `ink_2`. Beside "Blocked by
  Cloister" a 28 px square: 2 px `ink_3` outline while waiting, then `depth(4)` with a ✓ in
  `on_deep` fading in (`ui::fade_in`, `motion::FADE`). Under the browser chrome a gpui-kit
  `Progress` in `depth(4)` drains over the minute: the one honest gauge on the screen.
- The site opens in your default browser (`cx.open_url`) the moment the enforcer confirms the
  domain is filtered, not before: a page opened a second early could load from the network
  and spoil the point.

### 3. Well done!

- When the Block's end passes (server time), the left pane becomes: title "Well done!", body
  "That was a Block. Your Cat woke up for it. Next, plan your day from Today." and one primary
  button, "Open Today", which finishes onboarding and opens the main window on Today. No Back.
- *Picture:* the Cat (`cat::companion`, 160 px) on its cushion, given the waking reaction
  (`CatEvent::DeepSessionEnded`): it wakes and stretches (`motion::CAT_WAKE`), holds the pose,
  then settles. Its name under it in `Type::Title` when it has one. Reduce-motion: a still
  waking pose.
- The Try it stage in the strip reads current until "Open Today".

## Copy rules

All strings come from the app model (`TryIt::words`). Site names are the domain as ticked
(`OpenerForm::example_site`), e.g. "x.com".

## Hand-drawn, and why

The browser window and the Cat are illustrations (ADR 0006 surfaces) that no gpui-kit
component draws. The ✓ is a glyph in a square rather than gpui-kit's `Checkbox`: it is a
status you watch, not a control, and gpui-kit's own check icon is not served by the app's
asset source. The minute is a gpui-kit `Progress`.

## Motion

The step's words fade in when the state changes (`ui::fade_in`). The ✓ fades in. The Cat
wakes. Nothing else moves.

## States

- Ready; starting refused (calm notice, e.g. the Service isn't answering; stays Ready).
- Blocking: waiting for the enforcer, confirmed (✓); alone or with other Devices.
- Well done.
