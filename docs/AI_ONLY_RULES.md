# Rules that treat AI players differently

Inventory of every branch in the rules (`crates/ffh-core`, ported from the FFH2 0.41
DLL and rules Python) whose outcome depends on whether a player is human or AI, plus the AI-only
branches of the Python the port did not take into the rules. Each group says what it is and
whether it is a hack (AI behaviour policy written as a rule, which belongs in `ffh-ai`) or a
legitimate rule. Moving a group into the AI is a decision per group (CLAUDE.md, "AI changes");
done so far: the world spells (A1) and the `bAllowAI` flag (D). Nothing else in the "Suggested
order" at the end has been started. Sites are named by function; the last sweep was 2026-12-21.

Counts (2026-12-21): the rules read the human flag about 220 times outside tests (`.human`,
`*_is_human`), plus 7 `group_ai_is_controlled` sites, about 25 reads of handicap AI fields, no
`bAllowAI` read in the rules (D; telemetry reads it) and 3 autorun sites (when a game with no human
ends); every read is in one of the groups below.

## A. AI behaviour policy in the rules (hacks)

**A1. World spells -- moved to the AI** (`b5c15c77`, docs/PORTING.md): the AI-only conditions of 20
world spells' `req*` functions are `ffh-ai/src/world_spells.rs::ready` (`ready_for_ritual`); no AI
game changed. 14 of them remain: Stasis, Arcane Lacuna, Gifts of Nantosuelta, River of Blood, Wild
Hunt and Mother Lode were since replaced by this game's spells and rituals.

**A2. Other spells' requirements** (`ffh/spells_a.rs`, `spells_b.rs`, from `CvSpellInterface.py`):
23 `req*` functions and one effect add conditions for AI casters only. `casting::choose_spell`
values most spells from generic XML fields; `magic.rs` values Destroy Undead, Domination,
Earthquake, Spring and Scorch by their Python effect (its Domination already tries only units
resisting 20% or less, and a Destroy Undead that would hit a neutral undead is not cast), and
`civs/doviello.rs` spares the workers the Doviello upgrade needs. None of them applies the
conditions below, so for the live ones the rule is the only thing that stops a wasteful cast:
moving them needs the same conditions in the AI (as for the world spells), which changes no game.

| spell | AI-only condition (a human may cast without it) |
|---|---|
| Commander Join | caster rating above 50 (was base strength above 5; docs/UNIT_STATS.md, section 10) |
| Crew Buccaneers / Longshoremen / Skeleton Crew / Normal Crew | certain ship types only, Normal Crew never -- dead code: all four are `bAllowAI` 0 |
| Declare Nationality | not for pirate-sea or animal units, Hidden or Invisible units, barbarians |
| Destroy Undead | only undead of a team at war with us (a human: any undead in range) |
| Domination (requirement and effect) | resist chance cap 20% for the AI, 95% for a human; the effect also picks the target under that cap, so it needs a rules decision (one cap for all, or an AI-chosen target) |
| Earthquake | every owned plot in range belongs to a team at war with us |
| Escape | not at 50+ damage |
| Feed | 20+ damage |
| Hastur's Razor | one of its own damaged units in range (a human: any) |
| Healing Salve | 25+ damage |
| Hellfire | not on its own plot |
| Recruit Mercenary | never for the Khazad; only with a unit at war within 1 plot |
| Rob Grave | not for Good alignment |
| Sanctify | plot (x+1, y+1) must be its own (a Python quirk); never Infernal |
| Scorch | plains / Fields of Perdition only if not its own; snow only if its own and not Doviello or Illians |
| Sirona's Touch | 15+ damage |
| Spread the Council of Esus | its state religion is Esus |
| Spring | desert only if its own (no flames); never Infernal |
| Take Equipment (22 AI-castable `SPELL_TAKE_*_PROMOTION`) | caster rating more than 20 above the holder's (was strength 2 above), and the holder's unit type lacks the item as a free promotion |
| Upgrade Doviello Warrior (worker -> Beastman) | at war, and workers at least the city count |

**A3. Other AI behaviour inside rules functions** (mostly C++ "BETTER AI" additions):

| # | where | what the AI does differently | `ffh-ai` relies on it |
|---|---|---|---|
| a | `group/movement.rs` `group_attack_force_inner` (`CvSelectionGroup::groupAttack`) | an AI group attacking an enemy city whose least damaged guard falls in 1-7 bombard turns (`group_get_bombard_turns`, docs/SIEGES.md) bombards with every unit and ends the head's moves instead of attacking (a human attacks); the pre-attack AI casting there is the hook `AiHook::GroupAttackSpells`, which `ffh-ai` ignores (the C++ AI port casts there) | yes: `campaign.rs` bombards with its siege engines before it strikes |
| b | `movement.rs` `group_ai_get_best_group_attacker` | for an AI group, war wizards need 95% odds and heroes 60% (FfH: 85%; a dead hero returns, `unit/fallen.rs`) to be chosen as the attacker, units above level 4 count half below 95% | implicitly (assaults) |
| c | `movement.rs` `group_ai_get_best_group_sacrifice` | AI war wizards, heroes and units above level 4 count as the least valued sacrifice (value 1) | as b |
| d | `player/civics_religion.rs` `player_religion_refusal` (`canDoReligion`) | an AI cannot "do" a religion its leader weights below 0 (a human: only at -100 or less); feeds conversion and forced-religion deals | yes: `empire.rs` filters religions through `player_can_convert` |
| e | `civics_religion.rs` `player_convert_refusal` (`canConvert`) | an AI cannot convert to a religion weighted below 0 (the favourite-religion part is inert: only the C++ AI port sets a favourite religion) | yes |
| f | `unit/promotions.rs` `unit_upgrade_refusal` (`canUpgrade`) | AI missionary-AI units below level 2 cannot upgrade (stops priest spam) | yes: upgrades and priest training |
| g | the same | AI permanent-defense units cannot upgrade to units without a defensive bonus -- inert for `ffh-ai`: only the C++ AI port sets the flag | no: delete |
| h | `unit/ffh.rs` `unit_summon` (`castCreateUnit`) | an AI caster's summon is flagged for suicide mode, a Fireball summon bombards at once, temporary summons join the caster's group | yes: `casting.rs` and `magic.rs` read `ai_suicide_summon` |
| i | `unit/ffh.rs` `unit_do_immortal_rebirth` | a reborn AI immortal gets a heal mission | no |
| j | `unit/missions.rs` `unit_found` | an AI settler's counter-AI escorts leave its group | mostly inert |
| k | `ffh/custom.rs` `cf_gift_unit` (`giftUnit`) | a Manes given to an AI Infernal joins a city as population, (100 - 5 x pop)% of the time, never in a full outpost; a human keeps the unit | no |
| l | `player/diplomacy_trade.rs` `player_can_trade_item` (`canTradeItem`) | an AI keeps one copy of a resource it trades; a human may trade its last | little: `trade.rs` keeps a copy anyway |
| m | `path.rs` (path callbacks; `ai_get_plot_danger`) | AI groups that cannot fight avoid danger, AI land groups path only within their area, attack paths weigh defences, border danger counts for the AI only | heavily: decision support inside the shared path finder; low priority |
| n | `path.rs` (`Game::path_ai_sea_blocked`, the flag `MOVE_BOATS`; this game's sea, docs/NAVAL.md section 8) | an AI-controlled ship in its team's range never paths out of it; an AI-controlled land group never paths onto water it would be at sea on, unless the search passes `MOVE_BOATS`, and then only onto water in range (or a plot where its units would board a ship of its team; boats need Sailing, for every player); a human's groups (not automated) path over any water, its ships kept in range only when the move asks (`MOVE_SEA_RANGE`, docs/NAVAL.md 7.1) | yes: `ffh-ai` `naval.rs` (`walk_home_in_boats`), `reach.rs`; a human's automated groups get it too. |

**A4. AI shortcuts written as rules**
- **Lairs** (`unit/lifecycle.rs` `unit_set_xy`): an AI unit at war with the barbarians that
  enters any lair destroys it; a human unit destroys only non-permanent ones and explores the
  permanent ones (Barrow, Goblin Fort, Ruins) with the Explore Lair spells, which the AI cannot cast
  (`bAllowAI` 0). `ffh-ai` targets lairs this way (`military.rs`). Needs a design decision.
  (A lair's `clear_gold`, the start dens' 75, is paid to either: docs/MAPGEN.md, "Start dens".)
- **Information** (`unit/movement.rs` `unit_can_move_into`, `plot/units.rs` `plot_movement_cost`,
  the path finder's revealed checks): the AI moves with full information (enemy checks on
  unseen plots, the real owner rather than the revealed one, real terrain costs on unrevealed
  plots). An information advantage `ffh-ai` relies on throughout; expensive to remove.
- **Godslayer** (`ffh/events.rs` `ev_ascension`): the sword goes to a human rival first
  (+2000 to the pick); a human gets it through an event that hides it on a remote plot, an AI in its
  capital.
- **Barbarian city production** (`ffh/custom.rs` `cf_barb_city_production`, `cf_barb_city_unit`;
  `CustomFunctions.BarbCityProduction`): AI production code in the rules (called from `ffh-ai`
  `production_alloc.rs`, and for a stronghold's garrison `production.rs`); not a rule, belongs in
  the AI.
- **City specialties** (`city/specialties.rs`, `city_offer_specialty`; this game's,
  docs/SPECIALTIES.md): an AI city's specialty is picked by the rules as soon as it is offered
  (food first, then great people, class experience, the rest); a human chooses among the three
  offers. AI policy in the rules, belongs in the AI.

## B. Difficulty handicap (legitimate: Civ4's difficulty system)

The handicap tables give AI players their own percentages: train, construct and create costs
(`player/units.rs`, `player_get_production_needed_*`), growth, unit cost and supply, inflation, war weariness
(`player/economy.rs`), civic upkeep, upgrade price, work rate, free XP (`city/turn.rs`, `city_apply_build_effects`), the animal and barbarian
combat bonuses (`unit/combat.rs`, `combat_handicap_terms`), starting units
(`player/start.rs`), free techs (`game/setup_init.rs`, `init_free_state`) and the starting-plot pick order. At the
standard handicap (Noble, which AI-only games use) the AI already gets construct 85%, unit supply
50%, upgrade cost 25%, inflation 50%, war weariness 70% and +25% against barbarians; in all-AI
games these apply to every player alike. Hard-coded, not scaled by difficulty: an AI city's
initial production of 10 (`INITIAL_AI_CITY_PRODUCTION`, `city_init`) and, for an AI that has met a
human, a free unit and a free military unit a city (`player_unit_cost_with_soldier_support`). The AI-assist options `AI_NO_MINIMUM_LEVEL` and `AI_NO_BUILDING_PREREQS`
are gone (2026-11-10): the AI trains and builds by the same rules as a human. The per-era AI modifier, 0 at every difficulty, went with eras (2026-11-10).

## C. Decisions a human makes in a popup and the AI by code (no rules difference)

These go through `Controller`: production and its re-choice triggers, research and free techs,
conquered and flipped cities (the AI never gifts a conquered city and keeps a flipped one),
captured units, gifts, elections,
take-control offers, the citizen governor, trade denials, end of turn, war-plan bookkeeping, the
AI's queued follow-up attack, automation and wake-ups, `AI_isDeclareWar` (AI units enter closed
borders or declare war when moving only with a war plan ready; inert because `ffh-ai` declares war
explicitly). Three events give a human the AI's answer because the port has no popup hook for them:
Heroic Gesture 2, Great Mediator 2 (`ffh/random_events_b.rs`: `do_heroic_gesture2`, `do_great_mediator2`) and Wedding Feud 3
(`random_events_a.rs`: `do_wedding_feud3`).

## D. Data flags

- **Spell `bAllowAI`** (`allow_ai` in `spells.jsonc`): 57 of FfH's 267 spells cannot be cast by an
  AI: the 9 Explore Lair spells, 6 Take Equipment (building, unit, Infernal Grimoire), 4 Crew, 5
  Hire, 6 Found Temple, and Add to Flesh Golem, Arena Battle, Blaze, Burning Blood, Call Form,
  Commander Split, Consume Soul, Create Battering Ram, Enter Portal, Herald's Call, Hide,
  Impersonate Leader, Kidnap, Mask, Open Chest, Promote Settlement, Read the Grimoire, Reveal,
  Sacrifice Altar, Sacrifice Pyre, Sing, Slave Trade Buy, Slave Trade Sell, Sprint, Taunt, Tsunami,
  Wane. These are capabilities the old AI could not value: opening one needs AI logic for it (the
  lairs go with A4). **Moved** (2026-10-27): the rules no longer check `bAllowAI` (docs/PORTING.md,
  "Changes from FFH2"); ffh-ai keeps them out of its generic casting (`casting::castable_spells`)
  and casts Arena Battle, Sacrifice Altar, Wane and Kidnap by logic of their own (`unflagged.rs`,
  `civs/`); the C++ AI port keeps the check. Opening another one is now an ffh-ai change alone. This
  game's spells added five more without `allow_ai` (62 of 319 now): Wellspring, Name the Tithe, The
  Cull, Steer the Storm and Enter the Delve, each cast by ffh-ai logic of its own (`civs/`,
  `lanun_khazad.rs`).
- Trigger `bOtherPlayerAI` (Saundra, Switch Civs never pick a human as the other player),
  civilization `bAIPlayable` (equal to `bPlayable` for every civilization), promotion `bAIControl`
  (Enraged: the unit acts on its own, for a human too): legitimate.

## E. Other asymmetries

- **Human-only rules that could be made symmetric**: stale production decays only in human cities
  (`city_do_decay`, a BtS anti-exploit); free techs through `chooseTech` reach only
  humans (Iron Orb option 3 gives an AI nothing: `player_choose_tech`, `apply_iron_orb3`; an AI member of a
  human team gets no first-to-discover tech: `team_set_has_tech`); only a human entering Letum Frigus gets its reward (`on_move_letum_frigus`), and
  the seven unique-feature events (`canTriggerUniqueFeature*`) and Parith trigger only for humans
  (`random_events_a.rs`); only human Elohim see the unique improvements at the start
  (`ev_game_start`); the barbarians declare war only on a human Barbarian-trait civilization
  that is far ahead (score at least 1.5 times the second's, from turn 20: `ev_begin_player_turn`).
- **Legitimate**: the challenge options (One City Challenge, Always War,
  changing difficulty: about 20 sites), the BtS trade rules between human and AI teams (a human
  cannot become an AI's vassal, only AI teams sell war or peace with third parties, an embargo, or a
  civic or religion change; `ffh-ai` hires war allies this way), a human team that becomes a vassal
  is played by the AI from then on (`team/diplomacy.rs`, `team_set_vassal`; docs/VASSALS.md 6.1),
  Impersonate Leader cannot be cast in a human player's city (`spells_a.rs`,
  `req_impersonate_leader`), the event semantics that need a human's attitude
  (`player_event_refusal`), Earth Day pushing a civic onto AI civilizations, Switch Civs for a
  leading human, holy-city and headquarters preference within mixed teams, minor ones (a traded
  city keeps its anger timers only for a human receiver; human starting units are scattered; only a
  human can set a spell to cast by itself, `unit_can_spell_automate`; trophies count for humans
  only).
- Plot flags that only scenarios set (`move_disabled_human` / `_ai`): inert.

## Not ported as rules (AI policy in the Python)

- `CvGameUtils.canBuild` (no forts, no windmills under Arete, workshops need Guilds unless Fallow,
  no cottages under Aristocracy, no farms for Fallow): not rules (`py_can_build` answers -1);
  `ffh-ai` applies the bans in `workers.rs` except the cottage ban, retired with Aristocracy's
  farm modifier (docs/EMPIRE.md 4.1).
- `cannotResearch` (religion techs the leader dislikes; Stirrups for the Clan and the Luchuirp),
  `cannotTrain` (scout, demagog, settler, worker and adept caps, no Warriors once better units are
  trainable, no Airship or Lightbringer, early caps on some units, no Privateers once two teams
  have Optics and Iron Working), `cannotConstruct` (no Mercurian Gate for evil AIs, Prophecy of
  Ragnarok only for evil AIs), `cannotCreate` (never Purge the Unfaithful, no Samhain under 4
  cities, no projects early or in weak cities): not applied anywhere, but that `ffh-ai` upgrades no
  Frigate to an Airship (`units::upkeep`). For the religion techs,
  `ffh-ai` counts no founding for a religion the leader refuses (`empire::refuses_religion`), but may
  research the tech for its other uses.
- `CustomFunctions.warScript` / `dogpile`: replaced by `ffh-ai`'s diplomacy; `onUnitBuilt`'s AI
  unit-AI quotas, `AI_chooseProduction`, `AI_chooseTech`, `AI_MageTurn` and the C++ AI calls (the
  `// AI:` markers in `ffh-core`, including the pre-attack casting in `groupAttack`): replaced or omitted.

## Suggested order for moving the hacks

1. The 19 live spell gates of A2 (the same conditions in the AI; no game should change) and the 4
   dead crew branches (delete); Domination needs its rules decision first.
2. The religion bans (A3 d, e) into `empire.rs`; the missionary upgrade ban (A3 f) into the AI's
   upgrades, and A3 g deleted.
3. The summon handling (A3 h) and the small ones (i, j, k, l) into the AI.
4. The group-attack AI branches (A3 a-c): `ffh-ai` would choose attackers and bombard itself --
   the most work, and to be measured.
5. Lairs and the Explore Lair spells (A4): a design decision.

Leave B (difficulty), the challenge options and C; the information advantage (A4) and the path
finder's AI options (A3 m) are large AI changes for little gain.
