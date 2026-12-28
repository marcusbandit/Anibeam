"""`testbed drive`: somebody's own steps, in the app with a small library. Never part of all."""

import json
import os

from kit import Blocked, check
from suites.pages import seed


@check("drive.yours", timeout=1800)
def yours(bed):
    """Your own drive script ran to its end"""
    text = os.environ.get("DRIVE")
    if not text:
        raise Blocked("no drive script was given")
    root = bed.root()
    bed.drive(seed(bed.library()), root=root, name="seed", timeout=600)
    ran = bed.drive(json.loads(text), root=root, name="yours", timeout=1500)
    for v in ran.values:
        bed.note(json.dumps(v, ensure_ascii=False)[:2000])
