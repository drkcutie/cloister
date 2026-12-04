#!/usr/bin/env python3
"""Turn Blender's rendered frames into the animated WebP the apps play, plus its still.

    python3 export_webp.py --frames /tmp/curious-frames --name curious --size 320 [--fps 24]
        [--quality 80] [--still 1] [--loop 0]

Needs Pillow. --frames is a folder of RGBA PNGs from Blender, in order (f0001.png ...).
--size is the longest side in pixels: twice the largest size the app draws the dog at, so it
is sharp on 2x screens (a 160 px dog -> 320). Frames are scaled with a premultiplied area
filter, so edges stay clean over light and dark grounds.

Writes, and copies into both apps (ADR 0011):
  assets/dachshund/<name>.webp          the animation (the master copy)
  assets/dachshund/<name>-still.png     the reduce-motion still (frame --still), also shown on
                                        Android 8, which can't play animated WebP
  desktop/crates/cloister-app/assets/dachshund/<name>.webp and <name>-still.png
  android/app/src/main/assets/dachshund/<name>.webp and <name>-still.png
Prints each file's size, so the size budget can be checked.
"""
import argparse
import pathlib
import shutil

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[4]   # the repo
MASTER = ROOT / "assets" / "dachshund"
APPS = [ROOT / "desktop/crates/cloister-app/assets/dachshund", ROOT / "android/app/src/main/assets/dachshund"]


def scaled(path, size):
    im = Image.open(path).convert("RGBA")
    w, h = im.size
    k = size / max(w, h)
    # premultiplied resize (Pillow's RGBa mode), so transparent edges don't darken
    return im.convert("RGBa").resize((round(w * k), round(h * k)), Image.BOX if k < 0.5 else Image.LANCZOS).convert("RGBA")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--frames", required=True)
    ap.add_argument("--name", required=True, help="the segment name from doc 56, e.g. curious")
    ap.add_argument("--size", type=int, required=True, help="longest side in px (2x the drawn size)")
    ap.add_argument("--fps", type=float, default=24)
    ap.add_argument("--quality", type=int, default=80, help="WebP quality; 100 = lossless")
    ap.add_argument("--still", type=int, default=1, help="1-based frame used as the still")
    ap.add_argument("--loop", type=int, default=0, help="0 = loop forever; 1 = play once")
    ap.add_argument("--no-copy", action="store_true", help="write only the master copy")
    a = ap.parse_args()

    paths = sorted(pathlib.Path(a.frames).glob("*.png"))
    if not paths:
        raise SystemExit(f"no PNG frames in {a.frames}")
    frames = [scaled(p, a.size) for p in paths]
    # crop every frame to the union of what moves, plus a little margin, so no space is wasted
    box = None
    for f in frames:
        b = f.getchannel("A").point(lambda x: 255 if x > 2 else 0).getbbox()
        if b:
            box = b if box is None else (min(box[0], b[0]), min(box[1], b[1]), max(box[2], b[2]), max(box[3], b[3]))
    pad = max(2, a.size // 64)
    W, H = frames[0].size
    box = (max(0, box[0] - pad), max(0, box[1] - pad), min(W, box[2] + pad), min(H, box[3] + pad))
    frames = [f.crop(box) for f in frames]

    MASTER.mkdir(parents=True, exist_ok=True)
    webp = MASTER / f"{a.name}.webp"
    still = MASTER / f"{a.name}-still.png"
    opts = {"lossless": True} if a.quality >= 100 else {"quality": a.quality, "method": 6}
    frames[0].save(webp, save_all=True, append_images=frames[1:], duration=round(1000 / a.fps),
                   loop=a.loop, **opts)
    frames[a.still - 1].save(still, optimize=True)
    outs = [webp, still]
    if not a.no_copy:
        for d in APPS:
            d.mkdir(parents=True, exist_ok=True)
            for f in (webp, still):
                shutil.copy2(f, d / f.name)
                outs.append(d / f.name)
    print(f"{len(frames)} frames at {a.fps:g} fps, {frames[0].size[0]}x{frames[0].size[1]} px")
    for o in outs:
        print(f"{o.stat().st_size / 1024:7.0f} KB  {o.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
