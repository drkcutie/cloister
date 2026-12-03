# 58 · Sausage progress bar

Feature 1 of [56](56-dachshund-mascot.md). A running **Deep Session** is drawn as the
dachshund, based on the logo. The dog gets longer as the session runs, its body slithering like
a snake while its cloak streams behind it like a cape in the wind. Any other Block keeps the
flat bar.

## Decisions

| Branch | Decision |
|---|---|
| Which Blocks | **Deep Sessions only.** A plain Block keeps the flat bar. |
| Layout | The dog faces **left**. The **head is fixed at the start** (left), and the **back legs and tail** sit at the moving edge. At 100% the dog spans the whole track, from the start time to the end time. |
| Size | About **56 px tall** on screen, in place of today's 6 px strip in `src/screens/session.rs`. Rendered at 2× (112 px). |
| Art pipeline | **Blender for now, Lottie later** ([ADR 0010](../adr/0010-the-sausage-bar-ships-as-blender-frames-until-lottie.md), an exception to ADR 0008). Blender replaced the ChatGPT images and the code-drawn wave wiggle. The whole dog is modelled in 3D but looks 2D: a flat side view, flat colours sampled from the logo, no lighting or shadows, a thick navy line-art outline and a transparent background. One set of images serves Day and Night. |
| Slither | The body **moves like a snake**: a wave runs from head to tail along it, the body rising and dipping a little. It fades out where the body meets the head and the rear, which stay still. |
| Cape | The cloak stays on the dog's back and **glides like Superman's cape**: it billows off the back and its hem ripples from head to tail, faster than the slither. (This replaced an earlier wring that spiralled the cloak around the body; the owner didn't like it.) |
| What drives it | **Progress sets only the length.** The slither and the cape run as one **12-frame loop** (12 fps). |
| Rendering | **50 body lengths**, from the shortest dog to one spanning the widest (880 pt) track, × **12 loop frames**. The code shows the rendered length nearest the one the dog needs on screen and stretches it the last few percent, so on a narrower track (a phone, a small window) the slither keeps its spacing and its still ends line up under the head and rear; a phone simply uses the shorter lengths. The head and back end are rendered as separate layers so the tail can wag on its own. |
| Tail | A **12-frame wag** loop while the bar runs. |
| Ending | Over the session's last half second the slither and the cape **settle still** (6 rendered frames), carrying on from whichever loop frame was showing. Then the hood drops and the clasp glints ([56](56-dachshund-mascot.md) "Hood falls"). |
| Reduce-motion | Nothing moves but the growth: the loop's first frame only, and no settle. At the end, one still at full length, and the glint becomes a fade. |

## Files

| What | Where |
|---|---|
| Source scene (rebuilt by the script) | `assets/dachshund/sausage.blend` |
| Reference drawing | `assets/dachshund/sausage-reference.png` |
| Build and render script | `scripts/render-sausage.py`; `just render-sausage` renders, shrinks (`scripts/shrink-pngs.py`, 64-colour PNGs) and copies to Android |
| Output | `desktop/crates/cloister-app/assets/dachshund/frames/sausage/` and `android/app/src/main/assets/sausage/` |
| Layout (generated) | `desktop/crates/cloister-app/src/sausage_layout.rs`, `android/.../ui/SausageLayout.kt` |

Output layout:

```
sausage/
  body/step-00..49/sway-01..12.png   the body, true length per step, one loop
  head.png                           head, hood, clasp, front legs
  tail/wag-01..12.png                back legs and tail
  finish/from-01..12/settle-01..06.png   the body settling still, from each loop frame
```

## Done

- Blender scene, render script and frames.
- Desktop: `src/sausage.rs` draws a Deep Session's progress as the dog in
  `src/screens/session.rs`. Its own image cache keeps only the frames drawn lately.
- Android: `ui/Sausage.kt` in place of `Progress` for a Deep Session.

## Still to do

- Rebuild the bar as a segment of the Lottie dog (ADR 0008), then delete the frames and the
  render scripts (ADR 0010).
- The hood drop and clasp glint after the settle (doc 56 "Hood falls").
- The kept-length snap-back after the session (doc 56's live stretch) needs the length model.
