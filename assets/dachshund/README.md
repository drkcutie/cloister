# How we animate the dachshund

This is the process for making the dachshund's animations, from the logo to the Lottie file
both apps play. The reasons behind it are in ADR 0008. What each animation is for, and where
it appears, is in `docs/design/56-dachshund-mascot.md` ▸ States and animations.

```
logo PNG ──trace.py──▶ parts.svg ──build.py──▶ dachshund.json ──just dachshund──▶ both apps
                                      ▲
                     motion designed in Blender (idle.blend),
                     then ported into build.py as maths
```

Everything here is free: Blender, Python, and the Lottie players (lottie-web for previews,
`lottie-compose` on Android, `dotlottie-rs` planned for desktop). There is no After Effects and
no Rive.

## The files

| File | What it is | Edit it? |
|---|---|---|
| `../logo/logo-dachshund-transparent-1024.png` | The art master. Every animation starts from it | Only when the logo changes |
| `trace.py` | Traces the logo into vector shapes | Rarely |
| `parts.svg` | The traced shapes: one layer per flat colour (navy outline, caramel, cream, teal, highlight, gold) | Never: it's generated |
| `idle.blend` | The Blender scene where the idle's motion was designed and approved | To sketch new motion |
| `build.py` | **The source of the animations.** It moves the traced shapes and writes the Lottie | Yes: this is where animations are made |
| `test_build.py` | Checks the Lottie the way a player reads it | When you add a segment |
| `dachshund.json` | The Lottie: one file, one named segment (marker) per animation | Never: it's generated |

## 1. Trace the logo into shapes (`trace.py`)

You only need to do this once, and again whenever the logo changes.

```
just dachshund-trace     # needs numpy, scipy, Pillow and OpenCV
```

1. Each pixel of the logo is matched to the nearest brand colour.
2. Each colour becomes a layer. The navy layer is the whole silhouette, which makes the thick
   outline. The other layers sit on top of it, each reaching 2 px under the colours above, so no
   seam shows where two colours meet.
3. Each layer's edges are traced, smoothed (to remove the pixel staircase), simplified, and
   given extra points along long edges so they bend smoothly when deformed. They become curves
   (cubic Béziers), with sharp turns kept as corners.
4. The fill colours are the logo's own colours, measured from it, so the dog matches the icon.

The result, `parts.svg`, is the dog at rest. Drawn back, it matches the logo on over 99.5% of
the pixels away from colour edges.

## 2. Design the motion in Blender (`idle.blend`)

This is where motion is sketched and approved, because Blender lets you scrub, tweak and
render a preview quickly. In `idle.blend`, the logo sits on a bendable plane with **shape
keys** (blink, sniff, head, ear, hem, breath) and a separate hind leg for the ear scratch. The
**timeline** sets each key's weight frame by frame.

Blender can't export to Lottie: it bends a mesh, and Lottie can only move the points of
outlines. So Blender is the sketchbook, not the source. Once a motion is approved, it is
**ported** into `build.py` (step 3). The Blender idle has been ported.

Render a Blender preview (it writes 2048 px PNGs to `render/`, which is gitignored):

```
/Applications/Blender.app/Contents/MacOS/Blender -b assets/dachshund/idle.blend -a
```

You can skip Blender for a simple motion and write it straight into `build.py`.

## 3. Port the motion into `build.py`

`build.py` uses only the Python standard library. It has three kinds of building block.

**Shape keys (deformations).** These are the `k_*` functions, such as `k_blink`, `k_head` and
`k_ear`. Each takes a point of the logo, in logo pixels with y pointing down, and returns where
that point goes at full strength. A Blender shape key becomes a function like this: find its
pivot and area of effect, then write the movement as maths (for example, rotate about the neck,
fading out with distance). Keys mix linearly by weight, like Blender's relative shape keys. Add
each new key to `KEYS`.

**Transforms.** Anything that moves the whole dog, all the time, is a layer transform instead
of a shape key, because it then costs one keyframe track instead of a keyframe on every
outline. Breathing is a scale from the feet (`FEET`, `BREATH`).

**Extra parts.** The scratching hind leg isn't in the logo, so it is drawn as rounded capsules on
its own layer (`leg_parts`). That layer rotates and scales about the hip (`HIP`, `leg()`), and is
scaled to 0 (tucked away, `LEG_AWAY`) when not in use.

**Timelines.** A segment is a function from frame number (starting at 1, as in Blender) to the
weight of each key. Some helpers make this easier:

- `keys(f, [(frame, value), ...])`: eased between points, and 0 outside them. Use it for a
  blink or a twitch.
- `env(f, a, b, ramp)`: 0 to 1 to 0 between frames a and b. Use it for a held pose, like a head
  tilt.
- `wave(f, period)`: a sine wave. Use it for a sway.
- `breath(f)`: the 4-second breath.

`idle()` and `idle_calm()` are the two segments so far.

**How the file is written.** `build.py` computes every frame of every point. It then keeps only
the keyframes needed to stay within `TOLERANCE` (1 logo pixel), trying linear and sine easings,
and rounds to whole pixels. It writes one comp with a **marker** per segment, in the order of
`SEGMENTS`, cropped to where the dog moves (`meta.origin` holds the crop's offset).

## 4. Add a new animation (segment)

Take `perk` as an example. Its purpose and where it appears are already in doc 56.

1. **Agree on the motion.** Sketch it in Blender if it isn't obvious, and check it against
   doc 56's motion language: the hood is focus, the gold clasp is for what is earned, and the
   ear carries feeling.
2. **Add any new shape keys.** Write the `k_*` function and add it to `KEYS`. Then give every
   existing timeline that key at 0.
3. **Write the timeline.** Add `def perk(f):`, which returns a weight for every key in `KEYS`
   plus `"breath"`. **It must start and end at rest**: all weights 0 at frame 1 and at frame
   n + 1. This is so segments can loop and hand over to each other without a jump.
4. **Register it.** Add `("perk", 2 * FPS)` to `SEGMENTS` and `"perk": perk` to `TIMELINES`. If it
   uses the leg, change `weights_at` so the leg plays in that segment (today only `idle` uses it).
5. **Test it.** In `test_build.py`, add its length to
   `test_idle_and_idle_calm_are_named_segments_of_the_agreed_length`. The other tests (rest
   pose, loops back to rest, moves, keyframes follow the motion, file size) cover new segments
   automatically.
6. **Build:** run `just dachshund`. This builds, runs the tests, and copies `dachshund.json` into
   `android/app/src/main/res/raw/` and `desktop/crates/cloister-app/assets/dachshund/`.
7. **Preview it** (below), then mark it done in doc 56.

## Previewing

**Any Lottie player.** Drop `dachshund.json` into a Lottie viewer, or a page running lottie-web,
and play a marker by name (for example `anim.playSegments` with the marker's frames).

**A GIF, using the tests' own renderer** (needs numpy, scipy and Pillow):

```
cd assets/dachshund && python3 - <<'EOF'
import json, test_build as t
doc = json.load(open("dachshund.json"))
tm, dr = next((m["tm"], m["dr"]) for m in doc["markers"] if m["cm"] == "idle")
frames = [t.render(doc, tm + f).resize((doc["w"] // 2, doc["h"] // 2)) for f in range(0, dr, 2)]
frames[0].save("/tmp/idle.gif", save_all=True, append_images=frames[1:], duration=83, loop=0, disposal=2)
EOF
```

## Rules of thumb

- **The script is the source.** Never hand-edit `dachshund.json` or `parts.svg`; change
  `build.py` or `trace.py` and rebuild.
- **Motion that runs all the time is what costs file size.** A shape key that's never at 0
  puts keyframes on every outline in every frame. Prefer a transform for whole-body motion
  (like breathing), tie sways to the same period so they share keyframes, and keep fast
  shaking to small parts (during the scratch, only the ear shakes). The test fails above 2 MB
  raw or 300 KB compressed. Today's two segments are about 1.3 MB raw, about 100 KB
  compressed.
- **The file has no logic.** Which segment plays, which ones loop, and what comes after a
  one-shot are all decided by the app model's state table, not by the Lottie.
- **One file for both themes.** Night recolours the navy outline at runtime, so don't make a
  second file.
- **Frame 0 is the logo.** It is the reduce-motion still, and a test guards it.
