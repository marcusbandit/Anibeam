"""Eight invented shows, each a small world built inside a box. Nothing here is modelled by hand or taken from anywhere.

A world is built round its own origin: x across, z up from the floor, y away from the viewer. The mouth of its
box is 1.72 wide and 2.72 high at y = 0, and it is .86 deep. The train's world can be built WIDE, to fly into."""
from kit import *

W, H, D = 1.72, 2.72, .86


def sky(stops, p, wide=1.0, glow=.5, y=D - .02, tall=H): return thing(box_(W * wide, .02, tall, 0), slope(stops, -tall / 2, tall / 2, glow), p, (0, y, tall / 2))


def puff(p, at, size, mat, seed=0, n=6):
    """A cloud: a few balls that lean on each other, flat underneath."""
    r = random.Random(seed)
    for i in range(n):
        a = (i / (n - 1) - .5) * 2; s = size * (1 - .55 * a * a) * r.uniform(.8, 1.05); b = ball(1, mat, p, (at[0] + a * size * 1.9, at[1] + r.uniform(-.2, .2) * size, at[2] + s * .55)); b.scale = (s, s * .7, s * .8)


def hill(p, at, w, h, mat, d=.5):
    b = ball(1, mat, p, at); b.scale = (w, d, h); return b


def pine(p, at, h, mat, trunk):
    cone(.03 * h, .03 * h, .3 * h, trunk, p, (at[0], at[1], at[2] + .1 * h), seg=16)
    for i in range(3): cone((.30 - .065 * i) * h, .02 * h, .42 * h, mat, p, (at[0], at[1], at[2] + (.36 + .23 * i) * h), seg=28, soft=.015 * h)


EYE = (0, -1.4, .84)       # where the film goes from the poster's train to the episode's


def train(p, wide=1.0):
    """A little train on a causeway through shallow water, evening. The wide one looks the same as the small one from EYE."""
    big = wide > 1; far = 4.6 if big else D
    def behind(x, y, z):
        """Where something goes in the wide world to be in the same spot of the picture, and how much bigger it must be."""
        k = (y * far / D - EYE[1]) / (y - EYE[1]); return (x * k, y * far / D, EYE[2] + (z - EYE[2]) * k), k
    (_, y, z0), k = behind(0, D - .02, 0); (_, _, z1), _ = behind(0, D - .02, H); tall = z1 - z0
    stops = ((0, "E9A08A"), (.3, "EDB48F"), (.62, "B98FA6"), (1, "6E6E9E")); thing(box_(W * (wide * 3 if big else 1), .02, tall * (1.6 if big else 1), 0), slope(stops, -tall / 2 - (.3 * tall if big else 0), tall / 2 - (.3 * tall if big else 0), .5), p, (0, y, (z0 + z1) / 2 + (.3 * tall if big else 0)))
    at, k = behind(.3, D - .06, 1.62); sun = ball(1, clay("F9DDA8", 1, .75, 0), p, at); sun.scale = (.37 * k, .02, .37 * k)
    thing(box_(W * (wide * 3 if big else 1), far + 6 if big else D + .4, .3, 0), water("83789E", .16, 2.6, .035) if big else clay("8C7FA0", .16, 0, 0), p, (0, far / 2 - 3 if big else D / 2, .16))
    cl = clay("F2CDBB", .9, .16)
    for x, y, z, s, seed in ((-.52, .66, 1.06, .17, 1), (.62, .7, 1.95, .12, 2), *(((-2.1, .7, 1.5, .16, 3), (-3.4, .72, 1.1, .2, 4), (2.0, .7, 1.12, .19, 5), (3.3, .72, 1.8, .15, 6), (-1.3, .74, 2.2, .1, 7), (4.6, .7, 1.2, .2, 8), (-4.8, .7, 1.9, .16, 9), (6, .7, 1.6, .2, 10), (-5.6, .72, 1.2, .2, 11), (-6.6, .7, 1.7, .14, 12)) if big else ())):
        at, k = behind(x, y, z); puff(p, at, s * k, cl, seed)
    if big:
        for x, w, h in ((-3.6, 1.3, .5), (-5.4, 1.6, .8), (3.4, 1.2, .42), (5.2, 1.8, .72), (8, 2, .8), (-8, 2, .7), (-10.5, 1.5, .5), (-13, 2.2, .85), (-16, 1.8, .6), (-19, 2, .75)): hill(p, (x, 4.3, .25), w, h, clay("A583A0", .9, .12), .3)
    bed = clay("A98B8F", .8); y = .36; span = 52 if big else W
    box(span + 1, .34, .13, bed, p, (0, y, .36), .03)
    for k in range(int(span / W * 6)): cone(.045, .055, .3, bed, p, (-span / 2 + (k + .5) * W / 6, y, .2), seg=16)
    rail = clay("5F5871", .35, metal=.5); pole = clay("6A5C78", .7); n = int(span / 1.24 / 2)
    for dy in (-.075, .075): box(span + 1, .018, .025, rail, p, (0, y + dy, .438), .006)
    for k in range(-n, n + 2): x = -.62 + k * 1.24; cone(.017, .013, 1.15, pole, p, (x, y + .23, .95), seg=12); box(.24, .02, .022, pole, p, (x, y + .23, 1.42), .006)
    if big:
        for dx in (-.1, .1): tube([(-.62 + 1.24 * (k + i / 10) + dx, y + .23, 1.43 - .28 * (i / 10) * (1 - i / 10)) for k in range(-n, n) for i in range(10)], .005, pole, p)
    cars = empty("train", p, (0, y, .45)); body, band, glass, dark = clay("E8D9C0", .4, coat=.5), clay("D8694F", .4, coat=.5), clay("FFE0A0", .5, 1.7, 0), clay("5F5871", .5)
    for i in range(-2, 2) if big else range(2):
        car = empty("car", cars, ((i - .5) * .87 + .12, 0, 0))
        box(.83, .25, .36, body, car, (0, 0, .25), .055); box(.836, .256, .1, band, car, (0, 0, .15), .03); box(.79, .2, .05, dark, car, (0, 0, .045), .015); box(.7, .16, .05, clay("C9BBA9", .5), car, (0, 0, .44), .02)
        for w in range(5): box(.105, .262, .125, glass, car, (-.3 + w * .15, 0, .31), .02)
        for w in (-.26, .26): thing(cone_(.05, .05, .2, 20, .01), dark, car, (w, 0, .02), (math.pi / 2, 0, 0))
    gate(p, (-.58, .1, .28), .5)
    if big:
        for x, y_, s in ((3.6, 1.9, 1.5), (-4.6, 2.2, 1.3), (-6.7, 1.6, 1.0), (-8.6, 2.6, 1.6), (-11.2, 1.7, 1.2), (-13.6, 2.3, 1.5), (-16.4, 1.8, 1.1)): gate(p, (x, y_, .28), s)
    if big:
        for o in below(p):
            if (o.matrix_basis.translation.y if o.parent == p else 0) > 3.2: o.visible_shadow = False
    return cars


def gate(p, at, s, h="CF5B45"):
    g = empty("gate", p, at, scale=s); red = clay(h, .5)
    for x in (-.36, .36): cone(.05, .042, .95, red, g, (x, 0, .47), seg=24)
    box(.98, .07, .07, red, g, (0, 0, .74), .015); box(.06, .05, .16, red, g, (0, 0, .85), .01)
    tube([(x * .64, 0, .95 + .07 * abs(x) ** 2.4) for x in np.linspace(-1, 1, 21)], .055, red, g); tube([(x * .68, 0, 1.02 + .08 * abs(x) ** 2.4) for x in np.linspace(-1, 1, 21)], .04, clay("4F4660", .6), g)


def planet(p):
    sky(((0, "3F6A78"), (.55, "3B5575"), (1, "3A4168")), p)
    r = random.Random(4)
    for _ in range(26): ball(r.choice((.008, .012, .018)), clay("F3E6C4", 1, 2.2, 0), p, (r.uniform(-.8, .8), r.uniform(.6, .82), r.uniform(.3, 2.66)))
    g = empty("planet", p, (.14, .5, 1.72), (.32, .42, 0)); ball(.47, slope(((0, "C96F4E"), (.38, "E39A5E"), (.5, "F0C689"), (.62, "DE8C58"), (1, "B85E50")), -1, 1, .12, rough=.7), g)
    for a, b, h in ((.6, .72, "EBD3A4"), (.755, .81, "C99B7E")): lathe([(a, -.008), (b, -.008), (b, .008), (a, .008), (a, -.008)], clay(h, .6, .1), g, seg=72)
    ball(.1, clay("9FC2BE", .7), p, (-.58, .42, 2.2))
    for x, z, w in ((-.55, 0, .7), (.4, -.1, .9)): hill(p, (x, .45, z), w, .42, clay("587F86", .85))
    k = empty("rocket", p, (-.34, .3, .78), (0, .34, 0), 1.0); w, r_ = clay("EFE4D2", .35, coat=.6), clay("D8694F", .4, coat=.5)
    lathe([(0, .46), (.03, .43), (.07, .34), (.098, .2), (.1, .05), (.085, -.1), (.06, -.17), (0, -.17)], w, k); lathe([(0, .465), (.032, .435), (.073, .338), (0, .338)], r_, k)
    thing(cone_(.042, .042, .03, 28, .006), clay("7FC4C8", .2, .3), k, (0, -.09, .14), (math.pi / 2, 0, 0))
    for a in (0, 120, 240): box(.025, .12, .16, r_, empty("fin", k, turn=(0, 0, math.radians(a))), (0, .11, -.1), .01, (.35, 0, 0))
    lathe([(0, -.16), (.045, -.2), (.05, -.27), (.025, -.38), (0, -.47)], clay("FFC65C", 1, 3, 0), k)
    for i in range(5): ball(.055 + .022 * i, clay("E7DDD2", .95, .08), p, (-.53 - .02 * i + .05 * (i % 2), .3 + .03 * (i % 2), .3 - .075 * i + .02))


def peaks(p):
    sky(((0, "D9C6B5"), (.45, "9FB2B8"), (1, "5E839B")), p)
    def peak(x, y, w, h, rock, snow):
        bm_ = functools.partial(cone_, w, .0, h, 6); a = thing(bm_(), rock, p, (x, y, h / 2)); a.data.shade_flat(); a.scale.y = .42; b = thing(cone_(w * .42, .0, h * .42, 6), snow, p, (x, y - .012, h * .797)); b.data.shade_flat(); b.scale.y = .44
    peak(.36, .72, .78, 1.95, clay("6F8794", .9), clay("F1EDE4", .8, .1)); peak(-.5, .62, .66, 1.5, clay("7E93A0", .9), clay("F1EDE4", .8, .1)); peak(.02, .74, .5, 1.25, clay("8DA0A9", .9), clay("F1EDE4", .8, .1))
    snow = clay("E9E6DF", .85)
    hill(p, (-.4, .42, .0), 1.0, .56, snow); hill(p, (.6, .3, -.08), .8, .5, snow); hill(p, (-.1, .1, -.12), 1.1, .34, snow)
    g, t = clay("4E7A70", .85), clay("7B5C4C", .8)
    for x, y, z, h in ((-.68, .3, .42, .62), (-.44, .38, .5, .48), (.72, .4, .36, .6), (.5, .5, .36, .42), (-.74, .1, .16, .38), (.72, .1, .14, .46)): pine(p, (x, y, z), h, g, t)
    c = empty("hut", p, (.12, .22, .33), (0, 0, -.3)); wood = clay("A8694B", .75); box(.42, .34, .26, wood, c, (0, 0, .13), .015)
    for s in (-1, 1): box(.34, .44, .045, snow, c, (s * .125, 0, .335), .018, (0, s * .72, 0))
    box(.1, .02, .1, clay("FFD98A", .5, 3, 0), c, (-.1, -.172, .14), .005); box(.09, .02, .17, clay("6E4436", .8), c, (.09, -.172, .09), .005); box(.06, .06, .18, clay("8C7F7A", .9), c, (.12, .05, .42), .008)
    r = random.Random(2)
    for _ in range(40): ball(r.uniform(.008, .016), clay("F7F4EE", .8, .4), p, (r.uniform(-.8, .8), r.uniform(.05, .6), r.uniform(.5, 2.6)))


def whale(p):
    """A whale on its way out of the sea."""
    sky(((0, "F3D9AE"), (.42, "A9D2C4"), (1, "4E93AD")), p)
    puff(p, (-.5, .74, 2.05), .15, clay("F7EBD8", .9, .16), 3); puff(p, (.52, .76, 1.5), .11, clay("F7EBD8", .9, .16), 5)
    for i in range(4):
        y = .74 - .2 * i; pts = [(x, .52 - .09 * i + .04 * math.sin(x * 9 + i * 1.9)) for x in np.linspace(-.86, .86, 48)]
        thing(plate_([pts + [(.86, -.1), (-.86, -.1)]], .15, .008), clay(("5FA3B5", "4E94AB", "4186A0", "357793")[i], .35), p, (0, y, 0))
    w = empty("whale", p, (.05, .44, 1.22), (0, .95, 0)); skin, pale, dark = clay("4B6E9C", .38, coat=.45), clay("EADFCF", .5), clay("2F3550", .3, coat=.8)
    def back_(u): return Vector((-.72 + 1.5 * u, 0, .02 + .34 * max(0, u - .5) ** 1.5))          # nose to tail
    def round_(u): return .335 * (1 - (1 - min(1, u / .34)) ** 2.4) ** .5 if u < .34 else .30 * (1 - ((u - .34) / .66) ** 1.35) + .035
    def body(low, high, more):
        def build(bm):
            rows = [[bm.verts.new(back_(u) + Vector((0, (round_(u) + more) * 1.02 * math.sin(a), -(round_(u) + more) * math.cos(a)))) for a in np.linspace(low, high, 40)] for u in np.linspace(.004, .93, 60)]
            for a, b in zip(rows, rows[1:]):
                for i in range(39): bm.faces.new((a[i], b[i], b[i + 1], a[i + 1]))
            bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
        return mesh_of(build)
    thing(body(-math.pi, math.pi, 0), skin, w); belly = thing(body(-1.12, 1.12, .006), pale, w)
    belly.data.materials.append(pale)
    for a in (-.8, -.5, -.2, .1, .4, .7, 1.0): tube([back_(u) + Vector((0, -(round_(u) + .008) * 1.02 * math.sin(a), -(round_(u) + .008) * math.cos(a))) for u in np.linspace(.07, .50, 24)], .006, clay("C9B9A8", .6), w)
    ball(.036, dark, w, (-.44, -.292, .035)); ball(.012, clay("FFFFFF", .4, .8), w, (-.452, -.324, .05))
    tail = empty("tail", w, back_(.93), (0, -.35, 0))
    for s in (-1, 1): f = ball(1, skin, tail, (.10, s * .14, .02), (.25 * s, 0, s * .75)); f.scale = (.10, .24, .028)
    for s in (-1, 1): f = ball(1, skin, w, (-.12, s * .30, -.13), (s * .75, .1, s * -.45)); f.scale = (.11, .27, .03)
    foam = clay("F4F1EA", .8, .12); r = random.Random(6)
    for i in range(30): a = r.uniform(-1, 1); ball(r.uniform(.03, .085), foam, p, (.34 + a * .40, r.uniform(.2, .56), .40 + .13 * (1 - a * a) + r.uniform(-.05, .05)))
    drops = empty("drops", p, (.34, .36, .5))
    for i in range(46): a = r.uniform(-1.4, 1.4); q = r.uniform(.2, .66); ball(r.uniform(.006, .022), foam, drops, (math.sin(a) * q * .8, r.uniform(-.15, .15), math.cos(a) * q))


def city(p):
    sky(((0, "C9877F"), (.4, "8C6B90"), (1, "4C5585")), p)
    moon = ball(1, clay("F2DCAC", 1, .6, 0), p, (-.34, .8, 2.14)); moon.scale = (.23, .02, .23)
    r = random.Random(11); lit = clay("FFD27E", .6, 2.2, 0); off = clay("5B5F86", .5)
    for y, h, rows in ((.7, "6F6A94", ((-.68, .36, 1.5), (-.3, .34, 1.9), (.1, .4, 1.35), (.5, .34, 1.75), (.8, .3, 1.2))), (.42, "8A6F8E", ((-.62, .44, 1.0), (-.12, .4, 1.22), (.34, .38, .85), (.74, .4, 1.3))), (.16, "B07F86", ((-.7, .4, .5), (-.24, .44, .72), (.26, .46, .42), (.72, .4, .62)))):
        for x, w, z in rows:
            box(w, .24, z, clay(h, .8), p, (x, y, z / 2), .02)
            for i in range(int(w / .11)):
                for k in range(int(z / .15)):
                    if r.random() < .62: box(.045, .02, .065, lit if r.random() < .5 else off, p, (x - w / 2 + .075 + i * .105, y - .122, .1 + k * .15), .004)
    k = empty("tank", p, (-.2, .16, .72)); wood = clay("C96F4E", .8)
    for a in range(4): cone(.01, .01, .16, clay("5A4C62", .7), k, (.07 * math.cos(a * 1.571 + .785), .07 * math.sin(a * 1.571 + .785), .08), seg=8)
    lathe([(0, .16), (.12, .16), (.12, .34), (0, .43)], wood, k); cone(.007, .005, .4, clay("5A4C62", .7), p, (.74, .42, 1.5), seg=8); ball(.02, clay("FF7A5C", 1, 5, 0), p, (.74, .42, 1.71))


def blossom(p):
    sky(((0, "E9D3B4"), (.5, "B9C3B0"), (1, "7FA5A6")), p)
    hill(p, (.4, .66, .1), .9, .6, clay("8FB09B", .9)); hill(p, (-.5, .6, .0), .8, .5, clay("7FA38F", .9)); hill(p, (0, .32, -.18), 1.15, .72, clay("93A86B", .9))
    bark = clay("7B5550", .85); tube([(.1, .3, .4), (.07, .3, .7), (-.02, .32, .95), (.0, .32, 1.25)], .085, bark, p, taper=[1.3, .9, .75, .5]); tube([(.0, .31, .9), (.2, .28, 1.15), (.38, .3, 1.35)], .05, bark, p, taper=[1, .8, .5]); tube([(.01, .31, 1.0), (-.2, .28, 1.2), (-.34, .3, 1.32)], .045, bark, p, taper=[1, .8, .5])
    r = random.Random(5); pinks = [clay(h, .85, .1) for h in ("E7A0A6", "EFB6B4", "DB8B98")]
    for i in range(46):
        a = r.uniform(0, 2 * math.pi); q = r.random() ** .5; ball(r.uniform(.13, .22), pinks[i % 3], p, (.02 + q * .58 * math.cos(a), .36 + r.uniform(-.17, .2), 1.62 + q * .42 * math.sin(a)))
    for i in range(34): b = ball(1, pinks[i % 3], p, (r.uniform(-.8, .8), r.uniform(.02, .3), r.uniform(.35, 1.4)), (r.random() * 3, r.random() * 3, 0)); b.scale = (.022, .014, .005)
    gate(p, (-.5, .2, .36), .42)
    for i in range(4): box(.2, .1, .035, clay("CFC3B0", .9), p, (-.5 + .06 * i, .1 - .05 * i, .39 - .075 * i), .01)


def robot(p):
    sky(((0, "D9B98C"), (.5, "A9B39B"), (1, "6A9094")), p)
    hill(p, (-.6, .72, .1), .8, .75, clay("8FA58A", .9)); hill(p, (.6, .7, .0), .8, .62, clay("7E9782", .9))
    b = empty("robot", p, (.02, .44, .62), (0, 0, .28)); w, o, d, j = clay("E6DAC4", .4, coat=.4), clay("DB7F4B", .4, coat=.4), clay("4F5A6A", .45), clay("6C7683", .4, metal=.4)
    box(.72, .4, .56, w, b, (0, 0, .3), .1); box(.5, .1, .3, o, b, (0, -.19, .34), .04); box(.4, .3, .22, d, b, (0, 0, -.04), .05); thing(cone_(.085, .085, .06, 32, .012), clay("FFD27E", .4, 2.4, 0), b, (0, -.24, .36), (math.pi / 2, 0, 0))
    cone(.09, .09, .12, d, b, (0, 0, .62)); box(.46, .38, .36, w, b, (0, -.01, .84), .1); box(.36, .06, .12, d, b, (0, -.19, .86), .03)
    for x in (-.085, .085): thing(cone_(.03, .03, .03, 24, .005), clay("9BE0DC", .4, 4, 0), b, (x, -.225, .86), (math.pi / 2, 0, 0))
    for s in (-1, 1):
        tube([(s * .16, 0, 1.0), (s * .27, 0, 1.24)], .022, o, b, taper=[1.4, .7]); ball(.17, o, b, (s * .45, 0, .46)); box(.19, .22, .34, w, b, (s * .5, 0, .16), .06); ball(.075, j, b, (s * .5, 0, -.06)); box(.2, .24, .3, w, b, (s * .5, -.04, -.24), .07); box(.22, .28, .4, w, b, (s * .19, 0, -.34), .07)
    hill(p, (-.2, .2, -.05), 1.0, .42, clay("93A86B", .9)); hill(p, (.66, .16, -.08), .7, .4, clay("9DB276", .9))
    g, t = clay("5F8A6D", .85), clay("7B5C4C", .8)
    for x, y, h in ((-.7, .22, .38), (-.52, .12, .28), (.72, .14, .36), (.5, .08, .22)): pine(p, (x, y, .24), h, g, t)
    puff(p, (-.45, .74, 2.2), .13, clay("F0E2CC", .9, .15), 6); puff(p, (.5, .78, 1.95), .1, clay("F0E2CC", .9, .15), 7)


def sword(p):
    sky(((0, "E6B27C"), (.45, "D08A72"), (1, "7E5F82")), p)
    sun = ball(1, clay("F8D594", 1, .7, 0), p, (0, .82, 1.45)); sun.scale = (.58, .02, .58)
    hill(p, (-.55, .7, .0), .7, .62, clay("A06674", .9)); hill(p, (.6, .72, .0), .75, .76, clay("93607A", .9)); hill(p, (0, .4, -.12), 1.0, .74, clay("7F5A6E", .9))
    s = empty("sword", p, (.0, .36, .5), (.05, .17, 0)); steel = clay("DAD9DC", .22, metal=.75); gold = clay("D9A648", .3, metal=.7)
    thing(plate_([[(-.055, 0), (.055, 0), (.06, 1.0), (-.06, 1.0)]], .035, .014), steel, s); box(.4, .07, .06, gold, s, (0, 0, 1.02), .022); cone(.03, .034, .28, clay("7A3F45", .8), s, (0, 0, 1.19), seg=20); ball(.052, gold, s, (0, 0, 1.36))
    for k in range(5): lathe([(.036, 1.07 + k * .05), (.04, 1.085 + k * .05), (.036, 1.1 + k * .05)], gold, s, seg=24)
    x = np.linspace(0, 1, 26); c = clay("CF5B45", .7, .06)
    for q in (0, 1): thing(ribbon([(.05 + .62 * a, .02 + .05 * math.sin(a * 5 + q), 1.02 - .1 * q + .13 * math.sin(a * 6.5 + q * .8) * a - .12 * a) for a in x], .075 - .015 * q), c, s)
    r = random.Random(3)
    for _ in range(90): gx = r.uniform(-.8, .8); gy = r.uniform(.06, .5); cone(.012, .0, r.uniform(.09, .2), clay(r.choice(("B77A72", "9A6A78", "C98C70")), .9), p, (gx, gy, -.12 + .74 * math.sqrt(max(0, 1 - gx * gx - ((gy - .4) / .5) ** 2)) + .06), (r.uniform(-.2, .2), r.uniform(-.1, .4), 0), 6)


def ribbon(pts, wide):
    def build(bm):
        a = [bm.verts.new((x, y, z + wide / 2)) for x, y, z in pts]; b = [bm.verts.new((x, y, z - wide / 2)) for x, y, z in pts]
        for i in range(len(pts) - 1): bm.faces.new((a[i], a[i + 1], b[i + 1], b[i]))
    return mesh_of(build)


SHOWS = [train, robot, whale, planet, peaks, blossom, city, sword]
