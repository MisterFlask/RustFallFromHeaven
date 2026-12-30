# Early units: recon in any row, sphere-I battle magic, trained creatures

**Status:** sections 1 and 2 (recon rows, sphere-I battle magic) were built on 2026-11-06 and the
tier-1 roots on 2026-11-29. Section 3 (trained creatures) and section 4 (covens) are not built and
await the owner. The document follows the owner's direction of 2026-11-06: more variety in the early
unit lineup, arcane units that matter before Sorcery, recon units that fight from the front and the
back (the Ogre Battle 64 Valkyrie pattern), and trained creatures, which also bring large units
early. Values marked **(default)** are proposals for points the owner has not decided.

## 0. Why

**The lineup.** Before tier 3, the units most civilizations train are the Warrior, the Scout, the
Slinger, the Mystic and the Mender (tier 1), and the tier-2 melee unit (Axeman, or the Swordsman
that replaces it for seven civilizations), the Archer, the Horseman, the Chariot, the Hunter, the
Adept, the six disciples and the Catapult (tier 2). The Slinger, Mystic and Mender are the tier-1
roots of 2026-11-29 below; the Skirmisher, an early national archer added on 2026-11-06, was removed
that day. When this was written the melee, recon and beast units all fought the same way, so a
Hunter was an Axeman with other promotions (section 1 answered it).

**Arcane.** When this was written, no sphere-I spell reached a battle: each was a map spell, the
first battle spells were sphere II's Fireball and Maelstrom, and every Adept cast the same magic
bolt (60%, one target) whatever mana its civilization held. Only four effects cast on the map first
carried into a battle (Enchanted Blade, Dance of Blades, Rust and Courage). Section 2 answered it.

**Large units** (2 slots, 150% HP: 90 for most, the War Elephant 75) exist, but early ones are rare:
the Luchuirp's Wood Golem and Mud Golem, and the War Elephant.

**Production.** Early cities have no spare production: in 8 AI games on master (2026-11-06), no city
was on Build Wealth, Research or Culture through turn 300 (1% at turns 350-400, 4% at 450). So these
units are for variety, not a hammer sink. Where a unit below is national, the limit (this game's
rule since 2026-11-06: up to the limit at the normal cost, then 500% each) works as a count limit
early; the 500% copies become a sink only later.

## 1. Recon units fight from any row

**Built** (2026-11-06), without a new role: the owner's decision removed roles altogether, and
each unit type now has its own rows and rank preference (`engage_rows`, `engage_row_order`;
docs/ENGAGEMENTS.md). The 20 recon unit types that do not stab strike twice from the front, shoot
once from the middle and once from the rear, and prefer the middle row, then the front, then the
rear (docs/PORTING.md, "Changes from FFH2"). The assassins (recon with Marksman) keep their stabs.

## 2. Sphere-I battle magic

**Built** (2026-11-06, the owner's request: adepts that matter in a battle, and battle spells beyond
Fire II). The spells as they are now, sphere by sphere, are in docs/ENGAGEMENTS.md ("Battle
spells"); the lab that tuned them is in docs/UNIT_ROLES.md section 9. The rules it settled:

- A sphere's damage spell takes the place of the magic bolt: 120 at one target (Firebolt, Flare,
  Thornlash), Shock 80 in a VOLLEY, Wave 70 in a PIERCE. The proposal's 80 was barely better than
  the bolt.
- A charm (the caster's side) or hex (the enemy's) names its rows, the front row or the whole side,
  and lasts the battle. A caster casts one as the battle opens, for no action (the highest sphere
  first, none below its damage spell's tier; the owner's decision, 2026-11-29: before, it cast each
  it knew with a SPELL action). Its actions are then its damage spell, or its heal when an ally is
  hurt enough.
- Charms are stat changes of their own (damage dealt and taken, accuracy, evasion, crit, speed), not
  the promotions' `stat_changes`.
- The map buffs a battle charm replaced (Enchanted Blade, Rust, Dance of Blades, Blur, Slow and
  others) are Wonder's only since 2026-12-08, and Haste, Courage, Loyalty and Fair Winds are auras
  (docs/PORTING.md, "Spells without micromanagement").

At first every sphere I had a battle effect. Since 2026-12-20 a sphere gives at most one battle
effect a tier, summons included, and a caster chooses two spheres (docs/PROMOTIONS.md, "Arcane
careers"). Death I and Spirit I have none: their Grave Touch and Battle Hymn, and Earth's Quake,
Nature's Bramble Snare and Shadow's Nightfall, are no sphere's spells now. Death Grip and Frost
Lance are the attacks of the Spectre and the Ice Elemental their casters bind.

Proposed and not built: Earth's Wall of Stone as a Sentinel in front of the caster's lane (Sentinels
themselves were replaced by city guards on 2026-11-30, docs/SIEGES.md; Earth I is the hex Tremor),
Death's Raise the Fallen (the first unit to fall rises as a Skeleton), Mind's Daze as an enemy's
action denied (it is -10 accuracy on the enemy side), a certain knock-back for Wave, no knock-back
under Hold the Line, and immunity to Fear in Spirit's charm. Of the engine pieces, a spell's own
power and pattern (E1), charms and hexes (E2) and an arcane caster that heals (E4) were built;
summons in battle (E3) came in another form, the bound summon (docs/ENGAGEMENTS.md, "Summons"); an
enemy's action denied (E5) was not.

**AI:** battle spells cast themselves. The AI counts a caster with any battle spell as one that
marches with the army, and values each battle-only spell a sphere opens the same (as Fireball's old
missile, `magic::spell_worth`).

## Tier-1 roots (built 2026-11-29)

**Why.** Until then only the melee line (Warrior) and the recon line (Scout) had a tier-1 unit; the
Archer, the Adept and the Disciples start at tier 2, each behind a tech and a building. So an early
squad (3 by 3, then 5 places from the start) could only be Warriors and Scouts. The archer, arcane
and disciple lines got a tier-1 root, and the Scout a job. The numbers were measured in the battle
lab against a fourth and fifth Warrior (under two-round battles, before the HP was halved on
2026-11-29); they are first values, to be tuned. The table's HP is the halved one.

| Unit | Class | Combat | Cost | Building | HP / ATK / DEF / MAG / MDEF / ACC / EVA / CRIT / SPD | Rows (front / middle / rear), rank order | Levers | Upgrades to |
|---|---|---|---|---|---|---|---|---|
| Militia | `UNITCLASS_MILITIA` | Melee | -1 (starting squad only) | — | 60 / 20 / 20 / 0 / 15 / 90 / 0 / 10 / 4 | 2 strike / 1 strike / 1 strike; front, middle, rear | — | Warrior |
| Slinger | `UNITCLASS_SLINGER` | Archer | 20 (25 until 2026-12-30) | none | 40 / 25 / 20 / 0 / 18 / 95 / 5 / 10 / 4 | 1 shoot / 2 shoot / 2 shoot; middle, rear, front | +30% damage to melee | Archer |
| Mystic (`UNIT_APPRENTICE`) | `UNITCLASS_APPRENTICE` | Adept | 30 | Elder Council | 35 / 30 / 15 / 33 / 37 / 90 / 5 / 5 / 5 (the Adept's) | 1 strike / 1 spell PIERCE / 2 spell PIERCE; rear, middle, front | 50% less damage from archers | Adept |
| Mender (`UNIT_NOVICE`) | `UNITCLASS_NOVICE` | Disciple | 30 | Herbalist | 35 / 20 / 10 / 0 / 25 / 90 / 5 / 5 / 3 (the Lightbringer's) | 1 strike / 2 heal SWEEP / 2 heal SWEEP; middle, rear, front | heal 45% (the Disciples' 60) | the six Disciples |
| Scout (changed) | `UNITCLASS_SCOUT` | Recon | 25 | none | as before | as before | +75% damage to adepts and disciples, which it targets first | as before |

**Names and buildings** (the owner's decisions, 2026-12-01). The Apprentice was renamed **Mystic**
and needs an Elder Council (the Calabim lack one and train no Mystics); the Novice was renamed
**Mender**, and it and the Lightbringer need a Herbalist; the Slinger needs nothing. The **Militia**
was added for starting squads (docs/START.md) and is never trained. The internal ids stay
(`UNIT_APPRENTICE`, `UNIT_NOVICE`). Every root has tier 1, 1 move, no tech, no resource, and no
instance limit.

- **Slinger.** None of the Archer's extras: no first strike, no city or hills defence, no defensive
  strike, no first-pass bonus (`pass_percent`). The Warrior keeps both its upgrades (Archer,
  Axeman), and the Scout its own (Hunter, Horseman). The Khazad's and the Luchuirp's Archer is the
  Dwarven Slinger, so their Slinger upgrades to it (two "Slinger" names on one line: the unit card
  names the Dwarven Slinger as the upgrade).
- **Mystic.** It has no Channeling I, so it knows no sphere: it casts the magic bolt in battle
  (`ENGAGEMENT_BOLT_PERCENT`, 60, a PIERCE from its rows). It keeps the levels it earns and chooses
  no career until it upgrades to an Adept, which has Channeling I
  ([docs/PROMOTIONS.md](PROMOTIONS.md)); its experience carries through the upgrade
  (`MAX_EXPERIENCE_AFTER_UPGRADE` 999). The Patrians' rule that makes their casters level-3
  channelers skips it, and the Balseraphs' Create Puppet needs Channeling I (`promotion_prereq1`),
  so it cannot cast that either. No `free_xp` (no experience each turn). What still reaches it as a
  unit of the Adept unit combat: the Cave of Ancestors' starting experience per mana (a building's,
  like a Training Yard's), a lair's Spellstaff, the Scout's and the Assassin's preference for it and
  the Horseman's bonus against it.
- **Mender** (not "Acolyte": that is the Order's Disciple). No religion: it spreads none, is no
  missionary, and has no free Medic. It upgrades to a Disciple only where its owner could train that
  Disciple: `unit_upgrade_refusal` asks `city_can_upgrade` of a city in reach, which needs the
  Disciple's tech and its religion in that city (`plot_train_refusal`), so a Grigori (who cannot
  research the religion techs) or a player without the religion never upgrades one. **The
  Lightbringer is the Malakim's Mender**: FFH2's `UNITCLASS_LIGHTBRINGER` is gone and
  `UNIT_LIGHTBRINGER` is the Malakim's unit of `UNITCLASS_NOVICE` (as the Beastman is the Doviello's
  Warrior), with the Mender's rows, heal and cost (30), its name, Sentry, its upgrades and its place
  among the Malakim's starting units. Nothing in the code named the old class, only the data (the
  civilizations' and the cards' civilizations' `units` lists), so the move was clean.
- **Scout.** Every tier-1 Scout-class unit with the Scout's rows: the Scout, the Goblin, the
  Scorpion Clan's Goblin. (Since 2026-12-27 the Clan's Slinger is the Goblin Slinger, docs/PORTING.md.)

**Who trains them.** Every playable civilization and every civilization the cards found, with three
exceptions: the Grigori no Mender (agnostic, as they have no Disciple: `units` sets the class to
NONE); the Mercurians none of the three (they have no Warrior and no Scout either); the barbarians
the Slinger only (they have no Adept and no Disciple). The Infernals have their Warrior and Scout,
so they train the Slinger and the Mystic (their Mystic upgrades to their Adept, the Imp; the
Doviello's and the Clan of Embers' to the Shaman), but no Mender, since they cannot build a
Herbalist. The Calabim train no Mystic (no Elder Council).

**AI** (not gated on it, CLAUDE.md). `power` and `asset`: the Slinger 3 and 1 (the Warrior's, at its
cost), the Mystic 3 and 2, the Mender 2 and 1 (the Lightbringer's). Its unit choice
(`production::best_unit`, power squared per build turn) never picks one: each is weaker than the
Warrior by the attack or city defence it weighs, at the same or a higher cost (the Mystic's
`ai_weight` of -1 breaks the tie of equal attack and equal build turns for the Warrior), so the
Warrior stays its defender and attacker. `production::attacker_unit` trains them for the back
places: while the best attacker is tier 1, the attackers past the first half of each squad's places
(alive and in training; the third of three, the fourth and fifth of five, by the owner's squad size
since 2026-12-02) are the tier-1 back-row unit the player has fewest of, with the attack AI, so they
march with the Warriors and the auto formation stands them behind (the cheapest first on a tie: the
Slinger). Not the Mender or the Lightbringer since 2026-12-05: a healer deals no damage from the
back rows, and three Warriors with two Menders beat five Warriors 22.8% of the time in the battle
lab (docs/AI_LOG.md, "The tier-1 back row without healers"). The Mystic's default AI is the attack
AI (not `UNITAI_MAGE`), and `magic::arcane` leaves it out, so it is no spared caster. At the build
(2026-11-29), seeds 1-6, 6 civilizations, small map (`ffh stats`, telemetry `built_unit`), against
the base: by turn 50, 113 Warriors (base 112), 2 Slingers and 1 Apprentice; by turn 100, 244
Warriors (base 248), 8 Slingers, 2 Apprentices, no Novice. The AI rarely has four attackers alive
before turn 100 (its Warriors are mostly garrisons), so the back places seldom come up.

## 3. Trained creatures (not built)

Creatures are trained like units, from two sources: mana nodes and wild habitats. They are national
units, so they follow the owner's rule for those (2026-11-06, made with the Skirmisher): above their
tier's curve, with no upgrade; the defaults below are set that way, in FFH2's strength (a tier-2
unit is strength 4 for 60 hammers; a creature is 5 for 70, a large one 8 for 120). A built one would
need a stat sheet (docs/UNIT_STATS.md). They reuse existing art (each is a new unit type whose
sprites and key poses come from an existing unit through the client's aliases, `UNIT_ALIASES` in
`iso.js`). Several are large: this is the early route to large units.

### 3.1 Mana-bound creatures

- A city with a node of a mana type in its radius trains that mana's creature once the node's school
  tech is known (default). The four schools each cost 640 beakers after Knowledge of the Ether, so
  creatures come well before Sorcery.
- **National, priced.** A player trains as many at the normal cost as it has nodes of that mana
  (default: its own nodes, not traded mana). Each one past that costs 500%. They are not casters, so
  their limit is a price, not a hard limit.
- Each is a new unit type: the summoned creature keeps its own numbers.
- Since 2026-11-29 mana needs no node: a raw mana source counts from its technology
  (docs/PORTING.md, "Mana needs no node"). "A node" below and in section 5 would be a mana source.

| Mana (school) | Creature (art) | Size | Strength (default) | Cost (default) |
|---|---|---|---|---|
| Air (Elementalism) | Air Elemental | 1 | 5 | 70 |
| Earth (Elementalism) | Earth Elemental | large | 8 | 120 |
| Fire (Elementalism) | Fire Elemental | 1 | 5 | 70 |
| Water (Elementalism) | Water Elemental | 1 | 5 | 70 |
| Chaos (Necromancy) | Chaos Marauder | 1 | 5 | 70 |
| Death (Necromancy) | Skeleton (2 per training) | 1 | 3 | 70 |
| Entropy (Necromancy) | Pit Beast | 1 | 5 | 70 |
| Shadow (Necromancy) | Mistform | 1 | 5 | 70 |
| Body (Alteration) | Flesh Golem | large | 8 | 120 |
| Enchantment (Alteration) | Wood Golem | large | 8 | 120 |
| Nature (Alteration) | Treant | large | 8 | 120 |
| Law (Divination) | Einherjar | 1 | 5 | 70 |
| Sun (Divination) | Aurealis | 1 | 5 | 70 |
| Life, Mind, Spirit (Divination) | none with art yet | | | |

### 3.2 Beasts

- A city with a Hunting Lodge trains the beasts whose habitat is in its radius (default). The
  Hunting Lodge already unlocks the recon units.
- National, priced: 4 of each at the normal cost (default), then 500%.
- FFH2's animals carry the barbarian-animal flag (they cannot enter borders and so on), so trained
  beasts are new unit types (unit combat BEAST) that reuse the animals' art.

| Habitat in the radius | Beast (art) | Size | Strength (default) | Tech (default) | Cost (default) |
|---|---|---|---|---|---|
| Forest | Wolf Pack | 1 | 4 | Hunting | 50 |
| Forest or tundra | Bear | 1 | 5 | Hunting | 70 |
| Jungle | Tiger | 1 | 5 | Hunting | 70 |
| Jungle | Gorilla | 1 | 5 | Hunting | 70 |
| Desert | Scorpion | 1 | 5 | Hunting | 70 |
| Ivory | Elephant | large | 9 | Animal Handling | 120 |
| Hills | Hill Giant | large | 9 | Animal Handling | 120 |
| Mountains | Griffon | 1 | 6 | Animal Handling | 80 |

**Engine:**

- A national limit from a count (the player's nodes of a mana), a new unit class key; otherwise the
  class's `max_player_instances`.
- A training prerequisite "in the city's radius" (a mana node, a feature, a terrain, a bonus);
  FFH2's prerequisites read the city's trade network, not its radius.
- The client's art aliases.
- **AI:** none expected beyond the rules allowing it: its unit choice (power squared per build turn)
  picks a creature when it is the best unit for the job, and it weighs a
  national unit at the over-limit price once its units alive and in production fill the limit.

## 4. Covens (later)

Several Adepts with the same sphere-I spell in one stack cast that sphere's sphere-II effect
together (three Fire-I Adepts: a Fireball). Early magic gets a route through numbers instead of
tech, and it is the nearest thing to an early hammer sink. It is the costliest piece: counting
casters in a stack, combining them in a battle, and an AI that stacks them.

## 5. Open questions for the owner

1. (Decided and built: recon rows 2 strike / 1 shoot / 1 shoot, preferring the middle row.)
2. (Built: sphere-I damage at 120 on one target, Shock and Wave less with a pattern; section 2.)
3. (Built: each charm or hex names its rows, the front row or the whole side; section 2.)
4. (Built with the differences section 2 gives.)
5. Creatures: the list; Enchantment's Wood Golem is also the Luchuirp's own unit (Sculptor's
   Studio): keep both, or give Enchantment another creature.
6. A mana creature's limit: the player's own nodes, or every source of that mana including trade?
7. Where a creature is trained: only a city with the node or habitat in its radius (a city
   identity from the map), or any city once the player has the mana?
8. Life, Mind, Spirit (and Ice, Metamagic): creatures need new art.

## 6. Build order

1. Recon rows and rank preference (built 2026-11-06).
2. E1 and E2 (built 2026-11-06).
3. Beasts and mana-bound creatures (new unit types, the limit from a count, the radius
   prerequisite, art aliases).
4. E3 to E5 (the other spheres): E4 built 2026-11-06; E3 as bound summons (section 2).
5. Covens.

Each step is a rules change, recorded in docs/PORTING.md ("Changes from FFH2").
