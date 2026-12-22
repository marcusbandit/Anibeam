"""When everything happens, in seconds. The picture, the music and the review page all read this."""
W, H, FPS = 1920, 1080, 60
FOLDER, MESSY, MEET, LIBRARY, PLAY, SKIP, REMEMBER, FRIENDS, SCREENS, END, LENGTH = 0.0, 3.0, 7.5, 10.5, 16.0, 18.5, 24.0, 28.5, 33.0, 37.5, 44.0
DROPS = [MESSY + .5 + i * .42 for i in range(8)]        # each file lands in the folder
GULP = MEET - .3
LANDS = [LIBRARY + 1.2 + i * .2 for i in range(8)]      # each poster reaches its place
PICK = PLAY - .55                                        # one is clicked
SKIPPED = SKIP + 1.1
TICK = REMEMBER + 1.2
LISTS = [TICK + .6, TICK + 1.0]
LAUGH = FRIENDS + 2.4
HOPS = [SCREENS + 1.5, SCREENS + 2.8]                    # television, laptop, phone
TURN = END + .9                                          # the folder becomes the icon
SCENES = [("Folder", FOLDER), ("Files", MESSY), ("Hello", MEET), ("Library", LIBRARY), ("Play", PLAY), ("Skip", SKIP), ("Lists", REMEMBER), ("Friends", FRIENDS), ("Screens", SCREENS), ("Name", END)]
