# TODO

The owner's queue of planned work: design work that is agreed in outline and not yet built. One
entry per item: what it is, the decisions already made, what is still open, and the area docs that
hold the detail. Open work on a built area lives in that area's doc (CLAUDE.md). Remove an entry
when its work is merged (the area doc then describes it as built).

## Vet the area docs' open lists

The area docs hold about 20 sections of open work, many probably stale. Check each entry against
the code and mark it done, still open, or dropped; delete the stale ones; move what the owner
wants done next into this file.

- Known gaps: docs/AI.md, docs/HUMAN.md, docs/CRUSADE.md
- Open: docs/ENGAGEMENTS.md, docs/SIEGES.md, docs/TACTICS.md, docs/PERF.md (two sections)
- Open points or questions for the owner: docs/ARMIES.md, docs/WORKS.md, docs/GOVERNORS.md,
  docs/EARLY_UNITS.md, docs/UNIT_ROLES.md, docs/STATS_CONTENT.md, docs/ART.md 16.4,
  docs/DECKS.md 8.4
- Other: "Next steps" in docs/PORTING.md, the "Not built"
  notes in docs/NAVAL.md

## Mages and recon units: functions from promotions

The owner's direction (2026-11-29): "game plan is to give them both in or out of combat
functionality based on specific promotion, same with recon units". Decided and built with it:
mages and recon units are army units (docs/ARMIES.md, "Army units"). Not designed yet: which promotions,
what each gives in a battle and what on the map, and what a unit without them does (the
Apprentice, docs/EARLY_UNITS.md "Tier-1 roots", is the mage with none: the magic bolt only). The
Scout's bonus against adepts and disciples is on the unit type today; it may become one of those
promotions.

## Units aboard another team's ship

A unit that passes to another player in a city no longer stays aboard its old owner's ship
(docs/PORTING.md, "Changes from FFH2"; it crashed an AI game once the two were at war). Still as in
FFH2: a unit converted at sea that cannot stand there without the ship (a unit turned barbarian
by a card, which uses no boats) stays aboard. Aboard a ship of a team it is at war with, it enters
each plot with the ship as an arriving enemy: it can kill the ship in a city, or take the city.
The other direction is as in FFH2 too: a transport that changes hands keeps its cargo, whoever
owns the cargo. Decide what becomes of such units (put ashore at the nearest valid plot, or
lost), then make `unit_set_xy` safe against a unit killed by its own cargo.

## Raids: the second build

The first build (docs/RAIDS.md, 2026-11-21) is the Raid order, the guard's sallies, the take and
the strip timer. The owner's discussion of the same day agreed these in outline; each is its own
build (docs/RAIDS.md, section 11):

- **The raid war: the defaults await the owner's word.** Built 2026-11-29 in the owner's shape
  of 2026-11-28 (docs/RAIDS.md, section 13; docs/EMPIRE.md, section 8, lists the defaults: what
  counts as a squad, the cap on both sides, pillage refused (a player's Pillage, and Bombard **(default)**, asks
  to declare war instead since 2026-11-29: docs/RAIDS.md 13.14), the quiet end and its truce,
  escalation by either side at no extra cost). Not built from the outline of 2026-11-21: a war
  declared for a stated goal that the defender ends by conceding it.
- **Paying raiders off.** A raid war ends by an ordinary peace treaty, so raiders can be paid in
  the deal. Not built: a refused demand as the war's goal; a raided AI that pays when the raids
  cost more than the tribute (the demands of docs/PORTING.md, "Gifts and demands").
- **A militia building.** The owner's idea: a building that strengthens the defence of the land
  a city works. As discussed: more damage for the guard in a sally, or a militia unit in its
  squad (the Cairn card's Sentinel is the precedent), its own cheap early building, seen on the
  map from outside. Open: name, cost, technology, numbers.
- **A resource's term.** Raiding a resource plot takes the resource for some turns (the raider
  has it, the owner does not): the one plot outside a city's work that matters.
- **Barbarians.** A barbarian party on a city's land met by the guard under the raid's rule.
- **The AI's raiding parties mostly do not arrive.** The AI declares raid wars under leaders
  with Raiders or Aggressive (docs/AI.md, "Raid wars"): 258 in 64 games. In 42% the party
  stands on the other side's land within 8 turns, in 21% it takes gold, and 121 raid wars end
  quiet. For the AI's work list (CLAUDE.md, "AI changes"): count where a declared party stops,
  then fix it there; declaring only from the border was tried and left the AI with 6 raid wars
  (docs/AI_LOG.md). Not built: the AI relieving a raided city on purpose.
- **Measure a contest's length.** A contested raid should last two to four turns; count it in
  played games before the numbers are tuned.

## Empire growth: delegation, vassals, the kinds of war

The owner's discussion of 2026-11-28 (docs/EMPIRE.md: each rule with how firmly it stands, and the
open points in its section 12). The goal: a large empire far less micromanaged than Civ4's, by
delegation the rules force, with the player's agency kept. Each part is its own build; remove its
line when it is merged.

- **The AI pays for its workers out of its soldiers** (section 5; docs/WORKS.md, "Measures"). The
  workers' return and their automation under City States and Aristocracy are built. Over 64
  games cities taken by barbarians rise from 173 to 334, mostly cities whose army was away or
  thin. For the AI's work list (CLAUDE.md, "AI changes"): count it, then fix it there.
- **What a vassal gives its master, and the player's hand on it** (sections 7.5 and 7.6). The
  permanent vassals and the vassals of own cities are built (docs/VASSALS.md). Open: a separate
  team or the master's; a payoff; levers; a master that becomes a vassal frees its own.
- **Captured cities and puppets: the defaults await the owner's word** (section 9;
  docs/VASSALS.md, section 5). A captured city forms a vassal at once and a capitulation passes
  to the puppet: built. On defaults: one puppet per civilization, a human may capitulate into
  one, and the AI forms a vassal only in financial trouble or with many cities and does not
  weigh the puppet when it capitulates.

## Casus belli: more causes, the reduced rate

Built: casus belli from being raided, war weariness by a war's standing, and defensive pacts that
answer only a declarer without one (docs/RAIDS.md, section 14). Still open:
- **Other causes of a casus belli.** The first candidate: having been attacked without one, so
  that a war to retake lost cities is justified. Others to be found.
- **The reduced rate.** The owner said "less" (2026-11-29). It is built as 50%
  (`WAR_WEARINESS_JUSTIFIED_PERCENT`, **default**).

## Resource secret techs: Armageddon-revealed map strategies

The owner's design (2026-12-02; docs/RESOURCE_TECHS.md): no Corporations; instead, two secret
techs per wave are dealt from a larger pool (~20+) and revealed on the tech tree at Armageddon
Counter **25, 50, and 75** so the map keeps reopening strategy past turn 50. Each tech keys on one
specific resource (no families, no terrain/feature fuels) and unlocks National-Wonder-style payoffs
(National Wonders, National Champions, Unique Buildings, Unique Units) behind aggressive
**percentage of world supply** thresholds (proposed 25% / 50% / 75% of original map-start count,
with Hell resources using original proto-hell counts). Imports and Caravan cargo count; `ffh-ai`
scales up trade valuation for resources tied to revealed techs. Trained units are untouched if
supply drops.

Still open (docs/RESOURCE_TECHS.md, section 7): tech prerequisites and beaker costs, whether waves
telegraph 5 AC ahead, final percentage triple, curation of the 20-entry draft pool, and whether
emergent unique improvements on the AC clock follow separately.

## Squad transfers and swaps: movement lock

The owner's rule (2026-12-02; docs/RESOURCE_TECHS.md, section 6): once a unit has moved or
attacked in a turn, it is not eligible to be swapped or transferred between squads
(`crates/ffh-core/src/army/squad.rs`), and performing a swap or transfer sets the involved squads'
remaining movement to 0 for that turn. Not built.

## Timed offers: reconcile with the Houses' perks

Potentially (the owner's word, 2026-11-28): "I still quite like the timed offers system. It's a
different thing from perks, though."

The timed offers are the first design of docs/ROLLED_PERKS.md ("The system"): on turns 100, 200
and 300 every player is offered three bundles and picks one; the pick's perk becomes a trait of
the player's own leader; a hidden adjustment (techs, units, buildings) makes an offer the player
would have to pivot for as attractive as one it is set up for. Not built. On 2026-11-21 perks were
delivered through Houses instead: 42 traits in 14 families (`TRAIT_PERK_*`), each applying in one
House's cities. Houses were removed on 2026-11-28 (docs/EMPIRE.md, section 11); the traits stay
in the data and nothing applies them.

To reconcile:

- Whether the timed offers are built, and when.
- What their perks are: the Houses' 42 traits (written to apply in one House's cities; whether
  their numbers suit a whole empire is not checked), or a list of their own (docs/ROLLED_PERKS.md,
  "Candidate perks").
- If the timed offers are not built: the 42 traits are deleted from the data.
- docs/ROLLED_PERKS.md calls itself "superseded in its delivery"; its status line and its open
  questions are brought up to date with the answer.

## Calculated numbers: the other screens

The owner's rule (2026-11-20; docs/PLAY_DESIGN.md 4.9): a number the rules calculate shows its
calculation in a tooltip. Built for the Armageddon counter's change a turn (hud.js), a hero's
Wounds (units.js) and a battle's verdict (battle_report.js, battle_watch.js). A survey of the
client (2026-11-20) found these without one, most looked at first (file:function in
`crates/ffh-play/assets/app/`):

- **Top bar** (hud.js `renderTop`): the turns to finish research (no research rate shown); the
  score % (the tip names "average of your shares" without the three shares; no tip at all in
  diplo.js and the game-over screen); the Armageddon counter (the tip lists the deck, not what
  raised it).
- **City screen** (city.js): production a turn (`summaryRow`, `productionView`: the payload's
  `base` and `modifier` are sent and unused); build and production turns; turns to grow; the food
  grown; gold, research and espionage (`commerceView`: parts inline, the modifier never combined);
  upkeep and defence (`growthView`); great people progress and rate; hurry cost; build cost (the
  tier and national percentages only as words); plot yields; work crews; outpost cost. The iso
  city panel's rows (isoui.js `renderCityPanel`) and the plates' production turns (map.js
  `drawCities`, iso.js `drawCityLabels`).
- **Units and combat** (units.js): a plot's yields, defence and move cost; path turns; the
  retreat chance and how the odds come from the two strengths (`combatLines` explains
  the modifiers only); XP needed; upgrade price; action and build turns.
- **Research** (empire.js): research a turn; turns per tech; tech cost (the multipliers are
  explained, not the cost); Inspired chains' research left; finances' research.
- **Civics and religion** (empire.js): each civic's upkeep, the total, anarchy turns.
- **Diplomacy and trade** (diplo.js): the AI's value of techs, peace and war (`valueTip`, words
  only); total offered and requested.
- **Armies, governors, crusades, naval, rituals, battles**: fleet wear; march, training and requisition turns; a role's suitability
  (governors.js) and the empire-order picker's turns and cost; a crusade's obligation, lendable
  strength, credit and spoils (crusade.js); a sea's side strength and port range (seas.js, sea.js); a ritual's cost
  and next cost (ritual_rows.js); a battle's ATK and DEF and damage per hit (battle_plan.js,
  battle_log.js).

Most need the parts added to their payloads (`src/view/*.rs`) from a `*_calc` read in `ffh-core`
next to the formula; the city screen's production can be done from what the payload already sends.
