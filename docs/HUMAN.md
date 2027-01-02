# Playing ffh2-rs as a human (`ffh-play`)

`crates/ffh-play` is the human-play front-end: a session core that lets a person (in a browser)
or a program (JSONL over stdio) play one slot while the AI plays the others. The design is
`docs/PLAY_DESIGN.md`; this file says what you can run today and how to use it.

## Status

You can play a whole game in a browser, on this machine (`ffh-play serve`, below) or on the static
site (docs/WEB.md); a script or an LLM can play one
headless with `ffh-play agent` (JSON lines over stdin/stdout). The design's phases P0 to P6 are
done and P7 has two items open (the status table at the top of `docs/PLAY_DESIGN.md`); what else is
missing is in "Known gaps".

## Playing in the browser

```
cargo build --release
./target/release/ffh-play serve            # then open http://127.0.0.1:8642/
```

The game's name on the title screen is **Erebus Goes To Hell**, with the subtitle "A reconstruction
of Fall From Heaven II" (since 2026-12: FFH2 stays the original team's name for their own sequels).
The screen looks out over a painted valley. On hardware WebGL a front of fire crosses the
valley in about a minute while the menu stays open. Software WebGL leaves the fire off.
Reduced motion also stops the slow camera drift. The main menu offers
**Continue** (the newest save or autosave, by its time), **New game**, **Load game**,
**Achievements** (with how many are unlocked), **Options** and **How to play** (the help at its first topic). With a game running the title screen goes; the
menu's Main menu button
(the map icon) brings it back with Resume (or `Esc`). The new-game screen opens on the owner's
defaults (2026-12-05, `setup.rs` `screen_defaults`): six opponents, a Standard map of The Marches,
temperate climate, low sea level and a seed rolled when the screen opens. (Bots, tests and a
`setup` that leaves members out start from `NewGame::new` instead: a Fractal map.) It lists the
civilizations
with their banners. Each playable civilization has its own landscape. Pick a portrait to see
the leader's alignment (for Decius, those his player chooses from at the start of the game), hero,
world spell and trait effects for that civilization. The first
paragraph of its history and its starting technologies, unique units, buildings and abilities
sit below the portraits. Expand the history to read further. The next controls choose the world
(opponents, map type: Fractal, Erebus, Erebus Terra or The Marches, world size, speed, difficulty,
climate, sea level, seed, the game's name), game options, victory conditions and a closed "Debug"
fold (Start at war, below), each choice's description as its tooltip, and "Vanilla experience"
(leaders speak only FFH2's own lines; unticked, each civilization also has its own lines for
every other civilization, `data/text/barks.md`). The load screen has a
card per game (the current one first, then the most recently saved) and a row per save with its
turn and when it was written, the older autosaves folded away. Each game gets a directory in
`./saves` (`--saves DIR` to change it).
Loading a save or starting a new game while you play a game asks first ("Leave the current game?
Moves since the last autosave (turn N) are lost.", Cancel focused); not on the title screen, in an
observed game, or once the game is over. Saving under the name of one of the game's saves asks
"Replace the save NAME?" first.

`serve` takes the GAME flags too (`--seed 3 --world WORLDSIZE_SMALL --new` starts a game at once,
`--load saves/game-3/auto/T0040.ffhsave` resumes one). Use a current Chrome, Firefox or Safari;
nothing is fetched from the internet.

**Start at war (debug).** The new-game screen's "Start at war (debug)" button (in its "Debug" fold,
after the victory conditions) starts a game in the
middle of a war, for trying combat and the war screens without playing there: an AI-only game of the screen's
settings is played until two civilizations at war fight a battle with 3 or more fighting units
on each side (the units each side commits to the formation battle), and you take over the attacked
civilization at its last turn before the attack (`crates/ffh-play/src/war_start.rs`). Turns are
sequential, so that is the turn of the battle when the attacker moves after you, else the turn
before. Since your civilization no longer plays as the AI did, each candidate is checked by
playing on with you idle, and kept only if a battle of that size against you comes within two of
your turns. The view opens on your threatened stack and a message names the attacker; when your
turn comes after the attack, the battle screens open on it (below, "After a battle"). The search
takes a few seconds on a small map (big battles come late: turn 250 or so) and up to a minute on a
large one (the screen shows the AI game's turn meanwhile); the same settings give the same start.
With "Random" any attacked civilization will do; a chosen one plays slot 0 and only battles against
it count. The game's directory is `war-<seed>`, and its `war-start` save is the start (load it to
play it again).

**The look.** The client draws with the game's own art (docs/ART.md, "cheerful readability",
embedded in the binary like the rest of the page): a bright daylight map in the spirit of the old
Shining Force games, with figures standing on team-coloured rings. Over the HD-2D map the interface
is translucent dark slate with thin gold lines and Vollkorn lettering (`hd2d.css`; dialogs are
opaque), with the game's icons for yields, commerce, mana and the Armageddon counter, and in the
screens those of promotions, unit classes, buildings, specialists, religions and civic categories.
Until the art has loaded (a moment after the page) the page shows a plain look, and keeps it if the
art cannot load. The flat debug map keeps the classic interface of docs/ART.md: navy panels, gold
rules and the Vigil bitmap lettering. **The screen.** On a large screen over the HD-2D map: the top
bar; under it at the left your civilization's flag (click: Civics; Shift-click: centre on the
capital) and the turn report's panel; at the right the research medallion, the advisors' buttons
under it and the round End turn button at the bottom; the minimap with the zoom and the map layers
at the bottom left; the selection's card at the bottom in the middle. The top bar: the turn
crescent (amber on your turn), the turn (the year is in the protocol only), what is happening (your
turn; "Moving: …" with the players and the seconds while the AIs play); gold and rate, research (in
the medallion on a large HD-2D screen, else in the bar; click it for the tech tree, where research
is chosen; the "Choose research" popup is the same tree, with "Later", and closes on a pick) with
its progress and turns ("11 turns"), the Inspired techs while some are drawn and not known ("★
Inspired 3"; its tooltip names them and the turn of the next draw, a click opens the tech tree;
docs/PORTING.md, "Inspiration"), the commerce split by its icons (click it for the sliders), the
Armageddon eclipse (its corona reddens at 50, 75 and 100) with the counter (its tooltip gives the
change a turn, the events, and the next one; a click opens the Armageddon screen: the cards played, the cards
to come once revealed or seen ahead, with their effects, the slots still face down, the lifeboats
and how you win; its body scrolls inside the window), mana by sphere, anarchy, golden age, Stasis,
under Military State the muster pool's levy (`Muster −30%`, or `Muster paused`; its tooltip has the
queue) and the soldiers past the allowance (`Soldiers 41/35 (+21g)`), each a button to the Armies
screen, score (your share of the world, docs/SCORE.md, with the fair share in its tooltip); each
number has a tooltip naming it and an accessible name ("Research rate 100%", "Armageddon counter
0", "Mana 3", "Score: 66.7% of the world"); the gold's tooltip gives where the gold rate comes from
(the cities' commerce, deals; units with the free ones, units outside the borders, city
maintenance, inflation); beside them the empire's own actions, a row of buttons that
belong to no unit: your world spell while its cast is pending ("World rituals" below; its tooltip
has its effects and the unit it is cast through, one that can cast it now and loses no promotion by
casting, picked for you, placed by your nearest city ("Cast by your Adept near Prespur", "in
Prespur"; no place without a city); the unit panel does not list world spells). (The code also
lists the world spells of the old great-person cards, once a game each; no normal game reaches
those cards since 2026-12-18, docs/EXILED_CARDS.md.) A spell cast at a distance asks for its target
first: a plot, a city or a unit is picked on the map, the valid plots outlined (a plot with several
targets lists them), a player or one of the spell's options from a list (a trait with its effects);
each valid plot of a pick on the map is marked on its own (a translucent cyan fill and a bright
frame; on the HD-2D map the mark also shows, a little fainter, through the trees and units in front
of it). A world spell the player places (`place_on_charge`: Wellspring) has no caster: its button
reads `Place Wellspring` while it is pending (its tooltip: the spell's rules and `Opens the
placement: a marked plot on the map, then a mana type.`). The placement opens by itself, once a
turn, until it is made: the prompt `Ritual: Wellspring completed. Place the mana node: click a
marked plot.` and the valid plots marked; a click on one opens the `Wellspring` menu of the mana
types there (the `place_menu` query, `view/place.rs`), under the line `Choose a mana type for the
marked plot. I, II, III: the spells of each tier for Arcane Units.`, one compact row each, by name:
the mana's icon and name, the count before and after placing it (`1 → 2`; its tooltip `You own 1
Fire Mana. After placing: 2.`, the count after from the rule of land mana, docs/PORTING.md "Mana
needs no node": a node on the player's plot counts whatever the sphere's technology and with no
route (default), once the player has a capital and knows the trade tech, Fire's and Death's
Knowledge of the Ether), then the effect chips, each only where it applies and each with its
sentences in its tooltip: health or happiness `+1` (Life, Enchantment), affinity (only when the
player has, or can build, a unit with an affinity for it: the data's sentence, `Yours: Earth
Elemental.`, `You can build: ...`), buildings (the count of its civilization's buildings and
projects the mana allows or speeds, with a dot when this node is what first meets one's mana
requirement: `This node meets the mana requirement of Storm Forge.`) and `i` (every sentence of
what owning it gives: health, happiness and modifiers, `per Mind Mana you own` where each further
node gives them again, `New Arcane Units get Fire I with 2 or more Fire Mana,
Fire II with 3 or more and Channeling II, Fire III with 4 or more and Channeling III.`, affinity,
the buildings it allows and the projects it speeds). The second line is the sphere's spells as
chips with their names (the spells have no art of their own), grouped by tier behind a mark `I`,
`II`, `III` (its tooltip: the promotion, `Needs Channeling I and Fire Mana.`, `Free to new Arcane
Units with 2 or more Fire Mana.`); a spell's tooltip is its name, `Needs Fire I.` and its help.
At most one line follows, on what this placement changes: `First node: Arcane Units with Channeling
I can learn Fire I.` (0 → 1), `New Arcane Units start with Fire I.` (1 → 2), `New Arcane Units with
Channeling II start with Fire II.` (2 → 3), `... Channeling III start with Fire III.` (3 → 4), or,
in red, `No effect: a resolution bans Fire Mana.` A tap on a chip shows its tooltip
(Enter or Space on a focused chip too) and places nothing. A row (a click, Enter or Space on it)
places the node (`place {spell, target}`); Cancel goes back to the plot pick; Escape puts it off
(the button opens it again; the turn does not end before it is placed).

The menu: Research, Techs, Cities, Civics, Religion, Armies, Governors, Vassals, Diplomacy,
Crusades, Seas (once you have seen a sea), Rituals, Trade, Options, Save, Load, New, the help `?`
and Main menu; on a large screen the advisors are a column of round buttons at the right. The report
panel has the turn report, the messages by turn, the flags (below) and the game's files (directory,
journal, last autosave). The raw request box is under Options → Debug tools….

**The map** is north up and wraps east-west like the game. It is the **HD-2D map** (docs/HD2D.md):
the pixel-art sprites of units, towns and props standing as cards in a lit 3D world, seen through a
camera tilted toward the horizon, with glow, a mood for each region and glowing borders. Where the
browser cannot run it (no WebGL2 on a GPU, its shaders too slow, a lost graphics context) the page
says so and draws the **isometric 2.5D map** (docs/ISO.md) instead. Zoom (`+` `-`, `Q` `E`, the
wheel) goes through each map's steps. Hovering a plot shows a tooltip (with units selected and the
pointer on another plot, first what happens if they go there: the move's line, the combat lines,
the sieges it ends, the supply line and the sea lines, below; then the terrain, resource,
improvement, the owner of another player's land (`Owner: X`; your own is not said), yields and
defence while you see it, the city and units there, listed once: one line per owner, entries joined
by ` · ` (`Settler · Warrior ×6 · Slinger ×2`), with `(level L)` only above level 1 and `(H%
health)` only when wounded, the owner named only when the plot's units are not all yours, and a
unit with a line of its own (Wounds, a card, a caravan) on its own row; their stats and promotions
are on the unit cards of the squad board), then the stack's force, the total only (`Force: 280.`;
docs/HD2D.md §9b) and, for an enemy stack with something of yours within 3 tiles, `Your strongest
force within 3 tiles: 30.` and `Threat: 3 of 3 (144 ÷ 30 = 4.8).`, with the Force and Threat
keywords' reminders in the boxes beside the tooltip; on another player's stack, `Click: Squads… in
the tile panel`: the plot panel's **Squads…** opens every stack's squads there read-only
(`openPlotSquads`, the plot query with `squads`), each owner's under its name, each unit's card as
its tooltip; with the art, the yields, defence and move cost by their icons; over a unique
improvement such as Yggdrasil or the Maelstrom, what it does: its yields, defence, happiness and
healing, the resource and spells it offers, what happens to units that enter or come near), and
with units selected the path: dots from plot to plot that march, a roundel with the turn of arrival
at each turn's end, the part beyond this turn's moves dimmer, ochre for a route to build. On the
HD-2D map (`r3d/hud.js` `drawPathDiscs`) the last roundel is the largest, crossed swords on red
where the path attacks and on orange where it declares war, the turn of arrival on a small roundel
at its corner when that is not this turn. The mouse's pointer takes the shape of what a
right-click there does (`MapView.setAim`: move, attack, no path). None of this is shown while a plot
is picked for something that is not a move (a spell's target). The tooltip's first line is the
move, `Move: 2 turns`, with a small mouse drawn after it, its right button lit (none while a plot
is picked, which that button cancels, on a touch screen, where a second tap goes to the roundel at
the path's end, nor with a controller), or why there is no path (`Move: …` holds its place until the path answers); an attack ends in crimson
brackets with the odds of winning on a chip, and the tooltip gives the odds of winning and retreating with both strengths
and their modifiers. (Supply lines, their readout in the path tooltip and their lines on the map
were removed on 2026-11-29 with the rule, docs/SUPPLY.md.) The layers (buttons bottom left,
`Ctrl+1` to `Ctrl+5`): **Terrain**; **Political** (each owner's land washed with its colour);
**Yields** (the ground dimmed, and the food, production and commerce of the plots in sight with
their icons; fogged plots show none); **Sea** (docs/NAVAL.md section 10, `app/sea.js`; on the HD-2D
map `app/r3d/sealayer.js`: the water out of your range under a fog bank, thinning over about a plot
at the range's edge, drifting while the map animates; on the flat and isometric maps darkened and
hatched, the range's edge drawn as a light line over a dark casing; over the plots you have
revealed; a worn warship of yours carries a wear pip, amber, red from half the maximum, a notch for
the share worn). The Sea layer turns on by itself while a ship or a unit in boats is selected and
goes back to the layer before when the selection ends (a layer you pick meanwhile stays). On the
HD-2D map it is part of the world: on the water, lit, under the ships and what stands in front of
it; on the flat and isometric maps it is drawn under the cities and units. On the Sea layer a port
of yours says in its tooltip the range it gives (`Range: 12 tiles.`). The fifth layer, **Trade**,
is under "Trade" below. **Outposts** (docs/NAVAL.md, phase 4; `app/lanes.js`, `view/outposts.rs`):
the Sea layer draws each outpost's lane in its owner's colour (yours in vellum), the dashes flowing
to the home port (on the HD-2D map a ribbon on the water; on the others with the shared line code,
`app/linedraw.js`, as trade routes are drawn); a cut lane breaks where it enters the sea that cuts
it, the rest of it to the port dotted, with the break's mark (a ring and a cross) and `Cut: 3` (the
turns before your outpost starves); others' lanes over the plots you have revealed. A Settler's
second action (after Build City; any unit that founds cities has it) is **Found outpost**, its
tooltip the site rule and, when it cannot, the reason (`An outpost must be on another landmass than
your capital's.`). An outpost's city screen has no production: `Lane: open, to Ithralia (14
plots).` / `Lane: cut in Sirens' Water, turn 2 of 5.` / `No lane to a home port in range, turn 2 of
5.` / `Starved: -1 population a turn, not a port.` and the button `Raise to city (150 gold)`
(command `raise_outpost {city}`). Its banner reads `Name (outpost)`; the Cities list marks it
`outpost` with the lane's state in place of production; a resource none of your landmasses holds
says `Not on your landmasses.` in its tooltip (the plot query's `bonus_note`). A tile of the Rim's current (docs/NAVAL.md, 3.6) says its
rule (the plot query's `rim`: the text, absent elsewhere). **The sea** in the
previews and panels: before Sailing, hovering over known water with a land unit that needs boats
shows `Research Sailing to cross water in boats.` With Sailing, a path over water adds `In boats
from plot 3: strength 1, 1 plot a turn. 2 turns.` (the plot's index along the path, the
civilization's real plots a turn, the turns spent at sea) and, over water out of range, `Out of
range from plot 6: -15% HP a turn.`; the unit panel of a ship says `Range: in range (5 of 12).` or
`Out of range: -15% HP per turn.` and `Wear: none (turn 4 of 10).` or `Wear: -15% strength. Enter a
port to clear.`, of a unit in boats `In boats: strength 1, cannot attack, does not heal.`; a unit
in boats is offered only moving, waiting (skip, sleep, sentry) and deleting; the attack preview
lists a warship's wear among the modifiers ("wear at sea") and says `Defender in boats: strength 1,
no modifiers.`. **Named seas** (docs/NAVAL.md 4 and 10, phase 2; `app/sea.js`, `app/seas.js`,
`view/seas.rs`). On the HD-2D map (`app/r3d/sealayer.js`; docs/NAVAL.md 10 has the look) each sea
you have revealed a plot of has its name lettered on the water (pale, spaced italic serif along its
long axis, sized to it; faint close in, and with another layer shown faintly at the two farthest
zooms), a soft band of its holder's colour along the inside of its boundary (yours your colour, an
enemy's its own, an unknown holder grey; contested both in long dashes; patrolled by a team at
peace with you fainter; open none), a faint dotted line between seas, and, held, contested or
patrolled, a buoy with the holder's banner (crossed banners when contested) by its name; hovering
the name or the buoy outlines the sea and shows the badge's text and the rules in the tooltip, and
a click opens the panel; a tap does too, and the controller's cursor on the buoy's plot (A, with
nothing selected). On the flat and isometric maps each sea has its border dotted (dark dots with a
light core), its water tinted by its state as you can work it out (only ships you see count) --
held by you lightest and plain, held by an enemy darker with wide amber stripes, contested with
alternating light and amber stripes, patrolled by a team at peace with you with sparse dots, open
and out of range plain -- and, at its deepest revealed plot, its name in italic serif over a badge:
`HELD: YOU 24 to 0`, `CONTESTED 14 to 17`, `HELD: LANUN 0 to 31`, `OPEN`, `PATROLLED: LANUN`, `OUT
OF RANGE` (yours first); a sea closed to you that is cutting a lane or blockading a port of yours
shows held even with no ship in sight (`HELD: LANUN 4 to ?`, the seen part `7+`; `seas_felt_by`).
Clicking a name, buoy or badge opens **the sea's panel** (on the HD-2D map the sea is outlined
while it is open): plots, control and what holding takes (`Held at twice the enemy's strength on
patrol. You need 34.`), each side's strength bar with its ships on Patrol (`Ships you do not see
are not counted.`), `Effect now` (lanes, your ports, interception), `If Lanun holds it` (each lane
that would be cut, each port blockaded), `If you hold it` (whose ships are intercepted, their ports
blockaded), and with warships of yours selected `Send the Trireme to patrol here (3 turns)` with
the state it gives (`The Grey Narrows: 38 to 17. Held by you.`): a go-to to the nearest plot of the
sea they reach with Patrol queued after it (Patrol at once when they stand in it). **Seas** (the
menu, shown once you have seen a sea): one row per sea, its control, your strength, the enemy's,
your ports on it (a blockaded one marked) and your outposts' lanes through it; a row shows the sea
on the map, its Details button opens the panel. The seas to act on come first (contested, held by an enemy,
held by you, patrolled, open with a port of yours), and a cell with nothing to report is dim. A coastal city's banner carries an anchor mark when
its harbour is blockaded (red with a gold ring when it is besieged as well), on every map; its
tooltip and the city screen say `Harbour: open. Bay of Lorda is held by you.`, `Harbour: open.` or
`Harbour: blockaded. Sirens' Water is held by Lanun. Sea plots not worked, no sea trade.`. The path
preview adds `Enters The Grey Narrows (contested) at plot 4: will be intercepted by Lanun's
patrol.` and, for an attack on a coastal city, `Harbour open: Lanun holds Sirens' Water. The city
heals and repairs at 50% during the siege.` / `Harbour open. ...` / `Harbour blockaded.` with what
blockading it takes. The unit panel says `On Patrol: The Grey Narrows.`; the Patrol action's
tooltip is the rule and the state it gives; Civ4's Sea Patrol is no longer offered (it does nothing
for control; the rules keep it). The battle log's opening says `Your Trireme fires from the coast:
Warrior 12.`, the plan lists the ships that would fire on each side and the report each side's
shots. The help (`?`, "The sea") has the rules with the defines' numbers. The minimap is a pixel a
plot in the same colours, owned land in its owner's colour, cities as light dots.

**Sea Ice** (the Illians' Frozen Passage, docs/PORTING.md "Changes from FFH2"): the map's `sea_ice` layer. The HD-2D map draws it as the polar ice sheet (a pale blue-white floor with darker cracks at the water's level, not snow land); the isometric and flat maps give it a plain pale blue tint. The plot tooltip and the plot panel name it "Sea Ice" with its rule (the plot query's `sea_ice`: `{name, help}`). Frozen Passage is cast from the top bar's world actions at a plot. Break ice is an order of ships, not a spell (the owner's decision, 2026-12-17): listed with a selected ship's orders (a `target` action of mode `BREAK_ICE`, with its `label`, `help` and `targets`, and a `break_ice {unit, x, y}` command) only while Sea Ice is adjacent to it, and (a default, not the owner's) disabled with the reason while the ship is held in place (`Trireme is breaking ice: 2 turns.` for its own order, else `Trireme is held in place: 2 turns.`); with one target the button breaks it at once, with several the player picks one of the outlined plots (defaults too). A ship breaking ice shows `Breaking ice: 2 turns.` among its badges and in the selected unit's status lines (`breaking_ice` on its unit; a default). A plot being picked takes the click even where a sea's name or a battle's marker is drawn (map.js). `ffh-play stage ice DIR` stages it (shots: docs/shots/world-rituals/sea-ice-map.png, sea-ice-icebreak.png).

**The flat renderer** of P5 (colours, glyphs and labels: lettered dots for resources, boxes for
improvements, units and cities; no sprites) is kept for debugging, in the classic interface of
docs/ART.md: open the page as `http://127.0.0.1:8642/?renderer=flat`, or choose it under Options →
**Map** (which also offers the HD-2D map, the default; the isometric 2.5D map, its fallback, is
deprecated and not a choice, docs/ISO.md). The choice is remembered by this browser. The 2D pixel-art map that drew the
map of docs/ART.md, and the 3D renderer's fully modelled map, were retired on 2026-10-31.

**Motion.** The interface moves quietly, in keeping with the manuscript look (docs/ART.md 4.5):

- **The camera glides.** When the view jumps to a plot it is not already near — centring on the
  selection (`C`), the next waiting group (`Tab`, `Enter`), a city (`Home` / `End`, `F10`, the cities
  list), a message's "Show on the map" — it glides there across the page the short way round a
  wrapping map, rather than cutting. Dragging, zooming and the minimap stay immediate (you are
  moving the view yourself), and a new game opens on its start with no glide.
- **Units slide.** A unit that moves glides from its old tile to the new one (about 8 tiles a
  second), for your own moves within your turn; a long or multi-tile hop, and every unit on turn
  rollover, jumps.
- **Combat flashes.** When a fight resolves, the struck tile flashes a brief muted crimson — a
  little brighter and rising as a unit is lost.
- **The numbers ease.** Gold, score and the research bar count to their new value rather than
  snapping.
- **The turn breathes.** While the other players move, the turn crescent and its dot breathe
  slowly; when control returns to you the crescent warms for a moment.
- **Dialogs and toasts ease in.**

All of this is off under the system's "reduce motion" setting (`prefers-reduced-motion`): the view
and units jump, no flash or breathe plays, the numbers snap, and the dialogs appear at once.

**Mouse and keys** (also in the help, `?`: How to play first, then Keys; the list there says
what each key does, without the "ffh-play's own" notes below). The keys are Civ4's: the orders' keys come from the game's
XML (each button shows its key), and the global keys are Civ4's controls
(`CIV4ControlInfos.xml`, what `CvGame::doControl` does with them), except the few marked
"ffh-play's own" below.

| | |
|---|---|
| left click | select your units on a plot (again: the next group there; Shift: all of them), open your city, or show a plot |
| right click | move or attack with the selection; with Shift held, each right click adds a waypoint (numbered on the map), and releasing Shift sends them (`Esc` drops them) |
| drag, wheel, arrows, `+` `-` | pan and zoom; click or drag the minimap to jump |
| `W` `A` `S` `D` (held) | ffh-play's own: scroll the map smoothly up, left, down, right (by the keys' place, so `Z` `Q` `S` `D` on AZERTY); Civ4's plain `W`, `A`, `S` and `D` orders (cycle, automate, sentry, destroy) are on their buttons and `Tab` / `Enter` |
| `Q` / `E` | ffh-play's own: zoom out / in (by the keys' place, so `A` / `E` on AZERTY); Civ4's plain `Q` and `E` orders (quarry, explore) are on their buttons |
| double click | open your city |
| `Enter` | the next group waiting for orders, as `Tab`; when none waits (Civ4's "end of turn" state: the End turn button glows), end the turn |
| `Shift+Enter` | end the turn whatever waits, without the checks |
| `Space` | with a unit selected: skip its turn; with none, end the turn when no group waits |
| `C` | centre on the selection |
| `Home` / `End` (`Num+` / `Num-`) | the next / previous of your cities (the first: the one nearest the centre of the map); in the city screen, its next / previous city |
| `F10` | your capital's city screen |
| `Tab` / `Shift+Tab` | the next / previous group waiting for orders, in Civ4's group cycle (Civ4's `W`; in Civ4, `Tab` is chat): a stack in which a unit has used its moves is skipped, as in Civ4; when it comes round, units with orders left move (Civ4's automatic moves) |
| `F` / `H` | fortify (sleep for a unit that cannot fortify) / heal; sentry is on its button (`S` scrolls) |
| `B` | found a city (bombard or a ranged attack for units that cannot) |
| `G` then click, `Alt+R` then click | go to a plot (Shift-clicks add waypoints, sent when Shift is released, as with right clicks) / build a route to it |
| `R`, `I`, `M`, … | a worker's builds: road, farm, mine, … (`Shift+W` windmill, `Alt+C` chop) |
| `L` / `U` / `Shift+U` | load / unload / unload all |
| `Shift+P` | pillage a Trading Post |
| `Del` / `Backspace` | delete the selected units (asks first) / cancel their orders |
| `F1` `F2` `F3` `F4` `F6` `F7` | cities, finances (the sliders), civics, diplomacy, the tech tree, religion |
| `F5` | armies (this game's armies: docs/ARMIES.md) |
| `Shift+F5` | the Trade screen (docs/TRADE.md) |
| `F8` | vassals (docs/VASSALS.md) |
| `F9` | governors (this game's governors: docs/GOVERNORS.md) |
| `Ctrl+S` / `Ctrl+L` | save / load |
| `Ctrl+1` to `Ctrl+5`, `?` | ffh-play's own: the terrain, political, yield, sea and trade layers; the help (How to play, then the keys) |
| `Esc` | leave a plot pick, close a dialog, clear the selection |

**Phones and touch screens.** The page fits a phone, upright or on its side (the layout follows
the screen's size: up to 760 px wide, or up to 520 px high). In both looks the menu folds into a
☰ button at the top left, which drops it down as a sheet of labelled buttons (a pick, or a touch
anywhere else, folds it again; a touch on the map that folds it does nothing else), the turn
report starts folded (a dot on "Turn report" says a new one waits), dialogs take the whole screen,
and the city screen is the dialog with its plot grid. On the HD-2D map (and the isometric one, its
fallback) the
top bar is one row (☰, the turn, the empire's numbers scrolling sideways), the advisors join the
menu's sheet instead of the rail, a bottom bar holds the layers and End turn, the selection's card
sits on it (upright; a column at the right on its side) and folds with ▾, and the minimap is
small at a corner (docs/ISO.md, "Phones"). The flat debug map has a small-screen layout too (untested:
the top bar keeps the turn and End turn, the selection panel is under the map or a narrower
column, the minimap is at the map's top right). With a
finger as the main pointer (`pointer: coarse`), buttons are at least 40 px high, the buttons' key
labels are hidden, the card's orders are labelled buttons (a finger cannot point at a tile to read
it), the zoom buttons give way to the pinch, and text fields do not make the phone zoom. Touch
replaces the mouse:

| | |
|---|---|
| tap | as a left click: select your units, open your city, show a plot (with the plot's tooltip, above the finger). On the selection's own plot: its next group there and, after the last, your city there (a finger has no double click to open a city that holds units by; with several groups the tap after the city is the first group again) |
| tap a plot, tap it again | with units selected, on any plot but theirs: the first tap shows the way there (the path, its turns, the attack odds: the right click's preview, which a finger cannot hover), a second tap on the same plot moves or attacks. Panning, or a tap anywhere else, drops the preview and the move it offered. On your turn a plot holding other units of yours is such a plot too (a stack is joined, a city that holds units entered): its preview has, under the move's lines, the button **Select these units**, which selects them instead, as the tap does with nothing selected. A move that cannot be is not offered: where the preview finds no path (`No path`, or why an army is held) to units or a city of yours, the second tap is the tap on them (it selects them, or opens the city); and a selection that cannot move at all (a city guard among it, or no unit with any movement: `state.js` `immobileUnits`) gets no preview, each of its taps being the tap with nothing selected |
| drag, pinch | pan; zoom through the renderer's steps about the fingers (two fingers also pan) |
| ×, Cancel | deselect (the panel's head); leave a plot pick (its hint) |
| +, ↑ | in the build prompt and the city screen: the + beside a build adds it to the end of the queue (Shift-click with a mouse), the ↑ on a queued order puts it first (Ctrl-click on the build) |
| tap a tech, tap it again | in the tech tree: the first tap lights the tech's path and the techs it leads to and shows its two buttons (research it, queue it), a second tap on it researches it |

A long press and a double tap do nothing on the map. What touch does not have: Shift waypoints
(use Go to for one destination), Ctrl-click on a unit row (Split, then a row), and the keys
(the panel's buttons, the menu and the Cities list cover them; `?` in the menu lists the controls).

**Upright, on its side, locked.** The page follows the phone: held upright it has the upright
layout, turned on its side the one on its side, back and forth without a reload. Options (on a
device whose main pointer is a finger; remembered by this browser) has **Screen**: "Turns with
the phone" (the default), "Landscape" or "Portrait" (`assets/app/orient.js`). A lock is the
browser's where it has one: Android's browsers lock the screen in fullscreen, so choosing a lock
enters fullscreen and locks it (and on a later visit the first tap does; leaving fullscreen with
the back gesture ends the browser's lock). Where the browser has no lock (an iPhone's Safari, which
has no fullscreen either), or once fullscreen ended, the page turns itself: while the phone's
orientation is not the locked one, the page's body is turned 90 degrees so that its content stays
put on the phone (the direction the one the browser last showed), and the page lays out the locked
orientation. For that the page is shown a turned viewport: the stylesheets' media queries and
viewport units have width and height swapped (through the CSSOM, and back when the turn ends), and
`innerWidth`, `innerHeight`, `matchMedia`, pointer and touch coordinates, `getBoundingClientRect`
and `elementFromPoint` answer in the turned axes, so the layout code, the map's pointer and
pinch, the tooltips and the controller's focus work unchanged; taps reach their element in any
case (the browser hit-tests through the turn). On an iPhone with the system's rotation lock on,
the screen stays upright: a landscape lock then shows the game on its side, read by turning the
phone. "Turns with the phone" again ends the turn and the fullscreen the lock entered. On a
computer the choice is not offered, and nothing of this runs.

**A controller on a phone.** A game controller paired with the phone (a Bluetooth pad, or a phone
grip such as a Backbone or a Kishi) plays the game through the browser's Gamepad API
(`assets/app/gamepad.js`; its pure parts, the button reading, the repeat and the direction picks,
in `pad.js`, tested by `assets/test/pad.test.mjs`). Only a pad with the API's standard mapping is
read (its buttons are in the same places on every brand; the labels below are the Xbox ones, so
A is Cross and B is Circle on a PlayStation pad). Only a device whose main pointer is a finger
(`pointer: coarse`) has the controller's mode: on a computer a pad does nothing, and a phone
without one runs nothing of it. A browser shows a pad to the page only after one of its buttons is
pressed, so the pad's first press starts the mode and does nothing else. A finger on the screen
or a key on a keyboard ends the mode (the last input wins: the touch controls above work as before), and the pad's next press starts it again. A controller in
use makes the screen landscape, whatever Options' Screen says (a phone upright gets the page
turned on its side, as a Landscape lock does): from the mode's start until no pad is connected, so
a finger ending the mode does not turn the page back under it; when the pad goes, the Screen
choice applies again.

On the map the mode has a cursor, a ring on a plot. The cursor hovers its plot as the mouse does:
the outline, the plot's tooltip, and with units selected the way there with its turns and attack
odds. The stick and the D-pad move it plot by plot by screen direction, in every renderer,
repeating while held. The step is picked by the plots' places without what leans them on screen
(`MapView.stepOf`), not by where they are drawn: on the HD-2D map a hill stands higher and the
columns lean with the perspective away from the view's middle, and a step must not leave its row
or column for either. The hover is redone when the selection changes, since what the tooltip
says and what A does there depend on it. The legend at the bottom of the map says what A does, so
the move's line in the tooltip is the move alone, `Move: 2 turns`, and another player's stack offers
`A: Squads… in the tile panel` (a finger: `Tap: Squads…`; neither while units that can move are
selected, when A and the tap are the selection's move there).

With units selected A moves them wherever they can go, so they can join another stack of ours or
enter a city of ours that holds units. To select other units while some are selected: LB or RB, or
B (deselect) and then A on them. Where A is no move it is the click (`units.js` `goes`, which the
legend follows): a selection that cannot move at all (a city guard among it, or no unit with any
movement) selects with A on every plot, and gets no move preview under any pointer (the `path`
query is not asked for it); and where the cursor's preview found no path to units or a city of
ours, A selects them or opens the city. On the selection's own plot A selects the plot's next group and, after the
last, opens our city there (`units.js` `click`, `state.js` `plotClickStep`: a controller has no
double click to open a city that holds units by); with several groups the A after the city is the
first group again. A finger's tap follows the same rules ("Phones and touch screens" above).

**The screen follows what the player is doing** (a phone on its side: the isometric and HD-2D
interface; `pad.js` `activity`, the body's classes `pad-command` and `pad-target`, the rules in
`iso.css`). With a controller nothing on screen is a button to tap, so what shows is what the
current activity needs:

* *Looking around* (the map, or the interface after Y, with nothing selected): the empire's bar,
  the turn report's tab, the minimap, the layer buttons, End turn, and the plot under the cursor.
* *Commanding units* (units selected: on the map, or choosing an order after Y) and *picking a
  plot*: the empire's bar (with the rituals row), the minimap, the layer buttons and the
  renderer's button leave the screen; the turn report's tab stays only while a report waits
  unread or the report is unfolded, and End turn only when no unit waits for orders. The map's
  clear part (`isoui.js` `updateInsets`) grows by what left.
* A dialog keeps what was showing under it. The open menu shows everything (the menu is in the
  empire's bar).

While the cursor is on the map the selection's card is folded to its name row and its first row
of numbers (moves, health, level), as the ▾ fold does, without the name row's deselect cross and
the plot's coordinates: its orders cannot be pressed from the map. Y unfolds it with the focus on
the first order, B folds it again. In a plot pick the card shows the units' name and the pick's
prompt (`Go To: choose the destination.`, or `<action>: choose a target.` or `a tile.`), without
a Cancel button (B cancels).

The plot's tooltip is docked in the right-hand column, under the card and above End turn, at the
column's width, instead of floating over the map by the cursor (`gamepad.js` `tipDock`, `map.js`
`placeDockedTip`). A tooltip longer than the room under the card reaches up over the card, and
past the whole column its end fades. Its keyword reminder boxes show under it only while looking
around, and only when there is room. On a larger touch screen (a tablet) the tooltip floats by the
cursor, beside the plot when it would cover it.

| | |
|---|---|
| left stick, D-pad | move the cursor |
| right stick | pan the view (the cursor comes to its centre when the pan leaves it out of view) |
| A | a plot pick: pick the cursor's plot. Units selected that can move, on our turn, the cursor on any plot but theirs: go there or attack (the right-click's move, its preview was the cursor's hover), onto units or a city of ours as onto any other plot, unless the preview found no path to them. Else the click: select the units there (on the selection's plot: its next group, then our city there), open our city, show the plot |
| B | back: as Esc (leave a plot pick, close the dialog, clear the selection) |
| X | on the map as Space: skip the unit, or end the turn when nothing waits; in a dialog, the menu or around the map: show or hide the focused button's details (its tooltip) |
| Y | the interface: the card unfolds with the focus on the selection's first order, scrolled into view (else End turn) |
| LB, RB | the previous and next unit (Shift+Tab, Tab); the cursor goes to it |
| LT, RT | zoom out and in, about the cursor |
| Start | End turn (its checks as the button's) |
| Back | the menu (☰), with the focus on its buttons |
| a stick's click | on a plot with a battle's marker: open the battle (watched, or its report when only the summary is kept: what a click on the marker does; a controller cannot aim at the marker inside its plot). Else centre on the selection (C) |

In the mode a legend at the bottom of the map says what the buttons do now (`pad.js` `prompts`,
tested in `assets/test/pad.test.mjs`): on the map `A Go` (A is the selection's move to the
cursor's plot), on the selection's own plot `A Next group` or `A City` (what A does there next),
else `A Select`, with a selection `B Deselect` and `X Skip`, `Y Orders` (`Y Interface`
with nothing selected), `LB RB Units`, and on a plot with a battle's marker `RS Battle`; in a plot
pick `A Pick` and `B Cancel`; around the map
(after Y) `A Press` and `B Map`; in the menu `A Open` and `B Close`; in a dialog `A Select` and
`B Back`, at the dialog's bottom left. Where the focused button has a tooltip that is not showing
the legend adds `X Details`, and `X Hide` while it shows. The battle screens and the title screen
have no legend. End turn shows a small `Start` label and ☰ a `Back` label in the mode.

A tooltip shown for an element without a pointer (the keyboard's or the controller's focus, a
tap) is placed beside the element without covering it: below, else above, else to its right, else
to its left (`tips.js`, `keyword_view.js` `anchoredLayout`). With a controller, a tooltip too large
to fit anywhere beside its element (a unit's card in the build prompt) is not shown until X asks
for it (`X Details`), and X hides it again, so the list being chosen from stays in view.

Every other layer has a focus, an outlined button: the battle screens, the top dialog, the title
screen, the open menu and, after Y, the interface around the map (what is on screen, and what the
selection's card holds below its fold). The D-pad or the left stick moves the focus that way:
inside the scrolling list it is in (the selection's card, a dialog's body, the tech tree),
scrolling it, up to the list's edge, and only then to the nearest button outside it, so a fixed
button (End turn, a dialog's "Later") does not take the place of the list's next row and a large
stack's orders below the card's fold are reached. The right stick scrolls the list it is in, A
presses it (a drop-down opens its list where the browser lets a script; a text field takes the
focus, which brings the keyboard up), and B is Esc (around the map: back to the map's cursor; in a
text field: leave it). A layer opening puts the focus on its first content choice, not on a button
that dismisses: after Y the selection's first order; in the tech tree the first tech that can be
researched now; in the build prompt and the city screen the first build; else what the dialog
focused itself, unless that is its close button, then its primary button (a screen marks its
starting element with `data-pad-first`). A dialog whose choices are drawn after it opens (the
tech tree waits for its query) gives the focus to the first of them, unless the player has moved
it meanwhile. A re-render keeps the focus at the same place. In the build prompt and the city screen
the + is beside each build, a step to the right, and the queue's ghost row follows the focus. In the
tech tree the focus on a tech lights its path, as the mouse's hover does, so A researches it at
once. An order or a unit pressed on the selection's card gives the focus back to the map,
for the next unit or the plot pick; a portrait pressed opens its unit's card in a dialog (the focus
on its Close), and closing it gives the focus back to the selection's card. What the
controller does not reach: the battle plan's board (it only shows the lines; its buttons are
reached), Shift waypoints, and the add and remove buttons on a unit's row or chip (Ctrl-click).

**Units.** The selection panel lists your units on the plot (click a row: its group;
Ctrl-click, or the row's `+` / `−`: add or remove that unit; on the isometric and HD-2D maps see below), "All", "Group"
(one group), "Split" (each unit its own
group), "Next", the group's orders, and the actions the server says the selection can take now
(greyed when not now): orders such as skip, sleep, fortify, sentry, heal, found, join,
spread, the great-person missions; go-to and route-to and the other modes that need a plot (click
it then; the valid targets are outlined); builds with their turns; spells with their help;
upgrades with their price; load, unload, wake, cancel, delete. The sections follow
Civ4's button order (Orders, Build, Great person, Religion, Cargo, Spells,
Upgrades). "details" by Spells lists the listed
spells with their help and whether each can be cast now. Units in a transport are listed under it.

**Unit names.** Recruits get a single given name from the civilization that recruited them.
The card shows the name alongside the type, as in **Adela · Militia**. The name and the
male or female figure stay with the unit through training, upgrades, capture and resurrection.
Neither affects combat. Select an individual to see their name when a plot tooltip groups
similar troops.
Heroes and great people keep their established names.

**Promoting squad members.** A gold up arrow on a portrait or formation position opens that
member's choices. You can also inspect a portrait and press **Promote** on the unit card.
**Promote (2)** on the selection panel lets you choose between two ready members by level and
position. With one ready member it opens their choices directly. Each pick applies to one unit,
even when two members share an offer. Closing the chooser before picking spends nothing.
After a pick the count and arrows update. **Next eligible** opens another ready member of the
same squad. A member with another earned choice stays in the list. The map selection stays put.

A spell is listed where a selected unit could cast it if it were fresh, and enabled when one can
cast it now (the owner's request, 2026-12-17: hide Icebreak and its like where the context makes
them irrelevant; which refusals count as the moment and which as the place is a default, not the
owner's; `view/units.rs` `spell_relevant_here`, `Game::unit_cast_refusal_fresh`). Icebreak
itself then became the ships' Break ice order (section "Sea Ice"), listed by the same rule. Listed
disabled, with the reason: the unit is held in place (or Held, until another unit frees it), has cast this turn, has attacked this turn
(or its commander or its equipment's holder has cast), the gold is short, the player's spellcasting is disabled, or the selection is
in combat. Not listed: every other refusal, of the place (no valid target, not in a city, the
wrong feature, outside the borders, not next to water, the needed unit not in the stack, no
effect here) or of the unit (a prerequisite it lacks). The split between the checks of the moment
and those of the place is the implementer's reading of the request. Pack Up in an outpost
is shown with its reason as before; the world actions in the top bar keep their own rule.
On the isometric and HD-2D maps the selection's card has a portrait for every selected unit, and
a click on one opens that unit's card (the owner's request, 2026-11-29: "give portraits for all
the units in the description widget and allow the user to click on one to see all its
characteristics"; `units.js` `renderCard`). The strip accounts for the entire plot.

**Military State.** Each army, group, hero squad, garrison and guard force has one
selectable portrait and count. Workers and other civilians group by type.
Click or tap a button in the strip to select the whole force. Ctrl/Cmd-click
adds or removes that force. A selected group or garrison shows its squads as under other
civics. Under an army's name, every soldier has a portrait.
Click or tap one to inspect that soldier while the army stays selected.
With a portrait focused, Tab moves to the next portrait and Enter or Space
opens the unit card. On desktop, long lists scroll above the totals for
force, remaining movement and healthy head count. Companions appear once
with their hero in their actual formation. Open **Roster** to select
individuals. On a phone the strip sits below the card.

**Other civics.** With several units selected,
in place of one unit's portrait and numbers, a gallery of the selected units' portraits (each its
figure on the painted meadow, with its health, a pip for its moves, a mark for a promotion
waiting or what it is doing; a unit aboard dashed), grouped by squad under the squads' numerals,
56 x 68 px while 12 or fewer are selected, and beyond that 34 x 38 (the chip's 48 x 48 on a touch
screen, and always on a phone);
the gallery scrolls by itself when it does not fit the card. One unit selected: its name as the
title, its portrait, its numbers and its promotions' seals. A click on a portrait (Enter or Space
on the focused one; on a phone, where the big portrait is hidden, the name line's `details`)
opens that unit's Unit Card in a dialog (`openUnitCard`, below); Ctrl-click on a gallery tile
takes the unit out of the selection, and dragging it onto another squad's group moves it there.
The plot's units of yours are a strip of icons standing over the card, as Civ4's unit buttons
(click: its group; Ctrl-click: add it, or take a lit one out; drag onto another squad). The strip
holds all of them whatever is selected, grouped by squad with the units in no squad after the
squads, the selected ones lit. What Ctrl-click does is also a button in the corner of the chip or
tile (`pickToggle`), `+` where it adds and `−` where it takes out: shown on the one pointed at or
holding the keyboard's focus, and on every one while Ctrl is held; the force tiles of the Military
State's strip and the roster's units have it too, a touch screen has none, and neither do tiles
where Ctrl-click does nothing. Pointing at a chip of the strip outlines in dashed gold the units a
click on it selects (`showWouldPick`). (The strip whole: the owner's decision, 2026-12-19: "the
strip should always show the whole tile"; until then a selected squad left the strip for the card's gallery while a selected
settler stayed in it, lit, which dated from the owner's report of 2026-12-07: with an escorted
settler selected, the strip showed its squad and not the settler). No strip when the plot holds
one unit of yours. On a phone the strip is inside the card under the gallery, labelled, and does
not repeat the gallery's units (the implementer's choice, for the room): `Here` with one unit
selected (all of them, it lit), `Not selected` with several (the others; no strip when every unit
is selected).
A portrait's or a chip's tooltip is short: the unit's name, `Level L · m/M moves` (with
`· H% health` when it is hurt) and `Promotion ready`. The full card is
never a hover on the selection's card.
With the art, the panel's head shows the lead unit's figure in its owner's colours, each row its
combat class, strength, health bar, moves and level, the lead unit's promotions are seals under
the list. **Groups and armies** (docs/ARMIES.md, docs/MUSTER.md section 2): units that move together
are a **Group** ("1st Group", from "Form a new group"), and one formed under Military State is an
**Army** ("1st Army"). The protocol and the code still say `army` for both, with
`commissioned` for the second. Each row shows the unit's group, army or "garrison";
a whole one selected has a line with its size (an army's places, `14/20 places`) and its muster;
and a section under that name (**Group**, **Army**, **Fleet**; **Army orders** under Military
State) lists what
the selection can do: form a new group, split into a new one, join or merge into one on the
plot, join the city's garrison, **Muster…** (the dialog of "Muster" below) and **End muster**,
under Military State **Form army** and **Dissolve army**, disband (a go-to to the garrison of the
nearest city it can reach; disabled with the reason when there is none), upgrade all (the
units, the most experienced first, with the total price). A move, a merge or a dissolving that
would drop production already put into an army's muster asks first. A unit on its way to its city's
waypoint
(docs/ARMIES.md, "Waypoints") is an ordinary unit under a go-to: the panel says "Waypoint: the 2nd
Army (3 turns)", and any order given to it ends the waypoint.
When a group is done, the next one waiting for orders on the plot it left, then on its plot,
then the next in Civ4's group cycle is selected, as in Civ4 (not with the player option "No
unit cycling", Options → Game). As in Civ4, the cycle (`Tab`, `Enter`, the next group after an
order) selects only groups whose units can all still move: a stack in which one unit has used its
moves still counts as waiting (the end-turn check counts it) but is not selected for you. Moving
into a rival's land asks whether to declare war;
deleting, world spells and spells that start a war ask first; loading with more than one
transport asks which.

**Each turn.** When your turn starts the turn report fills the bottom panel (units and cities
gained or lost, growth, starvation, disorder, buildings, techs, contacts, wars and peace,
enemies near your cities, the Armageddon counter, borders, and the messages), the first unit
waiting for orders is selected, and the open questions come up one at a time: city perks
(docs/SPECIALTIES.md),
events (each choice with its effects, and the help of a trait it gives; greyed when not possible now), votes, the secretary general's
elections, crusade calls, the technologies just discovered, research (the tech tree, below),
then each city with nothing to build, in the build prompt: the city's size, food (surplus and
turns to grow) and production a turn in one row, its queue, and what it can build by group
(units, buildings, projects and rituals, processes) in a grid, each with its tooltip, turns and
production cost (a click builds it now, its + or a Shift-click adds it to the queue, a Ctrl-click
puts it first; the queue shows where it would go, as in the city screen below). With the isometric and HD-2D maps on a desktop
the prompt stands at the right and the map centres on the city. "Open city" opens the city screen
(the prompt is set aside for this turn); "Later" sets it aside for this turn; End turn reminds you
of it. End turn (the button, or `Enter` once no group waits) asks first when an event, a vote, an
election, a crusade call or the research is
open, a city has nothing to build (the client's check: the server's gate does not count them) or
units wait for orders: answer them, choose production (the first such city's build list), select
a unit (always one of the units the gate counted, also one in a stack the unit cycle skips), or end
the turn anyway (Civ4's
consequences: open events are dropped, votes get one more turn and then abstain, empty research
takes the automatic pick). An open city perk and a pending world spell with a valid target cannot
be passed over: the turn does not end before them. A question the rules must have answered at once
(keep or raze a
captured city, with its buildings and holy cities; a free tech, each with its worth in research
and what it brings; an offered deal; a lair's outcome) appears as a dialog that cannot be closed,
with the choices, the advisor's pick marked, and an "Advisor's pick" button.

A confirmation of something that cannot be undone (declare war, also by moving, casting or lending;
delete a unit; a world spell; a revolution with anarchy; disband an army or a squad;
leave the game; replace a save) opens with
Cancel focused, so `Enter` does not confirm it. Toasts stand at the top of the map (in the HD-2D and
isometric looks on a screen 1100 px wide or more, between the turn report's panel and the city
panel's column, so they do not cover the report's tabs). A refused order shows a toast with the
reason in
plain words (the game's names, never type names, ids or request details; those go to the browser
console); an error toast stays 10 seconds, a click dismisses any toast, and each error is also
listed under Messages at its turn, marked "Refused" (kept by the page only, until the game changes
or the page reloads). The reason is the rules' own: each gate has a twin that returns the check
that failed (`unit_cast_refusal`, `unit_build_refusal`, `unit_promote_refusal`,
`player_event_refusal`, ...; a spell's and an event's scripted condition return `SpellUnmet` and
`EventUnmet`), and the sentences are in `view/reasons*.rs`. A disabled spell, build or mission
button carries the same sentence as `why` in its tooltip, and a disabled option of an
event popup shows it under its label. Only orders no unit of the game can be given (air missions,
espionage) keep the sentence `{Unit} cannot {Mission} here.`

**Keywords and reminder text** (docs/PLAY_DESIGN.md 4.8; `app/keywords.js`, `app/keyword_view.js`,
`src/view/keywords.rs`; shots in `docs/shots/keywords/`, regenerated by `node
tools/keywords-shots.mjs --bin <built>/ffh-play`). The data's entries (`data`) carry `reminders:
[{key, name, text, with}]` beside their `effects` (projects by their properties, any entry whose
texts mark a keyword), as do a production entry's `ritual`, a row of `rituals` and an entry of
`techs` whose help marks one (`Mana`: a mana sphere's resource tooltip says `Mana: counts once you
know Elementalism`, its technology's `Mana that counts: Air Mana, Earth Mana, Fire Mana, Water
Mana`; docs/PORTING.md "Mana needs no node"; the tech card's unlocks show those spheres'
deposits).
- *Rules text*: the tooltip's body, a keyword's word in amber bold (`[KW=..]`, `.kw`).
- *Reminder boxes*: the shared component `remindersNode(reminders)` in a tip's content; tips.js
  moves them out of the tooltip into `.tip-side`, beside it (right, or left at the window's edge)
  on a wide window and below it, at its width, under 600 px. A rich tooltip (`infoTip`) and the
  world-spell button's tooltip show them.
- *Chips*: `keywordChips(reminders)` in a list entry (the production list's rituals, the rituals
  list): `World Ritual`, `Ritual`; hover, focus or tap shows that keyword's boxes and its
  implied ones; the tap does not choose the entry.
- The keywords are the entries of `data/json/keywords.jsonc`. Ritual (`Switching production loses
  all progress. Cannot be hurried with gold.
  Reveals this city's tile to all players while in production.`), World Ritual (`Limit 1 in
  progress per player. Cost doubles after each completion. All players are notified when started,
  canceled, or completed. Triggers its world spell on completion; targeted spells must be cast
  before ending the turn.`, implies Ritual). The Armageddon counter, its cards, Armageddon and
  lifeboats, trade routes, Force and Threat, raid wars, casus belli, bands, guards, mana, armies
  (`Army`), Inspired, auras, bound summons and strongholds
  have theirs. A unit's battle keywords (the Unit Card, under "Engagement combat") come from its
  battle sheet, not from a mark: the actions of its rows (Strike, Charge, Stab, Shoot, Spell,
  Bombard, Heal), their patterns (Volley, Pierce, Sweep, Cleave, Trample) and Splash, then First
  strike, Withdrawal, Combat limit and Large. A view unit carries their names
  (`engage_keywords`), and the card looks the reminders up in the data's `KeywordType` table; a
  unit type's `reminders` hold them first. The numbers in those reminders are the defines'
  (`unit_card.rs`'s test `engagement_reminders_say_the_defines`).

**Achievements** (`src/view/achievements.rs`, `app/achievements.js`, `app/achievement_profile.js`;
shots `tools/achievements-shots.mjs`, `docs/shots/achievements`): 30, in five groups (Empire, War,
Magic and faith, Armageddon, Victory). Earning one shows a popup for 7 seconds, over dialogs too; a
click on it opens the Achievements screen there. Popups come one at a time, wait while the battle
screens or the title screen are up, and four or more at once are one popup. The screen (the menu's
and the title screen's **Achievements**) lists every one with its condition, its flavor line if it has one (a joke, in italics; the popup
shows it too), the date it was unlocked, or
this game's progress. They belong to the browser, not the game: `localStorage` `ffh.achievements`
(`{v, earned: {id: ms}}`), so one earned stays earned after a reload of an older
save, and clearing the site's data clears them.
The server reads each fact from the game's state (`data.achievements` is the list, the view's
`achievements` the progress in its order). Three are deeds the state would not show afterwards: a hero
lost (killed; one that returns later counts), a city lost within 10 turns of its founding (taken or
turned, not handed over), a unit turned into a baboon (the Wonder spell). The rules remember them for a human
player as trophies (`Game::player_earn_trophy`), which are saved with the game. **Debug tools turn them off** for the rest of that game: debug reveal, the Armageddon
counter, autoplay and spectating, a taken-over save, a war start. The view's `achievements` is then null,
the screen says so, and the game's saves remember it (`.ffhsess` `assisted`). An observed game earns none.
To add one, add a line to `LIST`; never reuse or rename an `id` (nor one removed: 21 were, 2027-01-02).
The condition is rules text, bare; the humor goes in the name and the flavor line.

**World rituals** (docs/CARDS.md, "World rituals"; `app/rituals.js`, `src/view/rituals.rs`; shots
in `docs/shots/world-rituals/`, regenerated by `node tools/world-rituals-shots.mjs --bin
<built>/ffh-play`). A civilization's world spell spends a charge made by building its ritual.
- *The rituals element* (`#rituals`, a group of the top bar): first, named in red, the rituals that
  decide the ending under way (Ascension, the Tower of Mastery, the final Altar: rows with `ending`, no
  completions and no next cost; `tools/armageddon-shots.mjs --only beacon`), then one chip per world ritual in progress
  anywhere (yours also while queued with no production) and per cast pending: the civilization's
  colour (none for one not met), the ritual (without "Ritual: "), the city, a progress bar with
  `37%` and `13 turns`, or `Cast pending`. A civilization not met is `Unknown civilization`; its
  city shows (the start is announced to everyone). A click on a chip centres the map on the city;
  each chip's accessible name says it all ("Hippus: Ritual: Warcry in Lycus, 37%, 13 turns"). With
  chips it takes a row of its own under the bar (scrolling sideways when they do not fit); with
  none there is no row. The full list (`openRitualsPanel`) is opened by **All** on the row while
  it shows, and at any time by the menu's **Rituals** button (with the isometric interface on a
  large screen, on the advisors' rail at the right; on a phone, in the ☰ sheet), shown when the
  game has rituals. The full list: every civilization, idle ones too, each with where it
  stands (`In progress in Lycus: 37/100 (37%, 13 turns).`, `Cast pending.`, `Idle.`), the
  city's name a link that shows it on the map, and `Completed: N. Cost: C. Next cost: N2.`
- *Alerts*: each `<Civ> began|abandoned|completed <ritual> in <city>.` message (the log marks them
  `kind: "ritual"`) also shows as a toast with the ritual mark (12 seconds; abandoned 8); a click
  centres the map on the city. A loaded game shows its current turn's.
- *The world-spell button* (`me.world_actions`: `pending`, `label`, `why`) exists only while the
  civilization's world spell is pending (its ritual completed, the spell not yet cast): `Cast The
  Cull` (`Place Wellspring` for a placed one) opens its pick again. A targeted one's pick opens by
  itself, once a turn, while it has a valid target (Escape closes it); with none the button stays,
  disabled: `No valid target now. It stays pending.` An untargeted one is pending only while it
  cannot take effect: `Pending. Takes effect at the end of a turn when it can.`, then the unmet
  requirement (`Requires Crusade.`)
- *End turn* (the view's `pending.cast_due`): while a pending world spell has a valid target the
  turn does not end, forced or not: the server refuses `end_turn` with `Before ending the turn:
  cast The Cull.` (`place Wellspring.`), the button is greyed with that reason as its tooltip, and
  a click shows the reason and opens the pick. Wellspring's prompt: `Ritual: Wellspring completed.
  Place the mana node: click a marked plot.` (no Later).
- *The production dialog*: the group is `Rituals`; a ritual's entry (every project) takes a whole
  row of the build list, with its cost and turns and its keyword chips; a world ritual's adds its
  own facts, `On completion: Triggers Warcry. Next cost: 200.` (`On completion: Cast The
  Cull.`, `On completion: Place Wellspring.`, `Triggers on completion.` for The Tithe and Upgrade; its
  rules are the chips' reminders);
  when it cannot be chosen, disabled with the reason: `Requires Knowledge of the Ether.` (a
  ritual whose tech the team lacks is listed, where the rules' visibility test would hide it),
  `Cast pending: cast Warcry first.`, `In
  progress in Lycus.`, `Sanctuary holds: 3 turns.`, `No rival named: use Name the Tithe.` (Ritual:
  The Tithe): the rules' own refusal, as for every disabled entry of the list (below).
  Ritual: The Tithe with a rival named adds `Named rival: Luchuirp.`, as does your row of the full
  list. While the ritual with production is
  the city's current build, choosing another build (without Shift), putting one first or removing
  it asks `Abandon Ritual: Warcry? Its 37 production is lost.` (Abandon / Cancel, Cancel focused;
  the same for any ritual: every project is one, docs/CARDS.md). The list's group is `Rituals`.
  With a ritual first in the queue the gold hurry stays, disabled, with `Cannot be hurried with
  gold (Ritual).`; the population hurry is enabled when the rules allow it.
- *Name the Tithe* (the Calabim's top-bar action): its list of rivals labels each
  `<Leader>: <Civ>, at war|at peace`; picking one asks `Name <Civ>? This declares war on <Civ>.`
  (`Name <Civ>?` when at war already), Name / Cancel, Cancel focused.
- *Help*: the ritual's tooltip says what it leaves or does, with its reminder boxes beside it
  (World Ritual, Ritual); a world spell's says `Takes effect when its world ritual, Ritual: Warcry,
  completes` (`Cast when its world ritual, ..., completes, by any unit of yours` for a targeted
  one, without `by any unit of yours` for The Delve, whose own help names its caster) with the same boxes; the civilization's World Spell part names
  the ritual and its base cost (`Warcry (charge: Ritual: Warcry, base cost 100)`; without a spell,
  `Ritual: Upgrade (acts at completion, base cost 100)`), and its leaders' help names the spell, or
  that ritual; the help display
  has a "World rituals" topic.

**The culture meter** (the city screen): the culture level and the culture per turn
on their own line under the bar (`Developing · +3 per turn`).

**The war question** (Diplomacy, `diplo.js` `declareWar`; its title `Declare war on the Calabim?`, a
bulleted list beside their leader's portrait): it names who the war brings in for
certain by the vassal rules (`At war with you as well: the Svartalfar, Malakim.`, `Your vassals
join: ...`; the view's `war_against` and `war_join`, from `war_parties`) and keeps `may` for what
you cannot see (`Their defensive pact partners may join them.`), then what the war costs with
them, when it moves an AI's attitude: `They remember it: attitude toward you -1 (fades).` (the
memory of a declared war, docs/PORTING.md "The memory of wrongs"; the view's `war_memory`), with
` So do ...` naming the parties the vassal rules bring in whose attitude it moves. A vassal deal
(an agreement or a capitulation) is permanent: its row says `permanent`
instead of a `cancellable in` count, and `cancel_deal` answers the same (docs/VASSALS.md). In a war of
conquest the row follows the enemy's capital (`Their capital: Vallus. Held: 3 of 9 turns.`; the
`players` query's `capitulation`: `{text, calc, demand}`) and, while you hold it, offers **Demand
capitulation** (docs/VASSALS.md, section 7). On the map a capital wears a crown, whose
tooltip says how long to hold it; one you hold has a ribbon with the turns held, and a prompt opens when the demand is due (the same section).

**Cities.** Double-click your city, use the button in the selection panel when your units
stand in it, or the Cities list (`F1`). In HD-2D each row pairs the settlement with its current
production. The growth column shows the turns to the next citizen, “Not growing” or “Starving”.
The city screen shows the plots of the city's radius with
their yields (worked ones green, the city's own plot gold, plots another city works dashed;
click a plot to work it or to stop working it, which turns the citizen into a specialist, as in
Civ4, and stops the automatic citizens), the citizens as tokens (on a plot, a specialist, without
work, angry), the specialists' slots by type with what each yields (a click on an open slot makes a
citizen that specialist, on a filled one makes them a Citizen, on a Citizen sends them back to a
plot, and on a specialist you chose while "Governor picks" is on hands the choice back to the
governor; greyed when the rules would refuse), "Governor picks" (the automatic citizens), food and growth, production, commerce split by
the empire's rates with each total's parts, happiness and health with the room before trouble and
their parts in the tooltips (each list adds up to its total: the difficulty, buildings,
resources, ... against the population and the rest; a city short of health loses that much food),
culture, great people, maintenance, buildings, religions and the garrison;
hurry (gold or population, with the price), draft, the emphasis flags and "Automate
production"; the queue (✕ removes an entry while there are several; the only one is replaced by
choosing another) and everything it can build with turns and production cost, each with its tooltip (a
unit's strength, moves and class, what it does). A click on a build builds it now; the + at its right edge (shown with the pointer or
the focus on the build, always for a finger or a controller) or a Shift-click adds it to the end of
the queue; a Ctrl-click puts it first. While the pointer or the focus is on a build, a dashed ghost
row in the queue shows where it would go, and moves as Shift or Ctrl is held (`city.js`
`queueGhost`, `citywork.js` `orderPlace`): a click takes the current build off (struck through) only
while no production is stored in it, else that build waits behind the new one; the unit being
trained, clicked again, goes to the end. ↑ on a later order puts it first (`order_first`), also
one the city could no longer order: the order itself moves, behind the lead orders, and no
production is lost (the city keeps what is stored in each build), except a ritual's at the head,
asked about first. The queue stays in view over the lists. The right column
has the production first (its progress, the queue, the build lists),
then the orders, the city's waypoint and the governance.

**Draft** in Orders shows a button per unit, the population spent and left, and any added
unhappiness and duration. An unaffordable unit shows its minimum city size. The Bannor can
choose among all eligible units. Other civilizations get one offer. `city.draft` gives
`limit`, `used`, `specialty` (Citizen Militia ready), `anger`, `turns`, `why` and `choices`
(unit, population, minimum, enabled). It is null without drafting rights. `can_conscript`
says whether at least one offer is legal. `do_task` with `TASK_CONSCRIPT` accepts a unit
id or name in `data1`. Omitting it or sending -1 takes the first affordable offer in
descending conscription value, ties by unit class order. An invalid or unaffordable
explicit request fails without consuming a draft.

"‹ Previous city" and "Next city ›" go through your cities. After the orders,
the city's **waypoint** line (docs/ARMIES.md, "Waypoints") with a selector: none, one of your armies
(a fleet for a coastal city), or a plot picked on the map (a pick-a-plot mode); it sends
`city_waypoint`. Then the city's garrison. A **Governance** section (docs/GOVERNORS.md) ends the
right column: "Run by
hand. Government: Despotism." for a city run by hand; otherwise "Governed. Role: Research
(proposed)" or "(overruled)" (and, under a civic that governs every city,
"City States: every city is run by a governor."); under any other civic the button "Hand to a
governor" or "Run by hand" (`govern_city`). A governed city's build lists offer only what may be an
empire order (units,
wonders, palaces, rituals; "Empire orders: units, wonders, palaces and rituals. The governor
builds the rest: see Governance below."): a click places it ahead of the governor's choice (the ghost row
has the tag "Empire order"; there is no +, since an empire order never goes to the end), an empire
order in the queue has a ✕ and the tag "empire order", the governor's orders have none. The
build prompt of a governed city has the same lists under the same note.

In HD-2D, filter the production list by Units, Buildings, Rituals or Processes. **All** restores
the full list. A filter stays selected when you change cities if the next city has that group.
Disabled choices keep their tooltips. On a small screen **Overview**, **Citizens** and
**Production** jump through the city dialog. On a large screen click directly on the map to
change the worked plots. The map hides army labels and resource pins until you close the city.

With the isometric map the screen is Civ4's city view: the map glides to the city at the largest
zoom that shows its radius, veils what lies outside it and draws the radius in gilt, each plot
with its yields and the worked ones with a citizen; click a plot there to work it or stop. The
rest of the screen stands in panels at the sides, the interface steps aside, and the camera goes
back when the screen closes (docs/ISO.md, "The city screen").

**Wonders and strongholds** (docs/CARDS.md, section 1; `app/plates.js`, `view/mod.rs` `wonder`). A
city that holds a Wonder has a mark on its plate, whose tooltip names it, says what it gives and, in
a barbarian city, `Stronghold (tier II)`. The city screen has a **✦ Wonder** section and the tech
tree's head lists the Wonders your cities hold (`✦ Wonders: Elemental Foundry (Vallus)`): your team
has a Wonder while it holds the city. The player's texts say Wonder; "True Wonder" is the code's
word. They replaced the great-person cards and their Discover action (2026-12-18). Staged saves:
`stronghold` and `stronghold-building`; shots `tools/stronghold-shots.mjs`.

**Technology discovered.** When your team learns a technology, a dialog shows its effects
and a passage of poetry. **Choose research** opens the tree after you read it. If the next
technology is already queued, **Continue** leaves the queue in place. You can reread the
verse in the technology's details in the tree.

**Empire.** **Techs** (`F6`) opens the tech tree. In HD-2D the same painting identifies a
technology in the tree, search results, the map's research button and the details panel. On
small screens the button beside the current research expands the queue, Inspired technologies
and Wonders when present. **Details** opens the selected technology.

- *Click a tech to inspect it*: the sidebar at the right shows its lane, cost and turns, effects,
  verse and unlocks, with the research and queue buttons (none for a tech known or being
  researched). A click on a unit, building, civic,
  resource, promotion, spell or ritual there opens its own pane beside the sidebar, and a link in
  that pane the next one; a trail at the top goes back.
- *Two buttons along a card's bottom edge* (`techActs` in empire.js), shown while the card is
  pointed at, focused or selected: the flask researches the tech, with what it needs first, and says
  what that takes (`6 turns`, or `3 techs · 14 turns`, at the present research; the count alone when
  the first tech cannot be researched yet); `+N` queues it, N its place in the queue. A queued
  tech says `Queued` there. *Double-click* and *Shift-click* on the card do the same, and Shift held
  lights the pointed card's `+N`. A tech known, being researched or that no order takes (`barred`:
  another state religion's, a religion's for the agnostic) has no
  buttons, and under 65% zoom none are drawn: the sidebar has both. With a finger the first tap
  inspects and a second tap on the same tech researches; a controller's A does the same.
- *Finding a tech*: the search box looks through names and unlocks; the lane buttons above the tree
  scroll to a lane; a drag on empty space pans; − , + , Fit and Ctrl+wheel zoom (40% to 100%; the
  level is remembered). The tree opens scrolled to the current research, else to the first tech you
  can research.

The tree uses columns by prerequisite depth and rows in a band per lane (`tech_lanes.jsonc`, layout
only). Each box shows its name, what it unlocks (icons, at most five with "+n"), and its turns and
cost for one you can research now, its cost otherwise, "known" for one you have; the states read
without colour too: known (a check mark, muted), researching (a progress bar with its percentage),
queued (its place in the queue in a corner), can research now (every prerequisite known: a gold
ground, name and border), not yet (dimmed). The bands (`treeLayout` in empire.js) are the lanes'
lines of development: a tech of one lane is in its band (of several, the one it is a capstone of),
a tech of none in the band of most of its neighbours ("General" for one with none), the bands
ordered to keep the lines between them short; in a band each column's techs sit level with their
prerequisites, so a line runs straight. Alternating stripes mark the bands, each named in the gap
above it at the left edge (held there while the tree scrolls). Inspiration: every tech whose
research Inspiration multiplies (an Inspired tech and the techs on the way to one) is lit violet: a
violet wash over its state's colours, a lilac rim, a glow that breathes and a band of light that
crosses it every few seconds, a column after the one before (still under "reduce motion"); an
Inspired tech also has a glowing ★. The legend has the ★ ("Inspired") and the violet ("Inspiration:
research x2") while Inspired techs are left; the head's line names the Inspired techs (each a link
to it in the tree, with its chain's turns) and the turn of the next draw ("Next Inspired draw: turn
N" before the first), its "Inspired" pointing to the keyword's reminder; the sidebar says
"★ Inspired" or "Inspired: on the way to X", and the research multipliers "Inspired ×2". The
prerequisite lines (solid: required; dashed: any one of them) are faint, those between two bands
fainter, and a line that passes columns by runs along a row gap, not through boxes; pointing
at a tech, or selecting it, lights its whole path and the techs it leads to and dims the
rest. Each tech has its tooltip. **Civics** (`F3`): each civic option with its
civics (the current ones marked, the ones you cannot adopt greyed, their tooltip saying why: the
tech, a war, an alignment, a state religion); pick civics and the screen shows the
revolution's anarchy (computed by the rules) and, when the change adopts or leaves a
civic that governs every city, "Your 3 cities will be run by governors." or "Your cities stay
governed until you take them back.";
then "Revolution!" (with anarchy, it asks first: `Start the revolution? 2 turns of anarchy.`).
**Religion** (`F7`):
the religions (founded or not; a religion's tooltip says what it does and, before it is founded,
the tech whose first discoverer founds it), their holy cities as far as you know them, your cities
with each, and "Convert" (with the anarchy).
**Armies** (`F5`, the menu's Armies), in sections: under Military State **Armies**, then
**Squads**, **Fleets** and **Garrisons**. Above them the soldiers' line and, under Military State,
the armies' and the muster pool's ("Military State" below). Each army or squad has its name
(type to rename), units, place (click: select it on the map; an army in an invested city says
`Besieged in Vallus:
moves only to attack until the siege lifts.` on the map's panel, and a move out of the city that is
no attack shows
those words in place of `No path`; docs/SIEGES.md), "Muster", "Upgrade all", "Disband" (it asks first:
its units join the garrison of the city they stand in, or walk to the nearest of your
cities they can reach, which it names, and join its garrison; it is no waypoint from then on;
disabled with the reason when there is no way to one), "Waypoint of" (the cities whose waypoint it is, with a
checklist under "Cities…") and "On
the way" (the units walking to it). An army holding a Raid order (docs/RAIDS.md, section 8) says
`Raiding Prespur.` with a **Stop raiding** button. The **Fleets** section
(docs/NAVAL.md, section 7): every fleet with its name (type to rename), ships, place (click:
select it) and the sea it is in, its wear (`Wear: none.` / `Wear: -15% strength. Enter a port to
clear.`), its **standing order** (a selector: `No standing order`, `Patrol: <sea>` for each sea
with a plot in your range, `Escort: <army or fleet>`; a move order given to the fleet ends it),
"Upgrade all", "Disband" (it asks first: its ships sail to the nearest of
your ports they can reach and are then in no fleet; in port at once), "Waypoint of" and "On the way" as an army's (a fleet is a
waypoint for coastal cities only).
The unit panel of ships offers the fleet's actions (form a new fleet, split, join or merge, disband,
upgrade all; no garrison), and a whole fleet selected shows its line with its standing order.
Below the garrisons, when there are some, **Heroes recovering**: each hero of yours that died
(docs/PORTING.md, "Changes from FFH2"), with its level, where and in how many turns it returns
(`returns to Torrolerial in 15 turns`; a ship, `returns when you have a coastal city` without one) and the Wounds it will have; then **Fallen, within
Resurrection's reach**: your other units that died in the last 20 turns (Normal speed), with their level, the
turn they died and the turns they stay in reach. A hero's death is an alert (`Donal Lugh has
fallen. Returns to the capital in 15 turns, Wounded.`), its return a message. A Wounded unit's
panel shows `Wounds: 2. Attack -40%, ...` (its tooltip: each stat's `-20% × 2 = -40%.`) and its
Wounded seal the count (`×2`). Resurrection (Life III) is cast at a choice: the list of the dead
it can bring back (`Champion, level 3, died turn 4`).
**Governors** (`F9`, the menu's Governors): the mode
line ("Government: Aristocracy. Every city is run by a governor."; under another civic
"Government: Republic. Governed: 2 of 3 cities.", the governed cities' cards, then the cities run
by hand, each with "Hand to a governor", a governed one's card with "Run by hand"); then the six
roles as priority toggles ("At most 2.
Proposed role: the first priority in this list, else Growth."), the diagnoses ("No city has role
Research.", "<City>: <order> takes 34 turns.", each city a link to it), **Empire order**
(any unit, wonder, palace or ritual, through the same city step) and a role card per city: its
role marked proposed or overruled, the six roles as buttons with its own lit, the governor's plan ("Plan: Forge,
Granary, Market"), its empire
orders with their turns (an empire order with a ✕) and what the governor builds.
**Vassals** (`F8`, docs/VASSALS.md, sections 4 and 6): the Vassals screen shows your bloc summary
(Dominions and Tributaries, total field soldiers, `Ready`/`Unready`/`Overweight` counts, the
Dominions' research, the Tributaries' tribute with its calculation tooltip, and auto-flowing spare resources & map-node mana), bloc-wide quick
switches (set every vassal's mandate or waypoint at once), and a card per vassal: readiness badge
with calculation tooltip, 1-line status, `Dominion` or `Tributary`, a Tributary's current
research, Mandate (`Economy`, `Steady`, `Mobilize`; for a Tributary with its tribute: 10%, 10%, 0%), Orders (`Conquest: Fight / Hold home`, `Raids: Active / Hold home`), Waypoint
(`Home defense`, `Assault`, `Defend`, `Support`, `Raid` with `Show`/`Clear`), a Dominion's research or a Tributary's tribute,
flowing resources/mana chips, and `Give city…` (passes a city intact, any but the capital and Carcosa). When you have
vassals, selecting any city tile on the map also shows `Vassals waypoint` quick-pin buttons
(`Defend`, `Assault`, `Raid`). Finances (`F2`) breaks out `from Tributaries` in the income
table, and Foreign Affairs (`F4`) marks rival vassals as `vassal of <Master>` / `via <Master>`.
Both the Cities list (`F1`) and Vassals (`F8`) have `Form a Dominion…`, which opens a picker of
your cities, a checkbox each (the capital disabled: `The capital cannot be given.`; Carcosa: `Carcosa cannot be given away.`), with
`Cities chosen: 2. Needs at least 3.` (or `Cities chosen: 3.`), the ruler the new civilization
would have (`Ruler: <leader>, <civilization>.`), the effect, and `Form Dominion`, disabled with the
rule's first failing reason in red above it (the `form_vassal` query, asked again at each tick).
It asks `Form a Dominion of 3 cities? This cannot be undone.` before sending `form_vassal`.
Screenshots: `docs/shots/vassals/`.
**Captured cities** (docs/VASSALS.md, section 5): taking a city asks `Captured city` before
anything is lost: `Keep` (its losses under it: `Lost: 1 population. May be lost: Library (kept
25%). Occupation: 5 turns.`), `Raze` (`The city is destroyed.`), `Return it to <player>`, `Form a
Bannor Dominion` (`Nothing is lost. Passes now to a new Bannor Dominion of yours.`; disabled, its
reason first in red, when refused: `No leader of the Bannor is free to rule it.`, `A vassal
cannot form a Dominion.`, or `Carcosa cannot be given away.`) or, with a Dominion of yours of that civilization already, `Give to <leader>
of the <civilization>` (`Nothing is lost. Passes to this Dominion now.`). Formed, the city is the new
Dominion's at once: `Vallus passes to Sabathiel of the Bannor, your new Dominion.` in the messages,
with its jump to the city. A civilization that capitulates to you becomes your Tributary. Screenshots:
`docs/shots/capture-vassal/` (`tools/capture-vassal-shots.mjs`; stages `capture-vassal`,
`capture-vassal-give`, `capture-vassal-noleader`, `capture-vassal-carcosa`).
**Finances** (`F2`, or click the
commerce split in the top bar): each commerce's share with `−`/`+` by Civ4's step (only the ones
you may change; gold takes the rest), and the gold per turn by its parts, as in the gold's tooltip.
**Diplomacy** (`F4`): every player you met, by their leader's portrait (war or peace, open
borders, pacts, vassals, attitude with its reasons as its tooltip, alignment and state religion,
score, your deals with them; your own alignment and state religion above the list) with "Trade…"
and "Declare war"
(it asks first). Each playable leader has a portrait, a half-length HD pixel-art painting
(`tools/m7/leaders.py`), also shown at the top of the trade screen, on a deal offered to you, on
the question to take over a civilization that appeared and by each candidate of a vote. The trade
screen lists what each side can give (refusals greyed with Civ4's reason; technology is in no
deal); click items into the deal
(gold with an amount; peace, open borders and pacts go both ways, so they are greyed on both
sides when either side refuses them), "Propose": the AI accepts or declines at once. Each item
shows the points the AI puts on it (+ for what it gets, - for what it gives; gold per piece;
"swap" or "no value" for an item it puts no price on; the tooltip says how the value is counted,
a resource or gold per turn, a lease, over 10 turns). Under the tables: "Total offered", "Total
requested", and whether the proposal will be accepted or refused, with the reason when a rule
rather than the totals decides. With only your side filled the deal is a gift: the summary gives
the current value of your gifts, this gift's value, the relations it brings (+1 per tier of 150
points, at most +3, for 30 turns) and the tiers. With only
their side filled it is a demand: the most they would hand over (nothing unless your power is at
least 1.5 times theirs and one of your cities is within 16 plots of theirs by land), what you ask,
and the effect if they pay (-1 relations for 30 turns, no further demands for 10 turns).
Resources and gold per turn are leases: the deal goes on until it is cancelled, which either side
may do after 10 turns (the deals column: "Cancel", or the turns left); the AI reviews its deals
with you from 20 turns and cancels one it would no longer make, saying why.

**Leaders speak** as in Civ4's diplomacy screen, with FfH2's own lines for each leader and,
unless the game was started with "Vanilla experience", lines their civilization has for yours
(`data/text/barks.md`: every civilization to every other, at each of the moments below). The trade
screen opens on the leader's greeting (by its attitude towards you; sometimes, as in Civ4, a word
about its worst enemy or a boast about its army), or on its refusal to talk (at war, until it is
ready for peace); the leader answers each proposal: thanks for a gift, its line for peace made or
refused, a deal welcomed or turned down, a demand rejected. A leader also contacts you, in the
leader screen: when you first meet (answer "Let's make a deal…" for the trade screen, or
"Farewell") and when it declares war on you ("So be it."). Those moments show when they happen, or
at the start of your turn when they happened in the AI turns; loading a game shows the moments
of its turn and the one before again.

**Options** (the gear; the title screen's Options too), in sections: **Game** (the player options
`set_option` changes: quick moves, no unit cycling, wait at the end of the turn;
a refused change puts the box back and says why; without a game, a note), **Battles** (remembered
by this browser: "Battles fought against you": Watch, the default, Report, or Turn report only, see
"Engagement combat"; "Your attacks": Watch or Report, the battle plan's switch), **Map** (the
renderer: HD-2D, the default, or flat; where the HD-2D map cannot run, a line says that the
isometric map is drawn in its place, and why), **Screen** (on a phone only; below) and
**Sound**. Music is off until you enable it. The browser remembers the switch, volume and
in-game selection. Choose the electro swing mix, instrumentals only or a single recording.
The title screen has its own music. Browsers without Web Audio show
disabled controls. See [Music](MUSIC.md). Options ends with **Debug tools…**, the only way
to the Tools dialog.

**Tools** (Options → Debug tools…): **Debug reveal** (the whole map and every unit and city; the top
bar says DEBUG REVEAL); **Armageddon counter…** (sets the counter, 0 to 100, on your turn:
`set_armageddon`; the HD-2D map's light and land follow it, docs/HD2D.md §6); the **Inspector** (the rules engine's own data of your unit, group, city,
player or team, and of anything under debug reveal, plots too; an info entry by kind and index);
**AI autoplay** (the AI plays your civilization for N turns, then you have control again; while
it runs the top bar counts the turns left and "Stop" ends it: you have control at your next turn);
**Spectate** (below); **Take over…** (play another slot of an AI-only save); **Raw request…** (the
raw request box). From the title screen (no game) it lists only Take over… and Raw request….

**Help.** What a choice does is in its tooltip, as Civ4 shows it: one box that follows the pointer
(or the keyboard focus), stays inside the window, and keeps the help's icons, colours and lines.
The help texts are written by the server from the rules' tables (`src/view/help/`, ports of
C++ `CvGameTextMgr`): what a tech brings you (`setTechHelp`, with your own units and buildings and
only what you cannot do yet), what a civilization, a leader and a trait bring (`parseCivInfos`,
`parseLeaderTraits`, `parseTraits`), and what every building, unit, promotion, spell, civic,
religion, project, specialist, process and resource does and requires (`setBuildingHelp` with
`buildBuildingRequiresString`, `setBasicUnitHelp` with `setUnitHelp`, `parsePromotionHelp`,
`parseSpellHelp`, `parseCivicInfo`, `setReligionHelp`, `setProjectHelp`, `parseSpecialistHelp`,
`setProcessHelp`, `setBonusHelp`). Those are static: what the type does anywhere, as the
Civilopedia says it, not what it would add in a given city. Their requirements are written
plainly, since nothing is known to be unmet (Civ4 colours only those a player lacks); a screen
that knows the player says which it lacks (the civics screen, above the civic's help). Where
FFH2's help says nothing of a rule the game checks (a building's religion or coast, a religion's
alignment and what it unlocks, a resource's affinities), ffh-play adds the line. Every field of
every table is either described or listed as not shown, so a new field cannot go unsaid. Built
from the data, they follow the rules as they change. Each appears wherever its type does: the
build list and the buildings of a city, the unit panel's actions, the promotions and spells
dialogs, the civics and religion screens, the trade table, the map's resources.

**Rules stay out of the screens** (the owner's call, 2026-11-03). A screen holds the state and the
decision at hand; a rule (how something works, true in any game) is a tooltip on what it explains,
or, for a screen's whole system, an article of the help display behind the dialog's (i): the
crusade dialogs, the Armies and Governors screens. A decision's option shows
what that choice brings (an event's effects, a tech's help, a cost); the rules behind it (what a
settlement is, who gets a returned city) are its tooltip (the option's `tip`).

**Watching the AI.** Tick "Spectate the AI" in the new-game screen for an **observed
game**: an AI-only game (the AI plays every civilization, also the one you pick, which is the one
the view follows first) watched with the whole map shown. It is the game `ffh autoplay` plays
with the same settings, move for move (`ffh-cli`'s tests check it at every turn boundary), so
what you see can be replayed by the AI's developers. The top bar has ▶ Play / ⏸ Pause, ⏭ Step
(one turn), the pace (Fast, Normal, Slow, Very slow: the pause between two turns, remembered by
this browser), **Follow** (the civilization whose gold, research and score the top bar shows; its
stacks are drawn as yours) and **⚑ Flag** (on a phone, a row of their own above the bottom
bar). Nothing can be ordered: a click on the map shows the
plot in the side panel (each unit with its strength, health and level, the AI's role for it and
its group's orders, and a line for the stack: how many units, how many can fight, the strongest,
the owners), commands are refused, and Next turn (Enter) plays one turn. After each turn the map
marks where that turn's fights and captures happened (a crimson ring with a cross: a unit died; a
dashed amber ring: a retreat; a gold square: a city captured or razed; the hover tooltip and the
side panel say what), and the minimap shows every stack of 2 or more units as a dot in its
owner's colour, larger for 5 and for 10 units or more. Messages has every civilization's messages with
their sender (a box narrows them to the followed one); combat messages give the attacker's odds,
and ⌖ shows the plot on the map. The game is over when it is decided (a victory or the turn
limit: where `ffh autoplay` stops too). Tools → AI autoplay… plays many turns at once (the top
bar's Stop, or Pause, ends them after the turn under way). An autosave of an observed game loads
paused, as observed (one taken during such an autoplay goes on with it); so does any other
AI-only save (Take over… plays one of its slots instead).

Tools → Spectate in a game of your own still lets the AI play your civilization too, one turn at
a time with debug reveal on (Stop gives you control back). That game has a human player, so it
is not an `ffh autoplay` game: its flags quote its journal instead of its settings.

**Flags.** When play looks wrong, flag it: F with the mouse over the plot, ⚑ Flag in the top bar
(the plot in the side panel, else the next one clicked), "⚑ Flag this plot…" in the side panel,
or ⚑ beside a message. Watching pauses after the turn under way, you add a note, and the flag is
saved as a line of the game's `flags.jsonl` and copied to the clipboard as text for a bug report:
the plot, the turn whose moves are on screen (observed, the turn that just ended; at your own
turn, the previous one), the units on the plot and next to it (ids, owners, groups, the AI's
role, orders, hit points), the plot's combat and capture messages, the build (the commit; also
under Game files), the game's settings, its checksum, and the commands that replay that turn with
the AI's trace on for the player involved:

```
FFH_AI_TRACE=3 ./target/release/ffh-play observe --setup '{"seed":3,..,"observe":true}' --to-turn 58 --plot 12,34
FFH_AI_TRACE=3 ./target/release/ffh-play observe --load saves/game-3/flags/flag-1.ffhsave --to-turn 58 --plot 12,34
FFH_AI_TRACE=3 ./target/release/ffh autoplay --seed 3 --civs 4 --size WORLDSIZE_SMALL --turns 59
```

The first replays the game from its settings, the second from the save at the start of that
turn, which the flag copies to `flags/flag-N` (the autosaves keep only the last 20 turns, seconds
of watching at the Fast pace); both print each turn's checksum (the last is the flag's) and the
units at the plot. The third is the same game in `ffh` (docs/AI.md, "Tools"). The trace lines of
that turn are tagged `[t58 p3]`. A flag in a game with a human player quotes `ffh-play replay
JOURNAL --from flags/flag-N.ffhsave --to-turn T` instead (pinned only when that autosave is
this session's: after a load, an earlier session's autosaves do not replay with its journal). The Flags tab of the bottom panel lists
the game's flags (⌖ shows the plot, "record" the text, "copy" copies it) and the map marks them
with numbered pennants; Load lists the pinned saves as `flags/flag-N`. On the static site the
files stay in the browser: the copied text is the report (its settings replay the game).

**Saving.** Save asks for a name and writes it to the game's directory; the game also autosaves
at every turn boundary (`auto/T0057` is the end of turn 57; the last 20 are kept). Load lists
every game directory with its saves (yours first, then the autosaves, newest first).

**When something breaks.** If the rules crash, the page shows the message and a bug report
(the last autosave, the journal and the `ffh-play replay` command that reproduces it; Copy puts
it on the clipboard) and offers to load the autosave: the server stays up. If a turn does not
finish (the watchdog), load an autosave. If the page loses the server it says so and retries;
a reload is always safe, also in the middle of a decision.

**For testers.** `ffh-play serve --assets crates/ffh-play/assets` serves the client from disk,
so an edit shows on reload; the art then comes from `crates/ffh-play/web/art` too (the
directory beside the assets: its modules, and the sprite bundle made on each request), so an
edit to a sprite file shows on reload as well. `window.ffh.mapView.art.stats` has the last
frame's times by phase and the chunks drawn. `ffh-play stage capture|attack|automoves|load|trade|diplomacy DIR` writes a save at a
staged situation into `DIR` (put it under the saves directory, e.g. `saves/staged`, then load
`staged/capture`): `capture`, a warrior next to an undefended enemy city (moving in raises the
keep/raze dialog); `attack`, a warrior next to a barbarian warrior (the odds tooltip, an attack);
`automoves`, one unit waiting while another has a long move queued (skip the first: the second
moves on, Civ4's AutoMoves); `load`, a warrior and two triremes in a coastal city (Load asks
which trireme); `trade`, a civilization met at peace with gold trading and 100 gold on each side
(Diplomacy, Trade…: a gift of gold is accepted); `diplomacy`, an AI leader that has just met you
and then declared war on you (loading it shows both leader moments; it then refuses to talk). It writes only `DIR/KIND.ffhsave` and its sidecar (no journal, no autosaves), so
`DIR` may be a game's directory. `ffh-play stage sea DIR` writes the sea (docs/NAVAL.md): a coastal
capital with the plots within 16 revealed, a Trireme next to it (in range), a Trireme just out of
range with 14 turns at sea (worn), a Warrior in boats and a Warrior on land beside the water; at
war with the other civilization, every sea the capital touches held by its patrols (the capital
blockaded), the nearest other sea held by a patrol of yours, the next contested, and a Galleon of
yours whose lane is cut. `ffh-play stage rituals DIR` writes the world rituals (docs/CARDS.md):
you play the Hippus with two cities, the capital building Ritual: Warcry (37% done); of four other
civilizations three are met (one building its ritual, one with its cast pending, one idle with one
completion, its cost doubled) and one is not (building its ritual); the log holds the `began`
messages. `ffh-play stage rituals-pending DIR` is the same with your Warcry pending and
no ritual queued. `ffh-play stage offer-seal DIR` and
`offer-contract` are the offers to play another civilization: a seal about to be corrupted, and Hyborem's
Contract complete this turn; `prophecy` is a follower of the Order with a squad on a failing seal (shots of all
three: `tools/take-over-shots.mjs`). `ffh-play stage tithe DIR`: you play the Calabim (two cities, two Vampires, no
rival named), three civilizations met (two at peace, one at war), one not. `ffh-play stage
ritual-civ:CIVILIZATION_X DIR`: a duel as X with its ritual's tech, a charge held when its ritual
leaves one, and its ritual actions offered (the Lanun's storm raised, a Khazad tunnel with a warrior
on its end, two Doviello warriors). `ffh-play stage ritual-due:CIVILIZATION_X DIR`: the same, but
instead of the charge the ritual stands 1 production short in the capital, completing at the end
of the turn (Wellspring's placement then opens by itself). See
"Testing the browser client" below for the checklist.

**Engagement combat** (docs/ENGAGEMENTS.md; always on: the game's land combat, not an option). An
attack by land on a land plot is one formation battle: each side's line on a grid of three rows by its
lanes. In the browser:
- **Attacking.** The tooltip over an enemy plot next to the selection says it is a battle ("Battle:
  5 of yours can fight, against 3 defenders"; the odds beside it are the duel's of the strongest
  pair, a rough guide). A right-click there (a second tap on a phone, `A` on a gamepad) starts
  the battle at once (a `move`, in the rules' formation; the owner's request, 2026-12-13: battles
  start automatically). Under Military State a direct attack uses the selected
  army, group, garrison or hero squad when it can fight. With several eligible forces
  selected, the strongest formation attacks. Shift+right-click with an army
  or stack, or a click on the gold disc with a 3 x 3 grid beside the crossed swords on the HD-2D map
  (a tap on a phone; `MapView.planAt`; there only when the battle can be fought now, and not when
  zoomed out so far that a plot cannot hold both, on a phone wherever a plot is drawn less than about 62 px wide), opens **the battle plan**, where you can choose the attacking force
  and inspect the forecast. **Edit formation** (`F`) opens the squad board of the attackers' tile over the plan for a group's
  or a garrison's squad, and the forecast is made again when it closes (not shown to a controller,
  whose focus stays on the plan). Attack (or `Enter`) sends `engage` (an attack that declares war says
  so on the button), Cancel (`Esc`) leaves the map as it was (not once the attack is on its way:
  the battle's screens take over from the plan). Shift+right-click on any other plot lays a
  waypoint as before. Over a plot further away, or next to units that have used their moves or their attack,
  the tooltip says "Battle on arrival" ("once they can attack") with the selected units that could
  fight there, and the path's odds chip stays; a right-click sends the move, and the battle on
  arrival uses the formations present when the order reaches its target. A lone unit's
  attack, and every attack at sea or by air, goes as before.
- **Every battle you fight opens the battle screens** (the owner's request, 2026-11-03). Your
  attacks are watched or go straight to their report as you chose on the plan (its Watch / Report
  switch, also in Options → Battles as "Your attacks"): an attack made from the plan goes on to
  them, an attack without the plan (Shift, a move, a move order that attacks) opens them when it is
  made. The battles fought against you during the other players' turns open when your turn comes,
  oldest first, one after the other (the deferred popups wait for them), as Options → Battles,
  "Battles fought against you", says: Watch (the default), Report (straight to each report), or
  Turn report only (no screen opens; they stay in the turn report's Battles list and under
  Messages with their links, and the map markers stay). With more than one queued, the battle and
  report screens say "Battle 2 of 5" and offer **Skip the rest** (this one closes, the rest count
  as shown and stay in the turn report). A battle whose log cannot be loaded says so in a toast
  ("Battle at X could not be loaded. It is listed in the turn report."). The other messages of an attack (the city captured) wait
  until the screens close, so they do not tell the end before the replay does; a city's
  keep-or-raze question still comes at once, as the engine asks it while the attack is made.
  After a load or a reload, the battles of the turn so far are not shown again by themselves; nor
  while you spectate or observe (the AI plays your slot). The struck plot flashes (from the
  battle's report: several units may fall at once). The battle's message under Messages and the
  turn report's **Battles** list (your battles since your last turn began, against you too) have
  **Watch** and **Report** links. A marker sits on the plot's top-right corner for this turn
  and the last (crossed swords: a gold rim for a battle won, azure held, crimson lost or
  repelled; drawn at 32 px tiles and up, inside its plot): a click on it watches it again, a click
  elsewhere on the plot selects as usual. A battle older than the kept logs shows its summary
  only.
- **Units.** The unit panel shows the row the lead unit prefers in a battle and what it does there
  ("Front: 2 strikes"), its ATK, DEF and HP in a battle (the view's `engage_*`). The help of first
  strikes, withdrawal, collateral damage, Blitz and combat limits on a promotion adds what they
  mean in a battle. The Stack attack player option is ignored (Options does not list it).
- **The Unit Card** (`app/unit_card.js`; the owner's requests, 2026-11-21 and 2026-11-24: one
  standard card for every unit, laid out to be read at a glance instead of a list of bullets). It
  is the dialog a portrait on the isometric and HD-2D maps' selection card opens (`openUnitCard`:
  the unit's name as the dialog's title and not again in the card, each promotion's help as its
  tooltip, the reminder boxes in a column beside the card on a wide window and under it on a
  narrow one, the body scrolling with Close in reach; Close, Escape or × close it), the tooltip of
  a unit on the classic interface (the unit list, the panel's battle line) and on the squad boards,
  and the tooltip of every unit type (`infoTip("UnitType", ..)`: the production list, the tech
  tree's unlocks, the portraits, an upgrade order). One layout for both, top to bottom, a part
  with nothing to show left out:
  - *Header*: portrait, name, and a line: a type's `Tier N · unit combat · M moves` (a ship's
    strength too); a unit's `Level N · M/M moves · unit combat` over its battle HP and XP bars.
  - *Nine tiles*, always in this order: HP, ATK, DEF, MAG, MDEF, ACC, EVA, CRIT, SPD (one the
    unit does not use greyed with "—"); five and four under 600 px.
  - *The attack table*, `Attacks by row · a crit deals 150%` (with `N rounds a battle` after
    `Attacks by row` when a battle has more than one round): a line for the
    front, middle and rear row with the attack (the action, a caster's spell or `Magic bolt`, then its pattern and
    `Splash` as keyword words), how many per battle (per round when a battle has more than one), the chance to hit a target with no evasion
    (`always` for a spell), the crit chance, and the damage of one hit against three reference
    defences (`Damage vs DEF 20 · 40 · 80`, `vs DEF / MDEF` when a row casts; `heals N` for a
    heal; `varies` for Wonder). The row with the most actions is gilt and marked `best`; a unit in
    a squad has its row between gold lines and marked `stands here`, with a red line when it does less
    there than in its best row. Under it: the charms and hexes a caster knows of its damage spell's tier
    or above (`Opens with:` the first of them, which it casts as the battle opens), its heal spell.
    Each column is as wide as its widest cell and the attack's name has the rest, so the heads
    are kept narrow: `Per` over `battle` on the two header lines, `Damage vs` over `DEF / MDEF`
    when a row casts. Under 600 px there is no room for the attack's column: a row takes two
    lines, its attack over its numbers.
  - *Sections*, a label and its lines each, in two columns on a wide window: `In battle` (its
    damage against kinds of unit, target preference, withdrawal chance, combat
    limit, collateral damage), `Bonuses`, `Traits`, `Availability`, `Requirements`, `Production`,
    then `Abilities` (its spells, as chips), `Upgrades to` and `Starts with` (a type's free
    promotions). A unit on the map shows only its type's battle lines, labelled `Its type in
    battle` (the tiles and the table are the unit's own, its promotions counted; these lines are
    not: a promoted unit's withdrawal chance may differ), and its own
    `Promotions`.
  - A unit's state as chips (army, activity, squad), the caller's lines, a type's strategy text (three lines of it at most), and what a click does.

  What an action reaches and what a pattern does are never written in the card: they are its
  keywords (Strike, Charge, Stab, Shoot, Spell, Bombard, Heal; Volley, Pierce, Sweep, Cleave,
  Trample, Splash; Withdrawal, Combat limit; Large), whose reminders stand in the
  boxes beside it (below it under 600 px).

  The server computes every number (`src/view/unit_card.rs`): the same battle sheet members flat
  on a view unit (the unit as it is, where it stands) and as `battle` in the data's `UnitType`
  entries (a fresh unit of the type with its free promotions, no civilization, trait or city
  promotions), both through the rules' own functions (`engagement::stats`, `formation`), so a
  type's card and a new unit's agree. `engage_rows` holds each row's `{kind, n, pattern, splash,
  spell | bolt, hit, crit, dmg, heal}`; `dmg` is `formation::mean_damage` of the unit's attack (a
  spell: its magic, times the spell's power) against `card_ref_defenses` (the data's `defines`),
  before the 80-120% roll, a crit, the ground and the pair's percentages. The type's lines come
  from the one builder of its help text (`view/help/unit.rs`: `effects` for the other screens,
  `card` for the card's `sections`, `abilities` and `upgrades_to`).
  `node tools/unit-card-shots.mjs --bin <built>/ffh-play` takes the shots in
  `docs/shots/unit-card/` and fails when a unit type's card does not fit a 1366 x 768 window (a
  hover tooltip cannot scroll). That part runs over the isometric map in the HD-2D map's dress
  (the `hd2d` class set by hand): the card is the same over any map, and behind the HD-2D map
  drawn in software its thousand calls to the page took hours, not a minute. It passes
  (2026-11-29: the tallest are the High Priests, 743 px). In the isometric map's own skin, whose
  lettering is wider, nine cards are 9 to 57 px over, from long lists: the Demagog (825 px: a
  `Unique Unit for` line for each of twelve civilizations and barbarian states), the Flagbearer
  (805; both have lost eleven of those lines since, civilizations that cannot train them, and
  were not measured again), the lizardman Druid (796), the High Priests of Kilmorph, Leaves and the Overlords and
  Yvain (777), the Eater of Dreams (774), the Vampire Lord (767).
  Open: (1) the production list's card is the type's, without the promotions a unit built there
  would get (its civilization's race, the leader's traits, the city's buildings): an Elven
  Horseman comes out with ACC 95 where the type's card says 90; (2) a unit's card should state
  its own battle lines, not its type's; (3) at a phone's width (`--fit-window 420x860`) about
  half of the type cards with their reminder boxes are taller than the window, and a tooltip
  shown by a tap does not scroll either.

**The battle screens** (formation battles, phase 6 revision 4; the owner's prototype's
battlefield). They open from the game as above (the plan from an attack, the battle and the report
from a battle's links and marker), through the engine's `engage_preview`, `engage` and `battle_log`
(`apiSource` in `battle.js`); a dev entry opens them over a fixture, `?battle=field` (`&press=1`:
the fixture answers as an assault that may press on once; or `forest`,
`hills`, `city`, `raid`: a city that falls). In an overlay over the darkened map, scaled to fit
the screen, the two lines face each other on one battlefield. Each half uses the terrain of its
plot. The renderer chooses meadow, straw, frost, ash or ruins for land and falls back to M7 tiles
for water and unknown terrain. A city gate behind the defenders shows their civilization.
On portrait and square screens, the two leaders and the objective sit above the battlefield.
The force picker, battle log and orders use the full width below it on their respective screens.
With an army among the attackers, **Attack with** offers one portrait per army, hero squad, and
squad of a group or garrison. Under Military State the selected force opens first when it can fight. The player can choose a different force
here and see its formation and updated forecast before committing. The game selects an army's
soldiers for this battle. Hero squads keep their hand-set positions.
The plan leaves room for a city's gate and the replay keeps the full width of the action in view.
Tap a fighter in the plan to see its details. You can rotate the screen during a replay.
The lines stand side by side (the owner's pick of
the battle-look spike, 2026-11-29, from before/after clips: the attacker's line on the left facing
right, the defender's on the right facing left; ranks are columns, Rear, Middle, Front | Front,
Middle, Rear, and lanes are rows, lane 0 at the top, a lane at the same height on both sides; a
no-man's-land between the two fronts with the gold contact line down its middle; the M7 sprites
face only the two lower diagonals, so on the isometric diamond before it the defender could not
face its enemy and a blow across lanes crossed the crowded centre; the ground runs out into the
dark round it, with its scenery: the trees of a forest or jungle, the city behind the defender's
rear column, rocky outcrops on a hill of grass or plains; how it looks: docs/ISO.md, "The battle screens"): **the plan** (both
lines in their actual formations with only visible enemies shown;
the board is never edited by hand: it takes no drags, a click on it moves nobody, and there is
no Auto-arrange; each unit's HP bar and its chance to fall (a skull and the percent, the chip red
over 50%); a tooltip over a unit says what it
is: A, Dv, HP, speed, its actions in each row and whom they reach, its spell, its specials, its
chance to fall, that it starves (in an invested city, docs/SIEGES.md); with no army attacking,
a list of the units sitting out this battle; the slots and lanes of each side
and why; the ground (Hills, Forest, City, Open ground: its rules as each name's tooltip); the
chance to take the tile or city above the chance to wipe out the defending line, with portraits
of the defenders waiting behind it. The loss bars compare each side's expected losses with its line
size. The panel also gives the chance to win this battle and the risk of losing your whole line,
and the units starving in an invested city on either side ("Starving: 2 of yours, 0 of theirs:
-25% damage dealt."); on a city, which battle of its assault the attack is, `Assault: battle 2 of
3.`, the
rule as its tooltip (docs/ENGAGEMENTS.md, "Pressing on at a city"); Watch or Report after the
attack; Attack or `Enter`), **the battle** (the log played
one action at a time as a snap, the owner's pick of the battle-feel spike, 2026-10-31: every
unit breathes; with the punch pack of 2026-11-29 (the same pick: all key frames, no narrator's
line) a melee attacker dashes in over 70 ms, afterimages behind it, to stand in front of its
target on the target's own lane, so every melee blow reads across the screen.
Shots and heals have a 20 ms lead. A spell gathers at the caster's hand.
The actor holds the pose for the action in the log through impact and return.
A Horse Archer shoots with a bow, charges with a lance and draws a blade for
a close strike when the terrain breaks a charge. The pair appears above the field with an
ink outline, and everything staged freezes for a hit-stop (130 ms on a crit, 110 on a kill, else
60 to 110 by the share of the target's HP the blow took, x0.8 for a plain ranged hit; none on a
miss or a heal) under a four-point star at the contact, the struck in a full white flash; on crits
and kills its first 80 ms are an impact frame (the field under a flat dark, a burst of wedges from
the contact point, gold on a crit, red on a kill, the attacker a solid ink silhouette, the struck
solid white ones); at the release the struck are knocked along the blow (5 to 19 px by the blow,
more on a crit or a kill), the sparks start and the shake runs along the blow's line (its size by
the blow, at most 10 px, 260 ms); the slash is gone 160 ms after the release, the number's size
goes by the blow (24 to 40 px), the blow's hard-edged marks are drawn on the sprites' pixel grid
(an offscreen layer at 1x) and soft light stays smooth; a held beat of 0.5-1.1 s (the stop added
to it) with embers drifting, then a quarter-second ease back. Crits hold longer and kills hold, the
death playing after the return (a unit without a death strip flashes white for 90 ms, then breaks
up into 3 x 3 px blocks from the top down, blown away from the enemy, by 700 ms, and leaves its
remains, a dark flat silhouette on the ground under its dimmed ring, in the watch screen and the
report); on crits and kills only the rest of the field drops into a shade round the pair (after
the impact frame), and on a melee crit or kill the pair is drawn at 2x for the held beat (the
close-up, the owner's pick of 2026-11-29: crits and kills only, on every strike it read as busy
in a 9 v 9; a cut to 2x on the contact frame and a cut back when the return starts, the pair, its
marks and the impact frame scaled about the middle of the pair, moved down or in as far as its
heads and the number need to clear the panels, its HP bars under its feet at 2x; splash targets,
ranged blows and reduced motion stay at 1x); the camera moves once (2026-12-07): the screen opens on the
plan's whole field at 1x and eases in over 0.9 s, before the first action, to 1.5x (4/3 at a city, moved
toward the city so it stays in the frame), the field between the side panels and the log; a battle
replayed from a later event, and reduced motion, start there; an HP bar shows the part a blow took
in cream for
380 ms, then it shrinks away over 240 ms. CRITICAL and SLAIN appear under the numbers. A miss cuts
to a held dodge pose, a heal glows and a shooter holds its release on its cell.
The projectile lands over the flinching victim, or in the space a dodging target left. A volley
marks each target. A blast covers the group. The shot depends on the attacker (arrows, bolts, stones,
knives, fire, webs and others in `RANGED_CARDS`). A battering ram stays on its cell while its
iron-capped head drives into the target (`UNIT_CARDS`). Every action but a plain strike or shot
names itself on a
plaque at the top of the field, from its start through its hold ("Charge", "Bombard", "Fireball", "Magic
bolt"; a charm's name is over its units instead); a damage spell winds up for 0.46 s on its
caster's cell (the
field dims, a rune ring draws itself round its feet, it lifts and raises its hands, its element
gathers to them
as an orb swells and crackles there, and the orb collapses into a flare as the spell leaves; the
owner's pick of
2026-12-09 from four wind-ups tried), flies by its look (the view's `spell_fx`: the damage
type's element, else the sphere's; a fireball arcs, an ice lance or a wave goes through the line, a
skull weaves,
a vine lashes out, lightning forks from target to target, holy light and stars come from the sky)
and lands as
its element on each unit it struck (flames, ice shards, a bolt from above, rising souls, a pillar
of light, thorns, a splash, a star; an impact card in `app/fx/spell_<look>_*.png` when there is one:
fire, frost, lightning, death, holy, nature, water, arcane (the magic bolt too) and starfall,
anim-sprint/lib/gemini_cards.py); a charm or hex cast as the battle opens winds up the same way and
lands on every
unit it charmed at once (a ring and motes rising for a charm, closing down and sinking for a hex,
the spell's
icon over each), its name and effect over them ("Quicken", "+10 evasion, +5 speed"), its line in the log
("Mage casts Quicken on Champion, War Elephant: +10 evasion, +5 speed."), and each unit keeps a
mark left of
its HP bar while it lasts, which is the rest of the battle (a hex that only makes its units skip
actions wears off with their last skip; an arrow up in the spell's colour, an arrow down for a hex;
`battle_spellfx.js`); a bombard lunges and its blow lands as one held
image (the impact card, `app/fx`: the rubble arrives fast over the target, brakes hard, holds and
fades, larger over a splash's group, as described in anim-sprint/ANIMATING_UNITS.md under
"Impact cards and key poses"). For a shot, a Ranger sends its hawk or uses its primary's
weapon. For a strike, it closes the distance. Splash targets react together. Knock-back moves
the target back one row during the return. A unit that escapes leaves the field afterward.
Reduced motion turns off shake, the impact frame and the close-up. Each side shows its
standing units, with its flag, its leader's portrait and name, and its role (**Attacking**, at the
top left, or **Defending**, at the top right). On contact the leader whose unit
takes damage or leaves the line looks dismayed, and the other looks smug. A clean dodge
reverses the reaction. A heal or friendly charm cheers just its own side. The regular portraits
return between blows at 1× and 2×. Stepping holds the expression, as do fast cuts until the
next impact. The verdict shows the winning and losing expressions, or neutral faces on a draw,
and the report keeps them.
These extra portraits (`app/fx/leader_<key>_{smug,dismay}.webp`) cover the main roster.
The log beside the field is a ticker of its last
lines (More, or `L`, opens it whole; the choice is kept), under pass headers ("Pass N": a battle is
one round; round and pass headers in a battle of more rounds), a unit's speed before its line,
an action's line on its contact frame (a starving side's line before the battle, "Starving: Axeman,
Archer: -25% damage dealt.", with "starving" over each of them); play/pause `Space` (the action
freezes where it is), step
`→`, skip to the report `Esc`, speeds 1×, 2×, 4× and 8× (`1`-`4`; every battle opens at 1×); played
through, the report
follows) and **the report** (the battlefield where the battle ended, the result in a banner at the
top, whether the plot fell, each side's fallen, escaped and standing with their
portraits, and the whole log. When reserves still hold the tile with the line, the bottom panel
shows both counts and up to two portraits per group. It uses the report's fighters and recorded
pushbacks. If the split cannot account for the total, the panel shows just the recorded count.
Replay (with the same four speeds beside it: it plays at the one picked), Continue and, after an
attack on a city just made from the plan whose squad may attack it again this
turn, **Press on** `P`, here and at the watch screen's end: the plan of the next battle opens).
While the overlay is open no key reaches the map: the game's own hotkeys (the F-keys,
`Ctrl+S`, `Ctrl+L`, `Ctrl+1`-`5`, `Tab`, `Backspace`) do nothing, the browser's other keys keep
theirs. The
modules: `battle.js` (the overlay, the keys, the sources; the viewer's preferences are kept by
`engagements.js`),
`battle_plan.js`, `battle_watch.js` (the replay's clock and timeline), `battle_snap.js` (the
snap: each action's timing plan, roles, poses and drawing over the stage), `battle_spellfx.js` (the
spells' looks, windups, flights, impacts and charm marks), `battle_ambush.js` (an ambush played out before round 1), `battle_report.js`,
`battle_stage.js` (the battlefield, the figures and the effects; the anim-sprint strips in
`app/anim/`), and the pure `battle_log.js` (the protocol's shapes in its header, a formation's
cells, the log folded into states and lines, the words of the rules by their codes);
`battle_fixture.js` is the fixture, made by `assets/test/make_battle_fixtures.mjs`
from the owner's prototype (`assets/test/fixtures/proto/`: its engine and sample armies, not the
engine's numbers).

Invested cities (docs/SIEGES.md): the banner and city panel show the siege
turn, Hunger or Starvation, and relief progress. Investment needs 3 adjacent visible enemy land
soldiers and at least half the defending land combat units, rounded up; animals do not count.
An open harbour prevents siege turns. Hunger stops every kind of healing; after two turns,
Starvation takes 10% HP per turn down to 25% and reduces battle damage by 25%. A city's guards
take no Starvation damage (docs/SIEGES.md). Two consecutive city-owner turns without investment clear the counter; the first only
pauses it. Movement previews name any investment the
move ends. Past Hunger, **End the siege?** asks before moving; Cancel preserves the force's
position. The `move` and `mission` commands resend with `confirm_end_siege: true` to accept the
`end_siege` confirmation. Staged saves: `siege-hunger`, `siege-starvation`, `siege-relief`,
`siege-attacker` (in the first three the human's defenders are an army, held in the city:
docs/SIEGES.md, "Armies held in an invested city").

City guards (docs/SIEGES.md, "What the player sees of a guard squad"; `src/view/guards.rs`,
`app/guard_view.js`; shots in `docs/shots/guards/`, `tools/guards-shots.mjs`; staged save
`guards`): every visible city entry of the view and the city query carry `guards` (`{type, name,
alive, of, hp: [percent of each living guard's HP], max_hp, defense, muster: {percent, per_turn,
turns, stopped: null | "besieged" | "occupation" | "full", text}}`; the city query adds `text`,
`calc` and `reminders`), a guard's unit entry `guard: true`, an Armies-screen garrison row
`guards` (the guard units' ids). The plate draws a pip a guard place, the city screen the chip
`Guards 4/5 · Wall Guard`, the plot tooltip `Guards 4/5`. Guards take no orders: a selection of
guards has no action, the end-turn gate and the unit cycle skip them, and every command that
names one is refused with its reason (`City guards cannot move.` and the like). In the squads
protocol a guard squad's body is its city's guard squad (`{city} guards`): read-only, never a
target of `squad_move` or `squad_auto`.

Raids (docs/RAIDS.md, section 8; `src/view/raids.rs`, `app/raids.js`; shots in
`docs/shots/raids/`, `tools/raids-shots.mjs`): with a whole land army selected on the
countryside of a city you are at war with, the unit panel's army actions offer **Raid <city>**
(its tooltip: `Take: 18 gold a turn at 50%.`, that the city's squads sally under its posture,
and the take's calculation), or show it disabled with the rules' reason; a raiding army offers
**Stop raiding**, its line says `Raiding Prespur.` (unit panel, Military screen, which has a Stop
raiding button too). Any disabled action with a reason, of
any kind, shows it first in its tooltip. A raided city, for both sides while it is visible:
`Contested`, `Overrun` or `Stripped (12 turns)` after its name on every map's banner, the HD-2D
plate ringed in dashed amber while contested or overrun (a besieged city's solid red wins), a line
in the compact city panel and the plot tooltip; your city's screen has a chip, a **Raid** section
(the rule, the raiders, what is lost and the raiders' gold a turn, its calculation as the
tooltip) and in every city of yours a **Sally** section: the posture (Never, When favored,
Always; `city_sally`) with its rule. Staged saves: `raid-order`, `raid-order-doviello`, `raid-overrun`,
`raid-contested`.

Muster (docs/MUSTER.md, sections 3 and 10; `src/view/armies.rs`, `app/armies.js`; shots in
`docs/shots/muster/`, `tools/muster-shots.mjs`): each land army's card on the Military screen, and
its unit panel, has **Muster** (disabled with the rules' reason as its tooltip when it stands in no
city of yours, or one besieged, in occupation or an outpost). It opens the Muster dialog: the
army's name and city, **Units** (its units by type), the `Paid by: Ithralia.` line, **Orders** (the
picks in order, each with its turns and ✕), **Train** (each soldier the city lists, `N turns`, a
`+` adding one to the pending list; a refused one greyed with the reason as its tooltip), the
pending list with counts (− takes one off), **Muster** (sends `army_muster`), **End muster** while
it musters, and **Close**; it re-reads the `muster` query after every command. A mustering army's
card says `Mustering in Ithralia: 2 units left.` with **End muster** (`End the muster. A move order
also ends it. Unfinished orders are withdrawn.`); the unit panel's line says it too. The city
screen labels a pick in its queue `Muster: 2nd Group`; it leads the queue (a new order, even one
put first, goes behind it) and its ✕ takes it off (`pop_order`, even as the only order). Military
State (docs/MUSTER.md, sections 4 to 10; `src/view/armies.rs`, `app/armies.js`, `app/squads.js`;
shots in `docs/shots/muster/`, `tools/muster-shots.mjs` on the `muster` and `muster-civic` stages):
the Military screen's head shows `Armies: 1 / 3` (under the civic), the muster pool's line while an
Army musters from it, and `Soldiers: 41 counted. Allowance: 35. Upkeep: +21 gold per turn.`, each
with its calculation as a calc tooltip (`Armies: 2 + 7 cities / 3 = 4.`; `Soldiers: 58.`, `In
garrisons (5 places per city): 12.`, ..., `Past it: 6. Upkeep: 1 + 2 + … + 6 = 21 gold per turn.`).
Under the civic a land army's card has **Form army** or **Dissolve army**. The card shows troop
counts by type and a collapsible roster that identifies soldiers serving with each hero. Its Muster
dialog says `Paid by: the pool. Every city gives 30% of its production.` (the pool's calculation as
its tooltip: a line per city, `Pool: 31 per turn.`) and `Places: 14 of 20.`, a large unit counting
two; a pick's turns are the pool's (`no production` when the cities give nothing), nothing is
hurried, and End muster drops the picks. When several Armies muster at once the pool serves the
oldest order first: the dialog gives this one's place in line and its progress toward the next
unit, the head reads `Muster pool: 30% of each city's production (31/turn full) → 1st Army → 2nd
Army.`, and an Army's line `Mustering in Ithralia: 2 units left (1 of 2 in pool).`, or `(paused:
...)` with the reason. The levy stops when nothing can use it (`Muster pool: paused (0% levy).`);
the top bar shows it as a pill, above.

The view's `me.military_state` flags the civic (the strip then lists whole forces).
For owned units, `hero` identifies a leader and `can_escort` marks eligible
non-heroes. A unit's `squad.hero` and a grid's `hero` give the leader's unit id
or null. `dealt` marks an army's squad: formed for each battle, and not the
player's to edit. The battle preview supplies the
leader, army, `dealt` and the engine's strength ranking (`power`)
for each attacking choice. A hero visible in the defending line also has an id.

**Squads…** opens the board of the tile, under every civic. An army's squads are not on it.
Where a hero stands with an army the heroes' grids come first, beside the army's soldiers. A unit
picked up, by a drag or by a click, a tap or `Enter`, lights every place it may go (`moveTargets` in
`app/squads.js`, the rules of `squad_move`): each cell with a dot for each action it has in that row
(a dash for none), a member it would trade places with (⇄ under the pointer), **New squad**
(not for a hero's companion from an army: the game forms its army's squads),
**Assign here**, and **Release companion** or, for a hero in another hero's grid, **Separate heroes**.
The rest dims. `Esc` (a controller's B) or a second click puts it down; the dialog stays open. A red arrow on a unit points to its better row. The squads of groups and
garrisons follow, arranged as under any civic. Heroes and their chosen companions retain their cells under every civic.
The unit panel offers no
promotion to a unit whose promotions are automatic. The finance screen's gold lines have
`soldiers past the allowance` (its calculation as the tooltip), taken out of the units' line (the view's `me.gold_parts`: `soldiers`, its gold within `units`, and `soldiers_calc`). The city
screen's production says `Muster pool: -7 per turn.` while the city gives to the pool (the `city` query's `production.muster_pool`). The civics
preview of adopting Military State says `3 armies will be formed.`, of leaving it `3
armies will be dissolved.`; its tooltip names the keyword `Army`, whose reminder is drawn beside
it. Every place on the Military screen reads `in Kwythellar` (a city's tile), `near Kwythellar` (the
nearest city whose tile you have revealed) or `on the map`, never coordinates; so does each unit of
`On the way`.

**Aristocracy** (docs/EMPIRE.md 4.1). The `civics` tooltip's `soldier_support` and the
preview's `proposed.support_change` quote ordinary support for the current army before
inflation. When adopting or leaving the civic, the preview compares the two actual city
maintenance and unit bills. It lists each troop gaining or losing a training option with
the number of cities affected. The finance screen explains support in the units row
(`me.gold_parts.unit_support_calc`),
including when support brings that row to zero. The saving is already included in `units`.
The city build list, `empire_cities` rows and `muster` options name the city providing shared
training in `training_source`. Local training has no source label.

Raid wars (docs/RAIDS.md, 13.14; `src/view/raid_war.rs`, `app/raid_war_view.js`; shots in
`docs/shots/raid-war/`, `tools/raid-war-shots.mjs`): **Foreign affairs** offers **Declare a raid**
beside **Declare war** while there is no war, disabled with the rules' reason first in its tooltip
(`A truce with Sabathiel holds until turn 14.`), beside it the keyword's reminder. Its question,
`Declare a raid on the Calabim?`, lists beside their leader's portrait who is drawn in (`Drawn in, as raid wars: the Svartalfar.`),
`Their defensive pact partners may join them, as raid wars.` and the memory line of a war, then the
keyword's reminder in a box of its own, shown open: the rule with the defines' numbers is the
reminder's, not restated in the lines (`declare_raid {team}`). In a raid war the row's relation is the keyword's chip **Raid
war** with its state (`· squads on their land 1 of 2 · theirs on yours 0 of 2 · quiet turns 3 of
8`); **Declare war** stays offered, its question adding `The raid war on the Calabim becomes a
war.` and its preview counting the pairs it escalates. After a quiet end the row says `truce until
turn 14`. The trade screen shows the chip and the state line, and its peace reads `Peace (ends the
raid war)` (an ordinary treaty). **Ending the turn** with more of your squads on a raid war's other
side than it allows asks first, on every path (the End turn button, Enter, Space, Shift+Enter: the
forced end does not skip it; the server asks, `confirm raid_cap`): `Ending the turn declares war on
the Calabim: 3 squads on their land (a raid allows 2).`, **Declare war** (resends `end_turn` with
`declare_war: true`; the rules make it a war at the turn's end) or **Cancel**; the End turn
button's tooltip says the same lines while the count is over (`pending.raid_cap`). No automatic end
of turn exists: the AutoMoves rule never ends a human's turn. **A move, a go-to or an attack onto a
city of the other side** asks (`confirm raid_city`): `You are in a raid war with the Calabim. Attacking Prespur turns it into a full war.`; **Escalate to full war** resends the order with `declare_war: true`: the
raid war becomes a war (`team_declare_war`), then the order goes on; a go-to `mission` that carries
`declare_war` is taken as that `move`. A **Bombard** whose only city in
reach is theirs is offered enabled when the raid war alone refuses it, with the line `Declares
war on the Calabim.` as a warning in the tooltip (the action's `help`, and `war`: the team);
disabled with the reason when the declaration itself is refused. The `mission` asks (`mission`
takes `declare_war` as `move` does: absent asks, `true` declares war then gives the order, `false`
does nothing): `confirm raid_city {team, city, text}` (`You are in a raid war with the Calabim. Bombarding Prespur turns it into a full war.`); the client resends the command with
`declare_war: true` on **Escalate to full war**. Where anything else refuses too (no moves left), no question
is asked: the order is refused, shown disabled with `Axeman has no moves left.` when no moves are
left (with moves it asks). A strike whose only target is such a city is shown disabled with
`You can't attack cities in a raid war.`. A **Pillage** of a Trading Post of theirs works the same, with
`confirm raid_pillage {team, text}` (`You are in a raid war with the Calabim. Pillaging their Trading Post turns it into a full war.`).
**Messages**: the rules' lines reach both sides' logs as a war declaration's do
(the declaration, the escalation, the cap's, the quiet end's with its truce, the treaty's); a raid
war an AI declares on you opens its leader's declaration with `Raid war declared on you.` (the chip
first); the turn report names a raid war (`raid war: team 1 and we`, `war: we and team 1 (was a raid
war)`, `raid war ended: ...`). The relation in the text view: `At war with: Decius (1, raid war:
squads on their land 0 of 2 · ...)`. Staged saves: `raid-war`, `raid-war-on`, `raid-war-over`,
`raid-war-raided`, `raid-war-quiet`.

Casus belli (docs/RAIDS.md, section 14; `src/view/casus_belli.rs`, `app/casus_belli_view.js`;
shots in `docs/shots/casus-belli/`, `tools/casus-belli-shots.mjs`).

**Foreign affairs' row.** Under the relation, the row shows the casus belli held either way and
the war's standing. Each casus belli line has the keyword's chip **Casus belli** standing for its
name. The row's fields, each null when nothing applies:
- `casus_belli`: `{ours, theirs, reminders}`. Each of `ours` and `theirs` is `{cause, text, until}`
  or null; `until` is null while its cause lasts. The texts:
  - `Casus belli: raided (while the raid war lasts)`, `Casus belli: raided (until turn 140)`;
  - `Their casus belli: raided (until turn 140)`.
- `standing`: `{name, percent, text}` in a war of conquest with a standing. The texts are
  `Unprovoked: war weariness 100%`, `Casus belli (raided): war weariness 50%` and `Defending: war
  weariness 50%`.
- `declare_standing`: the war question's lines (below).

**The questions that declare a war of conquest.** Foreign affairs' **Declare war**, the
`declare_war` confirm of a move or an attack, and the raid war's `raid_city`, `raid_pillage` and
`raid_cap` confirms (each with `standing: [lines]`) add these lines and the keyword's chip (in the
first two, in place of its name):
- without a casus belli, `No casus belli: war weariness 100%.`, `Their defensive pact partners
  may join them.`, then `Your defensive pacts end.` when you hold a pact;
- with one, `Casus belli (raided): war weariness 50%.`, `Their defensive pacts do not apply.`.

Other civilizations' pacts are not shown: these lines are the same whether or not they hold a
pact. The `At war with you as well` list (`war_against`) follows the vassal rules only.

**Declare a raid.** A reprisal (you hold a casus belli) adds `Casus belli: raided.` and `Their
defensive pacts do not apply.`, and its `pacts` line is null. Without a casus belli, its `pacts`
line reads `Their defensive pact partners may join them, as raid wars.`, and it adds `Your
defensive pacts end.` when you hold a pact.

**A war declared on you.** The leader's declaration adds, under its words, the `view`'s
`players[].declared_on_us`: `Declared with a casus belli (raided). You are defending: war weariness
50%.` or `Declared without a casus belli. You are defending: war weariness 50%.`.

**The text view.** A war reads `At war with: Decius (1, unprovoked)`, with `defending` or `casus
belli` in place of `unprovoked` as the case may be. The casus belli held read `Casus belli: Decius
(1, raided, until turn 140)` and `Casus belli against you: Kael (2, raided, while the raid war
lasts)`.

Staged saves: `casus-belli-raided`, `casus-belli-raider`, `casus-belli-war`,
`casus-belli-defending`, `casus-belli-lent`.

Workers (docs/WORKS.md; `src/view/units.rs`, `app/units.js`; shots in `docs/shots/workers/`,
`tools/workers-shots.mjs`): a selected Worker, Mud Golem, Pioneer, Slave or Work Boat lists its
builds in the unit panel's Build section, each with its turns and its gold cost when it has one
(`Farm (5 turns)`, in the card's description box on the HD-2D and isometric maps); a land worker
also Route To in its orders and in its Automation section **Automate: improve all cities**,
**Automate: build the trade network** and **Automate: improve this city** (a Work Boat: the first
only). Under City States or Aristocracy a worker is automated and its
orders, Go To, Route To, its automations and Stop automation are shown disabled, each with
`City States: workers are automated.` first in its tooltip; Delete and its spells stay enabled,
and the automated badge's title gives the rule. Such a worker never waits for orders (the group
cycle and the end-turn gate pass it by). The civics' tooltips say `Workers are automated.` under
City States and Aristocracy, and the civics preview `Your workers will be automated.` (adopting
one) or `Your workers stay automated until you give them orders.` (leaving one). Staged saves:
`automate` (a worker and a scout, free), `workers` (a worker, City States one click away, no
anarchy).

Trade (docs/TRADE.md, section 9; `src/view/trade.rs`, `app/trade.js`, `app/trade_view.js`; shots
in `docs/shots/trade/`, `tools/trade-shots.mjs`): a Caravan in no route offers **Establish route**
(the unit panel's Trade section), disabled with the rules' reason where its plot is no origin
(`A route starts in one of your cities.`, `No route free.`, ...). It opens the Establish dialog (the
`route_offers` query: one path search per destination, on demand), standing at the foot of the
screen over a clear map: the limits line (`Routes: 1 of 2. This city: 0 of 1.`) and one row per
destination by pay (`Nubia (Calabim). 13 tiles. 8.3 per turn. Passes Strait of Lorda: open.`, the
sea's state as the Sea layer names it); a row under the pointer or the keyboard focus draws its
path on the map (the preview line, gold); choosing one sends `establish_route`. A caravan in a route
takes no orders: the unit panel shows its route, its state, `Plunder: 25 gold.` and `A caravan on a route can't be given orders.`; the plot tooltip of any caravan you see adds `Caravan: Nubia to Thariss.
Plunder: 42 gold.`; the attack preview on a plot holding caravans adds `Plunder: 18 gold (2
caravans).`. **The Trade screen** (the menu's Trade, Shift+F5): the limits and a map of the trade
(`trade_map.js`, its geometry `trade_chart.js`; a list of cards until 2026-12-31, a map at the owner's
request): the part of the world that holds your routes and others' into your cities, drawn from the
tiles you have revealed (coasts, terrain, peaks, hills, woods, borders), each route a line along its
path with a tag of its pay (`33.1`; `6.2 1 lost` with a caravan lost; `Closed`), yours in vellum,
others' dashed in their owner's colour (a dark one lightened), a closed one dotted red and
straight between its cities, routes
on one road side by side; the cities at the routes' ends with their name, and their size while you see them, the others
where there is room; each caravan where it is, over the city when it is in one. A line or a tag picks
its route: its card stands beside the map (below it on a phone). The screen opens on the first route of yours that
is closed or has lost a caravan, else on the one that pays most. The card: the
title; the state when the route is closed, `Closed: no open borders with Calabim.`, or does not pay
yet; the pay, `2.5 per turn` with the commerce icon and its terms in the calculation's tooltip; the
destination's share; `Growth: +8% of 50%`; each caravan: `On the road: tile 3 of
7, bound for Nubia.` / `Lost on turn 4 to the barbarians. Re-forms in 10 turns.` / `Waits in
Gereth Minar: the route is closed.`, its plunder; **Dissolve** (asked first, `dissolve_route`); a
caravan's line closes the screen and centres the map on it. The card of another's route: what it
pays your city and what it brings. **The Trade layer** (the fifth map layer, Ctrl+5; on by itself while a Caravan is selected or
the screen or the dialog is open, and back to the layer before after, as the Sea layer's switch):
each open route's line along its path, yours in vellum, others' in their owner's colour over the
plots you have revealed, drawn by the shared line code (`app/linedraw.js`) on all three maps (an overlay: no shader, mesh or
texture). The city screen's **Routes** section lists the routes from the city and into it with the
pay to that city (`To Nubia (Calabim): 2.5 per turn.`, `From Thariss: 1.6 per turn.`) and `This city: 1
of 1.`. The help of the techs, civics, buildings and votes with a route key says it bare (`+1
route.`, `+1 route from a coastal city.`, `This city can be the origin of 1 more route.`, `+50% pay
of the route from this city.`), the word carrying the Route keyword. **Cargo** (docs/TRADE.md 5):
in the Establish dialog a foreign row opens, under it, one selector per caravan: `No cargo` or a
resource, each option's line bare (`Fur (luxury): Calabim has none. +150% on this caravan.` /
`Gems (luxury): Calabim has it. +50% on this caravan.`), an only copy warned under it (`Your only
copy: your cities lose Dye.`), and the pay with the chosen cargos (each caravan's half x (100 +
its premium) / 100, as the rules' `route_pay`); preselected: the spare luxuries the recipient
lacks, the highest premium first, never an only copy, mana or a strategic resource; a domestic row
sends at once. A Caravan in the origin of a route of yours offers **Refit route** (`refit_route
{unit, route, cargo}`): the same selectors, starting from the route's cargos, and `The route keeps
its growth. This Caravan is used up.` Each caravan's cargo (`Cargo: Gems. Delivered. Premium
+150%.` / `Cargo: Silk. Caravan lost.` / `Cargo: none.`) is on the Trade screen and its unit
panel (the screen says nothing of a caravan without cargo); a caravan of another player you see shows its cargo in the tooltip (`Cargo: Silk.`); the
routes of others into your cities say what they bring (`Brings: Silk.`). **Escorts** (docs/TRADE.md
4.4): an army's or a fleet's unit panel offers `Escort Caravan: Thariss to Gereth Minar (1)` for
each caravan it could escort (and `Stop escorting`), with `A caravan standing with its escort moves
only as far as the escort can.`; the Military screen has the same choice: a fleet's Standing order
selector, a land army's Escort selector where its Raid line is; while it escorts, the pace rule stands
under the selector and, while it waits, why (`Waits: caravan lost.` / `route
closed` / `the caravan is at sea` / `the caravan is on land`); the Trade screen lists each
caravan's escorts. The command is `army_station` with `{"escort_caravan": route, "slot": 0 | 1}`.
A caravan is drawn with the Settler's figure; on water with the Galley's (the view's `art` type,
which the isometric and HD-2D figure lookups read before `type`). The battle plan repeats the
plunder line. Staged saves: `trade-ready`, `trade-routes` (with an escort, cargos, a Caravan in
the port for Refit), `trade-closed`, `trade-raid`.

## Commands

```
cargo build --release
./target/release/ffh-play kinds                       # every named kind, its source and count
./target/release/ffh-play names UnitType              # JSON array of a kind's type names (index order)
./target/release/ffh-play names --pretty              # {kind: [names]} for all kinds
./target/release/ffh-play lookup UNIT_WARRIOR UnitType:3 ORDER_TRAIN
./target/release/ffh-play bot --seed 3 --turns 150 [--opponents 3] [--world WORLDSIZE_SMALL]
                              [--saves DIR] [--quiet] [--verbose]
./target/release/ffh-play replay DIR/journal.jsonl [--from DIR/auto/T0110.ffhsave] [--to-turn T]
./target/release/ffh-play observe (--setup JSON | --load SAVE) [--to-turn T | --turns N] [--plot X,Y] [--saves DIR]
./target/release/ffh-play journal print DIR/journal.jsonl
./target/release/ffh-play soak run --seed 2 --size tiny --civ kuriotates [--options raging] [--turns 300]
                              [--speed quick] [--handicap deity] [--saves DIR] [--resume DIR/auto/T0123.ffhsave]
                              [--check-every 5] [--save-check-every 25]
./target/release/ffh-play soak [--seeds 1..2] [--sizes tiny,small,standard] [--civs ..] [--options default,raging,occ,challenges]
                              [--speeds normal,quick] [--turns 300] [--jobs N] [--timeout SECS] [--saves DIR]
                              [--keep-saves] [--out results.tsv] [--filter TEXT] [--list] [--check-every N] [--save-check-every N]
./target/release/ffh-play agent [GAME] [--on-eof quit|end-turn] [--progress]
./target/release/ffh-play serve [GAME] [--port 8642] [--bind ADDR] [--assets DIR]
./target/release/ffh-play stage capture|attack|automoves|load|trade|...|rituals|rituals-pending|rituals-hurry|raid-order|raid-order-doviello|raid-overrun|raid-contested|raid-haunted DIR
./target/release/ffh-play bench [--quick] [--seed N] [--turns T] [--runs R] [--world W] [--opponents N] [--ffh PATH] [--json]
./target/release/ffh-play export-site OUT [--data DIR]  # the static site's client and data (docs/WEB.md)
    GAME: [--saves DIR | --no-saves] [--autosaves N] [--setup JSON] [--seed N] [--opponents N] [--world W] [--map NAME]
          [--civ C] [--leader L] [--handicap H] [--speed S] [--new] [--no-game] [--load SAVE]
          [--take-over SAVE --player P] [--panic-at T]
```

* `lookup` prints one JSON line per reference (`kind`, `index`, `name`, `display`, `text_key`, or
  `error`) and exits with code 1 if any reference does not resolve. A kind is named by its Rust
  type (`UnitType`) or its table (`units`).
* `bot` plays the human slot with the scripted test bot (design §8 T1), which reads the game only
  through the queries below and acts with commands, and prints one line per turn and the bot's
  and session's counters; `--verbose` also prints the `text` query each turn (what an agent
  reads). With `--saves DIR` it writes the journal and the autosaves there.
* `replay` re-plays a journal from its first line (a new game), or `--from` an autosave of the
  same game; a journal that starts with a load or take-over line replays `--from` the save it was
  loaded from (its sidecar next to it) or taken over from. It stops with exit code 1 at the first
  difference (a stamp, a checkpoint checksum, a decision of another kind). Use it to reproduce a
  bug: send the journal and the last autosave (or the save the session was loaded from).
  `--to-turn T` stops at the first control point after the moves of turn T (a flag's repro).
* `observe` plays an observed (AI-only) game headless: from new-game settings (`observe`
  implied; the `--setup` of a flag) or from an observed or AI-only save, to the end of turn T
  (`--to-turn`) or N turns; it prints each turn boundary's checksum and, with `--plot`, the units
  on and next to that plot. With `FFH_AI_TRACE=<player>` it is a flag's repro (Flags, above).
* `journal print` shows a journal with type names.
* `soak run` lets the AI play the human slot through the session for one game (design §7 P2):
  production, research, event popups and votes are answered with the AI's choice through the
  commands (one turn in seven they are left open and the turn is ended with `force`; the
  research the AI's own turn sets meanwhile is cleared again with `research {tech: null}`, so
  Civ4's automatic research pick runs), blocking decisions take the advisor's pick, the AI moves
  the units, and ffh-stress's invariant checks run every 5 turns (`--check-every`), a save round
  trip every 25 (`--save-check-every`; 0 = never). It prints `PROGRESS`, `END`, `CITIES`,
  `STATS` lines, or `PANIC` (with the workspace frames of the backtrace, exit code 101),
  `STUCK` (exit 4) or `ERROR` (a command the session offered was refused, a check failed;
  exit 5), each with a `REPRO` line: the game's own command with its check settings when they
  are not the defaults, plus `--resume <autosave>` when `--saves` kept autosaves (every game is
  deterministic, and resuming an autosave ends exactly as the uninterrupted game). Sizes,
  civilizations, options, speeds and handicaps may be shortened (`tiny`, `mercurian`, `raging`,
  `quick`); numbers out of range are refused. `occ` (one-city challenge)
  and `challenges` (cut losers, high to low, increasing and flexible difficulty) are option sets
  that act only on human players. `--civ infernal` or `mercurians` (not playable at the start)
  plays an AI-only game whose player 0 founds them at turn 30 (`--spawn-turn`) and takes the new
  player over, with your `--handicap`.
* `agent` plays one game over JSON lines: each line you write to its stdin is a request, each
  line it prints is a reply or an event (see "Transports" below). It starts a new game (the
  defaults, or `--setup '{"seed":3,"world":"WORLDSIZE_DUEL","opponents":1}'`, or the flags
  `--seed`, `--world`, ... which set the same members) unless `--no-game`, `--load SAVE` or
  `--take-over SAVE --player P`. Example: `printf '%s\n' '{"k":"q","q":"text"}' | ffh-play agent --seed 3`.
* `serve` starts the HTTP server on `http://127.0.0.1:8642/` with the browser client (open it in a
  browser; "Playing in the browser" above). No game is started unless the GAME flags say so; the
  page or a client starts one. `--port 0` picks a free port (the address is printed). `--bind
  0.0.0.0` listens on every interface (then the `Host` check below is off: only do this on a
  network you trust). `--assets DIR` serves the client files from `DIR` (`crates/ffh-play/assets`:
  live editing).
* `stage` writes a save at a staged situation into `DIR` for testing clients, and prints its path
  and the ids as JSON. It writes only `DIR/KIND.ffhsave` and its sidecar (the staged game keeps no
  journal and no autosaves). Nothing in play uses it. The kinds (`src/stage.rs`, `src/main.rs`):
  - fights and orders: `capture` (a warrior
  next to an undefended enemy city, moving in raises the keep/raze decision), `attack` (a warrior
  next to a barbarian warrior), `automoves` (skipping the one ready unit runs the AutoMoves rule),
  `load` (a warrior and two triremes in a coastal city, loading asks which trireme), `engagement`
  (an army of two Axemen, an Archer, a Horseman and
  a Warrior next to an AI city at war held by two Warriors and an Archer: attacking it opens the
  battle plan, and the battle takes the city), `engagement-innate` (the same, the Archer holding
  Fire I and an Axeman Enchantment I, so the battle opens with their innate Firebolt and Keen Edge:
  docs/ENGAGEMENTS.md, "Battle spells"), `auras`, `summons`, `heroes`, `guards`, `barbarian-band`,
  `lair`, `lair-epic`, `waypoints`, `sea`, `ice`;
  - `siege-hunger`, `siege-starvation`, `siege-relief`, `siege-attacker`; `raid-order`, `raid-order-doviello`,
    `raid-overrun`, `raid-contested`, `raid-haunted`; `raid-war`, `raid-war-on`, `raid-war-over`,
    `raid-war-raided`, `raid-war-quiet`; `casus-belli-raided`, `casus-belli-raider`,
    `casus-belli-war`, `casus-belli-defending`, `casus-belli-lent`;
  - other civilizations: `trade` (a civilization met at peace, Currency known and 100 gold each, so
    the trade tables hold gold), `diplomacy` (an AI leader's first contact and war declaration,
    shown as leader moments on load), `breakaway`, `vassals`, `vassals-control`, `capture-vassal`,
    `capture-vassal-give`, `capture-vassal-noleader`, `capture-vassal-carcosa`, `capital-held`, `capital-due`, `election`, `crusade`;
  - the empire: `automate`, `workers`, `governors`, `governors-mixed`, `muster`, `muster-civic`,
    `outpost`, `specialties`, `specialties-details`, `wonder-resources`, `stronghold`, `stronghold-building`,
    `corrupt`, `tithe`, `mana`, `inspiration`, `trade-ready`, `trade-routes`, `trade-closed`,
    `trade-raid`;
  - `cards` (the exiled cards still in the data, which only a staged game reaches, docs/EXILED_CARDS.md:
  Starmetal Meteor and Legacy of Kings known, their world spells in the top bar, the Armageddon
  deck dealt with
  its slot 30 revealed) and `armageddon`; `rituals`, `rituals-pending`, `rituals-hurry`, and
  `ritual-civ:X`, `ritual-due:X`, `ritual-notech:X`, `ritual-notarget:X` for a civilization `X`:
  the world rituals, above.
* `bench` measures the session's performance (design T13): the AI time per turn of a game the
  test bot plays against `ffh bench` (the `ffh` binary next to `ffh-play`, or `--ffh`), the
  session's own cost on one AI-played trajectory (its own work against the `update()` time
  inside its runs, which is budgeted; and, reported only, a bare update loop, the session and the
  session with its autosaves timed whole, `--runs` interleaved rounds, the same game each time:
  separate runs differ by a quarter or more on a busy host, even in the thread's CPU time),
  command latency on a standard map at turn 200, the view on a huge map and the status query; it
  prints each against its budget (`--json`: the figures) and exits 1 when one is missed.
  `--quick` is a small variant (seconds).
  The full run takes about a minute.
* GAME flags: each game gets a directory in `--saves DIR` (default `./saves`), `game-<seed>`
  (`-2`, ... when taken), with its autosaves (`auto/`, `--autosaves N` kept, default 20), journal
  and manual saves; `--no-saves` writes nothing. `--panic-at T` panics once when the game reaches
  turn T (or as a loaded save of turn T or later starts), a self-test of the crash report.
* `soak` runs the matrix (default: 2 seeds × tiny, small, standard × Kuriotates, Infernal,
  Sheaim, Mercurians, Bannor, Calabim × default, raging barbarians, `occ`, `challenges`, 300
  turns, quick speed (the default); `--speeds` adds speeds, a game given twice runs once), each game in a
  child `soak run` with a timeout, `--jobs` at a time; it prints a summary (per civilization,
  size and option set; the human's cities against the AI civs'; every distinct failure with its
  repro commands, which include `--check-every` / `--save-check-every` when given) and exits
  with code 1 if a game failed. Its arguments are checked before any game runs (`--out` is
  created first; a bad setting is a usage error, exit 2). With `--saves DIR` each game keeps
  its last 3 autosaves in `DIR/<game>/` (the description and a hash of the settings) while it
  runs (and after a failure, for the repro). For a checked build (debug assertions and overflow
  checks): `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true
  cargo build --release --target-dir target/checked -p ffh-play`, then run
  `target/checked/release/ffh-play soak ...`. (The ffh-core assertion that once stopped checked
  builds when Syliven's Perfect Lyre was taken out of a city and dropped again is not ported as
  an assertion: `Game::is_building_class_maxed_out`.)

## The Debug menu

Debug, on the title menu, is for looking at the game's screens (`crates/ffh-play/src/debug/`; the
page: `assets/app/debug_menu.js`). What it offers comes with the query `setup` (`debug`). The
choices are kept in the browser.

**Watch a battle.** Two squads of any land units that fight, up to 5 places a side (a large unit
takes 2, and a caster its bound summon's places too), on grassland, forest, hills or in a city. It is fought by the rules on a small world of
its own, with a new seed each time, and shown on the battle screens; closing them returns to the
two squads. A game being played is not touched. A unit has its type's own promotions (no race, no
leader's traits) and those chosen for it. Invisible defenders are seen.

- *The board* (`debug_board.js`) is laid out as the battle screen: each side's 3 rows by 3 lanes,
  the fronts facing. A click on an empty cell adds a unit there from the glossary; a click on a unit
  picks it (Promotions…, Copy, Remove) and lights the cells it can go to, on either side; a drag moves
  it, or trades places with a unit of its size. Each unit fights from its cell, in the battle watched
  and in the averages.
- *The unit glossary* (`debug_units.js`): every unit that fights on land, searched by name, filtered
  by type and tier, sorted by any number, each with its unit card. From an attackers' cell it leaves
  out the units that cannot attack.
- *Promotions…*: the unit's level (1 to 30), its archetype and specialty (a caster's two spheres;
  a type with a role keeps it), and any other promotion, with its numbers before and after. The
  choice is free: no three offers, no prerequisites or mana. The other promotions listed are those a
  unit of the type can come to have: what it picks at a level-up, equipment, weapons up to its
  type's, and what is given to its class or to any unit; "Show all" lists the rest.

Before it is watched, a table gives each side's average damage dealt and casualties
over 200 such battles, worked out again when the squads or the tile change. Damage is what the hits
took off, the strikes before the battle and the summons' hits included; casualties are the squad's
own units that fell (not its summons, nor units that withdrew).

**Start a game where...** A game at turn 4 on a Small map (the human is the Bannor) with the chosen
situations under way, each with a civilization of its own, and built with the rules' own calls:

| Situation | What is there |
|---|---|
| You have a vassal | a vassal with a second city and an army near yours |
| You have trade routes | one to another civilization's city and one between your two cities, both running, its route to your capital, and a new Caravan in your second city with a third route free |
| You are raiding a city | a raid war, and your army raiding the city |
| A city of yours is being raided | a raid war declared on you, an army raiding your second city, and an army of yours there |
| A seal is failing | the seal picked, near your capital, its guards gone and your Champion on it. It can start breaking it at once (3 turns), or restoring it, unless it is one restored by killing what came out of it |

A list beside the map names the situations; each entry shows its place and
selects your units there. Tests build every seal with
every other situation, and a battle with every unit.

## The session (library API)

```rust
use ffh_play::{NewGame, Session, SessionOptions, Command, CmdOk, Stop};
let mut s = Session::new_game(&NewGame::new(ffh_data::global(), 7), answerer, SessionOptions::default())?;
loop {
    match s.advance(&mut |_| {}) {           // runs AI turns until the human has control
        Stop::Human => {}
        Stop::Over | Stop::Stuck(_) => break,
    }
    let pending = s.pending();               // events, votes, research, idle cities, ready groups
    s.execute(&Command::Research { tech: Some(t), shift: false })?;   // a CvNet* port
    s.execute(&Command::EndTurn { force: true })?;
}
```

* `advance` runs `update()` until the human's next **control point** (its turn is active and no
  group of it is busy) or the end of the game. When nothing is ready but units have queued
  orders it sends `auto_moves` once (C++ `updateTestEndTurn`), so multi-turn moves continue.
  Civ4 checks this every frame: after a command that leaves nothing ready while orders are
  queued, `auto_moves_due()` is true and a client calls `advance` again (the transports do).
* `execute` applies one `Command` at a control point. It validates first (ids yours, types in
  range, the rules' own `can*` gates, as the Civ4 interface only offers legal actions); refusals
  (`not_your_turn`, `decision_pending`, `invalid`, `not_owner`, `gone`, `cannot`) change nothing.
  Where Civ4 asks for confirmation the reply is `NeedsConfirm` (declare war to move, delete,
  global or war spells, which transport to load into, ending the turn with things open); resend
  with the flag set.
* `query(&Query)` (or `query_json` of a `{"q": ..}` object) answers a protocol query from your
  side of the fog (below); `set_reveal(true)` switches debug reveal on (the true state, every
  reply marked `"reveal": true`).
* `read(|g| ..)` reads the game (`&Game` reads have no side effects on the game).
* `save(name)` / `save_bytes()` work at a control point or turn boundary; `Session::load`,
  `Session::take_over` (an AI save, debugging) resume.
* FfH can move the human to another slot (`reassignPlayerAdvanced`: the Impersonate Leader
  spell for its 5-14 turns, the "switch civilizations" event, the High to Low challenge). The
  session follows: `Session::human` is the slot you play now, and the active player moves with
  you as in Civ4. Messages follow you too: when the move happens during the turn processing
  (High to Low at turn 50, the end of the Impersonate Leader timer), the log of that game update
  is read as the new slot's, so the old slot's messages from its turn as an AI reach nobody, as
  in Civ4; its messages from just before the move in that update are lost (design §7 P2).

### Commands

A command is a protocol request `{"c": "move", "units": [..], "x": .., "y": ..}` (`COMMAND_FIELDS`
in `src/command.rs`), with types by name or index; a member not listed here is refused as
`invalid`. Each is
the port of what Civ4 sends for that input, or this game's own; design §4.5 and the "As built"
notes of P1 and P3 in §7 list the rules calls and checks. A refusal carries
the rules' own reason.

**Units**

| Command | |
|---|---|
| `move {units, x, y, append, declare_war, confirm_end_siege}` | go to a plot or attack it. A move that would declare war asks (`declare_war`: absent asks, `true` declares war and moves, `false` does nothing); one that ends an investment past Hunger asks `end_siege` until resent with `confirm_end_siege: true` |
| `mission {units, mission, data1, data2, flags, append, declare_war, confirm_end_siege}` | a mission, with the data its button carries (a plot, a build, religion, specialist or building, else -1) and `flags` 0 for one without movement; no `MISSION_MOVE_TO_UNIT` |
| `do_command {units, command, data1, data2, alt, confirmed}` | a unit command (promotion, upgrade, cast, delete, load, ...). `COMMAND_PROMOTION` on a unit whose promotions are automatic is refused, "Promotions are automatic in an army."; `COMMAND_CAST` refuses a spell with a target (`cast_at` below) |
| `join_group {unit, head}`, `auto_mission {unit}` | join `head`'s group, or (null) leave one's own; run the queued orders |
| `cast_at {unit, spell, target, confirmed}` | a spell cast at a distance (docs/CARDS.md): `target` is `{"plot": {"x": x, "y": y}}`, `{"city": id}`, `{"unit": id}`, `{"player": id}` or `{"choice": n}`, one of the `targets` its action lists. A world or card spell asks `cast_global` until resent with `confirmed: true` |
| `place {spell, target}` | a world spell the player places (`place_on_charge`: Wellspring), `target` one of its world action's `targets`; refused without a charge or for a spell a unit casts |
| `bind_summon {units, spell}` | binds battle summon `spell` to the units that know it (docs/ENGAGEMENTS.md, "Summons"); null releases their summons. "bound already", "no caster here knows this summon", "no summon to release" |
| `break_ice {unit, x, y}` | a ship's Break ice order at one of its targets (section "Sea Ice"): `Only ships break ice.`, `Trireme is breaking ice: 2 turns.`, `Trireme is held in place: 2 turns.`, not a valid target |

**Squads, armies and fleets.** The protocol's `army` is every such body, shown to the player as a
Squad, and as an Army once `army_commission` has formed it (docs/MUSTER.md, section 5).

| Command | |
|---|---|
| `army_form {units}`, `army_split {units}`, `army_join {units, army}`, `army_garrison {units}` | a new group of the units, one split off, the units into another on the plot (a whole one: a merge, which never ends an army under Military State in favour of a plain group), the units into the garrison of the city they stand in |
| `army_rename {army, name}`, `army_disband {army}`, `army_upgrade {army}` | rename; its units join the garrison of the nearest city they can reach ("No way to your nearest cities.", "You have no city."; a fleet "No way to your nearest ports.", "You have no port."); upgrade them while the gold lasts |
| `army_commission {army}`, `army_decommission {army}` | Military State's **Form army** and **Dissolve army**. "Requires Military State.", "A fleet cannot form an army.", "The group is disbanding.", "A crusade's Host cannot form an army.", "Already an army.", "Armies: 3 of 3 in use."; "Not an army." |
| `army_station {army, station}` | a standing order; null ends it, a Raid or a Muster too. A fleet's (docs/NAVAL.md 7.2): `{"patrol": sea}` (a sea index; refused out of your range or for a fleet with no warship), `{"escort": army}`, `{"escort_group": group}`; a fleet's or a land army's `{"escort_caravan": route, "slot": 0 \| 1}` (docs/TRADE.md 4.4); a land army's `{"raid": city}` (docs/RAIDS.md: "The countryside is stripped."). `{"muster": city}` is read and refused, "use the muster command" |
| `army_muster {army, units}` | the Muster order (docs/MUSTER.md section 3): a land army in one of your cities takes the order with `units`, a list of unit types in order, or adds them to the order it holds; all are placed or none. "No units picked.", "The group is not in one of your cities.", "Worker does not serve in groups.", "The city cannot train Axeman.", "The city is performing a ritual.", "An army covers 20 places. This army and its orders hold 19." |
| `army_muster_remove {army, index}` | takes the pick at `index` of the `muster` fields off (the position in the city's queue, or among the army's picks when it musters from the pool); the last one taken off ends the order. "The group does not muster.", "No such pick." `pop_order` on a muster pick is this command |
| `squad_move {unit, squad, cell}` | puts the unit in `cell` (`row * 3 + lane`, row 0 at the front) of a formation, or in a free cell it prefers if null (docs/ENGAGEMENTS.md, "Squads"). It can assign a soldier to a hero even when that soldier has no cell. `squad` and `cell` null release a hero's companion, or make a new formation. "that squad is full", "there is no room in that cell", "that unit is already a squad of its own", "An army's squads are formed at each battle.", ... |
| `squad_auto {squad}`, `squad_sort {squads}` | the auto formation again; Auto-sort, for squads that are not an army's or a hero's on one plot ("the squads must stand on one plot") |
| `engage {army \| units \| from, to, squad, declare_war}` | one formation battle on plot `to`, next to the attackers (docs/ENGAGEMENTS.md). `army`, the selected `units` or a plot `from` say who attacks: every unit of yours on that plot that can attack is in the pool, `squad` names the attacking squad (else the strongest), and the launcher's group moves in when the defenders lost the battle and none of them is left on the plot. An attack that would declare war asks as `move` does. Refused, with the reason, for a plot you do not see, not next to the attackers, at sea, with nobody to fight or no unit that can attack. The reply carries `report`, the battle's report id, `battle`, its summary, and `press_on` when units of the squad may attack that city again this turn. A `move` onto an enemy land plot is one battle too, with the same `report` and `battle`. `PLAYEROPTION_STACK_ATTACK` is ignored |

A squad's formation is its cells, or the auto formation: no command names one for a single battle, and
the battle tactics and their commands were removed on 2026-11-21 (docs/TACTICS.md).

**Cities and governors**

| Command | |
|---|---|
| `push_order {city, order, data, alt, shift, ctrl}`, `pop_order {city, index}` | the production queue. In a governed city `push_order` places an empire order and `pop_order` takes one off |
| `order_first {city, index, order, data}` | puts the queue's order at `index` first of the city's own orders, behind empire orders and muster picks; nothing asks whether the city could order it now. `order` and `data` name the order there: "The queue has changed." when another one is. "The order is already first.", "A lead order keeps its place.", "A governed city's order of production is its governor's." A ritual it passes loses its production |
| `do_task {city, task, data1, data2, option, alt, shift, ctrl}` | the city screen's other clicks: specialists by +1 or -1 where the screen shows the button, plots, hurry, emphasis, `TASK_LIBERATE` with `data1` 0 |
| `choose_specialty {city, option}` | a city perk from the city's offers (docs/SPECIALTIES.md); the turn does not end while one is open |
| `city_waypoint {city, to}` | the waypoint of the units the city trains from then on (docs/ARMIES.md): null, `{"army": id}` or `{"plot": [x, y]}`. "that plot is not revealed", "no such group", "that group is disbanding", "a fleet is a waypoint only for a coastal city" |
| `city_sally {city, posture}` | docs/RAIDS.md section 4: `Never`, `Favoured` or `Always`, any case |
| `gate_creature {city, unit}` | what the city's Planar Gate calls (docs/entities/buildings.md, "Planar Gate"); `cannot` with the city query's `planar_gate.options[].why` |
| `raise_outpost {city}` | an outpost becomes a city for its cost in gold (docs/NAVAL.md 9.2) |
| `raze_city {city}` | the Armageddon ending (docs/ARMAGEDDON_ENDING.md): raze a city of yours; `cannot` with the reason of the city query's `ending.raze.why` |
| `govern_city {city, governed}` | hands the city to a governor or takes it back, at once, for free (docs/GOVERNORS.md). "City States: every city is run by a governor.", "The city is run by a governor.", "The city is run by hand." |
| `govern_role {city, role}`, `govern_priorities {roles}` | a governed city's role; the empire's priorities |
| `empire_order {city, order, data}`, `empire_order_remove {city, index}` | an order ahead of the governor's own: "Empire orders: units, wonders, palaces and projects only." |

**The empire and other civilizations**

| Command | |
|---|---|
| `research {tech, shift}`, `update_civics {civics}`, `percent_change {commerce, change}`, `convert {religion}` | `tech` and `religion` may be null; `civics` are merged over the current ones; the sliders move by ±`COMMERCE_PERCENT_CHANGE_INCREMENTS` (10) |
| `establish_route {unit, city, cargo}`, `dissolve_route {route}`, `refit_route {unit, route, cargo}` | Trade (docs/TRADE.md 3.2, 3.4 and 5): `cargo` absent or null for none, else `[bonus \| null, bonus \| null]` |
| `declare_war {team}`, `declare_raid {team}` | war; a raid war (docs/RAIDS.md, 13.14) |
| `demand_capitulation {team}` | its capitulation, once its capital is held long enough (docs/VASSALS.md, section 7) |
| `propose_deal {to, give, get}`, `cancel_deal {deal}` | see Deals |
| `form_vassal {cities}`, `vassal_mandate {vassal, mandate}`, `vassal_offense {vassal, war, raid}`, `vassal_waypoint {vassal, kind, target}`, `vassal_transfer_city {vassal, city}` | docs/VASSALS.md, sections 4 and 6. `vassal` null: all of them. `mandate` 0 Economy, 1 Steady, 2 Mobilize; `kind` `none`, `assault`, `defend` and `raid` (a city as `target`) or `support` (an army) |
| `crusade_answer {crusade, strength}`, `crusade_lend {crusade, units}`, `propose_loan {to, lend, target, mission, strength, duration, give, get, units}` | see Crusades |
| `event {triggered, event}`, `vote {vote, choice}`, `election {selection, option}` | the event popups, diplomatic votes and the secretary general's pick among a selection's resolutions (`option` null for none) |

**The turn**

| Command | |
|---|---|
| `end_turn {force, declare_war}` | ends the turn, or answers with what is still open unless `force`. `force` skips neither an open city perk, nor a world spell due with a valid target (both refused), nor the raid cap's question, which `declare_war: true` answers |
| `auto_moves` | runs the queued orders |
| `set_option {option, value}` | a player option |
| `autoplay {turns}`, `set_armageddon {value}` | testing aids: the AI plays the slot; the Armageddon counter at `value` percent of its limit |
| `set_plan {route, step, target, unit, goal, turns, garrison}` | the plan the AI holds to while it plays your slot (`autoplay`; docs/AI.md, "Orders from outside"), as the `plan` query lists the choices. All optional: a null `route` or `step` is the AI's own choice, and no members takes the orders back. `step`: `build_up`, `expand`, `secure`, or `spike`, a war on team `target` massing `unit` (null: the best you can train) for `goal` cities (1), prepared within `turns` (45 at Quick). `garrison`: `[{city, units}]`, the soldiers (1 to 10) each of these cities keeps besides its guards, whatever the step. `cannot` says why an order is refused |

A command that needs a confirmation answers `{"confirm": {"kind": .., ..}}` and does nothing until it
is resent with the member that answers it. The kinds: `declare_war`, `raid_city`, `raid_pillage`,
`raid_cap`, `end_siege`, `command` (delete and its like), `cast_global`, `cast_war`
(`teams` it declares war on, `may`: those a roll decides about), `load_unit` (which
transport), `end_turn` (what is still open), `loan_counter` (Crusades).

The `group` query lists the actions of a selection with the command that performs each, ready to
send, except a `target` action's plot: its command carries the first of its `targets`, or your units'
own plot as a placeholder (with `any`, or when no target is in range), and you put in the plot you
pick (`x`, `y` of a `move`, `data1`, `data2` of a `mission`). Go-to is a `move`; a `mission`
`MISSION_MOVE_TO` into a rival's borders asks the declare-war question too (answer it with `move` and
`declare_war`).

### Deals

`propose_deal {"to": 2, "give": [{"item": "TRADE_PEACE_TREATY"}], "get": [{"item":
"TRADE_PEACE_TREATY"}]}` offers a deal to an AI, as the diplomacy screen does. The `trade {with}`
query lists what each side can give (Civ4's trade table: gold and gold per turn up to a maximum,
maps, open borders, pacts, a peace treaty while at war, resources, cities, ...; never a
technology: docs/PORTING.md "Changes from FFH2") with Civ4's refusals. A deal must use those items (gold as an amount), not twice, and put a peace
treaty, open borders, a defensive pact or a permanent alliance on both sides. At war an AI
refuses to talk at all until the war has lasted its leader's refuse-to-talk threshold (5 to 20
turns, doubled for a war it chose, shorter when you are clearly winning; Civ4's
`AI_isWillingToTalk`): `trade` then answers `contact: false`, `why_not: "... refuses to talk"`,
and `propose_deal` `cannot`. As every deal between enemies ends the war (Civ4's `CvDeal`), a deal
at war must carry the peace treaty (both sides) or a capitulation; a gift alone is `invalid`.
The AI answers at once: `accepted: false` changes nothing; `accepted: true` signs it. Today's
AI (ffh-ai's `consider_offer`) accepts gifts (of any item), demands from a much stronger
neighbour up to a limit, peace after 10 turns of war unless it is clearly winning, open borders
when it likes you, and a deal in which what it gets is worth at least what it gives. It gives
a city, a civic or religion change, an embargo on a third party or peace with a third party at a
price added to its side (docs/AI.md, "Diplomacy"), or refuses it with a reason (`why`, e.g. "no
city sold with 3 cities or fewer", "only their lesser cities are sold", "one city in 30 turns",
"in financial trouble: no costlier civic", "defensive pact with the target", "the other side
refuses peace", "permanent alliances are not signed"); a city never on demand ("cities are not
given on demand"), one city a deal ("one city a deal"), in a peace treaty only for what peace
itself is worth to it, whatever else you offer ("a city is ceded only for what peace itself is
worth to them"), and none of these for a resource or gold per turn ("no lease
in payment for a city, civic, religion, embargo or peace"); a demand that costs it nothing it
grants ("no cost to them"). Maps count on
either side at 5 a land plot and 1 a water plot the receiver has not seen, over 10. After an
embargo, neither side makes a new deal with the other at peace while the embargo is remembered
("you stopped trading with them", "they stopped trading with you"). Open borders or a defensive pact inside a larger deal must pass its own rule, then the
rest of the deal is judged on its own. A gift or a demand it accepts is recorded
(ffh-core `tribute`; see the screen above); the `trade` query's `tribute` gives what it recorded
of yours: `gifts {value, relations, steps}` (`steps`: `[threshold, relations]` pairs, increasing: the relations a total value at or above the threshold gives), `demands {value, relations, pause,
pause_turns}` and `turns`. `cancel_deal {"deal": 3}` cancels a standing deal of yours (the
`players` query lists your deals with `deal`, `cancelable` and `cancel_in`, the turns left, and
`permanent` on a vassal deal, the text that says it cannot be cancelled).
`form_vassal {"cities": [2, 5, 7]}` forms a vassal of those cities of yours (docs/VASSALS.md,
section 4; refused in the rule's words, invalid for a city not yours or listed twice); the
`form_vassal {cities}` query is its picker: `cities` (each of yours: `id`, `name`, `capital`,
`chosen`, `disabled`), `chosen_line`, `ruler`, `effect`, `refusal`, `confirm`, `title`, `button`.
The `vassals` query (docs/VASSALS.md, section 6) returns your vassal bloc (`summary`, `vassals`
with readiness/mandate/offense/waypoint/tribute/flowing resources, `waypoint_targets`,
`transferable_cities`, `can_form`); `vassal_mandate {"vassal": id|null, "mandate": 0|1|2}`,
`vassal_offense {"vassal": id|null, "war": bool?, "raid": bool?}`,
`vassal_waypoint {"vassal": id|null, "kind": "none"|"assault"|"defend"|"support"|"raid", "target": id?}`,
and `vassal_transfer_city {"vassal": id, "city": id}` direct them (omitting `vassal` applies to
every living vassal).
Each item of the `trade` tables carries `value`, the points the AI puts on it (positive for what
it gets, negative for what it gives, per piece for gold and gold per turn, null for no price;
`Controller::trade_value`) and, for a lease (resources, gold per turn), `value_turns`, the turns
the value counts; `refusal`, on an item the AI gives, the rule by which it refuses it at any
price (the screen greys it); `value_note`, how the value is made up (`Settler 220 + 100 turns x
41 a turn (production 14, commerce 25, food surplus 2).`; for maps, the plots not seen; for
the AI's gold, how it prices it: `Spare gold: 265, at 177% each. Their reserve: 35, at 177%
rising to 708% at its last gold.`). The gold an AI gives is not worth the same per piece at
every amount (docs/AI.md, "Resources and gold"); a gold row offers either side's whole gold.
`trade_answer {with, give, get}` answers what `propose_deal` with those items
would get now: `accept`, `margin` (what the AI gets minus what it gives, when value decides)
and `why` (the rule, when one decides; a deal `propose_deal` refuses outright is refused with
its error); `accept` is null for a human. When the deal asks the AI for gold, `gold` is
`{value, note}` for that amount (`-623`, `623: 265 spare at 177%, 35 of their reserve at
177-708%.`), which the screen shows on the gold row and counts in the deal's total.

### Crusades

Not Civ4 (docs/CRUSADE.md): part of every game. A council's war resolution calls its members to lend
units to a crusade's own AI player (its Host) instead of declaring war for them, and civs can
lend units to an ally's war (allied loans). Strengths are force (`Game::unit_force`: the better of
attack and defence with the general combat bonus, x10, scaled by health; an Axeman at full health
is 400), as the `crusades` query counts them. The crusade and loan screens do not show that number: a call's strengths
are shares of what it asks, a loan's of your army (what you could lend), credit a share of all credit
(`crusade.js` `share`, `view/crusade.rs` `strength_text`).

* A call waits in `pending.crusade_calls` (`crusade`, `source`: the council, `target` team,
  `obligation`, what you can lend, `deadline`, `end`), counts in the end-turn gate
  (`confirm end_turn` has `crusade_calls`), and is answered with
  `crusade_answer {"crusade": 0, "strength": 600}` (`"strength": null` refuses). No answer by the
  deadline counts as a refusal; at the deadline what you lent is weighed against the obligation
  (nothing: you defy the council; less: part of the defiance anger).
* `crusade_lend {"crusade": 0, "units": [12, 15]}` hands units to the Host where they stand (any
  of your combat land units, not summoned, not aboard or carrying units; called or not). Lending
  declares no war: each civilization the lent units fight gains a casus belli against you, and you
  see what they see (`rules.lending` of the `crusades` query and `troops.lend.lending` of
  `trade`: `{lines, reminders}`, the lines the lend dialogs show). Lent units cannot be recalled; they come home when the crusade ends.
  The view's units of a Host carry `lent_by`, their lender.
* `propose_loan {"to": 2, "lend": false, "target": 1, "mission": "attack", "strength": 600,
  "duration": 10, "give": [{"item": "TRADE_GOLD", "data": 50}], "get": [], "units": []}` offers an
  allied loan: you borrow from (or, with `"lend": true`, lend to) player `to` a strength against
  a team the borrower is at war with, for `duration` turns, to attack it or (`"mission":
  "defend"`) to defend the borrower; `give` / `get` are the rest of the deal, its price (any trade
  items, Deals rules: gold once a team knows its tech; an ongoing item, gold per turn or a
  resource, runs as long as the loan, and cancelling it ends the loan), `units` the units you
  lend (empty: your advisor picks). The AI answers at once: `accepted: true` makes the loan,
  `accepted: false` changes nothing, or `confirm loan_counter {cmd}`: the terms it would take
  (more gold, or gold per turn), as the `propose_loan` to resend (with your units while they
  still cover its strength). The `trade` query's `troops` offers it each way: `lend` and `borrow`
  with the `targets` the loan could be against (or `why_not`), `lend.units` your lendable units,
  `max_turns`; null without contact.
* An AI may offer you a loan (blocking decision `loan`: accept or refuse), and when a crusade you
  fought in ends you pick your cities of the spoils (blocking decision `draft`: one option per
  city, then `stop` to take the rest of your share as gold).
* The `crusades` query lists the running crusades and loan generals (your call, what you
  delivered, your units serving, your credit, whether you may lend, the Host's name, its largest
  stack in view `host_at` and the target's city nearest your capital `target_at`), the units you
  can lend, the known wars, and your past crusades with their spoils; `text` mentions your calls
  and crusades. The view says whether the game has crusades (`crusades`); the `players` query
  marks a Host (`crusade_host`: no contact, no war to declare; it fights its crusade only). `host`,
  there and in the view's `players`, stays true once the crusade has ended: the browser leaves such a
  player out of Foreign affairs, and any Host out of the final scores and the observer's list.
* In the browser (made for the HD-2D map's floating interface, which the classic one shares): a
  call is a popup with the target's leader (pledge, refuse, then the lend dialog or later); the
  advisors' rail has a *Crusades* button in a game with crusades (marked while a call waits):
  each crusade with its Host's banner colour, your part, *Lend units…* and *Show the Host* /
  *Show the target*, which close it and bring the camera there. Troops are an item of the trade
  screen, each side ("Troops: lend your units…", "Troops: borrow theirs…"): adding it opens the
  troops screen (the enemy, the mission, the turns, and the units you send, picked there, or the
  strength you ask for), the rest of the deal its price; the leader answers the proposal as for
  any deal. Units are lent only from these screens, never as an order of the unit itself. The
  rules are in the help display (help.js, the top bar's ?: topics at the left, the article at the
  right; How to play (the turn's loop in a dozen lines, opened by ? and the title screen), Keys,
  the game's systems, governors and vassals, then the crusade topics; on a phone the topics are a
  strip above the article), not in the dialogs: each dialog's (i), in its title bar,
  opens the help at its topic over the dialog, so the body holds only the decision.

### Queries

Requests are `{"q": "<name>", ..}`; replies are JSON with type indices (`data` names them).
Errors: `invalid`, `not_owner`, `gone`, `busy`.

| `q` | Reply |
|---|---|
| `status` | phase (`human`, `running`, `decision`, `over`; over the transports also `stuck`, `no_game`, `crashed` with the report), turn, year, you, the active players, the open decision, the winner, `view_version` (changes whenever the view does: a command, a decision opening or closing, debug reveal), `ai_auto_play` (the AI autoplay's turns left, 0 when off; observed, the turns left to play), `observe` (an observed game: `human` is the player the view follows, phase `human` means stopped at a turn boundary), `build` (the commit the binary was built from), and over the transports `game {dir, journal, autosave}` |
| `pending` | city perks to choose (`specialties`, docs/SPECIALTIES.md), open events (with each option's `effects`, and `info` `[kind, index]`, the trait it gives, whose help the client shows), votes, the secretary general's elections, research needed, idle cities, promotions, ready groups, idle AI-controlled groups, crusade calls, a world spell due (`cast_due`), the raid cap's lines (`raid_cap`) |
| `view` | `me` (gold and rate, research, sliders, civics, score, Armageddon counter, the Armageddon deck as you know it (`doom`: null before the deal; else `counter` and `slots`, each `{threshold, state}`, `state` `fired`, `revealed`, `seen` (ahead) or `hidden`, and for a known slot `card` (its key, null for an empty slot), `name`, `help`, `stage`, `stages`), mana, Stasis, the player options, AI autoplay, `world_actions` (the civilization's world spell while its ritual is pending, and any other world spell you can cast: `once`, `cast`, `why`, `caster_where` (`in`/`near` your nearest city, null without one), and for a spell cast at a distance `target_kind` and `targets`; `place_on_charge` for a world spell the player places, with `place` while its charge is held: `label`, `completed`, `pick`, `hint`, `title`, and a `place` command), `sea_range` (your team's range at sea, null while it has no city: docs/NAVAL.md), `muster_pool` (Military State: null while no Army musters from the pool; else `{levy_percent, rate, active, paused, text, calc, queue: [{army, name, city, picks, turns, rank, paused}]}`)), the players you met, the cities you revealed (each `sea_port`: a port of your team; `harbour`: `{state, besieged, text}` or null on no sea; `siege`; `wonder` and `wonder_band`, the Wonder it holds (docs/EXILED_CARDS.md); `stronghold`; `specialty` and `perk`, its city perk while visible; `raid`: `{state, label, text, percent, raiders, lost, gold, calc}` or null, docs/RAIDS.md section 8), the units you see (`boats` shows whether each is in boats, and your own units also have `wear`, a warship's wear in percent), your groups (`ready`: some unit can move, as `pending.ready_groups`; `selectable`: every unit can, what Civ4's cycle selects; `automated`; `automation_locked`: the rule's text for a worker under a governed civic, else null), `group_cycle` (your groups in Civ4's cycle order) and `has_auto_unit`, `seas` (named seas you have revealed a plot of: `{id, name, x, y, plots, state, badge, control, ours, theirs, party}`), `pending`, `log_next`; with armies (null without), `armies` (your armies and fleets, each with `domain` `land` or `sea`; a fleet as the `armies` query's `fleets`; each: `id`, `name`, `group`, `units`, `held` (in an invested city: why it moves only to attack, docs/SIEGES.md; else null), `x`, `y`, `waypoint_cities` (the cities whose waypoint it is, `{city, name}`) and `waypoint_units` (the units on their way to it: ids), `disband_to`, and `upgrades` with their `upgrade_price`; a land army's `station` (`kind` `none`, `raid`, an Escort of a caravan as `escort`, or `muster` with `city`, `paused`, `queue_pos`, `queue_len` and `text`, `Mustering in Ithralia: 2 units left.`) and `muster` (docs/MUSTER.md: `can` and `refusal`, the rules' `army_muster_refusal`; `city` and `city_name`, the city of yours it stands in, null in none; `active`, it holds the order; `paid_by`, a finished line, `Paid by: Ithralia.` or `Paid by: the pool. Every city gives 30% of its production.`, null in no city; `picks`, `[{index, type, turns, queue_turns}]`, `index` in the city's queue, or for a muster from the pool the position among the army's picks, `turns` -1 when the pool gives nothing; `pool`, it musters from the pool; `places`, `Places: 14 of 20.`, and `pool_calc`, the pool's calculation, both null when `pool` is false; `places_used`, `places_cap`, `progress`, `first_cost`, `need`, `pool_rate`, `ahead_cost`, `paused`, `queue_pos` and `queue_len`: its numbers and its place among the Armies the pool serves), `places` (its units, a large one two), `place` (where it stands: `in Kwythellar`, `near Kwythellar` or `on the map`; a fleet's too), `waypoint_places` (where each of `waypoint_units` is, as `place`), `commissioned` (it is an Army: Military State, docs/MUSTER.md) with `commission_places` (what an Army holds), and `commission` (null while you hold no military civic and it is no Army; else `{commissioned, refusal}`, `refusal` the rules' `army_commission_refusal`, null when it may form one or is one)); and each unit's `army`, `garrison`, `army_unit` and `waypoint` (null, or the name of the waypoint it is on its way to: docs/ARMIES.md, "Waypoints"); `battles` (your battles of this game turn and the last, as `battle_reports`' summaries: the map's markers); `engages` (true on a unit whose attack on a land plot is a battle, not the duel: the rules' `unit_attack_engages`, the unit half of `engage_applies`; absent otherwise); each land unit its `engage_row_order` (its rank preference: the rows, front 0, middle 1, rear 2, in the order the auto formation tries them), `engage_attack` (its A before the bonuses of a plot it attacks, x100), `engage_defense` (its Dv where it stands, x100), `engage_max_hp` (its HP in a battle, Reinforced included; `hp` and `max_hp` stay the health percent), `reinforced` (on a unit with stacks of Reinforced, Ritual: Upgrade's: the line `Reinforced x2: +20% hit points.`, shown in the plot tooltip), `engage_speed` (before first strikes), `engage_actions` (`[{kind, n}]` in its front, middle and rear rows, `kind` an action kind: `Strike`, `Charge`, `Stab`, `Shoot`, `Spell`, `Bombard`, `Heal` or `None`), `engage_accuracy`, `engage_evasion`, `engage_crit`, `engage_magic` and `engage_magic_defense`, `engage_rows`, `engage_keywords`, `engage_charms`, `engage_heal_spell`, `engage_innate` (its innate spell, with `engage_innate_magic`, `engage_innate_dmg` and `engage_innate_calc`; a type's `battle` marks a bindable creature's with `engage_innate_unbound`), and `engage_large` (it fills two cells of a row and counts two slots); `src/view/unit_card.rs` writes them; each listed unit that stands in a squad, yours or another player's, its `stand` (`{rank, cell, large}`: `cell` its cell in its squad's layout as the rules have it now, row * 3 + lane, row 0 the front, a large unit's first; `rank` its squad's rank among the squads on its plot with a unit in the list, every owner's together, by the summed `unit_attack_rating` of their listed units, a large unit counting double, strongest first from 0, ties in the rules' order (owners by id, then the layouts'); `large` present, true, on a large unit; no `stand` on a unit in no squad) |
| `map` | flat arrays `y * w + x`: `vis` (0 unrevealed, 1 fogged, 2 visible), `plot_type`, `terrain`, `feature`, `bonus`, `improvement`, `route`, `owner`, `river` (bit 0 river on the south edge, bit 1 on the east edge, bits 2-4 north/south flow + 1, bits 5-7 west/east flow + 1), `city`, `yield` (`food \| production << 8 \| commerce << 16`, visible plots only), `sea` (docs/NAVAL.md section 10: on revealed water, the steps from your team's nearest port while in range, 0 out of range; -1 on land, unrevealed, or while your team has no city and so no range rule), `sea_id` (phase 2: the plot's named sea on revealed water, else -1), `sea_ice` (1 on Sea Ice, the Illians' Frozen Passage, else 0), `mana_on` (1 where the plot's mana counts for its owner now, `plot_land_mana` and no resolution banning it, docs/PORTING.md "Mana needs no node": the renderers draw the deposit as its sphere's shrine; else 0), `map_rev`, and `epoch` and `rev`. `map {since: R, epoch: E}` answers only the tiles changed since revision `R` (`full: false`, `tiles` = their indices, each array the values of those tiles), or the full map (`full: true`) when `E` is not the current epoch, `R` is unknown or much of the map changed |
| `plot {x,y,units?,squads?}` | a plot as you know it (`min_level` when units below a level cannot enter; `mana_state` on a plot of yours with a sphere's mana: `counts`, `requires <tech>`, or `banned by a resolution`); while visible also yields, defence, culture and the units (under debug reveal each with `ai_type`, the AI's role, and `missions`, its group's orders); with `squads`, every owner's squads there as `[{player, squads}]` (the read-only squad board of a stack; units you cannot see leave their cells empty). On a lair or goody hut, `explore`: the odds for the first of `units` (the selection) that is yours (`view/explore.rs`, below "Lair and goody hut odds") |
| `group {units}` | the units in detail and the actions: `mission`, `target` (an interface mode, `mode`: go-to, route-to for workers, range attack, the air modes; needs a plot; also this game's Break ice order, `mode` `BREAK_ICE` with its `label`, `help` and `targets` and a `break_ice` command, section "Sea Ice"), `command`, `load`, `spell` (a spell cast at a distance: `target_kind`, `targets` `[{target, at, label, info?}]` (`at` is also set on a choice that is a plot's option)  and a `cast_at` command; a conversion's `price`, the gold its owner pays, which the tooltip shows in place of the base cost), `promotion`, `upgrade`, `army` (this game's armies: `army` the action, `label`, `help`), each `enabled` or not, each with its `cmd`; a build's `turns` and `cost`; for a worker under a governed civic (docs/WORKS.md) every mission, target, load, automate and command action but Delete, Cast, Promotion, Upgrade and Gift is disabled with `why` the rule (`City States: workers are automated.`), its automations and Stop automation listed so;  a unit on its way to a waypoint has its `waypoint_line` (`{name, eta, text}`: "Waypoint: the 2nd Army (3 turns)", `eta` null and "no way" when there is none now); each unit's `sea` (docs/NAVAL.md section 10; null for a land unit on land): `boats`, `range` (its plot's steps from your nearest port), `of` (your team's range, null without a range rule), `out`, `wear`, `turns` (its turns at sea, warships), `free_turns` and `lines` (the panel's words). A unit in boats is offered only skip, sleep, sentry, go-to and the commands the rules leave it the selection's `held` (then no actions). `squads`: your squads on the selection's plot (docs/ENGAGEMENTS.md, "Squads"), in the rules' order, each `{id, num (its number within its body there), body (the army's name, "<city> garrison" or "Loose"), kind ("army", "garrison", "guard", "loose"), army, city, auto, hero, places, max_places, cells (9 unit ids or null, row * 3 + lane, row 0 the front; a large unit in both its cells)}`; the Military screen's army carries its own squads the same way, and every unit of yours in the view its `squad` (`{id, num, cell, auto, dealt}`, null in none). A squad's `dealt` (also in each `squads` entry) is true on an Army's squad (docs/MUSTER.md, section 7): formed at each battle, the squad commands refuse it; an Army's other units are in no squad. A unit whose promotions are automatic is offered no `promotion`. |
| `path {units,x,y}` | the path preview: nodes with the turn of arrival and moves left, total turns, a war it would declare, whether it ends in an attack, `needs_sailing` for blocked boat travel to known water, `held` (a held army's move out of an invested city that is no attack: the refusal's words); `sea` (docs/NAVAL.md section 10), null when the path neither goes in boats nor out of range: `boats_from` (the first node index where a selected land unit would be in boats: water where no ship of its team has room for it; 0 when it is in boats now), `boats_moves` (water plots a turn), `boats_turns` (the turns from the first water node's turn of arrival to the last's), `out_from` (the first revealed water node out of your range for a selection the range rule applies to there), `attrition`, `strength` and `lines` (the preview's words; phase 2 adds the seas entered where an enemy you see patrols, and for an attack on a coastal city its harbour; `sea` is then not null) |
| `reach {units}` | the plots the selection reaches this turn (`plots`, `[x, y]`; `path` to each found in one turn, among the plots you have revealed, out to 8 rings) and those of them whose move is an attack (`attacks`); nothing for a selection that cannot move |
| `sea {id, units}` | a named sea's panel (docs/NAVAL.md 10; a sea you have revealed a plot of, else `gone`): `name`, `x`, `y`, `plots_text`, `state`, `badge`, `control`, `ours`, `theirs`, `hold`, `sides` (`{label, own, strength, ships, note, party}`), `now`, `if_they` / `if_you` (`{title, lines}` or null), `send` (with warships of yours among `units`: `{label, here, turns, x, y, result, units, enabled, why}`; else null) |
| `place_menu {spell, x, y}` | a placed world spell's menu on a plot (`view/place.rs`; refused for a plot that is not one of its targets now): `title`, `intro`, `x`, `y`, `where`, `rows` (one per mana type: `target`, `bonus`, `name`, `owned` and `after` (the nodes you own now and with this one), `count` and `count_tip`, `now`, `chips`, `passive`, `promotions` (tier I to III: `promotion`, `type`, `name`, `tier`, `needs`, `free`, `spells` `[{spell, name, help}]`)) |
| `route_offers {unit}` | Trade's Establish dialog of a Caravan of yours (docs/TRADE.md 9): `{unit, origin, enabled, why, limits, offers: [{city, name, owner, civ, foreign, length, pay_x100, pay, dest_pay_x100, seas: [{id, name, state, text}], text, segments, cargo: {options: [{bonus, name, class, premium, only_copy, text, warn}], preselect, halves} \| null, cmd}], empty, refits: [{route, title, line, why, cargo, cmd}]}`, by pay; a unit that is not a Caravan is `invalid`. The view's `trade` (`{limits, routes, into, lines}`), the units' `caravan` and the city query's `routes` carry the rest. |
| `seas` | the Seas screen: `{seas: [{id, name, x, y, state, badge, control, ours, theirs, enemy, ports, lanes, lanes_cut}]}` |
| `combat {units,x,y}` | the attack preview: attacker, defender, odds of winning and of retreating (per mille), strengths, the modifiers of both sides. Under engagement combat, for land units attacking a land plot that holds a defender: `engagement: true`, `defenders` (their number), `declare_war_team` and `on_arrival`. An attack the selection can launch now (the plot is next to it and some unit on its plot can attack the plot now): `on_arrival: false`, `valid: true`, `pool` the units on its plot that can (other armies and the garrison there included). Otherwise (a go-to that ends in an attack, units that have used their moves or their attack): `on_arrival: true`, the duel's `valid` and odds kept, `pool` the selected units that could fight there once they can attack it. The duel's odds and strengths of the strongest pair stay beside them (the forecast of a battle is `engage_preview`'s). Ships and air units: the duel's preview. The sea (docs/NAVAL.md): each side's details carry `sea_wear` (a warship's wear, negative percent), and `defender_in_boats` with `embarked_strength` says the defender fights in boats |
| `engage_preview {army \| units \| from, to, squad?}` | engagement combat: the plan of an attack (the battle screens' plan) by `squad` (else the strongest squad that can attack; `squads`: the attacking squads that can, `{squad, number, body, army, hero, power, dealt, formation}`; `squad`: the index of the one the plan fights with; `def_squad`: `{squad, number, hero, dealt}`, the defenders' squad as the real fight picks it), in the battle log's shapes (`assets/app/battle_log.js`'s header lists what the screens read): `plot` and `from`, the `ground` and its rules, `params` (the rule values the screens word), both sides' `slots` and why and their `lanes`, `sides`, `fighters` (the pool, then the defenders you see, each in its cell or `lane` null: its A and Dv, HP, speed, magic, actions per row, spell, accuracy, evasion, crit, size and specials), `formation` (the attacking squad in its cells), `auto_formation` (the strongest squad's), `reserve` (the pool's units not in it), `def_formation` and `def_reserve` (the defending squad in its cells, as the real fight picks it, and the rest on the plot), `starving` (`[{b, pct}]`: the fighters you see starving in an invested city, docs/SIEGES.md, and the percent change of the damage they deal), `forecast` (`runs` battles of the real resolver on a private RNG seeded from the plan, never the game's: `lost_x100` per side, `line_wiped_permille`, `plot_falls_permille`, `attackers_wiped_permille`, `attackers_win_permille` (the defenders lose the battle), and `per` fighter its `fall_pct` and `escape_pct`), `summons` (the units the battle would call), `shore` and `shore_unseen` (ships that would fire on it), `assault` (on a city, `{battle, of, text}`: which of the squad's battles there this turn), `plunder`, `declare_war` (the team the attack declares war on), `errors`. A squad that cannot attack there gets the plan of the strongest squad, `forecast` null and why in `errors`; a plot you do not see, one not next to the attackers, or an attack the rules refuse has no plan: the reply is `errors` and `declare_war` alone. `ambush` holds the Ambush keyword's reminders when the attack is an ambush (never on a city; else null), `deserters` the number of the city's guards that desert before the battle. |
| `battle_log {report}` | engagement combat: a battle's report with its full log as the battle screens replay it (`report` is the report's id: `id` is the envelope's): `battle_log.js`'s header lists every member (among them each side's `leader` and `leader_name`, and a starving side's `Starvation` event before the battle). Only for a battle you fought on a side (or under debug reveal), while its log is kept (the current and previous turn's battles and the last `ENGAGEMENT_REPORT_LOGS_KEPT`): else `gone`. Your side shows its real owners, the other side the owners you saw (hidden nationality). `events` are what the battle shows (the opening at round 0: units that sat out afraid, defensive strikes; then every action, one unit at a time, with its hits, heals, knock-backs and escapes), `after` what it did after (XP, heals, kill effects, flight, the move in), `outcome` whether the plot fell and each side's line by fate |
| `battle_reports` | engagement combat: `{reports}`, your kept battle reports as summaries, newest first (`battle_log.js`'s header lists a summary: where, when, the sides with what each committed and lost, the outcome, `has_log`) |
| `city {city}` | the city screen of one of your cities: plots (with `can_work`, and `can_alter`: a click on it does something, `do_task TASK_CHANGE_WORKING_PLOT`, the rules' `city_can_alter_working_plot`; the centre automates the citizens), specialists (with `plus` and `minus`: what `do_task TASK_CHANGE_SPECIALIST` accepts now; `yields` and `commerces`: what one of the type gives in this city, the civics', wonders' and city perk's extras included), yields, `commerces` (each with its `rate`, the empire's `percent` and its parts: `rates`, `specialists`, `buildings`, `religions`, `empire`, `process`, `modifier`, and `perk_percent`, the city perk's multiplier of the whole), `next_worker` (who a click on a plot the city does not work takes: `{idle}`, `{specialist}` or `{plot}`; null for nobody), happiness, health, buildings, hurry, emphasis, queue (a muster pick, docs/MUSTER.md, with `muster`, its army's name, and `muster_army`), the buildable list with cost and turns, a building's `speeds` (the resources that speed it up: `{bonus, percent, state}`, `state` `connected`, `borders` or `none`; also in the `techs` query's `now.speeds`) and, for an entry that cannot be started now (`enabled` false), `why`: the first check of the rules' gate that refuses it (ffh-core's `city::refusal`, worded in `view::refusal`: `Cities: 1 of 8.`, `Requires Bronze Working.`, `Requires Copper in this city.`, `Already in the production queue.`, `Requires a unit of level 6: highest is 1.`), shown in the entry's tooltip; `army_garrison` (the units of its garrison: ids); `waypoint` (docs/ARMIES.md, "Waypoints": `kind` `none`, `army` with `army`, or `plot` with `x`, `y`; its `name`; `governed`: only the units of empire orders follow it; `choices`: the armies and fleets it may name now, `{army, name, fleet}`); `governance` (docs/GOVERNORS.md: the city's entry of the `governors` query without the card, with `government`, `civics_govern` and `toggle_why`, the reason `govern_city` would refuse the toggle). Raids (docs/RAIDS.md, section 8): `raid` (as the view's city tiles') and `sally` (`{posture, options: [{name, label, text}], rule}`). |
| `governors` | the Governors screen: `government` (the government civic), `civics_govern` (it governs every city), `governed` (how many are), `max_priorities`, `priorities`, `diagnoses` (`{kind: role_unfilled, role}`, `{kind: slow_order, city, name, turns, order, type}`), each city (capital first: `governed`, `role`, `role_overridden`, `proposal`, `production`, `population`; a governed one its `card`: `roles` (each `{role, allowed, why}`), `plan` (the governor's next buildings, `ffh_ai::governor::plan`), `orders` (its empire orders, each `{index, order, type, turns, empire}`), `governor_order`); the city query's `governance` is the city's entry without the card, with `government`. |
| `empire_items` | an empire order's first step: `governed` (your governed cities), `items` (every unit, wonder, palace and project one of your cities lists: `{order, type, cities}`, `cities` the governed cities that can build it now, 0 unavailable; a unit's `army_unit`) |
| `empire_cities {order, data}` | the second step: each governed city able to build it, `{city, name, x, y, turns, own_turns, ahead, ahead_turns, displaces, suggested}` (`turns` behind the `ahead` orders; `displaces` the governor's order it goes ahead of, delayed `own_turns`; one `suggested`: the fewest turns; `training_source` as the city's) |
| `armies` | the Military screen: the `armies` (as the view's), each city's garrison (`units`, `governed`); the Fleets section (docs/NAVAL.md, section 7): `fleets` (as `armies`, with `domain` `sea`, `station` (`kind` `none`, `patrol` with `sea`, or `escort` with `army` or `group`; `text`, the order in bare words), `wear` (its ships' highest, in percent) and `wear_text`, `sea` (the name of the sea it is in)); each army and fleet not yet disbanding also has `disband_city` (the name of the city *Disband* sends it to) or `disband_refusal` (why it cannot be disbanded); `seas` (the seas a fleet may patrol: `{id, name}`), `escort_targets` (your armies and fleets: `{army, name, fleet}`); `commissions` (Military State, docs/MUSTER.md section 10: null without the civic, else `{used, cap, text: "Armies: 1 / 3", calc}`) and `soldiers` (the upkeep curve, section 4: `{soldiers, counted, allowance, over, cost, text: "Soldiers: 41 counted. Allowance: 35. Upkeep: +21 gold per turn.", calc}`, the gold before the handicap's percents), `pool` (as the view's `muster_pool`); an Army's `squads` hold the one squad dealt now (`dealt`: its next battle's) |
| `vassals`, `form_vassal {cities}` | your vassal bloc; the picker for forming a vassal of your own cities (see Deals) |
| `muster {army}` | the Muster dialog of a land army of yours (docs/MUSTER.md, section 10): `army`, `name`, the army's `muster` fields (as the view's: `can`, `refusal`, `city`, `city_name`, `active`, `paid_by`, `picks`), `station` (its muster line while it musters, else null), `by_type` (its units by type, `[{type, count}]`, in the order its units have) and `options`: every soldier the city it stands in lists (the city screen's unit list, army units only), `[{type, turns, unit_turns, cost, places, class, class_room, training_source, refusal}]`, `turns` as the city screen's build list counts them, `refusal` null when it may be picked now; empty in no city of yours. Another's army: `not_owner`; gone: `gone`. |
| `techs`, `civics`, `religions`, `players` | the tech tree (prerequisites, depth, turns; each tech's `help`, `research_mods` (its tech-specific research multipliers in percent: `others`, known by civilizations met, and `prereqs`, alternative prerequisites known, added to 100; `feature`, a held unique feature, and `inspired`, Inspiration, each multiplying; `total`; the research chooser and the tech tree show them) and `unlocks`: the units, buildings, projects, builds, civics, religions and mana of its help as type indices, known techs too, which the research chooser shows as icons and the tech inspector lists (what your cities can never make is left out: `help::tech::Never`); `barred`: no research order takes it (the rules' `player_ever_research_refusal`: another state religion's, a religion's for the agnostic), so its card has no buttons; `inspired` (in the chain of an Inspired tech) and `inspired_target` (drawn); `inspiration`: the Inspired techs with the research left on each chain, its techs and turns, the percent, the turn of the next draw and the keyword's reminders (docs/PORTING.md, "Inspiration"); `lanes`: the tree's bands, each with its techs and capstones, layout only; `now`: by kind and index, the inspector's numbers in this game, where `data` has those of the Normal speed: the costs of units, buildings and projects to you, the turns of a build and of an improvement's growth, a civic's anarchy), civics (availability, upkeep, anarchy; `civics {with: [civic, ..]}` adds `proposed`: the set a revolution to those civics makes, whether `update_civics` would be applied, its anarchy and upkeep, and `rule_change`: `governed` when the change hands every city to governors, `stay` when it leaves such a civic (every city keeps its governor until you take it back), else null; `commission_change`: `3 armies will be formed.` when the set adopts Military State, `3 armies will be dissolved.` when it leaves it, else null, docs/MUSTER.md section 5), religions, the players you met with your deals. Each player's `war_against` and `war_join` (the parties the war brings in for certain by the vassal rules, as labels: its vassals, at war with you as well, and yours, joining; empty when you cannot declare it; defensive pacts left out), and `war_memory` (the war question's memory line, null when it moves nothing). `leader_now` is its leader as it is now (`traits`, their names; `help`, the tooltip's text; `reminders`), since Adaptive, Insane, cards and events change traits; `my_leader` is yours (Foreign affairs' line `Your traits: ..`). |
| `trade {with}` | the trade tables both ways, with the AI's values (see Deals); `troops` (an allied loan of units each way, `lend` and `borrow`: docs/CRUSADE.md, "Allied loans"; null without contact); `tribute` (see Deals). |
| `trade_answer {with, give, get}` | what `propose_deal` with these items would get now (see Deals) |
| `speech {with,comment?,salt?}` | what the AI leader of `with` says to you: `{with, comment, text}`; `comment` an `AI_DIPLOCOMMENT_*` (`DiploCommentType`), or none for what it says when you contact it (its greeting, Civ4's `AI_getGreeting`, or `AI_DIPLOCOMMENT_REFUSE_TO_TALK`); `salt` picks among its lines (Civ4 uses the interface's random numbers); `text` null when it has no line |
| `moments {since}` | the leader moments from index `since` (`view.moments_next` is the next one): `{i, t, player, comment, text}`, an AI leader opening the diplomacy screen with you (first contact, a war declared on you) and what it said; the last 20 are kept in a save |
| `log {since}` | your messages from index `since` (`view.log_next` is the next one): `{i, t, text, player, at?}`, `at` the plot `[x, y]` a combat or a city captured or razed happened on; observed, every player's messages. A battle's message (engagement combat) also has `kind: "engagement"` and `report` (its report's id), a world ritual's news `kind: "ritual"` and `verb` (`began`, `abandoned`, `completed`), and a located message its map marker's `mark` (`city`, `loss`, `kill`, `retreat`; absent: an event), all set by the engine where it logs the message, so a client links and marks it without reading its words; so do the messages of a command's reply and of the turn report. |
| `report` | the turn report: what changed between your end of turn and now, or the end of the game (units lost and gained, cities founded, lost, grown, starving, buildings, techs, civilizations met, wars and peace between those you had met, enemies near your cities, the Armageddon counter, borders; under engagement combat `engagements`, the battles you fought since your last turn began, as summaries, newest first, each also a line "battle #12 at Prespur: held; 2 lost, 5 of theirs fell"), with the messages |
| `plan` | the AI's grand plan for you: `route`, `step`, a war's `target`, `unit`, `goal`, `until`, `at_war`; `ordered {route, step}`, what `set_plan` holds; `ended {turn, why}`, the last order that ended by itself; the choices: `routes` open now (the AI's first choice first), `steps`, `attackers` (each `{unit, turns}` of research) and `targets`, the civilizations you have met (`team`, `player`, `name`, `at_war`, `reachable`: an army has a way there now, by the AI's reckoning, `can_declare`, `cities_known`, `seen`: its units in sight by type, and the AI's estimates `edge`: your strength in percent of its defence, and `prizes`: its nearest cities you know, each `{name, defenders, take}`, the percent chance your whole army next to it takes it in a turn). `cities`, your own: `id`, `name`, `population`, `guards`, `garrison` (soldiers that stay), `army` (units that come and go), `ordered` (the garrison `set_plan` holds), `lost` (the AI's estimate of the percent chance to lose it within 10 turns) and `eta` (turns to the nearest hostile stack). `units`: your fighting units by type (`count`, `in_cities`) |
| `text` | a plain-text summary for agents |
| `ascii {x,y,w,h,layer}` | an ASCII map, 2 characters per plot, north up, `::` unrevealed; layers `terrain`, `political`, `yield`, `units`; a legend |
| `inspect {kind,oid}` | `{:#?}` of your unit, group, city, player, team, deal, or of an info entry (`UnitType`, `units`, ...) with id or index `oid`; any object, and plots, under debug reveal (a plot holds every team's data: use `plot`) |
| `data` | the static tables (every kind: type, name, texts, the main gameplay fields; missions, commands and builds with their Civ4 hotkeys `keys` and button order `order`), the interface modes' hotkeys, a few global defines (among them the sea's: `sea_range`, `sea_attrition_percent`, `embarked_moves`, `embarked_strength`, `sea_wear_free_turns`, `sea_wear_percent`, `sea_wear_max_percent`) |
| `setup`, `saves` | the new-game lists; the saves of the game's directory |
| `crusades` | crusades and loans (see Crusades): `enabled`, `wars`, `rules`, `military_strength`, `lendable`, `crusades`, `reports` (the `trade` query's `troops` offers loans) |

What you see is what Civ4 shows the player: your units, and others only on plots you see and
when they are not invisible to you (the cargo of a
foreign ship is hidden); cities you revealed (size only while you see them); players you met;
bonuses your techs reveal; improvements, roads and borders as you last saw them.

### Lair and goody hut odds

The plot query's `explore` (and the Explore Lair action's, in the `group` query) gives what
entering a goody hut or exploring a lair can bring, with each chance for the unit, in parts per
million. The map tooltip shows the short form, and the plot panel and the Explore Lair action
show the full table (`assets/app/explore.js`). The lists are the ones the rules draw from
(`ffh_core::ffh::lairs`: each tier's outcome list is built by one read-only function that the
roll and the odds share). Exploration keeps the category roll, then offers two distinct random
results from that category in a blocking `lair_outcome` decision. Only the chosen result takes
effect. Big bad offers show two different monsters, each with its fixed promotion and henchmen.
Outcome probabilities describe the **first offer**, not the player's eventual choice; the
second draw excludes all copies of the first result. The odds treat the RNG as uniform.

- **Lair** (`kind: "lair"`): `epic` (Explore Lair on an epic site: two tiers), `unit`,
  `unit_type`, `level` (the roll is `rand(100) + level`), `tiers` (`[{tier, ppm}]`, tiers
  `big_bad`, `bad`, `neutral`, `good`, `big_good`), and, while the plot is in view (`in_view`),
  `choices: 2`, `outcomes` (`[{tier, key, label, ppm, destroy_pct, replaces_lair}]`),
  `first_offer_lair_survives_ppm` (survival if the first offer were chosen),
  `grace_ppm` (the chance that a grace check passes: early on, the big tiers leave out their
  strongest entries), `big_bad` (the monsters, henchmen and promotions the big bad result picks
  from, by name) and `others` (the other selected units' tiers: every selected unit explores in
  turn). Without a unit: the tiers of a level-1 unit.
- **Goody hut** (`kind: "hut"`): `unit` (the unit that enters first: the odds depend on its
  damage, promotions and experience), `outcomes` (`[{goody, label, ppm, slots, allowed}]`, the
  difficulty's list with each goody's share of its `slots_total` slots and whether the unit can
  receive it now), `attempts` (draws before the hut gives nothing) and `nothing_ppm`.

### Decisions and popups

Civ4 answers some rules questions with popups for a human. `ffh-play` keeps the C++ timing:

* **Deferred** (answered at your next control point, like an unanswered C++ popup): choosing
  production for an idle city, events, diplomatic votes, the secretary general's election, the
  research choice, a city perk (docs/SPECIALTIES.md). They are listed by `pending()` and answered
  with `push_order`, `event`, `vote`, `election`, `research`, `choose_specialty`. An event popup is
  checked when it is shown (it is dropped if none of its choices is possible then); once shown
  it stays until you answer it, even while your own actions make its choices impossible for a
  while (C++ event popups are modal). Ending the turn with
  any open needs `force`; then open events are dropped, votes stay (they abstain after Civ4's
  extra turn) and empty research takes Civ4's automatic pick after turn 4.
* **Blocking** (answered during the rules call that asks, through the session's `Answerer`):
  a free tech, keeping, razing, returning or making a vassal of a conquered city, keeping or
  disbanding a city acquired otherwise, taking control of the Infernals or Mercurians you
  summoned, a deal or an allied loan offered to you, a crusade's spoils draft, a free promotion
  or resource (the cards), a lair's outcome (`decision.rs`, `DecisionKind`). Each offers the C++ popup's options and the advisor's
  pick. A decision's `reminders` (`[{key, name, text, with}]`) are the keywords it names, shown as
  chips under its text.
  An answerer that implements `ask_with` can run the queries meanwhile (through the
  `DecisionReader`; messages, the report and the saves list are not available then).

The advisor is a private `ffh_ai::Ai`; with `autoplay` it plays your slot for N turns.

### Saves, autosaves, journal

With `SessionOptions::saves_dir = DIR`: autosaves at every turn boundary in `DIR/auto/` (the
last 20, `T0057.ffhsave` = the end of turn 57) and `DIR/auto/start.ffhsave` at a new game's
first control point, the journal `DIR/journal.jsonl` (one line per command, decision answer and turn
checkpoint), manual saves `DIR/<name>.ffhsave`. A save is two files: `.ffhsave` (the game, any
tool loads it, your open event popups included) and `.ffhsess` (session state: the journal
position, the latest messages and the turn report).

## Transports: `ffh-play agent` and `ffh-play serve`

Both speak the same envelope (design §4.1). A request is a JSON object with `k` and an optional
`id` (an integer or a string) that the reply echoes:

```
{"id":1,"k":"q","q":"view"}                                     a query (the table above)
{"id":2,"k":"cmd","c":"move","units":[881],"x":15,"y":33}       a command
{"id":3,"k":"answer","decision":17,"option":1}                  or {"advisor":true}
{"id":4,"k":"session","op":"save","name":"before-war"}          a session operation
```

Replies are `{"id":1,"ok":true,"r":{..}}` (a command's adds `log`, the messages it produced, and
`status`; a command Civ4 would confirm answers `{"confirm":{"kind":"declare_war",..}}`, resend
it with the flag), or `{"id":1,"ok":false,"error":"<code>","detail":".."}` with the codes
`invalid`, `not_your_turn`, `decision_pending`, `not_owner`, `gone`, `cannot`, `busy`,
`no_game`, and over HTTP `crashed`.

Session operations (`op`):

| `op` | |
|---|---|
| `new {setup, name?}` | a new game (`setup` as `--setup`; `name`: its directory, default `game-<seed>`; not `auto`, which names autosaves) |
| `war_start {setup, name?}` | the debug start at war (see "Start at war" above; `name` default `war-<seed>`): answered once the search found a start, `{game, war: {player, turn, battle, confirmed, rejected, attacker_name, player_name}}` (`battle`: the AI game's, `confirmed`: the check's, each `{turn, attacker, defender, x, y, attacker_stack, defender_stack}`), or `cannot` when no battle came in 500 turns; meanwhile the published status carries `war_search: {turn}` |
| `debug_battle {battle}` | the Debug menu's battle (see "The Debug menu" below): `battle` is `{attackers: [{type: UNIT_X, level?, promotions?: [PROMOTION_X, ..], cell}, ..], defenders: [..], ground?: open\|forest\|hills\|city, seed?}`, 1 to 5 places a side, `cell` being `row * 3 + lane` (row 0 the front; a large unit's first cell); answers `{log}`, as the query `battle_log` does. Needs no game and changes none |
| `debug_averages {battle}` | the averages of 200 such battles: `{runs, sides: [attackers, defenders]}`, a side `{damage, lost, units, summons}` (damage dealt in centi-HP, its units fallen x100, its units, where its bound summons stand: `[{type, cell}]`). Needs no game and changes none |
| `debug_unit {unit}` | one unit of such a battle (`{type, level?, promotions?}`): `{battle, base, places, held, role, caster, primary, secondary, others}`: its battle sheet and a new unit's of its type, the places it takes, the promotions it has, and what it can have (`DebugUnit::describe`). Needs no game and changes none |
| `debug_game {scenario, name?}` | the Debug menu's game: `scenario` is `{with: [vassal\|trade\|raid\|raided\|seal, ..], seal?: "DOOM_X:STAGE"}` (`seal` is needed with `seal`); answers `{game, situations: [{what, text, x, y, units}]}`, saved as `debug/start` |
| `load {name}` | a save by name: `NAME`, `auto/NAME` or `flags/NAME` in the current game's directory, `GAME/NAME`, `GAME/auto/NAME` or `GAME/flags/NAME` in another game's (as the `saves` query and operation list them); nothing outside the saves directory. An AI-only save is observed |
| `take_over {player, name}` | take over slot `player` of an AI-only save (debugging) |
| `save {name}` | save the game in its directory (`[A-Za-z0-9_.-]`, 1-64, not starting with a dot) |
| `debug {reveal}` | debug reveal on or off |
| `follow {player}` | an observed game: the view follows `player` (the game is not changed) |
| `flag {x, y, note?}` | flag a plot while the game is stopped: the record (above, "Flags"), appended to the game's `flags.jsonl`, its replay's start save pinned in `flags/` |
| `flags` | the current game's flags |
| `saves` | every game directory with its saves (each `{name, path, auto, sidecar, modified}`; `modified`: when the file was written, seconds since 1970, or null) |
| `quit` | end the agent / stop the server |

**Blocking decisions** (keep or abandon a captured city, a free tech, an AI's offer, ...) are
asked in the middle of a command or of the AI turns. While one is open, queries are answered
(from your side; the message log, report and saves list are `busy`), commands and session
operations get `decision_pending`, and `answer` with the decision's id and an enabled option (or
`advisor`) closes it; then the command that raised it gets its reply.

**The agent** prints events as well as replies, one per line:

* `{"ev":"control","turn","year","human","pending","log_next"}`: you have control (at the start,
  after your end of turn, after a load);
* `{"ev":"decision","decision":{id, kind, title, text, options, advisor, context}}`: the next
  lines you send go to the decision;
* `over` (the game ended), `stuck` (a turn did not finish: load an autosave), `no_game`,
  `progress` (with `--progress`, during the AI turns), `answered` (the end of input gave a
  decision to the advisor), `error` (the start failed, exit code 2), `crashed` (a panic, with the
  message, the last autosave, the journal and the `ffh-play replay` command; exit code 3).

A reply that hands control back (`end_turn`, `auto_moves`, `autoplay`, `new`, `load`, or any
command after which nothing is ready while some group has orders to continue: the last ready
unit skipped, fortified or sent on a long move) says `running` and comes first, then the game
runs (the AI turns, or your groups' orders, as Civ4 continues them as soon as nothing is left to
move), then the event. At the end of your input an open decision takes the
advisor's pick, then the agent quits, or with `--on-eof end-turn` ends the turn and prints the
next `control` first.

**The server** answers:

| Request | |
|---|---|
| `GET /`, `/app/*` | the browser client (`index.html`, `app/*.js` modules, `app/style.css`; embedded in the binary, or from `--assets DIR`) |
| `GET /api/status` | the status: `version`, `phase` (`human`, `running`, `decision`, `over`, `stuck`, `no_game`, `crashed`), `turn`, `year`, `human`, `active_players`, `view_version`, `decision`, `over`, `reveal`, `ai_auto_play`, `ms_in_phase`, `map_rev`, `game {dir, journal, autosave}`, `crash` |
| `GET /api/wait?since=V&timeout_ms=T` | the status as soon as its `version` is above `V` (long-poll, at most 60 s) |
| `GET /api/view`, `/api/map` | the `view` and `map` of the last control point or decision (409 without a game); `/api/map?since=R&epoch=E` the tiles changed since (as the `map` query) |
| `GET /api/data`, `/api/setup` | the static tables (with an ETag) and the new-game lists |
| `POST /api` | the envelope; needs the header `X-FFH: 1` |

The server listens on 127.0.0.1 only (unless `--bind`), refuses requests whose `Host` is not
`127.0.0.1`, `localhost`, `[::1]` or the loopback address it is bound to, and refuses a `POST`
without `X-FFH: 1`, so other web pages cannot drive it. A request must arrive whole within 15 s
(408); at most 64 connections are served at once (more get 503). A command's request waits while a decision it raised is open: answer the
decision on another connection (the status shows `phase: decision`). While the game runs (the
AI turns), queries are answered, session operations get `busy` and commands `not_your_turn`,
except `autoplay {turns: 0}` while an AI autoplay runs: it answers `{"stopping": true,
"turns_left": N, "turn": T}` (`T` the game turn the stop was taken at) and the autoplay stops before the next turn slice (FfH `setAIAutoPlay(0)`,
journaled at that slice; your slot is human again at once, and you have control at your next
turn, or at once during yours). The agent reads no input while the game runs, so there an
autoplay runs all its turns. If the rules crash, the
status becomes `crashed` with the report and the server stays up: load the autosave. Report the
bug with the journal and that autosave (`ffh-play replay JOURNAL --from AUTOSAVE`; before a loaded
game's first autosave, the report names the save it was loaded from).

## Protocol conventions

These hold for every request and reply of the protocol (design §4.1):

* **Type references** are accepted as the XML/C++ type name (`"UNIT_WARRIOR"`, `"ORDER_TRAIN"`,
  `"MISSION_FORTIFY"`) or as the integer index. Replies use indices for every type-valued field,
  hard-coded C++ enums included (an `activity` is `2`, not `"ACTIVITY_SLEEP"`); `ffh-play names`
  (later `/api/data`) maps them back. Where a type is optional, `null` or `-1` means none. A name
  of the wrong kind is refused (`unknown UnitType "TECH_X"`).
* **Kinds** with names: all 65 info tables, the 6 GlobalTypes lists without a table, and 15
  hard-coded C++ enums (activities, orders, tasks, player options, tradeable items, ...).
* **Vote choices** are what the Civ4 vote popup offers: `YES`, `NO`, `NEVER`, `ABSTAIN` (also
  `PLAYER_VOTE_YES`, ..., or the values -2, -3, -5, -4), or, in a team vote (secretary general,
  victory), the **team id** voted for (0-34). `NO_PLAYER_VOTE` and `NO_PLAYER_VOTE_CHECKED`
  (-1, -6) are vote state, not choices, and are refused. The `vote` command also refuses a
  button the popup would not show for that vote: team ids in a yes/no vote, YES/NO/NEVER in a
  team vote, a team that is not eligible, NEVER when you cannot defy the resolution, and, for a
  vassal, anything but its master or its own team.
* **Ids** (units, cities, groups, triggered events, votes) are plain unsigned integers; players
  and teams are 0-255. JSON integers are 64-bit signed; a 64-bit hash is sent as a hex string.
* **JSON** is strict: no comments or trailing commas, no duplicate keys, nesting at most 128.
  Errors name the field: ``field `units`: expected an array of (a unit id (...)), got "x"``.
  A member that a command, a query, a `setup`, a session operation or an answer does not have is
  refused (``field `oponents`: unknown field (known: ...)``), so a typo cannot start a default game,
  drop a flag or quietly read a default. The envelope's `id` and `k` are always allowed (`sea`
  takes its sea as `id`).
* **Display names** are the whole description text, with Civ4 markup such as `[ICON_TRADE]` kept
  (`VOTE_LIBERTY` -> "Global Civic: Liberty"). Text FfH2 inherits from BtS is not vendored, so
  those names are derived from the type name (`UNIT_WARRIOR` -> "Warrior"), as are descriptions
  with an unfilled placeholder (`MEMORY_SOMNIUM_POSITIVE` -> "Somnium Positive").

## Testing the browser client

Automated (none of these is part of `cargo test`; `tests/web.rs` there checks that every client
file is embedded and every module import resolves):

```
tools/web-check.sh                       # node --check of every module, node --test of the pure modules
tools/web-check.sh --smoke               # also tools/web-api-smoke.mjs (below)
node tools/web-api-smoke.mjs             # 20 turns through the client's api.js against `ffh-play serve`
```

* `web-check.sh` needs node (it is skipped without it); the pure modules (map maths and map
  deltas, markup, state and Civ4's group cycle, the hotkeys, the tech tree's layout, the API layer
  against a fake `fetch`, the battle screens' log folding, log lines, a formation's cells, a
  starving side's line and the ground's words over the battle fixture, the watch screen's snap:
  each action's timing plan,
  the shade, the roles and their poses) are tested in `crates/ffh-play/assets/test/*.test.mjs`,
  and the static site's page side in `crates/ffh-web/site/test/*.test.mjs` (docs/WEB.md).
* `web-api-smoke.mjs [--turns 20] [--seed 5] [--world WORLDSIZE_TINY] [--opponents 2] [--url URL]
  [--keep] [--verbose]` starts `target/release/ffh-play serve --port 0` (or `--bin`), checks the
  page and its modules are served, plays the turns as the page does (popups, research,
  production, found, builds, moves along path previews, the end-turn gate), checks the cached
  view and map against the status, saves, lists, loads, plays a staged capture whose decision is
  answered while the move's request waits, answers a staged transport picker (`stage load`) as
  the page does, and quits. It also follows the map by tile deltas (`/api/map?since=&epoch=`)
  and compares it with the full map at every check, and at turn 8 and at the end uses the
  screens' requests (a specialist's `+` and `−`, a civics proposal and its revolution, the
  research slider down and back, the trade tables, the inspector) and lets the AI play one
  turn (`autoplay`). A refusal of anything the server offered fails it.

**Manual checklist** (a human tester, `ffh-play serve` and a real browser; also try a narrow
window, and a phone: `ffh-play serve --bind 0.0.0.0` on the same network, or the site):

1. The title screen, *Erebus Goes To Hell*: the HD-2D picture shows and drifts (still under "reduce
   motion"); New game: change
   the civilization (its leaders' cards follow), world size, difficulty, a game
   option and a victory condition; start. The map centres on your units; the top bar shows the
   turn, gold and "choose research".
2. Map: drag to pan across the east-west seam (no seam in the ground, borders or rivers), zoom
   with the wheel and `+`/`-` (or `E`/`Q`) through every step, click and drag the minimap. Hover
   plots: the tooltip names the terrain,
   feature, resource, improvement, owner, and yields while visible. Check hills, peaks, forests,
   rivers, roads, lairs and goody huts, resources, borders, fogged and unexplored plots, a city's
   plate, the unit figures, and the five map layers. Reload
   with `?renderer=flat`: the flat debug map comes back (and Options → Map toggles it).
3. Select the settler (click), found a city (`B` or the Found button): the research popup comes
   first, then the production chooser; choose with a click, try Shift-click (queue) and "Later".
4. Select a warrior: the path preview follows the mouse with turn numbers; right-click moves;
   hold Shift and right-click two or three plots: they are numbered on the map and the warrior
   stays selected; release Shift: the warrior gets them as orders in turn (it moves once nothing
   else waits for orders); `G` then click goes there, `G` then Shift-clicks add waypoints the
   same way (the go-to mode stays on until Shift is released); `Esc` cancels. A move into a
   rival's land asks to declare war (try "Cancel").
5. Group units on one plot (`All`, `Group`), split them, Ctrl-click rows; `Tab` and `Enter`
   go through every waiting group before any comes up again (`Shift+Tab` backwards); move one unit
   of a two-unit stack with different moves (a warrior and a scout grouped, one plot): `Tab` skips
   the stack from then on, as Civ4 does; once nothing waits the End turn button glows and `Enter`
   (or `Space` with nothing selected) ends the turn; `Home`/`End` go through your cities, `F10`
   opens the capital; `Space`, `F`, `H`, `G`
   work on the selection (also pressed right after clicking another unit); a worker's build
   buttons show turns and their keys (`R` road, `I` farm, `M` mine); compare a few keys with
   Civ4's.
6. End the turn with units waiting (the End turn button; `Enter` selects the next unit then): the
   gate lists them; "Select a unit" goes back, "End turn anyway" ends it. During the AI turns the top bar says who is moving. The next turn's report
   and messages appear in the bottom panel.
7. Open a city (double-click, the Cities list, or the button when your units stand in it):
   replace, append (Shift), insert first (Ctrl) and remove (✕) production; click worked and
   unworked plots, `+`/`−` a specialist, hurry, toggle an emphasis and the automation; Next city.
   Then the empire screens: `F6` research from the tree, `F3` pick civics and read the anarchy,
   `F7`, `F2` move a slider, `F4` open a trade with a player you met and propose something
   (`ffh-play stage trade saves/staged-trade`, load `staged-trade/trade`, if you met nobody).
   Switch the map layers (`Ctrl+1` to `Ctrl+5`).
8. Save under a name, load it back (Load lists it and the autosaves); reload the page in the
   middle of a turn and while a decision is open: the page comes back in the same state.
9. `ffh-play stage attack saves/staged-attack`, load `staged-attack/attack`: hover the barbarian
   with the warrior selected (odds, strengths, modifiers), right-click to attack, read the result.
   `ffh-play stage capture saves/staged-capture`, load `staged-capture/capture`: move onto the
   city; the "Raze or keep?" dialog cannot be closed; answer it (or "Advisor's pick").
   `ffh-play stage load saves/staged-load`, load `staged-load/load`: "Later" on the research and
   city popups, load the same save again (they come back); select the warrior in the city's
   stack list, Load: it asks which trireme; pick one, and the warrior is in it.
10. Play 20-50 turns of a normal game: events and votes when they come (each choice's effects,
    "Later"), research done, cities growing, a war with an AI; note anything that looks wrong
    with the turn, the autosave and the journal shown under "Game files".
11. Crash: `ffh-play serve --new --panic-at 3`, end turns until it crashes: the crash screen shows
    the replay command and loads the autosave.
12. Options → Debug tools…: debug reveal on and off, the inspector on your unit, city and player, AI autoplay for
    3 turns, Spectate (pause, step, stop).
13. Watching the AI: a new game with "Spectate" ticked (and "Raging barbarians" for early
    fights): it opens paused, Observing in the top bar; play at the Fast pace, pause, step; a
    move or a city screen change is refused; Follow another civilization (the top bar changes,
    the game does not); after a turn with fights, the map marks them and the tooltip and the
    side panel say what happened; click a stack (its line, each unit's AI role and orders); F
    over it, a note, Flag: the text is copied; the Flags tab lists it, the map has its pennant;
    run the flag's `ffh-play observe --load ...` line: its last checksum is the flag's. Reload
    the page: it comes back paused, observing.

Report a bug with the save or autosave, the journal (`Game files` tab), a screenshot and what you
did.

## Known gaps

* Shift-right-click waypoints are sent when Shift is released, not one by one as Civ4 does (it
  holds the automatic moves while Shift is down instead): the end result is the same.
* Tools → Spectate in a game of your own is the AI autoplay of one turn at a time (FfH's "AI
  autoplay" for your slot, then your turn starts and the next step begins), not an observer slot:
  between two steps your turn starts and ends without you, and the events and votes of your
  civilization are answered by the AI. An observed game (the new-game screen's "Spectate") has no
  such slot: it is an AI-only game.
* An observed game shows the units' moves turn by turn: what moved during a turn shows at its
  end, with the turn's fights and captures marked on the map (not each move as it happens).
* Located messages: combat (killed, died attacking, fled, withdrew), cities captured or razed, and
  the messages of the systems added since FFH2 (armies and muster, sieges, raids, trade, outposts
  and the sea, cards and world rituals, Armageddon's lifeboats) carry their plot; FFH2's other
  messages (city turns, events, diplomacy, techs) are listed without one.
* The keys of the interface modes (go to, route to, the targeted missions) are written into
  ffh-play from Civ4's `CIV4InterfaceModeInfos.xml` (`view/hotkeys.rs`, `INTERFACE_MODES`; not in
  the game data); the other orders' keys are read from the game data (`data/json`: missions,
  commands, builds and automations).
* The autosave at each turn boundary adds about half to the time of an AI turn on a standard
  map (`ffh-play bench`: `Game::save` and the file write, about 7-8 ms a turn against 17 ms of
  `update()`); it is the session's largest cost (its other work is about 0.2%).
* AI players offer you only peace (at war for more than 10 turns, when they want it), a resource
  trade (ffh-ai `offers.rs`, each on its leader's contact cadence), becoming your vassal
  (`vassals.rs`) and allied loans (crusades); they make no demands of you (they do of
  each other: docs/AI.md) or other
  requests (Civ4's other `AI_doDiplo` contacts). The trade screen shows
  an AI's whole gold and gold rate as what it can give (Civ4's AI caps it; that AI code is not
  ported), and Civ4's AI refusals ("we don't want to trade that") are mostly not ported either.
* A path preview for part of a stack uses the whole stack's speed (`approximate: true`).
* Fogged plots show no yield, defence or culture (the rules engine computes them from the real
  improvement, not the one you last saw).
* Automated groups do not count as ready.
* Civ4 ends your turn by itself when nothing is left to move; here you always end it.
* When FfH moves you to another slot during the turn processing, the old slot's messages from
  just before the move are lost (the log has no marker at the move yet, design P7).

## Checklist: a new `Controller` hook

A method added to `ffh_core::Controller` fails `tests/drift.rs` until `human::POLICIES` and
`HumanController` handle it. Decide what Civ4 does for a human there: a popup whose "no answer"
equals not answering yet is **deferred** (record it, answer at the control point with a
command); one where "no answer" loses information is **blocking** (`HumanController::block`
with a `Decision`); AI work Civ4 also runs for humans goes to the advisor.

## The Armageddon ending

docs/ARMAGEDDON_ENDING.md; `view/armageddon.rs`, staged saves `armageddon` and `winter`, screenshots
`tools/armageddon-shots.mjs`.

- **The counter** in the top bar shows the turns left once Armageddon has begun (`100 67 turns
  left`). Its tooltip (`me.doom.ending`: `{began, turns_left, timer, lines, lifeboats, you,
  reminders}`) adds, under the counter's calculation: before 100, what comes at 75 and 100 and
  the turn limit; after, the timer and the lifeboats standing; the lifeboats (sites before 100),
  each `{kind, city, x, y, holder, razed, note}`; how the human wins (`you`); and the
  Armageddon and Lifeboat reminders.
- **The Armageddon screen** (a click on the counter) adds **Lifeboat progress** under the
  lifeboats (`me.doom.ending.races`, each `{key, label, rows, none, note}` with rows of `{who,
  text, mine, x, y}`): for the most cultured city, the Tower of Mastery and the Altar of the
  Luonnotar, a line per civilization in the race, the human's own name marked, or the line that
  says nobody is (`none`).
  - *Most cultured city:* before 100 the city 100 would lock now, the most cultured one that is
    Influential or higher and not the demonic side's (`Galveholm · 2540 culture`, `Locks when
    Armageddon begins.`) or `No eligible city is Influential. A city is Influential at 2500
    culture.`; after, the city locked (`Galveholm · locked`), `Razed.` or `No eligible city was
    Influential when Armageddon began.`
  - *Tower of Mastery:* each standing Tower of Mastery (`Built · Cevedes`), then every other
    civilization with a lesser tower, against the two it needs (`1 of 2 towers: Divination`),
    most towers first; `No eligible civilization has a tower.` The demonic side, which cannot build it, has no such line.
  - *Altar of the Luonnotar:* each standing final altar (`Stage 3 of 3 (final) · Cevedes`), then
    every other civilization with an altar by its stage (`Stage 2 of 3 (consecrated)`), highest
    first; `No eligible civilization has an altar.`
  - A completed wonder and the locked city are lifeboat sites, announced to everyone: their
    rows name the city and its holder and have the Show button, as the lifeboats' list does.
    In any other row a civilization the human has not met is `Unknown civilization`, and the
    leading city before 100 is named and shown only when it is on the human's map.
- **The Endless Winter**, once Auric has ascended: the screen's first part (`me.doom.ending.winter`:
  `{over, city, x, y, owner, text}`) names the city, its holder and where the winter stands (`text`: who
  wins alone and on what, or what they lack), with the Show button; or that it is over, and why. On
  the map the city's plate wears an ice-blue ribbon, `❄ Endless Winter` (the city's `winter`, the same
  text), whose tooltip has the text and the keyword's rule; the tile's tooltip has them too.
- **The city screen** has an Armageddon section (`ending`: `{lifeboat, winter, raze}`, null without
  any): the city's lifeboat line, the Endless Winter's, and for a civilization that razes its own cities the
  button Raze city (`raze`: `{enabled, why}`), asked first, sending `raze_city`.
- **The game over screen** names every winner (`status.over.winner_teams`; `winner_team` is the
  first; `You win` when you alone do) or `No winner`.

## Armageddon events

Players read of **seals** that are restored or broken (docs/ARMAGEDDON_EVENTS.md, "The words"). The
golden age an Elohim or a Sheaim player gets is shown to that player only, in `[COLOR_CIV_RULE]`.

docs/ARMAGEDDON_EVENTS.md; `view/cards.rs` (`me.doom`), `app/armageddon.js` (drawing) and
`app/armageddon_view.js` (the words, unit-tested). Staged saves: `cards` (one cleansed, one failed, one
under way with a Champion on its site) and `doom:DOOM_X[:STAGE]` for each event, which starts it when
the human ends the turn. Screenshots: `tools/armageddon-shots.mjs --only cards` and `--only events`.

- **A start** opens a dialog (`openDoomEvent`), one for each event that began since the human's last
  turn: what the event does, what to do and where to cleanse or defile it (`resultRows`: `Move a
  land combat unit to the Standing Stones and order Restore seal.`), the results, the turns left, and the
  human's cities at risk (`risk`), with the keywords' chips and `Show`.
- **The top bar** has a chip for each event under way (`#doom-events`): its turns left, and who
  cleanses or defiles it and in how many turns. Its tooltip has the results; it opens the site.
- **Alerts** for each act begun or stopped, each end, and the turn Armageddon can no longer be averted
  (`LogTag::Doom`: the report's kind `doom` with its `verb`).
- **The map** marks a known site with the event's name and turns left, and tints the tiles it has named;
  their tooltips say what will happen there.
- **A unit on a site** has the orders `Restore seal` and `Break seal` (`Corrupt seal` for who corrupts them; commands `doom_act`), with the result in
  their tooltips, a badge and a status line while it acts.
- **The counter's tooltip and the Armageddon screen** have the tally (`Restored 3, Broken 1`), what is
  still needed or that Armageddon can no longer be averted, the events under way, those known ahead,
  the thresholds of the unknown ones, and those over with their results.
