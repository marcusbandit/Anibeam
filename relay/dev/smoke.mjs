// Drives a running dev Worker over HTTP and checks it behaves as its README says.
// Node 22 or later (built-in fetch), no packages.
//
//   SMOKE_DEV_TOKEN=<token> node smoke.mjs <base-url> [phase]
//
// The first phase, `routes`, checks that a usage log send is stored once per send id, that a bad or
// oversized one is refused, that every route but POST /usage needs the token
// and an unknown path is 404, that ?since= reads only newer sends, that
// DELETE ?before= prunes, and that the 6th send in a minute gets 429. It leaves
// exactly one send behind (calls.Scan 4) for smoke.sh's script checks.
//
// Then poster submissions: the CORS preflight and origin rule, every field and
// image check, the type taken from the bytes, the 411 for a body with no length,
// the 413 over 8 MiB, a note sent with CRLF breaks, a JPEG turned by Exif, both limits
// (attempts a minute, stored per ten minutes), and the owner's list, read,
// image, status and delete. Each check posts from its own documentation
// address, so the per-address limits never mix. It leaves three submissions
// behind for smoke.sh's script checks: a kept PNG with a title, a JPEG, and a
// PNG with no title.
//
// The others are about the limits that last longer than a minute. smoke.sh
// restarts the Worker between them and ages or copies rows in its local storage,
// so nothing waits for hours:
//
//   seed     a send and posters to count from, and pages of the largest logs
//   everybody  a day and an inbox that took what they take from everybody refuse
//            the next, and the owner's routes go on
//   counted  after a restart each address is still held to what it stored
//   full     a store with no room refuses sends and drops none

import { crc32, deflateSync } from "node:zlib";

const base = (process.argv[2] ?? "http://127.0.0.1:8796").replace(/\/$/, "");
const phase = process.argv[3] ?? "routes";
const token = process.env.SMOKE_DEV_TOKEN ?? "";

let failures = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures++;
}

const usageLog = (scans) => ({
  format: 1,
  app_version: "0.0.0-smoke",
  platform: "desktop",
  os: "linux",
  days: { "2026-11-27": { calls: { Scan: scans }, pages: { library: 1 }, errors: {} } },
});

function hexId() {
  return [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, "0")).join("");
}

async function call(method, path, { auth, body, ip } = {}) {
  const headers = {};
  if (ip !== undefined) headers["cf-connecting-ip"] = ip;
  if (auth !== undefined) headers.authorization = `Bearer ${auth}`;
  if (body !== undefined) headers["content-type"] = "application/json";
  const res = await fetch(`${base}${path}`, {
    method,
    headers,
    body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body),
  });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {}
  return { status: res.status, text, json };
}

const send = (body, ip) => call("POST", "/usage", { body, ip }).then((r) => r.status);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

/** An address of its own for each `n`: limits count an IPv6 address by its /64. */
const network = (n) => `2001:db8:0:${n.toString(16)}::1`;

const SITE = "https://anibeam.app";

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, "latin1");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])) >>> 0);
  return Buffer.concat([head, data, crc]);
}

// A real, viewable PNG: w by h, one flat colour.
function png(w, h, pad = 0) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr.set([8, 2, 0, 0, 0], 8);
  const row = Buffer.alloc(1 + w * 3);
  for (let x = 0; x < w; x++) row.set([40, 90, 140], 1 + x * 3);
  const raw = Buffer.concat(Array.from({ length: h }, () => row));
  const parts = [
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
  ];
  if (pad) parts.push(chunk("tEXt", Buffer.alloc(pad, 0x61)));
  parts.push(chunk("IEND", Buffer.alloc(0)));
  return Buffer.concat(parts);
}

// Header-only WebP (VP8X) and JPEG (SOF0): enough for the Worker's size check.
function webp(w, h) {
  const b = Buffer.alloc(30);
  b.write("RIFF", 0, "latin1");
  b.writeUInt32LE(22, 4);
  b.write("WEBPVP8X", 8, "latin1");
  b.writeUInt32LE(10, 16);
  b.writeUIntLE(w - 1, 24, 3);
  b.writeUIntLE(h - 1, 27, 3);
  return b;
}

function jpeg(w, h) {
  const b = Buffer.from([0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 0x08, 0, 0, 0, 0, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xff, 0xd9]);
  b.writeUInt16BE(h, 7);
  b.writeUInt16BE(w, 9);
  return b;
}

// The same JPEG header with an APP1 Exif segment first: big endian TIFF, IFD0 holding only
// the orientation tag.
function jpegTurned(w, h, orientation) {
  const tiff = Buffer.alloc(26);
  tiff.write("MM\0*", 0, "latin1");
  tiff.writeUInt32BE(8, 4);
  tiff.writeUInt16BE(1, 8);
  tiff.writeUInt16BE(0x0112, 10);
  tiff.writeUInt16BE(3, 12);
  tiff.writeUInt32BE(1, 14);
  tiff.writeUInt16BE(orientation, 18);
  const app1 = Buffer.concat([Buffer.from([0xff, 0xe1, 0, 0]), Buffer.from("Exif\0\0", "latin1"), tiff]);
  app1.writeUInt16BE(app1.length - 2, 2);
  const frame = jpeg(w, h);
  return Buffer.concat([frame.subarray(0, 2), app1, frame.subarray(2)]);
}

const good = { name: "Alex Example", original: "yes", license: "CC BY 4.0" };

function poster(image, fields = good, { type = "image/png", file = "poster.png" } = {}) {
  const form = new FormData();
  for (const [k, v] of Object.entries(fields)) form.append(k, v);
  if (image) form.append("image", new Blob([image], { type }), file);
  return form;
}

async function submit(ip, body, { origin = SITE, headers = {} } = {}) {
  const h = { "cf-connecting-ip": ip, ...headers };
  if (origin) h.origin = origin;
  const res = await fetch(`${base}/posters`, { method: "POST", headers: h, body });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {}
  return { status: res.status, json, cors: res.headers.get("access-control-allow-origin") };
}

let ipN = 0;
const freshIp = () => `198.51.100.${++ipN}`;

async function routes() {
  // Sends: two a minute from one address and three from everybody reach the store
  await nextMinute();
  const first = hexId();
  const second = hexId();
  check((await send({ send_id: first, usage: usageLog(2) })) === 201, "a usage log send is stored");
  check((await send({ send_id: first, usage: usageLog(2) })) === 200, "the same send id twice is one send");
  await wait(20);
  check((await send({ send_id: second, usage: usageLog(4) }, network(2))) === 201, "a send from another address is stored");
  check((await send("not json")) === 400, "a body that is not JSON is refused");
  {
    const stream = new Response(JSON.stringify({ send_id: hexId(), usage: usageLog(1) })).body;
    const res = await fetch(`${base}/usage`, {
      method: "POST",
      headers: { "content-type": "application/json", "cf-connecting-ip": network(1) },
      body: stream,
      duplex: "half",
    });
    check(res.status === 411, `a send with no length is 411 (${res.status})`);
    const calls = Object.fromEntries(Array.from({ length: 601 }, (_, i) => [`Call${i}`, 1]));
    const wide = { ...usageLog(1), days: { "2026-11-27": { calls } } };
    check((await send({ send_id: hexId(), usage: wide }, network(1))) === 400, "a log with more calls than any app has is refused");
  }
  const big = { send_id: hexId(), usage: { ...usageLog(1), days: { pad: "x".repeat(300 * 1024) } } };
  check((await send(big)) === 413, "a send over 256 KiB is refused");

  // The owner's routes and the gate in front of them
  check((await call("GET", "/usage")).status === 401, "reading without the token is refused");
  check((await call("GET", "/usage", { auth: "wrong" })).status === 401, "reading with the wrong token is refused");
  check((await call("DELETE", "/usage?before=9999999999999")).status === 401, "pruning without the token is refused");
  check((await call("PUT", "/usage", { auth: token })).status === 405, "another method on /usage is 405");
  check((await call("GET", "/nothing", { auth: token })).status === 404, "an unknown path is 404 with the token");
  check((await call("POST", "/nothing")).status === 404, "an unknown path is 404 without it");
  check((await call("GET", "/")).status === 404, "there is no page at /");
  check((await call("GET", "/usage?since=soon", { auth: token })).status === 400, "a since that is not a number is 400");
  check((await call("DELETE", "/usage", { auth: token })).status === 400, "a prune without before is 400");

  const all = await call("GET", "/usage", { auth: token });
  const sends = all.json?.sends ?? [];
  const a = sends.find((s) => s.send_id === first);
  const b = sends.find((s) => s.send_id === second);
  check(all.status === 200 && sends.length === 2 && a && b, `the owner reads both sends back (got ${all.status}, ${sends.length})`);
  check(a && a.usage.days["2026-11-27"].calls.Scan === 2, "with their counts");
  check(all.json && all.json.next === null, "and next is null at the end");

  if (a && b) {
    const newer = await call("GET", `/usage?since=${a.at}`, { auth: token });
    const ids = (newer.json?.sends ?? []).map((s) => s.send_id);
    check(ids.length === 1 && ids[0] === second, `since=<first's time> reads only the second (${ids.length})`);

    const pruned = await call("DELETE", `/usage?before=${b.at}`, { auth: token });
    check(pruned.status === 200 && pruned.json?.deleted === 1, `before=<second's time> prunes the first (${pruned.text})`);
    const left = await call("GET", "/usage", { auth: token });
    check(left.json?.sends?.length === 1 && left.json.sends[0].send_id === second, "the second is still there");
  }

  const statuses = [];
  for (let i = 0; i < 6; i++) statuses.push(await send({ send_id: hexId(), usage: usageLog(1) }));
  check(statuses.every((s) => s === 429), `more sends in the same minute get 429 (${statuses.join(" ")})`);

  // Poster submissions

  // The preflight and the origin rule
  {
    const res = await fetch(`${base}/posters`, {
      method: "OPTIONS",
      headers: { origin: SITE, "access-control-request-method": "POST" },
    });
    check(
      res.status === 204 &&
        res.headers.get("access-control-allow-origin") === SITE &&
        (res.headers.get("access-control-allow-methods") ?? "").includes("POST"),
      `the preflight from ${SITE} is answered (${res.status})`,
    );
    const other = await fetch(`${base}/posters`, {
      method: "OPTIONS",
      headers: { origin: "https://other.example.com", "access-control-request-method": "POST" },
    });
    check(other.status === 403 && !other.headers.get("access-control-allow-origin"), "a preflight from another origin is refused");
    const r = await submit(freshIp(), poster(png(640, 960)), { origin: "https://other.example.com" });
    check(r.status === 403 && r.json?.error === "origin" && !r.cors, "a post from another origin is refused");
  }

  // Every refusal, each from its own address
  const refusals = [
    ["no image", poster(null), 400, "image"],
    ["a GIF", poster(Buffer.from("GIF89a\x80\x02\xc0\x03\x00\x00", "latin1"), good, { type: "image/png" }), 400, "type"],
    ["a landscape PNG", poster(png(960, 640)), 400, "dimensions"],
    ["a PNG under 640x960", poster(png(600, 900)), 400, "dimensions"],
    ["a PNG far from 2:3", poster(png(640, 1100)), 400, "dimensions"],
    ["no name", poster(png(640, 960), { original: "yes", license: "CC BY 4.0" }), 400, "name"],
    ["an 81 character name", poster(png(640, 960), { ...good, name: "x".repeat(81) }), 400, "name"],
    ["an http link", poster(png(640, 960), { ...good, link: "http://example.com/" }), 400, "link"],
    ["an 81 character title", poster(png(640, 960), { ...good, title: "t".repeat(81) }), 400, "title"],
    ["a 501 character note", poster(png(640, 960), { ...good, note: "n".repeat(501) }), 400, "note"],
    ["no consent", poster(png(640, 960), { name: "Alex Example" }), 400, "consent"],
    ["another license", poster(png(640, 960), { ...good, license: "CC BY-SA 4.0" }), 400, "consent"],
    ["an image over 8 MiB", poster(png(640, 960, 8 * 1024 * 1024)), 413, "size"],
    ["a body over 8 MiB and a bit", poster(png(640, 960, 9 * 1024 * 1024)), 413, "size"],
  ];
  for (const [what, body, status, code] of refusals) {
    const r = await submit(freshIp(), body);
    check(r.status === status && r.json?.error === code && r.cors === SITE, `${what} is ${status} ${code} (${r.status} ${r.json?.error})`);
  }
  {
    const r = await submit(freshIp(), JSON.stringify(good), { headers: { "content-type": "application/json" } });
    check(r.status === 400 && r.json?.error === "form", `a body that is not a form is 400 form (${r.status})`);
  }
  {
    // A streamed body goes chunked, with no Content-Length
    const form = new Response(poster(png(640, 960)));
    const res = await fetch(`${base}/posters`, {
      method: "POST",
      headers: { origin: SITE, "cf-connecting-ip": freshIp(), "content-type": form.headers.get("content-type") },
      body: form.body,
      duplex: "half",
    });
    const json = await res.json().catch(() => null);
    check(res.status === 411 && json?.error === "length" && res.headers.get("access-control-allow-origin") === SITE, `a body with no length is 411 length (${res.status} ${json?.error})`);
  }

  // Attempts: five a minute per address, counted whatever the body
  {
    const ip = freshIp();
    const statuses = [];
    for (let i = 0; i < 6; i++) statuses.push((await submit(ip, poster(null))).status);
    check(statuses.slice(0, 5).every((s) => s === 400) && statuses[5] === 429, `the 6th attempt in a minute is 429 (${statuses.join(" ")})`);
  }

  // Stored: three per address in ten minutes
  const sent = png(640, 960);
  const stored = await submit("203.0.113.7", poster(sent, { ...good, link: "https://alex.example.com/art", title: "Lanterns Over Kesa", note: "Painted in Krita." }, { type: "image/jpeg", file: "lying.jpg" }));
  check(stored.status === 201 && /^[0-9a-f]{32}$/.test(stored.json?.id ?? "") && stored.cors === SITE, `a poster is stored (${stored.status} ${JSON.stringify(stored.json)})`);
  await wait(5);
  const noConsent = await submit("203.0.113.7", poster(webp(2000, 3000), { name: "Sam Sample" }, { type: "image/webp", file: "b.webp" }), { origin: null });
  await wait(5);
  const jpegSent = await submit("203.0.113.7", poster(jpeg(1000, 1500), { ...good, name: "Rin Placeholder" }, { type: "image/jpeg", file: "c.jpg" }));
  check(noConsent.status === 400 && noConsent.json?.error === "consent", "a post with no Origin still gets every check");
  await nextMinute();
  const webpSent = await submit("203.0.113.7", poster(webp(2000, 3000), { ...good, name: "Sam Sample" }, { type: "image/webp", file: "b.webp" }), { origin: null });
  check(jpegSent.status === 201 && webpSent.status === 201 && webpSent.cors === null, `WebP and JPEG posters are stored too (${jpegSent.status} ${webpSent.status})`);
  const tooMany = await submit("203.0.113.7", poster(png(640, 960)));
  check(tooMany.status === 429 && tooMany.json?.error === "rate", `a 4th stored from one address in ten minutes is 429 (${tooMany.status})`);
  await wait(5);
  const elsewhere = await submit("203.0.113.8", poster(png(640, 960), { ...good, name: "Jo Elsewhere" }));
  check(elsewhere.status === 201, `another address may still send (${elsewhere.status})`);

  // The owner's side
  check((await call("GET", "/posters")).status === 401, "listing posters without the token is refused");
  check((await call("GET", `/posters/${stored.json?.id}/image`)).status === 401, "an image without the token is refused");
  check((await call("GET", "/posters/abc", { auth: token })).status === 404, "a poster path without an id is 404");
  check((await call("PUT", "/posters", { auth: token })).status === 405, "another method on /posters is 405");
  check((await call("GET", "/posters?status=lost", { auth: token })).status === 400, "an unknown status filter is 400");

  const listed = await call("GET", "/posters", { auth: token });
  const rows = listed.json?.posters ?? [];
  check(listed.status === 200 && rows.length === 4 && listed.json.next === null, `the owner lists four posters (${listed.status}, ${rows.length})`);
  check(rows.length === 4 && rows.every((r, i) => i === 0 || rows[i - 1].at >= r.at), "newest first");
  check(!/198\.51\.100|203\.0\.113/.test(listed.text) && rows.every((r) => !("seq" in r)), "no address and no internal order in the list");
  const one = rows.find((r) => r.id === stored.json?.id);
  check(
    one &&
      one.type === "image/png" &&
      one.width === 640 &&
      one.height === 960 &&
      one.bytes === sent.length &&
      one.status === "new" &&
      one.link === "https://alex.example.com/art" &&
      one.title === "Lanterns Over Kesa" &&
      one.note === "Painted in Krita.",
    "a PNG sent as image/jpeg is stored as image/png, with every detail",
  );
  const plain = rows.find((r) => r.name === "Sam Sample");
  check(plain && plain.link === null && plain.title === null && plain.note === null && plain.type === "image/webp", "the optional fields are null when not given");

  if (one) {
    const res = await fetch(`${base}/posters/${one.id}/image`, { headers: { authorization: `Bearer ${token}` } });
    const back = Buffer.from(await res.arrayBuffer());
    check(res.status === 200 && res.headers.get("content-type") === "image/png" && back.equals(sent), "the image comes back byte for byte as image/png");
    const got = await call("GET", `/posters/${one.id}`, { auth: token });
    check(got.status === 200 && got.json?.name === "Alex Example", "one poster's details read back");
    const kept = await call("PATCH", `/posters/${one.id}`, { auth: token, body: { status: "kept" } });
    check(kept.status === 200 && kept.json?.status === "kept", `PATCH sets the status (${kept.text})`);
    check((await call("PATCH", `/posters/${one.id}`, { auth: token, body: { status: "lost" } })).status === 400, "an unknown status is 400");
    check((await call("PATCH", `/posters/${"0".repeat(32)}`, { auth: token, body: { status: "kept" } })).status === 404, "PATCH on an unknown id is 404");
    const keptOnly = await call("GET", "/posters?status=kept", { auth: token });
    check(keptOnly.json?.posters?.length === 1 && keptOnly.json.posters[0].id === one.id, "status=kept lists only that one");
  }
  const gone = rows.find((r) => r.name === "Sam Sample");
  if (gone) {
    const del = await call("DELETE", `/posters/${gone.id}`, { auth: token });
    check(del.status === 200 && del.json?.deleted === gone.id, `DELETE removes a poster (${del.text})`);
    check((await call("GET", `/posters/${gone.id}`, { auth: token })).status === 404, "its details are gone");
    check((await call("GET", `/posters/${gone.id}/image`, { auth: token })).status === 404, "and its image");
    check((await call("DELETE", `/posters/${gone.id}`, { auth: token })).status === 404, "a second DELETE is 404");
  }

  // A note typed with line breaks, as a browser sends it (CRLF), and a JPEG stored landscape
  // that its Exif orientation turns portrait. Removed again, so smoke.sh sees the three above.
  {
    await nextMinute();
    const typed = `${"n".repeat(48)}\n`.repeat(10) + "n".repeat(5);
    const sentNote = typed.replaceAll("\n", "\r\n");
    const r = await submit("203.0.113.9", poster(jpegTurned(1500, 1000, 6), { ...good, name: "Kai Lines", note: sentNote }, { type: "image/jpeg", file: "turned.jpg" }));
    check(r.status === 201, `a 495 character note sent with CRLF breaks is stored (${r.status} ${r.json?.error ?? ""})`);
    if (r.status === 201) {
      const got = await call("GET", `/posters/${r.json.id}`, { auth: token });
      check(got.json?.note === typed, "with plain line breaks");
      check(got.json?.width === 1000 && got.json?.height === 1500, `a JPEG turned by Exif is stored at its shown size (${got.json?.width}x${got.json?.height})`);
      check((await call("DELETE", `/posters/${r.json.id}`, { auth: token })).status === 200, "and removed again");
    }
    const sideways = await submit("203.0.113.10", poster(jpegTurned(1000, 1500, 8), good, { type: "image/jpeg", file: "sideways.jpg" }));
    check(sideways.status === 400 && sideways.json?.error === "dimensions", `a portrait frame its Exif turns landscape is refused (${sideways.status} ${sideways.json?.error})`);
  }
}

// The longer limits

function smallPoster(name) {
  return poster(webp(2000, 3000), { ...good, name }, { type: "image/webp", file: "b.webp" });
}

/** A log near the largest a send may be, in the shape the app writes. */
function largestLog() {
  const pages = Object.fromEntries(Array.from({ length: 600 }, (_, i) => [`page-${i}-`.padEnd(64, "x"), 1]));
  const days = {};
  for (let i = 1; i <= 6; i++) days[`2026-11-0${i}`] = { pages };
  return { ...usageLog(1), days };
}

/** Waits until the limits a minute have started over. */
const nextMinute = () => new Promise((r) => setTimeout(r, 60_500 - (Date.now() % 60_000)));

async function seed() {
  await nextMinute();
  check((await send({ send_id: hexId(), usage: usageLog(1) }, network(10))) === 201, "a send to count from is stored");
  const usage = largestLog();
  check((await send({ send_id: hexId(), usage }, network(20))) === 201, `a log of ${JSON.stringify(usage).length} bytes is stored`);

  check((await submit(network(30), smallPoster("Held Example"))).status === 201, "a poster to count from is stored");
  const three = [];
  for (let i = 0; i < 3; i++) {
    if (i === 2) await nextMinute();
    three.push((await submit(network(31), smallPoster(`Window Example ${i}`))).status);
  }
  check(three.every((s) => s === 201), `three posters from another address are stored (${three.join(" ")})`);
}

/** The largest log is stored twenty times by now, nineteen of them copied by smoke.sh. */
async function pages() {
  const size = JSON.stringify(largestLog()).length;
  const read = [];
  let after = 0;
  let largest = 0;
  let count = 0;
  while (after !== null) {
    const page = await call("GET", `/usage?after=${after}`, { auth: token });
    if (page.status !== 200) break;
    count++;
    largest = Math.max(largest, page.text.length);
    read.push(...page.json.sends);
    after = page.json.next;
  }
  const back = read.filter((s) => JSON.stringify(s.usage).length === size);
  check(back.length === 20 && read.length === 21, `and read back whole, once each (${back.length} of ${read.length})`);
  check(count > 1 && largest < 2.5 * 1024 * 1024, `over ${count} pages of at most ${largest} bytes`);
}

async function counted() {
  await pages();
  await nextMinute();
  const day = await call("POST", "/usage", { body: { send_id: hexId(), usage: usageLog(1) }, ip: network(10) });
  check(day.status === 429 && day.text.includes("tomorrow"), `an 11th send in a day from one address is 429 (${day.status} ${day.text})`);
  check((await send({ send_id: hexId(), usage: usageLog(1) }, network(11))) === 201, "another address may still send");

  const windowed = await submit(network(31), smallPoster("Window Example"));
  check(windowed.status === 429 && windowed.json?.error === "rate", `a 4th poster in ten minutes is 429 after a restart too (${windowed.status})`);
  const held = await submit(network(30), smallPoster("Held Example"));
  check(held.status === 503 && held.json?.error === "full", `a 21st waiting poster from one address is 503 (${held.status} ${held.json?.error})`);
  check((await submit(network(32), smallPoster("Other Example"))).status === 201, "another address may still send posters");

  const waiting = await call("GET", "/posters?status=new", { auth: token });
  const one = waiting.json.posters.find((p) => p.name === "Held Example");
  await call("PATCH", `/posters/${one.id}`, { auth: token, body: { status: "rejected" } });
  await nextMinute();
  const again = await submit(network(30), smallPoster("Held Example"));
  check(again.status === 201, `rejecting one makes room for that address (${again.status})`);
}

async function everybody() {
  const refused = await call("POST", "/usage", { body: { send_id: hexId(), usage: usageLog(1) }, ip: network(40) });
  check(refused.status === 429 && refused.text.includes("tomorrow"), `a send past the 300 a day from everybody is 429 (${refused.status} ${refused.text})`);
  const poster = await submit(network(41), smallPoster("Late Example"));
  check(poster.status === 503 && poster.json?.error === "full", `a poster past the 60 a day from everybody is 503 (${poster.status} ${poster.json?.error})`);

  // Addresses of their own, so only the count of everybody can refuse
  await nextMinute();
  const statuses = [];
  const from = async (n) => (await call("POST", "/usage", { body: { send_id: hexId(), usage: usageLog(1) }, ip: network(n) })).text;
  for (let i = 0; i < 6; i++) statuses.push(await from(100 + i));
  const soon = (all) => all.filter((s) => s.includes("minute")).length;
  check(soon(statuses) === 3, `of 6 sends in a minute from 6 addresses, 3 reach the store (${6 - soon(statuses)})`);
  await nextMinute();
  const one = [];
  for (let i = 0; i < 4; i++) one.push(await from(110));
  const other = await from(111);
  check(soon(one) === 2 && soon([other]) === 0, `one address reaches it ${4 - soon(one)} times, and leaves a place for another (${other})`);
  const read = await call("GET", "/usage", { auth: token });
  const list = await call("GET", "/posters", { auth: token });
  check(read.status === 200 && list.status === 200, `the owner still reads both (${read.status} ${list.status})`);
}

async function full() {
  await nextMinute();
  const before = await call("GET", "/usage", { auth: token });
  check(before.json.stored === before.json.max, `the store holds ${before.json.stored} of ${before.json.max}`);
  for (const n of [12, 13]) {
    const refused = await call("POST", "/usage", { body: { send_id: hexId(), usage: usageLog(1) }, ip: network(n) });
    check(refused.status === 503, `a send to a full store is refused (${refused.status} ${refused.text})`);
  }
  const after = await call("GET", "/usage", { auth: token });
  check(after.json.stored === before.json.stored && after.json.sends[0].id === before.json.sends[0].id, "and the oldest send is still there");
}

const phases = { routes, seed, counted, everybody, full };
if (!phases[phase]) {
  console.error(`unknown phase ${phase}`);
  process.exit(2);
}
await phases[phase]();
if (failures) {
  console.error(`${failures} check(s) failed`);
  process.exit(1);
}
