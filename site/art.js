// The art credits page: every poster and still the site shows, from the same credits files the
// posters read (img/posters/credits.json, img/art/credits.json), by artist and then by work.
(() => {
  for (const grid of document.querySelectorAll(".art-grid")) {
    fetch(AB.ROOT + grid.dataset.src)
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then(({ artists = {} }) => {
        const items = Object.entries(artists).sort(([, a], [, b]) => (a.by || "").localeCompare(b.by || "") || (a.work || "").localeCompare(b.work || ""));
        for (const [slug, a] of items) {
          const card = document.createElement("figure");
          card.className = "art-card";
          const pic = document.createElement("span");
          pic.className = "art-pic";
          const img = document.createElement("img");
          img.src = `${AB.ROOT}${grid.dataset.dir}${slug}.webp`;
          img.alt = a.work || "";
          img.loading = "lazy";
          pic.append(img);
          const cap = document.createElement("figcaption");
          const work = document.createElement("b");
          work.textContent = a.work || slug;
          const by = document.createElement(a.url ? "a" : "span");
          by.className = "art-by";
          by.textContent = a.by || "";
          if (a.url) { by.href = a.url; by.rel = "noopener"; }
          cap.append(work, by);
          if (a.license) { const lic = document.createElement("span"); lic.className = "art-lic"; lic.textContent = a.license; cap.append(lic); }
          card.append(pic, cap);
          grid.append(card);
        }
      })
      .catch(() => {});
  }
})();
