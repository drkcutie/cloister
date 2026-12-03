# The sausage progress bar ships as Blender frames until its Lottie is ready

> An exception to [ADR 0008](0008-the-dachshund-is-a-lottie-made-in-code.md), for the sausage progress bar only ([doc 58](../design/58-sausage-progress-bar.md)).

ADR 0008 makes the dachshund one Lottie file. The sausage progress bar ships first as frames
rendered in Blender, on both desktop and Android, and moves to a Lottie segment once one matches
it. The Blender scene is built entirely by `scripts/render-sausage.py`, and `just render-sausage`
renders the frames, shrinks them and copies them to both apps. So the art still lives in the
repo and changes with the script, as ADR 0008 asks.

Only the frames are a stand-in. The rules that choose what shows (which progress step, which
loop frame, the settle at the end) are plain code in each app, so they carry over to the
Lottie version unchanged.

## Considered options

- **Wait for the Lottie dog.** Rejected: the bar is wanted now, and the Lottie rig doesn't
  exist yet.
- **Keep Blender for good.** Rejected for the reasons in ADR 0008: 619 frames (4.4 MB per app),
  a re-render for every change, and no runtime recolour for Night.

## Consequences

- When the Lottie dog lands, the bar becomes a segment whose body length is a runtime value,
  as ADR 0008 already plans. The frames, `render-sausage.py` and `shrink-pngs.py` are then
  deleted.
- Until then, one image set serves Day and Night: the dog's own navy outline carries it on
  both grounds.
