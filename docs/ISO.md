# ISO.md: the isometric 2.5D map ("M7", HD pixel art)

**Status: deprecated in favor of the HD-2D map (the owner's decision, 2026-11-29); still the HD-2D
map's fallback.** A player can no longer choose it: Options offers the HD-2D map (docs/HD2D.md) and
the flat, sprite-less debug renderer, and a browser that remembers "Isometric 2.5D" from before
gets the HD-2D map. It draws in two cases only: where the HD-2D map cannot run (no WebGL2, a
software one, shaders too slow, a lost context), and on a page opened with `?renderer=iso`.

**The renderer is to be removed** (the owner's decision, 2026-11-29, asked whether its code should
stay as the fallback). The removal is built but not on master, on the branch `iso-removal`: it
deletes the map, and the flat map then draws where the HD-2D map cannot run. That choice is
Claude's default, not the owner's words. Until it lands the map is hidden from players and its
code is kept; nothing new should be built on it.

Not removed, whatever happens: the sprites (`assets/app/iso/`), the
tables that choose them (`iso.js`: `ISO_TABLES`, `unitSpriteKeys`, `civShortName`, `ownerBand`) and
the interface (`isoui.js`, `iso.css`, section 9), which the HD-2D map draws with and wears.

It draws the game as a bright, saturated "HD pixel art" diorama on a 2:1 isometric
board, close to the owner's reference screenshot (`tools/m7/ref/reference_full.png`). Units, cities,
features and terrain are sprites drawn by an image model (OpenAI `gpt-image-2.5-sunburst`) and
brought to one contract by code: the **M7 art package** in `tools/m7/`. Everything around the
sprites (placement, banners, shadows, borders, rivers, roads, plaques, paths) is drawn by
`assets/app/iso.js`. It reads the same game state as the other renderers; no rule, save or protocol
changed for it. While it draws the map, the client's interface takes the reference's look too
(section 9).

This direction replaces the earlier "Songs of Conquest" proposal for the isometric map (its
document and reference images were removed in the same change).

Contents: 1 running it · 2 the art package · 3 the contract · 4 what the game maps to which
sprite · 5 drawn by the engine · 6 adding art · 7 the sprites so far · 8 gaps and next steps ·
9 the interface.

---

## 1. Running it

```
cargo build --release
./target/release/ffh-play serve            # open http://127.0.0.1:8642/?renderer=iso
```

The plain URL shows the HD-2D map, and this one where that cannot run (no WebGL2, a software one,
shaders too slow, a lost context); `?renderer=iso` shows it for one page. It is not in **Options**
(deprecated, above): while it stands in for the HD-2D map, Options → Map says so and why.
Zoom (`+` `-`, `Q` `E`, the wheel): 48, 64, 96 (the default), 128, 192 (the art's own size, 1x) and 384 CSS px
a tile. `--assets crates/ffh-play/assets` serves the client and its sprites from disk, so a new
export (section 6) shows on reload without a rebuild.

## 2. The art package (`tools/m7/`)

`tools/m7/README.md` is the authority on how art is made: the prompts, the style anchors, the
process (three variants per call, a review sheet, pick one, revise or recut), the quality checklist
and the costs. The package is self-contained: `m7.py` (the one command), `lib/` (the API wrapper with
its spend ledger, keying, scaling, the seamless-tile maths, the reference
compositor `lib/compose.py`), `prompts/` (the style prompts and the exact prompt of every accepted
sprite), `anchors/` and `ref/` (the images every call is anchored on), `roster/` (the accepted
sprites and `manifest.json`), `spend.jsonl` (every call made, with its estimated cost; no caps: spend is
limited on the platform side). `work/` is scratch and is not committed.

Two additions for this game:

- **Overlays.** An inset tile (README "Terrain b": a farm, hills, a quarry ... pasted inside a base
  tile) also writes the object alone, clipped to the diamond, and `accept` stores it as
  `roster/terrain/ovl_<name>.png`. The game draws the overlay over whatever base tile the plot has,
  so one farm serves grassland, plains and desert alike. (The shipped farm, pasture and green hills
  were cut out of their tiles by their difference to `tile_grass`, their base.)
- **`python3 tools/m7/m7.py export`** copies the roster into the client
  (`crates/ffh-play/assets/app/iso/<key>.png`, inset tiles as their overlays only) and writes the
  index `iso/sprites.js` (each sprite's size and opaque box). `build.rs` embeds every PNG there.

## 3. The contract (tools/m7/README.md, "The asset contract")

All sizes are art pixels; at 1x a tile is 192 px wide. The renderer draws every sprite at
`ts / 192` of its size in device pixels: by nearest neighbour at whole factors; other factors are
scaled once per zoom and cached (reductions smoothed, halving first; fractional enlargements by
nearest neighbour to the next whole factor, then smoothed down, so they stay crisp). Each sprite's
edges are rounded from their exact positions and tiles keep hard diamond edges, so tiles meet
without seams or pinholes at any device-pixel ratio (a browser zoom of 110% included). On a map
that wraps east-west every copy of a plot in view is drawn.

| Kind | Key | Canvas | Anchor |
|---|---|---|---|
| tile | `tile_<terrain>`, `tile_<terrain>_b` | 192 x 128 | top-left = the tile's top-left; the diamond is rows 0-95, a 30 px earth/water skirt below |
| overlay | `ovl_<name>` | 192 x 128 | as a tile, drawn over it |
| feature | `feat_<name>` | >= 192 wide | bottom-centre on the tile's bottom vertex |
| building | `bld_<name>` | 192 wide, <= 256 tall | bottom-centre on the tile's bottom vertex |
| resource | `res_<name>` | 192 wide (a small prop centred) | bottom-centre 40 px right of and 30 px below the tile centre (its front-right quarter) |
| unit | `unit_<name>` | 96 x 120, wider for big units | bottom-centre 6 px below the tile centre |

Tiles go back to front; water tiles 8 px lower, so the land's skirts show as earth banks along the
coast and the map's edges. Then everything that stands up, sorted by its plot's depth and, on one
plot: feature, building or city, resource, unit. A unit that something in front hides by more than
a quarter is drawn again, faded, over it; clicking a figure (which rises into the plots behind it)
picks the figure's plot.

## 4. What the game maps to which sprite

The tables are at the top of `iso.js`; every lookup has fallbacks, so a missing sprite never
leaves a hole.

- **Terrain:** one tile per base terrain, its `_b` variant on about half the plots (a stable hash;
  the variants are `pair`ed with their base, so they meet without seams);
  coast and shallows use `tile_water`. **Hills** are an overlay chosen by the terrain: green
  (`ovl_hills`), dry (`ovl_hills_dry`: plains, desert, hell terrains) or snowy (`ovl_hills_snow`:
  tundra, snow). **Peaks** are `feat_mountain` (`feat_mountain_hell` on hell terrains); a volcano
  replaces the peak.
- **Features:** forests, jungle, scrub, flames and tormented souls stand on the tile; oasis, flood
  plains and ice are overlays.
- **Improvements:** flat works are overlays (farm, pasture, plantation, winery, quarry), the rest
  stand on the plot (mine, lumbermill, windmill, workshop, camp, cottage, hamlet, fort,
  watchtower, harbor, fishing and whaling boats, mana nodes); lairs, ruins, graveyards and the
  unique landmarks share a few sprites by kind (`improvementSprites`). The exact improvement shows
  on hover.
- **Resources:** a prop per family (`resourceSprite`: grain, cattle, sheep, horses, deer, fish,
  whales, iron, gold, gems, marble, mithril, wine, fruit, mana, trade goods).
- **Cities:** a one-plot settlement by size: `bld_city_village` (1-3), `bld_city_town` (4-8),
  `bld_city_castle` (9+), each its owner's civilization's own (`bld_city_khazad_town`, tier by
  tier before the shared one: `citySprites`), its saturated blue (the art's stock roofs, spires and flags) recoloured to
  the owner's colour (slate roofs stay slate), with the owner's banner at its front-left and a
  plaque over the front of its base (size, name, turns left on its build for your own; a star on a
  capital). As in the 2D renderer a garrison would hide its city, so it shows only while selected
  or sliding (at the gate, front-right); the city's banner carries its count.
- **Units:** an untrained recruit or a specialist takes its role's figure, `unit_role_*`
  (`unit_art.js` `roleSprite`; docs/PROMOTIONS.md, "Recognizing a unit"). Any other unit takes the
  first sprite that exists of: `unit_<civilization>_<type>` (e.g.
  `unit_ljosalfar_archer`, `unit_sheaim_mage`), `<civilization>_<class>`, the type
  (`unit_swordsman` for UNIT_SWORDSMAN), the type's aliases, the class (`unit_axeman` for
  UNITCLASS_AXEMAN), the class's aliases (`UNIT_ALIASES`), settler or worker by ability, then the
  combat type's and the domain's stand-ins, then the swordsman. So a new sprite named after a type,
  a class or a civilization's type is picked up with no code change.

## 5. Drawn by the engine

As the contract says, faction colour stays a runtime choice: the **banner** beside each unit (a
pole and swallow-tailed flag in the owner's colour with a gold charge, placed just left of the
figure's opaque box so a big unit does not hide it) and each city, the **contact shadow** under each
unit, and the **selection highlight** (a gold inset diamond). Also: owner **borders** along plot
edges (under what stands up, and again faintly over it, so a forest's owner still shows),
**rivers** along plot edges (a blue channel between earth banks; an edge facing unexplored land is
left out), white **surf** where land meets water, **roads** between plot centres, the stack count on
the banner, a pip on the finial for your units (green while it can move), a health bar when hurt,
the **path** preview with turn roundels (red to an attack, orange when it declares war), the
waypoints, the target and hover outlines, the combat flashes, the **Political** and **Yields**
layers, **fog** (remembered plots desaturated and darkened, keeping their hue), and **clouds** over
the unexplored plots along the edge of the known world (unexplored plots are not drawn: the world
floats in a summer sky, the reference's). Units face right and are mirrored after a move to the left
of the screen; your own moves slide as in the 2D renderer. The map's lettering (city plaques, stack
counts, yields, path roundels) is the interface's Herald (section 9), at 1 or 2 CSS px a pixel by
the zoom; a city's plaque is a navy plate in the interface's gilt frame.

## 6. Adding art

1. Make it with the package (tools/m7/README.md): `cd tools/m7`, `export OPENAI_API_KEY=...`, then
   `python3 m7.py unit|building|feature|tile ...`, look at the review sheet, `accept`. Name it by
   the keys of section 4: a unit after its type or class (`unit_hunter`), or
   `unit_<civilization>_<type>` for a civilization's own look.
2. `python3 m7.py export` (from anywhere): the client's sprites and index.
3. If it is a new kind of thing (a new improvement family, a terrain), map it in `iso.js`.
4. Look at it in the game (`--assets`, `?renderer=iso`), then build: `build.rs` embeds the PNGs.

Costs at the measured prices: one 3-variant batch is about $0.08 (`m7.py spend`).

## 7. The sprites so far

The package arrived with 20 accepted sprites; the first batch for the game added about 110 more,
made in five parallel runs of the package (one folder each, merged afterwards), for about $12.
Everything below is in `tools/m7/roster/` with its exact prompt in `tools/m7/prompts/assets/`.

- **Terrain (tiles, each with a `_b` variant except water):** grass, plains, desert, tundra, snow,
  marsh, water (coast), ocean, burning sands, broken lands, fields of perdition.
- **Overlays:** green, dry and snowy hills; farm, pasture, plantation, winery, quarry; oasis,
  flood plains, ice.
- **Features:** forest, new forest, ancient forest, burnt forest, jungle, scrub, mountain, hell
  mountain, volcano, flames, tormented souls, mana node, fishing boats, whaling boats.
- **Resources:** wheat, cow, sheep, horse, deer, fish, whale, iron, gold, gems, marble, mithril,
  wine, fruit, mana, goods. The iron-family ore sprite is bare, veined boulders without a pickaxe;
  its accepted edit prompt is `tools/m7/prompts/assets/res_iron_remove_pickaxe.txt`.
- **Settlements and buildings:** city village, town and castle (one plot each), the 2x2 city;
  cottage, hamlet, fort, watchtower, lumbermill, windmill, workshop, mine, camp, lair, ruins,
  graveyard, goblin fort, harbor; the mage guild and temple of leaves (not on the map yet).
- **Units (1,031: 489 by type and civilization, 542 by role).** The 542 role figures
  (`unit_role_*`; 2026-12-19 to 21) are 156 recruits and 386 specialists, shared across tiers.
  Before them, the first 56 (settler, worker, warrior, scout, hunter, archer, crossbowman, axeman,
  swordsman, phalanx, champion, adept, mage, archmage, disciple, priest, paladin, druid, assassin, great
  person, commander, goblin, lizardman, skeleton; horseman, knight, chariot, war elephant, catapult,
  trireme, frigate, workboat; wolf, bear, lion, giant spider, griffon, werewolf, demon, manes, the four
  elementals, golem, angel, treant, sea serpent, spectre; and the package's own lich, hyborem, hill
  giant, ogre, priest of leaves, ljosalfar archer, sheaim mage), then on 2026-10-28 a sprite for
  every unit type that drew a stand-in: all 57 heroes and world units (the four dragons one family
  in four colourings, the four Horsemen one grim set), the 27 civilization unique units, a disciple /
  priest / high priest ladder per religion (one palette per religion), and 86 more (upgrades such
  as the longbowman and marksman, the ship ladder from galley to queen of the line, animals and
  packs, angels, demons, undead, elementals, the five great people as one family). Each took one
  round (the Ogre Warchief two), about $0.10 a unit at the ledger's prices; every one faces right
  (accepted `--mirror` where the model drew it facing left), as the engine expects. The last stand-ins got
  figures of their own on 2026-11-24: the 24 equipment pickups (`unit_equipment_<x>`, objects cut
  at 52-70 px), the units that replace their class's (the Scorpion Clan's goblins, Illusionist,
  Wizard, Ogre, the golems ...: drawn before their civilization's look of the class), the spell
  effects (fireball, meteor, eye, shade, severed soul, guardian vines), the puppets, the Caravan
  (a covered wagon), the Colonist, the Sentinel, Brigit held and Rosier Oathtaker. The older left-facing sprites
  (the priest of leaves, the lich, the hill giant and others: battle_stage.js `FACES_LEFT`) were
  left as they are. Six angels made Large
  (Basium, Herald, Ophanim, Repentant Angel, Seraph, Sphener; 2026-11-27) and eleven demons (Balor,
  Chaos Marauder, Eidolon, Hellhound, Hyborem, Imp, Manes, Mardero, Pit Beast, Succubus, Tar Demon;
  2026-12-08) were drawn again, with idle strips for the HD-2D map (docs/HD2D.md §5).
- **Angels and demons (2026-12-26).** Use the [unit art guide](ART_STYLE_AUDIT.md) for
  the proportions and finish shared with the recruits. Keep the eyes in Basium’s three
  pairs of wings, the shaven head, silver breastplate, drapery and straight sword from
  `iso/leader_basium.png`. The map figure now uses a 134 × 124 canvas. Attack, cast, hit
  and dodge are separate drawings. The older segmented rig fits the previous silhouette.
  Rebuild the idle from the standing sprite at the repository root, then compare the
  first frame with the standing figure aligned by the centre of its bottom edge.

  ```sh
  python3 anim-sprint/lib/idle.py --out crates/ffh-play/assets/app/anim basium
  ```

- **Civilization looks (2026-10-28):** each civilization's own warrior, axeman, adept, worker,
  settler and horseman (`unit_<civ>_<type>`, 107 sprites): the generic unit's pose and props kept
  (its 3x upscale passed as the last image), restyled in the people's race, colours and one or two
  cultural details; plus the 18 civilization replacements of those units that drew a stand-in
  (wood and mud golems, boar rider, hornguard, centaur, centaur lancer and charger, war tortoise,
  beastman, Sons of Asena, shaman, bison rider, wolf rider, bloodpet, moroi, pyre zombie, imp,
  death knight). And a village, town and castle per civilization, barbarians included
  (`bld_city_<civ>_<tier>`, 66 sprites, cut like the shared three: `--footprint 1 --width 184
  --pixel 2 --holes 30`), the town made first and passed to the village and castle so the three
  read as one people. The owner's colour is the art's saturated mid-blue (hue 195-252, saturation
  35% and up), so each set keeps that blue to the roofs, cones and domes meant for it and none on
  water, ice or glass. Several castles (and the Grigori village) warn on base cover (0.71-0.83):
  their corner towers stand a few pixels above the row the check reads; their outlines match the
  shared castle's. Hand-fixed after the cut, so not reproducible from `work/` alone: lavender smoke
  greyed on `bld_city_luchuirp_town` and `bld_city_illians_village`, cyan-key fringe on the three
  Svartalfar settlements and blue well water on `bld_city_bannor_village` recoloured out of the
  owner band.

Notes from making them (also in the package README): one-tile buildings need the "CAMERA CHECK"
sentence (now the default) or their footprint comes out too steep; `--height` is the trimmed
height including a raised weapon, so units with tall spears or staves were cut taller (up to 112)
to keep their bodies at the swordsman's size; a magenta net or rigging traps the background key, so
ask for solid nets; the cottage is deliberately small, padded to sit in the middle of its plot.

## 8. Gaps and next steps

- **Roads, rivers and coasts** are drawn as lines and banks, not art: the README's main gap to the
  reference look (neighbour-aware river and coast overlays, roads along tile edges).
- **Units:** every unit type and equipment pickup has its own sprite, and recruits and specialists
  wear their role's and their people's figure (section 7).
- **Resources** by family; the exact resource shows on hover.
- The minimap is MapView's top-down one.

## 9. The interface

While the HD-2D or the isometric map draws, the client's chrome is this interface
(`assets/app/isoui.js`, `iso.css`, everything under `html.iso`): the map fills the page and the
interface floats over it. The screens and their contents are shared; the dress is not. **Over the
HD-2D map it wears another look and, on a desktop, another layout** (`hd2d.css`, docs/HD2D.md §9:
obsidian panels, Vollkorn lettering, the advisors' rail at the right, the minimap at the bottom
left). The layout, frames, and lettering below are the isometric map's own, after the reference
screenshot's panels.

- **Layout** (the reference's): a single top bar (the date and turn; the empire's numbers with
  their icons, "245 (+18)"; the system buttons as icon tiles: options, save, load, new game,
  keys, the raw request), wrapping onto a second row on narrow screens or when watching the AI
  (the spectator bar widens the first row; the panels below follow its height); a rail of advisor tiles at the left (research, techs, cities, civics, religion,
  diplomacy); the turn report at the top left, folded to its tabs until one is clicked; the
  selection's card at the bottom left, kept low so the map keeps the screen (at most about a
  fifth of a laptop's height; its orders' column scrolls past that): one unit selected, its
  figure on a painted meadow, its strength, movement, health and level two by two by their icons
  with its promotions' seals under them; several selected, a gallery of their portraits on the
  same meadow grouped by squad (six tiles and a squad's gap a row, scrolling by itself past the
  card's height); a click on a portrait opens that unit's card in a dialog (docs/HUMAN.md,
  "Units"); the stack buttons over its orders as icon tiles in one flow, over
  a description of the one pointed at with its key and help (a box as large as the largest of
  them, so pointing moves nothing); spells, promotions and upgrades as labelled buttons. The
  plot's units, always all of them with the selected ones lit, stand over the card as a strip of icons on the map (Civ4's
  unit buttons; `units.js` `unitChip`): each its figure with its health under it, a pip for its
  moves (green: all left, amber: some, dark red: spent) and a corner mark (a promotion waiting,
  else automated or its activity); the gallery's tiles carry the same marks. Their tooltips are
  short (name, level, moves, health when hurt, what a click does); rows grow upwards. A city panel at the right (your capital, or the city last
  opened or selected: its picture in its owner's colour, population and growth, production,
  yields, mood and health, the build queue, "Open city"); and at the bottom right End turn, the
  map layer and zoom tiles and the minimap. The card shows only with a selection or a plot.
- **Frames**: drawn by isoui.js as nine-slices on a 2 px grid (`--hu`): a gilt rule lit from the
  upper left (outline, light gold, gold, shade, outline; every edge the same way, so it reads as
  a bar), mitred corners and, at the panels' corners, the reference's gilt knot (cut from its city
  panel's corner on the grid and cleaned, mirrored at each corner, reaching into the panel);
  thinner rules for boxes, tiles and bars; the panels' deep navy (the reference's) carries a
  faint seeded grain.
- **Lettering**: Herald (`isofont.js`), a pixel serif drawn for the game after the reference's
  lettering: capitals and ascenders 7 px, x-height 5, descenders 2, 1 px strokes; its bold is the
  pixel smear, drawn by hand for the letters whose counters the smear would close (m n w v k y M
  N W); accented letters are composed. As in the reference, rows, values and buttons are in the
  regular weight and titles in the bold. The glyphs are grids in the module, made into a TrueType
  font when the page loads (`FontFace`), so every label, button and paragraph takes it through
  CSS, wraps and selects as text. It is set at 20px (2 CSS px a pixel) with 24px lines, so every
  baseline falls on a whole pixel; the tech tree's fixed boxes take it at 10px (1x). Other sizes
  blur it: iso.css overrides style.css's 11-17px sizes.
- **Icons** (`ui_<name>` for the order tiles, `ui_<name>_s` for the bar, the lists and inline text):
  minimal flat art since 2026-11-05 (the owner's pick among pixel, modern, minimal flat and gold
  glyph trials): each icon reduced to its silhouette in flat fills of at most three colours (gold,
  ivory and one muted accent), no gradients, no outline, dark subjects in mid-tones so they read on
  the navy. Drawn by `gpt-image-2.6-sunburst` at medium quality on a transparent background, no
  anchor image (`tools/m7/ui.py sheet --style minimal`, prompt `prompts/style_ui_icons_minimal.txt`),
  and cut smooth at twice the display size (`ui.py cut --smooth`: 96 and 64 px files shown at 48 and
  32 CSS px or smaller, so they stay sharp on 2x screens; `iso.css` draws `.iso-icon` smoothly, the
  map sprites stay pixelated; `citywork.js` scales the yields and citizens with smoothing). 30 sheets
  of sixteen at first, now about 800 icons:
  * the original 64 (`prompts/ui/stats|menu|orders|misc.txt`: yields, commerce, mood, health, the
    top bar's, the menu's, the orders', the layers');
  * every order and state that used to borrow another's picture (espionage, infiltrate, steal
    plans, sabotage, destroy, plunder, sea patrol, wake, gift, unload, join, construct, discover,
    hurry, trade mission, lead; anarchy, stasis, waiting for the others, research needed, AI
    thinking; the capital's crown);
  * every mana sphere (`ui_sphere_<x>`), every building (`ui_building_<type>`, the 21 palaces, the
    Dwarven Vault's fill states and the Altar of the Luonnotar's stages included; `look.js`
    `typeIcon`) and every promotion family (`ui_promo_<family>`: the type name without PROMOTION_
    and its level digit), the last drawn as a seal (`isoui.js` `isoPromotionIcon`: a gilt disc, the
    level as a Roman-numeral badge, the 2D art's afflictions with a red rim).
  * every spell and ability (`ui_spell_<type>`: the type name without SPELL_, lower case;
    `isoui.js` `spellIconName`; lists `prompts/ui/spa01`..`spa10`, `spb01`..`spb10`, drawn
    2026-11-24), on its order's button and on the world-spell buttons; a spell without one shows
    the shared `ui_spell`. Not drawn yet (the lists are written; the API's credit ran out): the 16
    of `spa10` (Peace of the Seven Pines ... Recruit Mercenary) and `spell_form_wolf_pack`.

  * every civic and the Revolution button (`ui_civic_<type>`, 2026-12-08).

  The lists of the new ones are written by `tools/m7/prompts/ui/all_icons.py` (`icons01`..`icons22`,
  `icons23` holding better descriptions of 16) plus `sample_misc`, `sample_buildings` and
  `sample_promotions`. A worker's builds show the map's own improvement sprites (a farm, a mine, a
  cottage ...), a clearing its feature with a cancel mark, an upgrade the target unit's figure.
  `ui_backdrop` (the meadow behind the portrait and the city picture) is one painting, re-gridded.
  The 2D art's icons still used in the skin are the religions and the civic categories, at 2x.
- **Leader portraits** (`portraits.js`): a half-length HD key-art painting of each leader a game can
  have, the figure in chunky pixel blocks with a thick black outline before a softer painted vista (`tools/m7/leaders.py --style hdv`; each
  of four vibes a leader was given has its own outfit, hand action, place and light; the owner
  picked one per leader, `tools/m7/prompts/leaders_hd_vibes_ship.txt`), exported as `leader_<key>`
  (384 px, 256 colours) and `leader_<key>_face` (160 px, the square around the face). They show in
  every renderer: the whole painting at 192 px at the top of the trade screen and on the new-game
  screen; the face at 80 px by each player in Diplomacy, on a deal offered to you and on the
  take-control question, at 40 px by each candidate of a vote; in this skin in the boxes' inset frame.
  The 210 preferred breakaway leaders have individual portraits in the same slots: pixel-art
  characters doing distinct tasks, different palettes and clothes, and smooth high-definition
  painterly realistic backgrounds. `tools/m7/import_minor_leaders.py` imports the approved
  [minor leader portraits](minor-leaders/README.md) into the roster and exports their full and
  face images through the existing pipeline. They do not appear in the new-game leader choices.
  When neither stock dialogue nor civilization barks supplies a line, preferred minors use
  default diplomatic responses, including conversations with their own parent civilization.
  `ffh-play stage breakaway DIR` saves an actual Sundering faction met by its human Balseraph
  parent, ready to inspect in diplomacy (`ffh-play serve --load DIR/breakaway.ffhsave`).
- **How it is wired**: the skin follows the renderer (`main.js` `syncSkin`, on every renderer
  change): it moves the advisor buttons to the rail and End turn, the layers, zoom and minimap
  to the bottom-right cluster, and puts them back when the renderer changes. look.js's helpers
  (`pix`, `iconEl`, `uiIcon`, `barEl`) answer in the skin's look while it is on (plain text, the
  M7 icons, its bars), so the screens built with them follow without changes of their own.

### The city screen

With the isometric map's interface (the HD-2D map and the isometric one) the city screen is Civ4's
city view (`city.js` `overlay`, `MapView.cityOverlay`): the map glides to the city at the largest
zoom step whose projected work area fits between the screen's panels (`CITY_FRAME`). Both renderers
draw the work area with `citywork.js` (iso.js by its diamonds, `r3d/hud.js` by each plot's outline
sampled on the ground): one citizen token on each plot a citizen works, the same token the panel
shows for each citizen, so the plots worked and the specialists add up to the city's size at a
glance. Each plot's rim says what a click does: gilt for a worked plot and the city's own, a dashed
gilt rim for one free to work, blue and dashed (with a blue token) for another city's, a veil over
plots that are not yours and over unexplored ones. Over each plot its yields as icons, one per point
(Civ4's; past five, the icon and the number), on a dark plate: full on the worked plots, faded on
the others. The plot pointed at is outlined, a free one with a ghost token, and its tooltip says what
a click does: what the plot gives and who leaves their place for it (`next_worker`: a citizen
without work, else the one the governor would free, `city_worst_citizen`). A click on a plot works
it or stops working it (`TASK_CHANGE_WORKING_PLOT`, as the grid's buttons do); other clicks on the
map do nothing meanwhile.

Over the HD-2D map the screen is pared down (2026-12-15): the world's chrome hides behind it and
the map draws the working plots only (docs/HD2D.md §9).

The rest of the screen stands in panels. At the top, under the title, the yields: the size, food
(grown less eaten, the growth bar, when the city grows), production (the build's bar and turns),
then the commerce: the city's commerce, a bar splitting it by the empire's rates, and each
commerce's total with its parts (the split's share, specialists, buildings, religions, the empire's
own, processes, the modifier; the `city` query's `commerces`). At the left the citizens (one token
each: on a plot with its yields, a specialist with what it gives, without work, angry; pointing at
one lights its plot on the map), the specialist slots by type (filled, open, free; the types no
building opens yet in one line), mood and health with the room before trouble (how many more
citizens before unrest or sickness), culture, great people, the city's numbers and its
buildings; at the right its orders and production. The rest of the interface steps
aside, and when the screen closes the camera goes back to where it was. The production popup stays
a dialog; the flat renderer keeps the grid.

### The battle screens

The battle plan, the battle and its report (`battle*.js`; docs/HUMAN.md, "The battle screens")
wear this skin whatever the renderer: an overlay of the design's 1280 x 800 frame over the map
darkened almost to black (the interface steps aside meanwhile), in this section's panels, buttons
and lettering (iso.css, "the battle screens"), or the HD-2D map's (hd2d.css). Every fighter plays
its idle strip (`app/anim/`) and holds a drawn pose (`app/pose/`) while it attacks, is hit, or
dodges (some have no dodge). Five figures (axeman, champion, phalanx, swordsman, warrior: `ANIM_SETS`) have full strike,
flinch and death strips instead. The rest of the motion is procedural.

On a screen taller than wide the frame is laid out anew (`battleLayout`): the two leaders, the
odds, the field, the reserves and the orders in one column, the controls at a scale of their own.
On a phone held sideways (`.bt-short`) the frame widens to the screen, the paintings go on beside
the canvas, and the corner panels, enlarged, stand beside the field.

The look (the aesthetic pass of 2026-11-21, and the pass of 2026-11-29, the owner's pick from a
spike with before/after clips: the side-by-side battlefield and the snap's punch pack, docs/HUMAN.md,
"The battle screens"; shots in `docs/shots/battle/`, made by
`node tools/battle-shots.mjs --bin <built>/ffh-play` over the dev fixtures; clips of the replay,
MP4 or GIF, by `node tools/battle-clip.mjs --bin <built>/ffh-play --out FILE.mp4`, the watch screen
stepped frame by frame on its manual clock (battle_watch.js `dev.manual`, `dev.advance`) and joined
by ffmpeg, for how a battle moves, which stills cannot show; its flags in its header):

* **The frame fits the screen.** Its coordinates stay 1280 x 800; `battle.js` `fit` scales it to
  the viewport (0.4 to 2.5) and supersamples the canvas a whole number of times (`Stage.setScale`:
  the scale times the device's pixel ratio, rounded up, at most 3), so the pixel art is drawn
  sharp and the browser only ever scales it down smoothly. Everything on the canvas is drawn in
  frame coordinates under `Stage.base`.
* **The lines stand side by side** (2026-11-29; `battle_stage.js` `geom`, `SIDE`): the attacker's
  on the left facing right, the defender's on the right facing left; ranks are columns (Rear,
  Middle, Front | Front, Middle, Rear), lanes are rows (lane 0 at the top, the same lane at the
  same height on both sides), a no-man's-land between the two fronts with the gold contact line
  down its middle. Each side's block is a parallelogram leaning outward toward the viewer (a lane
  lower down stands 18 px further from the centre). The fronts are 64 px apart at lane 0, the
  columns 100 px wide (72 and 112 until the 5-place squads made the lines short, 2026-12-07), the lanes 88 px apart with up to 3 lanes, 74 with 4, 58 with more
  (the plan spreads them wider: columns 112, lanes 106, 80, and 64). The
  M7 sprites face only the two lower diagonals: on the isometric diamond this replaced, the
  defender's strike frames pointed away from its target and a blow across lanes crossed the
  crowded centre.
* **The battlefield is painted** (2026-12-19; `battle_stage.js` `fieldArt`, `buildBoard`, the
  `LIGHT` table): one of five paintings by terrain (`fx/field_meadow`, `_straw`, `_frost`, `_ash`,
  and `_ruins` for a city on grass or marsh), the attacker's plot's on the left half, the
  defender's on the right, blended over a soft seam. Water and unknown terrain keep the M7 tiles on
  their isometric lattice, which was the whole battlefield before. The ground's colour is muted a
  little so the units are the most saturated thing on it, and it falls off into the dark away from
  the field; a warm pool of light lies on the field (the two blocks and the no-man's-land); the canvas masked to a wide ellipse (iso.css), so no edge of it shows on any
  screen. On a tall screen the paintings go on above and below the canvas and take the shade of a
  crit or a kill with it (`Stage.setDim`). A side's cells are told by their outline and the units' rings in its battle colour
  (battle_stage.js `sideColors`, 2026-12-08): the colour its figures wear, its civilization's dye
  (civdye.js), so an army is known by its coats; a colour too dark to read is skipped and the second
  side takes its next choice (its second dye, its player's colour) where the two would look alike.
  The same colour flies on its standard and its panel's flag and fills its strength bar. Not by a
  wash over the ground; each side's standard (the map's banner, `banner.js`) stands behind its rear
  rank, in the middle lane (the defender's in the bottom lane at a city), its flag flying away
  from the enemy. A wood's trees stand round the field on its plot's half,
  thinning out toward the seam, each darkened as the ground under it (the HD-2D map's painted
  trees), and a hill of grass or plains has four of that map's bluffs in its wing (`BLUFFS`); at a city its people's painted gate (`fx/gate_<civilization>`, 33 of them) stands behind
  the defender's rear column, at the right. A unit stands on a soft shadow in a thin ring; its HP bar
  has a dark frame (the part a blow took shows in cream for 380 ms, then shrinks away over
  240 ms), and the plan's chance to fall sits beside it on a dark pill, led by a small skull so it is not read
as health (not drawn at 0%). The
  ranks' names are written inside the bottom lane's cells, just above the grid's bottom edge, at
  15 px. A unit without a death strip leaves its remains where it fell: a dark flat silhouette on
  the ground under its dimmed ring.
* **The panels are on one grid**: four corners, each 420 px wide and 8 px from the frame's edges
  (`.bt-tl`, `.bt-tr`, `.bt-bl`, `.bt-br`), as tall as their content (the bottom ones at most 290 px,
  which the log's panel fills; while the battle is watched the log is a ticker 112 px tall, its
  last lines, until it is opened); the sides' panels on the plan and the battle lead with the
  side's flag, its leader's portrait and whether it attacks or defends (`banner.js` `sideBadge`,
  `.bt-role`), mirrored on the right; the portraits react to a heavy blow and to the verdict, smug
  or dismayed (`fx/leader_*_smug`, `_dismay`; the main leaders only);
  between the top two, the plaque during the battle ("Pass N" in a one-round battle, the round and pass in a battle of more) and the
  result's banner at its end and on the report (gold for a win, slate for a draw, blood for a loss).
* **The close-up** (2026-11-29, the owner's pick: crits and kills only): on a melee crit or kill
  the fighting pair is drawn at 2x for the held beat, the only clean enlargement of the pixel art
  (`battle_snap.js`); the field stays at 1x under its shade, the pair's HP bars stand under its
  feet at 2x, the damage number above the struck's head at its usual size.
* **The camera** (2026-12-07): the plan and the report show the whole field at 1x; the battle is
  watched closer, at 1.5x (4/3 at a city, moved toward it so the city stays in), after a 0.9 s
  move in from 1x (`battle_stage.js` `watchCam`, `battle_watch.js` `camAt`). The world (the
  field's coordinates) is drawn through `Stage.base` under the camera; the canvas is supersampled
  so an art pixel is a whole number of canvas pixels at that zoom (`superOf`: 2 at 1.5x, 3 at
  4/3), and the close-up's limits are the panels' edges taken through the camera
  (`battle_snap.js` `zoomLimits`). The canvas's mask is wider while watching.
* **Two text sizes**: 20 px for titles, names, values and buttons, 15 px for everything else. No
  text is at Herald's 10 px but the chance to fall on the canvas.

* **Speed**: every battle is watched at 1x unless a replay asks for another (2026-12-17); the
  controls offer up to 8x.

Open: the squads stand on 3 lanes (5 places), so the spacing of 4 lanes and more is only reached by
old logs; a unit with a death strip leaves a body where it fell and one without leaves remains, two
different looks for the fallen.

### Phones

On a small screen (dom.js `compactScreen`: up to 760 px wide, or up to 520 px high; iso.css's
last blocks) the interface keeps to the edges so the map has the screen. The top bar is one row:
☰, the turn, the empire's numbers (scrolling sideways). ☰ drops the menu down as a sheet of
labelled tiles, the advisors first (`isoui.js` `placeRail` puts them there instead of on the rail,
and back when the screen grows). The turn report folds to its open tab under the bar at the left;
the minimap is small at the top right (upright) or the bottom left (on its side). A bottom bar
holds the layer tiles (zoom too with a mouse: fingers pinch) and End turn. The card sits on the
bar across the width (upright, folding with ▾ to its name) or stands in a column at the right
(on its side); it drops the portrait (the name line's `details` opens the unit's card), puts the
numbers on one line by their icons, draws the gallery's portraits at the chip's size, keeps the
strip of the units not selected inside, under the gallery and labelled `Not selected`, and, on a touch
screen, lists the orders as labelled buttons two by two with no description box (`units.js`
`listedAction`: hovering is what the tiles' descriptions need). The city screen is the
whole-screen dialog with its plot grid (`city.js`), its plots' lettering at 1x so a radius-3 city
fits across a phone. The map aims at the part the bars and the card leave (`updateInsets`).

### W A S D

Held, `W` `A` `S` `D` scroll the map smoothly in every renderer (`MapView.scrollHold`: a
screen-space glide that eases in and out, at most of the view's short side a second), by the
keys' place on the keyboard. A tap scrolls as a 50 ms hold does (a key released before the frames
applied it is held until they have, so a press always moves the view), and the glide keeps its
speed in wall time down to 4 frames a second. Civ4's plain-letter orders on those keys keep their buttons (the
group cycle is `Tab` and `Enter`).
