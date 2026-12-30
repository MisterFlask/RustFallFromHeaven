# Art mode M7: HD pixel isometric

**Making a unit?** Start with the [canonical Witch Hunter sheet](anchors/anchor_archetype.png)
and the [unit checklist](#units). This applies to every faction, including named heroes and civilians.

M7 is a bright, saturated "HD pixel art" look, drawn first for the isometric map and used by the HD-2D map (the game's main one), the battle screens and the interface. It is close to the reference screenshot in `ref/reference_full.png`. An image model (OpenAI `gpt-image-2.5-sunburst`) draws the art. Code handles everything around it: anchors, background removal, scaling, seamless tiles, footprint geometry and placement.

This folder is self-contained. It holds the tooling, the exact prompts, the style anchors, and the accepted sprites (`roster/`: 20 at the start, over a thousand units alone now). A future session can use it to make **new** units, buildings, terrain tiles and features that match. The package was tested that way: a fresh session given only this README made a Hill Giant, a Sheaim mage, a Mage Guild, a jungle and a pasture. All five are now in the roster.

| | Measured |
|---|---|
| New unit from a text description | 1–2 min, about $0.10 (Lich 74 s, Hill Giant 119 s) |
| New building | about 2 min, $0.10–0.40 (Mage Guild 105 s, $0.13) |
| New feature or improvement tile | 1–1.5 min, $0.07–0.10 (jungle 87 s, pasture 70 s) |
| New base terrain (swatch) | 1.5–5 min, $0.10–0.25 (tundra needed a second round) |
| Variants per attempt | 3, generated in parallel; you pick one |
| Second round needed | about 25–35% of assets |

Costs are estimates from a deliberately pessimistic price table (`lib/imggen.py`); real cost is likely lower.

## Contents

```
README.md            this document
m7.py                the one command you run (unit / building / feature / tile / recut / retile / accept / roster-sheet / scene / spend)
lib/                 imggen.py (API + spend ledger), cutout.py (keying/scaling/anchoring),
                     tiles.py (seamless tiles, inset, lift+shadow), cleanup.py (magenta fringe),
                     compose.py (map compositor = the placement contract in code)
prompts/             style_unit.txt, style_building.txt, style_terrain.txt (verbatim; change only deliberately)
prompts/assets/      the full prompt that produced each accepted asset (+ any revision anchor image)
ref/                 the reference screenshot, crops of it, palette.json
anchors/             style anchor sheets fed to the model (see the sections below)
roster/              accepted sprites (units/, buildings/, terrain/) + manifest.json
layouts/             test and reference maps for `m7.py scene`
work/<name>/         scratch, created per asset: raw/, cut/, review_<round>.png, calls.jsonl, prompt_<round>.txt, job_<round>.json
```
`work/` is scratch: `accept` copies everything needed to reproduce an asset into `roster/` and `prompts/assets/`. Don't commit `work/` to the repo.

## In the ffh2-rs repository

This folder lives at `tools/m7`; the HD-2D map (`docs/HD2D.md` §5) and its isometric fallback use
its roster (`docs/ISO.md` has the renderer's side: what game object maps to which key, what the engine
draws). Changes made here since the package arrived:

- **`python3 m7.py export`** copies the roster into the client (`crates/ffh-play/assets/app/iso`)
  and writes its index `iso/sprites.js`. Run it after every `accept`, then build.
- **Overlays:** an inset tile also writes its object alone, and `accept` stores it as
  `roster/terrain/ovl_<name>.png` (192 x 128, the tile's anchor). The game draws overlays over
  any base tile, so farms, hills and quarries need no per-terrain copies; inset tiles themselves
  are not exported.
- **Resources** (`res_*`) are made on the feature path and cut at width 56-78 (made at 80-110,
  then `recut` to about 70%: at full size they were as loud as units); the game stands them on the
  plot's front-right quarter (anchor 40 px right of and 30 px below the tile centre). Keep strong
  team-like colours off them (`res_goods`' red cloth was recoloured to undyed brown).
- The 1-tile **geometry sentence** now ends with the "CAMERA CHECK" sentence (`CAMERA_CHECK` in
  `m7.py`): without it the model drew walled footprints at about 1.4:1 (base cover 0.60-0.71).
- `accept` keeps the sprite's own `size` in the manifest (the image-generation size is
  `gen_size`; it used to overwrite `size`).
- **`pair`** makes a terrain variant tile seamlessly with its base (see Terrain a); every shipped
  `_b` tile is paired.
- No spend caps (the owner's call, 2026-11-05: spend is limited on the platform side). `spend.jsonl`
  is committed and logs every call made for the game so far, with its estimated cost.
- **Interface art** (`ui.py`, docs/ISO.md section 9): icon sheets of sixteen in a 4 x 4 grid
  (`ui.py sheet --name <list>`, the list in `prompts/ui/<list>.txt`, the style in
  `prompts/style_ui_icons.txt`, anchored on `anchors/anchor_ui.png`, the reference's panels), cut
  per cell to 24 and 16 blocks of 2 px (`ui.py cut`, a review sheet per round), accepted as
  `roster/ui/ui_<key>.png` and `ui_<key>_s.png` (`ui.py accept`, `--only` / `--skip` to mix
  variants); `ui.py backdrop` re-grids the painting behind the unit portrait. The spend tag is
  `ui`. The icon sheets use `gpt-image-2.6-sunburst` (`ui.MODEL`) since the icon pass of 2026-11-05,
  and the shipped set is `--style minimal` (flat, no anchor, transparent background) cut with
  `cut --smooth` (no 2 px re-grid, files at twice the display size); `--style pixel|modern|glyph`
  are the other styles tried. The lists of every building, promotion family and mana sphere are
  written by `prompts/ui/all_icons.py`. With the pixel style's magenta key, soft glows turn pink.
- **Civic icons** (2026-12-08): `prompts/ui/civics01.txt` and `civics02.txt` list one icon per civic
  of `civics.jsonc` (`civic_<type>`, CIVIC_ dropped, lower case) and the Revolution button's
  `revolution`; `civics03.txt` holds the three card civics (Magocracy, Stoicism, Gold Standard), five
  ideas each (`_b`..`_e`), of which the shipped Magocracy is `civic_magocracy_c`, renamed on accept
  (its manifest entry keeps `source_key`). Make them like
  the shipped set: `ui.py sheet --name civics01 --style minimal`, `ui.py cut --name civics01 --smooth`,
  `ui.py accept ...`, then `m7.py export`. The client (`isoui.js` `isoCivicIcon`) draws a civic's icon
  on the civics screen's buttons and wherever a tech unlocks it, and keeps the generic `civics` icon
  for a civic without one.
- **Leader portraits** (`leaders.py`, docs/ISO.md section 9): a head-and-shoulders bust of every
  leader a game can have (each civilization's leaders, the barbarian, one hooded stranger for the
  random choices), described in `prompts/leaders/<key>.txt` (the model knows none of them) after
  `prompts/style_leader.txt`, on `anchors/anchor_ui.png` and `anchors/anchor_portrait.png` (the
  reference's worker portrait, 3x). Each description opens with a `VIBE:` line: one specific moment
  taken from the leader's lore (Civilopedia, diplomacy lines, scenario texts), and the paragraph
  under it makes the expression, gaze, hands, light, colour and background all serve it; the
  style prompt asks for exactly that. `leaders.py gen --keys a,b,c --n 4` makes 4 variants a leader
  in one call (about $0.15; the API allows about 20 images a minute, so `--jobs 3`), `cut --review` reduces each to 80
  art px in 2 px blocks (160 x 160) and writes a review sheet, `accept --key k --variant v` stores
  `roster/leaders/leader_<key>.png` and `prompts/assets/leader_<key>.txt`; `m7.py export` ships
  them with the sprites. The spend tag is `ui/leaders`. FfH's scenario-only leaders (in
  leader_heads.jsonc but in no civilization) have none.
- **HD leader portraits (shipped, 2026-11-05)** replace those busts: half-length key art, the figure in chunky pixel
  blocks with a thick black outline (the owner's pick from an outline test; `OUTLINE` in
  `leader_vibe_prompts.py`) before a softer background (`prompts/style_leader_hd.txt`, after the owner's two reference images in
  `anchors/anchor_leader_hd_*.png`, which the shipped run did not send). Each leader has four vibes in
  `prompts/leaders_hd_vibes.md` (a 1-3 word vibe true to the whole character, a specific hand action,
  its own place, light and outfit) and a likeness in `prompts/leaders_hd_likeness.json`;
  `leader_vibe_prompts.py prompts --write` builds `prompts/leaders_hd_vibes/<leader>_v1..v4.txt`
  (`leader_vibe_merge.py` folds a writer's per-leader part in). Generate with `leaders.py --style hdv
  gen --keys <leader>_v<n>,... --model gpt-image-2.6-sunburst --quality low|high --stream 2
  --no-anchors` (`--stream` keeps the connection busy: high-quality calls take about a minute and the
  proxy cuts a silent one at 30 s). `leaders.py --style hdv ship --round high_outline` takes the vibe each leader ships
  with (`prompts/leaders_hd_vibes_ship.txt`), reduces its high-quality painting to `leader_<key>.png`
  and crops the face (`prompts/leaders_hd_faces.json`) to `leader_<key>_face.png`, both quantized to
  256 colours; `m7.py export` copies palette PNGs as they are. The older material is in
  `prompts/leaders_hd/` (the first HD descriptions) and `prompts/leaders_hd_concepts/` (story-beat
  concepts, not used).

## Setup

```bash
pip install pillow numpy scipy requests
export OPENAI_API_KEY=sk-...                 # PowerShell: $env:OPENAI_API_KEY="sk-..."
export GEMINI_API_KEY=...                    # only for --model gemini-* (Nano Banana 3)
cd ffh-art-mode-m7
python m7.py unit --name unit_test --desc "a test" --dry-run   # prints prompt + image list, no API call
```

### Google Gemini: Nano Banana 3

Any `--model` starting with `gemini` or `nano-banana` goes to `lib/gemini.py` instead of OpenAI. It works
with `imggen.py`, `m7.py`, `leaders.py` and `ui.py` alike, and needs `GEMINI_API_KEY` (no OpenAI key).

```bash
python lib/imggen.py models     # image models this key can use; the default is marked
python lib/imggen.py gen --tag test/gemini --model gemini-nano-banana-3 --size 1K --aspect 16:9 \
    --prompt "..." --out work/test/a.png
python leaders.py gen --keys alexis --n 3 --model gemini-nano-banana-3
```

How it differs from the OpenAI path (checked against the live API on 9 Dec 2026):
- `--size` takes `1024x1024`-style sizes as before, or `1K`/`2K`/`4K`/`8K`; only these four take `--aspect W:H`.
- `--background transparent` gives a PNG with real alpha. The ledger row's `meta.no_alpha` is true if it
  didn't. Other images come back as JPEG; they are always saved as PNG.
- `--n N` makes N calls, one image each (the model refuses more than one candidate per call).
- `--quality`, `--mask`, `--input-fidelity` and `--stream` are ignored and listed in `dropped_params`.
- Reference images (`--image`) are sent inline ahead of the prompt; there is no separate edit endpoint.
- Measured: 1,120 image tokens per image at 1K or 1024x1024, 1,680 at 2K, 7–13 s per call (38 s for two
  edits with the unit anchor sheet). The model also thinks before drawing: 575–2,900 thought tokens per call.
- **Cost.** `GEMINI_PRICE` in `lib/gemini.py` sets image output at $30 per 1M tokens, which gives the
  expected $0.034 per 1K image and $0.050 per 2K image. The API returns no prices, so the input and
  thinking rates ($2 and $12 per 1M) are pessimistic guesses. Thinking can double a call's logged cost.
  Correct the rates from the Google billing page when it is known.

**Agents:** send every image you make this way to the owner in chat (a downscaled JPEG or PNG composite is fine,
transparent sprites on magenta), so it can be seen on a phone.

**Spend.** Every call is logged in `spend.jsonl` under a tag (`m7/units`, `ui/leaders`, ...), its cost
estimated from the API's token usage and the price table in `lib/imggen.py` (deliberately pessimistic).
Nothing is capped here; spend is limited on the platform side.
- `python m7.py spend` shows the estimated totals per root and per sub-tag.

**Platform and concurrency notes**
- On Windows, pass paths as `C:/...` or relative paths. Git Bash `/c/...` paths fail inside Python.
- Avoid very long working directories.
- Use **one package folder per concurrent session**. `spend.jsonl`, `work/` and `roster/manifest.json` are shared files. Merge rosters afterwards.

## The asset contract (what the game's art-mode loader must do)

All sizes are display pixels, with no further upscaling. The projection is 2:1 isometric, lit from the upper-left. `lib/compose.py` implements all of it and is the reference implementation.

| Asset | Key / file | Canvas | Anchor (canvas point → map point) |
|---|---|---|---|
| Terrain tile | `tile_<name>.png` | 192×128 | Canvas top-left = tile top-left. The top face is the diamond (96,0) (192,48) (96,96) (0,48). Rows below it are a 30 px skirt (an earth or water side face), visible only at map edges and banks. |
| Feature | `feat_<name>.png` | ≥192 wide, any height | Canvas bottom-centre → the tile's bottom vertex (tile_x+96, tile_y+96). Mountains are 228 wide so neighbours merge into a range. |
| Building, 1 tile | `bld_<name>.png` | 192 wide, ≤256 tall | Canvas bottom-centre → the tile's bottom vertex. |
| Building, 2×2 | `bld_<name>.png` | 384 wide, ≤320 tall | Canvas bottom-centre → the bottom vertex of the **front-most** footprint tile (r+1, c+1). |
| Unit | `unit_<name>.png` | 96×120; grows for big units (Hill Giant 107×134) | Canvas bottom-centre → the tile centre (tile_x+96, tile_y+48+6). Feet sit 2 px above the canvas bottom. |

**Map placement**
- Tile (r, c) goes at screen `x = X0 + (c − r)·96`, `y = Y0 + (c + r)·48`.
- Draw tiles back to front by (r + c, r).
- Draw water tiles 8 px lower. The land tiles' earth skirts then show as brown banks.
- Then draw features, buildings and units, sorted by the depth (r + c) of their front-most tile. On the same tile, the order is feature, building, unit.

**Drawn by the engine, not baked into sprites:**
- the faction banner beside each unit (`draw_banner`);
- the unit's soft contact shadow (`draw_shadow`);
- the tile selection highlight (`draw_highlight`).

Faction colour therefore stays a runtime choice. Place the banner just left of the sprite's **opaque bounding box**, not at a fixed offset, so big units don't hide it. compose.py does this: `x = anchor_x + min(−34, bbox_left − w/2 − 10)`.

Buildings carry their own flags. Features carry their own lift and drop shadow.

**`roster/manifest.json`** has one entry per asset. Each records:
- kind, file, size and anchor rule;
- the processing settings: height, width, footprint, mode, k, p, skirt and so on;
- the ordered anchor images and the prompt file.

An art-mode loader can read sizes and anchors from it instead of hard-coding them.

## How every asset is made

1. **Describe it visually.**
   - The model doesn't know what "Hyborem" or "Priest of Leaves" looks like. Give the Fall from Heaven name and faction first, then say what to draw: body, colours, props, silhouette.
   - Templates are below. Write long descriptions to a file and pass `--desc-file`.
2. **Generate.**
   - `python m7.py <kind> --name <key> --desc "..."` fires 3 concurrent edit calls at medium quality, 1024×1024 (1536×1024 for 2×2 buildings and inset objects). About 20 s per batch.
   - Each call gets the fixed style prompt for its kind plus your description, the anchor images in order, and a request for a flat #FF00FF magenta background.
3. **Code normalises every variant.**
   - Key out the background. Enclosed pockets of background (inside a bow, between legs) are cleared too, but only when they really are near-flat key colour; magenta-ish *art* survives.
   - Despill the edges, drop specks, trim, and scale with premultiplied LANCZOS (units to a figure height, everything else to a width).
   - Optionally re-grid to 2 px blocks (buildings and terrain).
   - Place on the spec canvas with the spec anchor.
   - Remove leftover magenta fringe with edge-only rules.
   - Tiles also go through the seamless-tile maths.
   - Each variant prints its stats: pockets cleared or kept, fringe pixels removed, and the geometry checks for buildings.
4. **Look at `work/<name>/review_<round>.png`.**
   - The top row shows enlarged variants beside the Witch Hunter for units, grass and farm for tiles, or forest for features.
   - Bottom row: each variant on a small test map beside accepted assets.
   - Pick by holistic look at 1×. Then prefer dark **coloured** outlines over black, a clear silhouette, the strongest faction cues, and effects that stay readable at 1×.
5. **Revise only if no variant is good enough.**
   - `--round r2 --revise r1:<k>` appends that raw output as the **last** image, at full size.
   - Description: "<Name>, redrawn as a cleaner, more readable version of the <thing> in the last image" plus concrete fixes.
   - Revisions are good for colour, outline, contrast and simplification, and bad for structural or footprint changes; start a fresh round for those.
   - A revision may **mirror or re-pose** the figure, so check facing again.
   - Free re-processing, no API cost: `recut` (`--height`, `--width`, `--pixel`, `--lift`, `--shadow`, `--holes`) and `retile` (`--k`, `--p`, `--seed`, `--cx`, `--cy`, `--skirt`, `--obj-width`, `--bottom`). Both overwrite that round's cuts and review sheet.
6. **Accept.** `python m7.py accept --name <key> --variant <k> [--round r2] [--mirror] [--as other_key]`. This:
   - copies the sprite into `roster/`;
   - saves the exact prompt (and any revision anchor image) to `prompts/assets/`;
   - writes a manifest entry with all settings.
7. **Keep the roster anchor current (units).** After accepting units for a faction, rebuild that faction's roster sheet (see Units).

Every call is logged with its full prompt and ordered images, in `work/<name>/calls.jsonl` and `spend.jsonl`.

## Previewing in a scene

```bash
cp layouts/layout_ref.json work/my_map.json      # edit it, then:
python m7.py scene --layout work/my_map.json --out work/my_map.png
```

**Layout format**
- `terrain`: rows of tile codes. Defaults: `G` grass, `F` farm, `W` water, `H` hills.
- `features`: rows of feature codes. Defaults: `f` forest, `m` mountain, `.` none.
- `buildings`: `{"rc": [r, c], "type": "<key without bld_>", "footprint": 1|2}`.
- `units`: `{"rc": [r, c], "type": "<key without unit_>", "banner": "blue|red|green|purple|black|white|yellow|orange", "highlight": true}`.

**New assets** are mapped with `"terrain_codes": {"T": "tile_tundra"}` and `"feature_codes": {"j": "feat_jungle"}`. Any extra water-like tiles that should drop 8 px go in `"water_keys": ["tile_water", "tile_ocean"]`.

A key that isn't in `roster/` is drawn as a placeholder, and `scene` prints a warning naming it. Tall features hide the tiles behind them; that's expected.

## Units

**The canonical unit art reference is [`anchors/anchor_archetype.png`](anchors/anchor_archetype.png).**
This is the silver-haired Witch Hunter with a blue scarf, a lantern and a sword.
Use this exact sheet for both standing figures and combat poses. The standalone
`unit_witch_hunter.png`, recruit and specialist drawings are game assets. Where
they differ, follow the sheet.

<img src="anchors/anchor_archetype.png" width="392" alt="Witch Hunter, standing and attacking above, recoiling and dodging below">

Read the sheet left to right, top to bottom. Compare at normal game size and 2×.

- **Silhouette.** Use the top-left pose for scale. Align the boots and compare
  the chin, shoulders, belt and knees. Judge the head without the hat, plume,
  horns or hair. A typical adult's head takes roughly a quarter of the figure.
  Keep the same head size when the body crouches, lunges or recoils.
- **Detail.** Match three sizes of shape in the Witch Hunter. The hat, coat and
  boots give the silhouette. The hat band, cuffs, belt and split coat tails
  show how the clothes fit together. A few small clusters pick out the
  buckles, sword guard and lantern panes. Give the new unit an equivalent
  amount of structure using its own equipment. Keep the dark plum outline,
  simple face, short eye strokes and round hands.
- **Identity.** Keep one or two distinctive cues such as a long gun and crossbelts.
  Check the weapon against hair, wings and cloth. Let creatures, mounts and
  machines keep their own anatomy. Use the same balance of shapes in a
  creature's joints, a saddle strap or a wheel hub.
  Judge a rider separately from the mount. Leave saturated blue for dyed cloth.
- **Review.** Put the candidate next to the sheet's standing figure. At 1×,
  check whether you can see where the sleeve ends, the coat opens and the
  weapon is held. If the figure reads as a few solid patches, restore a
  missing overlap, shadow or fitting. If the figure looks busy, combine
  scattered highlights and remove fine texture. At 2×, compare those same
  features across poses. Inspect the actual map, battle and report chip.
  See the [combat art guide](../../anim-sprint/ANIMATING_UNITS.md) for frame
  sizes, foot placement and metal tinting.

```bash
python m7.py unit --name unit_hill_giant --height 132 --desc-file work/hill_giant.txt
python test_unit_style.py   # offline check of the reference and generation defaults
```

**Anchors for single units, in order.** Prompts can refer to "the second image", "the last image", and so on.
1. The Witch Hunter sheet is the first and only default image.
2. An optional `--roster anchors/anchor_roster_<faction>.png` supplies colours and equipment.
3. Optionally, one reference crop with `--ref` for a close archetype:
   - `ref/crop_archer.png` for bow units
   - `ref/crop_horseman.png` for mounted units
   - `ref/crop_worker.png` for civilians
   - `ref/crop_swordsman.png` for melee

   A crop also imposes its facing.

`--extra` appends directions. `--no-roster` omits the optional faction sheet.
`--no-anchor` omits the Witch Hunter for experiments. The review still shows the reference.

**Description template** (it follows `prompts/style_unit.txt`):
```
a <UNIT NAME IN CAPS> from Fall from Heaven (<civ / faction / race>): <body type and build>, <skin / hair / face cues>,
<clothing and armour with 2-3 named colours>, <primary weapon or prop and how it is held>, <secondary prop>.
<FX sentence written as SOLID opaque pixels only, e.g. "drawn as a few SOLID opaque pixel highlights only (...),
not translucent haze or smoke"  -  or "No glow, no magic effects." for mundane units>.
<size relative to the standing Witch Hunter, e.g. "Slightly taller and thinner" or "A bulky giant with massive shoulders">.
Compact, chunky, readable silhouette.
```
Put the one or two identity features that must survive in CAPS (TUSKS, WHITE fletching, RED war paint).

**Heights** (`--height`, the figure in px after trimming):
- 82–86 for ordinary humans (worker 82, swordsman 86).
- 88–90 for slim or tall figures and tall staves (elf archer 88, robed casters 90).
- About 108 for monsters (ogre, Hyborem). The judges felt 108 is only "slightly bigger".
- 125–135 for **towering** units. Tested: the Hill Giant at 132 reads as towering and still fits the tile; its canvas grows automatically.

**Current figures.** See the
[art guide](../../docs/ART_STYLE_AUDIT.md) for examples, matching poses and export
checks. The accepted PNGs in `roster/units/` are the source for those entries marked
`Unit art revision` in `roster/manifest.json`.

**Earlier examples.** The prompts in `prompts/assets/` describe the original drawings.
Some figures have since been replaced. Useful examples of the older process include
- `unit_lich.txt`: a caster, accepted first time in 74 s.
- `unit_hill_giant.txt`: a giant at height 132.
- `unit_hyborem.txt`: a revision round.

**Faction roster sheets.** For a full game, keep one sheet of 4–6 accepted units per civilization so colours stay on-faction. Include one human-scale unit, plus a big unit when you're about to make a big one:
```bash
python m7.py roster-sheet --out anchors/anchor_roster_dark.png roster/units/unit_swordsman.png roster/units/unit_hyborem.png roster/units/unit_lich.png roster/units/unit_sheaim_mage.png
```

**Magenta, pink or purple effects (Sheaim, infernals, fey).** The background key is magenta, so these effects need care.
- The keyer only clears enclosed pockets that are near-flat key colour, so painted magenta orbs and portals survive. Check the stat `pocket_px_kept_as_art`.
- Prompt for effects as **filled** discs or swirls of deep violet plus hot rose-pink with pale cores, outlined, and add: "Do NOT use pure bright magenta (#FF00FF) anywhere on the figure; that colour is reserved for the background."
- If the design really needs pure magenta, generate on another key with `--key '#00ffff'`. The prompt and cutout switch to cyan automatically. Don't use a cyan key for water or ice art.

**Other unit pitfalls**
- **Effects turn to noise at 1×.** Describe them as a few SOLID opaque pixels, and prefer one bold flame element over flames on every edge. Hyborem's first round failed this way.
- **Black outlines.** The model sometimes draws near-black outlines instead of dark brown or navy. Handle it by picking variants.
- **Facing isn't controlled.** Fix it with `accept --mirror`.
- **Tiny detached sparks.** Bits under about 40 raw px (roughly 7×7 of 1024) are dropped as specks. Ask for bigger sparks, or keep them touching the body.
- **Don't re-grid units** (`--pixel 2/3`). It breaks faces. Units stay soft-edged on purpose.
- **Mounted, multi-figure and naval units** are in the roster now (the horsemen, the packs, the ship ladder): start from their prompts. Use `ref/crop_horseman.png` for riders, and check the canvas width.

## Buildings

```bash
python m7.py building --name bld_mage_guild --footprint 1 --ref ref/crop_city.png --ref anchors/buildings/crop_keep.png --desc-file work/mage_guild.txt
python m7.py building --name bld_elven_city --footprint 2 --ref ref/crop_forest.png --ref anchors/buildings/crop_houses.png --desc "..."
```

**Anchors: always three images.**
1. The closest reference crop by subject:
   - `ref/crop_city.png` for fortified or urban buildings
   - `ref/crop_forest.png` for nature or elven ones
   - `anchors/buildings/crop_houses.png` for small civic or rural ones
   - `ref/crop_mountains.png` for dwarven or mountain ones
   - `ref/crop_river_bridge.png` for stonework
2. A second crop for materials or detail (`crop_houses` or `crop_keep`).
3. `anchors/buildings/house_style_city_raw.png`, the accepted city. Added automatically; it keeps outline weight, saturation and stone colour consistent.

Pass `--ref` twice for images 1 and 2. If no crop fits, cut a new one from `ref/reference_full.png` (1448×1086) with `PIL.Image.crop((x0,y0,x1,y1))`, keeping the UI out. Upscale crops under about 120 px by 2× NEAREST.

**Description template** (it follows `prompts/style_building.txt`; aim for about 80–130 words):
```
the <NAME>, a <role> for a fantasy strategy game, on a single isometric diamond footprint tile:
<concrete materials and colours>, <one strong focal element>, an entrance/door facing the viewer (lower-left),
<2-3 supporting details>. <mood>, same chunky pixel style, outlines and lighting as the attached sprites.
```
A **geometry sentence** is appended automatically (turn it off with `--no-geometry`). It pins the base diamond's corners to the image edges, and that carries the scale, because the sprite is scaled by its **widest** element.
- The city covered 91% of its footprint and the Mage Guild 88%.
- The Temple of Leaves, made before this sentence existed, has a canopy wider than its base, so its base covers only about 70%.

**Checks** (each warns when it fails):
- the bottom corner is within 3 px of the anchor;
- the sprite doesn't float above the anchor;
- the base spans at least 85% of the footprint width at the left/right vertex row;
- height is at most 256 for 1 tile, or 320 for 2×2.

**Revisions** (`--round r2 --revise r1:<k> --quality high`) work for colour, outline and contrast fixes. For example: "a refined version of the last attached image (my draft of X): keep its exact composition and footprint (...), but make the stone cool light GREY (not cream), bolder dark outlines, more contrast between sunlit left faces and shaded right faces". They fail at structural fixes: "fill the footprint with a platform" turned the temple into a busy slab. Re-prompt from scratch instead.

**Worked examples:**
- `prompts/assets/bld_city.txt`: 2×2, high-quality refine round.
- `bld_temple_leaves.txt`: 1 tile.
- `bld_mage_guild.txt`: 1 tile, first round, made from this README.

**Pitfalls**
- **Large raws as anchors.** The automatic house-style anchor and any `--revise` raw are sent full-size, about 1000+ input tokens each. That is affordable, but it is why revision calls cost about 30% more.
- **Untested:** footprints of 3×3 or more.

## Terrain

There are three paths. Pick by what the asset is.

### a) Base terrain that covers the whole tile: the swatch path
Use this for grassland, plains, desert, tundra, snow, marsh, ocean, lava or hell ground.
```bash
python m7.py tile --name tile_desert --mode swatch --skirt 214,176,108 \
  --ref ref/crop_coast_boat.png --ref ref/crop_mountains.png --ref anchors/terrain/anchor_mapmid.png \
  --desc "Paint ONE NEW image: a seamless, full-frame, edge-to-edge ground texture of open DESERT in exactly this art style, seen from the same high isometric camera. Only warm golden sand: pale and mid ochre tones with gentle variation, many small wind ripples and darker sand tufts lit from the top-left, a few tiny pebbles scattered sparsely. Chunky pixel-art elements about as big as the grass tufts in the attached images. Even density everywhere, no large features, no strong gradients. No dunes, no plants, no rocks, no buildings, no units, no tile grid lines, no border, no text. The sand fills the entire canvas uniformly."
```
**How it becomes seamless.** The model is never trusted to tile. `lib/tiles.py` resamples a window of the swatch in **lattice coordinates**: a runs along (96, −48) and b along (96, 48), exactly the screen offsets between neighbouring iso tiles. Any texture periodic in (a, b) therefore tiles with itself in every direction. Near the seams, a dithered cross-fade picks per art-pixel block whether to sample at a or at a+1, so nothing ghosts.

**Parameters**
- `--k`: source px per output px. Match the size of features to the **grass tile's tufts** (view the review at 2×).
  - Shipped values are 1.6–1.8 (grass, water). The tundra needed 3.0 because its revised swatch was drawn with bigger elements. The valid range is about 1.2–4.2.
  - If the swatch is drawn with very fine detail, it looks mushy at any k. Re-prompt for bigger, chunkier elements rather than lowering k.
- `--p`: pixel block size. Use 3 for grass, and 2 when there are small bright glints (water). It must divide 48.
- `--skirt`: the side face. `earth` has a **green grass lip** on top, which is wrong under non-grass terrain, so use an `r,g,b` body colour there: tundra 140,112,84; desert 214,176,108; snow 200,210,225; dark rock 96,92,104. The other options are `water` and `none`.
- Re-run free: `python m7.py retile --name tile_desert --k 2.2 --p 2`.

**Repetition.** A single swatch repeats visibly over a large block of tiles; the tundra showed this most. Make 2–3 variants per terrain and let the engine pick one per tile by hash. Cut extra variants from the same raw at no cost:
```bash
python m7.py retile --name tile_desert --seed 2 --cx 0.4 --cy 0.6
python m7.py accept --name tile_desert --variant 1 --as tile_desert_b
```
Alternatively, accept another generated variant `--as tile_desert_c`.

Variants cut from other windows tile with themselves but **not with each other**: a seam shows
wherever an A tile meets a B (worst on snow). After accepting a variant, run
`python m7.py pair --name tile_desert` (or `--variant tile_desert_c`): the variant keeps its own
texture inside and takes the base tile's pixels near the edges, so A and B mix without seams.

### b) Tile = base terrain + an object: the inset path
Use this for farms, hills, pasture, quarry, oasis, cottage plots, flood plains and other improvements.
```bash
python m7.py tile --name tile_pasture --mode inset --base roster/terrain/tile_grass.png --obj-width 164 --bottom 94 \
  --ref ref/crop_farm_fields.png --ref ref/crop_sheep.png --ref anchors/terrain/anchor_mapmid.png \
  --desc "Paint ONE NEW sprite in exactly this art style: an isometric PASTURE seen from the same high isometric camera - a flat diamond-shaped (2:1, twice as wide as tall) fenced meadow with three white fluffy sheep and a small wooden trough, enclosed by a low brown wooden post-and-rail fence. Centered, filling most of the width. No grass around it, no trees, no buildings, no people, no cliff/side faces."
```
The object is cut out and pasted inside the finished base tile's diamond, then re-masked and re-skirted. The tile edges stay pure base-tile pixels, so it joins its neighbours without seams. Inset mode defaults to `--p 2`, matching the shipped farm and hills.
- **`--obj-width`:** use 160–170. Fenced or tall objects come out about 96 px tall at 168 and get their top cropped, so use 160–164 for them. Anything over about 170 is clipped at the side vertices.
- **`--bottom`:** use 92–94; the diamond's bottom vertex is at y = 96.
- **`"top_cropped": true`** in the output means the object's top was cut off. Lower the width, or raise `--bottom`, with a free `retile`.
- **Base:** any finished tile, e.g. `--base roster/terrain/tile_desert.png` for an oasis.

Rejected in the sprint: asking the model to repaint a magenta diamond template. The geometry held, but at 192 px the content came out too small and faint.

### c) A feature standing on a tile: the feature path
Use this for forests, jungles, mountains, volcanoes, ruins, crystal spires, mana nodes and resources.
```bash
python m7.py feature --name feat_jungle --width 186 \
  --desc "Paint ONE NEW sprite in exactly this art style: a JUNGLE map feature - a dense clump of 7 to 9 broad-leafed tropical trees and palms of varied heights with hanging vines, deep emerald and lime greens, dark outlines, lighter highlights on the top-left and deep shadow on the lower-right. The clump's footprint is a wide flat 2:1 isometric diamond (twice as wide as tall): trees at the back are higher on screen, trees at the front lower. Centered with margin. No ground plate, no grass base, no shadow on the ground, no other objects, no text."
```
**Pipeline.** Cut out, scale to `--width`, and re-grid to 2 px blocks. Then lift the sprite 6 px above the anchor (`--lift`) with a dark silhouette drop shadow (`--shadow`), and finish with an edge-only fringe recolour (`--edge-colour`: dark green by default; pick one that suits the asset).

**Width**
- 186 fills the footprint.
- About 228 makes neighbours merge (mountain ranges, dense jungle).
- 150–170 suits sparse resources and single ruins.
- 60–120 suits small props.

**Default anchors:** crop_forest, crop_mountains and anchor_mapmid. For rock, snow or volcanoes, use `ref/crop_mountains.png` and `anchors/terrain/anchor_mountains.png`.

**Terrain style prompt.** `prompts/style_terrain.txt` describes the map's palette: yellow-green grass, dark conical pines, royal-blue water, wheat-gold fields. For other biomes, name the new palette explicitly in the description ("Only warm golden sand: ..."), or the model drifts toward grass.

**Worked examples** (settings are in `roster/manifest.json`):
- swatch: `prompts/assets/tile_grass.txt`, `tile_water.txt`
- inset: `tile_farm.txt`, `tile_hills.txt`, `tile_pasture.txt`
- feature: `feat_forest.txt`, `feat_mountain.txt`, `feat_jungle.txt`

## Covering the rest of Fall from Heaven

| You need | Path | Notes |
|---|---|---|
| A civ's units (warriors, archers, adepts, priests, heroes) | unit | Build that civ's roster sheet after the first 2–3 units. Heroes get a bigger `--height`. |
| Demons, undead, animals, giants | unit | Height 108–135. Effects as solid pixels. Hyborem's prompt shows the revision pattern; the Hill Giant shows towering size. |
| Sheaim, infernal and fey magic | unit | See "Magenta, pink or purple effects". |
| Mounted units, ships, siege | unit | `--ref ref/crop_horseman.png` for riders, `ref/crop_coast_boat.png` for ships. The accepted ones' prompts are the better start. |
| Cities by culture (elven, dwarven, infernal) | building, `--footprint 1` | Made, a village, town and castle per civilization (`docs/ISO.md` §7). The HD-2D map uses paintings of its own instead (`docs/HD2D.md` §5c). |
| Buildings and wonders | building, `--footprint 1` (or 2) | Three anchors. Check that base coverage is at least 85%. The Mage Guild is the model example. |
| Base terrains (desert, tundra, snow, marsh, hell, ocean) | tile swatch | `r,g,b` skirt, 2–3 variants each, palette named in the description. |
| Improvements (mine, quarry, pasture, cottage, farm) | tile inset | Inset on the right base tile. |
| Forests, jungles, mountains, volcanoes, ruins, mana nodes, resources | feature | Width 60–228 by density. |
| Roads, rivers between tiles, coasts, props | not built | The isometric map draws them in code, and nothing new is made for it (`docs/ISO.md`); the HD-2D map has its own. River and coast transitions need neighbour-aware overlays; roads run along tile edges. |

## Quality checklist before `accept`

- At 1× on the test map, does it look good and read instantly as the named FfH thing?
- Do its outline colour, pixel size and saturation match the roster references in the review?
- **Holes:** does background show through *inside* the figure (orbs, portals, windows)? Compare with the raw in `work/<name>/raw/`. `pocket_px_cleared` that is large on an asset with enclosed art is suspicious.
- Is there any pink or magenta fringe? Check at 2×.
- Do effects stay readable at 1×?
- **Units** should match the Witch Hunter's level of detail. Check the proportions of humanoids and confirm the intended facing.
- **Buildings:** are there no geometry warnings?
- **Tiles:** any seams on the test map? Any `top_cropped`?

## Troubleshooting

- **Holes in magenta or purple art:**
  - The pocket keyer clears only near-flat key-coloured pockets, and `lib/cleanup.py` touches only semi-transparent pixels, near-pure #FF00FF, and opaque magenta-ish pixels within 3 px of the edge.
  - If art still gets damaged, the art itself is near-#FF00FF. Re-prompt with violet and rose-pink, or use `--key '#00ffff'`.
- **Sprite floats above its anchor:** `m7.py` re-trims and re-places after clean-up; the geometry check reports `bottom_row`.
- **Fake checkerboard background:** M7 never uses `--background transparent`. Always flat magenta (or `--key`).
- **A model call fails:** `lib/imggen.py` (and `lib/gemini.py`) retries on 429 and 5xx errors and drops unsupported parameters on a 400. Check `work/<name>/calls.jsonl` and `spend.jsonl`.

## Provenance

M7 won a timed bake-off on 19 Oct 2026 against eight other methods, scored by three judges with holistic look weighted 50%.
- It placed #2 overall, a near-tie behind text-only prompting.
- It was **#1 for closeness to the reference style, for the city and for units**.
- In the round-2 speed test it was the fastest method on unseen units (47–74 s each).

Full report: https://claude.ai/artifact/W4HyFKYa8sXtTssRksW4yb

This package follows the sprint's M7 run in model, prompts, anchors, sizes, cutout parameters and seamless-tile maths. Re-processing the sprint's raw outputs through `m7.py` reproduces the shipped city, temple, forest and grass tile pixel-for-pixel; the Lich and the farm differ by 3 and 12 visible pixels (the stricter pocket keyer).

Improvements since the sprint (most found by the replication test):
- prompts, image order and processing settings are logged and saved on accept;
- the pocket keyer no longer eats magenta art, and the fringe clean-up is edge-only everywhere;
- buildings re-fit to the anchor after clean-up and warn when off-centre;
- the round-2 roster sheet is the default unit anchor, and the building geometry sentence is appended by default;
- inset tiles default to 2 px blocks;
- terrain variants can be cut with `--seed/--cx/--cy` and accepted `--as` another key;
- banners avoid big units;
- `--key` allows another background colour.
