# Build Anibeam from source

Most people want an installer from [Releases](https://github.com/marcusbandit/Anibeam/releases).
This page is for building the app yourself or working on it.

## What you need

Rust 1.95 or newer, Qt 6.11 or newer (`qmake6` on PATH; base, declarative, svg), libmpv,
KDE's MpvQt and the lld linker. On Arch:

```bash
pacman -S rust lld qt6-base qt6-declarative qt6-svg mpv mpvqt
```

## Build and run

```bash
git clone https://github.com/marcusbandit/Anibeam.git
cd Anibeam
./build.sh                           # target/release/anibeam
```

`build.sh` checks for cargo, Qt, libmpv and MpvQt, says what is missing, and runs
`cargo build --release -p anibeam`; plain cargo works just as well.

A build from source shows the dev icon, the blueprint mark, in its window and sidebar, so it
is never mistaken for a release; a nightly shows the nightly icon. `ANIBEAM_ICON=release`
(or `nightly`, `dev`) picks one by hand. All three logos
are in [assets/logo/](../assets/logo/).

An installed build reads its themes and its bundled `mpv.conf` from `/usr/share/anibeam`. A
run straight from the checkout points at the checkout's copies instead. `--root` keeps all of
its data in one directory, so it never touches a real install's:

```bash
ANIBEAM_THEMES_DIR=apps/desktop/themes ANIBEAM_MPV_CONF=apps/desktop/mpv.conf \
  target/release/anibeam --root /tmp/anibeam-dev
```

A build from source finds qbittorrent-nox on your PATH (`pacman -S qbittorrent-nox` on Arch),
or uses a qBittorrent you already run when its Web UI answers. On x86_64 Linux with no
qbittorrent-nox there, Anibeam's own torrent client downloads a pinned static build into its
data folder the first time it is set up, as the AppImage does.

It also has no AniList or MyAnimeList app registration of its own, so the Trackers tab asks
for a client ID the first time you connect. To bundle your own, copy `.env.example` to
`.env.local` and fill it in before building; it explains where to register. TMDB, which
matches films AniList does not carry, needs its key there too. A linked git worktree uses the
main checkout's file.

On a Mac, `apps/desktop/packaging/macos/deps.sh` builds libmpv and MpvQt, and `bundle.sh` turns
the binary into `Anibeam.app` and a dmg. On Windows, `apps/desktop/packaging/windows/deps.sh`
and `bundle.sh` do the same for the installer and the zip. `.github/workflows/macos.yml` and
`windows.yml` run them.

## Working on it

The Rust core crates live under `crates/` (with `crates/core/` as the top-level facade), the Qt shell in `apps/desktop/` (it builds for macOS and Windows too), the Android app in `apps/android/`, the iPhone app in `apps/phone/`, and a terminal shell over the same core in `apps/cli/`. See [ARCHITECTURE.md](../ARCHITECTURE.md) for the full map.

```bash
cargo build --release -p anibeam-cli   # target/release/anibeam-cli
cargo test --workspace                 # unit tests plus crates/core/tests/
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

CI runs these on the Rust version `rust-toolchain.toml` names, and with rustup a checkout
uses that version too, so a local fmt or clippy run matches CI's. Bump it there, nowhere else
in CI. The AUR package is the exception: it builds with `RUSTUP_TOOLCHAIN=stable`, the Rust an
Arch user already has.

Every checkout and worktree builds into its own `target/` (#250), so a fresh worktree starts
cold. [sccache](https://github.com/mozilla/sccache) lets it take the third-party crates another
checkout already compiled: install it (`pacman -S sccache`) and make it cargo's wrapper in
`~/.cargo/config.toml`.

```toml
[build]
rustc-wrapper = "sccache"
```

Then keep `CARGO_TARGET_DIR` out of the environment. Cargo's default is the checkout's own
`target/` already, and sccache keys every compile on the `CARGO_*` variables it sees, so one
that differs per worktree turns every crate into a miss. Pass `--target-dir` when you need
another dir; `apps/desktop/scripts/shoot.sh` and `drive.sh` do that themselves. Crates that read
a build script's output (`OUT_DIR`) and the C++ the Qt bridge compiles still rebuild in each
worktree, since their paths name the target dir. Your own crates always rebuild, so an edit in
the worktree is what runs.

The CLI is the quickest way to drive the core: `sources`, `scan`, `list`, `show`, `jobs`,
`import`, `export`, `events --follow`, and `call <Name> --json '{...}'` for anything else.
`--root <dir>` puts the database, config, cache and secrets under one directory instead of
the XDG ones.

```bash
anibeam-cli call AddSource --json '{"path": "/mnt/media/anime"}'
anibeam-cli scan --wait
anibeam-cli list --tab all --sort alpha --direction asc
```

### A host with no Qt

`anibeam-cli serve` runs the host service `anibeam serve` runs: the library, downloads and
the tailnet host with no window, until SIGTERM or SIGINT. It builds with
`cargo build --release -p anibeam-cli` alone, so a machine with no Qt, libmpv or release
build of its own (a Raspberry Pi, say) can still be the host. It takes the same lock and socket
as `anibeam serve`, so a window opened on the same machine takes the library over and hands it
back on close, and only one of the two services runs at a time (a second exits with 3).

While it serves, every other `anibeam-cli` command sends its call to the service over its
socket (owner only) instead of opening a second core, and `--wait` and `events --follow` stream
the events back the same way. While a window has the library the service waits, and the CLI
opens its own core as it always has. The packaged `anibeam-host.service` user unit runs
`anibeam serve`; to run the CLI instead, point it at that binary with a drop-in:

```bash
systemctl --user edit anibeam-host
# [Service]
# ExecStart=
# ExecStart=/usr/local/bin/anibeam-cli serve
```

## The phone's door

With the Host switch on (Settings > Connections), Anibeam listens on port 8790 on this computer's Tailscale
addresses only. See what it serves with `curl http://<address>:8790/api/v1/hello` and
`/api/v1/snapshot`; `crates/host-api/src/lib.rs` describes the JSON. `ANIBEAM_HOST_BIND=127.0.0.1:8790`
picks the address by hand, and `0.0.0.0:8790` lets an Android emulator reach it at
`10.0.2.2`. Off the tailnet a phone talks to the host over TLS only, but the emulator's
build (`apps/android/scripts/native.sh` without `--release`, which turns on the `emulator`
feature) reaches `10.0.2.2` in plain HTTP like loopback. A build for a phone never does.

## Where to read next

- `CONTRIBUTING.md`: issues, branch and commit names, the PR flow, and patch notes (`docs/releasing.md` covers releases).
- `apps/desktop/README.md`: sandboxed runs, offscreen captures with `apps/desktop/scripts/shoot.sh`, and
  scripted drives with `apps/desktop/scripts/drive.sh`.
- `apps/android/README.md`: building the Android app, drawing its pages in the JVM, and running it on an emulator.
- `apps/phone/README.md`: building and sideloading the iPhone app.
- `CONTEXT.md`: the vocabulary the code and the docs share.
