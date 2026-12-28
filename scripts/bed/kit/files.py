"""Every file under a folder, hashed, and what the system's trash holds: for checks that must
prove a delete took exactly the files it was asked to and nothing else."""

import hashlib
import json
import os
import pathlib
import platform
import subprocess
import urllib.parse


def sha(path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


SYSTEM_FILES = {".DS_Store", "Thumbs.db", "desktop.ini"}


def tree(root) -> dict:
    """{path below root: what is there}, links not followed: ("file", sha, size), ("link", where
    it points) or ("dir",)."""
    root = pathlib.Path(root)
    out = {}
    for here, dirs, files in os.walk(root, followlinks=False):
        # os.walk goes into a Windows junction as into a folder: not here
        linked = [d for d in dirs if _is_junction(pathlib.Path(here) / d)]
        dirs[:] = [d for d in dirs if d not in linked]
        # What the system writes on its own beside a person's files
        files = [n for n in files if n not in SYSTEM_FILES]
        for name in dirs + linked + files:
            p = pathlib.Path(here) / name
            rel = p.relative_to(root).as_posix()
            if p.is_symlink() or _is_junction(p):
                out[rel] = ("link", os.readlink(p))
            elif p.is_dir():
                out[rel] = ("dir",)
            else:
                out[rel] = ("file", sha(p), p.stat().st_size)
    return out


def _is_junction(p: pathlib.Path) -> bool:
    try:
        return p.is_junction()
    except AttributeError:  # Python before 3.12: a reparse point that is not a symlink
        attrs = getattr(os.lstat(p), "st_file_attributes", 0)
        return bool(attrs & 0x400) and not p.is_symlink()


def changes(before: dict, after: dict) -> dict:
    """What went, what came and what changed between two trees."""
    return {
        "gone": sorted(k for k in before if k not in after),
        "came": sorted(k for k in after if k not in before),
        "changed": sorted(k for k in before if k in after and before[k] != after[k]),
    }


class Trash:
    """What the system's trash holds, as {where it came from or its name: sha}. On Linux the
    freedesktop trash in home and at the top of every extra drive named; on a Mac ~/.Trash; on
    Windows the Recycle Bin. `readable` is False where the system keeps it from us."""

    def __init__(self, *, drives=()):
        self.drives = [pathlib.Path(d) for d in drives]
        self.system = platform.system()
        self.readable = True
        self.why = ""

    def _linux_dirs(self):
        data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or pathlib.Path.home() / ".local/share")
        dirs = [data / "Trash"]
        uid = os.getuid()
        for d in self.drives:
            # The trash of a file on another drive is at the top of that drive
            top = d.resolve()
            while not os.path.ismount(top) and top != top.parent:
                top = top.parent
            for t in {d, top}:
                dirs += [t / f".Trash-{uid}", t / ".Trash" / str(uid)]
        return dirs

    def look(self) -> dict:
        try:
            if self.system == "Linux":
                return self._linux()
            if self.system == "Darwin":
                return self._mac()
            return self._windows()
        except (PermissionError, OSError, subprocess.SubprocessError, ValueError) as e:
            self.readable = False
            self.why = f"{type(e).__name__}: {e}"
            return {}

    def _linux(self) -> dict:
        out = {}
        for d in self._linux_dirs():
            info = d / "info"
            if not info.is_dir():
                continue
            for entry in info.glob("*.trashinfo"):
                text = entry.read_text("utf-8", "replace")
                path = next((line[5:] for line in text.splitlines() if line.startswith("Path=")), "")
                path = urllib.parse.unquote(path)
                if not path.startswith("/"):
                    path = str(d.parent / path)
                stored = d / "files" / entry.name[: -len(".trashinfo")]
                out[path] = _what(stored)
        return out

    def _mac(self) -> dict:
        out = {}
        folder = pathlib.Path.home() / ".Trash"
        for p in folder.iterdir():
            if p.name not in SYSTEM_FILES:
                out[p.name] = _what(p)
        return out

    def _windows(self) -> dict:
        script = (
            "$s = New-Object -ComObject Shell.Application; $b = $s.NameSpace(10);"
            "@($b.Items() | ForEach-Object { [pscustomobject]@{ from = $b.GetDetailsOf($_, 1); name = $_.Name;"
            " path = $_.Path } }) | ConvertTo-Json -Compress"
        )
        done = subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True,
                              timeout=120, encoding="utf-8", errors="replace")
        if done.returncode:
            raise OSError(done.stderr[-500:])
        items = json.loads(done.stdout or "[]")
        if isinstance(items, dict):
            items = [items]
        out = {}
        for it in items:
            # The Recycle Bin keeps the name apart from the folder it came from, and may hide
            # the extension
            key = str(pathlib.PureWindowsPath(it.get("from") or "") / (it.get("name") or ""))
            out[key] = _what(pathlib.Path(it.get("path") or ""))
        return out


def _what(p: pathlib.Path):
    try:
        if p.is_symlink():
            return ("link", os.readlink(p))
        if p.is_dir():
            return ("dir", tree(p))
        return ("file", sha(p), p.stat().st_size)
    except OSError as e:
        return ("unreadable", str(e))


def came(before: dict, after: dict) -> dict:
    return {k: v for k, v in after.items() if k not in before or before[k] != v}
