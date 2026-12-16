// Tunables of the HD-2D mode (docs/HD2D.md): its preset over the 3D renderer's switches
// (../config.js), its light and the panel rows of its own passes. Remembered by this browser apart
// from the 3D renderer's look; `?r3d=` overrides it for one page as it does the 3D one.

import { hexLinear } from "../math.js";
import { DEFAULTS, PRESETS } from "../config.js";

// Renamed when the look changes enough that a panel tuning saved for the old one would mislead
// (batch 3: the muted land palette, the wider default view; 4: the brighter map; 5: the higher
// camera, the corner marks and the borders' tint).
export const STORE = "ffh.hd2d.config.5";

/** The light: the sprites are painted lit from the upper left, so the sun stands there -- to the
 *  west and a little north of the view (the camera looks north and never turns), about 45 degrees
 *  up. Shadows fall to the lower right, toward the camera. */
export const LIGHT = {
  sunDir: [-0.63, 0.7, -0.33],
  sun: [hexLinear("#ffe4c0"), 2.9],
  // Little fill from the sky and the ground: shade goes deep (the look target's near-black woods and
  // hollows under bright accents), cool rather than grey.
  sky: [hexLinear("#7f98cc"), 0.5],
  ground: [hexLinear("#5c4c3c"), 0.15],
  haze: hexLinear("#9fb0d0"),
  shadowTint: [0.6, 0.68, 1.02],
  exposure: 1.0,
};

/** The light as the world ends (docs/HD2D.md §6, "The Armageddon counter"): the light the water
 *  (only the water: hd2d/index.js waterLight) turns to as the counter climbs -- at 50 a golden dusk (a low amber sun, a warm haze), at 100 the
 *  end (a red sun, a blood-red fill, a dark ember haze). `doomLight` blends LIGHT through them; the
 *  mood pass does the rest (the land's grade). (A straight blend from LIGHT's blue haze to the red
 *  one went through mauve.) */
export const LIGHT_DUSK = {
  sun: [hexLinear("#ffc890"), 2.8],
  sky: [hexLinear("#9c8a86"), 0.48],
  ground: [hexLinear("#6a4a34"), 0.15],
  haze: hexLinear("#c49a78"),
  shadowTint: [0.82, 0.72, 0.92],
  exposure: 0.98,
};
export const LIGHT_DOOM = {
  sun: [hexLinear("#ff8456"), 2.4],
  sky: [hexLinear("#8c3a30"), 0.45],
  ground: [hexLinear("#4c2016"), 0.15],
  haze: hexLinear("#6e2a20"),
  shadowTint: [0.95, 0.6, 0.64],
  exposure: 0.92,
};

/** LIGHT blended through LIGHT_DUSK (at 0.5) to LIGHT_DOOM (at 1) by `t`; LIGHT itself at 0. */
export function doomLight(t) {
  if (!(t > 0)) return LIGHT;
  const x = Math.min(1, t);
  const [A, B, k] = x <= 0.5 ? [LIGHT, LIGHT_DUSK, x * 2] : [LIGHT_DUSK, LIGHT_DOOM, x * 2 - 1];
  const mix = (a, b) => a + (b - a) * k;
  const mixV = (a, b) => a.map((v, i) => mix(v, b[i]));
  const pair = (a, b) => [mixV(a[0], b[0]), mix(a[1], b[1])];
  return {
    sunDir: LIGHT.sunDir,
    sun: pair(A.sun, B.sun),
    sky: pair(A.sky, B.sky),
    ground: pair(A.ground, B.ground),
    haze: mixV(A.haze, B.haze),
    shadowTint: mixV(A.shadowTint, B.shadowTint),
    exposure: mix(A.exposure, B.exposure),
  };
}

/** How far the world has gone toward its end, from the Armageddon counter (0..100 and over):
 *  `light` for the water's sun and sky, which turn first, and `land` for the water's grade (the
 *  blood-red sea, the darkening; the name is from when the land took it too), which comes later
 *  -- at 50 the light is half turned and the grade a third, at 100 both whole. */
export function doomOf(counter) {
  const x = Math.min(1, Math.max(0, (counter ?? 0) / 100));
  return { light: x, land: Math.pow(x, 1.6) };
}

/** The HD-2D look over the 3D renderer's painterly switches: a camera tilted toward the horizon
 *  with a wider lens, the grid as quiet marks at the plot corners (whole lines on the Yields layer:
 *  map3d.js gridOpts), borders that wash their owner's side, the painted grade a little richer, more haze in the
 *  distance, and the mode's own passes: tilt-shift, region moods, wide bloom, the
 *  light beams over mana, contact shadows; `lean` stands the sprite cards up (0) or turns them to
 *  face the camera (1). */
export const HD2D = {
  ...PRESETS.painterly,
  lighting: "hd2d",
  ssao: 0.85,
  glow: 1.0,
  // A bright map (the owner's request, 2026-11-14): the finish lifts the whole picture by a gamma
  // (brightness) and gives back the colour that lift washes out (saturation); the mood pass's
  // land palette (landGrade) now takes little chroma, and the vignette is light.
  brightness: 1.3,
  saturation: 1.3,
  contrast: 1.1,
  grain: 0,
  vignette: 0.18,
  rim: 0.4,
  clouds: 0.3,
  haze: 0.1,
  mist: 0.08,
  // Cast shadows less floored than the painterly look's (lightAt: uStylize lifts their floor).
  stylize: 0.7,
  grid: 0.2,
  gridTicks: 1,
  borders: 1,
  borderGlow: 1,
  borderTint: 1,
  pitch: 42,
  fov: 30,
  tiltShift: 0.3,
  mood: 1,
  landGrade: 1,
  bloom: 0.8,
  beams: 1,
  contact: 1,
  lean: 1,
  // How the towns (docs/HD2D.md §5c, §5d) stand out from the land: their pieces and spread larger
  // (townScale), lit (townLight: an outline round each piece, brighter, glowing softly, a warmer
  // pool of light on the ground), on a clearing (townClearing: the woods and clutter pushed back,
  // fields round them) and flying their owner's banners over the roofs (townBanners).
  // (Each alone, and together at these strengths, compared in docs/hd2d/towns-stand-out.jpg.)
  townScale: 1.25,
  townLight: 0.5,
  townClearing: 0.5,
  townBanners: 0.6,
  // MOCKUP (towns as 3D geometry, compared with the kit's cards): 0 the kit's cards, 1 the 3D
  // renderer's modelled town as it is, 2 the modelled town with pixel-art surfaces (PIXEL_TOWN).
  townModel: 0,
  // (MOCKUP: the modelled town's buildings this much larger within the same reach, so fewer.)
  townChunk: 1,
  // (MOCKUP: a town keeps within its own plot; the 3D mockups always do.)
  townFit: 0,
};

export const DEFAULTS_HD2D = { ...DEFAULTS, ...HD2D, preset: "hd2d" };
export const PRESETS_HD2D = { hd2d: HD2D, plain: { ...PRESETS.plain, tiltShift: 0, mood: 0, landGrade: 0, bloom: 0, beams: 0, borderGlow: 0, borderTint: 0, townScale: 1, townLight: 0, townClearing: 0, townBanners: 0 } };

/** The panel rows of the mode's own switches (after the 3D renderer's). */
export const PANEL_HD2D = [
  ["tiltShift", "Tilt-shift blur", "range", 0, 1, 0.05],
  ["mood", "Region moods", "range", 0, 1, 0.05],
  ["landGrade", "Muted land palette", "range", 0, 1, 0.05],
  ["bloom", "Wide bloom", "range", 0, 1.5, 0.05],
  ["beams", "Light beams (mana, towers)", "range", 0, 1.5, 0.05],
  ["borderGlow", "Glowing borders", "range", 0, 1.5, 0.05],
  ["borderTint", "Borders: tint inside", "range", 0, 1.5, 0.05],
  ["contact", "Contact shadows", "range", 0, 1, 0.05],
  ["townScale", "Towns: size", "range", 1, 1.6, 0.05],
  ["townLight", "Towns: lit and outlined", "range", 0, 1, 0.05],
  ["townClearing", "Towns: clearing and fields", "range", 0, 1, 0.05],
  ["townBanners", "Towns: banners over the roofs", "range", 0, 1, 0.05],
  ["townModel", "Towns: 3D (mockup: 0 cards, 1 models, 2 pixel models, 3 3D walls + cards)", "range", 0, 3, 1],
  ["townChunk", "Towns: 3D building size (mockup)", "range", 1, 2, 0.1],
  ["townFit", "Towns: keep within the tile (mockup)", "range", 0, 1, 1],
  ["lean", "Sprites face the camera", "range", 0, 1, 0.05],
  ["pitch", "Camera pitch (degrees)", "range", 28, 52, 1],
  ["fov", "Lens (field of view)", "range", 20, 36, 1],
];

/** How high the land's face stands at its shore (plots; world.js `cliff`, MapHd2d.worldOpts): the
 *  land is a slab over its water, as the look target's (docs/HD2D.md §5f), and its hills' crowns
 *  stand over scarps. About 15 px of face at the gameplay zoom. */
export const CLIFF = 0.18;

/** The lean terrain's defines (shaders.js LEAN_*, compiled into the mode's terrain,
 *  MapHd2d.terrainDefines): the parts of the ground's painting the mode shows little of, computed
 *  from fewer noises -- the terrain shader's instructions 5736 to 3439, its Direct3D compile at the
 *  first draw about 8.6 s to 3.1 s on an RTX 4060 laptop (estimated: FXC's time grows with the
 *  square of the length, docs/R3D.md §11.1). Each alone:
 *  LEAN_BROAD  every open ground's broad masses are the meadow's (one set of noises, not one a
 *              ground; the masses of the marsh, tundra, snow, desert and hell grounds move);
 *  LEAN_FBM    the broad masses and the parchment from two octaves, the pools and dunes from three
 *              (the finest stood at their mean; the hell grounds' crack line keeps four);
 *  LEAN_POOL   the fields of perdition's pools are the marsh's (one noise for both);
 *  LEAN_HELL   the hell grounds' live mask from one noise, the pulse from it too, no sparks;
 *  LEAN_ROAD   the road's edge without its wobble at 19 and 35 a plot (a pixel or less);
 *  LEAN_CRAG   no crags bumped on the rock (its material's relief is bumped with the ground's);
 *  LEAN_STRATA no strata banding the rock (a bank is lower than one band; peaks wear snow);
 *  LEAN_BLANK  the parchment's dabs from the utility layer, not the GLSL dabs;
 *  LEAN_SHARE  the forest's floor, the flood plain's green, the trodden earth and the rock's tone
 *              take a noise of about their size already worked out;
 *  LEAN_SHEEN  the marsh pools' drifting sheen at its mean;
 *  LEAN_GOLD   the golden grass without its two combed streaks (the straw material is combed). */
export const TERRAIN_LEAN = {
  LEAN_BROAD: 1,
  LEAN_FBM: 1,
  LEAN_POOL: 1,
  LEAN_HELL: 1,
  LEAN_ROAD: 1,
  LEAN_CRAG: 1,
  LEAN_STRATA: 1,
  LEAN_BLANK: 1,
  LEAN_SHARE: 1,
  LEAN_SHEEN: 1,
  LEAN_GOLD: 1,
};

/** The stand-in ground's defines (shaders.js STANDIN_*, over the mode's own terrain defines): the
 *  terrain program compiled down to the pixel-art ground under each ground's mean tones, lit,
 *  shadowed and fogged as the full one, writing the same targets. The mode's ground since
 *  2026-11-03 (MapHd2d.terrainDefines; docs/HD2D.md §5b); first drawn only while the full painting
 *  compiled, hence its name (that start-up and its switches were removed 2026-11-10). 1358 instructions
 *  against the lean terrain's 2742 (glslang + spirv-opt; Direct3D's compile about 0.5 s against
 *  1.9 s, estimated). Each:
 *  STANDIN_FLAT   every value noise of the ground's painting at its mean (the masses, the meadow's
 *                 golden patches, the pools, the warp of the plots' blend, the road edge's wobble,
 *                 the pigment's drift), no hell marks, dunes or plates (ice cracks from a cheap
 *                 pattern of lines);
 *  STANDIN_RELIEF no relief bump from the materials' heights;
 *  STANDIN_TAP1   each material at one scale (matPair's one tap, not two). */
export const TERRAIN_STANDIN = {
  STANDIN_FLAT: 1,
  STANDIN_RELIEF: 1,
  STANDIN_TAP1: 1,
};
