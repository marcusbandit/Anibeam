# Applications

User-facing Anibeam shells built on top of `crates/core` (`anibeam-core`):

- [`desktop/`](desktop/) (`anibeam`): Qt 6, QML, and libmpv desktop app for Linux, macOS, and Windows, including OS packaging scripts under `desktop/packaging/`.
- [`android/`](android/): the Android app, Kotlin and Jetpack Compose over a Rust half (`android/rust/`, `anibeam-mobile`, a standalone Cargo workspace) that reaches the core through one JNI door.
- [`phone/`](phone/) (`anibeam-ios`): the iPhone app, Slint and libmpv, plus the `phone/companion/` Tailscale client (standalone Cargo workspace). Until #1174 it rides the Android app's release train and version.
- [`cli/`](cli/) (`anibeam-cli`): terminal interface over `anibeam-core` for scripting, debugging, and headless library operations.

See [ARCHITECTURE.md](../ARCHITECTURE.md) for the full repository map.
