//! Field armies: stacks that hunt barbarians and animals near our lands, clear lairs (an AI
//! unit entering a lair destroys it, FfH `CvUnit::setXY`), and take barbarian and enemy cities
//! in coordinated operations (`campaign.rs`).
//!
//! A stack is a selection group led by an army unit; army units meeting on a plot merge (up
//! to [`MAX_STACK`]). Attacks go through the rules' group attack (`MISSION_MOVE_TO` with
//! `MOVE_DIRECT_ATTACK`: the best attacker fights, or a sacrifice when the odds are poor),
//! repeated while the odds of the best attacker against the best defender, given how many
//! attackers remain for how many defenders, make the assault worth it (C++
//! `AI_groupAttack`/`AI_attackCityMove` follow-through).

use ffh_core::defs::{MOVE_BOATS, MOVE_IGNORE_DANGER};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::naval::has_way;
use crate::production::garrison;
use crate::units::{alive, hold, move_to, skip, walk_to_a_city};
use crate::view::{attack_power, defense_power, View};

/// Largest stack we build.
pub const MAX_STACK: usize = 8;

/// A target for a field army (computed once per turn in the view).
#[derive(Copy, Clone, Debug)]
pub struct Target {
    pub plot: PlotIdx,
    pub value: i32,
    /// Enemy (non-animal or animal) units visible there.
    pub units: i32,
    pub city: bool,
    pub lair: bool,
}

/// A field unit of ours the AI's stacks command (attack, city attack, collateral, counter, reserve
/// and pillage roles, on land). Never a Held one (the Tower of the Elements' guardians): it cannot
/// leave its plot, so no stack, operation or landing can count on it.
pub fn is_army_unit(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    let info = &g.d.units[unit.unit_type];
    info.attack_rating() > 0
        && !info.found
        && !g.unit_is_held(u)
        && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
        && unit.ai_type.is_some_and(is_army_ai)
}

/// The roles of [`is_army_unit`] (a city's defender is none).
pub(crate) fn is_army_ai(role: UnitAIType) -> bool {
    matches!(
        role,
        UnitAIType::UNITAI_ATTACK | UnitAIType::UNITAI_ATTACK_CITY | UnitAIType::UNITAI_COLLATERAL | UnitAIType::UNITAI_COUNTER | UnitAIType::UNITAI_RESERVE | UnitAIType::UNITAI_PILLAGE
    )
}

/// Units of the group able to attack now (not the casters that march with it without fighting
/// for it, `magic::spared_caster`).
fn attackers(g: &Game, grp: GroupId) -> Vec<UnitId> {
    g.groups[grp].units.iter().copied().filter(|&u| crate::campaign::fights(g, u) && g.unit_moves_left(u) > 0).collect()
}

/// Fight estimate against a plot.
#[derive(Copy, Clone, Debug)]
pub struct Assessment {
    /// Best odds (per mille) of one of our attackers against their best defender.
    pub best: i32,
    /// Defenders there.
    pub n_def: i32,
    /// Our attackers able to fight now.
    pub n_att: i32,
    /// Expected "defender kills" of the whole stack, per mille: each attacker counts its odds
    /// plus a third of the rest (a lost fight still wounds the defender); collateral
    /// attackers count more against stacks.
    pub effective: i32,
}

/// Fight estimate against plot `q`.
pub(crate) fn assess(g: &Game, grp: GroupId, q: PlotIdx) -> Option<Assessment> {
    let mut atts = attackers(g, grp);
    if atts.is_empty() {
        return None;
    }
    atts.sort_by_key(|&u| (std::cmp::Reverse(attack_power(g, u)), u));
    let owner = g.groups[grp].owner;
    let mut best = 0;
    let mut n_def = 0;
    let mut effective = 0;
    let mut any = false;
    for &u in atts.iter().take(MAX_STACK) {
        if !g.unit_can_move_or_attack_into(u, q, false) {
            continue;
        }
        any = true;
        let Some(def) = g.plot_get_best_defender(q, None, Some(owner), Some(u), false, false, false) else {
            return Some(Assessment { best: 1000, n_def: 0, n_att: atts.len() as i32, effective: 1000 * atts.len() as i32 });
        };
        let odds = g.get_combat_odds(u, def);
        best = best.max(odds);
        n_def = n_def.max(g.plot_get_num_visible_enemy_defenders(q, u));
        effective += odds + (1000 - odds) / 3;
        if g.d.units[g.units[u].unit_type].collateral_damage > 0 {
            effective += 250;
        }
    }
    if !any {
        return None;
    }
    Some(Assessment { best, n_def: n_def.max(1), n_att: atts.len() as i32, effective })
}

/// The group attack of `grp` on plot `q` played in expected values as the rules will fight it
/// (`combat_sim::simulate`, [`Order::Group`](crate::combat_sim::Order::Group)): the attackers
/// that can attack there, against the defenders we see. Raiders on our land
/// or within three plots of one of our cities (any enemy but animals, which stay out of our
/// borders) count four times what they are worth: left alone they take the city. (Valued at face
/// value, the stacks let them be, and more of our cities fell to the barbarians: docs/AI.md,
/// round 7g.)
pub(crate) fn field_sim(g: &Game, grp: GroupId, q: PlotIdx) -> Option<crate::combat_sim::Sim> {
    let atts: Vec<UnitId> = attackers(g, grp).into_iter().filter(|&u| g.unit_can_move_or_attack_into(u, q, false)).collect();
    if atts.is_empty() {
        return None;
    }
    let p = g.groups[grp].owner;
    let team = g.players[p].team;
    let defs = crate::combat_sim::visible_defenders(g, team, q);
    let animals = !defs.is_empty() && defs.iter().all(|&d| g.d.units[g.units[d].unit_type].animal);
    let ours = g.map.plots[q].owner.is_some_and(|o| g.players[o].team == team);
    let (x, y) = g.map.xy(q);
    let near_city = ours || g.players[p].cities.iter().any(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) <= 3);
    let kill_pct = if !animals && near_city { 400 } else { 100 };
    // (A city's defence grows its guards only: `combat_sim::pair`.)
    Some(crate::combat_sim::simulate(g, q, &defs, &atts, 0, crate::combat_sim::Order::Group, kill_pct, 200))
}

/// Is the group attack [`field_sim`] played worth starting (or, `fought`, going on with)? As an
/// expert decides, on the simulation's numbers. Nothing to fight (a worker to capture, our own
/// units there): yes. The attacker the rules send has good odds (65%; 75% for a `hurt` stack):
/// yes -- a raider, an animal, a shot at a barbarian town's garrison. Wearing the defenders down
/// at worse odds: only when the stack clears the plot (every defender 80% sure to fall) and the
/// kills are worth more than the losses (`gain`). A city to `capture` (an opportune capture, a
/// landing): when it falls; once the fighting has started, also on good odds or a winning trade.
/// (Before round 7g -- switch `FIELD_SIM` off, removed once kept -- `attack_ok`, which counted a
/// third of a kill for every lost fight whatever the odds,
/// the defender's strength or its first strikes -- it sent four Warriors at a Griffon at 1% -- and
/// took the odds against a defender at full health for each attacker. Measured first as a pure
/// trade of what kills and losses are worth, the stacks traded lone units at 35-50% odds and the
/// player fell behind in units by turn 100: docs/AI.md, round 7g.)
pub(crate) fn field_go(s: &crate::combat_sim::Sim, city: bool, capture: bool, fought: bool, hurt: bool) -> bool {
    if s.n_def == 0 {
        return true;
    }
    let falls = s.used.is_some();
    if city && capture && !fought {
        return falls;
    }
    let good = s.first >= if hurt { 750 } else { 650 };
    good || falls && s.gain > 0
}

// ----------------------------------------------------------------------------
// The field rule on the rules' battle forecast (switch `FORECAST`)
// ----------------------------------------------------------------------------

/// Attack when the plot falls this turn with this chance (per mille; the forecast's `p_take`,
/// calibrated: docs/CALIBRATION.md) ...
pub const TAKE_BAR: i32 = 650;
/// ... with this chance for a hurt stack (a unit over 35% damage; round 7g's 75%) ...
pub const TAKE_BAR_HURT: i32 = 750;
/// ... or with this chance when the trade is favourable: more enemy units are expected to fall
/// than ours, the enemy's counted at [`RAIDER_KILL_PCT`] when they are raiders near our cities
/// (round 7g's `gain > 0`, in units: what kills and losses are worth on each side).
pub const TRADE_BAR: i32 = 500;
/// A city to capture (an opportune capture, a landing) is attacked when it falls with this chance.
pub const CAPTURE_BAR: i32 = 650;
/// Raiders (any enemy but animals) on our land or within three plots of one of our cities count
/// this percent in the trade: left alone they take the city (round 7g).
pub const RAIDER_KILL_PCT: i32 = 400;
/// The forecast is skipped, and the attack declined, when the attack power of our units that
/// would fight is under this percent of the defence power of the defenders we see (the rules'
/// strengths without the ground, the city or fortification, which only help the defender).
pub const HOPELESS_PCT: i32 = 25;

/// Does player `p` decide its attacks on the forecast (switch `FORECAST`; never the barbarians)?
pub(crate) fn forecast_on(g: &Game, p: PlayerId) -> bool {
    !g.player_is_barbarian(p) && crate::switches::FORECAST.on(g, p)
}

/// The percent the enemy units on `q` count in a trade for `p` ([`RAIDER_KILL_PCT`] for raiders
/// near our cities, else 100): `field_sim`'s weight of round 7g.
fn kill_pct(g: &Game, p: PlayerId, defs: &[UnitId], q: PlotIdx) -> i32 {
    let team = g.players[p].team;
    let animals = !defs.is_empty() && defs.iter().all(|&d| g.d.units[g.units[d].unit_type].animal);
    let ours = g.map.plots[q].owner.is_some_and(|o| g.players[o].team == team);
    let (x, y) = g.map.xy(q);
    let near_city = ours || g.players[p].cities.iter().any(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) <= 3);
    if !animals && near_city {
        RAIDER_KILL_PCT
    } else {
        100
    }
}

/// A battle wears a plot's defenders down ([`Rule::Wear`]) when it is expected to kill at least this many
/// of them (hundredths of a unit).
const WEAR_MIN_X100: i32 = 50;

/// What a field attack is decided against.
#[derive(Copy, Clone, Debug)]
pub(crate) enum Rule {
    /// The field rule ([`field_rule`]).
    Field { city: bool, capture: bool, fought: bool, hurt: bool },
    /// The field rule for a plot there are more turns to take (the guards of a seal's site): also when a
    /// battle wears them down, at no more than half their losses for us ([`WEAR_MIN_X100`]). A plot the
    /// stack does not clear in one turn it clears in two.
    Wear,
    /// A single unit's attack at a bar of its own (`units::attack_adjacent`: an explorer, a
    /// sortie), per mille of the chance the plot falls.
    Bar(i32),
}

impl Rule {
    /// The bars the decision reads (where a first look is checked again).
    fn bars(self) -> Vec<i32> {
        match self {
            Rule::Field { city: true, capture: true, fought: false, .. } => vec![CAPTURE_BAR],
            Rule::Wear => vec![TAKE_BAR, TRADE_BAR],
            Rule::Field { hurt, .. } => vec![if hurt { TAKE_BAR_HURT } else { TAKE_BAR }, TRADE_BAR],
            Rule::Bar(b) => vec![b],
        }
    }
}

/// The field rule on the forecast `e` (round 7g's shape, the bars meaning what they say): a city
/// to capture when it falls ([`CAPTURE_BAR`]); else when the plot falls likely ([`TAKE_BAR`],
/// [`TAKE_BAR_HURT`]), or at worse odds ([`TRADE_BAR`]) when the trade is favourable (the enemy's
/// expected losses, at `kill_pct` percent, above ours). A capture once the fighting has started
/// goes on as any attack.
pub(crate) fn field_rule(e: &crate::forecast::Est, kill_pct: i32, rule: Rule) -> bool {
    let trade = e.enemy_lost_x100 as i64 * kill_pct as i64 > e.own_lost_x100 as i64 * 100;
    match rule {
        Rule::Field { city: true, capture: true, fought: false, .. } => e.p_take >= CAPTURE_BAR,
        Rule::Field { hurt, .. } => e.p_take >= if hurt { TAKE_BAR_HURT } else { TAKE_BAR } || e.p_take >= TRADE_BAR && trade,
        Rule::Wear => e.p_take >= TAKE_BAR || e.p_take >= TRADE_BAR && trade || e.enemy_lost_x100 >= WEAR_MIN_X100 && e.enemy_lost_x100 >= 2 * e.own_lost_x100,
        Rule::Bar(b) => e.p_take >= b,
    }
}

/// A hero or a veteran of ours (`campaign::precious_bar`) whose chance to fall
/// in the forecast `f` is above what its bar allows (a hero at 60% falls at most 40% of the
/// time): `(unit, fall percent, bar)`. Under engagements every unit of the plot fights, heroes
/// included, so the gate reads each one's fall instead of the first attacker's odds.
fn precious_falls(g: &Game, p: PlayerId, f: &ffh_core::engagement::Forecast) -> Option<(UnitId, i32, i32)> {
    f.per.iter().filter(|x| x.side == ffh_core::engagement::Side::Attacker && g.units.contains(x.unit) && g.units[x.unit].owner == p).find_map(|x| {
        let bar = crate::campaign::precious_bar(g, x.unit);
        (bar > 0 && x.fall_pct * 10 > 1000 - bar).then_some((x.unit, x.fall_pct, bar))
    })
}

/// A field attack's answer on the forecast ([`field_call`]).
#[derive(Clone, Debug)]
pub(crate) struct Call {
    pub go: bool,
    /// Why: `no_defenders`, `no_attacker`, `hopeless` (the pre-filter), `refused` (the rules'
    /// forecast refused the battle), `precious`, `forecast`.
    pub why: &'static str,
    pub est: Option<crate::forecast::Est>,
    pub kill_pct: i32,
    pub precious: Option<(UnitId, i32, i32)>,
}

/// The real pool of `p`'s units on `from` that would fight an attack on `q` now, as one attack.
pub(crate) fn pool_attack(g: &Game, p: PlayerId, from: PlotIdx, q: PlotIdx) -> crate::forecast::Attacks {
    let pool = g.engage_attackers(p, from, q, ffh_core::engagement::WarTest::AtWar);
    if pool.is_empty() {
        Vec::new()
    } else {
        vec![(pool, from)]
    }
}

/// The attack of `attacks` (player `p`'s units, each group from its plot next to `q`) on plot
/// `q`, decided on the forecast ([`field_rule`] or a bar, `rule`): nothing to fight there is a go;
/// a hopeless attack ([`HOPELESS_PCT`]) is declined without a forecast; the forecast
/// ([`crate::forecast::decide_turn`]; at a city the assault that presses on, as the strike's:
/// [`crate::forecast::decide_assault`]) decides, and a precious unit that would fall too likely
/// holds the attack. With telemetry on, the decision is recorded beside what round 7g's rule
/// says (`old`, computed by the caller) as decision `attack_rule` `<site>:<agree_go | agree_hold
/// | new_attack | new_decline>` (`site` `None`: not recorded).
pub(crate) fn field_call(g: &Game, v: &View, p: PlayerId, attacks: &crate::forecast::Attacks, q: PlotIdx, rule: Rule, site: Option<&'static str>, old: impl FnOnce() -> Option<(bool, crate::combat_sim::Sim)>) -> Call {
    let team = g.players[p].team;
    // The defenders the attack meets as the rules pick them (never
    // an invisible unit), where the AI knows the units (`view::sees_units`; else none, and the
    // stack walks in as before).
    let force: Vec<UnitId> = attacks.iter().flat_map(|a| a.0.iter().copied()).collect();
    let defs = if crate::view::sees_units(g, team, q) { g.engage_defenders(q, p, &force, ffh_core::engagement::WarTest::AtWar) } else { Vec::new() };
    let kp = kill_pct(g, p, &defs, q);
    let mut call = Call { go: false, why: "forecast", est: None, kill_pct: kp, precious: None };
    let checked = std::cell::Cell::new(-1);
    let tel = g.telemetry.on();
    if defs.is_empty() {
        call.go = true;
        call.why = "no_defenders";
    } else if attacks.iter().all(|a| a.0.is_empty()) {
        call.why = "no_attacker";
    } else {
        let ours: i64 = attacks.iter().flat_map(|a| a.0.iter()).map(|&u| attack_power(g, u) as i64).sum();
        let theirs: i64 = defs.iter().map(|&d| defense_power(g, d) as i64).sum();
        let hopeless = ours * 100 < theirs * HOPELESS_PCT as i64;
        if !hopeless || tel {
            // At a city the units may press on this turn (a battle never takes a defended city), so
            // the forecast presses on too; the waves, where each unit fights once, gave a squad
            // that was sure to beat every defender no chance to take the city.
            let city = matches!(rule, Rule::Field { city: true, .. });
            let decide = if city { crate::forecast::decide_assault } else { crate::forecast::decide_turn };
            match decide(g, Some(&v.forecasts), attacks, q, &rule.bars(), tel.then_some(&checked)) {
                None => call.why = "refused",
                Some(f) => {
                    let e = crate::forecast::Est::of(&f);
                    call.est = Some(e);
                    call.go = field_rule(&e, kp, rule);
                    if call.go {
                        call.precious = precious_falls(g, p, &f);
                        if call.precious.is_some() {
                            call.go = false;
                            call.why = "precious";
                        }
                    }
                }
            }
        }
        if hopeless {
            // (The ledger of the pre-filter: how often the forecast would have attacked.)
            if call.go {
                g.tel_decision(p, "attack_rule", "hopeless_contradicted", "", 1, String::new);
            }
            g.tel_decision(p, "attack_rule", "hopeless", "", 1, String::new);
            call.go = false;
            call.why = "hopeless";
        }
    }
    if tel {
        if let Some(site) = site {
            let o = old();
            let old_go = o.as_ref().is_some_and(|x| x.0);
            let class = match (old_go, call.go) {
                (true, true) => "agree_go",
                (false, false) => "agree_hold",
                (false, true) => "new_attack",
                (true, false) => "new_decline",
            };
            let (x, y) = g.map.xy(q);
            g.tel_decision(p, "attack_rule", &format!("{site}:{class}"), call.why, 1, || {
                let e = call.est.unwrap_or_default();
                let s = o.map(|x| x.1).unwrap_or_default();
                format!(
                    "{{\"site\":\"{site}\",\"class\":\"{class}\",\"x\":{x},\"y\":{y},\"go\":{},\"old\":{old_go},\"why\":\"{}\",\"p_take\":{},\"p_wipe\":{},\"p_repulsed\":{},\"own_lost_x100\":{},\"enemy_lost_x100\":{},\"n_att\":{},\"n_def\":{},\"kill_pct\":{kp},\"full\":{},\"old_first\":{},\"old_falls\":{},\"old_gain\":{},\"old_p_fall\":{},\"n_defs\":{},\"city\":{},\"from\":[{}]}}",
                    call.go,
                    call.why,
                    e.p_take,
                    e.p_wipe,
                    e.p_repulsed,
                    e.own_lost_x100,
                    e.enemy_lost_x100,
                    e.n_att,
                    e.n_def,
                    checked.get(),
                    s.first,
                    s.used.is_some(),
                    s.gain,
                    s.p_fall,
                    defs.len(),
                    g.map.plots[q].plot_city.is_some(),
                    attacks.iter().map(|a| { let (ax, ay) = g.map.xy(a.1); format!("[{ax},{ay},{}]", a.0.len()) }).collect::<Vec<_>>().join(",")
                )
            });
        }
        if let Some(e) = call.est.filter(|_| checked.get() >= 0) {
            // A first look the full forecast would have decided the other way.
            let full = crate::forecast::Est { p_take: checked.get(), ..e };
            if field_rule(&full, kp, rule) != field_rule(&e, kp, rule) {
                g.tel_decision(p, "attack_rule", "fast_overturned", "", 1, String::new);
            }
            g.tel_decision(p, "attack_rule", "fast_checked", "", 1, String::new);
        }
    }
    call
}

/// The attacker the rules would send from `grp` into `q` (`AI_getBestGroupAttacker`, which already
/// puts heroes, veterans and war wizards last) is a hero or a veteran below its odds
/// (`campaign::precious_bar`), or a caster marching with the stack below war wizard odds
/// (`magic::spared_caster`): `(unit, odds, bar)`. The others are worse still, so the stack does
/// not attack there -- and does not pick the target either: a Balseraph stack whose best attacker
/// was a level-5 Warrior at 35% stood next to the same raider for 12 turns (docs/AI.md, "Forks of
/// the hero gate").
fn precious_holds(g: &Game, grp: GroupId, q: PlotIdx) -> Option<(UnitId, i32, i32)> {
    let p = g.units[g.group_get_head_unit(grp)?].owner;
    let b = g.group_ai_get_best_group_attacker(grp, q, false, false, false).0?;
    // A caster that marches with the stack (`magic::spared_caster`): the rules send it below war
    // wizard odds only when no other unit of the stack can attack; then the stack stops too.
    let caster_bar = if crate::magic::spared_caster(g, b) { crate::magic::SPARED_CASTER_ODDS } else { 0 };
    let bar = crate::campaign::precious_bar(g, b).max(caster_bar);
    if bar == 0 {
        return None;
    }
    let odds = g.plot_get_best_defender(q, None, Some(p), Some(b), false, false, false).map_or(1000, |d| g.get_combat_odds(b, d));
    (odds < bar).then_some((b, odds, bar))
}

/// Round 7g's answer for the record beside the forecast's ([`field_call`]): `field_go` on
/// [`field_sim`], and with `precious` the hero gate ([`precious_holds`]).
fn old_field(g: &Game, grp: GroupId, q: PlotIdx, city: bool, capture: bool, fought: bool, hurt: bool, precious: bool) -> Option<(bool, crate::combat_sim::Sim)> {
    let s = field_sim(g, grp, q)?;
    Some((field_go(&s, city, capture, fought, hurt) && (!precious || precious_holds(g, grp, q).is_none()), s))
}

/// [`assault`] on the forecast (switch `FORECAST`): each attack is one engagement of the pool on
/// the group's plot (the formation, then its reserve on the next order), decided before each on
/// the forecast of the battles the units left there fight this turn ([`field_call`]).
fn assault_forecast(g: &mut Game, v: &View, grp: GroupId, q: PlotIdx, wear: bool) -> bool {
    let p = v.p;
    let mut fought = false;
    let city = g.map.plots[q].plot_city.is_some();
    let Some(head) = g.group_get_head_unit(grp) else { return false };
    let from = g.unit_plot(head);
    let rule = |fought: bool| if wear { Rule::Wear } else { Rule::Field { city, capture: false, fought, hurt: false } };
    let first = field_call(g, v, p, &pool_attack(g, p, from, q), q, rule(false), Some("assault"), || old_field(g, grp, q, city, false, false, false, true));
    if g.telemetry.on() {
        if let Some(s) = field_sim(g, grp, q) {
            crate::predict::field(g, p, q, &s, city, first.go, "assault");
        }
        crate::predict::field2(g, Some(&v.forecasts), p, from, q, city, first.go, "assault");
    }
    let mut engines = false;
    if first.go {
        let atts = attackers(g, grp);
        crate::magic::before_attack(g, v, q, &atts);
        engines = bombard_first(g, grp, q);
    }
    let city_there = g.map.plots[q].plot_city;
    let (mut acted, mut last) = (engines, None);
    for _ in 0..12 {
        if !alive(g, grp) {
            break;
        }
        let Some(head) = g.group_get_head_unit(grp) else { break };
        if !g.plot_is_visible_enemy_unit_for_unit(q, head) {
            break;
        }
        let from = g.unit_plot(head);
        let c = field_call(g, v, p, &pool_attack(g, p, from, q), q, rule(fought), fought.then_some("assault_more"), || old_field(g, grp, q, city, false, fought, false, true));
        crate::trace!(g, p, "  assault {:?} on {:?} forecast: {:?}", grp, g.map.xy(q), c);
        if !c.go {
            if let Some((b, fall, bar)) = c.precious {
                crate::trace!(g, p, "stack {:?} holds: {} would fall {}% (wants {})", grp, g.d.units[g.units[b].unit_type].base.type_, fall, bar);
                g.tel_decision(p, "military", "precious_held", "assault", 1, String::new);
            }
            break;
        }
        let pool = g.engage_attackers(p, from, q, ffh_core::engagement::WarTest::AtWar);
        // The first battle is the group's order; the next ones (the reserve the formation left)
        // are ordered by a unit of the pool that can still attack, out of its group: a group
        // whose other units have attacked cannot start a move (before, the forecast counted the
        // reserve and the group's order then did nothing). Also the first one after the group's engines
        // bombarded, and never by an engine whose order the rules would turn into a bombard.
        let mut stack = None;
        let launcher = if !fought && !engines {
            Some(grp)
        } else {
            let orders = |o: UnitId| !city_there.is_some_and(|c| g.cities.contains(c) && crate::campaign::attack_would_bombard(g, o, c));
            pool.iter().copied().filter(|&o| orders(o)).max_by_key(|&o| (g.units[o].group == Some(grp), g.units[o].combat_limit, attack_power(g, o), std::cmp::Reverse(o))).and_then(|o| {
                if let Some(og) = g.units[o].group.filter(|&og| g.groups[og].units.len() > 1) {
                    // (It rejoins its stack after the first battle, as in the strike: the later ones
                    // are the same squad's.)
                    stack = (!fought).then_some((o, og));
                    g.unit_join_group(o, None, true);
                }
                g.units[o].group
            })
        };
        let Some(lg) = launcher else { break };
        last = Some(lg);
        if g.telemetry.on() {
            if let Some(b) = g.group_ai_get_best_group_attacker(lg, q, false, false, false).0 {
                let odds = g.plot_get_best_defender(q, None, Some(p), Some(b), false, false, false).map_or(1000, |d| g.get_combat_odds(b, d));
                crate::predict::attack(g, p, b, q, odds, "field");
                crate::predict::attack2(g, Some(&v.forecasts), p, b, q, "field");
            }
        }
        g.groups[lg].ai_group_attack = false;
        let battles = g.battle_report_next;
        // (A later battle of an assault on a city needs no moves: `units::attack_move`.)
        crate::units::attack_move(g, lg, q);
        acted = true;
        fought |= g.battle_report_next != battles;
        if alive(g, lg) {
            g.groups[lg].ai_group_attack = false;
        }
        if let Some((o, og)) = stack.filter(|&(_, og)| alive(g, og) && g.group_plot(og) == Some(from)) {
            if g.units.contains(o) && !g.unit_is_dead(o) && g.unit_plot(o) == from && g.units[o].group != Some(og) {
                g.unit_join_group(o, Some(og), false);
                g.player_army_sync(p);
            }
        }
        if !alive(g, grp) {
            break;
        }
        // Nothing happened (no attack possible): stop. (An assault's units may be the same pool
        // after a battle: they press on, decided on the next forecast.)
        if g.battle_report_next == battles && g.engage_attackers(p, from, q, ffh_core::engagement::WarTest::AtWar) == pool {
            break;
        }
    }
    if alive(g, grp) {
        g.groups[grp].ai_group_attack = false;
    }
    // The defenders are gone: the stack moves in, else the unit that ordered the last battle alone.
    for o in std::iter::once(grp).chain(last.filter(|&l| l != grp)) {
        if !alive(g, o) {
            continue;
        }
        let Some(head) = g.group_get_head_unit(o) else { continue };
        if g.unit_plot(head) == q {
            break;
        }
        if !g.plot_is_visible_enemy_unit_for_unit(q, head) && g.unit_moves_left(head) > 0 && g.group_can_move_into(o, q, false) {
            move_to(g, o, q, 0);
            break;
        }
    }
    acted
}

/// Before the assault of `grp` on the enemy city on `q`, its siege engines bombard, when the rules would
/// turn the whole group's attack order into a bombard (`Game::group_attack_force`: they end the head's
/// turn with it, and a hero at the head lost its attack so). True when they would.
fn bombard_first(g: &mut Game, grp: GroupId, q: PlotIdx) -> bool {
    let Some(c) = g.map.plots[q].plot_city.filter(|_| alive(g, grp)) else { return false };
    let Some(team) = g.groups.get(grp).map(|x| g.players[x.owner].team) else { return false };
    if !g.at_war(team, g.players[g.cities[c].owner].team) || !(1..8).contains(&g.group_get_bombard_turns(grp, c)) {
        return false;
    }
    for u in g.groups[grp].units.clone() {
        if g.units.contains(u) && g.unit_can_bombard(u, g.unit_plot(u)) {
            g.unit_bombard(u);
        }
    }
    true
}

/// Attack plot `q` with the group until it falls or the odds turn bad. True if we fought.
pub fn assault(g: &mut Game, v: &View, grp: GroupId, q: PlotIdx) -> bool {
    if forecast_on(g, v.p) {
        return assault_forecast(g, v, grp, q, false);
    }
    let mut fought = false;
    let city = g.map.plots[q].plot_city.is_some();
    // Casters of ours around the target cast first when the assault goes ahead (magic.rs).
    let sim = field_sim(g, grp, q);
    let goes = sim.is_some_and(|s| field_go(&s, city, false, false, false));
    if let Some(s) = sim.filter(|_| g.telemetry.on()) {
        crate::predict::field(g, v.p, q, &s, city, goes, "assault");
        if let Some(h) = g.group_get_head_unit(grp) {
            crate::predict::field2(g, Some(&v.forecasts), v.p, g.unit_plot(h), q, city, goes, "assault");
        }
    }
    if goes {
        let atts = attackers(g, grp);
        crate::magic::before_attack(g, v, q, &atts);
    }
    for _ in 0..12 {
        if !alive(g, grp) {
            break;
        }
        let Some(head) = g.group_get_head_unit(grp) else { break };
        if !g.plot_is_visible_enemy_unit_for_unit(q, head) {
            break;
        }
        let Some(a) = assess(g, grp, q) else { break };
        let (n_def, n_att) = (a.n_def, a.n_att);
        crate::trace!(g, v.p, "  assault {:?} on {:?}: {:?}", grp, g.map.xy(q), a);
        if n_def == 0 {
            break;
        }
        let s = field_sim(g, grp, q);
        crate::trace!(g, v.p, "  assault {:?} on {:?} simulated: {:?} go {}", grp, g.map.xy(q), s, s.is_some_and(|s| field_go(&s, city, false, fought, false)));
        if !s.is_some_and(|s| field_go(&s, city, false, fought, false)) {
            break;
        }
        // The attacker the rules would send is a hero or a veteran below its odds: the stack stops
        // here.
        if let Some((b, odds, bar)) = precious_holds(g, grp, q) {
            crate::trace!(g, v.p, "stack {:?} holds: its next attacker {} has odds {} (wants {})", grp, g.d.units[g.units[b].unit_type].base.type_, odds, bar);
            g.tel_decision(v.p, "military", "precious_held", "assault", 1, String::new);
            break;
        }
        if g.telemetry.on() {
            if let (Some(b), Some(s)) = (g.group_ai_get_best_group_attacker(grp, q, false, false, false).0, s) {
                crate::predict::attack(g, v.p, b, q, s.first, "field");
                crate::predict::attack2(g, Some(&v.forecasts), v.p, b, q, "field");
            }
        }
        g.groups[grp].ai_group_attack = false;
        let before = g.groups[grp].units.len();
        let battles = g.battle_report_next;
        crate::units::attack_move(g, grp, q);
        fought = true;
        if !alive(g, grp) {
            break;
        }
        // Nothing happened (no attack possible): stop.
        if g.battle_report_next == battles || g.groups[grp].units.len() == before && attackers(g, grp).len() as i32 == n_att && !g.groups[grp].units.iter().any(|&u| g.unit_assault_left(u, q)) {
            break;
        }
    }
    if alive(g, grp) {
        g.groups[grp].ai_group_attack = false;
        // The defenders are gone: move in (capture a city, destroy a lair, take workers).
        if let Some(head) = g.group_get_head_unit(grp) {
            if g.unit_plot(head) != q && !g.plot_is_visible_enemy_unit_for_unit(q, head) && g.unit_moves_left(head) > 0 && g.group_can_move_into(grp, q, false) {
                move_to(g, grp, q, 0);
            }
        }
    }
    fought
}

/// Whether the group `o` may join another stack where it stands ([`merge_here`]): led by an army
/// unit, all of it soldiers, heroes and casters that march with them (not a settler and its
/// escort), and not healing (the wounded split off to rest, [`heal`]: taken in, they were split off
/// again) nor mustering (its army would be gone and its picks with it; when it plays it takes the
/// others in).
fn may_be_taken_in(g: &Game, o: GroupId) -> bool {
    alive(g, o)
        && g.groups[o].activity_type != ActivityType::ACTIVITY_HEAL
        && !crate::doom_sites::is_squad(g, o)
        && g.group_get_head_unit(o).is_some_and(|h| is_army_unit(g, h))
        && g.groups[o].units.iter().all(|&u| is_army_unit(g, u) || g.unit_is_hero(u) || crate::magic::arcane(g, u))
        && !group_army(g, o).is_some_and(|a| !g.armies[a].muster_picks.is_empty())
}

/// The army of group `o` (its head's), if any.
fn group_army(g: &Game, o: GroupId) -> Option<ArmyId> {
    g.group_get_head_unit(o).and_then(|h| g.units[h].army).filter(|&a| g.armies.contains(a))
}

/// Merge the other stacks on this plot into `grp`, up to [`MAX_STACK`]: first those that fit whole,
/// the largest first; then, in a city of ours, the room left is filled from the smallest that is no
/// larger than `grp` (the few it leaves behind defend in the city's garrison,
/// `armies::to_garrisons`; in the field they would stand alone), but never from the main army or a
/// commissioned one (the rules would give its commission to the stack that took its units). Units only ever go from a smaller
/// stack to a larger one: a stack that has played still has its moves, so taking units out of any
/// let every stack on the tile rob the one before it, and 19 units ended as one stack of 8 and
/// eleven armies of one, which then met a city's attackers one at a time. Never a raiding party
/// (`raid_wars::parties`, while a raid war is on): taken into another army's group, the party was
/// dissolved on its way and its raid war ended quiet (docs/AI_LOG.md, "The raiding party's walk,
/// continued").
pub(crate) fn merge_here(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) {
    if g.groups[grp].units.len() >= MAX_STACK {
        return;
    }
    let mut others: Vec<GroupId> = g.map.plots[here].units.iter().filter(|&&o| g.units[o].owner == v.p).filter_map(|&o| g.units[o].group).filter(|&o| o != grp).collect();
    others.sort();
    others.dedup();
    others.retain(|&o| may_be_taken_in(g, o));
    if others.is_empty() {
        return;
    }
    let parties: Vec<GroupId> = crate::raid_wars::parties(g, v.p).into_iter().filter_map(|a| g.armies[a].group).collect();
    // Only fresh units join (a group whose members have different moves left would keep
    // the turn from ending), and none that cannot move (its moves stay full: it would keep the
    // whole stack where it is).
    others.retain(|&o| {
        !parties.contains(&o) && g.groups[o].units.iter().all(|&u| g.unit_moves_left(u) == g.unit_max_moves(u) && g.unit_get_immobile_timer(u) == 0 && g.unit_can_join_group(u, here, grp))
    });
    others.sort_by_key(|&o| (std::cmp::Reverse(g.groups[o].units.len()), o));
    let mut left: Vec<GroupId> = Vec::new();
    for o in others {
        let units = g.groups[o].units.clone();
        if g.groups[grp].units.len() + units.len() > MAX_STACK {
            left.push(o);
            continue;
        }
        for u in units {
            g.unit_join_group(u, Some(grp), true);
        }
    }
    let room = MAX_STACK - g.groups[grp].units.len().min(MAX_STACK);
    if room == 0 || !g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == v.p) {
        return;
    }
    let kept = |o: GroupId| group_army(g, o).is_some_and(|a| g.armies[a].commissioned || g.armies[a].target_size > 0);
    let from = left.into_iter().rev().find(|&o| g.groups[o].units.len() <= g.groups[grp].units.len() && !kept(o));
    if let Some(o) = from {
        // (Not its head: a head leaving its group marks the group for separation, and it would take
        // no more units.)
        let head = g.group_get_head_unit(o);
        let take: Vec<UnitId> = g.groups[o].units.iter().copied().filter(|&u| Some(u) != head && is_army_unit(g, u)).take(room).collect();
        for u in take {
            g.unit_join_group(u, Some(grp), true);
        }
    }
}

/// Enemy city our army marches on: this turn's war operation (`campaign.rs`), else the
/// closest known enemy city to any of our cities.
pub fn war_target(g: &Game, v: &View) -> Option<CityId> {
    // (The plan was made earlier this turn: the city may have fallen or been razed since.)
    if let Some(c) = v.campaign.war_target().filter(|&c| g.cities.contains(c) && g.cities[c].owner != v.p) {
        return Some(c);
    }
    let preparing = crate::diplomacy::preparing_target(g, v.team);
    if v.civ_enemies.is_empty() && preparing.is_none() {
        return None;
    }
    let ours: Vec<(i32, i32, Option<AreaId>)> = g.players[v.p].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y, g.map.plots[g.city_plot(c)].area)).collect();
    let mut best: Option<(CityId, i32)> = None;
    for pl in g.players.iter() {
        if !pl.alive || !(v.civ_enemies.contains(&pl.team) || v.civ_enemies.is_empty() && preparing == Some(pl.team)) {
            continue;
        }
        // (No city of a raid war's enemy is marched on.)
        if g.team_in_raid_war(v.team, pl.team) {
            continue;
        }
        for &c in &pl.cities {
            let cp = g.city_plot(c);
            if !g.map.plots[cp].revealed[v.team] {
                continue;
            }
            let (cx, cy) = (g.cities[c].x, g.cities[c].y);
            let area = g.map.plots[cp].area;
            let Some(dist) = ours.iter().filter(|o| o.2 == area).map(|&(x, y, _)| g.plot_distance(x, y, cx, cy)).min() else { continue };
            if best.map_or(true, |(bc, bd)| dist < bd || (dist == bd && c < bc)) {
                best = Some((c, dist));
            }
        }
    }
    best.map(|(c, _)| c)
}

/// Stack strength in rough power units (sum of attack power of its fighters).
fn stack_power(g: &Game, grp: GroupId) -> i32 {
    g.groups[grp].units.iter().map(|&u| attack_power(g, u)).sum()
}

/// Diagnostic (`FFH_AI_EXPOSURE=1`): report army stacks of `p` left on a plot that a *much
/// stronger* visible enemy unit can reach next turn -- the single strongest enemy attacker in
/// reach out-powers our best defender by half again (`maxatt > 1.5x bestdef`), the "obviously
/// about to be killed" case. `natt` is how many enemy attackers reach the plot and `wipe` whether
/// there are enough to kill every unit in the stack. Skips a garrison in one of our cities and a
/// stack next to its target about to strike this turn; `ctx=op` marks a stack marching/striking in
/// an operation, `ctx=loose` one not in any. Compares single units (not summed power, which
/// over-counts many weak attackers a strong defender beats one at a time). Pure read, printed only
/// when the env var is set, so it has no cost or effect otherwise. Called once per player's turn.
pub fn report_exposure(g: &Game, v: &View, p: PlayerId) {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("FFH_AI_EXPOSURE").is_ok()) {
        return;
    }
    let mut seen = std::collections::BTreeSet::new();
    for &u in &g.players[p].units {
        if !g.units.contains(u) {
            continue;
        }
        let Some(grp) = g.units[u].group else { continue };
        if !seen.insert(grp) || !g.groups[grp].units.iter().any(|&o| is_army_unit(g, o)) {
            continue;
        }
        let head = g.group_get_head_unit(grp).unwrap_or(u);
        let here = g.unit_plot(head);
        if g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) || crate::campaign::striking(g, v, grp) {
            continue;
        }
        let (hx, hy) = g.map.xy(here);
        let best_def = g.groups[grp].units.iter().map(|&o| defense_power(g, o)).max().unwrap_or(0).max(1);
        // Strongest single visible enemy attacker that can reach this plot next turn, and how many.
        let mut max_att = 0;
        let mut n_att = 0;
        for pl in g.players.iter() {
            if !pl.alive || !v.enemies.contains(&pl.team) {
                continue;
            }
            for &e in &pl.units {
                if !g.units.contains(e) {
                    continue;
                }
                let eu = &g.units[e];
                let att = attack_power(g, e);
                if att == 0 {
                    continue;
                }
                let Some(ep) = g.map.plot_xy(eu.x, eu.y) else { continue };
                if !g.plot_is_visible(ep, v.team) {
                    continue;
                }
                let range = (g.d.units[eu.unit_type].moves.max(1) + 1).min(4);
                if g.plot_distance(eu.x, eu.y, hx, hy) <= range {
                    max_att = max_att.max(att);
                    n_att += 1;
                }
            }
        }
        if max_att * 2 > best_def * 3 {
            let ctx = if crate::campaign::on_the_move(v, grp) { "op" } else { "loose" };
            eprintln!(
                "[EXPOSED t{} p{} grp{}] bestdef={} maxatt={} ratio={} natt={} units={} wipe={} ctx={}",
                g.game_turn(), p.0, grp.0, best_def, max_att, max_att * 100 / best_def, n_att, g.groups[grp].units.len(), n_att >= g.groups[grp].units.len(), ctx
            );
        }
    }
}

/// What a field group's turn goes to: the links of [`army`]'s chain, each a job with its own
/// executor (docs/AI_ARCHITECTURE.md, Phase 3a). Today each group walks the chain alone and its
/// turn goes to the first link whose executor spends it; Phase 3b's allocator (section 6.2) is to
/// collect section 6.1's jobs across groups and fill them instead. A link that is one of section
/// 6.1's job kinds has its name there; each other link says why it is not one.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JobKind {
    /// Follow through the group attack the rules queued (`ai_group_attack`; [`queued_attack`]).
    /// Not in 6.1: it ends an attack the group began this turn, before any placement.
    QueuedAttack,
    /// 6.1's `GarrisonFill`: the first garrison of an undefended city of ours the group stands in
    /// ([`garrison_fill`]).
    GarrisonFill,
    /// The army units on the plot merge into the group
    /// ([`merge`]); the turn ends here only when the group is gone. Not in 6.1: it shapes the group
    /// before any job (3b collects the groups after it).
    Merge,
    /// Stranded overseas with nothing to fight there: home (`stranded::go_home`). Not in 6.1: it
    /// brings the group to where the jobs are; it should stay a step before collection in 3b.
    Stranded,
    /// 6.1's `Amphibious`, at two links: a stack landed next to the invasion's target decides on
    /// the city first ([`landed`]); later a committed stack boards in port, or takes the overseas
    /// city once landed (`naval::amphibious`).
    Amphibious,
    /// 6.1's `Raid`: a raid war's raiding party raids, or walks home (`raid_wars::party_turn`).
    Raid,
    /// An enemy city at war that the group walks into empty this turn, or next to it and taken
    /// ([`capture`]). Not in 6.1: judged from where the group stands this turn, not filled to a
    /// bar. It could join 6.1 as an opportunity-class job (the city is a rule fact).
    Capture,
    /// The best enemy plot next to the group worth attacking now ([`attack_adjacent`]). Not in
    /// 6.1: a fight the group finds beside it, decided from its own plot; a per-group reflex.
    AttackAdjacent,
    /// Heal ([`heal`]). Not in 6.1: the group's own state, not a place; in 3b a group that heals
    /// is not offered to the jobs.
    Heal,
    /// 6.1's `DefendCity`: a city of ours in peril within 5 turns ([`defend_city`]).
    DefendCity,
    /// 6.1's `Escort`: a settler waiting for its escort ([`escort`]).
    Escort,
    /// 6.1's `Besiege`: the operation's orders (`campaign::act`), at two links: at war (or a
    /// barbarian operation's gathered force, or a stack next to its town) before the waypoints
    /// and the hunt, and after the hunt for a barbarian operation's stack still gathering.
    Besiege,
    /// A stack past what its operation has a use for raids another enemy city near
    /// (`raids::surplus_raid`). Not in 6.1: as `KeepRaid`.
    SurplusRaid,
    /// The master's Defend or Support waypoint ([`vassal_waypoint`]). Not in 6.1: section 6.5 has
    /// vassals read the jobs instead (a Defend waypoint as `DefendCity`); following the master's
    /// army (Support) has no kind there.
    VassalWaypoint,
    /// 6.1's `MusterHold`: a commissioned army holds its muster, or walks to a city to muster
    /// there ([`muster_hold`]).
    MusterHold,
    /// A raiding army keeps its Raid order (`raids::keep`). Not in 6.1: the Raid order of
    /// docs/RAIDS.md (an army on an enemy city's countryside) is not a raid war's party. A held
    /// order is a commitment like `MusterHold`; it should become a kind with 3b's continuity
    /// (section 6.2, step 3).
    KeepRaid,
    /// The site of an Armageddon event: cleansed, defiled, or cleared of what holds it, at two links
    /// (`doom_sites::act`: the final event before the operations, the others after them). Not in
    /// 6.1: the events came after it; a place with a deadline, as its `ClearLair` could take in.
    DoomSite,
    /// A wild gate of the Sheaim: its creatures gather and strike (`wild_gates::act`), a rival's stack
    /// closes it (`wild_gates::close`). Not in 6.1: the gates came after it.
    WildGate,
    /// 6.1's `Intercept`: the hunt ([`hunt`]), the best target in reach the group can take: a
    /// hostile stack, a lair or a barbarian or empty enemy city (its lairs are 6.1's `ClearLair`,
    /// which 3b separates).
    Intercept,
    /// A stack no operation needs walks to raid, or to pillage a Trading Post, near by (`plunder::near`). Not in 6.1: a
    /// leader trait's use of spare stacks, for section 8's extension points.
    NearRaid,
    /// 6.1's `RelieveSiege` beyond the allocator's reach, for a stack with nothing nearer to do: a
    /// besieged city of ours up to 12 turns away (`reserves::relieve_far`).
    RelieveFar,
    /// A stack without a way by land to the war's target crosses in boats to a city of ours that has
    /// one (`reserves::reinforce`). Not in 6.1: it brings the stack to where the operation is.
    Reinforce,
    /// At war with no known enemy city, one stack goes to the edge of the enemy's known land
    /// (`reserves::look`). Not in 6.1: it finds the city a `Besiege` job needs.
    Look,
    /// Join a bigger stack within 3 turns ([`gather`]). Not in 6.1: concentration of spare
    /// groups, which 6.2's assignment does by filling jobs.
    Gather,
    /// At war, a stack with nothing else to do walks to the main army ([`to_main_army`]). Not in
    /// 6.1: as `Gather`.
    JoinMainArmy,
    /// At war, a stack nothing above took walks to an enemy city's countryside and raids it
    /// (`raids::spare_raid`). Not in 6.1: as `KeepRaid`.
    SpareRaid,
    /// Nothing above took the stack: on an enemy city's countryside it takes the Raid order
    /// (`raids::at_hold`; [`raid_at_hold`]). Not in 6.1: as `KeepRaid`.
    RaidAtHold,
    /// Hold in our city it stands in, else walk to the nearest ([`idle`]). Not in 6.1: what a
    /// group no job takes does.
    Idle,
}

/// One decision for an army stack led by `u`: barbarians play their own (`units::barbarian`);
/// a civilization's stack walks the chain of jobs ([`JobKind`]) in this order and its turn goes to
/// the first whose executor spends it. A pure restructuring of the chain of early returns it was
/// (Phase 3a): every condition, side effect and their order as before.
pub fn army(g: &mut Game, v: &mut View, mut grp: GroupId, mut u: UnitId) {
    let here = g.unit_plot(u);
    if v.barbarian {
        crate::units::barbarian(g, v, grp, u);
        return;
    }
    let job = 'chain: {
        if queued_attack(g, v, grp) {
            break 'chain JobKind::QueuedAttack;
        }
        if garrison_fill(g, v, u, here) {
            break 'chain JobKind::GarrisonFill;
        }
        if merge(g, v, grp, here) {
            break 'chain JobKind::Merge;
        }
        if crate::stranded::go_home(g, v, grp, u) {
            break 'chain JobKind::Stranded;
        }
        // Heal before anything but a sure kill: a hurt stack attacks next to it at the hurt bar.
        let hurt = badly_hurt(g, grp);
        if landed(g, v, grp, u) {
            break 'chain JobKind::Amphibious;
        }
        // The turn's operations (campaign.rs, made once per `play_turn` call), which the links
        // from here on read.
        crate::campaign::plan(g, v);
        // (The raid party plays before the adjacent targets and the hunt, which pulled it back
        // to fight near home.)
        if crate::raid_wars::party_turn(g, v, grp, u) {
            break 'chain JobKind::Raid;
        }
        if capture(g, v, grp, u) {
            break 'chain JobKind::Capture;
        }
        if attack_adjacent(g, v, grp, here, hurt) {
            break 'chain JobKind::AttackAdjacent;
        }
        match heal(g, v, grp, u) {
            Healed::Done => break 'chain JobKind::Heal,
            Healed::Continue(ng, nu) => (grp, u) = (ng, nu),
        }
        // The allocator's defence (military_alloc.rs): its groups go where its plan sends them;
        // the peril rule sends the other stacks.
        if crate::military_alloc::defend(g, v, grp, here) || defend_city(g, v, grp, u, here) {
            break 'chain JobKind::DefendCity;
        }
        if escort(g, v, grp, u, here) {
            break 'chain JobKind::Escort;
        }
        // The final Armageddon event decides the game: before the war's operation.
        if crate::doom_sites::act(g, v, grp, u, false) {
            break 'chain JobKind::DoomSite;
        }
        if crate::naval::amphibious(g, v, grp, u) {
            break 'chain JobKind::Amphibious;
        }
        // The creatures of a wild gate gather there and strike from it.
        if crate::wild_gates::act(g, v, grp, u) {
            break 'chain JobKind::WildGate;
        }
        // (The stacks an operation has no use for raid on its way.)
        if crate::raids::surplus_raid(g, v, grp, u) {
            break 'chain JobKind::SurplusRaid;
        }
        // War (or its preparation): the operation against the chosen enemy city; stacks close to
        // a barbarian target act on its operation before hunting.
        if crate::campaign::act(g, v, grp, u, true) {
            break 'chain JobKind::Besiege;
        }
        if vassal_waypoint(g, v, grp, here) {
            break 'chain JobKind::VassalWaypoint;
        }
        if muster_hold(g, v, grp, here) {
            break 'chain JobKind::MusterHold;
        }
        // A raiding stack the links above left where it is keeps its Raid order while the guard
        // would stay in (docs/RAIDS.md, section 9): the hunt, the Raiders' walk, gathering and
        // the walk home do not pull it away.
        if crate::raids::keep(g, v, grp, u) {
            break 'chain JobKind::KeepRaid;
        }
        // The other Armageddon events, for a stack no operation has.
        if v.campaign.op_of(grp).is_none() && crate::doom_sites::act(g, v, grp, u, true) {
            break 'chain JobKind::DoomSite;
        }
        if v.campaign.op_of(grp).is_none() && crate::wild_gates::close(g, v, grp, u) {
            break 'chain JobKind::WildGate;
        }
        if hunt(g, v, grp, u) {
            break 'chain JobKind::Intercept;
        }
        if crate::plunder::near(g, v, grp, u) {
            break 'chain JobKind::NearRaid;
        }
        // A barbarian operation's stack still gathering, with nothing left to hunt.
        if crate::campaign::act(g, v, grp, u, false) {
            break 'chain JobKind::Besiege;
        }
        if crate::reserves::relieve_far(g, v, grp, here) {
            break 'chain JobKind::RelieveFar;
        }
        if crate::reserves::reinforce(g, v, grp, here) {
            break 'chain JobKind::Reinforce;
        }
        if crate::reserves::look(g, v, grp, here) {
            break 'chain JobKind::Look;
        }
        if gather(g, v, grp, u, here) {
            break 'chain JobKind::Gather;
        }
        if to_main_army(g, v, grp, here) {
            break 'chain JobKind::JoinMainArmy;
        }
        if crate::raids::spare_raid(g, v, grp, u) {
            break 'chain JobKind::SpareRaid;
        }
        if raid_at_hold(g, v, grp, u, here) {
            break 'chain JobKind::RaidAtHold;
        }
        idle(g, grp, here);
        JobKind::Idle
    };
    crate::trace!(g, v.p, "stack {:?} (from {:?}): turn spent on {:?}", grp, g.map.xy(here), job);
    // (Telemetry: the army-turns by the job they went to, at war with a civilization or not;
    // docs/AI_ARCHITECTURE.md, 6.6.)
    if g.telemetry.on() {
        let n = if alive(g, grp) { g.groups[grp].units.len() as i64 } else { 0 };
        g.tel_decision(v.p, "army_job", &format!("{job:?}"), if v.at_war() { "war" } else { "peace" }, n, String::new);
    }
}

/// [`JobKind::QueuedAttack`]: a group attack the rules queued (AI follow-through), when it fights.
fn queued_attack(g: &mut Game, v: &View, grp: GroupId) -> bool {
    if !g.groups[grp].ai_group_attack {
        return false;
    }
    let (x, y) = (g.groups[grp].ai_group_attack_x, g.groups[grp].ai_group_attack_y);
    g.groups[grp].ai_group_attack = false;
    let Some(q) = g.map.plot_xy(x, y) else { return false };
    if !assault(g, v, grp, q) {
        return false;
    }
    finish(g, grp);
    true
}

/// [`JobKind::GarrisonFill`]: an undefended city of ours (no soldier and no guard at half its HP or
/// more, [`crate::production::guard_counts`]: typically one just conquered, its squad weak) takes
/// a unit of the stack as its first garrison: its weakest soldier, never a hero (who would leave the
/// army for good), and no siege engine nor summon of a few turns beside one. A hero with no soldier holds
/// the city this turn and stays one.
fn garrison_fill(g: &mut Game, v: &mut View, u: UnitId, here: PlotIdx) -> bool {
    let p = v.p;
    let Some(c) = g.map.plots[here].plot_city.filter(|&c| g.cities[c].owner == p) else { return false };
    if garrison(g, p, here).0 != 0 || v.garrison.get(&c).copied().unwrap_or(0) != 0 {
        return false;
    }
    *v.garrison.entry(c).or_insert(0) += 1;
    let Some(grp) = g.units[u].group else { return false };
    let info = |o: UnitId| &g.d.units[g.units[o].unit_type];
    let hero = |o: UnitId| g.units[o].ai_type == Some(UnitAIType::UNITAI_HERO) || g.unit_is_hero(o) || crate::production::is_hero(g.d, info(o));
    let units = &g.groups[grp].units;
    let soldier = units.iter().copied().filter(|&o| is_army_unit(g, o) && g.units[o].duration == 0 && !hero(o) && !crate::production::siege_engine(info(o))).min_by_key(|&o| (defense_power(g, o), o));
    if soldier.is_none() && units.iter().any(|&o| hero(o)) {
        hold(g, grp);
        return true;
    }
    let u = soldier.unwrap_or(u);
    g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_CITY_DEFENSE);
    if let Some(ng) = g.units[u].group {
        hold(g, ng);
    }
    true
}

/// [`JobKind::Merge`]: the other stacks on the plot that fit join the group ([`merge_here`]), which then
/// pillages the Trading Post it stands on (`plunder::pillage_here`). True only when the group is gone.
fn merge(g: &mut Game, v: &mut View, grp: GroupId, here: PlotIdx) -> bool {
    merge_here(g, v, grp, here);
    crate::plunder::pillage_here(g, v, grp);
    !alive(g, grp)
}

/// Whether a unit of the stack is over 35% damage: it attacks only at the hurt bar ([`attack_adjacent`],
/// [`hunt`], [`go_for`]).
fn badly_hurt(g: &Game, grp: GroupId) -> bool {
    let max_hp = g.d.defines.max_hit_points.max(1);
    g.groups[grp].units.iter().any(|&o| g.units[o].damage * 100 / max_hp > 35)
}

/// [`JobKind::Amphibious`], its first link: a stack landed next to the invasion's target city
/// (switch `INVASION`) takes the city or holds for it, and does not turn on the field units around
/// it (naval.rs).
fn landed(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    crate::naval::landed_beside(g, v, u) && crate::naval::amphibious(g, v, grp, u)
}

/// [`JobKind::Capture`]: an enemy city next to us that is empty, or that this stack clearly takes:
/// take it, plan or not (C++ `AI_stackAttackCity(1, 160)`; [`opportune`]).
fn capture(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    if !opportune(g, v, grp, u) {
        return false;
    }
    finish(g, grp);
    true
}

/// [`JobKind::AttackAdjacent`]: the best adjacent target worth it ([`best_adjacent`]; the
/// operation's target city is left to its strike). With none, true only when the group is gone.
fn attack_adjacent(g: &mut Game, v: &mut View, grp: GroupId, here: PlotIdx, hurt: bool) -> bool {
    let op_target = v.campaign.ops.first().map(|o| o.plot);
    if let Some(q) = best_adjacent(g, v, grp, here, hurt, op_target) {
        crate::caravans::note_attack(g, v.p, q);
        assault(g, v, grp, q);
        finish(g, grp);
        return true;
    }
    !alive(g, grp)
}

/// [`JobKind::DefendCity`]: a city of ours in peril within a few turns: defend it, a besieged one
/// first (a stack on its way to a siege, campaign.rs, only a besieged one). The groups the
/// military allocator sends have gone to their city one link earlier (`military_alloc::defend`).
fn defend_city(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, here: PlotIdx) -> bool {
    let p = v.p;
    let besieged = |q: PlotIdx| g.map.plots[q].plot_city.is_some_and(|c| g.city_siege_counts(c));
    let committed = crate::campaign::on_the_move(v, grp);
    if !v.peril.iter().any(|&(q, _)| !committed || besieged(q)) {
        return false;
    }
    let reach = v.flood.run(g, u, 5, false);
    let mut cities: Vec<crate::reach::Reached> = v.peril.iter().filter(|&&(q, _)| !committed || besieged(q)).filter_map(|&(q, _)| reach.iter().find(|r| r.plot == q).copied()).collect();
    cities.sort_by_key(|r| (!besieged(r.plot), r.turns, r.plot));
    let Some(r) = cities.into_iter().find(|r| has_way(g, grp, r.plot)) else {
        return false;
    };
    crate::trace!(g, p, "stack {:?} defends city at {:?}", grp, g.map.xy(r.plot));
    // (Telemetry: the city defended and the stack's units, for the peril gate at its firings.)
    g.tel_decision(p, "military", "defend_city", if r.plot == here { "hold" } else { "move" }, g.groups[grp].units.len() as i64, || {
        let (x, y) = g.map.xy(r.plot);
        format!("{{\"x\":{x},\"y\":{y},\"turns\":{}}}", r.turns)
    });
    if r.plot == here {
        hold(g, grp);
    } else {
        walk(g, grp, r.plot);
    }
    true
}

/// [`JobKind::Escort`]: a single unit goes to a settler waiting for an escort within 6 turns.
fn escort(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, here: PlotIdx) -> bool {
    if v.escort_requests.is_empty() || g.groups[grp].units.len() != 1 {
        return false;
    }
    let reach = v.flood.run(g, u, 6, false);
    let mut asked: Vec<(usize, crate::reach::Reached)> = v.escort_requests.iter().enumerate().filter_map(|(i, &q)| reach.iter().find(|r| r.plot == q).map(|r| (i, *r))).collect();
    asked.sort_by_key(|(_, r)| (r.turns, r.plot));
    let Some((i, r)) = asked.into_iter().find(|(_, r)| has_way(g, grp, r.plot)) else {
        return false;
    };
    v.escort_requests.remove(i);
    if r.plot != here {
        walk(g, grp, r.plot);
    } else {
        finish(g, grp);
    }
    true
}

/// [`JobKind::VassalWaypoint`]: the Defend or Support waypoint the master set (docs/VASSALS.md,
/// section 6), on the stack's landmass and with a way to it (else the stack has its other work).
fn vassal_waypoint(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    if !g.team_is_a_vassal(v.team) {
        return false;
    }
    let wp_plot = match g.teams[v.team].vassal_waypoint {
        ffh_core::vassals::VassalWaypoint::Defend(c) if g.cities.contains(c) => Some(g.city_plot(c)),
        ffh_core::vassals::VassalWaypoint::Support(a) if g.teams[v.team].vassal_war_offense && g.armies.contains(a) => g.army_plot(a),
        _ => None,
    };
    let Some(target_plot) = wp_plot else { return false };
    if g.map.plots[target_plot].area != g.map.plots[here].area {
        return false;
    }
    if target_plot == here {
        hold(g, grp);
    } else if has_way(g, grp, target_plot) {
        walk(g, grp, target_plot);
    } else {
        return false;
    }
    true
}

/// [`JobKind::MusterHold`]: a commissioned army the war's operations leave stays while its muster
/// from the pool lasts, or as the main army short of its size walks to a city to muster there
/// (armies.rs, docs/MUSTER.md section 9).
fn muster_hold(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    let p = v.p;
    match crate::armies::commissioned_move(g, v, grp) {
        Some(crate::armies::CommissionedMove::Hold) => {
            crate::trace!(g, p, "stack {:?} holds its muster at {:?}", grp, g.map.xy(here));
            hold(g, grp);
            true
        }
        Some(crate::armies::CommissionedMove::WalkTo(q)) => {
            crate::trace!(g, p, "stack {:?} walks to {:?} to muster", grp, g.map.xy(q));
            g.tel_decision(p, "muster", "walk", "pool", 0, String::new);
            walk(g, grp, q);
            true
        }
        None => false,
    }
}

/// [`JobKind::Gather`]: join the nearest bigger stack within a few turns. (Posting lone units
/// to block barbarian spawns near our cities was tried and reverted: the units held in cities
/// fight for them. docs/AI_LOG.md, "Fog-busting posts".)
fn gather(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, here: PlotIdx) -> bool {
    if g.groups[grp].units.len() >= MAX_STACK {
        return false;
    }
    let p = v.p;
    let reach = v.flood.run(g, u, 3, false);
    let mut stacks: Vec<(PlotIdx, i32)> = Vec::new();
    for r in &reach {
        if r.plot == here {
            continue;
        }
        let n = g.map.plots[r.plot].units.iter().filter(|&&o| g.units[o].owner == p && is_army_unit(g, o)).count() as i32;
        if n == 0 || n as usize >= MAX_STACK {
            continue;
        }
        // Smaller stacks walk to bigger ones (ties: lower plot index gathers).
        let mine = g.groups[grp].units.len() as i32;
        if n < mine || (n == mine && r.plot.idx() > here.idx()) {
            continue;
        }
        stacks.push((r.plot, n * 10 - r.turns * 5));
    }
    // (Stable: of equal scores the first the flood reached.)
    stacks.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
    let Some((q, _)) = stacks.into_iter().find(|&(q, _)| has_way(g, grp, q) && !closed(g, p, grp, q)) else { return false };
    walk(g, grp, q);
    true
}

/// Would the raid war's closed land stop the stack's move to `q` today (`raid_wars::step`: a stack
/// beside the raiding party there, say)? It spent its turn at home on such a move, turn after turn.
fn closed(g: &Game, p: PlayerId, grp: GroupId, q: PlotIdx) -> bool {
    matches!(crate::raid_wars::step(g, p, grp, q, 0), crate::raid_wars::Step::Closed)
}

/// [`JobKind::JoinMainArmy`]: at war (or preparing one), a stack with nothing else to do joins the
/// main army (a unit trained in a home city the campaign leaves out: armies.rs). True when that
/// spends its turn; a stack still able to move, or without a way to the army, goes on to the links
/// after it.
fn to_main_army(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    let p = v.p;
    let Some(q) = crate::armies::join_main_army(g, p, grp).filter(|&q| has_way(g, grp, q)) else { return false };
    crate::trace!(g, p, "stack {:?} ({} units) at {:?} joins the main army at {:?}", grp, g.groups[grp].units.len(), g.map.xy(here), g.map.xy(q));
    walk(g, grp, q);
    !alive(g, grp) || !g.group_ready_to_move(grp, false)
}

/// [`JobKind::RaidAtHold`]: the stack is idle; on an enemy city's countryside it raids it
/// (raids.rs).
fn raid_at_hold(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, here: PlotIdx) -> bool {
    crate::trace!(g, v.p, "stack {:?} ({} units, power {}) idle at {:?}; {} targets", grp, g.groups[grp].units.len(), stack_power(g, grp), g.map.xy(here), v.targets.len());
    crate::raids::at_hold(g, v, grp, u)
}

/// [`JobKind::Idle`]: hold in the city of ours the stack stands in, else walk to the nearest
/// it has a way to, and hold where there is none. One on its way to a city of ours goes on to it: the
/// way round a mountain may pass nearer to another, from which the first is the nearest again.
fn idle(g: &mut Game, grp: GroupId, here: PlotIdx) {
    let p = g.groups[grp].owner;
    let our_city = |q: PlotIdx| g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner == p);
    let going = walking_to(g, grp).filter(|&q| !our_city(here) && our_city(q) && g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some());
    if let Some(q) = going {
        let flags = crate::units::route_flags(g, grp, q).unwrap_or(0);
        move_to(g, grp, q, flags);
        end_walk(g, grp, here, q);
    } else if walk_to_a_city(g, grp, here) {
        // (A crossing in boats keeps its order: `naval::in_boats` reads it.)
        let boats = g.groups.get(grp).and_then(|x| x.mission_queue.first()).is_some_and(|m| m.flags & MOVE_BOATS != 0);
        match g.groups.contains(grp).then(|| g.group_last_mission_plot(grp)).flatten().filter(|_| !boats) {
            Some(q) => end_walk(g, grp, here, q),
            None => finish(g, grp),
        }
    } else {
        hold(g, grp);
    }
}

/// What [`heal`] did: the stack's turn is spent, or a stack (perhaps the healthy part of it,
/// with a new head) goes on with its turn.
enum Healed {
    Done,
    Continue(GroupId, UnitId),
}

/// A unit counts as hurt from this much damage (percent): in a field stack (most of it hurt sends
/// the stack to heal) and in one of our cities (it splits off and heals there). One threshold for
/// both, so a stack leaves a city only in a state the field rule accepts: with More Naval AI's 30%
/// in cities (`AI_heal(30, 1)`), units healed to 21-30% walked out and the next turn's field rule
/// sent them back, turn after turn (a fork of seed 26006, turn 239: docs/AI.md, "Forks of the
/// healing rule").
const HURT_PCT: i32 = 20;
/// A lone unit stops to heal from this much damage (the old rule for every stack).
const ALONE_PCT: i32 = 35;

/// Healing as More Naval AI's stacks do (`CvUnitAI::AI_heal`), fitted to our small stacks: in one
/// of our cities the wounded split off and heal while the rest go on; in the field a stack
/// committed to a siege stops only when more than half of it is hurt, and only where healing is
/// better than 10% a turn (our land, a city: not enemy or neutral land, where it heals at 5-10%
/// beside defenders that heal faster), else it walks into a city of ours within two turns or onto
/// our land within one, else it carries on; a loose stack (a few units hunting raiders) heals where
/// it stands for one badly hurt unit, as before. A stack about to strike never stops. (Before: one unit over 35% damage
/// halted the whole stack wherever it stood, committed stacks next to their target included. More
/// Naval AI's rule for every stack -- stop only when most of it is hurt -- lost units and cities
/// here: our loose stacks are two to four units, and a badly hurt one is a large part of them.)
/// [`JobKind::Heal`]'s executor.
fn heal(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> Healed {
    let p = v.p;
    // A raiding stack the guard would now sally against stops raiding before it may stop to heal
    // in place (raids.rs).
    crate::raids::still_raiding(g, v, grp, u);
    // (Not a stack about to strike: the strike estimate counts its wounds, and the city's
    // defenders heal faster than we do.)
    if crate::campaign::striking(g, v, grp) {
        return Healed::Continue(grp, u);
    }
    let here = g.unit_plot(u);
    let max_hp = g.d.defines.max_hit_points.max(1);
    // A besieged city's Hunger permits no healing. Do not split wounded troops off to wait
    // for a heal that cannot happen; keep them available for a sortie or relief operation.
    if g.unit_is_siege_hungry(u) { return Healed::Continue(grp, u); }
    let pct = |g: &Game, o: UnitId| g.units[o].damage * 100 / max_hp;
    let units = g.groups[grp].units.clone();
    let safe = |g: &Game, v: &View| v.danger_at(here) * 2 < g.groups[grp].units.iter().map(|&o| defense_power(g, o)).sum::<i32>().max(1) * 3;
    let can_heal = |g: &Game, grp: GroupId| g.group_can_start_mission(grp, MissionType::MISSION_HEAL, -1, -1, None, false);
    let our_city = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
    if our_city {
        // The wounded (that can still heal this turn: they have not moved) split off and heal; not
        // those the city does not heal (Automatons without a Forge in it).
        let wounded: Vec<UnitId> = units.iter().copied().filter(|&o| pct(g, o) >= HURT_PCT && !g.unit_has_moved(o) && g.unit_heal_rate(o, here) > 0).collect();
        if wounded.is_empty() {
            return Healed::Continue(grp, u);
        }
        if wounded.len() == units.len() {
            if can_heal(g, grp) {
                crate::trace!(g, p, "stack {:?} ({} units) heals in {:?}", grp, units.len(), g.map.xy(here));
                g.tel_decision(p, "military", "heal_city", "heal", units.len() as i64, String::new);
                crate::units::push(g, grp, MissionType::MISSION_HEAL, -1, -1, 0, false);
                return Healed::Done;
            }
            return Healed::Continue(grp, u);
        }
        // Move one part into a new group without taking the head out of the old one (a head
        // leaving its group marks the group for separation, and it would take no more units).
        let head_wounded = wounded.contains(&u);
        let leave: Vec<UnitId> = if head_wounded { units.iter().copied().filter(|o| !wounded.contains(o)).collect() } else { wounded.clone() };
        let first = leave[0];
        g.unit_join_group(first, None, true);
        let Some(ng) = g.units[first].group else { return Healed::Continue(grp, u) };
        for &o in &leave[1..] {
            g.unit_join_group(o, Some(ng), true);
        }
        let (heal_grp, go_grp, go_head) = if head_wounded { (grp, ng, first) } else { (ng, grp, u) };
        // The healthy part that leaves in a new group (the head is the wounded one) stays in the
        // stack's operation, with its saved mission (docs/AI_ARCHITECTURE.md, 6.2 step 3:
        // continuity); otherwise it is in no operation until the next turn's plan.
        if go_grp == ng && alive(g, ng) {
            if let Some(i) = v.campaign.op_of(grp) {
                v.campaign.ops[i].groups.push(ng);
                let (mission, plot) = (g.groups[grp].ai_mission_ai_type, g.group_ai_get_mission_ai_plot(grp));
                g.group_ai_set_mission_ai(ng, mission, plot, None);
                g.tel_decision(p, "military", "heal_split_kept", "op", g.groups[ng].units.len() as i64, String::new);
            }
        }
        crate::trace!(g, p, "stack {:?}: {} wounded split off to heal in {:?}", grp, wounded.len(), g.map.xy(here));
        g.tel_decision(p, "military", "heal_split", "heal", wounded.len() as i64, String::new);
        if alive(g, heal_grp) && can_heal(g, heal_grp) {
            crate::units::push(g, heal_grp, MissionType::MISSION_HEAL, -1, -1, 0, false);
        }
        if alive(g, go_grp) && g.units.contains(go_head) && g.units[go_head].group == Some(go_grp) && g.group_ready_to_move(go_grp, false) {
            return Healed::Continue(go_grp, go_head);
        }
        return Healed::Done;
    }
    // In the field.
    let n = units.len();
    let badly = units.iter().any(|&o| pct(g, o) > ALONE_PCT);
    let most = units.iter().filter(|&&o| pct(g, o) >= HURT_PCT).count() * 2 > n;
    // A loose stack (a few units hunting raiders near home) heals where it stands as soon as one
    // unit is badly hurt, as before this rule: making it walk home, or wait for most of it to be
    // hurt, let raiders run and lost cities to the barbarians (+29-43% on fresh seeds).
    let marching = crate::campaign::on_the_move(v, grp);
    if !marching {
        if badly && safe(g, v) && can_heal(g, grp) {
            crate::trace!(g, p, "stack {:?} ({} units) heals at {:?}", grp, n, g.map.xy(here));
            g.tel_decision(p, "military", "heal_stack", "heal", n as i64, String::new);
            crate::units::push(g, grp, MissionType::MISSION_HEAL, -1, -1, 0, false);
            return Healed::Done;
        }
        return Healed::Continue(grp, u);
    }
    // A stack committed to a siege past gathering stops only when most of it is hurt (C++).
    if !most {
        if badly && safe(g, v) {
            crate::trace!(g, p, "stack {:?} ({} units) marches on with its wounded at {:?}", grp, n, g.map.xy(here));
            g.tel_decision(p, "military", "heal_skipped", "few_hurt", 1, String::new);
        }
        return Healed::Continue(grp, u);
    }
    if g.unit_heal_rate(u, here) > 10 && safe(g, v) && can_heal(g, grp) {
        crate::trace!(g, p, "stack {:?} ({} units) heals at {:?}", grp, n, g.map.xy(here));
        g.tel_decision(p, "military", "heal_stack", "heal", n as i64, String::new);
        crate::units::push(g, grp, MissionType::MISSION_HEAL, -1, -1, 0, false);
        return Healed::Done;
    }
    // Poor healing here: into a city of ours within two turns, else onto our land within one,
    // where most of the hurt units heal at all (not Automatons without a Forge, nor a besieged
    // city, a Blizzard, or open land in the Long Night: the stack would only walk there and back).
    let hurt: Vec<UnitId> = units.iter().copied().filter(|&o| pct(g, o) >= HURT_PCT).collect();
    let heals_there = |g: &Game, q: PlotIdx| hurt.iter().filter(|&&o| g.unit_heal_rate(o, q) > 0).count() * 2 > hurt.len();
    let ours = |g: &Game, q: PlotIdx| g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner == p);
    let reach = v.flood.run(g, u, 2, false);
    let mut cities: Vec<crate::reach::Reached> = reach.iter().filter(|r| ours(g, r.plot) && heals_there(g, r.plot)).copied().collect();
    cities.sort_by_key(|r| (r.turns, r.plot));
    let city = cities.into_iter().find(|r| has_way(g, grp, r.plot));
    let land = || {
        let mut plots: Vec<crate::reach::Reached> = reach.iter().filter(|r| r.turns <= 1 && g.map.plots[r.plot].owner == Some(p) && v.danger_at(r.plot) == 0 && heals_there(g, r.plot)).copied().collect();
        plots.sort_by_key(|r| (r.turns, std::cmp::Reverse(g.plot_defense_modifier(r.plot, Some(v.team), true)), r.plot));
        plots.into_iter().find(|r| has_way(g, grp, r.plot))
    };
    if let Some(r) = city.or_else(land) {
        crate::trace!(g, p, "stack {:?} ({} units) goes to heal at {:?}", grp, n, g.map.xy(r.plot));
        g.tel_decision(p, "military", "heal_retreat", "heal", n as i64, String::new);
        walk(g, grp, r.plot);
        return Healed::Done;
    }
    g.tel_decision(p, "military", "heal_skipped", "poor_healing", 1, String::new);
    Healed::Continue(grp, u)
}

/// Make sure the group's turn ends.
fn finish(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
}

/// The saved mission of a stack on a walk of several turns, with where it goes ([`walk`]): no other AI
/// order uses it.
const WALK_TAG: MissionAIType = MissionAIType::MISSIONAI_ATTACK_SPY;

/// The stack moves towards `q`, one turn of it, and its turn ends: the rest of the path is dropped, so it
/// decides again next turn, as the campaign's marches do (`campaign::march`: a group on a move of many
/// turns is asked nothing until it ends, whatever comes beside it, and the plot was chosen for an enemy
/// that has moved since).
fn walk(g: &mut Game, grp: GroupId, q: PlotIdx) {
    let Some(from) = g.group_plot(grp) else { return };
    move_to(g, grp, q, 0);
    end_walk(g, grp, from, q);
}

/// Ends the turn of a stack that set out from `from` to `q`, where it goes saved last (an order clears
/// it).
fn end_walk(g: &mut Game, grp: GroupId, from: PlotIdx, q: PlotIdx) {
    if !alive(g, grp) {
        return;
    }
    if !g.groups[grp].mission_queue.is_empty() && !g.group_can_all_move(grp) {
        g.group_clear_mission_queue(grp);
    }
    finish(g, grp);
    if g.group_plot(grp).is_some_and(|at| at != from && at != q) {
        g.group_ai_set_mission_ai(grp, Some(WALK_TAG), Some(q), None);
    }
}

/// Where the stack is on its way to since its last turn ([`walk`]).
pub(crate) fn walking_to(g: &Game, grp: GroupId) -> Option<PlotIdx> {
    (g.groups[grp].ai_mission_ai_type == Some(WALK_TAG)).then(|| g.group_ai_get_mission_ai_plot(grp)).flatten()
}

/// Opportunistic captures: an enemy city at war (a civ's or the barbarians')
/// that the stack can walk into this turn because it is empty, or one next to it whose defenders
/// it takes when the simulation of the group attack says the city falls ([`field_go`]) -- even
/// when no operation targets it (the defended targets of our operations are left to their strikes). An
/// expert takes the city the enemy has left open, wherever his army stands. Before, a stack next
/// to an empty enemy city walked on: the plan named another city, and the hunt only went for
/// visible units. True if the stack acted.
fn opportune(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let team = v.team;
    let here = g.unit_plot(u);
    let (x, y) = g.map.xy(here);
    if g.unit_moves_left(u) <= 0 {
        return false;
    }
    // Enemy cities around (two plots: as far as a unit with two moves gets this turn).
    let mut cities: Vec<(i32, CityId, PlotIdx, bool)> = Vec::new();
    for dx in -2..=2 {
        for dy in -2..=2 {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            let Some(c) = g.map.plots[q].plot_city else { continue };
            let owner_team = g.players[g.cities[c].owner].team;
            if owner_team == team || !g.team_at_full_war(team, owner_team) || !crate::view::sees_units(g, team, q) {
                continue;
            }
            let (qx, qy) = g.map.xy(q);
            cities.push((g.plot_distance(x, y, qx, qy), c, q, v.campaign.ops.iter().any(|o| o.plot == q)));
        }
    }
    if cities.is_empty() {
        return false;
    }
    cities.sort();
    let mut reach: Option<Vec<crate::reach::Reached>> = None;
    for (d, c, q, op) in cities {
        let defs = crate::combat_sim::visible_defenders(g, team, q);
        let name = g.cities[c].name.clone();
        if defs.is_empty() {
            // Walk in, if we get there this turn.
            let arrives = d == 1 && g.group_can_move_into(grp, q, false) || {
                let r = reach.get_or_insert_with(|| v.flood.run(g, u, 1, false));
                r.iter().any(|r| r.plot == q && r.turns == 0) && has_way(g, grp, q)
            };
            if !arrives {
                continue;
            }
            crate::trace!(g, p, "stack {:?} ({} units) walks into the empty city {}", grp, g.groups[grp].units.len(), name);
            g.tel_decision(p, "military", "capture_empty", "capture", 1, String::new);
            move_to(g, grp, q, 0);
            return true;
        }
        if d != 1 || op {
            continue;
        }
        // When the simulation of the group attack says the city falls (`field_go` with
        // `capture`; before round 7g, the siege estimate with a reserve and odds the assault goes
        // on with).
        let units = g.groups[grp].units.clone();
        if forecast_on(g, p) {
            // On the forecast: the battles the pool on our plot fights take the city.
            let rule = Rule::Field { city: true, capture: true, fought: false, hurt: false };
            let call = field_call(g, v, p, &pool_attack(g, p, here, q), q, rule, Some("capture"), || old_field(g, grp, q, true, true, false, false, false));
            if !call.go {
                if g.telemetry.on() {
                    if let Some(s) = field_sim(g, grp, q) {
                        crate::predict::field(g, p, q, &s, true, false, "capture");
                    }
                    crate::predict::field2(g, Some(&v.forecasts), p, here, q, true, false, "capture");
                }
                continue;
            }
            crate::trace!(g, p, "stack {:?} ({} units) takes its chance on {} ({} defenders): {:?}", grp, units.len(), name, defs.len(), call.est);
            g.tel_decision(p, "military", "capture_attack", "capture", defs.len() as i64, String::new);
            assault(g, v, grp, q);
            if !g.cities.contains(c) || g.cities[c].owner == p {
                g.tel_decision(p, "military", "capture_taken", "capture", 1, String::new);
            }
            return true;
        }
        let sim = field_sim(g, grp, q);
        let takes = sim.is_some_and(|s| field_go(&s, true, true, false, false));
        if !takes {
            if let Some(s) = sim.filter(|_| g.telemetry.on()) {
                crate::predict::field(g, p, q, &s, true, false, "capture");
                crate::predict::field2(g, Some(&v.forecasts), p, g.unit_plot(u), q, true, false, "capture");
            }
            continue;
        }
        crate::trace!(g, p, "stack {:?} ({} units) takes its chance on {} ({} defenders)", grp, units.len(), name, defs.len());
        g.tel_decision(p, "military", "capture_attack", "capture", defs.len() as i64, String::new);
        assault(g, v, grp, q);
        if !g.cities.contains(c) || g.cities[c].owner == p {
            g.tel_decision(p, "military", "capture_taken", "capture", 1, String::new);
        }
        return true;
    }
    false
}

/// Best adjacent enemy plot worth attacking now.
fn best_adjacent(g: &Game, v: &View, grp: GroupId, here: PlotIdx, hurt: bool, skip: Option<PlotIdx>) -> Option<PlotIdx> {
    let head = g.group_get_head_unit(grp)?;
    let (x, y) = g.map.xy(here);
    let mut best: Option<(PlotIdx, i64)> = None;
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
        if !g.plot_is_visible_enemy_unit_for_unit(q, head) || skip == Some(q) {
            continue;
        }
        // (A raid enemy's land is closed: the winner would advance onto it, raid_wars.rs.)
        if crate::raid_wars::off_limits(g, g.groups[grp].owner, grp, q) {
            continue;
        }
        // Do not attack into civ cities unless that is the plan (campaign.rs does).
        let city = g.map.plots[q].plot_city;
        if city.is_some_and(|c| !g.player_is_barbarian(g.cities[c].owner)) {
            continue;
        }
        if forecast_on(g, g.groups[grp].owner) {
            // On the forecast: the battles the pool on our plot fights there this turn; the best
            // target a city, else the most favourable trade.
            let p = g.groups[grp].owner;
            let rule = Rule::Field { city: city.is_some(), capture: false, fought: false, hurt };
            let attacks = pool_attack(g, p, here, q);
            if attacks.is_empty() {
                continue;
            }
            let c = field_call(g, v, p, &attacks, q, rule, Some("adjacent"), || old_field(g, grp, q, city.is_some(), false, false, hurt, true));
            if !c.go {
                if g.telemetry.on() {
                    if let Some(s) = field_sim(g, grp, q) {
                        crate::predict::field(g, p, q, &s, city.is_some(), false, "adjacent");
                    }
                    crate::predict::field2(g, Some(&v.forecasts), p, here, q, city.is_some(), false, "adjacent");
                }
                continue;
            }
            let e = c.est.unwrap_or_default();
            let score = if city.is_some() { 1_000_000 + e.p_take as i64 } else { e.enemy_lost_x100 as i64 * c.kill_pct as i64 / 100 - e.own_lost_x100 as i64 };
            if best.map_or(true, |(_, s)| score > s) {
                best = Some((q, score));
            }
            continue;
        }
        let Some(s) = field_sim(g, grp, q) else { continue };
        let (ok, score) = (field_go(&s, city.is_some(), false, false, hurt), if city.is_some() { 1_000_000 + s.best as i64 } else { s.gain });
        if !ok || precious_holds(g, grp, q).is_some() {
            if g.telemetry.on() {
                crate::predict::field(g, g.groups[grp].owner, q, &s, city.is_some(), false, "adjacent");
                crate::predict::field2(g, Some(&v.forecasts), g.groups[grp].owner, here, q, city.is_some(), false, "adjacent");
            }
            continue;
        }
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((q, score));
        }
    }
    best.map(|(q, _)| q)
}

/// [`JobKind::Intercept`]'s executor, the hunt: peacetime (and barbarian) targets, move toward the
/// best one in reach we can take.
fn hunt(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    if v.targets.is_empty() {
        return false;
    }
    let here = g.unit_plot(u);
    let power = stack_power(g, grp);
    let n_att = attackers(g, grp).len() as i32;
    if n_att == 0 {
        return false;
    }
    let hurt = badly_hurt(g, grp);
    let reach = v.flood.run(g, u, 6, true);
    let going_home = walking_to(g, grp).is_some_and(|q| g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner == v.p));
    let mut cands: Vec<(i32, usize, i32)> = Vec::new(); // (score, target index, turns)
    for (i, t) in v.targets.iter().enumerate() {
        let Some(r) = reach.iter().find(|r| r.plot == t.plot) else { continue };
        if v.target_claims.iter().any(|&(q, _)| q == t.plot) && !t.city {
            continue;
        }
        // (On its way home it has just left such a target, or passed it by: the odds read from afar can
        // be better than beside it, and it would go to and fro between the two. At home it looks again.)
        if (t.city || t.lair) && t.units > 0 && going_home {
            continue;
        }
        // The operation's target is taken by the operation.
        if t.city && v.campaign.ops.iter().any(|o| o.plot == t.plot) {
            continue;
        }
        // Rough feasibility before exact odds: their strongest defender against our stack
        // (of those the exact check fights: none we do not see, none at peace with us).
        let their: i32 = crate::combat_sim::visible_defenders(g, v.team, t.plot).into_iter().map(|e| defense_power(g, e)).max().unwrap_or(0);
        if their > 0 && their * t.units.max(1) > power * 2 {
            continue;
        }
        // (An empty city needs no army: whoever gets there takes it, if it is still empty; not
        // worth a long march.)
        if t.city && n_att < 3 && t.units > 0 || t.city && t.units == 0 && r.turns > 2 {
            continue;
        }
        let score = t.value * 10 / (r.turns + 2);
        cands.push((score, i, r.turns));
    }
    cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, i, _) in cands.iter().take(4) {
        let t = v.targets[i];
        // Exact check where it matters: the best odds against what stands there.
        if t.units > 0 && forecast_on(g, v.p) {
            // On the forecast: the stack's battles from where it will attack (here, or the
            // staging plot next to the target below).
            let (tx, ty) = g.map.xy(t.plot);
            let (x, y) = g.map.xy(here);
            let from = if g.plot_distance(x, y, tx, ty) <= 1 {
                Some(here)
            } else {
                hunt_staging(g, v, grp, u, t.plot)
            };
            let Some(from) = from else { continue };
            // (The units that can attack there, as round 7g's estimate takes them.)
            let atts: Vec<UnitId> = attackers(g, grp).into_iter().filter(|&o| g.unit_can_move_or_attack_into(o, t.plot, false)).collect();
            if atts.is_empty() {
                continue;
            }
            let attacks: crate::forecast::Attacks = if from == here { pool_attack(g, v.p, here, t.plot) } else { vec![(atts, from)] };
            let rule = Rule::Field { city: t.city, capture: false, fought: false, hurt };
            if !field_call(g, v, v.p, &attacks, t.plot, rule, Some("hunt"), || old_field(g, grp, t.plot, t.city, false, false, hurt, true)).go {
                continue;
            }
        } else if t.units > 0 {
            if !field_sim(g, grp, t.plot).is_some_and(|s| field_go(&s, t.city, false, false, hurt)) {
                continue;
            }
            if precious_holds(g, grp, t.plot).is_some() {
                continue;
            }
        }
        // Where it goes: the target (an empty one), or next to it on the best defensive ground
        // we reach first.
        let (tx, ty) = g.map.xy(t.plot);
        let (x, y) = g.map.xy(here);
        let adjacent = g.plot_distance(x, y, tx, ty) <= 1 && t.units > 0;
        let staging = if adjacent || t.units == 0 {
            None
        } else {
            hunt_staging(g, v, grp, u, t.plot)
        };
        // (Without a way there it is another stack's target.)
        if !adjacent && (if t.units == 0 { !has_way(g, grp, t.plot) } else { staging.is_none() }) {
            continue;
        }
        if !adjacent && closed(g, v.p, grp, staging.unwrap_or(t.plot)) {
            continue;
        }
        v.target_claims.push((t.plot, grp));
        crate::trace!(g, v.p, "stack {:?} ({} units) hunts {:?} (value {}, units {}, lair {}, city {})", grp, g.groups[grp].units.len(), g.map.xy(t.plot), t.value, t.units, t.lair, t.city);
        if adjacent {
            crate::caravans::note_attack(g, v.p, t.plot);
            assault(g, v, grp, t.plot);
        } else if t.units == 0 {
            if t.city {
                g.tel_decision(v.p, "military", "capture_empty_hunt", "capture", 1, String::new);
            }
            walk(g, grp, t.plot);
        } else if let Some(q) = staging {
            walk(g, grp, q);
        }
        if adjacent {
            finish(g, grp);
        }
        return true;
    }
    false
}

/// Stack `grp`, led by `u`, attacks what stands on `q` (known, at war with us) when the forecast says
/// go, or walks next to it for that within `turns` turns. True when its turn went to it.
pub(crate) fn go_for(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, q: PlotIdx, turns: i32, wear: bool) -> bool {
    let here = g.unit_plot(u);
    let ((qx, qy), (x, y)) = (g.map.xy(q), g.map.xy(here));
    let adjacent = g.plot_distance(x, y, qx, qy) <= 1;
    let from = if adjacent { Some(here) } else { staging_beside(g, v, grp, u, q, turns) };
    let Some(from) = from else { return false };
    let atts: Vec<UnitId> = attackers(g, grp).into_iter().filter(|&o| g.unit_can_move_or_attack_into(o, q, false)).collect();
    if atts.is_empty() {
        return false;
    }
    let attacks: crate::forecast::Attacks = if adjacent { pool_attack(g, v.p, here, q) } else { vec![(atts, from)] };
    let city = g.map.plots[q].plot_city.is_some();
    let hurt = badly_hurt(g, grp);
    let rule = if wear { Rule::Wear } else { Rule::Field { city, capture: false, fought: false, hurt } };
    if !field_call(g, v, v.p, &attacks, q, rule, Some("hunt"), || old_field(g, grp, q, city, false, false, hurt, true)).go {
        return false;
    }
    v.target_claims.push((q, grp));
    if adjacent {
        if wear && forecast_on(g, v.p) {
            assault_forecast(g, v, grp, q, true);
        } else {
            assault(g, v, grp, q);
        }
        finish(g, grp);
    } else {
        walk(g, grp, from);
    }
    true
}

/// The plot next to the hunted units on `target` that stack `grp` (led by `u`) goes to: of those it
/// reaches within 6 turns by a way the rules find, the soonest, then the best defensive ground.
fn hunt_staging(g: &Game, v: &mut View, grp: GroupId, u: UnitId, target: PlotIdx) -> Option<PlotIdx> {
    staging_beside(g, v, grp, u, target, 6)
}

/// [`hunt_staging`] within `turns` turns.
pub(crate) fn staging_beside(g: &Game, v: &mut View, grp: GroupId, u: UnitId, target: PlotIdx, turns: i32) -> Option<PlotIdx> {
    let (tx, ty) = g.map.xy(target);
    let mut beside = v.flood.run(g, u, turns, false);
    beside.retain(|r| {
        let (x, y) = g.map.xy(r.plot);
        g.plot_distance(x, y, tx, ty) == 1 && g.map.plots[r.plot].plot_city.map_or(true, |c| g.cities[c].owner == v.p)
    });
    beside.sort_by_key(|r| (r.turns, std::cmp::Reverse(g.plot_defense_modifier(r.plot, Some(v.team), true)), r.plot));
    beside.into_iter().map(|r| r.plot).find(|&q| has_way(g, grp, q))
}

/// Targets for field armies near our lands: enemy units outside civ cities, lairs, barbarian
/// cities.
pub fn find_targets(g: &Game, v: &View) -> Vec<Target> {
    let p = v.p;
    let pl = &g.players[p];
    let ours: Vec<(i32, i32)> = pl.cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y)).collect();
    if ours.is_empty() {
        return Vec::new();
    }
    let near = |x: i32, y: i32, r: i32| ours.iter().map(|&(cx, cy)| g.plot_distance(x, y, cx, cy)).min().unwrap_or(i32::MAX) <= r;
    let vassal_hold_home = g.team_is_a_vassal(v.team)
        && (!g.teams[v.team].vassal_war_offense || g.teams[v.team].vassal_mandate == ffh_core::vassals::VassalMandate::Economy);
    let mut out: Vec<Target> = Vec::new();
    // Enemy units (visible).
    for opl in g.players.iter() {
        if !opl.alive || !v.enemies.contains(&opl.team) {
            continue;
        }
        let enemy_civ = !g.team_is_barbarian(opl.team);
        for &e in &opl.units {
            let unit = &g.units[e];
            let Some(q) = g.map.plot_xy(unit.x, unit.y) else { continue };
            if !crate::view::sees_units(g, v.team, q) || g.unit_is_invisible(e, v.team, false) || g.plot_is_water(q) {
                continue;
            }
            if out.iter().any(|t| t.plot == q) {
                continue;
            }
            // (A raid enemy's land is closed to our stacks: raid_wars.rs.)
            if crate::raid_wars::raid_land(g, v.team, q) {
                continue;
            }
            let in_bloc = g.map.plots[q].owner.is_some_and(|ow| g.team_same_bloc(v.team, g.players[ow].team));
            if vassal_hold_home && enemy_civ && !in_bloc {
                continue;
            }
            let city = g.map.plots[q].plot_city;
            if city.is_some_and(|c| !g.player_is_barbarian(g.cities[c].owner)) {
                continue; // civ cities: war logic
            }
            let in_ours = g.map.plots[q].owner == Some(p);
            // A caravan of a route is a target wherever a stack reaches it (`hunt` reads the
            // reach), worth its plunder too (caravans.rs).
            let loot: i32 = g.map.plots[q].units.iter().filter(|&&o| g.units[o].owner == unit.owner).map(|&o| crate::caravans::plunder(g, o)).max().unwrap_or(0);
            let caravan = g.map.plots[q].units.iter().any(|&o| g.units[o].owner == unit.owner && g.unit_in_route(o));
            if !in_ours && !caravan && !near(unit.x, unit.y, if city.is_some() { 10 } else { 6 }) {
                continue;
            }
            let n = g.map.plots[q].units.iter().filter(|&&o| g.units[o].owner == unit.owner && !g.unit_is_invisible(o, v.team, false)).count() as i32;
            let lair = g.map.plots[q].improvement_type.is_some_and(|i| g.d.improvements[i].spawn_unit_type.is_some());
            let mut value = 150 + 30 * n;
            if in_ours {
                value += 250;
            }
            if lair {
                value += 250;
            }
            if city.is_some() {
                value += 700;
            }
            value += (loot * crate::caravans::PLUNDER_VALUE).min(1000);
            out.push(Target { plot: q, value, units: n, city: city.is_some(), lair });
        }
    }
    // Empty enemy cities near our lands: a stack walks in (`hunt`).
    for opl in g.players.iter() {
        if !opl.alive || !v.enemies.contains(&opl.team) {
            continue;
        }
        if vassal_hold_home && !g.team_is_barbarian(opl.team) {
            continue;
        }
        for &c in &opl.cities {
            let q = g.city_plot(c);
            let (x, y) = (g.cities[c].x, g.cities[c].y);
            if !crate::view::sees_units(g, v.team, q) || out.iter().any(|t| t.plot == q) || !near(x, y, 10) || g.team_in_raid_war(v.team, opl.team) {
                continue;
            }
            if !crate::combat_sim::visible_defenders(g, v.team, q).is_empty() {
                continue;
            }
            out.push(Target { plot: q, value: 900 + 100 * g.cities[c].population, units: 0, city: true, lair: false });
        }
    }
    // Empty lairs near our lands.
    {
        for &(cx, cy) in &ours {
            for dx in -6..=6 {
                for dy in -6..=6 {
                    let Some(q) = g.plot_xy(cx, cy, dx, dy) else { continue };
                    let plot = &g.map.plots[q];
                    if !plot.revealed[v.team] || plot.owner.is_some_and(|o| o != p) {
                        continue;
                    }
                    let Some(faction) = g.plot_lair_faction(q) else { continue };
                    if !v.enemies.contains(&g.players[faction].team) || out.iter().any(|t| t.plot == q) {
                        continue;
                    }
                    out.push(Target { plot: q, value: 300, units: 0, city: false, lair: true });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two Axemen in the Tower's city take a third into their stack, not the Held elemental nor an
    /// entangled Axeman: with either the stack could not move.
    #[test]
    fn a_stack_takes_in_no_unit_that_cannot_move() {
        let mut g = crate::testkit::one_landmass_game(21);
        let d = g.d;
        let p = PlayerId(0);
        let city = g.player_init_city(p, 4, 5, true, true);
        let here = g.city_plot(city);
        let elemental = g.player_init_unit(p, d.t::<UnitType>("UNIT_AIR_ELEMENTAL"), 4, 5, None, None);
        g.unit_set_has_promotion(elemental, d.t::<PromotionType>("PROMOTION_HELD"), true);
        let axe = d.t::<UnitType>("UNIT_AXEMAN");
        let axemen: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(p, axe, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let entangled = axemen[3];
        g.unit_set_immobile_timer(entangled, 3);
        for &u in axemen.iter().chain([&elemental]) {
            g.units[u].moves = 0;
        }
        let grp = g.units[axemen[0]].group.unwrap();
        g.unit_join_group(axemen[1], Some(grp), true);
        let v = View::new(&g, p);
        merge_here(&mut g, &v, grp, here);
        assert_eq!(g.units[axemen[2]].group, Some(grp), "a fresh Axeman joins");
        assert_ne!(g.units[elemental].group, Some(grp), "the Held elemental does not");
        assert_ne!(g.units[entangled].group, Some(grp), "nor the entangled Axeman");
        assert!(g.group_can_all_move(grp));
        assert!(!is_army_unit(&g, elemental) && is_army_unit(&g, entangled), "a Held unit serves in no army, an entangled one does");
    }

    /// Nineteen fresh Axemen in one city become stacks of 8, 8 and 3 as each group plays the merge in
    /// turn, and playing it again changes nothing: no stack takes units out of one that has played.
    #[test]
    fn stacks_on_one_tile_do_not_rob_each_other() {
        let mut g = crate::testkit::one_landmass_game(21);
        let p = PlayerId(0);
        let city = g.player_init_city(p, 4, 5, true, true);
        let here = g.city_plot(city);
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        for _ in 0..19 {
            let u = g.player_init_unit(p, axe, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.units[u].moves = 0;
        }
        let v = View::new(&g, p);
        let play = |g: &mut Game| {
            for grp in g.players[p].groups.clone() {
                if alive(g, grp) && g.group_get_head_unit(grp).is_some_and(|h| is_army_unit(g, h)) {
                    merge_here(g, &v, grp, here);
                }
            }
            let mut stacks: Vec<(GroupId, usize)> = g.players[p].groups.iter().map(|&o| (o, g.groups[o].units.iter().filter(|&&u| is_army_unit(g, u)).count())).filter(|s| s.1 > 0).collect();
            stacks.sort_by_key(|s| (std::cmp::Reverse(s.1), s.0));
            stacks
        };
        let first = play(&mut g);
        assert_eq!(first.iter().map(|s| s.1).collect::<Vec<_>>(), [8, 8, 3]);
        assert_eq!(play(&mut g), first, "a second pass changes nothing");
    }

    /// In our city a stack of 5 fills up from one of 4, whichever plays first, and keeps what it took;
    /// in the field, where the one left behind would stand alone, both stay as they are.
    #[test]
    fn a_stack_fills_up_only_from_a_smaller_one() {
        for (x, want) in [(4, [8, 1]), (7, [5, 4])] {
            for five_first in [true, false] {
                let mut g = crate::testkit::one_landmass_game(21);
                let p = PlayerId(0);
                g.player_init_city(p, 4, 5, true, true);
                let here = g.map.plot_xy(x, 5).unwrap();
                let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
                let mut stack = |n: usize| {
                    let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p, axe, x, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
                    let grp = g.units[units[0]].group.unwrap();
                    for &u in &units {
                        g.units[u].moves = 0;
                        g.unit_join_group(u, Some(grp), true);
                    }
                    grp
                };
                let (five, four) = (stack(5), stack(4));
                let v = View::new(&g, p);
                let order = if five_first { [five, four] } else { [four, five] };
                for grp in order.into_iter().chain(order) {
                    merge_here(&mut g, &v, grp, here);
                }
                assert_eq!([g.groups[five].units.len(), g.groups[four].units.len()], want, "x {x}, five first {five_first}");
            }
        }
    }

    /// A stack does not take units out of the main army or a commissioned one, though it fits its
    /// size, and leaves a mustering army whole.
    #[test]
    fn a_stack_does_not_break_up_the_main_army() {
        for mustering in [false, true] {
            let mut g = crate::testkit::one_landmass_game(21);
            let p = PlayerId(0);
            let city = g.player_init_city(p, 4, 5, true, true);
            let here = g.city_plot(city);
            let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
            let mut stack = |n: usize| {
                let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p, axe, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
                for &u in &units {
                    g.units[u].moves = 0;
                }
                let a = g.army_form(p, &units).unwrap();
                (g.armies[a].group.unwrap(), a)
            };
            let ((ours, _), (main, a)) = (stack(if mustering { 2 } else { 5 }), stack(4));
            if mustering {
                g.armies[a].muster_picks.push((axe, 0));
            } else {
                g.armies[a].target_size = 12;
            }
            let v = View::new(&g, p);
            merge_here(&mut g, &v, ours, here);
            assert_eq!(g.groups[main].units.len(), 4, "mustering {mustering}");
        }
    }

    /// A stack leaves alone the wounded that heal and a settler's escort.
    #[test]
    fn a_stack_leaves_healing_units_and_escorts_alone() {
        let mut g = crate::testkit::one_landmass_game(21);
        let p = PlayerId(0);
        let city = g.player_init_city(p, 4, 5, true, true);
        let here = g.city_plot(city);
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        let u: Vec<UnitId> = (0..4).map(|_| g.player_init_unit(p, axe, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let settler = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_SETTLER"), 4, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        for &o in u.iter().chain([&settler]) {
            g.units[o].moves = 0;
        }
        let of = |g: &Game, o: UnitId| g.units[o].group.unwrap();
        let escort = of(&g, u[2]);
        g.unit_join_group(settler, Some(escort), true);
        g.units[u[3]].damage = 50;
        let resting = of(&g, u[3]);
        g.group_set_activity_type(resting, ActivityType::ACTIVITY_HEAL);
        let v = View::new(&g, p);
        let grp = of(&g, u[0]);
        merge_here(&mut g, &v, grp, here);
        assert_eq!(of(&g, u[1]), grp, "the fresh Axeman joins");
        assert_eq!((of(&g, u[2]), of(&g, settler)), (escort, escort), "the settler keeps its escort");
        assert_eq!(of(&g, u[3]), resting, "the wounded one rests");
    }

    /// An idle stack passes over a nearer city of ours behind closed borders and walks to the one it
    /// has a way to; with that one alone it holds; deep in an enemy's land it walks home through it.
    #[test]
    fn an_idle_stack_walks_to_a_city_it_has_a_way_to() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let ends = |cities: &[(i32, i32)], from: i32, setup: &dyn Fn(&mut Game)| {
            let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            for &(x, y) in cities {
                g.player_init_city(us, x, y, true, true);
            }
            setup(&mut g);
            g.players[us].turn_active = true;
            let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), from, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let (grp, here) = (g.units[u].group.unwrap(), g.unit_plot(u));
            idle(&mut g, grp, here);
            g.units[u].x
        };
        let closed = |g: &mut Game| crate::testkit::foreign_strip(g, us, them, 10, false);
        assert!(ends(&[(12, 5), (2, 5)], 9, &closed) < 9, "towards the farther city");
        assert_eq!(ends(&[(12, 5)], 9, &closed), 9, "no way to the only city");
        let enemy_land = |g: &mut Game| {
            g.team_declare_war(g.players[us].team, g.players[them].team, true, None);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                if (7..=14).contains(&g.map.xy(q).0) && !g.plot_is_water(q) {
                    g.map.plots[q].owner = Some(them);
                }
            }
        };
        assert!(ends(&[(2, 5)], 11, &enemy_land) < 11, "home through the enemy's land");
    }

    /// The master's waypoint, a city in peril and the main army draw a stack only with a way to them:
    /// behind a stranger's closed borders they leave it to its other work, instead of standing there.
    #[test]
    fn a_stack_without_a_way_to_its_goal_does_other_work() {
        let (us, them, stranger) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for open in [true, false] {
            let game = || {
                let mut g = crate::testkit::one_landmass_game_of(41, 3);
                let far = g.player_init_city(us, 13, 5, true, true);
                g.player_init_city(them, 17, 8, true, true);
                crate::testkit::foreign_strip(&mut g, us, stranger, 10, open);
                g.players[us].turn_active = true;
                let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
                let (grp, here) = (g.units[u].group.unwrap(), g.unit_plot(u));
                (g, far, u, grp, here)
            };
            let teams = |g: &Game| (g.players[us].team, g.players[them].team);

            let (mut g, far, u, grp, here) = game();
            let (ours, theirs) = teams(&g);
            g.teams[ours].vassal[theirs] = true;
            g.teams[ours].vassal_waypoint = ffh_core::vassals::VassalWaypoint::Defend(far);
            let v = View::new(&g, us);
            assert_eq!(vassal_waypoint(&mut g, &v, grp, here), open, "the waypoint, open borders: {open}");
            assert_eq!(g.units[u].x > 9, open);

            let (mut g, far, u, grp, here) = game();
            let mut v = View::new(&g, us);
            v.peril = vec![(g.city_plot(far), 1)];
            assert_eq!(defend_city(&mut g, &mut v, grp, u, here), open, "the city in peril, open borders: {open}");
            assert_eq!(g.units[u].x > 9, open);

            let (mut g, _, u, grp, here) = game();
            let (ours, theirs) = teams(&g);
            let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
            let army: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(us, warrior, 13, 3, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
            g.army_form(us, &army).unwrap();
            g.team_meet(ours, theirs, false);
            g.team_declare_war(ours, theirs, false, None);
            assert!(crate::armies::join_main_army(&g, us, grp).is_some());
            let v = View::new(&g, us);
            assert_eq!(to_main_army(&mut g, &v, grp, here), open, "the main army, open borders: {open}");
            assert_eq!(g.units[u].x > 9, open);
        }
    }

    #[test]
    fn a_hungry_city_does_not_split_wounded_troops_off_to_heal() {
        let mut g = crate::testkit::one_landmass_game(21);
        let p = PlayerId(0);
        let city = g.player_init_city(p, 4, 5, true, true);
        let warrior = g.d.t("UNIT_WARRIOR");
        let units: Vec<_> = (0..2).map(|_| g.player_init_unit(p, warrior, 4, 5, None, None)).collect();
        let a = g.army_form(p, &units).unwrap();
        let grp = g.armies[a].group.unwrap();
        g.units[units[0]].damage = 50;
        g.cities[city].siege_turns = 1;
        let groups = g.groups.len();
        let mut v = View::new(&g, p);
        assert!(matches!(heal(&mut g, &mut v, grp, units[0]), Healed::Continue(group, head) if group == grp && head == units[0]));
        assert_eq!(g.groups.len(), groups);
        assert!(units.iter().all(|&u| g.units[u].group == Some(grp)));
    }

    /// A city by itself at (4, 5) of player 0, with a Forge or without, and its units of these
    /// types and damages at (`x`, 5) in one group.
    fn stack(forge: bool, x: i32, units: &[(&str, i32)]) -> (Game, GroupId, Vec<UnitId>) {
        let mut g = crate::testkit::one_landmass_game(21);
        let d = g.d;
        let p = PlayerId(0);
        let city = g.player_init_city(p, 4, 5, true, true);
        if forge {
            let class = d.t::<BuildingClassType>("BUILDINGCLASS_FORGE");
            let b = d.buildings.keys().find(|&b| d.buildings[b].building_class_type == Some(class)).unwrap();
            g.city_set_num_real_building(city, b, 1);
        }
        let ids: Vec<UnitId> = units.iter().map(|&(t, _)| g.player_init_unit(p, d.t::<UnitType>(t), x, 5, None, None)).collect();
        // (Automatons form no army: they march in a plain group.)
        let grp = g.units[ids[0]].group.unwrap();
        for &u in &ids[1..] {
            g.unit_join_group(u, Some(grp), false);
        }
        for (&u, &(_, damage)) in ids.iter().zip(units) {
            g.units[u].damage = damage;
        }
        (g, grp, ids)
    }

    /// Automatons heal only in a city with a Forge: a stack of them does not walk to one without,
    /// and there the hurt ones are not split off to wait for nothing.
    #[test]
    fn hurt_automatons_go_to_heal_only_where_they_heal() {
        let p = PlayerId(0);
        for forge in [false, true] {
            let (mut g, grp, ids) = stack(forge, 6, &[("UNIT_AUTOMATON", 50); 3]);
            let mut v = View::new(&g, p);
            // A stack on the march (its target does not matter here).
            v.campaign.ops.push(crate::campaign::Op {
                city: g.players[p].cities[0],
                plot: g.map.plot_xy(15, 5).unwrap(),
                civ: true,
                phase: crate::campaign::Phase::March,
                groups: vec![grp],
                rally: None,
                assembly: None,
                staging: None,
                struck: false,
                at_war: true,
                need: 1,
                have: 3,
                probe: false,
            });
            let healed = heal(&mut g, &mut v, grp, ids[0]);
            assert_eq!(matches!(healed, Healed::Done), forge, "to the city with a Forge only");
            assert_eq!(ids.iter().all(|&u| g.units[u].x == 6), !forge);

            let (mut g, grp, ids) = stack(forge, 4, &[("UNIT_AUTOMATON", 50), ("UNIT_WARRIOR", 0)]);
            let mut v = View::new(&g, p);
            heal(&mut g, &mut v, grp, ids[0]);
            assert_eq!(g.units[ids[0]].group != g.units[ids[1]].group, forge, "split off to heal where it heals");
        }
    }

    use crate::forecast::Est;

    fn est(p_take: i32, own: i32, enemy: i32) -> Est {
        Est { p_take, own_lost_x100: own, enemy_lost_x100: enemy, n_att: 4, n_def: 2, ..Est::default() }
    }

    #[test]
    fn the_field_rule_reads_the_bars() {
        let field = |hurt| Rule::Field { city: false, capture: false, fought: false, hurt };
        // Likely to take the plot: go, whatever the trade.
        assert!(field_rule(&est(TAKE_BAR, 300, 0), 100, field(false)));
        assert!(!field_rule(&est(TAKE_BAR, 300, 0), 100, field(true)));
        assert!(field_rule(&est(TAKE_BAR_HURT, 300, 0), 100, field(true)));
        // At worse odds only on a favourable trade; raiders count four times.
        assert!(field_rule(&est(TRADE_BAR, 100, 150), 100, field(false)));
        assert!(!field_rule(&est(TRADE_BAR, 100, 90), 100, field(false)));
        assert!(field_rule(&est(TRADE_BAR, 100, 90), RAIDER_KILL_PCT, field(false)));
        assert!(!field_rule(&est(TRADE_BAR - 1, 0, 200), RAIDER_KILL_PCT, field(false)));
        // With turns to spare (a seal's guards), a battle that clears nothing but costs them twice ours goes on.
        assert!(field_rule(&est(0, 25, 85), 100, Rule::Wear) && !field_rule(&est(0, 25, 85), 100, field(false)));
        assert!(!field_rule(&est(0, 200, 90), 100, Rule::Wear) && !field_rule(&est(0, 0, 40), 100, Rule::Wear));
        // A city to capture: when it falls; once fought, as any attack.
        let capture = |fought| Rule::Field { city: true, capture: true, fought, hurt: false };
        assert!(!field_rule(&est(CAPTURE_BAR - 1, 0, 200), 100, capture(false)));
        assert!(field_rule(&est(CAPTURE_BAR, 0, 0), 100, capture(false)));
        assert!(field_rule(&est(TRADE_BAR, 0, 200), 100, capture(true)));
        // A bar of its own.
        assert!(field_rule(&est(800, 0, 0), 100, Rule::Bar(800)));
        assert!(!field_rule(&est(799, 0, 500), 100, Rule::Bar(800)));
    }

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// Ours and theirs, met and at war, our city at (`x`, 5) without guards and theirs at (16, 8).
    fn war_game(x: i32) -> Game {
        let mut g = crate::testkit::one_landmass_game(21);
        g.player_init_city(US, x, 5, true, true);
        g.player_init_city(THEM, 16, 8, true, true);
        crate::testkit::remove_guards(&mut g);
        let (ours, theirs) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(ours, theirs, false);
        g.team_declare_war(ours, theirs, false, None);
        g.players[US].turn_active = true;
        g
    }

    /// `n` units of a type at (`x`, `y`) in one group, with their moves.
    fn troop(g: &mut Game, p: PlayerId, ty: &str, n: usize, x: i32, y: i32) -> (GroupId, Vec<UnitId>) {
        let t = g.d.t::<UnitType>(ty);
        let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p, t, x, y, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[units[0]].group.unwrap();
        for &u in &units {
            g.units[u].moves = 0;
            g.unit_join_group(u, Some(grp), true);
        }
        (grp, units)
    }

    fn op(g: &Game, city: CityId, phase: crate::campaign::Phase, groups: Vec<GroupId>) -> crate::campaign::Op {
        crate::campaign::Op { city, plot: g.city_plot(city), civ: true, phase, groups, rally: None, assembly: None, staging: None, struck: false, at_war: true, need: 1, have: 3, probe: false }
    }

    /// While a city out of reach is besieged, a loose stack still goes to another in peril near it, or
    /// holds in it; a stack marching on a siege turns back for neither.
    #[test]
    fn a_far_siege_does_not_keep_a_stack_from_a_city_in_peril() {
        let game = |x: i32| {
            let mut g = war_game(5);
            let far = g.player_init_city(US, 14, 5, true, true);
            crate::testkit::remove_guards(&mut g);
            troop(&mut g, THEM, "UNIT_WARRIOR", 3, 15, 5);
            let (grp, units) = troop(&mut g, US, "UNIT_AXEMAN", 2, x, 5);
            assert!(g.city_siege_counts(far) && !g.city_siege_counts(g.players[US].cities[0]));
            let mut v = View::new(&g, US);
            v.peril = vec![(g.map.plot_xy(5, 5).unwrap(), 1), (g.city_plot(far), 1)];
            (g, v, grp, units[0], far)
        };
        for (x, to) in [(7, 6), (5, 5)] {
            let (mut g, mut v, grp, u, _) = game(x);
            let here = g.unit_plot(u);
            assert!(defend_city(&mut g, &mut v, grp, u, here), "from x {x}");
            assert_eq!(g.units[u].x, to);
        }
        let (mut g, mut v, grp, u, far) = game(7);
        let (here, target) = (g.unit_plot(u), g.players[THEM].cities[0]);
        v.campaign.ops.push(op(&g, target, crate::campaign::Phase::March, vec![grp]));
        assert!(!defend_city(&mut g, &mut v, grp, u, here), "marching on a siege");
        // The besieged one first, when both are in reach.
        let (mut g, mut v, grp, u, _) = game(10);
        let here = g.unit_plot(u);
        assert!(defend_city(&mut g, &mut v, grp, u, here) && g.cities.contains(far));
        assert_eq!(g.units[u].x, 11, "towards the besieged city");
    }

    /// A stack hunting a raider some turns off walks one turn of the way and decides again on the next:
    /// it attacks the one that has come beside it since.
    #[test]
    fn a_hunting_stack_decides_again_each_turn() {
        let mut g = war_game(3);
        let (_, raider) = troop(&mut g, THEM, "UNIT_WARRIOR", 1, 9, 5);
        let (grp, units) = troop(&mut g, US, "UNIT_AXEMAN", 3, 4, 5);
        let (theirs, team) = (g.unit_plot(raider[0]), g.players[US].team);
        g.plot_set_revealed(theirs, team, true, false, None, false);
        let mut v = View::new(&g, US);
        assert!(v.targets.iter().any(|t| t.plot == theirs), "{:?}", v.targets);
        assert!(hunt(&mut g, &mut v, grp, units[0]));
        assert_eq!(g.map.xy(g.group_plot(grp).unwrap()).0, 5, "one turn of the way");
        assert!(g.groups[grp].mission_queue.is_empty(), "the rest is dropped");
        assert!(walking_to(&g, grp).is_some_and(|q| { let (x, y) = g.map.xy(q); g.plot_distance(x, y, 9, 5) == 1 }), "where it goes is saved");
        let (x, y) = g.map.xy(g.group_plot(grp).unwrap());
        troop(&mut g, THEM, "UNIT_WARRIOR", 1, x + 1, y);
        for &u in &units {
            g.units[u].moves = 0;
        }
        g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        let battles = g.battle_report_next;
        let mut v = View::new(&g, US);
        army(&mut g, &mut v, grp, units[0]);
        assert!(g.battle_report_next > battles, "it attacks the raider beside it");
    }

    /// A stack on its way home sets out for no barbarian city again (the odds from afar can be better than
    /// beside it, and it went to and fro); it still hunts what walks about.
    #[test]
    fn a_stack_going_home_hunts_only_what_moves() {
        for (city, home, goes) in [(true, false, true), (true, true, false), (false, true, true)] {
            let mut g = war_game(4);
            let barb = g.barbarian_player();
            if city {
                g.player_init_city(barb, 10, 5, true, true);
                crate::testkit::remove_guards(&mut g);
            }
            let (_, foe) = troop(&mut g, barb, "UNIT_WARRIOR", 1, 10, 5);
            g.units[foe[0]].damage = 80;
            troop(&mut g, US, "UNIT_WARRIOR", 1, 10, 6); // (sees it)
            let (grp, units) = troop(&mut g, US, "UNIT_CHAMPION", 5, 7, 5);
            if home {
                let to = g.map.plot_xy(4, 5);
                g.group_ai_set_mission_ai(grp, Some(WALK_TAG), to, None);
            }
            let mut v = View::new(&g, US);
            assert!(v.targets.iter().any(|t| t.plot == g.unit_plot(foe[0]) && t.city == city), "{:?}", v.targets);
            assert_eq!(hunt(&mut g, &mut v, grp, units[0]), goes, "city {city}, going home {home}");
        }
    }

    /// An idle stack on its way to a city of ours goes on to it, though another is as near by now.
    #[test]
    fn an_idle_stack_goes_on_to_the_city_it_set_out_for() {
        for tagged in [false, true] {
            let mut g = war_game(3);
            let far = g.player_init_city(US, 12, 5, true, true);
            let (grp, units) = troop(&mut g, US, "UNIT_AXEMAN", 1, 7, 5);
            if tagged {
                let to = g.city_plot(far);
                g.group_ai_set_mission_ai(grp, Some(WALK_TAG), Some(to), None);
            }
            let here = g.group_plot(grp).unwrap();
            idle(&mut g, grp, here);
            assert_eq!(g.units[units[0]].x, if tagged { 8 } else { 6 });
            assert!(g.groups[grp].mission_queue.is_empty());
            assert_eq!(walking_to(&g, grp).map(|q| g.map.xy(q).0), Some(if tagged { 12 } else { 3 }));
        }
    }

    /// A hero at the head of a stack with an engine fights the city's garrison; the engine bombards
    /// first. (The group's order was a bombard, and the hero's turn went with it.)
    #[test]
    fn a_hero_with_an_engine_fights_the_garrison() {
        let (mut g, c, _) = crate::combat_sim::tests::walled_city();
        g.players[US].turn_active = true;
        for u in g.city_guard_units(c) {
            g.units[u].damage = 80;
        }
        let (grp, units) = troop(&mut g, US, "UNIT_CHAMPION", 5, 11, 5);
        let hero = units[0];
        g.unit_set_has_promotion(hero, g.d.t("PROMOTION_HERO"), true);
        let cat = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_CATAPULT"), 11, 5, Some(UnitAIType::UNITAI_ATTACK_CITY), None);
        g.units[cat].moves = 0;
        g.unit_join_group(cat, Some(grp), true);
        assert!((1..8).contains(&g.group_get_bombard_turns(grp, c)));
        let q = g.city_plot(c);
        let battles = g.battle_report_next;
        let v = View::new(&g, US);
        assert!(assault(&mut g, &v, grp, q));
        assert!(g.battle_report_next > battles, "a battle, not only a bombard");
        assert!(!g.units.contains(cat) || !g.unit_has_attack_left(cat), "the engine bombarded");
    }

    /// The hunt holds a hurt stack to the hurt bar, as the attack on what stands next to it does.
    #[test]
    fn a_hurt_stack_hunts_at_the_hurt_bar() {
        let mut tried = 0;
        for theirs in (0..90).step_by(3) {
            let mut g = war_game(4);
            let (_, foe) = troop(&mut g, THEM, "UNIT_CHAMPION", 1, 10, 5);
            g.units[foe[0]].damage = theirs;
            let (grp, units) = troop(&mut g, US, "UNIT_WARRIOR", 4, 9, 5);
            g.units[units[3]].damage = 40;
            let mut v = View::new(&g, US);
            let (here, q) = (g.group_plot(grp).unwrap(), g.unit_plot(foe[0]));
            let call = |hurt: bool| field_call(&g, &v, US, &pool_attack(&g, US, here, q), q, Rule::Field { city: false, capture: false, fought: false, hurt }, None, || None);
            if !call(false).go || call(true).go {
                continue;
            }
            tried += 1;
            assert!(v.targets.iter().any(|t| t.plot == q));
            let battles = g.battle_report_next;
            assert!(!hunt(&mut g, &mut v, grp, units[0]), "damage {theirs}");
            assert!(!go_for(&mut g, &mut v, grp, units[0], q, 3, false));
            assert_eq!(g.battle_report_next, battles);
        }
        assert!(tried > 0, "no forecast between the bars");
    }

    /// A unit we cannot see changes nothing for the hunt: neither the target nor the stack's choice.
    #[test]
    fn a_hidden_unit_does_not_warn_off_the_hunt() {
        let run = |hidden: bool| {
            let mut g = war_game(5);
            let (_, foe) = troop(&mut g, THEM, "UNIT_WARRIOR", 1, 8, 5);
            if hidden {
                let (_, h) = troop(&mut g, THEM, "UNIT_CHAMPION", 1, 8, 5);
                g.unit_set_has_promotion(h[0], g.d.t("PROMOTION_HIDDEN"), true);
                assert!(g.unit_is_invisible(h[0], g.players[US].team, false));
            }
            let (grp, units) = troop(&mut g, US, "UNIT_AXEMAN", 1, 5, 5);
            let q = g.unit_plot(foe[0]);
            let mut v = View::new(&g, US);
            let t = *v.targets.iter().find(|t| t.plot == q).expect("the warrior is a target");
            (t.units, t.value, hunt(&mut g, &mut v, grp, units[0]), g.units[units[0]].x)
        };
        assert_eq!(run(true), run(false));
        assert!(run(false).2);
    }

    /// A stack that reaches an operation's target this turn and sees it empty walks in; one that is
    /// defended is left to the strike.
    #[test]
    fn an_operations_empty_target_is_walked_into() {
        for (guard, x) in [(false, 10), (true, 11)] {
            let (mut g, c, _) = crate::combat_sim::tests::culture_city();
            g.players[US].turn_active = true;
            if guard {
                troop(&mut g, THEM, "UNIT_WARRIOR", 1, 12, 5);
            }
            let (grp, units) = troop(&mut g, US, "UNIT_HORSEMAN", 3, x, 5);
            for x in 9..=12 {
                let q = g.map.plot_xy(x, 5).unwrap();
                g.map.plots[q].route_type = Some(g.d.t::<RouteType>("ROUTE_ROAD"));
            }
            let mut v = View::new(&g, US);
            v.campaign.built = true;
            v.campaign.ops.push(op(&g, c, crate::campaign::Phase::StepIn, vec![grp]));
            let plot = g.city_plot(c);
            let battles = g.battle_report_next;
            assert_eq!(opportune(&mut g, &mut v, grp, units[0]), !guard);
            assert_eq!(g.map.plots[plot].plot_city.is_none_or(|c| g.cities[c].owner == US), !guard);
            assert_eq!(g.battle_report_next, battles);
        }
    }

    /// An undefended city of ours takes a soldier of a hero's stack for its garrison, never the hero nor a
    /// summon, though weaker; a hero with no soldier holds it for the turn and stays one.
    #[test]
    fn a_hero_is_never_made_a_garrison() {
        for soldiers in [2, 0] {
            let mut g = war_game(5);
            let hero = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_BAMBUR"), 5, 5, Some(UnitAIType::UNITAI_HERO), None);
            g.units[hero].moves = 0;
            let grp = g.units[hero].group.unwrap();
            for _ in 0..soldiers {
                let (_, u) = troop(&mut g, US, "UNIT_AXEMAN", 1, 5, 5);
                g.unit_join_group(u[0], Some(grp), true);
            }
            let (_, summon) = troop(&mut g, US, "UNIT_WARRIOR", 1, 5, 5);
            g.units[summon[0]].duration = 3;
            g.unit_join_group(summon[0], Some(grp), true);
            assert_eq!(g.group_get_head_unit(grp), Some(hero));
            let mut v = View::new(&g, US);
            v.garrison.clear();
            let here = g.group_plot(grp).unwrap();
            assert!(garrison_fill(&mut g, &mut v, hero, here));
            assert_eq!(g.units[hero].ai_type, Some(UnitAIType::UNITAI_HERO));
            assert_eq!(g.units[summon[0]].ai_type, Some(UnitAIType::UNITAI_ATTACK));
            let guards = g.players[US].units.iter().filter(|&&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)).count();
            assert_eq!(guards, usize::from(soldiers > 0));
            assert_eq!(g.group_ready_to_move(grp, false), soldiers > 0, "the rest goes on; the lone hero holds");
        }
    }

    /// A stack at home does not spend its turn on a move to the raiding party, on land closed to it: it
    /// joins another stack, or goes on to its other work.
    #[test]
    fn a_stack_does_not_gather_on_a_raid_enemys_land() {
        for other in [true, false] {
            let mut g = crate::testkit::one_landmass_game_of(7, 2);
            g.player_init_city(US, 3, 5, true, true);
            g.player_init_city(THEM, 12, 5, true, true);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                let (x, y) = g.map.xy(q);
                if g.map.plots[q].plot_city.is_none() {
                    g.plot_set_owner(q, ((x - 12).abs() <= 2 && (y - 5).abs() <= 2).then_some(THEM), false, false);
                }
            }
            let (ours, theirs) = (g.players[US].team, g.players[THEM].team);
            g.team_meet(ours, theirs, false);
            g.team_declare_raid(ours, theirs, false);
            g.players[US].turn_active = true;
            troop(&mut g, US, "UNIT_AXEMAN", 5, 10, 5);
            if other {
                troop(&mut g, US, "UNIT_AXEMAN", 3, 5, 5);
            }
            let (grp, units) = troop(&mut g, US, "UNIT_AXEMAN", 1, 8, 5);
            let mut v = View::new(&g, US);
            let here = g.group_plot(grp).unwrap();
            assert!(closed(&g, US, grp, g.map.plot_xy(10, 5).unwrap()));
            assert_eq!(gather(&mut g, &mut v, grp, units[0], here), other);
            assert_eq!(g.units[units[0]].x, if other { 7 } else { 8 });
        }
    }
}
