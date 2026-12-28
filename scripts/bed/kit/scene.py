"""What a check reads off the scene in the window, as JS for an eval step. It works in a drive
and through `anibeam ctl`, where the driver is `control.running` and not `driver.item`."""

import json

D = "(driver.item || control.running)"

# Helpers kept in vars for the rest of a run: every control of one kind on the page, brought
# into view before a click, and pressed through the window system the way a click step does.
KIT = r"""
vars.scrollTo = function(target) {
  for (var p = target.parent; p; p = p.parent) {
    if (p.contentY !== undefined && p.contentHeight !== undefined && p.contentItem !== undefined && p.height > 0 && p.contentHeight > p.height) {
      var y = target.mapToItem(p.contentItem, 0, 0).y;
      if (y < p.contentY + 60 || y + target.height > p.contentY + p.height - 60)
        p.contentY = Math.max(0, Math.min(y - p.height / 3, p.contentHeight - p.height));
      return true;
    }
  }
  return false;
};
vars.labelOf = function(it) {
  for (var p = it.parent, d = 0; p && d < 8; p = p.parent, d++) {
    if (typeof p.label === 'string' && p.label) return p.label;
    if (typeof p.title === 'string' && p.title && d < 4) return p.title;
  }
  return '';
};
vars.controls = function() {
  var out = [], seen = {};
  function walk(it) {
    if (!it || !it.visible || it.opacity === 0) return;
    var k = (driver.item || control.running).kindOf(it), c = null;
    if (k === 'Switch' && it.checked !== undefined && typeof it.toggled === 'function')
      c = {kind: 'Switch', state: it.checked, n: 2};
    else if (k === 'Seg' && it.options && it.options.length > 1 && it.cellItem)
      c = {kind: 'Seg', state: it.index, n: it.options.length};
    else if (k === 'Choice' && it.options && it.options.length > 1 && it.prefix)
      c = {kind: 'Choice', state: it.current, n: it.options.length, ids: it.options.map(function(o) { return o.id })};
    if (c) {
      var id = c.kind + ':' + (it.objectName || (c.kind === 'Choice' ? it.prefix : '') || vars.labelOf(it) || it.accessibleName || '?');
      seen[id] = (seen[id] || 0) + 1;
      if (seen[id] > 1) id += '#' + seen[id];
      c.id = id; c.item = it; c.enabled = it.enabled !== false;
      out.push(c);
      if (c.kind === 'Choice') return;
    }
    var ks = it.children;
    for (var i = 0; i < ks.length; i++) walk(ks[i]);
  }
  walk(frame.item.pageItem);
  return out;
};
vars.list = function() { return vars.controls().map(function(c) { return [c.id, c.kind, c.state, c.enabled, c.n, c.ids || null] }) };
vars.find = function(id) { return vars.controls().filter(function(c) { return c.id === id })[0] || null };
vars.targetOf = function(c, next) {
  if (c.kind === 'Switch') return c.item;
  if (c.kind === 'Seg') return c.item.cellItem(next);
  return (driver.item || control.running).findItem(c.item.prefix + '-' + c.ids[next]);
};
vars.press = function(target) {
  var at = (driver.item || control.running).onScreen(target);
  if (!at) return false;
  Shell.driveMouse(window, 0, at.x, at.y, Qt.NoButton, 0);
  Shell.driveMouse(window, 1, at.x, at.y, Qt.LeftButton, 0);
  vars.held = at;
  return true;
};
vars.release = function() { if (vars.held) Shell.driveMouse(window, 3, vars.held.x, vars.held.y, Qt.LeftButton, 0); vars.held = null; return true };
true
"""

# Words a person sees cut: elided, or wider than their box with nothing to elide them, and
# on screen. [text, x, y, width, how]
CUT = r"""(function() { var D = (driver.item || control.running), out = [];
 function walk(it) { if (!it || !it.visible || it.opacity === 0) return;
  if (it.lineCount !== undefined && it.truncated !== undefined && it.text !== undefined && String(it.text).trim() !== '' && it.width > 0) {
   var over = it.wrapMode === Text.NoWrap && it.elide === Text.ElideNone && it.implicitWidth > it.width + 1;
   if ((it.truncated || over) && D.onScreen(it)) { var p = it.mapToItem(null, 0, 0);
    out.push([String(it.text).slice(0, 60), Math.round(p.x), Math.round(p.y), Math.round(it.width), it.truncated ? 'elided' : 'over']) } }
  var k = it.children; for (var i = 0; i < k.length; i++) walk(k[i]) }
 walk(window.contentItem); return out })()"""

# Words drawn over other words: two pieces of text on screen whose drawn boxes cross by more
# than a third of the smaller one. [[text, text], ...]
OVERLAP = r"""(function() { var D = (driver.item || control.running), rows = [];
 function walk(it, popup) { if (!it || !it.visible || it.opacity === 0) return;
  if (/^Tool[tT]ip/.test(D.kindOf(it))) return;
  if (it.paintedWidth !== undefined && it.text !== undefined && String(it.text).trim() !== '' && it.width > 0 && D.onScreen(it)) {
   var p = it.mapToItem(null, 0, 0), w = Math.min(it.width, it.paintedWidth), h = Math.min(it.height, it.paintedHeight);
   var x = p.x + (it.horizontalAlignment === Text.AlignHCenter ? (it.width - w) / 2 : it.horizontalAlignment === Text.AlignRight ? it.width - w : 0);
   var y = p.y + (it.verticalAlignment === Text.AlignVCenter ? (it.height - h) / 2 : it.verticalAlignment === Text.AlignBottom ? it.height - h : 0);
   if (w > 2 && h > 2) rows.push({t: String(it.text).slice(0, 40), x: x, y: y, w: w, h: h, item: it}) }
  var k = it.children; for (var i = 0; i < k.length; i++) walk(k[i]) }
 walk(window.contentItem);
 function inside(a, b) { for (var q = a.item.parent; q; q = q.parent) if (q === b.item) return true; return false }
 var out = [];
 for (var i = 0; i < rows.length; i++) for (var j = i + 1; j < rows.length; j++) { var a = rows[i], b = rows[j];
  var ix = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x), iy = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
  if (ix <= 0 || iy <= 0 || inside(a, b) || inside(b, a)) continue;
  if (ix * iy > Math.min(a.w * a.h, b.w * b.h) / 3) out.push([a.t, b.t]) }
 return out.slice(0, 20) })()"""


def into_view(name: str) -> dict:
    """An eval step that scrolls the page until the named item is in view. True when found."""
    js = ("(function(n) { var t = (driver.item || control.running).findItem(n); if (!t) return false;"
          " for (var p = t.parent; p; p = p.parent) {"
          "  if (p.contentY !== undefined && p.contentHeight !== undefined && p.contentItem !== undefined && p.height > 0 && p.contentHeight > p.height) {"
          "   var y = t.mapToItem(p.contentItem, 0, 0).y;"
          "   if (y < p.contentY + 60 || y + t.height > p.contentY + p.height - 60) p.contentY = Math.max(0, Math.min(y - p.height / 3, p.contentHeight - p.height));"
          "   break } }"
          " return true })(%s)" % json.dumps(name))
    return {"eval": js}


def tap(name: str) -> list:
    """Steps that bring the named item into view and click it, as a person scrolls to it."""
    return [into_view(name), {"wait": 350}, {"click": name}]


def skip_onboarding(w):
    """In a window on a fresh root: Skip setup, once onboarding is up and its button drawn."""
    if w.eval("!!frame.item.onboardingPanel && frame.item.onboardingPanel.visible"):
        w.run([{"until": "(driver.item || control.running).findItem('onboarding-skip-all') !== null", "timeout": 15000},
               {"click": "onboarding-skip-all"}, {"until": "!frame.item.onboardingPanel.visible", "timeout": 10000}])
