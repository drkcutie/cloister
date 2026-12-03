# Dachshund animation: ChatGPT image prompts

> Superseded by ADR 0008: the dachshund is a Lottie file generated in code. These prompts stay
> as a reference for what each animation shows.

12 frames per animation at 12 fps (1 s). Loops repeat; the app holds or slows frames for longer moments.

## How to use

1. One new chat per animation. Attach `desktop/crates/cloister-app/assets/logo/logo-dachshund-transparent-1024.png` (or the base named under the animation) and send the setup prompt.
2. Send the frames in order. Attach the previous frame if the dog drifts.
3. Save as `desktop/crates/cloister-app/assets/dachshund/frames/<animation>/<animation>-<n>.png`.

## Setup prompt (once per chat)

```
Attached is my character. For every image in this chat: same dachshund, teal hooded cloak, gold clasp, thick navy outline, flat colors, same line weight. 1024x1024, same size and ground line as the attached image, transparent background. Each message is one frame of a 12-frame animation: change only what I describe, starting from the previous frame.
```

## Idle (loop)

`idle-1`

```
Frame 1/12: Logo pose, cloak at rest.
```

`idle-2`

```
Frame 2/12: Cloak rising slightly, breathing in.
```

`idle-3`

```
Frame 3/12: Cloak raised, full breath in.
```

`idle-4`

```
Frame 4/12: Cloak lowering, breathing out.
```

`idle-5`

```
Frame 5/12: Cloak at rest, eyes half closed.
```

`idle-6`

```
Frame 6/12: Eyes closed, a blink.
```

`idle-7`

```
Frame 7/12: Eyes half open.
```

`idle-8`

```
Frame 8/12: Eyes open, cloak hem at the back starts to lift.
```

`idle-9`

```
Frame 9/12: Cloak hem flicked up, tail tip peeking out.
```

`idle-10`

```
Frame 10/12: Hem swinging down, tail tip gone.
```

`idle-11`

```
Frame 11/12: Hem settling with a small bounce.
```

`idle-12`

```
Frame 12/12: Back to the logo pose.
```

## Perk

`perk-1`

```
Frame 1/12: Logo pose.
```

`perk-2`

```
Frame 2/12: Ear starts lifting inside the hood.
```

`perk-3`

```
Frame 3/12: Ear lifted a little, eye slightly wider.
```

`perk-4`

```
Frame 4/12: Ear higher, head tilting up slightly.
```

`perk-5`

```
Frame 5/12: Ear up, eye wide, head tilted up.
```

`perk-6`

```
Frame 6/12: Hood tips forward slightly with the movement.
```

`perk-7`

```
Frame 7/12: Hold: ear up, eye wide and bright.
```

`perk-8`

```
Frame 8/12: Same, eye glancing right.
```

`perk-9`

```
Frame 9/12: Ear starting to lower.
```

`perk-10`

```
Frame 10/12: Ear halfway down, head level.
```

`perk-11`

```
Frame 11/12: Ear almost down, eye normal.
```

`perk-12`

```
Frame 12/12: Back to the logo pose.
```

## Hood up

`hood-up-1`

```
Frame 1/12: Logo pose.
```

`hood-up-2`

```
Frame 2/12: Head starts lowering.
```

`hood-up-3`

```
Frame 3/12: Head lowered, looking down.
```

`hood-up-4`

```
Frame 4/12: Front legs bending, body starting to lower.
```

`hood-up-5`

```
Frame 5/12: Body halfway down, hood sliding forward.
```

`hood-up-6`

```
Frame 6/12: Belly touching the ground, front paws stretching forward.
```

`hood-up-7`

```
Frame 7/12: Lying down, paws tucking in, hood over the ear.
```

`hood-up-8`

```
Frame 8/12: Head resting low, hood covering the eye.
```

`hood-up-9`

```
Frame 9/12: Hood pulled further forward, only the snout showing.
```

`hood-up-10`

```
Frame 10/12: Cloak settling over the back.
```

`hood-up-11`

```
Frame 11/12: Eyes closed under the hood, cloak flat.
```

`hood-up-12`

```
Frame 12/12: Lying flat, hood fully forward, only the snout showing, still.
```

## Deep focus (loop, base: `hood-up-12`)

`deep-focus-1`

```
Frame 1/12: Lying flat, hood up, cloak at rest.
```

`deep-focus-2`

```
Frame 2/12: Cloak rising very slightly.
```

`deep-focus-3`

```
Frame 3/12: Cloak rising, breathing in.
```

`deep-focus-4`

```
Frame 4/12: Cloak at full breath.
```

`deep-focus-5`

```
Frame 5/12: Cloak lowering.
```

`deep-focus-6`

```
Frame 6/12: Cloak at rest.
```

`deep-focus-7`

```
Frame 7/12: Ear under the hood lifts slightly.
```

`deep-focus-8`

```
Frame 8/12: Ear lifted a little more.
```

`deep-focus-9`

```
Frame 9/12: Ear held up.
```

`deep-focus-10`

```
Frame 10/12: Ear lowering.
```

`deep-focus-11`

```
Frame 11/12: Ear down, a small sigh, cloak dips slightly.
```

`deep-focus-12`

```
Frame 12/12: Same as frame 1.
```

## Hood falls (base: `deep-focus-1`)

`hood-falls-1`

```
Frame 1/12: Lying flat, hood up.
```

`hood-falls-2`

```
Frame 2/12: Head lifts slightly, hood still on.
```

`hood-falls-3`

```
Frame 3/12: Front legs pushing up.
```

`hood-falls-4`

```
Frame 4/12: Sitting up, hood starting to slip back.
```

`hood-falls-5`

```
Frame 5/12: Head shaking left, hood sliding back, ear flapping.
```

`hood-falls-6`

```
Frame 6/12: Head shaking right, cloak rippling.
```

`hood-falls-7`

```
Frame 7/12: Shake ends, hood off the head onto the shoulders, ear flopped out.
```

`hood-falls-8`

```
Frame 8/12: Eyes open and bright, looking up.
```

`hood-falls-9`

```
Frame 9/12: Gold clasp starts glowing.
```

`hood-falls-10`

```
Frame 10/12: Small four-point sparkle on the clasp.
```

`hood-falls-11`

```
Frame 11/12: Sparkle fading, happy face.
```

`hood-falls-12`

```
Frame 12/12: Sitting, hood down on the shoulders, content.
```

## Missing you (loop)

`missing-you-1`

```
Frame 1/12: Sitting, ears drooped flat under the hood, cloak limp, looking ahead patiently. Wistful, never crying.
```

`missing-you-2`

```
Frame 2/12: Small breath, cloak lifts slightly.
```

`missing-you-3`

```
Frame 3/12: Back at rest.
```

`missing-you-4`

```
Frame 4/12: Head starts turning back over the shoulder.
```

`missing-you-5`

```
Frame 5/12: Head turned back, looking behind.
```

`missing-you-6`

```
Frame 6/12: Holding the look back, ears still down.
```

`missing-you-7`

```
Frame 7/12: Head turning forward again.
```

`missing-you-8`

```
Frame 8/12: Looking ahead, a small sigh, cloak dips.
```

`missing-you-9`

```
Frame 9/12: Cloak at rest.
```

`missing-you-10`

```
Frame 10/12: Ears twitch slightly.
```

`missing-you-11`

```
Frame 11/12: Ears back down.
```

`missing-you-12`

```
Frame 12/12: Same as frame 1.
```

## Return (base: `missing-you-1`)

`return-1`

```
Frame 1/12: Ears down, looking ahead.
```

`return-2`

```
Frame 2/12: Ears perk up, eyes widen.
```

`return-3`

```
Frame 3/12: Hood blown back, ear up, mouth opening.
```

`return-4`

```
Frame 4/12: Crouching low to jump.
```

`return-5`

```
Frame 5/12: Pushing off the ground, back legs extended.
```

`return-6`

```
Frame 6/12: Mid-hop, all paws off the ground, cloak billowing.
```

`return-7`

```
Frame 7/12: Top of the hop, joyful open mouth.
```

`return-8`

```
Frame 8/12: Coming down, front paws reaching.
```

`return-9`

```
Frame 9/12: Landing, body squashed slightly.
```

`return-10`

```
Frame 10/12: Sitting, tail out from under the hem, wagging left.
```

`return-11`

```
Frame 11/12: Tail wagging right, delighted.
```

`return-12`

```
Frame 12/12: Sitting happily, tail up, hood down.
```

## Streak Freeze

`streak-freeze-1`

```
Frame 1/12: Logo pose.
```

`streak-freeze-2`

```
Frame 2/12: A shiver, cloak hem trembling.
```

`streak-freeze-3`

```
Frame 3/12: Front paw reaching for the cloak.
```

`streak-freeze-4`

```
Frame 4/12: Pulling the cloak around the body.
```

`streak-freeze-5`

```
Frame 5/12: Cloak wrapped snug like a blanket.
```

`streak-freeze-6`

```
Frame 6/12: Clasp starts glowing pale icy blue.
```

`streak-freeze-7`

```
Frame 7/12: Clasp bright icy blue, cozy face.
```

`streak-freeze-8`

```
Frame 8/12: Blue glow softening.
```

`streak-freeze-9`

```
Frame 9/12: Glow turning from blue to gold.
```

`streak-freeze-10`

```
Frame 10/12: Clasp warm gold.
```

`streak-freeze-11`

```
Frame 11/12: Eyes half closed, content smile.
```

`streak-freeze-12`

```
Frame 12/12: Snug in the cloak, clasp gold, calm.
```

## Bedtime walk (loop, walking right, hood half down)

`walk-1`

```
Frame 1/12: Near front leg forward, far back leg forward, both touching the ground.
```

`walk-2`

```
Frame 2/12: Body dipping, weight on the front leg.
```

`walk-3`

```
Frame 3/12: Legs passing under the body, body lowest.
```

`walk-4`

```
Frame 4/12: Legs passing, body rising.
```

`walk-5`

```
Frame 5/12: Near back leg pushing off, body highest.
```

`walk-6`

```
Frame 6/12: Far front leg reaching forward.
```

`walk-7`

```
Frame 7/12: Far front leg forward, near back leg forward, both touching the ground.
```

`walk-8`

```
Frame 8/12: Body dipping.
```

`walk-9`

```
Frame 9/12: Legs passing, body lowest.
```

`walk-10`

```
Frame 10/12: Legs passing, body rising.
```

`walk-11`

```
Frame 11/12: Far back leg pushing off, body highest.
```

`walk-12`

```
Frame 12/12: Near front leg reaching forward.
```

## Curled up

`curled-up-1`

```
Frame 1/12: Standing on a round teal dog bed, hood half down.
```

`curled-up-2`

```
Frame 2/12: Sniffing the bed, head low.
```

`curled-up-3`

```
Frame 3/12: Starting to turn in a circle.
```

`curled-up-4`

```
Frame 4/12: Halfway round, seen from behind.
```

`curled-up-5`

```
Frame 5/12: Finishing the circle, facing right again.
```

`curled-up-6`

```
Frame 6/12: Lowering the back end.
```

`curled-up-7`

```
Frame 7/12: Sitting down on the bed.
```

`curled-up-8`

```
Frame 8/12: Lying down, front paws tucked.
```

`curled-up-9`

```
Frame 9/12: Curling the body round, tail toward the nose.
```

`curled-up-10`

```
Frame 10/12: Pulling the cloak over like a blanket.
```

`curled-up-11`

```
Frame 11/12: Hood up, eyes closing.
```

`curled-up-12`

```
Frame 12/12: Curled in a ball, wrapped in the cloak, asleep.
```

## Milestone

`milestone-1`

```
Frame 1/12: Logo pose.
```

`milestone-2`

```
Frame 2/12: Looking down at the cloak hem.
```

`milestone-3`

```
Frame 3/12: A gold stitch line appears at the back end of the hem.
```

`milestone-4`

```
Frame 4/12: Gold embroidered band a third of the way along the hem.
```

`milestone-5`

```
Frame 5/12: Band two thirds along.
```

`milestone-6`

```
Frame 6/12: Band complete along the hem.
```

`milestone-7`

```
Frame 7/12: Band shines, small sparkle at its end.
```

`milestone-8`

```
Frame 8/12: Clasp glints with a sparkle.
```

`milestone-9`

```
Frame 9/12: Head lifting proudly.
```

`milestone-10`

```
Frame 10/12: Chest out, proud, eyes bright.
```

`milestone-11`

```
Frame 11/12: Proud pose, sparkles fading.
```

`milestone-12`

```
Frame 12/12: Logo pose with the gold band on the hem.
```

## Rest Day (loop)

`rest-day-1`

```
Frame 1/12: Lying on its side, hood down, cloak loose like a blanket, eyes closed, content.
```

`rest-day-2`

```
Frame 2/12: Body rising slightly, breathing in.
```

`rest-day-3`

```
Frame 3/12: Full breath in.
```

`rest-day-4`

```
Frame 4/12: Breathing out.
```

`rest-day-5`

```
Frame 5/12: At rest.
```

`rest-day-6`

```
Frame 6/12: At rest, small smile.
```

`rest-day-7`

```
Frame 7/12: Ear twitches up.
```

`rest-day-8`

```
Frame 8/12: Ear down.
```

`rest-day-9`

```
Frame 9/12: Body rising slightly, breathing in.
```

`rest-day-10`

```
Frame 10/12: Full breath in.
```

`rest-day-11`

```
Frame 11/12: Breathing out.
```

`rest-day-12`

```
Frame 12/12: Same as frame 1.
```

## Away (still, 1 frame)

`away-1`

```
No dog: the teal cloak folded neatly on a round teal dog bed, the gold clasp on top.
```
