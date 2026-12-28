# Promotions and veterancy

A unit keeps its unit combat, equipment and place in the upgrade tree. Its first two promotion
decisions define a career. The first gives it a personal mechanic and determines which stats
increase with experience. The second gives it a situational advantage or another sphere.

Built 2026-12-20, in place of FFH2's promotion tree for every land unit that fights ("What
became of the old tree", below).

## When to choose

The gold arrow on a portrait or squad position means you can choose a promotion for that unit
now. Click it or open the unit card and press **Promote**. The selection's **Promote** button
counts ready units. Pick one by level and formation position to see its choices and their
effects. Each choice affects only that member. **Next eligible** moves to another ready member
in the squad. Units trained automatically have no manual promotion button.

- **Level 2** opens the primary choice. **Level 3** opens the secondary after the primary.
  Free picks can open either slot early. In particular, an Adept can choose its first sphere
  immediately if it has mana. A Mystic waits until it has Channeling I.
- The usual XP checks award every level earned, even with an unanswered choice. Each level
  halves current damage once. Choosing a promotion gives no extra healing or level.
- Growth applies once for every level above 1. A late choice receives all the growth earned
  so far. Percentage points add together. For instance, a level 10 Witch Hunter has +117%
  ATK, +153% MDEF and +27 ACC from its nine increases. Its +25% damage against arcane units is a
  separate matchup bonus.
- An eligible land fighter draws three distinct legal options per slot. The draft uses the
  unit's saved birthmark. Opening the menu, inspecting a forecast and reloading the game
  never reroll it. The pool depends on unit combat, and a civilization’s two favored primaries
  have triple weight in it (both under "Martial archetypes"). Every specialty is in every
  martial pool at equal weight. The AI considers the same offers: it favors archetypes its nearby
  army lacks, and picks a specialty by the enemies and the ground it expects (docs/AI.md, "Promotions");
  a city's defender takes City Assault last.
- An upgrade keeps any primary the new unit can learn, even if it falls outside
  that unit’s three offers. If a martial primary becomes illegal, the unit keeps
  its specialty and level and chooses a new primary. An Acolyte who becomes a
  Crusader can keep Witch Hunter but must replace Physician because a Crusader
  cannot heal. The old growth goes away and the new primary grants its full growth
  for the unit’s level. Switching between martial and arcane careers reopens both
  choices, as when an Ashen Veil Disciple becomes a Mage.
- The normal level menu ends after those choices. Learning a card can unlock a separate,
  one-time ability for a trained veteran that meets that card’s prerequisites. The
  Homunculus chooses its spell first. Hero gifts, equipment, event awards,
  races and conditions retain their own rules.
- The unit card shows the primary, secondary and total growth. A commissioned army handles
  its regular soldiers’ choices automatically. Heroes and arcane units remain under manual
  control.

## What became of the old tree

FFH2's level-up promotions (Combat, Drill, Flanking, City Raider, City Garrison, Woodsman,
Guerilla, Cover, Shock, Formation, Mobility, Magic Resistance, Twincast and the rest) are still
rows of `data/json/promotions.jsonc` and still do what they say on a unit that holds one. A land
unit with a career can no longer pick them.

- **Where a land unit still gets one:** free with its type (the Phalanx's Formation, the
  Marksman's Marksman, the priests' Medic), from a leader trait (Aggressive’s Combat I,
  Spiritual’s Mobility I, Raiders’ Commando, Magic Resistant’s Magic Resistance), a building, a
  spell, an event, a stronghold's garrison or a ritual (Nature's Revolt).
- **Who keeps the old menu:** units without a career that can still earn experience
  (`Game::unit_uses_training`). Those are the ships and the Kuriotates' Airship, which level through Combat, Drill, Flanking,
  Navigation and their other `UNITCOMBAT_NAVAL` promotions, one level a pick as in FFH2,
  and the casters that do not channel: the Homunculus (whose first choice is its spell), the
  Host Illusionist, the Lich and the Lich Prince. These casters take no Wonder's promotion, which
  needs both training choices. Barrage I to III need a unit type with collateral
  damage, which no ship has, so no unit can choose them.
- **What the help says:** a tech lists only the promotions some unit can choose, and a promotion's
  "Available To" names only the unit combats that can choose it
  (`unit::training::promotion_pick_combats`, 2026-12-23). A sphere's ranks II and III say the
  Channeling rank they are learned at, and a card's promotion that it needs both training choices
  and is the only one a unit takes.
- **Out of reach today for a land unit with a career:** promotions with no source but a level
  pick, among them Combat III to V, Twincast and Formation II. Rules that read a hero's picks stop
  with them: Barnaxus can no longer train the Combat promotions that give his owner's golems
  Empower.
- **Free spheres are gone.** An arcane unit no longer starts with spheres for two, three or four
  copies of a mana (FFH2’s `onUnitCreated`).

## Recognizing a unit

The promotion menu previews each martial choice on the selected unit. The map,
unit card, formation and battle use the same primary. A secondary specialty
leaves the figure unchanged. A Witch Hunter wears a buckled hat with a wide brim.
A Witch Hunter on foot carries a sword and lantern into melee. A mounted
Witch Hunter who can shoot carries a crossbow on the map. In a replay the
action determines the weapon. The same rider fires from the saddle, lowers
a weapon for a charge and swings at close range if the terrain breaks the
charge. A spell uses a casting gesture even on a unit with a physical weapon.

Each full set has 37 class and primary combinations across melee (8), mounted (7),
recon (6), archers (5), healing disciples (6) and other disciples (5). The two
mounted Witch Hunter weapons bring each set to 38 figures. A Heal action in any
formation row determines whether a disciple uses the robed set. The same check
gates Physician.

- Human troops share one set. Elves, dark elves, dwarves, orcs and demons have
  full sets of their own. Angels, centaurs, undead, lizardmen, Beastmen and
  vampires have figures for specific classes. The unit’s race travels with it.
  The visible owner supplies the cloth dye.
- Ogres, Stoneskin Ogres, Ogre Warchiefs, Freaks and Balors each have eight
  melee figures. Hellhounds and Myconids each have six recon figures. Bison
  Riders, War Tortoises, Camel Archers, Fyrdwell and Nyxkin keep their mounts
  for all seven mounted primaries. The first two use swords as Witch Hunters,
  and the other three use crossbows. These figures stay with the unit when
  it changes hands.
- Before choosing a primary, a recruit carries its starting equipment. A
  Militia soldier has a spear, a Warrior has a club and a Mystic carries a
  book. Upgrades in the same line can share an outfit. The shield shows their
  tier. A new martial primary replaces the recruit with its specialist figure.
  Learning a mana sphere keeps the caster's outfit and the sphere's icon.
- A production order or tech preview uses the unit type's innate race first,
  then the civilization's default. Existing units always use their actual race.
  A captured Warrior keeps its body even when a new owner changes the dye.
- An Angel, Angel of Death, Einherjar, Valkyrie, Cinder Angel, Ashen Seraph,
  Eidolon, Stygian Guard, Ira or Death Knight of its native
  race wears its own starting kit. A martial primary still brings its specialist
  drawing. A native Herald, Ophanim, Repentant Angel or Seraph keeps its own
  wings and anatomy through training and wears the primary’s seal. A change
  of race uses the shared selection rules.
- Nineteen special units, including the War Elephant, Gryphon Riders and
  the Witch-Hunter from the Prophet card, use a single figure and show their
  martial primary with a seal. This keeps the mount or signature equipment
  visible through training. Guards and the Scorpion Clan’s Goblin Chariot
  have their own variants. Named heroes, world units, animals and siege
  engines keep their original art.
- A shield shows one to four bars for the unit type’s tier. Gaining experience
  alone never changes that mark. A separate strip shows equipped bronze, iron
  (steel blue) or mithril (turquoise). The same colours tint exposed weapon
  metal. The strip stays visible with a stowed weapon.
- On the HD-2D map, a field standard can carry the shield for one fighter
  or a fully visible group of recruits and specialists sharing an owner, tier
  and metal. Mixed groups and home garrisons keep a shield at each fighter’s
  feet. A role seal always stays with its fighter. Combat and the isometric
  map always use individual shields.

The shared art lives in `tools/m7/roster/units/unit_role_*.png`. Recruit filenames end
in `_untrained` and identify the body and starting equipment. Specialist filenames
identify the body, class and primary. `assets/app/unit_art.js` selects and paints
the figure at load time. Native kits use the type’s own sprite and its matching
counterpart where available. See the [art guide](ART_STYLE_AUDIT.md) for the
outlines, dye regions and equipment. Recruits and specialists of both sexes have
separate drawings in `assets/app/pose/` for their supported attacks, hits
and dodges. A healer can mend an ally, cast a learned spell or strike in
melee. A defensive strike uses the shooting pose. The tests resolve the
attacks of each eligible unit with its primary, including units from cards
and bodies gained through conversion. They also check the portrait, idle
strip and metal tint regions for every figure.

## Individual recruits

Most humanoid units have an equal chance of a male or female figure. The choice
is cosmetic. An orc rider keeps the same wolf, for example, and both figures
wear the same tier mark and carry the weapon for the chosen primary. Roles such
as the Valkyrie and Satyr have a fixed sex on direct recruitment. Upgrades
keep the existing identity, so a female Fawn can become a female Satyr.
Great people and characters named by the story keep their own identities.

`unit/identity.rs` uses the unit's existing birthmark and id to choose an
appearance and one given name. Each civilization, including those created by
cards, supplies two alphabetized lists, `male_names` and `female_names`. A
new unit prefers names its owner has yet to use among living units. When the
list runs out it chooses among the least used. The save stores the name itself
so a change of owner or an edit to a list cannot rename an existing unit.

The client receives the given name in `name` and the variant in `look.sex`
(`male`, `female` or `null`). The map, portrait and battle screens resolve
the equipment first and then look for the matching variant, such as
`unit_role_female_elf_archer_untrained` or `unit_female_bannor_worker`.
A preview uses the original drawing. Missing variants keep the exact original
equipment, race and mount.

## Martial archetypes

Each archetype answers one question about the enemy, and no two in a class's pool answer the same
one. Each has an enemy it is wasted on ("Balance and roles" has the measurements).

| Primary | Its job | Strong against | Weak against |
|---|---|---|---|
| Juggernaut | Outlasts heavy blows, spells included | Critical hits, charges, spells | Many small hits |
| Bulwark | Holds a lane and covers who stands behind | Infantry, archers, shoves | Breachers, spells |
| Duelist | Wins the exchange with whoever must come close | Cavalry, single strikers | Archers, spells |
| Mauler | Breaks the front line's order | Squads that protect a weak back line | Bulwarks |
| Harpoonist | Marks a target for the whole squad | Healers, archers | Bulwarks, squads with no back line |
| Abductor | Takes an enemy out of the battle for a turn of its actions | Archers, healers, garrisons | Pikemen, Bulwarks |
| Witch Hunter | Kills wizards | Arcane units | Everyone else |
| Pikeman | Draws and punishes charges | Cavalry | Archers, spells |
| Berserker | Grows more dangerous the longer it stands | Infantry, long fights | Burst damage |
| Marksman | Hits the one enemy that matters | Evasive units, wizards | Sturdy squads |
| Skirmisher | Spoils the enemy’s aim | Everything that must roll to hit | Spells, healers |
| Breacher | Opens fortified positions | Bulwarks, armor, city guards | Cavalry |
| Reaper | Turns one kill into two | Weak or wounded squads | Cavalry, sturdy squads |
| Fusillade | Volume of fire | Unarmored infantry | Armor, wizards |
| Physician | Keeps the others standing | Spells, long fights | Cavalry |

| Primary | Ability | Growth per level |
|---|---|---|
| Juggernaut | +20% maximum HP. A single hit deals at most 30 damage to it. | +15% HP, +11% ATK, +7% DEF, +6% MAG, +8% MDEF |
| Bulwark | Reduces each physical hit by 5 HP, and by 3 HP on allies behind it in its lane. Cannot be displaced. | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| Duelist | +12 evasion against melee attacks. The first melee attack against this unit must pass two accuracy checks. | +6% HP, +12% ATK, +11% DEF, +8% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Mauler | Drives the first movable enemy hit directly to the back of its lane. | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Harpoonist | Until its first pull, targets movable enemies behind the front row in its reach first. The first direct hit on one pulls it to the front of its lane, and that enemy takes +10% damage until the end of battle. | +7% HP, +9% ATK, +8% DEF, +6% MAG, +9% MDEF, +2 ACC |
| Abductor | Seeks enemies behind the front row until a hit pulls one to the front of its lane. That hit deals 40% less damage, and the enemy skips its next action. Anti-flank units can intercept a mounted Abductor. | +6% HP, +10% ATK, +8% DEF, +6% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Witch Hunter | Can reach arcane units in any row and prioritizes them. +50% damage against them. | +7% HP, +13% ATK, +8% DEF, +7% MAG, +17% MDEF, +3 ACC |
| Pikeman | Intercepts flankers. Prioritizes mounted enemies and deals 30% more damage to them. | +8% HP, +11% ATK, +13% DEF, +7% MAG, +8% MDEF, +1 ACC |
| Berserker | Each 1% of missing HP grants +2% damage, up to +100%. | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Marksman | +10 critical chance. Ignores the target’s evasion and can hit enemies in any row. | +6% HP, +17% ATK, +7% DEF, +6% MAG, +8% MDEF, +2 ACC, +1 CRIT |
| Skirmisher | Each enemy it hits loses 35 accuracy until the end of battle. Does not stack. | +8% HP, +14% ATK, +12% DEF, +6% MAG, +8% MDEF, +1 ACC, +2 EVA |
| Breacher | Ignores physical armour. +40% damage against city guards. In a city assault its melee attacks Cleave, in place of their own pattern. | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| Reaper | Attacks deal +20% damage to enemies below half HP. Its first kill in a battle gives it another attack, which cannot be a charge. | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Fusillade | One extra attack in the best row. | +7% HP, +12% ATK, +8% DEF, +6% MAG, +8% MDEF, +1 ACC |
| Physician | Heals are 50% stronger. Restores 10% of own maximum HP after each healing action. | +11% HP, +9% ATK, +13% DEF, +13% MAG, +13% MDEF |

Which unit combats draw which primaries (`unit_combats` in the data; `Game::training_fits_type`). Among
disciples, those with a Heal action in one of their rows can draw Physician, and cannot draw Witch
Hunter or Pikeman: they seldom attack, and an interceptor in the back row would draw the charges
onto the squad's weakest body.

| Unit combat | Pool |
|---|---|
| Melee | Juggernaut, Bulwark, Duelist, Mauler, Witch Hunter, Pikeman, Berserker, Breacher |
| Mounted | Juggernaut, Duelist, Abductor, Witch Hunter, Berserker, Skirmisher, Reaper |
| Recon | Duelist, Abductor, Witch Hunter, Marksman, Skirmisher, Reaper |
| Archer | Harpoonist, Witch Hunter, Marksman, Skirmisher, Fusillade |
| Disciple that heals | Juggernaut, Bulwark, Duelist, Physician |
| Other disciple | Juggernaut, Bulwark, Duelist, Witch Hunter, Pikeman |
| Siege | Harpoonist, Marksman, Fusillade |
| Animal | Juggernaut, Duelist, Mauler, Berserker, Skirmisher, Reaper |
| Beast | Juggernaut, Bulwark, Mauler, Berserker, Reaper |

The favored primaries by the unit’s civilization (`weight` in `unit/training.rs`; a civilization
not listed favors none):

| Civilization | Favors |
|---|---|
| Bannor | Pikeman, Witch Hunter |
| Ljosalfar | Marksman, Fusillade |
| Hippus | Abductor, Skirmisher |
| Khazad, Luchuirp | Bulwark, Breacher |
| Svartalfar, Sidar | Duelist, Reaper |
| Doviello, Clan of Embers | Berserker, Mauler |
| Lanun | Harpoonist, Duelist |
| Calabim | Juggernaut, Reaper |
| Elohim | Physician, Bulwark |
| Malakim | Skirmisher, Breacher |
| Mercurians | Pikeman, Physician |
| Kuriotates | Abductor, Juggernaut |
| Grigori | Witch Hunter, Duelist |
| Amurites | Witch Hunter, Marksman |
| Balseraphs | Harpoonist, Abductor |
| Sheaim | Reaper, Witch Hunter |
| Infernal | Berserker, Juggernaut |
| Illians | Mauler, Bulwark |

A pull or shove stays in the victim’s lane and changes its row immediately. An equal-size
occupant swaps places in the same action. A fixed defense, an anchored fighter or a
mismatched footprint can block the move. The victim uses its new row for subsequent
actions. A successful displacement uses that fighter's move for the battle.
A Bulwark's cover needs it on the field, in front of the ally and in its lane; two Bulwarks cover
no more than one. Cover is armor: a hit that ignores armor ignores it.

### Balance and roles

`crates/ffh-cli/scripts/battles_primaries.py FFH OUT.json` measures the archetypes (2026-12-23):
two veterans of level 4 in a squad of five, attacking and defending, against twelve squads (infantry,
armor, cavalry, archers, casters, healers, evasive units, a forest, a walled city and others) and an
assault on a city's guards. A value is the squad's net share of HP less the class's average, so a
primary that leads a column is the best pick against that enemy. The two targets are a small spread
of the averages, and a field of its own for each primary.

"Leads" counts the primaries that are the best pick in some field; "widest" is the most fields one
primary leads.

| Class | Spread before, now | Leads before, now | Widest before, now |
|---|---|---|---|
| Melee | 4.4, 4.2 | 6, 7 of 8 | 4, 3 |
| Mounted | 14.5, 3.9 | 3, 5 of 7 | 11, 4 |
| Recon | 3.7, 3.7 | 3, 6 of 6 | 9, 4 |
| Archer | 6.9, 5.5 | 2, 4 of 5 | 8, 5 |
| Healing disciple | 22.6, 7.3 | 2, 4 of 4 | 12, 4 |
| Other disciple | 2.8, 5.8 | 5, 5 of 5 | 7, 7 |
| Siege | 5.8, 6.8 | 4, 4 of 6 | 8, 6 |
| Animal | 4.6, 1.3 | 3, 5 of 6 | 6, 7 |
| Beast | 11.6, 10.4 | 3, 3 of 5 | 9, 8 |

What it showed, and the answer:
- *Duelist* was the best pick against nearly everything (15 evasion on cavalry's own 15), and
  *Skirmisher* the same ability, weaker. Duelist now answers melee alone; Skirmisher lowers the
  accuracy of the enemies it hits, which protects the whole squad.
- *Berserker*, *Reaper* and *Fusillade* led almost no field. The first ramps faster, the second
  strikes again after a kill, the third lost its damage penalty.
- *Harpoonist* and *Abductor* shared one ability, and archers in the middle row were out of its
  reach. Both reach the middle now; one exposes its catch, the other silences it.
- *Juggernaut*'s limit was a share of maximum HP, so it protected a frail healer best of all. It is
  a flat amount.
- *Bulwark* protected only itself, on units the enemy could walk around. It covers its lane.

A specialist (Witch Hunter, Pikeman, Breacher) is meant to have a low average and a high peak. Open:
beasts are the least even class (Bulwark leads; the lab has one beast, the Hill Giant); siege
Breachers and Marksmen lead no field, though the lab cannot stage an engine's assault on city guards,
where the Breacher's bonus counts; a Duelist healer is a poor pick except against charges.

## Fixed roles

A unit type can start with a role in place of an archetype: a promotion with `"role": true`, listed in the
type's `free_promotions`. It gives its rule from the first level and its growth for each level after, and
the unit chooses only a specialty. Only the types that start with a role can have it, so an upgrade or conversion to one of
these types replaces the archetype, and one away from it opens the archetype choice at level 2. The rule is
an archetype's (`training`), or the unit's own (`OWN`).

| Unit | Role | Rule | Each level after 1 |
|---|---|---|---|
| Chaos Marauder | Ravager | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Revelers | Enticer | Abductor's | +6% HP, +10% ATK, +8% DEF, +6% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Succubus | Temptress | Its opening Daze | +10% HP, +12% ATK, +10% DEF, +6% MAG, +12% MDEF |
| Tar Demon | Living Wall | Bulwark's | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| Manticore | Man-Eater | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Minotaur | Gorer | Mauler's | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Pyre Zombie | Living Pyre | Its explosion | +9% HP, +14% ATK, +8% DEF, +6% MAG, +7% MDEF |
| Flagbearer | Standard-Bearer | Bulwark's | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| Grigori Medic | Field Surgeon | Physician's | +11% HP, +9% ATK, +13% DEF, +13% MAG, +13% MDEF |
| Diseased Corpses | Plague-Bearer | Spreads Diseased | +12% HP, +12% ATK, +10% DEF, +6% MAG, +8% MDEF |
| Drown | Drowner | Abductor's | +6% HP, +10% ATK, +8% DEF, +6% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Mimic | Shape-Thief | Steals promotions | +9% HP, +14% ATK, +10% DEF, +6% MAG, +8% MDEF |
| Angel of Death | Executioner | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Herald of Agares | Dread Herald | Its Fear | +11% HP, +14% ATK, +9% DEF, +6% MAG, +9% MDEF |
| Blooded Werewolf, Ravenous Werewolf, Greater Werewolf, Duin | Cursebearer | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Abashi the Black Dragon, Drifa the White Dragon, Eurabatres the Gold Dragon, Sylvarith | City-Burner | Breacher's | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| Beast of Agares, Acheron | Colossus | Juggernaut's | +15% HP, +11% ATK, +7% DEF, +6% MAG, +8% MDEF |
| Hill Giant, Clan Giant, Thrumm, Bear, Polar Bear, Gorilla, Elephant | Brute | Mauler's | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Wolf, Wolf Pack, Lion, Lion Pride, Tiger | Pack Hunter | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Baby Spider, Giant Spider, Scorpion, Brood Spider, Spider Queen | Venomous | Skirmisher's | +8% HP, +14% ATK, +12% DEF, +6% MAG, +8% MDEF, +1 ACC, +2 EVA |
| Griffon | Raptor | Duelist's | +6% HP, +12% ATK, +11% DEF, +8% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Alazkan the Assassin | Nightblade | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Ars Moriendi | Soul Reaper | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Arthendain | Chain-Bolt | Harpoonist's | +7% HP, +9% ATK, +8% DEF, +6% MAG, +9% MDEF, +2 ACC |
| Bambur | Runesmith | Breacher's | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| Barnaxus | Living Engine | Juggernaut's | +15% HP, +11% ATK, +7% DEF, +6% MAG, +8% MDEF |
| Basium | Avenger | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Brigit | Guardian Flame | Bulwark's | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| Buboes | Warbringer | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Chalid Astrakein | Sun Prophet | Physician's | +11% HP, +9% ATK, +13% DEF, +13% MAG, +13% MDEF |
| Donal Lugh | Crusade Captain | Bulwark's | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| Gilden Silveric | Master Archer | Marksman's | +6% HP, +17% ATK, +7% DEF, +6% MAG, +8% MDEF, +2 ACC, +1 CRIT |
| Guybrush Threepwood | Swashbuckler | Duelist's | +6% HP, +12% ATK, +11% DEF, +8% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Herne | Hunt Lord | Skirmisher's | +8% HP, +14% ATK, +12% DEF, +6% MAG, +8% MDEF, +1 ACC, +2 EVA |
| Hyborem | Soul-Taker | Abductor's | +6% HP, +10% ATK, +8% DEF, +6% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Ira | Fury | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Kithra Kyriel | Forest Lancer | Duelist's | +6% HP, +12% ATK, +11% DEF, +8% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Losha Valas | Blood Hunter | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Lucian | Frostfang | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Magnadine | Raider Lord | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Mardero | Dark Prophet | Physician's | +11% HP, +9% ATK, +13% DEF, +13% MAG, +13% MDEF |
| Maros | Stone Wall | Bulwark's | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| Meshabber of Dis | Archdemon | Juggernaut's | +15% HP, +11% ATK, +7% DEF, +6% MAG, +8% MDEF |
| Orthus | Warlord | Mauler's | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Rantine | Chieftain | Duelist's | +6% HP, +12% ATK, +11% DEF, +8% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Rathus Denmora | Ghost Blade | Witch Hunter's | +7% HP, +13% ATK, +8% DEF, +7% MAG, +17% MDEF, +3 ACC |
| Rosier the Fallen | Oathbreaker | Breacher's | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| Saverous | Wrecker | Mauler's | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Sphener | Archangel | Physician's | +11% HP, +9% ATK, +13% DEF, +13% MAG, +13% MDEF |
| Stephanos | Conqueror | Breacher's | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| Teutorix | Siegebreaker | Breacher's | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| TumTum | Boar Charger | Mauler's | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Valin Phanuel | Knight-Champion | Duelist's | +6% HP, +12% ATK, +11% DEF, +8% MAG, +8% MDEF, +1 ACC, +1 EVA |
| The War Machine | Siege Beast | Breacher's | +8% HP, +16% ATK, +11% DEF, +6% MAG, +7% MDEF, +1 ACC |
| Wilboman | Avalanche | Mauler's | +9% HP, +15% ATK, +9% DEF, +6% MAG, +7% MDEF, +1 CRIT |
| Avatar of Wrath | Wrath Unbound | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Yersinia | Pestilence | Skirmisher's | +8% HP, +14% ATK, +12% DEF, +6% MAG, +8% MDEF, +1 ACC, +2 EVA |
| Yvain | Forest Lord | Physician's | +11% HP, +9% ATK, +13% DEF, +13% MAG, +13% MDEF |
| Captain-General | Condottiere | Reaper's | +7% HP, +13% ATK, +9% DEF, +6% MAG, +7% MDEF, +2 CRIT |
| Sariel | Fallen Flame | Berserker's | +12% HP, +18% ATK, +7% DEF, +6% MAG, +6% MDEF, +1 CRIT |
| Erlking | Wild Huntsman | Abductor's | +6% HP, +10% ATK, +8% DEF, +6% MAG, +8% MDEF, +1 ACC, +1 EVA |
| Grand Master | Grand Marshal | Bulwark's | +6% HP, +8% ATK, +17% DEF, +6% MAG, +9% MDEF |
| The Slitherking | Serpent King | Witch Hunter's | +7% HP, +13% ATK, +8% DEF, +7% MAG, +17% MDEF, +3 ACC |
| Dawnbringer | Lantern-Bearer | Marksman's | +6% HP, +17% ATK, +7% DEF, +6% MAG, +8% MDEF, +2 ACC, +1 CRIT |
| Whisperer | Maddener | Its Madness | +11% HP, +9% ATK, +13% DEF, +6% MAG, +13% MDEF |

These units keep one figure for good, without a seal (`ROLE_FIGURE` in `assets/app/unit_art.js`).

## Secondary specialties

Every entry is a single conditional damage bonus. Secondaries add no growth, targeting
priority or triggered action.

| Specialty | Condition and bonus |
|---|---|
| Infantry Hunter | +30% damage against melee units. |
| Horse Slayer | +30% damage against mounted units. |
| Archer Hunter | +30% damage against archer units. |
| Scout Hunter | +30% damage against recon units. |
| Mage Slayer | +30% damage against arcane units. |
| Priest Hunter | +30% damage against disciple units. |
| City Assault | +25% damage while attacking a city. |
| Woodsman | +30% damage in forests and jungles. |
| Highlander | +30% damage on hills. |
| Desert Fighter | +35% damage in desert or burning sands. |
| Winter Fighter | +35% damage in snow or tundra. |
| Veteran Hunter | +30% damage against higher-level enemies. |
| Bully | +20% damage against lower-level enemies. |
| Hero Slayer | +45% damage against heroes. |
| Banishment | +35% damage against temporary summons, demons, undead, angels, and elementals. |

## Arcane careers

Choose two **different** spheres from all the mana types currently available to the owner.
The number of choices is unlimited by the martial draft. Extra copies still matter for
affinity, buildings and other resource effects. They grant no free ranks. Losing mana does
not remove a learned sphere.

Each chosen sphere follows Channeling I, II and III. Only the primary grants its passive and growth.
Metamagic's ranks also give, from either slot, +5% magic, +5 spell damage outside battles and -5%
target magic resistance each.
A spell or summon is available from either slot. The [battle spell table](ENGAGEMENTS.md#the-rules)
lists each tier’s battle effect. A tier may also have map spells. Ice always works on damaging hits
regardless of initiative. Accuracy changes immediately. The next pass uses the affected unit’s new
speed when sorting its actions.

| Primary sphere | Passive | Growth per level |
|---|---|---|
| Air · Lightning Reflexes | +6 speed during the first pass. | +6% HP, +7% ATK, +7% DEF, +16% MAG, +10% MDEF, +1 EVA |
| Body · Vitality | +40% maximum HP. | +11% HP, +9% ATK, +9% DEF, +11% MAG, +9% MDEF |
| Chaos · Wild Magic | Spells can critically hit. +15 critical chance. | +6% HP, +8% ATK, +8% DEF, +15% MAG, +8% MDEF, +2 CRIT |
| Death · Soul Harvest | +10% damage per combatant killed, up to +30%. | +7% HP, +9% ATK, +7% DEF, +16% MAG, +9% MDEF |
| Earth · Stonebound | Reduces each physical hit by 5 HP. Cannot be displaced. | +8% HP, +7% ATK, +15% DEF, +11% MAG, +9% MDEF |
| Enchantment · Spellforging | Each direct hit adds 1 magic damage per 10 MAG. | +7% HP, +10% ATK, +9% DEF, +15% MAG, +8% MDEF, +1 ACC |
| Entropy · Unmaking | Attacks ignore 35% of the applicable DEF or MDEF. | +6% HP, +8% ATK, +8% DEF, +17% MAG, +10% MDEF |
| Fire · Ignition | Direct hits burn for another 25% as fire damage at the end of the pass. | +6% HP, +8% ATK, +7% DEF, +19% MAG, +8% MDEF |
| Ice · Frostbite | Each enemy struck loses 15 accuracy and 4 speed until battle ends. Does not stack. | +7% HP, +8% ATK, +9% DEF, +14% MAG, +11% MDEF |
| Law · Immutable | Critical hits against this unit become normal hits. | +8% HP, +7% ATK, +12% DEF, +12% MAG, +11% MDEF |
| Life · Death’s Door | Survives lethal damage at 1 HP once per battle. Safe from death for the rest of that pass. | +9% HP, +7% ATK, +10% DEF, +11% MAG, +13% MDEF |
| Metamagic · Resonance | +10% spell damage and healing per other distinct allied primary sphere in battle, up to +30%. | +6% HP, +6% ATK, +7% DEF, +16% MAG, +14% MDEF |
| Mind · Mirror Image | The first direct attack against this wizard misses, even a spell. | +6% HP, +6% ATK, +8% DEF, +13% MAG, +15% MDEF, +1 EVA |
| Nature · Bramblehide | +15% maximum HP. Each hit received returns 1 poison damage per 10 MAG to its source. | +10% HP, +7% ATK, +11% DEF, +12% MAG, +10% MDEF |
| Shadow · Incorporeal | +25 evasion. | +6% HP, +7% ATK, +7% DEF, +14% MAG, +9% MDEF, +2 EVA |
| Spirit · Conviction | Damage and healing rolls cannot fall below the base amount. | +7% HP, +8% ATK, +9% DEF, +13% MAG, +12% MDEF, +1 ACC |
| Sun · Revelation | +1% damage per point of enemy evasion, up to +30%. | +7% HP, +7% ATK, +8% DEF, +16% MAG, +11% MDEF |
| Water · Undertow | The first direct hit on a rear enemy pulls it to the front of its lane. Until then, it targets movable rear enemies in its reach first. | +8% HP, +7% ATK, +10% DEF, +14% MAG, +10% MDEF |

### Summons

A wizard spends its own attack to order every surviving bound creature once. It has one body,
or two under a leader with the Summoner trait (or with Twincast, which nothing grants today); two
is the cap even with both. A heal or an illusion that
uses the action leaves no second attack for commands. Killing the caster stops orders.
Losing the last summon lets the caster use its own attacks again. Bodies still occupy
squad places and can be hit, moved or killed.

A commanded attack uses the creature’s row and stats, the wizard’s earned MAG growth,
and applicable offensive passives. Personal protection stays on the wizard. Firestorm,
Chain Lightning, Frost Lance, Deluge, Solar Wrath, Death Grip and Finger of Death come
from the corresponding creature’s command. They give the wizard no second attack.
Permanent map summons such as a Skeleton remain independent units.

### Chaos II

Either sphere slot grants one permanent random mutation on reaching Chaos II.
This is a personal extra attack, once per battle when the caster can use it. The result
survives promotion, upgrade, resurrection and saving. A command for two creatures still
gives only one mutation attack.

| Mutation | Attack |
|---|---|
| Grasping Tentacle | Pulls a rear enemy to the front. |
| Venom Gland | Spits poison at the rear. |
| Gnashing Maw | Bites for double power from the front row only. |
| Many-Eyed | Targets the lowest MDEF. |
| Bone Spines | Fires a physical volley. |
| Siphoning Proboscis | Drains life and heals for the damage dealt. |
| Scything Appendages | Cleaves across the front. |
| Warped Flesh | Strikes a random enemy for 50–150% power. |

## Implementation and compatibility

The promotion rows in `data/json/promotions.jsonc` define class eligibility, flat
bonuses, growth and the association between a sphere choice and its rank I promotion.
`ffh-core/src/unit/training.rs` owns eligibility, weights, ranking up and choice
validation. `ffh-core/src/engagement/training.rs` prepares fighters and contextual
bonuses. `ffh-battle/src/training.rs` resolves the mechanics for both play and forecasts.
The game retains its one-round battle structure with multiple passes.

Save format **102** gives trained units of older saves the growth in the table above
(`regrow_old_archetypes`). A later change to an archetype's `growth` or `stat_changes` needs the same.

Save format **99** records each fighter’s name, sex, primary, race and weapon
metal when the battle starts. A replay therefore shows the same people even
after casualties or upgrades. Loading formats **95** through **98** gives
unnamed living recruits identities and preserves historical battle records.
Formats **97** and **98** recorded equipment and race. Formats **95** and **96** use the
original unit figures in replays. Older saves use a different promotion table.
