//! Production allocation: the one writer of city orders (docs/AI_ARCHITECTURE.md, Layer 3b,
//! section 7).
//!
//! Phase 5a: every call `ffh-ai` makes to the rules' city-order API goes through here, tagged with
//! the [`Writer`] that makes it (the module and its purpose), with the arguments, order and moment
//! the call had before. Nothing here decides: the modules that decide still call at the moment they
//! did (Phase 5b turns their choices into demands placed from here). Unit tests may call `Game`
//! directly.
//!
//! The rules' order API, as `ffh-ai` uses it:
//! - [`push`]: `Game::city_push_order` (an own order);
//! - [`push_empire`]: `Game::city_push_empire_order` (an empire order in a governed city,
//!   docs/GOVERNORS.md);
//! - [`pop`]: `Game::city_pop_order`; [`clear_own`]: its own orders popped one by one behind the
//!   empire orders;
//! - [`remove_empire`]: `Game::city_remove_empire_order`;
//! - [`muster`] / [`muster_remove`]: `Game::army_muster` / `Game::army_muster_remove` (muster
//!   picks: empire orders naming their army, docs/MUSTER.md);
//! - [`set_governed`]: `Game::player_set_city_governed` (a city handed to its governor drops its
//!   orders that may not be empire orders, docs/GOVERNORS.md);
//! - [`barbarian_list`]: `Game::cf_barb_city_production` (FfH's barbarian city list; a True
//!   Wonder stronghold does not use it: `production::choose` pushes its garrison through [`push`]).
//!
//! (`Game::city_clear_order_queue` is called by unit tests only.)
//!
//! **Telemetry** (docs/TELEMETRY.md): with telemetry on, each write records a decision of kind
//! `order_write`: the choice is the writer ([`Writer::name`]), the why the operation, the value 1
//! when the queue changed (else 0); its event carries the city, whether its owner's turn was
//! active (a write in the owner's turn processing, after its cities produced, is not), the order
//! named by the call, and the queue before and after. The queue is copied only with telemetry on,
//! and recording changes no game state. `vital_signs.py` (section 11) counts the writes by more
//! than one writer to a city between two of its productions, and the writes that undo another
//! writer's order there.

use ffh_core::army::MusterResult;
use ffh_core::game::Game;
use ffh_core::governors::GovResult;
use ffh_core::ids::*;
use ffh_core::structs::OrderData;
use ffh_data::*;

/// Who writes a city's orders: the module and its purpose.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Writer {
    /// `production::choose`: the city's own choice when the rules ask (the ladder, or its
    /// governor's choice in a governed city), its fallback, a process giving way to a fresh choice,
    /// a barbarian city's list, a True Wonder stronghold's garrison.
    Production,
    /// `production::emergency`: a ship for a settler waiting in port; a city in danger switching
    /// to a defender (its own orders cleared and chosen again; a city run by hand drops its muster
    /// picks first, `armies::drop_muster_picks`); a city's guards' upgrade put in front of its
    /// build (`fortify.rs`).
    Emergency,
    /// `production::trouble_rebuild`: an economy building in financial trouble.
    TroubleRebuild,
    /// `governor::turn` (`place_empire_orders`): the ladder's choice as an empire order.
    Governor,
    /// `governor::yield_to_defense`: a governed city in danger drops its empire orders and its
    /// governor chooses again.
    GovernorYield,
    /// `governor::choose_governance`: cities handed to governors or taken back.
    Governance,
    /// `armies::reinforce`: empire orders for the main army's shortfall.
    MainArmy,
    /// `armies::reinforce` (`muster`, `pool_muster`): muster picks for the main army.
    MusterPick,
    /// `caravans::turn`: a Caravan for a trade route (an empire order in a governed city).
    Caravan,
    /// `expansion::prepare_escorts`: an escort for a settler;
    /// `expansion::drop_settlers_without_a_site`: a settler's order whose site is gone, taken off, and
    /// what its city builds instead.
    Expansion,
    /// `world_rituals::turn`: the civilization's world ritual.
    Ritual,
    /// `cards_world_spells_2` (`start_ritual`): a card's ritual.
    CardRitual,
    /// `cards_world_spells` (the Bazaar of Wonders): a wonder to buy, taken off when not bought.
    WorldSpell,
    /// `cards_battle_magic::train`, `cards_battle_more`'s `train`: a unit the great-person cards
    /// open (or the Vats for Homunculi), one a turn.
    CardUnits,
}

impl Writer {
    /// The writer's name in telemetry (`order_write` decisions).
    pub fn name(self) -> &'static str {
        match self {
            Writer::Production => "production",
            Writer::Emergency => "emergency",
            Writer::TroubleRebuild => "trouble_rebuild",
            Writer::Governor => "governor",
            Writer::GovernorYield => "governor_yield",
            Writer::Governance => "governance",
            Writer::MainArmy => "main_army",
            Writer::MusterPick => "muster_pick",
            Writer::Caravan => "caravan",
            Writer::Expansion => "expansion",
            Writer::Ritual => "ritual",
            Writer::CardRitual => "card_ritual",
            Writer::WorldSpell => "world_spell",
            Writer::CardUnits => "card_units",
        }
    }
}

// -------------------------------------------------------------------------------------------
// The writes
// -------------------------------------------------------------------------------------------

/// `Game::city_push_order` by `w`.
#[allow(clippy::too_many_arguments)]
pub fn push(g: &mut Game, w: Writer, c: CityId, order: OrderType, data1: i32, data2: i32, save: bool, pop: bool, append: bool, force: bool) {
    let before = before(g, c);
    g.city_push_order(c, order, data1, data2, save, pop, append, force);
    record(g, w, "push", c, before, |g| type_name(g, order, data1).to_string());
}

/// `Game::city_push_empire_order` by `w`.
pub fn push_empire(g: &mut Game, w: Writer, p: PlayerId, c: CityId, order: OrderType, data1: i32, data2: i32) -> GovResult {
    let before = before(g, c);
    let r = g.city_push_empire_order(p, c, order, data1, data2);
    record(g, w, "push_empire", c, before, |g| type_name(g, order, data1).to_string());
    r
}

/// `Game::city_pop_order` by `w`.
pub fn pop(g: &mut Game, w: Writer, c: CityId, num: i32, finish: bool, choose: bool) {
    let before = before(g, c);
    g.city_pop_order(c, num, finish, choose);
    record(g, w, "pop", c, before, |_| String::new());
}

/// `Game::city_order_first` by `w`: the own order at `index` goes to the front of the city's own orders.
pub fn order_first(g: &mut Game, w: Writer, c: CityId, index: usize) -> bool {
    let before = before(g, c);
    let r = g.city_order_first(c, index);
    record(g, w, "order_first", c, before, |_| String::new());
    r
}

/// City `c`'s own orders popped by `w`, one by one behind its empire orders (the lead orders,
/// `Game::city_lead_orders`; what was put into them stays with each item, as the rules keep it).
pub fn clear_own(g: &mut Game, w: Writer, c: CityId) {
    let before = before(g, c);
    let lead = g.city_lead_orders(c);
    while g.cities.contains(c) && g.cities[c].order_queue.len() > lead {
        g.city_pop_order(c, lead as i32, false, false);
    }
    record(g, w, "clear_own", c, before, |_| String::new());
}

/// `Game::city_remove_empire_order` by `w`.
pub fn remove_empire(g: &mut Game, w: Writer, p: PlayerId, c: CityId, index: usize) -> GovResult {
    let before = before(g, c);
    let r = g.city_remove_empire_order(p, c, index);
    record(g, w, "remove_empire", c, before, |_| String::new());
    r
}

/// `Game::army_muster` by `w`: army `a` musters `picks` in city `c`, where it stands.
pub fn muster(g: &mut Game, w: Writer, c: CityId, p: PlayerId, a: ArmyId, picks: &[UnitType], ai: Option<UnitAIType>) -> MusterResult {
    let before = before(g, c);
    let r = g.army_muster(p, a, picks, ai);
    record(g, w, "muster", c, before, |g| picks.iter().map(|&u| g.d.units[u].base.type_.as_str()).collect::<Vec<_>>().join(","));
    r
}

/// `Game::army_muster_remove` by `w`: the pick at `index` of city `c`'s queue (army `a` musters
/// there).
pub fn muster_remove(g: &mut Game, w: Writer, c: CityId, p: PlayerId, a: ArmyId, index: usize) -> MusterResult {
    let before = before(g, c);
    let r = g.army_muster_remove(p, a, index);
    record(g, w, "muster_remove", c, before, |_| String::new());
    r
}

/// `Game::player_set_city_governed` by `w`.
pub fn set_governed(g: &mut Game, w: Writer, p: PlayerId, c: CityId, governed: bool) -> Result<(), String> {
    let before = before(g, c);
    let r = g.player_set_city_governed(p, c, governed);
    record(g, w, if governed { "governed" } else { "direct" }, c, before, |_| String::new());
    r
}

/// `Game::cf_barb_city_production` by `w`: whether it chose.
pub fn barbarian_list(g: &mut Game, w: Writer, c: CityId) -> bool {
    let before = before(g, c);
    let r = g.cf_barb_city_production(c);
    record(g, w, "barb_list", c, before, |_| String::new());
    r
}

// -------------------------------------------------------------------------------------------
// Telemetry
// -------------------------------------------------------------------------------------------

/// City `c`'s queue before a write (telemetry on only): its owner, whether the owner's turn is
/// active, the queue.
struct Before {
    p: PlayerId,
    active: bool,
    queue: Vec<OrderData>,
}

fn before(g: &Game, c: CityId) -> Option<Before> {
    if !g.telemetry.on() || !g.cities.contains(c) {
        return None;
    }
    let p = g.cities[c].owner;
    Some(Before { p, active: g.players[p].turn_active, queue: g.cities[c].order_queue.clone() })
}

/// The `order_write` decision of a write by `w` (`op`) to city `c` (docs/TELEMETRY.md); `what`
/// names the order the call named (empty: none). Reads only.
fn record(g: &Game, w: Writer, op: &'static str, c: CityId, before: Option<Before>, what: impl FnOnce(&Game) -> String) {
    let Some(b) = before else { return };
    let after: &[OrderData] = if g.cities.contains(c) { &g.cities[c].order_queue } else { &[] };
    let changed = b.queue.as_slice() != after;
    g.tel_decision(b.p, "order_write", w.name(), op, i64::from(changed), || {
        format!("{{\"city\":{},\"active\":{},\"order\":\"{}\",\"before\":{},\"after\":{}}}", c.0, u8::from(b.active), what(g), queue_json(g, &b.queue), queue_json(g, after))
    });
}

/// A queue as a JSON list of order names ([`order_name`]).
fn queue_json(g: &Game, queue: &[OrderData]) -> String {
    let names: Vec<String> = queue.iter().map(|o| format!("\"{}\"", order_name(g, o))).collect();
    format!("[{}]", names.join(","))
}

/// An order's name: `E:` for an empire order, `M:` for a muster pick, then the type it makes,
/// then for a unit `/` and its unit AI (`UNIT_WARRIOR/UNITAI_ATTACK`).
fn order_name(g: &Game, o: &OrderData) -> String {
    let flag = if o.muster.is_some() {
        "M:"
    } else if o.empire {
        "E:"
    } else {
        ""
    };
    let name = type_name(g, o.order_type, o.data1);
    if o.order_type == OrderType::ORDER_TRAIN {
        let ai = usize::try_from(o.data2).ok().and_then(|i| UnitAIType::NAMES.get(i)).copied().unwrap_or("-");
        format!("{flag}{name}/{ai}")
    } else {
        format!("{flag}{name}")
    }
}

/// The type an order (`order`, `data1`) makes.
fn type_name(g: &Game, order: OrderType, data1: i32) -> &str {
    let d = g.d;
    let Ok(i) = usize::try_from(data1) else { return "?" };
    let name = match order {
        OrderType::ORDER_TRAIN if i < d.units.len() => Some(&d.units[UnitType::from_usize(i)].base.type_),
        OrderType::ORDER_CONSTRUCT if i < d.buildings.len() => Some(&d.buildings[BuildingType::from_usize(i)].base.type_),
        OrderType::ORDER_CREATE if i < d.projects.len() => Some(&d.projects[ProjectType::from_usize(i)].base.type_),
        OrderType::ORDER_MAINTAIN if i < d.processes.len() => Some(&d.processes[ProcessType::from_usize(i)].base.type_),
        _ => None,
    };
    name.map_or("?", |s| s.as_str())
}
