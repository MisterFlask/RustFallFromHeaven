// The title screen's backdrop falling to Hell (the owner's request, 2026-12-07): while the title
// screen is up, a corruption spreads over the HD-2D picture as a slow time-lapse, from the
// south-east and later from the north-west, and then holds. Behind its burning front the sea and
// the rivers turn to blood, the land to umber and ash with glowing cracks, smoke drifts and sparks
// rise; ahead of it the light turns to dusk and the sky reddens. A WebGL pass over the picture
// (`title/hd2d.webp`): no game, no map renderer. Not under prefers-reduced-motion or a software
// WebGL (the picture stays as it is, title.js), and it starts over each time the screen shows,
// already under way (the owner's request, 2026-12-08). Basium stands on a meadow of the picture
// and keeps his colours in Hell (his sprite is the mask).

/** Seconds of the time-lapse to spread to the whole picture, and how far it has spread (0..1)
 *  when the screen opens. */
const SPREAD = 90;
const OPEN_AT = 0.38;
/** Where Basium stands in the picture (title/hd2d.webp, 2400x1350 px): his sprite's box, px. */
const BASIUM = [1100, 911, 100, 104];
const BASIUM_SPRITE = new URL("./iso/unit_basium.png", import.meta.url).href;
/** Frames drawn at most this often (ms): a backdrop, not a game. */
const FRAME_MS = 33;

const VS = `attribute vec2 p; varying vec2 v; void main(){ v = p*0.5+0.5; gl_Position = vec4(p,0.,1.); }`;
const FS = `
precision highp float;
varying vec2 v;
uniform sampler2D uTex;
uniform vec2 uRes;      // canvas px
uniform vec2 uImg;      // image px
uniform float uT;       // spread 0..1
uniform float uTime;    // seconds
uniform sampler2D uSprite; // Basium's sprite: where he stands, kept out of Hell's colours
uniform vec4 uSpriteBox;   // his box in picture uv: x, y, w, h

float h12(vec2 p){ p = mod(p, 512.); vec3 p3 = fract(vec3(p.xyx)*.1031); p3 += dot(p3, p3.yzx+33.33); return fract((p3.x+p3.y)*p3.z); }
vec2 h22(vec2 p){ float n = h12(p); return vec2(n, h12(p+n*17.1)); }
float vn(vec2 p){ vec2 i=floor(p), f=fract(p); f=f*f*(3.-2.*f);
  return mix(mix(h12(i),h12(i+vec2(1,0)),f.x), mix(h12(i+vec2(0,1)),h12(i+vec2(1,1)),f.x), f.y); }
float fbm(vec2 p){ float s=0., a=.5; for(int i=0;i<5;i++){ s+=a*vn(p); p=p*2.03+vec2(1.7,9.2); a*=.5; } return s; }
// distance to the nearest edge between cells (the cracks)
float cracks(vec2 p){
  vec2 i=floor(p), f=fract(p); float d1=8., d2=8.;
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
    vec2 g=vec2(x,y); vec2 o=h22(i+g); vec2 r=g+o-f; float d=dot(r,r);
    if(d<d1){ d2=d1; d1=d; } else if(d<d2){ d2=d; }
  }
  return sqrt(d2)-sqrt(d1);
}
float lumOf(vec3 c){ return dot(c, vec3(.299,.587,.114)); }

void main(){
  // cover-fit the picture (style.css .title-picture), with a slow drift
  float ar = uRes.x/uRes.y, ia = uImg.x/uImg.y;
  vec2 s = ar > ia ? vec2(1., ia/ar) : vec2(ar/ia, 1.);
  vec2 sp = vec2(v.x, 1.-v.y);                       // screen, y down
  float dr = sin(uTime*0.05);
  vec2 uv = (sp-.5)*s*0.97 + .5 + vec2(0.012*dr, 0.007*dr);
  uv.x += 0.12*(1.-s.x);                             // object-position 62%
  vec3 c = texture2D(uTex, uv).rgb;
  float L = lumOf(c);

  // --- the spread: a front from the south-east, a second rift from the north-west later
  vec2 q = vec2(sp.x*ar, sp.y);
  float warp = fbm(q*2.2 + vec2(0., uTime*0.015))*0.55 + fbm(q*7.)*0.08;
  float d1 = length(q - vec2(0.92*ar, 1.05)) + warp;
  float d2 = length(q - vec2(0.12*ar, -0.05)) + warp*1.1;
  float R1 = uT*2.35, R2 = max(uT-0.35, 0.)*1.6;
  float e1 = d1-R1, e2 = d2-R2;
  float e = min(e1, e2 + (uT < 0.35 ? 9. : 0.));
  float m = (1.-smoothstep(-0.09, 0.03, e));               // 1 inside Hell
  float rim = exp(-abs(e+0.01)*28.) * step(0.001, uT);
  float scorch = (1.-smoothstep(0.0, 0.22, e)) * (1.-m);  // charred band just ahead

  // --- what is what in the picture
  float water = smoothstep(0.015, 0.09, c.b - c.r) * smoothstep(0.0, 0.05, c.b - c.g + 0.06);
  float banner = smoothstep(0.18, 0.35, c.r - max(c.g, c.b));   // red banners and roofs keep their colour

  // --- Hell's colours
  vec3 sea = mix(vec3(0.06,0.005,0.008), vec3(0.62,0.07,0.03), pow(L, 1.4));
  sea += vec3(1.0,0.45,0.12) * smoothstep(0.78, 0.98, L) * 0.8;      // highlights go to fire
  vec3 ramp = L < 0.45 ? mix(vec3(0.05,0.015,0.015), vec3(0.34,0.13,0.07), L/0.45)
                        : mix(vec3(0.34,0.13,0.07), vec3(0.86,0.52,0.30), (L-0.45)/0.55);
  vec3 land = mix(ramp, c*vec3(0.9,0.55,0.4), 0.18);
  land = mix(land, c*1.05, banner*0.85);
  // glowing cracks on the land, deeper inside
  float deep = (1.-smoothstep(-0.35, 0.0, e));
  float cr = cracks(q*13.0 + fbm(q*3.)*1.8);
  float patch = smoothstep(0.42, 0.62, fbm(q*2.6 + 4.1));
  float glow = (1.-smoothstep(0.0, 0.035, cr)) * patch * deep * (1.-water) * (1.-banner);
  glow *= 0.65 + 0.35*sin(uTime*1.7 + fbm(q*4.)*12.);
  vec3 hell = mix(land, sea, water);
  // smoke drifting over it, rising
  float smoke = fbm(q*3.0 + vec2(uTime*0.02, uTime*0.06));
  hell *= mix(1.0, 0.55, smoothstep(0.45, 0.8, smoke));
  hell += vec3(1.0, 0.38, 0.08) * glow * 1.6;

  // --- the light: the untouched world turns to dusk as the front nears
  vec3 dusk = c * mix(vec3(1.0), vec3(1.08, 0.86, 0.66), uT*0.8) * (1.0 - uT*0.18);
  vec3 col = mix(dusk, hell, m);
  col *= 1.0 - scorch*0.55;
  col = mix(col, col*vec3(0.55,0.35,0.3), scorch*0.6);
  col += vec3(1.0, 0.42, 0.1) * rim * (0.9 + 0.6*vn(q*30. + uTime*2.));

  // --- sparks rising from Hell
  for (int k = 0; k < 2; k++) {
    float sc = k == 0 ? 26. : 48.;
    vec2 g = q*sc + vec2(0., uTime*(k == 0 ? 2.2 : 3.4));
    vec2 id = floor(g), f = fract(g);
    vec2 o = h22(id + float(k)*31.);
    float on = step(0.72, h12(id + 7.7));
    vec2 sp2 = vec2(o.x + 0.15*sin(uTime + o.y*20.), o.y);
    float sd = length(f - sp2);
    float spark = on * (1.-smoothstep(0.0, 0.07, sd)) * (0.6 + 0.4*sin(uTime*6. + o.x*40.));
    col += vec3(1.0, 0.55, 0.18) * spark * (1.-smoothstep(-0.2, 0.1, e)) * (k == 0 ? 1.0 : 0.6);
  }

  // --- the sky: a red-black haze from the top, and the corners close in
  float top = (1.-smoothstep(0.0, 0.55, sp.y));
  col = mix(col, vec3(0.28, 0.04, 0.03), top * uT * 0.55);
  float vig = length((sp-.5)*vec2(1.0, 1.25));
  col *= 1.0 - smoothstep(0.35, 0.85, vig) * (0.15 + 0.5*uT);

  // --- Basium (in the picture): lit by the fire, not turned to ash
  vec2 su = (uv - uSpriteBox.xy) / uSpriteBox.zw;
  if (su.x > 0. && su.x < 1. && su.y > 0. && su.y < 1.) {
    float a = texture2D(uSprite, su).a;
    vec3 lit = c * mix(vec3(1.0), vec3(1.12, 0.84, 0.68), m) * (1.0 - smoothstep(0.35, 0.85, vig)*0.3);
    col = mix(col, lit, a);
  }
  gl_FragColor = vec4(col, 1.0);
}`;

/** Whether the WebGL renders in software (as r3d/map3d.js `rendererInfo`). */
function software(gl) {
  let name = "";
  try {
    const dbg = gl.getExtension("WEBGL_debug_renderer_info");
    name = String((dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER)) || "");
  } catch {
    name = "";
  }
  return /swiftshader|llvmpipe|software|basic render|microsoft basic/i.test(name);
}

/** The time-lapse over `backdrop` (the `.title-backdrop` element) drawn from `img` (its picture),
 *  or null where it does not run. `start()` plays it from the beginning, `stop()` pauses drawing. */
export function titleDoom(backdrop, img) {
  if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return null;
  const canvas = document.createElement("canvas");
  canvas.className = "title-doom";
  const gl = canvas.getContext("webgl", { antialias: false, alpha: false, powerPreference: "low-power" });
  if (!gl || software(gl)) return null;
  const compile = (type, text) => {
    const s = gl.createShader(type);
    gl.shaderSource(s, text);
    gl.compileShader(s);
    return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null;
  };
  const vs = compile(gl.VERTEX_SHADER, VS);
  const fs = compile(gl.FRAGMENT_SHADER, FS);
  if (!vs || !fs) return null;
  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(prog, "p");
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const u = { res: gl.getUniformLocation(prog, "uRes"), img: gl.getUniformLocation(prog, "uImg"), t: gl.getUniformLocation(prog, "uT"), time: gl.getUniformLocation(prog, "uTime"), sprite: gl.getUniformLocation(prog, "uSprite"), box: gl.getUniformLocation(prog, "uSpriteBox") };
  backdrop.append(canvas);

  // Basium's sprite on texture unit 1: transparent until it has loaded.
  gl.activeTexture(gl.TEXTURE1);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
  const sprite = new Image();
  sprite.onload = () => {
    gl.activeTexture(gl.TEXTURE1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, sprite);
    gl.activeTexture(gl.TEXTURE0);
  };
  sprite.src = BASIUM_SPRITE;
  for (const p of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, p, gl.LINEAR);
  for (const p of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, p, gl.CLAMP_TO_EDGE);
  gl.uniform1i(u.sprite, 1);
  gl.activeTexture(gl.TEXTURE0);

  let texture = false;
  const upload = () => {
    if (texture || !img.complete || !img.naturalWidth) return texture;
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, img);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    texture = true;
    return true;
  };

  let raf = 0;
  let began = 0;
  let last = 0;
  const frame = (now) => {
    raf = requestAnimationFrame(frame);
    if (now - last < FRAME_MS || !upload()) return;
    last = now;
    if (!began) began = now;
    const secs = (now - began) / 1000;
    const w = Math.max(1, Math.round(canvas.clientWidth * Math.min(window.devicePixelRatio || 1, 1)));
    const h = Math.max(1, Math.round(canvas.clientHeight * Math.min(window.devicePixelRatio || 1, 1)));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    gl.viewport(0, 0, w, h);
    gl.uniform2f(u.res, w, h);
    gl.uniform2f(u.img, img.naturalWidth, img.naturalHeight);
    const [bx, by, bw, bh] = BASIUM;
    gl.uniform4f(u.box, bx / 2400, by / 1350, bw / 2400, bh / 1350);
    gl.uniform1f(u.t, Math.min(1, OPEN_AT + secs / SPREAD));
    gl.uniform1f(u.time, secs);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    canvas.classList.add("shown");
  };
  return {
    start() {
      if (raf) return;
      began = 0;
      last = 0;
      canvas.classList.remove("shown");
      raf = requestAnimationFrame(frame);
    },
    stop() {
      cancelAnimationFrame(raf);
      raf = 0;
    },
  };
}
