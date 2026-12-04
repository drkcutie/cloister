# The rig file

`scripts/rig.py` is the one rig script for every animation. Never copy or rewrite it for a new
animation: write a rig file (JSON) instead. Start from [rig-curious.json](rig-curious.json),
which reproduced `curious` pixel for pixel (its layers are gone now), and change its points, weights and keys.

All points are pixels of the 1024 x 1024 cleaned master, y down, measured on the master (navy
blobs for eyes and nose, rows of opaque pixels for widths). L and R are the viewer's.

```jsonc
{
  "name": "curious",
  "layers_dir": ".",            // where the layers are, relative to this file
  "fps": 24,
  "frames": 72,

  // One empty per part that bends the planes. Listed in the order they apply: small parts
  // first (eyes, nose), then the head, the cloak, the body, so later ones carry earlier ones.
  "hooks": {
    "<name>": {"pivot": [u, v], "weight": <weight>}
  },

  // Finely divided planes the hooks bend: the base, plus any layer that must bend with it
  // (a hood). "hooks" picks which hooks bend it (default all); "depth" < 0 is in front.
  "planes": [
    {"name": "Base", "layer": "layer-base.png", "grid": 192, "depth": 0.0, "hooks": ["…"]}
  ],

  // Rigid parts that turn whole about their own pivot (ears, a tail, a lifted paw). "ride"
  // lists the hooks they are carried by, outermost first (["body", "head"]): the ride copies
  // get the same keys as those hooks automatically.
  "cutouts": [
    {"name": "ear.L", "layer": "layer-ear-L.png", "pivot": [u, v], "ride": ["body", "head"], "depth": -0.01}
  ],

  // One entry per animated channel. target: "root" (the whole dog, scaled from the canvas's
  // bottom edge, for breath), a hook or a cut-out. Keys are [frame, value].
  "keys": [
    {"target": "head", "channel": "rotate", "axis": "y", "keys": [[1, 0], [25, 14]]}
  ]
}
```

## Weights

How much each pixel follows a hook, 0 to 1.

| type | fields | use for |
|---|---|---|
| `map` | `file`: a weight map from `clean_and_cut.py --rigid` | the head, or any part whose lines must stay true |
| `oval` | `center`, `radius` [ru, rv], `full` (1.15), `none` (1.9) in radii | eyes (blink), nose (sniff), an eyelid with the pivot at its lower edge |
| `ramp` | `from` (0), `to` (1), optional `back` (0 again) | cloak (0 at the clasp, 1 at the hem, 0 past it), body over planted paws, a hood's brim along a slanted axis |
| `all` | | a plane that follows a hook completely |

Rule: a weight boundary may cross only flat fill or empty space, never an outline
([rigging.md](rigging.md)).

## Channels

| channel | value | axis |
|---|---|---|
| `rotate` | degrees; + about `y` turns the top toward the viewer's right | `y` for a flat dog |
| `move` | pixels, added to the rest place; `x` right, `z` up | `x`, `z` |
| `scale` | factor about the pivot (1 = rest) | `x`, `z` |

A turn and a slide together (a hood's brim coming forward) are two entries on the same target.

## Running it

Blender's background mode is the default: it never touches a file open in the app.

```
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
  --python .claude/skills/dachshund-animate/scripts/rig.py -- <rig.json> \
  [--render <folder> --size 512 --frames 1,20,36] [--save <file.blend>]
```

Through the Blender MCP (to inspect the scene live), after checking `bpy.data.is_dirty`:

```python
import sys; sys.argv = ["blender", "--", "<abs path>/rig.json"]
exec(open("<repo>/.claude/skills/dachshund-animate/scripts/rig.py").read(), {"__name__": "__main__"})
```

## When it can't do something

Something the format doesn't cover (a sparkle, a colour that fades, a new weight shape): add it
to `rig.py` as a general option driven by the rig file, check an existing animation still renders
the same if its layers are at hand, and document it here. Never fork the script for one animation.
