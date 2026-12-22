"""Eight shows that do not exist, drawn. A poster is 200 by 300; the first one also has an episode."""
from hand import *


def moon(c, t):
    flat(c, box(0, 0, 200, 300), NIGHT)
    for x, y, r in ((30, 40, 3), (168, 62, 2.5), (60, 96, 2), (150, 22, 2), (22, 140, 2.5), (100, 30, 1.8)): dot(c, x, y, r, CREAM)
    pen(c, oval(104, 262, 128, 118), CREAM, 5); line(c, oval(56, 236, 17, 11), 3.5, GOLD); line(c, oval(150, 262, 13, 9), 3.5, GOLD)
    with at(c, 102, 152, .5): cat(c, t)
    pen(c, box(134, 134, 24, 19, 5), CORAL, 4, off=(2, 2)); line(c, curve([(142, 126), (139, 118), (144, 111)]), 3, CREAM)


def cat(c, t=0.0, look=0.0, arm=0.0):
    """Sitting, seen from the front, 160 wide; its feet are at y 0."""
    line(c, curve([(56, -14), (96, -20), (98, -62), (78, -70)]), 17)
    line(c, curve([(56, -14), (96, -20), (98, -62), (78, -70)]), 7, ORANGE)
    pen(c, curve([(-48, 0), (-54, -48), (-34, -96), (0, -106), (34, -96), (54, -48), (48, 0), (0, 5)], True), ORANGE, 7)
    pen(c, curve([(-20, 0), (-24, -34), (0, -54), (24, -34), (20, 0), (0, 3)], True), WHITE, 0, None, off=(0, 0))
    pen(c, curve([(-58, -128), (-60, -164), (-66, -212), (-32, -188), (0, -192), (32, -188), (66, -212), (60, -164), (58, -128), (0, -96)], True), ORANGE, 7)
    blink = .12 if (t + .4) % 3.1 < .12 else 1
    for s in (-1, 1):
        pen(c, oval(s * 24 + look * 7, -146, 5.5, 8 * blink), INK, 0, None, off=(0, 0))
        for k in (0, 1): line(c, [(s * 40, -128 + k * 9), (s * 68, -132 + k * 16)], 3.5)
    line(c, curve([(-9 + look * 5, -126), (-4 + look * 5, -121), (look * 5, -126), (4 + look * 5, -121), (9 + look * 5, -126)]), 4.5)
    pen(c, quad([(-5 + look * 5, -133), (5 + look * 5, -133), (look * 5, -128)]), PINK, 3, off=(0, 0))


def robot(c, t):
    flat(c, box(0, 0, 200, 300), 0xFFCFE3B4); flat(c, curve([(-20, 236), (60, 220), (140, 232), (220, 218), (220, 320), (-20, 320)], True), LEAF)
    pen(c, oval(160, 48, 21), YELLOW, 4.5)
    line(c, [(86, 104), (86, 82)], 5); dot(c, 86, 78, 6, CORAL)
    pen(c, box(50, 104, 72, 56, 14), SKY, 5.5); pen(c, box(58, 166, 58, 58, 10), WHITE, 5.5)
    for x in (72, 100): dot(c, x, 131, 5)
    line(c, curve([(78, 146), (86, 150), (95, 146)]), 4)
    for x in (72, 102): pen(c, oval(x, 234, 12), PLUM, 5)
    line(c, curve([(116, 184), (134, 186), (142, 178)]), 5.5)
    pen(c, quad([(134, 164), (164, 164), (160, 194), (138, 194)], 4), CORAL, 5); line(c, [(162, 172), (180, 160)], 5)
    for k in range(3): line(c, [(180 + k * 4, 172 + k * 9), (179 + k * 4, 180 + k * 9)], 3.5, TEAL)
    line(c, curve([(176, 246), (175, 226), (178, 212)]), 5); pen(c, curve([(178, 216), (164, 206), (172, 196)], True), LEAF, 4)


def whale(c, t):
    flat(c, box(0, 0, 200, 300), SKY)
    for x, y, s in ((40, 60, .8), (150, 238, 1), (28, 262, .7)): cloud(c, x, y, s)
    pen(c, curve([(18, 158), (30, 118), (82, 100), (138, 118), (164, 146), (186, 118), (180, 164), (150, 188), (90, 202), (36, 192)], True), 0xFF3F7FA6, 6)
    flat(c, curve([(20, 166), (60, 178), (120, 184), (84, 198), (36, 188)], True), WHITE)
    dot(c, 48, 152, 5); line(c, curve([(24, 168), (44, 175), (62, 170)]), 4)
    line(c, curve([(74, 98), (74, 80), (60, 72)]), 4.5, WHITE); line(c, curve([(74, 98), (75, 78), (90, 72)]), 4.5, WHITE)


def cloud(c, x, y, s=1.0, fill=WHITE, ink=INK):
    with at(c, x, y, s): pen(c, curve([(-44, 12), (-48, -8), (-24, -12), (-10, -30), (16, -24), (24, -10), (46, -8), (44, 12), (0, 15)], True), fill, 5, ink)


def lighthouse(c, t):
    flat(c, box(0, 0, 200, 300), 0xFFF6A184); flat(c, quad([(100, 92), (220, 40), (220, 140)]), CREAM, .9)
    flat(c, curve([(-20, 236), (50, 226), (110, 240), (220, 228), (220, 320), (-20, 320)], True), TEAL)
    pen(c, curve([(24, 262), (50, 226), (96, 218), (140, 232), (164, 264)], True), PLUM, 5.5)
    pen(c, quad([(76, 114), (120, 114), (130, 228), (66, 228)], 3), WHITE, 5.5)
    for a, b in ((.18, .4), (.62, .84)):
        l, r = lambda q: 76 - 10 * q, lambda q: 120 + 10 * q
        flat(c, [(l(a) + 3, 114 + 114 * a), (r(a), 114 + 114 * a), (r(b), 114 + 114 * b), (l(b) + 3, 114 + 114 * b)], CORAL)
    pen(c, box(78, 82, 40, 32, 4), YELLOW, 5.5); pen(c, quad([(72, 82), (98, 58), (124, 82)], 3), CORAL, 5.5)


def train(c, t):
    flat(c, box(0, 0, 200, 300), PLUM)
    for x, y in ((28, 40), (70, 24), (120, 52), (168, 30), (52, 84), (182, 84)): dot(c, x, y, 2.4, CREAM)
    pen(c, oval(150, 66, 19), CREAM, 4.5)
    flat(c, curve([(-20, 190), (40, 140), (100, 176), (160, 134), (220, 180), (220, 320), (-20, 320)], True), NIGHT)
    pen(c, quad([(-20, 176), (136, 176), (176, 204), (182, 236), (-20, 236)], [0, 26, 16, 6, 0]), CORAL, 6)
    for x in (4, 44, 84): pen(c, box(x, 190, 28, 22, 5), YELLOW, 4.5, off=(1, 1))
    pen(c, quad([(126, 190), (138, 190), (156, 212), (126, 212)], 4), CREAM, 4.5, off=(1, 1))
    for x in (20, 60, 112, 152): pen(c, oval(x, 240, 10), WHITE, 5)
    line(c, [(-10, 254), (210, 254)], 5, CREAM)


def fox(c, t):
    flat(c, box(0, 0, 200, 300), TEAL)
    for i, (x, y) in enumerate(((20, 40), (60, 20), (110, 30), (176, 60), (184, 150), (14, 130), (18, 214), (186, 226), (150, 20))): line(c, [(x, y), (x - 5, y + 18)], 3.5, 0xFFBFE3E0)
    flat(c, curve([(-20, 262), (100, 250), (220, 264), (220, 320), (-20, 320)], True), 0xFF3A7E80)
    line(c, [(116, 90), (116, 214)], 5.5)
    pen(c, curve([(24, 118), (40, 66), (114, 44), (178, 70), (194, 120), (164, 108), (140, 120), (112, 108), (82, 121), (54, 108)], True), CORAL, 6)
    line(c, curve([(62, 254), (22, 250), (24, 206)]), 25); line(c, curve([(62, 254), (22, 250), (24, 206)]), 15, ORANGE)
    pen(c, curve([(58, 260), (58, 210), (84, 188), (112, 210), (114, 260)], True), ORANGE, 6)
    pen(c, curve([(48, 168), (46, 132), (70, 148), (100, 148), (122, 132), (122, 168), (86, 204)], True), ORANGE, 6)
    flat(c, curve([(56, 176), (74, 176), (86, 186), (98, 176), (114, 176), (86, 202)], True), WHITE)
    for x in (70, 102): dot(c, x, 168, 4.5)
    dot(c, 86, 193, 5)


def hut(c, t):
    flat(c, box(0, 0, 200, 300), 0xFFBFD9E8)
    pen(c, [(-20, 210), (54, 74), (104, 160), (142, 104), (222, 214)], 0xFF8CA6C4, 6)
    pen(c, [(54, 74), (30, 119), (46, 112), (56, 126), (68, 114), (78, 116)], WHITE, 4.5, off=(0, 0))
    flat(c, curve([(-20, 208), (60, 190), (140, 206), (220, 190), (220, 320), (-20, 320)], True), WHITE)
    pen(c, box(66, 200, 74, 50, 3), 0xFFB9784F, 6); pen(c, quad([(50, 206), (102, 156), (156, 206)], 6), WHITE, 6)
    pen(c, box(78, 214, 22, 20, 3), YELLOW, 4.5); pen(c, box(110, 214, 20, 36, 3), PLUM, 4.5)
    line(c, curve([(124, 160), (128, 146), (120, 136), (128, 124)]), 4.5, WHITE)
    for x, y in ((20, 40), (90, 34), (150, 56), (182, 24), (120, 90), (12, 110), (176, 130), (26, 264), (166, 268)): dot(c, x, y, 3.6, WHITE)


def fish(c, t):
    flat(c, box(0, 0, 200, 300), 0xFF3B3560)
    for x, y in ((26, 36), (150, 30), (176, 96), (22, 220), (60, 266), (168, 250)): dot(c, x, y, 2.6, CREAM)
    pen(c, oval(170, 262, 44), PINK, 5); line(c, curve([(112, 286), (160, 262), (222, 246)]), 5)
    pen(c, curve([(136, 148), (180, 112), (172, 150), (182, 190)], True), CORAL, 6)
    pen(c, oval(88, 150, 58, 44), ORANGE, 6); pen(c, curve([(70, 112), (92, 88), (118, 114)]), CORAL, 5, closed=False, off=(0, 0))
    dot(c, 60, 142, 7); dot(c, 58, 139, 2.4, WHITE); line(c, curve([(42, 164), (52, 170), (62, 165)]), 4.5)
    pen(c, oval(80, 148, 74), 0x30FFFFFF, 5.5, WHITE, off=(0, 0)); line(c, oval(80, 148, 59, 59, 200, 245), 5, WHITE)


ART = [moon, robot, whale, lighthouse, train, fox, hut, fish]


def poster(c, i, t, w=6):
    with inside(c, box(0, 0, 200, 300, 16)): ART[i](c, t)
    line(c, np.vstack([(b := box(0, 0, 200, 300, 16)), b[:1]]), w)


def episode(c, t, pour=1.0):
    """The moon cafe, 1600 by 900: the cat pours, the earth hangs in the window."""
    flat(c, box(-20, -20, 1640, 940), 0xFF4A4378)
    pen(c, box(120, 90, 560, 420, 30), NIGHT, 9)
    for x, y, r in ((180, 160, 5), (600, 150, 6), (220, 400, 5), (560, 440, 4), (300, 140, 4), (630, 300, 5)): dot(c, x, y, r, CREAM)
    pen(c, oval(400, 290, 108), SKY, 8); flat(c, curve([(330, 230), (380, 210), (420, 250), (370, 300), (330, 280)], True), LEAF); flat(c, curve([(420, 320), (480, 300), (470, 360), (430, 380)], True), LEAF)
    for x in (900, 1180, 1460):      # lamps, swinging a little
        with at(c, x, -10, r=2.2 * math.sin(t * 1.3 + x)):
            line(c, [(0, 0), (0, 118)], 7); pen(c, quad([(-26, 118), (26, 118), (62, 178), (-62, 178)], 8), CORAL, 8); flat(c, oval(0, 186, 30, 12), CREAM)
    line(c, [(860, 400), (1500, 400)], 9)
    for i, x in enumerate((900, 990, 1080, 1290, 1390)):
        pen(c, box(x, 330 if i % 2 else 344, 58, 70 if i % 2 else 56, 9), (CREAM, PINK, SKY, LEAF, YELLOW)[i], 7)
    with at(c, 800, 690, 1.75):
        cat(c, t, look=.8)
    tip = math.sin(t * 2) * 1.5
    with at(c, 960, 520 - 12 * pour, r=34 * pour + tip):
        pen(c, quad([(-46, -50), (40, -50), (54, 46), (-60, 46)], 14), 0xFFB8C4CC, 8); line(c, curve([(50, -20), (78, -34), (92, -60)]), 9); line(c, curve([(-50, -30), (-92, -26), (-88, 28), (-56, 28)]), 9)
    if pour > .5: line(c, curve([(1052, 530), (1064, 570), (1066, 630)]), 11, 0xFF8A5638)
    pen(c, box(1012, 612, 108, 80, [8, 8, 30, 30]), WHITE, 8); line(c, curve([(1120, 630), (1156, 634), (1150, 672), (1112, 674)]), 8)
    for k in range(2):
        drift = (t * .5 + k * .5) % 1
        line(c, curve([(1046 + k * 34, 590 - drift * 60), (1034 + k * 34, 560 - drift * 60), (1052 + k * 34, 530 - drift * 60)]), 6, CREAM, alpha=math.sin(drift * math.pi) * .8)
    pen(c, box(-30, 690, 1660, 260), 0xFFC98D5A, 9); line(c, [(-20, 742), (1620, 742)], 7, 0xFFA36C40)


def opening(c, t, title):
    """The title card its intro ends on."""
    flat(c, box(-20, -20, 1640, 940), NIGHT)
    for i in range(26): dot(c, (i * 397) % 1600, (i * 211) % 620 + 20, 3 + i % 3, CREAM)
    turn = t * 14
    with at(c, 800, 1092, r=turn):
        pen(c, oval(0, 0, 560), CREAM, 9)
        for i in range(9):
            a = math.radians(i * 40); line(c, oval(math.cos(a) * 440, math.sin(a) * 440, 34 + i % 3 * 14, 26 + i % 2 * 12), 7, GOLD)
        for r, who in ((32, cat), (-10, mug), (76, mug), (120, cat), (212, cat)):       # the first is on top as it opens
            with at(c, math.cos(math.radians(r)) * 566, math.sin(math.radians(r)) * 566, .84, r + 90): who(c, t)
    text(c, title, 800, 262, 164, CREAM, TALK)


def mug(c, t=0.0):
    pen(c, box(-60, -110, 120, 104, [10, 10, 34, 34]), CORAL, 8); line(c, curve([(60, -90), (104, -84), (98, -34), (54, -30)]), 8)
