// Scroll scenes: the page plays like a product video, and the scroll bar is its timeline.
// Each [data-scene] is a tall block whose .scene-pin sticks to the screen while the block scrolls
// past; how far it has scrolled is the scene's progress p, from 0 to 1, and its render(p) sets
// the frame. Nothing here takes over scrolling itself: the page scrolls natively, the scenes only
// follow. With reduced motion the blocks are as tall as their content and show their last frame.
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
  // The point inside `box` at the centre of `el` (or at fx, fy of it), in box pixels divided by k.
  const at = (box, el, fx = 0.5, fy = 0.5, k = 1) => {
    const b = box.getBoundingClientRect(), r = el.getBoundingClientRect();
    return [(r.left - b.left + r.width * fx) / k, (r.top - b.top + r.height * fy) / k];
  };
  // A cursor path: stops [p, x, y] with eased travel between them.
  const path = (stops, p) => {
    if (p <= stops[0][0]) return stops[0].slice(1);
    for (let i = 1; i < stops.length; i++) {
      const [p1, x1, y1] = stops[i], [p0, x0, y0] = stops[i - 1];
      if (p <= p1) { const t = seg(p, p0, p1); return [lerp(x0, x1, t), lerp(y0, y1, t)]; }
    }
    return stops[stops.length - 1].slice(1);
  };
  const place = (cur, [x, y], show, down) => {
    cur.style.translate = `${x.toFixed(1)}px ${y.toFixed(1)}px`;
    cur.classList.toggle("on", show);
    cur.classList.toggle("down", !!down);
  };

  const scenes = [];
  const scene = (name, setup) => {
    const el = document.querySelector(`[data-scene="${name}"]`);
    if (!el) return;
    const render = setup(el);
    if (render) scenes.push({ el, render, last: -1 });
  };

  // ---- The tour: Home, then a click on Library, then a click into a show ----
  scene("tour", (el) => {
    const win = el.querySelector(".tour-window");
    const shots = [...el.querySelectorAll(".tw-shot")];
    const tabs = [...el.querySelectorAll(".tour-tabs button")];
    const rail = [...el.querySelectorAll(".tw-rail i[data-for]")];
    const pick = el.querySelector(".tw-pick");
    const cur = el.querySelector(".cursor");
    const cone = document.getElementById("cone");
    const libIcon = el.querySelector('.tw-rail i[data-for="library"]');
    // Where each screen starts on the timeline; a heading on the left jumps there.
    const starts = { home: 0, library: 0.33, series: 0.63 };
    let shown = "";

    function aim() {
      const active = tabs.find((t) => t.hasAttribute("aria-current"));
      if (!active || !cone || getComputedStyle(cone.parentElement).display === "none") return;
      const box = cone.getBoundingClientRect(), t = active.getBoundingClientRect(), w = win.getBoundingClientRect();
      const x0 = t.right + 14 - box.left, y0 = t.top + t.height / 2 - box.top, x1 = w.left + 30 - box.left;
      cone.style.clipPath = `polygon(${x0}px ${y0 - 3}px, ${x1}px ${w.top - box.top}px, ${x1}px ${w.bottom - box.top}px, ${x0}px ${y0 + 3}px)`;
    }
    function screen(key) {
      if (key === shown) return;
      shown = key;
      shots.forEach((s) => s.classList.toggle("on", s.dataset.screen === key));
      tabs.forEach((b) => (b.dataset.screen === key ? b.setAttribute("aria-current", "step") : b.removeAttribute("aria-current")));
      rail.forEach((i) => i.classList.toggle("on", i.dataset.for === (key === "series" ? "library" : key)));
      aim();
    }
    tabs.forEach((b) => b.addEventListener("click", () => {
      const p = starts[b.dataset.screen] + (b.dataset.screen === "home" ? 0 : 0.02);
      if (reduced) { render(p); return; }
      const r = el.getBoundingClientRect();
      scrollTo({ top: scrollY + r.top + p * (el.offsetHeight - innerHeight) + 1, behavior: "smooth" });
    }));
    addEventListener("resize", aim);
    document.fonts && document.fonts.ready.then(aim);

    function render(p) {
      screen(p < starts.library ? "home" : p < starts.series ? "library" : "series");
      const pressed = p >= 0.555 && p < starts.series;
      pick.classList.toggle("on", p >= starts.library && p < starts.series);
      pick.classList.toggle("down", pressed);
      if (!wide.matches || reduced) { cur.classList.remove("on"); return; }
      const W = win.clientWidth, H = win.clientHeight;
      const lib = at(win, libIcon, 0.5, 0.5, dz), tile = at(win, pick, 0.5, 0.45, dz);
      const go = at(win, shots[2], 0.305, 0.463, dz);
      place(cur, path([[0.04, W * 0.78, H * 0.92], [0.27, ...lib], [starts.library + 0.04, ...lib], [0.53, ...tile], [starts.series + 0.03, ...tile], [0.86, ...go]], p),
        p > 0.03 && p < 0.97, (p >= 0.28 && p < starts.library) || pressed);
    }
    return render;
  });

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

  // ---- The player: audio to Japanese, then subtitles on ----
  scene("player", (el) => {
    const player = el.querySelector(".player");
    const stage = el.querySelector(".pl-stage");
    const cur = stage.querySelector(".cursor");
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
    return (p) => {
      stage.style.setProperty("--played", `${lerp(33.8, 35.2, p).toFixed(2)}%`);
      const audioOpen = p >= 0.2 && p < 0.4, subsOpen = p >= 0.55 && p < 0.76;
      const japanese = p >= 0.34, subsOn = p >= 0.7;
      mAudio.classList.toggle("open", audioOpen);
      mSubs.classList.toggle("open", subsOpen);
      bAudio.classList.toggle("open", audioOpen);
      bSubs.classList.toggle("open", subsOpen);
      bSubs.classList.toggle("lit", subsOn);
      jp.classList.toggle("is-on", japanese);
      en.classList.toggle("is-on", !japanese);
      subs[0].classList.toggle("is-on", subsOn);
      subs[2].classList.toggle("is-on", !subsOn);
      if (reduced) { cur.classList.remove("on"); return; }
      const K = k();
      const a = at(stage, bAudio, 0.5, 0.5, K), s = at(stage, bSubs, 0.5, 0.5, K);
      const j = at(stage, jp, 0.3, 0.5, K), f = at(stage, subs[0], 0.3, 0.5, K);
      place(cur, path([[0.04, 640, 300], [0.17, ...a], [0.22, ...a], [0.31, ...j], [0.4, ...j], [0.52, ...s], [0.57, ...s], [0.66, ...f], [0.76, ...f], [0.92, 700, 330]], p),
        p > 0.03 && p < 0.9, (p >= 0.17 && p < 0.2) || (p >= 0.31 && p < 0.34) || (p >= 0.52 && p < 0.55) || (p >= 0.66 && p < 0.7));
    };
  });

  // ---- AniList: the episode plays past 85%, turns Watched, and AniList counts it ----
  scene("sync", (el) => {
    const card = el.querySelector(".mark");
    return (p) => {
      card.style.setProperty("--seek", `${lerp(70, 100, seg(p, 0.05, 0.55)).toFixed(1)}%`);
      card.dataset.st = p < 0.33 ? "" : p < 0.5 ? "watched" : p < 0.66 ? "syncing" : "synced";
    };
  });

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
