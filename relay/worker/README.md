# Room relay on Cloudflare Workers

The watch together relay (#846) as a Cloudflare Worker in Rust, built with
[workers-rs](https://github.com/cloudflare/workers-rs). It serves the same routes
as the native relay in `relay/server` and drives the same `anibeam-room` state
machine.

| Route | Answer |
|---|---|
| `POST /rooms` `{"episode": EpisodeRef}` | `201 {"code", "host_key"}`, `400` bad body, `411` no `Content-Length`, `413` over 16 KiB, `429` over the limit |
| `GET /rooms/{code}/ws` | WebSocket upgrade, `404` no such room, `426` not an upgrade, `429` over the limit |
| `GET /` | the find page, where a code is typed, `200`; `/?code=...` answers `303` to that room's page, or `400` with the page again when it is not a code |
| `GET /{code}` | the join page, `200`, or `404` with a "Room not found" page, `429` over the limit |
| `GET /health` | `200 ok` |

This crate is its own Cargo workspace, so `cargo test --workspace` at the repo
root never builds it. It only builds for `wasm32-unknown-unknown`.

## How it works

- One SQLite-backed Durable Object per room (`RoomObject`), addressed with
  `id_from_name(code)`. `POST /rooms` draws a code, asks that object to set
  itself up, and draws again when the object answers that it already holds a
  room.
- Sockets use the WebSocket Hibernation API (`accept_websocket_with_tags`,
  `websocket_message`, `websocket_close`, `websocket_error`). An object whose
  sockets are quiet is evicted from memory, and duration is not billed while
  it is.
- Eviction loses memory, so before an event ends everything that changed is in
  storage or on the sockets. Every socket can carry the whole room
  (`serializeAttachment`, 16 KiB, which writes no row and lasts as long as the
  socket does), and a woken object reads the latest of the two. Only a restart
  of the relay itself, which drops every socket, loses what was only carried.
  `anibeam_room::limit` says which change is worth a row:

  | Change | Stored |
  |---|---|
  | The host removed someone, or the room closed | at once, always |
  | Someone new joined, someone left for good, the host role moved | at once |
  | Play, pause, a seek, the episode, who controls it | a second after the last write |
  | A member's status | along with any of the above, by itself once a minute |
  | A member dropped, or came back to their place | carried only |
  | A message that changes nothing | never, and it goes to nobody but its sender |

  A room that has no row left for a change carries it until it has one again.
  A room never refuses anyone for want of rows.
- After a restart of the relay the stored room still names the sockets it had.
  The object sees they are gone, and everyone with a place in the room gets the
  whole 120 s to come back to it, the host too.
- Each socket's `ConnId` is a random 64 bit id in its tag (`c<id>`).
- Timers run on one Durable Object alarm: the host handover 120 s after the host
  drops, the close of a room 10 minutes after it empties (up to 20 when the last
  member's connection dropped without a goodbye), and the 10 s a socket has to
  say hello, set only for one that is still silent after 1.5 s. Opening a socket
  writes nothing. Setting an alarm writes a row, so one is only set when none
  is, or when the new time is sooner. An alarm that fires early finds nothing
  due and sets the next.
- Pings are not served by `setWebSocketAutoResponse`. workers-rs exposes it,
  but an auto-response answers one fixed string with another, and the
  protocol's `ping` carries the client's clock while `pong` carries the
  relay's. Each ping therefore wakes the object and costs one twentieth of a
  request.
- What an address may use is counted without a row, see "Limits" below. Past it
  a request gets `429` before any Durable Object is asked, and a socket is
  closed with `1008`. The app tries to connect again after either, for two
  minutes, once it has been in the room.
- Each socket may send 20 messages a second, member or not; the counts live in
  the object's memory only, which is lost on eviction, and an object is only
  evicted once its sockets are quiet. Messages on a socket the relay has closed
  are not read. After 100 of them on one socket the object stores its room and
  restarts, which ends that connection. The others in the room connect again and
  have their places. A socket that has not said hello within
  10 s gets `proto` and is closed: each socket carries when it opened as a
  second tag (`o<ms>`), every message checks it, and the alarm sweeps sockets
  that never sent anything. The client gets the Close frame
  at 10 s. Under `wrangler dev`, workerd keeps the TCP connection of a
  hibernatable socket that never sent a frame open until the object leaves
  memory, about 10 s later (cloudflare/workerd#7566), so a client that waits
  for its `close` event sees it then. Not yet seen on the deployed relay.
- TODO: the native relay also caps open rooms at 10,000. The Worker has no
  global count; the 32^6 code space and the free plan's daily caps stand in
  for it.

## Free plan numbers this relies on

- 100,000 Durable Object requests a day. Opening a socket, a join page, a room
  creation and each alarm are one request each; incoming WebSocket messages
  count 20 to 1. Outgoing messages are free.
- 13,000 GB-s of Durable Object duration a day. Hibernation keeps quiet rooms
  out of this.
- 100,000 SQLite rows written a day, for every Durable Object in the account
  together: each stored room, each alarm set and each delete is one row.
- 5 million rows read a day and 5 GB stored in total.
- Over any daily cap, further requests of that kind fail until midnight UTC.
  Nothing is billed on the free plan.

## Limits

### A room's rows

A room starts with 500 rows for who is in it and 500 for what plays, and gets
one of each back every two minutes (`anibeam_room::limit::Budget`): 2,440 rows in
a day at full speed. Each alarm is one of the first kind. Statuses stop at 250, so
they never keep a pause from being stored. Four things are written whatever is
left: a removal, the end of the room, the alarm of a room timer, and what only
sockets carried when the last of them closes. A film night of ten people, two
hours, with a change every minute, writes about 160.

### An address, a site and everybody

Two things are counted (`src/meter.rs`). A *door* is a room made, a socket opened
or a join page shown. *Talk* is one for each time an address has a room stored
and one for every 20 messages. Each is counted for the address (IPv6 by its /64),
for the /48 an IPv6 address is in, and for everybody at that Cloudflare location.

| | Always, a minute | At most, a minute | Saved for busy minutes | Comes back |
|---|---|---|---|---|
| Rooms made, address | 3 | 3 | | |
| Doors, address | 2 | 90 | 600 | one in 3 minutes |
| Doors, /48 | 3 | 120 | 900 | one a minute |
| Doors, everybody | 6 | 300 | 2,000 | one a minute |
| Talk, address | 3 | 162 | 2,000 | one a minute |
| Talk, /48 | 6 | 240 | 3,500 | one a minute |
| Talk, everybody | 12 | 720 | 8,000 | two a minute |

The rate limiting bindings count a minute at most. What is saved is kept in the
location's cache (the Cache API), where a use past the first column is paid from
it, under the address as it is and for a day at most. Both are approximate, count
each Cloudflare location apart, and write no rows. The Cache API does nothing on a
`workers.dev` address, so a relay without a custom domain only remembers what is
saved for as long as an isolate lives. A cache that does not answer within half a
second is left out the same way, and nobody is refused for it.

New doors stop when everybody has used what there is. Someone already in a room is
heard all the same while their own address is in its first column.

A binding's `limit` in `wrangler.toml` is the first column, and has to match
`src/meter.rs`. Work out again what they add up to before raising one.

### What outlasts a hibernation

| Limit | Kept in | Rows |
|---|---|---|
| A room's rows, and its changes not stored yet | the stored room, and between two writes the sockets' attachments | none of its own: it rides on the room's row |
| Doors, talk and rooms made | the rate limiting bindings and the location's cache | none |
| 20 messages a second a socket | memory: an object only leaves it after 10 s of quiet, when the second is long over | none |

## Build

    rustup target add wasm32-unknown-unknown
    cargo install worker-build
    worker-build --release

The output lands in `build/` (`build/index.js` plus the wasm). `wrangler` runs
the same build itself through `[build]` in `wrangler.toml`.

## Run locally

    npx wrangler@4.161.0 dev --local --port 8797

No Cloudflare account or login is needed. Point a client at
`http://127.0.0.1:8797`.

## Test

    ./smoke.sh
    SMOKE_QUICK=1 ./smoke.sh
    SMOKE_CLOSE=1 ./smoke.sh

`smoke.sh` starts `wrangler dev` in local mode and runs `smoke.mjs` against it
(node 22 or later, no packages): it makes a room, joins two members, checks
play, seek, ping, the error paths and the join page, restarts the relay to
check the room reloads from storage, waits out the 120 s grace to check the
alarm hands the host role over, and checks the limits and the hello deadline.
Then twenty people behind one address fill two rooms, join again after a drop and
after a restart, and keep one minute busy with downloads and a drag of the seek
bar. Rows are counted from the lines the Worker logs while the `COUNT_ROWS` var is
set, and what is stored is read from wrangler's local database. `SMOKE_QUICK=1`
skips the two minute timer phase. `SMOKE_CLOSE=1` also waits out the 10 minute
close of an empty room and restarts once more to check its storage is gone.

## Deploy

On the free plan, from this directory:

1. `npx wrangler@4.161.0 login` with the Cloudflare account that will own the
   relay.
2. Pick the address. Either keep the default
   `anibeam-rooms.<account>.workers.dev`, or add a custom domain on a zone in
   that account:

       [[routes]]
       pattern = "rooms.example.com"
       custom_domain = true

3. `npx wrangler@4.161.0 deploy`.

The first deploy creates the `RoomObject` class from the `v1` migration and the
rate limiters. Then set the app's `room_relay` default to that address.

The `v2` and `v3` migrations are history: one deploy carried the usage log's
`UsageObject` before it moved to the dev Worker in [`relay/dev`](../dev/), and
`v3` deletes that class and its data.
