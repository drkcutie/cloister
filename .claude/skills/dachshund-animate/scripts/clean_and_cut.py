#!/usr/bin/env python3
"""Clean a generated dachshund still and cut it into the layers a Blender rig animates.

    python3 clean_and_cut.py --take reference/front-take-1.png --prefix reference/front \
        --cutout ear-L=280,400 --cutout ear-R=744,400 --rigid head=512,318,178,205

Needs numpy, scipy and Pillow. Takes about 2 minutes at 1024 px.

In: a 1024 x 1024 still of the dog on flat magenta #FF00FF (the generated take).
Out, next to --prefix:
  <prefix>-master.png        the dog, cleaned (below), magenta keyed out
  <prefix>-base.png          the dog without its cut-outs: bent in Blender by hooks
  <prefix>-<cutout>.png      each cut-out alone on the same canvas: turns whole in Blender
  <prefix>-weight-<rigid>.png  how much each pixel moves with a rigid part (white = all)

Cleaning: a generated image has soft edges, speckle and hundreds of near-colours. Every pixel is
snapped to the logo's six colours at 3x size, the colour regions are smoothed there so edges run
clean and even, and the result is scaled back down for crisp antialiased edges.

Cutting follows the drawing's own navy outline: each outline pixel belongs to the fill region
nearest it.
- A cut-out (--cutout NAME=U,V, a point inside its fill; repeat NAME to join several fills) takes
  its fill and its outline. The base keeps only the navy line the cut-out shares with other
  parts, none of its fill, so nothing is left behind when it moves away.
- A rigid part (--rigid NAME=CX,CY,RX,RY, an oval round it) is every fill reaching into the
  inner 80 % of the oval, plus their outline. Its weight map is 1 on all of that, fading to 0
  over --fade px outside it, so its lines stay true and only the gap beyond it (a neck) bends.
Soft edge pixels of every layer take the colour of the nearest solid pixel of that same layer,
so nothing dark, magenta or from a cut-away part smears when Blender stretches them.
"""
import argparse
import pathlib

import numpy as np
from PIL import Image
from scipy import ndimage as nd

SIZE = 1024
SUPER = 3       # clean at 3x
SMOOTH = 1.3    # px at 1x: how much the colour regions' edges are evened out
OUTLINE = 20    # px: a little more than the logo's outline is thick at 1024 px

# Label 0 is the background (the magenta key); the rest are the logo's colours (parts.svg).
PALETTE = np.array([
    [255, 0, 255],    # 0 background
    [1, 31, 44],      # 1 navy
    [248, 165, 94],   # 2 caramel
    [252, 239, 218],  # 3 cream
    [2, 117, 133],    # 4 teal
    [34, 181, 191],   # 5 highlight
    [253, 210, 101],  # 6 gold
], np.float32)
BG, NAVY = 0, 1


def clean(raw):
    """Snap to the palette at SUPER x, smooth the regions, scale back. Returns rgb, alpha, labels."""
    big = np.asarray(Image.fromarray(raw.astype(np.uint8)).resize(
        (SIZE * SUPER,) * 2, Image.LANCZOS)).astype(np.float32)
    lab = ((big[:, :, None, :] - PALETTE[None, None]) ** 2).sum(-1).argmin(-1)
    # blur each colour's mask and take the strongest: rounds off staircases and wobble and
    # drops specks smaller than the blur
    lab = np.stack([nd.gaussian_filter((lab == k).astype(np.float32), SMOOTH * SUPER)
                    for k in range(len(PALETTE))]).argmax(0)

    def down(x):  # average each SUPER x SUPER block
        return x.reshape(SIZE, SUPER, SIZE, SUPER, *x.shape[2:]).mean((1, 3))
    alpha = (lab != BG).astype(np.float32)
    a = down(alpha)
    rgb = down(PALETTE[lab] * alpha[..., None]) / np.maximum(a, 1e-6)[..., None]
    lab1 = np.stack([down((lab == k).astype(np.float32)) for k in range(len(PALETTE))]).argmax(0)
    return rgb, a, lab1


def save(rgb, a, path):
    solid = a > 0.99
    _, (iy, ix) = nd.distance_transform_edt(~solid, return_indices=True)
    out = np.dstack([np.clip(rgb[iy, ix], 0, 255), a * 255]).astype(np.uint8)
    Image.fromarray(out, "RGBA").save(path)


def cut(lab, a, cutouts, rigids, fade):
    H, W = a.shape
    v, u = np.mgrid[0:H, 0:W]
    fills = (lab != BG) & (lab != NAVY)
    regions, _ = nd.label(fills)
    dist, (iy, ix) = nd.distance_transform_edt(~fills, return_indices=True)
    owner = regions[iy, ix]
    navy = lab == NAVY

    layers = {}
    for name, seeds in cutouts.items():
        ids = {int(regions[sv, su]) for su, sv in seeds}
        if 0 in ids:
            raise SystemExit(f"--cutout {name}: a seed is not inside a fill (outline or background)")
        layer = np.isin(owner, list(ids)) & (a > 0) & (dist <= 2 * OUTLINE)
        others = fills & ~np.isin(regions, list(ids))
        near_other = nd.distance_transform_edt(~others) <= OUTLINE
        layers[name] = (layer, layer & ~(near_other & navy))

    weights = {}
    for name, (cx, cy, rx, ry) in rigids.items():
        core = np.hypot((u - cx) / rx, (v - cy) / ry) <= 0.8
        ids = list(set(np.unique(regions[core & fills])) - {0})
        part = nd.binary_dilation(np.isin(owner, ids) & (dist <= 2 * OUTLINE) & (a > 0), iterations=3)
        t = np.clip(1 - nd.distance_transform_edt(~part) / fade, 0, 1)
        weights[name] = t * t * (3 - 2 * t)
    return layers, weights


def point(s):
    return tuple(int(x) for x in s.split(","))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--take", required=True, help="the generated still, 1024 px, on magenta")
    ap.add_argument("--prefix", required=True, help="output path prefix, e.g. reference/front")
    ap.add_argument("--cutout", action="append", default=[], metavar="NAME=U,V")
    ap.add_argument("--rigid", action="append", default=[], metavar="NAME=CX,CY,RX,RY")
    ap.add_argument("--fade", type=float, default=48, help="px over which a rigid part's weight fades")
    args = ap.parse_args()

    cutouts, rigids = {}, {}
    for c in args.cutout:
        name, p = c.split("=")
        cutouts.setdefault(name, []).append(point(p))
    for r in args.rigid:
        name, p = r.split("=")
        rigids[name] = point(p)

    raw = Image.open(args.take).convert("RGB")
    if raw.size != (SIZE, SIZE):
        raw = raw.resize((SIZE, SIZE), Image.LANCZOS)
    rgb, a, lab = clean(np.asarray(raw).astype(np.float32))
    prefix = pathlib.Path(args.prefix)
    prefix.parent.mkdir(parents=True, exist_ok=True)
    save(rgb, a, f"{prefix}-master.png")

    layers, weights = cut(lab, a, cutouts, rigids, args.fade)
    base_a = a.copy()
    for name, (layer, remove) in layers.items():
        save(rgb, np.where(layer, a, 0), f"{prefix}-{name}.png")
        base_a[remove] = 0
    save(rgb, base_a, f"{prefix}-base.png")
    for name, w in weights.items():
        Image.fromarray((w * 255).astype(np.uint8)).save(f"{prefix}-weight-{name}.png")
    for name, (layer, _) in layers.items():
        ys, xs = np.where(layer)
        print(f"cutout {name}: x {xs.min()}-{xs.max()}, y {ys.min()}-{ys.max()}")
    print("colours:", len(np.unique(lab)), "| wrote", f"{prefix}-*.png")


if __name__ == "__main__":
    main()
