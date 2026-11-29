# Dev endpoints on Cloudflare Workers

The project's developer endpoints at `dev.anibeam.app`, a Cloudflare Worker in
Rust built with [workers-rs](https://github.com/cloudflare/workers-rs). Endpoints
only, no pages. It is apart from the rooms relay in `relay/worker` on purpose:
nothing here has to do with rooms, and a room relay someone hosts themselves
never needs it.

| Route | Who | Answer |
|---|---|---|
| `POST /usage` `{"send_id", "usage"}` | anyone | `201` stored, `200` that send id is already stored, `400` not a usage log, `413` over 256 KiB, `429` over 5 a minute per address |
| `GET /usage` `?since=<unix ms>&after=<id>` | owner | `200 {"sends": [{"id", "at", "send_id", "usage"}], "next"}`, oldest first, 100 a page |
| `DELETE /usage?before=<unix ms>` | owner | `200 {"deleted": n}`, `400` without `before` |
| `POST /posters` multipart form | anyone | `201 {"id"}` stored, `400 {"error": code}`, `403 {"error": "origin"}`, `411 {"error": "length"}` no `Content-Length`, `413 {"error": "size"}`, `429 {"error": "rate"}`, `503 {"error": "unavailable"}` no bucket or `{"error": "full"}` |
| `OPTIONS /posters` | anyone | `204` preflight for an allowed origin, `403` for any other |
| `GET /posters` `?status=new\|kept\|rejected&after=<n>` | owner | `200 {"posters": [{"id", "at", "name", "link", "title", "note", "type", "width", "height", "bytes", "status"}], "next"}`, newest first, 50 a page |
| `GET /posters/<id>` | owner | `200` one poster's details, `404` |
| `GET /posters/<id>/image` | owner | `200` the stored image with its content type, `404` |
| `PATCH /posters/<id>` `{"status": "new"\|"kept"\|"rejected"}` | owner | `200 {"id", "status"}`, `400`, `404` |
| `DELETE /posters/<id>` | owner | `200 {"deleted": id}` row and image gone, `404` |
| anything else | | `404` |

"Owner" means `Authorization: Bearer <DEV_READ_TOKEN>`. One check in
`src/auth.rs` guards every route except `POST /usage`, `POST /posters` and
`OPTIONS /posters`: `401` with a wrong or
missing token, `503` while the Worker has no `DEV_READ_TOKEN` secret, so a
deploy that forgot it is closed, never open. A path the Worker does not know is
`404` before the token is looked at.

`since` reads only the sends received after that time; `at` is when the Worker
stored each one. `next` is the `after` for the following page, or null at the
end. The usage sends live in one SQLite-backed Durable Object, `UsageObject`,
one row per send keyed by its random `send_id`, the newest 2000 kept. Nothing
stores the sender's address: the limiter counts it and forgets it.

## Poster submissions

Artists send poster art for invented shows from `https://anibeam.app/art/submit/`,
so nobody needs GitHub to offer one. The form posts `multipart/form-data`:

| Field | Rule | Error code |
|---|---|---|
| `image` | a file, WebP, PNG or JPEG by its magic bytes (the declared type is ignored), at most 8 MiB, portrait, at least 640x960, within 3% of 2:3, read from the file's header (a JPEG's turned by its Exif orientation, as a browser shows it) | `image`, `type`, `size` (413), `dimensions` |
| `name` | 1 to 80 characters, no control characters | `name` |
| `link` | optional, `https://` to a host, at most 300 characters | `link` |
| `title` | optional, at most 80 characters | `title` |
| `note` | optional, at most 500 characters, line breaks allowed and counted once (a form's `\r\n` is stored as `\n`) | `note` |
| `original`, `license` | exactly `yes` and `CC BY 4.0` | `consent` |

A body that is not a form is `400 {"error": "form"}`, and one with no
`Content-Length` (sent chunked) is `411` before it is read; a browser always
sends the length of a form. Fields arrive trimmed and
empty optional ones are stored as null. The answer carries
`Access-Control-Allow-Origin` only for an origin in `ALLOWED_ORIGINS` in
`src/posters.rs` (today just `https://anibeam.app`), with no credentials. A post
whose `Origin` names any other site is `403`, since a plain form post needs no
preflight; a request with no `Origin` (curl, a script) still gets every check.

The image goes to the R2 bucket `anibeam-posters` (binding `POSTERS`) as
`submissions/<id>.<ext>`, the details to one row in `PosterObject`, a second
SQLite-backed Durable Object from the `v2` migration. It is a class of its own
rather than a table in `UsageObject` so the two never share a cap, a prune or a
lock, and deleting one endpoint's data can never touch the other's. The id is 32
random hex characters.

Two limits apply per address. `POSTER_LIMIT` counts every attempt, 5 a minute,
before the body is read. Then `PosterObject` admits 3 stored submissions per
address in 10 minutes; the binding's period can only be 10 or 60 seconds, so
that window is counted in the object's memory and never written to storage.
The object also refuses new ones (`503 full`) while 500 are waiting as `new`.
Nothing stores the sender's address.

Review them with `scripts/dev-endpoint posters`, see
[docs/agents/dev-endpoint.md](../../docs/agents/dev-endpoint.md).

This crate is its own Cargo workspace, so `cargo test --workspace` at the repo
root never builds it.

## Reading it

Use `scripts/dev-endpoint` from the repo root, not curl by hand:

    scripts/dev-endpoint usage list
    scripts/dev-endpoint usage pull
    scripts/dev-endpoint usage summary
    scripts/dev-endpoint posters list
    scripts/dev-endpoint posters pull
    scripts/dev-endpoint posters add <id>

Every command, and how to add an endpoint, is in
[docs/agents/dev-endpoint.md](../../docs/agents/dev-endpoint.md).

## Build and test

    rustup target add wasm32-unknown-unknown
    cargo install worker-build
    cargo test
    ./smoke.sh

`cargo test` runs the unit tests on the host: the send check, the token check,
the public routes, the query numbers, and for posters every field check, the
PNG, JPEG and WebP header parsers, the Exif orientation, the shape rule, the origin rule, the owner
paths and the ten minute window. `smoke.sh` starts `wrangler dev` in local mode
(R2 and the Durable Objects are wrangler's local stand-ins) with a token made
for the run and drives it: the send rules, the token gate, 404s, `since`,
`DELETE`, the limit, every poster refusal (the 411 for a chunked body among
them), a CRLF note and an Exif-turned JPEG, both poster limits, the owner's
poster routes, and then `scripts/dev-endpoint` itself (usage list, pull,
summary, prune; posters list, pull, keep, reject, delete, and `add` into a copy
of the site's credits through `ANIBEAM_SITE_DIR`). Nothing leaves the machine
and the real `site/` is never written. Needs node 22 or later, python 3, and
`cwebp` or `magick` for the `posters add` checks (skipped without either).

## Deploy

On the free plan, from this directory, logged in with the Cloudflare account
that owns `anibeam.app`:

1. Once, before the first deploy that has posters, make the bucket:
   `npx wrangler@4.161.0 r2 bucket create anibeam-posters`. A deploy without
   it fails; a Worker whose binding is missing answers `POST /posters` with
   `503`.
2. `npx wrangler@4.161.0 deploy`. The first deploy creates the Worker, the
   `UsageObject` class from the `v1` migration, the `PosterObject` class from
   `v2`, the `USAGE_LIMIT` and `POSTER_LIMIT` limiters, and the custom domain
   `dev.anibeam.app` from `wrangler.toml`.
3. Give it a read token, if it has none yet. The token is never in the repo or in
   `wrangler.toml`. From the repo root:

       scripts/dev-endpoint token new
       scripts/dev-endpoint token show | (cd relay/dev && npx wrangler@4.161.0 secret put DEV_READ_TOKEN)

   `token new` makes a random 64 character token and keeps it in the keyring
   (`secret-tool`, service `anibeam-dev`, account `read-token`).
4. Check it: `scripts/dev-endpoint usage list` and
   `scripts/dev-endpoint posters list` answer with nothing (or what came in so
   far), not an error.

To change the token, run `token new --force` and step 3 again.
