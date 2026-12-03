"""Trace the logo's dachshund into flat-colour vector shapes: `parts.svg` (ADR 0008).

Run once, or again when the logo changes: python3 assets/dachshund/trace.py
Needs numpy, scipy, Pillow and OpenCV. build.py animates the result with the standard library.

The logo is flat colours over a thick navy outline, so it is traced as layers: the navy
silhouette at the bottom, then each colour region on top. A region reaches a little under the
colours drawn above it, so no seam shows between two colours that touch without an outline.
Paths are in the logo's pixels (1024 x 1024), in absolute M/C/Z commands, one closed subpath
each, filled even-odd per layer.
"""

import math
import pathlib

import cv2
import numpy as np
from PIL import Image
from scipy.ndimage import binary_erosion, binary_fill_holes

HERE = pathlib.Path(__file__).parent
LOGO = HERE.parent / "logo" / "logo-dachshund-transparent-1024.png"
OUT = HERE / "parts.svg"

# Bottom to top: the brand palette picks each pixel's layer, and the layer is filled with the
# logo's own colour (the median inside that colour's regions), so the dog matches the icon.
LAYERS = [
    ("navy", "#012633"),
    ("caramel", "#EFA765"),
    ("cream", "#FBF1D9"),
    ("teal", "#037783"),
    ("highlight", "#2BA3AE"),
    ("gold", "#FED472"),
]


def logo_colour(img, cls, k):
    inside = binary_erosion(cls == k, iterations=2)
    r, g, b = np.median(np.asarray(img)[..., :3][inside], 0).astype(int)
    return f"#{r:02X}{g:02X}{b:02X}"

MIN_AREA = 12  # px: smaller specks are anti-aliasing, not shapes
MAX_SEGMENT = 22.0  # px: long edges get extra points so the warps bend them smoothly
CORNER = math.radians(55)  # a turn sharper than this stays a corner (no tangents)


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5))


def classify(img):
    """Each opaque pixel's nearest layer colour (index into LAYERS), -1 where transparent."""
    a = np.asarray(img).astype(float)
    pal = np.array([rgb(h) for _, h in LAYERS], float)
    d = ((a[..., None, :3] - pal) ** 2).sum(-1)
    cls = d.argmin(-1)
    cls[a[..., 3] < 128] = -1
    return cls


def masks(cls):
    """One mask per layer. The navy one is the whole silhouette; the others are their colour,
    grown 2 px under the colours above them (never into navy or past the silhouette)."""
    sil = binary_fill_holes(cls >= 0)
    out = [sil]
    for k in range(1, len(LAYERS)):
        m = cls == k
        # Drop anti-aliasing specks and fill pinholes, so edges don't get notches.
        disc = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (3, 3))
        m = cv2.morphologyEx(m.astype(np.uint8), cv2.MORPH_OPEN, disc)
        m = cv2.morphologyEx(m, cv2.MORPH_CLOSE, disc).astype(bool)
        above = cls > k
        grown = cv2.dilate(m.astype(np.uint8), np.ones((5, 5), np.uint8)).astype(bool)
        out.append(m | (grown & above))
    return out


def smooth_closed(pts, sigma):
    """Gaussian-smooth a closed polyline along its length (kills the pixel staircase)."""
    if sigma <= 0:
        return pts
    r = int(3 * sigma)
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    k /= k.sum()
    wrapped = np.concatenate([pts[-r:], pts, pts[:r]])
    xs = np.convolve(wrapped[:, 0], k, "valid")
    ys = np.convolve(wrapped[:, 1], k, "valid")
    return np.stack([xs, ys], 1)


def densify(pts):
    out = []
    n = len(pts)
    for i in range(n):
        a, b = pts[i], pts[(i + 1) % n]
        steps = max(1, int(math.ceil(np.hypot(*(b - a)) / MAX_SEGMENT)))
        for s in range(steps):
            out.append(a + (b - a) * s / steps)
    return np.array(out)


def beziers(pts):
    """Cubic tangents through the points: chord-scaled Catmull-Rom, zero at sharp corners."""
    n = len(pts)
    ins, outs = [], []
    for i in range(n):
        p, a, b = pts[i], pts[i - 1], pts[(i + 1) % n]
        da, db = p - a, b - p
        la, lb = np.hypot(*da), np.hypot(*db)
        if la < 1e-6 or lb < 1e-6:
            ins.append((0.0, 0.0)); outs.append((0.0, 0.0)); continue
        turn = math.acos(max(-1.0, min(1.0, float(np.dot(da, db) / (la * lb)))))
        if turn > CORNER:
            ins.append((0.0, 0.0)); outs.append((0.0, 0.0)); continue
        t = (b - a) / np.hypot(*(b - a))
        ins.append(tuple(-t * la / 3)); outs.append(tuple(t * lb / 3))
    return ins, outs


def trace(mask):
    """Closed subpaths (vertices, in-tangents, out-tangents) of a mask, holes included."""
    m = mask.astype(np.uint8) * 255
    contours, _ = cv2.findContours(m, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)
    paths = []
    for c in contours:
        if abs(cv2.contourArea(c)) < MIN_AREA:
            continue
        # OpenCV gives the boundary pixels' indices; +0.5 puts the contour on their centres in
        # image coordinates (pixel i spans i to i + 1).
        pts = c[:, 0, :].astype(float) + 0.5
        pts = smooth_closed(pts, 2.0)
        simple = cv2.approxPolyDP(pts.astype(np.float32).reshape(-1, 1, 2), 0.9, True)[:, 0, :].astype(float)
        if len(simple) < 3:
            continue
        simple = densify(simple)
        ins, outs = beziers(simple)
        paths.append((simple, ins, outs))
    return paths


def svg_path(v, i, o):
    f = lambda x: f"{x:.1f}".rstrip("0").rstrip(".")
    d = [f"M{f(v[0][0])},{f(v[0][1])}"]
    n = len(v)
    for k in range(n):
        a, b = v[k], v[(k + 1) % n]
        c1 = (a[0] + o[k][0], a[1] + o[k][1])
        c2 = (b[0] + i[(k + 1) % n][0], b[1] + i[(k + 1) % n][1])
        d.append(f"C{f(c1[0])},{f(c1[1])} {f(c2[0])},{f(c2[1])} {f(b[0])},{f(b[1])}")
    return "".join(d) + "Z"


def main():
    img = Image.open(LOGO).convert("RGBA")
    cls = classify(img)
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">',
        "<!-- Generated by trace.py from the logo; build.py animates it. Layers bottom to top. -->",
    ]
    total = 0
    for k, ((name, _), m) in enumerate(zip(LAYERS, masks(cls))):
        hexc = logo_colour(img, cls, k)
        paths = trace(m)
        total += sum(len(p[0]) for p in paths)
        lines.append(f'<g id="{name}" fill="{hexc}" fill-rule="evenodd">')
        lines.append(f'<path d="{"".join(svg_path(*p) for p in paths)}"/>')
        lines.append("</g>")
    lines.append("</svg>")
    OUT.write_text("\n".join(lines) + "\n")
    print(f"{OUT.name}: {len(LAYERS)} layers, {total} points")


if __name__ == "__main__":
    main()
