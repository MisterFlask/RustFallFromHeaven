# AI log: AI changes, what the games showed, what was kept

One entry per AI change or rules change the AI answered, newest first: what it was for, what the
games showed, and whether it was kept. A failed attempt is recorded so a later one can start from it
instead of repeating the idea. AI changes are checked for their local effect over many simulated
games, not by the win rate, and a conceptually right change that cannot be shown to help may be kept
on judgment (CLAUDE.md, "AI changes"; docs/AI.md, "How AI changes are checked"; the owner's
decisions). Entries keep the numbers and the rules of their day; a line starting "**Since:**" says
where a verdict was later reversed or its subject removed.

Until 2026-11-03 this was a log of changes that did not move the win rate, an entry was required
before every revert, and each answered three questions from the games themselves (counts with
`ffh stats --detail`, per-checkpoint paired comparisons, `FFH_AI_TRACE` replays), not from the idea.
Many later entries keep that form:
1. **Why it made sense**: the mechanism and the evidence that it was missing.
2. **Why it did not move the win rate in the games**: what actually happened when it fired --
   how often, when, what the units or cities did, what it cost.
3. **What it implies**: the correct version of the improvement, the generic gap underneath, or a
   balance verdict when the content itself is weak in this game.

Older failures are recorded where they were measured in docs/AI.md ("Looked promising on development
seeds, failed on fresh ones" and the "Tried, not kept" notes of each section).

## The followers of the Order restore seals (2027-01-02, kept)

With the rules (docs/ARMAGEDDON_EVENTS.md, "Prophesied Heroes"). They always wish a seal restored, and keep one seal
squad for it, as the Elohim do (`Game::doom_stake`, `doom_sites.rs`); the demonic-only civilizations among them go on
breaking. Only checked in built situations. Few empires follow the Order (3 of 16 good ones in eight games), most of them
late, so it will show seldom. The AI does not choose the religion for it, nor count Demon Slaying when it picks units.

## The doom clock alone moves the counter (2027-01-02; a rules change the AI answered)

The owner's rulings of docs/COUNTER_SOURCES.md. What the AI lost: the routes `HoldBack` and `Outlast` with
`counter_at_limit` (never chosen in any game), `turns_to_100_likely` (now `turns_to_100`, which is exact) and `order_eta`, which
told the two apart. `doom_sites::due_in` is exact too. What it gained: `own::seal_ritual` in place of one Elegy or
Hallowing a game.

The exact clock is long: at the start of the game it asked every civilization for culture bids 400 turns ahead (a test
showed it). `culture_bid` now waits for the last third of the clock, which is as far as the old estimate ever looked.
The Tower of Mastery and the final Altar have no such limit, so more civilizations may go for them, and earlier: not measured.

Seven whole Quick games (Standard, six civilizations, seeds 1-6, seed 4 twice) followed the clock exactly. Seeds 2, 3, 5 and 6 ended with the
timer on turn 468, seed 4 on 488 after a fight for the last seal, and seed 1 by the Endless Winter on 192. The rituals
are rare: in six small games with the Sheaim and the Elohim one Elegy was made (turn 205) and one Hallowing (290). They cost 402 hammers at Quick, and a seal
fails for 20 turns.

## The counter's lesser sources are gone (2027-01-02; a rules change the AI answered)

With the rules (docs/COUNTER_SOURCES.md, which has the measurements). The AI no longer prices what these did to the
counter: `magic::sanctify_value` lost its 10 points for City Ruins or a Graveyard, `grand_plan::faith_bias` no longer
has `HoldBack` and `Outlast` shun the Veil and the Overlords, and event choices have no counter term.

The two estimates of the rise were checked and kept (and went the same day, above). `victory::turns_to_100_likely` counts on a third of
the clock's turns: what was left was 0.24 to 0.49 of them at the median from turn 60 to 200 at Quick (0.25 to 0.39
before), and 0.28 to 0.48 at Normal. `grand_plan::counter_at_limit` takes the clock for 57 of the 100 points: it is 55. Both
must change if the +20 of the Tower of Mastery and the final Altar goes, or the clock's rate does.

## Social Order's courts (2027-01-02, kept)

With the rules (docs/PORTING.md, "Five Cultural Values with a use each"). A Courthouse or Basilica the city has counts
at what it gives; one it may build, at half, as Magocracy's Mage Guilds. The +50% defense counts as a building's: six
times as much in a city with a threat near.

In 11 saved empires of the Order the AI now picks it in two of the three where it was legal and the choice open (the
third runs Crusade). Forced there against the best other civic (30 turns, six seeds each, the last 20 turns): 5 cities
against Scholarship, production 34 to 22, commerce 83 to 77, research 156 to 163, culture 28 to 36; 13 cities against
Nationhood, production 154 to 159, commerce 383 to 352, research 403 to 313 (294 to 527 by seed), power 1537 to 1600.
The 13-city empire chose 12 Courthouses in 30 turns.

In eight whole games (56 empires) it was run for the first time: by one empire, from turn 200 to the end. Only three
followed the Order, all late. That one built a single Courthouse: a weak empire of 8 cities with 17 choices of
production in 35 turns, most of them Markets and Walls.

## Five Cultural Values (2027-01-02, kept)

With the rules (docs/PORTING.md, "Five Cultural Values with a use each"). New in the AI: Liberty's free Bard counts
its Great Person points too, Pacifism's points count at each city's whole modifier under the civic, Consumption counts
the luxuries each city has, and a luxury is worth its gold in a trade while it runs. Social Order's cheaper cities and
Theocracy's earlier technology needed nothing.

Eight whole games before and after (the same seeds, 56 empires; share of turns, then of turns after turn 200):
Pacifism 4% to 25% (0% to 6%), Consumption 12% to 18% (28% to 28%), Liberty 9% to 11% (36% to 42%), Scholarship 9%
to 6% (24% to 10%), Nationhood 24% to 14%, Social Order 0% in both. Theocracy went from 14 empires, the first on turn
164, to 33, the first on turn 96.

Scholarship doubled its research and was run less, so the civics were forced from saves at turn 220 (40 turns, the
last 15 compared). Ten runs that gave up Liberty for another civic made 13% less production and commerce (2 to 23%)
with the same research, and Scholarship in place of the pick had 66% less culture: the preference for Liberty is right.
The Scholarship, Consumption and Liberty of one empire were otherwise within the noise of each other.

Social Order is valued as it is: in 11 saved empires of the Order its cheaper cities were worth 1 to 34 gold a
turn, where Consumption's luxuries paid about 27 to 45, and few of their cities were short of happiness, the rest of what it gives.
It was the best legal choice in one of them, on turn 160.

## Dominions: what a city handed over still brings (2027-01-02, kept)

With the rule (docs/PORTING.md, "Dominions and Tributaries"). `city_plans` priced a city handed to a vassal at 10% of
its gold and research, the tribute. A Dominion pays none, and its research is ours, so the price is now the city's gold
and research at the share a Dominion's AI makes as research (`dominion_research`). Measured in 12 games of 300 turns
(seeds 1-12), 15 Dominions, 561 Dominion-turns: research was 82% of the gold and research they made, and the slider's
median 90% (a small realm has few costs), so the share is 80%. Those games were played with a guess of 60%.

A Dominion's research was a median 19% of its master's whole rate in them. Thirteen of the 15 were formed of one
captured city and two of three cities of the master's own, nearly all after turn 200. Not priced: the palace a new
Dominion gets, which makes a lone city's research more than the estimate. A Dominion's AI chooses no technology; its
slider and its savings are any AI's. Not judged against the rules before.
## Three governments (2027-01-02, kept)

With the rules (docs/PORTING.md, "Three governments worth their technologies"). In saved games at turn 220, 31% of the
cities of empires with a state religion had it alone, 6% had others beside it, and 62% did not have it; an empire had
1.4 Mage Guilds and worked 0.3 mana tiles. So an AI that only read what it has would seldom use either civic.

- `empire::city_value` prices what a civic could give: one faith in full where it holds and by half where a missionary
  or an inquisitor can bring it, a Mage Guild the city may build and a mana tile it may work by half.
- `one_faith.rs` (new): while one faith pays, a city that reaches cities to convert makes a Temple where no Temple
  serves them, then missionaries (one, and one more for every three such cities), and one priest is trained and sent
  from city to city to cast Inquisition. It spares a city with another religion's wonder. The step is the governor's
  (`governor::decide`) as well as the ladder's.
- `governor_tile_commerce` and the citizens count a mana tile's research, and the building values the Mage Guild's.

First tried as a bonus on the value of the missionary that `production::missionary_home` already sent: in 45 turns from
saved games it converted almost nothing. A missionary needs a Temple in the city that trains him, hardly a city had
one, and nothing asked for it; and a governed city never takes an ordinary building from the ladder. With the step
above, 35 empires made to run Theocracy for 45 turns from turn 160 went from 39% of their cities with the state
religion to 51%, and from 36% with it alone to 43%. Most of them lacked Priesthood then, so few had an inquisitor.

In 8 whole games before and after (56 empires, the same seeds), Theocracy went from 0 empires to 14 and from 0% to 10%
of the turns after 200, Magocracy from 10 to 19 and 3% to 11%, Republic stayed at 25 to 27 and 17% to 15%, and
Aristocracy fell from 40% to 25%; 32 inquisitions were cast. The median empire got to Theocracy at turn 245 of about
275. From turn-220 saves played 45 turns on, giving up the government the AI had picked cost output (production and
commerce) in all 12 trials of the three: Magocracy 19% (3 empires), Theocracy 10% (5), Republic 9% (4).

## Rushing with population (2027-01-02, kept)

With the rule (docs/PORTING.md, "Slavery's rush turns food into production"). The AI rushed only at the happiness
limit, once the last rush's anger had passed: in 7 games 65 rushes by 49 empires, over half of them through the city
perk, and about one in 8 turns under Slavery. `rush_gain` no longer reads the anger: it sets the production against the
work the citizens would do until the city has regrown as far as it can. So a city near its limit rushes each time it
regrows, and one with room keeps growing. The perk is priced by the city's surplus food (`specialty::value`).

Checked at 24 saved empires (turns 90, 160, and 220) played 45 turns on. Pricing a citizen's work in full, rather than
net of the food it eats, left about 10% more population and no other clear difference, so it was kept. Made to run
Slavery from the first turn, 20 empires rushed 0.4 times per city per 10 turns and made 15% less production and commerce (4 to 24%
less, rushed production counted) than with the civics the AI chose.

## No favorite civics (2027-01-02, kept)

The owner removed the leaders' favorite civics (docs/PORTING.md, "No favorite civics"). `civic_value` added
`empire::switch_gain` for one, so a favorite won any close choice and was adopted on a tie. Not measured: the order
was about the rule. Entries below that name a leader's favorite describe the game before this.

## No civic upkeep (2027-01-02, kept)

The owner removed civic upkeep (docs/PORTING.md, "No civic upkeep"). The term is gone from `civic_value`, the
finance state, and `civics_due`, which now compare only what a civic does to city maintenance and unit support.
`trait_value` prices Organized by the city maintenance it saves.

## The Labor civics (2027-01-01, kept)

The owner gave each Labor civic one use and Conquest a price (docs/PORTING.md, "The Labor civics each have one
use"), and ordered that the AI stop taking Military State automatically. What the AI prices now:
- **Military State without its outright.** `COMMISSION_OUTRIGHT` is gone; the saving is a term at the gold weight,
  times `COMMISSION_GROWTH` (175%). Three earlier attempts without it were not kept: the civic lost to the XML weights
  of the other Labor civics (none has one now), and one turn's saving understated it (15.3 gold a turn at the first
  firing against the 26.6 the curve cost over the next 25 turns, hence the 175%).
- **Slavery.** `rush_gain` is the hammers a citizen gives less the work of the one the anger idles, only at a happy
  cap with food to spare, where the citizen grows back and would be angry; `rush_value` is that gain each time one
  grows back, and `hurry` spends citizens on anything where it is positive, not only on what is urgent.
  `enslavement_value` is the workers a slave saves, as many as the land still needs, at a battle won over a living
  enemy every 100 soldier-turns (211 games had a kill in 64, beasts and undead among them).
- **Guilds.** `city_value` counts its buildings, and the value of each such building holds what the civic adds, so an
  empire under Guilds wants more of them.
- **Conquest's -25% and Arete's +40%** count on the building or ritual a city makes at the review, as Conquest's +25%
  does on the unit.

## The new Economy civics (2027-01-01, kept)

The owner gave each Economy civic one use (docs/PORTING.md, "The Economy civics each have one use"), so
`empire::city_value` prices what they do now: Agrarianism's cheaper growth by the citizens it brings sooner
(`valuation::civic_growth`: nothing at a cap or without a surplus), Mercantilism's food and happiness as any
civic's, and its slots by what a specialist gives over the worst jobs worked (`slot_value`), with Great Person
points. Conquest's +25% counts, as before, only in the cities that train a soldier at the review. The governor
keeps as much food for growth as it would without Agrarianism, or it would spend the cheaper growth on other
yields.

## Feast at half the experience (Calabim, 2027-01-01, kept)

The owner halved a Feast's experience (docs/PORTING.md, "Calabim: weaker vampires"). `feast_value` asked for 3
experience or more, which would now take a city of 8; it asks for 2, so the AI still Feasts in the cities of 6 or
more it did before, for 100 or more where it was 150. No games were measured.

## The audit of the whole AI (2027-01-01, kept)

Sixteen readers each took a part of the AI (or the baseline's eight games) and looked for faults; a second reader tried to
refute every finding against the rules. 92 findings: 88 stood, 4 fell. With 10 more that the second readers found, 98 were
fixed in seven lanes, one of them in part. Each section below is one lane's account, with what to watch.

**Checked in games only for something massive:** the autopsy on seeds 1-8 (6 civilizations, 300 turns), before -> after.
Nothing broke: cities, population, techs by turn 100, 150, and 200, gold, and time per turn stay in the same range.

| | before | after |
|---|---|---|
| cities lost to civilizations | 213 | 265 |
| of these empty / outclassed / army away / thin | 49 / 113 / 46 / 5 | 62 / 124 / 67 / 12 |
| cities lost to barbarians | 21 | 14 |
| battles | 5846 | 6294 |
| games ended by a Mortal victory / at the turn limit | 5 / 2 | 2 / 5 |

Eight games cannot tell these from chance (the count of captures has swung as much between other builds). **To watch:**
cities lost while their army is away, and whether the ending is now harder to win, as armies march on lifeboats from
farther off.

**Not fixed:** a siege of a barbarian city that stays short of its force is still never given up (it needs a saved counter).

### Armies

**Stacks that did not look up.** A hunt, a walk to defend a city, gathering and the way home were orders of several turns, and a group on such an order is asked nothing until it ends. They now go one turn at a time, as the campaign's marches do; where the stack is heading is saved with its group. A traced game showed the price: a stack beside a barbarian city went to and fro for 40 turns, because the odds read from two tiles off were better than beside it. A stack on its way home now leaves barbarian cities and held lairs alone until it is there.

**Cities.** One besieged city, however far, kept every stack from other cities in peril. Lions on a den beside a city counted as a siege and held armies inside. Stacks about to march off counted as the city's defenders. A hero in an empty city became its garrison for good. All four are corrected; the garrison is now the stack's weakest real soldier, not a hero, an engine or a summon about to vanish.

**Attacks.** A hero leading siege engines lost his attack, since the whole group's order became a bombardment; the engines now fire first and another unit orders the battle. The hunt holds a badly hurt stack to the stricter bar and no longer reads hidden units. An operation's target that stands empty is walked into. Stacks no longer gather on land a raid war closes to them.

**The ending.** No army set out for a lifeboat or the Endless Winter's city more than 15 turns away. The march may now take the ending's clock less 8 turns.

**Barbarian cities.** Production stopped at 10 attackers while the operation waited for more. It now trains what is missing, up to 4 units beyond the force. Giving up a siege that stays short is not done: it needs a saved counter.

**To watch.**
- Stacks turn round more often: in two traced games (seeds 5 and 7, 150 turns) about 65 returns to a tile just left, against about 20 with most of the fixes off. Those looked at were mostly chases of moving raiders, and an operation switching between gathering and marching while a city of ours was in and out of peril.
- The odds still differ between afar and beside a city, probably because the forecast from afar forms fresh squads (not confirmed). A stack can still walk out, decline, go home and try again. Making the two forecasts agree is the real cure.
- Win rates and the time of the extra decisions were not measured.

### Crossings by sea

Crossings that were forgotten. A stack that left for a city across the water was known as crossing only while its first unit sat in a boat. Once its way led over land or an island, or a water walker led it, the next stacks did not count it and it took other work. It now keeps its target until it arrives; on land it turns aside only for bad wounds, a city of ours in danger or an enemy warship near. A stack with one unit out of moves also lost its target at the end of the turn; it now keeps it. In a played game (seed 8) such a stack went on and landed beside the target city.

Forces that waited in port for good. Stacks short of the needed force had no limit to their wait. Now, when no soldier of the force is younger than 15 turns, it leaves if its chance is at least even; otherwise its stacks go back to other work. Soldiers already aboard the ships count, and an army put ashore as too weak is not boarded again the next turn.

Armies picked up elsewhere. A ship that took a stranded army aboard could land it alone beside the target. It now takes it to the staging port unless the whole force is aboard. A fleet drops its target once its army has landed, so the next army it takes aboard goes home too.

Relief stacks on islands. The go-home rule sent a stack on an island to the nearest city, even when it was on its way to relieve another. It now goes on to the city it was sent to.

Groups stuck at sea. A group in boats without a way home stood still every turn. It now tries more cities, then the nearest shore. A land group at sea out of range may cross any water to come back, as ships could. This is in the AI's path rule in ffh-core; no rule of play changed.

What to watch. A force that keeps growing slowly still waits (seed 4: 27 turns with 15 to 18 of 27 units), because each new soldier restarts the patience; so does a full force the forecast gives no chance. If that looks bad, limit the whole wait. The end-of-turn change covers every group with a unit out of moves, not only crossings. The landing on the nearest shore and the picked-up army rule were checked only by tests. Leaving at an even chance and turning aside have no test. No win rates were measured.

### Empire turns, threats, and prices

**Empire turns skipped.** The AI makes its empire decisions on the first call of its turn, and took any unit with moves used as proof of a later call. The rules start a unit a move short under a Blizzard or in an enemy's Forest Paths, so one such unit cost the AI its whole empire turn. The audit saw this in games, early in wars with the Forest Paths holder. `units::spent_moves` now asks whether the unit spent moves itself, and `Ai::first_call` uses it for civilizations and for the crusade and horde Hosts. Watch: after a mid-turn resume with a fresh AI, a unit that walked onto such ground with exactly one move reads as fresh.

**Who threatens a city.** Raid-war enemies may not attack a city, and a seal's guards never leave their site, but both were forecast as taking cities. `forecast::raider` now leaves both out. Seal guards are also out of the local threat and the barbarians-near test, endanger only their own tile, and lose the fourfold raider weight in a trade. Raid-war enemies still count as a force nearby, so `peril` can still fire for them. Watch: a raider that escalates and attacks on the same turn, and guards turning raiders when an event ends. The sortie test still counts guards.

**The hold forecast.** Reinforcements counted one turn late; they now count from the turn they stand in the city. A city with nobody left in it read as safe and kept its ritual locked; it now reads as falling unless help comes in time. The ledger's `holds2` and `holds3` answers shift with this (docs/CALIBRATION.md).

**Ships and the danger map.** Enemy warships made land up to four tiles away dangerous, so workers fled. A ship now endangers only water, canals and raised bridges. Soldiers aboard count by themselves, and the Arcane Barge still threatens the shore. Land units still make water dangerous.

**Prices.** The Infernals' army is free while they hold Carcosa, but the AI priced each soldier on the full upkeep curve and refused to train. The price is now 0; their valuation of Military State still ignores the free army. What commissions save counted goblins as whole soldiers and included volunteers; it is now the difference between two of the rules' own tallies (`Game::player_soldier_tally_with`). Deterrence divided a shortfall in promoted power by a unit's bare type power; it now uses a new unit's starting power, so the Doviello ask for fewer defenders and the Clan for more.

All of this was checked with constructed situations; no games were played to measure it.

### Peace, deals, councils, and wars

Checked by situation tests only; no games were played.

*Peace.* In a war of conquest that was lost or 80 turns old, the AI accepted any treaty, whatever it had to give: its treasury, maps, even a declaration of war. Only the bare treaty goes by rule now; anything else it gives is weighed. A war it was ordered to fight no longer ends that way. Humans were offered peace in wars the AI would not sell to another AI; both now use `seeks_peace`. A refusal names the lifeboat when that is the reason, not the Endless Winter.

*Deals.* A demand for a declaration of war skipped the checks a paid one passes; both now go through `war_refusal`. War bribes named the enemy fondest of us; they now name the one the bribee dislikes most. Many resource offers to humans were dropped by the AI's own fairness check. They are now made at a price it would sign, about three quarters of the resource's worth to it or more. No open borders with a team it prepares a war on. A resource sold for gold is no longer ended as an unpaid demand.

*Wars.* The Infernals took a raid war with a lifeboat's owner for the war itself, and any other war put off the declaration on owners. Both are corrected. An enemy capital whose holding forces a capitulation is not razed. A capitulation that is due is put off for the last two cities for 10 turns, longer only with an operation under way.

*Councils and crusades.* Refusing a call was priced at 150 gold plus 40 a city, against some 20 turns of anger in every city. The price is now the work of the citizens it would idle, plus 150 for the membership: near nothing with happiness to spare, high at the happiness cap. The exact obligation is always weighed. A member votes on a war resolution by what its own answer would cost, and wants none it would refuse itself.

*Watch:* human players should see more resource offers and fewer peace offers. Council crusades should be joined more often by civilizations at their happiness cap, refused more by those below it, and voted for less. Watch whether armies lent this way leave homes too weak, and whether the Infernals spread themselves too thin over several wars. The 10 turns, the three quarters and the 150 are first guesses.

### Production, research, the culture bid, and rituals

**Production.** Cities with nothing to build always made gold, because gold won the tie with research. They now make research once the slider is at its top, no gold is lost without the processes, and the reserve is there. Facilities are no longer built for units the city refuses to train or that come by upgrade only. Missionaries are trained only for cities of ours they can walk to, and set out for ones up to 25 turns away. A governor's queued ritual no longer counts as a free choice. Watch: gold reserves late in the game.

**Economy and research.** Civic upkeep is charged with inflation, like the other gold terms. The current tech's bonus no longer counts as the general research rate, which had moved the value of religions and the grand plan's horizon. The defense tech is returned before scoring, since other goals could add up to more. Hidden barbarians no longer raise research pressure. An empire bankrupted by preparing a war now disbands, down to the army the war needs, and field units are bought at the rush rate only when one more is affordable. Watch: wars prepared and then not declared.

**Culture bid.** The bid came and went every other turn. The review blamed the bid's own slider. A replay of seed 1 from turn 131 showed a larger cause: two civilizations were bidding, and each gave up when the other raised its slider and returned when it eased. A rival that may bid too (Drama known, can prepare a lifeboat) is now counted at what a 40% slider gives it, so the better one bids, and a bid under way is kept down to four fifths of the mark. Culture goal changes in 250 turns went from 32 to 16 (seed 1), 40 to 10 (seed 3) and 48 to 2 (seed 6), with all of this lane's fixes in. The estimate also follows the rules now: the Culture specialty's half is counted, and the culture modifier is not applied to the process. The bid is due when we count on the counter reaching 100, so guards come in time; goals are still ordered by the whole clock. Watch: fewer civilizations may bid, as a rival bound for a Tower is also counted at its most; a gold shortage or anarchy can still drop a bid for a turn.

**Rituals.** A ritual was protected only once it had production, so on its first turn the army's unit went ahead and the next turn's emergency deleted it. It is protected from the turn it is ordered, unless the city is in danger. Divine Retribution counts only enemy demons and undead on revealed land that are not hidden.

### Settlers, workers, scouts, and raids

**Settlers.** The risk of a site was the danger on the straight line to it. A settler set out round a mountain or a bay, met danger it had not counted, turned back and set out again. It now uses the way the path finder gives; on its way it counts only where it stands, where its turn ends, and the site. A waiting settler also took more escorts every turn: now two in all. Its escort could stand behind a long building, or in a governed city behind the next wonder. It now goes to the front of the city's own orders once the settler waits, and is an empire order in governed cities. A wonder ordered there before the escort still comes first. Watch: settlers that wait longer in a city because the whole way counts.

**Workers.** An AI worker set out for a job, ended its turn in an enemy's reach, fled home and set out again. It now takes another job, or stays until the danger passes. Build times ignored work already done and the worker's real rate; both count now. Roads and network-only automation no longer react to resources the player has not revealed. The safe-automation option, which nothing could set, is no longer read. Watch: workers standing in a city beside a lasting danger. In one 150-turn game (seed 2) the longest such wait was 9 turns in all.

**Explorers and missionaries.** A human's automated explorer had a move of many turns and walked on into enemies. It now goes a turn at a time like the AI's own, never to a plot an enemy can strike, and several share the goals out. Explorers no longer pick goals on land known to be closed by a raid war; with nothing else to explore they wait instead of becoming soldiers. A second missionary no longer walks to a city another is on his way to with the same religion.

**Raids.** An army that kept a city invested could choose a raid, was refused the move and lost its turn. It now chooses none and is not made a raid war's party. A party whose target failed on enemy land chose another city and walked back and forth. It now takes another only within a turn's walk, else goes home. Watch: parties that go home early, and one that, back on our own land, chooses the same city again.

Seen in the seed 2 game and not touched: a stack alternating between Idle and Intercept beside a border, and two besieging stacks moving between two plots.

### Spells, cards, civilizations, and raid-war sites

**Content audit: spells, cards, civilizations, raid-war sites.** Found by reading the code and checked with built situations, not in played games.

**Spells.** The Adept keeping a Wall of Stone was valued with the wall standing, so it left for the next city and the wall fell. It is now valued by what the city would lose. Two casters no longer set out for the same city's building. Battle summons (Death I and II) no longer count as softening before the battle. Units hidden by stealth draw no spell and block none; a cast that would start a war on a hidden neutral is held back.

**Card rituals and the Bazaar.** A ritual queued behind an empire order never started, yet counted as under way. It now goes to a city where it is built next, and the governor's fillers no longer go ahead of it. The Bazaar of Wonders likewise passes over a city an empire order leads.

**Card units.** Familiars walk to a caster of their own and leave other stacks for it. Cairn Golems are trained only for a Cairn, one for each foreign city, and never leave a city undefended. Powder Charges, Maskers and Bastions no longer join a garrison. Under False Colours the largest group strikes, and the odds count only that group.

**What we know.** The cards' counts of enemies, resistances and enemies near a city leave out hidden units; the first two also leave out units on land never seen. Trading Posts ignore resources not yet revealed.

**Civilizations.** Loki is no longer sent into the Arena. A Caravan in a city whose route does not repay goes to one whose route does.

**Raid wars.** Stacks were sent to doom sites and wild gates on a raid enemy's land, refused, and held there every turn. Such sites are now skipped and the stack stays free; one stack is sent to each site.

**To watch.**
- Powder Charges, Maskers and Bastions may wait in a city when no group of three army units forms.
- Familiars may walk alone to reach a caster.
- A Cairn Golem trained in a city with no other soldier waits until one comes.
- Casters stay longer in cities whose buildings they keep, and each such keeper costs one copy of the game a turn.
- A seal squad whose way is closed by a raid war now stands down instead of waiting, and forms again later.
- False Colours may fire less often, since one group must be strong enough by itself. It still asks no battle forecast.

## Three techs allow the Ascension (2027-01-01; rules, kept)

Any one of Religious Law, Mithril Working, and Sorcery allows it (docs/PORTING.md). The Illians' plan still heads for
Religious Law, whose way has The White Hand, The Deepening, and nearly Drifa, and `ritual` builds the Ascension as soon as
any of the three is known. `own::needs` counts each tech as a piece of own content until one is known, then none.
Tested on built situations; not measured in games.

## Trading Posts pillaged (2026-12-31, kept)

The rules let the Trading Post alone be pillaged. A stack that stands on an enemy's post pillages it
(`plunder::pillage_here`), and a spare one with nothing to raid walks to a post within 2 turns (`plunder::post_walk`),
whatever its gold: what it takes is the enemy's claim. Tested on built situations; not measured in games.

## No pillaging (2026-12-31, kept)

The rules lost it (docs/PORTING.md), so the AI's uses went with it: the stacks' pillage on their way and beside a raid
(`plunder.rs`), the warships' and barbarian ships' of sea improvements, and the Hosts' and the Horde's. A Host or a
Horde squad beside a city it cannot take raids it instead (`raids::host_raid`); a Horde squad no longer stops
on its way to its city. Not measured in games: no choice was left to compare.

## Raids weighed by what they pay, not by trait (2026-12-31, kept)

The owner: the AI should weigh costs and benefits, which take in the traits by themselves, not hold logic for named
traits; the lesson of Aggressive. The Raiders trait was named in how far a stack went to raid, in who went early, in
who pillaged, and in who declared raid wars; the Council of Esus and the Doviello had entries of their own. All of it is
gone (`plunder.rs`, `diplomacy::declare_raid`; docs/RAIDS.md, section 9; docs/AI.md, "Raid wars"): a trip is worth its gold
a turn, walk included, against the stack's cost, and a raid war its take against two turns of our commerce by the target's
power. With it raids pay double (`RAID_GOLD_PERCENT` 200, docs/PORTING.md).

**An exposed fault, fixed:** a surplus stack already raiding its operation's own target was sent off to raid another
city. It now goes on with the raid.

**Measured** (the 9 games of the entry below; per civilization, before -> after):

| | raids started | raid turns that paid | raid gold | raids ended by a move order | raid wars declared | cities lost to civilizations |
|---|---|---|---|---|---|---|
| ordinary leaders (48) | 3.0 -> 3.3 | 4.1 -> 5.7 | 46 -> 125 | 1.9 -> 1.0 | 0.06 -> 0.73 | 2.3 -> 2.9 |
| Raiders leaders (12) | 2.8 -> 3.2 | 5.7 -> 5.2 | 128 -> 310 | 1.3 -> 1.2 | 1.6 -> 1.3 | 2.4 -> 2.4 |
| the Doviello (3) | 3.0 -> 6.0 | 5.3 -> 11.3 | 183 -> 452 | 2.0 -> 2.3 | 0.67 -> 0.67 | 1.0 -> 1.7 |

Raiders leaders still declare about twice the raid wars of the others, now because theirs pay. Cities taken by civilizations
went from 144 to 182 (201 before spare armies raided): that count swings by this much from game to game. **To
watch:** ordinary leaders' raid wars, 12 times as many as before, and the cities they lose.

## Spare armies raid (2026-12-31, kept)

The owner asked why civilizations raid so little, and for three changes: every AI at war sends spare armies to
raid, Raiders leaders look further, and Raiders leaders may open a raid war beside another war. The rules are
in docs/RAIDS.md, section 9, and docs/AI.md, "Raid wars".

**Where the spare armies were.** The first version sent only stacks in no operation, within 3 turns: 1 such
raid in 9 games. Of the army-turns that reach the end of the job chain nearly all are at peace; those at war stand
far from the enemy (8 and 12 turns: 14 army-turns in 9 games). The idle force is inside the operations: of
the army-turns marching on or gathering against a city at war, about a third (2,174 of 6,747) stood behind
stacks that already held one and a half times the force the city needs or more, 1,001 of them within 6 turns of another raidable
city. So the surplus of an operation raids (`raids::surplus_raid`). Called back at each step of the operation it
raided little; it now stays out until the others hold less than one and a half times the need.

**Measured** (9 games of 7 civilizations to turn 200, the same seeds and civilizations; per civilization, before -> after):

| | raids started | raid turns that paid | raid gold | cities lost to civilizations | to barbarians |
|---|---|---|---|---|---|
| ordinary leaders (48) | 1.6 -> 3.0 | 2.8 -> 4.1 | 35 -> 46 | 3.1 -> 2.3 | 0.35 -> 0.38 |
| Raiders leaders (12) | 2.5 -> 2.8 | 5.4 -> 5.7 | 132 -> 128 | 3.5 -> 2.4 | 0.08 -> 0 |
| the Doviello (3) | 5.3 -> 3.0 | 8.3 -> 5.3 | 189 -> 183 | 1.3 -> 1.0 | 0 -> 0 |

`SurplusRaid` took 497 army-turns, `SpareRaid` 10, and 4 raid wars were opened beside another war. Cities taken by
civilizations fell from 201 to 144; nine games cannot say whether the raids take force from conquest or this
is chance. **To watch:** that, and the Raiders leaders, who gained nothing measurable. Raid gold is small whoever
raids: more raids alone do not make it matter.

## The Sidar fade, and their killed return (2026-12-31; rules, kept)

The owner's request after the leader censuses (docs/PORTING.md, "The Sidar are ghosts"). The rules do the
fading and the Shades without an order, so the AI part is small: Into the Mist no longer waits for units
that are not Hidden (at home they all are), but for an army at an enemy's land, for the turns it fades
abroad (`world_spells.rs`); the Shades come as `UNITAI_SCIENTIST` and settle as great people do; Wane follows
the spell's new level. Not measured in games. **To watch:** settled Shades have no limit, so a long war could
pile them up; enemies' AIs see no field army in the Sidar's land when they weigh an attack.

## Aggressive has no AI play of its own; power counts promotions (2026-12-31; the owner's decision, kept)

An Aggressive leader played as a conqueror (striking at 60% sure, a larger conquest drive), declared raid wars, and
had its war bar lowered by its Combat I once its land was full. In 216 census games such leaders won 14 points less often than
the other leaders of their civilizations, worse in all five. The owner: remove the special case, as the war
calculations should count the edge by themselves. They did not: the power rating took a unit's type alone. Now
`Game::unit_power` counts every promotion, for everyone, and `view::attack_power` and `defense_power` the stats a unit's
promotions change (or a tenth a level, if more). `diplomacy::best_trainable_attack` counts the promotions a new unit
starts with, and `city_best_defense` those the defenders have. Aggressive leaders in the paired games below won 14 of 43
before and 17 after; the pairs carry every change of the day, so nothing is attributed to this one.

## The Amurites, Grigori, Illians, and Philosophical leaders (2026-12-31; rules and AI, kept)

Rules in docs/PORTING.md: studying casters, callings, snow, and a free specialist in a Philosophical leader's first
city. Their AI: the Amurites keep a caster in every city and research Knowledge of the Ether first (without it their
first Mage Guild came on turn 117); an Adventurer takes its calling at once (`units::choose_calling`); the governors count
a free specialist as any other.

55 paired games (fresh seeds 90216-90647 with at least two of the three civilizations, 7 civilizations, Standard, Marches), b47c7da3
against the whole day's work (the Doviello's smaller bonus and the entry above included):

| | Wins before | Wins after | |
|---|---|---|---|
| Amurites | 6 of 46 | 10 of 46 | commerce at turn 150: 1.17 -> 1.28 of the average |
| Grigori | 5 of 32 | 8 of 32 | technologies at turn 100: 0.94 -> 1.19; fewer cities at turn 150 (0.86 -> 0.80) |
| Illians | 7 of 35 | 9 of 35 | production at turn 100: 0.75 -> 1.04; power at turn 200: 0.64 -> 1.11 |
| Philosophical | 11 of 74 | 21 of 74 | Great People by turn 100: 2.35 -> 4.14 (Dain and Cassiel are also in the rows above) |

Citizens who are specialists, free ones included, all civilizations: 7% at turn 100, 17% at 200, 21% at 250. At turn 100 a
civilization has 3.7 specialist places.

## The Sheaim, second round (2026-12-31; rules and AI, kept; still weak)

After the entry below: wild gates call squads; the demonic side fights every lifeboat's owner at once, makes no peace
with one, and marches without waiting for a clear edge; a civilization becomes a vassal only by losing a war; the Infernals get
a legion and a free army while they hold Carcosa, and never arrive on Sea Ice; the Republic of Ash rises on its own island;
the demonic side cannot build the Mercurian Gate.

84 fresh games with the Sheaim (seeds 90216-90431, chosen after the changes), before all of it against b47c7da3:

| | Before | After |
|---|---|---|
| Won by the Sheaim | 4 | 6 |
| Won by a demonic victory (any civilization) | 4 | 7 |
| Lifeboats of others standing at the end, Carcosa aside | 2.43 | 2.46 |
| Games ending with one or none | 15 | 13 |
| Hyborem's Infernals alive at the end | 80 of 85 | 83 of 84 |

The lifeboats still stand: the demonic side goes to more wars and razes no more of them. (These games, and the 55 pairs
above, were played before forced capitulation, below, was merged with them.)

## The Sheaim's gates open in the world (2026-12-31; rules, kept; the win rate did not move)

The owner's design (docs/PORTING.md): a seal the Sheaim break and Worldbreak each leave a wild gate, and
Planar Gates surge once Armageddon begins. It was for their win condition, which needs every lifeboat razed.
A census of 216 games (seeds 90000-90215, 7 civilizations, Standard, Marches, 480 turns, seats balanced
over all civilizations and leaders) had them winning 2 of 84, against 32% for the average. The same 84 games
replayed:

| 84 games with the Sheaim | Before | After |
|---|---|---|
| Won by the Sheaim | 2 | 2 |
| Lifeboats of others standing at the end, Carcosa aside | 2.52 | 2.49 |
| Games ending with one or none | 16 | 13 |
| Cities taken from civilizations | 2.70 | 2.80 |

A game: 0.85 gates at seals (0.69 closed again), 1.23 from Worldbreak, 4.4 creatures before Armageddon and
6.8 during it.

Why (one game traced, seed 90003): the Sheaim were the strongest power, with 58 units gathered, and had 3
lifeboats to raze in 58 turns. War on the owner of one 23 tiles away was declared on turn 256, and the first
stacks came near it about turn 280. The gates call one Minotaur every 5 turns, which waits beside a garrison
of 6 to 13. So the gates harass, and the army still walks.

What the trace exposed, fixed with it: the demonic side made peace with a lifeboat's owner 7 turns before the
end (`ending::no_peace` now refuses it), and it chose its rival by distance from its cities alone
(`ending::rival` counts its gates). It fought one lifeboat's owner at a time until
the second round, above.
## Capitulation is forced by holding the capital (2026-12-31; rules, kept)

The owner's rule (docs/VASSALS.md, section 7) replaces the AI's own judgement of a lost war (half the
enemy's power and three cities down: it gave up). Counted before it was built, seeds 1-16, 6
civilizations, to the end of the game: of 25 capitals taken with cities left to the loser, none was
retaken in the same war, no loser attacked its lost capital, and 4 had no soldier in them. So the AI
part came with the rule: soldiers in the capital during a war, the lost capital as the army's first
target, a bonus for the enemy's, the demand, and no peace for tribute while a hold runs (docs/AI.md,
"Vassal states").

| 16 games | Before | After |
|---|---|---|
| Capitulations | 36 | 15 |
| Cities taken between civilizations | 374 | 464 |
| Capitals among them | 48 | 80 |
| First capitals of a war, taken with cities left | 25 | 42 |
| ... with no soldier in them | 4 | 1 |
| ... retaken in the same war | 0 | 2 |
| Civilizations dead | 23 | 20 |

At its firings: all 15 demands were met. In 9 wars more the capitulation was due but the captor went for
the last one or two cities (`conquer_instead`); 7 of those losers were eliminated. Where a loser of two
capitals to two enemies became "another's" vassal, it was the first of the two to finish its hold. No
civilization escaped to a third.

Read: fewer, later and visible capitulations, more cities fought over. A lost capital is still
seldom retaken: the loser had 21 soldiers to the captor's 52 at the median. The targeting fires (150
turns of `retake_capital`), the force is not there.

## Cheaper Warriors and Slingers, and full squads (2026-12-30; rules, kept)

The owner asked whether squads made it harder to raise an army early. Measured: the hammers of Warriors
that take an AI capital in one turn 75% of the time (assaults staged on flat land, over the capitals'
real garrisons in 16 games of 100 turns, Quick; the last duel build ee8a917d against 7205ae77) were
185 -> 203 at turn 25, 243 -> 201 at turn 40, and 237 -> 203 at turn 50: about the same in all. What
changed is the shape: the first soldiers add almost nothing (a starting squad takes a guards-only
capital 1% of the time; with 1, 2, or 3 more Warriors 11%, 53%, and 95%). Two changes:

- **Auto-sort fills every squad but the last** (docs/ENGAGEMENTS.md, "Squads", has the lab): the AI's
  stack of 4 at a squad size of 3 fought as 2 + 2.
- **Warriors and Slingers cost 20 hammers, not 25** (docs/PORTING.md).

Guardrail (seeds 1-16, 6 civilizations, 200 turns, Quick; base, the sort, both):

| | Base | Sort | Both |
|---|---|---|---|
| Cities taken between civilizations | 234 | 243 | 229 |
| Cities barbarians took | 15 | 13 | 6 |
| Wars declared | 182 | 204 | 185 |
| Eliminated | 18 | 16 | 16 |
| Military units a civilization, turn 25 / 50 / 100 | 4.3 / 5.6 / 15.4 | 4.3 / 5.6 / 15.6 | 4.5 / 5.6 / 16.3 |
| CPU ms a turn | 199 | 186 | 168 |

Read: nothing broad moved. The AI does not turn the cheaper soldiers into more of them before turn 100;
its counts come from quotas, not from price. Massed squads do not slow the turn here (they did on
2026-11-23: "Five wrong uses of this game's own rules", item 4).

## The barbarians split in four, and the Horsemen's attacks (2026-12-30; kept)

The rules change (docs/BARBARIANS.md, "Four factions") moved no pressure: over 24 games to turn 100 (seeds
41-64, six civilizations) the wild units went from 111.7 to 113.7 a game, the wild cities from 7.7 to 7.9; the
animals fell from 10.0 to 8.1 only in games with a Clan or Doviello leader, who now clear dens.

What it exposed: a Horseman, now the Devils', no longer falls in with the Barbarians' bands he meets, and a
lone barbarian attacks on the duel odds of its head, so he threw himself at a city's whole squad and died,
which restores his seal. Over 8 games (seeds 11-18) the Horsemen and the Avatar were killed in time in 7 of 11
events, against 2 of 12 before. A unit an event let loose now decides as a band does, on the battle forecast
(`units::band_units`). The same 8 games after it: 1 of 8
Horsemen killed in time (2 of 8 before the split). The Avatar of Wrath still falls more often (3 of 4, from 0
of 4): he leads squads of his own Ira into cities and dies after winning battles there, which is left as it is.

Seals over those 8 games: 31 restored and 33 broken, from 14 and 50. The Infernals and the leaders with the
Barbarian trait no longer walk past the guards, so the late seals (Hellfire, the Sundering, the Sky Falls,
Volcanic Spring) stay whole until somebody they would hurt restores them. One game of 8 averted Armageddon,
from none.

## The breakers' seal squads (2026-12-30; kept)

The owner asked for the Elohim's squad (next entry) for the Sheaim and the Infernals too. Same 8 games
(seeds 11-18, six civilizations with the Elohim and the Sheaim), one game a seed: seals broken by a unit of
the Sheaim, and of the Infernals (most often born late in the game):

| | Sheaim | Infernals |
|---|---|---|
| before | 5 | 0 |
| squads | 9 | 0 |
| and the two fixes below | 7 | 8 |

(One game differs from the next by more than the Sheaim's 9 and 7 do.) Found by tracing the squads:

- **The Infernals stood beside the site until time ran out** (17 turns in most games): at peace with the
  barbarians, they could neither attack the guards nor act beside them. A rule, so for a human player too:
  barbarians now let whoever is at peace with them break a seal, except the final one.
- **Two stacks of one civilization on a site undid each other's work**: each took over from the other every
  turn and its 3 turns began again (11 turns for a seal of the Sheaim; the Elohim did it too). `begin`.

No game averted Armageddon, as before.

## The Elohim's seal squad (2026-12-30; kept)

**Counted first** (8 AI games, seeds 11-18, six civilizations with the Elohim and the Sheaim): the Elohim
restored 0 of 64 seals. Their army groups spent about 1% of their turns on seals while one was failing,
40% on sieges and 27% idle. Why, by tracing every refusal:

- **No way there.** Most sites stand on another landmass (in four games traced, 24 of 28 seals), and a
  stack only looked for a way by land. This was the usual refusal, stacks of 7 and 8 included.
- **Asked to clear the site in one turn.** The field rule declines a battle that does not take the plot
  this turn: 2 Axemen forecast to kill 0.85 of 3 Lions for 0.25 of their own declined, for any
  civilization. A site is held for 20 turns.
- **Right refusals.** 8 Axemen and Archers against 4 Greater Werewolves: 2.4 lost for 0.9.
- **The wish.** Once Armageddon was locked in, the Elohim weighed harm and reward as anyone, and broke seals.

**Changed:** the Elohim always restore and the Sheaim always break (their golden age pays for it); a site's
guards may be worn down over turns (`Rule::Wear`, every civilization, seals only); one seal squad of the
Elohim that serves no war and goes by land or in boats (`doom_sites::squad`).

**Found on the way:** the squad vanished every few turns. `units::finalize` gave it a skip order, which
cleared the saved mission it is known by; and at sea any warship in sight turned it back.

**The same games after:** the Elohim restored 4 seals (one each in 4 games; two of the 8 games see them
dead before it matters, as before) and broke none. No game averted Armageddon, which is meant to be rare.
Left as it is: squads that arrive are often too weak for the guards from the counter's 50 on (4 Greater
Werewolves, 3 demon Champions). A stronger squad is a question of what the Elohim train, not of effort.
No squad set out before the counter was near 40; why the first two seals get none was not traced.

## Armageddon events have sites to hold (2026-12-29; kept, not measured)

A rules change (docs/ARMAGEDDON_EVENTS.md) and the AI's answer to it (`doom_sites.rs`; docs/AI.md,
"Armageddon events"): which events a civilization wants cleansed or failed, stacks that fight for a
site or an event's prey when the forecast says go, units that act on one, and Elohim cities and stacks
near the sites they know. Only the unit tests' built situations were checked. To look at first in
played games: how many events are cleansed, defiled, and left to fail, and whether any final event is
reached.

## The plan ordered from outside, with odds, a full report and garrisons (2026-12-29; kept)

The three things the models of the entry below missed most, built, and the same seeds played again by new players:
the AI's own estimates in the `plan` query (the chance to lose each city, our strength against each rival, the chance to
take its nearest cities), everything logged since the last question, and `garrison`, soldiers that stay in a city under
any step (docs/AI.md, "Orders from outside"). Score/cities at turn 150, one game each; the standard AI seven times a seed
(the same AI, stopped every 7 to 13 turns, which changes its luck and nothing else):

| seed | standard AI, mean (range) | Haiku | Sonnet | Opus | random steps |
|---|---|---|---|---|---|
| 3 | 2191 (854-4094) | 2150/6 | 2197/5 | 1656/4 | 2800/7 |
| 4 | 789 (0-1501) | dead t110 | 1323/5 | dead t120 | dead |
| 5 | 4228 (3896-5365) | 4593/10 | 4305/8 | 4193/9 | 4348/11 |
| 6 | 3310 (2483-3836) | 2939/12 | 1102/7 | 3172/13 | 724/5 |
| mean | 2630 | 2421 | 2232 | 2255 | 1968 |

- **The models still do not beat the AI's own plans**, and one game a seed cannot tell them apart. They stand closer to it
  than in the entry below, but that entry had other rules data and one standard game a seed, and seed 3 alone goes from 854
  to 4094 by luck: whether the information helped is not shown.
- **What they did with it**: garrisons were ordered in all 12 games, the first at turn 50 to 100, and wars picked by the
  odds: ordered wars made three rivals vassals (one of them in two games) and took cities in the three games of seed 6.
- **The garrisons came too late.** Of the 22 cities lost, 13 had a garrison ordered whose soldiers were not all there at the
  last question before, 4 had it whole, 5 had none ordered. The city trains them itself, one after another, and the order
  was mostly given with the enemy next to it. Next to try: the nearest army or spare soldiers fill an ordered garrison.
- **A garrison everywhere does not pay**: three soldiers in every city and nothing else ordered, seeds 3-26: 1766 against
  the standard 2053 (-287, standard error 208). Random steps on the same build: 1677 (-376, 189).
- **The chance to lose a city (`oracle::city_threat`) reads low.** Over the 36 games (12 of the models, 24 of the garrisons),
  cities a question later: about 23 losses expected, 41 seen; near the truth at 6-15% (131 cities, 14 lost), low under it (at
  0%: 9 of 1111; at 1-5%: 10 of 311). It counts only those at war with us now, and a city may also go by revolt or
  in a treaty; which of these it was is not counted here.
- **What they lack now** (their reports). **Why an ordered war does not begin**: in five games one was still undeclared 10
  to 30 turns after the order, one with a strength of 200-278% and 19 units waiting, and nothing says what it waits for.
  Next: the Horde (a ritual's raiders, that no order can answer), settlers and sites, a warning before a city revolts, what
  the routes mean. "Research needed" stood in 31 of the 163 questions, though the AI chooses the research: the script
  leaves it out since.

## The plan ordered from outside: models against the AI's own planner (2026-12-29; the orders kept)

`set_plan` lets a script or a model choose the grand plan and the AI carry it out (docs/AI.md, "Orders from outside").
The question was whether a language model steers better than `grand_plan::review`. Small map, three opponents, 150 turns, a
plan every 10 (`tools/llm-plan.mjs`), data of d078668cc. Score/cities at the end, one game each:

| seed | standard AI | Haiku | Sonnet | Opus | random steps (three games) |
|---|---|---|---|---|---|
| 3 | 2435/5 | 2323/4 | 2028/3 | 1896/3 | 2037/3, 2113/3, 2041/3 |
| 4 | dead t100 | dead t100 | dead t100 | dead t100 | dead t100, t100, t90 |
| 5 | 3500/9 | 1814/7 | 3244/10 | 2796/7 | 2529/6, 2700/8, 2912/9 |
| 6 | 1886/7 | 282/2 | 308/2 | 309/2 | 1042/7, 1419/6, 1606/6 |

- **No model did better than the AI's own plans** in any of the three seeds somebody survived, nor than random steps on
  the average. Four seeds do not rank the models: a small data change alone took the standard AI's seed 3 from 2435 to 0.
- **Holding a step is itself a cost.** Over seeds 3-26: standard 1839, a random step every 10 turns 1671 (-168, standard
  error 134), always `expand` 1547 (-291, 207), `expand` to turn 60 then `secure` 1472 (-367, 211). The models nearly all
  ordered `expand` at each of the first four questions or more, which the AI chooses by itself while there are sites.
- **What went wrong in seed 6**: all three were attacked by a stronger neighbour (Cardith) around turn 95, lost the capital
  and became its vassal. What they said they lacked: their own army against the neighbour's, garrisons, a war warning.
- **Found and fixed after these games**: the AI made peace in ordered wars (a quiet war, or a raid war that was not yet
  the ordered one), which cut short a spike of Opus's and one of Sonnet's in seed 5; a vassal's empty orders were refused.
  The games above were not played again with the fixes.
- **What the models could not see or say** (six of them asked afterwards: three games of Opus, two of Sonnet, one of
  Haiku; the counts are from the 168 questions). To read, most wanted first: the army against a rival's and a city's
  defenders, with odds (all six); what threatens which city, and the rival's attitude (five); the whole army, because
  `text` lists only the groups waiting for orders (Opus called off a war over units that had only left that list); what
  happened since the last question, because `text` ends with the last 8 messages (18 cities were lost, 14 of them not
  named in the messages shown); a settler's fate and whether sites are left; gold by source. To order: a garrison floor
  for a city that holds during any step (all six); an attack on a named city with a condition ("if the odds are good, else
  stay home"); a settler's site and escort; peace or no peace with a rival; "until turn N, then". `score` was read as
  military strength because the script's prompt called it that (it is people, land and knowledge: corrected since), and the lifeboat routes were understood by nobody.

## City perks rebalanced: the AI values and uses the draft (2026-12-29; kept)

The perks' rules changed (docs/SPECIALTIES.md, section 3.6), and `specialty.rs` prices the new
numbers. Citizen Militia was worth 0 to the AI, which took it in 2 of 120 offers (7 Quick games) and
drafted with it only in peril. It is now priced by the unit's hammers less its citizens' food, for a
third of the time, and `draft::perk_drafts` uses it at war and where citizens are idle, unless unit
support is heavy (telemetry `draft`, why `perk`). Only the unit test shows the drafts: no comparison
was run (a rules change is not gated on AI play).

## A stack goes to a war when it is worth its march (2026-12-29; kept)

The owner: a cutoff at 24 plots is silly, there should be a cost. An operation against a civilization took every
stack within 24 plots of its target and none beyond (the trace below: 28% of the soldiers a ready war waited for).

- **Who goes** (`campaign::worth_the_march`): the march in turns over the ground the stack would walk (roads, terrain,
  closed land, its moves), against the turns it would fight. Up to the army the war wants it must fight for longer than
  it walks; past that, the march must be as much shorter as there are too many. The rule is in docs/AI.md, *Commitment*.
- **Where they gather** (`campaign::rally_city`): the city that costs the army the fewest turns of marching. It was the
  one nearest the target that the nearest stack had a way to, and the rest of the army could be shut out of it.

Measured on 24 paired games (Marches, 6 civilizations, 300 turns), master before / three versions, each played in full:

| Per game | Before | 1: march under the whole war | 2: under half of it, the army's rally | 3: twice the army for a war under way (kept) |
|---|---|---|---|---|
| Turns a ready army was not staged | 30.5 | 34.3 | 20.7 | 17.7 (t -2.5) |
| Wars declared | 9.5 | 9.6 | 10.7 | 10.9 (t +1.7) |
| Wars that took a city in 40 turns | 6.2 | 5.8 | 6.8 | 7.0 (t +1.4) |
| Cities taken from civilizations | 21.4 | 18.2 | 18.2 (t -2.1) | 19.3 (t -1.1) |
| Turns of a second operation per 100, after turn 200 | 52 | - | 24 (t -3.8) | 41 (t -1.2) |

- Version 1 sent for more soldiers but the wait did not fall: 18% of the soldiers away had no way to the rally city
  (8% before), hence the new rally.
- Version 2 left out the soldiers past one army's need, and with them the second operation (`split`).
- Cities taken stay lower than before in version 3, within what chance gives. Not shown to be a gain in conquest; kept
  as the sounder rule, and because ready wars wait less.
- CPU per turn rose by 19% (median), most of it the rally city's floods. Skipping the cities whose marches on already
  cost too much gives the same games (4 of 4 identical) in 14-23% less time.

Left: wars prepared with no campaign target (28% of the soldiers away in version 2, in 12 wars) are now the largest
reason a ready army is not staged.

## Why ready armies are not staged: traced (2026-12-29; nothing changed)

- **What for.** After the two entries below, a prepared war still stands with its army ready and too few of it at the
  gathering city. 24 games (seeds 1-24, 6 civilizations, The Marches, Standard, 300 turns): 732 such turns in 92 wars,
  after the fifth turn of preparation. Every stack away from the gathering city was logged with why.
- **Not the cause:** the gathering city moving about (10 of 726 turns).
- **The causes**, by share of the soldiers away, and the turns on which those soldiers alone would have made two thirds:

  | | share | enough alone | wars |
  |---|---|---|---|
  | a way to the target, but over 24 plots from it (`WAR_REACH`): left out of the operation, idle | 28% | 269 | 38 |
  | in the operation and closer that turn: on the march | 14% | 161 | 69 |
  | the campaign has no target | 12% | 88 | 11 |
  | in the operation but not closer (no field job, defending, healing) | 16% | - | - |
  | no way to the target or the gathering city | 8% | 66 | 10 |
  | in the operation, but the gathering city, chosen for the nearest stack, has no way for this one | 8% | 61 | 8 |
  | on another landmass | 8% | 73 | 15 |
  | the group's head is not a field unit | 3% | 36 | 28 |

- **Next:** while a war is prepared, take every stack with a way to the target, however far (`op_groups`): nothing is
  lost by marching before the war, and the 24 plots are there for a war under way.

## Trade routes count when a war is chosen (2026-12-28; kept)

- **What for.** The entry below: more turns at war cost a fifth of the commerce at turn 200, nearly all of it trade
  routes, and nothing in the choice of a victim counted them.
- **Counted** (24 games, 6 civilizations, The Marches, Standard, 300 turns). Of 462 wars prepared, 82 were on a trading
  partner, whose trade brought a median 33% of the attacker's commerce. All but one of the 82 attackers were leaders
  who never spare a friend (`spare_friends` off), so liking the partner only ranks it among other targets. Preparing the war
  already ends the open borders and closes the routes, so the choice is where to count them, not the declaration.
- **The change.** (1) A reason of the attitude, `trade between us`: +1, +2, or +3 at 10%, 30%, or 50% of its commerce
  (owner's idea). (2) The power edge a war of expansion or a spike needs rises by that percent
  (`WarBar::need_against`). (3) The embargo's price reads the same sum (`caravans::trade_with_x100`).
- **The games** (seeds 1-24, the same; a game's mean; t against before; turn 200 over the 23 games that reach it in all three):

  | | before | attitude alone | both (kept) |
  |---|---|---|---|
  | wars prepared on a partner of 10% or more / 30% or more (24 games) | 68 / 44 | 61 / 40 | 48 / 23 |
  | wars declared by the gate | 10.6 | 10.2 | 9.5 (t -2.0) |
  | of them, a city taken within 40 turns | 62% | 68% | 65% |
  | civilizations' cities taken | 21.2 | 22.4 | 21.4 (t 0.1) |
  | open routes, turn 200 | 16.8 | 17.5 | 19.5 (t 2.5) |
  | techs, all six, turn 150 | 180.2 | 180.5 | 183.7 (t 2.3) |
  | techs, all six, turn 200 | 243.9 | 245.6 | 249.5 (t 2.0) |
  | soldiers, turn 200 | 229 | 211 | 212 (t -1.8) |

  Commerce itself at turn 200 is too noisy to tell (+4%, t 0.6).
- **Open:** wars of the victory plan and wars hired or joined do not count routes; `defense::deterrence` still expects a
  partner to attack at the plain bar. Seed 20 ends by conquest at turn 194 with either version (274 before): not traced.
- **What checks it:** `a_trading_partner_is_liked_and_a_worse_victim` (caravans.rs).

## A prepared war looks for its army where the campaign gathers it (2026-12-28; kept)

- **What for.** Planned wars were followed from their start in 12 games (seeds 1-6 with the Hippus and the
  Ljosalfar in slot 0, 6 civilizations, The Marches, Standard, 300 turns): 157 spikes, 81 declared, 54 took a
  city. They stood blocked for 2,108 turns after their fifth of preparation: 49% with the army ready and not
  staged, 24% with it too small, 18% short of the planned attacker alone, 10% short of it and not staged.
- **The cause.** All 1,025 turns ready and not staged were of wars by land, with a median army of 32 for a need of
  14. On 48% of them the army stood gathered: the campaign gathers at our city nearest *its target* that the
  stacks can walk to, and `diplomacy::staged_army` looked at our city nearest *any* city of the victim, found or
  not. On 28% both meant the same city and enough stood at another of ours (not traced).
- **The change.** `staged_army` asks `campaign::gathering_plot`; our nearest city only while the campaign has no
  operation against the target. The Horde probe reads the same function.
- **The games** (seeds 1-24 before / after, same settings, a game's mean):

  | | before | after | t |
  |---|---|---|---|
  | turns ready and not staged | 73.6 | 33.2 | -5.3 |
  | median turns of preparation at the declaration | 8 | 6 | |
  | wars declared by the gate | 9.9 | 10.6 | 2.0 |
  | of them, a city taken within 40 turns | 65% | 62% | |
  | civilizations' cities taken | 17.4 | 21.2 | 2.2 |
  | eliminations | 1.3 | 2.0 | 2.7 |
  | cities lost to barbarians | 1.3 | 1.5 | 1.1 |
  | techs of a living civilization at turn 200 | 43.4 | 41.8 | -4.0 |
  | CPU a turn, median of the seeds' ratios | | +4.7% | |

- **The price, traced.** Commerce at turn 200 fell by a fifth. 85% of the fall is trade routes closed by the wars
  (their income 1,092 -> 763 a game); population, land, and buildings hardly moved. It is what more turns at war
  cost (civilizations' turns at war by turn 200: 416 -> 497), not a fault of the check.
- **Also counted, not changed.** Of 1,047 field soldiers ordered for a spike being prepared, 27% were weaker than its
  attacker because their city lacked the building that trains it, and 5% though it could train it. So "production does
  not read the spike's unit" (2026-12-27, below) is mostly a want of training buildings.
- **The probes** (12 games each, before the change; cities taken from civilizations by turn 150): standard 1.2,
  Rush 3.8, Horde 1.9, Turtle 0.1, Expand 0.4. In 41 of the 45 falls to the Rush the owner had under 60% of its power.
- **Open:** the trade routes a war closes (done, above); armies that stand at another
  city of ours while the campaign gathers; training buildings for a spike's attacker; `probe_check.py` reads a unit's old
  `combat` field, so its `att_pct`, `mil_pct`, and `defs_city` are always 0.
- **What checks it:** `the_army_is_staged_where_the_campaign_gathers_it` (diplomacy.rs).

## Arcane starts with an Adept in place of Potency (2026-12-28; rules, kept)

**The change** (docs/PORTING.md): an Arcane leader starts with one Adept, and its casters no longer get
Potency (experience twice as fast for a new caster, and -10% resistance to their map spells).

**The test:** the build before (c4365626f) against the build after, 24 paired seeds (77001-77024), The
Marches, Standard, 7 civilizations, 200 turns, for two players: Dain (Amurites), Thessa (Ljosalfar), and
Faeryl (Svartalfar) in turn; and Tebryn (Sheaim), whose Palace gives Death mana, so his Adept can raise a
Skeleton from the first turns. Share, a dead player 0; *t* is paired. No game crashed.

| Player | share@50 | share@100 | share@150 | share@200 |
|---|---|---|---|---|
| Dain, Thessa, Faeryl | +5 (t 0.2) | +39 (t 1.0) | +112 (t 1.1) | +172 (t 1.4) |
| Tebryn | +7 (t 0.3) | +26 (t 0.6) | +42 (t 0.5) | +219 (t 1.9) |

- **A caster from the first turn:** at turn 50, 22 of 24 of the three had one, not 6; Tebryn 23, not 17,
  with 1.8 Skeletons, not 0.
- **No runaway start.** No player took a city by turn 75, Tebryn included. Every share gain is within
  the noise.
- **Without Potency, Mages come a little later:** the three had 0.9 at turn 150, not 1.3.
- **With Potency kept as well** (a trial on the build before the vassal plans, the same seeds, the three
  leaders): share +138 (t 2.3) at turn 100 and 1.4 Mages at turn 150, not 0.4.

## Why God King early, and the slower technology it was blamed for (2026-12-28; a small fix kept)

- **What for.** The entry below left technology behind until turn 125, and God King was held where City
  States had been. Was God King the mistake?
- **No.** With God King refused in every review (16 seeds, 125 turns) turn 100 techs moved -0.3%, production
  -10% (t -2.8), buildings -11% (t -7.0). City States saves upkeep, and the slider turns it into research;
  God King makes the capital's hammers. The two are worth about the same (90 and 82 civic points where
  both are open), so the choice stands.
- **Where the technology went.** The old government bonus was also read by research, which ran for the
  technologies of a governed government at the 2,000 cap. Put back in research alone (64 seeds): techs
  +3.2% at turn 100 (t 3.0) and +4.4% at 125 (t 3.0), buildings -2% to -4%, score level. A trade of
  hammers for beakers, not a gain, so the bonus stays out.
- **The fix.** Research counted a better civic at a quarter, the weight of a building, which still has its
  hammers to pay. A civic costs none: it counts in full now (`research/unlocks.rs`, `civics`). The first 32
  seeds showed research +18% at turn 100 (t 4.2), 32 fresh ones +0.6%; all 64: techs +0.9% at turn 100
  (t 1.5), +1.8% at 125 (t 2.2), nothing worse. Kept as right, not as a measured gain.
- **Tried and dropped.** Pricing the civics at the cities we will have a horizon on (the city-count
  maintenance of a young empire grows about fourfold in 30 turns, its output twofold): nothing on top of
  the fix (32 seeds). The older, laxer `escape_tech`: no difference (16 seeds).
- **What checks it:** `a_civics_gain_counts_in_full` (research.rs).

## A vassal is one plan among several; governments without a bonus (2026-12-28; the owner's design; kept)

- **What for.** The owner, on the Carcosa an AI handed to an Infernal vassal: vassalizing a city is
  one option for the finances alongside City States, Aristocracy, and courthouses, and each has the
  others as its cost. The AI had two fixed triggers instead (financial trouble; seven cities), and a
  government was chosen by a fixed bonus a city (+300 governed, -300 God King, -1,000 Despotism).
- **The baseline, counted** (23 games on Marches, 6 civs, 225 turns at Quick, the old rule judged by
  the new prices): of 71 vassals an AI formed of its own cities, 66 lost to a plan without a vassal. The
  cities given made a median 841 points a turn and cost 202; a courthouse was open in 67 cases. Of
  65 conquered cities handed over, 61 were worth keeping.
- **What a new city is worth, measured.** Cities conquered and kept, by size at capture: at 10 turns
  about half of what their citizens would make elsewhere, at 50 turns 263 to 317 points a turn
  whatever their size had been (8 to 17 cities a size). `city_plans` grows a new city to a typical one of ours over 50
  turns. Under it: predicted 277, made 281 at 50 turns (38 cities).
- **What governors are worth, measured.** Seats 1, 3, 5 of a game by hand and 2, 4, 6 governed, then
  swapped (24 seeds, 48 games): by hand ahead at turn 100 (commerce +12%, t 2.8; score +6%, t 2.5),
  level at 150, a little behind at 200 (production -12%, t -1.6; score +1%, t 0.2). About 20 points a
  city either way, against a bonus of 300 to 1,000. The AI runs its cities by hand under Despotism
  and God King, which it holds early, so who runs them stays as it was.
- **What the bonus really did.** Taken away alone it cost 14% of the population at turn 150 (16 seeds,
  t -3.2). Not for the governments' worth: seats made to run God King and seats made to run City
  States came out level (16 seeds, turn 150: score +0.4%, t 0.1), as the derived prices say. The
  bonus hid three wrong costs: the flat 100 points a change had to gain (a young empire makes a few hundred), a
  turn of anarchy charged to 20 turns though a government is held for 60 or more, and the old vassal
  rule, which fired under God King (47 of 51 firings). With the three put right, seats without the
  bonus and seats with it were level (10 seeds: turn 150 score -1.7%, t -0.3; turn 175 -2.4%, t -0.2).
- **What changed.**
  - `city_plans.rs`: plans compared whole; `vassals::form_own_pick` and `capture_choice` ask it. The
    two triggers and `FORM_KEEP` are gone.
  - `empire.rs`: no weight for a government (`government_weight` is gone); `switch_gain`, a twentieth
    of the output, at most 100; `anarchy_cost` over `CIVIC_HELD` (3) horizons, or the turns left; war weariness by the
    citizens it angers or calms, in place of a flat quarter of its percent.
  - `finance::escape_tech`: only a technology whose savings repay its beakers before the game ends.
- **Judged at the decisions** (about 700 conquered cities that could be handed over): 2 were, where
  the old rule would have given away 143; no vassal of its own cities was formed. At 50 turns none of
  the kept cities made less than its maintenance.
- **The whole change against the commit before it** (`01a1ddace`; 64 seeds, 6 civs, Marches, 175 turns
  at Quick; corrected 2026-12-28: the first figures here were taken against an older build that lacked
  other rules changes): cities handed to vassals 314 -> 17, captures 627 -> 548, wars declared 664 -> 483.

  | turn | techs | production | buildings | cities | score |
  |---|---|---|---|---|---|
  | 100 | -4.5% (t -4.2) | +7.5% (t 4.3) | +16% (t 6.8) | +2% | +1% |
  | 150 | -1% | +6% (t 2.2) | +12% (t 4.7) | +3% (t 2.3) | +3% (t 4.5) |
  | 175 | +1% | +9% (t 2.6) | +15% (t 5.4) | +8% (t 4.6) | +7% (t 6.6) |

  Slower technology before turn 125 for more production is its known price (next entry).
- **A review of the first version found**, all fixed before the comparison above: colony maintenance and
  a conquered city's courthouse left out, a civic's maintenance taken out at another gold weight than
  it was put in at, a government's gain not split by city, a Spiritual leader's bar higher than the
  others' in a small empire, and anarchy paid over turns the game no longer has.
- **To expect.** AI conquerors keep what they take, so there are fewer vassals and larger empires.
- **Not measured:** war weariness and the escape technology on their own; a vassal's soldiers, which
  no plan counts.
- **What checks it:** `a_vassal_is_formed_only_of_cities_that_cost_more_than_they_make`,
  `city_states_within_reach_keeps_the_cities_a_vassal_would_get`,
  `a_conquered_city_is_handed_over_only_when_it_costs_more_than_it_makes` (vassals.rs),
  `a_civics_war_weariness_costs_nothing_at_peace`, `a_change_of_civics_pays_for_its_anarchy` (empire.rs).

## Every leader played to a real victory: how each wins, and with which lifeboat (2026-12-28; a measurement, nothing changed)

**The census.** 504 games of 7 civilizations (seeds 82001-82504, The Marches, Standard, Quick speed, the default of
`ffh stats`), build of `b411f27c4`: after the defect hunt and the Sheaim's demonic-only ending, before the Raiders,
Organized, Arcane mana, and Illian ritual changes below. Each of the 36 leader and civilization pairs sat in 97 to
99 games, seats shuffled. **No supremacy stop**: every game ran to a victory (279 turns on average). A throwaway build
logged every winner and each lifeboat's origin; `ffh stats` names only the first winner of a shared victory. No game crashed.

- **Win rates here are not those of the censuses below.** A Mortal victory is shared: 1 winner in 140 games, 2 in 235, 3
  in 109, 4 in 20. The average win rate is 28%, not 14%. ± is about 4.5 points for each pair.
- **Victories:** Mortal 482, Demonic 9, Winter 8, Conquest 3, Domination 2.
- **Lifeboats** ("own" culture city: its owner held it when it became the lifeboat; "via vassal": a vassal held it for the
  winner). A winner can hold several. Of 966 Mortal wins, 816 (84%) had a Tower or Altar the winner built itself or its
  own culture city; 70 (7%) held a conquered lifeboat, and 43 (4%) had nothing else; 91 (9%) won only via a vassal.
  4 of the 383 own culture cities had been captured before they became the lifeboat.

| leader / civ | games | win | share@end | victories | lifeboats in its Mortal wins (three commonest) | conquered one |
|---|---|---|---|---|---|---|
| Arendel / Ljosalfar | 98 | 56% | 1525 ± 115 | Mortal 54, Domination 1 | Tower built 41, Culture own 19, Culture via vassal 4 | 2 |
| Cardith / Kuriotates | 99 | 49% | 1712 ± 142 | Mortal 48, Domination 1 | Tower built 33, Culture own 17, Culture via vassal 11 | 1 |
| Thessa / Ljosalfar | 98 | 46% | 1273 ± 92 | Mortal 45 | Tower built 34, Culture own 12, Culture via vassal 4 | 2 |
| Ethne / Elohim | 98 | 45% | 1150 ± 103 | Mortal 44 | Culture own 22, Tower built 16, Altar built 10 | 8 |
| Arturus / Khazad | 98 | 43% | 1457 ± 121 | Mortal 42 | Culture own 27, Tower built 20, Tower via vassal 5 | 1 |
| Varn / Malakim | 97 | 38% | 1267 ± 105 | Mortal 37 | Culture own 16, Altar built 15, Tower built 10 | 0 |
| Mahala / Doviello | 98 | 37% | 1348 ± 125 | Mortal 35, Conquest 1 | Tower built 26, Culture via vassal 6, Tower via vassal 3 | 3 |
| Perpentach / Balseraphs | 98 | 37% | 1551 ± 113 | Mortal 35, Demonic 1 | Tower built 21, Culture own 16, Culture via vassal 2 | 1 |
| Beeri / Luchuirp | 98 | 36% | 997 ± 87 | Mortal 34, Demonic 1 | Tower built 27, Culture own 5, Culture via vassal 4 | 1 |
| Amelanchier / Ljosalfar | 98 | 36% | 1154 ± 92 | Mortal 35 | Tower built 22, Culture own 10, Culture via vassal 6 | 1 |
| Charadon / Doviello | 98 | 35% | 1231 ± 120 | Mortal 34 | Tower built 19, Culture via vassal 10, Tower via vassal 7 | 3 |
| Flauros / Calabim | 98 | 34% | 1131 ± 111 | Mortal 33 | Tower built 14, Culture own 7, Culture via vassal 6 | 4 |
| Decius / Calabim | 98 | 31% | 1329 ± 110 | Mortal 30 | Tower built 15, Culture own 8, Altar built 5 | 2 |
| Falamar / Lanun | 98 | 30% | 1163 ± 97 | Mortal 29 | Tower built 21, Culture own 5, Culture via vassal 2 | 1 |
| Sheelba / Clan Of Embers | 98 | 30% | 938 ± 94 | Mortal 29 | Tower built 20, Culture via vassal 8, Culture own 2 | 2 |
| Garrim / Luchuirp | 98 | 29% | 893 ± 91 | Mortal 28 | Tower built 20, Culture via vassal 4, Culture own 4 | 1 |
| Jonas / Clan Of Embers | 98 | 29% | 1367 ± 119 | Mortal 28 | Tower built 23, Culture via vassal 5, Tower via vassal 3 | 1 |
| Kandros / Khazad | 98 | 29% | 1259 ± 112 | Mortal 28 | Culture own 12, Tower built 10, Culture via vassal 8 | 0 |
| Einion / Elohim | 98 | 27% | 867 ± 69 | Mortal 26 | Culture own 14, Tower built 7, Altar built 5 | 1 |
| Alexis / Calabim | 98 | 27% | 1077 ± 94 | Mortal 26 | Culture own 10, Tower built 9, Altar built 3 | 4 |
| Tasunke / Hippus | 98 | 26% | 1080 ± 107 | Mortal 24, Conquest 1 | Tower built 15, Culture own 5, Tower via vassal 2 | 3 |
| Sandalphon / Sidar | 98 | 23% | 845 ± 82 | Mortal 23 | Culture own 16, Tower built 14, Culture via vassal 2 | 1 |
| Hannah / Lanun | 98 | 22% | 811 ± 74 | Mortal 21, Demonic 1 | Tower built 15, Culture own 4, Culture via vassal 2 | 1 |
| Cassiel / Grigori | 98 | 22% | 979 ± 113 | Mortal 22 | Culture own 12, Tower built 11, Culture via vassal 4 | 1 |
| Valledia / Amurites | 98 | 22% | 713 ± 75 | Mortal 22 | Tower built 11, Culture own 8, Tower via vassal 3 | 1 |
| Decius / Malakim | 98 | 22% | 945 ± 99 | Mortal 21, Conquest 1 | Tower built 11, Culture via vassal 4, Carcosa conquered 3 | 6 |
| Capria / Bannor | 98 | 22% | 608 ± 66 | Mortal 22 | Culture own 8, Altar built 7, Tower built 6 | 5 |
| Sabathiel / Bannor | 98 | 21% | 725 ± 81 | Mortal 21 | Altar built 6, Culture via vassal 5, Tower built 5 | 3 |
| Faeryl / Svartalfar | 98 | 20% | 980 ± 88 | Mortal 20 | Tower built 15, Culture own 5, Carcosa conquered 4 | 6 |
| Rhoanna / Hippus | 98 | 19% | 910 ± 109 | Mortal 19 | Tower built 12, Culture own 4, Culture via vassal 4 | 0 |
| Keelyn / Balseraphs | 98 | 17% | 947 ± 92 | Mortal 17 | Tower built 10, Culture own 7, Culture via vassal 1 | 0 |
| Decius / Bannor | 98 | 16% | 552 ± 56 | Mortal 15, Demonic 1 | Tower built 8, Culture via vassal 2, Culture conquered 2 | 3 |
| Dain / Amurites | 98 | 15% | 614 ± 57 | Mortal 15 | Tower built 12, Culture own 3, Tower retaken 1 | 0 |
| Auric / Illians | 98 | 12% | 463 ± 61 | Winter 8, Mortal 4 | Culture own 2, Culture handed over 1, Culture conquered 1 | 1 |
| Os-Gabella / Sheaim | 98 | 5% | 1072 ± 90 | Demonic 5 | - | 0 |
| Tebryn / Sheaim | 98 | 1% | 835 ± 77 | Demonic 1 | - | 0 |

**Against the 504-game census below** (another build and `--until-supremacy`): the order by share at the end agrees
(rank correlation 0.82). Arendel, Cardith and Thessa are near the top in both; Auric, Dain and the Bannor's Decius near the bottom.

**What stands behind the ends of the table** (each claim recomputed by a second reader; correlations in played games,
not paired tests):

- **The Tower of Mastery decides most games:** the leader who builds it wins 83% of the time, others 14%. The palaces of
  the Ljosalfar, Luchuirp, Clan and Lanun complete one mana tower by themselves; at equal research such civilizations build
  the Tower more often, but not all of them are strong.
- **Arendel over Amelanchier** (20 ± 7 points): the leader, not the civilization. More land and culture by turn 50, 165%
  against 116% of the average research at turn 200, 49 Towers against 29. Creative is the likeliest cause.
- **Cardith:** 139% of the average population at turn 50, 156% of the research at turn 100, 175% at turn 200. The third ring,
  Expansive and Philosophical all fit; which one does it is not separated. Most of the spare happiness goes unused.
- **Bannor:** slightly behind by turn 100; between turns 150 and 200 they lose 0.6 more cities than their position
  predicts, under all three leaders (Decius does not under the Calabim or Malakim), and research falls to about 63% of the
  other six's. 62% are at war at turn 200, 48% of others. They field few Champions and build few Towers (23 in 294 games). Why they lose the cities is not known.
- **Amurites, Hannah, Einion:** 15 to 66% ahead in research at turn 100, and behind by turn 200 for want of people and
  cities: they research about normally for their population then. A lead in research at turn 50 does not raise the
  win rate (28% in each third).
- **Illians:** the lowest production of all from turn 100 (47% of the average at turn 200), no Tower in 98 games, and 8 of 12
  wins by the Endless Winter. The entry below tests why.
- **Sheaim:** ordinary in strength (other civilizations with their score won 28 to 31%), 6 wins in 196. A mortal held a lifeboat
  at the end of 482 of the 491 games the timer decided. In 70% of their games two or more lifeboats would have had to fall.
  Their AI took 16 of 421; it is no more passive than the others, which is too little for that ending.
- **Balseraphs:** 435 cities by turn 100 without a war (about 2 a game; every other civilization together about 5 in all):
  Loki's Disrupt, which the AI sends at cities with little culture and none growing. Not decisive alone: Keelyn takes about as
  many as Perpentach (6.9 and 7.9 a game) and wins 17% against 37%.

## Arcane mana tiles and the Illian rituals (2026-12-28; rules, kept)

**The change** (docs/PORTING.md): Arcane leaders get +4 commerce on each worked tile with mana; Samhain starts a
golden age; The White Hand costs 250, not 400, and lets its owner train Priests of Winter, 3 at a time. The AI counts
the commerce at its city sites and replaces the Priests it lost or upgraded (`civs::illians::winter_priest`).

**The test:** the build before against the build after, 24 paired seeds (77001-77024), The Marches, Standard, 7
civilizations, 200 turns. Arcane: Dain (Amurites), Thessa (Ljosalfar) and Faeryl (Svartalfar) in turn. Illians: Auric.
Share, a dead player 0; *t* is paired. No game crashed. The rivals play the new rules too.

| Player | share@50 | share@100 | share@150 | share@200 |
|---|---|---|---|---|
| Arcane leaders | -1 (t 0.0) | -15 (t -0.3) | +1 (t 0.0) | +60 (t 0.3) |
| Illians | -3 (t -0.4) | +28 (t 0.6) | +239 (t 3.0) | +131 (t 1.0) |

- **Arcane: an early research gain and nothing after.** Research +8.7 of 34.8 at turn 50 (t 2.5), production -1.7 of
  21.5 (t -1.8): cities work the mana tile in place of a better-fed or more productive one. Later nothing shows.
- **Illians: a real gain by turn 150,** from a share of 512 to 750. Production +5.8 of 34.2 at turn 100 (t 2.0). The
  White Hand was done by turn 150 in 14 of 24 games, not 5; all 24 were alive then, not 21. By turn 200 they had
  1.0 High Priest of Winter alive on average, not 0.4. They are still under an average civilization (1000), and
  the gain at turn 200 is not certain.
- **An earlier trial of the Arcane bonus measured something else.** It counted node improvements only, which here
  come from the Amurites' Wellspring alone; no unit builds a node. The rule counts every tile with mana.

## Raiders' gold and raid limit, Organized's early perk (2026-12-28; rules, kept)

**The change** (docs/PORTING.md): Raiders gain 3 gold for each non-animal kill and may have 4 squads abroad in a
raid war; Organized cities choose their perk at culture level 2, not 3. The AI fills the higher raid limit with
several parties (`raid_wars::parties`).

**The test:** the new trait fields against the same build with them at 0, 24 paired seeds (77001-77024), The Marches,
Standard, 7 civilizations, 200 turns. Raiders: Decius of the Bannor and Hannah in turn. Organized: Valledia of the
Amurites and Sabathiel of the Bannor. Share, a dead player 0; *t* is paired. No game crashed. (Played before the
branch met the defect hunt below on master.)

| Change | share@50 | share@100 | share@150 | share@200 |
|---|---|---|---|---|
| Raiders: 3 gold a kill, 4 squads abroad | 0 (t 1.0) | -5 (t -0.3) | -65 (t -1.0) | +68 (t 0.6) |
| Organized: the perk at level 2 | +55 (t 1.5) | +118 (t 2.2) | +128 (t 1.4) | +144 (t 1.2) |

- **Raiders: no effect that shows.** 5 more gold in hand at turn 100 (t 0.7). The limit is rarely used: 5 of 24
  games had a raid war on at turn 100 (3 without it), 2 at turn 150, 1 at turn 200.
- **Organized: a real gain early.** Production +2.7 of 13.5 at turn 50 (t 2.5) and +6.5 of 35.7 at turn 100 (t 2.0);
  research +30 of 60 at turn 100 (t 1.9). Later differences are the same size and less certain.

## What Defender and Raiders are worth (2026-12-28; a measurement, nothing changed)

**The test:** the same leaders with and without the trait, 24 paired seeds (77001-77024), The Marches, Standard,
7 civilizations, 200 turns. Defender: Garrim and Sandalphon in turn. Raiders: Decius of the Bannor and Hannah.
Share, a dead player 0; *t* is paired. No game crashed.

| Change | share@100 | share@150 | share@200 |
|---|---|---|---|
| Defender, over no trait | +55 (t 0.7) | +236 (t 1.7) | +242 (t 1.4) |
| Homeland +25% in its borders, over its +10% | 0 (t 0.0) | -101 (t -0.9) | -92 (t -0.5) |
| Raiders, over no trait | +112 (t 1.6) | +119 (t 1.0) | -125 (t -0.8) |
| Raiders with 5 gold for each non-animal kill, over Raiders | +35 (t 1.7) | +87 (t 1.1) | +178 (t 1.6) |

- **Defender is not a weak trait.** The census below read it as the worst (-234, two leader pairs); there the
  leaders' other traits were mixed in. By turn 150 its leaders had lost 0.3 cities to civilizations, 0.8 without it
  (t -2.3), and had a stronger army (t 2.0). A stronger Homeland added nothing.
- **Raiders** starts ahead and loses it: its leaders were in 1.0 wars at turn 150, 0.2 without it (t 3.9).
  None of its share differences is certain.
- In the battle lab Commando raised an even squad's wins from about 50% to 63%; Homeland a city's defenders' by 2 to
  17 points.

## Why the Amurites and the Illians are weak (2026-12-28; a measurement, nothing changed)

**The question** (the owner's): why these two are at the bottom of the census below. **The test:** the civilization
forced into slot 0, The Marches, Standard, 7 civilizations, 200 turns, one thing changed at a time in a
throwaway build, the same seeds for every version (Amurites 76001-76024, Valledia and Dain in turn;
Illians 76001-76048). No game crashed. *t* is paired against the unchanged game; share, a dead player 0.

| Amurites (24 seeds) | share@100 | share@200 | production@200 |
|---|---|---|---|
| unchanged | 1250 | 811 | 61 |
| Creative and Spiritual for the leaders' traits | 1501 (t 3.3) | 1385 (t 4.1) | 102 |
| Arcane and Creative | 1509 (t 3.5) | 975 (t 1.0) | 76 |
| no traits | 1244 (t -0.1) | 636 (t -1.3) | 64 |
| no magic plan (Sorcery beelines, caster corps) | 1241 (t -0.9) | 917 (t 1.1) | 86 |
| a Slinger for the starting Mystic | 1379 (t 1.6) | 811 (t 0.0) | 77 |
| no Bowyers and Sorcery beeline of their own | 1250 | 850 (t 1.0) | 68 |
| no casters of their own rule | 1251 (t 1.0) | 764 (t -0.6) | 60 |

| Illians (48 seeds; * 24 seeds, 1126 and 815 unchanged) | share@100 | share@200 | production@200 |
|---|---|---|---|
| unchanged | 1107 | 892 | 54 |
| snow yields +1 production, river commerce and Workshops | 1144 (t 1.3) | 1076 (t 1.7) | 106 (t 5.2) |
| snow with river commerce and Workshops only | 1136 (t 1.4) | 809 (t -0.9) | 60 |
| no home biome | 1256 (t 3.4) | 1022 (t 0.9) | 63 |
| Creative and Spiritual for Auric's traits | 1364 (t 4.5) | 864 (t -0.2) | 60 |
| no rituals | 1148 (t 2.7) | 871 (t -0.2) | 62 |
| not Agnostic * | 1179 (t 2.2) | 579 (t -1.5) | 46 |
| no beeline to the rituals' techs * | 1126 (t 0.0) | 627 (t -1.8) | 48 |

- **Amurites:** their traits are worth about nothing by turn 100 (no traits: the same share), and nothing else
  they have makes up for it. They lead in techs and trail in cities, production and buildings. How the AI plays its
  casters is not the cause.
- **Illians:** short of production all game. The snowy homeland costs them about 150 of share at turn 100, and
  +1 production on snow brings their production level with everyone's (about 102 in the census) and their army
  up by almost half; its gain in share is likely, not certain. The missing river commerce and Workshops
  do not matter by themselves.
- **Not the cause:** the religious techs. Without that beeline the Illians did no better, perhaps worse. The rituals cost
  them buildings, not share by turn 200.
- Creative alone is worth a lot early (t 3.0 at turn 200 over no traits, with Arcane beside it); Spiritual for Arcane
  is +410 more (t 2.2).

## Every leader on The Marches (2026-12-27; a measurement, after Arcane's +2 research)

**The census.** 504 games of 7 civilizations (seeds 73001-73504, The Marches, Standard, Normal speed,
`--turns 480 --until-supremacy`, build of `67c42a6ac`): each of the 36 playable leader and civilization
pairs in slot 0 for 14 games, the other six drawn at random, and all 7 of every game counted. No game
crashed. An even share of the wins is 14.2%; the average share at the end is 1069. ± is one standard
error.

| leader | civ | games | win rate | alive at end | share@50 | share@100 | share@200 | share@end |
|---|---|---|---|---|---|---|---|---|
| Arendel | Ljosalfar | 94 | 34% ± 5 | 94% | 1551 | 1480 ± 29 | 1696 | 1661 ± 104 |
| Cardith | Kuriotates | 107 | 32% ± 5 | 91% | 1607 | 1681 ± 39 | 1756 | 1614 ± 106 |
| Thessa | Ljosalfar | 87 | 23% ± 5 | 87% | 1611 | 1556 ± 35 | 1742 | 1501 ± 121 |
| Flauros | Calabim | 104 | 26% ± 4 | 92% | 1342 | 1209 ± 29 | 1314 | 1458 ± 101 |
| Alexis | Calabim | 90 | 22% ± 4 | 96% | 1313 | 1165 ± 24 | 1236 | 1405 ± 119 |
| Perpentach | Balseraphs | 100 | 17% ± 4 | 85% | 1513 | 1585 ± 47 | 1487 | 1375 ± 117 |
| Varn | Malakim | 102 | 17% ± 4 | 88% | 1652 | 1582 ± 33 | 1444 | 1335 ± 102 |
| Ethne | Elohim | 126 | 17% ± 3 | 89% | 1515 | 1468 ± 29 | 1484 | 1297 ± 87 |
| Kandros | Khazad | 101 | 19% ± 4 | 90% | 1455 | 1206 ± 29 | 1380 | 1285 ± 106 |
| Decius | Calabim | 77 | 26% ± 5 | 91% | 1310 | 1106 ± 31 | 1204 | 1282 ± 120 |
| Jonas | Clan of Embers | 93 | 19% ± 4 | 91% | 1480 | 1406 ± 27 | 1241 | 1212 ± 101 |
| Keelyn | Balseraphs | 98 | 16% ± 4 | 89% | 1480 | 1570 ± 41 | 1423 | 1202 ± 95 |
| Amelanchier | Ljosalfar | 95 | 17% ± 4 | 86% | 1377 | 1233 ± 25 | 1253 | 1146 ± 92 |
| Arturus | Khazad | 99 | 13% ± 3 | 95% | 1521 | 1197 ± 22 | 1137 | 1140 ± 83 |
| Rhoanna | Hippus | 107 | 16% ± 4 | 79% | 1444 | 1375 ± 32 | 1278 | 1101 ± 106 |
| Charadon | Doviello | 99 | 17% ± 4 | 83% | 1280 | 1054 ± 22 | 1051 | 1091 ± 105 |
| Mahala | Doviello | 99 | 17% ± 4 | 85% | 1338 | 1095 ± 29 | 1158 | 1081 ± 109 |
| Beeri | Luchuirp | 102 | 20% ± 4 | 81% | 1456 | 1367 ± 27 | 1211 | 1023 ± 92 |
| Decius | Malakim | 69 | 14% ± 4 | 75% | 1466 | 1336 ± 36 | 1096 | 1017 ± 124 |
| Tebryn | Sheaim | 108 | 3% ± 2 | 88% | 1388 | 1352 ± 27 | 1052 | 1003 ± 78 |
| Tasunke | Hippus | 100 | 15% ± 4 | 76% | 1287 | 1149 ± 30 | 1164 | 992 ± 110 |
| Garrim | Luchuirp | 108 | 8% ± 3 | 86% | 1451 | 1341 ± 26 | 1160 | 990 ± 78 |
| Falamar | Lanun | 92 | 10% ± 3 | 86% | 1453 | 1398 ± 35 | 1121 | 945 ± 77 |
| Faeryl | Svartalfar | 107 | 7% ± 3 | 85% | 1414 | 1221 ± 28 | 1092 | 915 ± 82 |
| Einion | Elohim | 78 | 9% ± 3 | 86% | 1418 | 1329 ± 28 | 973 | 911 ± 93 |
| Sabathiel | Bannor | 94 | 11% ± 3 | 81% | 1363 | 1206 ± 28 | 1054 | 909 ± 95 |
| Sheelba | Clan of Embers | 98 | 8% ± 3 | 86% | 1299 | 1156 ± 24 | 964 | 879 ± 94 |
| Cassiel | Grigori | 106 | 7% ± 2 | 81% | 1414 | 1312 ± 32 | 1029 | 872 ± 75 |
| Os-Gabella | Sheaim | 93 | 4% ± 2 | 85% | 1453 | 1331 ± 32 | 1012 | 871 ± 66 |
| Capria | Bannor | 76 | 8% ± 3 | 86% | 1379 | 1269 ± 31 | 967 | 799 ± 85 |
| Hannah | Lanun | 105 | 10% ± 3 | 84% | 1337 | 1339 ± 29 | 1026 | 797 ± 64 |
| Sandalphon | Sidar | 113 | 4% ± 2 | 81% | 1466 | 1339 ± 26 | 986 | 793 ± 60 |
| Decius | Bannor | 79 | 5% ± 2 | 85% | 1297 | 1182 ± 26 | 970 | 747 ± 72 |
| Valledia | Amurites | 102 | 9% ± 3 | 75% | 1407 | 1314 ± 32 | 896 | 697 ± 70 |
| Dain | Amurites | 114 | 7% ± 2 | 82% | 1468 | 1351 ± 27 | 812 | 646 ± 48 |
| Auric | Illians | 106 | 6% ± 2 | 74% | 1350 | 1098 ± 29 | 713 | 508 ± 55 |

- **Strongest**: Arendel and Cardith, a third of their games won. **Weakest**: Auric, then both Amurites.
- **Leader against leader, same civilization** (share at the end): Arendel over Amelanchier (+515, t 3.7),
  Ethne over Einion (+385, t 3.0), Jonas over Sheelba (+332, t 2.4), Varn over Decius of the Malakim (+317,
  t 2.0). The first two are settled; with 14 civilizations compared, the last two may be chance. In the
  other ten the leaders are within 1.5 standard errors.
- **Arendel, Ethne and Varn are Creative and beat a leader who is not**; Cardith's civilization has a trait of its own
  (Sprawling). An observation, not a test of the trait.
- **Decius** goes by his civilization: Calabim 1282, Malakim 1017, Bannor 747.
- **Arcane's +2 research** did not rescue the Amurites: Valledia (697) and Dain (646) are second and third from
  the bottom. Faeryl (915) is 24th of 36, where she was last but one of 34 leaders before.
  Thessa (1501) and Perpentach (1375) were strong before it. No paired run was made of the trait alone,
  and the build also differs from the census below by the Clan's goblins and the heroes' roles, so the
  two tables' numbers are not a before and after.
## A defect hunt over the whole AI: the eleven entries below played together (2026-12-27)

- **What for:** the owner asked for every AI bug and missing piece of logic that could be found in an evening.
  Finders read 16 games of the autopsy (seeds 1-16, 6 civilizations, Standard, 300 turns) and 15 of
  `ffh usage` and named about 95 defects; eleven lanes fixed most of them, refuted a few, and left the rest
  noted in their entries; a second reader checked seven lanes to the end. The
  entries below, from "Stacks in a city" to "Items to fighters", are one lane each.
- **Together**, the same 16 seeds before / after (vital signs; the games part early, so this only rules out
  something massive): cities 4.27 / 4.74 a civilization, population 29.2 / 33.3, research 347 / 507;
  cities lost to barbarians 41 / 34, of them undefended 39 / 24; cities taken by civilizations 226 / 262;
  muster picks delivered 31% / 52%; raid parties that arrived 30% / 50%, of 80 / 38 raid wars; revolutions
  3.40 / 3.07; deals 9.1 / 13.7 a civilization.
- **Watch: landings from ships 204 / 13.** Fleets no longer sail with less than the force their target needs, and
  few ports can ship that much; overseas wars now go in boats over short straits: 10 operations, 8 followed by a
  conquest of their owner's within 20 turns (not checked to be the same city), against 14 cities taken after 55 landings. Arcane units trained
  644 / 460 and archmages 0.42 / 0.23 a civilization (mages level); not traced.
- **Fresh seeds 21-28** (the final code): cities lost to barbarians 25 / 40, by single games (16 and 14 of the
  40); over all 24 seeds 74 / 82. Cities taken by civilizations 25.6 / 32.6 a game, founded 58.0 / 64.9.
- **Turn time:** 123 / 155 ms of CPU a turn (seeds 3, 9, 12, 16, 24, 26, 240 turns) with 6% more units. Two turns
  from one save at turn 200 cost no more than before (7.51 / 7.44 and 5.78 / 4.85 thousand million instructions,
  seeds 3 and 16): the games are bigger, not the code slower.
- **After those games** four small changes went in, not played together with the rest: the rituals wait for a
  settler in training, the enemy's city guards count in a career (they are `DOMAIN_IMMOBILE`, so `Outlook`
  had left them out), and the First Hearth's citizens eat nothing under `ignore_food`; the fourth, the
  Infirmary's site, avoids a city with a ritual under way.
- **A crash fixed on the way:** an escort fleet sunk while it followed its charge asked for a path from no
  plot (`Game::army_station_step`; `ffh usage --seed 1012`).

## Stacks in a city: no robbing, one garrison overnight (2026-12-27; kept)

**What for.** In 16 autopsy games (seeds 1-16, 6 civilizations, Standard, 300 turns) barbarians attacking
a civilization's city with 5 or more soldiers in it met one defender in 722 of 1,306 battles.

**1. Merging robbed the stacks that had played.** `military::merge_here` took every fresh army unit on the
tile into the playing stack until it had 8, whatever stack the unit was in. A stack that gathers or holds
keeps its moves, so each stack that played took units out of the one before: 19 units ended as 8 and
eleven armies of one. Squads never mix armies, so those fought alone. Now stacks join whole while they
fit in 8, the largest first; healing stacks and a settler's escort are left alone.

**2. One garrison overnight.** Field stacks in our cities join the garrison at the end of the turn
(`armies::to_garrisons`) and are armies again at the start of the next (`from_garrisons`), so squads form
across them for the battles they defend and attacks go on in their own squads. Not the main army, a
commissioned army, one with an order, or the raiding party.

**3. Musters for an army about to march.** No muster for an army whose operation marches or strikes; a pool
muster orders what the pool pays within 20 turns, and the cities get orders for the rest.

**The games** (seeds 1, 2, 4, 5, 9, 12, 13, 16, before / after 1-3; no win rates):

| | before | after |
|---|---|---|
| barbarian attacks on cities with 5+ soldiers, one defender | 442 of 690 (64%) | 486 of 986 (49%) |
| the same with 1-4 soldiers | 429 of 699 (61%) | 368 of 735 (50%) |
| civilizations' attacks on cities with 5+ soldiers, one defender | 47 of 114 (41%) | 36 of 142 (25%) |
| defenders lost per battle, 5+ soldiers, barbarians attacking | 0.58 | 0.62 |
| attackers lost for each defender lost there | 0.07 | 0.06 |
| commissions taken back as unworthy, of those given | 359 of 634 | 106 of 283 |
| pool and city muster picks dropped, of those ordered | 402 of 658 | 110 of 277 |
| cities taken by civilizations | 263 | 250 |
| cities taken by barbarians | 34 | 35 |
| battles won attacking civilizations' cities | 625 of 738 (85%) | 674 of 805 (84%) |
| battles won attacking barbarian cities | 338 of 446 (76%) | 286 of 421 (68%) |
| battles won attacking in the field | 1,937 of 2,438 (79%) | 1,812 of 2,418 (75%) |

- The lone defender is rarer, as meant, but the city is not lost less often and a defender's battle goes no
  better on this count: the attackers simply outmatch the squad they meet as well. Kept because it is right.
- **Attacks in the field got worse** (691 -> 767 attackers lost, 2,011 -> 1,847 killed), mostly at home against
  groups of two or more. The robbing had given every stack that played 8 units; whole joins leave
  stacks of 4 or 5 side by side, which take fights at lower odds (the forecast's chance to take the
  plot 0.80 -> 0.76 on the field attacks made; read from 5 of the games).
- CPU: 150 turns of seeds 1 and 13 side by side with the base, 12.7 -> 13.9 s and 14.4 -> 15.2 s (6-9%). The
  morning's `army_form` syncs the armies once a group; one sync for all would take most of it back (not profiled).
- **What is left** of the lone defenders (one save, seed 2, turn 170, and that city's battles): a soldier
  trained after the AI has played, whose row is full in every squad, stands in a squad of its own until the
  next turn; and Caravans, heroes and the main army are bodies of their own.
- (The morning's sync a group is now one sync for all, `Game::army_form_unsynced`.)

**4. What the review added.** In a city of ours a stack also fills up to 8 from the smallest stack no larger
than itself: units only go from a smaller stack to a larger one, never from the main army or a commissioned
one, and a mustering army is not taken in. An army with muster picks stays an army overnight (its picks would have been
dropped), and a lone field soldier at home may again be a Council of Esus agent (`esus::agent` wanted a unit
in no army, and the morning made each an army of one).

Seeds 2, 4, 5, 9, 12, 16, before / after 1-3 / after 4 (no win rates; the games diverge early, so small
differences are noise):

| | before | after 1-3 | after 4 |
|---|---|---|---|
| barbarian attacks on cities with 5+ soldiers, one defender | 277 of 472 (59%) | 274 of 693 (40%) | 175 of 579 (30%) |
| the same with 1-4 soldiers | 315 of 528 (60%) | 248 of 520 (48%) | 273 of 587 (47%) |
| battles won attacking in the field | 1,438 of 1,794 (80%) | 1,361 of 1,796 (76%) | 1,395 of 1,798 (78%) |
| our soldiers lost for each killed there | 0.34 | 0.40 | 0.35 |
| battles won attacking barbarian cities | 225 of 318 (71%) | 184 of 293 (63%) | 187 of 310 (60%) |
| cities lost to barbarians | 21 | 16 | 25 |

- The field is most of the way back. Attacks on barbarian cities are not, and the cause was not found.
- The cities lost to barbarians that were looked at (10, seeds 2, 9 and 12) mostly fell with one to three
  defenders against a far stronger barbarian realm.
- **Tried and taken out: sorting the squads again once the cities have trained** (`AiHook::PlayerTurnPost`),
  which "after 4" still had. In 8 games with it and the filling of stacks, cities lost to barbarians went from
  34 to 56 (29 on master), in five of the eight seeds more; and over 24 games a lone defender loses about half
  as many soldiers a battle as a squad at the same odds (0.47 against 0.90), and the rules choose it for that.

## The army's war: which war, which army, and the stacks left over (2026-12-27)

- **What for:** three traced games of the autopsy (seeds 3-5 of 16; 6 civilizations, Standard, 300 turns).
  Full stacks stood idle through whole wars, for four reasons: the enemy's city was not revealed, though its
  borders were four plots away; the war was on another landmass where we held a city (the naval assault leaves
  such a landmass out, and the land operation takes only stacks standing on it); a third team's closed borders
  shut the army in; a city of ours under siege lay beyond the allocator's five turns. And a raid war sized and
  ordered a conquest army (51 of 1,041 `main_army` orders).
- **What changed:**
  - `armies::war_team` leaves raid wars out; of several wars, the army is for the one the campaign's stacks were
    last sent against, else the nearest by land (it was the lowest team number).
  - `armies::main_army` prefers an army with a way by land to a city of the enemy.
  - `reserves.rs`, three jobs before `Gather`: relief of a far siege (12 turns, by land or in boats, when the
    reserves around it match the besiegers), reinforcement in boats to a city of ours on the target's landmass
    (10 turns, up to twice the need), and one stack of four or more that goes to the edge of the enemy's known
    land when no city of theirs is known. One turn of the way at a time; at sea the goal is kept unless a
    warship comes in sight.
  - Open borders have a third reason, `army`: most of our field units on an enemy city's landmass have a way to
    it only over that neighbour's land (`campaign::passage_wanted`).
  - `military_alloc::go` saved the group's goal and then gave an order that clears it (when some unit had moves
    left): the goal is saved last.
- **Review the same day** changed, by reading the code: open borders made for the army with a human partner were
  cancelled at the next review (the reason was gone once they were open); reinforcement went also to cities more than
  24 plots from the target, whose stacks counted nowhere, so it never ended; a stack left a besieged city for
  another siege; ships and stacks sent elsewhere counted toward a relief; the scouting stack could go to and fro
  between two plots as near. A test for the besieged city.
- **Where it fired** (10 games, seeds 1-10, 300 turns, on a build before the last fix: stacks still walked many
  turns at a time and could lose their goal): 105 orders of far relief, 9 of them in boats, for 62 sieges; 12 of
  those cities (19%) fell within 15 turns. 23 orders of reinforcement, all in boats, in 7 of the 10 games, mostly
  single new units; the operation at the far end grew (seed 7, player 16: 1 unit at turn 227, 3 at turn 235, 11 on
  the march at turn 242). Scouting 3 times, in 2 games. The open-borders reason never. Not replayed on the final build.
- **Not shown:** fewer idle turns. The games part early, so the wars of the traced cases did not come again.
  The idle share of the unit-turns at war in seeds 1, 3, 4 and 5 was 32, 51, 62, and 39% before, and 34, 51,
  34, and 11% after: four games, not a measurement. Much of what is still idle stands at peace.
- **Kept** as an expert's use of an army with nothing to do.
- **Left:** a stack more than 10 turns by boat from the war stays home; nothing lands on a shore where we hold no
  city but by ship (`naval.rs`); an army shut in by two neighbours at once asks neither for open borders.
- **What checks it:** `the_army_is_for_the_war_of_conquest_at_hand`, `the_main_army_has_a_way_to_the_enemy`
  (armies.rs); `an_army_crosses_to_our_city_on_the_landmass_of_the_war`, `a_stack_looks_for_an_unseen_enemy_city`,
  `a_far_city_under_siege_draws_an_idle_stack`, `a_stack_in_a_besieged_city_stays` (reserves.rs).

## The sea: fleets that sail complete, boats over a strait, and trade routes nobody took (2026-12-27)

- **What for.** Counted in 8 games of master (seeds 1-8, 6 civilizations, Standard, 300 turns): 58 assault
  fleets sailed, most with 1 to 8 soldiers of the 11 to 37 their target wanted, and landed to stand beside
  the city until they died; forces waited 936 fleet-turns for a ship. 24 of 94 route replacements dissolved a
  paying route and then found no route free. 6,030 route offers were dropped for "an enemy patrol", mostly
  the patrol of a neighbour at peace.
- **What, overseas assaults** (`naval.rs`; switch `INVASION` stays off):
  - A ship or attacker the staging port still has to train counts as coming (`fleet_grows`, 15 turns): it
    trains them one at a time, and the fleet sailed in every gap between two orders. Under half the force it
    goes ashore again instead of ferrying.
  - A city is a target only when its force can be carried in time (`Amph::carried`).
  - Over a strait (6 turns, no enemy patrol or warship in sight) the army crosses in boats without ships, all
    of it at once, with the required force or when the forecast takes the city (`boats_board`).
  - A landed stack with no chance and no help coming goes home; else it digs in.
  - A stranded army with no port waits on an open coast, and a ship comes to the water beside it.
- **What, Caravans** (`caravans.rs`):
  - No replacement above the route limit.
  - Only a sea an enemy closes, or contests at our strength or more, drops an offer (`threatened`; before,
    `theirs > 0`, which a team at peace with us also sets).
  - Cartography counts foreign pairs behind open borders.
  - A quick Caravan is refused only under the threat that would take its order off again, and one that gave
    way to the garrison is asked for again at once.
  - With no route free a Caravan may refit a foreign route (`best_refit`).
- **The games** (seeds 4, 5, 7, 8, master -> this, 300 turns). The build played was the one before the last
  fixes marked *.
  - Fleets sailed 53 -> 1; `units_need_ship` waits 319 -> 54. 17 stacks crossed in boats on 4 occasions, and
    3 of those took the city (seed 4 turn 192: a barbarian city with 11 defenders; seed 8 turns 131 and 185).
    The fourth (seed 8, turn 154) did not.
  - Stacks of one force left on up to 4 turns in a row, because those that had just left were no longer
    counted; the count is now made as each stack boards.* In seed 4 the army waited dozens of turns for the 23rd soldier while 8 were enough, hence the
    forecast.*
  - `replace_failed` 11 -> 0; offers dropped 2,041 -> 0; routes established 309 -> 306; 7 refits.
  - `no_port` 172 -> 157, no real change: in the build played an army only waited on a coast it already stood
    on, since every coast it had to walk to was refused (`open_coast` asked for a way with no flags, which
    `first_with_a_way` never gives). The unit test found it; fixed after the games.*
- **Kept**: each rule is right where it fired. Routes established did not rise. Ships now carry almost no
  assault on these maps: a one-soldier Trireme cannot carry 20 (as `INVASION` found). An unseen garrison is still
  a guess of at least 4.
- **Not judged in games**: the fixes marked *. The walk to an open coast has a unit test; the count and the
  forecast in `boats_board` have none of their own (the crossing test needs the full force).
- **Review** (seeds 1, 4, 6, 8 of the branch, 300 turns: 27 stacks left in boats, no fleet sailed). Seed 4 turn 191
  (11 defenders) and seed 1 turn 245 (8) fell to the first wave. Found and fixed:
  - The whole army went, not the force: 36 across for a need of 17 (seed 1), 40 for 19 (seed 8, in the author's
    game). Those landed and on their way now count toward the need.
  - The fourth crossing (seed 8, turn 154) that hunted in the field: the city was no longer a target, although the
    stacks stood beside it with several times its garrison's strength. At war, those landed now keep it, whether
    or not anyone could follow; which of the tests had dropped it was not traced.
  - No landing without a chance (`landing_hopeless`), else a withdrawn stack was landed again; and a landed attack
    was called hopeless only with telemetry off when the forecast still gave it some chance.
- The fixed build was played only to turn ~145 (seeds 1 and 8): see the crossing of seed 8 turn 128, two stacks (15 soldiers
  for a need of 11) and no more, where the branch sent 25.
- **Open**: a force that stops short of its need in port waits without end (seed 8: 26 of 29 from turn 220 to past 256;
  seed 4: 23 needed, from turn 154 to 187). Boats have no patience as fleets have (`FLEET_PATIENCE`).
  Since 2027-01-01 a force that has stopped growing leaves or gives up (`gives_up`); one that grows slowly still waits.

## Wars judged by one bar, the ending's wars first, and demands among the AI (2026-12-27)

**What for.** The autopsy of 11 games (seeds 1-11, 6 civilizations, Standard, 300 turns) counted:
17 prepared dogpile wars, 10 of them given up as `edge_gone`, 6 within 3 turns of the declaration; 14 wars
prepared on another civilization's vassal, each cancelled the next turn (one player chose the same vassal
ten times in 45 turns); about 8 civilizations in 5 games that became vassals after Armageddon began,
when a vassal can no longer win; one full game with 83 player-turns in which another war stood in the way of
the war for a lifeboat; and no demand for gold by any AI, though the rules and the paying side existed.

**What.**
- `grand_plan::edge_gone`, `diplomacy::war_edge`: a spike's war is reviewed as the gate that began it
  measured it (the victim's other enemies counted, pact partners that stayed out not) and given up under
  two thirds of the leader's bar, 80% at most.
- `territory_check` refuses a vassal; its master is weighed on its own.
- A casus belli: the bar at 90%, 30 on the score, and a ready army declares on its last turn.
- A war prepared for 40 turns with less than half its army is dropped (`no_army`): two were declared
  with armies of 0 and 3 before this rule; in seed 1 it then dropped the one with 0.
- `ending::stays_free`: no capitulation and no vassalage while the ending can still be won.
- `ending::truce` for a lifeboat's holder as for the Endless Winter's; `victory_target` and the winter's
  rival by sea (`naval::amphibious_city`).
- `demand_gold`: AI leaders demand gold of weaker AI neighbours they do not like; never of a human.

**Games** (seeds 1, 3-7 of the autopsy, before -> after; the build before the casus belli's last turn was
traced, `no_army`, and the exemption of a coming vassal from demands): spikes ended by `edge_gone` 25 -> 6,
within 3 turns of the declaration 11 -> 0; won by the victim's capitulation 8 -> 12; `their_vassal` 18 -> 3
(not looked at one by one); wars 200 -> 177; civilization cities taken 146 -> 140;
147 demands paid, 66 gold each on average. A war for a lifeboat blocked by another, seed 1: 24
player-turns -> 0 for the seekers and the demonic side; seed 6: 94 -> 90, not improved, and not traced further.

**In review**: a civilization that wanted peace for the ending's war still refused it when offered, while it
was winning the other war (the conquest and press-conquest rules), so two such enemies fought on; it now
accepts (`judge_offer`). The master of a lifeboat's holder counted as another enemy, and peace with it would
have ended the war for the lifeboat; no longer. Both by unit test, neither seen in a game: seeds 3 and 6 play
as before. Seed 6's blocked turns are mostly one war between two seekers whose rival neither could attack yet, so
`truce` rightly stays off. Final build, seeds 1, 3 and 6, against the baseline: `edge_gone` 17 -> 4 (within 3 turns
9 -> 0), 95 demands paid, one `no_army` drop, 3 preparations dropped for the ending's rival; wars 127 -> 86,
civilization cities taken 86 -> 65 (the six games above: 146 -> 140).

**Kept**: each fixes a mismatch between two rules of the AI. The casus belli's part was not seen to
fire; kept as right.

**Not done.** Most of a seeker's turns during the ending are still at peace with its rival
(`ending::rival` takes the nearest target, reachable or not): it should prefer an owner it could fight.
A spike's army is still filled with units that do not count toward it: in the first 221 turns of seed 1, of 95
turns on which a prepared war with army enough waited, 85 failed `mustered` (57 of them with the army already
staged). Production does not read the spike's unit; the trace line `not declared yet` shows it. (Hunting Auric Ascended
was proposed and turned down by the owner: his city is the target.)

## Idle settlers, drafts, and prices the city AI left out (2026-12-27; the defect hunt, cities)

**What for.** 16 baseline games (seeds 1-16, 6 civilizations, Standard, 300 turns): 677 turns a game on
which a settler held with `no_site`; single settlers stood 100 turns and more, 40% of them (one traced game) in the
open field. The code said "wait in a city" and slept where it stood. Costs and war plans raise the
lowest value of a site (600) up to eightfold, for training settlers and for those already trained
alike. The other defects were read in the code: no civilization but the Bannor drafted, though Military State
allows three drafts a turn; the First Hearth's citizen in every city was not in its value; the
price of one more soldier left out the upkeep curve; Work Boats were counted over the whole empire;
missionaries for our own cities waited until no building was left; a road between two cities was
planned over nobody's land, where no worker built it, and gave up behind a mountain.

**What changed.**
- *Settlers* (`expansion::settler`, `sites::lasting_sites`): one with no site at the raised value takes one
  worth 600; else it walks to a city, and at 20 turns old, 5 of them standing still, with no site on its
  landmass and no way overseas, it is disbanded and its escort freed (the Mercurians' own rule, now
  everyone's; `civs/mercurians.rs` is gone). Not the last one in a city while sites across the water are left
  that no ship reaches: the review saw such a city train the next at once (seed 3: disbanded at turn 181, a new
  order at 182, disbanded at 205, a new order at 218).
- *Drafts* (`draft.rs`, from `civs/bannor.rs`): every civilization drafts a defender for a city in peril; at the
  full anger only for one besieged or with its garrison overwhelmed.
- *Upkeep curve* (`economy::field_soldier_cost_x100`): the next field soldier costs what the curve adds;
  a garrison's defender does not.
- *First Hearth* (`valuation::new_citizens_points`), *missionaries* (`production::missionary_home`, by what the
  religion opens in the city), *Work Boats* (`production::work_boat_wanted`, by water), *population hurries*
  (`empire::citizens_to_spend`: all the angry citizens, up to 3 for a city about to fall), *roads*
  (`workers::missing_road`: the way with the fewest new plots, nobody's land included).

**Games** (seeds 1-6 and 9, before and after, every change together; the games part early, so only the
firings are read). `no_site` holds 720 -> 84 a game; 6 settlers a game disbanded (after 6 of the 42
disbandings the owner trained another within 30 turns), 6.4 walks home; settlers left at the end 35 -> 13; cities founded 396 -> 397.
Drafts 0 -> 104, 48 of them the Bannor's (42 in one game) and 56 by 12 other civilizations; after 27 of
those 56 the owner still lost a city within 10 turns, so whether a draft saves the city is not shown.
29 missionaries for our own cities were ordered in 7 games, against 10 before by the old last step (now 1). The cities that
fell: 170 -> 178, to barbarians 6 -> 10 (the 16 baseline games range from 0 to 18; not explained). Civilizations more than the allowance of 35 soldiers at the end: 13 of 90 -> 9
of 93, the excess together 119 -> 145: a rich civilization at war still buys past it (Infernals: 75 counted, 909
of 2247 commerce), and the Balseraphs of seed 3 stood at 61 with research at 0%, which the price alone does not stop.

**Kept why.** Conceptually right, seen to fire, no win rate read. **Open:** a settler whose sites are on its
landmass but out of its reach (17 turns a game) still holds, since it is what tells its city to train
no other; no settler founds an outpost instead of being disbanded.
**Not checked:** a home missionary's score in the unit test was 2908, against 349 for the Temple he opens, the
rest put down to the state religion's happiness by reading, not by measurement.

## Governors, workers, money, and civics: eight counted failures (2026-12-27; kept)

Found by reading the code against 16 traced games of master (seeds 1-16, 6 civilizations, Standard, 300
turns). Compared at the firings on 8 of the seeds (1, 2, 3, 5, 9, 12, 13, 14), base against the change.

- **Two workers for one job** (`workers::jobs`, `View::jobs`). A tile was claimed only for the turn in
  which its worker chose it; a worker that walks for four turns is not asked again, so the next one
  asked took the same tile and arrived with nothing left. The tiles of our units' queued builds
  are now left to them. Choices of a tile another worker had chosen the same build for within 8 turns:
  40% of 2,782 (one base game) to 4-9% in the 8 games; workers with nothing to do no more often (about
  3,700 choices a game against 4,800).
- **A lifeboat's and a victory city's extra defenders** (`victory::guard`, `ending::guard`) were asked for
  only in cities run by hand, and placement counted them as spare. They are in the governor's quota, so
  in the ladder's too (the ladder still never waits on a defender no governor trains), and in
  `units::garrison_quota`, above its cap. By a test, not counted in games.
- **A bankrupt empire training a soldier in every city every turn** (`production::fallback`). With no
  building left and no process known, a city trained its strongest unit whatever the treasury: the
  Lanun of seed 12 trained about 135 Warriors, learned one technology between turns 93 and 129, and
  scrapped 21 Warriors the turn its war ended. An AI's city there now builds nothing until it can pay for
  a soldier (its garrison has its quota by then; a human's governed city still gets its order), and
  `finance::escape_tech` counts such cities' hammers for the first process that makes gold or research.
  Fallback units 149 to 8 (8 seeds; workers among them); the same Lanun learned 10 technologies between turns 93 and 129. This is
  neither of the variants dropped before (a worker in place of the unit; disbanding from 50%).
- **A vassal under the Economy mandate trained field soldiers and scrapped them**, and its trim killed ships
  that do not count. Its production stops at the two field soldiers the trim leaves
  (`finance::ECONOMY_FIELD_SOLDIERS`), for the barbarian force, casters, cards' units, and elites; the
  trim takes only soldiers that count; and a master keeps the mandate until its research is back at
  60%. Trims 184 to 41 (8 seeds), ships among them 16 to 0, of a type trained within the 10 turns before
  102 to 13 (what is left is the first trim after the mandate begins).
- **Civics changed without counting the anarchy** (`empire::anarchy_cost`): the turns of anarchy at the
  empire's output, over the horizon, come off the gain, as for a religion, and a civic whose own gain
  does not pay for the turns it adds is left out; `finance::civics_due` asks the same. Revolutions 586
  to 518, turns of anarchy 395 to 325, a civic adopted again within 80 turns 181 to 125 (8 seeds).
  What is left flips because the values move with the wars and the happiness caps (Aristocracy and
  Republic, mostly): a keep time, as a religion has, is the next thing to try, with the military civic
  and a structural deficit exempt.
- **Great Person points in a civic's value** (`valuation::GREAT_PERSON_POINT`, a building's 40 building
  points): Pacifism was priced by its costs alone. Republic's 25%, Arete's 20%, and Sacrifice the Weak's
  -20% count too.
- **The city perk** (`specialty.rs`, through `Controller::choose_specialty`): 12 of the 16 perks scored the
  same 40, so the order of the draw chose. Each offer is now worth what it does for that city, in building
  points; the choice is in telemetry (`specialty`). **Not seen in a game yet:** the CLI's controller
  wrappers did not pass the new hook on, so the 8 games below still took the core's default perk (two of
  them, replayed with the module built in, were the same games). The wrappers pass it on now
  (`wrappers_forward_every_controller_method`), and only the unit test shows the choice; count the
  `specialty` decisions in the next games.
- **Not done:** Muster in a governed city (`ext::process_terms`): its card is exiled (docs/EXILED_CARDS.md),
  so no game can reach it.

Over the 8 games (one of each seed, so this only rules out something massive) nothing large moved: cities 495 and 497, population 3,224 and 3,433, technologies 5,101
and 5,002 (summed over the civilizations alive at the end, 123 and 107 of them). Kept for the firings above.

## What the AI pays for, maps, and explorers in front of a barbarian city (2026-12-27)

**What for:** counts from 16 master games (seeds 1-16, 6 civilizations, Standard, 300 turns).
- Resources: 1576 purchase tries, 46 bought for gold. The one most valued resource was asked for,
  also one the seller refuses or that the buyer could not pay for (1378 tries); nothing cheaper was
  tried, and the offer came back every 5 turns. Gold per turn was never offered.
- Peace: all 17 peaces the losing side paid for were paid in part (10 to 380 gold against 45 to
  5,415 asked), to winners whose answer does not read a part payment.
- War bribes were counted at the briber's own value of gold: 769 cut short, 18 wars bought.
- No map was ever traded.
- Scouts stood 20 to 72 turns in front of barbarian cities: the best goal lay behind their units, and
  the nearest safe plot to it was the scout's own.

**What:** `trade::gold_for_price` pays an AI's price at the *receiver's* value of gold, whole or not at
all (resources, a peace the winner refuses for nothing, war bribes, maps). `buy_resource_offer` goes
down the resources we lack and the seller sells to the first we can pay for, by swap, gold, or gold a
turn out of a surplus at the target research share. `keeps_paying` ends such a payment after 20 turns
when it costs over 1.5 times the resource's worth. The payment must leave a surplus of a tenth of the
commerce at the peacetime research share: without that room a civ of seed 2 bought seven resources in
35 turns and stood at 20% research with 45 gold when it could end them. `hire_war_ally` tries the next enemy when one is
too dear. `map_offer`: map for map with gold for the difference, from 30 points (about 60 unseen land
plots). `units::safe_goal`: the best goal within 8 turns, else 24, that can be walked to over plots no
enemy in sight reaches, each turn ending nearer it on such a way. How far a goal is counts in steps of
that way (weighed by the turns of the straight way, two goals could win in turn), and from a plot we
know only the dark plots it sees count: without that the Scouts of seed 1008 stepped to and fro
between two plots, each with dark land two steps off that neither sees, instead of standing still.

**Games** (seeds 1-6, old against new):

| | old | new |
|---|---|---|
| resources bought for gold | 19 | 23 |
| for gold a turn | 0 | 103 |
| resources swapped | 44 | 44 |
| purchase tries without a payment | 653 | 349 |
| peaces paid by the loser | 10 | 0 |
| peaces paid to the winner on its demand | 14 | 16 |
| bare peaces | 25 | 17 |
| wars bought | 0 | 1 |
| map trades | 0 | 84 |

One game's trace showed gold-a-turn deals ended at turn 20 on a small change of price and the resource
bought again later; the 1.5 margin of `keeps_paying` answers that and was added after these games.
Most map tries (982 of 1083) end without the gold for the difference, a median of about 100 gold.

**Kept** because each fires where the failure was counted. Not measured: the explorers in full games
(the change is checked by a unit test only, not by a replay of seed 1008), and strength.

**Left:** the ships' own explorer step may have the same fault. An offer to a human is dropped by the
AI's own check whenever the payment is worth a point more than the resource, which rounding up makes
usual, so humans are seldom offered resource deals (settled 2027-01-01: `trade::payment_to_human`). No
map is offered to a human.

## Priests march with the armies; idle casters, Loki's tours, Call of the Grave (2026-12-27; the audit's casters)

**What for.** Read in the code and counted in the audit's games (six civilizations, Standard, 300 turns):
- **Priests at home.** `magic::combat_caster` asks for a spell for a fight, so a Priest of the Empyrean,
  the Overlords or Leaves was no combat caster, though all heal in battle: in seed 12 about 29 Priests of
  the Empyrean (the Malakim's ritual) spent 811 caster turns on the way to a threatened city and none
  with an army. No priest could join a stack (`stack_to_join` took arcane casters only), so the others
  walked behind it alone. Production left out the Overlords' and the Empyrean's priests for want of a map
  spell ("Priests for the armies" below): none built in 11 games with 57 conversions to those religions.
- **Idle casters** all went to the one most threatened city, chosen afresh each turn, and turned round
  when it changed.
- **Loki** with nothing to Disrupt cast Entertain at home: 389 of 389 casts, no gold.
- **Call of the Grave** (Ars Moriendi) was worth 0 and never cast; all its effect is in code.
- **The Trench** card's worth asked for a war with anyone, and the barbarians are always at war.

**What changed.**
- A priest that heals its squad (`magic::healer`) goes to an operation and joins a stack, spared as its
  mages are. One a squad, only in places the squads leave empty (`magic::healer_room`), the nearest
  priests first (`magic::called`). *Why only empty places* (`ffh battles`, 300 battles a line, Priests of
  the Empyrean):

  | attackers against defenders | units lost by the attacker / defender |
  |---|---|
  | 4 Champions / 4 and a priest, on 5 Axemen in the open | 0.34 / 1.68 -> 0.07 / 1.80 |
  | 4 Axemen / 4 and a priest, on a city's guards | 0.49 / 1.73 -> 0.12 / 1.87 |
  | 8 Champions / 8 and 2, two waves on 8 Archers in a city | 2.70 / 4.18 -> 3.07 / 5.15 |
  | 5 Champions / 5 and a priest (squads of 3 and 3), on 5 Champions in the open | 1.11 / 1.05 -> 2.19 / 0.92 |
  | 10 Champions / 10 and 2, two waves on 8 Archers in a city | 2.38 / 5.58 -> 2.94 / 4.10 |

  This is not the tier-1 back row without healers (2026-12-05), where a healer took a fighter's place.
- `Role::Priest` takes every priest that heals in battle, so all six religions' are trained at war.
- `casters::watch_city`: a caster or healer with no work watches a city scored as a city mage's, less for
  the square of the casters there or on their way, twice for a city where it is alone.
- `balseraphs::entertain`: at peace, no war prepared and nothing to Disrupt, Loki plays the rival city that
  pays most over 30 turns, by sheltered steps.
- `magic::call_of_the_grave_value`, also in FfH's terms (`casting::ffh_value`), by which the barbarians cast.
- The Trench asks `production::civ_enemies_at_war`.

**What the games showed** (seeds 3, 4, 7, 9, 12, 13, before the "twice where it is alone" of `watch_city`):
- Seed 12: priests joined a stack 25 times and went to a strike or a rally on 90 caster turns; turns on the
  way to a city to watch 831 -> 155, over several cities at a time. Some still went to and fro between two
  cities three tiles apart: hence the "twice". With it (one more game of the seed): 61
  turns, 12 joins, 59 turns to a strike or a rally; a little to and fro is left.
- Joins in seeds 4, 7, 9, 13: 8, 5, 4, 8. Overlords' priests trained: 4 in two games, where the baseline had
  none.
- Loki: 46 tour casts for 270 gold in three games (7, 9, 13). In seed 3 he had an island to himself, in seed 4
  Disrupt targets or wars. He left when a war was prepared.
- Call of the Grave: 99 casts in 127 turns in seed 12 (70 in the final game), the first for 862 damage on 27 enemies in reach.

**Checked by** `a_priest_takes_the_free_place_of_a_stack` (campaign.rs), `idle_priests_spread_over_the_cities`
(casters.rs), `healing_priests_are_trained_as_priests` (production.rs), `loki_entertains_a_rival_s_city`
(balseraphs.rs), `call_of_the_grave_is_cast_on_enemies_in_reach` (casting.rs) and
`a_trench_goes_where_our_units_hold` (cards_battle_arms.rs).

**Kept** as conceptually right; no win rate was measured.

**Left.** The Ars Moriendi now hurts every army within two tiles each turn it lives; if that is too much, it is
a rules question. A Priest of Winter and a priest upgraded from a disciple are reserve units and march as
fighters. The call for healers does not ask whether another operation has called the nearest already.


**Review.** A marching priest has a war wizard's unit AI, and two counts of mages took it for one, so a caster fewer was
asked for each; its promotions were valued as a mage's. Fixed (`production::count_mages`, `units::promotion_value`).

## World rituals that did nothing (2026-12-27; the autopsy)

- **What for:** the autopsy games (seeds 1-16 of master, 6 civs, Standard, 300 turns). Each completion of a world
  ritual doubles the next price, and the only limit was 20 turns of the best city: 11 of 60 starting players spent
  15 or more of their first 100 turns on them (Khazad, Doviello, Sidar, Svartalfar, Luchuirp), with settlers still
  to train. And the untargeted spells came when they had nothing to act on: Veil of Night (3 turns of ambushes) for a
  war 25 turns off, Into the Mist for 7 to 15 units, March of the Trees with nobody on our land (0 battles after
  5 of 5), Warcry again on units that still had it. Divine Retribution never came: it asked for two cities, and
  Mercurians mostly hold one. The four ordering cities of the empire kept asking one that was building a ritual, where
  nothing can be put in front of it. The Pact of the Nilhorn waited until a city had no building left.
- **What changed:**
  - `world_rituals.rs`: an empire of under 4 cities with a settler to found with trains that first (`expanding`); a repeat costs
    at most 8 turns of all our cities' production; one city with nowhere to found is enough; a spell of the moment
    must come within 8 turns; one that defends our land from enemies on it does not wait for the peril to end.
  - `world_spells::ready_for_ritual` asks for what the spell acts on: an army at the enemy's border or enemies on our land
    (Veil, Warcry), units without the promotion (Warcry 15, Mist 20), 10 forests and enemies on our land (March), 10
    enemy demons and undead with twice our side's attack (Divine Retribution). A Host alone is no war with a civilization for
    Raging Seas and Worldbreak; it still is for Sanctuary, which it fights on our land.
  - `civ_gate`: twice the price wants twice the use (Upgrade 4, 8, 16 golems; The Delve 4, 8 plots saved between two of
    our cities, those of the tunnels dug counted; the tunnel dug is the one that saves most). The Cull wants 6 units on a plot (was 3).
  - `governor::empire_cities` leaves out a city with a ritual under way, and the next city takes its place.
  - `production::nilhorn_pact`: the Pact as an army order at peace. `project_weight`: Birthright Regained, Genesis and
    Blood of the Phoenix weighed by their effect. No city starts a ritual the world holds one of when another
    completes it first (`beaten_to`; it does not foresee one started later, as the Infernals did at turn 102 of seed 3, eight turns before the Sidar lost theirs).
- **What the games showed** (seeds 2, 3, 4, 5, 6, 8 against the same seeds of master; seed 7 agrees). The 10 starting players of the
  Khazad, Doviello, Sidar, Svartalfar and Luchuirp had founded 3.3 / 4.6 / 5.5 cities by turn 60 / 80 / 100 (were
  2.8 / 3.7 / 4.4), with 90 of their and the other starters' turns by 100 in a ritual (were 264). World rituals
  completed: 105 -> 84. March of the Trees 5 -> 1, with 52 battles against civilizations in the next 5 turns (the five: 22, 0, 0, 0,
  0); Veil of Night 4 -> 2, with 4 and 7 (were 3, 0, 1, 24). Into the Mist's last of 3 was still followed by no battle in 15 turns. The Cull 8 -> 2.
  Orders to a city that could not take them: 314 -> 0. Genesis was built once. The Pact came
  at turn 101 to 127 in all six (were 114 to 176). Warcry (then at 25 units)
  and Divine Retribution (then within 8 turns) never fired. With 15 units and 20 turns (seeds 5 and 6 again) Warcry came three times,
  with 6, 0, and 0 battles against civilizations in the next 5 turns, and Divine Retribution twice, the first ever; the Khazad of seed 5
  dug 2 tunnels, not 4. So Warcry can still come as the fighting ends.
- **Left:** Rites of Oghma has no weight (its mana nodes fall anywhere, a rival's land too). The bribe's
  dogpile cap (`diplomacy.rs`, `team_get_at_war_count`) still counts Hosts. The tunnels are seldom entered: a unit takes one
  only when its turn starts on an end, and no path is planned through one.
- **What checks it:** `the_ritual_waits_for_the_settlers`, `the_delve_waits_for_a_way_to_shorten`,
  `mud_golems_do_not_start_the_upgrade`, `the_veil_waits_for_an_army_in_the_field`,
  `a_blanket_promotion_counts_the_units_without_it`, `the_trees_march_on_enemies_on_our_land`,
  `retribution_waits_for_demons_at_war_with_us`, `the_culls_ritual_waits_for_a_crowd_to_cull`,
  `the_capital_and_the_most_productive_cities_place_empire_orders`, `a_ritual_is_weighed_by_what_it_brings`,
  `the_pact_of_the_nilhorn_is_an_army_order`. No win rate was measured. All bars are ad hoc.

## Careers chosen for the enemy, Academies, beasts in the army, no upgrade downwards (2026-12-27)

From the defect hunt over 16 games of master (seeds 1-16, 6 civilizations, Standard, 300 turns).

- **Archetypes and specialties by what they do** (`units::Outlook`, `units::promotion_value`). The career
  choice read an archetype's growth and nothing at all of a specialty, so a birthmark roll of 0-23
  decided: 41 to 52 picks of each specialty in 4 games, Desert Fighter the same as Infantry Hunter. It
  now reads the fighting units of the civilizations we are at war with or prepare war against (else of
  all met, else the barbarians), the ground (our cities for a defender, else our land and those
  enemies'), and the share of the unit's blows that fall in assaults; the roll only breaks ties. Seeds
  3, 4, 7, old and new: Infantry Hunter 33 -> 60, City Assault 33 -> 57, Highlander 39 -> 63, Bully 29 ->
  95, Desert Fighter 43 -> 15, Winter Fighter 36 -> 17, Hero Slayer 22 -> 4, Mage Slayer 23 -> 9; Witch
  Hunter 184 -> 101. Bully leads because it applies most: a unit picks at level 3 or more, and most enemy
  units are below that. The worth of the archetypes' battle rules is a judgement, set so that those of a
  class stand about level against anyone (docs/PROMOTIONS.md, "Balance and roles").
- **City guards do not decide a career** (review; `Outlook::foes`). The counts above are from before this
  correction. The enemies' units were counted by the head, and five of them stand guard in each city, at
  level 1 and mostly infantry, which favoured Bully and Infantry Hunter, for a city's defender too, who
  never meets them. Guards now count only by the share of the unit's blows that fall in assaults. Not yet
  counted in games.
- **Magic for every unit that fights or heals by it** (`units::fights_by_magic`). Magic growth counted
  for two AI types only: not for the corps' Terraformer, Hemah, nor a priest. Physician taken 12 times of 16 offers -> 26 of 26.
- **The Great Sage's Academy** (`units::academy`). Nothing read `force_buildings`: 0 Academies in 13
  games. He founds one where its research over the turns left (100 at most at Normal speed) is more than
  his lightbulb gives. Seeds 3, 4, 7: 63 orders in 55 cities (seed 3 of the final code: 24 orders, 21 Academies built), the median worth 1500 research against a
  lightbulb's 560 (his flavors pick a cheap technology, and what is over its cost is lost).
- **Beasts of a civilization in its army** (`units::beasts_off_animal_ai`). Captured animals and the Pact
  of the Nilhorn's giants wandered by the barbarians' routine. Seed 6: the giants' owner attacked with
  them from its field stacks 5 times; in the old game twice, a giant alone against a neighbour plot.
  (Seed 11's Pact came at turn 224; its giants met nobody.)
- **No upgrade to a weaker unit** (`units::upkeep`): Manes and Adventurers became Scouts (24 in 16 games).
  A weaker target is refused; an equal one waits while a stronger one lacks only the gold.
- **Dropped: Freaks upgraded before their Freak Show.** The Freaks seen upgraded the turn after a show's
  Freak was trained were other Freaks: in seeds 3, 4, 7 all 19 of 19 orders ended in a show in that city
  within 15 turns.

Kept because each is right where it fired; wins were not compared.

## Items to fighters, the cards' units at peace, Expanded Hull, Corlindale's Peace (2026-12-27)

From the defect hunt over 16 games of master (seeds 1-16, 6 civilizations, Standard, 300 turns).
Checked on seeds 1, 4, 8, 10, 12, 14 and 16 (the build before a last fix: a scout also leaves an item
a fighter is already walking to), each game against master's of the same seed (the games part early,
so the counts are of behaviour, not a paired comparison).

- **An item goes to the best fighter on its plot** (`items::may_take`). The first unit by id that could
  cast the pickup took it: in 16 games 18 of 178 went to Workers, Caravans, Settlers, Scouts and summons
  that expire or are spent. Now the unit with the best rating of those that last and can fight or cast;
  a scout only where no fighter can come. In the 7 games: 12 such pickups by civilizations before, 0 now
  (the barbarians still take what they stand on).
- **Items and Treasure Chests are fetched** (`items::turn`). An item that lies where none of ours can take
  it draws an idle fighter within 10 turns by land; a chest draws the nearest idle unit, which opens it.
  Seed 10: a Staff of Souls and the Empty Bier walked to and taken in 3 or 4 turns. No chest was
  opened in the seven: only events give the AI one, so that half is shown by its test alone.
- **The cards' units wait for a war with a civilization** (`production::war_footing`). Any war plan
  counted, and everyone has one against the barbarians from turn 0. Seeds 1 and 8 had 6 orders with no
  war or plan against a civilization; the 6 such orders in the new games are all by civilizations
  mustering for a lifeboat in the ending, which the shared test counts on purpose.
- **A War Drummer for any war** once four field units march with it (its side is faster in every battle's
  first pass), a second against Fear. Four seats had held the Wonder and trained none; seed 8 now
  trained 2. What the speed is worth in a battle was not measured.
- **Expanded Hull** (`units::cargo_value`): worth 150 by the share of room it adds, to transports only.
  0 of 159 seats had ever taken it; units took it in 4 of the 7 games. The invasion and fleet planners read
  the ship's own capacity.
- **Corlindale's Peace** (`casting::corlindales_peace`): cast when we are losing a war to a neighbour by
  land and want peace in all. He played in 3 of the 7 games; it did not fire,
  and only its test shows it. Kept as conceptually right. What it takes off the Armageddon counter is not weighed.
- **Review of the fetching.** An engine was sent for an item the rules let no engine take, and after it the
  next one; a second unit was sent for the second item of a plot; badly hurt units and units beside our
  transport were sent; a way closed by a raid war held the unit every turn. All are refused now
  (the engine, the second item and the wound have unit tests; the transport and the raid war have none). Seeds 1, 8, 10 and 12 played
  the same games to the byte with and without this, so none of it had come up there.

**Left.** Which unit a given item suits (a mana staff, the Pieces of Barnaxus); a chest or item on another
landmass.

## Every civilization on The Marches (2026-12-27; a measurement, and the Doviello's plunder research)

**The census.** 240 games of 7 civilizations drawn at random (seeds 71001-71240, The Marches, Standard,
Normal speed, `--until-supremacy`, build of `1077ded53`); all 7 of every game count. No game crashed.
360 were planned; the run's time limit ended it after 240. The build is from before the Clan's goblins
and the heroes' fixed roles, so the Clan's row describes the old Clan. An even share of the wins is
14.3%; the average share at the end of the 7 is 1075 (an even seventh would be 1429; civilizations that
join during the game hold the rest). ± is one standard error; a win rate's is about 3.5 points at 100
games and 5 at 50.

| civ | games | win rate | alive at end | share@100 | share@200 | share@300 | share@end |
|---|---|---|---|---|---|---|---|
| Kuriotates | 46 | 33% | 91% | 1697 | 2060 | 1970 | 1971 ± 197 |
| Ljosalfar | 140 | 21% | 87% | 1458 | 1528 | 1398 | 1404 ± 90 |
| Calabim | 124 | 26% | 89% | 1139 | 1342 | 1381 | 1391 ± 105 |
| Balseraphs | 103 | 15% | 89% | 1658 | 1500 | 1338 | 1334 ± 82 |
| Doviello | 95 | 20% | 88% | 1076 | 1212 | 1284 | 1287 ± 117 |
| Malakim | 86 | 17% | 90% | 1578 | 1482 | 1272 | 1272 ± 102 |
| Elohim | 100 | 18% | 82% | 1450 | 1357 | 1185 | 1185 ± 99 |
| Sheaim | 94 | 11% | 93% | 1395 | 1136 | 1044 | 1045 ± 86 |
| Grigori | 51 | 10% | 88% | 1323 | 1152 | 1036 | 1041 ± 116 |
| Luchuirp | 94 | 16% | 85% | 1323 | 1203 | 1004 | 1003 ± 92 |
| Lanun | 100 | 11% | 86% | 1471 | 1132 | 977 | 980 ± 79 |
| Hippus | 107 | 16% | 82% | 1282 | 1147 | 972 | 975 ± 99 |
| Sidar | 46 | 4% | 85% | 1352 | 1117 | 990 | 951 ± 124 |
| Khazad | 81 | 11% | 83% | 1187 | 1053 | 896 | 898 ± 91 |
| Bannor | 118 | 7% | 84% | 1227 | 1004 | 794 | 796 ± 69 |
| Amurites | 94 | 10% | 78% | 1297 | 979 | 755 | 740 ± 66 |
| Clan of Embers | 101 | 5% | 88% | 863 | 751 | 695 | 694 ± 63 |
| Illians | 51 | 8% | 80% | 1207 | 738 | 627 | 629 ± 91 |
| Svartalfar | 49 | 4% | 76% | 1133 | 772 | 596 | 597 ± 99 |

- **Weakest** by share at the end: Svartalfar, Illians, the Clan (before its goblins), Amurites, and
  Bannor, each at least 3 standard errors under the average. Their order among themselves is not
  settled. The Clan is far behind from turn 100; the other four are at most a little behind then
  and lose most of the ground after it.
- **Strongest**: Kuriotates (few games, a wide error), then Ljosalfar and Calabim.
- **Doviello**: a little above the average (1287 ± 117), 20% of the wins. Not a weak civilization now.
- The October census (docs/AI.md, "The base AI per civilization") was another map, build, and scoring:
  compare places in the order, not numbers.

**The Doviello's plunder research** (docs/PORTING.md). The AI's raid forecast counts the research, and a
civilization with it raids under any leader. Paired games with the Doviello forced into slot 0
(`civ_ab.py --civs 7 --map Marches --seeds 70001-70064`, the tundra build against this one; 63 pairs,
the base crashed on seed 70051):

| | before | after | |
|---|---|---|---|
| win rate | 31.7% | 27.0% | seeds won by one side only 13 / 10, p 0.68 |
| share@100 | 1082 | 1097 | t 0.43 |
| share@200 | 1290 | 1259 | t -0.24 |
| share@300 | 1383 | 1283 | t -0.61 |
| share@end | 1385 | 1287 | t -0.60 |

No measurable effect. It fires, and is too small to matter: in 16 of those games replayed with telemetry
(seeds 70001-70016) it paid in 14, about 10 times a game, 266 research a game (at most 922), about 0.5%
of the research they made. Kept as a small bonus that fits them; the number would have to be several
times higher to show in the games.

## The Clan's goblins and the Horde (2026-12-27; a rules change the AI answers)

The rules: docs/PORTING.md, "The Clan's goblins", and docs/CRUSADE.md, "The Horde".

- **Ratings.** A goblin's -20% counts in `view::type_attack_power`, `type_defense_power`, and
  `production::defense_base` (`GameData::unit_race_power_percent`).
- **Warrens.** Valued by the goblins' share (at least half); in their city `best_unit` counts a goblin's
  output twice.
- **The ritual** starts once 4 cities would send a squad, in war or peace (was: 60 barbarian units and
  no war with them).
- **The host** (`horde.rs`) plays each squad by itself with the crusade Host's attack bar.

Looked at, not compared (12 games, 250 turns): the hordes marched in all 12 and took 10 cities. The Clan's
strength against the build before was not measured (a rules change).

## The Doviello's tundra (2026-12-27; a rules change the AI answers)

Tundra gives the Doviello +1 production (docs/PORTING.md, "The Doviello work the tundra"). No AI
code: plot values read the terrain's civilization yield. Paired games with the Doviello forced into
slot 0 (`civ_ab.py --civs 7 --map Marches --seeds 70001-70064`, Standard, Normal speed, their
Pack-Hardened units on both sides; 61 pairs, even share of wins 14.3%):

| | before | after | |
|---|---|---|---|
| win rate | 13.1% | 29.5% | seeds won by one side only 2 / 12, p 0.013 |
| share@100 | 984 | 1065 | t 2.21 |
| share@200 | 819 | 1231 | t 3.63 |
| share@300 | 777 | 1337 | t 4.19 |
| share@end | 762 | 1338 | t 4.23 (an even seventh is 1429) |

Before, they fell behind from turn 100 on; after, they hold about an even share. The wins are above
even but rest on 18 games: watch them when the civilizations are next compared. On the maps without
homelands (Fractal, the default of `ffh stats`) they seldom have much tundra: not measured.

Three games crashed and are left out, in code this change does not touch: old build, seeds 70012 and
70047 (`crusade_lend` -> `unit_convert` on a unit already gone); new build, seed 70051
(`reach::Flood::visible_enemy` -> `unit_is_invisible` on a unit already gone).
**Since:** fixed the same day. The first two: the AI lent a crusade a Caravan standing in an enemy's
city, and the Host's copy made there took the city. The third: a Host unit died as its crusade ended
and dropped an item that stayed the Host's, whose slot was then reused (docs/PORTING.md, "What a crusade may
be lent"). All three games now finish.

## The Sheaim win only the demonic way (2026-12-27; a rules change the AI answers)

They could win by a lifeboat too, and the AI played them as mortals (docs/ARMAGEDDON_ENDING.md,
"Winning"). Now their route is `Doom` from the start, they prepare no lifeboat, and in the ending
they raze the mortals' lifeboats and leave Carcosa to the Infernals. The code already did this for
the Infernals; what is gone is the +8 to `Doom` for a civilization on both sides, since none is. Not
measured (a rules change).

## Lifeboats seen coming (2026-12-27; a rules change the AI answers)

The Tower of Mastery, the final Altar and Ascension are seen by everyone while built, and one completed
late puts Armageddon's timer back up (docs/ARMAGEDDON_ENDING.md, "Seen coming, and time to answer").

- **Once Armageddon has begun** (`ending::under_way`), Ascension under way is everyone's target, a
  lifeboat holder's too, at a lifeboat's value. A Tower or an Altar under way is one for the demonic
  side and for a civilization without a lifeboat, at half that and after the lifeboats that stand. A
  holder leaves it alone: both would win.
- **Its own wonder** is never set aside (`world_rituals::locked`, as any ritual) but for a city about to
  fall, and is hurried with citizens only: the rules refuse the gold it used.

Not measured (docs/AI.md, "How AI changes are checked": a rules change). Before 100 nobody goes to war
over one being built.

## The Endless Winter (2026-12-26; a rules change the AI answers)

Ascension now begins a victory that shuts out every other (docs/ARMAGEDDON_ENDING.md), and The Draw
is gone. Before it, 45 games with the Illians (Small, 4 civilizations, to the end) had The Draw twice
and Auric once.

- **The Illians** build the Ascension first of all their rituals once they know Religious Law, broke
  or slow, if they can win by it and finish 15 turns before the end they count on
  (`civs::illians::ascension_pays`). A vassal does not. Auric goes home for the last quarter of the
  timer.
- **Everyone else** takes the winter's city for the first target of the ending (docs/AI.md, "The
  Armageddon ending").

**What the games showed.** 11 games (Quick, Small, 4 civilizations, seeds 9203-9220 without those
where the Illians were a vassal or out by turn 200), Auric given to the Illians at turn 200 and the
counter set to 100, played to the end. With the first version the strongest rivals wanted his city
and mostly stood by. Asked every tenth turn what held each back, the answers were:

- *Peace while losing.* A rival that lost the first battles took peace, and with it lost the game:
  nobody who would lose by the winter makes peace with its holder now (`ending::no_peace`).
- *Preparing.* Up to 40 turns of a 67-turn timer: 12 at most now (`THRONE_WAIT`).
- *Another war in preparation:* dropped for the holder's.
- Left as they are: one-city civilizations, those a quarter as strong, and those with no way
  through closed borders.

After it the winter's enemies stood at war with the holder in 61 of the samples (46 before). Auric died in
3 of the 11 games, in the field each time, and his city was never taken; the winter won the other 8. The
games start from an Auric nobody had to pay for, so 8 of 11 is not how often the Illians win.

Nothing forced: 23 games (`ffh stats --seed 9101..9124 --civ CIVILIZATION_ILLIANS --turns 690
--until-supremacy --detail`; 9108 panics, before this change too) had the Ascension twice, and the
winter won both. In 12 the Illians ended as a vassal and in 4 dead, which is what keeps it rare.

Not done: crossing the sea to his city; the Illians keeping him out of a losing battle before the last quarter.

## Bannor drafting (2026-12-26)

The new Bannor allowance is available before Warfare. In `civs/bannor.rs`, after Donal
recruits, visit cities in `View::peril` by descending shortfall. Draft the strongest
affordable defender, preferring lower population cost on a tie. Under Crusade at war,
use spare drafts for attackers paid for entirely by angry citizens, unless military
support is already heavy.

In eight Tiny games (Sabathiel first, three civilizations, Fractal, seeds 1–8, up to 200
turns), the first version drafted 116 soldiers. In seed 5 on turn 175, a city with
18 units on its tile had 26 turns of draft anger and all 5 citizens angry. The AI now
waits for that city's timer to expire before adding more anger. A draft that adds none
is still available. In the same setup it drafted 66 soldiers, 42 before Warfare and 11
under Crusade. All eight games saw drafts. A controller wrapper checked the turn count,
population floor and absence of stacked anger just after the Bannor played, before the
end-of-turn reset. These are usage checks. The effect on balance is unknown.

## The Sheaim choose what their Planar Gates call (2026-12-27)

- **What for:** a rules change (docs/PORTING.md, "The Sheaim's strength is the Planar Gate"): the gate no
  longer rolls, its owner sets it.
- **What:** `civs/sheaim.rs` sets each gate every turn (`code_effects::gate_creature`): the hammers it would
  call within 25 turns under the limit, less for a kind the owner already has. `summons_value` values a gate by
  its best creature, and a building by what its creature adds. The gate's price is halved.
- **Not measured** (rules changes are not gated on it): how many gates the AI now builds, and what they bring.

## Settlers cross in boats, and Hyborem knows Sailing (2026-12-25)

- **What for:** Hyborem comes to a small island in 11 of 16 games and stays at one or two cities. With Sailing
  a land unit crosses water in boats, without a ship (docs/NAVAL.md, 3.2), but the AI never took a settler across so: one
  with no site on its landmass waited in port for a transport.
- **What:** `expansion::settler_in_boats` (docs/AI.md, "Settling in boats"), for every civilization. The
  Infernals know Sailing when they come (docs/PORTING.md). An AI settler on its way in boats boards no ship it
  passes (`unit_founds_over_water`): in one game a Trireme with room for one had taken the settler and left the escort.
- **Games** (16 seeds, six civilizations, Quick, Small map, 195 turns, one run each):

| | before | with it |
|---|---|---|
| Hyborem's cities, median (mean) | 2 (2.4) | 2 (3.0) |
| on the 11 small islands, median | 2 | 2 |
| cities he founded / captured, all games | 31 / 10 | 31 / 22 |
| his share of the world's score, median | 7.95% | 7.24% |
| the others' cities, all games | 549 | 548 |

- Settlers of all civilizations set out in boats 26 times; 18 of the trips had a city founded within 22 turns,
  2 were too late to tell. Of the 6 others, 4 stopped on land with no site left (a rival had founded beside one); the last
  2 were not followed to the end. All civilizations together founded 59 cities overseas, as many as with Hyborem's
  free Sailing alone: no gain in number shows.
- **It does little for Hyborem:** two of the 11 islands went from 1 and 2 cities to 4; the others did not grow.
  His settlers there hold with `no_site`: by the time he comes (turn 90 to 95) the coasts he knows in range
  are taken. Most of the extra captures are on seeds with a large landmass, by land. Kept as a conceptually
  right change (a gap for every civilization).
- **Tried before, not in the game:** landing him on the roomiest open landmass 8 plots or more from every
  capital gave a median of 5.5 cities, 55 captures and a 16.7% share on the same seeds.

## Hyborem at counter 25, and the Infernal Pact for the Contract (2026-12-25; a rules change the AI answers)

- **What for:** the time Hyborem had to grow hung on when somebody learned the Infernal Pact (or on the
  counter at 75). He now comes at 25 and only then, and Hyborem's Contract needs the Pact (docs/PORTING.md).
- **The AI:** `grand_plan::faith_techs` rushed the Pact to call the Infernals. It now rushes it for the
  Contract, for a civilization on the way to Doom that is not on the demonic side yet, while the Contract is
  untaken. The Sheaim, demonic already, no longer rush it.
- **Games** (16 seeds, six civilizations, Quick, looked at every 5 turns; no base was run):

| | median | range |
|---|---|---|
| Hyborem arrives, turn | 95 | 90-95 |
| from then until the counter reaches 100, turns | 130 | 95-155 |
| his share of the world just before 100 | 7.8% | 3.3-28.9% |
| his cities just before 100 | 2 | 1-6 |

- He was alive at 100 in all 16. The Contract was completed in 1 of 16, and all 16 ended in a mortal victory.
- **Open: he has the time and does not use it.** In 10 of the 16 he had as many cities (1 or 2) 100 turns after
  he came as 25 turns after. Not looked at: why, with two Settlers in his host, he held only one city at each of those looks in six games.

## Ships break ice only at war (2026-12-25)

- **What for:** the Marches now have a row of Sea Ice along the north edge and bridges from it to the
  continent (docs/MAPGEN.md, "The Shelf"). The AI's Break ice order (`sea_ice.rs`) had any idle ship
  within 4 plots of its cities break the ice beside it, and broken ice never comes back, so
  peacetime ships would wear the road away.
- **What:** the order is given only while at war with another civilization, when the ice is a way for
  its armies. The Illians still break none.
- **Games:** none measured (a rules change the AI answers); three Marches games of 150 turns ran
  without a fault. The AI does not plan for the ice road or the Rim's current: its paths use them when
  they are the quicker way.

## A Caravan for every free route (2026-12-25)

- **What for:** half of the route slots stood empty while the best route on offer repaid its Caravan in 2
  to 6 turns. Counted in 4 games of 260 turns, the empty slots by cause: before turn 100 no Cartography
  (68%); turns 100 to 150 one Caravan trained at a time and planned every 5 turns (80%); after turn 200
  civilizations with one city, which asked for none (56%).
- **What:** one Caravan for each free route at once, each for the next best plan; one from an only city
  too (a foreign route); both must repay within 15 turns. A Caravan establishes as soon as it stands in
  an origin. Cartography is worth in research what the first routes would pay. docs/AI.md, "Caravans".
- **Games** (24 paired seeds, 300 turns, against 9f09f26f, together with the entry below; a
  civilization's mean, the difference with its standard error):

| | turn 100 | turn 150 | turn 200 |
|---|---|---|---|
| open routes | 0.61 -> 1.36 (+0.75 +-0.08) | 2.30 -> 2.59 (+0.29 +-0.16) | 2.16 -> 2.76 (+0.60 +-0.21) |
| civilizations with none | 59% -> 28% | 15% -> 12% | 28% -> 19% |
| commerce | 72 -> 84 (+11 +-3) | 231 -> 213 (-18 +-18) | 313 -> 335 (+22 +-38) |
| research | 59 -> 71 (+12 +-3) | 195 -> 180 (-15 +-15) | 253 -> 252 (-2 +-35) |

- **Kept.** The gain is clear until turn 100; later it is lost in the noise of the wars. It costs a tenth of a
  city at turn 100 (4.58 -> 4.44 +-0.07). Not looked at: why only 2.6 of 3.8 slots are filled at turn 150.

## No spike on a rival's victim (2026-12-25)

- **What for:** 42 of 237 spikes in 24 games ended with the victim another's vassal: a beaten
  civilization capitulates to the enemy that did it the most damage.
- **The estimator:** a rival at war with the victim, at twice its power, that we do not outdo by half. When
  the spike began it held for 25 spikes: 14 victims became the rival's vassal, 4 died, 1 became ours. When
  the war was declared it held for 15, and said nothing (3 theirs, 3 won). So it is asked only when the
  victim is chosen. Being ahead in the fighting, asked as well, found 6 where this found 13 (17 games).
- **What:** `grand_plan::beaten_by`, for the plan's own spikes and those of the territory rule. A victim that
  becomes our vassal is recorded as won (what we do next is the same), and one lost before our war began
  costs no rest.
- **Games** (the same 24): victims lost to another's vassalage 3.5 -> 3.8 a game, dead 3.4 -> 4.5, spikes at their
  goal 0.7 -> 1.25, given up for power 3.5 -> 2.5; captures 22.3 -> 23.9 (+1.7 +-2.0). The spikes it stops
  are few, and most victims lost are attacked by the rival after we chose them (28 of the 42 did not
  have the flag), so the count did not fall.
- **Kept on judgment** (the spikes it stops were nearly all lost). A next step would have to foresee
  the rival's war, or give up a preparation once the rival is winning; the second was not tried, because
  the flag is worth nothing by then.

## The Council of Esus's agents (2026-12-23)

With the Council's new rules (docs/ENGAGEMENTS.md "Ambush", docs/SIEGES.md "Deserters", docs/RAIDS.md
14.10) its AI follower declares raid wars and sends agents to spread it abroad (`esus.rs`). Over 24
games of 300 turns (Standard, 6 civilizations): the Council was adopted in most, a follower chose raid
wars in 14, and an agent spread it only 3 or 4 times, in 2. A treasury asked for before setting out
stopped 80% of the turns; without that condition the count did not move (4). What remains: the
religion is already in 7 foreign cities or more, so that the next costs over 200 gold (in about half
of the turns that get that far), and the units of the religion guard cities, march in armies or
are heroes. So the AI has little from the betrayal: over 14 games its followers fought 196 battles at
foreign cities, 27 of them at a city with the religion, and guards deserted before 3. Not pursued
(a rules change is not gated on the AI); a next step would be a unit trained as an agent before a war.

The guardrail (64 games, 300 turns, against b6ddb4da0) was flat: at turn 100 5.2 cities and 15.6
techs on both sides; cities taken by civilizations 1700 and 1639, by barbarians 94 and 83;
eliminations 205 and 189; raid wars 226 and 274. A turn costs the same (96 and 93 ms).

## How the entries were measured (the rules until 2026-11-03)

- Development: `crates/ffh-cli/scripts/civ_ab.py` (or `ai_metrics.py` / `ab_compare.py` for
  generic changes) on development seeds, against the base, the other changes switched off.
- Validation: seeds never used to choose anything, the change on against the same binary with it
  off (`FFH_AI_CIV_OFF` for a civilization's logic). Keep only if neither the win rate nor the
  share at the end falls. Seeds 1-40 chose among variants and flatter them: in round 5, five of
  the nine civilization changes kept after development lost on fresh seeds 5001-5064. Seeds used
  for a validation are spent; the next validation takes new ones (6001+).
- A result from a handful of games is a hypothesis: the Infernal change below looked like
  +500 share over 6 games and was -29 over 60.
- Before reverting, look at the games: replay the seeds where the change fired with
  `FFH_AI_TRACE` (a throwaway trace line is fine on a scratch branch; it must not change the
  checksum) and compare the snapshots per checkpoint (`civ_ab.py --load`, the snapshot fields).

## Governments start equal, favourites tip the scale, council members are friends, and more building effects count (2026-12-23; the entity audit, owner's decisions)

- **What for:** F214, F215, F330, F143, F204, F335, F337. Nearly every AI ended in City States or
  Aristocracy: their XML weight, 300 a city, was kept because a government decides who runs the cities, but
  the AI governs under Theocracy, Republic, and Magocracy too. A leader's favourite civic was worth 300 + 50 a
  city, more than any civic's effects, so Conquest and Slavery were held at a clear loss. The bonus between
  members of a council was read by nothing. Golden ages, granted resources, and spell resistance were worth 0.
- **What changed:**
  - `empire::government_weight`: every governed government has the option's highest weight (Theocracy with a
    state religion to use), so their effects decide. Despotism and God King keep their negative weights.
  - The favourite adds `CIVIC_SWITCH_GAIN` (100) once, in `civic_value`, on both scales.
  - `relation_parts`: `fellow council member`, +3 (Overcouncil) or +1 (Undercouncil).
  - `production::generic_building_value`: `valuation::golden_age_points`, `mana::free_bonus_value` (without the
    buildings the mana allows, whose value would ask for this one again), and
    `code_effects::spell_resistance_value`. All at half of a plain reading or less, as an earlier version that
    valued the Brewing House, the Tailor, and the Jeweler took production from the army (docs/AI.md, "Looked
    promising on development seeds").
- **What the games showed** (seeds 48-59, the same 12 games before and after; share of the players' turns):
  Aristocracy 56% to 33%, City States 16% to 12%, Republic 0% to 23%, Magocracy 0% to 5%, Despotism and God
  King unchanged (19%, 8%). Theocracy stays rare (0.3%): its happiness and experience are seldom worth more
  than the others' gold and commerce. Conquest 12% to 10%, Slavery 3.0% to 2.3%. Players that had a Brewing
  House 22 to 41, a Soul Forge 3 to 8, a Tower of Alteration 9 to 18, a Bone Palace 14 to 17. Units alive at
  the end 8,467 to 8,176, cities 581 to 574: the buildings did not push out the armies. No win rate was looked at.
- **What checks it:** `governed_governments_start_equal_and_a_favourite_only_tips_the_scale` (empire.rs),
  `fellow_council_members_like_each_other` (diplomacy.rs),
  `golden_ages_resources_and_spell_resistance_are_worth_something` (production.rs).

## Supplies and great people go to the best city they have a way to (2026-12-23; the entity audit)

- **What for:** F1968, found in the code. Supplies, a Great Prophet with a shrine or a stage of the Altar to
  build, and a Great Engineer with a wonder to rush chose one best city from the flood, which crosses land under
  open borders and unseen land, and walked only over safe land. When the rules refused that city no other was
  tried: Supplies held every turn, and a great person passed over work he could walk to.
- **What changed:** each ranks its cities as before and takes the first it has a way to
  (`units::first_with_a_way`), by that way: also through open borders. `victory::altar_work` returns every city
  that can take the stage, the capital first. A way refused only for danger is still waited for.
- **What checks it:** `builders_go_to_the_best_city_they_have_a_way_to` (units.rs) and
  `a_great_prophet_makes_the_altars_stages_and_the_final_altar_is_built` (lifeboat_prep.rs). No games were
  played for it and no win rate was measured.

## A war asks for a way, and an assault for a port on the target's sea (2026-12-23; the entity audit)

- **What for:** F1962 and F1963, found in the code. The staging port of an overseas assault was the coastal
  city nearest the target, also one on a lake or another sea: the fleet was built where it could never sail
  to the target. A war of conquest was chosen, prepared, and declared on a neighbour by plot distance alone,
  also one behind mountains or a third team's closed land: the army never got there.
- **What changed:**
  - The staging port is the nearest one whose ships can sail to the target's coast (`naval::Waters`); with
    none there is no assault on that city.
  - The land reason for a war needs a way (`diplomacy::land_way`): in the war of expansion's gate, the victory
    plan's, the prepared war each turn, and the spike's choice of a victim. Land of a team we are at war with,
    have open borders with, or that joins the target's side is open, and so is unseen land. Without a way the
    sea is asked as before. One flood per target in each review, after the cheap tests.
  - A target with cities on our landmass that we cannot reach by land counts as a war by sea: the loaded fleet
    is its army at the border (`naval::invasion_ready`).
- **Left:** no assault by sea on a city of a landmass where we have a city, so a civilization that shares only
  our landmass and lies behind closed land is no target. A raid war, the threat estimates, the council's
  votes, and the probes still go by distance.
- **What checks it:** `the_staging_port_lies_on_the_targets_sea`, `a_loaded_fleet_is_ready_for_its_war` (naval.rs),
  `a_neighbour_behind_closed_land_is_no_target_by_land`,
  `a_neighbour_behind_mountains_is_no_target_by_land` (diplomacy.rs),
  `a_neighbour_behind_closed_land_is_no_victim` (grand_plan.rs). No games were played for it and no win rate
  was measured.

## Operations and reinforcements only over open land (2026-12-23; the entity audit)

- **What for:** F1952, F1961, F1964, F1965, found in the code; nothing was counted in games.
  - F1952: an operation could take a city that no way leads to (peaks or a third team's closed land between);
    its stacks marched as near as they could and stood there.
  - F1964: field units cut off from the main army counted as coming to it, so no reinforcements were ordered;
    cities beyond the border could be ordered to train them.
  - F1961: the Paymaster and the Masker cannot fight, and the rules refuse such a unit every plot an enemy can
    strike. Asked without `MOVE_IGNORE_DANGER`, no stack at the front had a way, and the Paymaster went home.
  - F1965: only the best 8 Trading Post sites were asked for a way (with four workers in a city, 2 tiles), and
    the best sites lie side by side: one barrier hid every site elsewhere.
- **What changed:**
  - `campaign::candidates` leaves out a city that none of our cities and stacks on its landmass has a way to;
    the force, the committed stacks, and the second operation count only stacks with a way (`campaign::Ways`).
    The land of every team the war brings in is open to it, before the declaration too; enemies in the way are
    no bar. When some target can be reached by a stack, those none can reach are passed over, a master's
    Assault waypoint included.
  - `armies::coming` counts units whose group has a way to the army, and orders in cities on ground joined to
    it (`campaign::open_ground`); `order_cities` draws only on those cities.
  - The Paymaster and the Masker join a stack danger aside. All Trading Post and Wheeled City sites are asked;
    after a refusal only those on the unit's own ground get a path search.
- **To watch:** a war whose targets are all out of reach has no operation, and `needed_force` asks for no army.
  Like the path finder, `Ways` reads the true ground, seen or not.
- **Left:** the Paymaster walks to the stack without an escort. Production (`production::field_army`) still counts an
  attacker of ours wherever it stands.
- **What checks it:** `a_city_without_a_way_to_it_is_no_target` (campaign.rs),
  `what_has_no_way_to_the_main_army_is_not_coming` (armies.rs), `a_paymaster_joins_a_stack_near_the_enemy`,
  `a_trading_post_site_without_a_way_hides_no_other` (cards_economy.rs), and
  `a_masker_joins_a_stack_near_the_enemy` (cards_map_rules.rs). No games were played for it and no win rate
  was measured.

## Every walk and voyage asks for a way (2026-12-23; the entity audit)

- **What for:** F1948, F1949, F1950, F1951, found in the code. Goals were chosen by plot distance, by
  landmass, or by the reach flood, which crosses unknown land and ice. The rules refuse a move without a
  way, the group skips its turn, and it chooses the same goal the next turn. Rounds 17 and 18 had fixed
  this place by place, so every order to move in `crates/ffh-ai` was read this time.
- **What changed:** a goal is taken only when the rules find a way to it (`naval::has_way`,
  `naval::first_with_a_sea_way`, `units::city_with_a_way`); without one the next goal is asked, then the
  group's other work follows.
  - *Ships:* escorts, guard posts, seas to patrol, healing, gathering, attacks (also the barbarians'), and the
    coasts an assault fleet sails for. Transports that cannot sail to the staging port ask for no escort.
  - *Stacks:* a vassal's waypoint, the main army, cities in peril, escorts, healing, hunting, gathering, the
    rally city, the city a short main army musters in, the ring round a target, the landed army, and the allocator's relief.
  - *Units with goals of their own:* Loki, Rantine, the Svartalfar kidnapper, the Infernals' Manes, raiding
    armies, stranded armies, casters (also apprentices going to study), defenders, threatened workers, a
    worker sent to build a Trading Post, the Paymaster, Bastions, powder
    charges, Wheeled Cities, a Crusade's Host, and barbarians.
  - *Home:* Caravans, raiding parties, and the player's automated explorer walk to the nearest city they have a
    way to.
- **Left:** the staging port is still chosen by distance (**Since:** settled the same day, "A war asks for a way"). A raid is weighed before its declaration without
  asking for a way, since the land is closed until then. `campaign::under_way` still counts turns by the
  flood. A stack marching on a target without a way goes as near as it can (**Since:** such a city is no
  target, "Operations and reinforcements only over open land").
- **What checks it:** `an_escort_has_a_way_to_the_staging_port`, `a_reachable_sea_has_a_way_to_it`,
  `a_warship_posts_at_a_port_it_can_come_to`, `a_damaged_warship_heals_in_a_port_it_has_a_way_to`
  (warships.rs), `a_fleet_reaches_only_its_own_waters` (naval.rs),
  `a_stack_without_a_way_to_its_goal_does_other_work` (military.rs),
  `a_commissioned_main_army_walks_to_no_city_without_a_way` (armies.rs),
  `an_apprentice_studies_in_a_city_it_has_a_way_to` (magic.rs),
  `a_defender_goes_to_a_city_it_has_a_way_to` (units.rs),
  `a_stranded_army_goes_to_a_port_it_has_a_way_to` (stranded.rs),
  `the_party_does_not_set_out_without_a_way` (raid_wars.rs),
  `a_stack_of_the_host_goes_to_a_city_it_has_a_way_to` (crusade.rs),
  `rantine_without_a_way_does_not_set_out`, `a_shadow_without_a_way_does_not_set_out_to_kidnap`, and
  `a_manes_walks_to_a_city_it_has_a_way_to` (civs). No games were played for it and no win rate was
  measured.

Cost: a path search for each sea a warship could patrol took half of the CPU time of some late games
(18 saves resumed for 20 turns: median +14%, worst +86%). One flood of the ship's own waters
(`naval::ship_waters`) now answers for all seas: median +4%, total time as before the change.

## No research toward the Airship (2026-12-23; the entity audit)

- **What for:** F1912. No AI code trains, loads, or flies the Kuriotates' Airship: a land unit that
  carries units, while every transport role asks for a ship. Its one way in, the Frigate's upgrade, was
  closed (F1759). Research still went toward it: in two decision logs of the fifth game batch, 7500 of
  Astronomy's 7577 points were for it (1500 for a unique unit's tech, 6000 for the plan's own content).
- **What changed:** `civs::unused_carrier` leaves it out of `unique_unit_tech_value` and `own::needs`.
  Astronomy counts for its other uses as before.
- **Left:** the unit stays unused by the AI. Flying it (an inland empire's settlers and armies over water or
  mountains) needs load, fly, and unload code of its own: the owner's choice.
- **What checks it:** `the_airship_is_no_research_goal` (civs/own.rs). No games were played for it and no
  win rate was measured.

## Ships and stacks that stood for want of a way, and settlers aboard explorers (2026-12-23; the entity audit)

- **What for:** the usage records of the audit's fifth game batch (seeds 48-71) and the code.
  - F1922: the stacks nearest the staging port were committed to the assault also without a way there, and
    refused a friend's land: they stood every turn, and the port counted them and trained nobody instead (066
    Luchuirp: 553 group-turns of the job, 1 sailing; that this stack had no way is inferred).
  - F1928: a settler boarded the sea explorer in port, which never looks at its cargo (062 Calabim: 94 turns
    aboard, until it died); soldiers could too.
  - F1929: the flood takes unrevealed land for open water, so an explorer chose the same goal without a way
    every turn (062's Caravel stood 86 turns at sea). A settler's ship chose its landing the same way.
- **What changed:** `committed_groups` and `staging_army` take only groups in the port or with a way to it
  (`units::route_flags`, open borders included), and `amphibious` walks that way or leaves the stack to its other work.
  `takes_army` (invasion, `stranded::board`) and `takes_settlers` leave explorers out; an explorer with cargo
  becomes a transport at once, and gives its orders that turn (it lost a turn: a new AI type is a new group).
  `sea_explore_target` and `ship_site` take the best goal with a way (`first_with_a_sea_way`: all goals are asked,
  since those behind one strip lie side by side); the ships counted for a waiting settler or army need a way too.
  A port trains no explorer near a ship of that type that finds nothing to explore (`no_goal_for_explorer`).
- **To watch:** the number of sea explorers trained and turned into transports. The path searches of
  `committed_groups` run for each army group of an invader; the time was not measured.
- **Left:** `invasion.rs` (switch `INVASION`, off) still picks its units by distance.
- **What checks it:** `a_stack_without_a_way_to_the_port_is_not_committed`,
  `the_staging_port_trains_the_army_that_can_board_there`, `a_fleet_does_not_wait_for_units_without_a_way`,
  `nobody_boards_a_sea_explorer`, `a_sea_explorer_chooses_a_goal_it_has_a_way_to`,
  `a_sea_explorer_without_a_way_becomes_a_transport`, `a_ship_without_a_way_to_a_site_takes_no_settler`
  (naval.rs). No games were played for it and no win rate was measured.

## Ways round, ruined tiles, boats for nothing, and the cards' units (2026-12-23; the entity audit)

- **What for:** the usage records of the audit's fifth game batch (seeds 48-71) and the code.
  - F1923: idle stacks, spare garrison units, waiting explorers, idle workers, and settlers falling back took
    the nearest city by plot distance, also one beyond closed borders, and stood (10,802 unit-turns of
    non-scout armies at home outside a city; how many of them from this is not known). A campaign's rally city was chosen the same way.
  - F1924: an explorer's and a caster's step was the plot nearest the goal in a straight line, their own
    plot included: behind a mountain or a bay they stood for good. An explorer's goal could also lie behind
    closed borders. (4,648 Scout unit-turns, of this and other causes.)
  - F1931: workers replaced City Ruins, like a real improvement, only for 60 points or more, which yields
    alone hardly ever reach (5 of 148 picks); worker demand and the value of a tech's improvements left ruins out.
  - F1913: the Infernals trained 56 Work Boats for Fish, Crab, and Clam, worth nothing to them; none built anything.
  - F1914: a Wonder's units were own orders in a governed city, behind every empire order; the waiting
    order counted as a unit, so no other city was asked (6 of 34 empires never got one).
- **What changed:** `units::walk_to_a_city` takes the nearest city with a way (the safe way, else any), else
  goes home in boats; `campaign::rally_city` asks for a way too. Both `safe_step`s end the turn where the
  way ends today when that plot is safe, else choose as before. `units::explore_target` goes down its goals until one
  has a way, leaving out the unrevealed ones near a refused one. `workers::improved` leaves ruins out (workers, worker
  demand, `research`, the Trench, Canal, Causeway, and Wayside Shrine). A sea resource of no use counts only by
  the yields its boats give a city. `cards_battle_magic::order_unit` places an empire order, in a city
  that does not owe itself a defender and has no ritual under way.
- **Left:** the bar of 60 for real improvements, Graveyards among them (a caster has uses for them).
  Workers now clear ruins the Rite of the Necropolis could have used. The player's automated explorer,
  Caravans, and raiding parties still walk to the nearest city by distance. A settler's escort and the Homunculus Vats are
  still own orders. An explorer whose way is unsafe may still wait or step back.
- **Since:** the automated explorer, Caravans, and raiding parties ask for a way too ("Every walk and voyage
  asks for a way", 2026-12-23).
- **What checks it:** `an_idle_stack_walks_to_a_city_it_has_a_way_to` (military.rs),
  `the_rally_city_is_one_the_stacks_can_walk_to` (campaign.rs), `an_explorer_goes_round_a_mountain_range`,
  `an_explorer_chooses_no_goal_behind_closed_borders` (units.rs), `a_caster_goes_round_a_mountain_range`
  (tests/magic.rs), `a_ruined_tile_is_built_on_as_a_bare_one` (workers.rs),
  `no_work_boat_for_a_resource_the_boat_would_leave` (governor.rs), and
  `a_governed_city_trains_a_cards_unit_before_later_empire_orders` (cards_battle_more.rs). No games were
  played for it and no win rate was measured.

## The assault fleet waits for its war, and for nothing that cannot come (2026-12-23; the entity audit)

- **What for:** the code and the records of the fifth batch of games: 5,420 `fleet_wait` decisions to 275
  `fleet_sail`, and 9,545 of 15,449 ship-turns with an army aboard spent at peace. The records do not say
  what held a fleet, so none of these causes is counted.
  - F1916: against a team we share no landmass with, the army was never "staged" (`invasion_ready` answered
    only with switch `INVASION`), so a prepared war came after the full 40 turns.
  - F1917: a loaded fleet sailed against a team it only prepared war on, and lay off a closed coast.
  - F1918, F1919: it waited for empty ships on another sea, and for a city defender in training.
  - F1920: a ship was ordered to the nearest port on the map, or to the staging port, also without a way
    there, and then stood still.
  - F1921: a city alone on its island was a target, though no army can land beside it.
- **What changed:** `invasion_ready` is true when the force `fleet_waits` sails with (`force_required`) is
  aboard in the staging port or landed; the army's size and the five turns are still asked. Until the war
  the fleet waits in the staging port, and one at sea goes back there. Ships count, for the wait and for
  how many the port builds (`assault_ships`), only with a way to the staging port; units in training only
  in an army role (`military::is_army_ai`). `port` takes the nearest port with a way. `amphibious_city_in`
  asks for landing ground on the coast.
- **Telemetry:** `fleet_wait` names what holds the fleet (`units_coming`, `units_need_ship`, `training`,
  `training_needs_ship`, `war`, `to_staging`), with the counts in its `alts`.
- **Left:** no limit in turns to the wait (F1930, the owner's call). A fleet that cannot gather its force
  waits for the 40-turn declaration in port. An assault ship in training counts wherever it is trained.
- **What checks it:** `a_loaded_fleet_waits_for_the_war`, `a_loaded_fleet_is_ready_for_its_war`,
  `a_fleet_does_not_wait_for_a_ship_without_a_way`, `a_fleet_does_not_wait_for_a_city_defender`,
  `a_ship_makes_for_a_port_it_can_reach`, `a_city_without_ground_to_land_on_is_no_target` (naval.rs). No
  games were played for it and no win rate was measured.

## A crusade's Host is no civilization to the AI (2026-12-23; the entity audit)

- **What for:** the code (F1899, F1902, F1907 and their siblings); nothing was counted in games. A Host
  is a temporary player that fights only its target and that nobody can declare war on, but these loops
  over the living civilizations took it for one.
- **What changed:** it is skipped as the neighbour a defensive pact is sought against, and its war does not make
  its target warlike (`pacts::threat`); as an attacker to deter (`defense::deterrence`); as a team whose
  cities conquest needs or that races for a victory (`victory::rivals`, `victory::plan`); in the mean power
  that weighs the routes to an ending (`grand_plan::routes`); as a master or a crusher (`vassals::free_civ`);
  and as a partner for open borders (`research::tech_value`, the council's free trade, Eyes and Ears Network).
- **Left:** the loops that ask who is at war with us or who stands near: a Host is a real enemy there.
- **What checks it:** `a_crusades_host_is_no_threat_to_seek_a_pact_against` (tests/crusade.rs); the other skips have
  no test of their own. No win rate was measured.

## Workers for every landmass, and no sea range for a raid war (2026-12-23; the entity audit)

- **What for:** the code; nothing was counted in games.
  - F1897: production counted workers and the need for them over the whole empire, but no worker of the
    AI crosses the sea. Once home had enough, a colony or a captured city overseas got none, and its bare
    land asked for more at home.
  - F1898: `research::sea_targets` counted the overseas cities of a raid war's enemy, which no army of
    ours may take, so Optics and Astronomy could gain up to 1500 for them.
- **What changed:** `production::Land` is a landmass of ours, with those a Causeway or (with Ferries) a
  strait joins to it. The first worker, `worker_target`, the fallback's two a city, the Doviello's spare
  workers, and `finance::disband_workers` count on it. A governed landmass with none of the four cities
  that place empire orders, no worker, and bare worked land orders one worker in its most productive safe
  city of size 2. An empire on one landmass counts as before. `sea_targets` reads `team_at_full_war`.
- **Left:** such a landmass gets one worker by that order, more only from a city among the four. Work
  Boats are still counted over all seas (each is used up by its build). An idle worker on a landmass
  where we have no city counts as beyond the need.
- **What checks it:** `a_city_overseas_trains_its_own_worker` (production.rs),
  `a_landmass_without_an_empire_city_orders_its_first_worker` (governor.rs),
  `the_only_worker_overseas_stays_a_worker` (civs/doviello.rs), and
  `range_at_sea_counts_what_it_brings_into_reach` (research.rs). No games were played for it and no win
  rate was measured.

## Raid enemies overseas, ships for waiting armies, and walks without a way (2026-12-23; the entity audit)

- **What for:** the code; nothing was counted in games.
  - F1830: `naval::amphibious_target` took any enemy, also one in a raid war, whose cities nobody may attack:
    the AI built ships and attackers for it, and an army landed there could turn the raid war into a war.
    `stranded::war_target_on` kept an army overseas for such a city.
  - F1831: any transport of ours, on whatever sea, kept an army waiting in a port overseas from getting a
    ship, and a port on another sea could build it. F1798 had mended the same for settlers.
  - F1841: missionaries, terraformers, city mages, and Govannon chose a goal by the flood, claimed it, and
    asked for safe territory only: with another team's land or unrevealed land between, they chose it again
    every turn and stood still.
- **What changed:** both target tests read `team_at_full_war`. `naval::new_ship_for_army` asks whether a ship
  from this port reaches the army's port and none of ours can come within `pickup`'s 25 turns; none is built
  while one is in training, or while one of that type is on the same water (it comes, or the next could not
  either). It runs only while an army waits. `units::first_with_a_way` takes the best of up to 8 goals with a
  way by `route_flags`, before the goal is claimed, and the walk uses that way's flags.
- **Left:** `amphibious_city_in` and `expansion.rs` still count a transport on any sea. A caster's last resort
  (to its study city or the most threatened one) and a great person's walk to a city still ask for safe
  territory only. A group stepping off a ship is not kept off a raid enemy's land (`raid_wars::counts`).
- **What checks it:** `a_raid_enemys_city_overseas_is_no_target`,
  `a_ship_on_another_sea_is_none_for_a_waiting_army` (naval.rs), `a_missionary_goes_where_he_has_a_way`
  (units.rs), and `a_city_mage_goes_where_it_has_a_way` (casters.rs). No games were played for it and no win
  rate was measured.

## Choices made among what is possible (2026-12-23; the entity audit)

- **What for:** the code. The AI picked first and asked the rules afterwards, or never:
  - F1825, F1826: `own::first_ritual` and the Svartalfar's `kidnapper` took the most productive city,
    then found that it cannot make the ritual (a Tolerant leader's captured city) or train the unit
    (no Hunting Lodge), and no other city was asked.
  - F1829: a Cairn Golem set out each turn for the nearest hill, also one over the sea.
  - F1832: `mana::buildings_value` priced mana by wonders already used up, and by a tower whose number
    of mana types we have.
  - F1835: with the Armageddon Counter switched off, the grand plan still went for a lifeboat or the
    demonic victory, and kept the turn limit's routes closed for half the game.
  - F1839: `empire::hurry` asked for the civic only, so a city with a rushing perk never rushed; the
    draft perk was picked like any other, though the AI never drafts.
  - F1846: a Palace destroyed in a standing capital (Earthquake, a city fire) was never rebuilt.
- **What changed:** the city is the best of those that can; the golem takes the nearest site it finds a
  path to, and is trained on the landmass of one; the class limits and the count of mana types are
  asked; `grand_plan::counter_off` closes `SeizeLifeboat` and `Doom`, opens the other routes to the
  demonic side, and ends its partnership and the shunning of religions; a perk's rush is taken by the
  tests of any other (reserve, gold floor, urgency, a city at its happy cap), and the draft perk last;
  `building_allowed` lets the capital, and no other city, rebuild a missing Palace, which a governed
  capital's empire orders (`governor::wonder_beside`) may now ask for.
- **Left:** the Bastion, the Powder Charge's stack, and the Paymaster still choose our largest or nearest
  stack without a path test; the stacks move, so the block does not last.
- **What checks it:** `a_captured_city_does_not_keep_the_ritual_from_ours` (civs/own.rs),
  `the_kidnapper_is_trained_where_the_lodge_is` (civs/svartalfar.rs),
  `a_cairn_golem_leaves_the_hill_over_the_sea` (cards_battle_more.rs),
  `mana_opens_no_wonder_that_is_used_up` (mana.rs), `without_a_counter_nobody_plans_for_armageddon`
  (grand_plan.rs), `a_perk_city_hurries_without_a_civic` (empire.rs), `an_ai_city_leaves_the_draft_perk`
  (ffh-core tests/specialties.rs), and `a_destroyed_palace_is_built_again_in_the_capital`
  (production.rs). No games were played for it and no win rate was measured.

## Rituals, casts, and purchases the rules now refuse (2026-12-23; the entity audit)

- **What for:** the code. The AI could build Hyborem's Contract in a game without the Armageddon counter
  (F1834), place a Wellspring or a Starmetal Meteor on Sea Ice (F1838), pay a Paymaster for a High Priest
  that deserted next turn (F1874), lose such units to the vassal it formed (F1877), and choose a crusade's
  Host for the Tithe or the Gilded Legion (F1868, F1869).
- **What changed:** the rules (docs/PORTING.md), which the AI asks: `city_can_create`,
  `wellspring_plot_ok`, `meteor_plots`, `unit_buy_out_targets`, `tithe_target_ok`, and `legion_civ_choices`.
  No AI code changed. Under Permanent War or Peace and Always Peace a hostile cast starts no war
  (F1861), so `casting.rs` no longer holds one back for a war it has not planned.
- **What checks it:** the rules' tests (armageddon.rs, cards_economy.rs, form_vassal.rs, crusade.rs,
  cast_war.rs, small/tests.rs, deck_ui.rs). No games were played for it and no win rate was measured.

## Two choices left open instead of taken badly (2026-12-23; the entity audit)

- **What for:** the code. (F1813.) The Illians' module starts The Deepening only at peace, and a Tolerant
  leader's captured Illian city is not meant to build it or the Ascension ("A captured Illian city's
  rituals", below), but `production::best_project`, the step for a city with no building left, took
  either by its flat weight. (F1816.) The Gilded Legion's one choice was made at once, for the
  lowest-numbered civilization met when we could train no unit of any.
- **What changed:** `best_project` skips The Deepening, and the Ascension in a city whose owner is not
  Illian; an Illian city still takes the Ascension there. `cards_battle_more::legion_choices` waits
  until a civilization we have met has a unit of its own we can train now.
- **Left:** the legion still takes the first civilization with such a unit, not a better one to come.
- **What checks it:** `a_ritual_the_illians_module_rules_out_is_no_filler` (production.rs) and
  `a_legion_waits_for_a_civilization_whose_units_it_can_train` (cards_battle_more.rs). No games were
  played for it and no win rate was measured.

## No Manes is spent on a full outpost (2026-12-23; the entity audit)

- **What for:** the code (F1821). An outpost holds 2 citizens at most, but Add to City was allowed in a
  full one: the Infernals' Manes died there for nothing, cast by `civs/infernal.rs` or given by the rules.
- **What changed:** the rules refuse the cast there and leave a given Manes a unit (docs/PORTING.md).
  `Infernal::unit` walks a lone Manes to the nearest city on its landmass that is not a full outpost, and
  on from such an outpost once the garrison quota is met without it. With no such city it plays as before.
- **What checks it:** `a_manes_passes_a_full_outpost_by` (civs/infernal.rs) and
  `no_manes_is_spent_on_a_full_outpost` (ffh-core tests/outposts.rs). No games were played for it and no
  win rate was measured.
- **Also:** the AI's sacrifice of a unit it disbands (`unflagged::sacrifice`) falls back to the plain
  disbanding while nothing is researched: the rules now refuse the Demons' Altar then (F1808).

## A Mercenary to hire holds no caster back (2026-12-23; the entity audit)

- **What for:** the code (F1804). Recruit Mercenary, valued since "Spells whose gain the AI did not
  count", is worth 1680 at normal speed, on the scale of gold; strikes and barrages are in hit points.
  Any unit in the city but its guards can hire, so in a threatened city of the Guild of the Nine's owner the hire was
  the best end-of-turn cast of every caster, and none cast Breathe Fire, Crush, Pillar of Fire or
  Destroy Undead before our units attacked.
- **What changed:** `magic::without_shared_hire` leaves the hire out of the end-of-turn value that
  `magic::cast_phases` and `casting::barrage` compare with, when another unit of ours on the plot can
  hire. A caster who is the only one able to hire still keeps its cast. The end of the turn is unchanged.
- **Left:** two casters alone in the city each count on the other in a strike, and may both cast. The
  spread of the Council of Esus (150, FfH's scale) can hold a strike back in the same way, only for a
  unit of that religion in a city of ours without it.
- **What checks it:** `a_mercenary_another_unit_can_hire_holds_no_caster_back` (magic.rs). No games were
  played for it and no win rate was measured.

## Vampires of older saves are attackers too (2026-12-23; the entity audit)

**What for.** (F1801.) "A Vampire keeps the role it is trained for" (below) ended `UNITAI_FEASTING` and the
Calabim's repair of it, but a save made before still held Vampires with that role: they stayed out of the
attacker count, siege forces and landings for the rest of the game.

**What changed.** Every load turns that role into `UNITAI_ATTACK` (`Game::retire_feasting`, ffh-core
`save/mod.rs`): on units, on the dead that can return, and in train orders, with their counters. Units stay
in their groups. New games are not affected.

**Checked by** `a_load_makes_feasting_vampires_attackers` (ffh-core `save/mod.rs`); no win rate was measured.

## Guilds, wonders and Medics in governed cities (2026-12-23; the entity audit)

- **What for:** the logs of 24 games and the code. (F1787, F1790) The governor built a Mage Guild whether
  or not the caster corps wanted a caster: 31 of 139 seats that built one never trained an Adept or Imp,
  most with one or two cities (all 8 of the Mercurians, 10 of 11 of the Scorched Host). (F1789) A guild
  waiting behind an empire order was not seen, so a second city began another. (F1788) A wonder only a
  fifth city can build was never considered: the Hippus' Great Lighthouse, legal for 110 turns, valued 0
  times. (F1799, F1786) No Grigori Medic in 48 games: their Infirmary was asked of the four cities whose
  attackers go ahead of the governor's building all through a war, and one elsewhere trained nobody.
- **What changed:** the governor of an AI builds the guild only while `casters::wants_guild`: the corps is
  short (`casters::short`, the gate `production` had), or the leader or civilization keeps casters at any
  size. `production::queues_building_class` reads the whole queue of the other cities for the guild, the
  Siege Workshop, the Homunculus Vats, and a civilization's first own building. `governor::other_wonder`
  orders, one a turn and after the units, a wonder none of the four can build, by the measure of
  `wonder_beside`. `grigori::infirmary` takes a governed city outside the four first, and
  `place_empire_orders` orders the Medic there (`civs::wanted_army_unit`).
- **Side effect:** a small empire no longer gets the Catacomb Libralus by way of an unwanted guild.
- **Left:** with four governed cities or fewer the Infirmary can still wait behind the attackers, as any
  governor's building there can (the Governor's Manor, the Siege Workshop). An empire of three cities at
  peace builds its guild when it prepares a war or gets a fourth city, as the hand-run ladder does.
- **What checks it:** `the_guild_waits_for_a_corps`, `a_guild_behind_an_empire_order_is_the_empires_guild`,
  `a_wonder_only_a_fifth_city_can_build_is_ordered_there`,
  `a_grigori_governor_builds_the_medics_infirmary` (governor.rs), and
  `an_elven_city_does_not_block_the_siege_workshop` (campaign.rs). No games were played for it and no win
  rate was measured.

## Ships for the army and the settler that wait for them (2026-12-23; the entity audit)

- **What for:** the decision logs of the fourth batch of games and the code. (F1794) The staging port
  counted the attackers of the whole empire, though only those on its landmass board: it built the fleet,
  trained nobody, and the ships lay empty (066 Luchuirp). (F1796) A loaded transport in another port than the
  staging one waited there for units and ships that go to the staging port (5,938 waits to 354 sailings
  in all; the logs do not say in which port). (F1797) A settler boarded any ship in port, also one that
  reached none of its sites, and was never let off: up to 110 turns aboard. (F1798) Any transport of ours,
  on whatever sea and whatever its work, kept a waiting settler from getting a ship.
- **What changed:** `assault_production` counts `staging_army` (the staging landmass, aboard, landed) and
  trains one attacker before the ships where there is none. `fleet_waits` sends a loaded ship to the staging
  port, or lets it sail if it cannot reach it, and counts only units with a way there. A settler boards
  a ship only if that ship reaches a site (`ship_site`), a ship that carries one without a site unloads it in
  port, and it does not wait where the ship its port would train reaches none either. The port builds
  a ship that could serve it unless `ship_for_settler` finds one that can come and serve; the nearest such empty ship
  fetches the settler before the assault takes it. Assault ships stay with the invasion.
- **Not changed:** the choice of the staging port (tried and reverted, docs/AI.md), and armed transports
  that lie in the staging port instead of escorting (F1795, the owner's call).
- **To watch:** a small forward colony now trains up to `need` attackers of its own.
- **What checks it:** `the_staging_port_trains_the_army_that_can_board_there`,
  `a_loaded_ship_goes_to_the_staging_port`, `a_fleet_does_not_wait_for_units_without_a_way`,
  `a_settler_refuses_a_ship_that_reaches_no_site`, `one_ship_fetches_a_waiting_settler_during_an_invasion`
  (naval.rs), `a_ship_on_another_sea_is_none_for_a_waiting_settler` (production.rs). No win rate was measured.

## No damage spell at enemies who resist all of it (2026-12-23; the entity audit)

- **What for:** (F1793) `magic.rs` valued Ring of Flames beside a strong garrison at nothing, since the
  targets' resistance takes all the damage; the end-of-turn fallback `casting::ffh_value` then gave the same
  cast 150 points an enemy and made it. In one audited game a Calabim caster cast it 18 times for 0 damage.
- **What changed:** `ffh_value` counts an enemy in reach only where `magic::expected_damage` is above 0, for
  Ring of Flames, Snowfall and Auric's Snowfall. Its terms for our own units and for neutrals are unchanged.
- **What checks it:** `damage_an_enemy_resists_whole_is_worth_nothing` (casting.rs). No win rate was measured.

## No Masker for a war that cannot start (2026-12-23; the entity audit)

- **What for:** (F1772, F1778) False Colours start no war the rules bar any more (a peace treaty, a truce,
  Always Peace, Permanent War or Peace). The AI trained a Masker and raised the colours for any war it
  prepared, which would now spend both for nothing.
- **What changed:** `cards_map_rules::false_colours_target` names the team we prepare war on only while the
  colours may start that war (`Game::team_false_colours_may_strike`); training and the strike ask it.
  `magic::recruit_value` is unchanged: Recruit now gives every civilization the number it counts (F1781).
- **What checks it:** `a_masker_waits_while_a_treaty_holds`. No win rate was measured.

## Casters, ships and an upgrade that worked for nothing (2026-12-23; the entity audit)

- **What for:** (F1765) a caster with Enchantment I or Law III went to, or stayed with, units for Enchanted
  Blade or Valor, which only Wonder casts. (F1766) `magic::support_target` read an aura as a blessing
  already given: the units a caster covered counted nothing, so it walked to a smaller group without the
  aura, the first group lost it, and it walked back. (F1759) A Kuriotate AI paid about 300 gold to turn a
  Frigate into an Airship, a land transport it never loads, and marched it as a weak soldier. (F1782) A sea
  explorer, also a player's automated one, could choose a Maelstrom it knew as its goal and sail into it.
- **What changed:** `magic::could_cast` is false for a Wonder-only spell. The units a caster alone covers
  with an aura count where it stands, so it leaves them only for a clearly larger group. `units::upkeep`
  upgrades no ship to a type that is not one. `naval::sea_explore_target`, the wandering and hunting
  barbarian ships and the plot a ship patrols a sea from leave a known Maelstrom out
  (`Game::plot_is_known_maelstrom`); so does the rules' own Patrol order (`Game::fleet_patrol_step`).
- **What checks it:** `no_caster_travels_for_a_wonder_only_blessing`,
  `a_caster_stays_with_the_units_its_aura_covers`, `a_frigate_does_not_become_an_airship`,
  `a_sea_explorer_does_not_sail_into_the_maelstrom`, `a_barbarian_ship_does_not_roam_into_a_maelstrom`,
  `a_fleet_does_not_patrol_from_the_maelstrom`.
  No win rate was measured.

## Two rituals without a target, and deserters on loan (2026-12-23; the entity audit)

- **What for:** (F1730) the AI started The Cull and Wellspring without asking whether their spells had
  a target; the cast then stayed pending, and no further ritual could be started. (F1735) The price of
  a civic or religion change left out the units on loan, which desert with their lender's change.
- **What changed:** `world_rituals::civ_gate` starts The Cull only while there is a plot the AI would
  cast it on (`doviello::cull_plot`, which `cull` uses too) and Wellspring only with a plot that can
  take one. `prices::deserters` counts the player's units serving a Host.
- **Not changed:** (F1729) a vassal never names its master in `pacts::threat`: its defensive power
  already counts the master's whole power (`team_get_defensive_power`), so the master stands at 100%
  at most, under the 120% a threat needs.
- **What checks it:** `the_culls_ritual_waits_for_a_crowd_to_cull`,
  `the_wellsprings_ritual_waits_for_a_bare_plot`, `deserters_on_loan_count`. No win rate was measured.

## Casts that did nothing, and whose war a theft risks (2026-12-23; the entity audit)

- **What for:** the rules let the AI spend casts for nothing: Hellfire on an Oasis, mana or a Crater,
  every turn (`casting::ffh_value` gives a created improvement +10 on any tile), and a holding spell
  on units held already. The war check of Steal (`casting::unplanned_war`) feared Barnaxus's owner,
  whose Pieces are never taken, and named the owner of the last unit on a city's tile, not the city's.
- **What changed:** the rules refuse those casts, and `Game::unit_cast_wars` follows `spell_steal`
  (docs/PORTING.md, "Corrections of the entity audit to spells"). `magic::reached_value` gives nothing
  for holding a unit that is held for good, which the spell passes over, as for one held for some turns.
- **What checks it:** `hellfire_needs_a_place_for_it`, `a_holding_spell_needs_a_unit_to_hold`,
  `what_steal_leaves_alone_risks_no_war`, `a_theft_from_a_city_risks_war_with_its_owner`. No win rate
  was measured.

## Rituals, world spells and leader rows that ignored a condition (2026-12-23; the entity audit)

**What for.** Several of the AI's gates did not ask what the thing they start depends on. (F1447, F1704) Four Mud
Golems, workers, started the Luchuirp's Upgrade, which only helps golems in battle and doubles in cost.
(F1707) The Khazad built The Delve with no two hills to join, and the cast then stayed pending with nothing to use it on.
(F1705) The Lanun raised their pending storm at peace over the first barbarian by the water: `ready` holds for
any pending cast, so the war it should wait for was never asked. (F1699) An Illian vassal built The Draw, whose
declarations put its master at war with everyone. (F1587) On the way to Doom the Infernal Pact was rushed after
the Infernals had come, when it brings nobody. (F1602) Judgment of Junil, a card out of play today, could name
the caster's own master or vassal. (F1664, F1665) Seven card leaders' rows had no war thresholds and no contact
cadence: they refused every war they were asked to join, joined for whoever they were Furious with, and could
make a human the same offer every turn. (F1667) Three neutral Infernal minor leaders had lost the bar on The
Order, which every Infernal city purges, and researched the technology to found it.

**What changed.** `world_rituals::civ_gate`: Upgrade counts golems with an attack, and The Delve needs two free
hills within 10 plots. `lanun_khazad::raging_seas` asks `ready_for_ritual` and leaves the barbarians out (Steer
the Storm still counts them). `illians::draw_pays` is false for a vassal. `grand_plan::faith_techs` wants the
Pact only while no team knows it and no Infernals have ever been in the game. `junil_target` skips both sides of
a vassalage. Data: the three thresholds and the contact lists of the other card leaders in the seven rows (their
embargoes still have no memory, as docs/AI.md records), and The Order at -100 for every Infernal minor leader
(`tools/sync-minor-leaders.py`).

**Checked by** the tests of the five modules and `crates/ffh-data/tests/minor_leaders.rs`; no win rate was
measured.

## No vote to undo what a resolution has done (2026-12-23; the entity audit)

**What for.** (F1582.) An AI head councilor whom Fund Dissidents hurts (it or its friends are in the
Overcouncil) put it to the vote again once it had passed, to see it fail "and so be repealed". Its unrest
comes the moment it passes, and the rules gave it once more on the repeal, to the cities the AI meant to spare.

**What changed.** `council::choose_election` skips a resolution in force whose whole effect came when it
passed (`happens_once`: free units, Fund Dissidents). The rules no longer run the unrest on a repeal, nor
let an enemy of a Crusader or of The Draw's builder contact it (docs/PORTING.md), which `can_talk` already
refused; the capitulation offer (`vassals.rs offer`), which asked one side, is refused then too. The
governor fills a type of specialist chosen by hand up to its slots only, which matters to humans' cities.

**Checked by** `a_resolution_that_happened_is_not_repealed` (`council.rs`) and
`no_deals_with_a_crusader_at_war` (`diplomacy.rs`); no win rate was measured.

## Units remade, lent and returned: what the AI meets (2026-12-23; the entity audit)

**What for.** The rules made some units wrongly again or offered picks they should not
(docs/PORTING.md, "Corrections of the entity audit to units and battles"), and the AI acted on them.

**What changed.** No AI code. `casting::resurrect` is no longer offered a ship away from the coast or a
city guard, so it does not spend 7 turns on one. The AI's Airships now level, through the ships' menu. Its
Homunculi, Host Illusionists and Liches are no longer offered a Wonder's promotion. An enraged Slave stays
with its owner's module, since the AI-control block does nothing with a unit of attack 0. Units that need a
state religion or civic no longer desert a crusade's Host at once, so the AI's loans of them last. Not
changed: `prices.rs deserters` does not count units on loan. **Since:** it does ("Two rituals without a
target, and deserters on loan" above).

**Checked by** the tests of `fallen.rs`, `training.rs`, `crusade.rs` and `doom_sundering.rs` (ffh-core) and
`automation.rs` (ffh-play); no win rate was measured.

## A Vampire keeps the role it is trained for (2026-12-23; the entity audit)

**What for.** (F1438.) The rules put every new Vampire on `UNITAI_FEASTING`, a role of FFH2's AI that no part of
this one plays, and only the Calabim module put it back on `UNITAI_ATTACK`. A Vampire trained by another
civilization (an assimilated Calabim city, the Gilded Legion) kept it for good: it marched, but was counted
neither among the attackers nor for siege forces and landings, so its owner went on training for them.

**What changed.** The rules no longer overwrite the role (`ev_unit_created`), a Vampire or Vampire Lord made
without one is an attacker (`default_unit_ai`), and the Calabim's repair is gone. Upgraded garrison Moroi
stay garrisons, as before. The AI also meets rules corrected on the way: a lair no longer offers it an
affliction the unit is immune to or has, and it can take a Godslayer lying in the wild, now visible.

**Checked by** `a_vampire_keeps_the_role_it_is_made_for` (ffh-core `tests/event_effects.rs`); traced in the
code, no win rate measured.

## No missionary to a city that drops the religion (2026-12-23; the entity audit)

**What for.** `units::abroad_city` looked at peace, open borders and Theocracy, but not at the
civilization: an Infernal city loses the Order at its next turn, a Mercurian city the Ashen Veil,
and a city of the Scorched Host every religion (`ev_city_do_turn`). A missionary sent there was used
up for nothing, and the city asked for the next one.

**What changed.** `abroad_city` refuses those cities (`Game::player_cities_drop_religion`). Training a
missionary, walking it, and the spreading spells all ask it.

**Checked by** `units::tests::a_city_that_drops_our_religion_is_not_visited` and, in the rules,
`a_citys_turn_removes_the_religions_its_civilization_drops`. No win rate was measured.

## Values that ignored a rule: terrain, dens, elementals, legions, posts, and outlawed mana (2026-12-23; the entity audit)

**What for.** Read from the code and the data, not counted in games.
- (F1366.) Vitalize on the Illians' own snow was priced as a food gained; snow gives them 2 food, tundra 1.
- (F1391.) A civilization's Bear or Lion Pride cast Create Den at the data's flat 300, which hands the
  unit to the barbarians with a new lair.
- (F1469.) The strongest unit for a treasury that carries no more could be a second Earth Elemental at
  five times its price: the Elemental Foundry's limit is not the class's.
- (F1516.) A barbarian group on any item of its own held it. No AI may take the Infernal Grimoire, so the
  group stood there for good.
- (F1527.) The Gilded Legion's one choice counted units no city trains (a minimum level) and those that
  need the Luchuirp's or the Calabim's own building.
- (F1598.) A Trading Post was placed on the resource it was for, whose improvement then replaced the
  post and ended the claim; any worker, a human's automated one too, could do the same later.
- (F1651, F1657.) The Lich-Prince, who summons nothing, took Twincast (weight 300) before Fear. City
  defenders took City Assault as readily as a specialty that works in defense.
- (F1670.) A city site rose by a quarter for a unique feature already inside our borders.
- (F1675.) Mana outlawed by the Overcouncil read as a first node to a full member, for the Wellspring,
  Agares's Well, research, and deals.

**What changed.** `magic::terraform_value` adds a terrain's yield for our civilization;
`casting::gives_itself_away` leaves Create Den to the barbarians; `production::strongest_unit` asks
`player_is_over_train_unit_limit`; `units::barbarian` holds for the Godslayer alone;
`cards_battle_more::legion_units` counts for the city that chooses; `cards_economy` skips the post's own
plot and `workers::build_value` never replaces a post; `units::promotion_value` gives 1 to a promotion
for summons without one (`can_summon`) and takes 60 from a defender's City Assault;
`sites::research_feature_bonus` counts features nobody owns; `mana::outlawed` makes a node, a further
node, a technology's deposits, and a trade worth 0, and is asked for the Transmutation Charter, a Trading
Post's site, and a tower's waiting deposits.

**Left.** A barbarian group that moves off before the end of a turn leaves an item dropped on its plot. A
defender still takes Woodsman, which works only when it sorties into a forest.

**Checked by** `the_illians_keep_their_snow` (magic.rs), `only_a_barbarian_animal_makes_a_den`
(casting.rs), `a_second_elemental_is_no_last_resort` (production.rs), `barbarians_guard_the_godslayer_alone`,
`promotions_for_summons_need_a_summon`, and `a_defender_leaves_city_assault` (units.rs),
`a_legion_counts_the_units_its_city_can_train` (cards_battle_more.rs),
`a_trading_post_is_not_for_the_resource_under_it` (cards_economy.rs), `a_trading_post_is_never_built_over`
(workers.rs), `a_feature_we_hold_raises_no_site` (sites.rs), and `outlawed_mana_is_worth_nothing`
(mana.rs). No games were played for it and no win rate was measured.

## The Grigori's Infirmary under governors, one Assassin for Whiteout (2026-12-23; the entity audit)

**What for.** The logs of 24 games.
- (F1318.) No Grigori AI fielded a Medic in 7 seats, 6 of which knew Medicine. The civilization's step
  asked for an Infirmary, but in a governed city an ordinary building is the governor's to choose, and
  the governor never asked for this one; Medicine comes after Despotism, so every city was governed. An
  Infirmary in any city also ended the search, though units are ordered in four cities only.
- (F1319.) Both Illian seats that lasted learned Poisons for the Assassin, their only caster of Whiteout.
  At war attackers are chosen by their power against cities, where it has 385 and a Champion 600: legal
  in 7 such decisions of one game, never trained.

**What changed.**
- `grigori::infirmary`, read by governed and hand-run cities alike through `civs::unit_facility`: of the
  cities that are asked for units, if none has one, the most productive that can finish it in 50 turns.
- `own::own_caster`, asked after the civilization's own module and the captured city's rituals: a safe
  city trains one shared unit that casts an own spell when the empire has none and can afford it, within
  20 turns. Attackers only, and not for a spell that converts its caster: the Doviello would train a
  Warrior after every cast. The powers of the roles are unchanged.

**Since:** the Infirmary was then asked of exactly the four cities where the war's attackers go ahead of it,
and no Medic came: "Guilds, wonders and Medics in governed cities" above.

**Left.** Whiteout is still cast only when the Assassin happens to end its turn on snow.

**Checked by** `a_grigori_governor_builds_the_medics_infirmary` (governor.rs) and
`one_caster_of_an_own_spell_is_trained` (civs/own.rs). No games were played for it and no win rate was
measured.

## Held guardians out of the field stacks (2026-12-23; the entity audit)

**What for.** (F1338.) In 24 games, all 28 stretches of stacks standing under a march order (1,154
unit-turns, up to 83 turns) belonged to the 8 players with a Tower of the Elements. Its four guardians
are Held and play as attack units: they never spend a move, so `military::merge_here` took them for
fresh units, and a group moves only when all its units can. A settler that took one as its escort (the
strongest field unit in the city) stood still the same way. The cause is read from the code; the logs
do not list the members of a group.

**What changed.**
- `military::is_army_unit`: never a Held unit. The army's coming units, operations, landings, and stacks no
  longer count on one.
- `merge_here`, the barbarians' `units::muster`, and the Host's `crusade::merge_stacks` take in no unit
  that cannot move, held for good or for a few turns; `expansion::escort_on_plot` picks none.
- `units::free_from_held`, before the groups' roles are read: a Held unit leaves a group that can
  otherwise move, which takes new orders that turn. This frees the stacks of saved games. A stack with a
  unit held for a few turns (Entangle) waits for it, as before.
- `military_alloc` sends none to a city in danger. (A Bastion and the card units that march with a stack
  needed no change: the fighters they join are units that can attack, and a Held one cannot.)

**Checked by** `a_stack_takes_in_no_unit_that_cannot_move` (military.rs), `a_stack_is_freed_of_its_held_unit`
and `a_held_raider_joins_no_band` (units.rs), `a_held_unit_escorts_no_settler` (expansion.rs),
`a_held_unit_is_in_no_stack_of_the_host` (crusade.rs), and `held_soldiers_are_not_sent_to_a_city`
(military_alloc.rs). No win rate was measured.

**Left.** The rules let a Held unit be lent to a crusade (`Game::crusade_unit_lendable`), where it stands
still.

## A captured Illian city's rituals (2026-12-23; the entity audit)

**What for.** The rules let a Tolerant leader's captured city create its founder's projects, but
`civs::production` asks the owner's civilization's module, and `production::best_project` leaves Stir
from Slumber to the Illians'. In one of 24 games Ethne of the Elohim held an Illian city that could
wake Drifa from turn 175 and never chose it; Auric did at turn 340.

**What changed.** `illians::captured_ritual`, asked after the owner's own module: such a city builds
The White Hand, then Stir from Slumber, if it is in the most productive third of the cities that can
(`production::top_production_city`: the best one, of fewer than six), within 60 turns, not while broke or in danger of falling. Not Samhain, The Deepening, The Draw or the Ascension:
they harm the world or their builder. **Left:** a governed captured city outside the four asked for
empire orders (`governor::empire_cities`) is still not asked.

**Checked by** `a_tolerant_leaders_captured_city_builds_the_rituals_that_give_units` (illians.rs). No
games were played for it and no win rate was measured.

## The Tower begun, wonders for the port that can build them, and what only a fifth city trains (2026-12-23; the entity audit)

**What for.** The decision and usage logs of 24 games, and the code.
- Ten civilizations with two lesser towers standing had the Tower of Mastery legal and never chose it.
  `victory::tower_begun` asked for a technology of the path under research or hammers in a tower still
  missing, so the plan stopped counting as begun when the second lesser tower was finished, and lost the
  half again it may run over the turns left. (The logs hold no estimate: ten is the most this explains.)
- The Great Lighthouse was barred as "wonder too slow here" in 34 of 67 comparisons: a port was
  ranked behind inland cities that can never build it.
- The Gibbon, Mardero, Hemah, and Bambur stayed legal and untrained in empires of 11 to 21 cities, and two
  empires with a Mage Guild trained no mage: only four cities are asked for empire orders, and none of
  them had the religion or the guild.
- All 5 Bastions ordered were a slow city's garrison (up to 202 turns), none was finished, and the
  order filled the limit of one, so the army's was never ordered.
- 52 of 591 sampled defender picks took more than 40 turns; in 28 another defender took at most half as
  long.

**What changed.**
- `tower_begun`: also true once only the Tower of Mastery is missing.
- `production::top_wonder_city` ranks a city among those that can build the wonder now. A fast city that
  only lacks the needed building at the moment no longer counts either, as for heroes.
- `governor::place_empire_orders`: a religion's hero, not only a holy city's, and a caster for the corps
  are ordered in the best safe governed city that can train them when none of the four can (`other_city`);
  the hero also when of the four only the capital can and it is slower, since the ladder's hero step
  refuses it there.
- The Bastion is no defender for `best_unit`; `cards_battle_more::train` orders it for the army.
- `best_unit` for a defender passes over one that takes more than 40 turns (`DEFENDER_MAX_TURNS`, ad hoc)
  and more than twice the quickest that defends at least as well as a Warrior. Field units keep the old
  choice: no city waits for them.

**Checked by** `a_tower_with_its_lesser_towers_built_is_begun` (lifeboat_prep.rs),
`a_wonder_is_ranked_among_the_cities_that_can_build_it`, `a_slow_city_trains_the_defender_it_can_finish`
(production.rs), `a_religions_hero_is_ordered_where_the_religion_is`,
`the_corps_is_trained_where_the_only_mage_guild_stands` (governor.rs), and
`the_bastion_is_the_armys_not_a_garrison` (cards_battle_more.rs). No games were played for it and no win
rate was measured.

## Which sites a settler can reach (2026-12-23; the entity audit)

**What for.** The decision logs of 24 games (F1334, F1335, F1339-F1341). Cities counted every site of
their landmass and trained one settler after another where the last stood shut in: 068 Elohim made four
between turns 252 and 335 that never left. A settler chose the same site every turn though the rules
gave it no path there, up to 46 turns running (054 Infernal, site 13,5): the flood that offers the sites
walks over unrevealed land. One site left at home without a way to it hid every site across the water
(read in the code, not counted). And 1,043 settler turns had no recorded decision.

**What changed.** A settler's own search answers for its city as well.
- `expansion::drop_sites_without_a_way`: the best site must have a path by the rules, danger aside, or the
  next one is taken; with none left the settler goes overseas or holds. The walk to a port asks the
  same (`units::route_flags`), so it now also goes through open borders and unrevealed land.
- `expansion::shut_in`: a city where a settler of an earlier turn holds, or waits for a ship, trains none for the
  landmass's sites. An order under way there is dropped once that settler is over 10 turns old and the
  order has more than 3 turns to go. Other cities are not stopped: they may lie on the sites' side.
  A settler that holds has no escort trained.
- `sites::sites_by_ship`: the sites across the water also while one is left at home, for the settler with no
  way to that one, its ship, and itself once ashore. Training for sites overseas still starts only when none is left at home.
- Telemetry: `wait` with `ship` or `no_path_to_port`, `hold` with `path_refused` or `cannot_found`, and `drop_order` with `out_of_reach`.

**Not a defect.** F1336 (settlers trained for inland sites overseas): `player_ai_found_value` gives an inland
plot of a landmass without a city of ours 0, so none is a site. A test now holds that.

**What checks it.** `expansion.rs`: `a_city_that_no_settler_can_leave_trains_no_more`,
`a_settler_ordered_where_none_can_leave_is_dropped`, `a_settler_passes_over_a_site_without_a_way`;
`naval.rs`: `a_site_at_home_without_a_way_does_not_hide_those_overseas`; `sites.rs`:
`a_site_across_the_water_is_on_the_coast`. No win rate was measured.

**Left.** Orders placed in the 10 turns before a settler is seen to be stuck are finished if nearly done.
A settler boards for a site overseas without asking whether the ship can reach its coast (**Since:** it
asks, "Ships for the army and the settler that wait for them"). Its site
value rises with costs and war plans after it was trained (F1333, the owner's call).

## Sphere technologies for the mana we have, a first transport for something overseas (2026-12-23; the entity audit)

**What for.** The decision logs of 24 games. The plan's magic step asked for all four sphere
technologies, which do nothing by themselves since no unit builds mana nodes: 326 of 449 picks were by a
seat that never had a deposit for the one it took, 299 of them with the plan's bonus (up to 6000; some
from the beelines and the magic leaders' path). And research paid 1500 and more for a first transport
whenever the home landmass was owned, while production trains one only for a settler, an army or an
assault: 59 of the 103 seats that picked Optics with that term never had a settler or assault ship. The
logs do not say how many of them had something overseas.

**What changed.** `tech_plan`'s magic step takes the sphere technologies that make a deposit of ours
count (`mana::tech_value`), and one of the four while neither one nor Sorcery is known. The
transport term (`research::transport_value`) also needs something overseas (`naval::anything_overseas`): a
settler or an army waiting for a ship, a city site, a coastal city of another team but our vassals and
master (at peace too: a war for it is considered only once a port can train a transport), or over a
fifth of the map unknown, the sea explorer's own test. `naval::home_is_full` is unchanged.

**Checked by** `the_magic_step_takes_the_spheres_we_have_mana_for` (tech_plan.rs) and
`a_first_transport_counts_with_something_to_go_to` (research.rs). No win rate was measured.

## A settlement's wide work area, free promotions, healing auras, empty Treetop casts, the Lich (2026-12-23; the entity audit)

**What for.** The decision and usage logs of 24 games. The City of a Thousand Slums was worth 0 in a
Kuriotates settlement in all 77 samples, though it adds two rings of plots there. The Tower of Eyes'
Sentry, the Cairn's Mobility and the other `free_promotion`s of buildings had no value; a second one
had. Primary Spirit was legal 249 times and never picked: its "spells" term was 5, the other spheres'
21 to 41, since `magic::spell_worth` did not count healing, which the AI's other two valuations do.
Treetop Defense was cast 594 times, 278 of them on units fully fortified already. Lichdom was worth
exactly 0 to an Archmage (its `ai_weight` of 300 equalled the Lich's death damage), so it was cast only
by the fallback, when nothing else was worth casting (14 of 17 chances).

**What changed.**
- `valuation::radius_points` starts at the first plot past the city's present radius.
- `production::free_promotion_points`: 6 a hammer up to 15 (ad hoc, as a second free promotion), for the
  share of the units that may have it; 3 for Scourge. The elements, Blessed and Demon Slaying stay
  with the cards' values, and the Prophecy Mark counts nothing.
- `magic::spell_worth` counts a blessing's healing: Courage and Regeneration are worth 50 (were 5),
  below a battle spell's 80. Primary Spirit's term becomes about 20, against a mean gap to the pick of
  64 points, so it should be an occasional pick. Spirit and Body mana gain a little by it.
- `casting::treetop_wasted`: 0 when no unit of ours on the tile is left to fortify.
- UNIT_LICH has the Archmage's `ai_weight` (data only; the Lich is never trained).

**Left out.** Haste's and Fair Winds' move, Loyalty and Shadowwalk still count only their weight in
`spell_worth`.

**Checked by** `a_wider_work_area_is_worth_the_second_ring_to_a_settlement` (valuation.rs),
`a_buildings_free_promotion_counts_for_the_units_that_take_it` (production.rs),
`spell_worth_ranks_combat_spells` (magic.rs), `treetop_defence_waits_for_someone_to_fortify` and
`an_archmage_becomes_a_lich` (casting.rs). No games were played after it and no win rate was measured.

## The disciple of a founded religion's tech (2026-12-23; the entity audit)

**What for.** Every civilization that learns a religion's tech after its founding receives a disciple,
which the AI sends to a city of its own without the religion. Research counted only the founding, so
the tech was worth nothing for it once another had founded the religion (read in the code).

**What changed.** `research::late_disciple`: 200 (ad hoc) while a city of ours lacks the religion; none
for an agnostic leader, a religion the leader refuses, or the Nightwatch, which spreads nothing.
Rules fixes beside it (docs/PORTING.md): only the learner receives the disciple.

**Checked by** `a_later_learner_s_disciple_counts` (research.rs). No games were played for it and no win
rate was measured.

## One Masker, a raid war takes no city, one price for route commerce (2026-12-23; the entity audit)

**What for.** Read in the code, not counted in games; siblings of earlier corrections.
`cards_map_rules::production` counted the living Maskers only, so with six cities or more several top
cities could each train one for the same war. The Hall of Judgment and the Wheeled City were worth
their war price in a raid war, which takes no city. The Infernal Grimoire's Balor was priced at 20%; the
rules roll 21%. `caravans::civic_value` priced a civic's route commerce at 4 civic points beside the
derived value's 7, but only for the civics still on the old value, and none of those has a trade route:
it always gave 0.

**What changed.** A Masker in production in another city counts. Those two buildings count a war of
conquest or one we prepare; the Wall of the Kings and the Harbor Chain, which stop raiders too, still
count any war. `ffh_core::ffh::events::INFERNAL_GRIMOIRE_BALOR_PERCENT` is what the rule and the AI both
read. `caravans::civic_value` is gone (no value changes): the one price is
`caravans::civic_route_commerce_x100` at 7.

**Checked by** `one_masker_is_trained_for_a_war_we_prepare`,
`a_raid_war_adds_nothing_to_what_a_conquest_needs` (cards_map_rules.rs),
`the_grimoires_balor_is_priced_at_its_chance` (code_effects.rs), and
`every_civic_with_trade_routes_is_derived` (empire.rs), which keeps a later civic with routes off the old
value. No win rate was measured.

## The gold of a conversion, passing snow, a boat for the Causeway (2026-12-23; the entity audit)

**What for.** The decision and usage logs of 24 games. Drown was legal 2,018 times and never cast: +150
for the unit, always -240 for its 60 gold. Mahala's upgrades counted 4 a gold on the full price,
though she pays half. Thessa cast Vitalize on Shallows 7 times for its flat weight (a rules fix;
docs/PORTING.md). Terraformers were sent to snow that The Deepening or a Snowfall makes for some turns
(read in the code). Only one of 7 players with the Giant's Causeway built any: the site had to lie in
the plots of a top production city, which may stand inland.

**What changed.**
- `casting::gold_price`: a spell that converts its caster counts no gold while the treasury covers it
  and an upgrade's reserve (`units::can_pay_upgrade`, taken out of `upkeep`). Below that, one with an
  `ai_weight` counts 4 a gold the leader pays, so the Doviello still spend their last gold ("Doviello"
  below); Drown waits. A city's guard with military happiness is not drowned. Drown's 60 gold is over
  three times what an AI pays for a Warrior's upgrade to an Axeman (18 on most levels), which `upkeep` tries first.
- `magic::terraform`: a temporary terrain is no work.
- `cards_map_rules::causeway_boat`: a site at any of our cities, trained in the top city by production
  of those a boat can sail from, one boat at a time. `build_value` gives a Causeway nothing where one
  joins the same landmasses already, however far along the strait.

**Checked by** `a_warrior_is_drowned_with_gold_to_spare`,
`a_conversion_is_priced_at_what_its_leader_pays` (casting.rs),
`a_temporary_terrain_is_no_work_for_a_terraformer` (magic.rs),
`a_coastal_city_trains_the_boat_for_a_causeway` (cards_map_rules.rs) and
`vitalize_is_refused_where_it_changes_nothing` (ffh-core). No win rate was measured.

## Upgrades within the reserve, settlers' sites and escorts, garrisons overseas, cages (2026-12-23; the entity audit)

**What for.** Read in the code and in the decision logs of 24 games. A unit looked only at its
strongest upgrade: one whose price broke the reserve hid a cheaper one it could pay. The Khazad's
gold floor was inside reserves that are doubled, tripled or taken four and six times, so rich
Khazad players hardly upgraded or hurried. Workers left a worked jungle standing, a loss of food.
A Settler ordered for a free site stayed in production, the city not growing, after the site was
taken. One whose nearest site was more than 10 turns away held in its city for good. One whose single
escort was too weak waited out its 10 turns, since the city took it for escorted. City defenders and
casters left in a city overseas never asked for a ship. Animals never became the cages that give
happiness and culture.

**What changed.**
- `units::upkeep` takes the strongest upgrade that leaves the reserve. The gold floor is added once
  there, in `empire::hurry` and in `cards_economy::reserve`.
- `workers::worker_with` clears a worked tile's feature that costs yield. The health of a jungle
  removed is not counted.
- `expansion::drop_settlers_without_a_site`: more settlers than sites, and the orders furthest from
  done go, except in the last 3 turns.
- `expansion::settler` looks within 30 turns when no site is within 10 and one is left on its
  landmass, and marks a group waiting for a better escort, which `prepare_escorts` answers with one
  more fighter. A fighter in a settler's group is no spare escort.
- `units::garrison_unit` and `units::caster` go home by ship as armies do (`stranded::go_home`). A
  point where no ship of ours may enter (a barbarian city) is no pickup point.
- `units::cage_beasts`: at peace an animal the garrison can spare becomes the cage of the city it
  stands in, if that gives happiness or culture.

**Left out.** No animal walks to a city for a cage, nothing gathers the five of the Grand Menagerie,
and no transport picks up a group from an open coast.

**What checks it.** `units.rs`: `an_upgrade_past_the_reserve_does_not_hide_a_cheap_one`,
`the_vaults_gold_is_kept_once_by_an_upgrade`, `a_defender_and_a_caster_overseas_ask_for_a_ship`,
`a_spare_beast_goes_into_its_cage_at_peace`; `empire.rs`: `the_vaults_gold_is_kept_once_by_a_hurry`;
`cards_economy.rs`: `the_vaults_gold_is_kept_once_by_the_paymaster`; `workers.rs`:
`a_worker_clears_a_worked_jungle`; `expansion.rs`: `a_settler_in_production_without_a_site_is_dropped`,
`a_settler_sets_out_for_a_site_beyond_ten_turns`, `a_settler_with_too_weak_an_escort_gets_a_second`.
No win rate was measured.

## Research credits the tech that gives the thing, and a holy city's hero (2026-12-23; the entity audit)

**What for.** The decision logs of 24 games. Research gave Construction up to 864 points for Workshops
and Guilds 0, though the AI's workers build none before Guilds unless the leader is Fallow. Blasting
Powder had a better soldier in 2 of 1,521 valuations: the Arquebus needs Gunpowder, which only that
tech reveals. Astronomy was valued 1,751 times, at 77 on average, with no term for the range at sea it
adds. The siege goal led toward Rage in 17 of 28 seats and to the Cannon in 10, not to the Catapult:
the Berserker passed for a siege engine, and the first engine in the data was the goal. None of 6
Illian seats learned Poisons, the tech of their only caster of Whiteout. The Meshabber of Dis was never
offered to Calabim and Infernal players with more than four cities: only the four that get empire
orders are asked, and the holy city alone can train him.

**What changed.**
- `builds_value` credits an improvement to the tech after which the AI's workers may build it
  (`workers::build_open`), that tech's own yields on it included.
- A unit whose resource the same tech reveals counts a third of its gain, as metal weapons do
  (`unlocks::prospected`: the Arquebus, the Cannon, the Mithril Golem). Hidden deposits are never read.
- `sea_range_value`: 300 for each overseas city site or enemy coastal city brought into range, at most
  1500. Ad hoc.
- One definition of a siege engine (`production::siege_engine`) for research, production and the
  campaign's workshop; the goal is the engine the least research away.
- `civs/own.rs`: a shared unit that casts the civilization's own spell is own content.
- A governed holy city outside the four gets the order for its hero if it needs at most 60 turns
  (ad hoc).

**Left out.** Bigger holds for transports have no value in research (the owner's call), nor have the
techs' terrain trade and extra sight from water.

**What checks it.** `research.rs`: `an_improvement_counts_for_the_tech_that_lets_us_build_it`,
`a_unit_whose_resource_the_tech_reveals_counts_a_third`,
`a_hero_whose_resource_the_tech_reveals_counts_a_third`,
`range_at_sea_counts_what_it_brings_into_reach`, `the_siege_goal_is_the_nearest_engine`;
`campaign.rs`: `a_berserker_does_not_stand_in_for_the_catapult`; `civs/own.rs`:
`the_caster_of_an_own_spell_is_own_content`; `governor.rs`:
`a_holy_city_outside_the_top_four_trains_its_hero`. No win rate was measured.

## Main effects the value left out: free buildings, specialists, resources, experience, Nationhood's yards (2026-12-23; the entity audit)

**What for.** `production::generic_building_value` valued several wonders by their culture and great
people points alone. In the decision logs of 24 games: the Guild of Hammers was valued 596 times, never
with a term for its Forges or Engineers; the Great Library 97 times without research; the Form of the
Titan 423 times and the Shrine of the Champion 457 times without a term for the units they train; the
Heron Throne 278 times without a hammer; the Brewery 2,202 times, 1,937 of them at 0 or less. The Ride of
the Nine Kings was worth the same 4 experience to a civilization without a horseman as to the Hippus.
Nationhood was valued 5,452 times and never counted the happiness of its Training Yards, which the yard's
own value does count, and Religion promised the agnostic Cassiel the happiness of a state religion he
cannot adopt.

**What changed.** One term each, at the weights its neighbours use:
- `free_buildings`: a wonder's free building in each city without one, as that city values it, at least
  0 in all;
- `specialist_bonus`: what it adds to each specialist we have (by kind, and the Hall of Kings' for all),
  and a named free specialist at the 120 of any other;
- `bonus_yields`: the yield percentage for a resource the city has; the resource a building *provides*
  stays out (the owner's call; docs/AI.md, "Value the building effects `building_value` ignores");
- `global_experience`, by each city's hammers, and a promotion pick at the weight of a second free
  promotion;
- `experience`: that for one unit combat in full, times the share of our units it reaches
  (`code_effects::combat_share`). The disciples' and scouts' small rows (Desert Shrine, Dies Diei, Nox
  Noctis, the Wayfarer's Cairn) are now worth less than before, and nothing without such a unit;
- `production`: hammers on the water plots worked (`valuation::worked_water_plots`).

`economy_value` has the commerce, gold and research of these. `empire::old_value` counts the happiness and
health a civic gives for buildings (`civic_building_changes`, shared with `city_value`), and
`derived_value` takes as the religion to come only one the player may adopt.

**Checked by** `a_wonder_is_worth_the_buildings_it_gives`, `a_bonus_to_specialists_counts_by_our_specialists`,
`a_percentage_from_a_resource_counts_with_the_resource`,
`experience_everywhere_and_a_free_pick_count_by_the_hammers`,
`experience_for_a_unit_combat_counts_by_its_share`, `hammers_on_the_water_count_by_the_plots_worked`
(production.rs), `nationhood_counts_its_training_yards` and
`an_agnostic_leader_expects_no_state_religion` (empire.rs). No win rate was measured.

## The Godslayer's guards, a Homunculus's spell, a Tolerant leader's world ritual (2026-12-23; the entity audit)

**What for.** In 11 of 24 recorded games a Greater Werewolf of The Blade Returns took the Godslayer
at the end of the barbarians' own turn, so the four never stayed to guard it. 4 of the 15 Homunculi
trained in those games never got their one spell: with under 2 experience the rules cleared
`promotion_ready`, and `units::upkeep` looks no further. A Tolerant leader whose best city was a
captured one could not start its world ritual there (read in the code).

**What changed.** `casting::leaves_lying`: no barbarian takes the Godslayer from its tile, neither by
FfH's choice of spells nor as a blessing (`buff_cast`); other items as before. The other two are
fixes of the rules the AI needed no change for (docs/PORTING.md): `unit_test_promotion_ready` counts
a free pick, `city_project_civilization` gives a world ritual its owner's civilization.

**Checked by** `the_godslayers_guards_leave_it_lying` (casting.rs),
`a_free_pick_keeps_a_unit_without_a_career_ready` (unit/promotions.rs), the Homunculus in
`crates/ffh-core/tests/training.rs`, and `a_captured_city_builds_its_owners_world_ritual`
(`crates/ffh-core/tests/tolerant.rs`). No win rate was measured.

## Casts, trainings and builds that missed what the rules do (2026-12-23; the entity audit)

**What for.** Read in the code, not counted in games. The AI chose by a rule the engine does not
follow: an Earthquake two plots from the city, Domination of a city guard, Crush and Pillar of Fire
valued on the attacked plot when the rules pick another, a Feast one experience too high, a Tidecall
for a plot with a mana node, a card's world spell given to a city guard (which cannot cast, so the spell
waited until another unit came first), and Powder Charges for a raid war, or a third one past the
national limit. It took harm it did not see: a Beast of Agares in the capital (4 citizens, 4 turns of
disorder), the Evoker for a healer because it was the only offer, a Canal or Causeway over a working
improvement or one beside another, a Cairn on a hill with a resource. It let gains go: Supplies held
for ever and were priced as a great person in events, and a Summoner's casters did not see the bonus of
a summoning sphere, which they pick by its Primary or Secondary row.

**What changed.** `magic::py_value` (range, guards, `spells_a::crush_target` and
`pillar_of_fire_target`, which the rules use too), `civs/calabim.rs::feast_value`,
`world_spells_2::tidecall_plot_ok` (shared with the rules), `caster` in `cards_new_civs.rs` and
`cards_new_civs_2.rs` (`Game::unit_can_cast_untargeted`), `cards_map_rules.rs` (full wars,
`production::national_full`, links), `production::harm_turns` and `may_harm` for the Beast,
`units::best_promotion` (no card promotion worth 0 or less; the rules' automatic promotion no longer
takes one either), `cards_battle_more.rs::cairn_sites`, `units::supplies`, `events::free_unit_value`, and
`traits::promotion_value`.

**Checked by** `an_earthquake_counts_only_next_to_the_city`, `domination_counts_no_city_guard`,
`crush_and_pillar_of_fire_are_valued_where_the_rules_strike`,
`a_feast_is_worth_the_experience_it_gives`, `the_tidecall_drowns_an_enemy_shore`,
`a_city_guard_is_no_caster` (two files), `a_link_is_dug_once_and_over_nothing_that_works`,
`powder_charges_are_trained_for_a_full_war_up_to_the_limit`,
`a_beast_of_agares_is_priced_with_its_harm`, `a_healer_does_not_become_an_evoker`,
`automatic_promotion_takes_no_card_promotion_by_itself`,
`a_cairn_golem_raises_its_cairn_on_a_frontier_hill`, `supplies_put_up_a_building`,
`supplies_are_worth_their_best_building`, and `a_summoner_values_the_choice_of_a_summoning_sphere`.
No win rate was measured.

## A specialist is worth what it gives in its city (2026-12-23; the entity audit)

**What for.** Read in the code, not counted in games: the citizen governor (every AI city, and human
cities with automated citizens), a civic's specialists (`empire::specialist_value`), and an event's
free specialist did not see the +1 research a specialist gives in a city with the Sages perk
("Each specialist in this city gives +1 research"), about 10 of the governor's points; the event also
left out what civics and wonders add.

**What changed.** `Game::city_specialist_commerce` (the owner's `player_specialist_commerce` and the
perk) is what `governor.rs`, `empire::specialist_value`, and `events::value` read.

**Checked by** `the_sages_perk_raises_the_worth_of_a_specialist`,
`a_specialists_commerce_is_what_it_adds_to_its_city`, and
`a_free_specialist_is_worth_its_output_in_the_city`. No win rate was measured.

## Value the AI saw where there was none, or missed (2026-12-23; the entity audit)

**What for.** Read in the code, not counted in games:
- `council::value` judged the repeal of a mana ban by the ban in force: nobody held the mana, so
  neither its owner nor his enemies cared.
- Open routes were priced for a no-foreign-trade civic by our own routes only, not by the foreign ones
  that end in our cities; and a building's route pay counted a commerce at 20 points against the 70 any
  other lasting commerce counts there.
- The golem workshops looked for golems among the units with a unit combat, and golems have none.
- `bonus_trade_denial` read the favourite religion, which this AI never sets, so every two
  civilizations shared "none" and each resource went out one attitude step too easily.
- Research headed for, and paid 1500 for, a religion the leader's weights refuse.
- A Plantation on Incense was worth the resource before Philosophy lets it be traded, and Philosophy
  nothing for it.
- The rituals of Hyborem's Whisper, Rally, and For the Horde were built while their spell could take no
  effect.
- `events::trait_value`: a held Organized, Expansive, Charismatic, or Philosophical was priced with its
  own effect already in the numbers (a held Organized at half), a trait from Legacy of Kings in full,
  though it stays through any choice, and Raiders exactly as Aggressive, which is listed first.
- Capria's and Thessa's favourite wonders named buildings, read as unrelated building classes.

**What changed.** `council.rs`: a ban costs a full member whose capital's network has the mana, in
force or not. `caravans::civic_route_commerce_x100` counts the inbound foreign routes, and
`building_value` uses `valuation::BUILDING_COMMERCE_POINTS` (70). `code_effects::share` counts every
unit that attacks. The refusal eases for our alignment or our state religion.
`empire::refuses_religion` (the rules' weights) keeps such a religion out of the early beeline and the
founding bonus. A resource counts for a build only with its trade technology
(half for a worker while that is being researched); in research the technology that comes last gets it
(`traded_resources`). `world_rituals::civ_gate` asks what those three spells require. `trait_value`
prices a held trait without itself, a card's at 0, and Raiders' pillage gold at a quarter of a gold a
soldier while at war with a civilization (ad hoc). The favourite wonders name building classes.

**Checked by** `a_mana_ban_is_judged_by_its_members`, `no_foreign_trade_costs_the_inbound_routes_too`,
`a_harbors_route_pay_is_worth_its_commerce`, `a_golem_workshop_counts_the_golems`,
`only_a_shared_alignment_or_religion_eases_the_refusal_of_a_resource`,
`no_leader_heads_for_a_religion_he_refuses`, `a_refused_religion_is_no_reason_for_its_tech`,
`a_resource_is_credited_to_the_tech_that_makes_it_count`, `a_resource_waits_for_its_trade_technology`,
`a_ritual_waits_for_what_its_spell_requires`, `a_held_trait_is_priced_without_itself`,
`a_cards_trait_is_worth_nothing_to_choose`, `raiders_is_worth_its_pillage_gold_at_war`, and
`leader_favorite_wonders_name_their_own_class`. No win rate was measured.

## Peace at the Seven Pines beside a crusade, and a caster-kept building (2026-12-23; the entity audit)

**What for.** Read in the code, not counted in games:
- `casting::seven_pines_peace` asked `want_peace` about every team at war with us, a crusade's Host
  too, which makes no peace: it could hold back a peace with everyone else.
- `magic::upkeep_value` took another caster in the city for one that keeps its building only if it
  could cast this turn, so a second caster with an immobile timer counted for nothing. So did
  `magic::claimed_city_spell`, which sends no second caster where one is already.

**What changed.** Both ask the rules' own test: `Game::team_wars_peace_ends` (the teams the cast makes
peace with) and `Game::unit_keeps_building` (a unit that knows the spell keeps the building, whether
it can act this turn or not). The other rule changes of that pass (docs/PORTING.md, "Corrections of
the entity audit to spells") reach the AI through `unit_can_cast`.

**Checked by** `the_seven_pines_end_the_wars_we_want_to_end` (casting.rs),
`peace_is_not_cast_against_a_host_alone` (crusade.rs) and
`an_immobile_caster_keeps_his_wall_of_stone` (spells_a.rs). No win rate was measured.

## No Elegy or Hallowing once the counter is fixed (2026-12-23; the entity audit)

**What for.** The Sheaim's Elegy and the Elohim's Hallowing only move the Armageddon counter, and
nothing moves it after 100 or without the counter (game option). In an earlier batch all 20 came
after 100, and 2 of 19 with the slower clock: 600 hammers each for nothing.

**What changed.** A rule: `py_create_refusal` refuses both then. `own::first_ritual` asks
`city_can_create`, so the AI needed no change, and an Elohim AI still on the `HoldBack` route just
after 100 does not repeat its Hallowing.

**Checked by** `the_counter_rituals_are_refused_once_the_counter_is_fixed` (ffh-core
tests/armageddon.rs). No win rate was measured.

## Holding spells count the turns their victim loses (2026-12-23; the entity audit)

**What for.** Entangle, Spores and Blinding Light were valued by `immobile_turns`, 2 or 3. The timer
loses a turn as its victim's turn starts, before the victim can act, so Entangle takes one of its
turns and Spores two.

**What changed.** `magic::reached_value` (25 a lost turn), `magic::spell_worth` and
`casting::ffh_value` (20 a lost turn) count `immobile_turns - 1`: Entangle falls from 50 to 25 for
each enemy that can attack, Spores stays at 50. The spells' help says the same.

**Checked by** `holding_units_counts_the_turns_they_lose` (magic.rs) and `effects_name_their_limits`
(help/spell.rs). No win rate was measured.

## An upgraded missionary is no missionary; prizes are ships (2026-12-23; the entity audit)

**What for.** (F662, F568; read from the code, not counted in games.) The upgrade made a disciple's
new unit a reserve unit, and `unit_convert` then copied the missionary's unit AI back over it. The new
priest, soldier or Mage spreads nothing, so `units::missionary` held it in place for good, and it left
the group it had just joined. The worth of a Prize Court counted sea beasts as ships.

**What changed.** `unit_convert` gives the missionary's unit AI only to a type that spreads a religion.
`Game::unit_upgraded_ai_type` picks the reserve's, or a caster's own: an Ashen Veil Disciple that
becomes a Mage plays as one (`mana::is_caster` refuses a reserve unit). `cards_map_rules` counts the
units the Prize Court's rule takes (`Game::unit_is_ship`). The rules now also keep the AI from two picks
that did nothing for it: Halo on a disciple that cannot heal, and Combat I in place of a Homunculus's
spell.

**Checked by** `an_upgraded_missionary_is_no_missionary`,
`the_halo_is_offered_only_to_a_disciple_that_heals_in_battle` (ffh-core `tests/training.rs`) and
`prize_courts_capture_no_sea_beast` (`tests/cards_map_rules.rs`). No win rate was measured.

**Left.** A priest made from a disciple marches with an army as a reserve unit, not as a healer.

## Casts that did nothing: Sea Ice, a second Bloom, healing in an invested city (2026-12-23; the entity audit)

**What for.** The cast records of 12 games, against what each cast changed:
- **Scorch on Sea Ice**: 295 of one Malakim player's 310 casts changed nothing, over 120 turns. Sea
  Ice is snow, so `magic::terraform` promised tundra and sent casters to stand on it.
- **Bloom**: 35 of the 48 that came due for one player with many Leaves priests grew nothing. The
  tile stays bare for the 2 turns of the cast, so every priest on it began the same forest.
- **Repair and Feed in an invested city**, where nothing heals: 3 of 4 Repairs in one game, 6 of 15
  Feeds in two, each Feed for a Bloodpet.

The records hold neither the tile nor the siege: those causes are deduced from the code.

**What changed.** The rules refuse Scorch, Vitalize, Call Blizzard and Hellfire on Sea Ice, and Feed,
Heal, Healing Salve, Repair and Sirona's Touch in an invested city (Heal and Healing
Salve are still cast for what they cure). `magic::terraform` skips Sea Ice; a feature is worth nothing while
another unit on the tile is casting one (`casting::feature_pending`); `casting::repair_value` and
`Py::Heal` count no healing in an invested city.

**Checked by** `sea_ice_is_no_work_for_a_terraformer`, `heal_is_worth_nothing_in_an_invested_city`
(magic.rs), `a_second_priest_does_not_cast_the_same_bloom`, `repair_is_worth_the_damage_it_removes`
(casting.rs), `spells_that_change_a_plot_are_refused_on_sea_ice` (illians/tests.rs) and
`healing_spells_are_refused_in_an_invested_city` (sieges.rs). No win rate was measured.

## One gauge for city archers, and a facility judged by the unit's role (2026-12-23; the entity audit)

**What for.** Two places measured a unit otherwise than the choice they lead to:
- Research counts an archer's shooting from the back row in its city defense (x5/3, so an Archer 625
  against a Warrior's 375) and puts Archery or Bowyers ahead of everything under pressure. Production
  did not: the Archer had 412, lost to the Warrior per turn in most cities, and at 110% of it brought
  no Archery Range. In 12 games, 42 players had Archery as the defense goal; 22 of them trained no
  archer at all, and 741 Warriors.
- `enabler_building` compared plain attack, where `best_unit` counts moves, first strikes and
  withdrawal: a Horseman was 110% of an Axeman (204% by the Attack role's power), an Assassin 116% of a
  Champion (160%). `civs::own` copied that gauge.

**What changed.**
- The x5/3 is in `production::type_city_defense`, and `research::unit_defense` returns that: Archer 687,
  Longbowman 825, Javelin Thrower 550, Warrior 375, Axeman 400. (Research thereby counts first
  strikes too, and the penalty of units that defend cities badly.) The escort of a settler and the
  defenders `grand_plan` weighs a spike against keep the plain ratings (`city_defense_rating`): the
  first is to stay cheap, and the second is set against a plain attack under a margin measured that way.
- `enabler_building` takes the best gain of three roles, each by the power `best_unit` gives it
  (`type_city_defense`, `attack_role_power`, `city_attack_role_power`). With the Attack role alone, the
  first Hunting Lodge or Stable would have kept the Training Yard away: a Hunter has 500 in the field
  and 320 against cities, an Axeman 400 and 440. The bar of 133% and the limit of half the cities stand.
- `civs::own` weighs the own attackers by the same two powers. A Khazad with a Stable for its Hornguard (1938, and
  1320 against cities) and a Grove no longer researches Animal Mastery for its Myconid (1750 and 1120),
  as production prefers the Hornguard at the same price; without a Grove it did not before either.

**Known limit.** A city with an Archery Range and a Stable has no third to gain from a Champion (600
against a Horseman's 484 in the CityAttack role), so its Training Yard waits for a tier-4 unit.

**Checked by** `a_city_trains_the_archer_research_asked_for`,
`a_facility_is_judged_by_the_power_of_the_role`,
`a_hunting_lodge_does_not_keep_the_training_yard_away` (production.rs),
`the_defense_bar_parts_archers_from_warriors` (research.rs) and `the_nearest_own_content_is_the_goal`
(civs/own.rs). No win rate was measured.

## Jobs without a way to them: work boats and great people (2026-12-23; the entity audit)

**What for.** (F362, F363.) In the decision logs of 12 games `BUILD_FISHING_BOATS` was picked 1,999
times and finished 140 times, `BUILD_WHALING_BOATS` 209 and 8: a boat that chose a resource the rules
gave it no path to (waters of another team or unrevealed ones on the way, a diagonal between two land
plots) chose it again every turn, for up to 200 turns. Production counted such resources as well, by
sea area alone. Great people stood 251 unit-turns, in 8 stretches of 20 turns or more, away from a
capital they had no path to, though they can discover a technology anywhere.

**What changed.**
- `units::route_flags`: the way the rules find to a plot, danger aside: over safe territory, else
  through open borders or unrevealed plots, never an enemy's land. A worker (`workers::worker_with`)
  asks it of the job it chose, takes the direct way where that is the only one, and passes over a job
  with none (up to 8 a range). A move refused for danger is still waited for, as "Stuck workers take
  their next best job" below decided.
- `production::sea_resources_unimproved_reachable` follows the water a Work Boat can sail from the city.
- A Lanun boat no longer gives up its Pirate Cove for a resource it has no way to, nor chooses a cove
  site it has no way to.
- `units::great_person` walks to the capital only while there is a path; else he discovers, joins or
  starts a golden age where he stands. He joins a lesser city only when danger is not the reason.
- `victory::great_work` leaves a Great Bard without a way to the bid's city to those uses.

**Left:** a move refused for danger, an enemy's border next to the target included, is asked for again
every turn. The walks of missionaries, casters and settlers to a port still ask for safe territory
only (**Since:** mended on 2026-12-23, F1335 and F1841).

**Checked by** `a_work_boat_passes_over_a_resource_without_a_way_to_it`,
`a_work_boat_sails_through_open_borders` (workers.rs),
`a_great_person_cut_off_from_the_capital_discovers_where_he_stands` (units.rs) and
`a_bard_without_a_way_to_the_bids_city_is_left_to_other_uses` (tests/lifeboat_prep.rs). No win rate
was measured, and the picks were not recounted.

## Building effects the value did not read: ships, a wider city, palaces, war weariness, civic happiness (2026-12-23; the entity audit)

**What for.** `production::generic_building_value` left out effects the rules apply. In the decision
logs of 12 games:
- the **Shipyard** (+4 experience and +25% production for ships) was valued 1,869 times, always 0,
  while the same games trained some 680 armed ships; so no Queen of the Line either;
- the **City of a Thousand Slums** (a work area of radius 3) was valued 1,472 times, always 0;
- the **Summer and Winter Palace** were worth their culture only, 400 for the Winter Palace in every
  city, not the distance maintenance they end (8 gold a turn in a far city of size 10);
- the **Dungeon** (-25% war weariness) was valued 6,113 times, always 0;
- the **Training Yard** under Nationhood was always 0, and the Market, Tavern, Courthouse and
  Gambling House never had a happiness term: happiness from the civic in force and from the commerce
  sliders was not read.

**What changed.** One term each, from the rules' own functions (log steps `ship_effects`, `plot_radius`,
`maintenance`, `war_weariness`, `happiness`, `health`):
- ships' experience and production at the land army's weights, times the share of our units that are
  ships (`code_effects::naval_share`); the exiled Admiralty's own ship term is gone, as it would count
  twice;
- `valuation::radius_points`: the plots of the third ring we own, by `border_points`' computation;
- a government center: what the maintenance rules take off each of our cities with a center there
  (`city_calculate_distance_maintenance_times100_with` and its colony twin), as gold;
- `valuation::war_weariness_ended`: the citizens a war weariness modifier makes content, here and, for
  a wonder's, in our other cities, less the hammers a Manor makes of them;
- the building's own happiness and health by `city_building_happiness`, `city_building_good_health`
  and `city_building_bad_health`, so civics, sliders and events count.

**Left:** each city decides alone, so a city near the capital can start a palace for its culture before
the far city that would save more. `enabler_building` still looks at land units only: the Queen of the
Line follows a Shipyard, and does not bring one.

**Checked by** `ship_effects_count_by_our_ships`, `a_government_center_is_worth_the_maintenance_it_ends`,
`less_war_weariness_counts_by_the_citizens_it_calms`, `happiness_from_civics_and_sliders_counts`
(production.rs) and `a_wider_work_area_is_worth_the_plots_it_adds` (valuation.rs). No win rate was
measured.

## Spells whose gain the AI did not count (2026-12-23; the entity audit)

**What for.** In the decision logs of 12 games these spells were legal and hardly ever cast, or cast
blindly, as their effect is in code that no value read:
- Recruit Mercenary (153 valuations, all -720: its 180 gold and not the soldier), the spread of the
  Council of Esus (989, all -50: its 25 gold and not the religion), Sanctify (506 at 0), Sirona's
  Touch (778 at 0), the Seven Pines' Peace (4 at 0), and taking the Crown of Command or the Black
  Mirror from a weaker holder (24 at 0);
- a dragon's Breathe Fire before a strike: 25 valuations in hit points, none above its own 600 at the
  end of the turn, which was on FfH's scale;
- Hastur's Razor, cast 80 times of 88 at a flat 30, whoever was hurt.

**What changed.** `magic.rs` values Recruit Mercenary (`mercenary_value`: the event's price of the
unit, in a city of ours the enemies in sight outweigh, with a hurry's reserve left), Sanctify
(`sanctify_value`), Hastur's Razor (`hasturs_razor_value`; its `ai_weight` is gone), and abilities that
summon, so the breath is in hit points at both times. The threat is set against all our fighters in
the city: a Mercenary is no garrison unit, so with `production::garrison` every unit there would hire
one. `casting::ffh_value` counts our state religion spread to a city of ours, or abroad where a
missionary would go. Sirona's Touch and the Seven Pines have a step of their own at the end of the
turn (`casting::sironas_touch`, `casting::seven_pines_peace`): the first is free and no rival of its
unit's spells, the second is cast only when `diplomacy::want_peace` holds for every war it would end.
The Crown and the Mirror have the other items' weight of 50.

**Left:** nothing sends a unit to a Graveyard, the Seven Pines, or a city without Esus; Raise Skeleton
on a Graveyard still counts one Skeleton of three; a strong caster of Wonder still sits strikes out.

**Checked by** `a_threatened_city_hires_a_mercenary`,
`a_city_stops_hiring_once_the_mercenaries_hold_it`, `an_adept_on_a_graveyard_sanctifies_it`,
`a_dragon_breathes_before_the_strike`, `hasturs_razor_is_worth_the_wounds_it_moves` (magic.rs),
`sironas_touch_heals_the_best_hurt_fighter`, `the_seven_pines_end_the_wars_we_want_to_end`,
`the_council_of_esus_is_spread_to_our_own_cities` and
`the_better_fighter_takes_the_crown_and_the_mirror` (casting.rs). No win rate was measured.

## Ships' promotions valued by the naval duel (2026-12-23; the entity audit)

**What for.** (F371.) In the decision logs of 12 games Flanking I was offered 315 times and picked
315 times, always at 48; Combat I, at 45, was picked 21 times of 486. Flanking's 8 points of evasion
and Combat's 5 for magic defence are land battle stats, which the naval duel never reads. So every
warship took withdrawal on its own attacks before 20% strength in every fight.

**What changed.** `units::stat_changes_value` counts for a ship only what the duel reads: the
attack percentage, twice (strength, attacking and defending), and attack and defence points as a
percentage of its rating (Heroic Strength and Defense, for the Black Wind: 30, then 49; were 120
and 140, as points were measured against a land stat a ship has not got). Combat I to V and Flanking I and II are now 40 each,
Flanking III 20, Drill I 15 (was 25), Drill II 30, Magic Resistance 1. The first in the table wins a
tie, so Combat comes before Flanking.

**To expect.** Navigation I (60; picked 95 times in those games) needs Flanking I, so a ship now takes
it only after Combat V: fleets are stronger and slower. Nothing counts a promotion as a step to a
better one. If slow fleets show in games, count part of Navigation I in Flanking I.

**Checked by** `a_ship_values_promotions_by_the_naval_duel` (units.rs). No win rate was measured.

**Left.** Expanded Hull is worth 1: cargo space is not valued.

## Settlers with nowhere to go (2026-12-23; the entity audit)

**What for.** Twelve games: four Settlers of two cityless Infernal players stood still for 43 and 126
turns; about half of 53 transports built for a waiting Settler went to players none of whose Settlers
waited for a ship; players whose Settlers idled 60 turns or more trained 0.94 escorts a Settler, the
others 0.52. A Settler on a full landmass also held while there were sites on another one of ours
(read in the code; the logs called it `no_site`).

**What changed.** A player with no city searches 3, then 7, then 14 plots around its Settlers, and
walks up to 10 turns when it cannot found where it stands. `naval::settler_overseas` goes for a
coastal site on any other landmass, not only one without a city of ours. `naval::settler_waiting`
asks for the mark that decision leaves (`MISSIONAI_LOAD_SETTLER`), so production, research and the
empty transports answer only a Settler that waits for a ship. `prepare_escorts` trains nobody while
no site is left. Telemetry says `out_of_reach` where sites are left but none can be reached. In the
rules, the Infernal Pact now puts the Infernals where a city can stand (docs/PORTING.md).

**What checks it.** One unit test each: `a_settler_without_a_city_walks_to_a_far_site`,
`a_settler_sails_to_a_landmass_where_we_have_a_city`,
`a_ship_is_built_only_for_a_settler_that_waits_for_one`, `no_escort_for_a_settler_without_a_site`,
and in ffh-core `the_infernal_pact_puts_the_infernals_where_they_can_found_a_city`. No win rate was
measured. Open: what a Settler that never gets a site should do (only the Mercurians disband theirs).

## Priests for the armies; missionaries counted by religion (2026-12-23; the entity audit)

**What for.** (F324-F326; the counts are of 12 logged games.)
- No production step asked for a priest. As a city defender (city defense 258 or 308 against a
  Warrior's 375 for 25 hammers) it was a legal option 80 times and picked 0 times, though the choice
  of a state religion counts its priests (`research::unlocks::faith`).
- The three steps that train a missionary waited while any missionary lived, also one of another
  religion, which `units::missionary` holds in place for good: disciples stood idle in 14 stretches,
  855 turns in all.
- Research counted a fresh missionary as a ready upgrade to a priest. The rules refuse it below
  level 2 (docs/AI_ONLY_RULES.md, A3 f). One such unit doubled the value.

**What changed.** `production::priest`, asked in `decide` before the caster corps, at war, in a safe
city, while a unit is affordable: one priest, a second from ten attackers. The quota is ad hoc, after
the war wizards'. `Role::Priest` takes the healers with Divine who know a spell of their religion the
AI casts that hurts, summons or blesses. That leaves out the Overlords' priest (Tsunami has no
`allow_ai`) and the Empyrean's (Revelation works only beside hidden units). A priest upgraded to a
Paladin, Eidolon or Druid takes the attacker's AI (`production::soldier_from_healer`); it kept the
healer's and would have stayed behind as a caster. A high priest stays a caster.
`production::missionaries_of` counts the missionaries of one religion, by the order's unit AI in
training. `research::unlocks::veterans` asks `Game::unit_is_ai_missionary_novice`, which the rules'
refusal asks too.

**What checks it.** `production::tests::priests_with_a_spell_to_cast_are_trained_as_priests` and
`a_war_asks_for_a_priest`, `governor::tests::a_missionary_of_another_religion_is_not_waited_for`,
`research::tests::a_fresh_missionary_is_no_upgrade_to_a_priest`. No win rate was measured.

**Left.** A Priest of Leaves is no combat caster (`magic::combat_caster` leaves out lasting summons),
so it summons from a threatened city and does not march. A missionary of the state religion that
cannot reach the city without it (another landmass) still holds up the next one.

## God King after Despotism; Magocracy by the unit in training (2026-12-23; the entity audit)

**What for.** Two governments the AI never adopted, counted in the decision logs of 12 games:
- **God King** was valued 2,398 times and picked 0 times. The review counted a new civic's gain over
  the current one's value *or 0*, so Despotism (-1990) against God King (-573) was a loss of 573,
  not a gain of 1,417. In all 12 sampled reviews where Despotism stayed and God King was best, the
  reason was "gain too small to switch"; in one the false loss also held back three other civics.
  Research counted the whole gain: 63% of Mysticism's points came from civics never adopted.
- **Magocracy** was valued 1,045 times, at a mean of -1,182, and picked 0 times. It was charged 25
  points a turn for each soldier we had, though it only changes the price of units still to be
  trained: the larger the finished army, the worse it looked, against its own strategy text.

**What changed.** `empire::civics` and `finance::civics_due` count the difference between the two
values, also below 0; `ffh`'s forced choices (force.rs) copy the rule. `empire::city_value` prices
the unit a city trains now: at +25% its hammers make a fifth fewer, at -50% twice as many.
`cards_economy::civic_value` keeps only the 200 for a leader who favours mages (`ai_value_mage` above
100, which no leader has in the data today, so it adds nothing yet).

**To expect.** Almost all of God King's gain is the difference of the XML weights (-300 a city
against -1,000); its own terms are 15 to 65 points in the samples. It costs a turn of anarchy, which
the review does not weigh, and a second revolution when City States or Aristocracy come (+300 a
city, so they still replace it). Both are run by hand, so who runs the cities does not change.
Magocracy still loses to City States and Aristocracy in most empires.

**Checked by** `a_less_bad_government_replaces_a_worse_one` and
`magocracy_prices_the_unit_in_training_and_not_the_army` (empire.rs). No win rate was measured.

## Own content that never paid: Barnaxus's pieces, the Wellspring's mana, the Ascension, Loki (2026-12-23; the entity audit)

**What for.**
- **Rebuild Barnaxus** was worth -1 (only the lost Pieces counted): in one of 12 games the Luchuirp
  stood in their own city with the pieces and refused the cast on each of 20 turns.
- **Wellspring** took the mana owned least, ties in data order, so all five Amurites that placed one
  raised Death first and Air second, whatever they could use.
- **The Draw** was judged at the production the city has before it halves the city; the Ascension
  after it could then be refused as too slow (over 60 turns) or for a broke treasury (read in the
  code: no AI has started The Draw yet).
- **Loki** went to Disrupt cities also under No City Flipping From Culture, where none ever flips.

**What changed.** `Luchuirp::spell_value` gives the rebuild 5 a hammer of the hero in our own city;
`amurites::wellspring` takes the highest `mana::node_value`, as Agares's Well does;
`illians::draw_pays` counts the Ascension at half the pace, and `ritual` lets it past the treasury
test and gives it up to `victory::prep_turns` turns; `balseraphs::disrupt_target` asks the option.

**Left:** nothing sends a unit to fetch Barnaxus's pieces or to bring them home.

**Checked by** `the_pieces_carried_home_rebuild_barnaxus` (luchuirp.rs),
`wellspring_raises_the_mana_worth_most` (amurites.rs), `the_draw_counts_the_ascension_at_half_the_pace`
and `once_the_draw_is_paid_the_ascension_is_built_slow_or_broke` (illians.rs) and
`loki_seeks_no_city_that_cannot_flip` (balseraphs.rs). No win rate was measured.

## What unhappiness makes and ends, happiness elsewhere, slots and route origins (2026-12-23; the entity audit)

**What for.** Effects the rules have and the AI's values left out or paid flat (found by reading the
code, not counted in games):
- the hammer for each unhappiness (Governor's Manor, Pillar of Chains), the end of all unhappiness
  (Tower of Complacency, Unyielding Order), and the anger rivals under Republic cause us, which our
  own Republic or the Pillar ends, were worth nothing;
- happiness in the owner's other cities was 30 or 50 a city, also where no one can be unhappy or on
  another landmass, and health there was worth nothing;
- a specialist slot counted also where a civic makes the specialist unlimited;
- one more route origin (Inn, Tavern, Lighthouse) counted as one more route, though the number of
  routes is the player's.

**What changed.** `generic_building_value` reads `unhappy_production`, `no_unhappiness`
(`valuation::no_unhappiness_points`) and `no_civic_anger`, and values happiness and health elsewhere
city by city with `happiness_points` and `health_points`. `empire::city_value` adds the civic's anger.
`magic::upkeep_value` values a standing Unyielding Order on a copy of the game without it: read where
it stood, it was worth nothing, and the caster would have left. `new_slots` drops the slots a civic
makes unlimited. `caravans::opened_routes` counts an origin only past the free ones. Research takes
the happiness off a building or tech for cities that know no unhappiness, and the static building
value no longer counts a route origin (36 points a building). So the techs of Inns, Taverns and
Lighthouses are worth a little less early.

**Left:** the end of a city's resistance and hurry anger by Unyielding Order, and the
hammers other cities' Manors lose when the Pillar ends civic anger.

**Checked by** `no_unhappiness_is_worth_the_angry_citizens_and_the_growth_past_the_cap`
(valuation.rs), `hammers_from_unhappiness_count`, `the_end_of_unhappiness_counts`,
`the_end_of_civic_anger_counts`, `happiness_and_health_elsewhere_count_by_the_cities_there`,
`slots_of_an_unlimited_specialist_count_for_nothing` (production.rs),
`republic_is_worth_the_anger_it_ends` (empire.rs),
`a_route_origin_is_worth_a_route_only_past_the_free_origins` (caravans.rs),
`a_standing_unyielding_order_is_worth_what_it_saves` (magic.rs) and
`happiness_is_no_reason_for_a_tech_where_no_city_knows_unhappiness` (research.rs). No win rate was
measured.

## No war by accident, no healing where nothing heals, no race for a removed religion (2026-12-23; the entity audit)

**What for.** Three things the rules know and the AI did not ask (found by reading the code, not
counted in games):
- **Casts that start a war.** Wonder and Steal are not modelled by `magic.rs` and were cast for
  FfH's flat weight (300, 50) at peace, though each can start a total war. And when `magic.rs`
  refused a Snowfall or Ring of Flames for hurting a neutral, the fallback `casting::ffh_value` took
  off only 1000 for him, so three enemies in reach outweighed the war.
- **Automatons** heal only in a city with a Forge. A marching stack of hurt ones walked to the
  nearest city, could not heal, marched out and turned back again; the hurt ones of a mixed stack
  were split off there to wait for nothing. Any other place where nothing heals did the same (a
  besieged city, a Blizzard, open land in the Long Night).
- **Removed religions.** With the Empyrean or the Council of Esus off, Honor and Deception stay
  researchable and kept the 1500 (2700 for a favourite) for founding it, all game.

**What changed.** The rules say which wars a cast would start (`Game::unit_cast_wars`,
ffh/cast_war.rs; the client's question asks it too); both end-of-turn choices refuse a spell that
could start one with a team we have no war plan against. Such a caster's Wonder is no reserve
against its casts before a strike either. `ffh_value` rules out damage to a neutral, as
`magic::reached_value` does. `military::heal` asks `unit_heal_rate` of each hurt unit, where it
stands and where it would go. The value of founding asks `religion_can_be_founded`.

**Checked by** `damage_that_reaches_a_neutral_is_never_cast` and
`a_cast_that_risks_an_unplanned_war_is_left_alone` (casting.rs),
`hurt_automatons_go_to_heal_only_where_they_heal` (military.rs),
`a_removed_religion_is_no_reason_for_its_tech` (research.rs) and the tests of `cast_war.rs`. No win
rate was measured.

## A Tolerant leader plans for its captured cities; foreign lines upgrade; the Kuriotates' next city (2026-12-23; the entity audit)

**What for.** A Tolerant leader's captured city builds and trains as its founder's civilization
does. Production asked the city; every look-ahead asked the owner's own table of units and
buildings, so the AI never researched toward a captured Calabim city's Vampires, never built it a
Governor's Manor for them, and an elven city that made the most hammers kept the whole empire from
a Siege Workshop.

**What changed.**
- One helper of the rules, `Game::player_offers_unit`: the owner's unit for the class, or one a
  city of its offers (heroes the owner's only). Research asks it (soldiers, siege, transports, the
  first mage, specialists), and a recruit counts only from a city that offers it. A Gilded Legion's
  city counts by it too, whoever leads.
- `enabler_building`, `siege_building`, `caster_building` and `casters_up_to` ask the city's
  civilization; cities that can never have the building do not compete for it. `escape_tech` adds
  up a class's versions, `mana::buildings_value` and `code_effects::share` ask each city.
- `units::upkeep` upgrades a unit of another civilization's line (a Goblin, an Ogre, a Centaur, a
  Vampire) along that line, as the rules require; it asked for the owner's unit and was refused.
- The Kuriotates count full cities as the rules do (`player_full_cities`): with a full city lost,
  the C++ site value and `civs/kuriotates.rs` look for a full city's site (37 plots, not 9) even
  while settlements and outposts are held.

**Left:** the value of a civic's happiness for a building class (`empire::city_value`) still looks
for the owner's version, as the rule itself does.

**Checked by** `a_captured_citys_units_count_for_a_tolerant_leader` and
`a_captured_citys_siege_engine_is_ours` (research.rs),
`a_captured_city_builds_its_founders_facility` (production.rs),
`an_elven_city_does_not_block_the_siege_workshop` (campaign.rs),
`a_captured_city_trains_its_founders_adepts` (civs/mod.rs),
`a_foreign_lines_unit_upgrades_along_its_own_line` (units.rs), `an_outpost_is_no_full_city`
(civs/kuriotates.rs), `num_city_plots_kuriotates` (found_value.rs) and
`crates/ffh-core/tests/tolerant.rs`. No win rate was measured.

## Civilizations that ignore food pay nothing for food or health (2026-12-23; the entity audit)

**What for.** The cities of the Infernals and the Necropolis (`ignore_food`) eat nothing, their plots
give no food, and health is only food eaten. The first case, unlimited specialists, is the entry
below; reading every AI function that uses food or health found the rest (by reading the code, not
counted in games). The food difference of such a city read as a shortage, so its settlers waited for
a growth that never comes, while health, food from events, terraforming, the Granary's and
Agriculture's tech value, health resources, and sites were priced as for anyone.

**What changed.**
- The rules' `city_food_difference` is 0 for such a city (the client showed it starving).
- `valuation::growth_times` has no growth, so food, food kept and a citizen to come are worth 0;
  `health_points` is 0; `eaten_weights` takes food out of a table of yield weights. The civics not
  derived, `builds_value`, `terrain_value`, `terraform_value` and `events::value` use it. That a sick
  city never celebrates We Love the King Day is left out on purpose.
- Research counts no farms, no health, and a building without its food, food kept and health.
- A health resource is worth nothing to such a player, and a happiness resource only for the share
  of its cities that know unhappiness (`player_ai_base_bonus_val`); the flat worth of connecting any
  resource is dropped where nothing else needs it (`player_bonus_is_useless`).
- `player_ai_found_value` scores a site by hammers and commerce for such a player: a site of bare
  grassland is none, plains are good. Starting locations are scored as before.
- Settlers are trained at any size; a forest's health does not keep it from the axe.
- An event's happiness for a city is worth nothing where the city knows no unhappiness (its
  happiness for a class of building still counts flat).

**Checked by** `crates/ffh-core/tests/fallow.rs`,
`food_and_health_are_worth_nothing_to_a_city_that_ignores_food` (valuation.rs),
`a_player_that_ignores_food_does_not_research_for_it` (research.rs),
`a_terrains_food_is_worth_nothing_to_a_player_that_ignores_food` (code_effects.rs),
`terraforming_for_food_is_worth_nothing_to_a_player_that_ignores_food` (magic.rs),
`food_health_and_happiness_count_only_where_the_city_uses_them` (events.rs),
`a_forests_health_and_food_do_not_bind_a_player_that_ignores_food` (workers.rs),
`a_city_that_ignores_food_does_not_wait_to_grow` (expansion.rs) and the sanity check's `P4`. No win
rate was measured.

## Civilizations that ignore food value unlimited specialists; leftover citizens become Citizens (2026-12-23; the entity audit)

**What for.** `specialist_value` (empire.rs) stopped adding specialists when a city's food would go
negative. A civilization that ignores food always counts as starving there, so unlimited specialists
were worth 0 to it, and `civic_food_value` paid for food it does not eat. The Infernals never adopted
Guilds (0 of 51 Infernal civilizations), though forcing it raised their production from 33 to 84 a
turn and was better in 21 of 22 paired seeds (measured before this change, on the unfixed rules).
Both functions now ask `ignores_food`. Every arriving Infernal civilization knows Guilds, and it is
Hyborem's favourite civic in place of Apprenticeship.

**The next link** (rules, `governor_specialists` in ffh-core): the citizen governor gave the default
specialist its zero slots, though the rules allow any number, so a citizen with no tile worth working
and no slot free did nothing. It now becomes a Citizen. Bare grassland yields nothing to a player that
ignores food, so the Infernals' cities had the most of them.

**Checked by** `unlimited_specialists_are_worth_something_without_food` (empire.rs) and
`crates/ffh-core/tests/citizens.rs`. No win rate was measured.

## The grand plan: routes, steps and spike wars (2026-12-23, kept)

- **What:** the AI decided everything by the board of the turn. It now keeps a plan
  (`grand_plan.rs`, saved with the player; docs/AI.md, "The grand plan"): how it means to win, and
  what it does for that in the next few dozen turns. The owner's request and decision, and
  the owner's point too that a religion is part of it (the Ashen Veil for the demonic victory; the
  elves' Fellowship is counted by "A state religion for what it gives", below). With it, a rules
  change: at the turn limit the highest score wins *with* the Elohim.
- **Games:** seeds 1-10, Quick, six civilizations, to the end, against the base (`a4e298d1`, before the two
  entries below; the plan then gave a civilization's own faith 60 points as well):

  | per game | base | with the plan |
  |---|---|---|
  | civilizations' cities captured | 18.6 | 19.9 |
  | wars declared | 24.0 | 22.1 |
  | cities / techs / soldiers at turn 200 | 35.8 / 280 / 270 | 38.0 / 302 / 295 |
  | research a turn at turn 200 | 1983 | 1659 |
  | cities lost to barbarians | 0.6 | 1.4 |
  | game ends on turn | 294 | 283 |
  | CPU a turn | 166 ms | 186 ms |

  Nine mortal victories and one demonic (base: ten mortal; none demonic in the 47 games of the doom
  clock's entry). Ten games settle none of the smaller differences.
- **At the firings:** 178 spikes begun, 56 of its own choosing (Swordsmen, Axemen and Wood
  Golems most), the others the territory rule's wars given an end; 130 ended, with 72 cities taken; 5 reached their
  goal. Of 57 in four later games to turn 250: 22 ended because the victim became *another*
  civilization's vassal, 9 in peace, 8 as our vassal, 7 with the edge gone, 6 dead, 1 at its goal.
  Neither `HoldBack` nor `Outlast` was ever chosen: the counter always reaches 100 first.
- **CPU:** +12% over whole games, over the 10% rule of the turn-time budget, but not the plan's:
  its own functions take 0.4 ms a turn (0.2%; at most 2 ms for one player's turn), and four saved
  games (turns 120 and 170) played on for 12 turns with `FFH_AI_GRAND_PLAN_OFF=ALL` and without
  it differ by +1.6% (-4% to +10%). The rest is that the games go differently.
- **With the two entries below merged** (seeds 1-4, to the end): the ways to Doom are taken by 1
  to 2 mortal civilizations a game, and Hyborem's Contract, which no AI built before, is ordered
  in one of the four. Cities captured 21 a game against 27 with the plan off, wars 25 against 24,
  CPU 245 ms against 189: four games, not settled.
- **First version's faults, fixed:** the route flapped between building and seizing a lifeboat as
  its estimate crossed the deadline (a route is now kept 20 turns whatever the estimate); one
  victim was dropped and picked again every five turns (the plan no longer asks its own gate again
  of a war the territory rule chose); few spikes were its own (half the hammers and an even edge on
  the best defender asked too much: three quarters and 90%).
- **Open:** victims escape by swearing to a third party, so a spike should weigh who would take
  them in; cities lost to barbarians while `Expand` keeps the smallest army; no war for a holy
  city, and none of a spike's odds count a religion's soldiers.
## Every attack on a city on the pressing-on forecast (2026-12-23; kept)

1. **Why it made sense.** The entry below changed a test's course: `amphibious.rs`'s invasion landed
   9 Verdandi beside a city of Warriors and Palace Guards on turn 8 and stood there until peace on
   turn 60. The forecast it refused on read `p_wipe` 1000, no attacker lost, and `p_take` 0. The field
   attacks still played the waves, where each unit fights once: two squads beat the two squads of the
   garrison, and no battle is left to take the city. The rules let the units press on
   (docs/ENGAGEMENTS.md), and the strike has read that forecast since 2026-12-06 (that entry's last
   line lists this one as left). The test had passed only because a council's crusade had worn the garrison down from 10
   units to 1 by turn 15.
2. **The change.** `military::field_call` reads `forecast::decide_assault` for a city: the opportune
   capture, the landing, the adjacent and hunt attacks on barbarian cities, and the group assault they
   all launch (the gate and the act it starts read one estimate). The barbarians' and lone units'
   bars (`Rule::Bar`) are as before.
3. **What the games showed** (the 47 games of the entry below, with its change and then with both;
   counts a game):

   | | before | after |
   |---|---|---|
   | opportune captures tried | 3.5 | 8.5 |
   | of them, the city taken | 1.4 | 5.5 |
   | refused with every defender sure to fall and `p_take` 0: capture | 45.6 | 5.2 |
   | the same: adjacent, hunt, landing | 77 | 3 |
   | strikes started | 21.0 | 19.2 |
   | cities taken from civilizations | 19.6 | 22.0 |
   | cities taken from barbarians | 4.1 | 5.1 |
   | eliminations | 1.6 | 1.6 |

   A landed stack still attacks through the opportune capture, which comes first, so the landing's own
   count did not move (0.06). Games end as before (44 mortal victories, 2 domination, 1 conquest both
   times). `amphibious.rs` now takes its city the turn after it lands.
4. **Cost.** With the entry below, 97 -> 108 ms of CPU a turn (8 seeds, 200 turns, six
   civilizations, telemetry off, median 11% more). The slowest turn went both ways
   (median 498 -> 467 ms; one seed 405 -> 1088).

## A state religion for what it gives, and an audit of the tech scores (2026-12-23; the owner's request, kept)

The owner asked whether the Infernal Pact is too weak to be worth learning, then to fix how the AI
ranks it, and to find how much of what a technology offers the AI's scores count.

**Why the Pact was passed over.** It needs the Ashen Veil as state religion, and the AI chose its
religion by cities (10 each), a holy city (20), and a leader's favourite that the data sets for
nobody. Nothing a religion gives was read, nor the leaders' own weights (`religion_weight_modifiers`,
100 for the Sheaim's Veil). In 47 games (the seeds of the entry below) 17 civilizations ever adopted
the Veil, and of the 164 whose leader has a weight above 50, 48 ended with that religion.

**The change** (docs/AI.md, "The state religion"): a religion is worth its hold, the leader's liking,
and the civics, units, and buildings only its followers may use.

**In the 47 games** (paired, the same seeds; this change alone, before the entry above):

| | before | after |
|---|---|---|
| civilizations that adopted the Veil | 17 | 53 |
| that still had it at the end | 13 | 51 |
| that learned the Infernal Pact | 15 | 40 |
| that took Sacrifice the Weak | 10 | 30 |
| leaders with a weight above 50 who ended with that religion (of 164) | 48 | 74 |
| religion changes a game, after the first | 2.2 | 3.3 |
| Pacts a game that brought Infernals while Infernals were already here | 0.34 | 0 |

Population, soldiers, and technologies at turns 150, 200, and 250 did not move beyond the noise. The
six civilizations held 1.2 fewer cities a game at turn 200 (of 35; t -3.7) and as many at turn 250:
others held 0.9 more (Infernals and Mercurians that had come by then, breakaway civilizations). With
the entry above as well the gap is 0.9 (t -1.8), and at turn 250 the civilizations have 39 more
population a game (t 2.8).

- **First version, not kept: civilizations flipped between two religions** (2.4 changes a
  game before, 9.7 after, in the 11 games played). Two causes, both in the new value. A hero being
  trained counted for nothing, so the Hippus left the Council of Esus the review after they ordered
  Gibbon Goetia, lost the order, and came back, every ten turns. And units were on the research
  scale, where the Meshabber of Dis was 4000 civic points against 10 a city. Units are now worth
  their hammers above our own troops, those held or in training included, and another religion must
  be worth half more.
- **Second version: still too many changes** (4.3 a game, up to 7 for one civilization). The worth of
  Guardian of Nature, which gives happiness, went from -113 to 3263 and back for one civilization as
  its cities reached their cap and left it. A civilization that has changed now keeps the new religion
  for two horizons (`RELIGION_KEEP`).

**The audit.** 16 of the baseline games replayed with every candidate's value logged by item (the
same checksums), 96 civilizations. For each thing a learned technology offered: did the last
decision before it credit the thing, and did the civilization later use it (40 turns or more left)?

| | used and credited | used, not credited | of those used, credited | credited, never used |
|---|---|---|---|---|
| improvements | 668 | 147 | 82% | 97 |
| buildings | 1253 | 471 | 73% | 1703 |
| civics | 479 | 190 | 72% | 133 |
| units | 688 | 831 | 45% | 211 |
| rituals and projects | 0 | 60 | 0% | 0 |
| world spells and other spells a technology opens | 0 | 34 | 0% | 0 |
| all | 3088 | 1733 | 64% | 2144 |

- **Buildings.** 285 of the 471 are training buildings (Mage Guild, Training Yard, Siege Workshop,
  Stable, Hunting Lodge) whose units are credited instead: 87% without them. Another 155 could not
  be built yet at the decision (a second technology, a resource, three Libraries).
- **Units.** 316 are ships: only the first transport counts. 254 could not be trained yet by the
  rules' check. 164 were judged no better than the troops at hand, most of them Catapults (47) and
  Champions (33; a Horseman's speed gives it the same rating). 97 are Caravans and the like.
- **Promotions.** The 549 offers a technology opens are never credited, and none was ever taken:
  units take career promotions.
- **What a technology offers decides less than the plan does.** The pick is first by its own worth in
  43% of choices before turn 50, 23 to 35% from 50 to 200, and 55% after; its own worth is 20 to 25%
  of the median pick's score from 50 to 200. The rest is `tech_plan`'s list of goals. So a gap
  costs most for a technology that is on no list: the cheap ones above (Fishing, Sailing,
  Cartography, Bronze Working) are learned by 96% or more of civilizations whatever they are credited with.
- **Fixed here:** a building's free technology (the Infernal Grimoire was worth 3 points), and world
  wonders, which counted a static estimate: now their production value at the odds counted in the 47
  games. Of the civilizations that learned a wonder's technology first, second, ... sixth, 27, 16,
  10, 9, 5, and 1% built it.
- **Left as they are** (nothing shows yet that they cost anything): ships beyond the first transport,
  Caravans, rituals, spells, a unit or building that waits on one more technology or resource, and
  the Infernal Pact's own summoning (4 attitude with the Infernals for its founder).

## The doom clock at half its rate (2026-12-22; the owner's request, a rules change; the AI's estimate follows)

The owner asked to halve the speed at which the Armageddon counter rises: `CLOCK_TURNS` 300 to 600,
the timer's length kept (docs/PORTING.md, "The doom clock"). 47 full games at Quick, the seeds of
the entry below, with the clock at each rate:

| | clock 201 turns | clock 402 turns |
|---|---|---|
| the counter reaches 100, median turn | 150 | 228 |
| the game ends, median turn (range) | 218 (206-239) | 293 (184-357) |
| the clock's share of the 100 points | 76 | 57 |
| mortal / demonic / domination or conquest | 23 / 24 / 0 | 43 / 0 / 4 |

- **`victory::turns_to_100_likely` is a third of the clock's turns** (it was half). With the clock
  slower, what the civilizations add is a larger part of the rise. Chosen on 24 of the games, the same
  on the other 23.
- **No demonic victory in 47 games** (24 before). A Tower of Mastery stood before 100 in 14 of the
  first 24 games, against 5 of 47 with the faster clock. A balance question for the owner; nothing
  was changed for it.
- The victory plan starts at turn 136 at Quick (it was 77), as it scales with the turn limit.

## Civilizations use their own content (2026-12-22; rules and AI, kept)

The owner asked how far the civilizations put their unique mechanics to use, then to fix what that
found. Baseline 080bd352: 47 full games (six civilizations, standard map, to a decision, ending
around turn 220; 38 with one civilization forced, 9 with six), each civilization's units,
buildings, rituals, and casts read from the telemetry. What was wrong, and the change:

- **The Luchuirp had no workers.** `production::role_ok` refused a worker that `fights()`, and the
  Mud Golem has Defense 20. A worker is now a worker unless it attacks. In 6 paired games: Mud
  Golems 0 -> 5 to 7 a game, improvements at turn 150 1.5 -> 23, technologies 20 -> 27.
- **Late techs.** 33 own units and heroes, three Illian rituals, and Hyborem's Whisper stood behind
  techs that 0 to 11% of the survivors knew 20 turns before the end. Moved to those techs'
  prerequisites (docs/PORTING.md, "A civilization's own content needs no late tech").
- **Research toward own content** (`civs::own::own_tech`, a plan step after the hand-written
  beelines). `unique_unit_tech_value` scores only a tech that can be researched now, so nothing led
  down a path of several.
- **Own buildings** (`civs::own::building_floor`). Tailor, Jeweler, Cave of Ancestors, Chancel of
  Guardians, Citadel of Light, and Dwarven Smithy were never built with the tech in hand: what they do
  is written in the rules' code, or in effects the estimate does not read.
- **Content with an order of its own:** the Illians' rituals in their two best cities, a Freak for
  each Balseraph city's Freak Show, the Elegy and the Hallowing once a game.
  **Since:** in this entry's games every Elegy and Hallowing (20 of them) came after the counter had
  reached 100, when nothing moves it, so their use below is not real. With the slower clock (the
  entry above) 17 of 19 came before 100.
- **Triggers:** Sanctuary, March of the Trees, and Divine Retribution at one war with a civilization
  instead of two at once; Wane from level 5; Kidnap at peace too, from a team no stronger than us.

**What the games showed** (the same 47 seeds, 282 players paired): the mean share of a civilization's
games in which one of its own units, buildings, or rituals appears rose 35% -> 46% (167 of them; the
table is in docs/AI.md, "Own content"). Examples: Eurabatres 0 -> 47%, Magnadine 10 -> 62%, Flurry
6 -> 71%, Losha Valas 14 -> 64%, Corlindale 14 -> 79%, Tailor 0 -> 93%, Freak Show 0 -> 100%, White
Hand 50 -> 100%, Stir from Slumber 0 -> 50%, March of the Trees 12 -> 47%, Sanctuary 14 -> 57%. It
cost nothing: technologies at turn 200 34.7 -> 35.3 (t 1.5), beakers in them +6% (t 2.0; most of
it the Luchuirp's and the Calabim's), cities 5.0 -> 4.9 (t -0.7), 28 -> 27 civilizations destroyed. No
civilization lost research beyond t -1.4. The Sheaim's score fell on these seeds (1984 -> 1254, t
-2.3) but not on 12 fresh ones (10305-10316: 1600 -> 1935 at turn 200, t 0.9).

**What went wrong on the way**, found by reading the games that got worse:

1. Samhain needs no tech, so it was the first thing the Illian capital built (turn 21): one city at
   turn 50 instead of two or three. It waits for the third city.
2. Rituals were refused in a city with any threat in sight. The guards of a lair next door, whom
   the garrison holds, counted for 100 turns (White Hand in 1 of 3 games). They are refused only
   where the forecast says that the city may fall (`world_rituals::in_danger`, the test that
   already kept a world ritual under way).
3. The first version of the research step pushed every own piece within reach ahead of Currency and
   Taxation, and counted units that production never picks. The Doviello knew 26 techs at turn 200
   instead of 31 (Khazad 32 for 35, Clan of Embers 26 for 29), and their Battlemasters were gone
   (71% -> 0% of games). Now one piece at a time.
4. That was not enough (all 47 games: techs at turn 200 +0.0, t 0.0; Sheaim 37 -> 33, t -3.1). The
   plan gives its bonus to two goals, so while a beeline was open the own piece took the economy's
   place: 4 of 16 Khazad knew Taxation by turn 190 instead of 11. Own content now waits behind the
   economy until the beelines are done, and an attacker that needs a building we have not must be a
   third better, as production asks (Khazad learned Priesthood and Animal Mastery for a Druid and a
   Myconid, and trained neither).
5. The floor made a building of 300 hammers the first choice of a city with 10 a turn: Sheaim cities
   built 1.7 more Planar Gates and 1.5 fewer Libraries a game. It now holds only where the city
   builds it within 20 turns.
   The empire's first of a kind may take 40: with 20 for it too, 40% of the Sheaim had a gate (47%
   before any of this), and with 40 in the most productive city only, which always has something
   better to do, still 40%. In any city: 8 of 12 on the fresh seeds, 4 of 12 before. (The 47 games
   above were played with 20 for all.)

**Still not used** (47 games): The Draw and Ascension (Religious Law around turn 190 and 1,650
hammers more, in cities that make about 25: within a player's reach, not yet the AI's), Kidnap (the
Svartalfar have the Rangers for it, but nobody to take: the AIs settled 40 of the 1,343 great people
they made), the Bison Rider, Skuld, the Ogre Warchief, the Luonnotar,
the Mercurians' late angels, and the units the Khazad and the Luchuirp share with others (Druid,
Shadow, Bone Golem, Myconid). Rare: Hellhound, Firebow, Dwarven Smithy, Citadel of Light. Wane was
cast 11 times in 12 Sidar games (2 before).

## Research for the empire that will use it (2026-12-19, kept)

The baseline is 9270dd41. The standard choice gave every civic a flat bonus, then priced even
Crusade for a civilization that could never run it. The same score multiplied the Tower of the
Elements by up to six cities. Knights, Archmages and High Priests could earn zero military
credit even for an army ready to use them. Leader flavor alone could be worth thousands of
points on the strength of a military label. The changes and their scales are in AI.md, Research.

Measured with temporary logging of ordinary research spending and completions, the scores offered
at each choice, and turn snapshots. 64 paired Standard Marches games, seeds 1 to 64, seven random
AI seats, Noble, Quick, temperate, low seas. Same starting civilizations and leaders within each
pair. A finish is a technology completed by an ordinary research turn. A discovery supplied
entirely by other means is excluded. A seat can count in several branches.

| Starting seats finishing a capstone | Before | After |
|---|---:|---:|
| Any | 89 | 135 |
| Arcane | 7 | 4 |
| Faith | 2 | 1 |
| Steel | 19 | 9 |
| Cavalry | 4 | 41 |
| Artifice | 43 | 45 |
| Wild | 26 | 47 |
| Mercantile | 51 | 77 |

These checks include repeated offers to the same player.

- Crusade earned credit in 0 of 1,071 Fanaticism evaluations outside the Bannor, and 15 of 42
  for the Bannor. Fanaticism still outranked Religious Law on 151 of 153 first joint offers.
  Religious Law would improve a civic in 13 of 1,858 evaluations. Only 12 of 1,858 had a veteran of
  the right line and level for Theology. A positive projected Theology unit gain remained in
  6 of 1,858 after checking resources, religion, cities and limits.
- Elementalism outranked Necromancy on 155 of 411 first joint offers, formerly 392 of 406.
  Warhorses got specialist credit in 368 of 409 evaluations. Of 41 finishing it,
  30 fielded a tier-three or higher unit requiring it at a turn boundary.
- A first draft gave a field upgrade the opening plan's full bonus. Animal Mastery alone
  went from 26 to 151 finishes. A second version with a smaller bonus still gave 121 finishes
  and only 10 of those players fielded one of its units. Now a direct upgrade needs an actual
  candidate to enter the plan, missing facilities cost turns and each combat role competes
  separately. Of the 47 players who finished Animal Mastery, 6 fielded its units.
- Replaying the 29 baseline games with a finish in Rage, Mithril Weapons, Warhorses, Theology
  or Animal Mastery with a unit log reproduced their choices and outcomes. Of the 19 who
  finished Rage, 15 fielded its units. A draft awarding one soldier's benefit to the whole
  upgrade pool lost all 19 Rage finishes. Each actual candidate now contributes up to the
  class limit (four at most). All 6 players who finished Rage fielded its units.
  The number who knew both prerequisites, Fanaticism and Iron Working, fell from 132 to 37.
  Mithril Working rose from 8 finishes to 19, with Mithril Weapons rising from 2 to 3.

Across all starting seats at turn 200, population -1.1%, military units +6.2%, power -1.7%,
known technologies -4.5%, cities lost +9.7%. Ordinary research spending before turn 200 was
down 2.0%. Capstones reached by turn 200 went from 28 players to 81. The median end turn was
225 before and 221 after. Also ran seeds 1 to 4 with a Rush opponent in slot zero and again
with Horde. The other six seats lost 41 cities before and 34 after against Rush by turn 200.
Against Horde they lost 48 before and 35 after. These checks can flag a large break.
They do not measure a win-rate change.

## Strongholds change hands only by capture (2026-12-19; a rules change, the AI's answer ad hoc)

The rule and whose call each part is: docs/CARDS.md, section 1 ("How a stronghold changes hands").
A barbarian city that holds a True Wonder no longer revolts to culture, Rantine is consumed when
he converts one, and Loki's Disrupt and Hyborem's Whisper pass it over. Setup: seeds 1-24, six
civilizations, Standard map, Quick, 300 turns; before = master `aa55ce99`; each game replayed with
its log (`FFH_LOG=all`) so that a change of hands is read from the revolt's own line, not inferred.

**How the 192 strongholds (8 a game: 3 tier I, 3 tier II, 2 tier III) first changed hands.**

| | before | with the rule |
|---|---|---|
| changed hands | 90 | 55 |
| by culture revolt | 38 | 0 |
| by Rantine's Convert City | 16 | 4 |
| by assault | 36 | 51 |
| tier I / II / III taken | 45 / 35 / 10 | 32 / 15 / 8 |
| tier III taken by assault | 2 | 8 |
| units the attacker lost for a tier I / II / III | 7.2 / 5.3 / 11 | 6.5 / 6.2 / 8 |
| median turn of an assault's capture | 136 | 167 |

The 38 that the entry below left untraced were all culture revolts, the first on turn 81: a
barbarian city flips at its first revolt, with no garrison test. Every assault is fought within
one turn (a median of 9 battles of 3 attackers each on the day the city falls). The 13 players at
peace with the barbarians (the Clan under Sheelba or Jonas, the Doviello under Charadon) took none
by culture before and none by assault in either set: the AI never declares war on the barbarians
(the rules do not forbid it). The Clan's 16 conversions fall to 4 because Rantine is spent by the
first.

**The AI's answer** (ad hoc, as a rules change allows; neither went through the loop):
- Rantine converts plain barbarian cities first and a stronghold only when no plain one he can
  convert is in reach (`civs::clan_of_embers::rantine_target`); the generic caster never spends
  him on one (`ClanOfEmbers::spell_value`).
- A conquest that holds a True Wonder is never razed (`diplomacy::raze_conquered_city`). This was
  the chain's next link: with no revolt, a stronghold inside a civilization's borders starves to
  size 1 or 2, and the AI razed 4 of the strongholds it then took (of 21 razings), True Wonder and
  all. Before the rule it razed none: those cities had flipped. With the fix: 0 of 17.

**Guardrail** (`ai_metrics.py`, per 24 games, before | with the rule): cities taken from
barbarians 161 | 122, lost to barbarians 92 | 102, civ from civ 227 | 226, founded 1192 | 1203,
wars 352 | 353, eliminated 27 | 33; at turn 200 population 31.7 | 31.9, military 31.0 | 32.8,
research 138 | 152, barbarian cities 6.6 | 8.6. Flat but for what the rule means to change, and
for the eliminations, which rose and were not followed: of the civilizations that end with no
city, the last city went to a civilization's assault in 19 | 25 and to the barbarians' in 9 | 8.
Turn time 101 | 87 ms (the two sides under different loads; no slowdown).

**Left open.**
- `campaign::city_value` still does not read `City::wonder`. A bonus for the wonder was not
  added: `choose_target` drops its best target when it is beyond the force in reach, so a large
  bonus on a tier III would more often leave the army with no target than send it there. An AI
  that seeks True Wonders is a question for the loop (count first: 137 of 192 stand at the end).
- Tier II and III mostly stand: 57 of 72 and 40 of 48 are never taken.
- An AI at peace with the barbarians never declares war on them for a stronghold (above).

## Strongholds train only their garrison (2026-12-18; kept: the barbarian AI's answer to a new rule)

**What the games showed.** The scorecard on master (`fee88b8c`, `vital_signs.py`, 24 Quick games
of six, seeds 1-24): 239 cities fell to barbarians (10.0 a game), 83% of them with no soldier in
the city when the siege began; the same seeds gave 106 on 2026-12-14. Three revisions on those
seeds (`ai_metrics.py`, per game):

| | `09c5ee32` (12-14) | `c43f2ecf` (before the strongholds) | `fee88b8c` (master) |
|---|---|---|---|
| cities captured by barbarians | 4.5 | 2.9 | 9.25 |
| cities founded | 59.4 | 58.9 | 45.1 |
| cities a civilization took from another | 12.96 | 11.17 | 7.88 |
| wars declared | 16.9 | 16.8 | 10.5 |
| civilizations eliminated | 1.54 | 1.33 | 1.88 |
| barbarian military units at turn 50 / 100 | 47 / 57 | 44 / 54 | 145 / 188 |
| a civilization's cities / population / military at turn 100 | 4.6 / 20.6 / 12.9 | 4.8 / 22.5 / 13.9 | 3.7 / 17.5 / 10.9 |

The step is the True Wonder strongholds (`b64d53cb`, 2026-12-17; docs/CARDS.md, section 1):
eight barbarian cities stand on the map from turn 0, and `production::choose_by` gave them FfH2's
barbarian city list like any barbarian town. That list always trains a unit, and every unit on it
but the archers is a raider. A Warrior costs 16 hammers at Quick: in seed 1 the barbarians held
26 Warriors at turn 10, 84 at turn 50 and 121 at turn 75, leaving as bands
(docs/BARBARIANS.md) from the first turn they may. The strongholds themselves stood behind 10-16
units at turn 50 and 15-27 at turn 150: 48 of 192 were ever taken by a civilization, the first at
turn 85, the median at turn 162. The list also puts its unique unit first: a stronghold was
ordered to train the Acheron on turn 0 in every one of the 24 games (before the strongholds he
came with the first barbarian town, in the middle of the game).

**Variants** (one binary with a throwaway switch on what a stronghold trains, seeds 1-24, per
game):

| | master: the list | nothing | A: the list, only below the tier's defenders | B: the list, from the barbarians' first turn |
|---|---|---|---|---|
| cities captured by barbarians | 9.25 | 4.33 | 3.62 | 10.08 |
| cities founded | 45.1 | 49.8 | 49.6 | 46.8 |
| cities a civilization took from another | 7.88 | 9.54 | 8.67 | 7.12 |
| wars declared | 10.5 | 13.5 | 13.5 | 11.1 |
| civilizations eliminated | 1.88 | 1.25 | 0.88 | 1.5 |
| barbarian military units at turn 50 / 100 | 145 / 188 | 85 / 81 | 88 / 89 | 122 / 177 |
| a civilization's cities / population / military at turn 100 | 3.7 / 17.5 / 10.9 | 4.6 / 21.9 / 14.8 | 4.6 / 22.0 / 14.9 | 3.9 / 19.0 / 12.1 |
| a civilization's population at turn 200 | 23.3 | 33.9 | 33.0 | 28.5 |

B changes nothing: the flood is not a matter of the first turns, eight cities training raiders
without pause is. Nothing and A give the civilizations the same world; A is the one that lets a
stronghold worn down by an attack that failed stand up again, so a True Wonder is not won by
feeding it one Warrior a turn.

**Kept** (`production::stronghold`): a stronghold trains only what refills the garrison it was
founded with (`Game::city_stronghold_garrison` below `Game::city_stronghold_staff`: the tier's
defenders and the two archers every barbarian city is founded with), the list's pick as a
garrison unit; its garrison full, it trains nothing. It never trains the list's unique units: the
Acheron and Tumtum are born in barbarian towns again (the Acheron ordered in 23 of the 24 games,
between turn 44 and 113).
Barbarian towns that are not strongholds are unchanged. Two things differ from the switch's A,
which counted only the tier's defenders as staff (a stronghold refilled after its third loss, not
its first) and let a stronghold short of its garrison train the Acheron; the kept rule was
measured again.

**Where it fired** (telemetry, the same 24 games; A is the switch's variant):

| | master | A | kept |
|---|---|---|---|
| cities fallen to barbarians | 239 | 87 | 92 |
| ... on distinct city plots; plots that fell twice or more (their falls) | 181; 35 (93) | 71; 14 (30) | 75; 13 (30) |
| barbarian sieges of a civilization's city; share that took it | 827; 29% | 390; 22% | 410; 22% |
| cities fallen to civilizations | 106 | 111 | 131 |
| strongholds taken by a civilization, of 192 | 48 | 81 | 90 |
| ... by assault / by Rantine's Convert City / by neither | 11 / 11 / 26 | 36 / 13 / 32 | 36 / 16 / 38 |
| ... first turn; median turn; before turn 100 | 85; 162; 4 | 69; 143; 13 | 69; 147; 11 |
| raid wars whose party arrived | 43% | 55% | 52% |
| muster picks delivered | 22% | 44% | 35% |
| a civilization's population at turn 100 / 200 | 17.5 / 23.3 | 22.0 / 33.0 | 21.5 / 31.7 |
| research at turn 100 / 200 | 47.0 / 115.2 | 49.7 / 152.2 | 49.4 / 138.3 |

The kept rule against master, per game (`ai_metrics.py`): cities captured by barbarians 9.25 ->
3.83, founded 45.1 -> 49.7, taken by a civilization from another 7.88 -> 9.46, wars 10.5 -> 14.7,
eliminated 1.88 -> 1.13, barbarian military units at turn 50 / 100: 145 / 188 -> 88 / 100.
Turn time (seeds 1-12, four games at a time, each side twice): the first 40 turns 16.1 -> 13.3 ms a
turn, the first 100 turns 30.6 -> 28.3, the whole game 80.4 -> 89.7 (+11%). The cost is in the
late game; its cause was not profiled. Likely the larger civilizations and their wars (a third
more population at turn 200, 40% more wars), but `c43f2ecf`, before the strongholds, ran the
same seeds at 81.1 with a world as full, so the eight barbarian cities and the barbarian units
still standing (100 at turn 100 against 54 then) may be part of it.

**Whose call.** That strongholds exist and what they hold is a rule on master (`b64d53cb`); what
they train is not written in it (docs/CARDS.md said "staffed with garrison-locked defenders" and
nothing about raiders). The garrison rule is this session's default for the barbarian AI, not the owner's
decision. It sets how hard the first hundred turns are for a human as well: 88 barbarian military
units at turn 50 against master's 145, and 44 before there were strongholds.

**Left open, from the same games.**
- More strongholds change hands without an assault than by one (54 of 90 against 36). 16 were
  Rantine's Convert City (the Clan's hero). The other 38 are acquisitions the telemetry calls
  `other` with no converting spell cast that turn: a barbarian city going over to a neighbour's
  culture at its first revolt, most likely (not traced to the revolt itself). A True Wonder comes
  with the city either way; whether one should be won by culture is the owner's question.
  (Answered 2026-12-19, the entry above: all 38 were revolts, and a stronghold no longer revolts.)
- `campaign::city_value` does not read `City::wonder`: a stronghold is worth what any barbarian
  town of its size is (plus 300 where the wonder's building is a World Wonder). The civilizations
  do campaign against strongholds as against barbarian towns (under A, a first campaign against a
  barbarian city between turn 38 and 107 in every game), so this was not built.
- The barbarian falls that remain (92) come from turn 75 on, to bands of five of strength 11:
  in 51 the owner's whole army was worth less than half the band, and 75 cities had no soldier
  beside their guards.
- Cities that came back from the barbarians by revolt fell to them again more often than those
  retaken by assault (under A: 12 of 79 against 5 of 66; 7 of the 12 within ten turns).
- `ai_metrics.py` had a syntax error from 2026-12-14 (`3aa5956f`: an apostrophe inside a
  single-quoted string): the guardrail could not run on master until this change.
- The fuller world reached a rules bug more often: `ffh-stress` (handicap, options, speed and
  world matrices, seed 1, 200 turns: 76 games) failed its invariant "a vassal's open borders
  agree with its master's" in 1 game on master and in 4 distinct games with the garrison rule. A
  crusade Host was given passage through a lending vassal's lands alone; it is now given to the
  vassal's bloc (docs/CRUSADE.md), and the 76 games pass.

## The Tower of Mastery from two lesser towers (2026-12-14; rules change, AI kept reasonable)

**The rules** (the owner; docs/PORTING.md, docs/ARMAGEDDON_ENDING.md): the Tower of Mastery
needs any two of the four lesser towers (it was all four); a lesser tower costs 800 hammers (it
was 300) and needs two of its four spheres, the Tower of Divination three (it was any one).

**The AI** (`victory::tower_state`): of the lesser towers a civilization lacks, the plan takes
as many as the Tower of Mastery still needs, the nearest first: those whose spheres it has or
has a waiting deposit for, then one a city has put hammers into, then the least research, then
the fewest hammers. Their techs (and those that make the deposits count) are the plan's
research; the estimate builds them in as many of the best cities. Nothing else changed: the
same margins, the same one city for the Tower of Mastery. The situation test builds the
choice (`lifeboat_prep.rs`: three of Divination's spheres and two of the Elements' make those
two the plan).

**Measured** (24 Quick games of six, seeds 1-24, against the same games on master before the
rules; not a keep-or-drop measure, the rules are the owner's):

| | before | after |
|---|---|---|
| Tower: tried, built | 10, 4 | 8, 1 |
| civilizations with the plan's spheres in reach at turn 125 | 26 of 144 | 30 of 144 |
| civilizations that built the Tower of the Elements / Necromancy / Alteration / Divination | 25 / 11 / 8 / 8 | 2 / 1 / 1 / 0 |
| lifeboats made by a civilization, all kinds | 6 | 3 |
| mortal wins | 9 | 8 |

The spheres are no scarcer for the plan than before; the lesser towers are. At 536 Quick
hammers (455 for an AI) a tower is 60 turns of a median AI city, and the generic building value no longer buys
the Tower of the Elements for its own effect (25 civilizations did at 201 hammers). The seven
that tried and did not finish: two lost the land of their second sphere, three (the Amurites
with 4 to 6 cities) never got the estimate inside the turns left, one took the culture lifeboat,
one's estimate swung with its research (docs/AI.md, "Victory pursuit", the paragraph on these rules).

**The Tower of the Elements' four guardians** (the owner's rule, the same day; it gave one of
the four at random). `code_effects.rs` values the four free units (`Effect::FreeUnits`; the
one-of-these effect is gone with its only user). Same 24 games: 10 civilizations built the
Tower of the Elements (2 with one guardian at 800 hammers, 25 at 300), the Tower of Mastery
was tried by 11 and built by 2 (8 and 1), one of the two losing its city before the end.

**Open.** The AI does not trade for mana, and a second sphere is now what most civilizations
lack for a tower. The Tower of Divination's free technology is still valued at 0 (valued since:
`valuation::free_tech_points`) and chosen as ordinary research is.

## A lifeboat of its own: the Tower, the Altar, the most cultured city (2026-12-14; the owner's request, kept)

The owner's request: have the AI pursue the relevant victories when opportunistically viable,
and measure how often a civilization tries and, of those that try, how often it succeeds. The
design, the estimates and the full table are in docs/AI.md, "Victory pursuit"; this is what the
games showed along the way, so that the next round starts from it. 24 Quick games of six
civilizations (seeds 1-24, `ffh stats --seed N --civs 6 --turns 268 --every 5 --detail`), 144
civilizations that started a game, five builds on the same seeds.

**Kept version**: the Tower of Mastery tried by 11 and built by 5 (45%), all five held to the
end; the culture lifeboat bid for by 5 and won by 2 (40%), both held; the Altar's first stage
made by 20, the second by 4, the final altar by none. The mortals won 8 games of 24, against 3
with the planner silent (same rules, same seeds). Not judged on that: each change below was
made on what its own tries did.

1. **The first build tried and did not finish.** Tower: 18 tries, 4 built. Traced (the
   Balseraphs of seed 9): the goal came and went four times, because the research estimate read
   the rate off the technology being researched (a technology others know is researched up to
   3.6 times faster: 885 beakers a turn at one snapshot, 246 of research commerce); between two
   of the Tower's techs six others were researched, the goal's bonus (double plus 4000) losing
   to them; and the Tower of Mastery, ordered in whichever city was best that turn, got 9
   hammers a turn, so the plan was dropped 30 turns before the end with 418 to go. Fixed in
   turn: each tech at its own rate, only the path researched, one city for the Tower at two
   thirds of its production, urgent once the timer runs. The same civilization finishes at turn
   185.
2. **The counter reaches 100 in half the clock's turns, not three quarters** (measured over 48
   games; docs/AI.md). At three quarters, 28 civilizations bid for the culture lifeboat and 24
   came short, eleven of them within a third of the floor.
3. **A bid at the least effort eases off too early.** The slider went 40, 20, 0 as the estimate
   was met and the city came short at 100 (8 bids, 7 short, 3 of them by less than a fifth).
   The bid now takes the least effort that is enough in three quarters of the turns.
4. **What the AI's choices do not move.** A median AI civilization's cities make 7 to 8 hammers
   a turn each (Quick, turns 100 to 200): the Tower of Mastery and the final altar (804 hammers
   at Quick) are a hundred turns of such a city against a timer of 67, so only the largest
   economies build one (four of the five builders were the Balseraphs with 8 to 15 cities). A
   game sees 2 Great Prophets at the median, all civilizations together, and the Altar takes
   two of one civilization's. Without effort the most cultured city stood at 30% to 80% of the
   Influential floor at 100 in 23 games of 24. These are the rules' numbers (docs/
   ARMAGEDDON_ENDING.md, Open, 1), reported to the owner with the measurements.

Not tried: priests in the Altar's city for a second prophet; the culture build as an empire
order in a governed city (most cities are governed by turn 100, and the bid counts no process
there); a looser bar for trying (a failed try costs research and one city's production, a
success is the game).

## The raiding party's tag (2026-12-14; the tag set again after the skip: kept; the party walking on at a refusal: not kept)

The raid walk's arrival was under its record ("The raiding party's walk", 2026-12-05: a party on
the land in 55% of raid wars, 25% quiet): on the base `b8487f8`, 25 of 67 on seeds 1-12 and 7 of
27 on seeds 13-24 (34% of 94, 39% quiet). Traced on master `10fa287` (seeds 1-12, six
civilizations, Standard, Quick; `FFH_AI_TRACE`, telemetry), where the same count reads 26 of 49
(53%), 12 quiet: the two builds' games differ from the first siege on, and the count moves
that much between games.

1. **Why it made sense.** Of 42 raid wars the rule declared, the declared party stood on the land
   in 26. By its walk at the declaration: 3-6 turns, 11 of 13 arrived; 7-9 turns, 15 of 29. The
   16 that never arrived: 8 stopped walking before the end (7 ended quiet), 4 wars were over
   within 3 turns (escalated), 4 walked to the last turn. In 5 of the 8 another army took up the
   walk from home 2-4 turns in, and the first went back to hunt.
2. **What the games showed.**
   - *The cause.* The walk tags its group with the plot it set out for
     (`traits::raid_set_out`, the group's mission AI), and `raid_wars::party` keeps the army
     the party by that tag once it has left home. Every mission pushed clears a group's mission
     AI (`Game::group_push_mission`), and the walk pushed a skip after setting the tag whenever
     the group had moves left after its step: the tag was gone, the next small army ready at
     home became the party, and the hunt took the first. Traced turn by turn on seed 11: at
     turn 63 the party, three turns out, hunts a barbarian stack six plots back while a
     one-squad army sets out from the capital. Of the other 7, one lost its turn when a unit of
     no army had become its group's head (seed 2, turn 64; the 2026-12-05 entry's "led by a
     hero of no army") and 2 found no plot at all on the turn after the declaration.
   - *Counted.* The skip cleared the tag in 10 of the 46 raid wars that ended in the 12 games
     (5 on the turn of the declaration, the others 3 to 9 turns in); 4 of the 10 ended quiet.
   - *At the forks* (each of the 10 saved a turn before, 12 turns, 3 rolls, the tag set again
     after the skip against not; every roll without it clears the tag on the base's turn): a
     party on the land in 15 of 30 without and 21 of 30 with (paired t 1.5); ended quiet 6 and
     3. Whole games, seeds 1-12: a party on the land in 26 of 49 and 27 of 55, quiet 12 and 14;
     7 of the 12 games are the base's; the sums at turns 100 and 200 are within 3.2% but
     research at turn 200 (-5.4%, t -1.0), no |t| over 1.4; captured by barbarians 50 -> 43;
     CPU median per-seed ratio 1.02.
   - *The party walking on at a refusal* (`raid_spot` finds no plot for a party on its way: it
     walked on toward its plot where this turn's part of the way passed the walk's danger test,
     else held, and stayed the party): the refusal comes in 4 of 49 raid wars. At their forks
     (3 rolls) no party stood on the land either way (0 of 12 and 0 of 12); it held on 23 of its
     33 turns, the same danger refusing the step.
3. **What it implies.**
   - **Kept: the tag is set again after the skip** (`traits::raid_set_out`, `raid_tag`), with a
     test (`raid_wars::tests::a_party_with_moves_left_after_its_step_keeps_its_tag`). A defect
     of the walk's own bookkeeping; ten firings do not show its size.
   - **Not kept: walking on at a refusal.** Four firings, nothing gained at them; the code is
     gone.
   - **Left.** The 4 parties that walk to the last turn of an 8-turn window from 7-9 turns
     away, and the declarations 9 turns out (10 of the 42, with a reach of 8: `reach::Flood`'s
     count): half of those sent 7-9 turns arrive, and 2026-12-06 found a shorter reach dropped
     arrivals. The head of no army (1 of 16).

## A Cottage priced for its growth; a look-ahead for idle workers (2026-12-14; both measured, not kept)

The item the workers entry left ("Worker jobs by what the citizens work", Next 1): turn-100
research 16% under the old worker weights, improvements 18% fewer. Base: master `10fa287`, seeds
1-12, six civilizations, Standard, Quick; sums are the six starting civilizations'; each build
under a throwaway switch on one binary (off replays the base), removed again with its code.

1. **Why it made sense.** The derived value reads an improvement over the horizon (20 turns at
   Quick): a Cottage is a Cottage and a Hamlet, never the Town it is built for, and a plot no
   citizen works within the horizon is worth nothing. Counted on the base (the worker trace,
   decision-turns): before turn 100, Cottage 184, Farm 754, Mine 984, nothing to build 1,066
   (17%); from turn 140 "nothing to build" is the largest entry (816, 1,559, 2,246 and 2,148 in
   the four 20-turn spans).
2. **What the games showed.**
   - *The look-ahead* (a worker with nothing to build reads the values over three horizons):
     the games are the base's to turn 40 on every seed and to turn 60 on 11 of 12. Turn 100
     research +2.4% (t 0.9). Later the games diverge without a direction: captured by
     barbarians 50 -> 64 (t 1.7), eliminations 14 -> 22 (t 1.7), turn-200 research -13%
     (t -0.8). The idle workers before turn 100 are not the horizon's cut: no citizen works
     another plot within 60 turns either (the caps). Not kept.
   - *The Cottage read for its growth*, two derivations. (a) The lead: begun a window later,
     every stage comes a window later, so the choice between now and later is worth the stages
     over the last window of the game: the Town, while the turn limit is far. (b) The window:
     which improvement a plot gets is read over the turns the improvement takes to grow and a
     horizon more, a Cottage at about 0.7 of its Town. Against the base:

     | | turn 100 research | techs | commerce | soldiers | turn 200 techs | production | population | captured by barbarians |
     |---|---|---|---|---|---|---|---|---|
     | (a) the lead | +24% (t 2.2) | +5.3% (t 3.3) | +15% (t 3.7) | -1.9% | +4.6% (t 1.7) | -20% (t -3.6; up on 0 of 12) | -12% (t -2.0) | 50 -> 57 |
     | (b) the window | +18% (t 1.8) | +7.0% (t 5.6) | +16% (t 5.5) | -6.6% (t -2.0) | +4.4% (t 2.5) | -14% (t -3.9; up on 1) | -6.5% (t -1.2) | 50 -> 67 (t 1.4) |

     With (b) the workers' decision-turns on seeds 1-4 go, base to new: Cottage 41 -> 217
     (turns 60-99) and 123 -> 739 (100-159); Farm 150 -> 73 and 548 -> 320; Mine 202 -> 178
     and 470 -> 381; Lumbermill 150 -> 71 and 202 -> 154; nothing to build 244 -> 73 and
     535 -> 838. In the value's own prices (a hammer 150, a commerce 80, a food 200), new less
     base a turn a civ-game: +112 at turn 60, +248 at 80, +358 at 100, +592 at 120, -80 at 140,
     -1,884 at 160, -1,422 at 180, -2,109 at 200. From turn 160 food is 7-12% lower, the
     population 6-10%, production 11-19%.
3. **What it implies.**
   - **The early dip is the Cottage's price: confirmed.** Either reading returns the turn-100
     research and more (+18% and +24% against the 16% lost), with the techs ahead to the end.
   - **Not kept.** The gain is spent by turn 140. The Cottages come off the Farms, the cities
     end a tenth smaller, and their hills go unworked: production -14% at turn 200 (up on 1 of
     12 seeds), soldiers -6.6% at turn 100, where the entry below finds the cities falling for
     want of force. The Farm's food is the flat weight (200 a food a turn, a judgment): it does
     not count the citizen the food feeds on a hill, so a Cottage priced for what it becomes
     outbids every Farm. The two belong together: the food by what its citizen works, then the
     Cottage by its growth. Until then the Cottage stays at its first stages.
   - The game ends at turns 206-248 by the Armageddon ending while the turn limit the value
     can read is 300: a growth read against the limit is too long from turn 150.

## Siege relief; the besiegers' force against what the owner has in reach, counted (2026-12-14; the relief job kept)

Started from a review of the architecture work (docs/AI_ARCHITECTURE.md) and the question it
left: do the AI's cities fall because its army is too weak or because it stands in the wrong
place. Base: master `b8487f8`, seeds 1-12, six civilizations, Standard, Quick, the games ended by
the Armageddon ending at turns 212-227.

1. **Why it made sense.**
   - *The sieges, counted* (`vital_signs.py` section 6, new: "Sieges of a civilization's city").
     The barbarians besieged a civilization's city 218 times in the 12 games (a run of battle
     days at most 5 turns apart) and took it in 70 (32%). A barbarian siege that takes its city
     lasts a median 5 turns, 47 of the 70 four or more; a civilization's takes it the day of its
     first battle (median 0; 83 of 106 sieges, 78%). Only 9 of the 70 cities had no soldier when
     the siege began: the scorecard's "undefended" (51 of 70) is read on the day of the fall,
     after the garrison was worn down.
   - *The allocator's alarm is silent through most of a siege.* Over the lost sieges' 913
     city-turns (from 2 turns before the first battle) the defence job recorded the city on 212:
     Layer 1's `lost` reads the next `forecast::HOLD_STRIKE_TURNS` (2) turns' battles, and a
     siege that grinds a garrison down over 5 to 12 turns is under its bar most days. On those
     212, nothing offered stood within its 2 turns on 134.
   - *A first estimate that did not hold.* Read against the attackers committed in the first
     day's battles, the owner's force somewhere reached a 30% share of the fight in 62 of the 70
     barbarian falls (27 of them within 5 plots), which read as placement. That denominator is
     wrong: a band commits a part of itself a day. Against the force of every besieger next to
     the city (the job's own record, below) the owner is outmatched at most sieges.
2. **What the games showed.** The job (`military_alloc::relieve`, `Job::RelieveSiege`): a city
   with a besieger next to it (the rules' `city_besiegers`) takes the stacks standing in it and
   the nearest groups offered (field stacks, gathering operations' groups, other cities' soldiers
   beyond their last) that stand in it within 5 turns, until its soldiers have twice the
   besiegers' force (`crusade_unit_force` on both sides). In the city the stacks attack out by
   the forecast of their plot's pool, as before. Measured with a throwaway switch `RELIEF` (one
   binary; off plays the base's games), removed again.
   - *The force, at the first turn* (the kept build, seeds 1-12; `vital_signs.py` section 6,
     "Cities with an enemy soldier next to them, by force", from the job's own record). Every
     run of turns with an enemy soldier next to a city, a battle fought or not; the reach is the
     owner's soldiers in the city and the groups offered within 5 turns over the force of the
     enemy next to it. The city's guards and walls are in neither side, nor is a neighbour's
     last soldier.

     | the enemy | runs | fell | the owner weaker in reach | of the falls | fell by reach: under 50% | 50-99% | 100-199% | 200% or more |
     |---|---|---|---|---|---|---|---|---|
     | barbarians | 597 | 52 (9%) | 228 (38%) | 35 of 52 (67%) | 27/152 (18%) | 8/76 (11%) | 13/128 (10%) | 4/241 (2%) |
     | civilizations | 278 | 56 (20%) | 144 (52%) | 47 of 56 (84%) | 40/111 (36%) | 7/33 (21%) | 4/41 (10%) | 5/93 (5%) |

     Two barbarian falls in three and five in six of the falls to a civilization are of a city
     whose owner had less force in reach than the enemy next to it. The fall table agrees from
     the other end: in 32 of the 50 barbarian captures the owner's soldiers everywhere outside
     the city were under the captor's force at it on the day. 17 of the 52 barbarian falls had
     the force in reach, with the job running: those are the ones left to handling. The
     besiegers' force grows with the game (the first build's record of 201 battle sieges: median
     900 before turn 80, 2,900 from turn 160; an Axeman at full health is 400) while the force
     in reach stays near 1,000; the 42 sieges of 4,000 or more took the city 44% of the time.
     (The fork table below is stratified by the first build's reach, which left the city's own
     single soldiers out: its bins are about one unit low.)
   - *At the forks* (each of the 212 base sieges saved 2 turns before its first battle and
     played 15 turns, 3 rolls on and off, paired; `ffh resume --reseed --summary`). The first
     build sent groups down to half the besiegers' force: where the reach was 50-99% the city
     was lost 19.2% off and 20.8% on (40 sieges), so the build kept sends nothing under 100%
     (`RELIEF_MIN_PCT`). With that build:

     | the owner's force in reach over the besiegers' | sieges | city lost within 15 turns, off | on | paired t |
     |---|---|---|---|---|
     | under 100% (nothing sent) | 130 | 23.8% | 26.7% | +1.7 |
     | 100-199% | 42 | 15.9% | 7.9% | -1.9 |
     | 200% or more | 29 | 8.0% | 5.7% | -1.4 |
     | 100% or more | 71 | 12.7% | 7.0% | -2.2 |
     | all | 212 | 20.9% | 20.8% | -0.1 |

     Where it acts the relieved city holds more often; over every siege the count is flat. The
     rise under 100% is not the job taking force from those cities: in roll 1 of those 130 forks
     the outcome differs in 12 (8 lost on and held off, 4 the reverse), and in the 8 the job had
     done nothing for the city and drawn 5 unit-turns from within 5 plots of it to another siege.
   - *Guardrail* (seeds 1-12, whole games, on against off): cities captured by the barbarians
     69 -> 50 (4 seeds more, 6 fewer; heavy-tailed, not a result), taken from them 72 -> 50, by
     civilizations 129 -> 131, eliminations 13 -> 14; turn 200 cities +4.3%, population +4.5%,
     military +1.1%; turn 100 military -5.1%, techs -2.6%. CPU: median per-seed ratio 0.968.
     The probes were not played. Seeds 13-24 (the base `b8487f8` against the kept build, with
     telemetry): captured by the barbarians 44 -> 56, by civilizations 78 -> 89. Over the 24
     seeds 114 -> 106 and 161 -> 152: flat, as the forks said.
3. **What it implies.**
   - **Kept.** The job does what it is meant to where it fires (12.7% -> 7.0% of the besieged
     cities lost, 71 sieges), costs no CPU, and breaks nothing broad. It does not lower the
     count over all sieges: two falls in three are of a city whose owner does not have the
     force in reach.
   - **The barbarian falls are a question of force, not of placement.** What decides them is
     how many soldiers a city and its neighbours hold against bands that grow with the turn
     (docs/BARBARIANS.md: `barbarian_band_size`, 3 to 5, and several bands converge late), while
     the garrison quota (`units::garrison_quota`, `production::decide` steps 1 and 4) counts the
     guards and adds soldiers under a threat in sight. Next: count the quota against the
     band the rules send at that turn (a forecast of "a band of today's size attacks this city
     as it stands", on the rules' code as `oracle::lost_with_building` is), then the defenders
     it asks for in the cities a band can reach.
   - **Against civilizations the falls are force too, and the gap opens in the last 20 turns.**
     63 cities fell to a civilization on the kept build, 49 of them to one that outclassed the
     owner (power under 60% of the captor's). Counted on the first capture between each pair
     with a snapshot every 10 turns (`vital_signs.py --at 10,20,...`; 39 pairs, 32 with both on
     the map 20 turns before; the war was declared at a median turn 160, the city taken a
     median 6 turns later; the owner had declared it in 5):

     | the checkpoint before the declaration, and earlier | loser's power over the captor's | soldiers | production | cities | loser's power over the median civilization's | the captor's |
     |---|---|---|---|---|---|---|
     | 40 turns before | 0.98 | 0.83 | 0.66 | 0.75 | 1.07 | 1.01 |
     | 20 turns before | 0.79 | 0.78 | 0.72 | 0.67 | 1.01 | 1.20 |
     | at it | 0.54 | 0.55 | 0.64 | 0.67 | 0.77 | 1.26 |

     Forty turns before the war the loser matches its conqueror in power on two thirds of its
     production. Over the last 20 turns the captor goes from a median 16.5 soldiers to 24, the
     median civilization from 14.75 to 17.5, the loser from 13 to 13. Both order soldiers alike
     in those turns (the one writer's `order_write` pushes: 469 of the losers' 863 orders, 445
     of the captors' 846). The losers split in two:
     - *Bled by the barbarians first* (10 of 32; 10 or more units lost to them in the window, a
       median 29): equal economies (production 0.90 of the captor's, cities 0.96) and power 1.09
       of it 40 turns before; their soldiers halve (a median 19 to 10) while the captor's go
       18.5 to 22, and the war finds them at 0.50 of its power and 0.47 of the median
       civilization's. 237 of the 286 units were lost defending a city. The barbarian sieges
       are upstream of a third of the conquests: the garrison against the band is the same
       work for both.
     - *The smaller economy* (22 of 32; under 10 units lost to barbarians, 16 of them none):
       production a median 0.51 of the captor's, cities 0.61, soldiers a city 3.2 against 3.9.
       They hold 0.90 of the median civilization's power at the declaration and their soldiers
       grow (11 to 13.5); the captor is the large one (1.23 of the median) and arms for its war
       (16.5 to 24). 11 of the 22 are under 60% of its power at the declaration. A larger
       neighbour taking a smaller one's city is the rules working; what the AI could add is
       arming on the neighbour's build-up, on half its production. Not built.
   - **Found.**
     - A share of strength read on the attackers of one day understates a band: read the
       besiegers standing next to the city.
     - `near` in `city_fell` (within 5 plots) includes the garrisons of neighbouring cities.
     - The raid walk's gain (2026-12-05: the party on the land in 55% of raid wars, 25% quiet)
       is not in these games: 25 of 67 (37%), 28 quiet (42%). Traced: "The raiding party's
       tag".
     - Government adoptions: City States 113 and Aristocracy 49 of 163; Republic 0 (26 of 115
       on 2026-12-05, in games that ran to turn 300).
     - 10 of the 12 games ended in the demonic victory.

## The price of the gold an AI gives (2026-12-10; the owner's decision, kept)

**Why.** `trade::max_gold_trade` (C++ `AI_maxGoldTrade`) was a hack: the AI priced gold in a deal
at a flat percentage of the amount (`gold_trade_value_percent`), so the last coin of its treasury
cost it what the first did, and a cap (population x turns known x the leader's percentage, less
what it had already given that rival, less 12 turns of its deficit) patched that. The cap bound
only the deals the AI built (a peace tribute, a war bribe, a resource bought with gold);
`diplomacy::judge_offer`, which judges a human's proposal, took the flat price with no cap, so a
human could buy an AI's whole treasury, its reserve included, at the price of its spare gold.

**The rule** (docs/AI.md, "Resources and gold"; ffh-ai only, no saved state). The treasury above
the floor (`ext::gold_floor`) splits into a need band, `trade::gold_need` = max(30 + 5 a city +
deficit x horizon, gold target - floor), and spare gold above it. Spare gold costs the giver the
flat percentage; a coin of the band costs more the deeper it lies, linearly up to
`GOLD_LAST_COIN_X` = 4 times at the floor (`trade::gold_give_cost`); gold below the floor is not
for sale ("gold they keep"). `trade::give_val` counts the gold the AI gives at the larger of its
worth to the receiver and its cost to the giver, in all four branches of `judge_offer` that value
what it gives (a demand, a peace, a war bribe, any other deal) and in `item_value` (the trade
screen, which now shows the value of the amount on the table with its make-up). The cap is gone;
the AI's own deals pay what that price affords (`trade::gold_affordable`): a tribute the gold
worth the gap to the winner or the gold that costs the loser the gap (a human loser is asked
for the gap, at most the gold it has), a bribe likewise, and a
resource bought with gold only when that gold costs the buyer no more than the resource is worth
to it. Gold per turn is unchanged (a flow priced by `gold_deal_percent`, which rises with the
deficit). The trade screen keeps the legal maximum (the whole treasury); what an AI gives is its
answer.

**Measured at the firings** (the dev set of `perf_ab.py`, D1-D4, 8/12/6/10 civs, 300-400 turns;
all eight games ended by victory at turns 227-232; base 17345930 with the same `gold_give`
telemetry added at the cap, against this change; each payment the AI builds is a `gold_give`
decision, `_full` when it pays what the deal asks, `_cut` when less, `_none` when nothing):

| | base (cap) | new (price) |
|---|---|---|
| peace tributes built: full / cut / none | 13 / 134 / 28 | 6 / 167 / 21 |
| resource buys built: full / cut / none | 82 / 304 / 105 | 71 / 0 / 495 |
| war bribes built: full / cut / none | 3 / 434 / 63 | 1 / 511 / 30 |
| gold in built bribes (cut) | 24,090 (55 a firing) | 37,880 (74 a firing) |
| deals made: peace with gold | 9 (449 gold) | 12 (936 gold) |
| deals made: resource bought with gold | 7 (630 gold) | 13 (1,270 gold) |
| deals made: war bribe | 0 | 1 (230 gold) |
| deals made: gold gifts and demands | 41 (1,786 gold) | 41 (1,736 gold) |
| AI treasuries at 0 with a negative rate (10-turn snapshots) | 7 of 1,220 | 6 of 1,238 |

The cap cut almost every bribe and tribute the AI built, and 304 resource offers, which went out
short of the seller's price and were refused. Under the price the bribes and tributes are still
mostly cut (a bribe's price is usually more than its spare gold buys), but less deeply; a
resource offer is now made at the seller's price or not at all (495 not made), and twice as many
were bought. Treasuries are no more often broke. No surprise to debug: the gold moved by deals is
small against the treasuries (a few thousand gold over eight games). Kept on the owner's decision.

## Spells without micromanagement (2026-12-08; rules change, AI kept reasonable)

Rules change (docs/PORTING.md, "Spells without micromanagement"); not gated on AI performance and
not measured. The AI follows mechanically: `magic::haste_march` and its two calls in `campaign.rs`
are gone (Haste is an aura its stacks get at the turn's start); `spell_worth` is 0 for a Wonder-only
spell (Enchanted Blade, Rust, ...: no caster casts it); the Summoner's 3/2 on a temporary summon
(`traits::summon_turns`, `ext::SUMMON_FACTOR`) is gone, its summons counted twice instead through
`Game::unit_summon_count` (`summon_value`, `planned_soften`). Squads keep a caster's summons' places
through the rules (`Game::unit_squad_place_cost`), so the AI's armies leave them room without a
decision of their own. Not done: the AI's attack odds still count no summon (docs/ENGAGEMENTS.md).

Bound summons (same day; docs/ENGAGEMENTS.md, "Summons"): the AI binds nothing, so each caster uses
its strongest summon (the rules' default), as before; a summon that falls is absent from that
caster's battles until its owner's next turn, which `unit_battle_summons` already reports to the
AI's estimates. No AI decision was added.

## War and peace churn, counted; the march on (2026-12-07; Phase 2; kept on judgment)

docs/AI.md, Diplomacy, "The march on". The wars between civilizations that end in peace with no
city changing hands, counted and sorted, and the largest failure among them measured with a fix.
The fix is kept on judgment: at its firings and over whole games it showed no measurable gain
(point 3). A second review round extended it to the enemy's peace offer (point 2, "The hold on
the enemy's offer"), measured on the rebased lineage.

Setup: seeds 1-12, 300 turns, Quick, Standard, six civs, base `84c1fba4`. The wars were read from
telemetry with a throwaway instrument on a scratch branch (checksums unchanged). It records:
- each war's cause and each peace's cause;
- per war and turn, the declarer's operation and the distance of its army.

A war is one pair of teams, from the declaration to the peace or turn 300.

1. **Why it made sense.**
   - *The wars.* There were 289 wars between civilizations. By how they began:

     | how it began | wars | a city changed hands | peace, no city | open at turn 300 | a side died |
     |---|---|---|---|---|---|
     | the planner, war of expansion | 77 | 36 | 34 | 6 | 1 |
     | the planner, dogpile | 37 | 14 | 21 | 1 | 1 |
     | a vassal or master joins its partner's war | 65 | 7 | 32 | 14 | 12 |
     | declared on the target's vassal or master too | 43 | 7 | 21 | 12 | 3 |
     | inherited by a vassal agreement | 19 | 2 | 8 | 5 | 4 |
     | a raid war escalated | 18 | 5 | 13 | 0 | 0 |
     | other (deals, a pact, a hired war) | 30 | 5 | 15 | 2 | 8 |

     - The joined wars end mostly with their partner's peace (29 of the 32 that ended in peace
       with no city). They cost little: the side that joined lost 17 units, the other 27.
     - The planner's wars (114) are the wars this AI chose:
       - 50 took or lost a city. The declarer took 76 cities, the target 4.
       - 55 ended in peace with no city, after 11 turns at the median. The declarer lost 173
         units and killed 217, and took 1,485 gold in tribute.
       - 7 were open at turn 300; in 2 a side died.
   - *The planner's wars by what the declarer's army did.* "At their city" means 3 or more of
     its units within 2 plots of one of the target's cities.

     | kind | wars | units lost, declarer / target | tribute to the declarer | how they ended |
     |---|---|---|---|---|
     | 1. the army never at their city | 31 | 78 / 63 | 620 | the declarer's cash-out 11, quiet war 8, a vassal agreement 5, open 4, a partner's peace 2, the declarer's peace 1 |
     | 2. at their city, no attack on it | 26 | 125 / 139 | 725 | the declarer's cash-out 10, a vassal agreement 6, the target's cash-out 3, open 3, a partner's peace 2, the target died 1, the declarer's peace 1 |
     | 3. attacked a city, took none | 7 | 34 / 74 | 140 | a vassal agreement 3, other 4 |
     | 4. took a city | 48 | 387 / 882 | 430 | a vassal agreement 17, the target died 15, the declarer's cash-out 8, other 8 |
     | 4b. lost a city | 2 | 37 / 9 | -170 | |

     Kinds 1 and 2 are the counted failure: 57 of the 114 wars. In them the declarer lost 203
     units and killed 202. Their largest ending is the declarer's own cash-out (21): the winner
     sold, after ten turns, a war it was winning, before its army reached or attacked a city.
   - *The cash-outs.* Over every path, 51 accepted cash-outs ended wars (20 more ended raid
     wars):
     - by the army's record: 20 never at their city, 20 at their city with no attack, 8 after
       taking a city, 2 after an attack, 1 after losing one;
     - 30 of them for nothing: the deal carried only the peace treaty (21 carried gold). First
       written as 26.
   - *Kind 1's cause is the declaration.* A war is declared once the army is staged within 3
     plots of our city nearest the target's cities (or after 40 turns of waiting: 9 of kind 1's
     31, 6 of the 48 that took a city). The war of expansion reaches a target up to 16 plots from
     that city.
     - At the median, kind 1's operation targeted a city 14.5 plots from our nearest city, and
       its army stood 12.5 plots from it at the declaration. In the wars that took a city, both
       were 6.0.
     - In kind 1, 19 armies never came within 2 plots of the target, 11 had no path to it at
       some point, and 7 overseas wars had no operation.
     - Every war that took a city had its army within 2 plots of one by its tenth turn (48 of
       48), the turn the cash-out may begin.
     - Wars that took a city, by the army's distance from the target at the declaration:

       | plots | 0-3 | 4-6 | 7-9 | 10-14 | 15+ | no army |
       |---|---|---|---|---|---|---|
       | took a city | 25 of 47 | 16 of 26 | 3 of 13 | 2 of 15 | 2 of 5 | 0 of 8 |

     - The same, by the planner's reach (our nearest city to theirs):

       | reach | 0-6 | 7-11 | 12-16 | overseas |
       |---|---|---|---|---|
       | took a city | 37 of 67 | 7 of 16 | 4 of 22 | 0 of 9 |

   - The fix measured here takes the ending: no cash-out while the operation is under way. It
     is the operation's own test that "Wars: no peace sold before the war is decided" below
     (2026-10-21) asked for in place of a turn count. The cause at the declaration is left open
     (point 3).
2. **What the games showed.**
   - *The rule* (`campaign::under_way`, read by `diplomacy::manage`). It applies to a winner
     that would offer the cash-out, after more than 10 and at most 30 turns of war
     (`MARCH_ON_TURNS`). The winner does not offer it while its operation against that enemy is
     under way:
     - the campaign's target (`choose_target`) is a city of theirs, and feasible;
     - the stacks committed to it (`MISSIONAI_ASSAULT`) hold the force it needs;
     - the nearest of them reaches the ring 2 plots from it within 12 turns (`MARCH_TURNS`, the
       flood of `approach`).

     Telemetry `peace` / `march_on`. It was measured behind a switch, since removed. It is read
     only where the peace could be offered: after the deal's own check (`can_talk` and the peace
     treaty tradeable both ways; a vassal makes no peace of its own), so a turn where no peace
     could be made is not counted as a firing.
   - *At its firings.* 30 of the 51 accepted cash-outs had stacks committed against the enemy.
     - I forked each on the turn of the cash-out: saved at the turn before, 30 turns, 4 rolls a
       side, the rule on against off (`tools/ai-branch.sh`).
     - The rule fired at 11. By the army's record, 7 were at their city with no attack, 3 never
       there, and 1 after a city taken. By how the war began: 4 wars of expansion, 2 dogpiles, 4
       escalated raid wars, 1 other.
     - The other 19 were not under way: the target not theirs or infeasible, the committed force
       under the need, or the ring beyond 12 turns (not broken down).
     - A twelfth firing was counted at first (seed 5, turn 141): the one-turn check matched a
       trace line of a stack that "marches on with its wounded", not the rule. The table is from
       the 11 forks played again with the final build (the switch removed) against the base.

     | per firing, over 30 turns | on | off | difference (t over the 11 firings) |
     |---|---|---|---|
     | the winner's cities | +1.20 | +0.95 | +0.25 (1.3) |
     | rolls in which the winner gained a city | 30 of 44 | 25 of 44 | |
     | the enemy's cities | -0.16 | +0.20 | -0.36 (-1.8) |
     | the enemy's army (units) | +6.7 | +9.1 | -2.4 (-1.6) |
     | the enemy's power | +60 | +73 | -13 (-2.0) |
     | the winner's army (units) | +8.7 | +8.6 | +0.1 (0.1) |
     | the winner's power | +45 | +51 | -6 (-0.6) |
     | the winner's gold | +66 | +58 | +8 (0.4) |
     | the winner's research | +76 | +74 | +1.7 (0.1) |
     | the winner's wars at the end | 0.45 | 0.91 | -0.45 (-1.1) |

     - The winner's cities rose at 6 firings (by 0.25-1.25 a firing), held at 1 and fell at 4
       (by 0.25-0.75). The enemy's fell at 6, held at 2 and rose at 3.
     - The war held is paid for: the army, gold and research are flat.
     - Off, the winner is at more wars 30 turns later (0.91 against 0.45): the war it sold is
       not its last.
     - **By where the army stood** (the eta in each fork's one-turn check). At 6 firings the
       lead stack already stood at the ring (an eta of 0); at 5 it was 2-6 turns out.

       | per firing, over 30 turns | eta 0 (6 firings) | eta 2-6 (5 firings) |
       |---|---|---|
       | the winner's cities, on - off (t) | +0.50 (1.9) | -0.05 (-0.2) |
       | rolls in which the winner gained a city, on / off | 16 / 10 of 24 | 14 / 15 of 20 |
       | the enemy's power, on - off (t) | -18 (-3.5) | -8 (-0.5) |
       | rolls in which the enemy lost a city, on / off | 6 / 10 of 24 | 8 / 4 of 20 |
       | the enemy's cities, on - off (t) | -0.33 (-1.1) | -0.40 (-1.5) |

       The split is undecided. The winner's count of cities (every city it holds, founded or
       taken from anyone, `branch.rs`) puts the gain at the ring. The enemy's, the side the war
       is held against, reads the other way: at the ring it lost a city in fewer rolls with the
       rule than without, and while marching in twice as many. With 5-6 firings a side, neither
       reading is a mechanism; counting the winner's captures from that enemy at the same forks
       would be (second review round, not done). The rule is not limited to either case.
   - *What the rule overrides at the ring.* It is read before the cash-out's at-gates test
     (`fight_on`, docs/AI.md "Peace by the forces at the front": the tribute against what the
     army at their gates is worth), and `under_way` answers an eta of 0 whenever the lead stack
     is within 2 plots of the target. So with the committed force at the ring the rule decides
     in place of that test, for up to 30 turns of war, and never weighs the tribute. At 4 of the
     6 eta-0 forks the base had sold the war for nothing; with a tribute of 0, `fight_on` lets a
     sale through only when the forces at the front show no edge. The two estimators disagree
     there. Read with a throwaway instrument on the rebased lineage (the march on on
     `e93cb0c9`, seeds 1-24, 143 firings in 35 wars, checksums unchanged):
     - at 90 of the 143 firings the at-gates test would have held the war anyway (67 at the
       ring, 23 marching); the rule changed the decision at 53: 35 at the ring, 18 marching;
     - at 12 of the 35 at the ring, the tribute paid for the edge the front showed;
     - at the other 23 the front showed no edge. At 16 of them 1-4 of our units stood within 2
       plots of their city: the lead stack at the ring, the rest of the committed force still on
       its way, which `under_way` counts and the front does not. At the other 7 their army stood
       at our cities in like numbers (8-10 of theirs against 9-12 of ours).
     - The enemy's army at our cities, which the front weighs, is left out of the march on
       (their army was at our cities at 16 of the 53 changed decisions). The rule acts only for
       a winner (peace worth more to the enemy, a value that weighs their front against ours),
       yields once the war is being lost (`want_peace`, by war success), and ends at 30 turns.
       That is the reason it is left out; whether holding is right where their army stands at
       our cities in like numbers (7 of the 35 at the ring) was not measured on its own.
   - *The war count, the same seeds with the rule* (instrumented; 6 of the 12 games identical,
     the checksums those of the uninstrumented games):
     - It fired in 21 wars (a winner and an enemy), on 82 player-turns. In 11 of them it fired
       on 1-2 turns only; at 60 of the 82 the army was already at the ring (an eta of 0).
     - Its firings did not always hold the war. In 6 of the 24 wars with firings where neither
       side was a vassal, the enemy's own peace offer, taken by the winner, ended the war within
       a turn of a firing (4 of them white peaces; in 1 the enemy had become the winner and was
       paid): the rule read only the winner's own offer. Some of the wars that fired on 1-2
       turns only are these, and they are the reason for the hold on the enemy's offer below.
     - First counted as 35 wars and 104 player-turns, with the rule read before the deal's
       check. 22 of those turns (in 15 wars, 14 of them wholly) offered no peace: the winner
       was a vassal at 15, the enemy at 5, and the check failed otherwise at 2. Read after the
       check, the 12 games are the same (checksums equal).
     - Wars between civilizations: 289 -> 259. The planner's: 114 -> 119, of which:
       - a city changed hands in 50 -> 55 (the declarer took 76 -> 80, the target 4 -> 9);
       - peace with no city in 55 -> 54; open at turn 300 in 7 -> 6;
       - the median length was 11 -> 12 turns, a war that ended in a side's death ending
         there (11.5 -> 14 when such a war is counted to turn 300, as first written); for the
         wars that ended in peace with no city, 11 -> 12.
     - By kind: never at their city 31 -> 33, at their city with no attack 26 -> 26, attacked
       7 -> 5, took a city 48 -> 53.
     - The declarer's cash-out still ended 22 of kinds 1 and 2 (21 before): the counted failure
       did not move. The rule holds a war up to 30 turns of war, mostly with the committed force
       already at the ring (60 of 82 firings at an eta of 0). A war is sold as before once the
       stacks committed to the target fall under the force it needs, when its army never set
       out, or past 30 turns.
     - Accepted cash-outs that ended wars: 51 -> 42 (20 -> 20 ended raid wars); those for
       nothing (the deal only the treaty) 30 -> 19.
   - *Guardrail* (`tools/agents/ab.sh`, seeds 1-24, 300 turns, against `84c1fba4`). 12 of the 24
     games are identical.
     - Cities captured from civilizations: 373 -> 363. By the barbarians: 112 -> 127. From
       them: 132 -> 143.
     - Wars declared: 541 -> 505. Peace treaties: 472 -> 450. Raid wars: 155 -> 115.
       Eliminations: 51 -> 53.
     - At turn 300: cities 5.4 -> 5.5, population 37.9 -> 38.5, techs 51.4 -> 51.2, military
       37.6 -> 38.4, research 302 -> 323. At turn 200, research 148.8 -> 136.0.
   - *Probes* (seeds 1-12, the probe in slot 0). They do not settle either way: 12 games, most
     of them diverged in the Horde's.
     - The Rush (Hippus) held 88 -> 93 cities at turn 300: more in 2 games, fewer in none, 8
       games identical. Cities captured from civilizations in its games: 244 -> 240.
       Eliminations: 43 -> 47.
     - The Horde (Doviello) held 63 -> 81: more in 5 games, fewer in 1, 4 identical. Captures:
       189 -> 202. Eliminations: 26 -> 34.
     - A probe that gains reads as the standard AI faring worse against it (docs/PROBES.md).
       But the Horde makes peace as the standard AI does (`probes.rs`, `peace_stance`), so the
       rule fires for the probe itself: in seed 3, played again with the rebased build, the
       Horde fired it on 4 turns (81-84, eta 4 -> 1). Its gain cannot be told apart from its
       own march on; neither probe is read as a verdict.
   - *Cost.* Each seed was played with the base and the change back to back in one CPU slot.
     - Game CPU was 0.978 of the base (the median of the per-seed ratios); 734 s -> 711 s in all.
     - The median game took 87 -> 92 ms a turn (the budget is 100).
     - The slowest turn: 863 -> 824 ms in the median game; 3.48 s -> 4.86 s at the worst
       (seed 13, a game that diverged).
     - Slowest turns are host noise at this load. Seed 16, an identical game, went 2.03 s
       -> 3.65 s; seed 24, identical too, 3.48 s -> 2.09 s.
     - The read runs only on a winner's cash-out turns: one `choose_target` and one 12-turn
       flood.
   - *The hold on the enemy's offer* (second review round). Measured on "the rebased lineage":
     base `3d8c827c`, the march on and its first fix rebased onto `e93cb0c9` (before the guards
     rules change, onto which the branch was rebased afterwards). Other streams' changes
     between `84c1fba4` and `e93cb0c9` make these different games; on them every game ends in a
     victory around turn 233.
     - Why: the march on stopped only the winner's own offer, and `judge_offer` still took the
       enemy's. Instrumented, seeds 1-24 (checksums unchanged): of the 35 wars with firings, 8
       ended within a turn of a firing by the enemy's accepted peace (5 of 16 on seeds 1-12, 4
       of those white peaces). At 3 of the 8 the operation was still under way at the offer
       and the receiver still the winner. At 3 `under_way` no longer held when the offer came
       (the stacks had moved or fallen under the force). At 2 the enemy had become the winner
       and cashed out itself.
     - The rule (`diplomacy::marches_on`, in `judge_offer`'s peace branch): a winner (peace
       worth more to the enemy, `end_war_val_seen`) that does not want peace, in a war that is
       not quiet and at most 30 turns old, refuses a peace, bare or paid, while its operation
       against them is under way. It is read only where the peace would be taken. Telemetry
       `peace` / `march_on_refused`. The refusal reuses the probes' reason text ("war continues
       while a city of yours can be taken"), so it adds no player-visible text.
     - Over the 24 instrumented games it would have refused 6 accepted peaces: 3 in those 8
       wars, 2 on the tenth turn of war (before a winner may cash out, so before its own march
       on could fire), and 1 other.
     - At those 6 firings (forked at the offer: the march on alone against the hold, 30 turns,
       4 rolls a side):

       | per firing, over 30 turns | on - off (t over the 6 firings) |
       |---|---|
       | the winner's cities | +0.04 (0.1) |
       | rolls in which the winner gained a city | 11 against 7, of 24 |
       | the enemy's cities | -0.54 (-2.0) |
       | the enemy's army (units) | -4.1 (-2.4) |
       | the enemy's power | -43 (-2.0) |
       | the winner's army (units) | -2.0 (-0.6) |
       | the winner's gold | -35 (-1.1) |
       | the winner's research | -21 (-0.8) |

     - The same 12 seeds with the hold, telemetry on: it fired on 6 player-turns in 3 games, the
       3 games that changed. Wars with firings that the enemy's peace ended within a turn: 5 ->
       4. Wars between civilizations 202 -> 202; a city changed hands in 59 -> 56; peace with
       no city in 77 -> 79.
     - Guardrail (seeds 1-24, the march on alone against the hold, each seed's two games back
       to back in one CPU slot): 19 of 24 games identical. Cities captured from civilizations
       276 -> 280; wars declared 406 -> 394; peace treaties 294 -> 278; eliminations 30 -> 29.
       At turn 200: cities 4.6 -> 4.5, techs 31.4 -> 31.1, research 119 -> 115.
     - Probes (seeds 1-12, against the march on alone): no verdict, as above. The Rush: 10 games
       identical, its cities at turn 200 63 -> 63, captures 216 -> 217, eliminations 42 -> 42.
       The Horde: 9 identical, its cities 63 -> 65 (more in 1 game, fewer in 1), captures
       159 -> 155, eliminations 19 -> 18.
     - Cost: game CPU 0.971 of the base (the median of the per-seed ratios). The median game
       took 58.6 -> 56.6 ms of CPU a turn; the slowest turn 245 -> 224 ms in the median game,
       447 -> 551 ms at the worst. The read runs only when a peace offer would be accepted.
     - Kept on judgment: the same hold from either side of the offer. At its 6 firings it shows
       no gain for the winner (+0.04 cities) and an enemy that is weaker 30 turns on, at a
       little of the winner's gold; nothing is far off the base.
3. **What it implies.**
   - **The march on, kept on judgment** (docs/AI.md, "How AI changes are checked"). The numbers
     do not show a measurable gain:
     - at its 11 firings the winner's cities rose 0.25 (t 1.3); the enemy's cities (-0.36,
       t -1.8) and power (-13, t -2.0) are two of about 16 values compared over 11 firings;
     - split by where the army stood the readings disagree: the winner's cities put the gain at
       the 6 firings at the ring (+0.50, t 1.9; marching -0.05), the enemy's losses put it at the
       5 where it marched (a city lost in 8 / 4 of 20 rolls; at the ring 6 / 10 of 24);
     - over whole games the counted failure did not move: the declarer's cash-out ended 22 of
       kinds 1 and 2, 21 before (the planner's wars that took a city 50 -> 55, peace with no
       city 55 -> 54).

     It is kept because a winner should not sell a war that its committed force is about to
     fight, the operation's own test is the one the 2026-10-21 entry asked for in place of a
     turn count, and the war held costs no more (army, gold and research flat at the firings).
     Past 30 turns of war the cash-out goes ahead as before. It does not weigh the tribute
     against the city the operation will take; the at-gates test does, and the march on
     pre-empts it at the ring.
   - **Kind 1's cause is open: the declaration with the army far from its target.** Of the
     planner's 31 wars where the army never reached their city, the rule fired at 1 (and at 2
     escalated raid wars like them). Most of the others were not under way: infeasible, without
     a path, or not committed. Two candidates, each to be judged at its firings by forks at the
     declaration:
     - declare only with the army within about 6 plots of the operation's target, marching to
       the border before the war;
     - a shorter land reach for the war of expansion. At 12-16 plots it took a city in 4 of 22
       wars, and overseas in 0 of 9.
   - **Kind 2: the army at their city that does not attack** (26 of the planner's wars; 7 of the
     11 firings were wars like them). The rule keeps those wars open; whether the army then
     attacks is the strike's question (Phase 1c, "The go-on gate and the strike's 60-89%").
   - **The cash-out for nothing** (30 of 51; 19 of 42 with the rule): a winner ending a war for
     a white peace when the loser cannot pay. Whether it should is open.
   - **Wars the enemy's peace still ends right after a firing.** With the hold on the enemy's
     offer, 5 of the 8 such wars on the rebased seeds 1-24 remain: at 3 the operation was no
     longer under way when the offer came, at 2 the enemy had become the winner (by
     `end_war_val_seen`, which swings with the forces at the front) and cashed out itself.
   - **After the second review round (unmeasured, merged on judgment).** The hold in the bare
     peace branch now refuses with a margin of 0, so `prices::give_price` answers "they will not
     end that war" instead of quoting a tribute the paid branch would refuse; a third party can no
     longer buy, through `TRADE_PEACE`, the peace the winner refuses its enemy. It can change the
     rare game in which a civilization brokers that peace; no test pins the case yet. The
     review's other ask, counting the winner's captures from that enemy at the eta-split forks,
     is open.
     Neither is a missing check; both follow the estimators' disagreement at the ring (point 2,
     "What the rule overrides at the ring").
   - **The enemy's army at our cities** is left out of the march on; whether holding is right
     where it stands there in like numbers (7 of the 35 decisions changed at the ring on the
     rebased seeds 1-24) is open.
   - **A master's peace while the army marches on its vassal's city.** Peace with a master ends
     the war with its vassals too (`team_make_peace`), but the rule reads a target of the
     enemy's own team only, so that cash-out goes ahead. With the rule on seeds 1-12, 2 of the 42
     accepted cash-outs that ended wars were such: one pair of teams in seed 3, the vassal the
     Court of Mammon, its city the campaign's target (first written as 2 of 62, which counted
     the 20 that ended raid wars). Left open for its count: reading the enemy's vassals' cities
     as theirs would change these few.
   - **The joined wars** (a vassal or master joining its partner's war, 65 of the 289) end with
     their partner's peace and cost little; nothing to fix there.

## Civics one option at a time (2026-12-07; Phase 4b, civics; Labor, Economy, Cultural Values and Government derived, kept on judgment; Membership left on its weight)

docs/AI_ARCHITECTURE.md, Phase 4b, civics; the next step the entry "Civics by what they do"
(below) proposed. Setup: seeds 1-12 for counts and firings, seeds 1-24 for the guardrails (Quick,
Standard, 6 civs, 300 turns, telemetry off), base `8eabc88c`; a throwaway build asked every civics
review both ways (`CIVPROBE` lines: the old value and the derived one, per term) and could put
one option or all of them on the derived values. `empire::civic_value` now derives the civics of
four options from the rules (`derived_value`, `city_value`, `specialist_value`; the scales as
yesterday: civic points are building points over 10); the Membership civics, Nationhood and
Crusade keep the old value (`old_value`). Each option is its own commit. The options were
measured on base `8eabc88c`, before the Armageddon ending reached the branch; since then every
game of seeds 1-24 ends by it (the mortal victory) at turns 206-248, with or without this change.
The final state (the four commits rebased onto `e93cb0c9`) was guardrailed again against that
base on seeds 1-24, at turn 200 and the last turn ("All four, on the new base", below).

1. **Why it made sense.** The XML weight decided 1,719 of the base's 2,961 reviews, and it was
   most of what each civic was worth: Religion a median 841 old against 2 derived, Caste System
   2,204 against 75, Guilds 5,850 against -20, Guardian of Nature 9,565 against -85, Scholarship
   2,444 against 198. Yesterday all at once lost the whole game; the questions first:
   - **Is the hand-run path the defect?** No. Derived, every city governed whatever the
     government (`governor::wants_governors` forced on) against the rules' hand-run cities under
     Despotism and God King, seeds 1-12: turn 200 cities -11% (t -2.7), population -14% (t -1.8),
     techs -19% (t -2.0); turn 300 population -25% (t -2.6), research -38% (t -2.5). On the base
     civics, every city governed from turn 1 against the base: turn 200 population -13% (t -2.9),
     research -23% (t -1.6), buildings -15% (t -2.0); turn 300 population +6% (t 1.1), commerce
     +28% (t 3.2). The hand-run AI does better early than the governors, so the harm yesterday was
     the governments held (Despotism and God King against City States' -80% distance maintenance),
     not who ran the cities. Government keeps its XML weight (`derived_value`: an option with a
     governed civic), the derived terms in place of the hand constants.
   - **Is food at a happy cap priced wrong for a civic held many turns?** Yes, twice. A plot's
     yield stops at 0 (`plot_calculate_yield`), and Agrarianism's -1 hammer on a farm without
     hammers was charged anyway (its production a median -60, -30 clamped: `plot_change`). And the
     derived food (`valuation::civic_food`: the growth within the horizon) is 0 at a cap, where
     the citizen governor trades a food for about a hammer: a civic's food is now worth at least a
     hammer a food (`civic_food_value`; Agrarianism's derived value a median -30 -> 21). A longer
     horizon for a civic held (three times the building one) changed few outcomes (Cultural Values
     863 -> 847 changed reviews, Economy 594 -> 578, Labor 146 -> 154): not taken.
   - Churn: revolutions a civ-game 3.5 in the base; 3.4-3.6 with any one option derived.
   Changed reviews per option (seeds 1-12, all four derived): Cultural Values 861 in 120
   civ-games, Economy 715 in 121, Labor 274 in 81, Government 63 in 24, Membership 0. The order
   below is the task's (Labor, Economy, Cultural Values, Government); each option was measured
   against the base on its own.
2. **At the firings and in the whole game.** Firings: save/resume forks the turn before the first
   changed choice of a civ-game, 30 turns on, the option derived for that civ against the old
   values; on minus off per fork.
   - **Labor** (Caste System 300 a city and Guilds 500 dropped; Slavery's and Arete's weight kept
     for their hurrying, not priced). Changes: Apprenticeship -> Military State 80, Caste System ->
     Military State 35, Caste System -> Apprenticeship 27, Apprenticeship kept over Tribalism 24.
     40 forks, all reproduced; over 10 turns production +1.6 a turn (t 2.1), food +1.2 (t 2.9),
     happy margin +2.1 (t 4.6), culture -5.3 (t -4.9), commerce -16 (t -2.5); over 30 turns
     population +0.7 (t 1.5), buildings +2.0 (t 1.6), gold +35 (t 1.7), culture -4.8 (t -2.9), techs
     -0.1 (t -0.5). Guardrail flat: turn 300 techs -4.1% (t -1.1), population -0.9% (t -0.3),
     commerce -4.5% (t -0.5); civs eliminated 2.12 -> 2.42 (t 0.9), cities captured +10% (t 1.6).
     Per seed: population at turn 200 up in 12 of 24 seeds (median ratio 0.98; seed 18 0.79, seed
     2 1.30); techs at turn 300 down in 15 of 23 (median 0.96; seed 12 0.68, seed 14 1.39).
   - **Economy** (Agrarianism 300 a city, Guardian of Nature 1,000, Conquest's food). Changes:
     Agrarianism -> Foreign Trade 355, Agrarianism -> Conquest 124, Agrarianism -> Decentralization
     101, Guardian of Nature -> Foreign Trade 73 and -> Agrarianism 42. 40 forks (Conquest still on
     the old value), all reproduced; over 10 turns food surplus -0.6 (t -5.1), health margin -2.2
     (t -9.4), soldiers +0.17 (t 1.7); over 30 turns gold rate +0.17 (t 2.6), happy margin +0.55
     (t 3.9), health margin -1.4 (t -4.1), techs +0.28 (t 1.2). Guardrail with Conquest on the old
     value: turn 300 population -9.8% (t -2.8), production -8.4% (t -2.3), food surplus t -3.4.
     Debugged: 54-70 civs held Conquest (base 0): its old value (30 points of free experience less
     its upkeep, a median 15) tied derived Agrarianism without the food rule. Conquest derived
     (its food surplus lost in every city with one, as the cities train units much of the time it
     is held; its hammers into units left out as military power): turn 300 population -7.2% (t
     -1.8), techs -4.5% (t -1.2), production -5.8% (t -1.2), turn 200 population -4.7% (t -0.9);
     events flat (wars 22.5 -> 21.8). Conquest is still held by 12 of 47 civs at turn 300 (seeds
     1-6; 7 at turn 200), beside Foreign Trade 16 and Agrarianism 16. Per seed (Conquest
     derived): population at turn 200 down in 18 of 24 seeds (median ratio 0.92; seed 3 0.50, seed
     21 1.68), at turn 300 down in 16 of 23 (median 0.86); techs at turn 300 down in 16 of 23
     (median 0.96). The population loss is broad, not one seed's (Agrarianism's food given up for
     Foreign Trade's commerce), and slight; with Conquest on the old value it was the same at
     turn 200 (18 of 24 down, median 0.91).
   - **Cultural Values** (Religion 200 a city dropped; Nationhood and Crusade on the old value).
     Changes: Religion -> Consumption 380, Religion -> Nationhood 331, Religion -> Liberty 39,
     Religion -> Pacifism 35, Scholarship -> Liberty 17 and -> Consumption 16. Without a state
     religion Religion is worth its upkeep. 40 forks, all reproduced: nothing moved over 10 turns
     (population +0.07, t 1.6); over 30 turns cities +0.05 (t 1.8), maintenance +0.07 (t 2.0),
     soldiers +0.26 (t 1.7), techs -0.05. Guardrail mixed: turn 200 techs +9.2% (t 1.5), production
     +6.3% (t 1.3); turn 300 research -14% (t -1.5), culture +65% (t 2.1), soldiers +11% (t 1.8);
     civs eliminated 2.12 -> 2.67 (t 1.8), wars declared +18% (t 1.3). Per seed: population at
     turn 200 up in 14 of 24 seeds (median ratio 1.01; seed 2 0.61, seed 7 2.04); techs at turn
     300 down in 12 of 22 (median 0.99), research down in 12 (median 0.90), culture up in 14
     (median 1.16); wars declared up in 14 seeds (median +4), cities captured up in 16, civs
     eliminated up in 13.
   - **Government** (the XML weight kept). Changes: City States -> Aristocracy 24, Aristocracy ->
     City States 20. 18 forks, 16 reproduced; over 10 turns maintenance +4.7 gold (t 2.8), food -3.3
     (t -2.1), production -2.1 (t -1.9), culture +22 (t 1.3); over 30 turns maintenance +3.9 (t
     2.5), food -3.6 (t -1.5), techs -0.5 (t -1.1). Guardrail flat (4 of 24 games identical): turn
     300 population +3.8% (t 1.1), commerce +8.3% (t 1.0), culture +22% (t 1.4); events flat.
     Per seed: population at turn 200 the same in 12 of 24 seeds, up in 6, down in 6 (seed 6 0.77,
     seed 19 1.16); techs at turn 300 up in 8 of 22, down in 10 (median 1.00; seed 17 0.81, seed 20
     1.21).
   - **Membership**: 0 of 2,961 reviews changed; its XML weight is the council's diplomacy, left.
   - **All four** (what is kept): turn 200 techs +7.6% (t 1.7), research +17.6% (t 1.5), commerce
     +16.9% (t 1.6), population -3.6% (t -0.7); turn 300 population -2.4% (t -0.4), techs -0.3% (t
     -0.1), research -6.2% (t -0.6; per-seed median 0.87), commerce +29% (t 2.7), culture +153% (t
     5.9; per-seed median 3.1 times, 20 of 22 seeds up), food surplus t -2.9; wars declared +13%
     (t 1.2), cities captured from civs +21% (t 2.7), civs eliminated 2.12 -> 2.46 (t 0.9); one
     cultural victory (turn 281; the base none). Held at turn 300 (seeds 1-6, 54 civs): City States
     40, Aristocracy 14; Consumption 18, Liberty 12, Nationhood 10; Military State 26, Caste System
     14, Apprenticeship 11; Foreign Trade 26, Agrarianism 15, Conquest 10. The culture is Liberty's
     +100% and Foreign Trade's +20% on the civs that dropped Religion. Per seed: population at
     turn 200 down in 15 of 24 seeds (median ratio 0.92; seed 13 0.57, seed 7 1.54), techs at turn
     200 up in 12 (median 1.02), techs at turn 300 down in 12 of 22 (median 0.96); cities captured
     from civs up in 17 seeds (median +3.5).
   - **All four, on the new base** (the final state: the four commits rebased onto `e93cb0c9`,
     against it, seeds 1-24; every game ends by the Armageddon ending, turns 206-248 on both sides,
     232 on average, so turn 200 and the last turn are read; the turn-100 snapshots are the old
     measurements' on both sides). Yesterday's failure (turn 200 population -32%, techs -13.5%,
     wars +45%) is not back: turn 200 population -0.2% (t -0.0; up in 13 of 24 seeds, median ratio
     1.01; seed 13 0.55, seed 14 1.70), techs +4.2% (t 0.7; up in 12, median 1.03), research +28%
     (t 3.1), commerce +24% (t 3.0), cities +5.2% (t 1.7); at the last turn population -0.2%, techs
     +3.5% (t 0.8), research +14% (t 1.1; per-seed median 1.35). Events: wars declared 16.8 ->
     17.9 (+6.7%, t 0.5), peace made +21% (t 1.5), cities captured from civs +23% (t 2.3) and from
     barbarians +49% (t 2.1), civs eliminated 1.29 -> 1.54 (t 0.8).
   - **Probes** (seeds 1-12, all four against the base; the probe in slot 0): Rush (Hippus) at turn
     300 7.3 -> 7.1 cities, 13.5% -> 12.8% of the cities, eliminated 0 -> 1 (a seed where it held 1
     city); Horde (Doviello) 5.2 -> 6.2 cities, 9.1% -> 11.2%, eliminated 1 -> 2. Within the
     probes' spread (single seeds move 2 -> 18 and 9 -> 0 cities).
   - **CPU** (`ffh stats`, seeds 1-24, each game one slot, base and change per seed): median of
     the per-seed ratios 0.994 (0.64-2.93); median game 28.8 -> 35.4 s, sum 822 -> 897 s. The
     derived value is one pass over a player's cities per civic at a review (every 10 turns); the
     spread is the games played (seed 2, 2.9 times, declared 36 wars against 25). Measured on the
     four together, not per option: each option's derivation is part of that pass, at the same
     reviews. Again on the new base (the final state against `e93cb0c9`, seeds 1-24, each game one
     slot, base and change back to back, the order alternating by seed): median per-seed ratio
     1.09 (0.72-1.80); CPU a turn, median game 60.6 -> 65.1 ms; slowest turn, median game 227 ->
     277 ms, worst 410 -> 409 ms. Within the budget (Standard, 6 civs: 100 ms a turn, slowest turn
     1 s median and 2 s worst). The 1.09 is a ratio of whole games, whose lengths differ by seed;
     a turn, the median per-seed ratio is 1.113, over the 10% that brings its own bound, and the
     spread (0.72-1.81) follows how the games diverge, so it cannot settle 10% either way. The
     civic reviews' own cost on fixed saves is not measured (first review round).
3. **What it implies.** Kept on judgment, the owner's rule for a change that is right on its face
   and that the numbers cannot confirm (docs/AI.md, "How AI changes are checked"): no option's guardrail is
   massively negative, Labor and Government are flat, the four together are better at turn 200
   and flat at turn 300 (on the new base flat to better at turn 200 and at the end), and the XML
   weights they replace priced a civic at 200 to 1,000 points a city for nothing the rules do.
   What stays open, counted above: Economy's population (slightly down in most seeds: the food a
   civic brings over the turns it is held is priced as the building horizon's growth, or a hammer
   a food); Conquest (its hammers into units
   are not priced, and 10-12 of 47-54 civs still hold it; its food rule is priced as if the cities
   always trained units); Nationhood and Crusade on the old scale beside derived civics (Nationhood
   held by 10-17 civs, wins where Religion is worth only its upkeep); culture tripled at turn 300
   (Liberty's +100% is priced at 4 points a culture point, the building scale's); more wars and
   captures with all four (Military State 26 civs, Nationhood 10, Conquest 10: the war civics the
   derivation leaves to the military's judgment); research at turn 300 (per-seed median -13%).
   `COMMISSION_OUTRIGHT` stays (Military State's saving is a floor of its worth).
4. **After the first review round (merged on judgment, 2026-12-07).**
   - *Code fixed after the measurements above, not re-measured as a whole.* A held civic's trade
     routes are worth nothing to drop (the rules read the route limit only when a route is
     established; a held Foreign Trade had carried up to 838 points for routes that do not end);
     a civic's new route slots count from when a Caravan fills them (`caravans::route_fill_turns`;
     at 34 Agrarianism -> Foreign Trade forks the slots barely filled while the farms' food went,
     population -1.9, t -3.4); Slavery and Arete lost their XML hurry weight, like Caste System,
     Guilds and Military State; a held Scholarship's extra research is counted once; `old_value`
     keeps the base's Conquest rule. The guardrails and firings above are from before these.
   - *The firings are not the sample written above.* They were cut to the first 40 in (seed,
     player, turn) order: Economy's and Cultural Values' come from seeds 1-4 (one from 5),
     Labor's from 1-8; 15 of the 40 Economy and Cultural Values forks are spawned civs with 1-3
     cities, and 3-4 start at turn 270 or later (their 30 turns cut short). Economy's forks ran on
     the variant with Conquest on its old value. Redraw them across seeds 1-12, spawned civs apart.
   - *Economy is kept despite a measured population loss* (down in 18 of 24 seeds), and the
     chain its firings point to is health, not only food: `valuation::health_points` gives a
     civic's health nothing unless the cap binds within the 20-turn horizon, so Agrarianism's +1
     and Guardian of Nature's +5 read about 0 at adoption; food has a held-civic floor
     (`civic_food_value`), health and happiness have none. Fork the kept variant and read
     population, health and food at its firings next.
   - *Other readers now on the derived scale:* research's civic term
     (`((new - current) / 4).clamp(0, 2000)`) falls to about 0 for the Labor, Economy and Cultural
     Values techs, and the card hooks' fixed bonuses (`cards_economy.rs`), calibrated against the
     XML weights, now decide options. Not counted.
   - *Merged with the gold's function (2026-12-08, on master with the workers):* the derived
     options read a gold as `valuation::gold_points` over `CIVIC_POINT` (the building scale's gold
     from the finance state, 8 at the slider's top and more in a deficit) in place of the 80 / 160
     building gold measured above, so civics and buildings price a gold alike. Unmeasured.

## Worker food by the growths it brings, or to the cap (2026-12-07; Phase 4b, workers; measured, not kept: the flat food kept on judgment)

docs/AI_ARCHITECTURE.md, 5.3, 5.5 and Build status row 4b; a review finding on the workers' entry
below. The derived improvement value priced its food at the flat building weight, where the
building scale derives a city's food from the growths it brings (`valuation::food_points`).

Setup: base `5e307b8d` with the derived worker value and its Fallow fix (the entry below), the
pricing switched by a throwaway switch; seeds 1-12 (counts and firings) and 1-24 (guardrail),
Standard, six civs, Quick, telemetry off, 300 turns asked. On this base the Armageddon ending
ends every one of these games with the mortal victory, between turns 206 and 248 (median 231),
so the checkpoints are turns 100 and 200 and the last turn. Sums are the six starting
civilizations'.

1. **Why it made sense.**
   - *The two scales.* The improvement's food was 200 building points a food a turn
     (`BUILDING_YIELD_WEIGHTS` food 20, counted ten times), every turn, a cap or not: about 24
     worker points at the hammer's rate. A building's food in the same city is priced by the
     citizens it grows sooner within the horizon: 21 on average with room, 0 at a cap. A
     Lighthouse's +1 food on worked water plots went through `food_points`; a Farm's +1 food on
     a worked plot got about ten times its price.
   - *Counted* (the review's read-only trace, seeds 1-3, the games unchanged): of 6,899
     improvement choices in our cities' work areas, 4,341 add food. 1,216 of those are in a city
     at or over its happy cap, and 760 of them are worth nothing without the food (Farms 828,
     Windmills 182, Pastures 129 among the cap choices). Over the 4,341, the food is a median 23
     worker points; `food_points` prices the same food in the same city at a median 0 (mean
     3.5).
   - *The symptom:* angry citizens 2-3 times the base's by turns 200-300 (the entry below).

2. **What happened when it fired.** Two pricings of the food, each against the flat:
   - *Growth:* the growths it brings sooner within the horizon. Each turn the city's stored
     food grows by its surplus plus the plot's food; at each threshold of the rules (as many as
     the caps leave room for) the growth's citizen counts over the share of the horizon left.
     With no plot food this equals `growth_points` (a test checked it).
   - *To the cap:* the flat weight until the turn the caps stop the city (its last growth before
     them at its surplus now; at once at a cap), nothing after.
   - *Counts* (seeds 1-12; a probe scored each worker's search both ways; with it the games
     played as without it, checksums equal on 12 seeds):

     | | growth | to the cap |
     |---|---|---|
     | decisions changed | 14,942 of 30,511 (49.0%), 99 civ-games | 9,554 of 29,123 (32.8%), 96 |
     | Farm -> Mine | 3,824 | 2,418 |
     | nothing within 8 turns -> Cottage | 2,421 | 1,224 |
     | Farm -> Cottage | 1,023 (and 228 on the same plot) | 620 (127) |
     | Farm -> nothing within 8 turns | 634 | 378 |
     | Farm -> Lumbermill | 619 (201) | 390 (150) |
     | Windmill -> Mine on the same plot | 397 | 203 |

   - *Firings, growth* (the first changed decision of each civ-game and the first of each kind
     in a seed, 30 turns, the pricing on for that civilization only; 118 of 126 forks
     reproduced):
     - All, over 10 turns: food -0.53 a turn (t -5.5), food surplus -0.18 (t -3.7), population
       -0.05 (t -3.0), production +0.26 (t 3.9), commerce +0.11 (t 1.5). Over 30 turns: food
       -0.79 (t -3.1), food surplus -0.23 (t -3.2), population -0.08 (t -1.0), production +0.59
       (t 3.4), beakers +11.1 (t 1.9), techs +0.02 (t 0.9).
     - Food -> production (28): production +1.17 over 30 turns (t 2.2), food -0.66 over 10
       (t -2.9). Food -> Cottage (14): over 10 turns commerce +0.66 (t 3.0), beakers +4.0
       (t 2.2), population -0.16 (t -2.7).
     - At its firings it delivers what it prices: hammers and commerce for food.
   - *Firings, to the cap* (the same selection; 116 of 119 reproduced): over 10 turns food -0.46
     a turn (t -3.8), population -0.06 (t -2.5), production +0.21 (t 3.0), beakers +3.3 (t 1.9);
     over 30 turns food -0.34 (t -1.3), population +0.02 (t 0.3), production +0.62 (t 3.5),
     commerce +0.38 (t 1.8), techs +0.01 (t 0.2). Locally it looks better than the growth.
   - *Guardrail* (each against the flat, seeds 1-24):

     | | growth | to the cap |
     |---|---|---|
     | turn 100, population | -3.9% (t -2.26) | -4.8% (t -2.09) |
     | turn 100, food | -7.6% (t -3.25) | -7.3% (t -2.70) |
     | turn 100, production | +7.1% (t 2.43) | +3.5% (t 1.29) |
     | turn 200, population | -24.6% (t -5.80) | -13.3% (t -3.31) |
     | turn 200, food | -25.9% (t -5.81) | -13.9% (t -3.41) |
     | turn 200, angry citizens | 12.7 -> 5.1 (t -5.95) | 12.7 -> 5.6 (t -4.54) |
     | last turn, population | -28.7% (t -5.14) | -14.9% (t -3.39) |
     | last turn, food | -30.1% (t -5.31) | -16.3% (t -3.66) |
     | last turn, production | -8.3% (t -0.93) | -4.7% (t -0.74) |
     | last turn, techs | -4.9% (t -1.86) | -5.6% (t -1.81) |
     | last turn, research | -13.0% (t -1.66) | +3.2% (t 0.25) |
     | last turn, commerce | -14.8% (t -1.53) | -5.8% (t -0.63) |
     | last turn, improvements | -13.6% (t -2.40) | -12.4% (t -2.60) |
     | last turn, military | -10.5% (t -1.73) | -6.2% (t -1.00) |
     | last turn, angry citizens | 18.6 -> 5.2 (t -4.20) | 18.6 -> 10.9 (t -2.53) |
     | cities lost to barbarians, a game | 4.83 -> 4.83 | 4.83 -> 5.50 (t 0.54) |
     | cities lost to civilizations, a game | 12.08 -> 11.42 (t -1.03) | 12.08 -> 10.08 (t -2.15) |
     | eliminations, a game | 1.67 -> 1.29 (t -1.40) | 1.67 -> 1.33 (t -1.07) |

     Against the base before the derived worker value (`5e307b8d` itself), the last turn's
     population reads -18.9% (t -5.00) with the growth and -3.1% (t -0.49) to the cap, techs
     -6.9% (t -2.60) and -7.6% (t -2.94); the flat food reads population +13.8% (t 2.23), techs
     -2.1% (t -0.96).
   - *Debugged* (a massive negative delta on population):
     - *Growth.* The horizon prices a lasting flow of food near 0: a growth sooner counts only
       for the share of the 20 turns left after it, and most food brings none within them (the
       count above: a median 0 worker points with room or without). A Farm then loses to any
       Mine or Cottage. Locally that trades food for hammers as priced; over the game the food
       compounds: food -8% at turn 100, -26% at turn 200, -30% at the end, and the cities with
       it. The civics' derived food failed the same way ("Civics by what they do").
     - *To the cap.* The caps rise. Read today (the city's happiness and health now), the cap
       prices away the food a city grows on once a building, a resource or a civic lifts it. Of
       the flat food's 36 extra citizens a game at the end (against `5e307b8d`), 10 are angry
       (8.6 -> 18.6) and 26 work.
   - *CPU* (seeds 1-24, back to back with the flat, one CPU slot a batch): growth 1.005 of the
     flat's CPU a game (1.024 a turn); to the cap 0.922 (0.920): fewer, smaller cities.

3. **What it implies.**
   - *Not kept.* The improvement's food stays at the flat building weight, a judgment kept where
     the rules read over the horizon cannot price it: a lasting flow, and caps that rise.
     `valuation.rs` (the module doc, section 5.5's list, `plot_change_points`), docs/AI.md and the
     AI_ARCHITECTURE row say so. The throwaway switches and the probe are removed.
   - *The angry citizens are the price of the growth that later works.* At a cap the flat food
     still grows the city; most of those citizens work once the caps rise.
   - *The derived building food has the same horizon.* It decided few building choices (60 of
     4,337 rested on it), so it was flat there, but a building that is its food (a Granary's
     food kept, a Harbor) is priced low by the same mechanism. Next: a food price that counts a
     grown citizen past the horizon (its lasting work) and caps as they will be, for buildings,
     civics and improvements together.

## Gold by the finance state (2026-12-07; Phase 4b, gold's function; kept on judgment for buildings and deals, not for civics)

**Since:** the derived civics read `gold_points` too, since the civics merged (2026-12-08); only the
civics not derived keep 15 / 40 (`empire::civic_gold_weight`).

docs/AI_ARCHITECTURE.md, 5.3 and Build status row 4b. Gold is priced on three scales, each
switched by a flag of `finance::state`:
- building points 80, or 160 when the finance is tight;
- civic points 15, or 40;
- a deal's gold 200%, or 300% of its face.

The flags are the research share under 50% (40% with one city) and a structural deficit.

Outcome: the derived gold (`valuation::gold_points`) prices a gold on the building scale and, as
`valuation::gold_deal_percent`, on the deal scale. The civic scale keeps its 15/40
(`valuation::civic_gold_value`). It was first measured on all three scales and not kept; under
the owner's keep/drop policy (2026-12-07: a conceptually right change that cannot be shown to
help is kept, a massive negative delta is debugged) it was decided again by scale (section 4).

Setup: seeds 1-12 (counts and firings) and 1-24 (guardrail), 300 turns, six civs, Standard,
Quick, telemetry off, base `84c1fba`. Forks as in the workers' entry below.

1. **Why it made sense.**
   - *How often the scales disagree.* Over 26,216 player-turns, the building and deal flag was up
     on 1,237 (4.7%) and the civic flag on 2,930 (11.2%). They disagreed on 1,693 (6.5%), always
     the civic flag up alone:
     - the share under 50% with more than one city: 848;
     - the share under 40% with one city: 324;
     - a structural deficit alone: 317;
     - both: 157, and 47 with one city.
   - *The levels disagree too.* The civic scale's 15 is a hammer's civic weight. The building
     scale's 80 is 0.53 of a hammer, 8 on the civic scale.
   - *The derived function.* A gold is worth the research it frees at the margin: 80 building
     points with the slider at its top (or not flexible), else 90 x the player's commerce at its
     research modifiers over its commerce at its gold modifiers. It rises as the reserve
     (gold / deficit, 0 to the horizon) falls: `base + base x (H - reserve) / H`. Civic points
     are building points / 10; a deal's percentage is 200 x the value / 90.
   - *The values it gives.* Building points: median 90 (quartiles 80/90/92, 39-311). Civic: 9
     (8/9/9, 3-31). Deal: 200% (177/200/204, 86-691). With the civic flag alone up the median is
     103; with both, 123.

2. **Why it did not hold in the games.**
   - *Decisions changed* (seeds 1-12, each against the base's):
     - building choices: 24 of 11,475, in 16 civ-games, 18 of them to a Courthouse;
     - rebuild tests: 0 of 772;
     - civic reviews: 22 of 2,961, in 10 civ-games, all City States -> Aristocracy;
     - offers: 20 of 2,054 (897 with gold), in 9 civ-games.
   - *The civic changes are the scale, not the finance state.* The civic scale at the building
     scale's level (8, or 16 when tight; the flags unchanged) changes the same 22 reviews. The
     flags of the building scale on the civic scale change 8.
   - *Firings.* The first changed decision of each civ-game, from a save the turn before, the
     function on for that civilization only: 29 of 35 forks reproduced (16 buildings, 8 civics,
     5 offers; 6 did not reproduce the change).
     - All 29, over 10 turns: research share -1.69 points (t -2.8), population -0.21 (t -2.1),
       food -0.71 a turn (t -2.0). Over 30 turns: population -0.63 (t -1.9), food -1.78
       (t -1.9), production -0.68 (t -1.8), culture +2.35 (t 2.0), techs -0.08 (t -1.2).
     - Civics (8; Aristocracy for City States), over 10 turns: population -0.82 (t -3.3), food
       -2.95 (t -3.3), research share -5.0 points (t -3.6), commerce +14.0 (t 1.8), culture +4.4
       (t 2.2). Over 30 turns: population -2.26 (t -2.2), food -5.73 (t -2.1), production -2.40
       (t -2.1), techs -0.26 (t -1.4).
     - Buildings (16): flat (over 30 turns techs +0.07, t 1.5; costs -0.47, t -1.8).
     - Offers (5), over 10 turns: beakers -86 (t -1.8). Over 30 turns: techs -0.29 (t -1.9), gold
       -48 (t -1.6), gold a turn +7.2 (t 1.7).
   - *Guardrail* (the function for all, seeds 1-24, against the base): identical to the base
     through turn 100 on every seed. Seeds 6 and 11 stayed identical to the end.
     - Turn 200: seeds 1-12 techs -3.0% (t -1.15), buildings +4.7% (t 2.92); 13-24 techs -1.2%,
       research +13.6% (t 2.19), cities -0.9% (t -2.19).
     - Turn 300: seeds 1-12 techs -3.1% (t -0.67), population +1.8%, gold +16.7% (t 2.05), angry
       citizens +79% (t 1.66); 13-24 techs +6.6% (t 2.83), workers +15.8% (t 5.30), food -6.9%
       (t -2.12), angry citizens +35%.
     - No direction across the two halves.
   - *Seed 23 crashed* with the function on: the war a theft starts (`spell_steal`) killed the
     caster mid-spell, and the spell went on with a dead unit's id. Fixed in `ffh-core` (kept,
     below); the game now finishes its 300 turns.

3. **What it implied at first.**
   - *Where the scales really disagree* is the civic scale's level (15 against 8). It decides City
     States against Aristocracy. There the higher price of gold keeps City States, and the firings
     say that keeps the food and population.
   - *The civic scale does work the derived value does not explain.* A derived gold must come
     with the civic terms it trades against (Aristocracy's lost food, the governor). That is the
     civics domain, one option at a time (the "Civics by what they do" entry).
   - *The finance state's rise* fires where nothing else decides. 0 rebuild tests and 24
     building choices changed, so the reserve-turns judgment (section 5.5) has no counted failure
     to fix yet.
   - *Offers:* 4 of 9 forks did not reproduce the changed verdict. The 5 that did lose techs, so
     the deal percentage stays 200/300.
   - The code was reverted then (the measuring variants and probes are not on master; the
     instruments kept are the forks, `ffh resume --save-at`, and the plot facts of `--watch`, the
     workers' entry). Section 4 decides it again.

4. **Decided again by scale (the keep/drop policy).**
   - *Buildings: kept on judgment.* The gold the building scale prices is a building's
     maintenance saved (`production::generic_building_value`, `production::is_finance_building`,
     `mana::node_value`): 24 of 11,475 choices changed, 18 of them to a Courthouse, 0 rebuild
     tests, and the 16 building firings were flat. Pricing a gold by the research it frees, more
     as the reserve runs out, is what the 80/160 cliff stood for; nothing measured says it is
     worse.
   - *Deals: kept on judgment.* `gold_trade_value_percent` reads `gold_deal_percent`: 200% for a
     gold worth a beaker (C++ 200, 300 when broke). 20 of 2,054 offers changed; 4 of the 9 forks
     did not reproduce the changed verdict, and the 5 that did lost techs over 30 turns (-0.29,
     t -1.9): not a massive delta, and the deal's gold now moves with the same finance state as
     the buildings'.
   - *Civics: not kept, after debugging.* The civic firings were the one massive delta (8 forks,
     over 10 turns population -0.82, t -3.3, food -2.95, t -3.3). Debugged above: the civic
     changes are the scale's level (9 civic points a gold against 15), not the finance state, and
     the City States -> Aristocracy they tip loses food the civic terms do not price. Following
     that chain is the civics domain, whose derived terms were measured and not kept ("Civics by
     what they do"), so the civic scale keeps its pair until it has them.
   - *The guardrail of what is kept* (the derived gold on the building and deal scales, against
     the branch without it, `9773810b` on `445a2ae2`; seeds 1-24, the six starting
     civilizations; the games end at a median turn 233 by the Armageddon ending): identical
     through turn 100 on every seed (one seed to the end). Turn 200: population +2.9% (t 2.15),
     techs +1.4% (t 1.69), commerce +10.2% (t 2.05), improvements +3.2% (t 3.24), military -5.3%
     (t -1.59). The last turn: population +4.5% (t 2.01), techs +3.0% (t 2.48, up on 16 seeds,
     down on 7), food +5.3% (t 2.13), commerce +10.5% (t 1.97), improvements +4.8% (t 2.44),
     angry citizens 17.2 -> 22.1 (t 2.09), military -3.3% (t -0.79); wars declared 14.2 -> 16.0
     a game (t 1.31), eliminations 1.54 -> 1.38, cities lost to barbarians 5.50 -> 5.42. No
     massive delta; nothing here decides the keep (a self-play reading).
   - *CPU* (the same 48 games, back to back, the order rotating by seed, one CPU slot a batch):
     median per-seed ratio 1.014 a game (0.74-1.50), 1.007 a turn; CPU a turn in the median game
     67.4 -> 67.0 ms; slowest turn in CPU time 311 -> 309 ms in the median game, 888 -> 611 ms
     at worst. Within the budget. `gold_points` reads the finance state, so the building scale
     reads it only where a building changes maintenance.
   - *Not measured again:* the firings of the two kept scales on their own (the first round's
     forks had the civic scale on too, after each fork's first decision).
   - *Left:* the civic scale's 15/40, with the civic terms it trades against (the civics
     domain); a building's own gold commerce (a Market's) is still read at the gold column's 80
     (`BUILDING_COMMERCE_WEIGHTS`), not at `gold_points`.

## Worker jobs by what the citizens work (2026-12-07; Phase 4b, workers; kept on judgment)

docs/AI_ARCHITECTURE.md, 5.3 and Build status row 4b. `workers::build_value` priced an
improvement by its yield change, weighted by the working city's needs:
- food 22-30 a point while the city can grow, hammers 18, commerce 11 split by the research
  share;
- a Cottage at two thirds of its grown Town;
- a plot no citizen works at 60%;
- plus 100 and half the resource's value for connecting a resource.

It ignored when the improvement would be done.

Setup: seeds 1-12 (counts and firings) and 1-24 (guardrail), 300 turns, six civs, Standard,
Quick, telemetry off, base `84c1fba`.

The forks: `ffh resume --summary --per-turn --save-at T1,.. --save-to PREFIX` plays one base game
per seed and saves it at every fork's turn. Each fork resumes from its save with the change on
for one civilization only, and the base game's turns after the save are the off side. On 16
forks this matched an off side resumed from the same save, value for value.

1. **Why it made sense.**
   - *What the AI built.* 32,445 worker decisions on seeds 1-12: 25,918 improvements, 5,911
     roads, 616 chops. Cottage 9,684, Farm 4,284, Mine 4,061, Windmill 1,943, Plantation 1,664,
     Pasture 1,331, Fishing Boats 1,070, Lumbermill 679, Camp 615.
   - *What decided it.* Each term replaced by its alternative, and the decisions that change:
     - the 60% for unworked plots (counted in full): 8,996 (27.7%, in 105 civ-games);
     - the Cottage at its grown Town: 8,537 (26.3%: Cottage -> Mine 2,857, -> Farm 1,872,
       -> Lumbermill 1,346);
     - the building scale's ratio (20 : 15 : 7, at the hammer's 18: 24 : 18 : 8): 8,053 (24.8%:
       Cottage -> Farm 2,785, -> Mine 1,784);
     - travel and build time: 5,959 (18.4%);
     - the resource connection: 4,283 (13.2%);
     - food at a flat 22, not by the city's need: 3,224 (9.9%);
     - commerce by the research share: 1,415 (4.4%);
     - the Financial threshold: 243 (0.7%, 9 civ-games).
   - Three judgments, none read from the rules, each decided a quarter of the choices: an
     unworked plot's worth, what a Cottage grows into, and the yield ratio. The worker scale
     (commerce 11 to a hammer's 18) did not match the building scale (7 to 15).

2. **What happened when it fired.**
   - *The value.* `workers::improvement_value` reads two things, in building points at the
     hammer's rate (`valuation::building_to_worker_points`):
     - `valuation::city_work`: the city's citizens on their best plots now, and one more for each
       growth before the happy and health caps, from the turn the improvement is done (travel and
       build time) to the horizon (20 turns at Quick);
     - `plot_change_points`: the worked plots' yields with the improvement against without, as
       the rules give them. A Cottage grows through its stages while worked, at the game's speed.
       A cleared feature's yield is gone. The Financial leader's threshold commerce is included.
   - A plot no citizen would work within the horizon is worth nothing. The resource connection
     keeps its +100 and half the resource's value (judgment). A resource connector is never
     replaced, and the churn bar of 60 is unchanged. The Financial threshold term
     (`traits::threshold_value`, the only entry of Phase 8's improvement terms in `ext.rs`) went
     with the old value, and the extension point with it.
   - *Decisions changed:* 16,582 of 32,445 (51.1%), in 114 civ-games:
     - Cottage -> Farm 4,238; Cottage -> Mine 1,204; Cottage -> Lumbermill 1,100;
     - Cottage -> nothing within 8 turns 1,580 (an improvement -> nothing 2,152 in all);
     - Farm -> a Farm elsewhere 1,341; Mine -> Farm 1,026; Windmill -> Farm 628;
     - a road -> an improvement 531; an improvement -> a chop 497.
   - *Firings.* The first changed decision of each civ-game, 30 turns: 112 of 114 forks
     reproduced it.
     - Over 10 turns, the player: food +0.14 a turn (t 1.6), food surplus +0.10 (t 1.9),
       commerce -0.25 (t -2.4), improvements worked -0.07 (t -2.3). The plot the new value chose:
       food +0.25 (t 4.5), commerce +0.10 (t 3.0), production +0.14 (t 2.1). The plot the old
       value chose: production -0.25 (t -5.1), commerce -0.29 (t -5.1).
     - Over 30 turns, the player: food +0.49 (t 2.6), food surplus +0.14 (t 2.2), population
       +0.10 (t 1.7), commerce -0.40 (t -2.1), gold a turn -0.43 (t -1.7), improvements worked
       -0.14 (t -2.4), production +0.09 (t 0.5), techs +0.01 (t 0.3). The old plot's city: size
       +0.13 (t 2.9), food +0.52 (t 3.7).
     - Cottage -> a production improvement (20): over 30 turns production +1.77 (t 4.5), food
       +0.73 (t 3.6), population +0.27 (t 2.6), techs -0.09 (t -2.0), gold a turn -1.43 (t -1.6).
     - Something -> Farm (23): the new Farm's food +0.84 (t 4.7); production -1.18 (t -3.3),
       improvements worked -0.34 (t -2.6).
     - Cottage -> Farm (10): over 10 turns food +0.96 (t 3.2), food surplus +0.49 (t 3.0).
     - Nothing within 8 turns (11): over 30 turns food +1.36 (t 1.7), population +0.37 (t 1.6).
   - *Guardrail* (the value for all, seeds 1-24, against the base). The sums are the six
     starting civilizations' (players 0-5); spawned and vassal players are left out, since a
     sum over them rises with the number alive (at turn 300, 255 of 392 player entries alive in
     the change's games against 227 of 323 in the base's). Seeds 1-12 have 11 games through turn
     200 (seed 5 crashed before the fix below) and 10 at turn 300 (the base's seed 2 ended at turn
     243 by conquest); seeds 13-24 have 12. The whole-game counts are a game's, every player.

     | | seeds 1-12 | seeds 13-24 | |
     |---|---|---|---|
     | turn 100, improvements | -16.9% (t -5.37) | -18.5% (t -6.04) | lower |
     | turn 100, research | -8.8% (t -0.75) | -18.9% (t -3.04) | lower |
     | turn 100, techs | -2.4% (t -0.81) | -3.8% (t -1.95) | leaning lower |
     | turn 100, military | -11.3% (t -1.54) | -12.1% (t -2.31) | lower |
     | turn 200, population | +13.7% (t 2.23) | +14.7% (t 1.69) | higher |
     | turn 200, production | +11.6% (t 2.45) | +17.4% (t 2.25) | higher |
     | turn 200, food | +16.1% (t 2.54) | +15.7% (t 2.03) | higher |
     | turn 200, angry citizens | 5.3 -> 12.5 (t 3.25) | 5.2 -> 11.6 (t 1.87) | higher |
     | turn 300, population | +22.5% (t 3.72) | +17.2% (t 1.84) | higher |
     | turn 300, production | +5.1% (t 0.64) | +20.7% (t 1.77) | leaning higher |
     | turn 300, food | +24.2% (t 3.14) | +20.9% (t 2.29) | higher |
     | turn 300, techs | +2.2% (t 0.74) | +3.2% (t 0.92) | flat |
     | turn 300, research | -13.2% (t -0.68) | +5.8% (t 0.37) | flat |
     | turn 300, improvements | -8.7% (t -2.32) | -13.0% (t -1.76) | lower |
     | turn 300, military | +14.1% (t 1.25) | +1.5% (t 0.15) | flat |
     | turn 300, angry citizens | 8.0 -> 23.6 (t 2.15) | 9.5 -> 25.3 (t 2.69) | higher |
     | cities lost to barbarians, a game | 5.00 -> 7.18 (t 1.19) | 4.58 -> 5.00 (t 0.21) | leaning higher |
     | cities lost to civilizations, a game | 16.45 -> 14.91 (t -1.16) | 15.08 -> 18.08 (t 1.29) | flat |
     | eliminations, a game | 2.36 -> 2.45 (t 0.16) | 2.00 -> 2.50 (t 0.97) | flat |

     Summed over every non-barbarian player instead, turn 300 techs read +3.1% (t 0.58) and
     +9.0% (t 2.31): on seeds 13-24 about 80% of that rise is the players that did not start the
     game (their techs 247.8 -> 289.6; seed 14: 2 such players alive with 90 techs against 10
     with 285). Of the 23 paired seeds, the turn-100 research is lower on 16 and the military on 17.
   - *Seed 5 crashed* with the value on: a unit that captured a city died in the capture
     (`unit_set_xy`), and the move went on with its id. Fixed in `ffh-core`: `unit_set_xy`
     returns when the capture killed the unit, and `spell_steal` stops when its war killed the
     caster or the target (the gold entry above). Both guards fire only where the game panicked
     before. Seed 5 now finishes its 300 turns.
   - *The counters of the unit killed in its capture* (the review's finding). The move had
     already taken the unit off its old plot, and its death took it off that plot's area, power,
     AI-unit, animal, outside-unit and sight counts a second time. `unit_set_xy` now does the old
     plot's bookkeeping only for a unit in that plot's list (only `unit_set_xy` adds units to a
     plot or takes them off, and the harness already checks that every live unit is in its
     plot's list, so only the capture's window changes). `ffh-harness`'s invariants now recount
     each area's units, units a player and animals a player from the live units. `ffh-stress`
     with the check every turn, seeds 1-12 (the branch): no area count failed; seeds 1-4, 8, 9
     and 11 finished, and seeds 5, 6, 7, 10 and 12 stopped on the vassal invariants (a vassal's
     peace or open borders disagreeing with its master's, turns 160-251). Those predate the
     branch: on `445a2ae2` seeds 5 and 12 stop on the same open-borders invariant (turns 270 and
     222). Not done: the capture that killed its unit was never identified in these games, so no
     situation test reproduces it and the new invariant has not been seen to fire on it.
   - *CPU* (`ffh stats`, seeds 1-24, base and change back to back, one CPU slot a batch; the
     cleaned code plays the guardrail's games, checksums equal on 23 seeds and seed 5 its fixed
     game):
     - median per-seed ratio 1.074 (0.65-7.70), under the 10% rule;
     - CPU a game, median 29.0 -> 34.1 s (97 -> 114 ms a turn: the median game was over the
       100 ms budget on base `84c1fba`);
     - slowest turn (wall clock), median game 1.27 -> 1.80 s, worst 3.7 -> 9.9 s.
     - *The worker code's own cost.* Call-graph `perf` profiles (99 Hz, seeds 6, 7 and 19, base
       against the change, the measured games): `workers::worker_with` and everything it calls
       take 6.0 -> 10.7%, 7.9 -> 9.8% and 6.8 -> 8.9% of a game, +1.36, +0.39 and +0.44 s. On
       seed 6, under `worker_with`: the new value's frames about 65 samples (`plot_change_points`
       32, the yields closure of `improvement_value` 25, `city_work` 8) against the old value's
       18; `unit_can_build` 30 -> 51; the reach floods 64 -> 97 (the 25-turn flood runs when
       nothing within 8 turns is worth building, and more plots are now worth nothing). That
       run's whole game rose 2,599 -> 2,710 samples, so the worker code was most of it. (A flat
       profile of the workers' and the valuation's own functions, which an earlier version of
       this entry quoted at +0.17 to +0.37 s, leaves out the rules functions they call, the
       build tests and the floods.)
     - *The rest is the games.* Larger empires: the rules' own code +3.5 to +4.8 s a game. More
       battles: engagements +2.0 and +2.3 s on seeds 6 and 22. Memory copies, the battle
       forecasts' copies of the game, +3.7 to +3.9 s on seeds 8 and 22.
     - *Seed 10* takes 7.7 times the base's CPU (177 s, slowest turn 8.4 s). 121 s of it are
       memory copies: the forecasts' cost in that game, not the worker code.
     - *On the moved base* (`5e307b8d`: the turn-time speed-ups, and the Armageddon ending, which
       now ends every one of these games with the mortal victory between turns 206 and 248),
       seeds 1-24, base and change back to back, one CPU slot a batch, the change with the Fallow
       fix below: median per-seed ratio 1.006 a game (0.69-1.49), 1.016 a turn; CPU a turn in
       the median game 70.5 -> 73.8 ms; slowest turn in CPU time 308 -> 348 ms in the median game,
       741 -> 635 ms at worst; in wall clock 0.64 -> 0.70 s and 1.47 -> 1.30 s. Within the budget.
     - Cheap bounds, for the turn-time work if it needs them: skip the 25-turn fallback flood for
       a worker that found nothing at 25 turns the turn before, and read `city_work` once a turn
       for all of a player's workers.
   - *On the moved base* the guardrail reads the same way (the six starting civilizations, seeds
     1-24, at turns 100 and 200 and the last turn, a median 231): turn 100 improvements -18.0%
     (t -8.59), research -14.0% (t -2.24), military -10.3% (t -2.34); turn 200 population +10.0%
     (t 1.98), food +11.2% (t 2.16), production +11.8% (t 2.05); the last turn population +13.8%
     (t 2.23), food +15.3% (t 2.38), production +17.3% (t 2.72), techs -2.1% (t -0.96), research
     -18.6% (t -1.58), angry citizens 8.6 -> 18.6 (t 3.04); cities lost to barbarians 3.88 ->
     4.83 a game (t 1.06), eliminations 1.29 -> 1.67 (t 1.30).
   - *Probes* (the turn-100 military is lower, so docs/PROBES.md's check: Rush and Horde in slot
     0, telemetry on, base `e93cb0c9` (the games of `5e307b8d`) against the change).
     - *The first reading* (N = 6, the probe forced to the Hippus) *read the pair, not the
       standard AI:* the probe played the change's economy too, so the Rush's 3.0 cities taken
       against 5.8 did not say the standard AI held better (the review's finding). The Rush's
       turn-50 army there was 19% smaller with the change; held on the old value it is 15%
       smaller in the same six games, so most of that was the game around it.
     - *The probe held on the old value:* in the change's arm a throwaway switch
       (`FFH_AI_WORKERS_DERIVED_OFF=<the probe's civilization>`, the base's value verbatim; not
       on the branch) keeps the probe on the base's value, so only the five standard AIs differ.
       Seeds 1-6, the probe forced to the Hippus and to the Ljosalfar: N = 12. With the switch
       off for every player the switch build plays the base's games (checksums equal on seeds 1
       and 2, and on the Rush's seed 1); with no switch, the change's.
     - *Rush:* it took 4.83 cities a game on the base and 3.42 with the change (t -1.14; up on 6
       games, down on 6), lost 1.83 and 1.83, and ended with 5.17 against 3.92; eliminated once
       in each arm. Its turn-50 army is the same (17.3 against 16.2), the standard AIs' a little
       larger (29.7 -> 31.3, t 1.73), and by turn 100 the standard AIs field 57.3 -> 65.6 units
       (+14%, t 2.00, up in 8 of 12): attacked early, the change arms more. They lost 12.3 ->
       12.8 cities a game to civilizations (t 0.36) and 2.25 -> 1.75 to barbarians; eliminations
       35 -> 26 across the games (t -1.15), cities taken by barbarians 45 -> 31 (t -1.80).
     - *Horde:* it took 2.17 cities a game against 3.08 (t 1.51; up in 8, down in 2), lost 2.00
       against 1.17 (t -1.97), and ended with 7.17 against 8.17; eliminated once on the base,
       never with the change. The standard AIs' military is flat (turn 100 67.4 -> 66.0, t -0.35),
       their turn-100 improvements and research lower (-9%, t -1.75; -20%, t -1.45). They lost
       9.17 -> 10.25 cities a game to civilizations (t 1.57) and 2.25 -> 3.17 to barbarians
       (t 1.27); eliminations 33 -> 22 across the games (t -3.19), cities taken by barbarians
       33 -> 47 (t 1.28).
     - *Read together:* the lower peacetime military at turn 100 does not open the standard AI to
       an early rush (attacked, it out-arms the Rush), and the Horde leans better against it,
       about one more city a game, not significant at N = 12. Neither is a massive delta; the
       Horde's lean and the barbarians' are next 3.
   - *Fallow* (the review's finding): an owner that ignores food (the Infernals) gets no food
     from its plots (`plot_calculate_yield`), but the improvement's yield change
     (`plot_calculate_improvement_yield_change`) has no such test, so the value counted a
     Windmill's, a Pasture's or Fishing Boats' food (Farms are banned for them). The yields the
     value reads now have no food for such an owner, and its cities have no room to grow by food
     (`city_work`). Not measured on its own (the Infernals play late in a few of these games).

3. **What it implies.**
   - *Kept.* The firings deliver what the value prices: food and growth, more production where
     a Cottage gave way. The 24 seeds end ahead on population, food and production. Techs lean
     lower on the base this merges onto (`5e307b8d`, the starting civilizations): down on 17 of
     24 seeds at turn 100 (-3.1%, t -1.90) and on the last turn (-2.1%, t -0.96), on 15 at turn
     200 (-2.3%), a median seed about -4% at each; research is lower at turn 100 (-14%, t -2.24,
     a median seed -18%), and so is the military (-10%). On the older base `84c1fba` turn-300
     techs were flat (+2% and +3%, t 0.7 and 0.9). Not a gain the guardrail shows: kept on
     judgment (the value is read from the rules where three judgments decided three quarters of
     the choices, and the firings do what it prices); the probes with the probe held on the old
     value show no opening to an early rush. Its food is not derived (next 2).
   - *Next 1: idle workers and the early dip.* 6.6% of the decisions now find nothing worth
     building within 8 turns. Before turn 100 improvements are 16-18% fewer and research 9-18%
     lower: a plot no citizen works within the horizon is worth nothing, and a Cottage's Town
     beyond it is not priced. The next step values a plot's work beyond the horizon (the
     citizens the city will have) and a Cottage's maturity, not a flat discount.
   - *Next 2: the food is the flat weight, and the angry citizens.* The value prices a plot's
     food at the flat building weight (200 a food a turn, about 24 worker points), every turn,
     at a cap too: about ten times what the building scale's derived food (`food_points`) gives
     the same food in the same city. On seeds 1-3, of 4,341 improvement choices that add food,
     1,216 were in a city at or over its happy cap, and 760 of those were worth nothing without
     the food; over the 4,341 the food was a median 23 worker points against `food_points`'
     median 0. Angry citizens are 2-3 times the base's by turns 200-300. Both derived pricings
     (the growths within the horizon, the flat weight to the cap) were measured and not kept: the
     cities ended 29% and 15% smaller (the entry above, "Worker food by the growths it brings, or
     to the cap"). The flat food stays, a judgment.
   - *Next 3 and Next 4: done (2026-12-08)* (the item below). Next 3 was the barbarian losses'
     lean on the moved base (seeds 1-24: cities taken by barbarians 3.88 -> 4.83 a game, t 1.06,
     up on 12 seeds, down on 6; eliminations 1.29 -> 1.67, t 1.30; the Horde probe leaning the
     same way). Next 4 was the second review's point: the derived value priced an improvement's
     commerce at the building table's 7 a point (8 worker points a turn), where the same branch
     makes a gold 80-90 building points (up to 180 broke) and a beaker 0.6 of a hammer (10.8
     worker points; the old weight was 11, 22 at 0% research), fitting the firings' commerce
     -0.40 a turn (t -2.1) and the turn-100 research -14% (t -2.24).
   - *The barbarian captures, debugged and fixed (2026-12-08; kept on judgment).* Merged with
     the churn and civics streams, seeds 1-8 against `1c9c37e0` (the guards rules), cities
     captured by barbarians had risen 27 -> 46; this stream alone 27 -> 48 (per seed 5->10, 8->6,
     1->8, 1->1, 0->0, 9->19, 3->4, 0->0; eliminations 11 -> 13), and on seeds 1-24 78 -> 130
     (up on 17 seeds, down on 2, t 3.07): a massive delta, so it was held off master and
     debugged (docs/AI.md, "How AI changes are checked"). The setup: this stream alone on
     `1c9c37e0` (`f10d4918`) against `1c9c37e0`, 300 turns asked (the Armageddon ending ends the
     games at turns 221-239), six civs, Standard, Quick; sums are the six starting
     civilizations'.
     - *The captures, counted* (the autopsy, seeds 1-8; docs/AUTOPSY.md): 30 -> 49 civilization
       cities taken by barbarians (47 of the 49 the starting civilizations'). Empty when the
       day's assault began (no defender on the plot): 26 of 30 -> 41 of 49, the same share; the
       city was building a Warrior in most. By turn: before turn 100 3 -> 11 (one before turn 75),
       turns 100-149 10 -> 15, from turn 150 17 -> 23. A city retaken from the barbarians and lost
       again within 10 turns: 3 -> 6. So the falls are the same kind, earlier and more.
     - *The state before them* (snapshots every 10 turns, seeds 1-8): improvements -7% at turn
       30, -11% at 50, -16% at 90, -23% at 100; production -4% at 30, -8% at 50 and 70, -11% at
       100; soldiers -6% at 40, -14% at 60, -16% at 70, -7% at 100; food +2% to +9% from turn 30
       to 90; angry citizens up from turn 40 (17 -> 34 at turn 100). Population level to turn
       90. The barbarians grew on the early falls: 626 -> 732 units and 29 -> 36 cities at turn
       100.
     - *What the workers built* (worker traces to turn 100, seeds 3 and 6, the starting
       civilizations): Cottages 46 -> 10 and 127 -> 4, Farms 68 -> 100 and 60 -> 102, Mines
       121 -> 100 and 101 -> 74, chops 34 -> 59 and 28 -> 90; idle worker-turns are a small share
       either way. Two prices made the trade: a commerce at the building table's flat 70 building
       points (a beaker is 90, a gold 80-90; Next 4), and a food at the flat 200 in every city,
       a city at its happy or health cap included: an improvement traded hammers for food a
       capped city could not use (the angry citizens), and the cities had fewer soldiers when
       the barbarians came.
     - *The fixes.* (1) Commerce through the slider (Next 4): `valuation::city_work` weighs a
       commerce in its city through the owner's `commerce_percent` and the city's commerce
       modifiers, research at the beaker rate (90), gold at `gold_points` (read once a worker
       search), culture and espionage at their columns (`valuation::commerce_points`); the
       plots the citizens are ranked on and the improvement's stages read the same weights. (2)
       Food at a cap: in a city its caps stop (`growth_room` 0 or less), an improvement's food is
       `valuation::FOOD_POINTS_AT_CAP` (100), the old worker weight's food at the happy cap
       against its hammer (12 : 18) at the building hammer's 150; a judgment like the flat food
       (the caps rise, so the food keeps a price). Tests the review asked for: `gold_points` (80
       at the slider top or with no slider, 90 x r / gm below it, twice the base at an empty
       reserve, half the horizon in reserve) and `commerce_points`, and the improvement's
       rules-read yields (`workers::PlotYields`: a Farm's yields, a cleared forest's yields gone,
       a Fallow owner's food 0).
     - *Each fix on seeds 1-8* (against `1c9c37e0`): commerce through the slider alone,
       captures 27 -> 38, turn-100 production -1.6% and soldiers -1.7%, improvements -15%,
       angry citizens 17 -> 51; Cottages still 7 and 14 on seeds 3 and 6. Both fixes: captures
       27 -> 28, eliminations 11 -> 9, retaken 37 -> 36; angry citizens at turn 200 50 -> 52.
     - *Both fixes on seeds 1-24* (against `1c9c37e0`; the stream before them in brackets):
       cities captured by barbarians 78 -> 93 (up on 10 seeds, down on 8, t 0.84) [130, t 3.07];
       eliminations 39 -> 35 [33]; retaken from barbarians 90 -> 106 [132]; captured from
       civilizations 300 -> 286 [261]. Turn 100: soldiers -3.0% (t -0.80) [-7.5%, t -1.91],
       production -1.1% [-7.6%, t -2.29], population +0.6% [-4.5%], commerce -7.1% (t -2.32)
       [-12.3%], research -16.4% (t -2.05) [-15.2%], techs -1.8% (t -1.11) [-3.4%, t -1.92],
       improvements -17.9% (t -6.87) [-21.9%]. Turn 200: population +13.1% (t 2.83) [+13.6%],
       production +19.4% (t 3.60) [+13.5%], food +15.5% [+14.1%], soldiers +5.1% [-3.6%],
       commerce -7.5% [-2.4%], research -13.9% (t -0.90) [-9.6%], techs -3.9% (t -1.76) [-4.7%,
       t -1.82], improvements -17.5% [-18.5%], angry citizens 205 -> 227 [252].
     - *CPU* (`perf-ab.sh time`, `ffh bench` seed 1, 8 civs, Standard, 400 turns, 3
       interleaved rounds, the fixes against the stream's tip `f10d4918`): 0.995 of its CPU
       (rounds 0.907, 0.995, 1.083); 71.4 -> 71.8 ms a turn. `gold_points` is read once a
       worker search.
     - *Decided: kept on judgment.* The massive delta had a cause in the value, and both fixes
       are what the value meant to price: a commerce at what the empire turns it into, and food
       a capped city cannot grow on at less than food it can. The captures are no longer
       one-sided (78 -> 93 against 78 -> 130), and the turn-100 army and production are level.
       Not shown to help, and not a massive delta: the owner's policy keeps it with this note.
     - *Left:* turn-100 research (-16%, t -2.05) and improvements (-18%) are still lower: the
       early dip of Next 1 (a plot no citizen works within the horizon is worth nothing; a
       Cottage's Town past the horizon is not priced), now the stream's largest reading. The
       captures' remaining lean (+19%, seeds 1, 14, 18 and 21) is not examined. The stream was
       measured alone on `1c9c37e0`, not with the civics stream it is merged with on the dev
       branch (whose derived options also read `gold_points`).
   - *Chops* still weigh the feature's yields with the old weights
     (`valuation::worker_food_weight`, `worker_commerce_weight`): 616 decisions.
   - *Instruments kept:* `ffh resume --save-at T1,.. --save-to PREFIX`. The plot facts of
     `--watch plot:X,Y`: the plot's improvement and yields, whether it is worked, and its city's
     size, food, surplus, production and commerce. The player's economy facts: population,
     food, production, commerce, improvements worked, gold a turn, techs, beakers, research
     share, costs, culture. And `--per-turn`.

## The fortification demand on `lost_with_building` (2026-12-07; Phase 5b, `FortifyBuilding`; kept on judgment)

**What was built.** Layer 1's `oracle::lost_with_building(c, b)`: the city's `lost` at the arrival
of the hostile stacks in sight, read twice on copies of the game:
- the stacks within 6 plots that can stand next to the city within 6 turns;
- the rules' forecast of each (20 runs) against the guards as the rules make them by the soonest
  stack's eta;
- without building `b`, and with it: the guards of the type it gives, at their HP, grown by its
  city defence.

The `FortifyBuilding` demand (`fortify.rs`, registered in `ext.rs` as a defence demand) asks for
the city's next guard upgrade when it lowers that `lost` by 50 per mille or more and finishes
before the soonest stack's eta.

Where the ladder or the governor would train a soldier, the soldier's `lost` (standing in its own
squad, if trained by the eta) decides which goes first. Otherwise the demand is asked alone, after
the garrison steps and each turn by `production::emergency`, which puts the upgrade in front of
the build under way.

The calibration's tables are in docs/CALIBRATION.md, "The fortification read".

**Setup.** Base `1c9c37e0`; six civs, Standard, 300 turns (every game ended at a victory between
turns 203 and 251).
- Seeds 1-12 with telemetry and a throwaway log of every city each turn. The base side ran the
  demand without acting on it: its games are the base's (identical checksums).
- Seeds 1-24 for the guardrail and the CPU.
- The Rush probe (Hippus in slot 0) on seeds 1-6.

The final version plays the same games as the measured one on all 24 seeds. It only adds the cost
bound below.

1. **Why it made sense.** The undefended barbarian falls (below, "counted") left a demand for the
   guards' upgrade that rests on a read of its effect. Two variants built on a per-episode fall
   rate (Palisade Guards 1%, Town Guards 11%) were not kept, and that rate was confounded.
   - An upgrade retypes the whole squad: Town Guards (20/20) become Palisade Guards (30/30), and
     the Palisade adds +10 city defence, for 40 hammers.
   - Section 5's purely economic values give such a building little weight.
2. **What happened at its firings.**
   - *The read.* At eta 0 it is calibrated: read under 10%, 7.6% fell within 20 turns; 13-15%,
     14.1%; 32-34%, 33.1%; 56%, 44.1%. For stacks further out it is a conditional: the falls run
     at a quarter to a third of the read, because most of those stacks do not come. The order
     holds within every eta.
   - *Where the base built the upgrade before the first attack anyway* (by its predicted
     `lost_with`), 0.9-13% of the episodes fell.
   - *Where it did not* (by its `lost`), 8.2-33% fell.
   - *The strict read* (Layer 1's approach, 3 plots and 2 turns) is calibrated at the top but
     reads 1.9% where 8.5% of the episodes fell: it does not see the far stacks a building has
     time for.
   - *Firings, seeds 1-12.* The base would have fired 42 times in 21 episodes (39 Palisades,
     3 Walls). The demand fired 27 times in 26 episodes (20 Palisades, 7 Walls), about two a game:
     20 by the emergency switch, 5 at a city's choice, 2 before a soldier.

     The base built the upgrade before the first attack in 17 of its 21 episodes; the demand's
     games did in 20 of 26. A first version without the emergency switch fired 11 times in 12
     games. Its answer at the survival step also stopped the emergency's switch to a soldier
     (`switch_gets_fighter` read only a fighter); `switch_gets_defence` now reads both.
   - *Before the soldier.* Of the 86 base rows where the upgrade would finish in time and gain
     50, the soldier could be trained by the eta in 70. Its read was as good or better in 64 of
     those: it fights first. The building beat it in 6.
   - *Falls within 20 (30) turns of a firing.*
     - Base: 1 (1) to barbarians and 0 (0) to civilizations, of 21.
     - The demand: 1 (1) and 2 (2), of 26. Both falls to civilizations were in episodes whose
       Walls did not stand before the attack (reads 606 -> 415 and 394 -> 286).
     - All falls in the 12 games: to civilizations 121 -> 122, to barbarians 40 -> 40.
   - *The guards at the first attack after a firing:* base Town 4, Palisade 2, Wall 1 (7 attacked);
     the demand Palisade 5, Wall 2, Palace 1, Town 2 (10 attacked).
   - *Guardrail* (seeds 1-24, civilizations pooled, per seed paired; 8 games identical):
     - Turn 100: cities 701 -> 700, population 3,143 -> 3,124, techs 2,237 -> 2,242, military
       2,012 -> 1,986 (each t within ±1.8).
     - Turn 200: cities 1,207 -> 1,231 (t +1.14), population 6,440 -> 6,707 (13 seeds up, 2 down,
       t +3.09), techs 8,683 -> 8,819 (t +1.66), military 5,961 -> 6,171 (t +1.51).
     - At the end: all four +1.6% to +2.6%, each t within ±1.7.
     - Nothing fell.
   - *Rush probe* (Hippus, seeds 1-6, 2 games identical):
     - The probe won 1 -> 1 (the same game) and held 28 -> 31 cities at the end.
     - It took 22 -> 24 cities from civilizations and lost 18 -> 14.
     - The standard AI lost 98 -> 92 cities to civilizations and 14 -> 14 to barbarians.
     - Neutral at this size.
   - *CPU* (seeds 1-24, telemetry off, base and change of each seed back to back in one CPU slot,
     the order alternating).
     - As first built, the demand was asked by every city every turn and read its stacks before
       testing the eta. The median of the per-seed ratios was 1.115 (1.136 on the 8 identical
       games, which is the cost of the reads alone), over the +10% budget.
     - Two tests before the forecasts brought it to 1.041 (0.92-1.22; per turn 1.060; 1.012 on the
       identical games; all 24 games 337 -> 355 s):
       - the soonest stack's eta from the reach alone (`oracle::arrival_eta`; 75% of the rows
         with a stack in sight and an upgrade within 6 turns finish after it);
       - no copies when the read is less than the gain above its floor (`lost` at falls of 0).
3. **What it implies.**
   - The demand does what it says at its firings: more cities met their first attack with
     upgraded guards. But it fires about twice a game, mostly on stacks that do not come, and the
     base built the upgrade anyway in most of its episodes. Its effect on falls cannot be told
     from these counts.
   - Kept on judgment (the owner's policy of 2026-12-07): conceptually right, no negative delta,
     within the CPU budget. Self-play win rates were not read.
   - The soldier almost always reads better at the survival step. The demand's place is the alone
     ask, while the garrison holds and the stacks are still out of reach.
   - Next:
     - A read of whether the stacks come (`on_arrival` along `eta`, as `CIV_LOST` is) would make
       the 50 per mille a chance of falling rather than a conditional.
     - The Walls need Masonry: the research side of the fortification is untouched.

**Review** (2026-12-08; adversarial, on code and record). Base master `8e5fa94c`; "as built" is
master with the three commits' code (`c6caca64`), "fixed" adds the two fixes below. Six civs,
Standard, 300 turns; seeds 1-24 for the guardrail, seeds 1-12 with telemetry and a measurement-only
log of every answer of the demand with its city (not committed; on master's games the log alone
leaves every checksum unchanged).

1. **Two findings survived, both fixed.**
   - *The counterfactual played other battles.* Setting the building on the copy
     (`city_set_num_real_building_timed`) runs the rules' guard type change, which makes new
     guard units. A forecast's seed is drawn from its units (`Game::engage_forecast_seed`), so the
     read with the building never played the battles of the read without it, against what
     `FORTIFY_RUNS` claimed. Now the guards take the building's type in place first
     (`oracle::retype_guards`; test `the_counterfactual_keeps_the_guards_units`). 2 of 24 games
     change; firings on seeds 1-12 24 -> 31 (seed 11: 5 -> 12).
   - *The upgrade under way read as none.* `production::guard_upgrade` asked `city_can_construct`
     without `continue`, which refuses a building already in the queue. While a city built its
     upgrade, the demand saw the next one or none, so an endangered city's emergency switch read a
     soldier from `decide`, cleared the queue, and the second ask put the same upgrade back (seed
     11, turn 225: Palisade cleared and pushed again). Now a queued upgrade counts, with the
     production put into it (test `a_queued_palisade_is_still_demanded`). The same games on all 24
     seeds; firings 31 -> 25: six were such re-pushes.
2. **Findings that did not survive.**
   - Determinism: the plots, stacks (`BTreeMap`) and guard buildings (`Vec`) iterate in a fixed
     order, the math is integer, the forecasts never draw on the game's RNG.
   - The copies: `scratch_copy` has telemetry off and no controllers, the `Flood`'s memo is per run.
     The tests check that the game keeps its guards and has no Palisade.
   - Save and resume: the demand keeps no state.
   - The floor test (`now.lost - now.floor`) assumes the guards by the eta read no worse than now.
     The forecast is not strictly monotone, but the test only bounds the cost.
3. **The record, rechecked** (seeds 1-12 unless said; the record was on `1c9c37e0`).
   - *Firings:* as built 24 in 24 episodes, fixed 25 in 25 (22 Palisades, 3 Walls). About two a
     game, as recorded.
   - *Falls within 20 turns of a firing:* 2 of 24 and 2 of 25, both to barbarians, the same two
     cities. One built its Palisade and fell 9 turns later to 4 attackers. The other got its
     Palisade at turn 196, lost it two turns later to a soldier (the emergency switch, on a
     fresh read in which the building no longer won), got it again at 224, built it, and fell at
     turn 239. The record had 1 to barbarians and 2 to civilizations, of 26. On master, the demand logged and not acted on: 43 episodes, 3 fell.
   - *The counted failures it targets, barbarian falls:* telemetry `city_fell` master 44, as built
     46, fixed 45; to civilizations 121 -> 114 -> 114. Seeds 1-24 (`ai_metrics`): barbarians took
     87 -> 89 -> 88, civilizations 295 -> 287 -> 286. They do not move, as the record said
     (40 -> 40).
   - *Guardrail* (seeds 1-24, fixed against master, 8 games identical): turn 100 cities 703 -> 702,
     population 3,144 -> 3,125 (t -1.55), military 2,016 -> 1,990 (t -1.79); turn 200 population
     6,410 -> 6,570 (t +2.21); at the end every total within |t| 0.8. Neutral.
   - *Rush probe* (Hippus, seeds 1-6, fixed against master, 2 games identical): the probe won
     1 -> 1 (the same game), held 34 -> 35 cities, took 28 -> 31 and lost 11 -> 12; the standard
     AI lost 105 -> 101 cities to civilizations and 12 -> 13 to barbarians. Neutral.
   - *CPU* (`perf-ab.sh time`, seed 1, 8 civs, 400 turns, 3 rounds): fixed against master 1.042,
     against as built 0.989. The recorded 1.041 holds.
   - *Calibration:* not recomputed (the per-city-turn log was not kept). The record says the read
     is calibrated at eta 0. docs/CALIBRATION.md says so too, but not for 400+ (56% read, 44.1%
     fell). Its noise count (`lost_with` above `lost` on 66 of 14,517 rows) was made with the
     battles unpaired (the first finding) and was not remeasured.
4. **Decision.** Kept on judgment, with both fixes. The reads are now paired as designed, the
   switch no longer churns, and the games, probe and CPU are neutral. The targeted failures do not
   move, and at about two firings a game they cannot be shown to.

## The military allocator's defence job: the barbarian captures, counted (2026-12-08; Phase 3b review: kept on judgment)

The review of the entry below blocked the keep: the guardrail's cities captured by the barbarians
rose 87 -> 140, and the entry's pairs counted barbarian cities held at turn 200, not captures.
The job is now on `claude/gallant-lovelace-3avf5k` (from `20518bc7`, with the Phase 5b
fortification demand: its counterfactual read is `oracle::lost_changed`, the allocator's keeps
`oracle::lost_with`). Measured with a throwaway switch `ALLOC` (off: the plan made and recorded
with telemetry on, not carried out), so both sides are one binary; removed again.

1. **Why it made sense.** The job and its bound are unchanged (the entry below). The review fix
   of `20518bc7` is in: a city's last soldier stays across the plan's jobs (a plan-wide count of
   the soldiers each source city gave), with a test.
2. **What the games showed.**
   - *The captures from the same positions.* Each seed's game (1-24, the job off) saved at turn
     30, before any send; each save played to turn 200 with the job on and off, rolls 1 and 2
     paired (`ffh resume --reseed K --summary`, whose `player:` watches now count `lost_barb`,
     `taken_barb`, `lost_civ`, `taken_civ` since the fork). 48 pairs, 4 the same game. Summed over
     the six civilizations:

     | from turn 30 to turn 200 | on | off | pairs on more / fewer | t |
     |---|---|---|---|---|
     | cities lost to the barbarians | 184 | 176 | 13 / 16 | 0.5 |
     | cities taken from the barbarians | 165 | 168 | 17 / 14 | -0.2 |
     | cities lost to civilizations | 442 | 466 | 14 / 22 | -1.3 |
     | cities taken from civilizations | 283 | 317 | 17 / 22 | -1.9 |
     | cities at turn 200 | 1,912 | 1,968 | 17 / 20 | -1.5 |

     A pair's difference in barbarian captures is heavy-tailed: one civilization falling apart
     gives 8 or more (seed 1 roll 2: 19 against 11; seed 13 roll 2: 16 against 8; seed 24 roll
     1: 18 against 14).
   - *The falls, followed* (`FFH_TELEMETRY_FILE` on `ffh resume`, new: a save holds no
     telemetry). Of each civilization's cities lost to the barbarians, by what the plan did for
     their owner in the 10 turns before (off: what it would have done):

     | | on | off |
     |---|---|---|
     | cities lost to the barbarians | 184 | 175 |
     | the city at the alarm | 179 | 168 |
     | the city's own job filled (groups sent to it) | 55 | 57 |
     | a group drawn to another city from within 3 plots | 13 | 9 |
     | ... from within 5 plots | 28 | 18 |
     | a soldier drawn out of the city itself | 1 | 0 |

     Nearly every fall came after an alarm at that city, with the job on or not. Falls after
     the city's own job (the bands coming past the forecast's 2 turns) are the same on and off.
     Falls near a group drawn to another city are a few more with the job on (+10 within 5
     plots, of 184), about the whole difference, and small: the plan draws the same number of
     groups on and off (field 635 and 635 unit-turns, gathering operations 604 and 590, garrison
     spares 62 and 48).
   - *The whole-game guardrail on this branch* (seeds 1-24, one binary, the job on against off;
     2 of 24 games the same): cities captured by the barbarians 142 -> 125 (7 more / 9 fewer,
     t -1.0), taken from them 154 -> 141, captured from civilizations 310 -> 360 (16 / 5, t 2.5),
     eliminations 46 -> 46. At turn 200 the civilizations' cities 1,201 -> 1,220, research
     32,326 -> 33,132, gold 37,043 -> 34,298 (t -1.0).
   - *Where 87 -> 140 came from.* Its games are build `5fbe8045` (the run cache), the measured
     build before the rebase onto `1c9c37e0` (a conquered city's guards at 10% HP, a rules
     change). The committed `93ec67c5` plays other games on every seed. Seeds 1-24: `db717bfe`
     87 (played again: the same games as recorded), `5fbe8045` 140 (seed 2: 31, against 5 in
     the base), `93ec67c5` 86 and its base `1c9c37e0` 78 (both played). The rise was one build's draw,
     carried by one seed, and is not in the code that was kept.
   - *Probes* (seeds 1-12, the probe in slot 0 with the job off, the job on for the standard
     AIs against off for everyone; at turn 200):

     | probe | the probe's cities | games more / fewer | its captures from civilizations | the standard AIs' cities | their cities lost to civilizations |
     |---|---|---|---|---|---|
     | Rush (Hippus) | 38 -> 50 | 5 / 2 | 25 -> 33 | 328 -> 312 | 109 -> 115 |
     | Horde (Doviello) | 63 -> 63 | 4 / 3 | 17 -> 26 | 392 -> 380 | 86 -> 104 |

     Captured by the barbarians: 56 -> 62 (Rush), 71 -> 60 (Horde). The probes' captures rise
     in a few games (Rush seeds 2 and 6, +5 each; Horde seed 8, +7) and fall in others (Horde
     seed 1, -4); per seed, t 1.0 (Rush) and 0.9 (Horde).
3. **What it implies.**
   - **Kept, on judgment.** The +60% in barbarian captures is not the job's: from the same
     turn-30 positions it loses 184 cities to the barbarians against 176 (t 0.5), the whole-game
     guardrail on the kept code reads 125 against 142, and the recorded 140 is a pre-rebase
     build's games, 26 of the 53 from seed 2. The falls near groups it drew to other cities
     (+10 within 5 plots) are the one place it could cost cities to the barbarians; they are
     within the noise.
   - **To watch.** Against the probes the standard AIs lose more cities to the probe with the
     job (Rush 25 -> 33 taken, Horde 17 -> 26; in the entry below 48 -> 49 and 20 -> 27): the
     same direction twice for the Horde, not significant either time. From turn 30 the
     civilizations take fewer cities from each other with it (283 against 317, t -1.9), while
     the whole games take more (310 -> 360): conquest moves both ways.
   - **Found.**
     - A guardrail's build must be the commit's: the entry below checked "the kept build plays
       the measured games" on seeds 4 and 7 before a rebase onto a rules change, and every
       game changed after it.
     - The entry's turn-30 pairs counted barbarian cities held at turn 200 (269 on, 285 off):
       holdings, not captures. A capture count needs the city events (`ffh resume --summary`).
   - **Next** (AI_ARCHITECTURE, Build status 3b): the probes' captures with the job, read at
     their firings (which groups the plan drew when the probe struck); a group drawn from within
     a few plots of another of our cities that bands reach past the forecast's 2 turns.

## The military allocator's defence job, bounded (2026-12-07; Phase 3b: kept on judgment)

Corrected 2026-12-08 by the entry above ("the barbarian captures, counted"): the guardrail's
barbarian captures were not explained here, and the firing table counted the captor's defenders.

The entry below this one measured the job and dropped it: its plan cost 9.4-35.9% of the game's
own time, with no bound. This revisit bounds it, tries it in place of the peril rule
(`defend_city`) and ahead of it, and keeps the second on judgment. Base `db717bfe` (the job not
kept), before the rebase onto the city guards after a change of owner (`1c9c37e0`). Since
`5e307b8d` the games end by `VICTORY_MORTAL` at turns 203-249, so the checkpoints are turns 100
and 200. The shared host had 4 CPU slots and was loaded, so every cost is a ratio
within the same game or within a pair.

1. **Why it made sense.**
   - *The job.* It is the same as in the entry below: a city of ours at Layer 1's alarm,
     defended with field stacks, groups of an operation still gathering, and garrison spares
     that stand in it within the forecast's 2 turns, priced by `lost_with`.
   - *The bound, exact.* `lost_with` is never under the floor no defence lowers
     (`oracle::lost_bounds`). So a city whose `lost` is under the floor plus `MIN_GAIN` (16 per
     mille) cannot gain enough from any group. The alarm is `max(BAR, floor + MIN_GAIN)`, and
     `oracle::lost_reaches` prices it first, stopping at that bar.
   - *The order of the screen.*
     1. The struck cities: a ceiling at the bar.
     2. The groups in reach, with only the offered ones flooded. A city with none offered is
        left before any forecast.
     3. The alarm (`lost_reaches`).
     4. `lost_with` with all of the groups.
     5. The prefixes.
   - *Its cost* (`FFH_THREAT_COST=alloc`, seeds 1-6, the plan made before each civilization's
     turn on the base's games):
     - 6.6-12.0% of the game's own time, a median of 6.75% (9.4-35.9%, median 11.6%, before).
     - Each stage, in seconds a game: the approach 0.46-0.70; the struck cities and their groups
       0.13-0.21; the alarm 0.40-1.01; `lost_with` 0.01-0.26; the prefixes 0.05 at most.
     - 0.5-0.9 forecasts a player-turn. The plans of a game's slowest turn took 21-132 ms
       (166-582 ms before).
2. **What the games showed.**
   - *In place of the peril rule* (the first version, not kept).
     - The plan decided for the cities it priced. No other stack was sent to a city it filled,
       and a group it priced with no gain was held. Seeds 1-12: 163 holds, 133 at filled cities
       and 30 at cities with no gain.
     - At 30 send firings (forked, 10 turns, 3 rolls) the city was lost 27 of 90 on and 29 of
       90 off.
     - At 12 hold firings, where the plan sent nothing, the city was lost 22 of 36 on and 18 of
       36 off. The owner's cities changed by -0.19 a firing (t -1.2).
     - The cities it filled read `lost_with` 63, a band's floor at the city, and later fell to
       bigger bands. 19 of 64 cities lost to the barbarians had a hold in the 10 turns before.
     - Its guardrail read more cities lost to the barbarians (87 -> 137). The pairs below show
       that the base's own games read low there, so that rise is not evidence against it.
     - It was dropped on its holds. Bands come in waves past the forecast's 2 turns, and holding
       a stack back on that read saved nothing at its firings.
   - *Ahead of the peril rule* (kept). The plan's groups go to their city one link ahead of
     `defend_city`, which sends the other stacks as before. No group is decided twice, and no
     stack is held back.
   - *The count* (seeds 1-12, telemetry on):

     | the plan | city-turns |
     |---|---|
     | filled to the bar | 179 |
     | short of it | 51 |
     | groups in reach, no gain | 104 |
     | no group in reach | 762 |

     - 546 units were sent. By where the groups stood: field 133, gathering operations 120,
       garrison spares 18.
     - The plan put their arrival this turn for 140, in 1 turn for 85, and in 2 turns for 46.
   - *At its firings.* Thirty firings: every other send episode, spread over seeds 1-12. Of
     these, 20 were filled and 10 short. The groups drawn were field stacks in 19, from a
     gathering operation in 7, and garrison spares (alone or with a gathering operation) in 4.
     Each was forked on the turn before and played with 3 rolls a side.

     | | on | off | on - off (t) |
     |---|---|---|---|
     | the city not the owner's after 10 turns (rolls) | 42 of 90 | 43 of 90 | |
     | the owner's defenders in the city after 10 turns | 3.67 | 3.34 | +0.32 (1.6) |
     | the owner's cities, change over the 10 turns | -0.28 | -0.28 | 0.00 (0.0) |
     | the owner's army, change over the 10 turns | +2.14 | +1.93 | +0.21 (0.5) |
     | the owner's units, change over the 10 turns | +2.40 | +2.16 | +0.24 (0.6) |
     | the city not the owner's after 3 turns (rolls) | 22 of 90 | 23 of 90 | |
     | the owner's defenders in the city after 3 turns | 4.24 | 4.02 | +0.22 (1.4) |

     - The 3-turn rows measure the time to arrive: the firing's turn and the 2 after it, the
       forecast's horizon.
     - In 9 of the 30 firings the branches were the same game in every roll. That was 7 of the
       19 field firings, 2 of the 7 from gathering operations, and none with garrison spares.
       There the plan sent the group the peril rule sends.
   - *Guardrail* (seeds 1-24, against `db717bfe`; 1 of the 24 games unchanged). Summed over
     the six starting civilizations, at turn 200:

     | | base | the job | games more / fewer |
     |---|---|---|---|
     | cities | 962 | 969 | 10 / 6 |
     | population | 5,502 | 5,442 | 9 / 12 |
     | techs | 5,151 | 5,093 | 7 / 13 |
     | research | 30,578 | 24,944 | 7 / 14 |
     | gold | 21,407 | 20,965 | 7 / 14 |
     | score | 195,450 | 193,608 | 8 / 13 |

     - Cities captured from civilizations went from 269 to 297, from the barbarians 113 to 147,
       and by them 87 to 140 (seed 2: 5 to 31). This build was the one before the rebase onto
       `1c9c37e0`; the committed one plays other games (the entry above).
     - Razed 20 -> 27, wars declared 403 -> 353, eliminations 31 -> 36.
     - Techs, the median of the per-seed ratios: 0.993. Research: 0.917.
   - *Barbarian cities held, not captures* (corrected by the entry above: these pairs did not
     count captures, so they did not explain the rise). Each seed's base game was saved at turn 30, well
     before the plan's first sends (turn 52 at the earliest on seeds 1-12). It was played to turn
     200 twice with the job on and twice off. The rolls pair (`--reseed 1` and `2` on both
     sides). 48 pairs, 6 of them the same game:

     | from the base's turn 30 to turn 200 | on | off | pairs on more / fewer | t |
     |---|---|---|---|---|
     | the barbarians' cities | 269 | 285 | 14 / 18 | -1.0 |
     | the six civilizations' cities | 1,963 | 1,918 | 21 / 18 | 1.7 |
     | research | 50,226 | 55,122 | 15 / 27 | -1.3 |
     | gold | 46,034 | 48,932 | 17 / 25 | -1.3 |
     | army | 17,806 | 17,545 | 23 / 18 | 0.9 |
     | wars | 180 | 205 | 18 / 20 | -0.8 |

     - The base's own games read 122 barbarian cities and 30,578 research at turn 200. Their
       rolls from turn 30 read 142.5 and 27,561 for each set of 24 with the job off (134.5 and
       25,113 with it on).
     - So the base's games on these seeds read fewer barbarian cities and more research than
       the same code reaches from the same turn-30 positions. This was read as the
       explanation of the captures; it is about cities held at turn 200, not captures.
     - Seeds 2 and 16, with 5 rolls a side from the same turn 30: the barbarians held 8.8 cities
       on and 9.0 off (seed 2), and 6.6 on and 6.8 off (seed 16). The base's own games held 6
       and 6.
   - *Probes* (seeds 1-12, the probe in slot 0, the job off for the probe's civilization; at
     turn 200):

     | probe | the probe's cities | games more / fewer | its captures from civilizations | the standard AIs' cities | their cities lost to civilizations |
     |---|---|---|---|---|---|
     | Rush (Hippus) | 73 -> 71 | 5 / 5 | 48 -> 49 | 321 -> 309 | 130 -> 133 |
     | Horde (Doviello) | 66 -> 62 | 3 / 6 | 20 -> 27 | 393 -> 394 | 81 -> 86 |

     Cities taken by the barbarians went from 46 to 41 (Rush) and from 43 to 50 (Horde; seed
     11: 10 to 16).
   - *CPU* (seeds 1-24, each seed's base and new games back to back, both played, telemetry
     off).
     - The median per-seed CPU ratio was 1.064 (0.879-1.262); all games, 1.077. The games
       diverge, so the ratio includes their own spread.
     - With the switch off, the measured build played the base's game (seed 7, the same
       checksum). Without the switch, the kept build plays the measured games (seeds 4 and 7):
       true of that build; the commit, rebased onto `1c9c37e0`, plays other games.
3. **What it implies.**
   - **Kept, on judgment.** It is bounded: its plan takes 6.75% of the game's own time, and the
     median game's CPU ratio is 1.064, under the 10% bound. At its firings it loses no more
     cities, and it puts more of the owner's defenders in the city by the forecast's horizon
     (+0.22, t 1.4). The guardrail's rise in barbarian captures was not explained here (the
     pairs counted cities held, not captures); the entry above counts the captures. The switch
     `ALLOC` is removed.
   - **To watch.** From the same positions, research (-8.9%, t -1.3) and gold (-5.9%, t -1.3)
     at turn 200 lean lower with the job, and cities (+2.3%, t 1.7) higher. These are within
     these games' noise, but research falls in both guardrails (-25.5% with the first version)
     and in the pairs.
   - **Not done twice.** Where it sends the group the peril rule sends (7 of 19 field firings),
     the peril rule is not asked about that group. Deciding in place of the peril rule for a
     whole city held stacks back from cities that then fell.
   - **Found.**
     - A whole-game guardrail on seeds 1-24 compares a change's diverged games with the base's
       particular games, which read low in barbarian captures and high in research at turn 200.
       The pairs from the base's turn-30 save (`ffh save --to-turn 30`, then `ai-branch.sh
       --save ... --turns 170 --rolls 2`) compare the change with the base from the same
       positions. They are the check for a guardrail delta that a few seeds carry.
     - The measured build's base output was garbage-collected mid-run (`cache-gc`, 12 outputs a
       profile). A timing run then failed on every base game in 0.1 s with exit code 1, and no
       error showed. Rebuilding the same commit gave the same key.
   - **Next** (AI_ARCHITECTURE, Build status 3b): price on the defence read's shared pass. Price
     the operations already marching and the struck garrisons (`lost_without`). A horizon past
     2 turns needs Layer 1 to see bands in waves.

## The military allocator's defence job (2026-12-07; Phase 3b: the job not kept, the heal split's continuity kept)

Revisited in the entry above: bounded, and kept on judgment ahead of the peril rule.

docs/AI_ARCHITECTURE.md, section 6 and Build status row 3b. The allocator's first job: a city of
ours in danger, defended with groups from elsewhere, priced by Layer 1's `lost` against
`lost_with`. The main operation stays today's single operation. The code as measured is commit
`9acefb65` (`military_alloc.rs`, two throwaway switches `ALLOC` and `SPLIT`; measured before its
rebase, on `84c1fba`).

Setup: seeds 1-12, 300 turns, six civs, Standard, base `84c1fba`. The shared host had 4 CPU slots
and was loaded, so every cost below is a ratio within the same game or within a pair.

1. **Why it made sense.**
   - *Where it came from.* In 46 of 124 lost cities the owner had more strength outside the city
     than the captor had at it (section 6.6). Phase 1c's alarm steps moved defenders and gold, not
     the cities lost. The losses were in cities where both alarms fire, so what fails is which
     stacks go and whether they are enough (the defence step's entry below).
   - *The job.* A city of ours whose `lost` is at or above the alarm's bar (64 per mille,
     `DEFENCE_LOST`) is a job.
     - The groups offered are field armies, groups of an operation still gathering, and garrison
       units above the city's quota. They must stand in the city within the forecast's 2 turns
       (`HOLD_STRIKE_TURNS`).
     - `lost_with` is Layer 1's forecast with those units arriving on the turns the flood gives.
     - The job is filled to the bar with the fewest groups (prefixes 1, half, all), and skipped
       when the best gain is under 16 per mille.
     - The cities most likely lost go first, and a group serves one job.
   - *The count first.* The plan was made in shadow on the base's behaviour: every alarm city
     priced, nothing acted on. Seeds 1-12: 5,685 alarm city-turns, 1,077 of them lost within 10
     turns.

     | the plan | rows | lost within 10 turns | median gain (per mille) | units sent |
     |---|---|---|---|---|
     | filled to the bar | 199 | 53 (26.6%) | 151 | 551 |
     | short of it | 41 | 15 (36.6%) | 109 | 128 |
     | groups in reach, no gain | 1,523 | 189 (12.4%) | 0 | 0 |
     | no group in reach | 3,922 | 820 (20.9%) | 0 | 0 |

     - The units in reach in time were mostly not offered. 18,023 units were in operations
       already marching, 12,328 in the alarm city itself, and 3,316 in the garrisons of other
       struck cities. Field armies had 4,679, gathering operations 2,837, and garrison spares 847.
     - 239 cities fell, not counting Hosts (71 to barbarians):

       | the last alarm in the 10 turns before the fall | falls |
       |---|---|
       | no group in reach | 147 |
       | no gain | 30 |
       | filled | 8 |
       | short | 2 |
       | no alarm | 52 |

     - In 41 of those falls an alarm in the 10 turns before had an offered gain of 16 or more.
       With every unit in reach counted (marching operations and struck garrisons included), it
       was 95. That is the job's reach before it is built: at most 41 falls in 12 games.
2. **What the games showed.**
   - *The wiring.*
     - The allocator ran before today's peril rule (`defend_city`), in the same link of the
       chain.
     - A drawn group decides again each turn. The unit driver does not ask a group walking under
       a mission again. In the first version only 96 of 237 planned groups moved (41%). After the
       fix, 207 of 268 did (77%).
     - Two fixes in the price:
       - The flood's `Reached.turns` is the turn a unit can act from a plot. A defender stands
         in the city on the turn it enters it, `(cost - 1) / moves` (`Flood::arrival`).
       - A city with no defender has no battle to forecast, and the stack walks in. Its refused
         forecast now read as a fall.
   - *At its firings.* Thirty firings: every other of 60 spread over seeds 1-12. Of these, 26
     were filled and 4 short. The groups drawn were from an operation still gathering in 15,
     field armies in 10 and garrison spares in 5. Each was forked on the turn before, played
     for 10 turns, with 3 rolls a side.

     | | on | off | on - off (t) |
     |---|---|---|---|
     | the city lost within 10 turns (rolls) | 27 of 90 | 29 of 90 | |
     | defenders in the city at the end | 6.06 | 5.47 | +0.59 (1.9) |
     | the owner's cities, change over the 10 turns | -0.36 | -0.36 | 0.00 (0.0) |
     | the owner's army, change over the 10 turns | -2.70 | -3.13 | +0.43 (1.0) |
     | the owner's power, change over the 10 turns | | | +2.0 (0.9) |

     - In 7 of the 30 firings the two branches were the same game in every roll: 4 of the 10
       that drew field armies, 3 of the 15 that drew a gathering operation, none of the 5 with
       garrison spares.
     - Two of the field firings traced: the allocator sent the same group that `defend_city`
       sends one call later.
     - Where the games diverged, the city was lost about as often.
   - *Whole games* (telemetry on, both switches off against both on, 11 games compared; seed 11
     is listed under "Found" below).
     - Falls went from 218 to 262, and to barbarians from 64 to 115. Seed 2 alone went from 27
       to 77, 69 of them to barbarians: a barbarian snowball in a diverged game.
     - Without seed 2, falls went from 191 to 185 and to barbarians from 56 to 46.
     - Razes went from 20 to 26.
     - Army-turns idle at war fell from 18.7% to 16.4% (the new `army_job` telemetry, section
       6.6).
   - *Cost* (`FFH_THREAT_COST=alloc`). The plan was made as if acting, before each civilization's
     turn, on the base's games.
     - On seeds 1-6 it took 9.4% to 35.9% of the game's own time, a median of 11.6%. The plans
       of a game's slowest turn took 166-582 ms.
     - It played 0.7-1.5 forecasts a player-turn. In the count, 86% of the cities priced with a
       group in reach ended with no gain.
     - In whole games, which diverged, the median per-seed CPU ratio was 1.136 (15 seeds,
       0.66-3.18).
     - Pricing the alarm first and stopping at the bar (`lost_reaches`) took 7-19% off seeds 1,
       2, 3 and 6 (seed 1: 44.2% to 35.9%) with the same jobs. The numbers above include it.
   - *The heal split's continuity* (`SPLIT`). In one of our cities, a stack whose head unit is
     hurt splits, and the healthy part leaves in a new group. That group was in no operation
     until the next turn's plan (AI_ARCHITECTURE, "Found while refactoring").
     - It now joins the stack's operation, with the stack's saved mission. It fired 194 times in
       11 games.
     - At 24 firings (every other of 48, 10 turns, 3 rolls), the branches were the same game in 10.

       | the owner, a firing | army | units | cities | gold | research |
       |---|---|---|---|---|---|
       | on - off | +0.36 (t 2.1) | +0.42 (t 2.4) | 0.00 | -5.4 (t -1.5) | +4.6 (t 1.1) |

   - *Guardrail, the kept change* (`tools/agents/ab.sh`, seeds 1-24, against `84c1fba`; 1 of
     the 24 games unchanged). Summed over the six starting civilizations, at turn 300:

     | | base | the heal split kept | games more / fewer |
     |---|---|---|---|
     | cities | 1,048 | 1,035 | 7 / 13 |
     | techs | 7,588 | 7,648 | 10 / 12 |
     | research | 55,084 | 52,586 | 9 / 13 |
     | gold | 28,533 | 25,532 | 13 / 9 |
     | score | 198,065 | 198,079 | 12 / 10 |

     - Cities captured from civilizations 373 -> 375, from the barbarians 132 -> 129, by them
       112 -> 113. Razed 39 -> 44.
     - Wars declared 541 -> 582, eliminations 51 -> 58, cities handed to a vassal 19 -> 27.
     - `ai_metrics.py`'s per-player averages fall more (techs 51.4 -> 46.9 at turn 300)
       because they also count the players that joined during the game, mostly small: 206
       against 185 (121 against 104 alive).
   - *Probes, the kept change* (seeds 1-12, the probe in slot 0, at turn 300). The probes play
     the same military code, so the first two rows have the change on both sides. In the last
     two, only the standard AIs have it (the measured commit, `FFH_AI_SPLIT_OFF` naming the
     probe's civilization, the allocator off).

     | probe | the probe's cities | games more / fewer | its captures from civilizations | the standard AIs' cities | their cities lost to civilizations |
     |---|---|---|---|---|---|
     | Rush (Hippus), both | 88 -> 92 | 5 / 6 | 53 -> 51 | 356 -> 335 | 152 -> 172 |
     | Horde (Doviello), both | 63 -> 92 | 9 / 2 | 28 -> 41 | 456 -> 434 | 119 -> 136 |
     | Rush, the standard AIs only (11 games) | 81 -> 80 | 5 / 4 | 50 -> 51 | 325 -> 303 | 145 -> 158 |
     | Horde, the standard AIs only | 63 -> 74 | 7 / 3 | 28 -> 32 | 456 -> 446 | 119 -> 144 |

     - With both switches off the measured commit plays the base's game (seed 1, the same
       checksum).
     - In the Rush row with the standard AIs only, seed 2 ended at turn 285 in a standard AI's
       conquest; the row counts the other 11 games. At turn 200, with all 12 games, the probe
       held 70 -> 70 cities and took 41 -> 46.
     - Against an unchanged probe, the standard AIs lost 13 and 25 more cities to civilizations.
       The probe took 1 and 4 of them, so most went to the other standard AIs.
     - Cities captured between civilizations rose from 189 to 219 in the Horde's games. In the
       guardrail they were flat (373 -> 375).
     - The heal split keeps more of an operation pressing, on every side.
     - The Horde's cities moved by 11-29, within what these 12 games showed for earlier changes
       (63 -> 82 for the defence step below). The Rush did not move.
   - *CPU, the kept change* (seeds 1-12, each seed's base and new games back to back, both
     played, telemetry off).
     - The median per-seed CPU ratio was 0.958 (0.60-1.09). The games diverge, so the ratio is
       the games' own spread. On seed 6 the game is the same, and the ratio is 1.002.
     - The median game: 100.9 ms of CPU a turn for the base, 92.6 ms with the change.
     - Slowest turn (wall clock on the loaded host): 1.0 s for the base and 0.7 s with the
       change, the median game; the worst 2.65 s and 1.89 s.
3. **What it implies.**
   - **The job, not kept.** Its plan costs more than the 10% bound, and no bound was built, so
     it cannot be kept on judgment (CLAUDE.md, "AI changes"). Placed ahead of `defend_city`, it
     mostly sends what `defend_city` sends, and what only it reaches did not change the cities
     lost at its firings. A bound would buy a second defence rule beside the first. The code was
     reverted.
   - **Where the falls are.** 147 of the 239 falls had no group to offer within 2 turns. For
     those, placement within the forecast's horizon has nothing to move. What is left is the
     garrison the city trains and keeps (production, 5b), or a stack 3 or more turns out,
     beyond the horizon.
   - **The right version** (AI_ARCHITECTURE, Build status 3b, next steps):
     - Replace `defend_city`; do not run ahead of it. One rule then sends the defence, and the
       comparison is the allocator's groups against the peril rule's.
     - Price on the defence read's shared pass (`oracle::defence`, 8% of the game's own time).
       Do not forecast again per job.
     - Price the operations already marching and the struck garrisons (`lost_without`). They
       hold most of the strength in reach.
   - **Kept.**
     - The heal split's continuity, without its switch. It fixes a defect found in 3a, and at
       its firings the owner keeps more of its army. It costs no CPU, and the guardrail and the
       probes stay within their noise.
     - To watch: against both probes the standard AIs took more cities from each other.
     - The `army_job` telemetry (6.6: army-turns by job, at war or not).
   - **Found.**
     - `ffh save --to-turn T` saves turn T played, so a fork at the firing's own turn has made
       the decision in both branches. The first 16 forks of the allocator were the same game on
       both sides for this reason. The tools' docs now say so (docs/AI.md, "Forks").
     - Seed 11 panicked at turn 259 with the allocator on, a dangling unit id in caravan
       movement (`player_move_caravans` → `unit_set_xy` → `unit_is_cargo` after a city
       acquisition by a Mirror-cast caravan). The base build hit a crash in caravan movement
       on seed 11 of the Horde probe (an entry below); the rules engine's, not the AI's.

## City guards after a change of owner (2026-12-06; a rules change, and the AI's head count kept)

The owner answered the two rules questions of "The undefended barbarian falls, counted" (below):
soldiers do not fight in the guards' squad (no change); a city that flips (a culture revolt, a
spell, a new civilization) gets its full squad whole, a conquered one gets it at 10% HP
(`GUARD_CONQUEST_HP_PERCENT`), and a mustered guard comes at 25% HP (`GUARD_MUSTER_HP_PERCENT`)
and heals once the siege ends (docs/SIEGES.md, "A change of owner"; docs/PORTING.md). After
review (2026-12-07, below): a hand-over passes the old squad on as it stood **(default)**, and a
new squad is made without a move's effects. The AI's change that came with it:
`production::guard_counts`, a guard counts as a defender by head only at half its HP or more.

Setup: seeds 1-12, 300 turns, six civs, Standard, telemetry on (the `acquire` events), base
`84c1fba` (no guards after a change of owner), "rules" (the rules change alone) and "final" (with
the head count). Paths from the telemetry's `how`: a conquest (by a civilization of a
civilization's city, of a barbarian city, or by the barbarians), a hand-over at the capture (Give,
Form, Gift, a crusade's return: a trade in the same turn from the conqueror), a trade between
civilizations (deals, gifts, vassal transfers, crusades, cards), and a change with neither
(culture revolts, spells, events, new civilizations), from the barbarians or between
civilizations. "Fell again": the city changed owner again within 6 (20) turns; its hand-over at
the capture does not count.

| path | base: kept, fell in 6 (20) | rules | final |
|---|---|---|---|
| conquest, civilization of a civilization | 118, 6 (10) | 122, 10 (23) | 104, 6 (15) |
| conquest of a barbarian city | 44, 4 | 52, 1 | 34, 1 |
| conquest by the barbarians | 64, 18 | 59, 13 | 34, 3 |
| hand-over at the capture | 9, 2 | 7, 2 | 8, 2 |
| trade between civilizations | 39, 0 (2) | 39, 0 (1) | 40, 0 (3) |
| no conquest, no trade, from the barbarians | 26, 10 (11) | 29, 0 (5) | 20, 0 (1) |
| no conquest, no trade, between civilizations | 42, 2 (3) | 62, 0 (4) | 61, 1 (2) |

(Razed at once, not counted as kept: base 20, rules 15, final 17.)

1. **Why it made sense.** The rules change answers the 16 cities of the earlier count that
   changed owner without a conquest and fell back within 6 turns without guards: here 10 of 26
   cities revolting in from the barbarians fell back to them within 6 turns at the base, none of
   29 with a whole squad. A conquest's squad at 10% HP gives the AI's head count (`garrison().0`,
   the garrison quota in `units::garrison_unit`) 5 defenders where it had 0: `GarrisonFill` no
   longer fired on a city just taken, the quota looked met, and the conquering soldiers walked
   on. With the rules change alone, a civilization's conquest fell again within 20 turns 23 times
   of 122 (19%), against 10 of 118 at the base.
2. **What the games showed.** With the head count, a guard under half its HP adds its power (as
   before, scaled by its HP) but no head, so a conquered city counts no defender for about 2
   turns out of siege: the conquering unit holds it and the city trains a defender first, as it
   did with no guards. Conquests that fell again: within 6 turns 10 of 122 -> 6 of 104, within 20
   turns 23 of 122 -> 15 of 104 (19% -> 14%; the base, with no guards, 8.5%). Garrison picks did
   not rise (production `garrison` 345 -> 342, the governor's 1,915 -> 1,767 in diverged games).
   The barbarians took fewer cities in the final games (65 -> 38; on seeds 1-24 without
   telemetry, base 112 -> final 83), but one seed of the rules run had 25 of its 65, so that
   count is noisy at 12 games. The guardrail at 100/200/300 (cities, population, techs, military)
   moved within the seeds' spread.
   - *CPU* (seeds 1-24, telemetry off, base and final back to back on one CPU slot each): the
     median of the per-seed ratios is 0.970 (median game 27.7 s -> 29.3 s of CPU, 92 -> 98 ms a
     turn; all 24 games 779 s -> 756 s).
   - *Stress*: `ffh-stress run`, seeds 1-4, 150 turns, the rules' bookkeeping cross-checked every
     turn (`FFH_STRESS_CHECK=1`, the guards' invariants included): no failure.
   - *Probes* (docs/PROBES.md; the probe in slot 0, seeds 1-6, 300 turns, the rules change alone
     against the final, so only the head count differs). Rush (Hippus): it won 4 of 6 against
     the standard AI with the rules alone and 0 of 6 with the head count (sign test p 0.125;
     share at 300 2,465 -> 1,082, t -1.85); it took 43 cities (31 from civilizations) -> 30 (25)
     and lost 14 -> 22. Horde (Clan of Embers): share 2,378 -> 2,269 (t -0.20), wins 3 -> 4 of
     6, cities taken 33 -> 42, lost 14 -> 15. The probes play the same head count in their own
     conquests, so the Rush result mixes its victims holding better with its own conquering
     units staying behind; the two are not separated here.
3. **What it implies.** Kept. A conquered city's soldiers still leave once its guards are at half
   HP and the quota counts them, so a city taken at the front is held by guards at half strength
   for a few turns: 15 of 104 still fell again within 20 turns, against 10 of 118 when a
   conquered city had no guards at all. A garrison quota read from the city's danger and the
   guards' HP (Layer 1's `lost` for the city as it stands) is the general version; 3b's allocator
   is where it belongs.

**After review (2026-12-07): two rules fixes, re-counted.** The review found two holes in the
rules as measured above. (1) The new owner's guards were created as moving units, ahead of
`plot_set_owner`'s FFH2 rule that kills the old owner's enemy units in a revolted city: in a
culture revolt to an enemy (every barbarian city that revolts to a civilization with its
garrison inside) the first guard withdrew the old owner's soldiers to the next tile, so the city
started besieged by its own former garrison and its guards could neither heal nor muster; it
also captured workers and charged war weariness. A guard is now made without a move's effects.
(2) Every hand-over gave a whole squad, so a conqueror could Keep a city (10% guards) and pass it
on at once by Transfer to vassal, Liberate or a deal, and the receiver got a whole squad; a
besieged city with no guards was restocked whole the same way. A hand-over now passes the old
squad on as it stood (each guard with its damage, the muster's progress; no guard made, none
healed). The same seeds and setup with both fixes ("fixed"; "final" as above):

| path | final: kept, fell in 6 (20) | fixed |
|---|---|---|
| conquest, civilization of a civilization | 104, 6 (15) | 99, 6 (14) |
| conquest of a barbarian city | 34, 1 | 33, 1 |
| conquest by the barbarians | 34, 3 | 37, 4 |
| hand-over at the capture | 8, 2 | 5, 2 |
| trade between civilizations | 40, 0 (3) | 40, 0 (3) |
| no conquest, no trade, from the barbarians | 20, 0 (1) | 21, 0 (1) |
| no conquest, no trade, between civilizations | 61, 1 (2) | 61, 1 (2) |

(Razed at once: final 17, fixed 15.) Every path moved within its noise; a civilization's
conquests that fell again within 20 turns stay at 14%. The fixes are rules fixes, not tuned on
these counts: the counts show the AI change still does its job under them. The telemetry's `how`
names only conquest, trade or neither, so a hand-over and a vote's or card's flip with the trade
flag share the "trade" row. Each fix has its situation test in `crates/ffh-core/tests/guards.rs`
(`a_new_squad_arrives_without_a_moves_effects`, `a_hand_over_passes_the_squad_on_as_it_stood`,
`a_hand_over_neither_restocks_nor_heals_the_squad`). Guardrail and CPU on seeds 1-24 (telemetry
off; base `8eabc88c`, the branch's base with only docs after `84c1fba`, and the fixed build back
to back on one CPU slot each): cities, population, techs and military at 100/200/300 moved within
the seeds' spread (cities 4.5/4.9/5.4 -> 4.6/5.0/5.4, military 13.4/22.5/37.6 ->
13.1/22.5/37.4); the barbarians took 112 civilization cities -> 89. The median of the per-seed
CPU ratios is 0.966 (median game 32.1 s -> 32.7 s of CPU on a busier host than the first pair,
107 -> 109 ms a turn; all 24 games 906 s -> 855 s), within the 10% rule.


## The turn-time budget, timed and met (2026-12-07; Phase 0, open question 3; kept)

docs/AI_ARCHITECTURE.md, open question 3 (the budget the owner adopted on 2026-12-06) and
docs/PERF.md, "Done (December 2026): the turn-time budget". Speed-ups only: the same games.
Timing: `ffh stats`, seeds 1-24, Standard, 6 civs, 300 turns, Quick, telemetry off, base and
change of a seed back to back, one CPU slot each (load 4.0-8.9, median 7.9), in CPU time (the
games now report each turn's); H1 (seed 3, Huge, 18 civs, 300 turns) by `ffh autoplay`, back to
back. Base: master `84c1fba` with the CPU instrument.

1. **Why it made sense.** The base, timed alone against the budget: Standard 92.7 ms of CPU a
   turn (median game; budget 100 ms) and a slowest turn of 664 ms in the median game (1 s), but
   2.49 s at worst (2 s; 8 of 24 games had a turn over 1 s); H1 947 ms a turn (1 s), but a
   slowest turn of 12.0 s and 1-2 turns over 5 s (5 s, none). A profile of the slowest Standard
   game (seed 9) put 46% of its CPU in the field rule's waves forecasts and 40% in battle plans;
   of those, the copies of the game a plan with summons plays them in, and their drop, about 25%
   (most of it every plot's heap vectors cloned and freed), each fighter's battle spells 13%
   (every spell scanned), and a second look with more runs that made every plan again.
2. **What the games showed.**
   - *The changes*: the map's plots copied on write (a copy of the game shares the plots it does
     not change), the waves' two looks in one call (the plans made once), the battle spells,
     the promotions' battle values and the upgrade classes listed at load, and the movement
     specialty's test reading the plot's owner first.
   - *Standard*: game CPU, change / base, median of the 24 per-seed ratios 0.774 (0.56-0.95;
     0.730 in all); CPU a turn 88.9 -> 69.7 ms in the median game; slowest turn 678 -> 289 ms in
     the median game, 2.79 -> 0.58 s at worst; games with a turn over 1 s 6 -> 0 (this session).
   - *H1*: 280.8 -> 206.7 s of CPU (0.736), 933 -> 686 ms a turn, slowest turn 12.0 -> 3.8 s,
     turns over 5 s 1 -> 0, over 1 s 143 -> 101.
   - *The same games*: the `ffh stats` output other than its timings identical on all 24 seeds,
     and the H1 game identical turn by turn (units, cities, checksum, every crusade).
   - *The worst turn left* (H1 turn 178, 3.8 s; 4.6 s of wall clock in the base) is the rules':
     the Sundering's birth of a civilization from released cities (52% of the turn) and an AI's
     change of state religion (20%), both through the game-wide plot-group update (53% of the
     turn); the forecasts are 3% of it.
3. **What it implies.** The budget holds with room: 30% on Standard (69.7 of 100 ms), about 30%
   on H1's turn and a quarter of its slowest turn. Layer 1's estimates and the attack estimate
   can be paid from that room, under the 10% rule. The next costs are the defender's squad pick
   (it builds the attackers' fighters and pairs again for each squad it tries; 17% of seed 9's
   samples), path searches (17%), and on large maps the game-wide plot-group updates, which a
   change of hands or of religion runs once per city or player. The browser client is not
   measured.

## Extension points for content and probes (2026-12-07; Phase 8, a refactor: the same games)

docs/AI_ARCHITECTURE.md, section 8 and Build status row 8. Content (the civilizations, the leader
traits, the great-person cards, the world spells and rituals, the Lanun and Khazad, the sea ice)
and the probes now enter the generic AI only through `crates/ffh-ai/src/ext.rs` (docs/AI.md,
"Where content and probes enter"). Base `84c1fba4`. Seeds 1-12, 300 turns, Quick, Standard, six
civs, telemetry off; the four probes on seeds 1 and 2 in slot 0 (`--civ CIVILIZATION_HIPPUS`,
`FFH_AI_PROBE_<P>_ONLY=HIPPUS`) and on seed 3 for every civilization (`ALL`).

1. **Why it made sense.** Content reached into the central modules from everywhere, so a new
   civilization, card or probe meant one more conditional there (R5), and nothing recorded when
   a probe or a trait set a decision aside. Recounted on the base (code lines of a generic module
   naming a content or probe item, by path or by an imported name; tests apart): 84 lines in 17
   modules into the content modules (`production.rs` 15, `units.rs` 12, `lib.rs` 10,
   `diplomacy.rs` and `empire.rs` 7, `magic.rs` 5, `casting.rs`, `raid_wars.rs` and `research.rs`
   3, ...) and 22 lines in 9 modules into the probes (`production.rs` 6, `governor.rs` 5,
   `diplomacy.rs` 4, ...). Section 1.3 had 74 in 18 by module path alone.
2. **What the games showed.**
   - *The move.* 61 lists in five kinds, each a `const` slice of function pointers read by one
     function: 4 job generators, 7 demand generators, 20 decision overrides (`Override { value,
     why }`), 10 executors, 20 value terms, and the probe intent. Every list keeps the order of
     the calls it replaced (the nine card batches' turns, `civs` before `traits` in a chained
     value, the first content demand that the governor does not build). Two sums changed their
     order, exactly (integers): `magic::school_tech_value` is added before the chained tech terms,
     and the summon factor is a product fold from 1/1. After the move: 5 lines in 2 modules name
     content (the raiding walk housed in `traits.rs`, below) and none names a probe.
   - *The same games.* All 24 games are the same. The `ffh stats` output (its timing fields
     aside: `setup_ms`, `ms_per_turn`, `slowest_ms`) is identical, and so is the save's sha256 at
     the end (turn 300; seed 2 ends at 243, so turn 242) on the 12 standard seeds and the 12
     probe games, and at turns 100 and 200 on the 12 standard seeds (48 save pairs). The sync
     checksum agreed too, but it is weak (64 of the 94 saved ones end in `00`) and decided nothing.
   - *Telemetry on plays them too.* `FFH_TELEMETRY=1` (seeds 1 and 2, the four probes on seed 1):
     the `ffh stats` output without its telemetry section is the base's.
   - *Firings* (the new telemetry decision `override`: the point as the choice, the reason as the
     rule; the same runs). A standard game: `civic_cadence` 199-256 (a Spiritual leader's review,
     every time it is consulted), `raid_wars` 28-45 (Raiders, Aggressive). The probes, seed 1:
     Rush `garrison_quota` 26,357, `military_build` 312 (311 army, 1 building), `settlers_allowed`
     198, `peace` 197, `war` 188, `keeps_army` 87, `accept_peace` 27, `research` 12; Horde
     `military_build` 213, `war` 171, `keeps_army` 166; Turtle `garrison_quota` 36,621, `war` 299,
     `small_army` 278, `keeps_garrison` 204, `peace` 153, `keeps_army` 142, `military_build` 70;
     Expand `garrison_quota` 3,989, `settler_limits` 570, `war` 389, `site_min_value` 344,
     `empire_cities` 154, `peace` 65. Each counts the times a point was asked and the probe or
     trait answered, not departures from the standard AI: some answers equal the standard (the
     Rush's quota of 1 in a city that needed 1), and `raid_wars` and `keeps_garrison` are asked
     before the other tests of their decision. (These figures were taken before the review fix
     that asks the production ladder's `garrison_quota` only for an ungoverned city; a governed
     city had asked it there and again through its governor.) Most come from slot 0; the rest from a Hippus player created later in
     the game (from turn 158-176), which the probe's variable names too.
   - *Cost.* User and system CPU of the fresh 300-turn `ffh save` runs (not cached), the base and the
     change of each game back to back in one CPU slot, alternating which went first: the median
     of the 24 per-game ratios is 0.967 (0.864-1.167), 709 s against 682 s in all. No rise: the
     calls through a slice of function pointers cost less than the host's noise.
3. **What it implies.** A new system enters through these lists (a job, a demand, an override
   with its reason, an executor, a value term), not through the central modules, and every
   answer it gives is counted at its point (answers, not departures: filtering them by whether
   the value differs from the standard is left for when a question needs it). Reordering a list is a behaviour
   change, as reordering the ladder is (section 7.2). The garrison quota is consulted per city
   and per call, so the Rush and the Turtle add 26-37 thousand `override` events to a game's
   events file (`FFH_TELEMETRY_FILE`); counted, not trimmed. Left: the raiding walk
   (`traits::raid_spot`, `raid_walk`, `raid_spot_tag`, `raid_set_out`), generic code that
   `diplomacy::declare_raid` and `raid_wars.rs` call, a pure move to `raids.rs`; the strike bar
   (`campaign::bold_striker`), an override to register with Phase 3b's `campaign.rs`; and 142
   entity names in 15 generic modules (docs/ENTITIES.md, "Coverage").

## The defence step on Layer 1's `lost` (2026-12-06; Phase 1c, section 4.5: the read bounded, the step not kept)

docs/AI_ARCHITECTURE.md, 4.5 and Build status row 1c. Three readers pick the defender together,
and all three read `oracle::garrison_endangered`:
- the emergency switch (`production::emergency`);
- the ladder's garrison step (`production::decide` step 1);
- the governor's garrison step (`governor::decide` step 1) and its yield (`defender_first`).

This entry re-expresses all three on Layer 1's `lost`, comparing the soonest strike's eta with
the turns to train a defender, once the estimate's cost had a bound.

Setup: seeds 1-12 / 1-24, 300 turns, six civs, Standard, telemetry off, base `f3bb2c9`. The
shared host was loaded (4-8 on 4 slots), so every cost below is a ratio within the same game or
within a pair.

1. **Why it made sense.** On fresh seeds, `lost` was the better alarm at today's rate within 2
   plots (the peril gate's entry below). It was not moved there for two reasons: the three
   readers pick the defender together, and the estimate computed every turn cost 1.71 times the
   game's CPU.
   - *Where the cost was.* Measured with `FFH_THREAT_COST=oracle ffh bench`: Layer 1's estimate
     of every city before each civilization's turn, in the same games. It cost 0.694 of the
     game's own time (median of the per-seed ratios; 472 s against 502 s in all).
     - 54% of it (257 s) was copies of the game, which battle plans with summons or on-kill units
       play in. Each forecast kept its own memo of 2 copies, and the waves' plans thrashed it.
       Seeds 1 and 9, with Ravenous Werewolves, were the worst.
     - The bands' forecasts took 356 s; a union of one band's stacks took 22-35 ms.
     - The approach baseline took 0.2%. The floods for the stacks and the reinforcements took
       little.
     - Almost nothing repeats across turns (the forecast seed holds the turn), so a memo across
       turns saves nothing. Within one pass, 45-63% of the copies had been made before.
   - *The bound.*
     - The copies of a pass are shared (`ForecastCopies`: at most 8 kept, the least recently
       used dropped; the answers are the same). The estimate of every city fell to 0.303 of the
       game's own time (0.21-0.36). Copies made fell from 18,235 to 5,111 on seeds 1, 4, 6
       and 9.
     - The read the step needs is `oracle::defence`. It computes only what decides the bar:
       - No forecast when the approach decides it: `lost` at a fall of 0 is at or above the
         bar, or `lost` at a fall of 1000 is under it.
       - No forecast when the eta is not before the turns to train.
       - Otherwise, the garrison as it stands (no reinforcement), on 10 runs (`DEFENCE_RUNS`),
         stopping at the first forecast that reaches the bar (`forecast::HoldAsk`).
     - Read once per player-turn for every city, it costs 0.083 of the game's own time
       (0.038-0.206; 0.119 in all). The slowest turn of the median game is 207 ms and the worst
       0.98 s (`FFH_THREAT_COST=defence`). The same read on 40 runs costs 0.128.
   - *The estimator is unchanged.* Measured on fresh seeds 701-712, replayed on this base:
     53,301 city player-turns with a stack in reach, 4.47% of them lost within 10 turns.

     | `lost` | skill | AUC |
     |---|---|---|
     | as built | +0.140 | 0.793 |
     | refitted on seeds 1-9, 40 runs | +0.139 | 0.794 |
     | refitted on seeds 1-9, 10 runs | +0.138 | 0.793 |

     At the bar, 10 runs and 40 runs give different answers on 66 of 34,479 city player-turns
     (seeds 1-9) and on 103 of 53,301 (seeds 701-712).
2. **What the games showed.**
   - *The alarm.*
     - The rule fires when the city has no defender. It also fires when `lost` is at or above
       64 per mille and the soonest stack's eta (a civilization's or a band's) is before the
       turns to train the city's defender. Otherwise the city waits, which is fine when a
       defender started a turn later still stands in time.
     - The bar was fitted on seeds 1-9 at the rate of today's switch (within 2 plots).
     - A band next to the city that the forecast says cannot take it reads 63 (`BAND_LOST`).
       So a bar of 63 or less fires on 23% of the rows. The rate within 3 plots (16%) falls
       inside that cluster at 63, so one bar serves all three readers.
     - On seeds 701-712 (40 runs; the 10-run read as built fires on 6,312 rows, is right on
       18.8% of them and precedes 259 of the losses):

       | alarm | alarms (share of rows) | right | losses with an alarm in the 10 turns before |
       |---|---|---|---|
       | the step | 6,402 (12.0%) | 18.9% | 259 of 308 |
       | today's switch | 6,062 (11.4%) | 20.5% | 256 of 308 |
       | the step without the eta test | 6,746 | 18.6% | 260 of 308 |

   - *The wiring* was behind a throwaway switch, since removed.
     - The emergency switch read the alarm only where it could change what follows. A city
       already training a fighter, with no muster pick to drop, kept its build.
     - The ladder's step 1 fired when the city had no defender, or on the alarm with soldiers
       under the quota plus 2.
     - The governor's step 1 and `defender_first` fired when the city had no defender, or on
       the alarm.
     - A per-player-turn memo held the approach baseline and the turn's forecasts. Its key was
       every unit's plot, the wars and the cities. It was exact: a save resumed with a fresh AI
       plays the same.
   - *At its firings* (seeds 1-6, the step's own games).
     - The two rules disagreed on the emergency switch's rows: the step alone fired on 477 and
       today's rule alone on 2,448. Most of the latter were a band next to a city that the
       forecast says holds.
     - I forked 94 of these firings at the start of the turn: no fighter in training, spread
       over each game, 10 turns, 6 rolls a side (`tools/ai-branch.sh --rolls 6`).

     | | firings | city lost within 10 turns (rolls, on / off) | defenders at the end | the owner's army | gold |
     |---|---|---|---|---|---|
     | the step alone fires | 48 | 22 of 288 / 22 of 288 | +0.37 a firing | +2.7 a firing | -23 a firing |
     | today's rule alone fires | 46 | 15 of 276 / 12 of 276 | -0.33 | +0.1 | +7 |

     Where the step adds an alarm, it trains defenders and spends gold on them, and the city is
     lost as often. Where it drops one, the city is lost about as often.
   - *Guardrail* (`tools/agents/ab.sh`, seeds 1-24, against `f3bb2c9`):
     - Cities captured from civilizations: 373 -> 373. By the barbarians: 112 -> 112. From
       them: 132 -> 133.
     - Cities razed: 39 -> 26. Wars declared: 541 -> 531. Eliminations: 51 -> 47.
     - Military at turns 100 / 200 / 300: 13.4 / 22.5 / 37.6 -> 12.1 / 23.1 / 42.0.
   - *Probes* (seeds 1-12, the probe in slot 0). These 12 games do not settle either probe.
     - The Rush (Hippus) held 88 -> 56 cities at turn 300: fewer in 8 games, more in 3. Cities
       captured from civilizations in its games: 244 -> 245.
     - The Horde (Doviello) held 63 -> 82: more in 6 games, fewer in 2. Captures: 189 -> 195.
   - *Cost.*
     - Shadow mode: a throwaway mode that made the step's reads where the step makes them but
       did not act on them (identical checksums). Game CPU was 1.17 times the base (median of
       the per-seed ratios, 1.02-1.54; +26% in all). The slowest turn of the median game went
       from 0.58 s to 0.89 s. That is twice the pass's 8%.
     - A game makes 18,700-23,200 reads (seeds 1, 5 and 11), and the approach baseline is
       rebuilt 2,700 times (0.7-1.1 s).
     - Each read makes its own copies of the game: 1,357 on seed 1, against 1,258 for the
       whole pass on seed 1 with the copies shared. The game changes between the readers, so they cannot share
       one `ForecastCopies`.
     - Acting, in games that diverged: 1.18 (0.68-3.13).
3. **What it implies.**
   - **The bound.** A gate can read `lost` once a player-turn for every city within the 10%
     bound (8% median, `oracle::defence`). Read separately at each decision, as this step reads
     it, it costs 17%. Two ways to wire it within the bound:
     - The readers share one pass a turn. Compute every city's alarm once, at the emergency
       switch, with the copies shared. The later readers take those answers while the state
       they read is unchanged, under the memo's key.
     - Fewer readers.
   - **The step, not kept.** At its firings the step moved defenders and gold, not the cities
     lost. That is the peril gate's result again: the losses are in cities where both rules
     fire. What fails there is the defence that follows (which stacks go and whether they are
     enough, the allocator's `lost_with`, section 6), not the alarm.
   - **What stays.**
     - The estimate (ledger only) and its shared copies.
     - The bounded read, as an instrument.
     - `FFH_THREAT_COST=oracle` and `=defence`.
     - Today's `garrison_endangered` in all three readers.

## Civics by what they do (2026-12-06; Phase 4b, civics; measured, not kept; Military State's outright kept)

**Since:** kept one option at a time from 2026-12-07 ("Civics one option at a time", above).

docs/AI_ARCHITECTURE.md, Phase 4b, civics. `empire::civic_value` rests on the XML `iAIWeight` a
city and on hand constants (a commerce at 4 or 9 points, a gold of upkeep at 15 or 40, a food at
20, a yield modifier at 3 points a percent per ten citizens, a free specialist 30 a city, a happy
point 20 a city), and Military State wins its option outright while its commissions save gold
(`COMMISSION_OUTRIGHT`), because without it the Labor civics' XML weights outbid the saving (the
entry "Military State without its outright, the commerce term fixed", below). The attempt: derive
every term from the rules, then drop the outright. Seeds 1-12 (Quick, Standard, 6 civs, 300
turns) with a throwaway build that, at every civics review, asked the review both ways (the old
value and the derived one) and again with each term left out. The code is not on master; it is
described here so that a later attempt can start from it.

1. **Why it made sense.** Counted on the base games: 2,961 reviews in 128 civ-games, 485
   revolutions. The outcome rested on the XML weight in 1,719 reviews, on the leader's favourite in
   339, on the hysteresis in 336, upkeep and maintenance 230, the outright 140, food 139, commerce
   88, military production 20, happiness 19, production 2. The XML weight decided more than every
   rule-based term together, and the rules' own terms used scales that did not agree: a raw
   commerce 9 points on an improvement, 4 from a percentage, a gold 15, a food 20 against about 2
   a food a turn in the derived building points. The outright decided 140 reviews in 33 civ-games
   (saving quartiles 15 / 55 / 136 points, at most 300); without it Military State lost to Caste
   System (124, by a median 1,572 points against a saving of 990), Apprenticeship (12) and Guilds
   (4).
2. **What was derived.** Civic points as building points over 10: a hammer a turn 15, a commerce
   7, a gold 8 (16 strained: the building scale's gold), a beaker 9, a culture point 4; food,
   happiness, health and culture through the derived building points (`food_points`,
   `happiness_points`, `health_points`, `victory_culture_points`). City by city: the improvements
   each city works, the yield modifiers on its base yields (the capital's too), the food its
   citizens eat, Conquest's food surplus into the unit a city trains, the hammers military
   production adds to the unit a city trains, the commerce percentages on its base commerce, the
   specialists' extra commerce, happiness and health (largest cities, state and other religions,
   buildings, features, garrison), free specialists and the specialists a civic makes valid (the
   city's worst jobs swapped while its food holds). For the empire: upkeep and the maintenance
   change at the gold weight, the trade routes a civic adds only while the routes fill their limit
   (counted whether or not they did, Agrarianism -> Foreign Trade took 1,252 reviews), the foreign
   routes a no-foreign-trade civic closes, worker speed as the hammers of the workers it saves
   over the horizon. A held civic counted what dropping it would cost. Kept as judgments: the XML
   weight for a council's membership civic, the leader's favourite, free experience and war
   weariness. On the base games 1,836 of the 2,961 reviews would end differently, in all 128
   civ-games: Agrarianism kept -> Conquest 719, Religion -> Nationhood 613, Agrarianism -> Foreign
   Trade 463, Religion -> Consumption 453, City States -> God King 410, City States -> Aristocracy
   199, Apprenticeship -> Military State 154. Prices seen: Agrarianism's food a median 0 (cities
   capped), its production -60; God King's +50% capital production 90-105 against City States'
   maintenance about 38; Caste System's workers 110-170, its specialists 150 to over 1,000.
3. **At the firings.** Save/resume forks the turn before the first changed choice of each
   civ-game, 30 turns on, the derived values on for that civ (everyone else on the old values)
   against off; 110 of 128 forks reproduced. On minus off per fork, over 10 turns: production
   +1.01 a turn (t 4.2), culture +1.00 (t 2.0), maintenance +0.30 (t 3.5), food surplus -0.35
   (t -4.2), research share -1.35 points (t -3.8), beakers -1.58 (t -2.6), soldiers +0.19 (t
   3.2). Over 30 turns: production +1.17 (t 4.9), culture +1.13 (t 2.0), buildings +0.57 (t 3.0),
   gold rate +0.20 (t 1.4), research share -1.9 points (t -3.8), techs +0.03 (t 0.3), population
   -0.18 (t -2.6), food surplus -0.21 (t -2.2). By kind: Religion -> Nationhood (24 forks)
   population +0.18 (t 3.0); Agrarianism -> Decentralization (12) food -0.51 (t -3.2); City
   States -> Despotism and others (9) production +2.0 (t 3.2), research share -3.4 points. Over
   30 turns it looked like a fair trade of a little food and research for production and culture.
4. **The guardrail: what 30 turns did not show.** Every civ on it, `ab.sh` seeds 1-12: at turn
   200 population -32% (t -3.1), techs -13.5% (t -2.7), power -28% (t -5.3), wars declared +45%
   (t 2.4), civs eliminated 2.25 -> 3.50 a game (t 2.3); seeds 13-24 at turn 300 techs -22% (t
   -3.4), population -33% (t -3.2), wars +89% (t 6.0). Three causes found:
   - **The government decides who runs the cities.** Under City States and Aristocracy
     (`governed`) every city has a governor; under Despotism and God King the AI runs its cities
     by hand (`governor::wants_governors`). The XML weights (City States and Aristocracy 300 a
     city, God King -300, Despotism -1,000) keep the AI governed: at turn 200, 103 of 107 civs in
     the base, 36 of 126 on the derived values (God King's capital production outbid City States'
     maintenance). The hand-run civs had 3.3 cities and 15 citizens at turn 200 against the
     governed ones' 7.8 and 34.
   - **A civic's food is a lasting flow.** The derived food (the growth it brings within the
     horizon, nothing at a happy cap) priced Agrarianism's +1 food a farm at a median 0 against
     its -1 hammer, and Conquest's food surplus into units at a fraction of its hammers. On seeds
     1-4 by turn 200 (with the government on its XML weight): Conquest adopted 25 times (base 0),
     Agrarianism 6 (base 33).
   - **The military terms pull toward war civics.** With both fixed (food at 20 a food a turn, the
     government option on its XML weight), seeds 13-24 by turn 200 still adopted Conquest 16 times
     (base 0), Nationhood 21 (base 0), Military State 15 (base 10), and Religion 8 (base 17):
     Conquest's free experience (30 points) outbids its food loss while few cities train units at
     the review, which they then do; Nationhood's +10% military production and -25% war weariness
     outbid Religion's happiness while the caps do not bind.
   Variants (seeds 1-12, turn 200 against the base): food at its weight alone, population -27%
   (t -1.9), wars +87% (t 3.6), still mostly hand-run; the government on its XML weight alone,
   wars +9% (t 0.4), population -25% (t -2.5), research -35% (t -2.0); both, population -9.4% (t
   -0.7), techs -2.7% (t -0.4), research -18.6% (t -1.4), and at turn 300 techs -7.9% (t -0.9).
   Both on the fresh seeds 13-24 did not hold: at turn 300 techs -24.5% (t -3.6), population
   -33.5% (t -3.4), commerce -40% (t -3.1), research share -11.9 points (t -4.3), wars declared
   +41% (t 2.7), cities captured +20% (t 2.2). Not kept.
5. **The outright: not kept either way.** In games on the derived values the outright decided 49
   reviews in 23 civ-games (turns 209 / 247 / 270; savings 6 / 15 / 36 gold, at most 230);
   without it Military State lost to Caste System (30, by a median 387 points against a saving
   of 224) and Apprenticeship (17, 342). Played at 32 spaced firings (all reproduced), outright
   off minus on, over 10 turns: unit costs +38 gold a turn (t 3.5), research share -11.8 points
   (t -4.6), beakers -42 (t -2.3), techs -0.53 (t -3.6), soldiers -1.44 (t -2.0), culture +89
   (t 3.3). Over 30 turns: gold rate -5.4 (t -2.4), unit costs +26.5 (t 3.6), treasury -32 (t
   -2.5), research share -6.9 points (t -4.4), soldiers -2.1 (t -2.2), techs -0.22 (t -0.6). The
   saving at the firing is the unit-cost rise at once, which grows for about 5 turns (the empires
   still muster) before the AI disbands: the saving is a floor of what the civic is worth, not
   its price. `COMMISSION_OUTRIGHT` stays.
6. **Probes and cost.** Not run: no version passed the guardrail (the Rush and Horde probes were
   started on the last variant and stopped). The derived value costs one pass over a player's
   cities per civic at a review (every 10 turns); `ab.sh`'s milliseconds a turn moved 0.80 to
   1.20 times the base's with the host's load, no signal.

What it implies: firings over 30 turns judged each switch on its own and missed what compounds
(an empire that stops growing, is run by the weaker city runner, or goes to war more often); a
domain that changes what runs the empire needs the whole-game guardrail before the firings are
believed, and the next attempt should run it first, variant by variant. Three things the rules
cannot price stand behind the XML weights: which of the AI's city runners a government gives
(a question for the AI's own machinery: is the hand-run path worth keeping, docs/GOVERNORS.md),
a civic's food as a flow over the whole time it is held (the derived food is a building's
marginal food over the horizon, and a cap that binds now), and what the AI will do with a civic
that pays for war (Conquest's food rule bites only once cities train units; Nationhood's and
Conquest's terms are the military's own judgments, section 5.3). A next attempt can derive the
economy terms one option at a time, keep the XML weight where those three apply, and guardrail
each option on 24 seeds. Military State's saving is a floor of its worth, so its outright stays
until the musters it enables are priced.

## The go-on gate and the strike's 60-89%, counted; the launcher rejoins its stack (2026-12-06; Phase 1c; the gate kept as it reads, the rejoin kept)

docs/AI_ARCHITECTURE.md, Phase 1c; docs/CALIBRATION.md, "P1c, continued". After the strike moved
onto `strike3` (the entry "The strike on the pressing-on forecast", below), its starts at 60-89%
took the city 33-44% of the time, and 44 of the 49 acted misses at 60% or more were strikes the
go-on gate stopped. Two questions, answered from the games before any bar moved: what the gate
stops on and what came of it, and where the 60-89% over-confidence comes from. Seeds 1-12 (300
turns, six civs, Standard), on the rule of the entry below (cut runs left out), with throwaway
builds that log each strike step and, at each strike start that went, play the strike again on
copies of the game (other battle rolls): 40 times pressing on while any unit can attack (`x_play`
with no gate) and 16 times gated as the strike is.

1. **The gate's stops.** 342 strikes; 72 were stopped by the gate (after 1 battle 27, 2: 15, 3:
   10, 4 or more: 20), the rest of the assault forecast at a median 50 per mille (quartiles 0
   and 333; 10 of the 72 at 500 or more). Pressing on at those stops was forecast to take 12.7
   cities for 354 attackers lost and 268 defenders killed. What came of them: the striker took
   17 of the cities the next turn, 33 within 3 turns and 38 within 10 (anyone: 21, 38, 44); 50
   were struck again within 10 turns, and those strikes fought 362 battles, lost 182, killed 284
   and took 33 cities (5.5 lost a city taken). Of the 10 stopped at 500-649, 4 fell to the
   striker the next turn and 6 within 10 turns.
2. **Pressed on against gated, from the same start** (227 starts in 12 games; by the forecast at
   the start, 260 runs; cities taken per mille, attackers lost a start):

   | forecast | n | forecast | pressed on | gated | the real strike | lost: forecast / pressed / gated / real |
   |---|---|---|---|---|---|---|
   | 0-599 | 42 | 73 | 98 | 61 | 24 | 2.68 / 4.46 / 0.72 / 0.52 |
   | 600-899 | 36 | 761 | 586 | 422 | 444 | 5.53 / 6.79 / 2.47 / 2.33 |
   | 900-989 | 38 | 956 | 803 | 733 | 711 | 3.01 / 4.28 / 2.94 / 2.68 |
   | 990-1000 | 111 | 999 | 982 | 954 | 955 | 1.94 / 2.47 / 2.20 / 2.32 |

   The gated plays reproduce the real strikes (422 / 444, 733 / 711, 954 / 955). At 600-899 the
   gate gives up 164 per mille of cities to save 4.3 attackers a start: 26 attackers for each
   city pressing on would have added, against 5.5 a city for the restrikes after a stop. The
   counts point at no bar: the gate stops where pressing on is dear, and the city mostly falls
   to the next strike. **Kept as it reads.**
3. **The 60-89% over-confidence, decomposed** (the starts by the forecast at 260 runs):
   - *Selection* (the decision's own estimate, 20-60 runs, against the 260 runs of the same
     start): 780 against 761 at 600-899, 950 against 956 at 900-989: under 20 per mille.
   - *The forecast against the rules pressing on from the same state*: 761 -> 586 at 600-899,
     956 -> 803 at 900-989, with 23-42% more attackers lost than forecast. This is the
     over-confidence of the estimate as the strike acts on it.
   - *The gate*: 586 -> 422 and 803 -> 733, the rest of the gap to what the strikes took.
4. **Where the excess is not.** Not in a battle: the model's first battle from a step's state
   against the real battle that followed (1,450 battles) won 795 / 790 per mille against
   soldiers and 636 / 643 against guards alone, with attackers lost 0.32 / 0.34 and 0.46 / 0.46,
   defenders 1.20 / 1.23 and 0.86 / 0.86. Not in the defenders between battles: 2 of 4,994
   defender pairs rose in HP between steps, and the defending squad after a battle held the same
   survivors 810 of 886 times (rotated 67). It is in the continuation: across one battle the
   strike's next estimate (made from the real state the battle left) fell 65 per mille on
   average at 650-899 after the first battle (29 steps) and 37 after a later one (82), where a
   calibrated estimate does not move on average (900-1000: -7 and -16). Two causes in the
   forecast, ruled out or small (throwaway builds):
   - *A commissioned army's deal, refuted.* The rules deal a commissioned army's battle squad
     afresh each battle, the freshest units first (`squad_deal`); the forecast dealt it once.
     Re-dealing in each run from the run's own battles and damage (8 games, 181 starts) changed
     the forecast at 19 starts, all of commissioned armies, and raised it (600-989: 830 -> 880,
     pressed on 630); the gap is in the stacks with no commissioned army (872 forecast, 708
     pressed on, 46 of 60 starts). The lab's two-squad gap (`ffh battles`, eight Axemen on six
     Archers: forecast 960, rules 868) is the lab's press-on rule (it names the squad that
     fought, where the AI names none).
   - *Plans made from the run's own state, a quarter.* A run plays every battle after the first
     on plans made from the game's state at the call (the attacking squad, both formations, the
     defending squad), the run's damage carried only into the fighting. Planning each battle
     from the run's own survivors (6 games, 187 starts): 764 -> 690 at 600-899 against 583
     pressed on, 956 -> 952 at 900-989 against 818; most of it in stacks of 11 or more units
     (757 -> 648 against 502).
5. **The cause: the strike broke up its own stack.** A trace of one strike (seed 8, turn 235,
   forecast 833; pressed on, it took the city in 5 of 12 plays) showed each battle's launcher in
   a new squad of its own after the battle, and the later battles fielding lone units. The strike
   takes the unit that orders a battle out of its stack to order it alone
   (`unit_join_group(u, None)`); the rules' army sync at the battle's end (`player_army_sync`,
   apply.rs step 10: each group is an army, the oldest group with units of an army keeps it)
   gives that one-unit group a new army, and squads follow armies. So each battle took the best
   unit out of the squad the forecast fields, and an assault the forecast played as the stack's
   squads fought as fragments: the forecast described the stack the AI had, and the strike
   changed it. **The fix:** after the battle the launcher rejoins its stack (both alive on the
   plot it attacked from) and the army sync runs again (`strike_forecast`; the old code on the
   switch's off side keeps the split).
6. **The rejoin at its firings** (the same 12 games with the fix and the same throwaway
   telemetry):
   - *What it does.* 649 rejoins: 625 back in the stack (96%; 485 of them in the stack's army as
     tagged), 24 refused (3.7%): by elimination the stack's mark for separation
     (`ai_force_separate`, set by the rules when a group's head leaves and the next head has
     another AI type; this AI never clears it, so a marked group takes no unit again; the heal
     split in `military.rs` already steers around it). Open.
   - *The forecast against the rules pressing on* (199 starts; by the forecast at 260 runs;
     forecast / pressed / gated / real, per mille): 600-899 (19 starts) 783 / 647 / 536 / 474,
     was 761 / 586 / 422 / 444; 900-989 (33) 958 / 893 / 816 / 818, was 956 / 803 / 733 / 711;
     990-1000 (103) 1000 / 961 / 913 / 903, was 999 / 982 / 954 / 955. The gap to pressing on
     closes from 175 to 136 and from 153 to 65; attackers lost pressing on, against the
     forecast, over every start: +18% (+35% before). At 990-1000, 7 of the 10 misses are the
     hole of item 7 (2 of 5 in the base); without them 969 taken against 972.
   - *Paired first firings* (each game the same up to its first rejoin; the strike it fired in,
     from its first step to 10 turns after, on both sides): cities taken 12 -> 11, turns to the
     taking 5 -> 0 (summed), attackers lost 42 -> 34, battles 85 -> 63, defenders killed 67 ->
     65, retaken within 10 turns 2 -> 2. The city not taken (seed 4, turn 93, forecast 950):
     8 lost and 6 of 8 defenders killed, where the split took it the next turn for 7 lost.
   - *Every strike* (before turn 290): 217 -> 184 strikes, cities taken 145 -> 125 (668 -> 679
     per mille of strikes), attackers lost a city taken 3.08 -> 2.86, battles a strike 5.1 -> 4.6,
     retaken within 10 turns 16 -> 12 (110 -> 96 per mille of the cities).
   - *Guardrail* (`ab.sh`, seeds 1-12, 300 turns, against bae3bf1): turn 100 the same (alive
     74/76, military 13.1 -> 12.6); cities taken from civilizations by civilizations 179 -> 170,
     by barbarians 73 -> 83; eliminated 53 -> 62; wars 336 -> 445; research at turn 200 123.5 ->
     127.1, at 300 268.7 -> 232.6; seed 3 ended in a conquest at turn 256. No clear break (more
     wars and eliminations, fewer cities taken between civilizations). *Probes* (seeds 1-12,
     300 turns; they strike with the same code): Rush alive at the end 7 -> 9 of 12, cities 5.0
     -> 5.6, one conquest win (seed 2, turn 275); Horde alive 11 -> 11, cities 7.8 -> 7.2.
     *Cost* (telemetry off, CPU time of the game, median of the per-seed ratios): 1.03 of the
     base, 7% more in all, a median 89 ms a turn (base 94); the games diverge, and the dearest
     (seed 9, 1.82) declared three times the wars (17 -> 53). The AI's own declarations in the
     telemetry games: 244 -> 283 (total war 75 -> 101), up in 8 of the 12 games. In the
     guardrail the rise is broad, not one seed: wars declared up in 10 of the 12 games (median
     +9.5 a game), peace made with them (292 -> 361), where the cut-run guardrail before it was
     flat (up in 3, median 0). Traced in item 9: no defect, and not the rejoin's.
7. **A hole in the gate: the city emptied of what a battle meets.** Every strike that stopped on
   no forecast (4 in the base games, 9 with the fix) stopped after a battle that left no defender
   the engagement meets (result Taken) while the city stood with 4-5 units the AI's defender
   count holds (`unit_can_defend`; not identified: the engagement leaves out units that do not
   fight on land and battle summons). The launcher could not move in
   (`plot_get_num_visible_enemy_defenders` above 0), the forecast had nothing to fight, and the
   gate reads that as a stop. The striker took the city the next turn in 12 of the 13 (the
   other: another player that turn); of the 7 such strikes replayed from their start, pressing on
   (a unit with moves ordered in) took the city in every play in 4. Open: go in where the rules
   see no defender to fight and the city stands.
8. **What it implies.** The gate reads what it should: at its stops pressing on is dear. The
   60-89% over-confidence was mostly the strike's doing, not the forecast's: the estimate was of
   the stack the AI had, and the action broke that stack up. What remains at 600-899 (783
   against 647, 19 starts) is the runs' plans made at the call (a quarter of the old gap) and
   the refused rejoins. The group assault's later battles split their launcher the same way
   (`military.rs`, on the waves forecast) and keep doing so; any split that leaves a unit beside
   its stack through a battle makes it an army of its own.
9. **The guardrail's wars, traced.** The 12 guardrail games played again (the same checksums)
   with telemetry and with a throwaway print of each pair the `wars_declared` counter of
   `ffh stats` counts, matched to the telemetry's war event for the pair within a turn; then
   seeds 13-36 with the same two builds, and the merged branch (1719898) with the rejoin and
   without it on seeds 1-36.
   - *What the counter counts.* Every pair of non-barbarian teams that enters a war of conquest,
     teams brought alive at war included: a crusade's or allied loan's Host is born at war with
     its target and the target's vassals, set directly with no declaration, and dissolves at its
     term (docs/CRUSADE.md, where a Host is not a civilization); the counter reads each Host's
     pairs as wars at its birth and as peace at its dissolution, and a dissolved Host slot as
     an elimination. Of 336 -> 445: pairs no one declared, with a team brought alive that
     turn, 94 -> 165 (+71), 77 -> 127 of them a Host slot used again; teams brought alive
     73 -> 119, with new vassals 18 -> 19 and council crusades 8 -> 9, so the rest are allied
     loans (a civ at war with a team 20% stronger asks for a ten-turn loan every 5 turns): most
     in seeds 9 (2 -> 19 teams brought alive), 12 (6 -> 26) and 3 (7 -> 15), fewer in 1 (18 ->
     10) and 8 (26 -> 16). Declarations 232 -> 274: the war planner 116 -> 138, the cascades
     (pacts, vassals and masters, hired allies, lenders) 104 -> 129, raid wars escalated 12 ->
     7; other pairs 10 -> 6.
   - *The first declaration apart* (each pair the same game up to its divergence, turns 63-149):
     in 8 of the 12 the same war (declarer and target) a few turns earlier or later; the
     rejoin's came first in 7 (all "army ready"), the base's in 5 (4 "army ready", 1 raid war
     escalated).
   - *The planner's 22 more* ("army ready" 91 -> 103, "waited long" 20 -> 26, dogpile 2 -> 9,
     territory 4 -> 1). What the planner reads: units by AI type (`army_size`), those near the
     rally city (`staged_army`), team power; no group, army or squad. At the declaration the
     army stood at a median 22 of the 13 needed and had prepared 5 turns, on both builds: the
     bar does not bind, the next war waits for the last to end (one war at a time) and for a
     target to pass the gate; from the declaring team's last peace, a median 32 -> 20 turns.
     They are the cycles: the planner's wars that ended in peace with no city changing hands
     51 -> 72 (up in 7 games, down in 1), with a city 31 -> 30, open at the end 35 -> 37; the
     no-city ones lasted a median 11 turns (quartiles 11-15 -> 11-14), 16 -> 32 of them with no
     kill, ended by `cash_out` 32 -> 34, `quiet_war` 4 -> 9, and the other side's offer (no AI
     decision logged) 11 -> 23. The declarer struck in 7 of the 51 and 4 of the 72: the rejoin
     acts only in a strike, and these wars had almost none.
   - *Not the rejoin's.* On seeds 13-36 the same builds count 911 -> 933 wars (up in 14 of 24,
     down in 8): Host slots used again 262 -> 306, declarations (pairs alive and at peace the
     turn before) 545 -> 521. On the merged branch, without -> with the rejoin, the count falls:
     1,413 -> 1,224 on seeds 1-36 (down in 25 of 36), the planner's declarations 131 -> 125 on
     seeds 1-12. One direction holds on both: the planner's wars end in peace with no city more
     often (51 -> 72 here, 54 -> 60 on the merged branch; up in 14 of the 24 games, down in 3)
     and with a city less (31 -> 30, 41 -> 33); the declarer struck in 4 of those 72 and 9 of
     those 60. Not followed.
   - *Defects.* None in the rejoin: at the army sync the rejoined stack keeps one army (the first
     of its members' not taken by an older group) and the launcher's one-unit army is redirected
     to it and deleted, so no army id leaks and no stack is read twice. In the measure:
     `ffh stats` counts Host slots as civilizations (wars, peace, eliminations). The civic fix's
     war counts below ("Commerce percentages in plain commerce": 54.6 -> 29.6 a game, most in
     the seeds with the most vassals) come from the same counter and were not re-split. Since
     2026-12-06 `ffh stats` leaves Host teams out of the wars, the peace and the eliminations (an
     A/B whose base predates that change compares two counters: rebuild the base on it).

## Cut runs left out of the assault forecast (2026-12-06; Phase 1c; kept)

docs/AI_ARCHITECTURE.md, Phase 1c; the correction the entry "The copy bound counts the copies"
(below) left to try. The assault forecast (`engage_forecast_assault_staged`) ends a run that needs
a battle plan past its bounds (`FORECAST_MAX_ASSAULT_PLANS` 256,
`FORECAST_MAX_ASSAULT_COPIES_MADE` 24), and counted that run as the city not falling, with the
losses of the battles it had played. Now a run cut short is left out: the chances and losses are over the runs played to their end
(with none, a forecast of nothing: no fall, no loss; not seen). Measured on seeds 1-12 (300
turns, six civs, Standard) with a throwaway build that kept both tallies of every assault call
and, on each call with a run cut, played it again without bounds (200 runs, the same seed), and
traced each strike phase and step under both rules; acting on the old rule it played master's
games, and the clean build plays the throwaway's games on the new rule.

1. **Why it made sense.** Scored first as an estimator, against the unbounded re-runs. Acting on
   the old rule, 272 of 2,084 assault calls had a run cut (13%: the ring test 116 of 635, the
   strike's first step 59 of 397, its later steps 97 of 1,052), almost all by the copy bound
   (4,441 runs, the plan bound 61); a median 65% of a cut call's runs were cut, none all of them.
   On the cut calls the old rule read 230 per mille low on average (absolute 234), leaving them
   out 9 high (absolute 58). By bin of the estimate, the old rule's 10-49% held calls the
   unbounded forecast put at 60-75%; the new rule's bins sit near the diagonal with some upward
   bias at 50-89% (60-89%: 645 / 756 / 848 against 609 / 710 / 755), the runs that end early
   being the shorter assaults. A verdict at a bar against the unbounded: the old rule wrong on 89
   calls (every one no where the re-run said yes), the new on 28 (12 no, 19 yes, per bar); the
   trade test wrong 42 -> 15 times. In the new rule's own games (12 games, 147 cut calls of 1,895)
   the same: old -297, new +19 (absolute 62); the 32 cut strike starts were forecast 487 per mille
   on average (unbounded 480) and 14 took the city.
2. **What the games showed.**
   - *The firings* (a strike phase or step that the two rules decide differently, traced beside
     the acting one): 9 of the 12 games changed (3, 4 and 5 the same; seed 6 changed at a
     decision the trace does not cover, the gather/step-in choice of the ring). Each changed game
     is the same up to its first firing, so those come in pairs (that city, the actor, the firing
     to 10 turns after; seed 5's firing at turn 300 left out):

     | Seed, turn | Old rule | New rule | Old: lost, killed, taken | New: lost, killed, taken |
     |---|---|---|---|---|
     | 1, 227 | stopped (on the trade) | pressed on | 0, 6, no | 0, 4, no |
     | 2, 171 | waited (15%) | struck (75%) | 4, 9, next turn | 5, 10, that turn |
     | 7, 169 | waited (48%) | struck (66%) | 9, 15, in 2 turns | 8, 15, that turn |
     | 8, 231 | stopped (28%) | pressed on (77%) | 0, 2, in 3 turns (retaken next turn) | 1, 0, no (barbarians took it that turn) |
     | 9, 246 | struck (on the trade) | held | 1, 4, no (another took it) | 7, 11, next turn |
     | 10, 267 | waited (45%) | struck (100%) | 2, 4, next turn | 0, 4, that turn |
     | 11, 180 | stopped (20%) | pressed on (31%, the trade) | 3, 4, no | 2, 4, that turn |
     | 12, 202 | waited (13%) | struck (100%) | 1, 7, next turn | 2, 6, that turn |

     In all: cities taken 5 -> 6, 8 -> 1 turns after the firing in all, attackers lost 20 -> 25,
     defenders killed 51 -> 54, retaken within 10 turns 1 -> 0. Over all firings (unpaired, the
     games parting after the first) the new rule's go where the old held took 6 cities in 7
     episodes at 48 lost (one assault of 40 units on 20 defenders lost 21), the old rule's hold
     where the new would have gone 5 in 6 at 20 lost, 10 turns on.
   - *All strikes* (the games part, so not a measure of the rule): fought 257 -> 227, cities
     taken 161 -> 150, attackers lost 468 -> 466 (2.91 -> 3.11 a city). `strike3` (the ledger,
     12 -> 11 / 12 games): its 0-9% bin 3.8% -> 0.7% observed (acted 13.7% -> under 1%: the cut
     calls had read near 0), skill +0.56 -> +0.63.
   - *The probes* (slot 0, seeds 1-12, 300 turns, telemetry off): the Rush (Hippus) alive at
     turn 300 in 7 / 7 games, 4.8 -> 5.0 cities, score share 114 -> 118 per mille (11 of 12
     games end with the same cities; seed 8 4 -> 6); the Horde (Doviello) alive in 11 / 11, 7.8
     -> 7.8 cities, share 168 -> 165.
   - *Guardrail* (`tools/agents/ab.sh`, seeds 1-12, 300 turns; 3 games the same): at turn 300
     cities 5.4 -> 5.8, population 36.1 -> 39.0, techs 49.6 -> 52.1, military 39.6 -> 38.7;
     captured civ from civ 185 -> 179, eliminated 45 -> 53. Nothing collapsed.
   - *Cost*: none added (the same runs and plans are played; only the tallies change). Game CPU
     (user and system, telemetry off, seeds 1-12, both builds launched together) 0.89 of the
     base (median of the per-seed ratios, 0.62-1.12); in the three games that stay the same 0.89,
     0.99 and 0.90, which is the measurement's noise.
3. **What it implies.** The bias of the bounds is gone from the decisions at no cost: the new
   rule moves about one strike decision a game, and at its firings took the same cities a turn
   sooner for about the same losses. Its own bias is small and upward where it matters (cut calls
   at 60-89% read 40-90 per mille high), the assaults whose runs end early being the shorter ones.

## Food and culture by what they grow (2026-12-06; Phase 4b, buildings: kept)

**Since:** the cultural victory was removed 2026-12-14; `victory_culture_points` now prices the city
a culture lifeboat needs.

Phase 4b's second step in the buildings domain (docs/AI_ARCHITECTURE.md, section 5.3): a
building's food and food kept priced as the citizens they grow, its culture as the plots of the
city's next border level, or, where the plan is a cultural victory, by what the victory pays for
culture. Counted first with the throwaway probe of the previous step (every building choice of the
governor and the ladder with each candidate's terms and the city's state; seeds 1-12, 6 civs,
standard maps, Quick, 300 turns, base `c1a56a6`; with the derived terms off the games are the
base's, checksums equal on all 12 seeds): 4,337 choices (governor 3,568, interleave 751, strained
18), 4,289 reproduced from the log.

| candidate failure | counted | verdict |
|---|---|---|
| food a turn at 200 a food, whatever the city's growth | 60 choices rest on it, all Breeding Pits (its +2 food); cities with room grow at a surplus of 0/1/2 (quartiles), threshold 14/18/21 | derived |
| food kept at `food_kept x food / 4` | 255 rest on it (Granary 154, Smokehouse 92, Breeding Pit 9); 128 of the 311 resting on food or food kept are at a cap (happy 86, angry 16, health 26) | derived |
| the border term (150 a culture point, `commerce_change` only) | rests 0 choices: dead, as the previous step found; the culture weight alone (40 a point) carries 393 (Monument 265) | derived |
| culture under a cultural-victory plan priced as anywhere | 215 choices under the plan in 3 civ-games (seed 9 player 5, seeds 11 and 12 player 1), 43 in the cities the victory needs | derived |
| a Lighthouse's food (`sea_plot_yield_change`) read by nothing | found while deriving food: a food on each water plot worked, priced 0 | priced with the food |

**The change (kept).** `valuation::food_points`, `food_kept_points` and `border_points`, with
`victory_culture_points`, replace the food weight, the food-kept term and the border term in
`generic_building_value`:
1. *Why it made sense.* A food a turn is worth the citizen it grows, sooner; food kept the
   growths after the next, sooner; neither anything while a cap stops the city (section 5.3, as
   happiness and health already are). Culture is worth the plots the next border level adds to a
   city whose citizens lack plots, and in the cities a cultural victory needs, what the victory
   would otherwise pay for it.
2. *What it does.* Food: the city's growths within the horizon (20 turns at Quick) from the rules'
   thresholds, the food it has stored and the food it keeps (`growth_times`), while the caps leave
   room; the `k`-th growth is worth the `k`-th best plot no citizen works (or the default
   specialist) less the food it eats, one level deep (its own food at the food weight), over the
   share of the horizon left from its turn; a food a turn (`building_food`: flat, modifier,
   resource food, and a Lighthouse's food on the water plots worked) is the difference at the
   surplus with it, food kept the difference with the kept share raised. Culture
   (`building_culture_x100`: flat culture and culture modifier at the city's modifiers): the
   unowned workable plots at the next level's culture distance, from the turn the added culture
   reaches the level's threshold, as the citizens at work (now and at each growth) take the best
   plots; nothing in occupation, at the last level, or when the city's plots suffice. In a city a
   cultural victory needs (`victory::culture_city`: the plan's goal, among the cities nearest
   legendary), a culture point is the commerce the culture slider spends for it, 70 / the city's
   culture modifier, in place of the border term.
3. *What the games showed.* Prices at the candidates: a food a turn in a city with room 21 on
   average (quartiles 0/2/28; 39 where it prices anything), 0 at a cap, against 200; a Granary's
   20% kept 4 with room (0 at a cap) against 39 (55 at a cap): with a surplus of 1 the second
   growth falls past the horizon. Culture in a level-1 city whose next ring holds unowned plots
   27 a culture point on average, 73 where it prices anything (quartiles 15/45/98), on top of
   the culture weight's 40; in a victory city 51 (quartiles 30/51/60). The derived food changes
   297 choices in 67 civ-games (Granary -> Herbalist 77, Smokehouse -> Herbalist 32, Breeding
   Pit -> Monument 13, Granary -> Archery Range 12, Smokehouse -> a process 12, Breeding Pit ->
   Walls 12; at a cap 130, with room 167; turns 71/101/158); the derived culture 138 in 51
   civ-games (Palisade -> Monument 30, Elder Council -> Monument 29, Walls -> Monument 16,
   Market -> Monument 11; the victory's 13, mostly to a Theatre; turns 105/150/193).
   - At the firings, each quantity on its own (the other off for everyone): each civ-game's first
     firing and its first in each group, saved the turn before and resumed 31 turns with the
     quantity on for that civilization against off for everyone, telemetry in both to check the
     firing. On - off, per fork:
     - Food (101 forks, 97 reproduced; the 4 others chose a process on the derived side, which
       the probe does not log): the city over 10 turns population -0.03 (t -2.5), food surplus
       -0.16 (t -5.0), production -0.12 (t -2.5); over 30 turns population -0.01 (t -0.5), food
       -0.02, production -0.01, food stored -10.7 (t -14.2, the Granaries' 20% not kept),
       buildings -0.11 (t -1.0); the player over 30 turns population +0.03, food +0.15, cities
       +0.12 (t 2.2). At a cap (38) and with room (59) alike: flat over 30 turns. The city fell
       on both sides in 2 forks, on each side alone in 1.
     - Borders (51 forks, the first per civ-game, 49 reproduced): over 30 turns the city's
       culture level +0.71 (t 7.1), its workable plots +2.8 (t 6.9), what its citizens work +127
       points (t 3.4), production +0.52 a turn (t 4.0), food +0.25 (t 2.0); the player's
       production +0.73 (t 3.4), culture +0.89 (t 7.2), buildings +0.69 (t 3.1), population
       +0.09 (t 1.5). The city fell on both sides in 7 forks, on the base side only in 1.
     - The cultural victory (all 13 firings, two civ-games, overlapping): the player over 30
       turns commerce +18.7 a turn (t 3.4), beakers +39 (t 2.8: the culture the buildings make
       lets the plan's slider fall), culture +19 (t 1.2), population -2.6 (t -2.5), production
       -2.9 (t -2.5; Theatres over Tax Offices, Command Posts and a Smokehouse).
   - Guardrail (`ab.sh`, the six starting civilizations summed, paired by seed): seeds 1-12 turn
     100 population 115.2 -> 124.1 (t 2.3), food 280 -> 306 (t 3.0), commerce 220 -> 245 (t
     3.2); turn 200 population 211 -> 220 (t 0.5), angry citizens 5.8 -> 2.6 (t -2.4); turn 300
     population 290 -> 322 (t 1.6), techs 316 -> 326 (t 1.0), culture 430 -> 494 a turn (t
     1.0). Fresh seeds 13-24: turn 100 population 127.7 -> 130.1 (t 0.5); turn 200 208 -> 236
     (t 1.6), gold 844 -> 764 (t -2.4); turn 300 327 -> 346 (t 0.8), techs 335 -> 333 (t -0.2),
     research 2,738 -> 2,146 (t -1.4), cities 43.8 -> 45.1. Flat to better. Time: from the same
     save the new prices run 0.13% (seed 3, turn 93) and 0.5% (seed 11, turn 282, under a
     cultural-victory plan) more instructions over 3 turns (callgrind). The guardrail's games
     took longer: time a turn 107 -> 132 ms and 124 -> 141 ms on the shared host (load 4-11),
     median per-seed ratio 1.12 and 1.10, 17 of 24 seeds slower, both ways by seed (seed 5 67
     -> 98, seed 14 108 -> 67, seed 12 116 -> 260): the games differ (larger populations), the
     prices themselves cost little; not timed on a quiet host.
4. *What it implies.* Within the horizon a Granary's food kept is worth almost nothing to the
   AI's cities, which grow at a surplus of 1 or 2: the second growth after it comes past 20
   turns, and the forks lose no citizen in 30 turns without it (the stored food is what goes).
   The previous step's "food kept priced 3x low" read it as a steady flow; the horizon reads it
   as the growths it brings sooner. Culture as plots fires where the border term was meant to and
   pays at once in plots, production and culture. The victory's price fires rarely (13 choices in
   12 games) and buys what its plan wants, culture and the slider freed, at some production.

Scales (a hammer = 100): building points price a hammer 150, a commerce 70 (47), a culture point
40 (27). A food a turn was 200 (133); derived, 21 on average with room (14) and 0 at a cap; a
Granary's food kept 4 (3) against 39 (26). A culture point is worth its 40 plus, in a level-1
city whose next ring holds unowned plots, 73 where it prices anything (49), or in a victory city
51 (34) in place of the plots. In civic points (a point a turn) a food is 20 and a commerce from a
percentage 4, an improvement's 9, a gold of upkeep 15; the building scale counts a lasting point
ten times, so the derived food (2 a point a turn at 21) now sits below the civic scale's
commerce, the mismatch the civic counterfactual (section 5.4) must reconcile.

## The peril gate on Layer 1's `lost` (2026-12-06; Phase 1c, the first gate of 4.5: not kept)

docs/AI_ARCHITECTURE.md, 4.5: `View::peril` (which cities defenders move to, and what the cards,
casters, rituals and invasions hold back for) re-expressed as a bar on Layer 1's estimate. The
estimate, `oracle::city_threat` (docs/CALIBRATION.md, "Layer 1's `lost`"), is the chance the city
is lost within 10 turns: the attack from the directional-approach baseline, the battle from the
rules' forecast, civilizations and bands apart, fitted on seeds 1-9. The gate: in peril when
`lost` is 7.6% or more, or the city is besieged (the bar at which it fires as often as today's
rule on seeds 1-9: 4,157 city player-turns against 4,196). It read `lost` as the garrison stands,
not `lost_reinforced` as the table proposed: the units the reinforced forecast counts on are the
ones this gate sends. Measured behind a switch on fresh seeds 701-712 (300 turns, six civs,
Standard), each run with the `oracle` trace, which records both gates' answers for every city
with a hostile stack in reach.

1. **Why it made sense.** Today's rule compares a weighted attack power within 3 plots with 1.5
   times the garrison's defense power; it does not know whether a stack is coming, or whether the
   garrison holds it. As an alarm at the same rate, on the base games' trace (46,459 city
   player-turns, 215 cities lost): today's 5,453 alarms were right 17.2% of the time and covered
   53.6% of the turns a city was lost within 10 turns (166 of the 215 losses had one in the 10
   turns before); `lost` or besieged at the same count 17.9% and 55.7% (178 of 215). In sample
   (seeds 1-9): 21.1% / 53.4% against 22.8% / 57.7%. The two disagree mostly on who is near:
   today's rule alone fires for cities with a band next to them that the forecast says hold
   (seeds 1-9: 794 city player-turns, 5.4% lost) or a turn away (419, 5.3%); `lost` alone for
   cities a civilization's stack heads for, next to them or a turn away (547, 11.2%; 253, 14.6%).
2. **What the games showed.**
   - *At its firings* (each run's own trace; base: today's rule acts, new: `lost` acts):

     | City player-turns | base: n, defended, lost within 10 (episodes) | new: n, defended, lost within 10 (episodes) |
     |---|---|---|
     | only `lost` fires | 1,937, 0%, 9.7% (819, 8.8%) | 1,918, 26.9%, 9.6% (761, 9.1%) |
     | only today's rule fires | 2,348, 43.4%, 7.4% (687, 9.3%) | 2,824, 0%, 8.0% (873, 10.1%) |
     | both | 3,105, 43.1%, 24.6% (832, 21.3%) | 3,852, 46.1%, 25.2% (1,033, 23.7%) |

     (Defended: a stack's `DefendCity` job chose the city that turn; an episode is a city's
     consecutive turns in one row.) The cities it added were lost as often with its defenders
     (9.6%) as without them (9.7%): it sent a stack on a quarter of their turns, against 43% for
     today's alarms. The cities it dropped were lost a little more often (7.4% -> 8.0%).
   - *Where the losses are.* Of the 215 base losses seen in the trace, 164 came after both rules
     had fired, 13 after `lost` alone, 2 after today's rule alone, 36 after neither (the new run:
     230, 6, 5, 45). The rule that names the cities is not where the cities are lost: both name
     them, and the defence that follows does not hold them.
   - *Broad, in diverged games and not the criterion.* Cities of civilizations conquered by
     civilizations 108 -> 138, by the bands 53 -> 83; more in 9 of the 12 games.
   - *Cost* (seeds 1-12, telemetry off, each seed's two games back to back): game CPU 1.87 times
     the base (median of the per-seed ratios, 0.58-4.92; 361 -> 703 s in all), the slowest turn
     of the median game 0.7 -> 1.4 s. The estimate alone, computed every turn and not acted on:
     game CPU 1.71 times the base (median of the per-seed ratios, 1.12-3.65; 365 -> 781 s in
     all), in the same games (identical checksums). The forecasts of the battle are the cost:
     every city a stack can strike within 2 turns, every civilization's turn.
   No guardrail or probe was played for the gate, which was not kept. The estimator as kept
   (telemetry only) plays the same games as the base: `ab.sh`, seeds 1-12, 12 of 12 checksums
   identical.
3. **What it implies.** The estimate is sound (fresh seeds: skill +0.137, AUC 0.781 over every
   city with a stack in reach; the forecast adds to the attack baseline for both owners), but a
   better list of cities in peril barely moves the alarm at the same rate, and at the firings
   the defenders it sent did not hold the cities it added. The losses are in cities both rules
   name; what fails there is the defence (which stacks go, and whether they are enough: the
   allocator's `lost_with`, section 6), not the alarm. Any gate on `lost` also needs its own
   bound first: the battle forecasts each turn cost far more than the 10% a turn's decision may
   take. The estimator and its ledger stay (`oracle_lost`, `oracle_lost_reinforced`, the `oracle`
   trace, telemetry only).

   **The emergency switch left for a later step.** As an alarm on the same fresh seeds, `lost`
   (12,222 city player-turns with a threat within 2 plots) did better than today's
   `garrison_endangered` at the same rate: 4,758 alarms right 18.2% against 17.0%, covering 78.6%
   of the losing turns against 73.4% (in sample, seeds 1-9: 20.9% / 67.3% against 22.8% / 73.1%).
   It was not moved, because the switch is not decided by that test alone: `production::emergency`
   only re-asks `production::decide` (or `governor::decide`), whose own garrison step (the same
   `garrison_endangered`, the quota, the second defender) picks the defender, and the governor's
   yield asks the same of governed cities; moved alone, the gate changes when a city asks again,
   not what it builds. The three move together, with the estimate's `eta` against the turns to
   train a defender (4.5), and only once the estimate has a bound on its cost: the switch runs
   before the turn's view, for every city under a threat, every turn.

## Happiness and health by the citizens they unblock (2026-12-06; Phase 4b, buildings: kept)

Phase 4b's first domain (docs/AI_ARCHITECTURE.md, section 5.3): building values derived from the
rules. Counted first, with a throwaway probe that logged every building choice of the governor and
the ladder with each candidate's terms of `generic_building_value` and the city's state (seeds
1-12, 6 civs, standard maps, Quick, 300 turns, base `7794856`): 4,299 choices (governor 3,580,
interleave 703, strained 16), 4,251 reproduced from the log. A decision "rests on" a term when the
choice changes without it.

| candidate failure | counted | verdict |
|---|---|---|
| happiness points the cap does not bind within the horizon (20 turns at Quick) | 323 choices carry such points, 133 rest on them: Public Baths 89, Inn 16, Carnival 11, Theatre 6; turns 165/200/261 (quartiles) | derived |
| health points likewise | 359 carry, 187 rest: Herbalist 53, Harbor 51, Granary 32, Smokehouse 32, Temple of Leaves 10; turns 103/168/252 | derived |
| an angry citizen priced 180 (the tier) against the plot it would work, ~620 on a 2/1/1 plot | the other side of the same tiers | derived |
| food and food kept in a city at its happy cap | 74 rest on them (Smokehouse 37, Granary 33, Breeding Pit 4) | left: food is the next quantity |
| fortifications scored 0 | none: 3,440 candidates, none at 0 or less; Palisade 446 and Walls 621 chosen (25% of the choices), every one decided by the guard and defense terms | not a failure of this kind: a demand (section 7.2), not an economic value |
| commerce split by the sliders and city modifiers instead of the fixed 8/9/4/1 | changes 0 of 4,251 choices | none |
| culture as plots for short borders | the border term (150 a culture point, cheap culture buildings, level 1 or less) reads `commerce_change`; the culture buildings carry `obsolete_safe_commerce_change` (the Monument's 2), so only the Freak Show reads it. 87 choices in cities that will have more citizens than workable plots within the horizon, whose culture will not reach the next level within it, where that level adds unowned plots; in 72 a Monument would have reached it within the horizon and was not chosen (Walls 14, Inn 10, Public Baths 7) | left: the next quantity after food |

**The change (kept).** `valuation::happiness_points` and `health_points` replace the tiers in
`generic_building_value` and `mana::node_value`, on the building scale's own weights:
1. *Why it made sense.* A happiness or health point is worth the citizen it lets work, from the turn
   the cap binds; the tiers priced every point by the room now, a cap 40 turns off at 35 and an
   angry citizen at 180.
2. *What it does.* The horizon is `H_BASE` 30 turns at Normal scaled by `construct_percent` (20 at
   Quick). A happiness point binds now for an angry citizen (worth its best unworked plot; it
   already eats), else at growth `room + k` from the rules' growth thresholds at the city's
   surplus (at the cap, the surplus its governor grows it at, `governor_food_context`); it counts
   the share of the horizon left from then: a grown citizen's plot less its food. A health point
   is the food an unhealthy citizen eats (200), from the growth that makes one, and nothing while
   the happiness cap stops the city first. A 2/1/1 plot: an angry citizen made content 620, a
   grown one at full share 220, a health point binding now 200.
3. *What the games showed.* With a switch (off for every civilization the games are the base's,
   checksums equal on all 12 seeds), 633 choices differ in 85 civ-games (572 governor, 61
   interleave; turns 144/195/259). By the term that moved: health 282, both 192, happiness 159.
   The derived side takes more happiness where a citizen is angry (54) or at the cap (42) and less
   where 3 or more content citizens are to spare (30); more health where a citizen is unhealthy
   (55) and less where the cap is 3 or more away (107) or the happy cap comes first. Most common
   (tier -> derived): Herbalist -> Granary 34, Library -> Carnival 20, Market -> Carnival 19,
   Public Baths -> Inn 19, Granary -> Monument 18, Harbor -> Inn 17, Public Baths -> Walls 16.
   - At the firings: each civ-game's first firing (85) and first happiness firing (66), saved the
     turn before and resumed 31 turns with the switch on for that civilization against off for
     everyone, telemetry in both to check the firing: 148 of 150 reproduced (the off side logged
     the same choice, the on side took the other). A choice logged at turn T is made at the turn
     boundary, before a save at turn T: a save at T already holds it, and resumes from it never
     differ there. On - off, per fork:
     - Happiness firings (65), with an angry citizen in the city (22): the city's angry citizens
       -0.10 a turn over 10 turns (t -1.8), -0.23 over 30 (t -3.6), its population +0.10 (t 1.3),
       food +0.33 (t 1.2), commerce +0.57 (t 1.5); the player's angry citizens -0.49 (t -2.8),
       culture +1.8 a turn (t 3.4), population +0.20 (t 1.2). Without one (37): the city flat over
       10 turns; over 30 its food surplus -0.24 (t -1.9) and the player's food -1.0 (t -1.7),
       population -0.25 (t -1.3).
     - Health firings (60, mostly Herbalist -> Granary): the city over 10 turns food +0.11 (t 1.8),
       buildings -0.10 (t -1.8; the Granary costs 120 hammers, the Herbalist 90); over 30
       population +0.02, food +0.01, production +0.08, buildings +0.14 (t 1.5), unhealthy -0.02;
       the player's population -0.07 (t -1.2), culture +0.25 (t 2.1).
     - All first firings (83): the city over 30 turns population +0.05 (t 2.4), angry -0.04 (t
       -2.5), buildings +0.13 (t 1.5); the player's angry -0.10 (t -2.2), culture +0.34 (t 1.9).
   - Guardrail (`ab.sh`, the six starting civilizations summed, paired by seed): seeds 1-12 turn
     100 population 119.5 -> 113.1 (t -2.0), turn 200 230.4 -> 190.1 (t -2.2; seed 11 alone -206,
     9 cities lost), production 272.5 -> 237.0 (t -2.4), turn 300 population 318.7 -> 294.8 (t
     -1.1), techs 325.7 -> 317.6 (t -1.0). Fresh seeds 13-24: turn 100 population 119.7 -> 127.6
     (t 1.3), turn 200 196.2 -> 213.2 (t 0.9), turn 300 306.8 -> 322.5 (t 0.6), techs 330.0 ->
     333.6, cities 41.2 -> 44.6. Happiness alone on seeds 1-12: turn 100 unchanged in 10 seeds,
     turn 200 population -11.1 (t -2.3), turn 300 -11.7 (t -1.1), techs +4.4. Flat over the 24
     seeds. Speed unchanged (seed 3, 150 turns back to back: 57.5 -> 49.0 ms a turn).
4. *What it implies.* The derived values fix the counted failures where they fire: anger falls
   where it was, and the health points no longer buy Herbalists for caps 40 turns off. The firings
   without an angry citizen lean slightly against food (t -1.3 to -1.9), and the tier's health
   points had been propping up the growth buildings: Granary, Smokehouse and Harbor carry their
   resources' health, and their food kept is priced `food_kept x food / 4` (40 points for 20% at 8
   food, where 20% of a growth's food at a surplus of 3 is 0.6 food a turn, ~120). Food as the
   citizen it grows (food kept included) is the next quantity; then culture as plots, which also
   replaces the dead border term.

Scales (a hammer = 100): building points price a hammer 150, a food 200 (133), a commerce 70 (47),
a gold 80 (53), a beaker 90 (60), a culture point 40 (27). The derived values sit on that scale (no
new one): an angry citizen made content on a 2/1/1 plot 620 (413: 4.1 hammers a turn), a grown
citizen at full share 220 (147), a health point now 200 (133), against the tiers' 180/100/35
(120/67/23) and 120/60/20 (80/40/13). In civic points (a point a turn) the same citizen is 2 x 20
+ 15 + 9 = 64; the civic scale's 4 (commerce from percentages), 9 (an improvement's commerce) and 15
(a gold of upkeep) stand to building points at x17.5, x7.8 and x5.3 against x10 for food and
hammers, the mismatch the civic counterfactual must reconcile.

## The copy bound counts the copies (2026-12-06; not kept)

docs/AI_ARCHITECTURE.md, Phase 1c, after its cost bound (the entry below). The assault forecast's
bound on copies of the game (`FORECAST_MAX_ASSAULT_COPIES_MADE`, 24) counted the plans with
summons, and a forecast it cut short read low. The change counted the copies the forecast's memo
made instead (a plan made again from a kept copy cost none; the memo kept the 2 most recently
used), so a cut forecast played on. Measured on seeds 1-12 (300 turns, six civs, Standard) with a
throwaway build that traced each strike phase and step under both rules; acting on the old rule,
it played the same games as master.

1. **Why it made sense.** Of 1,804 assault calls, the bounds cut 115 short, and 58 of those,
   played again without bounds, decided the other way at a bar, every one from no to yes (the
   entry below). 38 of the 58 needed no more than 24 copies.
2. **What the games showed.**
   - *The firings.* The rule changed the play in 7 of the 12 games; the other 5 were the same
     games. Each changed game was the same up to its first firing, so those 7 come in pairs (the
     city's next 5 turns in each game):

     | Seed, turn | Old rule | New rule | Old: lost, taken | New: lost, taken |
     |---|---|---|---|---|
     | 1, 183 | waited a turn to concentrate (78%) | struck (100%) | 2, in 2 turns | 5, that turn |
     | 2, 111 (barbarian) | declined (25%) | struck (68%) | 7, next turn | 5, next turn |
     | 7, 167 | struck (5%, on the trade) | held (15%) | 4, that turn | 0, in 2 turns |
     | 8, 225 | pressed on (on the trade) | stopped | 0, next turn | 0, next turn |
     | 9, 231 | struck (0%, on the trade) | declined | 7, next turn | 1, not taken |
     | 11, 235 | declined | struck (on the trade) | none | 0, not taken |
     | 12, 283 | declined (30%) | struck (75%) | none | 8, next turn |

     In all: cities taken 5 -> 5, attackers lost 20 -> 19, battles 67 -> 45. Three of the 7
     moved from yes to no, and 4 were decided on the trade, not the chance to take the city: a
     run cut short also stops counting both sides' losses, so the bound moves the trade too (the
     old rule struck on it twice at 0-5%).
   - *The estimate.* At the first step of the strikes that fought where the two rules' estimates
     differed (41 in the two runs), the city fell that turn 80% of the time; the old rule said
     44% on average, the new one 73% (Brier 0.47 -> 0.31). The traced second forecast ran without
     the forecast cache, which can answer with an earlier turn's forecast (another seed), so part
     of each difference is sampling. The new rule was closer in both runs (0.50 -> 0.28 acting on
     the old rule, 0.43 -> 0.33 acting on the new).
   - *The probes* (seeds 1-12, the probe in slot 0). The Rush (Hippus) and Horde (Doviello)
     games parted in 3 and 2 of the 12. The probe's cities at turn 300: Rush 6.2 -> 6.2, Horde
     5.3 -> 5.3. All strikes in the Rush games took 213 -> 231 cities (3.0 -> 2.9 attackers lost
     a city), in the Horde games 163 -> 162.
   - *Guardrail* (`ai_metrics.py`, seeds 1-12, against the `ab.sh` base games): military at turn
     100 14.1 -> 14.1; techs at turns 200 and 300 35.3 and 51.1 -> 35.2 and 49.8; cities captured
     from civilizations 187 -> 192, from barbarians 70 -> 85, by barbarians 56 -> 68; eliminations
     54 -> 63; wars 430 -> 495 (7 games part).
   - *Cost* (seeds 1-12, each seed's two games back to back, telemetry off): game CPU +4% (median
     of the per-seed ratios, 0.95-1.41), +10% in all (one game +41%). The slowest turn of the
     median game took 0.75 -> 1.12 s of wall clock (the worst 2.6 -> 3.9 s), past the 1 s
     proposed in open question 3. Without bounds, a cut call took 80 ms (median, up to 2 s).
3. **What it implies.** The bias is real and lands on the large assaults: the strike's estimate
   of 30 attackers or more is cut short 39% of the time, and the ledger's `strike3` reads low
   there. Playing the cut runs out is the costly part of a forecast, and at the decisions it
   moved it took the same cities for the same losses. A correction that costs nothing is left to
   try: keep the bound and stop counting a run cut short as a failure (its own bias, since the
   cut runs are the long assaults, to be checked against the unbounded re-runs first), and do not
   count a cut run's trade as if the battle had ended.

## The cost of the pressing-on forecast (2026-12-06; kept)

docs/AI_ARCHITECTURE.md, Phase 0 (the timing base) and the cost Phase 1c left unbounded (the
entry below, "Cost"): three speed-ups that play the same games (docs/PERF.md, "Done (December
2026)"), and the bias of the assault forecast's bounds, measured on the way. Timing: `ffh stats`,
seeds 1-24, Standard, 6 civs, 300 turns, Quick, telemetry off; the base (`5eaa0e4`) and the
change of a seed run next to each other, one CPU slot each, host load 4.0-10.8 (median 7.6).

1. **Why it made sense.** The strike's assault forecasts took 12 s of a 300-turn game, and fewer
   runs did not cut it: the cost is the battle plans a call builds. A throwaway profile of the
   base (seeds 1, 3, 4, 8, 9, 11; 331 s inside the games) put 108 s in the assault forecasts,
   73 s of it in copies of the game. A plan whose battle calls summons plays them in a copy of
   the whole game, made by a save and a load (19.6 ms each, 3,745 copies); 82% of the copies were
   the same as one the call had made before. And the AI's second look (60 runs, near a bar)
   rebuilt every plan its first look (20 runs) had made: 175 second looks, 21 s.
2. **What the games showed.**
   - *The speed-ups*: a copy by cloning the saved fields (`Game::scratch_copy`), one copy for
     the plans of a call with the same summons (`SummonCopies`), and both looks in one call
     (`engage_forecast_assault_staged`). Game CPU, change / base, median of the 24 per-seed
     ratios: 0.642 (0.38-1.00). Medians 41.4 -> 29.2 s a game (138 -> 97 ms a turn), against
     32.5 s before 1c (`7794856`, seeds 1-12; change / before 1c 0.884). The slowest turn of the
     median game 3.6 -> 0.76 s of wall clock (worst 13.0 -> 4.0 s). Huge (`ffh autoplay`, 300
     turns): 11 civs 207 -> 100 s (slowest turn 118 -> 10.5 s); 18 civs 437 -> 266 s (turns over
     5 s 23 -> 2). The AI controller is 78-90% of a turn after (87-94% before).
   - *The same games.* `perf-ab.sh same` (every turn's units, cities and checksum, and the save
     hash) identical on D1, D3 and D4 and on soak games 22 and 24; the `ffh stats` output other
     than its timings identical on all 24 seeds; the Huge games identical turn by turn; the
     guardrail (`ab.sh`, seeds 1-12) the same games. Soak 25 panics on both builds at turn 275
     (a vassal open-borders invariant), so `perf-ab.sh same --soak` cannot finish on this base.
     The final sync checksum is no evidence here: `Game::calculate_sync_checksum` folds to
     00000000 on 37 of the 300 turns of the 11-civ Huge game and on 159 of the 18-civ one.
   - *Not the cost*: repeated ring calls. Calls with the same inputs as the previous turn's
     were 6 s of the ring's 56 s, so a memo across turns would save little.
   - *The bounds' bias.* A forecast that reaches a bound ends the run where it stands, counted
     as the city not falling, so a bounded forecast reads low. Each bounded call played again
     without bounds (seeds 1-12, after the speed-ups): 115 of 1,804 assault calls were cut short
     (6.4%), 109 by the bound on copies (24 made) and 4 by the bound on plans (256). The share
     grows with the force: 1 of 396 calls with 1-4 attackers, 33 of 391 with 10-14, 15 of 78
     with 20-29 and 17 of 44 with 30 or more. 58 of the 115 decided differently at a bar (the
     ring's bar or 90%, the strike's start or go-on bar), every one of them from no to yes:
     31 ring tests and 27 strike steps. The copy bound counted the plans with summons, not the
     copies: since the memo a plan that reuses a copy still counts, so under a bound of 24 no call
     made more than 5 copies (99% made 2 or fewer). Unbounded, the cut calls made 4 copies
     (median); 33 needed more than 24.
3. **What it implies.** The cost of a forecast is its plans, and the plans' cost was copies of
   the game, most of them the same copy again; the bounds are for memory and time, so they
   should count what costs memory and time. Counting the copies is an AI change, since the
   58 verdicts it moves are decisions: measured at those firings in the entry above (not
   kept). Left for speed: the
   single-battle forecasts and the waves still copy the game without a memo across calls (31 s
   over 12 games), and the battle forecasts of every kind are still about 40% of a game's time.
   The proposed turn-time budget is open question 3 of docs/AI_ARCHITECTURE.md.

## The undefended barbarian falls, counted; the Palisade before the siege (2026-12-06; counted; two `FortifyBuilding` variants measured, not kept)

**Since:** `FortifyBuilding` was built on `lost_with_building` and kept (2026-12-07; "The
fortification demand on `lost_with_building`", above).

docs/AI_ARCHITECTURE.md, Phase 5b and section 7.5: recount the cities lost to barbarians, then
build the half the counts point to. Counted at Quick on seeds 1-12, 300 turns, six civs,
Standard, base `7794856`, with a throwaway instrument: each AI city with a raider within 6 plots
or besieged, at the end of its owner's turn (its garrison, guards and their type, threat, queue,
the ladder's or the governor's choice, the guard upgrade it could build and in how many turns,
the owner's land military within 5 plots with the military chain's job of the last 5 turns).

**The counts.** 60 AI cities were taken by barbarians (5.0 a game; 46 on seeds 1-6, against the
71 of section 7.5). 16 of them had changed owner without conquest or trade at most 6 turns
before (14 revolted in from the barbarians): a change of owner removes the guards, so they had
none (seed 1: one plot revolted in and fell again four times; seed 6: two plots of one player,
six times). The other 44:
- **The defender at the first engagement** of the last siege: the guards full in 42, no soldier
  in 10. (The autopsy's `def_n`, and so section 1.2's "undefended", counts soldiers: guards have
  no combat rating.) At the fall no soldier in 35. The guards at the fall: Town Guards 24, Palace
  Guards (capitals) 11, Wall Guards 5, Palisade Guards 4.
- **What the city built**: a defender led its queue at the fall in 43 (Warrior 33, Bloodpet 5,
  Archer 2, Wood Golem 2, others 2), put there by `production` 32, `emergency` 8,
  `governor_yield` 2, `governor` 1, `expansion` 1; 33 were governed.
- **Survival**: the garrison was endangered (`oracle::garrison_endangered`) within 20 turns of the
  fall in all 44, and the emergency switch or the governor's yield wrote in 26; 17 gained no
  soldier in those 20 turns. At the first engagement the city's best defender was 7 turns or
  more away in 24 (16-17 turns in 11).
- **The raider in sight**: within 3 plots for 3-5 turns before the fall in 12, 7-8 in 6, 11 or
  more in 26; within 6 plots 8 turns or more in 39. First engagement to the fall: 1 turn in 8,
  2-4 in 15, 5 or more in 21.
- **The owner's units within 5 plots**, in 29 of the cities: garrisoning another city (16 cities,
  33 units), `DefendCity` (10, 31), walking to a garrison (8, 9), in the field (6), an operation
  (1). With the city's garrison they matched the raiders' attack within 4 plots at the first
  engagement in 9. The owner attacked the besiegers within 2 plots in 15 (30 attacks, 20 won, 17
  raiders killed for 9 units).
- **The sieges**: 454 battles, 330 of them a lone soldier or two wiped out with no loss to the
  band; the defenders lost 510 units, the bands 47. A soldier is its own squad and defends before
  the guards (docs/SIEGES.md), and a band attacks when its forecast against the defending squad
  wins or the trade favours it (`units::band_goes`): each soldier trained during a siege was
  attacked alone.

Survival already fires (the production half of 7.5 has nothing left to switch), the nearby units
could rarely match the band (the 3a half), and what the cities built died alone. The guards'
upgrade looked like the lever: over every episode of a raider within 6 plots of a non-capital
city whose raiders within 4 plots reached twice its garrison's defense, Town-Guard cities were
attacked in 38% and fell in 11% (41 of 362), Palisade-Guard cities attacked in 26% and fell in 1%
(1 of 80). The Palisade needs no tech and costs 40; when a raider first came within 6 plots, 32
of the 44 could build a guard upgrade, 17 in fewer turns than the raiders took to attack. Two
variants of section 7.2's `FortifyBuilding` demand (`production::fortification`: in a city with
Town Guards and no enemy next to it, as a besieged city's guards keep their type, the building
that raises their rank soonest), base / new:

**1. The Palisade before the soldier (not kept).** While the garrison is endangered, the upgrade
before the soldier: the ladder's step 1, the governor's garrison step, the emergency switch, the
governor's yield. Firing episodes (consecutive turns of the condition; in the base, the same
condition with the soldier chosen) 386 / 338. Within 20 turns of the last firing the city fell
to barbarians in 25 (6.5%) / 29 (8.6%), to a civilization in 45 / 25. The guards were upgraded
before the siege or the first attack in 60 / 94 episodes; the siege came first in 166 / 146, and
those cities, now without their soldier, fell to barbarians 10 / 17 times. By the Palisade's
build time at the firing: 5 turns or less 8 of 153 / 2 of 81, 6-10 turns 9 of 106 / 9 of 77, 11
or more 8 of 127 / 18 of 180. 17 / 25 cities fell to barbarians within 30 turns of a firing:
at the fall all had no soldier and no Palisade in the queue, 16 / 25 were besieged, and 17 / 20
still had Town Guards. Rush probe (Hippus, seeds 1-6), the standard AIs: at the firings falls to
barbarians 4 / 7, to civilizations 44 / 26; the Rush took 42 / 50 cities.

**2. The Palisade before the siege (not kept).** The same building once the garrison is in place
(after the ladder's quota, after the governor's garrison step) while a barbarian lair or unit is
within 6 plots; an endangered city trains its soldier as before. Episodes 867 / 712 (city-turns
9,098 / 5,383; the step chosen on 4,101). Thirty turns after the start the guards were Palisade
Guards 119 / 322 times, Town Guards 367 / 124, Wall Guards 175 / 93 (after the Palisade, the
Walls raise the guards two ranks instead of three, and `building_value` credits them a third
less). At the first attack in the episode's span the
guards were Palisade Guards 9 / 50 times of 161 / 159; attacked, Town-Guard cities fell to
barbarians 27 of 126 / 19 of 91, Palisade-Guard cities 1 of 9 / 6 of 50. Within 30 turns of the
episode the city fell to barbarians 29 (3.3%) / 26 (3.7%), to a civilization 33 / 26. Rush probe
(seeds 2-6): at the firings falls to barbarians 8 / 0, to civilizations 19 / 28; the Rush took
33 / 41 cities.

Broad, in diverged games and not the criterion: cities taken by barbarians 60 / 101 (variant 1)
/ 99 (variant 2), carried by a few seeds (seeds 1 and 3 had 64 of variant 1's, 21 in the base;
seeds 2, 9 and 11 had 51 of variant 2's, 6 in the base); cities taken by civilizations 223 / 188
/ 185. No guardrail was
played: neither variant was kept.

**3. What it implies.**
- The 1% against 11% was confounded: the cities with a Palisade were the ones that had had the
  time and the hammers for it. Built on demand, attacked Palisade-Guard cities fell in 12%,
  Town-Guard ones in 21%, and what the demand cost (the soldier in variant 1, Walls and other
  builds in 2) took back what it saved. `FortifyBuilding` wants Layer 1's `lost_with_building`
  (7.2): the forecast of this city with the upgraded guards against the band in sight, not a rate
  read off other cities.
- Many of these falls are small cities (population 1-2 in 17 of the 44) whose soldier was 7 or
  more turns away at the first engagement (24 of the 44): an order in the city comes late, the
  garrison they lack has to come from elsewhere (3a), and the nearby units matched the band in 9
  of 44.
- The lone soldier: 330 of the 454 siege battles were a soldier or two fighting before the
  guards, alone. Whether a soldier in a city fights in the guards' squad was a rules question for
  the owner (docs/SIEGES.md); for the AI, a soldier trained during a siege buys one battle.
  **Decided (2026-12-06): no.** Soldiers do not fight in the guards' squad; no rule changed
  (docs/SIEGES.md, "Squads").
- The 16 cities that changed owner without conquest (14 revolted in from the barbarians) and
  fell back within 6 turns without guards were a rules question too. **Decided (2026-12-06):** a
  city that flips (a culture revolt, a spell, a new civilization) gets its full squad whole; a
  conquered one gets it at 10% HP; a mustered guard comes at 25% HP and heals once the siege
  ends; a hand-over passes the old squad on as it stood (default, 2026-12-07) (docs/SIEGES.md, "A
  change of owner"; the entry "City guards after a change of owner" above).

## The attack estimate on fresh seeds, its cost, and `holds2`'s middle (2026-12-06; ledger only)

docs/AI_ARCHITECTURE.md, Phase 1b, P2-P4; docs/CALIBRATION.md, "P2", "P3", "P4". No decision reads
anything here; `forecast::holds` (read by `world_rituals::locked`) is unchanged. Games: seeds 1-6
(the levels' seeds, again) and fresh seeds 102, 103, 105, 106, 300 turns, six civs, Standard,
`FFH_AI_SHADOW_THREAT=1`, base 690ba75 (seed 101 killed for memory at turn 241 on the shared host,
104 stopped unfinished); cost paired in process with telemetry off on seeds 101 and 102.

1. **Why it made sense.** `threat.rs`'s levels (`P_TARGET`, `P_NEXT`, ..., `P_BARBARIAN`) were
   read off seeds 1-16 and never checked elsewhere; it cost 2.8 times the game's own time; and
   `holds2`'s answers between 10% and 90% barely ordered the losses. Before any gate reads either
   half of the defensive question, each had to hold on fresh seeds within a turn's budget.
2. **What the games showed.**
   - *P2, barbarians.* Rated 1% for any city a barbarian stack reaches; bands attack a city they
     stand next to on the trade since 2026-12-01, after the levels were read: 43-59% within the
     horizon for a stack one move from the city (2,619 player-turns on the fresh seeds), 11-19%
     for any in reach. That slice is the whole of the ledger's negative skill (`incoming3/6/10`
     -0.12 / -0.23 / -0.41 on the fresh seeds; without a barbarian stack +0.14 / +0.16 / +0.10).
     `P_BARBARIAN` is now 57 / 8 / 4 / 2 by the barbarians' soonest stack (0 / 1 / 2 / 3+ turns,
     read off seeds 1-6): skill on an attack by anyone within 3 / 6 / 10 turns +0.00 / -0.01 /
     -0.03 -> +0.26 / +0.24 / +0.22 on the fresh seeds' trace (40,325 city player-turns).
   - *P2, civilizations.* On seeds 1-6 the near cells hold (target taken next turn: 41-59% within
     3-10 turns against 40); on the fresh seeds, with more war, they run 1.2-1.5 times the rule
     (60-62%), and the cells the rule puts at 1% hold 3-26% (target 3+ turns out), 2.5-13% (next
     city 3+ turns out), 3-4% (reached, not taken). Refit, 0.02-0.03 of skill more.
   - *P3.* A directional baseline (`threat::Approach`: per owner, its soonest stack within 3 turns,
     a level by eta and heading read off seeds 1-6, no forecast) scores on the fresh seeds'
     civilization attacks within 3 / 6 / 10 turns +0.127 / +0.149 / +0.133 against threat.rs's
     +0.131 / +0.116 / +0.080 (refit +0.157 / +0.138 / +0.111), at the same AUC (0.97 / 0.90 /
     0.81), for 0.24-0.70 ms a player-turn (0.4-0.8% of the game's own time). threat.rs's forecasts,
     each now screened with 10 battles first and the reinforcement search skipped where the city
     holds as it stands: 389 -> 141 ms a player-turn on seed 101 (229% -> 83%), 28.4 -> 15.2 ms on
     seed 102 (94% -> 50%), with the same answers (seed 101 every tenth of 9,610 city player-turns;
     seed 102 3 of 10,795 attack answers). What is left is the battle plans of large armies.
   - *P4.* `holds2` within 10-89: AUC 0.58 (188 answers), observed 33-56% with no trend. 40% of
     those answers saw no attack within 10 turns (3 of 75 cities lost); a civilization's attack
     within 0-1 turns took the city at any pct (23 of 25); a band's was ordered by it (lost 12% at
     0-9 to 68% at 90-100); attacks 2-10 turns later took 33-47% of the 0-9 bin's cities. Pressing
     on (`holds3`) orders the middle no better (0.56-0.60) and over-predicts (skill -0.73 / -0.26);
     multiplying by the chance of an attack by eta does nothing (0.741 -> 0.744); reading the two
     attackers apart (a civilization's stacks: the chance of a loss by their turns; a band's: the
     chance it attacks x the pct) lifts AUC 0.741 -> 0.791 and skill -0.04 -> +0.12.
3. **What it implies.** The attack half is cheap and the expensive one buys nothing on it: Layer
   1's chance of an attack should be the baseline (refit with the rules' changes, barbarians and
   civilizations apart), and the forecasts kept for the battle half, where `forecast::holds`
   already runs for the cities within 2 turns. The battle half is not what `holds2`'s middle
   lacks: a civilization's attack is the loss, a band's battle is what the forecast orders. The
   barbarians' level moved with a rules change (the bands' city attacks): any level read off games
   must be re-read when the rules it counts change. Not done: `lost2`'s battle half for bands (the
   force forecast as waves takes 26% of the cities it rates 50-59% with the new levels; bands
   fight one battle a turn and do not press on).

## The strike on the pressing-on forecast (2026-12-06; kept)

docs/AI_ARCHITECTURE.md, Phase 1c, the first gate: two changes to the strike
(`campaign::strike_forecast`, and the ring test of `build_op` that starts it), each measured
against the one before it on seeds 1-12 (300 turns, six civs, Standard, base c531734) with
throwaway telemetry (each strike step under both forecasts, who ordered each battle, the cities a
battle emptied) and two measuring switches, removed after.

1. **Why it made sense.** P1 (docs/CALIBRATION.md, "P1: the near-zero bin") found the strike's
   estimate wrong where it acts: of the strikes forecast under 10% that took the city, 68 of 75
   rise to 50% or more when the forecast presses on as the rules allow, and the forecast that
   does (`strike3`) missed above the bin because the strike stopped where it assumed the attack
   would go on, or left a city its battle had emptied standing empty.
2. **What the games showed.**
   - *Emptied, not entered (first).* An order from a plot names no squad: the rules send the
     plot's strongest and, when the battle leaves the city with no defender, move the ordering
     unit's group in (a unit of it that fought, whatever its moves left, and those with moves
     left). The strike ordered by its best launcher on the plot, split out of its stack; that
     unit was in the squad that fought in 553 of 1,373 battles (40%), and a unit outside it had
     not fought and moved in only with moves left. In the base 10 cities were emptied with no
     defender in sight and nobody moved in (the striker took 6 of them within 5 turns, 4 not);
     21 more were walked into by the strike's own move after its battles. The change orders each
     battle by a launcher in the squad the rules send (`fighting_squad`), else by that squad's
     own best unit (another stack's squad on the plot: 13 of 1,373 battles). Emptied and left
     standing 10 -> 0; strike captures 139 (118 by the battle, 21 walked into) -> 140 (all by
     the battle), retaken within 10 turns 4 -> 6; strikes that fought 363 -> 301 (38% -> 47%
     took the city), attackers lost 636 -> 636, strikes wiped out 5 -> 2. Not kept: joining the
     whole fighting squad into the ordering unit's group (so the whole squad moved in). Every
     city taken then held the squad that took it: on seeds 1-4 the ring phases fell 329 -> 159
     and the strikes that fought 121 -> 69.
   - *The pressing-on forecast (second).* The strike starts and goes on by
     `forecast::decide_assault` (each battle the plot's strongest squad, a unit that fought the
     city fighting it again, up to 3 battles a turn) instead of the waves (each unit once, a
     plot's units as one force in the auto formation), at the same bars. Of the phase decisions
     the two forecasts split on, the waves struck where the assault holds 201 times, the
     reverse 49. At the firings (the steps the two forecasts decide differently; before: acting
     on the waves, after: on the assault, the other forecast traced beside it):

     | Firing | Before | After |
     |---|---|---|
     | start, the assault holds | 111 fought, 3 taken, 131 attackers lost; 31 taken by the striker within 5 turns | 54 held; 15 taken within 5 turns |
     | go on, the assault stops | 88 fought on, 4 taken, 248 lost | 53 stopped (60 lost in the battles before), 0 taken |
     | start, the assault goes | 8, none fought | 22 fought, 6 taken, 66 lost, 1 wiped out |
     | go on, the assault goes | 13 stopped, 0 taken | 18 fought on, 8 taken, 61 lost |

     In all: strikes that fought 301 -> 215, cities taken 140 -> 129 (retaken within 10 turns 6
     -> 5), attackers lost 636 -> 416 (4.5 -> 3.2 a city taken), defenders killed 1,181 -> 972,
     strikes wiped out 2 -> 2. In the games: cities captured from civilizations 182 -> 171, from
     barbarians 112 -> 116, by barbarians 103 -> 105; eliminations 62 -> 67.
   - *The ledger* (docs/CALIBRATION.md, "P1c"). `strike3` on its acted slice: predicted 47%,
     observed 39%, skill +0.53 in the base; 77% / 61%, +0.17 after (all answers +0.48 -> +0.45,
     precision at 50% 70% -> 71%, recall 91% -> 96%). The acted slice is now chosen by the
     estimate itself, and from 60% to 89% it took the city 33% to 44% of the time: of the 49
     acted misses at 60% or more, the go-on gate stopped 44 (at a median 35% for the rest of the
     assault).
   - *The probes* (seeds 1-12, the probe in slot 0 against five standard AIs; the measuring
     build, the changes off and on). Rush (Hippus): the standard AIs' strikes took 111 -> 143
     cities (3.9 -> 3.8 attackers lost a city); the Rush held 5.0 -> 3.4 cities at turn 200 and
     4.8 -> 2.5 at 300 (means over the 12 games; fewer at the end in 8 of them) and lost 1.9 ->
     2.6 a game to civilizations. Its own strikes, the same code: 124 -> 69 fought, 75 -> 59
     cities taken, 221 -> 138 lost (2.9 -> 2.3 a city); at its own firings the waves had sent 44
     strikes that took 1 city for 54 units, so its fewer captures are not those. The variant
     below (the ring as a screen; games part from the first difference) left the Rush 4.2 and
     4.6 cities at turns 200 and 300 (fewer at the end in 7 games, more in 4): 12 games do not
     settle the Rush's cities. Horde (Doviello; 11 base games: seed 11 panics on the base build
     in caravan movement, a rules-engine crash of its own): a game, the standard AIs' strikes
     took 6.7 -> 10.3 cities (3.9 -> 2.9 lost a city), the Horde's 3.1 -> 3.5 (3.6 -> 2.7); the
     Horde held 5.9 -> 6.6 cities at turn 300.
   - *Guardrail* (`tools/agents/ab.sh`, seeds 1-12, 300 turns, against c531734): military at
     turn 100 12.7 -> 12.7; cities captured from civilizations 179 -> 171, eliminations 68 -> 67;
     techs at turns 100, 200 and 300 9.7, 24.4 and 34.9 -> 9.8, 25.0 and 36.0. Barbarian cities
     changed hands more often both ways (taken from the barbarians 92 -> 116, by them 81 -> 105,
     most of it in 3 games; barbarian cities at turn 300 5.2 -> 5.2). Wars declared 655 -> 433:
     two base games of war and peace over and over (193 and 100 wars) make most of it.
   - *Cost* (seeds 1-12, telemetry off, base and new back to back in one CPU slot): the strike's
     assault forecasts took 142 s in the 12 games (12 s a game, 40 ms a turn), a third of the
     base's game CPU (419 s); the games' CPU rose 38% in all (+33% the median game; the games
     part, so the rest is theirs). By site (seeds 1, 3, 4, 8): the phase's ring test 77%, the go-on
     18%, the start 5% (its first look is mostly the ring's, from the cache). A ring call took
     91-165 ms, the waves 5-12 ms. Not kept: the ring test as a screen (10 runs, 20 within 30
     points of a bar; the strike's own test in full). It decided as well (214 fought, 138 taken,
     413 lost; `strike3` acted skill +0.14) and did not save time: a ring call took 57-252 ms at
     10-20 runs. The cost is the battle plans a call makes (one per squad, formation and
     defenders left, shared by its runs, at most 256), not its runs. Not bounded: a bound needs
     fewer assault calls on the ring (a cheaper screen that leaves the gate as it is) or cheaper
     plans in `ffh-core`.
3. **What it implies.** A gate and the estimate it reads must describe the same act: the order's
   squad decides who enters, so the orderer must be of it; the forecast decides whether a strike
   starts, so the strike must go on by it. What is left is the go-on gate itself: the estimate
   is of the assault pressed on to the end, the strike stops when the rest falls under its bar,
   so a strike started at 60-89% took the city 33-44% of the time. Next: either a forecast that
   stops where the strike stops (the gate inside each run) or a lower bar to go on once started,
   judged at its firings. The field attacks and the field armies' group assault
   (`military::assault_forecast`, whose later battles are ordered by a unit of the pool that
   need not be in the squad sent) read the waves.

## The raiding party's walk, continued (2026-12-06; `merge_here` keeps off the party's units: kept; the walk's reach from the rules: kept, a no-op; the war's view at the declaration and the party not taking units: not kept)

**Since:** the party's tag is set again after the skip (2026-12-14; "The raiding party's tag",
above).

The three causes the previous entry left, one change each, in its own commit. Throwaway trace
(seeds 1-12, 6 civs, standard maps, 300 turns, telemetry on), base `02ffaec`; each change judged
at the turns it fired, then checked on seeds 101-112.

A recount on the base, by the first thing that stopped each declared party that never stood on
the enemy's land. Of 55 raid wars the rule declared, the declared party stood on the land in 25
and some party in 30; 12 ended quiet, 23 by peace, 19 escalated, 1 at the cap; 82 takes, 1006
gold. The 30 declared parties that never arrived:

| first block | parties | the war ended |
|---|---|---|
| still walking | 12 | 8 escalated, 2 quiet, 1 peace, 1 cap |
| no longer the party (the walk's tag cleared by another order, or the army split) | 8 | 3 escalated, 3 peace, 2 quiet |
| every plot refused for danger | 4 | 4 quiet |
| destroyed or gone | 3 | 2 quiet, 1 escalated |
| held in an invested city of ours | 2 | 1 quiet, 1 escalated |
| taken by `DefendCity` | 1 | escalated |

The danger test, 11 in the previous entry (a looser count), first stopped 4 parties.

**1. The declaration under the war's view (dropped).**
1. *Why it made sense.* Once at war the target's units are danger, and a plot chosen from the
   peacetime view is refused (docs/AI_ARCHITECTURE.md, 1.3). Built: `View::declaring` (the
   view's header and the enemies of the war the declaration makes, its cascade included
   (`team_wars_after_declaring`), with their danger); `declare_raid` tried each small army ready
   at home under it, and the party set out under it.
2. *What the games showed.* The estimator first, on the base's games: the war's view refuses
   every plot in 17 of the 55 declarations. It catches the 3 parties stopped for danger at home
   (all ended quiet; the fourth was refused on the war's last turn, 6 turns into its walk), but 8 of the 17 it refuses stood on the land: precision 3 in 17 (18%). Of
   the 38 it passes, 22 arrived and none was stopped for danger. Built and played: the first
   party's plot was refused for the war's danger 16 times. Another party passed once; 15 times
   that target was not declared on that turn. Declared 55 -> 46, a party on the land 30 -> 26,
   quiet 12 -> 13, first stopped for danger 4 -> 3. All 3 stopped on plots with no danger at the
   declaration: the target's units walked up within 2 turns. (Takes 82 -> 95 and gold 1006 ->
   1167 come from games that had diverged; not judged on.)
3. *What it implies.* The danger that stops a party is the target's answer to the declaration,
   not what stands there when it is made. The war's view cannot see it, and it refuses parties
   that would have arrived. What is left is the party's answer once on its way: the walk gives up
   at the first refusal. Reverted.

**2. The walk against the quiet window (kept as a no-op).**
1. *Why it made sense.* 34 of 66 plots were 8-9 turns away, against a quiet window the previous
   entry put at 7 turns.
2. *What the games showed.* The window is 8 turns of moves. A raid war declared on turn T with no
   squad on the other's land ends at the end of turn T + 7: the quiet count runs at the end of
   every turn, the declaration's included, and the party sets out on T. The walk's estimate
   (`reach::Flood`, turns to the plot) does not predict arrival:

   | turns to the plot at the declaration | 1-3 | 4 | 5 | 6 | 7 | 8 | 9 |
   |---|---|---|---|---|---|---|---|
   | declared | 2 | 7 | 9 | 6 | 7 | 11 | 13 |
   | the declared party stood on the land | 2 | 1 | 5 | 2 | 3 | 5 | 7 |
   | ended quiet | 0 | 1 | 1 | 2 | 1 | 3 | 4 |

   The 7 parties sent 9 turns out that arrived took 5-7 turns: the land comes before the plot.
   The 4 of them that ended quiet were stopped by danger (2), by losing the party (1), and by
   being destroyed (1). Of the 12 quiet endings, 2 were still walking: an 8-turn plot, and a
   6-turn plot whose slowest unit needed 10 turns (the flood runs at the head unit's pace; 13 of
   the 55 declared groups had a slower unit). The slowest unit's pace is no better a bar: of the
   8 parties it put past the window, 3 arrived. A shorter reach drops arrivals and saves no quiet
   ending.
3. *What it implies.* Kept only the reach read from the rules (`raid_wars::walk_turns` =
   `RAID_WAR_QUIET_TURNS`, 8; the raid waypoint keeps its 2 turns more), so the window and the
   reach cannot drift apart. Games unchanged.

**3. `merge_here` and the party (the party's units: kept; the party taking units: not kept).**
1. *Why it made sense.* `military::merge_here` (the Merge job, which runs before the party's turn
   in `military::army`) moves fresh army units on the plot into the acting group. The previous
   entry saw it take the party's fresh unit into another army's group 7 times.
2. *What the games showed.* Built first both ways (the party neither gives nor takes), then the
   first half alone. It fired both ways:
   - Given: another army's group took the party's units on its way out. The trace counted 27
     such unit moves in 3 of seeds 1-12 and 13 in 3 of seeds 101-112, but most of them were the
     party taking: as units joined the party at home it was no longer a small army, `party`
     named another army, and that army's units came next on the list. The second build
     separates them: real gives in 2 games, seed 12 at turn 80 (5 units) and seed 103 at turn
     138. The previous entry's 7 may have counted the same way.
   - Taken: at home the party took another army's units, which `party_turn` sends out of the
     group again at home; when one had become the group's head, the party lost its turn (job
     Idle). The first difference in 13 games.

   At the firings (base / new):
   - seed 12, given: the party dissolved and the war ended quiet / it stood on the land at turn
     86, 3 takes and 51 gold, and the war escalated 10 turns in;
   - seed 103, given: the same quiet ending (the party dissolved another way: its army split and
     its walk's tag was cleared);
   - taken, 10 games (seeds 2, 3, 4, 6, 102, 104, 105, 107, 109, 112): the same ending of the war
     under way;
   - seed 5, taken: 4 takes and 32 gold / 5 and 40;
   - seed 11 at turn 141 and seed 111 at turn 149, taken: the base's party lost its turn, and an
     army of 8 units, of 6 in the other, became the party (3 takes and 36 gold; 5 takes and 25
     gold, then escalated). With the change the declared party of 1-2 units set out on time,
     stood on the land the same turn or 2 turns earlier, and took nothing.

   Over the games, which diverge after the first firing:

   | | base | both halves | gives alone |
   |---|---|---|---|
   | seeds 1-12: declared / a party on the land / quiet | 55 / 30 / 12 | 51 / 26 / 14 | 57 / 31 / 12 |
   | seeds 1-12: takes / gold | 82 / 1006 | 75 / 952 | 91 / 1214 |
   | seeds 101-112: declared / a party on the land / quiet | 37 / 20 / 13 | 34 / 16 / 11 | 38 / 20 / 13 |
   | seeds 101-112: takes / gold | 65 / 735 | 54 / 604 | 65 / 735 |
   | games that differ from the base | | 15 of 24 | 2 of 24 |
3. *What it implies.* Kept: the party's units stay its own (`merge_here` leaves them out while a
   raid war is on). Not kept: the party not taking. It does what it is for, the declared party
   keeps its turn, but at its firings it made 7 takes and 53 gold fewer than the base, whose lost
   turn handed the party's role to a bigger army. The party is the first small army ready at
   home, not the strongest one: that is where the fix belongs, and with it the party should stop
   taking units it drops again.

Guardrail (`tools/agents/ab.sh`, the kept changes against `02ffaec`, seeds 1-12, 300 turns): only
seed 12 plays out differently. At turn 100, military 12.6 -> 12.5, cities 4.2 -> 4.1, techs 13.3
-> 13.4, research 37.5 -> 36.9. Over the 12 games, cities taken by civs 228 -> 219, by barbarians
71 -> 81, eliminations 85 -> 83, all of it from the one game. Flat. With both halves of change 3
(7 games differ): at turn 100 military 12.7, cities 4.1, research 37.9; cities taken by
barbarians 83, eliminations 77.

Next, by count: parties still walking when an escalation overtook the raid war (8); parties that
stopped being the party, their walk's tag cleared by another order or their army split (8); the
party's answer to danger on its way (4); parties held in an invested city (2); and which army is
the party (the first small army ready at home, not the strongest: seeds 11 and 111). Also seen, not
counted: the defence the declaration counts includes units of no army, which leave the group at
home; `raid_set_out` moves other armies' units in the group along at the declaration; and the
walk's flood runs at the head unit's pace (13 of 55 groups had a slower unit).

## Military State without its outright, the commerce term fixed (2026-12-06; not kept)

"The civic cliff" below, again on top of "Commerce percentages in plain commerce": remove
`valuation::COMMISSION_OUTRIGHT` and price the commissions' saving (`armies::commission_saving`)
at the civic gold weight as an ordinary term (`v + saving * gold_w`). Judged as that entry was:
seeds 1-12 (Quick, Standard, 300 turns, 6 civs), with throwaway telemetry that asked every reader
of `civic_value` both ways (with and without the outright, the commerce term fixed on both sides).

1. **Why it made sense.** The cliff's measurement found the civic losing to its own -25% culture,
   charged 100 times over; with that fixed, the saving was expected to price the civic in most
   reviews where its commissions pay. On the games with the outright, 79 of 3,056 civics reviews
   end differently without it, on 31 civ-games, from turn 141, median turn 267; 291 reviews had a
   saving above 0. Military State held where it would go to Arete 23 times, Caste System 19, Guilds
   4, Apprenticeship 2; adopted where the review would keep Apprenticeship (17), Tribalism (7) or
   another Labor civic (7). The saving at those reviews: 6 / 15 / 36 gold a turn at the quartiles,
   688 at most. The other readers: research chose another tech at 6 of 3,495 choices,
   `finance::escape_tech` answered differently at its 4 calls; no early review, council vote,
   election or civic deal price moved.
2. **What the games showed.** At the 31 civ-games, the 25 turns after the first firing, with ->
   without the outright, per civ-game: Military State held 20.9 -> 4.5 turns, commissions 3.6 ->
   0.8; the upkeep curve's gold 0.7 -> 26.6 a turn (t 2.2), unit costs 34.6 -> 56.7 (t 1.8),
   civic upkeep 2.2 a turn lower; research share 65.2% -> 59.1% (t -1.6), gold rate +2.7 -> -2.7
   (t -2.0), treasury -36 (t -1.3), beakers -18 (t -0.8), turns on strike 0 -> 0.5; soldiers 50
   -> 46 (t -1.9); anarchy -0.5 turns (t -4.2). To turn 300: techs -2.1 (t -2.3), turns on strike
   +1.3 (t 2.1), soldiers -5.6 (t -2.3). Whole games: the curve's gold over all civilizations
   32,481 -> 56,893, player-turns past the allowance 796 -> 1,351, turns on strike 235 -> 377;
   Military State adopted 57 -> 37 times, held 3,230 -> 1,986 player-turns. Worse at its firings:
   not kept.

   Why it loses now, from the reviews' own values (the Labor civic chosen without the outright
   against Military State without it, median gap): Arete by 2,127 points (saving 15 gold a
   turn), Caste System by 1,186 (saving 45), Guilds by 4,378 (saving 221): their XML weight
   (`ai_weight` a city: Arete and Caste System 300, Guilds 500; Military State none) is 20 to 33
   gold a turn a city at the weight 15, so at 8 cities the saving must pass 160 to 270 gold a turn.
   Against Apprenticeship (gap 107, saving 1) and Tribalism (gap 0, saving 6) the saving is below
   the switch gain (`CIVIC_SWITCH_GAIN`, 100). And the saving measured at the first firing (15.3
   gold a turn on average over the 31 civ-games) was below what the curve then cost without the
   civic (26.6 a turn over the next 25 turns): one turn's saving understated it.
3. **What it implies.** The culture term was not the only weight between the saving and the
   civic: the Labor civics' XML weights are. Removing the outright needs those weights replaced by
   what the civics do (4b's derived values: docs/AI_ARCHITECTURE.md), and a saving that looks
   ahead to the army the empire is building, not one turn's. `COMMISSION_OUTRIGHT` stays.

## Commerce percentages in plain commerce (2026-12-06; kept)

`empire::civic_value` priced a civic's commerce modifiers `commerce_modifier * commerce_rate / 25`
with `Player::commerce_rate` stored x100 (found in "The civic cliff" below): a commerce point a
civic adds or takes cost 400 civic points, the price of 27 gold a turn of upkeep at the weight 15.
The term now divides by 2,500, 4 points a commerce point, the scale it was written for and the one
a trade route's commerce has (`caravans::civic_value`). Counted on seeds 1-12 (Quick, Standard,
300 turns, 6 civs) with throwaway telemetry that asked every reader of `civic_value` both ways
(its games matched the base's checksums).

A grep of `ffh-ai` for other x100 values read as plain found none: the other readers of x100
values (`victory::culture_turns`' culture and rate, `finance::maintenance_base_x100`,
`civic_maintenance_x100` at the gold weight over 100, the trade routes' `route_pay_total_x100` and
`route_worth_x100`, `economy::can_afford_unit_at`, `crusade::gold_per_strength_x100`, the events'
`player_get_commerce_rate`) divide by 100 or compare like with like. `research::tech_value`'s
`route_worth_x100 / 2` is a weight on the research scale (50 a route's commerce point), not a units
error; left as it is.

1. **Why it made sense (the firings).** On the base's games, 1,338 of 3,046 civics reviews would
   end differently (130 of the 147 civ-games that reviewed civics): 969 where the base keeps its
   civics and the fix would revolt, 67 the reverse, 302 where both revolt to different civics;
   from turn 5, quartiles 177 / 220 / 261. By option (current: base's outcome / the fix's):
   Aristocracy kept / City States 741 (City States' -20% culture was charged 400 points a culture
   point), Foreign Trade kept / Agrarianism 355 (its +20% culture), Consumption kept / Religion 248
   (its +20% gold), Republic kept / Aristocracy 150 and / City States 92, Religion to Consumption /
   kept 60, Liberty kept / Religion 56, City States to Aristocracy / kept 54, Religion kept /
   Nationhood 52 (13 civ-games, from turn 7), Despotism to Aristocracy / City States 38. Most by
   the Malakim (266), Ljosalfar (153) and Bannor (133). The other readers: research chose another
   tech at 79 of 3,386 choices; `finance::escape_tech` answered differently at all 194 calls (the
   base's answer was mostly the tech to Mercantilism, whose +20% gold the term overpriced);
   `finance::civics_due` at all 347 (the fix would review early); council votes 4 of 116,
   elections 2 of 57; no civic deal was priced.
2. **What the games showed.**
   - At the firings: each firing civ-game's first firing, saved the turn before with the base
     build and resumed 30 turns with each build (both start their AI fresh from the save), the
     firing civilization's numbers, fix - base, paired over the forks (62 of the 130 played; the
     decision differs in every one). Over 10 turns: maintenance -4.7 gold a turn (t -8.4), gold
     rate +1.7 (t 4.3), research share +2.8 points (t 4.6), commerce -4.6 (t -5.3), culture -3.1
     a turn (t -3.2), beakers -1.7 (t -1.5); angry citizens, revolutions and anarchy flat. Over 30
     turns: maintenance -5.1 (t -9.4), gold rate +0.9 (t 2.8), treasury +16 (t 1.4), research
     share +2.9 points (t 3.4), beakers -0.3 (t -0.1), techs +0.16 (t 0.8), culture -4.7 a turn
     (t -2.8), commerce -4.0 (t -2.6), anarchy -0.2 (t -1.8), angry citizens -0.08 (t -1.3). By
     kind: Aristocracy to City States (31 forks) commerce -6.2 and maintenance -6.0 a turn
     (Aristocracy's farms give +2 commerce, City States cuts maintenance twice as deep), beakers
     0, gold rate +0.6, culture -3.1; the same with Apprenticeship to Tribalism (11) treasury +45,
     beakers -8.4, techs +0.8; Religion to Nationhood (10) flat but for a revolution more (+0.9).
   - The played games, from each firing civ-game's first firing to turn 300 (100 civ-games, base
     -> fix, per civ-game): techs gained +2.1 (t 1.9), maintenance -4.0 gold a turn (t -3.9),
     revolutions -1.2 (t -6.5), culture -42.5 a turn (t -4.2), angry citizens flat, turns on strike
     +0.45 (t 1.9).
   - Whole games, every civilization: research 90.3 -> 99.4 beakers a turn, techs at turn 300
     37.7 -> 39.5, gold rate +0.73 -> +1.21 a turn, maintenance 9.65 -> 7.40, culture 50.0 -> 24.1
     a turn, revolutions 585 -> 436, anarchy turns 522 -> 392, angry citizens 0.750 -> 0.739,
     turns on strike 208 -> 235 (on 11 civ-games -> 13; the largest 115 in the base, 84 in the
     fix). The civics held at turn 300: Republic 54 -> 0, Liberty 37 -> 2, Foreign Trade 56 -> 2,
     City States 13 -> 94. Cultural victories by turn 300 2 -> 0 (the same Lanun, 9 and 26 turns
     from theirs in the fix's games, take Liberty later, once their culture is high); culture as
     the victory goal at turn 300 in 11 games -> 2.
   - The guardrail (`tools/agents/ab.sh`, base 677a161, seeds 1-12, 300 turns, Standard, 6 civs;
     `ab_compare.py`, per-civ means, paired t over seeds): military at turn 100 12.6 -> 12.1
     (t -0.8); cities lost to barbarians 6.75 -> 7.25 a game (t 0.4), taken by civilizations 14.9
     -> 14.1 (t -0.5); eliminations 5.7 -> 4.0 a game (t -1.8); research 22.1 -> 20.0 beakers at
     turn 100 (t -2.5), 95 -> 88 at 200 (t -0.6), 112 -> 124 at 300 (t 0.6); culture at turn 300
     -57% (t -5.6). The turn-100 research fell as much at civilizations with no firing by then
     (61, -1.7 beakers each) as at those with one (15, -1.7): the games' divergence, not the
     firings. Flat on the guardrail's terms. Also moved: wars declared 54.6 -> 29.6 a game (t
     -2.2) and peace made alike, most in the seeds with the most vassals (seed 9: 193 -> 60),
     cities handed to vassals 78 -> 27; no war decision reads a civic, and this was not followed.
3. **What it implies.** A units fix: kept. Culture falls where the base bought it at a hundred
   times its price; nothing in `civic_value` reads the victory goal, so a civilization going for
   a cultural victory prices a culture point as any other does (docs/AI.md, Known gaps). The
   scales left in `civic_value` disagree: 4 points a commerce point from a percentage, 9 a raw
   commerce point from an improvement, 15 a gold of upkeep (40 broke); Aristocracy's farms (-1
   food, +2 commerce) come out at -2 a farm, which is why City States, with twice its distance
   maintenance cut, now wins most governments. That is 4b's work (docs/AI_ARCHITECTURE.md), not
   changed here.

## The tier-1 back row without healers (2026-12-05; kept)

Found in "The back row past tier 1" below: `production::back_row_unit` gave the squads' tier-1 back
places to the Mender (`UNIT_NOVICE`) and the Malakim's Lightbringer, healers. Now it leaves out a
unit whose action from the row it prefers is a heal (`GameData::engage_kind`, from the unit's rows
in the data, not its name). Counted on seeds 1-12 (Quick, 300 turns, six civs, Standard) against
the build with "The governor's yield to defense", both with throwaway telemetry (the units new in
each city with their unit AI; each engagement's unit types, tiers and foe); the lab is `ffh
battles`, 400 runs a setup.

1. **Why it made sense.** A healer in the middle or rear row heals and deals no damage. The lab,
   squads against Warriors in the open: five Warriors against five win 50.5%; three Warriors with
   two Menders 22.8%, with two Slingers 55.0%, with two Mystics 62.3%, with a Mender and a Slinger
   35.3%; three places (Warriors against three, 49.5%): a Mender 41.5%, a Slinger 62.3%, a Mystic
   47.3%. In a forest (Slingers at half) two Menders 22.8%, two Slingers 23.0%, two Mystics 62.3%:
   never worse than the Menders. In the games the healers had 150 of the 796 back-row units trained
   with the attack AI (138 Menders, 12 Lightbringers; 514 Slingers, 131 Mystics). Of 1,931 AI
   attacks whose attackers were all tier 1, 168 had a healer: at cities 25, which took the city
   12.0% of the time where squads without one took it 29-30%, losing 0.92 attackers a battle
   against 0.58-0.79; in the field against barbarians and civilizations 51, won 70.6% against
   78-79%; 25 healers lost.
2. **What the games showed.** Healers trained with the attack AI 150 -> 6 (other paths); Slingers
   514 -> 498, Mystics 131 -> 133 (the games diverge: attack units 7,289 -> 6,949). Attacks with a
   healer 168 -> 108, 83 of them by turn 50, mostly the starting squads' (a Mender or a
   Lightbringer beside Militia), 85 against animals, 7 at cities. Squads with a Slinger or a
   Mystic: at cities 128 attacks, took the city 31.2% (29.1% before); in the field against
   barbarians and civilizations 301, won 69.1% (78.3% before), against a harder mix (70%
   barbarians against 58%): squads of the same make-up (one Slinger) won 69.5% against 78.3%, so
   the gap is the foes, not the back row; front-only squads 78.4% / 78.9%. The guardrail
   (`ab.sh`, seeds 1-12, at turn 300, before / after): cities 3.9 / 3.8, population 26.1 / 24.6,
   techs 33.7 / 36.5, military 28.3 / 25.8; cities captured from civilizations 196 / 198, by
   barbarians 79 / 75; eliminated 67 / 66. Nothing broad.
3. **What it implies.** The rule's candidates are now what the lab says helps a tier-1 squad. A
   healer may still pay where battles are long (several rounds, a siege), not in the AI's tier-1
   fights; it would come from the formation for the target, not from `back_row_unit`.

## The governor's yield to defense (2026-12-05; kept)

docs/AI_ARCHITECTURE.md, Phase 2: the governor undid its own defence yield (`governor>governor_yield`
in `vital_signs.py` section 11). Counted at Quick on seeds 1-12, 300 turns, six civs, Standard,
base 677a161, with a throwaway instrument: every endangered governed city before the yield (its
garrison, threat, quota and queue, the governor's and the ladder's choices), its queue after
`place_empire_orders`, the units new in it (city guards left out, as they are recreated).

1. **Why it made sense.** `yield_to_defense` fires on `oracle::garrison_endangered` (no defender,
   the guards alone against half their defense, or a threat above 1.5 times the defense). The
   governor's garrison step and the ladder's step 1 test the same, with a cap on the overwhelmed
   clause: no more soldiers past the quota plus 2. At 79 of the base's 672 firings (an empire order
   queued, a defender trainable) the city was past that cap: the yield dropped the empire order,
   the governor chose a building (77) and `place_empire_orders`, whose ladder has the same cap, put
   an empire order back at the head (57), most often the field unit just dropped; the next turn
   the same. Within 10 turns of those 79 firings a defender came 29 times (37%) and the city fell
   11 times; after the 593 firings below the cap, 428 (72%) and 90. The 22 episodes with such a
   firing (470 city-turns) trained 97 defenders and 47 other units and lost 5 cities. Besides, at
   157 firings the yield cleared the defender the emergency switch had pushed that turn and pushed
   it again (`governor_yield>emergency`).
2. **What the games showed.** Two variants on the same seeds: B took the cap off the governor's
   garrison step only; C (kept) does that, and the yield fires only when the governor's choice is
   the defender, leaves a defender already first, and `place_empire_orders` (its Work Boat loop
   included) passes over such a city (`defender_first`). Base / B / C:
   - Firings 672 / 568 / 603; the head after `place_empire_orders` the defender 591 / 561 / 603,
     an empire order 59 / 7 / 0. Past the cap 79 / 9 / 15 firings (no longer repeated every
     turn), a defender within 10 turns 29 / 8 / 14, the city fell within 10 turns 11 / 0 / 2.
   - Episodes with a turn past the cap: 32 / 31 / 43, 685 / 482 / 638 city-turns, 144 / 183 /
     237 defenders and 56 / 24 / 29 other units; cities lost within 10 turns 8 / 3 / 6.
   - Section 11 (base / C): `governor>governor_yield` 59 -> 0, `governor_yield>emergency` 157 ->
     18, `governor_yield>production` 39 -> 0; conflicts 2,081 (9.72 a civ-game) -> 1,820 (8.43);
     the yield's writes 2,049 -> 1,189.
   - Broad (diverged games): endangered governed city-turns followed by a fall within 10 turns
     17.1% / 16.2% / 17.7%; firings below the cap, where nothing changed, 15.2% / 17.4% / 17.3%;
     defenders trained a game 187 / 187 / 200, attack units 582 / 582 / 606; cities lost 278 /
     270 / 296 (to barbarians 108 / 99 / 107).
   - The Rush (Hippus, Clan of Embers) and Horde (Doviello, Hippus) probes against the standard
     AI, seeds 1-6 each, the standard AIs' governed cities (base / C): firings past the cap 68 /
     8, a defender within 10 turns 43 / 7, the city fell within 10 turns 7 / 2; below the cap
     1,016 / 953 firings, a fall within 10 turns 17.4% / 15.8%. Episodes with a turn past the cap
     52 / 66, with 323 / 518 defenders and 91 / 81 other units, a fall within 10 turns of their
     end 13 / 17 (25% / 26%): a city under three to seven times its defense still falls, at times
     later (Clan of Embers, seed 2: a city that fell at turn 106 with 9 defenders trained held to
     turn 151 with 30). Cities the probes took 136 / 133; endangered city-turns followed by a fall
     15.8% / 15.9%.
   - The guardrail (`ab.sh`, seeds 1-12, base / new, at turn 300): cities 3.8 / 3.9, population
     23.0 / 26.1, techs 34.9 / 33.7, military 26.0 / 28.3; cities captured from civilizations 179
     / 196, by barbarians 81 / 79; eliminated 68 / 67; cultural victories 2 / 0. Nothing broad.
3. **What it implies.** The yield and the governor now ask the same question, so the conflict is
   gone where it fired and those cities train their defender. The directly ruled city's ladder
   keeps its cap at the quota plus 2 (unmeasured: whether a garrison past it should still grow
   is the same question there). Left: a card's units (`card_units>governor_yield`, 2) and a ritual
   (`ritual>governor_yield`, 4) placed ahead of the defender after the yield the same turn.

## The back row past tier 1 (2026-12-05; measured, not kept)

docs/AI_ARCHITECTURE.md, Phase 2, "the back row by formation row at any tier": let
`production::attacker_unit` give the back share of each squad's places (1 of 3, 2 of 4, 2 of 5)
a back-row unit at every tier, not only while the best attacker is tier 1. Counted on seeds 1-12
(300 turns, six civs, Standard, base 85eed7b) with throwaway telemetry; the lab is `ffh battles`,
300-400 runs a setup.

1. **Why it made sense.** Past tier 1 every attacker is `best_unit`, whose power per turn never
   picks a unit that prefers a back row, while an engagement gives the back rows their own actions
   (archers shoot the backmost enemy, casters cast) out of reach of the enemy front's blows. Asks
   for a back place while `best_unit` was tier 2+: 955 (675 at tier 2, 232 at tier 3, 48 at tier
   4) against 894 at tier 1; 77% for city attackers (`Role::CityAttack`), 95% through the
   governors' empire orders. The AI still had back-row units: of its attack-AI land units 19% at
   turn 150 and 27% at turn 300 preferred a back row (tier-1 back-row units and their upgrades),
   and 19% of its city assaults and 27% of its field attacks past tier 1 had one.
2. **What the games showed.**
   - The design as written, `best_unit_where` over the back-row units with `back_row_unit`'s
     exclusions, would fill the back place with a unit a tier or more below the best attacker in
     52% of those asks (the tier-1 Apprentice alone 46%), nothing in 32%, the same tier or above
     in 17%:
     `best_unit_where`'s role test wants the attack unit AIs, which no archer has.
   - The lab, a back row of the front's tier against a squad of front-liners: better in even
     fights in the open (five Axemen against five win 50.5%, three Axemen and two Archers 75.8%;
     three-place squads 49.5% -> 68.5%; Champions with Longbowmen 35.2% -> 47.8%) and defending
     there (the attacker's win 50.5% -> 24.8%); not at tier 4 (Berserkers 93.5% -> 91.8% with
     Crossbowmen, 82% with Arquebuses), not in a forest (72% -> 51.5%, ranged at half), and not at
     a city: with the assault pressing on, five Champions take a city of Axemen and Archers 77.5%
     of the time and three with two Longbowmen 47.8% (three places 81% -> 53.5%; Berserkers in
     one battle 33% -> 13.8%); against city guards the take rate is level and the losses triple (0.41 -> 1.22
     units). A back row a tier below, or of healers, loses everywhere (Champions with Archers 31%,
     with Slingers 5%, with healers 18%, against 35.2% for five Champions).
   - Built with that guard (a back-row unit of the best attacker's tier or above, whose row action
     is not a heal, by `best_unit`'s power per turn, without the role test), for every role: 337
     of 950 asks got one (79% for city attackers), 28 a game across six civs; the rest fell back
     to `best_unit`. Attack-AI units preferring a back row at tier 2+ at turn 300: 290 -> 403.
     Field-only, it would have fired 87 times in the 12 games.
   - At the firings (AI attacks past tier 1, base / new): battles with a back row of the front's
     tier 264 / 271 (the new units displaced others the diverged games no longer had). In the
     field they did what the lab says: won 89.5% against 78.0% for all-front squads in the same
     games (4 attackers 91.8% / 86.8%, 5 attackers 100% / 87%), losing 7.9% of their attackers
     against 10.4%. At cities they took the city in 8.6% of assaults against 11.5% for all-front
     squads (5 attackers 8.3% / 15.4%). Cities taken by assault 172 -> 147 (by seed -2.1 a game,
     t -1.15); cities captured from civs 179 -> 171, from barbarians 92 -> 92, by barbarians 81
     -> 80; at turn 300 cities 3.8 / 3.8, population 23.0 / 23.7, techs 34.9 / 34.4, military
     26.0 / 26.0 (`ai_metrics.py`'s report over the same games): nothing broad moved. The Rush
     and Horde probes were not run, the change having failed at its firings.
3. **What it implies.** A back row of the same tier pays in the field and costs at a city; the
   AI's late attackers are mostly city attackers, so a back row by squad position puts it where
   it loses, and field squads ask for it too rarely to matter. The fix belongs to the squad, not
   to production: the formation for the target (a field squad with shooters, an assault squad of
   front-liners). The tier-1 rule picks the Mender (`UNIT_NOVICE`, a healer) for 20% of its
   back places; in the lab three Warriors and two Menders beat five Warriors 22.8% of the time,
   where five Warriors win 50.5% (Slingers 55%, Apprentices 62%): the tier-1 rule should skip
   back-row units whose row action is a heal (not changed here).

## The civic cliff: Military State without its outright win (2026-12-05; not kept)

**Since:** measured twice more, with the commerce term fixed and on derived civics, and not kept
again; the outright stays (`valuation::COMMISSION_OUTRIGHT`).

The Phase 2 item of docs/AI_ARCHITECTURE.md: price the gold a turn the commissions lift off the
soldiers' upkeep curve (`armies::commission_saving`) at the civic scale's gold weight (15, 40
when strained), as an ordinary term beside Military State's other terms, and remove
`valuation::COMMISSION_OUTRIGHT` (100,000 added while the saving is above 0).

1. **Why it made sense.** Counted at Quick on seeds 1-12, 300 turns, 6 civilizations, telemetry
   on, with a scratch build that asked every reader of `empire::civic_value` the same question
   without the outright (its games matched the base's checksums). Of 3,046 civics reviews, 1,279
   could adopt Military State and 197 did so with a saving above 0: 24 civ-games on 11 of the 12
   seeds, from turn 139, median turn 249, the civic already held at 169 of them. The saving was
   21 / 78 / 136 gold a turn at the quartiles, 741 at most. Without the outright the civic lost
   its option at 177 of the 197 reviews (it won only with savings of 104 gold a turn or more).
   The other readers: research changed its choice at 23 of the 226 choices made while the saving
   was above 0 (the outright held at 100,000 hid the Labor civics' techs, Arete, Taxation and Way
   of the Wicked, from `research::tech_value`'s civic term, and twice pushed Warfare); one
   `finance::escape_tech` answer changed; no civic deal price (`prices::civic_parts`) and no
   `finance::civics_due` answer did. Council votes cannot depend on it with today's data: the only
   resolution that forces a civic is `VOTE_LIBERTY` (Cultural Values); its 7 votes did not move.
   The base's cliff was visible too: civilizations held the civic and took it back for savings of
   1 to 3 gold a turn (a turn of anarchy each way).
2. **What the games showed.** Built as specified (`v + saving * gold_w`), same seeds. Military
   State adopted 9 times instead of 30, held 197 player-turns instead of 1,354; the curve's gold
   over all civilizations 70,258 instead of 24,110 (player-turns past the allowance 1,587 instead
   of 626). At the 23 civ-games where the base's choice flips, the 25 turns after the first flip:
   the curve 58.0 gold a turn instead of 7.8, unit costs 91 instead of 44, research share 52.8%
   instead of 64.4%, gold rate -9.0 instead of +1.4, turns on strike (bankrupt) 10 instead of 0;
   to turn 300: research 55.7% instead of 64.6%, 20 strike turns instead of 5, 44 soldiers instead
   of 51. The civic upkeep it saved was 5 gold a turn. It made the decision worse where it fired:
   reverted, the guardrail not run.

   The cause is another term of `civic_value`, not the saving's size. A commerce modifier is
   priced `commerce_modifier * commerce_rate / 25`, and `Player::commerce_rate` is stored x100:
   a commerce point the modifier adds or takes costs 400 civic points, the price of 27 gold a
   turn of upkeep at the weight 15. Military State's -25% culture was charged at a median 12 times
   the saving's points at those reviews, while it cost a median 14 culture a turn (7 to 116 at the
   quartiles) and 2 gold a turn more upkeep than the best alternative. The outright was the only
   thing that let the civic win against that error. Counted offline on the same reviews, with the
   rate in plain units the civic wins 126 of the 197 (it loses the rest to small savings, or to
   Caste System, Arete and Guilds, whose XML weight is 300-500 a city). The package (the outright
   removed, the commerce term divided by 2,500) was played on seeds 2-5: it changed 379 of the 823
   civics reviews against the same build with the old commerce term, mostly an empire that no
   longer moves to Aristocracy (its government kept in 103 reviews, with Apprenticeship, Foreign
   Trade or Consumption in many more), so the games diverged long before any curve bound (at the
   9 flipped civ-games the armies were 40 soldiers instead of 53). That is a change to the
   government choice of most empires and needs its own measurement; it was not kept here either.
3. **What it implies.** Fix the commerce-modifier term's scale first, as its own change judged at
   its own firings (City States against Aristocracy, the culture civics, research and culture
   where it fires), then remove the outright: with the culture term in plain units the saving
   prices the civic in most of the reviews where its commissions pay. Nothing showed that the
   single turn's saving understates it; the losses at the firings came from the other side of the
   comparison. `COMMISSION_OUTRIGHT` stays until then.

## A vassal's Defend waypoint for a city of the bloc in peril (2026-12-05; built on a branch, not kept)

Phase 2 of docs/AI_ARCHITECTURE.md (section 6.5). `vassals::direct_vassals` sets Assault on the
master's war target at full war and no other waypoint, and never turns raid offense on. Built as
`ad1a302` (local branch `attempt/vassal-defend-waypoint`, not merged).

1. **Why it made sense.** Counted first on seeds 1-12, 300 turns, defaults, telemetry on: 84
   master-vassal pairs, 3204 master-turns with a vassal.
   - Raid: a master with vassals was the raider in a raid war on 10 master-turns (2 raid wars,
     seeds 7 and 12), and its party never set out; it was the raided side on 40 more. Too rare:
     the Raid half was not built.
   - Defend: cities of the bloc in peril by the oracle's alarm (threat over 1.5 times the
     garrison, or besieged). The master's: at full war 291 city-turns (71 episodes, 45 with a
     vassal's field stack within 5 turns; 7 games), otherwise 36 (7 episodes, 6). Another
     vassal's: 640 (106 episodes, 37) and 363 (51, 26; 5 games). A vassal's own cities were left
     out: its own stacks within 5 turns defend them unbidden (`military::army`'s peril branch,
     before the waypoint), and its stacks were within 5 turns on 715 of the 1003 city-turns its
     cities were in peril.
   - Built: Defend to the city of the bloc in peril, other than the vassal's own, that most of
     its field units reach within 5 turns (ties: the larger shortfall). The alarm is asked through
     `oracle::peril_unrecorded` (no ledger entries on another player's turn).
2. **What the games showed.**
   - Defend before Assault (seeds 1-2): at full war a vassal's field stacks belong to its own
     operation (`campaign::act` comes before the waypoint in `military::army`), and the operation
     takes the master's target only from Assault (`campaign::choose_target`). So Defend in
     Assault's place moved no stack and turned the vassal's operation onto a target of its own
     (seed 2: vassal 8 gathered on its own target). Units arrived in 15% of 48 episodes; the
     defended city fell within 10 turns in 27% (base 5% of 77).
   - Assault first, Defend only without it (seeds 1-12, against the base's games with the choice
     it would have made recorded): 53 episodes in 9 games (base 67, 43 of them in seed 1). 32 of
     the 53 lasted one or two turns: the alarm flickers, and the waypoint moved or cleared before
     a stack arrived. Vassal units reached the city in 5 episodes, 6 units in all (base 0). The
     defended city fell within 10 turns in 3 (6%; base 2, 3%). A city of the vassal fell within
     10 turns in 7 (base 2). Six of those were in seed 1: the first Defend (turn 102, a vassal
     with one field unit) changed the game's history, and in the new history a vassal with 1-3
     field units lost its cities to barbarians along with its master's. Its own peril branch
     held its stacks at its own city (trace), so the losses came with the history, not from the
     order. Over the whole games (8 of 12 diverged): master cities lost 11 -> 28 (to barbarians
     1 -> 10, 9 of them in seed 1), vassal cities lost 35 -> 33, vassal conquests 20 -> 14.
   - The guardrail A/B was not run: the change failed at its firings.
3. **What it implies.** Without Assault (no full war, or no war target), the cities the alarm
   flags rarely fall (2 of 67 episodes in the base), so a Defend there has nothing to save. Where
   bloc cities do fall (with Assault set: 6 of 112 flagged episodes; masters lost 11 cities and
   vassals 35 in the 12 games), the vassal's stacks are its operation's. A Defend that matters needs two things:
   - the vassal's operation yielding stacks to the waypoint: the per-job executors' work (Phase
     3a, `military.rs`);
   - a steadier alarm than threat against 1.5 times the garrison: Phase 1c's `lost_reinforced`
     at the bar (section 6.5).

   Retry Defend then, starting from the full-war losses. Raid waits for raid wars in which a
   master with vassals is the raider.

## The raiding party's walk (2026-12-05; kept)

1. **Why it made sense.** Under the raider's rule (docs/AI.md, "Raid wars") fewer than half of
   the declared parties stood on the enemy's land (42% over 64 games on 2026-11-29). A throwaway
   trace (seeds 1-12, 6 civs, standard maps, 300 turns, telemetry on, master `85eed7b`) followed
   each declared party one turn at a time. The rule declared 66 raid wars (77 with the cascades).
   The party stood on the land in 30 (45%). 25 wars ended quiet (22 with the party never on the
   land), 27 by peace, and 14 escalated. Where the 36 parties that never arrived first stopped:

   | first block after the declaration | parties |
   |---|---|
   | **could not set out** | **16** |
   | - led by the settler it escorted (the group takes the settler's orders) | 5 |
   | - no path to the plot: held in an invested city of ours (3: it leaves only to attack), not explained (2) | 5 |
   | - led by a hero of no army (the raid walk never ran for the group) | 4 |
   | - an army of one city defender (the group holds its city as a garrison) | 1 |
   | - not ready that turn (in a settler's group) | 1 |
   | still walking when the war ended (6 escalated, 5 quiet) | 11 |
   | every plot refused for danger once at war | 6 |
   | destroyed in a fight on the way | 3 |

   Also counted: 34 of the 66 plots were 8-9 turns away (the walk's reach allows 9), but a raid
   war with no raid ends quiet 7 turns after its declaration. 13 of those 34 parties arrived. In a
   first trace, `military::merge_here` took the party's fresh unit into another army's group 7
   times (not counted again).
2. **What the games showed.** The change: the party at home (`raid_wars::party`), which is also
   the declaration's "small army at home" (`party_candidate`), must be free to set out
   (`ready_at_home`). Its group must be led by one of its own units that plays as an army
   (`units::plays_as_army`), and it must not be held in an invested city of ours. Nothing else
   in the declaration's rule changed. Same 12 seeds and the same trace (the games are identical
   until the change first fires; it never fired in 3 seeds):

   | | base | new |
   |---|---|---|
   | raid wars declared by the rule | 66 | 55 |
   | party stood on the enemy's land | 30 (45%) | 30 (55%) |
   | ended quiet / of them, the party never on the land | 25 / 22 | 14 / 13 |
   | ended by peace / escalation | 27 / 14 | 25 / 16 |
   | raid takes / gold in those wars | 127 / 1900 | 116 / 1507 |
   | wars with a take | 25 | 22 |
   | the party's army destroyed before the war ended / of them after standing on the land | 24 / 12 | 23 / 14 |
   | non-arrivals: could not set out / refused for danger / still walking / destroyed on the way | 16 / 6 / 11 / 3 | 1 / 11 / 9 / 4 |

   At the firings (the first raid war that differs, in each of the 9 seeds where the change
   fired): in 8, the base's party could not set out. In 2 of those 8 the new rule declared the
   same turn with another army (one arrived, one was refused for danger). In the other 6 it did
   not declare that turn; its next declarations there: 3 arrived, 1 escalated before arriving, 1
   refused for danger, 1 never came. In the ninth seed, both parties arrived. The lost gold
   comes from wars declared 30-100 turns after the games had diverged (seed 4's 318 at turn 161,
   first change at turn 64; seed 9's 116 at turn 126, first change at turn 89). Guardrail
   (`tools/agents/ab.sh`, the same seeds): at turn 100, military 12.7, cities 4.2 and techs 9.7
   in both, research 22.3 -> 22.0. Over the 12 games, cities taken by barbarians went 81 -> 87,
   cities taken by civs 179 -> 181, and eliminations 68 -> 52.
3. **What it implies.** The parties that could not set out are gone (16 -> 1). The number that
   arrive did not grow, because most of those declarations are no longer made: the rule waits
   until an army can leave, and 11 raid wars that would have lapsed quiet are no longer declared.
   The failure that remains is the danger test. Once at war, the target's units count as danger,
   and a plot chosen from the peacetime view (`View::new` before `team_declare_raid`) is refused
   (6 -> 11 as more parties set out; the danger was 0.8 to 11 times the party's defence of
   220-660, mostly one-squad parties). Fixing that means the declaration reads the view of the
   war it declares, which changes the declaration's rule (docs/AI_ARCHITECTURE.md, section 1.3).
   Next come the long walks against the 7-turn quiet window, and `merge_here` (military.rs)
   pulling the party's fresh units into another group.

## Research for the land: the improvements' weight against the plan (2026-12-05; kept)

1. **Why it made sense.** Counted at Normal speed (16 seeds, 96 civs): Agriculture (80 beakers,
   the cheapest tech) known by 19% of civs at turn 25, Animal Husbandry by 10% at turn 100 while
   0.65-0.9 unimproved pasture resources a civ sat in city radius; workers took 63-80% of the
   hammers through turn 25 and 79% of them were idle at turn 25, two thirds of the unimproved
   worked plots they passed over waiting on a tech. The cause was the score's scale: a plan tech
   gets 6000 shared along its path, a tech's improvements (`builds_value`, best six plots times 3)
   a few hundred (seed 1's Malakim, pig, horse, ivory and flood plains at the capital: Agriculture
   86,000 against Crafting's 531,250 on turn 1, learned on turn 66). The two attempts to train
   fewer workers ("Worker demand only where a build is possible now", and docs/AI.md, "Workers")
   had already pointed here.
2. **What the games showed.** At Normal, the land line times 12 (36 instead of 3) on seeds
   101-148: improvements +39% at turn 50 and +16% at 100, population +8-12% through turn 150,
   techs +9-10%, military -8% at turn 50 and level later, barbarian captures 5.44 -> 4.42 a game;
   30 times was no better than 12. Plan goals for the land techs instead ("needs") gave the same
   early gain but displaced the military goal (barbarians 6.04 cities a game against 4.38);
   happiness buildings weighted 8 times in research did nothing. Re-measured at Quick (the
   default since 2026-12-04) on fresh seeds 201-296, 300 turns, with 36 as a named constant
   (`research::LAND_WEIGHT`): Agriculture known at turn 25 by 74% (28%), Animal Husbandry at turn
   100 by 55% (13%), Bronze Working at turn 100 by 37% (52%); workers with no build queued at turn
   15 / 25 / 35 56% / 52% / 36% (79% / 63% / 44%); improvements +54% at turn 25, +19% at 50, +12%
   at 100 (t 15.7, 12.4, 7.5); population +6-9% from turn 35 to 300 (t 8.2 at 50, 2.6 at 200);
   techs +8-11% through turn 150 (t 6-13); production +5-9% from turn 100; military -10% at turns
   35-50 (t -8), +10% from turn 100; cities taken by barbarians 8.5 -> 6.7 a game (t -1.9); cities
   lost to civs and eliminations flat. The Rush probe (Hippus, Doviello, Clan of Embers in slot 0,
   16 seeds each, the probe on the old weight) took 1.31 cities by turn 100 against 1.33, survived
   as often (92%), and its turn-200 share fell 1723 -> 1213 (t -3.1).
3. **What it implies.** The early army gap (turns 25-50, from the later Bronze Working) did not
   turn into lost cities, against barbarians or the Rush; the faster economy pays for a larger
   army from turn 75. A term the plan must not drown needs a scale that can compete with it: a
   weight, not another goal. Not pursued: the happiness cap (37% of cities at their cap at turn
   150 at Normal, holding 49% of the people) is FFH2's own rule set, cities reach it sooner with
   this change, and the two knobs tried at Normal (research weight on happiness buildings x8,
   building value at the cap 180 -> 400) moved little; it waits for a counted failure at Quick.

## Supply lines removed with the rule (2026-11-29; the owner's decision, a rules change)

Supply lines (docs/SUPPLY.md; the rule and its measures are in that file as of `b7dade1d`) were
removed from the rules on 2026-11-29: the owner found them complicated, and their lines drawn
across the map rarely relevant. Not measured: a rules change is not gated on the AI (CLAUDE.md).
`crates/ffh-ai/src/supply.rs` became `stranded.rs`.

1. **What the AI lost**: the move gate (`supply::may_move`: no move whose end-of-turn plot had no
   line, unless the target was within two turns); falling back when hungry (unless next to the
   city it attacked) and always when starving (`supply::fall_back`); the re-planning of cut armies
   at every turn start; the last resort (an army starved for `STRANDED_TURNS`, 10, turns with no
   way home was scrapped unit by unit); lone casters kept to plots with a line or in our land; the
   main army chosen only among armies in supply; the telemetry `supply_state`.
2. **How often it had fired** (8 games, seeds 1-8, 250 turns, at the committed budget of 24,
   2026-11-10): 31 fall-backs, 8 hungry armies going on, 7 moves refused; overseas pickups and the
   last resort 0. Hungry and starving army-turns were 0.15% of all army-turns. (Before the
   2026-11-23 rule that an army in its own borders needs no line; not measured since.)
3. **Kept (default)**: the rescue of armies stranded overseas (`stranded::go_home`, docs/AI.md
   "Armies stranded overseas"), now for an army on a landmass without a city or settler of ours
   with nothing to fight there, where before it needed a cut line; and the investing force's hold
   (`stranded::may_leave_investment`), a siege rule's AI.

## A raid declared only from the border (2026-11-29; built on a branch, dropped before the merge)

1. **Why it made sense.** Under the raider's rule (docs/AI.md, "Raid wars") the AI declared 244
   raid wars in 64 games and in 3 of 5 the raiding party never stood on the enemy's land: the
   raid war ended by itself after 8 quiet turns, having cost a declaration's memory and a truce
   of 10 turns for nothing. The idea: walk the party to the border at peace and declare only
   when it is within 2 turns of the plot it would raid, so a declared raid means raiders
   arrive.
2. **What the games showed.** The rules' path finder returns no path into a team's land at
   peace, even with `MOVE_DECLARE_WAR` (669 stagings gave 7 declarations), so the 2-turn test
   read the raid walk's own reach (`traits::raid_spot`). As built: the diplomacy step only
   staged the party toward the least-liked target's nearest city; the staged army's own turn
   tested the rule's gates again on the rule's turns and declared when within 2 turns; between
   them it walked at peace over its own land, no one's land and land open to it. Over 64 games
   (master `46d4fd18`): 1369 stagings, 810 stood down, 6 raid wars declared. Of the 6, 5 parties
   stood on the land within 8 turns and 3 took gold. The staging moved an army in most games
   for those 6: cities and population at turn 300 were about 6% under the base (not traced).
3. **What it implies.** A declared raid arrived, but the rule almost never passed: a party
   that walks for several turns rarely still meets every gate (at peace with everyone, no war
   prepared, a small army at home) when it gets there. The fault is in the walk after the
   declaration, not in the declaration's moment. The trace of 2026-11-28 (docs/AI.md) counted
   where declared parties stop: most set out and never arrived, some were taken by another
   rule. A next attempt counts that again on the current rule and fixes the walk. Declaring
   from the border needs a party posted there as a standing order with its own cheap test, not
   the declaration's gates tested again. Dropped for the rule that declares first (258 raid
   wars, 42% arrive, 21% take gold): an AI that raids badly uses the system, one that declares
   6 raid wars in 64 games does not.

## The Houses' AI removed with the Houses (2026-11-28; the owner's decision, a rules change)

The Houses went (docs/EMPIRE.md, section 11), and with them the AI's part: the leader pick and the
war target's term (`house_war_cost`, 9 a city for a House the war turned Furious, 3 for one it
turned Annoyed); the civic maintenance estimate (`finance.rs`) is back to the empire's percents.
Nothing else was changed or tuned. One run each, 64 seeds, 300 turns, the binary before the
removal against the one after (`ai_metrics.py`; per civilization, the mean): the games are the
same to turn 50 (no House had formed). Cities at turns 100 / 200 / 300: 3.1 / 6.6 / 5.3 before,
3.1 / 6.3 / 5.3 after; population 10.7 / 37.5 / 33.0 before, 10.5 / 34.9 / 32.7 after; military
11.9 / 29.5 / 30.2 before, 11.9 / 27.7 / 30.2 after. Over the 64 games: wars 1113 before, 1044
after; cities captured from civilizations 896 and 872, from the barbarians 321 and 279;
eliminations 135 and 127. A guardrail reading, not a verdict: no broad break.

## Prices for what the AI gives in a deal (2026-11-24; the owner's decision, not from games)

Item 1 of "Five wrong uses of this game's own rules" (below) made the AI refuse outright to give a
city, a civic, a religion, an
embargo, peace with a third party or maps. The owner's answer: an AI that never gives an item is
itself a gap; it should be roughly as willing to give these up as a player. Each kind now has a
price, what giving it costs the AI in a deal's points, and a refusal only where a player would
refuse (`prices.rs`; the rules are in docs/AI.md, "Diplomacy"). A permanent alliance is still
refused: it merges the AI into the other's team, which no game has exercised.

**The prices were looked at in games before they were wired in** (three games, seeds 1-3, 6
civs, standard map; every item one civ could ask of another at turns 60, 150 and 250). For
scale: a civ's output a turn (production + commerce) was 17-34, 42-215 and 19-512; the
technologies it could research cost 104-598, 182-3120 and 364-10140. What the look changed:

- **Civics.** The first price took the drop in `empire::civic_value` as points. That score is
  not points: the loss was 1067 against an anarchy term of 34 at turn 60 and reached 380,986 at
  turn 250 (the bankruptcy guard multiplies the score's upkeep terms). The loss is now the drop's
  share of the spread of the option's values, times a quarter of ten turns of output; a civ in
  financial trouble refuses a costlier civic.
- **Embargoes.** With the leaders' `stop_trading_them_refuse_attitude_threshold` 46 of the 53
  listed were refused, some at attitude Annoyed: dropped for a refusal at Friendly and with a
  defensive pact. The deals an embargo ends were almost always one open-borders deal, first priced
  at a flat 300: now what the trade routes between the two pay, for 30 turns. Nothing held the two
  to it: they could sign again the next turn. Now neither makes a new deal with the other while the
  embargoed side remembers it (`MEMORY_STOPPED_TRADING_RECENT`, 1 in 30 a turn).
- **Cities.** At 100 turns of yields plus a settler the quartiles were 820 / 1420 / 2270 at turn
  150 (dearest 5120) and 1570 / 2320 / 4320 at turn 250 (dearest 11820): out of reach in gold (the
  richest civ held 1065), but one late technology, which costs its giver nothing, bought a civ's
  best city. So at peace only the lesser half of a civ's cities by price is sold, none with 3
  cities or fewer, one in 30 turns to the same team, none to its victory rival or the world's
  clear leader. At war a civ losing the war cedes one city for peace (what item 1 below had
  removed), set against what peace itself is worth to it: the other side's gold or technology
  in the treaty does not pay for it (a ten-turn war and a treaty would otherwise have bought the
  cities the rules of a sale keep), and the peace branch's own rules (a war of conquest lost or
  80 turns old) no longer grant a treaty with a city in it unweighed.
- **Leases.** On the trade screen (a small game at turn 189) the player's spare resources were
  worth 270 to 5730 points to an AI as ten-turn leases (`bonus_trade_val`, the C++ scale), against
  620 to 1420 for its lesser cities: one mana lease, which either side may cancel after ten turns,
  bought any of them. None of these kinds is paid with a lease now.
- **Civics and religions were not kept.** The rules set `ai_civic_timer` / `ai_religion_timer`
  when one is adopted in a deal; ffh-ai never read them and would have switched back at its next
  review. It now keeps both while the timer runs.

**What the AI's own games show.** The AI proposes none of these items, so its games do not
exercise the prices: with the embargo memory switched off, all 64 games (seeds 1-64, 6 civs,
standard map, 300 turns) are identical to master 508cf6b4 by checksum. With it, 62 are identical
and two differ (seeds 8 and 62): a council's no-trade resolution sets the same memory, and the
AIs used to sign the cancelled deals again at once. Totals over the 64: cities taken between
civilizations 878 against 888, from barbarians 318 against 317, by barbarians 200 against 200,
eliminations 122 against 122, no game crashed; 34.0 and 33.2 ms a turn against 35.0 and 34.6 (16
games, 4 at a time, twice).

**Left open.** The AI neither offers nor asks for these items itself (a losing AI offering a city
for peace changes its own games and goes through the loop). What it pays for a city offered to it
is still 0. A conversion's price does not count the change of alignment. The refusals to a
victory rival and to the clear leader have no test. Found beside it and left as it was, since it
changes the AI's own games: in a war of conquest it is losing, or one 80 turns old, the AI takes
peace by rule whatever gold or technology the treaty asks of it (the same branch that let a city
through).

## FFH2 rules the AI used wrongly (2026-11-24; from a code audit, then counted in games)

An audit of the AI against the rules that came from FFH2 0.41 (does it use each one as an expert
would?) found six places where it used one wrongly. The first, deals, was fixed the night before
(the entry below, item 1). Four are fixed here; the sixth, rituals, is not (item 5). What the
audit found unused rather than wrong is in docs/AI.md, "Known gaps". Measured against master
`b7a75a6d`: 8 traced games (seeds 1-8) and 64 games (seeds 1-64), 6 civilizations, standard map,
300 turns.

1. **Governed cities and the buildings that open units** (`governor.rs`, `production.rs`
   `decide`). Two faults in how the ladder and the governors share a city (every city ran the
   ladder until governors came on 2026-10-30; from then each AI ran four cities by hand, and
   since 2026-11-10 none under a governing civic):
   - A governor ranks buildings by `building_value` and drops those worth nothing; the Training
     Yard, Stable, Siege Workshop, Mage Guild and Hunting Lodge have no effect but the units they
     open (their Fine and Grand tiers had one, from 2026-11-05 until tiers went on 2026-11-15), so
     no governor chose one, and a governed city cannot be ordered to build one. They came only
     from hand-run cities (Despotism, God King) and the fallback: 321 Training Yards and 9 Siege
     Workshops stood at turn 300 in the 64 games.
   - The AI's ladder, asked every turn in its capital and three best governed cities, answered
     `unit_enabler` (or the caster corps' Mage Guild) again and again; the answer cannot be an
     empire order, so nothing was placed and no step below was reached: 6,409 city-turns in the 8
     games (runs of up to 53 turns), 552 more on a Mage Guild. Its garrison quota differed from
     the governor's too (capital +1, victory guard), so it could wait on a defender no governor
     trains. And at those turns the wonder step took the unit building's value of 0 as its bar and
     put any wonder ahead: that step placed 383 of the 1,732 empire orders (22 of 2,342 after).

   Now the governor builds what opens units ahead of its ranked buildings, by the ladder's own
   rules (`unit_building`), and in a governed city the ladder counts the governor's garrison
   quota and passes over a step that asks for one particular ordinary building or a process
   (docs/AI.md, "Governors"). The same 8 games after: no city-turn waiting on a unit building;
   empire orders 1,732 to 2,342 (`army_interleave` 384 to 1,106, `campaign_army` 56 to 134,
   `siege` 14 to 108, heroes 16 to 28, `caster_corps` 6 to 32, wonders by `wonder_beside` 383 to
   22 and by `wonder_slot` 9 to 41); Training Yards started 76 to 233, Stables 6 to 97, Siege
   Workshops 2 to 76, Mage Guilds 8 to 92. City-turns waiting on a defender the governor is
   training rose from 4,033 to 6,706 (the ladder now reaches that step).
2. **Warships** (`warships.rs` `military_hammers`). The cap on warships (20% of the military's
   hammers) counted as military only units with `strength`, which land units no longer have: the
   share was 100% from the first ship, a Galley included, and no second warship was trained. It
   counts every unit with an attack rating.
3. **Sacrifice the Weak** (`empire.rs` `civic_value`). The civic's food per citizen replaces the
   default (1 in place of 2); the value subtracted it, charging the civic 20 a citizen for
   halving the food eaten. Its weight of 700 a city chose it anyway, so no game changes.
4. **Repair** (`casting.rs` `ffh_value`, core `unit_is_repair_target`). An ability whose effect
   is all in its callback, with no `ai_weight`: worth 0, never cast. It is worth the hit points
   it restores now, as Heal. **It did not fire**: 0 casts in 8 games with the Luchuirp forced in,
   before and after (their casters cast 111 spells, 20 of them Enchanted Blade, so casters with
   Enchantment I exist). The caster is not where the damaged golems are; bringing it there is the
   missing part, and its situation has not been counted.
5. **Rituals (not fixed).** `best_project` skipped Samhain, The Draw, Purge the Unfaithful, Bane
   Divine and Glory Everlasting as "left to dedicated logic" that was never written (the Illians'
   module builds The White Hand and Stir From Slumber). The skip is right for a flat weight (The
   Draw declares war on every team and halves every city; FfH's own AI never built Purge), so
   only the comment changed. Ascension needs The Draw, so the Illians never reach it: when The
   Draw is worth its price is a decision for the owner, not a default.

**The 64 games** (base / the governed-city change alone / all four):

| | base | governed | all four |
|---|---|---|---|
| cities taken between civilizations | 819 | 867 | 888 |
| taken from barbarians / by barbarians | 268 / 178 | 307 / 196 | 317 / 200 |
| civilizations eliminated | 103 | 149 | 122 |
| military units of a starting civilization, turn 100 / 200 / 300 | 11.9 / 30.7 / 36.6 | 11.9 / 32.6 / 43.8 | 11.9 / 32.7 / 43.6 |
| its research, turn 250 / 300 | 262 / 317 | 204 / 282 | 205 / 272 |
| its techs, turn 300 | 44.2 | 42.5 | 42.5 |
| Warriors, all civilizations, turn 300 | 6,970 | 3,849 | 3,743 |
| Axemen / Swordsmen / Champions | 1,236 / 284 / 384 | 2,105 / 1,348 / 1,242 | 2,135 / 1,266 / 1,145 |
| Catapults / Adepts / Mages | 13 / 25 / 34 | 399 / 306 / 131 | 292 / 357 / 121 |
| Training Yards / Stables / Siege Workshops / Mage Guilds | 321 / 46 / 9 / 101 | 1,213 / 419 / 348 / 493 | 1,189 / 411 / 318 / 514 |
| Libraries / Markets / Forges | 1,317 / 1,500 / 512 | 922 / 1,150 / 152 | 912 / 1,178 / 186 |
| world wonders / national wonders standing | 764 / 1,018 | 450 / 360 | 444 / 364 |
| warships (not Galleys), turn 300 | 529 | 483 | 789 |

Eliminations are noise at this sample: the two right-hand columns differ only by the three small
fixes, and the variant below gave 152. Cities lost to barbarians are a little up in every build
with the change (196, 200, 191 against 174 to 191 in the last runs of master); not followed.
Turn time (16 games, 4 at a time, each side twice): base 46.3 and 62.6 ms a turn (the second run
disturbed), all four 43.5 and 45.1. Step 7 (CLAUDE.md, "AI changes") was not run: a probe plays
on the same binary as the players it meets, so it gets the change too, and base against new
would compare two attackers as well as two defenders.

**What it cost.** Wonders and research. The wonders standing at turn 300 fall by two fifths
(world) and two thirds (national): the count before was made by the fault (a wonder ahead of a
building worth 0, at every turn the ladder was stuck). Roughly, per starting civilization, the
world wonders are near what the AIs built before governors v2 (1.2 against 1.3 in the 8 games of
2026-11-10, with 8 civilizations and other seeds; master was at 2.0), and the national wonders
below it (Heroic Epic 0.26 a civilization, National Epic 0.15, against 0.375 each then and 0.66
and 0.64 on master): `wonder_beside` now fires only where
it was meant to, and that is seldom. Research at turn 300 is 14% lower and techs 4% lower:
Libraries -31%, Markets -21%, Forges -64%, their hammers gone to the army (the ladder's orders)
and to unit buildings.

**A variant measured and not kept**: the unit building not ahead of the ranked buildings but
among them, worth what that much more military production would be (the gain over the best unit
now, 100% at most, times a quarter of the city's production, as `building_value` values a
military production modifier). With the three other fixes: Libraries 1,141 and research 297 at
turn 300 (-13% and -6% against the base), wonders 485 / 394, but Warriors 7,162 (none fewer than
the base), Swordsmen 467, Champions 497, Catapults 161, Training Yards 457; 152 eliminations.
Only the productive cities got the buildings, and every other garrison stayed Warriors. Kept
instead: the ladder's rule as it stood (about half the cities, a unit a third better; "Unique
units" below, measured when every city ran the ladder), extended to governed cities. It puts a
Training Yard ahead of a Research city's Library, for a human's governors too, who cannot
overrule it; by value, or by role (a Garrison or Production city first), are the other ways, the
second not measured. The owner's call.

**What it implies.** (a) The AI of 2026-11-10 to 2026-11-24 was weaker in the field than its
measurements said: an army of Warriors with 13 Catapults in 64 games, measured only against
itself. Probes that mass one unit line would have shown it (CLAUDE.md, step 7). (b) Whether
governed cities should build more wonders, and by what rule, is open: `wonder_beside`'s bar (three
quarters of the building the ladder names) was tuned while the fault fed it. (c) A step of the
ladder that the governor owns must be one the governor acts on; `governor::tests` holds the two
cases found (the unit building, the defender), and a new ladder step that returns an ordinary
building needs the same care.

## Five wrong uses of this game's own rules (2026-11-23; from a code audit, not from games)

An audit of the AI against the rules added since FFH2 found five places where it played against a
rule: it judged or acted on a rule as it used to be, or not at all. Four were fixed; the fifth,
squads, was built, measured and not kept (item 4). They were found by reading code, not counted in
games first (CLAUDE.md, "AI changes", step 1); the games below say what the fixes did where they
fire. The four kept, together (64 games, seeds 1-64, 6 civs, standard map, 300 turns, against
master d6f34817): cities taken between civilizations 819 against 806, from barbarians 268 against
273, by barbarians 178 against 174, eliminations 103 against 117, no game crashed; 30.3 ms a turn
against 30.6 (16 games, 4 at a time).

1. **Deals** (`diplomacy.rs` `judge_offer`, `trade.rs`). `trade::deal_val` prices technologies,
   resources, gold, gold per turn and a war on a third party, and counts every other kind 0, and
   `judge_offer` let such items through on our side: a demand for a city was paid whenever a
   demand was (and, worth 0, recorded no tribute, so it could be repeated), and 1 gold bought a
   city at peace. Now a deal in which the AI would give a city, a civic, a religion, an embargo,
   peace with a third party or any other unpriced kind is refused, and a peace treaty, open borders
   or a defensive pact on one side only is refused; a pact inside a larger deal keeps its own rule,
   and the rest of the deal is judged on its own. Items the other side gives are still taken. No
   AI-against-AI game exercises it, so there is nothing to measure there. (The refusals of these
   kinds were replaced by prices on 2026-11-24: "Prices for what the AI gives in a deal", above.)
2. **Frozen Passage** (`civs/illians.rs`, `world_rituals.rs` `civ_gate`, `sea_ice.rs`). The
   ritual started from two cities on, the target was the plot nearest the closest rival city
   overseas (at war or not) or, with none, nearest their own capital, and their idle ships broke
   the ice near their cities again. Now a target is scored (`frozen_passage_worth`: a bridge to an
   enemy's land or, alone on ours, to a civilization no stronger, the waters an enemy's cities
   work, less the waters ours work), cast only at a worth of 40 or more, the ritual started only
   when such a target exists, and the Illians' ships break no Sea Ice. 24 games with the Illians
   forced in (seeds 1-24, 6 civs, small map, 300 turns, `FFH_AI_TRACE`): before, 44 rituals
   started and 44 casts, in all 24 games, the first at turn 61, one of them freezing a single
   plot; after, 12 rituals started and 11 casts in 9 games, the first at turn 136, each worth 40 to
   160 (six bridges, five on an enemy's waters).
3. **Sentinels in the duel model** (`combat_sim.rs` `wall_cut`, `campaign.rs`, `forecast.rs`).
   The model that decides whether an operation gathers, marches or steps in took off "the city
   defence our siege engines bombard away within three turns", but a bombard no longer lowers a
   city's defence (it hits the Sentinels and the soldiers), and a battle adds no city defence to
   the defenders. `wall_cut` now treats the modifier as a proxy for the Sentinels: dropped where
   none stands, else in proportion to the HP the least damaged one keeps after three turns of the
   force's bombards; `field_sim` and the crusade Host's cover pass it too. The strike's siege
   engines wait exactly while the rules would turn their attack into a bombard (before: at any city
   with a defence modifier, walls or not), `bombard()` orders the bombard whenever the mission's
   test allows it, and the forecast cache's key reads each Sentinel's damage. Guardrail, with fixes
   1 and 5 only (64 games, seeds 1-64, 6 civs, standard map, 300 turns, against 9f274400): cities
   taken between civilizations 849 against 883, from barbarians 294 against 308, by barbarians 182
   against 191, eliminations 110 against 106; the games are identical to turn 100.
4. **Squads** (`engagement/preview.rs`, `army/squad.rs`, `squads.rs`, `forecast.rs`; not kept).
   The forecast takes the attackers as one auto formation of the pool's best five places (then
   auto formations of the rest), while the real battle fields one squad, and the AI's squads are
   dealt by the snake auto-sort into balanced squads: a stack of 8 fights as two squads of 4 and is
   forecast as its best 5. Built (branch `aw5-with-squads`, commits `bd8511c5` and `69929570`, not
   merged): (B) the forecast fighting the squads as they stand, the strongest first
   (`engage_forecast_squads`); (A) the AI keeping each body's squads massed
   (`squad_mass_sort_body`, `squad_bodies_to_mass`: the first squad the auto formation of the whole
   body, the next that of the rest). Calibration (`calibration.py`, 24 games, seeds 1-24, 6 civs,
   standard map, 300 turns, the acted slice, base 9f274400 against A and B with the other fixes;
   predicted / observed): `field2` 94.4% / 89.6% (N 4730, Brier 0.086) against 94.9% / 90.0% (N
   4849, Brier 0.087); `strike2` 92.6% / 89.0% (N 236, Brier 0.091) against 93.1% / 87.6% (N 266,
   Brier 0.086); `assault2` 93.9% / 85.2% (N 176, Brier 0.145) against 91.7% / 86.2% (N 203, Brier
   0.118). Stacks of six or more attackers: `field2` 87.9% / 79.6% (N 279) against 90.5% / 83.0% (N
   317); `strike2` 88.1% / 84.4% (N 90) against 90.2% / 80.0% (N 130); `assault2` 88.5% / 80.7% (N
   57) against 90.1% / 85.9% (N 85). The mismatch is real and small: on `field2` the excess
   optimism of stacks of six or more over stacks of up to five was 3.6 points before (87.9% /
   79.6% against 94.9% / 90.2%, N 4451, for up to five) and 2.8 after (90.5% / 83.0% against 95.2%
   / 90.5%, N 4532), inside the noise. The cost (16 games, seeds 1-16, 6 civs, standard map, 300
   turns, 4 games at a time, average ms a turn; base master d6f34817): base 30.6; the four other
   fixes 29.5; with A and B 34.9 to 35.7 (+16%), the slowest turn 0.44 s to 0.72 s. Commit by
   commit: 30.6, 29.3 (pirates), 28.9 (deals), 30.2 (Sentinels), 29.5 (Frozen Passage), 34.9 (A and
   B). A's own computation is small (listing and dealing: 177 ms of an 11.6 s game, 1.5%), and with
   A the old and the new forecast run alike (36.5 against 35.8), so the cost is in how massed
   squads play, not in computing them; B with the snake sort left as it was costs more (39.7, +30%:
   more battles in each forecast, the slowest turn 3.2 s), and B with no sorting at all 44.2.
5. **Pirates** (`warships.rs` `enemy_ship`). The warships' target test checked the war with a
   ship's real team, so a ship of hidden nationality was no target, while the guard's own test was
   the rules' `unit_is_enemy`: a guard sailed out to a pirate and never attacked it. The target
   test is the rules' now. No AI-against-AI game exercises it either.

**What it implies.** Squads not kept: a point of calibration is not worth a sixth of the turn
time. The gap is recorded in docs/AI.md ("Field armies"). A later attempt should first find why
massed squads slow the turn (not found: the games' sizes are the same, units, cities and players
alive within 2 to 4%), and should weigh B's cost per forecast before making the forecast read
squads. The forecast's remaining optimism on stacks of six or more (about 8 points on `field2`,
against about 5 for smaller stacks) has another cause, not found.

## Requisition and marching recruits (2026-10-31 to 2026-11-23; removed, the owner's decision)

A rules system with its AI, removed with the rules on 2026-11-23 and replaced by waypoints
(docs/ARMIES.md). An army requisitioned soldiers from cities its owner picked: an order at the
front of the city's queue while the army was short of its target size; every land-unit order had a
destination (a garrison or an army, else the city's default); a unit bound elsewhere marched there,
moved by the rules at the end of its owner's turn and out of its owner's hands until it arrived
(diverted after `ARMY_TRANSIT_STALL_TURNS`, 5, turns without progress; waiting while its army was
out of supply). The AI requisitioned for its main army (the soonest cities to deliver within 20
turns, governed cities first) and sent its directly ruled cities' attackers to it.

1. **Why it made sense**: the governed cities' feed mode and the off-map transit before it were
   invisible; an army reinforced on the map, from cities the player chose, can be seen and cut,
   and an expert keeps feeding the stack he fights with.
2. **What the games showed** (8 civs, standard map, 400 turns, seeds 1-6, totals; against the same
   binary with the AI's requisition off, `FFH_AI_REQUISITION_OFF=ALL`, a switch since removed):
   recruits sent 1339 (877 with the requisition off), joined 1188 in 4.4 turns on average,
   diverted 123, killed on the way 111 (8%; 6% with it off). Requisition orders placed 1045,
   withdrawn 510: in seed 1, 25 of 41 withdrawals came from the main army changing (its losses
   made another army the largest), about half of them placed again the same turn in the same city
   for the new main army; the rest were orders beyond the shortfall. Cities taken by the
   civilizations' conquest: 110, against 121 with the requisition off; the difference is seed 1
   alone (5 against 22; the other seeds split both ways, from -5 to +10), within the seed noise.
   In that seed one civilization lost 18 of its 24 recruits marching: a directly ruled city
   trained a Warrior almost every turn for its army at war (its build destination, which the
   requisition-off game sends as well). `ffh bench` was no slower. The first run (2026-10-31, the
   same settings, an earlier build) had shown more conquests with the
   requisition (166 cities against 125 off; a tenth of 1053 recruits killed on the way), which the
   later run above did not confirm.
3. **What it implies**: no measurable gain in conquest, about one recruit in twelve lost on the
   way, half the requisition orders withdrawn, and the player lost control of the units and of
   queue entries. Waypoints keep the one useful part (a city's units go to an army on the map)
   under ordinary orders the player can override. The AI now places empire unit orders for its
   main army in governed cities and gathers the units by its own movement (docs/AI.md, "Armies").


## Houses over a civilization's own cities (2026-11-21; a rules change, not measured)

docs/HOUSES.md (removed with the Houses on 2026-11-28: its git history). Cultural channels and Houses as vassal players were removed, and a House became a
record over its owner's own cities; governors are mandatory under City States and Aristocracy
only. The AI got what rule 14 says and nothing was tuned: it picks a House's leader by the
happiness the candidate's opinion gives now, a war target loses value for each House the war
would anger (`diplomacy.rs`, `house_war_cost`: 9 a city for a House turned Furious, 3 for one
turned Annoyed, against the alignment flavor's 30), and it governs its cities exactly when the
rules used to make it (seeds 1-4 over 200 turns end on the same checksums with the governors
change alone).

The guardrail: 12 seeds x 300 turns against master before the change (a0bfe8c),
`tools/agents/ab.sh --base a0bfe8c --seeds 1-12 --turns 300 --at 100,200,300`. The base has
House players, so per-player means are not comparable; these are world totals over the 12 games
at turn 300 (barbarians included):

| | before | after |
|---|---|---|
| players alive (the base counts Houses) | 255 | 131 |
| cities | 648 | 643 |
| population | 3525 | 3902 (+11%) |
| research a turn | 21176 | 20362 (-4%; at turn 200: 7332 -> 6370, -13%) |
| production a turn | 5461 | 5383 |
| commerce a turn | 15187 | 15875 (+5%) |
| military units | 4353 | 3744 (-14%) |
| maintenance a turn | 1024 | 1563 (+53%) |
| cities founded | 713 | 677 |
| cities taken, civilization from civilization | 684 | 172 |
| civilizations eliminated (the base counts Houses) | 29 | 17 |
| cities lost to barbarians | 27 | 21 |
| time a turn | 68 ms | 60 ms |

Nothing broad broke: the same number of cities, more people, production level. What moved and
why, as far as the totals say: the military and most of the captures were the House players'
(each kept a garrison and joined its liege's wars, and cities passed between Houses and Crowns);
maintenance is paid by one empire again instead of being split among a realm's players, with no
Crown limit; research at turn 200 is lower without a realm sharing every tech. Not traced.

Six checked games to turn 250 (6 civilizations) formed 10 to 16 home Houses and 3 to 8 foreign
ones a game; at turn 250 most Houses were Pleased or Cautious, 0 to 3 Annoyed, none Furious, and
the AI picked the outsider once in 28 foreign Houses (its score takes the outsider only when
every local candidate would be Furious). So among AIs the bottom of the scale is rarely reached:
whether a human's wars reach it, and whether the AI's term is strong enough to keep it from a
war that would, is to be judged in play.

## Courting is a cultural channel (2026-11-20, the fourth build; a rules change, not measured)

**Since:** the Houses and their AI were removed 2026-11-28.

**Built, in every game** (git history of docs/PERSONS.md, "The fourth build"; git history of docs/CULTURE.md). A rules change is
not gated on the AI (CLAUDE.md). The guardrail ran 12 seeds × 300 turns, 6 civilizations, against
94be8522 (base → new). Turn 100 is identical: no channel is set before turn 110.

**What changed between turns 200 and 300:**
- **Research.** The world's research at turn 300 fell 26283 → 22692 (−14%; lower in 9 of 12 seeds),
  with the same population (4317 → 4327) and the same number of cities (622 → 619). Research per
  population fell in both groups: the Crowns 5.72 → 5.06, the Houses 6.43 → 5.41. At turn 200 it was
  higher (8238 → 9154).
- **Military and upkeep.** The world's military at turn 300 rose 4045 → 4824 (+19%), and unit upkeep
  per player 6.8 → 8.6. The cause is not more war or more building. With telemetry, over the same 12
  seeds:
  - war declarations made first-hand fell 113 → 103, of which between original civilizations
    48 → 43;
  - units built after turn 100 fell 4217 → 4165;
  - battles fell 2489 → 2421.

  The `wars` counter (704 → 897) counts team pairs: there are more Houses (alive at turn 300,
  191 → 210 players), and each joins its liege's wars.
- **Cities and eliminations.**
  - Cities taken between original civilizations rose 73 → 81; cities taken by barbarians fell
    47 → 38.
  - Eliminations rose 11 → 26: original civilizations 5 → 7, Houses 6 → 19. Of the Houses, 14 were
    ordinary one-city Houses, and 4 had been born of a courtship.
- **Culture.**
  - Channels set: Court 314, Guard 206, Spread Religion 90 (it was Foment Revolt 70 and Spread
    Religion 99).
  - 44 courtships reached their requirement: 33 split a House, 11 took a one-city House whole, and
    2 were held in full. Splits of the third build: 45 → 38.
  - Religions spread by a channel fell 69 → 52: Court and Guard now compete with Spread Religion
    for the one channel.

**Open:** what turns the extra upkeep into the research fall is not yet found. Candidates:
- units kept alive by the hold-march (`courted_to_hold` now fires: among AIs it never did under
  the third build);
- the lieges' grudge (`MEMORY_COURTED_HOUSE`, `MEMORY_SPLIT_HOUSE`) shifting sliders;
- fewer spreads of a state religion.

Nothing else broad broke. The research fall is on the work list (TODO.md), to be traced from
games.

## Houses without Persons of Note (2026-11-19, the third build; a rules change, not measured)

**Since:** the Houses and their AI were removed 2026-11-28.

**Built, in every game** (git history of docs/PERSONS.md, "The third build"). A rules change is not gated on the
AI (CLAUDE.md); the guardrail, 12 seeds x 300 turns against b4779d45, base -> new. Read with care:
a House is a player and a team of its own, so the per-player means fall with the player count
(alive at turn 300: 76 -> 195 players, 66 -> 69 of the 72 original civilizations) and two of the
event counters count Houses:
- `captured civ<-civ` (196 -> 762) is `stats.rs`'s change of a city's owner, so it counts every
  grant, founding and split. The true captures, `city_fell` by a civilization over seeds 1-4: 65 ->
  52. Barbarians: civ<-barb 28 -> 30, barb<-civ 4 -> 4.
- `wars` (112 -> 776) and `peace` (95 -> 613) count each team pair: a House joins its liege's wars
  (`WARPLAN_DOGPILE`) and is a team of its own to every enemy.
World totals: military at turn 100 11.6 -> 12.5 a player (the same player count then); at turn 300
the world's 3829 -> 4152, the world's research 17564 -> 22594 (+29%: knowledge shared in a realm).
Eliminated 9 -> 22, of which original civilizations 6 -> 3 (the rest Houses). Realms of 9 cities
or more hold a median of 2 Houses (1 to 4) at turns 200 and 300, against none before: the count
the House-count soak wanted (TODO.md). The Crown keeps its limit of 3 and grants the rest. Over
seeds 1-4 with telemetry: 17 foundings, 54 grants to a House, 6 splits, 66 requests (8 met, 39
refused), and no ultimatum, courtship or break-away: the AI liege keeps its Houses Pleased by
their tribute (rule 11), and the AI buyer courts only a Cautious or worse House of an enemy, so
among AIs those rules do not fire; they are a human liege's. Time a turn 34.9 -> 45.1 ms (+29%,
the players). Nothing broad broke.

## The memory of wrongs (2026-11-18, the owner's decision; a rules change, not measured)

**Since:** the bought-House memory went with the Houses (2026-11-28); `MEMORY_DECLARED_WAR` and
`MEMORY_TOOK_CITY` stay.

**Built, in every game** (git history of docs/PERSONS.md, rule 15; docs/PORTING.md "Changes from FFH2"). Before
it, `relation_parts` had no memory of a war or a conquest: a war counted -2 `at war` while it
lasted and nothing after (`war between us` reads `ai_at_war_counter`, which nothing counts up),
and a bought House was the one lasting grudge (`BRIBE_GRUDGE`, an attitude modifier that never
faded). Now the rules record `MEMORY_DECLARED_WAR`, `MEMORY_TOOK_CITY` and `MEMORY_BOUGHT_HOUSE`
(a House's wrongs for its liege too), decay them every turn (1 in 50 each), and the AI reads each
as a term capped at -3. A rules change is not gated on the AI (CLAUDE.md). Guardrail, with the
Houses' revisions of the same day (the army hold a contest, tribute raises remembered, the AI
keeping its Houses Pleased and buying with Become your vassal): 12 seeds x 300 turns against
f02bd011, base -> new: military at turn 100 11.7 -> 12.6, at 300 23.0 -> 25.6; research at 300
99 -> 116; cities taken between civilizations 431 -> 383, by barbarians 39 -> 40; wars 430 -> 502,
peace 289 -> 382; eliminated 14 -> 14. Nothing broad broke; more wars end in peace.
What to look at when someone does: how many wars are followed by another between the same two
within 50 turns (the memory lowers the attitude, which the cautious leaders' target choice reads),
and whether peace offers after a long war are still accepted (`judge_offer` reads the attitude).
The halving rounds half away from zero, so that a single wrong counts: a city taken -1, a declared
war or a bought House -2 (one step).

## Amphibious invasion on the forecast (2026-11-11, switch `INVASION`)

**Built, off by default** (`FFH_AI_INVASION_ONLY=ALL` turns it on). It fails steps 3 and 4 of the
loop (CLAUDE.md, "AI changes"): the estimate at sailing is overconfident (14 sailings, ~100%
predicted, 43% taken, skill -1.33: the defender gathers at the city during the voyage), and in 7
forks at a sailing (8 rolls each) it took the target in 14 of 56 rolls against the old rule's 20.
Over 7 full games the cities taken by sea fell from 18 to 7 and the overseas wars with a fight
from 12 to 2; what it does achieve is that a landing takes its city (8 of 8, against 15 of 134)
at half the transports. The idea is not wrong; the missing piece is an estimate of the garrison
on arrival, checked in the ledger, before the decision is turned on. Costs +14% per turn when on.
Variants tried on the way, each over the
naval autopsy (16 + 16 games of 300 turns, 7 full games):
- *The smallest force at 70%, support within 2 plots, a check at sea at the same bar*: 57 sailings
  in the full games, 38 turned home at sea, 5 landings; the ledger 92% predicted, 10% observed. A
  barbarian roamer or a hidden unit seen only from the coast flipped the forecast from 78% to 2%,
  every voyage.
- *Support counted over the whole voyage* (the enemy's moves times the turns to strike): no
  invasion launched in 32 games of 300 turns. Too pessimistic: field units counted as standing in
  the city.
- *Support for one turn, none for barbarian cities, home at sea only under 35%*: 40 sailings, 26%
  taken (16 landings, 9 captures). The fleets turned home were the misses.
- *The same with the force 50% above the smallest* (kept): 20 sailings, 43% taken, 8 of 8
  landings took the city.
Bugs the traces found and fixed on the way: a fleet of a Trireme and ocean ships going to and fro
on the coast (the group moves only where all can); the fleet sailing before the war it was prepared
for was declared and landing at peace; a fleet switching targets at sea (now the group's
`MISSIONAI_ASSAULT` on the city's plot); whole stacks boarding where the plan counted units.

## Supply lines (2026-11-10)

### The AI cuts an invader's line (`SUPPLY_CUT`, removed; the last commit with the code: `f5558d91`)

1. An expert facing an invading army puts a unit on its road (docs/SUPPLY.md as of `b7dade1d`,
   "Second pass", C; supply lines were removed on 2026-11-29):
   each turn, for at most two enemy armies we see within 6 plots of our cities, a plot of their
   known line whose closing leaves them none (a local search over the 7x7 plots around it); a
   spare of a garrison that reaches it within two turns goes there and fortifies.
2. It never fired on seeds 1-8 (each game identical with the switch off and on). Over seeds 1-32
   it sent 12 units in 7 games (all after turn 190), cut the line 3 times, lost 2 units, and changed
   nothing measurable (hungry 130 / 132 army-turns, starving 389 / 389, captures from civs 298 /
   296). The local bypass test mispredicted 9 of its 12 cuts (the rules' search found a way round,
   or another source). The lines of enemy armies near our cities are short and cheap: median 4
   plots, 94% with a slack of 10 or more of the budget of 24, so any plot of them has a way around.
3. One unit cannot cut such lines; a line is cut by one plot only at a choke point or near the
   budget. Not kept (2026-11-10, the designer's decision). A later attempt needs both a tighter
   budget (or lines that run long) and an exact test (the known search taking hypothetical
   blockers), not a better local test.

## Magic civilizations (2026-10-28)

The kept versions are in docs/AI.md, "Spellcasting", "Magic civilizations". Numbers are full games
(6 civs, standard map, to a decision or turn 690), the Amurites, Sheaim, Svartalfar and Balseraphs
each forced into slot 0 on seeds 1-30 (120 pairs), `civ_ab.py` against the same binary with the
switch off (for a switch every civilization may play, on for the forced civilization only:
`--new-env FFH_AI_<NAME>_ONLY={civ}`); "arcane" counts arcane casters (unit combat Adept).

### Sorcery right after Writing, whether or not we had an Adept (`ARCANE_PATH`, replaced)

1. A magic leader's Adepts study 30 to 70 turns before they can become Mages, so the school should
   open early and Sorcery (2000 beakers) come as the students reach level 4: Mysticism and
   Knowledge of the Ether after the first essentials, a sphere tech and Sorcery after Writing.
2. Knowledge of the Ether came at turns 115-150 instead of 170-250, arcane casters at turn 200
   0.1 -> 0.5, but the Sheaim lost share at turns 200-300 (-151, t -2.0; -179, t -2.1): Sorcery
   came before the Adepts it was for, and its 2000 beakers before the economy's techs. Pooled: win
   12.5% -> 11.7% (5 / 6), share@end -100 (t -0.97).
3. Sorcery waits for a student (an Adept of ours that can become a Mage). With that: win 12.5% on
   both sides (6 / 6; Svartalfar 2 -> 5 wins), share@300 -99 (t -1.70), share@end -81 (t -0.67);
   the cost is spread thin (population -2 at turns 200-250; cities, techs, production equal).

### A caster for every three field units, counted in the army (`MAGE_ARMY`, replaced)

1. At turn 400 a magic civilization had 4 arcane casters to 45 military units: its corps was
   (cities + 2) / 2 at most, trained only while the training city saw no threat at all, and an
   expert's magic army has its Mages in proportion. A magic leader kept a caster for every three
   field units, its war wizards counting toward the army target (so the army's size held), and
   trained casters while a raider the garrison held was in sight.
2. The casters came (made per game about 4.5 -> 10, arcane at turn 200 0.4 -> 1.1, Mage-turns
   x1.9) and died in proportion (about 30% of those made on both sides), but win 13.3% -> 10.0%
   (0 / 4, p 0.125), share@end -90 (t -1.30), legacy@end +64 (t 0.92). The army held its size, so
   the war wizards replaced fighters and defenders: cities lost to civilizations 3.02 -> 3.48 a
   game, cities taken 2.60 -> 2.67; research 7-11% lower at turns 250-400 (the slider, for the
   casters' upkeep). In the four games lost (Sheaim 20 and 30, Svartalfar 8, Balseraphs 18) the
   empire fell behind in research from turn 250 and lost cities it had held.
3. A Mage neither attacks nor holds a city as a fighter does; its Fireball adds to what the
   fighters do and does not replace them. The casters come on top of the army, one for every four
   field units.

### The first package on fresh seeds (Sorcery after Writing, Adepts for the army before Sorcery; replaced)

1. The four behaviours kept on development seeds (`ARCANE_PATH` with Sorcery after Writing once
   we had an Adept, `BARRAGE`, `CASTER_FORCE`, `MAGE_ARMY` with a caster for every four field
   units) and `CITY_SPELL_THREAT`, on for the forced civilization only against all off, fresh
   seeds 52001-52040 (160 pairs, telemetry on).
2. Every magic measure rose -- arcane casters at turn 200 0.06 -> 0.88 and at turn 400 3.6 ->
   5.4, Mages at turn 400 2.6 -> 4.3, the first Mage (median) at turn 450 -> 350, spell damage 72
   -> 99 and summon kills 9.5 -> 14.8 a game -- but win 16.2% -> 9.4% (7 / 18 seeds, p 0.043),
   the Balseraphs 13 -> 5 wins, share@end -48 (t -0.47), legacy@400 +62 (t 1.03). The economy
   paid in the window that decides these games: research -6% at turn 200, -11% at turn 250, -8%
   at turn 300, the slider at turn 200 67% -> 60%, population -1.4, unit costs up; most of the
   lost games split from the base between turns 150 and 250, before a single Mage. Sorcery's
   2000 beakers came right after Writing, ahead of Trade, Currency and the other economy techs,
   and the army's extra Adepts were trained a hundred turns before they could be Mages.
3. An expert times both to pay: Sorcery after the economy's tier 2, and the army's casters once
   they can be Mages (the corps the traits and unique casters keep comes before, as it did).

### Knowledge of the Ether right after the first essentials (`ARCANE_PATH`, replaced)

1. The package again with those two timings (seeds 52001-52040, now development seeds): an Adept
   studies 30 to 70 turns before it can be a Mage, so the school still opened early -- Mysticism
   and Knowledge of the Ether right after the early military tech, Exploration and Mining.
2. The late game recovered (share@400 +103, t 1.39; legacy@400 +111, t 1.74; share@end +2), but
   win 16.2% -> 10.0% (5 / 15, p 0.041; Balseraphs 13 -> 7, Amurites 4 -> 1, Sheaim 5 -> 2) and
   share@200 -43 (t -1.46): only 2 of 160 games stayed the same, and Knowledge of the Ether at
   turn ~120 let the corps the traits keep train its Adepts (0.9 at turn 200 instead of 0.06) that
   then waited 150 turns and more for Sorcery, at the economy's cost, while the games' leaders
   pulled away.
3. The Adepts should be in school when Sorcery is in sight, not a century before: the magic
   leader's beeline is Sorcery itself, with Knowledge of the Ether and the sphere tech on the way,
   after the economy's tier 2 (the Amurites' own plan already did this).

### Puppets counted as Fireballs (`MAGIC_WAR`, `CASTER_FORCE`; fixed)

1. The package with the Sorcery beeline after the economy, the mage army with Sorcery and
   `MAGIC_WAR` (each caster whose spells hurt counts 10% of a defender's health in the war
   gate's takeability test), on fresh seeds 53001-53040 (160 pairs).
2. Win 13.8% -> 10.6% (4 / 9, p 0.27), share@400 +45 (t 1.40), share@end +22 (t 0.38); the
   Amurites, Sheaim and Svartalfar together 10 -> 9 wins, the Balseraphs 12 -> 8 -- as in every
   version of the package. In the Balseraphs' lost games they declared more wars, and earlier,
   that took nothing (seed 53002: war at turn 376 instead of 455; 53004: 49 casters made instead
   of 9, 20 cities taken and 19 lost). Every Balseraph caster knows Create Puppet (a
   civilization spell, FfH weight 1000), a summon of strength 2, so each counted as a Fireball:
   the gate saw 40% off every defender.
3. Spells with an FfH weight of their own are cast for the weight, not the fight: the war gate
   and the force estimate leave them out, as the barrage did.

### Spheres chosen by the caster's role (`ROLE_SPHERES`, reverted before measuring)

1. An expert specializes his casters: Fire for the Mage that marches with the army, Earth or
   Mind for the one that holds a city. A war wizard valued spells that hurt enemies half again
   when choosing a sphere, a city mage city spells and lasting blessings half again.
2. In three traced full games (Amurites 10, Sheaim 6, Svartalfar 7; switch on against off) the
   casters took less Fire, not more: the Svartalfar 12 Fire promotions -> 0, the Amurites' Fire II
   10 -> 9 and Enchantment 14 -> 25, and Sheaim summons won 10 fights instead of 41. An Adept
   studies in the city-mage role (the corps fills city mages first), so it picked city spheres just
   before Sorcery made it a war Mage.
3. A caster's role at promotion time does not tell its job: the sphere would follow the job the
   corps plans for it (war Mages-to-be among the students), not the role it holds while it waits.

### Mana bought for its sphere (`MANA_TRADE`, removed: never fired)

A mana we lacked was worth, in a trade, a tenth of what its sphere is worth to a fresh caster of
ours (25 at most, two happy resources). In four traced games (Amurites 7 and 10, Sheaim 6,
Svartalfar 7) no mana was ever bought, with or without it: the AIs sell only a spare copy
(`trade::buy_resource_offer`), and mana nodes almost never come in pairs. Trading for mana needs
a swap of single copies (a resource of ours they value more for their only mana), which the
trade code does not offer.

### City mages to the front (`MAGE_FRONT`, reverted)

1. A city mage stayed in its own city: in seed 4 (Amurites forced) a Wizard cast Haste in a quiet
   city while three cities a few turns away fell to a stack of Champions. An expert moves his
   Mages where the fighting is: a mage with a spell that hurts (a Fireball, not an Adept's Haste or
   Floating Eye) left a quiet city for a threatened city of ours without a mage within six turns.
2. On for the forced civilization only: win 12.5% -> 10.0% (1 / 4), players alive at the end
   down (t -2.03), legacy@end -66 (t -1.45); 51 of 120 games changed. In the changed games the
   casters lost rose sharply (Amurites seed 18: 2 -> 26, seed 2: 2 -> 13; Svartalfar 24: 3 -> 14;
   Balseraphs 6: 1 -> 13): the threatened cities they went to were the ones that fell, and every
   unit in a city that falls dies with it. A first version also sent Adepts (no damage spell) and
   one died in the city it walked into.
3. "Threatened" is the wrong test for where a Mage helps: a city the enemy is about to take is a
   trap for every unit in it. The barrage already lets a city's own mage hurt the stack at its
   gates. A Mage would go where the city holds with it and falls without it -- that needs an
   estimate of the siege's outcome, which the AI does not make yet.

## Leader traits (2026-10-26)

The kept version is in docs/AI.md, "Leader traits". A trait's play is kept whatever its measured
cost (the owner's decision: flavour as much as strength), so these entries record versions that
were replaced because the games showed a flaw, and what the games showed. Numbers are full games
(6 civs, standard map, to a decision or turn 690), seeds 1-40, `trait_ab.py` against the same
binary with `FFH_AI_TRAIT_OFF=all`; "pooled" is every trait on, "alone" one trait on (the others
off), which leaves out what the other traits' players do to their neighbours.

### Raiders pillaging the land of the city they besiege (replaced the same day)

1. A Raiders leader's stacks pillaged every improved enemy plot they stood on, and a siege holds
   its stacks on the plots around the target city for turns.
2. In the traced games the siege stacks stripped the target city's own land: Hannah (seed 2)
   pillaged a town four times over at the city she was taking (town, village, hamlet, cottage:
   164 gold) and then owned a city with bare land. Pooled, the Raiders leaders won 11.1% of their
   games instead of 17.8% (1 / 4 seeds won by one side only), share@end -119 (t -0.91).
3. The plots within two of the city the war operation is taking are spared (ours once it falls);
   the march and the raids pillage the rest. Pooled again: share@end +170 (t 0.93), cities +0.7,
   cities taken +0.7.

### Financial counting the threshold on every plot (replaced the same day)

1. A Financial leader gets +1 commerce on plots with 2 or more; the workers' valuation
   (`plot_calculate_improvement_yield_change`) leaves that out, so the first version added it on
   every plot, at the averaged grown yield of a cottage (a cottage counted as a town for two
   thirds).
2. Alone, the Financial leaders won 11.1% of their games instead of 26.7% (2 / 9, p 0.07),
   share@end -291 (t -1.42). Their alive players had a fifth fewer hammers around turn 250
   (-2.6 at turn 200, t -2.4; -4.5 at turn 250, t -2.5) and more research only from turn 400
   (+48, t 2.7). Traced (seed 22, Garrim): cottage decisions 50 -> 98 in 250 turns, farms
   94 -> 79, mines 83 -> 65, roads 96 -> 75 -- the workers' turns went into cottages, many on
   plots no city worked, where a cottage never grows and the extra commerce is never had.
3. The extra commerce counts only on a plot a city of ours works now, weighted as the yields are
   (the improvement 1, its grown form 2). On seeds 1-40 that version still looked worse (win
   26.7% -> 17.8%, share@end -506, t -2.52), but most of the seeds 1-40 numbers were the games'
   chaos, not the change: a change re-draws every game it touches, so a group that won more than
   its share of these seeds falls back and one that won less rises -- in runs where only
   Industrious or Spiritual was played, the Summoner leaders' win rate went 0% -> 14% and the
   Arcane leaders' 4.8% -> 9.5% with their own play off. On 60 more seeds chosen for a Financial
   leader (41-129, 87 Financial players), Financial alone against all traits off: this version
   win 18.4% -> 18.4% (7 / 7), share@end -32 (t -0.24); a variant skipping the extra commerce
   while the city is short of food 18.4% -> 20.7% (9 / 7), share@end -57 (t -0.52). Both had
   fewer improved plots worked around turn 250 (-3.4, t -2.7; -2.9, t -2.4); on an improved plot
   the extra commerce could tip a farm into a cottage that starts over, so the kept version counts
   it only on an unimproved worked plot: win 18.4% -> 17.2% (6 / 7), share@end -39 (t -0.33),
   improved plots worked at turn 250 still -2.9 (t -2.2; not the replacements, then -- unexplained,
   and within what a dozen compared fields throw up by chance).

### Aggressive counting its Combat I from the start (replaced the same day)

1. An Aggressive leader's fighters start with Combat I (+20%), which neither the power rating
   nor a unit type's strength counts, so the war bar (`diplomacy`: the power edge over a target,
   our best trainable attacker against its cities' defenders) undervalued them.
2. With every trait on (fresh seeds 7401-7496, 85 Aggressive players) they won 14.1% of their
   games instead of 21.2% (4 / 10), share@300 -91 (t -2.04). Alone (the other traits off) the
   win rate held (21.2% -> 20.0%, 7 / 8; share@end -24) and they took more cities (+1.3, t 2.0),
   but the war came early: at turn 200 wars +0.2 (t 3.3) and military +13 (t 3.1), and 0.6 fewer
   cities (t -4.4); at turn 300 research -28 (t -3.5). Preparing a war halves the settlers and
   turns production to the army while land is still free -- the cost docs/AI.md records for a
   looser war gate in general.
3. The bonus applies once the home landmass is full (`naval::home_is_full`: under a quarter of
   it unowned). Alone: win 21.2% -> 23.5% (5 / 3), share@end +30 (t 0.38), the same game to turn
   200, cities taken +0.8 (t 1.7), research at turn 300 -8 (t -2.3: the price of the wars).

### Summoners summoning more without more casters (kept, but did not do it alone)

**Since:** the 1.5x for the longer summon was removed 2026-12-08 ("Spells without micromanagement",
above).

1. The first version's Summoner leaders summoned 15 times a game (fresh seeds 7401-7420): casters
   came around turn 300 and summoned only in fights. Three changes aimed at that: research toward
   the Adept (Knowledge of the Ether), Raise Skeleton at peace while the army is short, and a
   temporary summon valued 1.5x for the turn longer it lasts.
2. On 40 seeds with a Summoner leader (45-136, 48 players) they summoned 16.8 times a game against
   16.9 before, though the first summon came at turn 266 instead of 295: 0-4 casters were alive at
   a time and they died in the fights where they summon (seed 45: one Adept at turn 200, none at
   250 and 300); the peace skeletons hardly fired, as these empires met their peacetime army
   target (permanent summons pay support like any unit, so the cap stays).
3. The bound was the number of casters. With the bigger corps of the civilizations with unique
   casters, (cities + 2) / 2, the same seeds gave 24.3 summons a game (Tebryn 43.5, Os-Gabella
   32.5), 15.0 Fireballs, win 12.5% -> 14.6% (1 / 0), share@end +59 (t 0.43); on fresh seeds
   7501-7604 16.4 against the first version's 10.3 (docs/AI.md, "Leader traits"). The three
   changes stay: they bring the casters sooner and give them more to do.

Lesson for measuring a trait (or any play a few players have): 40 seeds give each trait 15-45
players whose win rates move by 10 points on chaos alone. Play the trait alone (the other traits
off, so only games with its leaders change) on seeds chosen to contain its leaders, 60+ of them,
before reading a drop as a flaw.
## Round 7g: the simulation for every attack (2026-10-25)

### Field attacks as a pure trade of what kills and losses are worth (replaced)

1. **Why it made sense.** The field estimate (`military::assess`/`attack_ok`) counted a third of
   a kill for every lost fight whatever the odds, the defender's strength or first strikes (four
   Warriors at a Griffon at 1%), took each attacker's odds against the best defender at full
   health, and passed up good shots (a wounded Lizardman at 60%). The faithful simulation
   (`combat_sim::simulate`, the rules' group-attack order) gives the expected kills and
   losses; an expert attacks when the exchange favours him. So: attack when the kills are worth
   more than the expected losses (`combat_sim::worth`: cost or 15 hammers a strength point, whichever
   is more, plus a tenth per experience point), kills counting double on our land and half again
   against barbarians elsewhere.
2. **Why it did not hold.** One player with it against opponents without (`civ_ab.py --civ all`,
   seeds 33001-33016, 304 paired games, 300 turns): win rate 12.2% -> 9.2% (16 seeds won only with
   it, 25 only without), share -3.9% (t -1.34), legacy -4.1% (t -1.42). The player was behind in
   military units by turn 100 (-0.33, t -2.4) and in power, workers (t -2.5) and cities by turn
   200. In traced games the switch added about 110 attacks a game the old rule refused: 285 of 439
   by lone units, 126 whose best simulated fight stayed under 50%, a quarter against animals
   (which stay out of our borders). The weights made a Warrior (worth 45) a fair trade for a Bear
   (75 x 1.5) at 40%; every loss of a lone unit was a whole stack, early, when units are scarce.
   Reweighted (losses at 150%, animals at half), it swung the other way: a lone unit passed up a
   Lion at 75%, six units a barbarian Axeman they would surely kill.
3. **What it implies.** A trade sum is too sensitive to its weights to be the decision, and it
   prices neither the experience a winner gains nor the threat removed. The kept rule decides as
   an expert does, on the simulation's numbers: attack when the attacker the rules send has good
   odds (65%; 75% hurt); grind at worse odds only when the stack clears the plot (every defender
   90% sure to fall) and the trade is favourable; a capture when the city falls. The simulation's
   accuracy -- first strikes, wounded defenders, the real attacker order -- is what the old rule
   lacked, not a different notion of when to attack.

### Field attacks on good odds or a clearing grind, raiders at face value (replaced)

1. **Why it made sense.** After the pure trade (above): attack when the attacker the rules send
   has good odds, wear the defenders down only when the stack clears the plot at a favourable
   trade -- the old rule's intent on the simulation's accurate numbers, without its hopeless
   grinds (six units at an Elephant at 0.2%).
2. **Why it did not hold.** One player with it (304 paired games each, 300 turns): seeds
   33001-33016 win rate 12.2% -> 12.2%, share -3.1% (t -1.61), legacy -3.7% (t -1.89); seeds
   35001-35016 win 17.1% -> 14.1% (15 / 24), share -1.2%. The player was behind in military by
   turn 100 on the first set (t -2.9), and the games lost more cities to the barbarians (+0.33 a
   game, t 2.2); the player ended with fewer cities (-0.34, t -1.8 on the second set).
3. **What it implies.** Grinding at a raider near our cities is not a trade of units: the raider
   left alone takes a city. The old estimate's eagerness, wasteful by unit value, was protecting
   the cities. Kept: raiders (not animals) on our land or within three plots of one of our cities
   count four times their worth, so a grind that clears them is always worth it; elsewhere the
   rule stands.

## Round 7c: wars, diplomacy, councils (2026-10-22)

Two first versions of round 7c's behaviours (docs/AI.md, "Diplomacy" and "Round 7c") were
measured, traced and replaced by the versions kept.

### Tech-trade discipline by monopoly value, the leader refused outright (replaced)

1. More Naval AI's `CvTeamAI::AI_techTrade` keeps a technology while few civs know it, the more so
   the more it is worth (`AI_getTechMonopolyValue`: unbuilt wonders, world units, strong units),
   and an expert does not feed the runaway leader. The first version refused the clear leader
   (a share 1.5x the runner-up's) and the victory rival every technology, any military technology
   while we prepared or fought a war, and to a non-friend any technology of monopoly value 50+ that
   most civs we had met lacked.
2. In 24 full games (seeds 1-24, everyone with it against everyone without) it withheld 1,000
   swaps as monopolies, blocked 353 with the leader or rival and 64 military ones; the world fell
   4.5% behind in technologies at turn 300 (t -3.0), legacy -3.7% (t -2.7), power -5.5%, and games
   were decided 29 turns later. One civilization with it against the rest (`civ_ab.py`, seeds 1-4,
   76 pairs) won 18.4% of its games against 21.1% (5 seeds won by the base only, 3 by the new
   side), share at the end -143 (t -1.5), legacy at turn 200 -1.9 (t -2.4), rank 3.5 -> 3.7.
3. The swaps here are one for one at similar cost, so each side gains a technology against every
   other civ; refusing one costs the refuser the technology it would have received, while the
   others trade on. Keeping a monopoly pays only when the technology itself is a race -- the wonder
   one of our cities is building (More Naval AI's DENIAL_MYSTERY) -- or a weapon against a
   neighbour we may fight; and the leader's swaps are worth taking when they favour us. The kept
   version does exactly that (125% from the leader, the victory rival still refused).

### Re-check before declaring at the selection's 120% margin (replaced)

1. More Naval AI checks a prepared war once more before declaring it ("last chance to change our
   mind", `AI_doWar`): the target must still pass the gate that chose it. The first version used
   the gate unchanged but for 10% slack on the power bar, so takeability kept its 120% margin:
   our best trainable attacker against the best defender of their weakest city, fortified.
2. Seeds 1-48, 300 turns, against the same binary with it off (in seeds 1-24, 39 prepared wars
   dropped, 35 as no longer takeable): wars declared 3.04 -> 1.67 a game (t -6.3), civ cities captured -24%
   (t -2.8), legacy +0.8% (t 1.0). The test takes the weakest of their revealed cities, and
   revealing more cities can only lower it, so a target that passed at the selection and fails at
   the declaration has better defenders after the 30-40 turns of preparation (telemetry reason
   `not_takeable`; not traced city by city), while our massed army is the same.
3. The 120% margin selects wars (docs/AI.md, "War conversion vs. decisive wars"); at the
   declaration the army is massed at the border and the question is whether its units still match
   the defenders. The kept version asks for parity there: full games, wars +4%, legacy +3.7% at
   turn 400 (t 1.7).

## Low-hanging fixes (2026-10-21)

Six fixes for things a good player does differently, found by tracing seeds 1-18 (the two kept --
great people building shrines and rushing wonders, explorers moving one safe turn at a time --
are in docs/AI.md, "Measured together", round 6: neutral on fresh seeds, kept as plainly right
play), and two garrison quotas tried after review. Each was measured alone against the same binary
with it off (a scratch switch), seeds 1-48, 300 turns (6 civs, standard map); the great-person
change also in full games, the allied-barbarian one with the Clan of Embers forced.

### Young units never scrapped (removed on review)

1. Traced build-then-scrap churn: in the civs that scrapped most (seeds 3 and 5), 30-60 units a
   civ were trained in the windows they scrapped 8-34, and scrapped defenders were often 1-9 turns
   old (a Svartalfar bankruptcy scrapped one a turn while its cities trained new ones). The build
   rules (`production::decide`: a visible threat within 3 plots, a barbarian unit within 3-4) and
   the scrap rules (`finance::disband`, `empire::disband`: no threat in sight, a barbarian within
   4) both read the moment, so a raider walking in and out of range flipped both.
2. A unit trained in the last 20 turns was never scrapped for upkeep. Development (seeds 1-48):
   cities lost to the barbarians -24% (t -2.5), gold +8% (t 2.4), legacy +1.0% (t 0.8); validated
   only inside a combination with the great-person and explorer changes, which was neutral on
   fresh seeds (docs/AI.md, round 6).
3. Removed on the owner's review: the 20 turns is an arbitrary time constant on the scrap side,
   and the build and scrap rules still disagree. The right version is one notion of what a city
   needs that both sides read -- see the next entry for why that notion cannot be built from
   lasting map features alone.

### Garrison quota from lasting threats only (reverted)

1. The owner's rule: a city's defenders follow what it needs in expectation, not a barbarian
   wandering into range; what is needed is built and kept whatever it costs (research pays),
   what is not is not built. One quota for production, finance and the bankrupt rule: one, two
   in the capital, one more within 4 plots of a barbarian lair or town, at war, for a defensive
   leader, the victory guard; no affordability cap; nothing seen this turn (no +1 for a threat in
   sight, no barbarian unit counted). Above it only step 1's overwhelmed garrison trained more.
2. The churn went (seed 3: defenders trained 183 -> 78, units scrapped 110 -> 42, scrapped under
   10 turns old 30 -> 3) and the cities fell (seeds 1-48, 300 turns): military -18% at turn 100,
   -22% at turn 200 (t -11); cities -6.6% at turn 100 (t -3.9), -5.1% at turn 300 (t -2.4); cities
   lost to the barbarians +73% (t 2.5), razed +112% (t 3.7); civs eliminated 0.33 -> 0.58 a game
   (t 1.9); legacy -2.8%, -4.1%, -3.0%.
3. The raiders in sight are not noise: barbarians spawn in the unowned land around our frontier
   and roam, and lairs and towns account for few of them, so a quota from lasting map features
   undercounts the expected threat badly. The principle holds, but "in expectation" needs an
   estimate of how often raiders come by each city, which the moment cannot give and the map
   alone does not: a per-city record of the threats seen (a field on `City`, saved with the game:
   the turn and strength of the last threat, or a decaying average), read by both the build and
   the scrap rules.

### Garrison quota from a record of threats seen (reverted)

1. The entry above implied it: "in expectation" needs an estimate of how often raiders come by
   each city. `City::ai_threat_record` (saved) was the owner's AI record of the threats seen:
   once a turn it kept (D-1)/D of itself and gained 100 when an enemy (not an animal) was in
   sight within 3 plots. One quota for production, finance, the bankrupt rule and the defenders'
   placement (`units::garrison_quota` never below it): one, two in the capital, one more near a
   lair or barbarian town, one more once the record reached a first bar and two at a second, war,
   a defensive leader, the victory guard; trained whatever it cost, never scrapped below it
   (keeping at half the training bar, so a defender trained for raids outlasted the lull).
2. Every variant lost against master's quota (seeds 1-48, 300 turns; legacy / research at turn
   300, t in brackets; cities lost to the barbarians per game, master 1.75):

   | record (D, first bar, second bar) | legacy | research | lost to barbarians |
   |---|---|---|---|
   | 20, 150, 400 | -4.2% (-1.5) | -10.0% (-2.2) | 1.79 |
   | 20, 100, 300 (one sighting trains) | -6.4% (-2.4) | -9.7% (-1.9) | 2.50 |
   | 40, 150, 400 (longer memory) | -7.2% (-3.1) | -12.4% (-3.1) | 1.96 |
   | 20, 150, 400, master's affordability cap kept | -5.1% (-2.0) | -10.3% (-2.5) | 1.62 |
   | the same without the placement floor | -3.6% (-1.4) | -3.9% (-0.9; -7.5% at turn 200, t -2.1) | 2.04 |

   The longer and the more firmly defenders were held, the worse; none lost fewer cities to the
   barbarians. Keeping master's affordability cap changed nothing (the cap rarely binds); the
   placement floor (a defender never leaving a city below its need) cost a third of the loss --
   spare defenders no longer walked to the city under attack -- and the rest is the upkeep of
   the defenders held between raids.
3. In this game a defender is cheaper to rebuild than to keep: a Warrior is 25 hammers, its
   upkeep is paid every turn it stands. Training one when raiders are in sight and scrapping it
   when the upkeep bites is a reasonable rent-or-buy choice, not a bug, and holding garrisons
   by an estimate of the expected threat does not save the cities that would pay for them. If
   the build-and-scrap pattern is attacked again, the lever is the cost of the reaction (train
   the cheapest adequate defender, or move one from a city with a spare), not holding units.

### One garrison quota for production and placement (2026-10-28, reverted)

1. A review found two quotas that disagree. Production's (`production::decide`: one, the capital,
   a threat in sight within 3 plots, a lair or barbarians within 3, the rival defenders, a
   defensive leader, the victory guard; the second defender after turn 30 near barbarians within
   4) and placement's (`units::garrison_quota`: one, the capital, the danger map -- what can
   strike the city next turn --, the rival defenders). A defender trained for a term placement
   lacks is spare there and walks to a needier city while its city trains another. Traced (seeds
   1-12, 300 turns, 72 civs): of 1757 defenders trained and 1266 walks from one of our cities to
   another, 248 left their city below production's quota and 162 of those were followed within
   15 turns by a defender trained there; 480 walks in all were followed by one (the first of them
   a second defender in 196). The suspected terms were not the cause: the defensive leader term
   never fires (no FFH2 0.41 leader has `iAIValueDefense` above 100), the victory guard was on 0
   of the 1757 trainings, a lair behind 11 of the 248. The gap is the two threat models: in 167
   of the 248 the city saw barbarians within 3 plots that could not strike it next turn, and 187
   of them walked to a city that enemies could strike next turn. `defense::quota(g, c, danger,
   rival)` (switch `GARRISON_QUOTA`) was one quota for both: the union of the threat terms
   (unless the garrison holds the raiders), the lair and barbarian terms, the second defender as
   a floor of two, the rival defenders, the treasury cap, the victory guard; placement capped at 5.
2. It did not stop the walking. Traced (seeds 1-12): walks 1266 -> 1663 (more cities now asked
   for a defender, so more spares walked), walks followed by a defender trained in the city left
   480 -> 676, defenders trained 1757 -> 1707. Eight forks at walks that left a city below the
   one quota (seeds 1-4, the game played with the old quotas to the fork, 30 turns): in seed 1
   turn 111 (Luchuirp) both branches lost the threatened city to barbarians four turns later; the
   old placement retook it at turn 118 with the defenders it had sent, the one quota kept five
   in the sending city and never did (2 cities against 4 at turn 141); in seed 2 turn 170
   (Ljosalfar) the city the one quota held its defenders in fell at turn 196 while the old
   branch kept all five cities; the other six changed no city. Games, the same binary with the
   switch off (6 civs, standard, 300 turns): development seeds 1-48 legacy@300 +1.3% (t 0.59),
   share@300 -1.2% (t -1.43), cities lost to the barbarians -33% (t -2.1); fresh seeds
   47001-47048 legacy@300 +0.4% (t 0.24), share@300 -0.3% (t -0.37), cities lost to the
   barbarians -13.5% (t -0.74).
3. The disagreement is triage, not churn: a city that sees raiders three or four plots out gives
   its spare to the city they can strike next turn and trains a replacement, which is what the
   previous entry calls the cheap reaction (move one from a city with a spare). One count for
   both sides makes the city that only sees raiders hold the defender the struck city needs.
   It was reverted for that reason -- the concept was wrong, not its implementation: production's
   quota is how many defenders a city builds and keeps over the coming turns, placement's is where
   one must stand now, and the forks above lost cities through exactly that conflation (the share
   figures were not the ground). If
   the two are reconciled again, the shared notion is urgency, not a count: placement ranks
   cities by what can strike them against their garrison (`View::peril`), and production knows
   it trains reserves for the cities around it. Noticed then, fixed since (a bug, kept whatever
   it measured): in placement's search for a needy city (`units::garrison_unit`), a city whose
   defenders already took their orders this turn counted them twice (committed and present), so
   spares walked mostly to cities whose garrisons came later in the turn's order. Counted once
   (seeds 1-48, 6 civs, 300 turns, against the double count): cities lost to the barbarians
   128 -> 104, cities captured by civs 225 -> 194, civs alive at turn 300 273 -> 279,
   population +2.3%, production +4%, leader share and legacy score unchanged.

### Settlers under a threat the garrison holds (reverted)

1. `expansion::settler_choice` trains no settler while any visible enemy is within 3 plots,
   whatever the garrison (its `defense` argument is unused), while the rest of
   `production::decide` lets a threat the garrison holds twice over pass. In seeds 1-5, 100 of the
   619 capital decisions before turn 150 had such a held threat, the capital at or near its
   happy cap at size 3+, and went to something else (39 Warriors, 21 Workers); seed 3's Sidar sat
   at size 6 from turn 52 to 85 with 4 defenders against a threat of 293 and reached turn 100 with
   one city and 14 military units; 19 of 94 civs had one city at turn 100.
2. Training settlers under a held threat did found more cities early: +9.8% at turn 100 (t 4.3),
   +5.3% at turn 200 (t 2.5). They were smaller (3.67 -> 3.46 population a city at turn 100), the
   costs rose from 34% to 37% of the commerce at turn 200 (maintenance, civic upkeep and unit
   support all up), the research slider fell (61 -> 55% at turn 200, t -3.6) and more cities fell
   to the barbarians (80 -> 95 by turn 200, 121 -> 133 by turn 300). By turn 300 the cities were
   back to the same number (-2.3%) and techs were -7.0% (t -2.3), legacy score -5.1% (t -1.9).
3. The same result as the faster openings in docs/AI.md ("Settlers and escorts", "Tried and
   dropped") and the sparse-world note: in this game, cities the economy and the garrisons
   cannot carry yet are a cost, not a lead, and the barbarians (whose cities the rules create
   in step with ours) take the extra ones. The idle capital is a symptom of the opening's real
   bind -- the maintenance a second and third city brings before the techs that pay for it --
   so the lever is the economy that supports cities (Code of Laws / City States timing,
   Courthouses), not the settler gate.

### Allied barbarians no longer counted as a threat (reverted)

1. The Clan of Embers and Charadon's Doviello are at peace with the barbarians, but
   `production::barbarians_near` (an extra defender in the city's quota, the "second defender
   first" rule, finance's garrison keep) and research's military pressure counted barbarian units
   all the same (docs/AI.md listed it as a known gap). At turn 300 (seeds 1-8) the Clan had the
   most military per city of any civilization (6.7, against 1.6-5.3), unit support at 25% of its
   commerce and research at 40%.
2. Across all civilizations (seeds 1-48, 23 games changed) it looked good: legacy +2.3%, cities
   lost to the barbarians -31% (t -2.1). With the Clan forced into slot 0 (full games, seeds
   1-24, `civ_ab.py`): its finances improved as intended (unit support 22 -> 15 gold and the
   research slider 41 -> 54% at turn 300; Longbowmen 26 -> 17, Archers 11 -> 5 at the end), but
   it lost twice as many cities to its rivals (0.95 -> 2.25 by turn 300, 1.9 -> 3.3 by turn
   400), held fewer (11.7 -> 10.6 at turn 300, 14.5 -> 11.8 at turn 400), and won less: 58% ->
   42% (won by one side only 4 / 8), share@end -498 (t -1.40). The other civilizations' gain was
   the Clan's loss.
3. The barbarian term is the only garrison term that grows with a frontier, and for the Clan it
   was standing in for the missing one: the threat of neighbouring civilizations (the Clan, at
   peace with the barbarians and strong, is attacked often). The right version is a garrison
   quota that weighs rival civilizations' land power near the city (what a player watches
   along a border); with that in place the barbarian term can drop for barbarian allies.

### Worker demand only where a build is possible now (reverted)

1. Workers had nothing to build in 8-45% of their turns before turn 100 (seeds 1-5; a Malakim
   pair waited from turn 40 to 83 while Bronze Working was researched), and 27% of the hammers
   before turn 100 went into workers. `production::worker_target` counts every worked plot
   without an improvement as demand, including plots no known build can improve, so cities
   trained a second worker for land the first could not touch yet.
2. Counting only plots where a build is possible now cut the workers at turn 100 by 15% (2.11 ->
   1.79 a civ) and with them the improvements: worked plots improved per citizen 0.71 -> 0.62 at
   turn 100, 1.01 -> 0.94 at turn 200. Research fell at every checkpoint (-3.7%, -5.1%, -3.7%),
   techs at turn 300 -3.7% (t -1.2), legacy -2.4% (t -0.9); nothing gained.
3. The idle worker is the one standing ready when the tech arrives; its waiting turns are the
   price of improving the land the turn it can be. Same conclusion as gating the first worker
   (docs/AI.md, "Workers"): the early worker count is not where the waste is. If the waiting is
   worth reducing, the lever is research timing (the techs that give the waiting workers work),
   not fewer workers.

### Stuck workers take their next best job (reverted)

1. A worker's build target is chosen by this AI's danger map, but the move there
   (`MOVE_SAFE_TERRITORY`) can be refused by the rules' AI path finder (a non-combat group next
   to danger, C++ `pathValid`), and the worker asked for the same job again next turn without
   moving (docs/AI.md listed it as a known gap; 44-151 such worker-turns in 300-turn games).
   On a refused move the worker took the next best job it could walk to (up to four tries).
2. The repeats went (19 -> 0 and 6 -> 0 in two 200-turn games, seeds 2 and 5): they were rarer
   than the first count suggested. The workers switched jobs far more often (build orders 560 ->
   879 in seed 2), and the economy came out slightly worse (seeds 1-48): production -1.8% (t
   -2.1) and research -1.9% (t -2.2) at turn 100, production -3.9% (t -1.6) and legacy -1.0% at
   turn 300.
3. A refused move is usually a passing danger; waiting a turn for the best job costs less than
   walking to a worse one. A version worth trying would switch only after the same move has
   been refused for several turns (the group's mission plot could carry the job), but the cost
   it removes is small.

### Fog-busting posts (2026-10-22, reverted)

1. Barbarians and animals appear only on land no civilization sees, at least two plots from any
   unit (`create_barbarian_units`, `create_animals`: `RANDPLOT_NOT_VISIBLE_TO_CIV`,
   `MIN_BARBARIAN_STARTING_DISTANCE`), so they appear just past the ring our borders light, a
   turn or two from our cities; players keep that ring lit with a warrior on a hill. A lone army
   unit with nothing to do (the step before Gather in `military::army`) went to the plot within 5
   turns, out of sight of every enemy, that blocked the most unseen land within 6 plots of our
   cities (weighted by closeness, good ground preferred), and stayed there under a mission AI
   tag the gathering stacks left alone.
2. It lost on every measure (seeds 1-48, 300 turns, against the same binary with it off): cities
   -6.1% (t -3.1), workers -7.7% and improvements -9.0% at turn 100; research -14.7% (t -3.5) at
   turn 200; legacy -2.2%, -7.0% (t -3.4), -8.2% (t -3.0) at turns 100/200/300; cities lost to
   the barbarians 1.75 -> 2.40 a game, civs eliminated 0.33 -> 0.56 (both t 1.7). A probe over
   seeds 1-12 to turn 150 counted what it did. Posts were few (0.6 a civ on average, mostly
   Warriors) and blocked little: new barbarian units appearing 4-6 plots from a civ city went 455
   -> 415 (-9%), beyond 6 plots 508 -> 530, within 3 plots 185 -> 247 (lairs and towns spawn
   there; not traced further). Barbarian units within 3 plots of a civ city, summed over turns,
   rose 5% (16962 -> 17858). Barbarian attacks that destroyed a unit rose 20% (486 -> 585); 111
   posted units were lost. The posts were taken from units that had been holding in a city:
   idle units sent to the nearest city fell from 949 to 174 decisions in seeds 1-4 to turn 120.
   The garrison count does not include those units, but they fight for the city.
3. The premise is weak in this game. A landmass's barbarian count is fixed (its unowned plots /
   50, minus the barbarians already there), so blocking moves spawns, and the barbarians
   walk to cities from wherever they appear. Only the 4-6 plot band (40% of new barbarians,
   about 6 a civ in 150 turns) is within a post's reach. With every civ posting, spawns only
   move between neighbours, so an all-AI A/B shows the cost alone. A one-civ test (the change
   for player 0 only, as `civ_ab.py` does for civilizations) would measure the relative gain
   a player gets by pushing spawns onto neighbours, but those counts bound it to a few
   barbarians a game. The real cost was taking idle units out of cities, which, as the garrison
   entries above found, hold more of the AI's thin city defense than the garrison count shows. A
   retry should post only units a city can spare. The posts must also be a function of the
   saved state: this version made the quick bench's bare loop and session play different games
   (`the_quick_bench_plays_the_same_game_three_ways`; not diagnosed).

### More Naval AI's disband rule (2026-10-22, reverted; brought back the same day)

1. The owner's principle (keep what the empire needs and let research pay, rather than react to
   a raider in sight), in the form More Naval AI uses (C++ `CvPlayerAI::AI_doMilitary` /
   `AI_disbandUnit`): at peace, while costs take more than 60% of the commerce ("funded" below
   40%), disband the military unit of least value -- combat units with at most 1 experience, field
   units outside our borders first, city defenders last -- reading no threat. It replaced
   `finance::disband`'s military part and `empire::disband`'s bankrupt path (scrapping from 10% of
   the commerce, garrisons beyond one per city where no threat was in sight), which made cities
   train defenders the treasury scrapped a few turns later. It did end the churn: military units
   scrapped 61 -> 6 in seeds 1, 2, 4, 6 to turn 200, units trained unchanged (608 -> 611).
2. On the base before merging master's late-October AI work it looked neutral: seeds 1-48 (300
   turns) legacy -0.9% at turn 300; seeds 12001-12096 -1.6% (t -2.0), cities -2.6% (t -3.0); full
   games 1-24 +1.5% / +5.9% at turns 300 / 400, 12101-12148 +4.0% (t 2.2) / +2.5% / +3.4% at
   300 / 400 / 500. On the merged code (war staging, vassals, chopping) it was not: seeds 1-48
   legacy -3.4% at turn 300 (t -2.1), techs -4.8% (t -2.6); full games 1-24 -1.0% / -2.7% / -4.0%
   / -0.9% at 200-500; seeds 13001-13192 -1.0% (t -1.1), techs -1.4%; full games 13201-13296
   0.0% / -1.4% / +1.1% / -1.4%, research -5.7% at turn 200 (t -3.05). Every set kept 4-8% more
   military (t 2.4-5.5), and the units bought nothing: cities lost to the barbarians +18% (t 1.7)
   in one fresh set, -10% (t -0.8) in the other, civ cities taken unchanged.
3. In this game a unit kept at peace is upkeep for nothing: the garrison entries above found the
   same for held defenders, and this finds it for every unit the old rule would have scrapped.
   The reactive build-and-scrap, churn included, is the cheaper policy. A version worth trying
   would attack the churn's cost at the build end (do not train against a raider the garrison
   already holds; production.rs's +1 for a threat in sight), not keep the units. MNAI pairs this
   rule with a cap on unit spending at training time; ours already gates optional units on
   affording them at 60% research, and a 12% spending cap was tried with no gain.
4. **Brought back by the owner's decision** (round 7d, docs/AI.md; switch `KEEP_UNITS`, on by
   default), and its cost worked on at the build end. Measured against the same binary with the
   switch off (development seeds 1-96, 300 turns; t in brackets; fresh seeds in docs/AI.md,
   round 7d). The rule alone, restored as it was: research -3.9% at turn 200 (t -1.9), military
   +4.9% (t 3.7), unit support +12.6% (t 3.0), legacy -1.0% at turn 300. With the kept build
   side (below), in 16 games with telemetry (seeds 1-16, 300 turns): military units disbanded
   859 -> 258, two thirds of them Warriors, in bursts when costs pass 60% of the commerce; the
   player-turns with support above a tenth of the commerce and research below its target 849 ->
   1504. What was tried on the build side:
   - **No defender against a raider the garrison holds** (the +1 a threat in sight and a
     barbarian unit within 3-4 plots add to the quota), the visible threat no more than the
     garrison's defense. In every city and against any threat (seeds 1-48): military -17% at turn
     100 (t -8), cities -6.8% at turn 300 (t -2.8), cities razed 0.38 -> 1.23 a game (t 4.3); the
     free early units are the ones the raiders meet. Only once units cost gold: research +3.0%
     at turn 200, but civ cities captured +31% (t 2.0) and razed +117% (t 2.6); a civ threat in
     sight counted as held. Only against barbarians (no enemy civ unit within 3 plots), seeds
     1-96: research +5.5% at turn 200 (t 2.6), military -4.3%, unit support -11.8%, but cities
     lost to civs 391 -> 472 and civs eliminated 39 -> 51 over 96 games, techs -2.3% at turn
     300. The defenders trained against raiders are also the ones that hold a border city when a
     neighbour attacks (the same finding as the Clan of Embers' garrison term above).
   - Kept: the same only in interior cities (no other civilization's city within 8 plots):
     research +0.7% / -1.7% at turns 200 / 300, military -1.0% / +1.6%, unit support -1.0% /
     +0.9%, legacy -0.9% (t -1.2) / -1.1% (t -0.8), civs eliminated 39 -> 41; it removes the
     extra military the rule kept at turn 200 and most of its research cost, little else (most
     raiders show up at the frontier, where the border cities are).
   - **More Naval AI's cap on unit spending** at training time (peace: 20 + 4/3 of the leader's
     `iBuildUnitProb` + 6 per mil of the commerce, `AI_maxUnitCostPerMil`) on every optional
     unit: research -1.3% at turn 200 instead of -3.9%, but cities -2.5% (t -2.8) and -2.4% (t
     -2.2) at turns 200 / 300 -- it blocked the cheap units that escort settlers and halved the
     peacetime campaign force against barbarian towns (431 -> 218 trained in 16 games); with the
     campaign exempt the cities still fell (-2.0%). Dropped, as the 12% cap was before. Flat caps
     of 8% and 12%, a war-time extra defender only within 10 plots of an enemy city, a worker
     instead of a unit when the fallback cannot afford one, and disbanding from 50% instead of
     60% of the commerce were all within noise (seeds 1-48, legacy -1.1% to -2.6% at turn 300).
   Under every variant the AI took more barbarian towns and lost more cities to the barbarians
   (taken 297 -> 318-338, lost 233 -> 258-279 over 96 games): kept armies take towns they cannot
   hold, the siege operations' known pattern (docs/AI.md, "Measured together").
   On fresh seeds (the kept version against it off): 300 turns, 23001-23192, legacy -0.5% /
   +0.4% and research +0.6% / +1.8% at turns 200 / 300, military +0.4% / +0.2%; full games,
   23201-23296, research +4.1% (t 1.7) and +2.4% at turns 200 and 300, legacy +0.3% to +1.9%
   through turn 400. The cost left is late: research -1.2% at turn 400 and -5.7% at turn 500 (t
   -1.3, the 40 games still running), research slider -7.8% (t -1.8). It follows the wars the kept
   armies start: civs at war at turn 400 +50% (t 2.1), military +6.9% (t 1.9), unit support +8.6%;
   civ cities captured +11% and cities lost to the barbarians +20% over the games, time-limit games
   6 -> 10 of 96, cultural victories 34 -> 31.
   What it implies: the reactive build-and-scrap was cheap partly because the reactive
   defenders were the AI's only standing defense against its neighbours. Keeping units costs
   little once interior cities stop buying defenders against raiders they hold; the lever left
   is a garrison term for rival civilizations (docs/AI.md, "More Naval AI compared", item 2), with
   which the border cities could stop reacting to raiders too. The late cost is the war gate's:
   a kept army passes the power-ratio test more often, and the wars it starts run the slider at
   the war target. Weighing the army's upkeep in the gate, or the peace terms (item 3 of the same
   list), is where to work on it, not the disband threshold (disbanding from 50% of the commerce
   instead of 60% changed nothing at turn 300).

### Peacetime defenders by a rival-threat threshold (2026-10-22, replaced 2026-10-24)

1. Round 7b's `RIVAL_DEFENSE` gave a city one more defender in peacetime where More Naval AI's
   threat index (a rival's closeness x attitude x its power over ours) reached 40, two at 100.
2. Inside the merged round 7 build it measured legacy -3.2% (t -3.8) and research -7.2% (seeds
   26001-26192, 300 turns), and was switched off by default. Measured again on the same seeds once
   `HEAL` and `PRECIOUS` were off, it was neutral: legacy -0.4% (t -0.55), research -0.3%; and
   none of its parts carried a cost alone (the peacetime defenders -0.5%, the war pool +0.4%, the
   sortie check -0.7%, all |t| < 1.1). The earlier cost was an interaction with the other two
   military behaviours, not this rule's.
3. The threshold had no reason in it: it added defenders by how close and unfriendly a
   neighbour was, whatever our army already deterred. It was replaced by deterrence, sized by the
   gate every AI here uses to choose a war (docs/AI.md, "The standing army against rival
   civilizations"); neutral as well, and the rule an expert can explain. Lesson for measuring:
   switches measured inside a build with other new switches on can carry each other's costs;
   re-measure a behaviour alone once its neighbours are settled.

### Healing only when most of the stack is hurt (2026-10-22, replaced)

1. Our field stacks stopped to heal wherever they stood as soon as one unit passed 35% damage,
   committed stacks next to their target included, where they heal at 5-10% a turn beside
   defenders that heal faster. More Naval AI's `CvUnitAI::AI_heal` stops a stack in the field only
   when more than half of it is hurt, and only where healing is good.
2. Applied to every stack it lost units and cities (seeds 1-48, 300 turns): civ cities lost +41%
   (t 2.7), military -6.4% (t -2.1). Our loose stacks are two to four units hunting raiders; one
   badly hurt unit is a large share of such a stack, and it marched on into the next fight.
3. The rule fits More Naval AI's big stacks, not ours. The kept version (`military::heal`, switch
   `HEAL`; docs/AI.md, Field armies step 6) applies "most of the stack" only to a stack committed
   to a siege, keeps the one-unit rule for loose stacks, splits the wounded off in our cities and
   heals only where healing is good (walking into a city or onto our land when it is not).

## Wars: no peace sold before the war is decided (2026-10-21)

Item 5 of the strong-player list. In 24 full games (seeds 1-24) our civilizations declared 325
wars with armies of 23 units against a computed need of 10; 38% took a city, 22% saw no combat
at all, and in seeds 1-8 about 40% of the wars we declared ended in our own "cash out": a
winner's peace for tribute at turn 11, the first turn peace is allowed (traced, seed 2: the army
marched 19 plots for 11 turns, never arrived, and the war was sold for one tribute item).

- **No cash-out before a city or 30 turns.** 1: an expert does not sell a war of conquest
  before its army has fought for its first city. A war we declared could be sold for tribute
  only once it had taken a city from them or lasted 30 turns (losing wars still ended as before).
  2: everyone, full games: wars 448 -> 383, captures 423 -> 423 (a city per war 0.94 -> 1.10),
  every checkpoint flat; one civilization against the rest (114 pairs, seeds 1-6): wins 22.8%
  -> 19.3% (0 / 4 pairs, p 0.125), legacy@300 -23 (t -2.0), share@end -25. 3: the tribute this AI
  takes after ten turns (technologies, gold) is worth more than the extra turns of a war it wins
  38% of the time; the expert's test is the city the operation will take soon against the
  tribute on offer, which needs the operation's own estimate (its phase, the force near the
  target), not a turn count. Kept instead: declaring only once the army stands near the target
  (docs/AI.md, "Diplomacy"), which shortens the march the cash-out cut short.

## World spells: For the Horde at a dozen orcs, Ardor after three great people (2026-10-21)

Item 4. FfH's condition for the Clan of Embers' For the Horde (60 barbarian units of any kind)
looked like it almost never held (1 cast in 10 unforced games), so the expert moment was a
dozen barbarian orcs to turn, with the Clan's own rule (only with a war to fight) kept. 2: with
the Clan forced into every game (seeds 1-24, full games) FfH's condition held in 14 of 24 games
already -- the Clan is at peace with the barbarians, whose units pile up -- and the earlier cast
(21 of 24) cost: wins 54.2% -> 41.7% (0 / 3), share@end -425 (t -2.0), legacy@end -450 (t -2.3).
3: half of a dozen orcs is a few units the Clan pays upkeep for, cast before the barbarians have
grown into the horde the spell is named for; FfH's condition is the expert moment here.

Ardor (Grigori: the great-people count and threshold start over) after the third great person
instead of FfH's fifth: development seeds flat (wins 16.7% -> 20.8%, share@end +21); fresh seeds
9601-9624 share@end -221 (t -1.1), legacy@end -210 (t -1.0), casts 16 -> 21 games. FfH's
condition already held in two games of three, and the spell is worth more the later it comes
(it resets a higher threshold); if anything the expert waits longer, not less.

## Sanctuary and March of the Trees at a losing war (2026-10-22, off by default)

**Since:** the switch and its rule were removed 2026-11-10 (`151be0e8`), so
`FFH_AI_WS_LOSING_WAR_ONLY` does nothing.

1. More Naval AI casts both defensive world spells only when the civilizations at war with it
   have 1.5 times its power (`reqSanctuary`, `reqMarchOfTheTrees`), and the round-5 entry below
   ("World spells at moments of their own") names a losing war as the right trigger: a 30-turn
   lockout (Sanctuary) or a Treant on every forest at the price of the Ancient Forests (March of
   the Trees) are last stands. FfH's own condition is two wars at once, which says nothing about
   who is winning. Kept behind `WS_LOSING_WAR` (`world_spells::losing_war`, `city_in_peril`),
   off by default.
2. Measured with the civilization forced, development seeds 1-24, full games, the switch on
   against the same binary with it off; four versions, each traced where it lost:
   - the power ratio alone: Elohim win 12.5% -> 12.5%, share@end -162 (t -1.69), legacy@end -176
     (t -1.55); Sanctuary in 17 games instead of 14, first seen at turn ~358 instead of ~441;
   - with a city whose threat exceeds its garrison: share@end -127 (t -1.12), legacy@end -196
     (t -1.84), alive -0.1 (t -1.81);
   - with four or more units of a civilization at war at that city: share@end -153 (t -1.74),
     legacy@end -189 (t -1.97);
   - with the capital or two cities so threatened (the last version): Elohim win 16.7% ->
     16.7%, share@end -146 (t -1.42), legacy@end -175 (t -1.42), alive t -1.81; Ljosalfar win
     33.3% -> 29.2% (1 / 2), share@end -34 (t -0.31), legacy@400 +48 (t 1.27).
   Every version moved the one-shot spell and lost it where it mattered. Seed 21: the Luchuirp,
   stronger, sent a raid of three or four units at turn 138-145 and every version cast Sanctuary
   then (the city held without it in the game without the change, its warriors killed the
   raiders); their invasion of turns 210-300 took nine Elohim cities, where FfH's condition had
   cast it (turn 272) and lost two. Seed 7: the last version waited for the second city in peril
   and cast at turn 396, ten turns after FfH's two wars (turn 386), when two cities had already
   fallen; the Elohim were eliminated by turn 500 instead of surviving with 19% of the world.
3. "We are losing" is right, but the moment needs what the invasion will take: a raid on a city
   the garrison holds is not it, and a city that has already fallen is too late. The expert reads
   the size of the force coming against what we can put in its way -- the enemy stacks heading for
   our land against our army there -- which this AI does not estimate yet (the defense gap of
   docs/AI.md, "More Naval AI compared", item 2: threat weighed by rival civilizations). Until it
   does, FfH's two wars, a proxy for "the whole neighbourhood is at us", did better on these
   seeds. The rule and its test stay (`FFH_AI_WS_LOSING_WAR_ONLY=ALL` turns it on).

## Unit choices and an upgrade reserve (2026-10-21)

Item 3 of the strong-player list: the head-to-head games had the original AI fielding 3.9 axemen
and 2.4 swordsmen a civilization at turn 200 against our 0.8 and 0.4, and banking 438 gold
against our 62 (it keeps the gold to upgrade its units). By turn 300 our civilizations had built
12.2 warriors each, 122 of those in turns 200-300 as peacetime army fill (seeds 1-8). Three
behaviours, each behind a per-civilization switch, measured for everyone (seeds 1-48, 300
turns) and as one civilization against opponents without it (`civ_ab.py --civ all`, seeds 1-6,
450 turns, 114 pairs):

- **Upkeep in a unit's price.** 1: FfH units beyond the free ones cost gold every turn (unit
  support was 35-48% of the costs at turn 300), so an expert buys strength per total cost:
  `best_unit` scored strength squared per (build turns + 4 + 40 turns of upkeep as hammers).
  2: warriors 12.2 -> 10.5 a civilization, archers 4.4 -> 3.1, more champions; everyone: flat
  (cities lost to barbarians -0.6 a game, t -2.0); one civilization: wins 23.7% -> 17.5% (2 / 9
  pairs, p 0.065), share@end -70 (t -1.0), the Clan of Embers worst (share@end -676, t -2.2: its
  Warrens copy every unit, so fewer, dearer units lose it copies). 3: the quotas count units
  (defenders a city, attackers an army), so dearer units at the same count put more hammers into
  the army, not fewer units; "fewer, better units" needs quotas in strength, not in heads.
- **Gold kept for upgrades at war** (C++ `AI_goldTarget` counts the cost of upgrading every
  unit): while at war or preparing one, the research slider (never below 30%) saved toward the
  price of upgrading every military unit that had a better unit to become. 2: upgrades 9.5 ->
  10.2 a civilization by turn 300; everyone: flat; one civilization: wins 23.7% -> 19.3% (6 / 11,
  p 0.33), share@end +4, legacy@300 -17 (t -1.4). 3: an upgrade costs 3 gold a hammer plus 20,
  about what hurrying costs; it pays for veterans and emergencies, not as the way to field an
  army, and the research it takes during war preparation is not won back.
- **The peacetime army from the cities that train good units**: a city whose best attacker was
  under 75% (then 90%) of the best any of our cities trains (a Training Yard's axeman against a
  warrior) built no peacetime army units. 2: at 75% it never fired (a warrior is exactly 75% of
  an axeman); at 90% warriors 12.2 -> 10.9 and buildings +0.8 a civilization by turn 300;
  everyone: flat; one civilization: wins 23.7% -> 19.3% (5 / 10, p 0.30), share@300 +33 (t 1.7),
  share@end -7. 3: the warriors persist where no city has the enabling building: tier-2 units
  need a Training Yard or Archery Range in the training city, and `enabler_building` builds one
  in at most half the cities; the lever, if any, is which cities get them (military cities),
  not refusing to train.

## Expansion: the expert opening (2026-10-21)

Reopened under the expert-play rule (docs/AI.md, "Settlers and escorts", had dropped faster
openings in 2026-10 for costing research). Four parts, behind a per-civilization switch so they
could be measured for everyone (seeds 1-48, 300 turns) and as one civilization with them against
opponents without (`civ_ab.py --civ all`, seeds 1-8, 152 paired games):
(a) a threat the garrison holds (a lair guard next door) no longer stops a city building
settlers, the escort deciding when it leaves; (b) one settler in flight per city instead of one
per two; (c) the capital's second defender only once barbarians are within 4 plots; (d) no
buildings while a city grows toward its next settler.

1. **Why it made sense.** The second city came at turn 70 and the third at 105 (seeds 1-8). By
   turn 100 a civilization had spent 29% of its hammers on settlers, 30% on military (3.7
   warriors), 23% on workers and 15% on buildings; its first settler started at a median turn
   45; one capital (seed 1, the Grigori, a goblin fort two plots away) built none by turn 80
   because the lair guard counted as a threat, though four warriors held it.
2. **Why it did not pay.** All four, everyone: cities +0.6 at turn 150 (t 6.7), then -0.2 at
   300; techs -3.6 at 300 (t -4.5), research -16%, legacy -110 (t -3.3); cities lost to the
   barbarians +1.9 a game (t 3.2), barbarian cities +0.9. One civilization with them: wins 15.8%
   -> 16.4%, share@300 -52 (t -0.7), legacy@300 -74 (t -1.6) -- no competitive gain either. Part
   by part (everyone): (a) carries nearly all of it (cities lost to barbarians +1.8, t 3.0;
   improvements -1.9 at 150, t -4.8; techs -2.4 at 300, t -3.5): the cities a held threat let
   the city found were the ones next to lairs, and the settlers took the hammers the workers had
   had. (b), (c) and (d) did not bring cities sooner (cities at turn 100 +0.00, at 150 +0.19)
   and together cost techs for everyone (-1.8 at 300, t -2.7) while one civilization with them
   gained noise (wins 15.8% -> 17.8%, 16 / 13 pairs, share@300 +54, t 0.9). Where the faster
   opening's cities went: at turn 150 commerce +0.4 for +0.6 cities, while maintenance rose 1.6
   gold (t 5.4) and the research slider fell 7.6 points -- a size-1 FfH city costs more than it
   gives for dozens of turns.
3. **What it implies.** The pace is bounded by what a settler costs (220 food and hammers at Normal
   speed, its 120 plus the new-city production value, at 6-9 a turn from a size-3 capital) and by
   FfH's early maintenance, not by the production ladder: freeing slots and hammers does not bring
   settlers sooner, and settling past a lair loses the city. The original AI expands slower still
   (4.4 cities at turn 200 against our 5.3, head-to-head games) and is richer (research 78 against
   46, markets in 68% of its cities). The expert levers left are development, not pace: more
   commerce per new city (cottages, river and coastal sites, markets) and clearing a lair that
   blocks expansion (the lair guard on a fort beats warriors; it takes axemen or archers -- item 3,
   unit choices). A balance note: the rules start barbarian cities once civilizations average two
   cities and size them by the number of civ cities (`createBarbarianCities`), so any faster opening
   brings them sooner.

## Workers and citizens (2026-10-21)

The kept version (docs/AI.md, "Citizens" and "Chops") came out of six variants measured on
seeds 1-24 (300 turns) and validated on 401-472; the governor change was in all of them.

- **Every clearing counted** (workers v1-v3, v5): a farm or mine on a forest or jungle valued
  with the feature's lost yields on a worked plot and the hammers of the clearing (half again to
  a city rushing a settler, a worker or a world wonder, 20 turns' worth otherwise), the kept
  features (Ancient Forest, happy and healthy features, a city's last three forests) refusing
  the improvement as well as the chop, and in v1-v2 chops for any city. 1: the C++ AI and an
  expert both weigh what a forest gives against what replaces it; our workers ignored both the
  hammers and the loss. 2: research at turn 300 -15 to -18 (t -1.9 to -2.5), techs -1.4 to
  -1.8, population flat; workers alone (v1 without the governor change) population -3.5,
  research -11. The forests kept around cities blocked mines and farms on the plots the cities
  worked, and chops for buildings took worker turns from farms. 3: for this AI an improvement's
  yield gain matters more than the feature it replaces; chops pay only when they bring a city
  sooner. The kept v6 (chops only for settlers, workers, world wonders; improvements valued as
  before) measured +10 research on seeds 1-24 but flat on 72 fresh seeds: the spread between
  variants (research -18 to +10) is about what choosing among six variants on 24 seeds
  produces. Separating effects this small takes 48+ development seeds.

## Unique units (2026-10-20)

The kept version is in docs/AI.md, "Unique units". It is kept under the owner's rule that
civilizations use their unique mechanics (CLAUDE.md, "AI changes"), so what its measurement showed
is a cost to improve, not a gate. Back with it from
round 5 (below): the Amurite casters (now `civs::unique_casters`, also for the Svartalfar,
Doviello and Clan of Embers), the Illians' rituals, the Calabim vampire rules, the Grigori
Medics, the Infernal Manes beyond a garrison quota (point 3 of their entry), and the
building-gated units of the Khazad, Luchuirp and Lanun, now generic (`production::unit_building`).
Their entries stay as the record of what they cost then.

### An enabling building by strength squared per hammer (`48a0bf9`, reverted by `d9bee1e`)

1. With the Sculptor's Studio visible, the Luchuirp reached Construction (Wood Golems, 6) before
   Archery and built Studios from turn 150 (2.6 by turn 200 against 0.4). The Archery Range then
   looked only 14% better than the golems for their Dwarven Slingers (5 with a first strike, +25%
   in cities), under the 33% bar, so golems at 90 hammers held their cities (turn 300: 15 golems
   and 8.5 slingers, against 2.7 and 20) and research at turn 300 fell 211 -> 179. Weighed as
   `best_unit` weighs a choice, strength squared per hammer, the slinger is worth twice the golem.
2. Re-measured on five civilizations (Khazad, Kuriotates, Luchuirp, Malakim, Sidar; seeds
   8701-8720): squared strength per hammer overrates cheap units -- a Warrior (3, 25 hammers)
   outscores an Axeman (4, 60) -- so Training Yards were no longer built (turn 300: Khazad
   3.3 -> 0.9, Malakim 3.5 -> 1.5, Sidar 1.3 -> 0.3) and Warriors piled up (+3 to +6 a game in
   all five).
3. A building that opens a unit has to compare it with the city's best the way the role uses
   them, linearly: a third stronger, or a third stronger per hammer. The Archery Range then comes
   where golems hold a city (72% better per hammer) and the Training Yard where Warriors do (33%
   stronger). That is the kept rule; the Luchuirp's remaining cost is their army's, not their
   garrison's (docs/AI.md, "Unique units").

### Workers cast into Beastmen fight, without a gate (replaced the same day)

1. The Doviello's Worker -> Beastman (`SPELL_UPGRADE_DOVIELLO_WARRIOR`, cast by the rules' AI
   gate at war while they have as many workers as cities) keeps the worker's AI on the Beastman
   (`CvUnit::convert`). In 190 census games 558 Beastmen came from workers; they built nothing,
   sat in our cities, and production counted them as workers and trained none (Battlemasters, the
   same units cast on, spent 28% of their turns on the worker AI).
2. Giving them their own default AI (attack) let production train workers at war, and the cast
   took the new workers too: conversions 63 -> 79 and workers trained 80 -> 104 on the ten census
   seeds. With the other fixes (seeds 9201-9220) the Doviello survived less often: alive 0.7 ->
   0.5 (t -2.52), share@end -113 (t -0.62). The idle "workers" had been extra defenders in our
   cities.
3. Cast only on workers beyond production's own target (`production::worker_target`), so the
   cast never takes a worker production would replace. Against the same build without the fix and
   the gate (seeds 9201-9240): share@end -17 (t -0.20), alive flat, and from turn 300 1.3 more
   workers (t 2.9), improvements +4-10%, research +8-13%.

### Donal's Recruit in a city half as good as our best (replaced the same day)

1. Recruit is once, and a bigger city gives more units (population / 3 + 1).
2. Donal marches with the army: 5 of 9 Donals on the census seeds left their city and never
   recruited. And at two units a city, 3 of 9 still did not: a unit trained at the end of our
   turn first moves on the next, before the end-of-turn cast.
3. Recruit in the first city of ours giving two or more, at the start of our turn
   (`civs::bannor`): every Donal recruited (9 of 9).

## Spellcasting (2026-10-19, `magic.rs`)

The kept version is in docs/AI.md, "Spellcasting". Development measured each civilization forced
into slot 0, its spellcasting on against the same binary with `FFH_AI_MAGIC_OFF` for it (every
other civilization casting by `magic.rs`), seeds 1-20, full games (6 civs, standard map). These
variants failed there (the last one on a first fresh set, 8101-8120, spent by it) and were
changed before the final validation; the way each failed was found by replaying the seeds where
the two sides first split (`ffh autoplay --turns N` checksums bisect the turn, `FFH_AI_TRACE` and
`FFH_AI_TRACE_CAST` show the casts).

- **Summons at the end of the turn attacking where they take most hit points.** 1: a temporary
  summon dies at the start of our next turn anyway, so a hit point it takes from an enemy looked
  free whatever the odds; FfH's AI attacks with it only at 5% or better (`AI_summonAttackMove`),
  taking the best odds. 2: the Balseraphs' Loki casts Create Puppet every turn (FfH's weight
  1000) on his way to Disrupt a city; in seed 9 a barbarian Spectre shadowed him and his puppet
  attacked it every turn at hopeless odds, the Spectre then attacked the stack, Loki defended and
  lost 75 hit points, and hurt he was no longer sent to Disrupt (`civs/balseraphs.rs` gives up
  over 20 damage): no city taken by turn 110 instead of 2. Balseraphs win 45% -> 30% (3 / 6),
  share@end -456 (t -1.14), captures down from turn 200 (2.0 -> 1.6, t -2.3). With FfH's 5% floor
  but the target still chosen by hit points they still lost (45% -> 20%, 0 / 5; share@300 -208,
  t -2.13): fewer puppets alive at every checkpoint (turn 200 1.2 -> 0.9, t -2.3), and seed 8 split
  from the game without the change at turn 165 on a puppet's target alone. 3: a summon also
  defends what it stands with, and Loki's puppets are worth more as FfH plays them (the round-5
  entry on Create Puppet below says the same); summons attack as FfH's do
  (`casting::summons_attack`), and seed 8 is then the same game until turn 172.
- **Training casters for their spells** (two variants). 1: with spells cast where they help, a
  caster's worth could be read from them: one caster for every five field units when an adept
  could cast something worth taking to a fight with our mana, and the Mage Guild in our most
  productive safe city while no city could train one. The first variant also counted the second
  sphere promotions' spells (Fireball) at 3/4 for Arcane leaders (1/2 otherwise) once mages were
  within reach, and one more caster at war. 2: First variant: the Amurites' palace mana (Fire,
  Body, Metamagic) gives adepts Haste and Floating Eye (Blaze is not for the AI); their guild and
  one or two adepts came around turn 250 (casters at turn 300 0.1 -> 1.1) and cast nothing -- no
  Amurite cast in 100 turns of seed 9, where a one-city empire at war built the guild and an adept
  (the war's extra caster) and died at turn 338. Share@300 -16 (t -1.85), land at turn 350 -10 (t
  -2.1), research -22 (t -2.0), share@end -188 (t -1.56). Second variant, an adept's own spells
  only and no war bonus: only the Enchantment civilizations trained casters (Grigori, Illians,
  Luchuirp, Sidar: Enchanted Blade); 1.4 casters at turn 300 cost the Luchuirp a fifth of their
  research (t -1.7) and the Grigori a tenth by turn 350, the Illians and the Sidar had more army
  later, and against the same spellcasting without caster production (a scratch switch) the four
  lost wins: 17.5% -> 10.0% (3 / 9), share@300 -10 (t -1.5), share@end -4 (t -0.04). 3: a caster
  is hammers and upkeep paid around turn 250 for blessings and curses that pay only in the fights
  that follow, and this AI's late, small wars do not repay them (the third such result, after the
  Amurites and the Sheaim in round 5). Not kept: `magic.rs` trains no casters. Before trying
  again: magic earlier (research toward Knowledge of the Ether), or casters for a lasting summon
  (Raise Skeleton: an army unit a turn).
- **Skipping units that another unit's spell has just killed.** 1: a unit in delayed death
  should not act. 2: FfH's end-of-turn loop (`CvGame::updateMoves`) skips a unit only after its
  own cast killed it, so the second wolf a Form Wolf Pack consumes still casts Form Wolf Pack in
  its turn, forming a further pack from wolves already spent. Skipping it cost the Doviello packs
  (seed 13 split at turn 166 on that alone; share@end -250, t -1.83). 3: that is a C++ quirk of the
  AI loop, which `casting::end_turn` keeps for both paths (marked there); whether the AI should
  keep the extra packs is a separate decision, not part of the spellcasting change.
- **Casting nothing when nothing is worth casting.** 1: a cast that does nothing (Haste on a quiet
  turn, Dance of Blades where no unit can take it) is not worth a unit's turn, so the end of the
  turn cast only what had a value. 2: a cast is never quite a no-op -- it rolls for a miscast when
  the unit or spell has a chance of one, ends the promotions casting removes -- so every skipped
  cast split the game from FfH's: the Balseraphs' games split on a puppet's Dance of Blades on
  nobody (seed 10 at turn 85, seed 8114 at turn 193), and on fresh seeds 8101-8120 the first six
  civilizations went 1 / 7 in wins, share@end -85 (t -1.76), the Balseraphs -332 (t -2.29), most
  of it play that had nothing to do with spells after such splits. 3: when nothing is worth
  casting, the unit casts what FfH would: free, and the same game where the values see no
  difference (seed 8114 then plays the same through turn 300), so what a measurement shows is the
  change's own.

The kept version passed on fresh seeds 8201-8220: win 17.7% -> 18.5% (11 / 8), share@end +36
(t 1.39) (docs/AI.md, "Spellcasting").

## Round 5 (2026-10-18): civilization mechanics

Numbers are full games (6 civs, standard map, to a decision or turn 690); "dev" is seeds 1-40
against base `2d95e9c`, "fresh" is seeds 5001-5064 at `d4ff7e3`, the civilization's logic on
against off; wins as "seeds won by one side only (with / without)"; share is score v2 in basis
points (fair 1667); t is the paired t over seeds.

### Casters through a Mage Guild (Amurites `5c6fdbe`, Sheaim `4f00cf1`)

The most productive safe city built a Mage Guild once Knowledge of the Ether was known and
trained casters (Amurites up to (cities + 2) / 2; Sheaim at war, one per two cities, Death
promotions first). Amurites: dev 5.0% -> 7.5% (2 / 1), share@end +108 (t 1.06); fresh 4.7% ->
1.6% (0 / 2), share@end -25. Sheaim: dev 2.5% -> 2.5% (1 / 1), share@end +95 (t 0.79); fresh
0.0% -> 1.6% (1 / 0), share@400 -144 (t -2.17), share@end -88.

1. Both civilizations are built around casters (Arcane and Summoner leaders, palace mana), and
   the base AI had none: adepts need a Mage Guild in the training city, and no AI builds one
   (no yields, `iAIWeight` 0, value 0).
2. The guilds and casters came (Amurites 1.4 guilds and ~1.4 casters a game from turn 300;
   Sheaim 2.0 guilds, 1.3-1.6 casters from turn 400) and cast a lot -- 277 to 1185 casts a game
   in six traced fresh games -- but almost only buffs, from the ported `AI_BuffCast` at the end of
   every turn: Amurite Wizards and Adepts cast Haste and Regeneration (over 95% of their casts; in
   three games no caster cast a single Fireball), Sheaim mages Dance of Blades (65-75%), with
   Fireball 10-60, Summon Spectre 23-28 and Raise Skeleton 2-9 times a game. The Amurite casters
   summoned nothing (summons 0.0-0.1 alive at any checkpoint). The cost was real: at turn 400
   the Amurites had military strength -29 (t -2.1) and research -25 (t -2.1), 6.5 fewer
   buildings by turn 500 (the guild and caster hammers came out of Forges, Alchemy Labs,
   Courthouses, Moneychangers); the Sheaim military -25 (t -2.1), 0.9 fewer cities (t -2.4), and
   by turn 500 they had taken 1.8 -> 1.0 cities (t -2.8).
3. Casters are not worth their cost to this AI until it casts combat spells in combat. The port
   omits FfH's casting before a stack attacks (`AI_DirectDamageCast` and `AI_SummonCast` before
   `groupAttack`, docs/PORTING.md), so damage spells and summons happen only at the end of the
   turn when an enemy happens to be in range, and the buff cast fills every other caster turn.
   The correct version is generic, not per civilization: casters march with the strike stack and
   cast damage and summons right before it attacks, promotions chosen for that (Fire for
   Fireball, Death for Raise Skeleton), and only then does a Mage Guild have a value (the casters
   it enables), for every civilization. Not a balance verdict: FfH's casters are strong in human
   hands. (That generic version is "Spellcasting" above.)

### Warcry held for the strike (Hippus, `ebb1427`)

Warcry (every unit +1 strength, +1 move and Blitz, about 20 turns) was held until the war
operation stepped next to its target or struck, a city was in peril, or 20 turns of war. Dev
15.0% -> 22.5% (4 / 1), share@300 +91 (t 2.10); fresh 14.1% -> 10.9% (1 / 3), share@300 -1,
share@end -6.

1. The generic cast came the turn war was declared, and the diagnosis assumed the war operation
   spends about half its turns gathering, so the buff would be gone before the strike.
2. The assumption was wrong for this AI: it declares war after 30-40 turns of preparation and
   strikes within about 3 turns (seed 5003: declared at turn 217, strikes at 220 and 226), well
   inside Warcry's ~20 turns, so the cast at the declaration already covers the strike. In two of
   four traced seeds both versions cast on the same turn; where they differed (seed 5001) the
   generic cast fell on a war fought with 3 units that ended in peace after 11 turns, and the held
   cast, at turn 306, changed nothing either. Over 64 games captures, losses and military strength
   are the same at every checkpoint.
3. The cast turn is not where the Hippus' wars are decided. The one waste the traces show is the
   default casting at any war, even one with no army; with the timing now in the AI
   (`world_spells.rs`), "at war with an army ready to strike" is the natural default to measure.
   Warcry's Blitz goes unused by `campaign::strike` (it drops units once they have attacked), but
   letting Blitz units attack again was flat in development, so the buff is small for this AI's
   stacks.

### Ritual projects (Illians, `76c1ffd`)

The most productive city built The White Hand (Philosophy, 400 hammers: three Priests of Winter)
and Stir from Slumber (Drifa) as soon as it could. Dev 12.5% -> 17.5% (2 / 0), share@end +269
(t 1.90); fresh 15.6% -> 14.1% (2 / 3), share@end -40 (t -0.56).

1. The generic AI reaches projects only when no building has value left, so The White Hand came
   very late or never (0.0 a game), and Stir from Slumber is excluded.
2. It was built more often (0.1 -> 0.6 a game) but late, because Philosophy is late: in traced
   fresh games the project finished at turns 325-372, and the three priests then spent the game
   summoning Ice Elementals (8-38 summons a game) and nothing else. Stir from Slumber was never
   built (it needs Divine Essence and an eliminated player). No snapshot measure moved (military,
   cities, captures, research flat at every checkpoint): the gain on seeds 1-40 was noise.
3. By turn 325 three strength-5 priests and their elementals are worth less than 400 hammers of
   the empire's best city. For this AI The White Hand is weak for its price (a balance note: it
   is priced for an earlier game than the one in which the AI reaches Philosophy); it would only
   matter with earlier Philosophy or with the priests casting in strikes (see casters).

### First Governor's Manor and Vampire (Calabim, 2026-12-20)

The 64 standard-price Marches games at `f55ac8e5` had 35 Calabim starts. Only
17 fielded a Vampire. In the separate price experiment that kept the first
400 points and 12% of the rest, with Future Tech at full price, 33 of 35
learned Feudalism but only 20 had a Manor. The generic facility comparison
missed the Vampire's value to an army of Moroi.

With Feudalism retired, the Calabim pursue Bronze Working and Code of Laws.
Direct cities and governors consider one first Manor, in the eligible city
with the shortest build time. A safe city prioritizes an affordable Vampire
while none is present or on order. A Moroi upgrade meets the same need.

Replaying the 35 Calabim maps with the original prices, Quick speed, Noble,
low seas, temperate climate and the same starting leaders gave 30 first
Manors and 30 first Vampires. The median gap was seven turns. All 17 previous
Vampire users still fielded one, a median 72 turns earlier in those pairs.
The number fielding a Vampire at least 20 turns before game end rose from 12
to 28. These are first sightings at turn boundaries, including upgrades.
This measures the combined rules and AI change. It does not isolate either
effect or establish that a human Vampire rush is balanced.

### Vampires, Feast, Gift Vampirism, River of Blood held (Calabim, `efb8d23`)

Vampires were set back from `UNITAI_FEASTING` to `UNITAI_ATTACK`; Feast was cast in a city above
its happy cap by units below 30 XP; Gift Vampirism valued by the Vampire promotion; River of Blood
held until a civ war or until our cities had room for its two citizens each. Dev 7.7% -> 7.7%
(2 / 2), share@end +109 (t 0.59); fresh 10.9% -> 4.7% (2 / 6), share@end -77 (t -0.61).

1. The rules put every Vampire on `UNITAI_FEASTING` (from C++ `AI_feastingmove`), which no part
   of this AI accepts, so vampires sat out of every stack; Feast (FfH's value -50) and Gift
   Vampirism (value 0) were never cast.
2. The mechanics barely fire: vampires come late and only through Moroi upgrades (traced: from
   turns 280-370, 61 gold each), Feast was cast 1-14 times a game and Gift Vampirism 2-4, and the
   vampires, once in stacks, spent their casts on Haste and Regeneration like the casters above.
   River of Blood's hold released early (turns 147-175 in traced games). No snapshot measure moved
   (research slightly up, everything else flat); the fresh 2 / 6 is noise around zero.
3. The Calabim's vampire play is gated behind Feudalism, Governor's Manors and Moroi upgrades,
   which this AI reaches late, and then needs the generic caster/strike play. The stance fix is a
   correctness fix with nothing to show while vampires are rare; it is worth re-measuring with the
   caster work, not alone.

### Manes added to cities (Infernals)

Manes in one of our cities with another defender there cast Add to City (+1 population); lone
Manes walked to the nearest city. Dev: 6 games where the Infernals appear, population 29.5 ->
64.5, share 1056 -> 1557 (t 2.21). Fresh: the 60 games of seeds 5001-5064 (all forced
civilizations) where they appear, replayed with the Infernal logic off: population +5.0 (t 2.23),
units -6.2 (t -2.77), alive 0.8 -> 0.7 (t -1.66), share -29 (t -0.68), legacy score -66; the
Infernal team won no game on either side.

1. Fallow: Infernal cities produce no food and never grow; Manes are their only growth, and FfH's
   spell value (-250) never casts Add to City.
2. The Manes did become population, but they were most of the Infernals' army: the rule kept one
   defender per city and converted the rest, and the Infernals, arriving at turns 300-350 into a
   world at war, had a third fewer units and survived less often.
3. Growth must not cost the Infernals their defense: convert only the Manes beyond a garrison
   quota (the generic defense requirement) or at peace. Six games could not show this; the
   protocol above now asks for a fresh check over at least tens of games where the mechanic
   fires.

### World spells at moments of their own (round 5, `0e4945b` on `scratch/ws-timing`)

After the world spells' AI-only gates moved into the AI (`world_spells.rs`), five spells got a
moment of their own instead of FfH's condition; each was measured with its civilization forced,
against the same binary with FfH's condition (`FFH_AI_WS_DEFAULT=SPELL_X`), development seeds 1-40
and fresh seeds 6001-6064. Stasis as soon as the Illians have a city won big (fresh win 4.7% ->
23.4%, 13 / 1) and is held for a balance decision: it freezes every rival's opening, a human's
included (docs/AI.md). Not kept:

- **Raging Seas** (Lanun: 75 damage to every non-Lanun unit on a plot next to water, a quarter
  of the other civilizations' coastal improvements destroyed) at a strike on a coastal city or a
  coastal city of ours in peril in a civ war. Dev 37.5% -> 25.0% (0 / 5), share@end +42; fresh
  28.1% -> 25.0% (2 / 4), share@end +44 (t 0.55). 1: FfH's condition (at war with a fleet worth
  10+) held in 6-7 of 40-64 games, around turn 580, and 75 damage to every coastal defender looked
  decisive. 2: cast in 25 / 44 games instead, around turn 370-390, mostly on "a coastal city in
  peril" during the Lanun's own winning offensives (traced: turns 322-359, cities falling to them
  around the cast). The Lanun ended slightly richer (commerce +47 and research +36 at turn 600,
  captures and losses unchanged), but the damage is world-wide and reshuffles who else rises
  (share at turn 450, own minus default: Clan -565 in seed 30, Ljosalfar -911 in seed 6023). In
  the three traced lost games another civilization won instead: a rival's supremacy at turn 526,
  ten turns before the Lanun's cultural victory without the cast (seed 14, where the Lanun were
  weaker after it: share at turn 500 2026 against 2219); a time victory for the team that got the
  Mercurians (seed 30, where the Lanun were stronger and held 36% of the world); a Lanun without
  the cultural goal at the end and stronger in share (seed 6023). 3: the
  win-rate loss (2 / 9 over both sets, p about 0.07) is not explained by one mechanism; what is
  clear is that a defensive trigger spends the spell on fights already being won, and that a spell
  that hits everyone but us mostly changes which rival rises. If tried again: only the strike
  trigger, gated on a strike the odds say fails without it.
- **Sanctuary** (Elohim: no foreign unit may enter our land for 30 turns, those inside thrown
  out) at a city in peril in a civ war. Dev 10.3% -> 10.3% (2 / 2), share@end +198 (t 1.51);
  fresh 7.8% -> 6.2% (0 / 1), share@end +8 (t 0.10). 1: FfH's condition (two wars at once) opened
  in few games and late (cast in 27 of 64, around turn 420). 2: cast in 47 of 64 around turn 323;
  cities lost, captures and every checkpoint measure unchanged (lost cities at turn 600 2.9 ->
  2.8): "a city in peril" (the visible threat exceeds the garrison) is a weak signal, and the
  30-turn lockout delays an attacker the Elohim would have held anyway. The development gain did
  not repeat. 3: a lockout only matters against an invasion that would take cities; the trigger
  has to be that (several cities threatened, or a losing war), and even then the measured value
  of delaying a war is small for this AI.
- **March of the Trees** (Ljosalfar: a Treant for 5 turns on every forest of ours, the forests
  turned to New Forest) at a city in peril with 6+ of our forests within 2. Dev 32.5% -> 30.0% (2 /
  3), share@end -158 (t -1.33); fresh 37.5% -> 28.1% (2 / 8), share@end -60. 1: FfH's condition
  (two wars) cast it in 19 of 64 games, late (turn ~420), and Treants on every forest plot looked
  like a decisive defense. 2: it fired at the start of the Ljosalfar's own offensives (traced:
  turns 235, 331, 386, each a few turns after their declaration, while their stacks were taking
  cities), so the Treants defended against little; and the price is permanent: every Ancient
  Forest becomes a New Forest, losing its +1 food for good (Ancient Forests never regrow) and half
  its health. After the cast the elves fell behind: military -34 at turn 500 (t -2.7), units -3.7
  (t -2.0), population -12 and production -14 at turn 600 (population t -2.3), one more city lost
  (t 1.9). 3: the spell trades the elves' forest economy for five turns of Treants; it is a last
  stand, and FfH's two-wars condition approximates "only in desperation". If cast at all: when
  cities would fall (several in peril, or the capital), never on an offensive.
- **Worldbreak** (Sheaim: every unit in a foreign city takes the Armageddon counter as damage,
  cities may burn) at a strike with a counter of 20+. Dev 5.0% -> 5.0% (0 / 0), share@end +23;
  fresh 3.1% -> 1.6% (0 / 1), share@end -58 (t -1.45); 49 of 64 fresh games unchanged. 1: FfH's
  condition (counter 50) was never met (0 casts). 2: the counter reaches 20 late (casts around
  turn 457-475, in 8 / 15 games), so the damage was 20-40 on defenders the Sheaim, the weakest
  civilization here (2-5% wins), mostly could not exploit; no checkpoint measure moved
  significantly. 3: Worldbreak's value grows with the counter, which this AI rarely raises; the
  Sheaim's problem is elsewhere (their economy and army), and the spell is not the lever.

### Tried in development, not kept (round 5)

Each failed already on seeds 1-40 (most also on a second development set); the numbers and more
detail are in docs/AI.md, "Civilization-specific".

- **Holding a world spell with a lasting effect** -- Stasis (Illians), Religious Fervor
  (Malakim), Wild Hunt (Doviello), never casting Veil of Night (Svartalfar), and on fresh seeds
  Warcry and River of Blood above. 1: each was cast the first turn its gate allowed, often at
  peace, and a "better moment" looked obvious. 2: the held casts came later and the games show
  the cost of the wait, not a better effect: Stasis held lost share up to turn 400 (share@200
  -48), Fervor held 0 / 3, Veil never cast 0 / 4 (the army's ability to capture was worth less
  than the veil), Wild Hunt held with its wolves made army units 0 / 3. 3: a world
  spell cast at its gate keeps its effect for the rest of the game, and early effects compound;
  with the timing now in the AI (`world_spells.rs`), a better time has to be measured as
  "earlier or as early", and a hold only pays for a short effect tied to a battle (none
  confirmed yet).
- **Siege Workshop and Stable for the Khazad** (Trebuchets, Dwarven Cannons, Hornguard).
  1: these units need `PrereqBuilding` buildings the generic production never builds. 2: the
  engines were built (2.5 and 1.4 a game) but changed no war (win 28.2% -> 23.1%, 1 / 3); no
  Hornguard ever, because research never values Warhorses (`research::unit_available` skips
  `PrereqBuilding` units). 3: generic gap -- `PrereqBuilding` units are invisible to production
  and research; a per-civ building rule cannot fix research, and the siege engines' value depends
  on how strikes use collateral damage.
- **Sculptor's Studio for the Luchuirp** (Wood Golem, Gargoyle). 1: same `PrereqBuilding` gap.
  2: with both golems, Wood Golems replaced the Dwarven Slingers as defenders (no promotions,
  slow healing) and the Studios cost markets (share@300 -91, t -1.28); Gargoyle only, share@end
  -86. 3: golems are worse city defenders than promoted slingers for this AI; the Studio is worth
  it only for units the defense logic values correctly (healing and promotions counted).
- **Siege Workshop for the Lanun's War Tortoise**: 0.3 Tortoises a game, no effect (same gap;
  too few Tortoises to show anything, not traced).
- **Lanun coves only by boats without orders**: seeds 1-40 share@300 +34 (t 1.39), seeds 41-80
  -58 (t -1.75): the two development sets disagree, so the effect is zero and the rule is noise.
- **More Ljosalfar workers** (elves build ~twice as slowly on forest). 2: improvements +3.2 at
  turn 200 but fewer cities (legacy@200 -37.5, t -2.46: the workers' hammers came from settlers);
  only once no site is left: share@300 -46. 3: for this AI, cities beat improvements early; if
  the shortfall is worth fixing, the lever to try is which plots get improved first, not the
  worker count (untested).
- **Grigori Medics at war**: 0.9 a game, no effect (too few to matter; not traced). Not tried:
  keeping the Adventurers (the Grigori's first great people) as casters; they become ordinary
  army units upgraded by the generic code. **Since:** 2026-12-23, governed cities build the
  Infirmary too ("The Grigori's Infirmary under governors").
- **Malakim Citadel of Light** valued at 250 in frontier cities at war: every game
  byte-identical to the base -- the Malakim AI never researches Sorcery, so it is never
  buildable (the research plan's gap, not the building's).
- **Elohim Sanctuary held for an invasion**: the AI-only gate (two wars) opened in 4 of 40
  games; nothing to measure. With the gate now in the AI, Sanctuary needs a timing of its own
  (task: world-spell timing).
- **Bannor Crusade only in won wars**: taken in 7 instead of 15 games, no effect -- Crusade comes
  late (Fanaticism, turn 280-390) and costs 2 turns of anarchy, so its timing is not a lever.
- **Doviello**: a gold reserve for the upgrade spells (fewer Sons of Asena: worse -- spending the
  treasury on the only upgrade path is right); a Siege Workshop and Stables for the War Machine
  and Bison Riders never fired (research never got there in time). Not measured on fresh seeds:
  no Worker -> Beastman conversion at war (share@end +108, t 0.96, legacy@end t 2.08, win flat),
  the best untested candidate here.
- **Kuriotates variants**: no settlements at all (share@300 -183, t -1.9: the land matters);
  placement without the garrisons (share@300 +81 and +72 on two development sets, but share@end
  -4 and +16); an extra defender in every full city (share@end -318, t -2.0: unit support). The
  kept version is placement, garrisons and rebuild together.
- **Balseraphs: Create Puppet valued as a plain summon** instead of its `iAIWeight` 1000:
  share@200 -124 (t -1.66) -- the suicide puppets that FfH's weight produces are worth more than
  their summon value says.
- **Sheaim Planar Gate valued by its creatures**: built 0.1 a game, no effect (rarely eligible).
- **Hippus Blitz units attacking again in a strike**: flat (see Warcry).
