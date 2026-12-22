# A concept for a new anibeam.app

A clickable concept to react to, not the site. `site/build.sh` never reads this folder, so nothing here deploys.

```bash
python3 docs/site-concept/build.py /tmp/site-concept releases.json
```

`releases.json` is what `site/build.sh` writes next to the pages. Without it the download page has no files to offer.

- `src/` holds the five pages, the styles and the script.
- `copy.json` holds the page's words, `guides.json` the wiki's guides, `screens.json` the clickable places on the app pictures.
- `img/app/` holds pictures of the real app at 378aa120 with a demo library of Creative Commons art. Credits are in `site/img/posters/credits.json`.
- `img/film.mp4` is 34 seconds of [Sintel](https://durian.blender.org/), © Blender Foundation, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), cut and scaled down.

Not done here: the 12 translations, a What's new page, Watch Together's own pages and scroll performance work (#1200).
