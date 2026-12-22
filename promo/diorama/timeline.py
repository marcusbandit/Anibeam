"""When everything happens. The picture and the music both count in these beats."""
FPS, W, H = 60, 2560, 1440
BEAT = 60 / 110


def at(beat): return beat * BEAT


DROPS = [at(0)] + [at(1.3 + i * .2) for i in range(23)]       # each file starts to fall
SWEEP, NAME, DOCK = at(8), at(12), at(18)                       # the light comes, the logo, the library
LANDS = [at(20.5 + i * .5) for i in range(8)]                   # each show finds its place
PICK, DIVE, EPISODE = at(25), at(25.4), at(28)
DEVICES = at(36)
LIT = [at(37.75), at(39), at(40)]                               # the television, the tablet and the phone take the picture
LISTS = at(44)
SEEN, TOLD = at(45.5), [at(47.5), at(48.5)]                      # the episode is ticked, both lists know
END = at(52)
LENGTH = at(62)
SCENES = [("Files", 0.0), ("Light", SWEEP), ("Anibeam", NAME), ("Library", DOCK), ("Pick", PICK), ("Episode", EPISODE), ("Devices", DEVICES), ("Lists", LISTS), ("End", END)]
SHOTS = {"files": (0.0, EPISODE + .15), "episode": (EPISODE - .15, DEVICES), "devices": (DEVICES, LISTS + .2), "lists": (LISTS - .2, END + .2), "end": (END - .2, LENGTH)}
