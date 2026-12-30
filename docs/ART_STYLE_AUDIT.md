# Unit and improvement art

## The unit reference

**30 December 2026.** The owner selected **A**, the original
[four-pose Witch Hunter sheet](../tools/m7/anchors/anchor_archetype.png).
It sets the detail level for every unit and the proportions for adult humanoids.
The blue scarf, lantern and silver hair identify the sheet. They belong to this
character. Keep each new unit's own costume, weapon and palette.

| A · Canonical sheet | B · Human melee specialist | C · Standalone sprite | D · Recon recruit |
| :---: | :---: | :---: | :---: |
| <img src="../tools/m7/anchors/anchor_archetype.png" width="236" alt="The four approved Witch Hunter poses"> | ![Melee](../crates/ffh-play/assets/app/iso/unit_role_human_melee_witch_hunter.png) | ![Standalone](../crates/ffh-play/assets/app/iso/unit_witch_hunter.png) | ![Recruit](../crates/ffh-play/assets/app/iso/unit_role_witch_hunter_recon_untrained.png) |

Use the upper-left figure in A to compare standing art. At infantry scale,
align the boots and compare the chin, shoulders, belt and knees. The head
without the hat is roughly a quarter of the body height. Keep the same size
in the three moving poses. Compare block size and outline weight at 1× and
2×. The face takes only a few strokes. The hat band, turned cuffs, separate
coat tails and boot tops show how the clothing fits together. Small, bright
clusters pick out a buckle, sword guard and the panes of the lantern. Look
for equivalent features in the candidate's own costume and equipment.
See [Making a unit](../tools/m7/README.md#units) and
[Animating units](../anim-sprint/ANIMATING_UNITS.md) for the working procedure.

The old prompt specified a three-head figure. It also paired two older sheets
with each new request. A is now the sole default for a new unit, appears in
both parts of its review and accompanies the character templates for combat
sheets. Run `python3 tools/m7/test_unit_style.py` to check the actual image,
prompt defaults and review path offline. Archived prompts record earlier work.

## Roster review · 30 December 2026

I checked all 1,652 standing drawings and their 6,979 combat drawings on
contact sheets. All 1,652 idle strips were also screened for changes in
detail. The three factions account for 25 standing drawings, including
both National Guards and the People's Cannon. The other 1,627 are an
audit only.

| Human recruit | National Guard | Fusilier | Cinder Angel | Solar Priest | Seamstress |
| :---: | :---: | :---: | :---: | :---: | :---: |
| ![Arquebusier](../crates/ffh-play/assets/app/iso/unit_role_human_arquebus_untrained.png) | ![National Guard](../crates/ffh-play/assets/app/iso/unit_national_guard.png) | ![Fusilier](../crates/ffh-play/assets/app/iso/unit_fusilier.png) | ![Cinder Angel](../crates/ffh-play/assets/app/iso/unit_female_cinder_angel.png) | ![Solar Priest](../crates/ffh-play/assets/app/iso/unit_solar_priest.png) | ![Seamstress](../crates/ffh-play/assets/app/iso/unit_seamstress.png) |

### Restoring detail in the three factions

The first pass simplified the clothing until the sleeve, hand and weapon
ran together. In A the turned cuff separates the hand from the sleeve, and
the gold guard separates it from the sword. Use that test at play size.
Can you still tell what the figure is holding and how the equipment fits?

The revision covers 25 standing drawings, 100 idle frames and 103 combat
poses. Both National Guards, the Citizen Guard and the Voltigeur stand
88 pixels tall at game scale. The Fusilier, Grenadier and Old Guard stand
92–94 pixels tall with their headgear. Compare their eyes and belts with
A before judging height from the tops of the hats.

| Standing | Taking aim | Ducking | Signalling |
| :---: | :---: | :---: | :---: |
| ![National Guard with a ponytail](../crates/ffh-play/assets/app/iso/unit_female_national_guard.png) | ![National Guard aiming](../crates/ffh-play/assets/app/pose/female_national_guard_attack.png) | ![Bearded Guard ducking](../crates/ffh-play/assets/app/pose/national_guard_dodge.png) | ![Bearded Guard signalling](../crates/ffh-play/assets/app/pose/national_guard_cast.png) |

At 1×, look for two eyes in the shade under the cap. The scarf separates
the beard from the vest. Follow the warm wood of the musket past the
folded sleeve. The powder horn hangs from a short strap behind the elbow
so the tier badge leaves the ivory curve visible. Check the overlap on
the [map](shots/armageddon-civs/republic-map.png) and in
[battle](shots/armageddon-civs/cannon.png).

| Citizen Guard | Fusilier | Voltigeur | Grenadier | Old Guard |
| :---: | :---: | :---: | :---: | :---: |
| ![Citizen Guard](../crates/ffh-play/assets/app/iso/unit_citizen_guard.png) | ![Fusilier](../crates/ffh-play/assets/app/iso/unit_fusilier.png) | ![Voltigeur](../crates/ffh-play/assets/app/iso/unit_voltigeur.png) | ![Grenadier](../crates/ffh-play/assets/app/iso/unit_grenadier.png) | ![Old Guard](../crates/ffh-play/assets/app/iso/unit_old_guard.png) |

Look for the Citizen Guard's satchel, the Fusilier's crossed belts, the
Voltigeur's trailing scarf, the Grenadier's lit fuse and the Old Guard's
gold epaulette. The turned cuffs, plum shadows and pale coat edges repeat
across the line. In the firing pose, follow the reddish stock from the
shoulder to the silver barrel, past both hands.

| Faction | Drawings | What to check in motion |
| --- | ---: | --- |
| Republic of Ash | 14 | The Settler's bedroll clears the flag. The cannon's pennant moves while the wheels stay planted at idle. Red wing tips distinguish the Cinder Angels from the orange-tipped Seraphs. Check the blade colour against the pale cuffs and coat tails when weapons upgrade. |
| Kingdom of the Second Sun | 5 | The Priest's hood shades the face and the red sash crosses a folded robe. The Ranger's arrow passes below the eye. The Medjay's spear has a metal collar below the point. The Mummy's wrappings overlap above the curved blade. |
| Court of Silk | 6 | Lilac highlights pick out the nearest leg joints. Look for the Queen's ruff and web, the loop of thread through the Seamstress's needle, the Worker's strap and the Caravan's silk roll. The cross and red hourglass stay distinct as the spiders crouch. |

| Guard firing | Fusilier in melee | Cinder Angel striking | Priest casting | Ranger drawing | Seamstress casting |
| :---: | :---: | :---: | :---: | :---: | :---: |
| ![Musket](../crates/ffh-play/assets/app/pose/national_guard_attack.png) | ![Bayonet](../crates/ffh-play/assets/app/pose/fusilier_melee.png) | ![Sword](../crates/ffh-play/assets/app/pose/female_cinder_angel_attack.png) | ![Sun](../crates/ffh-play/assets/app/pose/solar_priest_cast.png) | ![Bow](../crates/ffh-play/assets/app/pose/scaled_kingdom_lizardman_ranger_attack.png) | ![Thread](../crates/ffh-play/assets/app/pose/seamstress_cast.png) |

Nine older drawings still look sparse beside A. These include the human
Arquebusier at the left of the standing row, six robed recruits and two
Hellhounds. On the Arquebusier, compare the hand and the gun lock with
the Guard's. Keep these examples in mind alongside the busier figures below.

### Priorities

1. **Repair the changes during combat first.** In 50 poses across 42 sprites
   the face, clothing, fur or armour gains small marks at the instant of action.
   Corlindale, Hemah and Govannon acquire finely modelled hands and robes.
   Rathus gains strands of hair and tiny fasteners. The Scorpion Clan Chariot
   changes the rendering of the wolf and the wheel. Match the pixel size, face
   and clothing to the standing pose, then check the whole set against A.
2. **Simplify the busiest infantry and named figures.** Check the Lutist,
   Masker, Paymaster, Pioneer and War Drummer together with their variants.
   Keep the instrument, mask, purse, pick or drum. Remove repeating trim,
   finger lines and fabric highlights. Gibbon, Gilden and Loki have similarly
   busy outlines. Some older figures have smaller faces and longer legs than
   A. Shrinking heads across the roster would make these worse.
3. **Review the gear in motion.** Look at the Balseraph, Khazad, Luchuirp and
   Ljosalfar civilian packs, War Tortoise towers, Camel Archer tack and Fyrdwell
   antlers. Preserve the silhouette and group the bright edging into larger
   patches. Check the Wood Golem and Catapult in game. The renderer already
   tones down some Catapult fittings in [unit_art.js](../crates/ffh-play/assets/app/unit_art.js).
4. **Protect deliberate differences.** The Homunculus and puppets have doll
   heads. The hood on the Manes, ears on goblins and cap on a Myconid can
   exaggerate the apparent size of the skull. Judge a rider separately from
   its mount and preserve species proportions. The older standalone Witch
   Hunter is a fallback. It has lower priority than the figures above.

| Corlindale | Ranged | Hemah | Ranged | Rathus | Cast |
| :---: | :---: | :---: | :---: | :---: | :---: |
| ![Corlindale](../crates/ffh-play/assets/app/iso/unit_corlindale.png) | ![Ranged](../crates/ffh-play/assets/app/pose/corlindale_shoot.png) | ![Hemah](../crates/ffh-play/assets/app/iso/unit_hemah.png) | ![Ranged](../crates/ffh-play/assets/app/pose/hemah_shoot.png) | ![Rathus](../crates/ffh-play/assets/app/iso/unit_rathus.png) | ![Cast](../crates/ffh-play/assets/app/pose/rathus_cast.png) |

### How to interpret the counts

The table groups standing PNGs by source in the M7 manifest. Role variants
are grouped together, including the nine revised recruits from the earlier
pass. The two percentages are group medians.

| Art group | Drawings | Flat colour | Fine marks | High-detail flags |
| --- | ---: | ---: | ---: | ---: |
| A, standing at 88 px | 1 | 39.6% | 0.9% | — |
| Role and recruit sprites | 1,063 | 40.8% | 0.9% | 21 |
| Earlier roster | 364 | 14.9% | 3.2% | 333 |
| Formation art | 34 | 18.5% | 2.8% | 31 |
| December revision outside the roles | 151 | 29.5% | 1.5% | 21 |
| Other native variants | 15 | 16.6% | 2.9% | 15 |
| Three Armageddon factions | 25 | 36.3% | 0.9% | 0 |

At export size, consider horizontal and vertical neighbours with alpha at
least 210. Use the largest absolute RGB channel difference on a 0–255 scale.
Flat colour counts pairs differing by less than 9. Fine marks count triples
whose middle pixel differs from both neighbours by more than 37 while the
outer two differ by less than 32. A drawing with under 25% flat pairs and
at least 1.8% fine marks gets a second look for excessive texture. This
flags 421 files, including all 24 equipment drops. The test only detects
one direction of drift. The zero in the last row says nothing about
missing detail.

For example, the [dark-elf melee Witch Hunter](../crates/ffh-play/assets/app/iso/unit_role_dark_elf_melee_witch_hunter.png)
retains nearly all the visible shapes of A, yet measures 56.0% flat colour
and 0.3% fine marks. Even the choice of resampling filter affects the counts.
Judge missing details by comparing the parts you can distinguish at the
same height. Check head size separately.

Of the 421, only 157 are first choices anywhere in a fresh recruit preview
across 388 unit types and 33 civilizations. This tests selection independently
of trainability. The game can also select variants by sex and specialty.
Applying the same lookup to the [48 revised AC 60 games](ARMAGEDDON_CIVS.md#how-large-is-an-ac-60-force)
projects 11,594 of 12,644 fighters onto role sprites. Forty flagged drawings
account for 974 fighters, including 417 Catapults. This estimates exposure
from unit type and civilization. The sample covers the original players and
does not record each fighter's appearance or promotions.

The broader visual check covered icon designs, leader paintings, terrain,
buildings, effects and titles at thumbnail size. Icons use simple shapes.
Portraits and HD-2D scenery have their own briefs and carry finer texture.

---

**Earlier pass · 26 December 2026** · HD-2D · Baseline `d21b4834`

Use the [Witch Hunter poses](../tools/m7/anchors/anchor_archetype.png) for figure
proportions and the [HD-2D map reference](art/hd2d-reference.png) for the scene.
Figures have a strong coloured outline and a few broad bands of light. The land,
buildings and vegetation carry finer texture. At normal zoom the eye should find
the soldier, its weapon and its owner before picking out the roof tiles behind it.

## Figures

| Worker | Warrior | Town Guard | Repentant Angel | Hyborem |
| :---: | :---: | :---: | :---: | :---: |
| ![Worker](../crates/ffh-play/assets/app/iso/unit_bannor_worker.png) | ![Warrior](../crates/ffh-play/assets/app/iso/unit_role_human_warrior_untrained.png) | ![Town Guard](../crates/ffh-play/assets/app/iso/unit_town_guard.png) | ![Repentant Angel](../crates/ffh-play/assets/app/iso/unit_repentant_angel.png) | ![Hyborem](../crates/ffh-play/assets/app/iso/unit_hyborem.png) |

The previous opening party mixed finely shaded civilians with large-headed recruits.
Several large angels used the same recruit on the map. The revision covers 163
standing figures, their four-frame idles and 476 held poses.

| Drawings | Keep visible at 72 px per plot |
| --- | --- |
| 94 Worker and Settler variants | Exposed face, one dominant tool, pack or wagon, and civilization details such as ears, headgear or horns. |
| 9 Palace, Palisade, Town and Wall Guards | Halberd, round shield, tower emblem or bow. Leave space between the face and helmet edge. Check the uniform against a city roof. |
| 38 angels, demons and related units | Carry the compact proportions into the larger bodies. Give the angelic masks, haloes and eyes room between feathers. Read the infernal figures by horns, fork, flame, chains and mount. |
| 13 new counterparts | Use the same equipment and height as the corresponding native figure. Preserve the individual face, hair and stance. |
| 9 recruit variants | Keep Balor, Herald of Agares, Hellhound, Imp, Succubus and Tar Demon recognizable on the shared equipment path. |

### Angels and demons

| Basium | Sphener | Herald | Ophanim | Seraph | Mardero |
| :---: | :---: | :---: | :---: | :---: | :---: |
| ![Basium](../crates/ffh-play/assets/app/iso/unit_basium.png) | ![Sphener](../crates/ffh-play/assets/app/iso/unit_sphener.png) | ![Herald](../crates/ffh-play/assets/app/iso/unit_herald.png) | ![Ophanim](../crates/ffh-play/assets/app/iso/unit_ophanim.png) | ![Seraph](../crates/ffh-play/assets/app/iso/unit_seraph.png) | ![Mardero](../crates/ffh-play/assets/app/iso/unit_mardero.png) |

Basium’s six watching wings and Sphener’s mask and bell carry their identities.
On the other angels, look for the Herald’s trumpet, Ophanim’s many limbs, the
Repentant Angel’s paired faces and the Seraph’s flames. Brigit keeps her fire
both inside and outside the arch. Keep the fork clear of Hyborem’s wings and
leave daylight around Mardero’s scales. The four riders share a mount silhouette
and differ by scythe, blade, bow or censer.

The unit type, race, training and individual appearance select a drawing in
[unit_art.js](../crates/ffh-play/assets/app/unit_art.js). See
[Recognizing a unit](PROMOTIONS.md#recognizing-a-unit) for the fixed angel
bodies, their primary seals, starting kits and specialist changes. The separate
leader portraits are unchanged.

### Cloth, edges and metal

The 509 paired roles already matched in height. Their contours and metal highlights
differed. At sprite load, `paintUnit` now uses plum ink and stepped cool reflections
for both drawings. Use the Witch Hunter’s boots and Bulwark’s shield as references.
Keep warm skin, leather and saturated hair distinct.

Five mounted drawings and 99 of 5,058 held role poses showed no change between
Bannor red and Ljosalfar green. The clearest example was the defending Archer at
Prespur. Her tunic vanished into the shadows as she drew the bow.

- Reserve saturated blue for cloth. Use [pose_cloth.js](../crates/ffh-play/assets/app/pose_cloth.js)
  for a dark fold, saddle trim or a uniform next to blue armour. Each region is
  a half-open rectangle and an RGB sample with a radius, in unscaled PNG pixels.
  Use standing coordinates for `idle`. The painter repeats them in each packed frame.
- Aim each [metal region](../crates/ffh-play/assets/app/pose_weapons.js) at exposed
  steel. Keep shields, faces, flame, gold and coloured cloth clear. Check a blade
  in bronze and mithril against the neutral pose.
- Compare the actual painted output under two owners, without badges, in the standing
  image, the packed idle and each held action. The revised 1,063 roles, 1,063 idle
  strips and 5,058 poses all respond to the two test dyes. Inspect the painted area
  too. A one-pixel change would pass a difference check.

All 24 dropped items used to resolve to Treasure. The [sprite lookup](../crates/ffh-play/assets/app/iso.js)
now tries the object first, including on its card. The Deep Mother still uses the
Kraken. The Caravan and Catapult use softer highlights on buckles and wheel
rims. Check the fittings below the striped canopy and throwing arm through
each pose. The Galley keeps its dark hull, gold rail and oars.

## Improvements

The full data and the [renderer lab](../crates/ffh-play/r3d-lab/data.json) both
cover 89 entries. There are 64 dedicated sites, 17 connected mana shrines, four
fields, Quarry, Smoke and two worked-plot markers. The [HD-2D index](../crates/ffh-play/assets/app/r3d/hd2d/art/index.js)
supplies the map and matching build and unlock icons.

| Canal | Causeway | Siege Lines | Trench |
| :---: | :---: | :---: | :---: |
| ![Canal](../crates/ffh-play/assets/app/r3d/hd2d/art/bld_site_canal.png) | ![Causeway](../crates/ffh-play/assets/app/r3d/hd2d/art/bld_site_causeway.png) | ![Siege Lines](../crates/ffh-play/assets/app/r3d/hd2d/art/bld_site_siege_lines.png) | ![Trench](../crates/ffh-play/assets/app/r3d/hd2d/art/bld_site_trench.png) |

Seven card sites previously shared ruined columns. Trading Post used a watchtower.
Check the open blue channel of Canal against the closed stone crossing of Causeway.
Look for the tent and stakes of Siege Lines, the zigzag bank of Trench, the
awning of Trading Post, the lit niche of Wayside Shrine, the webbed branches of
Spider Nest and the stones of Cairn above a hill lip. The first six buildable
sites also appear at 40 and 32 px. Spider Nest and Cairn have no worker order.

| Area | What changed | What to check |
| --- | --- | --- |
| Quarry | The old Mine image hid the existing stepped model. Warm cut stone now follows the ground. | Compare Quarry and Mine with marble, on bare land and on a hill. |
| Smoke | Ash remains when effects are off. A grey wisp marks the danger when effects are on. | Check forest and jungle beside unmarked trees. Reserve orange for active fires. |
| Farm, Pasture, Plantation and Winery | Painted barns, hay, shelter, shed and press follow the field layout. Warmer eaves and broken soil corners tie them to the Cottage. | Keep the fences, crops, animals and river clearance. Check for doubled props. |
| Cottage through Enclave | The Hamlet was wider than the Town. Scale adjustments now increase visible width at each step. | Compare at one zoom alongside Fort, Castle and Citadel, whose progression remains intact. |
| Pirate Cove through Port | Wider landings and a higher lookout distinguish Harbor and Port. A harpoon breaks the outline of the whaler. | Compare with Fishing Boats and an occupied Galley at the shore. |
| Death mana | Removed the detached fragment under the ring and adjusted the scale. | Check the ring’s contact with the ground and the deposit’s height beside the other shrines. |

See [HD-2D sites](HD2D.md#5e-bespoke-map-sites-and-resources) for the sheet
manifests, standalone replacements and importer. Keep the ground transparent
under new standing works.

## Rebuilding and checking

The accepted [M7 roster](../tools/m7/roster/units/) and its manifest are the
source for standing art. Earlier generation prompts describe the older revisions.
An export from the baseline would have replaced 16 newer client drawings. The
revised roster and client match on all 1,652 standing images. Export to an empty
directory first and check the index as well as the PNGs.

```bash
out=$(mktemp -d)
python3 tools/m7/m7.py export --out "$out"
client=crates/ffh-play/assets/app
cmp "$out/sprites.js" "$client/iso/sprites.js"
python3 - "$out" "$client/iso" <<'PY'
from pathlib import Path
from PIL import Image
import sys

def units(folder):
    return {p.name: p for p in Path(folder).glob("unit_*.png")}

left, right = map(units, sys.argv[1:])
assert left and left.keys() == right.keys()
for name, path in left.items():
    with Image.open(path) as a, Image.open(right[name]) as b:
        assert a.size == b.size and a.convert("RGBA").tobytes() == b.convert("RGBA").tobytes(), name
print(len(left), "standing sprites match")
PY
```

Rebuild idles from exported standing art as described in [UNITS.md](../anim-sprint/UNITS.md).
Set the face crop in `battle_stage.js`, then check `key_poses.js` against the
[held drawings](../crates/ffh-play/assets/app/pose/). A dodge uses 160 × 128 px
except for Basium’s 192 × 128 px frame. Leave two pixels at the foot and align
the resting frame to the bottom centre of its idle cell.

```bash
node --test crates/ffh-play/assets/test/{unit_art,hd2d,civdye,iso,battle,battle_snap}.test.mjs
```

Review the Kuriotates opening with seed 3, a combat replay and a developed map.
Check 72 px per plot as well as close views, compare a forest with open ground
and review the 2× combat poses. Controlled lineups test recognition independently
of which units and works can legally occupy each plot.
