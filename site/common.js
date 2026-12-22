// What every page shares, loaded before its own script: the translated strings, the site's root,
// the visitor's system, the release links and the copy buttons. One copy of each, so the home
// page and the download page cannot drift apart.
// It runs in the head, so the page knows the visitor's system before it is first drawn.
document.documentElement.classList.add("js");

const AB = (() => {
  // The site root is where this file lives, so it is right from any folder, translated pages too.
  const ROOT = new URL("./", document.currentScript.src).href;

  // A translated page carries its strings in window.I18N (site/tools/i18n.py), swapped by lang.js
  // when the language changes; English is the fallback.
  const t = (s, vars = {}) => ((window.I18N || {})[s] || s).replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? `{${k}}`);
  const locale = () => (window.I18N && window.I18N._locale) || "en-GB";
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
    if (/aarch64|arm/i.test(`${platform} ${navigator.platform}`)) return null;
    if (/linux|x11/i.test(platform) || /linux/i.test(ua)) return "linux";
    return null;
  }
  const os = detect();
  const phone = os === "android" || os === "ios";
  document.documentElement.dataset.os = os || "other";
  if (phone) document.documentElement.dataset.device = "phone";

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

  // The word on the home page's button. A script right after the button calls this, so the first
  // thing drawn already names the visitor's system.
  const word = (to = os) => {
    const el = document.querySelector("[data-dl-word]");
    if (el) el.textContent = to ? t("Download for {os}", { os: names[to] }) : t("Download Anibeam");
  };

  // The phone's menu closes on a press outside it and on Escape, which hands focus back.
  document.addEventListener("click", (e) => {
    const menu = document.querySelector(".menu[open]");
    if (menu && (!menu.contains(e.target) || e.target.closest(".menu a"))) menu.open = false;
  });
  document.addEventListener("keydown", (e) => {
    const menu = document.querySelector(".menu[open]");
    if (e.key !== "Escape" || !menu) return;
    menu.open = false;
    menu.querySelector("summary").focus();
  });

  // Copy buttons: copy the command, say so out loud for screen readers, and when the clipboard is
  // refused, select the command so a keyboard copy works.
  const live = document.createElement("span");
  live.className = "visually-hidden";
  live.setAttribute("aria-live", "polite");
  document.addEventListener("DOMContentLoaded", () => {
    document.body.append(live);
    // A command wider than its box scrolls, so the keyboard has to be able to reach it.
    for (const el of document.querySelectorAll(".term code, .tree")) if (el.scrollWidth > el.clientWidth) el.tabIndex = 0;
  });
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

  return { ROOT, t, locale, names, os, phone, macChip, releases: loadReleases, word };
})();
