# Exiled Cards (Not in the True Wonder Pool)

When Great Person cards (suits + `SPELL_DISCOVER_CARD`) were scrapped in favour of **True Wonders** housed in barbarian strongholds (2026-12-17, `docs/CARDS.md`), **54 high-impact persistent cards** became capturable True Wonders (`ffh_core::deck::is_true_wonder`), with National/World Wonder buildings held directly inside their stronghold (`wonder_building`).

**Magocracy** has since moved to the regular government choices at Sorcery, leaving [53 active Wonders](STRONGHOLD_WONDERS.md). Its disabled technology entry preserves saved indices.

The **50 cards** below are excluded from barbarian stronghold spawning and unreachable in normal games:
- **30 one-shot world spells and new-civilization spawners** (`SpellInfo::once` or `SpellInfo::global`), which do not fit a capturable city wonder.
- **20 Tier C persistent cards** (`EXILED_WONDERS` in `crates/ffh-core/src/deck/mod.rs`) trimmed for being over-gated, plain stat sticks, high-micro, or non-national city-defense buildings that clash with capturable strongholds.

Their data and rules remain intact in `data/json/cards/` and `crates/ffh-core/src/ffh/cards/` so they can be repurposed later (for example, as epic lair relics, world rituals, or events).

## New-civilization spawners (8)

| Card | Tier | File | Notes / Future Home |
|---|---|---|---|
| Wake the Hill Clans | I | `engineer_wake_the_hill_clans.jsonc` | One-shot minor civ spawn; candidate for mountain lair / ritual |
| Free City Charter | II | `engineer_free_city_charter.jsonc` | One-shot city release; candidate for civic / diplomatic action |
| Call the Aifon | II | `merchant_call_the_aifon.jsonc` | One-shot sea civ return; candidate for coastal relic / ritual |
| The Condottieri Free State | III | `merchant_condottieri.jsonc` | One-shot mercenary civ spawn; candidate for high-gold ritual |
| Founding of the Dawn Knights | III | `prophet_dawn_knights.jsonc` | One-shot crusade order spawn; candidate for Order/Empyrean ritual |
| The Fey Court Awakens | III | `prophet_fey_court.jsonc` | One-shot fey civ spawn; candidate for ancient forest lair / ritual |
| Rite of the Necropolis | III | `prophet_rite_of_the_necropolis.jsonc` | One-shot undead civ spawn; candidate for Ashen Veil / Armageddon event |
| The Patrian Awakening | III | `sage_patrian_awakening.jsonc` | One-shot Patrian vassal spawn on Remnants of Patria; candidate for unique feature quest |

## One-shot world spells (22)

| Card | Tier | File | Notes / Future Home |
|---|---|---|---|
| Anointed Champion | II | `bard_anointed_champion.jsonc` | Grants Hero + 2 levels once; candidate for epic lair reward |
| Cultural Annexation | II | `bard_cultural_annexation.jsonc` | Flips border city once; candidate for Great Bard ability |
| Legacy of Kings | II | `bard_legacy_of_kings.jsonc` | Grants permanent leader trait once; candidate for palace/dynasty quest |
| Masque of the Red Death | III | `bard_masque_of_the_red_death.jsonc` | Global plague/unrest spell once; candidate for Armageddon / Undercouncil |
| Sing the Stones | II | `bard_sing_the_stones.jsonc` | Instant walls/fortifications once; candidate for ritual |
| The Usurper's Crown | III | `bard_usurpers_crown.jsonc` | Triggers rival civil war once; candidate for espionage / Undercouncil |
| Dragon's Oath | III | `bard_dragons_oath.jsonc` | Summons dragon ally once; candidate for epic lair / dragon hoard |
| Earthshaper's Decree | III | `engineer_earthshapers_decree.jsonc` | Mass terraforming spell once; candidate for late-game ritual |
| Bazaar of Wonders | III | `merchant_bazaar_of_wonders.jsonc` | One-shot wonder/artifact purchase; candidate for merchant event |
| Grand Order | III | `merchant_grand_order.jsonc` | Instant empire-wide production once; candidate for Golden Age perk |
| Mammon's Bargain | II | `merchant_mammons_bargain.jsonc` | Gold-for-power pact once; candidate for Esus / Mammon event |
| Oath of Fealty | II | `merchant_oath_of_fealty.jsonc` | One-shot vassalization / tribute spell; candidate for diplomacy |
| Purchase Charter | III | `merchant_purchase_charter.jsonc` | Buys a foreign city once; candidate for high-gold diplomatic deal |
| Transmutation Charter | II | `merchant_transmutation_charter.jsonc` | Converts resource once; candidate for alchemy ritual |
| Call of the Faithful | III | `prophet_call_of_the_faithful.jsonc` | Mass zealot levy once; candidate for crusade / religion ritual |
| Call the Leviathan | II | `prophet_call_the_leviathan.jsonc` | Summons sea monster once; candidate for Octopus Overlords ritual |
| Judgment of Junil | II | `prophet_judgment_of_junil.jsonc` | Smite evil armies once; candidate for Order ritual |
| Astral Leap | III | `sage_astral_leap.jsonc` | Teleports a stack once; candidate for Arcane Lore ritual / Tower perk |
| Mirror Colony | III | `sage_mirror_colony.jsonc` | Splits off a mirror colony once; candidate for arcane ritual |
| The Plagiarist's Lens | III | `sage_plagiarists_lens.jsonc` | Copied another civ's card once; obsolete without GP cards |
| Seal of Binding | III | `sage_seal_of_binding.jsonc` | Holds a world unit/hero for 20 turns once; candidate for Arcane ritual |
| Starmetal Meteor | II | `sage_starmetal_meteor.jsonc` | Drops a Mithril meteor once; candidate for Astronomy ritual / event |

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
