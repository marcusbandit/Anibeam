// The download page: pick a system, get its file. The links come from the release list the site was
// built with, joined by what GitHub says now (common.js); without either they lead to the releases
// page. The address can ask for a system (#windows), a terminal way (#get-scoop, #terminal) or the
// channel (#nightly, ?channel=nightly).
(() => {
  const { t, locale, ROOT } = AB;
  const page = document.querySelector(".dl-page");
  const picks = [...page.querySelectorAll(".pick button")];
  const cards = [...page.querySelectorAll(".card")];
  const channels = [...page.querySelectorAll(".channel button")];
  let rel = null;

  const shown = (el) => getComputedStyle(el).display !== "none";
  const select = (tabs, on) => {
    for (const b of tabs) {
      b.setAttribute("aria-selected", String(b === on));
      b.tabIndex = b === on ? 0 : -1;
    }
  };

  function pick(os) {
    select(picks, picks.find((b) => b.dataset.os === os));
    for (const c of cards) c.classList.toggle("on", c.dataset.os === os);
  }

  // The terminal ways of one system: a tab each, and only the scripts carry the nightly.
  function way(tab) {
    const all = [...tab.parentElement.children];
    select(all, tab);
    for (const b of all) document.getElementById(b.getAttribute("aria-controls")).hidden = b !== tab;
  }

  function channel(name) {
    page.dataset.channel = name;
    for (const b of channels) b.setAttribute("aria-pressed", String(b.dataset.channel === name));
    for (const list of page.querySelectorAll(".ways .tabs")) {
      const on = list.querySelector('[aria-selected="true"]');
      if (on.classList.contains("stable-only") && name === "nightly") way(list.children[0]);
    }
    if (rel) fill();
  }

  function fill() {
    const nightly = page.dataset.channel === "nightly";
    for (const card of cards) {
      const phone = ["android", "ios"].includes(card.dataset.os);
      const stable = phone ? rel.phone : rel.stable, next = phone ? rel.phone_nightly : rel.nightly;
      // No nightly newer than the release means Nightly offers the release's files, and says so.
      const from = (nightly && next) || stable;
      if (!from) continue;
      for (const a of card.querySelectorAll("[data-asset]")) {
        a.href = from.assets[a.dataset.asset] || from.url;
        // An iPhone build can be missing from a release; the rows for the apps stay.
        if (a.dataset.asset === "ipa") a.hidden = !from.assets.ipa;
        const size = a.querySelector("[data-size]"), bytes = from.sizes?.[a.dataset.asset];
        if (size) size.textContent = bytes ? `${Math.max(1, Math.round(bytes / 1048576))} MB` : "";
      }
      const bit = (tag, text) => Object.assign(document.createElement(tag), { textContent: text });
      const notes = bit("a", t("What's new"));
      notes.href = ROOT + (from.notes || "whats-new/");
      const all = bit("a", t("All releases"));
      all.href = "https://github.com/marcusbandit/Anibeam/releases";
      card.querySelector(".meta").replaceChildren(
        bit("span", from.version),
        bit("span", nightly && !next
          ? t("No nightly newer than {version} yet.", { version: from.version })
          : new Date(from.published).toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric" })),
        notes, all);
    }
  }

  function follow(hash) {
    const h = hash.slice(1);
    if (h === "nightly") return channel("nightly");
    if (cards.some((c) => c.dataset.os === h)) return pick(h);
    const tab = h.startsWith("get-") && document.getElementById(`tab-${h.slice(4)}`);
    if (tab) {
      if (tab.classList.contains("stable-only")) channel("stable");
      pick(tab.closest(".card").dataset.os);
      way(tab);
      tab.closest(".ways").scrollIntoView({ block: "center" });
    }
    if (h === "terminal") page.querySelector(".card.on .ways")?.scrollIntoView({ block: "center" });
  }

  const arrows = (tabs, choose) => (e) => {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    const all = tabs().filter(shown), i = all.indexOf(e.target.closest("button"));
    if (!step || i < 0) return;
    e.preventDefault();
    const next = all[(i + step + all.length) % all.length];
    choose(next);
    next.focus();
  };
  for (const b of picks) b.addEventListener("click", () => {
    pick(b.dataset.os);
    history.replaceState(history.state, "", `#${b.dataset.os}`);
    if (innerWidth <= 700) page.querySelector(".card.on").scrollIntoView({ block: "nearest" });
  });
  page.querySelector(".pick").addEventListener("keydown", arrows(() => picks, (b) => pick(b.dataset.os)));
  for (const list of page.querySelectorAll(".ways .tabs")) {
    list.addEventListener("click", (e) => { const b = e.target.closest("button"); if (b) way(b); });
    list.addEventListener("keydown", arrows(() => [...list.children], way));
  }
  for (const b of channels) b.addEventListener("click", () => {
    channel(b.dataset.channel);
    history.replaceState(history.state, "", b.dataset.channel === "nightly" ? "#nightly" : location.pathname);
  });
  addEventListener("hashchange", () => follow(location.hash));
  document.addEventListener("langchange", () => { if (rel) fill(); });

  pick(AB.os || "linux");
  if (new URLSearchParams(location.search).get("channel") === "nightly") channel("nightly");
  follow(location.hash);
  AB.releases().then((r) => { rel = r; if (rel) fill(); });
})();
