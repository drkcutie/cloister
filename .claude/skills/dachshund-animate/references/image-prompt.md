# The reference-still prompt

This is the prompt that made `curious`'s still (gpt-image-2, $0.024), with the parts to change marked `<…>`. It follows the sprite-forge prompt
order: one square image, the style and bans, the reference's role, the subject with its facing
said three ways, the framing in canvas percentages, solid pixels, then the flat key background.

Keep the style paragraph word for word: it is what made the take match the logo. Change the
subject and pose paragraph to the spec's rest pose (the first frame of the animation, not the
peak), and keep every part that will move drawn clear of its neighbours.

```
Create exactly ONE square image (1024x1024).

Style: a flat vector logo illustration exactly like image 1: flat solid colour fills only, a thick dark-navy outline of exactly the same weight as image 1 on every shape, no gradients, no cel shading, no soft highlights other than the single lighter teal sheen band on the cloak and the small round shine on the gold clasp, no texture, no blur, no 3D render look. Use only image 1's colours: dark navy, caramel orange, cream, dark teal, light teal and gold. No text, no letters, no numbers, no logo, no watermark, no signature, no UI, no border, no frame, no grid, <bans for this pose, e.g. "no hood on the head">, no collar or tag, no tongue, no other animals.

Reference image: image 1 is the app logo: this exact dachshund drawn in side view, facing right, hood up. Copy the character design, proportions, colours, the cloak and gold clasp, the flat vector style and the thick navy outline weight exactly; only <what changes: the view, the pose, the hood> changes.

Subject: a small cartoon dachshund puppy in a teal cloak, full body, <view>, clearly <FACING …: say it three ways, e.g. "FACING THE VIEWER: their face, gaze and chest turn straight toward the viewer; their back is never visible">. A round head with a cream muzzle and lower face, caramel-orange patches around the eyes and on top of the head, two long floppy caramel ears, round solid navy eyes, a round navy nose, the mouth closed; a dark-teal cloak with a lighter teal sheen band, fastened at the centre of the chest with one round gold clasp; the hood is <UP over the head | DOWN, lying on the shoulders behind the head>. <Pose: e.g. "Standing square on all four short legs, perfectly symmetrical, calm neutral expression">, <clearances: e.g. "both ears hanging on each side of the head with a clear gap between each ear and the face and the cloak">, <what must be visible: e.g. "all four paws visible and resting on one level line">.

Size and position: one single figure, the top of the head about 14 percent below the top edge of the canvas and the <lowest point> about 14 percent above the bottom edge (the figure about 72 percent of the canvas height), centred horizontally, generous empty magenta margin on every side, nothing touching or crossing the edges. The whole figure is drawn with solid, fully opaque pixels: no transparency, no glow, nothing blended with the background.

Background: solid flat pure magenta #FF00FF everywhere outside the character, no shadow, no ground, no glow on the background.
```

## Notes

- **Wide poses** (lying, walking in profile, curled): the 72 % height framing leaves the dog
  small; frame by width instead ("about 80 percent of the canvas width, centred").
- **Never ask for transparency** or a checkerboard: models paint fake ones. Magenta is keyed
  out cleanly by `clean_and_cut.py`.
- **Name parts by the viewer's side** ("the ear on the viewer's left"), not the dog's.
- **What drifts**, and the one-line fix to add if a take shows it: outline thinner than the logo
  ("match the outline weight of image 1 exactly"), lighter teal, an open-looking mouth from a
  big round nose ("the mouth closed, a small round nose"), parts touching that must swing.
