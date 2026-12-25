#!/usr/bin/env python3
"""Fills the shared parts into the site's pages: the head's links, the bar, the footer and the icons.

A page says <!--part:nav--> where site/parts/nav.html goes. A part can hold other parts, and
{{root}} in it becomes the way up to the site's root from that page ({{home}} the same, for a link).

  parts.py <site-dir>
"""
import re
import sys
from pathlib import Path

PART = re.compile(r"<!--part:([\w-]+)-->")


def fill(text, parts, root):
    def one(m):
        for kind in ("html", "svg"):
            f = parts / f"{m[1]}.{kind}"
            if f.exists():
                return f.read_text().strip()
        sys.exit(f"parts: site/parts/ has no {m[1]}")

    while PART.search(text):
        text = PART.sub(one, text)
    return text.replace("{{root}}", root).replace("{{home}}", root or "./")


if __name__ == "__main__":
    site = Path(sys.argv[1])
    for page in site.rglob("*.html"):
        text = page.read_text()
        if site / "parts" in page.parents or not PART.search(text):
            continue
        folder = page.parent.relative_to(site)
        text = fill(text, site / "parts", "../" * len(folder.parts))
        # The bar marks the page it is on.
        if folder.parts[:1] == ("art",):
            text = text.replace('<a class="nav-art"', '<a class="nav-art" aria-current="page"')
        page.write_text(text)
