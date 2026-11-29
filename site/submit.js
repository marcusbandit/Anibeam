// The poster submission page: pick or drop an image, see it as a poster with your credit on it,
// and send it to the developer endpoints (relay/dev, POST /posters). The checks here are the same
// ones the Worker makes, so most mistakes are caught before anything is sent.
(() => {
  const ENDPOINT = "https://dev.anibeam.app/posters";
  const MAX = 8 * 1024 * 1024;
  const TYPES = ["image/png", "image/jpeg", "image/webp"];
  const t = AB.t;
  const form = document.getElementById("sub-form");
  if (!form) return;
  const drop = document.getElementById("drop"), input = document.getElementById("f-image");
  const preview = document.getElementById("drop-img"), mark = document.getElementById("drop-mark");
  const error = document.getElementById("sub-error"), send = document.getElementById("sub-send");
  const done = document.getElementById("sub-done"), again = document.getElementById("sub-again");
  const fields = form.querySelector(".fields");
  const MESSAGES = {
    image: "Choose an image first",
    type: "Use a PNG, JPEG or WebP image",
    size: "The image is over 8 MB",
    dimensions: "The poster needs to be portrait 2:3, at least 640 x 960 px",
    name: "Add a name for the credit",
    link: "Enter a full https link",
    consent: "Tick both boxes to send",
    rate: "Too many uploads from here. Try again in a few minutes",
    net: "Could not reach the server. Try again",
    full: "We have more posters than we can look at right now. Try again in a few days",
    note: "The note is too long",
    title: "The show title is too long",
    server: "Something went wrong on our side. Try again later",
  };
  let file = null, url = null;

  const fail = (code) => { error.textContent = t(MESSAGES[code] || MESSAGES.server); error.hidden = false; };
  const clear = () => { error.hidden = true; };

  // An image is taken only if it fits: its type, its size, and a 2:3 portrait of at least 640 x 960.
  function take(f) {
    clear();
    if (!f) return;
    if (!TYPES.includes(f.type)) return fail("type");
    if (f.size > MAX) return fail("size");
    const next = URL.createObjectURL(f);
    const probe = new Image();
    probe.onload = () => {
      const w = probe.naturalWidth, h = probe.naturalHeight;
      if (w < 640 || h < 960 || Math.abs(w / h - 2 / 3) > 0.02) { URL.revokeObjectURL(next); return fail("dimensions"); }
      if (url) URL.revokeObjectURL(url);
      file = f; url = next;
      preview.src = url;
      drop.classList.add("has");
    };
    probe.onerror = () => { URL.revokeObjectURL(next); fail("type"); };
    probe.src = next;
  }
  input.addEventListener("change", () => take(input.files[0]));
  drop.addEventListener("dragover", (e) => { e.preventDefault(); drop.classList.add("over"); });
  drop.addEventListener("dragleave", () => drop.classList.remove("over"));
  drop.addEventListener("drop", (e) => { e.preventDefault(); drop.classList.remove("over"); take(e.dataTransfer.files[0]); });
  drop.addEventListener("click", (e) => { if (drop.classList.contains("has") && !e.target.closest("label")) input.click(); });

  // The preview carries the credit as the site would show it.
  const name = form.elements.name;
  const credit = () => { mark.textContent = name.value.trim(); mark.hidden = !name.value.trim(); };
  name.addEventListener("input", credit);
  credit();

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    clear();
    if (!file) return fail("image");
    if (!name.value.trim()) return fail("name");
    const link = form.elements.link.value.trim();
    if (link) { try { if (new URL(link).protocol !== "https:") throw 0; } catch { return fail("link"); } }
    if (!form.elements.original.checked || !form.elements.license.checked) return fail("consent");
    const body = new FormData();
    body.append("image", file);
    body.append("name", name.value.trim());
    if (link) body.append("link", link);
    for (const k of ["title", "note"]) { const v = form.elements[k].value.trim(); if (v) body.append(k, v); }
    body.append("original", "yes");
    body.append("license", "CC BY 4.0");
    send.disabled = true;
    const label = send.textContent;
    send.textContent = t("Sending");
    try {
      const r = await fetch(ENDPOINT, { method: "POST", body });
      if (r.status === 201) { fields.hidden = true; done.hidden = false; return; }
      if (r.status === 413) return fail("size");
      if (r.status === 429) return fail("rate");
      const j = await r.json().catch(() => ({}));
      // A refusal the page has no words for still says it came from the server, not the network.
      fail(MESSAGES[j.error] ? j.error : "server");
    } catch {
      fail("net");
    } finally {
      send.disabled = false;
      send.textContent = label;
    }
  });
  again.addEventListener("click", () => {
    form.reset();
    file = null;
    if (url) URL.revokeObjectURL(url);
    url = null;
    preview.removeAttribute("src");
    drop.classList.remove("has");
    credit();
    done.hidden = true;
    fields.hidden = false;
  });
})();
