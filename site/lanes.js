// The hero's five lanes of posters and the beams they ride, drawn in one canvas (light.js). The
// markup stays the source of every size, speed and credit, and what is shown wherever there is no
// WebGL or no motion; redesign.js then moves it with CSS.
AB.drawLanes = (hero, lanes, onLost) => {
  if (!AB.light || !("IntersectionObserver" in window) || !("ResizeObserver" in window) || !("roundRect" in CanvasRenderingContext2D.prototype)) return false;
  const TURN = Math.PI / 6, COS = Math.cos(TURN), SIN = Math.sin(TURN);
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  const num = (el, name) => parseFloat(el.style.getPropertyValue(name));

  // --ease of style.css, cubic-bezier(0.2, 0.7, 0.2, 1), solved for x
  const ease = (x) => {
    if (x <= 0 || x >= 1) return clamp(x);
    let lo = 0, hi = 1, t = x;
    for (let i = 0; i < 18; i++) {
      const u = 1 - t, at = 0.6 * u * u * t + 0.6 * u * t * t + t * t * t;
      if (at < x) lo = t; else hi = t;
      t = (lo + hi) / 2;
    }
    const u = 1 - t;
    return 2.1 * u * u * t + 3 * u * t * t + t * t * t;
  };

  const canvas = document.createElement("canvas");
  canvas.className = "lanes-gl";
  canvas.dataset.js = "";
  const st = AB.light.stage(canvas, hero, draw);
  if (!st) return false;
  const { gl } = st;

  // The mask that fades the lanes out behind the heading (.lanes in redesign.css), as three stops
  // along its own line: vertical on phones, 100 degrees from the tablet up.
  const MASK = `
uniform vec2 view; uniform vec3 fade; uniform vec3 at; uniform vec3 keep;
varying float m;
void place(vec2 q) { m = dot(vec3(q, 1.0), fade); gl_Position = vec4(q.x / view.x * 2.0 - 1.0, 1.0 - q.y / view.y * 2.0, 0.0, 1.0); }
`;
  const KEEP = `
uniform vec3 at; uniform vec3 keep; varying float m;
float mask() { return m < at.y ? mix(keep.x, keep.y, clamp((m - at.x) / (at.y - at.x), 0.0, 1.0)) : mix(keep.y, keep.z, clamp((m - at.y) / (at.z - at.y), 0.0, 1.0)); }
`;
  const cards = AB.light.program(gl,
    `attribute vec2 a; uniform vec4 box; varying vec2 uv; ${MASK}
void main() { uv = a; place(box.xy + a * box.zw); }`,
    `uniform sampler2D art; uniform float op; varying vec2 uv; ${KEEP}
void main() { gl_FragColor = texture2D(art, uv) * (op * mask()); }`);
  // One beam: its line and the line's glow, the wide soft light over them, and the glint running up
  // it now and then. Colours and stops are those of .lane::before, .lane-beam and .lane::after.
  const beam = AB.light.program(gl,
    `attribute vec2 a; uniform vec4 mid; uniform vec2 size; varying vec2 v; ${MASK}
void main() {
  vec2 d = (a * 2.0 - 1.0) * size;
  v = vec2((d.x + mid.z) / mid.w + 0.5, d.y);
  place(mid.xy + vec2(d.x * ${COS} + d.y * ${SIN}, d.y * ${COS} - d.x * ${SIN}));
}`,
    `uniform float op; uniform float s; uniform float h; uniform float dpr; uniform float glint; varying vec2 v; ${KEEP} ${AB.light.BLUR}
vec4 tint(float r, float g, float b, float a) { return vec4(r / 255.0, g / 255.0, b / 255.0, 1.0) * a; }
vec4 ramp(float t, float a, vec4 ca, float b, vec4 cb, float end) {
  return t < a ? ca * clamp(t / a, 0.0, 1.0) : t < b ? mix(ca, cb, (t - a) / (b - a)) : cb * clamp((end - t) / (end - b), 0.0, 1.0);
}
vec4 over(vec4 top, vec4 under) { return top + under * (1.0 - top.a); }
void main() {
  float y = abs(v.y);
  float line = clamp((h * 0.5 - y) * dpr + 0.5, 0.0, 1.0);
  vec4 c = tint(253.0, 201.0, 1.0, 0.45) * soft(y, h * 0.5 + 1.0, 6.0) * (1.0 - line);
  c = over(ramp((v.x - 0.04) / 0.92, 0.35, tint(253.0, 201.0, 1.0, 0.75), 0.7, tint(255.0, 238.0, 170.0, 0.95), 1.0) * line, c);
  c = over(ramp(v.x - 0.04, 0.26, tint(253.0, 201.0, 1.0, 0.14), 0.56, tint(255.0, 226.0, 120.0, 0.2), 0.88) * soft(y, s * 0.16, s * 0.12), c);
  float d = abs(v.x - glint);
  if (d < 0.36) {
    vec4 g = d < 0.12 ? mix(tint(255.0, 246.0, 210.0, 1.0), tint(255.0, 214.0, 110.0, 0.35), d / 0.12) : tint(255.0, 214.0, 110.0, 0.35) * ((0.36 - d) / 0.24);
    float far = 0.6 * (soft(y, 1.5, 9.06) + 0.95 * soft(y, 1.5, 9.54));
    c = over(tint(253.0, 201.0, 1.0, 1.0) * g.a * far, c);
    c = over(tint(253.0, 201.0, 1.0, 0.95) * g.a * soft(y, 1.5, 3.16), c);
    c = over(g * soft(y, 1.5, 1.0), c);
  }
  gl_FragColor = c * (op * mask());
}`);
  if (!cards || !beam) { st.stop(); return false; }
  AB.light.square(gl);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);

  lanes.classList.add("drawn");
  lanes.append(canvas);

  // What the markup says: each lane with its own posters once (the copies only close the loop).
  const rows = [...lanes.querySelectorAll(".lane")].map((el, i) => {
    const all = [...el.querySelectorAll(".poster")];
    return {
      el, i, all,
      op: num(el, "--op"), depth: num(el, "--depth"), dur: num(el, "--dur") * 1000,
      run: 0, held: false,
      posters: all.slice(0, all.length / 3).map((box) => ({ box, img: box.querySelector("img"), src: "", art: null, tex: null, look: "", mark: null })),
    };
  });
  const order = [...rows].sort((a, b) => Math.round(a.depth * 10) - Math.round(b.depth * 10) || a.i - b.i);

  // ---- Sizes, read from the page's own layout ----
  let W = 0, H = 0, X0 = 0, CH = 0, dpr = 1, fade = null, stops = null;
  function measure() {
    W = lanes.clientWidth; H = lanes.clientHeight;
    const ratio = Math.min(devicePixelRatio || 1, 2);
    if (matchMedia("(min-width: 761px)").matches) {
      const dx = Math.sin(Math.PI / 1.8), dy = -Math.cos(Math.PI / 1.8), len = W * dx + H * dy;
      fade = [dx / len, dy / len, 0.5 - (W * dx + H * dy) / 2 / len];
      stops = [[0.26, 0.42, 0.64], [0, 0.22, 1]];
      // Nothing left of the first stop is ever seen, so the canvas starts where the lanes do.
      X0 = clamp(Math.floor((0.26 - fade[2] - H * fade[1]) / fade[0]), 0, W - 1);
      CH = H;
    } else {
      fade = [0, 1 / H, 0];
      stops = [[0.3, 0.62, 0.82], [1, 0.35, 0]];
      X0 = 0;
      CH = Math.ceil(H * 0.82);
    }
    for (const r of rows) {
      r.on = r.el.offsetWidth > 0;
      if (!r.on) continue;
      r.B = r.el.offsetWidth;
      r.x = r.el.offsetLeft + r.B / 2;
      r.y = r.el.offsetTop + r.el.offsetHeight / 2;
      r.s = num(r.el, "--s");
      const [a, b] = r.all;
      r.w = a.offsetWidth;
      r.h = r.w * 1.5;
      r.step = b.offsetLeft - a.offsetLeft;
      r.turn = r.step * r.posters.length;
      if (r.w !== r.baked || ratio !== dpr) { r.baked = r.w; r.posters.forEach((p) => (p.look = "")); }
    }
    dpr = ratio;
    const w = Math.round((W - X0) * dpr), h = Math.round(CH * dpr);
    canvas.style.left = `${X0}px`;
    canvas.style.width = `${W - X0}px`;
    canvas.style.height = `${CH}px`;
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    gl.viewport(0, 0, w, h);
    for (const { p, u } of [cards, beam]) {
      gl.useProgram(p);
      gl.uniform2f(u.view, W - X0, CH);
      gl.uniform3f(u.fade, fade[0], fade[1], fade[2] + X0 * fade[0]);
      gl.uniform3fv(u.at, stops[0]);
      gl.uniform3fv(u.keep, stops[1]);
    }
    gl.useProgram(beam.p);
    gl.uniform1f(beam.u.dpr, dpr);
  }

  // ---- A poster's picture: its art, frame, shadow, light and credit, made once ----
  const SIDE = 34, TOP = 34, FOOT = 58;
  const pad = document.createElement("canvas"), ctx = pad.getContext("2d");
  const small = document.createElement("canvas"), tiny = small.getContext("2d");
  function bake(r, p, hot) {
    const { w, h } = r, round = r.s * 0.07;
    p.W = w + 2 * SIDE;
    p.H = h + TOP + FOOT;
    pad.width = Math.ceil(p.W * dpr);
    pad.height = Math.ceil(p.H * dpr);
    ctx.setTransform(pad.width / p.W, 0, 0, pad.height / p.H, 0, 0);
    ctx.translate(SIDE, TOP);
    ctx.imageSmoothingQuality = "high";
    const box = (g, k) => { ctx.beginPath(); ctx.roundRect(-g, -g, w + 2 * g, h + 2 * g, Math.max(0, k)); };
    // The three shadows of .lanes .poster img, under its own filter: the light, the drop, the ring.
    const shadow = (color, inset, y, blur) => {
      ctx.save();
      // The box itself stands above the picture, out of sight; only its shadow lands here
      ctx.shadowColor = color; ctx.shadowBlur = blur * dpr; ctx.shadowOffsetY = (y + 4 * h) * dpr;
      ctx.translate(0, -4 * h);
      box(-inset, round - inset); ctx.fill();
      ctx.restore();
    };
    shadow("rgba(225, 181, 10, 0.25)", 10, 0, 40);
    shadow("#000", 20, 24, 50);
    box(1, round + 1); ctx.fillStyle = "rgba(230, 230, 230, 0.1)"; ctx.fill();
    ctx.save();
    box(0, round); ctx.clip();
    if ("filter" in ctx) ctx.filter = "saturate(0.95)";
    ctx.drawImage(p.art, 0, 0, w, h);
    if ("filter" in ctx) ctx.filter = "none";
    ctx.fillStyle = "rgba(0, 0, 0, 0.1)"; ctx.fillRect(0, 0, w, h);
    ctx.restore();
    if (p.mark) {
      const css = getComputedStyle(p.mark), by = p.mark.classList.contains("by");
      ctx.font = `${css.fontWeight} ${css.fontSize} ${css.fontFamily}`;
      if ("letterSpacing" in ctx) ctx.letterSpacing = by ? "0px" : css.letterSpacing;
      const room = w - 12 - 12;
      let text = p.mark.textContent;
      if (ctx.measureText(text).width > room) {
        while (text && ctx.measureText(text + "\u2026").width > room) text = text.slice(0, -1);
        text += "\u2026";
      }
      const size = ctx.measureText(text), high = parseFloat(css.lineHeight), mw = Math.min(w - 12, size.width + 12), mh = high + 4;
      const x = 6, y = h - 6 - mh;
      p.tag = [x, y, mw, mh];
      // The frosted glass behind the credit: the art under it, blurred by way of a small copy.
      small.width = Math.max(1, Math.round(mw / 5)); small.height = Math.max(1, Math.round(mh / 5));
      const k = pad.width / p.W;
      tiny.imageSmoothingQuality = "high";
      tiny.drawImage(pad, (x + SIDE) * k, (y + TOP) * k, mw * k, mh * k, 0, 0, small.width, small.height);
      ctx.save();
      ctx.beginPath(); ctx.roundRect(x, y, mw, mh, 6); ctx.clip();
      ctx.drawImage(small, x, y, mw, mh);
      ctx.fillStyle = "rgba(8, 9, 12, 0.62)"; ctx.fillRect(x, y, mw, mh);
      ctx.restore();
      const up = size.fontBoundingBoxAscent || 9.2, down = size.fontBoundingBoxDescent || 2.7;
      const base = y + 2 + (high - up - down) / 2 + up;
      ctx.fillStyle = hot ? "#fff" : "rgba(255, 255, 255, 0.82)";
      ctx.fillText(text, x + 6, base);
      if (hot) ctx.fillRect(x + 6, base + 1.5, size.width, 1);
    }
    p.tex = p.tex || gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, p.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, pad);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }
  // The art loads by itself; a swap (redesign.js) or a credit that arrives later makes a new picture.
  function read() {
    for (const r of rows) if (r.on) for (const p of r.posters) {
      const src = p.img.src;
      p.mark = p.box.querySelector(".art-mark");
      if (p.src !== src) {
        p.src = src;
        const art = new Image();
        art.src = src;
        art.decode().then(() => { if (p.src === src) { p.art = art; p.look = ""; } }, () => {});
      }
    }
  }
  const look = (p) => `${p.src}|${p.mark ? p.mark.textContent + p.mark.className : ""}|${p === hover?.p}`;

  // ---- The lean toward the pointer: --px and --py of the CSS version, with their 0.8 s glide ----
  const lean = { from: [0, 0], to: [0, 0], at: -1e9 };
  let clock = 0, now = 0;
  const leaning = () => { const k = ease((now - lean.at) / 800); return [0, 1].map((i) => lean.from[i] + (lean.to[i] - lean.from[i]) * k); };
  const leanTo = (x, y) => { now = performance.now(); lean.from = leaning(); lean.to = [x, y]; lean.at = now; };

  // Where poster j of a lane stands now: its top left corner.
  const spot = (r, j, px) => {
    const along = (j - (3 * r.posters.length) / 2) * r.step + r.w / 2 + (r.run / r.dur - 0.5) * r.turn - 0.18 * r.B * (1 - r.in);
    return [r.x + px[0] * r.depth + along * COS - r.w / 2, r.y + px[1] * r.depth - along * SIN - r.h / 2];
  };

  function draw(t, dt) {
    now = t;
    clock += dt;
    const px = leaning();
    let baked = 0;
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(beam.p);
    for (const r of rows) {
      if (!r.on) continue;
      r.in = ease((clock - 150 - r.i * 120) / 1400);
      if (!r.held) r.run = (r.run + dt) % r.dur;
      // The part of the beam that can cross the canvas, around the point of it nearest the middle
      const x = r.x + px[0] * r.depth - 0.18 * r.B * (1 - r.in) * COS, y = r.y + px[1] * r.depth + 0.18 * r.B * (1 - r.in) * SIN;
      const near = clamp((X0 + (W - X0) / 2 - x) * COS - (CH / 2 - y) * SIN, -r.B / 2, r.B / 2);
      const g = clock - 1600 - r.i * 700, sweep = g < 0 ? 9 : (g % (5000 + r.i * 1300)) / (5000 + r.i * 1300) / 0.45;
      gl.uniform4f(beam.u.mid, x - X0 + near * COS, y - near * SIN, near, r.B);
      gl.uniform2f(beam.u.size, Math.min(r.B / 2, Math.hypot(W - X0, CH) / 2 + 40), Math.max(r.s * 0.52, 32));
      gl.uniform1f(beam.u.op, r.op * r.in);
      gl.uniform1f(beam.u.s, r.s);
      gl.uniform1f(beam.u.h, 1 + r.depth * 1.5);
      gl.uniform1f(beam.u.glint, sweep > 1 ? 9 : 2.8 * sweep - 0.9);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    gl.useProgram(cards.p);
    for (const r of order) {
      if (!r.on) continue;
      gl.uniform1f(cards.u.op, r.op * r.in);
      for (let j = 0; j < r.all.length; j++) {
        const [x, y] = spot(r, j, px), p = r.posters[j % r.posters.length];
        if (x + r.w + SIDE < X0 || x - SIDE > W || y + r.h + FOOT < 0 || y - TOP > CH || !p.art) continue;
        if ((x + r.w + SIDE) * fade[0] + (y + r.h + FOOT) * fade[1] + fade[2] < stops[0][0] && !stops[1][0]) continue;
        // Two new pictures a frame at most, so making them never holds one up
        const want = look(p);
        if (p.look !== want && baked < 2) { bake(r, p, p === hover?.p); p.look = want; baked++; }
        if (!p.tex) continue;
        gl.bindTexture(gl.TEXTURE_2D, p.tex);
        gl.uniform4f(cards.u.box, x - SIDE - X0, y - TOP, p.W, p.H);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      }
    }
    if (mouse) point(px);
  }

  // ---- The credits: the one under the pointer is a real link, laid unseen over its picture ----
  let mouse = null, hover = null, armed = null, timer = 0;
  const hovers = matchMedia("(hover: hover)").matches;
  function hit(x, y, px) {
    for (let i = order.length; i--;) {
      const r = order[i];
      if (!r.on) continue;
      for (let j = r.all.length; j--;) {
        const [a, b] = spot(r, j, px), dx = x - a, dy = y - b;
        if (dx < 0 || dy < 0 || dx > r.w || dy > r.h) continue;
        const p = r.posters[j % r.posters.length], [tx, ty, tw, th] = p.tag || [0, 0, 0, 0];
        return dx >= tx && dx <= tx + tw && dy >= ty && dy <= ty + th && p.mark?.href ? { r, j, p } : null;
      }
    }
    return null;
  }
  const local = (e) => { const b = lanes.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
  // Stopping the pointer on a credit stops that lane and the lean, so the name can be read and
  // followed; a pointer that only passes over a credit changes nothing.
  const disarm = () => { clearTimeout(timer); armed = null; };
  const arm = () => {
    clearTimeout(timer);
    armed = mouse;
    timer = setTimeout(() => { armed = null; if (hover) hover.r.held = true; }, 180);
  };
  const held = () => rows.some((r) => r.held);
  function point(px) {
    const at = mouse && hit(...mouse, px);
    if (at?.p !== hover?.p || at?.j !== hover?.j) {
      hover?.link.remove();
      rows.forEach((r) => (r.held = false));
      hover = null;
      if (at) {
        const link = at.p.mark.cloneNode(true);
        link.classList.add("hot");
        link.dataset.js = "";
        link.style.width = `${at.p.tag[2]}px`;
        link.style.height = `${at.p.tag[3]}px`;
        lanes.append(link);
        hover = { ...at, link };
        if (hovers && !armed) arm();
      }
    }
    if (!hover) return;
    const [x, y] = spot(hover.r, hover.j, px);
    hover.link.style.translate = `${(x + hover.p.tag[0]).toFixed(1)}px ${(y + hover.p.tag[1]).toFixed(1)}px`;
  }
  const fine = matchMedia("(pointer: fine)").matches;
  let asked = 0;
  hero.addEventListener("pointermove", (e) => {
    if (dead || e.pointerType === "touch") return;
    // Over the heading's buttons and the note the lanes are covered
    const b = lanes.getBoundingClientRect(), free = lanes.contains(e.target) || e.target === hero;
    if (fine && !held() && !asked) asked = requestAnimationFrame(() => {
      asked = 0;
      if (!held()) leanTo(((e.clientX - b.left) / b.width - 0.5) * 60, ((e.clientY - b.top) / b.height - 0.5) * 44);
    });
    mouse = free ? local(e) : null;
    if (armed && (!mouse || Math.hypot(mouse[0] - armed[0], mouse[1] - armed[1]) >= 4)) {
      const on = mouse && hit(...mouse, leaning());
      if (on) arm(); else disarm();
    }
    point(leaning());
  });
  hero.addEventListener("pointerleave", () => {
    if (dead) return;
    mouse = null;
    disarm();
    point(leaning());
    if (fine) leanTo(0, 0);
  });
  // A finger has no hover: a tap on a credit follows it.
  lanes.addEventListener("click", (e) => {
    if (dead || e.target.closest("a")) return;
    const on = hit(...local(e), leaning());
    if (on) window.open(on.p.mark.href, "_blank", "noopener");
  });

  let dead = false;
  measure();
  read();
  const sized = new ResizeObserver(() => { measure(); read(); st.wake(); });
  sized.observe(lanes);
  document.addEventListener("artchange", read);
  document.fonts?.ready.then(() => rows.forEach((r) => r.posters.forEach((p) => (p.look = ""))));
  st.lost(() => {
    dead = true;
    sized.disconnect();
    hover?.link.remove();
    lanes.classList.remove("drawn");
    onLost();
  });
  return true;
};
