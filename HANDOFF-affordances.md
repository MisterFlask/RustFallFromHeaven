# Handoff: affordances branch (delete this file before merging)

Reports of the four builders: what was built, decisions, screenshot steps, gaps. Their own scripts and PNGs did not travel.


## Remaining work

The owner approved these changes with: "try these and screenshot for me the results before merging to master". So do NOT merge or push to master until the owner has seen the screenshots and said yes. This overrides the standing merge permission in CLAUDE.md. Work on branch `affordances`.

1. Review each of the four pieces for real bugs, one fresh reviewer per piece (only the authors have looked so far), and fix what is real. Check: the queue up button (pop_order then push_order with ctrl; the Abandon question for a ritual); Ctrl/Shift state stuck on blur or redraw; the ghost row matching what the click does; the battle plan disc hit only on its own tile; shared CSS, tips.js and keyword_view.js edits on other screens; every old mouse, keyboard, touch and controller gesture.
2. Run the gate on the final tree: cargo build --release and cargo test --release (or tools/agents/build-tree.sh --test), ffh data with 0 warnings, tools/web-check.sh, and once tools/r3d-huge.mjs --bin <built>/ffh-play (r3d/hud.js draws more per frame). None has completed on the final tree yet.
3. Screenshots in the real game, HD-2D map (?renderer=hd2d, &force3d=1 without a GPU), cropped, deviceScaleFactor 2: unit strip with the group outline and with Ctrl held; a path over several turns; an attack with the battle plan disc; squad board with a unit picked up; battle plan with Edit formation; build queue with the ghost while Shift is held; city build prompt; tech card hovered and with Shift held. tools/unit-card-shots.mjs shows the pattern. Look at each, fix what is wrong, send them all to the owner in chat.
4. Delete this file, push the branch, report results and gaps, and ask whether to merge.


---
# units

KEY: units. Both pieces are built and checked in the real game (HD-2D, GPU headless Chrome, real mouse and touch input). `node --check` is clean on units.js, map.js and r3d/hud.js. All 455 tests in `crates/ffh-play/assets/test` pass, with the other agents' edits present at that moment. I committed nothing and ran no cargo. All my servers and browsers are stopped.

## Built

**Piece 1, unit chips**
- The Ctrl-click, "Click/Tap: its card", "Open unit card" and "Click to select…" hint lines are gone from the chips, gallery tiles, force tiles, roster and flat-map unit rows. So are their constants and the unused hint parameters.
- `pickToggle` puts a "+" or "−" button in the lower left corner, above the HP bar (above the name on force tiles). A click runs the tile's own Ctrl-click handler.
- It shows on hover, on keyboard focus, and on every chip while Ctrl or Cmd is held. That state clears on key release and on window blur.
- It is on strip chips, gallery tiles, Military State force tiles, roster units and flat-map rows. It is not on touch, nor on the inspect-only member tiles, where Ctrl-click does nothing.
- Hovering or focusing a strip chip outlines in dashed gold every chip a plain click would select. The outline is suppressed while Ctrl is held.

**Piece 2, map**
- `drawPathDiscs` in r3d/hud.js draws a numbered disc at each turn's end, with the last one larger. The last is red with crossed swords for an attack and orange with swords for a war declaration. If arrival is later than this turn, a small turn number sits at its corner.
- A gold 3x3 grid disc sits left of the swords when the battle can be fought now. A click or tap opens the battle plan. The pointer becomes a hand, the disc lights up, and the label "Battle plan" is drawn under it.
- `MapView.planAt` hits on the target tile only, and the tile stays hovered while the pointer moves to the disc.
- The canvas uses the move, attack and invalid cursor sprites through `data-aim`.
- The tooltip's Move line ends with a drawn mouse, right button lit (accessible name "Right-click"). Touch and controller get no glyph. The turns, defenders, "once they can attack" and "on arrival" text is kept.

## Files touched
All under ``:
- `crates/ffh-play/assets/app/`: `units.js`, `map.js`, `r3d/hud.js`, `style.css`, `iso.css`
- `crates/ffh-play/assets/test/r3d-marks.test.mjs`: two new tests (disc contents and sizes, plan-disc hit test)
- `docs/HUMAN.md`

style.css, iso.css and HUMAN.md also hold other agents' edits.

## Decisions I made
- **Toggle markup:** it is a sibling button in a `span.unit-tile` wrapper, not nested in the chip. It has a short title, "Add to the selection" or "Take out of the selection".
- **Disc position:** on tiles with a city or units, the discs stand at the tile's front so the figures stay readable.
- **Zoomed out:** the pair shifts right so the plan disc stays on its tile. Below 40 px a tile there is no plan disc; Shift+right-click is unchanged.
- **Tooltip placement:** the tooltip now keeps clear of the discs. On a phone, if everything does not fit, it drops the Force/Threat reminder boxes for that preview, and then cuts the tooltip at the bottom.
- **No plan disc** while picking a target, laying waypoints, in the city screen, or with a controller (A cannot reach it).

## Screenshot recipes
Use page `?renderer=hd2d`. My scripts and PNGs are in `<scratch, not moved>/units/`. Run them with `bash run.sh X.mjs`; `lib.mjs` has the helpers.

1. **Plan disc, swords, mouse glyph** (`b.mjs`, `m.mjs`; `final-plan.png`, `b5-plan.png`)
   - `stage engagement`, then `ffh.units.select(st.units, {center: true})`.
   - Move the mouse to `ffh.mapView.screenOf(st.x, st.y)` and wait for `ffh.mapView.r3d.pathEnd.plan` ({x, y, r}; I used it directly as page coordinates).
   - Move there for the lit state; click to open the plan (body gets `battle-open`).
2. **Strip** (`h.mjs`, `b.mjs`; `h3-outline.png`)
   - Same stage. Hover `#unit-panel .iso-strip .unit-chip[data-unit="ID"]` for the outline and one toggle; hold Control for all toggles.
   - The toggle is `.unit-chip[data-unit="ID"] ~ .pick-toggle`. Gallery: the same under `.iso-gallery`.
   - `b1-hover.png` shows the final outline only if taken from the latest run of `b.mjs`, which it now is.
3. **Promotion badge beside the toggle, mixed + and −** (`h.mjs`; `h1-hero.png`, `h2-badge.png`): `stage heroes`, select `[st.caster]`, hold Control.
4. **Force tiles and roster** (`g.mjs`; `g3-after.png`, `g4-roster.png`): `stage muster`, select a group in the capital, hover `.command-group`. Then press "Roster…" and hover `.roster-member`.
5. **Multi-turn path** (`c.mjs`; `c-move_true_4_false_null.png`): `stage engagement`, select only `st.units[3]` (Horseman), hover the fogged tiles to the right.
6. **Phone** (`d.mjs`; `d1-touch.png`): 390x780 with `hasTouch`, same stage; tap the city, then tap the plan disc.

## Confirmed in the game state
- "+" and "−" change the selection in the strip, gallery, force tiles, roster and flat rows.
- Enter on a focused toggle works and does not end the turn. In the roster, Tab reaches the toggle.
- The plan disc opens the plan by mouse and by touch. Shift+right-click still opens it.
- A plain right-click, and a second tap on the swords disc, still attack.
- The plan disc lies on its own tile at the 56 and 168 px zooms; at 28 px there is none.

## Not done or not verified
- **War disc and later-turn attack number:** seen only with a faked overlay path (`e-war.png`), not in a real situation. The unit test covers the logic.
- **Controller:** not tried. The phone's "cut the tooltip" fallback was never triggered either.
- **Keyboard on the map screen:** main.js takes Tab outside dialogs, so Tab does not walk into the strip, as before. The roster is the keyboard route.
- **Flat (debug) map:** the row toggle works, but the art skin's button border makes it look larger. I saw it only partly and did not polish it. The flat and isometric maps have no plan disc.
- **Left as they were, outside my listed strings:** "Click: Squads… in the tile panel", the no-selection captions, and "within 3 plots" in the Force lines (it should say "tiles").
- **Coordinates in tooltips and the card title,** such as "(10, 5)", were already there and I left them.
- **On a small window** the large attack tooltip opens left and up. It can cover part of your own stack, and the Turn report button overlaps it (`final-plan.png`). I did not check whether that overlap predates my change.

---
# squads

PIECE 4, the squad board and the battle plan's "Edit formation", is built and works in the real game. Nothing is committed.

## What was built
**Squad board** (squads.js)
- The instruction lines, the hero workspace's paragraph and the hint line on board unit cards are gone.
- **At rest:** a movable unit has a grab cursor. On hover or focus it lifts and shows a six-dot grip. On touch the grip is always shown.
- **Picking up:** drag, click, tap, Enter/Space and a synthetic click (controller A) all lead to the same picked-up state.
  - Every legal cell lights gold, with one pip per action the unit has in that row, or a dash for none. Everything else dims.
  - New squad, Assign here, and Release companion / Separate heroes light only when legal.
  - A swappable member is lit, and shows the swap glyph under the pointer. A two-cell unit lights both cells of its footprint.
  - Esc puts the unit down and leaves the dialog open.
- **Legality** comes from a pure, exported function, `moveTargets`, which mirrors the core's `squad_move_plan`.
- **Off-row mark:** the red "!" is now a red triangle pointing to the better row. Its tooltip fact is kept and is also in the aria-label.
- **Screen readers:** a hidden live region says, for example, "Ceryth · Axeman picked up. 8 cells open."
- **Help topic:** bullets that only narrated gestures or marks were removed or reworded. The rules stay.

**Battle plan** (battle_plan.js)
- The footnote is now an "Edit formation" button (hotkey F) that opens the board over the plan. On close the plan re-reads its preview, with the same squad if it can still attack, otherwise with the engine's choice.
- The hero and army notes are unchanged.

## Files touched
All under :
- crates/ffh-play/assets/app/squads.js
- crates/ffh-play/assets/app/battle_plan.js
- crates/ffh-play/assets/app/style.css (the `.sq-*` and `.hero-workspace` rules only)
- crates/ffh-play/assets/app/hd2d.css (one max-height for the phone plan's bottom-left panel, whose names were clipped by the button)
- crates/ffh-play/assets/test/squads.test.mjs
- docs/HUMAN.md (the Squads… paragraph and the battle plan paragraph)
- docs/MUSTER.md (the Squads bullet)

docs/PLAY_DESIGN.md had no passage on this.

## Design decisions
- The unit's tooltip card hides when it is picked up, because it covered the cells.
- While one unit is held, clicking another unit that is not lit picks that one up instead.
- The promotion badge and the off-row arrow hide while a unit is picked up.
- Hero workspace card and cells now have square corners.
- "Edit formation" is not offered in controller mode. `scopeNow` in gamepad.js puts `#battle` ahead of dialogs, so a pad could not control a board opened over the plan. A pad player still edits squads from the Squads dialog, as before. To enable the button, make `scopeNow` prefer an open dialog, then drop `!padMode()` from `editable` in battle_plan.js.
- F exists because the battle overlay blocks Tab, so the button could not be reached by keyboard.

## Checks
- **Legality:** I compared `moveTargets` with the server's answer to `squad_move` for random moves, with 0 mismatches.

| Stage | Tries |
|---|---|
| engagement | 499 |
| summons | 496 |
| muster | 129 |
| heroes | 127 |
| ritual-civ:CIVILIZATION_AMURITES | 125 |

- **Driven in GPU headless Chrome on HD-2D**, checking the resulting squads each time:
  - Mouse: drag to a cell, click-to-place, New squad, dragging onto Assign here, and a large unit's drop.
  - Other input: Release and New squad by Enter, tap-to-place at phone size, and synthetic click.
  - Edit formation: by mouse (the plan showed the new formation), by F, by tap in the phone layout (it opened the board), and with the edited squad emptied (the plan fell back to another squad).
- **Tests:** the full client suite passed 455 of 455. After that I made only CSS and comment edits, then re-ran the squads, battle, engagements and promotions tests: 56 of 56.

## Staging the screenshots
My scripts and PNGs are in <scratch, not moved>/squads/. Run `. ./env.sh`, then `node runN.mjs`. lib.mjs stages the save, serves it and opens `?renderer=hd2d`.

Open the board with `ffh.units.select([ids]); ffh.units.openSquads()` and crop `.modal[data-tag=squads]`.

| State | Stage | Steps and selectors | Script, PNG |
|---|---|---|---|
| Picked up, swaps lit | `engagement`, select `st.units` | click `.sq-unit[data-unit='78']` | run6, p7-picked.png |
| Off-row arrow | same | drag `.sq-unit` 0 to `.sq-cell[data-cell='6']` | run2, p5-after-drop.png |
| Large unit's footprint | `heroes`, select `st.wounded` | drag `.sq-unit.large:not(.ro)` to cell 8 of its own squad and hold | run5, l2-footprint.png |
| Hero workspace, recruit picked | `muster`, select `st.hero` | click `.sq-candidate` 0 | run3, h2-recruit.png (taken before the corners were squared) |
| Assign here lit | same | drag a candidate onto `.sq-attach` and hold | run3, h3-assign.png |
| Companion picked, swap glyph, Release lit | same | click a companion, hover `.sq-unit.target` | run3, h4-companion.png |
| Plan with the button | `engagement` | `import("/app/engagements.js")`, then `openPlan({units: st.units}, {x: st.x, y: st.y})`; button `#battle [data-k=formation]` | run2, p1-plan.png |
| Board over the plan | same | click the button | run2, p3-board-over-plan.png |
| Phone plan and phone board | `engagement` / `heroes`, 420x860 with touch | as above, by tap | p9-phone-plan.png (run7), t1-touch-picked.png (run4) |

## Not verified or left open
- Not seen in the game:
  - the button in the plan's other layout, "Attack with", used when an army is among the attackers (same `formationNote` code)
  - "Separate heroes"
  - the dash for a row with no actions
  - the downward off-row arrow
  - a physical controller or a real screen reader
- Reduced motion ran without problems, but I did not check the missing animation by eye.
- On touch, the promotion badge on a board unit is a tall oval covering much of the figure (t2-touch-rest.png). It appears to come from the general 40 px touch-button rule, not this change, so I left it.
- In units.js, the callback given to `setSquadUnitTip` still takes a `hint` argument that nothing passes now. It is harmless, and not my file.
- The Rust gate, tools/web-check.sh and tools/web-smoke.mjs were not run.

---
# build

PIECE 5 (key: build), the build list in the city screen and the build prompt: built and driven in the real game with mouse, keyboard, touch and an emulated controller. Nothing committed.

## What it does now
- **Removed:** the "Click: build now. Shift... Ctrl..." and "Click: empire order..." tooltip lines, and the "Click:/Tap:/A:" mode row with its state. Nothing imported `tapModes` any more, so I deleted the helper from dom.js, all `.tap-mode` CSS and the one exclusion in gamepad.js.
- **Each enabled build** is now `div.build-item` holding `button.build` and `button.build-add` ("+").
  - The body builds now. The "+" appends to the queue.
  - With a mouse, "+" shows on hover or focus. On touch and controller it is always there, as its own 40 px button beside the body.
  - Shift-click and Ctrl-click still work.
- **Ghost row:** pointing at or focusing a build shows a dashed gold row in the queue, with icon, name and turns, where the order would go. Holding Shift moves it to the end and lights the "+"; holding Ctrl moves it to the front.
- **No layout jump:** the row is reserved. Queue height measured the same with and without the ghost, for an empty, a one-order and a three-order queue.
- **↑ on later rows** puts that order first.
- **Governed city:** the ghost carries the "Empire order" tag and sits behind earlier empire orders. There is no "+" or "↑", because the engine ignores append there.
- **Build prompt:** a body click closes it, as before. "+" appends and leaves it open, as Shift-click did.

## What the engine really does (the ghost follows this; pure function `orderPlace` in citywork.js)
- A click removes the current item only if it has **no stored production**. Only then is it struck through. Otherwise the current item stays second.
- Clicking the unit already in training, with nothing stored, adds another at the **end**, so the ghost goes there.
- Muster and empire orders stay ahead of everything else.

## The ↑ button
- No single reorder command exists. It sends two existing ones: `pop_order`, then `push_order` with ctrl.
- Stored production belongs to the city per item, so it survives. I checked this in game: a Warrior with 2 stored was displaced, then moved back first, and still had 2.
- From reading the rules, the second command is refused only if the item could no longer be continued anyway. In that case the order would drop out of the queue with the server's reason in a toast.
- With a ritual in progress at the head, the existing Abandon question is still asked. Cancel changed nothing; Abandon reordered the queue and zeroed the ritual.

## Decisions beyond the brief
- **Sticky queue:** on desktop HD-2D the queue and category filter stay in view while the build list scrolls, otherwise the ghost would be off screen. The queue scrolls internally past 34vh.
- **Tooltips moved aside:** the unit card covered the ghost. Tips inside a `[data-tip-clear]` box now go to its left when they fit there (small edits in tips.js and keyword_view.js).
- **Refresh keeps your place:** after an order, the city panels keep their scroll position (before, they jumped to the top) and keyboard focus stays on the same build.
- **No ghost on touch:** a finger cannot hover, so the ghost and its reserved row are dropped. "Put first" on touch is "+" then "↑".

## Files
- **In `crates/ffh-play/assets/app`:** city.js, citywork.js, style.css, advisors.css (the HD-2D city CSS lives there).
- **Outside my list, small edits, same folder:** tips.js, keyword_view.js, dom.js, gamepad.js, hd2d.css (one selector), screens.js (the Keys help "Tap: …" row became "+, ↑").
- **Tests, docs, tools:** `assets/test/citywork.test.mjs` (3 new tests), `docs/HUMAN.md`, `tools/unit-card-shots.mjs` (old hint string removed).

## Checks
- `node --check` passes on my files. The full client suite, run on the shared worktree, gave 455 pass, 0 fail.
- Not run: cargo, `tools/web-check.sh`, `tools/unit-card-shots.mjs`. `tools/web-smoke.mjs` is not in this worktree.

## Taking the final screenshots
Scripts and PNGs are in `<scratch, not moved>/build/` (helpers in lib.mjs). Run with `FFH_CHROMIUM_CHANNEL=chrome FFH_ANGLE=vulkan`. Open a city with `(await import("/app/city.js")).openCity(id, { popup })`. Enabled builds: `.build-item:has(.build-add)`. Queue: `ol.queue`, `.queue-ghost.on`, `li.replaced`, `.put-first`.

| State | Stage and steps | PNG |
|---|---|---|
| Shift held, ghost at the end, "+" lit, ↑ buttons (best single shot) | `waypoints`, st.city; s.mjs | s2-shift.png |
| Body hover, current build kept because it has production | same script | s1-stored.png |
| Prompt, ghost on top, current struck through | `waypoints`, st.capital, popup; "+" on two builds, hover a third; `b.mjs prompt` | b2-prompt-replace.png |
| List scrolled, queue still in view | `b.mjs prompt` | b3-prompt-scrolled.png, b4-city-scrolled.png |
| Governed city, "Empire order" ghost | `governors`, st.capital; click one, hover another; `b.mjs gov` | c2-governed-two.png |
| Ritual at the head, and the Abandon question | `rituals-hurry`, st.capital; `b.mjs ritual` | d1-ritual.png, d2-ask.png |
| Touch, 412x860 | `waypoints`; `b.mjs touch` | e2-touch-queue.png |
| Controller, 860x412 | `waypoints`; p.mjs | p2-pad-add.png |

Retake these: b2 and c2 were caught while the HD-2D map was still compiling, so wait longer after load. a0 to a4 predate the tooltip and name-alignment fixes.

## Not done or not verified
- A muster queue is covered by unit tests only, not driven in game.
- In the dialog layout (phones, and a mouse window under about 1000 px) the queue is not sticky, so the ghost can scroll out of view.
- The flat and isometric skins got only the base CSS and I did not look at them.
- city.js still has older wording outside this piece: "1 on plots", "The city's own plot", and "Click: ..." lines on citizens and worked tiles.


---
# tech

PIECE 7 (tech tree) is built and checked in the real game with GPU headless Chrome and real mouse and touch input. Two gaps matter most: a controller cannot step from a card down onto its own strip, and the server's "Inspired: X (N turns)" line overstates research. Details are under "Not done / not verified".

## What was built
- **Removed:**
  - the legend's click and tap sentences
  - the tooltip's last line
  - the "Mode: Inspect/research | Add to queue" toggle and its state
  - the sidebar's "Click any unit, building, civic or ability…" line
  - the CSS for all of these
- **Structure:** each tech is now `div.tech-card` holding `button.tech` (same class and `data-tech` as before) and, beside it, `div.tech-acts`. No buttons are nested.
- **Strip:** it shows on hover, on keyboard or controller focus, and on the selected card.
  - `button.tech-now`: flask plus "6 turns", or "3 techs · 16 turns". It shows the count alone, or "Research" for one tech, when the first tech can't be researched yet.
  - `button.tech-add`: "+N", the real queue position counting any missing prerequisites it adds.
- **Shift held** lights the pointed card's +N gold.
- **Unchanged:** click, double-click, Shift-click, two taps, and dragging empty space to pan. As before, a drag that starts on a card does not pan.

## Files touched
- `app/empire.js`, `app/tech_inspector.js`
- The tree CSS in `app/style.css`, `hd2d.css`, `advisors.css`, plus one font-size line in `iso.css` (the pixel font overflowed the strip)
- `test/empire.test.mjs`
- `docs/HUMAN.md`, `docs/PLAY_DESIGN.md`

I did not edit `dom.js`; `tapModes` no longer has any importer.

## Design decisions
- **Queued tech:** no "−", because there is no remove-from-queue command. The right cell is an inert "Queued", so a double-click on +N cannot land on Research.
- **Turns and cost:** the strip covers the card's turns/cost line, so the tooltip now has a "1206 research" line. The tooltip stands beside the card instead of at the pointer, so it doesn't cover the strip.
- **Prerequisite chain:** `prereqChain` now follows the rules' own path choice (cheapest whole OR path). The old version could disagree with what the server queued.
- **Turn estimates (existing bug fixed):** the `techs` query's `rate` already includes the current tech's multiplier. The sidebar's estimate for locked techs therefore doubled when an Inspired tech was being researched. Both the sidebar and the strip now use the base rate, and "at N/t" in the sidebar is the rate for that tech.
- **No strip** on techs that are known, being researched, or belonging to (or needing a tech of) another state religion.
- **Zoom:** the strip is hidden below 65%. "Fit" gave 42% at 1440 px, so there is no strip there and the sidebar has both buttons.
- **"Choose research" popup:** its sidebar now also has "Add to queue"; before, it relied on the mode toggle.
- **Touch:** the strip is taller (36 px before zoom, about 29 px at 80%). A first tap that lands where the strip appears only selects the card.
- **Phone layout:** search, zoom and Details now share one row, since the toggle left a gap.
- After an order, keyboard focus returns to the card.

## Checks
- `node --check` passes on both JS files. `empire.test.mjs` passes 25/25 and `hd2d.test.mjs` 63/63.
- These orders were confirmed in the game's queue: flask, +N (including double-clicked), Shift-click, double-click, Enter on +N, taps, and both popup buttons.
- Dragging within or off the flask orders nothing.
- No strip text overflows at 80%, including the longest ("19 techs · 3158 turns"). The strip stays clear of the name at 100%, 80% and 65%.

## Screenshots
Use `stage inspiration`, page `?renderer=hd2d`, 1440x900, then press F6 and wait for more than 10 `button.tech`. Address a card as `.tech-card:has(button.tech[data-tech="13"])` and call `scrollIntoView` first. Ids: 13 Calendar, 7 Archery, 12 Bronze Working, 3 Animal Handling, 0 Agriculture, 34 Future Tech.

| State | Steps |
|---|---|
| Selected card | On opening, Agriculture shows "1 turn / +1" |
| Hover, chain | Mouse to the card's top left (over the name, not an unlock icon, whose own tooltip follows the pointer), on 3 or 13 |
| Shift lit | Hover, then `keyboard.down("Shift")` |
| Queued | Click `.tech-add` on 13 |
| Keyboard | Focus the card's button, then Tab, Tab |
| Popup | `(await import("/app/empire.js")).openTechTree({ popup: true })` |
| Phone | 390x844, `hasTouch`, `isMobile`; dispatch `ffh-research` on `document`; tap the card |

Scripts and PNGs are in `<scratch, not moved>/tech/`. `lib.mjs` has the session helper; good examples are `a-hover.png`, `b-shift.png`, `f-after.png` and `d-touch1.png`. `b-*.png` were re-shot with the final code; `a-open.png`, `d-*.png`, `e-*.png` and `f-after.png` predate the last tweaks, so `f-after.png` still shows the old "at 20/t".

## Not done / not verified
- **Controller:**
  - The d-pad can't step from a card onto its own strip, because `pad.js` `focusStep` skips anything inside the focused box. By the same code, Up from the card below should reach a selected card's strip.
  - A twice still researches, and queueing is on the sidebar's button. The fix belongs in `pad.js`, not my file.
  - I only checked that controller focus shows the strip; I did not drive a real or emulated controller.
- **Server Inspiration line:** in `view/player.rs` `inspiration`, "Inspired: Archery (18 turns)" double-counts the current tech's multiplier and can use a different path than the order, so it can disagree with the card. It needs a Rust change, which I left alone.
- **Before the first city:** the "Research" caption is covered by code only; I did not view it in a game.
- **Full client test suite:** my one full run was before my last fixes, and I only saw the end of its output. Rerun it once all pieces are in.
- **Servers:** no `ffh-play` server was left running at the end. One of my script runs crashed on a closed pipe, and I did not check for a leftover Chrome from it.