# Procedural maps

The new-game screen's **Map type** selects **Fractal** (the default), **Erebus** or **Erebus Terra**. The session
API uses `setup.map_script: "Fractal" | "Erebus" | "ErebusTerra"`; omitted values retain Fractal, and unknown
names are errors. Human and observed games use the same selection. The selected name is recorded
in journals and the existing saved `GameSetup.map_script` field; no binary save-format change.
Loading Erebus restores its script hooks, including for subsequent regeneration.

## Erebus

`crates/ffh-core/src/mapscript/erebus.rs` adapts **Rich Marinaccio (cephalo)'s Creation/Erebus**
script from the original FFH2 map family. The reference is Creation 1.08 (1.07's geography plus
lfgr's 2019 assertion fixes), [PrivateMaps/Erebus.py](https://github.com/akachi10/FFH2-game-files/blob/master/PrivateMaps/Erebus.py),
Git blob `1b66edd67b621e3c5c7b6c5cceb5f7d1d09446b4`. Original copyright: 2007 Rich Marinaccio;
assertion fixes: lfgr. This is the original valley-based Erebus, distinct from ErebusContinent
and WorldOfErebus.

The geographical algorithm follows the reference's stages:

1. Grow separated seeds into irregular regions on the grid of river intersections. Intersections
   claim their four neighboring plots, leaving unclaimed mountain barriers.
2. Choose a central sea region and grow a connected collection of sea basins. Absorb unclaimed
   spaces adjoining water so narrow unassigned walls do not divide the sea.
3. Find river gates between regions and attach land regions downstream to water in an acyclic
   graph. Region elevation increases upstream. Within each valley, build intersection heights
   outward from its gate and route tributaries downhill.
4. Accumulate rainfall into rivers. Distance from the wettest outlet controls regional moisture;
   drainage lowers local altitude and adds moisture beside rivers.
5. Form mountain rims between valleys, with more hills/peaks at higher elevations and traversable
   river outlets. Unreachable pockets become mountains. Land at the map boundary is mountainous.
6. Assign deserts/plains/grassland by moisture, tundra/snow by altitude, then forests, jungles,
   marshes, scrub, flood plains and oases. Climate settings adjust these thresholds.

The map does not wrap in either direction. Medium-sea-level dimensions in plots are 32², 36²,
40², 52², 60² and 88² for Duel through Huge. As in the reference, sea level changes both sea-region
frequency and map dimensions, keeping more room for playable land when seas are larger.

### Native adaptations

This is a native adaptation, not a seed-identical execution of the Python script. It uses the
engine's deterministic map RNG instead of Python's separate random generator. Region growth is
bounded; drainage accumulation uses a topological pass rather than repeatedly walking complete
tributaries. Gates use intersections with an interior neighbor in both regions. River passes
remain traversable even for short, dry tributaries. Geography is generated once per new map and
held on that game's script instance for the terrain, river and feature hooks.

Resources, starting positions, watchtowers and unique improvements use the port's existing
placement systems. The Python script's civilization-specific starting-region preferences and
landmark relocation are not ported. Its additional-lake/river and climate-flattening normalization
steps remain disabled; existing food normalization is retained. No Python runtime is needed,
including in the browser's WebAssembly engine.

## Start dens

This game's (the owner's decision, 2026-11-29; not in FFH2). Every player starts with an animal
den a few plots from its starting plot, held by a small pack that stays put and worth gold to
whoever clears it: something for the starting squads to fight in the first turns.
(`Game::place_start_dens`, `crates/ffh-core/src/game/start_dens.rs`; tests in
`crates/ffh-core/tests/start_dens.rs`.)

- **When.** In `set_initial_items`, once the starting plots are final (after
  `normalize_starting_plots`, the far shores, the mana nodes, the script hook and the Barbarian
  World cities) and before the free units. None under No Barbarians or No Lairs.
- **Where.** For every alive non-barbarian player with a starting plot, in player order: the land
  plots of the start's area, flat or hills (no peak, nothing impassable), at plot distance 3 or 4
  from the start (`plot_distance`), with no improvement, resource, unit or city, at least 3 plots
  from every other player's start and no nearer to another start than to this one, and not next
  to (step distance 1) a den placed before it, and a short walk from the start: a shortest path of
  at least 3 steps (two steps is the corner of the capital's own land: a diagonal (2, 2) plot is at
  plot distance 3) and at most its plot distance + 2 steps over passable land plots of the area (8 directions; no water, peak
  or impassable plot; units, borders and improvements ignored; a breadth-first flood from the
  start out to 7 steps, once per player), so a den across a lake or a bay does not count. Ranked
  by that walk first (3 steps first), then plot distance (3 before 4), then flat without a feature, flat with one,
  hills; one draw of the game RNG ("Start den") among the equal best. With none at 3 or 4,
  distance 5 is tried; with none there, the player has no den.
- **Which.** A Bear Den on tundra or snow, else a Lion Den, set directly (the dens' terrain
  validity is for building them, not for this). The den's plot is revealed to its player's team:
  the den shows from turn 0, its pack only with vision.
- **The pack.** The den's `den_guards` (Lion Den: three Lions; Bear Den: a Bear and two Wolves),
  the first `start_den_guards` of them by the den player's handicap (Settler to Noble 2, Prince
  and above 3): barbarian units made as a lair's spawn is (an animal gets the hidden nationality
  promotion), with unit AI `UNITAI_CITY_DEFENSE`. Made one after another on one plot, they arrive
  in one loose squad (three Lions: the three front cells). In `ffh-ai` a barbarian garrison on a
  lair holds it and never leaves (docs/AI.md, "A turn"). Nothing in the rules moves them: barbarian
  animals cannot enter owned land, but borders that grow over the den do not bump units (except
  the borders of a team whose Great Wall makes its land a border obstacle to barbarians: then the
  pack is moved off and plays as any barbarian garrison), and no rule culls animals.
- **The den** is an ordinary lair besides: it spawns its animal (`UNITAI_ATTACK`, roaming) at the
  handicap's `lair_spawn_rate`, and a unit at war with the barbarians that enters it destroys it
  (`unit_set_xy`).
- **The reward.** An improvement's `clear_gold` (both dens 40) goes to the owner of the unit that
  destroys it by entering it, human or AI, with the log line `Lion Den cleared: +40 gold.` No RNG.
  The den's tooltip and help entry say it (`Clearing it: +40 ¤`, from the data:
  `view/improvement_help.rs`).
- **A pack that loses a battle** on its den without dying is pushed back with the line's
  survivors (docs/ENGAGEMENTS.md, "Squads"): a survivor off the den plays as any barbarian
  garrison and does not walk back.
- **Where they fall** (seeds 1-6, standard map, 6 civs): all 36 players got a den, every one at
  plot distance 3 and a walk of 3 steps.
- **In AI games** (6 seeds, standard map, 6 civs, Noble, 100 turns; 2026-11-29, measured before
  the walk condition, when dens could stand across water): of 36 dens, 30
  stood at turn 25, 19 at turn 50 and 15 at turn 100 (the rest cleared by their own player or a
  neighbour, 40 gold each); no capital was lost by turn 100; the packs of the dens still standing
  were all on them at turn 100.
- **Barbarian-trait leaders** are at peace with the barbarians and cannot attack their den until
  that peace ends (accepted).

Why packs of two or three (the battle lab, 400 battles each, one starting squad of five tier-1
soldiers attacking the den): a lone animal is no fight (five Warriors beat a lone Wolf every time
with no loss) and a neighbour's squad at parity is a fight the attacker loses. Two Lions fall every
time and cost the squad 0.07 to 0.24 units; three Lions fall 90-99% of the time and cost 0.17 to
0.62 units; a Bear with two Wolves 98-100% and about 0.6 units. Animals get nothing from
fortifying, forest or hills in these battles, so the den's ground hardly changes the fight.

## Checks

Erebus geometry tests cover all normal map scales and multiple seeds: repeatability, valid
outflow gates, connected seas, nonwrapping boundaries, usable land and terminating river paths.
`crates/ffh-play/tests/erebus.rs` exercises setup validation and round trips, human/observed
selection, full game creation, starting plots, rivers, sea-level sizing, cold climate and saving
and loading. Browser checks exercise the new-game selector and both native and WebAssembly hosts.


## Erebus Terra

**Erebus Terra** is a separate option; ordinary Erebus and Fractal retain their generation.
It grows two independent Erebus-style regional continents with ocean drainage roots, removes
isolated offshore rock fragments and separates them with at least twelve empty ocean columns.
This leaves deep water between their coastal waters, without early coastal stepping stones.
Their east/west orientation is seeded. There is no wrapping.

The main continent uses the selected Erebus size. The map is widened to accommodate the New
World and ocean. The smaller continent targets one-third of the main continent's **habitable
land** (flat land and hills), rather than its mountain-inclusive footprint. Bounded candidate
search adjusts its size; rare small-world draws can reclaim mountain shoulders to keep enough
settleable land. All normal civilizations, including observer-game AI players, start on the
main continent. The New World has no civilization starts; standard barbarian, lair and unique
improvement rules still apply there.

Gems, Silk, Incense and Mithril are exclusive to the New World, with at least two accessible
copies of each. Normal placement skips those types; a generation-only pass after start
normalization, the existing far-shore pass and mana typing removes any copies introduced on the
main continent and guarantees overseas deposits. It uses legal terrain/features and creates a
small suitable biome patch when a resource otherwise has nowhere to grow. Food, copper, iron,
horses and reagents use normal placement. Existing far-shore rules also add overseas mana.
These are initial map-generation rules, not restrictions on later spells or discoveries.

The selected script is saved and restored without changing the binary save format. Geometry
checks cover the two land areas, relative usable size, ocean gap and repeatability. Full game
checks cover human/observer starts, resource exclusivity after normalization, biome validity,
climate/sea levels and save/load. `tools/web-site-smoke.mjs --map ErebusTerra` exercises the
WebAssembly version through the real new-game form, turns, saving and reloading.
