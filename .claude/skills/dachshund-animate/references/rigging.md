# Rigging the layers in Blender: what `curious` taught

`scripts/rig.py` builds everything from the layers and a rig file ([rig-file.md](rig-file.md);
`curious` is [rig-curious.json](rig-curious.json)), so every fix below is a change to the rig
file (or the cut, or a general option in the script), never a hand edit in Blender.

## The set-up

- **Space.** The 1024 px canvas maps to a 2-unit plane: `x = (u - 512) / 512`,
  `z = (1024 - v) / 512` (`world(u, v)`). An orthographic camera looks along +Y with
  `ortho_scale` 2, so 1 image pixel = 1 render pixel at 1024. A positive rotation about Y turns
  the top toward the viewer's right.
- **Flat colour.** Each layer is an image texture into an Emission shader mixed with Transparent
  by its alpha, `Standard` view transform, transparent film, so colours come out exactly as
  drawn.
- **The base** is a 192 x 192 grid with the base layer on it, bent by **hook** modifiers (one
  empty per part, `falloff NONE`, a vertex group as the weights). Hooks apply in order on the
  rest pose: small parts first (eyes, nose), then the head, then the cloak, then the body, so
  later ones carry the earlier ones.
- **Cut-outs** (ears) are their own 1 x 1 planes, 0.01 in front, parented to a pivot empty at
  their root. A hook can't be parented without moving the base twice, so cut-outs ride on
  **copies** of the hook empties chained as parents (`BodyRide` → `HeadRide` → ear pivot),
  keyed with the same values (`key((hook, ride), …)`).
- **Breath** is the root empty's scale from the bottom edge.

## What went wrong, and the fix that stuck

| Symptom | Cause | Fix |
|---|---|---|
| The cloak's shoulder dragged up as the head tilted | The head's weights reached the shoulders | Weight from the drawing, not from rows or ovals |
| Ear edges tore; the ear's outline stayed behind | Weights stopped at the ear's edge, so its outline was half-weighted | Ears became rigid cut-outs on their own planes |
| Dark and magenta streaks where the image stretched | Soft edge pixels kept the keyed colour | Each layer's edge pixels take the nearest solid colour of that layer (`clean_and_cut.py`) |
| The head's outline bent and wobbled in the tilt | Its weight faded right across its own outline | `--rigid head`: weight 1 on the head and its whole outline, fading only past it, through the neck |
| A caramel fringe on the head where an ear had been | The base kept ear fill near the head | The base keeps only the shared navy line |
| Squared-off, speckled, soft lines | Raw generated pixels | Clean to the six colours at 3x, smooth, scale back |
| Rendered with old layers | The cut script was still writing (it went to the background) while Blender loaded them | Run the cut in the foreground; render only after it finishes |

The rule under all of them: **a line must move with exactly one part.** A weight boundary may
cross only flat fill or empty space, never an outline. Bend only where the drawing would bend
(the neck, the legs over planted paws, the cloak's hem); everything else turns whole.

## Motion that works at app size

- The head tilt reads at 12–14°, with 2° of overshoot and settle.
- The blink is the eye squashed to 8 % for 3–5 frames; it reads as a line.
- The body: rise 2–3 % from the paws to "notice", sway 2–3° a beat after the head, a 1.5 % dip
  before settling. Paws stay planted (body weight 0 at the paws), so the legs bend a little.
- Secondary motion: the cloak swings against the body's sway and catches up; ears flare on the
  raised side and hang straight down on the low side, bouncing once on the way back.
- Key with offsets from the rest value (`offset=True`) so a pivot's position can be changed
  without rewriting the keys.

## Checking a render

Look before showing: a contact sheet of the key frames at 256 px, then the peak pose at 1024
cropped around each joint (neck, ear roots, paws). Stray single pixels and a small step where
two outlines met are invisible at 56–160 px; smears, ghost outlines and parts dragging their
neighbours are not. To find which hook causes a fault, render the same frame with one hook's
`show_render` off at a time.
