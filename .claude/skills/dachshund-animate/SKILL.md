---
name: dachshund-animate
description: Makes a new Cloister dachshund animation or pose end to end. It grills the owner on how it should look and move, generates a reference still with ChatGPT's image model (gpt-image-2) through the OpenRouter MCP using the logo as reference, cleans it into the logo's six colours and cuts it into parts, rigs and animates it in Blender, and exports an animated WebP plus a reduce-motion still into both apps. Use it whenever the user wants the dog (the dachshund, the mascot, the cat's replacement) to do something new: any segment from doc 56 (perk, hood-up, deep-focus, hood-falls, milestone, missing-you, return, streak-freeze, walk, curled-up, rest-day, away), an empty state, a reaction, a new pose or view, an illustration of the dog, or "animate the dog doing X", even if they don't say "animation" or name a tool.
---

# Dachshund animate

Turns an idea for the dachshund into a finished animation in both apps. This is how `curious`
(the front-facing head tilt for empty states) was made; its rig file
[references/rig-curious.json](references/rig-curious.json) is the worked example (its layers were
deleted with the rest of its scratch, so it is an example of the format, not something to render).

Read `GLOSSARY.md`, `docs/design/56-dachshund-mascot.md` (states, motion language) and ADRs
0007, 0008, 0010 and 0011 before starting. ADR 0011 is why the output is an animated WebP.

```
1 grill ─▶ 2 reference still ─▶ 3 clean + cut ─▶ 4 Blender rig + motion ─▶ 5 WebP into apps ─▶ 6 record
   ▲ spec approved     ▲ take approved            ▲ layers checked      ▲ preview approved
```

Stop at every ▲ and get the owner's approval before going on: each step is cheap to redo, but
only while the step before it is settled. Show images and previews by opening them (`open`) and
looking at them yourself with Read; never approve your own work on the owner's behalf.

Put a new animation's files in `assets/dachshund/<name>/` (take, prompt, layers, rig file,
.blend, preview). That folder is scratch: once the WebP is approved and exported, step 6 deletes
all of it, and only the animated WebP (and its reduce-motion still) stays.

## 1. Grill

Interview the owner until the motion is fully decided. Ask **one question at a time**, each with
your recommended answer and why, so they can just say yes. Use what the repo already says (doc
56's table and motion language) instead of asking. The questions, their defaults and the traps:
[references/grilling.md](references/grilling.md).

First settle whether this belongs here at all: if the animation must **stretch with the dog's
length** (deep-focus, the sausage bar) or **runs all the time** on screen (idle, deep-focus,
walk, curled-up), it should be a Lottie (ADR 0008), not a WebP. Say so and stop, unless the
owner decides otherwise.

End with a written **motion spec**: purpose, where and how big, view and pose, what moves,
a beat table (time, frames, what happens), loop or once and what it hands over to, the
reduce-motion still. Save it as `assets/dachshund/<name>/spec.md` and get it approved.

## 2. Reference still

Generate one clean still of the dog in the spec's rest pose with the OpenRouter MCP
(`mcp__openrouter__generate-image`; load it with ToolSearch if needed).

- **Model** `openai/gpt-image-2`, `aspect_ratio` `1:1`.
- **Reference**: the logo, by its public URL (the repo is public; OpenRouter only takes URLs):
  `https://raw.githubusercontent.com/drkcutie/cloister/main/assets/logo/logo-dachshund-transparent-1024.png`.
  Any other reference must be pushed to `main` first to have a URL; otherwise describe it in
  the prompt instead.
- **Prompt**: fill in [references/image-prompt.md](references/image-prompt.md). Flat magenta
  background, never "transparent": the cleaner keys the magenta out.
- **Budget**: check `mcp__openrouter__get-credits` first. One take costs about $0.02–0.03. Ask
  before spending more than **$0.50** on one animation.
- **Save**: the result is a signed URL; download it with `curl -sL -o <file> "<url>"` (the -L
  matters) to `assets/dachshund/<name>/take-N.png`, and write `take-N.prompt.md` beside it with
  the model, cost, date and the exact prompt.
- **Show it**: as soon as each take is saved, before judging it or generating another, run
  `open assets/dachshund/<name>/take-N.png` so the owner sees the base image, and look at it
  yourself with Read. Never move on, or quietly make a second take, without the owner having
  seen the first.

Look at the take next to the logo: outline weight, colours, flat style, the pose, parts that
must move kept clear of each other (an ear touching the face can't swing). Make one or two takes,
let the owner pick; to fix a near-miss, generate again with the prompt changed in that one
respect rather than rewriting it.

## 3. Clean and cut

```
python3 .claude/skills/dachshund-animate/scripts/clean_and_cut.py \
  --take assets/dachshund/<name>/take-N.png --prefix assets/dachshund/<name>/layer \
  --cutout ear-L=U,V --cutout ear-R=U,V --rigid head=CX,CY,RX,RY
```

It snaps the take to the logo's six colours with clean even edges, then cuts it along its own
navy outline. Decide the parts from the spec:

- **Cut-outs** (`--cutout NAME=U,V`, a pixel inside the part's fill) turn whole on their own
  plane: ears, a tail, a lifted paw. Anything that swings away from what it touches.
- **Rigid parts** (`--rigid NAME=CX,CY,RX,RY`, an oval around them) stay on the bendable base
  but get a weight map of 1 over the whole part and its outline, fading only beyond it: the
  head, so it tilts without its lines bending.
- Everything else stays on the base and bends with hooks (body, cloak, eyes, nose).

Find the points by measuring the cleaned master (navy blobs for eyes and nose, rows of opaque
pixels for widths). It takes about 2 minutes: run it in the foreground with a long timeout, and
never let it run in the background while Blender reads the layers. Look at every layer on a grey
ground before rigging (no ghost outlines on the base, no slices of the head on a cut-out).

## 4. Rig and animate in Blender

One script rigs every animation: `scripts/rig.py`. **Never write or copy a rig script**: copy
[references/rig-curious.json](references/rig-curious.json) to `assets/dachshund/<name>/rig.json`
and change its measured points, weights, hooks, cut-outs and keys to the spec's beat table. The
format: [references/rig-file.md](references/rig-file.md). The script builds the whole scene from
the layers and the rig file, so the rig file is the source and the .blend is its output; a
motion tweak is an edit to the JSON and a re-run.

Run it in Blender's background mode, which never touches what is open in the app:

```
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
  --python .claude/skills/dachshund-animate/scripts/rig.py -- assets/dachshund/<name>/rig.json \
  --render <tmp folder> --size 512 [--frames 1,20,36] [--save assets/dachshund/<name>/<name>.blend]
```

To inspect the scene live, run the same script through the Blender MCP instead (how:
rig-file.md), first checking `bpy.data.is_dirty` so unsaved work is never discarded. If the rig
needs something the format lacks, add it to `rig.py` as a general option, check
an existing animation still renders the same if its layers are at hand, and document it in rig-file.md.

The rigging lessons from `curious` (why each part is cut the way it is, what smears and why,
how to check): [references/rigging.md](references/rigging.md). Read it before the first render.

Render a preview at 512 px to a temporary folder, assemble a GIF on white, and look at a contact
sheet of the key frames yourself first: stray lines, smears, tears and parts dragging their
neighbours show up there. Then open the GIF for the owner. Iterate on the motion here; it is the
cheapest place to change it.

## 5. Export the animated WebP

Render the final frames at 1024 px to a temporary folder, then:

```
python3 .claude/skills/dachshund-animate/scripts/export_webp.py \
  --frames <folder> --name <name> --size <2 x largest drawn px> --loop <0 loops | 1 plays once> --still <frame>
```

It scales with a premultiplied filter, crops to what moves, writes `assets/dachshund/<name>.webp`
and `<name>-still.png`, copies both into `desktop/crates/cloister-app/assets/dachshund/` and
`android/app/src/main/assets/dachshund/`, and prints the sizes. Encoding takes a few minutes.
Aim for **under 1 MB** per animation; if it's over, drop `--quality` to 70, the frame rate to 12
for slow motion, or the size, in that order. Use `--no-copy` until the owner approves.

The still is what reduce-motion shows and what Android 8 (API 26–27, no animated WebP) shows.
Playing it in each app (GPUI `img()` decodes animated WebP; Android `AnimatedImageDrawable`,
API 28+) is app work for after this skill; say what's needed but don't wire it unasked.

## 6. Record

- Doc 56: mark the segment made (▸ Done), with where its files are.
- If anything decided here changes a rule (a new part of the motion language, a new view of
  the dog), add it to doc 56 or an ADR.
- Commit only when the owner asks (CLAUDE.md: no AI attribution lines).
- **Remove every unnecessary file; leave the animated WebP.** Once the owner has approved the
  export, delete the whole `assets/dachshund/<name>/` folder (spec, takes and their prompts,
  layers, rig file, .blend, .blend1, previews, GIFs, contact sheets) and every temporary
  frame folder. What stays is only `<name>.webp` and `<name>-still.png` in
  `assets/dachshund/` and their copies in both apps. The still stays because reduce-motion and
  Android 8 show it. Before deleting, list what will go and what will stay, and get the owner's
  OK. Record the motion spec's essentials in doc 56 first, because the spec file goes too.
  Never touch the logo or another animation's WebP.
- **Never delete an animation's files before its WebP exists.** When cleaning up, check every
  folder in `assets/dachshund/` first: one without a matching `<name>.webp` is unfinished work
  (`hood/` was lost this way and only came back from a stray copy of its rendered frames).
  Export it, or leave it alone.
