// The redesign mockup's own behaviour, beside app.js: the bar that turns to glass and the hero's
// beams following the pointer. The scroll scenes live in scenes.js.
(() => {
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

  // The bar turns to glass once the page has scrolled under it.
  const nav = document.querySelector(".nav");
  const stick = () => nav.classList.toggle("stuck", scrollY > 8);
  stick();
  addEventListener("scroll", stick, { passive: true });

  // The beams lean toward the pointer, the near ones more than the far ones.
  const hero = document.querySelector(".bhero");
  const lanes = document.getElementById("lanes");
  // Each lane is drawn twice: its line in a copy at the back, its posters in front. A lane is its
  // own layer, so this is the only way no line crosses another lane's posters.
  if (lanes) lanes.querySelectorAll(".lane").forEach((lane, k) => {
    const line = lane.cloneNode(false);
    line.classList.add("ghost");
    line.dataset.js = "";
    line.dataset.k = k;
    line.append(lane.querySelector(".lane-beam"));
    lanes.append(line);
    lane.classList.add("cards");
  });
  if (hero && lanes && !reduced && matchMedia("(pointer: fine)").matches) {
    let frame = 0;
    hero.addEventListener("pointermove", (e) => {
      if (frame || lanes.classList.contains("inspecting")) return;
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
  if (lanes && matchMedia("(hover: hover)").matches) {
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
})();

// Art marks: each poster carries its artist's credit from img/posters/credits.json, or "AI" without one.
(() => {
  const posters = [...document.querySelectorAll(".lanes .poster img, .sp img, .bl-stop img, .pickup-poster")];
  const slug = (img) => (img.getAttribute("src").match(/posters\/([a-z0-9-]+)\.webp/) || [])[1];
  const marks = posters.filter(slug).map((img) => {
    let box = img.parentElement;
    if (!box.matches(".poster")) {
      box = document.createElement("span");
      box.className = img.closest(".bl-stop") ? "bl-art" : "sp-art";
      if (img.classList.contains("pickup-poster")) { box.className = "pk-art"; box.style.position = "relative"; box.style.alignSelf = "start"; }
      img.before(box);
      box.append(img);
    }
    const m = document.createElement("i");
    m.className = "art-mark";
    m.textContent = "AI";
    box.append(m);
    return [slug(img), m];
  });
  // A credited mark names the artist and links to the work; it sits in aria-hidden art, so it takes no focus.
  const credit = (m, a) => {
    if (!a || !a.by) return;
    const l = document.createElement(a.url ? "a" : "i");
    l.className = m.className + " by";
    l.textContent = a.by;
    l.title = (a.work ? `${a.work} by ` : "By ") + a.by + (a.license ? `, ${a.license}` : "");
    if (a.url) { l.href = a.url; l.target = "_blank"; l.rel = "noopener"; l.tabIndex = -1; }
    m.replaceWith(l);
  };
  const artists = (dir) => fetch(AB.ROOT + `img/${dir}/credits.json`).then((r) => (r.ok ? r.json() : null)).then((c) => (c && c.artists) || {});
  artists("posters").then((by) => { for (const [s, m] of marks) credit(m, by[s]); }).catch(() => {});
  // The player and TV demos and the pickup banner take their stills from open films (img/art/credits.json).
  const scenes = [[".player", "player"], [".tv-screen", "tv"], [".pickup", "pickup"]].map(([sel, stem]) => {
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
})();
