# Animating M7 units: idle, strike, flinch, death

**All unit art uses the [canonical Witch Hunter sheet](../tools/m7/anchors/anchor_archetype.png).**
Compare the standing, attack, hit and dodge poses at game size. Track the
visible edges of clothing and gear through each pose. Restore missing cuffs,
straps or fittings and remove any new hairline texture. The
[unit guide](../tools/m7/README.md#units) covers detail and humanoid proportions.
Keep the template first for pose placement and costume. The Witch Hunter is the
style reference. For a single-image model, start with an approved standing sprite
and check its output against the same sheet before installing any frames.

This is the working method for giving an M7 isometric unit sprite (the art-mode sprites made with the M7 package) its
four combat animations. It came out of a blind bake-off of seven methods on the swordsman in October 2026: after fixes,
it had the top mean score in all four animations in a second blind round against the strongest of the others. Those
sets predate rule 1 below. The recipe as it stands now (rule 1, a second pose set, later fixes) has been compared blind
only with its own earlier sets (evidence at the end). Follow it as written. If you change it, re-test it the same way
(see "Changing the method").

Everything below runs from `anim-sprint/`. In a sparse agent worktree (see the root `CLAUDE.md`) run
`git sparse-checkout add anim-sprint` first.

## Quick start

For a unit `<unit>` (the steps below explain each one):

1. `python3 lib/recipe.py --grid <sprite.png> --out final_<unit>`: read the joints from `work/final_<unit>/grid.png`.
2. Decide which way the sprite looks, lower-left or lower-right (step 1b). Rule 1 depends on it.
3. Write `units/<unit>.json` from `units/ogre.json` or `units/hyborem.json`, replacing everything unit-specific.
4. `--show-beats`, then `--check-guides` (both free): reword texts that name props the unit lacks; check the guides
   strike toward the facing.
5. `python3 lib/recipe.py --unit units/<unit>.json --out final_<unit>`: three image calls, about $0.23.
6. Pick variants by eye in `work/final_<unit>/variants_*.png`, then `--rebuild --pick strike=… flinch=… death=…`.
7. `python3 lib/preview.py --arm final_<unit> --root final_<unit>`, run the step 4 checklist, commit.

## The rules

1. **The strike goes where the sprite is looking.** Every unit strikes toward the side its face and eyes point to: the
   neighbouring tile at the lower-left or at the lower-right. Its flinch is a hit from that side, and its death falls
   away from it, because the attacker stands where the unit looks. Sprites differ: the ogre and Hyborem look
   lower-left, the swordsman and the worker lower-right. So decide the facing for every unit with care (step 1b; Hyborem
   was misread at first glance) and record it in the unit file; the recipe then picks the poses, the beat texts and the
   prompt that strike that way. The sprint's swordsman sets (`final/`, `final_nofx/`, `final_v1_nofx/`) and every
   method set in `arms/` break this rule (he looks lower-right and strikes lower-left), so do not copy any of them.
2. **Big actions (strike, flinch, death): the image model draws them on one guided sprite sheet per animation.**
   Cell 1 of the 4×2 sheet is the real sprite; the next cells hold a flat blockout of each frame's pose (6 for the
   strike, 3 for the flinch, 7 for the death) and the rest stay empty. The model redraws the character in each pose;
   code keys, scales and places the frames.
3. **Small motion (idle, and the last frame of the strike and flinch): the real sprite's own pixels, bent by a
   sharpened mesh warp.** No redraw, so nothing shimmers, and the animation lands back on the exact static sprite.
4. **Do not** animate actions by moving, rotating or cutting up the static sprite. That is the stiff look the sprint
   set out to fix: the whole-sprite tween came last in strike, flinch and death with every judge, and the cut-out rig
   second to last.
5. **Do not** let the image model draw the idle. A one-pixel breath is smaller than the difference between any two of
   its drawings, so every model-drawn idle boiled.
6. **Do not** generate frames one call at a time, each from the previous frame. Drift accumulates, and it costs
   several times more.

`lib/recipe.py` does all of this. Your job is to describe the unit, run the recipe, pick variants by eye and check the
result.

## What you produce

For a unit `<unit>` you write `units/<unit>.json` and get two folders:

| Folder | Contents |
|---|---|
| `final_<unit>/` | the shipping look: a white hit flash on frame 0 of flinch and death; on the strike, an impact spark on the hit frame at the outermost point of the largest steel-coloured patch in it (a blade, a club's spikes, or steel armour if that is the largest patch: the axeman's spark lands on his mail shirt,
behind him; use `_nofx` or re-place it by hand for armoured units), and a smear arc on the swing frame and on the hit frame, each only when a steel-coloured blade at least 20 px long shows in that frame and the one before it. A dark weapon such as Hyborem's flaming blade gets neither. |
| `final_<unit>_nofx/` | the same frames without effects, for engines that draw their own effects (the HD-2D map should: see "Combat presentation and spell effects") |

Each holds, per animation `idle`, `strike`, `flinch`, `death`:

- `<anim>/frame_NN.png`: 160×128 RGBA frames, soft-edged like the M7 sprites.
- `<anim>/manifest.json`: `unit`, `facing`, `loop`, `hold_last`, and per frame `ms` and `events` (`"hit"` on strike frame 4).
- `sheet_<anim>.png`: the frames side by side, 160 px apart.
- `unit_poses.json`: the poses the guides and warps were made from (for QA and metrics).
- after step 4, in `final_<unit>/` only: `metrics.json`, the sequence and vignette files and `preview/`.

| Animation | Frames | Timing | Notes |
|---|---|---|---|
| idle | 4 | 250 ms each, loops | frame 0 is the static sprite, unchanged |
| strike | 8 | 870 ms | frame 0 is the static sprite; `hit` on frame 4; returns to idle |
| flinch | 4 | 440 ms | frame 0 is the impact; returns to idle |
| death | 8 | 1180 ms, last frame held | frame 0 is the flinch impact; last frame is the corpse |

**Engine contract:**
- Anchor: canvas point (80, 126) goes on the tile centre (`tile_x + 96, tile_y + 54`), exactly like a static M7 unit
  (its bottom-centre, feet 2 px above the bottom).
- The banner goes left of the **idle frame-0** bounding box, fixed per unit, so it does not jump while the unit animates.
- Facing: the manifest's `facing` is the way the unit looks and strikes in these frames. To fight toward the other
  lower diagonal, mirror every frame; the 160-wide canvas mirrors about the anchor. Upper facings need back views, which
  this method does not make.
- The game ships a set's strips in `crates/ffh-play/assets/app/anim/<unit>_<anim>.png` (copies of `sheet_<anim>.png`).
  Every M7 unit sprite needs a matching idle strip. Both the HD-2D map and battle screens
  find it from the sprite key. For `unit_ogre_embers`, the original ogre rig, use
  `ogre_embers_idle.png`. The generic `unit_ogre` has its own `ogre_idle.png`.
  The idle-only builder (`lib/idle.py`, see `UNITS.md`) uses taller frames for sprites over
  124 px tall, with the anchor at (80, 142). The battle stage's `ANIM_SETS` lists only
  the full strike, flinch and death sets, independently of idle coverage.

`spec.md` is the sprint's contract (with a correction for rule 1). `beats.md` is the beat sheet: its main tables are the
far set (lower-left units such as the ogre and Hyborem; the sprint's swordsman sets used them too, against rule 1), and
its last section is the near set (the swordsman as he really is).

## Before you start

```bash
cd anim-sprint
pip install pillow numpy scipy requests      # and ffmpeg on PATH, for the preview MP4s
```

- **API key.** In a Claude Code cloud session the proxy injects the OpenAI key. Elsewhere, `export OPENAI_API_KEY=...`.
- **Budget.** Every image call goes through `m7/lib/imggen.py`, which logs it to `spend.jsonl` and refuses a call that
  would exceed any of three caps in `budget.json`: the unit's tag (`anim/units`, $5 at the time of writing), the root
  tag `anim` ($20) and `total` ($20). The check uses a pessimistic estimate of about $0.25 per sheet call; `spend.jsonl`
  then logs about $0.08 per call (the returned token usage at deliberately high prices, so the real bill is at most
  that). For bulk work raise every cap that binds. A unit file without a `tag` is billed to `anim/final`.
- **The sprite.** An M7 unit PNG at most 128 px wide and 128 px tall, feet at or near the bottom (M7 leaves 2 px; the
  recipe stands the redrawn frames on the sprite's own feet row, so a few more empty rows, like Hyborem's 4, are fine),
  looking lower-left or lower-right, holding one weapon. Do not mirror it: step 1b records which way it looks. Paths in
  unit files and on the command line are relative to `anim-sprint/`.

## Step 1: describe the unit

**1a. Render the grid (free).**
```bash
python3 lib/recipe.py --grid <the sprite's path> --out final_<unit>
```
This writes `work/final_<unit>/grid.png`: the sprite on the 160×128 animation canvas at 6×, with grid lines every 8 px
and labels every 16, and prints where the sprite sits on the canvas (a 96×120 sprite at (32, 8); Hyborem, 105 wide, at
(27, 8)). Read every joint position from the grid in **canvas** coordinates.

**1b. Decide which way the unit looks.** This is easy to get wrong at a glance: Hyborem was first read as lower-right,
and three independent blind checks then read lower-left. So crop the head and zoom it to 8× or more, and write down
which side of the head's centre the eye (or eyes), the nose and the mouth sit on, and which side the ear, the back of
the hair, a hood or a topknot sit on. Face features on the left and ear or hair on the right: **lower-left**; the
reverse: **lower-right**. For a face drawn straight at the viewer, use the hair or hood, then the chest and the feet.
If you can, have a second agent judge the facing from the sprite alone, without telling it your answer. Write it as
`"facing"`; the recipe refuses a unit file without it.

**1c. Write `units/<unit>.json`.** Start from `units/ogre.json` (lower-left, a club, no shield) or `units/hyborem.json`
(lower-left, a greatsword, no shield), and replace everything unit-specific: `name`, `sprite`, `facing`, `description`,
`hands`, `scale`, `head_r`, `limb`, `joints`, and every `beats` text. Both examples look lower-left, so their overrides
name the lower-left and the upper-right; overrides go to the model exactly as written and are never mirrored, so the
recipe refuses a unit whose overrides point the wrong way for its facing. Do not copy `units/swordsman.json`: it uses
the source poses unchanged (`same_as_source`), which only fits the swordsman.

| Key | What to put |
|---|---|
| `name` | the unit key, e.g. `"ogre"`; it goes into the manifests |
| `sprite` | path relative to `anim-sprint/`, e.g. `"m7/roster/units/unit_ogre_embers.png"` |
| `facing` | `"lower-left"` or `"lower-right"` (step 1b) |
| `tag` | `"anim/units"` (check it: a copied file may carry another tag) |
| `description` | one line the model must keep: body, colours, armour, the weapon and **which hand** (`"... a spiked club in his RIGHT hand"`). Name the FfH unit, then describe what it looks like. |
| `hands` | one sentence, e.g. `"the club stays in his right hand on the screen-left side and his left hand is an empty fist on the screen-right side"` |
| `guide_style` | `"grey"` for every unit except the swordsman (its blockouts use the swordsman's own colours) |
| `scale` | the figure's height ÷ 86 (the swordsman's), measured from the top of the head or hair (not horns, hat or weapon) to the soles; e.g. 98 px → 1.14. If a hat or helmet hides the top of the head, estimate it: the top of the head is about as far above the eyes as the chin is below them. It scales how far the body travels (the swordsman's moves), not the pose angles. |
| `head_r` | head radius in px (the swordsman's is 13); it sizes the guide's head, face and hair cap |
| `limb` | limb thickness relative to the swordsman: 1.0 for human builds, about 1.4 for hulking ones |
| `joints` | frame-0 positions, below; every joint is required except `shield` |
| `beats` | rewordings of beat texts, step 1d |

Optional keys: `palette` (overrides guide colours), `defringe: false` (turns the magenta de-fringe off), `sharpen`
(warp sharpening, default 3.0). `legacy`, `same_as_source` and `poses_from` are for the sprint's own sets; leave them out.

Joints, in canvas coordinates `[x, y]`, placed **on the sprite as drawn**. `r_` is the weapon arm and the leg on the
same side of the body, wherever they are on screen; `l_` is the other arm and leg. For a weapon held in both hands
(a hoe, a spear, a polearm), the weapon hand `r_ha` is the one at the end of the shaft, farthest from the weapon's
head, so that `r_ha` to `tip` runs along the whole weapon; the other hand is `l_ha`. The poses swing one-handed, so say
in `hands` that the other hand holds the shaft lower down at rest and lets go during the action, and describe it as an
empty fist in every override that mentions it (strike 2–5, flinch 0–1, death 1–3), or the model gets a text and a guide
that disagree. Two two-handed units have been generated this way (`axeman`, `maros`; both struck cleanly, the free hand
letting go as the poses ask); still check the strike closely in step 3:

| Joint | Where |
|---|---|
| `head` | centre of the head, not counting horns or hat |
| `neck`, `chest`, `pelvis` | base of the neck, middle of the chest, middle of the belt line |
| `r_sh`, `r_el`, `r_ha` | weapon arm: shoulder, elbow, hand (the fist on the grip) |
| `tip` | the weapon's far end (blade tip or club head), wherever it rests, even over the shoulder; for a head set across the shaft (hoe, axe, hammer, pick), where the shaft meets the head |
| `l_sh`, `l_el`, `l_ha` | the other shoulder, elbow, hand |
| `shield` | `[cx, cy, rx, ry]`, **only if the unit carries a shield**; leave it out otherwise |
| `r_hip`, `r_kn`, `r_ft`, `l_hip`, `l_kn`, `l_ft` | hips, knees, ankles |

How the poses are made: the facing and the weapon's screen side pick a source pose set, which is retargeted onto your
joints. Each bone keeps your unit's frame-0 angle and length and turns as the source bone turns; in the frames the model
draws, the weapon arm and weapon swing to the source's actual direction once the source bone has turned well away
from rest, so a weapon carried differently (a club on the shoulder) still swings where the beat sheet says. The warped
frames copy the source's small joint movements (the breath). `--show-beats` prints which set your unit gets.

| Sprite looks | Weapon arm on screen (`r_sh` left or right of `l_sh`) | Source poses |
|---|---|---|
| lower-left | left (the far hand) | far set, `poses.json` (the ogre, Hyborem) |
| lower-right | left (the near hand) | near set, `poses_near.json` (the swordsman) |
| lower-left | right (the near hand) | near set, mirrored |
| lower-right | right (the far hand) | far set, mirrored |

Approximate joints are fine; the model redraws the whole figure. What matters is that `r_ha` to `tip` follows the
weapon and that the feet sit on the feet.

**1d. Check the beat texts (free).**
```bash
python3 lib/recipe.py --unit units/<unit>.json --out final_<unit> --show-beats
```
This prints the facing, the pose set, the smear direction (`cw` or `ccw`: which way the blade turns on screen; it is
set by the pose set and needs no action) and the text each sheet cell will get (strike frames 1–6, flinch 0–2, death
1–7), marking texts that name a shield, sword or blade and texts you have overridden (`own`). The defaults already point
the right way for your unit's facing. Override every text that names a prop your unit does not have (a club instead of
a sword, an empty fist or a cape instead of a shield) and any other feature it lacks (hair under a hat, a cape), as a
string keyed by frame number. A unit without a sword and shield needs most texts overridden (the worker: 15 of 16):
```json
"beats": {"strike": {"2": "...", "4": "..."}, "flinch": {"0": "..."}, "death": {"5": "..."}}
```
Write overrides for the unit's real facing and keep every direction the default text gives (toward the facing for the
strike, away from it for the flinch and the fall). `units/ogre.json` and `units/hyborem.json` have worked rewordings.

**1e. Check the guides (free).**
```bash
python3 lib/recipe.py --unit units/<unit>.json --out final_<unit> --check-guides
```
Open `work/final_<unit>/guides_check.png` (every cell is labelled). Row 1 starts with your frame-0 skeleton over the
sprite: bones in red, the weapon arm and weapon in yellow, joints as white dots; each should sit on the sprite's body
part. The rest of row 1 is the strike poses the model will be asked to draw. Row 2 starts with the frame-0 blockout over
the sprite in a red tint, then the flinch; row 3 is the death. Check:
- the strike reaches toward the unit's facing, the flinch recoils away from it and the death falls away from it;
- frame 0 lines up and no pose looks broken; fix the joints until it does;
- each guide cell against its beat text from 1d: if your weapon rests at a different angle from the swordsman's (on the
  shoulder, or pointing down like a hoe), an early frame such as strike 1 may hold it differently from the text; then
  reword the text to describe what the guide shows, never the direction of the blow;
- every guide draws the weapon as a light sword blade with a crossguard, held or dropped (death 4–7, where it lies
  where the swordsman drops his); that is expected, and every text that shows the weapon must name it (club, hoe,
  greatsword) so the model draws it.

If it warns that the guide weapon was shortened, the weapon is too long for the area the model is shown (x 16–143,
y 0–127 of the canvas) in those frames. Carry on: the model draws it at full length, so in step 3 reject variants where
it is cut off. Do not move `tip` to silence the warning. A clamp at the bottom means the full weapon would reach below
the feet; the beat text ("nearly touches the ground") is what keeps the model from drawing it there.

## Step 2: run the recipe

```bash
python3 lib/recipe.py --unit units/<unit>.json --out final_<unit>
```
This sends three sheet calls in parallel (strike, flinch, death), with two variants each. It takes about 20–25 s of
model calls (longer if the API rate-limits) plus a few seconds to cut, warp and assemble, for about $0.23. It writes
`final_<unit>/` and `final_<unit>_nofx/`. Raws, templates and diagnostics go to `work/final_<unit>/`, which is not
committed.

**Without image credit (or to refresh only the idle):** `--rebuild --anims idle` builds the idle from the sprite with
no API call. Without `--rebuild`, `--anims idle` still enters the generation step with zero calls and crashes
(`max_workers must be greater than 0`). If an image call fails (an empty OpenAI balance answers every call with
`429 credit_balance_exhausted`, billed at $0), the recipe ends with a `TypeError` in `build`; read the `error` fields in
the JSON printed just above it. `UNITS.md` lists which units are done and which wait; `./animate_batch.sh` runs the
paid steps for the prepared ones.

**Sprites.** Unit files point to `m7/roster/units/unit_<name>.png` inside `anim-sprint/`, which holds only the sprites
animated so far. The full roster is `tools/m7/roster/units/`: copy the unit's PNG into `anim-sprint/m7/roster/units/`
first (they are identical copies).

## Step 3: pick the variants by eye

The recipe picks a variant per sheet by a score (reference-cell fidelity, scale, ground snaps, and gate flags that only
make sense for the swordsman's colours). **That score cannot see colour smudges, off-model faces or a strike in the
wrong direction, so always look.** For each sheet open `work/final_<unit>/variants_<sheet>.png`: one row per variant at
2×, cell 1 the real sprite, frames shown as they will be used but cropped to x 16–143 (a weapon that reaches past
x 143 looks cut there; the frames themselves run to x 159). A cell label says when the frame was slid sideways onto its
guide (`slid -24`: the model drew the figure 24 px off) or moved up or down onto the ground by 4 px or more
(`ground +19`). Choose the variant with fewer of these defects:

- **wrong direction:** the strike lands on the side away from where the face looks, the face turns the other way, or
  the hit comes from the wrong side;
- **colour smudges:** a patch of the wrong colour on clothing (tan on blue shorts), or an extra strap;
- **size pop:** a figure noticeably bigger than the sprite (often frame 1 or the hit frames), or swollen hair;
- **wrong pose:** the weapon in the wrong hand, a missing or doubled prop, or a pose that ignores the guide;
- **off-model face:** a different face, squeezed manga eyes, or a front-facing head;
- **floating:** a frame labelled `FLOATS n` hangs n px above the ground (the recipe snaps up to 40 px; a held corpse
  that floats stays floating forever);
- **sideways slide:** the feet jump between frames even after the slide (compare with frame 0);
- **cropping:** a weapon or limb cut off at the canvas edge;
- **magenta or purple specks** on outlines or seams (the recipe recolours most of them, except for units with purple
  art such as the lich or the Sheaim mage, where de-fringing is off: pick the cleanest variant, re-roll if both have
  specks);
- **for a lower-right unit, a flip in strike frames 3–5:** the torso turns into the lunge and the shield swings behind
  the back, which some judges read as the figure turning round (see Known limits); prefer the variant where the face
  and chest still clearly point lower-right;
- **death:** a corpse lying side-on instead of along the tile's diagonal, or a bounce (frame 6) that reads as a sit-up.

Then re-cut with your picks. This is free, with no API calls:
```bash
python3 lib/recipe.py --unit units/<unit>.json --out final_<unit> --rebuild --pick strike=2 flinch=1 death=1
```
If both variants of a sheet are bad, regenerate that sheet. A re-roll overwrites the sheet's previous variants.
- strike: `--anims strike` (one call, about $0.08);
- flinch: `--anims flinch` (one call);
- death: `--anims flinch death` (two calls: the death sheet always regenerates the flinch sheet too, because death frame
  0 is flinch frame 0).

Then finish with the full `--rebuild --pick strike=… flinch=… death=…`, so every folder is re-cut from the same picks.

## Step 4: preview, check, hand over

```bash
python3 lib/preview.py --arm final_<unit> --root final_<unit>
```
This writes, in `final_<unit>/`:
- `sequence_3x.{gif,mp4}`: idle ×2, strike, idle, flinch, idle, death, then a 1.5 s corpse hold;
- `sequence_1x.{gif,mp4}`: the same on a 3×3 map at game scale;
- `vignette.{gif,mp4}`: two copies side by side on one screen row; the attacker (blue banner) strikes toward the
  mirrored defender (red), who stands on the side the attacker faces;
- `preview/`: per animation `<anim>_strip3x.png` (frames at 3× with timings and the hit marked), `<anim>_map1x.png`
  (game scale), an onion skin with the weapon-tip trail (`_onion.png`), a silhouette strip (`_sil.png`), a change heat
  map (`_diff.png`) and GIFs (`_1x.gif`, `_3x.gif`, not committed).

If you cannot play GIFs, read the strips: `preview/<anim>_strip3x.png` for detail and `preview/<anim>_map1x.png` for
game scale. Check:

- [ ] the strike lands where the unit looks: on the hit frame (strike 4) the weapon is out on the `facing` side of the
      body, the front foot steps that way and the face still looks that way;
- [ ] the flinch recoils away from the facing side and the corpse falls away from it;
- [ ] idle loops with no pop at 3 → 0 and the feet stay put;
- [ ] strike reads at 1×: wind-up, swing, contact on the hit frame, follow-through, a clean settle into idle;
- [ ] flinch snaps back on frame 0 and returns to idle without a pop;
- [ ] death ends on a corpse lying on the tile, not floating;
- [ ] the same character in every frame: face, outfit, colours, weapon, size;
- [ ] no magenta specks on outlines (check at 3×; the held corpse frame matters most);
- [ ] nothing important is cut off at the canvas edge.

`python3 lib/metrics.py --arm final_<unit> --root final_<unit>` prints a summary per animation and writes every number
to `final_<unit>/metrics.json` (`jitter`, for idle and flinch, is only in that file). Only `nonrigid`, `jitter` and
`boil` are palette-independent; the gates, `drift_dE`, `overlap` and `arc` look for the swordsman's colours, so ignore
them for other units (the gates are heuristics even for the swordsman).

**Commit** `units/<unit>.json`, `final_<unit>/` (frames, manifests, sheets, `unit_poses.json`, `metrics.json`, the
sequence and vignette files and the preview stills) and `final_<unit>_nofx/` (frames, manifests, sheets,
`unit_poses.json`). `.gitignore` already leaves out `work/` and the per-animation preview GIFs.

## Walk cycle (experimental)

`lib/walk.py` applies the same method to a 6-frame walk, toward the unit's facing (rule 1):
```bash
python3 lib/walk.py --unit units/<unit>.json --out final_<unit> --check-guides     # walk guides, free
python3 lib/walk.py --unit units/<unit>.json --out final_<unit>                    # 1 call, about $0.08; after recipe.py
                                                                                   # (it needs final_<unit>/idle/)
python3 lib/walk.py --unit units/<unit>.json --out final_<unit> --rebuild --pick 2 # re-cut with a variant, free
```
The poses come from a planted-foot walk rig on the unit's frame-0 skeleton: each foot travels along the facing's ground
diagonal, plants for half the cycle and swings with a lift for the other half; each leg is solved in a small 3D ground
frame, so a leg pointing into the scene stays straight instead of bending. The model draws the six frames on one
guided sheet, which is sliced, de-fringed and slid onto the guides like the strike. It writes `final_<unit>/walk/`
(110 ms frames, looping; the manifest adds `ground_speed_px_per_s` and `ground_direction`, so the engine moves the unit at
the speed the stride implies, 54.5 px/s on screen), `sheet_walk.png`, `preview/walk_strip3x.png` and
`walk_clip.{gif,mp4}`: the unit walking two tiles along its facing, turning (mirrored) and walking two tiles down the
other diagonal, then idling. Pick the variant by eye in `work/final_<unit>/variants_walk.png`, and compare figure
heights with the sprite: one variant's height bounced 9 px between frames.

Tried once, on the swordsman (`final_swordsman/walk/`, variant 2), and not judged. Its frames are 2–6 px taller than the
idle, a small pop when he starts or stops, and two pairs of frames (2–3, 5–0) are near-twins, a slight hold at each
footfall.

## Combat presentation and spell effects (spike)

On 31 October 2026 a spike tried ways of staging an attack, and of drawing its effects, next to these sprites: the
archmage (`tools/m7/roster/units/unit_archmage.png` from the repository root) casting a fire spell at the skeleton,
with three ways of delivering the spell and five ways of drawing the particles, all on one shared timeline. It was not
judged blind: the owner watched it, and an agent compared stills. Treat it as a direction, not a tested method. Every
variant plays side by side in `fx_spike/wizard_cast_spike.html`, which is self-contained: open it in a browser. It
also has synthesized sound.

**Impact-only staging, the default for most attacks.** No travelling projectile and no walk to the target: the attacker
plays its action, and at its `hit` event the effect appears on the defender, who plays its flinch (Darkest Dungeon's
staging). The spike compared it with a fireball that crosses the gap in 0.35 s (dead time in a turn-based fight) and
one that crosses it in 0.1 s (the eye sees only a streak and a flash). Impact-only puts all of the effect where the
eye already is, and it needs nothing this recipe does not make: the strike's `hit` event is when the defender reacts.
What carried the hit, in every variant, more than any number of particles:
- **hit-stop:** the whole scene frozen for about 70 ms on the hit;
- **a white flash** on the defender for about 6 frames, counting the hit-stop (the flinch's frame 0);
- **screen shake** of 2 px, dying away over 0.2 s;
- **a lunge:** attacker and defender each slide about 10 px toward the other for the action, then back;
- **a hit pose** for the defender. One image-model edit of the skeleton's static sprite gave a usable recoil. Write the
  direction from where the sprite looks ("thrown back, away from where it looks"), not screen left or right: the
  spike's first prompt said "to the right" and the model drew the recoil the other way round (rule 1's problem again).
- **a camera punch-in, only in whole-pixel steps:** one sprite pixel goes from K to K+1 screen pixels, so 3× → 4× is a
  1.33× zoom and 4× → 5× is 1.25×. At 2× the only step is 1.5×, which pushed the defender off screen. A smooth zoom
  resamples the pixel art unevenly. In the 3D map the camera can zoom freely, but the sprite cards then resample too;
  untested there.

**Effects: matter on the pixel grid, light off it.**
- **Things** (sparks, embers, smoke, debris, a fireball's body, a fire pillar) are pixel art at the sprite's pixel size
  and palette: effect sprites for the big shapes, and small pixel stamps for particles (3–9 px, a few frames each,
  shaded like the sprites). That means twinkling stars, two-tone embers, and shaded smoke puffs that break up in an
  ordered dither instead of fading by alpha.
- **Light** (a charged staff's glow, the cast flash, fire lighting the ground and the target) is smooth, additive and at
  full resolution, kept soft and under the pixel detail. In the HD-2D map that would be emission into the existing glow
  and bloom passes (`crates/ffh-play/assets/app/r3d/pipeline.js`, `r3d/hd2d/passes.js`); untested there.
- **The big shapes do the work.** A fireball, an explosion and a fire pillar from `gpt-image-2.5-sunburst` were the
  best-looking elements of every variant. Each took one call at 1024×1024 asking for "chunky square pixels on a coarse
  grid, limited palette, no anti-aliasing, no soft glow or bloom", on "a flat solid pure black background", then was
  shrunk to the sprite's pixel size and keyed on black. Particles are the secondary motion around them. The model
  refuses `background: transparent`, and without "no soft glow" it paints a haze around the effect.
- **What failed:** screen-resolution particles (soft sparks and smoke moving by sub-pixels) look pasted in from another
  game and turn to white haze on bright ground. One-pixel particles on the grid are consistent but read as noise.
  Smooth particles snapped to a palette with a Bayer dither are a workable fallback, but they break thin shapes (a shock
  ring) into dotted lines, and moving glows crawl through the dither, which is fixed to the screen.
- `final_<unit>/` keeps its baked flash, spark and smear. For the HD-2D map use `final_<unit>_nofx/` and draw the
  effects in the engine as above.

**A caster's cast without poses.** The archmage's cast came from one `gpt-image-2.5-sunburst` edit call at 1536×1024.
The reference was the sprite at 6× on magenta, and the prompt asked for "a horizontal sprite sheet animation strip ...
exactly 4 frames": wind-up pulling the staff back, charging with it overhead, thrusting it toward the facing,
follow-through. Both tries kept the scale and the costume across the frames. One of the two swapped the staff into
the other hand in frame 2. One call per pose instead gave good poses, each at a different scale. The frames were cut
from the strip at the gaps, scaled by the height of the hair and beard, and snapped to a 48-colour palette from the
sprite.
They never went through this recipe's canvas, anchor, slicer or checks. It is a starting point for the caster poses in
"Known limits", close to the sprint's "sheet, no pose guides" arm (7.60 in the strike, 3.80 in the idle), not a
replacement for the recipe.

## Impact cards and key poses (the battle screen's snap)

The owner's direction (5 November 2026, on the catapult): **an action is key frames, not motion.** The struck unit
holds **one** flinch frame and the blow is **one** still image of the projectile or effect, both held for a beat, as in
Darkest Dungeon. A smooth flinch or attack animation played through reads as too sudden; the held frame is what reads.
The catapult's rubble was the first: the owner approved it from a GIF prototype ("Love it") and asked for the method to
be replicated for other siege engines, ranged units and spells. Here is how.

**What plays** (`crates/ffh-play/assets/app/battle_snap.js`; the watch screen's snap, docs/HUMAN.md):
1. Idle, then a cut with no wind-up. The attacker snaps to its attack frame. A melee striker dashes in over 70 ms, with
   afterimages, to stand in front of its target on the target's own lane; a siege engine lunges 10 px toward the target
   and creeps 5 px on; a shooter or a caster stays on its cell (ranged actions and heals keep a 20 ms still lead).
2. On the contact frame the target snaps to its hit frame and everything staged freezes for a hit-stop (130 ms on a
   crit, 110 on a kill, else 60 to 110 by the share of the target's HP the blow took, x0.8 for a plain ranged hit; none
   on a miss or a heal), under a four-point star at the contact, the struck in a full white flash. On crits and kills
   its first 80 ms are an impact frame (the field under a flat dark, a burst of wedges, the attacker a solid ink
   silhouette, the struck solid white ones).
3. The **impact card** arrives over the target: it starts 150 px back along the line of the blow, 70 px up and 30%
   larger, with three fading ghosts behind it. Its approach decays as `exp(-t / 55 ms)`: it covers most of the way in
   two frames, then all but stops ("arrives very suddenly and then slows down to show itself").
4. The release, then the hold: the struck are knocked along the blow (5 to 19 px by the blow), the sparks start and the
   shake runs along the blow's line (at most 10 px). Nothing changes frame. The card settles 4 px a second; its dust
   layer keeps billowing (90% to 110%); the pair creep a few pixels. A bombard holds 0.76 s plus its stop (a crit or a
   kill longer, as for every action). On a melee crit or kill the pair is drawn at 2x from the contact frame to the
   end of the hold (a cut in, a cut out): a key pose is seen at twice its size there, so it has to hold up.
5. A quarter-second return: the card fades and the pair ease back to their idles. On a dodge the card lands where the
   target stood and the target cuts to a separate dodge drawing. It holds that silhouette until the
   return. The direction and offset leave room for the panels. Reduced motion omits the trail.

The battle screen sets the attacker's line on the left facing right and the defender's on the right facing left, so
rule 1 holds for both sides there: every unit strikes toward the side it looks, and that is where its target stands.

**A splash is bigger** (the owner's call, on the first in-game catapult): when the blow strikes several units, the card
is drawn at 2× (or 3× when the group spreads wider than 150 px), in the middle of the units it strikes, and none of them
gets its own flare or sparks. Steps are whole multiples so the pixel art stays even. Draw a card at the 1× size;
don't make separate splash art.

**The alternative staging, for spells:** the brief allows "a very abrupt animation with very little wind-up" in place
of a travelling card: a pillar of flame or an explosion that is simply there on the contact frame. That is the same
card with `ARRIVE`, `RISE` and `GROW` at 0 (it appears in place). Add a per-card option to `CARD` when the first such
card is made.

**The pieces**, each a PNG at the sprites' pixel size (1 art pixel = 1 screen pixel on the battle stage):

| Piece | File | What it is |
|---|---|---|
| key pose `attack` | `crates/ffh-play/assets/app/pose/<unit>_attack.png` | the figure's usual action, such as the catapult's arm thrown with its bucket empty |
| other actions | `crates/ffh-play/assets/app/pose/<unit>_<pose>.png` | an alternate action for this figure, or its weapon-specific shot |
| key pose `hit` | `crates/ffh-play/assets/app/pose/<unit>_hit.png` | the deepest point of its recoil |
| key pose `dodge` | `crates/ffh-play/assets/app/pose/<unit>_dodge.png` | a sidestep, crouch or deflection, including units with strips |
| impact card | `crates/ffh-play/assets/app/fx/<card>_back.png`, `<card>_front.png` | the blow where it lands, in two layers on one canvas: `back` behind the target (dust, smoke, the glow of a fire), `front` over it (the stones, the flames' body). The card stands on its bottom centre, which lands 2 px below the target's feet. |

`<unit>` is the M7 sprite's short name (`unit_catapult` → `catapult`). A unit with the full anim-sprint strips
(`app/anim`) already holds one frame of each: its strike strip's blow (frame 4) and its flinch's recoil (frame 1), so it
needs a dodge and any additional actions. Other formation fighters also use stills for their
usual attack and recoil. Each new pose faces the same way as
its standing sprite. Start with a 160×128 frame. Allow extra width or height for large figures
and extended weapons. Keep the width even and anchor the feet two pixels above the bottom
centre at (width / 2, height − 2). Basium’s
sword and wings use 208×128 for the strike, 176×128 for the recoil and 192×128 for the dodge.
Review all poses beside the standing unit on a flat background. Run
`python anim-sprint/lib/pose_batch.py install --from <folder>` from the repository root to install
finished PNGs and refresh `app/key_poses.js`. The folder can also be empty for an index refresh.

The formation roster on 19 December 2026 has 328 fighters across the base units and cards. All have a
separate dodge and either two held poses or the strike and flinch strips. The roster test reads the
data files and resolves the art as a battle does. Ships outside formation combat use their own rules.
For portraits the plan and report crop the standing sprite. Check its small chip as well as its
large reserve card. If the automatic crop finds a weapon, rider’s mount or plume first, add the
sprite’s short name to `PORTRAIT_FRAMES` in `battle_stage.js` with `[centerX, centerY, width]` in
the original sprite’s pixels, before the figure is flipped. The crop is shared across dyes.

Keep the same body, costume, colours, mount and facing in each pose.
Recruit keys end in `_untrained`. A seal shows the primary on bodies with one outfit.

The replay picks the action from the resolved event. In `battle_snap.js`, `rolesOf` keeps the
actor's action even if it also receives its own Ward or heal. `poseOf` first looks for a shot
named for its projectile (such as `hawk` on a shared recon recruit), then the action below,
then the usual strike strip or `attack`. Keep the drawing through the hit and the return.

| Logged action | Pose slot | Readable cue |
|---|---|---|
| Charge | `charge` | Mount at full stretch, weapon lowered for the pass |
| Strike or Stab | `melee` | Close swing or thrust, also used for a grounded charge |
| Shoot or DefStrike | `shoot` | Bow, crossbow, gun, thrown weapon or natural shot from the unit's own cell |
| Spell, including a charm or hex | `cast` | Raise the forward hand toward the orb, about 43 px ahead and 60 px above the feet |
| Heal | `heal` | Blessing or medical aid. Passive Recovery keeps the recipient's glow |
| Bombard | `bombard` | Siege weapon releasing its shot |

Only draw slots the figure needs. For example, a Horse Archer recruit uses `attack` for its
bow and adds `charge`, `melee` and `cast`. Check all rows and units that share the figure,
including taught spells and Chaos mutations. A new action suffix must be a single word so
the installer can split it from the unit name.

The tier shield stays by the leading foot in battle, clear of the next lane’s HP bar. Mark exposed
weapon metal in `app/pose_weapons.js` using each pose’s own pixel coordinates. For `idle`, use
the standing sprite and allow for the two-pixel rise of the upper body. The client translates
these rectangles into each frame of the map atlas and the battle strip. Leave out hidden weapons.
Check mithril on both sides of the field, especially around pale hair, wings and mounts. Update
the matching `PORTRAIT_FRAMES` entry when a new silhouette moves the face.

Movement, damage, evasion and the choice of target all come from the log. The drawings do not roll
another combat result.

**Making them** (`lib/impact_cards.py`):
- **Key poses:** take the frame from the unit's anim-sprint set when it has one, even an unshipped one (the catapult's
  came from `final_catapult/strike/frame_04.png` and `final_catapult/flinch/frame_01.png` on the `anim-all` branch):
  `python lib/impact_cards.py pose <frame.png> ../crates/ffh-play/assets/app/pose/<unit>_attack.png`. Fix what the held
  frame says that the motion hid. The catapult's strike frames still carried the stone after the throw, so
  `--empty-bucket` paints the bucket empty. Without a set, one image-model edit of the static sprite gives a usable
  recoil (see "Combat presentation and spell effects" above: word the direction from where the sprite looks). Rule 1
  holds: the attack goes toward the side the sprite looks.
- **Every unit at once: sprite sheets on the OpenAI model** (5 November 2026, the owner's experiment; `lib/pose_sheet.py`,
  the all-units batch). One call to `gpt-image-2.6-sunburst` (medium, 1536x1024, one image) takes a template of
  8 units, each as [its real sprite standing | empty | empty] in a 6x4 grid of 256 cells on magenta, and the per-unit
  attack and hit descriptions; it fills all 16 cells. $0.067 and about 45 s a call: about $0.004 a pose, and the
  whole roster (353 units) in 45 calls, four at a time. On the same 8 units it matched or beat the local model's
  per-pose calls (closer to each sprite's colours and detail; the local one bent two of them oddly) at 1/12 of the
  wall time; its hit poses are a little milder. It answers with real transparency and a haze of faint magenta
  (`cut` takes alpha below half as background), draws the figures somewhat larger than the template (`finish` sizes
  them by area) and sometimes runs a figure past its cell or draws a seam between cells (`cut` drops small pieces at
  a cell's rim). The per-unit descriptions (`pose_prompts/chunk_*.prompts.json`) were written by agents from the
  anim-all roster's descriptions (weapon, facing), under `pose_prompts/RULES.md`: the strike toward
  the facing, the unit's own items only, unconventional attacks where the unit and what it carries allow (about 45%).
  This is the default for bulk key poses; use the local per-pose calls (below) for one unit or a reroll.
- **A whole new pose by prompt alone** (the scout's first attack, 5 November 2026, since replaced; `lib/prompt_pose.py`): the sprite at 4x on
  magenta as the only reference to the local Klein model with the pose LoRA, no mannequin and no init, and a prompt
  naming the pose. On the scout, every one of six tries (two thrusts, two slashes, a spyglass bash) took its pose, kept
  the face, hood and outfit, and read well once shrunk; the guided version (a painted arm, below) kept the body exact
  but stood upright, less dynamic. Fix in post: the model draws the figure 10-15% too large and floats its feet up
  (`finish` rescales and grounds it), it may lengthen a weapon (the slashes swung longswords), and a tip can run off
  the 160×128 canvas. For a full-body action pose, try this first; for a change to one limb, the redrawn limb keeps
  more of the sprite's own pixels.
- **Poses drawn in code** (22 December 2026; `lib/drawn_poses.py`): the ranger's launch and the scout's lunge and hit
  replace three frames from the local model, which the owner asked to have redrawn without it. Start from the unit's
  own frames: cut away what the pose changes, bend the body by whole-pixel shears (nothing is blended), and paint new
  limbs as rounded tubes in the sprite's own tones, lit from the upper left, with its outline. For a recoil, take the
  leading foot off the ground: a body only leaning back reads as a wave.
- **Impact cards:** draw them as pixel art, not as particles ("matter on the pixel grid", above). The rubble is
  code-drawn: angular stones with flat faces lit from the upper left, a 1 px dark outline, a crack each; ochre dust in
  four tones, posterized, roughened by value noise and edged with an ordered dither; a few dark flecks thrown up.
  `python lib/impact_cards.py rubble ../crates/ffh-play/assets/app/fx`. Make the card about the size of the target
  (the rubble is 100×92; its stones cover the lower body and the head shows above). A fire pillar or an explosion can
  instead come from one image-model call, as the spike's did, shrunk to this pixel size and keyed. Put the card in
  front of the target where it covers it and behind where it frames it.
- **Image-model cards** (9 December 2026; `lib/gemini_cards.py`): the five spell cards (fire, frost, lightning,
  death, holy) and the arrows, javelins and cannon shot came from Nano Banana 3, one call each, with the rubble over a
  knight at 6x as the only reference image (`spellfx/gemini/ref_rubble.png`) and a prompt naming its pixel size and
  shading: every one of 16 trial calls matched the sprites' grid and outline well enough to ship, at about $0.06 and
  15 s a call. It answers with real transparency. `cut` samples the raw at its block centres (a box shrink smears the
  model's coarse pixels) down to about the target's size (100 px across, 128 tall for the pillars) and splits a card
  with smoke into two layers by colour (grey mid-tones behind the target, the fire and the ball in front). The kept
  raws are committed as palette PNGs, so the cut is reproducible. What to watch: arrows read as clutter at six shafts
  (three ship), and a card as big as the target hides it (the miasma, drawn smaller, at 84 px).
- **What failed in the prototype:** the first dust was round blobs and read as a teddy bear's head. Plumes (blobs
  stretched upward, with noise on the edge) read as dust. Stones shrunk below about 80% of the drawing lose their
  outlines: draw them at the size they show.

**Wiring them in** (two tables):
- `KEY_POSES` in `app/key_poses.js` (written by `lib/pose_batch.py install`, from the files in `app/pose`): which
  units have which pose. A unit with only one of the two poses falls back to a lean for the other. A pose larger than
  160x128 (a big unit) is drawn with its feet at its own bottom centre, 2 px up.
- `IMPACT_CARDS` in `app/battle_snap.js`: by staged action kind, `{ Bombard: "rubble" }`: a bombard without a card of
  its unit's lands as the rubble. Spells are keyed by their look instead (`app/battle_spellfx.js` `FX`: fire, frost,
  lightning, death, holy, nature, water, arcane, starfall): `app/fx/spell_<look>_back.png`, `_front.png` (the card,
  which appears in place on each unit struck, no flight) and `_proj.png` (the projectile, drawn facing right), listed
  in `SPELL_CARDS` (the cards) and `SPELL_PROJS` (the projectiles) in `app/battle_stage.js`. A look without them is drawn (its flight and impact marks). Add the card's name to `IMPACT_CARDS` in
  `battle_stage.js` as well (the list of files it loads).
- `UNIT_CARDS` in `app/battle_stage.js` keeps the battering ram on its cell when it strikes.
  Its head drives into the target. A spell always uses its own effects.
- `RANGED_CARDS` gives each unit its usual shot or bombard. `shotOf` matches the projectile
  to the primary's equipment. A Ranger recruit launches its hawk when shooting and wields a
  blade when striking. A Witch Hunter fires a quarrel and a recon Abductor throws a hook. A
  mounted shot leaves the rider on its cell. A charge takes the rider across the field.
- `MISSILES` lists single-layer shots. Each needs `app/fx/<name>_front.png`. On a hit the
  impact follows the recoil. On a miss it stays at the old position. `impactsAt` places
  a volley over each target and centres a blast over the group.
- `DIRECTED_CARDS` in `app/battle_snap.js` lists shots drawn toward the right. The javelin is drawn
  toward the left. Both orientations mirror for a shot from the opposite side. Rubble has no direction.
- `crates/ffh-play/build.rs` embeds `app/pose` and `app/fx` (the server and the static site); new files there need
  nothing else. The timings live in `planOf` (the hold by kind) and `CARD` (the arrival).

**History of the key frames** (from the plan of 5 November 2026). Unlisted future units still have
the sprite lean and a streak as a fallback.

1. ~~*Impact cards for the spells*~~: done for nine looks (9 December 2026; `lib/gemini_cards.py`): fire (a fire
   burst), frost (ice shards in a snow burst), lightning (a bolt striking down), death (a sickly miasma with a skull's
   shape in it), holy (a pillar of light), nature (thorny vines bursting up), water (a crashing wave), arcane (a violet
   star in a ring of runes; the magic bolt's look) and starfall (a falling star), keyed by the spell's look, not its
   name. The other looks (body, chaos, earth and so on: charms and hexes for now) have none.
2. ~~*The ranger's hawk*~~: done (5 November 2026, now in `RANGED_CARDS` above). The ranger, hunter and beastmaster all
   have hit and dodge poses.
   The scout has an attack pose too (a sword lunge).
3. ~~*Shots*~~: done (9 December 2026; `RANGED_CARDS`): arrows, javelins, sling stones (the slingers, the fawn) and
   a musket ball's flash and smoke (the arquebus, Teutorix).
4. ~~*The other siege cards*~~: done (9 December 2026): the cannons' shot and the battering ram's blow (its iron-capped
   head driving in from the left, splinters, stone and dust; a first try with white shock arcs read as tusks). The catapult and the trebuchet keep the rubble.
5. ~~*Key poses (`attack`, `hit`) for every unit*~~: done (5 November 2026): all 353 land units without strips, by
   sprite sheets (`lib/pose_sheet.py`, above), reviewed by eye at small scale; `app/key_poses.js` lists them. Still
   open: a closer pass for misses (redo a unit with `lib/prompt_pose.py` locally, or its sheet), and the ships.
6. *Heal:* a glow does it now; a card (a column of soft light on the healed) is optional.

Sources, cheapest first: a finished set's frames (`anim-all` has 60: the siege engines, elementals, ships,
the wolf, the horseman, the hawk and more; `pose` above); else one image-model edit per pose of the static
sprite, two per unit (the local Klein model with the pose LoRA through `lib/prompt_pose.py`; its `klein.py` is on the
`anim-all` branch only); cards are code-drawn
(`lib/impact_cards.py`) or one image-model call each.

**Checking one:** the pure parts (which pose and card an action takes) are tested in
`crates/ffh-play/assets/test/battle_snap.test.mjs`. For the look, render a GIF of the beat with the unit's frames and
the card over a plain ground strip, at 3× and 25 fps: the catapult's prototype took one short script per change, quick
enough to iterate with the owner from a phone. Then watch a battle with the unit in the game.

## Known limits

- **Canvas size.** The canvas is 160×128 with a safe region of x 16–143. A unit taller than about 110 px, or one with a
  long weapon, gets clipped: the ogre's club and Hyborem's greatsword are cut off at the top or the side in some frames.
  The recipe refuses sprites taller or wider than 128. A bigger canvas means changing `W`, `H`, `ANCHOR`, `SAFE_X` and
  `SPRITE_OFFSET` in `lib/animkit.py`; `canvas`, `anchor`, `sprite_offset` and every joint in `lib/poses_src.py` and
  `lib/poses_near_src.py`, then regenerating `poses.json` and `poses_near.json` (`lib/guides.py` reads the canvas size
  from `poses.json`); `REGION`, `GROUND_Y` and `SCALE` in `lib/sheet.py` (128 × 3 already fills a 384 px cell, so the
  cell size from `default_geom` and the image size in `lib/gen.py` `CONTRACT` change too);
  the guide-weapon clamp (x 18–142, y 3–125) in `recipe.retarget`; the cell sizes in `recipe.review_sheet`; and the
  scene sizes in `lib/preview.py`. That is untested. The sideways slide (step 3) can push a long weapon further past
  the edge, as with Hyborem's greatsword and the ogre's club on the hit frames.
- **Purple or magenta art** (Sheaim, liches, infernal fire). The model's background is magenta and is keyed out. The
  de-fringe step turns itself off when 1% or more of the sprite's opaque pixels are purple (the lich and the Sheaim
  mage), but keying can still eat purple art. The magenta key is assumed by the prompt, the template background
  (`sheet.make_template`) and `sheet.slice_sheet`; another key colour is not supported yet.
- **Body plans.** The poses are a biped swinging a one-handed melee weapon. Archers and casters (the elf archer, the
  lich, the Sheaim mage, the priest) have no poses yet. A shot or a cast needs a new pose file in the `poses.json`
  schema, written for the set that `--show-beats` names for the unit (the recipe mirrors it as needed), pointed to by
  the unit file's `poses_from`, with all 16 beat texts overridden and the shot or cast aimed toward the facing (rule 1).
  Do not edit `lib/poses_src.py`, `lib/poses_near_src.py` or `lib/beats.py` for this: every melee unit uses them. This
  is untested; if you were not asked to build it, say so rather than animating a caster with the sword swing. A spike
  drew one caster's cast with a single unguided image call instead ("Combat presentation and spell effects"); it has not
  been through this recipe. Mounted units, animals and ships are untested.
- **Facing.** Lower-left and lower-right only (see the engine contract).
- **The near set** (`poses_near.json`: lower-right with the weapon in the near hand, or mirrored) was written after the
  sprint for the strike-direction rule and has not been through a bake-off like the far set; it has been judged only as
  guides and in the post-rule checks. Its weakest point is the turn into the strike: the far arm swings the shield
  behind the back on the 50 ms swing frame, and judges in both checks read that as the shield vanishing and reappearing
  behind him or swapping arms, and one judge per round as the figure turning round and slashing behind himself (while
  the direction judges all read the strike as lower-right). Keeping the shield on the far side of the body through
  frames 3–5 is the obvious change (in `lib/poses_near_src.py`); it is untested.
- **Remaining model defects.** Even the best variants carry small smudges, a corpse a little flatter than the isometric
  axis, and occasionally a death bounce that is too big. The pick in step 3 is the control.
- **Model choice.** `gpt-image-2.5-sunburst` at medium quality, 1536×1024, two variants per call (`lib/gen.py`
  `CONTRACT`). In calibration gpt-image-2.5-flare redrew the reference cell and gpt-image-2 rescaled everything by 19%.
  High quality was only marginally crisper, at twice the price.

## Changing the method

If you improve the recipe, re-test it before relying on it. Run the old and the new version on the same unit, then have
judges compare them blind: letters instead of names, a frame-ordering test, and scores for motion, consistency, style
and appeal (`lib/judging.py`; `JUDGE_BRIEF.md` is the sprint's brief, which says the swordsman faces lower-left, so
rewrite its first paragraph with the unit's real facing first; `judging/post_rule/make_packets.py` builds the blind
packets used after the sprint). Agents judging stills are a useful filter. A person watching the motion is the real
test.

## Why this method (evidence)

The October 2026 sprint ran seven methods on the swordsman under one beat sheet (`arms/*/`). Three judge agents scored
every animation blind; this recipe's first build was entered as an unnamed letter.

| Round 1, weighted score /10 | idle | strike | flinch | death |
|---|---|---|---|---|
| this recipe (first build) | 7.80 | 6.65 | 7.37 | 7.28 |
| sheet, no pose guides | 3.80 | 7.60 | 6.18 | 7.03 |
| model repaints rig frames | 5.78 | 7.35 | 7.20 | 7.18 |
| sheet with pose blockouts | 4.13 | 7.17 | 6.02 | 7.00 |
| keys, then in-betweens | – | 7.20 | – | 7.62 |
| chained per-frame calls | – | 6.63 | – | – |
| cut-out rig + mesh warp | 8.07 | 4.95 | 5.20 | 3.97 |
| whole-sprite tween (the stiff look) | 6.28 | 4.58 | 5.03 | 3.62 |

In round 1 the first build led only the flinch. After three fixes that cost no new image calls (picking the better
strike variant, sharpened warps, de-fringing), fresh blind judges compared it with its first build and the two best
other methods per animation, and gave it the top mean score in all four: 7.90 / 7.68 / 7.62 / 7.85. Only the death was
ranked first by every judge, and the idle and strike leads (0.2 and 0.3) are too small to call.

- Report, with every animation playable: https://claude.ai/artifact/3eWLaH1v9PHpu6G6FGKExb
- Data: `judging/` (scores, judges' JSON and keys), `spend.jsonl`, and the method arms' `notes.md` (the A0 control has
  only its script, `arms/A0/make_a0.py`).

### After the sprint

- **Rule 1** (the strike goes where the sprite looks) was added after the sprint. Sprites that look lower-right with
  the weapon in the near hand needed a second pose set (`poses_near.json`): three agents each designed one, three blind
  judges scored the rendered guides, and the winner (mean 7.83 of 10 in strike, flinch and death; the others 7.33 and
  5.33 in the strike) was refined from the judges' notes (`judging/near_set/panel.json`).
- **A cold test** of this guide on the ogre, by an agent that read nothing else, found four gaps that are now fixed in
  the recipe: a weapon carried differently from the swordsman's (a club on the shoulder) swung the wrong way, other units
  did not breathe in the idle, the model's sideways placement made the ogre hop backwards while striking, and purple
  specks survived inside the figure.
- **Blind verification, round A** (`judging/post_rule/round_a.json`): three judges read where each set's sprite looks and
  where it strikes, under neutral letters. They read Hyborem as looking lower-left, against this guide's first call of
  lower-right, so his first post-rule set struck the wrong way. The round also exposed a prompt bug (the per-cell facing
  sentence was sent unformatted) and gaps in this guide found by a second cold run (on the worker, up to step 1e). The
  bug and the guide gaps are fixed (the axeman and Maros have since tried a two-handed unit), and the three worked examples were
  made again.
- **Blind verification, round B** (`judging/post_rule/round_b.json`), on the regenerated sets: every new set strikes
  where its sprite looks (3 of 3 judges each), and the sprint's swordsman set fails again (3 of 3). Old set → new set,
  weighted scores, idle / strike / flinch / death (gaps under about 0.5 are within judge noise):

  | Unit (old set) | Old | New |
  |---|---|---|
  | ogre (the cold-test agent's set) | 5.25 / 6.83 / 6.10 / 6.38 | 7.23 / 5.92 / 7.27 / 6.93 |
  | swordsman (the sprint's judged set) | 7.17 / 6.03 / 6.52 / 6.52 | 7.17 / 6.28 / 7.30 / 7.13 |
  | Hyborem (`final_hyborem_v1/`) | 5.70 / 6.60 / 6.97 / 6.98 | 7.33 / 7.73 / 7.33 / 5.63 |

  The two clear losses, the ogre's strike and Hyborem's death, were frames floating 21–22 px above the ground: the
  slicer only snapped up to 20 px and left them, and the pick by eye missed them. It now snaps up to 40 px and the
  variant sheets label any float; both sets were re-cut from the same picks, so every redrawn frame now stands on the
  sprite's ground row (Hyborem's on his own feet row, 2 px above the others, because his PNG has 4 empty rows under the
  feet), but the re-cut sets were not judged again. The swordsman's idle is unchanged because both sets use the same
  warp of his sprite.

## Worked examples

- `units/swordsman.json` → `final_swordsman/`: looks lower-right, sword in the near hand, shield; near set, colour
  guides.
- `units/ogre.json` → `final_ogre/`: looks lower-left, a long club resting on the shoulder, no shield; far set
  retargeted, beat texts reworded (club for the sword).
- `units/hyborem.json` → `final_hyborem/`: looks lower-left, a long greatsword, no shield; far set retargeted, beat texts
  reworded (fist and cape for the shield).
- Sprint sets, kept only to reproduce the sprint (`"legacy": true`): `units/swordsman_judged.json` → `final/` breaks rule
  1 (its `facing` is the direction that set strikes, not where he looks; `final/`'s manifests predate the `facing`
  field); `units/hyborem_v1.json` → `final_hyborem_v1/` keeps the rule but has the sprint's processing (no idle breath,
  no sideways snap).
