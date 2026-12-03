"""Build the dachshund Lottie, `dachshund.json`, from the traced logo `parts.svg` (ADR 0008).

Run: python3 assets/dachshund/build.py  (standard library only; `just dachshund` also copies
the result into both apps).

Each layer of parts.svg becomes a Lottie shape group, one animated path per subpath. The comp
is in the logo's pixels, cropped to where the dog moves (`meta.origin` is the crop's top-left).

The motion is the Blender idle's (`idle.blend`), ported: five deformations of the logo, each a
displacement field in logo pixels (Blender's relative shape keys), mixed per frame by the
timeline below; breathing, as a scale from the feet; and the scratching hind leg, drawn as
capsules that rotate about the haunch.
Every frame is computed, then only the keyframes needed to stay within TOLERANCE are kept.
"""

import json
import math
import pathlib
import re
import xml.etree.ElementTree as ET

HERE = pathlib.Path(__file__).parent
PARTS = HERE / "parts.svg"
OUT = HERE / "dachshund.json"

FPS = 24
TOLERANCE = 1.0  # px in the logo (under 0.25 px on screen at 160 px): how far a dropped frame may be off
PAD = 16  # px of room round the dog's widest reach

# The segments the app model plays (doc 56), in order: (name, frames).
SEGMENTS = [("idle", 16 * FPS), ("idle-calm", 8 * FPS)]


# --- parts.svg ------------------------------------------------------------------------------


def parse_path(d):
    """Closed subpaths of an SVG path with absolute or relative M/L/C/Z, as
    (vertices, in-tangents, out-tangents) with tangents relative to their vertex."""
    tokens = re.findall(r"[MLCZmlcz]|-?\d*\.?\d+(?:e-?\d+)?", d)
    subpaths, pts, ctrl = [], [], []  # ctrl[k] = (out of k, in of k+1)
    cur = (0.0, 0.0)
    cmd = None
    i = 0

    def close():
        if not pts:
            return
        n = len(pts)
        if n > 1 and abs(pts[-1][0] - pts[0][0]) < 1e-6 and abs(pts[-1][1] - pts[0][1]) < 1e-6:
            pts.pop()
            n -= 1
        v = pts[:]
        outs, ins = [[0.0, 0.0] for _ in v], [[0.0, 0.0] for _ in v]
        for k, (c1, c2) in enumerate(ctrl[: len(v)]):
            a, b = v[k], v[(k + 1) % n]
            outs[k] = [c1[0] - a[0], c1[1] - a[1]]
            ins[(k + 1) % n] = [c2[0] - b[0], c2[1] - b[1]]
        subpaths.append((v, ins, outs))
        pts.clear()
        ctrl.clear()

    def num():
        nonlocal i
        x = float(tokens[i])
        i += 1
        return x

    while i < len(tokens):
        if tokens[i].isalpha():
            cmd = tokens[i]
            i += 1
            if cmd in "Zz":
                close()
                continue
        rel = cmd.islower()
        base = cur if rel else (0.0, 0.0)
        if cmd in "Mm":
            close()
            cur = (base[0] + num(), base[1] + num())
            pts.append(cur)
            cmd = "l" if rel else "L"
        elif cmd in "Ll":
            nxt = (base[0] + num(), base[1] + num())
            ctrl.append((cur, nxt))
            cur = nxt
            pts.append(cur)
        elif cmd in "Cc":
            c1 = (base[0] + num(), base[1] + num())
            c2 = (base[0] + num(), base[1] + num())
            nxt = (base[0] + num(), base[1] + num())
            ctrl.append((c1, c2))
            cur = nxt
            pts.append(cur)
    close()
    return subpaths


def load_parts():
    """[(layer name, '#rrggbb', subpaths)] bottom to top."""
    ns = {"svg": "http://www.w3.org/2000/svg"}
    root = ET.parse(PARTS).getroot()
    layers = []
    for g in root.findall("svg:g", ns):
        subs = []
        for p in g.findall("svg:path", ns):
            subs += parse_path(p.get("d"))
        layers.append((g.get("id"), g.get("fill"), subs))
    return layers


# --- the deformations (logo pixels, y down) ------------------------------------------------------


def smooth(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3 - 2 * t)


def gauss(px, py, cx, cy, sx, sy):
    return math.exp(-(((px - cx) / sx) ** 2 + ((py - cy) / sy) ** 2) / 2)


def rot(px, py, cx, cy, deg):
    """Turn about (cx, cy); deg > 0 is counter-clockwise on screen."""
    a = math.radians(deg)
    dx, dy = px - cx, py - cy
    return cx + dx * math.cos(a) + dy * math.sin(a), cy - dx * math.sin(a) + dy * math.cos(a)


def k_blink(px, py):
    """The eye closes column by column to a lid line, sagging a little at its middle."""
    cx, cy, ew, eh, lid, f, sag = 714.5, 361, 32, 41, 34, 0.2, 8
    q = 1 - ((px - cx) / ew) ** 2
    if q <= 0:
        return px, py
    hin = eh * math.sqrt(q)
    hout = hin + lid
    t = abs(py - cy)
    s = 1 if py >= cy else -1
    if t <= hin:
        nt = t * f
    elif t < hout:
        nt = f * hin + (t - hin) * (hout - f * hin) / (hout - hin)
    else:
        nt = t
    return px, cy + s * nt + sag * q * max(0.0, 1 - t / hout)


def k_hem(px, py):
    """The cloak's back tip lifts about a pivot behind the body."""
    pxv, pyv = 390, 610
    w = smooth((pxv - px) / 220) * smooth((835 - py) / 70) * smooth((py - 480) / 80)
    if w <= 0:
        return px, py
    a = math.radians(-9 * w)
    dx, dy = px - pxv, py - pyv
    return pxv + dx * math.cos(a) - dy * math.sin(a), pyv + dx * math.sin(a) + dy * math.cos(a)


def k_head(px, py):
    """The head and hood turn about the neck: positive lifts the nose."""
    w = smooth((570 - py) / 160) * smooth((px - 240) / 140)
    return rot(px, py, 640, 540, 7 * w) if w > 0 else (px, py)


def k_sniff(px, py):
    """The nose swells."""
    w = gauss(px, py, 915, 358, 48, 48)
    s = 1 + 0.12 * w
    return 915 + (px - 915) * s, 358 + (py - 358) * s


def k_ear(px, py):
    """The ear's tip swings back and up."""
    w = gauss(px, py, 550, 450, 58, 100) * smooth((py - 300) / 50)
    return rot(px, py, 585, 315, -10 * w) if w >= 0.01 else (px, py)


# Breathing moves the whole dog all the time, so it is a transform (a scale from the feet,
# BREATH of the height at full breath) rather than the Blender idle's `breath` shape key: one
# keyframe track instead of keyframes on every outline.
FEET = 880
BREATH = 0.009

KEYS = {"blink": k_blink, "hem": k_hem, "head": k_head, "sniff": k_sniff, "ear": k_ear}


# --- the timeline (frames from 1, as in Blender) ---------------------------------------------------

TAU = 2 * math.pi
SCRATCH = (222, 300)


def env(f, a, b, ramp=6):
    """0..1 between a and b, eased in and out over `ramp` frames."""
    if f <= a or f >= b:
        return 0.0
    return min(smooth((f - a) / ramp), smooth((b - f) / ramp))


def keys(f, pts):
    """Eased between (frame, value) points, 0 outside them."""
    if f <= pts[0][0] or f >= pts[-1][0]:
        return 0.0
    for (a, va), (b, vb) in zip(pts, pts[1:]):
        if a <= f <= b:
            return va + (vb - va) * smooth((f - a) / (b - a))
    return 0.0  # not reached


def wave(f, period, phase=0.0):
    return math.sin(TAU * (f - 1) / period + phase)


def breath(f):
    return (1 - math.cos(TAU * (f - 1) / 96)) / 2


def idle(f):
    """The full idle (16 s): sniffs, a curious tilt, two hem flicks, an ear scratch, blinks."""
    a, b = SCRATCH
    blink = max(
        keys(f, [(60, 0), (62, 1), (64, 1), (67, 0)]),
        keys(f, [(150, 0), (152, 1), (154, 1), (157, 0)]),
        keys(f, [(340, 0), (342, 1), (344, 1), (347, 0)]),
        0.9 * env(f, a + 4, b - 2, 5),  # eyes shut in bliss while scratching
    )
    sniff = env(f, 26, 52, 3) * (0.5 + 0.5 * math.sin(TAU * (f - 26) / 6.5))
    sniff += env(f, 306, 326, 3) * (0.5 + 0.5 * math.sin(TAU * (f - 306) / 6.5))
    head = 0.12 * wave(f, 96) + 0.45 * env(f, 20, 58, 8) - 0.8 * env(f, 88, 140, 10)
    # Chin up while scratched; only the ear shakes with the kicks (a shaking head or cloak
    # would put a keyframe on every outline every frame).
    head += 0.9 * env(f, a, b, 8) + 0.3 * env(f, 300, 330, 6)
    ear = keys(f, [(100, 0), (103, 1), (108, 0)]) + keys(f, [(116, 0), (119, 0.8), (124, 0)])
    ear += 0.7 * env(f, a + 6, b - 4, 4) * math.sin(TAU * (f - a) / 8)  # every other kick
    ear += keys(f, [(352, 0), (355, 0.9), (361, 0)])
    hem = 0.22 * wave(f, 96)  # the cloak sways with the nod: one swing, so few keyframes
    hem += keys(f, [(172, 0), (178, 1), (184, -0.3), (189, 0.9), (195, -0.25), (200, 0.08), (205, 0)])
    return {"breath": breath(f), "blink": blink, "hem": hem, "head": head, "sniff": sniff, "ear": ear}


def idle_calm(f):
    """The calm idle (8 s), for where the dog is always in view: breath, a blink, one ear twitch."""
    return {
        "breath": breath(f),
        "blink": keys(f, [(70, 0), (72, 1), (74, 1), (77, 0)]),
        "hem": 0.0,
        "head": 0.0,
        "sniff": 0.0,
        "ear": keys(f, [(150, 0), (153, 0.6), (158, 0)]),
    }


LEG_AWAY = (0.0, 20.0)  # scale 0: tucked out of sight


def leg(f):
    """The hind leg's (scale 0..1, angle in degrees counter-clockwise) at frame f of idle."""
    a, b = SCRATCH
    if f <= a or f >= b:
        return LEG_AWAY
    s = min(smooth((f - a) / 4), smooth((b - f) / 4))
    return s, 40 + 16 * math.sin(TAU * (f - a) / 4) * min(1, smooth((f - a) / 6))


TIMELINES = {"idle": idle, "idle-calm": idle_calm}


def weights_at(t):
    """Shape-key weights and the leg at comp frame t."""
    for name, n in SEGMENTS:
        if t < n:
            f = t + 1
            return TIMELINES[name](f), leg(f) if name == "idle" else LEG_AWAY
        t -= n
    return TIMELINES[SEGMENTS[0][0]](1), LEG_AWAY  # every segment starts at rest


# --- the leg (capsules about the haunch, in its own pixels: x along the leg) --------------------

HIP = (250, 795)
OUTLINE = 13  # px round each leg capsule


def capsule(x0, x1, r, y=0.0):
    k = 0.5523 * r
    v = [[x0, y - r], [x1, y - r], [x1 + r, y], [x1, y + r], [x0, y + r], [x0 - r, y]]
    i = [[-k, 0], [0, 0], [0, -k], [k, 0], [0, 0], [0, k]]
    o = [[0, 0], [k, 0], [0, k], [0, 0], [-k, 0], [0, -k]]
    return v, i, o


def leg_parts(colours):
    """Top to bottom: (name, colour, capsules)."""
    return [
        ("toes", colours["navy"], [capsule(150, 163, 4, 11), capsule(150, 163, 4, -11)]),
        ("paw", colours["cream"], [capsule(34, 128, 30), capsule(128, 134, 36)]),
        ("thigh", colours["caramel"], [capsule(0, 0, 46)]),
        ("outline", colours["navy"], [capsule(0, 0, 46 + OUTLINE), capsule(0, 128, 30 + OUTLINE), capsule(128, 134, 36 + OUTLINE)]),
    ]


# --- Lottie -----------------------------------------------------------------------------------


def colour(h):
    return [round(int(h[i : i + 2], 16) / 255, 4) for i in (1, 3, 5)] + [1]


def r1(x):
    """Whole logo pixels: half a pixel at most, a twelfth of a screen pixel at 160 px."""
    return int(round(x))


def shape(v, i, o):
    return {
        "c": True,
        "v": [[r1(x), r1(y)] for x, y in v],
        "i": [[r1(x), r1(y)] for x, y in i],
        "o": [[r1(x), r1(y)] for x, y in o],
    }


def static_transform():
    return {
        "ty": "tr",
        "p": {"a": 0, "k": [0, 0]},
        "a": {"a": 0, "k": [0, 0]},
        "s": {"a": 0, "k": [100, 100]},
        "r": {"a": 0, "k": 0},
        "o": {"a": 0, "k": 100},
    }


def layer(name, shapes, op, index):
    return {
        "ddd": 0,
        "ind": index,
        "ty": 4,
        "nm": name,
        "sr": 1,
        "ks": {
            "o": {"a": 0, "k": 100},
            "r": {"a": 0, "k": 0},
            "p": {"a": 0, "k": [0, 0, 0]},
            "a": {"a": 0, "k": [0, 0, 0]},
            "s": {"a": 0, "k": [100, 100, 100]},
        },
        "ao": 0,
        "shapes": shapes,
        "ip": 0,
        "op": op,
        "st": 0,
        "bm": 0,
    }


def mixed(points, w):
    """Points moved by the weighted shape keys, as Blender mixes relative keys."""
    out = []
    for (px, py), ds in points:
        x, y = px, py
        for name, (dx, dy) in ds.items():
            x += w[name] * dx
            y += w[name] * dy
        out.append((x, y))
    return out


def prepared(v, i, o):
    """Each vertex and tangent end, with every shape key's displacement there."""
    pts = []
    for (x, y), (ix, iy), (ox, oy) in zip(v, i, o):
        for p in ((x, y), (x + ix, y + iy), (x + ox, y + oy)):
            ds = {}
            for name, fn in KEYS.items():  # breath excluded: it is the layers' scale
                nx, ny = fn(*p)
                if abs(nx - p[0]) > 1e-4 or abs(ny - p[1]) > 1e-4:
                    ds[name] = (nx - p[0], ny - p[1])
            pts.append((p, ds))
    return pts


def as_shape(flat):
    """Back from [v, in-end, out-end, ...] to a Lottie path with relative tangents."""
    v, i, o = [], [], []
    for k in range(0, len(flat), 3):
        (x, y), (ix, iy), (ox, oy) = flat[k], flat[k + 1], flat[k + 2]
        v.append((x, y))
        i.append((ix - x, iy - y))
        o.append((ox - x, oy - y))
    return v, i, o


# Keyframe easings tried, as Lottie bezier handles (out x, out y, in x, in y): linear, and the
# sine eases, so one smooth swing between two extremes needs only its two ends.
EASINGS = [
    (0.0, 0.0, 1.0, 1.0),
    (0.445, 0.05, 0.55, 0.95),  # in-out (sine)
    (0.39, 0.575, 0.565, 1.0),  # out (sine)
    (0.47, 0.0, 0.745, 0.715),  # in (sine)
]


def ease(e, u):
    """Progress at time u (0..1) through a keyframe with easing e (a CSS-style cubic bezier)."""
    x1, y1, x2, y2 = e
    if (x1, y1, x2, y2) == (0.0, 0.0, 1.0, 1.0):
        return u
    lo, hi = 0.0, 1.0
    for _ in range(40):
        s = (lo + hi) / 2
        x = 3 * (1 - s) ** 2 * s * x1 + 3 * (1 - s) * s * s * x2 + s**3
        lo, hi = (s, hi) if x < u else (lo, s)
    s = (lo + hi) / 2
    return 3 * (1 - s) ** 2 * s * y1 + 3 * (1 - s) * s * s * y2 + s**3


def fits(frames, a, b, e, tol):
    """Whether easing e from frame a to b stays within tol of every frame between."""
    fa, fb = frames[a], frames[b]
    n = len(fa)
    for m in range(a + 1, b):
        u = ease(e, (m - a) / (b - a))
        fm = frames[m]
        for j in range(n):
            if abs(fa[j] + (fb[j] - fa[j]) * u - fm[j]) > tol:
                return False
    return True


def reduce(frames, must, tol=TOLERANCE):
    """The keyframes to keep, as (frame, easing to the next): the first and last frame, every
    frame in `must`, and enough between them that the eased interpolation stays within tol of
    every frame dropped."""
    keep = []
    a = 0
    last = len(frames) - 1
    while a < last:
        b, best = a + 1, EASINGS[0]
        while b < last and b not in must:
            e = next((e for e in EASINGS if fits(frames, a, b + 1, e, tol)), None)
            if e is None:
                break
            b, best = b + 1, e
        keep.append((a, best))
        a = b
    keep.append((last, None))
    return keep


def every_frame(parts):
    """The shape-key weights and leg at every comp frame (the loop's end included), and every
    subpath's points at every frame, flattened [x, y, in-end x, in-end y, out-end x, ...]."""
    total = sum(n for _, n in SEGMENTS)
    weights = [weights_at(t) for t in range(total + 1)]
    groups = []
    for name, hexc, subs in parts:
        paths = []
        for s in subs:
            pts = prepared(*s)
            paths.append([[c for p in mixed(pts, w) for c in p] for w, _ in weights])
        groups.append((name, hexc, paths))
    return weights, groups


def motion():
    """Every dog path at every frame, by path name: a list per frame of (vertex, in-handle end,
    out-handle end) in logo pixels, unscaled by the breath. What the saved keyframes must follow."""
    _, groups = every_frame(load_parts())
    return {
        f"{name}-{k}": [
            [((f[j], f[j + 1]), (f[j + 2], f[j + 3]), (f[j + 4], f[j + 5])) for j in range(0, len(f), 6)]
            for f in frames
        ]
        for name, _, paths in groups
        for k, frames in enumerate(paths)
    }


def build():
    parts = load_parts()
    total = sum(n for _, n in SEGMENTS)
    bounds = []  # segment boundaries every animation keeps a keyframe at
    t = 0
    for _, n in SEGMENTS:
        bounds.append(t)
        t += n
    must = set(bounds)
    weights, groups = every_frame(parts)
    xs = [x for _, _, paths in groups for frames in paths for f in frames for x in f[0::6]]
    ys = [y for _, _, paths in groups for frames in paths for f in frames for y in f[1::6]]

    colours = {name: hexc for name, hexc, _ in parts}
    legs = [lg for _, lg in weights]
    for sc, ang in legs:
        if sc > 0:
            a = math.radians(ang)
            for x, y in ((0, 0), (170 + OUTLINE, 0), (170 + OUTLINE, 36 + OUTLINE), (170 + OUTLINE, -36 - OUTLINE)):
                xs.append(HIP[0] + sc * (x * math.cos(a) + y * math.sin(a)))
                ys.append(HIP[1] - sc * (x * math.sin(a) - y * math.cos(a)))
    x0, y0 = math.floor(min(xs)) - PAD, math.floor(min(ys)) - PAD
    x1, y1 = math.ceil(max(xs)) + PAD, math.ceil(max(ys)) + PAD

    layers = []
    # The leg is in front of the dog, so first (Lottie draws the first layer on top).
    leg_scale = [[round(100 * sc, 1)] * 2 for sc, _ in legs]
    leg_angle = [round(-ang, 1) for _, ang in legs]  # Lottie turns clockwise
    keep_s = reduce([[v[0]] for v in leg_scale], must, 0.5)
    keep_r = reduce([[v] for v in leg_angle], must, 0.5)
    leg_groups = []
    for name, hexc, caps in leg_parts(colours):
        items = [{"ty": "sh", "nm": f"leg-{name}-{k}", "ks": {"a": 0, "k": shape(*c)}} for k, c in enumerate(caps)]
        items.append({"ty": "fl", "c": {"a": 0, "k": colour(hexc)}, "o": {"a": 0, "k": 100}, "r": 1})
        items.append(static_transform())
        leg_groups.append({"ty": "gr", "nm": f"leg-{name}", "it": items})
    leg_layer = layer("leg", leg_groups, total, 1)
    leg_layer["ks"]["p"] = {"a": 0, "k": [HIP[0] - x0, HIP[1] - y0, 0]}
    leg_layer["ks"]["r"] = keyed(leg_angle, keep_r, lambda v: [v])
    leg_layer["ks"]["s"] = keyed(leg_scale, keep_s, lambda v: v + [100])
    layers.append(leg_layer)

    breath_scale = [[100.0, round(100 * (1 + BREATH * w["breath"]), 2)] for w, _ in weights]
    keep_b = reduce([[v[1] * (FEET - y0) / 100] for v in breath_scale], must)
    for idx, (name, hexc, paths) in enumerate(reversed(groups), start=2):
        items = []
        for k, frames in enumerate(paths):
            keep = reduce(frames, must)
            items.append({"ty": "sh", "nm": f"{name}-{k}", "ks": keyed(frames, keep, lambda f: shape(*as_shape(list(zip(f[::2], f[1::2])))))})
        items.append({"ty": "fl", "c": {"a": 0, "k": colour(hexc)}, "o": {"a": 0, "k": 100}, "r": 2})
        items.append(static_transform())
        dog = layer(name, [{"ty": "gr", "nm": name, "it": items}], total, idx)
        dog["ks"]["a"] = {"a": 0, "k": [0, FEET, 0]}
        dog["ks"]["p"] = {"a": 0, "k": [-x0, FEET - y0, 0]}
        dog["ks"]["s"] = keyed(breath_scale, keep_b, lambda v: v + [100])
        layers.append(dog)

    markers = []
    for (name, n), t in zip(SEGMENTS, bounds):
        markers.append({"tm": t, "cm": name, "dr": n})
    return {
        "v": "5.7.0",
        "fr": FPS,
        "ip": 0,
        "op": total,
        "w": x1 - x0,
        "h": y1 - y0,
        "nm": "dachshund",
        "ddd": 0,
        "assets": [],
        "layers": layers,
        "markers": markers,
        "meta": {"origin": [x0, y0], "generator": "assets/dachshund/build.py"},
    }


def keyed(values, keep, encode):
    """A Lottie property: static if it never changes, else eased keyframes at `keep`."""
    enc = [encode(values[k]) for k, _ in keep]
    if all(e == enc[0] for e in enc):
        return {"a": 0, "k": enc[0]}
    ks = []
    for (k, easing), e in zip(keep, enc):
        key = {"t": k, "s": [e] if isinstance(e, dict) else e}
        if easing is not None:
            ox, oy, ix, iy = easing
            if isinstance(e, dict):
                key["o"], key["i"] = {"x": ox, "y": oy}, {"x": ix, "y": iy}
            else:
                key["o"], key["i"] = {"x": [ox], "y": [oy]}, {"x": [ix], "y": [iy]}
        ks.append(key)
    return {"a": 1, "k": ks}


def main():
    doc = build()
    OUT.write_text(json.dumps(doc, separators=(",", ":")))
    return doc


if __name__ == "__main__":
    main()
    print(f"{OUT.name}: {OUT.stat().st_size / 1024:.0f} KB")
