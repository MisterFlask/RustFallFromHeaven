# Resource secret techs: Armageddon-revealed map strategies

**Status: not built. No part of this is in the game** (checked 2026-12-21): no secret tech, no waves
at 25 / 50 / 75, no tiers, no count of the map's resources at the start, and none of the units,
wonders, or buildings named below. The squad movement lock of section 6 is not built either. It is a
design (2026-12-02, the owner's discussion), still planned (TODO.md). This file records the purpose,
the rules decided so far, the design guardrails, the candidate pool, what was considered and
dropped, what was measured, and what is still open.

**What has changed in the game since the review.** The text and tables below are the review's, of
2026-12-02, except where a line says otherwise. Read them with these in mind:

- **Ivory and Fur need Exploration, not Hunting** (2026-12-17, docs/WORKS.md). Every civilization can
  count them early, so the reason for putting them in wave 2 (2.3, 4.3) is gone. The waves need
  another look.
- **Early technologies are cheaper** (2026-12-17, docs/START.md): Animal Husbandry 130, Calendar 120,
  Masonry 110. The research paces of 8.5 are of the older costs, and of Normal speed; the default is
  Quick since 2026-12-04.
- **Great people hold no cards** (2026-12-18). The cards are Wonders held in strongholds
  (docs/STRONGHOLD_WONDERS.md) or out of the game (docs/EXILED_CARDS.md). Wine's tier 1 (4.5), a
  steadier draw from the bards' deck, has nothing left to draw from. Where an entry was cut or changed
  for repeating a card, check whether the card can still be reached: Stoicism, the Gold Standard, the
  Transmutation Charter, Starmetal Meteor, and Tidecall cannot.
- **Limits of 2.1.** A city has no limit of national wonders (below), so section 9's question 11 is
  answered as the game stands.
- **The new-game screen** opens on the Marches, Standard, six opponents (2026-12-05), so the Marches
  column of 8.6 is the nearer to a default game: Silk, Gems, Incense, and Sugar are the scarce fuels
  there, and most others have 3 or 4 copies.

**Reviewed 2026-12-02** against the game as built (master `5bc01bbf`) and 64 AI games (section 8).
The review changed no decided rule. What it added or rewrote is marked **proposed (review)**:
Claude's, awaiting the owner's word. Where the evidence cuts against a decided rule, section 9 says
so and the rule stands until the owner rules. The draft as first written:
`git show 5bc01bbf:docs/RESOURCE_TECHS.md`.

Not FFH2: a new rules layer of this game. When built it is in every game, not behind an option,
and its changes are listed in `docs/PORTING.md` ("Changes from FFH2").

Status words follow `docs/EMPIRE.md`: **decided** (the owner said so plainly), **leaning**
(tentative preference to confirm before building), **proposed** (suggested in discussion, awaiting
the owner's word), **open** (unanswered).

## 1. Purpose

The map should matter more in deciding a civilization's strategy, and keep reopening that decision
past turn 50.

In Civ4/FFH2, almost every map resource is visible early, and knowing both your starting tiles and
a fixed recipe table lets a player pre-solve their strategy by turn 40–50 (the BtS *Sid's Sushi*
trap: seeing four seafood on turn 20 and executing one script for the rest of the game).

To break that without adding a separate economic subsystem like BtS Corporations:

- **Hidden until revealed on the Armageddon clock:** a small subset of resource-driven secret techs
  is dealt to each game and revealed in waves at Armageddon Counter thresholds, so players cannot
  know at turn 50 which resources will turn into build-defining prizes later.
- **Map volume as contested fuel:** every revealed tech gates native game content (national
  wonders, heroes, buildings and units; section 2.1 has the words) behind aggressive **percentage
  of world supply** thresholds on one specific resource, its *fuel*. Because the payoffs are
  national rather than exclusive World Wonders, several empires research the same tech and contest
  the fuel across territory, trade routes, diplomacy and war.

**The test (proposed (review)).** A reveal is measured by what players do in the fifty turns after
it, as a rolled perk is (`docs/ROLLED_PERKS.md`, "Purpose"): at least one civilization changes
where it settles, what it researches, whom it trades with or whom it fights. A tech that only pays
the civilization already holding its fuel changes nobody's game.

**What the measured games say about it** (section 8). The contest a reveal opens is first a race
for land: when wave 1's techs are shown, 54% to 95% of every fuel's plots lie in land nobody owns,
and the median civilization has two cities. It is a contest between rivals only where they connect
what they own, and the AI today mostly does not (section 6).

**Beside the other mid-game shocks.** Rolled perks (designed; undelivered since Houses were
removed; turns 100, 200, 300; one pick per player) and city perks (built; `docs/SPECIALTIES.md`;
per city) have the same stated purpose. This layer differs in three ways: it is public (every
civilization sees the same two techs), it is keyed to the map (a resource, not a leader), and it
is contested (the fuel can be taken). Its waves were measured on turns 77, 148 and 215, between the
perk turns. The two candidate lists overlap (overseas maintenance, double culture, dual-cast,
supercharged cavalry): section 9, question 10.

## 2. Rules

### 2.1 Words

The draft's terms, in this game's vocabulary (**proposed (review)**; the terms already mean
something here):

| This file | Meaning as built |
|---|---|
| national wonder | a building class with `max_player_instances` 1. A city may hold any number: `MAX_NATIONAL_WONDERS_PER_CITY` is 2 in `global_defines.jsonc`, but `global_defines_alt.jsonc` overrides it with -1, no limit |
| national unit, limit N | a unit class with `max_player_instances` N. As built the limit is soft: past it each one costs 500% (`NATIONAL_UNIT_OVER_LIMIT_COST_PERCENT`). A tech's units use `hard_limit`, as the casters do, so that the fuel sets the number and not gold |
| national hero | the draft's "National Champion": a unit with the Hero promotion, limit 1 per civilization. Today's heroes are one per world; this is a new kind |
| the tech's building, the tech's unit | the draft's "Unique Building / Unique Unit". Here "unique unit" already means a civilization's replacement for a standard class |
| fuel | the one resource a tech counts |
| tier | one of a tech's up to three steps, held while the civilization's share of the fuel is at or above the step's threshold |

### 2.2 Cadence and dealing

- **Three waves: AC 25, 50, and 75** (**decided**). In 64 AI games the waves came on turns 77, 148
  and 215 (medians; the 300-turn clock alone, `CLOCK_TURNS` in `crates/ffh-core/src/deck/doom.rs`,
  gives 75, 150, 225); in eight games of ten the first came between turns 74 and 77 and the third
  between turns 196 and 220. A player who moves the counter moves every wave after.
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
  guarantee every dealt tech is easily usable. A minimal deal check (**proposed**) avoids
  degenerate rolls.

**Proposed (review):**

- **A track of its own beside the Armageddon deck.** Three places (25, 50, 75) of two techs each,
  dealt face down on the first turn with the game's RNG, as `Doom` is. They cannot be cards of the
  deck itself: 25 and 75 are not among its slots (10, 20, ... 100) and a slot holds one card.
- **Shown 5 below the threshold, researchable at it.** The deck's own rule (`REVEAL_AHEAD`): at
  AC 20 / 45 / 70 every player sees the wave's two techs with all their tiers; at 25 / 50 / 75
  they can be researched. The fifteen turns between are when the land and the deals move. What
  shows a deck card early (the Orrery) shows these early. This answers the draft's question on
  telegraphing: the decided rule keeps the techs off the tech tree until the threshold, and the
  track is where they are seen before it.
- **One-way.** A tech once shown stays shown, and once researchable stays researchable, when the
  counter falls back (Corlindale's Peace takes 10 off it). The deck's slots work the same way.
- **The deal check runs when the tech is shown**, as `DoomCard::valid` does; a tech that fails is
  dealt again from its wave's pool, and with none left the place stays empty. A fuel passes when:
  1. its denominator (2.4) is at least 2, so that tiers 1 and 2 can both be held (2.5: a tier of
     rank k needs at least k copies). The draft's check was 3. On what was then the new-game screen's
     default map (Fractal, Small, four civilizations) most fuels have 2 copies (section 8.6): a check of 3
     refuses Ivory on 77% of those maps, Marble on 84%, Wine on 58%, Gold on 53%, and would leave
     most waves short;
  2. the plots carrying it now are at least its tier-1 count, so tier 1 can be reached by someone.
     This keeps a hell-fuel tech out of a game that has no hell terrain. It adds nothing to the
     map, so it is a check and not a rescue.

### 2.3 The tech (**proposed (review)**)

- **Prerequisites: the fuel's own techs and no others.** A copy counts only when its owner knows
  the tech that lets the fuel be traded (`tech_city_trade`, and `tech_reveal`) and has built the
  improvement that connects it, which has a tech of its own (`data/json/builds.jsonc`). Without
  them a civilization's share is 0 whatever it owns. The secret tech lists them as its needs
  (`and_pre_reqs`, as a card's needs): Exploration for Ivory and Fur (Hunting until 2026-12-17),
  Masonry for Marble, Calendar for Silk and Sugar, Philosophy and Calendar (the Plantation) for
  Incense, Knowledge of the Ether and Calendar for Reagents, Mining for Gold and Gems, Crafting for
  Wine, Agriculture for Wheat, Animal Husbandry for Cow and Nightmare, Necromancy and Masonry (the
  Quarry) for Sheut Stone, Sailing for Whale, Fishing for Fish, Mithril Working for Mithril,
  Blasting Powder for Gunpowder.
- **A fuel belongs to the wave by which its techs can be known.** Measured (section 8.5): the
  median AI knows 5 techs when wave 1 comes, 9 at wave 2 and 14 at wave 3, of 84. Crafting,
  Mining and Agriculture are known to nearly all at wave 1; Calendar (cost 160), Masonry (140) and
  Animal Husbandry (180) are one cheap tech away. Hunting (460) is about 43 turns of the median
  civilization's research at wave 1, 32 at wave 2 and 12 at wave 3. Philosophy and Knowledge of
  the Ether, each behind Mysticism, are about 40 turns away at wave 2 and 16 at wave 3. Mithril
  Working and Blasting Powder stand at the end of chains of 15,000 to 17,000 beakers and were
  known to no civilization in any game. Section 4 assigns the waves by this.
- **Cost: one tech of its era**, so that the bet is a detour of the length of any other tech
  then. About 150 / 250 / 400 for the three waves: 14, 18 and 11 turns of the median
  civilization's research when the wave comes (costs are ×1.3 at Standard size). The draft's
  ~400 / ~1000 / ~2500 are about 37, 70 and 67 turns.
- **Researching it gives nothing by itself.** Its content needs the tech and the tier. Tech
  trading is off (`docs/EMPIRE.md`, section 10), so each civilization pays for its own.
- **Its file is a card's file** (`data/json/cards/`, `docs/CARDS.md` section 2): the tech with its
  units, buildings, promotions and text. It is not a card: no suit, nothing deals it to a great
  person, and it is researched.

### 2.4 Shares

- **Numerator: available copies, imports included** (**decided**): counts
  `player_get_num_available_bonuses` (owned connected tiles + diplomacy imports + Caravan cargo
  from `docs/TRADE.md` − exports). Trading to assemble a threshold is intended play; because
  diplomacy deals and Caravan cargo conserve copies (sender −1, receiver +1), total shares stay
  conserved.
- **Denominator: original map-start count** (**decided** for Hell resources; **proposed** uniformly
  for all resources):
  - For Hell-mutated resources (`cf_do_hell_terrain` in `crates/ffh-core/src/ffh/custom.rs`), the
    denominator is the number of **proto-hell resources originally on the map** at game start:
    - `BONUS_NIGHTMARE`: original `BONUS_HORSE` + `BONUS_COW` plots
    - `BONUS_SHEUT_STONE`: original `BONUS_MARBLE` plots
    - `BONUS_RAZORWEED`: original `BONUS_COTTON` + `BONUS_SILK` plots
    - `BONUS_GULAGARM`: original `BONUS_BANANA` + `BONUS_SUGAR` plots
    - `BONUS_TOAD`: original `BONUS_SHEEP` + `BONUS_PIG` plots
  - For the other resources the same count is used, so that destroying or mutating copies cannot
    shrink a denominator. (Pillaging never could: a pillaged plot keeps its resource and only
    leaves its owner's numerator.)

What the numerator is, as built (read 2026-12-02; **proposed (review)** that the rules text say
it this way):

- It is the count of the capital's trade network (`plot_update_plot_group_bonus`,
  `crates/ffh-core/src/plot/ownership.rs`). An owned plot counts when its owner knows the fuel's
  techs, the plot is a city or carries the improvement that connects the fuel, and it reaches the
  capital by route, river, owned water or an outpost lane. War and blockade cut plots off. A
  civilization without a capital counts 0.
- A copy received cannot be traded on. A deal is locked for 10 turns (`PEACE_TREATY_LENGTH`). An
  AI keeps its last copy; a human may give all. A vassal keeps one copy and sends its spares to
  its master. A Caravan's cargo is chosen by the sender: the recipient "pays nothing and decides
  nothing" (`docs/TRADE.md`, section 5), so nobody can order fuel by Caravan, and a player who
  ships its fuel as cargo lowers its own share.
- **Counted per player**, not per team: a vassal's spares already arrive as imports.
- **The count is taken after the starts are normalized** (`normalize_add_extras`,
  `equalize_starts` add resources near starts), before the first turn.

What changes the copies in a game, as built. None of it is to be patched (guardrail 7); it decides
which resources make good fuel (guardrail 14):

| Source | Fuels it touches |
|---|---|
| Hell terrain (plot counter above 9; reverts below 10) | Cow → Nightmare, Marble → Sheut Stone, Silk → Razorweed, Sugar → Gulagarm. Wheat is removed (a Snake Pillar), except under a city. On cooling a Nightmare becomes Horse or Cow at random, a Snake Pillar a random grain |
| Buildings that grant a copy (`free_bonus`) | Gold (the Khazad palace, the Dragon's Horde), Gems (the Dragon's Horde), Silk (a Spider Pen, which a captured Giant Spider builds, one a city) |
| Mine discoveries | Gold, Gems, Mithril, Gunpowder |
| Lairs | Gold, Gems, Fish |
| Cards (neither can be reached now) | Starmetal Meteor adds Mithril; Transmutation Charter turns one resource of a group into another on the caster's own plot (luxuries: Ivory, Wine, Fur, Gold, Silk, Gems, Sugar, Whale; strategic: Gunpowder, Mithril, Reagents; food: Fish, Wheat, Cow) |
| Land to sea and back (Sea Recedes, Tidecall), Meteor craters | any; Fish and Whale most |

A share can therefore pass 100% of the start count, and a fuel can leave the map. In the 64 games
neither happened to a candidate fuel by AC 75.

### 2.5 Tiers

- **National, not World-unique** (**decided**): payoffs are a mix of **National Wonders**,
  **National Champions** (1 per civilization), **Unique Buildings**, and **Unique Units**, not
  World Wonders where only one player gets the payoff of researching the secret tech. Multiple
  civilizations can invest and fight over the fuel. (2.1 has the words this file uses for them.)
- **Aggressive percentage-of-world thresholds** (**decided**): instead of 1-to-1 linear scaling or
  flat `bonus_affinity` stat bonuses, each tech unlocks up to three discrete qualitative tiers
  (1st, 2nd, and where applicable 3rd) gated by a percentage of the world's supply of its
  resource.
  - **Proposed percentage triple:** **25% / 50% / 75%**, rounded up (`ceil`). Mirrors the game's
    share-of-the-world score (`docs/SCORE.md`). At 50% at most two civilizations qualify; at 75%
    one, and its rivals together hold a quarter at most. (A rival keeps tier 1 beside a 75% holder
    only when the count divides by 4: 6 of 8 against 2 of 8.)
- **Dropping below a threshold** (**decided**):
  - **Units already trained:** nothing happens to them, as to any other unit trained with a
    resource you later lose. You simply cannot train new units above your active cap/tier until
    supply is restored.
  - **Active Wonder/Building tier rules:** evaluated live against your current share; dropping
    below a tier switches that tier's ongoing passive off until you cross back over (**proposed**).

**What the triple is on a real map** (measured, sections 8.1 and 8.6). A Standard map of six
civilizations carries 3 to 5 copies of a typical fuel, so the thresholds are **1 / 2 / 3 copies**
(2 / 3 / 4 with five). The default Small map of four carries 2 or 3, where the percentages alone
give 1 / 1 / 2. Only Fish (17), Cow (9) and the proto counts of the hell resources are larger. Any
triple near 25 / 50 / 75 gives the same numbers on these counts, so the choice of triple matters
little; the choice of fuel and the shape of the tiers matter. What follows:

- Tier 1 is "one connected copy": the requirement every `prereq_bonus` unit has today. It is not
  a contest by itself.
- Tier 3 is every copy on the map, or all but one. By AC 75 a civilization held tier 3 in at most
  8% of games for any fuel but Wine (22%).
- One copy more on the map moves every threshold (four copies: 1 / 2 / 3; five: 2 / 3 / 4).

**Proposed (review): a tier of rank k needs at least k copies.** The count for tier k is the
larger of k and the rounded-up percentage. It changes nothing on a map with 3 copies or more. With
2 copies the tiers are 1 and 2 (both copies), and tier 3 cannot be held in that game; without the
rule tiers 1 and 2 would both ask for one copy.

**Proposed (review), the shape of an entry:**

- **Tier 1 is the entry.** Its unit or building is what the tech is known for, and a civilization
  with one copy already plays differently with it.
- **Tier 2 is the prize**: the national wonder, and the hero where the entry has one (trained in
  the wonder's city). It is the tier that is fought over: two copies of four, or both of two.
- **Tier 3 adds no new art.** It raises a limit or adds a rule to what tiers 1 and 2 built. A
  hero drawn for a tier that 2% to 8% of games reach is art nobody sees. An entry with nothing
  worth a third tier stops at two (the decided rule is "up to three").

**Proposed (review), holding a tier:**

- **Tiers are set at the start of each player's turn** and hold for that turn. No tier changes in
  the middle of a turn.
- **Four hooks carry every tier**, so that nothing has to be switched on units already on the map:
  1. a train and construct check, "the tier is held", beside the tech;
  2. the tier's buildings are inactive while the tier is not held (as an obsolete building is);
  3. promotions are given at training, in the building's city (`free_promotion`), and stay;
  4. a value of the player that the tier sets when tiers are set and clears when it is lost: an
     addition to a unit class's limit, `raid_gold_modifier`, `foreign_trade_route_modifier`,
     `heal_change_enemy`, or a rule of this file's own (Silk's routes without open borders, the
     Bastions' muster and bombard floor, a commission without the civic). Sea range is a team's
     value: a tier that raises it raises it for the holder's team. A tier that is not a building
     is one of these.
- **A tier's hero returns only while its tier is held.** Heroes return to the capital 15 turns
  after they die (`crates/ffh-core/src/unit/fallen.rs`); this one waits until the tier is back.
  It is what makes the fuel matter after the hero is trained, without touching the decided rule
  on trained units.
- **A unit class's limit has no per-player addition today**, which hook 4 needs for a tier that
  raises a limit. Building classes have one (`extra_player_instances`).

The known degenerate line (guardrail 1): rent copies for the ten turns of a deal, build the
wonder, train the limit and the hero, let the deal lapse. The units stay (decided); the wonder
goes inactive; the hero does not come back. What it costs is the AI's price for the copy
(section 6).

### 2.6 What the player sees (**proposed (review)**)

- **The Armageddon track** shows a wave's two techs from the moment they are shown, with every
  tier's text.
- **Counts, never a bare percentage.** A tier reads `Tier 2: 2 of 4 Ivory (50%)`; the player's
  line reads `You: 1 of 4 (25%), tier 1`. The count of every civilization the player has met is
  listed for a shown fuel: denial and trade cannot be planned without it.
- **On the map** a shown fuel's plots are marked: whose, connected or not, unowned.
- **Before a tier is lost by the player's own act** (a deal, a cargo, a city handed to a vassal)
  the confirmation says so: `Ivory falls to 1 of 4. Tier 2 is lost.`
- **A tier that cannot be held in this game** (tier 3 on a 2-copy map) is not listed.
- **One keyword** for the shared rule (world share, tiers, what counts as a copy), drawn beside
  the tooltip (`data/json/keywords.jsonc`); a tech's own text holds only its fuel and its tiers
  (`CLAUDE.md`, "Rules text and tooltips").

## 3. Design principles and guardrails

Every candidate tech and tier effect is checked against these rules (1 to 8 established
2026-12-02):

1. **The maximally degenerate player test** (**decided**): ask how a maximally degenerate player
   would abuse a rule, and ask whether that play is overall okay for the game.
2. **Qualitative change over flat yields** (**decided**): a tier should change what the player
   builds, trains, settles, trades, or fights over, not add generic flat gold/hammers.
3. **No unit or Hero auras** (**decided**): do not put stack-wide or army-wide passive buffs on a
   unit or Champion, because auras scale quadratically with army size. Champions and Unique Units
   carry self-contained combat stats, patterns, targeting, and actions.
4. **No accidental friendly fire and no per-route toggles** (**decided**): passive trade/empire
   effects must not hurt legitimate allies or vassals, and must not force micro toggles to turn
   them off (e.g. rejected draining guard muster at foreign Caravan destinations).
5. **No build-finish / hurry-method bonuses** (**decided**): never grant a unit bonus for being
   gold-rushed or hurried, because optimal play becomes building to 99% and rushing the last turn.
6. **No repeatable Armageddon-counter drops or repeatable forced truces** (**decided**): the Elohim
   keep their unique exception on lowering the counter for now. (Sanctify, the Necrototem, Sphener,
   Valin and an evil civilization's death lowered it a little too until 2027-01-02: docs/COUNTER_SOURCES.md.)
7. **No ad-hoc exclusions** (**decided**): never patch an unbalanced interaction with a special-case
   asterisk (e.g. "except Hallowing of the Elohim"); redesign the underlying rule instead.
8. **Bare, calculated UI text** (`CLAUDE.md`, `docs/PLAY_DESIGN.md` §4.9): tooltips state exact
   thresholds as both percentage and live count (`3 of 8 Ivory (38%)`), with no lore fluff.

**Proposed (review)**, from checking the draft pool against the rules above, the game as built
and the measured games:

9. **Tier 1 carries the entry; tier 3 adds no new art** (2.5).
10. **No empire-wide buff to a class of units.** "All your melee units gain X" grows with the
    army as an aura does (the reason for 3) and is a flat bonus (2). A tier's unit effects belong
    to the tier's own units or are given at training in its building's city. The draft's Mithril
    Plate, Twincast for every caster, Winter-Strider for every recon unit, Gems tier 1 and Whale
    tier 2 fail this.
11. **A payoff needs its fuel for as long as it is used** (2.5, "holding a tier"). A one-time
    grant is rented, not held.
12. **Built on hooks that exist** (section 4.1), or the entry names the new rule it needs. A third
    of the draft's effects named mechanics the game does not have.
13. **Nothing the game already gives.** Not a unit that exists (the War Elephant), a card's
    effect (Stoicism is "no war weariness"), a city perk (half-price gold rush, drafting without a
    civic, colonies founded at size 2), or a second prize on a resource that already gates a strong
    line by its own tech (Mithril, Gunpowder).
14. **A fuel is fit when**: it has at least 2 copies on nearly every map, and 3 where the map
    allows; civilizations can know its techs by its wave (2.3); no building that any city can
    construct mints it; and holding it is a matter of position, not of size. Measured: a
    civilization's share of a fuel barely follows its share of the land (correlation -0.07 to
    0.33), so position it is; Fish and Cow are the exceptions in count and reach (section 8).
15. **Every entry names its counter**: what a rival does about the holder besides taking the
    fuel.

## 4. The candidate pool (**proposed**)

Twenty entries were drafted on 2026-12-02 with placeholder numbers. The review checked each
against sections 2 and 3, the game as built and the measured games (4.2). Fourteen are rewritten:
the six it proposes to build first (4.3), the two hell entries that were sound (4.4) and six more
(4.5). Six are cut for their fuel (4.6). The decided pool is ~20, so six places are open.

### 4.1 What a tier can be made of today

Read in the code and data on 2026-12-02 by the review's fact-checks; read again when building.

| Wanted | As built |
|---|---|
| A gate on a share of the world | none. Every resource requirement is "has it" and is checked when construction starts. Each distinct mana type unlocks one of the [sphere choices](PROMOTIONS.md) |
| A limited unit | `max_player_instances` on the unit class (soft: 500% past it), `hard_limit` to make it hard. Static data: no per-player raise |
| A hero | the Hero promotion; one per world today (`max_global_instances`); returns 15 turns after death; stands outside armies |
| A large unit | `large`: two cells side by side, two of a squad's 3 to 5 places. 29 units have it, the War Elephant among them (31 in `units.jsonc` since Hyborem and the Pit Beast became Large, 2026-12-08) |
| Battle actions and patterns | per row: STRIKE, CHARGE, SHOOT, BOMBARD, SPELL, HEAL, STAB; patterns TRAMPLE (the unit behind the target), SWEEP (the target's row), PIERCE (the target's lanes), VOLLEY and CLEAVE (the lanes beside). A unit acts by the row it stands in; a battle is one round of passes |
| Battle keys on a unit or promotion | `armor`, `armor_piercing`, `withdrawal_prob`, `pursuit` (in the code, used by no unit), `charge_anywhere` (a charge in forest and hills), `fear` and `immune_to_fear` (a morale roll before the battle), `battle_immune` (spells, charms, hexes), `battle_shield`, `target_preference` (by unit combat: the Assassin prefers adepts and disciples), `damage_type_resists`, `combat_heal_percent` (heal on a kill), `battle_summon` (into free cells at set-up, 2 a side), `UnitCreateFromCombat` (a unit from a kill, 2 a creator) |
| A building's effects | `guard_unit` (the city's guard type), `guard_muster_change`, `free_promotion` and `free_promotion_choices` for units trained in the city, `trade_routes`, `no_unhealthy_population`, `bombard_range` on a unit (the Siege Colossus card only) |
| Player-wide values | `upgrade_cost_modifier`, `war_weariness_modifier` and `no_war_weariness`, `distance_maintenance_modifier`, `raid_gold_modifier` (the take of raids), `foreign_trade_route_modifier`, `heal_change_enemy` (healing in enemy borders is 5; -5 is none), sea range (team-wide, raised by techs) |

No hook; each needs a new rule: a promotion given to every existing unit of a class; a raid take
that depends on the raiding unit (the take is per raid, split among the armies); land attrition in
enemy borders (attrition is naval only); a guard above the cap (clamped to the guard squad's
places: the owner's squad size, 3 to 5); a per-player soldier allowance (`SOLDIER_ALLOWANCE` is
one define, and 2% to 4% of AIs pass it by turn 200); healing under siege; healing by damage dealt; stripping charms on a hit;
"cannot be flanked"; sea range from one port; an attack by a unit in its own boats (a unit a
transport ship carries can attack, at the amphibious penalty that the `amphib` promotion removes;
`docs/NAVAL.md` 3.2); a bonus for attacking from a ship; sight around a Caravan's
destination; anything conditional on being at peace; an "overseas" city; a pattern limited to one
pass; "border stops" to ignore (one card building, the Wall of the Kings, makes the only one).

### 4.2 Review of the twenty drafts

All numbers are from the 64 Standard games of section 8. **Copies:** the median at the start and
the share of maps with fewer than 3. **Tier 1 held:** the share of games in which some civilization
held tier 1 by connected copies at AC 25 / 50 / 75, and in brackets by the plots it owned at AC 75.
**Tech known:** the share of civilizations knowing the fuel's tech at AC 25 / 50 / 75 (2.3 lists
both techs where a fuel has two).

| # | Fuel, tech (draft wave) | Copies | Tier 1 held | Tech known | The draft's tiers | Verdict |
|---|---|---|---|---|---|---|
| 1 | Ivory, Howdah Craft (1) | 3; 33% | 0 / 6 / 34 (88) | Hunting 3 / 13 / 32 | the War Elephant exists (Horseback Riding, no limit, no Ivory); "pre-battle volley" and "ignores fortification" have no hook | **first batch, wave 2**, rewritten |
| 2 | Wine, The Red Vintage (1) | 4; 0% | 50 / 72 / 78 (91) | Crafting 100 | tier 1 is the Stoicism card plus a flat culture multiplier; Bacchant for every city fails 10 | rewritten, wave 1 (4.5), but its tier 1 fails guardrails 2 and 13: needs a direction |
| 3 | Fish, Saltblood Charter (1) | 17; 0% | 0 / 0 / 0 (11) | Fishing, for the boats (not measured) | 5 of 17 for tier 1 and 80% of owned Fish has no boats; sea range per port and "+50% attack from ships" have no hooks | cut (4.6) |
| 4 | Fur, The Pelt Road (1) | 4; 2% | 0 / 3 / 22 (62) | Hunting 3 / 13 / 32 | tier 1 is the hero; Winter-Strider for all fails 10; raid take per unit and border stops: no hooks | **first batch, wave 2**, rewritten |
| 5 | Wheat, The Bread Levy (1) | 4; 5% | 30 / 62 / 73 (83) | Agriculture 68 / 94 / 98 | one of three grains that hell and cooling swap. Drafting is the DRAFT city perk, and with no civic "limits still apply" limits nothing; size-2 colonies are the SETTLERS perk; +1 guard cannot exist | cut (4.6) |
| 6 | Gold, Sovereign Mint (1) | 4; 0% | 44 / 61 / 89 (92) | Mining 93 / 98 / 100 | all three tiers are flat economy; the allowance has no hook and almost nobody reaches it; half-price rush stacks with a city perk and buys World Wonders. Minted a little (a palace, a wonder, mines, lairs) | rewritten, wave 1 (4.5) |
| 7 | Cow, The Great Drovers (1) | 9; 0% | 0 / 5 / 22 (80) | Animal Husbandry 11 / 19 / 32 | 3 of 9 for tier 1; becomes Nightmare and returns as Horse or Cow. Tier 1 is a flat training bonus; raid take per unit and road speed in enemy land: no hooks | cut (4.6) |
| 8 | Silk, The Loom of Coin (2) | 5; 0% | 0 / 25 / 39 (53) | Calendar 21 / 70 / 91 | the rush clause repeats a city perk; the allowance again | **first batch, wave 1**, rewritten |
| 9 | Gems, Prismatic Artifice (2) | 2; 53% | 19 / 39 / 56 (79) | Mining | tiers 1 and 2 are flat spell bonuses (10); "+25% battle spell damage" is read by no battle code | cut: 2 copies on a Standard map, 1 on a Small one, mostly none on Marches (4.6) |
| 10 | Incense, Rites of the Thurible (2) | 4; 0% | 0 / 0 / 11 (42) | Philosophy 0 / 0 / 15 | Great Prophet points repeat a city perk; the High Priest limit is hard (4) and static. Priests need Priesthood, known to 6% at AC 75 | **first batch, wave 3**, the approved direction kept |
| 11 | Marble, Titan Masonry (2) | 3; 0% | 2 / 2 / 20 (92) | Masonry 8 / 8 / 24 | tier 1 uses a real hook (`guard_unit`); Titans repeat the Cairn Golem card; +1 guard cannot exist | **first batch, wave 1**, rewritten |
| 12 | Whale, Leviathan Hunting (2) | 2; 61% | 0 / 0 / 5 (50) | Sailing, for the boats (not measured) | 92% of owned Whale has no boats; repeats the Leviathan Harpoons card; flat ship bonuses (10) | rewritten with two tiers, wave 2 (4.5); not dealt on a Small map (1 copy) |
| 13 | Reagents, The Alchemical Conclave (2) | 4; 0% | 0 / 8 / 17 (73) | Knowledge of the Ether 0 / 5 / 15 | the Spire repeats the Spire of the Archmagi card; Twincast in battle only doubles summons and needs the Hero promotion | **first batch, wave 3**, rewritten |
| 14 | Sugar, The Cane Barons (2) | 4; 6% | 5 / 25 / 43 (85) | Calendar | three unrelated ideas (occupation, pirates, trade); a building cannot stand in a city not yet captured; no "overseas" | rewritten, wave 2 (4.5) |
| 15 | Nightmare, The Pale Cavalcade (3) | 15 proto | none exists | Animal Husbandry | every hook exists | **ready for wave 3** when hell terrain exists (4.4) |
| 16 | Sheut Stone, The Soul-Kiln (3) | 3 proto | none exists | Necromancy 0 / 0 / 0 | healing by damage dealt has no hook; heal on a kill does | **ready for wave 3** when hell terrain exists (4.4) |
| 17 | Mithril, The Last Forging (3) | 3; 0% | 0 / 0 / 0 (95) | Mithril Working 0 / 0 / 0 | Mithril Plate fails 10 and sits beside Mithril Weapons; Mithril already gates a line (13) | cut (4.6) |
| 18 | Razorweed, The Briar Realm (3) | 9 proto | none exists | Calendar, for the Plantation | attrition and lost movement in borders: no hooks | rewritten (4.5); waits for hell terrain |
| 19 | Gunpowder, Black-Powder Ordnance (3) | 4; 0% | 0 / 0 / 0 (98) | Blasting Powder 0 / 0 / 0 | Culverins are the Cannon; the Arquebus, Cannon and Man-o-War already need Gunpowder (13) | cut (4.6) |
| 20 | Gulagarm, The Feast of Ash (3) | 7 proto | none exists | Calendar, for the Plantation | Blight is not cancelled by any flag; healing under siege: no hook | rewritten (4.5); waits for hell terrain |

The draft's waves ran from common food (wave 1) to late strategics and hell (wave 3). By the
measured research pace (2.3) they turn round: the fuels everyone can count early are the
luxuries behind Crafting, Mining, Calendar and Masonry, and the fuels behind Hunting, Philosophy
and Knowledge of the Ether are wave-3 fuels. Wave 3's own draft fuels do not exist (hell) or
cannot be reached (Mithril, Gunpowder).

### 4.3 The first batch, rewritten (**proposed (review)**)

Six entries, two a wave, each on the hooks of 4.1. Numbers are placeholders. Each keeps the
draft's fantasy. Two a wave is enough to deal every wave; a first build shows all six in every
game, with no variety yet. The entries of 4.5 are the next to build (section 7).

**Wave 1 (AC 25)**

1. **Marble, *Titan Masonry*** (the turtle; needs Masonry; the draft had it in wave 2)
   - **Tier 1:** building *Colossus Bastion*. The city's guards are **Marble Sentinels**
     (`guard_unit`: more health and defence, resist fire and poison, immune to fear).
   - **Tier 2:** national wonder *The Quarry of Kings*. Every Colossus Bastion musters its guards
     50% faster (`guard_muster_change`).
   - **Tier 3:** guards in a Bastion city share the soldiers' bombard floor
     (`SIEGE_BOMBARD_FLOOR_PERCENT`): a bombardment cannot take them below half health. This is
     the draft's tier 3 stated on the floor that exists; today a bombardment can kill guards
     (`docs/SIEGES.md`), so it is a change to that rule for these cities.
   - **Counter:** investment and starvation ignore guards' quality; an assault still wins on
     numbers.
   - **New rules:** a muster bonus for the holder's Bastion cities while tier 2 is held and the
     wonder stands; the floor for guards (tier 3).
   - **Why wave 1:** Masonry is cheap, and the rushes this answers come early. The draft's Marble
     Titans are dropped (the Cairn Golem card is the same unit) and the +1 guard cannot exist.

2. **Silk, *The Loom of Coin*** (a trade empire; needs Calendar; the draft had it in wave 2)
   - **Tier 1:** national wonder *The Silk Exchange*: +2 trade routes (`trade_routes`). Here the
     entry is the wonder: more routes is what the tech is for.
   - **Tier 2:** the holder's foreign routes need no open borders with a civilization it is at
     peace with.
   - **Tier 3:** the holder's foreign routes pay double (`foreign_trade_route_modifier`).
   - **Counter:** routes are raided and closed by war (`docs/TRADE.md`, section 4.3); a route
     without open borders is a route into land the holder's soldiers cannot enter.
   - **New rules:** the open-borders exemption (tier 2). Tier 3 sets a player value that exists.
   - **Note:** a Caravan carrying Silk as cargo lowers its owner's share (2.4, 2.6). A Spider Pen
     grants a Silk; each takes a captured Giant Spider, so it is a way to a copy and not a mint.
   - **Changed from the draft:** the half-price rush (a city perk, and the Gold Standard card)
     and the soldier allowance are dropped; sight around destinations needs a rule of its own and
     is left out.

**Wave 2 (AC 50)**

3. **Ivory, *Howdah Craft*** (shock cavalry; needs Hunting; the draft had it in wave 1)
   - **Tier 1:** national unit **Howdah Elephant** (limit 3), the War Elephant's upgrade. Large.
     Front row: CHARGE with the TRAMPLE pattern. Middle and rear rows: SHOOT, from the howdah.
   - **Tier 2:** national wonder *The Tusker Kraal*. Howdah Elephants trained in its city gain
     Fear. Its city trains the national hero *The White Behemoth* (Large, Fear,
     `armor_piercing`).
   - **Tier 3:** the Howdah Elephant limit is 6.
   - **Counter:** a Large unit takes two of a squad's places; Fear is a roll that drums and fear
     immunity cancel; a charge needs open ground.
   - **New rules:** none beyond section 2, if a promotion can be limited to one unit type (the
     Fear of tier 2 is for Howdah Elephants, not for every mounted unit trained in the city).
   - **Changed from the draft:** tier 1 no longer unlocks the War Elephant, which every
     civilization trains at Horseback Riding without Ivory.

4. **Fur, *The Pelt Road*** (fast raiding armies; needs Hunting; the draft had it in wave 1)
   - **Tier 1:** building *Trappers' Lodge*. Recon units trained in its city gain
     **Winter-Strider** (double movement in forest, tundra and snow). An army moves at its slowest
     member's speed, so the bonus pays only for an army of recon units: that army is the build.
   - **Tier 2:** national wonder *The White Lodge*. Recon units trained in its city gain Pursuit
     (their hits cannot be withdrawn from). Its city trains the national hero *The White Hunter*
     (recon; prefers adepts and disciples as targets).
   - **Tier 3:** the take of the holder's raids is doubled (`raid_gold_modifier`).
   - **Counter:** recon armies lose open battles; a raid is limited to two squads
     (`docs/RAIDS.md`).
   - **New rules:** none beyond section 2. (The draft's border stops and per-unit raid take are
     dropped.)

**Wave 3 (AC 75)**

5. **Incense, *Rites of the Thurible*** (priests; needs Philosophy and Calendar; the owner
   approved the direction, 2026-12-02; the draft had it in wave 2)
   - **Tier 1:** building *Thurible Cloister*. Menders and Priests trained in its city gain +3
     speed and one more HEAL action (their own are speed 3 and two HEAL actions in the middle and
     rear rows, `data/json/units.jsonc`).
   - **Tier 2:** national wonder *The Great Censer*. Cities with a Temple train Priests of any
     religion present in the city, whatever the state religion. Its city trains the national hero
     *The Hierophant* (a priest with a HEAL over its row and a holy strike).
   - **Tier 3:** Priests upgrade to High Priests without Theology, and the High Priest limit is 7
     (it is 4).
   - **Counter:** healers are the Assassin's preferred targets; priests of several religions cost
     the temples of several religions.
   - **New rules:** training a priest of a religion that is not the state religion (tier 2); the
     upgrade without the tech (tier 3). To check: that a promotion can carry speed and one more
     action (units of tier 4 and heroes get an action more by a rule, not by a promotion).
   - **Changed from the draft:** the Cloister is tier 1 and the Censer tier 2 (2.5); "Temples
     double Great Prophet points" is dropped (the Great Minds city perk). Incense is already what
     five High Priests require, so this entry deepens a line its holders are on.
   - **Why wave 3:** no civilization knew Philosophy at AC 50, and Priests need Priesthood, known
     to 6% at AC 75. Until a civilization has Priesthood the Cloister serves its Menders only.

6. **Reagents, *The Alchemical Conclave*** (battlefield alchemy; needs Knowledge of the Ether
   and Calendar; the draft had it in wave 2)
   - **Tier 1:** national unit **Alchemical Bomber** (limit 4). Middle row; its attack takes the
     SWEEP pattern (the target's whole row) in fire and poison.
   - **Tier 2:** national wonder *The Philosopher's Kiln*. Adepts and Mages trained in its city
     choose one free sphere promotion (`free_promotion_choices`).
   - **Tier 3:** the Alchemical Bomber limit is 8.
   - **Counter:** fire and poison resistance; a Bomber is a middle-row unit behind a front that
     can be broken.
   - **New rules:** none beyond section 2.
   - **Changed from the draft:** Twincast for every caster is dropped (10; in battle it only
     doubles summons and needs the Hero promotion). The free promotion is the wonder's city only,
     so that it does not repeat the Spire of the Archmagi card across the empire.

### 4.4 Ready for wave 3 when hell terrain exists (**proposed (review)**)

No game of the 64 had a hell-terrain plot at any wave, or by turn 300 (section 8.4). These two
are sound and wait for their fuel.

7. **Nightmare, *The Pale Cavalcade*** *(denominator: original Horse + Cow; needs Animal
   Husbandry)*
   - **Tier 1:** national unit **Dread Lancer** (limit 3): cavalry with Fear whose charge works in
     forest and hills (`charge_anywhere`).
   - **Tier 2:** national wonder *The Pale Stables*. Its city trains the national hero *The Herald
     of Hooves* (cavalry; Blitz, which is one more attack a turn; heals on a kill).
   - **Tier 3:** the Dread Lancer limit is 6.
   - **Counter:** fear immunity; cavalry in a city fight has no charge.
   - **New rules:** none beyond section 2.
   - **Changed from the draft:** the hero moves behind a wonder (2.5); "+1 movement" and "ignore
     border stops" are dropped. Nightmare already stands in for Horse on 12 units and gives the
     Nightmare promotion to mounted units trained beside it.

8. **Sheut Stone, *The Soul-Kiln*** *(denominator: original Marble; needs Necromancy, which no
   civilization knew at any wave)*
   - **Tier 1:** national unit **Sheut Reaver** (limit 3): an undead front-row unit dealing Death
     damage that heals on a kill (`combat_heal_percent`).
   - **Tier 2:** national wonder *The Black Obelisk*. Enemy units do not heal inside the holder's
     borders (`heal_change_enemy`). Its city trains the national hero *The Bone Sovereign* (Large,
     undead; a unit it kills rises as a Skeleton in a free cell, at most two a battle).
   - **Tier 3:** the Sheut Reaver limit is 6.
   - **Counter:** Holy damage (the Sheut Stone promotion already carries -10 Holy resistance);
     an attacker that does not need to heal.
   - **New rules:** none beyond section 2: `heal_change_enemy` is a value of the player that only
     resources feed today (Entropy mana, Razorweed), and tier 2 sets it (hook 4).
   - **Changed from the draft:** healing by damage dealt becomes healing on a kill.

Both are undead or fear cavalry for whoever holds the fuel, the Good civilizations included. Hell
terrain does not hold on Good land (8.4), so a Good civilization has these only by import.

### 4.5 The other drafts, rewritten (**proposed (review)**)

Six more, on the same rules and hooks, written after the first batch and checked against the
code where a line says how. Wine does not pass the guardrails as written and says so. Numbering
continues from 4.4.

**Wave 1 (AC 25)**

9. **Gold, *Sovereign Mint*** (the standing army; needs Mining)
   - **Tier 1:** national wonder *The Imperial Mint*. Its holder holds one commission without
     Military State, and one more than its cap with it. A commissioned army musters from every
     city's production, has its squads formed at each battle and its soldiers promoted by
     themselves (`docs/MUSTER.md`, sections 5 to 8): that is the content. It is also left out of
     the soldiers' upkeep curve, which few armies are large enough to feel (4.1).
   - **Tier 2:** unit upgrades cost half (`upgrade_cost_modifier`; one trait gives the same).
   - **Tier 3:** one more commission.
   - **Counter:** a commission is one army, and while it musters it takes up to 30% of every
     city's production.
   - **New rules:** a commission without the civic (tier 1). It ends when the tier is lost, as
     commissions end when the civic is left, and the harness's check that a commissioned army's
     owner has the civic becomes "the civic or the tier".
   - **Changed from the draft:** the soldier allowance (one define that almost no army passes)
     becomes a commission, which is the rule the upkeep curve already has. Gold from captures and
     raids (flat) and the half-price rush (a city perk; it buys World Wonders) are dropped.
   - **Note:** the Khazad palace grants a Gold, so on a 4-copy map the Khazad hold tier 1 from the
     start.

10. **Wine, *The Red Vintage*** (the bards' deck; needs Crafting)
    - **Tier 1:** national wonder *The Grand Cellars*: +3 great-person points a turn toward a
      Great Bard (`great_people_rate_change`). When this was written a Great Bard was dealt a card
      of the bards' suit at birth, so the tier was a steadier draw from that deck; no great person
      holds a card now.
    - **Tier 2:** units trained in the Cellars' city gain **Bacchant** (immune to fear, +1
      movement).
    - **Counter:** the Cellars stands in one city.
    - **New rules:** none beyond section 2.
    - **Changed from the draft:** "no war weariness" (the Stoicism card), culture while at peace
      (a multiplier, and nothing is conditional on peace), culture from kills (no hook) and
      Bacchant in every city (guardrail 10) are dropped.
    - **It does not pass as written.** Tier 1 is great-person points: a flat yield (guardrail 2),
      and of the kind this review took out of Incense because the Great Minds city perk doubles
      them (guardrail 13). It is the nearest thing to the draft's fantasy on hooks that exist,
      and the fuel is the pool's best (4.2), so the entry is kept in the file; it needs a
      direction from the owner before it is built (section 9, question 9).

**Wave 2 (AC 50)**

11. **Sugar, *The Cane Barons*** (raiders from the sea; needs Calendar)
    - **Tier 1:** national unit **Cane Corsair** (limit 4): infantry with Pursuit and no penalty
      when attacking from a transport ship (`amphib`; without it that attack is at -50%, and a
      unit crossing in its own boats cannot attack at all: `docs/NAVAL.md` 3.2).
    - **Tier 2:** national wonder *The Free Port*: +2 coastal trade routes
      (`coastal_trade_routes`). Corsairs trained in its city heal on a kill
      (`combat_heal_percent`, a promotion's key).
    - **Tier 3:** the Corsair limit is 8.
    - **Counter:** Corsairs come by transport, which a fleet sinks; a blockade closes the port.
    - **New rules:** none beyond section 2.
    - **Changed from the draft:** one idea in place of three. The Distillery (a building cannot
      stand in a city not yet captured, and +2 happiness is flat) and maintenance "overseas" (no
      such notion) are dropped. "Buccaneers" is already a promotion's name.

12. **Whale, *Leviathan Hunting*** (reach across the sea; needs Sailing, for the Whaling Boats)
    - **Tier 1:** national unit **Harpoon Dreadnought** (limit 2): a warship that bombards a
      coastal city from two plots away (`bombard_range`).
    - **Tier 2:** national wonder *The Oilworks*: +4 sea range for the holder's team (sea range
      is a team's value, `team_sea_range`; today only techs raise it).
    - **Counter:** a fleet in range; the Dreadnought is two ships.
    - **New rules:** none beyond section 2. To check: `bombard_range` is set today on one land
      unit only (the Siege Colossus card), and ships bombard from adjacent plots.
    - **Changed from the draft:** the Whaler Frigates (the Leviathan Harpoons card) and the flat
      ship bonuses (guardrail 10) are dropped; the Dreadnought moves from tier 3 to tier 1.
    - **The fuel:** 2 copies on a Standard map, so two tiers; 3 on Marches, where sea range is
      what reaches the far shores; 1 on a Small map, where it is not dealt. The AIs had boats on
      8% of the Whales they owned. It is kept where Gems is cut because every Standard and
      Marches map has at least 2 Whales, and most Marches maps have no Gems.

**Wave 3 (AC 75), when hell terrain exists**

13. **Razorweed, *The Briar Realm*** *(denominator: original Cotton + Silk; needs Calendar)*
    - **Tier 1:** national unit **Briar Stalker** (limit 4): recon with a poison attack. A unit
      that deals poison damage in a battle leaves the survivors it hurt Poisoned, against their
      poison resistance (`engagement/apply.rs`); the promotion lasts after the battle and slows
      healing.
    - **Tier 2:** national wonder *The Thorn Court*. Its city trains the national hero *The
      Thorn-Warden* (Large; a caster whose summoning spell puts Briar blockers into free cells of
      its side at set-up, two a side at most, as the battle summons of Summon Elementals do).
    - **Tier 3:** the Briar Stalker limit is 8.
    - **Counter:** poison resistance and healers; blockers fall to a row attack.
    - **New rules:** none beyond section 2. New content beyond the hero: its summoning spell and
      the Briar unit (a `battle_summon` unit). No unit fills cells at set-up without a spell.
    - **Changed from the draft:** the Thornworks (attrition and lost movement in borders: no
      hooks) is dropped. "No healing for 3 turns" becomes the lasting poison that exists.

14. **Gulagarm, *The Feast of Ash*** *(denominator: original Banana + Sugar; needs Calendar)*
    - **Tier 1:** building *Ash-Smokehouse*: the city has no unhealthiness from its population
      (`no_unhealthy_population`).
    - **Tier 2:** national wonder *The Ashen Table*. Its city trains the national hero *The Gorged
      Fiend* (Large; heals fully on a kill, `combat_heal_percent` on its promotion).
    - **Counter:** a city without that unhealthiness is one large city to besiege and starve; the
      Fiend heals only when it kills.
    - **New rules:** none beyond section 2.
    - **Changed from the draft:** Blight (no flag cancels it) and healing under siege (no hook)
      are dropped; the Ash-Berzerkers (the Berserker exists) are dropped; "regenerates to full
      each turn" becomes healing on a kill.

### 4.6 Cut (**proposed (review)**)

For the fuel in every case; a rewrite of the tiers would not help.

- **Fish.** 17 copies, so tier 1 asks for 5; the AIs had boats on a fifth of what they owned; Sea
  Recedes removes it.
- **Wheat.** One of three grains that hell terrain and its cooling exchange at random; on the
  default map 94% of maps have fewer than 3.
- **Cow.** 9 copies, so tier 1 asks for 3; it becomes Nightmare and comes back as Horse or Cow.
- **Mithril, Gunpowder.** Each is already the prize of its own late tech (guardrail 13), at the
  end of a chain of 15,000 to 17,000 beakers that no civilization had finished in any game.
- **Gems.** 2 copies on a Standard map, 1 on a Small one, none on most Marches maps. Its flat
  tiers could only be rebuilt as units that cards already give (the Shieldbearer, the Abjurer).
  The Shard Archon (Large, immune to battle spells, casting from the front row) is a sound hero
  without an entry.

Not drafted and fit as fuel by count (4 copies on a Standard map): Dye, Cotton.

## 5. Considered and dropped

- **BtS Corporations / Executives:** rejected: executive spam is pure late-game micromanagement,
  and linear `cities × resources` yield scaling rewards wide snowballs rather than distinct
  strategies. Native Wonders, Champions, Buildings, and Unique Units carry the concept directly.
- **World Wonders as the sole payoff:** rejected: losing a wonder race wastes the research detour
  and immediately kills competition for the fuel resource. National-Wonder-style payoffs keep the
  fuel contested all game.
- **1-to-1 linear scaling / plain `bonus_affinity`:** rejected in favor of aggressive discrete
  world-share thresholds.
- **Resource families and terrain/feature fuels:** rejected: no existing family abstraction, and
  terrain/feature counts are not intuitively tracked in the UI.
- **Excluding trade/Caravan imports from the numerator:** rejected: trading to reach thresholds is
  intended gameplay; the right fix for AI giveaway trades is scaling `ffh-ai`'s valuation of
  resources tied to revealed techs (`crates/ffh-ai/src/diplomacy.rs`, `trade::bonus_trade_denial`).
- **Forcing AC resource eruptions / special fixes for sparse Hell resources at AC 75:** rejected:
  if a dealt tech's fuel is hard to assemble in a given game, we leave it as part of the game's
  variance and use original proto-hell counts for thresholding.
- **Unit/Hero auras** (e.g. army-wide defence, army-wide upkeep exemption, squad-wide Blitz):
  rejected: auras scale quadratically with army size and invite stack-shuffling cheese.
- **Passive foreign-Caravan debuffs** (draining guard muster at destination cities): rejected:
  hurts allies/vassals or forces per-route toggles.
- **Gold-rush finish bonuses** (+4 XP on gold-rushed units): rejected: optimal play becomes
  1-gold-rushing every unit at 99% production.
- **Free unit upgrades** (Gold 75% first draft): rejected: spamming cheap Warriors and upgrading to
  tier-4 units for zero gold breaks production curves.
- **Repeatable AC drops / forced truces, and ad-hoc civ exclusions** (Incense first draft):
  rejected: the Elohim keep their AC-lowering niche without special-case exceptions elsewhere.
- **Hex-cleansing on Priest heals** (Incense second draft): too niche/late in one-round battles and
  overlaps the `Abjurer` card (`docs/CARDS.md`).

**Weighed in the review and not proposed:**

- **Another triple** (20 / 40 / 60, 33 / 66): on 2 to 5 copies it gives the same counts.
- **The copies on the map now as the denominator:** destroying a rival's copies (Tidecall, a
  crater) would then raise the destroyer's own share. The start count stands.
- **Leaving building-granted copies out of the numerator:** a player would see two counts of one
  resource. A fuel that any city's building can mint is not chosen instead (guardrail 14).
- **Plain counts (1 / 2 / 3) in place of percentages:** the same on today's maps; the percentage
  is what scales to a larger one.
- **A hidden adjustment for the civilization that has to pivot**, as rolled perks have: these techs
  are public and shared, so nothing can be bundled per player. The pivot's help is the unclaimed
  land (section 8.3) and the fifteen turns of 2.2.
- **A secret tech that needs none of its fuel's techs** (the draft's "zero prerequisites"): the
  share would still be 0 without them, so the tech would be a trap for whoever researched it
  first.

## 6. Engine, AI, and related notes

- **Engine (`ffh-core` / `ffh-data`):**
  - Record the map-start count of every resource in `Game` once the starts are normalized (saved;
    a format bump), for the denominators.
  - A track of three places beside `Doom` (`deck/doom.rs`), dealt on the first turn, shown at
    `REVEAL_AHEAD`, with the deal check of 2.2 in the place of `DoomCard::valid`.
  - A hidden tech is refused in `player_ever_research_refusal`
    (`crates/ffh-core/src/player/economy.rs`) until its wave is researchable, and filtered from the
    tech tree until it is shown. `TECH_NEVER` and `disable` are not the mechanism: they refuse for
    ever.
  - A player's tier per shown tech, set at the start of its turn (2.5), saved.
  - The four hooks of 2.5 (the train and construct check; a tier's building inactive below its
    tier; promotions at training; the player values a tier sets), and the hero's wait.
  - The tech files in the cards' format (`data/json/cards/` or a folder beside it).
- **AI (`ffh-ai`).** In the 64 games the AIs had connected little of any fuel when its wave came,
  most often for want of the fuel's tech (section 8.3). A human would hold tiers against nobody.
  The contest of section 1 needs these, and they are part of the build, not a follow-up:
  - research a shown fuel's techs, and then the secret tech, when it owns plots of the fuel or
    can settle them;
  - improve and connect a shown fuel before other resources, and value a city site by the shown
    fuel in its reach;
  - never send a fuel copy as Caravan cargo or in a deal when that loses a tier it holds;
  - price a copy at what the tier it completes is worth to the buyer, and at what the tier it
    breaks costs the seller (the AI prices what it gives and refuses only where a player would:
    the owner's decision of 2026-11-24, `docs/AI_LOG.md`). Today the
    price knows neither (`crates/ffh-ai/src/trade.rs`);
  - train a tier's units and heroes, and build its wonder: each new unit needs its AI use, which
    is the larger cost of an entry than its rule;
  - the expansion-drive civilizations count a rival's fuel plots among the reasons to take a
    city.
- **Related standalone rule raised in the same discussion (2026-12-02, **decided**):**
  - **Squad swap/transfer movement lock (`crates/ffh-core/src/army/squad.rs`):** once a unit has
    moved or attacked in a turn, it is not eligible to be swapped or transferred between squads;
    performing a swap or transfer sets the involved squads' remaining movement to 0 for that turn
    (tracked separately in `TODO.md`).

## 7. Order of work (**proposed (review)**)

1. **The system and the six entries of 4.3**: sections 2 and 6. Six new units and heroes, six
   wonders, three buildings.
2. **Measure** with the probe of section 8, run again with the system in: how many civilizations
   hold each tier, how many are one copy short when a tech is shown, and what the holders did in
   the fifty turns after (the test of section 1).
3. **Widen waves 1 and 2** with the entries of 4.5: Gold (wave 1), Sugar and Whale (wave 2),
   and Wine (wave 1) once it has a direction.
4. **The hell entries** (Nightmare, Sheut Stone, Razorweed, Gulagarm) with the Armageddon ending
   (`docs/ARMAGEDDON_ENDING.md`). Status 2026-12-10: built (2026-12-06), Hyborem's rise comes at 25
   (since 2026-12-24; 75 before): the Infernals arrive on unowned land with his host,
   two Settlers among it (`armageddon_summon_hyborem`, `crates/ffh-core/src/armageddon.rs`), and
   Infernal-owned land turns hellish (`cf_do_hell_terrain`). Until Infernal land is on the map,
   the hell fuels do not exist (section 8.4).
5. **Fill the six open places** of the decided ~20 (4.6 names two fuels nobody drafted).

## 8. Measured (2026-12-02)

A throwaway probe in `ffh stats` (not in the repository): 64 AI games, seeds 1 to 64, the Fractal
map, Standard size, six civilizations, 300 turns, the settings of `ai_metrics.py`. It recorded
every resource's plots at the start and, on the first turn the counter reached 25, 50 and 75, each
civilization's `player_get_num_available_bonuses`, the plots it owned and why each did or did not
count, its techs and its research. These are AI games: a human connects more than an AI does. They
are not what was then the new-game screen's default (Small, four civilizations); 8.6 has that map's counts.

### 8.1 Copies on the map at the start

| Resource | Median | Range | Maps with fewer than 3 |
|---|---|---|---|
| Ivory | 3 | 2 to 4 | 33% |
| Wine | 4 | 3 to 5 | 0% |
| Fish | 17 | 11 to 23 | 0% |
| Fur | 4 | 1 to 5 | 2% |
| Wheat | 4 | 2 to 5 | 5% |
| Gold | 4 | 3 to 5 | 0% |
| Cow | 9 | 6 to 14 | 0% |
| Silk | 5 | 3 to 9 | 0% |
| Gems | 2 | 0 to 3 | 53% |
| Incense | 4 | 4 to 5 | 0% |
| Marble | 3 | 3 to 5 | 0% |
| Whale | 2 | 2 to 3 | 61% |
| Reagents | 4 | 4 to 5 | 0% |
| Sugar | 4 | 0 to 5 | 6% |
| Mithril | 3 | 3 | 0% |
| Gunpowder | 4 | 4 | 0% |
| Horse + Cow (Nightmare) | 15 | 12 to 20 | 0% |
| Cotton + Silk (Razorweed) | 9 | 6 to 12 | 0% |
| Banana + Sugar (Gulagarm) | 7 | 1 to 10 | 6% |
| Dye, Cotton, Iron | 4 | 1 to 5 | 0% to 2% |
| Copper, Horse | 6 | 6 to 7 | 0% |
| Pearl | 16 | 9 to 23 | 0% |

### 8.2 Who held a tier

The share of the 64 games in which some civilization held tier 1 / tier 2 / tier 3 by connected
copies; the last column the same by the plots it owned at AC 75, connected or not. The tiers here
are the percentages alone, without "a tier of rank k needs k copies" (2.5): on the maps with 2
copies of Gems or Whale, one copy counts as tier 2 in this table.

| Fuel | At AC 25 | At AC 50 | At AC 75 | By owned plots, AC 75 |
|---|---|---|---|---|
| Gold | 44 / 5 / 0 | 61 / 14 / 2 | 89 / 23 / 8 | 92 / 50 / 6 |
| Wine | 50 / 23 / 11 | 72 / 38 / 17 | 78 / 47 / 22 | 91 / 70 / 36 |
| Wheat | 30 / 2 / 0 | 62 / 9 / 0 | 73 / 22 / 2 | 83 / 31 / 5 |
| Gems | 19 / 13 / 2 | 39 / 21 / 6 | 56 / 32 / 6 | 79 / 66 / 24 |
| Sugar | 5 / 2 / 2 | 25 / 8 / 2 | 43 / 20 / 5 | 85 / 62 / 26 |
| Silk | 0 / 0 / 0 | 25 / 6 / 2 | 39 / 8 / 2 | 53 / 22 / 8 |
| Ivory | 0 / 0 / 0 | 6 / 0 / 0 | 34 / 12 / 2 | 88 / 52 / 8 |
| Fur | 0 / 0 / 0 | 3 / 2 / 0 | 22 / 5 / 2 | 62 / 47 / 25 |
| Cow | 0 / 0 / 0 | 5 / 0 / 0 | 22 / 2 / 0 | 80 / 16 / 2 |
| Marble | 2 / 0 / 0 | 2 / 0 / 0 | 20 / 0 / 0 | 92 / 16 / 2 |
| Reagents | 0 / 0 / 0 | 8 / 2 / 0 | 17 / 0 / 0 | 73 / 12 / 0 |
| Incense | 0 / 0 / 0 | 0 / 0 / 0 | 11 / 0 / 0 | 42 / 5 / 0 |
| Whale | 0 / 0 / 0 | 0 / 0 / 0 | 5 / 3 / 0 | 50 / 30 / 3 |
| Fish | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 11 / 0 / 0 |
| Mithril | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 95 / 12 / 0 |
| Gunpowder | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 98 / 23 / 0 |
| Nightmare, Sheut Stone, Razorweed, Gulagarm | none on the map | none | none | none |

- **Few hold a tier, and few are one copy short.** On average under one civilization held tier 1
  of a fuel at any wave; the exceptions are all at AC 75 (Gold 2.1, Wheat 1.3, Wine 1.2). The
  civilizations that held a copy and were one copy short of their next tier were as few (Gold at
  AC 75: 2.5; Wheat 1.6; Wine 1.3; under one for every other fuel and wave).
- **A share is position, not size.** The correlation between a civilization's share of a fuel and
  its share of the owned land was between -0.07 and 0.33 for every fuel and wave. The largest
  landholder was the largest holder of a fuel in 13% to 48% of games (chance, with six, is about
  a fifth).
- **Half the supply in one hand is common by ownership**: at AC 75 one civilization owned the
  plots for tier 2 in 47% to 70% of games for Wine, Gems, Sugar, Ivory, Gold and Fur.

### 8.3 Where the fuel is, and why it does not count

**Most of it is in nobody's land when its tech would be shown.** The share of a fuel's plots that
no civilization owns, at AC 25 / 50 / 75:

| Fuel | Unowned | Fuel | Unowned |
|---|---|---|---|
| Wine | 54 / 29 / 15% | Gold | 73 / 51 / 27% |
| Cow | 67 / 36 / 22% | Wheat | 73 / 43 / 26% |
| Silk | 68 / 62 / 52% | Ivory | 74 / 43 / 23% |
| Marble | 75 / 47 / 31% | Reagents | 76 / 50 / 33% |
| Sugar | 78 / 41 / 22% | Gems | 80 / 55 / 33% |
| Incense | 84 / 77 / 64% | Fur | 92 / 78 / 49% |
| Fish | 94 / 82 / 65% | Whale | 95 / 89 / 74% |

The median civilization has 2 cities at AC 25, 4 at AC 50 and 5 at AC 75.

**What is owned mostly does not count.** Every owned plot of each fuel at AC 75, over the 64
games, by the first thing that stops it:

| Fuel | Owned plots | Owner lacks the tech | No improvement | Counted |
|---|---|---|---|---|
| Wine | 193 | 0% | 16% | 81% |
| Wheat | 153 | 1% | 17% | 77% |
| Gold | 172 | 0% | 26% | 73% |
| Silk | 122 | 6% | 24% | 69% |
| Gems | 106 | 0% | 41% | 58% |
| Sugar | 158 | 10% | 47% | 39% |
| Ivory | 115 | 62% | 10% | 28% |
| Cow | 408 | 60% | 11% | 27% |
| Fur | 119 | 64% | 11% | 21% |
| Fish | 344 | 0% | 80% | 20% |
| Reagents | 175 | 81% | 2% | 17% |
| Incense | 74 | 82% | 4% | 14% |
| Marble | 129 | 71% | 15% | 13% |
| Whale | 39 | 0% | 92% | 8% |
| Mithril | 109 | 100% | | 0% |
| Gunpowder | 163 | 100% | | 0% |

An improved plot that does not reach the capital is 5% at most. At AC 25 the counted share is
10% or less for every fuel but Wine (62%), Gems (45%), Wheat (42%) and Gold (41%).

### 8.4 Hell terrain

No game had a plot with a hell counter at AC 25, 50 or 75, or on turn 300: no Nightmare, Sheut
Stone, Razorweed, Gulagarm or Toad existed on any map at any time, though the counter reached 100
in every game (median turn 273). Hell terrain spreads only from plots already hellish
(`cf_do_hell_terrain`). What makes the first ones is Infernal-owned land (+100 a turn) and
one result of the Wonder spell (the entropy-node flare was a random event, and those are gone:
docs/PORTING.md, "No random events"). No Infernal player was in any game:
the Infernals come only to the founder of the Infernal Pact (`Game::infernals_arrive`), and the
deck's Infernal Gate card founds the Court of Mammon, a civilization of its own whose land does
not turn. (Status 2026-12-10, after these games: the Scorched Host card replaced the Infernal Gate
on 2026-12-08, and since 2026-12-06 the Infernals arrive in every game (at AC 25
since 2026-12-24); section 7, item 4. Not measured here.)

The spread also keeps hell off Good land at any counter (it reaches Ashen Veil land always, Evil
land from 50, Neutral land from 75, unowned land above 25), and a hell plot in the hands of an
owner it does not spread to cools and reverts. Four of the draft's six wave-3 fuels were hell
forms: in 6 of the 15 possible deals both wave-3 techs would be ones a Good civilization cannot
fuel at home.

### 8.5 The game and its research at each wave

| Wave | Turn (10th percentile, median, 90th) | Civilizations alive (six at the start) | Leader's score share (median, 90th percentile) |
|---|---|---|---|
| AC 25 | 74, 77, 77 | 6 | 20.9%, 23.9% |
| AC 50 | 141, 148, 150 | 6 | 22.4%, 28.8% |
| AC 75 | 196, 215, 220 | 7 | 27.9%, 39.7% |

Every game reached every wave, and none had ended by turn 300 (35 civilizations were eliminated,
in 32 games). The seventh civilization at AC 75 is one born in the game (a deck card's, a
puppet). No wave comes after the game is decided.

| Wave | Research a turn (10th percentile, median, 90th) | Techs known (10th percentile, median, 90th) |
|---|---|---|
| AC 25 | 9, 14, 24 | 4, 5, 7 |
| AC 50 | 4, 18.5, 50 | 6, 9, 13 |
| AC 75 | 10, 48.5, 203 | 8, 14, 25 |

A tech costs 1.3 times its base cost at Standard size and Normal speed.

The share of civilizations knowing each fuel's tech at AC 25 / 50 / 75: Crafting 100 / 100 / 100%,
Mining 93 / 98 / 100%, Agriculture 68 / 94 / 98%, Calendar 21 / 70 / 91%, Animal Husbandry 11 /
19 / 32%, Masonry 8 / 8 / 24%, Hunting 3 / 13 / 32%, Knowledge of the Ether 0 / 5 / 15%,
Philosophy 0 / 0 / 15%, Priesthood 0 / 0 / 6%, and Necromancy, Mithril Working, Blasting Powder
and Theology 0% at every wave.

### 8.6 Other map settings

Counts at the start over 64 maps each: the median, and the share of maps with fewer than 2 / fewer
than 3.

| Fuel | Fractal, Small, 4 civilizations (the new-game default until 2026-12-05) | Marches, Standard, 6 (its default since, with 6 opponents) |
|---|---|---|
| Ivory | 2; 19% / 77% | 4; 0% / 5% |
| Wine | 2; 0% / 58% | 4; 0% / 0% |
| Fur | 2; 0% / 55% | 4; 0% / 0% |
| Wheat | 2; 23% / 94% | 9; 0% / 0% |
| Gold | 2; 0% / 53% | 4; 0% / 0% |
| Silk | 3; 0% / 33% | 2; 44% / 61% |
| Gems | 1; 100% / 100% | 0; 78% / 89% |
| Incense | 3; 0% / 0% | 1; 53% / 88% |
| Marble | 2; 0% / 84% | 3; 0% / 0% |
| Whale | 1; 100% / 100% | 3; 0% / 33% |
| Reagents | 3; 0% / 0% | 4; 0% / 0% |
| Sugar | 2; 9% / 52% | 0; 81% / 89% |
| Mithril | 2; 0% / 100% | 3; 0% / 0% |
| Gunpowder | 3; 0% / 0% | 4; 0% / 0% |
| Dye | 3; 2% / 41% | 3; 39% / 48% |
| Cotton | 2; 0% / 53% | 4; 0% / 0% |
| Cow | 5 | 18 |
| Fish | 13 | 16 |

- **On the Small Fractal map, then the default, most fuels have 2 copies**, which is why the deal
  check is 2 and a tier of rank k needs k copies (2.2, 2.5). Tier 2 is then both copies on the map.
- **On Marches the far-shore resources are the scarcest.** Gems, Incense and Silk are placed on
  far shores only (`far_shore`), one or two of each a map, and Sugar is mostly absent. Of the
  first batch Incense is dealt on under half of Marches maps and Silk on a little over half.

## 9. Open questions for the owner

In the order the review would ask them. Each has the review's recommendation; none is decided.

1. **The thresholds are 1 / 2 / 3 copies** on a Standard map and 1 / 2 on the default Small one
   (2.5), not the 2 / 3 / 5 or 3 / 6 / 9 of the draft's examples. *Recommended:* keep 25 / 50 /
   75, add "a tier of rank k needs k copies", lower the deal check to 2, and shape the entries to
   it: tier 1 the entry, tier 2 the prize, tier 3 no new art. The alternative is more copies of
   the fuels on the map, which is a map-generation change.
2. **The waves by research pace** (2.3, 4.2). The draft's wave-1 fuels behind Hunting and its
   wave-2 fuels behind Philosophy and Knowledge of the Ether come too early for the techs
   civilizations have. *Recommended:* the waves of 4.3. This moves Incense, whose direction the
   owner approved, from wave 2 to wave 3. On the Marches map Incense has a median of one copy, on
   a far shore, and fails even the lowered deal check on 53% of maps (8.6): there the entry is
   seen in under half of the games that draw it.
3. **Wave 3's draft fuels cannot be used today.** Four are hell forms that existed in no game to
   turn 300; Mithril and Gunpowder need techs no civilization had. *Recommended:* wave 3 deals
   Incense and Reagents now; the hell entries join it when a rule puts Infernal land in every
   game, as Hyborem's rise would if he arrives with land (section 7: built since, at 25);
   Mithril and Gunpowder are cut.
4. **Is a windfall acceptable?** For some fuels one civilization already owns the plots for
   tier 2 when the tech comes, in a third of games or more (Wine at AC 25: 38%; Ivory at AC 50:
   36%; Sugar at AC 50: 49%), and pays only the research. The others' answer is to
   take the plots. Rolled perks answer the same lottery with a hidden adjustment; a public tech
   cannot (section 5). *Recommended:* accept it: it is the map mattering, and tier 3 is what even
   that civilization has to fight for.
5. **The AI work is part of the build** (section 6). Without it the contest of section 1 does not
   exist against AIs. *Recommended:* yes.
6. **Rented tiers** (2.5): a tier's hero returns only while its tier is held, and a tech's units
   have hard limits. *Recommended:* both.
7. **Shown 5 below the threshold** (2.2; the draft's question 2). *Recommended:* yes, the deck's
   rule and the deck's early sight.
8. **Prerequisites and cost** (2.3; the draft's question 1). *Recommended:* the fuel's own techs
   and no others; about 150 / 250 / 400.
9. **The pool** (the draft's question 4): the first batch of 4.3, then the entries of 4.5;
   Fish, Wheat, Cow, Mithril, Gunpowder and Gems cut (4.6), which leaves six places of the ~20
   open. *Recommended:* as listed. **Wine needs a direction**: its fuel is the pool's best and
   wave 1 wants it, but the only tier 1 the existing hooks gave is great-person points, which
   fails guardrails 2 and 13 (4.5). What should holding the world's Wine let a civilization do?
10. **Overlap with rolled perks** (section 1): overseas maintenance, double culture, dual-cast and
    supercharged cavalry are on the perks' candidate list and were in this draft. Which system
    gets each, if perks are delivered again?
11. **National wonders per city.** Asked on the belief that a city holds two at most. There is no
    limit (2.1), so nothing is to be decided unless a limit is wanted for every national wonder.
12. **Emergent unique improvements at AC thresholds** (the draft's question 5): raised in the same
    discussion as a companion idea. *Recommended:* a brief of its own; this file has enough to
    carry.
