# The dachshund is a Lottie file made in code; the app model chooses what plays

> Narrowed by [ADR 0011](0011-one-shot-dachshund-animations-ship-as-animated-webp.md): short
> one-shot animations ship as animated WebP; the Lottie is for long-running and stretching motion.

The dachshund (ADR 0007) is one Lottie file, `assets/dachshund/dachshund.json`, with a named
segment (marker) per animation: `idle`, `idle-calm`, `perk`, `hood-up` and so on.
`assets/dachshund/trace.py` traces the logo into flat-colour vector layers (`parts.svg`), and
`assets/dachshund/build.py` (standard-library Python) animates them and writes the file. The
script is the source: changing the dog means changing the script, not hand-editing the JSON.
`just dachshund` rebuilds the file, tests it, and copies it to both apps. The step-by-step
process, including how to add a segment, is in `assets/dachshund/README.md`.

The app model's tested state table decides which segment plays, which loop, and which play
once and then hand over (return → hood-up, hood-falls → idle). The Lottie file has no logic of
its own, so desktop and Android show the same dog from the same rules. Night recolours the navy
outline at runtime, so one file serves both themes.

Android plays it with `lottie-compose`. The desktop plays it with `dotlottie-rs` (ThorVG,
software rendering into an image GPUI draws) if a spike shows that is smooth at 56–160 px.
If not, the build renders each segment to a WebP sprite sheet that GPUI plays.

## Considered options

- **Blender frames (a mesh warp of the logo, rendered to PNGs).** This was the first idle. It
  looks closest to the logo, but a loop is 384 frames and tens of MB, every change is a
  re-render, and it can't react or recolour. It stays as the desktop stand-in until the Lottie
  idle matches it.
- **Rive with a state machine (what Duolingo uses).** It fits a reactive character best, but GPUI
  has no Rive runtime (the Rust runtime is on an alpha Vello renderer), shipping needs a paid
  plan, and the art lives in an editor file that can't be reviewed in code.
- **After Effects + Bodymovin.** This is the usual way to make a Lottie, but it needs an Adobe
  subscription and an animator, and the art can't be changed from the repo.
- **dotLottie's built-in state machine.** Rejected: it would put the state logic into a file
  neither app tests, duplicating the app model.

## Consequences

- Lottie has no soft mesh warp, so the Blender idle's shape keys are applied to the traced
  outlines' points instead: every frame is computed, and only the keyframes needed to stay
  within 1 logo pixel are kept (linear or sine-eased), then rounded to whole pixels, so a point
  is at most 1.5 logo pixels off: under a quarter of a screen pixel at 160 px. Motion that runs all the time is what costs
  size, so breathing is a scale from the feet, the cloak sways in step with the nod, and during
  the scratch only the ear shakes. The idle and idle-calm come to about 1.3 MB of JSON (about
  100 KB compressed, as the APK and git store it).
- Length (ADR 0007) comes later, as a runtime value that stretches the body's middle section.
