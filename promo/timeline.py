"""When everything happens, in seconds. The picture and the music both read this, so a cut and its
sound cannot drift apart. The tempo is 120: a beat is half a second, a bar is two."""

FPS = 60
W, H = 1920, 1080
BEAT, BAR = 0.5, 2.0

FILES = 0.0       # file names stream past
GATHER = 4.0      # each name turns into its show
LIBRARY = 8.0     # the posters land in the Library grid
HOME = 14.0
PLAYER = 18.0
SERIES = 26.0     # back out to the show, its episodes counted off
TOGETHER = 32.0
THEMES = 38.0
WORDS = 46.0
END = 52.0
CREDITS = 58.0
LENGTH = 66.0

SCROLL = LIBRARY + 2.0
HOME_CLICK = HOME - 0.25        # the rail's Home
CONTINUE_CLICK = PLAYER - 0.5   # Continue on the hero
TRACKS_CLICK = PLAYER + 3.0
TRACK_PICK = PLAYER + 4.5
CUBES = [SERIES + 2.0 + i * BEAT / 2 for i in range(4)]   # episodes 4 to 7 turn watched
JOIN = [TOGETHER + 2.0, TOGETHER + 3.0]                   # two friends arrive
THEME_STEP = BEAT * 2
WORD_STEP = BAR / 2
CLICKS = [HOME_CLICK, CONTINUE_CLICK, TRACKS_CLICK, TRACK_PICK]
