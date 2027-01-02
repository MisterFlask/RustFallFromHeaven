# Armageddon events: averting the end

**Updated 2026-12-30.** See [Armageddon civilizations](ARMAGEDDON_CIVS.md) for forces, prizes and the AC 60 census. The rules are in
`crates/ffh-core/src/deck/doom.rs` and `doom_cards.rs` (docs/CARDS.md, section 4), the AI in
`crates/ffh-ai/src/doom_sites.rs`, the ending from 100 on in docs/ARMAGEDDON_ENDING.md. Every number
is a first value, and none has been played or measured.

## The words

Players see **seals** (the owner's choice, 2026-12-29); this document's rules and the code keep the
words they were built with. The point of the player's words is that a seal goes wrong unless somebody
acts, and that the place matters because the seal is there.

| Player's word | Here and in the code |
|---|---|
| seal; a seal is failing | Armageddon event; it is under way (`DoomState::Running`) |
| restore; restored | cleanse; cleansed (`DoomState::Cleansed`) |
| break; broken | defile, or fail when its turns run out (`DoomState::Failed`) |
| corrupt; corrupted | defile, by a follower of the Octopus Overlords (`DoomSlot::corrupted`; section 2, "Corruption") |
| the last seal | the final event |

An event's own name (Volcanic Spring, Blight) is what its failing seal lets loose.

## 1. What the owner has ruled (2026-12-29)

- **Most games should end in the Apocalypse.** The Elohim and the Sheaim have reasons to strive over
  the seals, and only limited control of them. (8 AI games with both of them in play, 2026-12-29: 7 ended
  by the lifeboats or the demons, 1 by the Endless Winter, none averted.)
- The Elohim get half a golden age for each seal their own unit restores, the Sheaim and the Infernals for each their own
  unit breaks. A seal the Sheaim break also leaves a wild gate of theirs at its site (2026-12-30;
  `ffh/wild_gate.rs`, docs/entities/buildings.md, "Planar Gate"), and makes every Planar Gate of its
  breaker stronger for good: +5 charge per turn and 1 more creature per gate (2027-01-01).

- Every Armageddon event can be acted on.
- If enough events are **cleansed**, Armageddon is averted: no Carcosa and no lifeboats. The final
  event must be one of them; it is required, but not enough alone.
- Averted, the winners are the Elohim and the highest score among the others.
- A failed event is final. Armageddon may be locked in early, and an early scramble for lifeboats is
  fine.
- The Sheaim and the Infernals must never know they have lost while many turns remain.
- Each event belongs to a unique feature of the map. The Elohim know from turn 1 which events will
  come, and where.
- The Illians' Endless Winter is independent of the events, with a clock of its own.
- The bar is 5 of the 8 events, and the Four Horsemen are four of them.
- Rejected: a draft rule that sent the counter to 100 at the turn limit and failed the events that had
  not started (section 3).

Everything else below was proposed with them, and built when the owner approved the whole
("This all seems sensible and fine. Please build all this.", 2026-12-29).

## 2. The rule

- **Eight events,** one at each threshold from 20 to 90, and a **final event** at 100.
- Each ends **cleansed** or **failed**, for good.
- **More than half cleansed** (5 of the 8) opens the final event. Cleansing that averts Armageddon.
- **Four failures lock Armageddon in:** it can no longer be averted, and comes if the counter reaches
  100. Everyone is told. Later events still come, and cleansing them still stops their harm.

What happens when the counter reaches 100 and the eighth event has ended:

| Events cleansed | What follows |
|---|---|
| 5 or more | The final event starts: 30 turns (20 Quick). Carcosa waits. |
| ...and it is cleansed | Armageddon is averted, and the game ends that turn. |
| ...and it fails | The Apocalypse strikes, Carcosa rises, and the ending runs as now. |
| 4 or fewer | The Apocalypse strikes and Carcosa rises at once. |

**Why the final event is at 100 and not 90.** Cleansing it decides the game, so the game has to end
there. At 90 the demonic side would play some 60 turns (the clock from 90 to 100) knowing it had
lost. At 100 it is in the game until the last turn of the final event, and it knows which tile to
fight for.

**Who wins when it is averted.** Every Elohim team, and the highest score among the other teams (all
of those tied). Never a vassal, nor a civilization that can only win the demonic way (the Infernals,
the Republic of Ash, the Sheaim, the holder of Hyborem's Contract): a Sheaim leading on score would
otherwise win by losing. Without the Elohim, the highest score wins alone.

**What each side then wants**

| Who | Wants |
|---|---|
| The Elohim | it averted |
| The highest score | it averted |
| Every other mortal | it to come, with a lifeboat in hand, unless they can take the lead |
| The demonic side | it to come, and no mortal in a lifeboat |

The leader and the Elohim are natural allies, and an overtaken leader changes sides.

### Corruption

The owner's design, 2027-01-02: breaking a seal with a different label, and a perk for being the Overlords'.

- A civilization with the **Octopus Overlords** as its state religion that knows **Message from the Deep**
  *corrupts* a seal where another breaks one (`Game::player_can_corrupt`). It is the same order and takes the
  same turns; it has no plain Break beside it. What counts is who ends the act, when it ends.
- A corrupted seal is a broken one in everything: its harm, what its breaker is spared and gets (the research,
  the Godslayer, a golden age, a wild gate), and the tally.
- In addition (`Game::doom_corrupt`), **what the seal let loose is Mutated**: the units it holds, its guards,
  and every unit its end brings for the wild factions or for a civilization it brings. The
  corruptor's own units are not (default).
- And the corruptor gets a **Great Bard** for every seal, the last one too. It appears in the capital;
  with no city, beside the unit (default). It does not make the next great person dearer (default).
- A seal that breaks by itself is not corrupted.
- **Two corrupted seals in the world**, whoever corrupted them, open the ritual The Raising of Carcosa
  (docs/ARMAGEDDON_ENDING.md, "The Raising of Carcosa").

### Prophesied Heroes

The owner's design, 2027-01-02: a reward "specifically just for Order civs (who really are the only ones other
than AV and OO who should give any shits about the seals)". Its demon slaying is for the lifeboats, where the
demons come for everyone.

- A civilization with **the Order** as its state religion that restores a seal, at the site or by the kill, gains
  the trait **Prophesied Heroes** (`Game::player_prophecies`). The last seal does not count.
- **+1 happiness in all its cities** for each seal it restored so: levels 1 to 8.
- **All its combat units have Demon Slaying**: those it has when the trait comes (default), and every new one of any
  unit combat.
- **For each seal, the most experienced of the squad that restored it becomes a Hero.** Heroes are passed over
  (default). At the site the squad is the one of the unit that did it; by the kill, who survived the battle. A
  kill outside a battle (a spell) makes none.
- The trait stops while another religion, or none, is the state religion, and comes back with the Order (default).
  Heroes stay Heroes, and units keep their Demon Slaying.
- A follower of the Order gets **no research for a seal it breaks** (default). The Elohim keep their golden age
  beside all this.

## 3. The counter

- It is the clock that brings the events. What raises or lowers it today stays, the Elohim's Hallowing
  included.
- **Armageddon comes only if the counter reaches 100.** If it has not by the turn limit (700 Normal,
  469 Quick), the Elohim and the highest score among the others win, as now (the owner's rulings of
  2026-12-06 and 2026-12-23), with the same exclusions as in section 2. Events that never started
  count for nothing.
- So the Elohim have two roads to one ending: cleanse the events, or hold the counter down. The second
  is still open after four failures. It is the harder one: by turn 700 the clock alone adds 117 points,
  and everything others do to raise the counter comes on top.
- For the demonic side, raising the counter is the answer to an Elohim who holds it down.
- A final event that is running at the turn limit is played out first.
- Counter effects are not part of any event below.

## 4. Sites

### 4.1 The feature is the site

- Each event has one site, a unique feature. The pairing is fixed, so players learn it; which events
  a game has changes from game to game.
- **The features of the game's events are always on the map.** Today each feature has a 30% chance on
  a Standard map (15% Duel, 40% Huge), about 5 of the 17 in a game. So the events are dealt while the
  map is made, before the features are placed; their features are then placed for certain, and the
  others by chance as now.
- As now, features go at least 4 tiles from every capital where the map script places them (the
  Marches).
- Not used: the Guardian (on a peak) and the Maelstrom (open sea, and it moves units away).

### 4.2 An event at its site

- **Start:** the counter reaches the threshold. Everyone is told, and the site is revealed to all.
  Seal Guardians appear on it; units there move to the nearest tile.
- **30 turns** (Normal; 20 Quick) to cleanse it. Then it fails.
- **Cleanse:** a land combat unit stands on the site for 3 turns, 10 at the last seal (Normal; 6 Quick), so
  that the others have time to come and fight for it (the owner, 2026-12-30). The event ends for everyone.
  When the unit dies, another of its player there goes on with the turns left.
- **Defile:** the same, but the event fails at once, and the defiler gets the reward named below.
- Everyone sees who has begun which, and the turns left. Leaving the tile or losing the unit cancels
  it, and so does a combat unit of another civilization on the tile: standing there blocks.
- A few events are cleansed by killing what came out of the site instead. If what came out leaves the
  world or changes hands any other way, the event counts as cleansed.
- The final event starts once the counter has reached 100 *and* every other event has ended.

### 4.3 Getting there

Sites are often in someone's borders. A civilization can act on one it owns, with open borders, or at
war with its owner. Units that may enter rival land can always go: the Elohim's **Devout** among
them. So an unfriendly owner is worth a war, and owning a site before its event is worth a city.

## 5. What the Elohim know

- From turn 1: the game's eight events, the threshold of each, and its site, on the map and on the
  Armageddon screen. This is for AI Elohim too.
- They still see every other unique feature, as now.
- An Elohim player whose own unit cleanses an event, at the site or by the kill, gets half a golden age;
  so does a Sheaim or Infernal player whose own unit defiles one, the final one too (`doom_end_golden_age`). It is
  added to one that runs. Nothing for an event that somebody else ends, or that fails by itself. The
  player it is for sees it with the event, in the colour of a civilization's own rules.
- Everyone else learns of an event when it starts. The reveal at 5 points below is gone. The
  Orrery of Ceridwen still shows the next two, now with their sites.
- **For that knowledge to hold, an event that was dealt always happens.** A card's
  conditions are checked at the deal (on the map, and on the game options), and an event that finds less to strike than expected strikes what is there.

## 6. The events

Two cards at the same threshold can share a feature, since a game never has both.

| At | Event | Site | Cleansed by |
|---|---|---|---|
| 20 | The Wild Awakens | Dragon Bones | the site |
| 30 | Blight | Pool of Tears | the site |
| 30 | The Sea Recedes | Maenalus | the site |
| 30 | The Kingdom of the Second Sun | Tomb of Sucellus | the site |
| 30 | The Court of Silk | Yggdrasil | the site |
| 40 | Volcanic Spring | Standing Stones | the site |
| 40 | Werewolf Moon | Standing Stones | killing the Alpha |
| 40, 50, 60, 70 | The Four Horsemen (four events) | Broken Sepulcher | killing each Horseman |
| 50 | The Blade Returns | Letum Frigus | the site |
| 60 | The Falling of the Wings | Pyre of the Seraphic | killing Sariel |
| 70 (was 100) | The Long Night | Mirror of Heaven | the site |
| 80 | Hellfire | Bradeline's Well | the site |
| 80 | The Sky Falls | Ring of Carcer | the site |
| 90 | Wrath | Odio's Prison | killing the Avatar of Wrath |
| 90 | The Sundering | Remnants of Patria | the site |
| 100 | **Apocalypse, the final event** | Seven Pines | the site |

The guards belong to the Seal Guardians, a wild faction at war with every civilization, the Infernals and
the leaders with the Barbarian trait included (docs/BARBARIANS.md, "Four factions"): whoever acts at a seal
fights them first. They stay on their site. When the event ends, those left join the faction of their kind
(demons the Devils, animals the Animals, the rest the Barbarians) and roam. Where the design named none, the build gave the site some:

| Event | Guards |
|---|---|
| The Wild Awakens | 3 of the nearest lair's unit |
| Blight | 3 Diseased Corpses |
| The Sea Recedes | 3 Drowns |
| The Kingdom of the Second Sun | 2 Lizardman Rangers of the Kingdom, for the first half of the event |
| The Court of Silk | 3 Giant Spiders |
| Volcanic Spring | 2 Fire Elementals |
| The Blade Returns | 4 Greater Werewolves |
| The Long Night | 3 Wraiths |
| Hellfire | 3 demon Champions |
| Werewolf Moon | 2 Ravenous Werewolves, beside the Alpha |
| Each Horseman | 2 Wraiths, beside him |
| The Falling of the Wings | 2 Fire Elementals of the Seal Guardians |
| Wrath | 2 demon Champions, beside the Avatar |
| The Sky Falls | 3 Fire Elementals |
| The Sundering | 3 Champions |
| Apocalypse | the Avatar of Wrath if he lives, and a demon Champion for each failed event (at least 2) |

The four events cleansed by a kill have guards of their own (2026-12-30): what must be killed rides
off, and whoever came to defile the site found an empty tile.

**Research for whoever ends an event** (2026-12-30, the owner: "I prefer research rewards to unit
rewards, as a rule"; `Game::doom_end_research`). A player whose own unit cleanses an event, at the site
or by the kill, or defiles one of the events marked "research" below, gets research for the technology
it is on: 100 for the event at 20, 200 at 30, and so on to 800 at 90, at every game speed. What the technology does not need goes on to the next.
Nobody gets any for an event that fails by itself, nor for the final event. It replaced every reward of
units. Kept as they were: Blight, Volcanic Spring, Werewolf Moon, the Blade Returns, the Long Night,
the Sky Falls, Wrath, the Sundering and the Apocalypse, whose defilers get something of the event's own.
It is little on purpose (the owner: "if you're most civs then you'll break a seal if it's convenient
for you to do so but otherwise whatever"): those the events are for, the Elohim on one side and the
Sheaim and the Infernals on the other, get half a golden age beside it (section 5).

"As now" below means as the card did before the events had sites.

**The Wild Awakens.** Guards: three of the nearest lair's unit.
- *Failed:* every lair spawns three units, as the card does now.
- *Defiler:* spared by those units for 30 turns, and gets research (below).

**Blight.** *Start:* living units take 25% death damage, as now, and every city has +6 unhealthiness
while the event runs. The Infernals are exempt.
- *While your unit stands at the Pool:* your cities ignore it.
- *Failed:* it lasts 30 turns more.
- *Defiler:* your cities and units ignore the rest of it.

**The Sea Recedes.** *Start:* unimproved Coast near Maenalus becomes Grassland, and Maenalus stands on
dry land. Guards: three Drowns.
- *Cleansed:* the land is permanent.
- *Failed:* the sea returns, except under cities. Units move to the nearest land.
- *Defiler:* research.

**The Kingdom of the Second Sun.** The Slitherking founds up to three cities near the Tomb,
favoring jungle and marsh. The Kingdom divides the pyramids of Dawn, Zenith and Dusk among them.
Two extra Lizardman Rangers guard the Tomb for the first half of the event.
- *Cleansed:* the Kingdom remains, a neutral civilization like any other.
- *Failed:* it gains the Defender trait, and 2 Medjay and a Solar Priest in each city. (Until 2027-01-02 it declared
  war on its nearest neighbor.)
- *Defiler:* the Kingdom offers you peace and open borders, and you get research. A human may play the Kingdom from
  then on.

**The Court of Silk.** A Spider Nest covers Yggdrasil. Three Giant Spiders guard it.
- On failure, the Spider Queen founds the Court at the nest or the nearest free site. Its two
  Caravans can establish foreign routes that open Houses of Silk in other civilizations' cities.
- *Broken by a civilization*, not by itself: the Court also has the Financial trait and two more Caravans.
- *Defiler:* research. A human may play the Court from then on.

(The Second Sun, the Court and the Republic gain the Corrupted trait too when their seal is corrupted: all their
new units are Mutated.)

**Volcanic Spring.** *Start:* a hill by each of the six largest cities is marked on the map, as now.
- *Failed:* they erupt, as now.
- *Defiler:* the hills by your cities do no harm, and still give their food.

**Werewolf Moon.** *Start:* the Alpha, a stronger Greater Werewolf, appears at the Stones, and stays
within 3 tiles.
- *Failed:* three Ravenous Werewolves appear by each civilization's largest city, as now.
- *Defiler:* none appear by yours, and the unit that defiled becomes a Greater Werewolf.

**The Four Horsemen.** *Start:* the Horseman rides out of the Sepulcher. Each is an event of its own
with its own 30 turns, so this one card is half the tally.
- *Failed:* he is still alive after 30 turns. He stays in the world.
- *Defiler (at the Sepulcher):* he never attacks you, and you get research.

**The Blade Returns.** *Start:* the Godslayer lies at Letum Frigus under four Greater Werewolves.
- *Cleansed:* the Godslayer is destroyed.
- *Failed:* the Godslayer stays there, for whoever takes it.
- *Defiler:* takes the Godslayer.

**The Falling of the Wings.** Sariel founds the Republic of Ash on an island he raises from the sea near the Pyre of the Seraphic
(on land without the room; docs/ARMAGEDDON_CIVS.md).
Two Cinder Angels, eight infantry and two cannons accompany him.
- *Failed:* Sariel is still alive after 30 turns, or the seal is broken at the Pyre. The Republic gains the Organized
  trait, and 2 National Guards, 3 Fusiliers and a People's Cannon in its capital.
- *Defiler (at the Pyre):* research. A human may play the Republic from then on.

**The Long Night.** At the start, -1 food on every tile and units heal only in cities.
- The Kingdom of the Second Sun is exempt while it holds all three pyramids.
- *While your unit stands at the Mirror:* you are exempt.
- *Cleansed:* it ends.
- *Failed:* it lasts for the rest of the game.
- *Defiler:* exempt for the rest of the game.

**Hellfire.** *Start:* a Hell Gate opens at the Well, guarded by three demon Champions (Seal
Guardians, whom the Infernals must fight too). Each turn one more tile near it becomes hell terrain.
- *Cleansed:* the Gate closes, and that terrain reverts.
- *Failed:* Hellfire breaks out across the map, as now.
- *Defiler:* research.

**The Sky Falls.** *Start:* the ten largest cities are marked on the map. The Ring lets any unit in while the
event runs, so whoever enters it first may free Brigit; otherwise it needs level 15.
- *Failed:* the meteors strike, as now.
- *Defiler:* your cities are spared, and the next largest are struck instead.

**Wrath.** *Start:* the Avatar of Wrath breaks out of the Prison. Half of each civilization's living
land units become Enraged, as now.
- *Cleansed:* he is dead, and every Enraged unit recovers.
- *Failed:* he is still alive after 30 turns.
- *Defiler (at the Prison):* he never attacks you, and your units recover.

**The Sundering.** *Start:* the cities that would secede are named.
- *Cleansed:* none do.
- *Failed:* they secede, as now.
- *Defiler:* yours do not.

**Apocalypse, the final event.** Starts only with 5 events cleansed (section 2). Guards: the Avatar of
Wrath if he lives, and demon Champions, one for each event that failed and at least two.
- *Cleansed:* Armageddon is averted, and the game ends.
- *Failed:* it strikes, as now, and Carcosa rises.
- *Defiler:* your cities and units are spared.

## 7. The Endless Winter

Ascension used to win when Armageddon's timer ran out. If Armageddon can be averted there may be no
timer, so the Winter has a clock of its own:

- **It runs for 50 turns (Normal) from Ascension.** If Auric Ascended then lives, and his civilization
  holds the city he ascended in, that civilization wins alone.
- It neither waits for the events nor changes them. Whichever ending comes first ends the game: this
  one, an averted Armageddon, or the lifeboats.
- Everything else stays: Auric's death or the city's destruction ends it, Ascension adds 20 to the
  counter, and one rival gets the Godslayer (its own, whatever became of the one at Letum Frigus).

## 8. The AI

The AI has a reasonable part in each event (docs/AI.md, "Armageddon events"); it is not tuned or
measured (CLAUDE.md).

- **Which way:** the Elohim and the followers of the Order always cleanse, the Sheaim and the Infernals always defile, and so does who can corrupt
  a seal. The leader on score cleanses.
  The rest of the demonic side defiles. Everyone else
  cleanses an event that would hurt it more than most, and otherwise defiles if it can get there first.
  Once Armageddon is locked in, everyone weighs only the harm and the reward.
- **Going there:** the site is a target for one squad when the battle forecast says it wins and it
  arrives in time. The final event is a target for the main army of both sides.
- **Elohim:** city sites near the eight features score higher from turn 1. `HoldBack` and `Outlast` stay,
  for the road by the counter.
- **The seal squad:** one squad each of the Elohim, the Sheaim, the Infernals and the followers of the Order
  (`Game::doom_stake`) serves only the seals, by land or in boats. The Elohim's sets out before a seal starts to fail; the others learn of it then.
- **War over a site:** only for the final event, at first.

## 9. What the player sees

An event was at first only a line in the messages and a tint on the map. How the player is told now
(docs/HUMAN.md, "Armageddon events"):

- **It starts:** a dialog with what it does, who guards the site, what cleansing, failing, and
  defiling it each bring, the turns left, and which of the player's cities it names. `Show` goes to
  the site.
- **While it runs:** a chip in the top bar, with the turns left and who is acting there; the site
  marked on the map with the turns left, and the tiles it names tinted, with notes in their tooltips.
- **Something happens:** an alert when anyone begins or stops cleansing or defiling, when an event
  ends and how, and when Armageddon can no longer be averted. Each is in Messages too.
- **At the site:** the orders `Restore seal (3 turns)` and `Break seal (3 turns)` (more at the last seal), each with its result.
  Who corrupts has `Corrupt seal` in place of `Break seal`, and sees a corrupted seal and the count of them named.
- **The counter:** its tooltip has the tally, the events under way, and when the next one comes.
- **The Armageddon screen:** the tally and what it still takes, then each event with its threshold,
  site, results, and end; unknown ones say only their threshold.
- `Seal`, `Restore`, `Break`, and `Averted` are keywords, each with its own reminder box.

## 10. As built

- **Together.** Every event was converted at once: with only some, the tally could not be won fairly.
- **Saves** (format 116): each event's site, state, units, named tiles, and end turn. An older save is
  dealt anew the events still ahead of its counter, on features placed then; the ones behind it do
  not count, so its tally is "more than half" of what is left.
- **Established civilizations** (format 118) keep their troops and cities. The
  [new equipment and buildings](ARMAGEDDON_CIVS.md#existing-campaigns) take effect on load.
- **The game option without unique features** leaves out only those without an event.
- **No Barbarians** leaves out the cards that need them, so some thresholds may have no event. The
  rule is "more than half" for that reason.

## 11. Open

1. **The Endless Winter's length:** 50 turns from Ascension is a first value (section 7).
2. **The guards' strength,** and whether 3 turns on a site is long enough to be contested.
3. **The AI's part** has only been checked in built situations, not in played games.
