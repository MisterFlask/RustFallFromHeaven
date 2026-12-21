# Exiled Cards (Not in the True Wonder Pool)

Fifty cards of the old great-person deck are still in the data, and no normal game reaches them:
no stronghold houses them, and nothing discovers, researches or trades a card's technology
(`docs/CARDS.md`, section 1). The other 53 are the
[active stronghold Wonders](STRONGHOLD_WONDERS.md). **Magocracy**, the 104th card, has been an
ordinary government civic at Sorcery since 2026-12-19; its disabled technology entry only keeps the
indices of saved games.

- **30 one-shot cards**: world spells (`SpellInfo::once` or `SpellInfo::global`), eight of which
  found a new civilization. A spell cast once does not fit a city whose holder has the Wonder only
  while it holds the city. Out since the great-person cards became True Wonders (2026-12-17).
- **20 Tier C persistent cards** (`EXILED_WONDERS` in `crates/ffh-core/src/deck/mod.rs`), trimmed on
  2026-12-18 for being over-gated, plain stat sticks, high-micro, or non-national city-defence
  buildings that clash with capturable strongholds.

Their data and rules remain whole in `data/json/cards/` and `crates/ffh-core/src/ffh/cards/`, so they
can be repurposed (as epic lair relics, world rituals or events). The "candidate for" notes below
are ideas: none is built or approved. A card's exact effect is its `help` text in its file; some of
those texts still speak of the great-person deck ("Drawn by evil civilizations only").

## New-civilization spawners (8)

| Card | Tier | File | Notes / Future Home |
|---|---|---|---|
| Wake the Hill Clans | I | `engineer_wake_the_hill_clans.jsonc` | One-shot giant vassal on unowned hills; candidate for mountain lair / ritual |
| Free City Charter | II | `engineer_free_city_charter.jsonc` | One of your cities becomes a friendly one-city civilization with a Wall of Stone; candidate for civic / diplomatic action |
| Call the Aifon | II | `merchant_call_the_aifon.jsonc` | One-shot sea-people vassal on an unowned coast; candidate for coastal relic / ritual |
| The Condottieri Free State | III | `merchant_condottieri.jsonc` | One-shot mercenary vassal spawn; candidate for high-gold ritual |
| Founding of the Dawn Knights | III | `prophet_dawn_knights.jsonc` | One-shot vassal knightly order of the Order; candidate for Order/Empyrean ritual |
| The Fey Court Awakens | III | `prophet_fey_court.jsonc` | One-shot fey vassal in an unowned forest of 12 or more plots; candidate for ancient forest lair / ritual |
| Rite of the Necropolis | III | `prophet_rite_of_the_necropolis.jsonc` | One-shot undead civ on the three City Ruins nearest your capital; candidate for Ashen Veil / Armageddon event |
| The Patrian Awakening | III | `sage_patrian_awakening.jsonc` | One-shot Patrian vassal spawn on Remnants of Patria; candidate for unique feature quest |

## One-shot world spells (22)

| Card | Tier | File | Notes / Future Home |
|---|---|---|---|
| Anointed Champion | II | `bard_anointed_champion.jsonc` | Grants Hero and the experience for two promotions once; candidate for epic lair reward |
| Cultural Annexation | II | `bard_cultural_annexation.jsonc` | Flips a city near your borders where you have 30% of the culture, without war; candidate for Great Bard ability |
| Legacy of Kings | II | `bard_legacy_of_kings.jsonc` | Grants permanent leader trait once; candidate for palace/dynasty quest |
| Masque of the Red Death | III | `bard_masque_of_the_red_death.jsonc` | Halves the population of one visible city of a civilization you are at war with; candidate for Armageddon / Undercouncil |
| Sing the Stones | II | `bard_sing_the_stones.jsonc` | City Ruins you have seen within 3 plots of your borders become your cities, size 3; candidate for ritual |
| The Usurper's Crown | III | `bard_usurpers_crown.jsonc` | A third of the cities of a rival with 8 or more secede under the Usurper; candidate for espionage / Undercouncil |
| Dragon's Oath | III | `bard_dragons_oath.jsonc` | Sylvarith, a dragon, joins you in your capital; candidate for epic lair / dragon hoard |
| Earthshaper's Decree | III | `engineer_earthshapers_decree.jsonc` | Every empty land plot in your borders gets its best improvement at once; candidate for late-game ritual |
| Bazaar of Wonders | III | `merchant_bazaar_of_wonders.jsonc` | Completes a world wonder one of your cities is building, for 3 gold a hammer; candidate for merchant event |
| Grand Order | III | `merchant_grand_order.jsonc` | Every city completes its current unit or ordinary building, up to 10 turns of production; candidate for Golden Age perk |
| Mammon's Bargain | II | `merchant_mammons_bargain.jsonc` | +1500 gold and +10 Armageddon counter; candidate for Esus / Mammon event |
| Oath of Fealty | II | `merchant_oath_of_fealty.jsonc` | A civilization you are at war with, at a third of your power or less, becomes your vassal; candidate for diplomacy |
| Purchase Charter | III | `merchant_purchase_charter.jsonc` | Buys a city of 5 population or less from a civilization at peace with you; candidate for high-gold diplomatic deal |
| Transmutation Charter | II | `merchant_transmutation_charter.jsonc` | Turns one resource you own into another of its group; candidate for alchemy ritual |
| Call of the Faithful | III | `prophet_call_of_the_faithful.jsonc` | Your state religion's heroes that no player has alive join you; candidate for crusade / religion ritual |
| Call the Leviathan | II | `prophet_call_the_leviathan.jsonc` | The Leviathan joins you, or a Kraken while one lives; candidate for Octopus Overlords ritual |
| Judgment of Junil | II | `prophet_judgment_of_junil.jsonc` | 20 turns of enforced truce with one civilization; candidate for Order ritual |
| Astral Leap | III | `sage_astral_leap.jsonc` | Moves your units on one of your cities' plots to a land plot you see; candidate for Arcane Lore ritual / Tower perk |
| Mirror Colony | III | `sage_mirror_colony.jsonc` | Founds two of your cities on the largest unowned region, with a Mirror Gate to your capital; candidate for arcane ritual |
| The Plagiarist's Lens | III | `sage_plagiarists_lens.jsonc` | Learned a card another civilization knew; obsolete without great-person cards |
| Seal of Binding | III | `sage_seal_of_binding.jsonc` | Holds a world unit/hero for 20 turns once; candidate for Arcane ritual |
| Starmetal Meteor | II | `sage_starmetal_meteor.jsonc` | Puts Mithril on an empty plot near your borders; candidate for Astronomy ritual / event |

## Trimmed Tier C persistent cards (20)

| Card | Tier | File | Reason Exiled |
|---|---|---|---|
| Golems of the Earthmother | III | `prophet_golems_of_the_earthmother.jsonc` | Over-gated (Runes state religion + Holy City + Mithril Working + Mithril) |
| Templar | II | `prophet_templar.jsonc` | Over-gated (Order-exclusive Crusader promotion only) |
| Pillar of Dawn | III | `prophet_pillar_of_dawn.jsonc` | Too slow/expensive (500🔨 doubling ritual for local healing) |
| The Unconquered City | II | `bard_unconquered_city.jsonc` | Conceptually incompatible with a capturable stronghold (lost on capture) |
| Moat | I | `engineer_moat.jsonc` | Non-national city-local defense building |
| Thunderhead Tower | II | `sage_thunderhead_tower.jsonc` | Non-national city-local defense building |
| Harbor Chain | II | `engineer_harbor_chain.jsonc` | Non-national coastal city-local defense building |
| Last Stand Hymn | II | `bard_last_stand_hymn.jsonc` | Non-national city-local defense building |
| Academy of War | II | `bard_academy_of_war.jsonc` | Plain stat stick (+5 XP land units) |
| Admiralty | II | `merchant_admiralty.jsonc` | Plain stat stick (+5 XP naval units) |
| Sanctified Steel | II | `prophet_sanctified_steel.jsonc` | Plain stat stick (Demon/Undead Slaying) |
| Agares's Well | II | `prophet_agares_well.jsonc` | Minor utility (+1 chosen mana, +3 AC) |
| Stoicism | II | `sage_stoicism.jsonc` | Spreadsheet civic (no war weariness, −15% culture) |
| Gold Standard | III | `merchant_gold_standard.jsonc` | Spreadsheet civic (2g/hammer rush, −20% research) |
| Muster | II | `bard_muster.jsonc` | Passive hammer-to-XP process |
| Pioneers | I | `engineer_pioneers.jsonc` | Worker-speed utility, low excitement |
| Trench | I | `engineer_trench.jsonc` | Worker-micro tile defense improvement |
| Wayside Shrines | I | `prophet_wayside_shrines.jsonc` | Minor road healing convenience |
| Tidecall of Danalin | II | `prophet_tidecall_of_danalin.jsonc` | Slow/gimmicky 150🔨 single-tile sinking ritual |
| Wheeled City | III | `engineer_wheeled_city.jsonc` | Gimmicky city-packing mechanic |
