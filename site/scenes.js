// Scroll scenes: the page plays like a product video, and the scroll bar is its timeline.
// Each [data-scene] is a tall block whose .scene-pin sticks to the screen while the block scrolls
// past; how far it has scrolled is the scene's progress p, from 0 to 1, and its render(p) sets
// the frame. Every frame is a pure function of p, so scrolling back plays the scene backwards.
// Nothing here takes over scrolling itself: the page scrolls natively, the scenes only follow.
// With reduced motion the blocks are as tall as their content and show their last frame.
(() => {
  if (!document.querySelector("[data-scene]")) return;
  document.documentElement.classList.add("scenes");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const wide = matchMedia("(min-width: 761px)");
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  // 0 to 1 across [a, b], eased in and out
  const seg = (p, a, b) => { const t = clamp((p - a) / (b - a)); return t * t * (3 - 2 * t); };
  const lerp = (a, b, t) => a + (b - a) * t;
  // How much the sections grow in a big window (scenes.css): the window against 1440 x 900.
  let dz = 1;
  const zoom = () => {
    dz = clamp(Math.min(innerWidth / 1440, innerHeight / 900), 1, 1.6);
    document.documentElement.style.setProperty("--dz", dz.toFixed(3));
  };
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
  const ripple = (ring, xy, p, clicks) => {
    const c = clicks.find((p0) => p >= p0 && p < p0 + CLICK);
    if (c === undefined) { ring.style.opacity = 0; return; }
    const t = (p - c) / CLICK;
    ring.style.translate = `${xy[0].toFixed(1)}px ${xy[1].toFixed(1)}px`;
    ring.style.scale = (0.35 + 1.25 * t).toFixed(3);
    ring.style.opacity = (0.9 * (1 - t)).toFixed(3);
  };
  // Shows each element of a list in turn, from `from`, one every `step`.
  const turn = (els, p, from, step, name = "in") => els.forEach((e, i) => e.classList.toggle(name, p >= from + i * step));

  const scenes = [];
  const scene = (name, setup) => {
    const el = document.querySelector(`[data-scene="${name}"]`);
    if (!el) return;
    const render = setup(el);
    if (render) scenes.push({ el, render, last: -1 });
  };

  // ---- The scan: each file is found, waits on a spinner, gets a blank card, then its show ----
  scene("scan", (el) => {
    const files = [...el.querySelectorAll(".sf")];
    const cards = [...el.querySelectorAll(".sp")];
    return (p) => files.forEach((f, i) => {
      const t0 = 0.06 + i * 0.12;
      const st = p < t0 ? "" : p < t0 + 0.04 ? "found" : p < t0 + 0.1 ? "blank" : "done";
      f.dataset.st = st;
      cards[i].dataset.st = st;
    });
  });

  // ---- The tour: Home, a click on Library, a click into a show, a click on Continue ----
  scene("tour", (el) => {
    const win = el.querySelector(".tour-window");
    const [home, library, series] = [...el.querySelectorAll(".tw-shot")];
    const tabs = [...el.querySelectorAll(".tour-tabs button")];
    const rail = [...el.querySelectorAll(".tw-rail i[data-for]")];
    const pick = el.querySelector(".tw-pick");
    const cur = el.querySelector(".cursor");
    const ring = el.querySelector(".ring");
    const cone = document.getElementById("cone");
    const libIcon = el.querySelector('.tw-rail i[data-for="library"]');
    // Each screen fades in over a short stretch after its click; a heading on the left jumps there.
    const clicks = [0.26, 0.54, 0.84];
    const fade = (p, c) => seg(p, c + 0.01, c + 0.05);
    const starts = { home: 0, library: clicks[0] + 0.03, series: clicks[1] + 0.03 };
    let shown = "";

    // The light runs from the lit heading's dot to the window's left edge. The stage is zoomed in
    // a big window, so page pixels are turned back into its own.
    function aim() {
      const active = tabs.find((t) => t.hasAttribute("aria-current"));
      if (!active || !cone || getComputedStyle(cone.parentElement).display === "none") return;
      const box = cone.getBoundingClientRect(), t = active.getBoundingClientRect(), w = win.getBoundingClientRect();
      const X = (v) => (v - box.left) / dz, Y = (v) => (v - box.top) / dz;
      const x0 = X(t.right) + 14, y0 = Y(t.top + t.height / 2), x1 = X(w.left);
      cone.style.clipPath = `polygon(${x0.toFixed(1)}px ${(y0 - 3).toFixed(1)}px, ${x1.toFixed(1)}px ${Y(w.top).toFixed(1)}px, ${x1.toFixed(1)}px ${Y(w.bottom).toFixed(1)}px, ${x0.toFixed(1)}px ${(y0 + 3).toFixed(1)}px)`;
    }
    function screen(key) {
      if (key === shown) return;
      shown = key;
      tabs.forEach((b) => (b.dataset.screen === key ? b.setAttribute("aria-current", "step") : b.removeAttribute("aria-current")));
      rail.forEach((i) => i.classList.toggle("on", i.dataset.for === (key === "series" ? "library" : key)));
      aim();
    }
    tabs.forEach((b) => b.addEventListener("click", () => {
      const p = starts[b.dataset.screen] + (b.dataset.screen === "home" ? 0 : 0.03);
      if (reduced) { render(p); return; }
      const r = el.getBoundingClientRect();
      scrollTo({ top: scrollY + r.top + p * (el.offsetHeight - innerHeight) + 1, behavior: "smooth" });
    }));
    addEventListener("resize", aim);
    document.fonts && document.fonts.ready.then(aim);

    function render(p) {
      const toLib = fade(p, clicks[0]), toShow = fade(p, clicks[1]);
      library.style.opacity = toLib;
      pick.style.opacity = toLib;
      series.style.opacity = toShow;
      screen(p < starts.library ? "home" : p < starts.series ? "library" : "series");
      pick.classList.toggle("down", p >= clicks[1] - 0.02 && p < starts.series);
      if (!wide.matches || reduced) { cur.style.opacity = 0; ring.style.opacity = 0; return; }
      const W = win.clientWidth, H = win.clientHeight;
      const lib = at(win, libIcon, 0.5, 0.5, dz), tile = at(win, pick, 0.5, 0.45, dz);
      const go = at(win, series, 0.27, 0.463, dz);
      const xy = path([[0.03, W * 0.78, H * 0.92], [clicks[0] - 0.03, ...lib], [clicks[0] + 0.06, ...lib],
        [clicks[1] - 0.03, ...tile], [clicks[1] + 0.06, ...tile], [clicks[2] - 0.03, ...go]], p);
      place(cur, xy, p > 0.02);
      ripple(ring, xy, p, clicks);
    }
    return render;
  });

  // ---- The player: audio to Japanese, then subtitles on ----
  scene("player", (el) => {
    const player = el.querySelector(".player");
    const stage = el.querySelector(".pl-stage");
    const cur = stage.querySelector(".cursor"), ring = stage.querySelector(".ring");
    const bAudio = stage.querySelector(".b-audio"), bSubs = stage.querySelector(".b-subs");
    const mAudio = stage.querySelector(".t-audio"), mSubs = stage.querySelector(".t-subs");
    const [jp, en] = mAudio.querySelectorAll(".tr");
    const subs = [...mSubs.querySelectorAll(".tr")];
    // Page pixels per stage pixel: the player's own scale times the big-window zoom.
    const k = () => player.getBoundingClientRect().width / 960;
    // Each menu opens right above its own button.
    const anchor = () => [[mAudio, bAudio], [mSubs, bSubs]].forEach(([m, b]) => {
      const [x] = at(stage, b, 1, 0, k());
      m.style.left = `${(x - m.offsetWidth + 6).toFixed(1)}px`;
    });
    anchor();
    if ("ResizeObserver" in window) new ResizeObserver(anchor).observe(player);
    // Clicks: audio button, Japanese, subtitle button, English full.
    const clicks = [0.16, 0.32, 0.52, 0.68];
    return (p) => {
      stage.style.setProperty("--played", `${lerp(33.8, 35.2, p).toFixed(2)}%`);
      const audioOpen = p >= clicks[0] + 0.02 && p < clicks[1] + 0.06, subsOpen = p >= clicks[2] + 0.02 && p < clicks[3] + 0.06;
      const japanese = p >= clicks[1] + 0.01, subsOn = p >= clicks[3] + 0.01;
      mAudio.classList.toggle("open", audioOpen);
      mSubs.classList.toggle("open", subsOpen);
      bAudio.classList.toggle("open", audioOpen);
      bSubs.classList.toggle("open", subsOpen);
      bSubs.classList.toggle("lit", subsOn);
      jp.classList.toggle("is-on", japanese);
      en.classList.toggle("is-on", !japanese);
      subs[0].classList.toggle("is-on", subsOn);
      subs[2].classList.toggle("is-on", !subsOn);
      if (reduced) { cur.style.opacity = 0; ring.style.opacity = 0; return; }
      const K = k();
      const a = at(stage, bAudio, 0.5, 0.5, K), s = at(stage, bSubs, 0.5, 0.5, K);
      const j = at(stage, jp, 0.3, 0.5, K), f = at(stage, subs[0], 0.3, 0.5, K);
      const xy = path([[0.03, 640, 300], [clicks[0] - 0.02, ...a], [clicks[0] + 0.05, ...a], [clicks[1] - 0.02, ...j], [clicks[1] + 0.06, ...j],
        [clicks[2] - 0.02, ...s], [clicks[2] + 0.05, ...s], [clicks[3] - 0.02, ...f], [clicks[3] + 0.08, ...f], [0.92, 700, 330]], p);
      place(cur, xy, p > 0.02 && p < 0.9);
      ripple(ring, xy, p, clicks);
    };
  });

  // ---- Trackers: the episode plays past 85%, turns Watched, and each list counts it ----
  scene("sync", (el) => {
    const card = el.querySelector(".mark");
    const rows = [...el.querySelectorAll(".mk-row")];
    return (p) => {
      card.style.setProperty("--seek", `${lerp(70, 100, seg(p, 0.05, 0.4)).toFixed(1)}%`);
      card.dataset.st = p < 0.22 ? "" : "watched";
      rows.forEach((r, i) => {
        const a = 0.32 + i * 0.1;
        r.dataset.st = p < a ? "" : p < a + 0.14 ? "syncing" : "synced";
      });
    };
  });

  // ---- Sequels: the seasons you have, then light runs down the line and wakes the rest ----
  scene("chain", (el) => {
    const line = el.querySelector(".bl");
    const have = [...el.querySelectorAll(".bl-stop:not(.missing)")];
    const missing = [...el.querySelectorAll(".bl-stop.missing")];
    const all = have.length + missing.length;
    return (p) => {
      turn(have, p, 0.04, 0.06);
      const run = seg(p, 0.28, 0.8);
      line.style.setProperty("--run", run.toFixed(4));
      line.style.setProperty("--glow", Math.min(1, run * 12, (1 - run) * 12).toFixed(3));
      missing.forEach((m) => m.classList.toggle("in", p >= 0.24));
      // A season wakes as the light passes its place on the line.
      missing.forEach((m, i) => m.classList.toggle("lit", run >= (have.length + i + 0.5) / all));
    };
  });

  // ---- Casting: the devices come up, the lines reach the TV, and the TV plays ----
  scene("cast", (el) => {
    const devs = [...el.querySelectorAll(".dev")];
    const box = el.querySelector(".cast-scene");
    return (p) => {
      turn(devs, p, 0.04, 0.07);
      box.style.setProperty("--lines", seg(p, 0.24, 0.36).toFixed(3));
      box.style.setProperty("--tv", seg(p, 0.34, 0.5).toFixed(3));
      box.style.setProperty("--rx", seg(p, 0.46, 0.56).toFixed(3));
      box.style.setProperty("--at", `${lerp(30, 46, seg(p, 0.3, 1)).toFixed(1)}%`);
    };
  });

  // ---- Watch together: the room connects and everyone comes in, Kai last ----
  scene("room", (el) => {
    const room = el.querySelector(".room2");
    const people = [...el.querySelectorAll(".r2-people li")];
    return (p) => {
      room.classList.toggle("live", p >= 0.06);
      room.classList.toggle("show", p >= 0.12);
      turn(people, p, 0.2, 0.12);
      people[people.length - 1].classList.toggle("ready", p >= 0.62);
    };
  });

  // ---- The end card: the beams light up behind the logo, then it rests ----
  scene("end", (el) => (p) => el.style.setProperty("--glow", seg(p, 0, 0.45).toFixed(3)));

  if (!scenes.length) return;
  if (reduced) { scenes.forEach((s) => s.render(1)); return; }

  let frame = 0;
  function tick() {
    frame = 0;
    for (const s of scenes) {
      const r = s.el.getBoundingClientRect();
      if (r.bottom < -innerHeight || r.top > innerHeight * 2) continue;
      const p = clamp(-r.top / Math.max(1, s.el.offsetHeight - innerHeight));
      if (Math.abs(p - s.last) < 0.0005) continue;
      s.last = p;
      s.el.style.setProperty("--p", p.toFixed(4));
      s.render(p);
    }
  }
  const ask = () => { if (!frame) frame = requestAnimationFrame(tick); };
  addEventListener("scroll", ask, { passive: true });
  addEventListener("resize", () => { scenes.forEach((s) => (s.last = -1)); ask(); });
  wide.addEventListener("change", () => { scenes.forEach((s) => (s.last = -1)); ask(); });
  tick();
})();
