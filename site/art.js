// The art page: every poster on the site from img/posters/credits.json, the ones artists sent in
// first, newest first. A press opens the work with its artist, license and source.
(() => {
  const shelf = document.getElementById("shelf"), who = document.getElementById("who"), work = document.getElementById("work");
  const el = (tag, text, attrs = {}) => Object.assign(document.createElement(tag), { textContent: text }, attrs);
  // "Shichimi (Pepper&Carrot)" is one work in a series; the credit file keeps the full name.
  const short = (name) => name.replace(/\s*\((?:Pepper&Carrot|Morevna Project|concept art)\)/, "");

  fetch(`${AB.ROOT}img/posters/credits.json`).then((r) => r.json()).then(({ artists }) => {
    const all = Object.entries(artists).sort(([, a], [, b]) => (b.submitted || "").localeCompare(a.submitted || "") || a.work.localeCompare(b.work));
    const by = new Map();
    for (const [slug, a] of all) {
      by.set(a.by, (by.get(a.by) || 0) + 1);
      const card = el("button", "", { type: "button" });
      card.dataset.js = "";
      card.dataset.by = a.by;
      const label = el("span", "");
      label.append(el("b", short(a.work)), el("small", a.by));
      card.append(el("img", "", { src: `${AB.ROOT}img/posters/${slug}.webp`, alt: "", loading: "lazy", width: 640, height: 960 }), label);
      card.addEventListener("click", () => {
        work.querySelector("img").src = card.querySelector("img").src;
        work.querySelector("h2").textContent = a.work;
        work.querySelector(".by").textContent = a.by;
        work.querySelector(".lic").textContent = a.license || "";
        const source = work.querySelector("a");
        source.hidden = !a.url;
        if (a.url) source.href = a.url;
        work.showModal();
      });
      shelf.append(card);
    }
    who.querySelector("button").append(el("small", all.length));
    who.querySelector("small").dataset.js = "";
    for (const [name, n] of [...by].sort((a, b) => b[1] - a[1])) {
      const b = el("button", name, { type: "button" });
      b.dataset.js = "";
      b.dataset.by = name;
      b.setAttribute("aria-pressed", "false");
      b.append(el("small", n));
      who.append(b);
    }
  }).catch(() => {});

  who.addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    for (const x of who.children) x.setAttribute("aria-pressed", String(x === b));
    for (const p of shelf.children) p.hidden = Boolean(b.dataset.by) && p.dataset.by !== b.dataset.by;
  });
  work.addEventListener("click", (e) => { if (e.target === work || e.target.closest("[data-close]")) work.close(); });
})();
