"""Build, animate, render and save any dachshund animation from a rig file (JSON).

One script for every animation: what differs between them (the layers, the measured points, the
weights, the hooks, the keys) lives in the rig file, so a new animation is a new rig file, never
a new script. The format is in references/rig-file.md; references/rig-curious.json is `curious`.

Run in Blender's background mode (never touches a file open in the app):
    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
        --python .claude/skills/dachshund-animate/scripts/rig.py -- <rig.json> \
        [--render <folder>] [--size 512] [--frames 1,20,36] [--save <file.blend>]

Or through the Blender MCP (execute_blender_code), after checking nothing unsaved is open:
    import sys; sys.argv = ["blender", "--", "<rig.json>", "--save", "<file.blend>"]
    exec(open("<repo>/.claude/skills/dachshund-animate/scripts/rig.py").read(), {"__name__": "__main__"})

Image coordinates are pixels of the 1024 x 1024 canvas, y down. World: x = (u - 512) / 512,
z = (1024 - v) / 512; the orthographic camera looks along +Y, so 1 px = 1 render px at 1024.
A positive rotation about y turns the top toward the viewer's right. L and R are the viewer's.
"""
import argparse
import json
import math
import pathlib
import sys

import bmesh
import bpy

AXES = {"x": 0, "y": 1, "z": 2}


def world(u, v, y=0.0):
    return ((u - 512) / 512, y, (1024 - v) / 512)


def smooth(t):
    t = min(1.0, max(0.0, t))
    return t * t * (3 - 2 * t)


# ---- weights: how much each pixel of a plane follows a hook ----------------------------------

def load_map(path):
    img = bpy.data.images.load(str(path))
    img.colorspace_settings.name = "Non-Color"
    w, h = img.size
    red = img.pixels[:][0::4]  # bottom row first

    def sample(u, v):
        x, y = min(w - 1, max(0, round(u))), min(h - 1, max(0, round(v)))
        return red[(h - 1 - y) * w + x]
    return sample


def weight_fn(spec, base_dir):
    """A function (u, v) -> 0..1 from a weight spec in the rig file."""
    kind = spec["type"]
    if kind == "map":        # a weight map from clean_and_cut.py --rigid (red channel)
        return load_map(base_dir / spec["file"])
    if kind == "oval":       # 1 inside `full` radii of the oval, 0 beyond `none` radii
        (cu, cv), (ru, rv) = spec["center"], spec["radius"]
        full, none = spec.get("full", 1.15), spec.get("none", 1.9)
        return lambda u, v: smooth((none - math.hypot((u - cu) / ru, (v - cv) / rv)) / (none - full))
    if kind == "ramp":       # 0 at `from`, 1 at `to` along the line between them; with `back`,
        (au, av), (bu, bv) = spec["from"], spec["to"]           # back down to 0 at `back`
        du, dv = bu - au, bv - av
        length2 = du * du + dv * dv
        back = spec.get("back")
        past = math.hypot(back[0] - bu, back[1] - bv) / math.sqrt(length2) if back else None

        def ramp(u, v):
            t = ((u - au) * du + (v - av) * dv) / length2
            if past is not None and t > 1:
                return smooth(1 - (t - 1) / past)
            return smooth(t)
        return ramp
    if kind == "all":
        return lambda u, v: 1.0
    raise ValueError(f"unknown weight type {kind!r}")


# ---- scene ----------------------------------------------------------------------------------

def setup_scene(fps, frames):
    s = bpy.context.scene
    s.render.fps = fps
    s.frame_start, s.frame_end = 1, frames
    s.render.resolution_x = s.render.resolution_y = 1024
    s.render.film_transparent = True
    s.view_settings.view_transform = "Standard"
    s.view_settings.look = "None"
    for engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
        try:
            s.render.engine = engine
            break
        except TypeError:
            continue
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = 2.0
    cam = bpy.data.objects.new("Cam", cam_data)
    cam.location = (0, -5, 1)
    cam.rotation_euler = (math.radians(90), 0, 0)
    s.collection.objects.link(cam)
    s.camera = cam


def image_material(name, path):
    """Flat colour exactly as drawn: the image into Emission, mixed with Transparent by alpha."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(str(path))
    tex.interpolation = "Cubic"
    tex.extension = "CLIP"
    em = nt.nodes.new("ShaderNodeEmission")
    tr = nt.nodes.new("ShaderNodeBsdfTransparent")
    mix = nt.nodes.new("ShaderNodeMixShader")
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    nt.links.new(tex.outputs["Color"], em.inputs["Color"])
    nt.links.new(tex.outputs["Alpha"], mix.inputs["Fac"])
    nt.links.new(tr.outputs[0], mix.inputs[1])
    nt.links.new(em.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])
    if hasattr(m, "surface_render_method"):
        m.surface_render_method = "BLENDED"
    return m


def set_parent(ob, parent):
    bpy.context.view_layer.update()
    ob.parent = parent
    ob.matrix_parent_inverse = parent.matrix_world.inverted()


def image_plane(name, path, grid, y, parent):
    """The whole 1024 canvas as a plane at depth y, UVs straight from the pixels.

    The depth goes on the object's origin, not only its vertices: EEVEE sorts blended
    surfaces by object origin, so planes whose origins share a depth draw in arbitrary
    order (a cut-out ear could vanish behind the head it sits in front of)."""
    me = bpy.data.meshes.new(name)
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("UVMap")
    step = 1024 / grid
    verts = [[bm.verts.new(world(i * step, j * step)) for i in range(grid + 1)] for j in range(grid + 1)]
    for j in range(grid):
        for i in range(grid):
            f = bm.faces.new((verts[j][i], verts[j + 1][i], verts[j + 1][i + 1], verts[j][i + 1]))
            for loop in f.loops:
                x, _, z = loop.vert.co
                loop[uv].uv = (x / 2 + 0.5, z / 2)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    ob.location.y = y
    bpy.context.scene.collection.objects.link(ob)
    ob.data.materials.append(image_material(name, path))
    set_parent(ob, parent)
    return ob


def empty(name, loc, parent):
    e = bpy.data.objects.new(name, None)
    e.empty_display_size = 0.08
    e.location = loc
    bpy.context.scene.collection.objects.link(e)
    set_parent(e, parent)
    return e


# ---- build ----------------------------------------------------------------------------------

def build(rig, base_dir):
    """Returns {target name: [objects keyed together]}: a hook and every ride copy of it."""
    root = bpy.data.objects.new("Root", None)   # at the canvas's bottom edge: breath scales from here
    bpy.context.scene.collection.objects.link(root)
    targets = {"root": [root]}

    hooks = rig["hooks"]
    empties = {}
    for name, h in hooks.items():
        empties[name] = empty(f"Hook.{name}", world(*h["pivot"]), root)
        targets[name] = [empties[name]]
    weights = {name: weight_fn(h["weight"], base_dir) for name, h in hooks.items()}
    bpy.context.view_layer.update()

    # Bent planes: each gets its hooks in the order listed, so later ones carry the earlier ones
    # (small parts first, then the head, then the cloak, then the body).
    for i, p in enumerate(rig["planes"]):
        ob = image_plane(p["name"], base_dir / p["layer"], p.get("grid", 192), p.get("depth", -0.002 * i), root)
        names = p.get("hooks", list(hooks))
        groups = {n: ob.vertex_groups.new(name=n) for n in names}
        for vtx in ob.data.vertices:
            u, v = vtx.co.x * 512 + 512, 1024 - vtx.co.z * 512
            for n in names:
                w = weights[n](u, v)
                if w > 0.001:
                    groups[n].add([vtx.index], w, "REPLACE")
        for n in names:
            mod = ob.modifiers.new(f"Hook {n}", "HOOK")
            mod.object = empties[n]
            mod.vertex_group = n
            mod.falloff_type = "NONE"
            mod.center = empties[n].location
            mod.matrix_inverse = empties[n].matrix_world.inverted()

    # Cut-outs turn whole about their own pivot. They ride on copies of the hooks chained as
    # parents (a hook can't be a parent, or the base would get its move twice); the copies get
    # the same keys as the hooks they copy.
    rides = {}
    for c in rig.get("cutouts", []):
        parent, chain = root, ()
        for n in c.get("ride", []):
            chain += (n,)
            if chain not in rides:
                rides[chain] = empty(f"Ride.{'.'.join(chain)}", world(*hooks[n]["pivot"]), parent)
                targets[n].append(rides[chain])
            parent = rides[chain]
        pivot = empty(f"Cut.{c['name']}", world(*c["pivot"]), parent)
        image_plane(f"CutPlane.{c['name']}", base_dir / c["layer"], 1, c.get("depth", -0.01), pivot)
        targets[c["name"]] = [pivot]
    return targets


# ---- animate --------------------------------------------------------------------------------

def animate(rig, targets):
    """Each entry keys one channel. rotate: degrees about an axis; move: pixels (x right, z up),
    added to the rest place; scale: a factor about the pivot. Keys are [frame, value]."""
    for k in rig["keys"]:
        idx = AXES[k["axis"]]
        for ob in targets[k["target"]]:
            if k["channel"] == "rotate":
                path, conv, rest = "rotation_euler", math.radians, 0.0
            elif k["channel"] == "move":
                path, conv, rest = "location", (lambda px: px / 512), ob.location[idx]
            elif k["channel"] == "scale":
                path, conv, rest = "scale", float, 0.0
            else:
                raise ValueError(f"unknown channel {k['channel']!r}")
            for f, val in k["keys"]:
                getattr(ob, path)[idx] = rest + conv(val)
                ob.keyframe_insert(path, index=idx, frame=f)
            getattr(ob, path)[idx] = rest if path != "scale" else 1.0
    bpy.context.scene.frame_set(1)


# ---- main -----------------------------------------------------------------------------------

def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("rig", help="the rig file (JSON); layer paths in it are relative to it")
    ap.add_argument("--render", help="folder for PNG frames (f0001.png …)")
    ap.add_argument("--size", type=int, default=1024)
    ap.add_argument("--frames", help="comma-separated frames to render (default: all)")
    ap.add_argument("--save", help="save the scene as this .blend")
    args = ap.parse_args(argv)

    rig_path = pathlib.Path(args.rig).resolve()
    rig = json.loads(rig_path.read_text())
    base_dir = rig_path.parent / rig.get("layers_dir", ".")

    bpy.ops.wm.read_homefile(use_empty=True)
    n = rig["frames"]
    setup_scene(rig.get("fps", 24), n)
    animate(rig, build(rig, base_dir))
    s = bpy.context.scene
    if args.save:
        bpy.ops.wm.save_as_mainfile(filepath=str(pathlib.Path(args.save).resolve()))
    if args.render:
        s.render.resolution_x = s.render.resolution_y = args.size
        out = pathlib.Path(args.render)
        out.mkdir(parents=True, exist_ok=True)
        frames = [int(f) for f in args.frames.split(",")] if args.frames else range(1, n + 1)
        for f in frames:
            s.frame_set(f)
            s.render.filepath = str(out / f"f{f:04d}.png")
            bpy.ops.render.render(write_still=True)
        s.frame_set(1)


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
