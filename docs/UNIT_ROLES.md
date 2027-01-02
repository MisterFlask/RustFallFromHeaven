# Unit roles: levers for diverse compositions

**Status: built** (2026-11-06; the owner: "implement this; tune numbers as needed"), and **extended
by careers** (2026-12-20, [Promotions and veterancy](PROMOTIONS.md)). A unit's role comes from two
places today:

- **Its type:** its rows, attack patterns, damage and resistance by unit combat, armor, heal
  percent and target preference in `data/json/units.jsonc`. Section 9 has the values; they are
  still in force except where it says otherwise.
- **Its career:** the primary a veteran picks at level 2 adds a role of its own (a Pikeman guards,
  a Marksman snipes, a Bulwark holds the line), whatever its type, and the specialty at level 3 a
  matchup. FFH2's promotion tree is gone for land units, so **no unit trains Formation any more**:
  it is only the Phalanx's, the Nullstone Golem's, the Stoneskin Ogre's and Verdandi's own, and the
  Guard a player makes is the Pikeman (melee and disciple units, when their draft of three offers
  it; anti-flank from any row, +30% against mounted units, which it targets first).

Levers this proposal left unbuilt that careers built: reach (L7: a Marksman hits any row, a Witch
Hunter an arcane unit in any row), a shove and a pull (L17: Mauler; Harpoonist, Abductor, the Water
sphere), units that cannot be moved (L17: Bulwark, the Earth sphere) and immunity to crits (L10:
the Law sphere). Still not built: interception of shots or stabs beyond the Shieldbearer card's
shield (L9, docs/CARDS.md) and actions per lane for large units (L19). `pursuit` (L13) is a working
key that no unit or promotion uses.

Sections 0 to 8 are the proposal as written on 2026-11-06 and are a record: "today" in them is that
day, their promotions are the old tree, and their numbers are of battles of three rounds with twice
today's HP and a +100% first-round charge (since 2026-11-29 a battle is one round, every unit has
half the HP and the charge deals +50% over the battle, docs/ENGAGEMENTS.md, "One round, half the
HP"). The Skirmisher in their squads was a unit, an early national archer removed on 2026-11-29, not
the primary of that name. The proposal follows the owner's balance target (docs/ENGAGEMENTS.md,
"Balance lab"): every unit of every tier has a valuable place in some lineup, and every formation
has a formation that beats it. Units past a national class's limit are a deliberate sink and are not
balanced for. **The auto formation is out of scope** (the owner, 2026-11-06): everything below
assumes each side's units stand where they serve best; where the lab's results came from the auto
formation's placement, that is said and set aside. Values marked **(default)** were proposals for
the lab to tune.

## 0. What the lab shows

From the squad round robins (docs/ENGAGEMENTS.md, "Balance lab"; squads at an equal budget per
tech level, open land, forest, hills and a walled city, both roles):

- **P1. Cavalry has no counter but the ground.** On open land and hills a mounted front wins at
  every level (6 Horsemen and 2 Skirmishers; 6 Horse Archers and 4 Archers; 4 Knights and 5
  Arquebuses beat every other squad). The charge does +100% in round 1, reaches any enemy and
  takes the highest threat for its HP (the archers and casters); the riders also act first (speed
  6, first strikes), dodge (evasion 15) and escape killing blows (withdrawal 25-35%). Formation
  (+40% against mounted, anti-flank) is not enough: 8 Horsemen attacking 8 Formation Axemen kill
  3.6 and lose 2.3.
- **P2. Healers have no place.** A heal is 20 HP whatever the healer's tier, from a 70 HP unit
  with defence 15-40 that stands at the back, where every shot lands.
- **P3. Casters are all or nothing.** Without a battle spell (the 60% bolt, one target) an Adept,
  Mage or Archmage is the worst pick of its level; with Fire II or Air II (100%, splash) a Mage is
  among the best.
- **P4. Large units are weak per slot**: one unit's actions for two cells, struck from two lanes.
  (Their placement in the auto formation is out of scope here.)
- **P5. Same-cost duplicates.** The Horseman beats the Chariot (at half its cost), the Marksman the
  Crossbowman, the Phalanx the Immortal, the Arquebus the Cannon in battle; the Longbowman, Ranger
  and Hunter are marginal.
- **P6. Numbers beat quality.** A hit is at most 40 HP (`40 x A / (A + D)`) and every frontline unit
  has 120 HP, so a unit four times as strong trades four times as well at ten times the cost (4
  Warriors kill a Phalanx in 99% of battles).
- **P7. The ground decides more than the squad.** Hills outweigh walls; a forest or a city turns off
  the charge, so the winner changes with the ground, not because of a counter squad.
- Siege engines have a place, the siege (their bombards before the assault): squads with them take
  walled cities that squads without them never take. In the battle itself they add little.

## 1. Where roles come from: reach

Who can hit whom decides what a unit is for (docs/ENGAGEMENTS.md, "Action kinds and reach"):

| Action | Reaches | So the unit |
|---|---|---|
| STRIKE | the front unit of each enemy lane | trades with the enemy's front |
| CHARGE (open land) | any enemy, the highest threat for its HP first; +100% in round 1 | dives the back line |
| STAB | any enemy | picks off whom it likes |
| SHOOT, SPELL, BOMBARD | the backmost unit of each enemy lane | trades with the enemy's back line |
| HEAL | the most hurt ally | sustains |

Consequences a design has to use: the **front** is hit by strikes; the **back** (the backmost unit
of a lane, which is the middle row when the rear is empty) by shots, spells and bombards; a unit
in the middle with someone behind it is hit only by charges, stabs and splash. Interception
exists: anti-flank units take the charges aimed at their side's units in reach (and the
Shieldbearer the shots, stones and spells down its lanes); until 2026-11-30 a city's Sentinels
took the shots and spells aimed down their lanes (replaced by city guards, docs/SIEGES.md).
Everything that dives (charge, stab)
is checked only by interception and by what it does to the diver.

**Magnitudes.** Type modifiers today are percentages of A and D, and the damage formula flattens
them. At equal A and D (20 HP a hit):

| Modifier | On the hitter's A | On the target's D |
|---|---|---|
| +25% | 22.2 (+11%) | 17.8 (-11%) |
| +50% | 24.0 (+20%) | 16.0 (-20%) |
| +100% | 26.7 (+33%) | 13.3 (-33%) |
| +200% | 30.0 (+50%) | 10.0 (-50%) |

A modifier that counts on both sides (today's `unit_combat_mods`: the attack half when the unit
hits that type, the defence half when that type hits it) of +100% makes a unit deal 26.7 and take
13.3 against that type: 2 to 1. Formation's +40% is 1.4 to 1, which a first-round charge outweighs.

## 2. The levers

### 2.1 The owner's six

| # | Lever | On 2026-11-06 | Note |
|---|---|---|---|
| L1 | Damage to a unit type | `unit_combat_mods` (attack half), `unit_class_attack_mods`, on units and promotions | acts on A (the table above). A **damage multiplier** key (`damage_vs`, engine) would make "+50% damage" mean +50% |
| L2 | Resistance to damage from a unit type | `unit_combat_mods` (defence half) | the same; a `resist_vs` multiplier (engine) |
| L3 | Attacks from a rank | `engage_rows` counts | tier 4 and heroes add 1 in the best row |
| L4 | Targets an attack hits | one target; splash (collateral units, battle spells) hits the neighbours at 50% | **engine**: an attack pattern per row (section 2.3) |
| L5 | Damage type | `damage_type_attacks` (then `damage_type_combats`; typed attack added to A, less the target's resistance); spells have types | 8 types: physical, fire, cold, lightning, poison, death, holy, unholy |
| L6 | Resistance to a damage type | `damage_type_resists` | applies to typed strength and to spells |

### 2.2 Other levers

| # | Lever | On 2026-11-06 | What it gives |
|---|---|---|---|
| L7 | Reach of an action | fixed per kind | **engine**: a shot at the front (javelins), a strike that reaches the second row (polearms), a stab only at the back row |
| L8 | Target priority | fixed per kind | **engine**: a unit that goes for mounted units, casters and healers, the wounded, the largest |
| L9 | Interception | anti-flank (charges), Sentinels (shots, spells; until 2026-11-30) | a shield unit that takes the shots aimed down its lane; a bodyguard that takes the stabs at its neighbours (**engine**, after the Sentinels' rule) |
| L10 | Accuracy, evasion, crit | the stat sheet | an evasion-against-accuracy axis (evasive raiders, accurate missiles); crit immunity for armour (**engine**) |
| L11 | Flat armour | none | **engine**: each physical hit less N HP (at least 1); armour piercing ignores it. Answers swarms and multi-target chip damage (P6) without touching HP |
| L12 | Timing | speed, first strikes, the charge's round-1 bonus | **engine** for the rest: a round-1 volley, rage that grows each round, a last stand |
| L13 | Withdrawal and pursuit | withdrawal | pursuit (**engine**): a hit from this unit cannot be withdrawn from |
| L14 | HP | the stat sheet (by role, 120 for every frontline tier) | HP by tier: the direct answer to P6 |
| L15 | Heal power and pattern | heal = `ENGAGEMENT_HEAL_PERCENT` (global) | per-unit heal power, a heal on a whole row, a shield (temporary HP) (**engine**) |
| L16 | Charms and hexes | none in battle | docs/EARLY_UNITS.md section 2 (E2): Bless, Haste, Rust, Ward ... cast at the battle's start |
| L17 | Knock-back | a crit's | a shove action; immovable units (**engine**) |
| L18 | Ground per unit | the units' own city, hills, terrain and feature bonuses (both sides); the ground rules per action kind | forest and hill fighters; mounted units weaker in a forest |
| L19 | Size | large: 2 cells, 2 slots | actions per lane it fills; cover for the cells behind it |
| L20 | Splash, collateral limit, combat limit | per unit | finishing against softening |
| L21 | Morale | Fear | immunity, a rout when a side's front falls |
| L22 | Cost and limits | cost, national limits | outside the battle |

### 2.3 Attack patterns (L4)

One target is today's only pattern. Patterns, each a per-row option in `engage_rows`
**(default)**:

| Pattern | Hits | For |
|---|---|---|
| single | one target (today) | everyone |
| volley N | the backmost unit of N adjacent lanes, each at 100/N% **(default)** | archers: spread damage over a back line |
| pierce | every unit down one lane, front to back, at 50% **(default)** | casters' bolt: a deep, armoured lane |
| sweep | every unit of one enemy row at 35% **(default)** | siege in the field, area spells |
| cleave | the front units of its lane and the two beside it, 60% each **(default)** | berserkers: wide, cheap fronts |
| trample | the target and the unit behind it in its lane, 60% for the second **(default)** | chariots, knights |
| heal row | every hurt ally in one row | healers |

## 3. The counter web

The archetypes and the cycle they should form. Each is beaten by at least one other; the cycle at
the core is Missile > Line > Guard > Cavalry > Missile.

| Archetype | Stands | Hits | Beats | Beaten by | Made so by |
|---|---|---|---|---|---|
| Line (heavy infantry) | front | the enemy's front | Guard, Breaker | Missile, Caster | L1 vs Guard, L11 armour |
| Guard (pikes, anti-cavalry) | front | the enemy's front; takes the charges (anti-flank) | Cavalry, Assassin (as bodyguard) | Line, Caster | L1/L2 vs mounted, L9 |
| Shock cavalry | front | the front, trampling | Line, Missile in the open | Guard, Breaker | L3, L4 trample, L2 vs archers |
| Raider (light cavalry) | front, dives | the back line (charge) | Missile, Caster, Support, Siege | Guard, anti-cavalry Missile | L1 vs back-line types, L13 pursuit |
| Missile | middle, rear | the enemy's back line | Line, Breaker | Raider, Assassin | L1 vs melee, L4 volley, L12 |
| Anti-cavalry missile | middle, rear | the back line | Cavalry | Line, Assassin | L1 vs mounted, L11 piercing |
| Skirmisher (recon) | any row | front (strikes) and back (shots) | Caster, Siege; on rough ground | Missile (accuracy), pursuit | L10, L18, L13 |
| Caster | rear | the back line, or down a lane | Line, Guard, Breaker (low magic defence) | Raider, Assassin | L4 pierce, L5 |
| Assassin | middle | anyone (stab) | Caster, Support, Missile | Guard (bodyguard), armour | L1 vs casters and healers, L1 -50% vs melee, L11 |
| Support (healer, charms) | rear | allies | lengthens fights, wins sieges of several turns | Raider, Assassin | L15, L16 |
| Breaker (large) | front, 2 lanes | both lanes' fronts | Line, Cavalry | Caster, Missile, Siege | L19, L1 |
| Siege | rear | the back line | walled cities (the siege) | Raider | L1 vs city guards and large, L4 sweep |

## 4. Proposals per unit

The generic units (each class's default unit) the lab tests, by tech level. "Role" is the
archetype of section 3; magnitudes are **(default)**, for the lab to tune. "Engine" marks a lever
that needs code.

### 4.1 Early (tier 1-2)

| Unit | Role | Levers | Why |
|---|---|---|---|
| Axeman | Line | the baseline; Formation (below) turns it into a Guard | P1 needs a Guard reachable without XP |
| Warrior | Line (tier 1) | none (obsolete once Archery and Bronze Working are in) | |
| Scout | Skirmisher (tier 1) | L1 +75% against adepts and disciples, which it targets first (built 2026-11-29, docs/EARLY_UNITS.md "Tier-1 roots") | the opening's answer to the back line |
| Slinger | Missile (tier 1) | L1 +30% against melee; the Archer's rows without its extras (built 2026-11-29) | a back row for the opening's squads |
| Apprentice | Caster (tier 1) | the Adept's rows and sheet, the magic bolt only (no sphere; built 2026-11-29) | |
| Mender | Support (tier 1) | the Disciples' rows (L15 heal a row), heal 45% (built 2026-11-29); the Malakim's is the Lightbringer | |
| Archer | Missile | L1 +50% against melee; L12 a round-1 volley (+50%, engine) | today it only trades with the enemy's archers |
| Horseman | Raider | L1 +50% against archers, adepts, disciples and siege (today +40% against archers); nothing more | stays the answer to back lines; the Guard answers it |
| Hunter | Anti-cavalry skirmisher | L1 +75% against mounted, beasts and animals; L3 two shots from the middle | the early answer to P1 without a promotion; distinct from the Axeman |
| Chariot | Shock cavalry | L4 trample (engine); L2 +100% against archers (armour); L3 three charges from the front | P5: a Horseman at twice the cost today; this makes it the front-breaker the Horseman is not |
| War Elephant | Breaker (large) | L19 a strike set for each lane it fills (engine), or L3 four charges; keep +50% against mounted; L1 for archers +50% against it (engine: large as a target type) | P4; a second answer to cavalry |
| Adept | Caster | L4 pierce for the bolt (engine) or L3 three bolts from the rear; the sphere-I spells of docs/EARLY_UNITS.md section 2 (L5) | P3 |
| Disciple | Support | L15 heal a row (engine); L3 two heals in the middle, three in the rear; L5 holy strikes for the good religions, L6 undead and demons take +50% holy | P2 |
| Catapult | Siege | its place is the siege; in battle L4 sweep (engine) or L1 +100% against city guards and large units | keeps the field weak, the siege strong |

**Formation** (promotion; the Guard for any line unit): L1/L2 against mounted from +40% to +100%
**(default)**, or with the engine's `resist_vs` -50% damage from mounted units; anti-flank as
today. With anti-flank pulling the charges onto it, a front of two Formation units should turn a
cavalry dive into a loss; the lab measures how many it takes.

### 4.2 Mid (tier 3)

| Unit | Role | Levers | Why |
|---|---|---|---|
| Champion | Line | keep +25% against melee; L11 armour 4 (engine) | the Line that breaks Guards; armour against swarms (P6) |
| Longbowman | Missile against infantry | L1 +50% against melee; L4 volley 2 (engine) | P5: today the Assassin or a Fire II Mage does its job better |
| Horse Archer | Raider, or mobile missile | rows charge 2 / shoot 2 / shoot 1: it charges from the front and shoots from the middle | two roles, chosen by where it stands |
| Mage | Caster | L4 pierce for the bolt; the sphere spells by damage type (L5) against resistances (L6) | P3; the spheres give a choice of element |
| Priest | Support | L15 heal a row; L16 Bless (docs/EARLY_UNITS.md E2); holy strikes | P2 |
| Assassin | Assassin | L1 +50% against adepts, disciples, archers and siege, -50% against melee; L8 goes for casters and healers (engine) | it stays the answer to back lines, and stops winning front fights |
| Ranger | Skirmisher of rough ground | Woodsman and Guerilla built in (L18); L3 two shots from the middle | where the charge is off, it is the mobile fighter |
| Crusader (the Order) | Guard with holy strikes | Formation built in; L5 holy | the religion's Guard |
| Catapult (Trebuchet) | Siege | as early | |

### 4.3 Late (tier 4; at most 4 of each national class at the normal price)

| Unit | Role | Levers | Why |
|---|---|---|---|
| Phalanx | Guard | Formation built in; L2 -50% damage from mounted; attack 120 to 90, defence 120 to 130 **(default)** | today it is the best line unit and beats the Immortal outright (P5); as a Guard it gives up the Line's job |
| Immortal | Line, against casters | L6 50% against fire, cold, lightning and death; its rebirth on the map | the front that casters cannot break |
| Berserker | Line breaker | L4 cleave (engine); L12 +15% a round (engine); its low defence stays | against wide, cheap fronts (P6) |
| Knight | Shock cavalry | L4 trample (engine); its 3 charges (tier 4) | distinct from the Horse Archer's raiding |
| Paladin (good), Eidolon (evil) | Holy or unholy Line | L5 holy or unholy strikes; L6 the opposite at +50% damage taken | the alignment's answer to undead, demons or angels |
| Beastmaster | Recon with beasts | L1 +75% against beasts and animals; brings trained beasts (docs/EARLY_UNITS.md section 3) | |
| Crossbowman | Anti-cavalry missile | L1 +75% against mounted; L11 armour piercing | P5: it stops being a weaker Marksman |
| Marksman | Sniper | its crits (Marksman); L8 goes for casters and the most dangerous unit (engine) | |
| Arquebus | Mass missile (no limit) | L10 accuracy -15; L11 armour piercing; L12 shoots in rounds 1 and 3 only (engine) | cheap volume with a cost; today it is the best ranged unit with no limit |
| Cannon | Siege | as the Catapult; L1 +100% against large units | |
| Archmage (4) | Caster | L4 pierce or sweep for its spells | |
| High Priest (4) | Support | L15 heal a row at twice a disciple's heal; L16 a side-wide charm | P2: today it heals exactly as a Disciple does |
| Druid (4) | Nature caster and healer | L5 poison spells; L15 heals; L16 entangle (a hex) | |

## 5. Ground (L18)

(Of these only the hills were changed, to 85%, and set back to 75% with one-round battles; mounted
units have no forest penalty of their own beyond the lost charge.) The ground should favour roles,
not decide battles (P7). Options, each a define or the units' own bonuses: hills' attacker penalty
from 75% to 85% **(default)**; mounted units -25% in a forest (on top of no charge) so the Ranger
and Guard have their ground; the walls as they are, now that the siege is in the lab.

## 6. How to measure

- **Formations:** with the auto formation out of scope, each squad should fight in its best
  formation. The lab's `@front|@middle|@rear` overrides do it by hand; a formation search per squad
  (try each unit's rows, keep the best against a reference field) is the tool to build (not built).
- **Targets**, per tech level and ground (`battles_meta.py`): no squad that nothing beats by 2
  standard errors; every unit in the equilibrium support (5% or more) of some ground, or in a top-5
  squad; no unit strictly dominated by a unit of the same cost and availability (`swaps`).
- **Squads:** the generator adds each new role's squads (Guard fronts, shock and raid cavalry
  together, caster lanes, healer-backed lines).

## 7. Open questions for the owner

The owner's answer was to implement the proposal (2026-11-06, the status above); section 9 has
what was built for each.

1. L1/L2: keep them as A and D percentages (flattened, section 1) or add damage multipliers?
   (Built: `damage_vs` and `resist_vs` damage multipliers, next to the old percentages.)
2. The early Guard: the Hunter as anti-cavalry skirmisher, Formation on the Axeman, or a new unit?
   (Built: both, the Hunter +75% against mounted units and Formation +50% damage to and
   resistance against them. Formation cannot be trained since 2026-12-20; the Pikeman primary has
   its place, with +30% damage and no resistance.)
3. Which attack patterns (2.3) to build: volley, pierce, sweep, cleave, trample, heal row.
   (Built: all of them; a heal's SWEEP is the heal row.)
4. Flat armour (L11): yes or no, and how much. (Built: `armor` 2 to 4 and `armor_piercing`.)
5. Siege engines in the field: keep them weak (their place is the siege), or give them a sweep?
   (Built: kept weak, no sweep; +100% against city guards and large units.)
6. The ground: should hills stay stronger than walls? (Not answered; section 5.)
7. The late duplicates (Crossbowman, Marksman, Arquebus): three roles as above, or fewer units?
   (Built: three roles, section 9.)
8. HP by tier (L14) for P6, or armour and patterns only? (Armour and patterns built; HP is not
   by tier.)

## 8. Build order

Steps 1 to 3 were built on 2026-11-06; step 4 was not.

1. Data only (no engine): L1, L2, L3, L5, L6 values above; Formation; the Phalanx's and the
   Arquebus's numbers. Run the lab after each group.
2. Engine: attack patterns (L4), damage multipliers by type (L1, L2), flat armour (L11), target
   priority (L8).
3. docs/EARLY_UNITS.md's E2 (charms and hexes); built for the arcane casters, not for the priests.
4. A formation search in the lab.

## 9. As built

**Since 2027-01-02** the sheets' attack and defence are in HP of damage, a matchup's percentages are
points of attack, and armor is part of defence (docs/SUBTRACTIVE_COMBAT.md). Where this section and the
data differ, the data is in force.

**Engine** (docs/ENGAGEMENTS.md has the rules): attack patterns (VOLLEY, PIERCE, SWEEP, CLEAVE,
TRAMPLE; a heal's SWEEP heals the row), `damage_vs` and `resist_vs` by unit combat as damage
multipliers (and `damage_vs_large`, `damage_vs_guards`: `damage_vs_walls` until 2026-11-30), `armor`
and `armor_piercing`, `pursuit`, `heal_percent`, `target_preference`, `pass_percent`
(`round_percent`, by round, until 2026-11-29); the auto formation places two large units side by
side in a row of 4 lanes. Promotions take `damage_vs`, `resist_vs`, `armor`, `armor_piercing`,
`pursuit`: Bulwark and the Earth sphere have armor 5, Breacher armor piercing, and Witch Hunter,
Pikeman and the six class specialties `damage_vs`. The unit and promotion help lists them.

**Values** (tuned in the lab, 9 rounds; a class's change applies to its units whose rows are the
default unit's, a stat change to the default unit only):

| Unit (class) | Change |
|---|---|
| Archer (class) | damage +30% Melee (130% in the first pass until 2027-01-01) |
| Horseman (class) | damage +50% Adept, +50% Disciple, +50% Siege, +25% Archer |
| Hunter (class) | damage +75% Mounted, +50% Beast, +50% Animal, -25% Melee |
| Chariot (class) | cost 100; rows charge 2 trample / strike 1 / strike 1; resistance +50% Archer; armor 2 |
| War Elephant (class) | cost 100; rows charge 2 / strike 2 / strike 1; damage +50% Mounted |
| Adept (class) | speed 5; resistance +50% Archer; rows strike 1 / spell 1 pierce / spell 2 pierce |
| Catapult (class) | damage vs walls 100 (vs guards since 2026-11-30); damage vs large 100 |
| Champion (class) | armor 3; resistance +40% Mounted |
| Longbowman (class) | rows shoot 1 / shoot 2 volley / shoot 2 volley; damage +25% Melee, +50% Mounted |
| Horse Archer (class) | cost 150; withdrawal 25%; rows charge 2 / shoot 2 / shoot 1 |
| Mage (class) | speed 5; resistance +50% Archer; rows strike 1 / spell 1 pierce / spell 2 pierce |
| Assassin (class) | damage +50% Adept, +50% Disciple, +50% Archer, +50% Siege, -50% Melee; goes for Adept, Disciple first |
| Ranger (class) | cost 120; resistance +30% Archer; damage +75% Mounted, +50% Beast, +50% Animal, -25% Melee |
| Phalanx (class) | free Formation; armor 3; attack 90, defense 130 |
| Immortal (class) | resistance +50% Adept; attack 110; armor 4 |
| Berserker (class) | rows strike 2 cleave / strike 1 / strike 1; damage by pass (`pass_percent`) 110%/130%/150%; damage +25% Melee |
| Knight (class) | rows charge 2 trample / strike 1 / strike 1; damage +50% Adept, +50% Disciple, +50% Siege, +25% Archer |
| Paladin (class) | armor 2 |
| Beastmaster (class) | damage +75% Beast, +75% Animal |
| Crossbowman (class) | damage +75% Mounted; armor piercing |
| Marksman (class) | goes for Adept, Disciple first |
| Arquebus (class) | armor piercing |
| Cannon (class) | damage vs walls 100 (vs guards since 2026-11-30); damage vs large 100 |
| Archmage (class) | speed 4; resistance +50% Archer; rows strike 1 / spell 1 pierce / spell 2 pierce |
| Druid (class) | rows strike 1 / heal 2 sweep / heal 2 sweep |
| Disciple Empyrean, Disciple Fellowship Of Leaves, Disciple Octopus Overlords, Disciple Runes Of Kilmorph, Disciple The Ashen Veil, Disciple The Order | rows strike 1 / heal 2 sweep / heal 2 sweep; heal 60% |
| Priest Of Kilmorph, Priest Of Leaves, Priest Of The Empyrean, Priest Of The Order, Priest Of The Overlords, Priest Of The Veil, Priest Of Winter | rows strike 1 / heal 2 sweep / heal 2 sweep; heal 75% |
| High Priest Of Kilmorph, High Priest Of Leaves, High Priest Of The Empyrean, High Priest Of The Order, High Priest Of The Overlords, High Priest Of The Veil, High Priest Of Winter | rows strike 1 / heal 2 sweep / heal 2 sweep; heal 70% |
| Formation (promotion; a land unit cannot pick it since 2026-12-20) | damage +50% Mounted; resistance +50% Mounted |

Defines: ENGAGEMENT_HILLS_ATTACKER_PERCENT 85 (75 again since one-round battles, 2026-11-29:
docs/ENGAGEMENTS.md, "One round, half the HP"), ENGAGEMENT_SWEEP_PERCENT 50 (ENGAGEMENT_BOLT_PERCENT
80, back to 60 with the sphere spells)

Differences from the proposal, from the lab: the Hunter keeps one shot from the middle (two made
eight Hunters the best squad on every ground early); the Crusader gets no free Formation (it took
over the mid tier); the Champion resists mounted units (40%) and wears armor 3, so the mid tier has
an answer to Horse Archers; the Longbowman deals +50% to mounted units (and +25% to melee) in
volleys; casters get speed 5 (the Archmage 4) and a ward against arrows (50%), since they died
before acting; healers heal more (Disciple 60%, Priest 75%, High Priest 70% with its extra action),
in sweeps; the Arquebus keeps its accuracy; the bolt was 80% (from 60) until the sphere spells
below took its place, and is 60% again.

**What the lab measured** (measured before one-round battles, 2026-11-29: three rounds, twice the
HP; the change is known to move the mounted squads' weight, which the first-round charge carried,
and the defender's edge on hills; compact squad round robins per tech level, 57-70 squads at an
equal budget on open land, the best 16 and the best squad with each unit type on forest, hills and a
walled, fortified city after 3 turns of siege; 20 battles a matchup, both roles; the attacker's
mounted units in front, the defender in the auto formation). Squads that nothing beats by 2 standard
errors, per tech level and ground, before (2026-11-06, docs/ENGAGEMENTS.md: 40 to 60 battles a
matchup, the walled city without siege turns, heals and bombards not in the score) and after:

| Level | Open | Forest | Hills | Walls |
|---|---|---|---|---|
| Early before | 6 Horsemen, 2 Skirmishers | 8 Horsemen | 6 Horsemen, 2 Skirmishers (and 3 more) | 6 Axemen, 2 Skirmishers |
| Early after | 4 Horsemen, 4 Hunters | none | none | none |
| Mid before | 6 Horse Archers, 4 Archers | 2 Horse Archer squads | 3 Horse Archer squads | 4 Champions, 4 Fire II Mages |
| Mid after | none | 6 Champions, 2 Assassins; 3 Horse Archers, 2 Assassins, 2 Fire II Mages | none | 4 Champions, 2 Longbowmen, 2 Catapults |
| Late before | 4 Knights, 5 Arquebuses | 4 Fire II Archmages, 4 Paladins | 4 Beastmasters, 4 Knights | 4 Marksmen, 4 Paladins (and 1 more) |
| Late after | none | none | 2 each of Fire II Archmages, Knights, Marksmen, Phalanxes | 4 Fire II Archmages, 4 Phalanxes |

Equilibria after are mixes where they were single squads: early forest 4 Axemen and 4 Horsemen
(60%), 8 Hunters (32%), Horsemen with an Adept (8%); mid hills seven squads, Rangers, Champions,
Horse Archers, Fire II Mages, Assassins, Longbowmen and Priests among them; late open six.

Units in a squad of some ground's equilibrium (5% or more) or among its 5 best, after: early all
but the Catapult (and the obsolete Scout); mid all but the Chariot, War Elephant and Crusader (a
Mage has its place with Fire II); late all but the Champion and War Elephant (holdovers from
earlier tiers), the Cannon, the Berserker and Beastmaster (at the margin: they were in the
equilibria of earlier rounds) and the Archmage without Fire II. The siege engines' place is the
siege: with 3 turns of bombarding, the round robins' walled city has Catapults in a mid equilibrium
(4 Champions, 2 Longbowmen, 2 Catapults), and the siege runs of section 0 show squads with them
taking walled cities that squads without them do not.

**Measurement notes.** A side's HP lost is net of its healers' heals and counts a siege's bombard
damage before the assault (the lab counted neither before: healers looked worse than they were,
and siege engines got no credit for their bombards). The auto formation still places a second
charger behind the strikers (out of scope); the lab puts the attacker's mounted units in front.

**Casters' sphere spells** (the spells measured here are those of 2026-11-06; since 2026-12-20 a
sphere tier has at most one battle effect and several are summons that attack on their wizard's
orders, so Grave Touch, Battle Hymn, Bramble Snare, Nightfall and Quake are no longer a sphere's:
[Promotions and veterancy](PROMOTIONS.md), and the table in docs/ENGAGEMENTS.md, "Battle spells".
Measured before one-round battles, 2026-11-29: three rounds, twice the HP, every charm and hex cast
with a SPELL action, so "the charm costs a Fire action" and the opening action no longer hold: a
caster now opens with one charm or hex for no action; the owner's requests, 2026-11-06: adepts that
matter in a battle, battle spells beyond Fire II, sphere III and Wonder's roll). Every sphere I gave
an adept a battle spell: six damage spells (Fire, Air, Water, Nature, Sun, Death), a heal (Life) and
eleven charms and hexes (lever L16, built with them); several spheres II gave a mage a stronger one,
and every sphere III an archmage one more (Chaos III: Wonder, a roll of strong outcomes). (Today
Death I and Spirit I have map spells only.) Tuned in a marginal lab: a core squad (4 Axemen and 2
Archers early, 4 Champions and 2 Longbowmen mid) plus two of X, X each sphere's caster, the plain
bolt caster, or the core units again (and a Disciple or Priest); a round robin on open land and in a
forest, 30 battles a matchup, both roles (`battles_squads.py casters OUT`, then `ffh battles` and
`battles_meta.py meta early|mid`). After five rounds of numbers:

- Early (22 squads): every sphere's pair of adepts but Mind's (-0.5) does better against the
  field than the bolt pair (-2.4), from Law (+0.1) to Life (+5.4) and Spirit (+5.3); the
  equilibrium is Life, with Spirit 0.8 below it; 8 squads are undominated. Two more Axemen (-14.1)
  or Archers (-16.3) do worse than any pair of adepts, which cost 60 hammers more.
- Mid (16 squads): all nine sphere-II mage pairs are undominated but Water II (+4.9), from Death
  II (+8.3) to Life II (+12.9); the equilibrium is Ice II (67%), Earth II (23%) and Life II
  (11%). Mages with two sphere-I charms (Body and Enchantment, Law and Entropy) are below 0, the
  bolt mage at -9.7, two more Champions at -26.
- Late (25 squads, `battles_squads.py casters OUT open,forest late`: 4 Phalanxes and 2 Marksmen
  plus two Archmages with each sphere I to III, Fire I-II only, the bolt, and Fire III with Law I,
  Chaos III with Fire II, a High Priest, or the core units): every sphere-III pair but Body III
  (-1.5) and Metamagic III (-0.3) does better against the field than 0, all far above the Fire II
  pair (-17.0) and the bolt pair (-32.4); the best are Earth III (+16.9), Wonder (+14.9), Spirit
  III (+13.7) and Nature III (+13.6); the equilibrium is Nature III (86%), Wonder (12%) and Water
  III (3%); 10 squads are undominated. Two lessons on the way: a sweep is a weak pattern for a
  spell (a spell aims at the back row, where only the archmages stand), so the area spells
  splash; and a front-row sphere-I charm cost an archmage with a sphere-III spell its opening
  action (Fire III with Law I was 18 points below Fire III alone), hence the rule that a caster
  skips charms below its damage spell's tier.

**Does a caster do better knowing the spell?** (measured before one-round battles, 2026-11-29:
three rounds, twice the HP, each charm cast with a SPELL action, which it no longer costs; the
owner's question, 2026-11-06: a buff that a
caster does better without needs improving.) The spells lab (`battles_squads.py spells OUT`, then
`ffh battles --runs 40` and `battles_meta.py pairs OUT/pairs.json`) pairs, for every charm, hex
and heal of the spheres, casters that know it with the same casters that do not, at its tier
(adepts with a sphere I, mages with a sphere II, archmages with a sphere III; the squads' cores as
above) in two contexts: its sphere alone (against the caster without that promotion: the bolt,
or its sphere one tier lower) and next to Fire's damage spell of its tier (Firebolt, Fireball,
Firestorm: the charm costs a Fire action, the heal replaces one); against a field of 8 squads of
its tier, open and forest, attacking and defending (32 cells, 40 battles each). The result is the
mean change of the net share of HP, cell by cell. Before: Battle Hymn (+20 accuracy: +1.1 and
+0.5) was even in both contexts; next to Fire, Mend (-1.1), Bramble Snare (+0.2), Nightfall (-1.5)
and Restoration (+0.8) were even and Healing Light cost (-1.9, 2 standard errors below 0); Tremor
barely paid (+1.4). Accuracy and evasion alone are weak (most hits land already, and evasion does
nothing against spells, a large share of late damage); a heal replaces a damage spell as soon as
an ally lacks half of it. After the changes (docs/PORTING.md, "Buff spells that pay"), all 50
pairs pay (above 0 by 2 standard errors): early charms +3 to +8 in both contexts, Mend +9.5 alone
and +2.9 next to Firebolt; mid +4.8 to +18; late +9 to +39.

**Open:** the remaining unbeaten squads above, and what careers and one-round battles did to them
(the round robins here have not been run again); the auto formation's chargers; the engine levers
not built (interception beyond anti-flank and the Shieldbearer, a large unit's actions per lane);
the AI does not choose squads by these roles when it trains (`production::best_unit` weighs power;
only a tier-1 squad gets back-row units, and a back row past tier 1 was measured and not kept,
docs/AI_LOG.md), though it picks primaries its other units on the plot lack; a caster's damage type
chosen against each target's resistances.
