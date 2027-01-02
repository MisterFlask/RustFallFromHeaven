//! Engagement combat as the human sees it (docs/ENGAGEMENTS.md, formation battles): the battle
//! reports (`battle_reports`, the view's `battles`, the turn report's `engagements`, the reply of
//! the command that launched one), a battle's log as the battle screens read it (`battle_log`),
//! and the plan of an attack (`engage_preview`).
//!
//! **One shape for the screens.** The engine keeps a [`BattleReport`] (the summary, which
//! outlives the log) and its [`BattleLog`]; the view joins them and words the enums as their
//! names. What the saved report does not hold is derived here, never stored: the attacking plot's
//! terrain (the map's, now), each side's civilization and label, each fighter's display name and
//! promotions (the unit's while it lives, else the promotions among its A and Dv parts).
//!
//! **The log's events** are the engine's in order, as the battle screens fold them
//! (`assets/app/battle_log.js`'s header is the contract): `events`, the opening at round 0 and
//! pass 0 (`{kind: "Afraid", actor: the Fear unit, target}` for a unit that sat out,
//! `{kind: "DefStrike", actor, target, hits: [{target, dmg, miss}]}` for a defensive strike), then
//! every action of the battle as `{round, pass, actor, kind (an action kind: "Strike", ...), spell,
//! target, hits: [{target, dmg, expected, r, crit, miss, killed, withdrew, splash, guarded}], heal: {target,
//! amount, r}, knocked: {unit, swap, from, to}, note, fx, charm, charmed}` (fighters by their index in
//! `fighters`; `fx` a spell's look, `charm` and `charmed` a charm's or hex's numbers and the
//! fighters it landed on: `action_json`); `after`,
//! the post-battle steps (XP, heals, kill effects, flight, the move in). The engine's stages, the
//! morale rolls that passed and the battle's end stay out (the outcome says how it ended).
//!
//! **Per viewer (G5).** A viewer sees the reports of the battles it fought on a side (the
//! engine's `BattleReport::involves`), or every one under debug reveal.
//!
//! **The plan** (`engage_preview`, the engine's `Game::engage_preview`) is the attack before it is
//! made: the pool on the attacking plot, the plan's formation (the one asked for, checked, else
//! the rules' auto formation) and the auto formation, the slots and lanes, the ground and its
//! rules, the defenders the attacker sees and their formation, and the forecast (the real
//! resolver's battles on a private RNG). A plot the viewer does not see, or one not next to the
//! attackers, has no plan: the reply is its `errors` (and `declare_war`) alone.

use ffh_core::engagement::formation::{Event, Hit, Note};
use ffh_core::engagement::report::*;
use ffh_core::engagement::{EngageResult, FighterIdx, GroundRule, HitCtx, Place, PreviewInput, Side, WarTest};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::command::{formation_json, plot_json, EngageBy};
use crate::json::Json;
use crate::names;
use crate::query::{invalid, QueryErr};
use crate::view::{city_name, Viewer};

/// The log schema's version (formation battles: 2).
pub const LOG_VERSION: i32 = 2;

// ---------------------------------------------------------------------------------------------
// Names of the enums

fn side_ix(s: Side) -> usize {
    s.index()
}

pub fn result_name(r: EngageResult) -> &'static str {
    match r {
        EngageResult::Taken => "Taken",
        EngageResult::Cleared => "Cleared",
        EngageResult::Repulsed => "Repulsed",
        EngageResult::Held => "Held",
    }
}

fn fate_json(f: &LogFate) -> Json {
    match f {
        LogFate::Standing => crate::jobj! { "kind" => "Standing" },
        LogFate::Fell { by, round } => crate::jobj! { "kind" => "Fell", "by" => *by, "round" => *round },
        LogFate::Withdrew { round } => crate::jobj! { "kind" => "Withdrew", "round" => *round },
        LogFate::SatOut => crate::jobj! { "kind" => "SatOut" },
    }
}

fn plot_idx_json(g: &Game, p: PlotIdx) -> Json {
    let (x, y) = g.map.xy(p);
    plot_json(x, y)
}

/// A ground rule as the screens read it, `{kind, pct, side, kinds, first_round, units}` (its
/// reach, the rules' `GroundRule::reach`: the side whose hits it changes, 0 or 1, null for both;
/// the action kinds, null for all; whether only in the first round; whose units); wading has no
/// `pct` (null) and its `speed` (negative) instead; `None` for one the ground's flags say already
/// (no flanking: `flanking` false) or that changes nothing (a charge's first round at 100%).
fn rule_json(r: &GroundRule) -> Option<Json> {
    let reach = r.reach();
    let j = |kind: &str, pct: Option<i32>| {
        Some(crate::jobj! {
            "kind" => kind,
            "pct" => pct,
            "side" => reach.side.map(side_ix),
            "kinds" => reach.kinds.map(|ks| Json::Arr(ks.iter().map(|&k| Json::from(kind_name(k))).collect())),
            "first_round" => reach.first_round,
            "units" => match reach.units {
                ffh_core::engagement::formation::RuleUnits::All => "all",
                ffh_core::engagement::formation::RuleUnits::Large => "large",
                ffh_core::engagement::formation::RuleUnits::NotRiver => "not_river",
            },
        })
    };
    match *r {
        GroundRule::CityShots { pct } => j("CityShots", Some(pct)),
        GroundRule::ForestRanged { pct } => j("ForestRanged", Some(pct)),
        GroundRule::HillsAttacker { pct } => j("HillsAttacker", Some(pct)),
        GroundRule::HillsDefenderRanged { pct } => j("HillsDefenderRanged", Some(pct)),
        GroundRule::Charge { pct } if pct != 100 => j("ChargeFirstRound", Some(pct)),
        GroundRule::ForestStab { pct } => j("ForestStab", Some(pct)),
        GroundRule::LargeDealt { pct } => j("LargeDealt", Some(pct)),
        // Wading slows, it changes no hit: its speed (negative), no percentage.
        GroundRule::Wading { speed } => j("Wading", None).map(|o| o.with("speed", -speed)),
        GroundRule::Trench { pct } => j("Trench", Some(pct)),
        GroundRule::Uphill { pct } if pct != 100 => j("Uphill", Some(pct)),
        GroundRule::Charge { .. } | GroundRule::Uphill { .. } | GroundRule::NoFlanking => None,
    }
}

/// A squad's body as the plan names it: "3rd Army", "the garrison of Cevedes", "loose".
fn squad_body_label(g: &Game, body: ffh_core::army::SquadBody) -> String {
    match body {
        ffh_core::army::SquadBody::Army(a) => g.armies.get(a).map_or_else(String::new, |a| a.name.clone()),
        ffh_core::army::SquadBody::Garrison(c) => format!("{} garrison", city_name(g, c)),
        ffh_core::army::SquadBody::Guard(c) => format!("{} guards", city_name(g, c)),
        ffh_core::army::SquadBody::Loose => String::new(),
    }
}

fn rules_json(rules: &[GroundRule]) -> Json {
    Json::Arr(rules.iter().filter_map(rule_json).collect())
}

fn ground_json(g: &ffh_core::engagement::Ground, rules: &[GroundRule]) -> Json {
    crate::jobj! { "city" => g.city, "forest" => g.forest, "hills" => g.hills, "open" => g.open, "marsh" => g.marsh, "crossing" => g.crossing, "flanking" => g.flanking(), "rules" => rules_json(rules) }
}

/// The rule values the screens word (the tooltips' and the rules' sentences): the rounds of a
/// battle (`ENGAGEMENT_ROUNDS`), the magic bolt's power, a splash on each neighbour (percent of the
/// hit on the target), the speed a first strike adds.
fn params_json(d: &GameData) -> Json {
    let x = &d.defines;
    crate::jobj! {
        "rounds" => x.engagement_rounds,
        "bolt_pct" => x.engagement_bolt_percent,
        "splash_pct" => x.engagement_splash_percent,
        "first_strike_speed" => x.engagement_first_strike_speed,
        // A type of this tier or above, and a hero, get `extra_actions` more in its best row.
        "extra_action_tier" => x.engagement_extra_action_tier,
        "extra_actions" => x.engagement_extra_actions,
    }
}

/// An action kind as the screens name it ("Strike").
pub(crate) fn kind_name(k: ActionKind) -> &'static str {
    match k {
        ActionKind::None => "None",
        ActionKind::Strike => "Strike",
        ActionKind::Charge => "Charge",
        ActionKind::Stab => "Stab",
        ActionKind::Shoot => "Shoot",
        ActionKind::Spell => "Spell",
        ActionKind::Bombard => "Bombard",
        ActionKind::Heal => "Heal",
    }
}

/// What a unit does from its front, middle and rear rows: `[{kind, n}]` (`n` actions of `kind`).
pub(crate) fn actions_json(rows: &[RowActions; ROWS]) -> Json {
    Json::Arr(rows.iter().map(|r| crate::jobj! { "kind" => kind_name(r.kind), "n" => r.count }).collect())
}

// ---------------------------------------------------------------------------------------------
// Parts: terms, stats, slots

/// A term of A or Dv: `{src, pct}` and the source's payload (`promotion`, `terrain`, ...).
pub fn term_json(t: &Term) -> Json {
    let j = |src: &str| crate::jobj! { "src" => src, "pct" => t.pct };
    match &t.src {
        TermSource::Own => j("Own"),
        TermSource::Promotion(p) => j("Promotion").with("promotion", Json::idx(*p)),
        TermSource::Spell(s) => j("Spell").with("spell", Json::idx(*s)),
        TermSource::BattleEffect(s) => j("BattleEffect").with("spell", Json::idx(*s)),
        TermSource::Hills => j("Hills"),
        TermSource::Terrain(x) => j("Terrain").with("terrain", Json::idx(*x)),
        TermSource::Feature(x) => j("Feature").with("feature", Json::idx(*x)),
        TermSource::Fortify => j("Fortify"),
        TermSource::CityDefense => j("CityDefense"),
        TermSource::UnitCityDefense => j("UnitCityDefense"),
        TermSource::UnitHillsDefense => j("UnitHillsDefense"),
        TermSource::UnitTerrainDefense(x) => j("UnitTerrainDefense").with("terrain", Json::idx(*x)),
        TermSource::UnitFeatureDefense(x) => j("UnitFeatureDefense").with("feature", Json::idx(*x)),
        TermSource::CityAttack => j("CityAttack"),
        TermSource::UnitTerrainAttack(x) => j("UnitTerrainAttack").with("terrain", Json::idx(*x)),
        TermSource::UnitFeatureAttack(x) => j("UnitFeatureAttack").with("feature", Json::idx(*x)),
        TermSource::Amphibious => j("Amphibious"),
        TermSource::VsUnitCombat(x) => j("VsUnitCombat").with("unit_combat", Json::idx(*x)),
        TermSource::VsUnitClass(x) => j("VsUnitClass").with("unit_class", Json::idx(*x)),
        TermSource::VsPromotion(p) => j("VsPromotion").with("promotion", Json::idx(*p)),
        TermSource::VsAnimal => j("VsAnimal"),
        TermSource::VsBarbarian => j("VsBarbarian"),
        TermSource::VsDomain(x) => j("VsDomain").with("domain", Json::idx(*x)),
        TermSource::InBorders => j("InBorders"),
        TermSource::GlobalCounter => j("GlobalCounter"),
        TermSource::Handicap => j("Handicap"),
        TermSource::Typed(x) => j("Typed").with("damage", Json::idx(*x)),
        TermSource::UnitHillsAttack => j("UnitHillsAttack"),
        TermSource::Improvement(x) => j("Improvement").with("improvement", Json::idx(*x)),
        TermSource::RangeDefense => j("RangeDefense"),
        TermSource::SeaWear => j("SeaWear"),
        TermSource::DefenderUnit(x) => j("DefenderUnit").with("unit_type", Json::idx(*x)),
    }
}

fn terms_json(ts: &[Term]) -> Json {
    Json::Arr(ts.iter().map(term_json).collect())
}

/// A fighter's A, Dv, magic or magic defence as the screens read it (DESIGN `Stat`): `total = base
/// x (1 + terms)`, x100 (a stat of the unit's sheet is x10 of it: docs/UNIT_STATS.md).
pub fn stat_json(s: &Stat) -> Json {
    crate::jobj! { "base_x100" => s.base_x100, "terms" => terms_json(&s.terms), "total_x100" => s.total_x100 }
}

fn slot_change_json(c: &SlotChange) -> Json {
    let j = |src: &str| crate::jobj! { "src" => src, "delta" => c.delta };
    match &c.src {
        SlotSource::Terrain(t) => j("Terrain").with("terrain", Json::idx(*t)),
        SlotSource::Feature(f) => j("Feature").with("feature", Json::idx(*f)),
        SlotSource::Hills => j("Hills"),
        SlotSource::River => j("River"),
        SlotSource::Minimum => j("Minimum"),
        SlotSource::Summons(n) => j("Summons").with("n", *n),
        SlotSource::Improvement(i) => j("Improvement").with("improvement", Json::idx(*i)),
    }
}

pub fn side_slots_json(s: &SideSlots) -> Json {
    crate::jobj! {
        "base" => s.base,
        "changes" => Json::Arr(s.changes.iter().map(slot_change_json).collect()),
        "total" => s.total,
        "river_only" => s.river_only,
    }
}

/// The defended city as it was (its name resolved: the engine keeps its text key).
fn city_snap_json(d: &GameData, c: &CitySnap) -> Json {
    crate::jobj! { "id" => c.id, "name" => names::resolve_keys(d, &c.name).into_owned(), "owner" => c.owner, "size" => c.size, "defense_pct" => c.defense_pct }
}

fn plot_snap_json(d: &GameData, p: &PlotSnap) -> Json {
    crate::jobj! {
        "x" => p.x,
        "y" => p.y,
        "terrain" => Json::opt_idx(p.terrain),
        "feature" => Json::opt_idx(p.feature),
        "hills" => p.hills,
        "river_crossing" => p.river_crossing,
        "city" => p.city.as_ref().map(|c| city_snap_json(d, c)),
    }
}

/// A plot as it is now, in the log's `PlotSnap` shape (the attacking plot; the plan's plots), as
/// the viewer may know it (the fog rules, `view::fog`): its terrain, feature and hills once
/// revealed (else null and false), a city the viewer has revealed, its size and defence while
/// the viewer sees its plot.
fn plot_now(v: &Viewer, p: PlotIdx, river_crossing: bool) -> Json {
    let g = v.g;
    let plot = &g.map.plots[p];
    let (x, y) = g.map.xy(p);
    let revealed = v.plot_revealed(p);
    let city = plot.plot_city.filter(|&c| g.cities.contains(c) && v.city_revealed(c)).map(|c| {
        let city = &g.cities[c];
        let seen = v.city_visible(c);
        crate::jobj! {
            "id" => c,
            "name" => city_name(g, c),
            "owner" => city.owner,
            "size" => seen.then_some(city.population),
            "defense_pct" => seen.then(|| g.city_defense_modifier(c, false)),
        }
    });
    crate::jobj! {
        "x" => x,
        "y" => y,
        "terrain" => Json::opt_idx(plot.terrain_type.filter(|_| revealed)),
        "feature" => Json::opt_idx(plot.feature_type.filter(|_| revealed)),
        "hills" => revealed && g.plot_is_hills(p),
        "river_crossing" => river_crossing,
        "city" => city,
    }
}

// ---------------------------------------------------------------------------------------------
// Fighters and pairs

/// A unit as a fighter of an attack from `ctx.from` on `ctx.to` (the plan's): the battle log's
/// fighter as the engagement writes it (`engagement::sink`), at the unit's HP now, in cell
/// `place`.
fn plan_fighter(g: &Game, u: UnitId, side: Side, place: Option<(u8, u8)>, in_city: bool, ctx: &HitCtx) -> LogFighter {
    let d = g.d;
    let unit = &g.units[u];
    let max_hp = g.unit_engage_max_hp(u);
    let withdraw_pct = match side {
        Side::Attacker => g.unit_withdrawal_probability(u),
        Side::Defender if in_city => 0,
        Side::Defender => g.unit_get_withdrawl_prob_defensive(u),
    };
    let immune = Immunities::default().with(Immunities::DEF_STRIKE, g.unit_is_immune_to_defensive_strike(u)).with(Immunities::FEAR, g.unit_is_immune_to_fear(u));
    let hp = ffh_core::engagement::hp_from_damage(unit.damage, max_hp);
    let first_strikes = g.unit_first_strikes(u);
    LogFighter {
        unit: u,
        unit_type: unit.unit_type,
        appearance: g.unit_appearance(u),
        name: unit.name.clone(),
        owner: unit.owner,
        side,
        place,
        large: g.unit_engage_large(u),
        level: unit.level,
        xp: unit.experience,
        hero: g.unit_is_hero(u),
        max_hp,
        hp_start: hp,
        hp_battle: hp,
        speed: g.unit_engage_speed(u) + d.defines.engagement_first_strike_speed * first_strikes.max(0),
        first_strikes,
        chance_first_strikes: g.unit_chance_first_strikes(u),
        rolled_first_strikes: 0,
        actions: g.unit_engage_actions(u),
        spell: g.unit_engage_spell(u),
        accuracy: g.unit_engage_accuracy(u),
        evasion: g.unit_engage_evasion(u),
        crit: g.unit_engage_crit(u),
        anti_flank: g.unit_engage_anti_flank(u),
        flanker: g.unit_engage_flanks(u),
        withdraw_pct,
        combat_limit: if side == Side::Attacker { unit.combat_limit } else { 100 },
        collateral_limit: (g.unit_collateral_damage(u) > 0).then(|| g.unit_collateral_damage_limit(u)),
        def_strike: (unit.defensive_strike_chance > 0).then_some((unit.defensive_strike_chance, unit.defensive_strike_damage)),
        immune,
        fear: g.unit_is_fear(u),
        a: g.engage_stat(u, None, side, true, ctx),
        dv: g.engage_stat(u, None, side, false, ctx),
        mag: g.engage_magic_stat(u, true),
        mdef: g.engage_magic_stat(u, false),
        fate: None,
        dealt: 0,
        taken: 0,
        healed: 0,
        summoner: None,
        on_kill: false,
    }
}

/// A fighter's promotions: the unit's while it lives (with the type it fought as), else those
/// among its A and Dv parts (a fallen unit's are not kept).
fn fighter_promotions(g: &Game, f: &LogFighter) -> Vec<PromotionType> {
    match g.units.get(f.unit).filter(|u| u.unit_type == f.unit_type && u.owner == f.owner) {
        Some(u) => g.d.promotions.keys().filter(|&p| u.has_promotion[p]).collect(),
        None => {
            let mut out: Vec<PromotionType> = Vec::new();
            for t in f.a.terms.iter().chain(&f.dv.terms) {
                if let TermSource::Promotion(p) = t.src {
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
            }
            out
        }
    }
}

pub(super) fn appearance_json(look: UnitAppearance, hero: bool) -> Json {
    crate::jobj! {
        "primary" => Json::opt_idx(look.primary),
        "race" => Json::opt_idx(look.race),
        "metal" => look.metal,
        "sex" => match look.sex {
            ffh_core::unit::UnitSex::Male => Some("male"),
            ffh_core::unit::UnitSex::Female => Some("female"),
            ffh_core::unit::UnitSex::Unspecified => None,
        },
        "hero" => hero,
    }
}

/// A fighter as the screens read it (`b` its index); `owner` the owner to show the viewer. Its A
/// and Dv against an ordinary opponent are `a_x100` and `dv_x100` (`a` and `dv` their parts);
/// `bonus_action`: a tier 4 unit or a hero (its extra action is in `actions`); `splash`: it has
/// collateral damage, so its damaging hits splash the target's neighbours (a known damage spell's
/// splash is the spell's own: `spell` says it, and only its Spell actions splash so).
fn fighter_json(g: &Game, b: usize, fighters: &[LogFighter], owner: PlayerId, preview: bool) -> Json {
    let f = &fighters[b];
    let d = g.d;
    let drill = g.engagement_drill(fighters, b);
    // The log already records deployed speed and accuracy. Stat breakdowns
    // keep the fighter's own terms. The headlines include the squad bonuses.
    let accuracy = f.accuracy + if preview { drill.accuracy() } else { 0 };
    let name = if f.name.is_empty() || owner != f.owner { names::display(d, f.unit_type).into_owned() } else { names::text(d, &f.name).to_string() };
    let immune: Vec<Json> = [(Immunities::DEF_STRIKE, "DefStrike"), (Immunities::FEAR, "Fear")].into_iter().filter(|&(bit, _)| f.immune.has(bit)).map(|(_, n)| Json::from(n)).collect();
    crate::jobj! {
        "b" => b,
        "unit" => f.unit,
        // An illusion of the battle (docs/CARDS.md, battle_illusions): no unit, no cell until cast.
        "illusion" => f.unit == LogFighter::NO_UNIT,
        // A unit called into the battle (docs/ENGAGEMENTS.md, "Summons"): who called it, and
        // whether a kill brings it (out of the line until it enters).
        "summoner" => f.summoner,
        "on_kill" => f.on_kill,
        "unit_type" => Json::idx(f.unit_type),
        "look" => appearance_json(f.appearance, f.hero),
        "name" => name,
        "owner" => owner,
        "side" => side_ix(f.side),
        "lane" => f.place.map(|p| p.0),
        "row" => f.place.map(|p| p.1),
        "large" => f.large,
        "level" => f.level,
        "xp" => f.xp,
        "hero" => f.hero,
        "promotions" => Json::Arr(fighter_promotions(g, f).into_iter().map(Json::idx).collect()),
        "bodyguard" => fighter_promotions(g, f).into_iter().any(|p| d.promotions[p].bodyguard),
        "max_hp" => f.max_hp,
        "hp_start" => f.hp_start,
        "hp_battle" => f.hp_battle,
        "speed" => f.speed + if preview { drill.speed() } else { 0 },
        "first_strikes" => f.first_strikes,
        "chance_first_strikes" => f.chance_first_strikes,
        "rolled_first_strikes" => f.rolled_first_strikes,
        "actions" => actions_json(&f.actions),
        "bonus_action" => d.engage_extra_actions(f.unit_type, f.hero) > 0,
        "spell" => Json::opt_idx(f.spell),
        "accuracy" => accuracy,
        "calc" => Json::Arr(drill.calc(accuracy).into_iter().map(Json::from).collect()),
        "evasion" => f.evasion,
        "crit" => f.crit,
        "anti_flank" => f.anti_flank,
        "flanker" => f.flanker,
        "withdraw_pct" => f.withdraw_pct,
        "combat_limit" => f.combat_limit,
        "collateral_limit" => f.collateral_limit,
        "splash" => f.collateral_limit.is_some(),
        "def_strike" => f.def_strike.map(|(c, dmg)| crate::jarr![c, dmg]),
        "immune" => Json::Arr(immune),
        "fear" => f.fear,
        "a_x100" => drill.attack_x100(f.a.total_x100),
        "dv_x100" => f.dv.total_x100,
        "ma_x100" => f.mag.total_x100,
        "md_x100" => drill.magic_defense_x100(f.mdef.total_x100),
        "a" => stat_json(&f.a),
        "dv" => stat_json(&f.dv),
        "mag" => stat_json(&f.mag),
        "mdef" => stat_json(&f.mdef),
        "fate" => f.fate.as_ref().map(fate_json),
        "dealt" => f.dealt,
        "taken" => f.taken,
        "healed" => f.healed,
    }
}

fn pair_json(p: &LogPair) -> Json {
    crate::jobj! {
        "h" => p.h,
        "t" => p.t,
        "a_x100" => p.a_x100,
        "dv_x100" => p.dv_x100,
        "mean" => p.mean,
        "ma_x100" => p.ma_x100,
        "md_x100" => p.md_x100,
        "spell_pct" => p.spell_pct,
        "magic_mean" => p.magic_mean,
        "a_extra" => terms_json(&p.a_extra),
        "dv_extra" => terms_json(&p.dv_extra),
    }
}

// ---------------------------------------------------------------------------------------------
// Events

fn heal_source_json(s: &HealSource) -> Json {
    match s {
        HealSource::Medic { b, unit_type, adjacent } => crate::jobj! { "kind" => "Medic", "b" => *b, "unit_type" => Json::idx(*unit_type), "adjacent" => *adjacent },
        HealSource::OnKill => crate::jobj! { "kind" => "OnKill" },
        HealSource::Spell(s) => crate::jobj! { "kind" => "Spell", "spell" => Json::idx(*s) },
    }
}

fn xp_source_json(s: &XpSource) -> Json {
    match s {
        XpSource::Kill { victim, share_permille } => crate::jobj! { "kind" => "Kill", "victim" => *victim, "share_permille" => *share_permille },
        XpSource::Withdrew => crate::jobj! { "kind" => "Withdrew" },
        XpSource::DefStrike => crate::jobj! { "kind" => "DefStrike" },
    }
}

fn kill_kind_json(k: &KillKind) -> Json {
    match k {
        KillKind::Capture(t) => crate::jobj! { "kind" => "Capture", "unit_type" => Json::idx(*t) },
        KillKind::Enslave(t) => crate::jobj! { "kind" => "Enslave", "unit_type" => Json::idx(*t) },
        KillKind::Convert(t) => crate::jobj! { "kind" => "Convert", "unit_type" => Json::idx(*t) },
        KillKind::Create(t) => crate::jobj! { "kind" => "Create", "unit_type" => Json::idx(*t) },
        KillKind::Gold(n) => crate::jobj! { "kind" => "Gold", "amount" => *n },
        KillKind::Afflict(p) => crate::jobj! { "kind" => "Afflict", "promotion" => Json::idx(*p) },
        KillKind::Promotion(p) => crate::jobj! { "kind" => "Promotion", "promotion" => Json::idx(*p) },
    }
}

fn cast_effect_json(e: &CastEffect) -> Json {
    match e {
        CastEffect::Mod { a_pct, dv_pct } => crate::jobj! { "kind" => "Mod", "a_pct" => *a_pct, "dv_pct" => *dv_pct },
        CastEffect::Damage(hits) => crate::jobj! { "kind" => "Damage", "hits" => Json::Arr(hits.iter().map(|&(b, dmg)| crate::jarr![b, dmg]).collect()) },
        CastEffect::Summon(b) => crate::jobj! { "kind" => "Summon", "b" => *b },
    }
}

fn idxs(v: &[FighterIdx]) -> Json {
    Json::Arr(v.iter().map(|&b| Json::from(b)).collect())
}

/// A hit of an action (the first on its target, the rest its splash).
fn hit_json(h: &Hit) -> Json {
    crate::jobj! {
        "target" => h.target,
        "dmg" => h.dmg,
        "expected" => h.expected,
        "r" => h.r,
        "crit" => h.crit,
        "miss" => h.miss,
        "killed" => h.killed,
        "withdrew" => h.withdrew,
        "splash" => h.splash,
        // The ally the target took the hit for, as its bodyguard.
        "guarded" => h.guarded,
    }
}

/// How spell `s` looks on the battle screen (`assets/app/battle_spellfx.js`): its damage type's
/// element (`fire`, `frost`, `lightning`, `death`, `holy`, `nature`), else its sphere's, by its first
/// promotion prerequisite (`PROMOTION_<SPHERE><tier>`: `body`, `law`, `water`, ...), a Wonder
/// outcome's own, else `arcane`.
pub fn spell_fx(d: &GameData, s: SpellType) -> String {
    let name = d.type_name(s);
    let wonder = match name {
        "SPELL_WONDER_STARFALL" => Some("starfall"),
        "SPELL_WONDER_THUNDERCLAP" => Some("lightning"),
        "SPELL_WONDER_SMITE" => Some("holy"),
        "SPELL_WONDER_BLESSING" => Some("spirit"),
        "SPELL_WONDER_SANCTUARY" => Some("law"),
        "SPELL_WONDER_DOOM" => Some("entropy"),
        "SPELL_WONDER_RENEWAL" => Some("life"),
        "SPELL_WONDER_TIME_WARP" => Some("body"),
        "SPELL_WONDER_BACKFIRE" | "SPELL_WONDER_BUTTERFLIES" => Some("chaos"),
        _ => None,
    };
    if let Some(w) = wonder {
        return w.to_string();
    }
    let info = &d.spells[s];
    let sphere = info.promotion_prereq1.map(|p| d.type_name(p).trim_start_matches("PROMOTION_").trim_end_matches(|c: char| c.is_ascii_digit()).to_lowercase());
    let element = info.damage_type.map(|t| d.type_name(t)).and_then(|t| match t {
        "DAMAGE_FIRE" => Some("fire"),
        "DAMAGE_COLD" => Some("frost"),
        "DAMAGE_LIGHTNING" => Some("lightning"),
        "DAMAGE_DEATH" | "DAMAGE_UNHOLY" => Some("death"),
        "DAMAGE_HOLY" => Some("holy"),
        "DAMAGE_POISON" => Some("nature"),
        // physical: by the sphere (Water's waves), else arcane
        _ => None,
    });
    match (element, sphere.as_deref()) {
        (Some(e), _) => e.to_string(),
        (None, Some("ice")) => "frost".to_string(),
        (None, Some("air")) => "lightning".to_string(),
        (None, Some("sun")) => "holy".to_string(),
        (None, Some(s)) if !s.is_empty() => s.to_string(),
        _ => "arcane".to_string(),
    }
}

/// A charm's or hex's numbers (`BattleCharm`): `{enemy, damage, taken, accuracy, evasion, crit,
/// speed, skip}`, its side and what it adds (percent for damage and taken, points for the rest).
fn charm_json(c: &BattleCharm) -> Json {
    crate::jobj! {
        "enemy" => c.enemy,
        "damage" => c.damage,
        "taken" => c.taken,
        "accuracy" => c.accuracy,
        "evasion" => c.evasion,
        "crit" => c.crit,
        "speed" => c.speed,
        "skip" => c.skip,
    }
}

/// An action of the battle (module comment): `kind` its action kind as fought; `fx` a spell's look
/// (`spell_fx`; the magic bolt's `arcane`); a charm or hex (a spell with no hit and no heal) its
/// `charm` (`charm_json`) and the fighters it landed on (`charmed`).
fn action_json(g: &Game, e: &Event) -> Json {
    let spell = e.spell.map(|s| SpellType::from_usize(s as usize));
    let fx = match (spell, e.kind) {
        (Some(s), _) => Some(spell_fx(g.d, s)),
        (None, ActionKind::Spell) => Some("arcane".to_string()),
        _ => None,
    };
    let charm = spell.and_then(|s| g.d.spells[s].battle_charm).filter(|_| e.hits.is_empty() && e.heal.is_none());
    crate::jobj! {
        "fx" => fx,
        "charm" => charm.as_ref().map(charm_json),
        "charmed" => idxs(&e.charmed),
        "round" => e.round,
        "pass" => e.pass,
        "actor" => e.actor,
        "kind" => kind_name(e.kind),
        "spell" => e.spell.map(|s| Json::idx(SpellType::from_usize(s as usize))),
        "target" => e.target,
        "hits" => Json::Arr(e.hits.iter().map(hit_json).collect()),
        "heal" => e.heal.map(|h| crate::jobj! { "target" => h.target, "amount" => h.amount, "r" => h.r }),
        "knocked" => e.knocked.map(|k| crate::jobj! { "unit" => k.unit, "swap" => k.swap, "from" => k.from, "to" => k.to }),
        "note" => e.note.map(|n| match n {
            Note::NoTarget => "NoTarget",
            Note::NoOneHurt => "NoOneHurt",
            Note::Held => "Held",
            Note::Skipped => "Skipped",
            Note::Ignition => "Ignition",
            Note::Bramblehide => "Bramblehide",
            Note::Mutation => "Mutation",
            Note::Recovery => "Recovery",
            Note::Frostbite => "Frostbite",
            Note::Harassed => "Harassed",
            Note::Exposed => "Exposed",
            Note::Seized => "Seized",
            Note::Wild => "Wild",
            Note::Burst => "Burst",
        }),
        // The fighters that enter the field with it (illusions cast, a fighter revived).
        "entered" => Json::Arr(e.entered.iter().map(|x| crate::jobj! { "unit" => x.unit, "lane" => x.lane, "row" => x.row, "hp" => x.hp }).collect()),
    }
}

/// An event of the opening (round 0, pass 0), `{round, pass, kind}`.
fn opening_json(kind: &str) -> Json {
    crate::jobj! { "round" => 0, "pass" => 0, "kind" => kind }
}

/// The log's events as the screens read them (module comment): `events`, what the battle shows
/// in order (the opening's units that sat out afraid and its defensive strikes, at round 0 and
/// pass 0, then every action), and `after`, what the battle did after it (XP, heals, kill
/// effects, flight, the move in). The stages, the morale rolls that passed and the battle's end
/// are the log's bookkeeping (the outcome has the end): left out. Phase 7's casts go with their
/// stage: before the battle into `events` (round 0), after it into `after`.
fn log_events(g: &Game, log: &[LogEvent]) -> (Vec<Json>, Vec<Json>) {
    let (mut events, mut after) = (Vec::new(), Vec::new());
    let mut afraid_of: Vec<(FighterIdx, FighterIdx)> = Vec::new();
    let mut post = false;
    let k = |kind: &str| crate::jobj! { "kind" => kind };
    for e in log {
        match e {
            LogEvent::Stage { stage } => post = matches!(stage, Stage::Post),
            LogEvent::Morale { unit, source, passed, .. } => {
                if !passed {
                    afraid_of.push((*unit, *source));
                }
            }
            LogEvent::SatOut { unit, why: SatOutWhy::Afraid } => {
                let actor = afraid_of.iter().rev().find(|(u, _)| u == unit).map(|&(_, s)| s);
                events.push(opening_json("Afraid").with("actor", actor).with("target", *unit));
            }
            LogEvent::DefStrike { striker, target, chance, roll, pct, dmg, .. } => {
                let hit = crate::jobj! { "target" => *target, "dmg" => *dmg, "miss" => *dmg == 0 };
                events.push(opening_json("DefStrike").with("actor", *striker).with("target", *target).with("hits", crate::jarr![hit]).with("chance", *chance).with("roll", *roll).with("pct", *pct));
            }
            LogEvent::Cast { caster, spell, targets, effect } => {
                let j = if post { k("Cast") } else { opening_json("Cast") };
                // A damaging cast's hits, as an action's (the screens fold them alike).
                let hits = match effect {
                    CastEffect::Damage(hits) => hits.iter().map(|&(b, dmg)| crate::jobj! { "target" => b, "dmg" => dmg }).collect(),
                    _ => Vec::new(),
                };
                let j = j.with("actor", *caster).with("spell", Json::idx(*spell)).with("fx", spell_fx(g.d, *spell)).with("targets", idxs(targets)).with("effect", cast_effect_json(effect)).with("hits", Json::Arr(hits));
                if post {
                    after.push(j)
                } else {
                    events.push(j)
                }
            }
            LogEvent::Action(a) => events.push(action_json(g, a)),
            LogEvent::End { .. } => {}
            LogEvent::Heal { unit, amount, source } => after.push(k("Heal").with("unit", *unit).with("amount", *amount).with("source", heal_source_json(source))),
            LogEvent::Xp { unit, amount, from } => after.push(k("Xp").with("unit", *unit).with("amount", *amount).with("from", Json::Arr(from.iter().map(xp_source_json).collect()))),
            LogEvent::KillEffect { killer, victim, kind } => after.push(k("KillEffect").with("killer", *killer).with("victim", *victim).with("effect", kill_kind_json(kind))),
            LogEvent::Flee { unit, to } => after.push(k("Flee").with("unit", *unit).with("to", plot_idx_json(g, *to))),
            LogEvent::PushBack { units, to } => after.push(k("PushBack").with("units", idxs(units)).with("to", plot_idx_json(g, *to))),
            LogEvent::MoveIn { units, city } => after.push(k("MoveIn").with("units", idxs(units)).with("city", *city)),
            // A card's building (the Thunderhead Tower): its strike before the battle, at round 0.
            LogEvent::BuildingStrike { building, hits } => {
                let hits: Vec<Json> = hits.iter().map(|&(b, dmg)| crate::jobj! { "target" => b, "dmg" => dmg }).collect();
                events.push(opening_json("Building").with("building", Json::idx(*building)).with("hits", Json::Arr(hits)));
            }
            // Sieges (docs/SIEGES.md): the side's units starving in an invested city deal `dealt_pct` damage,
            // before the battle (round 0).
            LogEvent::Starvation { units, dealt_pct } => events.push(opening_json("Starvation").with("units", idxs(units)).with("dealt_pct", *dealt_pct)),
            // An ambush (docs/ENGAGEMENTS.md, "Ambush"): its ambusher (`actor`), or the spell or the
            // building it is by, and the two defenders that swap places.
            LogEvent::Ambush { by, units } => {
                let (mut actor, mut spell, mut building) = (None, None, None);
                match by {
                    AmbushBy::Unit(b) => actor = Some(*b),
                    AmbushBy::Spell(s) => spell = Some(Json::idx(*s)),
                    AmbushBy::Building(b) => building = Some(Json::idx(*b)),
                }
                events.push(opening_json("Ambush").with("actor", actor).with("spell", spell).with("building", building).with("units", idxs(units)));
            }
            // The sea (docs/NAVAL.md, 4.7): a ship's shot from the coast before the battle, at
            // round 0.
            LogEvent::ShoreFire { ship, owner, side, hits } => {
                let hits: Vec<Json> = hits.iter().map(|&(b, dmg)| crate::jobj! { "target" => b, "dmg" => dmg }).collect();
                let side = if *side == ffh_core::engagement::Side::Attacker { "attacker" } else { "defender" };
                events.push(opening_json("ShoreFire").with("unit_type", Json::idx(*ship)).with("owner", owner.0 as i32).with("side", side).with("hits", Json::Arr(hits)));
            }
        }
    }
    (events, after)
}

/// A forecast as the screens read it: the battles played, each side's units expected to fall
/// (x100), the chances (per mille) the defenders' line is wiped out, the plot falls, the
/// attackers' line is wiped out and the attackers win (the defenders lose more HP), and per
/// fighter `b` its chance to fall and to escape (percent).
fn forecast_fields(runs: i32, [wiped, falls, repulsed, won]: [i32; 4], lost: [i32; 2], per: Vec<Json>) -> Json {
    crate::jobj! {
        "runs" => runs,
        "line_wiped_permille" => wiped,
        "plot_falls_permille" => falls,
        "attackers_wiped_permille" => repulsed,
        "attackers_win_permille" => won,
        "lost_x100" => crate::jarr![lost[0], lost[1]],
        "per" => Json::Arr(per),
    }
}

fn per_json(b: usize, fall_pct: i32, escape_pct: i32) -> Json {
    crate::jobj! { "b" => b, "fall_pct" => fall_pct, "escape_pct" => escape_pct }
}

/// The plan the attacker saw, frozen into the log.
fn forecast_json(f: &FrozenForecast) -> Json {
    let per = f.per.iter().map(|p| per_json(p.b as usize, p.fall_pct, p.escape_pct)).collect();
    forecast_fields(f.runs, [f.wiped_permille, f.falls_permille, f.repulsed_permille, f.won_permille], f.lost_x100, per)
}

// ---------------------------------------------------------------------------------------------
// Sides and summaries

/// Whether `v` may see report `r`: it fought on a side (or debug reveal).
fn visible_to(v: &Viewer, r: &BattleReport) -> bool {
    v.reveal || r.involves(v.h)
}

/// The side the viewer fought on (`None`: neither, a reveal view).
fn viewer_side(v: &Viewer, r: &BattleReport) -> Option<Side> {
    r.side_of(v.h)
}

/// A side's name for the viewer: the defended city's (the defender of a city), "Your force",
/// else "Calabim force".
fn side_label(v: &Viewer, r: &BattleReport, s: Side, player: PlayerId) -> String {
    let g = v.g;
    if s == Side::Defender {
        if let Some(c) = r.place.city.as_ref().filter(|c| c.owner == player) {
            return names::resolve_keys(g.d, &c.name).into_owned();
        }
    }
    let own = v.reveal || viewer_side(v, r) == Some(s);
    if own && player == v.h {
        "Your force".into()
    } else {
        format!("{} force", g.player_get_civilization_adjective(player))
    }
}

/// Player `player`'s leader name as the battle screens show it (their player name — custom name
/// or crusade Host name included — a wild faction's name; or `None` for the Barbarians, who have no named leader).
fn side_leader_name(g: &Game, player: PlayerId) -> Option<String> {
    (player != g.barbarian_player()).then(|| crate::view::player_name(g, player))
}

/// Report `r`'s summary as the viewer may see it (the battle lists, the toasts, the command's
/// reply): where, when, the sides (player, civilization, leader, leader name, label, slots, lanes,
/// committed, sat out, fallen by type, escaped, standing), the outcome, and whether its log is kept.
pub fn summary_json(v: &Viewer, r: &BattleReport) -> Json {
    let g = v.g;
    let me = viewer_side(v, r);
    let sides = [Side::Attacker, Side::Defender].map(|s| {
        let side = &r.sides[side_ix(s)];
        let player = side.player;
        crate::jobj! {
            "player" => player,
            "civ" => Json::opt_idx(g.player_get_civilization_type(player)),
            "leader" => Json::opt_idx(g.player_get_leader_type(player)),
            "leader_name" => side_leader_name(g, player),
            "label" => side_label(v, r, s, player),
            "slots" => side.slots,
            "lanes" => side.lanes,
            "used" => side.used,
            "committed" => side.committed,
            "sat_out" => side.sat_out,
            "lost" => side.fallen,
            "lost_types" => Json::Arr(side.lost.iter().map(|&(t, n)| crate::jarr![Json::idx(t), n]).collect()),
            "escaped" => side.escaped,
            "standing" => side.standing,
            // The sea (docs/NAVAL.md, 4.7): the side's ships that fired from the coast, each
            // `[unit_type, damage (centi-HP)]`, in firing order.
            "shore" => Json::Arr(side.shore.iter().map(|&(t, dmg)| crate::jarr![Json::idx(t), dmg]).collect()),
        }
    });
    let (fx, fy) = g.map.xy(r.from);
    crate::jobj! {
        "id" => r.id,
        "turn" => r.turn,
        "x" => r.place.x,
        "y" => r.place.y,
        "from" => plot_json(fx, fy),
        "place" => r.place.city.as_ref().map(|c| names::resolve_keys(g.d, &c.name).into_owned()),
        "city" => r.place.city.as_ref().map(|c| c.id),
        "viewer_side" => me.map(side_ix),
        "result" => result_name(r.outcome.result),
        "rounds" => r.outcome.rounds,
        "plot_taken" => r.outcome.plot_taken,
        "city_captured" => r.outcome.city_captured,
        "defenders_left" => r.outcome.defenders_left,
        "pushed" => r.outcome.pushed,
        // Each side's HP lost (centi-HP, attacker first) and the loser's side index (null: the
        // same).
        "hp_lost" => crate::jarr![r.outcome.hp_lost[0], r.outcome.hp_lost[1]],
        "loser" => r.outcome.loser.map(side_ix),
        "decided_by" => r.outcome.decided_by.name(),
        "has_log" => r.log.is_some(),
        "sides" => Json::Arr(sides.into_iter().collect()),
    }
}

/// [`summary_json`] of report `id`, or null when it is not kept or not the viewer's.
pub fn summary_by_id(v: &Viewer, id: u32) -> Json {
    v.g.battle_report(id).filter(|r| visible_to(v, r)).map_or(Json::Null, |r| summary_json(v, r))
}

/// The viewer's kept reports from game turn `from` on, newest first.
pub fn reports_since<'g>(v: &Viewer<'g>, from: i32) -> Vec<&'g BattleReport> {
    let g: &'g Game = v.g;
    g.battle_reports.iter().rev().filter(|r| r.turn >= from && visible_to(v, r)).collect()
}

/// The viewer's kept reports from game turn `from` on, newest first (summaries).
pub fn summaries_since(v: &Viewer, from: i32) -> Vec<Json> {
    reports_since(v, from).into_iter().map(|r| summary_json(v, r)).collect()
}

/// One line for people (the turn report's, `text`): "battle #12 at Strages: held; 2 fell, 5 of
/// theirs fell".
pub fn report_line(v: &Viewer, r: &BattleReport) -> String {
    let g = v.g;
    let place = r.place.city.as_ref().map_or_else(|| format!("({}, {})", r.place.x, r.place.y), |c| names::resolve_keys(g.d, &c.name).into_owned());
    let me = viewer_side(v, r).unwrap_or(Side::Attacker);
    let outcome = match (me, r.outcome.result) {
        (Side::Attacker, EngageResult::Taken) if r.outcome.city_captured.is_some() => "the city taken",
        (Side::Attacker, EngageResult::Taken) if r.outcome.pushed > 0 => "they were pushed back, the tile taken",
        (Side::Attacker, EngageResult::Taken) => "the tile taken",
        (Side::Attacker, EngageResult::Cleared) if r.outcome.defenders_left == 0 => "no defender left, but the battle not won: the tile holds",
        (Side::Attacker, EngageResult::Cleared) => "their line broken, the tile holds",
        (Side::Attacker, EngageResult::Repulsed) => "repulsed",
        (Side::Attacker, EngageResult::Held) => "their line held",
        (Side::Defender, EngageResult::Taken) if r.outcome.pushed > 0 => "pushed back",
        (Side::Defender, EngageResult::Taken) => "overrun",
        (Side::Defender, EngageResult::Cleared) if r.outcome.defenders_left == 0 => "no defender left, but the battle not lost: the tile held",
        (Side::Defender, EngageResult::Cleared) => "our line broken, the tile held",
        (Side::Defender, EngageResult::Repulsed) => "they were driven off",
        (Side::Defender, EngageResult::Held) => "held",
    };
    let (mine, theirs) = (&r.sides[side_ix(me)], &r.sides[side_ix(me.other())]);
    let verdict = match r.outcome.loser {
        Some(l) if l == me => "lost",
        Some(_) => "won",
        None => "drawn",
    };
    // The rule that found the loser (all fallen, more fallen, more HP lost).
    let by = match r.outcome.decided_by {
        ffh_core::engagement::report::DecidedBy::Wiped => "all of a side fell".to_string(),
        ffh_core::engagement::report::DecidedBy::Deaths => format!("{} fell to {}", mine.fallen, theirs.fallen),
        _ => format!("{} HP lost to {}", (r.outcome.hp_lost[side_ix(me)] + 50) / 100, (r.outcome.hp_lost[side_ix(me.other())] + 50) / 100),
    };
    format!("battle #{} at {place}: {verdict} ({by}), {outcome}; {} fell, {} of theirs fell", r.id, mine.fallen, theirs.fallen)
}

/// `battle_reports`: the viewer's kept reports, newest first.
pub fn battle_reports(v: &Viewer) -> Json {
    crate::jobj! { "reports" => Json::Arr(summaries_since(v, i32::MIN)) }
}

/// The view's `battles`: the viewer's reports of this game turn and the previous one: what the
/// map's markers, the toasts and the combat flash read.
pub fn recent(v: &Viewer) -> Json {
    Json::Arr(summaries_since(v, v.g.game_turn() - 1))
}

// ---------------------------------------------------------------------------------------------
// The battle log

/// `battle_log {id}`: report `id` with its log as the battle screens read it (module comment).
/// `gone` when the report is not kept, is not the viewer's, or has lost its log (older reports
/// keep their summary only: `battle_reports` says `has_log`).
pub fn battle_log(v: &Viewer, id: u32) -> Result<Json, QueryErr> {
    let g = v.g;
    let r = g.battle_report(id).filter(|r| visible_to(v, r)).ok_or(QueryErr::Gone)?;
    let log = r.log.as_deref().ok_or(QueryErr::Gone)?;
    let me = viewer_side(v, r);
    let sides = [Side::Attacker, Side::Defender].map(|s| {
        let side = &r.sides[side_ix(s)];
        let player = side.player;
        crate::jobj! {
            "player" => player,
            "civ" => Json::opt_idx(g.player_get_civilization_type(player)),
            "leader" => Json::opt_idx(g.player_get_leader_type(player)),
            "leader_name" => side_leader_name(g, player),
            "label" => side_label(v, r, s, player),
            "lanes" => log.lanes[side_ix(s)],
            "ordered" => log.ordered[side_ix(s)],
        }
    });
    let fighters: Vec<Json> = log.fighters.iter().enumerate().map(|(b, f)| fighter_json(g, b, &log.fighters, f.owner, false)).collect();
    let moved_in = log.events.iter().find_map(|e| match e {
        LogEvent::MoveIn { units, .. } => Some(idxs(units)),
        _ => None,
    });
    let down = log.events.iter().find_map(|e| match e {
        LogEvent::End { down, .. } => Some(*down),
        _ => None,
    });
    let (events, after) = log_events(g, &log.events);
    let o = &r.outcome;
    // Each side's line: of the units in it, those that sat out, fell, escaped and stand.
    let line = r.sides.iter().map(|s| crate::jobj! { "committed" => s.committed, "sat_out" => s.sat_out, "fallen" => s.fallen, "escaped" => s.escaped, "standing" => s.standing });
    Ok(crate::jobj! {
        "v" => LOG_VERSION,
        "id" => r.id,
        "turn" => r.turn,
        "viewer_side" => me.map(side_ix),
        "plot" => plot_snap_json(g.d, &r.place),
        "from" => plot_now(v, r.from, false),
        "ground" => ground_json(&log.ground, &log.rules),
        "params" => params_json(g.d),
        "slots" => Json::Arr(log.slots.iter().map(side_slots_json).collect()),
        "lanes" => crate::jarr![log.lanes[0], log.lanes[1]],
        "sides" => Json::Arr(sides.into_iter().collect()),
        "fighters" => Json::Arr(fighters),
        "pairs" => Json::Arr(log.pairs.iter().map(pair_json).collect()),
        "events" => Json::Arr(events),
        "after" => Json::Arr(after),
        "forecast" => log.forecast.as_ref().map(forecast_json),
        "outcome" => crate::jobj! {
            "result" => result_name(o.result),
            "rounds" => o.rounds,
            "plot_taken" => o.plot_taken,
            "city_captured" => o.city_captured,
            "moved_in" => moved_in.unwrap_or_else(Json::arr),
            "defenders_left" => o.defenders_left,
            "pushed" => o.pushed,
            // Each side's HP lost (centi-HP) and the loser's side index (null: the same).
            "hp_lost" => crate::jarr![o.hp_lost[0], o.hp_lost[1]],
            "loser" => o.loser.map(side_ix),
            // How the loser was found, a line each (docs/PLAY_DESIGN.md 4.9).
            "decided_by" => o.decided_by.name(),
            "calc" => Json::Arr(r.verdict_calc().into_iter().map(Json::from).collect()),
            "lines_down" => down.map(|d| crate::jarr![d[0], d[1]]),
            "sides" => Json::Arr(line.collect()),
        },
        "summary" => summary_json(v, r),
    })
}

// ---------------------------------------------------------------------------------------------
// The plan of an attack

/// The attacking plot of `by`.
fn attack_origin(v: &Viewer, by: &EngageBy) -> Result<PlotIdx, QueryErr> {
    let g = v.g;
    match by {
        EngageBy::Army(a) => match g.armies.get(*a) {
            None => Err(QueryErr::Gone),
            Some(army) if army.owner != v.h => Err(QueryErr::NotOwner),
            Some(_) => g.army_plot(*a).ok_or_else(|| invalid("the group is not on the map")),
        },
        EngageBy::Units(units) => {
            crate::view::units::check_selection(v, units)?;
            Ok(g.unit_plot(units[0]))
        }
        EngageBy::From(x, y) => crate::view::map::plot_at(v, *x, *y),
    }
}

/// `engage_preview`: the plan of an attack on `to` by `by` with `squad` (else the strongest squad
/// that can attack; docs/ENGAGEMENTS.md, "Squads"). Pure. A plot the viewer does not see, or one
/// not next to the attackers, has no plan: the reply is its `errors` (and `declare_war`) alone, so
/// the query tells no more of the fog than the `combat` query does (G5); so has an attack the
/// rules refuse (nobody can attack there). A squad that cannot attack there gets the plan of the
/// strongest squad with no forecast (`forecast` null) and why in `errors`.
pub fn engage_preview(v: &Viewer, by: &EngageBy, to: (i32, i32), squad: Option<SquadId>) -> Result<Json, QueryErr> {
    let g = v.g;
    let h = v.h;
    let from = attack_origin(v, by)?;
    let dest = crate::view::map::plot_at(v, to.0, to.1)?;
    let mut errors: Vec<String> = Vec::new();
    let ((fx, fy), (tx, ty)) = (g.map.xy(from), g.map.xy(dest));
    if g.step_distance(fx, fy, tx, ty) != 1 {
        errors.push("an attack is on a tile next to the attackers".into());
    }
    if !v.plot_visible(dest) {
        errors.push("you cannot see that tile".into());
    }
    // Card: False Colours (docs/CARDS.md): an attack under false colours asks no question; its
    // defenders are the units of the civ at peace there.
    let colours = g.player_false_colours_team(h, from, dest);
    let rival = g.map.plots[from].units.iter().filter(|&&u| g.units[u].owner == h).find_map(|&u| g.unit_get_declare_war_move(u, dest)).filter(|_| colours.is_none());
    let err_reply = |errors: Vec<String>| crate::jobj! { "declare_war" => rival, "errors" => Json::Arr(errors.into_iter().map(Json::from).collect()) };
    if !errors.is_empty() {
        return Ok(err_reply(errors));
    }
    let war = rival.or(colours).map_or(WarTest::AtWar, WarTest::DeclareWar);
    let inp = PreviewInput { player: h, from, to: dest, squad, war };
    let (pv, refused) = match g.engage_preview(&inp) {
        Ok(pv) => (pv, None),
        Err(e) if squad.is_some() => match g.engage_preview(&PreviewInput { squad: None, ..inp }) {
            Ok(pv) => (pv, Some(e)),
            Err(_) => return Ok(err_reply(vec![e.to_string()])),
        },
        Err(e) => return Ok(err_reply(vec![e.to_string()])),
    };
    let ctx = HitCtx::new(from, dest);
    let in_city = g.plot_is_city(dest, false, None);

    // The fighters: the pool (side 0), then the defenders seen (side 1), each in its cell when
    // its formation places it.
    let cell = |f: &[Place], u: UnitId| f.iter().find(|p| p.unit == u).map(|p| (p.lane, p.row));
    let mut units: Vec<(UnitId, Side)> = pv.pool.iter().map(|&u| (u, Side::Attacker)).collect();
    units.extend(pv.defenders.iter().map(|&u| (u, Side::Defender)));
    let fighters: Vec<LogFighter> = units
        .iter()
        .map(|&(u, side)| {
            let place = if side == Side::Attacker { cell(&pv.formation, u) } else { cell(&pv.def_formation, u) };
            plan_fighter(g, u, side, place, in_city, &ctx)
        })
        .collect();
    let b_of = |u: UnitId, side: Side| units.iter().position(|&x| x == (u, side));
    let bs = |list: &[UnitId], side: Side| Json::Arr(list.iter().filter_map(|&u| b_of(u, side)).map(Json::from).collect());
    let fighters_json: Vec<Json> = fighters
        .iter()
        .enumerate()
        .map(|(b, f)| fighter_json(g, b, &fighters, if f.side == Side::Attacker || v.reveal { f.owner } else { g.units[f.unit].owner }, true))
        .collect();
    let def_player = match g.map.plots[dest].plot_city.filter(|&c| g.cities.contains(c) && v.city_revealed(c)) {
        Some(c) => g.cities[c].owner,
        None => pv.defenders.first().map_or(h, |&u| g.units[u].owner),
    };
    let def_label = match g.map.plots[dest].plot_city.filter(|&c| g.cities.contains(c) && v.city_revealed(c)) {
        Some(c) => city_name(g, c),
        None => format!("{} force", g.player_get_civilization_adjective(def_player)),
    };
    let sides = crate::jarr![
        crate::jobj! { "player" => h, "civ" => Json::opt_idx(g.player_get_civilization_type(h)), "leader" => Json::opt_idx(g.player_get_leader_type(h)), "leader_name" => side_leader_name(g, h), "label" => "Your force", "lanes" => pv.lanes[0] },
        crate::jobj! { "player" => def_player, "civ" => Json::opt_idx(g.player_get_civilization_type(def_player)), "leader" => Json::opt_idx(g.player_get_leader_type(def_player)), "leader_name" => side_leader_name(g, def_player), "label" => def_label, "lanes" => pv.lanes[1] },
    ];
    // The forecast, its fighters by index (none for a refused formation: the plan is the auto
    // formation's, not the one asked for).
    let fc = &pv.forecast;
    let per: Vec<Json> = fc.per.iter().filter_map(|p| Some(per_json(b_of(p.unit, p.side)?, p.fall_pct, p.escape_pct))).collect();
    let forecast = refused.is_none().then(|| {
        forecast_fields(fc.runs, [fc.wiped_permille, fc.falls_permille, fc.repulsed_permille, fc.won_permille], fc.lost_x100, per).with("escaped_x100", crate::jarr![fc.escaped_x100[0], fc.escaped_x100[1]])
    });
    // The units the battle calls (docs/ENGAGEMENTS.md, "Summons"): made for the battle, so no
    // fighter of the plan; each with its caster (`b`), its cell and its forecast.
    let summons = Json::Arr(
        pv.summons
            .iter()
            .map(|s| {
                crate::jobj! {
                    "caster" => b_of(s.caster, s.side),
                    "unit_type" => Json::idx(s.unit_type),
                    "spell" => Json::opt_idx(s.spell),
                    "on_kill" => s.spell.is_none(),
                    "side" => side_ix(s.side),
                    "lane" => s.lane,
                    "row" => s.row,
                    "hp" => s.hp,
                    "max_hp" => s.max_hp,
                    "a_x100" => s.a,
                    "fall_pct" => s.fall_pct,
                }
            })
            .collect(),
    );
    let crossing = g.plot_is_river_crossing(from, g.direction_xy_plots(from, dest));
    // Only name heroes who are visible participants. Power is the resolver's own ranking: the
    // client offers one choice per army.
    let leader = |line: &[Place]| line.iter().map(|p| p.unit).filter(|&u| g.unit_is_hero(u)).min();
    Ok(crate::jobj! {
        "plot" => plot_now(v, dest, crossing),
        "from" => plot_now(v, from, false),
        "ground" => ground_json(&pv.ground, &pv.rules),
        "params" => params_json(g.d),
        "slots" => Json::Arr(pv.slots.sides.iter().map(side_slots_json).collect()),
        "lanes" => crate::jarr![pv.lanes[0], pv.lanes[1]],
        "sides" => sides,
        "fighters" => Json::Arr(fighters_json),
        "formation" => formation_json(&pv.formation),
        "auto_formation" => formation_json(&pv.auto),
        // The attacker's squads that can attack, the one this plan fights with (an index), and the
        // defenders' squad that answers it (docs/ENGAGEMENTS.md, "Squads").
        "squads" => Json::Arr(pv.squads.iter().map(|s| crate::jobj! {
            "squad" => s.squad,
            "number" => s.number,
            "body" => squad_body_label(g, s.body),
            "army" => match s.body { ffh_core::army::SquadBody::Army(a) => Some(a), _ => None },
            "hero" => leader(&s.places),
            "power" => g.engage_formation_power(&s.places, Side::Attacker, &ctx),
            "dealt" => s.squad.is_some_and(|sq| g.squad_is_dealt(sq)) || matches!(s.body, ffh_core::army::SquadBody::Army(a) if g.army_squads_dealt(a)),
            "formation" => formation_json(&s.places),
        }).collect()),
        "squad" => pv.squad,
        "def_squad" => crate::jobj! {
            "squad" => pv.def_squad, "number" => pv.def_squad_number, "hero" => leader(&pv.def_formation),
            "dealt" => pv.def_squad.is_some_and(|s| g.squad_is_dealt(s)),
        },
        "reserve" => bs(&pv.reserve, Side::Attacker),
        "def_formation" => formation_json(&pv.def_formation),
        "def_reserve" => bs(&pv.def_reserve, Side::Defender),
        "summons" => summons,
        // Sieges (docs/SIEGES.md): the fighters (`b`) starving in an invested city and the percent change
        // of the damage they deal (the forecast counts it).
        "starving" => Json::Arr(pv.starving.iter().filter_map(|&(u, pct)| {
            let b = b_of(u, Side::Attacker).or_else(|| b_of(u, Side::Defender))?;
            Some(crate::jobj! { "b" => b, "pct" => pct })
        }).collect()),
        // The sea (docs/NAVAL.md, 4.7): the ships the human sees that would fire from the coast
        // before round 1, each `{side (0 attacker, 1 defender), unit, unit_type, owner, a_x100}`
        // (the forecast counts every one), and how many it does not see.
        "shore" => Json::Arr(pv.shore.iter().filter(|s| v.unit_visible(s.unit)).map(|s| crate::jobj! {
            "side" => side_ix(s.side), "unit" => s.unit, "unit_type" => Json::idx(g.units[s.unit].unit_type), "owner" => g.units[s.unit].owner, "a_x100" => s.a,
        }).collect()),
        "shore_unseen" => pv.shore.iter().filter(|s| !v.unit_visible(s.unit)).count() as i64,
        "forecast" => forecast,
        // An assault (docs/ENGAGEMENTS.md): on a city, which battle of the attacking squad's
        // assault this attack would be and the most a turn (`ENGAGEMENT_ASSAULT_BATTLES`); null
        // elsewhere and for a refused squad.
        "assault" => pv.assault.filter(|_| refused.is_none()).map(|(n, m)| crate::jobj! {
            "battle" => n,
            "of" => m,
            "text" => crate::view::help::txt(g.d, "TXT_KEY_ENGAGE_ASSAULT_RULE", &[crate::view::help::Arg::N(m)]),
        }),
        // An ambush (engagement/ambush.rs): the keyword's reminders, else null; and the guards that
        // desert as the attack begins (ffh_core::council).
        "ambush" => if pv.ambush { crate::view::keywords::reminders(g.d, g.d.ty::<KeywordType>("KEYWORD_AMBUSH")) } else { Json::Null },
        "deserters" => pv.deserters,
        "declare_war" => rival,
        // Trade (docs/TRADE.md, section 9): what killing the caravans there would bring.
        "plunder" => crate::view::trade::attack_plunder(v, dest),
        "errors" => Json::Arr(refused.into_iter().map(Json::from).collect()),
    })
}

// ---------------------------------------------------------------------------------------------
// The `combat` query and the view's fields under engagements

/// The `combat` query under engagements, for an attack of `units` (land units) on `plot` (land),
/// given the duel's reply `j`: when the plot holds a defender the attack would meet (a
/// declare-war attack tests the teams it would fight), `engagement: true`, `pool` and
/// `defenders` (their sizes), `declare_war_team` and `on_arrival`:
/// - an attack the selection can launch now (the plot is next to it and some unit on its plot
///   can attack the plot now: [`Game::engage_attackers`]): `on_arrival: false`, `valid: true`,
///   `pool` the pool on the selection's plot (its other units there count: the garrison, other
///   armies);
/// - else (a go-to that ends in an attack, units that have used their moves or their attack):
///   `on_arrival: true`, the duel's `valid` and odds kept, `pool` the selected units that could
///   fight there once they can attack it ([`could_engage`]); the battle is fought from the plot
///   the attack is launched from, with whatever stands there then.
///
/// The duel's odds and strengths stay beside them (the plan's forecast is `engage_preview`'s).
/// With no defender there the attack is today's (it captures non-combatants): the duel's reply
/// unchanged.
pub fn combat_fields(v: &Viewer, units: &[UnitId], plot: PlotIdx, mut j: Json) -> Json {
    let g = v.g;
    if !v.plot_visible(plot) {
        return j;
    }
    let from = g.unit_plot(units[0]);
    let ((fx, fy), (tx, ty)) = (g.map.xy(from), g.map.xy(plot));
    // Card: False Colours (docs/CARDS.md): as in `engage_preview`.
    let colours = g.player_false_colours_team(v.h, from, plot);
    let rival = units.iter().find_map(|&u| g.unit_get_declare_war_move(u, plot)).filter(|_| colours.is_none());
    let war = rival.or(colours).map_or(WarTest::AtWar, WarTest::DeclareWar);
    let pool = if g.step_distance(fx, fy, tx, ty) == 1 { g.engage_attackers(v.h, from, plot, war) } else { Vec::new() };
    let now = !pool.is_empty();
    let force: Vec<UnitId> = if now { pool } else { units.iter().copied().filter(|&u| could_engage(g, u, plot)).collect() };
    let defenders = g.engage_defenders(plot, v.h, if force.is_empty() { units } else { &force }, war);
    if defenders.is_empty() {
        return j;
    }
    j.set("engagement", true);
    if now {
        j.set("valid", true);
    }
    j.set("on_arrival", !now);
    j.set("pool", force.len());
    j.set("defenders", defenders.len());
    j.set("declare_war_team", rival);
    j
}

/// Whether unit `u` could fight in an attack on `plot` once it is next to it and can attack:
/// [`Game::unit_can_engage`]'s tests but the place, the moves and the attacks left (a land unit
/// on a land plot, able to attack, not a missile).
fn could_engage(g: &Game, u: UnitId, plot: PlotIdx) -> bool {
    g.engage_applies(u, plot) && !g.unit_is_suicide(u) && g.unit_can_attack(u)
}

/// A unit's engagement fields (the view's units, under engagements): its battle sheet as the unit
/// card reads it (`view::unit_card`): what it does from each row and its rank preference (the rows
/// front 0, middle 1, rear 2 in the order the auto formation tries them), its A before the bonuses
/// of a plot it attacks (its own percentages: as it hits back), its Dv where it stands, both x100,
/// its max HP, its speed before first strikes, its dodge and crit bonus, whether it is large, and
/// each row's hits against the reference defences. Nothing for a sea or air unit.
pub fn unit_fields(g: &Game, u: UnitId, j: &mut Json) {
    if !g.unit_engages_on_land(u) {
        return;
    }
    let Some(at) = g.unit_plot_opt(u) else { return };
    crate::view::unit_card::write(g.d, &crate::view::unit_card::Sheet::of_unit(g, u, at), j);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_term_source_has_a_name() {
        let srcs = [
            TermSource::Own,
            TermSource::Promotion(PromotionType::from_usize(0)),
            TermSource::Hills,
            TermSource::VsUnitCombat(UnitCombatType::from_usize(0)),
            TermSource::Improvement(ImprovementType::from_usize(0)),
            TermSource::RangeDefense,
        ];
        for s in srcs {
            let j = term_json(&Term { src: s, pct: 5 });
            assert!(j.get("src").and_then(Json::as_str).is_some_and(|n| !n.is_empty()));
            assert_eq!(j.get("pct").and_then(Json::as_i64), Some(5));
        }
    }

    /// A stat goes to the screens as the engine has it: its base and terms, its total.
    #[test]
    fn a_stat_shows_its_base_and_total() {
        let j = stat_json(&Stat { base_x100: 440, terms: Vec::new(), total_x100: 528 });
        assert_eq!(j.get("base_x100").and_then(Json::as_i64), Some(440));
        assert_eq!(j.get("total_x100").and_then(Json::as_i64), Some(528));
        assert!(j.get("role_pct").is_none());
    }

    /// A plot the viewer has not revealed tells nothing of itself (the plan's and the log's
    /// plots): no terrain, feature or hills; a revealed one shows its terrain.
    #[test]
    fn an_unrevealed_plot_shows_no_terrain() {
        let d = ffh_data::global();
        let mut g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        g.game_init();
        let h = PlayerId(0);
        let team = g.players[h].team;
        let hidden = g.map.plot_ids().find(|&p| !g.map.plots[p].revealed[team] && g.map.plots[p].terrain_type.is_some()).expect("an unrevealed plot");
        let v = Viewer::new(&g, h, false);
        let j = plot_now(&v, hidden, false);
        assert!(j.get("terrain").is_some_and(Json::is_null), "{j:?}");
        assert!(j.get("feature").is_some_and(Json::is_null), "{j:?}");
        assert_eq!(j.get("hills").and_then(Json::as_bool), Some(false));
        assert!(plot_now(&Viewer::new(&g, h, true), hidden, false).get("terrain").and_then(Json::as_i64).is_some(), "debug reveal shows it");
        g.map.plots[hidden].revealed[team] = true;
        let v = Viewer::new(&g, h, false);
        assert!(plot_now(&v, hidden, false).get("terrain").and_then(Json::as_i64).is_some(), "once revealed");
    }

    /// The log's events as the screens read them, from a hand-built log with every event of the
    /// opening and after: an afraid unit's actor is the Fear unit of its failed roll (not of
    /// another unit's, nor of its passed one); a defensive strike that did no harm is a miss; a
    /// cast before the battle goes to `events` at round 0, one after it to `after`; the stages,
    /// the passed roll and the end stay out.
    #[test]
    fn the_log_events_map_the_opening_and_after() {
        use ffh_core::engagement::formation::{Heal, Knock};
        let d = ffh_data::global();
        let g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        let spell = SpellType::from_usize(0);
        let action = Event {
            round: 1,
            pass: 2,
            actor: 0,
            kind: ActionKind::Strike,
            spell: None,
            target: Some(3),
            hits: vec![Hit { target: 3, dmg: 1800, expected: 2000, r: 90, crit: true, miss: false, killed: false, withdrew: false, splash: false, guarded: None }],
            heal: None,
            knocked: Some(Knock { unit: 3, swap: Some(4), from: 0, to: 1 }),
            note: None,
            entered: vec![],
            charmed: vec![],
        };
        let heal = Event { round: 2, pass: 1, actor: 4, kind: ActionKind::Heal, spell: None, target: Some(0), hits: Vec::new(), heal: Some(Heal { target: 0, amount: 900, r: 110 }), knocked: None, note: None, entered: vec![], charmed: vec![] };
        let log = vec![
            LogEvent::Stage { stage: Stage::PreBattle },
            LogEvent::Cast { caster: 4, spell, targets: vec![0, 1], effect: CastEffect::Damage(vec![(0, 500), (1, 700)]) },
            LogEvent::Stage { stage: Stage::Morale },
            LogEvent::Morale { unit: 1, source: 5, chance: 20, roll: 30, passed: true },
            LogEvent::Morale { unit: 2, source: 6, chance: 20, roll: 10, passed: false },
            LogEvent::SatOut { unit: 2, why: SatOutWhy::Afraid },
            LogEvent::Morale { unit: 1, source: 7, chance: 20, roll: 5, passed: false },
            LogEvent::SatOut { unit: 1, why: SatOutWhy::Afraid },
            LogEvent::Stage { stage: Stage::Opening },
            LogEvent::DefStrike { striker: 5, target: 0, rolled: 1, chance: 30, roll: 40, pct: 10, dmg: 0 },
            LogEvent::DefStrike { striker: 6, target: 0, rolled: 2, chance: 30, roll: 10, pct: 10, dmg: 1200 },
            LogEvent::Stage { stage: Stage::Battle },
            LogEvent::Action(action),
            LogEvent::Action(heal),
            LogEvent::End { rounds: 3, down: [false, true] },
            LogEvent::Stage { stage: Stage::Post },
            LogEvent::Cast { caster: 4, spell, targets: vec![4], effect: CastEffect::Mod { a_pct: 10, dv_pct: 0 } },
            LogEvent::Xp { unit: 0, amount: 3, from: vec![XpSource::Kill { victim: 3, share_permille: 1000 }, XpSource::DefStrike] },
        ];
        let (events, after) = log_events(&g, &log);
        let int = |j: &Json, k: &str| j.get(k).and_then(Json::as_i64);
        let str_ = |j: &Json, k: &str| j.get(k).and_then(Json::as_str).map(str::to_owned);
        let kinds: Vec<String> = events.iter().map(|e| str_(e, "kind").unwrap()).collect();
        assert_eq!(kinds, ["Cast", "Afraid", "Afraid", "DefStrike", "DefStrike", "Strike", "Heal"], "{events:?}");
        // the cast before the battle: round 0, pass 0, its damage as hits
        let cast = &events[0];
        assert_eq!((int(cast, "round"), int(cast, "pass"), int(cast, "actor")), (Some(0), Some(0), Some(4)));
        assert_eq!(cast.get("hits").and_then(Json::as_arr).map(<[Json]>::len), Some(2));
        assert_eq!(int(&cast.get("hits").unwrap().as_arr().unwrap()[1], "dmg"), Some(700));
        // the afraid units, each with the Fear unit of its own failed roll
        assert_eq!((int(&events[1], "actor"), int(&events[1], "target")), (Some(6), Some(2)));
        assert_eq!((int(&events[2], "actor"), int(&events[2], "target")), (Some(7), Some(1)));
        assert_eq!((int(&events[1], "round"), int(&events[1], "pass")), (Some(0), Some(0)));
        // the defensive strikes: the harmless one a miss, the other its damage
        let strike = |e: &Json| {
            let h = &e.get("hits").and_then(Json::as_arr).unwrap()[0];
            (int(e, "actor"), int(e, "target"), int(h, "target"), int(h, "dmg"), h.get("miss").and_then(Json::as_bool))
        };
        assert_eq!(strike(&events[3]), (Some(5), Some(0), Some(0), Some(0), Some(true)));
        assert_eq!(strike(&events[4]), (Some(6), Some(0), Some(0), Some(1200), Some(false)));
        assert_eq!((int(&events[4], "chance"), int(&events[4], "roll"), int(&events[4], "pct")), (Some(30), Some(10), Some(10)));
        // the action as fought
        let a = &events[5];
        assert_eq!((int(a, "round"), int(a, "pass"), int(a, "actor"), int(a, "target")), (Some(1), Some(2), Some(0), Some(3)));
        let hit = &a.get("hits").and_then(Json::as_arr).unwrap()[0];
        assert_eq!((int(hit, "dmg"), hit.get("crit").and_then(Json::as_bool), hit.get("miss").and_then(Json::as_bool)), (Some(1800), Some(true), Some(false)));
        assert_eq!(a.get("knocked").map(|k| (int(k, "unit"), int(k, "from"), int(k, "to"))), Some((Some(3), Some(0), Some(1))));
        assert!(a.get("heal").is_some_and(Json::is_null) && a.get("note").is_some_and(Json::is_null), "{a:?}");
        let h = &events[6];
        assert_eq!(h.get("heal").map(|x| (int(x, "target"), int(x, "amount"), int(x, "r"))), Some((Some(0), Some(900), Some(110))));
        assert_eq!(h.get("hits").and_then(Json::as_arr).map(<[Json]>::len), Some(0));
        // after the battle: the cast (no round), then the XP
        let kinds: Vec<String> = after.iter().map(|e| str_(e, "kind").unwrap()).collect();
        assert_eq!(kinds, ["Cast", "Xp"], "{after:?}");
        assert!(after[0].get("round").is_none(), "{:?}", after[0]);
        assert_eq!(after[0].get("effect").and_then(|e| str_(e, "kind")).as_deref(), Some("Mod"));
        assert_eq!((int(&after[1], "unit"), int(&after[1], "amount")), (Some(0), Some(3)));
        assert_eq!(after[1].get("from").and_then(Json::as_arr).map(<[Json]>::len), Some(2));
    }

    /// An ambush is an event of the opening: its ambusher, or the spell or the building, and the pair.
    #[test]
    fn an_ambush_is_an_event_of_the_opening() {
        let d = ffh_data::global();
        let g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        let by = [AmbushBy::Unit(1), AmbushBy::Spell(SpellType(3)), AmbushBy::Building(BuildingType(4))];
        let log: Vec<LogEvent> = by.into_iter().map(|by| LogEvent::Ambush { by, units: [5, 7] }).collect();
        let (events, after) = log_events(&g, &log);
        assert!(after.is_empty());
        let of = |e: &Json| ["round", "pass", "actor", "spell", "building"].map(|k| e.get(k).and_then(Json::as_i64));
        assert_eq!(events.iter().map(of).collect::<Vec<_>>(), [[Some(0), Some(0), Some(1), None, None], [Some(0), Some(0), None, Some(3), None], [Some(0), Some(0), None, None, Some(4)]]);
        for e in &events {
            assert_eq!(e.get("kind").and_then(Json::as_str), Some("Ambush"));
            let units: Vec<_> = e.get("units").and_then(Json::as_arr).unwrap().iter().map(Json::as_i64).collect();
            assert_eq!(units, [Some(5), Some(7)]);
        }
    }

    /// Sieges (docs/SIEGES.md): a starving side's line is an event of the opening, at round 0,
    /// with its fighters and the damage they deal.
    #[test]
    fn a_starvation_line_is_an_event_of_the_opening() {
        let d = ffh_data::global();
        let g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
        let (events, after) = log_events(&g, &[LogEvent::Stage { stage: Stage::PreBattle }, LogEvent::Starvation { units: vec![0, 2], dealt_pct: -25 }]);
        assert!(after.is_empty());
        assert_eq!(events.len(), 1, "{events:?}");
        let e = &events[0];
        assert_eq!(e.get("kind").and_then(Json::as_str), Some("Starvation"));
        assert_eq!((e.get("round").and_then(Json::as_i64), e.get("pass").and_then(Json::as_i64)), (Some(0), Some(0)));
        assert_eq!(e.get("units").and_then(Json::as_arr).map(|u| u.iter().filter_map(Json::as_i64).collect::<Vec<_>>()), Some(vec![0, 2]));
        assert_eq!(e.get("dealt_pct").and_then(Json::as_i64), Some(-25));
    }

    /// The help's engagement wording goes to the units and promotions with the abilities it
    /// explains, and only to them.
    #[test]
    fn the_combat_abilities_get_their_engagement_wording() {
        let d = ffh_data::global();
        let unit = |n: &str| crate::view::help::engagement_notes(d, "UnitType", d.t::<UnitType>(n).idx());
        let promo = |n: &str| crate::view::help::engagement_notes(d, "PromotionType", d.t::<PromotionType>(n).idx());
        assert!(unit("UNIT_HORSEMAN").is_some_and(|t| t.contains("Withdrawal is rolled when a hit would kill it")), "{:?}", unit("UNIT_HORSEMAN"));
        assert_eq!(unit("UNIT_WARRIOR"), None);
        assert!(promo("PROMOTION_DRILL1").is_some_and(|t| t.contains("First strikes are speed")));
        assert!(promo("PROMOTION_BLITZ").is_some_and(|t| t.contains("one more battle")));
        assert_eq!(crate::view::help::engagement_notes(d, "TechType", 0), None);
    }
}
