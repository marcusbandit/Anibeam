"""The shots. Run by Blender:

blender -b --factory-startup -P film.py -- <shot> [--size 1440] [--samples 96] [--still seconds,...] [--step 1] [--part 0/1] [--exr]"""
import argparse, itertools, os, pathlib, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
import timeline as T
import worlds

WALL, SHELL, FILE, MARK, CREAM, INK, YELLOW, SOFT = os.environ.get("WALL", "9BADCB"), "EDE3D4", "8E94AE", "C3C8DA", "FBF2E3", "2B2A36", "FFC400", "FFC21A"
BIG, TILE = 2.5, 2.25         # the name and the logo beside it
HEAVY = 40              # what pulls the files down, a good deal more than the real thing
SPEED = 2.2             # the train, per second


# ---- the room -----------------------------------------------------------------------------------

def room(colour=WALL, waves=(), depth=11.0, r=7.0, frames=()):
    """One bent sheet of paper, floor into wall, and the same three lamps in every shot. waves: (when, where from, colour), each floods the last."""
    pts = [(-60, 0), *((depth - r + r * math.sin(a), r - r * math.cos(a)) for a in np.linspace(0, math.pi / 2, 24)), (depth, 60)]
    def build(bm):
        rows = [[bm.verts.new((x, y, z)) for y, z in pts] for x in (-90, 90)]
        for i in range(len(pts) - 1): bm.faces.new((rows[0][i], rows[1][i], rows[1][i + 1], rows[0][i + 1]))
    m = clay.__wrapped__(colour, .92, 0, 0); n = m.node_tree.nodes; l = m.node_tree.links; last = None
    for k, (when, centre, h) in enumerate(waves):
        where = n.new("ShaderNodeTexCoord"); far = n.new("ShaderNodeVectorMath"); far.operation = "DISTANCE"; far.inputs[1].default_value = centre; l.new(where.outputs["Object"], far.inputs[0])
        edge = n.new("ShaderNodeMapRange"); edge.name = f"wave{k}"; edge.interpolation_type = "SMOOTHSTEP"; edge.inputs["To Min"].default_value = 1; edge.inputs["To Max"].default_value = 0; l.new(far.outputs["Value"], edge.inputs["Value"])
        def reach(t, when=when): p = part(t, when, when + .5); return -2 + 72 * p ** 1.15
        value(m.node_tree, f'nodes["wave{k}"].inputs["From Min"].default_value', frames, reach); value(m.node_tree, f'nodes["wave{k}"].inputs["From Max"].default_value', frames, lambda t: reach(t) + 1.6)
        mixer = n.new("ShaderNodeMix"); mixer.data_type = "RGBA"; mixer.inputs[6].default_value = (*rgb(colour), 1); mixer.inputs[7].default_value = (*rgb(h), 1); l.new(edge.outputs[0], mixer.inputs[0])
        if last: l.new(last, mixer.inputs[6])
        last = mixer.outputs[2]
    if last: l.new(last, n["Principled BSDF"].inputs["Base Color"])
    thing(mesh_of(build), m)
    lamp("AREA", "key", 5200, "FFE6C4", 11, None, (-15, -15, 21), (0, 1, 3)); lamp("AREA", "fill", 3000, "CBD6FF", 20, None, (18, -20, 9), (0, 1, 4)); lamp("AREA", "rim", 1500, "FFD9A8", 9, None, (10, 6, 17), (0, 0, 3))


def camera(frames, pose, lens=50, blur=None, punch=None):
    d = bpy.data.cameras.new("eye"); d.lens = lens; d.clip_end = 300; d.clip_start = .02; ob = keep(bpy.data.objects.new("eye", d)); S.camera = ob; plays(ob, frames, lambda t: (*pose(t), 1.0))
    if punch: value(d, "lens", frames, lambda t: lens * (1 + punch(t)))
    if blur: d.dof.use_dof = True; d.dof.aperture_blades = 0; curve(d, "dof.focus_distance", None, frames, [blur(f / 60)[0] for f in frames]); curve(d, "dof.aperture_fstop", None, frames, [blur(f / 60)[1] for f in frames])
    return ob


def beat(t, much=.02, last=1e9):
    """The picture jumps a little closer on every kick."""
    k = max((x for x in T.KICKS if x <= t + 1e-6 and x < last), default=None); return 0 if k is None else much * math.exp(-(t - k) / .11)


def shake(t, when, much=.35):
    """What a hit does to whoever holds the camera."""
    k = t - when; return Vector((0, 0, 0)) if k <= 0 else Vector((.6 * math.sin(k * 71), 0, math.cos(k * 58))) * much * math.exp(-k * 9)


@functools.cache
def beam_mat(ends="both"):
    """A bar of light in the air: brightest along its middle, gone at both ends, at the far one, or at neither."""
    m = bpy.data.materials.new("beam"); m.use_nodes = True; n = m.node_tree.nodes; l = m.node_tree.links; n.clear()
    def maths(op, a, b=None):
        k = n.new("ShaderNodeMath"); k.operation = op
        for i, v in enumerate((a, b)):
            if v is None: continue
            if isinstance(v, (int, float)): k.inputs[i].default_value = v
            else: l.new(v, k.inputs[i])
        return k.outputs[0]
    where = n.new("ShaderNodeTexCoord"); part_ = n.new("ShaderNodeSeparateXYZ"); l.new(where.outputs["Generated"], part_.inputs[0])
    across = maths("SUBTRACT", maths("MULTIPLY", part_.outputs[2], 2.0), 1.0); sq = maths("MULTIPLY", across, across); edge = maths("SUBTRACT", 1.0, sq)
    wide = maths("MULTIPLY", maths("EXPONENT", maths("MULTIPLY", sq, -9.0)), edge); core = maths("MULTIPLY", maths("EXPONENT", maths("MULTIPLY", sq, -420.0)), 3.2)
    x = part_.outputs[0]; edge_ = {"both": lambda: maths("POWER", maths("SINE", maths("MULTIPLY", x, math.pi)), 1.5), "far": lambda: maths("MULTIPLY", maths("POWER", maths("SUBTRACT", 1.0, x), 1.6), maths("SUBTRACT", 1.0, maths("POWER", maths("SUBTRACT", 1.0, x), 22.0))), "none": lambda: maths("SUBTRACT", maths("SUBTRACT", 1.0, maths("POWER", x, 30.0)), maths("POWER", maths("SUBTRACT", 1.0, x), 30.0))}[ends](); level = n.new("ShaderNodeObjectInfo"); power = maths("MULTIPLY", maths("MULTIPLY", maths("ADD", maths("MULTIPLY", wide, .55), core), edge_), level.outputs["Alpha"])
    if ends == "far":                                   # it fades out above the floor, where it would stop in a hard line
        spot = n.new("ShaderNodeNewGeometry"); xyz = n.new("ShaderNodeSeparateXYZ"); l.new(spot.outputs["Position"], xyz.inputs[0]); low = n.new("ShaderNodeMapRange"); low.interpolation_type = "SMOOTHSTEP"; low.inputs["From Min"].default_value = .05; low.inputs["From Max"].default_value = 2.2; l.new(xyz.outputs[2], low.inputs["Value"]); power = maths("MULTIPLY", power, low.outputs[0])
    e = n.new("ShaderNodeEmission"); e.inputs[0].default_value = (*rgb("FFC93C"), 1); l.new(power, e.inputs[1]); add = n.new("ShaderNodeAddShader"); o = n.new("ShaderNodeOutputMaterial")
    l.new(n.new("ShaderNodeBsdfTransparent").outputs[0], add.inputs[0]); l.new(e.outputs[0], add.inputs[1]); l.new(add.outputs[0], o.inputs[0]); return m


LAYER = itertools.count(1)


def layer():
    """A hair's depth of its own for every flat light. Of several in exactly the same plane only one is drawn, and it would cut the others off."""
    return -.002 * next(LAYER)


def beam(length, wide, parent=None):
    """Lies along x and faces the viewer. Its colour's alpha is how bright it is."""
    y = layer()
    ob = thing(mesh_of(lambda bm: bm.faces.new([bm.verts.new(v) for v in ((-length / 2, y, -wide / 2), (length / 2, y, -wide / 2), (length / 2, y, wide / 2), (-length / 2, y, wide / 2))]), False), beam_mat(), parent)
    ob.visible_shadow = False; ob.visible_diffuse = False; ob.visible_glossy = False; return ob


def ray(ends="none"):
    """A beam that starts at its own origin, one long and one wide, to be stretched into place."""
    y = layer()
    return ghost(thing(mesh_of(lambda bm: bm.faces.new([bm.verts.new(v) for v in ((0, y, -.5), (1, y, -.5), (1, y, .5), (0, y, .5))]), False), beam_mat(ends)))


def along(d):
    """The turn that lays a ray along d with its face to the camera."""
    x = Vector(d).normalized(); y = Vector((0, 1, 0)); y = (y - x * y.dot(x)).normalized(); return Matrix((x, y, x.cross(y))).transposed().to_quaternion()


def cast(frames, a, b, go, there, wide=1.5, rest=.75, gone=1e9):
    """A beam shot from a to b: it leaves at go, arrives there, flares, and stays as a thinner one with light running down it."""
    a, b = Vector(a), Vector(b); d = b - a; q = along(d); o = ray(); plays(o, frames, lambda t: (a, q, (max(1e-4, d.length * part(t, go, there) ** 1.4), 1, max(1e-4, wide * mix(1, .8, soft(part(t, there, there + .35))) * (1 - part(t, gone - .12, gone))))))
    curve(o, "color", 3, frames, [mix(1.5, rest, soft(part(f / 60, there, there + .4))) * (1 + .5 * sum(math.exp(-((f / 60 - k) / .07) ** 2) for k in T.KICKS if k > there + .1)) for f in frames]); shows_when(o, frames, lambda t: go < t < gone)
    star(frames, b - d.normalized() * .1 - Vector((0, .3, 0)), there, 2.4)
    for k in range(2):
        bead = ghost(ball(1, shine_mat("FFE7A8", True))); run = lambda t, k=k: ((t - there) * 1.5 + k * .5) % 1; plays(bead, frames, lambda t, run=run: (a + d * run(t) - Vector((0, .05, 0)), (0, 0, 0), .30 * math.sin(math.pi * run(t)) + 1e-4)); curve(bead, "color", 3, frames, [1.3] * len(frames)); shows_when(bead, frames, lambda t: there + .05 < t < gone - .1)


def star(frames, at_, when, size=3.0, seconds=.34):
    """Where a beam strikes: four rays and a glow, gone at once."""
    for k in range(4):
        o = ray("far"); th = math.radians(30 + 90 * k); plays(o, frames, lambda t, th=th: (Vector(at_), (0, -th, 0), (max(1e-4, size * (1.35 if k % 2 == 0 else .7) * out(part(t, when, when + .12), 2)), 1, .16 * size))); curve(o, "color", 3, frames, [2.2 * (1 - part(f / 60, when, when + seconds)) ** 1.5 for f in frames]); shows_when(o, frames, lambda t: when <= t < when + seconds)
    g = ghost(ball(1, shine_mat("FFE09A", True))); plays(g, frames, lambda t: (Vector(at_), (0, 0, 0), size * .5 * (1 + part(t, when, when + seconds)))); curve(g, "color", 3, frames, [1.0 * (1 - part(f / 60, when, when + seconds)) ** 1.5 for f in frames]); shows_when(g, frames, lambda t: when <= t < when + seconds)


def halo(frames, where, a, gone=1e9, n=9, long=17, much=.55, calm=1e9):
    """Beams that turn slowly behind the logo and swell on every kick. From calm on they leave the words alone."""
    for k in range(n):
        o = ray("far"); th = 2 * math.pi * k / n; wide = (3.4, 1.7, 2.5)[k % 3]
        plays(o, frames, lambda t, th=th, wide=wide: (where(t), (0, -(th + math.radians(30) + .28 * (t - a)), 0), (max(1e-4, long * out(part(t, a, a + .45), 2.4)), 1, wide)))
        curve(o, "color", 3, frames, [much * (1 + 9 * beat(f / 60, .1)) * part(f / 60, a, a + .1) * (1 - part(f / 60, gone - .2, gone)) * (1 - .68 * soft(part(f / 60, calm - .2, calm + .3))) for f in frames]); shows_when(o, frames, lambda t: a <= t < gone)


def wipe(eye, frames, cut, far=.8, way=1):
    """A beam that sweeps across the picture, right in front of the camera, and is halfway over at the cut."""
    if not frames[0] / 60 - .2 < cut < frames[-1] / 60 + .2: return
    wide = far * .72; tilt = math.radians(30)
    for thick, off, power in ((.75, 0, 2.6), (.16, .42, 1.6), (.10, -.50, 1.3)):
        o = beam(3.2 * wide, thick * wide, eye); base = Euler((-math.pi / 2, 0, 0)).to_quaternion()
        def go(t, off=off): u = (t - cut) / .15 * way + off * way; return Vector((-math.sin(tilt) * u * wide * .75, math.cos(tilt) * u * wide * .75, -far)), Quaternion((0, 0, 1), tilt) @ base, 1.0
        plays(o, frames, go); curve(o, "color", 3, frames, [power * math.exp(-((f / 60 - cut) / .10) ** 2) for f in frames]); shows_when(o, frames, lambda t: abs(t - cut) < .24)


# ---- the shows and their files ------------------------------------------------------------------

@functools.cache
def shell_mat():
    """Grey for a file, warm for a show: the object's own colour says which."""
    m = clay.__wrapped__("FFFFFF", .55); n = m.node_tree.nodes; i = n.new("ShaderNodeObjectInfo"); m.node_tree.links.new(i.outputs["Color"], n["Principled BSDF"].inputs["Base Color"]); return m


@functools.cache
def shell_(): return plate_((rounded(2, 3, .24), rounded(1.72, 2.72, .13)), .9, .045)
@functools.cache
def solid_(thick): return plate_((rounded(1.99, 2.99, .24),), thick, .045)
@functools.cache
def play_(size=.42): return plate_([[(size * math.cos(a) + .02 + .16 * size * math.cos(a), size * math.sin(a) * 1.05) for a in (0, 2 * math.pi / 3, 4 * math.pi / 3)]], .07, .03, 4)


def tint(ob, h): ob.color = (*rgb(h), 1)


def block(i, parent=None):
    """One show: a box with its world inside, and a lid that makes it look like any other file."""
    g = empty(f"show {i}", parent);
    a = thing(shell_(), shell_mat(), g); b = thing(plate_((rounded(1.98, 2.98, .24),), .06, .02), shell_mat(), g, (0, .42, 0)); mark = thing(play_(), shell_mat(), g, (0, .47, 0), (0, 0, math.pi))
    w = empty("world", g, (0, -.45, -1.36)); worlds.SHOWS[i](w); trim(w, (-.87, .03, -.01), (.87, .86, 2.73)); weld(w)
    lid = empty("lid", g); thing(solid_(.9), shell_mat(), lid).scale = (1.012, 1.012, 1.012); thing(play_(), shell_mat(), lid, (0, -.475, 0))
    for o in (a, b, mark, *lid.children): tint(o, SHELL)
    return g, lid, (a, b, mark, *lid.children), w


def file(parent=None):
    g = empty("file", parent); obs = [thing(solid_(.9), shell_mat(), g), thing(play_(), shell_mat(), g, (0, -.47, 0)), thing(play_(), shell_mat(), g, (0, .47, 0), (0, 0, math.pi))]
    tint(obs[0], FILE); tint(obs[1], MARK); tint(obs[2], MARK)
    return g, obs


def logo(size=1.0, parent=None):
    g = empty("logo", parent); plate(size, size, size * .2, size * .22, clay(YELLOW, .38, 0, .1, coat=.6), g, soft=size * .035); drawn("glyph", size, size * .05, clay(INK, .5), g, (0, -size * .1, 0), size * .006); return g


POINTER = [(0, 0), (0, -1.0), (.235, -.79), (.385, -1.13), (.545, -1.06), (.395, -.725), (.7, -.7)]


def heap(n, seconds):
    """Where each file is while it falls and after, worked out by Blender's own physics once and kept."""
    kept = BUILD / f"heap-{n}.npy"; frames = int(seconds * 60) + 2
    if kept.exists() and len(v := np.load(kept)) >= frames: return v
    was = S.frame_current; bpy.ops.rigidbody.world_add(); rb = S.rigidbody_world; rb.substeps_per_frame = 12; rb.solver_iterations = 30; rb.point_cache.frame_end = frames + 5; group = bpy.data.collections.new("bodies"); rb.collection = group; S.gravity = (0, 0, -HEAVY)
    r = random.Random(12); bodies = []
    def body(ob, kind, **more):
        group.objects.link(ob); b = ob.rigid_body; b.type = kind; b.collision_shape = "BOX"; b.friction = .7; b.restitution = .08; b.collision_margin = .01; b.use_margin = True
        for k, v in more.items(): setattr(b, k, v)
    floor = box(60, 60, 1, clay("888888"), None, (0, 0, -.5), 0); body(floor, "PASSIVE")
    for x, y, w, d in ((0, 4.6, 30, 1), (0, -4.2, 30, 1), (-6.7, 0, 1, 30), (6.7, 0, 1, 30)): wall = box(w, d, 30, clay("888888"), None, (x, y, 15), 0); body(wall, "PASSIVE", friction=.1); bodies.append(wall)
    walls, bodies = bodies + [floor], []
    for i in range(n):
        lane = (0, 4, 2, 3, 1, 5)[i % 6]; start = Vector(((-2.9, 0, 2.9)[lane % 3] + r.uniform(-.5, .5), (-1.1, 1.5)[lane // 3] + r.uniform(-.2, .2), 12 + 5 * (i // 6))) if i else Vector((0, .2, 6))        # six lanes, so nothing starts inside its neighbour
        ob = thing(box_(2, .9, 3, 0), clay("888888"), None, start, (r.uniform(-.5, .5), r.uniform(-.9, .9), r.uniform(-.6, .6)) if i else (.12, .22, .3))
        body(ob, "ACTIVE", mass=2, angular_damping=.25, linear_damping=.04, kinematic=True); ob.rigid_body.keyframe_insert("kinematic", frame=1); ob.rigid_body.kinematic = False; go = max(2, int((T.DROPS[i] - math.sqrt(2 * max(0, start.z - 12) / HEAVY)) * 60) + 2); ob.rigid_body.keyframe_insert("kinematic", frame=go); bodies.append(ob)        # the higher it waits, the sooner it goes
    out_ = np.zeros((frames, n, 7))
    for f in range(frames):
        S.frame_set(f + 1); g = bpy.context.evaluated_depsgraph_get()
        for i, ob in enumerate(bodies): m = ob.evaluated_get(g).matrix_world; out_[f, i] = (*m.translation, *m.to_quaternion())
    for ob in bodies + walls: bpy.data.objects.remove(ob)
    bpy.ops.rigidbody.world_remove(); np.save(kept, out_)
    # When each first hits something, for the sound: its fall suddenly slows
    fall = np.diff(out_[:, :, 2], axis=0) * 60; hits = []
    for i in range(n): a = int(T.DROPS[i] * 60) + 8; j = next((f for f in range(a, frames - 2) if fall[f, i] - fall[f - 1, i] > 1.5), a + 45); hits.append([round(j / 60, 3), round(float(abs(fall[j - 1, i])), 1), round(float(out_[j, i, 0]), 1)])
    (BUILD / "hits.json").write_text(json.dumps(hits)); S.frame_set(was); return out_


# ---- shot one: files, light, name, library ------------------------------------------------------

@functools.cache
def shine_mat(h, round_=False):
    """Plain light that adds to what is behind it. The object's own alpha says how much."""
    m = bpy.data.materials.new("shine"); m.use_nodes = True; n = m.node_tree.nodes; l = m.node_tree.links; n.clear(); e = n.new("ShaderNodeEmission"); e.inputs[0].default_value = (*rgb(h), 1); i = n.new("ShaderNodeObjectInfo"); l.new(i.outputs["Alpha"], e.inputs[1])
    if round_:                                  # a ball of it fades towards its edge
        w = n.new("ShaderNodeLayerWeight"); w.inputs[0].default_value = .5; less = n.new("ShaderNodeMath"); less.operation = "SUBTRACT"; less.inputs[0].default_value = 1; l.new(w.outputs["Facing"], less.inputs[1]); much = n.new("ShaderNodeMath"); much.operation = "POWER"; much.inputs[1].default_value = 4.5; l.new(less.outputs[0], much.inputs[0]); k = n.new("ShaderNodeMath"); k.operation = "MULTIPLY"; l.new(much.outputs[0], k.inputs[0]); l.new(i.outputs["Alpha"], k.inputs[1]); l.new(k.outputs[0], e.inputs[1])
    add = n.new("ShaderNodeAddShader"); o = n.new("ShaderNodeOutputMaterial"); l.new(n.new("ShaderNodeBsdfTransparent").outputs[0], add.inputs[0]); l.new(e.outputs[0], add.inputs[1]); l.new(add.outputs[0], o.inputs[0]); return m


def ghost(ob): ob.visible_shadow = False; ob.visible_diffuse = False; ob.visible_glossy = False; return ob


def burst(frames, a, at_, confetti=0, y=1.0, gone=1e9):
    """What the logo makes when it lands: a ring, rays, a flash, and bits of coloured paper."""
    c = Vector(at_)
    for late, big, power in ((0, 15, 1.1), (.09, 10, .6)):
        ring_ = ghost(thing(plate_((rounded(2, 2, .9999, 40), rounded(1.86, 1.86, .9299, 40)), .002, 0), shine_mat("FFD877"))); plays(ring_, frames, lambda t, late=late, big=big: (c + Vector((0, y, 0)), (0, 0, 0), max(1e-4, big * out(part(t, a + late, a + late + .7), 2.4)))); curve(ring_, "color", 3, frames, [power * (1 - part(f / 60, a + late, a + late + .62)) ** 1.5 for f in frames]); shows_when(ring_, frames, lambda t, late=late: a + late <= t < a + late + .65)
    r = random.Random(3); n = 18
    for k in range(n):
        th = 2 * math.pi * (k + r.uniform(-.3, .3)) / n; far = r.uniform(11, 17); b = beam(r.uniform(3, 6), r.uniform(.25, .7)); d = Vector((math.cos(th), 0, math.sin(th)))
        plays(b, frames, lambda t, d=d, far=far, th=th: (c + Vector((0, y + .1, 0)) + d * (1.0 + far * out(part(t, a, a + .5), 2.2)), (0, -th, 0), (max(1e-4, 1 - part(t, a + .1, a + .5)), 1, 1))); curve(b, "color", 3, frames, [1.5 * (1 - part(f / 60, a + .05, a + .5)) for f in frames]); shows_when(b, frames, lambda t: a <= t < a + .5)
    flash = lamp("POINT", "flash", 1, "FFD88A", 1.2, None, c + Vector((0, -3, 0))); value(flash.data, "energy", frames, lambda t: 5200 * math.exp(-(t - a) / .10) if t >= a else 0)
    papers = [clay(h, .55, .06) for h in (YELLOW, CREAM, "EE7B63", "5CC0A8", "F29BB2")]
    for k in range(confetti):
        th = r.uniform(0, 2 * math.pi); up = r.uniform(5, 15); v = Vector((math.cos(th) * up * 1.25, r.uniform(1.5, 11), math.sin(th) * up + 5)); spin = Vector((r.uniform(-9, 9), r.uniform(-9, 9), r.uniform(-9, 9))); q = r.uniform(.8, 1.3); o = box(.30, .02, .18, papers[k % 5], None, r=0)
        def fly(t, v=v, spin=spin, q=q, k=k):
            s = max(0, t - a); slow = (1 - math.exp(-2.6 * s)) / 2.6; return c + v * slow + Vector((.25 * math.sin(s * 4 + k), 0, -1.9 * q * max(0, s - .25))), tuple(x * (slow * 2 + s * .35) for x in spin), max(1e-4, 1 - part(t, gone - .3, gone))
        plays(o, frames, fly); shows_when(o, frames, lambda t: t >= a)


def title(frames, a, front, spell, hops, leave=None):
    """The logo lands in the middle, steps aside, and its name jumps out from behind it. Gives back where the logo is."""
    letters = "Anibeam"; mat = clay(CREAM, .5, .16); gap = .5
    def wide(s): w = words(s, BIG, mat, align="LEFT", space=.97); bpy.context.view_layer.update(); x = w.dimensions.x; bpy.data.objects.remove(w); return x
    x0 = -(TILE + gap + wide(letters)) / 2; seat = front + Vector((x0 + TILE / 2, 0, 0)); x = x0 + TILE + gap; bar = wide("|")
    for k, ch in enumerate(letters):
        o = words(ch, BIG, mat, None, thick=.34, soft=.035, align="LEFT"); dx = wide(letters[:k] + "|") - bar; go = spell + .03 * (len(letters) - 1 - k); base = Euler((math.pi / 2, 0, 0)).to_quaternion(); off = leave + .02 * k if leave else 1e9
        def letter(t, k=k, dx=dx, go=go, off=off):
            p = part(t, go, go + .36); q = part(t, off, off + .3); home = Vector((x + dx, front.y, front.z - BIG / 3)); z = sum(.6 * math.sin(math.pi * part(t, h + .035 * k, h + .035 * k + .30)) for h in hops); tip = sum(.22 * math.sin(2 * math.pi * part(t, h + .035 * k, h + .035 * k + .30)) for h in hops)
            return (seat + Vector((-.4, .8, -BIG / 3))).lerp(home, back(p, 1.5)) + Vector((0, 0, z + 1.3 * math.sin(math.pi * p) - 3 * q * q)), Quaternion((0, 1, 0), tip) @ Quaternion((1, 0, 0), 1.6 * q * q) @ Quaternion((0, 0, 1), -2.4 * (1 - out(p, 2.4))) @ base, max(1e-4, out(p, 2) * (1 - q ** 2))
        plays(o, frames, letter); shows_when(o, frames, lambda t, go=go, off=off: go < t < off + .29)
    def marked(t):
        p = part(t, a - .02, a + .22); q = back(part(t, spell - .08, spell + .24), 1.3); k = t - a; hop = sum(.5 * math.sin(math.pi * part(t, h - .035, h + .265)) for h in hops)
        size = mix(1.75, 1, clamp(q, 0, 1.2)) * (out(p, 2.2) + .16 * ring(k - .10, 3.4, 7)) * (1 - .06 * math.exp(-((t - spell + .1) / .05) ** 2)); return front.lerp(seat, q) + Vector((0, 0, hop + .05 * math.sin(t * 1.7))), Euler((0, 0, -math.pi * 2 * (1 - out(part(t, a, a + .5), 3)) + .5 * ring(t - spell, 1.9, 6) + .07 * math.sin(t * 1.4))).to_quaternion(), max(1e-4, size if t >= a - .02 else 0)
    return marked


BOARD, COLS, ROWS, SMALL = (12.3, 8.7), 2.52, 3.98, .92
MID = Vector((0, 3.2, 5.0))
def slot(i): return MID + Vector((-2.95 + (i % 4) * COLS, -.62, 2.12 - (i // 4) * ROWS))
CORNER = MID + Vector((-BOARD[0] / 2 + .78, -.42, BOARD[1] / 2 - .8))
HOVER = [(-8.0, 2.5, 8.9, .3), (8.0, 1.0, 2.3, -.3), (-2.9, 5.0, 9.8, .1), (8.6, 3.0, 8.6, -.35), (-7.7, .6, 2.2, .35), (3.1, 5.0, 9.7, -.1), (-2.8, 1.6, 1.75, .16), (2.7, 1.4, 1.7, -.14)]
POINT = Vector((0, -1.2, 5.0))                  # where the files go in and the logo comes out


def drawn_in(at_, point, p, turns=.9):
    """On the way into a point, round and round, faster and faster."""
    e = clamp(p) ** 2.3; d = Vector(at_) - point; th = 2 * math.pi * turns * e; c, s = math.cos(th), math.sin(th); k = 1 - e; pos = point + Vector(((d.x * c - d.z * s) * k, d.y * k, (d.x * s + d.z * c) * k)); pos.z = max(pos.z, .9 * k); return pos, Quaternion((0, 1, 0), -th), mix(1, .03, clamp(p) ** 3)


def files(frames):
    lean = Vector((math.cos(math.radians(30)), 0, math.sin(math.radians(30))))          # the logo's angle: what the beams come down along
    room("DEAB9B", [(T.NAME, POINT, "8E9FE3")], frames=frames); n = 24; fall = heap(n, T.SWEEP + 1.0)
    def lying(i, t): v = fall[min(len(fall) - 1, int(t * 60))][i]; return Vector(v[:3]), Quaternion(v[3:])
    for i in range(n):
        g, obs = file(); a = T.SWEEP + .06 + .30 * (i * 7 % n) / n; b = T.NAME - .09 + .05 * (i * 5 % n) / n
        def go(t, i=i, a=a, b=b):
            pos, turn = lying(i, min(t, a))
            if t <= a: return pos, turn, 1.0
            to, swirl, size = drawn_in(pos, POINT, part(t, a, b)); return to, swirl @ turn, size
        plays(g, frames, go); shows_when(g, frames, lambda t, b=b: t < b)
    # The light: three strokes at the logo's angle, then all of it in one point
    tilt = math.radians(30)
    for k, a in enumerate(T.SLASHES):
        for wide, off, power, late in ((2.6, 0, 1.3, 0), (1.1, 1.9, .8, .05)):
            b = beam(36, wide); way = 1 if k % 2 == 0 else -1; run = .46
            plays(b, frames, lambda t, a=a + late, off=off, way=way: ((way * mix(-24, 24, part(t, a - .12, a - .12 + run)), -3.2, 5 + mix(-13.8, 13.8, part(t, a - .12, a - .12 + run)) + off), (0, -way * tilt if way > 0 else tilt, 0), 1.0)); curve(b, "color", 3, frames, [power * math.sin(math.pi * part(f / 60, a + late - .12, a + late - .12 + run)) ** .7 for f in frames]); shows_when(b, frames, lambda t, a=a + late: a - .12 < t < a - .12 + run)
    core = ghost(ball(1, shine_mat("FFD05A", True))); plays(core, frames, lambda t: (POINT, (0, 0, 0), max(1e-4, 2.2 * part(t, T.SWEEP + .2, T.NAME) ** 1.6 * (1 + .18 * math.sin(t * 60)) if t < T.NAME else 2.2 + 6 * part(t, T.NAME, T.NAME + .12)))); curve(core, "color", 3, frames, [1.9 if f / 60 < T.NAME else 2.4 * (1 - part(f / 60, T.NAME, T.NAME + .12)) for f in frames]); shows_when(core, frames, lambda t: T.SWEEP + .2 < t < T.NAME + .12)
    glow = lamp("POINT", "core", 1, "FFC93C", .5, None, POINT + Vector((0, -.6, 0))); value(glow.data, "energy", frames, lambda t: 2600 * part(t, T.SWEEP, T.NAME) ** 2 if t < T.NAME else 0)
    burst(frames, T.NAME, POINT, 50, gone=T.DOCK + .35)

    def hover(s, t): x, y, z, a = HOVER[s]; q = t * 1.3 + s * 1.7; nod = sum(ring(t - h, 2.6, 7) for h in (T.SPELL, *T.HOPS)); return Vector((x + .12 * math.sin(q), y, z + .16 * math.sin(q * .8 + 1) + .35 * nod)), Euler((.05 * math.sin(q * .7), .05 * math.sin(q * .9 + 2) + .14 * nod * (-1) ** s, a + .12 * math.sin(q * .6))).to_quaternion()
    def flying(s, t):
        to, qt = hover(s, t); e = back(part(t, T.NAME, T.NAME + .5), 1.1); pos = (POINT + Vector((0, 2.4, 0))).lerp(to, e); turn = Quaternion((0, 0, 1), 2 * math.pi * (1 - out(part(t, T.NAME, T.NAME + .7), 2.6)) * (-1) ** s) @ qt; size = max(.02, out(part(t, T.NAME, T.NAME + .35), 2))
        away = soft(part(t, T.DOCK - .08, T.DOCK + .42)); pos = MID + Vector(((pos.x - MID.x) * (1 + 1.3 * away), pos.y - MID.y - 1.5 * away, (pos.z - MID.z) * (1 + 1.6 * away)))
        if s in (0, 4): pos += Vector((7.5, 0, 6.5 if s == 0 else -6.5)) * away          # round the logo, never across it
        land = T.LANDS[s]; p = part(t, land - .30, land)
        if p > 0:                               # down its own beam
            home = slot(s); pos = home + (lean * 15 + Vector((0, -1.6, 0))) * (1 - p); turn = Euler((0, .5 * (1 - p), 1.3 * (1 - p))).to_quaternion(); size = SMALL
            if t > land: k = t - land; w = T.RIPPLE + .055 * (s % 4 + s // 4); lift = math.sin(math.pi * part(t, w, w + .32)); pos = home + Vector((0, -.16 * ring(k, 3.4, 8) - .75 * lift, 0)); turn = Euler((.07 * ring(k, 3.4, 7), 0, .16 * math.sin(2 * math.pi * part(t, w, w + .36)))).to_quaternion(); size = SMALL * (1 + .07 * math.exp(-k * 13))
        return pos, turn, size
    CENTRE = Vector((-1.2, -3.2, 5.6))
    def pose(s, t):                             # the first world in the library is the one that gets picked
        pos, turn, size = flying(s, t)
        if s == 0 and t > T.PICK - .2:
            near = soft(part(t, T.PICK - .2, T.PICK)) * .5; pos = pos + Vector((0, -near, 0)); press = math.exp(-((t - T.PICK - .04) / .045) ** 2); size *= 1 - .06 * press
            go = soft(part(t, T.DIVE - .08, T.DIVE + .6)); pos = pos.lerp(CENTRE, go); size = mix(size, 1, go)
        return pos, turn, size
    for s in range(8):
        g, lid, shells, w = block(s); plays(g, frames, lambda t, s=s: pose(s, t)); shows_when(g, frames, lambda t: t >= T.NAME)
        for o in (lid, *lid.children): bpy.data.objects.remove(o)

    for s in range(8):
        o = ray("far"); land = T.LANDS[s]; plays(o, frames, lambda t, s=s, land=land: (slot(s) + Vector((0, -1.0, 0)) - lean * 1.2, along(lean), (max(1e-4, 19 * part(t, land - .34, land - .14)), 1, 2.6 * (1 - .8 * part(t, land, land + .3))))); curve(o, "color", 3, frames, [1.5 * part(f / 60, land - .34, land - .16) * (1 - part(f / 60, land, land + .3)) for f in frames]); shows_when(o, frames, lambda t, land=land: land - .34 < t < land + .3); star(frames, slot(s) + Vector((0, -1.1, 0)), land, 2.2, .26)

    # The name. This very logo flies to the corner and is the app's icon from then on
    marked = title(frames, T.NAME, POINT, T.SPELL, T.HOPS, T.DOCK - .16); mark = logo(TILE); halo(frames, lambda t: marked(t)[0] + Vector((0, 1.6, 0)), T.NAME, T.DOCK)
    def flies(t):
        pos, turn, size = marked(t); p = soft(part(t, T.DOCK - .04, T.DOCK + .42))
        if p > 0: pos = pos.lerp(CORNER, p) + Vector((0, -1.5 * math.sin(math.pi * p), .8 * math.sin(math.pi * p))); turn = Quaternion((0, 0, 1), 2 * math.pi * p) @ turn.slerp(Quaternion(), p); size = mix(size, 1.02 / TILE, p)
        return pos, turn, size * (1 + .3 * ring(t - T.DOCK - .42, 3.4, 8))
    plays(mark, frames, flies)

    # The library grows out from behind the logo
    root = empty("library"); inner = empty("inner", root, MID - CORNER)
    plate(*BOARD, .34, .62, clay("B9BCC8", .6), inner, soft=.07); plate(1.56, BOARD[1], .1, .62, clay("A7ABBA", .6), inner, (-BOARD[0] / 2 + .78, -.17, 0), soft=.04)
    for k, name in enumerate(("house", "layers", "calendar", "heart")):
        spot_ = Vector((-BOARD[0] / 2 + .78, -.26, BOARD[1] / 2 - 2.35 - k * 1.05)); i = icon(name, .56, .032, clay(YELLOW if k == 1 else "E9E5E2", .5, .25 if k == 1 else 0), inner); a = T.DOCK + .5 + .06 * k         # only once the logo sits still
        plays(i, frames, lambda t, spot_=spot_, a=a: (spot_, (0, 0, 0), max(1e-4, back(part(t, a, a + .24), 2.2))))
    def grown(t): p = part(t, T.DOCK + .24, T.DOCK + .72); return CORNER, Euler((0, 0, -.9 * (1 - out(p, 3)))).to_quaternion(), max(1e-4, back(p, .9))
    plays(root, frames, grown); shows_when(root, frames, lambda t: t > T.DOCK + .24)
    done = [.42, .75, .2, 1, .58, .33, .9, .12]
    for s in range(8):
        at_ = slot(s) - MID; z = at_.z - 1.38 - .26; plate(1.84, .13, .09, .06, clay("A0A4B4", .6), inner, (at_.x, -.2, z), soft=.02); bar = empty("bar", inner, (at_.x - .92, -.24, z)); plate(1.84 * done[s], .13, .09, .06, clay(YELLOW, .4, .12), bar, (.92 * done[s], 0, 0), soft=.02)
        plays(bar, frames, lambda t, s=s, w=(at_.x - .92, -.24, z): (w, (0, 0, 0), (max(1e-4, out(part(t, T.LANDS[s], T.LANDS[s] + .35))), 1, 1)))

    arrow = thing(plate_([POINTER], .13, .03), clay(CREAM, .45, .08)); tap = slot(0) + Vector((.1, -1.5, -.3)); come = T.PICK - .62
    def pointing(t): p = soft(part(t, come, T.PICK - .1)); press = math.exp(-((t - T.PICK - .02) / .05) ** 2); q = soft(part(t, T.DIVE - .06, T.DIVE + .3)); return Vector((7, -3, .5)).lerp(tap, p) + Vector((2.5 * q, 0, -5 * q + 1.0 * math.sin(math.pi * p))) + Vector((0, .3 * press, 0)), Euler((0, .12, -.25)).to_quaternion(), .95 - .16 * press
    plays(arrow, frames, pointing); shows_when(arrow, frames, lambda t: come < t < T.DIVE + .3)

    for k in range(12):
        o = ray("far"); th = 2 * math.pi * k / 12 + .26; plays(o, frames, lambda t, th=th: (pose(0, t)[0] + Vector((0, .3, 0)), (0, -th - .5 * (t - T.PICK), 0), (max(1e-4, 7.5 * out(part(t, T.PICK, T.PICK + .3), 2)), 1, 1.5))); curve(o, "color", 3, frames, [1.3 * part(f / 60, T.PICK, T.PICK + .05) * (1 - part(f / 60, T.DIVE + .1, T.DIVE + .6)) for f in frames]); shows_when(o, frames, lambda t: T.PICK < t < T.DIVE + .6)

    mouth = CENTRE + Vector((0, -.45, -1.36)); inside = mouth + Vector(worlds.EYE); hit = T.at(1)
    def eye(t):
        q = soft(part(t, T.SWEEP, T.NAME)); o = out(part(t, T.NAME, T.NAME + .3), 2.6); r = out(part(t, T.DOCK - .05, T.LANDS[2]), 2.4) * soft(part(t, T.DOCK - .05, T.DOCK + .3)); d = soft(part(t, T.DIVE - .06, T.EPISODE - T.FADE) ** 1.12)        # still by the time the pictures change over
        a = Vector((3.2, -15.5, 2.0)).lerp(Vector((-1.2, -21.0, 6.2)), soft(t / T.SWEEP)); near = Vector((0, -17.5, 5.0)); k = t - T.NAME; b = Vector((1.8 * math.sin(k * .55 - .4), -26.6 - .3 * k, 5.2)); c = Vector((-7.5, -18.5, 7.0)).lerp(Vector((2.2, -21.4, 5.9)), out(part(t, T.DOCK, T.PICK), 1.7))
        pos = a.lerp(near, q).lerp(b, o).lerp(c, r); to = Vector((0, 0, 1.9)).lerp(Vector((0, 0, 2.7)), soft(t / T.SWEEP)).lerp(POINT, q).lerp(Vector((0, 0, 5.1)), o).lerp(MID, r); roll = .05 * math.sin(math.pi * q) * (1 - o) - .10 * (r * (1 - r) * 4)
        pos, to = pos.lerp(inside, d), to.lerp(inside + Vector((0, 4, 0)), soft(part(t, T.DIVE - .06, T.DIVE + .62))); jolt = shake(t, hit, .22) + shake(t, T.NAME, .5); return pos + jolt * (1 - d), look(pos, to, roll * (1 - d))
    def sharp(t):
        pos = eye(t)[0]; d = part(t, T.DIVE, T.DIVE + .55); return mix((Vector((0, mix(0, 2.6, part(t, T.DOCK, T.LANDS[0])), 5)) - pos).length, max(.8, mouth.y + .4 - pos.y), d), .22 * (1 + 14 * d)
    camera(frames, eye, 50, sharp, lambda t: beat(t, .022, T.DIVE))


# ---- shot two: the episode ----------------------------------------------------------------------

def episode(frames):
    w = empty("world"); cars = worlds.train(w, 9.0)
    lamp("SUN", "evening", 2.0, "FFC79A", .12, None, (0, 0, 0), (.55, .75, -.55)); lamp("SUN", "sky", .9, "C3B4E8", .6, None, (0, 0, 0), (-.3, .5, -.8)); lamp("AREA", "front", 70, "FFE0C0", 5, None, (-1, -5, 5), (0, .4, .6))
    def going(t): k = max(0, t - T.EPISODE - T.FADE); return SPEED * (k + .22 * math.exp(-k / .22) - .22)
    plays(cars, frames, lambda t: ((-going(t), .36, .45 + .006 * math.sin(t * 27)), (0, 0, 0), 1.0))
    drift = bpy.data.materials["clay 83789E 0.16 0.0"].node_tree if "clay 83789E 0.16 0.0" in bpy.data.materials else None
    if drift: curve(drift, 'nodes["drift"].inputs["Location"].default_value', 1, frames, [f / 60 * .16 for f in frames])
    def eye(t):
        k = t - T.EPISODE; p = soft(part(k, T.FADE * .6, 1.0) ** .85); x = -going(t) * soft(part(k, 0, .9)); a = Vector(worlds.EYE); b = Vector((-1.9 + x + .28 * k, -4.4, mix(.72, 1.15, soft(k / 2.6)))); c = a + Vector((0, 4, 0)); d = Vector((-.55 + x + .1 * k, .5, 1.05)); pos = a.lerp(b, p); return pos, look(pos, c.lerp(d, p), .07 * math.sin(math.pi * p))
    ob = camera(frames, eye, 50)
    # How far along it is, where a player would show it
    hud = empty("hud", ob, (0, -.083, -.5)); lit_, dim = clay(YELLOW, .5, .8, 0), clay("E9DCD2", .5, .35, 0); long = .30
    plate(long, .0036, .001, .0017, dim, hud, (0, 0, 0), .0003, turn=(-math.pi / 2, 0, 0)); bar = empty("bar", hud); plate(1, .0036, .001, .0017, lit_, bar, (.5, 0, 0), .0003, turn=(-math.pi / 2, 0, 0)); knob = ball(.0045, lit_, hud)
    def seen(t): return long * (.18 + .30 * part(t, T.EPISODE, T.LISTS))
    plays(bar, frames, lambda t: ((-long / 2, 0, .0006), (0, 0, 0), (seen(t), 1, 1))); plays(knob, frames, lambda t: ((-long / 2 + seen(t), 0, .001), (0, 0, 0), .0045))
    for o in below(hud): o.visible_shadow = False
    shows_when(hud, frames, lambda t: t > T.EPISODE + .55); wipe(ob, frames, T.FLASH[0], .45)
    # The evening sun, in shafts
    for k, (off, wide, power) in enumerate(((1.5, 2.6, .5), (4.6, 1.3, .38), (-2.6, 1.8, .42), (7.4, 2.2, .4))):
        o = beam(26, wide); plays(o, frames, lambda t, off=off: ((eye(t)[0].x * .96 + off, 4.0, 3.2), (0, -math.radians(30), 0), 1.0)); curve(o, "color", 3, frames, [power * soft(part(f / 60, T.EPISODE + .3, T.EPISODE + 1.2)) for f in frames])


# ---- four more worlds, a beat each --------------------------------------------------------------

def world(i, frames, eye, lens=42):
    w = empty("world"); worlds.SHOWS[i](w); bpy.context.view_layer.update()
    for o in w.children:                        # built for a poster, seen here as wide as the screen
        d = o.dimensions
        if 1.7 < d.x < 1.73: o.scale.x *= 2.8
        elif d.x > 1.2: o.scale.x *= 1.6
        elif d.x < .04: o.location.x *= 2.0; o.visible_shadow = False
    lamp("SUN", "key", 2.6, "FFE2BE", .1, None, (0, 0, 0), (.6, .75, -.6)); lamp("SUN", "side", .8, "C3CCF2", .5, None, (0, 0, 0), (-.6, .5, -.4))
    a, b = frames[0] / 60, (frames[-1] + 1) / 60
    def pose(t): pos, to, roll = eye(part(t, a, b), t - a); return Vector(pos), look(pos, to, roll)
    ob = camera(frames, pose, lens, lambda t: ((pose(t)[0] - Vector((0, .4, 1.2))).length, 5.6), lambda t: beat(t, .06))
    for k, cut in enumerate((*T.FLASH, T.DEVICES)): wipe(ob, frames, cut, .8, 1 if k % 2 == 0 else -1)
    return {o.name.split(".")[0]: o for o in below(w)}, a


def rocket(frames):
    parts, a = world(3, frames, lambda p, k: ((.5 - .3 * p, -2.75 + .35 * p, .85 + .35 * out(p, 1.6)), (.02 * p, .4, 1.22 + .28 * out(p, 1.6)), .14 - .22 * p)); r = parts["rocket"]
    up = Vector((math.sin(.42), 0, math.cos(.42))); plays(r, frames, lambda t: (Vector((-.46, -.16, .60)) + up * (1.5 * (t - a) ** 1.25 * 1.7) + Vector((.006 * math.sin(t * 90), 0, 0)), (0, .42, 1.5 * (t - a)), 1.0)); q = parts["planet"]; plays(q, frames, lambda t: ((.14, .5, 1.72), (.32, .42, 1.2 * (t - a)), 1.0))


def robot(frames):
    parts, a = world(1, frames, lambda p, k: ((-.8 + .9 * p, -2.75 + .55 * out(p), .85), (.02, .4, 1.12), -.1 + .14 * p)); r = parts["robot"]
    plays(r, frames, lambda t: (Vector((.02, .44, .62 + .16 * math.sin(math.pi * part(t, a, a + .3)))), (0, .10 * ring(t - a - .28, 4, 7), mix(-1.5, .22, back(part(t, a, a + .32), 1.6))), 1.0))


def whale(frames):
    parts, a = world(2, frames, lambda p, k: ((.7 - .75 * p, -2.75 + .4 * p, .8 + .3 * p), (.02, .45, 1.22 + .1 * p), .1 - .14 * p)); w, tail, drops = parts["whale"], parts["tail"], parts["drops"]
    plays(w, frames, lambda t: (Vector((mix(.42, -.12, part(t, a - .1, a + .48)), .44, mix(.55, 1.5, out(part(t, a - .1, a + .5), 1.9)))), (0, mix(1.35, .55, part(t, a, a + .48)), 0), 1.0)); turn = tail.rotation_euler.y; at_ = tail.location.copy(); plays(tail, frames, lambda t: (at_, (0, turn + .3 * math.sin((t - a) * 14), 0), 1.0))
    plays(drops, frames, lambda t: ((.34, .36, .5 - .5 * (t - a) ** 2), (0, 0, 0), .35 + 1.5 * out(part(t, a - .05, a + .5), 1.8)))


def sword(frames):
    hit = frames[0] / 60 + .07
    parts, a = world(7, frames, lambda p, k: (Vector((.7 - .5 * p, -2.7 + .4 * p, .8 + .1 * p)) + shake(k, .07, .09), (.08, .4, 1.2), -.14 + .1 * p)); s = parts["sword"]
    plays(s, frames, lambda t: (Vector((0, .36, .5 + 1.5 * (1 - part(t, a - .03, hit)) ** 1.5)), (.05, .17 + .16 * ring(t - hit, 7, 9), 0), 1.0))


# ---- shot three: every screen -------------------------------------------------------------------

def footage(level=1.0):
    """The episode, as light: what the last shot rendered, before it was turned into a picture."""
    m = bpy.data.materials.new("screen"); m.use_nodes = True; n = m.node_tree.nodes; l = m.node_tree.links; n.clear(); first = min(int(p.stem) for p in (BUILD / "footage").glob("*.exr")); last = int(round(T.LISTS * 60)) + 2
    img = bpy.data.images.load(str(BUILD / f"footage/{first:05d}.exr")); img.source = "SEQUENCE"; tex = n.new("ShaderNodeTexImage"); tex.image = img; tex.extension = "EXTEND"; u = tex.image_user; u.frame_start = first; u.frame_offset = first - 1; u.frame_duration = last - first + 1; u.use_auto_refresh = True
    off = n.new("ShaderNodeEmission"); off.inputs[0].default_value = (*rgb("7C86A3"), 1); off.inputs[1].default_value = .42; e = n.new("ShaderNodeEmission"); l.new(tex.outputs[0], e.inputs[0]); mixer = n.new("ShaderNodeMixShader"); mixer.name = "on"; mixer.inputs[0].default_value = level; o = n.new("ShaderNodeOutputMaterial"); l.new(off.outputs[0], mixer.inputs[1]); l.new(e.outputs[0], mixer.inputs[2]); l.new(mixer.outputs[0], o.inputs[0]); return m


def screen(w, parent, at_, mat):
    h = w * 9 / 16
    def build(bm):
        uv = bm.loops.layers.uv.new("uv"); f = bm.faces.new([bm.verts.new(v) for v in ((-w / 2, 0, -h / 2), (w / 2, 0, -h / 2), (w / 2, 0, h / 2), (-w / 2, 0, h / 2))])
        for loop, c in zip(f.loops, ((0, 0), (1, 0), (1, 1), (0, 1))): loop[uv].uv = c
    bm = bmesh.new(); build(bm); me = bpy.data.meshes.new("screen"); bm.to_mesh(me); bm.free(); return thing(me, mat, parent, at_)


def devices(frames):
    room("7DBCB2", [(T.LIT[0], (2.3, 3, 4), "8FBCA0"), (T.LIT[2] + T.BEAT * .75, (7, -2.6, 1), "7DB4C9")], frames=frames); body, dark, foot = clay("C9C7CC", .42, metal=.25), clay("6E7084", .5), clay("B4B4BE", .5)
    # The computer it was playing on
    lap = empty("laptop", None, (-4.9, -3.0, 0), (0, 0, .30)); plate(5.2, 3.5, .17, .28, body, lap, (0, 0, .13), .05, turn=(-math.pi / 2, 0, 0)); plate(4.5, 1.45, .02, .1, dark, lap, (0, .42, .222), .006, turn=(-math.pi / 2, 0, 0)); plate(1.5, .85, .02, .1, clay("B4B4BE", .5), lap, (0, -1.1, .222), .006, turn=(-math.pi / 2, 0, 0))
    top = empty("top", lap, (0, 1.72, .22), (-.24, 0, 0)); plate(5.2, 3.2, .13, .2, body, top, (0, .03, 1.6), .04); plate(5.02, 3.02, .03, .13, dark, top, (0, -.04, 1.6), .008); first = screen(4.8, top, (0, -.062, 1.62), footage())
    # The rest of the house
    tv = empty("tv", None, (2.3, 3.0, 0), (0, 0, -.05)); plate(9.4, 5.5, .22, .2, dark, tv, (0, 0, 4.15), .06); on = [footage(0) for _ in range(3)]; screen(9.05, tv, (0, -.125, 4.15), on[0]); box(.7, .16, 1.4, foot, tv, (0, .1, .85), .05); plate(3.4, 1.5, .12, .3, foot, tv, (0, 0, .07), .04, turn=(-math.pi / 2, 0, 0))
    tab = empty("tablet", None, (3.5, -3.4, 0), (0, 0, -.22)); lean = empty("lean", tab, (0, 0, .06), (-.30, 0, 0)); plate(3.5, 2.2, .12, .2, body, lean, (0, 0, 1.1), .04); plate(3.36, 2.06, .02, .14, dark, lean, (0, -.055, 1.1), .006); screen(3.2, lean, (0, -.069, 1.1), on[1]); box(1.2, .9, .07, foot, tab, (0, .35, .04), .03)
    ph = empty("phone", None, (7.0, -2.6, 0), (0, 0, -.38)); lean2 = empty("lean", ph, (0, 0, .06), (-.26, 0, 0)); plate(2.5, 1.24, .13, .2, body, lean2, (0, 0, .62), .05); plate(2.38, 1.12, .02, .15, dark, lean2, (0, -.06, .62), .006); screen(1.93, lean2, (0, -.074, .62), on[2]); box(.9, .6, .07, foot, ph, (0, .25, .04), .03)
    for m, a in zip(on, T.LIT): curve(m.node_tree, 'nodes["on"].inputs[0].default_value', None, frames, [soft(part(f / 60, a - .02, a + .08)) for f in frames])
    # Each jumps when the picture reaches it, and all of them once more together
    bpy.context.view_layer.update(); m = first.matrix_world.copy()
    for ob, times, high in ((tv, (T.LIT[0], T.at(32)), .55), (tab, (T.LIT[1], T.at(32.25)), .6), (ph, (T.LIT[2], T.at(32.5)), .6), (lap, (T.at(33),), .5)):
        home, yaw = ob.location.copy(), ob.rotation_euler.z
        def hops(t, home=home, yaw=yaw, times=times, high=high): return home + Vector((0, 0, sum(high * math.sin(math.pi * part(t, h, h + .26)) + .10 * abs(ring(t - h - .26, 4, 9)) for h in times))), Euler((0, sum(.07 * math.sin(2 * math.pi * part(t, h, h + .30)) for h in times), yaw)).to_quaternion(), 1.0
        plays(ob, frames, hops)
    source = m @ Vector((1.2, -.25, .2))
    for a, b, when, wide in ((source, tv.matrix_world @ Vector((-4.2, -.3, 4.3)), T.LIT[0], 1.9), (source, tab.matrix_world @ Vector((-1.5, -.2, 1.5)), T.LIT[1], 1.5), (tv.matrix_world @ Vector((3.6, -.3, 2.3)), ph.matrix_world @ Vector((.2, -.2, 1.2)), T.LIT[2], 1.4)): cast(frames, a, b, when - .22, when, wide)
    for ob, z, a in ((tv, 4.15, T.LIT[0]), (tab, 1.2, T.LIT[1]), (ph, .7, T.LIT[2])): star(frames, ob.matrix_world @ Vector((0, -.6, z)), a, 5.5 if ob == tv else 2.6)
    near = 4.8 / (36 / 50) * .985; start = m @ Vector((0, -near, 0)); q0 = m.to_quaternion() @ Euler((math.pi / 2, 0, 0)).to_quaternion()
    def eye(t):
        k = t - T.DEVICES; p = out(part(k, .03, .95), 2.6) * soft(part(k, 0, .35)); pos = Vector((mix(7.5, -1.5, out(k / 3.2, 1.6)), -27.2 + .5 * k, 7.6)); q = look(pos, (.35, 0, 3.0)); whip = part(t, T.LISTS - .22, T.LISTS) ** 2.4; return start.lerp(pos, p) + shake(t, T.LIT[0] + .26, .12), Quaternion((0, 0, 1), -1.1 * whip) @ q0.slerp(q, p)
    ob = camera(frames, eye, 50, lambda t: (max(4, (eye(t)[0] - Vector((0, -1, 2))).length) if t > T.DEVICES + .3 else mix(near, (eye(t)[0] - Vector((0, -1, 2))).length, part(t, T.DEVICES, T.DEVICES + .3)), .3), lambda t: beat(t, .018)); wipe(ob, frames, T.DEVICES, 3.5); wipe(ob, frames, T.LISTS, 12, -1)


# ---- shot four: the lists -----------------------------------------------------------------------

def tick(size, mat, wide, parent, at_=(0, 0, 0)): return tube([(-.30 * size, 0, .0), (-.08 * size, 0, -.22 * size), (.32 * size, 0, .24 * size)], wide, mat, parent, at_)


def lists(frames):
    a = T.LISTS; mid = Vector((0, 0, 5.1)); room("7DB4C9", [(T.LISTS - .35, (-14, 0, 5), "B99AD3")], frames=frames); g, lid, shells, w = block(0)
    for o in (lid, *lid.children): bpy.data.objects.remove(o)
    def pulled(late, pose):
        """Any of these ends in the point the closing logo comes out of."""
        def then(t):
            pos, turn, size = pose(t); p = part(t, T.GATHER + late, T.END - .03)
            if p > 0: turn = turn if isinstance(turn, Quaternion) else Euler(turn).to_quaternion(); pos, swirl, k = drawn_in(pos, Vector((0, -1.2, 6.0)), p, .7); return pos, swirl @ turn, size * k
            return pos, turn, size
        return then
    plays(g, frames, pulled(.12, lambda t: (mid + Vector((0, 0, .45 * math.sin(math.pi * part(t, T.SEEN, T.SEEN + .26)))), (0, 0, .10 * math.sin((t - a) * 1.6) - 2.4 * (1 - out(part(t, a, a + .5)))), 1.35 * max(1e-4, back(part(t, a, a + .34), 1.4)))))
    badge = empty("badge"); thing(cone_(.62, .62, .3, 64, .07), clay("57B99B", .4, .05, coat=.5), badge, turn=(math.pi / 2, 0, 0)); tick(1.0, clay(CREAM, .5, .2), .075, badge, (0, -.2, 0))
    plays(badge, frames, pulled(.1, lambda t: (mid + Vector((1.25, -1.0, 1.85)), (0, 0, -5 * (1 - out(part(t, T.SEEN, T.SEEN + .4)))), max(1e-4, 1.15 * back(part(t, T.SEEN, T.SEEN + .24), 3.2)))))
    for k, x in enumerate((-5.1, 5.1)):
        s = -1 if k == 0 else 1; c = empty("coin"); home = Vector((x, -.4, 5.2)); size = 2.7
        if k == 0: plate(size, size, .55, .6, clay("40537A", .45, coat=.4), c, soft=.09); f = size / 200; [thing(plate_([[((px - 100) * f * 1.05, (py + 100) * f * 1.05) for px, py in pts] for pts, _ in OUT[n]], .1, .012), m, c, (0, -.31, 0)) for n, m in (("anilist_l", clay("35A9EE", .45, .08)), ("anilist_a", clay(CREAM, .5, .16)))]
        else: plate(size, size, .55, .6, clay("4767AE", .45, coat=.4), c, soft=.09); f = size / 192; [thing(plate_([[((px - 97) * f, (py + 97) * f) for px, py in pts]], .1, .012), clay(CREAM, .5, .16), c, (0, -.31, 0)) for pts, _ in OUT["mal"]]
        told = T.TOLD[k]; come = T.at(34.5 + .25 * k)
        plays(c, frames, pulled(.06 * k, lambda t, home=home, told=told, come=come, k=k, s=s: (home + Vector((s * 5 * (1 - back(part(t, come, come + .36), 1.3)), 0, .1 * math.sin(t * 1.8 + k * 2) + .6 * math.sin(math.pi * part(t, told, told + .34)))), (0, 0, .14 * math.sin(t * 1.3 + k) + 2 * math.pi * out(part(t, told - .02, told + .5), 2.2)), max(1e-4, back(part(t, come, come + .3), 1.4) * (1 + .16 * ring(t - told, 3, 6))))))
        b2 = empty("b"); thing(cone_(.44, .44, .24, 64, .06), clay("57B99B", .4, .05, coat=.5), b2, turn=(math.pi / 2, 0, 0)); tick(.7, clay(CREAM, .5, .2), .055, b2, (0, -.16, 0)); plays(b2, frames, pulled(.05, lambda t, home=home, told=told: (home + Vector((1.25, -.75, 1.25)), (0, 0, 0), max(1e-4, 1.1 * back(part(t, told + .12, told + .34), 3)))))
        cast(frames, (s * 1.25, -.2, 5.1), (s * 3.8, -.5, 5.15), told - .2, told, 1.5, .6, T.GATHER + .05)
    n = 12
    for i in range(n):
        x = (i - (n - 1) / 2) * .46; m = clay.__wrapped__(YELLOW if i < 3 else "B9BCC8", .5, .1 if i < 3 else 0); p = plate(.36, .17, .12, .08, m, None, (x, -.3, 2.35), .02); plays(p, frames, pulled(.02 * i, lambda t, x=x, i=i: (Vector((x, -.3, 2.3 + .3 * math.sin(math.pi * part(t, T.SEEN + .02 * abs(i - 3), T.SEEN + .02 * abs(i - 3) + .22)))), (0, 0, 0), max(1e-4, back(part(t, a + .14 + i * .02, a + .38 + i * .02), 1.8)) * (1 + .7 * ring(t - T.SEEN, 3, 6) * (i == 3)))))
        if i == 3:
            for name in ("Base Color", "Emission Color"):
                for k in range(3): curve(m.node_tree, f'nodes["Principled BSDF"].inputs["{name}"].default_value', k, frames, [mix(rgb("B9BCC8")[k], rgb(YELLOW)[k], part(f / 60, T.SEEN, T.SEEN + .06)) for f in frames])
    core = ghost(ball(1, shine_mat("FFD05A", True))); plays(core, frames, lambda t: ((0, -1.2, 6.0), (0, 0, 0), max(1e-4, 2.2 * part(t, T.GATHER + .1, T.END) ** 1.6 * (1 + .18 * math.sin(t * 60))))); curve(core, "color", 3, frames, [1.9] * len(frames)); shows_when(core, frames, lambda t: t > T.GATHER + .1)
    def eye(t): k = t - T.LISTS; q = soft(part(t, T.GATHER, T.END)); pos = Vector((mix(-4.5, 1.5, out(k / 2.9, 1.5)), -22.6 + .3 * k + 3.5 * q, 5.6)); whip = (1 - part(t, a, a + .24)) ** 2.6; return pos, Quaternion((0, 0, 1), 1.0 * whip) @ look(pos, Vector((0, 0, 4.75)).lerp(Vector((0, 0, 6.0)), q), .05 * q)
    ob = camera(frames, eye, 50, lambda t: (22.4, .3), lambda t: beat(t, .02, T.GATHER)); wipe(ob, frames, T.LISTS, 12, -1)


# ---- shot five: the name again ------------------------------------------------------------------

def end(frames):
    a = T.END; front = Vector((0, -1.2, 6.6)); point = Vector((0, -1.2, 6.0)); room("B99AD3", [(a, point, "8E9FE3")], frames=frames); marked = title(frames, a, front, T.at(41), [T.LAST - T.at(.5), T.at(45), ]); mark = logo(TILE); plays(mark, frames, marked); burst(frames, a, point, 110, gone=T.at(45.5)); halo(frames, lambda t: marked(t)[0] + Vector((0, 2.2, 0)), a, long=21, calm=T.LINE)
    def rises(ob, at_, late, far=1.6): base = Euler((math.pi / 2, 0, 0)).to_quaternion(); plays(ob, frames, lambda t: (Vector(at_) + Vector((0, 0, -far * (1 - back(part(t, late, late + .34), 1.6)))), Quaternion((1, 0, 0), -1.3 * (1 - out(part(t, late, late + .34)))) @ base, max(1e-4, out(part(t, late, late + .25), 2)))); shows_when(ob, frames, lambda t: t > late)
    rises(words(LINE, .86, clay(CREAM, .5, .1), thick=.08, soft=.012, font="medium", space=1.0), (0, front.y, 4.0), T.LINE - .06, .9)
    pill = empty("pill"); ink = clay(INK, .5); site = words(BUTTON, .62, ink, pill, thick=.04, soft=.006); cap = words("D", .62, ink); bpy.context.view_layer.update()
    xs = [c[0] for c in site.bound_box]; ys = [c[1] for c in cap.bound_box]; site.location = (-(min(xs) + max(xs)) / 2, -.17, -(min(ys) + max(ys)) / 2 + .03); bpy.data.objects.remove(cap)      # the middle of its capitals on the middle of the button
    plate(max(xs) - min(xs) + 1.5, 1.25, .3, .4, clay(YELLOW, .4, .02, .1, coat=.6), pill, soft=.06); plays(pill, frames, lambda t: ((0, -1.2, 2.35), (0, 0, .3 * ring(t - T.SITE - .1, 2, 5)), max(1e-4, back(part(t, T.SITE - .04, T.SITE + .22), 2.6) * (1 + .07 * ring(t - T.LAST, 3, 6)))))
    for s, (x, y, z, yaw) in enumerate([(-9.0, 3.0, 9.2, .3), (8.4, 1.6, 2.7, -.35), (-3.2, 7.0, 10.1, .1), (9.3, 3.5, 9.0, -.3), (-8.4, 1.6, 2.6, .38), (3.4, 7.0, 10.0, -.1), (-11.3, 6.5, 6.1, .3), (11.4, 6.5, 6.0, -.3)]):
        g, lid, shells, w = block(s)
        for o in (lid, *lid.children): bpy.data.objects.remove(o)
        def out_there(t, s=s, x=x, y=y, z=z, yaw=yaw):
            nod = sum(ring(t - h, 2.6, 6) for h in (T.at(41), T.LINE, T.SITE, T.LAST)); return (point + Vector((0, 2.6, 0))).lerp(Vector((x, y, z + .16 * math.sin(t * 1.1 + s * 1.7) + .3 * nod)), back(part(t, a, a + .5), 1.1)), Quaternion((0, 0, 1), 2 * math.pi * (1 - out(part(t, a, a + .75), 2.6)) * (-1) ** s) @ Euler((.05 * math.sin(t * .8 + s), .05 * math.sin(t * .9 + s * 2) + .12 * nod * (-1) ** s, yaw + .1 * math.sin(t * .7 + s))).to_quaternion(), max(.02, out(part(t, a, a + .35), 2))
        plays(g, frames, out_there)
    def eye(t): k = t - T.END; pos = Vector((1.3 * math.cos(.35 * k + .3), mix(-18.5, -29.4, out(part(k, 0, .32), 2.6)) + .22 * k, 6.0)); return pos + shake(t, a, .5), look(pos, (0, 0, 5.3))
    camera(frames, eye, 50, lambda t: ((eye(t)[0] - Vector((0, -1.2, 5))).length, .1), lambda t: beat(t, .02))


LINE, BUTTON = "Your anime. Your computer.", "Download at anibeam.app"     # the first is the website's own


# ---- rendering ----------------------------------------------------------------------------------

def main():
    global S
    p = argparse.ArgumentParser(); p.add_argument("shot", choices=T.SHOTS); p.add_argument("--size", type=int, default=1440); p.add_argument("--samples", type=int, default=96); p.add_argument("--still"); p.add_argument("--step", type=int, default=1); p.add_argument("--part", default="0/1"); p.add_argument("--out", default="frames")
    o = p.parse_args(sys.argv[sys.argv.index("--") + 1:]); bpy.ops.wm.read_factory_settings(use_empty=True); S = bpy.context.scene; S.render.fps = 60
    a, b = T.SHOTS[o.shot]; frames = list(range(int(round(a * 60)), int(round(b * 60))))
    if o.shot == "episode": frames += range(int(round(T.DEVICES * 60)), int(round(T.LISTS * 60)) + 2)        # what the screens in the next shot show
    S.frame_start, S.frame_end = 0, int(T.LENGTH * 60) + 2; w = bpy.data.worlds.new("air"); S.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (*rgb("A9B0C6" if o.shot != "episode" else "C9A6B4"), 1); w.node_tree.nodes["Background"].inputs[1].default_value = .75 if o.shot != "episode" else .55
    globals()[o.shot](frames)
    S.render.engine = "CYCLES"; prefs = bpy.context.preferences.addons["cycles"].preferences; prefs.compute_device_type = "OPTIX"; prefs.get_devices()
    for d in prefs.devices: d.use = d.type == "OPTIX"
    c = S.cycles; c.device = "GPU"; c.samples = o.samples; c.use_adaptive_sampling = True; c.adaptive_threshold = .02; c.use_denoising = True; c.denoiser = "OPTIX"; c.denoising_input_passes = "RGB_ALBEDO_NORMAL"; c.max_bounces = 6; c.diffuse_bounces = 3; c.glossy_bounces = 3; c.transparent_max_bounces = 64; c.sample_clamp_indirect = 4; c.caustics_reflective = c.caustics_refractive = False; c.use_animated_seed = True
    r = S.render; r.use_persistent_data = True; r.resolution_y = o.size; r.resolution_x = o.size * 16 // 9; r.use_motion_blur = True; r.motion_blur_shutter = .5 * o.step; S.view_settings.view_transform = os.environ.get("VIEW", "Khronos PBR Neutral"); S.view_settings.look = "None"; S.view_settings.exposure = float(os.environ.get("EV", 0))
    for ob in S.objects: ob.cycles.use_deform_motion = False
    folder = BUILD / o.out; k, of = map(int, o.part.split("/")); todo = [int(round(float(t) * 60)) for t in o.still.split(",")] if o.still else [f for f in frames if f % o.step == 0]; todo = todo[len(todo) * k // of: len(todo) * (k + 1) // of]; began = time.time(); (BUILD / "footage").mkdir(exist_ok=True)
    for i, f in enumerate(todo):
        to = folder / o.shot / f"{f:05d}.png"
        if to.exists() and not o.still: continue
        S.frame_set(f); s = r.image_settings
        if o.shot == "episode": s.media_type = "IMAGE"; s.file_format = "OPEN_EXR"; s.color_depth = "16"; s.exr_codec = "DWAA"; r.filepath = str(BUILD / f"footage/{f:05d}.exr")
        else: s.file_format = "PNG"; s.color_depth = "8"; s.compression = 20; r.filepath = str(to)
        bpy.ops.render.render(write_still=True)
        if o.shot == "episode": s.file_format = "PNG"; s.color_depth = "8"; s.compression = 20; to.parent.mkdir(parents=True, exist_ok=True); bpy.data.images["Render Result"].save_render(str(to), scene=S)
        print(f"DONE {o.shot} {f} {i + 1}/{len(todo)} {(time.time() - began) / (i + 1):.2f}s each", flush=True)


main()
