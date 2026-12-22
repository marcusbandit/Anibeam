"""Clay, cardboard and light: the few things every scene here is made from, for Blender's own Python."""
import functools, json, math, pathlib, random        # noqa: F401, the scenes use it through here

import bmesh, bpy
import numpy as np
from mathutils import Euler, Matrix, Quaternion, Vector

HERE = pathlib.Path(__file__).resolve().parent
BUILD = HERE.parent / "build/diorama"
OUT = json.loads((BUILD / "outlines.json").read_text())


# ---- colour and matter --------------------------------------------------------------------------

def rgb(h):
    """A hex colour as the renderer counts light."""
    v = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4 for c in v)


@functools.cache
def clay(h, rough=.62, glow=0.0, sheen=.25, metal=0.0, coat=0.0):
    m = bpy.data.materials.new(f"clay {h} {rough} {glow}"); m.use_nodes = True; b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*rgb(h), 1); b.inputs["Roughness"].default_value = rough; b.inputs["Metallic"].default_value = metal
    b.inputs["Sheen Weight"].default_value = sheen; b.inputs["Sheen Roughness"].default_value = .4; b.inputs["Coat Weight"].default_value = coat; b.inputs["Coat Roughness"].default_value = .18
    if glow: b.inputs["Emission Color"].default_value = (*rgb(h), 1); b.inputs["Emission Strength"].default_value = glow
    return m


@functools.cache
def slope(stops, low, high, glow=.35, axis=2, rough=.9):
    """A material that changes colour from low to high, for skies and seas. stops: ((place, hex), ...)"""
    m = bpy.data.materials.new("slope"); m.use_nodes = True; n = m.node_tree.nodes; l = m.node_tree.links; b = n["Principled BSDF"]
    where = n.new("ShaderNodeTexCoord"); part = n.new("ShaderNodeSeparateXYZ"); span = n.new("ShaderNodeMapRange"); ramp = n.new("ShaderNodeValToRGB")
    span.inputs["From Min"].default_value = low; span.inputs["From Max"].default_value = high
    l.new(where.outputs["Object"], part.inputs[0]); l.new(part.outputs[axis], span.inputs["Value"]); l.new(span.outputs[0], ramp.inputs[0])
    r = ramp.color_ramp; r.interpolation = "EASE"
    while len(r.elements) < len(stops): r.elements.new(.5)
    for e, (at, h) in zip(r.elements, stops): e.position = at; e.color = (*rgb(h), 1)
    l.new(ramp.outputs[0], b.inputs["Base Color"]); l.new(ramp.outputs[0], b.inputs["Emission Color"]); b.inputs["Emission Strength"].default_value = glow; b.inputs["Roughness"].default_value = rough
    return m


@functools.cache
def water(h, rough=.12, size=6.0, high=.05):
    m = clay.__wrapped__(h, rough, 0, 0); n = m.node_tree.nodes; l = m.node_tree.links
    noise = n.new("ShaderNodeTexNoise"); noise.inputs["Scale"].default_value = size; noise.inputs["Detail"].default_value = 3; bump = n.new("ShaderNodeBump"); bump.inputs["Strength"].default_value = .35; bump.inputs["Distance"].default_value = high
    where = n.new("ShaderNodeTexCoord"); wide = n.new("ShaderNodeMapping"); wide.inputs["Scale"].default_value = (.45, 1.6, 1); wide.name = "drift"
    l.new(where.outputs["Object"], wide.inputs[0]); l.new(wide.outputs[0], noise.inputs["Vector"]); l.new(noise.outputs[0], bump.inputs["Height"]); l.new(bump.outputs[0], n["Principled BSDF"].inputs["Normal"])
    return m


# ---- things -------------------------------------------------------------------------------------

def keep(ob, parent=None, at=(0, 0, 0), turn=(0, 0, 0), scale=1.0):
    if ob.name not in bpy.context.scene.collection.all_objects: bpy.context.scene.collection.objects.link(ob)
    ob.parent = parent; ob.location = at; ob.rotation_euler = turn; ob.scale = (scale,) * 3 if isinstance(scale, (int, float)) else scale
    return ob


def empty(name, parent=None, at=(0, 0, 0), turn=(0, 0, 0), scale=1.0): return keep(bpy.data.objects.new(name, None), parent, at, turn, scale)


def thing(mesh, mat=None, parent=None, at=(0, 0, 0), turn=(0, 0, 0), scale=1.0, name="thing"):
    if mat is not None and not len(mesh.materials): mesh.materials.append(mat)
    ob = bpy.data.objects.new(name, mesh)
    if mat is not None and mesh.materials[0] != mat: ob.material_slots[0].link = "OBJECT"; ob.material_slots[0].material = mat
    return keep(ob, parent, at, turn, scale)


def mesh_of(build, smooth=True):
    bm = bmesh.new(); build(bm); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); me = bpy.data.meshes.new("shape"); bm.to_mesh(me); bm.free()
    if smooth: me.shade_smooth()
    return me


@functools.cache
def box_(w, d, h, r, seg=4):
    def build(bm):
        bmesh.ops.create_cube(bm, size=1); bmesh.ops.scale(bm, vec=(w, d, h), verts=bm.verts)
        if r: bmesh.ops.bevel(bm, geom=bm.edges[:], offset=min(r, .499 * min(w, d, h)), segments=seg, affect="EDGES", profile=.5)
    return mesh_of(build, r > 0)


@functools.cache
def ball_(seg=40): return mesh_of(lambda bm: bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=seg // 2, radius=1))


@functools.cache
def cone_(r1, r2, h, seg=40, soft=.0):
    def build(bm):
        bmesh.ops.create_cone(bm, cap_ends=True, segments=seg, radius1=r1, radius2=r2, depth=h)
        if soft: bmesh.ops.bevel(bm, geom=[e for e in bm.edges if e.is_boundary or e.calc_face_angle(0) > .9], offset=soft, segments=4, affect="EDGES", profile=.5)
    me = mesh_of(build); me.set_sharp_from_angle(angle=math.radians(50)); return me


def box(w, d, h, mat, parent=None, at=(0, 0, 0), r=.04, turn=(0, 0, 0), scale=1.0): return thing(box_(w, d, h, r), mat, parent, at, turn, scale)
def ball(size, mat, parent=None, at=(0, 0, 0), turn=(0, 0, 0)): return thing(ball_(), mat, parent, at, turn, size)
def cone(r1, r2, h, mat, parent=None, at=(0, 0, 0), turn=(0, 0, 0), seg=40, soft=0.0): return thing(cone_(r1, r2, h, seg, soft), mat, parent, at, turn)


def lathe(profile, mat, parent=None, at=(0, 0, 0), seg=48, turn=(0, 0, 0)):
    """Spins (radius, height) pairs round the upright axis."""
    def build(bm):
        vs = [bm.verts.new((r, 0, z)) for r, z in profile]; es = [bm.edges.new(p) for p in zip(vs, vs[1:])]
        bmesh.ops.spin(bm, geom=vs + es, cent=(0, 0, 0), axis=(0, 0, 1), angle=2 * math.pi, steps=seg, use_duplicate=False); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    me = mesh_of(build); me.set_sharp_from_angle(angle=math.radians(42)); return thing(me, mat, parent, at, turn)


def plate_(runs, thick, soft, res=3):
    """Flat outlines, holes and all, as a solid of that thickness lying in x and z with its face towards -y."""
    cu = bpy.data.curves.new("plate", "CURVE"); cu.dimensions = "2D"; cu.fill_mode = "BOTH"; cu.extrude = max(0, thick / 2 - soft); cu.bevel_depth = soft; cu.bevel_resolution = res; cu.offset = -soft
    for pts in runs:
        s = cu.splines.new("POLY"); s.points.add(len(pts) - 1); s.points.foreach_set("co", [v for x, y in pts for v in (x, y, 0, 1)]); s.use_cyclic_u = True
    ob = bpy.data.objects.new("tmp", cu); bpy.context.scene.collection.objects.link(ob); me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(ob)
    me.transform(Matrix.Rotation(math.pi / 2, 4, "X")); me.shade_smooth(); me.set_sharp_from_angle(angle=math.radians(38)); return me


def rounded(w, h, r, seg=12, x=0.0, y=0.0):
    pts = []
    for cx, cy, a in ((w / 2 - r, h / 2 - r, 0), (-w / 2 + r, h / 2 - r, 90), (-w / 2 + r, -h / 2 + r, 180), (w / 2 - r, -h / 2 + r, 270)):
        pts += [(x + cx + r * math.cos(math.radians(a + 90 * i / seg)), y + cy + r * math.sin(math.radians(a + 90 * i / seg))) for i in range(seg + 1)]
    return pts


def plate(w, h, thick, r, mat, parent=None, at=(0, 0, 0), soft=.03, holes=(), turn=(0, 0, 0)): return thing(plate_((rounded(w, h, r), *holes), thick, soft), mat, parent, at, turn)


def drawn(name, size, thick, mat, parent=None, at=(0, 0, 0), soft=.01, about=(512, -512), of=1024):
    """One of the logos, size across."""
    k = size / of; return thing(plate_([[((x - about[0]) * k, (y - about[1]) * k) for x, y in pts] for pts, _ in OUT[name]], thick, soft), mat, parent, at)


def tube(pts, wide, mat, parent=None, at=(0, 0, 0), closed=False, turn=(0, 0, 0), taper=None):
    cu = bpy.data.curves.new("tube", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth = wide; cu.bevel_resolution = 4; cu.use_fill_caps = True; s = cu.splines.new("POLY"); s.points.add(len(pts) - 1)
    s.points.foreach_set("co", [v for p in pts for v in (*p, 1)]); s.use_cyclic_u = closed
    if taper is not None: s.points.foreach_set("radius", taper)
    cu.materials.append(mat); ob = bpy.data.objects.new("tube", cu); return keep(ob, parent, at, turn)


def icon(name, size, wide, mat, parent=None, at=(0, 0, 0)):
    """A line icon from the app, as bent wire."""
    group = empty(name, parent, at); k = size / 24
    for pts, closed in OUT[name]: tube([((x - 12) * k, 0, (y + 12) * k) for x, y in pts], wide, mat, group, closed=closed)
    return group


def words(text, size, mat, parent=None, at=(0, 0, 0), font="bold", thick=.0, soft=0.0, align="CENTER", space=1.0):
    f = bpy.data.fonts.load(str(BUILD / f"{font}.ttf"), check_existing=True)
    cu = bpy.data.curves.new("words", "FONT"); cu.body = text; cu.font = f; cu.size = size; cu.align_x = align; cu.extrude = thick / 2; cu.bevel_depth = soft; cu.bevel_resolution = 3; cu.offset = -soft; cu.space_character = space; cu.materials.append(mat); cu.resolution_u = 24
    ob = bpy.data.objects.new("words", cu); return keep(ob, parent, at, (math.pi / 2, 0, 0))


def lamp(kind, name, power, colour, size=1.0, parent=None, at=(0, 0, 0), to=None, size_y=None, spread=math.pi):
    d = bpy.data.lights.new(name, kind); d.energy = power; d.color = rgb(colour)
    if kind == "AREA":
        d.size = size; d.spread = spread
        if size_y: d.shape = "RECTANGLE"; d.size_y = size_y
    elif kind == "SUN": d.angle = size
    else: d.shadow_soft_size = size
    ob = keep(bpy.data.objects.new(name, d), parent, at)
    if to is not None: ob.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    return ob


# ---- time ---------------------------------------------------------------------------------------

def clamp(x, a=0.0, b=1.0): return a if x < a else b if x > b else x
def mix(a, b, p): return a + (b - a) * p
def part(t, a, b): return clamp((t - a) / (b - a))
def soft(p): p = clamp(p); return p * p * p * (p * (6 * p - 15) + 10)
def out(p, k=3.2): return 1 - (1 - clamp(p)) ** k
def back(p, k=1.4): p = clamp(p) - 1; return 1 + (k + 1) * p ** 3 + k * p ** 2


def ring(t, hz=2.2, damp=5.0):
    """What is left of a knock, t seconds after it."""
    return math.exp(-damp * t) * math.sin(2 * math.pi * hz * t) if t > 0 else 0.0


def below(root):
    for c in root.children: yield c; yield from below(c)


def trim(root, lo, hi, skip=()):
    """Cuts everything under root off flat where it leaves the box between lo and hi, as if sliced."""
    bpy.context.view_layer.update(); back_ = root.matrix_world.inverted()
    for i, ob in enumerate(list(below(root))):
        if ob.type not in ("MESH", "CURVE") or ob in skip: continue
        m = back_ @ ob.matrix_world; corners = [m @ Vector(c) for c in ob.bound_box]
        cuts = [(k, s, lim) for k in range(3) for s, lim in ((-1, lo[k]), (1, hi[k])) if max(s * c[k] for c in corners) > s * lim + 1e-4]
        if not cuts: continue
        if ob.type == "CURVE":
            me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get())); new = thing(me, None, ob.parent); new.matrix_basis = ob.matrix_basis.copy(); bpy.data.objects.remove(ob); ob = new
        elif ob.data.users > 1: ob.data = ob.data.copy()
        bm = bmesh.new(); bm.from_mesh(ob.data); bm.transform(m); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        for k, s, lim in cuts:
            co, no = Vector((0, 0, 0)), Vector((0, 0, 0)); co[k] = lim - s * .0004 * (i % 30); no[k] = s        # never two cuts in one plane
            cut = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=co, plane_no=no, clear_outer=True)["geom_cut"]
            edges = [e for e in cut if isinstance(e, bmesh.types.BMEdge)]
            if edges:
                made = bmesh.ops.holes_fill(bm, edges=edges, sides=0)["faces"] or [f for f in bmesh.ops.contextual_create(bm, geom=edges)["faces"]]
                for f in made: f.smooth = False
                for e in edges:
                    if e.is_valid: e.smooth = False
        bm.transform(m.inverted()); bm.to_mesh(ob.data); bm.free()


def weld(root):
    """Everything under root as one object. Same picture, far less to keep track of."""
    bpy.context.view_layer.update(); parts = []
    for ob in list(below(root)):
        if ob.type == "CURVE": me = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get())); new = thing(me, None, ob.parent); new.matrix_basis = ob.matrix_basis.copy(); bpy.data.objects.remove(ob); ob = new
        if ob.type == "MESH" and not any(s.material and s.material.name.startswith("slope") for s in ob.material_slots): parts.append(ob)      # a slope is measured on its own object
    bpy.context.view_layer.update(); first = parts[0]; first.data = first.data.copy()
    with bpy.context.temp_override(active_object=first, object=first, selected_objects=parts, selected_editable_objects=parts): bpy.ops.object.join()
    return first


# ---- keys ---------------------------------------------------------------------------------------

def curve(owner, path, index, frames, values):
    """One animated number, a straight line from frame to frame."""
    data = owner.animation_data or owner.animation_data_create()
    if not data.action: data.action = bpy.data.actions.new(owner.name)
    f = data.action.fcurve_ensure_for_datablock(owner, path, index=index) if index is not None else data.action.fcurve_ensure_for_datablock(owner, path)
    k = f.keyframe_points; k.add(len(frames)); k.foreach_set("co", np.column_stack([frames, values]).astype(np.float32).ravel()); k.foreach_set("interpolation", np.ones(len(frames), dtype=np.int32)); f.update()


def plays(ob, frames, pose):
    """pose(t) gives a place, a turn and a size for every frame."""
    ob.rotation_mode = "QUATERNION"; rows = []; last = None
    for f in frames:
        at, turn, size = pose(f / 60); q = turn if isinstance(turn, Quaternion) else Euler(turn).to_quaternion()
        if last is not None and last.dot(q) < 0: q = -q
        last = q; rows.append((*at, *q, *((size,) * 3 if isinstance(size, (int, float)) else size)))
    rows = np.array(rows); n = 0
    for path, wide in (("location", 3), ("rotation_quaternion", 4), ("scale", 3)):
        for i in range(wide):
            v = rows[:, n]; n += 1
            if np.ptp(v) < 1e-7: getattr(ob, path)[i] = v[0]
            else: curve(ob, path, i, frames, v)


def value(owner, path, frames, fn, index=None): curve(owner, path, index, frames, [fn(f / 60) for f in frames])


def shows_when(ob, frames, fn):
    """Hidden from the picture while fn(t) is false."""
    v = [0.0 if fn(f / 60) else 1.0 for f in frames]
    for o in (ob, *below(ob)): curve(o, "hide_render", None, frames, v)


def look(at, to, roll=0.0):
    q = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y"); return q @ Quaternion((0, 0, 1), roll)
