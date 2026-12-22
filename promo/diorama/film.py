"""The shots. Run by Blender:

blender -b --factory-startup -P film.py -- <shot> [--size 1440] [--samples 96] [--still seconds,...] [--step 1] [--part 0/1] [--exr]"""
import argparse, os, pathlib, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from kit import *
import timeline as T
import worlds

WALL, SHELL, FILE, MARK, CREAM, INK, YELLOW, SOFT = os.environ.get("WALL", "9BADCB"), "EDE3D4", "8E94AE", "C3C8DA", "FBF2E3", "2B2A36", "FFC400", "FFC21A"
BIG, TILE = 2.5, 2.25         # the name and the logo beside it
SPEED = .62             # the train, per second


# ---- the room -----------------------------------------------------------------------------------

def room(depth=11.0, r=7.0):
    """One bent sheet of paper, floor into wall, and the same three lamps in every shot."""
    pts = [(-60, 0), *((depth - r + r * math.sin(a), r - r * math.cos(a)) for a in np.linspace(0, math.pi / 2, 24)), (depth, 60)]
    def build(bm):
        rows = [[bm.verts.new((x, y, z)) for y, z in pts] for x in (-90, 90)]
        for i in range(len(pts) - 1): bm.faces.new((rows[0][i], rows[1][i], rows[1][i + 1], rows[0][i + 1]))
    thing(mesh_of(build), clay(WALL, .92, 0, 0))
    lamp("AREA", "key", 5200, "FFE6C4", 11, None, (-15, -15, 21), (0, 1, 3)); lamp("AREA", "fill", 3000, "CBD6FF", 20, None, (18, -20, 9), (0, 1, 4)); lamp("AREA", "rim", 1500, "FFD9A8", 9, None, (10, 6, 17), (0, 0, 3))


def camera(frames, pose, lens=50, blur=None):
    d = bpy.data.cameras.new("eye"); d.lens = lens; d.clip_end = 300; d.clip_start = .02; ob = keep(bpy.data.objects.new("eye", d)); S.camera = ob; plays(ob, frames, lambda t: (*pose(t), 1.0))
    if blur: d.dof.use_dof = True; d.dof.aperture_blades = 0; curve(d, "dof.focus_distance", None, frames, [blur(f / 60)[0] for f in frames]); curve(d, "dof.aperture_fstop", None, frames, [blur(f / 60)[1] for f in frames])
    return ob


@functools.cache
def beam_mat():
    """A bar of light in the air: brightest along its middle, gone at both ends."""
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
    ends = maths("POWER", maths("SINE", maths("MULTIPLY", part_.outputs[0], math.pi)), 1.5); level = n.new("ShaderNodeObjectInfo"); power = maths("MULTIPLY", maths("MULTIPLY", maths("ADD", maths("MULTIPLY", wide, .55), core), ends), level.outputs["Alpha"])
    e = n.new("ShaderNodeEmission"); e.inputs[0].default_value = (*rgb("FFC93C"), 1); l.new(power, e.inputs[1]); add = n.new("ShaderNodeAddShader"); o = n.new("ShaderNodeOutputMaterial")
    l.new(n.new("ShaderNodeBsdfTransparent").outputs[0], add.inputs[0]); l.new(e.outputs[0], add.inputs[1]); l.new(add.outputs[0], o.inputs[0]); return m


def beam(length, wide, parent=None):
    """Lies along x and faces the viewer. Its colour's alpha is how bright it is."""
    ob = thing(mesh_of(lambda bm: bm.faces.new([bm.verts.new(v) for v in ((-length / 2, 0, -wide / 2), (length / 2, 0, -wide / 2), (length / 2, 0, wide / 2), (-length / 2, 0, wide / 2))]), False), beam_mat(), parent)
    ob.visible_shadow = False; ob.visible_diffuse = False; ob.visible_glossy = False; return ob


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
    was = S.frame_current; bpy.ops.rigidbody.world_add(); rb = S.rigidbody_world; rb.substeps_per_frame = 12; rb.solver_iterations = 30; rb.point_cache.frame_end = frames + 5; group = bpy.data.collections.new("bodies"); rb.collection = group; S.gravity = (0, 0, -24)
    r = random.Random(12); bodies = []
    def body(ob, kind, **more):
        group.objects.link(ob); b = ob.rigid_body; b.type = kind; b.collision_shape = "BOX"; b.friction = .7; b.restitution = .08; b.collision_margin = .01; b.use_margin = True
        for k, v in more.items(): setattr(b, k, v)
    floor = box(60, 60, 1, clay("888888"), None, (0, 0, -.5), 0); body(floor, "PASSIVE")
    for x, y, w, d in ((0, 4.6, 30, 1), (0, -4.2, 30, 1), (-6.7, 0, 1, 30), (6.7, 0, 1, 30)): wall = box(w, d, 30, clay("888888"), None, (x, y, 15), 0); body(wall, "PASSIVE", friction=.1); bodies.append(wall)
    walls, bodies = bodies + [floor], []
    for i in range(n):
        lane = (0, 4, 2, 3, 1, 5)[i % 6]; start = Vector(((-2.9, 0, 2.9)[lane % 3] + r.uniform(-.5, .5), (-1.1, 1.5)[lane // 3] + r.uniform(-.2, .2), 12 + 5 * (i // 6))) if i else Vector((0, .2, 8))        # six lanes, so nothing starts inside its neighbour
        ob = thing(box_(2, .9, 3, 0), clay("888888"), None, start, (r.uniform(-.5, .5), r.uniform(-.9, .9), r.uniform(-.6, .6)) if i else (.12, .22, .3))
        body(ob, "ACTIVE", mass=2, angular_damping=.25, linear_damping=.04, kinematic=True); ob.rigid_body.keyframe_insert("kinematic", frame=1); ob.rigid_body.kinematic = False; go = max(2, int((T.DROPS[i] - math.sqrt(max(0, start.z - 12) / 12)) * 60) + 2); ob.rigid_body.keyframe_insert("kinematic", frame=go); bodies.append(ob)        # the higher it waits, the sooner it goes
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

BOARD, COLS, ROWS, SMALL = (12.3, 8.7), 2.52, 3.98, .92
MID = Vector((0, 3.2, 5.0))
def slot(i): return MID + Vector((-2.95 + (i % 4) * COLS, -.62, 2.12 - (i // 4) * ROWS))
CORNER = MID + Vector((-BOARD[0] / 2 + .78, -.42, BOARD[1] / 2 - .8))
HOVER = [(-8.0, 2.5, 8.9, .3), (8.0, 1.0, 2.3, -.3), (-2.9, 5.0, 9.8, .1), (8.6, 3.0, 8.6, -.35), (-7.7, .6, 2.2, .35), (3.1, 5.0, 9.7, -.1), (-2.8, 1.6, 1.75, .16), (2.7, 1.4, 1.7, -.14)]


def files(frames):
    room(); n = 24; fall = heap(n, T.SWEEP + 1.4)
    def lying(i, t): v = fall[min(len(fall) - 1, int(t * 60))][i]; return Vector(v[:3]), Quaternion(v[3:])
    order = sorted(range(n), key=lambda i: -fall[-1][i][2])      # the ones on top become shows, so they need not pull through the rest
    shows_ = sorted(order[:8], key=lambda i: fall[-1][i][0]); left = sorted(range(8), key=lambda h: HOVER[h][0]); spot = {h: b for b, h in zip(shows_, left)}
    rest = [i for i in range(n) if i not in shows_]
    def lift(i): return T.SWEEP + .25 + .95 * clamp((fall[-1][i][0] + 6) / 12) + .12 * (i % 3)

    def hover(s, t): x, y, z, a = HOVER[s]; q = t * 1.1 + s * 1.7; return Vector((x + .12 * math.sin(q), y, z + .16 * math.sin(q * .8 + 1))), Euler((.05 * math.sin(q * .7), .05 * math.sin(q * .9 + 2), a + .12 * math.sin(q * .6))).to_quaternion()

    def flying(s, t):
        b = spot[s]; up = lift(b)
        if t < up: return (*lying(b, t), 1.0)
        a, qa = lying(b, up); to, qt = hover(s, t); p = soft(part(t, up, up + 1.75)); pos = a.lerp(to, p) + Vector((0, -1.2 * math.sin(math.pi * p), 1.3 * math.sin(math.pi * p) * (1 - p)))
        turn = Quaternion((0, 0, 1), 2 * math.pi * (1 - soft(part(t, up + .1, up + 1.95)))) @ qa.slerp(qt, soft(part(t, up, up + 1.0))); size = 1.0
        away = soft(part(t, T.DOCK - .1, T.DOCK + .9)); pos = MID + Vector(((pos.x - MID.x) * (1 + .45 * away), pos.y - MID.y - 1.5 * away, (pos.z - MID.z) * (1 + .5 * away)))
        if s in (0, 4): pos += Vector((7.5, 0, 4.5 if s == 0 else -4.5)) * away          # round the logo, never across it
        land = T.LANDS[s]; p = part(t, land - .95, land)
        if p > 0:
            e = soft(p ** .9); home = slot(s); pos = pos.lerp(home, e) + Vector((0, -2.6 * math.sin(math.pi * e), 0)); turn = turn.slerp(Quaternion(), out(p, 2)); size = mix(1, SMALL, e)
            if t > land: k = t - land; pos = home + Vector((0, -.1 * ring(k, 3, 9), 0)); turn = Euler((.05 * ring(k, 3.2, 8), 0, 0)).to_quaternion()
        return pos, turn, size

    # The first world in the library is the one that gets picked
    picked = 0
    def pose(s, t):
        pos, turn, size = flying(s, t)
        if s == picked and t > T.PICK - .3:
            near = soft(part(t, T.PICK - .3, T.PICK)) * .5; pos = pos + Vector((0, -near, 0)); press = math.exp(-((t - T.PICK - .06) / .05) ** 2); size *= 1 - .035 * press
            go = soft(part(t, T.DIVE - .1, T.DIVE + 1.1)); pos = pos.lerp(CENTRE, go); size = mix(size, 1, go)
        return pos, turn, size
    CENTRE = Vector((-1.2, -3.2, 5.6))

    for s in range(8):
        g, lid, shells, w = block(s); plays(g, frames, lambda t, s=s: pose(s, t)); up = lift(spot[s])
        # It stops being a file while its face is turned away
        away = next((k / 60 for k in range(int(up * 60) + 8, int(up * 60) + 130) if (pose(s, k / 60)[1] @ Vector((0, -1, 0))).y > .25), up + .8)
        shows_when(lid, frames, lambda t, a=away: t < a)
        shows_when(w, frames, lambda t, a=away: t >= a - .05)
        b = np.array(rgb(SHELL))
        for n_, o in enumerate(shells):
            a = np.array(rgb(MARK if n_ in (2, 4) else FILE))
            for k in range(3): curve(o, "color", k, frames, [mix(a[k], b[k], soft(part(f / 60, away - .25, away + .1))) for f in frames])
    for j, i in enumerate(rest):
        g, obs = file(); s = j % 8; up = lift(i)
        def go(t, i=i, s=s, up=up):
            if t < up: return (*lying(i, t), 1.0)
            a, q = lying(i, up); p = soft(part(t, up, up + 1.35)); return a.lerp(flying(s, t)[0], p) + Vector((0, 0, 1.6 * math.sin(math.pi * p))), Quaternion((0, 0, 1), 2.4 * p) @ q, mix(1, .02, part(p, .45, 1) ** 2)
        plays(g, frames, go); shows_when(g, frames, lambda t, up=up: t < up + 1.33)

    # The light: a few bars at the logo's angle, and lamps that go with them
    tilt = math.radians(30)
    for k, (late, wide, off, power, y) in enumerate(((0, 3.4, 0, 1.0, -2.8), (.16, 1.5, 1.9, .7, -3.4), (.3, 1.0, -1.7, .6, -2.2), (.42, 2.2, 3.6, .55, 1.8), (.5, 1.3, -3.4, .5, 2.4))):
        b = beam(34, wide); a = T.SWEEP - .15 + late
        plays(b, frames, lambda t, a=a, off=off, y=y: ((mix(-26, 26, part(t, a, a + 2.0) ** 1.15), y, mix(-9, 21, part(t, a, a + 2.0) ** 1.15) + off - 1.5), (0, -tilt, 0), 1.0)); curve(b, "color", 3, frames, [power * math.sin(math.pi * part(f / 60, a, a + 2.0)) ** .6 for f in frames])
    sweep = lamp("AREA", "sweep", 1, "FFC93C", 3, None, (0, -5, 6), None, 7); plays(sweep, frames, lambda t: ((mix(-13, 13, part(t, T.SWEEP, T.SWEEP + 1.9)), -5.5, 7), look((0, -5.5, 7), (0, 1, 2)), 1.0)); value(sweep.data, "energy", frames, lambda t: 1700 * math.sin(math.pi * part(t, T.SWEEP, T.SWEEP + 1.9)) ** 1.2)

    # The name. This very logo flies to the corner and is the app's icon from then on
    word = words("Anibeam", BIG, clay(CREAM, .5, .16), None, (0, 0, 0), thick=.34, soft=.035, align="LEFT", space=.97); bpy.context.view_layer.update(); long = word.dimensions.x; big = TILE; gap = .5; start = -(big + gap + long) / 2
    front = Vector((0, -1.2, 5.0)); seat = front + Vector((start + big / 2, 0, 0)); mark = logo(big)
    def marked(t):
        p = part(t, T.NAME - .34, T.NAME); pos = seat + Vector((0, 0, .06 * math.sin(t * 1.6))); turn = Euler((0, 0, -math.pi * 1.5 * (1 - out(p, 2.6)) + .10 * math.sin(t * 1.3) + .3 * ring(t - T.NAME, 1.7, 5))).to_quaternion(); size = back(p, 1.6) if p < 1 else 1 + .05 * ring(t - T.NAME, 3, 8)
        if t < T.NAME - .34: size = 0
        p = soft(part(t, T.DOCK, T.DOCK + .95))
        if p > 0: pos = pos.lerp(CORNER, p) + Vector((0, -1.5 * math.sin(math.pi * p), .8 * math.sin(math.pi * p))); turn = turn.slerp(Quaternion(), p); size = mix(size, 1.02 / big, p)
        return pos, turn, max(size, 1e-4)
    plays(mark, frames, marked)
    word.data.materials[0] = clay(CREAM, .5, .16); letters = "Anibeam"; bpy.data.objects.remove(word); x = seat.x + big / 2 + gap
    for k, ch in enumerate(letters):
        o = words(ch, BIG, clay(CREAM, .5, .16), None, thick=.34, soft=.035, align="LEFT"); pre = words(letters[:k] + "|", BIG, clay(CREAM, .5, .16), align="LEFT", space=.97); one = words("|", BIG, clay(CREAM, .5, .16), align="LEFT"); bpy.context.view_layer.update(); dx = pre.dimensions.x - one.dimensions.x; bpy.data.objects.remove(pre); bpy.data.objects.remove(one)
        def letter(t, k=k, dx=dx):
            p = part(t, T.NAME - .04 + k * .035, T.NAME + .42 + k * .035); q = part(t, T.DOCK - .28 + k * .025, T.DOCK + .12 + k * .025); base = Euler((math.pi / 2, 0, 0)).to_quaternion()
            return Vector((x + dx, front.y, front.z - BIG / 3 - 1.5 * (1 - back(p, 1.3)) - 1.2 * q * q)), Quaternion((1, 0, 0), -1.3 * (1 - out(p)) + 1.2 * q * q) @ base, max(1e-4, out(p, 2) * (1 - q ** 3))
        plays(o, frames, letter); shows_when(o, frames, lambda t, k=k: T.NAME - .04 + k * .035 < t < T.DOCK + .14 + k * .025)

    # The library grows out from behind the logo
    root = empty("library"); inner = empty("inner", root, MID - CORNER)
    plate(*BOARD, .34, .62, clay("B9BCC8", .6), inner, soft=.07); plate(1.56, BOARD[1], .1, .62, clay("A7ABBA", .6), inner, (-BOARD[0] / 2 + .78, -.17, 0), soft=.04)
    for k, name in enumerate(("house", "layers", "calendar", "heart")):
        spot_ = Vector((-BOARD[0] / 2 + .78, -.26, BOARD[1] / 2 - 2.35 - k * 1.05)); i = icon(name, .56, .032, clay(YELLOW if k == 1 else "E9E5E2", .5, .25 if k == 1 else 0), inner); a = T.DOCK + 1.2 + .09 * k         # only once the logo sits still
        plays(i, frames, lambda t, spot_=spot_, a=a: (spot_, (0, 0, 0), max(1e-4, back(part(t, a, a + .35), 1.6))))
    def grown(t): p = part(t, T.DOCK + .45, T.DOCK + 1.35); e = out(p, 3.0); return CORNER + Vector((0, 0, 0)), Euler((0, 0, -.5 * (1 - e))).to_quaternion(), max(1e-4, e)
    plays(root, frames, grown); shows_when(root, frames, lambda t: t > T.DOCK + .45)
    done = [.42, .75, .2, 1, .58, .33, .9, .12]
    for s in range(8):
        at_ = slot(s) - MID; z = at_.z - 1.38 - .26; plate(1.84, .13, .09, .06, clay("A0A4B4", .6), inner, (at_.x, -.2, z), soft=.02); bar = empty("bar", inner, (at_.x - .92, -.24, z)); plate(1.84 * done[s], .13, .09, .06, clay(YELLOW, .4, .12), bar, (.92 * done[s], 0, 0), soft=.02)
        plays(bar, frames, lambda t, s=s, w=(at_.x - .92, -.24, z): (w, (0, 0, 0), (max(1e-4, soft(part(t, T.LANDS[s], T.LANDS[s] + .6))), 1, 1)))

    arrow = thing(plate_([POINTER], .13, .03), clay(CREAM, .45, .08)); tap = slot(0) + Vector((.1, -1.5, -.3))
    def pointing(t): p = soft(part(t, T.PICK - 1.35, T.PICK - .2)); press = math.exp(-((t - T.PICK - .03) / .07) ** 2); q = soft(part(t, T.DIVE - .1, T.DIVE + .5)); return Vector((7, -3, .5)).lerp(tap, p) + Vector((2.5 * q, 0, -5 * q + 1.0 * math.sin(math.pi * p))) + Vector((0, .3 * press, 0)), Euler((0, .12, -.25)).to_quaternion(), .95 - .1 * press
    plays(arrow, frames, pointing); shows_when(arrow, frames, lambda t: T.PICK - 1.35 < t < T.DIVE + .5)

    mouth = CENTRE + Vector((0, -.45, -1.36)); inside = mouth + Vector(worlds.EYE)
    def eye(t):
        q = soft(part(t, T.SWEEP - .4, T.NAME)); r = soft(part(t, T.DOCK, T.LANDS[2])); d = soft(part(t, T.DIVE - .15, T.EPISODE - .15) ** .92)        # still by the time the pictures change over
        a = Vector((mix(1.4, -.6, soft(t / T.SWEEP)), -21.5 + .2 * t, 6.4)); b = Vector((.8 * math.sin((t - T.NAME) * .3), -25.5 + .25 * (t - T.NAME), 5.4)); c = Vector((mix(3.4, 1.4, soft(part(t, T.DOCK, T.PICK))), -21.8 + .12 * (t - T.DOCK), 6.1))
        pos = a.lerp(b, q).lerp(c, r); to = Vector((0, 0, 2.7)).lerp(Vector((0, 0, 5.1)), q).lerp(MID, r)
        pos, to = pos.lerp(inside, d), to.lerp(inside + Vector((0, 4, 0)), soft(part(t, T.DIVE - .1, T.DIVE + 1.2))); return pos, look(pos, to)
    def sharp(t): pos = eye(t)[0]; d = part(t, T.DIVE, T.DIVE + .8); return mix((Vector((0, mix(0, 2.6, part(t, T.DOCK, T.LANDS[0])), 5)) - pos).length, max(.8, mouth.y + .4 - pos.y), d), mix(mix(.16, .09, part(t, T.SWEEP + 1, T.NAME)), .22, part(t, T.DOCK, T.DOCK + 1)) * (1 + 14 * d)
    camera(frames, eye, 50, sharp)


# ---- shot two: the episode ----------------------------------------------------------------------

def episode(frames):
    w = empty("world"); cars = worlds.train(w, 9.0)
    lamp("SUN", "evening", 2.0, "FFC79A", .12, None, (0, 0, 0), (.55, .75, -.55)); lamp("SUN", "sky", .9, "C3B4E8", .6, None, (0, 0, 0), (-.3, .5, -.8)); lamp("AREA", "front", 70, "FFE0C0", 5, None, (-1, -5, 5), (0, .4, .6))
    def going(t): k = t - T.EPISODE - .15; return SPEED * (max(0, k) + .35 * math.exp(-max(0, k) / .35) - .35)
    plays(cars, frames, lambda t: ((-going(t), .36, .45 + .004 * math.sin(t * 21)), (0, 0, 0), 1.0))
    drift = bpy.data.materials["clay 83789E 0.16 0.0"].node_tree if "clay 83789E 0.16 0.0" in bpy.data.materials else None
    if drift: curve(drift, 'nodes["drift"].inputs["Location"].default_value', 1, frames, [f / 60 * .16 for f in frames])
    def eye(t):
        k = t - T.EPISODE; p = soft(part(k, .12, 3.5)); x = -going(t) * .92 * soft(part(k, 0, 2.2)); a = Vector(worlds.EYE); b = Vector((-1.5 + x + .05 * k, -4.6, 1.05)); c = a + Vector((0, 4, 0)); d = Vector((-.45 + x - .02 * k, .5, 1.12)); pos = a.lerp(b, p); return pos, look(pos, c.lerp(d, p))
    ob = camera(frames, eye, 50)
    # How far along it is, where a player would show it
    hud = empty("hud", ob, (0, -.083, -.5)); lit_, dim = clay(YELLOW, .5, .8, 0), clay("E9DCD2", .5, .35, 0); long = .30
    plate(long, .0036, .001, .0017, dim, hud, (0, 0, 0), .0003, turn=(-math.pi / 2, 0, 0)); bar = empty("bar", hud); plate(1, .0036, .001, .0017, lit_, bar, (.5, 0, 0), .0003, turn=(-math.pi / 2, 0, 0)); knob = ball(.0045, lit_, hud)
    def seen(t): return long * (.18 + .30 * part(t, T.EPISODE, T.LISTS))
    plays(bar, frames, lambda t: ((-long / 2, 0, .0006), (0, 0, 0), (seen(t), 1, 1))); plays(knob, frames, lambda t: ((-long / 2 + seen(t), 0, .001), (0, 0, 0), .0045))
    for o in below(hud): o.visible_shadow = False
    shows_when(hud, frames, lambda t: t > T.EPISODE + .9)


# ---- shot three: every screen -------------------------------------------------------------------

def footage(level=1.0):
    """The episode, as light: what the last shot rendered, before it was turned into a picture."""
    m = bpy.data.materials.new("screen"); m.use_nodes = True; n = m.node_tree.nodes; l = m.node_tree.links; n.clear(); first = min(int(p.stem) for p in (BUILD / "footage").glob("*.exr")); last = int(round((T.LISTS + .2) * 60))
    img = bpy.data.images.load(str(BUILD / f"footage/{first:05d}.exr")); img.source = "SEQUENCE"; tex = n.new("ShaderNodeTexImage"); tex.image = img; tex.extension = "EXTEND"; u = tex.image_user; u.frame_start = first; u.frame_offset = first - 1; u.frame_duration = last - first + 1; u.use_auto_refresh = True
    off = n.new("ShaderNodeEmission"); off.inputs[0].default_value = (*rgb("7C86A3"), 1); off.inputs[1].default_value = .42; e = n.new("ShaderNodeEmission"); l.new(tex.outputs[0], e.inputs[0]); mixer = n.new("ShaderNodeMixShader"); mixer.name = "on"; mixer.inputs[0].default_value = level; o = n.new("ShaderNodeOutputMaterial"); l.new(off.outputs[0], mixer.inputs[1]); l.new(e.outputs[0], mixer.inputs[2]); l.new(mixer.outputs[0], o.inputs[0]); return m


def screen(w, parent, at_, mat):
    h = w * 9 / 16
    def build(bm):
        uv = bm.loops.layers.uv.new("uv"); f = bm.faces.new([bm.verts.new(v) for v in ((-w / 2, 0, -h / 2), (w / 2, 0, -h / 2), (w / 2, 0, h / 2), (-w / 2, 0, h / 2))])
        for loop, c in zip(f.loops, ((0, 0), (1, 0), (1, 1), (0, 1))): loop[uv].uv = c
    bm = bmesh.new(); build(bm); me = bpy.data.meshes.new("screen"); bm.to_mesh(me); bm.free(); return thing(me, mat, parent, at_)


def wire(pts, wide, mat, frames, a, b):
    """A line of light that runs from its start to its end between a and b."""
    fine = []
    for k in range(len(pts) - 1):
        p0, p1, p2, p3 = (Vector(pts[max(0, min(len(pts) - 1, k + d))]) for d in (-1, 0, 1, 2))
        for i in range(16): u = i / 16; fine.append(.5 * ((2 * p1) + (p2 - p0) * u + (2 * p0 - 5 * p1 + 4 * p2 - p3) * u * u + (3 * p1 - p0 - 3 * p2 + p3) * u ** 3))
    fine.append(Vector(pts[-1])); ob = tube(fine, wide, mat); value(ob.data, "bevel_factor_end", frames, lambda t: max(1e-4, soft(part(t, a, b)))); shows_when(ob, frames, lambda t: t > a)
    def along(p): x = clamp(p) * (len(fine) - 1); i = min(len(fine) - 2, int(x)); return fine[i].lerp(fine[i + 1], x - i)
    return ob, along


def devices(frames):
    room(); body, dark, foot = clay("C9C7CC", .42, metal=.25), clay("6E7084", .5), clay("B4B4BE", .5)
    # The computer it was playing on
    lap = empty("laptop", None, (-4.9, -3.0, 0), (0, 0, .30)); plate(5.2, 3.5, .17, .28, body, lap, (0, 0, .13), .05, turn=(-math.pi / 2, 0, 0)); plate(4.5, 1.45, .02, .1, dark, lap, (0, .42, .222), .006, turn=(-math.pi / 2, 0, 0)); plate(1.5, .85, .02, .1, clay("B4B4BE", .5), lap, (0, -1.1, .222), .006, turn=(-math.pi / 2, 0, 0))
    top = empty("top", lap, (0, 1.72, .22), (-.24, 0, 0)); plate(5.2, 3.2, .13, .2, body, top, (0, .03, 1.6), .04); plate(5.02, 3.02, .03, .13, dark, top, (0, -.04, 1.6), .008); first = screen(4.8, top, (0, -.062, 1.62), footage())
    # The rest of the house
    tv = empty("tv", None, (2.3, 3.0, 0), (0, 0, -.05)); plate(9.4, 5.5, .22, .2, dark, tv, (0, 0, 4.15), .06); on = [footage(0) for _ in range(3)]; screen(9.05, tv, (0, -.125, 4.15), on[0]); box(.7, .16, 1.4, foot, tv, (0, .1, .85), .05); plate(3.4, 1.5, .12, .3, foot, tv, (0, 0, .07), .04, turn=(-math.pi / 2, 0, 0))
    tab = empty("tablet", None, (3.5, -3.4, 0), (0, 0, -.22)); lean = empty("lean", tab, (0, 0, .06), (-.30, 0, 0)); plate(3.5, 2.2, .12, .2, body, lean, (0, 0, 1.1), .04); plate(3.36, 2.06, .02, .14, dark, lean, (0, -.055, 1.1), .006); screen(3.2, lean, (0, -.069, 1.1), on[1]); box(1.2, .9, .07, foot, tab, (0, .35, .04), .03)
    ph = empty("phone", None, (7.0, -2.6, 0), (0, 0, -.38)); lean2 = empty("lean", ph, (0, 0, .06), (-.26, 0, 0)); plate(2.5, 1.24, .13, .2, body, lean2, (0, 0, .62), .05); plate(2.38, 1.12, .02, .15, dark, lean2, (0, -.06, .62), .006); screen(1.93, lean2, (0, -.074, .62), on[2]); box(.9, .6, .07, foot, ph, (0, .25, .04), .03)
    for m, a in zip(on, T.LIT): curve(m.node_tree, 'nodes["on"].inputs[0].default_value', None, frames, [soft(part(f / 60, a, a + .28)) for f in frames])
    glow = clay(SOFT, .5, 1.0, 0)
    for pts, a in (([(-3.0, -1.6, .06), (-2.4, .0, .06), (-.6, 1.2, .06), (1.2, 1.9, .06), (2.2, 2.6, .1)], T.LIT[0]), ([(-2.5, -3.9, .06), (-.8, -4.6, .06), (1.2, -4.4, .06), (3.2, -3.6, .06)], T.LIT[1]), ([(3.8, -3.6, .06), (5.0, -4.3, .06), (6.2, -3.9, .06), (6.9, -2.9, .06)], T.LIT[2])):
        ob, along = wire(pts, .045, glow, frames, a - (.8 if a == T.LIT[0] else .55), a + .03)
        for k in range(2): bead = ball(.11, clay("FFE9B0", .5, 2.2, 0)); plays(bead, frames, lambda t, k=k, a=a, along=along: (along(((t - a) * .55 + k * .5) % 1), (0, 0, 0), .11)); shows_when(bead, frames, lambda t, a=a: t > a + .1)
    bpy.context.view_layer.update(); m = first.matrix_world; near = 4.8 / (36 / 50) * .985; start = m @ Vector((0, -near, 0)); q0 = m.to_quaternion() @ Euler((math.pi / 2, 0, 0)).to_quaternion()
    def eye(t):
        p = soft(part(t, T.DEVICES, T.DEVICES + 2.4) ** .9); k = t - T.DEVICES; pos = Vector((mix(3.2, .6, soft(k / 5)), -28.0 + .3 * k, 7.8)); q = look(pos, (.35, 0, 3.0)); return start.lerp(pos, p), q0.slerp(q, soft(part(t, T.DEVICES + .05, T.DEVICES + 2.1)))
    camera(frames, eye, 50, lambda t: (max(4, (eye(t)[0] - Vector((0, -1, 2))).length) if t > T.DEVICES + .4 else mix(near, (eye(t)[0] - Vector((0, -1, 2))).length, part(t, T.DEVICES, T.DEVICES + .4)), .3))


# ---- shot four: the lists -----------------------------------------------------------------------

def tick(size, mat, wide, parent, at_=(0, 0, 0)): return tube([(-.30 * size, 0, .0), (-.08 * size, 0, -.22 * size), (.32 * size, 0, .24 * size)], wide, mat, parent, at_)


def lists(frames):
    room(); g, lid, shells, w = block(0); 
    for o in (lid, *lid.children): o.hide_render = True
    a = T.LISTS - .2; mid = Vector((0, 0, 5.1))
    plays(g, frames, lambda t: (mid + Vector((0, 0, -4 * (1 - back(part(t, a, a + .7), 1.1)))), (0, 0, .10 * math.sin((t - a) * 1.1) - .9 * (1 - out(part(t, a, a + .9)))), 1.35 * max(1e-4, back(part(t, a, a + .6), 1.1))))
    badge = empty("badge"); thing(cone_(.62, .62, .3, 64, .07), clay("57B99B", .4, .05, coat=.5), badge, turn=(math.pi / 2, 0, 0)); tick(1.0, clay(CREAM, .5, .2), .075, badge, (0, -.2, 0))
    plays(badge, frames, lambda t: (mid + Vector((1.25, -1.0, 1.85)), (0, 0, -2.6 * (1 - out(part(t, T.SEEN, T.SEEN + .5)))), max(1e-4, back(part(t, T.SEEN, T.SEEN + .4), 2.4))))
    glow = clay(SOFT, .5, 1.0, 0)
    for k, x in enumerate((-5.1, 5.1)):
        s = -1 if k == 0 else 1; c = empty("coin"); home = Vector((x, -.4, 5.2)); size = 2.7
        if k == 0: plate(size, size, .55, .6, clay("40537A", .45, coat=.4), c, soft=.09); f = size / 200; [thing(plate_([[((px - 100) * f * 1.05, (py + 100) * f * 1.05) for px, py in pts] for pts, _ in OUT[n]], .1, .012), m, c, (0, -.31, 0)) for n, m in (("anilist_l", clay("35A9EE", .45, .08)), ("anilist_a", clay(CREAM, .5, .16)))]
        else: plate(size, size, .55, .6, clay("4767AE", .45, coat=.4), c, soft=.09); f = size / 192; [thing(plate_([[((px - 97) * f, (py + 97) * f) for px, py in pts]], .1, .012), clay(CREAM, .5, .16), c, (0, -.31, 0)) for pts, _ in OUT["mal"]]
        told = T.TOLD[k]; come = T.LISTS + .25 + .15 * k
        plays(c, frames, lambda t, home=home, told=told, come=come, k=k: (home + Vector((0, 0, .1 * math.sin(t * 1.4 + k * 2) - 5 * (1 - back(part(t, come, come + .7), 1.0)))), (0, 0, .14 * math.sin(t * 1.1 + k) + 2 * math.pi * soft(part(t, told - .02, told + .75))), max(1e-4, back(part(t, come, come + .6), 1.0) * (1 + .1 * ring(t - told, 2.4, 6)))))
        b2 = empty("b"); thing(cone_(.44, .44, .24, 64, .06), clay("57B99B", .4, .05, coat=.5), b2, turn=(math.pi / 2, 0, 0)); tick(.7, clay(CREAM, .5, .2), .055, b2, (0, -.16, 0)); plays(b2, frames, lambda t, home=home, told=told: (home + Vector((1.25, -.75, 1.25)), (0, 0, 0), max(1e-4, back(part(t, told + .3, told + .65), 2.2))))
        go = T.SEEN + .45 + .35 * k; pts = [(s * 1.3, -.1, 5.0), (s * 1.9, -.4, 4.62), (s * 2.7, -.5, 4.62), (s * 3.75, -.4, 5.1)]; ob, along = wire(pts, .06, glow, frames, go, told); bead = ball(.15, clay("FFE9B0", .5, 2.2, 0)); plays(bead, frames, lambda t, along=along, go=go, told=told: (along(soft(part(t, go, told))), (0, 0, 0), max(1e-4, .16 * (1 - part(t, told, told + .15))))); shows_when(bead, frames, lambda t, go=go: t > go)
    n = 12
    for i in range(n):
        x = (i - (n - 1) / 2) * .46; m = clay.__wrapped__(YELLOW if i < 3 else "B9BCC8", .5, .1 if i < 3 else 0); p = plate(.36, .17, .12, .08, m, None, (x, -.3, 2.35), .02); plays(p, frames, lambda t, x=x, i=i: (Vector((x, -.3, 2.3)), (0, 0, 0), max(1e-4, back(part(t, a + .35 + i * .025, a + .75 + i * .025), 1.4)) * (1 + .5 * ring(t - T.SEEN, 2.5, 6) * (i == 3))))
        if i == 3:
            for name in ("Base Color", "Emission Color"):
                for k in range(3): curve(m.node_tree, f'nodes["Principled BSDF"].inputs["{name}"].default_value', k, frames, [mix(rgb("B9BCC8")[k], rgb(YELLOW)[k], part(f / 60, T.SEEN, T.SEEN + .15)) for f in frames])
    def eye(t): k = t - T.LISTS; pos = Vector((-1.6 + .5 * k, -23.0 + .35 * k, 5.6)); return pos, look(pos, (0, 0, 4.75))
    camera(frames, eye, 50, lambda t: (22.4, .3))


# ---- shot five: the name again ------------------------------------------------------------------

def end(frames):
    room(); a = T.END - .2; mark = logo(TILE); front = Vector((0, -1.2, 6.6)); probe = words("Anibeam", BIG, clay(CREAM, .5, .16), align="LEFT", space=.97); bpy.context.view_layer.update(); long = probe.dimensions.x; bpy.data.objects.remove(probe); x0 = -(TILE + .5 + long) / 2
    plays(mark, frames, lambda t: (front + Vector((x0 + TILE / 2, 0, .05 * math.sin(t * 1.5))), (0, 0, -4.7 * (1 - out(part(t, a, a + .75), 2.6)) + .08 * math.sin(t * 1.2)), max(1e-4, back(part(t, a, a + .5), 1.5))))
    def rises(ob, at_, late, far=1.6): base = Euler((math.pi / 2, 0, 0)).to_quaternion(); plays(ob, frames, lambda t: (Vector(at_) + Vector((0, 0, -far * (1 - out(part(t, late, late + .7))))), Quaternion((1, 0, 0), -1.1 * (1 - out(part(t, late, late + .7)))) @ base, max(1e-4, out(part(t, late, late + .5), 2)))); shows_when(ob, frames, lambda t: t > late)
    rises(words("Anibeam", BIG, clay(CREAM, .5, .16), thick=.34, soft=.035, align="LEFT", space=.97), (x0 + TILE + .5, front.y, front.z - BIG / 3), a + .22)
    rises(words(LINE, .86, clay(CREAM, .5, .1), thick=.08, soft=.012, font="medium", space=1.0), (0, front.y, 4.0), T.END + 1.0, .8)
    pill = empty("pill"); plate(4.6, 1.15, .3, .36, clay(YELLOW, .4, .02, .1, coat=.6), pill, soft=.06); words("anibeam.app", .62, clay(INK, .5), pill, (0, -.17, -.2), thick=.04, soft=.006); plays(pill, frames, lambda t: ((0, -1.2, 2.35), (0, 0, 0), max(1e-4, back(part(t, T.END + 1.55, T.END + 2.0), 1.5))))
    for s, (x, y, z, yaw) in enumerate([(-9.0, 3.0, 9.2, .3), (8.4, 1.6, 2.7, -.35), (-3.2, 7.0, 11.2, .1), (9.3, 3.5, 9.0, -.3), (-8.4, 1.6, 2.6, .38), (3.4, 7.0, 11.1, -.1), (-11.6, 6.5, 6.1, .3), (11.8, 6.5, 6.0, -.3)]):
        g, lid, shells, w = block(s)
        for o in (lid, *lid.children): o.hide_render = True
        plays(g, frames, lambda t, s=s, x=x, y=y, z=z, yaw=yaw: (Vector((x * mix(1.7, 1, out(part(t, a, a + 1.5))), y, z + .16 * math.sin(t * .9 + s * 1.7))), (.05 * math.sin(t * .7 + s), .05 * math.sin(t * .8 + s * 2), yaw + .1 * math.sin(t * .6 + s)), 1.0))
    tilt = math.radians(30)
    for late, wide, off, power, y in ((0, 3.0, 0, .8, 3.2), (.2, 1.4, 2.6, .55, 3.6), (.35, 1.8, -3, .5, 4.0)):
        b = beam(40, wide); plays(b, frames, lambda t, late=late, off=off, y=y: ((mix(-24, 24, part(t, a + late, a + late + 2.0)), y, mix(-9, 21, part(t, a + late, a + late + 2.0)) + off), (0, -tilt, 0), 1.0)); curve(b, "color", 3, frames, [power * math.sin(math.pi * part(f / 60, a + late, a + late + 2.0)) ** .6 for f in frames])
    def eye(t): k = t - T.END; pos = Vector((1.2 - .22 * k, -28.5 + .28 * k, 6.0)); return pos, look(pos, (0, 0, 5.3))
    camera(frames, eye, 50, lambda t: ((eye(t)[0] - Vector((0, -1.2, 5))).length, .1))


LINE = "Free anime library and player"


# ---- rendering ----------------------------------------------------------------------------------

def main():
    global S
    p = argparse.ArgumentParser(); p.add_argument("shot", choices=T.SHOTS); p.add_argument("--size", type=int, default=1440); p.add_argument("--samples", type=int, default=96); p.add_argument("--still"); p.add_argument("--step", type=int, default=1); p.add_argument("--part", default="0/1"); p.add_argument("--out", default="frames")
    o = p.parse_args(sys.argv[sys.argv.index("--") + 1:]); bpy.ops.wm.read_factory_settings(use_empty=True); S = bpy.context.scene; S.render.fps = 60
    a, b = T.SHOTS[o.shot]; b = T.LISTS + .2 if o.shot == "episode" else b; frames = list(range(int(round(a * 60)), int(round(b * 60)) + (o.shot != "end")))
    S.frame_start, S.frame_end = 0, int(T.LENGTH * 60) + 2; w = bpy.data.worlds.new("air"); S.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (*rgb("A9B0C6" if o.shot != "episode" else "C9A6B4"), 1); w.node_tree.nodes["Background"].inputs[1].default_value = .75 if o.shot != "episode" else .55
    globals()[o.shot](frames)
    S.render.engine = "CYCLES"; prefs = bpy.context.preferences.addons["cycles"].preferences; prefs.compute_device_type = "OPTIX"; prefs.get_devices()
    for d in prefs.devices: d.use = d.type == "OPTIX"
    c = S.cycles; c.device = "GPU"; c.samples = o.samples; c.use_adaptive_sampling = True; c.adaptive_threshold = .02; c.use_denoising = True; c.denoiser = "OPTIX"; c.denoising_input_passes = "RGB_ALBEDO_NORMAL"; c.max_bounces = 6; c.diffuse_bounces = 3; c.glossy_bounces = 3; c.transparent_max_bounces = 16; c.sample_clamp_indirect = 4; c.caustics_reflective = c.caustics_refractive = False; c.use_animated_seed = True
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
