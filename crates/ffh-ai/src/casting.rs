//! End-of-turn spellcasting (FfH `CvGame::updateMoves`, "BETTER AI (Spellcasting end of
//! turn)"): with the player's summon-suicide mode on, every unit casts its best spell
//! (`CvUnit::chooseSpell`), then buff (`CvUnitAI::AI_BuffCast`) and summon
//! (`CvUnitAI::AI_SummonCast`) spells. The valuation follows `chooseSpell` term by term; the
//! C++ AI's `AI_promotionValue` / `AI_unitValue` / `AI_buildingValue` are replaced by this
//! AI's own estimates. A player whose spellcasting is this AI's own (`magic::enabled`) chooses
//! by `magic::choose_turn_spell` instead, which keeps these terms for the spells it does not
//! model; its summons attack as FfH's do ([`summons_attack`]).

use std::sync::OnceLock;

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

use crate::decision_log as dlog;
use crate::production::building_value;
use crate::units::promotion_value;
use crate::view::{attack_power, type_attack_power, type_defense_power, View};

pub fn end_turn(g: &mut Game, v: &View) {
    let p = v.p;
    let magic = crate::magic::enabled(g, p);
    // C++ AI_setSummonSuicideMode(true): summons created now attack on their own.
    g.players[p].sum_sui_mode = true;
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) {
            continue;
        }
        // What `u` can cast, asked once for the choices below until a cast changes the game (the
        // choices themselves change nothing). `fresh`: nothing was cast since.
        let castable = castable_spells(g, u);
        let mut fresh = true;
        if resurrect(g, u) {
            continue;
        }
        if magic {
            // C++ quirk: a unit another unit's spell has just killed (delayed death: Form Wolf
            // Pack's second wolf) still casts, as in FfH's loop below.
            if let Some((spell, value)) = crate::magic::choose_turn_spell_from(g, v, u, &castable) {
                dlog::pick(g, p, "spell", "turn", &g.d.spells[spell].base.type_, "value");
                cast_and_act(g, v, u, spell, "turn", value);
                continue;
            }
            dlog::close("spell", "turn", "nothing worth casting");
            // Nothing is worth casting by what it does: FfH's own choice below, a free cast (Haste
            // or a Dance of Blades that blesses no one) that keeps the game FfH's where the values
            // see no difference (a cast rolls for a miscast and ends promotions casting removes).
        }
        if let Some(spell) = choose_spell_from(g, u, &castable) {
            dlog::pick(g, p, "spell", "turn_ffh", &g.d.spells[spell].base.type_, "value");
            cast_and_act(g, v, u, spell, "turn_ffh", 0);
            fresh = false;
        } else {
            dlog::close("spell", "turn_ffh", "nothing worth casting");
        }
        if !g.units.contains(u) || g.units[u].death_delay {
            continue;
        }
        let known = fresh.then_some(castable.as_slice());
        let buffer = match known {
            Some(list) => list.iter().any(|&s| is_buff_spell(g.d, s)),
            None => is_buffer(g, u),
        };
        if buffer && buff_cast(g, v, u, known) {
            fresh = false;
        }
        if !g.units.contains(u) || g.units[u].death_delay {
            continue;
        }
        summon_cast(g, v, u, fresh.then_some(castable.as_slice()));
    }
    g.players[p].sum_sui_mode = false;
}

/// The spells `u` can cast now (`unit_can_cast`), in spell order. The rules are not asked about
/// spells whose fixed prerequisites `u` lacks -- a promotion, its unit type, class or combat
/// type, its owner's civilization: `unit_can_cast` refuses those whatever else holds.
pub fn castable_spells(g: &Game, u: UnitId) -> Vec<SpellType> {
    let d = g.d;
    let unit = &g.units[u];
    let info = &d.units[unit.unit_type];
    let civ = g.player_get_civilization_type(unit.owner);
    d.spells
        .iter_enumerated()
        .filter(|(_, s)| {
            s.promotion_prereq1.map_or(true, |pr| unit.has_promotion[pr])
                && s.promotion_prereq2.map_or(true, |pr| unit.has_promotion[pr])
                && s.unit_prereq.map_or(true, |t| t == unit.unit_type)
                && s.unit_class_prereq.map_or(true, |c| info.unit_class_type.map_or(true, |own| own == c))
                && s.unit_combat_prereq.map_or(true, |c| info.unit_combat_type == Some(c))
                && s.civilization_prereq.map_or(true, |c| civ.map_or(true, |own| own == c))
                // FfH kept spells without `bAllowAI` from its AI: the generic casting does too;
                // the ones we have logic for are cast by it (`unflagged.rs`).
                && s.allow_ai
                // The cards' world spells and spells cast at a distance have their own AI
                // (docs/CARDS.md, `ext::content_turn`); a great person discovers its card through
                // its executor (`ext::great_person`).
                && !s.once
                && s.target.is_none()
        })
        .filter(|&(sp, _)| !crate::ext::own_spell(d, sp))
        .map(|(s, _)| s)
        .filter(|&s| g.unit_can_cast(u, s, false) && !leaves_lying(g, u, s) && crate::items::may_take(g, u, s) && !gives_itself_away(g, u, s))
        .collect()
}

/// Is `spell` the pickup of the Godslayer by a barbarian? The barbarians guard it where The Blade
/// Returns told everyone it lies (docs/CARDS.md; `units::barbarian` holds its guards there); they
/// still pick up any other item.
fn leaves_lying(g: &Game, u: UnitId, spell: SpellType) -> bool {
    g.player_is_barbarian(g.units[u].owner) && g.d.spells[spell].unit_in_stack_prereq.is_some_and(|t| g.d.ty::<UnitType>("EQUIPMENT_GODSLAYER") == Some(t))
}

/// Is `spell` a Create Den by an animal of anyone but the barbarians? It makes the caster a barbarian
/// beside a new lair: how the barbarians' animals spread, and only a loss to another owner.
fn gives_itself_away(g: &Game, u: UnitId, spell: SpellType) -> bool {
    matches!(g.d.spells[spell].base.type_.as_str(), "SPELL_CREATE_DEN_BEAR" | "SPELL_CREATE_DEN_LION") && !g.player_is_barbarian(g.units[u].owner)
}

/// Cast (`value`: the cast's value, for `FFH_AI_TRACE_CAST`), then let the summons it made attack
/// ([`summons_attack`]).
fn cast_and_act(g: &mut Game, v: &View, u: UnitId, spell: SpellType, ctx: &str, value: i32) {
    let newest = g.players[v.p].units.iter().copied().max();
    crate::magic::cast(g, u, spell, ctx, value);
    summons_attack(g, v, newest);
}

/// Summons created in suicide mode since unit `newest` attack at once (C++ `castCreateUnit` runs
/// their `AI_update` -> `AI_summonAttackMove`: `AI_anyAttack(baseMoves(), 5)`): the target of
/// [`summon_target`], again while they have moves left. Unit ids are never reused, so new units
/// have larger ids. The barbarians' summons attack only next to them, at 5% or better: with the
/// reach of [`summon_target`] they took more cities from the civilizations (docs/AI.md,
/// "Spellcasting").
///
/// Tried, not kept (docs/AI_LOG.md, "Spellcasting"): the summons of a player casting by
/// `magic.rs` attacked the adjacent plot where they took most hit points, at any odds and then at
/// 5% or better; Loki's puppets, cast every turn, fought more and the Balseraphs lost.
pub fn summons_attack(g: &mut Game, v: &View, newest: Option<UnitId>) {
    let p = v.p;
    let summons: Vec<UnitId> = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&n| newest.map_or(true, |m| n > m) && g.units[n].ai_suicide_summon)
        .collect();
    for n in summons {
        summon_attacks(g, v, n, false);
    }
}

/// Summon `n` attacks while alive with moves left (blitzing summons may attack more than once).
/// `strike`: our units move after it this turn (a city's defenders it weakens are still weak when
/// our stacks strike; at the end of the turn they heal first).
fn summon_attacks(g: &mut Game, v: &View, n: UnitId, strike: bool) {
    let barbarian = g.player_is_barbarian(v.p);
    for _ in 0..4 {
        if !g.units.contains(n) || g.unit_moves_left(n) <= 0 {
            break;
        }
        let Some(grp) = g.units[n].group else { break };
        if barbarian {
            if !crate::units::attack_adjacent(g, v, grp, n, 50, "summon") {
                break;
            }
            continue;
        }
        if attack_power(g, n) == 0 || !g.unit_can_attack(n) {
            break;
        }
        let Some(q) = summon_target(g, v, n, strike) else { break };
        let (x, y) = (g.units[n].x, g.units[n].y);
        let (qx, qy) = g.map.xy(q);
        let flags = if g.plot_distance(x, y, qx, qy) == 1 { MOVE_DIRECT_ATTACK } else { 0 };
        let moves = g.unit_moves_left(n);
        crate::units::move_to(g, grp, q, flags);
        if g.units.contains(n) && g.unit_moves_left(n) == moves {
            break;
        }
    }
}

/// Temporary summons on their last turn (`duration` 1: gone at the start of our next turn) that
/// outlived the turn they were cast in (an Einherjar or Pit Beast a kill kept) attack as fresh
/// ones do, before the other units move (as army units they mostly expired unspent).
pub fn spend_expiring(g: &mut Game, v: &View) {
    let p = v.p;
    if v.barbarian {
        return;
    }
    let expiring: Vec<UnitId> =
        g.players[p].units.iter().copied().filter(|&n| g.units[n].duration == 1 && !g.unit_is_cargo(n) && attack_power(g, n) > 0).collect();
    for n in expiring {
        if !g.units.contains(n) {
            continue;
        }
        // Out of its group (it joined its caster's), so the attack moves it alone.
        if g.units[n].group.is_some_and(|grp| g.groups[grp].units.len() > 1) {
            g.unit_join_group(n, None, true);
        }
        summon_attacks(g, v, n, true);
    }
}

/// A barrage cast must be worth this much (`magic::turn_value`, in hit points).
const BARRAGE_MIN: i32 = 10;

/// The barrage, at the start of our turn before any unit moves: a caster whose
/// best cast by the end-of-turn values ([`magic::choose_turn_spell`]) is damage or a temporary
/// summon casts it now, its summons attacking as they would at the end of the turn but with our
/// units still to move. The enemies it reaches are as weak when our units decide their attacks
/// as they are in the enemies' turn: an expert fireballs the stack besieging his city and then
/// sorties against the survivors. At the end of the turn the same casts came after every attack
/// decision, and nothing of ours used the damage before the enemy healed (a Wizard's Fireballs on
/// the stack at a city's gates, turn after turn, while the city fell). Casters in a stack of our
/// operations keep their cast for the strike (`magic::soften`). A Mercenary another unit there can
/// hire holds no caster back (`magic::without_shared_hire`). Casting uses no moves: a caster
/// may still walk after it.
pub fn barrage(g: &mut Game, v: &View) {
    let p = v.p;
    if v.barbarian || !crate::magic::enabled(g, p) {
        return;
    }
    let d = g.d;
    let striking: Vec<GroupId> = v.campaign.ops.iter().flat_map(|o| o.groups.iter().copied()).collect();
    let barrage_spell = |s: SpellType| {
        let i = &d.spells[s];
        // FfH's explicit preferences (the Balseraphs' puppets, AI weight 1000) keep their time.
        i.ai_weight <= 0 && !i.battle_only && (i.damage > 0 || i.create_unit_type.is_some() && !i.permanent_unit_create || crate::magic::damage_spell(d, s))
    };
    let was = g.players[p].sum_sui_mode;
    g.players[p].sum_sui_mode = true;
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) || g.units[u].has_casted || g.units[u].death_delay || g.unit_is_cargo(u) {
            continue;
        }
        if g.units[u].group.is_some_and(|grp| striking.contains(&grp)) {
            continue;
        }
        let castable = crate::magic::without_shared_hire(g, u, &castable_spells(g, u));
        if !castable.iter().any(|&s| barrage_spell(s)) {
            continue;
        }
        let Some((spell, value)) = crate::magic::choose_turn_spell_from(g, v, u, &castable) else { continue };
        if !barrage_spell(spell) || value < BARRAGE_MIN {
            continue;
        }
        let newest = g.players[p].units.iter().copied().max();
        dlog::pick(g, p, "spell", "turn", &d.spells[spell].base.type_, "barrage");
        crate::magic::cast(g, u, spell, "barrage", value);
        let summons: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&n| newest.map_or(true, |m| n > m) && g.units[n].ai_suicide_summon).collect();
        for n in summons {
            // Out of its caster's group, so the attack moves it alone. A city is spent on only as
            // at the end of the turn: no strike of ours follows (an operation's casters cast in its
            // strike, `magic::soften`).
            if g.units[n].group.is_some_and(|grp| g.groups[grp].units.len() > 1) {
                g.unit_join_group(n, None, true);
            }
            summon_attacks(g, v, n, false);
        }
    }
    g.players[p].sum_sui_mode = was;
}

/// The least a summon spent at bad odds must take from the defender, in hit points (by
/// `magic::summon_fight`'s estimate): below it the attack only throws the summon away.
pub const SPEND_MIN_HP: i32 = 5;

/// How a summon ranks a target: at 5% odds or better by its odds (a city 10% more), as FfH's
/// `AI_anyAttack(.., 5)`; below, only when it may spend itself, by the hit points the fight takes
/// (`hp`, 0 when it may not), at least [`SPEND_MIN_HP`]: at such odds the summon's chance hardly
/// differs, the damage it does does. `None`: not a target.
pub fn summon_score(odds: i32, city: bool, hp: impl FnOnce() -> i32) -> Option<i64> {
    if odds >= 50 {
        return Some(1_000_000 + odds as i64 + if city { 100 } else { 0 });
    }
    let hp = hp();
    (hp >= SPEND_MIN_HP).then_some(hp as i64 + if city { 10 } else { 0 })
}

/// May temporary summon `n` attack at any odds ([`summon_target`])? Only when it
/// will be gone before it could act again (`duration` 1 or less: More Naval AI's
/// `AI_summonAttackMove`, `AI_anyAttack(.., 0)`) and it is not its stack's cover: a summon on a
/// plot an enemy can strike next turn, stronger in defense than every lasting unit of ours there,
/// is what that enemy would meet (the Balseraphs' Loki lost his health to a Spectre his puppet
/// had left him alone with, docs/AI_LOG.md, "Spellcasting").
fn may_spend(g: &Game, v: &View, n: UnitId) -> bool {
    let unit = &g.units[n];
    if unit.duration == 0 || unit.duration > 1 {
        return false;
    }
    !is_cover(g, v, g.unit_plot(n), crate::view::defense_power(g, n), Some(n))
}

/// Would a unit of defense power `def` on `plot` be our cover there: an enemy can strike the plot
/// next turn, and lasting units of ours stand on it (`except` aside), none of which defends as well?
pub fn is_cover(g: &Game, v: &View, plot: PlotIdx, def: i32, except: Option<UnitId>) -> bool {
    if v.danger_at(plot) == 0 {
        return false;
    }
    let mut ours = g.map.plots[plot].units.iter().filter(|&&o| Some(o) != except && g.units[o].owner == v.p && g.units[o].duration == 0).peekable();
    ours.peek().is_some() && ours.all(|&o| crate::view::defense_power(g, o) < def)
}

/// The plot fresh summon `n` attacks (C++ `AI_summonAttackMove`: `AI_anyAttack(baseMoves(), 5)`):
/// of the plots with visible enemies next to a plot it reaches with moves left this turn, the one
/// where its odds are best, at 5% or better (a city counts 10% more, as in
/// `units::attack_adjacent`). A plot holding only temporary summons is left alone, as in FfH:
/// they are gone before they could act again. FfH also walks toward targets up to `baseMoves()`
/// turns away; a summon gone at the start of our next turn only attacks what it reaches now.
/// A summon that [`may_spend`] itself also takes worse odds, where the fight still takes
/// [`SPEND_MIN_HP`] (a 5% target first) -- on a city only when our stacks strike after it
/// (`strike`): at the end of our turn a city's defenders heal before anything of ours could use
/// the damage, while units in the open that come for us fight hurt.
fn summon_target(g: &Game, v: &View, n: UnitId, strike: bool) -> Option<PlotIdx> {
    let owner = g.units[n].owner;
    let ut = g.units[n].unit_type;
    let spend = may_spend(g, v, n);
    let reach = crate::reach::Flood::default().run(g, n, 0, false);
    let mut seen: Vec<PlotIdx> = Vec::new();
    let mut best: Option<(PlotIdx, i64, i32)> = None;
    for r in reach.iter().filter(|r| r.turns == 0) {
        let (x, y) = g.map.xy(r.plot);
        for dir in 0..DirectionType::NUM {
            let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
            if seen.contains(&q) {
                continue;
            }
            seen.push(q);
            if !g.plot_is_visible_enemy_unit_for_unit(q, n) || !g.unit_can_move_or_attack_into(n, q, false) {
                continue;
            }
            if g.map.plots[q].units.iter().all(|&e| g.units[e].duration > 0) {
                continue;
            }
            let Some(def) = g.plot_get_best_defender(q, None, Some(owner), Some(n), false, false, false) else { continue };
            let odds = g.get_combat_odds(n, def);
            let city = g.map.plots[q].plot_city.is_some();
            let hp = || if spend && (strike || !city) { crate::magic::summon_fight(g, owner, ut, q).map_or(0, |(_, hp)| hp) } else { 0 };
            let Some(score) = summon_score(odds, city, hp) else { continue };
            if best.map_or(true, |(_, s, _)| score > s) {
                best = Some((q, score, odds));
            }
        }
    }
    if let Some((q, _, odds)) = best.filter(|&(_, _, odds)| odds < 50) {
        crate::trace!(g, owner, "summon {} spent at {} per mille on {:?}", g.d.units[ut].base.type_, odds, g.map.xy(q));
    }
    best.map(|(q, _, _)| q)
}

fn unit_value(d: &GameData, ut: UnitType) -> i32 {
    type_attack_power(d, ut) + type_defense_power(d, ut) / 2 + d.units[ut].ai_weight
}

fn enemy_near(g: &Game, u: UnitId, range: i32) -> bool {
    let (x, y) = (g.units[u].x, g.units[u].y);
    for i in -range..=range {
        for j in -range..=range {
            if let Some(q) = g.plot_xy(x, y, i, j) {
                if g.plot_is_visible_enemy_unit_for_unit(q, u) {
                    return true;
                }
            }
        }
    }
    false
}

fn summon_value(g: &Game, u: UnitId, spell: SpellType) -> i32 {
    let d = g.d;
    let info = &d.spells[spell];
    let Some(cu) = info.create_unit_type else { return 0 };
    let move_range = d.units[cu].moves + g.unit_get_extra_spell_move(u);
    if !enemy_near(g, u, move_range) {
        return 0;
    }
    let mut v = d.units[cu].attack_rating() / 10;
    v *= 100;
    v * info.create_unit_num
}

/// Would casting `spell` start, or risk, a war `u`'s team has not planned (`Game::unit_cast_wars`)?
/// A war is a decision of `diplomacy.rs`, not of a caster at the end of its turn.
pub fn unplanned_war(g: &Game, u: UnitId, spell: SpellType) -> bool {
    let team = g.unit_get_team(u);
    g.unit_cast_wars(u, spell).iter().any(|w| g.teams[team].ai_war_plan[w.team].is_none())
}

/// Port of `CvUnit::chooseSpell` (with AI value estimates).
pub fn choose_spell(g: &Game, u: UnitId) -> Option<SpellType> {
    choose_spell_from(g, u, &castable_spells(g, u))
}

/// [`choose_spell`] among `castable`, the spells `u` can cast now ([`castable_spells`]).
fn choose_spell_from(g: &Game, u: UnitId, castable: &[SpellType]) -> Option<SpellType> {
    let mut best: Option<SpellType> = None;
    let mut best_value = 0;
    dlog::begin(g, g.units[u].owner, "spell", "turn_ffh");
    for &spell in castable {
        dlog::nothing("spell", "turn_ffh", 0);
        let name = g.d.spells[spell].base.type_.as_str();
        if !crate::ext::may_cast(g, g.units[u].owner, spell) {
            dlog::refused("spell", "turn_ffh", name, "a world spell waits");
            continue;
        }
        if unplanned_war(g, u, spell) {
            dlog::refused("spell", "turn_ffh", name, "would start a war");
            continue;
        }
        // Civilization-specific values (civs/: e.g. Luchuirp units in our cities leave a Golden
        // Hammer to become an Engineer).
        dlog::open("spell");
        let value = crate::ext::spell_value(g, u, spell, ffh_value(g, u, spell));
        if value > crate::magic::HURTS_A_FRIEND {
            dlog::option("spell", "turn_ffh", name, value, dlog::Rate::ONE, "");
        } else {
            dlog::refused("spell", "turn_ffh", name, "would hurt a third party");
        }
        if value > best_value {
            best_value = value;
            best = Some(spell);
        }
    }
    best
}

/// Would casting anything cost `u` a promotion (Hidden)? Losing it next to an enemy moves the caster
/// away, or ends it.
fn cast_costs_promotion(g: &Game, u: UnitId) -> bool {
    g.d.promotions.keys().any(|pr| g.d.promotions[pr].removed_by_casting && g.units[u].has_promotion[pr])
}

/// Sirona's Touch: once a turn the owner of the Shrine of Sirona heals 15 damage of one unit, free,
/// and the unit keeps its own cast. So it is no rival of the unit's spells in [`end_turn`]: the
/// best fighter among the units hurt by 15 or more takes it.
pub fn sironas_touch(g: &mut Game, p: PlayerId) {
    if !g.players[p].feat_accomplished[FeatType::FEAT_HEAL_UNIT_PER_TURN] {
        return;
    }
    let Some(spell) = g.d.ty::<SpellType>("SPELL_SIRONAS_TOUCH") else { return };
    let best = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units[u].damage >= 15 && !g.units[u].death_delay && !cast_costs_promotion(g, u) && g.unit_can_cast(u, spell, false))
        .max_by_key(|&u| (g.unit_rating(u), std::cmp::Reverse(u)));
    if let Some(u) = best {
        crate::magic::cast(g, u, spell, "sirona", 15);
    }
}

/// The Seven Pines' Peace: a unit of ours that stands on them in our borders ends all our wars with
/// civilizations at once, for nothing. Cast when we want peace in every one of them.
pub fn seven_pines_peace(g: &mut Game, p: PlayerId) {
    let Some(spell) = g.d.ty::<SpellType>("SPELL_PEACE_SEVEN_PINES") else { return };
    let caster = g.players[p].units.iter().copied().find(|&u| !g.units[u].death_delay && !cast_costs_promotion(g, u) && g.unit_can_cast(u, spell, false));
    let Some(u) = caster else { return };
    let team = g.players[p].team;
    let enemies = g.team_wars_peace_ends(team);
    let plan = crate::victory::plan_ours(g, p);
    if !enemies.is_empty() && enemies.iter().all(|&enemy| crate::diplomacy::want_peace(g, team, enemy, &plan)) {
        crate::magic::cast(g, u, spell, "seven_pines", enemies.len() as i32);
    }
}

/// Corlindale's Peace ends all our wars with civilizations at once, at the price of the hero (300
/// hammers). Cast when we are losing a war to
/// a neighbour with a way to our cities by land, and want peace in every other: a war that merely
/// drags on is left to diplomacy, which asks no hero for it.
pub fn corlindales_peace(g: &mut Game, p: PlayerId) {
    let Some(spell) = g.d.ty::<SpellType>("SPELL_PEACE") else { return };
    let caster = g.players[p].units.iter().copied().find(|&u| !g.units[u].death_delay && g.unit_can_cast(u, spell, false));
    let Some(u) = caster else { return };
    let team = g.players[p].team;
    let enemies = g.team_wars_peace_ends(team);
    let plan = crate::victory::plan_ours(g, p);
    let lost = |enemy: TeamId| crate::diplomacy::losing_war(g, team, enemy) && crate::diplomacy::reach_distance(g, team, enemy).is_some();
    if enemies.iter().any(|&enemy| lost(enemy)) && enemies.iter().all(|&enemy| crate::diplomacy::want_peace(g, team, enemy, &plan)) {
        crate::trace!(g, p, "Corlindale ends {} wars", enemies.len());
        crate::magic::cast(g, u, spell, "corlindales_peace", enemies.len() as i32);
    }
}

/// `chooseSpell`'s value of one castable spell (before the civilization's say).
pub fn ffh_value(g: &Game, u: UnitId, spell: SpellType) -> i32 {
    if treetop_wasted(g, u, spell) {
        return 0;
    }
    let d = g.d;
    let here = g.unit_plot(u);
    let team = g.unit_get_team(u);
    let info = &d.spells[spell];
    let range = info.range;
    let mut value = 0;
    if info.create_unit_type.is_some() {
        value += summon_value(g, u, spell);
    }
    let mut log = dlog::Steps::new("spell", 0);
    log.at("summon", value);
    if info.damage != 0 {
        let (x, y) = (g.units[u].x, g.units[u].y);
        for i in -range..=range {
            for j in -range..=range {
                let Some(q) = g.plot_xy(x, y, i, j) else { continue };
                if q == here {
                    continue;
                }
                for &t in &g.map.plots[q].units {
                    if g.unit_is_invisible(t, team, false) || g.unit_is_immune_to_spell(t, u, spell) {
                        continue;
                    }
                    let enemy = g.unit_is_enemy(t, Some(team), None);
                    // (0 at the damage limit, and for one whose resistance takes all of it.)
                    if enemy && crate::magic::expected_damage(g, u, t, info.damage, info.damage_limit, info.damage_type) > 0 {
                        value += info.damage * 10;
                    }
                    let tteam = g.unit_get_team(t);
                    if tteam == team {
                        value -= info.damage * 20;
                    }
                    // Hurting a third party rules the spell out, however many enemies it hits, as
                    // in `magic::reached_value` (FfH took 1000 off, so three enemies outweighed it).
                    if tteam != team && !enemy && g.units[t].damage < info.damage_limit {
                        return i32::MIN / 2;
                    }
                }
            }
        }
    }
    log.at("damage", value);
    for promo in [info.add_promotion_type1, info.add_promotion_type2, info.add_promotion_type3].into_iter().flatten() {
        value += promotion_value(g, u, promo);
    }
    for promo in [info.remove_promotion_type1, info.remove_promotion_type2, info.remove_promotion_type3].into_iter().flatten() {
        value -= promotion_value(g, u, promo);
    }
    log.at("promotions", value);
    if let Some(cu) = info.convert_unit_type {
        value += unit_value(d, cu) - unit_value(d, g.units[u].unit_type);
    }
    log.at("conversion", value);
    if let Some(b) = info.create_building_type {
        if let Some(c) = g.map.plots[here].plot_city {
            value += building_value(g, c, b, 0);
        }
    }
    log.at("building", value);
    if info.create_feature_type.is_some() && !feature_pending(g, u) {
        value += 10;
    }
    if info.create_improvement_type.is_some() {
        value += 10;
    }
    log.at("feature_or_improvement", value);
    if info.dispel {
        value += 25 * (range + 1) * (range + 1);
    }
    log.at("dispel", value);
    if info.push {
        value += 20 * (range + 1) * (range + 1);
        if g.map.plots[here].plot_city.is_some() {
            value *= 3;
        }
    }
    log.at("push", value);
    if info.change_population != 0 {
        value += 50 * info.change_population;
    }
    log.at("population", value);
    if let Some(r) = info.spread_religion {
        // Our state religion in a city of ours without it (the spell asks that), or abroad where a
        // missionary of ours would go: the Council of Esus has no missionary, only this.
        let p = g.units[u].owner;
        let wanted = g.map.plots[here].plot_city.is_some_and(|c| {
            g.cities[c].owner == p || crate::units::abroad_religion(g, p) == Some(r) && crate::units::abroad_city(g, p, c, r)
        });
        if wanted && g.player_get_state_religion(p) == Some(r) {
            value += SPREAD_VALUE;
        }
    }
    log.at("religion", value);
    if info.cost != 0 {
        value -= gold_price(g, u, spell);
    }
    log.at("gold_cost", value);
    if info.immobile_turns > 1 {
        // (The timer loses a turn before its victim acts.)
        value += 20 * (info.immobile_turns - 1) * (range + 1) * (range + 1);
    }
    log.at("immobilize", value);
    if info.sacrifice_caster {
        value -= g.units[u].level * unit_value(d, g.units[u].unit_type);
    }
    log.at("sacrifice", value);
    if info.resistable {
        value /= 2;
    }
    log.at("resistable", value);
    value += repair_value(g, u, spell);
    log.at("repair", value);
    if crate::magic::is_call_of_the_grave(d, spell) {
        value += crate::magic::call_of_the_grave_value(g, u, None);
    }
    log.at("call_of_the_grave", value);
    dlog::term("spell", "ai_weight", info.ai_weight);
    value + info.ai_weight
}

/// What the gold of `spell` cast by `u` counts against it: 4 points a gold. A spell that converts its
/// caster is an upgrade by another name: its gold counts nothing while the treasury covers it and the
/// reserve of an upgrade (`units::can_pay_upgrade`). Below that, the data's `ai_weight` says that it is
/// worth the last gold too (the Doviello's only way up: docs/AI_LOG.md, "Doviello") at the usual
/// price; one without a weight (Drown) waits. A city's guard that would no longer keep order in it is
/// never converted for spare gold alone.
fn gold_price(g: &Game, u: UnitId, spell: SpellType) -> i32 {
    let d = g.d;
    let info = &d.spells[spell];
    let gold = g.unit_spell_gold_cost(u, spell);
    let Some(to) = info.convert_unit_type else { return 4 * gold };
    let from = g.units[u].unit_type;
    // (No order to keep in a city that knows no unhappiness.)
    let content = g.map.plots[g.unit_plot(u)].plot_city.is_some_and(|c| g.city_is_no_unhappiness(c));
    let order_lost = !content && crate::units::city_guard(g, u) && d.units[from].military_happiness && !d.units[to].military_happiness;
    if !order_lost && crate::units::can_pay_upgrade(g, u, gold) {
        0
    } else if info.ai_weight > 0 {
        4 * gold
    } else {
        (4 * gold).max(unit_value(d, to) - unit_value(d, from))
    }
}

/// Our state religion in one more city, for [`ffh_value`]: twice the 100 points its 25 gold cost.
const SPREAD_VALUE: i32 = 200;

/// Damage Repair removes from each target (the data's `spellRepair(pCaster,20)`).
const REPAIR_AMOUNT: i32 = 20;

/// Repair's worth when `spell` is Repair (else 0), as `magic.rs` values Heal: the hit points it
/// restores to our team's repair targets on the caster's plot (`Game::unit_is_repair_target`),
/// halved. Nothing in an invested city, where nothing heals.
fn repair_value(g: &Game, u: UnitId, spell: SpellType) -> i32 {
    static REPAIR: OnceLock<Option<SpellType>> = OnceLock::new();
    if *REPAIR.get_or_init(|| g.d.ty::<SpellType>("SPELL_REPAIR")) != Some(spell) {
        return 0;
    }
    if g.plot_siege_turns(g.unit_plot(u)) > 0 {
        return 0;
    }
    let team = g.unit_get_team(u);
    let restored: i32 = g.map.plots[g.unit_plot(u)]
        .units
        .iter()
        .filter(|&&t| g.unit_get_team(t) == team && g.unit_is_repair_target(t))
        .map(|&t| g.units[t].damage.min(REPAIR_AMOUNT))
        .sum();
    restored / 2
}

/// Is `spell` Treetop Defense with nobody of our team on the caster's plot left to fortify (all at
/// the most turns already, or units that cannot)? It does nothing else.
fn treetop_wasted(g: &Game, u: UnitId, spell: SpellType) -> bool {
    static TREETOP: OnceLock<Option<SpellType>> = OnceLock::new();
    if *TREETOP.get_or_init(|| g.d.ty::<SpellType>("SPELL_TREETOP_DEFENCE")) != Some(spell) {
        return false;
    }
    let team = g.unit_get_team(u);
    !g.map.plots[g.unit_plot(u)]
        .units
        .iter()
        .any(|&t| g.unit_get_team(t) == team && g.unit_is_fortifyable(t) && g.units[t].fortify_turns < g.d.defines.max_fortify_turns)
}

/// Is another unit on `u`'s plot casting a spell with a delay that puts a feature there (Bloom)? The
/// plot takes one: a second cast would hold `u` for the delay and then do nothing.
fn feature_pending(g: &Game, u: UnitId) -> bool {
    g.map.plots[g.unit_plot(u)]
        .units
        .iter()
        .any(|&o| o != u && !g.units[o].death_delay && g.units[o].delayed_spell.is_some_and(|s| g.d.spells[s].create_feature_type.is_some()))
}

/// `chooseSpell`'s terms for what a spell costs or gives besides its effect on units (for
/// `magic::turn_value`): a unit conversion, a feature or improvement, a push, population, gold,
/// the caster's sacrifice.
pub fn ffh_misc_value(g: &Game, u: UnitId, spell: SpellType) -> i32 {
    let d = g.d;
    let info = &d.spells[spell];
    let range = info.range;
    let mut value = 0;
    if let Some(cu) = info.convert_unit_type {
        value += unit_value(d, cu) - unit_value(d, g.units[u].unit_type);
    }
    if info.create_feature_type.is_some() && !feature_pending(g, u) {
        value += 10;
    }
    if info.create_improvement_type.is_some() {
        value += 10;
    }
    if info.push {
        value += 20 * (range + 1) * (range + 1);
        if g.map.plots[g.unit_plot(u)].plot_city.is_some() {
            value *= 3;
        }
    }
    if info.change_population != 0 {
        value += 50 * info.change_population;
    }
    if info.cost != 0 {
        value -= gold_price(g, u, spell);
    }
    if info.sacrifice_caster {
        value -= g.units[u].level * unit_value(d, g.units[u].unit_type);
    }
    value
}

/// C++ `CvUnitAI::isBuffer`: can cast a spell adding a beneficial promotion.
fn is_buffer(g: &Game, u: UnitId) -> bool {
    g.d.spells.keys().any(|s| is_buff_spell(g.d, s) && g.unit_can_cast(u, s, false) && !leaves_lying(g, u, s) && crate::items::may_take(g, u, s))
}

/// A spell adding a beneficial promotion (see [`is_buffer`]).
fn is_buff_spell(d: &GameData, s: SpellType) -> bool {
    d.spells[s].allow_ai && d.spells[s].add_promotion_type1.is_some_and(|p| d.promotions[p].ai_weight > 0)
}

/// Can `u` cast `s` now: `known` holds what it can cast when that is known
/// ([`castable_spells`]), else the rules are asked.
fn can_cast(g: &Game, u: UnitId, s: SpellType, known: Option<&[SpellType]>) -> bool {
    match known {
        Some(list) => list.contains(&s),
        None => g.d.spells[s].allow_ai && g.unit_can_cast(u, s, false) && !leaves_lying(g, u, s),
    }
}

/// C++ `CvUnitAI::AI_BuffCast` (`known`: see [`can_cast`]). True when it cast.
fn buff_cast(g: &mut Game, v: &View, u: UnitId, known: Option<&[SpellType]>) -> bool {
    if g.units[u].has_casted {
        return false;
    }
    let d = g.d;
    let mut best: Option<SpellType> = None;
    let mut best_value = 0;
    dlog::begin(g, g.units[u].owner, "spell", "buff");
    for s in d.spells.keys() {
        let info = &d.spells[s];
        let Some(p1) = info.add_promotion_type1 else { continue };
        if !can_cast(g, u, s, known) {
            continue;
        }
        let mut value = d.promotions[p1].ai_weight;
        if let Some(p2) = info.add_promotion_type2 {
            value += d.promotions[p2].ai_weight;
        }
        if let Some(p3) = info.add_promotion_type3 {
            value += d.promotions[p3].ai_weight;
        }
        dlog::nothing("spell", "buff", 0);
        dlog::open("spell");
        dlog::term("spell", "promotions_ai_weight", value);
        dlog::option("spell", "buff", &g.d.spells[s].base.type_, value, dlog::Rate::ONE, "");
        if value > best_value {
            best_value = value;
            best = Some(s);
        }
    }
    if let Some(s) = best {
        dlog::pick(g, v.p, "spell", "buff", &g.d.spells[s].base.type_, "value");
        cast_and_act(g, v, u, s, "buff", 0);
    } else {
        dlog::close("spell", "buff", "nothing worth casting");
    }
    best.is_some()
}

/// C++ `CvUnitAI::AI_SummonCast` (only when enemies are within the summon's reach; `known`:
/// see [`can_cast`]).
fn summon_cast(g: &mut Game, v: &View, u: UnitId, known: Option<&[SpellType]>) {
    if g.units[u].has_casted {
        return;
    }
    let mut best: Option<SpellType> = None;
    let mut best_value = 0;
    dlog::begin(g, g.units[u].owner, "spell", "summon");
    for s in g.d.spells.keys() {
        if g.d.spells[s].create_unit_type.is_none() || !can_cast(g, u, s, known) {
            continue;
        }
        let value = summon_value(g, u, s);
        dlog::nothing("spell", "summon", 0);
        dlog::open("spell");
        dlog::term("spell", "summon", value);
        dlog::option("spell", "summon", &g.d.spells[s].base.type_, value, dlog::Rate::ONE, "");
        if value > best_value {
            best_value = value;
            best = Some(s);
        }
    }
    if let Some(s) = best {
        dlog::pick(g, v.p, "spell", "summon", &g.d.spells[s].base.type_, "value");
        cast_and_act(g, v, u, s, "summon", 0);
    } else {
        dlog::close("spell", "summon", "nothing worth casting");
    }
}

/// Resurrection (this game's: a chosen dead unit of ours, `ffh_core::unit::fallen`): a caster in
/// one of our cities brings back the most valuable one (its cost, then its level), if it is worth
/// the caster's seven turns: a unit of cost 60 or more, or of level 3 or more.
fn resurrect(g: &mut Game, u: UnitId) -> bool {
    static SPELL: OnceLock<Option<SpellType>> = OnceLock::new();
    let Some(spell) = *SPELL.get_or_init(|| g.d.ty::<SpellType>("SPELL_RESSURECTION")) else { return false };
    let d = g.d;
    let unit = &g.units[u];
    if !d.spells[spell].promotion_prereq1.is_some_and(|pr| unit.has_promotion[pr]) || unit.has_casted || unit.delayed_spell.is_some() {
        return false;
    }
    if !g.unit_plot_opt(u).is_some_and(|q| g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner == unit.owner)) {
        return false;
    }
    let value = |r: &ffh_core::unit::fallen::FallenUnit| d.units[r.unit_type].production_cost.max(0) + 20 * r.level;
    let Some(best) = g.resurrection_candidates(u).into_iter().filter(|r| d.units[r.unit_type].production_cost >= 60 || r.level >= 3).max_by_key(|r| (value(r), r.id)) else { return false };
    let (target, worth) = (SpellTarget::Choice(best.id.0 as i32), value(best));
    if !g.unit_can_cast_at(u, spell, target) {
        return false;
    }
    let p = g.units[u].owner;
    crate::trace!(g, p, "resurrection: value {worth}");
    g.tel_cast_reason(u, "resurrection", worth as i64);
    dlog::forced(g, p, "spell", "module", &d.spells[spell].base.type_, "resurrection");
    g.unit_cast_at(u, spell, target);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{one_landmass_game_of, one_landmass_game_with};

    /// Repair is worth half the damage it removes from our golem, and needs a damaged target.
    #[test]
    fn repair_is_worth_the_damage_it_removes() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_LUCHUIRP"]);
        let d = g.d;
        let us = PlayerId(0);
        let caster = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADEPT"), 5, 5, Some(UnitAIType::UNITAI_MAGE), None);
        for name in ["PROMOTION_ENCHANTMENT1", "PROMOTION_DWARF"] {
            g.unit_set_has_promotion(caster, d.t::<PromotionType>(name), true);
        }
        let golem = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, None, None);
        g.unit_set_has_promotion(golem, d.t::<PromotionType>("PROMOTION_GOLEM"), true);
        assert!(g.unit_is_repair_target(golem));
        let repair = d.t::<SpellType>("SPELL_REPAIR");
        assert!(!g.unit_can_cast(caster, repair, false), "nothing to repair");
        g.units[golem].damage = 30;
        assert!(g.unit_can_cast(caster, repair, false), "the golem is damaged");
        assert_eq!(ffh_value(&g, caster, repair), 10);
        // Nothing heals in an invested city.
        let c = g.player_init_city(us, 5, 5, true, true);
        assert_eq!(ffh_value(&g, caster, repair), 10);
        g.cities[c].siege_turns = 1;
        assert_eq!(ffh_value(&g, caster, repair), 0);
        assert!(!g.unit_can_cast(caster, repair, false));
    }

    /// Treetop Defense fortifies the units on its tile: once all are fortified it is worth nothing.
    #[test]
    fn treetop_defence_waits_for_someone_to_fortify() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let us = PlayerId(0);
        let q = g.map.plot_xy(8, 5).unwrap();
        g.plot_set_feature_type(q, Some(d.t::<FeatureType>("FEATURE_FOREST")));
        let adept = g.player_init_unit(us, d.t::<UnitType>("UNIT_ADEPT"), 8, 5, Some(UnitAIType::UNITAI_MAGE), None);
        for name in ["PROMOTION_CHANNELING1", "PROMOTION_NATURE1"] {
            g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
        }
        let warrior = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, None, None);
        let treetop = d.t::<SpellType>("SPELL_TREETOP_DEFENCE");
        let most = d.defines.max_fortify_turns;
        g.unit_set_fortify_turns(adept, most);
        g.unit_set_fortify_turns(warrior, 0);
        assert!(g.unit_can_cast(adept, treetop, false));
        assert_eq!(ffh_value(&g, adept, treetop), 10);
        g.unit_set_fortify_turns(warrior, most);
        assert!(g.unit_can_cast(adept, treetop, false), "the rules still allow it");
        assert_eq!(ffh_value(&g, adept, treetop), 0);
        assert_eq!(would_cast(&g, adept, treetop), [false; 2]);
    }

    /// An Archmage with Death III is worth turning into a Lich: its training weight does not cancel
    /// the Lich's death damage.
    #[test]
    fn an_archmage_becomes_a_lich() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let mage = g.player_init_unit(PlayerId(0), d.t::<UnitType>("UNIT_ARCHMAGE"), 8, 5, Some(UnitAIType::UNITAI_MAGE), None);
        g.unit_set_has_promotion(mage, d.t::<PromotionType>("PROMOTION_DEATH3"), true);
        let lichdom = d.t::<SpellType>("SPELL_LICHDOM");
        assert!(g.unit_can_cast(mage, lichdom, false));
        assert_eq!(ffh_misc_value(&g, mage, lichdom), 300);
        assert_eq!(would_cast(&g, mage, lichdom), [true; 2]);
    }

    /// Bloom grows one forest on a tile: while one priest casts it, it is worth nothing to the next.
    #[test]
    fn a_second_priest_does_not_cast_the_same_bloom() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let us = PlayerId(0);
        for x in [8, 10] {
            let q = g.map.plot_xy(x, 5).unwrap();
            g.plot_set_owner(q, Some(us), false, false);
        }
        let bloom = d.t::<SpellType>("SPELL_BLOOM");
        let mut priest = |x: i32| {
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_SCOUT"), x, 5, None, None);
            g.units[u].religion = Some(d.t::<ReligionType>("RELIGION_FELLOWSHIP_OF_LEAVES"));
            for name in ["PROMOTION_CHANNELING2", "PROMOTION_DIVINE"] {
                g.unit_set_has_promotion(u, d.t::<PromotionType>(name), true);
            }
            u
        };
        let (first, second, elsewhere) = (priest(8), priest(8), priest(10));
        for u in [first, second, elsewhere] {
            assert!(g.unit_can_cast(u, bloom, false));
            assert_eq!((ffh_value(&g, u, bloom), ffh_misc_value(&g, u, bloom)), (10, 10));
        }
        g.unit_cast(first, bloom);
        assert_eq!(g.units[first].delayed_spell, Some(bloom));
        assert_eq!((ffh_value(&g, second, bloom), ffh_misc_value(&g, second, bloom)), (0, 0));
        assert_eq!(would_cast(&g, second, bloom), [false; 2]);
        assert_eq!(ffh_value(&g, elsewhere, bloom), 10, "another tile");
    }

    /// One neutral in reach rules a damage spell out, whatever it does to the enemies beside it.
    #[test]
    fn damage_that_reaches_a_neutral_is_never_cast() {
        let mut g = one_landmass_game_of(23, 3);
        let d = g.d;
        let (us, them, neutral) = (PlayerId(0), PlayerId(1), PlayerId(2));
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHMAGE"), 8, 5, Some(UnitAIType::UNITAI_MAGE), None);
        let (a, b) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(a, b, false, None);
        for _ in 0..8 {
            g.player_init_unit(them, warrior, 9, 5, None, None);
        }
        let spells = ["SPELL_SNOWFALL", "SPELL_SNOWFALL_GREATOR", "SPELL_RING_OF_FLAMES"].map(|s| d.t::<SpellType>(s));
        for s in spells {
            assert!(ffh_value(&g, mage, s) > 0);
        }
        let bystander = g.player_init_unit(neutral, warrior, 7, 5, None, None);
        for s in spells {
            assert!(ffh_value(&g, mage, s) < 0, "{}", d.spells[s].base.type_);
        }
        // One the spell can hurt no more is no reason to hold it.
        g.units[bystander].damage = 100;
        for s in spells {
            assert!(ffh_value(&g, mage, s) > 0);
        }
    }

    /// An enemy whose resistance takes all of a spell's damage is no reason to cast it (the entity
    /// audit, F1793).
    #[test]
    fn damage_an_enemy_resists_whole_is_worth_nothing() {
        let mut g = one_landmass_game_of(23, 2);
        let d = g.d;
        let (us, them) = (PlayerId(0), PlayerId(1));
        let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHMAGE"), 8, 5, Some(UnitAIType::UNITAI_MAGE), None);
        let (a, b) = (g.players[us].team, g.players[them].team);
        g.team_declare_war(a, b, false, None);
        let target = g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 9, 5, None, None);
        let spells = ["SPELL_SNOWFALL", "SPELL_SNOWFALL_GREATOR", "SPELL_RING_OF_FLAMES"].map(|s| d.t::<SpellType>(s));
        for s in spells {
            assert!(ffh_value(&g, mage, s) > 0, "{}", d.spells[s].base.type_);
        }
        // (Twice its level counts against the damage: 100 points.)
        g.units[target].level = 50;
        for s in spells {
            let info = &d.spells[s];
            assert_eq!(crate::magic::expected_damage(&g, mage, target, info.damage, info.damage_limit, info.damage_type), 0);
            assert!(ffh_value(&g, mage, s) <= 0, "{}", info.base.type_);
        }
    }

    /// The four Greater Werewolves of The Blade Returns leave the Godslayer lying and stay with it;
    /// another item on a barbarian's plot is picked up.
    #[test]
    fn the_godslayers_guards_leave_it_lying() {
        let mut g = one_landmass_game_of(23, 2);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        let d = g.d;
        let b = g.barbarian_player();
        let sword = g.player_init_unit(b, d.t::<UnitType>("EQUIPMENT_GODSLAYER"), 8, 5, None, None);
        let guards: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(b, d.t::<UnitType>("UNIT_GREATER_WEREWOLF"), 8, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        g.player_army_sync(b);
        let take = d.t::<SpellType>("SPELL_TAKE_GODSLAYER_UNIT");
        assert!(g.unit_can_cast(guards[0], take, false), "the rules allow it");
        let (here, ai) = (g.unit_plot(guards[0]), crate::Ai::new());
        for _ in 0..2 {
            g.players[b].turn_active = true;
            let mut v = View::new(&g, b);
            v.analyze(&g);
            crate::units::play(&ai, &mut g, &mut v);
            end_turn(&mut g, &v);
            assert!(g.units.contains(sword), "the Godslayer lies there");
            assert!(guards.iter().all(|&u| g.units.contains(u) && g.unit_plot(u) == here && !g.units[u].has_promotion[d.t::<PromotionType>("PROMOTION_GODSLAYER")]));
            for grp in g.players[b].groups.clone() {
                if g.groups.contains(grp) {
                    g.group_do_turn(grp);
                }
            }
        }
        let looter = g.player_init_unit(b, d.t::<UnitType>("UNIT_WARRIOR"), 14, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.player_init_unit(b, d.t::<UnitType>("EQUIPMENT_ORTHUSS_AXE"), 14, 5, None, None);
        assert!(castable_spells(&g, looter).contains(&d.t::<SpellType>("SPELL_TAKE_ORTHUSS_AXE_UNIT")));
    }

    /// A civilization's Bear or Lion Pride does not turn itself into a barbarian with a den; the
    /// barbarians' own still does.
    #[test]
    fn only_a_barbarian_animal_makes_a_den() {
        let mut g = one_landmass_game_of(23, 2);
        g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = false;
        g.setup.options[GameOptionType::GAMEOPTION_NO_LAIRS] = false;
        let d = g.d;
        let (us, wild) = (PlayerId(0), g.barbarian_player());
        for (unit, spell, terrain, y) in [
            ("UNIT_BEAR", "SPELL_CREATE_DEN_BEAR", "TERRAIN_TUNDRA", 4),
            ("UNIT_LION_PRIDE", "SPELL_CREATE_DEN_LION", "TERRAIN_PLAINS", 7),
        ] {
            let spell = d.t::<SpellType>(spell);
            for (owner, x) in [(us, 5), (wild, 14)] {
                g.plot_set_terrain_type(g.map.plot_xy(x, y).unwrap(), d.t::<TerrainType>(terrain), false);
                let u = g.player_init_unit(owner, d.t::<UnitType>(unit), x, y, Some(UnitAIType::UNITAI_ANIMAL), None);
                assert!(g.unit_can_cast(u, spell, false), "the rules allow it: {unit}");
                assert_eq!(castable_spells(&g, u).contains(&spell), owner == wild, "{unit}");
                assert_eq!(choose_spell(&g, u) == Some(spell), owner == wild, "{unit}");
            }
        }
    }

    /// The decision log says of such a spell why it was not cast; its value is a mark, no amount.
    #[test]
    fn a_spell_that_would_hurt_a_neutral_is_logged_as_refused() {
        let mut g = one_landmass_game_of(23, 2);
        let d = g.d;
        let (us, neutral) = (PlayerId(0), PlayerId(1));
        let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHMAGE"), 8, 5, Some(UnitAIType::UNITAI_MAGE), None);
        g.player_init_unit(neutral, d.t::<UnitType>("UNIT_WARRIOR"), 7, 5, None, None);
        // (A war we prepare: the rule on unplanned wars would refuse the spell first.)
        let (a, b) = (g.players[us].team, g.players[neutral].team);
        g.teams[a].ai_war_plan[b] = Some(WarPlanType::WARPLAN_PREPARING_TOTAL);
        let spell = d.t::<SpellType>("SPELL_SNOWFALL");
        assert!(!unplanned_war(&g, mage, spell) && ffh_value(&g, mage, spell) <= crate::magic::HURTS_A_FRIEND);
        dlog::enable();
        dlog::reset();
        assert_eq!(choose_spell_from(&g, mage, &[spell]), None);
        dlog::close("spell", "turn_ffh", "nothing worth casting");
        let log = dlog::json().unwrap();
        dlog::reset();
        dlog::disable();
        assert!(log.contains("\"barred\":{\"would hurt a third party\":1}"), "{log}");
        assert!(!log.contains(&(i32::MIN / 2).to_string()), "{log}");
    }

    /// `u`'s end-of-turn choices, FfH's and `magic.rs`'s: is either `spell`?
    fn would_cast(g: &Game, u: UnitId, spell: SpellType) -> [bool; 2] {
        let v = View::new(g, g.units[u].owner);
        [choose_spell(g, u) == Some(spell), crate::magic::choose_turn_spell(g, &v, u).is_some_and(|(s, _)| s == spell)]
    }

    /// Ars Moriendi casts Call of the Grave on enemies within two, for the barbarians as for a
    /// civilization, more with a Graveyard to empty; not for a Graveyard no unit stands on.
    #[test]
    fn call_of_the_grave_is_cast_on_enemies_in_reach() {
        let d = ffh_data::global();
        let spell = d.t::<SpellType>("SPELL_CALL_OF_THE_GRAVE");
        for barbarian in [true, false] {
            let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let (us, them) = (PlayerId(0), PlayerId(1));
            let p = if barbarian { g.barbarian_player() } else { us };
            if !barbarian {
                g.team_declare_war(g.players[us].team, g.players[them].team, true, None);
            }
            let ars = g.player_init_unit(p, d.t::<UnitType>("UNIT_ARS"), 8, 5, None, None);
            let grave = g.map.plot_xy(9, 5).unwrap();
            g.plot_set_improvement_type(grave, Some(d.t::<ImprovementType>("IMPROVEMENT_GRAVEYARD")));
            let alone = crate::magic::call_of_the_grave_value(&g, ars, None);
            assert_eq!(alone, 0, "nobody there");
            g.player_init_unit(them, d.t::<UnitType>("UNIT_CHAMPION"), 10, 5, None, None);
            assert!(g.unit_can_cast(ars, spell, false));
            let hurt = crate::magic::call_of_the_grave_value(&g, ars, None);
            assert!(hurt > 0);
            assert!(would_cast(&g, ars, spell)[if barbarian { 0 } else { 1 }], "barbarian: {barbarian}");
            g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 9, 5, None, None);
            assert!(crate::magic::call_of_the_grave_value(&g, ars, None) > 100 + hurt, "and three Wraiths");
        }
    }

    /// The Shrine of Sirona's heal goes to our best hurt fighter and leaves it its own cast.
    #[test]
    fn sironas_touch_heals_the_best_hurt_fighter() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let us = PlayerId(0);
        let c = g.player_init_city(us, 5, 5, true, true);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_SHRINE_OF_SIRONA"), 1);
        let warrior = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, None, None);
        let champion = g.player_init_unit(us, d.t::<UnitType>("UNIT_CHAMPION"), 10, 5, None, None);
        for u in [warrior, champion] {
            g.units[u].damage = 30;
        }
        g.players[us].feat_accomplished[FeatType::FEAT_HEAL_UNIT_PER_TURN] = true;
        crate::ext::end_turn(&mut g, us, false);
        assert_eq!((g.units[warrior].damage, g.units[champion].damage), (30, 15));
        assert!(!g.units[champion].has_casted && !g.players[us].feat_accomplished[FeatType::FEAT_HEAL_UNIT_PER_TURN]);
    }

    /// The Seven Pines end a war we want to end, not one just begun.
    #[test]
    fn the_seven_pines_end_the_wars_we_want_to_end() {
        for (turns, ended) in [(5, false), (80, true)] {
            let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let d = g.d;
            let (us, them) = (PlayerId(0), PlayerId(1));
            let q = g.map.plot_xy(8, 5).unwrap();
            g.plot_set_owner(q, Some(us), false, false);
            g.plot_set_improvement_type(q, Some(d.t::<ImprovementType>("IMPROVEMENT_SEVEN_PINES")));
            g.map.plots[q].python_active = true;
            let warrior = d.t::<UnitType>("UNIT_WARRIOR");
            let caster = g.player_init_unit(us, warrior, 8, 5, None, None);
            g.player_init_unit(them, warrior, 15, 5, None, None);
            let (a, b) = (g.players[us].team, g.players[them].team);
            g.team_declare_war(a, b, false, None);
            g.teams[a].ai_at_war_counter[b] = turns;
            assert!(g.unit_can_cast(caster, d.t::<SpellType>("SPELL_PEACE_SEVEN_PINES"), false));
            crate::ext::end_turn(&mut g, us, false);
            assert_eq!(!g.at_war(a, b), ended, "after {turns} turns of war");
        }
    }

    /// Corlindale gives his life for peace in a war we lose, not in one that merely lasts.
    #[test]
    fn corlindale_ends_a_war_we_lose() {
        for (their_success, ended) in [(0, false), (60, true)] {
            let mut g = one_landmass_game_with(23, &["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"]);
            let d = g.d;
            let (us, them) = (PlayerId(0), PlayerId(1));
            g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(them, 14, 5, true, true);
            let hero = g.player_init_unit(us, d.t::<UnitType>("UNIT_CORLINDALE"), 4, 5, None, None);
            for _ in 0..5 {
                g.player_init_unit(them, d.t::<UnitType>("UNIT_CHAMPION"), 14, 5, None, None);
            }
            let (a, b) = (g.players[us].team, g.players[them].team);
            g.team_declare_war(a, b, false, None);
            g.teams[a].ai_at_war_counter[b] = 50;
            g.teams[b].ai_war_success[a] = their_success;
            assert!(g.unit_can_cast(hero, d.t::<SpellType>("SPELL_PEACE"), false));
            crate::ext::end_turn(&mut g, us, false);
            assert_eq!(!g.at_war(a, b), ended, "their war success {their_success}");
        }
    }

    /// An AI of the Council of Esus spreads it to its own city; a rival's is its agents' work
    /// (esus.rs).
    #[test]
    fn the_council_of_esus_is_spread_to_our_own_cities() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let d = g.d;
        let (us, them) = (PlayerId(0), PlayerId(1));
        let esus = d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
        let spread = d.t::<SpellType>("SPELL_SPREAD_THE_COUNCIL_OF_ESUS");
        g.player_change_state_religion_count(us, 1);
        g.player_set_last_state_religion(us, Some(esus));
        let ours = g.player_init_city(us, 5, 5, true, true);
        g.player_init_city(them, 12, 5, true, true);
        g.players[us].gold = 100;
        let mut agent = |x: i32| {
            let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_SCOUT"), x, 5, None, None);
            g.units[u].religion = Some(esus);
            u
        };
        let (home, abroad) = (agent(5), agent(12));
        assert!(!g.cities[ours].has_religion[esus]);
        assert!(g.unit_can_cast(home, spread, false));
        assert!(ffh_value(&g, home, spread) > 0);
        assert_eq!(would_cast(&g, home, spread), [true; 2]);
        assert!(ffh_value(&g, abroad, spread) < 0, "no shrine of ours to gain by it");
        g.unit_cast(home, spread);
        assert!(g.cities[ours].has_religion[esus]);
    }

    /// A Warrior becomes a Drown when the treasury covers it and an upgrade's reserve, never for the last
    /// gold, not even at an Ingenuity leader's half price; and the guard that keeps a city in order stays.
    #[test]
    fn a_warrior_is_drowned_with_gold_to_spare() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_SIDAR"]);
        let d = g.d;
        let us = PlayerId(0);
        let c = g.player_init_city(us, 5, 5, true, true);
        g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_TEMPLE_OF_THE_OVERLORDS"), 1);
        g.player_change_state_religion_count(us, 1);
        g.player_set_last_state_religion(us, Some(d.t::<ReligionType>("RELIGION_OCTOPUS_OVERLORDS")));
        let warrior = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let drown = d.t::<SpellType>("SPELL_DROWN");
        for (modifier, gold, casts) in [(0, 1000, true), (0, 60, false), (-50, 1000, true), (-50, 60, false)] {
            g.players[us].upgrade_cost_modifier = modifier;
            g.players[us].gold = gold;
            assert!(g.unit_can_cast(warrior, drown, false));
            assert_eq!(would_cast(&g, warrior, drown), [casts; 2], "{gold} gold, modifier {modifier}");
        }
        g.players[us].gold = 1000;
        g.unit_ai_set_unit_ai_type(warrior, UnitAIType::UNITAI_CITY_DEFENSE);
        assert_eq!(would_cast(&g, warrior, drown), [false; 2], "it keeps order in the city");
    }

    /// The Doviello's upgrades cost what the rules take, half of it for an Ingenuity leader, and are cast
    /// without a reserve.
    #[test]
    fn a_conversion_is_priced_at_what_its_leader_pays() {
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_DOVIELLO"]);
        let d = g.d;
        let us = PlayerId(0);
        g.player_init_city(us, 5, 5, true, true);
        let beastman = g.player_init_unit(us, d.t::<UnitType>("UNIT_BEASTMAN"), 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let spell = d.t::<SpellType>("SPELL_UPGRADE_DOVIELLO_AXEMAN");
        let cost = d.spells[spell].cost;
        g.players[us].gold = cost;
        g.players[us].upgrade_cost_modifier = 0;
        let full = ffh_value(&g, beastman, spell);
        assert!(full > 0, "the only way up is worth the last gold");
        g.players[us].upgrade_cost_modifier = -50;
        assert_eq!(ffh_value(&g, beastman, spell), full + 4 * (cost - cost / 2));
    }

    /// The Crown of Command and the Black Mirror go to a better fighter, as the other items do, and
    /// stay there.
    #[test]
    fn the_better_fighter_takes_the_crown_and_the_mirror() {
        for item in ["CROWN_OF_COMMAND", "BLACK_MIRROR"] {
            let mut g = one_landmass_game_with(23, &["CIVILIZATION_BANNOR"]);
            let d = g.d;
            let us = PlayerId(0);
            let promotion = d.t::<PromotionType>(&format!("PROMOTION_{item}"));
            let take = d.t::<SpellType>(&format!("SPELL_TAKE_{item}_PROMOTION"));
            let warrior = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, None, None);
            let champion = g.player_init_unit(us, d.t::<UnitType>("UNIT_CHAMPION"), 8, 5, None, None);
            g.unit_set_has_promotion(warrior, promotion, true);
            assert_eq!(would_cast(&g, champion, take), [true; 2], "{item}");
            g.unit_cast(champion, take);
            assert!(g.units[champion].has_promotion[promotion] && !g.units[warrior].has_promotion[promotion]);
            g.units[champion].has_casted = false;
            assert_eq!(would_cast(&g, warrior, take), [false; 2], "{item}");
        }
    }

    /// Wonder and Steal, cast for their flat weight, wait while they could start a war we have
    /// not planned.
    #[test]
    fn a_cast_that_risks_an_unplanned_war_is_left_alone() {
        let d = ffh_data::global();
        let (us, them) = (PlayerId(0), PlayerId(1));
        let civs = ["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"];
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        let plan = Some(WarPlanType::WARPLAN_PREPARING_TOTAL);

        let mut g = one_landmass_game_with(23, &civs);
        let (a, b) = (g.players[us].team, g.players[them].team);
        g.team_meet(a, b, false);
        let wonder = d.t::<SpellType>("SPELL_WONDER");
        let mage = g.player_init_unit(us, d.t::<UnitType>("UNIT_ARCHMAGE"), 8, 5, Some(UnitAIType::UNITAI_MAGE), None);
        for name in ["PROMOTION_CHAOS1", "PROMOTION_CHAOS2", "PROMOTION_CHAOS3"] {
            g.unit_set_has_promotion(mage, d.t::<PromotionType>(name), true);
        }
        assert_eq!(would_cast(&g, mage, wonder), [true; 2], "nobody to anger");
        let q = g.map.plot_xy(9, 5).unwrap();
        g.plot_set_owner(q, Some(them), false, false);
        g.player_init_unit(them, warrior, 9, 5, None, None);
        assert_eq!(would_cast(&g, mage, wonder), [false; 2], "beside a neutral on its land");
        g.teams[a].ai_war_plan[b] = plan;
        assert_eq!(would_cast(&g, mage, wonder), [true; 2], "a war we prepare");

        let mut g = one_landmass_game_with(23, &civs);
        g.team_meet(a, b, false);
        let steal = d.t::<SpellType>("SPELL_STEAL");
        let esus = d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
        g.player_change_state_religion_count(us, 1);
        g.player_set_last_state_religion(us, Some(esus));
        let thief = g.player_init_unit(us, d.t::<UnitType>("UNIT_SCOUT"), 8, 5, None, None);
        g.units[thief].religion = Some(esus);
        let victim = g.player_init_unit(them, warrior, 8, 5, None, None);
        let item = d.promotions.keys().find(|&pr| d.promotions[pr].equipment).unwrap();
        g.unit_set_has_promotion(victim, item, true);
        assert!(g.unit_can_cast(thief, steal, false));
        assert_eq!(would_cast(&g, thief, steal), [false; 2]);
        g.teams[a].ai_war_plan[b] = plan;
        assert_eq!(would_cast(&g, thief, steal), [true; 2]);
    }
}
