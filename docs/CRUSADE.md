# Crusades and allied loans

A crusade turns a call to war into committed force. Civs lend units to a temporary AI player,
the *Host*, whose only goal is that war, so nobody can declare war and then sit. An *allied loan*
is a small, time-limited crusade made by agreement. This is the implementation of the design
spec "Crusade Mechanic: Design Spec" (2026-11-01); this file records what was built, the choices
made where the spec left questions open, and the self-play measures.

Not FFH2: a rules layer of this game, in every game (the AI-only ones too) since 2026-11-05, the
owner's decision. Before, it was a ruleset flag, off by default (`CrusadeRules::enabled`, the
new-game screen's *Crusades* box, `ffh --crusades`), removed in save format 16.

## Setup and tools

- Rules: `SetupOptions::crusade` (`CrusadeRules`, the parameters): `GameSetup::crusade`, saved
  with the game. No player slots are reserved: a Host takes a freed Host slot or a new one
  (`Game::add_player_slot`, docs/ARCHITECTURE.md, "Players added mid-game").
- `ffh autoplay|stats|bench --crusade-call T1,T2` calls a council crusade
  against the leading civ at those turns (the measure harness: AI councils rarely pass war
  resolutions by themselves), `--free-rider P` makes player P pledge the minimum.
- `crates/ffh-cli/scripts/crusade_metrics.py`: the self-play measures over seeds.

## Code map

| Where | What |
|---|---|
| `ffh-core/src/crusade/mod.rs` | state (`Crusade`, `Lender`, `Call`, `LentRecord` on `Unit::lent`, reports), `CrusadeRules`, strength and city value |
| `crusade/host.rs` | Host slots: activation, its wars, passage, healing, freeing |
| `crusade/call.rs` | calls, obligations, pledges, standing at the deadline; council resolutions |
| `crusade/lend.rs` | lending, credit, and the rules hooks (combat, death, convert, captured cities, hero escape) |
| `crusade/dissolve.rs` | the crusade turn, dissolution, the draft, the return of units |
| `crusade/loan.rs` | allied loans |
| `ffh-ai/src/crusade.rs` | the Host's state machine; pledges, delivery, draft picks, loans |
| `ffh-core/tests/crusade.rs` | the spec's scenario tests (rules) and the loan tests |
| `ffh-ai/tests/crusade.rs` | AI lenders + the Host taking a city; the Host-competence report (ignored) |

Rules hooks elsewhere (each marked "Not in C++" and doing nothing without a crusade):
`unit_kill` (credit a death; a lent hero escapes home), `unit_convert` (a Host unit's record
moves to what it becomes), `unit_update_combat` (fought, kill credit), `player_acquire_city`
(victim's cities back), `CvGame::doTurn` (`crusade_do_turn` after the votes), `processVote`
(force war), `isValidVoteSelection` (no resolution names a Host), `team_can_declare_war` /
`team_declare_war` / `team_make_peace` (Host wars), `player_can_contact` (no diplomacy),
`player_can_trade_item` (no separate peace), `calculatePreInflatedCosts` (no costs), `doTurn`
(no research), `doEvents` (none), `verifyAlive` (the crusade decides), heal rate (friendly land),
`AI_conquerCity` (Host keeps cities), world scores and `countCivPlayersAlive` (Hosts are not
civilizations).

## The rules as built

**The Host.** A crusade's Host takes a Host slot (`PlayerSetup::host`) an earlier crusade freed,
else a new one (`crusade_host_slot`, `Game::add_player_slot`: after the barbarian's id, moving
before it in a turn). A Host is brought alive like FfH's mid-game players (`addPlayer`: team and
player reset, which also clears the other players' and teams' entries about the slot) with the
**target's civilization** (cities it captures keep their buildings by class) and the barbarian
leader (no traits), its civilization trait removed and a neutral alignment, so a unit gains
nothing by changing owner. It has no techs, no research and no costs (commerce goes to gold: the
sacked wealth), no events and no diplomacy. With no techs it lacks Sailing, which boats need since
2026-12-19 (docs/NAVAL.md, 3.2), so its land units cannot cross water (unless they fly or walk on
it): a Host fights on the landmass where its units were lent. It is at war with the target, the
target's vassals and the barbarians, set directly (no declaration cascade: no defensive pacts or
vassal chains reach it), and at peace with everyone else: nobody can declare war on it and it never
makes peace before dissolution. It has open borders with its lenders and the victim (for a vassal,
with its master and so with the master's every vassal: open borders belong to the bloc,
docs/VASSALS.md 6.1), heals there as at home, and learns each lender's map when it lends. At
dissolution the slot dies, its culture is wiped from the map, and the slot is free for the next
crusade. Hosts are not scored and not counted as civilizations: no event names one, and one has its
target's civilization type but none of its powers (docs/PORTING.md, "Changes from FFH2").

**Calling.** `crusade_call(kind, target, victim, objective, term, deadline, called)`. Objectives:
`Term`, `Capture(plots)`, `Recover` (the victim's cities the target took). Obligation:
`obligation_percent` (25) of the called civ's military strength (its lendable units' strength),
falling linearly to `far_obligation_percent` (40% of that) at the map's farthest distance from its
capital to the target. Each called civ answers through `Controller::crusade_pledge` (asked every
turn until it answers). **Council war resolutions** (`VOTE_FORCE_WAR`) now call the voting members
outside the target's bloc instead of declaring war
for them: "dedicate or defy".

**Standing** (interpretation): at the deadline each call is settled on what was *delivered*. A
refusal, no answer, or a pledge with nothing delivered against a positive obligation costs the
full standing: for a council, the existing defiance (`setDefiedResolution`: defiance anger in the
cities, loyal membership lost). Delivering less than the obligation costs the shortfall's share of
the defiance anger (membership kept); meeting it endorses the resolution. This gives meaning to
the spec's "pledges that amount or refuses outright, whichever costs less". Faith and council
standing as such are a separate spec; this reuses what the council already has.

**Lending.** `crusade_lend(id, lender, units)`: each unit becomes the Host's where it stands
(`initUnit` + `convert`, experience kept exactly) and carries a `LentRecord` (lender, strength at
handover, turn). Lendable: combat land units, not temporary (no summons), not a city's guard, not aboard or
carrying anything, not a Caravan, and not in another team's city (2026-12-27: the Host's unit made
there took the city from a lender's friend; a Caravan lent that way crashed the game). **Lending declares no war** (the owner, 2026-12-24; until then a civ's first transfer
declared it, and one that could not was refused): each team the lent units fight (a battle, a shot, a
bombardment, a city taken, defended or not), and its master, holds a `LentUnits` casus belli
against the lender until `CASUS_BELLI_LENT_TURNS` (20, default) turns after the last fight
(docs/RAIDS.md, section 14). **Sight**: the lender's team sees what its lent units see, beside the Host
(`plot_change_adjacent_sight`). Lending is allowed
until dissolution, by called civs and **volunteers** alike (open question 5: yes). Units cannot be
recalled; one that needs a civic or a state religion (`abandon`) leaves only when its **lender** drops it,
whatever the Host's (2026-12-23). A lender at war with the target on its own account may make peace with
it while its units serve (open question 6; barred until 2026-12-24, when lending meant war). Upkeep: none (Host units cost no one anything). The
lender's armies are settled at once (the army sync, docs/ARMIES.md: a loan is agreed in the
borrower's turn): an army that gave every unit is gone and its muster ended.

**Contribution.** A unit's value is its force at handover (`crusade_unit_force`; it was its
strength until 2026-11-21, docs/UNIT_STATS.md section 10): the better of attack and
defense ratings with its general combat bonus, x10 (an Axeman's 400; players see shares only), **scaled by its health** (so lending wounded units to
die cheaply earns what they are worth). It is credited to the lender once, on the unit's first kill
of an enemy of the crusade (a combat won against the target bloc) or its death (any cause),
whichever comes first. Share = credit / all credits. Draft order: descending credit, ties to the
earliest first credit, then slot order.

**Captured cities.** The Host keeps what it takes (it never razes; size-1 cities still burn by the
auto-raze rule). A victim's own cities (founded by it, or lost to the target during the crusade)
return to it the moment the Host takes them and never enter the pool.

**Dissolution** fires at the start of a turn when the objective is met, the target is gone, the
term is over, or the Host has no unit left (after it had some, or past the deadline). In order:
(1) the Host makes peace; (2) the draft; (3) the wealth payout; (4-5) every surviving unit goes
home to its lender's nearest city with its promotions and experience (units of a dead or cityless
lender, and units the Host got otherwise, die); (6) the slot is freed. The report
(`Game::crusade_reports`) keeps the outcome.

**The draft.** Pool value V = the cities' values + the Host's gold. Budgets = credit shares of V by
largest remainders (they sum to V exactly). In order each lender picks through
`Controller::crusade_draft_pick` until it stops; a city worth more than its remaining budget is
paid for from its treasury into the gold (**overdraw**); stopping keeps the rest as wealth.
Unspent budgets are then paid from the gold, pro rata (largest remainders) when it is short.
Lenders with no credit get nothing.

Open questions, as decided here:

1. **War end:** nothing to end: lending starts no war (since 2026-12-24), and a war a lender was
   already fighting is its own and goes on.
2. **Unclaimed cities** go to the victim if there is one, else free as independent (barbarian)
   cities.
3. **Non-unit pledges:** not allowed (gold can't kill or die).
4. **City value:** `city_pop_gold` (30) per population plus `city_building_percent` (100%) of the
   buildings' production cost at the game's speed, in gold.
5. **Volunteers:** yes. 6. **Separate peace:** yes (since 2026-12-24). 7. **Host healing:** lenders' and the victim's
   territory heal as friendly.

**Allied loans** (`crusade/loan.rs`). `LoanProposal { terms: LoanTerms { lender, borrower, target,
mission, strength, duration }, from, lender_gives, borrower_gives }`: either side proposes
(`loan_propose`); the other side's `Controller::consider_loan` accepts, refuses or counters; an
agreed loan (`loan_agree`) implements the paired items as an ordinary deal and lends the lender's
choice of units (`choose_loan_units`, at least the agreed strength). The loan is a deal-table item
in its own right rather than a new `TradeableItem` (that enum mirrors the C++ one, and the
diplomacy screen and AI trade valuation index it): the payment and anything else rides along as
normal trade items. One general per borrower and target; each lender's units leave when its own
term ends. Captures go to the borrower at once (no draft); at the end its gold and any city go to
the borrower. **Price**: whatever the two sides put in the deal, as in any trade (gold, gold per
turn, resources, open borders, ...; no technology, which is in no deal since 2026-11-28); there is
no fixed upkeep (an earlier version charged the borrower 1 gold per lent unit per turn: the owner's
call, 2026-11-01, to price loans freely). An ongoing item (gold per turn, a resource, open borders)
runs as long as the loan: its deal is recorded on the lender (`Lender::deals`), ended with the loan,
and a payment cancelled (by either side, or by the rules when it can no longer be paid) ends the
loan. **Return at expiry**: straight home. Ends
early when the borrower makes peace with the target, the target is gone, lender and borrower go to
war, or the payment is cancelled.

## AI (`ffh-ai/src/crusade.rs`)

- **The Host** runs the spec's state machine, its state saved in `Crusade::ai`: Muster at the
  friendly city nearest the objective (each goal one the stack has a way to) until `muster_percent` (60) of the pledges have gathered or
  the deadline passes; March to the objective; Engage: every stack next to the city strikes
  together through the civ AI's siege strike (`campaign::strike`, the expected outcome over the
  whole force, attackers in order, victors moving in), an undefended city is simply entered, and
  short of the force it besieges, bombarding or raiding (raid gold is sacked wealth); Recover
  in the nearest lender's or victim's city when the army's average health falls below
  `recover_health_percent` (45), for at most `recover_turns` (5). The objective is the nearest
  enemy city the whole army is simulated to take, else the least defended one. One unit
  garrisons each city it holds. Stacks re-decide every turn.
- **Pledge** (`pledge`): value of lending S = expected spoils + goal value - expected losses -
  homeland risk - the standing a shortfall still costs, kept apart in `LendValue` (traced with
  `FFH_AI_TRACE`); it steps S up from 0 to what it can spare, tries the obligation itself too, and
  pledges the best (0 = refuse). The standing a council call costs is the work of the citizens the
  defiance anger would idle (`refusal_anger`: nothing while a city has happiness to spare; on top of
  a running timer and of refusals not settled yet; a shortfall its share) and 150 for the loyal
  membership. A council member reads the same value when it votes on the war (`council_answer`).
  The terms are rough gold equivalents: spoils = the target's cities the force can expect to take
  times S's share; goal = at war with the target already (+150), the target is the rival for our
  victory (+300) or disliked (+100); losses = half of S at production cost; risk grows with the
  target's strength relative to ours and its closeness, three times smaller when already at war,
  half (`PEACE_RISK_PERCENT`) at peace, where lending gives the target only a casus belli.
- **Delivery** (`deliver`, on the lender's turn before its units move): spare units only (one
  defender per city, two in the capital, city defenders and casters stay, and a home-defence floor
  of 35% of its strength), army units strongest first, the last one the weakest that covers what
  is still owed.
- **Draft** (`draft_pick`): a city on our landmass within 20 plots of our cities, the nearest
  worth most; overdraw up to half our treasury for a city within 10 plots; otherwise wealth.
- **Loans**: a lender accepts when the deal's other items, valued as the AI values any trade
  (`trade::deal_val`; gold per turn counted for the loan's turns), cover its losses and risk less
  what helping a friend (and fighting its own enemy) is worth, and otherwise counters with the
  shortfall in gold, or as gold per turn over the loan when the borrower's treasury cannot pay it
  at once; a civ at war with a team 20% stronger asks one friendly civ every 5 turns for a
  ten-turn loan, paying a quarter of its gold, and takes a counter-offer costing at most half its
  gold plus half its income over the loan; a civ that borrowed against an enemy does not seek
  peace with it while the general serves.
- Other AIs need nothing: the target sees the Host's army as an enemy's (it is at war with it), and
  lent units no longer count as their lenders' (they are the Host's).

## Human play

`ffh-play` (docs/HUMAN.md, "Crusades"): the commands `crusade_answer` (pledge or refuse a call),
`crusade_lend` (lend units) and
`propose_loan` (borrow or lend, with paired trade items; the AI accepts, refuses or counters);
calls wait in `pending.crusade_calls` and count in the end-turn gate; the `crusades` query; the
draft pick and loan offers are blocking decisions. The browser's crusade UI is made for the
HD-2D map, the default, and its floating interface (the classic interface shares it): a call is
a popup with the target's leader (pledge, refuse, then the lend dialog); the advisors' rail has a
*Crusades* button (every game), marked while a call waits (calls, lending, past
crusades, the Host's banner colour, *Show the Host* / *Show the target* bringing the camera
there); troops are an item of the trade screen (the `trade` query's `troops`), each side, and
adding them opens the troops screen where you pick the units you send (or the strength you ask
for), the rest of the deal their price, the leader answering as for any deal. Units are lent
only from these screens (the lend dialog, the troops screen), never as an order of the unit (the
owner's call, 2026-11-01). The rules live in the help display (help.js: the top bar's ?, topics
"Crusades and the call to arms", "Lending units and the spoils", "The Host and the Crusades
advisor", "Allied loans of troops"); each dialog's (i) opens it at its topic (modals.js `help`),
so the dialogs hold only the decision at hand. A Host's units name their lender in the plot and stack lists. `ffh-play stage crusade DIR` saves a game with a call waiting, for
trying it.

## Self-play measures

`python3 crates/ffh-cli/scripts/crusade_metrics.py --seeds 1-12 --turns 300 --call 120,200
--free-rider 1` (6 civs, small maps; council crusades injected against the leading civ at turns
120 and 200, player 1 pledging the minimum):

Measured 2026-11-01, after merging master (its armies, governors, culture and engagement rules
change the games themselves) and with loans priced freely (no fixed upkeep); the first
measures (before both) are in git history.

| measure | result |
|---|---|
| crusades | 24 council crusades, 9 loan generals in 12 games |
| engagement (delivered strength that fought within `engage_turns`, 10, of delivery) | council 21%, loans 43% (12% under the upkeep rule) |
| bandwagon leak (spoils going to strength lent in a crusade's final quarter) | 0% of 425 gold-equivalent of spoils |
| free-rider probe (player 1 pledges strength 1, so lends one unit) | its 15 calls' crusades yielded no spoils (0 of 0); its units were 13% of the delivered strength there but earned 33% of the credit |
| refusals | 80 of 113 calls (the target is the leading civ: the homeland-risk term weighs heavily) |
| drafted cities | one crusade's draft gave out a city; the other pools were plunder and pillage gold |
| dissolutions | council: 12 term, 12 no units left; loans: 8 ended (term, the borrower's peace, a payment cancelled), 1 no units |

The bandwagon gate holds (late strength earned nothing). **The free-rider gate does not, in this
run**: credit comes on a lent unit's first kill *or death*, and the free rider's one weak unit
usually fought and died, while much of the larger contributions never fought, so a token pledge
earned a third of the credit. These crusades produced no spoils, so it gained nothing here, but
with spoils it would take far more than its share (the first measures had it at 7% of the spoils
for 10% of the strength). The gate needs the death credit weighed (e.g. only deaths in combat
against the crusade's enemies, or a share of the handover strength) -- an open question for the
design, not fixed here.

Host competence (`cargo test --release -p ffh-ai --test crusade -- --ignored --nocapture`): the
Host against a defender that sits fortified in its city, 8 attackers of one type (axemen,
champions, horsemen, axemen) against defenders (archers, longbowmen, axemen, warriors) of a given
share of their raw strength, 10 seeds each, city taken within 30 turns of the call, 10 plots away;
next to the ordinary civ AI with the same 8 units at war with the same city:

| attackers' raw strength | Host | civ AI |
|---|---|---|
| 1x the defenders' | 0/40 | 0/40 |
| 1.5x | 0/40 | 1/40 |
| 2x | 6/40 | 9/40 |
| 3x | 40/40 | 40/40 |

Raw strength (the contribution metric) leaves out fortification and city defense, so "equal
strength" is the defender's game for any attacker; the civ AI column is the yardstick. Before the
Host used the civ AI's strike it took 11/40 at 3x (it judged each stack alone).

## The Horde

The Clan of Embers' world spell For the Horde (2026-12-27, the owner's design) borrows a crusade's
Host slot for a player nobody commands. FFH2's gave the Clan half the world's barbarian orcs.

- **Call.** On completion of the ritual a squad gathers in each city of the Clan's with another
  civilization's city on its landmass. With no such city the ritual cannot be started, nor in a game
  with Always Peace or Permanent War or Peace.
- **Squads.** As many units as a barbarian band of that turn, 3 to 5: the Clan's best orc melee unit
  and best goblin in turn in front, its best back-row goblin behind.
- **Targets.** Each squad draws its own civilization among those it can reach. One whose
  civilization is gone, or has joined the Clan's bloc, draws another.
- **Relations.** The host is at war only with the blocs its squads were sent against, at peace with
  the Clan whatever happens, and passes through every other land. The Clan sees what the squads see.
  The victims get no casus belli against the Clan, but like it less
  (`MEMORY_EVENT_BAD_TO_US`, once for each call).
- **Spoils.** A city it takes becomes a barbarian city at once (Rantine can convert it).
- **End.** A squad disperses after 30 turns (scaled by the game speed). With the last one gone the
  slot is free.
- **Play** (`ffh-ai/src/horde.rs`, for a human's horde too): each squad strikes what the forecast
  says it can beat, marches on the nearest city of its civilization, walks
  into an empty one, and raids one it cannot take.

**Measured** (12 AI games, Small map, 6 civilizations, the Clan among them, 250 turns, 2026-12-27):
the first call comes on turns 46-71 in eleven games and on 169 in one, with 4 squads; hordes took 10
cities in all, 0 to 3 a game. A player who leaves cities nearly
empty can lose all of them (a test's bot did). If it is too strong, shrink the squads before
limiting the cities.

Code: `ffh-core/src/horde.rs`; tests: `ffh-core/tests/clan_goblins.rs`.

## Known gaps

- AI councils rarely elect a Head Councilor or pass war resolutions in self-play, so council
  crusades seldom arise by themselves (the measures inject them).
- Crusade armies at the AI's pledge sizes (about a quarter of a civ's army) seldom take the
  leading civ's cities; most crusades end with a small pool. Pledges, the obligation share and
  the risk term are first guesses: tune them (and measure win rates) before relying on the
  mechanic in play.
- League defence (a call source with a victim) is a separate spec; the victim machinery is here
  and exercised by the tests and loans.
- With warbands (not in the game) the warband would be the unit of credit.
