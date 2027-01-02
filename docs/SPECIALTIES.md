# City perks: a permanent buff drawn at culture level 3

**Status: built** (2026-11-15). The owner chooses one of **three random options**.
Replaced the building tiers (the tiers themselves were removed on 2026-12-10). The current pool has 16 entries; the implemented rules are in section 2.

## 0. The idea

When a city reaches culture level 3, it offers three random permanent buffs. Its owner chooses one: its **perk**.
A perk is one specific rule that pushes the city toward a function:

- Melee units trained here get +3 XP.
- Wonders are built here at 1.5x speed.
- Friendly units move at double speed in this city's cultural radius.

Every city draws, the capital included. This is part of the rules in every game. There is no game
option.

## 1. Principles

These decide whether a buff belongs in the pool and how the draw works. A new entry is checked
against them before it is added.

1. **A perk changes what the owner does.** The test for every entry: the owner builds or
   does something different in this city because of it. A buff that only makes the city better
   at everything, or that pays out whatever the owner does, fails. Two kinds pass:
   - it changes what the city builds (wonders, one unit class, settlers);
   - it changes how the city is used (where armies stage, where specialists are run).
2. **One specific rule, not a multiplier on a category.** A perk reads as a single sentence
   with its numbers in it. It is not a tier, a rarity, a category bonus or a choice among
   charters. The owner's examples set the register (section 3).
3. **One per city.** A city's identity is one line a player can remember: "the wonder city",
   "where the archers come from". This is why building tiers were the wrong direction (the
   owner's reasons, 2026-11-15):
   - Tiers gave each city about 45 independent rolls. They average out, so every city ends up
     with much the same mix and none has a character.
   - The decision they create is sorting a table (build the good tiers first, skip the bad
     ones), the same exercise in every city.
   - Nobody remembers 45 tiers per city, so the city screen has to be reopened to know what a
     city is good at.
   - Tiers work strangely with city automation: a city that chooses its own builds has a
     different table to sort in every city.
4. **Only buffs.** No perk has a price, and none makes the city worse at anything. A random
   penalty reads as punishment, which is what Lesser buildings did.
5. **Different cities, different city perks.** Draws are without replacement within an empire.
   A second city with the same perk adds much less than the first, and distinct cities are
   the point.
6. **A perk is never blank.** Three ways an entry can be blank, and the rule for each:
   - *The site lacks what it acts on.* An entry that needs a coast is drawn only by a coastal
     city.
   - *A civic grants the same thing.* An entry that grants access to an action a civic also
     grants adds something on top, so it still matters once the civic is adopted.
   - *The city cannot train the unit class.* The class is rolled from what the city can train
     when it draws.
7. **Passive value is not a perk.** A buff whose value comes from where the city sits
   (defense on a border city, maintenance on a distant one), or that is shared by the whole
   empire does not shape the city. Typed mana is an explicit owner-requested exception.
8. **No bonuses on the city's tiles** (the owner's decision, 2026-11-15). The tiles a city has
   are what they are, so "+1 food on farms" is a flat food bonus with noise on top: its size
   varies with the site and the owner does nothing differently. The same holds for any yield
   added to plots of a kind.
9. **Culture is the gate, on purpose.** The draw comes at a culture level, so it comes after the
   city has a few buildings and borders, and a city that invests in culture specialises sooner.
10. **Text is bare** (CLAUDE.md, "Rules text and tooltips"): the rule and its numbers, no flavor.

## 2. Rules

- At Developing (culture level index 3: 100 culture at Normal speed, 50 at Quick, the default), a
  city offers three distinct, uniformly drawn eligible entries. The capital participates. Outposts
  do not. An Organized leader's cities choose one level earlier, at Fledgling (level 2: 10 culture at
  Normal, 5 at Quick; `Game::player_perk_culture_level`, the trait's `city_perk_level_change`).
- The player picks one permanent effect. The turn cannot end until all perk choices are
  answered, even with a forced end turn. “Later” sets the dialog aside without discarding it.
- Offers, their rolled unit classes and the selection are saved; loading or querying cannot
  reroll them. The city screen shows the trigger before it is reached and the effect afterward;
  the cities list also shows the chosen effect. Options are revealed at the trigger.
- A chosen entry is excluded from that owner's other offers. If another city chooses an entry
  already offered elsewhere, the conflicting offer is refreshed immediately. Unchosen options
  do not reserve entries. With fewer than three unused eligible entries, all remaining unused
  entries appear and repeats fill the offer. Each offer still has three distinct entries.
- The unit-class XP effect is one pool entry; its class is drawn from trainable unit combats
  when offered and saved with the offer. The naval entry requires a coast, the religions entry a
  religion in the city, the settlers entry land left to settle (`Game::player_has_city_site`: a
  revealed plot the player can found on with 8 unowned land tiles that yield food in reach), the
  population rush entry an owner that can run Slavery now or later (not a good one), and
  the mana entry a typed mana the player has none of. The food
  and double growth entries are not offered to a player that ignores food (Fallow), whose cities
  never grow by food. The mana entry rolls one typed mana source when offered; its type is shown before selection and saved with it.
- Captured cities keep their chosen perk; it counts against the new owner's offers.
  Captures may create duplicates already held. Pending offers transfer and refresh as needed.
- Units retain their training effects after leaving the city and through upgrades. Settler
  growth and naval movement are tracked on the trained unit.
- The draft perk grants one extra draft per 10 turns at Normal speed (7 at Quick, scaled as unit
  costs are; the first at once), leaving at least 3 population (normal city eligibility still applies), with no unhappiness. Civic drafts remain available between these
  extra drafts, using the civic's normal cost and unhappiness. At most one draft per city/turn.
- Gold rushing requires no civic and costs half; ritual restrictions still apply. Population
  rushing needs Slavery, and the perk adds 30 production per citizen to the rules' 45 (Normal speed;
  until 2027-01-02 it needed no civic and caused no unhappiness). Existing population limits still apply.
- Full healing (Sanctuary: `Friendly units in this city heal fully each turn.`) is blocked by an
  invested city's Hunger (docs/SIEGES.md) and a Blizzard, as any healing is; until supply lines were removed
  (2026-11-29) it also needed supply. While the city is
  besieged its guards are not healed by the perk (docs/SIEGES.md: guards do not heal). Movement doubles valid movement inside the friendly city's
  owned cultural radius; forced stops (such as an enemy border effect) still apply.
- AI cities choose from the same offers, by what each is worth to the city as it is, in the AI's
  building points (`ffh-ai/src/specialty.rs`: food and growth by the city's room, wonders in the most
  productive cities, Sages by its specialists, unit experience by the share of its units it reaches,
  healing near a rival), the draft by the unit's hammers
  less the food of its citizens, for a third of the time; the AI uses it in peril, at war, and where
  citizens are idle). The AI hurries in a city with the gold rushing
  perk without the civic, by its usual tests (`empire::hurry`). Rules are not gated on AI tuning.

### City-screen UX

- The labeled **City perk** section sits at the top of the left city panel on the desktop map
  overlay, leaving the map's worked plots unobstructed. On phones and ordinary dialogs, it sits
  beneath population/food/production and above commerce, including the compact build prompt.
  No scrolling through buildings is needed.
- Before unlocking, it states the trigger (Developing, level 3; Fledgling, level 2, for an Organized leader). Once unlocked, **Choose perk**
  opens this city's saved offer directly. After selection, it shows the exact rule and numbers.
- Each perk has a short title and an existing interface icon above its full rule. The chooser,
  city screen and cities list use the same title, icon and rule. The mana icon and title show
  the rolled sphere; the training title shows its rolled unit class. These are presentation
  fields derived from the saved perk; no save-format or gameplay change is needed.
- The chooser previews three titled, illustrated rules. Selecting highlights one; **Confirm perk** commits
  it. Initial keyboard focus cannot commit a choice, and double clicks cannot send it twice.
- **Later this turn** keeps the offer; its text explicitly says the turn cannot end without a
  choice. The end-turn button also explains the block. The cities list shows each selected rule.

Implementation: `city/specialties.rs`, the city production/yield hooks, unit provenance,
`save` format 41, and the play client's `choose_specialty` command and pending dialog.
Verification: `tests/specialties.rs`, the session decision test, and `ffh-play stage specialties DIR`.

## 3. The pool

The owner removed the plot-yield, Mobility I, free upkeep, reliable missionary and coastal
trade-route city perks. Their effects are no longer applied. The typed mana and double-growth
entries below were added at the owner's request.

Numbers are first guesses. Entries marked *owner* are the owner's own examples.

### Titles and icons

| Title | Icon | Effect |
|---|---|---|
| [Class] Academy | XP star | +5 training XP for the rolled class |
| Master Builders | Construction | Faster wonders |
| Pioneers | Found city | Settler training and size-2 new cities |
| Great Minds | Great person | Double Great Person points |
| Scholars' Guild | Research flask | Research from specialists, unlimited Sages |
| City of Arts | Culture notes | More culture |
| Sacred Crossroads | Religion | Culture and gold from religions |
| Fleet Academy | Sea patrol | Faster, more experienced naval units |
| Sanctuary | Healing | Full healing |
| Swift Roads | Road | Double local movement |
| Abundance | Food sheaf | +3 food |
| Willing Hands | Hurry | Population rushing without unhappiness |
| Citizen Militia | Strength | Additional drafts |
| Shrewd Buyers | Gold | Half-price gold rushing |
| [Typed Mana] Source | Rolled mana sphere | One typed mana source |
| Growing Together | Population | Double growth while happiness has room |

### 3.1 Changes what the city builds

| # | Perk | Needs |
|---|---|---|
| 1 | [Class] units trained here get +5 XP. *(owner, as Melee)* | a trainable land class: rolled from the three its owner has most soldiers of |
| 2 | Wonders are built here at 1.5x speed. *(owner)* | |
| 3 | This city keeps growing while it trains settlers, and the cities they found start at size 2. | land left to settle |
| 4 | Great Person points are doubled here. | |
| 5 | Each specialist in this city gives +2 research. This city can have unlimited Sages. | |
| 6 | 1.5x culture in this city. *(owner)* | |
| 7 | Each religion in this city gives +3 culture and +3 gold. | a religion in the city |
| 8 | Naval units trained here get +1 movement and +3 XP. | coast |

### 3.2 Changes how the city is used

| # | Perk | Needs |
|---|---|---|
| 9 | Friendly units in this city heal fully each turn. | |
| 10 | Friendly units move at double speed in this city's cultural radius. *(owner)* | |
| 11 | This city gains +3 food each turn. *(owner)* | |

Food is the one flat yield in the pool: it changes how a city is run (specialists, population
rushing), where health, happiness and the other flat yields do not.

### 3.3 Access to an action a civic also grants

Each has its access and an extra on top (principle 6).

| # | Perk | Rule |
|---|---|---|
| 12 | Rushing production with population here gives +30 production per population (Normal speed). *(owner, 2027-01-02)* | Requires Slavery. Not offered to an empire that can never run it (the good). |
| 13 | This city can draft one unit every 10 turns (Normal speed) with no unhappiness, leaving at least 3 population. | In addition to civic drafts. |
| 14 | Rushing production with gold costs half here. | No civic required. |

### 3.4 Added by the owner

| Perk | Rule |
|---|---|
| This city provides 1 [typed mana]. | Roll a typed mana resource its owner has none of with the offer; show its type before selection. Grant one connected source through the existing resource network. Captures keep the same type. |
| When this city grows, it gains 2 population if its happiness limit has room for both. | One food threshold triggers one growth event. Gain 2 when there is room for both, else 1, as any city. Existing growth controls still apply; starvation and scripted population changes do not double. |

### 3.5 Not yet placed

- A free specialist in this city (Engineer, Sage, Merchant). *(owner)* It is small next to the
  rest of the pool. To decide: keep it as it is, or make it two specialists.

### 3.6 The balance audit of 2026-12-29

Seven all-AI Quick games on a Standard map (427 choices) showed one outlier and several entries that
did nothing for the city that drew them; the owner approved the changes, whose numbers are first
guesses. At the choice a city made a median 10 food, had 4 population and no specialist, and 49% had
no religion.

| Perk | Before | Now | Why |
|---|---|---|---|
| Abundance | +5 food | +3 | half again a city's food at once; taken 40 of 41 times |
| Pioneers | the settler lost the city's food | the food counts for both; needs land | settlers came slower, against principle 4 |
| Sanctuary | healed guards under siege | does not | against the siege rules and the city screen |
| Scholars' Guild | +1 research | +2, unlimited Sages | a median +1 research |
| Sacred Crossroads | +2 culture, +1 gold | +3, +3; needs a religion | blank in half the cities |
| [Class] Academy | +3 XP, any trainable class | +5 (two levels), a fielded class | one level, often for a class never built |
| Fleet Academy | +1 movement | and +3 XP | ships are 5% of units trained |
| Citizen Militia | 5 population left, 10 turns | 3 left, scaled by speed | 69% of cities were too small |
| Growing Together | no growth at the happiness limit | grows by 1 | worse than no perk there |
| [Typed Mana] Source | any type | a type its owner lacks | a second copy adds little |

## 4. Cut, and why

| Entry | Why |
|---|---|
| Enemy units in this city's cultural radius cannot heal. | Passive (principle 7). |
| Units defending this city get +2 first strikes. | Passive. |
| Bombardment removes this city's defense at half speed. | Passive. |
| This city never revolts and cannot be flipped by culture. | Passive; blank on an interior city. |
| This city pays no maintenance. | Passive gold; changes no build. |
| This city's cultural radius is one ring larger. | A one-time head start on land the city would get anyway. |
| +3 health in this city. +3 happiness in this city. | They raise a cap every city wants equally. |
| Buildings are built here at 1.25x speed. | Everything is a building: it points nowhere. |
| This city keeps 50% of its food when it grows. | Overlaps the Granary and Smokehouse and the 60% cap on food kept. |

Also rejected, as whole designs (2026-11-14): one built building becoming its Legendary version;
a multiplier on a family of buildings; buffs with a price; free specialist slots as the whole
system; a choice among named charters.

## 5. Remaining design work

- More pool entries, especially trade and active defense, remain possible additions.
- The free specialist proposal in 3.5 remains unimplemented: its amount was not settled and it
  is outside the 16 active pool entries.
- The 16 effects' numbers and the AI's preferences may need balance tuning.
