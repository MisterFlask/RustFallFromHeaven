# The decks as built

The stronghold Wonders (the cards that were once a great-person deck) and the Armageddon deck: how
they work in the code, and how a card is added. The design, the owner's verdicts and every card's
first spec are in `docs/DECKS.md` and `docs/DECKS_ROUND8.md`; this file is the implementation, and
where they differ this one is right.

The 103 cards in the data are **53 True Wonders**, each housed by a barbarian stronghold (section 1),
and **50 exiled cards** that no normal game reaches (docs/EXILED_CARDS.md). A 104th, Magocracy, is an
ordinary civic. Section 5 says which is which. The Armageddon deck (section 4) is separate: 16 cards,
all in play.

## 1. True Wonders in barbarian strongholds

*(Since 2026-12-17/18, in place of the great-person deck. Great people carry no cards: the draw,
`Unit::card`, `SPELL_DISCOVER_CARD` and the rules that read a card's suit or alignment are gone.)*

**Current roster** — [53 stronghold Wonders, their rewards, and former names](STRONGHOLD_WONDERS.md). Magocracy is a Government civic unlocked by Sorcery. Citadels, relics, and other Wonders have their own names. Keep the name of a prebuilt Wonder building identical to its map label, and give ordinary unlocks such as units, promotions, and constructible buildings their own names.

**A True Wonder is a card tech** (`TechInfo::card.is_some()`) in the curated persistent pool (`ffh_core::deck::is_true_wonder`). It is never researched or traded (`disable` is forced).

**"True Wonder" is the code's and this document's name; the player reads "Wonder"** (the owner, 2026-12-19: "True Wonders are not intended to be different in any way from Wonders. (It is an incidental fact that stronghold wonders can't be built by the player directly.)"; and no internal jargon in what the player reads: `no_text_names_a_true_wonder` in `crates/ffh-play/tests/cards.rs`). There is no player-facing category of its own and no keyword of its own; the wording of each line below is the 2026-12-19 change's.
- A True Wonder's effects open with `Wonder. Starts the game in a Stronghold; cannot be built.` (the Stronghold keyword marked; `view/help/tech.rs` `card_lines`), then `Gaining it spreads <religion> to three of your cities.` where it has a faith.
- A city that holds one: its plot tooltip's `✦ Wonder: <name>`, the HD-2D plate's ribbon (the name) and the ribbon's tooltip `✦ Wonder: <name>` with its help; the city screen's section `✦ Wonder`; the research screen's `✦ Wonders: <name> (<city>), ...`.
- The log: `Wonder gained with <city>: <name>.` and `Wonder lost with <city>: <name>.`
- The tier (`band`) is the stronghold's, not the Wonder's: it is shown only on a barbarian stronghold, beside the keyword (`Stronghold (tier II)`, and `· II` on its ribbon), and the Stronghold reminder says what it is. A civilization's city shows none.
- The twelve whose tech allows a World or National Wonder building (`deck::wonder_building`: the building stands in the stronghold and is never built) are one thing to the player, the Wonder: its help states the effect directly (no "Allows the ...", no production cost), the generated "Can Construct" line leaves its building out (`card_unlocks`), and the building's own entry does not list the Wonder as its requirement (`view/help/building.rs`). The city screen shows such a Wonder twice: its Wonder section, and its building in the Buildings list.

**Where the rules do not yet treat a True Wonder as a wonder** (found 2026-12-19, not changed; the intent above says none of these is meant). The rules' wonder checks look at buildings, so they see the 2 True Wonders with a World Wonder building, see the 10 with a National Wonder building as national wonders (which limits nothing: `MAX_NATIONAL_WONDERS_PER_CITY` is -1 in this data), and do not see the 41 without a building:
- `City::num_world_wonders`: Purchase Charter cannot buy a city with a World Wonder (`purchase_charter_eligible`, `world_spells.rs`), Hyborem's Whisper values one higher (`custom.rs`), the AI values one higher as a target (`campaign.rs`, `naval.rs`). A city holding one of the 51 others counts as having none. (The AI's raze choice checks `City::wonder` itself.)
- The AI's price of a city (`prices.rs`) adds the production cost of its World Wonder buildings: nothing for the 51 others.
- Score: the legacy score's wonder points (`Player::wonders_score`, 5 a wonder building) count none for the 41 without a building. The game score (score v2: people, land, knowledge) has no wonder part; a True Wonder's technology adds 1 to its holders' knowledge (`get_tech_score`), a wonder building nothing.
- A True Wonder's technology is its team's: every member of the team of the city's owner has what it allows. A wonder building's effects are its owner's.

- **Tier (`band`, 1 to 3):** sets the strength of the barbarian stronghold that houses the wonder at map generation (`Game::place_wonder_strongholds`, `crates/ffh-core/src/deck/mod.rs`).
- **Direct National/World Wonder buildings (`wonder_building`):** any True Wonder that unlocks a National or World Wonder building (`max_player_instances == 1 || max_global_instances == 1` — e.g. *Wall of the Kings*, *Orrery of Ceridwen*, *Elemental Foundry*, *Dome of the Second Sky*, *Living Walls*, *Arcane Fortress*, *Junil's Hall of Mercy*, *Admiralty Prize Court*, *Spire of the Archmagi*, *Maponos's Cradle*, *Homunculus Vats*, *Gilded Legion Hall*) is **pre-built directly inside the barbarian stronghold** at mapgen, cannot be constructed elsewhere while placed, and is **always preserved on capture** and spared by Earthquake and city fires (firing on-acquisition hooks such as *Dome of the Second Sky*'s site reveal and resetting *Gilded Legion Hall*'s chosen civ).
- **Faith (`card_religion`):** claiming a wonder with a faith spreads that religion to three of the conqueror's cities without it, the most populous first.

**Strongholds at map generation** (`Game::place_wonder_strongholds`, called from `set_initial_items`, skipped under `GAMEOPTION_NO_BARBARIANS`):
- Places `(alive_civs + 2).clamp(3, 12)` strongholds. A quarter (rounded down, at least 1) are tier III, half of the rest (rounded down, at least 1) tier II, and what remains tier I.
- Distance (`find_wonder_stronghold_plot`): at least 8 plots from every starting plot for tier I, 9 for II and 11 for III, and at least 6 from any city; where no plot fits, 8 and 4. Tiers I and II favour contested ground between civilizations, tier III remote land.
- A True Wonder the game options make useless is not drawn (`Game::wonder_barred_by_options`): the Orrery of Ceridwen with No Armageddon Counter, False Colours with Always Peace or Permanent War or Peace, the Herald of Agares with No Ashen Veil.
- Each stronghold houses one unique True Wonder (`City::wonder`, plus its National/World Wonder building if any) and is staffed with garrison-locked defenders (`UNITAI_CITY_DEFENSE`, held in the city by `ffh-ai/src/units.rs`):
  - **Tier I:** pop 2, Palisade, 2 Warriors + 1 Archer (City Garrison I).
  - **Tier II:** pop 4, Walls, 2 Axemen + 2 Archers + 1 Adept (Combat I, City Garrison I).
  - **Tier III:** pop 6, Walls + Mage Guild, 2 Champions + 1 Hill Giant + 2 Longbowmen + 1 Mage (Combat II, City Garrison II).
- **What a stronghold trains** (`ffh-ai` `production::stronghold`): only what refills the garrison it was founded with. While its garrison is below its staff it trains FfH2's barbarian list's pick, without the list's two unique units, as `UNITAI_CITY_DEFENSE`; with its garrison full it trains nothing (its queue stays empty). Staff (`Game::city_stronghold_staff`): the tier's defenders above, the handicap's barbarian defenders (0 in every handicap's data) and the two archers every barbarian city is founded with. Garrison (`Game::city_stronghold_garrison`): the owner's `UNITAI_CITY_DEFENSE` units in the city that are not city guards. The Acheron and Tumtum are born in barbarian towns that are not strongholds, as they were before there were strongholds. This is a default chosen in the AI work of 2026-12-18, not the owner's decision: before it a stronghold trained from FfH2's barbarian list without end from turn 0, and one trained the Acheron on turn 0 of every game (measurements: docs/AI_LOG.md, "Strongholds train only their garrison").

**How a stronghold changes hands** (`Game::city_is_stronghold`: a barbarian city that holds a True Wonder; 2026-12-19). By capture only, with one exception:
- **No culture revolt.** Any other barbarian city joins the civilization whose culture leads on its plot, with no garrison test and no warning revolt (FfH2's rule, `plot_do_culture`); a stronghold never revolts. A civilization's borders can close around it; the city stays the barbarians' until it is taken.
- **Rantine's Convert City takes one and consumes him** (the owner's rule, 2026-12-19). Its requirement is unchanged (he stands in the city and no barbarian unit there out-rates him); converting any other barbarian city leaves him alive.
- **Loki's Disrupt never flips one** (the culture loss and the anger stay; its help says so), **Hyborem's Whisper never gives one** (`cf_get_ashen_veil_city` passes it over), and Cultural Annexation (an exiled card) cannot target one.
- A wonder city a civilization holds is not a stronghold: it revolts, is traded and is converted as any city of that civilization; one the barbarians retake is a stronghold again.
- Why: the owner's direction of 2026-12-19, that a stronghold be tricky to take and need some commitment. In 24 games (seeds 1-24, six civilizations, Standard map, Quick) 90 of the 192 strongholds changed hands, and 54 of the 90 without a fight: 38 by culture revolt (8 of the 10 tier III strongholds taken went this way) and 16 to Rantine; 36 fell to an assault, which cost the AI 7 units lost for a tier I. With the rule, in the same games: 55 changed hands, 51 by assault (30 of the 72 tier I, 13 of the 72 tier II, 8 of the 48 tier III; 6.5, 6.2 and 8 units lost for one) and 4 to Rantine. Rantine's rule is the owner's; no culture revolt, Disrupt and Hyborem's Whisper are defaults of that review, not the owner's decisions.
- Told to the player: the Stronghold keyword (`KEYWORD_STRONGHOLD`) with its tier on the city's plot tooltip and on the HD-2D plate's mark, and Convert City's help (`TXT_KEY_SPELL_CONVERT_CITY_RANTINE_HELP`; a unit's spell action shows its keywords' reminders since then). Its reminder: "A barbarian city that holds a Wonder. Changes owner only by capture or Rantine's Convert City. Never revolts to culture. Trains units only to refill its garrison. Tier I to III: garrison strength." Screenshots: `docs/shots/strongholds/` (`ffh-play stage stronghold`, and `stage stronghold-building` for a Wonder with its building; `tools/stronghold-shots.mjs`).
- The AI (defaults, the rule's answer; docs/AI_LOG.md): Rantine converts plain barbarian cities first and a stronghold only when no plain one he can convert is in reach (`ffh-ai` `civs/clan_of_embers.rs`); a conquest that holds a True Wonder is never razed (`diplomacy::raze_conquered_city`).
- Open (the owner's call): an AI civilization at peace with the barbarians (a leader with the Barbarian trait: the Clan's two, the Doviello's Charadon; 13 of the 144 players of the 24 games) never declares war on them, so it took no stronghold by assault: the Clan gets the one Rantine converts and Charadon none, other than from a civilization that took one. The rules do not forbid the declaration (`team_declare_war_refusal`): it ends the peace with every barbarian. No Barbarians (a new-game option) places no strongholds, so that game has no True Wonders. A human conqueror may raze a stronghold, which removes its True Wonder from the game. The handicap's barbarian defenders are 0 in every handicap's data, so a stronghold is as strong on every difficulty.

**True Wonder ownership** (`Game::team_sync_wonder`):
- Content gates on the wonder tech through `prereq_tech` / `team_is_has_tech` (or directly on the preserved wonder building inside the stronghold).
- Holding a city with `City::wonder == Some(w)` grants `w` to a non-barbarian team (`player_acquire_city_as`). Barbarians guard strongholds without claiming their empire-wide tech (though pre-built defensive buildings like *Living Walls* and *Arcane Fortress* actively defend the stronghold).
- Losing the city (capture, transfer, or razing in `city_kill_as`) revokes `w` from the old team if it holds no other copy, and reverts any civic whose `tech_prereq == Some(w)` to that category's default civic.

**A Wonder's promotion** (Wardance, Shieldbearer, Fire Arrows, Spellbreaker, Spellsword, Evoker, Abjurer, Battlemage, Halo, Contingency, Gravity Well; `GameData::card_promotions`) is outside the career tree of 2026-12-20 (docs/PROMOTIONS.md). A land unit takes one only after both career choices, once its team has the Wonder and it meets the promotion's class, level and spell requirements; it holds at most one, and the pick costs no level (`Game::unit_promotion_options`). Ships have no career and pick Leviathan Harpoons as an ordinary promotion.

**AI:** each card's own content acts through `ffh-ai` next to the system it belongs to (`ext::CONTENT_TURN`, production, casting).

## 2. A card's files

**Data:** one file per card, `data/json/cards/<suit>_<name>.jsonc` (`sage_abjurer.jsonc`).
The loader (`add_card_files`, `crates/ffh-data/src/lib.rs`) appends each member's entries to its
info table, after the table's own entries, files in name order:
- each member is an info table, named as its file is without `.jsonc` (`techs`, `units`,
  `unit_classes`, `promotions`, `buildings`, `building_classes`, `spells`, `improvements`,
  `builds`, `civics`, `projects`, `civilizations`, `leader_heads`, ...);
- `text` is an object of the card's English text (TXT_KEY -> string).

A card's file holds its tech and everything the card adds. The tech is
`TECH_CARD_<NAME>`, its name `TXT_KEY_TECH_CARD_<NAME>`, and its `help` is the card's effect in
bare rules text (CLAUDE.md, "Rules text and tooltips").

```jsonc
// G05 Abjurer (docs/DECKS_ROUND8.md)
{
  "techs": [
    {
      "type": "TECH_CARD_ABJURER",
      "description": "TXT_KEY_TECH_CARD_ABJURER",
      "help": "TXT_KEY_TECH_CARD_ABJURER_HELP",
      "civilopedia": "TXT_KEY_TECH_CARD_ABJURER_PEDIA",
      "advisor": "ADVISOR_SCIENCE",
      "cost": -1,
      "advanced_start_cost": -1,
      "band": 2,
      "and_pre_reqs": ["TECH_ALTERATION"],
      "card_suit": "UNITCLASS_SCIENTIST",
      "flavors": {"FLAVOR_SCIENCE": 1}
    }
  ],
  "promotions": [ /* PROMOTION_ABJURER, "tech_prereq": "TECH_CARD_ABJURER", ... */ ],
  "text": {
    "TXT_KEY_TECH_CARD_ABJURER": "Sanctum of Abjuration",
    "TXT_KEY_TECH_CARD_ABJURER_HELP": "...",
    "TXT_KEY_TECH_CARD_ABJURER_PEDIA": "..."
  }
}
```

`card_suit` is what makes a tech a card (`TechInfo::card`); the suit itself, like
`card_block_alignment`, is read by no rule now. `band` is the tier of the stronghold that houses the
card, and `card_religion` the faith that gaining it spreads. A new card with no `once` or `global`
spell, and not listed in `EXILED_WONDERS`, joins the stronghold pool by itself. The tech's name is the
stronghold's label on the map, and what it unlocks keeps a name of its own ("Current roster",
section 1); the files keep the cards' first names.

**Rules code:** a card's callbacks (`py_result`, `py_requirement`, `py_targets`, promotion
`py_per_turn`) go in `crates/ffh-core/src/ffh/cards/<batch>.rs`, one module per batch of cards
(`map_rules.rs`, `world_spells.rs`, `battle_magic.rs`, ...; `world.rs` holds the shared helpers).
Each module registers them by name in its `find_*` lookups and is listed in `cards::MODULES`. Rules that are not callbacks go where the rule they change lives, with a
comment naming the card.

**Counts:** tests that count a table, or check every entry of it against FFH2's numbers, count the
game's own entries: the first `len() - card_entry_count(table)` ids.

**Records:** each card that changes the rules is listed in docs/PORTING.md ("Changes from
FFH2", the decks entry), and has its row in section 5 below.

**New data keys** the cards read (each has its reader in `ffh-data` and its line in ffh-play's
help):

| Table | Key | Card | What it does |
|---|---|---|---|
| techs | `peak_movement` | Mountaineering | the team's land units enter peaks (3 moves); +50% defence and sight 3 there |
| techs | `strait_crossing` | Ferries | the team's land units enter a one-plot strait (water with land on two opposite sides) as land |
| techs | `forest_paths` (features) | Forest Paths | in the team's borders its units cross these features as open ground; units at war with it that start their turn in them there have one move fewer (never below one) |
| improvements | `land_bridge` | Causeway | land units move onto and over the water plot as over land; ships cannot enter it; built next to land |
| improvements | `canal` | Canal Locks | ships enter the land plot unless it is in the land of a civ at war with them; built next to water or another canal |
| improvements | `city_heal_tech` (tech) | Siege Lines, Wayside Shrines | units of a team that knows the tech heal on the plot as in a city of their own |
| improvements | `enemy_city_adjacent` | Siege Lines | built only next to a city of a team the builder is at full war with (not a raid war; the barbarians too), then also in its land |
| improvements | `requires_route` | Wayside Shrines | built only on a plot with a route |
| buildings | `border_stops_enemies` | Wall of the Kings | land units at war with the owner, and barbarians, that enter its borders end their move there |
| buildings | `blocks_enemy_ships` | Harbor Chain | ships at war with the city's owner cannot enter the water plots next to the city |
| buildings | `conquest_keeps_all` | Hall of Judgment | the owner's conquests keep every building that can be captured, and lose no population |
| buildings | `naval_capture_percent` | Prize Courts | the owner's ships capture the ships they defeat with this chance (`UNITCOMBAT_NAVAL` both: no sea animal or beast) |
| promotions | `false_colours` | False Colours | the unit may attack units of a civ at peace without a declaration; the war is declared at the battle, whose defenders get no defensive strikes and no fortification |
| buildings | `pre_battle_damage` `{row, percent, damage_type}` | Thunderhead Tower | at the start of every battle at its city but a later battle of an assault (docs/ENGAGEMENTS.md, "Pressing on at a city"), each attacking unit in `row` (`FRONT`, `MIDDLE`, `REAR`) loses `percent` of its max HP, cut by its resistance to `damage_type`, never below 1 HP; after the morale check and the defensive strikes, not on units that sat out; logged as `LogEvent::BuildingStrike` |
| buildings | `guard_ranged_resist` | Arcane Fortress | percent less damage its city's guards take from bombards on the map and from BOMBARD and SHOOT in battle (`sentinel_ranged_resist`, of its Sentinels, until 2026-11-30) |
| buildings | `guard_unit` | Living Walls | its city's guards are of this unit type when it is the highest rank among the city's buildings' (docs/SIEGES.md; the Living Walls': `UNIT_TREANT_GUARD`, HP 90, attack 100, defence 30, magic defence 30, defined in the card's file; until 2026-11-30 `sentinel_unit` gave its Sentinels the Treant's attack and HP) |
| buildings | `guard_muster_change` | Free City Charter | percent more guard muster progress a turn for its city (docs/SIEGES.md; `sentinel_repair_change` until 2026-11-30) |
| buildings | `hold_melee_passes` | Moat | in the first battle at its city each game turn (no battle report at the city this turn), the attacker's STRIKE, CHARGE and STAB actions in passes 1 to N are spent (`Note::Held`, nothing drawn); the Moat's 1: the first pass (`hold_melee_rounds`, round 1, until 2026-11-29) |
| buildings | `last_stand_damage` | Last Stand Hymn | in a battle at its city, once half the defender's committed units (its guards counted as any unit) have fallen, the rest deal this percent more damage |
| buildings | `never_lost_damage` | The Unconquered City | while its city has never changed hands (`never_lost` and its original owner owns it), its defenders (its guards among them) deal this percent more damage (the pairs' percentage) |
| buildings | `exclusive_with` `[class]` | Elemental Forge | a city with a building of one of these classes cannot build it |
| improvements | `engagement_attacker_first_round_percent` | Trench | the attacker's hits in battles on its plot, the whole battle, percent (80; `GroundRule::Trench`; 60 in round 1 until one-round battles, 2026-11-29; was -3 attacker slots until frontage went, 2026-11-21) |
| units | `engage_first_pass` `{action, pattern}` | Siege Colossus | what it does in a battle's first pass from any row (`engage_first_round`, all of round 1, until 2026-11-29), with the row's count, in place of the row's action; its pattern then (`SINGLE` without one) |
| units | `bombard_range` | Siege Colossus | it bombards a city this many plots away (a city on a plot its team has revealed; absent: the adjacent ones) |
| units | `bombard_besieges` | Siege Colossus | a city it bombards counts as besieged until the city's next turn (`City::besieged_by_bombard`) |
| promotions | `first_melee_pattern` | Wardance | the attack pattern of its unit's first STRIKE or CHARGE each round (pass 1) |
| promotions | `heal_behind` | Templar | after the battle's first pass, when the battle goes on, its unit heals the nearest ally behind it in its lanes this many HP (the Templar's 10; 20 at each round's end until 2026-11-29; an event with pass 0; nothing drawn) |
| promotions | `unit_classes` `[class]` | Templar | only units of these classes may take it |
| promotions | `attack_damage_type` | Elemental Forge | its unit's physical attack deals this damage type: the target's resistance to it cuts the attack (as a typed strength's) |
| terrains | `no_improvement` | The Sky Falls (Crater) | no improvement can be built on a plot of this terrain, or of a temporary terrain over it, whatever its plot type allows (no mine on Crater's hills); routes can (`plot_can_have_improvement`) |
| terrains | `unworkable` | The Sky Falls (Crater) | no city works a plot of this terrain, or of a temporary terrain over it (`city_can_work`; the governor and the AI place citizens through it) |
| buildings | `global_counter_commerces` (commerces) | Orrery of Ceridwen | its city's commerce per 10 points of the Armageddon counter |
| buildings | `doom_sight` | Orrery of Ceridwen | how many unrevealed Armageddon cards ahead its owner sees (the Orrery: 2) |
| spells | `py_target_label` | (choice spells; Purchase Charter, Bazaar of Wonders) | the callback naming a `choice` target's option, or adding to another target's name (a city's price; section 3) |
| spells | `cast_from_selection` | Astral Leap | a card's world spell whose effect depends on its caster: offered on a selected unit that can cast it, not among the empire's world actions |
| units, promotions | `battle_spell_power` | Evoker | percent more damage of its damage spells, the magic bolt and Wonder's damage outcomes included |
| units, promotions | `battle_damage_only` | Evoker | it casts no charm, hex or heal (nor Wonder's other outcomes) |
| units, promotions | `battle_spell_pattern` | Battlemage | its damage spells and bolt hit with this pattern in place of their own |
| units, promotions | `battle_front_caster` | Battlemage | from the front row it casts as many spells as from its best row |
| units, promotions | `battle_hex_ward` | Abjurer | while on the field, the enemy's hexes have no effect on its side, the pre-battle hexes included |
| units, promotions | `battle_end_charms` | Abjurer | while on the field, the enemy side's charms end at the start of the battle's second pass (of each round after the first until 2026-11-29) |
| units, promotions | `battle_presence` | Gravity Well, The Whisperer | a pre-battle hex of its presence in the line at the start: `GROUNDING` (the enemy's charges are strikes for the battle), `MADNESS` (in the battle's first pass the enemy's fighter with the highest A, a guard as any unit, hits its own side) |
| units, promotions | `battle_revive` | Halo | once per battle its heal also brings back the first fighter of its side that fell, at this percent of its HP, in its cell if free, else the rear cell of its lanes (a guard as any unit); the kill is undone; offered only to a unit that heals in battle |
| units, promotions | `battle_dispel` | Spellbreaker | each hit it lands ends the target's charms and its dispellable promotions' attack, defence, magic defence and first strikes for the battle |
| units, promotions | `battle_damage_vs_summons` | Spellbreaker | percent more damage to units with a duration and to illusions |
| units, promotions | `battle_spell` | Homunculus Vats | it knows this battle spell, whatever the spell's prerequisites; one such promotion a unit |
| units, promotions | `strike_spell` | Spellsword | in place of its first strike each round it casts this spell, with half its attack as its magic; one such promotion a unit |
| units, promotions | `opening_cast` | Contingency | a defender: it casts its damage spell (else the bolt) before round 1; the promotion is then lost |
| units, promotions | `death_recall` | Contingency | a killing hit takes it out of the battle (no roll, even in a city); it returns to its capital with 1 HP and the promotion is lost; only with a capital |
| units | `battle_familiar` | Familiars | it binds to a caster (its `summoner`, `SPELL_BIND_FAMILIAR`); when both fight in the same squad, it takes the first spell or shot aimed at that caster, and the auto formation puts it in the caster's lane |
| spells | `battle_illusions` `{count, hp}` | Illusory Host | illusory soldiers cast with the caster's first spell action (below) |
| spells | `battle_charm` `"rows": "REAR"`, `"skip"` | Lullaby of Ceridwen | a charm or hex on the side's rearmost row in use; a hex that makes the fighters it lands on skip their next action; cast as the battle opens, as every charm and hex (docs/ENGAGEMENTS.md, "Battle spells") |
| civilizations | `unit_promotion` | The Fey Court Awakens, Founding of the Dawn Knights | a promotion every land unit of the civilization gets when it is created (`unit_init`) |
| traits, civics | `unit_rush_gold` | The Condottieri Free State (a trait), Gold Standard (a civic) | its player buys units at this many gold per hammer left, under any Labor civic (the most its traits and civics give; the gold hurry, `player_unit_rush_gold`) |
| buildings | `defender_defense` | Free City Charter | percent more defence for the units fighting in the city (the most of its buildings; an engagement's defence terms) |
| techs | `card_block_alignment` | Font of Rebirth | nothing now: it kept players of this alignment from drawing the card, and no rule has read it since the draw went (2026-12-17) |
| buildings | `train_units` `[{unit, cost, bonus, national}]` | Beast Market, Elemental Foundry | the city trains each unit (one without a cost of its own) at `cost`, where it has `bonus`; past `national` units of the class, each costs `NATIONAL_UNIT_OVER_LIMIT_COST_PERCENT` |
| buildings | `free_bonus_choices` | Agares's Well | when it is built its owner chooses one of these resources (`Controller::choose_free_bonus`; kept in `City::free_bonus_choices` while the city has the building); the city has one of it |
| buildings | `free_promotion_choices` | Spire of the Archmagi | a unit trained in the city takes one it can acquire, its owner's choice (`Controller::choose_free_promotion`) |
| buildings | `rebirth_range`, `rebirth_promotion` | Font of Rebirth | the first time a land unit of the owner would die in a battle on land within the range, it is carried to the city at 10% of its HP and gains the promotion; a unit with it dies normally; city guards and a battle's summons are not saved, a unit a map unit's kill created is (`engagement/apply.rs`) |
| buildings | `free_unit_turns`, `free_unit_classes` | Maponos's Cradle | every N turns after it is built, a free unit of the first class that applies (a city founder only while a site on its landmass within 10 plots is free) |
| civics | `unit_cost_modifier`, `unit_combat_cost_modifiers` | Magocracy | percent change to the cost of every unit, and of the units of each unit combat |
| civics | `no_war_weariness` | Stoicism | war weariness causes no unhappiness |
| processes | `production_to_experience` | Muster | hammers per point of experience to the units in the city |
| improvements | `claim_range`, `min_city_distance` | Trading Post | its plot and the land plots within the range are its builder's territory whatever the culture (it is built only outside every border); built only that many plots or more from every city |
| builds | `same_builders_as` | Trading Post (the Fort's builders: workers); Siege Lines, Canal Locks, Wayside Shrines, Trench (the Road's: workers, docs/WORKS.md); Causeway (the Work Boat's) | every unit that can do that build can do this one (set in the units' `builds` at load; a card's file cannot edit the units') |
| spells | `ritual_charge` (a project) | Weather Engine, Tidecall of Danalin | each completion of the ritual leaves its city a charge (`City::ritual_charges`); the spell is cast only by a unit in a city of its owner holding one, and spends it; a city holding a charge does not build the ritual again (section 3, "Rituals") |
| projects | `repeat_cost_percent` | Pillar of Dawn | each completion by a team makes the ritual's next cost this percent of the last (200: twice; at most 16 times) |
| buildings | `reveals_sites` | The Second Sky | when built or when its city is gained, its owner's team has every plot with a mana resource, a unique feature, a lair (an improvement that spawns) or a goody hut revealed |
| civilizations | `hills_yield_change` (yields) | Wake the Hill Clans | the yields each plot on hills it owns gives more (`plot_calculate_nature_yield`) |
| units, promotions | `battle_shield` | Shieldbearer | in the front row, the SHOOT, BOMBARD and SPELL aimed at a unit in its lanes hit it instead; it takes this percent less damage from SHOOT, BOMBARD and SPELL hits |
| promotions | `damage_vs_guards` (the unit key, on a promotion too) | Fire Arrows (100), Siege Colossus (100, on the unit) | percent more damage of its hits to city guards, added to its unit type's (`damage_vs_walls` until 2026-11-30; Fire Arrows' `shots_at_walls`, its SHOOT taking the Sentinels first, went with the Sentinels) |
| units, promotions | `battle_drums` | War Drums | while it is committed (and does not sit out), its side is immune to fear at the morale check, and has this much more speed in the battle's first pass (the most of its side's drums; round 1 until 2026-11-29) |
| units, promotions | `charge_anywhere` | Gryphon Riders | its CHARGE is a charge where flanking works, whatever the ground: any enemy, the highest threat for its HP, the charge's bonus (none for an attacker uphill) |
| units | `no_rest_on_water` | Gryphon Riders | a path ends none of its turns over water, and at the end of its owner's turn it lands on the nearest land plot it could enter (`player_do_turn`) |
| units, promotions | `battle_immune` `["SPELLS", "CHARMS", "HEXES"]` | Runeguard, Witch-Hunter, Automatons | spell damage does nothing to it (its expected damage is 0, so casters aim elsewhere); its side's charms, the enemy's hexes (a presence's too: not maddened, not grounded) do not land on it |
| units | `attack_damage_type` (the promotion key, on a unit type too) | Lantern of Lugus | its physical attack deals this damage type (the Dawnbringer: holy) |
| units | `no_experience` | Automatons | it gains no experience |
| units | `no_promotions` | Automatons, the golems | it learns no promotions and is given none for its unit combat (docs/UNIT_STATS.md, section 11) |
| units | `unobtainable` | Auric Ulvin, Gaelan, Gurid, Margalard, Mary Morbus, Muirin, Rosier Oathtaker, Sailor's Dirge | nothing in the game gives it (FFH2's scenario and random-event units); no rule reads it, the inspector's lists leave the unit out |
| units | `heal_building_class` | Automatons | it heals only in a city of its team with a building of this class (a Forge); elsewhere no specialty, Pillar of Dawn, or healer in a battle heals it, nor does the Halo raise it |
| units, promotions | `battle_defender_defense` | Bastion (50) | when its plot is attacked, the defender's units have this percent more defence: the same term and place as an improvement's `engagement_defense`, the larger of the two, not the sum **(default)** (until 2026-11-30: `battle_sentinels` 2 and `battle_sentinel_defense` 100, two more Sentinels; below, "Field Sentinels") |
| improvements | `engagement_defense` | Cairn Golem (75) | in battles on its plot the defender's units have this percent more Dv (not A) (until 2026-11-30: 50, and `battle_sentinels` 1, a Sentinel) **(default)** |
| promotions | `naval_damage_vs` (unit classes) | Leviathan Harpoons | percent more damage its ship deals in the rounds it wins of a naval battle against units of these classes |
| leader_heads | `minor_leader_of` (a civilization), `preferred_breakaway` (bool, default false) | Breakaway factions | a minor leader of the civilization, absent from starting leader lists; preferred leaders are chosen before major or legacy minor leaders (section 4); the leader's help names the civilization |
| buildings | `legion_cost_percent` | The Gilded Legion | once built, the city chooses a civilization it has met (`SPELL_GILDED_LEGION`, at a player: `City::legion_civ`); it then trains that civilization's unit of each class (not world units) as that civilization's city would, at this percent of its cost (`city_legion_unit_civ`) |

The battle effects are in `crates/ffh-core/src/engagement/arms.rs` (the set-up, `Game`) and
`crates/ffh-battle/src/arms_cards.rs` (the resolver, a fighter's `Arms`); their AI in
`crates/ffh-ai/src/cards_battle_arms.rs`. `ext::end_turn` (`END_TURN`) runs a batch's AI once the
player's units have moved (the Siege Colossus bombards then, so its stack is not held back).

A card's improvement comes after the game's own (`GameData::own_improvements`). Map generation
draws nothing for one that never appears (`appearance_probability` 0, as the Trench), so the cards
leave the generated maps as they were. Tests that count or check a table's entries take its own
entries only (`card_entry_count`): the cards' units, buildings and promotions follow their own rules.

**Battle magic** (the battle cards; `ffh_data::BattleMagic`, `crates/ffh-data/src/infos/battle_magic.rs`),
read the same way on a unit type and a promotion; a unit has its type's and its promotions'
(`GameData::unit_battle_magic`). The rules are `engagement/battle_magic.rs` (fighters, pairs,
illusions, familiars, Contingency's post-battle steps) and the resolver's `ffh-battle/src/magic.rs`;
ffh-play's promotion and unit help describe every key (`magic_lines`).

**Spells:** `battle_illusions` `{"count", "hp"}`: cast with the caster's first spell action, its
illusory soldiers take the free cells of its side (the front row first, the lanes nearest the
centre first; cells assigned when the battle starts, a cell taken by then stays empty). They do
not act, hold no field (a side of illusions alone is down), die to any spell's hit, give no XP and
exist only in the battle (fighters of the formation after the set-up's; the log names them
`TXT_KEY_UNIT_ILLUSORY_SOLDIER`). `battle_charm` takes `"rows": "REAR"` (the side's rearmost row in use: the middle row of an army of two rows) and `"skip"` (actions each
fighter it lands on skips: its next ones; the log's `Skipped` note).

**The log:** an action's `entered` lists the fighters that enter the field with it (illusions cast,
a fighter revived), each `{unit, lane, row, hp}`; the battle screens fold it
(`battle_log.js`).

**Battle kit** (the batch "battle more"; `ffh_data::BattleKit`, `crates/ffh-data/src/infos/battle_kit.rs`),
read the same way on a unit type and a promotion; a unit has its type's and its promotions'
(`GameData::unit_battle_kit`). The rules are `engagement/more_cards.rs` (the fighters' `Kit`, the Bastion's
and the Cairn's defence, the drums at the morale check, the harpoons at sea) and the resolver's
`ffh-battle/src/more_cards.rs` (reach, flanking, damage, charms and hexes, the drums' pass); their AI is
`crates/ffh-ai/src/cards_battle_more.rs`; ffh-play's help describes every key (`kit_lines`).

**Field Sentinels** (the Bastion, the Cairn; removed 2026-11-30, the owner: "this replaces the
adding of sentinels to existing armies"; docs/SIEGES.md). Until then the defender's candidates'
`battle_sentinels` and the defended plot's improvement's were Sentinels of the defender, whole at
the start of each battle, in the front cells after the city's Sentinels, holding no plot. Now the
Bastion gives its plot's defenders +50% defence (`battle_defender_defense`) and the Cairn +75%
(`engagement_defense`), the larger of the two where both apply **(default)**. A Bastion that
cannot attack adds nothing to its stack's attacks.

## 3. Card world spells and remote targets

Every card with a once-a-game world spell is exiled, so no normal game offers one; the machinery below
works and its tests run it. In play from this section are the remote targets (used by the spells of
the Weather Engine and the Gilded Legion, among others), the Weather Engine's ritual, the only card
ritual left (Tidecall and the Pillar of Dawn are exiled), and the civilizations' world rituals.

- **A card's world spell** is a spell with `"once": true` and `"tech_prereq"` its card. Any unit of
  its owner can cast it, once a game for the owner's team: a card is its team's, so a teammate
  cannot cast it again (`player_cast_once`). Its flag is its own (`Player::once_spells`, the
  caster's record), never the civilization's world spell (`global`, `FEAT_GLOBAL_SPELL`).
- **A spell cast at a distance** names its target kind, `"target"`: `plot`, `city`, `unit`,
  `player` or `choice` (one of its own numbered options). It also names the callback listing the
  valid targets for a caster, `"py_targets"`: a `TargetsFn`, `fn(&Game, UnitId, &PyCall) ->
  Vec<SpellTarget>`.
  - `unit_can_cast` passes only while there is a valid target.
  - `unit_cast_at(u, spell, target)` sets `Game::spell_target` for the spell's result to read.
  - A targeted spell cast without a target does nothing.
- **Shared helpers** for the cards go in `crates/ffh-core/src/ffh/cards/world.rs`: a region (the
  largest connected group of unowned plots of a terrain or feature), the plots within N plots of
  a player's borders (`near_borders`, by steps, for every plot at once; `within_range_of_borders`
  for one plot, by plot distance), a unit gaining levels (`unit_gain_levels`, rule 10: the XP for
  N more promotions than it can take now), "+N to the Armageddon counter" in the points of its
  percentage, whatever its limit (`counter_change_for_points`), city sites and a new civilization
  born mid-game (section 6), ...
- **Attitude:** a card that changes what a leader thinks of another (Purchase Charter, Cultural
  Annexation: -4; a born civilization toward its founder: +4) adds to `Player::ai_attitude_extra`,
  on FFH's scale (4 is about a step). The AI counts it at half, its "attitude modifier" term
  (`ffh-ai/src/diplomacy.rs`, `relation_parts`; its step is 2, as for the Trust spell). The
  diplomacy screen shows the halved number, so the card's text gives that one (-2, not -4).
- **Naming a target for people:** `Game::spell_target_label(caster, spell, target)`: a plot's
  terrain and feature with its coordinates, a city's name, a unit's name and level, a player's
  name. A `choice` target's option is named by the spell's `py_target_label`, a `TargetLabelFn`
  (`fn(&Game, UnitId, SpellTarget, &PyCall) -> String`; a module with labels adds its lookup to
  `cards::LABELS`); without one it is "Option n". For the other kinds, what the label callback
  returns is added to the target's name (a city's price: `Name: Price: 450 gold`). When the options are entries of an info table
  (a trait, a building, a damage type, ...), the shared `labelInfo(pCaster, iChoice, 'TraitType')`
  names entry `n` of the table its third argument names (`world::LABEL_KINDS`), and the UI shows
  that entry's help beside it.
- **Cast from a selection:** a card's world spell whose effect depends on the unit casting it
  (Astral Leap: the units of the caster's city leap) has `cast_from_selection`: the UI offers it
  on a selected unit that can cast it, not among the empire's world actions.
- **Listing targets once:** `unit_can_cast_untargeted` is `unit_can_cast` without asking a
  targeted spell for its targets: a caller that tries many units (the UI's world actions, the AI)
  asks it for each and lists the targets once, for the caster.
- **In the human's UI** (ffh-play, docs/HUMAN.md): the actions of a targeted spell (the empire's
  world actions, and a selection's spells) carry `target_kind` and `targets`, each `{target, at,
  label, info?}` (`target` the command's form, `at` the plot it is picked on, `info` `[kind, n]` for
  an info table's entry), and a `cast_at {unit, spell, target, confirmed}` command. A plot, city or
  unit is picked on the map (its plots outlined; a plot with several targets asks which), a player
  or a choice from a list. A card's world spell asks to confirm (once a game) and stays listed,
  spent, once cast. `do_command COMMAND_CAST` refuses a targeted spell.

**Rituals** (a card's projects, `crates/ffh-core/src/ffh/cards/world_spells_2.rs`):
- A ritual is a project with `max_global_instances` and `max_team_instances` -1: built again
  after it completes. Its effect is the project's own, at completion (`ev_project_built` calls the
  batch's `project_built`; FFH2's rituals act there too).
- **A ritual with a choice** (where its effect falls) leaves a charge instead: a spell naming it as
  `ritual_charge` is targeted, cast by a unit in the city that holds the charge (a selected unit's
  spell in the UI: the spell is not `once`), and the cast spends the charge. The city builds the
  ritual again only once the charge is spent (`cannot_create`). A captured city loses its charges.
- **A ritual whose cost grows** names `repeat_cost_percent` (`team_repeat_project_cost`, from the
  team's `project_count`).

**World rituals** (the civilizations' world spells; `crates/ffh-core/src/ffh/world_rituals.rs`,
the owner's decision of 2026-11-11): the world spell of each civilization (`global`) names its
ritual as `ritual_charge`, a project with `world_ritual` (`PROJECT_RITUAL_<NAME>`, repeatable,
`prereq_civilization` the spell's, `repeat_cost_percent` 200). No charge is held (the owner's
decision of 2026-11-12: "Instead of letting it be held, we simply do not allow the next turn until
the player spends the ritual (if it's targeted); if it's not targeted, the world spell activates
immediately"); at a completion the spell becomes the owner's pending cast
(`Player::world_ritual_pending`, saved; the card rituals keep their charges in
`City::ritual_charges`):
- A spell with no target takes effect at once (`Game::player_fire_world_spell`), for humans and
  AIs alike, through a nominal caster: a unit of the owner on the map, in or nearest the
  completing city (one that loses no promotion by casting first); its requirement
  (`py_requirement`) is checked.
  With no unit, or its requirement unmet, it stays pending and takes effect at the end of the first
  turn it can (`world_rituals::check_pending`, from `player_do_turn`).
- A spell with a target (`target`, or `place_on_charge`: Wellspring, The Delve, Raging Seas, Frozen
  Passage, The Cull) waits for its owner: any unit of the owner that meets the spell's other
  requirements casts it (`unit_has_ritual_charge` reads the pending cast; the cast clears it). A
  human cannot end the turn while it has a valid target (`Game::player_world_cast_due`; ffh-play
  refuses `end_turn`, forced or not, with `Before ending the turn: cast The Cull.`); with no valid
  target the turn ends and it stays pending. The AI casts it when its own targeting finds a target
  (once a turn, before its units move; an AI player's turn ends whatever waits). The soak's
  AI-as-human casts a due one through the commands before it ends its turn, as the bot does.
- The pending cast is the player's: losing the city that completed it changes nothing.
- The ritual is the player's civilization's in every city it holds: a Tolerant leader's captured
  city builds its owner's, not its founder's (`Game::city_project_civilization`).
- One cast pending at most per player (the ritual is not started again while it is pending), one
  city building it at a time (`world_rituals::cannot_create`, player-wide, outside a visibility
  test).
- Two limits are no longer the world rituals' own: since the owner's decision of 2026-11-12
  **every project is a Ritual** (`crates/ffh-core/src/ffh/rituals.rs`; the keyword `Ritual`,
  docs/PLAY_DESIGN.md "Keywords and reminder text"), since 2026-12-27 so are the buildings that make
  their city a lifeboat (`BuildingInfo::lifeboat`: the Tower of Mastery, the final Altar;
  docs/ARMAGEDDON_ENDING.md, "Seen coming"; `rituals::Ritual`), and for every ritual:
  - Not parked: with production in it, it stays the head of its city's queue; taken off or put
    behind another order, its production is lost (`city_check_rituals`, after every insertion and
    removal in `city_push_order_kind` / `city_pop_order`; the "abandoned" news only for a world
    ritual, Ascension and a lifeboat building: `ritual_is_announced`). Empire orders are refused in front of one in progress
    (`city_push_order_kind` returns `None`).
  - Not hurried with gold: a hurry with a gold cost (`gold_per_production > 0`) is refused while
    the city's first build is a ritual (`city_can_hurry`: shown, disabled). Hurrying with
    population is allowed, and so is a great person's hurry (`unit_can_hurry`: production, not
    gold); in FFH2 neither hurried a project. One-step production (`city_change_production`: the
    Soul Forge, a Great Engineer) goes into a ritual as into any build.
  - Seen by everyone: while a city's first build is a ritual, its plot is visible to every living
    team (`sync_ritual_sight`, from `city_push_order_kind` / `city_pop_order` and each game turn;
    `Game::ritual_sight` lists the plots lit and the teams counted; first sight meets the owner).
    The view's city carries `ritual` (its name): a violet mark on the minimap and the 2D maps, a
    line in the plot's tooltip.
- The cost doubles per completion by the player, `max(0, world_ritual_completions -
  world_ritual_refunds)` times, with no cap on the count (`grow_cost`, at most
  `WORLD_RITUAL_MAX_COST`); `player_project_production_needed_at(p, project, extra)` gives the
  cost after `extra` more. The Pillar of Dawn keeps the team count and its 16-step cap.
- News to every living player (`GameLog::msg_at` per player, at the city): `<Civilization> began
  <ritual> in <city>.` when production first goes into it, `abandoned` and `completed` likewise.
  Ascension and the lifeboat buildings have the first two too; the Armageddon ending tells of their
  completion in its own words.
- The Sanctuary's waits while `sanctuary_timer` is above 0; `GAMEOPTION_NO_WORLD_SPELLS` forbids
  every world ritual. A `world_ritual` project no spell names simply completes and counts.
- The rituals and spells that replaced FFH2's world spells have their rules in
  `crates/ffh-core/src/ffh/world_ritual_spells/` (one module per batch; `mod.rs` lists each
  module's `Hooks`: its callbacks, a `cannot_create`, a `project_built` at completion, and a
  `check` at the start of each player's turn and after a war, a peace or a death). `small.rs`: the
  Calabim's The Tithe (needs a rival named by Name the Tithe, a `world_action`; acts at completion;
  cancelled by peace or the rival's death), the Doviello's The Cull (a plot), the Luchuirp's
  Upgrade (acts at completion: `Unit::reinforced`), the Amurites' Wellspring (a choice: plot and
  mana type; placed by the player, no unit casting it: below; its ritual needs Knowledge of the
  Ether, the tech Fire and Death nodes need to count).
- **Placed world spells** (`place_on_charge` in spells.jsonc, only Wellspring): the player places
  the spell with its ritual's charge, no unit casting it (`Game::player_can_place`,
  `player_place_targets`, `player_place`: the charge spent from the first city holding one, the
  cast counted in `Player::world_spell_casts` and announced, then the effect). `unit_can_cast`
  refuses such a spell to every unit. The spell's `py_targets` names its placement
  (`world_rituals.rs` `place_hooks`: Wellspring's `wellspring_targets` and `wellspring_place`). The
  page opens the placement on the turn the ritual completes (docs/HUMAN.md).
- Queries: `Game::world_rituals() -> Vec<WorldRitual>` (each living player's: `project`, `spell`,
  `city`, `progress`, `cost`, `turns_left`, `charged`, `completed`, `next_cost`),
  `player_world_ritual(p)`, `project_is_world_ritual(project)`, `city_world_ritual_in_progress(c)`.
  Tests make a player's world spell pending with `player_grant_world_ritual_pending(p)`.

**Area effects:** `Game::area_effects` (saved) holds the timed effects over the plots within a
radius of a plot (`AreaEffect`: its kind, owner, plot, radius and the first turn it no longer
holds; `moved`, the turn its owner last moved it): the Weather Engine's Blizzard, Storm and Fog,
the Pillar of Dawn, and the Lanun's Raging Seas (`RagingSeas`, `ffh/world_ritual_spells/lanun_khazad.rs`:
radius 2, 15 turns, one per player, its strike at the start of the owner's turn from
`player_set_turn_active`, moved by Steer the Storm). An effect ended is
dropped at the end of a game turn (`area_effects_do_turn`). The client draws each effect a player
sees a plot of, and the Khazad's tunnel ends (`Game::delves`, The Delve), from the view's
`area_effects` and `delves` (ffh-play `view/marks.rs`, `assets/app/marks.js`). Where the rules ask
(`plot_has_weather`, `unit_in_pillar_of_dawn`, `plot_fog_hides`): healing (`unit_heal_rate`), the
moves a turn starts with (`unit_turn_moves_at`), a battle's set-up (`engage_arms_weather`: a
fighter's `ranged_resist`, its `hold_shot_passes`: the Fog holds its shots in the first pass), invisibility (`unit_is_invisible`,
`unit_is_invisible_in_plot`; not of units in their own cities), a unit's turn (`unit_do_turn`: the Pillar's heal; no full heal under a Blizzard),
a medic's heal after a battle (`engage_medic_heal`: none under a Blizzard).

**Truces:** `Team::truce_until` (saved, the same on both teams): Judgment of Junil's. While
`team_has_truce` holds there is no war between the two teams: `team_can_declare_war` refuses it
(and a war on a vassal of the other), `team_declare_war` does nothing (so the declarations other
wars drag in, defensive pacts and vassals, skip the pair; `team_wars_after_declaring` previews the
same), False Colours do not reach them (nor a civ under a peace treaty: `team_false_colours_may_strike`), and their units are no
enemies of each other (`unit_is_enemy`, `unit_get_combat_owner`, `unit_is_enemy_of_with`,
`unit_is_potential_enemy_of`). The AI's war planning sees it through `team_can_declare_war`.

## 4. The Armageddon deck

`crates/ffh-core/src/deck/doom.rs`; its state is `Game::doom`.

- **Slots:** 10, 20, ... 90, and 100 for the ending: one card each, or none.
- **The deal:** on the first turn, slot by slot from the lowest, one card from those whose
  first threshold is the slot. A chain's later stages take the later slots they name; a chain
  is dealt only where those slots are free.
- **Reveal:** every player is shown a card once the counter (`get_global_counter`) is within 5 of
  its slot. A card whose `valid` fails then is dealt again from its slot's cards, or the slot
  stays empty.
- **Firing:** once, when the counter first reaches the slot (`doom_do_turn`, each game turn).
- **The clock** (`doom_clock_tick`, each game turn just before `doom_do_turn`): the counter rises
  by the clock's share of its limit, `limit x turns / clock_turns` to date (integer, the turn's
  change the difference), through `change_global_counter` (doubled by the double-counter option,
  nothing with the counter off). `clock_turns` is `CLOCK_TURNS` (600) x the speed's
  `victory_delay_percent` / 100: alone it fills the counter at turn 600 at Normal. The counter's
  tooltip is short: the counter, its change a turn, worked out (`doom_clock_calc`, sent as
  `me.doom.calc`: `Per turn: 100 ÷ 600 turns = +0.16.`), the timer once Armageddon has begun,
  and the next card. A click on the counter opens the **Armageddon screen** (`armageddon.js`): the
  counter and its change, what comes at 75 and 100 (or the timer), the lifeboats, the lifeboat
  progress (who leads each race: docs/HUMAN.md, "The Armageddon ending"), how the human wins;
  then the deck in two columns, *Coming up* (the cards the human knows, revealed or seen
  ahead, with their effects; the slots face down) and *Played* (the fired slots, with their
  effects). How the counter and the cards work is reminder text (keywords
  `KEYWORD_ARMAGEDDON_COUNTER` and `KEYWORD_ARMAGEDDON_CARD`, sent as `me.doom.reminders`), shown
  as chips on the screen, never in its body.
- **The cards** are code: `doom::CARDS` holds FFH2's events (Blight, the Four Horsemen as one
  chain, Hellfire, Wrath, Apocalypse), and `doom_cards::CARDS` the new ones. Blight, Wrath, and
  Apocalypse affect the civilizations' cities and units only: not the barbarians, minor
  civilizations, or crusade Hosts (`ffh2_event_all`). Each card has a key
  `DOOM_<NAME>`, its thresholds, what each stage does, and an optional condition. Its text is
  `TXT_KEY_DOOM_<NAME>` (the name) and `TXT_KEY_DOOM_<NAME>_HELP` (the effect), in a card file's
  `text`.
- **Sight:** a player may see unrevealed cards ahead (`doom_slot_known`: the next unrevealed
  slots that hold a card; `player_doom_sight` -> `doom_cards::doom_sight`, the most any of the
  player's buildings shows by its `doom_sight`: the Orrery of Ceridwen, two).
- **Named at the reveal:** a card whose targets must be known before it plays (a sea, six hills)
  has an `on_reveal` hook. It is called when its slot is revealed (after a redeal, for the card
  that stays) and returns the targets, which the slot keeps (`DoomSlot::targets`, saved: plot
  indices for the cards so far). Its fire reads them back with `Game::doom_targets(key, stage)`.
  A redeal clears a slot's targets.
- **Lasting cards:** a card whose effect lasts for the rest of the game (The Long Night) changes
  a rule that asks `Game::doom_fired(key)` where the rule lives, with a comment naming the card.
- **No barbarians:** a card that brings barbarian units (The Wild Awakens, Werewolf Moon, The
  Blade Returns, The Brood's nests) is not valid under No Barbarians, so it is dealt again.
- **The deal with the new cards:** slots 20, 30, ... 100 always hold a card, but 70, which only
  the Four Horsemen's chain reaches (a test checks this); slot 10 has none. A slot's cards share
  it evenly (a test checks the lists): 20 the Wild Awakens; 30 four ways (Blight, the Sea
  Recedes, the Scaled Kingdom, the Brood, which then takes 50); 40 three ways (Volcanic Spring,
  Werewolf Moon, the Horsemen, who then take 50-70); 50 the Blade Returns; 60 the Falling of the
  Wings; 80 two ways (Hellfire, the Sky Falls); 90 two ways (Wrath, the Sundering); 100 two ways
  (Apocalypse, the Long Night).
- **Crater** (`TERRAIN_CRATER`, defined in `cards/doom_sky_falls.jsonc`): what The Sky Falls
  leaves. In each struck city (largest first) half of its work radius's land plots, rounded down,
  become Crater: not the city's plot, peaks, water, another city's plot or Crater already; drawn
  one at a time with `soren_rand_num` from the plots in the radius's order (`crater_sites`). The
  plot becomes hills (`PLOT_HILLS`) with terrain Crater and loses its improvement, feature and
  resource; its route stays. Its movement, defence, sight and battle ground are the hills'
  (terrain movement 1, defence 0, as Grassland); it yields nothing (no yields of its own, and
  `hills_yield_change` takes back the hills' production); no feature or resource is valid on it.
  It is unimprovable and unworkable (section 2: `no_improvement`, `unworkable`). The clients draw
  it with the tundra's ground and hills (`TERRAIN_CRATER` in `iso.js`, `r3d/world.js`,
  `tiles.js`, `battle_stage.js`, `web/art/terrain/manifest.txt`); the plot tooltip shows its
  rules (the terrain's `effects` in `data`).
- **Cut cards** (the owner's call, 2026-11-08): The Godless Age, The Gathering, The Twilight of
  the Gods, The Lairs Deepen and The Second Sun are gone, with their rules and text.
- **Civilizations of the deck** (batch B8, `ffh/cards/new_civs_2.rs`): the Scaled Kingdom (30),
  the Brood (its nests at 30, the civilization at 50 where a nest still stands) and the Falling of
  the Wings (60: the Scorched Host, below). They are born as section 6 says, without a founder
  (`Birth::wild`), each in a player slot added for it.
- **The Scorched Host** (The Falling of the Wings, replacing the Court of Mammon, 2026-12-05; its
  data in `doom_scorched_host.jsonc`): Bhall's fallen seraphim, an evil iconoclastic demon
  civilization (not Hyborem's, and no part of the Infernal Pact). It descends beside the
  civilization holding the most holy cities (`scorched_target`: ties by state-religion cities,
  total population, then lower id; `scorched_site`: best free site within 4 plots of its borders),
  founding a size-3 walled capital surrounded by `FEATURE_FLAMES` (+5 Armageddon counter) with
  Sariel (its flying Fire-affinity hero; +5 more to the counter while he lives), two Cinder Angels (replaces Champion, requires Iron
  Working, no Iron; upgrades at level 4 to flying cleaving Ashen Seraphs replacing Berserker,
  national limit 4), two Longbowmen, a Settler, a Worker, and 200 gold. Its leader is Iconoclast
  (`TRAIT_ICONOCLAST`: `agnostic`, `+100%` gold from pillaging and from raiding cities, `-50%` upgrade cost) and Charismatic;
  every land unit bears Bhall's Brand (`PROMOTION_SCORCHED_WING`: Fire immune, `+15` Fire attack and defense,
  `+35%` vs. Demons). Its cities grow normally (no Fallow or Manes; the Infernals keep all
  evil-dead Manes). In the Armageddon ending it is on the demonic side only. **The Pyre:** any razed city spawns `max(1, pop / 3)` Cinder Angels in its
  capital (`+1` extra if razed by the Host, `+1` per destroyed holy city; `+2` counter per holy
  city razed by the Host), and killing a non-summoned Demon or Angel in battle spawns 1 Cinder
  Angel (`scorched_battle_pyre`, `scorched_after_battle`). **Scorched Earth & Iconoclasm:**
  pillaging (`ev_unit_pillage`), winning a field battle (`engagement/apply.rs`), or razing a city
  (`scorched_after_raze`) ignites `FEATURE_FLAMES`; its cities purge every religion
  (`scorched_purge_city_religions`: `+1` Cinder Angel and `+2` counter per purged holy city).
  Mutual -6 attitude with the Infernals and Mercurians, -4 toward Good civilizations, and +2 with
  the Clan of Embers (`scorched_diplomacy`; no war forced).
- **The Sundering** (90, the owner's design of 2026-11-08; `ffh/cards/sundering.rs`, its text
  and invented leaders in `doom_sundering.jsonc`): in player id order, every living civilization
  (`world::civ_players`: not the barbarians, minor civilizations or crusade Hosts; not the Sheaim
  or the Infernals) with 4 cities or more and a capital splits (`sundering_plan`, drawn before the
  first split, so a faction born now does not split again). The quarter of its cities farthest
  from its capital (plot distance, rounded down, at least one; ties: the lower city id;
  `seceding_cities`) go to a new faction, a `world::birth` of its civilization type with `release`
  (as the Usurper's Crown: buildings, culture and land garrisons stay, heroes go with the parent;
  the most populous city its capital), named "<short description> of <capital>" ("Bannor of
  Elam"). It is `Birth::wild` with a `parent`: the AI plays it, it knows its parent's techs (not
  the cards), it is nobody's vassal and at peace with every civilization (a leader with the
  Barbarian trait, `barbarian_ally`, is at peace with the barbarians as at a game's start), it
  has met every civilization its parent has met, and `ai_attitude_extra` is -4 between it and
  its parent both ways. **Its defecting army** (`defect_units`; the owner's decision, 2026-11-15, replacing
  the grant of new units of 2b74c6fa: total military stays the same and the largest empires lose
  part of their army), after the birth, no gold, no new units: **the share** is `budget =
  remaining x seceded / cities_before` (integer), where `cities_before` is the parent's city count
  before the split, `seceded` the faction's cities after it, and `remaining` the parent's
  `crusade_military_strength` after it (without the garrisons that went with the cities).
  **The candidates** are the parent's units that `crusade_unit_lendable` (land combat units, not
  lent, temporary, aboard or carrying), are not heroes and would stay (`unit_type_stays_with`,
  2026-12-23: not one that needs a civic or state religion the faction lacks; nor does such a
  garrison unit go with its city), ordered by plot distance from the unit to the faction's
  capital (ties: the lower unit id). **Each in turn** defects when all hold
  at that moment: its strength `s` (`crusade_unit_force`) is above 0 and the strength defected
  so far plus `s` stays within the budget; the faction's strength plus `s` stays at most the
  parent's minus `s` (both measured anew after each defection); and it is not the only lendable
  unit of the parent on the plot of one of the parent's cities. A candidate that fails is passed
  over and the next is tried. **The transfer** (`crusade_change_owner`, as a crusade loan): it
  becomes the faction's unit of the same type in the faction's capital, with its promotions,
  experience, level and damage; the old unit is gone at once, out of its army, its waypoint and its group.
  (The new unit also takes the faction's free promotions, a leader trait's among them: the
  faction may end above its parent by at most the last defector's gain.) The log line gives the
  count defected. **Its leader** (the owner's decision, 2026-11-15): a random available
  `preferred_breakaway` minor leader of its civilization before considering any major or legacy
  minor leader. The 210 preferred leaders, ten for each original civilization, have
  backstories, alignments, traits and portraits in [minor-leaders/README.md](minor-leaders/README.md).
  The runtime definitions in `cards/zz_minor_leaders.jsonc` and
  `cards/zzz_minor_leaders.jsonc` are generated by `tools/sync-minor-leaders.py`. No civilization lists them as starting
  leaders. A leader of any player ever alive, or assigned to another faction in the same firing,
  is unavailable. Planning and validity checks consume no RNG; the draw happens only when the
  faction forms, and a pool of one needs no draw. Once all ten are unavailable, the fallback is
  the first available major leader, then the first available legacy minor leader: FFH2's
  scenario leaders and the six previously invented in `doom_sundering.jsonc`.
  A civilization with no free leader does not split: the civilizations born of cards have one
  leader each, in play. The card is played only when some civilization splits (`valid_sundering`).
  Each new leader has a 384-pixel portrait and 160-pixel face crop; legacy minors retain their
  random portrait alias. Generic city revolts, Sovereign City and colonial releases also prefer
  the available new leaders of the parent's civilization. The Usurper's Crown retains its own
  named civilization and hero. **Under the AI** (measured before the new leader roster and the faction's new units, 2026-11-14; the card fired by hand at turn 150 of
  four 6-civilization standard games, seeds 1-4, then 40 turns played; 16 factions): the
  factions keep their garrisons (none shrank: with one or two cities they are fully funded at 0
  gold) and build more (1-4 land units at the split, 3-7 forty turns later). They are weak (most
  have one city), and in 4 of 16 the parent, or once a neighbour, declared war and took the
  faction's city within 20-35 turns; the others lived on at peace.
- **No card alters a victory condition** (the owner's rule, 2026-11-08): what a card produces
  counts normally toward every victory. The one exception since 2026-12-05 is the Scorched Host,
  which wins the Armageddon ending the demonic way only, as the Infernals do (`player_sides`,
  `crates/ffh-core/src/armageddon.rs`; docs/ARMAGEDDON_ENDING.md).
- **The human's view:** `me.doom` (`view/cards.rs`) lists the slots with what the human knows:
  a revealed or fired card, or one it sees ahead, by key, name and effect; hidden slots say
  nothing of their card. The reveal and the firing are messages to every player (the log's fog
  lets them through to the human).
- FFH2's counter triggers (`prereq_global_counter`, weight -1) no longer fire by themselves.

**Random events are gone:** `player_do_events` no longer rolls for a weighted event. The
triggers rules code fires itself still work: the Adaptive and Insane traits, lairs, the
always-firing triggers without a counter threshold. Crime, which only gated random events, is
gone too: no state, no `crime` / `prereq_crime` data keys, no help line.

## 5. Status

Every card in the data, by the name of its file and first spec: docs/DECKS_ROUND8.md for those with
an id (G, P, E, M, B), docs/DECKS.md sections 3, 6.4, 7.3 and 11-15 for the others. All are built.
Names in the specs that are not listed here were never built or were cut (Mana Grafting was built
and removed: mana spheres are fixed). The faith is the one a Wonder spreads when it is gained.

**True Wonders (53).** `*`: its building stands in the stronghold.

| Card | On the map | Tier | As built |
|---|---|---|---|
| G05 Abjurer (`sage_abjurer`) | Sanctum of Abjuration | II |  |
| G16 Arcane Fortress (`sage_arcane_fortress`) | Arcane Fortress* | III | `guard_ranged_resist` 50 |
| Battlemage (`sage_battlemage`) | College of Battle Magic | III |  |
| Contingency (`sage_contingency`) | Codex of Contingencies | II | Strike and Recall, one held at a time, lost when it fires |
| G09 Elemental Forge (`sage_elemental_forge`) | Anvil of Fire and Storm | II | the owner's rework of Elemental Attunement: the Fire Forge and the Storm Forge, one a city |
| G01 Elemental Foundry (`sage_elemental_foundry`) | Elemental Foundry* | II | Air, Earth, Fire and Water, 300 hammers each |
| G04 Evoker (`sage_evoker`) | Tower of Evocation | II |  |
| Familiars (`sage_familiars`) | Garden of Familiars | I |  |
| G18 Gravity Well (`sage_gravity_well`) | The Great Lodestone | II |  |
| Homunculus Vats (`sage_homunculus_vats`) | Homunculus Vats* | I | a spell promotion chosen when trained |
| Orrery of Ceridwen (`sage_orrery_of_ceridwen`) | Orrery of Ceridwen* | II | world wonder; sight 2, +2 research per 10 points of the counter |
| The Second Sky (`sage_second_sky`) | Dome of the Second Sky* | I | `reveals_sites`; recon units trained there +1 sight |
| Spellbreaker (`sage_spellbreaker`) | Blade of Dispelling | II |  |
| G06 Spellsword (`sage_spellsword`) | Spellsword Academy | II | six promotions, one a unit |
| Spire of the Archmagi (`sage_spire_of_the_archmagi`) | Spire of the Archmagi* | II |  |
| False Colours (`prophet_false_colours`) | Hall of False Banners | II | land battles only; no war the rules bar (a peace treaty, a truce, Always Peace, Permanent War or Peace) |
| Font of Rebirth (`prophet_font_of_rebirth`) | Chalice of Rebirth | II |  |
| Forest Paths (`prophet_forest_paths`) | Labyrinth of the Wilds | I |  |
| P03 Hall of Judgment (`prophet_hall_of_judgment`) | Junil's Hall of Mercy* | II | first drafted as Courts of Junil; faith: the Order |
| P11 Halo (`prophet_halo`) | Halo of Resurrection | II | it can bring back a guard, as any unit; faith: the Empyrean |
| P10 Herald of Agares (`prophet_herald_of_agares`) | Gate of Agares | III | faith: the Ashen Veil |
| Lantern of Lugus (`prophet_lantern_of_lugus`) | Lantern of Lugus | I | the Dawnbringer: no Glare; an archer's rows and levers, its shots holy |
| P01 Living Walls (`prophet_living_walls`) | Living Walls* | II | `guard_unit`: its city's guards are Treant Guards; faith: the Fellowship of Leaves |
| Maponos's Cradle (`prophet_maponos_cradle`) | Maponos's Cradle* | I |  |
| P05 The Whisperer (`prophet_whisperer`) | Shrine of Whispers | II | faith: the Octopus Overlords |
| Witch-Hunter (`prophet_witch_hunter`) | Witch Hunters' Lodge | II |  |
| Automatons (`engineer_automatons`) | Clockwork Foundry | III | without the spec's supply part: the game has no supply rule |
| Bastion (`engineer_bastion`) | Bastion Workshop | III | `battle_defender_defense` 50 when its plot is attacked, not in its stack's attacks |
| Cairn Golem (`engineer_cairn_golem`) | Quarry of Walking Stones | I | Raise the Cairn; the Cairn's `engagement_defense` 75 **(default)** |
| Canal Locks (`engineer_canal_locks`) | The Great Locks | II |  |
| Causeway (`engineer_causeway`) | Giant's Causeway | I | a dam: ships cannot enter it; built by Work Boats; its `defense_modifier` 50 counts in every attack onto it (a duel, as on any water: docs/NAVAL.md), except in another civilization's waters (a vassal's excepted) |
| Ferries (`engineer_ferries`) | The Ferryman's Bell | I |  |
| Fire Arrows (`engineer_fire_arrows`) | Brazier of the Archers | I |  |
| Mountaineering (`engineer_mountaineering`) | Stairway to the Peaks | II |  |
| E13 Powder Charge (`engineer_powder_charge`) | Sappers' Powder Mill | III | next to a city at full war with living guards (the most, then the first in direction order): the Charge is used up and every guard is killed, no battle **(default)** |
| Runeguard (`engineer_runeguard`) | Citadel of Runes | II | `battle_immune`; FFH2's `immune_to_magic` is still map only |
| Shieldbearer (`engineer_shieldbearer`) | Hall of Shields | II |  |
| E04 Siege Ballista (`engineer_siege_ballista`) | Great Ballista Works | II |  |
| E15 Siege Colossus (`engineer_siege_colossus`) | Forge of the Colossus | III | the owner's rework: its first pass is a plain BOMBARD, `damage_vs_guards` 100; its bombard on the map makes the city count as besieged until the city's next turn |
| E12 Siege Lines (`engineer_siege_lines`) | Siege Engineers' Guild | II |  |
| E07 Wall of the Kings (`engineer_wall_of_the_kings`) | Wall of the Kings* | II |  |
| Weather Engine (`engineer_weather_engine`) | Tower of Storms | III | ritual, 300 hammers, with a charge: Blizzard, Storm, Fog |
| M06 Beast Market (`merchant_beast_market`) | The Wild Menagerie | I |  |
| The Gilded Legion (`merchant_gilded_legion`) | Gilded Legion Hall* | III | the choice is a spell of a unit in the city |
| Leviathan Harpoons (`merchant_leviathan_harpoons`) | Harpoon of the Deep | II | the large ships are the tier 4 ones, the Man-o-War and the Queen of the Line |
| Paymaster (`merchant_paymaster`) | Mercenaries' Treasury | III |  |
| M02 Prize Courts (`merchant_prize_courts`) | Admiralty Prize Court* | II |  |
| Trading Post (`merchant_trading_post`) | The Frontier Charter | II | claims land plots only |
| Gryphon Riders (`bard_gryphon_riders`) | Gryphon Eyrie | II | withdrawal 25%, as the other riders: not in the spec's sheet |
| Illusory Host (`bard_illusory_host`) | Mirror of a Thousand Faces | III | `UNIT_HOST_ILLUSIONIST` |
| Lullaby of Ceridwen (`bard_lullaby_of_ceridwen`) | Ceridwen's Lute | II | the Lutist |
| War Drums (`bard_war_drums`) | Drums of the Fearless | I | the War Drummer |
| B15 Wardance (`bard_wardance`) | Court of Dancing Blades | II |  |

**Exiled (50).** In the data, not in play; why, and what each could become: docs/EXILED_CARDS.md.

| Card | Tier | Kind | As built |
|---|---|---|---|
| G07 Astral Leap (`sage_astral_leap`) | III | once a game | `cards/world_spells.rs` |
| Mirror Colony (`sage_mirror_colony`) | III | once a game |  |
| G12 The Patrian Awakening (`sage_patrian_awakening`) | III | once a game |  |
| The Plagiarist's Lens (`sage_plagiarists_lens`) | III | once a game | -1 attitude from each holder (-2 on FFH's scale), for good; pointless without the deck |
| G10 Seal of Binding (`sage_seal_of_binding`) | III | once a game | `cards/world_spells.rs` |
| G17 Starmetal Meteor (`sage_starmetal_meteor`) | II | once a game |  |
| P16 Call of the Faithful (`prophet_call_of_the_faithful`) | III | once a game | `cards/world_spells.rs` |
| P06 Call the Leviathan (`prophet_call_the_leviathan`) | II | once a game | a Kraken while a Leviathan lives; faith: the Octopus Overlords |
| P19 The Fey Court Awakens (`prophet_fey_court`) | III | once a game | faith: the Fellowship of Leaves |
| P18 Founding of the Dawn Knights (`prophet_dawn_knights`) | III | once a game | faith: the Order |
| Judgment of Junil (`prophet_judgment_of_junil`) | II | once a game | 20 turns of truce (`Team::truce_until`); a war ends, but not one a game option holds (`Game::options_bar_peace`: Permanent War or Peace, Always War between a human and an AI) |
| Rite of the Necropolis (`prophet_rite_of_the_necropolis`) | III | once a game | its cities start with two Pyre Zombies each |
| Earthshaper's Decree (`engineer_earthshapers_decree`) | III | once a game | the Workers' builds that keep the plot's feature and resource |
| Free City Charter (`engineer_free_city_charter`) | II | once a game | reworked: `guard_unit: UNIT_WALL_GUARD`, `guard_muster_change` 50, `defender_defense` 50; the city's guard squad is made again, whole, at once **(default)** |
| Wake the Hill Clans (`engineer_wake_the_hill_clans`) | I | once a game | the hills: 6 or more within 3 plots of its first city |
| M03 Bazaar of Wonders (`merchant_bazaar_of_wonders`) | III | once a game | `cards/world_spells.rs` |
| Call the Aifon (`merchant_call_the_aifon`) | II | once a game | four Axemen and two Archers |
| M07 The Condottieri Free State (`merchant_condottieri`) | III | once a game |  |
| M19 Grand Order (`merchant_grand_order`) | III | once a game | `cards/world_spells.rs` |
| M18 Mammon's Bargain (`merchant_mammons_bargain`) | II | once a game | `cards/world_spells.rs` |
| Oath of Fealty (`merchant_oath_of_fealty`) | II | once a game | world spell at a player; not under No Vassal States, nor against one whose war a game option holds (`Game::options_bar_peace`) |
| M08 Purchase Charter (`merchant_purchase_charter`) | III | once a game | `cards/world_spells.rs`; not by a human under One City Challenge |
| M09 Transmutation Charter (`merchant_transmutation_charter`) | II | once a game | `cards/world_spells.rs` |
| B18 Anointed Champion (`bard_anointed_champion`) | II | once a game |  |
| B06 Cultural Annexation (`bard_cultural_annexation`) | II | once a game | `cards/world_spells.rs`; not under No City Flipping From Culture, nor by a human under One City Challenge |
| B13 Dragon's Oath (`bard_dragons_oath`) | III | once a game | Sylvarith in the capital, one in the world; Breathe Fire is its own copy (no Dragon promotion, which gives Fear) |
| B07 Legacy of Kings (`bard_legacy_of_kings`) | II | once a game |  |
| B08 Masque of the Red Death (`bard_masque_of_the_red_death`) | III | once a game | `cards/world_spells.rs` |
| B02 Sing the Stones (`bard_sing_the_stones`) | II | once a game | the City Ruins within 3 plots of the borders where a city may be founded |
| The Usurper's Crown (`bard_usurpers_crown`) | III | once a game | world spell at a player |
| Stoicism (`sage_stoicism`) | II | trimmed |  |
| G14 Thunderhead Tower (`sage_thunderhead_tower`) | II | trimmed |  |
| Agares's Well (`prophet_agares_well`) | II | trimmed |  |
| P07 Golems of the Earthmother (`prophet_golems_of_the_earthmother`) | III | trimmed | faith: the Runes of Kilmorph |
| P12 Pillar of Dawn (`prophet_pillar_of_dawn`) | III | trimmed | ritual, 500 hammers, each completion twice the last; faith: the Empyrean |
| P17 Sanctified Steel (`prophet_sanctified_steel`) | II | trimmed | no religion needed in the city |
| P04 Templar (`prophet_templar`) | II | trimmed | a promotion for Crusaders; faith: the Order |
| Tidecall of Danalin (`prophet_tidecall_of_danalin`) | II | trimmed | ritual in a coastal city, 150 hammers, with a charge |
| Wayside Shrines (`prophet_wayside_shrines`) | I | trimmed | heals as in a city; the +1 culture left out |
| E10 Harbor Chain (`engineer_harbor_chain`) | II | trimmed |  |
| E14 Moat (`engineer_moat`) | I | trimmed |  |
| E11 Pioneers (`engineer_pioneers`) | I | trimmed | a national worker, 4, work rate 300 |
| E05 Trench (`engineer_trench`) | I | trimmed |  |
| Wheeled City (`engineer_wheeled_city`) | III | trimmed | not in the capital or a holy city |
| M10 Admiralty (`merchant_admiralty`) | II | trimmed | ships trained in its city start with 5 experience, two picks |
| M01 Gold Standard (`merchant_gold_standard`) | III | trimmed |  |
| Academy of War (`bard_academy_of_war`) | II | trimmed | land units trained in its city start with 5 experience: both career choices at once |
| B14 Last Stand Hymn (`bard_last_stand_hymn`) | II | trimmed |  |
| Muster (`bard_muster`) | II | trimmed |  |
| B11 The Unconquered City (`bard_unconquered_city`) | II | trimmed |  |

**Magocracy** (G19, `sage_magocracy`) is a Government civic any civilization can adopt with Sorcery,
since 2026-12-19: +10% research in all its cities, adepts at half cost, other units +25%.

**Armageddon cards (16).** FFH2's five (Blight 30, the Four Horsemen 40-70, Hellfire 80, Wrath 90,
Apocalypse 100) and eleven of this game's:

| Card | Slot | As built |
|---|---|---|
| A01 The Wild Awakens | 20 | |
| A02 The Sea Recedes | 30 | the sea named at the reveal |
| A04 The Scaled Kingdom | 30 | a new civilization |
| A06 The Brood | 30, 50 | nests, then a civilization; not played without barbarians |
| A09 Volcanic Spring | 40 | the hills named at the reveal |
| A11 Werewolf Moon | 40 | |
| A33 The Blade Returns | 50 | |
| A22 The Falling of the Wings | 60 | the Scorched Host, beside the civilization with the most holy cities; the Court of Mammon until 2026-12-05 |
| A40 The Sky Falls | 80 | Crater: half the land of each struck city's radius, unimprovable and unworkable |
| The Sundering | 90 | the owner's design of 2026-11-08 (section 4) |
| A49 The Long Night | 100 | lasting |

## 6. New civilizations

`world::birth(g, &Birth)` gives a new civilization a player slot mid-game and returns it; the
cards of batches B4 (`cards/new_civs.rs`) and B8 (`cards/new_civs_2.rs`, the Armageddon cards'
too) use it, and later cards can. In play today only the Armageddon deck births them: the Scaled
Kingdom, the Brood, the Scorched Host and the Sundering's factions. The eight cards whose founder
gets a new civilization, and the Usurper's Crown, are exiled; what this section says of founders and
vassals is their rule.

- **The slot:** a new one, after every existing id, the barbarian's included
  (`Game::add_player_slot`, docs/ARCHITECTURE.md, "Players added mid-game"; `world::next_player`
  names it before the birth). Nothing is reserved and there is no limit, so no card waits for a
  slot: its requirement or `valid` tests only its land and its once-a-game rule.
- **Who it is:** a civilization and a leader of its own (`civilizations` and `leader_heads` in the
  card's file; neither playable nor AI-playable, so no game starts with it and no colony takes it),
  or a civilization that exists with a leader of its own (the Usurper's Crown: its parent's
  civilization, `LEADER_USURPER`, its parent's alignment; `description` names it, "Bannor
  Usurpers"). The slot is added as the Infernals' is (`add_player_advanced`, on a team of its own)
  and played by the founder's controller. Its parent (`Player::parent`) is the founder, or
  `parent` (the civilization the Usurper secedes from).
- **Without a founder** (`Birth::wild`: an Armageddon card's civilization) it is played by its
  new slot's own controller (the barbarian slot's: the game's AI, never a human), has no parent, is
  nobody's vassal and knows the world's techs (`world::world_techs`: those at least half the
  civilizations' teams know, never a card), with `techs` (the Scaled Kingdom's Animal Handling).
- **What it starts with** (`Birth`): the cities it founds at given plots (`NewCity`: the first its
  capital, each with its buildings and units), or units on a plot without a city (`camp`: settlers
  that found its cities; its hero stands there), or cities it takes over
  from their owner (`release`: a trade, so they keep their buildings, with their culture and
  garrison: the owner's land combat units in them but heroes and the caster), a hero in its
  capital, every tech its parent's team knows but the cards (and `techs`), a state religion in all
  its cities, gold.
- **Its relation to the founder:** it has met it (and its parent). As a vassal (`vassal`) it is the founder's, by
  the ordinary vassal rules (it joins its master's wars). Like every civilization it is at war
  with the barbarians on both sides (`add_player_advanced` sets only its own side; the other left
  at peace made `ai_vassal_trade` deny the vassal trade). Its vassalage is permanent, as every
  vassal's is (docs/VASSALS.md; until 2026-11-28 its AI kept it until the revolt rule freed it). **Where vassals cannot be** (No Vassal
  States, or a founder that is a vassal itself) it signs open borders and a defensive pact with the
  founder instead, each held in a standing deal like any other, so that a war or a cancellation
  ends it (a pact no deal recorded outlived every war, and once had the civilization declare war
  on itself). No other war or peace is forced (docs/DECKS.md, principle
  27): its leanings are attitude modifiers, toward the founder (`ai_attitude_extra`), toward its
  parent when that is another (`parent_attitude`: the Usurper's -6), and toward every civilization
  of an alignment (`Player::alignment_attitude`).
- **The AI's attitude** (`ffh-ai`, `diplomacy::relation_parts`) counts both, at half (they are on
  FFH's scale, where 4 is about a step; the AI's step is 2, as for the Trust spell).
- **City sites** (`world::free_site`, `site_value`, `best_sites`, `land_near_borders`): a free site is
  land a city can stand on (`player_can_found`'s terrain, feature, peak, permanent improvement and
  mana rules), with no unit, no city within `MIN_CITY_RANGE`, unowned; the best are taken by the
  land, bonuses, water and fresh water in their radius.
- **Its own rules** are data where they can be: a civilization's `unit_promotion` (the Fey
  Glamour, the Dawn Vow, the Aifon's Water Walking, the Scaled Kingdom's Swampborn, the Scorched
  Host's Bhall's Brand), a civilization trait (`civ_trait`: the Free Companies' and the
  Necropolis's Fallow), a palace's
  `free_building` (the Patrians' Mage Guilds), unique units in its `units` (the Hill Clans' Hill
  Giant, the Brood's Giant Spider, and the Scorched Host's Cinder Angel and Ashen Seraph),
  `hills_yield_change` (the Hill Clans). What data cannot say is a rule hooked where it
  lives (section 2), each naming its card: the Necropolis's risen dead (the living units a battle
  on its land kills rise as its Pyre Zombies, there or in its nearest city:
  `engagement/apply.rs`); the Scorched Host's Pyre, Scorched Earth Flames, and religion-purging
  Iconoclasm (`new_civs_2::scorched_*`; section 4).
- **Art:** a new leader shows an existing leader's portrait and a new unit an existing unit's
  sprite (`PORTRAIT_ALIASES` in `crates/ffh-play/assets/app/portraits.js`, `UNIT_ALIASES` in
  `iso.js`).
