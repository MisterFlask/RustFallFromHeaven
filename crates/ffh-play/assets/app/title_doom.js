// A burning front reveals a second painting from the south-east, then the north-west.
// Every burn ends in Inferno. Crossfade to a fresh landscape between burns. The image doubles
// as the static backdrop for reduced motion and systems without hardware WebGL.

/** Seconds of the time-lapse to spread to the whole picture, and how far it has spread (0..1)
 *  when the screen opens. */
const SPREAD = 90;
const HOLD = 5;
const FADE = 2;
const OPEN_AT = 0.38;
/** Frames drawn at most this often (ms): a backdrop, not a game. */
const FRAME_MS = 33;

const VS = `attribute vec2 p; varying vec2 v; void main(){ v = p*0.5+0.5; gl_Position = vec4(p,0.,1.); }`;
const FS = `
precision highp float;
varying vec2 v;
uniform sampler2D uTex, uInferno;
uniform vec2 uRes;      // canvas px
uniform float uFade;    // weight of Inferno during the reset
uniform float uT;       // spread 0..1
uniform float uTime;    // seconds
float h12(vec2 p){ p = mod(p, 512.); vec3 p3 = fract(vec3(p.xyx)*.1031); p3 += dot(p3, p3.yzx+33.33); return fract((p3.x+p3.y)*p3.z); }
vec2 h22(vec2 p){ float n = h12(p); return vec2(n, h12(p+n*17.1)); }
float vn(vec2 p){ vec2 i=floor(p), f=fract(p); f=f*f*(3.-2.*f);
  return mix(mix(h12(i),h12(i+vec2(1,0)),f.x), mix(h12(i+vec2(0,1)),h12(i+vec2(1,1)),f.x), f.y); }
float fbm(vec2 p){ float s=0., a=.5; for(int i=0;i<5;i++){ s+=a*vn(p); p=p*2.03+vec2(1.7,9.2); a*=.5; } return s; }
void main(){
  // The picture and this pass are cover-fitted and moved together in style.css.
  float ar = uRes.x/uRes.y;
  vec2 sp = vec2(v.x, 1.-v.y);
  vec3 c = texture2D(uTex, sp).rgb;
  vec3 inferno = texture2D(uInferno, sp).rgb;
  if (uT >= 1. || uFade >= 1.) { gl_FragColor = vec4(inferno, 1.); return; }
  if (uT <= 0.) {
    gl_FragColor = vec4(mix(c, inferno, smoothstep(0., 1., uFade)), 1.);
    return;
  }

  // --- the spread: a front from the south-east, a second rift from the north-west later
  vec2 q = vec2(sp.x*ar, sp.y);
  float warp = fbm(q*2.2 + vec2(0., uTime*0.015))*0.55 + fbm(q*7.)*0.08;
  float d1 = length(q - vec2(0.92*ar, 1.05)) + warp;
  float d2 = length(q - vec2(0.12*ar, -0.05)) + warp*1.1;
  float R1 = uT*2.35, R2 = max(uT-0.35, 0.)*1.6;
  float e1 = d1-R1, e2 = d2-R2;
  float e = min(e1, e2 + (uT < 0.35 ? 9. : 0.));
  // Finish even the last irregular pockets before the textures trade places.
  float finish = smoothstep(0.95, 1., uT);
  float fire = (1.-finish)*smoothstep(0., 0.05, uT);
  float m = mix(1.-smoothstep(-0.09, 0.03, e), 1., finish);
  float rim = exp(-abs(e+0.01)*28.) * fire;
  float scorch = (1.-smoothstep(0.0, 0.22, e)) * (1.-m) * fire;
  vec3 col = mix(c, inferno, m);
  col *= 1.0 - scorch*0.55;
  col = mix(col, col*vec3(0.55,0.35,0.3), scorch*0.6);
  col += vec3(1.0, 0.42, 0.1) * rim * (0.9 + 0.6*vn(q*30. + uTime*2.));

  // --- rising sparks
  for (int k = 0; k < 2; k++) {
    float sc = k == 0 ? 26. : 48.;
    vec2 g = q*sc + vec2(0., uTime*(k == 0 ? 2.2 : 3.4));
    vec2 id = floor(g), f = fract(g);
    vec2 o = h22(id + float(k)*31.);
    float on = step(0.72, h12(id + 7.7));
    vec2 sp2 = vec2(o.x + 0.15*sin(uTime + o.y*20.), o.y);
    float sd = length(f - sp2);
    float spark = on * (1.-smoothstep(0.0, 0.07, sd)) * (0.6 + 0.4*sin(uTime*6. + o.x*40.));
    col += vec3(1.0, 0.55, 0.18) * spark * fire * (1.-smoothstep(-0.2, 0.1, e)) * (k == 0 ? 1.0 : 0.6);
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

/** The time-lapse over the landscape `img`, or null where it does not run.
 *  `start()` plays it from the beginning, `stop()` pauses drawing. */
export function titleDoom(img, scenes) {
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
  const u = { res: gl.getUniformLocation(prog, "uRes"), t: gl.getUniformLocation(prog, "uT"), time: gl.getUniformLocation(prog, "uTime") };
  img.after(canvas); // Over the painting, in the same drifting picture.

  const textures = [gl.createTexture(), gl.createTexture()];
  const upload = (unit, image) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, textures[unit]);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, image);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  };
  gl.uniform1i(gl.getUniformLocation(prog, "uTex"), 0);
  gl.uniform1i(gl.getUniformLocation(prog, "uInferno"), 1);
  const fade = gl.getUniformLocation(prog, "uFade");
  const inferno = new Image();
  inferno.src = new URL("./title/inferno.webp", import.meta.url).href;
  let current = img;
  let infernoReady = false;

  let raf = 0;
  let began = 0;
  let last = 0;
  let progress = OPEN_AT;
  const frame = (now) => {
    if (now - last < FRAME_MS || !current.complete || !inferno.complete) {
      raf = requestAnimationFrame(frame);
      return;
    }
    if (!current.naturalWidth || !inferno.naturalWidth) return;
    raf = requestAnimationFrame(frame);
    last = now;
    if (!began) {
      if (!infernoReady) {
        upload(1, inferno);
        infernoReady = true;
      }
      upload(0, current);
      began = now + (current === img ? 0 : FADE * 1000);
    }
    const secs = (now - began) / 1000;
    // Don't shade a supersampled offscreen panorama on tall phones or very wide displays.
    const w = Math.max(1, Math.min(canvas.clientWidth, img.naturalWidth));
    const h = Math.max(1, Math.min(canvas.clientHeight, img.naturalHeight));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    gl.viewport(0, 0, w, h);
    gl.uniform2f(u.res, w, h);
    gl.uniform1f(fade, Math.max(0, -secs / FADE));
    gl.uniform1f(u.t, Math.max(0, Math.min(1, progress + secs / SPREAD)));
    gl.uniform1f(u.time, secs);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    canvas.classList.add("shown");
    if (secs >= (1 - progress) * SPREAD + HOLD) {
      const choices = scenes.filter(src => src !== current.src);
      current = new Image();
      current.src = choices[Math.floor(Math.random() * choices.length)];
      progress = 0;
      began = 0;
    }
  };
  return {
    start() {
      if (raf) return;
      began = 0;
      last = 0;
      current = img;
      progress = OPEN_AT;
      canvas.classList.remove("shown");
      raf = requestAnimationFrame(frame);
    },
    stop() {
      cancelAnimationFrame(raf);
      raf = 0;
    },
  };
}
