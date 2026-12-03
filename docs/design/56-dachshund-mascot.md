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
| Art | **Based on the logo** (`assets/logo/logo-dachshund-transparent-1024.png`): the dog in a teal hooded cloak with a gold clasp, thick navy outline, flat colours. **One Lottie file made in code** (ADR 0008): the logo traced into parts, animated by `assets/dachshund/build.py`, one named segment per animation. The app model chooses the segment. Night recolours the navy outline at runtime. The Blender idle (`assets/dachshund/idle.blend`) stands in on desktop until the Lottie idle matches it. |
| Motion language | The hood is focus: **up** for a Deep Session, **down** for rest. The **gold clasp** glints for what is earned. The ear carries feeling. Parts may rotate (this reverses doc 51's no-rotation rule). |

## Features (all agreed)

1. **Sausage progress bar:** a running Deep Session is drawn as the dog's body, reaching from
   the start to the end time, slithering like a snake while its cloak streams like a cape.
   Rendered in Blender; design in
   [58](58-sausage-progress-bar.md).
2. **Coiling:** when the dog is too long for its space, it curls around the Garden or sidebar.
3. **Shutdown Ritual as a bedtime walk:** the dog trots alongside the steps and curls up on
   "Shutdown complete".
4. **Milestone trim:** a Streak Milestone stitches a gold band onto the cloak's hem that stays
   even after the Streak ends (replaces the sweater, which would hide the cloak).
5. **Real units:** "Biscuit is 3.4 m long", with a ruler in the Garden.
6. **Friends' dogs:** opened from a Receipt, only when shared, and never ranked.
7. **Your dog in the app icon, tray and Android widget.**
8. **Rest Day sunbathing.**

## States and animations

How to make one: `assets/dachshund/README.md`.

Each is a named segment in `dachshund.json` (ADR 0008). The app model's state table picks the
segment; a state whose segment isn't made yet shows the still first frame of `idle`.

| # | Segment | Purpose | When | Desktop | Android | Plays |
|---|---|---|---|---|---|---|
| 1 | `idle` | "I'm here with you" | Awake, nothing else going on | Garden, Settings ▸ Dachshund, Onboarding | Garden, Settings | loop |
| 1b | `idle-calm` | The same, without pulling attention: breath, blink, a rare ear twitch | Awake, where the dog is always in view | Sidebar, Depth Rating | (none) | loop |
| 2 | `perk` | "Ready when you are" | Hovering Begin, Save or Continue; a Friend rings the Bell | Sidebar, Onboarding | Garden (Bell only) | once → idle |
| 3 | `hood-up` | "Now we focus" | Begin pressed | Sidebar, Deep Session | Home Block card | once → deep-focus |
| 4 | `deep-focus` | "Still with you, keep going" | A Deep Session runs | Deep Session, Sidebar | Home Block card | loop |
| 5 | `hood-falls` | "Done, well done" | A Deep Session ends | Celebration, then Depth Rating | Home "ended" card | once → idle |
| 6 | `milestone` | "This one's special" | A Streak Milestone | Celebration, Garden | Celebration, Garden | once → idle |
| 7 | `missing-you` | "I missed you" | After a Fell Off day, until the next Begin | Sidebar, Garden | Garden, the nudge notification | loop |
| 8 | `return` | "You're back!", no guilt | The first Begin after a Fell Off day | Sidebar, Deep Session | Home Block card | once → hood-up |
| 9 | `streak-freeze` | "I covered for you" | First open after a covered Workday | Garden notice card | Garden notice card | once → idle |
| 10 | `walk` | "Time to wind down" | Shutdown Ritual steps | Ritual window | Ritual overlay | loop |
| 11 | `curled-up` | "Goodnight" | Ritual done, and through Evening Lockdown | Ritual celebration, Sidebar all evening | Ritual overlay, Garden all evening | once, then a breathing hold |
| 12 | `rest-day` | "Rest Day, enjoy it" | A Rest Day | Sidebar, Garden | Garden | loop |
| 13 | `away` | "Nobody's home yet", neutral | Signed out, or no data | Onboarding sign-in, Settings | Onboarding sign-in, Settings | still |
| 14 | `goal-met` | "We did it: today's target is lit" | The Daily Target is met while Today's graph is on screen | Deep Hours tile, Today tab | Scoreboard's Deep Hours tile, Today tab | once → holds its last frame |

Animation details per segment (hood, clasp, ear) are in the motion language above and in
[57](57-dachshund-frame-prompts.md). Under reduce-motion each state shows one still frame, and
a glint becomes a plain fade. The dog is drawn at one fixed length until length lands.

## Done

- Desktop: placeholder dachshund SVG parts (Day and Night) replace the Cat's rectangles. Every
  existing pose and reaction now plays as the dog (`src/cat_rig.rs`), and the tail flick is
  now a wag.

- Lottie (ADR 0008): the logo traced into vector layers (`assets/dachshund/parts.svg`) and
  `dachshund.json` with `idle` and `idle-calm`, the Blender idle's motion ported; `just
  dachshund` rebuilds, tests and copies it into both apps. Neither app plays it yet.

- `goal-met` (#69), the first animated WebP (ADR 0011): `assets/dachshund/goal-met.webp`
  (2.5 s, 24 fps, plays once) and `goal-met-still.png` (its last frame, for reduce-motion and
  Android 8), copied into both apps. Profile, facing right, hood down. It crouches (0.25–0.5 s),
  hops about 6 % of its height with the head lifting nose-up 12° and the ear trailing then
  flaring (0.5–0.83 s), squints happily at the peak while the clasp's star glints and spins
  away (to 1.17 s), lands with a 5 % squash and the ear overshooting (to 1.5 s), settles to a
  proud 6° nose-up (to 2 s) and holds. Made with the `dachshund-animate` skill; its rig file
  and layers were scratch and are gone, so a change starts from a new take.

## Still to do (in rough order)

- Rename Cat → Dachshund across the model, the backend's `cloister.pose()` and the copy
  (`GLOSSARY.md` done).
- Length: the body drawn at that length, the live stretch, and replacing Garden pieces
  (`garden_growth`). The server already works the length out (#63: `fixtures/length`,
  `public.garden()`'s `length`) and Today's tile says it ("33.8 cm long · +1.5 today").
  It never shrinks, even when a Schedule edit lowers past deep minutes (a past day with no
  saved Day Plan counts its Schedule's deep Slots): the backend keeps a per-account
  high-water mark (`public.dachshund_length_marks`, raised on every read and before every
  Schedule change) and shows the greater of it and the length worked out now. The engines
  and `fixtures/length` work out only the latter.
- New states and copy for "misses you", the nudges and the Streak Freeze (backend rules
  included, ADR 0004).
- Features 1–8.
- Lottie (ADR 0008): the app model's state → segment table; Android plays it with
  `lottie-compose` in `CatFigure`; desktop spike with `dotlottie-rs` (fallback: WebP sprite
  sheets); Night's cream outline; then the other segments, Deep focus first.
- Android: a notification icon (single-colour silhouette) and an adaptive launcher icon from
  the transparent logo.
