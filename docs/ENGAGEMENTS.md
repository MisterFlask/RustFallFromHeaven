# Engagement combat

This game's own land combat (not FFH2's), and the game's only land combat: it is not an option
(the owner's decision, 2026-11-03: `GAMEOPTION_ENGAGEMENTS` was removed). Every game fights
engagements, the AI-only games of `ffh autoplay`, `ffh-stress` and `ai_metrics.py` too (AI
measurements from before 2026-11-03 are of the duel). When units attack a land plot, they fight a
**formation battle** (revision 4, the
owner's Ogre Battle-style engagements, 2026-10-31, designed in a browser prototype): each side's
units stand on a grid of three rows by its lanes and act by row and speed in one round of passes
(three rounds until 2026-11-21, two until 2026-11-29); a side loses when all its units in the battle fall, else when more of them fall, else when they
lose more HP; losing defenders outside a city are pushed back, and the plot falls when they lost
and none of them is left on it. The owner's answers on every FfH combat
ability (Q1-Q13) and the ground rules G1-G5 are in docs/COMBAT_INVENTORY.md (its answers about
rounds, stances and targeting are superseded by revision 4: this document).

**One round, half the HP** (the owner's decision, 2026-11-29). A battle is one round (it was two),
and every unit's battle HP is half what it was: the `hp` of every stat sheet in the data is halved,
rounded half up (120 -> 60, 180 -> 90, 150 -> 75, 100 -> 50, 90 -> 45, 80 -> 40, 70 -> 35, 60 ->
30, 105 -> 53, 45 -> 23; the cards' units 240 -> 120, 200 -> 100, 160 -> 80, 140 -> 70, 40 ->
20). Why: a battle is half as long to watch; the same share of an army falls, because a battle's
hits are halved with the HP (an even hit still takes 20 HP: three kill a frontline unit, six did);
speed counts for more, since a unit killed before it acts has lost all of its battle. What
happened once a round still happens once a round (once a battle now); what was tied to round 1 or
to a round's boundary was re-cut:
`ENGAGEMENT_ROUNDS` 2 -> 1 (the resolver still loops over rounds; `Params::default()` keeps two); `ENGAGEMENT_CHARGE_BONUS` 100 -> 50, for
the whole battle; wading is a speed penalty for the whole battle (`ENGAGEMENT_WADING_SPEED_PENALTY`,
6; `ENGAGEMENT_WADING_PERCENT` is gone; the ground's rule
is the resolver's); `ENGAGEMENT_HILLS_ATTACKER_PERCENT` 85 -> 75 (an edge compounds less in one
round: the measurement below); the Trench's attacker hits 80% for the whole battle (60% in
round 1); the Moat and the Fog hold melee and shots in the first pass (`hold_melee_passes`,
`hold_shot_passes`), the Siege Colossus bombards in the first pass (`engage_first_pass`), war
drums' speed and the Whisperer's madness last the first pass (each was round 1); every fighter
that knows one casts ONE charm or hex at the opening, for no action, the Lullaby's too (one a SPELL action
from its first, never in the last round, before; a fighter with no SPELL action casts it as its innate
spell, below); the Abjurer ends the enemy's charms at the start of the second
pass (round 2); `round_percent` is `pass_percent` (the same values, by pass); the Templar heals 10
HP after the first pass (20 at each round's end); `ENGAGEMENT_MISSILE_PERCENT` 50 -> 25 and a
ship's shore fire half a SHOOT hit (the once-a-battle hits that scale with base damage; those that
are a percent of max HP are unchanged: the defensive strike, the Thunderhead Tower's 30%, the
Halo). Unchanged: base damage (40), heals, armor, first strikes, Wardance, the Spellsword, the
Sentinels' rule (their HP is `UNIT_SENTINEL`'s sheet, 50 now, grown by the city's defence).
(2026-11-30: the Sentinels were replaced by city guards, real units: docs/SIEGES.md.)

The measurement behind it (2026-11-29, `ffh battles`, 57 squad matchups of 5 places a side x 400
battles: early Axemen, Archers, Horsemen, Warriors; mid Champions, Longbowmen, Horse Archers,
Assassins, Fire II Mages; late Phalanxes, Crossbowmen, Knights, Arquebuses; open ground, plus
hills, forest and walls; one round at double base damage, the same battle as half HP but for
armor): actions a battle 29.8 -> 14.5; units that fall 40.4% -> 40.1%; mirrors and equal-speed
matchups unchanged within noise (3 Axemen + 2 Archers against themselves: net HP share -0.1 ->
-0.3). With the charge bonus left at 100 the mounted squads' mean margin over 14 matchups went
from +31.4 points of net HP share to +47.1, and 3 Knights + 2 Arquebuses against 3 Phalanxes + 2
Crossbowmen flipped (-21.1 -> +14.1); at a bonus of 50 the margin is +35.4, at 25 +23.8, at 0
+10.3, so on that stand-in 40 put it where it was. The defender's edge on hills shrank (Axemen +
Archers attacking the same: -28.9 -> -20.3).

The rules as built (the same day and matchups, half HP in the data; `river` matchups added):
actions a battle 15.0, units that fall 37.8%. The mounted squads' margin is +23.6 at a charge
bonus of 30, +28.4 at 40 and +32.3 at 50 (+31.4 under two rounds), so the bonus is 50. An edge
compounds less in one round than over two, where the second round was fought by the survivors: on
hills, with the attacker's hits at 85%, 3 Axemen + 2 Archers attacking the same came to -20.5
(-28.9 under two rounds) and 3 Champions + 2 Longbowmen attacking the same to -33.5 (-42.0); at
80% -23.7 and -37.4; at 75% -27.4 and -41.2, with 5 Horsemen on the Axemen's squad at +4.0 (+4.0)
and the Horse Archers' squad on the Champions' at -6.0 (-6.0), so the hills' percent is 75. Walls
moved less and are left (-33.9 -> -28.7, -38.1 -> -36.3, -48.4 -> -41.1). What moved most with
the final numbers: the Assassins' squad (speed 7, stabs reaching the rear) against the Horse
Archers' (-13.9 -> -0.6 attacking, +15.7 -> +5.4 defending) and against the two Fire II Mages'
(+23.0 -> +36.0): the fast reach the casters and archers before they act; 3 Knights + 2 Arquebuses
attacking 3 Phalanxes + 2 Crossbowmen (-21.1 -> -13.2); 5 Horsemen on 3 Axemen + 2 Archers
(+44.4 -> +52.2). A river (speed - 6), against the same matchup in the open: the Axemen's squad on
itself -1.0 -> -17.8 (the attackers lose 52% of their units and kill 26%, and win 16% of battles
against 47%); the Champions' on itself -1.9 -> -25.9; 5 Horsemen on the Axemen's +52.2 -> +16.7;
the Horse Archers' on the Champions' +39.2 -> -11.9. Not measured: squads of charm casters (the
`casters` and `spells` labs), healers, summons, sides of two squads.

**Pressing on at a city: the assault** (the owner's decision, 2026-11-29; `engagement/assault.rs`).
One battle of one round never takes a defended city (3 Champions + 2 Longbowmen on 3 Axemen + 2
Archers in a fortified city: 0 captures in 400 battles), so the attacker may press on. The
defenders have no choice in it (a city's defenders never retreat), so nothing is decided on the
other player's turn; a rule by which either side chose to press on or to retreat after each round
was considered and dropped for that. A unit that fought as an attacker in a battle against a plot
with a city, and lives, may attack that city again the same turn, at no movement and whatever
movement it has left, up to `ENGAGEMENT_ASSAULT_BATTLES` (3) battles against it a turn, the first
counted (`Unit::assault`: the city's plot and the battles fought there this turn; reset with the
turn). Each is an ordinary engagement, with its own plan, forecast, log and report, and the
defending squad the rules pick for any battle. Only the first costs the unit's attack and its
attack's movement; a unit with a battle of its assault left may attack only that city (Blitz
keeps its extra attack for another plot; a unit that has fought its battles against a city attacks
it no more that turn, Blitz or not). The city's buildings strike the attackers before the
assault's first battle only (the Thunderhead Tower); the Moat holds only the first battle at a
city each turn and shore fire is once a ship a turn, as before. A sally (docs/RAIDS.md), a battle in the
fields, a forced attack (`unit_attack`: Taunt, events) and a plot without a city neither start nor
continue an assault. The preview says which battle an attack would be (`assault: {battle, of,
text}`: the plan's line `Assault: battle 2 of 3.`, its tooltip the rule, `TXT_KEY_ENGAGE_ASSAULT_RULE`);
the `engage` reply's `press_on` says that units of the squad may attack the city again, and the
report and the watch screen's end then offer **Press on** (`P`), which opens the plan of the next
battle. The AI presses on by the test it launches an attack with, run again after each battle
(after the first battle it also goes on at `military::TRADE_BAR`, 500, when more of theirs than
ours are expected to fall): the strike (`campaign::strike_forecast`) on the forecast of the
assault that presses on (`forecast::decide_assault`, 2026-12-06), and a field army's group assault
on a city too (`military::assault_forecast`, 2026-12-23); the barbarians'
one-move units do not (their loops count only units with movement left).

Measured (2026-11-29, `ffh battles` with the ground word `press:3`: the squad presses on to its
third battle whatever the odds; 400 turns each, a city fortified 5 turns): the Champions' squad on
the Axemen's takes the city in 47.5% of turns and is wiped out in 38% (one battle: 0% and 0%); 5
Horsemen on the same 76% and 14%; against Walls the Champions' squad 4.5% and 63%; the Axemen's
squad on itself 1% and 96.5%. The forecast of an assault that presses on is
`Game::engage_forecast_assault` (2026-12-05; docs/CALIBRATION.md, "P1: the near-zero bin"): it
moves the strikes the AI forecast under 10% that took the city out of that bin. The strike
decides on it since 2026-12-06 (docs/AI_LOG.md, "The strike on the pressing-on forecast"). Its
bounds in memory and time (`FORECAST_MAX_ASSAULT_PLANS`, `FORECAST_MAX_ASSAULT_COPIES_MADE`) cut
a run that needs a battle plan past them short; such a run is left out of the forecast (2026-12-06;
before, it counted as the city not falling). The strike orders each battle by a unit taken out of
its stack, which rejoins the stack after the battle (2026-12-06): left alone through the army
sync at the battle's end, it stood in an army and a squad of its own, and the assault fought as
fragments of the squads the forecast fields (docs/AI_LOG.md, "The go-on gate and the strike's
60-89%, counted; the launcher rejoins its stack"). Open:
the AI's other decisions still read the forecast of a turn (`engage_forecast_waves`, each unit
once, a plot's units as one force in the auto formation): the field attacks and the field armies'
group assault.

Naval and air combat stay the duel.

Code: `crates/ffh-core/src/engagement/` (`mod.rs` lists the modules): the pure resolver is the
`ffh-battle` crate (`crates/ffh-battle`, re-exported as `engagement::formation`:
`formation::resolve`, the auto formation `formation::auto_arrange`); on `Game` the
dispatch rule (`state.rs`), the units' rows, HP and A and Dv per hit (`stats.rs`),
the slots (`slots.rs`), who can fight (`pick.rs`), where each side's units stand (`arrange.rs`),
the engagement (`engage.rs`, `apply.rs`, `sink.rs`), the reports and the battle log
(`report.rs`), and the attack preview (`preview.rs`). Tests: the resolver's in
`crates/ffh-battle/src/tests.rs` (and `magic_tests.rs`); scenarios in `crates/ffh-core/tests/engagements.rs`; slots, who fights and
the formations in `tests/engagement_pick.rs`; the preview in `tests/engagement_preview.rs`; the
units' stats in `tests/engagement_stats.rs`; state and saves in `tests/engagement_state.rs`; the
data in `crates/ffh-data/tests/engagement_data.rs` and `engagement_overrides.rs`.

## The rules

**The field** (the owner's decision, 2026-11-21: frontage is gone; 2026-12-01: squad sizes unlock
with technology). One battle is one squad against one squad (below, "Squads"). Each side stands on
a grid of 3 rows (front 0, middle 1, rear 2) by 3 lanes, and commits up to its team's squad size
(`Game::team_squad_places`: starts at `ENGAGEMENT_SQUAD_PLACES_BASE` (3), +1 at Warfare, +1 at
Military Strategy, capped at `ENGAGEMENT_SQUAD_PLACES` (5)), whatever the ground (`slots.rs`; the
slots of a side no longer change with the terrain, a feature, hills, a river or a city's defence).
A large unit (`bLarge`, below) fills two cells side by side in one row and counts 2 places, and is
the front or back unit of both its lanes. Nothing stands on top of a squad: a city's guards
(docs/SIEGES.md) are units in a squad of their own. (Until 2026-11-30 a walled city's Sentinels
held fixed cells in the defender's front row, on top of its squad.)

**Squads** (the owner's design, 2026-11-21; `army/squad.rs`, `engagement/squads.rs`; tests in
`crates/ffh-core/tests/squads.rs`). Every land unit that fights stands in a squad: a 3 by 3 grid
of up to its owner's squad places (3 -> 4 -> 5; the Doviello one fewer), kept between battles (`Game::squads`,
`Unit::squad`, `Unit::squad_cell`, `row * 3 + lane`). A side of a battle has the slots of its
squad's owner: on a tile that holds several players' units (allies, a friend's units in a city)
the defender's slots are those of the owner of the squad that defends (`Game::engage_def_slots`),
whoever the tile's first unit belongs to.

- *Bodies.* A squad belongs to an army, a city's garrison, a city's guards (`SquadBody::Guard`:
  that city's guard units only, docs/SIEGES.md), or none (loose: heroes, summons,
  animals, units on their way to a city's waypoint, the barbarians' units). A guard stands only in
  its city's guard squad, no other unit can be put in it, and it is always Auto: the commands
  below refuse or skip guards **(default)**. Mages and recon units
  are army units since 2026-11-29 (docs/ARMIES.md, "Army units"): they stand in their army's or
  garrison's squads by default. Moving a soldier between ordinary bodies
  transfers it under the same conditions as joining the army or garrison.
- *Hero squads.* Heroes start in separate hand-set formations. Each hero and
  every explicitly assigned companion keeps the chosen cell as long as they
  remain together. Joining a hero preserves the soldier's current army or
  garrison. Resolve these cells before automatic arrivals or an army's deal.
  Soldiers cannot appear in both forces. A lost or departed hero leaves the
  companions under normal rules unless another hero remains in the squad.
- *Military State.* The squads of an army (a commissioned one, below) are the game's; every other
  squad is arranged as under any civic (docs/MUSTER.md, section 7). An army's soldiers can still
  join a hero, including one outside the current battle line.
- *Auto and hand-set.* An ordinary squad is Auto until its owner moves a unit in or out of it: an Auto
  squad is arranged by the auto formation (below) whenever it is read. A hand-set squad keeps its
  units' cells; a unit that dies leaves its cell empty.
- *The layout* (`Game::squad_layouts_at`): each unit keeps its squad and cell while they are valid
  (its owner's squad, of a body that accepts it on this plot, the cell free and in the grid, room
  left); every other unit **arrives**: it joins the first squad in order (armies by id, the
  garrison, the loose squads; each body's by id) that accepts it, has room for its places and a
  free cell in its best row (the first of its rank order; two side by side for a large unit), else
  forms a squad of one. (The guard squad ranks after the garrison's, before the loose ones.) Battles and views read the layout, so it holds between syncs.
- *The sync* (`Game::player_squad_sync`, with every army sync): new squads get ids, units their
  squad and cell, squads no unit holds go. A squad of two or more units, or a hand-set one, whose
  units all left its body for one other body together (split off into a new army, merged into
  another) moves to that body; a lone unit of an Auto squad arrives instead.
- *Commands*: move a unit to a cell of a squad on its plot (a unit of the same size in that cell
  swaps with it; a full squad refuses) or to a new squad (`squad_move`), both squads becoming
  hand-set; Auto (`squad_set_auto`); auto-sort (`squad_auto_sort`): the units of the chosen squads
  of one plot, each body's apart, dealt into as few squads as hold them, front-line units (strikes and
  charges) first, strongest first, in snake order (I, II, III, III, II, I, ...) so each squad gets
  a front, then the other kinds in the auto formation's order, each squad Auto. **Every squad but
  the last is full** (the owner's request, 2026-12-30): 4 units at a squad size of 3 stand 3 + 1
  (they stood 2 + 2), 6 at 5 stand 5 + 1, and the short squad holds the weakest of each kind dealt
  to it. In the lab (`ffh battles`, 400 runs, old -> new): 4 Warriors take a capital held by its 3
  Palace Guards in 10% -> 33% of turns, 6 Axemen one held by 5 in 59% -> 93%, losing 282 -> 126
  hammers. In defence of a field tile it is a trade: 4 Warriors lose the tile to 3 Warriors in 57%
  -> 17%, but to two squads of 3 in one turn in 83% -> 100%, because the leftover squad fights the
  second battle.
- *The attacking squad.* The order names one of the attacker's squads on its plot (its units that
  can attack the plot fight; the others leave their cells empty); without one, the strongest (the
  sum of its fighting units' A against nobody in particular, a large unit's double).
  A human movement order under Military State selects the force represented by the
  moving group after the normal visibility and war checks. A single eligible hero
  squad uses its chosen cells. An army or garrison uses its strongest eligible line.
  A mixed or unmatched order keeps the default. Units that
  stand in no squad (an attack from a ship) are formed into squads by the auto formation.
- *The defending squad* (the owner's rule, 2026-11-21: first who has fought least, then the best).
  Of the defenders' squads on the plot (each owner's, its candidate units), those that fought the
  fewest battles this game turn (`Squad::fought`, attacking or defending) may fight, so none fights
  twice in a turn before every other has fought once. Of those, each is played against the
  attacking squad `ENGAGEMENT_DEFENSE_PICK_RUNS` (6) times on a private RNG seeded from the battle
  (no draw of the game's), and the one with the best result for the defender fights (the most
  attacker HP lost less defender HP lost, each unit's loss in permille of its HP; ties: the first).
  The other candidates are the defender's reserve. **Guards fight last** (the owner's decision,
  2026-11-30; docs/SIEGES.md): a squad made only of guards is a candidate only when no other squad
  of the defenders on the plot can fight; while one can, the guard squads are part of the reserve.
  When the defending squad loses outside a city,
  the reserve is pushed back with the line's survivors ("The result"), so one squad's lost battle
  moves the whole stack off the plot.
- *The AI* leaves hero squads intact and auto-sorts each ordinary body whose squads could be fewer
  (`squad_bodies_to_sort`) at the start and the end of its turn (`ffh-ai/src/squads.rs`).
- *A commissioned army* (on screen simply an "Army", a land group formed into one under Military
  State; docs/MUSTER.md, section 7; 2026-12-01) has no squads of its own: at
  each battle one squad is dealt from its units that can fight it, each kind's share of
  auto-sort's first squad, the units that fought the fewest battles this turn first
  (`Unit::fought`), then the healthiest. A soldier can leave the deal to
  accompany a hero. The player cannot rearrange the deal itself. As a defender its dealt squad counts as its unit that fought most; its other units are the
  reserve.

**Each unit's own rows** (the owner's decision, 2026-11-06: there are no roles). Every land unit
type has, in `units.jsonc`:

| Key | What | Absent |
|---|---|---|
| `stats` | its numbers (docs/UNIT_STATS.md) | warns |
| `engage_rows` | what it does from each row: three rows, front, middle and rear, each an `action` and its `count` | warns; no action from any row |
| `engage_row_order` | its rank preference: `FRONT`, `MIDDLE` and `REAR`, once each, in the order the auto formation tries them | warns; front, middle, rear |
| `large` | it fills two cells of a row and counts 2 slots | one cell |

The battle levers (docs/UNIT_ROLES.md, built 2026-11-06), each optional:

| Key | Where | What | Absent |
|---|---|---|---|
| `pattern` | a row of `engage_rows` | whom else the row's action hits (below) | `SINGLE` |
| `damage_vs` | unit, promotion | percent more damage to units of each unit combat (below 0: less) | 0 |
| `resist_vs` | unit, promotion | percent less damage from units of each unit combat (below 0: more) | 0 |
| `damage_vs_large` | unit | percent more damage to large units | 0 |
| `damage_vs_guards` | unit, promotion | percent more damage of its hits to city guards (docs/SIEGES.md) | 0 |
| `armor` | unit, promotion | HP off each physical hit it takes (at least 0.01 HP gets through) | 0 |
| `armor_piercing` | unit, promotion | its hits ignore armor | no |
| `pursuit` | unit, promotion | a hit of it cannot be withdrawn from | no |
| `bodyguard` | promotion | once per battle it takes a hit that would kill the ally behind it ("Bodyguard" below) | no |
| `heal_percent` | unit | its heal, in percent of `ENGAGEMENT_BASE_DAMAGE` (40; the game shows it in HP) | `ENGAGEMENT_HEAL_PERCENT` |
| `target_preference` | unit | unit combats it goes for first | none |
| `pass_percent` | unit | its hits' damage in passes 1, 2 and 3 (and later), percent (`round_percent`, by round, until 2026-11-29) | 100 each |

A unit's `damage_vs`, `resist_vs` and `armor` are its type's plus its promotions'.

```jsonc
"engage_rows": [{"action": "STRIKE", "count": 2}, {"action": "STRIKE", "count": 1}, {"action": "STRIKE", "count": 1}],
"engage_row_order": ["FRONT", "MIDDLE", "REAR"],
```

An action is STRIKE, CHARGE, STAB, SHOOT, SPELL, BOMBARD, HEAL or NONE. A row's count is above 0
exactly when its action is not NONE, and some row acts; rows that are not three, an unknown action
or rows that break those rules warn at load and read as none. A unit's **kind** is what it does from
the row it prefers (the first of its rank order); the auto formation sorts by it. A striker that
holds a promotion with `anti_flank` (Formation) is **anti-flanking** (Q7), and so is any unit with the
Pikeman career, whatever it does and wherever it stands (docs/PROMOTIONS.md;
`Game::unit_engage_anti_flank`). A **flanker** is a unit whose rows have a CHARGE.

When the roles went (2026-11-06), each unit type's rows and rank order were written from the role
it had, so every battle played the same (same seeds, same game checksums). Those were:

| Was | Unit types | Front | Middle | Rear | Rank order |
|---|---|---|---|---|---|
| Frontline | melee, animals, beasts, recon, units without a unit combat | 2 strike | 1 strike | 1 strike | front, middle, rear |
| Screen | a frontline unit with Formation: anti-flanking | 2 strike | 1 strike | 1 strike | front, middle, rear |
| Flanker | mounted | 2 charge | 1 strike | 1 strike | front, middle, rear |
| Assassin | recon with Marksman free (the Shadow and its variants: 1 stab in every row since 2026-12-24) | 1 stab | 2 stab | 1 stab | middle, rear, front |
| Archer | archers, the Airship | 1 shoot | 2 shoot | 2 shoot | middle, rear, front |
| Siege | siege | none | 1 bombard | 2 bombard | rear, middle, front |
| Arcane | adepts | 1 strike | 1 spell | 2 spell | rear, middle, front |
| Divine | disciples (seven that never cast were Frontline) | 1 strike | 1 heal | 2 heal | middle, rear, front |

Since then (each recorded in docs/PORTING.md, "Changes from FFH2"): the recon units that do not
stab strike twice from the front and shoot once from the middle and the rear, and prefer the
middle row, then the front, then the rear (2026-11-06); the Battering Ram fights as a melee unit
(2 strike / 1 strike / 1 strike, front first) instead of bombarding from the back (2026-12-09).

A unit's numbers (HP, attack, defence, magic, magic defence, accuracy, evasion, crit, speed) are its
own stat sheet's plus what its promotions and levels add (docs/UNIT_STATS.md, docs/PROMOTIONS.md;
below). The sheets began as the roles' old values (HP as it
was before the halving of 2026-11-29, above, which made them 60, 50, 40, 35 and 30): HP 120
frontline, 100 flanker, 80 archer and siege, 70 arcane and divine, 60 assassin; attack and defence
the unit's strength times the role's percent (flanker 110/80, assassin 120/60, archer and siege
100/60, arcane and divine 100/50, screen defence 110); speed 4, screen 3, flanker 6, assassin 7,
archer 4, siege 1, arcane and divine 3; evasion 10 for flankers and 15 for assassins, crit 10 and
25 for assassins; accuracy 90.

Units of tier `ENGAGEMENT_EXTRA_ACTION_TIER` (4) and above and heroes get
`ENGAGEMENT_EXTRA_ACTIONS` (1) more actions in their best row, the row with the most (the first
such). The Fusillade career gives one more there too. Speed is the unit's (below)
plus `ENGAGEMENT_FIRST_STRIKE_SPEED` (2) per first strike and per
chance first strike rolled at the battle's start (first strikes are speed now; immunity to first
strikes has no effect in an engagement).

**Republican drill** ([Armageddon civilizations](ARMAGEDDON_CIVS.md)). At deployment
an angel officer gives gunpowder infantry in the squad +15 Accuracy, +15 Magic Defense and
+1 Speed. Another gunpowder infantry unit in the same lane gives a Fusilier +10 Accuracy.
An Ashen Seraph adds 20% to the attack of the squad's People's Cannons. Each bonus applies
once. The formation of the committed fighters sets these bonuses before an ambush, a pull
or a death. The forecast and battle use the same rule. The plan and replay send each
fighter's contributions in `calc`. The headlines include drill. The underlying attack and
magic defense breakdowns keep the unit's own terms. Only the replay includes the results
of the rolls for chance first strikes.

**Per-unit values** (the owner's requests, 2026-10-31 and 2026-11-06; docs/UNIT_STATS.md).
Promotions change a unit's stats (`stat_changes`); a missing or out-of-range value warns. One
accessor per value resolves the unit: `Game::unit_stat` and `unit_engage_max_hp`, `_speed`,
`_accuracy`, `_evasion`, `_crit` (its sheet, its own points and percentages), `unit_engage_rows`,
`unit_engage_best_row`, `unit_engage_actions` (with the extra action), `unit_engage_row_order`,
`unit_engage_kind`, `unit_engage_anti_flank`, `unit_engage_flanks`, `unit_engage_large`,
`unit_engage_spell` (stats.rs, arrange.rs); the rules' fighters, the auto formation, the preview,
the view and the client read these.

**What the player is told** (docs/HUMAN.md, "The Unit Card"): a unit's and a unit type's card
shows these per-unit values as a battle sheet the server computes (`ffh-play`'s
`view/unit_card.rs`), a fresh unit of a type through the same functions as a unit
(`stats::stat_value`, `engage_rows_of`, `engage_spell_of`, `magic_terms_of`;
`formation::mean_damage`, `hit_chance`, `crit_chance_of`, `spread`). A change to a rule below
that the keywords' reminders state (what a kind reaches, a pattern's extra hits, their
percentages) needs its reminder in `data/text/en.tsv` changed with it.

**Action kinds and reach** (`ffh_data::ActionKind`):
- STRIKE: the front unit of each enemy lane; physical; a crit knocks the target back.
- CHARGE: where flanking works (the defended plot has no city and no forest or jungle), every
  enemy on the field, the target the one with the highest threat for its HP left (threat: its A
  times its actions from its current row; compared `threat_x x hp_y`), and
  `ENGAGEMENT_CHARGE_BONUS` (50) % more damage (the cavalry's charge in the field, the owner's
  request; 100 in the first of two rounds until 2026-11-29). Elsewhere it is a STRIKE (front reach, no bonus, the normal choice; the log says
  strike). Physical; a crit knocks back.
- STAB: any enemy. Physical.
- SHOOT: the backmost unit of each enemy lane. Physical, `ENGAGEMENT_SHOOT_MISS_PERCENT` (10) more
  miss.
- SPELL: the backmost unit of each enemy lane. Spells bypass accuracy. Mirror Image can
  avoid the first attack. Wild Magic allows critical hits. A caster that knows a
  damage spell (below) casts it at its `battle_power` (100 when absent) with its `battle_pattern`
  (none: a splash); one that knows none casts the magic bolt, `ENGAGEMENT_BOLT_PERCENT` (60), one
  target (or its row's pattern). The log names the spell.
- **Battle spells** (the owner's decisions, 2026-11-05 and 2026-11-06). A unit's battle spells
  (`Game::unit_battle_spells`, `GameData::engage_battle_spells`) are of the spells whose
  promotion, unit, unit class, unit combat and religion prerequisites it meets (not a Wonder's
  outcomes, below):
  * its **damage spell**: of the spells with `iDamage > 0`, `battle_only`, a `battle_power` or a
    `battle_wonder` (and no heal or charm), a Wonder first, then the most output
    (`GameData::battle_spell_output`: the power times `100 +` what its pattern adds when every
    extra target is there: a splash two at 50%, VOLLEY, PIERCE and CLEAVE two, SWEEP three,
    TRAMPLE one, each at its percentage), then the highest `iDamage`, then the lower id;
  * its **heal** (`battle_heal`: percent of a hit, `battle_pattern` SINGLE or SWEEP), the
    strongest: cast with a SPELL action in place of the damage spell when an ally on the field is
    missing at least half of the heal (the most hurt ally, as HEAL);
  * its **charms and hexes** (`battle_charm`: `{"side": "OWN"|"ENEMY", "rows": "FRONT"|"ALL",
    "damage", "taken", "accuracy", "evasion", "crit", "speed"}`) of a sphere tier no lower than
    its damage spell's (`GameData::spell_tier`: Fire II's Fireball is 2, Law I's Hold the Line 1;
    the bolt is 0). As the battle opens (round 0, with the opening casts, the casters in their order
    of speed) every fighter that knows one casts ONE charm or hex at the opening, for no action: a
    caster (a SPELL action in its rows) the first of
    those by the highest tier (Earth III's before Earth II's before Earth I's), then by id (the
    owner's decision, 2026-11-29; before, it cast every one it knew with its first SPELL actions,
    one an action, none in the battle's last round); a fighter with no SPELL action casts it as its
    innate spell (below). It draws nothing and lasts the battle, on the
    units of that side on the field as it is cast (the front row: row 0 then); the caster's SPELL
    actions are its damage spell or its heal. `damage` and `taken` are percent more damage dealt
    and taken (each hit times `(100 + dealt)(100 + taken)` before armor); accuracy, evasion, crit
    and speed are points (speed orders the passes).

  * its **innate spell** (the owner's decision, 2026-12-10: "the spirit is: this unit is able to
    do a thing that's themed in the related way"): a fighter that knows a battle spell (damage,
    heal, charm or hex; not illusions) but has no SPELL action in its rows (no magic: about 27 unit
    types hold a sphere without it, from the Firebow to the Sphener, and the golems a Blasting
    Workshop gives Fire II) and casts no strike spell (the Spellsword's) casts ONE spell once as the
    battle opens (round 0), for no action, on either side, every battle
    (`GameData::engage_innate_spell`, `stats::innate_spell_of`, `Game::unit_innate_spell`;
    `formation::Innate`): of everything it knows the highest tier; within a tier a charm or hex
    before a damage spell (a Wonder and the battle-only spells among them: Fireball, Ring of Flames,
    Crown of Brilliance) before a heal; then the lower id. So Bambur opens with Keen Edge, a Vampire
    with Quicken, a Priest of Winter with Chill, Mardero with Corrode, Loki with Daze, a Firebow and
    a Seraph with Firebolt, a Radiant Guard and Ratha with Sunburst, a Fire II golem with Fireball,
    a Druid and Yvain with Thornlash, a Devout and a Sphener with
    Mend, Arthendain with Healing Light. A charm or hex is cast with the casters' charms (by speed);
    a damage spell or heal with the opening casts (after the charms, by speed, Contingency's with
    them). Its damage spell is the caster's spell (its power, pattern or splash, the target's
    resistance to its damage type, SPELL's reach) with the unit's attack standing in for its magic:
    its sheet's attack plus its own points at `ENGAGEMENT_INNATE_MAGIC_PERCENT` (15), x10, under
    its own attack percentage (the shape of the Spellsword's half attack; `stats::innate_magic_terms_of`,
    the card's calculation `innate_magic_calc`); nothing else that reads its magic changes. A heal
    heals the most hurt ally on the field (as HEAL, with no "half the heal" threshold) and does
    nothing, with no event, when no ally is hurt; heals and charms do not scale with magic (no
    battle heal or charm does), so neither does an innate one. It never becomes a caster: its rows,
    its kind and the auto formation are unchanged. The unit card names it (`Innate: Firebolt`, the
    **Innate** keyword, the magic with its calculation and the hit against the reference defences).
    The percentage was set in the battle lab (`ffh battles`, 200 runs a line, open ground, squads
    of 5; the attackers' wins): 5 Firebows on 5 Longbowmen 32% without the rule, 52% at 15, 72% at
    25, 90% at 50, and 5 Longbowmen on 5 Firebows 51%, 31%, 18%; 5 Radiant Guards on 5 Swordsmen
    49%, 59% at 15, 60% at 25, 98% at 50. An innate charm is the caster's charm at its full value,
    and a charm that moves speed decides an even battle whoever casts it: 4 Champions and a Priest
    of Winter on 5 Champions 56% -> 96% (Chill), 4 Champions and a Vampire 48% -> 72% (Quicken),
    5 Vampires 8% -> 84% (five Quickens add up), against 4 Champions and a Body I Mage 88% before
    and after (the same Quicken from a caster).

  So a caster of several spheres casts its first charm or hex of its damage spell's tier or above
  as the battle opens, then its damage spell with every SPELL action, the same at every target (its
  damage type is not chosen against each target's resistances), or its heal when an ally is hurt
  enough. A caster has at most two spheres of its own choice (docs/PROMOTIONS.md, "Arcane careers"):
  a mage with Fire I and Enchantment I opens with Keen Edge, then casts Firebolt; one with Fire II
  and Law I casts only Fireball. An attack that belongs to a creature (Fire III's Firestorm) is that
  creature's, on the caster's command ("Summons"), not the caster's damage spell: an archmage with
  Fire III and Law III opens with Aegis, then commands its Fire Elemental, and casts Fireball itself
  once the elemental has fallen.

  **Wonder** (Chaos III; the owner's request, 2026-11-06): a `battle_wonder` (`{"SPELL_X":
  weight, ..}`) is a damage spell whose every cast rolls one of its outcomes by weight ("Engagement
  wonder", the action's first draw) and casts it as the caster's own: a damage spell (of Wonder's
  damage type: none, so no resistance cuts it), a heal (nothing when no ally is hurt) or a charm or
  hex. The outcomes are `battle_only` spells of their own (`SPELL_WONDER_*`), known by no unit
  (`wonder_outcome`); the log names the outcome. Wonder stays a map spell as well.

  | Outcome | Weight | Effect |
  |---|---|---|
  | Starfall | 3 | power 170, splash |
  | Thunderclap | 2 | power 200, VOLLEY |
  | Smite | 2 | power 300, one target |
  | Blessing | 2 | own side +20% damage, +10 accuracy |
  | Sanctuary | 2 | own side -20% taken |
  | Doom | 2 | enemy side +20% taken, -10 evasion |
  | Renewal | 2 | heal 120, SWEEP |
  | Time Warp | 1 | own side +6 speed, +15 evasion |
  | Backfire | 1 | own side -15 accuracy |
  | Butterflies | 1 | nothing |

  A unit with magic that knows any battle spell casts with SPELL in place of each attack, in every
  row: its strikes, charges, stabs, shots and bombards are SPELL actions, the same counts
  (`rows_with_battle_spell`); a healer (a row that heals) keeps its rows. So a Fire II mage casts
  Fireball from the front row too, and Meshabber, Mary and Auric Ascended (heroes with a battle
  spell of their own, given a caster's magic: 110% of their attack) cast Fireball, Contagion and
  Greater Snowfall in place of their strikes. A `battle_only` spell is cast only in battle, never
  on the map (`unit_can_cast` refuses it). Each [chosen sphere](PROMOTIONS.md#arcane-careers)
  grants at most one battle effect per tier, including summons. A blank cell leaves the tier
  to strategic effects. A creature listed with an attack delivers that attack on command.

  | Sphere | I | II | III |
  |---|---|---|---|
  | Air | Shock: lightning 80, VOLLEY | Maelstrom: lightning 100, splash | Air Elemental with Chain Lightning (150, VOLLEY) |
  | Body | Quicken: own front row +5 speed, +10 evasion | | Surge: own side +6 speed, +20 evasion |
  | Chaos | Wild Edge: own front row +35 crit | One permanent mutation attack | Wonder (above) |
  | Death | | Spectre with Death Grip (150) | Wraith with Finger of Death (200) |
  | Earth | Tremor: enemy front row +5% taken, -15 evasion, -2 speed | Stone Ward: own front row -25% taken | Earth Elemental with CLEAVE |
  | Enchantment | Keen Edge: own front row +20% damage | | Runeblades: own side +35% damage |
  | Entropy | Corrode: enemy front row +20% taken | Pit Beast | Wither: enemy side +20% taken, -10 accuracy |
  | Fire | Firebolt: fire 120 | Fireball: fire 100, splash | Fire Elemental with Firestorm (150, splash) |
  | Ice | Chill: enemy front row +5% taken, -15 evasion, -3 speed | Ice Elemental with Frost Lance (100, PIERCE) | Snowfall: cold 150, splash |
  | Law | Hold the Line: own front row -15% taken | Einherjar | Aegis: own side -20% taken |
  | Life | Mend: heal 68 | Healing Light: heal 80, SWEEP | Restoration: heal 130, SWEEP |
  | Metamagic | Ward grants allies −10% damage taken | Disjunction reduces enemy damage by 20% | Djinn |
  | Mind | Daze: enemy side -10 accuracy | | Confusion: enemy side -20 accuracy, -3 speed |
  | Nature | Thornlash: poison 120 | | Wrath of the Wild: poison 160, CLEAVE |
  | Shadow | Shadow Veil: own front row +15 evasion | | Mistform with STAB |
  | Spirit | | | Exaltation: own side +10% damage, +20 accuracy, +30 crit |
  | Sun | Flare: holy 120 | Sunburst: holy 100, VOLLEY | Aurealis with Solar Wrath (140, splash) |
  | Water | Wave: physical 70, PIERCE | Tidal Surge: physical 90, PIERCE | Water Elemental with Deluge (150, PIERCE) |

  (Power without a pattern: one target.) The map spells that only dealt damage are battle spells
  now: Fire II's Fireball (FFH2's summoned a missile), Air II's Maelstrom (FFH2's struck the units
  within 2 plots; the map's Wonder still may), Entropy III's Wither (a hex in battle), Mary's Contagion and the Empyrean's
  Crown of Brilliance. Snowfall and Ring of Flames, which also change the land, stay map spells
  (and are their casters' damage spells in a battle: Snowfall with its own power, Ring of Flames
  at 100 with a splash). The other map spells of the spheres (the summons, Haste, Wall of Stone,
  ...) stayed as they were; since 2026-12-08 the stack buffs are auras and the buffs a battle charm
  replaced are Wonder's only (docs/PORTING.md, "Spells without micromanagement"). The Arcane Barge, a ship, keeps a Fireball of its own
  (`SPELL_FIREBALL_BARGE`), the missile.
- BOMBARD: the backmost unit of each enemy lane; physical, `ENGAGEMENT_BOMBARD_MISS_PERCENT` (15)
  more miss; never crits.
- HEAL: the most hurt ally on the field (most HP missing; ties by lane, then row), itself
  included: `ENGAGEMENT_BASE_DAMAGE x` the healer's `heal_percent` (else `ENGAGEMENT_HEAL_PERCENT`,
  50) `x r`. No one hurt: the action is spent. A heal with the SWEEP pattern also heals every other
  hurt ally in its target's row for `ENGAGEMENT_SWEEP_PERCENT` of the heal (one log event each).
- **Attack patterns** (a row's `pattern`): the action's extra hits, with the target's hit (no miss
  or crit roll of their own, r drawn, withdrawal as any hit), never crit, at a percentage of a hit:
  VOLLEY (`ENGAGEMENT_VOLLEY_PERCENT`) the unit the kind would hit in each lane beside the target's
  (the backmost for a shot or spell; the front for a strike); PIERCE
  (`_PIERCE_`) every other unit in the target's lanes; SWEEP (`_SWEEP_`) every other unit in the
  target's row; CLEAVE (`_CLEAVE_`) the front unit of each lane beside the target's; TRAMPLE
  (`_TRAMPLE_`) the nearest unit behind the target in its lanes. A pattern takes the place of a
  collateral splash; a known spell's splash stays the spell's (a caster's bolt follows the row's
  pattern). The log marks the extra hits as splash hits.
- Splash: a unit with collateral damage (`iCollateralDamage > 0`: siege, Berserker, Fire
  Elemental, ...) splashes its damaging hits (not a miss) on the target's neighbours (beside it in
  its row, in front and behind in its lanes) for `ENGAGEMENT_SPLASH_PERCENT` (50) % of a hit on
  each, never taking one past its collateral limit (`iCollateralDamageLimit`). As the duel's
  collateral damage, that splash is times `100 +` the splasher's extra collateral damage (Barrage
  I-III's `iCollateralDamageChange`: +40, +60, +100) and times `100 -` the splashed unit's
  collateral damage protection (Drill III and IV's `iCollateralDamageProtection`: 20 each) percent;
  a unit with 100 or more protection is not splashed (and draws nothing). A known spell splashes
  the same 50% as the spell: no limit, no Barrage, no protection (a caster's bolt is not a spell's
  splash: a unit with collateral damage splashes it as collateral damage). Splash hits never crit.
  This replaces the round model's collateral step before the battle (Q4).
- Siege (combat limit below 100, attackers only): its hits never take a target below
  `(100 - limit)%` of its max HP, and such targets are not in its reach.
- Anti-flank: whatever a flanker can reach (with any of its actions), anti-flanking units
  in that reach are taken first.

**Order.** `ENGAGEMENT_ROUNDS` (1) round (3 until 2026-11-21, 2 until 2026-11-29, the owner's
decisions; the resolver loops over rounds); in it, after the
opening casts (round 0: the charms and hexes, then Contingency's casts and the innate damage
spells and heals, above), pass k (k from 1 to the most actions any unit
on the field has from its row at the round's start) lets every unit on the field with at least k
actions from its current row act once. Within a pass the faster act first, equal speeds by a coin
each mover draws at the pass's start (`0..65535`: the prototype's `2^20` does not fit the game's
CvRandom; equal coins keep fighter order). One unit acts at a time and each hit lands at once; a
unit killed, withdrawn or knocked to a row with fewer actions before its turn in a pass does not
act in it. The battle ends after its last pass, or at once when a side has no unit left on the
field.

**Targeting** (everyone, the player does not choose; `Formation::choose`):
1. A flanker's pool is the anti-flank units in its reach when there are any.
2. **Target preference** (`target_preference`): the units of its preferred unit combats in the
   pool, when there are any, wherever they stand (nearby first does not apply to them).
3. **Nearby first** (the owner's rule, 2026-10-31): of the pool, the units whose lanes are within
   one lane of the hitter's (`Formation::lane_distance`: the least over both units' lanes, a large
   unit's two; lanes are numbered the same on both sides) come first; only when none of those is
   in reach does it consider the rest. A charge where flanking works keeps going for its target
   wherever it is; heals are not affected; a splash's centre is chosen by this rule too.
4. A charge where flanking works takes the highest threat for its HP left; otherwise, if this hit's
   expected damage would kill some, the one with the highest A among them, else the one it hurts
   most for its HP left (expected / HP, by cross-multiplication). The expected damage is capped at
   what the hitter's combat limit lets it take, so a siege engine takes no kill. Ties by the higher
   A (the unit's A against nobody in particular), then lane, then row, never by list order.

**Hits.** Expected damage, centi-HP: `ENGAGEMENT_BASE_DAMAGE (40) x 100 x A / (A + Dv)` (an even
hit 20 HP; three kill a frontline unit of 60 HP); a SPELL's A and Dv are the caster's magic and the target's
magic defence, and its damage is times `100 -` the target's resistance to the spell's damage type
(none for the magic bolt). Then times the hit's percentages (a spell's power, the ground's, the
charge's bonus, the pair's type percentage: `100 +` the hitter's `damage_vs` against the
target's unit combat (and `damage_vs_large`, `damage_vs_guards`), times `100 -` the target's
`resist_vs` against the hitter's; the hitter's `pass_percent` for the pass; a splash's or pattern's) over one
division. A hit: `max(1, expected x r)`, r in
`ENGAGEMENT_DAMAGE_RAND_MIN..=MAX` (80..120) %. A physical action hits with the hitter's accuracy
less the target's evasion and the kind's (`ENGAGEMENT_SHOOT_MISS_PERCENT` 10, `_BOMBARD_` 15),
within 5..100, rolled before the crit and the damage. Strike, charge, stab and shoot crit with the
hitter's crit (at most 95), for `ENGAGEMENT_CRIT_DAMAGE_PERCENT` (150) % of the hit; a strike's or a
charge's crit knocks the target back a row when every cell behind it is free (it acts from that row
then). A physical hit (a pattern's and a splash's too) loses the target's armor, at least 1 centi-HP
getting through, unless the hitter has `armor_piercing`.

**Withdrawal** replaces a killing hit: a unit with a withdrawal chance (attackers: FfH's
`withdrawalProbability`; defenders: the defensive withdrawal) that a hit (a splash too) would kill
rolls it; on a success the hit does nothing and the unit leaves the battle alive. Never a city's
defenders (Q3; the resolver enforces it), and never from a hit of a unit with `pursuit`.

**Bodyguard** (the owner's design, 2027-01-01; `bodyguard` of a promotion: Guardsman, called Bodyguard on
screen). Once per battle, a unit with it takes a hit that would kill the ally behind it
(`Run::bodyguard`; `Hit::guarded` names the ally).
- *Any hit of an action*: a strike, a shot, a spell, a pattern's or a splash's extra hit. Not the damage that
  follows one (Ignition, Bramblehide, an explosion) **(default)**.
- *The damage* is worked out against the bodyguard (its defense, resistances, armor) with the hit's own roll
  and crit, and the hit's other effects (a knock-back, a pull, Frostbite) land on it. It can die of it.
- *Who*: the nearest ally behind it in its lane, an empty cell between them or not; another bodyguard too (the
  owner's decision), but not an illusion **(default)**. A large unit behind two bodyguards has the one with the
  most HP. No other bodyguard takes that hit for it **(default)**.
- *First* what the ally's own career stops (Death's Door, Juggernaut); then the bodyguard, before any
  withdrawal or Contingency is used **(default)**.

Why only behind it (the owner's choice, 2027-01-01): the first version took a hit for any ally, and five
Bodyguard Axemen lost 0.02 units a battle to five Axemen instead of 1.27, a hit spared for each of them. A cap of
one a side would have been an exception to remember; the place in the formation limits it by itself.

In the lab (`ffh battles`, 400 runs, open ground, one battle, 300 HP a side), a side's melee units without -> with
Bodyguard, averages a battle:

| Squad | Against | HP dealt | HP lost | Kills | Own losses |
|---|---|---|---|---|---|
| 3 Axemen, 2 Archers | the same | 139 -> 146 | 141 -> 141 | 2.03 -> 2.21 | 2.09 -> 1.80 |
| 2 Axemen, 3 Archers | the same | 139 -> 145 | 139 -> 139 | 2.24 -> 2.49 | 2.27 -> 1.82 |
| 3 Axemen, Archer, Adept | the same | 130 -> 131 | 130 -> 131 | 2.26 -> 2.29 | 2.25 -> 2.16 |
| 5 Axemen | 3 Axemen, 2 Archers | 118 -> 120 | 160 -> 161 | 1.47 -> 1.50 | 1.95 -> 1.75 |
| 5 Axemen | the same | 115 -> 115 | 115 -> 115 | 1.27 -> 1.27 | 1.27 -> 1.27 |

Without "once per battle" the numbers are the same within the noise.

- *Auto* stands units behind bodyguards: once the auto formation has placed a squad, its middle and rear rows'
  units change lanes, each in its row, where that guards more of them (those that are no bodyguards first, then the
  fewest moved; `behind_bodyguards`). The front row and everyone's row stay.
- *On screen* (`assets/app/bodyguard.js`; the owner's choice, 2027-01-01) each pair is tied by a shield: on every
  squad grid and on the battle plan's field. While a unit is picked up on the squad board, the cells where it would
  be guarded, or would guard someone, bear the shield too. The unit card says `Guards: ...` and `Guarded by: ...`.
  In the battle a hit taken for an ally has the shield beside its number.

**Explosions** (`death_burst` of a unit type, HP; the Pyre Zombie and the Azer, 4). A unit with one that
is killed in the battle deals that much fire damage to every enemy on the field in the front row, less
its fire resistance, right after the action that killed it (`Run::finish_bursts`, `Note::Burst`). It
never misses, and draws nothing unless it would kill a unit with a withdrawal chance. An enemy that
falls to it and explodes too does so next. A unit that withdraws does not explode.

**Careers** (2026-12-20; the tables of abilities, growth and specialties are in docs/PROMOTIONS.md).
A veteran's primary promotion (a martial archetype, or a caster's first sphere) changes the rules
above for that unit; `engagement/training.rs` prepares it and `ffh-battle/src/training.rs` resolves
it, in battles and forecasts alike:
- *Reach.* A Witch Hunter reaches arcane units in any row and goes for them first, then for its
  type's own `target_preference` in its normal reach; a Marksman
  reaches any row and ignores evasion; an Abductor goes for enemies behind the front until it has pulled one, and
  only a mounted one can be intercepted by anti-flank units. A Harpoonist prefers the movable enemies
  behind the front in its reach, and a Water caster those in the rear, until its pull. A Mauler's Bombards hit the front unit of a
  lane until its shove has landed. A Breacher's strikes and charges are CLEAVE when it attacks a
  city; a siege engine keeps its collateral splash.
- *Displacement*, besides a crit's knock-back. The first direct hit of a Harpoonist or an Abductor on
  an enemy behind the front row, or of a Water caster on a rear enemy, pulls it to the front of its lane, and a Mauler's first shoves its
  target to the rear, once a battle each. A unit of the same size in the way swaps rows with it. A
  Bulwark or an Earth caster is never displaced, by a crit either. A Harpoonist's catch takes 10% more
  damage for the battle; an Abductor's skips its next action, and that hit deals 40% less.
- *Defence.* A Juggernaut loses at most 30 HP to a hit; a Bulwark takes 3 HP off each
  physical hit on an ally behind it in its lane, as armor does; a Life caster survives its first
  lethal damage at 1 HP and cannot die for the rest of that pass; a Law caster takes no crits; a
  Duelist has 12 more evasion against strikes, charges and stabs and makes the first of them pass two
  accuracy rolls; a Mind caster makes the
  first attack on it miss, a spell too, with no roll.
- *Order.* An Air caster has +6 speed in the first pass; an Ice caster's hits take 4 speed and 15
  accuracy from each enemy struck, once each.
- *Aim.* A Skirmisher's hits take 35 accuracy from each enemy struck, once each.
- *A second attack.* A Reaper's first kill in the passes gives it one more action at once, a strike if
  it charges.
- *Damage after the hit.* A Fire caster's direct hits burn for another 25% at the end of the pass; a
  Nature caster returns poison damage to whoever hits it.
- A Chaos caster's spells can crit.
- A specialty (the secondary promotion) is a term of the pair's percentage under "Hits". Those that
  read the ground or a city do not count in a sally.

**The ground** (the defended plot's, `Game::engage_ground`; the owner's decision of 2026-11-21
replaced frontage's slots with each ground's own lines; `formation::Ground::rules` lists those that
apply, several multiply):

| Ground | What it does |
|---|---|
| A city | the attacker's SHOOT deals `ENGAGEMENT_CITY_ATTACKER_SHOT_PERCENT` (50) %; no flanking |
| A forest or jungle (`engagement_forest`: Forest, New Forest, Ancient Forest, Jungle) | SHOOT and BOMBARD deal `ENGAGEMENT_FOREST_RANGED_PERCENT` (50) % on both sides; STAB deals `ENGAGEMENT_FOREST_STAB_PERCENT` (150) %; large units deal `ENGAGEMENT_ROUGH_LARGE_PERCENT` (75) %; no flanking |
| Hills | every attacker hit (spells too) deals `ENGAGEMENT_HILLS_ATTACKER_PERCENT` (75) %, the defender's SHOOT and BOMBARD `ENGAGEMENT_HILLS_DEFENDER_RANGED_PERCENT` (125) %; the attacker's charges get no charge bonus (uphill) |
| Open ground (a flat plot of an `engagement_open` terrain without a forest or jungle: Grass, Plains, Desert, Tundra, Snow, Burning Sands, Fields of Perdition) | large units deal `ENGAGEMENT_OPEN_LARGE_PERCENT` (120) % |
| A marsh (`engagement_mire`) | no flanking; large units deal 75 % |
| Across a river (the attacker crosses one) | the attacker's units that do not cross rivers freely (`bRiver`) act at their speed less `ENGAGEMENT_WADING_SPEED_PENALTY` (6), never below 0, the whole battle (wading; the owner's rule, 2026-11-29: they dealt `ENGAGEMENT_WADING_PERCENT` (50) % in round 1 before) |
| The Trench (card, docs/CARDS.md) | the attacker's hits deal its `engagement_attacker_first_round_percent` (80) % the whole battle (60 % in round 1 until 2026-11-29) |

Where flanking works a charge reaches anyone and deals `100 + ENGAGEMENT_CHARGE_BONUS` % (not the
attacker's on hills). Each rule's reach (`GroundRule::reach`: side, action kinds, whether it holds in
round 1 only (in a one-round battle, the whole battle), and which units: all, large, or those
without `bRiver`) is served to the screens with it; wading changes speed, not damage (the log's
`{kind: "Wading", speed, pct: null, side: 0, units: "not_river", first_round: false}`, `speed` the
penalty as a negative number; a report saved before 2026-11-29 keeps the old `{pct, first_round:
true}`).

**The cards' battle effects** (docs/CARDS.md, section 2, "New data keys"; the set-up's
`engagement/arms.rs`, the resolver's `ffh-battle/src/arms_cards.rs`). Since 2026-12-18 a card is a True
Wonder held by a barbarian stronghold, no longer a Great Person's; the Moat, the Thunderhead Tower,
the Last Stand Hymn, the Unconquered City, the Trench, the Templar and the Free City Charter keep
their data and rules but are never placed in a game (docs/EXILED_CARDS.md). A defended city's
buildings strike
the attacker's rear row before the battle (`pre_battle_damage`), hold its melee in the first pass
of the first battle there each turn (`hold_melee_passes`, a `Held` note), give the defenders a last
stand (`last_stand_damage`) or more damage while the city has never changed hands
(`never_lost_damage`), change its guards (`guard_unit`, `guard_ranged_resist`: docs/SIEGES.md); an
improvement slows the attacker's hits for the battle (`engagement_attacker_first_round_percent`, the
Trench); a unit acts otherwise in the battle's first pass (`engage_first_pass`); promotions give the
first STRIKE or CHARGE of each round a pattern (`first_melee_pattern`), a heal of the ally behind
after the first pass when the battle goes on (`heal_behind`, an event with pass 0) or an attack of a
damage type (`attack_damage_type`). Each of these was tied to round 1 or to a round's end until
2026-11-29 (above, "One round, half the HP"). None of them draws a random number.
The battle kit of a unit type or promotion (`ffh_data::BattleKit`; `engagement/more_cards.rs`,
`ffh-battle/src/more_cards.rs`): a shield bearer in the front row takes the SHOOT, BOMBARD and SPELL
aimed down its lanes at less damage (`battle_shield`); drums keep fear off their side and quicken it in the first pass (`battle_drums`);
a charge reaches anywhere, whatever the ground (`charge_anywhere`); a unit immune to spell damage
(expected 0: casters aim elsewhere), charms or hexes (`battle_immune`); and more defence for the
defenders of its plot (`battle_defender_defense`, the Bastion's 50: the same term and place as an
improvement's `engagement_defense`, the larger of the two, not the sum **(default)**). None of
them draws a random number either. (Until 2026-11-30 arrows took a city's Sentinels first
(`shots_at_walls`) and units and improvements put Sentinels on the field for the defender
(`battle_sentinels`); both went with the Sentinels: docs/SIEGES.md.)

**Large units** (`bLarge` in `units.jsonc`): the spec's Hill Giant, War Elephant and Elephant,
the dragons (Abashi, Acheron, Drifa, Eurabatres), every golem (Bone, Clockwork, Flesh, Iron,
Mithril, Mud, Nullstone, Wood) and the Treant, and of that size class the giant heroes Gurid,
Margalard and Wilboman (a frost giant), Barnaxus (a golem), the War Machine, the Earth Elemental (a
golem of rock) and the War Tortoise; the angels Basium, Herald, Ophanim, Repentant Angel, Seraph
and Sphener (2026-11-27), and Hyborem and the Pit Beast (2026-12-08). The Balor and the great
beasts (the Giant Spider, the Manticore) stay one cell.

## Ambush

`crates/ffh-core/src/engagement/ambush.rs` (2026-12-23, after the owner's idea of a scrambled enemy
squad; since 2026-12-24 two units swap instead of the whole squad, and not in cities).

- When a squad with an **ambusher** (a unit with a promotion that has `ambush`: `PROMOTION_AMBUSH`)
  attacks a plot without a city, two random units of the defending squad swap places before the
  battle, whatever their rows; a large unit swaps only with another. One ambusher is enough for its
  squad. It does nothing when its squad defends.
- An attack on a city is never an ambush, whoever defends it. The real fight draws on the game's RNG;
  the forecast swaps anew in each of its runs, so its numbers average over the swaps.
- **Who has it**: the Nightwatch, the Shadow (with the Courtesan and the Dwarven Shadow), the Shadowrider and Alazkan. Every unit of a player ambushes for
  `VEIL_OF_NIGHT_TURNS` (3) turns after its Veil of Night (`Player::ambush_until`), and in its own
  lands with Nox Noctis (`ambush_in_own_lands`).
- Auto-sort gives a squad without an ambusher one from a squad with several, for a unit of the same
  kind and places.
- The battle log opens with it (`LogEvent::Ambush`): the two that swap, and what the ambush is by: the
  squad's first ambusher in formation order (the front row first), else Veil of Night, else Nox Noctis
  **(default)**. A fighter's `place` in the log is the one before the swap, where the plan showed it.
- The replay plays it before round 1 (`battle_ambush.js`): the ambusher is lit under a banner that
  names it, the two are marked, and they cross to each other's places.
- The preview's `ambush` holds the keyword's reminders when the plan is an ambush, else null.

**Measured** (`ffh battles`, 600 battles a line, 2026-12-24): wins in the open, in percent, averaged
over three enemy squads of the same tier (Phalanxes with Crossbowmen or Archmages, Knights with
Arquebuses; for the Nightwatch, Champion squads). "Scramble" dealt every defender to a random cell.

| Attacker | No Ambush | Swap | Scramble |
|---|---|---|---|
| 3 Phalanx, 2 Crossbowmen | 64 | | |
| 3 Phalanx, 1 Shadow, 1 Crossbowman | 76 | 88 | 97 |
| 3 Phalanx, 2 Shadows | 86 | 92 | 99 |
| the same with 1 Shadow of one stab | | 81 | |
| the same with 2 Shadows of one stab | | 73 | |
| 3 Phalanx, 1 Shadowrider, 1 Crossbowman | 31 | 50 | |
| 3 Champions, 2 Longbowmen | 43 | | |
| 3 Champions, 1 Nightwatch, 1 Longbowman | 36 | 54 | |

The Shadow and its variants lost Marksman and their second stab on these numbers: attack from 96 down
to 56 moved its squad by 2 points, the second stab by 7. A swap always across two rows was nearly as
strong as the scramble (96). The Nightwatch has Ambush since 2026-12-24: with it a
squad with one attacks better than with a second Longbowman (54 against 43) and worse than with an
Assassin (63), all for 120 hammers, and defends worse than with either.

The two may be alike (two Champions of the front row), and then the swap changes nothing: in a squad of
three Champions and two others, 3 to 4 pairs of 10. Ruling those out was measured on the same lines
and not done **(default)**:

| Attacker | Any two | Of two types |
|---|---|---|
| 1 Shadow | 81 | 91 |
| 2 Shadows | 73 | 85 |
| 1 Shadowrider | 50 | 64 |
| 1 Nightwatch | 54 | 62 |

"In two rows" gives the same within 2 points. With it, one Shadow's attack from 96 down to 56 still
leaves 89.

## Crazed units

In battle, each attack action of a Crazed unit has a `battle_wild_percent` (20%) chance to be **wild**:
it hits the nearest unit of its own squad (lanes and rows away, a tie at random **(default)**) in
place of its target. It holds attacking and defending, for every Crazed unit **(default)**.
FFH2's rule (each turn a small chance to become Enraged, acting on its own) is gone for them.

## Summons

A bound creature occupies a squad place. Each attack by the caster commands every
surviving bound creature once. The creatures have no separate turns or opening strikes.
The caster resumes ordinary attacks after the last creature falls. If the caster falls,
its creatures can still be hit but receive no more orders. A heal or illusion that consumes
a caster action leaves no attack to command with. A Chaos II mutation is the wizard's own
extra attack. See [Promotions and veterancy](PROMOTIONS.md) for growth and passives.

The squad rules are in `engagement/summons.rs` and the command resolver is in
`ffh-battle/src/training.rs`. Integration tests live in
`crates/ffh-core/tests/engagement_summons.rs`.

- **The spells.** A battle summon (`SpellInfo::battle_summon`, derived at load) is a spell that
  creates a temporary land unit with a stat sheet and strength that is not a missile: Summon Air,
  Earth, Fire, Ice and Water Elemental, Aurealis, Balor, Djinn, Einherjar, Mistform, Pit Beast,
  Sand Lion, Spectre and Wraith, Create Puppet and Loki's. It is never cast on the map
  (`unit_can_cast` refuses it): it is bound (below). Lasting summons (Raise Skeleton, Summon Tiger and Treant, Graft
  Flesh, the Kraken), the missiles (Breathe Fire, the Barge's Fireball), the Floating Eye and Sever
  stay map spells.
- **The bound summon** (the owner's decision, 2026-12-08: a caster uses exactly one summon,
  alongside its automatic battle spells; `Game::unit_bound_summon`): a caster's summon is bound to
  it. Its owner picks it on the unit panel (Bind: one button per summon the caster knows,
  `Command::BindSummon`, `Game::player_bind_summon`), else the caster uses its strongest; Release
  leaves it with none until one is bound again. Binding takes no move or cast (`Unit::bound_summon`,
  `Unit::summon_released`; a bound summon the caster no longer knows falls back to its strongest).
  An upgraded caster, or one that changes hands, keeps what was bound, released, or lost.
  It is never a unit of the map: it takes no orders, costs no upkeep and cannot be attacked apart
  from its caster, and it is drawn standing with its caster in the cells its battles call it into
  (`Game::squad_summon_cells`; the view's `summon_figures`, glowing on the HD-2D map; the squad
  board's dashed tokens; the unit panel's "summon:" badge, the `KEYWORD_BOUND_SUMMON` reminder). It
  starts every battle at full health; one that falls (`Game::engage_summons_fell`) is lost until
  its owner's next turn (`Unit::summon_lost`, cleared by `Game::player_restore_summons` with the
  auras), its places still kept.
- **Who calls one** (`Game::unit_battle_summons`): every committed unit, on either side, that knows
  a battle summon (its promotion, unit, unit class, unit combat and religion prerequisites as for
  battle spells, the spell's civilization and its Python requirement: the Sand Lion's desert)
  calls its bound summon (by default its strongest: `GameData::battle_summons`: the summoned type's
  attack plus defence plus its typed attack points, then its HP, then the lower id), unless it is lost.
  `Game::unit_command_count` allows one body normally and two with the Summoner trait, Twincast
  (which nothing grants today) or both. A summon calls none.
- **How many and where** (`Game::engage_summon_calls`, at the set-up, after both formations): summons
  stand in the squad's places like any unit (the owner's decision, 2026-12-08; until then a side
  called up to `ENGAGEMENT_SUMMON_EXTRA_SLOTS`, 2, beyond its squad). A side calls summons into the
  places its committed units leave (its squad's places, `Slots::max`, less theirs; a large summon,
  the Earth Elemental or the Pit Beast, takes 2), the strongest summons first, then the caster's place in the
  engagement's order; each in a free cell of its side's 3 x 3 grid, in the rows of its rank order,
  the lanes nearest its caster's first. One with no free place or cell is not called. No RNG; the
  defender's are planned on its auto formation.
- **A squad keeps its summons' places** (`Game::unit_squad_place_cost`, `Game::unit_summon_places`):
  wherever a squad's places are counted (the squad layout's arrival and kept units, auto-sort's
  bins, a commissioned army's deal, a hand move or swap, the client's move check, and the auto
  formation's selection through `Candidate::reserve`), a caster takes its own places plus its
  summons', at most the squad's places (a caster always fits alone). So a caster with one summon
  takes 2 of a squad's 5 places, a Summoner's caster 3. The grid's cells are the units' own; upkeep,
  muster and commissions count units only.
- **The units** (`Game::engage_call_summons`): each summon is a real unit made on its caster's plot
  as the spell made it on the map (`Game::unit_init_summon`: its summoner, a duration, the caster's
  summon perks or, for Create Puppet, its non-career promotions, the spell's promotion), marked
  `Unit::battle_summon` (no attacker pool or defence picks it). It arrives without a move's effects
  on the plot (`Game::calling_summons`): it captures no city or unit, pushes no unit out and pops no
  goody, even where its caster stands among enemies it coexists with (a hidden, invisible Giant
  Spider in an enemy city: its Baby Spider took the city once). It is committed like any unit: the
  morale check, the opening's defensive strikes, its own stats and rows. Its caster sets
  the number and timing of commands. It shares no battle XP.
- **After the battle** (`apply.rs`, after the per-kill and per-engagement steps): the summons that
  did not fall leave the game (`Game::engage_dismiss_summons`, telemetry cause `dismissed`); the
  fallen die as victims (a Water Elemental without splitting in two, `post_combat_split`). Then the
  result: a plot whose last defenders were summons falls.
- **A unit created on a kill** (`UnitCreateFromCombat`: the Air Elemental's Lightning Elemental,
  Ars's Wraith, the werewolves', the Wolf Pack's Wolf, the Giant Spider's Baby Spider) fights on in
  the battle. Its creator brings up to two such units (no more than the enemy's committed units),
  made at the set-up as `combatWon` makes them (with the creator's duration), each
  in a free cell near it, off the field (`Fighter::spawner`; they sit out the morale check and the
  opening). When the creator kills a unit that can create one (alive, capturable, no equipment:
  `Fighter::fodder`) it rolls its chance in the battle (`Engagement create`, `0..100` at most the
  chance); on a success its first waiting unit whose cell is free enters there with the action's
  event (`entered`) and fights from the next pass. A success with none left is made after the battle
  without a roll, as before; a failed roll makes none. After the battle a unit that entered stays
  on the map when a unit of the map created it, and leaves with its creator when a summon did; the
  ones that never entered leave and count nowhere (not committed, not sat out).
- **The preview** makes the summons (and the units a kill may create) for the battle in a copy of
  the game (a save and load, only when the battle calls one), so its forecast is the real fight's
  set-up; the plan lists them apart (`EngagePreview::summons`, the view's `summons`: no unit of the
  game yet), not in `forecast.per`. The battle log marks them (`LogFighter::summoner`, `on_kill`;
  the client's `summoner`, `on_kill`). A human attacker's frozen plan is made before the real
  summons, so it names the same units.
- **The AI** uses them without deciding anything: its casters' summons appear in their battles. Its
  attacks are decided on the rules' battle forecast (ffh-ai `forecast.rs`, switch `FORECAST`;
  docs/AI.md, "On the forecast"), whose battle plans make the summons as the preview does; the
  barbarians' are decided on the duel's odds (`combat_sim.rs`), which count no summon. The map
  summon logic (`casting.rs`, `magic.rs`) still runs for Wonder's creatures, Hall of Mirrors and the
  lasting summons. Extension I and II, whose only effect was summons' moves on the map, are gone.

## A and Dv per hit

`Game::engage_hit` (stats.rs; G1, Q1, Q2, Q9): the hitter's A and the target's Dv are its base (its
sheet's attack or defence plus its own points, x10, plus its typed strength scaled by the opponent's
resistance) under one summed percentage modifier: its own percentage (`Unit::stat_pct`) and the
duel's terms. Magic and magic defence take only the unit's own points and percentage
(docs/UNIT_STATS.md). Revision 4
changed two rows of the term table (stats.rs's module comment): **the defended plot's own defence
no longer adds to Dv** (its terrain or feature cover, hills, a fort's improvement defence, the
city's building and culture defence, FfH's range defence: the duel's `plot_defense_modifier`) and
**`CITY_BARBARIAN_DEFENSE_MODIFIER` is gone** (a defended-plot term). The ground's rules above
replace them. What stays on the defending side are the unit's own terms: its
fortification, its city defence in a city (`iCityDefense`, promotions), its hills defence on hills,
its feature (else terrain) defence. Everything else is as before: the promotions' own percentages,
Homeland, Stigmata, the bonuses against the opponent (unit combat, class, promotions, domain,
animals), the handicap's on the target, the attacker's city, hills, feature and terrain attack and
the amphibious term. A river crossed is no term: it costs speed ("The ground"). **The place bonuses
count on both sides** (the owner's
rule, 2026-11-05): the defender's own terms above are on its A as well as its Dv, and the
attacker's city, hills, feature and terrain attack on its Dv as well as its A, since both sides hit
in a formation battle (G1 had put each on one side, as in the duel). The amphibious penalty stays
on the attacker's A only. A unit's A against nobody in particular
(`Game::engage_a_alone`) is a fighter's "most dangerous", its ties and the auto formation's
strength. A missile's strike (below) keeps both rows: against it the plot's own defence and the
city's barbarian defence still count in Dv (`HitCtx::cover`), as before revision 4.

## Where the units stand

`arrange.rs`. A `Place { unit, lane, row }` puts a unit in its side's grid (a large unit's first
lane).

**The auto formation** (`Game::engage_auto_formation`, over `formation::auto_arrange`, the
prototype's `autoArrange`): one unit of each kind first (what it does from the row it prefers:
`formation::kind_pick_order`), in the order anti-flanking strikers, strikers, shooters, chargers,
casters, healers, bombards, stabbers (the old roles' order: Screen, Frontline, Archer, Flanker,
Arcane, Divine, Siege, Assassin), then the rest in that order; within a kind the healthy units first (not below `ENGAGEMENT_AUTO_MIN_HP_PERCENT`), then the strongest (its
A on its side against nobody in particular, with its promotions; a large unit's counts double), then
the lower unit id; while the slots last (a large unit needs 2). Then the large units are placed
first, each unit in the first row
of its rank order (`engage_row_order`) with room, the lanes nearest the centre first (then the
lower); while another large unit is still to place, a large unit does not split a pair of free
cells (it starts after an even run of free cells on its left). Deterministic, no RNG, the same for
humans and the AI. Heroes and veterans are not held back. It arranges every Auto squad (as a
defender of the squad's plot), auto-sort's squads, a forced attack (Taunt) and units that stand in
no squad (above, "Squads"); a battle otherwise fights each side's squad in its cells. Battle tactics
(docs/TACTICS.md) are retired (2026-11-21): squads do their work.

## Which attacks are engagements

`Game::engage_applies(u, to)` (`state.rs`): the attacker is a land unit (one carried on a
transport counts: an amphibious attack) and `to` is land. The rule is applied at each entry:

- `group_attack_force(g, x, y, flags, squad)`, the one entry for every order of a group into an
  enemy plot (the human `move` and `engage` commands, AI and barbarian missions, the C++ AI
  benchmark). A move enters through `group_attack(g, x, y, flags)` and follows the selection
  rule above for a human under Military State. Today's preamble (the path
  step for `MOVE_THROUGH_ENEMY`, the AI's pre-attack spells and bombard-first), then for an
  engagement: no candidate defender there means today's attack (it captures non-combatants, if
  any); Alertness for a human order without a squad; the AI's war declaration as today; the
  `doCombat` hook; then one engagement launched by the group, or for a group of missiles one
  missile strike per missile. `squad`: the attacker's squad that fights (checked), `None` its
  strongest ("Squads"); a call parameter, never saved. Each order into an enemy plot is one
  engagement; a follow-up is a new order. The AI attacks through it with no squad (its strongest
  fights) and decides its attacks on the rules' battle forecast (above, "Summons": "The AI").
- `unit_attack(u, to)` (Taunt, the Shrine of Camulos, Gift of Kylorin): a one-unit engagement,
  forced (whatever the unit's moves and attacks this turn, as today's `attack`), in the auto
  formation, or a missile's strike; with only non-combatants there, today's attack.
- A city's **sally** against raiders (docs/RAIDS.md, section 5.1; `Game::engage_as` with a
  `SallyForce`): a squad of the city's sally force (never its guards) attacks from the city's plot a plot of its countryside, next to
  it or not, whatever its units' moves and attacks, and pays neither; nobody advances; the battle
  is fought in the fields (`HitCtx::sally`: open ground and no other ground rule, no river
  crossing, and no unit counts its fortification, city, hills, feature or
  terrain terms or the landing penalty).

## The engagement

`Game::engage` (`engage.rs`), in this order:

1. **Set-up.** Each side's slots and lanes. The attacker's pool: every unit of the player on the
   attacking plot that can attack the plot (`engage_attackers`: across its armies, garrison,
   heroes and other units in neither); its formation: the order's squad, else the strongest (above,
   "Squads"). The defender's candidates: every unit on the plot that can defend, is an enemy
   and is not invisible to the attacker (`engage_defenders`), less the guards that desert
   (docs/SIEGES.md, "Deserters");
   its formation: the defending squad (`Game::engage_def_plan`; a guard squad only when no other
   can fight), in its cells. After the battle both squads count it (`Game::squad_note_battle`). An empty formation or no defender is a refusal, and nothing has
   changed. The committed units in the engagement's order (the attacker's by lane, then row; then
   the defender's), each a resolver `Fighter` (`Game::engage_fighter`), and the pair table of A and
   Dv (`engage_hit`, which nothing before the battle changes). Phase 7's pre-battle hook reads the
   set-up.
2. **Morale** (Q8, "Im afeared!"): a committed Fear defender makes each committed attacker not
   immune roll today's check; one that fails sits out (its attack spent, its cell empty: it never
   acts). Then a Fear attacker that did not sit out does the same to the committed defenders,
   which stay on the plot but do not fight.
3. **Opening.** Defensive strikes (Q5): for each committed attacker that did not sit out, every unit
   on the plot with a strike chance, at war and not used up, committed or in reserve, rolls; the
   best success strikes with today's damage, never past 95%, and is used up unless it has Blitz.
   It never kills. (The round model's collateral step is gone: splash, above.) Then phase 7's
   opening hook, on the set-up with its HP after the strikes.
4. **The battle**: the committed units that did not sit out, with their HP after the opening, on
   the formation resolver (`formation::resolve`) on the game's sync RNG.
5. **After the battle** (`apply.rs`, G2): damage written back; battle
   XP before any per-kill effect (each kill's XP shared equally by the killing side's units that
   fought and live, in hundredths, a city guard neither giving nor sharing any: docs/SIEGES.md, "XP"; withdrawals get the withdrawal XP); per kill in kill order the war weariness, war success and the
   barbarian counter, then `combatWon`'s per-kill part (capture, enslavement, gold, created units,
   the promotion from combat, the heal on a kill, the Python callbacks; a conversion rolled per kill
   and applied once after the killer's last kill); per engagement the promotions removed by combat,
   the combat-apply promotions and poison; the victims die (immortals are reborn); medics heal once
   a turn per unit (Q12), then phase 7's post-battle hook; withdrawn defenders flee (outside a
   city); defenders that lost outside a city are pushed back (step 6); every committed attacker has made its attack (one a turn, Blitz one more, counting
   engagements, bombards and missile strikes) and pays the attack's moves unless it moves in (a
   sallying squad pays neither: docs/RAIDS.md).
6. **The result** (spec 1.7; the owner's rules, 2026-11-21). **Who lost** (`engage_verdict` on
   each side's `Setup::tally`), by the first rule that tells the sides apart:
   1. a side all of whose units that fought fell loses (both: the next rule);
   2. the side with more units fallen loses;
   3. the side that lost more HP loses: each unit's HP when the engagement began (before the
      opening) less its HP at the end, a fallen unit's all of it and a withdrawn one's all it had
      left (its withdrawal took the place of a killing hit), heals in the battle taken back.

   None of them: no loser (`DecidedBy::Even`). The units that fought are the committed ones that did not
   sit out (a unit a kill could have created that none did never fought); a withdrawn unit did
   not fall. A city's guards are units and count in every rule like any other. The report keeps each side's HP lost,
   the loser and the rule (`Outcome::hp_lost`, `loser`, `decided_by`; the screens show
   `BattleReport::verdict_calc`, the three rules with each side's numbers). **Push-back** (`apply.rs`, step 7b): when the defenders lost outside a
   city, every defender's unit left on the plot (the line's survivors, those that sat out, the
   reserve; units invisible to the attacker are not met and stay) is pushed back to a plot next
   to it: of those every unit of its group could withdraw to (not a foreign city, its domain, one
   it can move into, its area), not the attacker's plot, the farthest from it, then the first in
   scan order; a group goes together with its members on the plot that do not defend; a group
   with no plot for all goes unit by unit; a unit with nowhere to go stays (`Outcome::pushed`
   counts those pushed, the log's `PushBack` events say where). In a city nobody is pushed back.
   **The plot falls only when the defenders lost and none of them is left on it** (in the line or
   in reserve, or among those that sat out, a city's guards included:
   docs/SIEGES.md): then the launching group moves in (a city is captured as today), and only it;
   the non-combatants left on the plot are captured as today. Otherwise nobody moves: the
   attackers stay on their plot and every survivor keeps its damage, even when the battle emptied
   the plot and the attackers lost (another attack walks in). Withdrawn attackers stay with
   their army. The result (`report::EngageResult`): `Taken` (the plot fell), `Cleared` (the
   defender's line is gone but the plot did not fall: defenders are left, or the attackers did
   not win), `Repulsed` (the attacker's line is gone), `Held` (both lines stand after the last
   pass). No Fear rout. The armies of everyone involved are settled.
7. **The report** (`report.rs`): every engagement's summary (sides with their real and shown
   owners, slots, lanes, the slots used, committed, sat out, fallen by type, escaped, standing; the
   result, the rounds, whether the plot was taken and the city captured, the defenders left) is
   kept for the current and previous turn and the last `ENGAGEMENT_REPORTS_KEPT`; a battle a human
   could see also gets its full battle log (below). A game-log message to each side's players names
   the report.

It never sets the duel's combat state (`combat_unit`, the attack plot, combat timers), and nothing
outlives the call. Every loop is bounded (`ENGAGEMENT_ROUNDS` rounds, passes by the most actions, finite lists),
so every engagement ends; a turn holds at most `1 + Blitz` engagements per unit in a pool, since
each spends an attack of every committed unit, besides an assault's further battles against one
city (at most `ENGAGEMENT_ASSAULT_BATTLES` a turn in all: "Pressing on at a city").

**Missiles** (Q11): a missile (the dragons' Meteor; the Fireball missile, which only the Wonder
spell summons since Fire II's Fireball became a battle spell) ordered into an enemy plot strikes instead:
`formation::missile_hit` on the defender's auto formation (a strike's reach and choice from outside
the field: no nearby first, no miss, no crit, no splash, no withdrawal; r drawn; never past the
missile's combat limit), then its collateral (today's formula); it dies, with the kill if it killed
(counted as an engagement's kill is). It strikes at the share of its target's HP it took before
formation battles (spec 1.9: missiles unchanged): `ENGAGEMENT_MISSILE_PERCENT` (25) of a hit
(`Formation::missile_expected`: `ENGAGEMENT_BASE_DAMAGE` was doubled to 40 for the battles, so 50%
was the round model's 20; since 2026-11-29 the HP is halved and the percent with it), the defended
plot's own defence in its target's Dv
(`HitCtx::missile`), and none of the ground's rules (it does not fight on the field). Its target's
choice reads that hit.

**RNG**, in this order and nowhere else: an ambush's swap, one draw ("Ambush"), as the
battle begins; the morale rolls ("Im afeared!", attackers then
defenders); per committed attacker that did not sit out its defensive strike's roll and damage
("Defensive Strike"); then the resolver's (`ffh-battle/src/lib.rs`'s module comment): per battle, each
fighter with chance first strikes in fighter order ("Engagement first strikes", `0..=chance`); per
pass each mover's coin in fighter order ("Engagement order"); per action a Wonder's outcome
("Engagement wonder"), a Crazed unit's attack its wild roll ("Engagement wild") and, when it goes wild
and several of its side are equally near, whom it hits ("Engagement wild target"), a physical one's miss ("Engagement miss"), if it lands the crit roll of strike, charge, stab and shoot ("Engagement
crit"), r ("Engagement hit"), the target's withdrawal if the hit would kill it ("Engagement
withdraw"), before the miss the extra accuracy roll of the first melee attack on a Duelist
("Duelist dodge"), a creator's roll on a kill ("Engagement create", "Summons" above), then each
splashed neighbour's r and withdrawal in (lane, row) order (not one at its
floor or fully protected from collateral damage); a heal's r
("Engagement heal"); a Chaos II mutation's attack ("Mutation miss" in place of "Engagement miss", and
"Warped flesh target" and "Warped flesh power" for that mutation); an action with no target, a heal
with no one hurt and Mirror Image's dodge draw nothing; then the
post-battle steps' (combat-apply, poison, the per-kill effects' own rolls, the flight's plot).

**The resolver's API** (`engagement::formation`, pure: nothing of `Game`): `Formation::new(params,
ground, lanes, fighters, pair)` (each `Fighter`'s side, tag, lane, row, large, max HP and HP, its
speed, first strikes and chance first strikes, actions per row, A against nobody, accuracy, evasion, crit,
anti-flank, flanker, withdrawal chance, combat limit, collateral limit, extra and protection,
spell), `Formation::validate`
(inside the grid, one unit a cell), `Params` (from the defines: `formation::params_from_defines`), `Ground` and `Ground::rules`;
`resolve(&formation, rng)` / `resolve_quiet` give an `Outcome`: each fighter's `End` (HP, final row,
speed, the first strikes it rolled, its fate: standing, fell by whom in which round, withdrew in
which round; damage dealt, taken, healed), the kills in order, the damage matrix (`dealt(h, t)`,
battle XP's shares), the rounds begun, which sides were cleared, and the events (`Event`: round,
pass, actor, kind as fought, spell, target, hits `{target, dmg, expected, r, crit, miss, killed,
withdrew, splash}`, heal, knock-back, note). `auto_arrange(candidates, lanes, slots, ordinary)` is
the auto formation; `missile_hit(formation, h, rng)` a missile's hit (`missile_expected` its
expected damage).

## The battle log

Written through an optional sink (`sink.rs`) only for a battle a human could see (a human fights on
either side, or a human team sees the plot), `report::BattleLog`:
- the slots and lanes per side, the ground (city, forest or jungle, hills) and its rules that
  apply, and whether each side's formation was ordered;
- the fighters (`LogFighter`): the committed units first in the engagement's order (sat-out ones in
  their place), then the reserves on both plots (no cell): the unit, its name, unit type, owner and
  shown owner, side, cell `(lane, row)`, large, level, XP, hero, max HP, HP before the opening
  and when the battle began, its speed in the battle, first strikes, their chance and what it
  rolled, actions per row, the spell it casts, accuracy, evasion, crit, anti-flank, flanker, withdrawal
  chance, combat limit, collateral limit, defensive strike, immunities, Fear, A and Dv with their
  parts, its fate (standing, fell by whom in which round, withdrew in which round, sat out) and the
  damage it dealt, took and healed;
- the events in resolution order (`LogEvent`): the stages (pre-battle, morale, opening, battle,
  post), the morale rolls and the units that sat out, the defensive strikes, every action of the
  battle (`Action`: the resolver's `Event` with fighters as log indices and a spell as its
  `SpellType` index: `{round, pass, actor, kind, spell, target, hits: [{target, dmg, expected, r,
  crit, miss, killed, withdrew, splash}], heal, knocked: {unit, from, to}, note}`), the end (the
  rounds and which lines are gone), then the post-battle steps (XP with its sources, kill effects,
  heals, flight, the move in);
- the A and Dv of every pair that hit, with the pair-only terms;
- the plan the attacker saw, for a human attacker (`FrozenForecast`: the preview recomputed with the
  same seed: the chances the defender's line is wiped out, the plot falls, the attacker's line is
  wiped out, the attacker wins, the units lost per side, each fighter's chance to fall and to escape).

The view (`ffh-play`'s `view/battles.rs`) shapes it as JSON for the battle screens (the contract is
`crates/ffh-play/assets/app/battle_log.js`'s header; docs/HUMAN.md, `battle_log`): `events` are what
the battle shows (the opening's units that sat out, defensive strikes and charms and hexes at round
0, then the actions), `after` the post-battle steps; the stages, the morale rolls that passed and the
end are left out (the outcome says how it ended). `params` (the log's and the preview's) carries the
rule values the screens word, among them `rounds`, the rules' rounds a battle (1):
a one-round battle is worded in passes, without rounds (the plaque and the log read "Pass N"); the
ground's rules carry their reach, wading's as its speed ("The ground"). Writing it draws no random number and
changes no state: the same engagement with and without it leaves the same RNG and the same game
(test `the_sink_changes_nothing`). Saved: a report keeps its log for the current and previous turn
and the last `ENGAGEMENT_REPORT_LOGS_KEPT` logged reports, its summary for the last
`ENGAGEMENT_REPORTS_KEPT` (`Game::battle_reports_trim`).

## The attack preview

`preview.rs` (`Game::engage_preview`, pure): the plan of an attack before it is made: the
attacker's pool, its slots and lanes, its squads that can attack (`squads`) and the one the plan
fights with (`squad`: the input's, else the strongest), that squad's formation, the pool's units not
in it; the defenders the attacker's team sees (invisible units are never candidates), the squad
that defends (`def_squad`, as the real fight picks it) and its formation, and the reserve; the ground and its rules; the war the attack would
declare; and the forecast.

- **The forecast** plays `ENGAGEMENT_PREVIEW_RUNS` (200) battles of the real fight's code on that
  set-up: the morale check and the defensive strikes as the same pure rolls the real fight makes,
  then the formation resolver, on a private RNG seeded from the plan (both formations, sorted, the
  plots, the turn). The same plan always shows the same numbers whatever the game's RNGs hold, and
  the game's RNG is never drawn (test `the_preview_is_a_function_of_its_inputs_and_changes_nothing`).
  A move that declares war previews the battle after the declaration (its strikers test war as that
  fight does). It gives each side's expected units fallen and escaped (x100), the chance the
  defender's line is wiped out, the chance the attacker wins (the defenders lose more HP), the
  chance the plot falls (the attacker wins and no defender is left: in a city the line wiped out
  with none in reserve and none that sat out, withdrawn defenders fleeing; elsewhere every
  defender left can be pushed back), the chance the attacker's line is wiped out, and per
  committed fighter its chance to fall and to escape. `engage_forecast_waves` carries the rule
  from battle to battle: a lost battle outside a city clears the plot when every defender left can
  be pushed back; one the defenders won that left the plot empty lets the next battle walk in.
- The round model's What-if alternatives, the swap search and the moment estimator are gone.
- **Time** (release, this 4-core shared machine; `preview_timing`, `--ignored`, 2026-10-31): a plan
  of 200 battles takes 5.4 ms for 6 v 6, 6.9 ms for 8 v 8 and 8.6 ms for 10 v 10; the auto formation
  a few microseconds.
- **Hypothetical forecasts** (the AI's estimator, docs/CALIBRATION.md, "The battle forecast"):
  `Game::engage_forecast_if` is the same forecast for units that stand elsewhere, as if on a plot next
  to the target, against the defenders there plus others as if on it (for a real attack whose strongest
  squad is the pool's auto formation it equals the preview's forecast); `Game::engage_forecast_waves` the battles a turn's attacks fight one after
  another (each plot's pool, then its reserve), the defenders' losses and damage carried from one to
  the next. Both take the attackers as one force in the auto formation (5 places), not by their
  squads. Both pure, on the preview's set-up code and the same per-battle sampling.

## Telemetry

`engage*` counts and the `engagement` event (docs/TELEMETRY.md): the result (`taken`, `cleared`,
`repulsed`, `held`), the rounds, the slots, the committed attackers and the fallen by kind, the
withdrawals, the morale failures, the defensive strikes, the missiles; the per-unit `attack` /
`defend` counts stay comparable with the duel's; each kill, a missile strike's too, counts as a
combat won (`kill_by`, the war's kills, a summon's kills). `telemetry.py`'s combat section prints
them.

## Balance lab

`ffh battles FILE [--runs N] [--seed S]` (`crates/ffh-cli/src/battles.rs`) fights staged
engagements through the rules' own entry: each line of FILE is a matchup (`name | ATTACKERS |
DEFENDERS | GROUND`, units as `[N*]UNIT[+PROMOTION]..[@row]`, ground words `open`, `forest`,
`hills`, `river` (the attackers cross a river onto the plot), `city`, `walls`, `palisade`,
`guards`, `fort:N`, `dmg:N`, `imp:NAME` (the defended plot's improvement: a card's Cairn), `waves:N`, `press:N` (the attacking squad presses on at a city, up to
N battles in the turn: "Pressing on at a city"), `bombard:N` (turns of siege before the assault;
an AI stack with siege units then goes on bombarding while a guard of the city lives, up to 10
turns); the module comment has the details), fought
`--runs` times from a save of the staged world with the RNG reseeded, both sides in the auto
formation, units without races, traits or weapons; one JSON line of totals per matchup (results,
units and HP lost, cost, damage by action kind, per unit type: fate, damage dealt, taken and
healed, actions, misses, crits, kills, rows; per run, the net share of HP and the net hammers of
HP destroyed, summed and squared for standard errors). About 5 to 7 ms a battle.

*A city's guards in the lab* (2026-12-01). The rules found every city with its guard squad
(docs/SIEGES.md). A `city`, `walls` or `palisade` line removes it (`city_remove_guards`), so a
line measures the units it names, as every line written before the guards did. With the word
`guards` the city keeps its squad: five guards of its wall type (Town Guards; Palisade Guards
with `palisade`; Wall Guards with `walls`), whole unless `dmg:N`, grown by the city's defence,
fighting after the named defenders; DEFENDERS may then be `-` (none). The bombard-first of an AI
stack counts the turns to kill the least damaged guard (`group_get_bombard_turns`), so it
bombards only at a city that kept its guards.

*How the sides stand* (since 2026-11-29). Each side stands as a player's army would: its army
units form one army (the defenders of `city` and `walls` stay their city's garrison instead), its
squads are auto-sorted (as few as hold the units, each with a front), and the units of no body
(heroes, summons, animals; mages and recon units while they are no army units) that were left in
a squad of their own are moved into the army's or garrison's squads with room, then the squads
sorted again. So a side of up to 5 places is one squad, a side of 6 to 10 two. An attacker's `@row`
suffix moves its unit within its own squad, by hand (the squad becomes hand-set). One
order commits one squad a side (the attacker's strongest; the defender's by the rules' choice);
`waves:N` gives up to N orders, each committing the strongest squad of the attackers that have not
attacked yet, against a defending squad that has not fought yet while there is one. In the JSON,
`committed` counts a side's own units in its squads (a city's guards among them), `reserve` the units of a battle in none of its squads, `squads` the squads each side
stands in, `used` the places filled; `slots` and `lanes` are now 5 and 3 a battle. Lab results
between 2026-11-21 and 2026-11-29 were one unit against one: every unit was its own army and its
own squad, so only one fought on each side.

*Results under one-round battles* (2026-11-29): in "One round, half the HP" above, "The rules as
built". Every result below was fought under two rounds (three before 2026-11-21) and the old HP.

`:LEVEL` sets the level through the rules since 2026-12-23. Before, it was written over the finished
unit, so a line with a career fought without the career's growth.

`crates/ffh-cli/scripts/battles_battery.py OUT` writes the first battery below as spec files and
`battles_report.py` makes its tables (`rows`, `matrix`, `hpmatrix`, `types`);
`battles_primaries.py` compares the martial archetypes of each class (docs/PROMOTIONS.md, "Balance and
roles");
`battles_squads.py` writes the squad round robins per tech level (and the casters' labs:
`casters`, a core squad with two of each sphere's casters; `spells`, casters with and without each
charm, hex and heal) and `battles_meta.py` analyses them (`meta`: payoffs, the equilibrium and
dominance, and per unit type the best squad holding it; `swaps`: unit against unit; `h2h`;
`pairs`: with and without a spell, cell by cell; docs/UNIT_ROLES.md, section 9). The early, mid
and late levels' squads of up to 10 slots predate the 5-place squad: they are now sides of two
squads, of which one order fights one each.

**The opening level** (`battles_squads.py specs OUT opening [GROUNDS]`, open land by default):
one squad a side of exactly 5 places, every multiset of the tier-1 unit types listed at the top of
the level (`OPENING_UNITS`, default Warrior, Scout, Slinger, Apprentice, Acolyte: 126 squads; or
`--units A,B,..`), in a full round robin in both roles, plus the reference squad `ref-3axe+2arch`
(3 Axemen, 2 Archers; `ref-3war+2skirm` went with the Skirmisher, 2026-11-29), which
`battles_meta.py meta opening` shows, marked, but leaves out of the field, the equilibrium and the
dominance. 127 squads are 16,129 matchups.

**The balance target** (the owner's, 2026-11-06): every unit of every tier has a valuable place
in some lineup, and every formation has a formation that beats it (docs/UNIT_ROLES.md proposes the
levers and the units to pull them on). Units past a national class's
limit are a deliberate, inefficient sink for production (the over-limit price): squads are not
balanced for them, and the battery's squads hold at most the limit of each class.

**What the first battery showed** (measured before one-round battles, 2026-11-29: three rounds, twice
the HP; the change is known to move the charge's share (+100% in round 1 then, +50% over the battle
now) and what is said of what a unit does a round (a heal a round); 2026-11-06, before the unit roles; about 1,100 matchups of 200 to 400 battles; each
line is one turn, so healing between turns and bombarding on the map are not in it; its late
armies of 5 to 8 of one national class are past the limit, so its late results are superseded by
the squad round robin below):

- **Numbers beat quality, and cheap units are the most cost-efficient in the game.** 4 Warriors
  (100 hammers) attacking one Phalanx (240) kill it in 99% of battles and lose 0.4 Warriors; 3
  Warriors kill a Champion in 99.5%. 19 Warriors (475) take a plot held by 6 fortified Axemen
  every time, losing 3.4; 2 Phalanxes (480) are repulsed in 92%. Defending against 12 Axemen, 19
  Warriors always hold and 2 Phalanxes always fall. Warriors stop being buildable once a city can
  train Archers and Axemen, but the step holds wherever both units are buildable: 8 Axemen against 4
  Champions (the same cost) trade 136 hammers of losses for 260, 8 Champions (never obsolete)
  against 4 Phalanxes 378 for 530 (the tier-4 extra action narrows that one). Why: a hit is at
  most 40 HP whatever the strength ratio (`40 x A / (A + Dv)`: a 4:1 ratio gives 32 against 8),
  every frontline unit has 120 HP at every tier, and a unit's actions do not grow with its
  strength (tier 4 adds one), so a unit four times as strong trades about four times as well
  while it costs ten times as much.
- **Mounted armies are the strongest pure army of every era in the open** (8 Horsemen and 8 Horse
  Archers top their eras' round robins); 68-74% of their damage is the charge (+100% in
  the first round, any target, the most threatening first), with speed 6 plus first strikes,
  evasion 15 and 25-35% withdrawal. A forest, a city or Formation takes most of it away (8 Horsemen
  on 8 Axemen: 1.5 lost to 5.1 in the open, 1.7 to 2.6 in a forest, 2.3 to 3.6 against Formation).
- **The auto formation puts the second charger behind the strikers**: strikers are placed first
  and fill the front row, so in a mixed army half the mounted units stand in the middle row,
  where they strike once and do not charge. Moving them to the front: 2 Knights with 4 Phalanxes
  and 2 Crossbowmen lose 3.4 units instead of 4.3; 3 Horse Archers with 5 Champions 2.0 instead of
  2.6.
- **Healers do not pay in battle at any tier.** Replacing 2 healers with 2 frontline units is
  better in every era; a High Priest of the Order (240) heals exactly as a Disciple (60) does, 20 HP
  a heal, and the two armies trade evenly. Healers prefer the middle row, where they heal once a
  round; in the rear they heal twice but are the backmost unit and are shot: no better. 63-70% of
  them fall in a battle.
- **A mage without a battle spell is a net loss; with one it is among the best picks.** The magic
  bolt (60%) makes the Adept the worst early addition and the Mage and Archmage among the worst
  later; Fire II or Air II (Fireball, Maelstrom) deal about four times as much and put the Mage
  with the Horse Archer and the Assassin. Mages stand in the rear, are the backmost unit and take
  the enemy's shots: 66-73% fall.
- **The rear row is the exposed one.** Shots, spells and bombards hit the backmost unit of each
  lane; the middle row is safe only with someone behind it. On open land 8 units stand 4 in front
  and 4 in the middle, so the middle row is the back row.
- **Crit units are the best additions of the mid and late eras**: Assassin, Shadow, Marksman (28%
  crit with Marksman). Crossbowmen and Marksmen are the best late support; Rangers (150) are safe in
  the middle (6% fall) but deal little for their cost.
- **Ground: hills outweigh walls.** 8 Axemen against 2 Axemen and 3 Archers take the plot in 98%
  of battles in the open or in an unwalled city, 25% in a forest, 0.5% in a walled city, 0% on
  hills, where they also lose more units than they kill (3.4 to 1.6). A city alone hardly matters
  (its defence counts only through Walls' Sentinels; Sentinels were replaced by city guards on
  2026-11-30: docs/SIEGES.md). In one turn, 16 Axemen (two waves) always
  take a walled, fortified city held by 5; held by 8 it takes 24; on hills with walls 24 Axemen
  (four waves, losing 9).
- **Siege engines do little in battle**: Catapults and Trebuchets are net losses or neutral as
  additions (they cannot finish a target, a third withdraw), and 8 Axemen, 4 Archers and 4
  Catapults lose more against a walled city than 16 Axemen (3.1 units to 2.5). Their bombard on
  the map is not in this battery; with it, they take walled cities (below).
- **Chariots** (120) are the worst early army: a Horseman's role at twice its cost, with less
  defence and no first strike.

**Squads by tech level** (measured before one-round battles, 2026-11-29: three rounds, twice the
HP; the change is known to move the mounted squads' edge, which came from the first-round charge,
and the ground's: the defender's edge on hills shrank in the measurement above; 2026-11-06, before
the unit roles of docs/UNIT_ROLES.md, whose section
9 has the round robins after them; `battles_squads.py` and `battles_meta.py`). Each level's
generic units (each class's default unit): early (Axeman, Archer, Horseman, Hunter, Adept,
Disciple, Catapult, Chariot, War Elephant, at most 2 Skirmishers; Warrior and Scout as leftovers;
the tier-1 Slinger, Apprentice and Novice came after these runs, docs/EARLY_UNITS.md "Tier-1 roots"),
mid (Champion, Longbowman, Horse Archer, Mage with the bolt or Fire II, Priest, Assassin, Ranger,
Catapult, Archer, Chariot, Crusader, War Elephant), late (at most 4 of each of Phalanx, Immortal,
Knight, Paladin, Berserker, Beastmaster, Crossbowman, Marksman, Archmage with the bolt or Fire II,
High Priest; Arquebus, Cannon, Mage, Champion, War Elephant). Squads at an equal budget (480, 960,
1920) within 10 slots: every unit alone, front pairs, a front type with each support type, triples
(65-70 a level); a full round robin on open land (40 battles a matchup, both roles), then about 25
finalists a level on forest, hills and a walled, fortified city (60). The result is the net share
of HP, the mean of attacking and defending.

- **Each ground has a squad that nothing beats** (none beats it by 2 standard errors), at every
  level: early, 6 Horsemen and 2 Skirmishers in the open and on hills, 8 Horsemen in a forest, 6
  Axemen and 2 Skirmishers at walls; mid, 6 Horse Archers and 4 Archers in the open, 4 Horse
  Archers, 2 Assassins and 2 Fire II Mages on hills, 4 Champions and 4 Fire II Mages at walls (in
  a forest three Horse Archer squads form a cycle); late, 4 Knights and 5 Arquebuses in the open,
  4 Fire II Archmages and 4 Paladins in a forest, 4 Marksmen and 4 Paladins at walls (on hills
  three Knight squads nearly cycle). The open-land winners of mid and late beat every other squad
  both attacking and defending. Over the four grounds together, 8 Horsemen (early) and 4 Horse
  Archers, 2 Assassins and 2 Fire II Mages (mid) beat or tie every squad; only late is a mix (4
  Knights and 4 Marksmen, 4 Beastmasters and 4 Paladins, 4 Fire II Archmages and 4 Knights), and
  per ground it is not.
- **Mounted units have no counter but the ground.** Every winner off walls has a mounted front;
  Formation axemen still lose to horsemen. The charge picks the highest threat for its HP, so the
  enemy's archers and casters die first: in the winners the cheap ranged units (Archers,
  Arquebuses) are as much a sink for the enemy's charges as a source of damage (96% of the
  Arquebuses fall in the late mirror).
- **Units without a place**: replacing them with the level's main units improves a squad on every
  ground (comparisons of squads that differ only in that unit, against every opponent, both roles):
  the healers (Disciple, Priest, High Priest), casters without a battle spell (Adept, Mage,
  Archmage), the Chariot (the Horseman beats it in 99.8% at half the cost), the War Elephant (with the placement
  bug under "Open"); on open land, the Immortal and the Berserker (the Phalanx beats the Immortal
  in 99%: the same cost, cap and tier, 120/120 against 90/90). Marginal: the Longbowman (the
  Assassin or a Fire II Mage does better in its slot), the Hunter (about an Axeman), the Ranger
  (its best squads are 10th of 30 in a forest and on hills).
- **Siege engines' place is the siege, not the battle.** In the battle they add little (the
  Catapult loses to almost any substitute; at late, the Arquebus beats the Cannon in 80% of
  comparisons), and the walled-city ground above had no siege turns. With them (`bombard:3`, then
  the AI's own bombards until the Sentinels were breached; Sentinels were replaced by city guards
  on 2026-11-30: docs/SIEGES.md), against a walled, fortified city: 4
  Axemen, 2 Skirmishers and 2 Catapults take one held by 5 in every assault after 6 turns, losing
  0.3 units (none of the squads without siege engines ever takes it); 6 Champions and 2 Catapults
  in 92% after 3 (0.5% without the turns); 4 Paladins, 2 Marksmen and 2 Cannons take one held by 8
  in 90% (0% without). The siege is not free: the besiegers wait 3 to 6 turns next to the city.
- **Strictly better units**: Marksman over Crossbowman (better in 91% of comparisons, worse in
  0.3%: the same cost, cap and tier; both can still fill a squad, being capped); Paladin over
  Phalanx (97%; good civilizations only); Crusader over Champion (100%; the Order only); Skirmisher
  over Archer (98%; by design, 2 a player); Fire II Mage over Mage, Fire II Archmage over Archmage.
- **Degenerate squads**: all of one type wins only early (8 Horsemen, the best squad of its level
  over the four grounds). 8 Horse Archers are 7th of 30 mid; all-archer, all-caster, all-healer,
  all-siege and all-large squads are at the bottom of every level. 10 Cannons attack no walled
  city (an AI owner bombards instead).

## Decided while building it

The spec (the owner's, revision 4) holds; these were left open and are decided so:

- Sat-out attackers are not struck by defensive strikes (they never close in); the Fear source on
  the attacking side must itself fight. A sat-out defender stays on the plot: the plot does not
  fall while it is there (outside a city a lost battle pushes it back with the others).
- A defensive strike that does no damage is still a strike: the striker is used up, as today.
- Battle XP is shared equally per kill (docs/SIEGES.md, "XP"; until 2026-11-04 it was shared by
  the damage dealt). Withdrawal XP takes the enemy side's least restrictive XP cap.
- `unit_attack` is forced: the unit given, whatever its moves and attacks this turn, if it is alive,
  can attack and fights land battles, in the auto formation.
- The fighters' order (the resolver's draw order for first strikes and coins) is the engagement's:
  the attacker's formation by lane then row, then the defender's; so the same formation is the same
  battle however the order lists it.
- A large unit's HP is in its stat sheet (150% of its old role's when the sheets were derived).
- The forest flag of the ground is a feature with `engagement_forest` (the forests and the
  jungle); the city flag a city on the plot (a fort is not a city here).
- The auto formation's strength is the unit's A against nobody in particular on its side (its
  attack with its promotions), for both sides.
- Barrage's extra collateral damage and Drill's protection scale only a collateral splash, as in
  the duel: not the hit on the target, not a known spell's splash. The battle log does not list
  them as values (the fighter's promotions name them).
- A missile's hit is a strike's choice without nearby first (it comes from outside the field), with
  no withdrawal (as the round model's missile hit had none). Its target is the formation's choice,
  not the round model's random pick by role order. Its strength is the round model's: half a
  battle's hit (a quarter since the HP was halved, 2026-11-29), the plot's own defence in Dv, no
  ground rules.
- The plan of an AI attacker is not frozen into the log (the moment estimator that made it is gone).
- Per-kill game-log messages are replaced by one message per side and engagement, naming the report.
- A medic's heal goes only to a hurt unit, and only then uses its once a turn; the patient's own
  same-tile heal counts.
- A land plot with no unit that can engage but a unit that can still defend in the duel (a ship in
  a port) fights today's duel (see "Open").

## Open

- **Squads (2026-11-21).** Measure sieges now that the guards fight last in a squad of their own
  (docs/SIEGES.md, 2026-11-30), and how often a defending plot fields each squad; the defender's choice plays
  `ENGAGEMENT_DEFENSE_PICK_RUNS` battles per eligible squad (a cost in AI games to watch, docs/PERF.md).

- A city whose only defenders are ships in port is attacked with today's duel (ships never defend
  land in an engagement, but nothing else defends there).
- **Mages** (the owner's decision, 2026-11-05) fight in person, in the line. That they are harder to
  keep alive is accepted; easier training can make up for it if they turn out too weak.
- The summons' open points: Wonder's creatures and the Black Mirror's and Hall of Mirrors' copies
  are still map summons with a duration; the plan's figures do not show the summons (the forecast
  panel lists them); the barbarians' attack odds (the duel's) count none.
- Phase 7: spells in combat phases, commander auras. The three spell
  hooks, `engage_pre_battle`,
  `engage_opening_spells` and `engage_post_battle_spells` (`engage.rs`), are called at their places;
  no spell is cast through them yet (`engage_pre_battle` returns only the starvation of units in an
  invested city, docs/SIEGES.md; the other two return nothing); the first two return `BattleEffect`s (a modifier scales the pair table, a
  damage lowers HP before the battle), the third `Cast` records.
