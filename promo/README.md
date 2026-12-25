# Promo videos

The newest one is `diorama/`, a 24 second film in 3D. The two before it are below.

Two 56 second films about Anibeam, 2560 by 1440 at 60 frames a second, drawn entirely by code. They tell the same story to the same tune: `story/` by hand on paper, `beams/` in the look of anibeam.app, bright until an episode plays. Neither uses any artwork, footage or screenshots, so a UI change does not date them.

```bash
promo/story/render.sh draft          # 540p, in under a minute
promo/story/render.sh                # the full size, a few minutes
FILM=beams promo/story/render.sh     # the one in the website's look
```

They end up in `promo/build/story/anibeam-story.mp4` and `promo/build/beams/anibeam-beams.mp4`. It needs `uv`, `ffmpeg` and `curl`, and about 5 GB of free memory.

| File in `story/` | What it does |
| --- | --- |
| `timeline.py` | When everything happens. Picture and music both read it, so they stay together. |
| `words.json` | Every word on screen. |
| `film.py`, `film.sh` | The scenes. `film.sh --still <dir> <seconds>...` draws single frames. |
| `shows.py` | The eight invented shows: their posters and one episode. |
| `hand.py` | The pen: wobbly lines, shapes and lettering. |
| `logos.py` | AniList's and MyAnimeList's marks, redrawn with the pen from their own SVG files. |
| `music.py` | Synthesises the music and the noises. |
| `fetch.sh` | Downloads the typefaces, all SIL Open Font License. |

| File in `beams/` | What it does |
| --- | --- |
| `beams.py`, `beams.sh` | The scenes again, with casting to a television added. Timing, words, the pile of files and the shows come from `story/`; `timeline.py` holds the few times that differ. `--still` works here too. |
| `light.py` | The website's colours by day and by night, its type, panels, beams and pointer. |

## The one in 3D

Blender renders `diorama/` from Python: every show is a small world in a box, built from spheres, cones and a few bent outlines. No models, textures, footage or screenshots go in, only the logo, the app's icons and its typeface from this repo, and AniList's and MyAnimeList's marks. It needs Blender 5.3, an NVIDIA card with OptiX, `uv` and `ffmpeg`.

```bash
promo/diorama/render.sh draft && promo/diorama/cut.sh draft     # 540p at 30 frames a second, about ten minutes on an RTX 3090
promo/diorama/render.sh full && promo/diorama/cut.sh full       # 1440p at 60
```

`render.sh draft files` renders one shot. Frames that exist are kept, so delete the ones that should change.

| File in `diorama/` | What it does |
| --- | --- |
| `timeline.py` | When everything happens, counted in beats. |
| `film.py` | The shots: files into a library, an episode, four quick worlds, every screen, the lists, the name. `--still <seconds>,...` renders single frames. |
| `worlds.py` | The eight invented shows. |
| `kit.py` | Clay, shapes, lettering, lamps and movement. |
| `outlines.py` | Turns the logo, icons and typeface into outlines Blender can extrude. |
| `music.py` | Synthesises the music, and a thud for each file where it really lands. |

## Notes on a film

`T3CODE_THREAD_ID=<thread> promo/review.py` prints the address of the review page. `FILM=beams` or `FILM=diorama` in front shows another film. Drag on the picture to box something, or press Note this frame, and write what should change. Send to Claude hands the new notes to that thread with their time, scene, box in film pixels and a still. The page is reachable from your own tailnet only, or from this machine when there is no Tailscale.
