#!/usr/bin/env python3
"""Keep the risky calls in the one module an audit expects them in (#1758, #1760).

Each fence names a pattern and the only paths allowed to contain it. Build scripts and
integration tests (`*/tests/*`) are outside every fence. A hit anywhere else fails, with
the module to use instead. A workflow names an action that is not GitHub's own by its full
commit, so what runs in a build changes only with a commit here.
"""

import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent

FENCES = [
    (
        "starts a child process",
        r"\bCommand::new\(",
        ["crates/foundation/src/process.rs"],
        "anibeam_foundation::process::{command, blocking}",
    ),
    (
        "builds an HTTP client",
        r"\b(reqwest::)?Client(Builder)?::builder\(|reqwest::ClientBuilder::new\(",
        ["crates/net/src/"],
        "a constructor in crates/net/src/lib.rs (lan_client, download_client, ...)",
    ),
    (
        "uses the keyring crates",
        r"\b(keyring_core|zbus_secret_service_keyring_store|apple_native_keyring_store|windows_native_keyring_store)::",
        ["crates/foundation/src/secrets.rs"],
        "anibeam_foundation::secrets",
    ),
    (
        "uses unsafe",
        r"\bunsafe\s*(\{|fn\b|impl\b|extern\b)",
        [
            # Phone FFI: libmpv, its GL and Metal surfaces, the Android and iOS platforms.
            "apps/phone/src/mpv.rs",
            "apps/phone/src/video/",
            "apps/android/rust/src/jni.rs",
            "apps/android/rust/src/player/mpv.rs",
            "apps/android/rust/src/player/jni.rs",
            "apps/phone/src/platform/ios.rs",
            # Desktop: the cxx-qt bridge, macOS and Windows system calls, and the two
            # environment writes main makes before any thread starts.
            "apps/desktop/src/bridge/",
            "apps/desktop/src/macnp.rs",
            "apps/desktop/src/iokit.rs",
            "apps/desktop/src/winpower.rs",
            "apps/desktop/src/paths.rs",
            "apps/desktop/src/main.rs",
            # Discord's named pipe on Windows.
            "crates/playback/src/presence/discord.rs",
        ],
        "a safe wrapper in one of the FFI modules listed in scripts/ci/fences.py",
    ),
    (
        "builds a ureq agent",
        r"\bureq::Agent::(new|config_builder|new_with)",
        ["apps/phone/companion/src/client.rs"],
        "anibeam_companion::client::agent",
    ),
]


def exempt(path: str) -> bool:
    return path.endswith("build.rs") or "/tests/" in path


def undocumented_unsafe() -> list[str]:
    """Every `unsafe {}` block and `unsafe impl` needs a `// SAFETY:` line in the four lines
    above it that says why it holds. Clippy's lint for this cannot see the phone's Android and
    libmpv code, which only builds for the device, so it is read here."""
    out = subprocess.run(
        ["git", "-C", str(ROOT), "grep", "-nE", r"\bunsafe\s*(\{|impl\b)", "--", "*.rs"],
        capture_output=True,
        text=True,
    ).stdout
    misses = []
    for line in out.splitlines():
        path, number, text = line.split(":", 2)
        if exempt(path) or text.strip().startswith("//"):
            continue
        n = int(number)
        lines = (ROOT / path).read_text().split("\n")
        if not any("SAFETY:" in l for l in lines[max(0, n - 5) : n]):
            misses.append(f"{path}:{n}: {text.strip()}")
    return misses


def unpinned_actions() -> list[str]:
    """Every `uses:` that is neither GitHub's own action nor a file of this repo needs a full
    commit hash; the version goes in a comment behind it."""
    misses = []
    for path in sorted((ROOT / ".github").rglob("*.y*ml")):
        for n, line in enumerate(path.read_text().split("\n"), 1):
            if line.lstrip().startswith("#"):
                continue
            used = re.search(r"""(?:^|[\s{,])["']?uses["']?\s*:\s*["']?([^\s"'#,}]+)""", line)
            if not used or used[1].startswith(("actions/", "github/", "./")):
                continue
            if not re.search(r"@([0-9a-f]{40}|sha256:[0-9a-f]{64})$", used[1]):
                misses.append(f"{path.relative_to(ROOT)}:{n}: {used[1]}")
    return misses


def main() -> int:
    failed = 0
    for miss in unpinned_actions():
        print(f"fences: {miss}\n  not pinned; name the action by its full commit hash", file=sys.stderr)
        failed += 1
    for miss in undocumented_unsafe():
        print(f"fences: {miss}\n  unsafe without a // SAFETY: line above it", file=sys.stderr)
        failed += 1
    for what, pattern, allowed, instead in FENCES:
        out = subprocess.run(
            ["git", "-C", str(ROOT), "grep", "-nE", pattern, "--", "*.rs"],
            capture_output=True,
            text=True,
        ).stdout
        for line in out.splitlines():
            path = line.split(":", 1)[0]
            if exempt(path) or any(path.startswith(a) for a in allowed):
                continue
            print(f"fences: {line.strip()}\n  {what} outside its fence; use {instead}", file=sys.stderr)
            failed += 1
    if failed:
        print(f"fences: {failed} call(s) outside their module", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
