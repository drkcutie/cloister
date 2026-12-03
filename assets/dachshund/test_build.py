"""Tests for the dachshund Lottie (ADR 0008). Run: python3 -m unittest assets/dachshund/test_build.py
(or `just dachshund`, which builds, tests and copies it into the apps).

They read the built `dachshund.json` the way a player would: a small reader here evaluates its
shapes at a frame and rasterises them, independent of how build.py made them. Needs numpy,
scipy and Pillow (build.py itself needs only the standard library)."""

import json
import pathlib
import sys
import unittest

import numpy as np
from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
sys.path.insert(0, str(HERE))

import build as b  # noqa: E402  (needs assets/dachshund on the path, above)
LOGO = HERE.parent / "logo" / "logo-dachshund-transparent-1024.png"
OUT = HERE / "dachshund.json"

PALETTE = {
    "navy": (1, 38, 51),
    "teal": (3, 119, 131),
    "highlight": (43, 163, 174),
    "cream": (251, 241, 217),
    "caramel": (239, 167, 101),
    "gold": (254, 212, 114),
}


_built = None


def build():
    """Build once per test run, and read the file back as a player would."""
    global _built
    if _built is None:
        b.main()
        _built = json.loads(OUT.read_text())
    return _built


# --- a minimal Lottie reader: path shapes, flat fills, layer position offset ------------------


def eased(key, u):
    """Progress through a keyframe at time u, by its bezier easing (Newton's method on x)."""
    if "o" not in key:
        return u
    first = lambda v: v[0] if isinstance(v, list) else v
    x1, y1 = first(key["o"]["x"]), first(key["o"]["y"])
    x2, y2 = first(key["i"]["x"]), first(key["i"]["y"])
    bez = lambda s, p1, p2: 3 * (1 - s) ** 2 * s * p1 + 3 * (1 - s) * s * s * p2 + s**3
    dbez = lambda s, p1, p2: 3 * (1 - s) ** 2 * p1 + 6 * (1 - s) * s * (p2 - p1) + 3 * s * s * (1 - p2)
    s = u
    for _ in range(20):
        d = dbez(s, x1, x2)
        if abs(d) < 1e-9:
            break
        s = min(1.0, max(0.0, s - (bez(s, x1, x2) - u) / d))
    return bez(s, y1, y2)


def value_at(prop, t):
    """An animated or static property at frame t, eased between keyframes."""
    if not prop.get("a"):
        return prop["k"]
    keys = prop["k"]
    if t <= keys[0]["t"]:
        return keys[0]["s"][0] if isinstance(keys[0]["s"], list) and isinstance(keys[0]["s"][0], dict) else keys[0]["s"]
    for a, b in zip(keys, keys[1:]):
        if a["t"] <= t <= b["t"]:
            u = eased(a, (t - a["t"]) / (b["t"] - a["t"]) if b["t"] > a["t"] else 0.0)
            sa, sb = a["s"], b["s"]
            if isinstance(sa, list) and sa and isinstance(sa[0], dict):
                sa, sb = sa[0], sb[0]
                return {
                    "c": sa["c"],
                    **{
                        k: [
                            [pa[0] + (pb[0] - pa[0]) * u, pa[1] + (pb[1] - pa[1]) * u]
                            for pa, pb in zip(sa[k], sb[k])
                        ]
                        for k in ("v", "i", "o")
                    },
                }
            return [x + (y - x) * u for x, y in zip(sa, sb)]
    last = keys[-1]["s"]
    return last[0] if isinstance(last, list) and last and isinstance(last[0], dict) else last


def flatten(path, steps=8):
    v, i, o = path["v"], path["i"], path["o"]
    pts = []
    n = len(v)
    for k in range(n if path["c"] else n - 1):
        p0, p3 = v[k], v[(k + 1) % n]
        p1 = (p0[0] + o[k][0], p0[1] + o[k][1])
        p2 = (p3[0] + i[(k + 1) % n][0], p3[1] + i[(k + 1) % n][1])
        for s in range(steps):
            u = s / steps
            a, b, c, d = (1 - u) ** 3, 3 * u * (1 - u) ** 2, 3 * u * u * (1 - u), u**3
            pts.append(
                (
                    a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
                    a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1],
                )
            )
    return pts


def transform_at(ks, t):
    """(anchor, position, rotation degrees, scale %) of a layer or group at frame t."""
    a = value_at(ks.get("a", {"k": [0, 0]}), t)
    p = value_at(ks.get("p", {"k": [0, 0]}), t)
    r = value_at(ks.get("r", {"k": 0}), t)
    s = value_at(ks.get("s", {"k": [100, 100]}), t)
    r = r[0] if isinstance(r, list) else r
    return a, p, r, s


def apply(tf, pts):
    (ax, ay), (px, py), r, (sx, sy) = tf[0][:2], tf[1][:2], tf[2], tf[3][:2]
    c, s = np.cos(np.radians(r)), np.sin(np.radians(r))
    out = []
    for x, y in pts:
        x, y = (x - ax) * sx / 100, (y - ay) * sy / 100
        out.append((x * c - y * s + px, x * s + y * c + py))
    return out


def render(doc, t, scale=1):
    """RGBA image of the comp at frame t: layers bottom-up, each group's paths filled by its
    fill rule (even-odd, or non-zero approximated as the union of the paths)."""
    w, h = doc["w"] * scale, doc["h"] * scale
    canvas = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    for layer in reversed(doc["layers"]):
        if not (layer.get("ip", 0) <= t < layer.get("op", 1e9)):
            continue
        ltf = transform_at(layer["ks"], t)
        for group in reversed(layer["shapes"]):
            items = group["it"]
            gtf = next((transform_at(x, t) for x in items if x["ty"] == "tr"), None)
            fill = next(x for x in items if x["ty"] == "fl")
            rgb = tuple(int(round(c * 255)) for c in value_at(fill["c"], t)[:3])
            mask = Image.new("1", (w, h), 0)
            for sh in (x for x in items if x["ty"] == "sh"):
                pts = flatten(value_at(sh["ks"], t))
                if gtf:
                    pts = apply(gtf, pts)
                pts = apply(ltf, pts)
                one = Image.new("1", (w, h), 0)
                ImageDraw.Draw(one).polygon([(x * scale, y * scale) for x, y in pts], fill=1)
                combine = np.logical_xor if fill.get("r", 1) == 2 else np.logical_or  # even-odd or non-zero
                mask = Image.fromarray(combine(np.array(mask), np.array(one)))
            canvas.paste(Image.new("RGBA", (w, h), rgb + (255,)), (0, 0), mask)
    return canvas


def classes(rgba):
    """Each pixel's nearest palette colour (index), -1 where transparent."""
    a = np.asarray(rgba).astype(float)
    pal = np.array(list(PALETTE.values()), float)
    d = ((a[..., None, :3] - pal) ** 2).sum(-1)
    out = d.argmin(-1)
    out[a[..., 3] < 128] = -1
    return out


class RestPose(unittest.TestCase):
    """Frame 0 (and the reduce-motion still) is the logo itself."""

    @classmethod
    def setUpClass(cls):
        cls.doc = build()

    def test_the_first_frame_draws_the_logo(self):
        doc = self.doc
        ox, oy = doc.get("meta", {}).get("origin", [0, 0])
        drawn = classes(render(doc, 0))
        logo = classes(Image.open(LOGO).convert("RGBA"))
        logo = logo[oy : oy + doc["h"], ox : ox + doc["w"]]
        # Compare away from colour edges, where anti-aliasing makes the class ambiguous.
        from scipy.ndimage import binary_erosion

        interior = np.zeros(logo.shape, bool)
        for k in range(-1, len(PALETTE)):
            interior |= binary_erosion(logo == k, iterations=2)
        agree = (drawn == logo)[interior].mean()
        self.assertGreater(agree, 0.995, f"only {agree:.4f} of interior pixels match the logo")


class Segments(unittest.TestCase):
    """The named segments the app model plays (doc 56): idle 16 s, idle-calm 8 s, at 24 fps."""

    @classmethod
    def setUpClass(cls):
        cls.doc = build()
        cls.markers = {m["cm"]: (m["tm"], m["dr"]) for m in cls.doc["markers"]}

    def test_idle_and_idle_calm_are_named_segments_of_the_agreed_length(self):
        self.assertEqual(self.doc["fr"], 24)
        self.assertEqual(self.markers["idle"][1], 16 * 24)
        self.assertEqual(self.markers["idle-calm"][1], 8 * 24)
        end = max(tm + dr for tm, dr in self.markers.values())
        self.assertEqual(self.doc["op"], end)

    def test_each_segment_starts_at_rest_and_loops_back_to_it(self):
        # A segment's last keyframe is the next segment's first, so every segment must start at
        # the logo's rest pose (all shape keys 0, the leg tucked away), and its own frame after
        # the last must be that same rest pose, or it jumps when it loops.
        rest = {name: 0.0 for name in b.KEYS} | {"breath": 0.0}
        for name, n in b.SEGMENTS:
            timeline = b.TIMELINES[name]
            for f in (1, n + 1):
                pose = timeline(f)
                for key, want in rest.items():
                    self.assertAlmostEqual(pose[key], want, 6, f"{name} frame {f}: {key} is {pose[key]}")
            if name == "idle":
                self.assertEqual(b.leg(1)[0], 0.0)
                self.assertEqual(b.leg(n + 1)[0], 0.0)

    def test_each_segment_moves(self):
        for name, (tm, dr) in self.markers.items():
            rest = np.asarray(render(self.doc, tm))
            frames = [np.asarray(render(self.doc, tm + f)) for f in range(0, dr, 12)]
            most = max((np.abs(rest.astype(int) - f.astype(int)).sum(-1) > 0).mean() for f in frames)
            self.assertGreater(most, 0.01, f"{name} barely moves")

    def test_the_file_stays_small(self):
        import zlib

        raw = OUT.read_bytes()
        self.assertLess(len(raw), 2_000_000, "raw JSON: what a player parses")
        self.assertLess(len(zlib.compress(raw, 9)), 300_000, "compressed: what the APK and git carry")


class Keyframes(unittest.TestCase):
    """Only some frames are saved; played back, they follow the full motion closely."""

    @classmethod
    def setUpClass(cls):
        cls.doc = build()

    def test_saved_keyframes_follow_every_frame_of_the_motion(self):
        # Within the tolerance, plus rounding to whole pixels: half a pixel for a vertex, and a
        # pixel for a handle's end (its vertex and its offset are each rounded).
        limits = (b.TOLERANCE + 0.5 + 1e-6, b.TOLERANCE + 1.0 + 1e-6)
        paths = {
            it["nm"]: it["ks"]
            for layer in self.doc["layers"]
            for g in layer["shapes"]
            for it in g["it"]
            if it["ty"] == "sh"
        }
        worst = (0.0, None, None)
        for name, frames in b.motion().items():
            for t, want in enumerate(frames):
                got = value_at(paths[name], t)
                self.assertEqual(len(got["v"]), len(want), name)
                for (vx, vy), (ix, iy), (ox, oy), (v, i_end, o_end) in zip(got["v"], got["i"], got["o"], want):
                    pairs = (((vx, vy), v, 0), ((vx + ix, vy + iy), i_end, 1), ((vx + ox, vy + oy), o_end, 1))
                    for (gx, gy), (x, y), kind in pairs:
                        over = max(abs(gx - x), abs(gy - y)) - limits[kind]
                        if over > worst[0]:
                            worst = (over, name, t)
        self.assertLessEqual(worst[0], 0, f"{worst[1]} is {worst[0]:.2f} px past its limit at frame {worst[2]}")

if __name__ == "__main__":
    unittest.main()
