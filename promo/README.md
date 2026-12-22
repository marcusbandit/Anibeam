# Promo video

A 66 second film about Anibeam, 1920 by 1080 at 60 frames a second, made entirely by code. When the UI changes, build the app and run it again.

```bash
ANIBEAM_ICON=release cargo build --profile tester -p anibeam --features dev-qml
cargo build --profile tester -p anibeam-relay
promo/render.sh                 # ends up in promo/build/anibeam-promo.mp4
```

It needs Linux with `xvfb-run`, `unshare`, `ffmpeg`, `magick` and `uv`, about 2 GB of disk for the artwork and Sintel, and a few minutes.

| File | What it does |
| --- | --- |
| `timeline.py` | When everything happens. Picture and music both read it, so they stay together. |
| `library.py` | The demo library: one invented show per poster on the website. |
| `fetch.py` | Downloads the uncropped artwork and Sintel. |
| `seed.py` | Fills a sandbox root with that library, straight into its database. |
| `app.sh`, `room.sh` | Run the real app over a sandbox with no network, `room.sh` as three people in one room. |
| `capture.py` | Shoots every screen at twice its size, and notes where things are. |
| `music.py` | Synthesises the score and the sound effects. |
| `film.py`, `film.sh` | Draw the film. `film.sh --still <dir> <seconds>...` draws single frames. |
| `credits.py` | Writes `CREDITS.md` from the website's credits. |

Rerun one part with `capture.py library` or `film.sh`; delete `build/seeded` to fill the library again.

## Whose work is in it

Only artwork the website already uses, all of it CC BY. The film ends on the credits, and [CREDITS.md](CREDITS.md) has the full list to post beside it. The app runs without a network while it is filmed, so no real cover, title or account can get into a frame. `credits.py` and the credits scene fail if a show has no credit.
