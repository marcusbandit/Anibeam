#!/usr/bin/env python3
"""Write CREDITS.md from the website's own credits, for exactly the works the film uses."""
import json, pathlib
from library import SHOWS

here = pathlib.Path(__file__).resolve().parent
by = json.loads((here.parent / "site/img/posters/credits.json").read_text())["artists"]
urls = {"CC BY 4.0": "https://creativecommons.org/licenses/by/4.0/", "CC BY 3.0": "https://creativecommons.org/licenses/by/3.0/"}
rows = [f"| [{e['work']}]({e['url']}) | {e['by']} | [{e['license']}]({urls[e['license']]}) |"
        for e in sorted((by[s["key"]] for s in SHOWS), key=lambda e: (e["by"], e["work"]))]
(here / "CREDITS.md").write_text(f"""# Credits for the promo video

Post these with the video wherever it goes. The licences ask for the artist, the licence and a note of what was changed.

## Film

| Work | By | Licence |
| --- | --- | --- |
| [Sintel](https://durian.blender.org/) | © copyright Blender Foundation, durian.blender.org | [CC BY 3.0]({urls["CC BY 3.0"]}) |

Changed: a few seconds of it, shown inside the app's player, without its sound.

## Artwork

| Work | By | Licence |
| --- | --- | --- |
{chr(10).join(rows)}

Changed: cropped to posters and backdrops, darkened and blurred behind the text. The show titles, episode names and
synopses in the video are made up and have nothing to do with the artists.

## Type and sound

Archivo and B612 are under the SIL Open Font License (`apps/desktop/assets/fonts/`). The music and the sound effects
are synthesised by `music.py`, with no samples.
""")
