// Drives a running relay over HTTP and WebSocket and checks it behaves as the
// protocol says. Node 22 or later (built-in fetch and WebSocket), no packages.
//
//   node smoke.mjs <base-url> [phase] [state-file]
//
// Phases, run in this order by smoke.sh:
//   rooms     create a room, two members, play, seek, ping, errors, bye
//   reload    after the relay restarted: the room came back from storage and
//             the host's rejoin key still gives the same member
//   timers    the host drops and, after the 120 s grace, the other member
//             becomes host (the Durable Object alarm); takes about two minutes
//   limits    the 4th room creation in a minute gets 429, a socket is held to
//             the rate before hello and closed after 10 s without one, and the
//             91st door in a minute gets 429, or the 121st from one /48
//   rows      what a busy room writes, counted from the relay's log
//             (SMOKE_LOG): nothing for messages that change nothing, about one
//             row a second for the rest, nothing for a member who keeps coming
//             back, and nothing lost to an object that left memory
//   late      a client that sends on after its socket was closed: its connection
//             ends, and everyone else comes back to their places (SMOKE_STATE)
//   budget    a room that has used its rows still takes everyone and still
//             stores a pause, and an address is held to its talk a minute
//   crowd     twenty people behind one address fill two rooms, drop and rejoin
//   again     after a restart they all come back at once, then one minute of
//             downloads and a drag of the seek bar closes nobody, and the pause
//             after it is stored within two seconds (SMOKE_STATE)
//   close     a room nobody joins closes after 10 minutes (the alarm)
//   gone      after a restart that room is still gone: its storage was deleted

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { request } from "node:http";

const base = (process.argv[2] ?? "http://127.0.0.1:8797").replace(/\/$/, "");
const phase = process.argv[3] ?? "rooms";
const stateFile = process.argv[4] ?? "smoke-state.json";
const wsBase = base.replace(/^http/, "ws");

const episode = {
  anilist_id: 457,
  episode_key: "s1e3",
  number: 3,
  series_title: "Mushishi",
  episode_title: "Tender Horns",
  duration: 1440,
};

let failures = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures++;
}

/** A socket with a queue of parsed frames and a wait for the next match. */
class Client {
  constructor(name, address) {
    this.name = name;
    this.address = address;
    this.frames = [];
    this.waiters = [];
    this.closed = false;
  }

  open(code) {
    return new Promise((resolve, reject) => {
      this.ws = new WebSocket(
        `${wsBase}/rooms/${code}/ws`,
        this.address ? { headers: { "cf-connecting-ip": this.address } } : undefined,
      );
      this.ws.addEventListener("open", () => resolve(this));
      this.ws.addEventListener("error", (e) => reject(new Error(`${this.name}: ${e.message ?? "socket error"}`)));
      this.ws.addEventListener("close", (e) => {
        this.closed = true;
        this.closeCode = e.code;
        this.flush();
      });
      this.ws.addEventListener("message", (e) => {
        this.frames.push(JSON.parse(e.data));
        this.flush();
      });
    });
  }

  send(msg) {
    this.ws.send(typeof msg === "string" ? msg : JSON.stringify(msg));
  }

  flush() {
    for (const w of [...this.waiters]) {
      const i = this.frames.findIndex(w.match);
      if (i >= 0) {
        const [frame] = this.frames.splice(0, i + 1).slice(-1);
        this.waiters.splice(this.waiters.indexOf(w), 1);
        clearTimeout(w.timer);
        w.resolve(frame);
      } else if (w.untilClose && this.closed) {
        this.waiters.splice(this.waiters.indexOf(w), 1);
        clearTimeout(w.timer);
        w.resolve(null);
      }
    }
  }

  /** The next frame matching `match`, skipping others; null on timeout. */
  next(match, ms = 5000) {
    return new Promise((resolve) => {
      const w = { match, resolve, timer: null };
      w.timer = setTimeout(() => {
        this.waiters.splice(this.waiters.indexOf(w), 1);
        resolve(null);
      }, ms);
      this.waiters.push(w);
      this.flush();
    });
  }

  /**
   * True once the socket has closed within `ms`. With `frame`, once the relay's Close frame
   * has arrived, which leaves the socket CLOSING before the connection itself ends.
   */
  waitClosed(ms = 5000, { frame = false } = {}) {
    const shut = () => this.closed || (frame && this.ws.readyState !== WebSocket.OPEN);
    return new Promise((resolve) => {
      const started = Date.now();
      const poll = setInterval(() => {
        if (shut() || Date.now() - started >= ms) {
          clearInterval(poll);
          resolve(shut());
        }
      }, 20);
    });
  }

  close() {
    try {
      this.ws.close();
    } catch {}
  }
}

/** The status a WebSocket upgrade request to `path` gets. fetch refuses to send one. */
function upgradeStatus(path, address) {
  return new Promise((resolve, reject) => {
    const req = request(`${base}${path}`, {
      headers: {
        connection: "Upgrade",
        upgrade: "websocket",
        "sec-websocket-version": "13",
        ...(address && { "cf-connecting-ip": address }),
        // Any 16 bytes, base64: the handshake only needs the shape.
        "sec-websocket-key": Buffer.from("smoke test nonce").toString("base64"),
      },
    });
    req.on("response", (res) => {
      res.resume();
      resolve(res.statusCode);
    });
    req.on("upgrade", (res, socket) => {
      socket.destroy();
      resolve(res.statusCode);
    });
    req.on("error", reject);
    req.end();
  });
}

/** A socket that keeps sending after the relay closed it, which `WebSocket` never does. */
function deafSocket(code, address) {
  return new Promise((resolve, reject) => {
    const req = request(`${base}/rooms/${code}/ws`, {
      headers: {
        connection: "Upgrade",
        upgrade: "websocket",
        "sec-websocket-version": "13",
        "sec-websocket-key": Buffer.from("smoke test nonce").toString("base64"),
        "cf-connecting-ip": address,
      },
    });
    req.on("upgrade", (_, socket) => {
      const deaf = { gone: false, end: () => socket.destroy() };
      socket.on("data", () => {});
      socket.on("error", () => {});
      socket.on("close", () => (deaf.gone = true));
      // One short masked text frame, with a mask of zeros
      deaf.send = (msg) => {
        const text = Buffer.from(JSON.stringify(msg));
        const size = text.length < 126 ? [0x80 | text.length] : [0x80 | 126, text.length >> 8, text.length & 255];
        if (!deaf.gone) socket.write(Buffer.concat([Buffer.from([0x81, ...size, 0, 0, 0, 0]), text]));
      };
      resolve(deaf);
    });
    req.on("response", (res) => reject(new Error(`no upgrade: ${res.statusCode}`)));
    req.on("error", reject);
    req.end();
  });
}

const isT = (t) => (f) => f.t === t;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Waits for a new minute unless this one has `secs` left, so a count of a minute holds. */
async function minuteWith(secs) {
  const left = 60_000 - (Date.now() % 60_000);
  if (left < secs * 1_000) await sleep(left + 500);
}

/** The room `code` as the relay's storage has it now. */
function storedRoom(code) {
  const script = `
import pathlib, sqlite3, sys
for path in pathlib.Path(sys.argv[1]).rglob("*.sqlite"):
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    if not db.execute("SELECT 1 FROM sqlite_master WHERE name = '_cf_KV'").fetchone():
        continue
    for (value,) in db.execute("SELECT value FROM _cf_KV WHERE key = 'room'"):
        text = bytes(value).decode("latin-1")
        if f'"code":"{sys.argv[2]}"' in text:
            print(text[text.index("{"):])
`;
  const text = execFileSync("python3", ["-", process.env.SMOKE_STATE, code], { input: script, encoding: "utf8" });
  return JSON.parse(text).room;
}

/** An address nothing has come from yet, so each caller has its own limits. */
let addresses = 0;
function freshAddress() {
  addresses++;
  return `198.51.${100 + (process.pid % 100)}.${addresses}`;
}

/** The status of a `POST` to `path` whose body goes out in chunks, with no length. */
function chunkedStatus(path) {
  return new Promise((resolve, reject) => {
    const req = request(`${base}${path}`, {
      method: "POST",
      headers: { "content-type": "application/json", "transfer-encoding": "chunked", "cf-connecting-ip": freshAddress() },
    });
    req.on("response", (res) => {
      res.resume();
      resolve(res.statusCode);
    });
    req.on("error", reject);
    req.write("{");
    req.end("}");
  });
}

/** How often the relay's log says `what` so far. */
async function logged(what) {
  await sleep(700);
  return readFileSync(process.env.SMOKE_LOG, "utf8").split(what).length - 1;
}
const rowsWritten = () => logged("row ");

async function createRoom(address) {
  const res = await fetch(`${base}/rooms`, {
    method: "POST",
    headers: { "content-type": "application/json", ...(address && { "cf-connecting-ip": address }) },
    body: JSON.stringify({ episode }),
  });
  return { status: res.status, body: res.status === 201 ? await res.json() : await res.text() };
}

async function rooms() {
  const health = await fetch(`${base}/health`);
  check(health.status === 200 && (await health.text()) === "ok", "GET /health answers 200 ok");

  const bad = await fetch(`${base}/rooms`, { method: "POST", body: "[" });
  check(bad.status === 400, `POST /rooms with a body that is not JSON is 400 (got ${bad.status})`);
  const chunked = await chunkedStatus("/rooms");
  check(chunked === 411, `POST /rooms without a length is 411 (got ${chunked})`);

  const made = await createRoom();
  check(made.status === 201, `POST /rooms is 201 (got ${made.status})`);
  const { code, host_key } = made.body;
  check(/^[A-HJ-NP-Z2-9]{6}$/.test(code), `the code ${code} uses the alphabet`);
  check(/^[0-9a-f]{32}$/.test(host_key), "the host key is 32 hex");

  const page = await fetch(`${base}/${code.toLowerCase()}`);
  const html = await page.text();
  check(page.status === 200, `GET /{code} is 200 (got ${page.status})`);
  check(html.includes('<meta property="og:title" content="Watch Mushishi together">'), "the page names the series for previews");
  check(html.includes(`Episode 3: Tender Horns. Room ${code}`), "the page names the episode for previews");
  check(html.includes(`anibeam://room/${code}`), "the page opens the app");

  const find = await fetch(`${base}/`);
  check(find.status === 200 && (await find.text()).includes("Join a room"), "GET / is the find page");
  const typed = await fetch(`${base}/?code=${code.slice(0, 3).toLowerCase()}-${code.slice(3)}`, { redirect: "manual" });
  check(typed.status === 303 && typed.headers.get("location") === `/${code}`, "GET /?code= goes to that room's page");

  const missing = await fetch(`${base}/ZZZZZZ`);
  check(missing.status === 404 && (await missing.text()).includes("Room not found"), "a page for no room is 404 and says so");
  const nonsense = await fetch(`${base}/not-a-code`);
  check(nonsense.status === 404, "a page for a malformed code is 404");
  const noRoomWs = await upgradeStatus("/rooms/ZZZZZZ/ws");
  check(noRoomWs === 404, `a socket to no room is 404 (got ${noRoomWs})`);
  const notUpgrade = await fetch(`${base}/rooms/${code}/ws`);
  check(notUpgrade.status === 426, `a plain GET on a room socket is 426 (got ${notUpgrade.status})`);

  const a = await new Client("host").open(code);
  a.send({ t: "ping", c: 1 });
  const early = await a.next(isT("error"));
  check(early?.code === "proto", "a message before hello gets proto");
  check(await a.waitClosed(), "and the relay closes that socket");

  const host = await new Client("host").open(code);
  host.send({ t: "hello", name: "Ann", proto: 1, client: "smoke/1", host_key });
  const hw = await host.next(isT("welcome"));
  check(hw?.room?.members?.[0]?.host === true, "the host key makes the host");

  const guest = await new Client("guest").open(code);
  guest.send({ t: "hello", name: "Ben", proto: 1, client: "smoke/1" });
  const gw = await guest.next(isT("welcome"));
  check(gw?.room?.members?.length === 2, "the guest sees two members");
  const joined = await host.next((f) => f.t === "members" && f.members.length === 2);
  check(!!joined, "the host hears the guest join");

  host.send({ t: "cmd", action: "play", position: 12.5 });
  const s1 = await host.next(isT("state"));
  const s2 = await guest.next(isT("state"));
  check(s1?.state?.playing === true && s1.state.position === 12.5 && s1.by === hw.you, "play reaches the host");
  check(s2?.state?.playing === true && s2.state.position === 12.5 && s2.state.rev === s1.state.rev, "play reaches the guest");

  guest.send({ t: "cmd", action: "seek", position: 30 });
  const s3 = await host.next(isT("state"));
  const s4 = await guest.next(isT("state"));
  check(s3?.state?.position === 30 && s3.state.playing === true && s3.by === gw.you, "the guest's seek reaches the host and keeps playing");
  check(s4?.state?.rev === s1.state.rev + 1, "and the guest, one revision on");

  guest.send({ t: "ping", c: 42 });
  const pong = await guest.next(isT("pong"));
  check(pong?.c === 42 && pong.s > 1.7e12, "ping gets pong with the relay clock");

  guest.send("not json");
  const badMsg = await guest.next(isT("error"));
  check(badMsg?.code === "bad_message" && !guest.closed, "bad JSON gets bad_message and the socket stays");

  guest.send({ t: "episode", episode: { ...episode, episode_key: "s1e4" } });
  const notHost = await guest.next(isT("error"));
  check(notHost?.code === "not_allowed", "only the host changes the episode");

  guest.send({ t: "bye" });
  const bye = await guest.next(isT("closed"));
  check(bye?.reason === "bye", "bye gets closed bye");
  check(await guest.waitClosed(), "and the relay closes the guest");
  const left = await host.next((f) => f.t === "members" && f.members.length === 1);
  check(!!left, "the host hears the guest leave");

  writeFileSync(stateFile, JSON.stringify({ code, host_key, rejoin_key: hw.rejoin_key, you: hw.you }));
  // The host stays connected until the relay is stopped under it.
}

async function reload() {
  const { code, rejoin_key, you } = JSON.parse(readFileSync(stateFile, "utf8"));
  const page = await fetch(`${base}/${code}`);
  check(page.status === 200, `after a restart the room is still there (got ${page.status})`);
  const host = await new Client("host").open(code);
  host.send({ t: "hello", name: "Ann", proto: 1, client: "smoke/1", rejoin_key });
  const w = await host.next(isT("welcome"));
  check(w?.you === you, "the rejoin key gives the same member back");
  check(w?.room?.state?.position === 30 && w.room.state.playing === true, "the play state survived");
  check(w?.room?.host === you, "and the host role");
  host.close();
}

async function timers() {
  const made = await createRoom();
  const { code, host_key } = made.body;
  const host = await new Client("host").open(code);
  host.send({ t: "hello", name: "Ann", proto: 1, client: "smoke/1", host_key });
  const hw = await host.next(isT("welcome"));
  const guest = await new Client("guest").open(code);
  guest.send({ t: "hello", name: "Ben", proto: 1, client: "smoke/1" });
  const gw = await guest.next(isT("welcome"));
  host.close();
  const dropped = await guest.next((f) => f.t === "members" && f.members.length === 1);
  check(!!dropped && dropped.members[0].host === false, "the host dropping leaves the guest without a host");
  const started = Date.now();
  const handed = await guest.next((f) => f.t === "members" && f.members[0]?.host === true, 150_000);
  const secs = Math.round((Date.now() - started) / 1000);
  check(!!handed && handed.members[0].id === gw.you && hw.you !== gw.you, `the alarm hands the host role over after the grace (${secs} s)`);
  guest.close();
}

async function limits() {
  await minuteWith(20);
  const maker = freshAddress();
  const statuses = [];
  let code;
  for (let i = 0; i < 4; i++) {
    const made = await createRoom(maker);
    statuses.push(made.status);
    code ??= made.body.code;
  }
  check(statuses.join(" ") === "201 201 201 429", `the 4th room creation in a minute gets 429 (${statuses.join(" ")})`);

  // A socket that has not said hello is held to the rate all the same.
  const junk = await new Client("junk", freshAddress()).open(code);
  for (let i = 0; i < 25; i++) junk.send("junk");
  const limited = await junk.next((f) => f.t === "error" && f.code === "rate_limited");
  check(!!limited && !junk.closed, "a socket before hello gets rate_limited past 20 a second, and stays");
  junk.close();

  // One that never says hello is closed after 10 s: the relay sends proto and
  // its Close frame then, so the check waits for that frame. The TCP
  // connection itself ends only when the room object leaves memory, about
  // 10 s later, because workerd holds a hibernatable socket open after a
  // server close when the client never sent a frame (cloudflare/workerd#7566).
  // The check still waits for the connection to end, and for the policy close code.
  const silent = await new Client("silent", freshAddress()).open(code);
  const started = Date.now();
  const late = await silent.next((f) => f.t === "error" && f.code === "proto", 15_000);
  const shut = await silent.waitClosed(2_000, { frame: true });
  const secs = Math.round((Date.now() - started) / 1000);
  check(!!late && shut && secs >= 9 && secs <= 12, `a socket that never says hello is closed (${secs} s)`);
  const ended = await silent.waitClosed(20_000);
  check(ended && silent.closeCode === 1008, `its connection ends with 1008 (${silent.closeCode ?? "open"})`);

  // Doors: sockets and join pages count together, whether or not there is a room.
  await minuteWith(25);
  const door = (i, address) =>
    i % 2 ? upgradeStatus("/rooms/ZZZZZZ/ws", address) : fetch(`${base}/ZZZZZZ`, { headers: { "cf-connecting-ip": address } }).then((r) => r.status);
  const refusedAt = async (most, address) => {
    for (let i = 1; i <= most; i++) if ((await door(i, address(i))) === 429) return i;
    return null;
  };
  const visitor = freshAddress();
  const one = await refusedAt(100, () => visitor);
  check(one === 91, `the 91st door of an address in a minute gets 429 (${one})`);
  const site = (process.pid % 4096).toString(16);
  const all = await refusedAt(130, (i) => `2001:db8:${site}:${i % 4}::1`);
  check(all === 121, `the 121st from one /48 gets 429 (${all})`);
  const other = await door(0, `2001:db8:${site}f:1::1`);
  check(other === 404, `another /48 goes on (${other})`);
  const nonsense = await fetch(`${base}/not-a-code`, { headers: { "cf-connecting-ip": visitor } });
  check(nonsense.status === 404, `a page for a malformed code is still 404 (got ${nonsense.status})`);
}

/** A room with its host and `guests` others in it, each from an address of their own. */
async function party(guests) {
  const { code, host_key } = (await createRoom(freshAddress())).body;
  const all = [];
  for (let i = 0; i <= guests; i++) {
    const client = await new Client(`member ${i}`, freshAddress()).open(code);
    client.send({ t: "hello", name: `Member ${i}`, proto: 1, client: "smoke/1", ...(i === 0 && { host_key }) });
    const welcome = await client.next(isT("welcome"));
    [client.you, client.key] = [welcome.you, welcome.rejoin_key];
    all.push(client);
  }
  return { code, all };
}

/** Calls `send(i)` about fifteen times a second for `ms`, and says how often that was. */
async function steadily(ms, send) {
  let sent = 0;
  for (const end = Date.now() + ms; Date.now() < end; await sleep(66)) send(sent++);
  return sent;
}

async function rows() {
  const { code, all } = await party(3);
  const [host, ...guests] = all;
  for (const g of guests) g.send({ t: "status", ready: "ready" });
  host.send({ t: "cmd", action: "pause", position: 60 });
  await sleep(2_500);

  let before = await rowsWritten();
  host.frames.length = 0;
  let sent = await steadily(5_000, () => {
    for (const g of guests) g.send({ t: "status", ready: "ready" });
  });
  let wrote = (await rowsWritten()) - before;
  const heard = host.frames.length;
  check(wrote === 0 && heard === 0, `${sent * 3} statuses that change nothing write ${wrote} rows and reach the host ${heard} times`);

  guests[0].frames.length = 0;
  before = await rowsWritten();
  sent = await steadily(5_000, () => guests[0].send({ t: "cmd", action: "pause", position: 60 }));
  wrote = (await rowsWritten()) - before;
  const answers = guests[0].frames.filter(isT("state")).length;
  check(wrote === 0 && answers === sent, `${sent} commands that change nothing write ${wrote} rows and get ${answers} answers`);

  before = await rowsWritten();
  sent = await steadily(8_000, (i) => {
    host.send({ t: "cmd", action: "seek", position: 100 + i });
    guests[0].send({ t: "status", ready: i % 2 ? "ready" : "missing" });
  });
  wrote = (await rowsWritten()) - before;
  check(wrote >= 4 && wrote <= 10, `${sent * 2} changes in 8 s write ${wrote} rows`);

  // Someone dragging the seek bar: everyone sees every place, in order.
  await sleep(1_200);
  for (const g of guests) g.frames.length = 0;
  before = await rowsWritten();
  const places = Array.from({ length: 40 }, (_, i) => 300 + i * 7);
  for (const position of places) {
    host.send({ t: "cmd", action: "seek", position });
    await sleep(150);
  }
  wrote = (await rowsWritten()) - before;
  const seen = guests.map((g) => g.frames.filter(isT("state")).map((f) => f.state.position).join());
  check(seen.every((s) => s === places.join()), `a drag of ${places.length} seeks reaches everyone whole`);
  check(wrote >= 4 && wrote <= 9, `and its 6 s write ${wrote} rows`);

  // A member who keeps dropping comes back to their place, and it writes nothing
  // but the alarm that would pass the host role on.
  const phone = freshAddress();
  let key;
  let same = 0;
  before = await rowsWritten();
  for (let i = 0; i < 20; i++) {
    const client = await new Client("phone", phone).open(code);
    client.send({ t: "hello", name: "Phone", proto: 1, client: "smoke/1", ...(key && { rejoin_key: key }) });
    const w = await client.next(isT("welcome"));
    if (w?.rejoin_key === key) same++;
    key = w?.rejoin_key;
    client.ws.close();
    await client.waitClosed();
  }
  wrote = (await rowsWritten()) - before;
  check(same === 19 && wrote <= 2, `a member who drops and rejoins 19 times keeps their place and writes ${wrote} rows`);

  // The object leaves memory after about 10 s of quiet. A status by itself waits
  // for its minute, so this one is only on the sockets then.
  for (let i = 0; i < 100; i++) {
    host.send({ t: "cmd", action: "seek", position: 700 + i });
    await sleep(60);
  }
  await sleep(1_500);
  guests[1].send({ t: "status", ready: "missing", progress: { percent: 42 } });
  const reads = await logged("read room");
  before = await rowsWritten();
  await sleep(15_000);
  guests[1].send({ t: "ping", c: 7 });
  const pong = await guests[1].next(isT("pong"));
  wrote = (await rowsWritten()) - before;
  check(!!pong && wrote === 0, `a ping that wakes the object writes ${wrote} rows`);
  const late = await new Client("late", freshAddress()).open(code);
  late.send({ t: "hello", name: "Late", proto: 1, client: "smoke/1" });
  const room = (await late.next(isT("welcome")))?.room;
  const place = room?.state?.position;
  const percent = room?.members.find((m) => m.id === guests[1].you)?.progress?.percent;
  const woke = (await logged("read room")) - reads;
  check(woke === 1 && place === 799, `after the object left memory (${woke} read back) a newcomer is told the last place (${place})`);
  check(percent === 42, `and the status only sockets carried (${percent}%)`);
  const kept = late.ws && !guests.some((g) => g.closed);
  check(kept, "and everyone is still connected");

  // One socket saying hello and bye over and over is heard once.
  before = await rowsWritten();
  const brief = await new Client("brief", freshAddress()).open(code);
  for (let i = 0; i < 8; i++) {
    brief.send({ t: "hello", name: "Brief", proto: 1, client: "smoke/1" });
    brief.send({ t: "bye" });
  }
  await brief.waitClosed();
  wrote = (await rowsWritten()) - before;
  check(wrote <= 3, `eight hellos and byes on one socket write ${wrote} rows`);
  for (const c of [...all, late]) c.close();
}

async function late() {
  const { code, all } = await party(2);
  const other = await party(0);
  const [host, , guest] = all;
  for (let i = 0; i < 10; i++) {
    host.send({ t: "cmd", action: "seek", position: 890 + i });
    await sleep(100);
  }
  await sleep(1_500);
  guest.send({ t: "status", ready: "missing", progress: { percent: 42 } });
  await sleep(300);
  const deaf = await deafSocket(code, freshAddress());
  deaf.send({ t: "hello", name: "Deaf", proto: 1, client: "smoke/1" });
  await sleep(300);
  deaf.send({ t: "bye" });
  await sleep(300);
  const sendLate = async (n) => {
    for (let i = 0; i < n; i++) deaf.send({ t: "ping", c: i });
    await sleep(1_000);
  };
  await sendLate(99);
  check(!deaf.gone && !all.some((c) => c.closed), "99 messages on a socket the relay closed change nothing");
  await sendLate(1);
  await Promise.all(all.map((c) => c.waitClosed()));
  check(deaf.gone && all.every((c) => c.closed), "the 100th ends the connections of that room");
  const { state, slots } = storedRoom(code);
  const percent = slots.find((m) => m.id === guest.you)?.progress?.percent;
  check(state.position === 899 && percent === 42, `with everything in it stored (${state.position}, ${percent}%)`);

  const back = await Promise.all(
    all.map(async (c) => {
      const client = await new Client(c.name, c.address).open(code);
      client.send({ t: "hello", name: c.name, proto: 1, client: "smoke/1", rejoin_key: c.key });
      client.welcome = await client.next(isT("welcome"));
      return client;
    }),
  );
  check(back.every((c, i) => c.welcome?.you === all[i].you), "everyone else comes back to their places");
  check(back[0].welcome?.room.members.find((m) => m.id === host.you)?.host === true, "and the host is the host");
  back[0].send({ t: "cmd", action: "seek", position: 1_000 });
  check(!!(await back[2].next((f) => f.t === "state" && f.state.position === 1_000)), "and the room goes on");
  other.all[0].send({ t: "ping", c: 3 });
  check(!!(await other.all[0].next(isT("pong"))) && !other.all[0].closed, "another room noticed nothing");
  deaf.end();
  for (const c of [...back, ...other.all]) c.close();
}

async function budget() {
  await minuteWith(55);
  const { code, all } = await party(1);
  const [host, guest] = all;
  const before = await rowsWritten();
  let opened = 0;
  for (; opened < 270; opened++) {
    const visitor = await new Client("visitor", freshAddress()).open(code);
    visitor.send({ t: "hello", name: "Visitor", proto: 1, client: "smoke/1" });
    await visitor.next(isT("welcome"));
    await sleep(20);
    visitor.send({ t: "bye" });
    await visitor.waitClosed();
  }
  const wrote = (await rowsWritten()) - before;
  check(wrote >= 480 && wrote <= 510, `${opened} visits write ${wrote} rows`);
  const late = await new Client("late", freshAddress()).open(code);
  late.send({ t: "hello", name: "Late", proto: 1, client: "smoke/1" });
  check((await late.next(isT("welcome")))?.room?.members.length === 3, "and the room still takes someone new");
  host.send({ t: "cmd", action: "play", position: 70 });
  await sleep(1_500);
  host.send({ t: "cmd", action: "pause", position: 77 });
  const moved = await guest.next((f) => f.t === "state" && f.state.position === 77);
  await sleep(2_000);
  const { state } = storedRoom(code);
  check(!!moved && !state.playing && state.position === 77, `a pause reaches everyone and is stored (${state.playing} at ${state.position})`);
  for (const c of [...all, late]) c.close();

  // An address is held to its talk, however many sockets it uses.
  await minuteWith(30);
  const busy = await party(0);
  const address = freshAddress();
  const talkers = [];
  for (let i = 0; i < 6; i++) {
    const talker = await new Client("talker", address).open(busy.code);
    talker.send({ t: "hello", name: `Talker ${i}`, proto: 1, client: "smoke/1" });
    await talker.next(isT("welcome"));
    talkers.push(talker);
  }
  let sent = 0;
  await steadily(20_000, (i) => {
    for (const t of talkers) {
      for (let n = 0; n < 8 && !t.closed; n++, sent++) t.send({ t: "ping", c: i });
    }
  });
  const codes = talkers.map((t) => t.closeCode ?? "open");
  check(codes.every((c) => c === 1008), `more than ${sent} messages in a minute from one address close its sockets (${codes.join(" ")})`);
  check(!busy.all[0].closed, "and nobody else's");
  busy.all[0].close();
}

const DOWNLOADERS = 9;

/** Has everyone in `people`, two rooms' worth behind one address, join at once. */
async function joinAll(address, people) {
  const clients = await Promise.all(
    people.map(async (p) => {
      const client = await new Client(p.name, address).open(p.code);
      const { name, host_key, rejoin_key } = p;
      client.send({ t: "hello", name, proto: 1, client: "smoke/1", ...(host_key && { host_key }), ...(rejoin_key && { rejoin_key }) });
      const w = await client.next(isT("welcome"), 10_000);
      client.kept = p.you === undefined || p.you === w?.you;
      [p.you, p.rejoin_key] = [w?.you, w?.rejoin_key];
      return client;
    }),
  );
  return clients;
}

/** A room holds ten, so twenty people are two rooms. */
async function crowd() {
  await minuteWith(30);
  const address = freshAddress();
  const people = [];
  for (const room of ["A", "B"]) {
    const { code, host_key } = (await createRoom(address)).body;
    for (let i = 0; i < 10; i++) people.push({ name: `${room}${i}`, code, ...(i === 0 && { host_key }) });
  }
  const started = Date.now();
  let clients = await joinAll(address, people);
  check(people.every((p) => p.you), `twenty people behind one address join in ${Date.now() - started} ms`);
  for (const c of clients) c.ws.close();
  await Promise.all(clients.map((c) => c.waitClosed()));
  clients = await joinAll(address, people);
  check(clients.every((c) => c.kept), "all of them drop and rejoin to their places in the same minute");
  writeFileSync(stateFile, JSON.stringify({ address, people }));
}

async function again() {
  const { address, people } = JSON.parse(readFileSync(stateFile, "utf8"));
  const clients = await joinAll(address, people);
  check(clients.every((c) => c.kept), "after a restart all twenty come back to their places at once");
  const seen = await clients[9].next((f) => f.t === "members" && f.members.length === 10, 5_000);
  check(clients[9].closed === false && (!seen || seen.members[0].host), "and the host is the host");

  await minuteWith(59);
  const [host] = clients;
  host.send({ t: "cmd", action: "play", position: 1 });
  const before = await rowsWritten();
  let messages = 0;
  const say = (client, msg) => {
    client.send(msg);
    messages++;
  };
  const report = (tick) => {
    // Nine downloads, five of them in the room where the seek bar is dragged
    for (let i = 0; i < DOWNLOADERS; i++) say(clients[5 + i], { t: "status", ready: "missing", progress: { percent: tick % 100 } });
  };
  for (let i = 0; i < 390; i++) {
    say(host, { t: "cmd", action: "seek", position: 100 + i });
    if (i % 13 === 0) report(i / 13);
    if (i % 130 === 0) for (const c of clients) say(c, { t: "ping", c: i });
    await sleep(145);
  }
  const gone = clients.filter((c) => c.closed).length;
  const wrote = (await rowsWritten()) - before;
  check(gone === 0, `a minute of ${messages} messages from one address closes ${gone} of its twenty sockets`);
  check(wrote >= 45 && wrote <= 75, `and writes ${wrote} rows over both rooms`);

  // The pause comes while the downloads go on
  const reporting = setInterval(() => report(Math.floor(Math.random() * 100)), 200);
  host.send({ t: "cmd", action: "pause", position: 555 });
  await sleep(2_000);
  const { state } = storedRoom(people[0].code);
  clearInterval(reporting);
  check(!state.playing && state.position === 555, `a pause among them is stored within two seconds (${state.playing} at ${state.position})`);
  for (const c of clients) c.close();
}

async function close() {
  // The limits phase may have used up this minute's creations.
  let made = await createRoom();
  for (let i = 0; made.status === 429 && i < 15; i++) {
    await sleep(5_000);
    made = await createRoom();
  }
  check(made.status === 201, `a room for the close check (got ${made.status})`);
  const { code } = made.body;
  writeFileSync(stateFile, JSON.stringify({ code }));
  const started = Date.now();
  let status = 200;
  while (status === 200 && Date.now() - started < 700_000) {
    await sleep(15_000);
    status = (await fetch(`${base}/${code}`)).status;
  }
  const secs = Math.round((Date.now() - started) / 1000);
  check(status === 404 && secs >= 600, `an empty room closes after 10 minutes (${secs} s, then ${status})`);
}

async function gone() {
  const { code } = JSON.parse(readFileSync(stateFile, "utf8"));
  const status = (await fetch(`${base}/${code}`)).status;
  check(status === 404, `after a restart the closed room is still gone (got ${status})`);
}

const phases = { rooms, reload, timers, limits, rows, late, budget, crowd, again, close, gone };
if (!phases[phase]) {
  console.error(`unknown phase ${phase}`);
  process.exit(2);
}
await phases[phase]();
console.log(failures === 0 ? `${phase}: all passed` : `${phase}: ${failures} failed`);
process.exit(failures === 0 ? 0 : 1);
