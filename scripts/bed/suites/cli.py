"""anibeam and anibeam-cli from a terminal: every command that is safe with no network."""

from kit import check, expect
from kit.tools import Cli


@check("cli.versions", on="linux", parts=["cli.tool"], timeout=300)
def versions(bed):
    """anibeam-cli and the app say the same version"""
    cli = Cli(bed, bed.root())
    said = cli.run("--version", root=False).stdout.strip()
    app = bed.app.version()
    bed.note(f"anibeam-cli: {said}; anibeam: {app}")
    expect(said.split()[-1] in app, f"anibeam-cli says {said!r}, the app {app!r}")
