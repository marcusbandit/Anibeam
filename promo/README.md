# Promo videos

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

## Notes on a film

`T3CODE_THREAD_ID=<thread> promo/review.py` prints the address of the review page. `FILM=beams` in front shows the second film. Drag on the picture to box something, or press Note this frame, and write what should change. Send to Claude hands the new notes to that thread with their time, scene, box in film pixels and a still. The page is reachable from your own tailnet only, or from this machine when there is no Tailscale.
