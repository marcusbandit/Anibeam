"""The Android app in every language, and staying put through what the system does to it:
killed in the background, offline, turned while it plays."""

import time

from kit import check, expect
from kit.android import Phone, words
from suites.android import PAGES, dump, fresh, no_trouble, seam_trouble, through_intro

W = words()
LANGS = ["en", "da", "de", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt-BR", "ru", "zh-CN"]


@check("android.languages", on="android", parts=["android.languages"], timeout=1500)
def languages(bed):
    """Every language of the catalog shows on Android in its own words, folded and unfolded, none off the screen"""
    phone = Phone.get(bed)
    fresh(phone, bed)
    phone.hold("open")
    phone.start(wait_for=W["onboarding-continue"], timeout=90)
    through_intro(phone)
    problems = []
    english = {W[PAGES[p]] for p in PAGES}
    for lang in LANGS:
        mine = words(lang)
        phone.sh(f"cmd locale set-app-locales com.marcusrosado.anibeam --locales {lang}")
        time.sleep(2)
        for how in ("open", "fold"):
            phone.hold(how)
            want = [mine.get(PAGES[p], W[PAGES[p]]) for p in PAGES]
            try:
                phone.tap(mine.get("nav-menu", W["nav-menu"]), timeout=20)
                s = phone.settle()
            except Exception as e:  # noqa: BLE001 - one language's failure must not hide the others
                problems.append(f"{lang}/{how}: {e}")
                continue
            dump(bed, f"{lang}-{how}-menu", s)
            phone.shot(bed.out / f"{lang}-{how}-menu.png")
            shown = s.labels()
            missing = [w for w in want if w not in shown]
            if missing:
                problems.append(f"{lang}/{how}: the menu lacks {missing}; it shows {shown[:20]}")
            if lang != "en":
                left = [w for w in shown if w in english and w not in want]
                if left:
                    problems.append(f"{lang}/{how}: still English: {left}")
            problems += [f"{lang}/{how}: {p}" for p in seam_trouble(phone, s)]
            phone.back()
            phone.tap(mine.get("nav-menu", W["nav-menu"]))
            phone.tap(mine.get(PAGES["settings"], W[PAGES["settings"]]))
            time.sleep(1.5)
            s = phone.settle()
            dump(bed, f"{lang}-{how}-settings", s)
            phone.shot(bed.out / f"{lang}-{how}-settings.png")
            problems += [f"{lang}/{how}/settings: {p}" for p in seam_trouble(phone, s)]
            phone.back()
    phone.sh("cmd locale set-app-locales com.marcusrosado.anibeam --locales en")
    phone.hold("open")
    expect(not problems, f"{len(problems)} problems:\n" + "\n".join(problems[:30]))
    no_trouble(phone, bed)
