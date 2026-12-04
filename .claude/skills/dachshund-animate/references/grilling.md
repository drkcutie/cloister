# Grilling: how the animation should look and move

Ask one question at a time, with your recommended answer and the reason, so the owner can say
"yes" and move on. Skip any question the repo already answers (doc 56's table gives purpose,
where, and what it hands over to for every segment) and just state that answer. Keep going
until every heading below has a decided answer, then write the spec.

## The questions, in order

1. **What is it, and what does it say?** The segment from doc 56, or a new one, and its message
   in a few words ("I'm curious, shall we plan something?"). New ones also need a name
   (lowercase, hyphenated) and a row in doc 56's table.
   *Trap:* the dog never speaks in refusals or enforcement (doc 56). It doesn't appear on blocked
   pages or Lockdown screens.

2. **WebP or Lottie?** Default WebP (ADR 0011). Lottie instead if it stretches with the dog's
   length or is on screen all the time (ADR 0008). Decide before anything else is made.

3. **Where, and how big?** Screens on desktop and Android, and the largest size it is drawn at
   (the dog appears at 56–160 px). The export is twice that. Both themes? (The navy outline reads
   on both grounds; no recolouring with WebP.)

4. **View and pose.** Profile facing right like the logo, front-facing like `curious`, or another
   view. Standing, sitting, lying, curled. Hood up (focus) or down (rest).
   *Default:* the view nearest the logo that still shows the motion. A new view means a new
   reference still; the same view as an earlier animation can start from that one's prompt.

5. **What moves, and what stays still.** Check each against the motion language (doc 56):
   - the **hood** is focus: up for a Deep Session, down for rest;
   - the **gold clasp** glints only for what is earned;
   - the **ear** carries feeling (perk = interest, droop = sad or sleepy, flare = surprise);
   - parts may rotate.
   Name every moving part: it decides the cut (step 3). Parts that swing away from what they
   touch (ears, tail, a lifted paw) must be drawn clear of their neighbours in the still.

6. **The beats.** A table of time, frame range (24 fps) and what happens, starting and ending at
   rest so it can loop or hand over without a jump. Rules of thumb from `curious`: anticipate
   (a small dip or lift before the main move), overshoot a little and settle, let secondary parts
   (ears, cloak) lag the body by a few frames, hold the key pose long enough to read (½–1 s).

7. **Length, loop and hand-over.** Total length (empty states and one-shots: 2–4 s). Loops, or
   plays once and then shows which segment (doc 56's "Plays" column)?

8. **How lively?** Subtle (always in view, empty states: small sways of 2–3°, rises of 1–3 %) or
   bold (celebrations: bigger moves, faster). Default subtle.

9. **Reduce-motion still.** The single frame that best says the message (for `curious`, the
   peak of the tilt), also used on Android 8.

## The spec (save as `assets/dachshund/<name>/spec.md`)

```
# <name>
Says: …            Where: … at up to … px (export … px)       Format: WebP (ADR 0011)
View: …            Hood: …        Plays: loop | once → <next>     Lively: subtle | bold
Moves: head (tilt), ears (cut-outs), eyes (blink), body (sway), cloak (lags) …   Still: frame …

| Time | Frames | What happens |
|---|---|---|
| 0.0–0.3 s | 1–8 | Rest … |
```
