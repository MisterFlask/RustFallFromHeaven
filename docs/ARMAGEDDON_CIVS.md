# The three Armageddon civilizations

[Armageddon events](ARMAGEDDON_EVENTS.md) describes how to cleanse or defile a site.
These civilizations use the ordinary AI, economy, battle formations and diplomacy.
Each starts with the non-card technologies known by at least half the teams, plus the
technologies below and their prerequisites. Each new city starts with half a food bar.

## Kingdom of the Second Sun

**AC 30, Tomb of Sucellus.** On reveal the Slitherking founds up to three size-two cities,
favoring jungle and marsh. Each gets a Palisade, two Medjay, a Lizardman Ranger, a Solar
Priest and a Worker. Two additional Rangers guard the event site for its first half.
The Kingdom knows Bronze Working, Animal Handling and Priesthood.

[The Kingdom on the map](shots/armageddon-civs/kingdom-map.png) ·
[Solar Priest](shots/armageddon-civs/solar-priest.png) ·
[Sunburst in a siege](shots/armageddon-civs/sunburst.png)

The Kingdom distributes the three pyramids among the cities in order, starting again
at the first city on a crowded map. A conqueror who keeps the city gets the pyramid
intact. Starting at size two prevents the usual automatic razing of a new size-one city.

| Pyramid | In its city | For its current owner |
| --- | --- | --- |
| Dawn | +25% food | New land fighters trained anywhere get +1 battle Speed |
| Zenith | +25% production | Supplies two Sun Mana |
| Dusk | +50% culture | Adds 50 percentage points to guard muster in every city |

**All three together** give the Kingdom +25% military production in the capital,
exemption from both the food and healing penalties of the Long Night, and Sunburst
in place of the Solar Priests' opening Flare. Taking one pyramid switches off all
three benefits. Recovering the full set restores them, including cached tile yields.

- Medjay replace Axemen. They draw flanking attacks and deal +25% damage to mounted troops.
- Solar Priests gain +10 Sun affinity. Put them behind the Medjay to shoot after their
  opening spell.
- The Slitherking hunts enemy spellcasters. When he falls his capital gains the Tomb
  of the Living King. Its Royal Mummies are undead guards vulnerable to Fire.

## Court of Silk

**AC 30, Yggdrasil.** If the Spider Nest event fails, the Spider Queen founds a size-five
capital with four Giant Spiders, two Seamstresses, a Black Widow, two Caravans and a
Worker. The Court knows Cartography, Calendar, Hunting and Poisons.

[The Court on the map](shots/armageddon-civs/court-map.png) ·
[Black Widow](shots/armageddon-civs/black-widow.png) ·
[Giant Spider in battle](shots/armageddon-civs/spider.png) ·
[A House of Silk in a trading partner's city](shots/armageddon-civs/trade.png)

The Royal Loom supplies three Silk, two extra routes empire-wide and two local routes.
It adds 50 percentage points to foreign trade from its city. The Silk Atelier supplies
another Silk and +2 culture and costs 80 production at Normal speed.

**Trading with the Court** adds 100 percentage points to foreign route pay in either
direction. At 20% growth, a route that has arrived, is open and has a caravan supports a
House of Silk in the other civilization's city. Multiple routes can keep one House open.
The House gives +2 happiness, +2 culture and +10% commerce. Archery and Recon units trained
there keep their Silk Mantles after trade ends. A mantle gives +8 Evasion, +10 Magic Defense
and -20% Fire resistance. Raids, war and dissolution use the [normal route rules](TRADE.md).

The Pattern Book counts **distinct trading partners with an active House**, including
partners who run the route themselves. Benefits are cumulative. The Atelier stays when
trade ends. Other benefits require the corresponding number of active partners.

| Partners | Benefit |
| ---: | --- |
| 1 | The capital gains a Silk Atelier |
| 2 | +20% military production in all cities |
| 3 | Spiders gain +1 movement on the map |
| 4 | A Black Widow appears in the capital every 10 turns of its age at Normal speed |
| 5 | Land fighters gain Court Finery, the temporary equivalent of a Silk Mantle. The two do not stack |

A Seamstress pulls an enemy forward and costs it an action. A Black Widow deals +50%
damage to living prey that is Poisoned or has already taken a hit from a poison attacker
in this battle. Poison immunity blocks that bonus. Widow's Feast heals her after a living kill.

## Republic of Ash

**The island** (the owner's decision, 2026-12-31; `new_civs_2::raise_ash_island`). By 60 the good land is taken:
in 37 Republics of the 2026-12-31 games two more Settlers brought no more cities, and 25 had one. So it raises an
island from the sea nearest the Pyre: up to 37 tiles of grassland, a quarter of them hills, out of water with no
owner, resource or improvement that touches no land. A bridge one tile wide, which ships may enter (as Carcosa's),
joins it to the nearest landmass at least a quarter the size of the largest. The three Settlers' cities stand on it from the start, size two, with
Walls (left to the AI, they were disbanded: bare land was worth no city to it). Without 18 such tiles together it is founded on the free site nearest the Pyre, as before.

**AC 60, Pyre of the Seraphic.** Sariel brings Blasting Powder and its prerequisites,
300 gold, three Settlers (one until 2026-12-31) and two Workers. The size-five capital starts with Walls, a National
Armory and a Siege Workshop. The Promethean Arsenal supplies two Gunpowder and two Fire
Mana. Its ovens supply +4 Food in the capital, enough to feed two healthy citizens even
if the Pyre leaves little farmland. Arrival ignites nearby eligible land and adds five
counter points, plus five while Sariel lives.

[The Republic on the map](shots/armageddon-civs/republic-map.png) ·
[Fusilier](shots/armageddon-civs/fusilier.png) ·
[Officer and lane bonuses](shots/armageddon-civs/drill.png) ·
[The People's Cannon in action](shots/armageddon-civs/cannon.png)

| At birth | Unit | Battle role |
| ---: | --- | --- |
| 1 | Sariel | Flying officer with Cleave and opening Fireball |
| 4 | Cinder Angel | Officer replacing Champion. At level 4 can become an Ashen Seraph |
| 5 | National Guard | Archer replacement. Armor piercing, no upkeep or soldier allowance used, normal formation space |
| 6 | Fusilier | Longbowman replacement. Two shots from the middle or rear. +10 Accuracy beside another powder infantry unit in the same lane |
| 2 | Grenadier | Opens with a Fire volley. +50% damage against guards and +25% against melee |
| 2 | Voltigeur | Ranger replacement. Shoots from any row and prefers disciples and adepts |
| 3 | People's Cannon | Bombards three times from the rear at tier 4, ignores building defense and deals double damage to large targets and guards |

**Drill.** Sariel, Cinder Angels and Ashen Seraphs grant Republican gunpowder infantry
in their squad +15 Accuracy, +15 Magic Defense and +1 Speed. An Ashen Seraph also gives
the squad's People's Cannons +20% attack. Each bonus applies once at deployment. The
forecast and the battle use the same formation. The mortal infantry have 50% Fire resistance.
Angelic officers and the Old Guard bear Bhall's Brand, which grants Fire immunity, +15
Fire attack and defense and +35% against Demons.

Sariel occupies two places. He starts with a Fusilier behind him, and a National Guard
in the same lane when the squad has at least four places. A Fusilier sent to the front
can strike once. Leave it in the middle or rear to fire twice. The Old Guard gets its
extra tier-four attack in the middle.

**Training.** The gunpowder line replaces the standard Arquebus option. Gunpowder gives
+50% production. A National Armory replaces the Archery Range, musters Citizen Guards,
adds 25 percentage points to guard muster, and gives Republican ordnance +25% production
and +2 XP. The Armory can train Fusiliers directly. National Guard can transfer to the
Fusiliers at level 3. Only level 4 or higher Fusiliers can join the Old Guard, up to four per player.
The Old Guard fires armor-piercing volleys and ignores Fear.

**First conquest of each city.** When the Republic conquers and keeps a city it has
never owned, it raises one National Guard per two surviving citizens, rounded up to a
maximum of five. It adds one Voltigeur per religion present before the purge, up to
three, and a People's Cannon for a holy city. These units have spent their moves.
Trading, razing or retaking a city never repeats the levy. Enemies that kill
Republican gunpowder troops in battle gain 5% of the research cost of Blasting
Powder, rounded up, capped at 75% progress. Officers, city guards, temporary summons
and immortal escapes grant no research.

**The Pyre.** Any city razed gives the capital one Cinder Angel per three population
rounded down, at least one, plus one if the Republic razed it and one per destroyed holy
city. Killing a non-summoned Demon or Angel in battle gives one Cinder Angel. Pillaging,
winning a field battle or razing ignites Flames. The Republic purges religions. Each holy
city it purges or razes adds two counter points. Its cities grow normally and it wins the
Armageddon ending on the demonic side. Iconoclast and Charismatic remain Sariel's traits.
The AI's displayed attitude modifiers are -3 with the Infernals and Mercurians, -2 toward
Good civilizations and +1 with the Clan of Embers.

## How large is an AC 60 force?

The baseline used 48 unmodified all-AI games on Standard maps. Seeds 1-32 used Marches,
low seas, Quick speed and seven starting civilizations. Seeds 33-48 used Fractal, medium
seas, Normal speed and six. We sampled each surviving original player on the first turn
boundary at or above AC 60. Vassals count. Later arrivals, guards, noncombatants,
temporary units, summons and ships do not. Land soldiers and heroes count even in a city.
Force is the sum of `Game::unit_force` on the tile, scaled for health and rounded to map
units. The strongest tile is the one with the highest total Force. It can contain several
squads. It measures local strength before troop placement and matchups.

| Baseline | Players | Median turn | Fighters | Fighters on strongest tile | Median Force there | 75th percentile | Blasting Powder |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Quick | 221 | 167 | 41 | 11 | 600 | 924 | 8 |
| Normal | 92 | 238 | 33.5 | 12 | 666.5 | 1,014 | 2 |
| Combined | 313 | 172.5 | 39 | 11 | 613 | 953 | 10 |

Of 12,885 fighters, 8,323 were tier 2. We counted 2,188 Archers, 1,305 Warriors, 1,187
Axemen, 1,038 Swordsmen and 530 Catapults. All three Arquebuses belonged to one player.
The old expedition typically arrived with five fighters and 435 Force,
below the median on both speeds. The new expedition aims for the upper quartile on one
tile. Its 13 fighters include two batteries and sufficient infantry to form several
squads. Before the first AI turn, its 960 Force exceeds the strongest tile of
235 of 313 players (75%). The sum is Sariel (155), two Cinder Angels (150), three
National Guard (180), three Fusiliers (195), a Grenadier (65), a Voltigeur (75) and
two People's Cannons (140). The capital's Citizen Guards are excluded on both sides.
(Since 2026-12-31, the owner's decision, 22 fighters besides Sariel, worth 1,635 with him: two more each of Cinder Angels and
National Guard, three Fusiliers, and one each of the rest. More than half of the Republics that came had no
city left at the end of the game.)
The median established civilization had nine cities and 1,919 Force in total.

In an initial run the AI immediately upgraded all three volunteers in 26 of 30
Republic appearances. That made volunteers almost invisible and raised the typical
first-turn reading to 975 Force. Requiring level 3 to transfer into the regulars keeps
the free militia in play. The Armory still trains Fusiliers directly.

## Following the arrivals

We replayed the same 48 map seeds with the revised rules. No events were forced.
At AC 30 the 320 surviving original players had median armies of 14 fighters, with
seven fighters and 249 Force on the strongest tile. The Kingdom spreads its troops
across three cities and the Tomb. The Court concentrates them in one capital and
arrives later if the Spider Nest event fails. At AC 60 the 317 surviving original
players had 36 fighters in the median army, with ten fighters and 591 Force on the
strongest tile. The upper quartile there was 904 Force.

The first observation is the first turn boundary where the newcomer is alive. The
AI may already have moved units. The first four numeric columns are medians. The
last two columns count survivors at 20 and 50 turns after that observation.

| Newcomer | AC observed | Fighters | Fighters on strongest tile | Force there | Alive +20 | Alive +50 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Kingdom of the Second Sun | 32 | 15 | 4 | 294 | 11/11 | 11/11 |
| Court of Silk | 38 | 8 | 8 | 498 | 8/9 | 8/9 |
| Republic of Ash | 69 | 13 | 13 | 960 | 28/30 | 20/30 |

We also compared the strongest tile of each newcomer with that of every surviving
original player on the same map at that moment. The Kingdom had more Force in 44 of
73 comparisons, the Court in 44 of 60 and the Republic in 141 of 196. All 30
Republics still had three National Guard. In nine games the AI had already split
the initial army. After 50 turns the median surviving Republic held two cities. These
small samples measure local strength and early survival. They cannot tell us how
often a particular formation will win a battle.

**Armies after 50 turns.** Of the Kingdom's 173 fighters, 160 were Slitherkings,
Medjay, Lizardman Rangers or Solar Priests. The Court's four spider units accounted
for 66 of 75 fighters. The surviving Republics fielded 59 Fusiliers, 48 National
Guard, 25 Voltigeurs, 14 Grenadiers and 46 People's Cannons. That is 192 of 265
fighters (72.5%) using gunpowder. In 18 of the 20 Republics they were a majority.

For comparison, the 126 surviving original civilizations on those same maps at
that point had 134 Arquebuses, five copies of Teutorix, 44 Cannons and 19 Dwarven
Cannons, or 202 of 5,194 fighters (3.9%). Only one had a gunpowder majority. These
counts include troops from the starting force as well as subsequent recruits.

**Silk trade.** The Court opened a House in seven of its nine games. Five Courts
reached at least two simultaneous partners and one reached three. The four- and
five-partner rewards are covered by controlled trade tests. Neither occurred in
these games.

**Food at the Pyre.** We compared the Arsenal with and without its +4 Food on
the same seeds. In 29 games the Republic appeared on the same turn in both runs
and a capital was still present at the first five-turn check 10–14 turns later.
Without the ovens, 17 of 29 capitals were size one. With the ovens none were size
one and median population rose from one to three. The remaining site had no
capital at that check in either run. A poor site can still force the Republic to
shrink or send its Settler in search of farmland.

## Existing campaigns

Format 118 loads earlier campaigns, including games where these civilizations have
already arrived. They gain the technologies for their new armies. The Kingdom places
the pyramids in its remaining cities, beginning in the capital. The Royal Loom replaces
the Court's palace mana with Silk and opens its trade routes. The Republic swaps Chaos
Mana for Gunpowder, replaces its Archery Ranges with National Armories and gains the
Arsenal's food, an Armory and a Siege Workshop in its capital. Existing field units,
city populations and treasuries carry over. No event fires a second time. The full
starting forces apply to new arrivals, including those still to come in older games.

The public format 117 already has the four wild factions. The Armageddon preview
also used 117, with the expanded card tables and a single barbarian faction.
The loader distinguishes the two by their saved data fingerprints. Preview games
gain the other three wild factions and keep their existing equipment and buildings.

## Implementation

The serialized identifiers remain `SCALED_KINGDOM`, `BROOD` and `SCORCHED_HOST`. Card data
lives in `data/json/cards/doom_*.jsonc`. Birth and the Pyre are in `ffh/cards/new_civs_2.rs`,
with ongoing rules in `ffh/cards/armageddon_civs.rs`. The Black Widow reads hit history in
`ffh-battle`. Officer and lane bonuses use `engagement/arms.rs`. Leader responses use
`data/json/diplomacies.jsonc` and the card text. Source figures, leader portraits and icons
live in `tools/m7/roster`. The capital models live in `tools/hd2d/settle_monuments.py`.
