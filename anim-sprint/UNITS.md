# Which units are animated

## Idle coverage

All 1,635 `unit_*` sprites in `crates/ffh-play/assets/app/iso/` have a one-second idle.
These include 572 type and civilization drawings, 308 recruits and 755 specialists
(`unit_role_*`), counting the separate variations of each kit.
The HD-2D map and the battle plan, watch and report screens use these strips. The battle
stage still chooses action poses and death effects separately. Reduced motion holds the rest pose.

The [December art revision](../docs/ART_STYLE_AUDIT.md) uses `lib/idle.py` for its 163
new and revised drawings. This includes the current Basium, civilians and guards.
Earlier rig coordinates apply to the older silhouettes.

In the original group of 489, the first 145 loops included the Clan of Embers ogre (its file is now
`ogre_embers_idle.png`). Of the other 344, 173 use joint rigs from `anim-all` and 50 use
its procedural motion for ships, siege engines, large creatures and other special bodies.
The remaining 121 use `lib/idle.py` with the sprint's sharpened mesh warp and control points
relative to the sprite's opaque bounds. Dropped equipment catches a moving glint instead.
The generic ogre and the Clan of Embers ogre have different art.

### Building an idle

Run from the repository root with Pillow, NumPy and SciPy installed. The basic builder
works from the exported sprite. Pass the sprite name without `unit_`.

```sh
python anim-sprint/lib/idle.py --out anim-sprint/work/idles militia ogre
```

To reproduce the older rigs used for the other 223 additions, supply the animation tools
and joint files from revision `4eb82898` on `anim-all`. The builder uses the current game art.

```sh
mkdir -p anim-sprint/work/rigs
git archive 4eb82898 anim-sprint/lib anim-sprint/m7/lib anim-sprint/units 'anim-sprint/poses*.json' anim-sprint/roster_classified.json | tar -x -C anim-sprint/work/rigs
python anim-sprint/lib/idle.py --sprint anim-sprint/work/rigs/anim-sprint --out anim-sprint/work/idles knight wolf archmage acheron frigate
```

Review the loop, including the last frame back to the first. Put the approved
`<name>_idle.png` in `crates/ffh-play/assets/app/anim/`. The client derives the filename
from the sprite key. Run `node --test crates/ffh-play/assets/test/hd2d.test.mjs` to check
the frame dimensions, original art, motion, atlas margins and foot anchor for the entire roster.

## Earlier animation work

The following notes describe the first sets and which units have no full combat animation. The battle
screens no longer wait for one: every formation fighter holds a drawn attack and hit pose, and most a
dodge (`app/pose/`; ANIMATING_UNITS.md, "Impact cards and key poses"). Only `axeman`, `champion`,
`phalanx`, `swordsman` and `warrior` play full strips in the game (`ANIM_SETS` in `battle_stage.js`).

## Done: idle, strike, flinch, death

`swordsman` (`final_swordsman/`), `ogre` (`final_ogre/`), `hyborem` (`final_hyborem/`), and since 2026-10-28
`warrior`, `skeleton`, `phalanx`, `lizardman`, `paladin` and `goblin` (`final_<unit>/`, `final_<unit>_nofx/`), each
with a walk (`final_<unit>/walk/`, experimental like the swordsman's). The six were run with `./animate_batch.sh`
(3 sheet calls and 1 walk call each, about $0.31 a unit at the ledger's prices) and picked by eye from
`work/final_<unit>/variants_*.png` (ANIMATING_UNITS.md step 3):

| Unit | strike | flinch | death | walk | Why |
|---|---|---|---|---|---|
| warrior | 2 | 2 | 2 | 1 | strike 2 slides less; flinch 1 swells the hair; death 2 lies on the diagonal, eyes shut |
| skeleton | 2 | 2 | 1 | 1 | flinch 1 swells the skull; death 2 has pink smudges in the corpse |
| phalanx | 2 | 1 | 1 | 2 | strike 1 slides up to 17 px |
| lizardman | 2 | 1 | 1 | 2 | walk 1 needed 20+ px ground snaps |
| paladin | 1 | 1 | 1 | 1 | strike 2 has red specks on frame 5; death 2 throws the mace to the wrong side |
| goblin | 1 | 1 | 2 | 1 | strike 2 grows on frame 1; death 1 needed 25 px snaps; walk 2 16 px |

Every strike lands on the side the sprite looks (lower-right for all six) and every death falls away from it. Like
the first three, these sets have not been judged blind; the strike's turn into the lunge (the shield swinging
behind the back on frames 4-5, "Known limits" in the guide) shows in all five shield units.

Then, the same day, by agents following the guide (step 1 to 4, no re-rolls, one sheet set and walk each):

| Unit | Looks | Pose set | strike | flinch | death | walk | Notes |
|---|---|---|---|---|---|---|---|
| axeman | lower-right | near | 2 | 1 | 2 | 1 | the first two-handed unit: the free hand lets go and the axe stays in the weapon hand; the hit spark lands on his mail shirt (use `_nofx`) |
| champion | lower-left | far | 1 | 1 | 2 | 1 | facing read at 12x (visor cross left of centre, plume sweeping right); redrawn frames a little broader than the slim sprite; the sword tip touches the top edge on strike 1 and death 1 |
| donal | lower-right | far, mirrored | 1 | 2 | 1 | 2 | hero; the empty fist stands in for the shield; the death bounce lifts the torso a bit much |
| losha | lower-right | far, mirrored | 2 | 1 | 2 | 2 | hero; dark sabre, so faint smears; the raised sabre touches the top edge on strike 1 |
| maros | lower-right (nearly frontal) | near | 1 | 1 | 1 | 1 | hero, two-handed axe; the shield on his back pops out on strike 1, 4-5 and the flinch impact |
| guybrush | lower-right | far, mirrored | 2 | 1 | 1 | 2 | hero |

## Idle only

On 2026-11-02, 96 sets with the idle alone (`--rebuild --anims idle`, no image calls), for the HD-2D map: the
civilizations' own variants, which the map prefers to the generic sprite, and the generics of the commonest ones.

- every civilization's warrior (19, the barbarians' included) and axeman (11), each drawn in its generic's pose;
- the generic `worker`, `settler` and `adept`, and every civilization's (21, 21 and 18);
- `ljosalfar_archer`, `grigori_medic` and `sheaim_mage`.

The unit files are the ones the unmerged `anim-all` branch wrote for its batch (2026-11-01), taken unchanged after
checking each skeleton over its sprite: per-sprite joints, scale and facing, beat texts for the later paid steps. Their
`body_plan` key (`caster`, `ranged`) picks a cast or shot pose set on that branch only; this recipe ignores it and
breathes them with the melee sets, which is all the idle uses. Every one looks lower-right except `barbarian_axeman`
(the orc's face and the skull helm look left of the head's centre, the ear sits right: lower-left, far set) and
`sheaim_mage` (lower-left). The workers' hoe blade rises with the breath, up to 2 px off the ground, as a weapon tip
does.

The same day, the 18 horsemen (the generic and the civilizations' 17), whose idle this recipe cannot make: their unit
files (`body_plan: "mounted"`, mount and rider joints) and the rig that breathes them (`lib/quad.py`,
`poses_mounted.json`) are on `anim-all` only. The strips were built there (`recipe.py --rebuild --anims idle` on
that branch, 4eb82898; it reproduces its own `final_horseman/sheet_idle.png` bit for bit, which is shipped as it is)
and only the strips came to master (`crates/ffh-play/assets/app/anim/<unit>_idle.png`); their sets, unit files and
code stay on that branch. All 18 look lower-right; the horse's head, neck and back and the rider rise a pixel, the
tail flicks on frame 3, the planted hooves do not move, and the horse/rider seams do not tear. The later batch used the same rig for the other riders and centaurs.

## Melee bipeds without a full action set

- `commander`: one arm outstretched with a gold-pommelled baton, a cape; the far (screen-right) hand.
- `assassin`: two daggers; the recipe holds one weapon (say the other hand is an empty fist, or accept a dagger in each).
- `angel`: sword and shield like the swordsman, plus wings the model must redraw in every pose.
- `worker`: a hoe in both hands (the guide's two-handed notes, now tried on the axeman and Maros); a cold test got as
  far as step 1e.
- No weapon in hand, so no `tip`: `golem` (fists), `werewolf` (claws), `manes`, `treant`, `demon`, `spectre`. Untested:
  the guides always draw a sword blade, so every text must name the fists or claws.
- `hill_giant`: 134 px tall, over the 128 px canvas the recipe refuses (see "Canvas size" in the guide).

## Units whose full action set needs different poses

The guide says to build a new pose file first, written for the unit's pose set and with all 16 texts overridden, and
says to report it rather than animate it with a sword swing. Not built.

- archers (`archer`, `hunter`, `crossbowman`, `ljosalfar_archer`): a shot instead of a swing;
- casters and civilians (`adept`, `mage`, `archmage`, `disciple`, `priest`, `priest_of_leaves`, `druid`, `lich`,
  `sheaim_mage`, `great_person`, `scout`, `settler`): a cast, a point, a walk-and-look;
- mounted and flying (`horseman`, `knight`, `chariot`, `war_elephant`, `griffon`);
- animals (`bear`, `lion`, `wolf`, `giant_spider`, `sea_serpent`);
- ships (`frigate`, `trireme`, `workboat`), siege (`catapult`);
- elementals (`air_elemental`, `earth_elemental`, `fire_elemental`, `water_elemental`).
