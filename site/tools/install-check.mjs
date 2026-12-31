// usage: node site/tools/install-check.mjs
// Which links the install page (site/install/index.html) passes on, read from the page itself.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const page = readFileSync(new URL("../install/index.html", import.meta.url), "utf8");
const script = page.match(/<script>\n([\s\S]*?)<\/script>/)[1];
const { wanted, fromReleases } = new Function(script + "\nreturn { wanted, fromReleases };")();

const OWN = "https://github.com/marcusbandit/Anibeam/releases/download/";
const ask = (url, to = "altstore") => wanted("?" + new URLSearchParams({ to, url }));

for (const name of [
  "android-v2.7.0/Anibeam-2.7.0.ipa",
  "android-v2.7.0-nightly.20270113.41/Anibeam-2.7.0-nightly.20270113.41.ipa",
  "v2.7.0-pr.280.3/Anibeam-2.7.0-pr.280.3.ipa",
]) {
  assert.deepEqual(ask(OWN + name), { ipa: OWN + name, redirect: "altstore://install?url=" + encodeURIComponent(OWN + name) });
  const releases = { phone: { assets: { ipa: OWN + name } } };
  assert.equal(fromReleases(wanted("?to=sidestore&channel=stable"), releases).ipa, OWN + name);
}

for (const url of [
  OWN + "../../../../example/other/releases/download/v1/x.ipa",
  OWN + "%2e%2e/%2E%2e/%2e%2e/%2e%2e/example/other/releases/download/v1/x.ipa",
  OWN + "..\\..\\..\\..\\example\\other\\releases\\download\\v1\\x.ipa",
  OWN + "v1/%2e%2e%2fx.ipa",
  OWN + "v1/deeper/x.ipa",
  OWN + "v1/A.zip?x=.ipa",
  OWN + "v1/A.zip#.ipa",
  OWN + "v1/A.zip",
  "https://github.com/example/other/releases/download/v1/x.ipa",
  "https://someone@github.com/marcusbandit/Anibeam/releases/download/v1/x.ipa",
  "https://example.com/marcusbandit/Anibeam/releases/download/v1/x.ipa",
  "http://github.com/marcusbandit/Anibeam/releases/download/v1/x.ipa",
  "javascript:alert(1)//x.ipa",
  "x.ipa",
]) assert.ok(ask(url).error, url);

assert.ok(wanted("?to=other&url=" + OWN + "v1/x.ipa").error);
assert.equal(wanted("?to=livecontainer&source=1").feed, "https://anibeam.app/altstore/source.json");
console.log("install page: only this project's IPAs are passed on");
