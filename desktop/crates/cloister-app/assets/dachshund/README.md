# The dachshund's art

The companion is the logo's dog (`../logo/logo-dachshund-transparent-1024.png`): teal hooded
cloak, gold clasp, thick navy outline. Its animations are one Lottie file, `dachshund.json`, a
copy of `assets/dachshund/dachshund.json` made by `just dachshund` (ADR 0008); don't edit it
here. The app doesn't play it yet.

Until it does, the dog is drawn from these SVG parts. The ones here are placeholders. To use new art,
replace a file with the same name and rebuild (the parts are compiled in). The motion stays
the same, because it lives in `src/cat_rig.rs` and not in the art.

## Rules for every part

- **Profile, facing right.** The head looks right and the tail is on the left.
- **One part per file, filling its artboard edge to edge.** The rig stretches each file to
  fit its part's box, so leave no empty margin. The artboard's proportions should be close to
  the size listed below. Any `viewBox` scale works, but give `width` and `height` at least 4×
  the listed size so it stays sharp at large sizes.
- **Full colour is fine.** `day/` is drawn on the light palette and `night/` on the dark one.
  Both folders need every file, but a part may look the same in both.
- **Match the logo:** flat shapes, a thick navy outline (`#012633`), no shadows or gradients.
- **Never sad, hurt or sick.** Missing you is shown by the pose and the copy, not by art of
  distress (ADR 0007).

## Parts

The size is the part's box in the standing pose, on a 96 × 96 grid. Layers are listed from
back to front.

| File | Size (w × h) | What it is | Where it joins |
|---|---|---|---|
| `cushion.svg` | 84 × 18 | A low round bed | — |
| `paw.svg` | 6 × 6 | One paw print, left on the bed when the dog is away | — |
| `tail.svg` | 16 × 8 | The tail, tip at the top left | Its root (bottom right) hides behind the body |
| `back_legs.svg` | 16 × 16 | Both back legs, the far one darker | Tops hide behind the body |
| `front_legs.svg` | 16 × 16 | Both front legs, standing | Tops hide behind the body |
| `front_paws.svg` | 20 × 6 | Front paws stretched out flat, toes to the right (lying down, stretching) | Left end hides behind the body or head |
| `body.svg` | 60 × 22 | The long middle: back, saddle and belly | Stretched sideways. This is the part that grows longer |
| `head.svg` | 32 × 28 | Head and snout, without the ear or eye | Lower left overlaps the body's front |
| `ear.svg` | 12 × 20 | The near floppy ear, hanging | Top sits on the crown |
| `eye.svg` | 4 × 4 | The near eye | Squashed flat for a closed eye or a blink, so draw it to read well when flattened |

## Poses and motion (already built)

Poses: asleep (lying on the bed), curled up for the night, waking (tail up), a stretch (play
bow), standing, calm (eye half shut), belled (ear lifted, eye wide) and away (only the bed and
paw prints).

Motion: breathing, two blinks a loop, a three-wag tail, perking up toward a button, settling
to sleep when Begin is pressed, a wake and stretch when a Deep Session ends, and curling up
when the Shutdown Ritual completes. All of it holds still under reduce-motion.

If your animation needs a new pose or a part that isn't listed here (a second ear, a tongue,
a sweater), add it to `src/cat_rig.rs` alongside the SVG.
