# The Armageddon ending and the lifeboats: design brief

Status: built, and the rules below are those in the game. The AI plays the ending and prepares
lifeboats of its own (docs/AI.md, "The Armageddon ending"; Open, 1 for what it does not do). The
rules are in `crates/ffh-core/src/armageddon.rs` (tests: `crates/ffh-core/tests/armageddon.rs`),
the client's part in `crates/ffh-play/src/view/armageddon.rs` (docs/HUMAN.md, "The Armageddon
ending"). This file records the purpose, the rules as ruled, what was considered and dropped, and
what is still open.

The rules in short: the counter reaches 100 by turn 600 at the latest unless somebody holds it
down. If more than half of the Armageddon events were cleansed, a final event decides whether
Armageddon is averted (docs/ARMAGEDDON_EVENTS.md); if they were not, or the final event fails,
Carcosa rises, held by the Infernals, and 100 turns later the game ends. Whoever holds a
lifeboat (Carcosa, the city of a Tower of Mastery or of a final Altar, the most cultured city) wins
alone; if no mortal holds one, the demonic side wins together. The Illians' Endless Winter has a
clock of its own: 50 turns after Ascension, if Auric Ascended lives and his civilization holds the
city he ascended in, it alone wins. Conquest wins at any time,
domination only before 100. There is no cultural, religious or score victory.

Not FFH2: it replaces most of FFH2's victory conditions. It is in every game, not behind an
option, and its changes are listed in docs/PORTING.md ("Changes from FFH2").

## Purpose

More than one player can win a game, but not everyone can. When the Armageddon counter reaches
100 the world is ending, and the winners are those who hold one of a few safe cities, the
*lifeboats*, when the timer runs out. Lifeboats are scarce and only their holders win, so most
players are left behind: a lifeboat dynamic. A demonic side wins the opposite way: the
Hell-aligned civilizations win if and only if no mortal wins (the owner's ruling, 2026-12-08).

The ending is a place on the map, so the last act of a game is a war over cities, which the
rules already know how to run.

The goal for the endgame (the owner, 2026-12-06): coalitions and enemies that emerge from what
each player needs, in place of everyone attacking whoever is ahead.

## Before the counter reaches 100

- **Victories.** Conquest and domination win the game. There is no cultural
  victory (the owner's ruling, 2026-12-13: see "The lifeboats within reach"), no religious
  victory and no score victory; the turn limit ends a game without Armageddon ("Turn 700 without
  Armageddon", below).
- **The Tower of Mastery and the Altar of the Luonnotar** do not win the game. Each gives its
  owner a bonus (the Tower one of every mana sphere, the owner's ruling, 2026-12-13; the final
  Altar its own effects: "The lifeboats within reach"), and completing either raises the
  Armageddon counter by 20. Each is limited to one per player, not one in the world, so several
  can stand. Their cities are lifeboats once the counter reaches 100 (below).
- **The counter.** The doom clock stands (the owner's ruling, 2026-12-06; docs/PORTING.md,
  "The doom clock"): the clock alone brings the counter to 100 by turn 600 at Normal speed (300
  until 2026-12-22, when the owner halved its rate; the timer kept its length). It replaces
  this brief's first rule, a rise of 1 every fourth turn with nothing forcing 100. The mechanics
  already in the game that raise or lower the counter stay. The Elohim may lower it as far as
  they are able, until it reaches 100.
- **Hyborem** and the Infernals arrive when the counter reaches 25, whatever else is happening, and
  nothing else brings them before 100 (the owner's ruling, 2026-12-24). He is the ending's spoiler,
  so the time he has to grow must not hang on when somebody researches a technology. Until then the
  first to learn the Infernal Pact brought him, or the counter at 75 (before 2026-12-06, at 50).
  There is no game option without Hyborem and Basium (the owner's ruling, 2026-12-08: it
  added nothing).
  He arrives on unowned land as far as possible from every capital; on owned land if there is none.
- **Conquest at any time** (the owner's ruling, 2026-12-06): a civilization wins the moment
  every other civilization is eliminated or its vassal, before 100 or during the timer,
  whatever else is happening.
- **Razing one's own cities.** Only the Infernals, the Republic of Ash, the Sheaim, and the
  civilization of Hyborem's Contract can.
- **Averting it** (the owner's ruling, 2026-12-29; docs/ARMAGEDDON_EVENTS.md): with more than half of
  the eight events cleansed, the counter's 100 starts a final event and not Armageddon. Cleansed, it
  ends the game: the Elohim win, and the highest score among the others that can win the mortal way.
  Everything below about the counter at 100 is what happens otherwise, or when the final event fails.
- **Turn 700 without Armageddon.** If turn 700 comes and the counter has not reached 100: the
  Elohim win, if the Elohim are in the game, and so does the highest score among the others
  (the owner, 2026-12-23; never a vassal: see Vassals). If the counter reaches 100 on turn 700 itself, Armageddon resolves first. A final event under way
  is played out first.

## When Armageddon begins

At a counter of 100, unless the final event starts (above); then, if that fails.

- The ending is irreversible (the owner's ruling, 2026-12-06): from then on nothing lowers
  the counter or stops the timer. A lifeboat completed late puts it back up ("Time to answer").
- A timer of 100 turns starts.
- Every victory condition other than the three below and conquest (above) switches off.
- **Carcosa rises.** A tile of water becomes a small landmass, joined to the major landmasses
  by small land bridges. Ships can pass the bridges. Carcosa is a city, and it is the default
  lifeboat: it exists even if nobody built any other.
  - **The site** (the owner's ruling, 2026-12-06): a water tile. On a map with no water
    tile to use, unowned land. If there is no unowned land either, owned land (unlikely).
    **(default)** The site is chosen when Carcosa rises, as far as possible from every
    capital, and nobody knows it before then.
  - **It rises for the Infernals** (the owner's ruling, 2026-12-08), with a garrison of theirs.
    If no Infernals are alive, a new Infernal civilization is created and given it. The mortals
    take it from the demons, which makes the Infernals everyone's enemy at the end.
  - **Unless it has risen already:** see "The Raising of Carcosa".
  - **Its legion** (2026-12-31, the owner's decision: the Infernals were as strong as a civilization of the
    middle of the game and razed nothing). As Carcosa rises the Infernals learn the world's techs (those at
    least half of the teams know), and three squads arrive in the city beside its garrison: a Pit Beast, a Tar
    Demon and two Longbowmen each, with Mobility I. Another squad comes every tenth of the timer (10 turns at
    Normal, 7 Quick) while the Infernals hold Carcosa, and
    they pay nothing for their units meanwhile (with one city they disbanded the legion as it came). Nobody else who holds it gets any.
  - **It can never be razed** (the owner's ruling, 2026-12-08), by anyone, the Infernals
    included; nor traded, given away, packed up or sunk. It changes hands by conquest (or a
    culture flip, but not to the demonic side: "Lifeboats").

## The Raising of Carcosa

The owner's design, 2027-01-02. A follower of the Octopus Overlords can have Carcosa rise for itself,
before Armageddon (`Game::carcosa_raised`, `Game::py_create_refusal`).

- **The ritual** The Raising of Carcosa needs Mind Stapling, the Octopus Overlords as state religion, and two
  corrupted seals in the world, whoever corrupted them (docs/ARMAGEDDON_EVENTS.md, "Corruption"). One in the
  world. Everyone sees it under way, as the other rituals that give a lifeboat. 1,200 hammers (default: as
  the Tower of Mastery and the final Altar).
- **It does not change the Armageddon counter** (the owner's ruling).
- **Not once Carcosa has risen** (the owner's ruling); not for a vassal, nor for a civilization that wins only the
  demonic way, which gets a lifeboat only by conquest.
- **Carcosa rises** as the city of the ritual's owner, on the site it would have at 100, with its bridges. Its
  garrison is 4 Stygian Guards, and 2 more for each corrupted seal after the second (default numbers). It is a lifeboat
  once Armageddon begins, and anyone can conquer it before or after. It cannot be razed, traded or given.
- **At 100 it does not rise again.** The Infernals learn the world's techs all the same, and their legion, the
  first three squads and those that follow, comes to their capital: for as long as they live (with no capital, to
  their first city; with no city, beside their units). They pay nothing for their units meanwhile. Where no
  Infernals live they arrive as at 25 (without Hyborem, who came once), with their squads. (All defaults but the capital.)

**Carcosa costs no city maintenance,** whoever holds it and however it rose (the owner's ruling). Nor does it
count among its owner's cities for the maintenance of the others (default).

## Lifeboats
## Lifeboats

- Carcosa.
- The city of each Tower of Mastery.
- The city of each final Altar of the Luonnotar.
- The most cultured city: the city with the most culture on the turn the counter reaches 100,
  of those at Influential culture or above (the owner's ruling, 2026-12-13; until then
  Legendary, ten times as much). The title is locked then (the owner's ruling, 2026-12-06): it
  never passes to another city, whether that city later overtakes it or the holder is razed.
  If no city is Influential on that turn, the game has no culture lifeboat. Cities of
  civilizations that win only the demonic way are passed over (2027-01-01, below).

A lifeboat is a city like others: it can be captured, and anyone can raze one as they could
raze any other city, except Carcosa, which nobody can raze.

**The demonic side gets a lifeboat only by conquest** (the owner's ruling, 2027-01-01). A
civilization that can win only the demonic way (the Infernals, the Republic of Ash, the Sheaim, and
Hyborem's Contract's) wins nothing by a lifeboat; in 23 of 84 measured games the Infernals' own city
was the culture lifeboat, out of the mortals' race.

- It cannot build the Tower of Mastery or the final Altar. The lesser towers and the first two altar
  stages are no lifeboats, and keep their own rules.
- Its cities are passed over for the culture lifeboat, which goes to the most cultured city of the
  others.
- No trade, gift, vote, liberation, culture revolt, spell (Disrupt, Purchase Charter, Cultural
  Annexation, the conversions, Hyborem's Whisper), or secession (the Usurper's Crown, a city split)
  gives it a lifeboat's city, nor is a vassal of that side formed of one or given one. A
  civilization that capitulates with one stays a vassal instead of passing whole to its
  conqueror's vassal of that side.
- It can conquer one (a crusade's conquests, shared among those who lent it troops, count), and keeps one it had before Hyborem's Contract put it on that side. Carcosa still
  rises as the Infernals' own.

Defaults, by the owner's leave (2026-12-06), open to change when they play badly:

- **A lifeboat can be given or traded** like any other city (not to the demonic side, above), during the timer too. A second
  lifeboat is worth nothing to hold, so a spare is what a holder can pay an ally with.
- **A lifeboat a vassal holds counts as its master's.** The vassal itself still loses. A
  vassal of the demonic side only (the Infernals or the Sheaim as someone's vassal) keeps its lifeboat for
  itself: it counts for no master's mortal victory.
- **Carcosa cannot be traded or given** (2026-12-08), unlike the other lifeboats: otherwise the
  Infernals could hand the mortal victory to a friend. Nor can a vassal be formed of it or given
  it, at its capture or later (2026-12-28): it changes hands only by conquest, or a culture flip.
- **Game speed.** The turn limit and the timer scale with the doom clock: at Normal the clock
  is 600 turns, the limit 700 and the timer 100; the others in proportion.

## Winning

- **Mortal victory.** Hold at least one lifeboat when the timer runs out.
  - Only the holder wins. Allies do not.
  - The Mercurians are always on a team, and their teammate shares their victory. So no civilization that wins
    only the demonic way can build the Mercurian Gate (the owner's ruling, 2026-12-31).
  - A lifeboat held as a Kuriotates settlement counts.
- **Demonic victory.** The timer runs out and no civilization that can win the mortal victory
  holds a lifeboat (the owner's ruling, 2026-12-08). Every civilization that can win the demonic
  way wins together, the Sheaim included. It replaces the first rule (the last lifeboat razed,
  the game ending at once), which an unrazeable Carcosa makes impossible.
- **Who can win which way.**

| Who | Mortal | Demonic |
|---|---|---|
| The Infernals | no | yes |
| The Republic of Ash | no | yes |
| The Sheaim | no | yes |
| The civilization that completed Hyborem's Contract | no | yes |
| Everyone else | yes | no |

- **The Sheaim** win the demonic way only (the owner's ruling, 2026-12-27; until then either way).
  Taking one lifeboat was easier than keeping every lifeboat from the mortals, so their demonic side
  was never worth playing, and a lifeboat they held cost the Infernals the demonic victory.
- **Hyborem's Contract offers the Infernals** (the owner's design, 2027-01-02): a human who completes it may play
  them from then on, and the AI plays the civilization of the Contract, still on the demonic side. Not while the
  Infernals are a vassal.
- **Hyborem's Contract** (the owner's ruling, 2026-12-06) is a ritual, not a wonder: it
  belongs to the civilization that completed it, cannot be captured, and cannot be undone. That
  civilization wins the demonic victory only, never the mortal one, when the timer runs out
  (Conquest stays open to it), and can raze its own cities. As built: one in the world, 800 production, requires the Infernal Pact (since 2026-12-24), the Ashen Veil as state religion
  and the Infernals in the game, not for the Infernals themselves nor, since 2026-12-27, the Sheaim, whom it would give nothing.
- **The Endless Winter** (the owner's ruling, 2026-12-26; its own clock, 2026-12-29). The ritual
  Ascension begins it, before 100 or during the timer. 50 turns later (Normal; half the ending's
  timer: 33 Quick, 75 Epic, 150 Marathon), if Auric Ascended is alive *and* his civilization holds
  the city he ascended in, that civilization wins alone and the game ends. It neither waits for
  Armageddon nor changes it; whichever ending comes first ends the game. It replaces the ruling that Auric's ascension "is not a
  lifeboat itself".
  - Only the end counts: the city may be lost and won back, and Auric may defend it or fight
    elsewhere.
  - Auric's death ends the winter for good, and so does the destruction of the city. His
    civilization can still win with an ordinary lifeboat. The city is not one by itself.
  - A vassal's winter does not win, nor that of the civilization of Hyborem's Contract.
  - Any one of Religious Law, Mithril Working, and Sorcery allows Ascension (2027-01-01).
  - Ascension adds 20 to the counter, as the Tower of Mastery and the final Altar do, costs 1650
    hammers, and still arms one rival with the Godslayer. Everyone is told, and sees the city.
  - The Draw is gone (the ritual before Ascension: war with everyone, every city halved): a
    winter that nobody else can win beside sets everyone against the Illians by itself.
- **Conquest** (every other civilization eliminated or a vassal) wins at any time, during the
  timer too. Domination is off once the counter reaches 100.
- **Nobody wins** if no mortal holds a lifeboat when the timer runs out and no civilization of
  the demonic side survives. This is deliberate.
- There are no other victory conditions for angels or demons (no score comparison, no
  "kill Hyborem"). The reason to summon the angels is to fight the demons. Because players
  choose whether to play those civilizations, the design does not need to balance their
  chances of winning.

## The lifeboats within reach

The owner's ruling, 2026-12-13. The Tower, the Altar and the culture lifeboat were still priced
as FFH2's game-winning feats in a 690-turn game. Measured before the change (24 AI games, six
civilizations, Small map, Quick, seeds 1-24; the AI pursues none of the three, so this is what
the economy supports, not what a committed player reaches): the counter reached 100 between
turns 140 and 180, Carcosa was the only lifeboat in every game, and the demonic side won 20.

| | Needed (Small, Quick) | Reached |
|---|---|---|
| Tower of Mastery | 16 mana spheres, 14,700 research, 4,800 hammers | the best civilization held 7 spheres at 100; the map's deposits (13-17 on 12 maps) hold 7-11 of the 16 |
| Final Altar | 6 Great Prophets, 38,300 research, 2,680 hammers | the median civilization had made 2 great people of any kind at 100, and its whole research at the end was 19,600 |
| Legendary city at 100 | 25,000 culture in one city | the world's best city was below 2,500 in 20 of 24 games |

What changed (first values, priced against Hyborem's Contract; none has been played):

- **The lesser towers need two of their four spheres, the Tower of Divination three,** not all
  four (FFH2's rule, which fixed spheres made impossible: docs/PORTING.md, "Fixed mana
  resources"). 800 hammers each, as in FFH2. (The owner, 2026-12-14: "the mana req seems
  substantial enough", and three for Divination "bc the tech is bonkers". From 2026-12-13 to
  then: any one sphere and 300 hammers.) No palace's mana gives the Tower of Divination its
  three; five palaces give one of the other towers its two (the Clan of Embers, Ljosalfar and
  Luchuirp the Tower of Alteration, the Lanun the Tower of the Elements, the Sheaim the Tower
  of Necromancy), and none gives two towers theirs. So every Tower of Mastery takes at least
  one sphere from a deposit, a trade or a conquest, and most take two or more.
- **The Tower of Mastery** needs any two of the four lesser towers (was all four; the owner,
  2026-12-14), Arcane Lore (was Strength of Will) and 1,200 hammers (was 4,000): 2,800 hammers
  for the Tower and its two towers.
- **The Tower of the Elements gives four guardians** (the owner, 2026-12-14): an Air, an Earth,
  a Fire and a Water Elemental, Held in its city (it was one of them at random). With Strong
  for elementals that was worth about 300 hammers of the tower's 800; four guardians are worth
  the price, and they defend the city a Tower of Mastery is likely to stand in.
- **The Altar has three stages** (was seven): the Altar and the Consecrated altar (Priesthood),
  each made by a Great Prophet, and the final altar, built with 1,200 hammers (was 4,000) at
  Righteousness (was Omniscience). The Anointed, Blessed, Divine and Exalted stages are gone.
- **The Tower of Mastery gives one of every mana sphere** (the 17 with a node: the towers' 16
  and Metamagic, not Ice), as a building's free resource does: in its city, and so wherever the
  city's trade network reaches. The owner: "decent, but not wildly op, still worth building as
  a lifeboat you own." A captured Tower is destroyed, so the mana is its builder's only.
- **The final Altar keeps its effects** (a golden age, +3 happiness in every city, +3 hammers
  from every Priest and Great Prophet specialist, three Priest slots, +14 experience for new
  disciples, Blessed, +8 culture), and the Consecrated altar those of FFH2's fourth stage.
- **The culture lifeboat's floor is Influential** (was Legendary). Four of the 24 games had an
  Influential city at 100 with nobody trying; with anyone trying the floor is met and the
  lifeboat goes to the most cultured city. The floor is the value least sure: to be set after
  games with a civilization on culture from the start.
- **No cultural victory.**

## Vassals

The owner's ruling, 2026-12-06, after vassals became permanent and subordinate
(docs/VASSALS.md). It replaces this brief's first vassal rules: a vassal breaking free after
100 to bid for a lifeboat, and the Elohim taking one vassal along.

- **A vassal always loses,** whatever it holds and however the game ends. This covers the
  Elohim's vassals too.
- **Nothing happens to oaths at 100.** They do not end, and a vassal cannot break free.

## How the civilizations fit

- **The Sheaim** drive the counter up and win only with the demonic side: Carcosa is best left to the
  Infernals, and every other lifeboat razed or taken.
- **The Elohim** hold the counter down, win at turn 700 if they keep it from 100, and are well
  suited to holding one city if they do not.
- **The Illians** have a victory of their own that shuts out everyone else's, the Endless Winter
  ("Winning"), so everyone comes for Auric and his city.
- **Culture civilizations** (the Kuriotates, the Sidar and others) race for the most cultured
  city at 100 and hold it after.
- **Naval powers.** Carcosa rises from the sea, so it is coastal.
- **Religion spreaders** have no route of their own: the religious victory is gone.
- **Wide empires.** Owning much of the map wins by domination before 100. After 100 it is only
  the means of holding one city.

## Seen coming, and time to answer

The owner's decisions, 2026-12-27: nobody loses to a lifeboat they had no chance to deal with. (Until
then the Tower and the final Altar were told of only when complete, could be bought with gold on the
last turn, and a completed Ascension beat everyone else's lifeboat on the spot.)

- **Seen coming.** The Tower of Mastery and the final Altar are Rituals, as every project and so
  Ascension already was (docs/CARDS.md, "World rituals"; the keyword's reminder): while one is its
  city's first build everyone sees the city, switching to another build loses its production, and gold
  does not hurry it (citizens and a Great Engineer do). The start and the abandonment of all three are
  told to everyone, and the top bar shows each with its progress and turns left.
- **The most cultured city** needs no building: from a counter of 75 on it is on everyone's map and
  the Armageddon screen names its holder.
- **Time to answer.** (Not Ascension since 2026-12-29: its own clock is the time to answer.) The Tower
  or the final Altar completed with fewer than 30 turns left puts the timer back up
  to 30 (at Normal; 30% of the timer: 20 Quick, 45 Epic, 90 Marathon). It is a floor and not an
  addition: one completed earlier changes nothing. It does not work for one who cannot win by it (a
  vassal, the demonic side alone), and works once for each civilization and wonder, so razing and
  rebuilding a Tower cannot hold off the end. A captured lifeboat gives no time: the last turn still
  decides (below).

## Left as it is on purpose

- **The last turn decides.** A lifeboat captured on the final turn of the timer counts for its
  captor, even if another civilization held it for the 99 turns before. Not to be solved.
- **Carcosa goes to whoever takes it from the Infernals first.**
- **The Elohim can drain the counter without limit.** The drift and the other civilizations'
  actions are what oppose them.

## Considered and dropped

- **A compatibility map of victories** (several victories that can coexist or not, with a
  countdown started by the first one completed). Replaced by this simpler ending.
- **Two risen cities,** and a number of them scaled to the player count. One Carcosa, plus the
  lifeboats players build.
- **A lifeboat that shelters the holder's allies** (a garrison inside, with a cap). Only
  holders win.
- **Holding a lifeboat for the last ten turns,** or a hidden end to the timer, against the
  last-turn capture.
- **The culture lifeboat passing to the next most cultured city** when razed.
- **The cultural victory before 100** (three Legendary cities; dropped 2026-12-13): out of
  reach by a factor of ten once the counter reached 100 by turn 300, and a solitary win of the
  kind the lifeboats replaced.
- **The Tower and the Altar as outright victories** before 100.
- **A religious lifeboat** (a holy city whose faith reaches a share of the world).
- **Special angel and demon conditions:** the Mercurians winning by killing Hyborem and
  outscoring the Infernals; the demons needing to outscore the angels' team.
- **A prophecy of omens** to drive the counter. (A turn by which the counter is forced to 100
  was dropped here too, and came back as the doom clock.)
- **Razing a lifeboat taking several turns.** Carcosa cannot be razed at all; the other
  lifeboats have no protection.
- **Carcosa under a neutral (barbarian) garrison, razeable after 30% of the timer, and the
  demonic victory at the last lifeboat's razing** (the first rules, 2026-12-06 to 12-08). With
  the Infernals holding Carcosa, razing it at once would have won the demons most games; with
  it unrazeable, the demonic victory moved to the timer's end.
- **The option without Hyborem and Basium** (FFH2's "Compact Enforced"): removed 2026-12-08.
- **All vassal oaths ending at 100,** and the further vassal ideas (a seat earned by
  contribution, the vassal as heir, absorption, a pledge to a contender, a "survived" result
  between winning and losing).
- **Rolled perks keyed to the counter** (docs/ROLLED_PERKS.md): perks stay on turns 100, 200
  and 300.

## Open

0. **Reaching the turn limit without Armageddon** (the Elohim's win, shared with the highest score
   since 2026-12-23) needs the counter lowered by more than the clock and every other source raise
   it, for the whole game; what in the game lowers it today is a few single effects, so the result
   needs a repeatable way to lower the counter.
1. **The AI** plays the ending after 100 (docs/AI.md, "The Armageddon ending") and, since
   2026-12-14, prepares a lifeboat of its own when one is within reach (docs/AI.md, "Victory
   pursuit": the towers and the Tower of Mastery, the Altar's stages with its Great Prophets and
   the final altar, a city's culture for the culture lifeboat). In 24 Quick games of six
   civilizations: the Tower tried by 11 of 144 civilizations and built by 5 (under the tower
   rules of 2026-12-14, two lesser towers of 800 hammers and two spheres each: 8 and 1); the
   culture lifeboat bid for by 5 and won by 2; the Altar's first stage made by 20, its second
   by 4, the final altar by none. What holds each back is in the numbers there and is the rules' as much
   as the AI's: the Tower of Mastery and the final altar are a hundred turns of a median AI
   city's production against a timer of 67, a game sees two Great Prophets in all, and no city
   is Influential by 100 without effort in 23 games of 24. Not done: it never completes
   Hyborem's Contract, and does not cross the sea for a lifeboat it has no land route to.
2. **The bonuses of the Tower and the Altar:** ruled 2026-12-13 ("The lifeboats within
   reach"). Still open: a wonder finished after 100 costs no +20 (the counter no longer moves),
   so the bonus is the only reason to finish one earlier. Considered for the Tower and not
   taken: a gate from its city to every mana deposit on the map; a strike on the enemy's rear
   row before every battle of its owner's.
3. **Hyborem's Contract:** ruled (see Winning). Its cost of 800 is a first value.
4. **Carcosa's bridges:** built as up to four, one tile wide, to the nearest landmasses of 20
   tiles or more within 8 tiles; ships pass through a bridge tile. Narrow bridges favour the
   holder strongly.
5. **The timer's length:** whether it also scales with player count.
6. **Tuning:** the Elohim's draining against a world that raises the counter; the size of
   Carcosa's garrison.

## As built: the choices not in the rulings

- **The numbers.** The timer is a sixth of the doom clock (100 turns at Normal, 67 Quick); the
  turn limit is the doom clock plus the timer (700 at Normal, 469 Quick). Carcosa has
  population 6 and a garrison of 8 of the best defender among the ordinary land units a
  living civilization can train when it rises (not a hero or a limited unit, nothing only
  summoned or loosed by an Armageddon card; until 2026-12-07 it was the strongest unit that
  had ever existed, often a Horseman or Acheron), the Infernals' units, and is revealed to
  everyone. The Infernals given it are the first living Infernal player; a new one (when none
  lives) knows the world's techs, is the AI's, is at peace with the barbarians and at war with
  nobody, and holds only Carcosa.
- **Carcosa's site** is chosen when it rises, as far from the capitals as it can be: open sea
  two tiles from any coast, near a landmass; else any water; else unowned land; else owned land.
- **A lifeboat is a place.** The Tower's and the final Altar's cities become lifeboat sites
  when the wonder is built and lifeboats at 100; a captured lifeboat stays one; a razed one is
  gone. Lifeboats can change hands by any means cities can, trade included, but come to a
  civilization that wins only the demonic way by conquest alone (`Game::player_barred_from_lifeboat`).
- **A vassal's lifeboat counts for its master**, unless the vassal wins only the demonic way. A
  lifeboat held by the barbarians counts for nobody. When the timer runs out with no mortal
  holder, the demonic side wins; with no demonic civilization alive either, nobody.
- **Hyborem at 25** arrives on unowned land far from the capitals, at war with nobody. With
  the counter switched off
  by its option there is no Armageddon, and the turn limit decides.
- **The turn limit** without Armageddon: the Elohim win if they are in the game and not a
  vassal, and the highest score among the others wins with them (ties win together; the owner,
  2026-12-23).
- **Razing one's own city** (the Infernals, the Republic of Ash, the Sheaim, the Contract's
  civilization): not the last city, never Carcosa, not with city razing off.
- **The victories are tested when the timer runs out** (at the end of the game turn): the mortal one,
  then the demonic one if nobody won. The Endless Winter is tested when its own clock runs out,
  before them if both fall on one turn.
- **Auric is one unit.** An illusion of him does not count. Lent to a crusade he still serves his
  lender. (`Winter::auric`, handed on by `unit_convert`.)
- **The late lifeboat** (`Game::armageddon_respite`; `Armageddon::respites`, save format 108): the
  timer's length grows, so what is measured from its start does too.
- **Games saved before the Endless Winter** (format 106 and older) load without The Draw. An Auric
  who had already ascended in one has no winter.
