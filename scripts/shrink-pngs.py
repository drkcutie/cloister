"""Shrink flat-colour PNGs in place: a 64-colour palette keeping alpha, then PNG optimisation.

    python3 scripts/shrink-pngs.py desktop/crates/cloister-app/assets/dachshund/frames/sausage

For renders with flat colours and an antialiased outline (the sausage, doc 58), where 64
colours look the same as full colour at an eighth of the size. Needs Pillow.
"""

import pathlib
import sys

from PIL import Image

total_before = total_after = 0
for path in sorted(pathlib.Path(sys.argv[1]).rglob("*.png")):
    before = path.stat().st_size
    with Image.open(path) as im:
        if im.mode == "P":
            continue
        q = im.convert("RGBA").quantize(colors=64, method=Image.Quantize.FASTOCTREE)
    q.save(path, optimize=True)
    total_before += before
    total_after += path.stat().st_size
print(f"{total_before // 1024} KiB -> {total_after // 1024} KiB")
