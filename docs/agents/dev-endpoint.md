# Dev endpoints (dev.anibeam.app)

`dev.anibeam.app` is the project's own Cloudflare Worker for developer endpoints, built from
`relay/dev/` (Worker name `anibeam-dev`). It has no pages. It has two endpoints: `/usage`, where
an app's usage log arrives when its owner presses send (#1532), and `/posters`, where artists send
poster art for invented shows from `https://anibeam.app/art/submit/`. More endpoints will join
them at `/<thing>`.

Only `POST /usage`, `POST /posters` and its `OPTIONS` preflight are public. Every other route needs
`Authorization: Bearer <token>`, where the token is the Worker's `DEV_READ_TOKEN` secret. Unknown paths answer 404. The route table and
status codes are in [relay/dev/README.md](../../relay/dev/README.md).

## The rule for agents

- Read, pull and summarise the sends freely. They hold counts only: calls, pages and errors per
  day, no paths, titles, names or accounts.
- Never send a user's usage log (`anibeam-cli usage send --yes`, or a POST to `/usage` by any
  other means) without the owner's explicit yes in that conversation, after showing them the
  file. A yes from an earlier conversation does not count. See "Usage log" in
  [AGENTS.md](../../AGENTS.md).
- Never print the token into a chat, an issue, a PR or a log. `token show` is for piping only.
- Prune only when the owner asks for it. Pull first, so nothing is lost.
- Never commit pulled sends to the repo. They live under `~/.local/share/anibeam/usage-sends/`.
- List and pull poster submissions freely. `keep`, `reject`, `add` and `delete` are the owner's
  review: run them only when the owner says which submission. Pulled submissions live under
  `~/.local/share/anibeam/poster-submissions/` and never go in the repo; `posters pull` refuses a
  folder inside it. Only `posters add` writes to the repo, and only the one poster and its credit.

## The token

Read in this order:

1. `ANIBEAM_DEV_TOKEN` in the environment.
2. The keyring: `secret-tool lookup service anibeam-dev account read-token`.

When neither has it, every command that talks to the Worker stops with a message saying where to
put it. To store a token you were given, `dev-endpoint token set` and paste it, then Ctrl-D. To
make a fresh one and put it on the Worker, see Deploy in [relay/dev/README.md](../../relay/dev/README.md).

## scripts/dev-endpoint

Installed, it is `dev-endpoint` on `PATH` with tab completion (see "Installing" below). Otherwise run
`scripts/dev-endpoint` from the repo root. Every level takes `--help`.

    dev-endpoint usage list [--since DATE]
    dev-endpoint usage pull [DIR]
    dev-endpoint usage summary [DIR] [--top N]
    dev-endpoint usage prune --before DATE
    dev-endpoint posters list [--status new|kept|rejected]
    dev-endpoint posters pull [DIR] [--status S]
    dev-endpoint posters keep ID...
    dev-endpoint posters reject ID... | --all
    dev-endpoint posters delete ID
    dev-endpoint posters add ID [--slug SLUG]
    dev-endpoint token new [--force] | set | show

Global flags go before the group: `--endpoint URL` (or `ANIBEAM_DEV_ENDPOINT`) talks to another
Worker, such as a local `wrangler dev`; `--no-keyring` never reads the keyring. A DATE is
`2026-11-01`, `2026-11-01T12:00` (UTC) or unix milliseconds.

### usage list

One line per send on the Worker: when it arrived (UTC), app version, platform, days it covers,
total events, send id.

    $ dev-endpoint usage list
    2026-11-20 09:14:03Z  2.6.0                    desktop   12 days     348 events  0f3c9a1e5b7d42c8a6e1f09b3d5c7a21
    2026-11-26 18:40:51Z  2.6.0-nightly.20261126   desktop    3 days      97 events  7d21b6c4e8f0a3955b1c2d4e6f8a0b13

    $ dev-endpoint usage list --since 2026-11-25

### usage pull

Saves every send that arrived since the last pull, one JSON file each, named
`<received>-<send id>.json`, into `${XDG_DATA_HOME:-~/.local/share}/anibeam/usage-sends/` or the
folder given. The newest send's time goes in `.last-pull` in that folder, so the next pull fetches
only what is new. Run it before `summary`.

    $ dev-endpoint usage pull
    2 new sends saved to ~/.local/share/anibeam/usage-sends
    $ dev-endpoint usage pull
    no new sends since 2026-11-26 18:40:51Z

### usage summary

Sums every pulled send in the folder, largest first: versions, calls, pages and errors. It reads
local files only, so it works offline.

    $ dev-endpoint usage summary --top 3
    2 sends in ~/.local/share/anibeam/usage-sends

    versions (top 3 of 2)
      2.6.0 desktop                   1
      2.6.0-nightly.20261126 desktop  1

    calls (top 3 of 41)
      GetSeries       120
      ListSeries       88
      Scan             17

    pages (top 3 of 9)
      library         54
      show            40
      settings-about   3

    errors (top 3 of 2)
      Scan:NotFound    2
      SendUsage:Net    1

### usage prune

Deletes the sends that arrived before a date, on the Worker. Pulled files stay. Nothing else
drops a send: the Worker stores 300 a day, holds 2000, and then refuses new ones. From 1600 on,
`usage list` and `usage pull` say so on stderr. Tell the owner, who decides on the prune.

    $ dev-endpoint usage prune --before 2026-11-01
    14 sends received before 2026-11-01 00:00:00Z deleted

### posters list

One line per submission, newest first: when it arrived (UTC), status, pixels, type, file size,
id, credit name and title. An ID anywhere below may be the full 32 characters or at least 4 of its
start, as long as only one submission matches.

    $ dev-endpoint posters list
    2026-11-28 21:04:12Z  new      1000x1500 webp  812 KB  3f9a0c1e5b7d42c8a6e1f09b3d5c7a21  Alex Example  "Lanterns Over Kesa"
    2026-11-27 08:30:55Z  kept       640x960 png    1.2 MB  7d21b6c4e8f0a3955b1c2d4e6f8a0b13  Sam Sample

### posters pull

Saves each submission's image as `<id>.<ext>` (ones already there are skipped) and merges the
details into `posters.json`, in `${XDG_DATA_HOME:-~/.local/share}/anibeam/poster-submissions/`
or the folder given. The file holds every submission any pull has saved, one entry per id,
newest first: a pull adds the new ones and updates the ones it read again, so `--status kept`
leaves the rest as the last pull saw them, and a submission deleted on the Worker stays. Look at
them there before deciding.

    $ dev-endpoint posters pull
    2 new images saved, details of 2 submissions in ~/.local/share/anibeam/poster-submissions/posters.json

### posters keep, reject, delete

`keep` and `reject` set the status and change nothing else. Both take several ids, and
`reject --all` rejects every submission that is still `new`. `delete` removes the details and the
image from the Worker; pulled files stay. Keeping or rejecting makes room: the Worker refuses new
submissions while 500 wait as `new`, and from one address while 20 of its own do. It also stores 60
a day at most.

### posters add

Puts a submission on the site: downloads it, crops it to 2:3 around the centre, saves it as a
640x960 WebP at `site/img/posters/<slug>.webp` (with `cwebp`, else `magick`; a JPEG always goes
through `magick -auto-orient`, so it comes out the way its Exif orientation shows it), adds its credit to
the end of `site/img/posters/credits.json` under `artists`, then marks it kept. The slug is the
show title in kebab case, else the credit name and the first 6 characters of the id; `--slug`
picks another. It never overwrites a poster or a credit, and refuses a rejected submission. The
repo root comes from `git rev-parse --show-toplevel`; `ANIBEAM_SITE_DIR` points it at another site
folder, which is how the smoke test runs it.

    $ dev-endpoint posters add 3f9a0c1e
    site/img/posters/lanterns-over-kesa.webp and its credit added; 3f9a0c1e5b7d42c8a6e1f09b3d5c7a21 is now kept

The credit it writes, `url` only when the artist gave a link:

    "lanterns-over-kesa": {
      "by": "Alex Example",
      "work": "Lanterns Over Kesa",
      "license": "CC BY 4.0",
      "url": "https://alex.example.com/art",
      "submitted": "2026-11-28"
    }

Commit the two files on a branch and open a PR as usual.

## Installing

Link the script and its completions from the checkout you keep (the main one, not a worktree that
gets removed after a merge):

    ln -sfn "$PWD/scripts/dev-endpoint" ~/.local/bin/dev-endpoint
    ln -sfn "$PWD/scripts/completions/_dev-endpoint" ~/.local/share/zsh/site-functions/_dev-endpoint
    ln -sfn "$PWD/scripts/completions/dev-endpoint.bash" ~/.local/share/bash-completion/completions/dev-endpoint

`zsh -i -c 'print -r -- ${(ok)_comps[(I)dev-endpoint]}'` prints `dev-endpoint` once zsh sees it.

## Adding an endpoint

In `relay/dev/`:

1. Write `src/<thing>.rs` with `pub async fn route(req: Request, env: &Env) -> Result<Response>`
   that matches on the method and answers 405 for the rest. Storage is a SQLite-backed Durable
   Object, as `UsageObject` in `src/usage.rs`.
2. In `src/lib.rs`: `mod <thing>;`, add `"/<thing>"` to `OWNER`, and an arm in `owner_route`.
   Paths with an id in them get a check in `known()`, as `posters::target` does. That is all it
   takes to put it behind the token. Never check the token in the module itself.
3. Only if strangers must call it (as apps post `/usage`), widen `public()` for that one method
   and path, give it a rate limiter in `wrangler.toml` (a new `namespace_id`; 8461 to 8467 are
   the rooms Worker's, 8471 is usage, 8472 is posters, 8473 and 8474 are what reaches an object
   from everybody and from one address, which `has_room` counts), and check size and shape before
   touching storage. Answer `411` to a body with no length before reading it (`declared_length`).
   A limiter's period is 10 or 60 seconds only; count a longer window with `Senders` in
   `src/senders.rs`, which stores a hash that expires and never the address.
4. A new Durable Object class gets a binding and a new `[[migrations]]` tag in `wrangler.toml`.
   Never edit an old tag.
5. Unit tests in the module for anything pure, a phase in `smoke.mjs`, and a subcommand in
   `scripts/dev-endpoint` with both completions (`scripts/completions/_dev-endpoint` and
   `scripts/completions/dev-endpoint.bash`) in the same change.
6. Update the route table in `relay/dev/README.md` and this file.

Then `cargo test`, `cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings` and
`./smoke.sh` in `relay/dev`, each through `buildq --local --`. Deploying is the owner's call:
`npx wrangler@4.161.0 deploy` in `relay/dev`.
