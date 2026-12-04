# The dachshund's art

The companion is the logo's dog (`../logo/logo-dachshund-transparent-1024.png`): teal hooded
cloak, gold clasp, thick navy outline. Its animations are one Lottie file, `dachshund.json`, a
copy of `assets/dachshund/dachshund.json` made by `just dachshund` (ADR 0008); don't edit it
here. The app doesn't play it yet.

Until it does, no Lottie figure of the dog is drawn anywhere in the app (the code-drawn SVG rig
was removed). The dog on screen is the sausage progress bar during a Deep Session, from the
Blender frames in `frames/sausage/`, and the one-shot clips of ADR 0011:

- `curious.webp` and `curious-still.png`: the empty plan on Today, played by
  `src/dachshund.rs`. Copies of `assets/dachshund/`; re-export them there, don't edit them here.
