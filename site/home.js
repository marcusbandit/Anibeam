// The home page: the app you can click through, the episode on a seek bar, and the beams.
(() => {
  let { os } = AB;
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const clock = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  const fill = (el) => el.style.setProperty("--at", `${(100 * el.value) / el.max}%`);

  // ---- The visitor's system: the button takes its file, and its tile is marked. A Mac the browser
  // says is Intel, and a system we build nothing for, keep the way to the download page.
  const get = $("[data-dl]");
  const FILE = { linux: ["stable", "appimage"], windows: ["stable", "setup"], mac: ["stable", "dmg"], android: ["phone", "apk"] };
  $(`.sys [data-os="${os}"]`)?.classList.add("mine");
  if (os === "ios") get.hash = "ios";
  document.addEventListener("langchange", () => AB.word(os));
  Promise.all([AB.macChip, AB.releases()]).then(([chip, rel]) => {
    const [from, file] = FILE[os] || [];
    const link = chip !== false && rel?.[from]?.assets[file];
    if (link) get.href = link;
    if (chip === false) { os = null; AB.word(os); $(".sys .mine").classList.remove("mine"); }
  });

  // ---- The posters on the beam. They stop on the button and while nobody can see them. Posters
  // artists sent in (credits.json, "submitted") ride first, newest first.
  const pause = $(".pause"), beams = $(".beams");
  pause.addEventListener("click", () => pause.setAttribute("aria-pressed", String(beams.classList.toggle("still"))));
  new IntersectionObserver(([e]) => { if (pause.getAttribute("aria-pressed") === "false") beams.classList.toggle("still", !e.isIntersecting); }).observe(beams);
  fetch(`${AB.ROOT}img/posters/credits.json`).then((r) => r.json()).then(({ artists }) => {
    const sent = Object.entries(artists).filter(([, a]) => a.submitted).sort(([, a], [, b]) => b.submitted.localeCompare(a.submitted));
    $$(".ride", beams).forEach((ride, i) => {
      if (!sent[i]) return;
      $("img", ride).src = `${AB.ROOT}img/posters/${sent[i][0]}.webp`;
      $("span", ride).textContent = `${sent[i][1].work} - 01.mkv`;
    });
  }).catch(() => {});

  // ---- The app: real captures with real buttons over them. The film loads when someone presses play.
  const app = $("#app"), film = $("#film"), seek = $("#fseek"), pp = $("#pp"), vol = $("#vol");
  film.src = film.src; // the full address, so a language change (lang.js) never reloads it
  let now = "home", from = "home";
  const show = (key, focus) => {
    if (key === "back") key = from;
    if (key === "play") from = now;
    now = key;
    for (const s of $$(".screen", app)) s.classList.toggle("on", s.dataset.screen === key);
    if (key === "play") film.play().catch(() => {}); else film.pause();
    if (focus) $$(".screen.on button", app).find((b) => b.offsetParent)?.focus({ preventScroll: true });
  };
  app.addEventListener("click", (e) => { const b = e.target.closest("[data-go]"); if (b) show(b.dataset.go, e.detail === 0); });
  const svg = (inner, solid) => `<svg${solid ? ' class="solid"' : ""} viewBox="0 0 24 24" aria-hidden="true">${inner}</svg>`;
  const icons = { play: svg('<path d="M7 4.5v15l12.5-7.5z"/>', true), pause: pp.innerHTML, mute: vol.innerHTML, sound: svg('<path d="M11 5 6 9H3v6h3l5 4zM15.5 9a4 4 0 0 1 0 6M18.5 6a8 8 0 0 1 0 12"/>') };
  film.muted = true;
  const toggle = () => { if (film.paused) film.play().catch(() => {}); else film.pause(); };
  pp.addEventListener("click", toggle);
  film.addEventListener("click", toggle);
  film.addEventListener("play", () => (pp.innerHTML = icons.pause));
  film.addEventListener("pause", () => (pp.innerHTML = icons.play));
  vol.addEventListener("click", () => {
    film.muted = !film.muted;
    vol.innerHTML = film.muted ? icons.mute : icons.sound;
    vol.setAttribute("aria-pressed", String(!film.muted));
  });
  film.addEventListener("loadedmetadata", () => ($("#len").textContent = clock(film.duration)));
  film.addEventListener("timeupdate", () => {
    seek.value = (1000 * film.currentTime) / (film.duration || 1);
    fill(seek);
    $("#now").textContent = clock(film.currentTime);
    seek.setAttribute("aria-valuetext", clock(film.currentTime));
  });
  seek.addEventListener("input", () => { film.currentTime = (seek.value / 1000) * (film.duration || 0); fill(seek); });
  film.addEventListener("ended", () => show("back"));

  // ---- One episode on a seek bar. It plays through once when first seen, until someone takes it.
  const ep = $("#episode"), stage = $(".film", ep), bar = $("#eseek"), steps = $$(".steps button", ep), skip = $("[data-skip]", ep);
  const draw = () => {
    const v = Math.min(599, +bar.value), i = Math.floor(v / 100), half = v % 100 >= 45 ? 1 : 0;
    stage.dataset.step = i;
    stage.dataset.half = half;
    skip.textContent = half ? "2:42" : "1:12";
    steps.forEach((b, n) => (n === i ? b.setAttribute("aria-current", "step") : b.removeAttribute("aria-current")));
    bar.setAttribute("aria-valuetext", steps[i].textContent);
    fill(bar);
  };
  let run = 0, taken = false;
  const stop = () => { cancelAnimationFrame(run); run = 0; };
  const go = (to, ms) => {
    stop();
    const a = +bar.value, t0 = performance.now();
    const f = (at) => {
      const k = Math.max(0, Math.min(1, (at - t0) / ms));
      bar.value = a + (to - a) * k;
      draw();
      run = k < 1 ? requestAnimationFrame(f) : 0;
    };
    run = requestAnimationFrame(f);
  };
  const take = () => { taken = true; stop(); };
  bar.addEventListener("pointerdown", take);
  bar.addEventListener("input", () => { take(); draw(); });
  steps.forEach((b, i) => b.addEventListener("click", () => {
    take();
    bar.value = i * 100 + (calm ? 80 : 0);
    draw();
    if (!calm) go(i * 100 + 80, 1100);
  }));
  document.addEventListener("langchange", draw);
  draw();
  if (!calm) {
    const io = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      io.disconnect();
      if (!taken) { bar.value = 0; go(590, 15000); }
    }, { threshold: 0.6 });
    io.observe(stage);
  }

  // ---- The beams from the computer to each screen are measured, so they meet at any width.
  const reach = $("#reach"), wires = $("svg", reach), pc = $(".home-pc img", reach), devs = $$(".dev", reach), paths = $$("path", wires);
  const wire = () => {
    const b = reach.getBoundingClientRect(), p = pc.getBoundingClientRect(), x0 = p.right - b.left, y0 = p.top + p.height / 2 - b.top;
    wires.setAttribute("viewBox", `0 0 ${b.width} ${b.height}`);
    devs.forEach((d, i) => {
      const r = d.getBoundingClientRect(), x = r.left - b.left, y = r.top + r.height / 2 - b.top, m = (x - x0) / 2;
      paths[i].setAttribute("d", `M${x0} ${y0}C${x0 + m} ${y0} ${x0 + m} ${y} ${x} ${y}`);
    });
  };
  new ResizeObserver(wire).observe(reach);
})();
