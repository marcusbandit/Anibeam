"""When everything happens, in seconds. The picture, the music and the review page all read this."""
import os

W, H, FPS = 1920, 1080, 60
FOLDER, MESSY, HUNT, MEET, LIBRARY, PLAY, SKIP, REMEMBER, FRIENDS, LOCAL, SHARE, SERVER, END, LENGTH = 0.0, 2.6, 6.0, 9.2, 13.0, 19.4, 21.6, 26.6, 31.2, 38.0, 40.8, 46.0, 50.0, 56.0
DROPS = [MESSY + .4 + i * .34 for i in range(8)]        # each file lands in the folder
SLID = DROPS[5] + .75                                   # one does not stay on the pile
POKES = [HUNT + .75, HUNT + 1.4, HUNT + 2.05]           # the cursor tries one, and another
NAME = MEET + .75
OPEN = LIBRARY + .1                                      # the icon opens into its window
LANDS = [LIBRARY + 1.9 + i * .26 for i in range(8)]      # each file is a show from here on
PICK = PLAY - .55                                        # one is clicked
SKIPPED = SKIP + 1.1
CAST = None
if os.environ.get("FILM") == "beams":                   # the second film skips the intro in passing, and casts in the time that frees
    SKIP, SKIPPED, CAST = 20.5, 21.4, 22.8
    SLID = None                                          # and every file stays on the pile
    ONTV = CAST + 1.15                                   # the light reaches the television
TICK = REMEMBER + 1.2
LISTS = [TICK + .6, TICK + 1.0]
JOINED = [FRIENDS + .5, FRIENDS + 1.35, FRIENDS + 2.0]    # the link reaches each of them
PAUSED, RESUMED = FRIENDS + 2.9, FRIENDS + 4.5           # one of them does it, all of them have it
RUN = .28                                                # how long word takes from one room to the next
SWITCHED = SHARE + .8
PASSED = SHARE + 3.1                                     # the second computer shares its own library instead
HOST = SERVER + .5                                       # another computer takes over the sharing
SCENES = [("Folder", FOLDER), ("Files", MESSY), ("Hunt", HUNT), ("Anibeam", MEET), ("Library", LIBRARY), ("Play", PLAY), ("Skip", SKIP), ("Lists", REMEMBER), ("Friends", FRIENDS), ("Local", LOCAL), ("Share", SHARE), ("Server", SERVER), ("Name", END)]
if CAST: SCENES.insert(7, ("Cast", CAST))
