# Resource secret techs: Armageddon-revealed map strategies

Status: design only (2026-12-02, the owner's discussion). Nothing is built. This file records the
purpose, the rules decided so far, the design guardrails, the draft candidate pool, what was
considered and dropped, and what is still open.

Not FFH2: a new rules layer of this game. When built it is in every game, not behind an option,
and its changes are listed in `docs/PORTING.md` ("Changes from FFH2").

Status words follow `docs/EMPIRE.md`: **decided** (the owner said so plainly), **leaning**
(tentative preference to confirm before building), **proposed** (suggested in discussion, awaiting
the owner's word), **open** (unanswered).

## 1. Purpose

The map should matter more in deciding a civilization's strategy—and keep reopening that decision
past turn 50.

In Civ4/FFH2, almost every map resource is visible early, and knowing both your starting tiles and
a fixed recipe table lets a player pre-solve their strategy by turn 40–50 (the BtS *Sid's Sushi*
trap: seeing four seafood on turn 20 and executing one script for the rest of the game).

To break that without adding a separate economic subsystem like BtS Corporations:

- **Hidden until revealed on the Armageddon clock:** a small subset of resource-driven secret techs
  is dealt to each game and revealed in waves at Armageddon Counter thresholds, so players cannot
  know at turn 50 which resources will turn into build-defining prizes later.
- **Map volume as contested fuel:** every revealed tech gates native game content—National Wonders,
  National Champions (Heroes), Unique Buildings, and Unique Units—behind aggressive **percentage of
  world supply** thresholds on one specific resource. Because payoffs are National-Wonder-style
  rather than exclusive World Wonders, multiple empires research the same tech and contest the
  fuel across territory, trade routes, diplomacy, and war.

## 2. Rules

### 2.1 Cadence and dealing

- **Three waves: AC 25, 50, and 75** (**decided**). On the 300-turn passive doom clock
  (`CLOCK_TURNS` in `crates/ffh-core/src/deck/doom.rs`), these land roughly around turns 70, 145,
  and 215 (earlier or later as players move the counter).
- **Two secret techs per wave** (**decided**): six per full game, drawn from a much larger pool
  (~20+ entries) so most games do not see most secret techs.
- **Hidden until revealed, then open to everyone** (**decided**): dealt techs do not appear on the
  tech tree before their AC threshold. At AC 25 / 50 / 75, that wave's two techs appear on the tech
  tree as normal researchable technologies for every civilization.
- **Specific resources only** (**decided**): each tech keys on one specific resource from
  `data/json/bonuses.jsonc`. There is no resource-family abstraction and no terrain/feature fuel
  (terrain and features are not counted or tracked in an intuitive way for players).
- **No artificial rescue for absent or low-spread resources** (**decided**): if Hell spread is low
  at AC 75 (or a resource is scarce on a map), we do not add special eruption/fix-up mechanics to
  guarantee every dealt tech is easily usable. A minimal deal check (`original map count >= 3`,
  **proposed**) avoids degenerate 0-copy rolls (e.g. Whale on an inland map).

### 2.2 National-Wonder-style payoffs and volume thresholds

- **National, not World-unique** (**decided**): payoffs are a mix of **National Wonders**,
  **National Champions** (1 per civilization), **Unique Buildings**, and **Unique Units**—not
  World Wonders where only one player gets the payoff of researching the secret tech. Multiple
  civilizations can invest and fight over the fuel.
- **Aggressive percentage-of-world thresholds** (**decided**): instead of 1-to-1 linear scaling or
  flat `bonus_affinity` stat bonuses, each tech unlocks up to three discrete qualitative tiers
  (1st, 2nd, and—where applicable—3rd) gated by a percentage of the world's supply of its resource.
  - **Proposed percentage triple:** **25% / 50% / 75%** (rounded up via `ceil`, e.g. `2 / 3 / 5` on
    a 6-copy map, `1 / 2 / 3` on a 4-copy map, `3 / 6 / 9` on a 12-copy map). Mirrors the game's
    share-of-the-world score (`docs/SCORE.md`) and naturally makes 50% contested (at most two civs
    tied) and 75% a true monopoly that strips Tier 1 from every rival.
- **Denominator — original map-start count** (**decided** for Hell resources; **proposed** uniformly
  for all resources):
  - For Hell-mutated resources (`cf_do_hell_terrain` in `crates/ffh-core/src/ffh/custom.rs`), the
    denominator is the number of **proto-hell resources originally on the map** at game start:
    - `BONUS_NIGHTMARE`: original `BONUS_HORSE` + `BONUS_COW` plots
    - `BONUS_SHEUT_STONE`: original `BONUS_MARBLE` plots
    - `BONUS_RAZORWEED`: original `BONUS_COTTON` + `BONUS_SILK` plots
    - `BONUS_GULAGARM`: original `BONUS_BANANA` + `BONUS_SUGAR` plots
    - `BONUS_TOAD`: original `BONUS_SHEEP` + `BONUS_PIG` plots
  - Using the original map-start plot count uniformly for normal resources as well prevents
    pillaging or terrain mutation from shrinking a resource's denominator.
- **Numerator — available copies, imports included** (**decided**): counts
  `player_get_num_available_bonuses` (owned connected tiles + diplomacy imports + Caravan cargo
  from `docs/TRADE.md` − exports). Trading to assemble a threshold is intended play; because
  diplomacy deals and Caravan cargo conserve copies (sender −1, receiver +1), total shares stay
  conserved.
- **Dropping below a threshold** (**decided**):
  - **Units already trained:** nothing happens to them—same as any other unit trained with a
    resource you later lose. You simply cannot train new units above your active cap/tier until
    supply is restored.
  - **Active Wonder/Building tier rules:** evaluated live against your current share; dropping
    below a tier switches that tier's ongoing passive off until you cross back over (**proposed**).

## 3. Design principles and guardrails

Every candidate tech and tier effect is checked against these rules (established 2026-12-02):

1. **The maximally degenerate player test** (**decided**): ask how a maximally degenerate player
   would abuse a rule, and ask whether that play is overall okay for the game.
2. **Qualitative change over flat yields** (**decided**): a tier should change what the player
   builds, trains, settles, trades, or fights over—not add generic flat gold/hammers.
3. **No unit or Hero auras** (**decided**): do not put stack-wide or army-wide passive buffs on a
   unit or Champion, because auras scale quadratically with army size. Champions and Unique Units
   carry self-contained combat stats, patterns, targeting, and actions.
4. **No accidental friendly fire and no per-route toggles** (**decided**): passive trade/empire
   effects must not hurt legitimate allies or vassals, and must not force micro toggles to turn
   them off (e.g. rejected draining guard muster at foreign Caravan destinations).
5. **No build-finish / hurry-method bonuses** (**decided**): never grant a unit bonus for being
   gold-rushed or hurried, because optimal play becomes building to 99% and rushing the last turn.
6. **No repeatable Armageddon-counter drops or repeatable forced truces** (**decided**): the Elohim
   keep their unique exception on lowering the counter for now.
7. **No ad-hoc exclusions** (**decided**): never patch an unbalanced interaction with a special-case
   asterisk (e.g. "except Hallowing of the Elohim"); redesign the underlying rule instead.
8. **Bare, calculated UI text** (`CLAUDE.md`, `docs/PLAY_DESIGN.md` §4.9): tooltips state exact
   thresholds as both percentage and live count (`3 of 8 Ivory (38%)`), with no lore fluff.

## 4. Draft candidate pool (**proposed**)

All 20 entries below are **proposed drafts** with placeholder numbers, designed to avoid overlap
with the existing 118 cards in `data/json/cards/` and to obey every guardrail in section 3. With
2 techs revealed per wave, any given game sees 6 of 20 (~30%).

### 4.1 Wave 1 — AC 25 (mainland food and common luxuries)

1. **Ivory — *Howdah Craft***
   - **25%:** Unlocks **War Elephants** (national cap 2; Large 2-cell frontliner with Trample and
     bonus damage vs. city guards).
   - **50%:** National Wonder (*The Tusker Kraal*) — War Elephant cap rises to 5, and War Elephants
     fire a pre-battle ranged volley from the howdah before melee begins.
   - **75%:** National Champion (*The White Behemoth*) — Large 2-cell Hero that causes Fear and
     whose own hits ignore fortification and armor.

2. **Wine — *The Red Vintage***
   - **25%:** National Wonder (*The Grand Cellars*) — your empire suffers no war weariness, and
     cities generate +100% culture while at peace.
   - **50%:** Units trained in the Wonder's city gain **Bacchant** (immune to fear, +1 movement,
     and kills grant a burst of culture to the nearest friendly city).
   - **75%:** **Bacchant** applies to units trained in all of your cities.

3. **Fish — *Saltblood Charter***
   - **25%:** Unique Building (*Salt-Curing Wharf*, coastal cities) — grants +4 sea range from that
     port, and land units trained there suffer no amphibious attack penalty.
   - **50%:** National Wonder (*The Great Fleetworks*) — your ships heal in open water, and coastal
     cities with an unblocked harbor muster city guards twice as fast (`docs/SIEGES.md`).
   - **75%:** Unlocks **Sea-Reavers** (national cap 4) — amphibious shock raiders with +50% attack
     from ships and zero extra movement cost to disembark.

4. **Fur — *The Pelt Road***
   - **25%:** National Champion (*The White Hunter*) — stealthy recon Hero that ignores terrain
     cost and targets enemy back-row casters and healers first.
   - **50%:** Recon and archer units gain **Winter-Strider** (double movement in forest, tundra,
     and snow; cold immunity; double Raid take under `docs/RAIDS.md`).
   - **75%:** *The White Hunter* gains Blitz, and your recon units ignore enemy border stops.

5. **Wheat — *The Bread Levy***
   - **25%:** National Wonder (*The Royal Granaries*) — cities can draft soldiers without requiring
     a drafting civic and with no unhappiness (normal population cost and draft limits still apply).
   - **50%:** Cities with a Granary muster city guards 50% faster, and newly founded cities start
     at size 2.
   - **75%:** Every city gains +1 guard above your normal city guard cap.

6. **Gold — *Sovereign Mint***
   - **25%:** National Wonder (*The Imperial Mint*) — raises your free-soldier upkeep allowance by
     +50% (`docs/MUSTER.md`).
   - **50%:** Unit upgrades cost half gold, and capturing or raiding cities yields +50% gold.
   - **75%:** Cities can gold-rush buildings and Wonders at half price.

7. **Cow — *The Great Drovers*** *(note: Hell terrain mutates Cow into Nightmare later)*
   - **25%:** Unique Building (*Drovers' Yard*) — mounted units train 35% faster here and heal to
     full in 1 turn inside the city.
   - **50%:** Unlocks **Steppe Outriders** (national cap 4) — fast light cavalry with high
     withdrawal chance and double Raid take.
   - **75%:** National Champion (*The Iron Drover*) — heavy cavalry Hero that moves at road speed
     in enemy territory and targets back-row archers and siege first.

### 4.2 Wave 2 — AC 50 (Far-Shore luxuries, rare strategics, wider trade)

8. **Silk — *The Loom of Coin*** *(Far-Shore luxury on Marches)*
   - **25%:** National Wonder (*The Silk Exchange*) — +2 Trade Route slots, and any city
     originating a foreign Caravan can gold-rush units at half price (no civic required).
   - **50%:** Each active foreign Caravan raises your free-soldier upkeep allowance, and foreign
     Caravans can run to peaceful civilizations without Open Borders.
   - **75%:** Doubles foreign Caravan gold, and every foreign destination city grants live map
     vision around it.

9. **Gems — *Prismatic Artifice*** *(Far-Shore luxury on Marches)*
   - **25%:** National Wonder (*The Prism Vault*) — your casters' battle spells ignore half of
     enemy magic defence.
   - **50%:** Unique Building (*Faceted Sanctum*) — arcane units trained here gain +25% battle
     spell damage and +50% magic defence.
   - **75%:** National Champion (*The Shard Archon*) — Large 2-cell magic-immune arcane juggernaut
     that fights in the front row while casting full-power spells.

10. **Incense — *Rites of the Thurible*** *(Far-Shore luxury on Marches; owner approved direction,
    2026-12-02)*
    - **25%:** National Wonder (*The Great Censer*) — cities with a Temple can train Priests of any
      religion present in that city (ignoring state religion), and Temples double Great Prophet
      points.
    - **50%:** Unique Building (*Thurible Cloister*) — Menders and Priests trained here gain +3
      speed and +1 HEAL action in battle (answering their baseline `speed: 3`, `count: 2` in
      `data/json/units.jsonc`).
    - **75%:** Raises High Priest national cap by +3, lets Priests upgrade to High Priests without
      `Theology`, and unlocks National Champion (*The Hierophant*, a high-HP battle-priest with
      full-row heal and a holy smite).

11. **Marble — *Titan Masonry*** *(note: Hell terrain mutates Marble into Sheut Stone later)*
    - **25%:** Unique Building (*Colossus Bastion*) — upgrades that city's guards to **Marble
      Sentinels** (high HP/DEF, immune to fire, poison, and fear) and halves bombard damage.
    - **50%:** Unlocks **Marble Titans** (national cap 3) — Large 2-cell self-contained front-row
      walls with heavy armor/HP that cannot be flanked.
    - **75%:** National Wonder (*The Quarry of Kings*) — Bastion cities get +1 guard above your
      normal guard cap, and bombardment cannot drop their guards below 50% HP.

12. **Whale — *Leviathan Hunting***
    - **25%:** Unlocks **Whaler Frigates** (national cap 3) — fast warships with +2 sight and +50%
      damage vs. sea monsters and capital ships.
    - **50%:** National Wonder (*The Oilworks*) — ships gain +2 movement and +4 sea range, and fire
      attacks and spells deal +25% damage.
    - **75%:** Unlocks **Harpoon Dreadnoughts** (national cap 2) — flagships that bombard coastal
      cities from 2 tiles offshore (`bombard_range`).

13. **Reagents — *The Alchemical Conclave***
    - **25%:** Unique Building (*Alembic Spire*) — Adepts and Mages trained here start with +1 free
      spell-sphere promotion.
    - **50%:** Unlocks **Alchemical Bombers** (national cap 4) — middle-row ranged units whose
      attack hits an entire enemy row with fire/poison damage.
    - **75%:** National Wonder (*The Philosopher's Kiln*) — all your arcane casters gain Twincast.

14. **Sugar — *The Cane Barons***
    - **25%:** Unique Building (*Distillery*) — halves occupation disorder turns in newly captured
      cities and adds +2 happiness.
    - **50%:** Unlocks **Buccaneers** (national cap 4) — amphibious shock infantry with Pursuit
      (targets cannot withdraw) that heal 25% HP after raiding or capturing a city.
    - **75%:** National Wonder (*The Sugar Bourse*) — +3 Trade Route slots, and overseas cities pay
      zero distance maintenance.

### 4.3 Wave 3 — AC 75 (late-revealed strategics and Hell-mutated resources)

At AC 75, Hell terrain spreads to Neutral civilizations as well as Evil/Ashen Veil ones
(`cf_do_hell_terrain`), making Hell-mutated resources live across most of the map.

15. **Nightmare — *The Pale Cavalcade*** *(proto-hell denominator: original Horse + Cow)*
    - **25%:** Unlocks **Dread Lancers** (national cap 3) — cavalry that causes Fear and Charges
      even in forests and hills.
    - **50%:** National Champion (*The Herald of Hooves*) — solo cavalry Hero with Blitz (two
      attacks per turn) and self-heal on every kill.
    - **75%:** Dread Lancer cap rises to 6, and Dread Lancers gain +1 movement and ignore enemy
      border stops.

16. **Sheut Stone — *The Soul-Kiln*** *(proto-hell denominator: original Marble)*
    - **25%:** Unlocks **Sheut Reavers** (national cap 3) — undead frontliners dealing Death damage
      that heal themselves for half of the damage dealt.
    - **50%:** National Wonder (*The Black Obelisk*) — enemy units cannot heal inside your borders,
      and Sheut Reaver cap rises to 6.
    - **75%:** National Champion (*The Bone Sovereign*) — Large 2-cell undead Hero whose kills in
      battle summon temporary Skeletons into empty front cells on its side.

17. **Mithril — *The Last Forging***
    - **25%:** National Wonder (*The Mithril Armory*) — melee, archer, and cavalry units gain
      **Mithril Plate** (+armor and 50% resistance to elemental/magic damage).
    - **50%:** Unlocks **Runebreakers** (national cap 3) — elite siege-crackers dealing double
      damage to city guards and stripping charms/wards on hit.
    - **75%:** Runebreaker cap rises to 6, and Runebreakers are immune to battle spells and hexes.

18. **Razorweed — *The Briar Realm*** *(proto-hell denominator: original Cotton + Silk)*
    - **25%:** Unique Building (*Thornworks*) — enemy armies ending a turn inside that city's
      borders take attrition damage and lose 1 movement.
    - **50%:** Unlocks **Briar Stalkers** (national cap 4) — recon/ambush fighters whose hits apply
      Poison and prevent healing for 3 turns.
    - **75%:** National Champion (*The Thorn-Warden*) — Large 2-cell frontliner that fills empty
      front cells on its side with temporary living Briar blockers at battle start.

19. **Gunpowder — *Black-Powder Ordnance***
    - **25%:** Unlocks **Culverin Batteries** (national cap 3) — back-row armor-piercing siege with
      heavy bonus damage vs. city guards.
    - **50%:** National Wonder (*The Powder Magazine*) — all siege engines gain +1 bombard range
      and double bombard damage vs. city defences.
    - **75%:** Unlocks **Grand Mortars** (national cap 2) — Large 2-cell back-row artillery hitting
      both enemy front and middle rows on pass 1.

20. **Gulagarm — *The Feast of Ash*** *(proto-hell denominator: original Banana + Sugar)*
    - **25%:** Unique Building (*Ash-Smokehouse*) — city ignores population and Blight
      unhealthiness, and units inside still heal while besieged (`docs/SIEGES.md`).
    - **50%:** Unlocks **Ash-Berzerkers** (national cap 4) — shock frontliners immune to fire and
      poison that deal +50% damage below half HP.
    - **75%:** National Champion (*The Gorged Fiend*) — Large 2-cell monster frontliner with 50%
      spell and arrow resistance that regenerates to full HP each turn.

## 5. Considered and dropped

- **BtS Corporations / Executives:** rejected—executive spam is pure late-game micromanagement,
  and linear `cities × resources` yield scaling rewards wide snowballs rather than distinct
  strategies. Native Wonders, Champions, Buildings, and Unique Units carry the concept directly.
- **World Wonders as the sole payoff:** rejected—losing a wonder race wastes the research detour
  and immediately kills competition for the fuel resource. National-Wonder-style payoffs keep the
  fuel contested all game.
- **1-to-1 linear scaling / plain `bonus_affinity`:** rejected in favor of aggressive discrete
  world-share thresholds.
- **Resource families and terrain/feature fuels:** rejected—no existing family abstraction, and
  terrain/feature counts are not intuitively tracked in the UI.
- **Excluding trade/Caravan imports from the numerator:** rejected—trading to reach thresholds is
  intended gameplay; the right fix for AI giveaway trades is scaling `ffh-ai`'s valuation of
  resources tied to revealed techs (`crates/ffh-ai/src/diplomacy.rs`, `trade::bonus_trade_denial`).
- **Forcing AC resource eruptions / special fixes for sparse Hell resources at AC 75:** rejected—if
  a dealt tech's fuel is hard to assemble in a given game, we leave it as part of the game's
  variance and use original proto-hell counts for thresholding.
- **Unit/Hero auras** (e.g. army-wide defence, army-wide upkeep exemption, squad-wide Blitz):
  rejected—auras scale quadratically with army size and invite stack-shuffling cheese.
- **Passive foreign-Caravan debuffs** (draining guard muster at destination cities): rejected—hurts
  allies/vassals or forces per-route toggles.
- **Gold-rush finish bonuses** (+4 XP on gold-rushed units): rejected—optimal play becomes
  1-gold-rushing every unit at 99% production.
- **Free unit upgrades** (Gold 75% first draft): rejected—spamming cheap Warriors and upgrading to
  tier-4 units for zero gold breaks production curves.
- **Repeatable AC drops / forced truces, and ad-hoc civ exclusions** (Incense first draft):
  rejected—the Elohim keep their AC-lowering niche without special-case exceptions elsewhere.
- **Hex-cleansing on Priest heals** (Incense second draft): too niche/late in one-round battles and
  overlaps the `Abjurer` card (`docs/CARDS.md`).

## 6. Engine, AI, and related notes

- **Engine touchpoints (`ffh-core` / `ffh-data`):**
  - Record original map-start bonus plot counts in `Game` (saved; format bump) once mapgen finishes
    so world-share denominators stay fixed and proto-hell lookups are O(1).
  - Deal 2 techs per AC wave (25 / 50 / 75) into `Game` alongside `Doom` (`deck/doom.rs`); hide
    unrevealed entries from `player_can_research` and the tech tree view until their AC wave hits.
  - Reuse the card file pipeline (`data/json/cards/` or a parallel folder) so each resource tech
    packs its tech, units, buildings, promotions, and text together.
- **AI (`ffh-ai`):**
  - Scale resource valuation in diplomacy (`diplomacy.rs` / `trade.rs`) proportionally higher when a
    revealed AC secret tech uses that resource (both to resist human vacuuming and to seek copies
    the AI itself can use).
  - Weight research toward revealed AC techs whose fuel the AI already holds near a threshold.
- **Related standalone rule raised in the same discussion (2026-12-02, **decided**):**
  - **Squad swap/transfer movement lock (`crates/ffh-core/src/army/squad.rs`):** once a unit has
    moved or attacked in a turn, it is not eligible to be swapped or transferred between squads;
    performing a swap or transfer sets the involved squads' remaining movement to 0 for that turn
    (tracked separately in `TODO.md`).

## 7. Open questions

1. **Tech prerequisites and beaker costs:** should AC-revealed techs have zero tech prerequisites
   (only the AC reveal + a wave-scaled beaker cost, e.g. ~400 / ~1000 / ~2500) so any empire with
   the map fuel can pivot immediately, or require one shallow early tech?
2. **Advance telegraphing:** stay completely hidden until AC 25 / 50 / 75, or preview each wave's
   2 techs 5 AC ahead via `REVEAL_AHEAD` (matching `deck/doom.rs`)?
3. **Final percentage thresholds:** confirm whether **25% / 50% / 75%** is the right universal
   triple (and whether some techs should use only two tiers, e.g. 25% / 60%).
4. **Candidate pool curation:** review, cut, or swap individual entries in section 4 (and decide
   whether to add a few more mainland resources like Dye, Cotton, Pearl, Copper, or Iron).
5. **Emergent unique improvements at AC thresholds:** raised in the same discussion as an appealing
   companion idea—keep as a separate future brief, or fold into the AC 25 / 50 / 75 timeline?
