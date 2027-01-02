# ATK - DEF combat (prototype)

Status: a prototype on a branch, not merged (2027-01-02). The battle rules, data and generator work;
player-facing text, the unit card, tests and docs/UNIT_STATS.md still describe the ratio formula.

## The rule

**Damage = ATK - DEF, at least 5.** Spells: MAG - MDEF, at least 5. Then a crit (150%), a halving
(splash, patterns, shots into a city or forest), the spell's power and resistance, a career's own
damage bonus, and luck (80 to 120%).

Bonuses add to ATK or DEF before the subtraction:

| Was | Is |
|---|---|
| Each 10% of attack or defence (fortification, city defence, promotions) | 1 point |
| 10 points on the old sheet (Bronze Weapons) | 2 ATK |
| A matchup's +30% damage | +6 ATK |
| A charge; uphill; a defender's shot from hills | +10; -5; +5 ATK |
| Armor | part of DEF |
| Ignores armor (Breacher, Crossbowman, Arquebus, Flurry) | ignores half of DEF |
| A city guard's growth with its city's defence | HP only |

## Design

- **DEF says what a unit is, not how advanced it is**: robes 2 to 4, light 5 to 8, a soldier 10, armor
  12 to 16, a wall of shields or iron 18 to 20. Tiers and levels raise ATK and HP. An even fight
  takes three hits at every tier.
- **Hits.** Most units strike twice. Siege engines, heavy cavalry, ogres, giants and golems strike once
  for about one and a half times the damage; goblins, slingers, horse archers, berserkers, Monks
  and wolves strike three times for about 70%. (A tier 4 unit has one action more.)
- **Levels** give ATK and HP. DEF comes once, with the archetype. A level's ATK counts on each blow,
  so a one-hit unit gets 150% of it and a three-hit unit 70% (`attack_growth`). Without that,
  three-hit Monks went from -17 to +6 net HP% against Champions between levels 1 and 10.

| Career (by its rule) | ATK a level | HP a level | Once |
|---|---|---|---|
| Juggernaut | +1 | +20% |  |
| Bulwark | +1 | +15% | +5 DEF |
| Duelist | +1.5 | +15% | +20 evasion against melee (was 12) |
| Mauler | +2 | +14% |  |
| Harpoonist | +1.5 | +12% |  |
| Abductor | +1.5 | +14% |  |
| Witch Hunter | +1.5 | +15% | +6 MDEF |
| Pikeman | +1.5 | +15% | +2 DEF |
| Berserker | +2.5 | +18% | -3 DEF |
| Marksman | +2.5 | +10% |  |
| Skirmisher | +1.5 | +16% |  |
| Breacher | +1.5 | +13% |  |
| Reaper | +2 | +11% |  |
| Fusillade | +1.5 | +12% |  |
| Physician | +1 | +18% | +4 MDEF |
| Own | +1.5 | +15% |  |
| Sphere | +1 | +12% |  |

ATK is for a two-hit unit. MAG is +2 a level for a sphere (Fire +2.5) and +1 for the others.
Body and Nature give 8 points more HP a level. Accuracy, evasion and crit growth are unchanged.

## Evasion

Chance to hit = accuracy - evasion, less 10 for a shot and 15 for a bombardment, from 5 to 100%.
Evasion takes the same share of every blow, whatever its size; DEF takes the same HP off each. One
DEF is worth about 3 evasion against a 30-damage blow, 4 to 5 against 20 and 6 against 14. So evasion is
the answer to few big hits, and DEF to many small ones. Spells ignore evasion.

Archers have the HP of a melee unit of their tier and, for it, three quarters of the blow (one-shot
archers keep theirs): fewer fall in an archer mirror: 30% of Archers (52% before), 33% of Longbowmen (65%), 58% of Marksmen (69%).

## Measured

The figures below are from before the archers and the Duelist were changed.

`ffh battles`, old rules against new; net HP% is the enemy's HP lost less one's own.

- 235 squad-against-squad cells within a tier: correlation 0.85, mean difference 5.5 points. Units
  lost per battle by tier: 26, 28, 26, 41% before; 26, 27, 25, 41% now.
- One tier ahead, 5 against 5: Axemen on Warriors +12 (was +12), Champions on Axemen +33 (+33),
  Immortals on Champions +35 (+28).
- Level 4 squad on level 1: +55 (+49); level 10: +89 (+83). A level 10 tier 2 squad on a level 1
  tier 4 squad: +48 (+31).
- Hits against DEF, equal otherwise (ATK 40, 30, 24; HP 60):

| Target's DEF | 1 hit | 2 hits | 3 hits |
|---|---|---|---|
| 2 | +14 | +15 | +20 |
| 6 | +11 | +8 | +6 |
| 10 | +4 | 0 | -5 |
| 14 | -4 | -9 | -17 |
| 18 | -8 | -20 | -27 |
| 22 | -16 | -28 | -30 |

- Level 4 on Bulwark Phalanxes fortified in a city with City Garrison I to III: Berserkers -46 (-18),
  Immortals -42 (-39), Ogre Warchiefs -21 (-30), Breacher Immortals +27 (+8).
- Archetype lab (`battles_primaries.py`): the spread of the averages is 5.2 over the nine classes
  (6.4 before).
- 20 AI games of 150 turns each way: no crash; cities taken from civs 8.4 (8.8), wars 4.9 (4.4), civs
  eliminated 0.65 (0.75), all within noise.

## Open

- Juggernaut's 30-damage limit cancels most of a one-hit unit's blow, more so at high levels.
- The old `stats` attack and defence stay as the unit's rating: Force, the AI's estimates and the
  rules that read a rating use them. ATK less 10, times HP, tracks it and could replace it.
- 72 tests of `ffh-battle`, `ffh-core` and `ffh-data` fail, mostly named for the old numbers; they have
  not been gone through one by one. `ffh-play`'s have not been run.

## Sheets

Written by `tools/subtractive_stats.py SRC data`, `SRC` being the `data` of commit 060791c7.

| Unit | Tier | Hits | HP | ATK | DEF | MAG | MDEF |
|---|---|---|---|---|---|---|---|
| Baby Spider | - | 3 | 48 | 20 | 8 | - | 4 |
| Bear | - | 2 | 74 | 32 | 8 | - | 3 |
| Elephant | - | 1 | 139 | 52 | 8 | - | 2 |
| Polar Bear | - | 2 | 74 | 32 | 8 | - | 3 |
| Apprentice | 1 | 2 | 33 | 27 | 2 | 28 | 11 |
| Beastman | 1 | 2 | 59 | 27 | 8 | - | 6 |
| Bloodpet | 1 | 2 | 59 | 27 | 8 | - | 6 |
| Caravan | 1 | 2 | 52 | 10 | 10 | - | 10 |
| Freak | 1 | 2 | 59 | 27 | 8 | - | 6 |
| Frostling | 1 | 2 | 48 | 24 | 8 | - | 7 |
| Goblin | 1 | 3 | 56 | 20 | 5 | - | 5 |
| Goblin Scorpion Clan | 1 | 3 | 56 | 20 | 5 | - | 5 |
| Goblin Slinger | 1 | 3 | 55 | 18 | 5 | - | 5 |
| Gorilla | 1 | 2 | 69 | 29 | 8 | - | 3 |
| Lightbringer | 1 | 2 | 27 | 24 | 4 | - | 11 |
| Lion | 1 | 2 | 59 | 27 | 8 | - | 4 |
| Loki | 1 | 2 | 43 | 24 | 10 | - | 8 |
| Manes | 1 | 2 | 43 | 24 | 10 | - | 8 |
| Militia | 1 | 2 | 48 | 24 | 8 | - | 6 |
| Mud Golem | 1 | 1 | 64 | 10 | 10 | - | 8 |
| Novice | 1 | 2 | 27 | 24 | 4 | - | 11 |
| Palace Guard | 1 | 2 | 43 | 28 | 14 | - | 13 |
| Palisade Guard | 1 | 2 | 59 | 27 | 8 | - | 6 |
| Scout | 1 | 2 | 48 | 24 | 8 | - | 7 |
| Skeleton | 1 | 3 | 56 | 20 | 5 | - | 3 |
| Slinger | 1 | 3 | 55 | 18 | 6 | - | 6 |
| Tiger | 1 | 2 | 69 | 29 | 8 | - | 3 |
| Town Guard | 1 | 2 | 48 | 24 | 8 | - | 6 |
| Warrior | 1 | 2 | 59 | 27 | 8 | - | 6 |
| Wolf | 1 | 3 | 48 | 20 | 8 | - | 4 |
| Adept | 2 | 2 | 34 | 27 | 2 | 29 | 11 |
| Adventurer | 2 | 2 | 45 | 23 | 10 | - | 8 |
| Archer | 2 | 2 | 60 | 25 | 6 | - | 7 |
| Archer Scorpion Clan | 2 | 2 | 60 | 25 | 6 | - | 7 |
| Auric | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Axeman | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Barnaxus | 2 | 1 | 101 | 43 | 10 | - | 8 |
| Battering Ram | 2 | 2 | 32 | 18 | 2 | - | 0 |
| Boar Rider | 2 | 2 | 50 | 31 | 8 | - | 8 |
| Catapult | 2 | 1 | 41 | 40 | 2 | - | 0 |
| Centaur | 2 | 2 | 50 | 31 | 8 | - | 8 |
| Centaur Charger | 2 | 1 | 39 | 45 | 12 | - | 10 |
| Chaos Marauder | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Chariot | 2 | 1 | 39 | 45 | 12 | - | 10 |
| Chariot Scorpion Clan | 2 | 1 | 39 | 45 | 12 | - | 10 |
| Disciple Empyrean | 2 | 2 | 31 | 27 | 4 | - | 12 |
| Disciple Fellowship Of Leaves | 2 | 2 | 31 | 27 | 4 | - | 12 |
| Disciple Octopus Overlords | 2 | 2 | 31 | 27 | 4 | - | 12 |
| Disciple Runes Of Kilmorph | 2 | 2 | 31 | 27 | 4 | - | 12 |
| Disciple The Ashen Veil | 2 | 2 | 31 | 27 | 4 | - | 12 |
| Disciple The Order | 2 | 2 | 31 | 27 | 4 | - | 12 |
| Diseased Corpse | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Divided Soul | 2 | 2 | 66 | 30 | 8 | - | 8 |
| Drown | 2 | 2 | 52 | 27 | 10 | - | 8 |
| Dwarven Slinger | 2 | 3 | 60 | 21 | 6 | - | 7 |
| Dwarven Soldier Runes | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Fawn | 2 | 2 | 66 | 30 | 8 | - | 8 |
| Flagbearer | 2 | 2 | 68 | 32 | 10 | - | 8 |
| Frostling Archer | 2 | 2 | 60 | 20 | 6 | - | 7 |
| Frostling Wolf Rider | 2 | 3 | 44 | 23 | 8 | - | 7 |
| Giant Spider | 2 | 2 | 66 | 30 | 8 | - | 3 |
| Gilden | 2 | 2 | 60 | 27 | 6 | - | 7 |
| Goblin Archer | 2 | 2 | 60 | 25 | 5 | - | 6 |
| Goblin Brawler | 2 | 3 | 75 | 24 | 5 | - | 3 |
| Hellhound | 2 | 2 | 58 | 27 | 8 | - | 8 |
| Hill Giant | 2 | 1 | 111 | 48 | 12 | - | 7 |
| Horseman | 2 | 2 | 50 | 31 | 8 | - | 8 |
| Hunter | 2 | 2 | 66 | 30 | 8 | - | 8 |
| Imp | 2 | 2 | 34 | 27 | 2 | 29 | 11 |
| Javelin Thrower | 2 | 2 | 60 | 27 | 6 | - | 7 |
| Lion Pride | 2 | 3 | 66 | 24 | 8 | - | 3 |
| Lizardman | 2 | 2 | 66 | 30 | 8 | - | 8 |
| Lucian | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Moroi | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Muirin | 2 | 2 | 52 | 27 | 10 | - | 8 |
| Orthus | 2 | 2 | 68 | 32 | 10 | - | 8 |
| Puppet | 2 | 2 | 45 | 23 | 10 | - | 8 |
| Puppet Loki | 2 | 2 | 45 | 23 | 10 | - | 8 |
| Pyre Zombie | 2 | 2 | 52 | 27 | 10 | - | 8 |
| Radiant Guard | 2 | 2 | 48 | 30 | 14 | - | 12 |
| Rantine | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Ratha | 2 | 2 | 44 | 33 | 8 | - | 7 |
| Ravenous Werewolf | 2 | 3 | 61 | 26 | 12 | - | 8 |
| Saverous | 2 | 2 | 68 | 32 | 10 | - | 8 |
| Scorpion | 2 | 2 | 66 | 30 | 8 | - | 3 |
| Shaman | 2 | 2 | 34 | 27 | 2 | 29 | 11 |
| Sons Of Asena | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Swordsman | 2 | 2 | 60 | 30 | 10 | - | 8 |
| Trebuchet | 2 | 1 | 45 | 46 | 2 | - | 0 |
| Wall Guard | 2 | 2 | 58 | 27 | 8 | - | 9 |
| Wolf Pack | 2 | 3 | 58 | 22 | 8 | - | 4 |
| Wolf Rider | 2 | 3 | 50 | 25 | 8 | - | 8 |
| Wolf Rider Scorpion Clan | 2 | 3 | 50 | 25 | 8 | - | 8 |
| Wood Golem | 2 | 1 | 101 | 46 | 12 | - | 10 |
| Alazkan | 3 | 2 | 32 | 37 | 4 | - | 5 |
| Angel | 3 | 2 | 61 | 30 | 10 | - | 8 |
| Assassin | 3 | 2 | 30 | 34 | 4 | - | 5 |
| Azer | 3 | 2 | 55 | 26 | 10 | - | 8 |
| Bambur | 3 | 2 | 67 | 32 | 10 | - | 8 |
| Battlemaster | 3 | 2 | 72 | 34 | 14 | - | 8 |
| Boarding Party | 3 | 2 | 65 | 32 | 14 | - | 9 |
| Camel Archer | 3 | 3 | 60 | 28 | 8 | - | 8 |
| Centaur Archer | 3 | 3 | 60 | 28 | 8 | - | 8 |
| Chalid | 3 | 2 | 42 | 36 | 4 | - | 16 |
| Champion | 3 | 2 | 72 | 34 | 14 | - | 8 |
| Chanter | 3 | 2 | 30 | 34 | 4 | - | 5 |
| Crusader | 3 | 2 | 67 | 34 | 12 | - | 10 |
| Demagog | 3 | 2 | 67 | 32 | 10 | - | 8 |
| Devout | 3 | 2 | 73 | 32 | 8 | - | 8 |
| Disciple Of Acheron | 3 | 2 | 36 | 26 | 2 | 29 | 10 |
| Donal | 3 | 2 | 80 | 36 | 10 | - | 8 |
| Dragon Slayer | 3 | 2 | 72 | 34 | 14 | - | 8 |
| Duin | 3 | 2 | 96 | 42 | 12 | - | 6 |
| Einherjar | 3 | 2 | 55 | 26 | 10 | - | 8 |
| Firebow | 3 | 2 | 72 | 27 | 6 | - | 7 |
| Flesh Golem | 3 | 1 | 110 | 47 | 10 | - | 8 |
| Fyrdwell | 3 | 3 | 60 | 28 | 8 | - | 8 |
| Gaelan | 3 | 2 | 38 | 34 | 2 | 37 | 12 |
| Gargoyle | 3 | 2 | 72 | 38 | 14 | - | 12 |
| Ghost | 3 | 2 | 30 | 34 | 4 | - | 5 |
| Gibbon | 3 | 2 | 40 | 32 | 2 | 35 | 13 |
| Goblin Chariot | 3 | 1 | 47 | 50 | 12 | - | 10 |
| Greater Werewolf | 3 | 3 | 96 | 32 | 12 | - | 6 |
| Griffon | 3 | 2 | 66 | 30 | 8 | - | 4 |
| Grigori Medic | 3 | 2 | 61 | 30 | 10 | - | 8 |
| Guardian Vines | 3 | 2 | 92 | 39 | 10 | - | 8 |
| Guybrush | 3 | 2 | 80 | 36 | 10 | - | 8 |
| Harlequin | 3 | 2 | 79 | 34 | 8 | - | 8 |
| Horse Archer | 3 | 3 | 60 | 28 | 8 | - | 8 |
| Ice Elemental | 3 | 2 | 49 | 22 | 10 | - | 9 |
| Illusionist | 3 | 2 | 38 | 30 | 2 | 32 | 12 |
| Iron Golem | 3 | 1 | 124 | 56 | 18 | - | 12 |
| Kithra | 3 | 2 | 68 | 39 | 8 | - | 8 |
| Lizardman Assassin | 3 | 2 | 30 | 34 | 4 | - | 5 |
| Lizardman Ranger | 3 | 2 | 86 | 36 | 8 | - | 8 |
| Longbowman | 3 | 2 | 72 | 27 | 6 | - | 7 |
| Losha | 3 | 2 | 80 | 36 | 10 | - | 8 |
| Lunatic | 3 | 3 | 74 | 28 | 5 | - | 3 |
| Mage | 3 | 2 | 38 | 30 | 2 | 32 | 12 |
| Magnadine | 3 | 2 | 82 | 43 | 8 | - | 8 |
| Mary | 3 | 2 | 73 | 34 | 10 | 37 | 8 |
| Mercenary | 3 | 2 | 67 | 32 | 10 | - | 8 |
| Mercenary Mounted | 3 | 2 | 55 | 33 | 8 | - | 8 |
| Mimic | 3 | 2 | 65 | 32 | 14 | - | 9 |
| Mobius Witch | 3 | 2 | 38 | 30 | 2 | 32 | 12 |
| Mokka | 3 | 2 | 43 | 34 | 2 | 37 | 14 |
| Monk | 3 | 3 | 79 | 27 | 8 | - | 6 |
| Nightwatch | 3 | 2 | 72 | 22 | 6 | - | 6 |
| Nyxkin | 3 | 3 | 60 | 28 | 8 | - | 8 |
| Ogre | 3 | 1 | 87 | 52 | 14 | - | 7 |
| Paramander | 3 | 2 | 73 | 36 | 12 | - | 10 |
| Pit Beast | 3 | 2 | 101 | 36 | 12 | - | 8 |
| Priest Of Kilmorph | 3 | 2 | 38 | 32 | 4 | - | 14 |
| Priest Of Leaves | 3 | 2 | 38 | 32 | 4 | - | 14 |
| Priest Of The Empyrean | 3 | 2 | 36 | 30 | 4 | - | 13 |
| Priest Of The Order | 3 | 2 | 36 | 30 | 4 | - | 13 |
| Priest Of The Overlords | 3 | 2 | 38 | 32 | 4 | - | 14 |
| Priest Of The Veil | 3 | 2 | 36 | 30 | 4 | - | 13 |
| Priest Of Winter | 3 | 2 | 38 | 32 | 4 | - | 14 |
| Ranger | 3 | 2 | 86 | 36 | 8 | - | 8 |
| Rathus | 3 | 2 | 34 | 34 | 4 | - | 5 |
| Revelers | 3 | 2 | 79 | 34 | 8 | - | 8 |
| Royal Guard | 3 | 2 | 58 | 31 | 12 | - | 12 |
| Sand Lion | 3 | 2 | 62 | 32 | 12 | - | 8 |
| Satyr | 3 | 3 | 74 | 31 | 5 | - | 5 |
| Stygian Guard | 3 | 2 | 56 | 32 | 14 | - | 12 |
| Succubus | 3 | 2 | 61 | 30 | 10 | - | 8 |
| Tar Demon | 3 | 2 | 54 | 22 | 18 | - | 16 |
| Taskmaster | 3 | 2 | 30 | 34 | 4 | - | 5 |
| Tumtum | 3 | 2 | 77 | 44 | 8 | - | 8 |
| Vampire | 3 | 2 | 65 | 32 | 14 | - | 9 |
| War Elephant | 3 | 1 | 96 | 51 | 8 | - | 8 |
| Werewolf | 3 | 3 | 79 | 30 | 12 | - | 7 |
| Wilboman | 3 | 1 | 119 | 50 | 10 | - | 8 |
| Wizard | 3 | 2 | 38 | 30 | 2 | 32 | 12 |
| Abashi | 4 | 1 | 179 | 64 | 16 | - | 10 |
| Acheron | 4 | 1 | 167 | 62 | 16 | - | 10 |
| Airship | 4 | 2 | 49 | 25 | 10 | - | 12 |
| Air Elemental | 4 | 2 | 71 | 31 | 10 | - | 8 |
| Angel Of Death | 4 | 2 | 38 | 41 | 4 | - | 6 |
| Archmage | 4 | 2 | 43 | 31 | 2 | 35 | 13 |
| Arquebus | 4 | 1 | 90 | 50 | 8 | - | 10 |
| Ars | 4 | 2 | 86 | 47 | 8 | - | 9 |
| Arthendain | 4 | 2 | 90 | 32 | 6 | - | 8 |
| Aurealis | 4 | 2 | 76 | 34 | 10 | - | 8 |
| Auric Ascended | 4 | 2 | 190 | 57 | 10 | 60 | 7 |
| Balor | 4 | 2 | 71 | 36 | 5 | - | 4 |
| Basium | 4 | 2 | 128 | 42 | 16 | - | 11 |
| Beastmaster | 4 | 2 | 121 | 47 | 8 | - | 9 |
| Beast Of Agares | 4 | 2 | 93 | 43 | 12 | - | 7 |
| Berserker | 4 | 3 | 82 | 37 | 5 | - | 3 |
| Bison Rider | 4 | 1 | 67 | 55 | 12 | - | 13 |
| Bone Golem | 4 | 1 | 159 | 55 | 18 | - | 9 |
| Brigit | 4 | 2 | 76 | 34 | 10 | - | 8 |
| Brujah | 4 | 3 | 82 | 37 | 5 | - | 3 |
| Buboes | 4 | 2 | 126 | 56 | 8 | - | 9 |
| Cannon | 4 | 1 | 54 | 45 | 2 | - | 1 |
| Centaur Lancer | 4 | 1 | 66 | 53 | 8 | - | 8 |
| Circle Of Urd | 4 | 3 | 82 | 37 | 5 | - | 3 |
| Clockwork Golem | 4 | 1 | 118 | 57 | 14 | - | 12 |
| Courtesan | 4 | 2 | 40 | 41 | 4 | - | 6 |
| Crossbowman | 4 | 1 | 90 | 47 | 8 | - | 10 |
| Death Knight | 4 | 1 | 49 | 47 | 12 | - | 12 |
| Djinn | 4 | 2 | 52 | 16 | 10 | - | 9 |
| Drifa | 4 | 1 | 138 | 56 | 16 | - | 11 |
| Druid | 4 | 2 | 46 | 38 | 4 | - | 17 |
| Dwarven Cannon | 4 | 1 | 56 | 50 | 2 | - | 0 |
| Dwarven Druid | 4 | 2 | 46 | 38 | 4 | - | 17 |
| Dwarven Shadow | 4 | 2 | 40 | 41 | 4 | - | 6 |
| Earth Elemental | 4 | 1 | 131 | 51 | 14 | - | 12 |
| Eater Of Dreams | 4 | 2 | 43 | 31 | 2 | 35 | 13 |
| Eidolon | 4 | 2 | 100 | 43 | 10 | - | 8 |
| Eurabatres | 4 | 1 | 190 | 65 | 16 | - | 9 |
| Fire Elemental | 4 | 2 | 76 | 34 | 10 | - | 8 |
| Flurry | 4 | 3 | 90 | 31 | 6 | - | 8 |
| Govannon | 4 | 2 | 43 | 31 | 2 | 35 | 13 |
| Gurid | 4 | 2 | 213 | 53 | 12 | - | 5 |
| Hemah | 4 | 2 | 47 | 36 | 2 | 40 | 15 |
| Herald | 4 | 2 | 197 | 49 | 8 | - | 9 |
| Herne | 4 | 2 | 66 | 45 | 8 | - | 8 |
| High Priest Of Kilmorph | 4 | 2 | 44 | 36 | 4 | - | 16 |
| High Priest Of Leaves | 4 | 2 | 46 | 38 | 4 | - | 17 |
| High Priest Of The Empyrean | 4 | 2 | 43 | 34 | 4 | - | 16 |
| High Priest Of The Order | 4 | 2 | 43 | 34 | 4 | - | 16 |
| High Priest Of The Overlords | 4 | 2 | 44 | 36 | 4 | - | 16 |
| High Priest Of The Veil | 4 | 2 | 43 | 34 | 4 | - | 16 |
| High Priest Of Winter | 4 | 2 | 43 | 34 | 4 | - | 16 |
| Hornguard | 4 | 1 | 61 | 55 | 12 | - | 12 |
| Hyborem | 4 | 2 | 128 | 42 | 16 | - | 11 |
| Immortal | 4 | 2 | 90 | 43 | 16 | - | 8 |
| Ira | 4 | 2 | 85 | 38 | 10 | - | 8 |
| Knight | 4 | 1 | 58 | 53 | 12 | - | 12 |
| Lich | 4 | 2 | 43 | 31 | 2 | 35 | 13 |
| Lizardman Beastmaster | 4 | 2 | 121 | 47 | 8 | - | 9 |
| Lizardman Druid | 4 | 2 | 46 | 38 | 4 | - | 17 |
| Luonnotar | 4 | 2 | 49 | 42 | 4 | - | 19 |
| Manticore | 4 | 2 | 80 | 44 | 12 | - | 7 |
| Mardero | 4 | 2 | 49 | 42 | 4 | - | 19 |
| Margalard | 4 | 2 | 213 | 53 | 12 | - | 5 |
| Marksman | 4 | 2 | 90 | 35 | 6 | - | 8 |
| Maros | 4 | 2 | 71 | 34 | 20 | - | 18 |
| Meshabber | 4 | 2 | 138 | 51 | 10 | 55 | 7 |
| Minotaur | 4 | 1 | 87 | 45 | 14 | - | 12 |
| Mistform | 4 | 2 | 76 | 34 | 10 | - | 8 |
| Mithril Golem | 4 | 1 | 186 | 66 | 18 | - | 16 |
| Myconid | 4 | 2 | 121 | 47 | 8 | - | 9 |
| Nullstone Golem | 4 | 1 | 135 | 55 | 20 | - | 30 |
| Ogre Warchief | 4 | 1 | 102 | 51 | 16 | - | 7 |
| Ophanim | 4 | 2 | 119 | 47 | 8 | - | 9 |
| Paladin | 4 | 2 | 90 | 43 | 16 | - | 11 |
| Phalanx | 4 | 2 | 90 | 40 | 20 | - | 12 |
| Repentant Angel | 4 | 2 | 177 | 48 | 16 | - | 8 |
| Rosier | 4 | 2 | 66 | 38 | 8 | - | 8 |
| Rosier Oathtaker | 4 | 2 | 66 | 38 | 8 | - | 8 |
| Seraph | 4 | 2 | 128 | 47 | 10 | - | 8 |
| Shade | 4 | 2 | 57 | 21 | 10 | - | 9 |
| Shadow | 4 | 2 | 40 | 41 | 4 | - | 6 |
| Shadowrider | 4 | 2 | 72 | 41 | 8 | - | 9 |
| Skuld | 4 | 2 | 90 | 40 | 16 | - | 8 |
| Son Of The Inferno | 4 | 2 | 43 | 31 | 2 | 35 | 13 |
| Spectre | 4 | 2 | 62 | 25 | 10 | - | 9 |
| Sphener | 4 | 2 | 95 | 48 | 4 | - | 22 |
| Spiderkin | 4 | 2 | 111 | 44 | 8 | - | 9 |
| Stephanos | 4 | 2 | 106 | 53 | 8 | - | 9 |
| Stoneskin Ogre | 4 | 1 | 112 | 56 | 16 | - | 8 |
| Teutorix | 4 | 2 | 90 | 36 | 6 | - | 8 |
| Treant | 4 | 1 | 124 | 50 | 14 | - | 12 |
| Valin | 4 | 2 | 62 | 35 | 8 | - | 8 |
| Valkyrie | 4 | 2 | 76 | 34 | 10 | - | 8 |
| Vampire Lord | 4 | 2 | 90 | 40 | 16 | - | 8 |
| Verdandi | 4 | 2 | 101 | 44 | 16 | - | 9 |
| War Machine | 4 | 2 | 159 | 53 | 8 | - | 9 |
| War Tortoise | 4 | 1 | 102 | 53 | 20 | - | 21 |
| Water Elemental | 4 | 2 | 85 | 38 | 10 | - | 8 |
| Wraith | 4 | 2 | 76 | 34 | 10 | - | 8 |
| Wrath | 4 | 2 | 204 | 59 | 10 | - | 7 |
| Yersinia | 4 | 2 | 92 | 49 | 8 | - | 9 |
| Yvain | 4 | 2 | 48 | 40 | 4 | - | 18 |
