# Relays and the dev Worker

Both relay implementations drive the same I/O-free room state machine in [`crates/room`](../crates/room/) and expose identical HTTP/WebSocket routes:

- [`server/`](server/) (`anibeam-relay`): self-hosted native Rust relay binary (part of the root Cargo workspace; also used in-process by `crates/core` integration tests).
- [`worker/`](worker/) (`anibeam-rooms-worker`): Cloudflare Worker WASM relay powering `rooms.anibeam.app` (standalone Cargo workspace targeting `wasm32-unknown-unknown`).

One more Worker sits here because it deploys the same way, though it has nothing to do with rooms:

- [`dev/`](dev/) (`anibeam-dev-worker`): the developer endpoints at `dev.anibeam.app`, endpoints only and no pages. `POST /usage` takes the usage log sends; every other route needs the owner's token. Standalone Cargo workspace targeting `wasm32-unknown-unknown`. Reading it: [docs/agents/dev-endpoint.md](../docs/agents/dev-endpoint.md).

## Running your own

    cargo build --release -p anibeam-relay
    target/release/anibeam-relay --listen 0.0.0.0:8795

A connection that has not sent a whole request within 10 seconds is closed. One address holds at most 64 connections at a time (an IPv6 address counts by its /64), and the relay at most 900 in all, which leaves some of the usual 1,024 open files free. A connection past either is closed without an answer.

| Option | Default | |
|---|---|---|
| `--listen` | `127.0.0.1:8795` | the address and port |
| `--per-address` | `64` | connections one address may hold, `0` for no limit |
| `--connections` | `900` | connections in all, `0` for no limit; raise `ulimit -n` along with it |

Behind a reverse proxy every connection comes from the proxy's address, so run it with `--per-address 0`, listen on `127.0.0.1` only, and set the limit per address in the proxy. The relay does not read `X-Forwarded-For`, so its limits a minute (10 new rooms, 30 sockets, 60 join pages) count for everyone behind the proxy together.
