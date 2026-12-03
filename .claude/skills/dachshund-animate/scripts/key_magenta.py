#!/usr/bin/env python3
"""Key the flat magenta background out of a generated dachshund still, leaving the drawing as is.

    python3 key_magenta.py IN.png OUT.png

Unlike clean_and_cut.py it does not snap to the palette or smooth anything: the pixels stay
the model's. On the key, min(R, B) - G is 255; on every logo colour it is at most 0, so
solid pixels and the key are told apart at once. An edge pixel between them is un-blended
against the nearest solid colour, which gives its exact alpha and leaves no pink fringe.
"""
import sys

import numpy as np
from PIL import Image
from scipy import ndimage as nd

KEY = np.array([255.0, 0.0, 255.0])


def key(rgb):
    """rgb: HxWx3 uint8. Returns HxWx4 uint8 with the magenta keyed out."""
    p = rgb.astype(np.float32)
    spill = np.minimum(p[..., 0], p[..., 2]) - p[..., 1]
    solid = spill <= 8
    bg = spill >= 235
    alpha = solid.astype(np.float32)
    fg = np.where(solid[..., None], p, 0)
    edge = ~solid & ~bg
    if edge.any() and solid.any():
        # Each edge pixel is a blend of the nearest solid colour F and the key M: p = aF + (1-a)M.
        _, (iy, ix) = nd.distance_transform_edt(~solid, return_indices=True)
        f = p[iy[edge], ix[edge]]
        d = f - KEY
        a = np.clip(((p[edge] - KEY) * d).sum(-1) / np.maximum((d * d).sum(-1), 1e-6), 0, 1)
        alpha[edge] = a
        fg[edge] = f
    return np.dstack([fg, alpha[..., None] * 255]).round().astype(np.uint8)


def main(src, dst):
    Image.fromarray(key(np.asarray(Image.open(src).convert("RGB")))).save(dst)


if __name__ == "__main__":
    main(*sys.argv[1:3])
