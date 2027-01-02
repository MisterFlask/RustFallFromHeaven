# Battle damage: ATK - DEF

Status: in force since 2027-01-02 (the owner's decision; save format 134). It replaced
`40 x ATK / (ATK + DEF)`. The sheets are `battle_stats` in `data/json/units.jsonc`.

## The rule

**Damage = ATK - DEF, at least 5.** Spells: MAG - MDEF, at least 5. Then a crit (150%), a halving
(splash, patterns, shots into a city or forest), the spell's power and resistance, a career's own
damage bonus, and luck (80 to 120%).

Bonuses add to ATK (or MAG) or DEF before the subtraction:

| Was | Is |
|---|---|
| Each 10% of attack or defence (fortification, city defence, promotions) | 1 point |
| 10 points on the old sheet (Bronze Weapons) | 2 ATK |
| 10 points of a damage type's attack | 2 ATK and 2 DEF; an attack that is all of a damage type (Fireball, Meteor, Lightning Elemental) has the ATK of a unit of its strength (30, 34, 27), less the target's resistance |
| A matchup's +30% damage | +6 ATK |
| A charge; attacking uphill; a defender's shot from hills; a stab in a forest | +10; -5; +5; +10 ATK |
| A large unit on open ground; in rough | +4; -5 ATK |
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

Chance to hit = accuracy - evasion, less 10 for a shot and 15 for a bombardment, from 25 to 100%: an
attack never misses more than 75% of the time (`MAX_MISS`; the owner's decision).
Evasion takes the same share of every blow, whatever its size; DEF takes the same HP off each. One
DEF is worth about 3 evasion against a 30-damage blow, 4 to 5 against 20 and 6 against 14. So evasion is
the answer to few big hits, and DEF to many small ones. Spells ignore evasion.

Archers have the HP of a melee unit of their tier and, for it, three quarters of the blow (one-shot
archers keep theirs): fewer fall in an archer mirror: 30% of Archers (52% before), 33% of Longbowmen (65%), 58% of Marksmen (69%).

## Measured

As merged, the squad cells have correlation 0.80 with the old rules, mean difference 6.1 points; units lost
per battle by tier are 24, 26, 24, 36% (26, 28, 26, 41% before). Against their tier's field, Flurries gain
20 points and Knights with Phalanxes 7; Berserkers with Phalanxes lose 9 and Monks 7. The figures below
are from before the archers and the Duelist were changed.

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

## Where it does not apply

- Ships and air units fight their old duels, where a percentage stays a percentage.
- The old `stats` attack and defence stay as the unit's rating: Force, the AI's estimates and the rules
  that read a rating use them. ATK less 10, times HP, tracks it and could replace it.

## Open

- Juggernaut's 30-damage limit cancels most of a one-hit unit's blow, more so at high levels.
