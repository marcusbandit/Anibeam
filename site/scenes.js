// Scroll scenes: the page plays like a product video, and the scroll bar is its timeline.
// Each [data-scene] is a tall block whose .scene-pin sticks to the screen while the block scrolls
// past; how far it has scrolled is the scene's progress p, from 0 to 1, and its render(p) sets
// the frame. Every frame is a pure function of p, so scrolling back plays the scene backwards.
// Nothing here takes over scrolling itself: the page scrolls natively, the scenes only follow.
// With reduced motion the blocks are as tall as their content and show their last frame.
// Where the page-long spine's lit part ends, as a share of the window height; the end card bursts
// when its logo reaches this line.
const SPINE_AT = 0.75;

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
  // A scene: `ease` is how much of the window the slowdown takes at each end of the hold, and a
  // `live` scene renders on every scroll near it, before and after its hold too.
  const scene = (name, setup, { ease = 0.32, live = false } = {}) => {
    const el = document.querySelector(`[data-scene="${name}"]`);
    if (!el) return;
    const render = setup(el);
    if (render) scenes.push({ el, render, last: -1, peak: 0, ease, live });
  };
  // Each feature's stage beams sweep in (redesign.css) the first time its scene is reached.
  const stage = (el, p) => { if (p > 0) el.querySelector(".feat")?.classList.add("in"); };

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
    // A click on a heading shows its screen at once and never moves the page; the pointer steps
    // aside. If the screen clicked is the one the scroll is on anyway, the next scroll hands back
    // to the scroll; otherwise the choice holds until the tour leaves the screen, and the tour is
    // back on its scroll when it comes into view again.
    let chosen = null, handBack = false, lastP = 0;
    const scripted = (p) => (p < starts.library ? "home" : p < starts.series ? "library" : "series");
    tabs.forEach((b) => b.addEventListener("click", () => {
      chosen = b.dataset.screen;
      handBack = chosen === scripted(lastP);
      render(lastP, true);
    }));
    if ("IntersectionObserver" in window) new IntersectionObserver(([e]) => {
      if (!e.isIntersecting && chosen) { chosen = null; render(lastP); }
    }).observe(el);
    addEventListener("resize", aim);
    document.fonts && document.fonts.ready.then(aim);

    function render(p, clicked = false) {
      if (!clicked && chosen && handBack && p !== lastP) chosen = null;
      lastP = p;
      stage(el, p);
      if (chosen) {
        library.style.opacity = chosen === "library" ? 1 : 0;
        series.style.opacity = chosen === "series" ? 1 : 0;
        pick.style.opacity = 0;
        pick.classList.remove("down");
        screen(chosen);
        cur.style.opacity = 0;
        ring.style.opacity = 0;
        return;
      }
      const toLib = fade(p, clicks[0]), toShow = fade(p, clicks[1]);
      library.style.opacity = toLib;
      pick.style.opacity = toLib;
      series.style.opacity = toShow;
      screen(scripted(p));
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

  // Draws the line `path` from a to b, in the box's own pixels, as a curve or a straight line.
  const wire = (path, [x1, y1], [x2, y2], curve) => {
    const f = (v) => v.toFixed(1), my = (y1 + y2) / 2;
    path.setAttribute("d", curve ? `M${f(x1)} ${f(y1)} C${f(x1)} ${f(my)}, ${f(x2)} ${f(my)}, ${f(x2)} ${f(y2)}` : `M${f(x1)} ${f(y1)} L${f(x2)} ${f(y2)}`);
  };
  const fit = (svg, box) => svg.setAttribute("viewBox", `0 0 ${box.clientWidth} ${box.clientHeight}`);

  // Light beams between two points: a line that fades out at both ends, drawn in with the scroll,
  // and once drawn a short light that keeps running along it. Each end of each beam takes its
  // gradient from the beam's own two points.
  const NS = "http://www.w3.org/2000/svg";
  let gid = 0;
  const beams = (svg, n) => {
    svg.querySelectorAll("path").forEach((x) => x.remove());
    const defs = document.createElementNS(NS, "defs");
    svg.prepend(defs);
    const make = (cls, stops) => {
      const g = document.createElementNS(NS, "linearGradient");
      g.id = `beam-${gid++}`;
      g.setAttribute("gradientUnits", "userSpaceOnUse");
      for (const [o, a] of stops) {
        const st = document.createElementNS(NS, "stop");
        st.setAttribute("offset", o);
        st.setAttribute("stop-color", cls === "beam-run" ? "#fff6d0" : "#fdc901");
        st.setAttribute("stop-opacity", a);
        g.append(st);
      }
      defs.append(g);
      const path = document.createElementNS(NS, "path");
      path.setAttribute("class", cls);
      path.setAttribute("pathLength", "1");
      path.setAttribute("stroke", `url(#${g.id})`);
      svg.append(path);
      return { path, g };
    };
    // The running light is a soft band in its own gradient, slid along the beam: bright in the
    // middle and fading to nothing on both sides, so it has no hard ends.
    return Array.from({ length: n }, (_, i) => {
      const run = make("beam-run", [[0, 0], [0.38, 0], [0.47, 0.55], [0.5, 1], [0.53, 0.55], [0.62, 0], [1, 0]]);
      const slide = document.createElementNS(NS, "animateTransform");
      slide.setAttribute("attributeName", "gradientTransform");
      slide.setAttribute("type", "translate");
      slide.setAttribute("dur", `${(2.4 + (i % 3) * 0.35).toFixed(2)}s`);
      slide.setAttribute("repeatCount", "indefinite");
      run.g.append(slide);
      return { line: make("beam-line", [[0, 0], [0.18, 0.75], [0.5, 1], [0.82, 0.75], [1, 0]]), run, slide };
    });
  };
  const aimBeam = (b, A, B, curve) => {
    for (const { path, g } of [b.line, b.run]) {
      wire(path, A, B, curve);
      g.setAttribute("x1", A[0].toFixed(1)); g.setAttribute("y1", A[1].toFixed(1));
      g.setAttribute("x2", B[0].toFixed(1)); g.setAttribute("y2", B[1].toFixed(1));
    }
    // The band slides from just before the start to just past the end of the beam.
    const dx = (B[0] - A[0]) * 0.62, dy = (B[1] - A[1]) * 0.62;
    const values = `${(-dx).toFixed(1)} ${(-dy).toFixed(1)}; ${dx.toFixed(1)} ${dy.toFixed(1)}`;
    if (b.slide.getAttribute("values") !== values) b.slide.setAttribute("values", values);
  };
  const drawBeam = (b, k) => {
    b.line.path.style.strokeDashoffset = (1 - k).toFixed(4);
    b.run.path.classList.toggle("live", k >= 1);
  };

  // ---- Tailscale: the computer with the library reaches the laptop, phone and tablet below it ----
  scene("tail", (el) => {
    const box = el.querySelector(".tailnet");
    const svg = box.querySelector(".tn-wires");
    const devs = [...box.querySelectorAll(".tn-dev")];
    const [host, laptop, tablet, phone] = devs;
    const row = [laptop, phone, tablet];
    const hub = box.querySelector(".tn-hub");
    const lines = beams(svg, 5);
    const scr = (d) => d.querySelector(".tn-screen");
    return (p) => {
      fit(svg, box);
      // From the foot of the computer down to the top of each device, then along the row.
      const [hx, hy] = at(box, host, 0.5, 1, dz);
      row.forEach((d, i) => {
        const [x, y] = at(box, scr(d), 0.5, 0, dz);
        aimBeam(lines[i], [hx + (x - hx) * 0.12, hy + 2], [x, y - 4], true);
      });
      const y = box.clientHeight * 0.8;
      aimBeam(lines[3], [at(box, scr(laptop), 1, 0, dz)[0] + 6, y], [at(box, scr(phone), 0, 0, dz)[0] - 6, y]);
      aimBeam(lines[4], [at(box, scr(phone), 1, 0, dz)[0] + 6, y], [at(box, scr(tablet), 0, 0, dz)[0] - 6, y]);
      turn([host, ...row], p, 0.03, 0.05);
      hub.classList.toggle("in", p >= 0.2);
      lines.forEach((l, i) => drawBeam(l, seg(p, 0.26 + i * 0.06, 0.36 + i * 0.06)));
      host.classList.add("lit");
      row.forEach((d, i) => d.classList.toggle("lit", p >= 0.36 + i * 0.06));
    };
  });

  // ---- Casting: the devices come up, the beams reach the TV, and the TV plays ----
  scene("cast", (el) => {
    const devs = [...el.querySelectorAll(".dev")];
    const box = el.querySelector(".cast-scene");
    const svg = box.querySelector(".cast-lines");
    const lines = beams(svg, devs.length);
    const tv = box.querySelector(".tv");
    return (p) => {
      fit(svg, box);
      const [tx, ty] = at(box, tv, 0.5, 1, dz);
      devs.forEach((d, i) => {
        const [x, y] = at(box, d.querySelector(".lp-screen"), 0.5, 0, dz);
        aimBeam(lines[i], [x, y - 6], [tx + (x - tx) * 0.2, ty + 4], true);
        drawBeam(lines[i], seg(p, 0.22 + i * 0.04, 0.34 + i * 0.04));
      });
      turn(devs, p, 0.04, 0.07);
      box.style.setProperty("--tv", seg(p, 0.38, 0.52).toFixed(3));
      box.style.setProperty("--rx", seg(p, 0.48, 0.58).toFixed(3));
      box.style.setProperty("--at", `${lerp(30, 46, seg(p, 0.3, 1)).toFixed(1)}%`);
    };
  });

  // ---- Where you stopped: the episodes you watched fill in, and Resume is pressed ----
  scene("resume", (el) => {
    const cubes = [...el.querySelectorAll(".cubes i")];
    const seen = cubes.findIndex((c) => c.classList.contains("half"));
    const card = el.querySelector(".pickup");
    const btn = el.querySelector(".pk-resume");
    return (p) => {
      cubes.forEach((c, i) => {
        const on = p >= 0.08 + i * 0.035;
        c.classList.toggle("on", i < seen && on);
        c.classList.toggle("half", i === seen && on);
      });
      card.style.setProperty("--zoom", (1.08 - 0.08 * seg(p, 0, 0.9)).toFixed(4));
      btn.classList.toggle("press", p >= 0.66 && p < 0.74);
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

  // ---- The end card: the beams burst from the logo as it comes up to just under the middle ----
  scene("end", (el) => {
    const fin = el.querySelector(".finale"), mark = el.querySelector(".end-mark");
    // The burst starts as the logo reaches the spine's lit end (SPINE_AT) and builds over a stretch of
    // scroll (about six wheel notches in a 1400 px window), not over how far the logo moves, since
    // the logo slows down once the card holds the screen. Before the hold the logo moves with the
    // page, so the scroll position where it passes the start line is worked out from there.
    let start = null, shown = 0;
    return (p) => {
      const r = mark.getBoundingClientRect(), my = r.top + r.height / 2;
      // Arriving already past the start (a jump to the end, a reload further down), it is simply out.
      if (start === null && (my < SPINE_AT * innerHeight || el.getBoundingClientRect().top <= 0)) shown = 1;
      if (p >= 1) shown = 1;
      if (start === null || el.getBoundingClientRect().top > 0) start = scrollY + my - SPINE_AT * innerHeight;
      // Once out, the burst stays out: scrolling back up does not take it back.
      shown = Math.max(shown, seg(scrollY - start, 0, 0.45 * innerHeight));
      el.style.setProperty("--glow", shown.toFixed(3));
      // The beams burst from the logo, wherever the drift has put it.
      const [x, y] = at(fin, mark);
      fin.style.setProperty("--cx", `${x.toFixed(1)}px`);
      fin.style.setProperty("--cy", `${y.toFixed(1)}px`);
    };
  }, { ease: 0.2, live: true });

  if (!scenes.length) return;
  if (reduced) { scenes.forEach((s) => s.render(1)); return; }

  // Easing into and out of a held screen. While a scene holds the screen its content's speed falls
  // from the page's own (1 px per px scrolled) to a slow drift, over the first `E` pixels of the
  // hold, and climbs back over the last `E`. The content is offset by how far it has travelled
  // against the middle of the hold, so it sits at the same place on entry and exit as it would
  // without easing, and nothing jumps when the hold starts or ends.
  const DRIFT = 0.06;
  const shift = (s, L, ease) => {
    const E = Math.min(innerHeight * ease, L / 2);
    const ramp = (x) => { const u = x / E; return x - (1 - DRIFT) * E * (u ** 3 - u ** 4 / 2); };
    const dE = (E * (1 + DRIFT)) / 2, total = 2 * dE + DRIFT * (L - 2 * E);
    const d = s <= E ? ramp(s) : s >= L - E ? total - ramp(L - s) : dE + DRIFT * (s - E);
    return total / 2 - d;
  };

  // The page is held still by the scene under the middle of the window (not by something pinned
  // inside it, which stays put while the page around it moves), or by `ref` when one is given.
  const settle = (s, ref) => {
    if (!ref) { const hit = document.elementFromPoint(innerWidth / 2, innerHeight / 2); ref = hit?.closest(".scroll-scene") || hit || document.body; }
    const before = ref.getBoundingClientRect().top;
    s.played = true;
    s.el.classList.add("played");
    s.el.style.removeProperty("--shift");
    const moved = ref.getBoundingClientRect().top - before;
    if (Math.abs(moved) > 0.5) scrollBy({ top: moved, behavior: "instant" });
    if (s.live) s.render(1);
  };

  let frame = 0, all = true, lastY = scrollY;
  function tick() {
    frame = 0;
    const up = scrollY < lastY;
    lastY = scrollY;
    for (const s of scenes) {
      if (s.played) continue;
      const r = s.el.getBoundingClientRect();
      // A scene that has played to the end and is off the screen lets go of the page for good:
      // it becomes as tall as its content and no longer holds or slows the scroll. The page is
      // kept still around it, so nothing on screen moves when it shrinks.
      if (r.bottom < 0) s.peak = 1;
      if (s.peak >= 1 && (r.bottom < 0 || r.top > innerHeight)) { s.render(1); settle(s); continue; }
      // The end card is the last thing on the page, so it can't be scrolled past; it lets go the
      // first time the page is scrolled back up after it has played, with its logo held in place.
      if (s.live && s.peak >= 1 && up) { settle(s, s.el.querySelector(".end-mark")); continue; }
      if (!all && (r.bottom < -innerHeight || r.top > innerHeight * 2)) continue;
      const L = Math.max(1, s.el.offsetHeight - innerHeight);
      const p = clamp(-r.top / L);
      if (!all && (s.live ? r.top === s.top : Math.abs(p - s.last) < 0.0005)) continue;
      s.last = p;
      s.top = r.top;
      s.el.style.setProperty("--p", p.toFixed(4));
      // The pinned content is zoomed by dz in a big window, so its offset is given in its own pixels.
      s.el.style.setProperty("--shift", `${(shift(p * L, L, s.ease) / dz).toFixed(1)}px`);
      // A scene plays once: scrolling back up leaves it where it got to, finished or not, and
      // scrolling down again carries on from there.
      s.peak = Math.max(s.peak, p);
      s.render(s.peak);
      stage(s.el, s.peak);
    }
    all = false;
  }
  const ask = () => { if (!frame) frame = requestAnimationFrame(tick); };
  addEventListener("scroll", ask, { passive: true });
  addEventListener("resize", () => { all = true; ask(); });
  wide.addEventListener("change", () => { scenes.forEach((s) => (s.last = -1)); ask(); });
  tick();
})();

// The spine: one faint beam that runs from scene to scene down the page, curving from each demo to
// the next and ending at the last one. It is drawn from the live positions of those pieces every
// frame, so it moves exactly as the page does and slows when a scene holds the screen. Everything
// above a line at SPINE_AT of the window is lit, and stays lit; the end card bursts when its logo
// reaches the same line.
(() => {
  const main = document.querySelector("main");
  const wide = matchMedia("(min-width: 761px)");
  if (!main || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const stops = [
    ...[...document.querySelectorAll(".rows-lead .row-vis, .tour-window, #features .row-vis")],
  ];
  const NS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(NS, "svg");
  svg.classList.add("spine");
  svg.setAttribute("aria-hidden", "true");
  svg.dataset.js = "";
  svg.innerHTML = '<defs><radialGradient id="spine-head"><stop offset="0" stop-color="#fff6d0"/><stop offset="0.35" stop-color="#fdc901" stop-opacity="0.75"/><stop offset="1" stop-color="#fdc901" stop-opacity="0"/></radialGradient></defs>'
    + '<path class="sp-track"/><path class="sp-glow"/><path class="sp-lit"/><circle class="sp-head" r="16" fill="url(#spine-head)"/>';
  document.body.append(svg);
  const [track, glow, lit] = svg.querySelectorAll("path");
  const head = svg.querySelector("circle");
  const lerp2 = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
  // The bend between two points: it leaves the first going straight down and arrives at the
  // second going straight down.
  const bend = (a, b) => { const h = (b[1] - a[1]) / 2; return [a, [a[0], a[1] + h], [b[0], b[1] - h], b]; };
  const at = (c, t) => { const a = lerp2(c[0], c[1], t), b = lerp2(c[1], c[2], t), d = lerp2(c[2], c[3], t); return lerp2(lerp2(a, b, t), lerp2(b, d, t), t); };
  const split = (c, t) => {
    const a = lerp2(c[0], c[1], t), b = lerp2(c[1], c[2], t), d = lerp2(c[2], c[3], t);
    const e = lerp2(a, b, t), f = lerp2(b, d, t);
    return [c[0], a, e, lerp2(e, f, t)];
  };
  const tAtY = (c, y) => { let lo = 0, hi = 1; for (let i = 0; i < 24; i++) { const m = (lo + hi) / 2; if (at(c, m)[1] < y) lo = m; else hi = m; } return (lo + hi) / 2; };
  const f = (v) => v.toFixed(1);
  const d = (c) => `M${f(c[0][0])} ${f(c[0][1])} C${f(c[1][0])} ${f(c[1][1])}, ${f(c[2][0])} ${f(c[2][1])}, ${f(c[3][0])} ${f(c[3][1])}`;
  let frame = 0, reach = 0;
  function draw() {
    frame = 0;
    if (!wide.matches) return;
    const H = innerHeight;
    svg.setAttribute("viewBox", `0 0 ${innerWidth} ${H}`);
    const centre = (el) => { const r = el.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; };
    const pts = stops.map(centre);
    const curves = pts.slice(1).map((p, i) => bend(pts[i], p));
    // How far the lit part reaches: the place where the beam crosses the line, never going back.
    const line = H * SPINE_AT;
    let u = 0;
    if (line >= pts[pts.length - 1][1]) u = curves.length;
    else {
      const i = curves.findIndex((c) => c[0][1] <= line && line < c[3][1]);
      if (i >= 0) u = i + tAtY(curves[i], line);
      else if (line >= pts[0][1]) u = 0;
    }
    reach = Math.max(reach, u);
    const near = (c) => Math.max(c[0][1], c[3][1]) > -H && Math.min(c[0][1], c[3][1]) < 2 * H;
    track.setAttribute("d", curves.filter(near).map(d).join(" "));
    const whole = Math.floor(reach), part = reach - whole;
    const litPath = curves.slice(0, whole).filter(near).map(d);
    if (whole < curves.length && part > 0) litPath.push(d(split(curves[whole], part)));
    lit.setAttribute("d", litPath.join(" "));
    glow.setAttribute("d", litPath.join(" "));
    const tip = whole < curves.length ? at(curves[whole], part) : pts[pts.length - 1];
    head.setAttribute("cx", f(tip[0]));
    head.setAttribute("cy", f(tip[1]));
    head.style.visibility = reach > 0 && reach < curves.length && tip[1] > 0 && tip[1] < H ? "visible" : "hidden";
  }
  const ask = () => { if (!frame) frame = requestAnimationFrame(draw); };
  addEventListener("scroll", ask, { passive: true });
  addEventListener("resize", ask);
  wide.addEventListener("change", ask);
  draw();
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
  const gl = canvas.getContext("webgl", { premultipliedAlpha: true, alpha: true, antialias: false });
  if (!gl) return;
  const vs = "attribute vec2 a; void main() { gl_Position = vec4(a, 0.0, 1.0); }";
  // Beams: offset across the beam (px), core width (px), brightness. The same seven as the CSS ones.
  const beams = [[0, 2.2, 1], [-46, 1.4, 0.7], [52, 1.7, 0.8], [-110, 9, 0.35], [120, 12, 0.3], [-190, 1.4, 0.5], [210, 1.7, 0.45]];
  const fs = `precision highp float;
uniform vec2 res; uniform vec2 c; uniform float glow; uniform float t; uniform float dpr;
const vec2 D = vec2(0.8660254, -0.5);
const vec2 N = vec2(0.5, 0.8660254);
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
  float glint = exp(-pow((along - gp) / 90.0, 2.0)) * (core * 2.2 + halo * 1.5);
  return (core + halo + glint) * a * k * ends;
}
void main() {
  vec2 px = vec2(gl_FragCoord.x, res.y - gl_FragCoord.y) / dpr;
  vec2 size = res / dpr;
  vec2 p = px - c;
  float L = length(size);
  float s = 0.0;
${beams.map(([o, w, a], i) => `  s += beam(p, ${o.toFixed(1)}, ${w.toFixed(1)}, ${a.toFixed(2)}, ${i}.0, L);`).join("\n")}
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
  const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null; };
  const v = sh(gl.VERTEX_SHADER, vs), f = sh(gl.FRAGMENT_SHADER, fs);
  if (!v || !f) return;
  const prog = gl.createProgram();
  gl.attachShader(prog, v); gl.attachShader(prog, f); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;
  gl.useProgram(prog);
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(prog, "a");
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const U = (n) => gl.getUniformLocation(prog, n);
  const uRes = U("res"), uC = U("c"), uGlow = U("glow"), uT = U("t"), uDpr = U("dpr");
  fin.prepend(canvas);
  fin.classList.add("gl");
  let dpr = 1;
  const fit = () => {
    dpr = Math.min(devicePixelRatio || 1, 1.5);
    const w = Math.round(fin.clientWidth * dpr), h = Math.round(fin.clientHeight * dpr);
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; gl.viewport(0, 0, w, h); }
  };
  // It draws only while the finale is on screen and lit; off screen it sleeps.
  let on = false, frame = 0;
  const t0 = performance.now();
  function draw(now) {
    frame = 0;
    if (!on) return;
    fit();
    const glow = parseFloat(end.style.getPropertyValue("--glow")) || 0;
    const cx = parseFloat(fin.style.getPropertyValue("--cx")) || fin.clientWidth / 2;
    const cy = parseFloat(fin.style.getPropertyValue("--cy")) || fin.clientHeight / 2;
    gl.uniform2f(uRes, canvas.width, canvas.height);
    gl.uniform2f(uC, cx, cy);
    gl.uniform1f(uGlow, glow);
    gl.uniform1f(uT, (now - t0) / 1000);
    gl.uniform1f(uDpr, dpr);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (glow > 0) frame = requestAnimationFrame(draw);
  }
  const wake = () => { if (on && !frame) frame = requestAnimationFrame(draw); };
  new IntersectionObserver(([e]) => { on = e.isIntersecting; wake(); }).observe(fin);
  addEventListener("scroll", wake, { passive: true });
  addEventListener("resize", wake);
})();
