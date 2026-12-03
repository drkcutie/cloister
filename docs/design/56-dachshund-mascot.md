# 56 · The dachshund: Cloister's mascot

Decisions from a grilling session with the owner. ADR 0007 records the parts that reverse
ADR 0006.

## Decisions

| Branch | Decision |
|---|---|
| Mascot | A dachshund **replaces** the Cat as the one companion and is the face of the brand (Duolingo-style). The app stays named **Cloister**. |
| Name | A default name you can change, and "they" in all copy. |
| Growth | **Deep Hours set a permanent length** (it never shrinks), plus a **live stretch** during each Deep Session that settles back at the end and keeps a little for good. |
| Reward | The dog's length **replaces the Garden's pieces** as the reward. The Garden becomes scenery for the dog. |
| Retention | Duolingo-style pull: a **Streak Freeze**, a dog that **misses you** (waits by the door, delighted when you return), and **nudges** in its voice before Shutdown Time on a day with no Deep Session. No shrinking, illness or injury. |
| Voice | The dog never speaks in refusals or enforcement copy. |
| Art | **SVG parts** animated in code, with the head, a stretchable middle and the tail in separate files. 4 legs and a longer belly, no extra legs. See `desktop/crates/cloister-app/assets/dachshund/README.md`. |

## Features (all agreed)

1. **Sausage progress bar:** a running Deep Session is drawn as the dog's body, reaching from
   the start to the end time, slithering like a snake while its cloak streams like a cape.
   Rendered in Blender; design in [58](58-sausage-progress-bar.md).
2. **Coiling:** when the dog is too long for its space, it curls around the Garden or sidebar.
3. **Shutdown Ritual as a bedtime walk:** the dog trots alongside the steps and curls up on
   "Shutdown complete".
4. **Milestone sweaters:** a Streak Milestone gives a knitted sweater that stays even after
   the Streak ends.
5. **Real units:** "Biscuit is 3.4 m long", with a ruler in the Garden.
6. **Friends' dogs:** opened from a Receipt, only when shared, and never ranked.
7. **Your dog in the app icon, tray and Android widget.**
8. **Rest Day sunbathing.**

## Done

- Desktop: placeholder dachshund SVG parts (Day and Night) replace the Cat's rectangles. Every
  existing pose and reaction now plays as the dog (`src/cat_rig.rs`), and the tail flick is
  now a wag.

## Still to do (in rough order)

- Rename Cat → dachshund (or its chosen term) across `GLOSSARY.md`, the model, the backend's
  `cloister.pose()` and the copy.
- Length: compute it on the server from Deep Hours, replacing Garden pieces (`garden_growth`),
  then the body drawn at that length and the live stretch.
- New states and copy for "misses you", the nudges and the Streak Freeze (backend rules
  included, ADR 0004).
- Android: draw the same parts (SVG → VectorDrawable) in `Art.kt`.
- Features 1–8.
- Swap in the owner's own art and animations when they're ready.
