"""The Fluent catalog under i18n/, read the plain way: message ids and their English or other
words, for checks that click by words or look for words that are missing."""

import functools
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[3] / "i18n"
LANGS = ["en", "da", "de", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt-BR", "ru", "zh-CN"]
_ID = re.compile(r"^([a-zA-Z][a-zA-Z0-9_-]*)\s*=\s*(.*)$")


@functools.lru_cache(maxsize=None)
def catalog(lang: str, part: str = "desktop") -> dict:
    """Message id to its value's first line, from i18n/<lang>/<part>.ftl. Attributes and the
    lines of a multi-line value are left out: enough to know the id is there."""
    file = ROOT / lang / f"{part}.ftl"
    out = {}
    if not file.exists():
        return out
    current = None
    for line in file.read_text("utf-8").splitlines():
        m = _ID.match(line)
        if m:
            current = m.group(1)
            out[current] = m.group(2).strip()
        elif current and line.startswith((" ", "\t")) and not out[current] and not line.strip().startswith("."):
            out[current] = line.strip()
    return out


def t(id: str, lang: str = "en") -> str:
    """The words of one message with no placeholders filled, as a click target."""
    for part in ("desktop", "core"):
        hit = catalog(lang, part).get(id)
        if hit is not None:
            return hit
    raise KeyError(f"{id} is in no catalog of {lang}")


def missing(lang: str) -> dict:
    """Per catalog file, the English ids the language lacks."""
    return {part: sorted(set(catalog("en", part)) - set(catalog(lang, part))) for part in ("desktop", "core")}
