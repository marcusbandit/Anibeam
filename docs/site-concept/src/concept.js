{
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const os = document.documentElement.dataset.os;
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
const clock = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const fill = (el) => el.style.setProperty("--at", `${(100 * el.value) / el.max}%`);
const copy = async (b, code) => {
  try { await navigator.clipboard.writeText(code.textContent); b.textContent = "Copied"; }
  catch { getSelection().selectAllChildren(code); b.textContent = "Selected"; }
  setTimeout(() => (b.textContent = "Copy"), 1600);
};
$$("[data-copy]").forEach((b) => b.addEventListener("click", () => copy(b, $("code", b.parentElement))));

// The menu closes on Escape and on a press outside it.
const menu = $(".menu");
document.addEventListener("click", (e) => { if (menu.open && !menu.contains(e.target)) menu.open = false; });
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && menu.open) { menu.open = false; $("summary", menu).focus(); } });

const app = $("#app");
if (app) {
  const names = { linux: "Linux", windows: "Windows", mac: "Mac", android: "Android", ios: "iPhone" };
  if (names[os]) $("[data-dl-word]").textContent = `Download for ${names[os]}`;
  $(`.sys [data-os="${os}"]`)?.classList.add("mine");

  const pause = $(".pause"), beams = $(".beams");
  pause.addEventListener("click", () => pause.setAttribute("aria-pressed", beams.classList.toggle("still")));
  new IntersectionObserver(([e]) => { if (pause.getAttribute("aria-pressed") === "false") beams.classList.toggle("still", !e.isIntersecting); }).observe(beams);

  // The app: real captures with real buttons over them. The film loads when someone presses play.
  const film = $("#film"), seek = $("#fseek"), pp = $("#pp"), vol = $("#vol");
  let now = "home", from = "home";
  const show = (key, focus) => {
    if (key === "back") key = from;
    if (key === "play") from = now;
    now = key;
    $$(".screen", app).forEach((s) => s.classList.toggle("on", s.dataset.screen === key));
    if (key === "play") film.play().catch(() => {}); else film.pause();
    if (focus) $$(".screen.on button", app).find((b) => b.offsetParent)?.focus({ preventScroll: true });
  };
  app.addEventListener("click", (e) => { const b = e.target.closest("[data-go]"); if (b) show(b.dataset.go, e.detail === 0); });
  const icons = { play: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M7 4.5v15l12.5-7.5z"/></svg>', pause: pp.innerHTML, mute: vol.innerHTML, sound: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5 6 9H3v6h3l5 4zM15.5 9a4 4 0 0 1 0 6M18.5 6a8 8 0 0 1 0 12"/></svg>' };
  film.muted = true;
  const toggle = () => (film.paused ? film.play().catch(() => {}) : film.pause());
  pp.addEventListener("click", toggle); film.addEventListener("click", toggle);
  film.addEventListener("play", () => (pp.innerHTML = icons.pause)); film.addEventListener("pause", () => (pp.innerHTML = icons.play));
  vol.addEventListener("click", () => { film.muted = !film.muted; vol.innerHTML = film.muted ? icons.mute : icons.sound; vol.setAttribute("aria-pressed", !film.muted); });
  film.addEventListener("loadedmetadata", () => ($("#len").textContent = clock(film.duration)));
  film.addEventListener("timeupdate", () => { seek.value = (1000 * film.currentTime) / (film.duration || 1); fill(seek); $("#now").textContent = clock(film.currentTime); });
  seek.addEventListener("input", () => { film.currentTime = (seek.value / 1000) * (film.duration || 0); fill(seek); });
  film.addEventListener("ended", () => show("back"));

  // One episode on a seek bar. It plays through once when it is first seen, until someone takes it.
  const ep = $("#episode"), stage = $(".film", ep), bar = $("#eseek"), steps = $$(".steps button", ep), skip = $("[data-skip]", ep);
  const draw = () => {
    const v = Math.min(599, +bar.value), i = Math.floor(v / 100), half = v % 100 >= 45 ? 1 : 0;
    stage.dataset.step = i; stage.dataset.half = half; skip.textContent = half ? "2:42" : "1:12";
    steps.forEach((b, n) => (n === i ? b.setAttribute("aria-current", "step") : b.removeAttribute("aria-current")));
    bar.setAttribute("aria-valuetext", steps[i].textContent); fill(bar);
  };
  let run = 0;
  const stop = () => { cancelAnimationFrame(run); run = 0; };
  const go = (to, ms) => {
    stop(); const a = +bar.value, t0 = performance.now();
    const f = (t) => { const k = Math.max(0, Math.min(1, (t - t0) / ms)); bar.value = a + (to - a) * k; draw(); run = k < 1 ? requestAnimationFrame(f) : 0; };
    run = requestAnimationFrame(f);
  };
  let taken = false;
  const take = () => { taken = true; stop(); };
  bar.addEventListener("pointerdown", take);
  bar.addEventListener("input", () => { take(); draw(); });
  steps.forEach((b, i) => b.addEventListener("click", () => { take(); bar.value = i * 100 + (calm ? 80 : 0); draw(); if (!calm) go(i * 100 + 80, 1100); }));
  draw();
  if (!calm) {
    const io = new IntersectionObserver(([e]) => { if (!e.isIntersecting) return; io.disconnect(); if (!taken) { bar.value = 0; go(590, 15000); } }, { threshold: 0.6 });
    io.observe(stage);
  }

  // The beams from the computer to each screen are measured, so they meet at any width.
  const reach = $("#reach"), svg = $("svg", reach), pc = $(".home-pc img", reach), devs = $$(".dev", reach), paths = $$("path", svg);
  const wire = () => {
    const b = reach.getBoundingClientRect(), p = pc.getBoundingClientRect(), x0 = p.right - b.left, y0 = p.top + p.height / 2 - b.top;
    svg.setAttribute("viewBox", `0 0 ${b.width} ${b.height}`);
    devs.forEach((d, i) => { const r = d.getBoundingClientRect(), x = r.left - b.left, y = r.top + r.height / 2 - b.top, m = (x - x0) / 2; paths[i].setAttribute("d", `M${x0} ${y0}C${x0 + m} ${y0} ${x0 + m} ${y} ${x} ${y}`); });
  };
  new ResizeObserver(wire).observe(reach); pc.addEventListener("load", wire);
}

const card = $("#card");
if (card) {
  const at = "https://anibeam.app/install/?source=1&to=", sh = "curl -fsSL https://anibeam.app/install.sh | sh";
  const S = {
    linux: { name: "Linux", rel: "stable", main: ["appimage", "AppImage"], also: [["deb", ".deb"], ["rpm", ".rpm"], ["https://aur.archlinux.org/packages/anibeam-bin", "AUR"]], term: sh },
    windows: { name: "Windows", rel: "stable", main: ["setup", "Installer"], also: [["zip", "Portable .zip"]], term: "irm https://anibeam.app/install.ps1 | iex" },
    mac: { name: "Mac", rel: "stable", main: ["dmg", ".dmg"], also: [], term: sh },
    android: { name: "Android", rel: "phone", main: ["apk", "APK"], also: [] },
    ios: { name: "iPhone", rel: "phone", main: [at + "altstore", "AltStore"], also: [[at + "sidestore", "SideStore"], [at + "livecontainer", "LiveContainer"], ["ipa", "IPA"]], note: IPHONE_NOTE },
  };
  const picks = $$(".pick button"), hash = location.hash.slice(1);
  let sys = S[hash] ? hash : S[os] ? os : "linux", ch = "stable";
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  const draw = () => {
    const s = S[sys], rel = REL[ch === "stable" ? s.rel : s.rel === "phone" ? "phone_nightly" : "nightly"];
    const link = ([k, word], big) => {
      const a = el("a", big ? "btn go big" : "btn", word); a.href = k.startsWith("https") ? k : rel.assets[k]; a.target = "_blank"; a.rel = "noopener";
      if (rel.sizes[k]) a.append(" ", el("small", "", `${Math.round(rel.sizes[k] / 1048576)} MB`));
      return a;
    };
    const row = (...x) => { const r = el("div", "row"); r.append(...x); return r; };
    const out = [el("h2", "", `Anibeam ${rel.version.replace(/-nightly.*/, " nightly")} for ${s.name}`)];
    if (s.note) out.push(el("span", "", s.note));
    out.push(row(link(s.main, true)));
    if (s.also.length) out.push(row(...s.also.map((x) => link(x))));
    if (s.term && ch === "stable") {
      const t = el("div", "term"), c = el("code", "", s.term), b = el("button", "btn small", "Copy");
      b.type = "button"; b.addEventListener("click", () => copy(b, c)); t.append(c, b); out.push(el("h3", "", TERMINAL), t);
    }
    card.replaceChildren(...out);
    picks.forEach((b) => { const on = b.dataset.os === sys; b.setAttribute("aria-selected", on); b.tabIndex = on ? 0 : -1; });
  };
  picks.forEach((b, i) => {
    b.addEventListener("click", () => { sys = b.dataset.os; draw(); if (innerWidth <= 700) card.scrollIntoView({ block: "nearest", behavior: calm ? "auto" : "smooth" }); });
    b.addEventListener("keydown", (e) => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) { e.preventDefault(); const n = picks[(i + d + picks.length) % picks.length]; n.click(); n.focus(); } });
  });
  const chs = $$("#channel button");
  chs.forEach((b) => b.addEventListener("click", () => { ch = b.dataset.ch; chs.forEach((x) => x.setAttribute("aria-pressed", x === b)); draw(); }));
  draw();
}

const find = $("#find");
if (find) find.addEventListener("input", () => {
  const q = find.value.trim().toLowerCase();
  $$("#guides > li").forEach((g) => {
    const head = $("h2", g).textContent.toLowerCase().includes(q); let any = head;
    $$("li", g).forEach((l) => { const hit = head || l.textContent.toLowerCase().includes(q); l.hidden = !hit; any ||= hit; });
    g.hidden = !any;
  });
});

const work = $("#work");
if (work) {
  $("#shelf").addEventListener("click", (e) => {
    const b = e.target.closest("button"); if (!b) return; const d = b.dataset;
    $("img", work).src = $("img", b).src; $("h2", work).textContent = d.work; $(".by", work).textContent = d.by; $(".lic", work).textContent = d.license; $("a", work).href = d.url; work.showModal();
  });
  work.addEventListener("click", (e) => { if (e.target === work || e.target.closest("[data-close]")) work.close(); });
  const who = $$("#who button");
  who.forEach((b) => b.addEventListener("click", () => { who.forEach((x) => x.setAttribute("aria-pressed", x === b)); $$("#shelf button").forEach((p) => (p.hidden = !!b.dataset.by && p.dataset.by !== b.dataset.by)); }));
}
}
