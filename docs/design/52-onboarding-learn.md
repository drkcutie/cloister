# 52: Full-screen onboarding, the shell and the Learn stage

Design pass for #52 (made with the frontend-design skill). Agreed for now; the owner reviews it.
Reference: Wispr Flow's onboarding (stages instead of a progress bar, "do it, don't read it").
Every token below is from `desktop/crates/cloister-app/src/theme.rs`, Day palette. No new tokens.

## Point of view

Onboarding is a quiet room, not a wizard. One idea per screen, said in a serif title and shown
in a picture beside it. The memorable thing is the right-hand picture: a small, honest scene of
Cloister doing the thing (the browser failing to load *your* site, the Slot starting by itself).
Everything else stays flat and disciplined: no progress bar, no cards around text, no skip.

## Shell (every step)

```
+--------------------------------------------------------------------------------+
| Cloister            Learn ──── Set up ──── Try it                        Quit  |  top bar, S8 padding
|                     ‾‾‾‾‾                                                       |
|                                                                                |
|                      (step content: the opener, or two panes)                  |
|                                                                                |
+--------------------------------------------------------------------------------+
```

- The window covers the primary display (the display's bounds, no title bar, not movable), as
  the ritual kiosk's does, but without the kiosk lock: a normal window level, so you can leave.
  On Linux it asks for full screen once. **Quit** (quiet button, top right) and the platform's
  quit shortcut close the app. The walk is saved after every step, so reopening resumes.
- Wordmark left (`ui::wordmark`, 22). Stage strip centred: the three words in `Type::Label`,
  joined by a 32 px hairline in `line`. Current stage: `ink`, semibold, with a 2 px `depth(4)`
  rule under it. Finished stage: `ink_2` with a small tick (`ui::check_square`). Ahead: `ink_3`.
  Words only: no numbers, no percentages.
- No skip anywhere. Back is a quiet button beside Continue. The Cat-name step's "Skip" stays
  (that step is optional by design; #53).

## The opener: "What pulls you away?"

A single column, max 640 wide, left-aligned, in the upper part of the screen. Not two panes: it
is a question, and there is nothing to illustrate yet.

```
            What pulls you away?                               Type::Display
            Tick what you reach for when work gets hard.       Type::Body, ink_2
            They stay blocked in every Deep Session.

            [x] Social      instagram.com, x.com, …            rows, 64 high
            [ ] News        nytimes.com, …
            [x] Video       youtube.com, …
            [ ] Shopping    …
            [ ] Forums      reddit.com, …

            Unticked ones switch off tomorrow.                 Type::Label, ink_2 (only when one is unticked)
                                                     [Continue]
```

- Rows: each row is gpui-kit's `Checkbox` (its tick themed from the palette; the title and
  examples are its children, so the whole row is the click and keyboard target, at least
  `space::TARGET` high). The rows are one grouped list (`ui::grouped_list`, ADR 0009) on the
  page ground: `surface`, `radius::CARD`, a 1 px `line` between rows, rows inset 16 px. Title
  `Body` semibold, examples `Label` `ink_2` ("… and more"). A ticked row's ground is
  `depth(1)`, edge to edge.
- Nothing is ticked at first. Continue is disabled until one is: the Distraction List is never
  empty, and there is no skip.
- The answers decide the Distraction Lists: ticked ones are on, unticked ones are switched off.
  Switching off loosens, so it takes effect tomorrow (ADR 0001); the one Label line says so.
  The opener comes before sign-in, so the answers are kept and applied once signed in.

## Learn steps: two panes

```
+------------------------------------+-------------------------------------------+
|                                    |                                           |
|  1 of 4                 Label ink_2|   +-----------------------------------+   |
|  Distractions don't                |   |  illustrated scene                |   |
|  load.                   Display   |   |  (art colours, radius CARD)       |   |
|                                    |   |                                   |   |
|  During a Block your Distraction   |   +-----------------------------------+   |
|  Lists are blocked on every …      |                                           |
|                          Body ink_2|                                           |
|  [Back]          [Continue]        |                                           |
+------------------------------------+-------------------------------------------+
   left 44 %, text max 440, S16 inset      right 56 %, `sunk` ground, scene centred
```

- "1 of 4" is honest numbering: the four steps are a sequence.
- Text left-aligned and vertically centred in its pane.
- The right pane is an illustrated surface (ADR 0006): `art` colours and round shapes allowed
  there only. Controls keep soft corners and are never pills (ADR 0009).

The four scenes (placeholder art, flat shapes like the Cat and the Garden pieces):

1. **A site getting blocked.** A small browser window (`surface`, 1 px `line`, a tab strip and
   an address bar). The address bar shows one of *your* ticked sites, from the opener. The page
   says "This site can't be reached" in `ink_2`, with a `depth(4)` tick: "Blocked by Cloister".
2. **A deep Slot starting itself.** A Day Plan column with three Slots (08:30, 09:00, 11:00).
   The 09:00 Slot is a `depth(4)` band with `on_deep` text "Deep Session starting", the others
   `surface`. A `Type::Figure(28.)` clock reads 09:00.
3. **The Shutdown Ritual closing work tools.** Night colours inside the scene only: three
   work-tool tiles (Mail, Chat, Code), dimmed, a lamp (`art.flame`) and "Shutdown complete" in
   the serif.
4. **Your Garden growing.** Garden pieces (the existing piece art) on `art.stone`, and the Cat
   beside them (`cat::figure`).

Copy (titles `Display`, bodies `Body`; the strings live in the app model, `LEARN`):

1. Distractions don't load. / During a Block your Distraction Lists are blocked on every
   Device. Your browser says it can't reach the site. That's Cloister working.
2. Deep Slots start themselves. / Plan your day in Slots. When a deep Slot comes up, its Deep
   Session begins on its own. Nothing to press, nothing to talk yourself out of.
3. Work ends at Shutdown Time. / The Shutdown Ritual takes the screen: Loose Ends, tomorrow's
   plan, then "Shutdown complete". Work tools stay closed until Workday Start.
4. Your Garden grows. / Every Deep Hour adds a piece to your Garden, and nothing ever takes one
   out. Your Cat lives there, and it never minds a bad day.

## Motion

One moment per screen: the step's content fades in (`motion::FADE`, `ui::fade_in`) when the
step changes. Nothing else moves for show.

## States

- Opener: none ticked (Continue disabled), some ticked (the "switch off tomorrow" line shows),
  all ticked.
- Stage strip: each stage current, finished or ahead.
- Set up and Try it keep today's screens, inside the new shell, until #53 and #54 redesign them.
