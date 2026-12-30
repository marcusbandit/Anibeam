// What every page shares, loaded before its own script: the translated strings, the site's root,
// the visitor's system, the release links and the copy buttons. One copy of each, so the home
// page and the download page cannot drift apart.
// It loads in the head without defer, so the first paint already knows the visitor's system
// (#1204). The body is not there yet while it runs.
document.documentElement.classList.add("js");

const AB = (() => {
  // The site root is where this file lives, so it is right from any folder, translated pages too.
  const ROOT = new URL("./", document.currentScript.src).href;

  // A translated page carries its strings in window.I18N (site/tools/i18n.py), swapped by lang.js
  // when the language changes; English is the fallback.
  const t = (s, vars = {}) => ((window.I18N || {})[s] || s).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? `{${k}}`);
  const locale = () => (window.I18N && window.I18N._locale) || document.documentElement.lang || "en";
  const names = { linux: "Linux", windows: "Windows", mac: "Mac", android: "Android", ios: "iPhone" };

  // The visitor's system: linux, mac, windows, android, ios, or null when it is none we build for
  // (ARM Linux, an Intel Mac Chromium can name). A Mac whose chip the browser will not say is
  // "mac" with mac.sure false: Safari and Firefox never tell, so the dmg is offered with its chip.
  function detect() {
    const ua = navigator.userAgent;
    const platform = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    if (/android/i.test(ua)) return "android";
    if (/iphone|ipad|ipod/i.test(ua)) return "ios";
    if (/win/i.test(platform) || /windows/i.test(ua)) return "windows";
    if (/mac/i.test(platform) || /mac os x/i.test(ua)) return navigator.maxTouchPoints > 1 ? "ios" : "mac"; // an iPad asks for the desktop site
    if (/aarch64|arm/i.test(platform)) return null;
    if (/linux|x11/i.test(platform) || /linux/i.test(ua)) return "linux";
    return null;
  }
  const os = detect();
  const phone = os === "android" || os === "ios";
  document.documentElement.dataset.os = os || "other";
  if (phone) document.documentElement.dataset.device = "phone";

  // The home page's main buttons in the words and the state of the visitor's system. The page calls
  // this right after each group of buttons, so none is painted as another system's first; app.js
  // calls it again when the language or what is known of a Mac's chip changes.
  function dressButtons(intelMac = false) {
    let text = t("Download Anibeam");
    if (os === "ios") text = t("Coming to iPhone soon");
    else if (os === "android") text = t("Get the Android app");
    else if (os && !intelMac) text = t("Download for {os}", { os: names[os] });
    for (const m of document.querySelectorAll(".dl-auto")) {
      m.querySelector("span").textContent = m.classList.contains("started") ? t("Download started") : text;
      if (os !== "ios") continue;
      m.removeAttribute("href");
      m.setAttribute("aria-disabled", "true");
      m.classList.replace("btn-primary", "btn-ghost");
      m.classList.add("is-soon");
    }
  }

  // Whether the Mac is Apple silicon: yes, no, or unknown (null) where the browser will not say.
  const macChip = (os !== "mac" || !(navigator.userAgentData && navigator.userAgentData.getHighEntropyValues))
    ? Promise.resolve(null)
    : navigator.userAgentData.getHighEntropyValues(["architecture"]).then((v) => v.architecture !== "x86").catch(() => null);

  // The release links, written when the site deploys (tools/releases.py). When the file is missing
  // the links stay on the releases page. A deploy can fail or lag behind a release, so the page
  // also asks GitHub which releases are newest and takes any it has that the file does not (#1612).
  let releases;
  const loadReleases = () => (releases ??= Promise.all([
    fetch(ROOT + "releases.json").then((r) => (r.ok ? r.json() : null)).catch(() => null),
    liveReleases(),
  ]).then(([baked, live]) => merge(baked, live)));

  const MATCH = {
    appimage: (n) => n.endsWith(".AppImage"),
    deb: (n) => n.endsWith("_amd64.deb"),
    rpm: (n) => n.endsWith(".x86_64.rpm"),
    dmg: (n) => n.endsWith(".dmg"),
    setup: (n) => n.endsWith("-setup.exe"),
    zip: (n) => /windows.*\.zip$/.test(n),
    apk: (n) => n.endsWith(".apk"),
    ipa: (n) => n.endsWith(".ipa"),
  };
  const DESKTOP = ["appimage", "deb", "rpm", "dmg", "setup", "zip"];
  const PHONE = ["apk", "ipa"];

  // The same picks as releases.py, from GitHub's list. One call per visitor every ten minutes at
  // most, kept in sessionStorage; GitHub allows 60 an hour per address without a token.
  async function liveReleases() {
    const KEY = "ab-releases";
    try {
      const kept = JSON.parse(sessionStorage.getItem(KEY) || "null");
      if (kept && Date.now() - kept.at < 600000) return kept.data;
    } catch {}
    let list;
    try {
      const ctl = new AbortController();
      const stop = setTimeout(() => ctl.abort(), 4000);
      const r = await fetch("https://api.github.com/repos/marcusbandit/Anibeam/releases?per_page=50", {
        headers: { Accept: "application/vnd.github+json" },
        signal: ctl.signal,
      });
      clearTimeout(stop);
      if (!r.ok) return null;
      list = (await r.json()).filter((x) => !x.draft);
    } catch {
      return null;
    }
    const shape = (x, keys) => {
      if (!x) return null;
      const assets = {}, sizes = {};
      for (const k of keys) {
        const a = x.assets.find((a) => MATCH[k](a.name));
        if (a) { assets[k] = a.browser_download_url; sizes[k] = a.size; }
      }
      return { tag: x.tag_name, version: x.tag_name.replace(/^(android-)?v/, ""), published: x.published_at, url: x.html_url, assets, sizes };
    };
    const semver = (tag) => (tag.match(/\d+/g) || []).slice(0, 3).map(Number);
    const newestBy = (xs, cmp) => xs.reduce((a, b) => (a && cmp(a, b) >= 0 ? a : b), null);
    const bySemver = (a, b) => { const x = semver(a.tag_name), y = semver(b.tag_name); for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i]; return 0; };
    const byDate = (a, b) => a.published_at.localeCompare(b.published_at);
    const pick = (stableRe, nightlyRe, keys, needFinal) => {
      const stable = newestBy(list.filter((x) => stableRe.test(x.tag_name) && (!needFinal || !x.prerelease)), bySemver);
      let nightly = newestBy(list.filter((x) => nightlyRe.test(x.tag_name)), byDate);
      if (nightly && stable && nightly.published_at <= stable.published_at) nightly = null;
      return [shape(stable, keys), shape(nightly, keys)];
    };
    const [stable, nightly] = pick(/^v\d+\.\d+\.\d+$/, /^v[\d.]+-nightly\./, DESKTOP, true);
    const [phone, phone_nightly] = pick(/^android-v\d+\.\d+\.\d+$/, /^android-v[\d.]+-nightly\./, PHONE, false);
    const data = { stable, nightly, phone, phone_nightly, tags: list.map((x) => x.tag_name) };
    try { sessionStorage.setItem(KEY, JSON.stringify({ at: Date.now(), data })); } catch {}
    return data;
  }

  // GitHub's answer wins where it names a different release. One the deploy never saw has no notes
  // page yet, so it points at What's new, or Coming next for a nightly when the file did.
  function merge(baked, live) {
    if (!live) return baked;
    if (!baked) return live;
    const out = { ...baked, tags: [...new Set([...(baked.tags || []), ...live.tags])].sort() };
    for (const k of ["stable", "nightly", "phone", "phone_nightly"]) {
      // A list of 50 can miss an old stable release; never drop one the file has.
      if (!live[k] && k in { stable: 1, phone: 1 }) continue;
      if ((live[k] && live[k].tag) === (baked[k] && baked[k].tag)) continue;
      const next = baked[k] && baked[k].notes === "whats-new/#next" && k.endsWith("nightly");
      out[k] = live[k] && { ...live[k], notes: next ? "whats-new/#next" : "whats-new/" };
    }
    return out;
  }

  // The iPhone has no store to install from: its IPA is opened in a sideloading app through the
  // install page (install/index.html), which passes on only an IPA of this project's releases.
  const installLink = (to, ipa) => `${ROOT}install/?to=${to}&url=${encodeURIComponent(ipa)}`;
  // Adding the site's one source (Anibeam and Anibeam Nightly) to the app, through the same page:
  // GitHub strips custom schemes from a README, so every link goes through https.
  const sourceLink = (to) => `${ROOT}install/?to=${to}&source=1`;

  // Copy buttons: copy the command, say so out loud for screen readers, and when the clipboard is
  // refused, select the command so a keyboard copy works.
  const live = document.createElement("span");
  live.className = "visually-hidden";
  live.setAttribute("aria-live", "polite");
  document.addEventListener("DOMContentLoaded", () => document.body.append(live));
  document.addEventListener("click", async (e) => {
    const b = e.target.closest(".copy");
    if (!b) return;
    try {
      await navigator.clipboard.writeText(b.dataset.copy);
      b.textContent = t("Copied");
      b.classList.add("done");
      live.textContent = t("Copied");
      setTimeout(() => { b.textContent = t("Copy"); b.classList.remove("done"); }, 1600);
    } catch {
      const code = b.parentElement.querySelector("code");
      if (code) getSelection().selectAllChildren(code);
      live.textContent = t("Selected. Press Ctrl+C to copy.");
    }
  });

  return { ROOT, t, locale, names, os, phone, dressButtons, macChip, releases: loadReleases, installLink, sourceLink };
})();

// The bar's menus (the docs, the languages) close on a click outside them, on picking a guide (the
// docs swap in place, so the bar stays) and on Escape, which hands focus back to the button.
(() => {
  const open = () => [...document.querySelectorAll(".nav-docs[open], .nav-lang[open]")];
  document.addEventListener("click", (e) => { for (const m of open()) if (!m.contains(e.target) || e.target.closest(".docs-menu a")) m.open = false; });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") for (const m of open()) { m.open = false; m.querySelector("summary").focus(); }
  });
})();
