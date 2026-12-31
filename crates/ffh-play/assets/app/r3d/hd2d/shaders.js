// GLSL of the HD-2D mode (docs/HD2D.md): the sprite cards that stand in the 3D world (the isometric
// renderer's pixel art, facing the camera), their shadows and x-ray ghosts, the light beams over
// mana and towers, and the post passes the mode adds to the 3D pipeline -- the region moods, a wide
// bloom and the tilt-shift blur. The 3D renderer's own shaders
// (../shaders.js, COMMON) supply the noise, light, shadow and fog helpers.

import { SCENE_OUT } from "../shaders.js";

// --------------------------------------------------------------------------------------------
// Sprite cards

/** Maximum lateral travel of the cloth in plots. The force badge clears the whole sweep. */
export const BANNER_SWAY = 0.035;

/** One card per instance, from a unit quad (aPos.x -0.5..0.5 across, aPos.y 0..1 up). The card's
 *  base point (where its feet or its painted ground's front stand) is iPosRot.xyz.
 *    iPosRot  base x, y, z, layer of the sprite array
 *    iScale   width, height (world units), phase, flags (1 flip, 2 banner, 4 shadow caster,
 *             8 fade the painted ground at the foot, 16 scenery, 32 a four-frame idle strip (idleLayout),
 *             64 draped, 128 city or landmark, 256 resource,
 *             512 selected unit, 1024 rear rank, 2048 shade the lower city wall)
 *    iTint    u extent, v extent (of the 256-texel layer; a frame's), object id, glow
 *    iTeam    owner colour, depth bias (toward the eye, world units)
 *    aExtra   (instanced) anchor across the card (0..1: where the base point is), the map point
 *             whose fog of war it takes (x, y), and 1 when that point is given (else the base's)
 *  uMode: 0 the scene (facing the camera, by uLean), 1 the sun's shadow map (an upright card
 *  turned to the sun), 2 the contact shadow (an ellipse draped on the ground). uIdle 1 plays the
 *  idle strips (frame 0, the sprite itself, while the map does not animate). The card is drawn
 *  where it faces the camera, but its depth is that of an upright card at the same base (pulled
 *  toward the eye by the bias): it hides and is hidden as a standing figure would be, and the
 *  ground behind it never cuts into its tilted top. */
export const SPRITE_VS = `
in vec3 aPos;
in vec4 iPosRot;
in vec4 iScale;
in vec4 iTint;
in vec4 iTeam;
in vec4 aExtra;
// (A draped card, flag 64 -- hd2d/sprites.js DRAPE_FLAG: each vertex's place in the world, and how
// far above it, in the card's height, it stands. The painted ground lies on the land.)
in vec4 aWorld;
uniform float uMode;
uniform float uLean;
uniform float uIdle;
uniform sampler2D uHeight;
out vec2 vUv;
out vec2 vCard;
flat out float vLayer;
flat out vec4 vTeam;
flat out float vId;
flat out float vGlow;
out vec3 vTint;
flat out float vVis;
flat out float vKeep;
flat out int vFlags;
flat out float vFade;
out float vDepth;
invariant gl_Position;

// The sun's visibility at a point (the props' shadow map, a few taps): whether a figure stands in
// the shade of a tree or a house. The card is lit as a whole, never by its own shadow.
float sunAt(vec3 wp) {
  if (uShadowOn < 0.5) return 1.0;
  vec4 sp = uShadowMat * vec4(wp, 1.0);
  vec3 c = sp.xyz / sp.w * 0.5 + 0.5;
  if (c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0 || c.z > 1.0) return 1.0;
  float s = 0.0;
  for (int i = 0; i < 5; i++) {
    vec2 o = i == 0 ? vec2(0.0) : vec2(i == 1 ? 1.0 : i == 2 ? -1.0 : 0.0, i == 3 ? 1.0 : i == 4 ? -1.0 : 0.0) * 2.5;
    float d = textureLod(uShadowMap, c.xy + o * uShadowTexel, 0.0).r;
    s += c.z - 0.002 > d ? 0.0 : 1.0;
  }
  return s / 5.0;
}

void main() {
  vec3 base = iPosRot.xyz + vec3(uCopyX, 0.0, 0.0);
  float w = iScale.x, h = iScale.y;
  int flags = int(iScale.w + 0.5);
  bool flip = (flags & 1) != 0;
  bool banner = (flags & 2) != 0;
  bool idle = (flags & 32) != 0;
  // An idle strip's frame: 250 ms each, each figure from its own phase.
  int frame = idle && uIdle > 0.5 ? int(mod(floor(uTime * 4.0 + iScale.z * 4.0), 4.0)) : 0;
  float u = aPos.x + 0.5;
  float ax = u - aExtra.x;
  vec3 right = vec3(1.0, 0.0, 0.0);
  vec3 camUp = vec3(uView[0][1], uView[1][1], uView[2][1]);
  vec3 up = normalize(mix(vec3(0.0, 1.0, 0.0), camUp, uLean));
  float y = aPos.y;
  // A banner's cloth ripples in the wind (the pole, its left eighth, stands still).
  float sway = 0.0;
  if (banner) sway = sin(uTime * 2.3 + iScale.z * 6.2831 - y * 4.0) * ${BANNER_SWAY} * smoothstep(0.15, 0.5, u) * y;
  vec3 p, pu;
  if (uMode > 1.5) {
    // Contact shadow: an ellipse on the ground under the figure, draped on the height field. (An
    // idle frame may have trimmed margins. Keep the same 96-art-pixel contact width.)
    float cw = idle ? w * (96.0 / (256.0 * iTint.x)) : w;
    // A short shadow away from the sun. Boots and wheels share the same
    // footprint, scaled to the visible frame rather than the full idle strip.
    vec2 away = vec2(-uSunDir.x, uSunDir.z);
    vec2 m = vec2(base.x - uCopyX, -base.z) + cw * (0.085 * away + vec2(aPos.x, (aPos.y - 0.5) * 0.47));
    float g = max(0.0, texture(uHeight, m / uMapSize).r);
    p = vec3(m.x + uCopyX, max(g, base.y - 0.04) + 0.012, -m.y);
    pu = p;
    vCard = vec2(aPos.x * 2.0, aPos.y * 2.0 - 1.0);
  } else if (uMode > 0.5) {
    // The sun's shadow map: upright and turned to the sun, so its shadow is the figure's outline.
    vec2 s = normalize(uSunDir.xz + vec2(1e-4));
    right = vec3(-s.y, 0.0, s.x);
    p = base + right * (ax * w + sway) + vec3(0.0, y * h, 0.0);
    pu = p;
    vCard = aPos.xy;
  } else if ((flags & 64) != 0) {
    // Draped: the painted ground below the art's diamond's corners lies on the land at the places
    // the dressing measured (aWorld.w 0), the rest stands from those corners (aWorld.w its height
    // over them). Its depth: an upright card's above the corners, the ground's (pulled a little
    // toward the eye, over the terrain's mesh) below them.
    vec3 g = aWorld.xyz + vec3(uCopyX, 0.0, 0.0);
    p = g + up * (aWorld.w * h);
    pu = g + vec3(0.0, aWorld.w * h, 0.0);
    pu += normalize(uEye - pu) * (iTeam.a + 0.03);
    vCard = aPos.xy;
  } else {
    p = base + right * (ax * w + sway) + up * (y * h);
    pu = base + right * (ax * w + sway) + vec3(0.0, y * h, 0.0);
    pu += normalize(uEye - pu) * iTeam.a;
    vCard = aPos.xy;
  }
  vUv = vec2(flip ? 1.0 - u : u, 1.0 - y) * iTint.xy;
  vLayer = iPosRot.w;
  if (frame != 0) {
    // idleLayout: each dimension holds either one frame or two, in row-major order.
    int cols = iTint.x <= 0.5 ? 2 : 1;
    int rows = iTint.y <= 0.5 ? 2 : 1;
    vUv += vec2(frame % cols, (frame / cols) % rows) * iTint.xy;
    vLayer += float(frame / (cols * rows));
  }
  vTeam = iTeam;
  vId = iTint.z;
  vGlow = iTint.w;
  // Figures and banners get a rim. Painted cities and landmarks take a lighter grade,
  // below the 0.97 mask for modelled towns so they keep their painted edges.
  vFlags = flags;
  bool site = (flags & 128) != 0;
  vKeep = iTeam.a > 0.05 ? 1.0 : site ? 0.95 : 0.9;
  vFade = (flags & 8) != 0 ? 0.2 : 0.0;
  // In sight or remembered as the plot it stands for (a building's foot is on the plot's edge).
  vVis = texture(uVis, (aExtra.w > 0.5 ? aExtra.yz : vec2(iPosRot.x, -iPosRot.z)) / uMapSize).r;
  // Tinted by the light where the figure stands (not re-lit): the sun if it reaches the base, the
  // sky's ambient and the local light pools (towns, lava, mana), relative to full sun on open ground
  // -- so in the open a sprite shows its own painted colours, and in a wood's shade it darkens and
  // cools.
  if (uMode < 0.5) {
    // A tree may stand in the shade while its crown catches the sun. Sample
    // the two heights at the vertices, keeping a single light for each unit.
    bool scenery = (flags & 16) != 0;
    vec3 point = base + vec3(0.0, 0.06 + (scenery ? y * h * 0.94 : 0.0), 0.0);
    float sun = sunAt(point + uSunDir * 0.02);
    if (scenery) sun *= daylight(mapOf(point));
    float k = 0.85;
    vec3 amb = mix(uGroundColor, uSkyColor, 0.75);
    vec3 full = uSunColor * k + amb;
    vec3 pool = texture(uLight, vec2(iPosRot.x, -iPosRot.z) / uMapSize).rgb;
    vec3 here = uSunColor * k * mix(0.32, 1.0, sun) + amb + pool * 0.25;
    vTint = clamp(here / full, vec3(0.3), vec3(1.15));
    // Read cloth and painted roofs even in a forest. Let scenery keep the deep blue shadows.
    if ((flags & 512) != 0) vTint = max(vTint, vec3(1.0, 0.97, 0.94));
    else if (vKeep > 0.93) vTint = max(vTint, vec3(0.78, 0.8, 0.92));
    else if (scenery) {
      float canopy = smoothstep(0.15, 0.60, h);
      vec3 shade = mix(vec3(0.58, 0.74, 1.18), vec3(1.06, 1.01, 0.91), sun);
      shade *= mix(vec3(1.0), mix(vec3(0.45, 0.64, 0.86), vec3(1.25, 1.11, 0.96), y), canopy);
      vTint *= shade * (1.0 + canopy * (0.5 - u) * sun * 0.38);
    } else vTint *= mix(vec3(0.72, 0.81, 1.07), vec3(1.04, 0.97, 0.9), sun);
  } else vTint = vec3(1.0);
  vec4 c = uViewProj * vec4(p, 1.0);
  vec4 cu = uViewProj * vec4(pu, 1.0);
  vDepth = -(uView * vec4(pu, 1.0)).z;
  gl_Position = vec4(c.xy, clamp(cu.z / cu.w, -1.0, 1.0) * c.w, c.w);
}`;

/** Sharp bilinear for enlarged cards, trilinear for reductions. Ease into a narrower blend on
 *  foreground figures as their pixels grow. Keep some interpolation even at maximum zoom so
 *  fractional camera moves don't jump by a whole texel. The colour is premultiplied. */
const SPRITE_SAMPLE = `
uniform highp sampler2DArray uSprites;
const float LAYER_TEXELS = 256.0;
vec4 spriteTexel(vec2 uv, float layer, bool foreground) {
  vec2 tex = uv * LAYER_TEXELS;
  vec2 dx = dFdx(tex), dy = dFdy(tex);
  vec2 duvx = dFdx(uv), duvy = dFdy(uv);
  vec2 fw = max(abs(dx) + abs(dy), vec2(1e-4));
  vec4 c;
  float span = max(fw.x, fw.y);
  if (span < 1.0) {
    vec2 t = tex - 0.5;
    vec2 i = floor(t);
    vec2 f = t - i;
    float blend = foreground ? mix(0.55, 1.0, smoothstep(0.65, 1.0, span)) : 1.0;
    vec2 s = clamp((f - 0.5) / (fw * blend) + 0.5, 0.0, 1.0);
    c = textureLod(uSprites, vec3((i + 0.5 + s) / LAYER_TEXELS, layer), 0.0);
  } else {
    // A slightly finer mip keeps a sword or a face readable at play zoom. Fade back to
    // full filtering for distant stacks, where the same details would sparkle.
    float scale = foreground ? mix(0.84, 1.0, smoothstep(2.5, 5.0, span)) : 1.0;
    c = textureGrad(uSprites, vec3(uv, layer), duvx * scale, duvy * scale);
  }
  return c;
}`;

/** ACES fitted (COMPOSITE_FS's filmic) inverted: the HDR value the compose pass turns into display
 *  colour y, so a sprite in full light comes out of the pipeline as its art's own colour. */
const INV_FILMIC = `
vec3 invFilmic(vec3 y) {
  y = clamp(y, 0.0, 0.96);
  vec3 a = 2.43 * y - 2.51;
  vec3 b = 0.59 * y - 0.03;
  vec3 c = 0.14 * y;
  return (-b - sqrt(max(b * b - 4.0 * a * c, 0.0))) / (2.0 * a);
}`;

export const SPRITE_FS = `
in vec2 vUv;
in vec2 vCard;
flat in float vLayer;
flat in vec4 vTeam;
flat in float vId;
flat in float vGlow;
in vec3 vTint;
flat in float vVis;
flat in float vKeep;
flat in int vFlags;
flat in float vFade;
in float vDepth;
uniform float uExposure;
${SCENE_OUT}
${SPRITE_SAMPLE}
${INV_FILMIC}
void main() {
  oLink = vec4(0.0);
  // Derivatives first, before any discard (undefined in a quad where some pixels have left).
  vec2 ex = dFdx(vUv), ey = dFdy(vUv);
  vec4 t = spriteTexel(vUv, vLayer, vKeep > 0.93);
  if (t.a < 0.5) discard;
  // A building's painted ground thins out toward the card's foot (a dither fixed to the art's own
  // texels, so it holds still as the view moves): it melts into the 3D land instead of ending in
  // the hard edge of the isometric diamond.
  if (vFade > 0.0 && vCard.y < vFade && hash12(floor(vUv * 256.0) + vLayer * 7.0) > vCard.y / vFade) discard;
  vec3 c = t.rgb / t.a;
  // Cool the lower masonry behind a crowded garrison. Leave the skyline
  // alone and catch a little more light on the heads above the front rank.
  if ((vFlags & 2048) != 0) {
    float wall = 1.0 - smoothstep(0.105, 0.44, vCard.y);
    c = mix(c, c * vec3(0.34, 0.435, 0.60) + vec3(0.022, 0.032, 0.066), wall);
  }
  if ((vFlags & 1024) != 0) {
    c = mix(c, c * vec3(1.21, 1.21, 1.19) + vec3(0.056, 0.035, 0.0), smoothstep(0.1, 0.68, vCard.y));
  }
  // A dark rim one screen pixel wide inside the silhouette (from the alpha a pixel away, at the
  // card's own mip level), so a figure reads on any ground, a busy wood included, at any zoom.
  if (vKeep > 0.99) {
    float edge = 0.0, sunward = 0.0;
    for (int i = 0; i < 4; i++) {
      vec2 o = i == 0 ? ex : i == 1 ? -ex : i == 2 ? ey : -ey;
      float rim = 1.0 - smoothstep(0.3, 0.6, textureGrad(uSprites, vec3(vUv + o, vLayer), ex, ey).a);
      edge = max(edge, rim);
      if (i == 1 || i == 2) sunward = max(sunward, rim);
    }
    // Keep the fine detail in small deposits. Reserve the bright gold edge for the
    // selected figures, even when they share the ring with an escort.
    bool deposit = (vFlags & 256) != 0;
    c = mix(c, c * vec3(0.2, 0.16, 0.23), edge * (deposit ? 0.55 : 0.85));
    if ((vFlags & 512) != 0) c = mix(c, vec3(1.0, 0.87, 0.49), sunward * 0.92);
    else c += vec3(0.34, 0.23, 0.08) * sunward * (deposit ? 0.35 : 1.0);
  }
  // The art's colours, in the light where it stands, then veiled where only remembered (fogOfWar).
  vec3 lin = srgb(c) * vTint;
  oColor = vec4(fogOfWar(invFilmic(lin) / uExposure, vVis), vKeep);
  oND = vec4(0.0, 0.0, 1.0, vDepth);
  // Glowing sprites (mana, gems, summons): their bright, saturated pixels feed the bloom.
  float sat = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
  float hot = smoothstep(0.35, 0.8, sat) * smoothstep(0.45, 0.9, max(c.r, max(c.g, c.b)));
  oEmit = vec4(srgb(c) * hot * vGlow * smoothstep(0.5, 0.9, vVis), vId);
}`;

export const SPRITE_SHADOW_FS = `
in vec2 vUv;
flat in float vLayer;
out vec4 o;
${SPRITE_SAMPLE}
void main() {
  if (spriteTexel(vUv, vLayer, false).a < 0.5) discard;
  o = vec4(1.0);
}`;

/** The contact shadow: a soft dark ellipse under a figure, laid over the finished frame. */
export const CONTACT_FS = `
in vec2 vCard;
flat in float vVis;
uniform float uContact;
out vec4 o;
void main() {
  float r = length(vCard);
  float foot = 1.0 - smoothstep(0.22, 0.64, length(vCard + vec2(0.13, -0.15)));
  float a = (0.37 * (1.0 - smoothstep(0.24, 1.0, r)) + 0.24 * foot) * uContact * smoothstep(0.5, 0.9, vVis);
  if (a < 0.004) discard;
  o = vec4(0.04, 0.03, 0.06, a);
}`;

/** A figure behind scenery: its own art, faint and tinted in the owner's colour, where something
 *  else stands in front of it (the 3D figures' GHOST_FS draws a plain silhouette). */
export const SPRITE_GHOST_FS = `
in vec2 vUv;
flat in float vLayer;
flat in vec4 vTeam;
flat in float vId;
in float vDepth;
uniform sampler2D uND;
uniform sampler2D uEmitId;
out vec4 o;
${SPRITE_SAMPLE}
void main() {
  if (vTeam.a < 0.05) discard;
  vec4 c = spriteTexel(vUv, vLayer, true);
  if (c.a < 0.5) discard;
  ivec2 px = ivec2(gl_FragCoord.xy);
  float frontId = texelFetch(uEmitId, px, 0).a;
  float frontDepth = texelFetch(uND, px, 0).w;
  if (abs(frontId - vId) < 1.5e-3 || frontDepth > vDepth - 0.04) discard;
  // A painted town (dress.js TOWN_ID) is as tall as the plot behind it and could hide a whole army:
  // through it the figures and their flag show as they are, a little faint.
  if (frontId > 1.0) {
    o = vec4(c.rgb / max(c.a, 1e-3), 0.82);
    return;
  }
  // (One flat colour ran the figures of a squad and their flag into a single slab.)
  o = vec4(mix(c.rgb / max(c.a, 1e-3), vTeam.rgb * 0.8, 0.3), 0.62);
}`;

// --------------------------------------------------------------------------------------------
// Light beams: a soft column of light over a mana node or a mage's tower, added over the frame.

/** Beams reuse the card's vertex shader (iTint.w = the beam's strength, iTeam.rgb its colour). */
export const BEAM_FS = `
in vec2 vCard;
flat in vec4 vTeam;
flat in float vGlow;
flat in float vVis;
uniform float uBeams;
out vec4 o;
void main() {
  float x = abs(vCard.x) * 2.0;
  float core = exp(-x * x * 9.0);
  float halo = exp(-x * x * 2.2) * 0.45;
  float y = vCard.y;
  // Brightest a little above the ground, fading into the sky; it shimmers slowly.
  float along = smoothstep(0.0, 0.12, y) * (1.0 - smoothstep(0.35, 1.0, y));
  float flicker = 0.85 + 0.15 * sin(uTime * 1.7 + y * 9.0 + vTeam.r * 20.0);
  float a = (core + halo) * along * flicker * vGlow * uBeams * smoothstep(0.6, 0.95, vVis);
  if (a < 0.003) discard;
  vec3 c = mix(vTeam.rgb, vec3(1.0, 0.98, 0.92), core * 0.6);
  o = vec4(c * a, a * 0.5);
}`;

// --------------------------------------------------------------------------------------------
// Post passes

/** The HD-2D compose: the 3D compose (occlusion, glow, exposure, filmic) plus the wide bloom,
 *  added in HDR before the filmic curve. */
export const COMPOSE_FS = `
in vec2 vUv;
uniform sampler2D uColor;
uniform sampler2D uAO;
uniform sampler2D uGlow;
uniform sampler2D uBloom;
uniform float uAOAmount;
uniform float uGlowAmount;
uniform float uBloomAmount;
uniform float uExposure;
out vec4 o;
vec3 filmic(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
// Non-finite: all the exponent's bits set. Tested on the bits, as Direct3D 11's compiler (FXC) folds
// isnan and isinf to false.
bool bad(vec3 c) { return any(equal(floatBitsToUint(c) & uvec3(0x7f800000u), uvec3(0x7f800000u))); }
void main() {
  vec4 c = texture(uColor, vUv);
  // A guard: a non-finite pixel takes its finite neighbours' mean (the 3D renderer's terrain wrote
  // dashed lines of them on a real GPU, spread by its water, until fixed: docs/R3D.md §5.2).
  if (bad(c.rgb)) {
    vec2 px = 1.0 / vec2(textureSize(uColor, 0));
    vec3 s = vec3(0.0);
    float n = 0.0;
    for (int i = 0; i < 8; i++) {
      vec2 o = vec2(i < 3 ? -1.0 : i < 5 ? 0.0 : 1.0, i == 0 || i == 3 || i == 5 ? -1.0 : i == 1 || i == 6 ? 0.0 : 1.0);
      if (i == 4) o = vec2(0.0, 1.0);
      vec3 q = texture(uColor, vUv + o * px * 1.0).rgb;
      if (!bad(q)) { s += q; n += 1.0; }
    }
    c.rgb = n > 0.0 ? s / n : vec3(0.0);
  }
  float ao = mix(1.0, texture(uAO, vUv).x, uAOAmount);
  vec3 col = c.rgb * ao;
  col += texture(uGlow, vUv).rgb * uGlowAmount;
  // Suppress the wide veil over the figure's dark ink, keeping direct glow and the bloom
  // it casts on its surroundings. The same keep mask protects the colours in the mood pass.
  col += texture(uBloom, vUv).rgb * uBloomAmount * (c.a > 0.99 ? 0.33 : c.a > 0.93 ? 0.6 : 1.0);
  col = filmic(col * uExposure);
  o = vec4(pow(col, vec3(1.0 / 2.2)), c.a);
}`;

/** The bloom's source (half resolution): the emission and the brightest of the lit frame. */
export const BRIGHT_FS = `
in vec2 vUv;
uniform sampler2D uColor;
uniform sampler2D uEmit;
uniform float uThreshold;
out vec4 o;
// A stray NaN or infinity in the scene (a lone black pixel after the filmic curve) would spread over
// the blur into a black block: those pixels give no light. Tested on the bits (all the exponent's
// set), as Direct3D 11's compiler (FXC) folds isnan and isinf to false -- and its min() returns 32
// for a NaN, a full-strength glow.
vec3 finite(vec3 c) {
  bool bad = any(equal(floatBitsToUint(c) & uvec3(0x7f800000u), uvec3(0x7f800000u)));
  return bad ? vec3(0.0) : min(c, vec3(32.0));
}
void main() {
  vec3 c = finite(texture(uColor, vUv).rgb);
  float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
  vec3 e = finite(texture(uEmit, vUv).rgb);
  o = vec4(e + c * smoothstep(uThreshold, uThreshold * 1.8, l) * 0.6, 1.0);
}`;

/** The region moods (display colour, before the finish pass's grade): the per-plot mood channels
 *  (uMood: r hell, g corruption, b lush, a gloom; uMood2: r frost, g arcane, b holy, a ash; LINEAR
 *  between plot centres, their lookup warped by noise so a region's edge is organic, not the plot
 *  grid) grade the land under each pixel, found from the depth. Sprites and units (the keep mask, alpha 1) take a lighter grade: they must read on
 *  every ground. */
export const MOOD_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform sampler2D uND;
uniform sampler2D uEmit;
uniform sampler2D uMood;
uniform sampler2D uMood2;
uniform float uMood2On;
uniform vec2 uTan;
uniform mat4 uInvView;
uniform float uMoodAmount;
uniform float uLand;
uniform float uDoom;
uniform float uDusk;
uniform float uFarDepth;
out vec4 o;
vec3 sat(vec3 c, float s) { float l = lum(c); return mix(vec3(l), c, s); }
void main() {
  vec4 src = texture(uSrc, vUv);
  vec3 col = src.rgb;
  vec4 nd = texture(uND, vUv);
  if ((uMoodAmount <= 0.0 && uLand <= 0.0 && uDoom <= 0.0 && uDusk <= 0.0) || nd.w <= 0.0) { o = src; return; }
  vec3 vp = vec3((vUv * 2.0 - 1.0) * uTan * nd.w, -nd.w);
  vec3 wp = (uInvView * vec4(vp, 1.0)).xyz;
  vec2 m;
  // The edges of the world (TERRAIN_FS worldEdge) are left as drawn.
  if (pastEdge(wp, uInvView[3].xyz, m)) { o = src; return; }
  m = vec2(wp.x, -wp.z);
  if (uWrapX > 0.5) m.x = mod(m.x, uMapSize.x);
  // The unexplored's cloud (COMMON cloudCoverAt: the field the scene drew it by) is left as drawn:
  // no mood, land grade, hell crack or end of the world over it.
  // (By water the cloud reaches further: the water's mark, WATER_FS's object id -1.)
  float seaMark = step(texelFetch(uEmit, ivec2(gl_FragCoord.xy), 0).a, -0.99);
  float cloud = cloudCoverAt(m, seaMark);
  if (cloud >= 1.0) { o = src; return; }
  // (And the mist that drifts over remembered sea, WATER_FS: about its mean cover, by the
  // visibility alone -- the billows and the shore are not worked out again for it.)
  if (seaMark > 0.5) cloud = max(cloud, (1.0 - smoothstep(0.62, 0.97, texture(uVis, mapUV(m)).r)) * uFogWar * 0.5 * (MIST_COVER.x + MIST_COVER.y));
  vec2 warp = vec2(mnoise(m, 0.8), mnoise(m + 7.3, 0.8)) - 0.5;
  vec4 md = texture(uMood, (m + warp * 0.7) / uMapSize);
  vec4 md2 = texture(uMood2, (m + warp * 0.7) / uMapSize) * uMood2On;
  // Off the map (north and south, or east and west of a map that does not wrap) the land has no
  // mood: the clamped lookup would raise a region's colour into a wall over the void.
  vec2 inside = min(m, uMapSize - m);
  float onMap = smoothstep(-0.2, 0.3, uWrapX > 0.5 ? inside.y : min(inside.x, inside.y));
  md *= onMap;
  md2 *= onMap;
  // Figures and banners (keep mask 1) take only a little of the grade, and only its light: they
  // must read on every ground, a red figure on hell's red included. Ordinary works and vegetation (0.9) take it
  // whole, as the land they stand on.
  bool figure = src.a > 0.99;
  float k = uMoodAmount;
  float hell = md.r * k, corrupt = md.g * k, lush = md.b * k, gloom = md.a * k;
  float frost = md2.r * k, arcane = md2.g * k, holy = md2.b * k, ash = md2.a * k;
  // Which way the surface under the pixel faces (1: the ground, up): the snow's dusting and the
  // fissures lie on the ground only: not on a card (its keep mask is 0.9 or more) nor on the
  // water (its keep mask is its glints', mostly 0; the ground's is about 0.87).
  float upward = smoothstep(0.5, 0.85, (mat3(uInvView) * nd.xyz).y) * step(src.a, 0.885) * smoothstep(0.6, 0.8, src.a);
  float L = lum(col);
  // Lush: deeper greens, golden light, a sap-green cast in the shade (richer in value, not in
  // saturation: the land's palette below keeps foliage an olive).
  vec3 lushC = sat(col, 1.04) * mix(vec3(0.9, 1.02, 0.94), vec3(1.07, 1.04, 0.9), smoothstep(0.25, 0.75, L));
  col = mix(col, lushC, lush);
  // Corruption (the Sheaim): the land darkened and cooled toward violet and slate by a multiply (its
  // contrast kept), its shade deepened, its bright accents pushed to magenta.
  float accent = smoothstep(0.35, 0.7, max(col.r, max(col.g, col.b)) - min(col.r, min(col.g, col.b))) * smoothstep(0.45, 0.8, L);
  vec3 cor = sat(col, 0.6) * vec3(0.74, 0.62, 0.92);
  cor = mix(cor * vec3(0.72, 0.62, 0.92), cor, smoothstep(0.0, 0.45, L));
  cor = mix(cor, col * vec3(1.05, 0.8, 1.2), accent);
  col = mix(col, cor, corrupt);
  // Hell: charred, the land pulled to a dark charcoal-brown, while what glows (the smouldering
  // fissures, lava, fire: the scene's emission) stays hot -- not what is merely light, a road or a
  // sand bank, which would read as lava. Water stays water: dark steel with a red sheen.
  float hot = smoothstep(0.04, 0.3, lum(texture(uEmit, vUv).rgb));
  float wet = smoothstep(0.03, 0.14, col.b - max(col.r, col.g) * 0.92);
  vec3 hel = mix(vec3(L), col, 0.3) * vec3(0.66, 0.44, 0.36);
  hel = mix(hel * vec3(0.7, 0.55, 0.5), hel, smoothstep(0.05, 0.5, L));
  hel = mix(hel, col * vec3(0.6, 0.55, 0.68) + vec3(0.06, 0.0, 0.0), wet);
  hel = mix(hel, col * vec3(1.25, 0.72, 0.4), hot);
  col = mix(col, hel, hell);
  // Reserve fissures for hell. On ordinary ground the Sheaim's violet shadows carry their
  // identity without drawing spurious paths between plots.
  if (hell > 0.05 && upward > 0.0) {
    vec2 c = mcells(m + warp * 0.6, 0.95);
    float e = c.y - c.x;
    float crack = 1.0 - smoothstep(0.008, 0.035, e);
    float halo = 1.0 - smoothstep(0.02, 0.16, e);
    // Only some of the cells' edges are open: the net breaks into separate fissures.
    float open = smoothstep(0.42, 0.62, mnoise(m + 41.0, 1.6));
    float pulse = 0.75 + 0.25 * sin(uTime * 1.2 + c.x * 7.0 + m.x * 0.9);
    vec3 glow = vec3(1.0, 0.32, 0.06);
    vec3 core = vec3(1.0, 0.88, 0.54);
    float k2 = smoothstep(0.25, 0.8, hell) * upward * pulse * open;
    col += glow * halo * k2 * 0.26;
    col = mix(col, mix(glow, core, crack * 0.66), crack * k2);
  }
  // Gloom (the dark elves, the vampires): cool, dim, half the colour gone.
  vec3 glo = sat(col, 0.62) * vec3(0.84, 0.88, 1.04) * 0.88;
  col = mix(col, glo, gloom);
  // Frost (the Illians, the Doviello): the colour drained toward a cold blue-grey, the light
  // whitened, and snow dusting the ground in drifts (a world-anchored noise, thicker where the
  // frost is deeper), what glows left to glow.
  float Lf = lum(col);
  vec3 fro = mix(vec3(Lf), col, 0.5) * vec3(0.9, 0.97, 1.1);
  fro = mix(fro, fro * 0.85 + vec3(0.12, 0.14, 0.17), smoothstep(0.3, 0.8, Lf));
  float drift = smoothstep(0.62 - 0.22 * frost, 0.8 - 0.2 * frost, mnoise(m + warp * 0.4 + 23.0, 2.6));
  fro = mix(fro, vec3(0.84, 0.88, 0.95) * (0.82 + 0.18 * Lf), drift * upward * 0.75 * (1.0 - hot));
  col = mix(col, fro, frost);
  // The arcane (the Amurites, the Luchuirp, the Runes of Kilmorph): a cool, clear lift, bright
  // accents pushed to cyan. Route lines are reserved for actual paths.
  vec3 arc = sat(col, 0.78) * vec3(0.86, 0.96, 1.14) + vec3(0.0, 0.01, 0.03);
  arc = mix(arc, col * vec3(0.78, 1.08, 1.28), accent);
  col = mix(col, arc, arcane);
  // Holy light (the Mercurians, the Elohim, the Order): warm, the highlights lifted toward a soft
  // overexposure, the shade kept clean (warmed, not lifted).
  vec3 hol = col * mix(vec3(1.04, 1.0, 0.9), vec3(1.2, 1.12, 0.92), smoothstep(0.25, 0.75, L));
  hol += vec3(0.08, 0.07, 0.035) * smoothstep(0.35, 0.85, L);
  col = mix(col, hol, holy);
  // Ash (the Khazad, the Clan of Embers, the Infernals): sooty, warm grey, the shade deepened;
  // what glows keeps its heat.
  float La = lum(col);
  vec3 asc = mix(vec3(La), col, 0.3) * vec3(0.8, 0.76, 0.72);
  asc = mix(asc * vec3(0.72, 0.68, 0.66), asc, smoothstep(0.05, 0.45, La));
  asc = mix(asc, col, hot);
  col = mix(col, asc, ash);
  // Each mood's air: a tinted haze thickening with distance.
  float far = smoothstep(uFarDepth * 0.35, uFarDepth, nd.w);
  vec3 air = vec3(0.0);
  float wsum = corrupt + hell + gloom + frost + arcane + holy + ash + 1e-4;
  air += vec3(0.3, 0.16, 0.42) * corrupt + vec3(0.36, 0.16, 0.1) * hell + vec3(0.26, 0.3, 0.4) * gloom;
  air += vec3(0.66, 0.72, 0.82) * frost + vec3(0.28, 0.42, 0.62) * arcane + vec3(0.72, 0.64, 0.46) * holy + vec3(0.32, 0.3, 0.28) * ash;
  col = mix(col, air / wsum, clamp(far * (wsum - 1e-4), 0.0, 1.0) * 0.1);
  // The land's palette (docs/HD2D.md §6): a little chroma taken from the land and the water, foliage
  // nudged toward olive, the shade a dark olive rather than black; the accents (what glows, gold,
  // banners) keep theirs. (Until 2026-11-14 it took a third of the land's chroma, after the look
  // target's muted palette: the owner asked for a brighter, more colourful map.)
  if (!figure && uLand > 0.0) {
    float mx = max(col.r, max(col.g, col.b)), mn = min(col.r, min(col.g, col.b));
    float ch = mx - mn;
    // The hue in degrees (0 red, 60 yellow, 120 green, 240 blue).
    float hue = ch < 1e-4 ? 0.0 : mx == col.r ? 60.0 * mod((col.g - col.b) / ch, 6.0) : mx == col.g ? 60.0 * ((col.b - col.r) / ch + 2.0) : 60.0 * ((col.r - col.g) / ch + 4.0);
    float s = ch / max(mx, 1e-4);
    // Earth and foliage: orange-brown through green; water: cyan through blue.
    float earth = smoothstep(8.0, 30.0, hue) * (1.0 - smoothstep(150.0, 180.0, hue));
    float green = smoothstep(62.0, 85.0, hue) * (1.0 - smoothstep(150.0, 180.0, hue));
    float water = smoothstep(170.0, 190.0, hue) * (1.0 - smoothstep(235.0, 255.0, hue)) * (src.a < 0.85 ? 1.0 : 0.3);
    // Accents keep their colour: the emission, and gold (bright, saturated yellow-orange).
    float gold = smoothstep(0.62, 0.82, s) * smoothstep(0.55, 0.8, mx) * (1.0 - smoothstep(52.0, 64.0, hue)) * smoothstep(25.0, 35.0, hue);
    float keepC = max(hot, gold);
    float drop = (earth * 0.1 + water * 0.1 + (1.0 - max(earth, water)) * 0.04) * (1.0 - keepC) * uLand;
    float Lc = lum(col);
    col = mix(vec3(Lc), col, 1.0 - drop);
    // Greens toward olive (a little red), water toward teal (a little green, less blue).
    col.r += (col.g - col.r) * 0.06 * green * (1.0 - keepC) * uLand;
    col += vec3(0.0, 0.01, -0.01) * water * uLand;
    // The ground a little lighter in its middle values, and its shade lifted toward a dark olive
    // floor. Not the cards (trees, rocks, huts: the keep mask 0.9): their darks are painted -- a
    // crown's underside, the crease between its lumps, the outline -- and lifted, a wood read flat
    // and pale.
    float ground = src.a < 0.85 ? 1.0 : 0.0;
    col = mix(col, pow(max(col, vec3(0.0)), vec3(0.84)), uLand * ground);
    float dark = 1.0 - smoothstep(0.02, 0.3, lum(col));
    col = mix(col, max(col, vec3(0.0)) * 0.85 + vec3(0.075, 0.08, 0.05), dark * 0.4 * uLand * ground);
  }
  // The end of the world (the Armageddon counter, uDoom 0..1; docs/HD2D.md §6), on the water only
  // (the owner's call, 2026-11-23: the land keeps its look at every counter, so the map reads):
  // the sea and the rivers turn blood-red, darken under a red cast, their shade goes to maroon,
  // their distance to an ember haze and the corners close in over them. (The water is also lit by
  // the counter's light: hd2d/index.js waterLight.)
  if (uDoom > 0.0 || uDusk > 0.0) {
    float d = uDoom;
    float Ld = lum(col);
    vec3 land = col;
    // The water: by the mark its shader leaves (the object id -1 in the emission's alpha,
    // shaders.js WATER_FS), not by its keep mask (its glints', mostly 0, as a model's is: the
    // mountains went red) nor by hue (which the grade's colour moves).
    float sea = step(texelFetch(uEmit, ivec2(gl_FragCoord.xy), 0).a, -0.99);
    // (Readability, the owner's report, 2026-11-23: a grey slate sea at the land's value washed the
    // middle of the counter out, and a red sea at the land's value the end. The sea keeps most of
    // its colour and deepens instead, and ends clearly darker than the land.)
    vec3 slate = mix(vec3(Ld) * vec3(0.9, 0.95, 1.04), col, 0.7) * 0.8;
    // Read dark wine in the troughs and pick out foam and glints in amber. Keep the
    // wavelet contrast through the final red cast instead of crushing the dark half.
    // The water's light is dim by then (waterLight), so its values are spread first: the waves
    // and the names lettered on the sea went flat.
    float Lw = Ld + (smoothstep(0.06, 0.34, Ld) - 0.3) * 0.2;
    // A river's body is painted far brighter than the sea: deepened, with its ripples spread, it is
    // the same blood. The amber is for foam and lips alone, and the red comes in early: an even
    // mix of the two colours is a brown.
    Lw = mix(Lw, Lw * Lw * 1.75, smoothstep(0.3, 0.45, Lw));
    vec3 blood = max(vec3(0.0), vec3(0.075, 0.018, 0.046) + vec3(0.98, 0.19, 0.19) * Lw);
    blood += vec3(0.68, 0.46, 0.21) * smoothstep(0.55, 0.95, Ld);
    col = mix(col, mix(slate, blood, smoothstep(0.28, 0.75, d)), sea * min(1.0, d * 2.0) * 0.92 * (1.0 - hot));
    // The dusk's golden cast, strongest at the counter's middle, given way to the red as the end
    // comes.
    float dusk = min(1.0, uDusk * 2.0) * (1.0 - d);
    col *= mix(vec3(1.0), vec3(1.1, 0.97, 0.78), dusk * 0.8 * (1.0 - hot));
    // The red cast falls on the shade more than on the light.
    vec3 redCast = mix(vec3(0.78, 0.65, 0.84), vec3(1.0, 0.91, 0.81), smoothstep(0.04, 0.5, lum(col)));
    col *= mix(vec3(1.0), redCast, d * (1.0 - hot * 0.8));
    float shade = 1.0 - smoothstep(0.04, 0.35, lum(col));
    col = mix(col, col * vec3(1.1, 0.72, 0.72), shade * d * 0.5);
    col = mix(col, vec3(0.26, 0.07, 0.04), far * d * 0.15);
    vec2 vc = (vUv - 0.5) * vec2(1.25, 1.0);
    col *= 1.0 - smoothstep(0.3, 0.85, length(vc)) * 0.2 * d;
    col = mix(land, col, sea);
  }
  // Cities and landmarks keep most of their own colours and the heat of their fires.
  if (!figure && src.a > 0.93) col = mix(src.rgb, col, 0.3);
  // A modelled town's pixel-art outline, as the cards carry theirs.
  // Its pixels (the keep mask 0.97, PROP_FS PIXEL_TOWN) go dark where what lies beside or below
  // them is well behind (the silhouette, a roof before the wall behind it) and light where what
  // lies above them is (a roof's ridge, a tower's top against the land behind: the lit rim that
  // lifts a dark town off dark ground), and a little darker along a crease (a wall's corner, the
  // eaves).
  if (src.a > 0.962 && src.a < 0.985) {
    ivec2 pc = ivec2(gl_FragCoord.xy);
    ivec2 sz = textureSize(uND, 0);
    int st = max(1, sz.y / 800);
    float thr = nd.w * (2.0 * uTan.y / float(sz.y)) * float(st) * 3.5;
    float edge = 0.0, crease = 0.0, top = 0.0;
    for (int k = 0; k < 4; k++) {
      ivec2 dv = (k == 0 ? ivec2(1, 0) : k == 1 ? ivec2(-1, 0) : k == 2 ? ivec2(0, 1) : ivec2(0, -1)) * st;
      vec4 q = texelFetch(uND, clamp(pc + dv, ivec2(0), sz - 1), 0);
      float dz = (q.w <= 0.0 ? 1e3 : q.w) - nd.w;
      if (k == 2) top = smoothstep(thr, thr * 1.6, dz);
      else edge = max(edge, smoothstep(thr, thr * 1.6, dz));
      if (k == 0 || k == 3) crease = max(crease, step(0.45, 1.0 - dot(q.xyz, nd.xyz)) * step(abs(dz), thr));
    }
    col *= mix(1.0, 0.3, edge * (1.0 - top)) * mix(1.0, 0.78, crease * (1.0 - max(edge, top)));
    col = mix(col, min(col * 1.5 + 0.05, vec3(1.0)), top * 0.85);
  }
  // A figure keeps its own colours: of the grade, it takes a quarter of the change in value only.
  if (figure) col = src.rgb * mix(1.0, lum(col) / max(lum(src.rgb), 1e-3), 0.25);
  col = mix(col, src.rgb, cloud);
  o = vec4(col, src.a);
}`;

/** The tilt-shift (to the canvas): sharp in a band across the view at uFocus (screen uv y), the
 *  blur growing above and below it -- toward the half- then the quarter-resolution blurred frame --
 *  but never to more than a mild softening, so the top of the view still reads. */
export const TILT_FS = `
in vec2 vUv;
uniform sampler2D uSrc;
uniform sampler2D uBlurA;
uniform sampler2D uBlurB;
uniform float uFocus;
uniform float uBand;
uniform float uTilt;
out vec4 o;
void main() {
  vec4 s = texture(uSrc, vUv);
  float d = max(0.0, abs(vUv.y - uFocus) - uBand);
  // Keep the foreground readable even when the player points at the opposite edge.
  // The top of the view (far away) blurs a little more than the bottom.
  float f = clamp(d / (vUv.y > uFocus ? 0.42 : 0.55), 0.0, 1.0) * uTilt * s.a;
  vec3 a = texture(uBlurA, vUv).rgb;
  vec3 b = texture(uBlurB, vUv).rgb;
  vec3 c = f < 0.5 ? mix(s.rgb, a, f * 2.0) : mix(a, b, f * 2.0 - 1.0);
  o = vec4(c, 1.0);
}`;
