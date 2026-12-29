// The home page. Shared pieces (strings, the visitor's system, the release links, copy buttons)
// come from common.js, which loads first.
// Pauses infinite motion (the hero's lanes) while it is more than half a window off screen.
const motionGate = (el) => {
  if (!el || !("IntersectionObserver" in window)) return;
  // CSS reads --motion; an SVG's own animation (the cast arc's dot) is paused through its clock.
  const svgs = [...el.querySelectorAll("svg")].filter((svg) => svg.querySelector("animate, animateMotion, animateTransform"));
  new IntersectionObserver((es) => {
    const e = es[es.length - 1];
    el.style.setProperty("--motion", e.isIntersecting ? "running" : "paused");
    svgs.forEach((svg) => (e.isIntersecting ? svg.unpauseAnimations() : svg.pauseAnimations()));
  }, { rootMargin: "50% 0px" }).observe(el);
};

// Adds `in` the first time an element is mostly on screen, which plays its one action.
const onceInView = (els, threshold = 0.45) => {
  if (!("IntersectionObserver" in window)) { els.forEach((el) => el.classList.add("in")); return; }
  const io = new IntersectionObserver((entries) => {
    for (const e of entries) if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
  }, { threshold });
  els.forEach((el) => io.observe(el));
};

// The two download buttons lead to the visitor's own file in the newest release. Without
// JavaScript, or for a system we build nothing for, they lead to the download page. A Mac whose
// chip the browser keeps quiet goes there too, where the dmg says it is for Apple silicon; an
// Intel Mac gets no file that will not run.
(() => {
  const { t, names, os } = AB;
  const mains = [...document.querySelectorAll(".dl-auto")];
  const want = { linux: ["stable", "appimage"], windows: ["stable", "setup"], mac: ["stable", "dmg"], android: ["phone", "apk"] }[os];
  let file = null, direct = false;
  let chip = os === "mac" ? undefined : null;

  // Rewritten whole each time, so a Mac found to be Intel goes back to the plain words, and a
  // new language gets them in its own.
  function label() {
    let text = t("Download Anibeam");
    if (os === "ios") text = t("Coming to iPhone soon");
    else if (os === "android") text = t("Get the Android app");
    else if (want && !(os === "mac" && chip === false)) text = t("Download for {os}", { os: names[os] });
    for (const m of mains) {
      m.querySelector("span").textContent = m.classList.contains("started") ? t("Download started") : text;
      const next = m.parentElement.querySelector(".dl-other.next");
      if (next) next.textContent = t("Getting started");
    }
  }
  function aim() {
    const sure = os !== "mac" || chip === true;
    for (const m of mains) {
      if (os === "ios") {
        m.removeAttribute("href");
        m.setAttribute("aria-disabled", "true");
        m.classList.replace("btn-primary", "btn-ghost");
        m.classList.add("is-soon");
      }
      else if (file && sure) m.href = file;
    }
  }
  // A press that starts a download says so for a moment, and "Other platforms" beside it becomes the
  // next step. A press that only opens a page changes nothing.
  for (const m of mains) m.addEventListener("click", (e) => {
    if (!direct || m.href !== file || e.defaultPrevented) return;
    clearTimeout(m.timer);
    m.style.minWidth = `${m.offsetWidth}px`;
    m.classList.add("started");
    m.timer = setTimeout(() => { m.classList.remove("started"); m.style.minWidth = ""; label(); }, 5000);
    const next = m.parentElement.querySelector(".dl-other");
    if (next) { next.href = `${AB.ROOT}wiki/${os === "android" ? "phone" : "getting-started"}/`; next.classList.add("next"); }
    label();
  });
  label();
  aim();
  document.addEventListener("langchange", label);
  if (!want) return;
  AB.macChip.then((c) => { chip = c; label(); aim(); });
  AB.releases().then((r) => {
    const from = r && r[want[0]];
    const asset = from && from.assets[want[1]];
    file = asset || (from ? from.url : null);
    direct = !!asset;
    aim();
  });
})();

motionGate(document.querySelector(".beams"));

motionGate(document.getElementById("lanes"));

// Each section plays its one action the first time it is mostly on screen.
// A scene (scenes.js) plays from the scroll instead.
onceInView([...document.querySelectorAll(".feat")].filter((f) => !f.closest("[data-scene]")), 0.4);
