"""A real browser for the pages a relay or a host serves: Chromium through Playwright,
installed on first use."""

import subprocess
import sys

from .checks import Blocked


def install():
    try:
        import playwright  # noqa: F401
    except ImportError:
        done = subprocess.run([sys.executable, "-m", "pip", "install", "--quiet", "--break-system-packages",
                               "playwright==1.52.0"], capture_output=True, text=True)
        if done.returncode:
            raise Blocked(f"playwright did not install: {done.stderr[-800:]}")
        # pip may have put it in a user folder that did not exist when Python started
        import importlib
        import site

        site.addsitedir(site.getusersitepackages())
        importlib.invalidate_caches()
    done = subprocess.run([sys.executable, "-m", "playwright", "install", "--with-deps", "chromium"],
                          capture_output=True, text=True, timeout=600)
    if done.returncode:
        raise Blocked(f"Chromium did not install: {done.stderr[-800:]}")


class Browser:
    def __init__(self, bed):
        self.bed = bed

    def __enter__(self):
        install()
        from playwright.sync_api import sync_playwright

        self.pw = sync_playwright().start()
        self.browser = self.pw.chromium.launch()
        return self

    def page(self, width, height):
        ctx = self.browser.new_context(viewport={"width": width, "height": height})
        return ctx.new_page()

    def __exit__(self, *exc):
        self.browser.close()
        self.pw.stop()
