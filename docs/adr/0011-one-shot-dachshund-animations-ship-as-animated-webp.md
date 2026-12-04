# One-shot dachshund animations ship as animated WebP

> Narrows [ADR 0008](0008-the-dachshund-is-a-lottie-made-in-code.md): the Lottie is for the dog's
> long-running and stretching motion; short one-shot animations are rendered frames.

Short animations that play now and then and never change length (empty states such as
`curious`, reactions such as `perk`, `streak-freeze`, `milestone`) ship as one animated WebP
each, plus a PNG still for reduce-motion. They are made with the `dachshund-animate` skill: a
reference still generated from the logo, cleaned to the logo's six colours, cut into parts,
rigged and animated in Blender by a script in the repo, and exported by
`.claude/skills/dachshund-animate/scripts/export_webp.py` into both apps.

The Lottie of ADR 0008 stays the plan for what runs all the time or stretches with the dog's
length: `idle`, `idle-calm`, `deep-focus`, `walk`, `curled-up` and the sausage bar.

## Why

- **It looks exactly like the approved preview.** Turning a raster rig into Lottie means
  re-tracing every part as vectors and rebuilding the motion; the warps that make the head and
  body move (hooks bending the image) have no Lottie equivalent.
- **It plays today.** GPUI's `img()` decodes animated WebP; Android plays it with
  `AnimatedImageDrawable` (API 28+). The Lottie player on desktop is still an open trial.
- **The size is fine for one-shots.** `curious` (3 s, 72 frames, 246 × 271 px for a 160 px dog
  on 2x screens) is 726 KB. Budget: under 1 MB each.
- **No converter helps.** Tools that turn a GIF, video or WebP into Lottie embed the frames as
  images inside the JSON, which is bigger than the WebP and gains nothing.

## Considered options

- **Every animation as Lottie (ADR 0008 as written).** Kept for the long and stretching ones;
  rejected for one-shots for the reasons above.
- **LottieFiles Creator MCP** (Claude scripts Lottie Creator from SVG parts). A good route to
  vector animations later; needs the parts traced to SVG, a LottieFiles account, and export
  limits on the free plan that aren't documented.
- **PNG frame folders, like the sausage bar (ADR 0010).** Rejected: one compressed file is
  smaller and simpler than dozens of PNGs, and both platforms decode it natively.

## Consequences

- No runtime recolour: the navy outline must read on both Day and Night grounds, as it does
  for the sausage bar.
- Android 8 (API 26–27) shows the still instead of the animation.
- Each animation's source is its rig script and generated reference in
  `assets/dachshund/<name>/`; the .webp is an output and is re-exported, never edited.
- Playing a WebP in each app (a small `DachshundClip` view on desktop and Android with the
  reduce-motion fallback) is app work, done the first time one ships. On desktop it is
  `dachshund::Clip` (`desktop/crates/cloister-app/src/dachshund.rs`), first for `curious`.
