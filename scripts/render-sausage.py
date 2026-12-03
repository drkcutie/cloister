"""The sausage progress bar's dachshund, built and rendered in Blender (doc 58).

The whole dog is built here from code, so the scene can always be rebuilt from scratch:

    # rebuild assets/dachshund/sausage.blend and render every frame
    /Applications/Blender.app/Contents/MacOS/Blender -b -P scripts/render-sausage.py -- render

    # rebuild only (for a look in Blender), posed at 50%
    ... -P scripts/render-sausage.py -- build 0.5

It renders 3D that looks 2D: a flat side view, flat colours from the logo, no lighting, and a
navy outline from an inverted hull on every part. Output goes to
desktop/crates/cloister-app/assets/dachshund/frames/sausage/, and the layout the app needs
(where each layer sits) to desktop/crates/cloister-app/src/sausage_layout.rs.

Coordinates are the reference drawing's pixels (assets/dachshund/sausage-reference.png): x to the
right, y down. 100 reference px = 1 Blender unit.
"""

import math
import os
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__) if "__file__" in dir() else ".", ".."))
if not os.path.isdir(os.path.join(REPO, "assets")):
    REPO = os.environ.get("CLOISTER_REPO", REPO)
BLEND = os.path.join(REPO, "assets/dachshund/sausage.blend")
OUT = os.path.join(REPO, "desktop/crates/cloister-app/assets/dachshund/frames/sausage")
LAYOUT_RS = os.path.join(REPO, "desktop/crates/cloister-app/src/sausage_layout.rs")
LAYOUT_KT = os.path.join(REPO, "android/app/src/main/kotlin/dev/cloister/app/ui/SausageLayout.kt")

# --- What doc 58 fixes ------------------------------------------------------------------------

STEPS = 50  # progress steps, 0% .. 100%
SWAY_FRAMES = 12  # the sway loop, 12 fps
WAG_FRAMES = 12  # the tail wag loop, 12 fps
SETTLE_FRAMES = 6  # the ending: the wave settles flat, 0.5 s
WAVE = 700  # the slither's wavelength, reference px
WAVE_AMP = 20  # how far the body rises and dips, reference px
WAVE_RAMP = 160  # the wave fades in over this far from the head and the rear
CAPE_WAVE = 330  # the cape's ripple: shorter than the slither and twice as fast
CAPE_HEM = 16  # how far the cape's hem flutters, in degrees around the body
CAPE_LIFT = 16  # how far the cape billows off the back, reference px

# The track the dog spans at 100%: the session column's widest (880 pt), rendered at 2x.
SCALE = 2
TRACK_PT = 880
DOG_HEIGHT_PT = 56

# --- Reference drawing (px) -------------------------------------------------------------------

REF_TOP, REF_BOTTOM = 330, 785  # the dog's full height, margin included
PX_PER_PT = (REF_BOTTOM - REF_TOP) / DOG_HEIGHT_PT  # reference px per screen point
BODY_Y = 655  # the body tube's centre line
BODY_R = 82  # its radius, inside the outline
BODY_DEPTH = 1.18  # cross-section is a little wider than tall
OUTLINE = 13  # outline width
HEAD_JOIN = 360  # the body tube starts here, under the head layer
REAR_JOIN = 150  # ... and ends this far into the rear layer
REAR_X = 1190  # the rear layer's left edge in the reference

# Cross-section bands, by angle from the top (degrees): cloak on top, a navy seam, cream below.
CLOAK_DEG = 92
SEAM_DEG = 103

COLOURS = {
    "navy": "#01202a",
    "teal": "#04818c",
    "teal_light": "#13a3ad",
    "cream": "#fdf2dc",
    "orange": "#fbae5d",
    "gold": "#fed768",
    "white": "#ffffff",
}


def srgb(hexstr):
    h = hexstr.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(h[i : i + 2], 16) / 255
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


def P(x, y, depth=0.0):
    """Reference px to Blender: x right, z up, depth toward the back (camera looks along +y)."""
    return Vector((x / 100, depth / 100, -y / 100))


# --- Scene ------------------------------------------------------------------------------------


def material(name):
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.diffuse_color = srgb(COLOURS[name])
    mat.use_backface_culling = True
    return mat


def reset_scene():
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob, do_unlink=True)
    for coll in list(bpy.data.collections):
        bpy.data.collections.remove(coll)
    for mesh in list(bpy.data.meshes):
        bpy.data.meshes.remove(mesh)
    scene = bpy.context.scene
    try:
        scene.render.engine = "BLENDER_WORKBENCH"
    except TypeError as err:
        raise SystemExit(f"Workbench missing: {err}")
    shading = scene.display.shading
    shading.light = "FLAT"
    shading.color_type = "MATERIAL"
    shading.show_backface_culling = True
    shading.show_object_outline = False
    shading.show_cavity = False
    shading.show_shadows = False
    shading.show_specular_highlight = False
    scene.display.render_aa = "16"
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.compression = 100
    for name in COLOURS:
        material(name)


def collection(name):
    coll = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(coll)
    return coll


def outlined(ob, mat_names, outline=OUTLINE):
    """Give an object its materials and an inverted-hull outline."""
    for m in mat_names:
        ob.data.materials.append(material(m))
    ob.data.materials.append(material("navy"))
    for poly in ob.data.polygons:
        poly.use_smooth = True
    if outline:
        mod = ob.modifiers.new("outline", "SOLIDIFY")
        mod.thickness = outline / 100
        mod.offset = 1.0
        mod.use_flip_normals = True
        mod.use_rim = False
        mod.material_offset = len(mat_names)
    return ob


def blob(coll, name, x, y, rx, ry, rz=None, depth=0.0, mat="cream", rot=0.0, outline=OUTLINE):
    """An ellipsoid at reference px (x, y), radii in px, rotated rot degrees (clockwise)."""
    rz = rz if rz is not None else min(rx, ry)
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=64, v_segments=32, radius=1.0)
    bm.to_mesh(mesh)
    bm.free()
    ob = bpy.data.objects.new(name, mesh)
    coll.objects.link(ob)
    ob.location = P(x, y, depth)
    ob.scale = (rx / 100, rz / 100, ry / 100)
    ob.rotation_euler = (0, math.radians(rot), 0)
    return outlined(ob, [mat], outline)


def tube(coll, name, pts, radii, depth=0.0, mat="cream", outline=OUTLINE):
    """A round tube through reference px points, radius in px at each point, capped round."""
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    seg = 32
    rings = []
    path = [P(x, y, depth) for x, y in pts]
    for i, (c, r) in enumerate(zip(path, radii)):
        a = path[max(i - 1, 0)]
        b = path[min(i + 1, len(path) - 1)]
        t = (b - a).normalized()
        n = t.cross(Vector((0, 1, 0))).normalized()
        bnorm = t.cross(n).normalized()
        rings.append([bm.verts.new(c + (n * math.cos(k / seg * 2 * math.pi) + bnorm * math.sin(k / seg * 2 * math.pi)) * r / 100) for k in range(seg)])
    for r0, r1 in zip(rings, rings[1:]):
        for k in range(seg):
            bm.faces.new((r0[k], r0[(k + 1) % seg], r1[(k + 1) % seg], r1[k]))
    for ring, end in ((rings[0], path[0]), (rings[-1], path[-1])):
        cap = bm.verts.new(end)
        for k in range(seg):
            bm.faces.new((ring[k], ring[(k + 1) % seg], cap) if ring is rings[-1] else (ring[(k + 1) % seg], ring[k], cap))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    ob = bpy.data.objects.new(name, mesh)
    coll.objects.link(ob)
    return outlined(ob, [mat], outline)


# --- The parts --------------------------------------------------------------------------------
#
# Depth: smaller is nearer the camera. Each part's outline hides what's behind it, so parts in
# front draw their own edge over the ones behind, as the drawing does.
#
# The neck (head layer), body (body layer) and rump (rear layer) are one banded tube, cut into
# three: the same cross-section and bands, so the layers meet without a seam. Only the body's
# middle winds; the ends where it meets the other layers stay upright.


BANDS = {}


def ring_angles(cloak_deg, seg):
    """A ring's vertex angles (radians, 0 = top), laid out so the cloak's hem and the seam's
    edges always fall on a vertex: a hem that moves along the body stays a smooth line.
    Fills BANDS[seg], each face's band (0 cloak, 1 cream, 2 seam), the same for every ring."""
    n_seam = max(2, seg // 24)
    n_cloak = seg // 2
    n_cream = seg - n_cloak - 2 * n_seam
    seam = SEAM_DEG - CLOAK_DEG
    # Each run: start angle, end angle, vertex count, band.
    runs = [
        (-cloak_deg, cloak_deg, n_cloak, 0),
        (cloak_deg, cloak_deg + seam, n_seam, 2),
        (cloak_deg + seam, 360 - cloak_deg - seam, n_cream, 1),
        (360 - cloak_deg - seam, 360 - cloak_deg, n_seam, 2),
    ]
    angles, bands = [], []
    for a0, a1, n, band in runs:
        for i in range(n):
            angles.append(math.radians(a0 + (a1 - a0) * i / n))
            bands.append(band)
    BANDS[seg] = bands
    return angles


def band_tube(coll, name, path, radius, turn=lambda u: 0.0, cap_start=False, cap_end=False, cloak_until=None, step=6, seg=120, cloak_deg=lambda x: CLOAK_DEG, lift=lambda x: 0.0):
    """A tube with the body's bands along a path of reference px points.

    radius(u) gives the radius at u (0 start .. 1 end), turn(u) the wind in radians. A capped
    end rounds off; an open end is meant to hide under another layer. cloak_until(phi) is the x
    where the cloak stops (the rump's rounded cloak hem). cloak_deg(x) is how far around the cloak
    reaches at x, and lift(x) how far it billows off the back there (the cape in the wind)."""
    pts = [Vector((x, y)) for x, y in path]
    seglens = [(b - a).length for a, b in zip(pts, pts[1:])]
    total = sum(seglens)

    def at(s):
        for a, b, l in zip(pts, pts[1:], seglens):
            if s <= l or b is pts[-1]:
                t = (b - a).normalized()
                return a + (b - a) * min(s / l, 1.0), t
            s -= l

    r_end = radius(1.0)
    cap0 = radius(0.0) * 0.65 if cap_start else 0
    cap1 = r_end * 0.65 if cap_end else 0
    # Ring positions: every 6 px, denser in the caps.
    ss = []
    if cap0:
        ss += [cap0 * (1 - math.cos(k / 12 * math.pi / 2)) for k in range(12)]
    s = cap0
    while s < total - cap1:
        ss.append(s)
        s += step
    # A ring a sliver from the last one leaves faces too thin to face any way, and the
    # outline shows through them as a speck.
    if ss and total - cap1 - ss[-1] < step / 2:
        ss.pop()
    ss.append(total - cap1)
    if cap1:
        ss += [total - cap1 + cap1 * math.sin(k / 12 * math.pi / 2) for k in range(1, 13)]

    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    rings, xs = [], []
    for s in ss:
        u = s / total
        c, t = at(s)
        up = Vector((t.y, -t.x))  # perpendicular, pointing up the drawing (y down)
        r = radius(u)
        if cap0 and s < cap0:
            r *= math.sqrt(max(0.0, 1 - ((cap0 - s) / cap0) ** 2))
        if cap1 and s > total - cap1:
            r *= math.sqrt(max(0.0, 1 - ((s - (total - cap1)) / cap1) ** 2))
        r = max(r, 0.5)
        th = turn(u)
        billow = lift(c.x)
        ring = []
        for k, phi in enumerate(ring_angles(cloak_deg(c.x), seg)):
            rv = r + billow * max(0.0, math.cos(phi)) if billow else r
            a = math.cos(phi) * rv
            d = math.sin(phi) * rv * BODY_DEPTH
            ar = a * math.cos(th) - d * math.sin(th)
            dr = a * math.sin(th) + d * math.cos(th)
            p2 = c + up * ar
            ring.append(bm.verts.new(P(p2.x, p2.y, dr)))
        rings.append(ring)
        xs.append(c.x)
    for i, (r0, r1) in enumerate(zip(rings, rings[1:])):
        x = (xs[i] + xs[i + 1]) / 2
        angles = ring_angles(cloak_deg(x), seg)
        for k in range(seg):
            f = bm.faces.new((r0[k], r1[k], r1[(k + 1) % seg], r0[(k + 1) % seg]))
            band = BANDS[seg][k]
            phi = math.degrees((angles[k] + angles[(k + 1) % seg] + (2 * math.pi if k == seg - 1 else 0)) / 2) % 360
            dd = min(phi, 360 - phi)
            if cloak_until is not None:
                hem = cloak_until(math.radians(dd))
                if x > hem + 13:
                    band = 1
                elif x > hem and band == 0:
                    band = 2
            f.material_index = band
    for ring in (rings[0], rings[-1]):
        cv = bm.verts.new(sum((v.co for v in ring), Vector()) / seg)
        for k in range(seg):
            bm.faces.new((ring[k], ring[(k + 1) % seg], cv)).material_index = 1
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    ob = bpy.data.objects.new(name, mesh)
    coll.objects.link(ob)
    # teal, cream, navy (the seam), then the outline's navy.
    return outlined(ob, ["teal", "cream", "navy"])


def build_body(coll, length_px, phase, amp=1.0):
    """The body: from HEAD_JOIN, length_px long, slithering like a snake, its cloak streaming
    like a cape in the wind. Both waves run from head to tail (phase 0..1 is one loop); amp
    scales them (0 is flat and still)."""
    rear_left = HEAD_JOIN + length_px - REAR_JOIN

    def fade(d):
        e = min(max(d / WAVE_RAMP, 0.0), 1.0)
        return e * e * (3 - 2 * e)

    def env(x):
        # Still under the head and rear layers, so they cover a body that matches them; the
        # waves fade in between. The two fades multiply (not min), so a short body has no crease
        # in the middle for the outline to poke through.
        return amp * fade(x - HEAD_W) * fade(rear_left - x)

    def cape(x):
        return math.sin(2 * math.pi * (x / CAPE_WAVE - 2 * phase))

    path = []
    x = HEAD_JOIN
    while True:
        rise = WAVE_AMP * env(x) * math.sin(2 * math.pi * (x / WAVE - phase))
        path.append((x, BODY_Y - rise))
        if x >= HEAD_JOIN + length_px:
            break
        x = min(x + 6, HEAD_JOIN + length_px)
    return band_tube(
        coll,
        "body",
        path,
        lambda u: BODY_R,
        step=6,
        seg=72,
        cloak_deg=lambda x: CLOAK_DEG + CAPE_HEM * env(x) * cape(x),
        lift=lambda x: CAPE_LIFT * env(x) * (0.5 + 0.5 * cape(x - CAPE_WAVE / 4)),
    )


def build_head(coll):
    # Far front paw, behind everything.
    blob(coll, "paw_far", 330, 742, 42, 20, rz=30, depth=90)
    # Chest and near front leg, down to the paw.
    blob(coll, "chest", 250, 690, 62, 62, rz=60, depth=-20)
    blob(coll, "chest_patch", 205, 705, 18, 28, rz=10, depth=-90, mat="orange", outline=0)
    blob(coll, "paw_near", 240, 742, 48, 20, rz=30, depth=-40)
    # The neck: the body's bands rising to the clasp, so the cape is the cloak's front.
    band_tube(
        coll,
        "neck",
        [(x, 592 + (BODY_Y - 592) * (1 - (1 - min((x - 205) / 265, 1.0)) ** 2)) for x in range(205, HEAD_W + 61, 5)],
        lambda u: BODY_R * (0.72 + 0.28 * min(u * 2.2, 1.0)),
        cap_start=True,
    )
    blob(coll, "belly_patch", 405, 695, 70, 34, rz=20, depth=-110, mat="orange", outline=0)
    # The hood's back, over the neck and sloping into the cloak.
    blob(coll, "hood_back", 332, 450, 140, 94, rz=100, depth=60, mat="teal", rot=6)
    # Head and snout.
    blob(coll, "head", 215, 470, 102, 92, rz=95, depth=0)
    blob(coll, "snout", 125, 485, 72, 44, rz=60, depth=-20, rot=14)
    blob(coll, "nose", 82, 470, 22, 20, rz=20, depth=-60, mat="navy", outline=0)
    blob(coll, "eye_patch", 212, 452, 55, 58, rz=30, depth=-80, mat="orange", outline=0)
    blob(coll, "eye", 190, 470, 17, 21, rz=10, depth=-110, mat="navy", outline=0)
    blob(coll, "eye_shine", 185, 460, 5, 5, rz=3, depth=-125, mat="white", outline=0)
    # The hood's cap over the crown.
    blob(coll, "hood", 252, 405, 125, 42, rz=100, depth=-40, mat="teal", rot=-12)
    blob(coll, "hood_shine", 305, 378, 62, 9, rz=10, depth=-150, mat="teal_light", outline=0, rot=8)
    # The ear, hanging in the hood's opening.
    blob(coll, "ear", 292, 508, 40, 70, rz=18, depth=-120, mat="orange", rot=-14)
    # The scarf knot and its gold clasp.
    blob(coll, "scarf_top", 185, 610, 30, 22, rz=15, depth=-120, mat="teal", rot=-30)
    blob(coll, "scarf_tail", 190, 655, 22, 42, rz=15, depth=-125, mat="teal", rot=25)
    blob(coll, "clasp", 230, 605, 22, 22, rz=14, depth=-160, mat="gold")


def build_rear(coll, wag):
    """The rump, back legs and tail. wag is the tail's angle in degrees (0 = raised, centred)."""
    blob(coll, "back_paw_far", 1378, 742, 46, 20, rz=30, depth=90)
    # Tail, from its root under the cloak's hem, curving up. Pivots at the root.
    root = (1350, 600)
    pts = [(1350, 600), (1395, 560), (1428, 505), (1444, 455), (1446, 420)]
    radii = [36, 32, 26, 18, 11]
    a = math.radians(wag)
    rp = []
    for x, y in pts:
        dx, dy = x - root[0], y - root[1]
        rp.append((root[0] + dx * math.cos(a) - dy * math.sin(a), root[1] + dx * math.sin(a) + dy * math.cos(a)))
    tube(coll, "tail", rp, radii, depth=50)
    mid = rp[2]
    blob(coll, "tail_patch", mid[0] - 6, mid[1] + 8, 11, 34, rz=8, depth=10, mat="orange", outline=0, rot=25 + wag)
    # The rump: the body's bands, ending round, the cloak's hem curving at the end.
    band_tube(
        coll,
        "rump",
        [(REAR_X - 60, BODY_Y), (1435, BODY_Y)],
        lambda u: BODY_R,
        cap_end=True,
        cloak_until=lambda phi: 1362 - 34 * max(0.0, (phi - 0.9) / 0.7) ** 1.6,
        step=2,
    )
    blob(coll, "rump_patch", 1268, 690, 62, 34, rz=20, depth=-110, mat="orange", outline=0)
    blob(coll, "rump_patch_end", 1395, 690, 18, 32, rz=20, depth=-90, mat="orange", outline=0)
    blob(coll, "back_paw_near", 1285, 742, 46, 20, rz=30, depth=-60)


# --- Layout -----------------------------------------------------------------------------------

REAR_W = 1530 - REAR_X  # the rear layer's width in reference px (tail tip at ~1475)
HEAD_W = HEAD_JOIN + 180  # the head layer's width: snout to the neck's drape
MIN_DOG = HEAD_W + 60 + REAR_W  # the dog at 0%: a short neck of body between head and rear
FULL_DOG = TRACK_PT * PX_PER_PT  # the dog at 100%, in reference px


def dog_length(progress):
    return MIN_DOG + progress * (FULL_DOG - MIN_DOG)


def body_length(progress):
    """The tube's length at a progress: from under the head to REAR_JOIN into the rear."""
    rear_left = dog_length(progress) - REAR_W
    return rear_left + REAR_JOIN - HEAD_JOIN


def phase_at(sway_frame):
    return sway_frame / SWAY_FRAMES


# --- Camera and rendering ---------------------------------------------------------------------


def camera_for(x0, x1):
    """An orthographic camera over reference px x0..x1, the dog's full height."""
    scene = bpy.context.scene
    cam = scene.camera
    if cam is None:
        data = bpy.data.cameras.new("camera")
        cam = bpy.data.objects.new("camera", data)
        scene.collection.objects.link(cam)
        scene.camera = cam
    cam.data.type = "ORTHO"
    w_px = round((x1 - x0) / PX_PER_PT * SCALE)
    h_px = round(DOG_HEIGHT_PT * SCALE)
    scene.render.resolution_x = w_px
    scene.render.resolution_y = h_px
    scene.render.resolution_percentage = 100
    # Snap x1 so the image covers whole pixels at the same scale as every other layer.
    x1 = x0 + w_px / SCALE * PX_PER_PT
    cam.data.ortho_scale = max(x1 - x0, REF_BOTTOM - REF_TOP) / 100
    cam.location = P((x0 + x1) / 2, (REF_TOP + REF_BOTTOM) / 2, -2000)
    cam.rotation_euler = (math.pi / 2, 0, 0)
    cam.data.clip_start = 1
    cam.data.clip_end = 60
    return w_px


def show_only(*colls):
    for coll in bpy.data.collections:
        hide = coll not in colls
        coll.hide_render = hide
        coll.hide_viewport = hide


def render(path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


def fresh(name):
    old = bpy.data.collections.get(name)
    if old:
        for ob in list(old.objects):
            bpy.data.objects.remove(ob, do_unlink=True)
        bpy.data.collections.remove(old)
    return collection(name)


def pose(progress, sway_frame=0, wag=0.0):
    """The whole dog, for a look in Blender."""
    reset_scene()
    build_head(collection("head"))
    rear = collection("rear")
    build_rear(rear, wag)
    shift = dog_length(progress) - (REAR_X + REAR_W)
    for ob in rear.objects:
        ob.location.x += shift / 100
    build_body(collection("body"), body_length(progress), phase_at(sway_frame))
    camera_for(0, max(dog_length(progress), REF_BOTTOM - REF_TOP))


def wag_angle(frame):
    return 14 * math.sin(frame / WAG_FRAMES * 2 * math.pi)


def render_all():
    reset_scene()
    out = OUT
    # Head.
    head = collection("head")
    build_head(head)
    show_only(head)
    head_w = camera_for(0, HEAD_W)
    render(os.path.join(out, "head.png"))
    # Rear, one image per wag frame.
    rear_w = None
    for f in range(WAG_FRAMES):
        rear = fresh("rear")
        build_rear(rear, wag_angle(f))
        show_only(rear)
        rear_w = camera_for(REAR_X, REAR_X + REAR_W)
        render(os.path.join(out, f"tail/wag-{f + 1:02}.png"))
    # Body: every progress step, every sway frame.
    body_w = []
    for s in range(STEPS):
        p = s / (STEPS - 1)
        length = body_length(p)
        for f in range(SWAY_FRAMES):
            body = fresh("body")
            build_body(body, length, phase_at(f))
            show_only(body)
            w = camera_for(HEAD_JOIN, HEAD_JOIN + length)
            render(os.path.join(out, f"body/step-{s:02}/sway-{f + 1:02}.png"))
        body_w.append(w)
    render_settle()
    write_layout(head_w, rear_w, body_w[0], body_w[-1])
    bpy.ops.wm.save_as_mainfile(filepath=BLEND)


def render_settle():
    """The ending, at full length: from each slither frame, the waves run on and settle flat.
    Frame 0 is that slither frame itself, so the settle carries on from whatever was showing."""
    length = body_length(1.0)
    for start in range(SWAY_FRAMES):
        for f in range(SETTLE_FRAMES):
            body = fresh("body")
            amp = (1 - f / (SETTLE_FRAMES - 1)) ** 2
            build_body(body, length, phase_at(start + f), amp=amp)
            show_only(body)
            camera_for(HEAD_JOIN, HEAD_JOIN + length)
            render(os.path.join(OUT, f"finish/from-{start + 1:02}/settle-{f + 1:02}.png"))


def px2(ref_px):
    """Reference px to output px (2x)."""
    return round(ref_px / PX_PER_PT * SCALE)


def write_layout(head_w, rear_w, body_first, body_last):
    rel = "../assets/dachshund/frames/sausage"

    def png(path):
        return f'include_bytes!("{rel}/{path}")'

    body = ",\n".join(
        "    [" + ", ".join(png(f"body/step-{s:02}/sway-{f + 1:02}.png") for f in range(SWAY_FRAMES)) + "]"
        for s in range(STEPS)
    )
    lines = [
        "//! Generated by scripts/render-sausage.py: the sausage's frames and where its layers sit.",
        "//! Do not edit. Sizes are image pixels (2x). See docs/design/58-sausage-progress-bar.md.",
        "",
        f"pub const STEPS: usize = {STEPS};",
        f"pub const SWAY_FRAMES: usize = {SWAY_FRAMES};",
        f"pub const WAG_FRAMES: usize = {WAG_FRAMES};",
        f"pub const SETTLE_FRAMES: usize = {SETTLE_FRAMES};",
        f"/// Frames a second, for the slither, the wag and the settle.",
        f"pub const FPS: f32 = 12.0;",
        f"pub const SCALE: f32 = {SCALE}.0;",
        "/// Every layer's height.",
        f"pub const HEIGHT: f32 = {DOG_HEIGHT_PT * SCALE}.0;",

        f"pub const HEAD_W: f32 = {head_w}.0;",
        "/// Where the body starts, from the head layer's left edge.",
        f"pub const BODY_X: f32 = {px2(HEAD_JOIN)}.0;",
        f"pub const REAR_W: f32 = {rear_w}.0;",
        "/// How far the body reaches into the rear layer.",
        f"pub const REAR_JOIN: f32 = {px2(REAR_JOIN)}.0;",
        "/// The dog's length at 0%.",
        f"pub const MIN_DOG: f32 = {px2(MIN_DOG)}.0;",
        "/// The body's width at the first and last step; the steps between grow evenly.",
        f"pub const BODY_W_FIRST: f32 = {body_first}.0;",
        f"pub const BODY_W_LAST: f32 = {body_last}.0;",
        "",
        f"pub static HEAD: &[u8] = {png('head.png')};",
        "pub static WAG: [&[u8]; WAG_FRAMES] = [" + ", ".join(png(f"tail/wag-{f + 1:02}.png") for f in range(WAG_FRAMES)) + "];",
        "pub static SETTLE: [[&[u8]; SETTLE_FRAMES]; SWAY_FRAMES] = [",
        ",\n".join(
            "    [" + ", ".join(png(f"finish/from-{s + 1:02}/settle-{f + 1:02}.png") for f in range(SETTLE_FRAMES)) + "]"
            for s in range(SWAY_FRAMES)
        ),
        "];",
        "pub static BODY: [[&[u8]; SWAY_FRAMES]; STEPS] = [",
        body,
        "];",
        "",
    ]
    with open(LAYOUT_RS, "w") as fh:
        fh.write("\n".join(lines))
    kt = [
        "// Generated by scripts/render-sausage.py: where the sausage's layers sit. Do not edit.",
        "// Sizes are image pixels (2x). The frames are in assets/sausage/. See doc 58.",
        "package dev.cloister.app.ui",
        "",
        "object SausageLayout {",
        f"    const val STEPS = {STEPS}",
        f"    const val SWAY_FRAMES = {SWAY_FRAMES}",
        f"    const val WAG_FRAMES = {WAG_FRAMES}",
        f"    const val SETTLE_FRAMES = {SETTLE_FRAMES}",
        "    const val FPS = 12f",
        f"    const val SCALE = {SCALE}f",
        f"    const val HEIGHT = {DOG_HEIGHT_PT * SCALE}f",
        f"    const val HEAD_W = {head_w}f",
        f"    const val BODY_X = {px2(HEAD_JOIN)}f",
        f"    const val REAR_W = {rear_w}f",
        f"    const val REAR_JOIN = {px2(REAR_JOIN)}f",
        f"    const val MIN_DOG = {px2(MIN_DOG)}f",
        f"    const val BODY_W_FIRST = {body_first}f",
        f"    const val BODY_W_LAST = {body_last}f",
        "}",
        "",
    ]
    with open(LAYOUT_KT, "w") as fh:
        fh.write("\n".join(kt))


def layout_from_disk():
    """Rewrite the layout from images already rendered."""

    def width(path):
        img = bpy.data.images.load(os.path.join(OUT, path))
        w = img.size[0]
        bpy.data.images.remove(img)
        return w

    write_layout(
        width("head.png"),
        width("tail/wag-01.png"),
        width("body/step-00/sway-01.png"),
        width(f"body/step-{STEPS - 1:02}/sway-01.png"),
    )


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    cmd = argv[0] if argv else "build"
    if cmd == "render":
        render_all()
    elif cmd == "settle":
        reset_scene()
        render_settle()
        layout_from_disk()
    elif cmd == "layout":
        layout_from_disk()
    elif cmd == "layers":
        # layers <progress> <sway> <wag-frame> <dir> <zoom>: the three layers, for a preview.
        # Prints each layer's left edge in output px; scripts compose them like the app does.
        p, sway, wag, d, zoom = float(argv[1]), int(argv[2]), int(argv[3]), argv[4], float(argv[5])
        SCALE = SCALE * zoom
        reset_scene()
        head, rear, body = collection("head"), collection("rear"), collection("body")
        build_head(head)
        build_rear(rear, wag_angle(wag))
        build_body(body, body_length(p), phase_at(sway))
        for coll, name, x0, x1, at in (
            (body, "body", HEAD_JOIN, HEAD_JOIN + body_length(p), HEAD_JOIN),
            (head, "head", 0, HEAD_W, 0),
            (rear, "rear", REAR_X, REAR_X + REAR_W, dog_length(p) - REAR_W),
        ):
            show_only(coll)
            camera_for(x0, x1)
            render(os.path.join(os.path.abspath(d), name + ".png"))
            print(f"LAYER {name} {at / PX_PER_PT * SCALE:.1f}")
    elif cmd == "build":
        pose(float(argv[1]) if len(argv) > 1 else 0.5)
        if bpy.app.background:
            bpy.ops.wm.save_as_mainfile(filepath=BLEND)
