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
    `uniform sampler2D art; uniform sampler2D note; uniform vec4 at_; uniform float show; uniform float op; varying vec2 uv; ${KEEP}
void main() {
  vec4 c = texture2D(art, uv);
  vec2 q = (uv - at_.xy) / at_.zw;
  if (show > 0.0 && q.x > 0.0 && q.y > 0.0 && q.x < 1.0 && q.y < 1.0) c = mix(c, texture2D(note, q), show);
  gl_FragColor = c * (op * mask());
}`);
  // One beam: its line, the wide soft light over it, and the glint running up it now and then.
  // Colours and stops are those of .lane::before, .lane-beam and .lane::after.
  const beam = AB.light.program(gl,
    `attribute vec2 a; uniform vec4 mid; uniform vec2 size; varying vec2 v; ${MASK}
void main() {
  vec2 d = (a * 2.0 - 1.0) * size;
  v = vec2(d.x + mid.z + mid.w * 0.5, d.y);
  place(mid.xy + vec2(d.x * ${COS} + d.y * ${SIN}, d.y * ${COS} - d.x * ${SIN}));
}`,
    `uniform float op; uniform float s; uniform float h; uniform float wide; uniform float dpr; uniform float glint; uniform float bright; varying vec2 v; ${KEEP}
vec4 tint(float r, float g, float b, float a) { return vec4(r / 255.0, g / 255.0, b / 255.0, 1.0) * a; }
vec4 over(vec4 top, vec4 under) { return top + under * (1.0 - top.a); }
void main() {
  float x = (v.x / wide - 0.04) / 0.92, y = abs(v.y);
  vec4 gold = tint(253.0, 201.0, 1.0, 0.75), pale = tint(255.0, 238.0, 170.0, 0.95);
  vec4 c = x < 0.35 ? gold * clamp(x / 0.35, 0.0, 1.0) : x < 0.7 ? mix(gold, pale, (x - 0.35) / 0.35) : pale * clamp((1.0 - x) / 0.3, 0.0, 1.0);
  c *= clamp((h * 0.5 - y) * dpr + 0.5, 0.0, 1.0);
  float r = length(vec2(v.x / wide * 2.0 - 1.0, y / (s * 0.3)));
  vec4 soft = r < 0.45 ? mix(tint(255.0, 220.0, 90.0, 0.2), tint(253.0, 201.0, 1.0, 0.09), r / 0.45) : tint(253.0, 201.0, 1.0, 0.09) * clamp((1.0 - r) / 0.55, 0.0, 1.0);
  soft.rgb = min(soft.rgb * bright, vec3(soft.a));
  c = over(soft, c);
  float d = length(vec2((v.x - glint) / 210.0, y / 6.5));
  if (d < 1.0) {
    vec4 a = tint(255.0, 246.0, 210.0, 1.0), b = tint(255.0, 214.0, 110.0, 0.4), e = tint(253.0, 201.0, 1.0, 0.12);
    c = over(d < 0.18 ? mix(a, b, d / 0.18) : d < 0.5 ? mix(b, e, (d - 0.18) / 0.32) : e * ((1.0 - d) / 0.5), c);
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
      run: 0, held: false, rate: 1, bright: 1, show: all.map(() => 0),
      posters: all.slice(0, all.length / 3).map((box) => ({ box, img: box.querySelector("img"), src: "", art: null, asked: false, tex: null, note: null, look: "", mark: null })),
    };
  });
  const order = [...rows].sort((a, b) => Math.round(a.depth * 10) - Math.round(b.depth * 10) || a.i - b.i);

  // ---- Sizes, read from the page's own layout ----
  let W = 0, H = 0, X0 = 0, CH = 0, dpr = 1, zoom = 1, refit = null, fade = null, stops = null;
  function measure() {
    W = lanes.clientWidth; H = lanes.clientHeight;
    if (!W || !H) return;
    // Big windows zoom the whole hero (--dz): sizes here are its own px, the pointer's are the page's.
    zoom = lanes.getBoundingClientRect().width / W || 1;
    const ratio = Math.min((devicePixelRatio || 1) * zoom, 3);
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
    // On whole screen pixels, or the browser would soften the picture
    X0 = Math.floor(X0 * dpr) / dpr;
    const w = Math.ceil((W - X0) * dpr), h = Math.ceil(CH * dpr);
    // A new size empties the canvas, so it waits for the frame that fills it again (draw)
    refit = () => {
      canvas.style.left = `${X0}px`;
      canvas.style.width = `${w / dpr}px`;
      canvas.style.height = `${h / dpr}px`;
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h);
    };
    for (const { p, u } of [cards, beam]) {
      gl.useProgram(p);
      gl.uniform2f(u.view, w / dpr, h / dpr);
      gl.uniform3f(u.fade, fade[0], fade[1], fade[2] + X0 * fade[0]);
      gl.uniform3fv(u.at, stops[0]);
      gl.uniform3fv(u.keep, stops[1]);
    }
    gl.useProgram(beam.p);
    gl.uniform1f(beam.u.dpr, dpr);
    gl.useProgram(cards.p);
    gl.uniform1i(cards.u.note, 1);
  }

  // ---- A poster's picture: its art, frame, shadow, light and credit, made once ----
  const SIDE = 34, TOP = 34, FOOT = 58, NEAR = 500;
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
    const film = p.mark?.classList.contains("film");
    if (film) p.tex = keep(p.tex, pad);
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
    if (!film) { p.tex = keep(p.tex, pad); return; }
    // A credit that waits for the pointer is a second picture, faded in over its place in the first
    const kx = pad.width / p.W, ky = pad.height / p.H, [tx, ty, tw, th] = p.tag;
    const x0 = Math.floor((tx + SIDE) * kx) - 1, y0 = Math.floor((ty + TOP) * ky) - 1;
    small.width = Math.ceil(tw * kx) + 3; small.height = Math.ceil(th * ky) + 3;
    tiny.drawImage(pad, -x0, -y0);
    p.note = keep(p.note, small);
    p.noteAt = [x0 / pad.width, y0 / pad.height, small.width / pad.width, small.height / pad.height];
  }
  function keep(tex, picture) {
    tex = tex || gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    return tex;
  }
  // A swap or a credit that arrives later (redesign.js) makes a new picture.
  function read() {
    for (const r of rows) if (r.on) for (const p of r.posters) {
      p.mark = p.box.querySelector(".art-mark");
      if (p.src !== p.img.src) { p.src = p.img.src; p.asked = false; }
    }
  }
  // The art is fetched as its poster comes near, like any lazy picture.
  function fetchArt(p) {
    const art = new Image(), { src } = p;
    p.asked = true;
    art.src = src;
    art.decode().then(() => { if (p.src === src) { p.art = art; p.look = ""; st.wake(); } }, () => {});
  }
  const look = (p) => `${p.art.src}|${p.mark ? p.mark.textContent + p.mark.className : ""}|${p === hover?.p}`;

  // ---- The lean toward the pointer: --px and --py of the CSS version, with their 0.8 s glide ----
  const lean = { from: [0, 0], to: [0, 0], at: -1e9 };
  let clock = 0, now = 0;
  const leaning = () => { const k = ease((now - lean.at) / 800); return [0, 1].map((i) => lean.from[i] + (lean.to[i] - lean.from[i]) * k); };
  const leanTo = (x, y) => { now = performance.now(); lean.from = leaning(); lean.to = [x, y]; lean.at = now; st.wake(); };

  const turned = (v, round) => ((v % round) + round) % round;
  // Where poster j of a lane stands now: its top left corner.
  const spot = (r, j, px) => {
    const along = (j - (3 * r.posters.length) / 2) * r.step + r.w / 2 + (r.run / r.dur - 0.5) * r.turn - 0.18 * r.B * (1 - r.in);
    return [r.x + px[0] * r.depth + along * COS - r.w / 2, r.y + px[1] * r.depth - along * SIN - r.h / 2];
  };

  function draw(t, dt, flow) {
    now = t;
    if (refit) { refit(); refit = null; }
    // The entrance always plays to its end, also with nobody there
    if (clock < 2300) flow = dt;
    clock += flow;
    const px = leaning();
    let baked = 0, busy = clock < 2300 || now - lean.at < 800;
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(beam.p);
    for (const r of rows) {
      if (!r.on) continue;
      r.in = ease((clock - 150 - r.i * 120) / 1400);
      // A thrown lane eases back to its own speed
      if (r.rate !== 1 && drag?.r !== r) { r.rate = 1 + (r.rate - 1) * Math.exp(-dt / 650); if (Math.abs(r.rate - 1) < 0.05) r.rate = 1; }
      if (!r.held && drag?.r !== r) r.run = turned(r.run + flow * r.rate, r.dur);
      const bright = drag?.r === r ? 2.2 : 1;
      r.bright = clamp(r.bright + Math.sign(bright - r.bright) * dt * 0.0024, Math.min(1, bright), 2.2);
      if (r.rate !== 1 || r.bright !== bright) busy = true;
      // The part of the beam that can cross the canvas, around the point of it nearest the middle
      const x = r.x + px[0] * r.depth - 0.18 * r.B * (1 - r.in) * COS, y = r.y + px[1] * r.depth + 0.18 * r.B * (1 - r.in) * SIN;
      const near = clamp((X0 + (W - X0) / 2 - x) * COS - (CH / 2 - y) * SIN, -r.B / 2, r.B / 2);
      const g = clock - 1600 - r.i * 700, sweep = g < 0 ? 9 : (g % (5000 + r.i * 1300)) / (5000 + r.i * 1300) / 0.45;
      gl.uniform4f(beam.u.mid, x - X0 + near * COS, y - near * SIN, near, r.B);
      gl.uniform2f(beam.u.size, Math.min(r.B / 2, Math.hypot(W - X0, CH) / 2 + 40), Math.max(r.s * 0.3, 8));
      gl.uniform1f(beam.u.op, r.op * r.in);
      gl.uniform1f(beam.u.s, r.s);
      gl.uniform1f(beam.u.h, 1 + r.depth * 1.5);
      gl.uniform1f(beam.u.wide, r.B);
      gl.uniform1f(beam.u.bright, r.bright);
      gl.uniform1f(beam.u.glint, sweep > 1 ? -9999 : (r.B + 420) * sweep - 210);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    gl.useProgram(cards.p);
    for (const r of order) {
      if (!r.on) continue;
      gl.uniform1f(cards.u.op, r.op * r.in);
      for (let j = 0; j < r.all.length; j++) {
        const [x, y] = spot(r, j, px), p = r.posters[j % r.posters.length];
        const show = over?.r === r && over.j === j ? 1 : 0;
        if (r.show[j] !== show) { r.show[j] = clamp(r.show[j] + (show ? dt : -dt) / 200); busy = true; }
        if (!p.asked && x + r.w > X0 - NEAR && x < W + NEAR && y + r.h > -NEAR && y < CH + NEAR) fetchArt(p);
        if (x + r.w + SIDE < X0 || x - SIDE > W || y + r.h + FOOT < 0 || y - TOP > CH || !p.art) continue;
        if ((x + r.w + SIDE) * fade[0] + (y + r.h + FOOT) * fade[1] + fade[2] < stops[0][0] && !stops[1][0]) continue;
        // Two new pictures a frame at most, so making them never holds one up
        const want = look(p);
        if (p.look !== want && baked < 2) { bake(r, p, p === hover?.p); p.look = want; baked++; }
        if (!p.tex) continue;
        gl.bindTexture(gl.TEXTURE_2D, p.tex);
        const seen = p.note && p.mark?.classList.contains("film") ? r.show[j] : 0;
        gl.uniform1f(cards.u.show, seen * seen * (3 - 2 * seen));
        if (seen) {
          gl.uniform4fv(cards.u.at_, p.noteAt);
          gl.activeTexture(gl.TEXTURE1);
          gl.bindTexture(gl.TEXTURE_2D, p.note);
          gl.activeTexture(gl.TEXTURE0);
        }
        gl.uniform4f(cards.u.box, x - SIDE - X0, y - TOP, p.W, p.H);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      }
    }
    if (mouse) point(px);
    return busy || baked > 0;
  }

  // ---- The pointer: the credit under it is a real link, laid unseen over its picture, and a
  // poster can be caught and thrown ----
  // `mouse` is in window px, so a scroll under a still pointer moves it over the lanes too
  let mouse = null, over = null, pinned = null, hover = null, armed = null, timer = 0, drag = null;
  const hovers = matchMedia("(hover: hover)").matches, narrow = matchMedia("(max-width: 760px)");
  // The nearest poster under a point, and whether the point is on its credit
  function hit(x, y, px) {
    for (let i = order.length; i--;) {
      const r = order[i];
      if (!r.on) continue;
      for (let j = r.all.length; j--;) {
        const [a, b] = spot(r, j, px), dx = x - a, dy = y - b;
        if (dx < 0 || dy < 0 || dx > r.w || dy > r.h) continue;
        const p = r.posters[j % r.posters.length], [tx, ty, tw, th] = p.tag || [0, 0, 0, 0];
        return { r, j, p, credit: !!p.mark?.href && dx >= tx && dx <= tx + tw && dy >= ty && dy <= ty + th };
      }
    }
    return null;
  }
  const same = (a, b) => a?.r === b?.r && a?.j === b?.j;
  const local = ({ clientX: x, clientY: y }) => { const b = lanes.getBoundingClientRect(); return [(x - b.left) / zoom, (y - b.top) / zoom]; };
  // Over the heading's buttons and the note the lanes are covered
  const free = (el) => lanes.contains(el) || el === hero;
  // Where the posters have faded out behind the headline there is nothing to catch.
  const within = ([x, y]) => (narrow.matches ? y / H < 0.68 : x / W > 0.36);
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
    const xy = mouse && local(mouse), at = xy && !drag?.moved ? hit(...xy, px) : null, was = over;
    over = at || (mouse ? null : pinned);
    if (!same(over, was)) st.wake();
    lanes.classList.toggle("reach", !!at && within(xy));
    const on = at?.credit ? at : null;
    if (!same(on, hover) || on?.p !== hover?.p) {
      hover?.link.remove();
      rows.forEach((r) => (r.held = false));
      hover = null;
      if (on) {
        const link = on.p.mark.cloneNode(true);
        link.classList.remove("film");
        link.classList.add("hot");
        link.dataset.js = "";
        link.style.width = `${on.p.tag[2]}px`;
        link.style.height = `${on.p.tag[3]}px`;
        lanes.append(link);
        hover = { ...on, link };
        if (hovers && !armed) arm();
      }
      st.wake();
    }
    if (!hover) return;
    const [x, y] = spot(hover.r, hover.j, px);
    hover.link.style.translate = `${(x + hover.p.tag[0]).toFixed(1)}px ${(y + hover.p.tag[1]).toFixed(1)}px`;
  }
  const fine = matchMedia("(pointer: fine)").matches;
  let asked = 0;
  hero.addEventListener("pointermove", (e) => {
    if (dead || e.pointerType === "touch" || drag?.moved) return;
    const b = hero.getBoundingClientRect();
    if (fine && !held() && !asked) asked = requestAnimationFrame(() => {
      asked = 0;
      if (!held() && !drag?.moved) leanTo(((e.clientX - b.left) / b.width - 0.5) * 60, ((e.clientY - b.top) / b.height - 0.5) * 44);
    });
    pinned = null;
    mouse = free(e.target) ? { clientX: e.clientX, clientY: e.clientY } : null;
    if (armed && (!mouse || Math.hypot(mouse.clientX - armed.clientX, mouse.clientY - armed.clientY) >= 4)) {
      if (mouse && hit(...local(mouse), leaning())?.credit) arm(); else disarm();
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
  addEventListener("scroll", () => {
    if (dead || !mouse) return;
    if (!free(document.elementFromPoint(mouse.clientX, mouse.clientY))) { mouse = null; disarm(); }
    point(leaning());
  }, { passive: true });
  // A finger has no hover: a tap on a poster shows its credit, and a tap on a credit follows it.
  lanes.addEventListener("click", (e) => {
    if (dead || mouse || e.target.closest("a")) return;
    const at = hit(...local(e), leaning());
    if (at?.credit && (same(at, pinned) || !at.p.mark.classList.contains("film"))) window.open(at.p.mark.href, "_blank", "noopener");
    pinned = at;
    point(leaning());
  });

  // The posters can be caught and thrown: a lane follows the pointer along its beam, and once let
  // go it keeps the speed of the throw and eases back to its own.
  lanes.addEventListener("pointerdown", (e) => {
    if (dead || e.button || drag) return;
    const xy = local(e), at = within(xy) && hit(...xy, leaning());
    if (!at) return;
    if (e.pointerType === "mouse") e.preventDefault(); // no selecting, no dragging the link out
    drag = { id: e.pointerId, r: null, lane: at.r, x: e.clientX, y: e.clientY, moved: false, trail: [] };
  });
  // How much of a lane's round a move is, along the beam, which runs up to the right at 30 degrees
  const along = (r, dx, dy) => ((dx * COS - dy * SIN) / zoom / r.turn) * r.dur;
  addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    if (!drag.moved) {
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return;
      drag.moved = true;
      drag.r = drag.lane;
      drag.r.rate = 0;
      lanes.setPointerCapture(e.pointerId);
      lanes.classList.add("dragging");
      mouse = null;
      disarm();
      point(leaning());
    }
    const d = along(drag.r, e.clientX - drag.x, e.clientY - drag.y);
    drag.x = e.clientX;
    drag.y = e.clientY;
    drag.r.run = turned(drag.r.run + d, drag.r.dur);
    drag.trail.push([e.timeStamp, d]);
    st.wake();
  });
  const drop = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const { r, moved, trail } = drag;
    drag = null;
    if (!moved) return;
    lanes.classList.remove("dragging");
    st.wake();
    // The browser took the touch over to scroll the page: that was no throw.
    if (e.type === "pointercancel") { r.rate = 1; return; }
    // The speed over the last tenth of a second, at most 60 times the lane's own
    r.rate = Math.max(-60, Math.min(60, trail.reduce((n, [t, d]) => (e.timeStamp - t < 100 ? n + d : n), 0) / 100));
    // The click that ends a throw doesn't open the credit it lands on.
    const eat = (c) => { c.preventDefault(); c.stopPropagation(); };
    addEventListener("click", eat, { capture: true, once: true });
    setTimeout(() => removeEventListener("click", eat, true), 0);
  };
  addEventListener("pointerup", drop);
  addEventListener("pointercancel", drop);
  lanes.addEventListener("dragstart", (e) => e.preventDefault());

  let dead = false;
  measure();
  read();
  const fit = () => { if (dead) return; measure(); read(); st.wake(); };
  const sized = new ResizeObserver(fit);
  sized.observe(lanes);
  addEventListener("resize", fit);
  document.addEventListener("artchange", () => { read(); st.wake(); });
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
