# Unit and improvement art

**26 December 2026** · HD-2D · Baseline `d21b4834`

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
revised roster and client match on all 1,635 standing images. Export to an empty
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
