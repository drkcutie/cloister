# Assets

Master art shared by every Cloister app. The apps ship smaller copies made from these
(`desktop/crates/cloister-app/assets/`, `android/app/src/main/res/`).

| Path | What it is |
|---|---|
| `logo/logo-dachshund-1024.png` | The logo: the dachshund in its teal cloak on a seagrass tile |
| `logo/logo-dachshund-transparent-1024.png` | The dog alone, transparent. The master for every animation |
| `dachshund/trace.py` | Traces the transparent logo into flat-colour vector layers, `dachshund/parts.svg` |
| `dachshund/build.py` | Animates `parts.svg` into `dachshund/dachshund.json`, the Lottie both apps play: one named segment per animation (ADR 0008) |
| `dachshund/test_build.py` | Its tests: frame 0 draws the logo, each segment loops cleanly, the saved keyframes follow the motion |
| `dachshund/idle.blend` | The Blender scene for the idle animation: the logo on a bendable plane, its shape keys (breath, blink, hem, head, sniff, ear) and the scratching leg |
| `dachshund/idle/` | The rendered idle loop: 16 s at 24 fps, 384 transparent PNGs, 512 px on the long side |

## Rebuild the dachshund

How the animations are made, step by step, and how to add one: **[`dachshund/README.md`](dachshund/README.md)**.

```
just dachshund         # build.py, its tests, then copies into both apps
just dachshund-trace   # re-trace the logo first (needs numpy, scipy, Pillow, OpenCV)
```

The Blender idle below is the reference the Lottie's motion was ported from.

## Re-render the Blender idle loop

```
/Applications/Blender.app/Contents/MacOS/Blender -b assets/dachshund/idle.blend -a
```

It writes 2048 px frames to `assets/dachshund/render/` (about 7–10 minutes; don't commit that
folder). Scale them to 512 px for `dachshund/idle/` and 256 px for the desktop app's
`assets/dachshund/frames/idle/`. Motion design: `docs/design/56-dachshund-mascot.md`.
