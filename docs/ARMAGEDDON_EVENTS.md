# Armageddon events: interactive cards

**Status: draft for the owner's review. Nothing here is built.** The deck as it plays today is in
docs/DECKS.md ("The Armageddon deck as built") and docs/CARDS.md section 4; the ending from 100 on
is in docs/ARMAGEDDON_ENDING.md. Every number is a first value.

## 1. Purpose

The owner's two requirements (2026-12-29), for every card of the deck:

1. **Interactable.** Players can change what the card does by acting on the map.
2. **It can move the counter either way.** What players do about it raises or lowers the counter.

The owner's rulings in the same discussion: killing a Horseman lowers the counter; Blight has sites
that protect whoever holds them, and that can be defiled to raise the counter; closing a Hell Gate
lowers it; and with counterplay, cards may not need to be shown in advance.

The tension the design aims for: **lowering the counter helps everyone, and raising it pays only the
one who does it.** So a civilization that does not want Armageddon still has a reason to defile a
site, and the others have a reason to stop it.

## 2. Shared rules

### 2.1 An event starts, then resolves

- When the counter reaches a card's threshold, the event **starts**: everyone is told, and its
  sites and targets appear on everyone's map.
- The rest of its harm usually comes 30 turns later (Normal; 20 Quick), when it **resolves**. That is the notice
  the reveal gives now: 5 points of the clock are 30 turns. Cards that place an enemy (the Horsemen,
  Wrath, the new civilizations) place it at the start.
- **The reveal at 5 points below the threshold is removed.** Players learn of a card when it can be
  acted on. A card's condition (`valid`) is then checked at its start, with the same redeal.
- The Orrery of Ceridwen keeps its sight of the next two cards and is the only way to see ahead, so
  it is worth more than now.
- A card starts once. If the counter falls back below the threshold and rises again, nothing repeats.

### 2.2 Sites

A **site** is a place on the map that the event creates. Its tile is unowned and stays unowned, so
units can reach it at peace. A few cards use places inside borders instead, and say so.

- **Hold:** a civilization holds a site while one of its land combat units stands on it. Units of
  two civilizations never share it: at peace the first to arrive has it, and taking it from them
  means war.
- **Cleanse:** the counter falls, and the site is gone.
- **Defile:** the counter rises, the defiler gets the reward the card names, and the site is gone.
- Both take **3 turns** of holding the site. Everyone sees which has begun, by whom, and the turns
  left. Leaving the tile or losing the unit cancels it.
- Any civilization can do either.
- **Neglect:** a site still there when the event resolves does what its card says, usually raising
  the counter.

Guards are barbarians unless the card says otherwise. Without barbarians a site has no guards.

### 2.3 The counter

- Amounts are in **points**: percentages of the full counter, as the thresholds are, and 6 turns of
  the clock each at Normal. (The counter effects of the ported data, such as the Hallowing's -5, are
  raw: with 7 players counted the limit is 134, so a raw 5 is just under 4 points.)
- From 100 on nothing moves the counter (docs/ARMAGEDDON_ENDING.md). An event still running then
  plays out, without its counter effects.
- Sites are few and never come back, so this respects the rule against repeatable drops
  (docs/RESOURCE_TECHS.md, section 2, rule 6). The Elohim's Hallowing stays the only repeatable one.

## 3. The cards at a glance

"Lowest" is everything done to lower the counter, "highest" everything done to raise it.

| Threshold | Card | What players contest | Lowest | Highest |
|---|---|---|---|---|
| 20 | The Wild Awakens | 3 Awakened Lairs | -6 | +6 |
| 30 | Blight | 2 Healing Springs | -4 | +4 |
| 30 | The Sea Recedes | the Drowned Temple | -4 | +4 |
| 30 | The Scaled Kingdom | the idol in its capital | -4 | +4 |
| 30, 50 | The Brood | 3 Spider Nests, then the Spider Queen | -6 | +6 |
| 40 | Volcanic Spring | 6 hills | -6 | +6 |
| 40 | Werewolf Moon | the Alpha | -4 | +6 |
| 40-70 | The Four Horsemen | each Horseman | -16 | +1 per city razed |
| 50 | The Blade Returns | the Godslayer | -4 | +2 per hero slain |
| 60 | The Falling of the Wings | Sariel, the holy cities | +5 | +10, +2 per holy city |
| 70 (was 100) | The Long Night | 3 Beacons | -6 | +6 |
| 80 | Hellfire | 5 Hell Gates | -10 | +10 |
| 80 | The Sky Falls | 2 Star Altars | -6 | +6 |
| 90 | Wrath | the Avatar of Wrath | -6 | +1 per city razed |
| 90 | The Sundering | the named cities | -6 | +6 |
| 90 (was 100) | Apocalypse | 4 Seals | -8 | +8 |

**Size check.** The cards up to 70 can lower the counter by about 28 points in all, some 170 turns of
the clock. By turn 700 the clock alone adds 117, and other sources add more, so cleansing everything
does not hold off Armageddon by itself: it is a large help to the Elohim, not their win. It also
limits itself, since a counter kept below 80 never brings the largest drops. The same amount upward
is what the Sheaim get to work with.

## 4. The cards

### The Wild Awakens (20)
- **Start:** the three lairs nearest to any capital, but outside borders, become Awakened Lairs, each
  guarded by three of its units.
- **Cleanse:** -2.
- **Defile:** +2, and three units of the lair's type join you.
- **Resolve:** each one left: +2, and it spawns three units.
- *Changed:* today every lair on the map spawns three units at once.

### Blight (30)
- **Start:** two Healing Springs appear, as far apart as unowned land allows. Every civilization's
  living units take 25% death damage, as now. For 30 turns every city has +6 unhealthiness.
- **Hold:** your cities ignore the Blight, and your living units heal at double rate.
- **Defile:** +2, and every rival's living units take 25% death damage again.
- **Resolve:** each Spring left undefiled: -2, held or not.
- *Why no Cleanse:* the Spring is already clean. Lowering the counter means guarding it for the
  whole Blight, so the good side defends and the other side attacks.
- *Changed:* the unhealthiness was 10 plus population, less good health from buildings, falling by 1
  a turn. It is constant now, so that immunity is worth holding to the end. The Infernals stay exempt.

### The Sea Recedes (30)
- **Start:** the named Coast becomes Grassland at once. The Drowned Temple stands in the middle,
  guarded by three Drowns.
- **Cleanse:** -4, and the new land is permanent.
- **Defile:** +4, and the sea returns: every uncovered tile without a city is Coast again. Units
  on it move to the nearest land.
- **Resolve:** a Temple left standing: +2, and the land stays.
- *Who wants what:* those who settle the new land want the Temple cleansed; a naval rival wants the
  sea back.

### The Scaled Kingdom (30)
- **Start:** as now, a new neutral civilization with three cities. Its capital holds the Idol of the
  Deep.
- **The conqueror of that city chooses:** shatter the Idol (-4), or keep it (+4, and the city can
  train Lizardman Rangers).
- If the city is razed, the Idol is destroyed with no effect on the counter.
- *No timer:* it is a civilization to deal with, and can be befriended or left alone.

### The Brood (30, 50)
- **30:** three Spider Nests appear in the largest unowned forests, as now.
- **Cleanse:** -2. **Defile:** +2, and a Giant Spider joins you.
- **50:** each Nest left becomes a city of the Brood, as now, and +2.
- **Killing the Spider Queen:** -2. She comes only if a Nest is left, so this never beats cleansing.
- *Changed:* today a unit that enters a Nest destroys it at once.

### Volcanic Spring (40)
- **Start:** a hill within 3 tiles of each of the six largest cities is named, as now. These sites
  are inside borders.
- **Cleanse:** -1, and the hill does not erupt.
- **Defile:** +1, and it erupts at once.
- **Resolve:** each hill left erupts as now: +1 to the counter, damage, 2 population lost, and +1 food
  on the tiles around it for good.
- *The choice is the owner's own:* the harm passes and the food stays, so letting it erupt can be
  the selfish option. An enemy at war can set it off early.

### Werewolf Moon (40)
- **Start:** three Ravenous Werewolves appear by each civilization's largest city, as now. The Alpha,
  a stronger Greater Werewolf, appears on unowned land far from every city. Everyone sees him.
- **While he lives:** every 10 turns, +1 (at most +3), and one more Ravenous Werewolf by each of those
  cities.
- **Whoever kills him chooses:** end the curse (-4, and every barbarian werewolf dies), or take it
  (+3, and the unit that killed him becomes a Greater Werewolf). Either way no more come.

### The Four Horsemen (40, 50, 60, 70)
- **Start:** one Horseman at each threshold, as now.
- **Killing one:** -4, whoever does it. He drops his equipment as now.
- **Each city a Horseman razes:** +1, on top of what razing a city costs.
- *Why this is enough:* -4 at 50 puts the next Horseman 24 turns further off. A fast kill buys
  time to prepare for the next, and a slow one lets them overlap.

### The Blade Returns (50)
- **Start:** the Godslayer appears far from every city, guarded by four Greater Werewolves, as now.
- **Its bearer may break it:** -4, and the Godslayer is gone.
- **Each hero its bearer kills:** +2.
- *The choice:* it is +30 attack and defense and the answer to Auric Ascended. Breaking it gives up
  both. Ascension still arms a rival with a new one.

### The Falling of the Wings (60)
- **No change proposed.** It is already contested: +5 on arrival, +5 more while Sariel lives (killing
  him takes that back), and +2 for each holy city purged or razed. Everyone can fight the Host, or
  defend the holy cities.
- Players can lower the counter by killing Sariel, but the card as a whole always adds at least 5. For
  it to be able to end below zero, drop the +5 on arrival and make killing Sariel -8.

### The Long Night (70, was 100)
- **Start:** three Beacons appear on unowned hills. From now on, for every civilization: -1 food on
  every tile, and units heal only in cities.
- **Hold:** the Long Night does not affect you.
- **Cleanse** (light it): -2. The Beacon no longer protects its holder. When all three are lit, the
  Long Night ends for everyone.
- **Defile:** +2. The Long Night never affects you again, and can no longer end for anyone else.
- **No resolve:** the Beacons stay until used.
- *The best test of the idea:* keep the light, share it, or steal it.

### Hellfire (80)
- **Start:** five Hell Gates open on flat land outside city radii, spread across the land, each
  guarded by three demon Champions (the Infernals', or barbarians if there are none).
- **Until closed,** a Gate turns one more nearby tile to hell terrain each turn, up to 3 tiles away.
- **Cleanse** (close it): -2, and the hell terrain it made reverts.
- **Defile** (bind it): +2, and the Gate is yours: a demon Champion joins you every 10 turns while you
  hold it.
- **Resolve:** each open Gate, not bound: +2, and it becomes a permanent Hellfire lair.
- **The Infernals** can bind Gates and cannot close them.
- *Changed:* today each eligible flat tile has a 2% chance to become Hellfire. Five named Gates can
  be fought over; a scatter cannot.

### The Sky Falls (80)
- **Start:** the ten largest cities are named. Two Star Altars appear on unowned land.
- **Hold** when it resolves: your cities are spared, and the next largest are struck instead.
- **Cleanse:** -3, and the five smallest cities on the list are spared. With both Altars cleansed, no
  meteor falls.
- **Defile:** +3, and a meteor strikes one city of your choice at once.
- **Resolve:** the meteors strike as now. Each Altar left unheld: +1.

### Wrath (90)
- **Start:** the Avatar of Wrath appears, and half of each civilization's living land units become
  Enraged, as now.
- **While he lives:** each turn, living land units within 2 tiles of him become Enraged, except world
  units.
- **Each city he razes:** +1.
- **Killing him:** -6, and every Enraged unit recovers.
- *Changed:* today he adds a raw 3 while he lives and gives it back when he dies. That goes, or
  killing him would count twice.

### The Sundering (90)
- **Start:** the cities that would secede are named: the quarter farthest from each capital, as now.
- **Hold:** a named city stays if, when it resolves, 5 of its owner's land combat units (a full
  squad) are in it.
- **Resolve:** the other named cities secede as now. Each civilization that keeps all of its named
  cities: -1. Each that splits: +1. At most 6 either way.
- *The choice:* the armies that hold the far cities are missing from the front.

### Apocalypse (90, was 100)
- **Start:** four Seals appear on unowned land, as far apart as they can be.
- **Cleanse:** -2, and the Apocalypse loses a quarter of its strength for everyone.
- **Defile:** +2, and your own cities and units are spared. The Seal's quarter still strikes everyone
  else.
- **Resolve:** each Seal left or defiled is a quarter of today's effect (half of each city's
  population, and a 61% chance for each living unit to die). Each Seal left: +1.
- *Late and dangerous on purpose:* four defiled Seals take the counter from 90 to 98.

## 5. Why nothing is dealt at 100

From 100 the counter is frozen, so a card there can never meet requirement 2. Carcosa rising and the
race for the lifeboats are that threshold's event. The Long Night moves to 70, which today is empty
in every game without the Horsemen, and Apocalypse to 90. A game with the Horsemen has no Long Night.

## 6. The AI

Without this the sites are free gains for the human, so each card ships with its part. Today the AI
hunts lairs and barbarians within 6 turns' march, and does not weigh the cards.

- **Which way:** the `Doom` route defiles. `HoldBack` and `Outlast` cleanse. Everyone else takes the
  protection where a site gives it, defiles if the reward is worth more than a set amount to it and
  the counter is under 60, and otherwise cleanses.
- **Going there:** a site is a target for one squad when the battle forecast says it beats the guards
  and it arrives before the event resolves.
- **War over a site:** the AI does not declare war for one at first. It contests sites with those it
  is already at war with.

This is a reasonable start and not tuned; rules changes are not gated on AI performance (CLAUDE.md).

## 7. What the player sees

- On the start of an event: a message, and the sites marked on the map with the turns left.
- On a unit that stands on a site: two buttons, each with its result. For a Hell Gate:
  - `Close the Gate (3 turns)`: `Armageddon counter: -2. Nearby hell terrain reverts.`
  - `Bind the Gate (3 turns)`: `Armageddon counter: +2. A demon Champion joins you every 10 turns while you hold the Gate.`
- On the Armageddon screen: the running events first, with each site's holder and state.
- `Cleanse`, `Defile`, and `Hold` are keywords, each with its own reminder box.

## 8. Building it

1. **The Horsemen and Wrath.** Counter changes on a kill and on a razed city; no sites.
2. **Sites, with Hellfire and Blight.** The shared rules of section 2, the two buttons, the AI's
   part, and removing the reveal. These two cover all three verbs.
3. **The rest,** a few at a time. The Long Night and Apocalypse move when they are built.

Known work in the code:
- `world::counter_change_for_points` only raises the counter; it needs to lower it too.
- Entering a lair destroys it (`unit/lifecycle.rs`), so a site needs its own improvement flag.
- `DoomSlot::targets` is a list of tiles. A running event also needs its end turn and each site's
  state, so the save format changes.
- `doom.rs` has a test that every slot from 20 to 100 but 70 holds a card.

## 9. For the owner to decide

1. **Nothing at 100** (section 5): is moving The Long Night and Apocalypse right? The alternative is
   to leave them there as the exceptions to requirement 2.
2. **Who can defile:** any civilization, as written, or only evil ones? Recommended: any. The
   temptation is the point, and it is strongest for those who do not want Armageddon.
3. **Peace:** holding a site at peace blocks everyone else unless they declare war. Recommended: keep
   it, since it makes wars with a reason. The other way is to let units fight over a site without war.
4. **The Sundering** is the owner's own design (2026-11-08). Is a full squad the right price for
   keeping a city?
