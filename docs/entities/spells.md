# Spells

Part of the entity inventory: what each entry does, how to play it, and how far the AI uses it. How to read the entries, the AI grades and the AI machinery they cite are in [docs/ENTITIES.md](../ENTITIES.md).

| Section | Entries | Directed | Valued | Partial | Incidental | Unused | Not an AI choice |
|---|---|---|---|---|---|---|---|
| [Sphere spells (arcane)](#sphere-spells-arcane) | 72 | 1 | 36 | 15 | 6 | 3 | 11 |
| [Battle spells](#battle-spells) | 50 |  | 30 |  |  |  | 20 |
| [World spells](#world-spells) | 23 | 21 |  | 2 |  |  |  |
| [Unit, hero, religion and civilization spells](#unit-hero-religion-and-civilization-spells) | 48 | 7 | 15 | 6 | 6 | 14 |  |
| [Abilities](#abilities) | 127 | 8 | 13 | 31 | 26 | 49 |  |

**Currency (2026-12-21, `06751890`).** The list of entries (319 spells and the Luchuirp's Upgrade
ritual, which has no spell) and every header were checked against `data/json/spells.jsonc` and
`projects.jsonc`. The battle spells, the bound summons, the spheres, the world spells and their
rituals, and the units' figures were read against the code and data of that revision, and so were
the AI paragraphs those rules touch. The table counts the grades as the entries give them. Not
re-traced to the code: the Python map effects as FFH2 described them (fire spread, terrain changes,
Hellfire's and Graveyards' details, Wonder's outcomes on the map), and the rules' detail of the unit
spells and abilities that no later change touched. Counts of casts, games and shares were measured
on the dates or in the sections they cite and were not repeated.

**Read first:** [Promotions and veterancy](../PROMOTIONS.md) for the two spheres a caster has and
how they rise, [Battle spells](../ENGAGEMENTS.md) for what is cast in a battle, and
[Summons](../ENGAGEMENTS.md#summons) for the caster's commands.

## Sphere spells (arcane)

How the AI paths below fit together (ENTITIES.md, "Spells"): at the end of the turn
`casting::end_turn` takes the best spell by `magic::turn_value` (for spells `magic::understood`
models) or `casting::ffh_value` (for the others); only when no castable spell is worth more than 0
there does it fall back to FfH's own choice (`casting::choose_spell`, every spell by
`casting::ffh_value`, where an added promotion is always worth at least 1), which is how "filler"
casts happen. Before a strike (`magic::cast_phases`, from `campaign::strike` and
`military::assault`) every caster within two plots of the target may cast any castable spell but
world spells (abilities included) by `magic::attack_value`, in three phases (`magic::phase`:
Soften, Summon, Bless), each cast worth at least 5 hit points and at least the value of what the
caster would cast at the end of the turn (its reserve). At the start of the turn
(`casting::barrage`) a caster that is not in an operation's stack casts its best end-of-turn spell
now when that is map damage (Snowfall, Ring of Flames, Destroy Undead) worth 10 or more, so our
units move against the weakened enemies.

How casters get these spells: an adept chooses two different spheres from the mana its owner has at
the time (at levels 2 and 3), and both rise by themselves with Channeling I, II and III
(docs/PROMOTIONS.md, "Arcane careers"); no sphere can be bought rank by rank. The AI chooses by
`units::promotion_value`: a base of 50, a bonus for a sphere few of our units on the tile have, how
the sphere's growth fits the unit, a small spread by unit, and up to 50 for its spells, a third of
`magic::promotion_value` (the best `magic::spell_worth` of what the rank opens, plus a half of the
next rank's when the unit has the Channeling for it, a quarter when it is one step short). The
`spell_worth` figures quoted below are computed from the data (`data/json/spells.jsonc`) by that
function's formula. A battle spell is worth a flat 80 there ("Battle spells" below), so a map spell
worth less is not what its sphere is chosen for. Since 2026-12-08 (docs/PORTING.md, "Spells without
micromanagement") the sphere buffs are auras or Wonder's only and the temporary summons are bound
summons; the map spells that remain are the entries below without such a note.

### Blaze (`SPELL_BLAZE`)
*Sphere spell, Fire I (with Channeling I) · sets the caster's own tile on fire · no range · no `allow_ai`*

**What it does.** Puts Smoke on the caster's tile when it holds a feature that burns and no
improvement, mana or city: a Forest of any age, a Jungle, Scrubs, Flood Plains or Obsidian Plains
(on Tundra only a full-grown Forest); not a tile in Flames already. Smoke (-10% defense) turns into Flames, and Flames spread: each turn a 20% chance to
put Smoke on every adjacent flammable feature, and a 20% chance to burn out into a burnt forest.
It is Fire I's only map spell; in a battle a Fire I caster casts Firebolt.

**Playing it well.** A tool for scorched earth, not combat: walk an adept into the forests around
an enemy city (Ljosalfar, Fellowship of Leaves lands) and set them burning to strip their
production and defense bonuses, or clear jungle without workers. The fire does not respect
borders, so keep it away from your own woods; Spring and Snowfall put fires out.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it
to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's
`bAllowAI` is the AIs' to apply"). Its `magic::spell_worth` is 0, so the AI chooses Fire for
Firebolt (80) and a share of what Fire II opens (`magic::promotion_value`).

### Bless (`SPELL_BLESS`)
*Sphere spell (divine), Channeling II and Divine, caster of the Order · blesses the caster's stack · Confessor, Sphener*

**What it does.** Every living unit in the caster's tile of an adept, archer, beast, disciple,
melee, mounted or recon type that lacks it gains Blessed: +10 holy attack and defense and +20% against
demons. Blessed is dispellable and is removed after the unit's next battle.

**Playing it well.** A free strike buff from the Order's priests: cast it on the attack stack the
turn it attacks, above all against demons (Infernals, Sheaim summons) and against undead, whom
holy damage hurts most. As it is spent by the first fight, there is no point in keeping a stack
blessed between battles; an enemy's Dispel Magic or Revelation takes it away.

**AI: Valued.** `magic::understood` (it adds a promotion), Bless phase (Blessed's `ai_weight` is
100). Before a strike each attacker in the caster's stack counts its 10 holy attack as a share of
its attack rating, times 50 hit points (`magic::attack_value` through `promo_pct`); at the end of the turn
`magic::ours_worth` counts the same share plus a tenth of the weight, halved because combat
removes it, for every unit lacking it. `magic::caster_target` may walk the caster to a stack that
lacks it. The +20% against demons is not counted (`promo_pct` reads no combat-type bonuses).
`spell_worth` 70.

### Blinding Light (`SPELL_BLINDING_LIGHT`)
*Sphere spell, Sun II · Wonder's only, no unit casts it · range 1 · enemy units lose their next turn's move · resistable, +30% · mages with Sun II; the Radiant Guard and Ratha have Sun II from birth*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every enemy unit within one tile (team and neutral units are immune) that fails
its resist roll cannot move or attack on its next turn; it still defends (`immobile_turns` 2, less the
one its timer loses as that turn starts). Resistance is 20% plus 5 per
level plus this spell's 30, less the caster's Channeling II and III (10 each) and Metamagic
(5 each), +10 in a city: about half of a fresh enemy stack resists a mage.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Bloom (`SPELL_BLOOM`)
*Sphere spell (divine), Channeling II and Divine, caster of the Fellowship of Leaves · New Forest on the caster's tile · inside own borders · takes 2 turns · Priest of Leaves, Yvain*

**What it does.** After two turns in which the caster cannot move, puts a New Forest (+1
production, a quarter of a health point) on its tile: inside our borders, outside cities, on a tile with no
feature and no improvement (unless the civilization keeps forests under improvements). The New
Forest grows into a Forest (+25% defense) and, under a Fellowship of Leaves state religion, into an
Ancient Forest (+1 food, +1 production, +50% defense).

**Playing it well.** For Leaves civilizations and the Ljosalfar, forests are a resource: plant
them on plains and grassland you will not farm, around border cities for defense, and where you
want Treetop Defense positions or a Forest for Summon Treant. Plan the two idle turns; do not
plant on tiles your cities will need for food.

**AI: Incidental.** Not modelled by `magic.rs` (a feature only), so it keeps FfH's terms: +10 for
the feature (`casting::ffh_value`). A Leaves priest outside a city in our borders casts it
wherever it stands whenever nothing else scores more than 10, a future farm included, and stands
still for two turns, unless another unit on the tile is casting Bloom already
(`casting::feature_pending`): the tile takes one forest. Nothing sends a priest anywhere to plant; `spell_worth` 0.

### Blur (`SPELL_BLUR`)
*Sphere spell, Shadow I (with Channeling I) · Wonder's only, no unit casts it · the caster's stack becomes immune to first strikes and defensive strikes · about half a chance a turn to wear off*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Shadow Veil, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every unit in the caster's tile of a listed combat type (adept, animal, archer,
beast, disciple, melee, mounted, naval, recon) gains Blur: immune to first strikes (nothing in a
formation battle, where first strikes are speed) and to defensive strikes. Each turn it has a 51%
chance to wear off.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Shadow Veil, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Charm Person (`SPELL_CHARM_PERSON`)
*Sphere spell, Mind II · Wonder's only, no unit casts it · range 1 · living enemy units cannot attack · resistable, +20% · mages with Mind II; the Succubus (Mind II from birth)*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Daze and Confusion, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every living enemy unit within one tile that fails its resist roll gains
Charmed: it cannot attack (it still defends and moves). Charmed wears off with a 21% chance each
turn and is dispellable.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Daze and Confusion, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Courage (`SPELL_COURAGE`)
*Sphere spell, Spirit I (with Channeling I) · aura, never cast · lasting blessing of the caster's stack · adepts with Spirit I, Corlindale*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every living unit in the caster's tile (adept, animal, archer, disciple, melee,
mounted, recon) that lacks it gains Courage: immune to fear, and it heals the units on its tile
10% extra a turn. It lasts until dispelled.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit
of yours on its tile at the start of your turn has it until your next turn. A Spirit caster with the
army makes it immune to fear and heals the units on its tile faster. Spirit I and II have no battle
spell: until Exaltation a pure Spirit caster fights with the magic bolt.

**AI: Partial.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; a caster with no strike to join and no city to keep may walk to our units that lack the promotion, `magic::support_target`, when they are worth 15 or more by `magic::ours_worth`; the units it alone covers count as much where it stands, so it leaves them only for a clearly larger group). The AI gets it through the sphere promotion, valued by `magic::spell_worth` by its healing (`spell_worth` 50).

### Crown of Brilliance (`SPELL_CROWN_OF_BRILLANCE`)
*Sphere spell (divine), Channeling III and Divine, caster of the Empyrean · battle spell: holy damage, power 100, splash · cast only in a formation battle · held by Luridus and Chalid Astrakein, both of magic 0: Luridus's innate spell*

**What it does.** Since 2026-11-06 (the owner's decision) a battle spell ("Battle spells" below; docs/ENGAGEMENTS.md, "Battle spells"): the caster's damage spell in a formation battle, holy damage at 100% of a hit on the backmost unit of an enemy lane with a 50% splash on its neighbours, with each of its SPELL actions; never cast on the map, so FFH2's crown (a repeated area hit and sight of invisible units) no longer applies. Its two holders have magic 0 and so no SPELL actions (`engagement/stats.rs`; no promotion gives magic): since 2026-12-10 Luridus casts it once as his innate spell as the battle opens (docs/ENGAGEMENTS.md, "Battle spells"), at 15% of his attack as magic, then fights with his strikes. Chalid's innate spell is Law I's Hold the Line instead: `spell_tier` counts a sphere's ranks and Channeling is none, so Crown, Flare and Hold the Line are all tier 1, and a charm goes before a damage spell.

**Playing it well.** Holy damage: strongest against undead (-50% holy resistance) and demons (-25%); angels are immune. Keep the priest in the middle or rear row of a strong squad.

**AI: Not an AI choice.** The rules cast it (innate) with no AI decision. Its high priests are
reached only by upgrade (`min_level` 6).

### Dance of Blades (`SPELL_DANCE_OF_BLADES`)
*Sphere spell, Chaos I (with Channeling I) · Wonder's only, no unit casts it · +1 first strike to the caster's stack until the next turn · adepts with Chaos I, Loki, Gaelan*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Wild Edge, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every unit in the caster's tile of a listed type (adept, animal, archer, beast,
disciple, melee, mounted, recon) that lacks it gains one extra first strike (+2 speed in a
formation battle); the promotion always wears off at the start of the caster's next turn.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Wild Edge, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Destroy Undead (`SPELL_DESTROY_UNDEAD`)
*Sphere spell, Life II · range 1 · 30 holy damage to every undead unit, no limit · mages with Life II; Arthendain (Life II from birth)*

**What it does.** Python (`spellDestroyUndead`): 30 holy damage, which can kill, to every undead
unit within one tile, ours included. Undead take 50% extra holy damage. Hurting a neutral's
undead on its own land declares war on it (the client asks first). An AI caster may cast it
only when an undead unit of a team at war with it stands in range; a human may cast it at any
undead (docs/AI_ONLY_RULES.md, A2).

**Playing it well.** The counter to undead armies (Skeletons, Spectres, Wraiths, Pyre Zombies,
Diseased Corpses, Drowns, Liches) and to barbarian undead from barrows: one mage cast badly hurts a
whole stack of them, and finishes the wounded. Vampires are living units and are not touched. Keep
your own undead away from the caster.

**AI: Valued.** One of the Python spells `magic.rs` models (`Py::DestroyUndead` in
`magic::py_value`): expected holy damage on every undead unit in range, enemies for, ours twice
against, and none at all if a neutral's undead would be hit. It is cast in the Soften phase before
a strike, at the start of the turn (`casting::barrage`) and at the end of the turn when undead
enemies are next to the caster. Nothing seeks undead out for it. `spell_worth` 30; the AI values Life II by Healing Light, its battle heal (80).

### Dispel Magic (`SPELL_DISPEL_MAGIC`)
*Sphere spell, Metamagic II · range 2 · strips enemy blessings and our curses · mages with Metamagic II*

**What it does.** Within two tiles, enemy units lose their dispellable promotions with a positive
weight (Bless, Shield of Faith, and the Courage, Haste and Loyalty their auras give until their
owner's next turn...) and every other unit loses its dispellable curses (Withered, Charmed...). It can be cast when either effect has a target. (It does nothing to mana: docs/PORTING.md,
"Fixed mana resources" and "Mana needs no node".)

**Playing it well.** Cast it before a big fight to strip an enemy stack's blessings (Shield of
Faith, Bless) and cure your own units of the Withered a Wraith's Vile Touch leaves.

**AI: Partial.** `magic::understood` (`dispel`), Soften phase: an enemy's dispelled blessing is
worth its share of the unit's attack (defense before a strike) times its health (plus 5), a curse lifted from ours its share as
well (`magic::reached_value`). When nothing has a value, FfH's filler (`casting::choose_spell`)
rates any dispel at 25 per tile of its area (225), so a Metamagic II caster with nothing better
casts it whenever it is castable: whenever an enemy blessing or a curse on ours is in range.
`spell_worth` 30.

### Domination (`SPELL_DOMINATION`)
*Sphere spell, Mind III · range 1 · takes control of an enemy unit · resistable, +10% · on a resisted attempt the caster loses Mind III · archmages with Mind III*

**What it does.** Python (`spellDomination`): among the living units within one tile of teams at
war with the caster (not city guards) whose resist chance is at most 20% for an AI caster (95%
for a human, docs/AI_ONLY_RULES.md, A2), it picks the strongest (its rating plus the chance it
does not resist); unless that unit resists, it becomes ours, immobile for a turn (on the caster's
tile, aboard the caster's ship if there is room; a sea unit on the nearest water). If it resists, the caster loses Mind III.

**Playing it well.** Steal the best unit next to you: a hero, a dragon-slayer, a wounded tier-4
unit. A unit's resistance grows with its level (5% each) and in cities, so aim at fresh high-tier
units in the field, and stack resist reductions (Channeling III, Metamagic) on the caster. A
failure costs the promotion, so it is a gamble with a high-level caster.

**AI: Valued.** One of the Python spells `magic.rs` models (`Py::Domination`): the unit the Python
would pick, its hit points plus a tenth of its attack power, times the chance it does not resist,
plus the spell's `ai_weight` 50 at the end of the turn (city guards skipped, as the rules do).
Because that weight raises its end-of-turn value above its value before a strike,
`magic::cast_phases` never casts it before an attack (a caster casts there only what beats its own
end-of-turn best); it is cast at the end of the turn. The lost Mind III on a failure is not counted
as a cost. `spell_worth` 150, the highest of Mind III. (A lost Mind III does not come back by
itself: the ranks are given when the sphere is chosen, when the caster gains Channeling and when it is converted.)

### Earthquake (`SPELL_EARTHQUAKE`)
*Sphere spell (divine), Channeling III and Divine, caster of the Runes of Kilmorph · range 1 · wrecks buildings and improvements, unfortifies units · declares war · Runekeeper, the Mithril Golem*

**What it does.** Python (`spellEarthquake`): on every tile within one, each building of a city has
a 26% chance to be destroyed (those that always survive conquest, a stronghold's Wonder building among them, and an Infernal city's Demonic Citizens are spared), each non-permanent
improvement a 26% chance, and every non-flying unit loses its fortification. Casting it declares
war on the owner of any city or improvement in range. An AI caster may cast it only when every
owned tile in range belongs to a team at war with it (docs/AI_ONLY_RULES.md, A2).

**Playing it well.** A siege opener: stand next to an enemy city and knock out its walls, temples
and production buildings while every fortified defender loses its bonus, then attack the same
turn (its guards lose the walls' defence growth at once and their Wall Guard type once the siege
lifts, docs/SIEGES.md). It also wrecks the towns and mines around it. Keep it away from neighbours you are at peace
with, since it declares war on them.

**AI: Partial.** One of the Python spells `magic.rs` models (`Py::Earthquake`), but only as a
strike opener: before an attack on a city next to the caster it is worth 15 hit points per enemy unit there
(fortification lost), in the Soften phase; at the end of the turn it is worth 0, and FfH's filler
has no term for it, so it is never cast then. The buildings and improvements it destroys are not
valued. Its high priests come only by upgrade. `spell_worth` 40.

### Enchant Spellstaff (`SPELL_ENCHANT_SPELLSTAFF`)
*Sphere spell, Enchantment III · the caster gains a Spellstaff · archmages with Enchantment III*

**What it does.** The caster gains the Spellstaff promotion (dispellable), which gives it the
Spellstaff ability: break the staff to lose the promotion and regain the ability to cast this
turn. The Amurites' Wizard starts with one.

**Playing it well.** A second map cast in the turn that matters: an archmage with a staff can cast
Snowfall and then another map spell (a terraforming, Domination) the same turn. Its battle spells
need no staff. Enchant the staff on a quiet turn, break it when it counts, enchant it again
afterwards.

**AI: Incidental.** `magic::understood`, Bless phase. At the end of the turn `magic::ours_worth`
gives it a tenth of the Spellstaff's weight (15), so an archmage casts it once when nothing better
is on offer. The staff is never broken: the Spellstaff ability can be cast only after a cast, and
neither `casting::end_turn` (one cast a unit, then the next unit) nor `magic::cast_phases` (skips
units that have cast) asks for a second spell. `spell_worth` 15; the AI values Enchantment III by Runeblades, its battle charm (80).

### Enchanted Blade (`SPELL_ENCHANTED_BLADE`)
*Sphere spell, Enchantment I (with Channeling I) · Wonder's only, no unit casts it · +20% attack and defense to the melee units of the caster's stack · lasting · adepts with Enchantment I, Bambur*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Keen Edge, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every melee unit in the caster's tile that lacks it gains Enchanted Blade: +20%
attack, defense and magic defense, until dispelled; it also removes Rusted.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Keen Edge, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), and no caster moves to the units it would bless (`magic::could_cast`), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Fair Winds (`SPELL_FAIR_WINDS`)
*Sphere spell, Air I (with Channeling I) · aura, never cast · ships in the caster's tile: +1 move · adepts with Air I*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every naval unit in the caster's tile that lacks it gains Fair Winds: one more
move. It does nothing for land units.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. Put an Air adept aboard the fleet: its ships get the extra move on every turn it sails with them.

**AI: Incidental.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; a caster with no strike to join and no city to keep may walk to our ships in a port that lack the promotion, `magic::support_target`, when they are worth 15 or more by `magic::ours_worth`, 5 a ship; the ships it alone covers count as much where it stands). The AI gets it through the sphere promotion, valued by `magic::spell_worth` only at its promotion's `ai_weight` / 10, since it adds no attack or defense.

### Fireball (`SPELL_FIREBALL`)
*Sphere spell, Fire II · battle spell: fire damage, power 100, splash · cast only in a formation battle · mages with Fire II; Meshabber, the Disciple of Acheron and the Son of the Inferno have Fire II from birth*

**What it does.** Since 2026-11-05 (the owner's decision) a battle spell ("Battle spells" below;
docs/ENGAGEMENTS.md, "Battle spells"): the Fire II caster's damage spell in a formation battle, cast
with each of its own SPELL actions (in place of its strikes and shots, in every row) at the backmost
unit of an enemy lane, fire damage at 100% of a hit with a 50% splash on the target's neighbours; it
never misses or crits. It is never cast on the map. FFH2's Fireball summoned a temporary Fireball
missile (`UNIT_FIREBALL`), which only Wonder and the Arcane Barge's own Fireball
(`SPELL_FIREBALL_BARGE`) summon now. A caster with Fire III has its bound Fire Elemental cast
Firestorm instead, and casts Fireball itself again once the elemental has fallen.

**Playing it well.** The first splash damage spell: from the middle or the rear row a Fire II mage hits a back-row unit and its neighbours with every action, so it pays most against a full enemy formation. Fire damage: units with fire resistance (demons, fire elementals) take less.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights. It
counts in the AI's choice of Fire at `magic::spell_worth`'s flat 80 for a battle spell
(`BATTLE_SPELL_WORTH`), and a caster that knows a battle spell marches with the operation's stack
(`magic::combat_caster`). The limit is having casters: the AI trains few (`production::decide`
caster step).

### Flaming Arrows (`SPELL_FLAMING_ARROWS`)
*Sphere spell, Enchantment II · aura, never cast · +10 fire attack and defense to the archers of the caster's stack · lasting · mages with Enchantment II*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every archer unit in the caster's tile that lacks it gains Flaming Arrows: +10
fire attack, until dispelled.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. An Enchantment II caster with the archers gives each 10 fire attack and defense.

**AI: Partial.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; a caster with no strike to join and no city to keep may walk to our units that lack the promotion, `magic::support_target`, when they are worth 15 or more by `magic::ours_worth`; the units it alone covers count as much where it stands, so it leaves them only for a clearly larger group). The AI gets it through the sphere promotion, valued by `magic::spell_worth` by the 10 fire attack it adds (a blessing on a stack, lasting: 100).

### Floating Eye (`SPELL_FLOATING_EYE`)
*Sphere spell, Metamagic I · summons a Floating Eye for a turn · adepts with Metamagic I*

**What it does.** Summons a temporary Floating Eye (`UNIT_EYE`): an air unit with no attack or
defense and an air range of 4 that sees invisible units and may explore rival territory. Being
an air unit it is no battle summon: it is still cast on the map.

**Playing it well.** Cheap reconnaissance: look into an enemy city or behind a hill before a
strike, and find the invisible units (Shadows, assassins, Mistforms, Hidden units) that threaten
your stacks. It cannot fight.

**AI: Unused.** `magic::understood` (a summon), but every term of its value needs an attack: the
fight of `magic::summon_fight` (no attack: no value), FfH's summon term (`casting::summon_value`,
attack rating / 10 x 100 = 0) and `casting::summon_cast` (value above 0). It is never cast. Being
a temporary summon, it makes a Metamagic I adept a combat caster (`magic::combat_caster`) that
marches with strike stacks, as Ward, Metamagic I's battle charm, does too. `spell_worth` 5;
the AI values Metamagic I by Ward (80).

### Graft Flesh (`SPELL_GRAFT_FLESH`)
*Sphere spell, Body III · summons a Flesh Golem for good · one per caster with Body III · archmages with Body III*

**What it does.** Creates a permanent Flesh Golem (`UNIT_FLESH_GOLEM`, attack and defense 60, 90 HP, a golem), which cannot
move on the turn it is summoned. The rules allow as many Flesh Golems as the player has units with Body III. Other
units can later be sacrificed into it to raise its attack and defense (Add to Flesh Golem).

**Playing it well.** A free tier-3 unit that pays no hammers: every Body III archmage should keep
one. Feed it surplus or obsolete units (Add to Flesh Golem) to grow it into a monster, and keep it
alive, since it is your only one per caster.

**AI: Valued.** `magic::understood` (a summon). A lasting summon is never cast before a strike;
at the end of the turn it is worth its attack rating (60) while the player is at war or an enemy
threatens the caster's tile (`magic::summon_value`; a Summoner leader's also at peace while its
army is short, `traits::peace_summon`), so an archmage casts it at war and the golem
joins the army (summons are created with `UNITAI_ATTACK`). `magic::raised` marks Flesh Golems as
units summoned for good, which the duel-order strike spends right after its collateral attackers,
but that order runs only where `military::forecast_on` is off (the barbarians); a civilization's
strike orders whole battles (`campaign::strike_forecast`). Add to Flesh Golem has no `allow_ai`, so the AI's golems never grow.
`spell_worth` 90.

### Haste (`SPELL_HASTE`)
*Sphere spell, Body I (with Channeling I) · aura, never cast · +1 move to our living units in the caster's tile until the next turn · removes Slow · adepts with Body I; Vampires, Brujah and Losha Valas*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every living unit of our team in the caster's tile that lacks it, except siege weapons, ships and units without a unit combat type (Workers, Settlers, Adventurers), gains Hasted:
one more move this turn (it always wears off at the start of the next turn). It also removes Slow.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. The extra move lets 1-move units reach a target one tile farther or attack and still step back; it removes Slow.

**AI: Incidental.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; `magic::support_target` walks no caster to the units it would help, as it skips promotions that wear off or end when healed). The AI gets it through the sphere promotion, valued by `magic::spell_worth` only at its promotion's `ai_weight` / 10 (moves are not strength); `haste_march`, which hasted stacks before a move, is gone.

### Hellfire (`SPELL_HELLFIRE`)
*Sphere spell (divine), Channeling III and Divine, caster of the Ashen Veil · creates a Hellfire on the caster's tile · Infernals only · Profane*

**What it does.** For the Infernals' casters only (`civilization_prereq`). Python requirement
(`reqHellfire`): the caster stands outside a city on land (not Sea Ice) that can hold an improvement (not an Oasis, mana or a
Crater) and has none, with no Hellfire within two tiles; an AI
caster may not cast it on its own territory (docs/AI_ONLY_RULES.md, A2). The Hellfire improvement
works like a lair: each turn it may spawn a band of barbarian Champions (`spawn_unit_type`), at
the lair rate divided by the band's size, while its area has enough unowned land per barbarian
unit (docs/BARBARIANS.md, "Lairs"). It can be pillaged (10 gold).

**Playing it well.** For the Infernals, a weapon against neighbours: plant Hellfires on enemy land
or the wilds between you and a rival, where the barbarians they spawn harass him. The spawns are
barbarians, so they attack you too: keep Hellfires far from your own cities.

**AI: Incidental.** Not modelled by `magic.rs` (an improvement), so FfH's terms give it +10
(`casting::ffh_value`): a Profane outside its borders casts it wherever it happens to stand,
whenever nothing else scores more, whether that tile is next to an enemy or next to its own
cities. Nothing chooses where to plant it. `spell_worth` 0.

### Hope (`SPELL_HOPE`)
*Sphere spell, Spirit II · creates Hope in the city · lost when the caster leaves · mages with Spirit II; Donal and the Royal Guard (Spirit II from birth)*

**What it does.** Creates the Hope building in the caster's city: +1 happiness, +4 culture, and
Courage for units built there (and units in the city). Like every caster-kept building it is
removed at the city's turn when no unit there knows the spell (`requires_caster`).

**Playing it well.** Park a Spirit mage in a new or unhappy city: the culture pushes borders out
and the happy face is worth a citizen at the cap. A Royal Guard garrison in the capital keeps one
for free. Leave the caster there; it is gone the turn it walks out.

**AI: Valued.** `magic::understood` (it creates a building): at the end of the turn it is worth a
quarter of the building's generic value (`production::building_value`: its 4 culture at 4 a point
and the border plots it brings, `valuation::border_points`; its happy face by the citizens it lets
work where the city's cap binds, `valuation::happiness_points`), so 40 or more hit-point
equivalents, a strong cast. `magic::caster_target` walks Spirit casters to our cities that lack
it, and `magic::upkeep_value` keeps the caster there unless twice as much waits elsewhere. The
free Courage counts by the city's hammers (`production::free_promotion_points`). `spell_worth` 40.

### Inspiration (`SPELL_INSPIRATION`)
*Sphere spell, Mind I (with Channeling I) · creates Inspiration in the city · lost when the caster leaves · adepts with Mind I, Corlindale*

**What it does.** Creates the Inspiration building in the caster's city: +2 research and +1 Great
Sage point a turn, removed when no unit in the city knows it.

**Playing it well.** A modest research bump for an adept with nothing better to do: park a Mind
adept in the capital or a Great Library city, where the Great Sage points join others. In war
the adept is worth more in a squad, where it casts Daze, Mind I's battle hex.

**AI: Valued.** `magic::understood` (a building): worth a quarter of its generic value at the end
of the turn (2 research at 9 a point and the great person point at 40: about 55), so Mind adepts
cast it in any city that lacks it; `magic::caster_target` sends them to such cities and
`magic::upkeep_value` keeps them there (without it, casters recast Inspiration a hundred times a
game, docs/AI.md "Spellcasting"). `spell_worth` 40.

### Lichdom (`SPELL_LICHDOM`)
*Sphere spell, Death III · the caster becomes a Lich · at most 4 Liches · archmages with Death III*

**What it does.** The caster turns into a Lich (`UNIT_LICH`: attack 50 +20 death, defense 25, an arcane
unit with the Undead race, national limit 4), keeping its level, experience and promotions; it
cannot move for a turn. Python requirement (`reqLichdom`): not a Flesh Golem, a puppet or a hero,
and fewer than 4 Liches. Undead are immune to death and poison damage and to fear, resist unholy
50%, but take 50% extra holy damage, have +10% hit points and -20% magic defense, and are no
longer alive.

**Playing it well.** An archmage's last upgrade: +20 death attack and defense and immunity to death damage
(Death Grip, Finger of Death) and fear. The price is weakness to holy damage (Destroy Undead, Crown
of Brilliance, Sun's battle spells, holy units) and the loss of every living-only aura (Haste,
Regeneration, Courage). Worth it for an evil caster in the field; risky against the Order or the
Empyrean.

**AI: Valued.** `magic::understood` (it adds a promotion and converts). The Undead promotion adds no
attack or defense, but the conversion counts by FfH's term (`casting::ffh_misc_value`: the Lich's
power less the caster's, +300 for an Archmage: both have an `ai_weight` of 300), so a Death III archmage turns into a Lich at its
first end of turn with nothing worth more. The immunities and the holy weakness are not weighed. Its
`spell_worth` is 0, so it adds nothing to the choice of Death, which the AI makes for the Spectre
and the Wraith.

### Loyalty (`SPELL_LOYALTY`)
*Sphere spell, Law I (with Channeling I) · aura, never cast · our units in the caster's tile cannot be captured · lasting · adepts with Law I, Chalid Astrakein*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every unit of our team in the caster's tile (adept, animal, archer, beast,
disciple, melee, mounted, recon) that lacks it gains Loyalty until dispelled: immune to capture,
which also stops conversion after a lost fight and the betrayal of Burning Blood. It does not stop a
spell that takes the unit (Domination, a Paymaster's Buy Out).

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. A Law caster with a stack keeps its units from being captured.

**AI: Partial.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; a caster with no strike to join and no city to keep may walk to our units that lack the promotion, `magic::support_target`, when they are worth 15 or more by `magic::ours_worth`; the units it alone covers count as much where it stands, so it leaves them only for a clearly larger group). The AI gets it through the sphere promotion, valued by `magic::spell_worth` only at its promotion's `ai_weight` / 10, since it adds no attack or defense.

### Maelstrom (`SPELL_MAELSTROM`)
*Sphere spell, Air II · battle spell: lightning damage, power 100, splash · cast only in a formation battle · mages with Air II*

**What it does.** Since 2026-11-06 (the owner's decision) a battle spell ("Battle spells" below; docs/ENGAGEMENTS.md, "Battle spells"): the Air II caster's damage spell in a formation battle, lightning damage at 100% of a hit on the backmost unit of an enemy lane with a 50% splash on its neighbours, with each of its SPELL actions; no unit casts it on the map. FFH2's Maelstrom struck every unit within two tiles (15 lightning damage, to 30%); the map's Wonder still does when it draws it, our own and neutral units included. Bronze and Iron Weapons carry -25% lightning resistance.

**Playing it well.** The Air line's middle step: its splash outdoes Shock's Volley against a packed
formation; at Air III the caster's Air Elemental casts Chain Lightning (150, Volley) in its place
while it stands.

**AI: Valued.** Cast by the rules in its caster's battles; it counts in the AI's choice of Air at `magic::spell_worth`'s flat 80 for a battle spell (`BATTLE_SPELL_WORTH`).

### Mutation (`SPELL_MUTATION`)
*Sphere spell, Chaos II · Wonder's only, no unit casts it · random mutations for the living units of the caster's stack · once per unit · mages with Chaos II*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every living unit in the caster's tile (listed combat types) that has not been
mutated gains Mutated, and with it each of 23 mutation promotions with a 9% chance: good ones
(Combat I, Blitz, Strong, Heroic Strength and Defense, Mobility I, Stoneskin, Regeneration,
resistances, Immune to Disease, Amphibious, Sentry, Empower I...), bad ones (Weak, Diseased,
Withered, Vulnerable to Fire) and trade-offs (Heavy, Light).

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Poisoned Blade (`SPELL_POISONED_BLADE`)
*Sphere spell, Nature II · aura, never cast · +10 poison attack and defense to the recon units of the caster's stack · lasting · mages with Nature II*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every recon unit in the caster's tile that lacks it (not neutral units) gains
Poisoned Blade: +10 poison attack and defense.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. A Nature II caster with recon units gives each 10 poison attack and defense.

**AI: Partial.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; a caster with no strike to join and no city to keep may walk to our units that lack the promotion, `magic::support_target`, when they are worth 15 or more by `magic::ours_worth`; the units it alone covers count as much where it stands, so it leaves them only for a clearly larger group). The AI gets it through the sphere promotion, valued by `magic::spell_worth` by the 10 poison attack it adds (a blessing on a stack, lasting: 100).

### Raise Skeleton (`SPELL_RAISE_SKELETON`)
*Sphere spell, Death I (with Channeling I) · a Skeleton for good · one per unit with Death I and Channeling I · three on a Graveyard · adepts with Death I; Vampires, Death Knights*

**What it does.** Creates a permanent Skeleton (`UNIT_SKELETON`, attack 20 +10 death, defense 20,
undead), which cannot move on the turn it is summoned. The rules allow as many Skeletons as the player has units
with Death I and Channeling I, tested before the cast only: a doubled cast (the Summoner trait, Twincast) can end above
that number, as with every lasting summon that is "one per caster". Python (`spellRaiseSkeleton`): cast on a Graveyard, it removes the
Graveyard and raises two more Skeletons.

**Playing it well.** Free fodder: every Death adept, Vampire and Death Knight keeps a Skeleton, a
cheap front-row body that takes hits meant for the squad's better units. Raise them on Graveyards
for three at once. They cost upkeep like any unit. Death I has no battle spell, so until Death II
brings the Spectre the Skeleton is all the sphere gives in a fight.

**AI: Valued.** `magic::understood` (a summon). Never cast before a strike (a lasting summon); at
the end of the turn worth its attack rating (30) while at war or with an enemy threatening the
caster (`magic::summon_value`; a Summoner leader's also at peace while its army is short,
`traits::peace_summon`), so Death casters keep their Skeleton at war. Skeletons have their own rule
in the duel-order strike: `magic::raised` marks them, and `campaign::strike` sends them in right after the
collateral attackers where `military::forecast_on` is off (since the forecast strike, only the
barbarians; docs/AI.md, "Summons and skeletons": in two replays, 15 and 10 skeleton
attacks where the old order made 1 and 8). Graveyards are not sought out. `spell_worth` 45.

### Regeneration (`SPELL_REGENERATION`)
*Sphere spell, Body II · aura, never cast · faster healing for the living units of the caster's stack · gone when healed · mages with Body II*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every living unit in the caster's tile (listed combat types) that lacks it
gains Regeneration: it heals even while moving and 10% extra a turn wherever it is, and loses the
promotion once fully healed.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. A Body II caster with a wounded stack heals it faster, even in enemy land.

**AI: Partial.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; `magic::support_target` walks no caster to the units it would help, as it skips promotions that wear off or end when healed). The AI gets it through the sphere promotion, valued by `magic::spell_worth` by its healing (`spell_worth` 50).

### Repair (`SPELL_REPAIR`)
*Ability (sphere-gated), Enchantment I and Dwarven · heals golems, ships and siege engines in the tile by 20 · Bambur, Khazad and Luchuirp casters with Enchantment I*

**What it does.** Python (`spellRepair`, `reqRepair`): every golem, naval and siege unit in the
caster's tile has 20 damage repaired; it can be cast when one of them is damaged, but not in an invested city. As an ability it
is cast even where magic is forbidden.

**Playing it well.** For the Luchuirp above all, whose army is golems that heal slowly: a Dwarven
Enchantment adept with the golem stack puts them back into the fight every turn. Also mends
catapults and ships between sieges.

**AI: Valued.** An ability, valued by the generic casting through FfH's terms plus `casting::repair_value`: half the hit points it restores (up to 20 each) to our golems, ships and siege engines on the caster's tile. A Dwarven Enchantment caster with a damaged golem stack repairs it.

### Resurrection (`SPELL_RESSURECTION`)
*Sphere spell, Life III · brings back a unit of ours that died in the last 20 turns · takes 7 turns · target: a choice of the dead · archmages with Life III*

**What it does.** Since 2026-11-21 (the owner's decision; docs/PORTING.md, "Heroes return after they die"; `unit/fallen.rs`): the caster chooses one of its civilization's units that died by harm (a battle, a spell's damage) in the last 20 turns (scaled to the game speed), not a hero, a temporary summon, a city guard, equipment or a unit with an instance limit (a ship only on water or in a coastal city); after 7 turns in which the caster cannot move, it returns on the caster's tile with its promotions and experience, even if its 20 turns run out during the spell. A captured unit is not remembered. FFH2's spell recreated the civilization's dead hero; heroes now return to the capital (a ship to a coastal city) on their own 15 turns after they die.

**Playing it well.** Bring back the veteran the last battle cost, a high-level unit or an expensive one, from a safe city: the caster is helpless for the seven turns.

**AI: Directed.** `casting::resurrect`, first in the end-of-turn casting: a Life III caster standing in one of our cities brings back the most valuable dead unit (its cost plus 20 a level) of cost 60 or more or level 3 or more; elsewhere, or with no such unit, it does not cast. Its `spell_worth` is 0; Life III is chosen for Restoration, its battle heal (80).

### Resurrection (`SPELL_RESSURECTION_GRAVEYARD`)
*Sphere spell, Life III · raises a Champion from a Graveyard on the caster's tile · archmages with Life III*

**What it does.** Python (`spellRessurectionGraveyard`): creates the civilization's Champion with
0 to 29 experience and removes the Graveyard; no delay.

**Playing it well.** Graveyards are rare (map generation places a few); a Life archmage turns one
into a free tier-3 unit with some experience. The alternatives on the same tile: Sanctify makes a
Host of the Einherjar and lowers the Armageddon counter, Raise Skeleton makes three Skeletons.

**AI: Incidental.** FfH's terms only: its `ai_weight` 300, so it is cast whenever a Life III caster
happens to stand on a Graveyard; nothing sends a caster to one (`magic::caster_target` has no such
target). `spell_worth` 0.

### Revelation (`SPELL_REVELATION`)
*Sphere spell (divine), Channeling II and Divine, caster of the Empyrean · range 3 · dispels, unmasks invisible and hidden units, destroys illusions · Vicar, Chalid Astrakein*

**What it does.** Within three tiles it dispels like Dispel Magic (enemies lose their blessings,
everyone else their curses) and, in Python (`spellRevelation`), every unit of another team loses
Hidden, Hidden Nationality and Invisible, and illusions of other teams die. An enemy revealed on a
tile with a visible unit of yours is moved to an adjacent one, or destroyed if it can enter none. It can be cast only
when such a hidden, invisible or illusory unit is in range.

**Playing it well.** The answer to the Svartalfar, the Sidar, Mistforms, assassins and illusion
armies: reveal them so your army can attack them, and kill the illusions outright. One Vicar with
the main stack is enough.

**AI: Partial.** `magic::understood` for its dispel only: dispelled enemy blessings and cured
curses count (`magic::reached_value`), Soften phase; the unmasking and the illusions it kills are
not modelled. When nothing else has a value, FfH's filler rates any dispel at 25 per tile of its
area (400), so it is cast whenever castable on otherwise quiet turns. `spell_worth` 30.

### Ring of Flames (`SPELL_RING_OF_FLAMES`)
*Sphere spell (divine), Channeling II and Divine, caster of the Ashen Veil · range 1 · 15 fire damage to 40% · sets nearby forests on fire · Ritualist, Profane*

**What it does.** Every unit within one tile but the caster's own takes about 15 fire damage, never
past 40%; no side is immune, so ours and neutrals burn too (a neutral unit hurt on its own land
means war). Python (`spellRingofFlames`): each adjacent forest, jungle or new forest without a
permanent improvement has a 21% chance to catch fire. In a formation battle its holders (Ritualist,
Profane), who have no magic, cast it once as their innate spell as the battle opens ("Battle spells"
below).

**Playing it well.** The Ashen Veil priest's softening spell: step next to an enemy stack or city
and burn every adjacent defender before the attack. The forest fires can spread into your own
lands, and it hurts your own units around the caster: keep the stack on the caster's tile.

**AI: Valued.** On the map: `magic::expected_damage` on every unit in range (the rules' formula,
fire resistance included, to the 40% cap), Soften phase, our units twice against, never when a
neutral would be hurt; a caster outside an operation's stack also casts it in the start-of-turn
barrage (`casting::barrage`, worth 10 or more). The forest fires are not counted. In battle the
rules cast it. `spell_worth` 30.

### Rust (`SPELL_RUST`)
*Sphere spell, Entropy I (with Channeling I) · Wonder's only, no unit casts it · range 1 · enemy melee units -10% attack and defense, and every enemy loses its bronze, iron and mithril weapons · resistable, +20% · adepts with Entropy I, Mardero*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Corrode, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Each enemy unit within one tile (team and neutral units are immune) that fails
its resist roll gains Rusted if it is a melee unit (-10% attack, defense and magic defense, removed in a city
with a Forge and by Enchanted Blade) and loses its Bronze, Iron and Mithril Weapons promotions
(+10, +20 and +40 attack and defense): each effect rolls the resist separately.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Corrode, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Sanctify (`SPELL_SANCTIFY`)
*Sphere spell, Life I (with Channeling I) · cleanses hell terrain around the caster, or removes City Ruins or a Graveyard to lower the Armageddon counter · adepts with Life I; Devout, Sphener, Yvain*

**What it does.** Python (`spellSanctify`, `reqSanctify`): on City Ruins it removes them and lowers
the Armageddon counter by 1; on a Graveyard it does the same and raises a Host of the Einherjar
for us; and it turns hell terrain within one tile back (the plot counters reset, or, with the No
Plot Counter option, Broken Lands to grassland, Burning Sands to desert, Fields of Perdition to
plains, Shallows to marsh). An AI caster needs the tile south-east of it to be its own (a Python
quirk) and may not be Infernal (docs/AI_ONLY_RULES.md, A2).

**Playing it well.** The good civilizations' brake on Armageddon: sweep ruins and graveyards with a
Life adept, and clean the hell terrain the Ashen Veil spreads around your cities before it ruins
their tiles. Graveyards also give a free Einherjar.

**AI: Partial.** Cast at the end of the turn by a caster that happens to stand where it does something
(`magic::sanctify_value`): the Einherjar of a Graveyard as any lasting summon, 10 for the counter's
point (City Ruins or a Graveyard), and 5 for each hell tile of ours within one; an Ashen Veil player
counts only the Einherjar. Nothing sends a caster to a Graveyard, ruins, or hell terrain, and
`spell_worth` is 0: the AI values Life I by Mend, its battle heal (80).

### Scorch (`SPELL_SCORCH`)
*Sphere spell, Sun I (with Channeling I) · plains to desert, Fields of Perdition to Burning Sands, snow to tundra, on the caster's tile · declares war on the tile's owner · adepts with Sun I, Chalid Astrakein*

**What it does.** Python (`spellScorch`): the caster's tile changes from plains to desert, Fields of
Perdition to Burning Sands, or snow to tundra, and casting it on another player's tile declares
war on him. An AI caster may scorch plains only on land not its own, and snow only on its own land
and unless it is the Doviello or the Illians (docs/AI_ONLY_RULES.md, A2). Not cast on Sea Ice.

**Playing it well.** Two uses: thaw your own snow into tundra (a food), or burn an enemy's farmland
into desert in a war, tile by tile, to starve his cities. The Doviello and Illians want their
snow.

**AI: Partial.** One of the Python spells `magic.rs` models (`Py::Scorch`), but only for thawing:
`magic::terraform` turns our snow into tundra (not for the Doviello and the Illians), worth a
quarter of the yield gain as a turn of building value on a tile one of our cities can work
(`magic::terraform_value`); while such tiles exist one caster takes the terraformer role
(`casters.rs`) and `magic::terraform_target` walks it to the best of them. Scorching
an enemy's plains is never valued. `spell_worth` 20.

### Shadowwalk (`SPELL_SHADOWWALK`)
*Sphere spell, Shadow II · aura, never cast · the caster's stack ignores city building defense when attacking, immune to defensive strikes · a quarter chance a turn to wear off · mages with Shadow II*

**What it does.** Since 2026-12-08 an aura (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): it is never cast. At the start of its owner's turn, after its units heal and their promotions expire, every caster that knows it gives its promotion to each unit of its owner on its tile that the spell would affect, until the next turn (`Game::player_sync_auras`, `unit/auras.rs`); a promotion from elsewhere is never taken back. The effect, as the spell gave it: Every unit in the caster's tile of a listed type (adept, animal, archer, beast,
disciple, melee, mounted, recon) that lacks it gains Shadowwalk: it ignores the defense of walls
and other buildings when it attacks a city (in a formation battle a city's building defense counts
only against a missile's strike; its bombard ignores the walls' bombard defense), and is immune to
defensive strikes. It has a 26%
chance to wear off each turn.

**Playing it well.** Nothing to cast: keep the caster in the stack that needs it, since every unit of yours on its tile at the start of your turn has it until your next turn. A Shadow II caster with an attack stack spares its attackers the defenders' defensive strikes that open a battle.

**AI: Partial.** Never cast, so `magic.rs`' and FfH's casting choices (through `unit_can_cast`) no longer reach it: the rules give the aura to our units that share a caster's tile, wherever the caster stands (a combat caster with the operation's stack, `magic::caster_target`; `magic::support_target` walks no caster to the units it would help, as it skips promotions that wear off or end when healed). The AI gets it through the sphere promotion, valued by `magic::spell_worth` only at its promotion's `ai_weight` / 10, since it adds no attack or defense.

### Shield of Faith (`SPELL_SHIELD_OF_FAITH`)
*Sphere spell (divine), Channeling II and Divine, caster of the Runes of Kilmorph · +10% attack, +30% defense and magic defense to the caster's stack · lasting · Stonewarden, Runekeeper*

**What it does.** Every unit in the caster's tile (adept, archer, disciple, melee, mounted, recon)
that lacks it gains Shield of Faith: +10% attack, +30% defense and +30% magic defense, until
dispelled.

**Playing it well.** A Kilmorph priest's permanent blessing: bless every garrison and the main army
once. Thirty percent defense is a strong garrison buff, free and lasting.

**AI: Valued.** `magic::understood`, Bless phase: before a strike 10% for each attacker (5 hit
points), at the end of the turn `magic::ours_worth` for every unit lacking it, and
`magic::caster_target` (`support_target`) walks the priest to garrisons and stacks without it. At
the end of the turn every unit counts 30% (a field unit takes the better of attack and defense).
`spell_worth` 145.

### Slow (`SPELL_SLOW`)
*Sphere spell, Ice I (with Channeling I) · Wonder's only, no unit casts it · range 1 · enemy units -1 move · resistable · adepts with Ice I; the Priest and High Priest of Winter*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Chill, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Each enemy unit within one tile that fails its resist roll gains Slow (-1 move,
a 31% chance each turn to wear off) and loses Hasted. A one-move unit slowed cannot move or attack
until it wears off.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Chill, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Snowfall (`SPELL_SNOWFALL`)
*Sphere spell, Ice III · range 1 · 40 cold damage to 80% · turns the land around to snow for 3 to 8 turns · archmages with Ice III*

**What it does.** On the map: every unit within one tile but the caster's own takes about 40 cold damage, never past 80%; no side is immune (a neutral hurt on its own land means war). Python (`spellSnowfall`): every land tile within one, the caster's included, that is not snow becomes snow for 3 to 8 turns, and fires there go out. In a formation battle it is also its caster's damage spell ("Battle spells" below): cold damage at 150% of a hit with a 50% splash, with each SPELL action.

**Playing it well.** The strongest damage spell of the spheres: next to an enemy city it nearly
kills every defender, and the temporary snow strips the yields of the tiles around it for several
turns. Keep your own units on the caster's tile, and remember it freezes your own tiles too.

**AI: Valued.** On the map, as Maelstrom was: `magic::expected_damage` on every unit in range (to the 80% cap), Soften phase, our units twice against, never when a neutral would be hurt; with the largest damage of any map sphere spell it usually wins the Soften phase. A caster outside an operation's stack also casts it in the start-of-turn barrage (`casting::barrage`, worth 10 or more). The snow is not counted. In battle the rules cast it. `spell_worth` 80.

### Spring (`SPELL_SPRING`)
*Sphere spell, Water I (with Channeling I) · desert to plains on the caster's tile · puts out fires around · adepts with Water I*

**What it does.** Python (`spellSpring`): the caster's tile turns from desert to plains (not on
flood plains; scrub is removed), and flames and smoke within one tile go out. It can be cast on a
desert, or anywhere a fire burns nearby. An AI caster may turn only its own desert, and the
Infernals never cast it (docs/AI_ONLY_RULES.md, A2).

**Playing it well.** Terraforming for desert starts: every desert tile a city works becomes a
1-food 1-production plains. Also the fire brigade against Blaze, Ring of Flames and forest fires.

**AI: Valued.** One of the Python spells `magic.rs` models (`Py::Spring`): on our desert tiles a
city can work it is worth a quarter of the yield gain as a turn of building value (about 87 on a
worked tile, 52 otherwise, `magic::terraform_value`); while such tiles exist one caster takes the
terraformer role (`casters.rs`) and `magic::terraform_target` walks it to the best of them. Putting out fires is not valued. `spell_worth` 20.

### Stoneskin (`SPELL_STONESKIN`)
*Sphere spell, Earth II · Wonder's only, no unit casts it · the caster gains Stoneskin: +20 defense, +3 first strikes, 50% elemental resistance · removed after combat · mages with Earth II*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Stone Ward, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: The caster gains Stoneskin: +20 defense, three first strikes (+6 speed in a formation battle),
and 50% resistance to cold, death, fire, holy, lightning, poison and unholy damage, until its next combat.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Stone Ward, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Summon Air Elemental (`SPELL_SUMMON_AIR_ELEMENTAL`)
*Sphere spell, Air III · bound summon: one Air Elemental in each of the caster's battles · archmages with Air III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Chain Lightning (150%, Volley) with that attack. The
summon (`UNIT_AIR_ELEMENTAL`; units.md has its whole sheet): HP 60, attack 50 +20 lightning, defense
50; flying, immune to lightning, +10 lightning per Air mana its owner has, and a win creates a
Lightning Elemental.

**Playing it well.** An Air Elemental is a second body in every battle its caster fights, at full
health each time, and it attacks in the caster's place, so what counts is its attack against the
caster's own. Keep the caster alive behind it, since the creature gets no orders once the caster
falls. It costs one of the squad's places: release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 140.

### Summon Aurealis (`SPELL_SUMMON_AUREALIS`)
*Sphere spell, Sun III · bound summon: one Aurealis in each of the caster's battles · archmages with Sun III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Solar Wrath (140%, splash). The summon (`UNIT_AUREALIS`;
units.md has its whole sheet): HP 60, attack 60, defense 60; +20 fire per Sun mana its owner has.

**Playing it well.** An Aurealis is a second body in every battle its caster fights, at full health
each time, and it attacks in the caster's place, so what counts is its attack against the caster's
own. Keep the caster alive behind it, since the creature gets no orders once the caster falls. It
costs one of the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 120.

### Summon Balor (`SPELL_SUMMON_BALOR`)
*Sphere spell (divine), Channeling III and Divine, caster of the Ashen Veil · bound summon: one Balor in each of the caster's battles · Profane*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it attacks with its own row's attack (a CLEAVE from the front
row). The summon (`UNIT_BALOR`; units.md has its whole sheet): HP 60, attack 70 +40 unholy, defense
30; a demon, resistant to fire, with Stigmata (a percent bonus of half the Armageddon counter).

**Playing it well.** A Balor is a second body in every battle its caster fights, at full health each
time, and it attacks in the caster's place, so what counts is its attack against the caster's own.
Keep the caster alive behind it, since the creature gets no orders once the caster falls. It costs
one of the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 200.

### Summon Djinn (`SPELL_SUMMON_DJINN`)
*Sphere spell, Metamagic III · bound summon: one Djinn in each of the caster's battles · archmages with Metamagic III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it attacks with its own row's attack. The summon (`UNIT_DJINN`;
units.md has its whole sheet): HP 60, attack 10, defense 10; +10 for every mana resource of every
kind its owner has (as fire, cold, lightning, death or unholy attack for the mana with a damage
type).

**Playing it well.** A Djinn is a second body in every battle its caster fights, at full health each
time, and it attacks in the caster's place, so what counts is its attack against the caster's own.
Keep the caster alive behind it, since the creature gets no orders once the caster falls. It costs
one of the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 20.

### Summon Earth Elemental (`SPELL_SUMMON_EARTH_ELEMENTAL`)
*Sphere spell, Earth III · bound summon: one Earth Elemental in each of the caster's battles · archmages with Earth III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it cleaves. The summon (`UNIT_EARTH_ELEMENTAL`; units.md has its
whole sheet): HP 90, attack 110, defense 110, a large unit; +10 attack and defense per Earth mana.

**Playing it well.** An Earth Elemental is a second body in every battle its caster fights, at full
health each time, and it attacks in the caster's place, so what counts is its attack against the
caster's own. Keep the caster alive behind it, since the creature gets no orders once the caster
falls. It costs two of the squad's places (a large unit): release it when the place is worth more to
a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 200.

### Summon Fire Elemental (`SPELL_SUMMON_FIRE_ELEMENTAL`)
*Sphere spell, Fire III · bound summon: one Fire Elemental in each of the caster's battles · archmages with Fire III, the Son of the Inferno*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Firestorm (150%, splash). The summon
(`UNIT_FIRE_ELEMENTAL`; units.md has its whole sheet): HP 60, attack 60 +30 fire, defense 60;
collateral damage (50, up to 4 units, to 30%), immune to fire, +10 fire per Fire mana.

**Playing it well.** A Fire Elemental is a second body in every battle its caster fights, at full
health each time, and it attacks in the caster's place, so what counts is its attack against the
caster's own. Keep the caster alive behind it, since the creature gets no orders once the caster
falls. It costs one of the squad's places: release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 200.

### Summon Host of the Einherjar (`SPELL_SUMMON_EINHERJAR`)
*Sphere spell, Law II · bound summon: one Host of the Einherjar in each of the caster's battles · mages with Law II*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it attacks with its own row's attack. The summon
(`UNIT_EINHERJAR`; units.md has its whole sheet): HP 60, attack 30 +20 holy, defense 30; an angel
and a disciple unit.

**Playing it well.** A Host of the Einherjar is a second body in every battle its caster fights, at
full health each time, and it attacks in the caster's place, so what counts is its attack against
the caster's own. Keep the caster alive behind it, since the creature gets no orders once the caster
falls. It costs one of the squad's places: release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 100.

### Summon Ice Elemental (`SPELL_SUMMON_ICE_ELEMENTAL`)
*Sphere spell, Ice II · bound summon: one Ice Elemental in each of the caster's battles · mages with Ice II*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Frost Lance (100%, Pierce). The summon
(`UNIT_ICE_ELEMENTAL`; units.md has its whole sheet): HP 60, attack 20 +20 cold, defense 20; immune
to cold, vulnerable to fire, +10 cold per Ice mana.

**Playing it well.** An Ice Elemental is a second body in every battle its caster fights, at full
health each time, and it attacks in the caster's place, so what counts is its attack against the
caster's own. Keep the caster alive behind it, since the creature gets no orders once the caster
falls. It costs one of the squad's places: release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 80.

### Summon Kraken (`SPELL_SUMMON_KRAKEN`)
*Sphere spell (divine), Channeling III and Divine, caster of the Octopus Overlords · a Kraken for good · next to water · one per such caster · Speaker*

**What it does.** Creates a permanent Kraken (`UNIT_KRAKEN`): a 17/17 sea unit with 4 moves and
stealth (the Hide ability). The caster must stand next to water; the rules allow as many Krakens as
the player has units able to cast it.

**Playing it well.** A free capital ship that out-fights anything afloat in its time: use it to sink
fleets and transports, hold sea lanes and escort invasions. Losing it costs a high priest's whole
investment, so do not throw it at cities.

**AI: Valued.** `magic::understood` (a summon): worth its attack rating / 10 x 10 (170, a ship's
strength 17) at the end of the turn while at war or with an enemy near the caster
(`magic::summon_value`), so a Speaker summons it. The Kraken is then a sea unit, which
`units::role_of` puts in the Naval role, played by the warships since 2026-11-11 (`warships::play`:
it attacks ships it beats, escorts, blockades and guards with the fleet; docs/NAVAL.md); its
stealth is not used. `spell_worth` 200.

### Summon Mistform (`SPELL_SUMMON_MISTFORM`)
*Sphere spell, Shadow III · bound summon: one Mistform in each of the caster's battles · archmages with Shadow III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it stabs any enemy. The summon (`UNIT_MISTFORM`; units.md has its
whole sheet): HP 60, attack 60, defense 60; invisible and of hidden nationality, +10 per Shadow
mana.

**Playing it well.** A Mistform is a second body in every battle its caster fights, at full health
each time, and it attacks in the caster's place, so what counts is its attack against the caster's
own. Keep the caster alive behind it, since the creature gets no orders once the caster falls. It
costs one of the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 120.

### Summon Pit Beast (`SPELL_SUMMON_PIT_BEAST`)
*Sphere spell, Entropy II · bound summon: one Pit Beast in each of the caster's battles · mages with Entropy II*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it attacks with its own row's attack (a CLEAVE from the front
row). The summon (`UNIT_PIT_BEAST`; units.md has its whole sheet): HP 90, attack 70 +10 unholy,
defense 60, a large unit; a demon and a beast.

**Playing it well.** A Pit Beast is a second body in every battle its caster fights, at full health
each time, and it attacks in the caster's place, so what counts is its attack against the caster's
own. Keep the caster alive behind it, since the creature gets no orders once the caster falls. It
costs two of the squad's places (a large unit): release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 160.

### Summon Sand Lion (`SPELL_SUMMON_SAND_LION`)
*Civilization spell of the spheres, Channeling II, Malakim arcane units · bound summon: one Sand Lion in each of the caster's battles · on desert or Burning Sands only*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it attacks with its own row's attack. It joins only while the
caster stands on desert or Burning Sands (`reqSandLion`). The summon (`UNIT_SAND_LION`; units.md has
its whole sheet): HP 60, attack 50 +10 fire, defense 50; +40% on desert, resistant to fire, with
Nomad.

**Playing it well.** A Sand Lion is a second body in every battle its caster fights on desert, at
full health each time, and it attacks in the caster's place. Any Channeling II Malakim caster has it
without choosing a sphere for it, so it fills in for spheres that give no creature. It costs one of
the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 120.

### Summon Spectre (`SPELL_SUMMON_SPECTRE`)
*Sphere spell, Death II · bound summon: one Spectre in each of the caster's battles · mages with Death II*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Death Grip (150%, one target). The summon
(`UNIT_SPECTRE`; units.md has its whole sheet): HP 60, attack 30, defense 30; undead, with Fear, +10
death per Death mana.

**Playing it well.** A Spectre is a second body in every battle its caster fights, at full health
each time, and it attacks in the caster's place, so what counts is its attack against the caster's
own. Keep the caster alive behind it, since the creature gets no orders once the caster falls. It
costs one of the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 60.

### Summon Tiger (`SPELL_SUMMON_TIGER`)
*Sphere spell (divine), Channeling II and Divine, caster of the Fellowship of Leaves · a Tiger for good · one per such caster · Priest of Leaves, Yvain*

**What it does.** Creates a permanent Tiger (`UNIT_TIGER`): an animal of attack and defense 40 with 2 moves, -25% city
attack and no fortifying; it cannot move on the turn it is summoned. As many Tigers as units able to cast it.

**Playing it well.** A free early fast unit for every Leaves priest: escort and picket duty,
barbarian hunting, finishing wounded units. Weak in cities and against walls.

**AI: Valued.** `magic::understood` (a summon): worth its attack rating (40) at the end of the turn
while at war or with an enemy near (`magic::summon_value`; a Summoner leader's also at peace while
its army is short, `traits::peace_summon`), never before a strike; the Tiger joins the army
(summoned with `UNITAI_ATTACK`), and the duel-order `campaign::strike` (where `military::forecast_on`
is off, only the barbarians) spends it early as a unit summoned for good (`magic::raised`). `spell_worth` 60.

### Summon Treant (`SPELL_SUMMON_TREANT`)
*Sphere spell (divine), Channeling III and Divine, caster of the Fellowship of Leaves · a Treant for good · in a Forest or Ancient Forest · one per such caster · High Priest of Leaves, Yvain*

**What it does.** Creates a permanent Treant (`UNIT_TREANT`): attack and defense 100, 90 HP, 1 move, an elemental with
Woodsman I and II, vulnerable to fire; the caster must stand in a Forest or an Ancient Forest.

**Playing it well.** A free tier-4 defender and attacker for forest empires: Treants hold forest
chokepoints and city tiles with forests, and Woodsman makes them fight best in woods. Keep fire
mages away from them.

**AI: Valued.** As Summon Tiger: 100 at the end of the turn at war, when the high priest happens to
stand in a forest (nothing walks it to one); the Treant joins the army as a unit summoned for good.
`spell_worth` 150.

### Summon Water Elemental (`SPELL_SUMMON_WATER_ELEMENTAL`)
*Sphere spell, Water III · bound summon: one Water Elemental in each of the caster's battles · archmages with Water III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Deluge (150%, Pierce). The summon
(`UNIT_WATER_ELEMENTAL`; units.md has its whole sheet): HP 60, attack 80, defense 80; Water Walking,
+10 cold per Water mana.

**Playing it well.** A Water Elemental is a second body in every battle its caster fights, at full
health each time, and it attacks in the caster's place, so what counts is its attack against the
caster's own. Keep the caster alive behind it, since the creature gets no orders once the caster
falls. It costs one of the squad's places: release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 160.

### Summon Wraith (`SPELL_SUMMON_WRAITH`)
*Sphere spell, Death III · bound summon: one Wraith in each of the caster's battles · archmages with Death III*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): it is never cast on
the map. A caster uses exactly one kind of summon, its strongest by default or the one bound on its
unit panel (Bind, Release). The summon is drawn standing with its caster, takes no orders on the
map, costs no upkeep and cannot be attacked apart from it. It stands in each of the caster's battles
at full health in a free place of its squad (the caster keeps a place for it; two bodies for the
caster of a leader with the Summoner trait). It has no turn of its own: each attack of the caster is
spent ordering every surviving creature to attack once, and the caster attacks itself again only
after the last has fallen. After the battle it leaves, and one that falls is gone until its owner's
next turn. On its caster's command it casts Finger of Death (200%, one target). The summon
(`UNIT_WRAITH`; units.md has its whole sheet): HP 60, attack 60 +30 death, defense 60; undead, with
Fear and Vile Touch, +10 death per Death mana.

**Playing it well.** A Wraith is a second body in every battle its caster fights, at full health
each time, and it attacks in the caster's place, so what counts is its attack against the caster's
own. Keep the caster alive behind it, since the creature gets no orders once the caster falls. It
costs one of the squad's places: release it when the place is worth more to a trained unit.

**AI: Valued.** No AI decision: the rules call its casters' bound summon (their strongest; the AI never binds or releases one) into their battles, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). The AI gets it through the sphere promotion, valued by `magic::spell_worth` at the summon's attack rating (20 a point of attack / 10, half again with collateral damage, at most 200). `spell_worth` 180.

### Treetop Defense (`SPELL_TREETOP_DEFENCE`)
*Sphere spell, Nature I (with Channeling I) · our units in the caster's forest become fully fortified · in a Forest or Ancient Forest · adepts with Nature I, Yvain, Druids*

**What it does.** Python (`spellTreetopDefence`): every unit of our team in the caster's tile is set
to five turns of fortification at once, the full fortify bonus (+25%); the caster must stand in a
Forest or an Ancient Forest.

**Playing it well.** Instant entrenchment: a stack that steps into a forest next to the enemy gets
its full fortify bonus on top of the forest's defense the same turn, instead of waiting turns. Cast
it the turn you take a forest position in the enemy's path.

**AI: Partial.** Not modelled by `magic.rs` (Python only); FfH's terms are its `ai_weight` 10, so a
Nature caster in a forest casts it whenever a unit of ours there is not fully fortified
(`casting::treetop_wasted`) and nothing scores more than 10, enemy near or not, and nothing leads stacks into forests for it. `spell_worth` 0; the AI values Nature I by Thornlash, its
battle spell (80).

### Trust (`SPELL_TRUST`)
*Sphere spell, Spirit III · once a game · archmages with Spirit III · +2 attitude from every AI leader towards you*

**What it does.** Python (`spellTrust`): sets the player's Trust feat; it can be cast once a game
and never by the barbarians. The feat raises every other leader's attitude towards the caster's
owner: ffh-ai adds +2 to its relation score (`diplomacy::relation_parts`, shown as "the Trust
spell" among the reasons on the diplomacy screen), one attitude step (Cautious to Pleased, Pleased
to Friendly), as FfH's C++ AI added +4 on its own scale (`AI_getTrustAttitude`). Until
2026-10-23 nothing in this game read the feat, so the spell did nothing.

**Playing it well.** Cast it as soon as an archmage has Spirit III: it is permanent and covers
every leader at once, so it eases trades, open borders and peace with the AIs, and a cautious
leader does not pick a civilization it likes this much as a war target (the AI's war targets and
deal acceptance read the same relation). Worth most to
a civilization whose alignment or religion makes its neighbours wary.

**AI: Valued.** Not modelled by `magic.rs`; FfH's terms are its `ai_weight` 300, so a Spirit III
caster casts it at its first end of turn, which is the right call for a permanent once-a-game
effect (that turn its 300 also blocks the caster's casts before a strike). `spell_worth` 0; the AI values Spirit III by Exaltation, its battle spell (80).

### Tsunami (`SPELL_TSUNAMI`)
*Sphere spell (divine), Channeling II and Divine, caster of the Octopus Overlords · range 2 · 30 cold damage to 75% near water, wrecks improvements · next to water · no `allow_ai` · Cultist*

**What it does.** Python (`spellTsunami`): every unit on a tile within two that is water or next to
water (not the caster's tile) takes 30 cold damage to 75%, ours included, and each improvement there
that is not permanent has a 26% chance to be destroyed. It can be cast only next to water and
declares war on neutrals it hurts on their land.

**Playing it well.** A coastal devastation spell for the Overlords: strike a harbour city's garrison
and the fishing boats, towns and mines along the shore; mind your own ships.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (it reaches the AI only through Wonder's
random casts). `spell_worth` 0.

### Unyielding Order (`SPELL_UNYIELDING_ORDER`)
*Sphere spell (divine), Channeling III and Divine, caster of the Order · creates Unyielding Order in our city · lost when the caster leaves · Prior, Sphener*

**What it does.** Creates the Unyielding Order building in the caster's city (our own, inside our
borders): no unhappiness, -100% maintenance. Python
(`spellUnyieldingOrder`): it also ends the city's revolt timer and its hurry
anger. Removed when no unit there knows it; a caster that cannot act for a while keeps it.

**Playing it well.** The fix for a conquered, rioting or overgrown city: park a Prior there and its
unhappiness and upkeep vanish, so it can grow past its happy cap and work every tile. Best in the
biggest city with the worst happiness.

**AI: Partial.** `magic::understood` (a building): worth a quarter of its generic value at the end of
the turn, which reads the end of unhappiness and the maintenance saved
(`production::generic_building_value`); the Python (the end of the revolt, the hurry anger) is not
valued. `magic::upkeep_value` keeps the caster in the city once it is built, for what the city would
lose without it. Priors come only by upgrade. `spell_worth` 40.

### Valor (`SPELL_VALOR`)
*Sphere spell, Law III · Wonder's only, no unit casts it · lasting blessing of the caster's stack: +1 experience per kill, +10% spell resistance · archmages with Law III*

**What it does.** Since 2026-12-08 Wonder's only (the owner's decision; docs/PORTING.md, "Spells without micromanagement"): a battle charm or hex replaced it (Aegis, "Battle spells" below), so no unit casts it (`wonder_only`; `unit_can_cast` refuses it), and the map's Wonder still does when its roll draws it. The effect: Every living unit in the caster's tile (adept, archer, disciple, melee, mounted,
recon) that lacks it gains Valor until dispelled: one extra experience point from every kill and
+10% resistance to spells.

**Playing it well.** Nothing to plan: it comes only from a Wonder cast on the map. Its sphere's battle spell, Aegis, does its job in a battle.

**AI: Not an AI choice.** No unit of any player can cast it; `magic::spell_worth` values it at 0 (`wonder_outcome`, the field the data's `wonder_only` sets), and no caster moves to the units it would bless (`magic::could_cast`), so it adds nothing to its sphere promotion. A Chaos III caster's Wonder may cast it.

### Vitalize (`SPELL_VITALIZE`)
*Sphere spell, Nature III · improves the terrain of the caster's tile · on our own land · archmages with Nature III*

**What it does.** Python (`spellVitalize`): on our own land tile (not water or Sea Ice, and
only on the four terrains it changes), snow becomes tundra, tundra or desert become plains (scrub removed), and plains
become grassland.

**Playing it well.** Late terraforming: turn the snow and tundra of a cold start into farmland over
a few casts, or plains into grassland for cottages. Mind the production plains lose.

**AI: Valued.** One of the Python spells `magic.rs` models (`Py::Vitalize`): on a tile one of our cities
can work it is worth a quarter of the yield gain as a turn of building value, plus its `ai_weight` 10,
and the terraformer role (`casters.rs`, `magic::terraform_target`) walks the archmage to the tiles
that gain 15 or more (snow, tundra, desert; not the Illians' snow, which feeds them more than tundra); plains to grassland (food for production) is worth 12 and is cast only where it stands.
A temporary terrain (The Deepening, a Snowfall) counts nothing here, nor for Scorch and Spring: the
real one comes back by itself. `spell_worth` 40.

### Wall of Stone (`SPELL_WALL_OF_STONE`)
*Sphere spell, Earth I (with Channeling I) · creates a Wall of Stone in the city · lost when the caster leaves · adepts with Earth I, Corlindale*

**What it does.** Creates the Wall of Stone building in the caster's city, removed when no unit in
the city knows it (a caster that cannot act for a while keeps it): +25% city defense, which grows the city's guards and counts against a
missile's strike in a formation battle, -25% damage to the city's guards and soldiers from bombardment, and Wall
Guards (rank 4) for the city's squad, a type that changes only while the city is not besieged
(docs/SIEGES.md).

**Playing it well.** Instant walls for a threatened city: an Earth adept in the garrison raises
them before the siege comes (the guards' growth counts at once, the Wall Guards only once the city
is not besieged) and keeps them by staying. Worth having in every border city at war.

**AI: Valued.** `magic::understood` (a building), worth a quarter of the building's generic value
(`production::building_value`): the guard upgrade, 35 a rank for each guard place, doubled in a city
exposed to enemies, barbarians or rivals, plus the 25 defense / 2, six times over with enemies
within three tiles (`magic::city_spell_threat`). In a city without Walls that is well over 15, so
`magic::caster_target` (`support_target`) walks an Earth adept there, and a city mage (`casters.rs`)
stays to keep them; in a city that already has Wall Guards only the defense counts (3, or 18 under
threat). `spell_worth` 40.

### Water Walking (`SPELL_WATER_WALKING`)
*Sphere spell, Water II · the caster can walk on water · lasting · mages with Water II*

**What it does.** The caster gains Water Walking for good (it cannot be dispelled): it moves over
water tiles, and suffers no penalty attacking from the sea or across a river.

**Playing it well.** Freedom of movement for the mage: cross straits and lakes without transports,
reach islands and strike coastal cities from the water. Cast it once and forget it.

**AI: Partial.** `magic::understood`: at the end of the turn a tenth of the weight (10), so a Water II
mage casts it once when nothing better is on offer; the AI's movement then uses it, since
`reach::Flood` asks the rules where the unit can go, but nothing plans a crossing for it.
`spell_worth` 10.

### Wither (`SPELL_WITHER`)
*Sphere spell, Entropy III · battle spell: hex, enemy side, +20% damage taken, -10 accuracy · cast only in a formation battle · archmages with Entropy III*

**What it does.** Since 2026-11-06 (the owner's decision) a battle hex ("Battle spells" below;
docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives every
enemy on the field +20% damage taken and -10 accuracy for the battle. No unit casts it on the map;
FFH2's death damage and Withered survive only where the Infernal Grimoire or a Wonder on the map
casts it.

**Playing it well.** The Entropy III caster's opening hex: every hit its side lands that battle does a fifth more, which pays most against a full enemy squad. A caster casts one charm or hex a battle, the highest tier's, so it wins over a lower sphere's.

**AI: Valued.** Cast by the rules in its caster's battles; it counts in the AI's choice of Entropy at `magic::spell_worth`'s flat 80 for a battle spell (`BATTLE_SPELL_WORTH`).

### Wonder (`SPELL_WONDER`)
*Sphere spell, Chaos III · 3 to 5 random effects · archmages with Chaos III*

**What it does.** On the map, Python (`spellWonder`): 3 to 5 draws from 67 effects, most of them another spell cast on the spot without its requirements (Blaze, Bless, Blinding Light, Charm Person, Maelstrom, Earthquake, Fireball, every elemental summon, Tsunami, Snowfall...), some unique: a Kraken, Tiger, Treant or Spiderkin for a turn, Penguins or Mushrooms on the tile, hell terrain spread (not under No Hell Terrain) or cleansed around, the caster losing its race. Its damage spells hit our own and neutral units, and Earthquake, Scorch or a neutral hurt on its land can declare war. Since 2026-12-08 the sphere buffs a battle charm replaced (Enchanted Blade, Rust, Blur, Slow and the rest) are Wonder's only: no unit casts them, the map's Wonder still does. In a formation battle (since 2026-11-06, the owner's request) it is its caster's damage spell, before any other: each SPELL action rolls one of ten outcomes by weight ("Battle spells" below, the `SPELL_WONDER_*` entries): damage (Starfall, Thunderclap, Smite), a heal (Renewal), a charm or hex (Blessing, Sanctuary, Doom, Time Warp), Backfire or nothing (Butterflies).

**Playing it well.** A gamble for a Chaos archmage in the middle of an enemy army, where most
outcomes hurt them: cast it inside enemy territory, away from your own units and from neighbours at
peace.

**AI: Partial.** On the map it is not modelled by `magic.rs` (Python only); FfH's terms are its `ai_weight` 300, more than any ordinary value, so a Chaos III archmage casts it at the end of every turn, near our own units or not. Since 2026-12-23 it waits where one of the drawn spells could start a war we have not planned (`casting::unplanned_war`: a neutral's unit on its land within reach, its city or improvement next to the caster, its tile). Where it would cast it, that 300 is also its end-of-turn reserve in `magic::cast_phases`, so such a caster casts nothing before a strike. In battle the rules roll it. `magic::spell_worth` gives it at least a battle spell's 80.

## Battle spells

Cast only in a formation battle, never on the map (`battle_only`; `unit_can_cast` refuses it). They
are this game's (the owner's decisions, 2026-11-05 and 2026-11-06). Since 2026-12-20 a chosen sphere
gives at most one battle effect at each tier, its creatures and Chaos II's mutation included; some
tiers give none and leave the sphere to its map spells. The table by sphere is in
docs/ENGAGEMENTS.md, "Battle spells".

What a caster casts by itself (`Game::unit_battle_spells`):

- its **damage spell**, with every SPELL action, in place of its strikes and shots: of those it knows, a Wonder first, then the most output (`GameData::battle_spell_output`);
- its strongest **heal**, in place of the damage spell when an ally is missing at least half of it;
- one **charm or hex** as the battle opens, for no action: the highest sphere tier first, then the lower id, and only of a tier no lower than its damage spell's.

A caster with a bound creature spends those SPELL actions ordering the creature to attack instead,
until it has fallen. The strong attacks of the creatures (Chain Lightning, Death Grip, Deluge,
Finger of Death, Firestorm, Frost Lance, Solar Wrath) are the creatures' own, not their caster's. An
archmage with Fire III and Law III opens with Aegis, orders its Fire Elemental to cast Firestorm,
and casts Fireball itself once the elemental has fallen.

A percentage of damage dealt or taken multiplies each hit before armor; accuracy, evasion, crit and
speed are points (speed orders the passes). A caster with magic and no damage spell casts the magic
bolt (60%, one target). The map spells that only dealt damage are battle spells too (Fireball,
Maelstrom, Wither, Contagion, Crown of Brilliance; their entries are above and below). Snowfall and
Ring of Flames stay map spells with battle damage as well. Wonder's outcomes (`SPELL_WONDER_*`) are
battle-only spells no unit knows: each Wonder cast in a battle rolls one by weight.

A unit of magic 0 that knows a battle spell casts one of them once as its **innate spell** as the
battle opens, for no action (since 2026-12-10): the highest tier, a charm or hex before a damage
spell before a heal, then the lower id. A damage spell is cast with a magic of 15% of its attack
times 10 (`ENGAGEMENT_INNATE_MAGIC_PERCENT`). So Bambur opens with Keen Edge, Mardero with Corrode,
a Priest of Winter with Chill, Luridus with Crown of Brilliance, a Firebow with Firebolt and a
Radiant Guard with Sunburst.

How the AI uses them: there is nothing to decide in a battle; the rules cast them for every player.
The AI's part is getting them. `magic::spell_worth` gives every battle spell a caster can cast
itself a flat 80 (`BATTLE_SPELL_WORTH`, the old Fireball missile's worth), whatever its power,
pattern or charm, and `magic::promotion_value` values a sphere by the best worth of what it opens
now and next. A caster that knows one counts as a combat caster that marches with the operation's
stack (`magic::combat_caster`, `magic::strike_target`). The card promotions that change a caster's
battle spells are valued apart (`cards_battle_magic::promotion_value`).

### Aegis (`SPELL_AEGIS`)
*Battle spell, Law III · charm: own side, -20% damage taken · cast only in a formation battle*

**What it does.** A Law III charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own side on the field -20% damage taken for the battle. Never cast on the map.

**Playing it well.** It reaches every unit of the side on the field as it is cast, so it pays most in a full squad.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Law at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Battle Hymn (`SPELL_BATTLE_HYMN`)
*Battle spell, taught by a card only · charm: own side, +5% damage dealt, +10 accuracy · cast only in a formation battle*

**What it does.** A charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action,
the caster gives its own side on the field +5% damage dealt and +10 accuracy for the battle. Never
cast on the map. Since 2026-12-20 no sphere gives it (`taught_only`); a unit knows it only when a
promotion or its own row teaches it: today the Homunculus, whose one spell is chosen when it is
trained (the Homunculus Vats card, `data/json/cards/sage_homunculus_vats.jsonc`).

**Playing it well.** It reaches every unit of the side on the field as it is cast, so it pays most in a full squad.

**AI: Valued.** The rules cast it. A Homunculus's spell is chosen by
`cards_battle_magic::promotion_value`, where any charm or hex adds 60 and any heal 70.

### Bramble Snare (`SPELL_BRAMBLE_SNARE`)
*Battle spell, taught by nothing today · hex: enemy front row, +15% damage taken, -20 evasion, -4 speed · cast only in a formation battle*

**What it does.** A hex, cast as the battle opens: the enemy front row takes 15% more damage and has
-20 evasion and -4 speed for the battle. Since 2026-12-20 it is `taught_only`: no sphere gives it,
and no unit, promotion or card teaches it, so no unit in the game knows it.

**Playing it well.** Nothing to plan: no unit can have it.

**AI: Not an AI choice.** No unit of any player knows it.

### Chain Lightning (`SPELL_CHAIN_LIGHTNING`)
*Battle spell of the Air Elemental, the summon of Air III · lightning damage, power 150, Volley · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Air III caster spends an attack to
command its bound Air Elemental (`unit_prereq` `UNIT_AIR_ELEMENTAL`), the creature hits the backmost
unit of an enemy lane for lightning damage at 150% of a hit, with Volley: the backmost unit of each
lane beside the target's at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** The strongest Volley: against a full formation each command hits three lanes'
back units, which is where the enemy's archers and casters stand.

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Air partly for the creature (Summon Air Elemental, above).

### Chill (`SPELL_CHILL`)
*Battle spell, Ice I · hex: enemy front row, +5% damage taken, -15 evasion, -3 speed · cast only in a formation battle*

**What it does.** An Ice I hex (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives the enemy front row on the field +5% damage taken, -15 evasion and -3 speed for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It weakens only the enemy's front row as the battle opens: the units your strikers reach first.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Ice at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Confusion (`SPELL_CONFUSION`)
*Battle spell, Mind III · hex: enemy side, -20 accuracy, -3 speed · cast only in a formation battle*

**What it does.** A Mind III hex (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives the enemy side on the field -20 accuracy and -3 speed for the battle. Never cast on the map.

**Playing it well.** It weakens every enemy on the field as the battle opens, whoever your units reach.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Mind at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Corrode (`SPELL_CORRODE`)
*Battle spell, Entropy I · hex: enemy front row, +20% damage taken · cast only in a formation battle*

**What it does.** An Entropy I hex (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives the enemy front row on the field +20% damage taken for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It weakens only the enemy's front row as the battle opens: the units your strikers reach first.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Entropy at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Daze (`SPELL_DAZE`)
*Battle spell, Mind I · hex: enemy side, -10 accuracy · cast only in a formation battle*

**What it does.** A Mind I hex (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives the enemy side on the field -10 accuracy for the battle. Never cast on the map.

**Playing it well.** It weakens every enemy on the field as the battle opens, whoever your units reach.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Mind at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Death Grip (`SPELL_DEATH_GRIP`)
*Battle spell of the Spectre, the summon of Death II · death damage, power 150, one target · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Death II caster spends an attack to
command its bound Spectre (`unit_prereq` `UNIT_SPECTRE`), the creature hits the backmost unit of an
enemy lane for death damage at 150% of a hit, one target; it never misses or crits. Never cast on
the map. The Lich Prince (the Rite of the Necropolis card) has it as its own damage spell
(`battle_spell`).

**Playing it well.** A heavy hit on one back-row unit; keep it for living enemies (undead and golems
resist death).

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Death partly for the creature (Summon Spectre, above).

### Deluge (`SPELL_DELUGE`)
*Battle spell of the Water Elemental, the summon of Water III · physical damage, power 150, Pierce · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Water III caster spends an attack to
command its bound Water Elemental (`unit_prereq` `UNIT_WATER_ELEMENTAL`), the creature hits the
backmost unit of an enemy lane for physical damage at 150% of a hit, with Pierce: every other unit
in the target's lane at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** The Water line's end: 150% with Pierce along the target's lane, physical
damage.

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Water partly for the creature (Summon Water Elemental, above).

### Disjunction (`SPELL_DISJUNCTION`)
*Battle spell, Metamagic II · hex: enemy side, -20% damage dealt · cast only in a formation battle*

**What it does.** A Metamagic II hex (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at
no action, the caster gives the enemy side on the field -20% damage dealt for the battle. Never cast
on the map.

**Playing it well.** It weakens every enemy on the field as the battle opens, whoever your units reach.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see
the section's opening). It counts in the AI's choice of Metamagic at `magic::spell_worth`'s flat 80
(`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Exaltation (`SPELL_EXALTATION`)
*Battle spell, Spirit III · charm: own side, +10% damage dealt, +20 accuracy, +30 crit · cast only in a formation battle*

**What it does.** A Spirit III charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own side on the field +10% damage dealt, +20 accuracy and +30 crit for the battle. Never cast on the map.

**Playing it well.** It reaches every unit of the side on the field as it is cast, so it pays most in a full squad.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Spirit at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Finger of Death (`SPELL_FINGER_OF_DEATH`)
*Battle spell of the Wraith, the summon of Death III · death damage, power 200, one target · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Death III caster spends an attack to
command its bound Wraith (`unit_prereq` `UNIT_WRAITH`), the creature hits the backmost unit of an
enemy lane for death damage at 200% of a hit, one target; it never misses or crits. Never cast on
the map.

**Playing it well.** The heaviest single hit a sphere gives (200%): it kills a hurt back-row unit
outright; useless against death-immune undead.

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Death partly for the creature (Summon Wraith, above).

### Firebolt (`SPELL_FIREBOLT`)
*Battle spell, Fire I · fire damage, power 120, one target · cast only in a formation battle*

**What it does.** The Fire I caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for fire damage at 120% of a hit (the caster's magic against the target's magic defence, less the target's fire resistance), one target; it never misses or crits. Never cast on the map.

**Playing it well.** Double the magic bolt on one target: an early mage's best answer to a single
strong back-row unit. Fire II's Fireball replaces it once known (its splash outputs more).

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Fire at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Firestorm (`SPELL_FIRESTORM`)
*Battle spell of the Fire Elemental, the summon of Fire III · fire damage, power 150, splash · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Fire III caster spends an attack to
command its bound Fire Elemental (`unit_prereq` `UNIT_FIRE_ELEMENTAL`), the creature hits the
backmost unit of an enemy lane for fire damage at 150% of a hit, with a 50% splash on the target's
neighbours (beside it in its row, in front and behind in its lane); it never misses or crits. Never
cast on the map.

**Playing it well.** The Fire line's end: 150% with a splash, the best damage spell against a packed
formation. Keep the elemental alive: once it falls its caster is back to Fireball.

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Fire partly for the creature (Summon Fire Elemental, above).

### Flare (`SPELL_FLARE`)
*Battle spell, Sun I · holy damage, power 120, one target · cast only in a formation battle*

**What it does.** The Sun I caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for holy damage at 120% of a hit (the caster's magic against the target's magic defence, less the target's holy resistance), one target; it never misses or crits. Never cast on the map.

**Playing it well.** Holy damage on one target: strong against demons and undead that resist fire and cold less well than holy (check the target's resistances).

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Sun at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Frost Lance (`SPELL_FROST_LANCE`)
*Battle spell of the Ice Elemental, the summon of Ice II · cold damage, power 100, Pierce · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Ice II caster spends an attack to
command its bound Ice Elemental (`unit_prereq` `UNIT_ICE_ELEMENTAL`), the creature hits the backmost
unit of an enemy lane for cold damage at 100% of a hit, with Pierce: every other unit in the
target's lane at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** Pierce: each command also hits every other unit in the target's lane, so it
reaches the front units shielding the back one.

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Ice partly for the creature (Summon Ice Elemental, above).

### Grave Touch (`SPELL_GRAVE_TOUCH`)
*Battle spell, taught by a card only · death damage, power 120, one target · cast only in a formation battle*

**What it does.** A damage spell: each of its caster's SPELL actions hits the backmost unit of an
enemy lane for death damage at 120% of a hit (the caster's magic against the target's magic defence,
less the target's death resistance), one target; it never misses or crits. Never cast on the map.
Since 2026-12-20 no sphere gives it (`taught_only`); a unit knows it only when a promotion or its
own row teaches it: the Homunculus, whose one spell is chosen when it is trained (the Homunculus
Vats card), and the Spellsword card, whose melee units of level 3 or more cast it in place of their
first strike with half their attack as magic.

**Playing it well.** Death damage on one target; living units without death resistance take it in full, undead resist it.

**AI: Valued.** The rules cast it. Both cards' choices are valued by
`cards_battle_magic::promotion_value`, from the spell's battle output.

### Healing Light (`SPELL_HEALING_LIGHT`)
*Battle spell, Life II · heal 80, Sweep · cast only in a formation battle*

**What it does.** The Life II caster's heal in a formation battle: a SPELL action is cast as this heal, in place of the caster's damage spell, when an ally on the field is missing at least half of it; it heals the most hurt ally (itself included) 80% of a hit and every other hurt ally in that unit's row for 50% of the heal (Sweep). A caster knows its strongest heal. Never cast on the map.

**Playing it well.** Put the Life caster behind a full front row: one cast heals the most hurt unit and the others hurt in its row.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Life at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Hold the Line (`SPELL_HOLD_THE_LINE`)
*Battle spell, Law I · charm: own front row, -15% damage taken · cast only in a formation battle*

**What it does.** A Law I charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own front row on the field -15% damage taken for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It helps only the front row (row 0 as the battle opens), so put the units that strike from the front there; the sphere's tier-III charm reaches the whole side.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Law at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Keen Edge (`SPELL_KEEN_EDGE`)
*Battle spell, Enchantment I · charm: own front row, +20% damage dealt · cast only in a formation battle*

**What it does.** An Enchantment I charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own front row on the field +20% damage dealt for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It helps only the front row (row 0 as the battle opens), so put the units that strike from the front there; the sphere's tier-III charm reaches the whole side.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Enchantment at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Mend (`SPELL_MEND`)
*Battle spell, Life I · heal 68 · cast only in a formation battle*

**What it does.** The Life I caster's heal in a formation battle: a SPELL action is cast as this heal, in place of the caster's damage spell, when an ally on the field is missing at least half of it; it heals the most hurt ally (itself included) 68% of a hit. A caster knows its strongest heal. Never cast on the map.

**Playing it well.** A single heal of 68%: it keeps one front-line unit standing; Life II's Healing Light also heals the rest of its row.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Life at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Nightfall (`SPELL_NIGHTFALL`)
*Battle spell, taught by nothing today · charm: own side, -10% damage taken, +25 evasion · cast only in a formation battle*

**What it does.** A charm, cast as the battle opens: its own side takes 10% less damage and has +25
evasion for the battle. Since 2026-12-20 it is `taught_only`: no sphere gives it, and no unit,
promotion or card teaches it, so no unit in the game knows it.

**Playing it well.** Nothing to plan: no unit can have it.

**AI: Not an AI choice.** No unit of any player knows it.

### Quake (`SPELL_QUAKE`)
*Battle spell, taught by nothing today · hex: enemy side, +10% damage taken, -20 evasion, -3 speed · cast only in a formation battle*

**What it does.** A hex, cast as the battle opens: the enemy side takes 10% more damage and has -20
evasion and -3 speed for the battle. Since 2026-12-20 it is `taught_only`: no sphere gives it, and
no unit, promotion or card teaches it, so no unit in the game knows it.

**Playing it well.** Nothing to plan: no unit can have it.

**AI: Not an AI choice.** No unit of any player knows it.

### Quicken (`SPELL_QUICKEN`)
*Battle spell, Body I · charm: own front row, +10 evasion, +5 speed · cast only in a formation battle*

**What it does.** A Body I charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own front row on the field +10 evasion and +5 speed for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It helps only the front row (row 0 as the battle opens), so put the units that strike from the front there; the sphere's tier-III charm reaches the whole side.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Body at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Restoration (`SPELL_RESTORATION`)
*Battle spell, Life III · heal 130, Sweep · cast only in a formation battle*

**What it does.** The Life III caster's heal in a formation battle: a SPELL action is cast as this heal, in place of the caster's damage spell, when an ally on the field is missing at least half of it; it heals the most hurt ally (itself included) 130% of a hit and every other hurt ally in that unit's row for 50% of the heal (Sweep). A caster knows its strongest heal. Never cast on the map.

**Playing it well.** The strongest heal (130% with Sweep): a Life III caster can keep a squad's front row standing through a battle against a stronger force.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Life at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Runeblades (`SPELL_RUNEBLADES`)
*Battle spell, Enchantment III · charm: own side, +35% damage dealt · cast only in a formation battle*

**What it does.** An Enchantment III charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own side on the field +35% damage dealt for the battle. Never cast on the map.

**Playing it well.** It reaches every unit of the side on the field as it is cast, so it pays most in a full squad.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Enchantment at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Shadow Veil (`SPELL_SHADOW_VEIL`)
*Battle spell, Shadow I · charm: own front row, +15 evasion · cast only in a formation battle*

**What it does.** A Shadow I charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own front row on the field +15 evasion for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It helps only the front row (row 0 as the battle opens), so put the units that
strike from the front there. Shadow III adds the Mistform, not a stronger charm, so a pure Shadow
caster keeps this one.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Shadow at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Shock (`SPELL_SHOCK`)
*Battle spell, Air I · lightning damage, power 80, Volley · cast only in a formation battle*

**What it does.** The Air I caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for lightning damage at 80% of a hit (the caster's magic against the target's magic defence, less the target's lightning resistance), with Volley: the backmost unit of each lane beside the target's at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** The weakest damage spell (80%), but each cast also reaches the next lanes: it outdoes the magic bolt (60%, one target) against a full formation, less so against one or two units.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Air at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Solar Wrath (`SPELL_SOLAR_WRATH`)
*Battle spell of the Aurealis, the summon of Sun III · holy damage, power 140, splash · cast only in a formation battle*

**What it does.** Since 2026-12-20 the creature's attack, not a spell of its caster
(docs/ENGAGEMENTS.md, "Battle spells" and "Summons"): when a Sun III caster spends an attack to
command its bound Aurealis (`unit_prereq` `UNIT_AUREALIS`), the creature hits the backmost unit of
an enemy lane for holy damage at 140% of a hit, with a 50% splash on the target's neighbours (beside
it in its row, in front and behind in its lane); it never misses or crits. Never cast on the map.

**Playing it well.** Holy damage with a splash: the best spell against a massed undead or demon
army.

**AI: Not an AI choice.** The rules cast it on the caster's command. `magic::spell_worth` counts
nothing for it, since no caster can cast it itself (`could_cast`); the AI chooses Sun partly for the creature (Summon Aurealis, above).

### Stone Ward (`SPELL_STONESKIN_WARD`)
*Battle spell, Earth II · charm: own front row, -25% damage taken · cast only in a formation battle*

**What it does.** An Earth II charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own front row on the field -25% damage taken for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It helps only the front row (row 0 as the battle opens), so put the units that
strike from the front there.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Earth at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Sunburst (`SPELL_SUNBURST`)
*Battle spell, Sun II · holy damage, power 100, Volley · cast only in a formation battle*

**What it does.** The Sun II caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for holy damage at 100% of a hit (the caster's magic against the target's magic defence, less the target's holy resistance), with Volley: the backmost unit of each lane beside the target's at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** The Sun line's Volley; against undead and demon squads it is the Sun mage's
main weapon, and the archmage's again once its Aurealis has fallen.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Sun at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Surge (`SPELL_SURGE`)
*Battle spell, Body III · charm: own side, +20 evasion, +6 speed · cast only in a formation battle*

**What it does.** A Body III charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own side on the field +20 evasion and +6 speed for the battle. Never cast on the map.

**Playing it well.** It reaches every unit of the side on the field as it is cast, so it pays most in a full squad.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Body at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Thornlash (`SPELL_THORNLASH`)
*Battle spell, Nature I · poison damage, power 120, one target · cast only in a formation battle*

**What it does.** The Nature I caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for poison damage at 120% of a hit (the caster's magic against the target's magic defence, less the target's poison resistance), one target; it never misses or crits. Never cast on the map.

**Playing it well.** Poison on one target: good against living units, wasted on undead and golems (immune to poison).

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Nature at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Tidal Surge (`SPELL_TIDAL_SURGE`)
*Battle spell, Water II · physical damage, power 90, Pierce · cast only in a formation battle*

**What it does.** The Water II caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for physical damage at 90% of a hit (the caster's magic against the target's magic defence, less the target's physical resistance), with Pierce: every other unit in the target's lane at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** As Wave, stronger: physical, so plate-armored units shrug off part of it.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Water at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Tremor (`SPELL_TREMOR`)
*Battle spell, Earth I · hex: enemy front row, +5% damage taken, -15 evasion, -2 speed · cast only in a formation battle*

**What it does.** An Earth I hex (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives the enemy front row on the field +5% damage taken, -15 evasion and -2 speed for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It weakens only the enemy's front row as the battle opens: the units your strikers reach first.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Earth at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Ward (`SPELL_WARD`)
*Battle spell, Metamagic I · charm: own side, -10% damage taken · cast only in a formation battle*

**What it does.** A Metamagic I charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own side on the field -10% damage taken for the battle. Never cast on the map.

**Playing it well.** It reaches every unit of the side on the field as it is cast, so it pays most in a full squad.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Metamagic at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Wave (`SPELL_WAVE`)
*Battle spell, Water I · physical damage, power 70, Pierce · cast only in a formation battle*

**What it does.** The Water I caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for physical damage at 70% of a hit (the caster's magic against the target's magic defence, less the target's physical resistance), with Pierce: every other unit in the target's lane at 50% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** Physical damage (armor cuts it) at 70% with Pierce: weak alone, but it reaches a whole lane.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Water at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Wild Edge (`SPELL_WILD_EDGE`)
*Battle spell, Chaos I · charm: own front row, +35 crit · cast only in a formation battle*

**What it does.** A Chaos I charm (docs/ENGAGEMENTS.md, "Battle spells"): as the battle opens, at no action, the caster gives its own front row on the field +35 crit for the battle (the front row as it stands then). Never cast on the map.

**Playing it well.** It helps only the front row (row 0 as the battle opens), so put the units that
strike from the front there.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Chaos at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

### Wonder: Backfire (`SPELL_WONDER_BACKFIRE`)
*Wonder outcome, weight 1 in 18 · charm: own side, -15 accuracy · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (1 in 18): a charm cast as the caster's own, on its own side on the field as it is cast, for the rest of the battle: -15 accuracy. No unit knows it (`wonder_outcome`).

**Playing it well.** The roll's one bad outcome for the caster's own side (1 in 18): accept it as Wonder's cost.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Blessing (`SPELL_WONDER_BLESSING`)
*Wonder outcome, weight 2 in 18 · charm: own side, +20% damage dealt, +10 accuracy · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (2 in 18): a charm cast as the caster's own, on its own side on the field as it is cast, for the rest of the battle: +20% damage dealt and +10 accuracy. No unit knows it (`wonder_outcome`).

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Butterflies (`SPELL_WONDER_BUTTERFLIES`)
*Wonder outcome, weight 1 in 18 · charm: own side, nothing · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (1 in 18): nothing happens; the battle log names it. No unit knows it (`wonder_outcome`).

**Playing it well.** A wasted cast (1 in 18); Wonder's other outcomes make up for it.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Doom (`SPELL_WONDER_DOOM`)
*Wonder outcome, weight 2 in 18 · hex: enemy side, +20% damage taken, -10 evasion · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (2 in 18): a hex cast as the caster's own, on the enemy side on the field as it is cast, for the rest of the battle: +20% damage taken and -10 evasion. No unit knows it (`wonder_outcome`).

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Renewal (`SPELL_WONDER_RENEWAL`)
*Wonder outcome, weight 2 in 18 · heal 120, Sweep · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (2 in 18): a heal of 120% of a hit on the most hurt ally on the field and every other hurt ally in that unit's row for 50% of the heal (Sweep); with no ally hurt it does nothing. No unit knows it (`wonder_outcome`).

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Sanctuary (`SPELL_WONDER_SANCTUARY`)
*Wonder outcome, weight 2 in 18 · charm: own side, -20% damage taken · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (2 in 18): a charm cast as the caster's own, on its own side on the field as it is cast, for the rest of the battle: -20% damage taken. No unit knows it (`wonder_outcome`).

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Smite (`SPELL_WONDER_SMITE`)
*Wonder outcome, weight 2 in 18 · no damage type, power 300, one target · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (2 in 18): a damage spell cast as the caster's own, at 300% of a hit, one target; it has no damage type, so no resistance cuts it. Like every SPELL action it hits the backmost unit of an enemy lane, never misses and never crits. No unit knows it (`wonder_outcome`); the battle log names it.

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Starfall (`SPELL_WONDER_STARFALL`)
*Wonder outcome, weight 3 in 18 · no damage type, power 170, splash · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (3 in 18): a damage spell cast as the caster's own, at 170% of a hit, a 50% splash on the target's neighbours (beside it in its row, in front and behind in its lane); it has no damage type, so no resistance cuts it. Like every SPELL action it hits the backmost unit of an enemy lane, never misses and never crits. No unit knows it (`wonder_outcome`); the battle log names it.

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Thunderclap (`SPELL_WONDER_THUNDERCLAP`)
*Wonder outcome, weight 2 in 18 · no damage type, power 200, Volley · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (2 in 18): a damage spell cast as the caster's own, at 200% of a hit, Volley: the backmost unit of each lane beside the target's at 50% of the hit; it has no damage type, so no resistance cuts it. Like every SPELL action it hits the backmost unit of an enemy lane, never misses and never crits. No unit knows it (`wonder_outcome`); the battle log names it.

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wonder: Time Warp (`SPELL_WONDER_TIME_WARP`)
*Wonder outcome, weight 1 in 18 · charm: own side, +15 evasion, +6 speed · cast only in a formation battle*

**What it does.** One of the outcomes a Wonder cast rolls in a battle (1 in 18): a charm cast as the caster's own, on its own side on the field as it is cast, for the rest of the battle: +15 evasion and +6 speed. No unit knows it (`wonder_outcome`).

**Playing it well.** Wonder cannot be steered: its outcomes average well (most of the weight is damage, healing or a charm on its own side), and Backfire and Butterflies cost the cast.

**AI: Not an AI choice.** The rules roll it when a caster with Wonder casts in a battle; `magic::spell_worth` gives it 0 (`wonder_outcome`), and the AI values Wonder itself at least at the flat 80 of a battle spell.

### Wrath of the Wild (`SPELL_WRATH_OF_THE_WILD`)
*Battle spell, Nature III · poison damage, power 160, Cleave · cast only in a formation battle*

**What it does.** The Nature III caster's damage spell in a formation battle (docs/ENGAGEMENTS.md, "Battle spells"): each of its SPELL actions, which take the place of its strikes and shots in every row, hits the backmost unit of an enemy lane for poison damage at 160% of a hit (the caster's magic against the target's magic defence, less the target's poison resistance), with Cleave: the front unit of each lane beside the target's at 60% of the hit; it never misses or crits. Never cast on the map.

**Playing it well.** Poison with Cleave: against a living enemy line it also hits the front units of the lanes beside the target's.

**AI: Valued.** No AI decision casts it: the rules cast it in every battle its caster fights (see the section's opening). It counts in the AI's choice of Nature at `magic::spell_worth`'s flat 80 (`BATTLE_SPELL_WORTH`), the same for every battle spell whatever it does.

## World spells

A world spell comes with each completion of its civilization's ritual (`PROJECT_RITUAL_<NAME>`;
since 2026-11-11, the owner's decision; docs/CARDS.md, "World rituals"), where FFH2 cast it once a
game: a repeatable project built in one city at a time, never hurried with gold, whose cost doubles
with each completion. It starts at 100, at 150 for the eight strongest, and at 60 for The Cull.
Since 2026-11-12 (the owner's decision) no charge is held. At the completion a world spell with no
target takes effect at once, through any unit of the owner that may cast it, nearest the city
(pending until there is one and the spell's requirement holds). One with a target (Wellspring, The
Delve, Raging Seas, Frozen Passage, The Cull) is the owner's pending cast: a human cannot end the
turn while it has a valid target, and the ritual is not started again while it is pending. So to
"cast" an untargeted one, in the entries below, is to complete its ritual.

For the AI, `world_rituals::turn` starts the ritual in the city with the most production, when it
has at least two cities, none in peril, and that city completes it within 20 turns (`MAX_TURNS`); an
untargeted one only once its moment holds (`world_spells::ready_for_ritual`, given in each entry).
The unit counts in those moments leave out city guards. The counts of games in the entries were
measured before the rituals, when each spell was one cast by a unit at its moment.

### Wellspring (`SPELL_WELLSPRING`)
*World spell, Amurites · with each completion of Ritual: Wellspring (cost 100, Knowledge of the Ether) · placed by the player, no unit casting it · target: a plot and a mana type*

**What it does.** It replaced FFH2's Arcane Lacuna (2026-11-11, the owner's design; docs/PORTING.md, "Changes from FFH2"). The target is a choice of a land plot in the Amurites' borders with no resource they can see (a hidden one gives way), city, or improvement, not a peak or Sea Ice, and a typed mana (one of the 17 with a node: Air, Body, Chaos, Death, Earth, Enchantment, Entropy, Fire, Law, Life, Metamagic, Mind, Nature, Shadow, Spirit, Sun, Water). The plot gains that mana resource and its node, permanently (`world_ritual_spells/small.rs`). Since 2026-11-12 (the owner's decision) no unit casts it: the player places it once the ritual completes (`place_on_charge`, `Game::player_place`), and the human's placement opens by itself then (the turn does not end before it is placed while a plot is valid), with a menu of the mana types: for each, the count before and after, the sphere's spells by tier, what this node changes and what owning it gives (docs/HUMAN.md). Since 2026-11-12 the ritual needs Knowledge of the Ether: before it, Fire and Death nodes would not count.

**Playing it well.** A new mana source of the sphere you lack, close to home: a sphere opens a line of spells for every adept, and a second source of one strengthens its spells and buildings. Put it in the heart of the empire, where no raider pillages it.

**AI: Directed.** `civs/amurites.rs::wellspring`: with its cast pending, the valid plot nearest the capital, the mana type one more node of which is worth most to the Amurites (`mana::node_value`, ties in data order). The ritual itself is built by the generic `world_rituals.rs`, only while the Amurites own a plot that can take a Wellspring (`civ_gate`).

### Ardor (`SPELL_ARDOR`)
*World spell, Grigori · with each completion of Ritual: Ardor (cost 100) · any Grigori unit · needs one great person born · AI weight 300*

**What it does.** It sets the player's count of great people born back to 0, and its great-people threshold modifier back to 0. The next great person then costs what the first did. In these rules every great person raises the threshold modifier by 100% twice (once for the player, once for its team, a BtS quirk). So the thresholds run 100, 300, 500 points and so on at normal speed, and after five great people the next one costs eleven times the first.

**Playing it well.** Wait. The spell saves more the steeper the threshold has become, so the Grigori
run their specialist economy until great people come slowly, typically after six to ten, and
complete the ritual then. A wonder or great-person city pumping points into a threshold of 1000+
suddenly delivers a great person every few turns again. Casting it after two or three great people
wastes it.

**AI: Directed.** The ritual is started once FfH's condition holds (`world_spells::ready`): 5 great
people born. Casting after the third great person instead was tried and lost share on fresh seeds
(docs/AI_LOG.md, "World spells: For the Horde at a dozen orcs, Ardor after three great people"). The
log's conclusion is that if anything an expert waits longer. No civilization override
(`civs/grigori.rs` only trains Medics).

### Divine Retribution (`SPELL_DIVINE_RETRIBUTION`)
*World spell, Mercurians · with each completion of Ritual: Divine Retribution (cost 150) · any Mercurian unit · AI weight 300*

**What it does.** Every demon and undead unit in the world takes holy damage: the caster's own, allies' and the barbarians' included. The damage is two draws of up to 50 (about 50 on average), less the unit's resistance (twice its defense, twice its level, a quarter of its city's defense, its holy resistance), up to 100%, so it can kill. There is no requirement; the only AI-only condition FfH had is now the AI's timing.

**Playing it well.** This is the Mercurians' answer to the Infernals, Armageddon's horsemen and the undead armies of the Sheaim, Calabim and Ashen Veil. Cast it when those units are massed, ideally the turn your angels counterattack the wounded survivors. It does not distinguish friend from foe: an ally's skeleton army or your own vassal's demons suffer too. Cast at an ordinary war against living enemies, it does nothing.

**AI: Directed.** The ritual is started at war with a civilization (`world_spells::expert_moment`; FfH
waited for two such wars at once). The AI does not count the demons and undead it would hit, or whose
they are. docs/AI.md's group-D diagnosis suggests casting it only when the enemy's demons and undead
outweigh ours and the neutrals'; that is not implemented. Basium is a hero army unit
(`production::role_ok`, Hero role). No civilization override (`civs/mercurians.rs` only disbands an
idle settler).

### For the Horde (`SPELL_FOR_THE_HORDE`)
*World spell, Clan of Embers · with each completion of Ritual: For the Horde (cost 100) · any Clan unit · requires peace with the barbarians and at least one barbarian unit · AI weight 300*

**What it does.** Each barbarian orc in the world (race Orc, not a hero) becomes the Clan's where it stands, with a 50% chance each. It keeps its type and experience (`convert`). Hidden-nationality units sharing its plot are moved to a clear plot first. The Clan cannot cast it while at war with the barbarians.

**Playing it well.** The Clan's Barbarian trait keeps them at peace with the barbarians, so orc lairs and barbarian cities fill the map with warbands that harass the Clan's rivals for free. Let the horde grow, and cast when it stands in or next to the enemy you are about to fight: the converts arrive inside the war, already in position. Cast early, it yields a handful of orcs you pay support for, and it ends the barbarians' pressure on your rivals.

**AI: Directed.** The ritual is started once the barbarian player has 60 units of any kind, its city
guards left out (`world_spells::ready_for_ritual`, FfH's condition), and not while at war with the
barbarians.
`civs/clan_of_embers.rs::spell_value` still gives the spell 0 outside a war or its preparation, but
only the end-of-turn choice reads that, and the spell now takes effect when the ritual completes, so
the war no longer decides the moment. While it did, the hold moved the cast from about turn 218 to
about turn 320, and in the development leave-one-out it was worth +141 share at turn 300 (t 2.4)
(docs/AI.md, "Kept"). An earlier gate, a dozen barbarian orcs, cost wins and was dropped
(docs/AI_LOG.md). Where the orcs stand is not looked at.

### Upgrade (`PROJECT_RITUAL_UPGRADE`, no spell)
*World ritual, Luchuirp · cost 100 · Masonry · acts at completion*

**What it does.** It replaced FFH2's Gifts of Nantosuelta (2026-11-11, the owner's design). At completion each golem the Luchuirp own (the Golem promotion) gains a stack of Reinforced: +10% maximum HP each in a battle (`Unit::reinforced`, `unit_engage_max_hp`). Stacks add up with each completion; golems built later do not have them; a conversion keeps them only into another golem. The Golden Hammer and its two spells stay in the data, unreachable.

**Playing it well.** Build the golems first: the ritual is worth the number of golems you own at its completion, and it doubles in cost each time.

**AI: Directed.** The generic ritual building (`world_rituals.rs`) builds it, only while the Luchuirp own 4 or more golems that fight (the Mud Golem, a worker, does not count; `world_rituals::civ_gate`).

### Hyborem's Whisper (`SPELL_HYBOREMS_WHISPER`)
*World spell, Infernals · with each completion of Ritual: Hyborem's Whisper (cost 150) · any Infernal unit · Way of the Wicked · needs three non-capital Ashen Veil cities owned by others · AI weight 300*

**What it does.** It fires an event that lets the Infernals take one of the three best cities of
other players that hold the Ashen Veil and are not capitals. The cities are ranked by population
x100, a third of their culture, buildings x10, world wonders x100 and improved plots. The chosen
city becomes the Infernals' (acquired, not conquered). The requirement is that a third such city
exists anywhere in the world. A city whose stronghold holds a True Wonder is not offered. Under One
City Challenge a human with a city can neither cast it nor build its ritual.

**Playing it well.** Prepare the ground: spread the Ashen Veil into rivals' big cities with Veil missionaries, and research Way of the Wicked. Then take the best city on offer, a developed city with its wonders, without a fight. If the rivals purge the Veil, or it reaches only their capitals, the spell has nothing to offer.

**AI: Partial.** FfH never timed it for the AI. The ritual is started once the Infernals have Way of
the Wicked and a third city qualifies (`world_rituals::civ_gate`), whatever the cities are worth. The event's answers carry
`ai_value` 1000, 900 and 800, so `events::choose` takes the first, the best city. Research goes
toward the ritual's tech (`civs::own::own_tech`), but nothing in the AI works toward the three
cities: missionaries spread the state religion only in our own.

### Into the Mist (`SPELL_INTO_THE_MIST`)
*World spell, Sidar · with each completion of Ritual: Into the Mist (cost 100) · any Sidar unit · AI weight 300*

**What it does.** Every unit the Sidar have at that moment gets the Hidden promotion: invisible to other teams, and +1 first strike. A unit loses it when it fights, casts or uses an ability. Units trained later do not get it.

**Playing it well.** Cast it when the army for a war is built, the turn before you declare or the turn you do. Your stacks then march unseen: the enemy can neither attack them nor count them. Each unit opens its first fight with an extra first strike, and hidden workers and settlers are safe from barbarians meanwhile. Cast too early, the army spends its invisibility on barbarians before the war.

**AI: Directed.** FfH's condition is 40 units (`world_spells::ready`). Since world spells take effect at their ritual's completion (2026-11-12), `world_spells::expert_moment` starts the ritual when the Sidar are at war with a civilization or preparing a war, or at 60 units with no war, so the army marches unseen when the war comes. Fresh seeds, when `civs/sidar.rs` held the cast itself: the hold changed the cast in 15 of 64 games, share at the end +126 (t 1.81) (docs/AI.md, "Kept"). Once the units are hidden, the AI plays them as usual. Nothing keeps them out of fights to stay hidden, or picks targets that gain from the first strike.

### Legends (`SPELL_LEGENDS`)
*World spell, Kuriotates · with each completion of Ritual: Legends (cost 100) · any Kuriotates unit · AI weight 300*

**What it does.** Every city of the Kuriotates, settlements included, gains 300 culture.

**Playing it well.** The Kuriotates claim land by culture, with few full cities and many
settlements. Cast it once the settlements are founded (each one counts) and while the borders are
still contested: 300 culture takes a new city from Poor straight to Developing (100 at normal speed;
Refined is 500), widening its borders twice over disputed plots.

**AI: Directed.** The ritual is started once FfH's condition holds: 5 cities, settlements counted
(`world_spells::ready`). docs/AI.md puts that at about turn 200. Its group-C diagnosis would cast it
right after the third full city; that is untested. No civilization override (`civs/kuriotates.rs`
handles settlements).

### March of the Trees (`SPELL_MARCH_OF_THE_TREES`)
*World spell, Ljosalfar · with each completion of Ritual: March of the Trees (cost 100) · Way of the Forests · any Ljosalfar unit · AI weight 300*

**What it does.** On every forest and ancient forest of Ljosalfar land with no visible enemy unit, a Treant (HP 90, attack 100, defense 100, 1 move) appears for 5 turns. Every such plot becomes a New Forest, so the Ancient Forests are gone for good.

**Playing it well.** A last stand. Dozens of defenders of defense 100 in forest at once will break an invasion of your heartland. The price is permanent: Ancient Forests do not regrow, and the elves' forest economy suffers. Cast it only when cities would otherwise fall, never as part of an offensive: Treants move one plot a turn and vanish after five.

**AI: Directed.** The ritual is started at war with a civilization (`world_spells::expert_moment`; FfH
waited for two such wars at once, which held in 2 of 30 games). A moment of
its own, while units still cast it, (a city in peril with 6 or more of our forests near) fired
during the elves' own offensives and lost: wins 37.5% -> 28.1% fresh (docs/AI_LOG.md, "World spells
at moments of their own"). The Treants are army units (default AI `UNITAI_ATTACK`,
`military::army`). Research does not value Way of the Forests for the spell.

### The Delve (`SPELL_THE_DELVE`)
*World spell, Khazad · with each completion of Ritual: The Delve (cost 100) · Mining · cast by a selected Khazad land unit on a hill in Khazad borders · AI weight 300*

**What it does.** Target: another hill in the Khazad's borders within 10 plots, neither plot already the end of a tunnel. A tunnel joins the two hills for good (`Game::delves`); it stays when either plot changes owner. Units travel it with Enter the Delve. Replaces Mother Lode (25 gold a mine, 10% of flat plots raised to hills) since 2026-11-11.

**Playing it well.** Join a hill city on the frontier to one in the heartland: a garrison moves across the empire in one turn. A tunnel is open to anyone who may stand on its far end, enemies included once they hold the near end, so dig away from an exposed border or keep the ends garrisoned.

**AI: Directed.** With its cast pending, cast by a unit of ours already standing on a valid hill (a hill city's garrison), to the valid hill nearest our city farthest from that unit; of the units that can, the one with the longest tunnel (`lanun_khazad::the_delve`). The ritual is started only while the Khazad own two free hills in range of each other (`world_rituals::civ_gate`).

### Enter the Delve (`SPELL_ENTER_THE_DELVE`)
*Any player's land unit on a tunnel end · not an AI weight*

**What it does.** The unit moves to the other end of the tunnel and its turn ends. It needs all its moves, no unit at war with it on the other end, and a plot it could enter without attacking (open borders into foreign land).

**Playing it well.** Move defenders to a threatened end the turn the threat shows; an enemy stack on the far end closes the tunnel.

**AI: Directed.** At the start of a player's turn, a land unit on a tunnel end whose group's move order ends at least 4 plots closer from the other end takes it (`lanun_khazad::delve_travel`, every AI player, the barbarians included).

### Raging Seas (`SPELL_RAGING_SEAS`)
*World spell, Lanun · with each completion of Ritual: Raging Seas (cost 150) · Optics · any Lanun unit · AI weight 300*

**What it does.** Target: a water plot the Lanun have seen. A storm covers the plots within 2 plots of it for 15 turns (the turn of the cast and the next 14; `AreaEffectKind::RagingSeas`). At the start of each Lanun turn, each unit of another team in the storm, on water or on land next to water, takes 20 cold damage: two draws of up to 20, less its resistance (twice its defense and level, a quarter of its city's defense, its cold resistance). A ship can sink; another unit is not taken beyond 75% damage. One storm per player at a time; Steer the Storm moves it. Every player who sees a plot of it sees it on the map. Replaces FFH2's whole-world strike (75 damage to every non-Lanun unit next to water, improvements wrecked) since 2026-11-11.

**Playing it well.** Park it over an enemy fleet or the sea lanes into an enemy port, then steer it after the ships: each turn under it costs them health. On a coastal city it wears down the defenders before a landing.

**AI: Directed.** The ritual is started as soon as the general conditions hold, at war or not:
`world_spells`' moment for it (a war with a civilization) is read only for untargeted spells. The
cast then stays pending until there is a war with a civilization, and goes to the water plot whose
storm covers the most enemy strength the Lanun see, the barbarians aside (ties: nearest an enemy coastal city); with none in reach, next to
the enemy coastal city nearest a Lanun city (`lanun_khazad::raging_seas`).

### Steer the Storm (`SPELL_STEER_THE_STORM`)
*Lanun · world action (top bar) · while the Lanun's storm holds · not an AI weight*

**What it does.** Target: a water plot the Lanun have seen, within 2 plots of the storm's centre. The storm's centre moves there. Once a turn. The unit it goes through keeps its moves, its cast and its Hidden.

**Playing it well.** Follow the enemy's ships; keep it over water next to their coastal cities.

**AI: Directed.** Each turn, to the reachable centre covering the most enemy strength, when that is more than where it stands (`lanun_khazad::steer`).

### Rally (`SPELL_RALLY`)
*World spell, Bannor · with each completion of Ritual: Rally (cost 100) · requires the Crusade civic · any Bannor unit · AI weight 300*

**What it does.** A Demagog (melee, attack 50, defense 50) appears in every Bannor city and on every Town of theirs that has no visible enemy unit. Each such Town is reduced to a Village.

**Playing it well.** An instant army, one unit of attack and defense 50 per city and per Town, for a Crusade war, which the civic needs anyway. The price is the Towns' commerce, which takes years to grow back. Cast it when your cottages are still hamlets and villages, so you lose little, or when a war hangs in the balance. Demagogs need support like any unit.

**AI: Directed.** The ritual is started once FfH's condition holds, 5 cities
(`world_spells::ready`), and the Bannor run Crusade (`world_rituals::civ_gate`), which the generic civic
choice adopts in any war through its `ai_weight` (`civs/bannor.rs`'s comment), so Rally falls early in such a war; a ritual
completed under another civic takes effect only once Crusade is adopted. The Towns it costs are not
weighed. The Demagogs (default AI `UNITAI_ATTACK`) join the army.

### Religious Fervor (`SPELL_RELIGIOUS_FERVOR`)
*World spell, Malakim · with each completion of Ritual: Religious Fervor (cost 100) · Priesthood · any Malakim unit, with a state religion · AI weight 300*

**What it does.** A priest of the state religion appears in every Malakim city: a Priest of Leaves, of Kilmorph, of the Empyrean, of the Order, of the Overlords or of the Veil, or an Assassin for the Council of Esus. Each has that religion, and as many experience points as the Malakim have cities with the state religion. A city without the religion gets its priest too.

**Playing it well.** Spread the religion first, since every city holding it adds a point of experience to every priest. Then cast before a war: a priest per city, with healing, Bless and the religion's spells, gives every stack a medic and caster. A large Malakim empire of one faith gets a corps of veteran priests that can later become High Priests.

**AI: Directed.** The moment the ritual starts is an expert one (`world_spells::expert_moment`): the
state religion in five of our cities, or in three that are two thirds of ours. A small Malakim
empire never reached FfH's five. Fresh seeds: casts in 13 -> 17 games, share at the end +47 (t <
0.3) (docs/AI.md). Holding the spell for a war lost, 30% -> 22.5% (`civs/malakim.rs`,
docs/AI_LOG.md). The priests are casters (default AI `UNITAI_MEDIC`, `magic::caster_target`). They
are not sent to spread the religion first.

### Revelry (`SPELL_REVELRY`)
*World spell, Balseraphs · with each completion of Ritual: Revelry (cost 150) · Festivals · any Balseraphs unit, not during a golden age · AI weight 300*

**What it does.** It starts a golden age twice the normal length: 24 turns at normal speed (`golden_age_length` is 12 by `GlobalDefinesAlt`). It cannot be cast during a golden age.

**Playing it well.** A golden age's value is the extra yield of everything you have, so cast it when the empire is big: many cities at full size, specialists working, a wonder or a great-person farm going. It is also good during a war, for the production. It cannot be cast during a golden age, so plan the great people's golden ages around it.

**AI: Directed.** The ritual is started once FfH's condition holds: a total population of 25
(`world_spells::ready`). docs/AI.md ("Kept", Balseraphs) records that Revelry keeps the default
timing. No civilization override (`civs/balseraphs.rs` is Loki's).

### Name the Tithe (`SPELL_NAME_THE_TITHE`)
*Action of the empire (`world_action`), Calabim · any Calabim unit · target: a player · declares war*

**What it does.** It replaced FFH2's River of Blood (2026-11-11, the owner's design). It names a rival the Calabim have met and are at war with or may declare war on, never a crusade's Host (`Player::tithe_target`), declaring the war if there is none; naming again replaces the rival. It cannot be cast while Ritual: The Tithe has production in a city. Ritual: The Tithe (cost 150) is built only while a living rival is named. At completion each city of the rival larger than 2 loses 2 population, and each Calabim unit with the Vampire promotion gains max(1, D / 2) experience (D the population lost); the name is spent. Peace with the rival or its death cancels the ritual with its progress, and nothing doubles (`world_ritual_spells/small.rs`).

**Playing it well.** Name the rival whose large cities feed the war against you, then build the ritual where it completes fastest: every player sees it begin, and a peace bought before it completes cancels it.

**AI: Directed.** `civs/calabim.rs::tithe`: at war with a civilization and no rival named, the enemy whose cities hold the most population above 2. It never names a rival it is not already at war with. The generic ritual building builds the ritual once a rival is named.

### Sanctuary (`SPELL_SANCTUARY`)
*World spell, Elohim · with each completion of Ritual: Sanctuary (cost 150) · any Elohim unit · needs a city · AI weight 300*

**What it does.** Every unit of another team inside Elohim borders is moved to the nearest valid plot outside, and for 30 turns no unit of another team can enter Elohim land (`sanctuary_timer`, checked by `unit_can_move_into`).

**Playing it well.** A lockout against an invasion: cast it when an enemy stack is about to take your cities. It throws them out, and you get 30 turns to rebuild or to fight on their soil. It also clears out missionaries, explorers and pillagers. The enemy can still bombard and attack from outside your borders, and a war you are winning anyway gains nothing from it.

**AI: Directed.** The ritual is started at war with a civilization (`world_spells::expert_moment`; FfH
waited for two such wars at once, which held in 2 of 22 games). Both a hold for an invasion
(`civs/elohim.rs`) and a moment of its own (a city in peril in a civilization war) were tried, and
the measured effect was within noise (docs/AI_LOG.md). The condition does not look at whether anyone
is actually invading.

### Frozen Passage (`SPELL_FROZEN_PASSAGE`)
*World spell, Illians · with each completion of its ritual (Ritual: Frozen Passage, 150, doubling) · any Illian unit · target: a plot*

**What it does.** Cast at a water plot the Illians have seen, within 5 plots of their borders or of Sea Ice. Every water plot within 2 plots of it becomes Sea Ice until a ship breaks it: flat land of snow, without its feature, improvement or route (its resource stays, unused). Sea Ice yields nothing and takes no city, improvement or route. Land units cross it at a move cost of 1; ships cannot enter it. A ship the water froze under stays and may leave to the water next to it; its cargo may unload. It replaces FFH2's Stasis (docs/PORTING.md, "Changes from FFH2").

**Playing it well.** A bridge for an army: freeze a strait to walk onto another landmass, or a bay to land beside an enemy city its navy guarded. Ice cast from ice reaches farther, so two casts cross a wider sea. It also shuts harbours: a coastal city whose water freezes loses its sea. Any ship can break it again (the Break ice order of ships, not a spell: docs/HUMAN.md, "Sea Ice"), so freeze where the enemy has no ships near, and cross before they come.

**AI: Directed.** The ritual is started only when the cast has a use
(`civs::illians::frozen_passage_has_use`, looked for every 5 turns), and a pending
cast goes (`civs/illians.rs`) to the target of the highest worth (`frozen_passage_worth`: a bridge
from our land to an enemy's or, when we are alone on our land, to a civilization no stronger than
us, plus the water an enemy's cities can work, less the water our own side's cities can work and
less a bridge that only opens our land to others), if it is worth at least `MIN_WORTH` (40);
otherwise the cast waits (docs/AI.md).

### Veil of Night (`SPELL_VEIL_OF_NIGHT`)
*World spell, Svartalfar · with each completion of Ritual: Veil of Night (cost 100) · any Svartalfar unit · AI weight 300*

**What it does.** Every Svartalfar unit that can fight (attack or defense above 0, `unit_can_fight`) gets Hidden Nationality. Such a unit looks barbarian to everyone else, enters any territory, and is always hostile: it can attack, and be attacked, without a declaration of war. It never captures cities or units. Summons it makes share the promotion. Declare Nationality ends it. A unit with hidden nationality cannot join a group, and no unit can join one led by such a unit (`unit_can_join_group`), so the stacks break up into single units.

**Playing it well.** Use it for deniable war: raid, pillage and kill a rival's units and settlers without a declaration, its war weariness or diplomatic penalties, and choose when to declare. Because the units cannot stack, it suits raids and harassment more than sieges. Cast it when the army exists, since later units do not get it, and plan to declare nationality before a real conquest.

**AI: Partial.** The ritual is started once FfH's condition holds: 25 units and at peace with every
civilization (`world_spells::ready`). Never casting it measured worse, 20% -> 10%
(`civs/svartalfar.rs`, docs/AI_LOG.md). But the end-of-turn choice then throws the veil away.
Declare Nationality is an ability worth its `ai_weight` of 50 less the Hidden Nationality
promotion's value of 1 (`casting::ffh_value`, `units::promotion_value`), and the rules' AI-only gate
lets ordinary units cast it. So every veiled unit with nothing better to cast declares at the end of
the turn. Alazkan, veiled from birth, keeps his while he can cast Mirror (50 beats 49). Nothing uses
the deniable attacks in between, and the AI's stacks (`military::army` merges groups) cannot form
while the veil lasts.

### Warcry (`SPELL_WARCRY`)
*World spell, Hippus · with each completion of Ritual: Warcry (cost 100) · any Hippus unit · AI weight 300*

**What it does.** Every Hippus unit with a unit combat type gets Warcry: +10 attack and defense, +1 move and Blitz (it can attack twice a turn). The promotion has a 5% chance a turn to wear off, so it lasts about 20 turns on average.

**Playing it well.** Cast it on the turn the big offensive starts. Horsemen and horse archers with an extra move and Blitz can each win two fights a turn and reach cities before defenders arrive. Cast it at peace, or for a war with no army ready, and it wears off for nothing.

**AI: Directed.** The ritual is started once FfH's condition holds: 25 units and at war with a
civilization (`world_spells::ready`). So the horsemen get it when the ritual completes, up to 20
turns into the war. Holding it for the strike did not help on fresh seeds (`civs/hippus.rs`,
docs/AI_LOG.md, "Warcry held for the strike"). Blitz is not used: `campaign::strike` drops a unit
once it has attacked, and letting Blitz units attack again was flat.

### The Cull (`SPELL_THE_CULL`)
*World spell, Doviello · with each completion of Ritual: The Cull (cost 60) · any Doviello unit · target: a plot*

**What it does.** It replaced FFH2's Wild Hunt (2026-11-11, the owner's design). The target is a plot with 2 or more of the Doviello's land units that can fight (heroes count, carried units and battle summons do not). Ordered by rating, then experience, then unit id, the weaker half (rounded down) is killed; the survivors divide the killed units' experience plus 5 for each unit killed, the remainder one each to the strongest (`world_ritual_spells/small.rs`).

**Playing it well.** Gather the obsolete warriors that cost upkeep and will never win a fight with the units that are to lead the next war: the old units' experience, and more, goes into the veterans.

**AI: Directed.** `civs/doviello.rs::cull`: with its cast pending, the plot with the most units (4 or more) where the half that dies are all units of the lowest tier the Doviello can build or older, never leaving fewer than 2 units in a city; otherwise it waits. The ritual is started only while there is such a plot (`world_rituals::civ_gate`).

### Worldbreak (`SPELL_WORLDBREAK`)
*World spell, Sheaim · with each completion of Ritual: Worldbreak (cost 150; not without the Armageddon counter) · any Sheaim unit · needs an Armageddon counter above 0 · AI weight 300*

**What it does.** Its strength is the Armageddon counter, and it hits everything outside Sheaim land. Every unit in a city the Sheaim do not own takes fire damage of two draws of up to the counter (about the counter on average), less its resistance, up to 100%. Each such city catches fire with a chance of counter / 4 percent, and a fire destroys each of its ordinary buildings with an 11% chance. Each forest or jungle without an improvement starts burning with the same chance.

**Playing it well.** The counter rises as the Ashen Veil spreads and as evil units, wonders and
rituals appear, which the Sheaim can push. Cast it at a high counter, on the turn your stacks
strike. At a counter of 50 every enemy garrison starts at half health. At 10-20 it is barely worth
the ritual. It hits every civilization, so everyone sees the Sheaim as the enemy afterwards.

**AI: Directed.** The moment the ritual starts is an expert one (`world_spells::expert_moment`): at
war with a civilization once the counter is 20. FfH waited for 50, which was never reached. Fresh
seeds: casts in 0 -> 10 games, share at the end +24 (|t| < 0.3) (docs/AI.md). The effect falls when
the ritual completes, not on the turn of a strike. A strike moment was tried and did not help,
because the counter reaches 20 late, around turn 460, for a weak civilization (docs/AI_LOG.md).
Nothing in the AI raises the counter.

## Unit, hero, religion and civilization spells

### Add to Flesh Golem (`SPELL_ADD_TO_FLESH_GOLEM`)
*Unit spell · any unit in a stack with our Flesh Golem, without the Immortal promotion, not immune to magic nor a temporary summon · the caster dies · not for the AI (no `allow_ai`)*

**What it does.** The caster dies, and the Flesh Golem in its stack takes its promotions. Its career
(class, specialty, spheres, growth) does not pass, nor do Channeling, Divine, racial and
resource-based promotions, the sphere ranks, equipment and Reborn. A promotion an aura gave the caster lasts
until the next turn only. If the caster's attack (or defense)
rating is higher than the golem's, the golem gains 10 attack (or defense) points (FfH: +1 strength).

**Playing it well.** The Flesh Golem, raised by Graft Flesh, is a unit you grow. Feed it the
strongest units you can spare, since each one whose attack or defense is above the golem's adds 10
to it. Since a veteran's career no longer passes, promotions are worth feeding only when they came
with the unit's type, a trait, a building or a lasting blessing.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply"), so AI Flesh Golems stay as they were raised.

### Burning Blood (`SPELL_BURNING_BLOOD`)
*Unit spell · Moroi (the Calabim Axeman) · caster only · not for the AI (no `allow_ai`)*

**What it does.** The Moroi gains Burning Blood: +20% attack, defense and magic defense, +1 move, Blitz and immunity to fear. Each turn it has a 10% chance to wear off and a 20% chance to make the unit a barbarian.

**Playing it well.** Use it for a decisive turn of attacks, a Moroi with Blitz taking two fights against a weakened stack. Do not keep a blooded Moroi around after the fight, or it may turn barbarian inside your stack.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Call Blizzard (`SPELL_CALL_BLIZZARD`)
*Priest spell · Priest of Winter (Illians) · needs a Blizzard on an adjacent plot, and neither a Blizzard, an Ancient Forest nor Sea Ice on the caster's · AI weight 50*

**What it does.** It moves a Blizzard from an adjacent plot onto the caster's plot. If that plot is grassland, plains or desert, its terrain becomes tundra for good, also under a temporary terrain. Any other feature there (a forest, flood plains) is lost and does not come back when the Blizzard moves on. A unit without Winterborn that enters a Blizzard takes cold damage: two draws of up to 10, less its resistance, to at most 50% (`onMoveBlizzard`). Blizzards come from the Illians' The Deepening ritual, and from this spell.

**Playing it well.** Herd Blizzards onto the routes and chokepoints an invader must use, or onto plots next to your cities, where enemy units take damage moving in while Illian Winterborn units are unhurt. Mind the terrain: every cast on your own grassland makes it tundra for good.

**AI: Incidental.** The spell lives in Python and is not one `magic.rs` models (`magic::understood`), so it keeps FfH's terms (`casting::ffh_value`): no term applies, and its value is its flat `ai_weight` of 50. A Priest of Winter casts it at the end of any turn it stands next to a Blizzard and nothing else is worth more. Nothing moves priests toward Blizzards or toward enemies, and nothing counts the plot it turns to tundra. The priests come from The White Hand (`civs/illians.rs`).

### Call Blizzard (`SPELL_CALL_BLIZZARD_HIGH_PRIEST`)
*Priest spell · High Priest of Winter (Illians, by upgrade at level 6) · as Call Blizzard · AI weight 50*

**What it does.** As Call Blizzard (`SPELL_CALL_BLIZZARD`), for the High Priest of Winter.

**AI: Incidental.** As Call Blizzard: cast for its flat weight of 50 whenever a Blizzard is adjacent and nothing is worth more.

### Call Form (`SPELL_CALL_FORM`)
*Unit spell · Severed Soul (Sidar) · the caster dies · not for the AI (no `allow_ai`)*

**What it does.** The Divided Soul that summoned this Severed Soul is moved to the Severed Soul's plot (if it could move there), and the Severed Soul vanishes.

**Playing it well.** Half of a teleport: a Divided Soul (the Sidar Hunter) casts Sever Soul, sends the flying Severed Soul ahead as a scout, and then calls itself over to it. It moves a recon unit across water or mountains, or into position behind the lines, in one turn.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Call of the Grave (`SPELL_CALL_OF_THE_GRAVE`)
*Horseman spell · Ars Moriendi (an Armageddon unit of the barbarians) · range 2 · AI weight 0*

**What it does.** Within two plots, every unit of a team at war with the caster takes death damage (two draws of up to 40, less its resistance, up to 100%). Every wounded undead unit of a team not at war with the caster, of any owner, is fully healed. Each Graveyard on a plot holding a unit is removed and raises three Wraiths (undead, attack 60 +30 death, defense 60) for the caster. The Ars Moriendi is the barbarians' world unit, spawned by an Armageddon event.

**Playing it well.** For whoever holds the Ars Moriendi, the barbarians, it is a mass attack, a heal and a summon at once. For the civilizations it means keeping living stacks out of its two-plot reach, and fighting it with units immune to death damage.

**AI: Unused.** The barbarians cast by FfH's terms (`magic::enabled` is false for them). The spell lives in Python, no term applies and its `ai_weight` is 0, so its value is 0 and `casting::choose_spell` never casts it. The barbarians' Ars Moriendi only fights.

### Consume Soul (`SPELL_CONSUME_SOUL`)
*Archmage spell · Eater of Dreams (the Sheaim Archmage) · in our city · costs one population · not for the AI (no `allow_ai`)*

**What it does.** The city, of population 2 or more, loses a citizen, and the Eater of Dreams regains its cast for the turn, so it can cast a second spell. It must have cast this turn.

**Playing it well.** Two map spells in one turn: Snowfall on a garrison twice, or Domination and
then Snowfall, at the moment that decides a siege. Battle spells and bound summons need no cast, so
it adds nothing to a battle. Spend the citizens of a large city that has unhappy citizens to spare,
not of your capital.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Contagion (`SPELL_CONTAGION`)
*Hero spell · Mary Morbus (never appears) · battle spell: death damage, power 100, splash · cast only in a formation battle*

**What it does.** Since 2026-11-06 (the owner's decision) a battle spell ("Battle spells" above; docs/ENGAGEMENTS.md, "Battle spells"): Mary's damage spell in a formation battle, death damage at 100% of a hit on the backmost unit of an enemy lane with a 50% splash on its neighbours, cast with each of her SPELL actions in place of her strikes (she is given a caster's magic: 110% of her attack). It is never cast on the map, so FFH2's area damage and Plagued no longer apply. Nothing in a normal game creates Mary Morbus: her event was a random event, and those are gone (docs/PORTING.md, "No random events").

**Playing it well.** Mary fights from the back of a squad and hits a back-row unit and its neighbours with every action; death damage, so undead and golems resist it.

**AI: Valued.** No AI decision: the rules cast it in Mary's battles; moot, since she never appears.

### Create Puppet (`SPELL_CREATE_PUPPET`)
*Arcane spell, Balseraphs · Balseraph arcane units with Channeling I · bound summon: one Puppet in each of the caster's battles · AI weight 1000*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): never cast on the map,
it stands in its caster's battles and attacks when the caster orders it to, as the bound summons
above (Summon Air Elemental and the rest). The Puppet (`UNIT_PUPPET`) has HP 60, attack 20 and
defense 20, and the Puppet promotion: -20% attack and defense, -10% magic, not alive. It copies the
promotions its caster holds outside its career (not equipment or race): no career, growth, defensive
passive, Chaos mutation or Mutated passes to it, and it calls no summon of its own.

**Playing it well.** The weakest of the summons, but every Balseraph caster with Channeling I has it
from the start, whatever its spheres. A sphere's creature is stronger and takes its place by
default. It costs one of the squad's places: release it when the place is worth more to a trained
unit.

**AI: Valued.** No AI decision: the rules call it into the battles of a Balseraph arcane caster with Channeling I (the spell needs it since 2026-11-29: the Mystic has none) when it is that caster's strongest summon, and the AI's attacks are decided on the rules' battle forecast, which makes the summons as the battle will (docs/ENGAGEMENTS.md, "Summons"). Its `ai_weight` of 1000, which made every Balseraph caster cast it every turn in FFH2's rules, no longer applies: a battle summon is never cast.

### Create Puppet (`SPELL_CREATE_PUPPET_LOKI`)
*Hero spell · Loki (Balseraphs) · bound summon: one Puppet in each of the caster's battles · AI weight 1000*

**What it does.** Since 2026-11-09 a battle summon and since 2026-12-08 a bound summon (the owner's
decisions; docs/ENGAGEMENTS.md, "Summons"; docs/PORTING.md, "Bound summons"): never cast on the map,
it stands in its caster's battles and attacks when the caster orders it to, as the bound summons
above (Summon Air Elemental and the rest). As Create Puppet (`SPELL_CREATE_PUPPET`), for Loki: the
puppet (`UNIT_PUPPET_LOKI`, HP 60, attack 20, defense 20, with the Puppet promotion) copies the
promotions Loki holds outside his career.

**Playing it well.** One more body beside Loki in the battles he fights. It costs one of the squad's
places, and Loki is worth more in an enemy city (Disrupt, Entertain) than in a battle line.

**AI: Valued.** As Create Puppet: the rules call Loki's puppet into his battles; it is never cast, so its `ai_weight` of 1000 no longer applies. Loki's own play (Disrupt) is `civs/balseraphs.rs`'s.

### Crush (`SPELL_CRUSH`)
*Druid spell · Dwarven Druid (Khazad and Luchuirp Druid) · range 2 · AI weight 0*

**What it does.** Of the plots within two that hold only units at war with the caster, it picks the one with the most of them. Every unit there takes physical damage: two draws of up to 50, less its resistance, to at most 75%. It needs such a plot in range.

**Playing it well.** A siege tool: crush the stack in an enemy city or the doomstack next to your border before the attack, so the defenders fight hurt, at a quarter of their health at worst. It ignores neutral-occupied plots, so it is safe to cast in mixed crowds. Physical damage is not raised by spell-damage promotions.

**AI: Valued.** `magic.rs` models its Python (`magic::py_kind`, `Py::Crush`): 50 damage on each unit of the plot the rule picks (`spells_a::crush_target`), at 40% before an attack on another plot. It is cast before attacks, and at the end of the turn on enemies that can reach us. The limit is having Dwarven Druids. They need a Grove, Feral Bond, Priesthood, and a Neutral alignment, and production trains them only for the Attack role, where their attack of 80 must win on attack power squared per turn of production against cheaper units (`production::best_unit`); otherwise they come by upgrade.

### Cure Disease (`SPELL_CURE_DISEASE`)
*Medic spell · any unit with Medic II · the caster's plot · AI weight 0*

**What it does.** It removes Diseased (-30% attack, defense and magic defense), Plagued (-60%) and Withered (-10%, half experience) from the units on the caster's plot. Priests of the religions, the Grigori Medic and the healer heroes have Medic II.

**Playing it well.** Keep a Medic II priest in every stack facing plague carriers (Plague Carriers,
Diseased Corpses, Wraiths with Vile Touch): one cast gives a stack back its attack and defense
before it attacks. Cast it before healing, since the curses also slow healing.

**AI: Valued.** `magic.rs` values the removal on our units as the strength the curse took (`magic::reached_value`), so a medic casts it at the end of the turn, or before an attack, when its plot holds afflicted units. Medics are not moved to afflicted units, though: `magic::caster_target` sends casters to the operation's front, to lasting blessings, city spells and terraforming, not to curses to lift.

### Disrupt (`SPELL_DISRUPT`)
*Hero spell · Loki (Balseraphs) · in a city of another team · AI weight 50*

**What it does.** The city gets 2 turns of hurry anger, and its owner loses 0-2 of its culture
there (never below 0). If the owner's culture in the city falls below 1, the city becomes the Balseraphs' without
war (acquired), and its owner's attitude toward them drops by 4. A True Wonder stronghold never
flips this way (docs/CARDS.md). With No City Flipping From Culture the city never changes hands, nor
does it under One City Challenge when the caster is a human with a city; the anger and culture loss
stay (changes from FFH2). Loki may enter any territory.

**Playing it well.** Loki steals cities without war: pick new or low-culture cities of rivals that produce no culture, especially newly founded or captured ones, and cast every turn until they flip. A city that produces any culture practically never falls, since its culture grows about as fast as Disrupt drains it (one point a turn on average). Each flip costs attitude with a civilization that is still at peace with you.

**AI: Directed.** `civs/balseraphs.rs` (`Balseraphs::unit`, `loki`): at peace with every civilization, Loki goes to the nearest reachable (12 turns) revealed city of a civilization we are not at war with, where the owner's culture is below 20 and its culture rate is 0, and he casts Disrupt there every turn; under No City Flipping From Culture he seeks none. That took 1-10 cities a game in traced games, and the logic was kept on fresh seeds (wins 9.4% -> 23.4%, docs/AI.md "Result on fresh seeds"). The end-of-turn choice never picked it while Create Puppet's 1000 outbid its weight of 50 (Create Puppet is a bound summon, never cast on the map, since 2026-12-08). At war, or hurt (more than 20 damage), Loki moves as a caster instead.

### Drown (`SPELL_DROWN`)
*Religious spell · a Warrior-class unit (Warrior, Bloodpet, the Doviello's) · Octopus Overlords state religion and a Temple of the Overlords in the city · 60 gold*

**What it does.** For 60 gold (plus the player's upgrade cost modifier) the Warrior becomes a Drown: attack 30 +10 unholy, defense 30 +10 unholy, undead, water walking, vulnerable to fire. The Drown cannot enter ocean, upgrades to the Stygian Guard, and keeps the Warrior's experience and promotions. It cannot move or cast on the turn it is made, as with every conversion (`unit_cast_convert_unit`).

**Playing it well.** It turns the obsolete Warriors of an Overlords empire into undead troops, cheaper than training a 90-hammer Drown, and onto the Stygian Guard line. Water walking lets them cross coast and lakes to raid. Do it in the city with the Temple of the Overlords, with spare gold.

**AI: Valued.** It is not modelled by `magic.rs` (a conversion, `magic::understood`), so it keeps FfH's terms (`casting::ffh_value`). The conversion is worth the Drown's power less the Warrior's (600 - 450 = 150). The gold counts nothing while the treasury covers it and the reserve of an upgrade (`casting::gold_price`, `units::can_pay_upgrade`); below that it is not cast, nor by a city's guard, since a Drown keeps no order there (no military happiness).

### Entangle (`SPELL_ENTANGLE`)
*Druid spell · Druid · range 1 · resistable · enemy units only, not flying · held on their next turn*

**What it does.** Every enemy unit within one plot (not the caster's own plot, not flying units, not neutrals) that fails to resist cannot move on its next turn (`immobile_turns` 2: the timer loses one as that turn starts, before the unit can act).

**Playing it well.** Root an attacking stack next to your city so it cannot strike on its next turn while your archers and mages wear it down. Or root fleeing wounded units so your army can finish them. It does not stop the units from defending, and resistant targets (heroes, high-level units) often shrug it off.

**AI: Valued.** `magic.rs` models the immobility (`magic::reached_value`: 25 for each of its own turns it loses, one here, on each enemy that can attack, times its chance to fail to resist). It is cast at the end of the turn on enemies that can reach us, and before an attack on enemies around the target. The Druid comes only through the Attack role (Grove, Commune with Nature, Neutral alignment; `production::best_unit`) or an upgrade.

### Enter Portal (`SPELL_ENTER_PORTAL`)
*Unit spell · any unit on a Portal · not for the AI (no `allow_ai`)*

**What it does.** The unit is moved to the Portal's linked exit plot. Nothing places a Portal in a normal game, so no unit can cast it (the portal a lair can hold is an event that moves its explorer once).

**Playing it well.** Nothing to plan: no Portal is ever on the map.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Entertain (`SPELL_ENTERTAIN`)
*Hero spell · Loki (Balseraphs) · in a city · AI weight 50*

**What it does.** The city gets 2 turns of extra happiness. In a city of another player, Loki also takes population / 2 + 1 gold from its owner.

**Playing it well.** Ends a city's unhappiness for two turns in a pinch, or milks gold from rivals' big cities while Loki waits for a Disrupt target.

**AI: Incidental.** It lives in Python and keeps FfH's flat weight of 50, so the end-of-turn choice (`casting::end_turn`, FfH's `casting::choose_spell` when nothing `magic.rs` models is worth more) casts it whenever Loki ends a turn in a city where it is allowed, whether or not the city needs happiness. Until 2026-12-08 Create Puppet's 1000 always won that choice, so it was never cast; a bound summon is never cast. His turn hook casts only Disrupt (`civs/balseraphs.rs`).

### Escape (`SPELL_ESCAPE`)
*Unit spell · Chanter (the Amurite Assassin) · not for the barbarians · AI weight 0*

**What it does.** The Chanter is moved to its capital.

**Playing it well.** A way home: scout or assassinate deep in enemy land, then escape before the counterattack. A wounded Chanter can heal in safety.

**AI: Unused.** Its Python effect is not modelled and its `ai_weight` is 0, so FfH's terms value it at 0 and it is never cast. The rules' AI-only gate, not at 50 damage or more (docs/AI_ONLY_RULES.md, A2), never comes into play.

### Feast (`SPELL_FEAST`)
*Vampire spell, Calabim · a unit with Vampirism, in our city of size 3 or more · costs one population*

**What it does.** The city loses a citizen and gets 3 turns of hurry anger. The vampire gains experience equal to the city's population after that less 2 (its size before the cast less 3).

**Playing it well.** Grow vampires into high-level killers on surplus citizens. Feed in big cities
above their happy cap, where the eaten citizen would only riot, and in cities that regrow fast. It
pairs with Gift Vampirism, and with the experience Ritual: The Tithe gives every vampire. Never
feast in a small city or in your best producer.

**AI: Directed.** FfH's terms give it -50 for the lost citizen, so it was never cast. `civs/calabim.rs::spell_value` (`feast_value`) replaces that with 50 per experience point gained, for a unit below 30 experience in a city with a citizen above its happy cap and at least 3 experience to gain. The end-of-turn choice then casts it. `Calabim::turn` puts vampires back on `UNITAI_ATTACK`, so they fight in the army. Vampires are rare and late, so it fires little: 1-14 times a game in round 5 (docs/AI_LOG.md).

### Feed (`SPELL_FEED`)
*Vampire spell · a unit with Vampirism, with our Bloodpet in its stack · AI weight 10*

**What it does.** The vampire heals by 20%, and the lowest-level Bloodpet in the stack is killed for good, also an immortal one. It does not let the vampire attack again. Not cast in an invested city.

**Playing it well.** Bring a cheap Bloodpet (the Calabim Warrior) along with a vampire stack as a healing ration: after a hard fight, feed, then attack again next turn.

**AI: Incidental.** FfH's terms give it its flat `ai_weight` of 10. The rules' AI-only gate allows it only at 20 damage or more (docs/AI_ONLY_RULES.md, A2). It is cast at the end of the turn when a wounded vampire happens to share a plot with a Bloodpet and nothing is worth more. Nothing brings Bloodpets to vampires.

### Fireball (`SPELL_FIREBALL_BARGE`)
*Unit spell · the Arcane Barge · summons a Fireball missile for one turn · AI weight 0*

**What it does.** Since 2026-11-05 the Arcane Barge's own spell: it summons a Fireball (`UNIT_FIREBALL`), FFH2's Fire II missile, a flying fire attacker with collateral damage that bombards a city's guards and soldiers and dies when it attacks or bombards. Fire II's Fireball became a land battle spell, which a ship never fights, so the Barge keeps the missile.

**Playing it well.** Sail next to an enemy coastal city or a stack on the shore and send a Fireball each turn before your landing: it wounds the guards and the soldiers.

**AI: Partial.** `magic.rs` values the summon's fight (`magic::summon_value`) before an attack and at the end of the turn, but it models a land summon on land targets only, and the AI never trains the Arcane Barge (see its entry in units.md), so it is rarely cast.

### Gift Vampirism (`SPELL_GIFT_VAMPIRISM`)
*Vampire spell · a unit with Vampirism · living units of ours of level 6 or more (a Moroi at level 4) on its plot*

**What it does.** Every qualifying unit on the plot gains Vampirism: +10% attack, defense and magic defense, +5% healing a turn, and the vampire spells (Feast, Feed, Gift Vampirism). Units need level 6; Moroi need only level 4.

**Playing it well.** Make your best veterans vampires, so they can Feast on surplus citizens and keep levelling. Gather level-6 units with a vampire once, and convert them all in one cast.

**AI: Directed.** FfH's terms see nothing (the effect is Python only, value 0). `civs/calabim.rs::spell_value` (`gift_value`) values it as the Vampire promotion (`units::promotion_value`, at least 50) for each unit that would gain it, so the end-of-turn choice casts it when a vampire shares a plot with such units. Nothing gathers them: it fires 2-4 times a game (docs/AI_LOG.md).

### Hastur's Razor (`SPELL_HASTURS_RAZOR`)
*Hero spell · Hemah (Octopus Overlords hero) · range 1 · AI weight 0*

**What it does.** It gathers the damage of every unit within one plot, of every owner, and gives each unit a random one of those values. Healthy units may come out badly wounded and wounded ones whole.

**Playing it well.** A gamble that pays when your units in range are hurt and the enemy's are healthy: on average it evens the damage out across both sides. Cast it with a mauled stack of yours next to a fresh enemy stack. Never cast it with only your own units around, since it just shuffles your damage.

**AI: Valued.** By what it moves (`magic::hasturs_razor_value`): each unit in range ends on average at the mean of their damages, so it is worth the hit points the enemies lose by that less what ours lose, before a strike and at the end of the turn. It is worth nothing without an enemy in range, and is never cast when a third party would be hurt. The rules' AI-only gate also wants one of our own wounded units in range (docs/AI_ONLY_RULES.md, A2).

### Heal (`SPELL_HEAL`)
*Medic spell · any unit with Medic III · the caster's plot · AI weight 0*

**What it does.** Every unit on the caster's plot loses Poisoned, and every living one heals 20 damage. In an invested city nothing heals, and it is cast only to cure Poisoned. High priests, the Grigori Medic and the healer heroes have Medic III.

**Playing it well.** Recast the healing every turn in a siege stack: 20 hit points to every unit is worth several turns of rest, and lets a stack strike again a turn sooner. Combine it with Medic III's healing at the end of turn.

**AI: Valued.** `magic.rs` models its Python (`Py::Heal`: up to 20 per wounded unit of ours on the plot, at half weight). A medic casts it at the end of the turn, or before an attack for the attackers it stands with, whenever its plot holds wounded units and nothing is worth more. Poisoned cured counts as the strength it gives back (`magic::reached_value`); in an invested city, where nothing heals, only that counts.

### Herald's Call (`SPELL_HERALDS_CALL`)
*Angel spell · Herald (Mercurians, from an Angel at level 4) · not for the AI (no `allow_ai`)*

**What it does.** Every living unit of ours on the Herald's plot gains Valor, Blessed, Courage and Loyalty, but its duration is set to 1, so it dies at the start of our next turn.

**Playing it well.** A last charge: use it on units that are doomed anyway, or on cheap fodder, for one turn of all-out attacks.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Impersonate Leader (`SPELL_IMPERSONATE_LEADER`)
*Hero spell · Gibbon Goetia (Council of Esus hero) · in a city of a civilization run by the AI · the caster dies · not for the AI (no `allow_ai`)*

**What it does.** The caster's player takes control of the city owner's whole civilization for 5-14 turns (`reassign_player_advanced`). The Gibbon dies. It cannot target a human's or a barbarian city.

**Playing it well.** For a human against AI rivals: take over a rival for a few turns to spend its treasury, wreck its production queues, and march its army to its death. Meanwhile it has no diplomacy (no peace, deals or trades) and cannot disband units. If it is destroyed first, control returns at once.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Ira Unleashed (`SPELL_IRA_UNLEASHED`)
*Horseman spell · Avatar of Wrath (an Armageddon unit of the barbarians) · up to 4 Ira per player · AI weight 300*

**What it does.** The caster's owner gets new Ira (attack 80 +40 unholy, defense 80, demon, water walking, Cannibalize) on the caster's plot, as many as it takes to have 4. The Avatar of Wrath is the barbarians' world unit, spawned by the Wrath Armageddon event, which also enrages some of the players' units.

**Playing it well.** For the barbarians, four tier-4 demons whenever the Ira fall below four: the Avatar is an army factory, and killing him is worth more than killing his Ira. Civilizations facing him should strike at the Avatar first, with units that can beat attack and defense 330, or bring Divine Retribution.

**AI: Partial.** The barbarians cast by FfH's terms (`magic::enabled` is false for them): the Python effect is not valued, so the spell is worth its flat `ai_weight` of 300, and the barbarians' end-of-turn choice (`casting::choose_spell`) casts it whenever they have fewer than four Ira. That is the right use, reached by the weight rather than by any reasoning; the Ira then fight with the barbarians' army (`military::army`).

### Kidnap (`SPELL_KIDNAP`)
*Recon spell, Svartalfar · a Svartalfar recon unit · in a city of another team that holds a settled great person · no `allow_ai`*

**What it does.** The caster tries to steal a settled great person (a Great Prophet, Bard, Merchant, Engineer or Sage specialist) from the city, with a chance of 8% per 10 points of its attack (FfH's 8% per point of strength), at most 95%. On success, the city loses that specialist and the caster's owner gets the great person as a unit. On failure, the caster is either sent to its capital (51%) or killed, and its owner declares war on the city's owner.

**Playing it well.** Use strong recon units (Shadows, assassins with a high attack) on rivals' great-person cities, the holy and wonder cities full of settled prophets and engineers. A success takes a rival's great person and gives it to you. A failure means war, so try it only on a rival you are ready to fight.

**AI: Directed.** Having no `allow_ai` keeps it from the generic casting (`casting::castable_spells`); `civs/svartalfar.rs::kidnap` sends a lone recon unit with attack 40 or more (within 10 turns) into a city with settled great people and casts it there. The city belongs to the team we prepare war against, once the war is near (two thirds of the army the declaration waits for, or 25 turns of preparation), or, with no war on or prepared, to the weakest team no stronger than us (`kidnap_target`). `kidnapper` trains the strongest such recon unit when we have none, in the most productive of our cities that can train one (Hunters, Rangers, and Assassins need a Hunting Lodge).

### Mask (`SPELL_MASK`)
*Recon spell · a recon unit of the Council of Esus · Deception · alone in its group, not cargo and carrying none · not for the AI (no `allow_ai`)*

**What it does.** The caster gains Hidden Nationality: it looks barbarian to others, enters any territory, can attack or be attacked by anyone without a declaration of war, and never captures cities or units. Declare Nationality removes it.

**Playing it well.** The Esus agent's disguise: pillage, kill settlers and workers, or snipe wounded units of a rival you are at peace with, without the diplomatic cost. A masked unit cannot stack with others, so it works alone.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Mesmerize Animal (`SPELL_MEZMERIZE_ANIMAL`)
*Recon spell · Satyr (Fellowship of Leaves, from a Fawn at level 4) · range 1 · resistable · AI weight 50*

**What it does.** Every animal at war with the caster within one plot that fails to resist becomes the caster's, appearing on the caster's plot (`convert`, keeping its type and experience); a sea animal goes to the nearest water if the caster stands on land. The spell needs such an animal in range.

**Playing it well.** Free units: walk the Satyr into animal country and tame bears, lions and wolves as an early army, or as fodder for a Beastmaster's pack. Strong animals resist more often, so cast it again and again.

**AI: Partial.** Its Python effect is not modelled: FfH's terms halve its value for being resistable (0) and add its flat weight of 50. So a Satyr casts it at the end of the turn whenever an animal stands next to it and nothing is worth more. Every such cast is useful, but nothing walks the Satyr toward animals to tame, and Satyrs come only by upgrade.

### Mirror (`SPELL_MIRROR`)
*Equipment spell · a unit with the Black Mirror (Alazkan, the Svartalfar assassin, has it from birth) · no visible enemy on its plot, not immune to magic · AI weight 50*

**What it does.** It creates an illusion copy of the caster on its plot. The copy has the same type, promotions (not equipment), damage, level and experience, plus Illusion (not alive, immune to death and poison, heals fully for each living unit it kills, deals at most 90% damage when it attacks). It has already cast, and it is gone at the start of our next turn.

**Playing it well.** A free duplicate fighter every turn: let the copy make the risky attack (losing it costs nothing), or keep it on the plot as an extra defender through the enemies' turn. With Alazkan's poison and first strike, his copy hurts.

**AI: Partial.** Its Python effect is not modelled, so it keeps FfH's flat weight of 50, and Alazkan casts it at the end of nearly every turn. Created then, the copy never acts: it only stands as an extra defender on his plot until our next turn. Nothing uses it to attack. The weight also keeps Alazkan's Hidden Nationality, since Declare Nationality is worth one point less (49).

### Morale (`SPELL_MORALE`)
*Unit spell · Flagbearer (Bannor, Fanaticism, under Crusade) · range 1 · our living units*

**What it does.** Every living unit of our team within one plot, except animals and beasts, gains Morale: +10% attack, defense and magic defense and +10% city attack. Each turn it has a 10% chance to wear off.

**Playing it well.** Keep a Flagbearer in every attacking stack under Crusade: one cast a turn lifts the whole stack by a tenth, and a little more against cities, for the price of one 120-hammer unit.

**AI: Valued.** `magic.rs` models the promotion. Before an attack it is a Bless-phase cast on the attackers (`magic::bless`, +10% attack, defense, magic defense and city attack on each). At the end of the turn it is valued by the defense it adds through the enemies' turn (`magic::ours_worth`), since it can wear off. docs/AI.md ("Unique units in play") records that a Flagbearer in a stack casts it every turn, but the Bannor train one in only 18% of the games they could (it is trained only by the generic Defense and Attack roles, where it competes on its ratings).

### Peace (`SPELL_PEACE`)
*Hero spell · Corlindale (Elohim) · while at war with a civilization · the caster dies · AI weight 0*

**What it does.** The player makes peace with every civilization it is at war with (not the barbarians, nor a crusade's Host, which makes none), and the Armageddon counter is halved. Corlindale dies. It needs one war it can end, and is not possible under Permanent War or Peace. Under Always War it does not end a war between a human (or a human's vassal) and an AI, which would be declared again at once.

**Playing it well.** An emergency exit from a war you are losing on several fronts, and a way to push back Armageddon. It costs a 300-hammer hero, so use it when the war would cost more. A lost war ended this way still leaves the enemy free to declare again later.

**AI: Unused.** It keeps FfH's terms: the caster's sacrifice is worth minus its level times its power, and Corlindale's power is his AI weight of 200, so the value is always negative and it is never cast. The AI's wars end through diplomacy instead.

### Peace (`SPELL_PEACE_SEVEN_PINES`)
*Improvement spell · any unit on the Seven Pines, in our borders · while at war with a civilization · once · AI weight 0*

**What it does.** As Peace (`SPELL_PEACE`), with the same conditions: peace with every civilization we are at war with, and the Armageddon counter halved. The caster survives, and the Seven Pines lose this power after one cast.

**Playing it well.** If the Seven Pines lie in your land, keep a unit there and use it when a war turns bad, or to slow Armageddon.

**AI: Incidental.** A unit of ours that ends the turn on the Seven Pines casts it when the AI wants peace in every war the cast would end (`casting::seven_pines_peace`, `diplomacy::want_peace`). Nothing sends a unit there, and the Armageddon counter is not weighed.

### Pillar of Fire (`SPELL_PILLAR_OF_FIRE`)
*Hero spell · Chalid Astrakein (Empyrean hero) · range 2 · AI weight 0*

**What it does.** Of the plots within two that hold only units at war with the caster, it picks the one where half their ratings add up highest (FfH: 5 x strength, docs/PORTING.md). Every unit there takes fire damage: two draws of up to 50, raised by the caster's spell damage, less its resistance, to at most 75%. It may also set fire to the forest or jungle of the target plot.

**Playing it well.** Chalid's siege strike: burn the strongest stack, the city garrison or the doomstack in reach, by up to three-quarters, before your army attacks. Fire resistance and neutral units on the plot make it pick another target.

**AI: Valued.** `magic.rs` models its Python (`Py::PillarOfFire`, valued like Crush, on the plot the rule picks: `spells_a::pillar_of_fire_target`). It is cast before attacks and at the end of the turn on enemies that can reach us. Chalid is trained as a hero (`production::role_ok`, Hero role) and, with attack 70, plays as an army unit (`units::role_of`), so he is often within two plots of a strike's target.

### Rage (`SPELL_RAGE`)
*Horseman spell · Buboes (an Armageddon unit of the barbarians) · range 1 · resistable · living units*

**What it does.** Every living unit within one plot, of any owner, that fails to resist gains Burning Blood: +20% attack, defense and magic defense, +1 move, Blitz and immunity to fear, a 10% chance a turn to wear off, and a 20% chance a turn to turn the unit barbarian.

**Playing it well.** For the barbarians it is a recruiting drive: cast next to the civilizations' stacks, some of their units will defect each turn. Civilizations facing the Buboes should keep valuable units out of its reach and kill blooded units before they turn.

**AI: Partial.** The barbarians cast by FfH's terms (`casting::ffh_value`): the added promotion counts as Burning Blood's worth to the caster itself (`units::promotion_value`), halved for being resistable. That is positive, so the Buboes cast it whenever a unit in reach can take it, whether the targets are civilization units that may defect or its own barbarians.

### Read the Grimoire (`SPELL_READ_THE_GRIMOIRE`)
*Equipment spell · a unit with the Infernal Grimoire · not for the AI (no `allow_ai`)*

**What it does.** A random page: 20% the caster summons a Spectre onto the map for a turn, 20% it
gains Unholy Taint, 20% it casts Wither on the map (10 death damage, to 40%, and Withered on living
enemies within one tile), 10% it summons a Pit Beast, 10% it casts Burning Blood, 10% it becomes a
Demon, and 10% it dies.

**Playing it well.** A gamble with a one-in-ten death. Read it with an expendable unit (a puppet or a cheap carrier), never with a hero.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (since 2026-10-27 the rules no longer refuse it to AI players; `casting::castable_spells` keeps such spells out, docs/PORTING.md, "A spell's `bAllowAI` is the AIs' to apply").

### Recruit (`SPELL_RECRUIT`)
*Hero spell · a unit with Recruiter (Donal Lugh of the Bannor; the Great Commander) · in a city · once*

**What it does.** It recruits population / 3 + 1 units in the city, twice that with a Temple of the Order. Each unit is a random class from six lines, as advanced as the player's techs allow: Scout to Hunter to Ranger, Scout to Hunter to Assassin, Scout to Horseman to Horse Archer, Scout to Horseman to Chariot, Warrior to Axeman to Champion, Warrior to Archer to Longbowman. A class the civilization lacks is passed over for the one before it, and a line it has nothing of for another line. The caster loses Recruiter. Any caster but Donal dies.

**Playing it well.** Once a game, an army for free: take Donal to your largest city (one with a Temple of the Order doubles it) and recruit when your techs make the recruits Champions, Rangers and Longbowmen. Size 12 gives 5 units, or 10 with the temple.

**AI: Directed.** `magic.rs` models it (`Py::Recruit`, `magic::recruit_value`): a unit's worth for each recruit, in the first city of ours that gives two or more (or as many as our best city). `civs/bannor.rs` casts it at the start of the Bannor's turn, before units move, so Donal recruits before the army takes him away. The census went from 0 to 1 recruit cast per Donal (docs/AI.md, "Unique units in play"). It does not wait for better techs or a Temple of the Order. A Great Commander is valued the same way, and nothing counts its death: one that ends a turn in a city of ours of size 3 or more casts Recruit there (`magic::turn_value`). That happens if it holds in the capital when no golden age can start (`units::great_person`).

### Recruit Mercenary (`SPELL_RECRUIT_MERCENARY`)
*Wonder spell · any unit of the owner of the Guild of the Nine · in our city · 180 gold*

**What it does.** For 180 gold, the civilization's Mercenary unit appears in the city, with its moves and cast used for the turn. Magnadine's hire gets Loyalty.

**Playing it well.** Gold into soldiers on the spot: when a city is about to be attacked, or to replace losses at the front without waiting for production. It is expensive, so keep it for emergencies.

**AI: Valued.** As an emergency defender (`magic::mercenary_value`): in a city of ours when the enemies in sight within two plots outweigh all our fighters in it, and the gold left covers the reserve of a hurry (30, 5 a city, and the gold the civilization keeps). The Mercenary then counts the 600 gold it is worth in an event, against its 180; each further unit in the city asks again with the hired ones counted, so the hiring stops once the city holds. A hire that another unit in the city can make does not hold a caster back from a strike or the barrage (`magic::without_shared_hire`). The rules' AI-only gate also applies (never for the Khazad, only with a unit at war within one plot; docs/AI_ONLY_RULES.md, A2).

### Sever Soul (`SPELL_SEVER`)
*Unit spell · Divided Soul (the Sidar Hunter) · summons a Severed Soul until our next turn*

**What it does.** It summons a Severed Soul: attack 0, defense 0, flying, an elemental that can only defend, gone at the start of our next turn. The Severed Soul can cast Call Form to pull its Divided Soul to itself.

**Playing it well.** Scout ahead with the flying Severed Soul, over water and mountains, then use Call Form to teleport the Divided Soul there: a two-step jump for a scout or raider.

**AI: Unused.** `magic.rs` understands it as a summon (`magic::understood`), but a summon is worth the fight it would take, and a unit of attack 0 takes none (`magic::summon_fight`), so its value is 0. FfH's summon value is its attack rating (`casting::summon_value`), 0 too. Call Form has no `allow_ai` anyway. It is never cast.

### Sirona's Touch (`SPELL_SIRONAS_TOUCH`)
*Wonder spell · any living unit of the owner of the Shrine of Sirona · once a turn for the player · does not use the unit's cast*

**What it does.** The caster heals 15 damage. The shrine gives the power once a turn to its owner (`FEAT_HEAL_UNIT_PER_TURN`), to any one unit, and the cast does not cost that unit its own spell. Not cast in an invested city.

**Playing it well.** A free heal every turn: use it on your most valuable wounded unit (a hero, a high-level mage), every turn, before it acts.

**AI: Valued.** Cast every turn once the units have moved, on the unit with the highest rating among those hurt by 15 or more, the rules' AI-only gate (`casting::sironas_touch`); a unit whose Hidden the cast would end is passed over.

### Snowfall (`SPELL_SNOWFALL_GREATOR`)
*Avatar spell · Auric Ascended (the Illians' Ascension ritual) · range 2 · units not on our team*

**What it does.** Every unit not on our team within two plots (not on the caster's own plot) takes cold damage, about 80 on average (a roll of 40-119, raised by the caster's spell damage, then two draws of up to that), less its resistance, up to 100%, so it can kill. Every land plot in range that is not snow becomes snow for 6-17 turns, and flames and smoke there are put out.

**Playing it well.** The god of winter's area strike: in a single cast it shatters a city's garrison or a field army within two plots, before Auric Ascended (attack 300 +300 cold) walks in. Keep neutral units out of the blast, since damaging them can start a war.

**AI: Valued.** `magic.rs` models the damage (`magic::understood`), and rules the cast out when it would damage a neutral (`magic::reached_value`; so does the fallback, `casting::ffh_value`, since 2026-12-23). Before an attack and at the end of the turn it is valued by the hit points it takes from the enemies in reach. Auric comes from the Ascension project, which the Illian AI builds after The Draw, itself built only when one city can finish both in time (`civs/illians.rs`, `ritual` and `draw_pays`).

### Spellstaff (`SPELL_SPELLSTAFF`)
*Equipment spell · a unit with the Spellstaff (the Amurite Wizard has it from birth) · after it has cast this turn · does not use the cast*

**What it does.** It breaks the Spellstaff (the promotion is removed) and restores the caster's cast, so it can cast another spell this turn. It works once per staff.

**Playing it well.** Save it for the turn a second spell decides a fight: Snowfall on a garrison
twice, or a Dispel Magic and then Domination. Only map spells use it: battle spells and bound
summons take no cast. Spending it on a quiet turn wastes it.

**AI: Unused.** `magic.rs` understands it (a removed promotion), but its removal is on the caster only (`buff_caster_only`), which `magic::reached_value` skips, so it is worth 0. FfH's terms count the lost Spellstaff (`ai_weight` 150) against it. It is never cast, so a Wizard casts once a turn like any other caster.

### Spores (`SPELL_SPORES`)
*Beast spell · Myconid (the Khazad Beastmaster) · range 1 · resistable · living units not on our team · held on their next 2 turns*

**What it does.** Every living unit not on our team within one plot (not on the caster's own plot) that fails to resist cannot move on its next 2 turns (`immobile_turns` 3: the timer loses one as each turn of the unit's owner starts). A unit already held is not held longer, and the spell is refused when no other is in range. It works on neutral units too.

**Playing it well.** Pin an invading stack in place for two of its turns while your cannons and attackers grind it down, or hold the defenders of a city in place. Undead, golems and other units that are not alive ignore it.

**AI: Valued.** `magic.rs` models the immobility (`magic::reached_value`): 25 for each of its own turns it loses (two) for each enemy that can attack, before attacks for the enemies around the target, and at the end of the turn on enemies that can reach us. The census saw Myconids cast it 16 times each (docs/AI.md, "Unique units in play"). Immobilizing neutral units costs nothing in the valuation (only neutral damage rules a cast out).

### Steal (`SPELL_STEAL`)
*Recon spell · a recon unit of the Council of Esus, Esus as state religion · AI weight 50*

**What it does.** The caster tries to take every piece of equipment held by units of other teams on its plot, and every equipment building in a foreign city it stands in. Each item has a 21% chance to start a war with the victim (the city's owner for a building) instead, and otherwise passes to the caster as its promotion. A living Barnaxus keeps his Pieces, and an item the caster already has is left alone.

**Playing it well.** An Esus thief's tool for the world's artifacts: Orthus's Axe, the Godslayer,
the Crown of Akharien, the Dragon's Hoard or Sylivan's Perfect Lyre kept in a city. Get onto the
plot (Hidden Nationality helps) and steal. Every item is a one-in-five chance of war, so do it only
to rivals you would fight.

**AI: Incidental.** Its Python effect is not modelled, so it keeps FfH's flat weight of 50. An Esus recon unit casts it at the end of a turn on which it happens to share a plot with a foreign unit carrying equipment, or stand in a foreign city holding an equipment building; since 2026-12-23 only if we are at war with the victim or plan it (`casting::unplanned_war`), since a theft may start one. Nothing sends recon units to do so.

### Teach Spellcasting (`SPELL_TEACH_SPELLCASTING`)
*Hero spell · Govannon (Amurites) · units of ours in his stack · AI weight 0*

**What it does.** Every living unit of ours in Govannon's stack (not animals or birds) gains each
first-level sphere promotion Govannon has (Air I to Water I) that it lacks, and Channeling I. They
know those rank-1 spells: the map spells and auras, and in a battle one of them as an innate spell
("Battle spells" above).

**Playing it well.** Govannon turns soldiers into casters: he has the two spheres you choose for
him, so choose them for what every soldier gets: Body (Haste for the stack, Quicken in battle),
Enchantment (Keen Edge), Death (a Skeleton for each unit). Then stack him with an army and cast.

**AI: Directed.** FfH values it at 0 (all Python). `casters::govannon` casts it where it teaches most: here if `magic::teach_value` is 40 or more (about a Combat I), else at the stack or city of ours (within 10 turns, on our land, no enemy in sight) worth most for the walk. With nothing worth teaching he fights as a hero.

### Wane (`SPELL_WANE`)
*Unit spell, Sidar · a living Sidar unit of level 5 or more, not an animal, beast or immortal · up to 4 Shades · no `allow_ai`*

**What it does.** The unit becomes a Shade (attack 20, defense 20; at most four per player), which cannot move or cast on the turn it is made. A Shade can join a city as a Great Bard, Sage, Merchant or Engineer specialist.

**Playing it well.** Retire veterans that have outlived their usefulness into super specialists: four extra great-person specialists in your best cities. Defend those cities well, since the specialists are lost with them.

**AI: Directed.** Having no `allow_ai` keeps it from the generic casting (`casting::castable_spells`); `civs/sidar.rs::wane` retires one level 5+ unit a turn, only with no war on or prepared, from one of our cities whose garrison can spare it (heroes, limited classes and casters stay). The Shade is then played as a great person (`UNITAI_SCIENTIST`).

### Whiteout (`SPELL_WHITEOUT`)
*Recon spell, Illians · an Illian Assassin on snow · caster only · AI weight 50*

**What it does.** The Assassin gains Hidden: invisible, +1 first strike, lost when it fights or casts. It needs a snow plot and must not be hidden already.

**Playing it well.** The Illians' stealth: hide assassins in the snow around your lands, then strike wounded units or scouts with the extra first strike, or slip through enemy lines unseen.

**AI: Partial.** `magic.rs` models the promotion on the caster, and the turn value adds its flat `ai_weight` of 50 (`magic::turn_value`). So an Illian Assassin standing on snow casts it at the end of the turn, for that weight more than for the small first-strike gain. Research heads for the Assassin's tech as the Illians' own content, and a city with a Hunting Lodge trains one when they have none (`civs/own.rs`, `own_caster`). Nothing uses the invisibility: assassins are not sent to snow, and hidden units are played like any other.

## Abilities

### Add to City (`SPELL_ADD_TO_CITY`)
*Ability · caster: a Manes (Infernal demon, attack 20 +10 unholy, defense 20) · in a city of its own · sacrifices the caster · +1 population*

**What it does.** The Manes dies and its city gains one population. It needs a city the caster's owner holds (`in_city_only` + `in_borders_only`), and not an outpost at its maximum population (2). Manes reach the Infernals as their starting units, as two gifts (each a chance) whenever a living unit of the Council of Esus, the Ashen Veil or the Octopus Overlords, or a Death or Entropy caster, is killed anywhere, and from razed cities founded by an Evil civilization other than the Infernals or by a Neutral one (`ffh/events.rs`, `custom.rs::cf_gift_unit`); for an AI Infernal the rules turn a gifted Manes straight into population (100 - 5 x population)% of the time, except in a full outpost (docs/AI_ONLY_RULES.md A3k).

**Playing it well.** Infernal cities ignore food (`ignore_food`) and never grow on their own, so Manes are their population. Keep a Manes or two per city as cheap garrison and upgrade fodder (they upgrade to Warrior, Scout, or Imp), and add the rest where a citizen is worth most: cities with good mines and specialist slots, below their happy cap. A unit of attack 20 is worth far less than a working citizen once the borders are safe.

**AI: Directed.** FfH's terms would never cast it: +50 for the population against the caster's sacrifice (level x 450 for a Manes), -400 at level 1 (`casting::ffh_value`). The Infernal hooks do it instead (`civs/infernal.rs`): `Infernal::unit` walks a lone Manes outside our cities, or one a full outpost can spare, to the nearest city that is not a full outpost, and `Infernal::turn` casts Add to City for each Manes in one of our cities while the other defenders there still meet `units::garrison_quota` (1, 2 in the capital, more under threat), so the last defenders stay units. docs/AI_LOG.md ("Manes added to cities") records why: the first version, one defender kept, gave population +5.0 but cost a third of the army; the quota version is the one in the code.

### Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_DARK_ELF`)
*Ability · caster: a Balseraph Slave with the Dark Elf race (shown as "Elven") · in a city of its own · sacrifices the caster · creates an Elf Cage · AI weight 30*

**What it does.** As Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_HUMAN`), for a slave taken from dark elves (the Svartalfar's race promotion, `PROMOTION_DARK_ELF`, whose name reads "Elven"); it creates the same Elf Cage as the elf variant, so a city holds one elf in its show whichever kind of elf it is.

**Playing it well.** As for the elf variant: a Svartalfar neighbour at war is the source of these slaves.

**AI: Partial.** As Add to Freak Show (human): cast at the end of the turn by FfH's terms when the slave stands in a city of ours without an Elf Cage.

### Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_DWARF`)
*Ability · caster: a Balseraph Slave with the Dwarven race · in a city of its own · sacrifices the caster · creates a Dwarf Cage · AI weight 30*

**What it does.** As Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_HUMAN`), for a slave taken from dwarves (Khazad, Luchuirp), creating a Dwarf Cage.

**Playing it well.** As for the human cage; dwarven slaves come from wars on the Khazad or the Luchuirp.

**AI: Partial.** As Add to Freak Show (human), for the Dwarf Cage.

### Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_ELF`)
*Ability · caster: a Balseraph Slave with the Elven race · in a city of its own · sacrifices the caster · creates an Elf Cage · AI weight 30*

**What it does.** As Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_HUMAN`), for a slave taken from elves (`PROMOTION_ELF`: the Ljosalfar), creating an Elf Cage; the dark elf variant fills the same cage.

**Playing it well.** As for the human cage; one elf per city, from either kind of elf.

**AI: Partial.** As Add to Freak Show (human), for the Elf Cage.

### Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_HUMAN`)
*Ability · caster: a Balseraph Slave with no race · in a city of its own · sacrifices the caster · creates a Human Cage (+1 happy, +1 culture, +1 Great Bard point) · AI weight 30*

**What it does.** The slave dies and the city gets a Human Cage: +1 happiness, +1 culture (not lost with obsolescence) and +1 Great Bard point a turn. A city can hold one cage of each kind (human, elf, dwarf, orc: the spell is refused where the cage stands, `unit_can_create_building`), so four slaves of four races make +4 happiness, +4 culture and +4 Great Bard points. Only the Balseraphs can cast it, and the slave must have no race (`reqAddToFreakShowHuman`). Slaves come from Slavery's 25% enslavement of beaten living units, the Balseraphs' Taskmaster and Courtesan (25% each), and Buy a Slave; an enslaved unit keeps the loser's race (`unit/combat.rs`), which picks the cage.

**Playing it well.** A Balseraph war economy: run Slavery, fight a neighbour of another race, and walk one slave of each race into every city, the cities at their happy cap first. Further slaves are 50%-work-rate workers, Arena fodder or Sell a Slave gold. A 60-hammer slave for a permanent happy face, a culture point and Great Bard points is a good trade in any city that lacks that cage.

**AI: Partial.** No logic names it; FfH's terms value it at the end of the turn (`casting::end_turn`, ability, so `casting::ffh_value` also under `magic.rs`): the cage's building value (`production::building_value`: the happy face at 35-180 by the city's room, the culture point 40, the Great Bard point 40) + 30, minus the caster's sacrifice, which is 0 for a slave (attack and defense 0). So every Balseraph slave that ends a turn in a city of ours lacking its cage is caged. What it misses: the AI never takes a slave to a city for it (slaves are workers, `workers::worker`, and reach cities only on their way), the worker lost is not weighed, and nothing seeks the slaves (`civs/balseraphs.rs` handles only Loki).

### Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_ORC`)
*Ability · caster: a Balseraph Slave with the Orcish race · in a city of its own · sacrifices the caster · creates an Orc Cage · AI weight 30*

**What it does.** As Add to Freak Show (`SPELL_ADD_TO_FREAK_SHOW_HUMAN`), for a slave taken from orcs (Clan of Embers units, barbarian orcs), creating an Orc Cage.

**Playing it well.** As for the human cage; barbarian orcs are the easiest source, so this is usually the first cage after the human one.

**AI: Partial.** As Add to Freak Show (human), for the Orc Cage.

### Add to Wolf Pack (`SPELL_ADD_TO_WOLF_PACK`)
*Ability · caster: a Doviello Wolf (attack 20, defense 20) · a Wolf Pack of its owner on the plot · sacrifices the caster · the pack gains the next Empower (+10%, up to five) · AI weight 100*

**What it does.** The wolf dies and a Wolf Pack in its stack gains the lowest Empower promotion it lacks (Empower I to V, each +10% attack and defense; `spellAddToWolfPack`). It is refused once the pack has Empower V.

**Playing it well.** Five wolves for +50% on one pack (attack 30) is a poor trade; it pays only for a pack with experience and promotions worth concentrating, or to cut the support of surplus wolves. Usually keep wolves as separate units for screening, pillaging and finishing wounded units.

**AI: Unused.** FfH's terms give it 100 minus the sacrifice, level x 300 for a wolf (`casting::unit_value`: its attack power 200 and half its defense power, 100), so -200 at level 1 and worse with levels (`casting::ffh_value`); no civilization hook changes it (`civs/doviello.rs` values only the worker upgrades) and `magic.rs` finds nothing to value before attacks. It is never cast.

### Arena Battle (`SPELL_ARENA_BATTLE`)
*Ability · caster: a melee or recon unit, or a Slave · in a city with an Arena (the Balseraphs' Training Yard) · 50% death · AI weight 10, no `allow_ai`*

**What it does.** The city gets +1 happiness for 3 more turns (the happiness timer) whatever happens. Then a coin flip (`spellArenaBattle`): the unit survives with 1-6 experience and its damage set to 25 (a unit hurt worse is healed to that), a surviving Slave becoming a Warrior, or it dies.

**Playing it well.** Feed the arena with slaves: a slave that wins becomes a Warrior with experience, one that loses was a 60-hammer worker, and the happiness comes either way. Use it in a city one face short, and to promote a melee unit only when losing it costs little.

**AI: Directed.** Having no `allow_ai` keeps it from the generic casting (`casting::castable_spells`); `civs/balseraphs.rs::arena` casts it each turn in every Arena city with an unhappy citizen and no games running (happiness timer 0): a Slave first, else the cheapest tier-1 unit that cannot defend or that the garrison can spare (`units::garrison_quota`).

### Breathe Fire (`SPELL_BREATH_FIRE`)
*Ability · caster: a dragon (Dragon promotion: Abashi, Eurabatres, Drifa; not Acheron, who is Held) · summons a Meteor for one attack*

**What it does.** Summons a Meteor (`UNIT_METEOR`) on the dragon's plot: attack 0 +60 fire, flying, immune to first strikes, collateral damage on up to 4 more units (100, to 60% at most), and it explodes in its attack (suicide). Its death causes no war weariness. Any unit with the Dragon promotion can cast it once a turn: Abashi (Sheaim), Eurabatres (Kuriotates), and the Illians' Drifa (Stir from Slumber). The barbarians' Acheron has the promotion too, but is Held and never casts.

**Playing it well.** Free collateral every turn: breathe on the enemy stack or city before the dragon and the army attack, so every defender is softened; the Meteor ignores first strikes, so it is good against archers in cities. Against fire-immune or fire-resistant defenders it does little.

**AI: Valued.** By the hit points the Meteor's fight takes, collateral damage included, as any summon that attacks at once (`magic::summon_value`; the one ability `magic::understood` takes). Before a strike the dragon next to the target breathes first (`magic::cast_phases`); at the end of the turn, and in the barrage before the units move, the same fight counts four fifths, and the Meteor attacks at once the target where its odds are best, at 5% or better (`casting::summons_attack`). The dragons are trained as heroes (`production::role_ok`, Hero).

### Buccaneer Crew (`SPELL_CREW_BUCCANEERS`)
*Ability · caster: a naval unit with strength 1+ · in a city · swaps the crew: Buccaneers (+1 strength, -1 move) · no `allow_ai`*

**What it does.** The ship takes the Buccaneers promotion (+1 strength: +10 attack and defense in the data; -1 move) and loses Longshoremen or Skeleton Crew if it had one (`reqCrewBuccaneers`: not already Buccaneers, strength 1+, and one free cargo space if the ship gives up a Skeleton Crew). Crews change only in a city, and Crew Normally removes them.

**Playing it well.** For warships that fight rather than travel: a Frigate or Man-o'-War hunting pirates or holding a strait gains a sixth of its strength for one move. Change back in port before a long voyage.

**AI: Unused.** No `allow_ai` (`unit_can_cast`); the rules' AI-only clause (Frigates and Men-o'-War only) is dead code (docs/AI_ONLY_RULES.md A2). The warships (`warships.rs`, since 2026-11-11) never change crews.

### Buy a Slave (`SPELL_SLAVE_TRADE_BUY`)
*Ability · any unit · in a city of its own · 30 gold · needs the Undercouncil's Slave Trade resolution · no `allow_ai`*

**What it does.** Creates a Slave in the city (`spellSlaveTradeBuy`): 60% no race, 10% Dwarven, 10% Elven, 20% Orcish. Any unit of a player whose Slave Trade resolution has passed can cast it, once a turn.

**Playing it well.** 30 gold for a 60-hammer worker is cheap labour, and for the Balseraphs it is a mixed supply of cage fillers (one cage per race per city) and Arena fodder; the Doviello can turn slaves into warriors. Buy in the turns after the vote, while gold is spare.

**AI: Unused.** No `allow_ai` (`unit_can_cast`).

### Convert City (`SPELL_CONVERT_CITY_BASIUM`)
*Ability · caster: Basium (Mercurian hero) · in a city with the Mercurian Gate that is not his owner's · the city becomes his, +300 culture · AI weight 1000*

**What it does.** The city with the Mercurian Gate passes to Basium's owner (`player_acquire_city`) and gains 300 of his culture (`spellConvertCityBasium`). When a player completes the Mercurian Gate, the Mercurians join its team and Basium appears in the gate city with six Angels, a Settler and two Workers (`ffh/events.rs::ev_mercurian_gate`); this spell then hands them that city, their first. Under One City Challenge a human with a city cannot cast it.

**Playing it well.** The builder gives the gate city to its new teammate, so build the gate in a city you can spare that sits where an angelic ally helps, not in your capital. A human builder is offered control of the Mercurians at once.

**AI: Valued.** No logic names it; FfH's weight decides (`casting::ffh_value`: no other term applies, + 1000) and the requirement allows it only where it is meant, so Basium casts it at the end of any Mercurian turn he ends in the gate city. Nothing holds him there (he is an army unit to `units::role_of`, and `civs/mercurians.rs` handles only their settler), but he starts in it, and the measured games show the Mercurians holding that one city (docs/AI.md, "Measured over the games they join").

### Convert City (`SPELL_CONVERT_CITY_RANTINE`)
*Ability · caster: Rantine (Clan of Embers hero, attack 40, defense 40) · in a barbarian city whose barbarian units are no stronger than him · the city becomes his · AI weight 1000*

**What it does.** A barbarian city where no barbarian unit on the plot has a rating above Rantine's
becomes his owner's (`reqConvertCityRantine`, `player_acquire_city`), without a fight. In a True
Wonder stronghold it works too, but consumes him (the owner's rule, 2026-12-19; docs/CARDS.md). The
Clan is at peace with the barbarians (Barbarian trait), so Rantine walks in. Under One City Challenge
a human with a city cannot cast it.

**Playing it well.** The Clan's cheapest expansion: watch the barbarian towns near you and walk
Rantine in while they hold warriors, archers and axemen, before they get stronger units; each level
raises his rating and so widens what he can take. A stronghold costs you the hero, so give it to him
last, for a Wonder worth more than he is. Keep him out of wars where he would die for little.

**AI: Directed.** `civs/clan_of_embers.rs::rantine` sends him, while no civilization is at war with
us and he has 20 damage or less, to the nearest barbarian city within 15 turns whose visible
barbarian units are no stronger than him, and casts on arrival (or at once when he already stands in
one); he goes to a stronghold only when no plain city he can convert is in that reach
(`rantine_target`). The generic end-of-turn choice would also cast it at 1000
(`casting::ffh_value`), but counts it 0 in a stronghold. docs/AI.md: +1.2 cities at turn 300 (t
3.2), share +93 in the leave-one-out.

### Create Battering Ram (`SPELL_CREATE_BATTERING_RAM`)
*Ability · caster: a Khazad melee unit on a Forest · Engineering · takes 3 turns · clears the forest, a permanent Battering Ram · no `allow_ai`*

**What it does.** After a 3-turn delay the forest is cut (`spellCreateBatteringRam`) and a Battering Ram (siege, HP 40, attack 10, defense 6, 1 move, bombards a city: 25% of each guard's HP a turn, less the walls' bombard defense, and half that on its soldiers) joins for good; the rules keep the rams fewer than the player's units (`unit_can_create_unit`).

**Playing it well.** Khazad siege without hammers: before a war, have a few axemen in forests next to the front cut rams, then bombard the guards and attack with the melee units. Use forests you meant to clear anyway.

**AI: Unused.** No `allow_ai` (`unit_can_cast`). The Khazad get siege engines from their Siege Workshop instead (docs/AI.md, "Unique units").

### Create Den (`SPELL_CREATE_DEN_BEAR`)
*Ability · caster: a Bear (animal, attack 50, defense 50) · alone, undamaged, on unowned flat tundra with no improvement and no mana, no Bear Den within 4 · a Bear Den, the bear returns to the wild · AI weight 300*

**What it does.** The plot gets a Bear Den (a lair that spawns bears), and the caster is replaced by a barbarian Bear standing on it (`spellCreateDenBear`): its owner loses the unit. It needs the lairs option on, and an adjacent land plot that is passable and has no unit or city, for the caster to step to (`reqCreateDenBear`).

**Playing it well.** For the barbarians this is how animals spread lairs. A player who has a bear
(tamed by a Satyr's Mesmerize Animal, or trained through a Beast Market) should almost never cast it: it gives away a unit of attack and defense 50
and puts a bear spawner on the map; keep the bear as a fighter or have it build its Dancing Bear in
a city (the bear's build list) instead.

**AI: Partial.** For the barbarians alone: FfH's weight values it (`casting::ffh_value`: 300), so any
bear of theirs that meets the conditions at the end of its turn casts it. A civilization's bear never
does (`casting::gives_itself_away`), though an animal-AI one (`units::role_of`: `UNITAI_ANIMAL`)
still roams like a barbarian's.

### Create Den (`SPELL_CREATE_DEN_LION`)
*Ability · caster: a Lion Pride (animal, attack 40, defense 40) · same conditions on flat plains, with a Lion Den · AI weight 300*

**What it does.** As Create Den (`SPELL_CREATE_DEN_BEAR`), with a Lion Den (spawning lions) and the pride replaced by a barbarian Lion on it.

**Playing it well.** As for the bear: a barbarian mechanic; a captured pride is better kept, or built into its Lion Cage.

**AI: Partial.** As Create Den (bear): cast for its flat weight by the barbarians' prides alone.

### Crew Normally (`SPELL_CREW_NORMAL_CREW`)
*Ability · caster: a naval unit with a special crew · in a city · removes Buccaneers, Longshoremen and Skeleton Crew · no `allow_ai`*

**What it does.** Returns a ship with any of the three crews to its normal crew (`reqCrewNormalCrew`: it must have one, and a ship with a Skeleton Crew one free cargo space), removing the crew's bonus and its drawback.

**Playing it well.** The reset between jobs: a transport back from an invasion drops Skeleton Crew to fight at full strength again, a warship leaving patrol drops Buccaneers to regain its move. Crews change only in a city, so plan the swap at the last port.

**AI: Unused.** No `allow_ai` (`unit_can_cast`); the requirement's AI clause even refuses it to every AI (docs/AI_ONLY_RULES.md A2, dead code).

### Declare Nationality (`SPELL_DECLARE_NATIONALITY`)
*Ability · caster: a unit with Hidden Nationality · removes it for good · AI weight 50*

**What it does.** The unit loses Hidden Nationality and becomes an ordinary unit of its owner. While hidden, a unit looks barbarian to others outside its owner's cities, enters any territory, is always hostile (it may attack, and be attacked by, anyone without a war), and never captures cities or units (`unit/movement.rs`, `unit/lifecycle.rs`, `unit/promotions.rs::unit_is_no_capture`). Hidden from birth: Nightwatch and Shadowrider (Council of Esus), Alazkan, the Black Wind, Mistform, Pirates and Privateers; the Mercenary of Magnadine's hire gets it, and the Mask spell gives it.

**Playing it well.** Hidden nationality is the point of these units: raid, pillage and kill a rival's workers and settlers while at peace, without diplomatic cost. Declare only when the unit must take a city or capture, or when a garrison should stop drawing attacks from every passer-by. There is no way back.

**AI: Partial.** FfH's terms: the promotion removed at its minimum value (1) and the weight 50, so 49 (`casting::ffh_value`), and the rules' AI-only gate keeps it from Pirates and Privateers (`UNITAI_PIRATE_SEA`), animals, hidden or invisible units and the barbarians (`reqDeclareNationality`, docs/AI_ONLY_RULES.md A2). Every other AI unit with Hidden Nationality casts it at the end of its first turn when nothing else is worth more: Nightwatch, Shadowriders, Alazkan and the Black Wind become ordinary units at once. Nothing in ffh-ai uses hidden nationality for raids at peace.

### Drop Crown of Akharien (`SPELL_DROP_CROWN_OF_AKHARIEN`)
*Ability · caster: a unit carrying the Crown of Akharien · in a city of its own without it · rebuilds the wonder there*

**What it does.** The Crown of Akharien is a world wonder (Arcane Lore, 900 hammers: +2 research, +100% research, +2 culture, +2 Great Sage points) that a unit can pick up from its city (Take Crown of Akharien, building) and carry as equipment, immune to spells cast on the map and to auras (not to battle spells) while it holds it; a carrier that dies leaves it on its plot as an equipment unit, which an enemy moving in always captures (`unit/lifecycle.rs`), and the Take spells (unit, promotion) pick it up again. Dropping it in a city of its own that lacks it rebuilds the wonder there, without freeing the class for anyone else (`ffh/spells_b.rs` test).

**Playing it well.** Move the Crown to the city with the most research, where +100% is worth most (usually the capital or the Great Library city). Carry it with an escort and never near a front, since the carrier's death gives it to the enemy; capturing a carrier is the cheap way to take a rival's wonder.

**AI: Incidental.** The AI never takes the wonder out of a city (the building Take spells are no `allow_ai`), so it holds the Crown only after a unit of ours picked up a dropped one (Take ... unit or promotion, AI-castable). Then FfH's terms drop it in the first city of ours where the carrier ends a turn: the wonder's building value (`production::building_value`: research, the 100% on the city's rate, culture, Great Scientist points, and +300/+400 for the leaders whose favourite it is) minus the promotion's minimum value (`casting::ffh_value`). No logic carries it to the best city.

### Drop The Dragon's Hoard (`SPELL_DROP_DRAGONS_HORDE`)
*Ability · caster: a unit carrying the Dragon's Hoard · in a city of its own without it · creates The Dragon's Hoard there*

**What it does.** As Drop Crown of Akharien, for The Dragon's Hoard (`BUILDING_THE_DRAGONS_HORDE`): +4 gold, +8 culture, free Gems and Gold, and Enchanted Blade (+20%) for the units in the city. A barbarian city that trains Acheron gets it, Acheron stays there (Held), and while the city is barbarian it now and then spawns Disciples of Acheron (`ffh/events.rs`); taking the city (conquest keeps it) or carrying the hoard away ends that.

**Playing it well.** Kill Acheron and take his city: the hoard comes with it. If the city is poor or exposed, carry the hoard to a safe core city; the two resources count wherever it stands.

**AI: Incidental.** As Drop Crown of Akharien: held only after a pickup of a dropped hoard, dropped in the first city of ours where the carrier ends a turn, valued by the gold and culture (the free resources and Enchanted Blade are invisible to `production::building_value`). The AI gets the hoard mainly by conquering Acheron's city, which needs no drop.

### Drop Syliven's Perfect Lyre (`SPELL_DROP_SYLIVENS_PERFECT_LYRE`)
*Ability · caster: a unit carrying Syliven's Perfect Lyre · in a city of its own without it · rebuilds the wonder there*

**What it does.** As Drop Crown of Akharien, for Syliven's Perfect Lyre (Drama, 900 hammers: +4 culture, +100% culture, +2 Great Bard points).

**Playing it well.** Carry it to the city whose culture matters most: a border city losing tiles to
a neighbour.

**AI: Incidental.** As Drop Crown of Akharien, valued by its culture and Great Bard points (and the leader-favourite bonus).

### Explore Lair (`SPELL_EXPLORE_LAIR_AIFON_ISLE`)
*Ability · caster: a ship on Aifon Isle (shown as "Maenalus"), a unique ocean site · an epic lair: 54% a monster, 46% a great reward · no `allow_ai`*

**What it does.** Rolls d100 plus the caster's level (`spellExploreLairEpic`): below 54 a named barbarian monster with a random promotion and up to four henchmen appears next to the caster (`cf_explore_lair_big_bad`); 54 or more a great reward (`cf_explore_lair_big_good`: at sea a treasure vault, a golden age, a tech, a clam, crab or fish resource, or a captive that joins: a Sea Serpent, or an Angel, Monk, Assassin, Champion or Mage). The caster's moves end and it gains 1 experience. A great reward destroys the site, and its research bonus with it; a monster leaves it. Summons, spell and bird units, siege units, defensive-only units and barbarians cannot explore (`reqExploreLair`); on water no war with the barbarians is needed.

**Playing it well.** Each level is a point off the monster's share, so send a high-level unit that can win the fight that may follow, with support next to it; at sea a strong warship. The reward is often worth an early tech; the monster can sink a lone ship.

**AI: Unused.** No `allow_ai` (`unit_can_cast`). The epic lairs spawn nothing, so the AI's lair clearing ignores them (`military::find_targets` takes only improvements with a spawn unit), and no AI unit ever explores or removes one.

### Explore Lair (`SPELL_EXPLORE_LAIR_BARROW`)
*Ability · caster: a land unit on a Barrow, at war with the barbarians · a lair: risks and rewards by d100 + level · no `allow_ai`*

**What it does.** Rolls d100 plus the caster's level (`spellExploreLair`): under 14 a named monster with henchmen; 14-43 a bad outcome (collapse, a curse such as disease, plague or poison, rusted weapons, spawned enemies); 44-73 a neutral one (nothing, spawned skeletons, lizardmen or spiders, a portal, a cage); 74-93 a good one (gold, treasure, experience, a Healing Salve, supplies, a spirit guide, weapons or a blessing such as Enchanted Blade); 94 or more a great one. Some outcomes then destroy the lair; the caster's moves end and it gains 1 experience. The Barrow is permanent and spawns Skeletons.

**Playing it well.** An early-game lottery for scouts and hunters: with a few levels the bad results thin out. A human's units walking in destroy only lairs that are not permanent (the dens), so a Barrow can be explored again and again until a result destroys it. Keep the explorer healthy and close to help.

**AI: Unused.** No `allow_ai`. The AI destroys the Barrow instead: an AI unit at war with the barbarians that enters a lair with a spawn unit removes it (`unit/lifecycle.rs`, docs/AI_ONLY_RULES.md A4), and field armies target such lairs within 6 plots of our cities (`military::find_targets`, an empty one at value 300).

### Explore Lair (`SPELL_EXPLORE_LAIR_BRADELINES_WELL`)
*Ability · caster: a land unit on Bradeline's Well (unique site), at war with the barbarians · an epic lair · no `allow_ai`*

**What it does.** As Explore Lair (Aifon Isle), on land: below 54 (d100 + level) a monster with henchmen, else a great reward, where the land list adds the Jade Torc, Rod of Winds and Timor Mask, captive great people, and a mana or metal resource on the plot.

**Playing it well.** As Aifon Isle: a high-level unit with a stack next to it.

**AI: Unused.** As Aifon Isle: never explored, never cleared.

### Explore Lair (`SPELL_EXPLORE_LAIR_BROKEN_SEPULCHER`)
*Ability · caster: a land unit on the Broken Sepulcher (unique site), at war with the barbarians · an epic lair · no `allow_ai`*

**What it does.** As Explore Lair (Aifon Isle), on land.

**Playing it well.** As Aifon Isle.

**AI: Unused.** As Aifon Isle: never explored, never cleared.

### Explore Lair (`SPELL_EXPLORE_LAIR_DUNGEON`)
*Ability · caster: a land unit on a Dungeon, at war with the barbarians · a lair · no `allow_ai`*

**What it does.** As Explore Lair (Barrow); the Dungeon is permanent and has no spawn unit.

**Playing it well.** As the Barrow.

**AI: Unused.** No `allow_ai`, and with no spawn unit the Dungeon is neither destroyed by AI units entering it nor targeted by `military::find_targets`: the AI leaves it untouched.

### Explore Lair (`SPELL_EXPLORE_LAIR_GOBLIN_FORT`)
*Ability · caster: a land unit on a Goblin Fort, at war with the barbarians · a lair (spawns Scorpion Clan goblins) · no `allow_ai`*

**What it does.** As Explore Lair (Barrow); the Goblin Fort is permanent and spawns goblins. A player at peace with the barbarians hires units there instead (Hire Goblin, Archer, Wolf Rider, Chariot).

**Playing it well.** As the Barrow; the Clan of Embers should keep the fort for hiring rather than explore it.

**AI: Unused.** As the Barrow: the AI destroys it by walking in while at war with the barbarians.

### Explore Lair (`SPELL_EXPLORE_LAIR_PYRE_OF_THE_SERAPHIC`)
*Ability · caster: a land unit on the Pyre of the Seraphic (unique site), at war with the barbarians · an epic lair · no `allow_ai`*

**What it does.** As Explore Lair (Aifon Isle), on land.

**Playing it well.** As Aifon Isle.

**AI: Unused.** As Aifon Isle: never explored, never cleared.

### Explore Lair (`SPELL_EXPLORE_LAIR_RUINS`)
*Ability · caster: a land unit on Ruins, at war with the barbarians · a lair (spawns Lizardmen) · no `allow_ai`*

**What it does.** As Explore Lair (Barrow); the Ruins are permanent and spawn Lizardmen.

**Playing it well.** As the Barrow.

**AI: Unused.** As the Barrow: destroyed by AI units walking in.

### Explore Lair (`SPELL_EXPLORE_LAIR_SHIP_WRECK`)
*Ability · caster: a ship on a Ship Wreck · a lair at sea, no war with the barbarians needed · no `allow_ai`*

**What it does.** As Explore Lair (Barrow), explored by a ship; the outcome lists switch to sea monsters, drowned and sea serpents, and sea resources. The wreck is permanent and has no spawn unit.

**Playing it well.** A use for an early explorer ship between coasts: the good results (gold, a sea resource next to your coast) pay for the trip; a lone ship should not linger after a bad roll spawns sea monsters.

**AI: Unused.** No `allow_ai`; with no spawn unit it is never cleared either (the warships, `warships.rs`, do not seek out wrecks).

### Form Wolf Pack (`SPELL_FORM_WOLF_PACK`)
*Ability · caster: a Doviello Wolf (attack 20, defense 20) with another of its owner's wolves on the plot · both die, one Wolf Pack (attack 30, defense 30) with their combined experience · AI weight 100*

**What it does.** Two wolves of the same owner on one plot become a Wolf Pack: attack 30, defense 30, 2 moves, with the sum of both wolves' experience (`spellFormWolfPack`). A pack can then take Empower promotions from more wolves (Add to Wolf Pack). Doviello wolves no longer come from Wild Hunt (The Cull replaced it, 2026-11-11): they are captured or bought, and a wolf that wins a fight sometimes becomes a pack (10%).

**Playing it well.** Two wolves are attack 20 on each of two bodies, a pack is 30 on one: merge only to bank experience in one unit that will live, to cut unit support, or to get a sturdier unit for a battle's front row. Keep most wolves single for screening and pillaging, and merge the ones that collected experience.

**AI: Partial.** FfH's weight alone values it (`casting::ffh_value`: no term applies, + 100; the wolves' deaths happen in Python and are not counted as a sacrifice), so whenever two Doviello wolves share a plot at the end of the turn they merge, whatever the trade. A quirk of FfH's loop kept in `casting::end_turn`: the second wolf, already dying, still casts in its own turn and forms a further pack with a spent wolf, so two wolves can give two packs (docs/AI_LOG.md, "Skipping units that another unit's spell has just killed": skipping it cost the Doviello their packs).

### Found Temple of Kilmorph (`SPELL_FOUND_TEMPLE_OF_KILMORPH`)
*Ability · caster: a Stonewarden (Priest of Kilmorph, 120 hammers) · in any city · sacrifices the caster · creates a Temple of Kilmorph and spreads the Runes of Kilmorph · no `allow_ai`*

**What it does.** The priest dies; the city gets a Temple of Kilmorph (120 hammers' worth: +2 gold, +20% culture, +1 happiness with Gems, a Merchant and a Priest slot) and the Runes of Kilmorph spread there. The city need not be its owner's (`in_city_only` only), and the temple then opens the religion's disciple units in it (the Stonewarden itself needs a Temple of Kilmorph to be trained).

**Playing it well.** A way to found a second priest-training city at once, or to plant the religion and its temple in a fresh or conquered city without a missionary and the build. In a rival's city it spreads your religion, feeding your holy city's shrine. It costs a tier-3 priest that would otherwise heal and cast, so do it where the temple is needed now.

**AI: Unused.** No `allow_ai` (`unit_can_cast`).

### Found Temple of Leaves (`SPELL_FOUND_TEMPLE_OF_LEAVES`)
*Ability · caster: a Priest of Leaves (120 hammers) · in any city · sacrifices the caster · creates a Temple of Leaves and spreads the Fellowship of Leaves · no `allow_ai`*

**What it does.** As Found Temple of Kilmorph, for the Temple of Leaves (+1 health, +20% culture, +1 happiness with Incense, a Bard and a Priest slot) and the Fellowship of Leaves.

**Playing it well.** As Found Temple of Kilmorph; the Fellowship's priests are strong healers and summoners, so spend one only where the temple opens disciples you need.

**AI: Unused.** No `allow_ai`.

### Found Temple of the Empyrean (`SPELL_FOUND_TEMPLE_OF_THE_EMPYREAN`)
*Ability · caster: a Vicar (Priest of the Empyrean class; 120 hammers) · in any city · sacrifices the caster · creates a Temple of the Empyrean and spreads the Empyrean · no `allow_ai`*

**What it does.** As Found Temple of Kilmorph, for the Temple of the Empyrean (+10% research, +20% culture, +1 happiness with Incense, two Priest slots) and the Empyrean.

**Playing it well.** As Found Temple of Kilmorph.

**AI: Unused.** No `allow_ai`.

### Found Temple of the Order (`SPELL_FOUND_TEMPLE_OF_THE_ORDER`)
*Ability · caster: a Confessor (Priest of the Order, 120 hammers) · in any city · sacrifices the caster · creates a Temple of the Order and spreads the Order · no `allow_ai`*

**What it does.** As Found Temple of Kilmorph, for the Temple of the Order (+20% culture, +10% military production, +1 happiness with Incense, two Priest slots) and the Order; a Temple of the Order also doubles Donal's Recruit in that city.

**Playing it well.** As Found Temple of Kilmorph; for the Order, put the temple where Crusaders will be trained or where Donal will recruit.

**AI: Unused.** No `allow_ai`.

### Found Temple of the Overlords (`SPELL_FOUND_TEMPLE_OF_THE_OVERLORDS`)
*Ability · caster: a Cultist (Priest of the Overlords, 120 hammers) · in any city · sacrifices the caster · creates a Temple of the Overlords and spreads the Octopus Overlords · no `allow_ai`*

**What it does.** As Found Temple of Kilmorph, for the Temple of the Overlords (+3 culture, +20% culture, +1 happiness with Incense, a Priest and a Sage slot) and the Octopus Overlords.

**Playing it well.** As Found Temple of Kilmorph; the temple opens Zealots, Cultists and Stygian Guards in that city.

**AI: Unused.** No `allow_ai`.

### Found Temple of the Veil (`SPELL_FOUND_TEMPLE_OF_THE_VEIL`)
*Ability · caster: a Ritualist (Priest of the Veil, 120 hammers) · in any city · sacrifices the caster · creates a Temple of the Veil and spreads the Ashen Veil · no `allow_ai`*

**What it does.** As Found Temple of Kilmorph, for the Temple of the Veil (+2 research, +20% culture, +1 happiness with Reagents, a Priest and a Sage slot) and the Ashen Veil.

**Playing it well.** As Found Temple of Kilmorph; the temple opens Ritualists, Savants and the Beast of Agares in that city.

**AI: Unused.** No `allow_ai`.

### Give Hammer to Craftsman (`SPELL_GIVE_HAMMER_TO_CRAFTSMAN`)
*Ability · caster: a Golden Hammer (Luchuirp equipment, immobile) · in a city of its own · consumed · a free Engineer in the city · AI weight 20*

**What it does.** The hammer is used up and its city gains one free Engineer specialist for good (+2
production, 3 Great Engineer points; `spellGiveHammerToCraftsman`). FFH2's Gifts of Nantosuelta left
a hammer in every Luchuirp city; since Ritual: Upgrade replaced it (2026-11-11) nothing makes one,
so this spell and the two Take Golden Hammer spells are out of play. The alternative is Take Golden
Hammer (unit), +10 attack on the unit that takes it.

**Playing it well.** Moot while nothing makes a hammer.

**AI: Directed.** Moot today. The logic from when hammers existed is still there: FfH's terms cast
it at the end of the turn (20), and `civs/luchuirp.rs` (`Luchuirp::spell_value`) values Take Golden
Hammer at 0 for units in our own cities, so the garrisons left the hammers to become Engineers
(Luchuirp production +11.8% at turn 300, t 2.5, and great people +47%, docs/AI.md).

### Healing Salve (`SPELL_HEALING_SALVE`)
*Ability · caster: a unit carrying a Healing Salve · consumed · heals the unit fully and cures disease, plague, poison and withering · AI weight 100*

**What it does.** The salve is used up; the unit's damage goes to 0 and Diseased, Plagued, Poisoned and Withered are removed (`spellHealingSalve`). It needs some damage; in an invested city, where nothing heals, also one of the four ailments. Salves come from lairs (a good Explore Lair result) and treasure chests, and a dropped salve can be picked up (Take Healing Salve).

**Playing it well.** A one-shot full heal: keep it for a hero or a high-level unit in the middle of a campaign, right after a costly win so it faces the counterattack at full health, or to cure a plague that would spread through the stack. Do not spend it on damage a city would heal in two turns.

**AI: Valued.** FfH's terms (`casting::ffh_value`): the weight 100 less the promotion's minimum value, so 99, gated by the rules' AI-only condition of 25 or more damage (`reqHealingSalve`, docs/AI_ONLY_RULES.md A2). So an AI holder with 25+ damage heals at the end of its turn, after its fights. It does not keep the salve for a better moment or a better unit, and the AI rarely has one: it cannot explore lairs (no `allow_ai`), so its salves come only from a pickup.

### Hide (`SPELL_HIDE`)
*Ability · caster: a unit with Stealth (the Sidar's Ghost, Rathus, the Kraken) · not after attacking this turn · the Hidden promotion · no `allow_ai`*

**What it does.** The caster becomes Hidden (`reqHide`: not already hidden, has not attacked this turn): invisible to other teams and +1 first strike, until it fights or casts (removed by combat and by casting).

**Playing it well.** The Sidar's assassins and Rathus vanish after moving next to their target and strike first from hiding; scouts hide to watch an enemy's stacks. Hide again each turn you do not attack.

**AI: Unused.** No `allow_ai` (`unit_can_cast`). The AI's hidden units come only from Into the Mist, which the Sidar hold for a war (`civs/sidar.rs`); Hide is also one of Wonder's random casts (`ffh/spells_b.rs`).

### Hire Archer (`SPELL_HIRE_ARCHER`)
*Ability · any unit on a Goblin Fort, at peace with the barbarians · Archery · 60 gold · a Scorpion Clan Archer · no `allow_ai`*

**What it does.** Creates a Scorpion Clan Archer at the fort (HP 40, attack 30 +10 poison, defense 30, a first strike, +25% city defense, Orcish; `spellHireArcher`). The Scorpion Clan hire spells need the caster's team at peace with the barbarians (`reqHireScorpionClan`), which in practice means the Clan of Embers (Barbarian trait); one hire per unit and turn.

**Playing it well.** For the Clan, a Goblin Fort near home is a gold-to-units converter: 60 gold for an archer (defense 30, +25% in a city) with a first strike, without hammers, in the turn you need it. Buy defenders when a war starts and hammers are committed elsewhere.

**AI: Unused.** No `allow_ai` (`unit_can_cast`). AI armies at war with the barbarians destroy Goblin Forts by walking in (`unit/lifecycle.rs`, `military::find_targets`); the Clan, at peace with them, leaves the forts standing but never hires.

### Hire Chariot (`SPELL_HIRE_CHARIOT`)
*Ability · any unit on a Goblin Fort, at peace with the barbarians · Trade · 120 gold · a Scorpion Clan Chariot · no `allow_ai`*

**What it does.** As Hire Archer, for a Scorpion Clan Chariot (attack 55 +10 poison, defense 24, 3 moves, 25% withdrawal).

**Playing it well.** As Hire Archer; a fast raider bought on the spot, dear at 120 gold.

**AI: Unused.** No `allow_ai`.

### Hire Goblin (`SPELL_HIRE_GOBLIN`)
*Ability · any unit on a Goblin Fort, at peace with the barbarians · 30 gold · a Scorpion Clan Goblin · no `allow_ai`*

**What it does.** As Hire Archer, for a Goblin (attack 20 +10 poison, defense 20, Orcish; it replaces the Scout), with no tech needed.

**Playing it well.** As Hire Archer; 30 gold for an early explorer or a worker escort.

**AI: Unused.** No `allow_ai`.

### Hire Units (`SPELL_HIRE_UNITS`)
*Ability · caster: Magnadine (Hippus hero) · in a city of its own · offers one unit for gold · no `allow_ai`*

**What it does.** Opens the Magnadine event (`spellHireUnits`, `EVENTTRIGGER_MAGNADINE_HIRE_UNITS`): pick one unit for gold, each needing its tech, among an Axeman (40 gold, with bronze weapons), a Champion (100, iron weapons), an Archer, a Longbowman, a Horseman, a Horse Archer, a Catapult and a Mercenary (80, with Hidden Nationality; the Hippus get the Mounted Mercenary), or none. A unit keeps only the best weapons, its city's or the event's.

**Playing it well.** Gold into soldiers in the city that needs them, with weapons already on: buy Champions or Mercenaries the turn a war starts. The Mercenary's hidden nationality lets it raid at peace.

**AI: Unused.** No `allow_ai` (`unit_can_cast`), although the Hippus AI often has Magnadine: research heads for his techs (Iron Working and Horseback Riding) as the Hippus' own content (`civs::own::own_tech`; docs/AI.md, "Own content").

### Hire Wolf Rider (`SPELL_HIRE_WOLF_RIDER`)
*Ability · any unit on a Goblin Fort, at peace with the barbarians · Horseback Riding · 60 gold · a Scorpion Clan Wolf Rider · no `allow_ai`*

**What it does.** As Hire Archer, for a Scorpion Clan Wolf Rider (attack 44 +10 poison, defense 32, 3 moves, 10% withdrawal, Orcish; it replaces the Horseman).

**Playing it well.** As Hire Archer; a cheap mobile counter-raider.

**AI: Unused.** No `allow_ai`.

### Inquisition (`SPELL_INQUISITION`)
*Ability · caster: a unit with the Inquisitor promotion (the Grigori Luonnotar, from birth) · in a city of the same state religion · takes 3 turns · purges the other religions*

**What it does.** In a city whose owner shares the caster's state religion (`reqInquisition`), every
other religion present, except one whose holy city it is, is removed, with all its buildings
(temples, monasteries and the rest whose religion it is); the city then suffers hurry anger for 0-3
turns (one less under the Order) plus one per religion removed (`spellInquisition`). A caster with
no state religion can purge every non-holy religion in its own cities. Since the class careers
(2026-12-20) no land unit picks the Inquisitor promotion at a level, so only the Luonnotar has it.

**Playing it well.** Cleans a conquered city of a rival religion and its buildings and leaves your state religion alone there: for a city that should feed your faith (its shrine income, its units and civics) rather than a rival's. The cost is the purged buildings and the anger, so it is for cities whose other temples you do not need.

**AI: Unused.** No term of `casting::ffh_value` applies and its weight is 0, so its value is 0 and
it is never cast; no hook names it.

### Join Commander (`SPELL_COMMANDER_JOIN`)
*Ability · caster: a unit, not a temporary one, in a stack with its owner's Great Commander (who has not cast) · the caster gains the Great Commander promotion (+10 attack and defense, +1 experience for each unit it kills); the Commander is consumed*

**What it does.** The caster takes the Great Commander promotion and the Great Commander unit is removed (`spellCommanderJoin`). A unit that already has it cannot join (`reqCommanderJoin`), and Commander Split gives the commander back. The Great Commander is a great person born from great-people points (Command Post, Heroic and National Epic, several wonders) or found in a goody; it can also start a golden age or build a Command Post.

**Playing it well.** Join the hero or unit that fights most: +10 attack and defense matter most on weak units, the extra experience on the unit that gets the most kills, and a hero with it climbs levels fast. Commander Split takes the commander back out before a unit has to be risked.

**AI: Incidental.** FfH's terms value it for the joiner at the promotion's value (`units::promotion_value`: its +10 attack and defense as percentages of the joiner's own, the defense twice for a garrison; about 33 for a field unit of rating 60, 40 for a garrison), but the rules' AI-only gate admits only casters of a rating above 50 (`reqCommanderJoin`, docs/AI_ONLY_RULES.md A2). Nothing brings the two together: the Great Commander is a great person to the AI (`units::role_of`, `UNITAI_ENGINEER`), and `units::great_person` walks it to the capital to start a golden age. So it joins whichever unit of rating above 50 (in `players[p].units` order) ends a turn on its plot on the way or in the capital, not the army's best; the Split has no `allow_ai`.

### Join Commander (`SPELL_COMMANDER_JOIN_DECIUS`)
*Ability · caster: a unit, not a temporary one, in a stack with Decius · as Join Commander, remembering Decius for the Split*

**What it does.** As Join Commander, with Decius as the commander; the caster remembers him, so Commander Split returns Decius rather than a plain Great Commander (`spellCommanderJoinDecius`). Decius replaces the Great Commander for no civilization, and no rule of the base game creates him: it is a scenario unit.

**Playing it well.** Moot outside scenarios.

**AI: Incidental.** The code would treat it as Join Commander, but no Decius exists in the base game, so it is never cast.

### Longshoremen Crew (`SPELL_CREW_LONGSHOREMEN`)
*Ability · caster: a naval unit with cargo space and strength 1+ · in a city · swaps the crew: Longshoremen (+1 move, -1 cargo) · no `allow_ai`*

**What it does.** The ship takes Longshoremen (+1 move, -1 cargo) and loses Buccaneers or Skeleton Crew (`reqCrewLongshoremen`: it must have free cargo space for land units, two if the ship gives up a Skeleton Crew, so never a Galley, and not have it already).

**Playing it well.** For transports and explorers that need speed more than room: a faster caravel lands a small strike force a turn earlier or scouts coasts. Swap to Skeleton Crew for a full invasion load.

**AI: Unused.** No `allow_ai` (`unit_can_cast`); its AI clause (Galleys and Caravels only) is dead code (docs/AI_ONLY_RULES.md A2).

### Open Chest (`SPELL_OPEN_CHEST`)
*Ability · any unit standing with its owner's Treasure Chest · the chest is used up · no `allow_ai`*

**What it does.** Opens a Treasure Chest (`EQUIPMENT_TREASURE`), an invisible, immobile item the
rules place for a player on an empty land plot, preferably unowned or on a small island (the
Treasure result of exploring a lair). A quarter of the
time the chest is trapped: poison (Poisoned and 25 poison damage), fire (50 fire damage), both up
to 90%, or spores (the opener cannot move this turn or on its next 2 turns). Then one of seven results, equally likely:
nothing, 20-120 gold, a Healing Salve, a Jade Torc, a Rod of Winds or a Timor Mask (an item unit on
the plot, for Take X (unit)), or a free tech (`spellOpenChest`, `ffh/spells_b.rs`).

**Playing it well.** Send a cheap unit, not a hero: the traps can leave it at 10% health or pin it
for three turns far from home. Bring the unit that should carry an item along, so it can take what
comes out the same turn. One result in seven is a tech, which makes an early chest worth a detour.

**AI: Unused.** No `allow_ai`: ffh-ai never casts it (`casting::castable_spells`; the rules no longer refuse it to AI players), and nothing
in `ffh-ai` walks a unit to a chest, so an AI's chests stay where the rules put them.

### Pirate Cove (`SPELL_PIRATE_COVE`)
*Lanun ability · a Work Boat, used up · an empty coast plot of theirs: no improvement, no resource, no
cove, harbor or port within 2 plots · `allow_ai`, `ai_weight` 300*

**What it does.** The boat becomes a Pirate Cove: 0/0/2 on the plot and +10% defense; it grows into
a Pirate Harbor (1/1/3, +20% defense, +10% healing, upgrade time 10) and then a Pirate Port (2/2/4,
+30%, +20% healing, 20 more), so a coast plot (1/0/2) ends at 3/2/6. The harbor and port grow
whether the plot is worked or not (they are `outside_borders` upgrades), and all three act as a
city for ships. The conditions are `reqPirateCove` (`ffh/spells_b.rs`).

**Playing it well.** The Lanun's best early investment: a 30-hammer boat for a coast plot that ends
at 3/2/6, on water their cities work anyway. Put the first coves on coast worked by the capital and
big coastal cities, three plots apart, before the sea resources are all improved, and let them grow. The coves also give ships a place to heal and hide along a
long coast.

**AI: Directed.** `civs/lanun.rs` (a port of C++ `AI_buildPirateCove`): a Lanun city of size 3+
without threat that works a valid cove plot trains a Work Boat while the Lanun have none
(`cove_boat`), and a Lanun work boat with no unimproved sea resource of ours in reach sails to the
best site, worked plots of big cities first, and casts there (`sea_worker`). FfH's end-of-turn choice also casts it,
at 310 (the improvement's 10 and the weight 300; the sacrifice term is 0 for a boat of attack and defense 0),
wherever a Lanun boat ends its turn on a valid plot, including one on its way to a resource. Round 3
measured it at +23% score in 23 games, the largest lever of its set (docs/AI.md, "Kept").

### Potion of Invisibility (`SPELL_POTION_OF_INVISIBILITY`)
*Item ability · the holder of a Potion of Invisibility, which is used up · `allow_ai`, `ai_weight` 0*

**What it does.** The holder drinks the potion and becomes Hidden: invisible to other teams and +1
first strike, until it fights or casts. Nothing in a normal game creates the potion: the two lair
results that would give one are never put in the explore-lair list and the Treasure Chest's list
lacks them (FFH2 Python dead code, kept in `ffh/custom.rs` and `spells_b.rs`).

**Playing it well.** It would be a scouting and assassination tool: drink it to slip a hero or an
assassin past a border stack, then strike with the extra first strike; the first fight ends it.

**AI: Partial.** Moot, since no potion appears, but the code would cast it at the end of the turn
after the potion was taken, wherever the holder stood: FfH's terms give Hidden's promotion value (its
weight 50 and 30 for the first strike) minus the potion's (1), 79 (`casting::ffh_value`;
`magic::understood` excludes abilities). Nothing times it to a move that needs stealth.

### Potion of Restoration (`SPELL_POTION_OF_RESTORATION`)
*Item ability · the holder of a Potion of Restoration, which is used up · only after it has cast this
turn · `allow_ai`, `ai_weight` 0*

**What it does.** Lets a unit that has already cast this turn cast again (`remove_has_casted`; not a
temporary unit). As with the other potion, nothing in a normal game creates one.

**Playing it well.** A one-off double cast: a second Snowfall, or a second map heal, on the turn
that decides a siege.

**AI: Unused.** FfH's terms see only the removed potion, worth at least 1 (`units::promotion_value`
floors every promotion at 1), so the value is -1 and the end-of-turn choice never casts it; it is
castable only after a cast, when `casting::end_turn` has finished with the unit anyway.

### Promote Settlement (`SPELL_PROMOTE_SETTLEMENT`)
*Kuriotates ability · in one of their settlements · while their full cities are below their limit ·
no `allow_ai`, `ai_weight` 300*

**What it does.** Makes a settlement a full city: radius 3 and no longer a settlement (which has
radius 1 and no other penalty), allowed only while the Kuriotates' full cities number
fewer than their Sprawling limit (`reqPromoteSettlement`).

**Playing it well.** When a full city is lost or razed, promote the best-placed settlement at once:
it keeps its population and land, and is worth far more than a fresh city founded in its place.

**AI: Unused.** No `allow_ai`. After losing a full city, `civs/kuriotates.rs` founds a new full city
instead (the next city founded below the limit is a full one; the module trains a settler for it).

### Rebuild Barnaxus (`SPELL_REBUILD_BARNAXUS`)
*Item ability · a unit carrying the Pieces of Barnaxus, in a Luchuirp city, not Barnaxus himself ·
`allow_ai`, `ai_weight` 0*

**What it does.** Barnaxus (the Luchuirp golem hero, a world unit that cannot be trained twice)
carries his own Pieces as a free item, so they drop where he dies. A unit bringing them into a
Luchuirp city rebuilds him there for the city's owner, at 75% damage and with no moves left, with
the city's production experience; a non-Luchuirp caster earns +2 attitude from the Luchuirp
(`spellRebuildBarnaxus`). It is the only way back for him.

**Playing it well.** If Barnaxus falls, retake the plot (the killer captures the pieces by stepping
on them) and walk them home. A rival holding the pieces can trade goodwill for them, or keep them to
deny the Luchuirp their hero.

**AI: Valued.** `civs/luchuirp.rs` (`spell_value`) gives it 5 a hammer of Barnaxus's cost in one of
our own cities, so a Luchuirp unit that ends its turn there with the Pieces casts it. Nothing sends a
carrier home. Other civilizations never cast it: FfH's terms count only the removed Pieces, -1.

### Release from Cage (`SPELL_RELEASE_FROM_CAGE`)
*Ability · any unit on a Cage · frees non-enemy units · `allow_ai`, `ai_weight` 0*

**What it does.** Removes Held from every non-enemy unit on the plot and removes the Cage
(`spellReleaseFromCage`). A Cage comes only from a neutral result of exploring a lair: the lair plot
becomes a Cage and every unit there is Held, unable to move (`ffh/lairs.rs`).

**Playing it well.** A Held unit cannot cast, so the trapped units cannot free themselves: move
another unit onto the tile and cast it with that one.

**AI: Unused.** Held has `ai_weight` -100, but `units::promotion_value` floors it at 1, so removing it
counts -1 and the end-of-turn choice never casts it. Moot: the AI never explores lairs (its units
destroy them, docs/AI_ONLY_RULES.md A4), so its units are never caged.

### Reveal (`SPELL_REVEAL`)
*Ability · any unit in its owner's territory, when the owner has Nox Noctis · permanent for the unit ·
no `allow_ai`*

**What it does.** Nox Noctis (the Council of Esus shrine) hides its owner's units in their own
territory outside cities. Reveal exempts the caster for good (`ignore_hide`, `spellReveal`).

**Playing it well.** Rarely worth a cast, since being unseen is the point of Nox Noctis; it is for a
unit you want others to see, such as a border garrison meant to discourage an attack.

**AI: Unused.** No `allow_ai`.

### Roar (`SPELL_ROAR`)
*Dragon ability · Abashi, Eurabatres and Drifa (not Acheron, who is Held) · range 1, resistable ·
`allow_ai`, `ai_weight` 30*

**What it does.** Every enemy unit at war within one plot that is not immune to fear and fails a
resist roll flees to a random adjacent plot not next to the dragon (`spellRoar`, `cf_do_fear`),
defenders of a city included. It needs one such unit next to the dragon that can move: a city's
guards never flee.

**Playing it well.** Roar next to a city or a stack just before the attack: the units that fail to
resist leave the walls and the fortification behind and can be caught in the open, and the stack you
then attack is thinner. It competes with Breathe Fire for the dragon's single cast; Roar is the
better choice against a strong city garrison, Breathe Fire against a stack in the open.

**AI: Incidental.** FfH's terms give it only its weight, 30 (halving a 0 for resistance changes
nothing). The dragons' Breathe Fire is worth the hit points its Meteor takes (`magic::summon_value`),
most often more than 30, so Roar comes mainly where the Meteor has no fight worth having.
`magic::before_attack` does not use it: nothing in `magic.rs` values what it does.

### Rob Graveyard (`SPELL_ROB_GRAVE`)
*Ability · any unit on a Graveyard · +1 Armageddon counter · `allow_ai`, `ai_weight` 5*

**What it does.** Removes the Graveyard (a rare improvement that map generation places),
raises the Armageddon counter by 1, and gives one result, equally likely: 20-60 gold,
20-120 gold, hostile skeletons, a hostile spectre, or a tech when one can be received
(`spellRobGrave`).

**Playing it well.** For evil and neutral civilizations, rob it early with a unit that can handle a
skeleton or a spectre (a warrior alone may die): the gold or tech is worth more at turn 50 than at
turn 200. A good civilization that wants to keep Armageddon away leaves it.

**AI: Incidental.** FfH's terms give its weight, 5, and nothing else, so it is cast whenever a
non-Good AI unit ends its turn on a graveyard and has nothing better; the rules' AI-only gate
forbids it to Good AIs (docs/AI_ONLY_RULES.md A2). Nothing sends a unit there.

### Sacrifice (`SPELL_SACRIFICE_ALTAR`)
*Ability · a living unit of level 2+, not a temporary one, in a city with a Demons' Altar · the unit dies ·
no `allow_ai`*

**What it does.** The unit is sacrificed and 10 + level² research goes to the current tech: 14 at
level 2, 46 at level 6, 110 at level 10 (`spellSacrificeAltar`). It is refused while no technology is being researched (`reqSacrificeAltar`). An immortal unit is not reborn from it. The Demons' Altar is an Ashen Veil
building.

**Playing it well.** A sink for veterans that no longer earn their upkeep (an obsolete high-level
unit stuck in a quiet city), not for anything that still fights: below level 6 the research is
small.

**AI: Incidental.** Having no `allow_ai` keeps it from the generic casting (`casting::castable_spells`). `unflagged.rs::sacrifice` casts it only on a unit the AI is disbanding anyway (finance, bankruptcy) that stands in a Demons' Altar city and can be sacrificed: the research is a by-product of the scrap.

### Sacrifice (`SPELL_SACRIFICE_PYRE`)
*Ability · an Angel, not a temporary one, on the Pyre of the Seraphic · the unit dies for good · no `allow_ai`*

**What it does.** The angel casts Ring of Flames from the Pyre (fire damage to the units around it,
which declares war on a neutral hurt on its own land; the client asks first), loses one immortality, and summons one permanent Fire Elemental (attack 60 +30 fire, defense 60, collateral damage),
seven if it is a world unit (Basium, Brigit, Sphener); then it dies (`spellSacrificePyre`).

**Playing it well.** A world angel's sacrifice on the Pyre turns one hero into seven elementals, an
army in one turn for a war about to start; an ordinary angel trades one unit for another, and is
only worth it to trade an angel's attack for an elemental's collateral damage.

**AI: Unused.** No `allow_ai`.

### Sell a Slave (`SPELL_SLAVE_TRADE_SELL`)
*Ability · a Slave · the Undercouncil's Slave Trade resolution passed · the slave dies, +10 gold ·
no `allow_ai`*

**What it does.** Sells the slave for 10 gold (the spell's cost is -10). Until 2026-12-23 the cast check refused it as having no effect.

**Playing it well.** Only for slaves with nothing to do: a slave works land at half a worker's rate,
which over a few turns is worth more than 10 gold.

**AI: Unused.** No `allow_ai`.

### Sing (`SPELL_SING`)
*Ability · Guybrush Threepwood (Lanun hero) · no `allow_ai`*

**What it does.** Nothing: it picks one of four songs to play (one draw of the game's random numbers,
kept for the port).

**Playing it well.** For fun only.

**AI: Unused.** No `allow_ai`, and there is nothing to use.

### Skeleton Crew (`SPELL_CREW_SKELETON_CREW`)
*Ability · a ship, in a city · no `allow_ai`*

**What it does.** The ship takes the Skeleton Crew promotion (+1 cargo, -1 strength: -10 attack and defense in the data) and
loses Buccaneers and Longshoremen.

**Playing it well.** On a transport for an amphibious war, where an extra slot matters more than a
weak ship's attack and defense; never on a warship.

**AI: Unused.** No `allow_ai`; the rules' AI gate (Queen of the Line, Trireme, Galleon only) is dead
code (docs/AI_ONLY_RULES.md A2). The AI's transports (`naval::transport`) sail with their crews.

### Split Commander (`SPELL_COMMANDER_SPLIT`)
*Ability · a unit with the Great Commander promotion · no `allow_ai`*

**What it does.** The unit loses Great Commander (+10 attack and defense, +1 XP per kill, given by Commander
Join when it absorbed a Great Commander) and a Great Commander unit (Decius, if he was the one
joined) appears on its plot (`spellCommanderSplit`).

**Playing it well.** Move the commander to a better carrier (a new hero, a higher-tier unit) or take
it off a unit about to fight at bad odds: the promotion dies with its carrier.

**AI: Unused.** No `allow_ai`: an AI's joined commander stays with its first carrier (Commander Join is
AI-castable, gated to casters of a rating above 50, docs/AI_ONLY_RULES.md A2).

### Spreads the Council of Esus (`SPELL_SPREAD_THE_COUNCIL_OF_ESUS`)
*Religion ability · any unit of the Council of Esus, in a city without it · 25 gold · `allow_ai`,
`ai_weight` 50*

**What it does.** Spreads the Council of Esus to the city. It is the only way to spread Esus by hand:
no unit has an Esus religion spread (there is no Esus missionary). Units get the religion by being
Esus units or by adopting it when trained in an Esus city.

**Playing it well.** Use the Shadows, Nightwatch and other Esus units on their way through your
cities: each Esus city adds to the shrine's income (Nox Noctis) and opens the religion's buildings.
At 25 gold a city it is cheap for what it gives.

**AI: Incidental.** An AI whose state religion is Esus (the rules' AI-only gate, docs/AI_ONLY_RULES.md
A2) casts it with any Esus unit that ends its turn in a city of ours without the religion: 200 for
the spread and the weight of 50, less 4 a gold (`casting::ffh_value`). Abroad only as a missionary would
go: with the shrine ours, at peace, with open borders. Nothing sends a unit to a city for it, and
production's missionary step (`production::best_missionary`) finds no unit for Esus.

### Sprint (`SPELL_SPRINT`)
*Centaur ability · the Kuriotates' Centaur, Centaur Archer, Charger and Lancer, and Herne · not while
Hasted or Fatigued · no `allow_ai`*

**What it does.** The unit gets Hasted (+1 move, gone by the next turn) and Fatigued (-10%
attack and defense, 50% chance to wear off each turn).

**Playing it well.** A fourth move to reach a lone target, a city left empty or safety; the -10%
then matters, so sprint to reposition rather than straight into a close fight.

**AI: Unused.** No `allow_ai`.

### Take Athame (`SPELL_TAKE_ATHAME_PROMOTION`)
*Equipment ability (from a unit) · an own unit in the stack carries the Athame, the caster does not ·
`allow_ai`, `ai_weight` 0*

**What it does.** How equipment works, for every Take X entry below. An item exists in one of three
forms: a promotion on a unit (`equipment`), an immobile item unit on a plot (`EQUIPMENT_*`), or, for
four portable wonders, a building in a city. Take X (unit) picks an own item unit up (the item unit
goes, the caster gets the promotion); Take X (promotion), this spell, takes the item from another own
unit on the same plot that has not cast this turn; Take X (building) takes a portable wonder out of
an own city, which loses the building until a Drop spell puts it in a city again. Every take needs a
caster that is not a ship, a siege engine, a spell unit (Fireball, Meteor, Eye, Severed Soul) or an
Illusion and lacks that item; workers, settlers and summons qualify. When a carrier dies, its items drop as item units on its plot, still its owner's
(`unit_kill`); an enemy entering the plot captures them, as items are always captured, and at war an
enemy's item counts as a goody (`plot_is_revealed_goody`). Items move to the new unit when their
carrier upgrades or converts. The Athame itself is Yersinia's: the Horseman of the Apocalypse that
Armageddon spawns drops it when killed, +30 poison attack and defense and Plagued passed to its victims.

**Playing it well.** Hand items to the unit that fights most and survives: a hero or a high-level
attacker, kept in a stack with a good defender; reshuffle them when a stronger unit arrives.

**AI: Unused.** FfH's terms see nothing in a take-from-a-unit spell (its promotion is added by the
Python, not the XML), so its value is the weight, 0, and it is never cast. For the items whose
Take (promotion) has weight 50, the value is 50, and the rules' AI-only gate (docs/AI_ONLY_RULES.md
A2) lets a caster take only from a unit whose type lacks the item as a free promotion and whose
rating (damage types and promotions included, so the item's own bonus too) is more than 20 below its
own (FfH: a strength at least 3 below). No AI code moves units to items or chooses a carrier: in
`casting::end_turn`, the oldest eligible unit of the stack whose best spell is the take picks an
item up. Items reach AI units by the rules: a carrier dying in a stack that holds, an attacker
advancing onto a fallen carrier's plot, the Godslayer appearing in an AI's capital, and explorers,
which score an enemy's items at war as goodies (`units::explore_target`).

### Take Athame (`SPELL_TAKE_ATHAME_UNIT`)
*Equipment ability (pick up) · an own Athame item unit in the stack · `allow_ai`, `ai_weight` 0*

**What it does.** Picks up the Athame (+30 poison, Plagued to its victims) from the plot.

**Playing it well.** Kill Yersinia with a stack, so the attacker that advances captures the Athame
and a strong unit takes it at once; poison is wasted on undead, golems and demons (immune).

**AI: Partial.** FfH's terms give the promotion's value to the caster (`units::promotion_value`: the
30 poison points x 4, 120; Plagued is not counted), so any AI unit ending its turn with an Athame of
its own picks it up unless it has a better cast. Nothing brings a unit to an Athame lying elsewhere.

### Take Black Mirror (`SPELL_TAKE_BLACK_MIRROR_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Black Mirror, Alazkan the Assassin's
(Svartalfar hero): it allows Mirror, a one-turn Illusion copy of its carrier with its promotions,
damage and level.

**Playing it well.** Give it to the strongest unit you have, since Mirror copies the carrier: an
attacking Illusion cannot kill (it deals at most 90% damage) but a copy of a strong hero softens a defender
for the real attack every turn.

**AI: Valued.** Its weight of 50: a unit rated more than 20 above the holder on the same tile takes it (the
rules' AI-only gate), as with the other items; never from Alazkan, whose own it is. A holder that
has cast this turn keeps it, and a bearer casts Mirror whenever it can: only a unit that comes before
the holder in the player's unit list takes it (`casting::end_turn` goes in that order).

### Take Black Mirror (`SPELL_TAKE_BLACK_MIRROR_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 0*

**What it does.** Picks up the Black Mirror (allows Mirror).

**Playing it well.** Pick it up with a strong unit rather than the scout that found it.

**AI: Partial.** Value 1: the Mirror adds nothing `units::promotion_value` reads (Mirror is a
Python-only spell, `magic::spell_worth` 0), and the floor of 1 makes it castable, so the first unit
there takes it, whatever its strength.

### Take Crown of Akharien (`SPELL_TAKE_CROWN_OF_AKHARIEN_BUILDING`)
*Equipment ability (from a building) · in an own city with the Crown of Akharien · no `allow_ai`*

**What it does.** Takes the Crown of Akharien, a portable world wonder (900 hammers, Arcane Lore: +2
research, +100% research and 2 Great Sage points in its city), out of the city: the city loses
it and the caster gets the Crown, which makes it immune to spells cast on the map and to auras. Drop Crown of Akharien puts the
wonder in another own city.

**Playing it well.** Build it anywhere, then carry it to the city with the most research, or out of a
city about to fall. While it is carried, no city has the +100%.

**AI: Unused.** No `allow_ai`: the wonder stays where the AI built it (the generic building value reads
its research).

### Take Crown of Akharien (`SPELL_TAKE_CROWN_OF_AKHARIEN_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 0*

**What it does.** As Take Athame (promotion), for the Crown of Akharien (immune to spells cast on the map and to auras).

**Playing it well.** Pass it to whoever carries the wonder to its new city.

**AI: Unused.** Value 0; never cast.

### Take Crown of Akharien (`SPELL_TAKE_CROWN_OF_AKHARIEN_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 0*

**What it does.** Picks up a dropped Crown of Akharien (its carrier died).

**Playing it well.** Recover it and drop it in your best research city: a dead carrier's Crown is a
world wonder lying in the field.

**AI: Partial.** Value 1 (magic immunity is not counted), so a co-located unit picks it up. A
carrier that ends a turn in one of our cities puts it there (Drop Crown of Akharien is worth the
building's value in FfH's terms), but nothing carries the Crown to a city, let alone the best one.

### Take Crown of Command (`SPELL_TAKE_CROWN_OF_COMMAND_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Crown of Command, Stephanos's (the Horseman of
the Apocalypse): +30% chance to convert living units it defeats.

**Playing it well.** On a unit that wins many fights against living units, to turn kills into
units.

**AI: Valued.** Its weight of 50: a unit rated more than 20 above the holder on the same tile takes it (the
rules' AI-only gate), as with the other items.

### Take Crown of Command (`SPELL_TAKE_CROWN_OF_COMMAND_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 0*

**What it does.** Picks up the Crown of Command (+30% conversion of defeated living units).

**Playing it well.** As for the Athame: kill Stephanos with a stack and let a strong attacker take it.

**AI: Partial.** Value 1 (the conversion chance is not counted); the first unit there takes it.

### Take The Dragon's Hoard (`SPELL_TAKE_DRAGONS_HORDE_BUILDING`)
*Equipment ability (from a building) · in an own city with the Dragon's Hoard · no `allow_ai`*

**What it does.** Takes the Dragon's Hoard (+4 gold, +8 culture, free Gems and Gold, Enchanted Blade
for the city's units) out of the city. The rules put the Hoard in the barbarian city that raises
Acheron the Red Dragon, so a player gets it by taking that city.

**Playing it well.** Move it from the conquered dragon's lair, often a poor frontier city, to a core
city that can use the culture and is safe from recapture.

**AI: Unused.** No `allow_ai`: it stays in the captured city.

### Take The Dragon's Hoard (`SPELL_TAKE_DRAGONS_HORDE_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 0*

**What it does.** As Take Athame (promotion), for the Hoard (the promotion itself does nothing; it is
the wonder in transit).

**Playing it well.** Pass it to a safer carrier on the way.

**AI: Unused.** Value 0; never cast.

### Take The Dragon's Hoard (`SPELL_TAKE_DRAGONS_HORDE_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 0*

**What it does.** Picks up a dropped Hoard.

**Playing it well.** Recover it and drop it in a city.

**AI: Partial.** Value 1; a co-located unit picks it up and carries it as a promotion that does
nothing until the carrier happens to end a turn in one of our cities, where Drop (worth the
building's value) puts it back; nothing takes it there.

### Take Empty Bier (`SPELL_TAKE_EMPTY_BIER_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Empty Bier, Donal Lugh's (Bannor hero): +20
defense and double fortification bonus.

**Playing it well.** It belongs on the city's best defender, not on an attacker.

**AI: Incidental.** Value 50 (the weight), cast whenever the rules' gate allows: a unit with a rating more than 20
above the holder's takes it, which moves this defensive item to the strongest unit of the
stack, attacker or not. Never from Donal himself (a free promotion).

### Take Empty Bier (`SPELL_TAKE_EMPTY_BIER_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Empty Bier (+20 defense, double fortification).

**Playing it well.** Kill Donal in the open and take it to your capital's garrison.

**AI: Partial.** Value 150 plus the defense (`units::promotion_value`: weight 100
and the +20 defense as a percentage of the unit's own, twice for a garrison, plus the spell's 50); the double fortification is not
counted.

### Take Gela (`SPELL_TAKE_GELA_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for Gela, Hyborem's (the Infernal's hero): +20 unholy
attack and defense.

**Playing it well.** On a fast attacker; wasted on demons (immune to unholy), half wasted on undead.

**AI: Incidental.** Value 50, under the rules' gate; never from Hyborem (a free promotion).

### Take Gela (`SPELL_TAKE_GELA_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up Gela (+20 unholy).

**Playing it well.** Killing Hyborem is a war goal in itself; take Gela with the unit that will keep
fighting.

**AI: Partial.** Value 230 (weight 100, the 20 unholy points x 4, the spell's 50).

### Take Godslayer (`SPELL_TAKE_GODSLAYER_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Godslayer: +30 attack and defense, immunity to all seven
damage types, +100% spell resistance and +1000% against an Avatar. It appears when Auric Ulvin
ascends, for a player of another team (a human first, else mostly the leaders): for a human it is
hidden on a remote plot, for an AI in its capital (docs/AI_ONLY_RULES.md A4).

**Playing it well.** The sword that kills the god: give it to a fast unit that can reach Auric's
Avatar.

**AI: Incidental.** Value 50, under the rules' gate, which compares the holder's rating with the
sword's +30 included: the taker's rating must be more than 50 above the holder's own.

### Take Godslayer (`SPELL_TAKE_GODSLAYER_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Godslayer.

**Playing it well.** Go and get it the turn it appears; for a human it is placed like a treasure.

**AI: Partial.** Value 150 plus the stats (weight 100, the +30 attack and defense as percentages of
the unit's own, the defense twice for a garrison, the spell's 50; the immunities and the Avatar bonus are not counted). It
appears in an AI's capital, so the oldest unit there, usually a garrison, takes it at the end of the
turn; nothing aims it at the Avatar. Barbarians leave it lying (`casting::leaves_lying`): the
werewolves of The Blade Returns guard it.

### Take Golden Hammer (`SPELL_TAKE_GOLDEN_HAMMER_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for a Golden Hammer (+10 attack). Nothing makes one
since 2026-11-11 (Give Hammer to Craftsman).

**Playing it well.** Moot while nothing makes a hammer.

**AI: Incidental.** Value 50, under the rules' gate; moot.

### Take Golden Hammer (`SPELL_TAKE_GOLDEN_HAMMER_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up a Golden Hammer (+10 attack). Nothing makes one since 2026-11-11 (Give
Hammer to Craftsman).

**Playing it well.** Moot while nothing makes a hammer.

**AI: Directed.** Moot today. `civs/luchuirp.rs` sets it to 0 for a unit in a Luchuirp city of its
own, so that each hammer became an Engineer; elsewhere it is worth 50 plus the +10 attack as a
percentage of the unit's own.

### Take Healing Salve (`SPELL_TAKE_HEALING_SALVE_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for a Healing Salve (allows Healing Salve, a one-use
heal; from lairs and Treasure Chests).

**Playing it well.** Give it to the unit most likely to be hurt in the next fight.

**AI: Incidental.** Value 50, under the rules' gate: the salve goes to the strongest unit, not the
most hurt.

### Take Healing Salve (`SPELL_TAKE_HEALING_SALVE_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up a Healing Salve.

**Playing it well.** Carry it with the stack's main attacker.

**AI: Partial.** Value 51 (the spell's 50 and the floor of 1; the heal it allows is an ability
`magic::spell_worth` does not value). Moot in most AI games: lairs and chests, its sources, are
never explored or opened by the AI.

### Take Infernal Grimoire (`SPELL_TAKE_INFERNAL_GRIMOIRE_BUILDING`)
*Equipment ability (from a building) · in an own city with the Infernal Grimoire · no `allow_ai`*

**What it does.** Takes the Infernal Grimoire (a 400-hammer world wonder, Infernal Pact: a free tech
when built, 1 Great Sage point, about one chance in five of a barbarian Balor when completed)
out of the city for good (it has no Drop spell); its carrier can then Read the Grimoire.

**Playing it well.** Only to read it: the wonder's lasting effect in the city is one great person
point, so carrying it costs little.

**AI: Unused.** No `allow_ai`.

### Take Infernal Grimoire (`SPELL_TAKE_INFERNAL_GRIMOIRE_PROMOTION`)
*Equipment ability (from a unit) · no `allow_ai`*

**What it does.** As Take Athame (promotion), for the Infernal Grimoire.

**Playing it well.** Pass it to the unit that should read it.

**AI: Unused.** No `allow_ai`, like Read the Grimoire itself.

### Take Infernal Grimoire (`SPELL_TAKE_INFERNAL_GRIMOIRE_UNIT`)
*Equipment ability (pick up) · no `allow_ai`*

**What it does.** Picks up a dropped Infernal Grimoire.

**Playing it well.** Recover it before an enemy does.

**AI: Unused.** No `allow_ai`: the one item the AI never picks up. Barbarians that come to stand on it walk on.

### Take Jade Torc (`SPELL_TAKE_JADE_TORC_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Jade Torc (immune to poison, +20% spell
resistance; from lairs and Treasure Chests).

**Playing it well.** On a hero facing enemy casters or poison users.

**AI: Incidental.** Value 50, under the rules' gate.

### Take Jade Torc (`SPELL_TAKE_JADE_TORC_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Jade Torc.

**Playing it well.** As above.

**AI: Partial.** Value 51 (resistances are not counted); moot unless an AI captures one.

### Take Nether Blade (`SPELL_TAKE_NETHER_BLADE_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Nether Blade, Rathus Denmora's (Sidar hero): +20
death attack, +80% against heroes.

**Playing it well.** On the unit that hunts enemy heroes.

**AI: Incidental.** Value 50, under the rules' gate; never from Rathus (a free promotion).

### Take Nether Blade (`SPELL_TAKE_NETHER_BLADE_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Nether Blade.

**Playing it well.** Kill Rathus and turn his blade on the Sidar's other heroes.

**AI: Partial.** Value 130 (20 death points x 4, the spell's 50; the bonus against heroes is not counted).

### Take Orthus's Axe (`SPELL_TAKE_ORTHUSS_AXE_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for Orthus's Axe, the barbarian hero Orthus's: blitz
(two attacks a turn) and +10 fire attack and defense.

**Playing it well.** Blitz is worth most on a strong attacker with high withdrawal or first strikes,
which can attack twice a turn.

**AI: Incidental.** Value 50, under the rules' gate.

### Take Orthus's Axe (`SPELL_TAKE_ORTHUSS_AXE_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up Orthus's Axe (blitz, +10 fire).

**Playing it well.** Kill Orthus early (attack and defense 50) with a stack and take the axe: an early blitz
unit clears barbarians fast.

**AI: Partial.** Value 90 (10 fire points x 4, the spell's 50); blitz, the axe's real worth, is not
counted. An AI attacker that kills Orthus and moves onto his plot captures the axe and, if it is
not a siege engine, takes it at the end of the turn.

### Take Pieces of Barnaxus (`SPELL_TAKE_PIECES_OF_BARNAXUS_PROMOTION`)
*Equipment ability (from a unit) · not from Barnaxus himself · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Pieces of Barnaxus (no effect but Rebuild
Barnaxus in a Luchuirp city).

**Playing it well.** Pass them to the unit that will reach a Luchuirp city first.

**AI: Incidental.** Value 50, under the rules' gate (which, with the rule against taking them from
Barnaxus, never strips the golem).

### Take Pieces of Barnaxus (`SPELL_TAKE_PIECES_OF_BARNAXUS_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the pieces Barnaxus dropped.

**Playing it well.** Recover them where he fell and rebuild him.

**AI: Partial.** Value 51, so an AI unit standing on them picks them up; a Luchuirp one rebuilds
Barnaxus when it ends a turn in its own city (above), but nothing sends it there.

### Take Potion of Invisibility (`SPELL_TAKE_POTION_OF_INVISIBILITY_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for a Potion of Invisibility; no potion appears in a
normal game (see Potion of Invisibility).

**Playing it well.** Nothing to play.

**AI: Incidental.** Value 50, under the rules' gate; moot.

### Take Potion of Invisibility (`SPELL_TAKE_POTION_OF_INVISIBILITY_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up a Potion of Invisibility; none is ever created.

**Playing it well.** Nothing to play.

**AI: Partial.** Value 51; moot.

### Take Potion of Restoration (`SPELL_TAKE_POTION_OF_RESTORATION_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for a Potion of Restoration; none is ever created.

**Playing it well.** Nothing to play.

**AI: Incidental.** Value 50, under the rules' gate; moot.

### Take Potion of Restoration (`SPELL_TAKE_POTION_OF_RESTORATION_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up a Potion of Restoration; none is ever created.

**Playing it well.** Nothing to play.

**AI: Partial.** Value 51; moot, and the AI would never drink it (value -1).

### Take Rod of Winds (`SPELL_TAKE_ROD_OF_WINDS_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Rod of Winds (+10 lightning attack and
defense per Air mana its owner has; from lairs and Treasure Chests).

**Playing it well.** On a unit that fights, when you own Air mana: it adds nothing to spells.

**AI: Incidental.** Value 50, under the rules' gate, which sends it to the stack's strongest
fighter.

### Take Rod of Winds (`SPELL_TAKE_ROD_OF_WINDS_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Rod of Winds.

**Playing it well.** Have a strong fighter pick it up.

**AI: Partial.** Value 51 (affinity is not counted); moot unless an AI captures one.

### Take Scorched Staff (`SPELL_TAKE_SCORCHED_STAFF_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Scorched Staff (+10 fire attack and defense
per Fire mana its owner has; nothing in a normal game creates one).

**Playing it well.** On a strong fighter, with Fire mana.

**AI: Incidental.** Value 50, under the rules' gate, which sends it to the stack's strongest
fighter.

### Take Scorched Staff (`SPELL_TAKE_SCORCHED_STAFF_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Scorched Staff.

**Playing it well.** Have a strong fighter pick it up, with Fire mana.

**AI: Partial.** Value 51 (affinity is not counted); whoever stands there takes it.

### Take Staff of Souls (`SPELL_TAKE_STAFF_OF_SOULS_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Staff of Souls, Ars Moriendi's (the Horseman of
the Apocalypse): +30 death attack and defense, and +10 more of each per Death mana its
owner has.

**Playing it well.** On a strong attacker, best with Death mana.

**AI: Incidental.** Value 50, under the rules' gate.

### Take Staff of Souls (`SPELL_TAKE_STAFF_OF_SOULS_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Staff of Souls.

**Playing it well.** Kill Ars Moriendi in the open with a stack and take it with an attacker.

**AI: Partial.** Value 170 (30 death points x 4, the spell's 50; the affinity is not counted).

### Take Syliven's Perfect Lyre (`SPELL_TAKE_SYLIVENS_PERFECT_LYRE_BUILDING`)
*Equipment ability (from a building) · in an own city with Syliven's Perfect Lyre · no `allow_ai`*

**What it does.** Takes Syliven's Perfect Lyre, a portable world wonder (900 hammers, Drama: +4
culture, +100% culture and 2 Great Bard points in its city), out of the city; Drop Syliven's
Perfect Lyre puts it in another own city. The promotion itself does nothing.

**Playing it well.** Carry it to the city whose culture wins border fights, or out of a city about
to fall.

**AI: Unused.** No `allow_ai`: the Lyre stays where it was built (the generic building value reads
its culture).

### Take Syliven's Perfect Lyre (`SPELL_TAKE_SYLIVENS_PERFECT_LYRE_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Lyre in transit.

**Playing it well.** Pass it to a safer carrier.

**AI: Incidental.** Value 50, under the rules' gate; the AI holds a Lyre only by picking up one a
dead carrier dropped.

### Take Syliven's Perfect Lyre (`SPELL_TAKE_SYLIVENS_PERFECT_LYRE_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up a dropped Lyre.

**Playing it well.** Recover it and drop it in a city at once: carried, it gives nothing.

**AI: Partial.** Value 51; the carrier drops the wonder only if it happens to end a turn in one of
our cities (Drop is worth the building's value); nothing takes it to one.

### Take Timor Mask (`SPELL_TAKE_TIMOR_MASK_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for the Timor Mask (Fear: before a battle,
enemies not immune to fear may sit it out; immune to fear; from lairs and Treasure Chests).

**Playing it well.** On the attacker that opens assaults on stacks.

**AI: Incidental.** Value 50, under the rules' gate.

### Take Timor Mask (`SPELL_TAKE_TIMOR_MASK_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up the Timor Mask.

**Playing it well.** As above.

**AI: Partial.** Value 51 (fear is not counted); moot unless an AI captures one.

### Take War (`SPELL_TAKE_WAR_PROMOTION`)
*Equipment ability (from a unit) · `allow_ai`, `ai_weight` 50*

**What it does.** As Take Athame (promotion), for War, Buboes's (the Horseman of the Apocalypse): +30
unholy attack, and each living unit its carrier kills adds 1 to the Armageddon counter.

**Playing it well.** Evil civilizations that want Armageddon carry it into every fight; good ones
should leave it or keep it out of combat.

**AI: Incidental.** Value 50, under the rules' gate; the counter is not weighed.

### Take War (`SPELL_TAKE_WAR_UNIT`)
*Equipment ability (pick up) · `allow_ai`, `ai_weight` 50*

**What it does.** Picks up War.

**Playing it well.** See above: a good civilization gains 30 unholy attack and defense and speeds Armageddon.

**AI: Partial.** Value 170 (30 unholy points x 4, the spell's 50), taken whatever the AI's alignment; the
Armageddon counter is not considered.

### Taunt (`SPELL_TAUNT`)
*Unit ability · the Harlequin (Balseraphs' Ranger, attack 60, defense 60, 2 moves, needs a Carnival) · range 1,
resistable (+40% to resist) · no `allow_ai`*

**What it does.** Every enemy unit within one plot that is alive, can attack, shares the Harlequin's
domain and fails to resist attacks the Harlequin's plot at once (`spellTaunt`); the plot's best
defender takes each attack, whoever it is. It needs one such unit next to the Harlequin. In a raid war
raiders cannot be drawn to attack a city (docs/RAIDS.md 13.6).

**Playing it well.** Stand the Harlequin with your strongest defender on a hill or forest next to an
enemy city or stack, then taunt: their units leave their walls and fortification to attack you on
your terms, and the weakened, emptied city or stack is yours to hit on your turn. Unresisted
attacks can still win, so taunt only with a defender that beats what is next to you.

**AI: Unused.** No `allow_ai`: the AI's Harlequins fight as the Rangers they replace.

### Upgrade Archer (`SPELL_UPGRADE_ARCHER`)
*Barbarian ability · a Scorpion Clan Goblin becomes a Scorpion Clan Archer · the barbarians know
Archery · free · `allow_ai`, `ai_weight` 300*

**What it does.** The Goblin (attack 20 +10 poison, defense 20; Goblin Forts spawn them) becomes an Archer (attack 30 +10
poison, defense 30, a first strike, +25% city defense), keeping its promotions and experience. Only the
barbarian player can cast it; the barbarians gain the techs the civilizations know.

**Playing it well.** Against it: clear Goblin Forts before the barbarians know Archery, while they
are guarded by goblins (attack 20) rather than archers that hold them.

**AI: Valued.** The barbarian player casts by FfH's choice (`casting::choose_spell`; `magic::enabled`
excludes the barbarians): the conversion is worth 600 - 450 by this AI's unit value (attack power plus half
the defense power, `casting::unit_value`), plus the weight 300, 450. With Horseback Riding also known, Upgrade Wolf Rider (600)
wins, so a goblin then becomes a Wolf Rider instead.

### Upgrade Chariot (`SPELL_UPGRADE_CHARIOT`)
*Barbarian ability · a Scorpion Clan Wolf Rider becomes a Scorpion Clan Chariot · the barbarians
know Trade · free · `allow_ai`, `ai_weight` 300*

**What it does.** The Wolf Rider (attack 44 +10 poison, defense 32, 3 moves) becomes a Chariot (attack 55 +10
poison, defense 24, 3 moves, 25% withdrawal).

**Playing it well.** Against it: the chariots strike harder but defend worse, so meet them with
defenders on hills and counterattack the stack that hits you.

**AI: Valued.** Barbarian FfH choice: 820 - 750 + 300 = 370, cast as soon as the tech is in.

### Upgrade Spectre (`SPELL_UPGRADE_SPECTRE`)
*Barbarian ability · a Skeleton of level 3+ becomes a Spectre · free · `allow_ai`, `ai_weight` 300*

**What it does.** A barbarian Skeleton (attack 20 +10 death, defense 20) with three levels becomes a Spectre (attack 30, defense 30, 2
moves, Fear).

**Playing it well.** Against it: kill barbarian skeletons before they gain levels on your units; a
skeleton that has won a few fights is about to become a faster, fear-causing spectre.

**AI: Valued.** Barbarian FfH choice: the conversion term sees no gain (450 against 450: the
skeleton's death damage counts like the spectre's extra attack, and moves and Fear are not in the
unit value), so the weight 300 alone casts it.

### Upgrade to Battlemaster (`SPELL_UPGRADE_DOVIELLO_CHAMPION`)
*Doviello ability · an Axeman-class unit (their Sons of Asena) becomes a Battlemaster · Iron Working ·
80 gold · `allow_ai`, `ai_weight` 100*

**What it does.** Sons of Asena (attack 40, defense 40) become Battlemasters (attack 60, defense 60), anywhere on the map, keeping their
promotions and experience; they cannot move or cast on the turn they are made. It is the Doviello's only way to get Battlemasters from older units: the
Battlemaster has `disable_upgrade_to`, so no ordinary upgrade reaches it.

**Playing it well.** The Doviello's war engine: build cheap Sons of Asena, let them gain levels, and
upgrade them in the field the turn Iron Working arrives, mid-campaign, without walking back to
your territory. Keep gold for it before a war.

**AI: Valued.** FfH's terms: 900 - 600 for the conversion, 80 gold at -4 a gold, plus the weight
100: 80, so the end-of-turn choice casts it for every Sons of Asena while the treasury allows, with
no reserve (`units::upkeep` keeps one for ordinary upgrades). A reserve for these spells was tried
and was worse (docs/AI_LOG.md: "spending the treasury on the only upgrade path is right").

### Upgrade to Son of Asena (`SPELL_UPGRADE_DOVIELLO_AXEMAN`)
*Doviello ability · a Warrior-class unit (their Beastman) becomes Sons of Asena · Bronze Working ·
40 gold · `allow_ai`, `ai_weight` 50*

**What it does.** A Beastman (attack 30, defense 30, +20% city attack, +25% city defense) becomes Sons of Asena (attack 40, defense 40,
+10% city attack), anywhere, keeping promotions and experience; they cannot move or cast on the turn they are made. Sons of Asena also have
`disable_upgrade_to`, so this is the only upgrade into them.

**Playing it well.** Upgrade every Beastman you can afford before a war: 40 gold is less than the 60
hammers of a new Sons of Asena, and veterans keep their promotions. With Battlemaster next, a
Beastman becomes a veteran of attack and defense 60 for 120 gold.

**AI: Valued.** FfH's terms: 600 - 450 for the conversion, 40 gold at -4, the weight 50: 40, positive,
so it is cast for every Beastman the treasury allows at the end of the turn, with no reserve and
whatever the unit's level.

### Upgrade to Beastman (`SPELL_UPGRADE_DOVIELLO_WARRIOR`)
*Doviello ability · a Worker becomes a Beastman · 20 gold · the rules' AI gate: at war, with at least
as many workers as cities · `allow_ai`, `ai_weight` 25*

**What it does.** A Worker becomes a Beastman (attack 30, defense 30, +20% city attack, +25% city defense),
which cannot move or cast on the turn it is made.

**Playing it well.** An emergency levy: at war, turn the workers you can spare into fighters on the
spot (20 gold instead of 25 hammers and a turn), and in peace keep them working; a worker costs 75
hammers, three times a Beastman.

**AI: Directed.** FfH's value is 395 (450 for the conversion, -80 for the gold, the weight 25), but
`civs/doviello.rs` sets it to 0 unless our workers on its landmass outnumber production's target there
(`production::worker_target`), and the rules' AI-only gate allows it only at war with as many workers
as cities (docs/AI_ONLY_RULES.md A2); the Beastmen it makes fight (`units::fighters_off_worker_ai`,
since the cast keeps the worker's AI). The ungated cast had made 558 Beastmen from workers in 190
games, idle and counted as workers; with both fixes, workers +1.3 and research +8-13% from turn 300,
share at the end flat (-17, t -0.20; docs/AI.md, "Unique units").

### Upgrade to Beastman (`SPELL_UPGRADE_DOVIELLO_WARRIOR_SLAVE`)
*Doviello ability · a Slave becomes a Beastman · 20 gold · the rules' AI gate as for the worker ·
`allow_ai`, `ai_weight` 25*

**What it does.** As the worker version, for a Slave (a half-rate worker made from defeated living
units by an enslavement chance, such as the Slavery civic's).

**Playing it well.** Slaves are the better candidates: a slave is a poor worker, and a Beastman is a
real soldier, so convert slaves before workers.

**AI: Directed.** Same value (395) and the same `civs/doviello.rs` hook, which counts our
worker-AI units, slaves included, against the target; the rules' gate counts only Worker-class units
against the cities, so at war with few true workers the AI's slaves stay slaves.

### Upgrade Wolf Rider (`SPELL_UPGRADE_WOLF_RIDER`)
*Barbarian ability · a Scorpion Clan Goblin becomes a Scorpion Clan Wolf Rider · the barbarians know
Horseback Riding · free · `allow_ai`, `ai_weight` 300*

**What it does.** The Goblin (attack 20 +10 poison, defense 20) becomes a Wolf Rider (attack 44 +10 poison, defense 32, 3 moves, 10% withdrawal),
which can later become a Chariot (Upgrade Chariot).

**Playing it well.** Against it: Goblin Forts become raiding bases once Horseback Riding spreads;
guard workers and isolated cities near them, or take the forts first.

**AI: Valued.** Barbarian FfH choice: 750 - 450 + 300 = 600, ahead of Upgrade Archer (450) when both
are possible.

### Upgrade Wraith (`SPELL_UPGRADE_WRAITH`)
*Barbarian ability · a Spectre of level 5+ becomes a Wraith · free · `allow_ai`, `ai_weight` 300*

**What it does.** A barbarian Spectre (attack 30, defense 30) with five levels becomes a Wraith (attack 60 +30 death, defense 60, 2
moves, Fear, Vile Touch).

**Playing it well.** Against it: a barbarian spectre that keeps winning becomes a wraith (attack 60 +30 death);
kill veteran spectres before they reach level 5; holy damage hurts the undead most.

**AI: Valued.** Barbarian FfH choice: 1350 - 450 + 300 = 1200, cast the turn the level is reached.
