# 51 · The Cat on every screen: small motion and reactions

> Partly superseded by [56](56-dachshund-mascot.md): the companion is the logo's dachshund, its
> parts may rotate, it has an outline, and Away is the folded cloak.

Design pass for #51 (spec #42), made with the frontend-design skill. Agreed for now; the owner
reviews it afterwards. It stays inside Cloister's identity (`theme.rs`): flat shapes in the
`Palette::art` tokens (`fur`, `fur_shade`, `cushion`, eyes in `ink`), round allowed because the
Cat is an illustration (ADR 0006), no shadows, no outlines.

## Idea

The Cat is the one living thing in a disciplined interface, so its motion is **small and
slow**: you notice it out of the corner of your eye, never as a performance. It moves by
**shifting and resizing flat parts**, never by rotating or bouncing: a breath lifts the back a
pixel or two, a blink is the eyes going to a line, a tail flick is the tail lifting and
dropping. Reactions are short **tweens between poses**: the same parts glide from one pose's
layout to the next, so every reaction reads as the same animal changing position, not a new
picture swapped in.

It never reacts to anything negative (ADR 0006). It answers what you do: you reach for a main
button, you Begin, you finish, you close the day.

## The rig (placeholder art, layered)

A 96 × 96 box, scaled to the size it's drawn at. Every pose is the same eight layers, drawn
back to front, each a rectangle (round where the art is round):

| Layer      | Token       | Notes                                           |
|------------|-------------|-------------------------------------------------|
| cushion    | `cushion`   | only shown in sleeping poses and Away           |
| tail       | `fur_shade` | flicks                                          |
| body       | `fur`       | breathes                                        |
| head       | `fur`       | rises when it perks up                          |
| ear L, R   | `fur`       | grow taller when it perks up                    |
| eye L, R   | `ink`       | 4 px open, 2 px half-shut, 2 px wide closed     |

A pose is a `Rig`: one rectangle (and opacity) per layer. Away hides the Cat's layers (opacity
0) and shows the cushion with paw marks. The commissioned art (#25) replaces how each layer is
drawn, keeping the layers and their boxes, so the motion doesn't change.

## Components

Per the coding standard (UI starts from `gpui_kit::component`), the Cat itself is hand-drawn
illustration: no component covers it, so its parts are plain positioned `div`s. It adds no
controls of its own. The main buttons it watches are the existing ones; it only listens to
their hover. If the Cat ever gets a control (a tooltip with its name, say), it uses the
gpui-kit component for it.

## Where it sits

- **Sidebar** (every sidebar screen): its own slot at the very bottom, after the `flex_1`
  spacer and the sync status line, left-aligned with the entries (`S3` in), **56 px**. It sits
  on the sidebar's `sunk` ground with no frame or card. Its resting pose is the one the backend
  worked out (the Garden scene): idle, calm, asleep, or away (an empty cushion after a Fell Off
  day). A screen reader hears its description ("Pumpkin is wandering the Garden.").
- **Full-screen places position it themselves**, as now: the running Deep Session (72 px,
  bottom right), the celebration layer (96 px), the kiosk, onboarding, the Depth Rating.

## Idle motion (never stops, unless reduce-motion)

One loop of 12.6 s (three breaths), so the beats never line up mechanically:

- **Breath** (every pose but Away): the body rises 1.5 units and settles, a sine over 4.2 s
  (`motion::BREATH`). The head follows half as far.
- **Blink** (awake poses only): eyes close to a line for 160 ms, twice per loop, at 3.1 s and
  9.8 s; a double blink would read as nervous, so never two close together.
- **Tail flick** (awake poses only): the tail lifts 6 units and drops over 600 ms at 6.4 s, an
  ease-out up, ease-in down.

Asleep (including all of a Deep Session) only breathes.

## Reactions

| Event                          | Reaction           | Motion                                                        | Ends in        |
|--------------------------------|--------------------|---------------------------------------------------------------|----------------|
| Hover Begin, Save, Continue    | perks up, looks    | head up 3, ears up 4, eyes 2 units toward the button, 180 ms ease-out; held while hovered, back on leave | its resting pose |
| Begin pressed                  | settles to sleep   | head lowers into the body, body lies down, eyes close, 900 ms ease-in-out | asleep in the corner |
| A Deep Session ends            | wakes and stretches| from asleep it stretches long and low (a key pose halfway), then stands up, 1400 ms | waking (up, coming over); back to its resting pose after 8 s |
| Shutdown complete              | curls up           | lowers and curls onto the cushion, 1100 ms ease-out            | curled up      |
| Fell Off, a Breach             | nothing            | —                                                             | unchanged      |
| Anything during a Deep Session | nothing            | it stays asleep (a settle already under way finishes)          | asleep         |

- Perking up only happens while it's awake: a sleeping or away Cat isn't disturbed by a hover.
- Main buttons are to the Cat's right in the sidebar, so it looks right; in onboarding the
  Continue button is below and to the right, so it looks right too.
- The waking reaction plays in the celebration layer, while the Garden piece settles in beside
  it (#54 uses the same reaction for onboarding's "Well done!").

## Reduce-motion

A still pose: no breathing, no blinks, no tail. Hovering does nothing. Begin, a session
ending and Shutdown complete still change which pose shows (asleep, waking, curled up), with no
tween. This follows the existing re-read of the system setting (`cat::reduce_motion`).

## Tokens

- The idle loop and glides run as one GPUI animation (`repeat_synced`, capped at 30 fps), so a
  still Cat costs nothing and a moving one stays cheap.
- Durations go in `theme::motion`: `CAT_IDLE` (12.6 s loop), `CAT_PERK` (180 ms),
  `CAT_SETTLE` (900 ms), `CAT_WAKE` (1400 ms), `CAT_CURL` (1100 ms). `BREATH` stays 4.2 s.
- Colours: `Palette::art` only; eyes `ink`. Day and Night already blend.

## States

- Night: the Night `art` tokens; same motion.
- Not signed in: the sidebar Cat is an unnamed "Your Cat", idle.
