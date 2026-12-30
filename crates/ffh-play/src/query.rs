//! Queries (design §3, §4.6): what a client reads. Every query is pure: it reads `&Game` (which
//! has no side effects: ffh-core keeps no caches written by reads), keeps to the allow-list of
//! §2.5 (no game path finder, no AI valuations), and sees the game from the human's side only (the fog rules of
//! [`crate::view::fog`]), unless debug reveal is on.
//!
//! A query is decoded from the protocol ([`Query::from_json`]) and answered by [`run`] with a
//! [`Ctx`]: the session's state a query needs besides the game (the human, the open event
//! popups, the message store, the turn report, the interface path finder in [`UiState`]).
//! `Session::query` builds it at a control point; `DecisionReader` (human.rs) builds a smaller
//! one inside a blocking decision.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::TradeData;
use ffh_data::{CivicType, DiploCommentType};
use ffh_core::path::{FinderKind, PathFinder};

use crate::decision::Decision;
use crate::json::{FieldError, Json};
use crate::report::{MessageStore, Report};
use crate::view::map::MapTracker;
use crate::view::{self, Viewer};

/// A query (design §3). Type-valued fields are typed; plots are `x, y`.
#[derive(Clone, Debug, PartialEq)]
pub enum Query {
    Status,
    Pending,
    View,
    /// The map arrays; with `since` (a revision the client holds) and its `epoch`, only the
    /// tiles changed since ([`crate::view::map::MapTracker`]), else the full map.
    Map { since: Option<i64>, epoch: Option<String> },
    /// `units`: the selection, for the odds of a lair or goody hut there (`explore`). `squads`:
    /// add every owner's squads there (the read-only squad board of a stack).
    Plot { x: i32, y: i32, units: Vec<UnitId>, squads: bool },
    /// Unit details and the actions the selection can take (C++ `canHandleAction`).
    Group { units: Vec<UnitId> },
    /// A path preview through the interface finder. `flags`: the `MOVE_*` flags (the exe's
    /// previews use 0).
    Path { units: Vec<UnitId>, x: i32, y: i32, flags: i32 },
    /// The plots the selection reaches this turn through the interface finder (the map's shading
    /// of a selected group), and which of them it would attack (`view::units::reach`).
    Reach { units: Vec<UnitId> },
    /// An attack preview: attacker, defender, odds and the strength breakdown.
    Combat { units: Vec<UnitId>, x: i32, y: i32 },
    City { city: CityId },
    Techs,
    /// The civics screen; `with`: civics to try (merged over the current ones), whose anarchy,
    /// upkeep and validity the reply adds as `proposed`.
    Civics { with: Vec<CivicType> },
    Religions,
    Players,
    /// The Military screen (docs/ARMIES.md): the human's armies and garrisons, with the units on
    /// their way to each.
    Armies,
    /// The Governors screen (docs/GOVERNORS.md): who runs the cities, the priorities, the
    /// diagnoses, each governed city's role card.
    Governors,
    /// An empire order's first step (docs/GOVERNORS.md): what the human may order from its
    /// governed cities.
    EmpireItems,
    /// An empire order's second step: the governed cities able to build `order` `data`, with a
    /// suggestion.
    EmpireCities { order: ffh_data::OrderType, data: i32 },
    /// Engagement combat (docs/ENGAGEMENTS.md): the plan of an attack on `to` by `by` in
    /// `squad` (else the strongest squad that can attack; docs/ENGAGEMENTS.md, "Squads"): the pool, both formations, the slots and
    /// lanes, the ground, the defenders seen and their formation, and the forecast
    /// (`view::battles::engage_preview`).
    EngagePreview { by: crate::command::EngageBy, to: (i32, i32), squad: Option<ffh_core::ids::SquadId> },
    /// A battle report's log (the battle screens replay it), as the human may see it.
    BattleLog { report: u32 },
    /// The human's kept battle reports (summaries, newest first).
    BattleReports,
    /// What can be traded with `with`, both ways (C++ `buildTradeTable`), with denials.
    Trade { with: PlayerId },
    /// What `with` answers if the human proposes the deal `give` / `get` now (the trade screen's
    /// running answer, `view::diplo::trade_answer`).
    TradeAnswer { with: PlayerId, give: Vec<TradeData>, get: Vec<TradeData> },
    /// Messages from index `since` (`view.log_next` is the next index).
    Log { since: usize },
    /// What the leader of `with` says to the human: for `comment` (an `AI_DIPLOCOMMENT_*`), or
    /// when the human contacts it (`None`: its greeting, or its refusal to talk). `salt` picks
    /// among its lines (C++ uses the interface's random numbers).
    Speech { with: PlayerId, comment: Option<DiploCommentType>, salt: i64 },
    /// The leader moments from index `since` (`view.moments_next` is the next index).
    Moments { since: usize },
    /// The turn report of the last turn.
    Report,
    /// `{:#?}` of a game object (`unit`, `group`, `city`, `plot`, `player`, `team`, `deal`) or
    /// an info entry (a kind name such as `UnitType`, or a table name such as `units`).
    /// `oid` is the object's id (or the info entry's index); `id` is the envelope's request id.
    Inspect { kind: String, oid: i64 },
    /// The AI's grand plan for the human's civilization, the orders `set_plan` gave it, and what it
    /// may be ordered to do (`view::plan`).
    Plan,
    /// A compact text summary (LLM agents).
    Text,
    /// An ASCII map of `w` x `h` plots from `(x, y)`.
    Ascii { x: i32, y: i32, w: i32, h: i32, layer: Layer },
    /// The static data tables (§4.7).
    Data,
    /// The new-game lists.
    Setup,
    /// The saves of the game's directory.
    Saves,
    /// Not in C++ (docs/CRUSADE.md): running crusades and loans, the human's part in them, the
    /// units it could lend.
    Crusades,
    /// Named seas (docs/NAVAL.md, 10): sea `id`'s panel as the human can work it out, with what
    /// sending the selection `units` (its warships) to patrol there would take and give.
    Sea { id: SeaId, units: Vec<UnitId> },
    /// The Seas screen (docs/NAVAL.md, 10): one row per sea the human has revealed a plot of.
    Seas,
    /// A world spell the player places (docs/CARDS.md, "World rituals": Wellspring): its menu on
    /// plot `(x, y)` (`view::place::menu`).
    PlaceMenu { spell: ffh_data::SpellType, x: i32, y: i32 },
    /// Trade (docs/TRADE.md, section 9): the Establish dialog of Caravan `unit` (each destination
    /// one path search: on demand, not in the view).
    RouteOffers { unit: UnitId },
    /// Vassals (docs/VASSALS.md, section 4): the picker that forms a vassal of the human's own
    /// cities, with `cities` chosen (`view::vassals::form_vassal`).
    FormVassal { cities: Vec<CityId> },
    /// Vassals (docs/VASSALS.md, section 6): the Vassals screen (mandates, military readiness,
    /// waypoints, tribute, flowing resources/mana, city transfers).
    Vassals,
    /// The Muster dialog of one of the human's land armies (docs/MUSTER.md, section 10;
    /// `view::armies::muster`).
    Muster { army: ArmyId },
}

/// The layers of the ASCII map.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Terrain,
    Political,
    Yield,
    Units,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Terrain, Layer::Political, Layer::Yield, Layer::Units];
    pub fn name(self) -> &'static str {
        match self {
            Layer::Terrain => "terrain",
            Layer::Political => "political",
            Layer::Yield => "yield",
            Layer::Units => "units",
        }
    }
    pub fn parse(s: &str) -> Option<Layer> {
        Layer::ALL.into_iter().find(|l| l.name() == s)
    }
}

/// Every query name (`q`).
pub const QUERY_NAMES: &[&str] = &[
    "status", "pending", "view", "map", "plot", "group", "path", "reach", "combat", "city", "techs", "civics", "religions", "players", "armies", "governors", "empire_items", "empire_cities", "engage_preview",
    "battle_log", "battle_reports", "trade", "trade_answer", "log",
    "speech", "moments", "report", "inspect", "plan", "text", "ascii", "data", "setup", "saves", "crusades",
    "sea", "seas", "place_menu", "route_offers",
    "form_vassal", "vassals", "muster",
];

/// The members of each query besides `q` (in the order of [`QUERY_NAMES`]). A request object may
/// also carry the envelope's `id` and `k` ([`crate::command::ENVELOPE_FIELDS`]); any other member
/// is refused, as a command's are, so that a misspelt member is an error instead of its default.
/// (`sea` names its sea `id`: the envelope's member, which the client sets to the sea.)
pub const QUERY_FIELDS: &[(&str, &[&str])] = &[
    ("status", &[]),
    ("pending", &[]),
    ("view", &[]),
    ("map", &["since", "epoch"]),
    ("plot", &["x", "y", "units", "squads"]),
    ("group", &["units"]),
    ("path", &["units", "x", "y", "flags"]),
    ("reach", &["units"]),
    ("combat", &["units", "x", "y"]),
    ("city", &["city"]),
    ("techs", &[]),
    ("civics", &["with"]),
    ("religions", &[]),
    ("players", &[]),
    ("armies", &[]),
    ("governors", &[]),
    ("empire_items", &[]),
    ("empire_cities", &["order", "data"]),
    ("engage_preview", &["army", "units", "from", "to", "squad"]),
    ("battle_log", &["report"]),
    ("battle_reports", &[]),
    ("trade", &["with"]),
    ("trade_answer", &["with", "give", "get"]),
    ("log", &["since"]),
    ("speech", &["with", "comment", "salt"]),
    ("moments", &["since"]),
    ("report", &[]),
    ("inspect", &["kind", "oid"]),
    ("plan", &[]),
    ("text", &[]),
    ("ascii", &["x", "y", "w", "h", "layer"]),
    ("data", &[]),
    ("setup", &[]),
    ("saves", &[]),
    ("crusades", &[]),
    ("sea", &["units"]),
    ("seas", &[]),
    ("place_menu", &["spell", "x", "y"]),
    ("route_offers", &["unit"]),
    ("form_vassal", &["cities"]),
    ("vassals", &[]),
    ("muster", &["army"]),
];

/// Why a query was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryErr {
    /// Malformed: unknown query, missing field, out of range.
    Invalid(String),
    /// Someone else's unit or city (or a city screen of a foreign city).
    NotOwner,
    /// An id that does not exist (any more).
    Gone,
    /// Not now: inside a decision (messages, report, saves), or a rules call holds the game's
    /// path finders.
    Busy(String),
}

impl QueryErr {
    /// The protocol error code.
    pub fn code(&self) -> &'static str {
        match self {
            QueryErr::Invalid(_) => "invalid",
            QueryErr::NotOwner => "not_owner",
            QueryErr::Gone => "gone",
            QueryErr::Busy(_) => "busy",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            QueryErr::Invalid(s) | QueryErr::Busy(s) => s.clone(),
            QueryErr::NotOwner => "not yours".into(),
            QueryErr::Gone => "no such object".into(),
        }
    }
}

impl std::fmt::Display for QueryErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.detail())
    }
}

impl From<FieldError> for QueryErr {
    fn from(e: FieldError) -> QueryErr {
        QueryErr::Invalid(e.to_string())
    }
}

pub(crate) fn invalid(s: impl Into<String>) -> QueryErr {
    QueryErr::Invalid(s.into())
}

impl Query {
    /// The protocol name (`q`).
    pub fn name(&self) -> &'static str {
        match self {
            Query::Status => "status",
            Query::Pending => "pending",
            Query::View => "view",
            Query::Map { .. } => "map",
            Query::Plot { .. } => "plot",
            Query::Group { .. } => "group",
            Query::Path { .. } => "path",
            Query::Reach { .. } => "reach",
            Query::Combat { .. } => "combat",
            Query::City { .. } => "city",
            Query::Techs => "techs",
            Query::Civics { .. } => "civics",
            Query::Religions => "religions",
            Query::Players => "players",
            Query::Armies => "armies",
            Query::Governors => "governors",
            Query::EmpireItems => "empire_items",
            Query::EmpireCities { .. } => "empire_cities",
            Query::EngagePreview { .. } => "engage_preview",
            Query::BattleLog { .. } => "battle_log",
            Query::BattleReports => "battle_reports",
            Query::Trade { .. } => "trade",
            Query::TradeAnswer { .. } => "trade_answer",
            Query::Log { .. } => "log",
            Query::Speech { .. } => "speech",
            Query::Moments { .. } => "moments",
            Query::Report => "report",
            Query::Inspect { .. } => "inspect",
            Query::Plan => "plan",
            Query::Text => "text",
            Query::Ascii { .. } => "ascii",
            Query::Data => "data",
            Query::Setup => "setup",
            Query::Saves => "saves",
            Query::Crusades => "crusades",
            Query::Sea { .. } => "sea",
            Query::Seas => "seas",
            Query::PlaceMenu { .. } => "place_menu",
            Query::RouteOffers { .. } => "route_offers",
            Query::FormVassal { .. } => "form_vassal",
            Query::Vassals => "vassals",
            Query::Muster { .. } => "muster",
        }
    }

    /// Decodes a request object (`{"q": "path", ...}`). Members other than the query's own
    /// ([`QUERY_FIELDS`]) and the envelope's are refused.
    pub fn from_json(j: &Json) -> Result<Query, QueryErr> {
        let q = j.req_str("q")?;
        if let Some((_, fields)) = QUERY_FIELDS.iter().find(|(name, _)| *name == q) {
            let known: Vec<&str> = ["q"].iter().chain(crate::command::ENVELOPE_FIELDS).chain(fields.iter()).copied().collect();
            j.only(&known)?;
        }
        Ok(match q {
            "status" => Query::Status,
            "pending" => Query::Pending,
            "view" => Query::View,
            "map" => Query::Map { since: j.opt("since")?, epoch: j.opt("epoch")? },
            "plot" => Query::Plot { x: j.req("x")?, y: j.req("y")?, units: j.get_or("units", Vec::new())?, squads: j.get_or("squads", false)? },
            "group" => Query::Group { units: j.req("units")? },
            "path" => Query::Path { units: j.req("units")?, x: j.req("x")?, y: j.req("y")?, flags: j.get_or("flags", 0)? },
            "reach" => Query::Reach { units: j.req("units")? },
            "combat" => Query::Combat { units: j.req("units")?, x: j.req("x")?, y: j.req("y")? },
            "city" => Query::City { city: j.req("city")? },
            "techs" => Query::Techs,
            "civics" => Query::Civics {
                with: if j.opt_value("with")?.is_some_and(|w| !w.is_null()) { crate::names::list_field(ffh_data::global(), j, "with")? } else { Vec::new() },
            },
            "religions" => Query::Religions,
            "players" => Query::Players,
            "armies" => Query::Armies,
            "governors" => Query::Governors,
            "empire_items" => Query::EmpireItems,
            "empire_cities" => {
                let d = ffh_data::global();
                let order = crate::names::field::<ffh_data::OrderType>(d, j, "order")?;
                Query::EmpireCities { order, data: crate::command::order_data(d, j, order)? }
            }
            "engage_preview" => Query::EngagePreview {
                by: crate::command::EngageBy::from_json(j)?,
                to: crate::command::plot_field(j, "to")?.ok_or_else(|| FieldError::missing("to"))?,
                squad: j.opt("squad")?,
            },
            // `report`, not `id`: `id` is the envelope's request id (as `inspect`'s `oid`).
            "battle_log" => Query::BattleLog { report: j.req("report")? },
            "battle_reports" => Query::BattleReports,
            "trade" => Query::Trade { with: j.req("with")? },
            "trade_answer" => Query::TradeAnswer {
                with: j.req("with")?,
                give: crate::command::trade_items(ffh_data::global(), j, "give")?,
                get: crate::command::trade_items(ffh_data::global(), j, "get")?,
            },
            "log" => Query::Log { since: j.get_or("since", 0)? },
            "speech" => Query::Speech {
                with: j.req("with")?,
                comment: crate::names::opt_field(ffh_data::global(), j, "comment")?,
                salt: j.get_or("salt", 0)?,
            },
            "moments" => Query::Moments { since: j.get_or("since", 0)? },
            "report" => Query::Report,
            "inspect" => Query::Inspect { kind: j.req("kind")?, oid: j.req("oid")? },
            "plan" => Query::Plan,
            "text" => Query::Text,
            "ascii" => {
                let layer = match j.opt_str("layer")? {
                    None => Layer::Terrain,
                    Some(s) => Layer::parse(s).ok_or_else(|| invalid(format!("field `layer`: one of terrain, political, yield, units, got {s:?}")))?,
                };
                Query::Ascii { x: j.get_or("x", 0)?, y: j.get_or("y", 0)?, w: j.get_or("w", 0)?, h: j.get_or("h", 0)?, layer }
            }
            "data" => Query::Data,
            "setup" => Query::Setup,
            "saves" => Query::Saves,
            "crusades" => Query::Crusades,
            "sea" => Query::Sea { id: SeaId(j.req::<u32>("id")?), units: j.get_or("units", Vec::new())? },
            "seas" => Query::Seas,
            "route_offers" => Query::RouteOffers { unit: j.req("unit")? },
            "form_vassal" => Query::FormVassal { cities: j.get_or("cities", Vec::new())? },
            "vassals" => Query::Vassals,
            "muster" => Query::Muster { army: j.req("army")? },
            "place_menu" => Query::PlaceMenu { spell: crate::names::field(ffh_data::global(), j, "spell")?, x: j.req("x")?, y: j.req("y")? },
            other => return Err(invalid(format!("unknown query {other:?}"))),
        })
    }

    /// The canonical request form (`from_json` of it gives the same query).
    pub fn to_json(&self) -> Json {
        let ids = |v: &[UnitId]| Json::Arr(v.iter().map(|&u| Json::from(u)).collect());
        let items = |v: &[TradeData]| Json::Arr(v.iter().map(crate::view::diplo::trade_item_json).collect());
        let j = crate::jobj! { "q" => self.name() };
        match self {
            Query::Map { since, epoch } => j.with("since", *since).with("epoch", epoch.as_deref()),
            Query::Civics { with } => j.with("with", Json::Arr(with.iter().map(|&c| Json::idx(c)).collect())),
            Query::Plot { x, y, units, squads } => {
                let j = j.with("x", *x).with("y", *y);
                let j = if units.is_empty() { j } else { j.with("units", ids(units)) };
                if *squads { j.with("squads", true) } else { j }
            }
            Query::Group { units } => j.with("units", ids(units)),
            Query::Path { units, x, y, flags } => j.with("units", ids(units)).with("x", *x).with("y", *y).with("flags", *flags),
            Query::Reach { units } => j.with("units", ids(units)),
            Query::Combat { units, x, y } => j.with("units", ids(units)).with("x", *x).with("y", *y),
            Query::City { city } => j.with("city", *city),
            Query::EmpireCities { order, data } => j.with("order", Json::idx(*order)).with("data", *data),
            Query::EngagePreview { by, to, squad } => {
                by.put(j).with("to", crate::command::plot_json(to.0, to.1)).with("squad", *squad)
            }
            Query::BattleLog { report } => j.with("report", *report),
            Query::Trade { with } => j.with("with", *with),
            Query::TradeAnswer { with, give, get } => j.with("with", *with).with("give", items(give)).with("get", items(get)),
            Query::Log { since } => j.with("since", *since),
            Query::Speech { with, comment, salt } => j.with("with", *with).with("comment", Json::opt_idx(*comment)).with("salt", *salt),
            Query::Moments { since } => j.with("since", *since),
            Query::Inspect { kind, oid } => j.with("kind", kind.as_str()).with("oid", *oid),
            Query::Sea { id, units } => j.with("id", id.0 as i64).with("units", ids(units)),
            Query::PlaceMenu { spell, x, y } => j.with("spell", Json::idx(*spell)).with("x", *x).with("y", *y),
            Query::RouteOffers { unit } => j.with("unit", *unit),
            Query::FormVassal { cities } => j.with("cities", Json::Arr(cities.iter().map(|&c| Json::from(c)).collect())),
            Query::Muster { army } => j.with("army", *army),
            Query::Ascii { x, y, w, h, layer } => j.with("x", *x).with("y", *y).with("w", *w).with("h", *h).with("layer", layer.name()),
            _ => j,
        }
    }
}

/// Session state of the client side that queries use and transports share (design §3).
pub struct UiState {
    /// Debug reveal: queries answer with the true state (replies carry `"reveal": true`).
    pub reveal: bool,
    /// The interface path finder (C++ `GC.getInterfacePathFinder()`): path previews never touch
    /// the game's saved finders (F12).
    pub finder: PathFinder,
    /// Bumped whenever the game changed at a control point (a command, `advance`).
    pub view_version: u64,
    /// The map as the `map` query last answered it, for the tile deltas (`map {since}`).
    pub map: MapTracker,
    /// The game's vanilla experience (`NewGame::vanilla`): leaders speak only FfH2's lines.
    pub vanilla: bool,
    /// A testing aid was used in this game (autoplay, debug reveal, the Armageddon counter's tool,
    /// a take-over, a war start), now or before the save it was loaded from: it earns no
    /// achievements ([`crate::view::achievements`]).
    pub assisted: bool,
}

impl Default for UiState {
    fn default() -> UiState {
        UiState { reveal: false, finder: PathFinder::new(FinderKind::Path), view_version: 0, map: MapTracker::default(), vanilla: false, assisted: false }
    }
}

impl UiState {
    /// Locks the shared state, also after a panic while it was held (a query that failed inside
    /// a decision is answered `busy`, design §2.4): its fields are valid at any time (the finder
    /// is a cache), so a poisoned lock must not take the session down later.
    pub fn lock(ui: &Mutex<UiState>) -> MutexGuard<'_, UiState> {
        ui.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a query needs besides the game.
pub struct Ctx<'a> {
    /// The human player (the view's side).
    pub h: PlayerId,
    /// The open event popups of the human (`human::open_events_of`).
    pub events: &'a [TriggeredId],
    /// The blocking decision being asked, if any (status phase `decision`).
    pub decision: Option<&'a Decision>,
    /// The human's messages (`None` inside a decision).
    pub messages: Option<&'a MessageStore>,
    /// The last turn report (`None` inside a decision or before the first).
    pub report: Option<&'a Report>,
    /// Inside a decision: messages, report and saves are not available.
    pub in_decision: bool,
    /// The game's saves directory.
    pub saves_dir: Option<&'a Path>,
    pub ui: &'a Mutex<UiState>,
    /// An observed session: `Some(turns left to play)` (`Session::observe_state`).
    pub observe: Option<i32>,
}

/// Answers `q` from `g` for `ctx.h`.
pub fn run(g: &Game, ctx: &Ctx, q: &Query) -> Result<Json, QueryErr> {
    let reveal = UiState::lock(ctx.ui).reveal;
    let v = Viewer::new(g, ctx.h, reveal);
    let busy = |what: &str| QueryErr::Busy(format!("{what} is not available during a decision"));
    let out = match q {
        Query::Status => view::status(&v, ctx),
        Query::Pending if ctx.observe.is_some() => crate::decision::Pending::default().to_json(),
        Query::Pending => crate::decision::pending(v.g, ctx.h, ctx.events).to_json(),
        Query::View => view::view(&v, ctx),
        Query::Map { since, epoch } => {
            // The tracker remembers what it answered, so that a later `since` gets the tiles
            // changed after it.
            let rows = view::map::rows(&v);
            let mut ui = UiState::lock(ctx.ui);
            ui.map.update(rows);
            ui.map.reply(*since, epoch.as_deref())
        }
        Query::Plot { x, y, units, squads } => view::map::plot(&v, *x, *y, units, *squads)?,
        Query::Group { units } => view::units::group(&v, units)?,
        Query::Path { units, x, y, flags } => {
            // The search runs without the lock: the finder is taken out and put back (a fresh
            // one stays if the search panics, which is harmless for a cache).
            let mut finder = std::mem::replace(&mut UiState::lock(ctx.ui).finder, PathFinder::new(FinderKind::Path));
            let r = view::units::path(&v, &mut finder, units, *x, *y, *flags);
            UiState::lock(ctx.ui).finder = finder;
            r?
        }
        Query::Reach { units } => {
            // The interface finder, taken out and put back as `path` takes it.
            let mut finder = std::mem::replace(&mut UiState::lock(ctx.ui).finder, PathFinder::new(FinderKind::Path));
            let r = view::units::reach(&v, &mut finder, units);
            UiState::lock(ctx.ui).finder = finder;
            r?
        }
        Query::Combat { units, x, y } => view::units::combat(&v, units, *x, *y)?,
        Query::City { city } => view::city::city(&v, *city)?,
        Query::Techs => view::player::techs(&v),
        Query::Civics { with } => view::player::civics(&v, with),
        Query::Religions => view::player::religions(&v),
        Query::Players => view::player::players(&v),
        Query::Armies => view::armies::screen(&v),
        Query::Governors => view::governors::screen(&v),
        Query::EmpireItems => view::governors::empire_items(&v)?,
        Query::EmpireCities { order, data } => view::governors::empire_cities(&v, *order, *data)?,
        Query::EngagePreview { by, to, squad } => view::battles::engage_preview(&v, by, *to, *squad)?,
        Query::BattleLog { report } => view::battles::battle_log(&v, *report)?,
        Query::BattleReports => view::battles::battle_reports(&v),
        Query::Trade { with } => view::diplo::trade(&v, *with)?,
        Query::TradeAnswer { with, give, get } => view::diplo::trade_answer(&v, *with, give, get)?,
        Query::Log { since } => match ctx.messages {
            Some(m) => m.since_json(*since),
            None => return Err(busy("the message log")),
        },
        Query::Speech { with, comment, salt } => view::speech::speech(&v, *with, *comment, *salt, !UiState::lock(ctx.ui).vanilla)?,
        Query::Moments { since } => match ctx.messages {
            Some(m) => m.moments_json(*since),
            None => return Err(busy("the leader moments")),
        },
        Query::Report => {
            if ctx.in_decision {
                return Err(busy("the turn report"));
            }
            ctx.report.map_or(Json::Null, Report::to_json)
        }
        Query::Inspect { kind, oid } => view::text::inspect(&v, kind, *oid)?,
        Query::Plan => view::plan::plan(&v),
        Query::Text => view::text::text(&v, ctx),
        Query::Ascii { x, y, w, h, layer } => view::text::ascii(&v, *x, *y, *w, *h, *layer)?,
        Query::Data => view::data::data(g.d).clone(),
        Query::Setup => crate::setup::setup_lists(g.d),
        Query::Saves => {
            if ctx.in_decision {
                return Err(busy("the saves list"));
            }
            crate::save::list_json(ctx.saves_dir)
        }
        Query::Crusades => view::crusade::crusades(&v),
        Query::Sea { id, units } => {
            // The panel's send searches paths: the interface finder, as `path` takes it.
            let mut finder = std::mem::replace(&mut UiState::lock(ctx.ui).finder, PathFinder::new(FinderKind::Path));
            let r = view::seas::sea_panel(&v, &mut finder, *id, units);
            UiState::lock(ctx.ui).finder = finder;
            r?
        }
        Query::Seas => view::seas::seas_screen(&v),
        Query::PlaceMenu { spell, x, y } => view::place::menu(&v, *spell, *x, *y)?,
        Query::RouteOffers { unit } => view::trade::offers(&v, *unit)?,
        Query::FormVassal { cities } => view::vassals::form_vassal(&v, cities)?,
        Query::Vassals => view::vassals::vassals(&v),
        Query::Muster { army } => view::armies::muster(&v, *army)?,
    };
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_data::Idx;

    #[test]
    fn json_round_trip() {
        let qs = vec![
            Query::Status,
            Query::Pending,
            Query::View,
            Query::Map { since: None, epoch: None },
            Query::Map { since: Some(7), epoch: Some("e-1".into()) },
            Query::Plot { x: 3, y: 4, units: vec![], squads: false },
            Query::Plot { x: 3, y: 4, units: vec![UnitId(2)], squads: false },
            Query::Plot { x: 3, y: 4, units: vec![], squads: true },
            Query::Group { units: vec![UnitId(1), UnitId(2)] },
            Query::Path { units: vec![UnitId(1)], x: 5, y: 6, flags: 0 },
            Query::Reach { units: vec![UnitId(1), UnitId(4)] },
            Query::Combat { units: vec![UnitId(1)], x: 5, y: 6 },
            Query::City { city: CityId(3) },
            Query::Techs,
            Query::Civics { with: Vec::new() },
            Query::Civics { with: vec![CivicType::from_usize(2)] },
            Query::Religions,
            Query::Players,
            Query::Armies,
            Query::Governors,
            Query::EmpireItems,
            Query::EmpireCities { order: ffh_data::OrderType::ORDER_TRAIN, data: 4 },
            Query::EmpireCities { order: ffh_data::OrderType::ORDER_CONSTRUCT, data: 7 },
            Query::EngagePreview { by: crate::command::EngageBy::Army(ArmyId(2)), to: (3, 4), squad: None },
            Query::EngagePreview { by: crate::command::EngageBy::Units(vec![UnitId(1)]), to: (3, 4), squad: Some(ffh_core::ids::SquadId(3)) },
            Query::EngagePreview { by: crate::command::EngageBy::From(2, 4), to: (3, 4), squad: None },
            Query::BattleLog { report: 7 },
            Query::BattleReports,
            Query::Trade { with: PlayerId(2) },
            Query::TradeAnswer { with: PlayerId(2), give: Vec::new(), get: Vec::new() },
            Query::TradeAnswer {
                with: PlayerId(1),
                give: vec![TradeData { item_type: ffh_data::TradeableItem::TRADE_GOLD, data: 30, offering: false, hidden: false }],
                get: vec![TradeData { item_type: ffh_data::TradeableItem::TRADE_RESOURCES, data: 4, offering: false, hidden: false }],
            },
            Query::Log { since: 10 },
            Query::Speech { with: PlayerId(1), comment: None, salt: 0 },
            Query::Speech { with: PlayerId(1), comment: Some(ffh_data::DiploCommentType::from_usize(3)), salt: -5 },
            Query::Moments { since: 2 },
            Query::Report,
            Query::Inspect { kind: "unit".into(), oid: 4 },
            Query::Plan,
            Query::Text,
            Query::Ascii { x: 1, y: 2, w: 10, h: 5, layer: Layer::Units },
            Query::Data,
            Query::Setup,
            Query::Saves,
            Query::Crusades,
            Query::Sea { id: SeaId(2), units: vec![UnitId(1)] },
            Query::Seas,
            Query::PlaceMenu { spell: ffh_data::SpellType::from_usize(4), x: 3, y: 2 },
            Query::RouteOffers { unit: UnitId(3) },
            Query::FormVassal { cities: vec![CityId(2), CityId(5)] },
            Query::Vassals,
            Query::Muster { army: ArmyId(3) },
        ];
        let mut seen: Vec<&str> = Vec::new();
        for q in &qs {
            let j = q.to_json();
            assert_eq!(&Query::from_json(&j).unwrap(), q, "{j}");
            assert_eq!(Query::from_json(&Json::parse(&j.to_string()).unwrap()).unwrap(), *q);
            if !seen.contains(&q.name()) {
                seen.push(q.name());
            }
        }
        assert_eq!(seen, QUERY_NAMES);
    }

    #[test]
    fn decoding_errors_name_the_field() {
        let e = Query::from_json(&Json::parse(r#"{"q":"path","units":[1],"x":"a","y":1}"#).unwrap()).unwrap_err();
        assert!(matches!(&e, QueryErr::Invalid(s) if s.contains("field `x`")), "{e}");
        let e = Query::from_json(&Json::parse(r#"{"q":"ascii","layer":"sky"}"#).unwrap()).unwrap_err();
        assert!(matches!(&e, QueryErr::Invalid(s) if s.contains("layer")), "{e}");
        let e = Query::from_json(&Json::parse(r#"{"q":"fly"}"#).unwrap()).unwrap_err();
        assert_eq!(e.code(), "invalid");
        assert_eq!(Query::from_json(&Json::parse(r#"{"q":"ascii"}"#).unwrap()).unwrap(), Query::Ascii { x: 0, y: 0, w: 0, h: 0, layer: Layer::Terrain });
        // `inspect` names its object `oid`: `id` is the envelope's request id (P4 review).
        let j = Json::parse(r#"{"id":5,"k":"q","q":"inspect","kind":"unit","oid":0}"#).unwrap();
        assert_eq!(Query::from_json(&j).unwrap(), Query::Inspect { kind: "unit".into(), oid: 0 });
        let e = Query::from_json(&Json::parse(r#"{"id":0,"q":"inspect","kind":"unit"}"#).unwrap()).unwrap_err();
        assert!(matches!(&e, QueryErr::Invalid(s) if s.contains("field `oid`")), "{e}");
    }

    /// A misspelt member is refused, not taken for its default, as a command's is; the envelope's
    /// `id` and `k` are allowed.
    #[test]
    fn unknown_members_are_refused() {
        let e = Query::from_json(&Json::parse(r#"{"q":"path","units":[1],"x":1,"y":1,"flag":2}"#).unwrap()).unwrap_err();
        assert!(matches!(&e, QueryErr::Invalid(s) if s.contains("field `flag`: unknown field")), "{e}");
        let e = Query::from_json(&Json::parse(r#"{"q":"view","since":3}"#).unwrap()).unwrap_err();
        assert!(matches!(&e, QueryErr::Invalid(s) if s.contains("field `since`")), "{e}");
        let j = Json::parse(r#"{"id":"x","k":"q","q":"log","since":4}"#).unwrap();
        assert_eq!(Query::from_json(&j).unwrap(), Query::Log { since: 4 });
        let j = Json::parse(r#"{"id":2,"k":"q","q":"sea","units":[]}"#).unwrap();
        assert_eq!(Query::from_json(&j).unwrap(), Query::Sea { id: SeaId(2), units: vec![] });
        let names: Vec<&str> = QUERY_FIELDS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, QUERY_NAMES);
    }
}
