"""When everything happens. The picture and the music both count in these beats."""
FPS, W, H = 60, 2560, 1440
BEAT = 60 / 126


def at(beat): return beat * BEAT


DROPS = [at(0)] + [at(.4 + i * .15) for i in range(23)]        # each file starts to fall
SWEEP = at(6)                                                   # three strokes of light, and the files are pulled into one point
SLASHES = [at(6), at(6.75), at(7.5)]
NAME, SPELL, HOPS = at(8), at(9), [at(10), at(11)]              # the logo bursts out, its letters follow, and hop
DOCK = at(12)                                                   # the library
LANDS = [at(14 + i * .25) for i in range(8)]                    # each show finds its place
RIPPLE, PICK, DIVE, EPISODE = at(16), at(17.5), at(18), at(20)
FLASH = [at(24 + i) for i in range(4)]                          # four more worlds, a beat each
DEVICES = at(28)
LIT = [at(29.5), at(30), at(30.75)]                             # the television, the tablet and the phone take the picture
LISTS = at(34)
SEEN, TOLD, GATHER = at(35.5), [at(36.75), at(37.5)], at(38.75)  # the episode is ticked, both lists know, and all of it is pulled in again
END, LINE, SITE, LAST = at(40), at(42), at(43), at(44)
LENGTH = at(50)
KICKS = [at(k) for k in (*range(8, 20), *range(24, 44))]
SCENES = [("Files", 0.0), ("Light", SWEEP), ("Anibeam", NAME), ("Library", DOCK), ("Pick", PICK), ("Episode", EPISODE), ("Worlds", FLASH[0]), ("Devices", DEVICES), ("Lists", LISTS), ("End", END)]
FADE = .1                                                       # half the crossfade into the episode; every other cut is hard
SHOTS = {"files": (0.0, EPISODE + FADE + .05), "episode": (EPISODE - FADE, FLASH[0]), **{name: (a, b) for name, a, b in zip(("rocket", "robot", "whale", "sword"), FLASH, [*FLASH[1:], DEVICES])}, "devices": (DEVICES, LISTS), "lists": (LISTS, END), "end": (END, LENGTH)}
