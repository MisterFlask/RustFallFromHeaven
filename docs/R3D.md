# R3D: the 3D renderer of the map, the HD-2D map's base

**Status: the base of the HD-2D map; its own mode retired** (the owner's decision, 2026-10-31). The
HD-2D map (docs/HD2D.md), the browser client's default renderer, is this renderer with the
isometric map's sprites and its own painted cards standing in its world; the isometric 2.5D map
(docs/ISO.md, deprecated) is its fallback, and
the flat, sprite-less debug renderer remains (the 2D pixel-art map, docs/ART.md, is retired too). The mode described
here, everything modelled, is no longer offered to players (`?renderer=3d` and a remembered "3d"
open the HD-2D map); the r3d lab still draws it, to work on the ground, water, light and pipeline
the two share. It draws the same game state as a fully
three-dimensional, painterly dark-fantasy world: real terrain relief, forests of procedurally modelled
trees, settlements with architectural families, 3D figures for units and monsters, water, magic and
corruption, through a stylised lighting and post-processing pipeline. It is a consumer of the game
state only: no rule, save, protocol or simulation code changed for it.

Contents: 1 running it · 2 the existing renderers (what was there) · 3 architecture · 4 the world ·
5 the pipeline · 6 asset recipes · 7 placement · 8 readability and interaction · 9 fog of war ·
10 the lab, tests and tools · 11 performance · 12 configuration · 13 removing it · 14 limitations
and next steps · 15 provenance · 16 the look target.

---

## 1. Running and toggling it

```
cargo build --release
node tools/r3d-lab.mjs --serve             # open /lab/lab.html?scene=showcase
```

* The game draws this renderer in its HD-2D mode only (the plain URL, docs/HD2D.md §1). Its own
  mode is drawn by the r3d lab (§10): `scene=` without `renderer=hd2d`.
* The **3D** button at the map's top-left opens the tuning panel: the *painterly* and *plain* presets,
  the light (one, `daylight`: the map is always in daylight) and a switch or slider for every stage
  of the pipeline (§12), with
  the frame time and per-pass GPU times.
* `?r3d=plain`, `?r3d=painterly` or `?r3d={"animate":false,"grain":0}` override the look for one page.
* It needs WebGL2 **with GPU acceleration**. Without a WebGL2 context, or when the context is a
  software rasteriser (SwiftShader, llvmpipe, Microsoft Basic Render, a software ANGLE adapter —
  where the painterly pipeline would run at seconds per frame and look like a frozen tab, §14), the
  client says so and draws the isometric map. `map3d.js` reads the renderer through
  `WEBGL_debug_renderer_info` and refuses a software one; `?force3d=1` overrides the guard (used by
  the `r3d-lab`/`r3d-compare`/`r3d-perf` tools, which
  render under software GL on purpose). When the renderer string is hidden by the browser the guard
  cannot tell and does not block.
* The **HD-2D mode** (docs/HD2D.md, the default map) is this renderer with the isometric map's
  sprites standing in its world: a subclass of `Map3D` (`r3d/hd2d/index.js`) that sets the mode
  hooks `map3d.js` keeps at their defaults (`loadCfg`, `light`, `dressEnv`, `dressUnitsOf`,
  `setUnits`, `ringOf`, `pitchAt`, `beforeFrame`, ...) and an extension of the pipeline
  (`pipeline.ext`, null here).
* On Windows, Chrome's default ANGLE backend (Direct3D 11) compiles each of the scene's programs at
  its first draw, made before the first frame with a message showing, the browser drawing nothing
  while each compiles: seconds (the terrain's 5-15 s, by the machine); Vulkan
  (`--use-angle=vulkan`) starts in about a second (§11.1).

## 2. The existing rendering architecture (as found)

* **Engine and transport.** `ffh-play serve` (Rust, std only) runs the game thread and an HTTP
  server; the browser client is vanilla ES modules (`assets/app/*.js`, no build step, no
  dependencies), embedded in the binary (`src/transport/http.rs` `ASSETS`) or served from disk with
  `--assets DIR`.
* **Game state to the client.** `/api/map` gives the map as flat per-plot arrays from the human
  team's side (`vis`, `plot_type`, `terrain`, `feature`, `bonus`, `improvement`, `route`, `owner`,
  `river` bits, `city`, `yield`; unrevealed plots carry -1 everywhere, fogged plots their remembered
  state), kept current with tile deltas; `/api/view` gives the units in sight, the revealed cities and
  the players; `/api/data` the type tables. `state.js` holds them (`S.map`, `S.units`, `S.unitsAt`,
  `S.cities`, `S.players`, ...).
* **The map view.** `map.js` `MapView` owns the canvas, the camera (`cam.cx`, `cam.cy` the map point
  looked at, `cam.ts` pixels per plot), input (click, right-click, drag-pan, wheel and key zoom,
  hover tooltip), the overlays (`overlay.hover/sel/targets/path/waypoints/units`), the layers
  (terrain, political, yield), the minimap and combat flashes. It draws with one of its renderers:
  the flat one (in `map.js`) or `iso.js` (2:1 isometric sprites), which owns its own projection:
  MapView delegates `draw()`, `screenToMap()`, `screenOf()`, `panDelta()` and `zooms()` to it. (A
  third, `artmap.js`, the 2D pixel-art map, was retired 2026-10-31.)
* **Selection and orders** (`units.js`) work in plot coordinates through MapView's handlers, so a
  renderer only has to map screen points to plots and back.

The 3D renderer plugs in exactly where the isometric one does.

## 3. Architecture

```
assets/app/
  map.js          MapView: + this.r3d, useR3d(on) (dynamic import), delegation (≈60 lines)
  main.js, look.js, tools.js   the renderer choice (≈30 lines)
  r3d/
    map3d.js      Map3D: the adapter MapView talks to; camera, picking, sync, frame loop, panel
    world.js      plot kinds and the continuous heightfield (coasts, hills, mountains, rivers)
    terrain.js    terrain chunk meshes; per-plot data textures
    decals.js     CPU-painted world layers: roads, fields, wet banks, settlement ground, light pools
    rivers.js     the rivers' water as a mesh: ribbons, falls at the mouths, their pools (§5.2)
    scene.js      GPU scene: terrain chunks, sea, rivers, instanced props by asset and chunk,
                  rings and path, particles; the draw callbacks of the pipeline
    pipeline.js   the passes (shadow, scene, SSAO, glow, compose, finish, overlays)
    shaders.js    all GLSL
    dress.js      what stands where: trees, rocks, structures, settlements, unit figures
    hud.js        city plates, stack badges, far-zoom counters, yields, flashes (2D canvas)
    sealayer.js   the Sea layer in the world: names on the water, fog bank, bands, lanes (§5.3)
    ritual.js     a city's ritual: the beam, the storm and its shadow (docs/HD2D.md §6b)
    fields.js     a worked plot's fields, farmstead and fences, and the roads' links (§4)
    config.js     tunables, presets, lighting
    gl.js math.js noise.js mesh.js   WebGL2 plumbing, matrices, deterministic noise, mesh builder
    assets/       registry.js catalog.js palette.js basic.js fallbacks.js index.js
                  vegetation.js units.js architecture.js props.js fx.js  (the recipe modules)
r3d-lab/          the lab: synthetic scenes for focused work, compile.html, the GPU bench (not shipped)
tools/r3d-lab.mjs r3d-perf.mjs r3d-compare.mjs r3d-huge.mjs r3d-bench.mjs   lab screenshots,
                  performance, comparisons, the Huge-map check, the GPU bench (§10)
```

Data flow per change: `S.map`/`S.view` change → `Map3D.sync()` rebuilds only what changed (the world
model and the dirty terrain chunks when the map changed; the static dressing of the plots around
what changed — a plot's dressing depends only on it and its neighbours, so a unit's step redresses
the nine plots around each end and repacks only the instance buckets of the chunks they touch;
the paint layers when the map, the cities or the light changed; the unit figures when the view or
the selection changed; the overlay marks when the overlay changed) → the frame loop renders. Per frame no geometry is generated: instance buffers and meshes
are reused; only uniforms change (a walking unit's instances are re-uploaded while it walks).

The boundary: the 3D code reads `S`, `MapView`'s camera/overlay/layer and the type tables, and
calls nothing that changes the game. MapView's own behaviour is unchanged when `r3d` is null.

## 4. The world

**Coordinates.** Map point (mx, my) — plot (x, y) covers [x, x+1) × [y, y+1), north +y — is world
(X, Y, Z) = (mx, height, −my); one world unit is one plot. Plot centres are where units, cities and
markers stand, so the logical grid survives however the ground is shaped (picking is checked against
it, §10).

**Height** (`world.js`). The plot kinds (ocean, coast, land, hills, peak, ice, and *void* for
unrevealed plots) are blended with smoothed bilinear weights whose lookup is warped by two octaves of
noise (bays and headlands, then a ragged edge; never half a plot, so a plot's centre keeps its kind).
Lowlands undulate; hills add rolling ridged crests; peaks add sharp ridged massifs (narrow crests,
deep gullies, finer spurs) and a lopsided summit near each peak plot's centre (its flanks reach
out unevenly, spurs with gullies between them, and a lower second summit on one shoulder; on the
rock, creases bump the shading normal, finer than the mesh can carry). Rivers (the plot-edge river
bits, chained through shared corners, smoothed with Chaikin and given a slight meander) carve a
channel with sloping banks. Everything is a pure function of the map and the plot index.

Height noise is periodic over the map's width when the map wraps (the ground meets itself at the
seam; every copy of the map is the same ground). Hills are turf-capped scarps: broad, gently rounded
crowns over short, broken exposures, broad grassy shoulders and a gentle back slope. Their irregular rims
and facing vary deterministically by plot, and neighbouring shoulders merge. This is the shared
heightfield, so roads, rivers, picking, units and trees follow the same surface. The hill's actual
mesh slope and a texture mask blend its exposed soil and small stone faces into the surrounding
turf; altitude alone never removes its turf. Hill stone uses the biome's soil colour and a face
projection for its texture, avoiding gray rock walls with stretched vertical cracks. Desert lowlands
get wind-combed dunes. With `cliff` (below) a group of hills is one upland with a top for each
hill: neighbouring hills (diagonal ones too) stand on one crown, bridged by a pull along the line
between their middles, and each hill's top swells out of it (`TOP_LOW`-`TOP_HIGH`, 0.08 to 0.13 of a
plot, each hill its own height and a little off its middle; a broad dome `TOP_R` round), easing in
from the crown's rim, so the group's skyline rolls over as many tops with saddles between and a lone
hill is a dome over its scarp. The swell is part of the height (units, roads, trees and picking
follow it) and adds no step. Without `cliff` the hills are as above.

**Steps** (`World`'s `cliff` option; the HD-2D map's, docs/HD2D.md §5f; without it everything
here is as above, to the bit). The ground may step: `heightAt` then lifts dry land whole from its
shore and stands a hill's crown sheer over its shelf on the hill's front, and leaves beside the
height the two fields whose zeros are the steps (`shore`, `scarp`) and the height the point would
have on each side of them (`hFloor`, `hLand`, `hCrown`). The terrain mesh cuts its faces there
(`terrain.js` `buildCliffChunk`: each grid square a step runs through, clipped by the fields into
each side's part with an upright quad between), and the height texture carries the shore field in
a second channel (the water measures its depth by it: a face's height does not interpolate). The
material array takes extra layers after its own for a mode's art (`bakeMaterials`' `extra`,
`Map3D.extraMaterials`).

**Ground painting** (terrain shader). Each fragment blends the materials of the four plots around it
with weights sharpened by brush-dab noise, so borders between terrains are bands of interleaved
strokes; the lookup is warped up to most of a plot between plot centres and not at all at them, so a
plot's centre always shows its own ground while grass, plains and desert meet in organic shapes.
Each material is a three-tone painted mass (broad soft shapes, a lighter tone where they rise) with
impressionist brush dabs at two sizes (oriented elliptical marks on a jittered lattice, one
painter's hand: orientations within a 60° fan) -- now only on the coast's floor. (Until 2026-10-18
every open ground laid marks instead (`lay`, `gmarks`): over its broad masses (on grass, prairie, desert and tundra
with a slow drift between a warm and a cool colour of their own), flat-toned marks at up to three
sizes (4.5, 11 and 26 a plot), each one of four related colours, so the ground reads as strokes of
broken colour while its value stays quiet round roads, rings and figures. Each ground has its own
hand: short upright strokes on grass (each mark's value taken from the masses under it, only its hue
from the palette -- yellow-green, blue-green, olive, sap -- so the grass keeps its light and dark
design and the plot grid still reads); long strokes swept along a slowly turning wind on prairie
(straw, ochre, sage, russet) and on snow (blue and lilac shadow streaks on warm white); round lichen
and moss clumps on tundra, late snow only in its hollows; upright reed strokes in a marsh, none in
its pools; sinuous dune crests in the desert and the burning sands (lit back slope, a cool rose or
char shadow dropping at once behind the crest; wrap-safe), with sheets of sand or ash flakes laid
along the crests and, close up, ripples on the desert's lit back slopes (not the slip faces); each
basalt plate of the broken lands its own tone and stroke direction; clotted round dabs between
perdition's pools. A mark's edge is about a pixel wide at any zoom; each size fades in once its
marks are a few render-target pixels and out before they would swell into blots, so at the gameplay
zoom the 4.5 and 11 sizes are laid and from about 110 px a plot the finest (and the desert's
ripples) join them. A ground holding only a sliver of a blend lays none (no muddy double layer at
borders). Marked ground spared half of the Kuwahara paint filter, so close up its marks stayed
laid paint. The mark lattice and its palettes were removed on 2026-10-18: every open ground now
takes its fine detail from the baked materials, below; the paint filter and the ink pass went on
2026-11-10, §12.) Over
that: features' floors (forest litter, ice, flood silt, ash), beaches on the lowest rim of the land,
rock with tilted strata on steep ground and high slopes (warm lit faces, cool shaded ones), snow on
summits and gentle high ledges, wet banks, fields, trodden settlement ground and roads (from the
decal layer), marsh pools. Hell terrains (burning sands, broken lands, fields of perdition) are
split by a few meandering smouldering fissures (iso-lines of broad noise, emissive, pulsing slowly).
All patterns are anchored to the map, periodic over its width when it wraps (no seam), so nothing
swims when the camera moves.

**The meadow.** Grassland and prairie are painted as one ground: green grass broken by golden dry
grass where a noise field (about 1, 0.5 and 0.3 plots) passes a threshold set by the prairie's share
of the point (the smooth plot weights), so about a sixth of grassland lies golden and five sixths of
prairie -- easing in from a plot's rim: the ground is pinned to its own terrain at the centre, the pin
easing out over 0.06-0.6 of a plot (grassland and plains differ in yield, so a player reads it there)
-- and the plot grid no longer shows in the ground (no noise is broader than a plot, so a whole
region never flips). A patch meets the green in a broad blend about a quarter of a plot wide, as in
the target: the green turns olive as it nears a patch, the straw greens at its edge, and the two
interleave over the middle. The blades themselves are the baked materials' (below): green grass in
clumps of deeper green with thinner grass between and a few dry olive blades, golden grass
wind-combed straw over olive ochre, with sparse flower flecks.

**Materials.** Each ground's fine detail is a tiling material painted by code at startup
(`materials.js`: 12 layers of 256² -- grass, straw, dirt, soil, grain, vegetable beds, a utility
noise, sand, lichen, snow, reeds, rock -- painted from strokes, stamps and periodic noise into typed
arrays, uploaded as one mipmapped RGBA8 `TEXTURE_2D_ARRAY`, RGB albedo and A height, ~4 MB,
~100-300 ms to bake). `TERRAIN_FS` keeps only the broad, plot-scale design procedural (which ground
where, the golden patches, the plot-centre pin, dunes, pools, basalt plates, fissures, flowers, road
ruts, the coast floor, feature floors), scales each material onto it (`matTint`; the hell grounds
take only the value of sand, rock or lichen, `matShade`) and samples it with `textureGrad` at two
scales (f and 1.37f mirrored, the taller texel winning, tipped by a broad noise) so the tiling does
not show; mipmaps fade the detail with the zoom (no hand-tuned per-zoom fades, no shimmer). Every
tile repeats a whole number of times over a wrapping map's width (no seam). Crop rows are baked a
whole number per tile, so they stay under the props' 3D rows. The material height replaces the old
impasto bump.

**Water.** The sea is one plane at sea level; its shader reads the sea floor's height (a texture at
4 samples a plot) through a warped, averaged lookup, so the shelf's colour bands follow soft
contours: teal over the shelf to indigo over the deep. Rivers are ribbons wider than their carved
beds: the banks cut the water's edge. It is drawn over a grab of the scene, seen into, mirroring,
with waves, glitter and surf: §5.2.

**Decal and light layers** (`decals.js`), painted with a 2D canvas when the map changes: roads, fields
(farms, plantations, vineyards, worked land, the gardens of villages), wet banks, settlement ground;
and pools of local light (towns, lava, mana nodes, ancient forests) that light the terrain and the
props. The channels: r roads, g crops, b wet banks, a settlement ground and farmyards.

* **Roads**: r holds a distance ramp, 1 on a track's centre line falling to 0 at `ROAD_RAMP` (0.3
  plot), painted as one path per ramp step (cheap enough to repaint at every map change); the terrain
  shader cuts from it a crisp packed-dirt track ~0.14 plot wide at any zoom (mottled dirt, darker
  broken margins, wheel ruts close up, a frayed edge, a verge of worn grass). The links come from
  `fields.js` `roadLinks`: each routed plot to its routed neighbours, bowed by a hash of the pair, a
  diagonal skipped when a routed orthogonal neighbour already joins the two (no triangle at every
  corner of the network), straight over a river onto its bridge. `dress.js` `roadsOf` traces the same
  tracks so plants keep off them.
* **Fields**: `fields.js` lays out each worked plot (`fieldLayout`: a farm's two front fields and a
  third beside the farmstead's yard; plantations, vineyards and worked land more simply), shared by
  the decal and the props so a barn stands in its yard, not in the wheat. g stores the crop by value
  (`CROP_LEVEL`: 0.33 vegetable beds, 0.67 tilled soil, 1 grain), read back as the highest of the four
  texels round a point; rows are world-anchored (14 bed rows, 18 grain rows a plot) and the props'
  low 3D rows (`imp.beds`, `imp.grain`) stand on the painted ones, with fences (`imp.fence`), stooks
  (`imp.stook`) and haystacks; wheat, corn and rice farms grow golden grain, others vegetable beds
  beside bare tilled soil. Fields keep `ROAD_CLEAR` (0.12) from a road, and loose plants, rocks and
  bank dressing keep off them (`inField`). Worked land keeps to a river's bank tops: `fieldLayout`
  takes the plot's rivers (`riversAround`), squeezes its fields, fences and yard off a river edge to
  `RIVER_BANK` and cuts them back from a corner a river touches. A pasture paints an oval of grazed
  turf (`CROP.TURF`, 0.2) inside its paddock's rails with trodden ground at the gate, the trough and
  where the herd stands; mushrooms an unfenced patch of trodden earth. Team rings and the path ribbon
  ride a river's water surface (`world.riverPoint`), not its bed.

## 5. The pipeline (`pipeline.js`, `shaders.js`)

| pass | what | optional |
|---|---|---|
| shadow | sun depth maps over the ground in view, texel-snapped (no shimmer when panning): the props in a 2048² map (crisp, 12-tap rotated Poisson PCF), the terrain in a 1024² one (6 wide taps, soft) applied at part strength, so a hill's cast shadow darkens the plain behind it a little instead of punching a hole in it | `shadows`, `terrainShadow` |
| scene | depth pre-pass of terrain and props (each pixel shaded once), then the terrain (the sea floor and river beds too; the deep floor, which no one can see through the water, cheaply) and the props, with their brushwork (§5.1), into three targets: lit colour (linear HDR; alpha = keep sharp), view normal + linear depth, emission + object id (negated on a prop's crown) | `brush` |
| water | the scene's colour and normal/depth grabbed (blit), then the sea and rivers drawn over them, writing depth (the overlays sit on the surface): seen through to the floor, mirroring what stands round them or a painted sky with drifting clouds, waves, glitter and surf (§5.2) | `refraction`, `reflections`, `caustics` |
| sea | the Sea layer's names lettered on the water and its fog bank over water out of range, into the lit colour (§5.3); only while the layer is on (the names, faintly, at the two farthest zooms without it) | the map layer |
| ssao | half-resolution scalable ambient obscurance, depth-aware blur | `ssao` |
| glow | emission blurred at half resolution | `glow` |
| compose | occlusion, glow, exposure, ACES-fitted filmic curve → display colour | — |
| finish | split-tone grade, saturation/contrast, paper grain anchored to the world (reconstructed from depth), vignette. (The Kuwahara paint filter and the ink outlines that were here, off in every preset since §16, were removed with their switches 2026-11-10.) | `grade`, `grain`, `vignette` |
| aa | FXAA (Timothy Lottes' console variant) on the finished colour before the overlays: takes the stair-step off silhouettes and stops them crawling when panning (the HUD is a separate 2D canvas, so it stays crisp) | `fxaa` |
| overlay | borders (crisp ink line + soft owner band), political wash, grid, target/path/hover/selection frames on the ground mesh (depth-equal), the Sea layer's bands, lines between seas, outlined sea and lanes on the water (§5.3), team rings and the path ribbon draped on the ground; each also drawn ghosted where something stands in front; units hidden behind scenery as hatched team-coloured x-ray silhouettes (depth test GREATER); a city's ritual: the storm's shadow on the land, the storm and the beam (`ritual.js`, docs/HD2D.md §6b; only while a city holds one); particles (additive) | `borders`, `grid`, `particles` |

The light model (scene pass): a wrapped sun term (broad light masses; the stepped light bands, off
since §16, were removed 2026-11-10) whose boundary the brush marks break (§5.1), coloured
shadows (a cool sky ambient and a shadow tint; a cast shadow's floor is lit by a cooler sky fill
rather than a dimmed sun, so shade stays saturated), broad cloud shadows drifting slowly, anchored to the world (two octaves: no plot-sized blots), local
light pools, rim light on silhouettes (stronger on units), soft metal highlights, light through
leaves, an aerial haze with distance and valley mist, and the fog of war (§9). HUD text and the
interface marks are never filtered: the strategic overlays draw after the post passes and the
labels on the 2D canvas.

### 5.1 Brushwork on objects

At the gameplay zoom the paint filter ran at a third of its strength (it would erase roads and
units), so the painting on trees, buildings and rocks has to be on the surfaces themselves. (The
paint filter and the ink outlines this section mentions were off in every preset since §16 and
were removed 2026-11-10, §12.) The
prop shader (`PROP_FS`) lays brush marks in each object's own space (`vObj`, scaled to the map but
not posed or swayed, so the marks ride on swaying leaves and never swim under the camera):

* **Marks** (`dab2`/`objDabs`): one per cell of a jittered lattice, projected onto the surface from
  the three axis planes. Each has its own size, length and tone, a three-lobed rather than
  elliptical outline, and an orientation within one fan (one hand); where marks overlap, the one
  pressed hardest wins, so a surface reads as stroke laid over stroke. Tones come from a triangular
  distribution: most marks near the middle, few strong accents (no polka dots). Foliage takes leaf
  clusters at two sizes (a few to a crown at 96 px a plot, more close up), everything else longer
  strokes; each size fades out as it shrinks below a few pixels. On a crown a dark mark fades toward
  the fully lit planes and a light one toward the turned-away planes, so the marks turn the form at
  its turning instead of punching holes in the light mass. Matte and painted props (rock, timber,
  plaster) take the strokes strongest: their flat facets are where the brush must show.
* **They push the light**: a mark's tone moves the sun term before the light/shade band
  (`lightAtJ`), so where light turns to shade the boundary is laid in marks, each light or dark, and
  likewise a cast shadow's soft edge. Light marks lean warm, dark ones cool (broken colour).
* **Gouache values**: a crown's final value is laid in flat half-stop steps, each mark shifting
  where the steps fall, so a crown reads as a few values of overlapping marks rather than a shaded
  ball (the baked colour ramp, the ambient and the occlusion gradients are all flattened alike,
  while the hues stay broken). Other props get a gentler version (flat-painted planes), the marks
  deciding more of where the steps fall on matte ones. Units get a light hand and no steps: they
  must read at a glance.
* Crowns lose most of the sky rim (it models them as balls), and their lobes merge in the ink pass
  (above). Only a prop's foliage is a crown: a unit's foliage (a wing membrane, a treant's leaves,
  moss) keeps the unit's light hand, its full line and its own object id (the x-ray ghost knows a
  figure's own surface by it), and blades of grass and reed (`MAT.BLADE`) are lit as leaves but
  drawn as lines, with the full ink and kept sharp by the paint filter.

### 5.2 Water

The sea is one plane at sea level (`SEA = 0`); lakes share it (only their floor differs); rivers are
ribbons along their beds (`vExtra` = across the channel, -1..1, and the distance downstream). The
water is drawn last, over a grab of the scene (`Pipeline.grab`), so `WATER_FS` can read what lies
under and around it:

* **Rivers** are broad: `world.js` `RIVER_HALF` (0.28) from the river line to the water's edge, which
  wanders by up to `RIVER_WANDER` (0.035; at most 0.63 plot of water), and `RIVER_BANK` (0.385) to the
  bank tops (until 2026-12-21 0.19, 0.03 and 0.3). What keeps off a river reads these: bridges span
  0.86 of a plot, fields and fences stop at the bank tops, towns, garrisons and carts stand clear of
  the water. The lines turn on arcs of half a plot's radius round the plot corners, the widest two
  edges leave room for (`rounded`; the ribbon would fold over itself in a tighter turn), with a long
  low meander that fades at the ends; at a junction the main line runs straight through and the
  tributary ends inside its water. A river whose last corner lies within 0.45 of the water runs on to
  it in a bend (`toShore`): a plot's corner is on land up to a third of a plot from the drawn shore,
  so a river that ended there stopped short of the sea. `World.mouths` keeps where each crosses the
  shore. The mesh is made in `rivers.js` (`riverMesh`). The bed is flat under the water,
  then a steep cut bank; the terrain mesh is too coarse to draw that shoreline, so `WATER_FS` draws
  it (a world-anchored wandering edge, antialiased, rounded where a river is capped). Ribbons carry
  the bend and the distance past the river's end (`aFlow`). River water is painted rather than seen
  into (`riverDeep`): turquoise at the banks, blue mid-channel, deep blue in the deepest band, with
  bands and short ripple strokes drifting with the current and lighter water on the inside of bends.
  Foam (`riverFoam`): thin tapered streaks down the channel swinging into swirls, white water piled
  against the outer bank of bends, a foam line along the banks, rings round rocks and wakes behind
  them (from the grabbed depth); each layer moves at one speed, and remembered water stays still.
  Where a river runs steeply (the ribbon's `aExtra.w`, `rivers.js` `riverFall`: the water's drop a
  plot along its line, carried about half a plot past the foot; on level land it stays under about
  0.2) the water turns
  white, streaked down the slope and running fast, its edge broken by a noise -- the falls off the
  hills; over the HD-2D map's face into the sea stands a sheet of its own (docs/HD2D.md §5f). The rings and wakes are off there (from
  a drop of 0.15 to 0.3): their depth tests take the water for level over a bed well beneath it,
  and on a slope the terrain mesh (RES vertices a plot) comes up to the surface, so they found the
  bed all over the slope and drew their lace on it as a net of white cracks.
  Banks: dark wet earth under grass (no sand), and `dress.js` `placeBank` lays clusters of boulders
  at the water's edge, a few out in the stream, reeds and grass, and `feat.overhang` (bank grass rooted
  just behind the cut bank's top, `RIVER_BANK` + 0.005-0.04, arching out so its tips fringe the
  water's edge, its lowest blades dark as a wet line), clear of road crossings, towns, fields and held
  plot centres.
* **Seen through**: the floor (and a hull's keel, a pier's legs) bent by the waves and absorbed along
  the path through the water (the grabbed depth less the surface's): a clear sandy shelf, then
  turquoise, then the deep's own blue. Only the waves' tilt bends the view (a flat surface is seen
  straight through), and less in the shallows. Rivers carry silt and close over their beds sooner;
  their edges dissolve into the banks, and where a ribbon runs out over the sea (the ground under it,
  uncut by the channel, is below sea level) the sea shows instead, along a broken edge. At the far zooms the ground is coarse, so the water never reads clearer than the height
  field's true depth (else a small lake reads as a pale salt pan). The floor carries **caustics**
  where it is seen: two drifting cellular nets, warped into curves, found where the view ray meets
  the floor and added through the water (`WATER_FS`), dimmed at the gameplay zoom (a close-up
  detail).
* **Mirroring**: the reflected ray is marched through the grabbed depth (banks, trees, sails); where
  it finds nothing, a painted sky with the very cloud field that shadows the land, met at the
  clouds' height, so cloud reflections drift. Fresnel would make the mirror all but invisible from
  the game's camera, so its strength is painted: a floor plus Fresnel toward the horizon, broken into
  level strokes (warped, drifting) on the sea and along the current on a river. The deep mirrors
  less and tints what it mirrors with its own blue, so open sea stays darker than the shelf (coast
  against ocean reads by value).
* **Waves**: a swell of long crests travelling across the map's diagonal under two drifting ripple
  layers, all anchored to the map (periodic over a wrapping map); a river's ripples are drawn out
  along its current (its direction recovered per pixel from how the downstream distance changes on
  screen) and run fastest mid-channel (a fast layer weighing most there, a slow one at the banks:
  each layer moves at one speed, since a speed varying across the channel would shear the pattern
  further every second).
* **Glitter**: the sun is on the camera's side, so a flat sea never reflects it; small steep facets
  on the swell's crests do, flashing as short level marks that twinkle -- in the sun only, in sight
  only. Each has its own length, width and slant; as the zoom shrinks the cells a glint keeps about a pixel's width,
  and fades out only once even its length would be a few pixels. They bloom a little and the paint
  filter spares them.
* **Surf**: the swash breathes up and down the beach in lacy foam and rollers run in to it (only
  where the floor shelves toward a shore: over a flat or bumpy floor the depth's contours would close
  into rings offshore, and the floor must keep rising toward land across the pixel's neighbourhood,
  else a bump's flank makes a lens); rivers lace their banks and carry flecks; a foam collar laps wherever
  something breaks the surface offshore (found from the grabbed depth round the pixel). The edge of
  the unexplored is no coast, so no surf is drawn within half a plot of it. Hulls sit at a small
  draft (`world.js` `DRAFT`: ships, boats, wrecks, swimmers), so their keels are in the water; what
  lies on the surface (a resource's ripples, a whirlpool, a floe) floats at the sea's level.
* Remembered water calms: its surface lies flat, without glitter or caustics, its surf, lace, mottle
  and the strokes breaking its mirror at rest (only the mirrored clouds drift on, as cloud shadows
  drift over remembered land). Across the frontier the moving and the calm values are mixed, never the
  time itself (time scaled by the fog would shear the waves further every second). The fog of war
  and the haze apply to what the water adds, not twice to what is seen through it (the grab has
  them already). Marsh pools (painted in the terrain) are peaty, darker and greener than open water
  (marsh is land), with a faint drifting sheen.
* Seeing into the water and the mirror read the grabbed view depth, which only a float target holds:
  without float colour buffers the water is drawn opaque, mirroring only the painted sky (no
  reflected banks or ships).
* **No NaN under the water.** On a real GPU (an NVIDIA laptop, ANGLE on Vulkan) lakes and the
  shelf showed dashed black lines along contour-like curves: non-finite pixels in the HDR colour
  target (about 2,500 in the lab's `scene=hd2d&ts=168&cx=13.8&cy=9.6`). The terrain wrote them, not
  the water. `TERRAIN_FS` took its bumps' derivatives (of the world position, and of the crags' and
  the materials' heights) inside branches and after the deep floor's early return. In a 2x2 quad
  some of whose pixels had left, the GPU gave zero derivatives, so the bump normalised a zero
  vector. The NaN normal lit a NaN colour along the branches' edges (the deep floor's contour at
  -0.3, the rock mask's), and the water spread it: it sees that floor through itself
  (`floorCol * T`, NaN even with refraction off), and its mirror and foam collar read the grab
  around the pixel. SwiftShader runs a quad in step and never showed them. Now every derivative
  the bumps use is taken where the whole quad runs (at the top of `main` or outside the branches);
  a pixel whose quad the deep floor's return splits goes unbumped (a line of pixels under 0.3 of
  water). The frame is otherwise unchanged. On Direct3D 11 the world position's derivatives, though
  taken at the top of `main`, still came out zero along the deep floor's contour (491 NaN pixels in
  that lab view; FXC may move them past the return), so `bumpD` leaves a pixel unbumped where its
  vector has no length (or is NaN) instead of normalising it: 0 non-finite pixels on Direct3D 11
  and Vulkan. The HD-2D compose still mends any non-finite pixel, as a guard (docs/HD2D.md §6).
  A shader cannot test for NaN with `isnan`/`isinf` on Direct3D 11 (FXC folds them to false, and
  its `min`/`max` return the other operand for a NaN): test the bits (`floatBitsToUint`, the
  exponent's all set), as the HD-2D guards do.

### 5.3 The Sea layer (`sealayer.js`)

The Sea layer (docs/NAVAL.md 10) is part of the world on this renderer and so on the HD-2D map,
not a drawing on the interface canvas over the frame (until 2026-11-11 it was: hatched darkening,
striped tints and pill badges lay over ships, coasts and the light like a sticker; the flat and
isometric maps keep that drawing). It reads only the map's revealed plots (`sea`, `sea_id`) and the
view's `seas` and `outpost_lanes`, as the other renderers do; no field was added. (Until
2026-11-29 also `sea_lanes`, the supply ships' lanes, removed with supply lines: docs/SUPPLY.md.)

| part | where | how |
|---|---|---|
| names | the `sea` pass: after the water (and the packed scene's unpack), before the post passes, into the lit colour (alpha untouched), depth-tested against the scene, writing no depth | each name lettered once into an atlas (2048 wide, shelf-packed: the glyphs in alpha, a blurred halo in red, mipmapped) and laid as a quad on the water (y 0.008) along its sea's axis; its colour through the compose curve inverted (as the HD-2D cards'), so the grade, the moods and the tilt-shift take it as they take the water |
| fog bank | the `sea` pass | quads over the plots under or next to the bank at y 0.13: the per-plot density (`sea.js` `seaFogRamp`: half at the first step past the range, full from the second; held up over the land by its neighbours') filtered between plot centres, broken by a drifting value noise (`uTime`: still when the map does not animate), kept off the land by a filtered water mask, and as thick as the scene's depth behind it is beyond the plane (the scene's linear depth): full over open water, thin over a beach, a ship's hull softened, its sails clear |
| bands, lines between seas, outline | the overlay stage (with the borders, after FXAA, before the HD-2D tilt-shift), on quads over the plots on a sea's edge at the water's surface | per plot its sea's id (an RGBA8 texture, NEAREST), per sea its band's code, colours and strength (an n x 2 texture); the fragment finds the nearest edge of its sea among its eight neighbours (as the borders do) and the coordinate along it. In display colour: graded into the water in the lit pass, a holder's colour washed out to a pale line |
| lanes, cut marks | the overlay stage | ribbons on the water (`sea.js` `laneCurve`: through the plots' centres, corners rounded; subdivided to follow the ground where they come ashore at a port), dashes flowing toward the home port with `uTime`; the part past a cut dotted; the cut a ring-and-cross quad |
| buoys | the HD-2D cards (units' instance set, while the layer is on) | `hd2d/dress.js` `seaBuoyKey`: a tarred float, a pole and the holder's banner drawn by code (crossed banners when contested), at the spot `sea.js` `seaBuoySpot` picks beside the name, on the sea's water |
| hover and click | the HUD (`hud.js` `seaHitBoxes`) | each name's letters and each buoy projected to a screen box, for `MapView.seaAt` |

The layout is pure and tested (`sea.js`, `test/sea.test.mjs`): `seaLabelLayout` (the principal
axis of a sea's revealed plots, level when it is about as wide as long, at most 45 degrees, never
upside down; the centre the plot nearest the centroid among the deepest; the letters' height
0.11 x the square root of its plots, 0.3 to 0.8 plot, fitted to 90% of its length), `placeNames`
(the largest seas first; a name that would cover another moves to the next deep plot of its sea,
or shrinks), `seaBand`, `seaFogRamp`, `seaNameAlpha`. The strengths are in one place,
`sea.js` `SEA_LOOK`: the names' alpha by zoom with the layer on (0.5 at 40 px a plot and below to
0.16 at 168) and off (0.26 at 28 px, none from 50), the band's width (0.5 plot) and alpha, the
fog's colour, alpha and height. A sea's band is full for the first 6% of its width and fades over
the rest; it is a little lighter than the holder's colour, so a blue holder reads on blue water.

## 6. Asset recipes

A recipe models one kind of thing with the mesh builder and is registered by name:

```js
import { recipe } from "./registry.js";
recipe("tree.oak", { variants: 8, build(mb, r, { variant, param }) { /* model with mb */ } });
```

* `r` is a seeded generator (the variant number seeds it): variant 3 of `tree.oak` is the same tree
  everywhere. `param` is a recipe-specific string (a race, an architectural family, a mana school).
* **Mesh builder** (`mesh.js`): a transform stack (`push/pop/translate/rotateX|Y|Z/scale/part(fn)`),
  primitives (`box` with taper and skew, `lathe` with wobble, `cylinder`, `cone`, `tube` along a
  path with parallel-transport frames, `sphere`, `blob` (noise-displaced), `prism`, `gable`, `hip`,
  `card`, `tri/quad`) and per-part edits from a `mark()` (`sphereNormals` for soft foliage masses,
  `heightAO`, `heightSway`, `tint`, `displace`). The state (`color`, `mat`, `sway`, `bone`, `ao`)
  sticks to every vertex added.
* **Winding matters.** Props are drawn without face culling and lit on both sides: the shader
  flips the normal of a back face (`gl_FrontFacing`), so thin cards and leaves light correctly
  from behind. A triangle must therefore be wound counter-clockwise as seen from the side its
  normal points to; one wound against its explicit normals (`triN`, `quadN`) is shaded
  inside out. The builder's primitives do this; hand-made faces must too.
* **Vertex format**: position, normal, linear albedo, and `aMat` = (material, sway, bone, baked
  occlusion). Materials: matte, foliage (light through leaves), metal, team (the owner's colour times
  the vertex colour's luminance), emissive, skin, team glow. Bones drive a small idle animation in
  the vertex shader (breathing, arms, cape, wings, tail); sway drives wind. Recipes do not paint
  brushwork: the prop shader lays marks in each object's own space (§5.1), so a recipe models form
  and colour and gets the paint for free.
* **Palette** (`assets/palette.js`): every recipe takes its colours from one designed palette
  (warm daylight key; saturation spent on owner colours, magic and fire), plus the mana schools'
  colours.
* **Scale contract**: one unit = one plot; a humanoid ~0.48 tall, broadleaf trees modelled 0.30-0.36
  and conifers 0.36-0.45 but placed at 1.2-1.3x (on the map a broadleaf stands ~0.38-0.46, a conifer
  ~0.43-0.52, x0.75-1.25 in woods and x0.8-1.15 in the open), a grass tuft ~0.11, a bush ~0.1 tall
  and 0.15 across, great ancient trees 0.8-1.1, houses ~0.15, keeps 0.3-0.4, towers 0.4-0.55,
  resource markers 0.10-0.20. What follows on cities is the modelled town, which the HD-2D map draws
  only where a city's painting is missing (docs/HD2D.md §5c). A city reaches `CATALOG.cityReach`
  from its plot centre and keeps
  within its own plot (the owner's rule, 2026-12-16): a wall ring at 0.4, an
  unwalled town at min(0.43, 0.36 + 0.008 s) for its size s (+1 for a capital). What it cannot
  spread it builds up and fills in: its buildings are scaled 1.7 (a village) down to 0.85 (size
  15+) and stretched upward with size, each kind within a height limit (a keep 0.5-0.86, a tower
  0.46-0.8, a house 0.3-0.42). (Until then a great town spilled onto its neighbours' plots: a wall
  ring at min(0.85, 0.34 + 0.04 s).) The trees, clutter, rocks and bank dressing keep out of its
  reach (`dress.js` `ctx.inTown`), it stands only where it has room (`townRoom`, 64 rays from its centre): it keeps
  to revealed plots on the map, out of a river's water and off its neighbours' fields and buildings
  (and half the ground toward a neighbouring city), its wall pulling in along a bank or a hedge;
  houses, towers and trees on or in front of a unit's ring on a neighbouring plot are dropped from the
  finished plan; its houses keep clear of where the garrison stands and the strip in front of it
  (`dress.js` `garrisonOf`, shared by the plan and the unit figures, mirrored or drawn back out of a
  river); its plate stands in front of its walls. A walled town's wall line (`wallLine`) is planned
  first, slightly out of round and following the ground's contours, and its houses keep inside it;
  after packing, smaller houses and `Plan.fill` close the gaps with back yards (`bld.shed`: woodshed,
  store, kitchen garden, rick; `imp.cart`) and garden trees, and walled human and dwarven towns stand
  in 5-7 clumps of trees at their wall foot (on ground the town may use, off roads: `roadsRound`).
  Town walls and plaster sit at mid values (the human palette x0.8, the palest families x0.9) so a
  town does not glare. Rocks are a mid-value cool grey whose form `rockShader` paints in (lit tops,
  flanks darker as they steepen, dark clefts and foot), so they read without ink; sandstone stays
  warm, basalt and obsidian as they were. Farms: rounded grain rows over furrows, fuller stooks, soft
  haystacks, and now and then a cart or tools in the yard. Foundations, roots and trunk
  flares reach below y = 0 so nothing floats on sloping ground.

### 6.1 The recipe modules

| module | what it models | entries it fills |
|---|---|---|
| `basic.js` | the fallbacks: a tree, a pine, a figure, a house, a rock, a bridge | — |
| `vegetation.js` | oak, birch, pine (and snowy), jungle, palm, ancient (mallorn-like giants with lantern fruit), willow, dead and blighted trees, saplings, bushes, reeds, dry shrubs and cacti, ferns, mushrooms (and glowing), grass tufts | `forest` (a wooded plot's species mix by feature, ground and relief, with undergrowth), `flora` |
| `units.js` | humanoid figures assembled from a race table (human, elf, dwarf, orc, goblin, lizard, undead, demon; `-dark` garb) with body types, headgear, hair, capes, wings, 18 weapons and shields, posed by archetype (warrior, soldier, spearman, archer, mage, priest, worker, hero, scout, settler, cavalry on horse, wolf, boar or nightmare); creatures (wolf, bear, spider, dragon, demon, golem, elemental, skeleton, serpent, angel, bird and fifteen beasts); galleys, ships, catapults | `unit` (every unit type of the game: ~110 name rules, then race by name or civilization, then a fallback by combat class, domain and tier) |
| `architecture.js` | seven architectural families mapped from the civilizations (human, elven, dwarven, infernal, tribal, desert, coastal, with arcane, dark, gothic and northern variants): houses, halls, towers, keeps, walls, gates, wall towers, wells, stalls, banners | `family`, `city` (a layout from size, capital, walls and family: a ring street, a square before the landmark, walls), `settlement` (cottage to town, forts, castles, citadels, towers, pirate ports, goblin forts) |
| `props.js` | rocks by ground (boulders, strata outcrops, crags, obsidian, sandstone), mountains (`feat.mountain`, below), terrain features (oasis, volcano, flames, ice floes, flood silt, scrub, souls, fallout), every improvement (farms, pastures with livestock, camps, mines, quarries, mills, vineyards, boats, lairs and ruins, mana nodes per school), distinct landmarks (Yggdrasil, the Maelstrom, the Dragon Bones, the Pool of Tears, standing stones, ...) and a marker for every resource | `rocks`, `feature`, `improvement`, `bonus` |
| `fx.js` | particle emitters: hell embers, fire and volcano sparks and ash, soul wisps, ancient-forest motes, city sparks by family | `emitters` |

**Mountains** (`feat.mountain`, 2026-11-15; the owner: the peaks looked flat). The terrain mesh has
six vertices a plot, so a peak drawn by the relief alone was a smooth cone under a rock texture. A
peak is a model now: a height field of a few horns, each a summit whose flanks reach further along
its ridges (a few major crests and finer spurs, wandering as they run down) than in the gullies
between, meshed on a 44 by 44 grid (about 2,000 facets) and painted as the rocks are: flanks darker
as they steepen, gullies darker than crests, strata, a ragged coat of snow where the slope holds
it, grass on the gentle ground of the foot; crag teeth on the upper ridges, boulders at the foot.
Six variants; grey rock under snow, more snow on tundra and snow ground, bare sandstone on desert,
basalt on hell's grounds. `mountainOf` (the catalog's `feature` entry) stands one on every peak
plot but a volcano's, a little wider than the plot so a range's mountains stand into each other;
smaller and set back where a unit or an improvement holds the
plot. **Ranges** (2026-11-17; the owner: merge mountains that are close together): neighbouring
peaks are joined by a ridge (`feat.ridge`, `ridgesOf`), so a range is one massif with a continuous
ridgeline and its summits still counted one by one. A ridge is a height field meshed and painted as
the mountain is (`meshField`, `mountainShade`: the same facets, strata and paint, its snow line
reckoned against a mountain's height, so the snow runs on across the saddle): a sharp wandering
crest about 0.6 of a mountain's height where it runs into the two massifs and sagging off its middle
to a saddle at about 0.4, a knob or two along it, a few crag teeth, spurs and gullies down both
flanks, 0.3 to 0.45 of a plot wide on each side at the foot (no ground shows between the two
mountains), no boulders; it ends inside the massifs. Four variants a plot apart, four √2 apart. A
peak plot lays one to its east and north neighbours, and to a diagonal one only when neither plot
between them is a peak (no crossed diagonals in a block of four); only between ordinary peaks (no
volcano, nothing standing on either: `heldAt` in the plot's ctx) the dressing knows (not to the
unknown). It lies between the two mountains' actual places (plot centre + `peakJitter`), along the
link, scaled to its length, rooted by a `foundation` as a mountain is, and draws nothing from the
plot's rng (hashes of the plot index), so the rest of the plot's dressing is as it was. A ridge is
about 1,300 triangles a plot apart and 1,900 diagonally (its simplified copy about 300): a range of
n peaks in a row adds n − 1 of them to its mountains' (about 1,400 each). Ordinary peaks contribute no hill dome or terrain summit: the model supplies the whole
mountain, so a grassy pedestal cannot swallow its lower slopes. Volcanoes keep their terrain cone.
The base is the lowest visible ground sampled across its scaled footprint (`foundation` in the
feature entry, `dress.js`), with the model's skirt buried under it; at a shore the foundation stops
at sea level, where water hides the skirt. Peaks have no crags or boulders of the `rocks` entry any
more, and no boulder cards in the HD-2D mode, only tufts and bracken at the foot. Picking still reads the relief, not the model.

Budgets (triangles, full detail): trees ≤ ~700 (great trees ~2100), units ≤ ~2000, houses ≤ ~250,
keeps ≤ ~1800, a walled size-12 capital ~3–15k (simplified ~6k), ground clutter (tufts, flowers) ≤ 40
and bushes ≤ 150 and cast no shadow-map shadow (a recipe's `shadow: false`), rocks ≤ 200, improvements ~600, resource markers
≤ ~340, landmarks ≤ ~2500. A recipe also gets the generic simplified copy (`buildAssetLOD`) for
distance and shadows whenever simplifying saves at least a third of its triangles.

### 6.2 Extending it

* **A new model.** Add a `recipe(...)` to the module of its family (or a new module imported by
  `assets/index.js`; each module is imported on its own, so a broken one costs only its own
  models). Look at it in the lab grid:
  `node tools/r3d-lab.mjs --out a.png --query "grid=my.thing&variants=6&ts=168"` (`&params=a,b` gives
  each row a param). `node --test assets/test/r3d.test.mjs` checks every recipe builds the same
  twice, has whole, finite triangles and simplifies for distance.
* **A game type to a model.** Catalog entries (`assets/catalog.js` lists the contract of each) map
  the game's types to recipes; a module fills them with `extendCatalog({ unit(name, ctx) {...} })`
  (later modules override earlier ones per entry). Whatever the catalog leaves unanswered, or names
  without a recipe, falls back to `basic.js`, so a new unit or improvement in the game's tables
  never breaks the map.
* **Particles.** `emitters("plot" | "city", ctx)` returns emitters
  (`{dx, dy, dz, color, size, rise, count, spread}`); structures carry theirs as an `.emit` list;
  `scene.js` turns them into GPU point sprites.
* **A light or a preset.** Add an entry to `LIGHTING` or `PRESETS` in `config.js`; the panel lists
  them. A new pipeline switch: a key in `DEFAULTS`/`PRESETS`, a row in `PANEL`, and its use in
  `pipeline.js` or as a uniform in `map3d.js` `frameState()`.
* **A pass.** Passes are methods of `Pipeline` drawing full-screen programs between the targets it
  owns (`this.t`); `render()` lists them in order and times each one (shown in the panel).

## 7. Placement (`dress.js`, `assets/catalog.js`)

The catalog maps the game's types to recipes: `forest` (a wooded plot's species mix by feature,
ground and relief), `flora`, `rocks`, `feature`, `settlement` (cottage to town, forts, towers, in the
plot owner's architectural family), `improvement`, `bonus`, `family` (civilization → architecture),
`city` (a settlement's layout from its size, capital, walls, family), `unit` (unit type, combat
class, domain and the owner's civilization → figure and race), `emitters` (particles). Recipe
modules fill entries; anything unfilled falls back to `basic.js`. Placement is a pure function of
the state and the plot index: woods on a jittered grid (4x4 bigger trees in temperate woods, sizes
x0.75-1.25, the shorter ones tinted darker as the wood's interior) thinned toward open neighbours,
whose thinned edge slots take the catalog's `edge` bushes and saplings, with a glade where a unit,
city or structure holds the plot; open ground scattered by `scatterFlora`: each flora entry in
clumps (`clump`, `spread`) that survive by world-anchored density fields (a meadow field for clutter,
a grove field for trees, `dense` setting how strongly), ~20-30 instances on a grass plot, straw
drifts and bare ground between them on plains, clear of a unit's ring, an improvement's fields,
the roads (`roadsOf` traces them as decals.js paints them), the river, the beach, the resource
marker and a town's reach, trees also out of the line of sight to what stands on the plot, behind
it, or a city; a structure moves to the back of its plot when a
unit stands there; resources at the front-left; bridges where a road crosses a river edge (the
catalog's `bridge(ctx)`: an arched stone humpback, one arch or two on a pier, mostly on east-west
roads where the arch shows, or a flat slab bridge with low walls, mostly north-south; 0.86 long with
footings on the bank tops, centred where the road meets the river's line); a unit
stack shows its top unit with up to two of its company behind it (at a city, at its gate).

## 8. Readability and interaction

* **Camera**: perspective with a narrow (24°) field of view, looking north; pitched ~62° from the
  horizon far out and ~38° close up (~48° at the normal zoom, 96 px a plot); zoom steps 28-220 px a
  plot, eased; drag, arrows, minimap and wheel work as in the other renderers.
* **Picking**: the ray under the pointer is marched over the heightfield and refined by bisection; a
  click selects what you see in front (a mountain hides what is behind it).
* **Marks**: team rings under every stack (gold-rimmed when selected), hover / selection / target
  frames and the path on the ground, borders, all crisp over the painted frame and ghosted through
  trees and buildings; city plates (size, name, capital crown; an enemy's red, with crossed swords),
  stack tags (the owner's colour, the relation, the stack's force, an enemy's threat, an own
  stack's state: docs/HD2D.md §9b) and health; below 60 px a plot a shield pin in the owner's
  colour carrying the force, with the owner's leader and civilization on a plate beside it.
  The name fits to the right or left of its shield, clear of the screen edge, city marks and
  other shields. Where neither side fits, the shield still carries the force. Resource pins
  use their own art and are drawn at device resolution.
* Units walk between plots (a short glide with a step bob, then keep facing their heading, turned at
  most 100° from the camera); nothing moves under `prefers-reduced-motion`.

## 9. Fog of war and hidden information

The 3D renderer sees only what the other renderers see: the server's map arrays (unrevealed plots
are -1 everywhere; fogged plots carry what was seen) and the units in sight. Unrevealed plots are
modelled as flat *void* (no hidden plot shapes the height of its neighbours, no river or road is
traced through them, nothing is placed on them). A town builds only on revealed plots on the map:
its shape follows the edge of the known, never what lies beyond (the plots' visibility is part of
its layout's cache key). No unit is drawn on a remembered plot (the view has none). Particles fade
out of sight. The water reveals nothing either: it mirrors and is seen through only to what was
already drawn (the grabbed scene), no surf marks the edge of the unexplored as a coast, and
remembered water calms (§5.2).

**The cloud sea** (2026-11-28; until then the unexplored was dark parchment behind a brushy,
burnt-paper frontier). The known world lies in a sea of cloud. It is one field in `COMMON`
(`shaders.js`), laid by every surface that can show the unknown -- the terrain, the sea floor's
cheap shortcut and the water (sea and rivers) -- so where the water meets the unknown both paint
the same cloud, and read back by the HD-2D mood pass, which leaves it as drawn:

| part | how |
|---|---|
| explored-ness (`cloudKnown`) | the four nearest plots, each 1 when known (remembered or seen: `clamp(vis * 2, 0, 1)`) and 0 when not or off the map, blended between their centres (smoothed, or linearly). Unlike the filtered visibility it is 1 all over known land, remembered land included, so no noise can put cloud on it, and it runs from 1 to 0 over the whole step from a known plot's centre to an unknown one's |
| billows (`cloudBillow`) | three octaves of value noise (0.26, 0.62 and 1.5 cells a plot) on a plan whose north-south is drawn out to 0.6 (`cloudPlan`: the low camera foreshortens it, and billows laid square on the map lay across the screen as ripples on water), the finer two looked up through the broad one turned by it (a third of a plot, in a direction that winds with the noise: the masses round off and no direction is drawn out; their lattice's rows showed at the far zoom), drifting with `uTime` (still when the map does not animate). The arithmetic noise in every program (`pnoiseA`, not the hash texture some have), so the mood pass finds the same cloud |
| cover (`cloudCover`) | the edge is found in the explored-ness displaced by the broad octaves (about a third of a plot) and pushed by the finer ones, so it runs in lobes off the plot grid and thins over about half a plot; then held off a known plot's centre (none within about a sixth of a plot) and whole over an unknown one's. By water (the water itself; the ground with water among its four plots) it is whole further out, so the seam where the unknown's floor stands above the sea (world.js `BASE`) lies under it, with no rim there |
| colour (`cloudColour`) | puffs standing out of a darker floor: the height drawn up into soft-edged masses, pale on top and on the side turned to the light (the upper left of the view: the billows' fall toward it), shaded on the side turned from it. The display colours are `map3d.js` `CLOUD` (hollow `#4a4350`, body `#706776`, lit `#a097a4`, rim `#cfc6cc`: a violet-grey storm cloud; until 2026-12-13 it was blue-grey, `#5f7888`, which a playtester took for water: the sea's hue, and its pale rim along the known land read as surf), put through the compose pass's filmic curve inverted and the exposure (`cloudUniforms`: `uCloudLo/Mid/Hi/Rim`), so the cloud comes out of the pipeline as chosen; it takes no haze and no fog of war |
| laying it (`cloudOver`, `cloudLay`) | the surface's colour mixed toward the cloud by the cover, a faint pale rim (the cloud's lit edge, 10-19% toward the rim colour; it was 20-38%, a white line along the coast of the known) where the cover is about half. The terrain's alpha (the keep mask) and emission go with the cover |

Deep in the unknown (explored-ness under 0.03, the cover whole whatever the noise) the terrain and
the water write the cloud alone and return before any of the ground's painting, the light, the
shadow taps or the water's work. Under the cloud's edge the ground is the nearest known ground's,
as before (the pixel-art ground's weights renormalized over the known plots; a slate where none of
the four is). Props and cards stand only on revealed plots, whose centres the cloud never covers.
The water's surf is kept off the frontier by the same explored-ness. The overlays (borders, grid)
still end where the visibility falls under 0.2.

**Remembered land** lies under a thin mist (`fogVeil`, through `fogOfWar`): 62% of its colour kept,
its value about 0.8 of the visible, slightly cool, then lifted 30% of the way toward the cloud's body
(`uVeil`, in the scene's light). The props, the HD-2D cards and the Sea layer take the same veil in
the scene's light (the cards and the Sea layer after their colour's curve is inverted); the Sea
layer's marks drawn after the post passes veil toward the body as a display colour. So visible
reads against remembered (the mist), and remembered against the unknown (its land, woods and towns
under the mist, the cloud's own billows beside it).

**Remembered sea** (2026-11-29) is not veiled as the land is. Under the land's veil it came out as
a darker, flat copy of the cloud beside it (the sea's blue is already near the cloud's, and the
veil took the rest): a grey slab with the plot grid's outline. The sea and the lakes take a veil of
their own (`fogSea`: 90% of the colour kept, a step down, 8% toward the cloud; a river keeps the
land's, `fogVeilBy` is the veil with its measures as arguments), so remembered water is a still,
dimmer sea; and out of sight the cloud drifts back over it: `WATER_FS` lays the cloud's own billows
over remembered water at part strength (`MIST_COVER`: 22% in their hollows, 64% on their puffs),
coming in over the water's depth from a shore (`MIST_SHORE`: none over the surf and the shallows,
so the coast and what lies off it stay drawn) and never on a river. Where the mist meets the
unexplored's cloud the two run together, without the pale rim of the cloud's edge. The remembered
sea is then the cloud sea's thin edge: the exact line between explored and unexplored open water
is a gradient on the map (the minimap still draws it exactly). The mood pass leaves about the
mist's mean share of remembered water as drawn (by the visibility alone; it does not work the
billows or the shore out again). In `WATER_FS` the mist shares the billows and the cloud's colour
with the unexplored's cloud laid there (`cloudLayOf`): no further copy of either function in the
compiled shader (§11.1).

The HD-2D mood pass (`MOOD_FS`) works the cover out again from the depth's map point and the
visibility (`cloudCoverAt`; `uVis`), and leaves the cloud as the scene drew it: no region mood,
land grade, hell crack or end-of-the-world red over it (the water's mark, the object id -1, tells it
where the cloud reaches further over water). The minimap draws the unrevealed world as the same
violet-grey, softly mottled (`map.js` `uncharted`). The isometric and flat maps keep their own fog.

A played game at turn 44 (visible land, remembered land under the mist, the cloud over the rest):
[hd2d/fog-cloud-sea.jpg](hd2d/fog-cloud-sea.jpg).

## 10. The lab, tests and tools

* **Lab** (`crates/ffh-play/r3d-lab`, `tools/r3d-lab.mjs`): the real renderer on synthetic scenes
  without a game server: the vertical-slice `showcase`, recipe grids
  (`grid=tree.oak,tree.pine&variants=6`, `&params=a,b` a param per row, `&float=1` on water),
  settlements side by side (`scene=cities&civs=CIVILIZATION_BANNOR,CIVILIZATION_KHAZAD&sizes=2,6,12&imps=IMPROVEMENT_TOWN`),
  any map written as legend rows and dressed by the real placement (`rows=.www.kkk.,.zzz.qqq.`;
  `scenes.js` `LEGEND`; `&wrap=1` wraps it east-west, `&hidden=x0,y0,x1,y1` leaves a rectangle
  unrevealed, `&river=5,8;5,7;...` runs a river along those plot corners, y from the south,
  `&routes=2,0;2,1;...` lays a road on those plots),
  overlays (`&sel=x,y&path=...`), any pipeline override (`&r3d={...}`).
  `node tools/r3d-lab.mjs --out a.png --query "scene=showcase&ts=96"`; `--shots FILE` for many;
  `--serve` to open it in a browser; `--stability` for the panning test (§11);
  `r3d-lab/compile.html` for each program's compile times (§11.1).
* **Web test** (`tests/web.rs`): every module is embedded and reached (the on-demand import counts).
* **Node tests** (`assets/test/r3d.test.mjs`, run by `tools/web-check.sh`): the ground is seamless
  across a wrapping map's seam and a pure function of the map; unrevealed plots shape nothing
  (pretending the server had sent a hidden mountain and river changes no height); river edges chain
  into continuous, carved lines; every recipe is deterministic, finite and simplifies for distance;
  every unit type of the game gets a figure that builds; a scene's dressing is deterministic, uses
  only registered recipes and places nothing on an unrevealed plot.
* `tools/r3d-perf.mjs` (§11) and `tools/r3d-compare.mjs` (the same plot on the isometric map and
  on the HD-2D map at three zooms; the 2D art map and this renderer's own mode are retired from the
  client).
* **GPU bench** (`r3d-lab/bench.html` + `bench.js`, assembled by `tools/r3d-bench.mjs`): the real
  renderer on a real game's map (`--save`: an `ffh-play` save, e.g. `stage corrupt`; its data, map
  and view replies, the whole map revealed, are exported to `lab/game.json`) at two spots, three
  zooms (40, 96, 150) and three resolutions (720p, 1080p, 1440p), plus the quality ladder's 75%
  render scale at 1080p, with the default look and the ladder off. Per case: the median wall time of
  a synchronous frame and, where the browser offers GPU timers, the passes' GPU times; plus the world
  build. Published as a claude.ai artifact, it runs on its own when opened, on that browser's GPU,
  and stores each run in the artifact's database (`runs`, the `db` capability), so results from
  real cards come back without anyone copying commands or numbers; anyone the owner shares it with
  can run it, and saving needs Contributor access or more. `node tools/r3d-bench.mjs --save SAVE
  --check` runs one case headless (`#quick-software`) to prove the page works; `--serve` serves it.
  **Out of date (2026-12-21):** the tool copies only three of the client's modules from outside
  `r3d/` (`APP_FILES`), and the renderer now imports many more, so the assembled page cannot load
  until that list is brought up to date.
  The location hash takes plain tokens: `#quick` (one case), `#software` (run on a software
  rasteriser too; `globalThis.FFH_FORCE3D`, the page's form of `?force3d=1`).
* **Software or GPU.** The lab, compare and perf tools render with SwiftShader by default (software:
  works anywhere, including GPU-less containers, but a 3D frame takes seconds). They pass `force3d=1`
  so the software-GL guard (§1) lets them draw rather than falling back to the isometric map. On a machine
  with a GPU, `--gpu` draws with it (Chromium's full headless mode); each tool prints the WebGL
  renderer it got first, so a silent fallback to software is visible. Real frame rates come only from
  a GPU run (`node tools/r3d-perf.mjs --gpu --save ...`) or from the panel in a browser.
* `ffh-play stage corrupt DIR`: the vertical slice's real game (below).

### 10.1 The vertical slice

Two scenes, the same renderer:

* **A real game** (`ffh-play stage corrupt DIR`, `src/stage.rs`): seed 11 (or, when an AI change
  leaves seed 11 with no evil civilization holding a capital at turn 200, the first of seeds 12 to
  30 that has one; the command reports the seed), a standard map at low sea
  level, the human as the Ljosalfar against six AI civilizations, 200 turns of AI autoplay. Then
  the heartland of the evil civilization with the most cities is corrupted by FfH2's own hell rule:
  every land plot it owns within two plots of its capital takes the plot counter an Infernal owner
  gives its plots each turn (`plot_change_plot_counter(p, 100)`, the Infernal branch of
  `CvGameUtils.doHellTerrain`), so its terrains turn to burning sands, broken lands and fields of
  perdition and its resources to their hell kinds, as in play. Nothing about the scene is staged
  for the renderer beyond that: what stands within six plots of the corrupted capital is what the AI
  game produced — sea, coast, a river with flood plains, tundra, grassland, plains, desert, hills
  and a peak, 32 forest plots, roads, a pasture, a plantation, a winery, a mine, the Seven Pines
  (a unique landmark), raw mana and seven other resources, three Svartalfar cities, ten
  warriors, archers, workers, a hunter and a wild elephant. `node tools/r3d-compare.mjs --save DIR/corrupt.ffhsave --x 48 --y 15` renders it
  in every renderer. The shots below (centred on the corrupted heartland between Gereth Minar and
  Thariss, 96 px a plot except where noted) are from the review-fixes tree:

  | renderer | |
  |---|---|
  | 2D pixel art | [slice-art.jpg](r3d/slice-art.jpg) |
  | isometric 2.5D (the earlier look; docs/ISO.md has the current one) | [slice-iso.jpg](r3d/slice-iso.jpg) |
  | 3D, every stylisation off | [slice-3d-plain.jpg](r3d/slice-3d-plain.jpg) |
  | 3D painterly | [slice-3d-painterly.jpg](r3d/slice-3d-painterly.jpg) |
  | 3D painterly, close (168 px) | [slice-3d-close.jpg](r3d/slice-3d-close.jpg) |
  | 3D painterly, far (40 px) | [slice-3d-far.jpg](r3d/slice-3d-far.jpg) |

  Against this same scene the review found its findings; the 3D painterly shot now reads cleanly
  (short daylight shadows, slate-violet Svartalfar cities, distinct hell terrains), see
  `docs/r3d/REVIEW.md`.
* **The lab showcase** (`r3d-lab/scenes.js` `showcase`): a 24 × 14 synthetic map that puts every
  kind of thing the renderer draws in one view — sea, coast, a river with a bridge, roads, plains,
  grassland, marsh, a mountain range, hills, forest, an ancient elven forest with a city, a volcano
  in hell terrain with an infernal city, farms, mines, villages, a mana node, units of several
  races and creatures (a dragon among them) — built from the real type tables (the lab's
  `data.json`), so the same catalog code runs on it.

### 10.2 Verifying renderer and visual work

This is a game. The owner looks at the result and reports regressions, and a regression costs a
follow-up fix, not harm. Verify in proportion: fast iteration beats exhaustive pre-checking. Use
parallel work to fan out independent areas, design alternatives, or research — not to multiply
verification. Rules-engine work keeps the hard rules in `CLAUDE.md`.

**Tiers (pick by the change):**
- **Small** (a constant, a palette, a doc, a one-function fix): self-check only. One cropped render
  of what changed, or none if it isn't visual. No review agent.
- **Medium** (a new effect, a reworked area): self-check, then at most one reviewer agent working
  from the code and the renders already made (at most 2 small new frames). No refute round: judge
  its findings yourself (would the author's one-line reply win? then drop it).
- **Large** (a new look across the map, a pipeline change): one review round with 2–3 critics in
  parallel; a refute pass only for high-severity findings that would change direction. At most one
  round per batch.

**Screenshots and renderer choice:**
- Screenshots for the owner are taken on the HD-2D map (the owner's rule, 2026-11-11: `?force3d=1`
  where a GPU-less host falls back to software WebGL). The flat and isometric maps are for debugging
  and backup; judge and show a look on HD-2D, and design for it first. The isometric map is
  deprecated in favor of HD-2D and is to be removed (the owner's decisions, 2026-11-29; docs/ISO.md),
  so nothing new belongs on it.

**Rendering (SwiftShader takes 10–30 s a frame on software GL):**
- Iterate on small renders (`--w 512 --h 320`) or crops of the changed region. Full 1024×640 sets
  and a real-game capture (`tools/r3d-compare.mjs`) only for a batch's final check.
- Review agents read existing renders and render only if they truly must.
- Never wait idle on a render, perf run, or review: run it in the background and work on the next
  independent item meanwhile.

**Batching:**
- Group related items: one verification round and one final render set per batch, not per item.
- Run `tools/r3d-perf.mjs` and `tools/r3d-lab.mjs --stability` only at milestones (a batch that
  changes shader cost or anything world-anchored), as one A/B against the previous milestone: same
  save, same binary, the old tree via `git archive`. Update §11 below then.

**Huge-map shader gate (the owner's rule, 2026-11-11; holds at every tier):**
- Any change to a shader, or to what the renderer builds for the map each sync (meshes, textures,
  atlases, instance buffers), must be tested end to end on the largest case with
  `node tools/r3d-huge.mjs --bin <built>/ffh-play` (add `--layer sea` when the change touches a map
  layer): a new Huge game, the HD-2D map zoomed out, debug reveal switched on. The revealed map must
  arrive and one complete frame draw within 30 s under SwiftShader (10 s with `--gpu`), with no
  console error and no crashed tab. A change that fails this is not finished: say so, don't merge
  it. (Why: the sea names' halo was blurred once per letter, unnoticed with five seas known and a
  frozen tab with the 200 of a Huge map revealed.)

## 11. Performance

A frame builds at most 6 chunks of ground (16 coarse ones on the far view). Past that a near chunk is
drawn coarse, a far one waits, and the frame asks for another (`scene.budget.short`), also with
animation off, so that no hole stays. What is missing meanwhile shows the cloud's colour.

Measured in headless Chromium with SwiftShader (a CPU rasteriser; WebGL renderer: ANGLE / Vulkan
1.3 SwiftShader), on the real-game slice (`stage corrupt`, centred on the corrupted heartland).
**These are a CPU rasteriser's times -- several seconds a frame -- and say nothing about a real GPU;
only the _relative_ costs of the passes carry over.** `--gpu` measures on the machine's GPU; the
owner can run `node tools/r3d-perf.mjs --gpu --save DIR/corrupt.ffhsave --x 48 --y 15`.

Per-pass GPU cost (SwiftShader, painterly preset, one run; `r3d-perf` disables the quality ladder
while measuring, so these are the full pipeline's costs, not a degraded level), with each pass's
share of the frame (absolute times vary by tens of percent run to run on a shared software
rasteriser -- only the shares carry over):

| pass | ts 40 (far) | ts 96 (gameplay) |
|---|---|---|
| scene (geometry + shading, brushwork) | 2585 ms (~60%) | 3693 ms (~64%) |
| kuwahara (paint filter) | 673 ms (~16%) | 1386 ms (~24%) |
| water (grab + sea and rivers) | 368 ms (~9%) | 324 ms (~6%) |
| shadow | 275 ms | 128 ms |
| overlay | 79 ms | 102 ms |
| finish (ink + grade) | 40 ms | 32 ms |
| glow | 32 ms | 33 ms |
| ssao | 26 ms | 20 ms |
| fxaa | 12 ms | 11 ms |
| compose | 10 ms | 9 ms |
| **whole frame** | **4291 ms** | **5793 ms** |

The scene pass dominates and the Kuwahara paint filter is the clear second; the water (one
full-screen-ish pass over the sea: refraction, a 20-step mirror march, glitter, surf) is a distant
third, and FXAA (§5, F17) and the other post passes are cheap. The ground's laid marks (§4) cost
next to nothing in themselves (the scene pass measures the same with `dabs` 0, `r3d-perf --configs
no-dabs`, a configuration since removed from the tool); the larger terrain shader that carries every ground's hand costs SwiftShader about 13-15%
of the scene pass (about 7% of the frame) against the earlier smooth ground. The quality ladder (§12 `autoQuality`) therefore drops the paint filter
(now off by default anyway) and the water's reflection march first and the render scale (which scales
the scene pass) second. With the paint filter off (the default since the look-target batch) a
software frame of the reference scene took ~18 s against ~31 s with it at 0.45 (one run each).

Initial world sync (CPU, this slice): textures 195 ms + dressing 425 ms + instance upload 436 ms +
paint layers 236 ms + world 41 ms, about 1.3 s for the full redress of ~10.8k props and 123 unit
figures; per-move redressing is incremental. On a more crowded map this is the ~2 s of start-up
JavaScript noted in §14 -- spreading it over frames or onto a worker is a next step.

Panning stability (`tools/r3d-lab.mjs --stability`, showcase at 96 px; pan, then re-align by the best
whole-pixel shift and compare): mean |diff| about 1.6 of 255 with 1.1% of pixels off by more than 24
for the painterly preset (1.1 / 1.2% plain, 1.7 / 1.3% painterly with the paint filter off) -- low
crawl, from the texel-snapped shadow frustum and the world-anchored paint, brush marks and grain.
Over water (`--query "scene=showcase&cx=3&cy=6&ts=150"`): 0.8 / 0.4% painterly, 0.6 / 0.4% plain;
what is left sits on parallax edges and ship rigging, from the screen-space refraction and mirror
taps. FXAA is on in the painterly figures.

Milestone A/B, look-target batch 2 (baked ground materials, leaf-cluster crowns, clutter massing;
`r3d-perf` on the `stage corrupt` save at (48, 15), ts 96, painterly, one run each, the same binary
with each tree's assets; SwiftShader): frame 6024 -> 5353 ms; scene 4950 -> 4155 ms (the terrain
shader went from ~60 noise sites with lattice loops to ~25 broad noise calls plus 2-8 texture taps);
shadow 150 -> 307 ms (the leaf cut in the shadow map); water 544 -> 516 ms. Start-up: dressing
238 -> 311 ms, world 16 -> 37 ms, props 23.9k -> 25.0k. Panning stability (`--stability`, showcase
ts 96, `{"animate":false}`): mean |diff| 3.90 -> 4.47, pixels off by > 24: 5.19% -> 5.03% (the
share that moves is unchanged; the mean rises with crisper, higher-contrast detail). The paragraph
above predates the paint filter going off and the materials; its 1.6 / 1.1% figures are older still.

Milestone A/B, the Sea layer in the world (§5.3; 2026-11-11): `r3d-perf --layer sea|terrain` on
the `stage sea` save at (7, 17), 1280 x 800, the HD-2D preset, the same binary with d435be46's
assets (`git archive`) against the new ones, two interleaved rounds each (SwiftShader; GPU times
of the passes by wall clock, median frame of 3):

| | ts 40, base | ts 40, new | ts 96, base | ts 96, new |
|---|---|---|---|---|
| Sea layer on: frame | 2013, 2034 ms | 2249, 2076 ms | 2841, 2508 ms | 2849, 2567 ms |
| on: `sea` pass (fog bank, names) | -- | 74, 72 ms | -- | 48, 42 ms |
| on: `overlay` (+ bands, lanes) | 209, 206 ms | 283, 272 ms | 329, 274 ms | 344, 322 ms |
| Sea layer off: frame | 2323, 1958 ms | 2296, 2072 ms | 2638, 2501 ms | 2600, 2462 ms |
| off: `sea` pass (the names, faint) | -- | 11.5, 10.9 ms | -- | not drawn |

With the layer on, the two passes add about 140 ms at the far zoom (about 7% of a frame; the fog
bank, over half the screen there, about half of it) and about 70 ms at the gameplay zoom (about
3%); the old drawing's cost was on the CPU (the interface canvas), outside these GPU figures. Off,
the faint names cost 0.5% at the farthest zooms and nothing from 56 px a plot. The first version
drew both planes as a quad over the whole view (+330 ms, about 13%); they now cover only the plots
that draw (a sea's edge plots; those under the fog bank), and the bank takes one noise, not two.
Reading the scene's noise from the hash texture (NOISE_TEX) changed nothing measurable: under
SwiftShader the cost is the covered pixels, not the shading. Frame times drift by 10-15% run to
run here; the pass times are the steadier measure.

**The HD-2D map's ground in steps and as pixel art** (2026-11-16, docs/HD2D.md §5f, §5g; the same
save and binary, `r3d-perf --configs hd2d`, the tree before against the tree after under
SwiftShader at 1280 x 800): a frame 1105, 1158 and 1170 ms before, 1080 and 1116 after at 96 px a
plot; 1007, 1014 and 1013 against 1045 and 1067 at 40. The `scene` pass 409, 409 and 395 to 386
and 388 ms at 96 (the terrain's program lost its painted branches as the tiles came in); the
`overlay` at 40, which draws the terrain's meshes again, 121 to 142 ms (25 to 37 thousand
triangles there with the cuts and the faces; 166 to 200 thousand at 96). Bringing the whole
revealed map up to date: the map's textures about 107 to 182 ms (the height texture's second
channel), the dressing about 373 to 481 ms. Panning stability (`r3d-lab --gpu --stability`,
`scene=hd2d&renderer=hd2d`, `{"animate":false}`, a 4 px pan; the tree before against the tree
after): mean |diff| 7.63 -> 7.60 with 10.73% -> 10.81% of pixels off by more than 24 at 96 px a
plot, 8.15 -> 7.99 with 13.26% -> 13.08% at 168, 3.49 -> 3.41 with 3.46% -> 3.61% at 40: the drawn
ground crawls no more under a pan than the painted one did (its texels' edges are a screen pixel
wide while magnified, as the cards' are).

**The cloud sea** (2026-11-28, §9; `r3d-perf --configs hd2d --no-reveal`, the player's own view,
1280 x 800, the same binary with 143dd541's client files (an archive of that tree, `--assets`)
against the new ones, two interleaved rounds, SwiftShader): a new game at turn 0 (`--seed 3`, most
of the screen unexplored: the worst case) and a turn-44 save. Frame (median of 3), base -> new, each
round:

| | ts 40 | ts 96 |
|---|---|---|
| turn 0: frame | 1562, 1444 -> 1280, 1218 ms | 1822, 1824 -> 1651, 1670 ms |
| turn 0: `scene` | 559, 538 -> 447, 446 ms | 833, 819 -> 712, 733 ms |
| turn 0: `water` | 426, 405 -> 255, 253 ms | 447, 436 -> 344, 341 ms |
| turn 0: `mood` | 61, 57 -> 78, 65 ms | 57, 61 -> 84, 77 ms |
| turn 44: frame | 1554, 1526 -> 1274, 1287 ms | 2388, 1796 -> 1625, 1626 ms |

The fog costs less than the parchment did: deep in the unknown the terrain and the water write the
cloud and return before the ground's painting, the light and the water's work (the parchment was
lit, shadowed and hazed like ground). The mood pass pays 10-25 ms for working the cloud's cover out
again. No new pass. (A raised cloud bank -- the unknown's floor lifted 0.1 -- was tried as the
cloud's body and dropped: its slopes drew dark bands where the bank met the low unknown beside
water, and it read as relief, not as cloud.)

**The mist over remembered sea** (2026-11-29, §9; the same measure on a turn-70 save, the client
files of 97c0d1b5 against the new ones, two runs each one after the other, SwiftShader): frame
1325, 1356 -> 1436, 1369 ms at ts 40 and 1768, 1772 -> 1778, 1892 ms at ts 96; `water` 297, 294 ->
330, 312 ms and 376, 376 -> 408, 422 ms; `mood` unchanged within the runs' scatter. About a tenth
of the water pass and 3-5% of a frame, for the cloud's five noise lookups on remembered water.

**Painted terrain, surf, fog and settlement cards** (2026-12-19, docs/HD2D.md §2).
Two runs of the same release binary and saved position, using the client from `46597eb2` and
the new client in opposite orders. The figures are median frame times in milliseconds for three
draws per zoom in Chromium with SwiftShader. `r3d-perf` used the revealed `corrupt` save,
`--x 48 --y 15 --w 640 --h 400 --configs hd2d --zooms 40,96 --runs 3`.

| Pixels per plot | Old first | New second | New first | Old second |
|---|---:|---:|---:|---:|
| 40 | 1047 | 1120 | 958 | 936 |
| 96 | 1050 | 1174 | 983 | 1238 |

At 40 px the new frame cost 2–7% more. At 96 px the difference changed sign between runs.
These CPU timings do not predict hardware frame rates. On the HD-2D lab scene at 96 px, 640 × 400,
animation off, a four-pixel pan changed the mean absolute difference from 6.25 to 6.13 and the
share of pixels differing by more than 24 from 8.81% to 9.10%. The 128 × 80 Huge reveal took
8.07 s through the first complete frame and 8.06 s with the sea layer and 203 named seas.

**First Light landscape and lighting** (2026-12-19, [HD-2D map](HD2D.md#first-light)).
The same revealed `corrupt` save at (48, 15), release binary, SwiftShader and 640 × 400 settings
as above. The earlier client is the painted map immediately before First Light. Each cell gives
the median of three frames in milliseconds. The two comparisons ran in opposite orders.

| Pixels per plot | Earlier first | First Light second | First Light first | Earlier second |
|---|---:|---:|---:|---:|
| 40 | 1103.9 | 1056.5 | 1033.5 | 1084.1 |
| 96 | 997.7 | 1080.9 | 939.5 | 968.8 |

The average of the two medians fell 4.5% at 40 px. At 96 px it rose 2.7%, within the variation
between runs. The painted banks replace duplicate models, reducing the static model count
from 4,369 to 1,949 on this save. The counter excludes the painted cards. Both builds drew
from the same 568 unit entries.

In the HD-2D lab scene at 512 × 320 and 128 px per plot with animation off, a four-pixel pan
gave a mean absolute difference of 6.71 before and 6.47 after at the best match (4 and 5 px).
The share of pixels differing by more than 24 fell from 10.70% to 9.42%. With `packScene`
forced on it fell from 10.70% to 9.41%. The first complete frame after revealing the 128 × 80
Huge map took 13.52 s on terrain and 8.86 s on the Sea layer with 203 named seas.
These timings measure the software renderer.

**Map readability** (2026-12-19, [sprites and labels](HD2D.md#5-the-sprites)).
The new client and the one from `37eb8b3c` used the same release build and a fresh
`ffh-play stage corrupt` save (seed 11, turn 200). Both drew 76 cities and 528 unit entries.
The static sprite count fell from 7,423 to 6,970. The `r3d-perf` comparison used the revealed
map at (48, 15), 640 × 400, `--configs hd2d --zooms 40,96 --runs 3` and SwiftShader.
Each entry is the median frame time in milliseconds for three draws.

| Pixels per plot | Earlier first | New second | New first | Earlier second |
|---|---:|---:|---:|---:|
| 40 | 1039.3 | 1382.8 | 1072.0 | 1047.5 |
| 96 | 1102.1 | 1097.4 | 1298.2 | 1201.5 |

Frame times varied substantially between runs. A second check kept both
clients open in one browser. After warming up each view, it drew the earlier client,
the new one twice and the earlier one again, repeating eight times per zoom. The 16-frame
medians went from 1,138 to 1,091 ms at 40 px and from 1,228 to 1,255 ms at 96 px.
The software renderer showed no consistent change in frame time.

In the HD-2D lab scene at 512 × 320 and 128 px per plot, with animation off, the
four-pixel pan matched at (4, 0) on both clients. The mean absolute difference rose from
6.66 to 6.74 and the share of pixels differing by more than 24 rose from 10.65% to 10.94%.
Forcing `packScene` gave the same results. The first complete frame after revealing the
128 × 80 map took 10.64 s on Terrain and 12.26 s on Sea with 203 named seas.

**Land formations** (2026-12-19, [squads and banners](HD2D.md#5-the-sprites)).
The gate shading and rear-rank light use the sprite pass. Changing squads only
rebuilds the city buffer when a wall changes shade. The comparison with `93bfdb7f`
reused the release binary, revealed turn-200 save, camera, dimensions and SwiftShader
settings above. Both clients drew 76 cities, 6,970 static sprites and 528 unit entries.
They made the same number of draw calls, 199 at 40 px per plot and 52 at 96 px.
The table gives the median frame time in ms from each three-frame run.

| Pixels per plot | Earlier run 1 | New run 1 | New run 2 | Earlier run 2 |
|---|---:|---:|---:|---:|
| 40 | 986.1 | 1269.5 | 1263.6 | 1195.1 |
| 96 | 1061.7 | 1186.4 | 1199.9 | 1107.3 |

Both short runs were slower with the new client. The earlier client alone varied
by 209 ms at 40 px. Alternating the warmed clients in one browser as above gave
16-frame medians of 1,088.6 and 1,075.4 ms at 40 px, and 1,184.4 and 1,212.1 ms
at 96 px. That is a 1.2% decrease in frame time at strategic zoom and a 2.3%
increase at play zoom on this software renderer.

In the `squads` scene at 512 × 320 and 120 px per plot with animation off, both
clients matched the pan at (5, 0). The mean absolute difference went from 4.27
to 4.26 and the share of pixels off by more than 24 went from 3.21% to 3.17%.
Forcing `packScene` gave the same results. The release build drew a complete frame
after revealing the 128 × 80 map in 8.06 s on Terrain and 7.61 s on Sea with
203 named seas.

GPU numbers: from the GPU bench (§10), whose runs on real cards land in its artifact's database;
`r3d-perf --gpu` measures the same on a machine with a GPU.

### 11.1 Direct3D (Chrome on Windows)

Chrome on Windows draws WebGL through ANGLE on Direct3D 11 unless told otherwise. ANGLE translates
each program to HLSL and compiles it with FXC (`d3dcompiler_47.dll`), which inlines every function
call and takes time growing about with the square of a shader's length -- and much faster than that
over a large loop body. The terrain shader had not finished compiling there after 15 minutes
(docs/HD2D.md §8). What made it slow, and what changed (the look did not: Vulkan renders of the lab
scenes before and after differ in about 0.01% of their pixels, by at most 2 of 255 bar three single
pixels, the last bits of rounding where a noise's lattice is now a select instead of a branch):

* **The grounds were painted in a loop over the four plots around the point**, which FXC unrolled,
  inlining `groundAlbedo` -- every ground's branch, some 10k instructions -- four times. A loop it
  cannot unroll is no better: FXC took 122 s over `groundAlbedo` alone inside a loop with a dynamic
  bound, against 4.6 s for it straight. Now `main` sums the weight of each kind of ground among the
  four (`kindW`) and paints each kind by its own call with a constant id (`paintGround(G_GRASS,
  ...)`, ...), with no loop round them: each call inlines only its ground's branch, so the shader
  holds every ground's painting once, and at run time only the grounds with weight are painted, as
  before. The features' floors likewise (`paintFeature`). What several grounds shared now runs once:
  the hell grounds' marks (`hellMarks`), the blank parchment (the unexplored ground and the
  frontier), the coast's painting for the shallows, the forest's floor for the young forest.
* **Every noise was two noises.** `mnoise` and the stroke noises branched on the map's wrap with a
  `pnoise` in each branch (and ANGLE turns every `?:` into an if/else too). They now pick their
  lattice first (`mlattice`; `mix` with a bool, which ANGLE keeps a select) and call `pnoise` once.
* **`pnoise` works its four corners' hashes out together**: one `vec4` mod and one fract, then the
  same dots, on the same values, as four `hash12` -- a third of the instructions. With about 150
  noise calls inlined into the terrain shader that alone took it from 30 s to 10 s; it also took the
  water from 5.3 s to 1.5 s.

Measured on the owner's laptop (RTX 4080 Laptop GPU, Chrome 156, `--use-angle=d3d11`,
`r3d-lab/compile.html`, each program alone; the machine otherwise idle; two runs):

| program | link, before | link | first draw |
|---|---|---|---|
| terrain | > 15 min | 4.7-4.8 s | 4.6-4.8 s |
| water | 5.3 s | 1.5 s | 1.5-1.6 s |
| prop | 1.1 s | 1.0 s | 1.1 s |
| every other | ≤ 0.3 s | ≤ 0.2 s | ≤ 0.07 s |

Frame cost is not worse: `r3d-perf --gpu` on the `stage corrupt` save at (46, 27), Vulkan, the same
binary with each tree's assets, alternating, three runs each: the scene pass 7.2-10.7 ms against
9.7-22.3 ms before at ts 96, 3.2-4.1 against 3.7-11.6 at ts 40 (this laptop's GPU clocks vary that
much between runs).

**Compiled once, at the first draw.** ANGLE's Direct3D backend links a pixel shader for the
program's lowest output only (`GetDefaultOutputLayoutFromShader`) and compiles it again at the
first draw into all its targets -- synchronously, on the GPU process's main thread, so the browser
draws nothing meanwhile. Each of the scene's programs was so compiled twice, and the link's compile
thrown away: the 3D map's first frame stalled the tab for the sum, 7-8 s on the RTX 4080 laptop
(terrain 4.8, water 1.5, props 1.1), after the links. No GLSL declaration avoids the second compile
(an output array is three locations too), but the first can be made empty: the scene's programs
(the terrain, props, water and the HD-2D cards) put an output no attachment takes at location 0,
written a constant (`shaders.js` `SCENE_OUT`; the scene's targets are colour attachments 1-3,
attachment 0 empty, its draw buffer NONE), so their link compiles a shader that writes a constant
(the terrain's 1.0 s on the RTX 4060 laptop below, against 13-15 s there) and each is compiled
once, at its first draw. `Map3D.ready` makes those draws itself (`Pipeline.warm`: one each into a
4 × 4 framebuffer laid out as the scene's, a fence between them), after telling the page
(`ffh:r3d-compiling`, so the "Preparing" message
shows before the browser stops drawing, not after): the stalls come one program at a time, the
page's script stays live (its longest stall 0.5 s, against 21.5), and the first frame draws at
once. On the other backends the link is the compile and the warm-up costs nothing to speak of.
Measured on an RTX 4060 laptop (Chrome 156, Direct3D 11, a fresh profile, the lab's
`scene=hd2d&renderer=hd2d` to its first frame, the two trees alternating): 40.6 and 38.1 s before,
25.0 and 25.7 s after. A reload with the shaders unchanged gains nothing: Chrome keeps what a link
compiled, never what a draw did, so it skipped the link before too, and paid the first draws' compiles,
as it does now. On Vulkan (`--use-angle=vulkan`) the programs link in about 0.2 s together and the
first frame takes 0.3 s.

**What the compile time is made of** (bisected with FXC on the HLSL ANGLE makes, see Measuring;
that laptop's times drift by 20% within minutes, and ran 2.5 times slower once it was hot, so every
comparison alternated old and new):

* FXC's time grows about with the square of a shader's instruction count, alike for the three large
  programs (terrain 7108 instructions 13.3 s, water 3458 3.3 s, props 2831 1.8 s: about
  2.6e-7 s × N²), most of it in the optimiser (4 s with it off). Several compiles at once slow each
  other: six together took three times as long each.
* The value noise is about 80% of the terrain's instructions: some 180 noises inlined, each 25
  instructions of `pnoise` and 8 of its map-wrapping lattice. Of the unoptimised shader the grounds'
  painting is half (the meadow 10%, the desert 7%, the marsh, the hell grounds and the coast 5-6%
  each), the features' floors 9%, the hell marks 5%: no single part to cut.
* No faster: a function a ground in place of `groundAlbedo(g, ...)` (FXC folds the constant ids
  before it inlines the branches), noise computed two at a time in vec4s (FXC packs it as well
  itself: 7108 instructions to 7047), the hash's dot products as vec4 products, `textureLod` for the
  samplers without mipmaps.
* Faster, not done: the map's width and wrap as compile-time constants fold each noise's lattice to
  one multiply (7108 instructions to 5907, the compile 23% faster), but the programs are built before
  the map is known and would have to be built again for each map size; fewer noises would change
  the look.
* **The value noise from a texture** (`NOISE_TEX`, `Map3D.sceneDefines`: always on in the HD-2D
  mode's terrain, water and props; the 3D renderer keeps the arithmetic noise. The `noiseTex`
  switch, which also offered an R16F texture, was removed 2026-11-10). Of `pnoise`'s ~26 instructions only ~11 are the hash: a hash
  texture read at the four corners (`texelFetch`) saves 3% of the terrain's. One hardware-bilinear
  fetch with the smoothstep on the coordinate (iq's trick) does the floor, the mod, the four hashes
  and the mixes; the map's wrap is what one fetch cannot do on its own (a lattice of P cells over the
  map's width meets column 0 at its seam, the texture's next texel is P mod 256). So the texture
  (`noise.js noiseHashTexture`, 256 x 256 x 64, R8, 4 MB) has 64 layers, in layer k the columns
  k (mod 64) a copy of column 0, and the fetch's z is (P + 0.5) / 64: the texture repeats in z, so
  the coordinate picks layer P mod 64 with no instruction, and every P is seamless. Texel c holds
  hash12 of the cell c (of c - 256 + 4096 from 192: the arithmetic lattice's negative cells), so
  inside -64..191 it is the arithmetic noise. The lattice comes from two uniforms (`uNoiseLat`, x
  wrapped by `fract`, no select); `mstroke`, whose lattice wraps in y too, keeps the arithmetic
  noise; the brush marks' cells (`dab2`, the props) read their six hashes from an RGBA32F texture
  (`dabHashTexture`, 2 MB). Instructions (glslang + spirv-opt, the HD-2D lab; FXC's estimated
  compile on the RTX 4060 laptop at 2.6e-7 s x N^2): terrain 6308 -> 4238 (10.4 -> 4.7 s), water
  3159 -> 2258 (2.6 -> 1.3 s), props 2856 -> 1957 (2.1 -> 1.0 s). On top of it the map's width as a
  constant would take the terrain to 3837 (another ~0.9 s) -- not worth building the programs after
  the map. The patterns: where the lattice's cells fall in -64..191 they are the arithmetic noise's
  (on a wrapping map, every noise under 64 cells over the map's width; on one that does not wrap,
  a noise's cells west of x = 0 -- a negative offset -- come out elsewhere); the rest moved, the
  same noise. Not measured on a GPU: the per-frame cost of ~100 3D-texture fetches against the
  arithmetic, and the 8-bit precision of the hardware's bilinear weights on the broadest noises
  (a TEXTURE_2D_ARRAY, its layer an explicit mod, is the fallback: +113 instructions).
* **Five together** (2026-10-31): the noise texture above, the HD-2D mode's
  lean terrain and smaller props and water programs (docs/HD2D.md §8), the scene packed into one
  target so its programs compile at link (`packScene`, `SCENE_PACKED`) and the start-up's CPU work
  done while they compile. The shader savings compound (the
  lean terrain's 44 noises are each cheaper from the texture; the props' one-plane brush marks read
  the dab texture), and under the texture the sea's gradient normals take pnoise's slope from it
  too (`pnoiseDT`: inside a cell the bilinear filter is linear in the smoothstepped coordinate, so a
  slope is the difference of two fetches on the cell's edges; the sea 1233 instructions, against
  1250 with the arithmetic gradient and 1317 with the finite differences of the texture noise).
  The HD-2D scene programs (glslang + spirv-opt, as above; FXC estimated at 2.6e-7 s × N²):

  | program | origin/master | five together (packed) |
  |---|---|---|
  | terrain | 6308 (10.4 s) | 2730 (1.9 s) |
  | water | 3159 (2.6 s) | sea 1287 (0.4 s) + rivers 1293 (0.4 s) |
  | props | 2856 (2.1 s) | 874 (0.2 s) |
  | cards | 136 | 191 |
  | the first draw | 15.1 s, one program after another, the browser frozen | none at the first draw: 3.0 s at link, together on ANGLE's worker threads, the page live (about the terrain's 1.9 s, more with the compiles slowing each other) |

  The HD-2D mode packs on Direct3D only (`packScene` 1 or 0 overrides): other backends compile at
  link already, and on SwiftShader the packed scene's first complete frame came at 12-13 s against
  4.3-4.9 s unpacked (lab, alternating runs), its pipelines built in the first full-size frame
  instead of the warm-up's 4 × 4 draws. With the scene packed there are no warm-up draws, so the start-up's sync overlaps the wait for
  the links (`Map3D.ready`); otherwise it overlaps the warm-up's first draw. With the five switches
  off the lab's stills matched origin/master's bit for bit then. (All but `packScene` were removed
  2026-11-10, their defaults kept: they can no longer be turned off.)
* **One noise a `mfbm`, one copy of the frontier's drifts** (2026-10-31, measured with FXC itself:
  `tools/fxc`, below). FXC unrolls a loop whose length it knows, so every `mfbm` was four noises;
  its octaves now sum in a loop whose bound it cannot know (`4 + int(min(uMapSize.x, 0.0))`, always
  4), one noise a call. The water wrote its five drifts out twice for the fog's frontier (moving and
  at rest); a loop of one or two passes now works them out by one copy each. The same image (the
  lab's stills, 3D and HD-2D, within 3 of 255 on 0.0006% of the pixels). The 3D renderer, which
  compiles at the first draw: terrain 6647 -> 5506 instructions (9.3 -> 6.8 s), water 3576 -> 2944
  (3.4 -> 3.0 s), alternating runs. The HD-2D mode gains little: its lean terrain's broad masses
  use `mfbm2`/`mfbm3` (3163 -> 3136) and `CALM_FADE` already has one copy of the drifts. Taken
  further -- every noise of a ground evaluated from a table of offsets and frequencies in one such
  loop -- 150 noises compiled in 0.23 s against 6.7 s inlined (a test shader: 1061 instructions
  against 5643); not done.

**Compiling without freezing.** Where the browser offers `KHR_parallel_shader_compile` (Chrome
does), a `Program` no longer waits for its link: the programs compile together on ANGLE's worker
threads while the page stays live, and each reads its status and uniforms when done (`finish`, or on
first use). `Map3D.ready()` (`gl.js` `whenCompiled`) polls them between frames, and the renderer
draws only once they are done; `MapView.useR3d` awaits it. A start that takes over 1.5 s shows
"Preparing the HD-2D map (compiling its shaders)…" (main.js `useHd2d`); one that takes over `COMPILE_TIMEOUT_MS` (45 s;
three times that for a packed scene, whose programs all compile inside this wait) gives up and the client falls back to the isometric map with a message (`slow-shaders`), as for a
software renderer. The renderer given up leaves its compiling programs and its context alone
(`Map3D.dispose`): ANGLE waits for a compile in progress before it deletes a program or a context,
which stalled the GPU process until the tab crashed. Its other GPU objects (targets, meshes,
textures, the programs that are done) go at once; the compiling programs, then the context, go once
they have compiled (`releaseLater`, polled; one that never ends keeps the context until the page
goes). The lab and the GPU
bench await `ready()` too, so a slow compile is their error, not a hang. Checked with the old
shaders on Direct3D 11: the page stays live (its longest stall 0.6 s, the page's load), the message
shows after 45 s and the isometric map draws. On Direct3D the links are quick now (above) and the
compiles come in the warm-up draws, which the timeout does not cover: a compile in progress cannot
be stopped.

**Two stages** (2026-10-31 to 2026-11-10, removed: the HD-2D mode with its scene packed). With
the scene packed every program compiles at link, together, and `Program.done` says without waiting
whether one has. Most of that wait is the terrain's (2742 instructions, Direct3D's compile about
1.9 s, estimated as above); the sea and the rivers take about 0.4 s each, every other program
0.2 s or less. So the map draws first with a stand-in ground, and the full terrain comes in when it
has compiled:

* **The stand-in** is the terrain shader itself (`TERRAIN_FS`) compiled with the defines of
  hd2d/config.js `TERRAIN_STANDIN`, not a second shader to keep in step: every value noise of the
  ground's painting stands at its mean (`STANDIN_FLAT`: the compiler folds the masses, the meadow's
  golden patches, the pools, the drifts, the warp of the plots' blend and the road edge's wobble
  into each ground's mean tones), no hell marks, dunes, plates or ice cracks, no relief bump from
  the materials (`STANDIN_RELIEF`), each material at one scale (`STANDIN_TAP1`). What stays: the
  pixel-art materials blended across the plots, the beaches, rock, snow, river banks, trodden
  ground, fields and roads, the light (the sun, the cast shadows, the cloud shadows, the cities'
  pools), the fog of war and the unexplored parchment -- and the same packed outputs, so every
  later pass is unchanged. **1358 instructions** (glslang + spirv-opt, as above, the lab's packed
  programs; Direct3D's compile about 0.48 s estimated), against the full terrain's 2742 (2757 with
  the dissolve below): the size of the sea's and the rivers' programs (1287 and 1293, about 0.43 s
  each), which compile beside it, so a shorter stand-in would not bring the first frame sooner.
  Nor could it be much shorter and stay the same shader: without any of the ground's painting the
  program is still 480 (the plots' lookup and blend, the light, the fog, the packing), and the
  painting's branches -- one for each ground, feature, decal and the parchment, each folded to a
  few dozen instructions -- shrink further only by painting from a table of their own tones, a
  second painting to keep in step.
* **The start** (`Map3D.ready`) waits for every program but the full terrain (the stand-in among
  them) and for the sprites the first frame asks for (`MapHd2d.modeReady`, 3 s at most); the
  full terrain goes on compiling behind the first frames. The loop polls it (a frame for it though
  nothing else moves) and, once it is in, it dissolves in over the stand-in in 0.4 s
  (`terrainDissolve`): the stand-in drawn, then the full terrain over it, the 2 x 2 pixel quads
  whose screen-space hash is past the progress discarded (shaders.js `TERRAIN_DISSOLVE`; the packed
  integer target cannot blend, a dissolve in screen space holds while the camera moves, and whole
  quads keep the derivatives defined; with no swap running it is one uniform branch). Where the
  full terrain is in before a frame has shown the stand-in -- SwiftShader, whose links finish at
  once, and a cached program -- it simply draws. One that has not compiled within the start's
  timeout (3 x `COMPILE_TIMEOUT_MS` for a packed scene) or fails is given up, logged once: the
  stand-in stays and nothing waits on it; a renderer disposed while it compiles keeps only it, and
  its context, until it has compiled (`Map3D.dispose`, above). A capture waits for it
  (`whenReady` -> `terrainReady`: the frames after draw the full terrain at once, unless
  `standinHold` films the swap). The depth prepass and the shadow maps draw the
  terrain with its vertex-only program (`shadowTerrain`), the same under both.
* **At boot** (main.js `hd2dPending`, the page's renderer the HD-2D map) MapView draws its
  backdrop -- the dark fill and the minimap -- instead of the flat map until the HD-2D map draws
  (`MapView.holdBackdrop`; the flat map after 10 s, so the player can act, the HD-2D map still
  taking over when ready), and the 3D canvas, hidden until then, shows with its first frame: the
  HD-2D map is the first map the player sees. (Not faded in: a CSS fade on the canvas waits on the
  compositor's frames, which a busy GPU process delays; on SwiftShader the 0.3 s fade took 5 s,
  the labels over black.) A switch to the HD-2D map in play keeps the isometric map drawn
  until it is ready, as before.
* **Measured** on SwiftShader, which offers no parallel compile (every program has linked by the
  first frame, so the stand-in is seen only with `standinHold`): the lab's five stills (640 x 400,
  packed, animation frozen), stand-in against the full ground: the frame's mean colour within 1.3
  of 255 in each channel; the tone (9 x 9 pixels averaged) off by more than 8 on 4.5% (the close
  view) to 28% (the showcase) of the pixels -- where the full ground has its masses, the meadow's
  golden patches, the marsh's pools and the hell grounds' cracks, which the stand-in leaves at their
  mean. A lab film of the swap (`r3d-lab.mjs --capture`, `standinHold` 4, 15 fps): over the six
  frames of the dissolve, the camera at rest, 3% of the pixels move by more than 8 from one frame to
  the next, the frame's mean value rises evenly, no flash, no black, no seam. The game's boot
  (the turn-200 save): the backdrop, then the HD-2D map; with the ground's art held back, the flat
  map 10 s after the game's map came, the HD-2D map over it once the art did. The lab's stills
  match origin/master's bit for bit, packed or not, with `standin` 1 (the default; packed, the full
  terrain is in at the first frame there) and 0, and the 3D renderer's.

Since 2026-11-03 the HD-2D map's ground *is* the stand-in (the owner's call; docs/HD2D.md §5b, "The
stand-in as the ground"): the full painting did not show in play, and the terrain compiles at the
stand-in's size. The two stages above are history: their switches (`terrainStandin`, `standin`,
`standinHold`) and code (the swap, `terrainDissolve`, `TERRAIN_DISSOLVE`) were removed 2026-11-10.

**Measuring.** `r3d-lab/compile.html` (`tools/r3d-lab.mjs --serve`, then `/lab/compile.html`) builds
the programs a configuration compiles -- the pipeline's and the HD-2D mode's (`pipelinePrograms`,
`hd2dPrograms`) with the defines and options the mode's hooks give (`Map3D.pipelineArgs`), for
`?renderer=hd2d` (the default) or `?renderer=3d` and the page's `?r3d=`, read as the renderer reads
it (over the look the lab's panel saved: same origin). It links each alone, then draws it once into
the targets the pipeline draws it into (a packed scene's RGBA32UI target, else attachments 1-3; the
unpack passes' three and two; the shadow map's depth alone; one target), a pixel read waiting for
it, and logs both times, their totals and the slowest program (`?only=terrain` for one).
`&parallel=1` creates every program at once, as a start does, waits for all the links, then draws
them in the warm-up's order (the scene's first), and logs when each linked, each first draw and the
wall time: the realistic number for a packed scene, whose programs compile at link, together. The
log opens with the WebGL renderer, the configuration (packed or not) and each program's defines, so
a pasted log says what it measured. To compare the packing on Direct3D (the other four switches
above were removed 2026-11-10), open in Chrome with `--use-angle=d3d11`

    compile.html?renderer=hd2d
    compile.html?renderer=hd2d&r3d={"packScene":0}

and each with `&parallel=1`, first in a fresh profile (`--user-data-dir` a new folder: the program cache
empty), then again after a reload in the same profile. The reload also settles whether Chrome keeps
what a draw compiled: ANGLE's `Context11::triggerDrawCallProgramRecompilation` (ANGLE main)
refreshes the program's cache entry after a draw-time compile, while the measurement above found a
reload gained nothing. Headless: `channel: "chrome"`, `--ignore-gpu-blocklist --enable-gpu
--force_high_performance_gpu`. The HLSL ANGLE makes of a shader comes from `WEBGL_debug_shaders`'
`getTranslatedShaderSource`; given its entry point and compiled with the `d3dcompiler_47.dll` Chrome
ships (`D3DCompile`, `ps_5_0`, default flags, `ANGLE_ENABLE_LOOP_FLATTEN` defined) it takes within a
few percent of the browser's time, which is how the terrain shader was bisected -- a check worth
repeating on a shader change that adds loops or many noise calls.

Without Windows: `tools/fxc/measure.sh` builds this tree's programs as `compile.html` does
(`--mode 3d|hd2d`, `--all` for every program, `--tree` another checkout's for an A/B), translates
them with glslang and SPIRV-Cross, and compiles them with the same `d3dcompiler_47.dll` (taken from
Electron's Windows build) under wine, printing FXC's time and instruction count for each. Its counts
come within about 2% of the HLSL ANGLE makes (the HD-2D terrain of 2026-10-30: 6707 against 6621;
the props 2935 against 2831), and its times grow alike; compare alternating runs on one idle
machine (single runs vary by 20% or so). FXC's own counts run higher than spirv-opt's above: the
HD-2D scene packed (2026-10-31, one 2-core machine) is terrain 3136 instructions, about 3.0 s; sea
1476, about 1.0 s; rivers 1501, about 1.3 s; props 999, 0.4 s -- the links that compile together.

## 12. Configuration

`r3d/config.js`: `PRESETS.painterly` (default) and `PRESETS.plain` (every stylisation off: an
ordinary real-time render of the same geometry, for comparison; it keeps the water's reflections,
transparency and caustics, which are ordinary rendering, not stylisation), `LIGHTING` (one `daylight` look:
always daylight by design, a warm high sun at about 48 degrees, shadows ~0.9x an object's height; a saved light that is no longer
offered -- a "dusk", "afternoon" or "day" -- falls back to it), and the switches of the panel
(`PANEL`): shadows, ssao, glow, paint (pigment variation), dabs (now only the ground's colour drift and flowers: its marks are the baked materials'; the HD-2D mode compiles them out, docs/HD2D.md §8),
brush (brush marks and gouache values on objects, §5.1), stylize (coloured
shadows), rim, clouds, reflections, refraction and caustics (the water, §5.2), haze, mist, grade,
grain, vignette, borders, grid, fogWar, particles, animate, renderScale, fxaa (anti-aliasing),
autoQuality (the measured-frame-time quality ladder: the water's reflection march off -- it keeps mirroring the sky -- then render scale 0.75, then 0.5; the frame time is the GPU's,
from one timer query a frame where the browser has them, else the loop's call-back gap, since a
frame's CPU time never sees a slow GPU; docs/HD2D.md §8, "An integrated GPU"). The paint filter
(`kuwahara`) was off in every preset since the first look-target batch (owner decision, §16), and
the ink outlines (`outline`, with `inkLost` and `inkColour`) and stepped light (`bands`) since the
second, once crowns, rocks and the ground carried their own form; all four were removed with their
code 2026-11-10. The brush marks on objects (`brush`) stay for buildings and rocks.

## 13. Removing it

The HD-2D map, the default renderer, is built on it: removing it removes that map too (docs/HD2D.md
§12 first). Then delete `assets/app/r3d/`, `crates/ffh-play/r3d-lab/`, `tools/r3d-*.mjs`, this
file; remove the r3d lines of `ASSETS` in `src/transport/http.rs`, `useR3d` and the `r3d`
delegation lines in `map.js`, `stage corrupt` in `src/stage.rs`/`src/main.rs`, and the
`await import(` line of `tests/web.rs`'s scanner.

## 14. Limitations and next steps

What is not there, or not good enough yet, as of this prototype:

* **Few GPU numbers.** This mode was developed and measured in headless Chromium with
  SwiftShader (a CPU rasteriser): frames there take seconds, and §11's absolute times say nothing
  about a real GPU. The HD-2D map built on it has been measured on the owner's laptop GPUs (an RTX
  4080 and an RTX 4060 laptop, an Intel UHD; docs/HD2D.md §8, and §11.1 here), and the GPU bench
  (§10) collects runs on real cards; the quality ladder's thresholds are still tuned mostly against
  those few machines.
* **Motion.** Units glide between plots and idle (breathing, capes, wings, tails, wind; on the HD-2D
  map each sprite's drawn idle, docs/HD2D.md §5); there are no attack, death or work animations on
  the map, where combat shows only the 2D flashes. The battle screens show the blows.
* **Always daylight, by choice.** There is one `daylight` light (a warm, high sun); no dusk,
  night or day/night cycle.
* **Faces and hands** are blank at the closest zoom; crossbowmen and slingers use the bow and
  spear poses.
* **Map edges.** The HD-2D map draws the world's end past the north and south rows (`WORLD_EDGE` in
  shaders.js: `worldEdge`, painted in the ground's pass where the sight line leaves the map,
  `pastEdge`). South: the sea falls off a cliff of rock into mist, with a red glow that follows the
  Armageddon counter (`uEdgeGlow`). North: pack ice, an ice wall, and a dark sky with an aurora. An
  edge shows only where its row is explored; elsewhere the clouds run on over it. The camera stops
  close past the edge nearest the viewer (`NEAR_EDGE_AT`, map3d.js) except on a city's screen. The other 3D look
  keeps the cloud-sea border. Turned: docs/HD2D.md, "Turning the view". East and west, on a map that does not wrap, simply end at the last plot.
* **Fog of war** follows the plot grid on purpose (it says which plots are in sight); the
  unexplored is cloud, not modelled.
* **Particles** draw after the paint passes and cannot be occluded behind tall props per pixel
  (a point sprite is depth-tested at its centre).
* **Water** mirrors only what is on screen (a screen-space march; past the frame's edge it falls back
  to the painted sky), draws a river's drops inland only as white water on its sloping ribbon (a falling sheet stands
  only at a mouth on the HD-2D map, docs/HD2D.md §5f), and lakes share the sea's surface and colours (only their floor differs). The rollers follow the
  depth's contours, gated to where the floor rises toward land; a baked distance-to-shore field would
  run them parallel to every coast by construction. Where a river crosses the beach into the sea a
  short sliver of river colour can remain (the ribbon is cut where the uncut ground is below sea
  level, not exactly at the waterline).
* **Flat-faced props** (rocks, mines, plaster walls) carry only moderate brushwork: stronger marks
  on their small facets sank shaded flanks into dark streaks, so the marks are bounded there.
* **Crown silhouettes**: broadleaf crowns (`MAT.LEAF`: dark inner masses under ~12-triangle leaf
  pads, each pad with its own normals, lit top and dark belly) have their rims cut into leaves in the
  props' depth prepass and shadow map (`PROP_DEPTH_FS`, `leafCut`, world-anchored noise); the colour
  pass then shades props with depth EQUAL, so only the depth pass discards (early-z kept) and the ink,
  the x-ray ghost and SSAO see the same holes. It works because each cluster carries its own normals;
  the mallorn and jungle plate crowns stay uncut (their soft lighting normals do not track their true
  silhouette). The cut roughly doubled the shadow pass (still ~6% of a frame, §11).

Next steps, roughly by value: profile on more real GPUs (the quality ladder -- the reflection march
off, then render scale 0.75 and 0.5 -- is in and reads the GPU's own frame time, but shadow-map size
is not yet a ladder step); spread the initial world sync over frames or a worker (about 2 s of
JavaScript on a crowded map); combat and work animations; the
sub-pixel ship geometry (rigging, floats) that FXAA cannot recover.

## 15. Provenance

Every mesh, texture and pattern is generated by code in this repository at run time; no external
art asset, model, texture, font or library was added. The ground's material textures (§4) are
painted by `materials.js` at startup from strokes, stamps and periodic noise -- still no image file.

## 16. The look target

The owner's reference image (a bright, saturated, hand-painted fantasy strategy map: a walled town
with colourful roofs on golden grass, a winding turquoise river with white flow under stone bridges,
a crossroads of dirt roads, farms with haystacks, dense shrubs, rocks and trees) is the target the
renderer's look is moved toward. The lab's `scene=reference` lays out its composition (best at
`ts=150` with `&r3d={"grid":0}`, the reference having no grid), so every change is judged against
the same frame. The first batch toward it (five areas worked in parallel -- ground and light,
vegetation and clutter, water, architecture, farms/roads/bridges -- then one review round on the
merged result) brought: the meadow ground, broad rivers with foam and rocky banks, towns that grow
with their size, dense clumped clutter and fuller trees, crop fields, crisp roads and stone bridges,
and a brighter grade (saturation 1.1, contrast 1.12, little haze or cloud shadow, a lighter ink), and
the paint filter off by default: crisper and much cheaper, and the target has no smeared paint.
Turning off the rest of the paint imitation (ink, stepped light, the brush marks and gouache steps
on objects) as well was compared and not kept yet: without them the trees read as smooth clay balls
and buildings lose their edge, because those passes stand in for detail the models and materials do
not have yet; they go once the materials carry it.

The second batch (ground materials baked at startup, leaf-cluster crowns with cut rims, clutter
massed at edges, grey formed rocks, denser towns ringed by trees; then one review round and a fix
pass measured against the target) let the paint imitation go: with the materials carrying the
detail, the ink outlines and the stepped light are off by default as well (the reference frame
holds up without them: crowns keep their leaves, rocks and conifers their form, units their hue and
value). The brush marks on objects stay until buildings and rocks carry their strokes as material.

Still short of the target (measured on the reference frame): dark foliage masses ~6-7% of the frame
against ~11.7% in the target (more and darker trees, especially round the town); the river is about
three quarters of the target's width (0.56 of a plot since 2026-12-21; a wider one would leave a plot
between two rivers no ground to stand on); green/golden in-between hues 24% of the ground against 31%; the panning
stability's mean difference is above the first batch's (crisper detail).
