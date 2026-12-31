// GLSL of the 3D renderer (docs/R3D.md "Shaders"). The scene passes (terrain, props, water,
// rivers, shadows) write three targets -- lit colour (linear HDR, alpha = "keep sharp"), view
// normal + linear depth (+ object id), emission -- and the post passes turn them into the painted
// frame: ambient occlusion, glow, tone mapping and the grade. The strategic overlays (borders, rings, selection, paths) draw after the post passes,
// so no filter smears them.
//
// World-anchored detail: every procedural pattern on the ground is a function of the map point
// (plot units), periodic over the map's width when it wraps (no seam where the map joins), so the
// painting is fixed to the world and never swims under a moving camera. The ground's fine detail is
// sampled from material textures painted at start-up (materials.js), laid the same way.

import { MAT } from "./materials.js";
import { RIVER_HALF } from "./world.js";
import { SHEET, SHEET_SPAN, POOL } from "./rivers.js";

// --------------------------------------------------------------------------------------------
// Shared pieces

export const COMMON = `
uniform mat4 uViewProj;
uniform mat4 uView;
uniform vec3 uEye;
uniform float uTime;
uniform vec3 uSunDir;
uniform vec3 uSunColor;
uniform vec3 uSkyColor;
uniform vec3 uGroundColor;
uniform vec3 uHazeColor;
uniform vec3 uShadowTint;
uniform float uWrapLight;
uniform float uRim;
uniform float uPaint;
uniform float uHaze;
uniform vec2 uHazeRange;
uniform float uMist;
uniform float uFogWar;
uniform float uStylize;
uniform float uClouds;
// The ground's brush dabs (its colour drift, the meadow's flowers, the coast's marks): compiled out
// of the HD-2D mode's terrain (NO_DABS, MapHd2d.terrainDefines), whose pixel-art ground carries its
// own marks. Not seen there below its closest zoom, they cost it 0.5 ms a 1080p frame and 7% of
// the terrain shader's instructions (docs/HD2D.md §8).
#ifdef NO_DABS
const float uDabs = 0.0;
#else
uniform float uDabs;
#endif
uniform float uBrush;
uniform sampler2D uShadowMap;
uniform sampler2D uShadowMapT;
uniform float uTerrainShadow;
uniform mat4 uShadowMat;
uniform float uShadowOn;
uniform vec2 uShadowTexel;
uniform sampler2D uVis;
uniform sampler2D uLight;
uniform vec2 uMapSize;
uniform float uWrapX;
uniform float uCopyX;
// The map's heading (turn.js): the quarter turns, and what finds the game's column along the map's
// north and south edges: its sign and offset, the game's width, and whether the game's map wraps.
uniform float uFace;
uniform vec4 uAlong;

const float PI = 3.14159265;

vec3 srgb(vec3 c) { return pow(c, vec3(2.2)); }
float lum(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}
float hash13(vec3 p3) {
  p3 = fract(p3 * 0.1031);
  p3 += dot(p3, p3.zyx + 31.32);
  return fract((p3.x + p3.y) * p3.z);
}

// Value noise on a lattice periodic over P (cells). The corners' hashes are hash12's, worked out
// together: the same operations on the same values (the same image), in a third of the
// instructions. The noise is inlined some 150 times into the terrain shader, and Direct3D's shader
// compiler (FXC, under ANGLE: Chrome's default on Windows) takes time growing about with the
// square of a shader's length (docs/R3D.md §11.1).
float pnoiseA(vec2 p, vec2 P) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  // The corners' wrapped cells, (x0, y0, x1, y1); hash12's p3 is (r.x, r.y, r.x) at (x0, y0), and
  // so on.
  vec4 c = mod(vec4(i, i + 1.0), P.xyxy);
  vec4 r = fract(c * 0.1031);
  vec4 s = r + 33.33;
  // Corners (0, 0), (1, 0), (0, 1), (1, 1).
  vec4 d = vec4(dot(r.xyx, s.yxx), dot(r.zyz, s.yzz), dot(r.xwx, s.wxx), dot(r.zwz, s.wzz));
  vec4 x = r.xzxz + d;
  vec4 h = fract((x + (r.yyww + d)) * x);
  return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

#ifdef NOISE_TEX
// The same value noise read from a hash texture (NOISE_TEX: the HD-2D mode's terrain, water and
// props; Map3D.sceneDefines). Direct3D's compiler takes time growing with the square of a shader's
// length (docs/R3D.md §11.1), and the arithmetic noise above with its lattice was over half the
// terrain shader's instructions: here the hardware's bilinear filter interpolates the corners, the
// smoothstep moved onto the coordinate -- one fetch, about a third of the instructions.
// uNoiseHash (noise.js noiseHashTexture) holds hash12 of the cells -64..191 in x and y (texel c
// the cell c, or c - 256 mod 4096 from 192 on: the arithmetic noise's cells, negative ones taken
// mod 4096), so where the cells fall in that range this is the arithmetic noise; it repeats after
// 256 cells. A lattice wrapping after P.x cells (P.y must not wrap, or be a multiple of 256) needs
// texel P.x mod 256 to hold column 0's values for the last cell before the seam: layer P.x mod 64
// has the columns P.x mod 64 (mod 64) so patched, and the coordinate picks the layer (the texture
// repeats in z). Needs 0 <= p.x <= P.x when P.x wraps (mlattice).
uniform highp sampler3D uNoiseHash;
// The brush marks' cell hashes (dab2; noise.js dabHashTexture).
uniform highp sampler2D uDabHash;
// The lattice's width in plots and its inverse (mlattice): the map's width when it wraps, else
// 4096 (a period no map reaches).
uniform vec2 uNoiseLat;
float pnoise(vec2 p, vec2 P) {
  vec2 i = floor(p);
  vec2 f = p - i;
  vec2 u = f * f * (3.0 - 2.0 * f);
  return textureLod(uNoiseHash, (vec3(i + u, P.x) + 0.5) * vec3(1.0 / 256.0, 1.0 / 256.0, 1.0 / 64.0), 0.0).r;
}
#else
float pnoise(vec2 p, vec2 P) { return pnoiseA(p, P); }
#endif

// The noises pick their lattice before one pnoise (mix with a bool: a select, which ANGLE keeps as
// one; a '?:' becomes an if/else, and a pnoise in each branch would be two copies of it).
bool wrapX() { return uWrapX > 0.5; }

// The map point m on a lattice of about f cells a plot (xy) and the lattice's period in x (z): a
// whole number of cells over a wrapping map's width.
#ifdef NOISE_TEX
// (The texture's noise: the lattice from two uniforms, no select, x wrapped into 0..P, as its
// pnoise needs; the cells, after the cell noises' mod P, the arithmetic lattice's on a wrapping
// map. P is 0 where a wrapping map is narrower than half a cell -- the noise then constant along
// x, as one cell made it; the cell noises take at least 1. On a map that does not wrap, x's
// negative cells come to P - c, not 4096 - c: those of the noise moved.)
vec3 mlattice(vec2 m, float f) {
  float P = floor(uNoiseLat.x * f + 0.5);
  return vec3(vec2(fract(m.x * uNoiseLat.y), m.y) * vec2(P, f), P);
}
// A cell noise's period (at least 1: see above).
#define CELL_P(z) max(1.0, z)
#else
vec3 mlattice(vec2 m, float f) {
  float P = mix(4096.0, max(1.0, floor(uMapSize.x * f + 0.5)), wrapX());
  return vec3(mix(m * f, vec2(m.x * P / uMapSize.x, m.y * f), bvec2(wrapX())), P);
}
#define CELL_P(z) (z)
#endif

// Map-anchored noise at about f cycles per plot (0..1), periodic over the map's width on a
// wrapping map.
float mnoise(vec2 m, float f) {
  vec3 l = mlattice(m, f);
  return pnoise(l.xy, vec2(l.z, 4096.0));
}

// Four octaves of mnoise, summed in a loop whose bound the compiler cannot know (always 4: the map's
// width is never negative), so the shader holds one noise for each mfbm, not four. FXC (Direct3D,
// docs/R3D.md §11.1) unrolls a loop of known length, and its time grows about with the square of a
// shader's length. The same octaves, offsets and weights, summed in the same order.
const vec2 FBM_OFF[4] = vec2[](vec2(0.0), vec2(3.7), vec2(-5.1), vec2(9.3));
float mfbm(vec2 m, float f) {
  float s = 0.0, w = 0.5, fo = f;
  int n = 4 + int(min(uMapSize.x, 0.0));
  for (int i = 0; i < n; i++) {
    s += mnoise(m + FBM_OFF[i], fo) * w;
    w *= 0.5;
    fo *= 2.0;
  }
  return s / 0.9375;
}

// Brush-stroke noise: streaks running along the map's diagonal (f across, f / stretch along),
// periodic like mnoise.
float mstroke(vec2 m, float f, float stretch) {
  vec2 d = vec2(m.x + m.y * 0.6, m.y - m.x * 0.6);
  float fa = f / stretch;
  float fb = f;
  bvec2 wr = bvec2(wrapX());
  vec2 P = mix(vec2(4096.0), vec2(max(1.0, floor(uMapSize.x * fa + 0.5)), max(1.0, floor(uMapSize.x * 0.6 * fb + 0.5))), wr);
  vec2 p = mix(vec2(d.x * fa, d.y * fb), vec2(d.x * P.x / uMapSize.x, d.y * P.y / (uMapSize.x * 0.6)), wr);
  // (The arithmetic noise: this lattice wraps in y too, which the texture's does not.)
  return pnoiseA(p, P);
}

// Strokes running along the map's x -- left to right on the screen, the camera looking north --
// 'f' across and 'f / stretch' along, periodic like mnoise (water seen at an angle breaks its
// reflections into such level strokes).
float mstrokeH(vec2 m, float f, float stretch) {
#ifdef NOISE_TEX
  vec3 l = mlattice(vec2(m.x, m.y * stretch), f / stretch);
  return pnoise(l.xy, vec2(l.z, 4096.0));
#else
  float fa = f / stretch;
  float P = mix(4096.0, max(1.0, floor(uMapSize.x * fa + 0.5)), wrapX());
  vec2 p = mix(vec2(m.x * fa, m.y * f), vec2(m.x * P / uMapSize.x, m.y * f), bvec2(wrapX()));
  return pnoise(p, vec2(P, 4096.0));
#endif
}

// Cellular noise: (distance to nearest, to second nearest) feature point, periodic like mnoise.
vec2 mcells(vec2 m, float f) {
  vec3 l = mlattice(m, f);
  float P = CELL_P(l.z);
  vec2 p = l.xy;
  vec2 i = floor(p);
  vec2 fr = fract(p);
  float d1 = 8.0, d2 = 8.0;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 g = vec2(float(x), float(y));
      vec2 o = hash22(mod(i + g, vec2(P, 4096.0)));
      float d = length(g + o - fr);
      if (d < d1) { d2 = d1; d1 = d; } else if (d < d2) { d2 = d; }
    }
  }
  return vec2(d1, d2);
}

// Impressionist brush dabs: oriented elliptical marks on a jittered lattice (about f per plot),
// each its own tone, laid in a consistent hand (orientations within a 60-degree fan). Returns the
// tone of the dab covering the point, 0..1, and 0.5 between dabs; periodic like mnoise.
float mdabs(vec2 m, float f) {
  vec3 l = mlattice(m, f);
  float P = CELL_P(l.z);
  vec2 p = l.xy;
  vec2 i = floor(p);
  vec2 fr = fract(p);
  float best = 0.0, tone = 0.5;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 g = vec2(float(x), float(y));
      vec2 cell = mod(i + g, vec2(P, 4096.0));
      vec2 o = g + hash22(cell) - fr;
      float a = 0.35 + hash12(cell + 3.7) * 1.05;
      vec2 r = vec2(cos(a) * o.x + sin(a) * o.y, -sin(a) * o.x + cos(a) * o.y);
      float d = length(r / vec2(0.78, 0.3));
      float w = (1.0 - smoothstep(0.5, 1.0, d)) * (0.6 + 0.4 * hash12(cell + 1.3));
      if (w > best) { best = w; tone = hash12(cell + 9.1); }
    }
  }
  return mix(0.5, tone, best);
}

// 3D value noise (props' object-space pigment).
float vnoise3(vec3 p) {
  vec3 i = floor(p);
  vec3 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash13(i), hash13(i + vec3(1, 0, 0)), f.x), mix(hash13(i + vec3(0, 1, 0)), hash13(i + vec3(1, 1, 0)), f.x), f.y),
             mix(mix(hash13(i + vec3(0, 0, 1)), hash13(i + vec3(1, 0, 1)), f.x), mix(hash13(i + vec3(0, 1, 1)), hash13(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

vec2 mapOf(vec3 w) { return vec2(w.x - uCopyX, -w.z); }
vec2 mapUV(vec2 m) { return m / uMapSize; }
// Whether the game's north and south lie to the view's sides (facing east or west).
bool sideways() { return mod(uFace, 2.0) > 0.5; }
// The game's row at map point m (from the south edge, 0, to the north edge, gameRows), and its
// column.
float gameRow(vec2 m) {
  if (uFace < 0.5) return m.y;
  if (uFace < 1.5) return uMapSize.x - m.x;
  return uFace < 2.5 ? uMapSize.y - m.y : m.x;
}
float gameRows() { return sideways() ? uMapSize.x : uMapSize.y; }
float gameCol(vec2 m) { return (sideways() ? m.y : m.x) * uAlong.x + uAlong.y; }

// The cloud's value noise at about f cells a plot, drifting by d (cells), periodic over a wrapping
// map's width. The arithmetic noise in every program (not the hash texture some have), so the mood
// pass finds the same cloud the scene drew.
float cloudNoise(vec2 m, float f, vec2 d) {
  float P = uWrapX > 0.5 ? max(1.0, floor(uMapSize.x * f + 0.5)) : 4096.0;
  vec2 s = vec2(uWrapX > 0.5 ? P / uMapSize.x : f, f);
  return pnoiseA(m * s + d, vec2(P, 4096.0));
}
#ifdef HD2D_LIGHT
// The land and the painted cards see the same sky. Use arithmetic noise here:
// the vertex program does not bind the terrain's hash texture. A break over
// the opening camp is elongated along the sun and soft enough to cross a seam.
uniform vec3 uClearing;
float clearingAt(vec2 m) {
  vec2 p = m - uClearing.xy;
  if (uWrapX > 0.5) p.x -= floor(p.x / uMapSize.x + 0.5) * uMapSize.x;
  p.y += p.x * 0.27 + 0.23;
  return uClearing.z * (1.0 - smoothstep(0.28, 1.52, length(p * vec2(1.04, 1.0))));
}
float daylight(vec2 m) {
  vec2 travel = vec2(uTime * 0.014, uTime * 0.006);
  float broad = cloudNoise(m + 31.0, 0.31, travel);
  float mid = cloudNoise(m - 13.0, 0.89, travel * 1.7);
  float cover = smoothstep(0.29, 0.68, 0.62 * broad + 0.38 * mid);
  float opening = clearingAt(m);
  return 1.0 - cover * uClouds * (1.0 - opening) + uClouds * opening * 0.42;
}
#endif

const vec2 POISSON[12] = vec2[](
  vec2(-0.326, -0.406), vec2(-0.840, -0.074), vec2(-0.696, 0.457), vec2(-0.203, 0.621),
  vec2(0.962, -0.195), vec2(0.473, -0.480), vec2(0.519, 0.767), vec2(0.185, -0.893),
  vec2(0.507, 0.064), vec2(0.896, 0.412), vec2(-0.322, -0.933), vec2(-0.792, -0.598));

#ifdef FRAGMENT
float shadowAt(vec3 wp, vec3 n) {
  if (uShadowOn < 0.5) return 1.0;
  vec4 sp = uShadowMat * vec4(wp + n * 0.015, 1.0);
  vec3 c = sp.xyz / sp.w * 0.5 + 0.5;
  if (c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0 || c.z > 1.0) return 1.0;
  float a = hash12(gl_FragCoord.xy) * 6.2831;
  mat2 r = mat2(cos(a), sin(a), -sin(a), cos(a));
  float s = 0.0;
  for (int i = 0; i < 12; i++) {
    float d = texture(uShadowMap, c.xy + r * POISSON[i] * uShadowTexel * 1.6).r;
    s += c.z - 0.0012 > d ? 0.0 : 1.0;
  }
  // The terrain's own map: wider, fewer taps (soft), at part strength.
  float t = 0.0;
  for (int i = 0; i < 6; i++) {
    float d = texture(uShadowMapT, c.xy + r * POISSON[i * 2 + 1] * uShadowTexel * 5.0).r;
    t += c.z - 0.002 > d ? 0.0 : 1.0;
  }
  return s / 12.0 * mix(1.0, t / 6.0, uTerrainShadow);
}

// The painterly light model: a wrapped sun term (broad light masses), coloured shadows from a
// cool sky ambient, the local light pools (cities, lava, mana) and the occlusion.
// Returns the light to multiply the albedo by; 'sun' is the sun term (for highlights).
// 'jit' is a brush mark's tone (about -0.5..0.5, 0 for none): it pushes the sun term, so where
// light turns to shade the boundary is laid in dabs and strokes, each one light or dark, instead
// of a smooth gradient -- the place a painter's brushwork shows most.
vec3 lightAtJ(vec3 n, vec3 wp, float ao, float jit, out float sun) {
  float ndl = dot(n, uSunDir);
  float d = clamp((ndl + uWrapLight) / (1.0 + uWrapLight) + jit, 0.0, 1.0);
  float sh = shadowAt(wp, n);
  // The same marks break a cast shadow's soft edge (flecks of sun in the shade, shade in the sun);
  // fully lit and fully shaded ground are untouched.
  sh = clamp(sh + jit * 0.9 * (1.0 - abs(sh * 2.0 - 1.0)), 0.0, 1.0);
  // Cloud shadows drifting over the land: broad, soft masses of light and shade (fixed to the
  // world, slowly moving), the painter's way of composing a wide landscape.
  // Two octaves only: a cloud's shadow spans several plots and has no small blots in it.
#ifdef HD2D_LIGHT
  sh *= daylight(mapOf(wp));
#else
  vec2 cm = mapOf(wp) + vec2(uTime * 0.03, uTime * 0.012);
  float cn = mnoise(cm + 31.0, 0.11) * 0.7 + mnoise(cm - 13.0, 0.23) * 0.3;
  float cloud = smoothstep(0.5, 0.72, cn);
  sh *= 1.0 - cloud * uClouds * 0.75;
#endif
  // Floor the cast/terrain shadow for the stylized look, so shaded ground keeps its colour and
  // never reads as a near-black hole (F1). Plain (uStylize 0) keeps full-strength shadows.
  float sh0 = sh;
  sh = mix(sh, mix(0.38, 1.0, sh), uStylize);
  sun = d * sh;
  vec3 amb = mix(uGroundColor, uSkyColor, n.y * 0.5 + 0.5);
  // The floor is the light of the open sky, not a dimmed sun: cooler than the sun, so a shadow
  // reads as a saturated cool shade (teal on grass, violet-brown on sand) rather than as the same
  // warm colour turned grey.
  vec3 skyFill = mix(uSunColor, lum(uSunColor) * vec3(0.78, 0.92, 1.2), 0.5 * uStylize);
  vec3 L = uSunColor * (d * sh0) + skyFill * (d * (sh - sh0)) + amb * ao;
  // A painter's fill from the side away from the sun: a roof or a cliff turned from it stays a
  // readable cool shade, never a black slab (the stylized look only).
  vec3 fd = normalize(vec3(-uSunDir.x, 0.4, -uSunDir.z));
  L += uSkyColor * 0.24 * max(0.0, dot(n, fd)) * ao * uStylize;
  vec3 pool = texture(uLight, mapUV(mapOf(wp))).rgb;
  L += pool * (0.55 + 0.45 * ao);
  return L;
}

vec3 lightAt(vec3 n, vec3 wp, float ao, out float sun) { return lightAtJ(n, wp, ao, 0.0, sun); }

// Coloured shadows: where the sun does not reach, colours lean to the shadow tint (painters' cool
// shadows), more so for the stylized look.
vec3 shadowColour(vec3 c, float sun) {
  return mix(c, c * uShadowTint, (1.0 - sun) * 0.55 * uStylize);
}

// Brush marks on an object, laid in the object's own space so they stay on it as it sways and
// never swim under the camera. dab2: marks on a jittered lattice (one per cell), laid in one hand
// (orientations within a fan), each its own size, length ('elong' on average: about 1 for leaf
// clusters, 2+ for strokes) and tone, with a three-lobed rather than elliptical outline (a loaded
// brush's mark, not a stamped spot); 'rad' is the mean half-size in cells. Where marks overlap the
// one pressed hardest (the larger) wins, so the surface reads as stroke laid over stroke. Tones
// are drawn from a triangular distribution: most marks near the middle, few strong accents (no
// polka dots). Returns (tone 0..1, 0.5 between marks; cover 0..1). 'aa' is the lattice cells per
// pixel: it softens a mark's edge as it shrinks on screen (no sparkle).
vec2 dab2(vec2 p, float elong, float rad, float aa) {
  vec2 i = floor(p);
  vec2 fr = fract(p);
  float soft = 0.1 + aa * 0.9;
  float best = 0.0, tone = 0.5;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 g = vec2(float(x), float(y));
      vec2 cell = i + g;
#ifdef NOISE_TEX
      // (The cell's hashes from a texture, noise.js dabHashTexture: the same values, two fetches.)
      ivec2 tc = ivec2(cell) & 255;
      vec4 ha = texelFetch(uDabHash, tc, 0);
      vec4 hb = texelFetch(uDabHash, tc + ivec2(0, 256), 0);
      vec2 o = g + ha.xy - fr;
      float hs = ha.z;
      float a = 0.3 + ha.w * 0.9;
#else
      vec2 o = g + hash22(cell) - fr;
      float hs = hash12(cell + 1.3);
      float a = 0.3 + hash12(cell + 3.7) * 0.9;
#endif
      vec2 r = vec2(cos(a) * o.x + sin(a) * o.y, -sin(a) * o.x + cos(a) * o.y);
#ifdef NOISE_TEX
      float el = elong * (0.8 + 0.5 * hb.x);
#else
      float el = elong * (0.8 + 0.5 * hash12(cell + 6.1));
#endif
      vec2 q = r / (rad * (0.75 + 0.5 * hs) * vec2(sqrt(el), 1.0 / sqrt(el)));
      float len = length(q);
      float c = q.x / max(len, 1e-4);
      float d = len * (1.0 + 0.2 * (4.0 * c * c * c - 3.0 * c));
      float w = (1.0 - smoothstep(1.0 - soft, 1.0, d)) * (0.55 + 0.45 * hs);
#ifdef NOISE_TEX
      if (w > best) { best = w; tone = hb.y; }
#else
      if (w > best) { best = w; tone = 0.5 * (hash12(cell + 9.1) + hash12(cell + 5.3)); }
#endif
    }
  }
  return vec2(mix(0.5, tone, best), best);
}

// dab2 projected onto a surface from the three axis planes, by the object-space normal (a sharp
// blend: one plane carries each face). 'f' marks per plot.
vec2 objDabs(vec3 p, vec3 n, float f, float elong, float rad, float aa) {
#ifdef DABS_1
  // (The HD-2D mode's props, Map3D.propDefines.) The plane that carries most of the face alone:
  // the blend's weights (the normal's fourth power) give it nearly all of every face but where two
  // planes meet at about 45 degrees, so one dab2 a call instead of up to three -- each a 3 x 3
  // search Direct3D's shader compiler inlines (docs/R3D.md §11.1).
  vec3 a = abs(n);
  vec2 q = a.x >= max(a.y, a.z) ? p.zy * f : a.y >= a.z ? p.xz * f + 17.0 : p.xy * f + 31.0;
  return dab2(q, elong, rad, aa);
#else
  vec3 w = abs(n);
  w = w * w;
  w = w * w;
  w /= dot(w, vec3(1.0)) + 1e-5;
  vec2 acc = vec2(0.0);
  float ws = 1e-4;
  if (w.x > 0.04) { acc += w.x * dab2(p.zy * f, elong, rad, aa); ws += w.x; }
  if (w.y > 0.04) { acc += w.y * dab2(p.xz * f + 17.0, elong, rad, aa); ws += w.y; }
  if (w.z > 0.04) { acc += w.z * dab2(p.xy * f + 31.0, elong, rad, aa); ws += w.z; }
  return acc / ws;
#endif
}

// Foliage marks: big leaf clusters (a few to a crown at the gameplay zoom) and smaller ones (close
// up). Each fades out as its marks shrink below a few pixels. 'dpo' = fwidth(po), taken by the
// caller outside any branch. Returns the signed tone (-0.5..0.5) and the clusters' cover.
const float LEAF_F = 13.0, LEAF_F2 = 31.0;
vec2 leafMarks(vec3 po, vec3 nO, vec3 dpo) {
  float aC = length(dpo * LEAF_F), aF = length(dpo * LEAF_F2);
  vec2 dC = objDabs(po, nO, LEAF_F, 1.15, 0.66, aC);
  float lC = 1.0 - smoothstep(0.22, 0.5, aC);
  float lF = 1.0 - smoothstep(0.22, 0.5, aF);
  float t = (dC.x - 0.5) * 1.1 * lC;
  if (lF > 0.0) t += (objDabs(po + 7.0, nO, LEAF_F2, 1.3, 0.66, aF).x - 0.5) * 0.65 * lF;
  return vec2(t, mix(1.0, dC.y, lC));
}

// Strokes on everything else (walls, roofs, rock, hulls, cloth): longer marks, a broad and a fine
// size, the same hand.
float strokeMarks(vec3 po, vec3 nO, vec3 dpo) {
  float aC = length(dpo * 9.0), aF = length(dpo * 22.0);
  float lC = 1.0 - smoothstep(0.22, 0.5, aC);
  float lF = 1.0 - smoothstep(0.22, 0.5, aF);
  float t = 0.0;
  if (lC > 0.0) t += (objDabs(po, nO, 9.0, 2.3, 0.66, aC).x - 0.5) * 0.8 * lC;
  if (lF > 0.0) t += (objDabs(po + 3.0, nO, 22.0, 2.0, 0.66, aF).x - 0.5) * 0.45 * lF;
  return t;
}

// A leafy crown's rim (MAT.LEAF): where a cluster of leaves turns away from the camera -- or, for
// the shadow map, from the sun -- its rim is cut into leaves. Noise in the object's own space at two
// sizes (bites out of a cluster's outline at the gameplay zoom, single leaves close up, each faded
// in once its marks are a few pixels) sets how far into the rim a gap reaches, so every cluster's
// outline is ragged and what lies behind it -- the next cluster, the crown's shaded depth, the
// ground -- shows through. 'facing' is |n.B| against the view's axis B (the recipes give each
// cluster its own normals, so the rim follows its outline); 'pf' the size of a pixel in world
// units. Both must stay the same while the view pans, or the leaves open and close as a tree
// crosses the screen: toward the camera they are its back axis (camBack) and the frame's pixel
// size at the camera's target (not the per-pixel eye vector, which swings across the view, nor a
// screen derivative, which grows toward the top of it). Returns how far past the rim's cut the
// point lies: > 0 is cut away. The depth prepass and the shadow pass own the cut (PROP_DEPTH_FS);
// the colour pass draws what they left.
const float LEAFCUT_F = 26.0, LEAFCUT_F2 = 70.0;
float leafCut(vec3 po, float facing, float pf) {
  float w = 1.0 - smoothstep(0.2, 0.42, pf * LEAFCUT_F);
  if (w <= 0.0) return -1.0;
  float w2 = 1.0 - smoothstep(0.2, 0.42, pf * LEAFCUT_F2);
  float l = vnoise3(po * LEAFCUT_F);
  if (w2 > 0.0) l = mix(l, l * 0.45 + vnoise3(po * LEAFCUT_F2 + 7.3) * 0.55, w2);
  return 0.9 * w * smoothstep(0.25, 0.7, l) - facing;
}

// The leaves of a leafy crown (MAT.LEAF), as its material: marks a leaf in size at two sizes
// (the larger from about 120 px a plot, single leaves close up), each a leaf turned its own way
// to the light -- its tone moves the light on it, as a brush mark's does -- so a cluster reads as
// leaves catching the sun over darker ones, with the brushwork on or off. Signed tone, -0.5..0.5.
const float LEAF_T = 34.0, LEAF_T2 = 80.0;
float leafTexture(vec3 po, vec3 nO, vec3 dpo) {
  float aC = length(dpo * LEAF_T), aF = length(dpo * LEAF_T2);
  float lC = 1.0 - smoothstep(0.22, 0.5, aC);
  float lF = 1.0 - smoothstep(0.22, 0.5, aF);
  float t = 0.0;
  if (lC > 0.0) t += (objDabs(po + 3.0, nO, LEAF_T, 1.5, 0.6, aC).x - 0.5) * 1.1 * lC;
  if (lF > 0.0) t += (objDabs(po + 11.0, nO, LEAF_T2, 1.7, 0.6, aF).x - 0.5) * 0.8 * lF;
  return t;
}

// The size of a pixel at a surface point (world units), across the view direction V: the part of
// the screen-space step that is not along the line of sight, so it does not grow where the surface
// is seen edge-on. dx, dy: dFdx/dFdy of the world position.
float pixelAcross(vec3 dx, vec3 dy, vec3 V) {
  return max(length(dx - dot(dx, V) * V), length(dy - dot(dy, V) * V));
}

// The camera's back axis (from its target toward the eye; uView's third row), the same for every
// pixel of a frame and unchanged by a pan, which moves the eye but not the pitch.
vec3 camBack() { return vec3(uView[0][2], uView[1][2], uView[2][2]); }

#endif

// The fog of war: 1 visible, 0.5 remembered (fogged), 0 unrevealed.
float visAt(vec3 wp) {
  return texture(uVis, mapUV(mapOf(wp))).r;
}

// The cloud sea's colours as the scene's light (linear HDR: map3d.js cloudUniforms, the display
// colours through the compose pass's filmic curve inverted, so the cloud comes out of the pipeline
// as specified): its hollows, body, lit puffs and the pale rim at its edge. uVeil is its body: what
// remembered land is lifted toward.
uniform vec3 uCloudLo;
uniform vec3 uCloudMid;
uniform vec3 uCloudHi;
uniform vec3 uCloudRim;
uniform vec3 uVeil;

// Remembered, not seen: land under a thin mist -- most of its colour kept, its value a step down,
// slightly cool, and lifted a third of the way toward the cloud's body ('veil', in the same space
// as c: the scene's light, or a display colour where the caller is past the compose pass).
// (fogVeilBy: the share of the colour kept, the step down and how far it is lifted, by the caller.)
vec3 fogVeilBy(vec3 c, float v, vec3 veil, float keep, vec3 dim, float lift) {
  float fog = (1.0 - smoothstep(0.62, 0.97, v)) * uFogWar;
  vec3 mem = mix(vec3(lum(c)), c, keep) * dim;
  mem = mix(mem, veil, lift);
  return mix(c, mem, fog);
}
vec3 fogVeil(vec3 c, float v, vec3 veil) { return fogVeilBy(c, v, veil, 0.62, vec3(0.8, 0.83, 0.88), 0.3); }
// Remembered sea: a sea yet -- nearly all of its blue kept, a step down, barely lifted. (Under the
// land's veil it came out as a darker, flat copy of the cloud beside it: the sea's blue is already
// near the cloud's, and the veil took the rest.)
vec3 fogSea(vec3 c, float v) { return fogVeilBy(c, v, uVeil, 0.9, vec3(0.78, 0.83, 0.92), 0.08); }
vec3 fogOfWar(vec3 c, float v) { return fogVeil(c, v, uVeil); }

// --- The cloud sea over the unexplored (docs/R3D.md §9). One field for every surface (the ground,
// the sea floor, the water, the HD-2D mood pass reading it back), so where the water meets the
// unknown both paint the same cloud.
//
// How explored a map point is: each of the four nearest plots 1 when known (remembered or seen),
// 0 when not or off the map, blended between their centres (smoothed: flat at a centre; else
// linearly). Unlike the
// filtered visibility itself, it is 1 all over known land (no noise can put cloud on it) and runs
// from 1 to 0 over the whole step from a known plot's centre to an unknown one's.
float cloudKnown(vec2 m, bool smoothed) {
  vec2 g = m - 0.5;
  vec2 c = floor(g);
  vec2 f = g - c;
  if (smoothed) f = f * f * (3.0 - 2.0 * f);
  vec2 inv = 1.0 / uMapSize;
  vec4 e = vec4(texture(uVis, (c + 0.5) * inv).r, texture(uVis, (c + vec2(1.5, 0.5)) * inv).r,
                texture(uVis, (c + vec2(0.5, 1.5)) * inv).r, texture(uVis, (c + 1.5) * inv).r);
  e = clamp(e * 2.0, 0.0, 1.0);
  // Off the map (the sampler clamps there, or repeats east-west): unknown.
  vec2 rows = step(0.0, vec2(c.y, c.y + 1.0)) * step(vec2(c.y, c.y + 1.0), vec2(uMapSize.y - 1.0));
  vec2 cols = uWrapX > 0.5 ? vec2(1.0) : step(0.0, vec2(c.x, c.x + 1.0)) * step(vec2(c.x, c.x + 1.0), vec2(uMapSize.x - 1.0));
#ifdef HD2D_LIGHT
  // (Past the north and south edges the HD-2D map draws the world's own edge, WORLD_EDGE, where the
  // edge row is known: the cloud goes by that row there. Facing east or west they are the sides.)
  if (sideways()) cols = vec2(1.0); else rows = vec2(1.0);
#endif
  e *= vec4(cols.x * rows.x, cols.y * rows.x, cols.x * rows.y, cols.y * rows.y);
  return mix(mix(e.x, e.y, f.x), mix(e.z, e.w, f.x), f.y);
}

#ifdef HD2D_LIGHT
// Whether the ground drawn at wp lies past the map's north or south edge as seen from the eye: by
// where the sight line meets the sea (ground under the water seen in under the sea's own edge is
// past it). m: that map point.
bool pastEdge(vec3 wp, vec3 eye, out vec2 m) {
  vec3 ray = wp - eye;
  vec3 q = wp.y < 0.0 ? wp + ray * (wp.y / max(-ray.y, 0.01)) : wp;
  m = vec2(q.x, -q.z);
  float row = gameRow(m);
  return row < 0.0 || row > gameRows();
}
#endif

// The cloud's drift (cells of its broadest noise): slow, still when the map does not animate (uTime
// stands then).
vec2 cloudDrift() { return vec2(uTime * 0.02, uTime * 0.007); }
// The billows' plan: the map's north-south drawn out. The camera looks along it from low down, which
// foreshortens it: laid square on the map the billows would lie across the screen as ripples on water.
vec2 cloudPlan(vec2 m) { return vec2(m.x, m.y * 0.6); }
// Its billows (x: its height, 0..1): broad masses with finer ones over them; and (yzw) its three
// octaves, which push the edge into lobes. The finer octaves are looked up through the broad one,
// turned by it (a displacement of about a third of a plot whose direction winds with the noise, so
// the masses round off and no direction is drawn out; their lattice's rows and columns would show at
// the far zoom otherwise).
vec4 cloudBillow(vec2 m) {
  vec2 d = cloudDrift();
  vec2 p = cloudPlan(m);
  float n1 = cloudNoise(p, 0.26, d);
  float a = n1 * 9.4;
  vec2 q = p + vec2(cos(a), sin(a)) * 0.35;
  float n2 = cloudNoise(q + 5.3, 0.62, d * 1.6), n3 = cloudNoise(q - 9.1 + n2 * 0.8, 1.5, d * 2.4);
  return vec4(n1 * 0.52 + n2 * 0.32 + n3 * 0.16, n1, n2, n3);
}
// How much of point m the cloud covers (x), given the billows there (bw: cloudBillow) and how
// explored the point is (k: cloudKnown), and how much of its pale rim shows (y). The edge is found
// in a field displaced by the broad octaves (up to about a third of a plot), so its outline runs in
// lobes off the plot grid, and pushed by the finer ones; then held off a known plot's centre
// (nothing within about a sixth of a plot of it) and full over an unknown one's (the same).
// By water ('wet': the water itself, the ground with water among its plots) the cloud is whole
// further out, past where the unknown's floor stands above the sea (world.js BASE), so the seam
// between them lies under it; there it shows no rim.
vec2 cloudCover(vec2 m, vec4 bw, float k, float wet) {
#ifdef HD2D_LIGHT
  // Vary the outline at the scale of the little heads in the cloud painting.
  // Use the identical contour for the water, the bank and the mood pass.
  float roll = cloudNoise(cloudPlan(m) + bw.w * 0.21, 3.7, cloudDrift() * 3.0) - 0.5;
  vec2 wv = (bw.zy - 0.5) * 0.83 + (bw.wz - 0.5) * 0.22;
  float kw = cloudKnown(m + wv, false);
  float lobes = dot(bw.zw - 0.5, vec2(0.22, 0.47)) + roll * 0.35;
  float edge = smoothstep(0.08, 0.72, 1.0 - kw + lobes);
  // Carry the tops of billows out over open water, without exposing
  // the edge of the unknown floor beneath the troughs.
  float seam = 1.0 - smoothstep(0.48, 0.90, k - max(-0.035, lobes * 0.61));
  float cov = max(edge, mix(0.28, 1.0, wet) * seam);
  cov = max(cov, 1.0 - smoothstep(0.10, 0.50, k));
  cov = min(cov, 1.0 - smoothstep(0.79, 0.97, k));
  return vec2(cov, 1.0 - wet * smoothstep(0.04, 0.48, cov - edge));
#else
  vec2 wv = (bw.zy - 0.5) * 0.7;
  float kw = cloudKnown(m + wv, false);
  float edge = smoothstep(0.22, 0.78, 1.0 - kw + (bw.z - 0.5) * 0.25 + (bw.w - 0.5) * 0.35);
  float cov = max(edge, wet * (1.0 - smoothstep(0.5, 0.8, k + (bw.z - 0.5) * 0.2)));
  cov = min(cov, 1.0 - smoothstep(0.86, 0.97, k));
  cov = max(cov, 1.0 - smoothstep(0.03, 0.14, k));
  return vec2(cov, 1.0 - smoothstep(0.0, 0.15, cov - edge));
#endif
}
// The cover at a map point: 0 where every plot round is known, 1 deep in the unknown (neither with
// the billows' noises).
float cloudCoverAt(vec2 m, float wet) {
  float k = cloudKnown(m, true);
  if (k >= 0.97) return 0.0;
  if (k <= 0.03) return 1.0;
  return cloudCover(m, cloudBillow(m), k, wet).x;
}
// The cloud's colour (the scene's light) at m with billows bw: puffs standing out of a darker
// floor -- the height drawn up into soft-edged masses, pale on top and on the side turned to the
// light (the upper left of the view: where the billows fall toward it, by their two broad octaves a
// step that way), shaded on the side turned from it.
#ifdef PAINTED_CLOUDS
uniform sampler2D uCloudArt;
uniform float uPx;
#endif
vec3 cloudColour(vec2 m, vec4 bw) {
#ifdef PAINTED_CLOUDS
  // Paint on the same slowly drifting billows on land and water. Round the
  // number of repeats, so a horizontal wrap meets the same texel and warp.
  float count = max(1.0, floor(uMapSize.x / 8.0 + 0.5));
  vec2 uv = cloudPlan(m) * vec2(count / uMapSize.x, -0.125);
  uv += (bw.yz - 0.5) * 0.055 + cloudDrift() * vec2(0.16, -0.16);
  float lod = max(0.0, log2(128.0 / max(1.0, uPx)));
  vec4 art = textureLod(uCloudArt, uv, lod);
  if (art.a > 0.0) {
    // Map the painted values to the scene light palette. Only the highest
    // scallops catch the apricot sun. Keep the hollows cool.
    float v = dot(art.rgb, vec3(0.46, 0.44, 0.10)) + (bw.x - 0.5) * 0.20;
    vec3 base = mix(uCloudLo * vec3(0.41, 0.51, 0.90), uCloudMid * vec3(0.86, 0.85, 1.07), smoothstep(0.21, 0.51, v));
    base = mix(base, uCloudHi * vec3(1.12, 0.90, 0.97), smoothstep(0.49, 0.80, v));
    // A ridge casts a rose shadow into the next hollow. Give the narrow
    // crest its own value so the sunrise does not tint the entire bank.
    float up = lum(textureLod(uCloudArt, uv + vec2(-0.007, -0.006), lod).rgb);
    float line = smoothstep(0.085, 0.29, lum(art.rgb) - up) * smoothstep(0.50, 0.79, v);
    float honey = max(line * 0.83, smoothstep(0.72, 0.96, v));
    return mix(base, uCloudRim * vec3(2.53, 1.26, 0.45), honey);
  }
#endif
  vec2 d = cloudDrift();
  // (West and north: +y on the map.)
  vec2 p = cloudPlan(m + vec2(-0.5, 0.5));
  float l1 = cloudNoise(p, 0.26, d);
  float a = l1 * 9.4;
  float bl = l1 * 0.52 + cloudNoise(p + vec2(cos(a), sin(a)) * 0.35 + 5.3, 0.62, d * 1.6) * 0.32;
  float b = bw.x;
  float puff = smoothstep(0.4, 0.6, b);
  float sh = (b - bw.w * 0.16 - bl) * 3.0;
  vec3 c = mix(mix(uCloudLo, uCloudMid, 0.3), uCloudMid, smoothstep(0.3, 0.52, b));
  c = mix(c, uCloudHi, clamp(puff * 0.4 + clamp(sh, 0.0, 1.0) * 0.6, 0.0, 1.0));
  return mix(c, uCloudLo, clamp(-sh, 0.0, 1.0) * 0.4 * (1.0 - puff * 0.5));
}
// The mist over remembered sea (WATER_FS): its cover in the billows' hollows and on their puffs,
// and the water's depth over which it comes in from a shore (world units: the surf runs to about
// 0.05, the shelf to about 0.12; the ramp runs on well past the shelf, or the mist began along the
// one contour where the coast's plots meet the ocean's, a ruled line).
const vec2 MIST_COVER = vec2(0.22, 0.64);
const vec2 MIST_SHORE = vec2(0.03, 0.3);
// Laid over a surface's colour c (the scene's light) at map point m: the cloud, thinning over the
// last stretch toward the known, with its lit edge a soft pale line along the outline (cloudLay:
// with its billows bw and cover cov already found; cloudOver: finding them, 'cov' returning the
// cover).
// (cloudLayOf: with the cloud's colour cc there already found, for a caller that uses it twice.)
vec3 cloudLayOf(vec3 c, vec3 cc, vec4 bw, vec2 cr) {
  float cov = cr.x;
  float rim = smoothstep(0.15, 0.5, cov) * (1.0 - smoothstep(0.5, 0.88, cov)) * mix(0.1, 0.19, smoothstep(0.25, 0.75, bw.z)) * cr.y;
#ifdef HD2D_LIGHT
  // Warm light skims only the raised, outward-facing folds.
  float gold = smoothstep(0.46, 0.84, bw.w + (bw.z - 0.5) * 0.48);
  return mix(mix(c, cc, cov), uCloudRim * vec3(1.84, 1.0, 0.45), rim * (0.1 + gold * 1.35));
#else
  return mix(mix(c, cc, cov), uCloudRim, rim);
#endif
}
vec3 cloudLay(vec3 c, vec2 m, vec4 bw, vec2 cr) {
  if (cr.x <= 0.0) return c;
  return cloudLayOf(c, cloudColour(m, bw), bw, cr);
}
// Project only the cloud painting onto the water plane along the view ray.
// A seam between a low and high bank then disappears into a single billow.
// Discovery and the contour still use the actual ground under each pixel.
vec2 cloudMap(vec3 wp) {
#ifdef PAINTED_CLOUDS
  vec3 ray = wp - uEye;
  return mapOf(wp + ray * (wp.y / max(-ray.y, 0.01)));
#else
  return mapOf(wp);
#endif
}
vec3 cloudOver(vec3 c, vec3 wp, float wet, out float cov) {
  vec2 m = mapOf(wp);
  float k = cloudKnown(m, true);
  cov = 0.0;
  if (k >= 0.97) return c;
  vec4 bw = cloudBillow(m);
  vec2 cr = cloudCover(m, bw, k, wet);
  cov = cr.x;
  return cloudLay(c, cloudMap(wp), bw, cr);
}

// Aerial perspective: haze with distance from the eye (the far edge of the view reads as far)
// and a low mist settling in the valleys.
vec3 atmosphere(vec3 c, vec3 wp) {
  float dist = length(wp - uEye);
  float f = smoothstep(uHazeRange.x, uHazeRange.y, dist) * uHaze;
  float low = (1.0 - smoothstep(-0.02, 0.32, wp.y)) * uMist;
#ifdef HD2D_LIGHT
  float back = smoothstep(uHazeRange.x * 0.98, uHazeRange.x * 1.62, dist);
  f = mix(f, uHaze * back, 0.51);
  low *= 0.32 + back + 0.55 * cloudNoise(mapOf(wp), 0.82, cloudDrift() * 0.52);
  return mix(c, uHazeColor, clamp(f + low * 0.16, 0.0, 0.85));
#else
  return mix(c, uHazeColor, clamp(f + low * 0.22, 0.0, 0.85));
#endif
}
`;

// The scene's three targets (pipeline.js f.scene: colour attachments 1-3), written by the
// terrain, the props, the water and the HD-2D cards, and below them an output no attachment takes,
// which main writes a constant first. ANGLE's Direct3D 11 backend (Chrome's default on Windows)
// compiles a program's pixel shader at link for its lowest output alone, and again for all its
// outputs at the first draw into them (docs/R3D.md §11.1): with only a constant at the lowest,
// the link's compile is nothing, and each program is compiled once, not twice.
//
// SCENE_PACKED (a mode's choice: Pipeline `packed`, the HD-2D mode's `packScene`): the program writes
// one output instead, the three packed into one RGBA32UI target (packScene below), which a small
// full-screen pass unpacks into the three textures every later pass reads (UNPACK_FS). A program with
// one output, drawn into one target, is compiled by ANGLE's Direct3D 11 backend at link -- on its
// worker threads, the page live, and kept by the browser's program cache -- not at its first draw.
// Its main is renamed (sceneMain) and wrapped by SCENE_PACK_MAIN, appended after it (packedScene).
export const SCENE_OUT = `
#ifdef SCENE_PACKED
vec4 oLink, oColor, oND, oEmit;
layout(location = 0) out highp uvec4 oPacked;
#define main sceneMain
#else
layout(location = 0) out vec4 oLink;
layout(location = 1) out vec4 oColor;
layout(location = 2) out vec4 oND;
layout(location = 3) out vec4 oEmit;
#endif
`;

// The scene's three targets in one RGBA32UI texel (SCENE_PACKED):
//   x  colour r, g        (halves: as the RGBA16F target held them)
//   y  colour b, depth    (halves: the same)
//   z  emission r, g, b   (8 bits each, as e / (1 + e)) | keep mask (8 bits)
//   w  view normal        (octahedral, 9 bits each) | object id (14 bits, signed, x 8191)
// The colour and depth are as before; the emission, keep mask, normal and id lose a little
// precision (the emission feeds only the blurred glow and bloom and a soft threshold; the keep mask
// and id are compared against thresholds coarser than these steps).
export const SCENE_PACK_MAIN = `
#ifdef SCENE_PACKED
#undef main
uvec4 packScene(vec4 c, vec4 nd, vec4 e) {
  uint x = packHalf2x16(c.rg);
  uint y = packHalf2x16(vec2(c.b, nd.w));
  vec3 em = e.rgb;
  em = vec3(isnan(em.r) ? 0.0 : em.r, isnan(em.g) ? 0.0 : em.g, isnan(em.b) ? 0.0 : em.b);
  em = clamp(em, 0.0, 254.0);
  uvec3 q = uvec3(round(em / (1.0 + em) * 255.0));
  uint k = uint(round(clamp(c.a, 0.0, 1.0) * 255.0));
  uint z = q.r | (q.g << 8) | (q.b << 16) | (k << 24);
  vec3 n = nd.xyz / max(abs(nd.x) + abs(nd.y) + abs(nd.z), 1e-6);
  vec2 s = vec2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
  vec2 o = n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * s;
  uvec2 on = uvec2(round(clamp(o * 0.5 + 0.5, 0.0, 1.0) * 510.0));
  int id = int(round(clamp(e.a, -1.0, 1.0) * 8191.0));
  uint w = on.x | (on.y << 9) | ((uint(id) & 0x3FFFu) << 18);
  return uvec4(x, y, z, w);
}
void main() {
  oLink = vec4(0.0);
  oColor = vec4(0.0);
  oND = vec4(0.0, 0.0, 1.0, 0.0);
  oEmit = vec4(0.0);
  sceneMain();
  oPacked = packScene(oColor, oND, oEmit);
}
#endif
`;

/** A scene program's fragment source for the packed scene (compiled with SCENE_PACKED defined): its
 *  main wrapped by SCENE_PACK_MAIN. */
export function packedScene(fs) {
  return fs + SCENE_PACK_MAIN;
}

/** The packed scene (SCENE_PACKED) unpacked into the scene's three textures, as the programs would
 *  have written them (UNPACK_COPY: only the colour and the normal/depth, the water's grab). */
export const UNPACK_FS = `
uniform highp usampler2D uPacked;
layout(location = 0) out vec4 oColor;
layout(location = 1) out vec4 oND;
#ifndef UNPACK_COPY
layout(location = 2) out vec4 oEmit;
#endif
void main() {
  uvec4 p = texelFetch(uPacked, ivec2(gl_FragCoord.xy), 0);
  vec2 rg = unpackHalf2x16(p.x);
  vec2 bd = unpackHalf2x16(p.y);
  vec2 o = vec2(uvec2(p.w, p.w >> 9) & 0x1FFu) / 510.0 * 2.0 - 1.0;
  vec3 n = vec3(o, 1.0 - abs(o.x) - abs(o.y));
  if (n.z < 0.0) n.xy = (1.0 - abs(n.yx)) * vec2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
  oColor = vec4(rg, bd.x, float(p.z >> 24) / 255.0);
  oND = vec4(normalize(n), bd.y);
#ifndef UNPACK_COPY
  vec3 q = vec3(uvec3(p.z, p.z >> 8, p.z >> 16) & 0xFFu) / 255.0;
  int id = int(p.w >> 18);
  id = (id ^ 0x2000) - 0x2000;
  oEmit = vec4(q / max(1.0 - q, 1.0 / 255.0), float(id) / 8191.0);
#endif
}`;

// --------------------------------------------------------------------------------------------
// Terrain

export const TERRAIN_VS = `
in vec3 aPos;
in vec3 aNormal;
out vec3 vWorld;
out vec3 vNormal;
invariant gl_Position;
void main() {
  vec3 w = aPos + vec3(uCopyX, 0.0, 0.0);
  vWorld = w;
  vNormal = aNormal;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

// The ground overlays (borders, grid, selection/hover/target frames) draw on the terrain chunk
// meshes; under water those meshes are the sea floor, so the marks sank below the water and only
// the faded ghost pass showed them, shifted down the screen from the ships and from picking (F7).
// This VS lifts a submerged vertex to the water surface (SEA = 0); land vertices are unchanged, and
// the overlay pass's polygonOffset keeps them in front of the terrain on land.
export const OVERLAY_VS = `
in vec3 aPos;
in vec3 aNormal;
out vec3 vWorld;
out vec3 vNormal;
void main() {
  vec3 w = aPos + vec3(uCopyX, 0.0, 0.0);
  w.y = max(w.y, 0.004);
  vWorld = w;
  vNormal = aNormal;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

export const TERRAIN_FS = `
in vec3 vWorld;
in vec3 vNormal;
uniform sampler2D uTerrain;
uniform sampler2D uDecal;
uniform sampler2D uOwner;
// The ground's materials (materials.js): rgb albedo, a height; and each layer's mean albedo.
uniform highp sampler2DArray uMat;
uniform vec3 uMatMean[16];
#ifdef CLIFF_FACE
// The ground's faces (the HD-2D map: MapHd2d.terrainDefines; world.js cliff, terrain.js): where
// the land meets its water, and where a hill's crown stands over its scarp, the mesh stands a sheer
// face (its normal level, 2 + its rim's height long), drawn from strips of rock (hd2d/art/
// gnd_face.png, tools/hd2d/cliffs.py: colour, and in alpha the turf lip that hangs over the rim,
// as a shade of the ground's own colour) laid down from the rim. uCliff: the strips' art pixels a
// plot (down a face, and along one that looks east or west), a strip's rows, and the art pixels a
// plot along a face that looks south or north (a whole number of strips over a wrapping map's
// width).
uniform sampler2D uCliffTex;
uniform vec3 uCliff;
#endif
#ifdef PIXEL_GROUND
// The ground drawn as pixel art (the HD-2D map: MapHd2d.terrainDefines; docs/HD2D.md §5g): each
// ground a tile of art (hd2d/art/gnd_*.png, tools/hd2d/ground.py) laid at the cards' density, an
// art pixel a texel, its texels sharp while they are larger than a screen pixel (the cards'
// filter), and its colours the art's own on open, level ground in full sun -- tinted by the light,
// not lit again, as the cards are. uPix: tiles a plot, east-west and north-south (fewer north-south:
// the view foreshortens the ground, and an art pixel should come out about square on the screen).
uniform vec2 uPix;
// This fragment's place in the tiles (its art pixel's centre while magnified), and what turns an
// art colour (linear) into the albedo that shows as it there (main).
vec2 gPixUv = vec2(0.0);
vec3 gArtK = vec3(1.0);
#endif
#if defined(CLIFF_FACE) || defined(PIXEL_GROUND)
uniform float uExposure;
// The light of open, level ground in full sun (main: lightAt's and shadowColour's terms there):
// art shown in it comes out of the pipeline as its own colours.
vec3 gFlat = vec3(1.0);
// (COMPOSITE_FS's filmic curve inverted, as the cards' shader has it.)
vec3 invFilmic(vec3 y) {
  y = clamp(y, 0.0, 0.96);
  vec3 a = 2.43 * y - 2.51;
  vec3 b = 0.59 * y - 0.03;
  vec3 c = 0.14 * y;
  return (-b - sqrt(max(b * b - 4.0 * a * c, 0.0))) / (2.0 * a);
}
#endif
${SCENE_OUT}
const int M_GRASS = ${MAT.GRASS}, M_STRAW = ${MAT.STRAW}, M_DIRT = ${MAT.DIRT}, M_SOIL = ${MAT.SOIL}, M_GRAIN = ${MAT.GRAIN},
  M_VEG = ${MAT.VEG}, M_NOISE = ${MAT.NOISE}, M_SAND = ${MAT.SAND}, M_LICHEN = ${MAT.LICHEN}, M_SNOW = ${MAT.SNOW},
  M_REEDS = ${MAT.REEDS}, M_ROCK = ${MAT.ROCK};

// Ground ids (world.js GROUND) and feature ids (FEAT).
const int G_VOID = 0, G_GRASS = 1, G_PLAINS = 2, G_DESERT = 3, G_TUNDRA = 4, G_SNOW = 5, G_MARSH = 6,
  G_BURNING = 7, G_BROKEN = 8, G_PERDITION = 9, G_SHALLOWS = 10, G_COAST = 11, G_OCEAN = 12;
const int F_NONE = 0, F_FOREST = 1, F_JUNGLE = 2, F_ANCIENT = 3, F_BURNT = 4, F_YOUNG = 5, F_ICE = 6,
  F_FLOOD = 7, F_OASIS = 8, F_SCRUB = 9, F_FLAMES = 10, F_VOLCANO = 11, F_OBSIDIAN = 12,
  F_BLIZZARD = 13, F_SOULS = 14, F_FALLOUT = 15;

#ifdef STANDIN_FLAT
// The stand-in ground (hd2d/config.js TERRAIN_STANDIN; the HD-2D map's ground, docs/HD2D.md §5b,
// once the full terrain's stand-in while that compiled): every value noise
// of the ground's painting stands at its mean, so
// the compiler folds the painting's masses, patches and drifts, the warp of the plots' blend and the
// road edge's wobble down to each ground's mean tones under its material's pixel art. (The light's
// cloud shadows, defined before this, keep theirs: the props take them too.) What the mean would
// draw wrongly -- a crack along a noise's middle, straight dunes -- is left out where it is drawn.
#define mnoise(m, f) 0.5
#define mfbm(m, f) 0.5
#define mstroke(m, f, s) 0.5
#define mdabs(m, f) 0.5
#endif

ivec4 plotAt(vec2 cell) {
  int w = int(uMapSize.x);
  int h = int(uMapSize.y);
  ivec2 c = ivec2(floor(cell));
  if (uWrapX > 0.5) c.x = ((c.x % w) + w) % w;
  if (c.x < 0 || c.x >= w || c.y < 0 || c.y >= h) return ivec4(0);
  return ivec4(texelFetch(uTerrain, c, 0) * 255.0 + 0.5);
}

// --- Materials. The map point's screen derivatives (dFdx/dFdy of m), set in main before any
// branch: every material tap passes them explicitly (textureGrad), so taps may sit in branches and
// the mipmaps fade the detail with the zoom. gBias: a broad noise (main) that tips which of a
// material's two scales shows. gH: the height of the material just painted (the relief the light
// picks out).
vec2 gDx = vec2(0.0), gDy = vec2(0.0);
float gBias = 0.0;
float gH = 0.0;
// Noises that several of the painting's branches take, worked out once a fragment in main (each
// only where a branch that takes it has weight) rather than once in each branch: every noise
// inlined is some 35 instructions more for Direct3D's compiler, whose time grows with the square
// of the shader's length (docs/R3D.md §11.1). gBig, gMid: the meadow's and the coast's broad masses
// (mfbm(m, 0.45), mnoise(m + 11, 1.6)); gDune: the desert's and the burning sands' dune phase;
// gN2, gN3, gN4, gN9: mnoise(m, 2), (m, 3), (m, 4), (m, 9), which the features' floors, the beach,
// the peaks' snow, the fields, the rock, the roads and the frontier take; gPool: the marsh's and
// the fields of perdition's pools (LEAN_POOL: the marsh's, 2.6 a plot; the fields' own were 2.4).
float gBig = 0.5, gMid = 0.5, gDune = 0.0, gN2 = 0.5, gN3 = 0.5, gN4 = 0.5, gN9 = 0.5, gPool = 0.5;
// Layer 'l' at about f tiles a plot -- a whole number of tiles over a wrapping map's width, so no
// seam -- shifted by 'off', mirrored east-west when 'mir' is -1 (still seamless).
vec4 matAt(vec2 m, int l, float f, vec2 off, float mir) {
  float fx = mix(f, max(1.0, floor(uMapSize.x * f + 0.5)) / uMapSize.x, wrapX());
  vec2 s = vec2(fx * mir, f);
  return textureGrad(uMat, vec3(m * s + off, float(l)), gDx * s, gDy * s);
}
// A material at two scales (f, and 1.37 f mirrored and shifted), each texel the taller of the two,
// the second raised or lowered by gBias: the detail stays crisp (not a washed-out average of two
// textures) and the tile's repeat is broken up.
vec4 matPair(vec2 m, int l, float f) {
#ifdef STANDIN_TAP1
  // (The stand-in: one scale.)
  return matAt(m, l, f, vec2(0.0), 1.0);
#else
  vec4 a = matAt(m, l, f, vec2(0.0), 1.0);
  vec4 b = matAt(m, l, f * 1.37, vec2(0.31, 0.57), -1.0);
  return mix(a, b, smoothstep(-0.08, 0.08, b.a - a.a + gBias));
#endif
}
// A material's albedo scaled to a broad colour: the tile's detail over the painted masses (their
// light and dark design and slow drifts stay), the tile's mean taken out.
vec3 matTint(vec4 t, int l, vec3 broadC) { return t.rgb * broadC / max(uMatMean[l], vec3(0.02)); }
// Only the value of a material's detail (its contrast scaled by k) over a broad colour: a related
// material lends its grain to a ground of another hue.
vec3 matShade(vec4 t, int l, vec3 broadC, float k) {
  return broadC * max(0.0, 1.0 + (lum(t.rgb) / max(lum(uMatMean[l]), 0.02) - 1.0) * k);
}
#ifdef PIXEL_GROUND
// The pixel-art ground's layers of its own, after the 3D renderer's (MapHd2d.extraMaterials): the
// utility tile (r, g: lobes a few art pixels across, two sets, which break an edge into the art's
// marks; b: a finer grain) and the three hell grounds.
const int M_PIX = ${Object.keys(MAT).length}, M_BURNING = M_PIX + 1, M_BROKEN = M_PIX + 2, M_PERDITION = M_PIX + 3;
// Layer 'l' at this fragment's art pixel (gPixUv: the same texel grid for every layer).
vec4 pixTile(int l) { return textureGrad(uMat, vec3(gPixUv, float(l)), gDx * uPix, gDy * uPix); }
// An art colour (as authored) as the albedo that shows as it on open ground in full sun.
vec3 artAlb(vec3 c) { return invFilmic(srgb(c)) * gArtK; }
// The value noise itself (the stand-in ground puts mnoise at its mean, above): the few broad
// fields the pixel ground takes -- where its plots' borders wander, its patches of tone.
float rnoise(vec2 m, float f) {
  vec3 l = mlattice(m, f);
  return pnoise(l.xy, vec2(l.z, 4096.0));
}
// Broad patches of tone over the open grounds (main): under 0.5 a step darker, over it lighter.
float gPatch = 0.5;
#endif

// A three-tone painted mass: broad, soft shapes of base and dark, the lighter tone where the
// broad shapes rise, then brush dabs at two sizes lightening or darkening the paint. Its only use,
// the coast's, is at the meadow's scale: its broad shapes are the meadow's (gBig, gMid, main);
// 'scale' sizes the dabs.
vec3 masses(vec2 m, vec3 dark, vec3 base, vec3 light, float scale) {
  float big = gBig;
  float mid = gMid;
  vec3 c = mix(base, dark, smoothstep(0.52, 0.8, big) * 0.6);
  c = mix(c, light, smoothstep(0.38, 0.78, big) * smoothstep(0.45, 0.8, mid) * 0.5);
  float d1 = mdabs(m, 2.4 * scale) - 0.5;
  float d2 = mdabs(m + 7.3, 6.5 * scale) - 0.5;
  float k = (d1 * 0.42 + d2 * 0.22) * uStylize * uDabs;
  c = k > 0.0 ? mix(c, light, k) : mix(c, dark, -k);
  return c;
}

// mfbm with its finest octave (mfbm3) or two (mfbm2) at their mean, 0.5: the same range and
// average, only the finest wobble gone. LEAN_FBM (the HD-2D mode's terrain) takes them for the
// broad masses and the parchment (FBM_BROAD: two octaves) and the pools and dunes (FBM_FINE: three);
// the hell grounds' crack line keeps all four (it is thin where the noise is steep: fewer octaves
// widened it into blobs).
float mfbm2(vec2 m, float f) { return (mnoise(m, f) * 0.5 + mnoise(m + 3.7, f * 2.0) * 0.25 + 0.09375) / 0.9375; }
float mfbm3(vec2 m, float f) { return (mnoise(m, f) * 0.5 + mnoise(m + 3.7, f * 2.0) * 0.25 + mnoise(m - 5.1, f * 4.0) * 0.125 + 0.03125) / 0.9375; }
#ifdef LEAN_FBM
#define FBM_BROAD mfbm2
#define FBM_FINE mfbm3
#else
#define FBM_BROAD mfbm
#define FBM_FINE mfbm
#endif

// Plots per pixel at this fragment, set in main before any branch (the ground's marks fade by it).
float gPpx = 0.0;
// How much of the paint filter the ground just painted is spared (its marks are the paint there).
float gKeep = 0.0;

// --- The open grounds' broad masses (their fine detail is a material, sampled over them). The
// strength of the stylised ground (gK: the dabs switch) and how much of a blend this ground holds
// (gMarkW: a ground holding only a sliver of a blend lays no flowers -- no muddy double layer).
float gMarkW = 1.0;
float gK() { return uStylize * min(uDabs / 1.6, 1.5); }
// Three tones by the broad shapes ('big') and a finer noise ('mid'): dark where the broad shapes
// rise highest, light on their shoulders where the finer one rises too.
vec3 mass3(vec3 dark, vec3 base, vec3 light, float big, float mid) {
  vec3 c = mix(base, dark, smoothstep(0.52, 0.8, big) * 0.6);
  return mix(c, light, smoothstep(0.38, 0.78, big) * smoothstep(0.45, 0.8, mid) * 0.5);
}
vec3 broad(vec2 m, vec3 dark, vec3 base, vec3 light, float scale, out float big) {
#ifdef LEAN_BROAD
  // Lean (the HD-2D mode's terrain: MapHd2d.terrainDefines): every open ground's broad shapes are
  // the meadow's (gBig, gMid: the same noises at 0.7-1.3 times their own size), worked out once a
  // fragment, not once a ground -- 5 noises a ground, some 1400 instructions in all.
  big = gBig;
  return mass3(dark, base, light, big, gMid);
#else
  big = mfbm(m, 0.45 * scale);
  return mass3(dark, base, light, big, mnoise(m + 11.0, 1.6 * scale));
#endif
}
vec3 drift(vec2 m, vec3 c, vec3 ca, vec3 cb, float a) {
  return mix(c, mix(cb, ca, smoothstep(0.3, 0.7, mnoise(m - 23.0, 0.7))), a * gK());
}
// How much of the meadow at this fragment is prairie rather than grassland (set in main).
float gDry = 0.0;
// The meadow's flowers: on a fine lattice (17 a plot) a few cells, in loose drifts, hold a fleck --
// white, butter yellow or a cool violet -- a pixel or two across at the gameplay zoom, gone before
// the flecks would shimmer. 'amt' scales how many. Periodic like mnoise.
vec3 flowers(vec2 m, vec3 c, float amt) {
  const float f = 17.0;
  float aa = gPpx * f;
  float k = amt * (1.0 - smoothstep(0.13, 0.24, aa)) * min(gK(), 1.0) * gMarkW;
  float drift = smoothstep(0.5, 0.78, mnoise(m + 19.0, 1.1));
  if (k * drift <= 0.0) return c;
  vec3 l = mlattice(m, f);
  float P = CELL_P(l.z);
  vec2 p = l.xy;
  vec2 cell = mod(floor(p), vec2(P, 4096.0));
  vec2 h = hash22(cell + 0.7);
  if (h.x > 0.15 * drift) return c;
  vec2 o = fract(p) - 0.27 - 0.46 * hash22(cell + 4.1);
  float r = 0.12 + 0.08 * h.y;
  float fl = 1.0 - smoothstep(r - aa * 0.5, r + aa * 0.5, length(o));
  float pk = hash12(cell + 8.3);
  vec3 fc = pk < 0.5 ? vec3(0.93, 0.92, 0.84) : pk < 0.8 ? vec3(0.95, 0.82, 0.34) : vec3(0.68, 0.60, 0.86);
  return mix(c, fc, fl * k);
}
// Dunes: crests across the map's diagonal, sinuous; dunes(phase) = (the lit back slope rising to the
// crest, the shadow dropping at once behind it), the crest's edge about two pixels wide. The phase
// runs a whole number of cycles over a wrapping map's width (no seam).
float dunePh(vec2 m) {
  float fx = mix(1.146, floor(uMapSize.x * 1.146 + 0.5) / uMapSize.x, wrapX());
  return m.x * fx + m.y * 1.432 + 1.432 * FBM_FINE(m, 0.8);
}
vec2 dunes(float ph) {
  float t = fract(ph - 0.25), e = 2.2 * gPpx;
  return vec2(smoothstep(0.25, 1.0, t) * (1.0 - smoothstep(1.0 - e, 1.0, t)),
              (1.0 - smoothstep(0.0, 0.3, t)) * smoothstep(0.0, e, t));
}
// mcells with the nearest cell's id (a hash of its wrapped cell, 0..1).
vec3 mcellsId(vec2 m, float f) {
  vec3 l = mlattice(m, f);
  float P = CELL_P(l.z);
  vec2 p = l.xy;
  vec2 i = floor(p);
  vec2 fr = fract(p);
  float d1 = 8.0, d2 = 8.0, id = 0.0;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 g = vec2(float(x), float(y));
      vec2 cell = mod(i + g, vec2(P, 4096.0));
      vec2 o = hash22(cell);
      float d = length(g + o - fr);
      if (d < d1) { d2 = d1; d1 = d; id = hash12(cell + 2.9); } else if (d < d2) { d2 = d; }
    }
  }
  return vec3(d1, d2, id);
}

// The hell grounds' marks, the same under all three, worked out once a fragment (main, where any
// hell ground has weight): scorch masses, a sparse smouldering network -- one low-frequency crack
// line (the small iso-rings came from a second high-frequency term, now dropped), live where the
// corruption runs deepest, with fissures in it -- its slow pulse and the sparks.
float gScorch = 0.0, gLive = 0.0, gCrack = 0.0, gFis = 0.0, gPulse = 0.0, gSpark = 0.0;
void hellMarks(vec2 m) {
  gScorch = smoothstep(0.5, 0.82, mstroke(m, 3.0, 4.0));
#ifdef LEAN_HELL
  // Lean (MapHd2d.terrainDefines): the live mask from one noise, the pulse's phase from the same
  // noise, no sparks (the mood pass lays its own glowing cracks over the hell grounds).
  float live = mnoise(m + 3.3, 0.5);
  gLive = smoothstep(0.42, 0.72, live);
#else
  gLive = smoothstep(0.42, 0.72, mfbm(m + 3.3, 0.5));
#endif
  float r1 = 1.0 - abs(mfbm(m + 7.7, 1.2) - 0.5) * 2.0;
  gCrack = smoothstep(0.93, 0.985, r1) * gLive;
  gFis = smoothstep(0.986, 0.998, r1) * gLive;
#ifdef LEAN_HELL
  gPulse = 0.72 + 0.28 * sin(uTime * 1.1 + live * 12.0);
  gSpark = 0.0;
#else
  gPulse = 0.72 + 0.28 * sin(uTime * 1.1 + mnoise(m, 0.7) * 9.0);
  gSpark = smoothstep(0.965, 0.99, mnoise(m, 14.0));
#endif
}

#ifdef PIXEL_GROUND
// The utility tile at this fragment (main).
vec4 gPu = vec4(0.5);

// An open ground's colour, the pixel-art ground's: its tile's art as it is (linear; main turns the
// painted ground into an albedo), a step darker or lighter in broad patches (gPatch) whose edges the
// tile's own height breaks into its marks. Each call passes a constant 'g' (as below).
vec3 groundAlbedo(int g, vec2 m, float h, inout vec3 emit) {
  gH = 0.5;
  // (The floor under the water: the face's fallen stone, seen through the shallows.)
  if (g == G_SHALLOWS || g == G_COAST) return vec3(0.115, 0.135, 0.14);
  if (g == G_OCEAN) return vec3(0.05, 0.065, 0.075);
  vec4 t;
  // (The patches' steps: a tone of shade and a tone of light, in each ground's own cast.)
  vec3 dk = vec3(0.84, 0.89, 0.85), lt = vec3(1.1, 1.08, 0.94);
  if (g == G_GRASS) {
    // Grassland and prairie are one turf in two palettes: each plot shows its own (gDry, main).
    float dry = gDry;
    t = dry < 0.004 ? pixTile(M_GRASS) : dry > 0.996 ? pixTile(M_STRAW) : mix(pixTile(M_GRASS), pixTile(M_STRAW), dry);
    dk = mix(dk, vec3(0.86, 0.84, 0.78), dry);
    lt = mix(lt, vec3(1.06, 1.05, 0.98), dry);
  } else if (g == G_DESERT) {
    t = pixTile(M_SAND);
    dk = vec3(0.88, 0.85, 0.8);
    lt = vec3(1.05, 1.04, 1.0);
  } else if (g == G_TUNDRA) {
    t = pixTile(M_LICHEN);
    dk = vec3(0.84, 0.86, 0.86);
    lt = vec3(1.08, 1.07, 1.0);
  } else if (g == G_SNOW) {
    t = pixTile(M_SNOW);
    dk = vec3(0.82, 0.88, 0.98);
    lt = vec3(1.0);
  } else if (g == G_MARSH) {
    t = pixTile(M_REEDS);
    dk = vec3(0.8, 0.84, 0.86);
  } else {
    if (g == G_BURNING) t = pixTile(M_BURNING);
    else if (g == G_BROKEN) t = pixTile(M_BROKEN);
    else t = pixTile(M_PERDITION);
    dk = vec3(0.78);
    lt = vec3(1.14, 1.06, 1.0);
  }
  gH = t.a;
  float pv = gPatch + (t.a - 0.5) * 0.3;
  return srgb(t.rgb) * (pv < 0.37 ? dk : pv > 0.62 ? lt : vec3(1.0));
}

// The floor a feature lays over the ground, the pixel-art ground's: the ground's own drawing in
// the feature's shade or cast (linear art colours, as groundAlbedo's).
vec3 featureFloor(int f, vec3 c, vec2 m, inout vec3 emit) {
  if (f == F_FOREST || f == F_YOUNG) return c * vec3(0.39, 0.54, 0.46);
  if (f == F_JUNGLE) return c * vec3(0.4, 0.6, 0.4);
  if (f == F_ANCIENT) return c * vec3(0.34, 0.58, 0.5);
  if (f == F_BURNT) return mix(vec3(lum(c)) * vec3(0.3, 0.27, 0.25), c * 0.4, 0.3);
  // Flood plains: fresh grass over the silt, in patches.
  if (f == F_FLOOD) {
    // The channel runs through patches of turf and silt, the desert showing through between.
    float green = smoothstep(0.3, 0.5, gPatch + 0.25 * (gPu.r - 0.5));
    vec3 silt = mix(c, srgb(pixTile(M_DIRT).rgb), 0.39 + 0.28 * gPu.b);
    return mix(silt, srgb(pixTile(M_GRASS).rgb), green);
  }
  if (f == F_SCRUB) return gPu.r > 0.62 ? c * vec3(0.68, 0.64, 0.5) : c;
  // Frozen sea: the snow's drawing in a pale blue, cut into floes by the utility tile's cracks.
  if (f == F_ICE) return mix(srgb(pixTile(M_SNOW).rgb) * vec3(0.88, 0.95, 1.0), vec3(0.07, 0.2, 0.38), gPu.a * 0.9);
  if (f == F_FLAMES) return c * vec3(0.2, 0.16, 0.15);
  if (f == F_OBSIDIAN) return vec3(0.012, 0.011, 0.018) + c * 0.05;
  if (f == F_SOULS) return mix(c, vec3(lum(c)) * vec3(0.9, 1.0, 1.05), 0.6) * 0.8;
  if (f == F_FALLOUT) return mix(c, vec3(lum(c)) * vec3(0.85, 1.0, 0.4), 0.5);
  return c;
}
#else
// An open ground's colour ('g' one of the open grounds, the coast or the ocean: main paints the
// unexplored ground, and each call passes a constant 'g', so it inlines only that ground's branch).
vec3 groundAlbedo(int g, vec2 m, float h, inout vec3 emit) {
  gH = 0.5;
#ifdef CLIFF_FACE
  // (Under a face the floor is the face's fallen stone, not a sandy shelf: darker and cooler, so
  // the shallows at its foot are water over rock.)
  if (g == G_SHALLOWS || g == G_COAST) return srgb(masses(m, vec3(0.45, 0.40, 0.30), vec3(0.62, 0.55, 0.40), vec3(0.72, 0.66, 0.50), 1.0) * vec3(0.5, 0.56, 0.64));
#else
  if (g == G_SHALLOWS || g == G_COAST) return srgb(masses(m, vec3(0.45, 0.40, 0.30), vec3(0.62, 0.55, 0.40), vec3(0.72, 0.66, 0.50), 1.0));
#endif
  if (g == G_OCEAN) return srgb(vec3(0.22, 0.26, 0.28));
  bool hell = g == G_BURNING || g == G_BROKEN || g == G_PERDITION;
  // Each open ground: its broad masses (c, procedural: the plot-scale design), then its material's
  // detail over them (materials.js, matTint), or for the hell grounds the value of a related
  // material's detail (matShade: their hue stays their own).
  float big;
  vec3 c;
  float dry = 0.0;
  float rimW = 0.0, poolW = 0.0, seam = 0.0;
  vec3 hot = vec3(1.0, 0.4, 0.1);
  if (g == G_GRASS) {
    // The meadow: grassland and prairie painted as one ground (main folds the prairie in), green
    // grass broken by golden dry grass. Where it lies golden: organic patches (about 1, 0.5 and 0.3
    // plots, the finest drawn out along the map's diagonal) that ignore the plot grid, the prairie's
    // share of the point (gDry) tipping the balance -- a grassland stays green (a rare golden fleck)
    // and a prairie golden (a rare green one), so the two read apart at a glance (they differ in
    // yield; the owner's call, 2026-11-01: they had been a tenth and three quarters golden, and
    // looked alike); the patches mix only where the two meet, and no broader noise than a plot, so
    // a whole region never flips. A plot's centre (about a fifth of a plot round it) is pinned to
    // its own ground, easing out to the rim, while the grid no longer shows in the grass.
    // A patch meets the green in a broad blend (about a quarter of a plot, as in the target), not a
    // cut: dry runs over a wide band of the noise and the two grasses interleave over its middle.
    float dn = mnoise(m + 61.0, 0.85) * 0.35 + mnoise(m - 27.0, 1.9) * 0.4 + mstroke(m + 13.0, 3.6, 2.5) * 0.25;
    float t = mix(0.92, 0.10, gDry);
    dry = smoothstep(t - 0.28, t + 0.28, dn);
    dry = mix(gDry, dry, smoothstep(0.06, 0.6, length(fract(m) - 0.5)));
    big = gBig;
    float mid = gMid, mot = mnoise(m + 5.0, 2.4);
    // Green: yellow-green with darker blue-green mottling at two sizes (the broad shapes and
    // half-plot blotches), drifting slowly between a yellower and a bluer green; as deep as the
    // target's (lighter read as astroturf).
    vec3 cg = mass3(vec3(0.18, 0.27, 0.17), vec3(0.27, 0.35, 0.22), vec3(0.35, 0.415, 0.24), big, mid);
    cg = mix(cg, vec3(0.17, 0.26, 0.17), smoothstep(0.55, 0.8, mot) * 0.42);
    vec3 dr = mix(vec3(0.20, 0.31, 0.21), vec3(0.33, 0.40, 0.20), smoothstep(0.3, 0.7, mnoise(m - 23.0, 0.7)));
    cg = mix(cg, dr * lum(cg) / max(lum(dr), 1e-4), 0.22 * gK()) * 0.85;
    // Golden: straw over ochre, combed by the wind into lighter and darker streaks; its shade an
    // olive ochre (not russet: the warm sun and the grade's saturation would turn that orange).
    vec3 cd = mass3(vec3(0.37, 0.30, 0.185), vec3(0.50, 0.42, 0.265), vec3(0.62, 0.54, 0.355), big, mid);
#ifndef LEAN_GOLD
    cd = mix(cd, vec3(0.38, 0.31, 0.185), smoothstep(0.55, 0.8, mstroke(m - 3.0, 5.0, 4.0)) * 0.5);
    cd = mix(cd, vec3(0.64, 0.56, 0.385), smoothstep(0.6, 0.85, mstroke(m + 9.0, 3.5, 5.0)) * 0.3);
#endif
    cd = mix(cd, vec3(0.43, 0.40, 0.255), smoothstep(0.55, 0.8, mot) * 0.4);
    // The sward's detail is baked (materials.js): tufts of upright blades on the green, long straw
    // combed along the wind on the golden, each over its masses. Where the meadow turns golden each
    // texel takes the taller of the two, the straw raised by how dry the point is, so a patch's edge
    // is blades of green standing through straw (the straw lowered by 0.15, else it takes over early:
    // the two swap in the middle of the blend, and none stands on its green side). Both meet
    // in an olive -- the green turning to it as it nears a patch, first in hue, then in value, the
    // straw at its edge -- so the hue passes through the olive between them, as the target's does
    // (the plot's centre keeps its own: dry is pinned there).
    vec4 tg = matPair(m, M_GRASS, 1.0);
    vec4 tw = matPair(m + 7.3, M_STRAW, 0.8);
    float k = smoothstep(-0.3, 0.3, tw.a - tg.a - 0.15 + (dry - 0.5) * 1.2) * smoothstep(0.08, 0.3, dry);
    const vec3 olive = vec3(0.37, 0.38, 0.19);
    float ho = smoothstep(0.05, 0.6, dry) * 0.9;
    vec3 cgE = mix(cg, olive * mix(lum(cg) / lum(olive), 1.0, ho), ho);
    vec3 cdE = mix(cd, olive, (1.0 - smoothstep(0.45, 0.9, dry)) * 0.8);
    c = mix(matTint(tg, M_GRASS, cgE), matTint(tw, M_STRAW, cdE), k);
    gH = mix(tg.a, tw.a, k);
  } else if (g == G_DESERT) {
    // Desert: pale sand cut by sinuous dune crests -- the back slope brightening to the crest, a cool
    // rose shadow behind it (the sun is from the south-west) -- with broader ripples on the lit back
    // slopes (not the slip faces) over the sand's own grain and fine ripples.
    c = broad(m, vec3(0.58, 0.46, 0.32), vec3(0.71, 0.59, 0.42), vec3(0.82, 0.72, 0.55), 0.8, big);
    c = drift(m, c, vec3(0.78, 0.68, 0.50), vec3(0.60, 0.48, 0.40), 0.15);
    float ph = gDune;
    vec2 dn = dunes(ph);
    c *= 0.91 + 0.12 * dn.x;
    c = mix(c, vec3(0.58, 0.46, 0.40), 0.35 * dn.y);
    float rs = fract(ph * 6.0), er = 13.2 * gPpx;
    float band = smoothstep(0.5, 0.5 + er, rs) * (1.0 - smoothstep(0.75, 0.75 + er, rs));
    band *= smoothstep(0.25, 0.3, fract(ph - 0.25)) * (1.0 - smoothstep(0.12, 0.2, 11.0 * gPpx));
    c *= 1.0 + 0.07 * band;
    vec4 ts = matPair(m, M_SAND, 1.0);
    c = matTint(ts, M_SAND, c);
    gH = ts.a * 0.8 + band * 0.2;
  } else if (g == G_TUNDRA) {
    // Tundra: lichen and moss mottling in round clumps -- moss, rust dwarf shrub, pale lichen, slate --
    // all near one value; late snow only in the hollows, between the clumps.
    c = broad(m, vec3(0.33, 0.35, 0.30), vec3(0.45, 0.46, 0.38), vec3(0.58, 0.57, 0.48), 1.2, big);
    c = drift(m, c, vec3(0.41, 0.45, 0.36), vec3(0.49, 0.42, 0.33), 0.15);
    vec4 tl = matPair(m, M_LICHEN, 0.75);
    c = mix(c, matTint(tl, M_LICHEN, c), 0.75);
    c = mix(c, vec3(0.80, 0.84, 0.88), smoothstep(0.55, 0.75, big) * (1.0 - smoothstep(0.25, 0.45, tl.a)) * 0.7);
    gH = tl.a;
  } else if (g == G_SNOW) {
    // Snow: carved by the wind -- blue and lilac shadow streaks on warm white, laid along the same
    // wind as the golden grass's, so it runs on across a border.
    c = broad(m, vec3(0.70, 0.76, 0.84), vec3(0.85, 0.88, 0.92), vec3(0.95, 0.96, 0.97), 0.7, big);
    vec4 tn = matPair(m, M_SNOW, 0.7);
    c = matTint(tn, M_SNOW, c);
    gH = tn.a;
  } else if (g == G_MARSH) {
    c = broad(m, vec3(0.20, 0.24, 0.17), vec3(0.29, 0.34, 0.21), vec3(0.40, 0.42, 0.26), 1.3, big);
    // Shallow pools among the reeds, catching the sky; a darker muddy rim around each.
#ifdef LEAN_POOL
    float pn = gPool;
#else
    float pn = FBM_FINE(m + 7.0, 2.6) + 0.03;
#endif
    rimW = smoothstep(0.56, 0.62, pn) * (1.0 - smoothstep(0.62, 0.66, pn));
    poolW = smoothstep(0.63, 0.67, pn);
    // Reed beds: stiff upright blades in straw-olive, dark sedge, bronze and green over wet peat
    // (none in the water), darker and browner than grass.
    vec4 tr = matPair(m, M_REEDS, 0.9);
    c = mix(matTint(tr, M_REEDS, c), c, max(poolW, 0.2));
    gH = mix(tr.a, 0.3, poolW);
  } else if (g == G_BURNING) {
    // Corrupted ground, each hell terrain its own material (F3). Burning sands: the desert's hell
    // twin -- the same dunes, lower, with char-dark lee shadows -- in the sand's grain, darkened.
    c = broad(m, vec3(0.26, 0.15, 0.09), vec3(0.40, 0.25, 0.16), vec3(0.56, 0.38, 0.22), 0.9, big);
    vec2 dn = dunes(gDune);
    c *= 0.94 + 0.08 * dn.x;
    c = mix(c, vec3(0.24, 0.14, 0.10), 0.15 * dn.y);
    vec4 ts = matPair(m, M_SAND, 1.0);
    c = matShade(ts, M_SAND, c, 1.8);
    gH = ts.a;
    hot = vec3(1.0, 0.42, 0.10);
  } else if (g == G_BROKEN) {
    // Broken lands: grey basalt cut into plates by cell edges (the F_ICE idiom), dark seams between
    // them; each plate its own tone, the rock's facets and cracks in it (shifted per plate).
    c = broad(m, vec3(0.20, 0.18, 0.18), vec3(0.30, 0.27, 0.26), vec3(0.42, 0.39, 0.37), 1.1, big);
#ifdef STANDIN_FLAT
    vec3 cl = vec3(0.0, 1.0, 0.5);
#else
    vec3 cl = mcellsId(m, 3.2);
#endif
    c *= 0.9 + 0.2 * cl.z;
    seam = 1.0 - smoothstep(0.015, 0.06, cl.y - cl.x);
    vec4 tk = matPair(m + cl.z * 3.7, M_ROCK, 1.1);
    c = matShade(tk, M_ROCK, c, 1.3);
    gH = tk.a * (1.0 - seam);
    hot = vec3(1.0, 0.36, 0.08);
  } else {
    // Fields of perdition: wine-red with dark festering pools (the marsh pool/rim idiom), the ground
    // between them clotted in round lumps (the tundra's clumps, in its own red).
    c = broad(m, vec3(0.22, 0.10, 0.13), vec3(0.34, 0.15, 0.19), vec3(0.48, 0.24, 0.27), 1.2, big);
#ifdef LEAN_POOL
    float pn = gPool;
#else
    float pn = FBM_FINE(m + 7.0, 2.4) + 0.03;
#endif
    rimW = smoothstep(0.56, 0.62, pn) * (1.0 - smoothstep(0.62, 0.66, pn));
    poolW = smoothstep(0.63, 0.67, pn);
    vec4 tl = matPair(m, M_LICHEN, 1.1);
    c = mix(matShade(tl, M_LICHEN, c, 2.0), c, poolW);
    gH = mix(tl.a, 0.2, poolW);
    hot = vec3(0.95, 0.18, 0.12);
  }
  // The meadow spares more of the paint filter: its blades and flowers are finer than the filter's
  // radius, which would smear them back into a smooth wash.
  gKeep = (g == G_GRASS ? 0.8 : 0.5) * min(gK(), 1.0);
  if (g == G_GRASS) return srgb(flowers(m, c, 1.0 - dry * 0.7));
  if (g == G_MARSH) {
    c = mix(c, c * 0.7, rimW);
    // The pools are peaty, darker and greener than open water (marsh is land), with a faint
    // drifting sheen of the sky.
#ifdef LEAN_SHEEN
    float sheen = 0.3;
#else
    float sheen = smoothstep(0.35, 0.8, mstroke(m + vec2(uTime * 0.02, 0.0), 5.0, 4.0));
#endif
    vec3 water = mix(vec3(0.15, 0.23, 0.24), vec3(0.34, 0.40, 0.42), sheen * 0.3);
    return srgb(mix(c, water, poolW * 0.85));
  }
  if (!hell) return srgb(c);
  // The hell grounds: mid-value bases so daylight and the marks register; a sparse smouldering crack
  // line (not iso-line rings); brightest where the corruption runs deepest; a slow pulse; anchored.
  c = mix(c, c * 0.5, seam * 0.8);
  c = mix(c, c * 0.6, rimW);
  c = mix(c, vec3(0.10, 0.03, 0.05), poolW * 0.8);
  // Blight: scorch masses keep the dark contrast without a uniformly low base.
  c = mix(c, c * 0.6, gScorch * 0.4);
  c = mix(c, vec3(0.04, 0.02, 0.02), gCrack * 0.6);
  emit += srgb(hot) * gFis * gPulse * 1.1;
  c += srgb(hot) * gCrack * 0.03;
  emit += srgb(hot) * gSpark * gLive * 0.22;
  return srgb(c);
}

// The floor a feature lays over the ground (forest litter, ice, flood silt, ...).
vec3 featureFloor(int f, vec3 c, vec2 m, inout vec3 emit) {
#ifdef LEAN_SHARE
  if (f == F_FOREST || f == F_YOUNG) return mix(c, srgb(mix(vec3(0.17, 0.20, 0.12), vec3(0.30, 0.25, 0.16), gN4)), 0.6);
#else
  if (f == F_FOREST || f == F_YOUNG) return mix(c, srgb(mix(vec3(0.17, 0.20, 0.12), vec3(0.30, 0.25, 0.16), mnoise(m, 5.0))), 0.6);
#endif
  if (f == F_JUNGLE) return mix(c, srgb(vec3(0.12, 0.22, 0.12)), 0.6);
  if (f == F_ANCIENT) return mix(c, srgb(mix(vec3(0.09, 0.20, 0.17), vec3(0.18, 0.32, 0.24), gN3)), 0.7);
  if (f == F_BURNT) {
    float ember = smoothstep(0.86, 0.95, mnoise(m, 11.0));
    emit += srgb(vec3(0.9, 0.3, 0.05)) * ember * (0.6 + 0.4 * sin(uTime * 2.0 + m.x * 7.0));
    return mix(c, srgb(mix(vec3(0.10, 0.09, 0.08), vec3(0.24, 0.21, 0.19), gN4)), 0.75);
  }
  if (f == F_FLOOD) {
    // Fertile river land, not dry desert scrub (F13): broken patches of fresh green over the silt,
    // vivid where present (about half the tile) with sandy gaps between, and thin dark damp streaks
    // -- no pale silt wash pulling the whole tile back to khaki.
#ifdef LEAN_SHARE
    vec3 green = srgb(mix(vec3(0.30, 0.46, 0.17), vec3(0.42, 0.54, 0.22), gN4));
#else
    vec3 green = srgb(mix(vec3(0.30, 0.46, 0.17), vec3(0.42, 0.54, 0.22), mnoise(m + 5.0, 4.0)));
#endif
    float grow = smoothstep(0.36, 0.56, mnoise(m, 2.6));
    vec3 col = mix(c, green, grow * 0.92);
    float streak = smoothstep(0.6, 0.82, mstroke(m, 6.0, 5.0));
    col = mix(col, srgb(vec3(0.20, 0.25, 0.14)), streak * 0.3);
    return col;
  }
  if (f == F_SCRUB) return mix(c, srgb(vec3(0.55, 0.48, 0.30)), smoothstep(0.6, 0.8, gN9) * 0.5);
  if (f == F_ICE) {
#ifdef STANDIN_FLAT
    // The stand-in ground has no cell noise: cracks from two wavering families of lines (a few
    // instructions), so the floes still read.
    vec2 q = m * 1.7;
    float ca = abs(fract(q.x + 0.3 * sin(q.y * 1.9)) - 0.5);
    float cb = abs(fract(q.y + 0.3 * sin(q.x * 1.4 + 1.3)) - 0.5);
    vec2 cl = vec2(0.0, 0.5 - max(ca, cb));
#else
    vec2 cl = mcells(m, 1.8);
#endif
    // Frozen sea (polar ice, and Sea Ice: the Illians' Frozen Passage): a pale blue sheet, bluer
    // than snow land, cut into floes by darker blue cracks.
    float crack = 1.0 - smoothstep(0.012, 0.06, cl.y - cl.x);
    return srgb(mix(mix(vec3(0.58, 0.74, 0.87), vec3(0.78, 0.87, 0.95), gN2), vec3(0.20, 0.34, 0.50), crack * 0.85));
  }
  if (f == F_FLAMES) {
    // Burning land: charred ground with embers glowing in it (the flames themselves are props),
    // not pools of light.
    float fl = smoothstep(0.78, 0.95, mnoise(m + vec2(0.0, uTime * 0.25), 7.0)) * smoothstep(0.35, 0.7, mnoise(m - 4.0, 1.3));
    emit += srgb(vec3(1.0, 0.42, 0.1)) * fl * 0.7;
    return mix(c, srgb(vec3(0.1, 0.07, 0.06)), 0.7);
  }
  if (f == F_OBSIDIAN) return mix(c, srgb(vec3(0.07, 0.06, 0.09)), 0.85);
  if (f == F_SOULS) {
    // Tormented souls: a faint, cold shimmer in grey ground (the wisps rising are particles).
    emit += srgb(vec3(0.35, 0.7, 0.55)) * smoothstep(0.88, 0.98, mnoise(m + uTime * 0.05, 6.0)) * 0.22;
    return mix(c, srgb(vec3(0.20, 0.22, 0.24)), 0.5);
  }
  if (f == F_FALLOUT) return mix(c, srgb(vec3(0.35, 0.40, 0.18)), 0.45);
  return c;
}
#endif

// Bump from a height field given per pixel (derivative bump mapping, Mikkelsen 2010): the brush
// strokes' impasto catching the light. The field is world-anchored; only its derivatives are taken
// on screen, so it does not swim. bumpD takes the derivatives already taken, where every pixel of
// the quad still runs (main).
vec3 bumpD(vec3 n, vec3 dpdx, vec3 dpdy, float dhdx, float dhdy, float k) {
  vec3 r1 = cross(dpdy, n), r2 = cross(n, dpdx);
  float det = dot(dpdx, r1);
  vec3 grad = sign(det) * (dhdx * r1 + dhdy * r2);
  // Where the surface's derivatives came out zero, there is nothing to normalise: the pixel goes
  // unbumped, not NaN. Direct3D 11 gives zero ones along the deep floor's contour though main takes
  // them before its return (its compiler, FXC, may move them past it); a NaN fails the test too.
  vec3 b = abs(det) * n - k * grad;
  float l2 = dot(b, b);
  return l2 > 1e-24 ? b * inversesqrt(l2) : n;
}

// The summed weight of the plots of one kind (ground or feature) among the four.
#ifdef PIXEL_GROUND
// The four plots' weights cut hard: the nearest plot's ground holds an art pixel, so each plot
// shows its own ground right up to its edge.
vec4 ownPlot(vec4 w) {
  w = pow(w / max(max(w.x, w.y), max(w.z, w.w)), vec4(14.0));
  return w / dot(w, vec4(1.0));
}
#endif
float kindW(int kind, ivec4 kinds, vec4 w) { return dot(vec4(equal(kinds, ivec4(kind))), w); }

// Ground 'g' (a constant: see main) painted with its weight wk: its colour, the paint filter's keep
// mask, its relief and its glow added in.
void paintGround(int g, float wk, vec2 m, float h, inout vec3 alb, inout float keepG, inout float hG, inout vec3 emit) {
  if (wk < 0.004) return;
  vec3 e = vec3(0.0);
  gKeep = 0.0;
  gMarkW = smoothstep(0.08, 0.2, wk);
  alb += groundAlbedo(g, m, h, e) * wk;
  keepG += gKeep * wk;
  hG += gH * wk;
  emit += e * wk;
}

// Whether feature 'f' lays a floor of its own (featureFloor).
bool hasFloor(int f) { return f >= F_FOREST && f <= F_FALLOUT && f != F_OASIS && f != F_VOLCANO && f != F_BLIZZARD; }

// Feature 'f''s floor over the ground's colour 'alb', with its weight wk, added in.
void paintFeature(int f, float wk, vec3 alb, vec2 m, inout vec3 fa, inout vec3 emit) {
  if (wk <= 0.0) return;
  vec3 e = vec3(0.0);
  fa += featureFloor(f, alb, m, e) * wk;
  emit += e * wk;
}

#ifdef WORLD_EDGE
// --- The edges of the world (docs/R3D.md §9; the HD-2D map). The world is flat: past its south
// edge, which the camera looks at from outside, the sea pours down the face of the world; past its
// north edge, the horizon, a rim of pack ice runs to a wall of ice under a night sky. Both stand on
// upright planes found along the sight line, so they keep the view's perspective. Colours are the
// display's (main turns them into the scene's light).
// Turned (docs/HD2D.md, "Turning the view"), the edges keep their places on the map: the south's
// brink is then looked over from inside (worldBrink), and the north's ice from its side or from
// beyond (worldIce), where the wall would stand before the map.
// uEdgeGlow: the Armageddon counter, 0..1 (the fire under the world).
uniform float uEdgeGlow;

// Noise at about fx cells a plot along the edge (x: the game's column; periodic over a wrapping
// map) by v.
float edgeNoise(float x, float fx, float v) {
  float P = uAlong.w > 0.5 ? max(1.0, floor(uAlong.z * fx + 0.5)) : 4096.0;
  return pnoiseA(vec2(x * (uAlong.w > 0.5 ? P / uAlong.z : fx), v), vec2(P, 4096.0));
}

// The south face, d plots below the sea at x.
vec3 worldFace(float x, float d) {
  float t = uTime;
  // How much sea there is to fall: none under a plot of land on the edge row.
  float xw = x - 0.5;
  float w0 = plotAt(vec2(floor(xw), 0.0)).r >= G_SHALLOWS ? 1.0 : 0.0;
  float w1 = plotAt(vec2(floor(xw) + 1.0, 0.0)).r >= G_SHALLOWS ? 1.0 : 0.0;
  float sea = mix(w0, w1, smoothstep(0.35, 0.65, fract(xw)));
  // The rock: beds that dip and swell, a dark joint under each, ledges catching the light.
  float bend = (edgeNoise(x, 0.21, 3.0) - 0.5) * 1.6 + (edgeNoise(x, 0.9, 7.0) - 0.5) * 0.35;
  float bed = d * 1.05 + bend + (edgeNoise(x, 0.5, d * 0.8 + 13.0) - 0.5) * 0.9;
  float k = floor(bed), f = fract(bed);
  float tone = hash12(vec2(k, 17.0));
  float grit = edgeNoise(x, 5.0, d * 7.0);
  float cleft = smoothstep(0.55, 0.8, edgeNoise(x, 2.3, d * 0.6 + 11.0));
  vec3 rock = mix(vec3(0.33, 0.25, 0.27), vec3(0.55, 0.42, 0.34), tone);
  rock *= 0.72 + 0.4 * grit;
  rock *= mix(0.68, 1.0, smoothstep(0.0, 0.05 + 0.4 * grit, f)) * (1.0 + 0.3 * smoothstep(0.7, 1.0, f) * grit);
  rock *= 1.0 - 0.45 * cleft;
  // The falls: broad sheets with gaps between them that widen as they drop, in threads that run
  // faster and whiter the further they have fallen.
  float gap = edgeNoise(x, 0.55, 23.0) * 0.6 + edgeNoise(x, 1.7, 29.0) * 0.4;
  float sheet = smoothstep(0.24 + 0.04 * d, 0.36 + 0.04 * d, gap + (1.0 - smoothstep(0.0, 0.5, d)) * 0.4) * sea;
  float run = sqrt(d + 0.15) * 2.6 - t * 1.5;
  float thread = edgeNoise(x, 7.0, run * 0.55) * 0.55 + edgeNoise(x, 15.0, run * 1.1 + 5.0) * 0.45;
  vec3 water = mix(vec3(0.10, 0.36, 0.56), vec3(0.30, 0.66, 0.78), smoothstep(0.28, 0.58, thread));
  water = mix(water, vec3(0.90, 0.97, 0.99), smoothstep(0.56, 0.74, thread + 0.03 * d));
  // (Its lip: the clear sea bending over, then a line of white where it breaks.)
  float lip = edgeNoise(x, 3.0, t * 0.6) * 0.14;
  water = mix(vec3(0.13, 0.47, 0.64), water, smoothstep(0.02, 0.2 + lip, d));
  water = mix(water, vec3(0.95, 0.99, 1.0), 0.75 * smoothstep(0.05, 0.1 + lip, d) * (1.0 - smoothstep(0.12 + lip, 0.42 + lip, d)));
  vec3 c = mix(rock, water, sheet * 0.95);
  // Down into the dark: the light goes, spray drifts up, and the deep glows red.
  float deep = smoothstep(0.6, 6.5, d);
  c = mix(c, vec3(0.09, 0.07, 0.15), deep * 0.93);
  float spray = edgeNoise(x, 0.7, d * 0.55 + t * 0.10) * 0.6 + edgeNoise(x, 1.6, d * 1.2 + t * 0.17) * 0.4;
  float bank = smoothstep(1.6, 4.2, d) * (1.0 - smoothstep(5.0, 9.0, d));
  c = mix(c, vec3(0.50, 0.50, 0.64), bank * smoothstep(0.36, 0.72, spray) * 0.62);
  float ember = smoothstep(0.32, 0.8, edgeNoise(x, 0.33, d * 0.28 - t * 0.05) * 0.65 + spray * 0.35);
  c += vec3(0.80, 0.20, 0.06) * smoothstep(3.0, 7.0, d) * (1.0 - 0.6 * smoothstep(8.0, 16.0, d)) * (0.08 + 0.42 * uEdgeGlow) * (0.12 + ember);
  return c;
}

// The north: r the sight line from the eye through a point whose sea-level map point is m.
vec3 worldRim(vec2 m, vec3 ray, vec3 eye) {
  float t = uTime;
  const float WALL = 1.25;
  float past = m.y - uMapSize.y;
  // Where the sight line passes the wall's plane (it falls behind the wall's foot: above the foot).
  float s = (uMapSize.y + WALL + eye.z) / max(-ray.z, 1e-3);
  float x = eye.x - uCopyX + ray.x * s, y = eye.y + ray.y * s;
  float crag = edgeNoise(x, 0.45, 41.0) * 0.9 + edgeNoise(x, 1.4, 43.0) * 0.45 + edgeNoise(x, 4.2, 47.0) * 0.14;
  float top = 0.55 + crag;
  if (past < WALL) {
    // The pack: floes with dark leads between them, closing up toward the wall.
    vec2 p = vec2(m.x, past);
    float a = edgeNoise(p.x, 1.1, p.y * 1.9 + 51.0) * 0.6 + edgeNoise(p.x, 2.9, p.y * 4.6 + 57.0) * 0.4;
    float lead = 1.0 - smoothstep(0.015, 0.05, abs(a - 0.5) * (0.4 + past));
    float floe = smoothstep(0.40, 0.46, a + past * 0.35);
    vec3 ice = mix(vec3(0.70, 0.83, 0.92), vec3(0.95, 0.98, 1.0), smoothstep(0.35, 0.7, edgeNoise(p.x, 5.0, p.y * 8.0)));
    vec3 sea = vec3(0.10, 0.26, 0.42);
    vec3 c = mix(sea, ice, floe * (1.0 - 0.45 * lead));
    return c * mix(1.0, 0.72, smoothstep(WALL - 0.45, WALL, past));
  }
  if (y < top) {
    // The wall: fluted blue ice under a snow cap, darker and bluer toward its foot.
    float h = y / top;
    float flute = edgeNoise(x, 2.2, y * 0.5 + 61.0) * 0.55 + edgeNoise(x, 6.0, y * 0.9 + 67.0) * 0.45;
    vec3 c = mix(vec3(0.22, 0.42, 0.66), vec3(0.62, 0.82, 0.93), smoothstep(0.3, 0.68, flute + (h - 0.5) * 0.35));
    float band = abs(fract(y * 3.1 + edgeNoise(x, 0.6, 71.0) * 1.5) - 0.5);
    c *= 0.95 + 0.05 * smoothstep(0.02, 0.2, band);
    float cap = smoothstep(top - 0.17 - 0.12 * edgeNoise(x, 5.0, 73.0), top - 0.08, y);
    c = mix(c, vec3(0.96, 0.98, 1.0), cap);
    return mix(c, vec3(0.80, 0.90, 0.96), (1.0 - smoothstep(0.0, 0.22, y)) * 0.7);
  }
  // The sky: a cold glow behind the wall into night, stars, and the aurora's curtains.
  float up = y - top * 0.6;
  vec3 c = mix(vec3(0.30, 0.52, 0.64), vec3(0.10, 0.15, 0.33), smoothstep(0.0, 2.6, up));
  c = mix(c, vec3(0.045, 0.05, 0.15), smoothstep(2.0, 8.0, up));
  // (Far ranges of ice, two silhouettes.)
  float r1 = top + 0.25 + edgeNoise(x, 0.31, 83.0) * 1.1 + edgeNoise(x, 1.1, 89.0) * 0.3;
  c = mix(c, vec3(0.27, 0.42, 0.58), (1.0 - smoothstep(r1 - 0.03, r1 + 0.03, y)) * 0.8);
  vec2 sc = vec2(x, y) * 3.0;
  float star = hash12(floor(sc));
  vec2 so = fract(sc) - 0.5 - (vec2(hash12(floor(sc) + 7.0), hash12(floor(sc) + 19.0)) - 0.5) * 0.7;
  c += vec3(0.8, 0.88, 1.0) * step(0.86, star) * (1.0 - smoothstep(0.03, 0.09, length(so))) * smoothstep(1.4, 4.0, up) * step(r1, y);
  for (int i = 0; i < 2; i++) {
    float fi = float(i);
    float foot = 2.1 + 1.7 * fi + (edgeNoise(x, 0.17, t * 0.03 + 91.0 + 9.0 * fi) - 0.5) * 2.8 + (edgeNoise(x, 0.7, t * 0.06 + 97.0) - 0.5) * 0.6;
    float a = y - foot;
    float rays = 0.45 + 0.75 * edgeNoise(x, 3.4, t * 0.12 + 5.0 * fi + a * 0.12);
    float lit = smoothstep(-0.12, 0.16, a) * exp(-max(a, 0.0) * 0.75) * rays;
    lit *= smoothstep(0.3, 0.6, edgeNoise(x, 0.13, t * 0.02 + 101.0 + 7.0 * fi));
    c += mix(vec3(0.16, 0.85, 0.55), vec3(0.48, 0.28, 0.80), smoothstep(0.2, 2.2, a)) * lit * 0.75;
  }
  return c;
}

// The south from inside: over the brink into the deep, d plots past the edge at column x. The face
// itself is out of sight below. b: the same on the mist's level, far under the sea.
vec3 worldBrink(float x, float d, vec2 b) {
  float t = uTime;
  float fray = edgeNoise(x, 3.0, t * 0.6) * 0.6 + edgeNoise(x, 9.0, t * 0.9 + 5.0) * 0.4;
  float spray = edgeNoise(b.x, 0.35, b.y * 0.35 + t * 0.05) * 0.6 + edgeNoise(b.x, 1.1, b.y * 1.1 - t * 0.08) * 0.4;
  vec3 c = mix(vec3(0.07, 0.06, 0.13), vec3(0.30, 0.29, 0.42), smoothstep(0.3, 0.85, spray) * 0.6);
  float ember = smoothstep(0.4, 0.95, edgeNoise(b.x, 0.25, b.y * 0.25 - t * 0.03) * 0.65 + spray * 0.35);
  c += vec3(0.80, 0.20, 0.06) * (0.06 + 0.26 * uEdgeGlow) * (0.05 + ember);
  // The spray that stands over the falls, then the sea's lip: clear water bending over, breaking.
  c = mix(c, vec3(0.62, 0.72, 0.82), (1.0 - smoothstep(0.1, 1.3 + fray, d)) * (0.35 + 0.45 * fray));
  c = mix(vec3(0.95, 0.99, 1.0), c, smoothstep(0.16 + 0.12 * fray, 0.24 + 0.4 * fray, d));
  return mix(vec3(0.13, 0.47, 0.64), c, smoothstep(0.04, 0.13, d));
}

// The north's ice from its side or from beyond, d plots past the edge at column x: the pack closing
// up into a sheet, then night and the aurora's light in the mist.
vec3 worldIce(float x, float d) {
  float t = uTime;
  float a = edgeNoise(x, 1.1, d * 1.9 + 51.0) * 0.6 + edgeNoise(x, 2.9, d * 4.6 + 57.0) * 0.4;
  float lead = 1.0 - smoothstep(0.015, 0.05, abs(a - 0.5) * (0.4 + d));
  float floe = smoothstep(0.40, 0.46, a + d * 0.35);
  vec3 c = mix(vec3(0.70, 0.83, 0.92), vec3(0.95, 0.98, 1.0), smoothstep(0.35, 0.7, edgeNoise(x, 5.0, d * 8.0)));
  c = mix(vec3(0.10, 0.26, 0.42), c, floe * (1.0 - 0.45 * lead));
  float ragged = edgeNoise(x, 0.45, 41.0) * 0.9 + edgeNoise(x, 1.4, d * 0.8 + 43.0) * 0.6;
  // (The sheet's broken rim, and its blue shade.)
  c = mix(c, vec3(0.30, 0.52, 0.72), smoothstep(1.1 + ragged, 1.5 + ragged, d));
  float drift = edgeNoise(x, 0.3, d * 0.3 + t * 0.03 + 7.0) * 0.6 + edgeNoise(x, 0.9, d * 0.9 - t * 0.05) * 0.4;
  vec3 night = mix(vec3(0.07, 0.09, 0.22), vec3(0.28, 0.40, 0.56), smoothstep(0.4, 0.75, drift) * 0.6);
  float lit = smoothstep(0.5, 0.75, edgeNoise(x, 0.17, d * 0.22 + t * 0.03 + 91.0));
  night += mix(vec3(0.16, 0.85, 0.55), vec3(0.48, 0.28, 0.80), smoothstep(4.0, 9.0, d)) * lit * 0.28;
  return mix(c, night, smoothstep(1.4 + ragged, 2.6 + ragged, d));
}

// The world's edge at the ground point wp (m: pastEdge's) in the scene's light, the unexplored's
// cloud over it by what is known of the edge row there.
vec3 worldEdge(vec3 wp, vec2 m) {
  vec3 ray = wp - uEye;
  vec3 c;
  m.x -= uCopyX;
  bool south = gameRow(m) < 0.0;
  float d = south ? -gameRow(m) : gameRow(m) - gameRows();
  if (uFace < 0.5 && south) {
    float s = -uEye.z / min(ray.z, -1e-3);
    m.x = uEye.x - uCopyX + ray.x * s;
    c = worldFace(m.x, clamp(-(uEye.y + ray.y * s), 0.0, 40.0));
  } else if (uFace < 0.5) {
    c = worldRim(m, ray, uEye);
  } else if (south) {
    // (Where the sight line meets the mist, 7 plots under the sea.)
    vec3 q = wp + ray * ((wp.y + 7.0) / max(-ray.y, 0.01));
    vec2 b = vec2(q.x - uCopyX, -q.z);
    c = worldBrink(gameCol(m), d, vec2(gameCol(b), -gameRow(b)));
  } else {
    c = worldIce(gameCol(m), d);
  }
  c = invFilmic(srgb(clamp(c, 0.0, 1.0))) / uExposure;
  // The edge row's point beside m, and the way along the edge.
  vec2 row = sideways() ? vec2(clamp(m.x, 0.5, uMapSize.x - 0.5), m.y) : vec2(m.x, clamp(m.y, 0.5, uMapSize.y - 0.5));
  vec2 along = sideways() ? vec2(0.0, 1.0) : vec2(1.0, 0.0);
  // (All known within reach of the bank's lobes: no cloud.)
  if (min(cloudKnown(row, true), min(cloudKnown(row - along * 0.6, true), cloudKnown(row + along * 0.6, true))) >= 0.97) return c;
  vec4 bw = cloudBillow(cloudMap(wp));
  // The bank's outline wanders more the further it is from the map, where it would run straight.
  row += along * (bw.z - 0.5) * 1.6 * smoothstep(0.0, 1.5, d);
  float k = cloudKnown(row, true);
  return cloudLay(c, cloudMap(wp), bw, cloudCover(row, bw, k, 0.0));
}
#endif

void main() {
  oLink = vec4(0.0);
  vec3 n = normalize(vNormal);
  vec2 m = mapOf(vWorld);
  float h = vWorld.y;
  vec3 emit = vec3(0.0);
  float near = 1.0 - smoothstep(14.0, 30.0, length(vWorld - uEye));
  // The map point's derivatives, before any branch (the material taps take them).
  gDx = dFdx(m);
  gDy = dFdy(m);
  gPpx = length(abs(gDx) + abs(gDy));
#if defined(CLIFF_FACE) || defined(PIXEL_GROUND)
  {
    float d = clamp((uSunDir.y + uWrapLight) / (1.0 + uWrapLight), 0.0, 1.0);
    vec3 lf = uSunColor * d + uSkyColor * (1.0 + 0.24 * uStylize * normalize(vec3(-uSunDir.x, 0.4, -uSunDir.z)).y);
    gFlat = mix(lf, lf * uShadowTint, (1.0 - d) * 0.55 * uStylize);
  }
#endif
#ifdef PIXEL_GROUND
  // This fragment's art pixel: where it lies in the tiles, held at the texel's centre while a
  // texel is larger than a screen pixel (moving to the next over one pixel at its edge), and the
  // map point of that -- the ground's painting below is worked out there, so its edges step with
  // the art's pixels. And what makes an art colour an albedo (gArtK: by the light of open ground).
  vec2 pb = m * uPix * 256.0 - 0.5;
  vec2 pbi = floor(pb);
  vec2 pfw = clamp((abs(gDx) + abs(gDy)) * uPix * 256.0, vec2(1e-4), vec2(1.0));
  gPixUv = (pbi + 0.5 + clamp((pb - pbi - 0.5) / pfw + 0.5, 0.0, 1.0)) / 256.0;
  vec2 mp = gPixUv / uPix;
  gArtK = 1.0 / (gFlat * uExposure);
#else
  vec2 mp = m;
#endif
  // The surface's too, for the bumps. A derivative is undefined in a 2x2 quad some of whose pixels
  // have left (skipped the branch, returned): on a real GPU the bumps' derivatives, taken in
  // branches, came out zero there and their normals NaN -- black dashes along the branches' edges
  // (the deep floor's contour, the rock's), which the water seen through then spread. SwiftShader
  // runs a quad in step and never showed them. So the bumps' derivatives are all taken outside the
  // branches.
  vec3 pDx = dFdx(vWorld), pDy = dFdy(vWorld);
#ifdef CLIFF_FACE
  // A face's place in its strip (art pixels: along the step, and down from the rim, whose height
  // the normal's length carries), with its derivatives, taken here with the others.
  // (Only a face's normal is level: steep ground -- a volcano's flank -- is ground.)
  bool face = abs(vNormal.y) < 0.01;
  bool faceX = abs(n.x) > abs(n.z);
  vec2 cK = vec2(faceX ? uCliff.x : uCliff.z, uCliff.x);
  vec2 cTex = vec2(faceX ? m.y : m.x, length(vNormal) - 2.0 - h) * cK;
  vec2 cDx = vec2(faceX ? gDx.y : gDx.x, -pDx.y) * cK, cDy = vec2(faceX ? gDy.y : gDy.x, -pDy.y) * cK;
#endif
  // The deep sea floor is deeper than the water lets anyone see (the water, drawn over it, shows at
  // most a dark trace of it), so it is shaded cheaply -- but with its true depth, which the water
  // reads for its thickness. Not where unexplored: no water is drawn there, and the blank
  // parchment below must show.
  // Deep in the unexplored, the cloud sea alone (COMMON cloudOver): nothing of the ground under it
  // is worked out (most of the screen early in a game).
#ifdef WORLD_EDGE
  vec2 mE;
  bool past = pastEdge(vWorld, uEye, mE);
#else
  const bool past = false;
#endif
  float k0 = cloudKnown(m, true);
  float v0 = h < -0.3 ? visAt(vWorld) : 0.0;
  // Where that return splits a quad, the pixels left have lost the neighbours their bumps'
  // derivatives need: they go unbumped (a line of pixels under 0.3 of water).
  float split = fwidth(past || v0 >= 0.05 || k0 <= 0.03 ? 1.0 : 0.0);
#ifdef WORLD_EDGE
  if (past) {
    oColor = vec4(worldEdge(vWorld, mE), 0.0);
    oND = vec4(normalize((uView * vec4(0.0, 1.0, 0.0, 0.0)).xyz), -(uView * vec4(vWorld, 1.0)).z);
    oEmit = vec4(0.0);
    return;
  }
#endif
  if (k0 <= 0.03) {
    oColor = vec4(cloudColour(cloudMap(vWorld), cloudBillow(m)), 0.0);
    oND = vec4(normalize((uView * vec4(n, 0.0)).xyz), -(uView * vec4(vWorld, 1.0)).z);
    oEmit = vec4(0.0);
    return;
  }
  if (v0 >= 0.05) {
    vec3 c0 = srgb(vec3(0.22, 0.26, 0.28)) * (uSunColor * max(dot(n, uSunDir), 0.0) * 0.6 + uSkyColor);
    float cov0;
    oColor = vec4(cloudOver(atmosphere(fogOfWar(c0, v0), vWorld), vWorld, 1.0, cov0), 0.0);
    oND = vec4(normalize((uView * vec4(n, 0.0)).xyz), -(uView * vec4(vWorld, 1.0)).z);
    oEmit = vec4(0.0);
    return;
  }

  // The ground of the four plots around the point, blended by bilinear weights sharpened and
  // broken up by noise (irregular, painted borders between terrains; the plot centre is pure).
  // The lookup is warped most between plots and not at all at their centres, so a plot's centre
  // always shows its own ground while the borders wander well off the plot edges (organic regions
  // instead of a board of squares).
  vec2 fc = abs(fract(mp) - 0.5);
  float freeW = smoothstep(0.1, 0.42, max(fc.x, fc.y));
#ifdef PIXEL_GROUND
  // The pixel-art ground: each plot keeps its own ground up to its edge. The utility tile's lobes
  // and a small slow wander roughen that edge by a few art pixels, and the weights are cut hard
  // below (one ground holds an art pixel). A noise at two sizes lays the patches of tone.
  gPu = pixTile(M_PIX);
  vec2 q = mp + ((vec2(rnoise(mp, 2.6), rnoise(mp + 17.3, 2.6)) - 0.5) * 0.12 + (gPu.rg - 0.5) * 0.08) * freeW;
  gPatch = rnoise(mp + 31.7, 1.3) * 0.6 + rnoise(mp - 9.1, 3.1) * 0.4;
#else
  vec4 wn = vec4(mnoise(m, 0.45), mnoise(m + 17.3, 0.45), mnoise(m + 3.3, 1.1), mnoise(m - 4.4, 1.1));
  vec2 warp = (wn.xy - 0.5) * 1.3 + (wn.zw - 0.5) * 0.5;
  vec2 q = m + warp * freeW + (vec2(mnoise(m + 5.1, 3.2), mnoise(m - 8.7, 3.2)) - 0.5) * 0.2;
#endif
  vec2 gq = q - 0.5;
  vec2 c0 = floor(gq);
  vec2 f = fract(gq);
  ivec4 p00 = plotAt(c0), p10 = plotAt(c0 + vec2(1, 0)), p01 = plotAt(c0 + vec2(0, 1)), p11 = plotAt(c0 + vec2(1, 1));
  vec4 w = vec4((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
  int gs[4] = int[](p00.x, p10.x, p01.x, p11.x);
  // (How much of the point is unexplored, by the smooth weights: the pixel-art ground fades the
  // parchment in by it. And, where the land is a slab, the smooth shares of land and of open water:
  // a beach lies only where both are.)
  float voidSoft = 0.0, landSoft = 1.0, wetSoft = 1.0;
#ifdef CLIFF_FACE
  // The land is a slab: over the water its ground is the land's own right to the rim (none of the
  // shelf's blended in), and under it the floor is the shelf's alone. The frozen sea is a sheet at
  // the water's level, over it and under it; the unexplored stands over it.
  {
    ivec4 gv0 = ivec4(gs[0], gs[1], gs[2], gs[3]);
    vec4 isVoid = vec4(lessThan(gv0, ivec4(G_GRASS))) + vec4(greaterThan(gv0, ivec4(G_OCEAN)));
    vec4 isIce = min(vec4(equal(ivec4(p00.y, p10.y, p01.y, p11.y), ivec4(F_ICE))) + vec4(equal(ivec4(p00.z, p10.z, p01.z, p11.z), ivec4(6))), 1.0);
    vec4 isLand = vec4(lessThan(gv0, ivec4(G_SHALLOWS))) * (1.0 - isVoid) * (1.0 - isIce);
    vec4 isWater = (1.0 - isLand) * (1.0 - isVoid) * (1.0 - isIce);
    landSoft = dot(w, isLand);
    wetSoft = dot(w, isWater);
    vec4 own = h > 0.0 ? 1.0 - isWater : isWater + isIce;
    float sum = dot(w, own);
    if (sum > 0.001) w = w * own / sum;
#ifdef PIXEL_GROUND
    // The ground under the parchment's edge is the nearest known ground's: the cut below is among
    // the known plots, and the parchment fades in over it.
    voidSoft = dot(w, isVoid);
    if (voidSoft < 0.999) w = w * (1.0 - isVoid) / (1.0 - voidSoft);
#endif
  }
#endif
  // Grassland and prairie are one ground, the meadow, painted once: gDry, the prairie's share of it
  // by the smooth weights (before they are sharpened), only tips the balance between its green and
  // golden grass, so the golden patches follow their own organic shapes, not the plot grid.
  float meadW = 0.0, dryW = 0.0;
  for (int k = 0; k < 4; k++) {
    if (gs[k] != G_GRASS && gs[k] != G_PLAINS) continue;
    meadW += w[k];
    if (gs[k] == G_PLAINS) { dryW += w[k]; gs[k] = G_GRASS; }
  }
  gDry = meadW > 0.0 ? dryW / meadW : 0.0;
#ifdef PIXEL_GROUND
  // Each plot's ground up to its edge; the prairie's share by the same cut, so that a prairie plot
  // is golden and its grassland neighbour green. (wSoft: the smooth weights, for the hills.)
  vec4 wSoft = w;
  w = ownPlot(w);
  {
    vec4 meadow = vec4(equal(ivec4(gs[0], gs[1], gs[2], gs[3]), ivec4(G_GRASS)));
    float mw = dot(w, meadow);
    gDry = mw > 0.0 ? dot(w, meadow * vec4(equal(ivec4(p00.x, p10.x, p01.x, p11.x), ivec4(G_PLAINS)))) / mw : 0.0;
  }
#else
  vec4 wSoft = w;
#endif
  // Painted edges: the weights are pushed by stroke noise, so a border between two grounds is a
  // band of interleaved brush strokes rather than a gradient.
  // (The utility layer's dab tones: 4.5 dabs a plot, as the GLSL mdabs, for one tap.)
#ifndef PIXEL_GROUND
  float brk = matAt(m, M_NOISE, 0.75, vec2(0.13, 0.29), 1.0).r;
  w = pow(w, vec4(2.2 + 4.0 * brk));
  w /= dot(w, vec4(1.0));
#endif
  float ws[4] = float[](w.x, w.y, w.z, w.w);
  // How much of the point is hell ground (its rock is basalt and it takes no snow), and how much is
  // unexplored.
  float hellW = 0.0, voidW = 0.0;
  for (int k = 0; k < 4; k++) {
    if (gs[k] == G_BURNING || gs[k] == G_BROKEN || gs[k] == G_PERDITION) hellW += ws[k];
    if (gs[k] < G_GRASS || gs[k] > G_OCEAN) voidW += ws[k];
  }
  // Each ground among the four is painted once, with the summed weight of its plots: a call for
  // each kind of ground, with its id a constant, so each inlines only its own branch, and no loop
  // round them (docs/R3D.md §11.1: FXC took over 15 minutes over the painting unrolled once
  // per plot, and minutes over it in a loop). The shallows are painted as the coast.
  ivec4 gv = ivec4(gs[0], gs[1], gs[2], gs[3]);
  vec3 alb = vec3(0.0);
  float keepG = 0.0;
  // The relief of the ground's materials, by the same weights.
  float hG = 0.0;
  gBias = (mnoise(m + 71.0, 0.6) - 0.5) * 1.2;
#ifndef STANDIN_FLAT
  if (hellW > 0.0) hellMarks(m);
#endif
  float wGrass = kindW(G_GRASS, gv, w), wDesert = kindW(G_DESERT, gv, w), wTundra = kindW(G_TUNDRA, gv, w);
  float wSnow = kindW(G_SNOW, gv, w), wMarsh = kindW(G_MARSH, gv, w), wBurning = kindW(G_BURNING, gv, w);
  float wBroken = kindW(G_BROKEN, gv, w), wPerdition = kindW(G_PERDITION, gv, w);
  float wCoast = kindW(G_SHALLOWS, gv, w) + kindW(G_COAST, gv, w);
  int fs[4] = int[](p00.y, p10.y, p01.y, p11.y);
  ivec4 fv = ivec4(fs[0], fs[1], fs[2], fs[3]);
  int here = plotAt(m).z;
  bool known = here != 0;
  float v = visAt(vWorld);
  vec4 dec = texture(uDecal, mapUV(mp));
  // The noises several branches take (gBig ...: see their declaration), each where one of them
  // will run: the conditions are those branches' own (paintGround's weight, the beach's band, ...).
#ifdef LEAN_BROAD
  float wBroad = wGrass + wCoast + wDesert + wTundra + wSnow + wMarsh + hellW;
#else
  float wBroad = max(wGrass, wCoast);
#endif
#ifdef LEAN_SHARE
  if (wBroad >= 0.004 || known) {
#else
  if (wBroad >= 0.004) {
#endif
    gBig = FBM_BROAD(m, 0.45);
    gMid = mnoise(m + 11.0, 1.6);
  }
#ifndef STANDIN_FLAT
  if (wDesert >= 0.004 || wBurning >= 0.004) gDune = dunePh(m);
#endif
#ifdef LEAN_POOL
  if (wMarsh >= 0.004 || wPerdition >= 0.004) gPool = FBM_FINE(m + 7.0, 2.6) + 0.03;
#endif
  if (known && (h > 0.72 || dec.g > 0.08) || kindW(F_ANCIENT, fv, w) > 0.0) gN3 = mnoise(m, 3.0);
  if (known && h > -0.05 && h < 0.075 || v < 0.7 || kindW(F_ICE, fv, w) > 0.0) gN2 = mnoise(m, 2.0);
#ifdef LEAN_SHARE
  // (Lean: the forest's floor and the flood plain's green take it too -- on an unexplored plot as
  // well, where a known neighbour's floor reaches over the edge.)
  if (known || kindW(F_BURNT, fv, w) + kindW(F_FOREST, fv, w) + kindW(F_YOUNG, fv, w) + kindW(F_FLOOD, fv, w) > 0.0) gN4 = mnoise(m, 4.0);
#else
  if (known || kindW(F_BURNT, fv, w) > 0.0) gN4 = mnoise(m, 4.0);
#endif
  if (known || kindW(F_SCRUB, fv, w) > 0.0) gN9 = mnoise(m, 9.0);
  paintGround(G_GRASS, wGrass, m, h, alb, keepG, hG, emit);
  paintGround(G_DESERT, wDesert, m, h, alb, keepG, hG, emit);
  paintGround(G_TUNDRA, wTundra, m, h, alb, keepG, hG, emit);
  paintGround(G_SNOW, wSnow, m, h, alb, keepG, hG, emit);
  paintGround(G_MARSH, wMarsh, m, h, alb, keepG, hG, emit);
  paintGround(G_BURNING, wBurning, m, h, alb, keepG, hG, emit);
  paintGround(G_BROKEN, wBroken, m, h, alb, keepG, hG, emit);
  paintGround(G_PERDITION, wPerdition, m, h, alb, keepG, hG, emit);
  paintGround(G_COAST, wCoast, m, h, alb, keepG, hG, emit);
  paintGround(G_OCEAN, kindW(G_OCEAN, gv, w), m, h, alb, keepG, hG, emit);
  // The unexplored ground, under the cloud (below; the pixel-art ground has the nearest known
  // ground's there).
  if (voidW >= 0.004) {
#ifndef PIXEL_GROUND
    alb += srgb(vec3(0.3, 0.36, 0.4)) * voidW;
#endif
    hG += 0.5 * voidW;
  }
  // Features' floors, by the same weights, each kind once in the same way (the young forest's floor
  // is the forest's).
  float bareW = 0.0;
#ifdef PIXEL_GROUND
  // (A wood's floor fills its plot, as the grounds do.)
  vec4 wf = w;
  for (int k = 0; k < 4; k++) if (!hasFloor(fs[k])) bareW += wf[k];
#else
  vec4 wf = w;
  for (int k = 0; k < 4; k++) if (!hasFloor(fs[k])) bareW += ws[k];
#endif
  vec3 fa = alb * bareW;
  paintFeature(F_FOREST, kindW(F_FOREST, fv, wf) + kindW(F_YOUNG, fv, wf), alb, m, fa, emit);
  paintFeature(F_JUNGLE, kindW(F_JUNGLE, fv, wf), alb, m, fa, emit);
  paintFeature(F_ANCIENT, kindW(F_ANCIENT, fv, wf), alb, m, fa, emit);
  paintFeature(F_BURNT, kindW(F_BURNT, fv, wf), alb, m, fa, emit);
  paintFeature(F_ICE, kindW(F_ICE, fv, wf), alb, m, fa, emit);
  paintFeature(F_FLOOD, kindW(F_FLOOD, fv, wf), alb, m, fa, emit);
  paintFeature(F_SCRUB, kindW(F_SCRUB, fv, wf), alb, m, fa, emit);
  paintFeature(F_FLAMES, kindW(F_FLAMES, fv, wf), alb, m, fa, emit);
  paintFeature(F_OBSIDIAN, kindW(F_OBSIDIAN, fv, wf), alb, m, fa, emit);
  paintFeature(F_SOULS, kindW(F_SOULS, fv, wf), alb, m, fa, emit);
  paintFeature(F_FALLOUT, kindW(F_FALLOUT, fv, wf), alb, m, fa, emit);
  alb = fa;
#ifdef PIXEL_GROUND
  // (The art's colours, so far: from here an albedo, as what is laid over the ground below. Under
  // the cloud's edge the ground is the nearest known ground's; where none of the four plots is
  // known, a slate the cloud covers.)
  alb = mix(invFilmic(alb / max(1.0 - voidW, 1e-3)) * gArtK, srgb(vec3(0.3, 0.36, 0.4)), voidW);
#endif
  // Rock on steep ground (painted below). Its crags: creases of ridged noise across the rock faces
  // catch the light (a bump on the shading normal, world-anchored, close up mostly), finer than the
  // terrain mesh can carry -- their height here, its derivatives outside the branches.
  // Follow the blended hill region across plot boundaries, including its lower shoulder.
  float hillRock = smoothstep(0.05, 0.7, kindW(4, ivec4(p00.z, p10.z, p01.z, p11.z), wSoft));
  float rockMask = 0.0, crag = 0.0;
  if (known) {
    // Mostly smooth normals: a hard per-triangle mask made a continuous angular stone collar.
    // The utility texture stays live on HD-2D's stand-in terrain, where mnoise is a constant.
#ifdef PIXEL_GROUND
    // The facets of the mesh would cut triangular holes in the meadow.
    // Follow the smooth slope and use the art's own variation at the rim.
    float slope = 1.0 - n.y;
    float broken = gPu.r;
#else
    vec3 faceN = normalize(cross(pDx, pDy));
    float slope = 1.0 - mix(n.y, abs(faceN.y), hillRock * 0.45);
    float broken = hillRock > 0.0 ? matAt(m, M_NOISE, 2.8, vec2(0.23, 0.61), 1.0).r : gN4;
#endif
    rockMask = smoothstep(mix(0.24, 0.10, hillRock), mix(0.4, 0.24, hillRock), slope + (broken - 0.5) * 0.18);
    if (here == 5) rockMask = max(rockMask, smoothstep(0.42, 0.62, h) * 0.85);
#ifdef CLIFF_FACE
    // (A face is drawn from its strip, below: the ground it stands under keeps its own colour for
    // the turf lip.)
    if (face) rockMask = 0.0;
#endif
#ifndef LEAN_CRAG
    if (rockMask > 0.0) {
      float crease = 1.0 - abs(mnoise(m + 1.7, 2.2) * 2.0 - 1.0);
      float crease2 = 1.0 - abs(mnoise(m - 6.1, 5.3) * 2.0 - 1.0);
      crag = (crease * crease * 0.7 + crease2 * crease2 * 0.3) * rockMask * 0.1 * (0.35 + 0.65 * near);
    }
#endif
  }
  vec2 dCrag = vec2(dFdx(crag), dFdy(crag));
  if (split > 0.0) dCrag = vec2(0.0);

  if (known) {
    // Beaches: the land's lowest rim by the water.
    // Polar ice keeps its own blue-white floor at the waterline instead of being painted as beach
    // sand (F16).
    float iceW = (fs[0] == F_ICE ? max(0.0, w.x) : 0.0) + (fs[1] == F_ICE ? max(0.0, w.y) : 0.0)
               + (fs[2] == F_ICE ? max(0.0, w.z) : 0.0) + (fs[3] == F_ICE ? max(0.0, w.w) : 0.0);
#ifdef PIXEL_GROUND
    // Sand runs up the inclined banks of coves. High turf still meets rock.
    float height = h + (gPu.r - 0.5) * 0.032 + (gPatch - 0.5) * 0.066;
    float beach = (1.0 - smoothstep(0.102, 0.173, height)) * smoothstep(-0.05, 0.0, h);
#else
    float beach = (1.0 - smoothstep(0.02, 0.075, h)) * smoothstep(-0.05, 0.0, h);
#endif
    beach *= 1.0 - smoothstep(0.15, 0.5, iceW);
    beach *= 1.0 - smoothstep(0.3, 0.7, dec.b); // a river's banks: wet earth
#ifdef CLIFF_FACE
    // (Where the land is a slab a beach lies only where its face fades out beside open water:
    // not on the ice, the parchment or the map's edge, which stand as low.)
    beach *= step(0.1, landSoft) * step(0.04, wetSoft);
#endif
#ifdef PIXEL_GROUND
    if (beach > 0.0) {
      vec3 sand = pixTile(M_SAND).rgb;
      sand = mix(sand, pixTile(M_DIRT).rgb, smoothstep(0.66, 0.8, gPu.g) * 0.52);
      // Cold headlands shed pale scree into their coves. The marsh
      // carries dark alluvium down to the edge of its channels.
      float cold = min(1.0, wTundra + wSnow);
      sand *= mix(vec3(0.64, 0.72, 0.74), vec3(1.00, 1.02, 1.04), smoothstep(0.024, 0.054, height));
      if (cold > 0.0) {
        vec3 bank = pixTile(M_ROCK).rgb;
        float frost = smoothstep(0.04, 0.16, height) * wSnow;
        sand = mix(sand, mix(vec3(lum(bank)) * vec3(0.91, 1.02, 1.13), pixTile(M_SNOW).rgb, frost), cold);
      }
      sand = mix(sand, pixTile(M_DIRT).rgb * vec3(0.82, 0.95, 0.85), wMarsh);
      alb = mix(alb, artAlb(sand), beach * (1.0 - hellW));
    }
#else
    if (beach > 0.0) {
      vec4 tb = matAt(m, M_SAND, 1.3, vec2(0.3, 0.1), 1.0);
      alb = mix(alb, srgb(matTint(tb, M_SAND, mix(vec3(0.66, 0.57, 0.40), vec3(0.78, 0.70, 0.52), gN2))), beach * 0.85);
      hG = mix(hG, tb.a, beach * 0.85);
    }
#endif
    // Rock on steep ground: cliffs and the flanks of the mountains, with strata, its crags catching
    // the light.
#ifdef PIXEL_GROUND
    // A hill is its land's own turf, with stone where it breaks: on the flank turned to the camera
    // (where its scarp stands) and on what is too steep for turf, in ledges projected up the slope.
    // The crown and the back stay clear, so the hill reads by its light and shade, not as rubble.
    // Sheer faces have a separate strip below.
    float front = smoothstep(0.1, 0.45, n.z);
    float ledge = here == 5 ? rockMask + (gPu.g - 0.5) * 0.29
      : hillRock * (smoothstep(0.05, 0.2, 1.0 - n.y) * (0.3 + 0.7 * front) * 0.72 + 0.55 * (gPatch - 0.5) + (gPu.g - 0.5) * 0.2);
    if (ledge > 0.4 && (here == 5 || hillRock > 0.08)) {
      vec2 uv = gPixUv + vec2(0.0, h * uPix.x);
      vec3 rock = textureGrad(uMat, vec3(uv, float(M_ROCK)), gDx * uPix + vec2(0.0, pDx.y * uPix.x), gDy * uPix + vec2(0.0, pDy.y * uPix.x)).rgb;
      // The stone in its land's cast, as the faces have it: warm, sandy by a desert, grey in the cold.
      vec3 bedTone = mix(vec3(1.12, 1.04, 0.88), vec3(1.34, 1.12, 0.78), wDesert);
      bedTone = mix(bedTone, vec3(0.92, 0.97, 1.05), min(1.0, wSnow + wTundra));
      rock = mix(vec3(lum(rock)), rock, 0.45) * bedTone * mix(0.92, 1.12, gPatch);
      vec3 bed = artAlb(rock * mix(vec3(1.0), vec3(0.45, 0.32, 0.32), hellW));
      alb = mix(alb, bed, smoothstep(0.4, 0.6, ledge) * (here == 5 ? 1.0 : hillRock));
    }
#else
    if (rockMask > 0.0) {
#ifndef LEAN_CRAG
      n = bumpD(n, pDx, pDy, dCrag.x, dCrag.y, 1.0);
#endif
#ifdef LEAN_STRATA
      // Lean: no strata (a bank, the mode's most common rock, is lower than one band).
      float strata = 0.0;
#else
      float strata = 0.5 + 0.5 * sin(h * 30.0 + (m.x - m.y) * 1.3 + mnoise(m, 2.5) * 7.0);
      strata *= smoothstep(0.3, 0.7, mnoise(m + 2.0, 1.2));
#endif
#ifdef LEAN_SHARE
      // Lean: the rock's tone is the broad masses' finer noise (gMid, 1.6 a plot; its own was 1.7).
      float rb = gMid;
#else
      float rb = mnoise(m + 2.7, 1.7);
#endif
      vec3 rock = mix(vec3(0.22, 0.21, 0.24), vec3(0.42, 0.40, 0.38), rb);
      rock = mix(rock, mix(vec3(0.09, 0.07, 0.08), vec3(0.2, 0.15, 0.14), rb), hellW);
      rock = mix(rock, vec3(0.16, 0.15, 0.19), strata * 0.22);
      // Lit faces of the rock read warm, the shaded ones cool (painted massing of a mountain).
      rock = mix(rock, rock * vec3(1.12, 1.02, 0.9), clamp(dot(n, uSunDir), 0.0, 1.0) * 0.5);
      // The stone's facets, cracks and lichen (the material; the hell's basalt takes only its value).
      vec4 tk;
      if (hillRock > 0.0) {
        // Project onto the exposed face, not down from above: top-down rock stretched into
        // enormous vertical cracks on the scarp. Explicit gradients keep its pixel scale stable.
        bool side = abs(n.x) > abs(n.z);
        vec2 uv = vec2(side ? vWorld.z : vWorld.x, vWorld.y * 2.0) * 2.4;
        vec2 dx = vec2(side ? pDx.z : pDx.x, pDx.y * 2.0) * 2.4;
        vec2 dy = vec2(side ? pDy.z : pDy.x, pDy.y * 2.0) * 2.4;
        tk = textureGrad(uMat, vec3(uv, float(M_ROCK)), dx, dy);
      } else tk = matPair(m, M_ROCK, 1.2);
      rock = mix(matTint(tk, M_ROCK, rock), matShade(tk, M_ROCK, rock, 1.0), hellW);
      if (hillRock > 0.0) {
        // Soil, small mineral exposures and the original turf meet gradually. Use the biome's
        // soil colour and retain some ground colour, so desert is sandy and meadow is mossy.
        vec4 soil = matAt(m, M_DIRT, 2.4, vec2(0.7, 0.3), 1.0);
        vec3 earth = mix(vec3(0.38, 0.33, 0.23), vec3(0.62, 0.49, 0.33), wDesert);
        earth = mix(earth, vec3(0.40, 0.41, 0.36), min(1.0, wTundra + wSnow));
        earth = mix(earth, vec3(0.21, 0.16, 0.14), hellW);
        vec3 bed = mix(matTint(soil, M_DIRT, earth), matShade(tk, M_ROCK, earth * 1.12, 0.55), 0.4);
        rock = mix(rock, mix(bed, pow(max(alb, vec3(0.0)), vec3(1.0 / 2.2)), 0.22), hillRock);
        rockMask *= 1.0 - 0.28 * hillRock;
      }
      alb = mix(alb, srgb(rock), rockMask);
      hG = mix(hG, tk.a, rockMask);
    }
#endif
    // Snow on the high peaks (and their sunlit ledges).
    // Snow on the summits and caught on the gentler ledges below them, streaked by the wind.
    float snow = 0.0;
    if (h > 0.72) {
      float sn = gN3 - 0.5 + (matAt(m, M_NOISE, 0.83, vec2(0.0), 1.0).r - 0.5) * 0.6;
      snow = smoothstep(0.92, 1.08, h + sn * 0.22) * smoothstep(0.3, 0.75, n.y);
      snow = max(snow, smoothstep(1.15, 1.3, h + sn * 0.1));
    }
    snow *= 1.0 - hellW;
    alb = mix(alb, srgb(vec3(0.88, 0.91, 0.95)), snow);
    hG = mix(hG, 0.5, snow);
    // Wet banks along the rivers (decals.js b: full under the water and on the cut bank, fading
    // over the bank tops): lush grass by the river, and the bank itself -- its cut face and the
    // strip at the water's edge -- dark wet earth and moss under the overhanging grass.
#ifdef PIXEL_GROUND
    // (The pixel-art ground: the same, in the art's steps -- the grass a tone lusher by the river,
    // the dirt's tile, wet and dark, on the cut bank.)
    float wet = dec.b + (gPu.r - 0.5) * 0.25;
    if (wet > 0.3) alb *= vec3(0.88, 1.0, 0.78);
    if (wet > 0.86) alb = artAlb(pixTile(M_DIRT).rgb * vec3(0.7, 0.72, 0.6));
#else
    alb = mix(alb, alb * vec3(0.86, 1.0, 0.76), smoothstep(0.05, 0.6, dec.b) * 0.6);
    float mudN = gN9;
    float mud = smoothstep(0.8 + (mudN - 0.5) * 0.16, 0.95, dec.b);
    alb = mix(alb, srgb(mix(vec3(0.25, 0.2, 0.13), vec3(0.19, 0.23, 0.12), mudN)), mud * 0.9);
#endif
    // Settlement ground, fields and roads (rasterised per plot, see decals.js).
    // Trodden ground (settlements, yards): the road's packed dirt, laid on with the decal's strength.
#ifdef PIXEL_GROUND
    // (The pixel-art ground: worn to the dirt's tile, bare at the yard's middle and half worn
    // round it, each edge cut hard and ragged.)
    float worn = dec.a * 0.9 + (gPu.g - 0.5) * 0.5;
    if (worn > 0.42) alb = mix(alb, artAlb(pixTile(M_DIRT).rgb), worn > 0.72 ? 1.0 : 0.5);
#else
    float earthW = dec.a * 0.8;
    if (earthW > 0.0) {
      vec4 te = matPair(m + 3.1, M_DIRT, 1.2);
#ifdef LEAN_SHARE
      alb = mix(alb, srgb(matTint(te, M_DIRT, mix(vec3(0.36, 0.29, 0.21), vec3(0.47, 0.39, 0.29), gN9))), earthW);
#else
      alb = mix(alb, srgb(matTint(te, M_DIRT, mix(vec3(0.36, 0.29, 0.21), vec3(0.47, 0.39, 0.29), mnoise(m, 8.0)))), earthW);
#endif
      hG = mix(hG, te.a, earthW);
    }
#endif
    // Fields (decals.js, fields.js): g holds the crop -- 0.2 a paddock's grazed turf, ~0.33 vegetable
    // beds (green rows on tilled soil, 14 a plot, running east-west), ~0.67 bare tilled soil, 1
    // golden grain (18 rows a plot, running north-south). The filtered value fades the field in; the
    // crop is the highest of the four texels around (a field's soft edge would pass through the
    // levels below its own). Each crop is a material laid once a plot, its rows where the props'
    // rows stand (materials.js GRAIN_ROWS, BED_ROWS); only the crops present are sampled.
    float fieldW = smoothstep(0.08, 0.2, dec.g);
    if (fieldW > 0.0) {
      ivec2 dsz = textureSize(uDecal, 0);
      ivec2 t0 = ivec2(floor(mapUV(mp) * vec2(dsz) - 0.5));
      float gk = 0.0;
      for (int k = 0; k < 4; k++) {
        ivec2 tk = t0 + ivec2(k & 1, k >> 1);
        tk = ivec2(uWrapX > 0.5 ? (tk.x % dsz.x + dsz.x) % dsz.x : clamp(tk.x, 0, dsz.x - 1), clamp(tk.y, 0, dsz.y - 1));
        gk = max(gk, texelFetch(uDecal, tk, 0).g);
      }
#ifdef PIXEL_GROUND
      // (The pixel-art ground: each crop its tile, laid on the ground's own grid of art pixels --
      // furrows, beds and rows of grain a whole number of pixels apart -- the field's edge cut hard
      // half-way up its fade.)
      if (dec.g + (gPu.r - 0.5) * 0.08 * gk > 0.5 * gk) {
        vec3 crop = gk < 0.26 ? pixTile(M_GRASS).rgb * mix(vec3(1.1, 1.08, 0.9), vec3(1.2, 1.06, 0.72), gDry)
          : gk < 0.5 ? pixTile(M_VEG).rgb : gk < 0.84 ? pixTile(M_SOIL).rgb : pixTile(M_GRAIN).rgb;
        alb = artAlb(crop);
      }
#else
      float soilK = smoothstep(0.42, 0.56, gk), grainK = smoothstep(0.78, 0.9, gk), turfK = 1.0 - smoothstep(0.23, 0.29, gk);
      float wT = turfK, wG = grainK * (1.0 - wT), wS = soilK * (1.0 - grainK) * (1.0 - wT), wV = 1.0 - wT - wG - wS;
      vec4 crop = vec4(0.0);
      if (wV > 0.0) {
        // Vegetable beds: rows of leafy rosettes on dark tilled earth.
        vec4 tv = matAt(m, M_VEG, 1.0, vec2(0.0), 1.0);
        crop += wV * vec4(matTint(tv, M_VEG, vec3(0.30, 0.38, 0.18) * (0.9 + 0.2 * gN3)), tv.a);
      }
      if (wS > 0.0) {
        // Tilled soil: furrows running east-west, broken into clods.
        vec4 tsl = matAt(m, M_SOIL, 1.0, vec2(0.0), 1.0);
        crop += wS * vec4(matTint(tsl, M_SOIL, vec3(0.355, 0.295, 0.215) * (0.86 + 0.28 * gN3)), tsl.a);
      }
      if (wG > 0.0) {
        // Ripe grain: rows of stalks crowned with pale ears, running north-south.
        vec4 tgr = matAt(m, M_GRAIN, 1.0, vec2(0.0), 1.0);
        crop += wG * vec4(matTint(tgr, M_GRAIN, vec3(0.78, 0.58, 0.26) * (0.92 + 0.16 * gN3)), tgr.a);
      }
      if (wT > 0.0) {
        // Grazed turf: the meadow cropped short -- finer blades, an even, paler green (a straw olive on
        // the prairie), mottled by the hooves.
        float sward = gN3;
        vec3 turf = mix(mix(vec3(0.35, 0.42, 0.21), vec3(0.43, 0.48, 0.25), sward), mix(vec3(0.49, 0.44, 0.27), vec3(0.56, 0.5, 0.31), sward), gDry);
        vec4 tt = matAt(m, M_GRASS, 2.3, vec2(0.21, 0.47), -1.0);
        crop += wT * vec4(mix(turf, matTint(tt, M_GRASS, turf), 0.6), tt.a * 0.5);
      }
      alb = mix(alb, srgb(crop.rgb), fieldW);
      hG = mix(hG, crop.a, fieldW);
      keepG = max(keepG, fieldW * 0.45);
#endif
    }
    // Roads: r is a ramp falling from 1 on a track's centre line to 0 at 0.3 plots (decals.js
    // ROAD_RAMP), cut here into a packed-dirt track ~0.14 plots wide: a crisp edge, a lighter crown,
    // darker margins and wheel ruts, and a verge of worn, dry grass beside it.
#ifdef PIXEL_GROUND
    // (The pixel-art ground's road: the dirt's tile, cut hard at its edge and a step darker along
    // it, the grass beside it worn dry in patches.)
    float rd = (1.0 - dec.r) * 0.3 + (gPu.r - 0.5) * 0.016;
    if (rd < 0.1) {
      float aa = max(gPpx * 0.75, 0.002);
      float on = 1.0 - smoothstep(0.075 - aa, 0.075 + aa, rd);
      if (rd > 0.075 && gPu.g > 0.45) alb *= vec3(1.1, 1.0, 0.74);
      alb = mix(alb, artAlb(rd > 0.06 ? pixTile(M_DIRT).rgb * vec3(0.9, 0.87, 0.82) : mix(pixTile(M_DIRT).rgb, vec3(0.83, 0.74, 0.56), 0.6)), on);
    }
#else
    float rd = (1.0 - dec.r) * 0.3;
    if (rd < 0.15) {
#ifdef LEAN_ROAD
      float hw = 0.07 + (mnoise(m, 7.0) - 0.5) * 0.024;
#else
      float hw = 0.07 + (mnoise(m, 7.0) - 0.5) * 0.024 + (mnoise(m + 2.3, 19.0) - 0.5) * 0.012 + (mnoise(m + 4.4, 35.0) - 0.5) * 0.016;
#endif
      float aa = max(gPpx * 0.75, 0.002);
      float on = 1.0 - smoothstep(hw - aa, hw + aa, rd);
      float t = rd / hw;
      // Packed dirt with grit and pebbles (the material), mottled broadly (kept below the tone
      // curve's shoulder, where mottling would wash out), its margins and ruts broken along the road
      // rather than drawn as unbroken parallel stripes.
      vec4 td = matPair(m, M_DIRT, 1.0);
      vec3 dirt = matTint(td, M_DIRT, mix(vec3(0.545, 0.435, 0.31), vec3(0.615, 0.505, 0.36), gN4));
      float broken = smoothstep(0.25, 0.65, mnoise(m + 9.7, 6.0));
      dirt *= mix(vec3(1.0), vec3(0.81, 0.74, 0.69), smoothstep(0.5, 0.95, t) * mix(0.15, 0.4, broken));
      dirt *= mix(vec3(1.0), vec3(0.62, 0.55, 0.51), smoothstep(0.86, 1.0, t) * mix(0.1, 0.3, broken));
      // Wheel ruts: lines along the track, faded once they are thinner than a pixel.
      float rut = (1.0 - smoothstep(0.05, 0.13, abs(t - 0.58))) * (1.0 - smoothstep(0.006, 0.013, gPpx)) * broken;
      dirt *= 1.0 - rut * 0.12;
      // Cobbles where a road runs through a settlement (the utility layer's cells, 24 a plot).
      float cob = smoothstep(0.03, 0.25, matAt(m, M_NOISE, 1.0, vec2(0.0), 1.0).b);
      dirt = mix(dirt, dirt * (0.72 + 0.38 * cob), dec.a);
      float verge = (1.0 - smoothstep(hw, hw + 0.05, rd)) * smoothstep(0.3, 0.7, gN9 + 0.2);
      alb = mix(alb, alb * vec3(1.12, 1.0, 0.7), verge * (1.0 - on) * 0.7);
      alb = mix(alb, srgb(dirt), on);
      hG = mix(hG, td.a, on);
      keepG = max(keepG, on * 0.6);
    }
#endif
  }
  // The materials' relief, picked out by the light (the mipmaps flatten it with distance).
  vec2 dRel = vec2(dFdx(hG), dFdy(hG)) * 0.004;
  if (split > 0.0) dRel = vec2(0.0);
#ifndef STANDIN_RELIEF
  if (known) n = bumpD(n, pDx, pDy, dRel.x, dRel.y, 1.0);
#endif

  // Painter's pigment: a broad hue/value drift that keeps large areas from reading flat.
  float pig = mnoise(m, 0.35) - 0.5;
  float warm = mnoise(m + 50.0, 0.25);
  alb *= 1.0 + uPaint * pig * 0.35;
  alb = mix(alb, alb * vec3(1.05, 0.97, 0.9), uPaint * smoothstep(0.3, 0.8, warm) * 0.6);

  float ao = 1.0;
  float sun;
  vec3 L = lightAt(n, vWorld, ao, sun);
  vec3 col = alb * L;
  col = shadowColour(col, sun);
#ifdef PIXEL_GROUND
  // A hill stands out by its light: its crown and sunward side a warm step lighter, the side away
  // from the sun a step darker in its own colour (the slopes are too gentle for the sun alone).
  if (hillRock > 0.0 && h > 0.0) {
    float lean = dot(n.xz, normalize(uSunDir.xz));
    float up = smoothstep(0.30, 0.52, h);
    col *= mix(vec3(1.0), mix(vec3(0.77, 0.82, 0.86), vec3(1.22, 1.17, 1.0), smoothstep(-0.22, 0.16, lean + 0.1 * up)), hillRock * 0.9);
  }
  // Keep the ground under a party warm, even on a north-facing crown.
  // Break the patches of sun with foliage-sized marks in the grass.
  float gold = clearingAt(m) * wGrass * (1.0 - hellW) * (1.0 - smoothstep(0.10, 0.70, 1.0 - n.y));
  float daub = gPatch * 0.56 + gPu.r * 0.21 + rnoise(mp + 6.54, 6.2) * 0.23;
  float dapple = smoothstep(0.39, 0.62, daub) - 0.48;
  col *= 1.0 + uClouds * (0.86 * dapple * wGrass + gold * vec3(0.83, 0.67, 0.13));
  col += uClouds * gold * vec3(0.15, 0.132, 0.021) * (0.78 + daub * 0.46);
#endif
  col += emit;
#ifdef CLIFF_FACE
  if (face) {
    // The strip: one for the faces that look south or north, the other for east or west. Its texels
    // sharp while they are larger than a pixel (each a flat square, blended with its neighbour over
    // one pixel: the cards' filter), mip-filtered when smaller.
    vec2 sz = vec2(256.0, 2.0 * uCliff.y);
    vec2 tx = vec2(cTex.x, (faceX ? uCliff.y : 0.0) + clamp(cTex.y, 0.5, uCliff.y - 0.5));
    vec2 fw = max(abs(cDx) + abs(cDy), vec2(1e-4));
    vec4 ct;
    if (max(fw.x, fw.y) < 1.0) {
      vec2 t = tx - 0.5;
      vec2 ti = floor(t);
      vec2 ts = clamp((t - ti - 0.5) / fw + 0.5, 0.0, 1.0);
      ct = textureLod(uCliffTex, (ti + 0.5 + ts) / sz, 0.0);
    } else ct = textureGrad(uCliffTex, tx / sz, cDx / sz, cDy / sz);
    // The stone in its land's cast: sandstone by a desert, cold grey in the north, basalt in hell.
    vec3 stone = ct.rgb * mix(vec3(1.0), vec3(1.12, 1.02, 0.84), wDesert);
    stone = mix(stone, vec3(lum(stone)) * vec3(0.9, 0.95, 1.06), 0.65 * min(1.0, wSnow + wTundra));
    stone = mix(stone, stone * vec3(0.4, 0.28, 0.28), hellW);
    // Wet where it stands in the water, and darker under it.
    stone *= mix(vec3(0.43, 0.57, 0.70), vec3(1.0), smoothstep(-0.01, 0.085, h));
    // Blue reflected light at the foot, a honey-coloured ledge at the top.
    float ledge = smoothstep(0.14, 0.92, cTex.y / uCliff.y);
    stone *= mix(vec3(1.08, 1.05, 0.99), vec3(0.73, 0.86, 1.04), ledge);
    // Tinted, not lit again (the strip is painted lit from the upper left, as the cards are): a
    // face turned from the sun a step darker, one turned to it a little lighter. Written through
    // the filmic curve's inverse, so the art's colours come out its own.
    float turn = smoothstep(-0.55, 0.6, dot(n, uSunDir));
    // (And in a cast shadow or a cloud's, where the sun would reach it: the light's own share of
    // shade there, out of lightAt's sun term.)
    float dF = clamp((dot(n, uSunDir) + uWrapLight) / (1.0 + uWrapLight), 0.0, 1.0);
    float lit = dF > 0.05 ? clamp(sun / dF, 0.0, 1.0) : 1.0;
    vec3 faceC = invFilmic(srgb(stone) * mix(0.82, 1.06, turn) * mix(vec3(0.66, 0.7, 0.84), vec3(1.0), lit)) / uExposure;
    // The lip: the ground's own colour hanging over the rim, by the strip's shade.
    vec3 lipC = alb * gFlat * mix(0.5, 1.0, ct.a) * mix(vec3(0.66, 0.7, 0.84), vec3(1.0), lit);
    col = mix(faceC, lipC, step(0.02, ct.a) * step(0.0, h));
    // Where a road meets the face, steps cut in it: treads of packed earth, three art pixels each,
    // a dark riser under every one and a darker side.
    float sd = (1.0 - dec.r) * 0.3;
    if (sd < 0.08 && h > 0.0) {
      float riser = step(mod(cTex.y, 3.0), 1.0);
      vec3 tread = mix(vec3(0.694, 0.573, 0.384), vec3(0.357, 0.251, 0.149), max(riser, step(0.058, sd)));
      col = invFilmic(srgb(tread) * mix(0.82, 1.06, turn)) / uExposure;
    }
    emit = vec3(0.0);
  }
#endif

  col = fogOfWar(col, v);
  col = atmosphere(col, vWorld);
  // The unexplored: the cloud sea over it, its edge thinning over the frontier (COMMON cloudOver).
  float cov;
  col = cloudOver(col, vWorld, smoothstep(0.0, 0.08, wetSoft), cov);
  emit *= 1.0 - cov;
  // Alpha: the paint filter's keep mask -- open ground spares part of its own marks, not the cloud.
#ifdef PIXEL_GROUND
  // (The pixel-art ground: art, as the cards are. 0.87 tells the HD-2D mood pass so -- under the
  // props' 0.9, over the painted ground's values: its land grade leaves the art's values as
  // authored, as it does the cards', and its hell cracks still take it for ground. MOOD_FS.)
  keepG = 0.87;
#endif
  oColor = vec4(col, keepG * (1.0 - cov));
  vec3 vn = normalize((uView * vec4(n, 0.0)).xyz);
  oND = vec4(vn, -(uView * vec4(vWorld, 1.0)).z);
  oEmit = vec4(emit * smoothstep(0.5, 0.9, v), 0.0);
}`;

// --------------------------------------------------------------------------------------------
// Props (trees, buildings, units, rocks): instanced meshes in the PROP_LAYOUT

export const PROP_VS = `
in vec3 aPos;
in vec3 aNormal;
in vec3 aColor;
in vec4 aMat;
in vec4 iPosRot;
in vec4 iScale;
in vec4 iTint;
in vec4 iTeam;
uniform float uWind;
out vec3 vWorld;
out vec3 vNormal;
out vec3 vColor;
out vec3 vLocal;
out vec4 vTint;
out vec4 vTeam;
flat out vec4 vMat;
out float vVis;
// The object's own space, scaled to the map (plots) but not posed or swayed: brush marks laid in
// it stay on the surface as leaves sway and figures breathe. vObjN is the normal there.
out vec3 vObj;
out vec3 vObjN;
invariant gl_Position;

vec3 rotY(vec3 p, float a) {
  float c = cos(a), s = sin(a);
  return vec3(c * p.x + s * p.z, p.y, -s * p.x + c * p.z);
}

void main() {
  vec3 p = aPos * iScale.xyz;
  vObj = p;
  vObjN = aNormal;
  float phase = iScale.w;
  // Wind in the leaves and cloth: a slow sway and a faster flutter, stronger toward the tips.
  int bone0 = int(aMat.z + 0.5);
  if (aMat.y > 0.0 && bone0 != 8 && bone0 != 9) {
    float ph = phase * 6.2831 + iPosRot.x * 0.37 + iPosRot.z * 0.21;
    float s = sin(uTime * 1.3 + ph) * 0.7 + sin(uTime * 2.9 + ph * 1.7) * 0.3;
    p.xz += vec2(0.8, 0.5) * s * aMat.y * uWind * 0.025 * max(iScale.y, 0.5);
    p.y += sin(uTime * 3.7 + ph + aPos.x * 9.0) * aMat.y * uWind * 0.004;
  }
  // Units breathe and shift their weight; wings beat (bones, mesh.js BONE).
  int bone = int(aMat.z + 0.5);
  if (bone > 0 || iTeam.a > 0.5) {
    float t = uTime * 1.6 + phase * 6.2831;
    if (bone == 1) p.y += sin(t) * 0.004;
    // A weapon moves with the hand that holds it (the right arm).
    else if (bone == 2 || bone == 3 || bone == 7) p.y += sin(t + (bone == 2 ? 0.0 : 1.5)) * 0.004;
    // Cloth hanging from the shoulders: the hem moves most.
    else if (bone == 6) p.xz += vec2(0.0, 1.0) * sin(t * 1.7 + aPos.y * 9.0) * 0.018 * clamp((0.42 - aPos.y) * 3.0, 0.0, 1.0);
    else if (bone == 8 || bone == 9) {
      // Wings beat about their root: the sway channel weighs each vertex (0 at the root, 1 at the
      // tips) when the model sets it, else the distance from the body's axis does.
      float flap = sin(uTime * 3.2 + phase * 6.2831);
      float wgt = aMat.y > 0.0 ? aMat.y : clamp(abs(aPos.x) * 2.5, 0.0, 1.0);
      p.y += wgt * flap * 0.07 * iScale.y;
    } else if (bone == 10) p.x += sin(t * 1.3 + aPos.z * 8.0) * 0.01 * abs(aPos.z) * 4.0;
    // A mount breathes and shifts too.
    else if (bone == 11) p.y += sin(t * 0.8) * 0.0025 * clamp(aPos.y * 4.0, 0.0, 1.0);
    if (bone == 0 || bone == 1 || bone == 2 || bone == 3 || bone == 7) p.y *= 1.0 + sin(t) * 0.006;
  }
  vec3 w = rotY(p, iPosRot.w) + iPosRot.xyz + vec3(uCopyX, 0.0, 0.0);
  vWorld = w;
  vNormal = rotY(aNormal / iScale.xyz, iPosRot.w);
  vColor = aColor;
  vLocal = aPos;
  vTint = iTint;
  vTeam = iTeam;
  vMat = aMat;
  vVis = texture(uVis, (vec2(iPosRot.x, -iPosRot.z)) / uMapSize).r;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

export const PROP_FS = `
in vec3 vWorld;
in vec3 vNormal;
in vec3 vColor;
in vec3 vLocal;
in vec4 vTint;
in vec4 vTeam;
flat in vec4 vMat;
in float vVis;
in vec3 vObj;
in vec3 vObjN;
uniform float uEmissive;
${SCENE_OUT}
void main() {
  oLink = vec4(0.0);
  int kind = int(vMat.x + 0.5);
  // Foliage (1, and leaf clusters 9) and blades of grass and reed (8) are lit as leaves, but only
  // a prop's foliage is painted as a crown (massed leaf marks, value steps, its lobes merged by the ink): not a unit's
  // wing membrane or moss (a unit must read at a glance), nor a blade (a line, not a mass).
  bool blade = kind == 8;
  bool leafy = kind == 1 || kind == 9 || blade;
  bool crown = (kind == 1 || kind == 9) && vTeam.a < 0.5;
  // A crown of leaf clusters (MAT.LEAF): each cluster its own small mass with its own normals,
  // its rim cut into leaves by the depth prepass (leafCut, PROP_DEPTH_FS).
#ifdef NO_LEAVES
  // (The HD-2D mode, Map3D.propDefines: its trees, bushes and saplings are cards, so no crown of
  // leaf clusters is modelled there; one would be painted as the other crowns are.)
  const bool leaves = false;
#else
  bool leaves = kind == 9 && vTeam.a < 0.5;
#endif
  vec3 n = normalize(vNormal);
  if (!gl_FrontFacing) n = -n;
  // The surface's side toward the eye (the normal buffer's). A cluster is a shell of leaves: seen
  // from inside, where the cut opens its rim, its leaves take the light their outer faces take
  // (lit through and from round them), not that of a cave turned away from the sky.
  vec3 nG = n;
  if (leaves && !gl_FrontFacing) n = -n;
  vec3 V = normalize(uEye - vWorld);
  // The brush marks' space, offset per instance so neighbours differ; its derivatives are taken
  // here, outside any branch.
  vec3 po = vObj + vTint.a * 61.0;
  vec3 dpo = fwidth(po);
  vec3 nO = normalize(vObjN);
  vec3 alb = vColor * vTint.rgb;
  // How squarely the surface faces the camera (a leaf cluster's rim is where the prepass cut it:
  // measured as the cut measures it, against the view's axis, so the rim's glow stays put too).
  float facing = abs(dot(n, camBack()));
  if (kind == 3) alb = srgb(vTeam.rgb) * (0.38 + 1.25 * lum(vColor)) * vTint.rgb;
#ifdef PIXEL_TOWN
  // The HD-2D mode's towns (docs/HD2D.md §5c): the modelled buildings' surfaces as pixel art. A grid of
  // texels lies on every face in the object's own space (PIXEL_TX a plot: about the figures'
  // density), each texel one flat colour -- its material's pattern (stone courses, shingles,
  // planks, plaster's flecks, by the face's slope and its baked colour), its light taken at the
  // texel's centre and laid in a few steps. The derivatives are taken here, outside any branch.
  const float PIXEL_TX = 220.0;
  bool pix = vTeam.a < 0.5 && !blade && kind != 4 && kind != 6;
  vec3 pan = abs(nO);
  bool ptop = pan.y > 0.92;
  vec2 pt = (ptop ? vObj.xz : vec2(pan.x > pan.z ? vObj.z : vObj.x, vObj.y)) * PIXEL_TX;
  vec2 pdx = dFdx(pt), pdy = dFdy(pt);
  vec3 wdx = dFdx(vWorld), wdy = dFdy(vWorld);
  vec2 pcell = floor(pt);
  // Texels a screen pixel: the patterns fade out as they pass under a pixel (no shimmer far out).
  float pfade = 1.0 - smoothstep(0.8, 1.9, max(length(pdx), length(pdy)));
  vec3 pixW = vWorld;
  vec3 pixAlb = alb;
  if (pix) {
    float det = pdx.x * pdy.y - pdx.y * pdy.x;
    vec2 d = pcell + 0.5 - pt;
    if (abs(det) > 1e-7) {
      vec2 s = clamp(vec2(d.x * pdy.y - d.y * pdy.x, d.y * pdx.x - d.x * pdx.y) / det, vec2(-1.5), vec2(1.5));
      pixW = vWorld + wdx * s.x + wdy * s.y;
    }
    float amx = max(alb.r, max(alb.g, alb.b)), amn = min(alb.r, min(alb.g, alb.b));
    float asat = (amx - amn) / max(amx, 1e-3);
    float seed = vTint.a * 97.0;
    float h = hash12(pcell + seed);
    float m = 1.0;
    if (crown) {
      // Foliage (an elven town's canopies): clumps of leaves three texels across, each its own
      // tone, a dark gap here and there between them and a few lit leaves.
      float crow = floor(pcell.y / 3.0);
      vec2 cl = vec2(floor((pcell.x + crow * 2.0) / 3.0), crow);
      m = 0.8 + 0.42 * hash12(cl + seed);
      if (h > 0.87) m *= 0.58;
      else if (h < 0.09) m *= 1.3;
    } else if (!ptop && pan.y > 0.18) {
      // A roof: courses of shingles three texels deep, staggered, each its own tone, a dark line
      // under each course.
      float row = floor(pcell.y / 3.0), ry = pcell.y - row * 3.0;
      float sx = pcell.x + row * 2.0, col4 = floor(sx / 4.0), rx = sx - col4 * 4.0;
      m = 1.0 + (hash12(vec2(col4, row) + seed) - 0.5) * 0.3;
      if (ry < 0.5) m *= 0.62;
      else if (rx < 0.5) m *= 0.8;
      else if (ry > 1.5) m *= 1.08;
    } else if (!ptop && asat < 0.22 && amx > 0.1) {
      // Stone: courses four texels high of blocks six long, mortar between, each block its tone.
      float row = floor(pcell.y / 4.0), ry = pcell.y - row * 4.0;
      float sx = pcell.x + row * 3.0, col6 = floor(sx / 6.0), rx = sx - col6 * 6.0;
      m = 1.0 + (hash12(vec2(col6, row) + seed) - 0.5) * 0.26;
      if (ry < 0.5 || rx < 0.5) m *= 0.68;
      else if (ry > 2.5) m *= 1.07;
    } else if (!ptop && amx < 0.16) {
      // Timber: planks three texels wide, the grain along them.
      float px3 = floor(pcell.x / 3.0);
      m = 1.0 + (hash12(vec2(px3, 7.0) + seed) - 0.5) * 0.3 + (h - 0.5) * 0.12;
      if (pcell.x - px3 * 3.0 < 0.5) m *= 0.7;
    } else {
      // Plaster, earth, flat tops: a few darker and lighter flecks.
      m = h > 0.9 ? 0.86 : h < 0.1 ? 1.08 : 1.0;
    }
    pixAlb = alb * mix(1.0, m, pfade);
    // Dark pigments lifted and every colour a little fuller: a town reads at the play zoom by
    // its values, and a slate roof or an obsidian wall near black is a hole in the map there.
    float pl = lum(pixAlb);
    pixAlb *= 1.0 + 0.7 * (1.0 - smoothstep(0.0, 0.09, pl));
    pixAlb = max(mix(vec3(lum(pixAlb)), pixAlb, 1.18), vec3(0.0));
  }
#endif
  // Pigment variation in the object's own space (stays on the object); the brush marks below
  // carry the finer variation, so the fine pigment steps back as they come in.
#ifdef NO_FINE_PIGMENT
  const float pg = 0.5;
#else
  float pg = vnoise3(vLocal * 22.0 + vTint.a * 50.0);
#endif
  float pg2 = vnoise3(vLocal * 6.0 + vTint.a * 31.0);
  alb *= 1.0 + uPaint * ((pg - 0.5) * 0.22 * (1.0 - 0.6 * uBrush) + (pg2 - 0.5) * 0.3);
  // Marks: leaves on crowns (their material, always on), brush strokes on everything else (the
  // brushwork), each mark its own value (tone) and pushing the light/shade boundary (jit). Units
  // take a lighter hand: they must read at a glance, and the paint filter keeps them sharp too. Matte and painted props (rock, timber,
  // plaster) take the strokes strongest: flat facets are where the brush must show.
  float tone = 0.0, jit = 0.0;
  float matte = (kind == 0 || kind == 3) ? 1.0 - vTeam.a : 0.0;
  // How squarely the plane faces the sun (before the shadows): where a mark may go dark or light.
  float d0 = clamp((dot(n, uSunDir) + uWrapLight) / (1.0 + uWrapLight), 0.0, 1.0);
  if (crown) {
    // A crown's leaves are its material, on with the brushwork off too (the brushwork adds only
    // its gouache steps below): a crown of leaf clusters (MAT.LEAF) takes single leaves
    // (leafTexture; its clusters and their cut rims are the larger forms), every other crown --
    // conifer tiers, canopy plates, fronds, willow curtains, blighted boughs -- masses of leaves a
    // cluster in size and smaller ones close up (leafMarks), where a leafy crown has its clusters.
    tone = leaves ? leafTexture(po, nO, dpo) : leafMarks(po, nO, dpo).x;
    // A dark mark fades toward the lit planes and a light one toward the turned-away ones: the
    // marks turn the form at its turning, rather than punch holes in the light mass.
    tone *= tone < 0.0 ? mix(leaves ? 0.35 : 0.25, 1.0, 1.0 - smoothstep(0.4, 0.85, d0)) : mix(leaves ? 0.5 : 0.4, 1.0, smoothstep(0.05, 0.45, d0));
    jit = tone * (leaves ? 0.95 : 0.75);
    alb *= 1.0 + tone * 0.6;
  } else if (uBrush > 0.0 && kind != 4 && kind != 6) {
    tone = strokeMarks(po, nO, dpo) * uBrush * (1.0 - 0.6 * vTeam.a) * (1.0 + matte);
    // On a matte prop a dark mark fades where the plane already turns from the sun, and no mark
    // goes past a bound: the doubled strokes would otherwise sink a tower's shaded flank into a
    // near-black streak.
    if (tone < 0.0) tone *= mix(1.0, mix(0.4, 1.0, smoothstep(0.05, 0.4, d0)), matte);
    tone = mix(tone, clamp(tone, -0.3, 0.6), matte);
    jit = tone * mix(0.5, 0.7, matte) * (1.0 - vTeam.a);
    alb *= 1.0 + tone * 0.6;
  }
#ifdef PIXEL_TOWN
  if (pix) {
    alb = pixAlb;
    tone = 0.0;
    jit = 0.0;
  }
#endif
  float ao = vMat.w;
  // The inside of a cluster, seen through the gaps at its rim: the crown's depth, its leaves at a
  // middle value whatever the belly of the cluster has baked in (that would read as a black hole).
  if (leaves && !gl_FrontFacing) {
    ao *= 0.8;
    alb *= clamp(0.045 / max(lum(alb), 1e-4), 1.0, 4.0);
  }
  vec3 emit = vec3(0.0);
  vec3 col;
  if (kind == 4 || kind == 6) {
    vec3 e = kind == 6 ? srgb(vTeam.rgb) * 1.5 : alb;
    float flick = 0.85 + 0.15 * sin(uTime * 7.0 + vTint.a * 40.0 + vLocal.y * 20.0);
    emit = e * uEmissive * flick;
    col = e * 1.2;
  } else {
    float sun;
#ifdef PIXEL_TOWN
    vec3 L = lightAtJ(n, pix ? pixW : vWorld, ao, jit * uStylize, sun);
    if (pix) {
      // A town is never in deep shade: its shaded faces keep a quarter of the open ground's
      // light (the hue of the shade kept), so a keep's lee and a street under a tower still read.
      float lf = max(lum(L), 1e-4), lo = 0.26 * lum(uSunColor * 0.85 + mix(uGroundColor, uSkyColor, 0.75));
      L *= max(1.0, lo / lf);
    }
#else
    vec3 L = lightAtJ(n, vWorld, ao, jit * uStylize, sun);
#endif
    col = alb * L;
    // Broken colour: a light mark leans warm, a dark one cool (sky in the shade) -- strongly in
    // foliage (sunlit leaves against blue-green depths), gently elsewhere.
    float bc = min(1.0, abs(tone) * 1.6) * uStylize * (crown ? 1.0 : 0.6);
    col *= mix(vec3(1.0), tone > 0.0 ? vec3(1.07, 1.03, 0.84) : vec3(0.88, 0.97, 1.12), bc);
    if (leafy) {
      // Leaves: light through the canopy from behind, and a warm, sunlit crown.
      float back = max(0.0, -dot(n, uSunDir)) * 0.35;
      col += alb * uSunColor * back * 0.6;
      col *= mix(1.0, 0.82 + 0.3 * smoothstep(0.0, 1.0, sun), uStylize);
      if (leaves) {
        // The thin rim of a sunlit cluster: the light comes through its edge leaves, warm and
        // yellow-green (light glowing round the clusters, the crown's depth dark behind them).
        col += alb * uSunColor * vec3(1.0, 1.06, 0.5) * pow(1.0 - facing, 2.0) * sun * 0.5;
        // Seen from inside (the far wall of a cluster where the cut opens its rim), the leaves are
        // lit through: their own cluster shades them from the sun, but the light comes through.
        if (!gl_FrontFacing) col += alb * uSunColor * vec3(0.95, 1.05, 0.55) * (0.45 + 0.45 * max(0.0, dot(n, uSunDir)));
        // Leaves in the sun turn yellow-green, those in the shade stay blue-green (shadowColour).
        col *= mix(vec3(1.0), vec3(1.12, 1.04, 0.66), smoothstep(0.3, 0.85, sun) * 0.7);
      }
    } else if (kind == 2) {
      vec3 H = normalize(V + uSunDir);
      float sp = pow(max(dot(n, H), 0.0), 24.0) * sun;
      col += uSunColor * sp * 0.45 + uSkyColor * 0.15 * pow(1.0 - max(dot(n, V), 0.0), 2.0);
    } else if (kind == 5) {
      col += alb * uSunColor * 0.12 * max(0.0, dot(n, uSunDir) + 0.4);
    }
    col = shadowColour(col, sun);
    // A rim of sky light lifts silhouettes off the ground (units most: alpha protect). It is light
    // on the surface, so it follows the surface's brightness: a dark cloak or a wing membrane seen
    // edge-on catches a little of it, not a blue sheen; the back of a thin card less still.
    float rim = pow(1.0 - max(dot(n, V), 0.0), 3.0) * uRim * (0.5 + vTeam.a);
    rim *= mix(0.35, 1.0, clamp(lum(alb) * 2.5, 0.0, 1.0)) * (gl_FrontFacing ? 1.0 : 0.5);
    // Leaves take little of it, with the brushwork on or off: a sky rim round every crown models
    // it as a ball, the thing the painted crown must not be.
    if (crown) rim *= 0.3;
    col += uSkyColor * rim * 0.6 * ao;
    // Gouache: the value is laid in flat steps (foliage half a stop apart), each mark shifting
    // where the steps fall, so a crown reads as a few values of overlapping marks, not a shaded
    // ball -- the baked colour ramp, the ambient and the occlusion gradients are all flattened
    // alike, while the hues (warm lights, cool shade, each mass's own) stay broken. Other props
    // get a gentler version (flat-painted planes); units none, so they keep their modelling.
    // Matte props keep more of the marks' variation inside a step (a lower amount).
    float amt = (crown ? 0.85 : mix(0.55, 0.45, matte) * (1.0 - vTeam.a)) * uBrush * uStylize;
#ifdef PIXEL_TOWN
    if (pix) {
      // A few flat values (three steps a stop), the steps' edges dithered two texels by two.
      amt = 0.0;
      float Lp = max(lum(col), 1e-5);
      float bay = (mod(pcell.x, 2.0) * 2.0 + mod(pcell.x + pcell.y, 2.0) * 1.0) / 4.0 - 0.375;
      float qp = log2(Lp) * 3.0 + bay * 0.7 * pfade;
      col *= exp2((floor(qp) + 0.5) / 3.0) / Lp;
    }
#endif
    if (amt > 0.0) {
      float S = crown ? 2.0 : 1.5;
      float Lc = max(lum(col), 1e-5);
      // The mark already pushed its own value (alb, jit): here it only moves where the steps fall
      // -- light marks most on the flat-faced props, where the steps would otherwise follow the
      // facets.
      float q = (log2(Lc) + tone * (crown ? 0.6 : tone > 0.0 ? mix(1.2, 1.8, matte) : 1.2)) * S + 32.0;
      float qf = floor(q) + smoothstep(0.3, 0.7, fract(q));
      float gm = mix(1.0, exp2((qf - 32.0) / S) / Lc, amt);
      // A prop's step never darkens it by more than about half a stop (a crown's steps may).
      col *= crown ? gm : max(gm, 0.7);
    }
  }
  col = fogOfWar(col, vVis);
  col = atmosphere(col, vWorld);
  // Alpha is the paint filter's keep mask: units stay sharp (1), and blades (the filter would
  // smear a line of grass away); crowns keep part of their own leaf marks (they are the paint
  // there, world-anchored, and the screen-space filter would smear them back into soft balls).
  oColor = vec4(col, blade ? 1.0 : max(vTeam.a, crown ? 0.45 * uBrush : 0.0));
#ifdef PIXEL_TOWN
  // (The keep mask 0.97: a town's, about half graded by the moods, and the mark the mood pass
  // draws these models' outline by -- hd2d/shaders.js MOOD_FS.)
  if (pix) oColor.a = 0.97;
#endif
  vec3 vn = normalize((uView * vec4(nG, 0.0)).xyz);
  oND = vec4(vn, -(uView * vec4(vWorld, 1.0)).z);
  // Crowns write their object id negated (it was the retired ink outlines' cue to merge a crown's
  // lobes). Units keep theirs: the x-ray ghost (GHOST_FS) knows a figure's own surface by it.
  oEmit = vec4(emit * smoothstep(0.5, 0.9, vVis), crown ? -max(vTint.a, 0.003) : vTint.a);
}`;


// --------------------------------------------------------------------------------------------
// Shadows (depth only): the terrain and props through their own vertex transforms

export const SHADOW_TERRAIN_VS = `
in vec3 aPos;
invariant gl_Position;
void main() { gl_Position = uViewProj * vec4(aPos + vec3(uCopyX, 0.0, 0.0), 1.0); }`;

export const SHADOW_FS = `
out vec4 o;
void main() { o = vec4(1.0); }`;

/** The props' depth: the scene's depth prepass and the sun's shadow map. It owns the leafy crowns'
 *  cut (leafCut): a leaf cluster's rim is cut into leaves here, toward the eye in the prepass and
 *  toward the sun in the shadow map (uSunView), and the colour pass then shades a prop only where
 *  the prepass depth equals its own (pipeline.js), so the colour pass itself never discards. */
export const PROP_DEPTH_FS = `
in vec3 vWorld;
in vec3 vNormal;
in vec4 vTint;
in vec4 vTeam;
flat in vec4 vMat;
in vec3 vObj;
uniform float uSunView;
uniform float uPlotPx; // pixels a plot spans at the camera's target (the frame's pixel size)
out vec4 o;
void main() {
  // (The test is constant over a triangle -- a flat material, a per-instance team -- so the
  // derivatives inside it are taken by whole quads.)
  if (int(vMat.x + 0.5) == 9 && vTeam.a < 0.5) {
    // Toward the sun the view is orthographic and texel-snapped, so the derivatives give one
    // texel's size everywhere; toward the camera the cut takes the view's axis and the frame's
    // pixel size, both constant over the frame and while panning (leafCut).
    vec3 V = uSunDir;
    float pf;
    if (uSunView > 0.5) pf = pixelAcross(dFdx(vWorld), dFdy(vWorld), V);
    else {
      V = camBack();
      pf = 1.0 / max(uPlotPx, 1.0);
    }
    if (leafCut(vObj + vTint.a * 61.0, abs(dot(normalize(vNormal), V)), pf) > 0.0) discard;
  }
  o = vec4(1.0);
}`;

// --------------------------------------------------------------------------------------------
// Water: the sea (a plane at sea level) and the rivers (ribbons along their beds)

export const WATER_VS = `
in vec3 aPos;
in vec4 aExtra;
in vec2 aFlow;
out vec3 vWorld;
out vec4 vExtra;
out vec2 vFlow;
uniform float uRiverLift;
invariant gl_Position;
void main() {
  // uRiverLift raises the river ribbon at the far zoom, where the coarse (LOW_RES) terrain does not
  // hold the carved channel and would otherwise bury it (F18); 0 for the sea and at near zoom.
  vec3 w = aPos + vec3(uCopyX, uRiverLift, 0.0);
  vWorld = w;
  vExtra = aExtra;
  vFlow = aFlow;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

export const WATER_FS = `
in vec3 vWorld;
in vec4 vExtra;
in vec2 vFlow;
uniform sampler2D uHeight;
// The ground's height the water measures its depth by: the height texture's r, or (SHORE_FIELD,
// the HD-2D map: MapHd2d.waterDefines) its g, the shore field -- where the land is a slab its
// height jumps at the shore and does not interpolate, the shore field runs on through.
#if defined(SHORE_FIELD) && !defined(WATER_RIVER)
uniform sampler2D uWaves;
#define GROUND_H(uv) texture(uHeight, uv).g
#else
#define GROUND_H(uv) texture(uHeight, uv).r
#endif
uniform sampler2D uSceneColor;
uniform sampler2D uSceneND;
uniform float uRiver;
uniform float uReflect;
uniform float uRefract;
uniform float uCoarse;
uniform float uCaustics;
${SCENE_OUT}
// The swell's crests run along the map's (1, 0.6) diagonal (mstroke's grain) and travel across it,
// toward the north-north-west.
const vec2 SWELL = vec2(-0.514, 0.857);

#ifdef GRAD_NORMALS
// (The HD-2D mode, Map3D.waterDefines.) pnoise with its gradient over p, from the one set of corner
// hashes: the waves' normals from three noises with their slopes instead of nine noises (each
// height taken three times, a finite difference): a third of the noise Direct3D's shader compiler
// inlines for them (docs/R3D.md §11.1). The value is pnoise's.
vec3 pnoiseD(vec2 p, vec2 P) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  vec2 du = 6.0 * f * (1.0 - f);
  vec4 c = mod(vec4(i, i + 1.0), P.xyxy);
  vec4 r = fract(c * 0.1031);
  vec4 s = r + 33.33;
  vec4 d = vec4(dot(r.xyx, s.yxx), dot(r.zyz, s.yzz), dot(r.xwx, s.wxx), dot(r.zwz, s.wzz));
  vec4 x = r.xzxz + d;
  vec4 h = fract((x + (r.yyww + d)) * x);
  float k4 = h.x - h.y - h.z + h.w;
  return vec3(mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y), du * vec2(h.y - h.x + k4 * u.y, h.z - h.x + k4 * u.x));
}
#ifdef NOISE_TEX
// The texture's pnoise (NOISE_TEX) with its gradient: inside a cell the hardware's bilinear filter
// is linear in the smoothstepped coordinate u, so its slope along x is the difference of two
// fetches on the cell's edges (u.x 0 and 1), along y the same; times the smoothstep's slope. Four
// fetches, the same texels, layer and wrap as pnoise (its value: the mix of the first two).
vec3 pnoiseDT(vec2 p, vec2 P) {
  vec2 i = floor(p);
  vec2 f = p - i;
  vec2 u = f * f * (3.0 - 2.0 * f);
  vec2 du = 6.0 * f * (1.0 - f);
  const vec3 S = vec3(1.0 / 256.0, 1.0 / 256.0, 1.0 / 64.0);
  vec3 c = (vec3(i, P.x) + 0.5) * S;
  float x0 = textureLod(uNoiseHash, c + vec3(0.0, u.y, 0.0) * S, 0.0).r;
  float x1 = textureLod(uNoiseHash, c + vec3(1.0, u.y, 0.0) * S, 0.0).r;
  float y0 = textureLod(uNoiseHash, c + vec3(u.x, 0.0, 0.0) * S, 0.0).r;
  float y1 = textureLod(uNoiseHash, c + vec3(u.x, 1.0, 0.0) * S, 0.0).r;
  return vec3(mix(x0, x1, u.x), du * vec2(x1 - x0, y1 - y0));
}
#define PNOISE_D pnoiseDT
#else
#define PNOISE_D pnoiseD
#endif
// mnoise and mstroke with their gradients over the map point (mlattice's x scale: P cells over the
// lattice's width, uNoiseLat under NOISE_TEX, the map's on a wrapping map, else f).
vec3 mnoiseD(vec2 m, float f) {
  vec3 l = mlattice(m, f);
  vec3 n = PNOISE_D(l.xy, vec2(l.z, 4096.0));
#ifdef NOISE_TEX
  return vec3(n.x, n.yz * vec2(l.z * uNoiseLat.y, f));
#else
  return vec3(n.x, n.yz * vec2(mix(f, l.z / uMapSize.x, float(wrapX())), f));
#endif
}
vec3 mstrokeD(vec2 m, float f, float stretch) {
  vec2 d = vec2(m.x + m.y * 0.6, m.y - m.x * 0.6);
  float fa = f / stretch;
  float fb = f;
  bvec2 wr = bvec2(wrapX());
  vec2 P = mix(vec2(4096.0), vec2(max(1.0, floor(uMapSize.x * fa + 0.5)), max(1.0, floor(uMapSize.x * 0.6 * fb + 0.5))), wr);
  vec2 p = mix(vec2(d.x * fa, d.y * fb), vec2(d.x * P.x / uMapSize.x, d.y * P.y / (uMapSize.x * 0.6)), wr);
  vec2 k = mix(vec2(fa, fb), vec2(P.x / uMapSize.x, P.y / (uMapSize.x * 0.6)), wr);
  vec3 n = pnoiseD(p, P);
  vec2 g = n.yz * k;
  return vec3(n.x, g.x * vec2(1.0, 0.6) + g.y * vec2(-0.6, 1.0));
}
// seaH and its gradient over p.
vec3 seaHD(vec2 p, float t) {
  return mstrokeD(p - SWELL * t * 0.08, 2.6, 4.5) * 0.9 + mnoiseD(p + vec2(t * 0.05, t * 0.035), 3.2) * 0.55 + mnoiseD(p + vec2(-t * 0.04, t * 0.06), 7.0) * 0.3;
}
#endif

// The sea's surface height (arbitrary units) at map point p: a slow swell of long crests under two
// drifting layers of ripples. Map-anchored (periodic over a wrapping map's width), so the waves
// belong to the world and do not swim under a moving camera.
float seaH(vec2 p, float t) {
  float swell = mstroke(p - SWELL * t * 0.08, 2.6, 4.5);
  float r1 = mnoise(p + vec2(t * 0.05, t * 0.035), 3.2);
  float r2 = mnoise(p + vec2(-t * 0.04, t * 0.06), 7.0);
  return swell * 0.9 + r1 * 0.55 + r2 * 0.3;
}

// A river's surface in its own frame -- across the channel (u, -1 left bank .. 1 right bank,
// looking downstream) and down it (s, plots): ripples drawn out along the current and carried
// down it, fastest mid-channel. Each layer moves at one speed everywhere (a speed that varied
// across the channel would shear the pattern further every second, into speckle within minutes);
// the fast layer weighs most mid-channel, the slow one along the banks.
float riverH(float u, float s, float t) {
  float mid = 1.0 - u * u;
  return pnoise(vec2(u * 2.2, s * 3.2 - t * 1.6), vec2(4096.0)) * (0.3 + 0.5 * mid)
       + pnoise(vec2(u * 4.5 + 7.0, s * 7.5 - t * 1.1), vec2(4096.0)) * 0.35;
}

// How deep a river's water reads (0 its banks' light turquoise, 1 the blue of its channel's
// middle), in its own frame (bend: how it turns, + to the left looking downstream): deepening
// toward the middle in long bands drawn out along the current and carried down it, shallow over
// the inside of a bend.
float riverDeep(float u, float s, float bend, float t) {
  float b = pnoise(vec2(u * 1.7 + 3.0, s * 0.55 - t * 0.22), vec2(4096.0));
  float inner = clamp(-u * bend * 0.25, 0.0, 0.5);
  float u2 = u * u;
  // Over that, the ripples' strokes: short marks drawn out along the current, light where they
  // catch the sky, a few dark.
  float k = pnoise(vec2(u * 6.0 + 1.0, s * 4.5 - t * 0.35), vec2(4096.0));
  float marks = -0.45 * smoothstep(0.65, 0.75, k) + 0.25 * (1.0 - smoothstep(0.26, 0.34, k));
  return clamp(1.0 - u2 * u2 + (b - 0.5) * 0.8 - inner + marks, 0.0, 1.0);
}

// A thin line wherever the phase p crosses a half (w its half-width, dp the phase across a pixel):
// thinner than a pixel, it fades rather than breaking into dots.
float phaseLine(float p, float w, float dp) {
  float ww = max(w, dp);
  return (1.0 - smoothstep(ww - dp, ww + dp, abs(fract(p) - 0.5))) * min(1.0, w / dp);
}

// A river's foam at time t, in its own frame: streaks drawn out along the current -- lines running
// down the channel at a few to its width, warped into swirls (more on the outside of a bend) and
// broken along their length -- and a lace of white water on the outside of a bend. 'aa' is the
// channel's width (in u) across a pixel. Each layer moves at one speed (the warps too: a bounded
// wobble, never a shear).
float riverFoam(float u, float s, float bend, float t, float aa) {
  vec2 P = vec2(4096.0);
#ifdef SHORE_FIELD
  // Streaks carried around bends, drawn as groups of short strokes. Keep
  // their centres off the ribbon mesh's parallel lanes, even in still water.
  float wave = pnoiseA(vec2(u * 1.8, s * 4.1 - t * 0.67), P);
  vec2 eddy = vec2(9.6 * u + 2.4 * wave, 12.5 * s - t * 1.36);
  float crest = pnoiseA(eddy + 1.7, P);
  float outside = smoothstep(-0.1, 0.85, u * bend * 0.85);
  float froth = smoothstep(0.76 - outside * 0.09, 0.98, crest);
  return froth * (1.0 - smoothstep(0.09, 0.25, aa));
#else
  float outer = smoothstep(0.15, 1.1, u * bend * 0.5);
  // The warps vary slowly across the channel (a line never folds back into a blot) and quickly
  // down it (the lines swing from side to side: swirls).
  float wv = pnoise(vec2(u * 0.6 + 5.0, s * 1.5 - t * 0.2), P) - 0.5;
  float wv2 = pnoise(vec2(u * 1.1 - 3.0, s * 3.2 - t * 0.35), P) - 0.5;
  // Each streak swells and tapers along its length like a stroke of the brush (its width from a
  // noise moving with it), and is lost in between.
  float ma = smoothstep(0.5 - 0.25 * outer, 0.85 - 0.25 * outer, pnoise(vec2(u * 2.2 + 2.0, s * 2.0 - t * 0.35), P));
  float mb = smoothstep(0.55 - 0.25 * outer, 0.88 - 0.25 * outer, pnoise(vec2(u * 3.1 - 6.0, s * 3.0 - t * 0.2), P));
  float la = phaseLine(u * 2.6 + wv * (2.2 + 1.2 * outer) + wv2 * 0.7, 0.09 * ma, aa * 2.6);
  float lb = phaseLine(u * 4.4 + 0.37 + wv * 1.6 - wv2 * 1.1, 0.065 * mb, aa * 4.4) * (0.4 + 0.6 * outer);
  // White water: churned foam in broken cells, packed against the outer bank of a bend.
  vec2 c = mcells(vec2(u * 1.7, s * 2.0 - t * 0.35 * 2.0), 2.4);
  float churn = smoothstep(0.3, 0.7, pnoise(vec2(u * 2.0, s * 2.5 - t * 0.35), P) + outer * 0.35);
  float lace = (1.0 - smoothstep(0.04, 0.24 + 0.3 * outer, c.y - c.x)) * churn * smoothstep(0.1, 0.8, u * sign(bend));
  return clamp(max(la, lb * 0.7) * (0.75 + 0.5 * outer) + lace * outer, 0.0, 1.0);
#endif
}

// Where a river's water ends: its edge (in RIVER_HALFs from its line, world.js) wanders with the
// map, never more than RIVER_WANDER either way, so the banks are drawn here, finer than the
// terrain's mesh could carve them.
float riverEdge(vec2 m) {
  return 1.0 + (mnoise(m, 2.6) - 0.5) * 0.17 + (mnoise(m + 7.7, 7.0) - 0.5) * 0.08;
}

// The painted sky the water mirrors: a pale glow low down deepening to the sky's blue overhead,
// with the clouds that drift over the land (the same field that shadows it in lightAt), seen where
// the reflected ray meets their height -- so their reflections drift too.
vec3 skyRefl(vec3 P, vec3 R) {
  float up = clamp(R.y, 0.0, 1.0);
  vec3 c = mix(uHazeColor * 1.1, uSkyColor * 1.5, smoothstep(0.05, 0.75, up));
  float tc = (2.4 - P.y) / max(R.y, 0.1);
  vec2 cm = mapOf(P + R * tc) + vec2(uTime * 0.03, uTime * 0.012);
  float cn = mnoise(cm + 31.0, 0.11) * 0.7 + mnoise(cm - 13.0, 0.23) * 0.3;
  float cloud = smoothstep(0.46, 0.7, cn) * min(1.0, uClouds * 2.0);
  return mix(c, mix(vec3(1.0, 0.98, 0.94), uSunColor * 0.4, 0.3), cloud * 0.45);
}

// The surface's slow drifts at time t -- the mirror's break-up strokes (level on the sea, along
// the current on a river), the foam's lace, the body's mottle -- so remembered water can hold them
// at rest (t = 0) and the frontier mix the two.
float brkAt(vec2 m, vec2 bw, bool river, vec2 us, float t) {
  return river ? pnoise(vec2(us.x * 2.0, us.y * 5.0 - t * 1.5), vec2(4096.0))
               : mstrokeH(m + bw + vec2(t * 0.04, -t * 0.05), 9.0, 6.0) * 0.65 + mstrokeH(m - bw + vec2(-t * 0.03, t * 0.04) + 2.7, 17.0, 5.0) * 0.35;
}
float laceAt(vec2 m, float t) {
  vec2 cl = mcells(m + vec2(t * 0.02, -t * 0.014), 10.0);
  return 1.0 - smoothstep(0.03, 0.12, cl.y - cl.x);
}
#ifdef BODY_LITE
// (The HD-2D mode, Map3D.waterDefines.) mfbm's two broad octaves; the two fine ones (2% of the
// body's value between them) at their mean.
float bodyAt(vec2 m, float t) {
  vec2 q = m + t * 0.01;
  return 0.9 + 0.2 * (mnoise(q, 0.5) * 0.5 + mnoise(q + 3.7, 1.0) * 0.25 + 0.09375) / 0.9375;
}
#else
float bodyAt(vec2 m, float t) { return 0.9 + 0.2 * mfbm(m + t * 0.01, 0.5); }
#endif

void main() {
  oLink = vec4(0.0);
  vec2 m = mapOf(vWorld);
  float v = visAt(vWorld);
  // (WATER_SEA, WATER_RIVER: the sea and the rivers as programs of their own, Map3D.waterDefines.)
#if defined(WATER_SEA)
  const bool river = false;
#elif defined(WATER_RIVER)
  const bool river = true;
#else
  bool river = uRiver > 0.5;
#endif
  if (!river && v < 0.02) discard;
  // The unexplored's cloud here (laid over the water at the end; COMMON cloudLay).
  float kC = cloudKnown(m, true);
  vec4 bwC = vec4(0.5);
  vec2 crC = vec2(0.0, 1.0);
  // (The billows once, for the unexplored's cloud here and for the mist over remembered water at
  // the end: each call is a copy of the function in the compiled shader, docs/R3D.md §11.1.)
  bool misty = !river && v < 0.97 && uFogWar > 0.0;
  if (kC < 0.97 || misty) bwC = cloudBillow(m);
  if (kC < 0.97) crC = cloudCover(m, bwC, kC, river ? 0.0 : 1.0);
  // Under the whole cloud, the cloud alone (none of the water's work: the unknown beside known
  // water draws it, its floor not yet above the surface).
  if (crC.x >= 0.999) {
    oColor = vec4(cloudColour(cloudMap(vWorld), bwC), 0.0);
    oND = vec4(normalize((uView * vec4(0.0, 1.0, 0.0, 0.0)).xyz), -(uView * vec4(vWorld, 1.0)).z);
    oEmit = vec4(0.0, 0.0, 0.0, -1.0);
    return;
  }
  float t = uTime;
  // Water in sight moves; remembered water calms: its surface lies flat, without glitter or the
  // surf's breathing (only the slow drift of what it mirrors goes on, as cloud shadows drift over
  // remembered land). Across the frontier the moving and the calm values are mixed, never the time
  // itself (a time scaled by the fog would shear the waves further every second).
  float live = smoothstep(0.62, 0.97, v);
  float tl = live > 0.0 ? t : 0.0;    // the drifts' time: at rest where remembered
#ifdef CALM_FADE
  // (The HD-2D mode, Map3D.waterDefines.) Across the frontier each drift fades toward its mean --
  // the moving one out of sight, the resting one into the remembered side -- instead of being
  // mixed with the other: one of each, not two (the drifts are a sixth of the shader Direct3D's
  // compiler takes, docs/R3D.md §11.1). The frontier's water calms in a narrow strip.
  const bool band = false;
  float calm = live > 0.0 ? live : 1.0 - smoothstep(0.52, 0.62, v);
#else
  bool band = live > 0.0 && live < 1.0; // the frontier: the moving and the resting values mixed
#endif
  // The drifts below are worked out by one copy of each function, in a loop of one pass, or two on
  // the frontier (the moving value, then the resting one): written out twice, they made the shader
  // about a fifth longer, and FXC's time grows about with its square (docs/R3D.md §11.1).
  int passes = band ? 2 : 1;
  // The sea floor's depth, read through a warp and averaged over a small footprint, so the
  // colour bands of the shelf follow soft, irregular contours instead of the plot grid.
  // Only samples under water count: around a small lake most of the footprint is dry land, which
  // read as shallows everywhere (a pale salt pan instead of a lake).
  vec2 wq = m + (vec2(mnoise(m, 0.8), mnoise(m + 9.0, 0.8)) - 0.5) * 0.7;
  float near = GROUND_H(mapUV(m));
  float gsum = 0.0, gw = 0.0;
  float gt[4];
  for (int k = 0; k < 4; k++) {
    vec2 o = vec2(k == 1 ? 0.35 : k == 3 ? -0.35 : 0.0, k == 0 ? 0.35 : k == 2 ? -0.35 : 0.0);
    float g = GROUND_H(mapUV(wq + o));
    gt[k] = g;
    // Fade each tap's weight continuously across the waterline (F20): the hard step() made a tap
    // snap in or out as it crossed the shore, so depth jumped into hard-edged polygonal facets in
    // lakes and on the shelf. The fallback to the centre sample blends by the missing weight too.
    float wet = smoothstep(0.0, 0.03, vWorld.y - g);
    gsum += g * wet;
    gw += wet;
  }
  float rest = max(0.0, 1.0 - gw);
  float ground = (gsum + near * rest) / (gw + rest);
  float depth = max(0.0, vWorld.y - mix(near, ground, smoothstep(0.0, 0.08, vWorld.y - near)));
  // How steeply the floor shelves (height per plot, over the same footprint): the rollers break
  // only where it rises toward a shore.
  float shelf = length(vec2(gt[1] - gt[3], gt[0] - gt[2])) / 0.7;

  // The current's direction (rivers): from how the downstream distance changes over the screen,
  // solved back into map space. Derivatives first, outside any branch.
  vec2 dmx = dFdx(m), dmy = dFdy(m);
  float dax = dFdx(vExtra.y), day = dFdy(vExtra.y);
  float det = dmx.x * dmy.y - dmx.y * dmy.x;
  vec2 flow = abs(det) > 1e-12 ? vec2(dmy.y * dax - dmx.y * day, dmx.x * day - dmy.x * dax) / det : vec2(0.0, 1.0);
  flow = normalize(flow + vec2(1e-6, 0.0));
  vec2 side = vec2(flow.y, -flow.x);
  float gaa = length(fwidth(m * 8.0));
  float ppx = max(length(dmx), length(dmy)); // plots per pixel
  // A river's water ends at its wandering edge (riverEdge), rounded past the ribbon's ends (a
  // source, a confluence); beyond it the bank under the ribbon shows. 'across' is in RIVER_HALFs.
  float across = length(vec2(vExtra.x, vFlow.y));
  float edgeAA = max(fwidth(across), 1e-4);
  float inEdge = river ? riverEdge(m) - across : 1.0;
  float inWater = smoothstep(-edgeAA, edgeAA, inEdge);
  // A river's mouth over the land's face (rivers.js: vExtra.z from SHEET on): the falling sheet
  // (sheetT 0 at its lip to 1 at its foot, else -1), and the pool of churned water it falls in
  // (poolT 0 at the foot to 1 at its rim, else -1), which breaks up into flecks toward its rim.
  bool falls = river && vExtra.z > 1.5;
  bool pool = river && vExtra.z > 2.7;
  float sheetT = falls && !pool ? clamp((vExtra.z - ${SHEET.toFixed(1)}) / ${SHEET_SPAN.toFixed(1)}, 0.0, 1.0) : 0.0;
  float tFall = v > 0.62 ? uTime : 0.0;
  float churn = 0.0, strand = 0.0;
  if (falls && !pool) {
    // Strands drawn out down the fall, running fast; its sides and its foot fray along them.
    strand = pnoise(vec2(vExtra.x * 8.0, vExtra.y * 2.2 - tFall * 2.2), vec2(4096.0)) * 0.6
           + pnoise(vec2(vExtra.x * 21.0 + 4.0, vExtra.y * 3.5 - tFall * 2.9), vec2(4096.0)) * 0.4;
    inEdge -= sheetT * 0.3 * (1.0 - strand);
    if (inEdge < 0.0 || strand < 0.45 * smoothstep(0.72, 1.0, sheetT)) discard;
  }
  if (pool) {
    // Patches carried outward and flecks turning on the spot: dense at the foot, a few at the rim.
    float r = clamp(vExtra.z - ${POOL.toFixed(1)}, 0.0, 1.0);
    churn = mnoise(m + vec2(0.0, tFall * 0.06) + 3.3, 9.0) * 0.45 + mnoise(m - vec2(tFall * 0.09, 0.0), 23.0) * 0.35
          + pnoise(vec2(vExtra.x * 3.0, vExtra.y * 9.0 - tFall * 1.3), vec2(4096.0)) * 0.2;
    float cover = (1.0 - r) * (1.0 - smoothstep(0.45, 1.2, abs(vExtra.x)));
    churn += 0.62 * cover - 0.5;
    if (churn < 0.13) discard;
    inEdge = 1.0;
    inWater = 1.0;
  }
  // A river along the edge of the unexplored: the blank's parchment covers its far half (no water
  // is drawn on an unrevealed plot).
  if (river) inWater *= smoothstep(0.18, 0.32, v);
  if (inWater <= 0.0) discard;
  // How steeply a river runs down its bed (vExtra.w: its drop a plot, carried on a little past the
  // foot, scene.js riverFall; on level land up to about 0.2). Where it falls steeply, white water,
  // its edges broken (the drop changes from one row of the ribbon to the next: a straight line
  // across; the noise only lowers it, so level land stays clear); and from a gentler slope on, no
  // collars or wakes found from the depth (below).
  float steep = river ? smoothstep(0.15, 0.3, vExtra.w) : 0.0;
  float fall = river ? smoothstep(0.24, 0.45, vExtra.w - pnoise(vec2(vExtra.x * 2.5, vExtra.y * 6.0), vec2(4096.0)) * 0.2) : 0.0;

  // The surface normal: the sea's swell and ripples, or a river's current (map y runs along -z).
  vec3 n;
  if (river) {
    float u = vExtra.x, s = vExtra.y, e = 0.02;
    float h0 = riverH(u, s, t);
    vec2 g = flow * (riverH(u, s + e, t) - h0) / e + side * (riverH(u + e * 8.0, s, t) - h0) / e;
    n = normalize(vec3(-g.x * 0.03, 1.0, g.y * 0.03));
  } else {
#ifdef GRAD_NORMALS
    vec2 g = seaHD(m, t).yz;
    n = normalize(vec3(-g.x * 0.035, 1.0, g.y * 0.035));
#else
    float e = 0.025;
    float h0 = seaH(m, t);
    n = normalize(vec3(-(seaH(m + vec2(e, 0.0), t) - h0) / e * 0.035, 1.0, (seaH(m + vec2(0.0, e), t) - h0) / e * 0.035));
#endif
  }
  n = normalize(mix(vec3(0.0, 1.0, 0.0), n, live));
  vec3 V = normalize(uEye - vWorld);
  float zW = -(uView * vec4(vWorld, 1.0)).z;
  vec2 res = vec2(textureSize(uSceneColor, 0));
  vec2 uv = gl_FragCoord.xy / res;

  // --- Seen through the water: the floor (and what is under the surface: a hull, a pier's legs),
  // bent by the waves and dimmed and tinted by the water it is seen through -- clear over a sandy
  // shelf, then turquoise, then lost in the deep's own colour. The path through the water is the
  // depth behind it less the surface's (the scene grabbed before the water). Only the waves' tilt
  // bends it (a flat surface is seen straight through), and less in the shallows, so the waterline
  // does not swim.
  vec3 nv = (uView * vec4(n.x, 0.0, n.z, 0.0)).xyz;
  vec2 ruv = uv + nv.xy * (0.9 / max(zW, 1.0)) * smoothstep(0.0, 0.1, depth) * uRefract;
  float fz = texture(uSceneND, ruv).w;
  // Never bend something standing in front of the water into it (a bank, a ship's side).
  if (fz < zW) { ruv = uv; fz = texture(uSceneND, uv).w; }
  float path = fz > 0.0 ? max(0.0, fz - zW) : 4.0;
  // The far zooms draw the ground coarse (LOW_RES), which flattens a lake's bowl into a shallow
  // pyramid: there, never let the water read clearer than its true bed (uHeight) allows.
  path = max(path, uCoarse * depth / max(V.y, 0.3));
  vec3 floorCol = texture(uSceneColor, ruv).rgb;
  // Sand under the sea is wet, darker from the very waterline: the shore keeps a crisp edge.
  if (!river) floorCol *= mix(1.0, 0.65, smoothstep(0.0, 0.008, depth));
  // A river carries silt: it closes over its bed sooner than the clear sea over the shelf. Even at
  // the waterline the water tints what it covers.
  vec3 T = exp(-vec3(22.0, 10.0, 7.5) * (path + (river ? 0.012 : 0.06)) * (river ? 4.0 : 1.0)) * uRefract;
  // The water's own colour where it is deep (scattered light): teal over the shelf to indigo.
  float dcol = river ? 0.2 + path * 1.5 : depth;
  vec3 body = mix(srgb(vec3(0.15, 0.45, 0.45)), srgb(vec3(0.07, 0.3, 0.4)), smoothstep(0.0, 0.12, dcol));
  body = mix(body, srgb(vec3(0.05, 0.17, 0.34)), smoothstep(0.12, 0.4, dcol));
  float bmv[2];
  for (int k = 0; k < passes; k++) bmv[k] = bodyAt(m, k == 0 ? tl : 0.0);
  float bm = band ? mix(bmv[1], bmv[0], live) : bmv[0];
#ifdef CALM_FADE
  bm = mix(1.0, bm, calm);
#endif
  body *= bm;
#ifdef SHORE_FIELD
  // Turquoise shoals against a deeper, ink-blue channel. The broad mottle
  // breaks up the flat colour of the distant water without moving its coast.
  body *= mix(vec3(0.55, 1.16, 1.02), vec3(0.5, 0.62, 0.73), smoothstep(0.04, 0.35, dcol));
  body *= clamp(1.0 + (bm - 1.0) * 1.4, 0.65, 1.45);
#endif
  float sun;
  vec3 Lb = lightAt(vec3(0.0, 1.0, 0.0), vWorld, 1.0, sun);
  body *= Lb * 0.7 + 0.1;
  if (river) {
    // A river is painted, not seen into: bright turquoise by its banks, through cerulean, to a deep
    // blue down the middle of its channel (riverDeep), lit by the light's value only (the warm sun
    // would turn it green) -- in shade it darkens without losing its blue.
    float rdv[2];
    for (int k = 0; k < passes; k++) rdv[k] = riverDeep(vExtra.x, vExtra.y, vFlow.x, k == 0 ? tl : 0.0);
    float rd = band ? mix(rdv[1], rdv[0], live) : rdv[0];
#ifdef CALM_FADE
    float u4 = vExtra.x * vExtra.x;
    rd = mix(clamp(1.0 - u4 * u4 - clamp(-vExtra.x * vFlow.x * 0.25, 0.0, 0.5), 0.0, 1.0), rd, calm);
#endif
    vec3 rc = mix(srgb(vec3(0.34, 0.64, 0.72)), srgb(vec3(0.2, 0.48, 0.62)), smoothstep(0.1, 0.5, rd));
    rc = mix(rc, srgb(vec3(0.11, 0.3, 0.47)), smoothstep(0.55, 0.95, rd));
    body = rc * (lum(Lb) * 0.7 + 0.1) * bm;
    T *= 0.5;
  }

  // --- The mirror: what stands round the water (the reflected ray marched through the grabbed
  // scene's depth), else the sky and its drifting clouds. Painted, not mirror-sharp: three taps
  // down the screen, and the ripples break it into strokes.
  vec3 R = reflect(-V, n);
  vec3 sky = skyRefl(vWorld, R);
  vec3 hitCol = vec3(0.0);
  float hit = 0.0;
  if (uReflect > 0.0 && R.y > 0.0) {
    float s = 0.0;
    float st = 0.05 + zW * 0.0035;
    for (int i = 0; i < 20; i++) {
      s += st * (1.0 + float(i) * 0.15);
      vec3 Q = vWorld + R * s;
      vec4 cq = uViewProj * vec4(Q, 1.0);
      vec2 q = cq.xy / cq.w * 0.5 + 0.5;
      if (q.x < 0.0 || q.x > 1.0 || q.y < 0.0 || q.y > 1.0) break;
      float zq = -(uView * vec4(Q, 1.0)).z;
      float zs = texture(uSceneND, q).w;
      if (zs > 0.0 && zq > zs + 0.01 && zq - zs < 0.3 + s * 0.4) {
        vec2 dy = vec2(0.0, 2.0 / res.y);
        hitCol = texture(uSceneColor, q).rgb * 0.5 + (texture(uSceneColor, q - dy).rgb + texture(uSceneColor, q + dy).rgb) * 0.25;
        hit = smoothstep(0.0, 0.06, min(min(q.x, 1.0 - q.x), min(q.y, 1.0 - q.y))) * (1.0 - smoothstep(1.5, 4.0, s)) * uReflect;
        break;
      }
    }
  }
  // How much the surface mirrors. Fresnel would make it all but nothing from up here; painted
  // water mirrors its sky and banks plainly, more toward the horizon, broken by the ripples into
  // level strokes (warped so they do not run in ruled lines, drifting) -- along the current on a
  // river.
  float fres = pow(1.0 - max(dot(n, V), 0.0), 3.0);
  vec2 bw = (vec2(mnoise(m, 1.1), mnoise(m + 5.3, 1.1)) - 0.5) * 0.5;
  float brv[2];
  for (int k = 0; k < passes; k++) brv[k] = brkAt(m, bw, river, vExtra.xy, k == 0 ? tl : 0.0);
  float brk = band ? mix(brv[1], brv[0], live) : brv[0];
#ifdef CALM_FADE
  brk = mix(0.5, brk, calm);
#endif
  // The deep mirrors less, and its own blue tints what it mirrors: ocean must stay darker than the
  // shelf, coast against open sea read by value. A river a little too: it must read darker than
  // its banks.
  float dk = river ? 0.3 : smoothstep(0.12, 0.4, dcol);
  sky *= mix(vec3(1.0), vec3(0.45, 0.7, 1.1), dk);
  float rw = clamp(mix(mix(river ? 0.08 : 0.15, 0.04, dk), 0.85, fres) * mix(0.3, 1.45, smoothstep(0.25, 0.8, brk)), 0.0, 0.85);
  rw *= mix(1.0, 0.6, dk);

  // --- Glitter: the ripples' small steep facets catch the sun and flash -- short bright marks
  // along the swell, twinkling; in the sun only (not in a cast or a cloud's shadow), in sight only.
  // As the zoom shrinks the cells, each glint keeps about a pixel's width (it widens across its
  // cell) and fades out only once even its length would be a few pixels.
  vec3 H = normalize(V + uSunDir);
  float glit = 0.0;
  float thin = max(1.0, gaa / 0.1);
  float glod = 1.0 - smoothstep(0.3, 0.45, gaa);
  float share = mix(0.35, 0.5, smoothstep(0.1, 0.25, gaa));
  // Only along the swell's crests, in broad drifting patches.
  float crest = river ? 0.6 : smoothstep(0.5, 0.78, mstroke(m - SWELL * t * 0.08, 2.6, 4.5)) * smoothstep(0.3, 0.6, mnoise(m - SWELL * t * 0.03, 0.35));
  if (glod > 0.0 && sun > 0.05 && live > 0.0 && crest > 0.0) {
    vec2 gp = m * 8.0;
    vec2 gi = floor(gp), gfr = fract(gp);
    // Periodic over a wrapping map's width, like every pattern on the map (no seam).
    vec2 gP = vec2(uWrapX > 0.5 ? max(1.0, floor(uMapSize.x * 8.0 + 0.5)) : 1e6, 1e6);
    for (int y = -1; y <= 1; y++) {
      for (int x = -1; x <= 1; x++) {
        vec2 g = vec2(float(x), float(y));
        vec2 cell = mod(gi + g, gP);
        vec2 o = g + hash22(cell) - gfr;
        float ph = t * 1.3 + hash12(cell + 2.9) * 9.0;
        if (hash12(cell + 5.5) > share) continue;
        vec2 tilt = (hash22(cell + floor(ph) * 7.13) - 0.5) * 1.7;
        float spec = pow(max(dot(normalize(vec3(tilt.x, 1.0, -tilt.y)), H), 0.0), 140.0);
        // Each glint its own length, width and slant: not a row of stamped lozenges.
        float sz = mix(0.7, 1.4, hash12(cell + 8.1));
        float wd = thin * mix(0.7, 1.3, hash12(cell + 11.3));
        float ang = (hash12(cell + 4.7) - 0.5) * 0.5;
        vec2 orot = vec2(cos(ang) * o.x - sin(ang) * o.y, sin(ang) * o.x + cos(ang) * o.y);
        float shape = 1.0 - smoothstep(0.1, 0.22, length(orot * vec2(0.38 / sz, 1.7 / wd)));
        glit = max(glit, spec * shape * sin(fract(ph) * PI));
      }
    }
    glit *= sun * live * glod * crest;
  }

  // --- Surf: the swash runs up the beach and draws back (a slow breathing), its foam a lace;
  // rollers come in from offshore and break into it. A river: lace along its banks and flecks
  // carried down mid-channel.
  float lcv[2];
  for (int k = 0; k < passes; k++) lcv[k] = laceAt(m, k == 0 ? tl : 0.0);
  float lace = band ? mix(lcv[1], lcv[0], live) : lcv[0];
#ifdef CALM_FADE
  lace = mix(0.3, lace, calm);
#endif
  float sph = mnoise(m, 1.3) * 6.2831;
  float swash = 0.03 + 0.016 * mix(sin(sph), sin(t * 0.8 + sph), live);
  float shore = 1.0 - smoothstep(swash * 0.35, swash, depth);
  // Rollers follow the depth's contours, so only where the floor shelves toward a shore (over a flat
  // or bumpy floor the contours close into rings offshore), and not once they would be hairlines.
  float rph = depth * 70.0 + mnoise(m, 2.0) * 3.0;
  float roll = mix(smoothstep(0.72, 1.0, sin(rph)), smoothstep(0.72, 1.0, sin(rph + t * 1.5)), live);
  roll *= smoothstep(0.012, 0.03, depth) * (1.0 - smoothstep(0.05, 0.11, depth));
  roll *= smoothstep(0.08, 0.2, shelf) * (1.0 - smoothstep(0.8, 1.6, fwidth(rph)));
  // ... and only where the floor keeps rising toward land across the pixel's neighbourhood (a
  // bump's flank rises one way and falls the other: its contours would close into a lens).
  vec2 up = normalize(vec2(gt[1] - gt[3], gt[0] - gt[2]) + vec2(1e-6, 0.0));
  float hA = GROUND_H(mapUV(m + up * 0.15)), hB = GROUND_H(mapUV(m - up * 0.15));
  roll *= smoothstep(0.0, 0.006, hA - near) * smoothstep(0.0, 0.006, near - hB);
  // The edge of the unexplored is no coast: the unknown's floor stands above the sea (world.js
  // BASE), so the water shallows against it, but surf there would say land. None under the cloud,
  // nor where it is near (the floor's lookup is warped up to ~0.45 plot).
  float knownC = smoothstep(0.88, 0.97, kC);
  float foam = clamp(shore * mix(0.6, 1.0, lace) + roll * mix(0.35, 0.8, lace) * 0.6, 0.0, 1.0) * knownC;
  // Where something breaks the surface out on the water (a hull, a pier, a rock offshore): a collar
  // of foam lapping at its waterline. Read from the grabbed scene in a small ring round the pixel
  // (a few pixels, constant in the world): a surface standing at the water's own depth there is
  // something crossing the waterline -- which the floor's depth alone does not show. Not at the
  // beach (the surf has it).
  // On a river, a rock or a pier in the stream (not its own bank: the edge has its lace below).
  // Not where it runs steeply: the test (and the wake's below) takes the water for level over a
  // bed well beneath it, and on a slope the ground's coarse mesh comes up to the surface, so both
  // found the bed itself all over the slope and traced their lace on it as a net of white cracks.
  float contact = 0.0;
  {
    float rr = (river ? 0.045 : 0.06) / max(zW, 1.0);
    for (int k = 0; k < 6; k++) {
      float a = float(k) * 1.0472;
      float zs = texture(uSceneND, uv + vec2(cos(a) * res.y / res.x, sin(a)) * rr).w;
      contact = max(contact, 1.0 - smoothstep(0.006, 0.03, abs(zs - zW)));
    }
    contact *= (river ? smoothstep(0.08, 0.3, inEdge) * (1.0 - steep) : smoothstep(0.03, 0.08, depth)) * knownC;
  }
  float lph = mnoise(m, 4.0) * 6.2831;
  float lap = 0.75 + 0.25 * mix(sin(lph), sin(t * 2.1 + lph), live);
  foam = max(foam, contact * mix(0.5, 1.0, lace) * 0.85 * lap);
  if (river) {
    // Streaks and swirls carried down the current, white water on the outside of the bends
    // (riverFoam); a broken lace along the banks; a collar round what stands in the stream.
    float rfa = ppx / ${RIVER_HALF.toFixed(3)}; // u across a pixel (u counts RIVER_HALFs, world.js)
    float rfv[2];
    for (int k = 0; k < passes; k++) rfv[k] = riverFoam(vExtra.x, vExtra.y, vFlow.x, k == 0 ? tl : 0.0, rfa);
    float rf = band ? mix(rfv[1], rfv[0], live) : rfv[0];
#ifdef CALM_FADE
    rf *= calm;
#endif
    float tr = live > 0.0 ? t : 0.0;
    float bk = pnoise(vec2(vExtra.x * 3.0, vExtra.y * 5.0 - tr * 0.3), vec2(4096.0));
    if (band) bk = mix(pnoise(vec2(vExtra.x * 3.0, vExtra.y * 5.0), vec2(4096.0)), bk, live);
#ifdef CALM_FADE
    bk = mix(0.5, bk, calm);
#endif
    float edgeLace = (1.0 - smoothstep(0.0, 0.1 + 0.08 * bk, inEdge)) * smoothstep(0.35, 0.75, bk) * mix(0.5, 1.0, lace);
    // White water trailing downstream of what stands in the stream (a rock, a reed bed, a pier):
    // looking upstream, a surface at the water's level or just above it, not the bank.
    float wake = 0.0;
    vec3 up3 = vec3(-flow.x, 0.0, flow.y);
    for (int k = 1; k <= 4; k++) {
      vec3 Q = vWorld + up3 * (0.035 * float(k));
      vec4 cq = uViewProj * vec4(Q, 1.0);
      float zq = -(uView * vec4(Q, 1.0)).z;
      float zs = texture(uSceneND, cq.xy / cq.w * 0.5 + 0.5).w;
      float d = zq - zs;
      wake = max(wake, smoothstep(-0.006, 0.0, d) * (1.0 - smoothstep(0.05, 0.1, d)) * (1.1 - 0.2 * float(k)));
    }
    wake *= smoothstep(0.0, 0.2, inEdge) * smoothstep(0.15, 0.55, lace + 0.4 * rf) * (1.0 - steep);
    // A steep stretch: the falling water white, streaked along the current and running fast,
    // churned on in the pool at its foot.
    float sheet = pnoise(vec2(vExtra.x * 5.0, vExtra.y * 1.4 - tr * 2.2), vec2(4096.0));
    if (band) sheet = mix(pnoise(vec2(vExtra.x * 5.0, vExtra.y * 1.4), vec2(4096.0)), sheet, live);
#ifdef CALM_FADE
    sheet = mix(0.5, sheet, calm);
#endif
#ifdef SHORE_FIELD
    float plunge = pnoiseA(vec2(vExtra.x * 10.3, vExtra.y * 5.1 - tl * 2.8), vec2(4096.0));
    float white = fall * mix(0.29, 1.0, smoothstep(0.26, 0.76, 0.45 * sheet + 0.55 * plunge));
    // Irregular spray at the edges, not a net across the river.
    wake *= 0.28;
    contact *= 0.2;
    edgeLace *= 0.85;
#else
    float white = fall * mix(0.45, 1.0, smoothstep(0.35, 0.65, sheet));
#endif
    foam = clamp(max(max(max(rf, white), edgeLace * 0.75), max(contact * smoothstep(0.2, 0.6, lace) * lap, wake * 0.85)), 0.0, 1.0) * knownC;
  }

  // --- Caustics: the waves gather the sun into a drifting net of light on the shallow floor, seen
  // through the water (so only where the floor is seen: T), found where the ray meets the floor.
  // The cells' edges are warped (light gathered by waves runs in curves, not a crazed glaze), and
  // the net dims once its lines would be hairlines: a close-up detail.
  float cLod = mix(0.3, 1.0, 1.0 - smoothstep(0.006, 0.011, ppx));
  float fadeC = smoothstep(0.004, 0.025, depth) * (1.0 - smoothstep(0.1, 0.25, depth));
  if (!river && uCaustics > 0.0 && live > 0.0 && sun > 0.05 && fadeC > 0.0) {
    vec2 fm = mapOf(vWorld - V * min(path, 0.6));
    fm += (vec2(mnoise(fm, 1.7), mnoise(fm + 4.1, 1.7)) - 0.5) * 0.3;
    vec2 ca = mcells(fm + vec2(t * 0.05, t * 0.031), 4.2);
    vec2 cb = mcells(fm + vec2(-t * 0.036, t * 0.047) + 3.7, 5.6);
    float web = (1.0 - smoothstep(0.0, 0.1, ca.y - ca.x)) * 0.6 + (1.0 - smoothstep(0.0, 0.08, cb.y - cb.x)) * 0.5;
    floorCol *= 1.0 + web * fadeC * sun * live * cLod * 1.1 * uCaustics;
  }
  vec3 foamCol = srgb(vec3(0.9, 0.89, 0.83)) * (Lb * 0.32 + 0.08);
  // A river's foam is a cool white, lit by the light's value (it reads against bright turquoise).
  if (river) foamCol = srgb(vec3(0.9, 0.96, 1.0)) * (lum(Lb) * 0.45 + 0.08);

  // --- Together. What the water adds of its own (its body, the sky, foam, glitter) takes the
  // fog of war and the haze; what is seen in it (the floor, a reflected bank) was grabbed with
  // both already applied.
  vec3 own = body * (1.0 - T) * (1.0 - rw) + sky * (1.0 - hit) * rw;
  vec3 seen = floorCol * T * (1.0 - rw) + hitCol * hit * rw;
#if defined(SHORE_FIELD) && !defined(WATER_RIVER)
  // World-anchored broken wavelets. The moving normal bends the ridges in sight only.
  // Vary the weight, not the phase, at the frontier to leave remembered seas still.
  vec2 tile = vec2(max(1.0, floor(uMapSize.x / 3.0 + 0.5)) / uMapSize.x, -0.22);
  vec2 swell = vec2(mnoise(m + 7.3, 0.81), mnoise(m - 2.7, 1.05)) - 0.5;
  vec2 waveUV = m * tile + n.xz * 0.04 * live + swell * 0.09 + vec2(0.045, -0.032) * (brk - 0.5);
  vec4 wave = textureLod(uWaves, waveUV, max(0.0, log2(315.0 / max(1.0, uPx))));
  float wash = wave.a * mix(0.55, 1.0, live);
  // Short flecks of foam towards land, long pools of still indigo in the open sea.
  float shoal = (1.0 - smoothstep(0.035, 0.20, depth + swell.y * 0.059)) * knownC;
  float chop = mix(0.59, 1.37, smoothstep(0.1, 0.6, lum(wave.rgb)));
  vec3 waveCrest = srgb(wave.rgb) * mix(vec3(0.18, 0.24, 0.31), vec3(0.42, 0.84, 0.7), shoal);
  float broken = smoothstep(-0.15, 0.31, swell.x + (bm - 1.0) * 3.1);
  own *= mix(vec3(0.22, 0.43, 0.54), vec3(0.28, 0.91, 0.75), shoal);
  own = mix(own, own * chop + waveCrest * (0.033 + 0.21 * broken), wash);
  seen *= mix(vec3(0.6, 0.72, 0.84), vec3(0.57, 1.0, 0.86), shoal);
  // Break the line of rollers at the cliffs. Foam stays off the unknown edge.
  float fleck = smoothstep(0.40, 0.67, wave.g + (brk - 0.5) * 0.24);
  float breaker = 1.0 - smoothstep(0.015, 0.09, depth);
  float spray = smoothstep(0.44, 0.69, 0.43 * wave.g + brk * 0.57);
  foam = min(1.0, foam * (0.55 + 0.36 * fleck + spray * 0.61) + knownC * breaker * (spray * 0.42 + lace * 0.052));
  // The Rim's current (docs/NAVAL.md, 3.6): along the bottom row the sea runs east in long streaks
  // of foam. Only where the map wraps, as in the rules.
  float southRow = gameRow(m);
  if (uAlong.w > 0.5 && southRow < 1.1) {
    float run = 1.0 - smoothstep(0.7, 1.05, southRow + 0.3 * (swell.x + swell.y));
    vec2 per = vec2(max(1.0, floor(uAlong.z * 1.1 + 0.5)), 4096.0);
    float ax = gameCol(m) * per.x / uAlong.z - t * 0.6;
    float bend = southRow + 0.16 * swell.x + 0.05 * swell.y;
    float s1 = pnoiseA(vec2(ax, bend * 13.0), per);
    float s2 = pnoiseA(vec2(ax * 3.0 - t * 0.5, bend * 27.0 + 5.0), vec2(per.x * 3.0, 4096.0));
    float streak = smoothstep(0.5, 0.78, s1 * 0.6 + s2 * 0.4) * run * knownC;
    own = mix(own, srgb(vec3(0.42, 0.78, 0.9)) * (lum(Lb) * 0.4 + 0.05), streak * 0.6);
    foam = min(1.0, foam + streak * smoothstep(0.45, 0.7, s2) * 0.32);
  }
  glit += smoothstep(0.69, 0.96, wave.g) * live * sun * 0.23 * broken;
  glit *= 0.15 + 1.52 * smoothstep(0.15, 0.56, swell.y + (bm - 1.0) * 3.0);
  // A few small, sharp glints amid the soft reflections. Their positions
  // repeat at the map seam. A still or remembered sea never scintillates.
  if (uPx > 64.0 && live > 0.0 && sun > 0.12) {
    vec2 cell = floor(m * 3.0);
    if (uWrapX > 0.5) cell.x = mod(cell.x, uMapSize.x * 3.0);
    vec2 loc = hash22(cell + 11.5);
    vec2 delta = abs(fract(m * 3.0) - 0.18 - 0.64 * loc);
    float beat = smoothstep(0.62, 1.0, sin(2.3 * t + 17.0 * loc.x));
    float shine = smoothstep(0.46, 0.83, 0.48 + swell.y + (bm - 1.0) * 1.7);
    float star = max(0.0, 1.0 - min(dot(delta, vec2(7.0, 31.0)), dot(delta, vec2(49.0, 8.0))));
    glit += star * star * (0.22 + 2.7 * beat) * shine * live * sun * knownC * smoothstep(64.0, 144.0, uPx);
  }
#endif
#ifdef SHORE_FIELD
  // Let the foam and sun catch the crests in narrow, broken strokes.
  if (river) {
    // Keep white spray on falls, with broken flecks on calmer water.
    float run = pnoiseA(vec2(vExtra.x * 7.7, vExtra.y * 8.0 - tl * 1.72), vec2(4096.0));
    float eddy = smoothstep(0.27, 0.78, brk * 0.32 + run * 0.68);
    foam *= mix(0.14 + 0.26 * eddy, 0.53 + 0.47 * eddy, fall);
    foam = min(1.0, foam + smoothstep(0.85, 1.0, run) * knownC * 0.4);
    own *= mix(vec3(0.20, 0.46, 0.51), vec3(0.48, 0.95, 0.90), eddy);
    own = mix(own * vec3(0.94, 1.08, 0.72) + vec3(0.0, 0.009 * brk, 0.0), own, fall);
    seen *= 0.8 + 0.2 * fall;
  } else {
    foam = min(1.0, foam * 1.21);
  }
#endif
  if (falls) {
    // The sheet: the river's own colour at the lip, torn into white strands as it falls, dark water
    // between them; the pool's patches paler at their hearts. Lit by the light's value, as the
    // river's foam is.
    float white = pool ? smoothstep(0.17, 0.42, churn) : smoothstep(0.4, 0.66, strand + 0.2 * smoothstep(0.0, 0.7, sheetT) - 0.05);
    vec3 clear = (pool ? srgb(vec3(0.42, 0.72, 0.8)) : mix(srgb(vec3(0.16, 0.46, 0.6)), srgb(vec3(0.34, 0.66, 0.76)), smoothstep(0.35, 0.6, strand))) * (lum(Lb) * 0.55 + 0.1);
    own = mix(own, clear, pool ? 1.0 : smoothstep(0.0, 0.3, sheetT));
    foam = mix(foam, white * 0.92, pool ? 1.0 : smoothstep(0.0, 0.25, sheetT));
    seen *= pool ? 0.0 : 0.1;
  }
  own = mix(own, foamCol, foam) + uSunColor * glit * 0.7;
  seen *= 1.0 - foam;
  // (A river runs through the land and takes the land's veil; the sea and the lakes their own.)
  vec3 col = atmosphere(river ? fogOfWar(own, v) : fogSea(own, v), vWorld) + seen;
  // A river's edge: a dark, wet line where the bank's grass hangs over the water, then the bank
  // (the scene under the ribbon) past the wandering edge, antialiased.
  // vExtra.z is 1 where the ribbon runs out over the sea (Scene.buildRivers): there the sea already
  // drawn shows instead, its colours and its surf, along a broken edge.
  float overSea = vExtra.z + 0.3 * (mnoise(m, 6.0) - 0.5);
  if (river) col *= mix(0.62, 1.0, clamp(smoothstep(0.0, 0.07, inEdge) + foam * 0.6, 0.0, 1.0));
  // Out of sight the cloud drifts back over the sea: its billows at part strength over remembered
  // water (thin in their hollows, about half on their puffs), so the remembered sea is the cloud
  // sea's thin edge and not a slab beside it. None over the shallows (the coast, its surf and what
  // lies off it stay drawn) nor on a river. Where it meets the unexplored's cloud the two run
  // together: no pale rim there.
  float mist = misty ? (1.0 - live) * uFogWar * smoothstep(MIST_SHORE.x, MIST_SHORE.y, depth) : 0.0;
  // The unexplored's cloud over the water as over the land (the same field), so the sea dissolves
  // into it at the frontier. (The scene under a river's edge has it already.) One cloud colour for
  // the mist and for it.
  if (mist > 0.0 || crC.x > 0.0) {
    vec3 cc = cloudColour(cloudMap(vWorld), bwC);
    col = mix(col, cc, mist * mix(MIST_COVER.x, MIST_COVER.y, smoothstep(0.36, 0.62, bwC.x)));
    crC.y *= 1.0 - mist;
    col = cloudLayOf(col, cc, bwC, crC);
  }
  if (river) col = mix(texture(uSceneColor, uv).rgb, col, inWater);
  if (river && !falls && overSea > 0.5) discard;
  // The paint filter spares the glitter (it would erase so small a mark); it blooms a little.
  oColor = vec4(col, clamp(glit * 3.0, 0.0, 0.9));
  oND = vec4(normalize((uView * vec4(0.0, 1.0, 0.0, 0.0)).xyz), zW);
  // (The object id -1: the water's mark, by which the HD-2D mood pass grades the water alone --
  // the keep mask cannot tell it from a model's, also 0. No figure's id is negative.)
  oEmit = vec4(uSunColor * glit * 0.35, -1.0);
}`;

// --------------------------------------------------------------------------------------------
// Post passes (full-screen triangle, gl.js FULLSCREEN_VS)

/** Scalable ambient obscurance from view normals and linear depth (half resolution). */
export const SSAO_FS = `
in vec2 vUv;
uniform sampler2D uND;
uniform vec2 uTan; // tan(fov/2) * aspect, tan(fov/2)
uniform float uRadius;
uniform vec2 uTexel;
out vec4 o;
vec3 viewPos(vec2 uv, float d) { return vec3((uv * 2.0 - 1.0) * uTan * d, -d); }
void main() {
  vec4 nd = texture(uND, vUv);
  float d = nd.w;
  if (d <= 0.0) { o = vec4(1.0); return; }
  vec3 n = normalize(nd.xyz);
  vec3 P = viewPos(vUv, d);
  float rPix = uRadius / (d * uTan.y) * 0.5; // radius in uv units (vertical)
  float a0 = hash12(gl_FragCoord.xy) * 6.2831;
  float occ = 0.0;
  const int N = 12;
  for (int i = 0; i < N; i++) {
    float t = (float(i) + 0.5) / float(N);
    float ang = a0 + float(i) * 2.399963;
    vec2 off = vec2(cos(ang), sin(ang)) * rPix * t * vec2(uTan.y / uTan.x, 1.0);
    vec2 uv = vUv + off;
    float sd = texture(uND, uv).w;
    if (sd <= 0.0) continue;
    vec3 S = viewPos(uv, sd);
    vec3 v = S - P;
    float vv = dot(v, v);
    occ += max(0.0, dot(v, n) - 0.004 * d) / (vv + 0.002) * (1.0 - smoothstep(uRadius * uRadius, uRadius * uRadius * 4.0, vv));
  }
  float ao = max(0.0, 1.0 - 2.2 * occ * uRadius / float(N) * 0.5);
  o = vec4(pow(ao, 1.4), d, 0.0, 1.0);
}`;

/** Depth-aware separable blur of the occlusion. */
export const AO_BLUR_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform vec2 uDir;
out vec4 o;
void main() {
  vec4 c = texture(uSrc, vUv);
  float s = c.x, ws = 1.0;
  for (int i = -4; i <= 4; i++) {
    if (i == 0) continue;
    vec4 t = texture(uSrc, vUv + uDir * float(i));
    float w = exp(-float(i * i) / 8.0) * (1.0 - smoothstep(0.0, 0.03 * c.y, abs(t.y - c.y)));
    s += t.x * w;
    ws += w;
  }
  o = vec4(s / ws, c.y, 0.0, 1.0);
}`;

/** Separable gaussian (glow). */
export const BLUR_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform vec2 uDir;
uniform float uSigma;
out vec4 o;
void main() {
  vec4 s = vec4(0.0);
  float ws = 0.0;
  int r = int(ceil(uSigma * 2.5));
  for (int i = -12; i <= 12; i++) {
    if (abs(i) > r) continue;
    float w = exp(-float(i * i) / (2.0 * uSigma * uSigma));
    s += texture(uSrc, vUv + uDir * float(i)) * w;
    ws += w;
  }
  o = s / ws;
}`;

/** The scene's light into display colour: occlusion, glow, exposure, filmic tone curve. Alpha
 *  carries the keep-sharp mask. */
export const COMPOSITE_FS = `
in vec2 vUv;
uniform sampler2D uColor;
uniform sampler2D uAO;
uniform sampler2D uGlow;
uniform float uAOAmount;
uniform float uGlowAmount;
uniform float uExposure;
out vec4 o;
vec3 filmic(vec3 x) {
  // ACES fitted (Narkowicz), gentle toe.
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
  vec4 c = texture(uColor, vUv);
  float ao = mix(1.0, texture(uAO, vUv).x, uAOAmount);
  vec3 col = c.rgb * ao;
  col += texture(uGlow, vUv).rgb * uGlowAmount;
  col = filmic(col * uExposure);
  o = vec4(pow(col, vec3(1.0 / 2.2)), c.a);
}`;

/** The grade: colour balance, saturation, a world-anchored paper grain and a soft vignette. */
export const FINISH_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform sampler2D uND;
uniform float uFigureFilter;
uniform float uGrade;
uniform float uSaturation;
uniform float uContrast;
uniform float uBrightness;
uniform vec3 uShadowGrade;
uniform vec3 uLightGrade;
uniform float uGrain;
uniform float uVignette;
uniform vec2 uTan;
uniform mat4 uInvView;
out vec4 o;

void main() {
  vec4 src = texture(uSrc, vUv);
  vec3 col = src.rgb;
  vec4 nd = texture(uND, vUv);
  if (uGrade > 0.0) {
    float L = dot(col, vec3(0.299, 0.587, 0.114));
    vec3 g = col;
    // Split toning: cool, violet shadows; warm light.
    g = mix(g, g * uShadowGrade + uShadowGrade * 0.02, (1.0 - smoothstep(0.0, 0.45, L)) * 0.35);
    g = mix(g, g * uLightGrade, smoothstep(0.45, 1.0, L) * 0.4);
    float L2 = dot(g, vec3(0.299, 0.587, 0.114));
    g = mix(vec3(L2), g, uSaturation);
    // Brightness: a gamma over the whole picture (1 leaves it), so the darks and the middle values
    // rise together and the lights do not clip.
    g = pow(max(g, vec3(0.0)), vec3(1.0 / uBrightness));
    g = (g - 0.5) * uContrast + 0.5;
    // Paper grain fixed to the world: from the depth, the point on the ground under the pixel.
    if (nd.w > 0.0) {
      vec3 vp = vec3((vUv * 2.0 - 1.0) * uTan * nd.w, -nd.w);
      vec3 wp = (uInvView * vec4(vp, 1.0)).xyz;
      // Periodic over a wrapping map's width.
      bool wr = uWrapX > 0.5;
      vec2 gc = floor(vec2(wp.x, wp.z) * 90.0);
      if (wr) gc.x = mod(gc.x, 90.0 * uMapSize.x);
      float gr = hash12(gc) - 0.5;
      float fib = pnoise(vec2(wp.x * 20.0 + wp.z * 7.0, wp.z * 60.0 - wp.x * 11.0), wr ? vec2(20.0, 11.0) * uMapSize.x : vec2(4096.0)) - 0.5;
      g *= 1.0 + (gr * 0.6 + fib) * uGrain;
    }
    vec2 vc = vUv - 0.5;
    g *= 1.0 - uVignette * smoothstep(0.35, 0.85, length(vc * vec2(1.1, 1.0)));
    col = mix(col, g, uGrade);
  }
  // Alpha now carries how much screen-space filtering to apply. HD-2D's marked figures
  // have already been filtered in sprite space. Keep cities and landmarks between the
  // figures and the surrounding ground. The other modes use full filtering.
  float detail = src.a > 0.99 ? 1.0 : src.a > 0.93 ? 0.65 : 0.0;
  o = vec4(clamp(col, 0.0, 1.0), mix(1.0, uFigureFilter, detail));
}`;

// --------------------------------------------------------------------------------------------
// Overlays: drawn after the post passes, over the finished frame, depth-tested against the scene

/** The ground overlay: territory borders, the political wash, the grid, hovered / selected /
 *  target plots and the path, re-drawn on the terrain mesh (depth equal) or ghosted through what
 *  stands in front (uGhost). */
export const OVERLAY_FS = `
in vec3 vWorld;
in vec3 vNormal;
uniform sampler2D uOwner;
uniform sampler2D uMarks;
uniform sampler2D uTerrain; // (the plot's ground: the seam is weaker on water)
uniform vec3 uOwnerColors[64];
uniform float uBorders;
uniform float uBorderGlow; // the HD-2D mode's glowing borders (0: the painted ink line)
uniform float uBorderTint; // with them, a wash of the owner's colour on the owner's side
uniform float uPolitical;
uniform float uGrid;
uniform float uQuietReach; // softer movement perimeter while the opening party rests
uniform float uGridSeam; // 0: the grid's whole lines; 1: a quiet seam round each plot
uniform float uGhost;
uniform vec4 uHover;
uniform vec4 uSel;
out vec4 o;

int ownerAt(vec2 cell) {
  int w = int(uMapSize.x);
  int h = int(uMapSize.y);
  ivec2 c = ivec2(floor(cell));
  if (uWrapX > 0.5) c.x = ((c.x % w) + w) % w;
  if (c.x < 0 || c.x >= w || c.y < 0 || c.y >= h) return 0;
  return int(texelFetch(uOwner, c, 0).r * 255.0 + 0.5);
}

vec4 marksAt(vec2 cell) {
  int w = int(uMapSize.x);
  int h = int(uMapSize.y);
  ivec2 c = ivec2(floor(cell));
  if (uWrapX > 0.5) c.x = ((c.x % w) + w) % w;
  if (c.x < 0 || c.x >= w || c.y < 0 || c.y >= h) return vec4(0.0);
  return texelFetch(uMarks, c, 0);
}

// Colour c with alpha a laid over dst, both straight alpha.
vec4 overA(vec4 dst, vec3 c, float a) {
  float oa = a + dst.a * (1.0 - a);
  if (oa <= 0.0) return dst;
  return vec4((c * a + dst.rgb * dst.a * (1.0 - a)) / oa, oa);
}

// Distance from point f (in the cell, 0..1) to the cell's edge toward neighbour (dx, dy).
float edgeDist(vec2 f, int dx, int dy) {
  if (dx == 1) return 1.0 - f.x;
  if (dx == -1) return f.x;
  if (dy == 1) return 1.0 - f.y;
  return f.y;
}

void main() {
  // No mark on a sheer face (terrain.js: a face's normals are level): a border's line would run up
  // it as a bar.
  if (abs(vNormal.y) < 0.01) discard;
  vec2 m = mapOf(vWorld);
  vec2 cell = floor(m);
  vec2 f = m - cell;
  // The last terrain chunk is a full CHUNK tall, so the overlay mesh reaches past the map's north
  // edge; those off-map fragments must draw nothing (F15). ownerAt/marksAt already return 0 off the
  // map, but the grid branch has no bounds guard, so without this the grid bleeds over the parchment
  // band when the top row is revealed (uVis clamps to it). Guard once here, mirroring ownerAt.
  int mw = int(uMapSize.x);
  int mh = int(uMapSize.y);
  ivec2 ci = ivec2(floor(cell));
  if (uWrapX > 0.5) ci.x = ((ci.x % mw) + mw) % mw;
  if (ci.x < 0 || ci.x >= mw || ci.y < 0 || ci.y >= mh) discard;
  vec4 acc = vec4(0.0);
  float v = visAt(vWorld);
  if (v < 0.2) discard;
  int me = ownerAt(cell);
  // Borders: a crisp ink line on the edge where the owner changes, and a soft band of the
  // owner's colour inside it.
  if (uBorders > 0.0 && me > 0) {
    vec3 oc = uOwnerColors[me];
    float dmin = 1.0;
    ivec2 dirs[4] = ivec2[](ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1));
    for (int i = 0; i < 4; i++) {
      if (ownerAt(cell + vec2(dirs[i])) != me) dmin = min(dmin, edgeDist(f, dirs[i].x, dirs[i].y));
    }
    // Diagonal neighbours close the corners.
    ivec2 diag[4] = ivec2[](ivec2(1, 1), ivec2(-1, 1), ivec2(1, -1), ivec2(-1, -1));
    for (int i = 0; i < 4; i++) {
      if (ownerAt(cell + vec2(diag[i])) != me) dmin = min(dmin, max(edgeDist(f, diag[i].x, 0), edgeDist(f, 0, diag[i].y)));
    }
    float wob = (mnoise(m, 6.0) - 0.5) * 0.02;
    if (uBorderGlow > 0.0) {
      // A glowing line of magic laid on the land: a hot core in the owner's colour, meandering a
      // little inside the owner's side (so the plot grid does not show in it, and where two
      // realms meet each draws its own colour), its light spilling softly over that side.
      float inset = 0.025 + 0.04 * mnoise(m, 1.3);
      float dl = abs(dmin - inset);
      // Keep the owner's hue beside the brighter selection ring. Give borders their
      // full halo on the political layer, where territory is the subject.
      float core = 1.0 - smoothstep(0.005, 0.016, dl);
      float halo = exp(-max(dmin - inset, 0.0) * 19.0) * smoothstep(0.0, inset, dmin) * mix(0.22, 0.49, uPolitical);
      vec3 hot = mix(oc * 1.1, vec3(1.0, 0.98, 0.94), mix(0.14, 0.3, uPolitical));
      // A wash of the owner's colour over its own side of the edge, under the line: which side of a
      // border is whose.
      if (uBorderTint > 0.0) {
        float wash = (1.0 - smoothstep(0.0, 0.35, dmin)) * 0.21;
        acc = overA(acc, oc, clamp(wash * uBorderTint, 0.0, 1.0) * uBorders);
      }
      acc = mix(acc, vec4(min(oc * 1.2, vec3(1.0)), 1.0), clamp(halo * uBorderGlow, 0.0, 1.0) * uBorders);
      acc = mix(acc, vec4(hot, 1.0), clamp(core * uBorderGlow, 0.0, 1.0) * uBorders);
    } else {
      float line = 1.0 - smoothstep(0.035, 0.06, dmin + wob);
      float band = (1.0 - smoothstep(0.05, 0.24, dmin + wob)) * 0.55;
      acc = mix(acc, vec4(oc, 1.0), band * uBorders);
      acc = mix(acc, vec4(oc * 0.55 + 0.45 * vec3(1.0, 0.95, 0.85) * lum(oc), 1.0), line * uBorders);
    }
  }
  if (uPolitical > 0.0 && me > 0) acc = mix(acc, vec4(uOwnerColors[me], 1.0), 0.42 * uPolitical);
  // The grid: faint lines on the plot edges (the logical board under the painted world), a dark
  // core in a light halo so it reads over the busy painted ground, light or dark.
  if (uGrid > 0.0 && uGridSeam > 0.5) {
    // Or a seam: a thin dark line in the turf round each plot, as in the target, its strength
    // wandering along the edge so that it reads as drawn. Weaker on water (the plot's ground:
    // world.js GROUND, shallows to ocean; or the sea in a land plot's rounded corner, which the
    // mesh lifts to 0.004), and none where the mist lies on remembered sea (WATER_FS) nor on a plot
    // unknown (ground 0) or beside one: it would stand on top of the cloud.
    vec2 d = min(f, 1.0 - f);
    float dm = min(d.x, d.y);
    vec2 px = fwidth(vWorld.xz);
    float aa = max(px.x, px.y);
    if (dm < 0.05) {
      int g = int(texelFetch(uTerrain, ci, 0).r * 255.0 + 0.5);
      float k = ((g >= 10 && g <= 12) || vWorld.y < 0.0045 ? 0.35 * smoothstep(0.62, 0.97, v) : 1.0) * (1.0 - uQuietReach);
      k *= g == 0 ? 0.0 : smoothstep(0.5, 0.95, cloudKnown(m, true));
      float line = 1.0 - smoothstep(0.008, 0.008 + max(aa, 0.006), dm);
      float side = (1.0 - smoothstep(0.012, 0.045, dm)) * 0.3;
      k *= 0.75 + 0.25 * sin((vWorld.x + vWorld.z) * 9.0 + sin(vWorld.x * 3.1 - vWorld.z * 4.3) * 2.0);
      acc = overA(acc, vec3(0.10, 0.11, 0.05), max(line, side) * min(1.0, uGrid) * k);
    }
  } else if (uGrid > 0.0) {
    vec2 d = min(f, 1.0 - f);
    float dm = min(d.x, d.y);
    float core = 1.0 - smoothstep(0.004, 0.014, dm);
    float halo = (1.0 - smoothstep(0.014, 0.03, dm)) * (1.0 - core);
    acc = mix(acc, vec4(1.0, 0.97, 0.88, 1.0), halo * uGrid * 1.2);
    acc = mix(acc, vec4(0.06, 0.05, 0.04, 1.0), core * uGrid * 2.2);
  }
  // Marks (marks texture: r targets, g path, b reachable this turn).
  vec4 mk = marksAt(cell);
  vec2 dd = min(f, 1.0 - f);
  float edge = min(dd.x, dd.y);
  float markW = 0.0;
  if (mk.b > 0.0 && mk.r == 0.0) {
    // Trace one perimeter round the reachable ground. For each axis only
    // the nearer edge can be in the stroke. Attacks keep their own red box.
    bool att = mk.b > 0.75;
    vec3 rc = att ? vec3(1.0, 0.30, 0.19) : vec3(1.0, 0.94, 0.68);
    float d = edge;
    if (!att && edge < 0.065) {
      vec2 dir = step(vec2(0.5), f) * 2.0 - 1.0;
      if (dd.x < 0.065 && marksAt(cell + vec2(dir.x, 0)).b > 0.0) dd.x = 1.0;
      if (dd.y < 0.065 && marksAt(cell + vec2(0, dir.y)).b > 0.0) dd.y = 1.0;
      d = min(dd.x, dd.y);
    }
    float band = 1.0 - smoothstep(att ? 0.035 : 0.012, att ? 0.058 : 0.029, d);
    float strength = att ? 1.0 : 1.0 - uQuietReach;
    acc = overA(acc, rc, att ? 0.20 : 0.045 * strength);
    acc = overA(acc, vec3(0.18, 0.09, 0.03), 0.42 * strength * (1.0 - smoothstep(0.025, 0.055, d)));
    acc = overA(acc, rc, band * 0.93 * strength);
  }
  if (mk.r > 0.0) {
    // A valid target, each plot on its own: a translucent cyan fill and a bright frame inside the
    // plot's edge with a dark rim inside it, so that it reads over forests, hills and units (and
    // through what stands in front at most of its strength, below). Composited "over" in straight
    // alpha (a mix from the empty overlay would darken the ground instead).
    float band = 1.0 - smoothstep(0.045, 0.07, edge);
    float rim = (1.0 - smoothstep(0.07, 0.1, edge)) * (1.0 - band);
    acc = overA(acc, vec3(0.31, 0.89, 1.0), 0.3);
    acc = overA(acc, vec3(0.02, 0.1, 0.16), rim * 0.55);
    acc = overA(acc, vec3(0.72, 0.97, 1.0), band * 0.95);
    markW = 1.0;
  }
  if (mk.g > 0.0) acc = mix(acc, vec4(1.0, 0.92, 0.55, 1.0), 0.22 * mk.g);
  // Hovered and selected plots: a rounded square frame.
  for (int k = 0; k < 2; k++) {
    vec4 p = k == 0 ? uHover : uSel;
    if (p.w <= 0.0) continue;
    vec2 cp = p.xy;
    if (uWrapX > 0.5) cp.x += floor((cell.x - cp.x) / uMapSize.x + 0.5) * uMapSize.x;
    if (cell != cp) continue;
    vec2 q = abs(f - 0.5);
    float r = length(max(q - 0.36, 0.0)) + min(max(q.x, q.y) - 0.36, 0.0) - 0.08;
    float ring = 1.0 - smoothstep(0.0, 0.03, abs(r + 0.015) - (k == 0 ? 0.008 : 0.016));
    vec3 c = k == 0 ? vec3(1.0, 1.0, 0.95) : vec3(1.0, 0.86, 0.3);
    acc = mix(acc, vec4(c, 1.0), ring * (k == 0 ? 0.7 : 1.0));
  }
  acc.a *= mix(1.0, mix(0.35, 0.8, markW), uGhost) * smoothstep(0.2, 0.5, v);
  if (acc.a < 0.003) discard;
  o = vec4(acc.rgb, acc.a);
}`;

/** Units behind scenery (a forest canopy, a house, a hill): their silhouettes in the owner's
 *  colour, drawn where the depth test fails (GREATER), so a unit is never lost from sight. */
export const GHOST_FS = `
in vec3 vWorld;
in vec3 vNormal;
in vec4 vTeam;
in vec4 vTint;
flat in vec4 vMat;
uniform sampler2D uND;
uniform sampler2D uEmitId;
out vec4 o;
void main() {
  // Only where something else stands in front: not the figure's own far side (its object id is
  // the frontmost one here), nor a surface barely nearer.
  ivec2 px = ivec2(gl_FragCoord.xy);
  float frontId = texelFetch(uEmitId, px, 0).a;
  float frontDepth = texelFetch(uND, px, 0).w;
  float depth = -(uView * vec4(vWorld, 1.0)).z;
  if (abs(frontId - vTint.a) < 1.5e-3 || frontDepth > depth - 0.03) discard;
  // Not under the sea's surface (world.js SEA = 0): the water shows a hull there, or hides it.
  if (vWorld.y < 0.0) discard;
  vec3 n = normalize(vNormal);
  if (!gl_FrontFacing) n = -n;
  vec3 V = normalize(uEye - vWorld);
  float rim = pow(1.0 - abs(dot(n, V)), 2.0);
  vec3 c = mix(vTeam.rgb * 0.75, vec3(1.0, 0.97, 0.9), rim * 0.6);
  // A fine diagonal hatching: it reads as "seen through", not as a solid painted figure.
  float hatch = step(0.5, fract((gl_FragCoord.x + gl_FragCoord.y) * 0.25));
  o = vec4(c, (0.38 + 0.4 * rim) * (0.75 + 0.25 * hatch));
}`;

/** Flat overlay meshes laid on the ground (team rings, path lines): colour from the vertex,
 *  ghosted through occluders by the second pass. */
export const MARKER_VS = `
in vec3 aPos;
in vec4 aExtra;
out vec4 vCol;
out vec3 vWorld;
void main() {
  vec3 w = aPos + vec3(uCopyX, 0.0, 0.0);
  vWorld = w;
  vCol = aExtra;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

export const MARKER_FS = `
in vec4 vCol;
in vec3 vWorld;
uniform float uGhost;
out vec4 o;
void main() {
  o = vec4(vCol.rgb, vCol.a * mix(1.0, 0.19, uGhost));
}`;

/** Particles (embers, mana motes, fireflies, smoke): camera-facing soft points. */
export const PARTICLE_VS = `
in vec3 aPos;
in vec4 aExtra; // r, g, b, size
in vec3 aNormal; // velocity-ish: x drift phase, y rise speed, z life offset
out vec4 vCol;
out float vLife;
uniform float uPx; // pixels per world unit at the target distance
void main() {
  float life = fract(uTime * aNormal.y + aNormal.z);
  // Smoke (negative size): rises higher, leans with the wind, swells and thins as it goes.
  bool smoke = aExtra.a < 0.0;
  float size = abs(aExtra.a);
  vec3 p = smoke
    ? aPos + vec3(life * 0.12 + sin(uTime * 0.4 + aNormal.x * 6.28) * 0.03, life * 0.6, -life * 0.05)
    : aPos + vec3(sin(uTime * 0.7 + aNormal.x * 6.28) * 0.06, life * 0.35, cos(uTime * 0.5 + aNormal.x * 4.0) * 0.06);
  vec3 w = p + vec3(uCopyX, 0.0, 0.0);
  vec4 c = uViewProj * vec4(w, 1.0);
  gl_Position = c;
  if (smoke) size *= 0.6 + 1.6 * life;
  gl_PointSize = clamp(size * uPx / max(c.w, 0.1) * 30.0, 1.0, smoke ? 64.0 : 24.0);
  vCol = vec4(aExtra.rgb, smoke ? 0.7 * (1.0 - life) : 1.0);
  vLife = life;
  float v = texture(uVis, vec2(aPos.x, -aPos.z) / uMapSize).r;
  vCol.a *= smoothstep(0.6, 0.95, v);
}`;

export const PARTICLE_FS = `
in vec4 vCol;
in float vLife;
out vec4 o;
void main() {
  vec2 d = gl_PointCoord - 0.5;
  float r = length(d);
  float a = (1.0 - smoothstep(0.15, 0.5, r)) * sin(vLife * 3.14159) * vCol.a;
  if (a < 0.01) discard;
  o = vec4(vCol.rgb * a, a);
}`;

export const BLIT_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
out vec4 o;
void main() { o = texture(uSrc, vUv); }`;

/** A frame drawn smaller than the canvas (render scale under 1: the quality ladder on a slow GPU),
 *  stretched to it and sharpened: each pixel pushed away from the mean of its four neighbours one
 *  source texel away, never past the lightest or darkest of the five, so edges steepen and nothing
 *  rings. uTexel: one source texel (uv). */
export const UPSCALE_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform vec2 uTexel;
uniform float uSharp;
out vec4 o;
void main() {
  vec3 c = texture(uSrc, vUv).rgb;
  vec3 n = texture(uSrc, vUv + vec2(0.0, uTexel.y)).rgb;
  vec3 s = texture(uSrc, vUv - vec2(0.0, uTexel.y)).rgb;
  vec3 e = texture(uSrc, vUv + vec2(uTexel.x, 0.0)).rgb;
  vec3 w = texture(uSrc, vUv - vec2(uTexel.x, 0.0)).rgb;
  vec3 lo = min(c, min(min(n, s), min(e, w)));
  vec3 hi = max(c, max(max(n, s), max(e, w)));
  o = vec4(clamp(c + (c - (n + s + e + w) * 0.25) * uSharp, lo, hi), 1.0);
}`;

// --------------------------------------------------------------------------------------------
// The Sea layer in the world (sealayer.js; docs/NAVAL.md 10, docs/R3D.md §5): drawn after the
// water, before the post passes, into the scene's lit colour (so it is graded, toned and blurred
// as the world is), depth-tested against the scene (ships, land and what stands on the water hide
// it), never writing depth. Each layer's display colour goes through the compose pass's filmic
// curve inverted, as the HD-2D cards' do, so a band in the open comes out as the colour chosen.

const SEA_COMMON = `
uniform float uExposure;
vec3 invFilmic(vec3 y) {
  y = clamp(y, 0.0, 0.96);
  vec3 a = 2.43 * y - 2.51;
  vec3 b = 0.59 * y - 0.03;
  vec3 c = 0.14 * y;
  return (-b - sqrt(max(b * b - 4.0 * a * c, 0.0))) / (2.0 * a);
}
// A display colour as the scene's light (linear HDR), veiled where only remembered.
vec3 seaLit(vec3 display, float vis) {
  return fogOfWar(invFilmic(srgb(display)) / uExposure, vis);
}
// The same colour for the overlay stage (after the post passes: display colour), likewise veiled
// (toward the cloud's body as a display colour, map3d.js CLOUD).
vec3 seaShown(vec3 display, float vis) {
  return pow(fogVeil(srgb(display), vis, srgb(vec3(0.373, 0.471, 0.533))), vec3(1.0 / 2.2));
}
// Either, by the stage drawing (uDisplay 1: the overlay stage).
uniform float uDisplay;
vec3 seaTone(vec3 display, float vis) {
  return uDisplay > 0.5 ? seaShown(display, vis) : seaLit(display, vis);
}
// Premultiplied "over".
void over(inout vec4 acc, vec3 c, float a) {
  a = clamp(a, 0.0, 1.0);
  acc = vec4(c * a, a) + acc * (1.0 - a);
}
`;

/** The sea's planes: a quad over each plot that may draw (sealayer.js: the plots on a sea's edge for
 *  the surface, those under the fog bank for it) at height uLift (the water's surface, or the fog
 *  bank's top) -- not the whole view, so the rest of the screen costs nothing. */
export const SEA_VS = `
in vec3 aPos;
uniform float uLift;
out vec3 vWorld;
void main() {
  vec3 w = aPos + vec3(uCopyX, uLift, 0.0);
  vWorld = w;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

/** The plane's two uses (uMode): 0 the surface, drawn in the overlay stage (after the post passes,
 *  as the borders are: the holders' colours exact, not graded into the water) -- the bands of the
 *  seas' holders along the inside of each sea's boundary, the faint dotted line between seas, the
 *  outline of the sea hovered or whose panel is open; 1 the fog bank over water out of range, in
 *  the scene's light, as thick as the water under the bank is deep (a ship standing in it is
 *  softened, the land above it is not). */
export const SEA_FS = `
in vec3 vWorld;
uniform highp sampler2D uSeaPlots; // per plot: r + 256 g = its sea's id + 1 (0 none); b on its edge
uniform sampler2D uSeaInfo;         // per sea (x = id): row 0 colour a + band code, row 1 colour b + strength
uniform sampler2D uSeaFog;          // per plot, filtered: r the bank's density, g water
uniform sampler2D uSceneND;         // the scene's view normal + linear depth
uniform float uMode;
uniform float uBands;               // 1: the bands and the dotted lines (the Sea layer on)
uniform float uFocus;               // the outlined sea's id + 1, 0 none
uniform vec2 uBandLook;             // width (plots), alpha
uniform vec3 uOutline;
uniform vec3 uFogCol;
uniform vec3 uFogLook;              // alpha, the expected depth of the bank over open water, drift speed
out vec4 o;
${SEA_COMMON}
int seaAt(vec2 cell) {
  int w = int(uMapSize.x);
  int h = int(uMapSize.y);
  ivec2 c = ivec2(floor(cell));
  if (uWrapX > 0.5) c.x = ((c.x % w) + w) % w;
  if (c.x < 0 || c.x >= w || c.y < 0 || c.y >= h) return 0;
  vec4 t = texelFetch(uSeaPlots, c, 0);
  return int(t.r * 255.0 + 0.5) + 256 * int(t.g * 255.0 + 0.5);
}
float edgeDist(vec2 f, int dx, int dy) {
  if (dx == 1) return 1.0 - f.x;
  if (dx == -1) return f.x;
  if (dy == 1) return 1.0 - f.y;
  return f.y;
}
void main() {
  vec2 m = mapOf(vWorld);
  float v = visAt(vWorld);
  if (v < 0.2) discard;
  vec4 acc = vec4(0.0);
  if (uMode > 0.5) {
    // The fog bank: the density over the plots (filtered: it thins over about a plot at the range's
    // edge), broken by a drifting noise, kept off the land, and as thick as the water under it.
    vec2 uv = m / uMapSize;
    vec2 rg = texture(uSeaFog, uv).rg;
    if (rg.r < 0.01) discard;
    float t = uTime * uFogLook.z;
    // (One noise: the bank is the Sea layer's dearest part, docs/R3D.md §11.)
    float n1 = mnoise(m + vec2(t * 0.09, t * 0.035), 0.7);
    float dens = smoothstep(0.2, 0.75, rg.r + (n1 - 0.5) * 0.5);
    dens *= 0.6 + 0.4 * smoothstep(0.3, 0.7, n1);
    dens *= smoothstep(0.45, 0.9, rg.g);
    float sceneD = texelFetch(uSceneND, ivec2(gl_FragCoord.xy), 0).w;
    float myD = -(uView * vec4(vWorld, 1.0)).z;
    float thick = clamp((sceneD - myD) / uFogLook.y, 0.0, 1.0);
    vec3 col = uFogCol * mix(0.9, 1.04, n1);
    over(acc, seaLit(col, 1.0), dens * thick * uFogLook.x * smoothstep(0.2, 0.5, v));
    if (acc.a < 0.003) discard;
    o = acc;
    return;
  }
  vec2 cell = floor(m);
  vec2 f = m - cell;
  int me = seaAt(cell);
  if (me == 0) discard;
  // Only a plot on its sea's edge (sealayer.js marks them: b) draws anything here; the rest of the
  // water leaves at once, before the neighbours are read.
  {
    int w = int(uMapSize.x);
    ivec2 c = ivec2(cell);
    if (uWrapX > 0.5) c.x = ((c.x % w) + w) % w;
    if (texelFetch(uSeaPlots, c, 0).b < 0.5) discard;
  }
  // The nearest edge of the sea (toward any plot not of it: land, another sea, the unknown), with
  // the coordinate along that edge, and the nearest edge toward another sea.
  float dmin = 1.0, dsea = 1.0, along = 0.0, alongSea = 0.0;
  ivec2 dirs[4] = ivec2[](ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1));
  for (int i = 0; i < 4; i++) {
    int n = seaAt(cell + vec2(dirs[i]));
    if (n == me) continue;
    float e = edgeDist(f, dirs[i].x, dirs[i].y);
    float a = dirs[i].x != 0 ? m.y : m.x;
    if (e < dmin) { dmin = e; along = a; }
    if (n != 0 && e < dsea) { dsea = e; alongSea = a; }
  }
  ivec2 diag[4] = ivec2[](ivec2(1, 1), ivec2(-1, 1), ivec2(1, -1), ivec2(-1, -1));
  for (int i = 0; i < 4; i++) {
    int n = seaAt(cell + vec2(diag[i]));
    if (n == me) continue;
    float e = max(edgeDist(f, diag[i].x, 0), edgeDist(f, 0, diag[i].y));
    dmin = min(dmin, e);
    if (n != 0) dsea = min(dsea, e);
  }
  vec4 i0 = texelFetch(uSeaInfo, ivec2(me - 1, 0), 0);
  vec4 i1 = texelFetch(uSeaInfo, ivec2(me - 1, 1), 0);
  int code = int(i0.a * 255.0 + 0.5);
  if (uBands > 0.5 && code > 0) {
    // A soft band of the holder's colour hugging the inside of the boundary: strongest at the
    // boundary, nothing half a plot in; a thin seam where it meets another sea, so two held seas
    // side by side read as two. Contested: the two colours in long dashes along the edge.
    float wob = (mnoise(m, 1.7) - 0.5) * 0.08;
    float k = clamp((dmin + wob) / uBandLook.x, 0.0, 1.0);
    // (Full near the boundary, fading over the rest of the width; a little lighter than the colour
    // itself, so it reads on water of the same hue.)
    float band = (1.0 - smoothstep(0.12, 1.0, k)) * smoothstep(0.0, 0.035, dsea);
    vec3 c = i0.rgb;
    if (code == 3) c = mix(i0.rgb, i1.rgb, smoothstep(0.46, 0.54, abs(fract(along / 1.6) - 0.5) * 2.0));
    c = mix(c, vec3(1.0), 0.2);
    over(acc, seaShown(c, v), band * uBandLook.y * i1.a);
  }
  if (uBands > 0.5 && dsea < 0.06) {
    // The faint dotted line between two seas (three dots a plot).
    float ph = fract(alongSea * 3.0) - 0.5;
    float r = length(vec2(ph / 3.0, dsea));
    float dt = 1.0 - smoothstep(0.016, 0.028, r);
    over(acc, seaShown(vec3(0.9, 0.93, 0.95), v), dt * 0.4);
  }
  if (me == int(uFocus + 0.5)) {
    // The sea hovered (or its panel open): its whole boundary as a thin bright line.
    float line = 1.0 - smoothstep(0.014, 0.034, dmin);
    over(acc, seaShown(uOutline, max(v, 0.9)), line * 0.95);
  }
  acc *= smoothstep(0.2, 0.5, v);
  if (acc.a < 0.003) discard;
  o = acc;
}`;

/** The marks laid on the water: the seas' names (quads lettered from an atlas; in the scene's light),
 *  the lanes (ribbons: dashes flowing toward the home port; the part beyond a cut dotted and faint)
 *  and a cut lane's ring-and-cross (in the overlay stage, uDisplay 1, as the bands). aExtra: colour and alpha; aFlow: (u, v, kind, w) -- kind 0 a name (uv in the
 *  atlas), 1 a lane (u along it in plots, v across -1..1, w the flow's direction), 2 a cut part
 *  (w its half width), 3 a cut's mark (uv -1..1). */
export const SEA_MARK_VS = `
in vec3 aPos;
in vec4 aExtra;
in vec4 aFlow;
out vec3 vWorld;
out vec4 vCol;
out vec4 vFlow;
void main() {
  vec3 w = aPos + vec3(uCopyX, 0.0, 0.0);
  vWorld = w;
  vCol = aExtra;
  vFlow = aFlow;
  gl_Position = uViewProj * vec4(w, 1.0);
}`;

export const SEA_MARK_FS = `
in vec3 vWorld;
in vec4 vCol;
in vec4 vFlow;
uniform sampler2D uNames;
uniform float uNameAlpha;
uniform vec3 uNameCol;
uniform float uLaneMotion;
out vec4 o;
${SEA_COMMON}
void main() {
  float v = visAt(vWorld);
  vec4 acc = vec4(0.0);
  float kind = vFlow.z;
  if (kind < 0.5) {
    // A name, lettered on the water: pale and quiet, on a faint dark halo (the atlas's red) so it
    // reads on bright water; dimmed where only remembered.
    if (v < 0.2) discard;
    vec4 t = texture(uNames, vFlow.xy);
    float k = uNameAlpha * vCol.a * smoothstep(0.2, 0.5, v);
    over(acc, seaLit(vec3(0.03, 0.05, 0.08), v), t.r * 0.32 * k);
    over(acc, seaLit(uNameCol, v), t.a * k);
  } else if (kind < 1.5) {
    // A lane: a dark casing under dashes of the owner's colour, flowing toward the home port.
    float ph = fract((vFlow.x * vFlow.w + uTime * uLaneMotion) / 0.46);
    float dash = smoothstep(0.0, 0.05, ph) * (1.0 - smoothstep(0.52, 0.57, ph));
    float t = abs(vFlow.y);
    float core = (1.0 - smoothstep(0.42, 0.58, t)) * dash;
    float casing = 1.0 - smoothstep(0.78, 1.0, t);
    over(acc, seaTone(vec3(0.05, 0.045, 0.04), 1.0), casing * 0.5 * vCol.a);
    over(acc, seaTone(vCol.rgb, 1.0), core * vCol.a);
  } else if (kind < 2.5) {
    // The part of a cut lane beyond the cut: faint dots.
    float ph = fract(vFlow.x / 0.26) - 0.5;
    float r = length(vec2(ph * 0.26 / vFlow.w, vFlow.y));
    float d = 1.0 - smoothstep(0.55, 0.9, r);
    over(acc, seaTone(vCol.rgb, 1.0), d * 0.6 * vCol.a);
  } else {
    // Where a lane is cut: a dark disc ringed in the cut's colour, a cross in it.
    vec2 uv = vFlow.xy;
    float r = length(uv);
    float disc = 1.0 - smoothstep(0.9, 1.0, r);
    float ring = smoothstep(0.64, 0.72, r) * disc;
    float cr = min(abs(uv.x - uv.y), abs(uv.x + uv.y)) * 0.7071;
    float crs = (1.0 - smoothstep(0.08, 0.14, cr)) * (1.0 - smoothstep(0.42, 0.5, r));
    over(acc, seaTone(vec3(0.06, 0.1, 0.18), 1.0), disc * 0.92);
    over(acc, seaTone(vCol.rgb, 1.0), max(ring, crs));
  }
  if (acc.a < 0.003) discard;
  o = acc;
}`;

// FXAA (Timothy Lottes' console-quality variant): cheap edge anti-aliasing on the finished colour,
// to take the stair-step off silhouettes and stop them crawling when panning
// (F17). Run after the finish pass, before the overlays; the HUD is a separate 2D canvas.
export const FXAA_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform vec2 uTexel;
out vec4 o;
#define FXAA_SPAN_MAX 8.0
#define FXAA_REDUCE_MUL (1.0 / 8.0)
#define FXAA_REDUCE_MIN (1.0 / 128.0)
float flum(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
void main() {
  vec2 t = uTexel;
  vec3 rgbNW = texture(uSrc, vUv + vec2(-t.x, -t.y)).rgb;
  vec3 rgbNE = texture(uSrc, vUv + vec2(t.x, -t.y)).rgb;
  vec3 rgbSW = texture(uSrc, vUv + vec2(-t.x, t.y)).rgb;
  vec3 rgbSE = texture(uSrc, vUv + vec2(t.x, t.y)).rgb;
  vec4 center = texture(uSrc, vUv);
  vec3 rgbM = center.rgb;
  float lNW = flum(rgbNW), lNE = flum(rgbNE), lSW = flum(rgbSW), lSE = flum(rgbSE), lM = flum(rgbM);
  float lMin = min(lM, min(min(lNW, lNE), min(lSW, lSE)));
  float lMax = max(lM, max(max(lNW, lNE), max(lSW, lSE)));
  vec2 dir = vec2(-((lNW + lNE) - (lSW + lSE)), ((lNW + lSW) - (lNE + lSE)));
  float dirReduce = max((lNW + lNE + lSW + lSE) * 0.25 * FXAA_REDUCE_MUL, FXAA_REDUCE_MIN);
  float rcpDirMin = 1.0 / (min(abs(dir.x), abs(dir.y)) + dirReduce);
  dir = clamp(dir * rcpDirMin, vec2(-FXAA_SPAN_MAX), vec2(FXAA_SPAN_MAX)) * t;
  vec3 rgbA = 0.5 * (texture(uSrc, vUv + dir * (1.0 / 3.0 - 0.5)).rgb + texture(uSrc, vUv + dir * (2.0 / 3.0 - 0.5)).rgb);
  vec3 rgbB = rgbA * 0.5 + 0.25 * (texture(uSrc, vUv + dir * -0.5).rgb + texture(uSrc, vUv + dir * 0.5).rgb);
  float lB = flum(rgbB);
  vec3 aa = (lB < lMin || lB > lMax) ? rgbA : rgbB;
  o = vec4(mix(rgbM, aa, center.a), center.a);
}`;
