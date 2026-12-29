// The page's moving light, drawn on the GPU: what the hero's lanes (lanes.js) and the scroll scenes
// (scenes.js) share. A browser that animates a long strip, a blur or an SVG redraws it on every
// frame, and that alone kept laptops' fans running (#2116). Here each picture is made once and a
// frame only places it.
AB.light = (() => {
  // A canvas over `box` that draws only while it is on screen. `draw(now, dt)` returns false once
  // there is nothing left to move, and the canvas then sleeps until wake().
  function stage(canvas, box, draw) {
    const gl = canvas.getContext("webgl", { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, powerPreference: "low-power" });
    if (!gl) return null;
    let on = false, frame = 0, last = 0, live = true;
    const tick = (now) => {
      frame = 0;
      if (!on || !live) return;
      // Screens above 100 Hz get every second or third frame: 60 to 82 a second, and nothing here
      // moves as much as a pixel between two of them but the glints, which are wider than a poster.
      if (now - last < 9) { frame = requestAnimationFrame(tick); return; }
      const dt = Math.min(100, now - last);
      last = now;
      if (draw(now, dt) !== false) frame = requestAnimationFrame(tick);
    };
    const wake = () => { if (on && live && !frame) frame = requestAnimationFrame(tick); };
    const seen = new IntersectionObserver((es) => { on = es[es.length - 1].isIntersecting; wake(); });
    seen.observe(box);
    const stop = () => { live = false; seen.disconnect(); cancelAnimationFrame(frame); canvas.remove(); };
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

  // How much of a line `half` px to each side of its middle is left at `y` after a blur of `s`.
  const BLUR = `
float erf(float x) { return sign(x) * sqrt(1.0 - exp(-1.2732 * x * x)); }
float soft(float y, float half_, float s) { float k = 0.70711 / s; return 0.5 * (erf((y + half_) * k) - erf((y - half_) * k)); }
`;

  return { stage, program, square, BLUR };
})();
