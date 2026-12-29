// The redesign mockup's own behaviour, beside app.js: the bar that turns to glass and the hero's
// beams following the pointer. The scroll scenes live in scenes.js.
(() => {
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // The bar turns to glass once the page has scrolled under it.
  const nav = document.querySelector(".nav");
  const stick = () => nav.classList.toggle("stuck", scrollY > 8);
  stick();
  addEventListener("scroll", stick, { passive: true });

  const hero = document.querySelector(".bhero");
  const lanes = document.getElementById("lanes");
  // The lanes are drawn on the GPU (lanes.js). Without WebGL they are the markup moved by CSS, and
  // with reduced motion that markup stands still.
  if (hero && lanes && (reduced || !AB.drawLanes(hero, lanes, cssLanes))) cssLanes();

  function cssLanes() {
    // The beams lean toward the pointer, the near ones more than the far ones.
    // Each lane is drawn twice: its line in a copy at the back, its posters in front. A lane is its
    // own layer, so this is the only way no line crosses another lane's posters.
    lanes.querySelectorAll(".lane").forEach((lane, k) => {
      const line = lane.cloneNode(false);
      line.classList.add("ghost");
      line.dataset.js = "";
      line.dataset.k = k;
      line.append(lane.querySelector(".lane-beam"));
      lanes.append(line);
      lane.classList.add("cards");
    });
    if (!reduced && matchMedia("(pointer: fine)").matches) {
      let frame = 0;
      hero.addEventListener("pointermove", (e) => {
        if (frame || lanes.matches(".inspecting, .dragging")) return;
        frame = requestAnimationFrame(() => {
          frame = 0;
          const r = hero.getBoundingClientRect();
          lanes.style.setProperty("--px", `${(((e.clientX - r.left) / r.width - 0.5) * 60).toFixed(1)}px`);
          lanes.style.setProperty("--py", `${(((e.clientY - r.top) / r.height - 0.5) * 44).toFixed(1)}px`);
        });
      });
      hero.addEventListener("pointerleave", () => { lanes.style.setProperty("--px", "0px"); lanes.style.setProperty("--py", "0px"); });
    }

    // Hovering a poster changes nothing. Stopping the pointer on its credit stops that lane and the
    // lean, so the name can be read and followed; a pointer that only passes over a credit changes
    // nothing. Once stopped, leaving the credit lets everything go again.
    if (matchMedia("(hover: hover)").matches) {
      const REST = 180; // ms the pointer must stay still on a credit
      let timer = 0, armed = null, held = null;
      const disarm = () => { clearTimeout(timer); armed = null; };
      const arm = (mark, x, y) => {
        clearTimeout(timer);
        armed = { x, y };
        timer = setTimeout(() => {
          armed = null;
          held = mark.closest(".lane");
          held.classList.add("inspect");
          lanes.classList.add("inspecting");
        }, REST);
      };
      const release = () => {
        disarm();
        if (held) held.classList.remove("inspect");
        lanes.classList.remove("inspecting");
        held = null;
      };
      lanes.addEventListener("pointerover", (e) => {
        const mark = e.target.closest("a.art-mark");
        if (mark && !held && !armed) arm(mark, e.clientX, e.clientY);
      });
      // Any real movement restarts the wait on a credit and ends it off one.
      hero.addEventListener("pointermove", (e) => {
        if (!armed || Math.hypot(e.clientX - armed.x, e.clientY - armed.y) < 4) return;
        const mark = e.target.closest("a.art-mark");
        if (mark) arm(mark, e.clientX, e.clientY); else disarm();
      });
      lanes.addEventListener("pointerout", (e) => {
        const mark = e.target.closest("a.art-mark");
        if (held && mark && !mark.contains(e.relatedTarget)) release();
      });
      hero.addEventListener("pointerleave", release);
    }
    cssThrow();
  }

  // The posters can be caught and thrown: a lane follows the pointer along its beam, and once let go
  // it keeps the speed of the throw and eases back to its own.
  function cssThrow() {
    if (reduced || !lanes.getAnimations) return;
    const narrow = matchMedia("(max-width: 760px)");
    // Where the posters have faded out behind the headline there is nothing to catch.
    const seen = (e) => { const r = hero.getBoundingClientRect(); return narrow.matches ? (e.clientY - r.top) / r.height < 0.68 : (e.clientX - r.left) / r.width > 0.36; };
    const gliding = new WeakMap();
    let drag = null;

    const glide = (anim, rate) => {
      let then = performance.now();
      const step = (now) => {
        rate = 1 + (rate - 1) * Math.exp(-(now - then) / 650);
        then = now;
        if (Math.abs(rate - 1) < 0.05) { anim.playbackRate = 1; gliding.delete(anim); return; }
        anim.playbackRate = rate;
        gliding.set(anim, requestAnimationFrame(step));
      };
      gliding.set(anim, requestAnimationFrame(step));
    };

    lanes.addEventListener("pointerdown", (e) => {
      const poster = e.target.closest(".poster");
      if (!poster || e.button || drag || !seen(e)) return;
      const lane = poster.closest(".lane"), track = poster.parentElement;
      const anim = track.getAnimations()[0];
      if (!anim) return;
      if (e.pointerType === "mouse") e.preventDefault(); // no selecting, no dragging the picture out
      // The loop repeats every third of the lane, so that is how far it travels in one round.
      const all = track.querySelectorAll(".poster"), a = all[0].getBoundingClientRect(), b = all[all.length / 3].getBoundingClientRect();
      const round = anim.effect.getComputedTiming().duration;
      drag = { id: e.pointerId, anim, lane, x: e.clientX, y: e.clientY, moved: false, perPx: round / Math.hypot(b.left - a.left, b.top - a.top), round, trail: [] };
    });
    // How far a move goes along the beam, which runs up to the right at 30 degrees
    const along = (dx, dy) => dx * 0.866 - dy * 0.5;
    addEventListener("pointermove", (e) => {
      if (!drag || e.pointerId !== drag.id) {
        if (e.pointerType === "mouse" && !drag) lanes.classList.toggle("reach", hero.contains(e.target) && seen(e));
        return;
      }
      if (!drag.moved) {
        if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return;
        drag.moved = true;
        cancelAnimationFrame(gliding.get(drag.anim));
        gliding.delete(drag.anim);
        drag.anim.playbackRate = 0;
        lanes.setPointerCapture(e.pointerId);
        lanes.classList.add("dragging");
        drag.line = lanes.querySelector(`.ghost[data-k="${[...lanes.children].indexOf(drag.lane)}"]`);
        drag.line?.classList.add("caught");
      }
      const d = along(e.clientX - drag.x, e.clientY - drag.y);
      drag.x = e.clientX;
      drag.y = e.clientY;
      // A thousand rounds in hand, so a lane thrown backwards never reaches the animation's start
      drag.anim.currentTime = ((drag.anim.currentTime + d * drag.perPx) % drag.round + drag.round) % drag.round + 1000 * drag.round;
      drag.trail.push([e.timeStamp, d]);
    });
    const drop = (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      const { anim, moved, trail, perPx, line } = drag;
      drag = null;
      if (!moved) return;
      lanes.classList.remove("dragging");
      line?.classList.remove("caught");
      // The browser took the touch over to scroll the page: that was no throw.
      if (e.type === "pointercancel") { anim.playbackRate = 1; return; }
      // The speed over the last tenth of a second, at most 60 times the lane's own
      const recent = trail.filter(([t]) => e.timeStamp - t < 100);
      const speed = recent.reduce((n, [, d]) => n + d, 0) / 100;
      glide(anim, Math.max(-60, Math.min(60, speed * perPx)));
      // The click that ends a throw doesn't open the credit it lands on.
      const eat = (c) => { c.preventDefault(); c.stopPropagation(); };
      addEventListener("click", eat, { capture: true, once: true });
      setTimeout(() => removeEventListener("click", eat, true), 0);
    };
    addEventListener("pointerup", drop);
    addEventListener("pointercancel", drop);
    lanes.addEventListener("dragstart", (e) => e.preventDefault());
  }
})();

// Art marks: each poster carries its artist's credit from img/posters/credits.json, or "AI" without one.
(() => {
  const posters = [...document.querySelectorAll(".lanes .poster img, .sp img, .wk-ep img, .bl-stop img, .yr-top img")];
  const slug = (img) => (img.getAttribute("src").match(/posters\/([a-z0-9-]+)\.webp/) || [])[1];
  const marks = posters.filter(slug).map((img) => {
    let box = img.parentElement;
    if (!box.matches(".poster")) {
      box = document.createElement("span");
      box.className = img.closest(".bl-stop") ? "bl-art" : "sp-art";
      img.before(box);
      box.append(img);
    }
    const m = document.createElement("i");
    m.className = "art-mark";
    m.textContent = "AI";
    box.append(m);
    return [slug(img), m];
  });
  document.dispatchEvent(new Event("artchange"));
  // A credited mark names the artist and links to the work; it sits in aria-hidden art, so it takes no focus.
  const credit = (m, a) => {
    if (!a || !a.by) return;
    const l = document.createElement(a.url ? "a" : "i");
    l.className = `${m.className} by${!a.submitted && !m.classList.contains("scene") ? " film" : ""}`;
    l.textContent = a.by;
    l.title = (a.work ? `${a.work} by ` : "By ") + a.by + (a.license ? `, ${a.license}` : "");
    if (a.url) { l.href = a.url; l.target = "_blank"; l.rel = "noopener"; l.tabIndex = -1; }
    m.replaceWith(l);
  };
  const artists = (dir) => fetch(AB.ROOT + `img/${dir}/credits.json`).then((r) => (r.ok ? r.json() : null)).then((c) => (c && c.artists) || {});
  // Posters artists sent in themselves (credits.json "submitted") come first: they take the hero's
  // most visible places, the nearest lane first, newest first, and the found art fills the rest.
  // Every copy of a poster in its lane's loop changes with it, so the lanes stay seamless.
  const promote = (by) => {
    const sent = Object.keys(by).filter((k) => by[k].submitted).sort((a, b) => by[b].submitted.localeCompare(by[a].submitted));
    if (!sent.length) return;
    const lanes = [...document.querySelectorAll(".lanes .lane:not(.ghost)")]
      .filter((l) => getComputedStyle(l).display !== "none")
      .sort((a, b) => parseFloat(b.style.getPropertyValue("--depth")) - parseFloat(a.style.getPropertyValue("--depth")));
    const slots = [];
    for (const lane of lanes) for (const img of lane.querySelectorAll(".poster img")) { const k = slug(img); if (k && !slots.includes(k) && !by[k]?.submitted) slots.push(k); }
    const swap = new Map(sent.slice(0, slots.length).map((k, i) => [slots[i], k]));
    for (const entry of marks) {
      const [k, m] = entry, img = m.parentElement.querySelector("img");
      if (!swap.has(k) || !img.closest(".lanes")) continue;
      img.src = img.getAttribute("src").replace(`posters/${k}.webp`, `posters/${swap.get(k)}.webp`);
      entry[0] = swap.get(k);
    }
    // The hero's note names those artists too, in whichever language is on screen.
    const names = ["Tyson Tan", ...new Set([...swap.values()].map((k) => by[k].by).filter((n) => n && n !== "Tyson Tan"))].join(", ");
    const line = document.querySelector("#art-note b");
    if (!line) return;
    const say = () => { line.textContent = AB.t("Drawn by Tyson Tan").replace("Tyson Tan", () => names); };
    say();
    document.addEventListener("langchange", say);
  };
  artists("posters").then((by) => { promote(by); for (const [s, m] of marks) credit(m, by[s]); document.dispatchEvent(new Event("artchange")); }).catch(() => {});
  // The tablet and TV take their pictures from open films (img/art/credits.json).
  const scenes = [[".lt-tablet .lt-screen", "tablet"], [".tv-screen", "server"], [".seats", "room"]].map(([sel, stem]) => {
    const box = document.querySelector(sel);
    if (!box) return null;
    const m = document.createElement("i");
    m.className = "art-mark scene";
    m.textContent = "AI";
    box.append(m);
    return [stem, m];
  }).filter(Boolean);
  artists("art").then((by) => { for (const [s, m] of scenes) credit(m, by[s]); }).catch(() => {});

  // The note about the art opens above its button: on hover with a mouse, and a click keeps it open.
  const btn = document.querySelector(".art-note-btn");
  const note = document.getElementById("art-note");
  if (btn && note) {
    let pinned = false, timer = 0;
    const show = (on) => { clearTimeout(timer); note.hidden = !on; btn.setAttribute("aria-expanded", String(on)); if (!on) pinned = false; };
    btn.addEventListener("click", () => { pinned = !(pinned && !note.hidden); show(pinned); });
    if (matchMedia("(hover: hover)").matches) {
      const leave = () => { timer = setTimeout(() => { if (!pinned) show(false); }, 250); };
      for (const el of [btn, note]) {
        el.addEventListener("pointerenter", () => show(true));
        el.addEventListener("pointerleave", leave);
      }
    }
    document.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || note.hidden) return;
      const inside = btn === document.activeElement || note.contains(document.activeElement);
      show(false);
      if (inside) btn.focus();
    });
    document.addEventListener("click", (e) => { if (!note.hidden && !e.target.closest(".art-note-wrap")) show(false); });
  }

  // Each drawing in the feature list makes its move once on arrival, and again on hover.
  const every = document.querySelector(".every");
  if (every && !matchMedia("(prefers-reduced-motion: reduce)").matches && "IntersectionObserver" in window) {
    const io = new IntersectionObserver((entries) => {
      entries.filter((e) => e.isIntersecting).forEach((e, i) => {
        io.unobserve(e.target);
        setTimeout(() => {
          e.target.parentElement.classList.add("hi");
          setTimeout(() => e.target.parentElement.classList.remove("hi"), 1500);
        }, 200 + i * 220);
      });
    }, { threshold: 0.9 });
    every.querySelectorAll(".ev-art").forEach((el) => io.observe(el));
  }
})();
