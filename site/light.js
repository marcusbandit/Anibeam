// The page's moving light, drawn on the GPU: what the hero's lanes (lanes.js) and the scroll scenes
// (scenes.js) share. A browser that animates a long strip, a blur or an SVG redraws it on every
// frame, and that alone kept laptops' fans running (#2116). Here each picture is made once and a
// frame only places it.
AB.light = (() => {
  // Every frame shown costs the browser the same, however little is in it, so the drawing below is
  // not what counts: the number of frames is. Slow motion gets 30 a second and what answers the
  // visitor gets 60. With nobody there (no pointer, key, touch or scroll for a while, or another
  // window in front) the motion glides to a stop, and the first sign of a visitor sets it going.
  const SLOW = 33, ALONE = 30000, AWAY = 4000;
  const stages = new Set();
  let seenAt = performance.now(), alarm = 0, resting = false;
  const check = () => {
    clearTimeout(alarm);
    const left = seenAt + (document.hasFocus() ? ALONE : AWAY) - performance.now();
    if (left > 0) alarm = setTimeout(check, left + 20); else resting = true;
  };
  const here = () => {
    seenAt = performance.now();
    if (!resting) return;
    resting = false;
    check();
    stages.forEach((wake) => wake());
  };
  for (const type of ["pointermove", "pointerdown", "keydown", "scroll", "wheel", "touchstart", "focus"]) addEventListener(type, here, { passive: true, capture: true });
  addEventListener("blur", () => { seenAt = performance.now(); check(); });
  check();

  // A canvas over `box` that draws only while it is on screen or within half a window of it, so no
  // scroll catches it standing still. `draw(now, dt, flow)` gets how long
  // the last frame lasted and how much of that its slow motion moves, which falls to nothing with
  // nobody there. It answers whether something quick is going on, and gets every frame if so.
  function stage(canvas, box, draw) {
    const gl = canvas.getContext("webgl", { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, powerPreference: "low-power" });
    if (!gl) return null;
    let on = false, frame = 0, timer = 0, last = 0, live = true, pace = 1;
    const next = () => { if (!frame) frame = requestAnimationFrame(tick); };
    const tick = (now) => {
      frame = 0;
      clearTimeout(timer);
      if (!on || !live) return;
      // Screens above 100 Hz get every second or third frame: 60 to 82 a second
      if (now - last < 9) { next(); return; }
      const dt = Math.min(100, now - last);
      last = now;
      // Two seconds to glide to a stop, under one to set off again
      pace = Math.min(1, Math.max(0, pace + (resting ? -dt / 2000 : dt / 800)));
      if (draw(now, dt, dt * pace * pace * (3 - 2 * pace))) next();
      // The timer ends a little early, and the frame then falls on the screen's own beat
      else if (pace) timer = setTimeout(next, SLOW - 7);
    };
    const wake = () => { if (on && live) next(); };
    const seen = new IntersectionObserver((es) => { on = es[es.length - 1].isIntersecting; wake(); }, { rootMargin: "50% 0px" });
    seen.observe(box);
    stages.add(wake);
    const stop = () => { live = false; stages.delete(wake); seen.disconnect(); clearTimeout(timer); cancelAnimationFrame(frame); canvas.remove(); };
    return { gl, wake, stop, lost: (f) => canvas.addEventListener("webglcontextlost", () => { stop(); f(); }, { once: true }) };
  }

  // A program with its uniforms by name, or null when the GPU will not take it.
  function program(gl, vs, fs, attribute = "a") {
    const p = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const s = gl.createShader(type);
      gl.shaderSource(s, "precision highp float;\n" + src);
      gl.compileShader(s);
      gl.attachShader(p, s);
    }
    gl.bindAttribLocation(p, 0, attribute);
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) return null;
    const u = {};
    for (let i = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i--;) {
      const { name } = gl.getActiveUniform(p, i);
      u[name] = gl.getUniformLocation(p, name);
    }
    return { p, u };
  }

  // The unit square every quad is stretched from.
  function square(gl) {
    const b = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, b);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    return b;
  }

  return { stage, program, square };
})();
