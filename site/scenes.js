// The demos. Each [data-scene] is a small film with its own clock: it starts when most of it is on
// the screen, plays once at its own pace, and stays on its last frame (sharing goes round). The page scrolls natively and
// nothing here follows, slows or holds the scroll. A scene is a pure render(p), p from 0 to 1.
// With reduced motion each one simply shows its last frame.
// Most of them can be played with once the film is over; from then on the scene is the visitor's.

(() => {
  if (!document.querySelector("[data-scene]")) return;
  document.documentElement.classList.add("scenes");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const wide = matchMedia("(min-width: 761px)");
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  // 0 to 1 across [a, b], eased in and out
  const seg = (p, a, b) => { const t = clamp((p - a) / (b - a)); return t * t * (3 - 2 * t); };
  const lerp = (a, b, t) => a + (b - a) * t;
  // How much the sections grow in a big window, set by the script in the page's head.
  const root = getComputedStyle(document.documentElement);
  let dz = 1;
  const zoom = () => { dz = parseFloat(root.getPropertyValue("--dz")) || 1; };
  zoom();
  addEventListener("resize", zoom);
  // The point inside `box` at fx, fy of `el`, in the box's own pixels (page pixels divided by k).
  const at = (box, el, fx = 0.5, fy = 0.5, k = 1) => {
    const b = box.getBoundingClientRect(), r = el.getBoundingClientRect();
    return [(r.left - b.left + r.width * fx) / k, (r.top - b.top + r.height * fy) / k];
  };
  // A pointer path: stops [p, x, y], eased travel between them, resting where two stops share a place.
  const path = (stops, p) => {
    if (p <= stops[0][0]) return stops[0].slice(1);
    for (let i = 1; i < stops.length; i++) {
      const [p1, x1, y1] = stops[i], [p0, x0, y0] = stops[i - 1];
      if (p <= p1) { const t = seg(p, p0, p1); return [lerp(x0, x1, t), lerp(y0, y1, t)]; }
    }
    return stops[stops.length - 1].slice(1);
  };
  const place = (cur, [x, y], show) => {
    cur.style.translate = `${x.toFixed(1)}px ${y.toFixed(1)}px`;
    cur.style.opacity = show ? 1 : 0;
  };
  // A click: a ring grows out of the point and fades, over the stretch of scroll after each click.
  const CLICK = 0.045;
  const ripple = (ring, xy, p, clicks, len = CLICK) => {
    const c = clicks.find((p0) => p >= p0 && p < p0 + len);
    if (c === undefined) { ring.style.opacity = 0; return; }
    const t = (p - c) / len;
    ring.style.translate = `${xy[0].toFixed(1)}px ${xy[1].toFixed(1)}px`;
    ring.style.scale = (0.35 + 1.25 * t).toFixed(3);
    ring.style.opacity = (0.9 * (1 - t)).toFixed(3);
  };
  // Shows each element of a list in turn, from `from`, one every `step`.
  const turn = (els, p, from, step, name = "in") => els.forEach((e, i) => e.classList.toggle(name, p >= from + i * step));

  const inside = (e, box) => { const r = box.getBoundingClientRect(); return clamp((e.clientX - r.left) / r.width); };
  // Runs step(t) with t from 0 to 1 over ms, and hands back a way to stop it.
  const tween = (ms, step) => {
    if (reduced) { step(1); return () => {}; }
    const t0 = performance.now();
    let frame = requestAnimationFrame(function run(now) {
      const t = clamp((now - t0) / ms);
      step(t * t * (3 - 2 * t));
      if (t < 1) frame = requestAnimationFrame(run);
    });
    return () => cancelAnimationFrame(frame);
  };

  const scenes = [];
  // A scene, how many seconds it takes and, for one that goes round, the second it starts over from.
  const scene = (name, secs, setup, again) => {
    const el = document.querySelector(`[data-scene="${name}"]`);
    if (el) scenes.push({ el, secs, again, render: setup(el), p: 0, on: false });
  };

  // ---- The scan: every file has a blank card, and one after another they turn into their show ----
  scene("scan", 2.6, (el) => {
    const files = [...el.querySelectorAll(".sf")];
    const cards = [...el.querySelectorAll(".sp")];
    const own = new Set(); // the pairs a click has started over
    const set = (i, st) => { files[i].dataset.st = st; cards[i].dataset.st = st; };
    // A file and its show light up together, and a click on either matches it again.
    [files, cards].forEach((list) => list.forEach((e, i) => {
      const twin = (on) => { files[i].classList.toggle("twin", on); cards[i].classList.toggle("twin", on); };
      e.addEventListener("pointerenter", (ev) => { if (ev.pointerType === "mouse") twin(true); });
      e.addEventListener("pointerleave", () => twin(false));
      e.addEventListener("click", (ev) => {
        if (ev.target.closest("a") || files[i].dataset.st !== "done") return;
        own.add(i);
        set(i, "");
        setTimeout(() => set(i, "found"), 260);
        setTimeout(() => set(i, "done"), 900);
      });
    }));
    return (p) => files.forEach((f, i) => {
      if (own.has(i)) return;
      const t0 = 0.02 + i * 0.12;
      set(i, p < t0 ? "" : p < t0 + 0.12 ? "found" : "done");
    });
  });

  // ---- Sharing: the computer's light comes on and reaches the phone, the tablet and the TV in turn
  // (the turns are CSS, from .on). The switch is the visitor's from the first click. ----
  scene("serve", 2.4, (el) => {
    const stage = el.querySelector(".lt"), button = el.querySelector(".lt-switch"), film = stage.querySelector(".tv-screen .film");
    let chosen = null;
    const light = (on) => { stage.classList.toggle("on", on); button.setAttribute("aria-checked", on); };
    button.addEventListener("click", () => { chosen = !stage.classList.contains("on"); light(chosen); });
    film.addEventListener("timeupdate", () => { if (film.duration) stage.style.setProperty("--at", `${((film.currentTime / film.duration) * 100).toFixed(1)}%`); });
    return (p) => { if (chosen === null) light(p >= 0.2); };
  });

  // ---- The airing calendar: Monday to today, then the notification for what just came out ----
  scene("week", 4.6, (el) => {
    const week = el.querySelector(".week"), toast = el.querySelector(".wk-toast");
    const days = [...el.querySelectorAll(".wk-day")], eps = [...el.querySelectorAll(".wk-ep")];
    // Any day can be today: the light glides there and the newest episode of that day is announced.
    const line = toast.querySelector("span"), OUT = "Episode 13 of Sprite Fright is out";
    let picked = -1, last = 0, late = 0;
    const say = () => {
      if (picked < 0) return;
      const ep = [...days[picked].querySelectorAll(".wk-ep")].pop();
      const n = ep.querySelector("em").textContent.match(/\d+/)[0];
      line.textContent = AB.t(OUT).replace("13", n).replace("Sprite Fright", () => ep.dataset.show);
    };
    const pick = (i) => {
      if (i === picked) return;
      picked = i;
      week.classList.add("picked");
      week.style.setProperty("--day", i);
      days.forEach((d, k) => d.classList.toggle("today", k === i));
      eps.forEach((e) => e.classList.toggle("lit", e.dataset.day <= i));
      toast.classList.remove("on");
      clearTimeout(late);
      late = setTimeout(() => { say(); toast.classList.add("on"); }, reduced ? 0 : 320);
    };
    days.forEach((d, i) => {
      d.addEventListener("click", (e) => { if (!e.target.closest("a")) pick(i); });
      d.addEventListener("pointermove", (e) => { if (e.pointerType === "mouse" && last >= 1) pick(i); });
    });
    document.addEventListener("langchange", say);
    return (p) => {
      last = p;
      if (picked >= 0) return;
      const day = seg(p, 0.12, 0.26) + seg(p, 0.34, 0.48) + seg(p, 0.56, 0.7);
      week.style.setProperty("--day", day.toFixed(4));
      days.forEach((d, i) => d.classList.toggle("today", i === Math.round(day)));
      eps.forEach((e) => e.classList.toggle("lit", p > 0.03 && day >= e.dataset.day - 0.15));
      toast.classList.toggle("on", p >= 0.8);
    };
  });

  // ---- Trackers: the episode plays past 85%, turns Watched, and each list counts it ----
  scene("sync", 3.2, (el) => {
    const card = el.querySelector(".mark");
    const rows = [...el.querySelectorAll(".mk-row")];
    // The bar is the visitor's to drag: past 85% the episode is watched and both lists count it.
    const bar = card.querySelector(".mk-seek");
    let mine = false, held = false, late = [];
    const seek = (e) => {
      const at = inside(e, bar), seen = at >= 0.85;
      mine = true;
      card.style.setProperty("--seek", `${(at * 100).toFixed(1)}%`);
      if (seen === (card.dataset.st === "watched")) return;
      late.forEach(clearTimeout);
      card.dataset.st = seen ? "watched" : "";
      rows.forEach((r) => { r.dataset.st = seen ? "syncing" : ""; });
      late = seen ? rows.map((r, i) => setTimeout(() => { r.dataset.st = "synced"; }, 420 + i * 260)) : [];
    };
    bar.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      held = true;
      bar.setPointerCapture(e.pointerId);
      card.classList.add("held");
      // A scene still playing leaves its rows half way; the drag starts them clean.
      if (!mine) rows.forEach((r) => { r.dataset.st = card.dataset.st === "watched" ? "synced" : ""; });
      seek(e);
    });
    bar.addEventListener("pointermove", (e) => { if (held) seek(e); });
    for (const end of ["pointerup", "pointercancel"]) bar.addEventListener(end, () => { held = false; card.classList.remove("held"); });
    return (p) => {
      if (mine) return;
      card.style.setProperty("--seek", `${lerp(70, 100, seg(p, 0.05, 0.4)).toFixed(1)}%`);
      card.dataset.st = p < 0.22 ? "" : "watched";
      rows.forEach((r, i) => {
        const a = 0.32 + i * 0.1;
        r.dataset.st = p < a ? "" : p < a + 0.14 ? "syncing" : "synced";
      });
    };
  });

  // ---- Sequels: the films you have, then light runs down the line and wakes the missing one ----
  scene("chain", 4, (el) => {
    const line = el.querySelector(".bl");
    const have = [...el.querySelectorAll(".bl-stop:not(.missing)")];
    const missing = [...el.querySelectorAll(".bl-stop.missing")];
    const all = have.length + missing.length;
    // Afterwards the light follows the mouse along the line, and each film rises as it goes by.
    const stops = [...have, ...missing];
    let last = 0, over = false, to = 0, x = 0, glow = 0, frame = 0;
    const follow = () => {
      x = lerp(x, to, reduced ? 1 : 0.16);
      glow = lerp(glow, over ? 1 : 0, reduced ? 1 : 0.12);
      const w = line.offsetWidth;
      // .bl-glint is 120px wide and sits at -10% + 110% of --run (scenes.css)
      line.style.setProperty("--run", (((x * w - 60) / w + 0.1) / 1.1).toFixed(4));
      line.style.setProperty("--glow", glow.toFixed(3));
      stops.forEach((s, i) => s.style.setProperty("--near", (glow * clamp(1 - Math.abs(x - (i + 0.5) / all) * all)).toFixed(3)));
      frame = over ? (Math.abs(to - x) > 0.0005 || glow < 0.995 ? requestAnimationFrame(follow) : 0) : glow > 0.004 ? requestAnimationFrame(follow) : 0;
    };
    line.addEventListener("pointermove", (e) => {
      if (e.pointerType !== "mouse" || last < 1) return;
      to = inside(e, line);
      if (!over && glow < 0.02) x = to;
      over = true;
      if (!frame) frame = requestAnimationFrame(follow);
    });
    line.addEventListener("pointerleave", () => { over = false; if (!frame && glow) frame = requestAnimationFrame(follow); });
    return (p) => {
      last = p;
      if (over || frame) return;
      turn(have, p, 0, 0);
      const run = seg(p, 0.12, 0.8);
      line.style.setProperty("--run", run.toFixed(4));
      line.style.setProperty("--glow", Math.min(1, run * 12, (1 - run) * 12).toFixed(3));
      missing.forEach((m) => m.classList.add("in"));
      // A film wakes as the light passes its place on the line.
      missing.forEach((m, i) => m.classList.toggle("lit", run >= (have.length + i + 0.5) / all));
    };
  });

  // ---- The year: each month adds its hours to the count, then the busiest one and the shows you watched most ----
  scene("year", 3.4, (el) => {
    const bars = [...el.querySelectorAll(".yr-bars i")], tops = [...el.querySelectorAll(".yr-top")];
    const nums = [...el.querySelectorAll("[data-n]")];
    const hours = bars.map((b) => +b.dataset.h), total = hours.reduce((a, b) => a + b, 0);
    const count = (sum) => nums.forEach((n) => { const v = String(Math.round((n.dataset.n * sum) / total)); if (n.textContent !== v) n.textContent = v; });
    // A month under the pointer has the figures count to it; leaving counts back up to the year.
    const box = el.querySelector(".yr-bars");
    nums.forEach((n) => { n.style.minWidth = `${n.dataset.n.length}ch`; });
    let last = 0, month = -1, shown = total, stop = () => {};
    const pick = (i) => {
      if (i === month || last < 1) return;
      month = i;
      box.classList.toggle("picking", i >= 0);
      bars.forEach((b, k) => b.classList.toggle("pick", k === i));
      const from = shown, to = i < 0 ? total : hours[i];
      stop();
      stop = tween(320, (t) => { shown = lerp(from, to, t); count(shown); });
    };
    const under = (e) => Math.min(bars.length - 1, Math.floor(inside(e, box) * bars.length));
    box.addEventListener("pointermove", (e) => { if (e.pointerType === "mouse") pick(under(e)); });
    box.addEventListener("pointerleave", (e) => { if (e.pointerType === "mouse") pick(-1); });
    // A tap picks a month, and a second tap on it or one anywhere else lets go.
    box.addEventListener("click", (e) => { if (e.pointerType !== "mouse") pick(under(e) === month ? -1 : under(e)); });
    document.addEventListener("click", (e) => { if (month >= 0 && !box.contains(e.target)) pick(-1); });
    return (p) => {
      last = p;
      if (month >= 0 || shown !== total) return;
      let sum = 0;
      bars.forEach((b, i) => {
        const up = seg(p, 0.04 + i * 0.05, 0.16 + i * 0.05);
        sum += hours[i] * up;
        b.style.setProperty("--up", up.toFixed(4));
      });
      count(sum);
      el.classList.toggle("told", p >= 0.74);
      turn(tops, p, 0.74, 0.07);
    };
  });

  // ---- Watch together: the code shows, each friend opens the episode, and once all are ready it
  // plays for everyone. Sam pauses, everyone pauses. A click on any screen does the same. ----
  scene("room", 10, (el) => {
    const card = el, box = el.querySelector(".seats");
    const seats = [...el.querySelectorAll(".seat")];
    const film = box.querySelector(".film"), art = seats.map((s) => s.querySelector("canvas").getContext("2d"));
    const bars = box.querySelectorAll(".seat-bar i");
    const cur = box.querySelector(".cursor"), ring = box.querySelector(".ring");
    const JOIN = [-1, 0.06, 0.13, 0.2], PLAY = 0.33, clicks = [0.57, 0.73];
    let choice = null, playing = false;
    // One film for all four screens: each picture is taken from it once and copied to the others,
    // since the film can move on a frame between two draws.
    // "playing" can fire again while it plays, so one pending frame at most. The film has 24
    // pictures a second, so nothing is copied until the next one is due.
    let frame = 0, due = 0;
    const paint = () => {
      cancelAnimationFrame(frame);
      clearTimeout(due);
      if (film.readyState > 1) {
        art[0].drawImage(film, 0, 0, 640, 360);
        for (const c of art.slice(1)) c.drawImage(art[0].canvas, 0, 0);
        for (const b of bars) b.style.translate = `${((film.currentTime / film.duration) * 100 - 100).toFixed(2)}%`;
      }
      if (!film.paused) due = setTimeout(() => { frame = requestAnimationFrame(paint); }, (1 / 24 - (film.currentTime % (1 / 24))) * 1000);
    };
    film.addEventListener("playing", paint);
    const play = (on) => {
      if (on === playing) return;
      playing = on;
      box.classList.toggle("playing", on);
      if (on) { delete film.dataset.hold; if (film.dataset.seen) film.play().catch(() => {}); }
      else { film.dataset.hold = ""; film.pause(); }
    };
    let last = 0;
    seats.forEach((s) => s.addEventListener("click", (e) => {
      if (e.detail && !reduced) {
        const b = box.getBoundingClientRect(), to = `${(e.clientX - b.left) / dz}px ${(e.clientY - b.top) / dz}px`;
        ring.animate([{ translate: to, scale: 0.35, opacity: 0.9 }, { translate: to, scale: 1.6, opacity: 0 }], 450);
      }
      choice = film.paused; if (choice) playing = false; AB.film(film); film.dataset.seen = "1"; render(last);
    }));
    function render(p) {
      last = p;
      const q = choice === null ? p : 1;
      card.classList.toggle("shown", q >= 0.01);
      seats.forEach((s, i) => { s.classList.toggle("in", q >= JOIN[i]); s.classList.toggle("ready", i === 0 || q >= JOIN[i] + 0.08); });
      const on = choice === null ? p >= PLAY && !(p >= clicks[0] + 0.01 && p < clicks[1] + 0.01) : choice;
      box.classList.toggle("paused", !on && q >= PLAY);
      play(on);
      if (choice !== null || !wide.matches || reduced) { cur.style.opacity = 0; ring.style.opacity = 0; return; }
      const s = at(box, seats[1], 0.62, 0.55, dz);
      const xy = path([[PLAY, s[0] + 40, s[1] + 330], [clicks[0] - 0.03, ...s], [1, ...s]], p);
      place(cur, xy, p > PLAY && p < 0.95);
      ripple(ring, xy, p, clicks);
    }
    return render;
  });

  // ---- The end card: the beams burst from the logo ----
  scene("end", 1.6, (el) => {
    const fin = el.querySelector(".finale"), mark = el.querySelector(".end-mark");
    return (p) => {
      el.style.setProperty("--glow", seg(p, 0, 1).toFixed(3));
      const [x, y] = at(fin, mark);
      fin.style.setProperty("--cx", `${x.toFixed(1)}px`);
      fin.style.setProperty("--cy", `${y.toFixed(1)}px`);
    };
  });

  const still = reduced || !("IntersectionObserver" in window);
  for (const s of scenes) {
    s.p = still ? 1 : 0;
    s.render(s.p);
    // Fonts, pictures and the window can move things; a scene measures again when its size changes.
    if ("ResizeObserver" in window) new ResizeObserver(() => s.render(s.p)).observe(s.el);
  }
  if (still) return;

  // One clock for all of them. A scene that leaves the screen waits, and carries on when it is back.
  let frame = 0, then = 0;
  const tick = (now) => {
    const dt = Math.min(0.05, (now - then) / 1000);
    then = now;
    let busy = false;
    for (const s of scenes) {
      if (!s.on || s.p >= 1 || s.el.dataset.held !== undefined) continue;
      s.p = Math.min(1, s.p + dt / s.secs);
      if (s.p >= 1 && s.again !== undefined) s.p = s.again / s.secs;
      s.render(s.p);
      busy = true;
    }
    frame = busy ? requestAnimationFrame(tick) : 0;
  };
  // A scene starts once nearly all of it is on screen, so nothing important happens before it can be
  // seen. From then on it plays for as long as any of it shows, and waits only while all of it is gone.
  const steps = Array.from({ length: 41 }, (_, i) => i / 40);
  for (const s of scenes) {
    const vis = s.el.querySelector(".row-vis, .lt, .get-actions");
    let begun = false, near = false;
    const go = () => {
      s.on = begun && near;
      if (s.on && s.p < 1 && !frame) { then = performance.now(); frame = requestAnimationFrame(tick); }
    };
    new IntersectionObserver((es) => { near = es[es.length - 1].isIntersecting; go(); }, { rootMargin: "10% 0px" }).observe(vis);
    const start = new IntersectionObserver((es) => {
      const e = es[es.length - 1];
      if (e.intersectionRatio < 0.75 && e.intersectionRect.height / innerHeight < 0.75) return;
      start.disconnect();
      begun = true;
      go();
    }, { threshold: steps, rootMargin: "-68px 0px 0px 0px" });
    start.observe(vis);
  }
})();

// The films: each loads as its scene comes near and plays only while it is on screen or within half
// a window of it, unless its scene holds it (data-hold). With reduced motion they stay on their first picture.
AB.film = (v) => { if (!v.src) v.src = AB.ROOT + v.dataset.film; };
(() => {
  if (!("IntersectionObserver" in window) || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const near = new IntersectionObserver((seen) => seen.forEach(({ target: v, isIntersecting }) => {
    if (!isIntersecting) return;
    near.unobserve(v);
    AB.film(v);
    new IntersectionObserver((es) => {
      const e = es[es.length - 1];
      if (e.isIntersecting) v.dataset.seen = "1"; else delete v.dataset.seen;
      if (e.isIntersecting && v.dataset.hold === undefined) v.play().catch(() => {}); else v.pause();
    }, { rootMargin: "50% 0px" }).observe(v.closest(".seats") || v);
  }), { rootMargin: "100% 0px" });
  document.querySelectorAll("video[data-film]").forEach((v) => near.observe(v));
})();

// Prototype: the end card's light drawn by a shader instead of CSS. One canvas fills the finale and
// draws its beams as real light: each a soft core with a wide halo, added together where they
// cross, with light running along them, a bloom behind the logo and the fade at the top and bottom,
// all on the GPU. The CSS beams stay underneath as the fallback, and ?finale=css forces them.
(() => {
  const fin = document.querySelector(".finale");
  const end = document.querySelector('[data-scene="end"]');
  if (!fin || !end || new URLSearchParams(location.search).get("finale") === "css") return;
  // Reduced motion keeps the still CSS beams; the shader's light runs along them all the time.
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const canvas = document.createElement("canvas");
  canvas.className = "finale-gl";
  canvas.dataset.js = "";
  const st = AB.light.stage(canvas, fin, draw);
  if (!st) return;
  const { gl } = st;
  // A quad: across the whole canvas, or `box` (middle and half size) lying along the beams.
  const vs = `attribute vec2 a; uniform vec4 box; uniform vec2 view; uniform float turn;
void main() {
  vec2 d = a * 2.0 - 1.0;
  float a0 = -0.5235988 + turn;
  vec2 q = box.xy + d.x * box.z * vec2(cos(a0), sin(a0)) + d.y * box.w * vec2(-sin(a0), cos(a0));
  gl_Position = box.z > 0.0 ? vec4(q.x / view.x * 2.0 - 1.0, 1.0 - q.y / view.y * 2.0, 0.0, 1.0) : vec4(d, 0.0, 1.0);
}`;
  // Beams: offset across the beam (px), core width (px), brightness. The same seven as the CSS ones.
  const beams = [[0, 2.2, 1], [-46, 1.4, 0.7], [52, 1.7, 0.8], [-110, 9, 0.35], [120, 12, 0.3], [-190, 1.4, 0.5], [210, 1.7, 0.45]];
  const fs = `uniform float run; uniform vec2 res; uniform vec2 c; uniform float glow; uniform float t; uniform float dpr;
uniform float turn; uniform vec3 m; uniform float wave;
vec2 D, N;
float beam(vec2 p, float off, float w, float a, float i, float L) {
  float k = clamp(glow * 1.8 - i * 0.12, 0.0, 1.0);
  if (k <= 0.0) return 0.0;
  float along = dot(p, D), across = dot(p, N) - off;
  float reach = k * L;
  float ends = 1.0 - smoothstep(reach * 0.35, reach, abs(along));
  float core = exp(-across * across / (w * w));
  float halo = exp(-abs(across) / (w * 3.0 + 3.0)) * 0.1;
  float g = fract(t / (4.0 + i * 0.9) + i * 0.137);
  float gp = (g * 2.4 - 1.2) * reach;
  float glint = exp(-pow((along - gp) / 90.0, 2.0)) * (core * 2.2 + halo * 1.5) * run;
  return (core + halo + glint) * a * k * ends;
}
void main() {
  float a0 = -0.5235988 + turn;
  D = vec2(cos(a0), sin(a0));
  N = vec2(-D.y, D.x);
  vec2 px = vec2(gl_FragCoord.x, res.y - gl_FragCoord.y) / dpr;
  vec2 size = res / dpr;
  vec2 p = px - c;
  float L = length(size);
  float s = 0.0;
${beams.map(([o, w, a], i) => `  s += beam(p, ${o.toFixed(1)}, ${w.toFixed(1)}, ${a.toFixed(2)}, ${i}.0, L);`).join("\n")}
  // Brighter under the pointer, and where a click's wave is passing
  s *= 1.0 + m.z * 1.4 * exp(-dot(px - m.xy, px - m.xy) / 26000.0);
  float d = (length(p) - wave) / 70.0;
  s *= 1.0 + 4.0 * exp(-d * d) * step(0.0, wave) * exp(-wave / 900.0);
  float R = 0.3 * min(size.x, size.y);
  float bloom = exp(-dot(p, p) / (R * R)) * 0.16 * glow;
  vec3 gold = vec3(1.0, 0.76, 0.02);
  vec3 col = gold * (s * 0.9 + bloom) + vec3(1.0, 0.95, 0.8) * max(s - 0.8, 0.0) * 0.6;
  col = 1.0 - exp(-col * 1.4);
  float y = px.y / size.y;
  float fade = smoothstep(0.12, 0.42, y) * (1.0 - smoothstep(0.72, 1.0, y));
  col *= fade;
  float a = clamp(max(col.r, max(col.g, col.b)), 0.0, 1.0);
  gl_FragColor = vec4(col, a);
}`;
  const lights = AB.light.program(gl, vs, fs);
  const copy = AB.light.program(gl, "attribute vec2 a; varying vec2 uv; void main() { uv = a; gl_Position = vec4(a * 2.0 - 1.0, 0.0, 1.0); }",
    "uniform sampler2D art; varying vec2 uv; void main() { gl_FragColor = texture2D(art, uv); }");
  if (!lights || !copy) { st.stop(); return; }
  AB.light.square(gl);
  const U = lights.u;
  // The light without its glints, kept as a picture: while nothing else moves only they are drawn anew.
  const still = gl.createTexture(), desk = gl.createFramebuffer();
  gl.bindTexture(gl.TEXTURE_2D, still);
  for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  fin.prepend(canvas);
  fin.classList.add("gl");
  let dpr = 1;
  const fit = () => {
    dpr = Math.min(devicePixelRatio || 1, 1.5);
    const w = Math.round(fin.clientWidth * dpr), h = Math.round(fin.clientHeight * dpr);
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; gl.viewport(0, 0, w, h); }
  };
  // The beams swing a little toward the pointer and brighten under it, and a click on the logo
  // sends a wave of light out along them.
  const aim = { x: 0, y: 0, k: 0 }, lit = { turn: 0, x: 0, y: 0, k: 0 };
  let struck = -1;
  end.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "mouse") return;
    const b = fin.getBoundingClientRect(), z = b.width / fin.clientWidth || 1;
    aim.x = (e.clientX - b.left) / z;
    aim.y = (e.clientY - b.top) / z;
    if (!aim.k && lit.k < 0.02) { lit.x = aim.x; lit.y = aim.y; }
    aim.k = 1;
    st.wake();
  });
  end.addEventListener("pointerleave", () => { aim.k = 0; st.wake(); });
  end.querySelector(".end-mark").addEventListener("click", () => { struck = performance.now(); st.wake(); });
  let t = 0, was = "", kept = "", bare = false;
  function draw(now, dt, flow) {
    fit();
    t += flow / 1000;
    const glow = parseFloat(end.style.getPropertyValue("--glow")) || 0;
    const cx = parseFloat(fin.style.getPropertyValue("--cx")) || fin.clientWidth / 2;
    const cy = parseFloat(fin.style.getPropertyValue("--cy")) || fin.clientHeight / 2;
    const w = canvas.width / dpr, h = canvas.height / dpr, L = Math.hypot(w, h);
    // sin(2d) is the same for both ends of a beam, so it never jumps as the pointer goes round
    const dx = aim.x - cx, dy = aim.y - cy;
    const lean = aim.k * Math.min(1, Math.hypot(dx, dy) / 260) * 0.2 * Math.sin(2 * (Math.atan2(dy, dx) + Math.PI / 6));
    // Toward its aim by a share every 60th of a second, and all the way once nobody could tell
    const near = (v, to, share, end_) => (Math.abs(to - v) < end_ ? to : to + (v - to) * (1 - share) ** (dt / 16.67));
    lit.turn = near(lit.turn, lean, 0.06, 0.0002);
    for (const k of ["x", "y", "k"]) lit[k] = near(lit[k], aim[k], 0.12, k === "k" ? 0.002 : 0.3);
    const wave = struck < 0 ? -1 : (now - struck) * 1.5;
    if (wave > 3600) struck = -1;
    const state = [glow, cx, cy, canvas.width, canvas.height, lit.turn, lit.k && [lit.x, lit.y, lit.k], wave].join();
    gl.useProgram(lights.p);
    gl.uniform2f(U.res, canvas.width, canvas.height);
    gl.uniform2f(U.view, w, h);
    gl.uniform2f(U.c, cx, cy);
    gl.uniform1f(U.glow, glow);
    gl.uniform1f(U.t, t);
    gl.uniform1f(U.dpr, dpr);
    gl.uniform1f(U.turn, lit.turn);
    gl.uniform3f(U.m, lit.x, lit.y, lit.k);
    gl.uniform1f(U.wave, Math.max(-1, wave));
    gl.uniform4f(U.box, 0, 0, 0, 0);
    gl.uniform1f(U.run, 1);
    if (state !== was) {
      // The light is opening, or answering the visitor: all of it changes
      was = state;
      bare = false;
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      return true;
    }
    if (kept !== state) {
      kept = state;
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, canvas.width, canvas.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, desk);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, still, 0);
      gl.uniform1f(U.run, 0);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      gl.uniform1f(U.run, 1);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      bare = false;
    }
    // Each glint where the shader puts it, if any of it is within half a window of the screen
    const page = fin.getBoundingClientRect(), top = -page.top - innerHeight / 2, foot = Math.min(h, innerHeight * 1.5 - page.top);
    const a0 = lit.turn - Math.PI / 6, C = Math.cos(a0), S = Math.sin(a0);
    const spots = beams.flatMap(([off, wide], i) => {
      const k = Math.min(1, Math.max(0, glow * 1.8 - i * 0.12)), g = (t / (4 + i * 0.9) + i * 0.137) % 1, gp = (g * 2.4 - 1.2) * k * L;
      const x = cx + gp * C - off * S, y = cy + gp * S + off * C, long = 270, tall = 4 * (wide * 3 + 3);
      const rx = long * Math.abs(C) + tall * Math.abs(S), ry = long * Math.abs(S) + tall * Math.abs(C);
      return k > 0 && Math.abs(gp) < k * L + long && x > -rx && x < w + rx && y > top - ry && y < foot + ry ? [[x, y, long, tall]] : [];
    });
    if (!spots.length && bare) return false;
    bare = !spots.length;
    gl.useProgram(copy.p);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.useProgram(lights.p);
    for (const s of spots) { gl.uniform4f(U.box, ...s); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); }
    return false;
  }
  addEventListener("scroll", st.wake, { passive: true });
  addEventListener("resize", st.wake);
  st.lost(() => fin.classList.remove("gl"));
})();
