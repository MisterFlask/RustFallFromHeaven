//! Commands: what the human does, decoded from the protocol, validated, then applied as ports of
//! what the C++ exe does for human input (design §4.5): the `CvNet*::Execute` net messages
//! (CvMessageData.cpp) and the exe-side helpers that send them (`CvGame::selectionListMove`,
//! `selectionListGameNetMessage`, `cityPushOrder`, the `handleAction` confirmations, the
//! DECLAREWARMOVE / LOADUNIT / DIPLOVOTE / EVENT popups).
//!
//! Validation runs before any rules call and is pure (`&Game`): ids exist
//! and belong to the human, type indices are in range, and the rules' own `can*` gates pass, as
//! the exe only offers legal actions. A command that would need a C++ confirmation popup returns
//! [`Confirm`] (nothing changes); the client resends it with the confirmation flag.

use std::fmt::Write as _;

use ffh_ai::grand_plan::{self, Orders};
use ffh_core::crusade::lend::LendError;
use ffh_core::crusade::loan::{LoanAnswer, LoanError, LoanMission, LoanProposal, LoanTerms};
use ffh_core::crusade::{CrusadeId, Pledge};
use ffh_core::engagement::{Place, WarTest};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::log::LogEntry;
use ffh_core::structs::*;
use ffh_data::*;

use crate::decision;
use crate::json::{FieldError, Json};
use crate::names;
use crate::selection;

/// A command (design §3). Type-valued fields are typed; data fields whose type depends on
/// another field (a mission's `data1`, an order's `data`) are raw C++ ints.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Right-click move (`selectionListMove`). `declare_war`: `None` asks (DECLAREWARMOVE),
    /// `Some(true)` declares and moves, `Some(false)` is the popup's "no".
    Move { units: Vec<UnitId>, x: i32, y: i32, append: bool, declare_war: Option<bool>, confirm_end_siege: bool },
    /// `declare_war` answers the raid war's question (docs/RAIDS.md, 13.14: a Pillage or a Bombard
    /// the raid war alone refuses, or a go-to onto its city): `None` asks, `Some(true)` declares
    /// war then gives the order, `Some(false)` does nothing. A go-to that carries an answer is the
    /// `move` it is.
    Mission { units: Vec<UnitId>, mission: MissionType, data1: i32, data2: i32, flags: i32, append: bool, declare_war: Option<bool>, confirm_end_siege: bool },
    DoCommand { units: Vec<UnitId>, command: CommandType, data1: i32, data2: i32, alt: bool, confirmed: bool },
    JoinGroup { unit: UnitId, head: Option<UnitId> },
    AutoMission { unit: UnitId },
    PushOrder { city: CityId, order: OrderType, data: i32, alt: bool, shift: bool, ctrl: bool },
    PopOrder { city: CityId, index: i32 },
    /// Puts the queue's order `index` first of the city's own orders (`Game::city_order_first`).
    /// `order` and `data` name the order the player saw there: refused when another one is.
    OrderFirst { city: CityId, index: i32, order: OrderType, data: i32 },
    DoTask { city: CityId, task: TaskType, data1: i32, data2: i32, option: bool, alt: bool, shift: bool, ctrl: bool },
    /// This game's armies (docs/ARMIES.md): form a new army of the units (on one plot).
    ArmyForm { units: Vec<UnitId> },
    /// Split the units off their army into a new one.
    ArmySplit { units: Vec<UnitId> },
    /// The units (army units on one plot, from armies or a garrison) join army `army` there; a
    /// whole army joining another is a merge.
    ArmyJoin { units: Vec<UnitId>, army: ArmyId },
    /// The units (in one of the human's cities) join its garrison.
    ArmyGarrison { units: Vec<UnitId> },
    ArmyRename { army: ArmyId, name: String },
    /// The army's units join the garrison of the nearest city they can reach (they march there).
    ArmyDisband { army: ArmyId },
    /// Upgrade the army's units, the most experienced first, while the gold lasts.
    ArmyUpgrade { army: ArmyId },
    /// A fleet's standing order (docs/NAVAL.md, 7.2): none, Patrol of a sea, Escort of an army
    /// or a group.
    ArmyStation { army: ArmyId, station: ffh_core::army::Station },
    /// Binds summon `spell` to the casters among `units` that know it, or (`None`) releases
    /// their summons (docs/ENGAGEMENTS.md, "Summons").
    BindSummon { units: Vec<UnitId>, spell: Option<SpellType> },
    /// The Break ice order (docs/PORTING.md, "Changes from FFH2"): ship `unit` starts breaking the
    /// Sea Ice of plot (`x`, `y`), one of its targets (`Game::unit_break_ice`; refused with
    /// `Game::unit_break_ice_refusal`).
    BreakIce { unit: UnitId, x: i32, y: i32 },
    /// `unit` starts to cleanse (or `defile`) the Armageddon event of the site it stands on
    /// (docs/ARMAGEDDON_EVENTS.md; `Game::unit_doom_act`, refused with `Game::unit_doom_act_refusal`).
    DoomAct { unit: UnitId, defile: bool },
    /// The Muster order (docs/MUSTER.md, section 3): land army `army`, in a city of the human's,
    /// takes the order with `units` (unit types the city trains into it, in order), or adds them
    /// to the order it holds. All are placed or none (`Game::army_muster`).
    ArmyMuster { army: ArmyId, units: Vec<UnitType> },
    /// Takes the muster pick at `index` of the queue of the city army `army` musters in off
    /// (`Game::army_muster_remove`); taking the last off ends the order.
    ArmyMusterRemove { army: ArmyId, index: i32 },
    /// Military State (docs/MUSTER.md, section 5): land army `army` is given a commission
    /// (`Game::army_commission`; refused with `Game::army_commission_refusal`).
    ArmyCommission { army: ArmyId },
    /// Army `army`'s commission is taken back (`Game::army_decommission`).
    ArmyDecommission { army: ArmyId },
    /// Outpost `city` is raised to a city for its cost in gold (docs/NAVAL.md, 9.2).
    RaiseOutpost { city: CityId },
    /// Trade (docs/TRADE.md, 3.2): Caravan `unit`, standing in a city of the human that can be an
    /// origin, establishes a route to `city`; `cargo` each caravan's (section 5; not built: the
    /// rules refuse any but `[None, None]`, the default when the member is absent).
    EstablishRoute { unit: UnitId, city: CityId, cargo: [Option<BonusType>; 2] },
    /// Trade (docs/TRADE.md, 3.4): the human's route `route` ends, its caravans removed.
    DissolveRoute { route: RouteId },
    /// Trade (docs/TRADE.md, 5, "Fixed"): Caravan `unit`, in no route, standing in the origin of
    /// the human's route `route`, sets both caravans' cargo again and is used up.
    RefitRoute { unit: UnitId, route: RouteId, cargo: [Option<BonusType>; 2] },
    /// Engagement combat (docs/ENGAGEMENTS.md): attack plot `to` (next to the attackers) with
    /// `squad` (`None`: the strongest squad that can; docs/ENGAGEMENTS.md, "Squads"). `by`: an army, the selected units (either one's group launches the attack and moves in when
    /// the plot falls) or a plot. `declare_war` as `move`'s (`None` asks, `Some(false)` is the
    /// popup's "no").
    Engage { by: EngageBy, to: (i32, i32), squad: Option<SquadId>, declare_war: Option<bool> },
    /// Squads (docs/ENGAGEMENTS.md, "Squads"): move unit `unit` to `cell` (`row * 3 + lane`; a
    /// large unit's first; `None`: the first free cell of its best row) of squad `squad` on its
    /// plot. A null squad creates a new formation or releases a companion. Only heroes and
    /// soldiers assigned to their formations can be positioned under Military State.
    SquadMove { unit: UnitId, squad: Option<SquadId>, cell: Option<u8> },
    /// Squad `squad` is arranged by the auto formation again (`Game::squad_set_auto`).
    SquadAuto { squad: SquadId },
    /// Auto-sort (`Game::squad_auto_sort`): the units of `squads` (on one plot) dealt into as few
    /// squads as hold them, each body's apart, all Auto.
    SquadSort { squads: Vec<SquadId> },
    /// This game's governors (docs/GOVERNORS.md): governed city `city` is run for `role` (any
    /// role; the proposal makes the role follow the priorities again).
    GovernRole { city: CityId, role: CityRoleType },
    /// The empire priorities (at most `GOVERNOR_MAX_PRIORITIES` roles, distinct).
    GovernPriorities { roles: Vec<CityRoleType> },
    /// City `city` is handed to a governor (`governed`) or taken back to be run by hand
    /// (`Game::player_set_city_governed`; refused under a governed civic).
    GovernCity { city: CityId, governed: bool },
    /// An empire order in governed city `city` (a unit, a wonder, a palace, a project): ahead of
    /// the governor's choice.
    EmpireOrder { city: CityId, order: OrderType, data: i32 },
    /// Take the empire order at `index` of governed city `city`'s queue off.
    EmpireOrderRemove { city: CityId, index: i32 },
    /// Raids (docs/RAIDS.md, section 4): city `city`'s sally posture (`posture`: `Never`,
    /// `Favoured` or `Always`, `Sally::name`).
    CitySally { city: CityId, posture: ffh_core::raid::Sally },
    /// Set the Planar Gate of city `city` to call `unit` (ffh-core's `ffh::planar_gate`).
    GateCreature { city: CityId, unit: UnitType },
    /// Raze one's own city (docs/ARMAGEDDON_ENDING.md: the demonic side only).
    RazeCity { city: CityId },
    /// Waypoints (docs/ARMIES.md): city `city`'s waypoint, an army of the human's or a plot
    /// (`to`; `None`: none), for the units it trains from now on.
    CityWaypoint { city: CityId, to: Option<WaypointTo> },
    Research { tech: Option<TechType>, shift: bool },
    /// Merged over the current civics.
    UpdateCivics { civics: Vec<CivicType> },
    PercentChange { commerce: CommerceType, change: i32 },
    Convert { religion: Option<ReligionType> },
    DeclareWar { team: TeamId },
    /// Not in C++ (docs/RAIDS.md, 13.14): declare a raid war on `team` (`team_declare_raid`).
    DeclareRaid { team: TeamId },
    /// Not in C++ (docs/VASSALS.md, section 7): `team` capitulates, its capital held long enough; it
    /// cannot refuse, or refuse to talk.
    DemandCapitulation { team: TeamId },
    /// A deal offered to an AI from the diplomacy screen: `give` is what the human gives,
    /// `get` what it asks (items of the two trade tables, `view::diplo`).
    ProposeDeal { to: PlayerId, give: Vec<TradeData>, get: Vec<TradeData> },
    /// Cancel a standing deal with an AI (Civ4's "cancel deal" in the diplomacy screen): only
    /// once it may be cancelled (`deal_is_cancelable`: after `PEACE_TREATY_LENGTH` turns).
    CancelDeal { deal: DealId },
    /// Vassals (docs/VASSALS.md, section 4): form a vassal of these cities of the human's.
    FormVassal { cities: Vec<CityId> },
    /// Vassals (docs/VASSALS.md, section 6): set mandate (0=Economy, 1=Steady, 2=Mobilize) for one
    /// vassal or (`None`) all vassals.
    VassalMandate { vassal: Option<PlayerId>, mandate: u8 },
    /// Vassals (docs/VASSALS.md, section 6): toggle war-of-conquest and/or raid-war offensive
    /// participation for one vassal or (`None`) all vassals.
    VassalOffense { vassal: Option<PlayerId>, war: Option<bool>, raid: Option<bool> },
    /// Vassals (docs/VASSALS.md, section 6): set map waypoint (`none`, `assault`, `defend`,
    /// `support`, `raid`) for one vassal or (`None`) all vassals.
    VassalWaypoint { vassal: Option<PlayerId>, kind: String, target: Option<i64> },
    /// Vassals (docs/VASSALS.md, section 6): transfer a non-capital city intact to an existing
    /// vassal.
    VassalTransferCity { vassal: PlayerId, city: CityId },
    Event { triggered: TriggeredId, event: EventType },
    Vote { vote: VoteId, choice: PlayerVote },
    /// The secretary general's election (BUTTONPOPUP_CHOOSEELECTION): `option` indexes the
    /// selection's resolutions; `None` is the popup's "none" button (no resolution).
    Election { selection: VoteId, option: Option<usize> },
    SetOption { option: PlayerOptionType, value: bool },
    AutoMoves,
    /// `force` skips the end-turn gate (§2.3); `declare_war` answers the raid war's question
    /// (docs/RAIDS.md, 13.14: ending the turn with more squads on a raid war's other side than
    /// it allows makes it a war), which `force` does not skip.
    EndTurn { force: bool, declare_war: bool },
    /// FfH `setAIAutoPlay` (a testing aid).
    AutoPlay { turns: i32 },
    /// Not in C++ (a testing aid, Tools → Armageddon counter): sets the Armageddon counter to
    /// `value` percent of its limit (0..=100, as `get_global_counter` reads it).
    SetArmageddon { value: i32 },
    /// Not in C++ (docs/AI.md, "Orders from outside"): what the AI's grand plan must hold to on the
    /// turns it plays for the human (`autoplay`); empty orders take the last ones back.
    SetPlan { orders: Orders },
    /// Choose one of this city's saved specialty offers (zero-based option index).
    ChooseSpecialty { city: CityId, option: usize },
    /// Not in C++ (docs/CRUSADE.md): answer crusade `crusade`'s call: pledge `strength`
    /// (combat strength x100, as the `crusades` query counts it), or refuse (`None`).
    CrusadeAnswer { crusade: u32, strength: Option<i32> },
    /// Not in C++: lend `units` to crusade `crusade` (each becomes its Host's where it stands).
    /// Lending is war: when not at war with the target yet, `declare_war` must be set (else a
    /// confirmation comes back).
    CrusadeLend { crusade: u32, units: Vec<UnitId> },
    /// Not in C++: propose an allied loan to `to`: the human lends (`lend`) or borrows
    /// `strength` against team `target` for `duration` turns, to attack it or (`defend`) to
    /// defend the borrower; `give` / `get` are trade items the human gives / asks with it;
    /// `units`: the units the human lends (empty: the advisor picks them).
    ProposeLoan { to: PlayerId, lend: bool, target: TeamId, defend: bool, strength: i32, duration: i32, give: Vec<TradeData>, get: Vec<TradeData>, units: Vec<UnitId> },
    /// This game's spells cast at a distance (docs/CARDS.md, section 3): unit `unit` casts
    /// `spell` (one with a `target`) at `target`, one of the spell's valid targets for it
    /// (`unit_spell_targets`). A world or card spell asks first (`confirmed`).
    CastAt { unit: UnitId, spell: SpellType, target: TargetRef, confirmed: bool },
    /// This game's (docs/CARDS.md, "World rituals"): place world spell `spell` (one the player
    /// places with its ritual's charge, `place_on_charge`: Wellspring) at `target`, one of its
    /// valid targets (`Game::player_place_targets`). No unit casts it.
    Place { spell: SpellType, target: TargetRef },
}

/// What a spell is cast at, as the protocol names it (`cast_at`'s `target`): `{"plot": {"x": x,
/// "y": y}}` (or `[x, y]`), `{"city": id}`, `{"unit": id}`, `{"player": id}` or `{"choice": n}` (one
/// of the spell's own numbered options). Validation resolves it to a `SpellTarget`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetRef {
    Plot(i32, i32),
    City(CityId),
    Unit(UnitId),
    Player(PlayerId),
    Choice(i32),
}

impl TargetRef {
    /// The protocol's form of a rules target.
    pub fn of(g: &Game, t: SpellTarget) -> TargetRef {
        match t {
            SpellTarget::Plot(p) => {
                let (x, y) = g.map.xy(p);
                TargetRef::Plot(x, y)
            }
            SpellTarget::City(c) => TargetRef::City(c),
            SpellTarget::Unit(u) => TargetRef::Unit(u),
            SpellTarget::Player(p) => TargetRef::Player(p),
            SpellTarget::Choice(i) => TargetRef::Choice(i),
        }
    }

    /// The canonical form (`{"plot": {"x": x, "y": y}}`, `{"city": id}`, ...).
    pub fn to_json(&self) -> Json {
        match *self {
            TargetRef::Plot(x, y) => crate::jobj! { "plot" => plot_json(x, y) },
            TargetRef::City(c) => crate::jobj! { "city" => c },
            TargetRef::Unit(u) => crate::jobj! { "unit" => u },
            TargetRef::Player(p) => crate::jobj! { "player" => p },
            TargetRef::Choice(i) => crate::jobj! { "choice" => i },
        }
    }

    /// Decodes member `key`: an object with exactly one of `plot`, `city`, `unit`, `player` and
    /// `choice`.
    pub fn from_json(j: &Json, key: &str) -> Result<TargetRef, FieldError> {
        let v = j.req_value(key)?;
        let wrong = || FieldError::wrong(key, "a target: {\"plot\": {\"x\": x, \"y\": y}}, {\"city\": id}, {\"unit\": id}, {\"player\": id} or {\"choice\": n}", v);
        let members = v.as_obj().ok_or_else(wrong)?;
        let [(k, _)] = members else { return Err(wrong()) };
        Ok(match k.as_str() {
            "plot" => {
                let (x, y) = plot_field(v, "plot")?.ok_or_else(wrong)?;
                TargetRef::Plot(x, y)
            }
            "city" => TargetRef::City(v.req("city")?),
            "unit" => TargetRef::Unit(v.req("unit")?),
            "player" => TargetRef::Player(v.req("player")?),
            "choice" => TargetRef::Choice(v.req("choice")?),
            _ => return Err(wrong()),
        })
    }

    /// The rules target (a plot must be on the map; the spell's targets check the rest).
    pub fn resolve(&self, g: &Game) -> Result<SpellTarget, CmdErr> {
        Ok(match *self {
            TargetRef::Plot(x, y) => SpellTarget::Plot(on_map(g, x, y)?),
            TargetRef::City(c) => SpellTarget::City(c),
            TargetRef::Unit(u) => SpellTarget::Unit(u),
            TargetRef::Player(p) => SpellTarget::Player(p),
            TargetRef::Choice(i) => SpellTarget::Choice(i),
        })
    }

    /// For people (`journal print`).
    pub fn describe(&self) -> String {
        match *self {
            TargetRef::Plot(x, y) => format!("plot ({x}, {y})"),
            TargetRef::City(c) => format!("city {}", c.0),
            TargetRef::Unit(u) => format!("unit {}", u.0),
            TargetRef::Player(p) => format!("player {}", p.0),
            TargetRef::Choice(i) => format!("option {i}"),
        }
    }
}

/// Who launches an `engage` (and whose attack an `engage_preview` plans): an army, the selected
/// units, or the player's units on a plot (`from`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngageBy {
    Army(ArmyId),
    Units(Vec<UnitId>),
    From(i32, i32),
}

impl EngageBy {
    /// Decodes `army`, `units` or `from` (exactly one) of a request.
    pub fn from_json(j: &Json) -> Result<EngageBy, FieldError> {
        let army: Option<ArmyId> = j.opt("army")?;
        let units: Option<Vec<UnitId>> = j.opt("units")?;
        let from = plot_field(j, "from")?;
        match (army, units, from) {
            (Some(a), None, None) => Ok(EngageBy::Army(a)),
            (None, Some(u), None) => Ok(EngageBy::Units(u)),
            (None, None, Some((x, y))) => Ok(EngageBy::From(x, y)),
            _ => Err(FieldError::new("army", "give exactly one of `army`, `units` and `from`")),
        }
    }

    /// Adds its member (the canonical form) to `j`.
    pub fn put(&self, j: Json) -> Json {
        match self {
            EngageBy::Army(a) => j.with("army", *a),
            EngageBy::Units(u) => j.with("units", Json::Arr(u.iter().map(|&x| Json::from(x)).collect())),
            EngageBy::From(x, y) => j.with("from", plot_json(*x, *y)),
        }
    }
}

/// A formation as the protocol writes it: `[{"unit": u, "lane": l, "row": r}, ...]`.
pub fn formation_json(f: &[Place]) -> Json {
    Json::Arr(f.iter().map(|p| crate::jobj! { "unit" => p.unit, "lane" => p.lane as i32, "row" => p.row as i32 }).collect())
}

/// A plot member: `{"x": x, "y": y}` (or `[x, y]`); `None` when absent or null.
pub fn plot_field(j: &Json, key: &str) -> Result<Option<(i32, i32)>, FieldError> {
    let Some(v) = j.opt_value(key)?.filter(|v| !v.is_null()) else { return Ok(None) };
    let wrong = || FieldError::wrong(key, "a plot {\"x\": x, \"y\": y}", v);
    let (x, y) = match v.as_arr() {
        Some([x, y]) => (x.as_i64(), y.as_i64()),
        Some(_) => return Err(wrong()),
        None => (v.get("x").and_then(Json::as_i64), v.get("y").and_then(Json::as_i64)),
    };
    match (x.and_then(|x| i32::try_from(x).ok()), y.and_then(|y| i32::try_from(y).ok())) {
        (Some(x), Some(y)) => Ok(Some((x, y))),
        _ => Err(wrong()),
    }
}

/// A plot as the protocol writes it: `{"x": x, "y": y}`.
pub fn plot_json(x: i32, y: i32) -> Json {
    crate::jobj! { "x" => x, "y" => y }
}

/// A confirmation the C++ asks before acting (a popup); the command is resent with its flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Confirm {
    /// Moving these soldiers ends investment of a starving city. Resend with `confirm_end_siege`.
    EndSiege { cities: Vec<crate::view::sieges::EndSiege> },
    /// DECLAREWARMOVE: resend `move` with `declare_war: true` (or `false`; then the units still
    /// move when `move_anyway`, the popup's `getOption2`: the target plot is not that team's).
    DeclareWar { team: TeamId, move_anyway: bool, standing: Vec<String> },
    /// CONFIRMCOMMAND (`bConfirmCommand`: delete): resend with `confirmed: true`.
    Command { command: CommandType },
    /// CONFIRMCASTGLOBAL: resend with `confirmed: true`.
    CastGlobal { spell: SpellType },
    /// CONFIRMCASTWAR: the cast declares war on `teams`, and may start one with `may` (a roll
    /// decides).
    CastWar { spell: SpellType, teams: Vec<TeamId>, may: Vec<TeamId> },
    /// LOADUNIT: pick a transport, then send `do_command COMMAND_LOAD_UNIT` with `data1` = its
    /// owner and `data2` = its id.
    LoadUnit { transports: Vec<UnitId> },
    /// The end-turn gate (§2.3): resend with `force: true`.
    EndTurn { events: usize, votes: usize, elections: usize, research: bool, ready_units: usize, crusade_calls: usize },
    /// Not in C++: the other side's counter-offer to a `propose_loan`: resend the `propose_loan`
    /// with these terms ([`Confirm::to_json`] gives the command as `cmd`) to accept it.
    LoanCounter { to: PlayerId, lend: bool, target: TeamId, defend: bool, strength: i32, strength_text: String, duration: i32, give: Vec<TradeData>, get: Vec<TradeData>, units: Vec<UnitId> },
    /// Not in C++ (docs/RAIDS.md, 13.14): ending the turn turns these raid wars (`(team, squads
    /// on its land)`) into wars; `lines`: the question's (`view::raid_war::over_cap_lines`).
    /// Resend `end_turn` with `declare_war: true`.
    RaidCap { wars: Vec<(TeamId, i32)>, lines: Vec<String>, standing: Vec<String> },
    /// Not in C++ (docs/RAIDS.md, 13.14): the move or attack goes onto `city` of `team`, in a raid
    /// war with the human, which no raid attacks: resend with `declare_war: true` (the raid war
    /// becomes a war, then the order goes on). `text`: `You are in a raid war with the
    /// Bannor. Attacking Vallus turns it into a full war.`
    RaidCity { team: TeamId, city: CityId, text: String, standing: Vec<String> },
    /// Not in C++ (docs/RAIDS.md, 13.14): the Pillage is of a Trading Post of `team`, in a raid war
    /// with the human: resend the `mission` with `declare_war: true` (the
    /// raid war becomes a war, then the pillage goes on). `text`: `You are in a raid war with the
    /// Bannor. Pillaging their Trading Post turns it into a full war.`
    RaidPillage { team: TeamId, text: String, standing: Vec<String> },
}

/// Lines as a JSON array.
fn lines_json(lines: &[String]) -> Json {
    Json::Arr(lines.iter().map(|l| Json::from(l.as_str())).collect())
}

impl Confirm {
    pub fn to_json(&self) -> Json {
        match self {
            Confirm::EndSiege { cities } => crate::jobj! { "kind" => "end_siege", "cities" => Json::Arr(cities.iter().map(|c| c.to_json()).collect()) },
            Confirm::DeclareWar { team, move_anyway, standing } => crate::jobj! { "kind" => "declare_war", "team" => *team, "move_anyway" => *move_anyway, "standing" => lines_json(standing) },
            Confirm::Command { command } => crate::jobj! { "kind" => "command", "command" => Json::idx(*command) },
            Confirm::CastGlobal { spell } => crate::jobj! { "kind" => "cast_global", "spell" => Json::idx(*spell) },
            Confirm::CastWar { spell, teams, may } => crate::jobj! { "kind" => "cast_war", "spell" => Json::idx(*spell), "teams" => teams.clone(), "may" => may.clone() },
            Confirm::LoadUnit { transports } => crate::jobj! { "kind" => "load_unit", "transports" => transports.clone() },
            Confirm::EndTurn { events, votes, elections, research, ready_units, crusade_calls } => crate::jobj! {
                "kind" => "end_turn", "events" => *events, "votes" => *votes, "elections" => *elections, "research" => *research, "ready_units" => *ready_units,
                "crusade_calls" => *crusade_calls,
            },
            Confirm::LoanCounter { to, lend, target, defend, strength, strength_text, duration, give, get, units } => {
                let cmd = Command::ProposeLoan {
                    to: *to,
                    lend: *lend,
                    target: *target,
                    defend: *defend,
                    strength: *strength,
                    duration: *duration,
                    give: give.clone(),
                    get: get.clone(),
                    units: units.clone(),
                };
                crate::jobj! { "kind" => "loan_counter", "cmd" => cmd.to_json(), "strength_text" => strength_text.as_str() }
            }
            Confirm::RaidCap { wars, lines, standing } => crate::jobj! {
                "kind" => "raid_cap",
                "wars" => Json::Arr(wars.iter().map(|&(t, n)| crate::jobj! { "team" => t, "squads" => n }).collect()),
                "lines" => lines_json(lines),
                "standing" => lines_json(standing),
            },
            Confirm::RaidCity { team, city, text, standing } => crate::jobj! { "kind" => "raid_city", "team" => *team, "city" => *city, "text" => text.as_str(), "standing" => lines_json(standing) },
            Confirm::RaidPillage { team, text, standing } => crate::jobj! { "kind" => "raid_pillage", "team" => *team, "text" => text.as_str(), "standing" => lines_json(standing) },
        }
    }
}

/// A command's result.
#[derive(Clone, Debug, PartialEq)]
pub enum CmdOk {
    /// Applied; `log` holds the messages it produced for the human; `battle`, the report of the
    /// engagement the human launched with it (`engage`, or a `move` into an enemy plot under
    /// engagements; the first, if the command led to several).
    Applied { log: Vec<LogEntry>, accepted: Option<bool>, battle: Option<u32> },
    /// Nothing changed: the C++ would ask first.
    NeedsConfirm(Confirm),
}

/// Why a command was refused (nothing changed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CmdErr {
    /// The human does not have control (the game runs, or is over).
    NotYourTurn,
    /// A blocking decision is open.
    DecisionPending,
    /// Malformed: unknown command, missing field, type or index out of range.
    Invalid(String),
    /// An id of someone else's unit, city or deal.
    NotOwner,
    /// An id that does not exist (any more).
    Gone,
    /// Well-formed but not possible now (the rules' gate refuses).
    Cannot(String),
}

impl CmdErr {
    /// The protocol error code.
    pub fn code(&self) -> &'static str {
        match self {
            CmdErr::NotYourTurn => "not_your_turn",
            CmdErr::DecisionPending => "decision_pending",
            CmdErr::Invalid(_) => "invalid",
            CmdErr::NotOwner => "not_owner",
            CmdErr::Gone => "gone",
            CmdErr::Cannot(_) => "cannot",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            CmdErr::Invalid(s) | CmdErr::Cannot(s) => s.clone(),
            CmdErr::NotYourTurn => "the human does not have control".into(),
            CmdErr::DecisionPending => "a decision must be answered first".into(),
            CmdErr::NotOwner => "not yours".into(),
            CmdErr::Gone => "no such object".into(),
        }
    }
}

impl std::fmt::Display for CmdErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.detail())
    }
}

impl From<FieldError> for CmdErr {
    fn from(e: FieldError) -> CmdErr {
        CmdErr::Invalid(e.to_string())
    }
}

fn invalid(s: impl Into<String>) -> CmdErr {
    CmdErr::Invalid(s.into())
}

/// The promote command's refusal for a unit whose promotions the rules pick (docs/MUSTER.md,
/// section 8: `Game::unit_promotion_is_automatic`).
pub const AUTOMATIC_PROMOTIONS: &str = "Promotions are automatic in an army.";

/// The refusal to cancel a vassal deal, and the note on its row (docs/VASSALS.md).
pub const VASSAL_PERMANENT: &str = "A vassal agreement is permanent.";

fn cannot(s: impl Into<String>) -> CmdErr {
    CmdErr::Cannot(s.into())
}

/// Every command name (`c`), including the not yet available `propose_deal` (P3).
pub const COMMAND_NAMES: &[&str] = &[
    "move",
    "mission",
    "do_command",
    "join_group",
    "auto_mission",
    "push_order",
    "pop_order",
    "order_first",
    "do_task",
    "army_form",
    "army_split",
    "army_join",
    "army_garrison",
    "army_rename",
    "army_disband",
    "army_upgrade",
    "army_station",
    "army_muster",
    "army_muster_remove",
    "army_commission",
    "army_decommission",
    "raise_outpost",
    "establish_route",
    "dissolve_route",
    "refit_route",
    "engage",
    "squad_move",
    "squad_auto",
    "squad_sort",
    "govern_role",
    "govern_priorities",
    "govern_city",
    "empire_order",
    "empire_order_remove",
    "city_sally",
    "gate_creature",
    "raze_city",
    "city_waypoint",
    "bind_summon",
    "break_ice",
    "doom_act",
    "research",
    "update_civics",
    "percent_change",
    "convert",
    "declare_war",
    "declare_raid",
    "demand_capitulation",
    "propose_deal",
    "cancel_deal",
    "form_vassal",
    "vassal_mandate",
    "vassal_offense",
    "vassal_waypoint",
    "vassal_transfer_city",
    "event",
    "vote",
    "election",
    "set_option",
    "auto_moves",
    "end_turn",
    "autoplay",
    "set_armageddon",
    "set_plan",
    "choose_specialty",
    "crusade_answer",
    "crusade_lend",
    "propose_loan",
    "cast_at",
    "place",
];

/// The members of each command besides `c` (in the order of [`COMMAND_NAMES`]). A request
/// object may also carry the envelope's `id` and `k`; any other member is refused, so that a
/// misspelt flag is an error instead of its default.
pub const COMMAND_FIELDS: &[(&str, &[&str])] = &[
    ("move", &["units", "x", "y", "append", "declare_war", "confirm_end_siege"]),
    ("mission", &["units", "mission", "data1", "data2", "flags", "append", "declare_war", "confirm_end_siege"]),
    ("do_command", &["units", "command", "data1", "data2", "alt", "confirmed"]),
    ("join_group", &["unit", "head"]),
    ("auto_mission", &["unit"]),
    ("push_order", &["city", "order", "data", "alt", "shift", "ctrl"]),
    ("pop_order", &["city", "index"]),
    ("order_first", &["city", "index", "order", "data"]),
    ("do_task", &["city", "task", "data1", "data2", "option", "alt", "shift", "ctrl"]),
    ("army_form", &["units"]),
    ("army_split", &["units"]),
    ("army_join", &["units", "army"]),
    ("army_garrison", &["units"]),
    ("army_rename", &["army", "name"]),
    ("army_disband", &["army"]),
    ("army_upgrade", &["army"]),
    ("army_station", &["army", "station"]),
    ("army_muster", &["army", "units"]),
    ("army_muster_remove", &["army", "index"]),
    ("army_commission", &["army"]),
    ("army_decommission", &["army"]),
    ("raise_outpost", &["city"]),
    ("establish_route", &["unit", "city", "cargo"]),
    ("dissolve_route", &["route"]),
    ("refit_route", &["unit", "route", "cargo"]),
    ("engage", &["army", "units", "from", "to", "squad", "declare_war"]),
    ("squad_move", &["unit", "squad", "cell"]),
    ("squad_auto", &["squad"]),
    ("squad_sort", &["squads"]),
    ("govern_role", &["city", "role"]),
    ("govern_priorities", &["roles"]),
    ("govern_city", &["city", "governed"]),
    ("empire_order", &["city", "order", "data"]),
    ("empire_order_remove", &["city", "index"]),
    ("city_sally", &["city", "posture"]),
    ("gate_creature", &["city", "unit"]),
    ("raze_city", &["city"]),
    ("city_waypoint", &["city", "to"]),
    ("bind_summon", &["units", "spell"]),
    ("break_ice", &["unit", "x", "y"]),
    ("doom_act", &["unit", "defile"]),
    ("research", &["tech", "shift"]),
    ("update_civics", &["civics"]),
    ("percent_change", &["commerce", "change"]),
    ("convert", &["religion"]),
    ("declare_war", &["team"]),
    ("declare_raid", &["team"]),
    ("demand_capitulation", &["team"]),
    ("propose_deal", &["to", "give", "get"]),
    ("cancel_deal", &["deal"]),
    ("form_vassal", &["cities"]),
    ("vassal_mandate", &["vassal", "mandate"]),
    ("vassal_offense", &["vassal", "war", "raid"]),
    ("vassal_waypoint", &["vassal", "kind", "target"]),
    ("vassal_transfer_city", &["vassal", "city"]),
    ("event", &["triggered", "event"]),
    ("vote", &["vote", "choice"]),
    ("election", &["selection", "option"]),
    ("set_option", &["option", "value"]),
    ("auto_moves", &[]),
    ("end_turn", &["force", "declare_war"]),
    ("autoplay", &["turns"]),
    ("set_armageddon", &["value"]),
    ("set_plan", &["route", "step", "target", "unit", "goal", "turns", "garrison"]),
    ("choose_specialty", &["city", "option"]),
    ("crusade_answer", &["crusade", "strength"]),
    ("crusade_lend", &["crusade", "units"]),
    ("propose_loan", &["to", "lend", "target", "mission", "strength", "duration", "give", "get", "units"]),
    ("cast_at", &["unit", "spell", "target", "confirmed"]),
    ("place", &["spell", "target"]),
];

/// The envelope's members a command or query object may carry (`transport::Request`).
pub const ENVELOPE_FIELDS: &[&str] = &["id", "k"];

// ---------------------------------------------------------------------------------------------
// Decoding and the canonical form
// ---------------------------------------------------------------------------------------------

/// A data field: an int, or (when `T` is given) a type name of that kind.
fn typed_data<T: names::Named>(d: &GameData, j: &Json, key: &str) -> Result<i32, FieldError> {
    match j.opt_value(key)? {
        None => Ok(-1),
        Some(Json::Str(_)) => names::field::<T>(d, j, key).map(|t| t.idx() as i32),
        Some(_) => j.req::<i32>(key),
    }
}

/// A list of trade items (`propose_deal`, `propose_loan`); absent = none.
pub(crate) fn trade_items(d: &GameData, j: &Json, key: &str) -> Result<Vec<TradeData>, FieldError> {
    j.opt_value(key)?.map_or(Ok(Vec::new()), |v| {
        let list = v.as_arr().ok_or_else(|| FieldError::wrong(key, "an array of trade items", v))?;
        list.iter().map(|t| crate::view::diplo::trade_item_from_json(d, t).map_err(|e| FieldError::new(key, e.to_string()))).collect()
    })
}

/// The `garrison` of `set_plan`: `[{city, units}]`, absent or null for none.
fn garrisons(j: &Json) -> Result<Vec<(CityId, i32)>, FieldError> {
    j.opt_value("garrison")?.map_or(Ok(Vec::new()), |v| {
        let list = v.as_arr().ok_or_else(|| FieldError::wrong("garrison", "an array of {city, units}", v))?;
        list.iter().map(|x| Ok((x.req("city")?, x.req("units")?))).collect::<Result<_, FieldError>>().map_err(|e| FieldError::new("garrison", e.to_string()))
    })
}

/// `data1` of a mission: a type name is accepted where the mission's data is a type.
fn mission_data1(d: &GameData, j: &Json, m: MissionType) -> Result<i32, FieldError> {
    match m {
        MissionType::MISSION_BUILD => typed_data::<BuildType>(d, j, "data1"),
        MissionType::MISSION_SPREAD => typed_data::<ReligionType>(d, j, "data1"),
        MissionType::MISSION_SPREAD_CORPORATION => typed_data::<CorporationType>(d, j, "data1"),
        MissionType::MISSION_JOIN => typed_data::<SpecialistType>(d, j, "data1"),
        MissionType::MISSION_CONSTRUCT => typed_data::<BuildingType>(d, j, "data1"),
        _ => j.get_or("data1", -1),
    }
}

fn command_data1(d: &GameData, j: &Json, c: CommandType) -> Result<i32, FieldError> {
    match c {
        CommandType::COMMAND_PROMOTION => typed_data::<PromotionType>(d, j, "data1"),
        CommandType::COMMAND_UPGRADE => typed_data::<UnitType>(d, j, "data1"),
        CommandType::COMMAND_CAST | CommandType::COMMAND_AUTOMATE_SPELL => typed_data::<SpellType>(d, j, "data1"),
        CommandType::COMMAND_AUTOMATE => typed_data::<AutomateType>(d, j, "data1"),
        _ => j.get_or("data1", -1),
    }
}

pub(crate) fn order_data(d: &GameData, j: &Json, o: OrderType) -> Result<i32, FieldError> {
    match o {
        OrderType::ORDER_TRAIN => typed_data::<UnitType>(d, j, "data"),
        OrderType::ORDER_CONSTRUCT => typed_data::<BuildingType>(d, j, "data"),
        OrderType::ORDER_CREATE => typed_data::<ProjectType>(d, j, "data"),
        OrderType::ORDER_MAINTAIN => typed_data::<ProcessType>(d, j, "data"),
        _ => j.get_or("data", -1),
    }
}

/// A fleet's standing order (docs/NAVAL.md, 7.2) or a land army's Raid (docs/RAIDS.md) as
/// `army_station` takes it: null (none), `{"patrol": sea}`, `{"escort": army}`,
/// `{"escort_group": group}`, `{"escort_caravan": route, "slot": 0 | 1}` (docs/TRADE.md 4.4: a
/// fleet or a land army) or `{"raid": city}`.
pub fn station_json(station: ffh_core::army::Station) -> Json {
    use ffh_core::army::{EscortTarget, Station};
    match station {
        Station::None => Json::Null,
        Station::Patrol(s) => crate::jobj! { "patrol" => s.idx() },
        Station::Escort(EscortTarget::Army(a)) => crate::jobj! { "escort" => a },
        Station::Escort(EscortTarget::Group(g)) => crate::jobj! { "escort_group" => g },
        Station::Escort(EscortTarget::Caravan(r, slot)) => crate::jobj! { "escort_caravan" => r, "slot" => slot as i32 },
        Station::Raid(c) => crate::jobj! { "raid" => c },
        Station::Muster(c) => crate::jobj! { "muster" => c },
    }
}

/// The `station` field of `army_station` ([`station_json`]'s form).
fn station_field(j: &Json) -> Result<ffh_core::army::Station, FieldError> {
    use ffh_core::army::{EscortTarget, Station};
    match j.opt_value("station")? {
        None | Some(Json::Null) => Ok(Station::None),
        Some(v) => {
            if let Some(s) = v.opt::<i32>("patrol")? {
                if s < 0 {
                    return Err(FieldError::wrong("station", "a sea index", v));
                }
                Ok(Station::Patrol(SeaId::from_usize(s as usize)))
            } else if let Some(a) = v.opt::<ArmyId>("escort")? {
                Ok(Station::Escort(EscortTarget::Army(a)))
            } else if let Some(g) = v.opt::<GroupId>("escort_group")? {
                Ok(Station::Escort(EscortTarget::Group(g)))
            } else if let Some(r) = v.opt::<RouteId>("escort_caravan")? {
                let slot: i32 = v.req("slot").map_err(|_| FieldError::wrong("station", "{\"escort_caravan\": route, \"slot\": 0 or 1}", v))?;
                if !(0..2).contains(&slot) {
                    return Err(FieldError::wrong("station", "a slot of 0 or 1", v));
                }
                Ok(Station::Escort(EscortTarget::Caravan(r, slot as u8)))
            } else if let Some(c) = v.opt::<CityId>("raid")? {
                Ok(Station::Raid(c))
            } else if let Some(c) = v.opt::<CityId>("muster")? {
                // (Read, and refused when given: `army_muster` takes the order.)
                Ok(Station::Muster(c))
            } else {
                Err(FieldError::wrong("station", "{\"patrol\": sea}, {\"escort\": army}, {\"escort_group\": group}, {\"escort_caravan\": route, \"slot\": n}, {\"raid\": city}, {\"muster\": city} or null", v))
            }
        }
    }
}

/// The `cargo` field of `establish_route` (docs/TRADE.md, section 5): absent or `null` is no cargo
/// for either caravan; else an array of 2, each a resource (name or index) or `null`.
fn cargo_field(d: &GameData, j: &Json) -> Result<[Option<BonusType>; 2], FieldError> {
    let Some(v) = j.opt_value("cargo")?.filter(|v| !v.is_null()) else { return Ok([None, None]) };
    let Some(a) = v.as_arr().filter(|a| a.len() == 2) else { return Err(FieldError::wrong("cargo", "an array of 2 resources or nulls", v)) };
    let one = |i: usize| names::decode_opt::<BonusType>(d, &a[i]).map_err(|e| FieldError::new("cargo", format!("element {i}: {e}")));
    Ok([one(0)?, one(1)?])
}

/// The `posture` field of `city_sally`: a posture's name (`Never`, `Favoured`, `Always`).
/// A city's waypoint as `city_waypoint` takes it (`to`): an army of the human's, or a plot by its
/// coordinates (checked against the map when the command is validated).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaypointTo {
    Army(ArmyId),
    Plot(i32, i32),
}

impl WaypointTo {
    /// `{"army": id}` or `{"plot": [x, y]}`.
    pub fn to_json(self) -> Json {
        match self {
            WaypointTo::Army(a) => crate::jobj! { "army" => a },
            WaypointTo::Plot(x, y) => crate::jobj! { "plot" => crate::jarr![x, y] },
        }
    }

    /// The rules' waypoint (`None`: a plot off the map).
    pub fn resolve(self, g: &Game) -> Option<ffh_core::army::Waypoint> {
        match self {
            WaypointTo::Army(a) => Some(ffh_core::army::Waypoint::Army(a)),
            WaypointTo::Plot(x, y) => g.map.plot_xy(x, y).map(ffh_core::army::Waypoint::Plot),
        }
    }
}

/// The `to` field of `city_waypoint`: null, `{"army": id}` or `{"plot": [x, y]}`.
fn waypoint_field(j: &Json) -> Result<Option<WaypointTo>, FieldError> {
    let Some(v) = j.opt_value("to")?.filter(|v| !v.is_null()) else { return Ok(None) };
    if let Some(a) = v.opt::<ArmyId>("army")? {
        return Ok(Some(WaypointTo::Army(a)));
    }
    if let Some((x, y)) = plot_field(v, "plot")? {
        return Ok(Some(WaypointTo::Plot(x, y)));
    }
    Err(FieldError::wrong("to", "null, {\"army\": id} or {\"plot\": [x, y]}", v))
}

fn sally_field(j: &Json) -> Result<ffh_core::raid::Sally, FieldError> {
    let name: String = j.req("posture")?;
    ffh_core::raid::Sally::from_name(&name).ok_or_else(|| FieldError::new("posture", format!("expected Never, Favoured or Always, got {name:?}")))
}

fn task_data1(d: &GameData, j: &Json, t: TaskType) -> Result<i32, FieldError> {
    match t {
        TaskType::TASK_CONSCRIPT => typed_data::<UnitType>(d, j, "data1"),
        TaskType::TASK_HURRY => typed_data::<HurryType>(d, j, "data1"),
        TaskType::TASK_SET_EMPHASIZE => typed_data::<EmphasizeType>(d, j, "data1"),
        TaskType::TASK_CHANGE_SPECIALIST => typed_data::<SpecialistType>(d, j, "data1"),
        // The only value the exe sends (`liberate(iData1 != 0)`).
        TaskType::TASK_LIBERATE => j.get_or("data1", 0),
        _ => j.get_or("data1", -1),
    }
}

impl Command {
    /// The protocol name (`c`).
    pub fn name(&self) -> &'static str {
        match self {
            Command::Move { .. } => "move",
            Command::Mission { .. } => "mission",
            Command::DoCommand { .. } => "do_command",
            Command::JoinGroup { .. } => "join_group",
            Command::AutoMission { .. } => "auto_mission",
            Command::PushOrder { .. } => "push_order",
            Command::PopOrder { .. } => "pop_order",
            Command::OrderFirst { .. } => "order_first",
            Command::DoTask { .. } => "do_task",
            Command::ArmyForm { .. } => "army_form",
            Command::ArmySplit { .. } => "army_split",
            Command::ArmyJoin { .. } => "army_join",
            Command::ArmyGarrison { .. } => "army_garrison",
            Command::ArmyRename { .. } => "army_rename",
            Command::ArmyDisband { .. } => "army_disband",
            Command::ArmyUpgrade { .. } => "army_upgrade",
            Command::ArmyStation { .. } => "army_station",
            Command::BindSummon { .. } => "bind_summon",
            Command::BreakIce { .. } => "break_ice",
            Command::DoomAct { .. } => "doom_act",
            Command::ArmyMuster { .. } => "army_muster",
            Command::ArmyMusterRemove { .. } => "army_muster_remove",
            Command::ArmyCommission { .. } => "army_commission",
            Command::ArmyDecommission { .. } => "army_decommission",
            Command::RaiseOutpost { .. } => "raise_outpost",
            Command::EstablishRoute { .. } => "establish_route",
            Command::DissolveRoute { .. } => "dissolve_route",
            Command::RefitRoute { .. } => "refit_route",
            Command::Engage { .. } => "engage",
            Command::SquadMove { .. } => "squad_move",
            Command::SquadAuto { .. } => "squad_auto",
            Command::SquadSort { .. } => "squad_sort",
            Command::GovernRole { .. } => "govern_role",
            Command::GovernPriorities { .. } => "govern_priorities",
            Command::GovernCity { .. } => "govern_city",
            Command::EmpireOrder { .. } => "empire_order",
            Command::EmpireOrderRemove { .. } => "empire_order_remove",
            Command::CitySally { .. } => "city_sally",
            Command::GateCreature { .. } => "gate_creature",
            Command::RazeCity { .. } => "raze_city",
            Command::CityWaypoint { .. } => "city_waypoint",
            Command::Research { .. } => "research",
            Command::UpdateCivics { .. } => "update_civics",
            Command::PercentChange { .. } => "percent_change",
            Command::Convert { .. } => "convert",
            Command::DeclareWar { .. } => "declare_war",
            Command::DeclareRaid { .. } => "declare_raid",
            Command::DemandCapitulation { .. } => "demand_capitulation",
            Command::ProposeDeal { .. } => "propose_deal",
            Command::CancelDeal { .. } => "cancel_deal",
            Command::FormVassal { .. } => "form_vassal",
            Command::VassalMandate { .. } => "vassal_mandate",
            Command::VassalOffense { .. } => "vassal_offense",
            Command::VassalWaypoint { .. } => "vassal_waypoint",
            Command::VassalTransferCity { .. } => "vassal_transfer_city",
            Command::Event { .. } => "event",
            Command::Vote { .. } => "vote",
            Command::Election { .. } => "election",
            Command::SetOption { .. } => "set_option",
            Command::AutoMoves => "auto_moves",
            Command::EndTurn { .. } => "end_turn",
            Command::AutoPlay { .. } => "autoplay",
            Command::SetArmageddon { .. } => "set_armageddon",
            Command::SetPlan { .. } => "set_plan",
            Command::ChooseSpecialty { .. } => "choose_specialty",
            Command::CrusadeAnswer { .. } => "crusade_answer",
            Command::CrusadeLend { .. } => "crusade_lend",
            Command::ProposeLoan { .. } => "propose_loan",
            Command::CastAt { .. } => "cast_at",
            Command::Place { .. } => "place",
        }
    }

    /// Decodes a request object (`{"c": "move", ...}`; other members such as `id` and `k` are
    /// ignored). Type references are names or indices.
    pub fn from_json(d: &GameData, j: &Json) -> Result<Command, CmdErr> {
        let c = j.req_str("c")?;
        if let Some((_, fields)) = COMMAND_FIELDS.iter().find(|(name, _)| *name == c) {
            let known: Vec<&str> = ["c"].iter().chain(ENVELOPE_FIELDS).chain(fields.iter()).copied().collect();
            j.only(&known)?;
        }
        let flag = |k: &str| j.get_or(k, false);
        Ok(match c {
            "move" => Command::Move {
                units: j.req("units")?,
                x: j.req("x")?,
                y: j.req("y")?,
                append: flag("append")?,
                declare_war: j.opt("declare_war")?,
                confirm_end_siege: flag("confirm_end_siege")?,
            },
            "mission" => {
                let mission = names::field::<MissionType>(d, j, "mission")?;
                Command::Mission {
                    units: j.req("units")?,
                    mission,
                    data1: mission_data1(d, j, mission)?,
                    data2: j.get_or("data2", -1)?,
                    flags: j.get_or("flags", 0)?,
                    append: flag("append")?,
                    declare_war: j.opt("declare_war")?,
                    confirm_end_siege: flag("confirm_end_siege")?,
                }
            }
            "do_command" => {
                let command = names::field::<CommandType>(d, j, "command")?;
                Command::DoCommand {
                    units: j.req("units")?,
                    command,
                    data1: command_data1(d, j, command)?,
                    data2: j.get_or("data2", -1)?,
                    alt: flag("alt")?,
                    confirmed: flag("confirmed")?,
                }
            }
            "join_group" => Command::JoinGroup { unit: j.req("unit")?, head: j.opt("head")? },
            "auto_mission" => Command::AutoMission { unit: j.req("unit")? },
            "push_order" => {
                let order = names::field::<OrderType>(d, j, "order")?;
                Command::PushOrder { city: j.req("city")?, order, data: order_data(d, j, order)?, alt: flag("alt")?, shift: flag("shift")?, ctrl: flag("ctrl")? }
            }
            "pop_order" => Command::PopOrder { city: j.req("city")?, index: j.req("index")? },
            "order_first" => {
                let order = names::field::<OrderType>(d, j, "order")?;
                Command::OrderFirst { city: j.req("city")?, index: j.req("index")?, order, data: order_data(d, j, order)? }
            }
            "do_task" => {
                let task = names::field::<TaskType>(d, j, "task")?;
                Command::DoTask {
                    city: j.req("city")?,
                    task,
                    data1: task_data1(d, j, task)?,
                    data2: j.get_or("data2", -1)?,
                    option: flag("option")?,
                    alt: flag("alt")?,
                    shift: flag("shift")?,
                    ctrl: flag("ctrl")?,
                }
            }
            "army_form" => Command::ArmyForm { units: j.req("units")? },
            "army_split" => Command::ArmySplit { units: j.req("units")? },
            "army_join" => Command::ArmyJoin { units: j.req("units")?, army: j.req("army")? },
            "army_garrison" => Command::ArmyGarrison { units: j.req("units")? },
            "army_rename" => Command::ArmyRename { army: j.req("army")?, name: j.req("name")? },
            "army_disband" => Command::ArmyDisband { army: j.req("army")? },
            "army_upgrade" => Command::ArmyUpgrade { army: j.req("army")? },
            "army_station" => Command::ArmyStation { army: j.req("army")?, station: station_field(j)? },
            "bind_summon" => Command::BindSummon { units: j.req("units")?, spell: names::opt_field(d, j, "spell")? },
            "break_ice" => Command::BreakIce { unit: j.req("unit")?, x: j.req("x")?, y: j.req("y")? },
            "doom_act" => Command::DoomAct { unit: j.req("unit")?, defile: j.req("defile")? },
            "army_muster" => Command::ArmyMuster { army: j.req("army")?, units: names::list_field(d, j, "units")? },
            "army_muster_remove" => Command::ArmyMusterRemove { army: j.req("army")?, index: j.req("index")? },
            "army_commission" => Command::ArmyCommission { army: j.req("army")? },
            "army_decommission" => Command::ArmyDecommission { army: j.req("army")? },
            "raise_outpost" => Command::RaiseOutpost { city: j.req("city")? },
            "establish_route" => Command::EstablishRoute { unit: j.req("unit")?, city: j.req("city")?, cargo: cargo_field(d, j)? },
            "dissolve_route" => Command::DissolveRoute { route: j.req("route")? },
            "refit_route" => Command::RefitRoute { unit: j.req("unit")?, route: j.req("route")?, cargo: cargo_field(d, j)? },
            "engage" => Command::Engage {
                by: EngageBy::from_json(j)?,
                to: plot_field(j, "to")?.ok_or_else(|| FieldError::missing("to"))?,
                squad: j.opt("squad")?,
                declare_war: j.opt("declare_war")?,
            },
            "squad_move" => Command::SquadMove {
                unit: j.req("unit")?,
                // Present: a squad, or null for a new squad (a missing one is not a new squad).
                squad: if j.req_value("squad")?.is_null() { None } else { Some(j.req("squad")?) },
                cell: j.opt("cell")?,
            },
            "squad_auto" => Command::SquadAuto { squad: j.req("squad")? },
            "squad_sort" => Command::SquadSort { squads: j.req("squads")? },
            "govern_role" => Command::GovernRole { city: j.req("city")?, role: names::field(d, j, "role")? },
            "govern_priorities" => Command::GovernPriorities { roles: names::list_field(d, j, "roles")? },
            "govern_city" => Command::GovernCity { city: j.req("city")?, governed: j.req("governed")? },
            "empire_order" => {
                let order = names::field::<OrderType>(d, j, "order")?;
                Command::EmpireOrder { city: j.req("city")?, order, data: order_data(d, j, order)? }
            }
            "empire_order_remove" => Command::EmpireOrderRemove { city: j.req("city")?, index: j.req("index")? },
            "city_sally" => Command::CitySally { city: j.req("city")?, posture: sally_field(j)? },
            "gate_creature" => Command::GateCreature { city: j.req("city")?, unit: names::field(d, j, "unit")? },
            "raze_city" => Command::RazeCity { city: j.req("city")? },
            "city_waypoint" => Command::CityWaypoint { city: j.req("city")?, to: waypoint_field(j)? },
            "research" => Command::Research { tech: names::opt_field(d, j, "tech")?, shift: flag("shift")? },
            "update_civics" => Command::UpdateCivics { civics: names::list_field(d, j, "civics")? },
            "percent_change" => Command::PercentChange { commerce: names::field(d, j, "commerce")?, change: j.req("change")? },
            "convert" => Command::Convert { religion: names::opt_field(d, j, "religion")? },
            "declare_war" => Command::DeclareWar { team: j.req("team")? },
            "declare_raid" => Command::DeclareRaid { team: j.req("team")? },
            "demand_capitulation" => Command::DemandCapitulation { team: j.req("team")? },
            "cancel_deal" => Command::CancelDeal { deal: j.req("deal")? },
            "form_vassal" => Command::FormVassal { cities: j.req("cities")? },
            "vassal_mandate" => Command::VassalMandate { vassal: j.opt("vassal")?, mandate: j.req::<u8>("mandate")? },
            "vassal_offense" => Command::VassalOffense { vassal: j.opt("vassal")?, war: j.opt("war")?, raid: j.opt("raid")? },
            "vassal_waypoint" => Command::VassalWaypoint {
                vassal: j.opt("vassal")?,
                kind: j.req_str("kind")?.to_string(),
                target: j.opt("target")?,
            },
            "vassal_transfer_city" => Command::VassalTransferCity { vassal: j.req("vassal")?, city: j.req("city")? },
            "event" => Command::Event { triggered: j.req("triggered")?, event: names::field(d, j, "event")? },
            "vote" => Command::Vote {
                vote: j.req("vote")?,
                choice: names::decode_player_vote(j.req_value("choice")?).map_err(|e| FieldError::new("choice", e))?,
            },
            "election" => Command::Election { selection: j.req("selection")?, option: j.opt("option")? },
            "set_option" => Command::SetOption { option: names::field(d, j, "option")?, value: j.req("value")? },
            "auto_moves" => Command::AutoMoves,
            "end_turn" => Command::EndTurn { force: flag("force")?, declare_war: flag("declare_war")? },
            "autoplay" => Command::AutoPlay { turns: j.req("turns")? },
            "set_armageddon" => Command::SetArmageddon { value: j.req("value")? },
            "set_plan" => Command::SetPlan {
                orders: Orders {
                    route: j.opt::<String>("route")?.map(|s| grand_plan::route_named(&s).ok_or_else(|| invalid(format!("field `route`: unknown route {s:?}")))).transpose()?,
                    step: j.opt::<String>("step")?.map(|s| grand_plan::step_named(&s).ok_or_else(|| invalid(format!("field `step`: unknown step {s:?}")))).transpose()?,
                    target: j.opt("target")?,
                    unit: names::opt_field(d, j, "unit")?,
                    goal: j.opt("goal")?,
                    turns: j.opt("turns")?,
                    garrison: garrisons(j)?,
                },
            },
            "propose_deal" => Command::ProposeDeal { to: j.req("to")?, give: trade_items(d, j, "give")?, get: trade_items(d, j, "get")? },
            "choose_specialty" => Command::ChooseSpecialty { city: j.req("city")?, option: j.req("option")? },
            "crusade_answer" => Command::CrusadeAnswer {
                crusade: j.req("crusade")?,
                // Present: a strength, or null to refuse (a missing answer is not a refusal).
                strength: if j.req_value("strength")?.is_null() { None } else { Some(j.req("strength")?) },
            },
            "crusade_lend" => Command::CrusadeLend { crusade: j.req("crusade")?, units: j.req("units")? },
            "propose_loan" => {
                let defend = match j.opt_str("mission")? {
                    None | Some("attack") => false,
                    Some("defend") => true,
                    Some(other) => return Err(invalid(format!("field `mission`: attack or defend, got {other:?}"))),
                };
                Command::ProposeLoan {
                    to: j.req("to")?,
                    lend: j.req("lend")?,
                    target: j.req("target")?,
                    defend,
                    strength: j.req("strength")?,
                    duration: j.req("duration")?,
                    give: trade_items(d, j, "give")?,
                    get: trade_items(d, j, "get")?,
                    units: j.get_or("units", Vec::new())?,
                }
            }
            "cast_at" => Command::CastAt {
                unit: j.req("unit")?,
                spell: names::field(d, j, "spell")?,
                target: TargetRef::from_json(j, "target")?,
                confirmed: flag("confirmed")?,
            },
            "place" => Command::Place { spell: names::field(d, j, "spell")?, target: TargetRef::from_json(j, "target")? },
            other => return Err(invalid(format!("unknown command {other:?}"))),
        })
    }

    /// The canonical form: indices for types, every field present. `from_json` of it gives the
    /// same command (journal lines are this form).
    pub fn to_json(&self) -> Json {
        let ids = |v: &[UnitId]| Json::Arr(v.iter().map(|&u| Json::from(u)).collect());
        let j = crate::jobj! { "c" => self.name() };
        match self {
            Command::Move { units, x, y, append, declare_war, confirm_end_siege } => {
                j.with("units", ids(units)).with("x", *x).with("y", *y).with("append", *append).with("declare_war", *declare_war).with("confirm_end_siege", *confirm_end_siege)
            }
            Command::Mission { units, mission, data1, data2, flags, append, declare_war, confirm_end_siege } => j
                .with("units", ids(units))
                .with("mission", Json::idx(*mission))
                .with("data1", *data1)
                .with("data2", *data2)
                .with("flags", *flags)
                .with("confirm_end_siege", *confirm_end_siege)
                .with("append", *append)
                .with("declare_war", *declare_war),
            Command::DoCommand { units, command, data1, data2, alt, confirmed } => j
                .with("units", ids(units))
                .with("command", Json::idx(*command))
                .with("data1", *data1)
                .with("data2", *data2)
                .with("alt", *alt)
                .with("confirmed", *confirmed),
            Command::JoinGroup { unit, head } => j.with("unit", *unit).with("head", *head),
            Command::AutoMission { unit } => j.with("unit", *unit),
            Command::PushOrder { city, order, data, alt, shift, ctrl } => {
                j.with("city", *city).with("order", Json::idx(*order)).with("data", *data).with("alt", *alt).with("shift", *shift).with("ctrl", *ctrl)
            }
            Command::PopOrder { city, index } => j.with("city", *city).with("index", *index),
            Command::OrderFirst { city, index, order, data } => j.with("city", *city).with("index", *index).with("order", Json::idx(*order)).with("data", *data),
            Command::DoTask { city, task, data1, data2, option, alt, shift, ctrl } => j
                .with("city", *city)
                .with("task", Json::idx(*task))
                .with("data1", *data1)
                .with("data2", *data2)
                .with("option", *option)
                .with("alt", *alt)
                .with("shift", *shift)
                .with("ctrl", *ctrl),
            Command::ArmyForm { units } | Command::ArmySplit { units } | Command::ArmyGarrison { units } => j.with("units", ids(units)),
            Command::ArmyJoin { units, army } => j.with("units", ids(units)).with("army", *army),
            Command::ArmyRename { army, name } => j.with("army", *army).with("name", name.as_str()),
            Command::ArmyDisband { army } | Command::ArmyUpgrade { army } => j.with("army", *army),
            Command::ArmyStation { army, station } => j.with("army", *army).with("station", station_json(*station)),
            Command::BindSummon { units, spell } => j.with("units", units.clone()).with("spell", Json::opt_idx(*spell)),
            Command::BreakIce { unit, x, y } => j.with("unit", *unit).with("x", *x).with("y", *y),
            Command::DoomAct { unit, defile } => j.with("unit", *unit).with("defile", *defile),
            Command::ArmyMuster { army, units } => j.with("army", *army).with("units", Json::Arr(units.iter().map(|&u| Json::idx(u)).collect())),
            Command::ArmyMusterRemove { army, index } => j.with("army", *army).with("index", *index),
            Command::ArmyCommission { army } | Command::ArmyDecommission { army } => j.with("army", *army),
            Command::RaiseOutpost { city } => j.with("city", *city),
            Command::EstablishRoute { unit, city, cargo } => j.with("unit", *unit).with("city", *city).with("cargo", Json::Arr(cargo.iter().map(|&c| Json::opt_idx(c)).collect())),
            Command::DissolveRoute { route } => j.with("route", *route),
            Command::RefitRoute { unit, route, cargo } => j.with("unit", *unit).with("route", *route).with("cargo", Json::Arr(cargo.iter().map(|&c| Json::opt_idx(c)).collect())),
            Command::Engage { by, to, squad, declare_war } => by
                .put(j)
                .with("to", plot_json(to.0, to.1))
                .with("squad", *squad)
                .with("declare_war", *declare_war),
            Command::SquadMove { unit, squad, cell } => j.with("unit", *unit).with("squad", *squad).with("cell", *cell),
            Command::SquadAuto { squad } => j.with("squad", *squad),
            Command::SquadSort { squads } => j.with("squads", Json::Arr(squads.iter().map(|&s| Json::from(s)).collect())),
            Command::GovernRole { city, role } => j.with("city", *city).with("role", Json::idx(*role)),
            Command::GovernPriorities { roles } => j.with("roles", Json::Arr(roles.iter().map(|&r| Json::idx(r)).collect())),
            Command::GovernCity { city, governed } => j.with("city", *city).with("governed", *governed),
            Command::EmpireOrder { city, order, data } => j.with("city", *city).with("order", Json::idx(*order)).with("data", *data),
            Command::EmpireOrderRemove { city, index } => j.with("city", *city).with("index", *index),
            Command::CitySally { city, posture } => j.with("city", *city).with("posture", posture.name()),
            Command::GateCreature { city, unit } => j.with("city", *city).with("unit", Json::idx(*unit)),
            Command::RazeCity { city } => j.with("city", *city),
            Command::CityWaypoint { city, to } => j.with("city", *city).with("to", to.map_or(Json::Null, |t| t.to_json())),
            Command::Research { tech, shift } => j.with("tech", Json::opt_idx(*tech)).with("shift", *shift),
            Command::UpdateCivics { civics } => j.with("civics", Json::Arr(civics.iter().map(|&c| Json::idx(c)).collect())),
            Command::PercentChange { commerce, change } => j.with("commerce", Json::idx(*commerce)).with("change", *change),
            Command::Convert { religion } => j.with("religion", Json::opt_idx(*religion)),
            Command::DeclareWar { team } | Command::DeclareRaid { team } | Command::DemandCapitulation { team } => j.with("team", *team),
            Command::CancelDeal { deal } => j.with("deal", *deal),
            Command::FormVassal { cities } => j.with("cities", Json::Arr(cities.iter().map(|&c| Json::from(c)).collect())),
            Command::VassalMandate { vassal, mandate } => j.with("vassal", *vassal).with("mandate", *mandate as i32),
            Command::VassalOffense { vassal, war, raid } => j.with("vassal", *vassal).with("war", *war).with("raid", *raid),
            Command::VassalWaypoint { vassal, kind, target } => j.with("vassal", *vassal).with("kind", kind.as_str()).with("target", *target),
            Command::VassalTransferCity { vassal, city } => j.with("vassal", *vassal).with("city", *city),
            Command::ProposeDeal { to, give, get } => {
                let items = |v: &[TradeData]| Json::Arr(v.iter().map(crate::view::diplo::trade_item_json).collect());
                j.with("to", *to).with("give", items(give)).with("get", items(get))
            }
            Command::Event { triggered, event } => j.with("triggered", *triggered).with("event", Json::idx(*event)),
            Command::Vote { vote, choice } => j.with("vote", *vote).with("choice", choice.0),
            Command::Election { selection, option } => j.with("selection", *selection).with("option", *option),
            Command::SetOption { option, value } => j.with("option", Json::idx(*option)).with("value", *value),
            Command::AutoMoves => j,
            Command::EndTurn { force, declare_war } => j.with("force", *force).with("declare_war", *declare_war),
            Command::AutoPlay { turns } => j.with("turns", *turns),
            Command::SetArmageddon { value } => j.with("value", *value),
            Command::SetPlan { orders: o } => j
                .with("route", o.route.map(grand_plan::route_name))
                .with("step", o.step.map(grand_plan::step_name))
                .with("target", o.target)
                .with("unit", Json::opt_idx(o.unit))
                .with("goal", o.goal)
                .with("turns", o.turns)
                .with("garrison", Json::Arr(o.garrison.iter().map(|&(c, n)| crate::jobj! { "city" => c, "units" => n }).collect())),
            Command::ChooseSpecialty { city, option } => j.with("city", *city).with("option", *option),
            Command::CrusadeAnswer { crusade, strength } => j.with("crusade", *crusade).with("strength", *strength),
            Command::CrusadeLend { crusade, units } => j.with("crusade", *crusade).with("units", ids(units)),
            Command::ProposeLoan { to, lend, target, defend, strength, duration, give, get, units } => {
                let items = |v: &[TradeData]| Json::Arr(v.iter().map(crate::view::diplo::trade_item_json).collect());
                j.with("to", *to)
                    .with("lend", *lend)
                    .with("target", *target)
                    .with("mission", if *defend { "defend" } else { "attack" })
                    .with("strength", *strength)
                    .with("duration", *duration)
                    .with("give", items(give))
                    .with("get", items(get))
                    .with("units", ids(units))
            }
            Command::CastAt { unit, spell, target, confirmed } => {
                j.with("unit", *unit).with("spell", Json::idx(*spell)).with("target", target.to_json()).with("confirmed", *confirmed)
            }
            Command::Place { spell, target } => j.with("spell", Json::idx(*spell)).with("target", target.to_json()),
        }
    }

    /// One line for people, with type names (`journal print`).
    pub fn describe(&self, d: &GameData) -> String {
        match self {
            Command::Move { units, x, y, append, declare_war, .. } => {
                format!("move {units:?} to ({x}, {y}){}{}", if *append { " (append)" } else { "" }, match declare_war {
                    Some(true) => " declaring war",
                    Some(false) => " without war",
                    None => "",
                })
            }
            Command::Mission { units, mission, data1, data2, .. } => format!("{} {units:?} ({data1}, {data2})", names::name(d, *mission)),
            Command::DoCommand { units, command, data1, data2, alt, .. } => {
                format!("{} {units:?} ({data1}, {data2}){}", names::name(d, *command), if *alt { " for all of that type" } else { "" })
            }
            Command::PushOrder { city, order, data, .. } => format!("city {} {} {}", city.0, names::name(d, *order), data),
            Command::DoTask { city, task, data1, data2, option, .. } => format!("city {} {} ({data1}, {data2}, {option})", city.0, names::name(d, *task)),
            Command::Research { tech, shift } => {
                format!("research {}{}", tech.map_or("none".to_string(), |t| names::name(d, t).to_string()), if *shift { " (queue)" } else { "" })
            }
            Command::UpdateCivics { civics } => format!("civics {}", civics.iter().map(|&c| names::name(d, c)).collect::<Vec<_>>().join(", ")),
            Command::Event { triggered, event } => format!("event {} for triggered {}", names::name(d, *event), triggered.0),
            Command::Vote { vote, choice } => format!("vote {} on {}", names::player_vote_name(*choice).map_or_else(|| format!("team {}", choice.0), str::to_string), vote.0),
            Command::Election { selection, option } => {
                format!("election {}: {}", selection.0, option.map_or_else(|| "none".to_string(), |i| format!("resolution {i}")))
            }
            Command::SetOption { option, value } => format!("{} = {value}", names::name(d, *option)),
            Command::Convert { religion } => format!("convert to {}", religion.map_or("no religion".to_string(), |r| names::name(d, r).to_string())),
            Command::PercentChange { commerce, change } => format!("{} {change:+}%", names::name(d, *commerce)),
            Command::ProposeDeal { to, give, get } => {
                let items = |v: &[TradeData]| v.iter().map(|t| format!("{} {}", names::name(d, t.item_type), t.data)).collect::<Vec<_>>().join(", ");
                format!("offer player {}: give [{}] for [{}]", to.0, items(give), items(get))
            }
            Command::ChooseSpecialty { city, option } => format!("City {}: choose perk {}", city.0, option),
            Command::CrusadeAnswer { crusade, strength } => match strength {
                Some(s) => format!("crusade {crusade}: pledge strength {s}"),
                None => format!("crusade {crusade}: refuse the call"),
            },
            Command::CrusadeLend { crusade, units } => {
                format!("crusade {crusade}: lend {units:?}")
            }
            Command::ProposeLoan { to, lend, target, defend, strength, duration, give, get, units } => {
                let items = |v: &[TradeData]| v.iter().map(|t| format!("{} {}", names::name(d, t.item_type), t.data)).collect::<Vec<_>>().join(", ");
                format!(
                    "loan with player {}: {} strength {strength} for {duration} turns to {} team {}, give [{}] for [{}]{}",
                    to.0,
                    if *lend { "lend" } else { "borrow" },
                    if *defend { "defend against" } else { "attack" },
                    target.0,
                    items(give),
                    items(get),
                    if units.is_empty() { String::new() } else { format!(", units {units:?}") }
                )
            }
            Command::CastAt { unit, spell, target, .. } => format!("cast {} by unit {} at {}", names::name(d, *spell), unit.0, target.describe()),
            Command::BreakIce { unit, x, y } => format!("break ice by unit {} at ({x}, {y})", unit.0),
            Command::DoomAct { unit, defile } => format!("{} by unit {}", if *defile { "defile" } else { "cleanse" }, unit.0),
            Command::Place { spell, target } => format!("place {} at {}", names::name(d, *spell), target.describe()),
            Command::GovernRole { city, role } => format!("city {} role {}", city.0, names::name(d, *role)),
            Command::GovernPriorities { roles } => format!("priorities {}", roles.iter().map(|&r| names::name(d, r)).collect::<Vec<_>>().join(", ")),
            Command::GovernCity { city, governed: true } => format!("city {} handed to a governor", city.0),
            Command::GovernCity { city, governed: false } => format!("city {} run by hand", city.0),
            Command::EmpireOrder { city, order, data } => format!("city {} empire order {} {}", city.0, names::name(d, *order), data),
            other => other.to_json().to_string(),
        }
    }
}

/// [`Command::describe`] of a journal command object (its JSON as is when it does not decode).
pub fn describe(d: &GameData, j: &Json) -> String {
    match Command::from_json(d, j) {
        Ok(c) => c.describe(d),
        Err(_) => j.to_string(),
    }
}

/// A setup object with type names instead of indices (journal header for people).
pub fn names_in(d: &GameData, setup: &Json) -> String {
    match crate::setup::NewGame::from_json(d, setup) {
        Ok(ng) => {
            let mut s = format!("seed {} with {} opponents, {}, {}, {}", ng.seed, ng.opponents, names::name(d, ng.world), names::name(d, ng.speed), names::name(d, ng.handicap));
            if let Some(c) = ng.civ {
                let _ = write!(s, ", {}", names::name(d, c));
            }
            s
        }
        Err(_) => setup.to_string(),
    }
}

// ---------------------------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------------------------

/// What `validate` decided.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Change nothing and report success (the DECLAREWARMOVE popup's "no" when the units would
    /// not move anyway).
    Noop,
    /// A deal the AI declines (`propose_deal`): nothing changes, the reply says `accepted:
    /// false` (C++ sends no message).
    Declined,
    Confirm(Confirm),
    Apply(Action),
}

/// A validated command, with what validation resolved.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// `selectionListMove` after the DECLAREWARMOVE popup: declare war on `war` first.
    Move { units: Vec<UnitId>, x: i32, y: i32, append: bool, war: Option<TeamId> },
    /// `CvNetPushMission`; `war`: declare war on that team first (the raid war's question answered
    /// yes, docs/RAIDS.md 13.14), then the mission only if it can still start.
    Mission { units: Vec<UnitId>, mission: MissionType, data1: i32, data2: i32, flags: i32, append: bool, war: Option<TeamId> },
    /// `CvNetDoCommand` per selected unit (`alt` already checked against `bAll`).
    DoCommand { units: Vec<UnitId>, command: CommandType, data1: i32, data2: i32, alt: bool },
    JoinGroup { unit: UnitId, head: Option<UnitId> },
    AutoMission { unit: UnitId },
    /// `pushOrder` with the flags `cityPushOrder` + `CvNetPushOrder` give.
    PushOrder { city: CityId, order: OrderType, data: i32, save: bool, pop: bool, append: bool },
    PopOrder { city: CityId, index: i32 },
    /// `Game::city_order_first`.
    OrderFirst { city: CityId, index: usize },
    DoTask { city: CityId, task: TaskType, data1: i32, data2: i32, option: bool, alt: bool, shift: bool, ctrl: bool },
    /// An army or governor command, checked by the rules call itself (they change nothing when
    /// they refuse).
    Army(Command),
    /// `engage` after the checks: declare war on `war` first, then attack `to` from `from`
    /// (`group_attack_force`, launched by `by`'s group).
    Engage { by: EngageBy, from: PlotIdx, to: PlotIdx, squad: Option<SquadId>, war: Option<TeamId> },
    Research { tech: Option<TechType>, shift: bool },
    Revolution { civics: IdxVec<CivicOptionType, Option<CivicType>> },
    PercentChange { commerce: CommerceType, change: i32 },
    Convert { religion: Option<ReligionType> },
    DeclareWar { team: TeamId },
    /// `team_declare_raid(.., new_diplo = false)` (docs/RAIDS.md, 13.14).
    DeclareRaid { team: TeamId },
    /// `player_demand_capitulation` of the team's leader (docs/VASSALS.md, section 7).
    DemandCapitulation { team: TeamId },
    /// The AI accepted: `implementDeal(h, to, give, get)`.
    ImplementDeal { to: PlayerId, give: Vec<TradeData>, get: Vec<TradeData> },
    /// `CvDeal::kill` of a deal the human cancelled.
    CancelDeal { deal: DealId },
    /// `Game::player_form_vassal` of the human's cities.
    FormVassal { cities: Vec<CityId> },
    VassalMandate { vassals: Vec<PlayerId>, mandate: ffh_core::vassals::VassalMandate },
    VassalOffense { vassals: Vec<PlayerId>, war: Option<bool>, raid: Option<bool> },
    VassalWaypoint { vassals: Vec<PlayerId>, waypoint: ffh_core::vassals::VassalWaypoint },
    VassalTransferCity { vassal: PlayerId, city: CityId },
    Event { triggered: TriggeredId, event: EventType },
    Vote { vote: VoteId, choice: PlayerVote },
    /// CvNetChooseElection: `setVoteChosen(option, selection)`.
    Election { selection: VoteId, option: Option<usize> },
    SetOption { option: PlayerOptionType, value: bool },
    AutoMoves,
    /// `drop_events`: the forced end turn closes the open event popups; `close_elections`: and
    /// the open election popups (no resolution, as the popup's "none").
    EndTurn { drop_events: bool, close_elections: Vec<VoteId> },
    AutoPlay { turns: i32 },
    SetArmageddon { value: i32 },
    /// `ffh_ai::grand_plan::give`.
    SetPlan { plan: Box<ffh_core::player::grand_plan::GrandPlan> },
    ChooseSpecialty { city: CityId, option: usize },
    /// `Game::crusade_answer`.
    CrusadeAnswer { crusade: CrusadeId, pledge: Pledge },
    /// `Game::crusade_lend` (its war declaration included).
    CrusadeLend { crusade: CrusadeId, units: Vec<UnitId> },
    /// The other side accepted: `Game::loan_agree_with` (the human's named units, if lending).
    AgreeLoan { proposal: LoanProposal, units: Vec<UnitId> },
    /// `Game::unit_cast_at` (docs/CARDS.md, section 3).
    CastAt { unit: UnitId, spell: SpellType, target: SpellTarget },
    /// `Game::player_place` (docs/CARDS.md, "World rituals").
    Place { spell: SpellType, target: SpellTarget },
    /// `Game::unit_break_ice`.
    BreakIce { unit: UnitId, plot: PlotIdx },
    /// `Game::unit_doom_act`.
    DoomAct { unit: UnitId, defile: bool },
}

/// What validation needs from the session.
pub struct Ctx<'a> {
    /// The human's deferred events (session order).
    pub events: &'a [TriggeredId],
}

/// A unit of the human's.
fn unit_of(g: &Game, h: PlayerId, u: UnitId) -> Result<(), CmdErr> {
    match g.units.get(u) {
        None => Err(CmdErr::Gone),
        Some(unit) if unit.owner != h => Err(CmdErr::NotOwner),
        Some(_) => Ok(()),
    }
}

/// Why the human gives `units` no order about their work, their movement or their automation
/// (docs/EMPIRE.md, section 6): one of them is a worker under a governed civic
/// (`Game::unit_worker_order_refusal`: `City States: workers are automated.`). Disbanding,
/// casting, promoting, upgrading and gifting it stay the player's.
pub fn worker_order_refusal(g: &Game, units: &[UnitId]) -> Option<String> {
    units.iter().find_map(|&u| g.unit_worker_order_refusal(u))
}

/// [`worker_order_refusal`] as a command's error.
fn not_worker_locked(g: &Game, units: &[UnitId]) -> Result<(), CmdErr> {
    match worker_order_refusal(g, units) {
        Some(why) => Err(cannot(why)),
        None => Ok(()),
    }
}

/// The commands a worker under a governed civic does not take from its owner: its automation,
/// its orders and its cargo moves ([`worker_order_refusal`]).
pub fn worker_locked_command(c: CommandType) -> bool {
    !matches!(
        c,
        CommandType::COMMAND_DELETE | CommandType::COMMAND_CAST | CommandType::COMMAND_PROMOTION | CommandType::COMMAND_UPGRADE | CommandType::COMMAND_GIFT | CommandType::COMMAND_HOTKEY
    )
}

fn city_of(g: &Game, h: PlayerId, c: CityId) -> Result<(), CmdErr> {
    match g.cities.get(c) {
        None => Err(CmdErr::Gone),
        Some(city) if city.owner != h => Err(CmdErr::NotOwner),
        Some(_) => Ok(()),
    }
}

/// A governed city's production is its governor's (docs/GOVERNORS.md).
fn not_governed(g: &Game, c: CityId) -> Result<(), CmdErr> {
    if g.city_is_governed(c) {
        Err(cannot("a governed city's production is its governor's"))
    } else {
        Ok(())
    }
}

/// An army of the human's.
fn army_of(g: &Game, h: PlayerId, a: ArmyId) -> Result<(), CmdErr> {
    match g.armies.get(a) {
        None => Err(CmdErr::Gone),
        Some(army) if army.owner != h => Err(CmdErr::NotOwner),
        Some(_) => Ok(()),
    }
}

/// A squad of the human's (docs/ENGAGEMENTS.md, "Squads").
fn squad_of(g: &Game, h: PlayerId, s: SquadId) -> Result<(), CmdErr> {
    match g.squads.get(s) {
        None => Err(cannot("no such squad")),
        Some(sq) if sq.owner != h => Err(CmdErr::NotOwner),
        Some(_) => Ok(()),
    }
}

/// The plot of the human's squad `s`, the human's squad layouts there and its index in them (as
/// the rules' `squad_find` finds them), or why not.
fn squad_at(g: &Game, h: PlayerId, s: SquadId) -> Result<(PlotIdx, Vec<ffh_core::army::SquadLayout>, usize), CmdErr> {
    squad_of(g, h, s)?;
    let none = || cannot("the squad has no units");
    let u = g.players[h].units.iter().copied().find(|&u| g.units[u].squad == Some(s) && g.unit_in_squads(u)).ok_or_else(none)?;
    let plot = g.unit_plot_opt(u).ok_or_else(none)?;
    let layouts = g.squad_layouts_at(h, plot);
    let i = layouts.iter().position(|l| l.squad == Some(s)).ok_or_else(none)?;
    Ok((plot, layouts, i))
}

/// The refusals of a command a city guard is given (docs/SIEGES.md: guards take no orders).
pub const GUARD_NO_MOVE: &str = "City guards cannot move.";
/// An army command with a city guard.
pub const GUARD_NO_ARMY: &str = "City guards cannot join a group.";
/// A squad command that would move a city guard, or move a unit into a guard squad.
pub const GUARD_OWN_SQUAD: &str = "City guards hold their own squad.";

/// Why army or squad command `c` of player `h` is refused for a city guard, if it is: the specific
/// refusal before the rules' own checks.
fn guard_army_refusal(g: &Game, h: PlayerId, c: &Command) -> Option<&'static str> {
    let guard = |u: &UnitId| g.units.contains(*u) && g.units[*u].owner == h && g.unit_is_city_guard(*u);
    let guard_squad = |s: &SquadId| g.squads.get(*s).is_some_and(|sq| sq.owner == h && matches!(sq.body, ffh_core::army::SquadBody::Guard(_)));
    match c {
        Command::ArmyForm { units } | Command::ArmySplit { units } | Command::ArmyJoin { units, .. } | Command::ArmyGarrison { units } => units.iter().any(guard).then_some(GUARD_NO_ARMY),
        Command::SquadMove { unit, squad, .. } => (guard(unit) || squad.as_ref().is_some_and(guard_squad)).then_some(GUARD_OWN_SQUAD),
        Command::SquadAuto { squad } => guard_squad(squad).then_some(GUARD_OWN_SQUAD),
        _ => None,
    }
}

/// Applies an army command (the rules check it too; a refusal changes nothing).
fn apply_army(g: &mut Game, h: PlayerId, c: &Command) -> Result<(), CmdErr> {
    if let Command::GovernCity { city, governed } = c {
        return g.player_set_city_governed(h, *city, *governed).map_err(cannot);
    }
    let r: Result<(), &'static str> = match c {
        Command::ArmyForm { units } => g.army_form(h, units).map(|_| ()),
        Command::ArmySplit { units } => g.army_split(h, units).map(|_| ()),
        Command::ArmyJoin { units, army } => g.army_join(h, units, *army),
        Command::ArmyGarrison { units } => g.army_to_garrison(h, units),
        Command::ArmyRename { army, name } => g.army_rename(h, *army, name),
        Command::ArmyDisband { army } => g.army_disband(h, *army),
        Command::ArmyUpgrade { army } => g.army_upgrade_all(h, *army).map(|_| ()),
        Command::ArmyStation { army, station } => g.army_set_station(h, *army, *station),
        Command::BindSummon { units, spell } => g.player_bind_summon(h, units, *spell),
        // The Muster order (docs/MUSTER.md): the rules' refusals are sentences of their own.
        Command::ArmyMuster { army, units } => return g.army_muster(h, *army, units, None).map_err(cannot),
        Command::ArmyMusterRemove { army, index } => return g.army_muster_remove(h, *army, *index as usize).map_err(cannot),
        // Commissions (docs/MUSTER.md, section 5): the rules' refusals.
        Command::ArmyCommission { army } => return g.army_commission(h, *army).map_err(cannot),
        Command::ArmyDecommission { army } => return g.army_decommission(h, *army).map_err(cannot),
        Command::SquadMove { unit, squad, cell } => g.squad_move(h, *unit, squad.map_or(ffh_core::army::SquadDest::New, ffh_core::army::SquadDest::Squad), *cell),
        Command::SquadAuto { squad } => g.squad_set_auto(h, *squad),
        Command::SquadSort { squads } => g.squad_auto_sort(h, squads),
        Command::RaiseOutpost { city } => {
            if g.player_raise_outpost(h, *city) {
                Ok(())
            } else {
                Err("cannot raise it")
            }
        }
        Command::EstablishRoute { unit, city, cargo } => g.unit_establish_route(*unit, *city, *cargo).map(|_| ()).map_err(|_| "The route cannot be established."),
        Command::RefitRoute { unit, route, cargo } => g.unit_refit_route(*unit, *route, *cargo).map_err(|_| "The route cannot be refitted."),
        Command::DissolveRoute { route } => {
            if g.route_dissolve(*route) {
                Ok(())
            } else {
                Err("The route cannot be dissolved.")
            }
        }
        Command::GovernRole { city, role } => g.player_set_city_role(h, *city, *role),
        Command::GovernPriorities { roles } => g.player_set_governor_priorities(h, roles.clone()),
        Command::EmpireOrder { city, order, data } => g.city_push_empire_order(h, *city, *order, *data, -1),
        Command::EmpireOrderRemove { city, index } => g.city_remove_empire_order(h, *city, *index as usize),
        Command::CitySally { city, posture } => g.city_set_sally(h, *city, *posture),
        Command::GateCreature { city, unit } => g.player_set_gate_creature(h, *city, *unit).map_err(|_| "The Planar Gate cannot call that creature."),
        Command::RazeCity { city } => {
            if g.player_raze_own(h, *city) {
                Ok(())
            } else {
                Err("The city cannot be razed.")
            }
        }
        Command::CityWaypoint { city, to } => {
            let wp = to.and_then(|t| t.resolve(g));
            g.city_set_waypoint(h, *city, wp)
        }
        _ => Ok(()),
    };
    r.map_err(cannot)
}

/// The selection: non-empty, distinct, the human's, on one plot (the exe selects on one plot).
fn selection_of(g: &Game, h: PlayerId, units: &[UnitId]) -> Result<(), CmdErr> {
    if units.is_empty() {
        return Err(invalid("field `units`: empty selection"));
    }
    for (i, &u) in units.iter().enumerate() {
        unit_of(g, h, u)?;
        if units[..i].contains(&u) {
            return Err(invalid(format!("field `units`: unit {} twice", u.0)));
        }
    }
    let plot = g.unit_plot(units[0]);
    if units.iter().any(|&u| g.unit_plot(u) != plot) {
        return Err(invalid("field `units`: the selected units are on different plots"));
    }
    Ok(())
}

fn on_map(g: &Game, x: i32, y: i32) -> Result<PlotIdx, CmdErr> {
    let (w, ht) = (g.map.grid_width, g.map.grid_height);
    if x < 0 || y < 0 || x >= w || y >= ht {
        return Err(invalid(format!("plot ({x}, {y}) is off the map ({w} x {ht})")));
    }
    g.map.plot_xy(x, y).ok_or_else(|| invalid(format!("plot ({x}, {y}) is off the map")))
}

fn in_range(what: &str, v: i32, n: usize) -> Result<usize, CmdErr> {
    if v >= 0 && (v as usize) < n {
        Ok(v as usize)
    } else {
        Err(invalid(format!("{what} {v} out of range 0..{n}")))
    }
}

/// `data1`/`data2` of a mission, as the exe sends them: the target plot for the interface-mode
/// missions (go to, route to, airlift, nuke, recon, paradrop, air bomb, range attack); the type
/// of a build / religion / corporation / specialist / building action
/// (`CvActionInfo::getMissionData`) with `data2` -1; the LEADUNIT popup's unit id (or -1) for
/// LEAD; the espionage popup's values; and -1, -1 for every other mission (`handleAction` sends
/// `getMissionData()` = -1 and -1).
fn check_mission_data(g: &Game, m: MissionType, data1: i32, data2: i32) -> Result<(), CmdErr> {
    let d = g.d;
    let no_data2 = || if data2 == -1 { Ok(()) } else { Err(invalid(format!("field `data2`: must be -1 for this mission, got {data2}"))) };
    match m {
        MissionType::MISSION_MOVE_TO
        | MissionType::MISSION_ROUTE_TO
        | MissionType::MISSION_AIRLIFT
        | MissionType::MISSION_NUKE
        | MissionType::MISSION_RECON
        | MissionType::MISSION_PARADROP
        | MissionType::MISSION_AIRBOMB
        | MissionType::MISSION_RANGE_ATTACK => on_map(g, data1, data2).map(|_| ()),
        MissionType::MISSION_BUILD => in_range("build", data1, d.builds.len()).and_then(|_| no_data2()),
        MissionType::MISSION_SPREAD => in_range("religion", data1, d.religions.len()).and_then(|_| no_data2()),
        MissionType::MISSION_SPREAD_CORPORATION => in_range("corporation", data1, d.corporations.len()).and_then(|_| no_data2()),
        MissionType::MISSION_JOIN => in_range("specialist", data1, d.specialists.len()).and_then(|_| no_data2()),
        MissionType::MISSION_CONSTRUCT => in_range("building", data1, d.buildings.len()).and_then(|_| no_data2()),
        MissionType::MISSION_LEAD => {
            if data1 < -1 {
                return Err(invalid(format!("field `data1`: a unit id or -1, got {data1}")));
            }
            no_data2()
        }
        MissionType::MISSION_ESPIONAGE => Ok(()),
        // This game's outposts (docs/NAVAL.md, 9.2): data1 FOUND_OUTPOST founds one.
        MissionType::MISSION_FOUND if data1 == ffh_core::outposts::FOUND_OUTPOST => no_data2(),
        _ if data1 != -1 => Err(invalid(format!("field `data1`: must be -1 for this mission, got {data1}"))),
        _ => no_data2(),
    }
}

/// Pure check of `cmd` for the human `h` at a control point.
pub fn validate(g: &Game, h: PlayerId, cmd: &Command, ctx: &Ctx) -> Result<Plan, CmdErr> {
    let d = g.d;
    let team = g.players[h].team;
    // City guards take no army or squad orders (docs/SIEGES.md).
    if let Some(why) = guard_army_refusal(g, h, cmd) {
        return Err(cannot(why));
    }
    Ok(match cmd {
        Command::Move { units, x, y, append, declare_war, confirm_end_siege } => {
            selection_of(g, h, units)?;
            if units.iter().any(|&u| g.unit_is_city_guard(u)) {
                return Err(cannot(GUARD_NO_MOVE));
            }
            not_worker_locked(g, units)?;
            let plot = on_map(g, *x, *y)?;
            // selectionListMove: the first selected unit whose move needs a war asks (not a move
            // under false colours: its war is declared at the battle, Card: False Colours).
            let colours = g.player_false_colours_team(h, selection::plot(g, units), plot);
            // The raid war (docs/RAIDS.md, 13.14): a move onto a city of its other side, which no
            // raid enters or attacks, asks to turn it into a war; with the war it goes on.
            match raid_city_order(g, h, units, plot, *declare_war, colours)? {
                RaidOrder::No => {}
                RaidOrder::Ask(c) => return Ok(Plan::Confirm(c)),
                RaidOrder::Declare(t) => return Ok(Plan::Apply(Action::Move { units: units.clone(), x: *x, y: *y, append: *append, war: Some(t) })),
                RaidOrder::Cancel => return Ok(Plan::Noop),
            }
            let rival = units.iter().find_map(|&u| g.unit_get_declare_war_move(u, plot)).filter(|_| colours.is_none());
            let mut war = None;
            if let Some(rival) = rival {
                let move_anyway = g.plot_get_team(plot) != Some(rival);
                match declare_war {
                    None => return Ok(Plan::Confirm(Confirm::DeclareWar { team: rival, move_anyway, standing: crate::view::casus_belli::declare_lines(g, h, rival) })),
                    Some(true) => war = Some(rival),
                    Some(false) if move_anyway => {}
                    Some(false) => return Ok(Plan::Noop),
                }
            }
            if !selection::can_start_mission(g, units, MissionType::MISSION_MOVE_TO, *x, *y, selection::plot(g, units), false) {
                return Err(cannot("the units are already there"));
            }
            if !confirm_end_siege {
                let cities: Vec<_> = crate::view::sieges::ended_by_move(g, h, units, plot).into_iter().filter(|c| c.starving).collect();
                if !cities.is_empty() { return Ok(Plan::Confirm(Confirm::EndSiege { cities })); }
            }
            Plan::Apply(Action::Move { units: units.clone(), x: *x, y: *y, append: *append, war })
        }

        Command::Mission { units, mission, data1, data2, flags, append, declare_war, confirm_end_siege } => {
            // A go-to that answers a question (the client resends any asked command with
            // `declare_war`) is the move it is.
            if *mission == MissionType::MISSION_MOVE_TO && declare_war.is_some() {
                let mv = Command::Move { units: units.clone(), x: *data1, y: *data2, append: *append, declare_war: *declare_war, confirm_end_siege: *confirm_end_siege };
                return validate(g, h, &mv, ctx);
            }
            selection_of(g, h, units)?;
            not_worker_locked(g, units)?;
            if !selection::is_player_mission(*mission) {
                return Err(invalid(format!("{} is not a mission a player gives", names::name(d, *mission))));
            }
            // Every exe path sends iFlags = 0 (handleAction, selectionListMove, DECLAREWARMOVE):
            // the movement flags (MOVE_THROUGH_ENEMY, MOVE_DIRECT_ATTACK, ...) are AI-only.
            if *flags != 0 {
                return Err(invalid(format!("field `flags`: must be 0 (the exe sends no movement flags), got {flags}")));
            }
            check_mission_data(g, *mission, *data1, *data2)?;
            if *mission == MissionType::MISSION_MOVE_TO {
                // Every exe path that sends MOVE_TO for a selection that may need a war goes
                // through selectionListMove (the GO_TO mode, the move flyout, a right click),
                // which asks first (DECLAREWARMOVE; air units never need one). The answer is
                // the `move` command with `declare_war` (P3 review: the mission moved without
                // asking).
                let plot = on_map(g, *data1, *data2)?;
                let colours = g.player_false_colours_team(h, selection::plot(g, units), plot);
                if let RaidOrder::Ask(c) = raid_city_order(g, h, units, plot, None, colours)? {
                    return Ok(Plan::Confirm(c));
                }
                if let Some(rival) = units.iter().find_map(|&u| g.unit_get_declare_war_move(u, plot)) {
                    return Ok(Plan::Confirm(Confirm::DeclareWar { team: rival, move_anyway: g.plot_get_team(plot) != Some(rival), standing: crate::view::casus_belli::declare_lines(g, h, rival) }));
                }
            }
            let plot = mission_plot(g, team, units, *append);
            let mut war = None;
            if !selection::can_start_mission(g, units, *mission, *data1, *data2, plot, false) {
                // The raid war (docs/RAIDS.md, 13.14): a Pillage or a Bombard it alone refuses
                // asks to turn it into a war; with the war it goes on.
                match raid_mission_order(g, h, units, *mission, plot, *declare_war)? {
                    RaidOrder::No => return Err(cannot(crate::view::reasons::mission_refusal(g, units, *mission, *data1, *data2, plot))),
                    RaidOrder::Ask(c) => return Ok(Plan::Confirm(c)),
                    RaidOrder::Declare(t) => war = Some(t),
                    RaidOrder::Cancel => return Ok(Plan::Noop),
                }
            }
            if !confirm_end_siege && matches!(*mission, MissionType::MISSION_MOVE_TO | MissionType::MISSION_ROUTE_TO) {
                let to = on_map(g, *data1, *data2)?;
                let cities: Vec<_> = crate::view::sieges::ended_by_move(g, h, units, to).into_iter().filter(|c| c.starving).collect();
                if !cities.is_empty() { return Ok(Plan::Confirm(Confirm::EndSiege { cities })); }
            }
            Plan::Apply(Action::Mission { units: units.clone(), mission: *mission, data1: *data1, data2: *data2, flags: *flags, append: *append, war })
        }

        Command::DoCommand { units, command, data1, data2, alt, confirmed } => {
            selection_of(g, h, units)?;
            if worker_locked_command(*command) {
                not_worker_locked(g, units)?;
            }
            match *command {
                CommandType::COMMAND_AUTOMATE => {
                    in_range("automate type", *data1, d.automates.len())?;
                    if AutomateType::from_usize(*data1 as usize) == AutomateType::AUTOMATE_TERRAFORMING {
                        return Err(cannot("automatic terraforming is not available (FfH's Python terraformer AI is not ported)"));
                    }
                }
                CommandType::COMMAND_AUTOMATE_SPELL => return Err(cannot("no FfH2 0.41 spell can be auto-cast")),
                CommandType::COMMAND_HOTKEY => return Err(invalid("COMMAND_HOTKEY is interface-only")),
                CommandType::COMMAND_PROMOTION => {
                    in_range("promotion", *data1, d.promotions.len())?;
                    // Military State (docs/MUSTER.md, section 8): the rules promote a commissioned
                    // army's soldiers, while arcane casters and heroes keep manual promotions.
                    if !units.is_empty() && units.iter().all(|&u| g.unit_promotion_is_automatic(u)) {
                        return Err(cannot(AUTOMATIC_PROMOTIONS));
                    }
                }
                CommandType::COMMAND_UPGRADE => {
                    in_range("unit type", *data1, d.units.len())?;
                }
                CommandType::COMMAND_CAST => {
                    in_range("spell", *data1, d.spells.len())?;
                    let spell = SpellType::from_usize(*data1 as usize);
                    if d.spells[spell].target.is_some() {
                        return Err(invalid(format!("{} is cast at a target: use cast_at", names::name(d, spell))));
                    }
                }
                CommandType::COMMAND_LOAD_UNIT => {
                    in_range("player", *data1, g.num_players())?;
                }
                _ => {}
            }
            if *command == CommandType::COMMAND_LOAD {
                // handleAction: COMMAND_LOAD opens LOADUNIT, which loads into the only transport
                // or asks which one (launchLoadUnitPopup).
                if !selection::can_do_command(g, units, *command, *data1, *data2, false) {
                    return Err(cannot(crate::view::reasons::command_refusal(g, units, *command, *data1, *data2)));
                }
                let transports = selection::load_targets(g, units);
                return Ok(match transports.len() {
                    0 => return Err(cannot("No transport on this plot has room.")),
                    1 => {
                        let t = transports[0];
                        Plan::Apply(Action::DoCommand {
                            units: units.clone(),
                            command: CommandType::COMMAND_LOAD_UNIT,
                            data1: g.units[t].owner.i(),
                            data2: t.0 as i32,
                            alt: false,
                        })
                    }
                    _ => Plan::Confirm(Confirm::LoadUnit { transports }),
                });
            }
            if !selection::can_do_command(g, units, *command, *data1, *data2, false) {
                return Err(cannot(crate::view::reasons::command_refusal(g, units, *command, *data1, *data2)));
            }
            if !confirmed {
                if d.commands[*command].confirm_command {
                    return Ok(Plan::Confirm(Confirm::Command { command: *command }));
                }
                if *command == CommandType::COMMAND_CAST {
                    let spell = SpellType::from_usize(*data1 as usize);
                    if d.spells[spell].global {
                        return Ok(Plan::Confirm(Confirm::CastGlobal { spell }));
                    }
                    let (teams, may) = cast_wars(g, units, spell);
                    if !teams.is_empty() || !may.is_empty() {
                        return Ok(Plan::Confirm(Confirm::CastWar { spell, teams, may }));
                    }
                }
            }
            let alt = *alt && d.commands[*command].all;
            Plan::Apply(Action::DoCommand { units: units.clone(), command: *command, data1: *data1, data2: *data2, alt })
        }

        Command::JoinGroup { unit, head } => {
            unit_of(g, h, *unit)?;
            not_worker_locked(g, &[*unit])?;
            if let Some(head) = head {
                unit_of(g, h, *head)?;
                not_worker_locked(g, &[*head])?;
            }
            Plan::Apply(Action::JoinGroup { unit: *unit, head: *head })
        }

        // Continues the group's queued missions (CvNetAutoMission): no new order, so a worker
        // under a governed civic takes it (its automation's own missions).
        Command::AutoMission { unit } => {
            unit_of(g, h, *unit)?;
            Plan::Apply(Action::AutoMission { unit: *unit })
        }

        Command::PushOrder { city, order, data, alt, shift, ctrl } => {
            city_of(g, h, *city)?;
            let c = *city;
            if g.city_is_governed(c) {
                // A governed city takes empire orders only (docs/GOVERNORS.md): the governor builds
                // the rest.
                return validate(g, h, &Command::EmpireOrder { city: c, order: *order, data: *data }, ctx);
            }
            // The rules' own reason (`view::refusal`): the check of the gate that failed.
            let why = match *order {
                OrderType::ORDER_TRAIN => {
                    let u = UnitType::from_usize(in_range("unit type", *data, d.units.len())?);
                    if !g.city_offers_unit(c, u) {
                        Some(format!("{} is not trained in this city.", names::display(d, u)))
                    } else {
                        g.city_train_refusal(c, u, false, false, false, false).map(|r| crate::view::refusal::train_refusal_text(g, c, u, r))
                    }
                }
                OrderType::ORDER_CONSTRUCT => {
                    let b = BuildingType::from_usize(in_range("building", *data, d.buildings.len())?);
                    g.city_construct_refusal(c, b, false, false, false).map(|r| crate::view::refusal::construct_refusal_text(g, c, b, r))
                }
                OrderType::ORDER_CREATE => {
                    let p = ProjectType::from_usize(in_range("project", *data, d.projects.len())?);
                    g.city_create_refusal(c, p, false, false).map(|r| crate::view::refusal::create_refusal_text(g, c, p, r))
                }
                OrderType::ORDER_MAINTAIN => {
                    let p = ProcessType::from_usize(in_range("process", *data, d.processes.len())?);
                    // `canMaintain`: an outpost, then the process's technology.
                    (!g.city_can_maintain(c, p, false)).then(|| match d.processes[p].tech_prereq.filter(|_| !g.cities[c].outpost) {
                        Some(t) => format!("Requires {}.", names::display(d, t)),
                        None => "The city is an outpost.".to_string(),
                    })
                }
                _ => return Err(invalid("field `order`: not a production order")),
            };
            if let Some(why) = why {
                return Err(cannot(why));
            }
            // CvGame::cityPushOrder: the flags it sends.
            let (shift, ctrl) = if g.city_production(c) > 0 {
                (*shift, !*shift)
            } else if *order == OrderType::ORDER_TRAIN && g.city_production_unit(c).map(|u| u.idx() as i32) == Some(*data) {
                (!*ctrl, *ctrl)
            } else {
                (*shift, *ctrl)
            };
            // CvNetPushOrder: pushOrder(eOrder, iData, -1, bAlt, !(bShift || bCtrl), bShift).
            Plan::Apply(Action::PushOrder { city: c, order: *order, data: *data, save: *alt, pop: !(shift || ctrl), append: shift })
        }

        Command::PopOrder { city, index } => {
            city_of(g, h, *city)?;
            let len = g.cities[*city].order_queue.len();
            in_range("queue index", *index, len)?;
            // A muster pick (docs/MUSTER.md, section 3), in a governed city or one run by hand:
            // taken off as `army_muster_remove` takes it (the city chooses again when its queue
            // empties; the last pick taken off ends the order).
            if let Some(a) = g.cities[*city].order_queue[*index as usize].muster.filter(|&a| g.armies.get(a).is_some_and(|ar| ar.owner == h)) {
                return validate(g, h, &Command::ArmyMusterRemove { army: a, index: *index }, ctx);
            }
            if g.city_is_governed(*city) {
                // Only an empire order comes off (the governor resumes after it).
                return validate(g, h, &Command::EmpireOrderRemove { city: *city, index: *index }, ctx);
            }
            // selectedCitiesGameNetMessage(GAMEMESSAGE_POP_ORDER): only while the queue has more
            // than one order.
            if len <= 1 {
                return Err(cannot("the only order cannot be removed: push its replacement instead"));
            }
            Plan::Apply(Action::PopOrder { city: *city, index: *index })
        }

        Command::OrderFirst { city, index, order, data } => {
            city_of(g, h, *city)?;
            if g.city_is_governed(*city) {
                return Err(cannot("A governed city's order of production is its governor's."));
            }
            let at = usize::try_from(*index).ok().and_then(|i| Some((i, g.cities[*city].order_queue.get(i)?)));
            let Some((index, o)) = at.filter(|(_, o)| o.order_type == *order && o.data1 == *data) else {
                return Err(cannot("The queue has changed."));
            };
            if o.empire {
                return Err(cannot("A lead order keeps its place."));
            }
            if index <= g.city_lead_orders(*city) {
                return Err(cannot("The order is already first."));
            }
            Plan::Apply(Action::OrderFirst { city: *city, index })
        }

        Command::ArmyForm { units } | Command::ArmySplit { units } | Command::ArmyGarrison { units } => {
            if units.is_empty() {
                return Err(invalid("field `units`: none"));
            }
            for &u in units {
                unit_of(g, h, u)?;
            }
            let plot = g.army_units_plot(h, units).map_err(cannot)?;
            if matches!(cmd, Command::ArmyGarrison { .. }) && !g.map.plots[plot].plot_city.is_some_and(|c| g.cities.contains(c) && g.cities[c].owner == h) {
                return Err(cannot("not in one of your cities"));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::ArmyJoin { units, army } => {
            army_of(g, h, *army)?;
            if units.is_empty() {
                return Err(invalid("field `units`: none"));
            }
            for &u in units {
                unit_of(g, h, u)?;
            }
            let plot = g.army_units_plot(h, units).map_err(cannot)?;
            if g.army_plot(*army) != Some(plot) {
                return Err(cannot("the group is not on their plot"));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        // The Break ice order: the rules' refusal, in its own words (`view::reasons`).
        Command::BreakIce { unit, x, y } => {
            unit_of(g, h, *unit)?;
            let Some(plot) = g.map.plot_xy(*x, *y) else { return Err(invalid(format!("({x}, {y}) is off the map"))) };
            if selection::is_busy(g, &[*unit]) {
                return Err(cannot("A selected unit is in combat."));
            }
            if let Some(r) = g.unit_break_ice_refusal(*unit, plot) {
                return Err(cannot(crate::view::reasons::break_ice_refusal_text(g, *unit, r)));
            }
            Plan::Apply(Action::BreakIce { unit: *unit, plot })
        }

        // Cleansing or defiling an Armageddon event: the rules' refusal, in its own words.
        Command::DoomAct { unit, defile } => {
            unit_of(g, h, *unit)?;
            if let Some(why) = crate::view::units::doom_act_refusal(g, *unit, *defile) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::DoomAct { unit: *unit, defile: *defile })
        }

        Command::BindSummon { units, spell } => {
            if units.is_empty() {
                return Err(cannot("no units"));
            }
            if let Some(why) = g.player_bind_summon_refusal(h, units, *spell) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::ArmyRename { army, name } => {
            army_of(g, h, *army)?;
            if name.trim().is_empty() || name.trim().chars().count() > 40 {
                return Err(cannot("a name of 1 to 40 characters"));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::ArmyDisband { army } | Command::ArmyUpgrade { army } => {
            army_of(g, h, *army)?;
            // The rules' refusal: no city, or no way to one.
            if matches!(cmd, Command::ArmyDisband { .. }) {
                g.army_disband_city(h, *army).map_err(cannot)?;
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::ArmyStation { army, station } => {
            use ffh_core::army::{EscortTarget, Station};
            army_of(g, h, *army)?;
            // The Muster order is taken by `army_muster` (docs/MUSTER.md): the rules' refusal.
            if let Station::Muster(_) = *station {
                return Err(cannot("use the muster command"));
            }
            // A land army's Raid (docs/RAIDS.md, section 3).
            if let Station::Raid(c) = *station {
                if g.army_is_fleet(*army) {
                    return Err(cannot("a fleet does not raid"));
                }
                if let Some(why) = g.army_raid_refusal(*army, c) {
                    return Err(cannot(why));
                }
            } else if !g.army_is_fleet(*army) && *station != Station::None && !matches!(station, Station::Escort(EscortTarget::Caravan(..))) {
                return Err(cannot("only a fleet takes this standing order"));
            }
            match *station {
                Station::Patrol(s) => {
                    in_range("station.patrol", s.idx() as i32, g.map.seas.len())?;
                    if !g.fleet_patrol_seas(h).contains(&s) {
                        return Err(cannot("that sea is out of your range"));
                    }
                }
                Station::Escort(EscortTarget::Army(b)) => army_of(g, h, b)?,
                Station::Escort(EscortTarget::Group(gr)) => {
                    if !g.groups.contains(gr) {
                        return Err(CmdErr::Gone);
                    }
                    if g.groups[gr].owner != h {
                        return Err(CmdErr::NotOwner);
                    }
                }
                // A caravan of a route of the human's (docs/TRADE.md 4.4), as the rules check it.
                Station::Escort(EscortTarget::Caravan(r, slot)) => {
                    if !g.routes.get(r).is_some_and(|route| route.owner == h) || slot as usize >= ffh_core::trade::CARAVAN_SLOTS {
                        return Err(cannot("no such caravan to escort"));
                    }
                    if g.armies[*army].disband_to.is_some() {
                        return Err(cannot(if g.army_is_fleet(*army) { "the fleet is disbanding" } else { "the group is disbanding" }));
                    }
                }
                Station::None | Station::Raid(_) | Station::Muster(_) => {}
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        // The Muster order (docs/MUSTER.md, section 3): the rules' refusals, in their words. The
        // command is given or refused as a whole (the army, each pick, then the picks together).
        Command::ArmyMuster { army, units } => {
            army_of(g, h, *army)?;
            if units.is_empty() {
                return Err(cannot("No units picked."));
            }
            if let Some(why) = g.army_muster_command_refusal(*army, units) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::ArmyMusterRemove { army, index } => {
            army_of(g, h, *army)?;
            if *index < 0 || !g.army_muster_picks(*army).iter().any(|&(i, _, _)| i == *index as usize) {
                return Err(cannot(if g.army_muster_city(*army).is_some() { "No such pick." } else { "The group does not muster." }));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        // Commissions (docs/MUSTER.md, section 5): the rules' refusals, in their words.
        Command::ArmyCommission { army } => {
            army_of(g, h, *army)?;
            if let Some(why) = g.army_commission_refusal(*army) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::ArmyDecommission { army } => {
            army_of(g, h, *army)?;
            if !g.armies[*army].commissioned {
                return Err(cannot("Not an army."));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::RaiseOutpost { city } => {
            city_of(g, h, *city)?;
            if let Some(why) = g.player_raise_outpost_refusal(h, *city) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        // Trade (docs/TRADE.md, 3.2): the rules' refusal, in its own words.
        Command::EstablishRoute { unit, city, cargo } => {
            unit_of(g, h, *unit)?;
            if !g.cities.contains(*city) {
                return Err(CmdErr::Gone);
            }
            if let Some(why) = g.unit_establish_refusal(*unit, *city, *cargo) {
                return Err(cannot(why.text(g)));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::RefitRoute { unit, route, cargo } => {
            unit_of(g, h, *unit)?;
            match g.routes.get(*route) {
                None => return Err(CmdErr::Gone),
                Some(r) if r.owner != h => return Err(CmdErr::NotOwner),
                Some(_) => {}
            }
            if let Some(why) = g.unit_refit_refusal(*unit, *route, *cargo) {
                return Err(cannot(why.text(g)));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::DissolveRoute { route } => {
            match g.routes.get(*route) {
                None => return Err(CmdErr::Gone),
                Some(r) if r.owner != h => return Err(CmdErr::NotOwner),
                Some(_) => {}
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::GovernRole { city, role } => {
            city_of(g, h, *city)?;
            in_range("role", role.idx() as i32, d.city_roles.len())?;
            g.player_check_city_role(h, *city, *role).map_err(cannot)?;
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::GovernCity { city, governed } => {
            city_of(g, h, *city)?;
            g.player_check_city_governed(h, *city, *governed).map_err(cannot)?;
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::GovernPriorities { roles } => {
            let max = d.defines.governor_max_priorities.max(0) as usize;
            if roles.len() > max {
                return Err(cannot(format!("At most {max} priorities.")));
            }
            for (i, r) in roles.iter().enumerate() {
                in_range("role", r.idx() as i32, d.city_roles.len())?;
                if roles[..i].contains(r) {
                    return Err(invalid(format!("field `roles`: {} twice", names::name(d, *r))));
                }
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::EmpireOrder { city, order, data } => {
            city_of(g, h, *city)?;
            match *order {
                OrderType::ORDER_TRAIN => in_range("unit type", *data, d.units.len())?,
                OrderType::ORDER_CONSTRUCT => in_range("building", *data, d.buildings.len())?,
                OrderType::ORDER_CREATE => in_range("project", *data, d.projects.len())?,
                OrderType::ORDER_MAINTAIN => return Err(cannot("A governed city's processes are its governor's.")),
                _ => return Err(invalid("field `order`: not a production order")),
            };
            g.city_check_empire_order(h, *city, *order, *data).map_err(cannot)?;
            Plan::Apply(Action::Army(Command::EmpireOrder { city: *city, order: *order, data: *data }))
        }

        Command::EmpireOrderRemove { city, index } => {
            city_of(g, h, *city)?;
            in_range("queue index", *index, g.cities[*city].order_queue.len())?;
            g.city_check_remove_empire_order(h, *city, *index as usize).map_err(cannot)?;
            Plan::Apply(Action::Army(Command::EmpireOrderRemove { city: *city, index: *index }))
        }

        Command::CitySally { city, .. } => {
            city_of(g, h, *city)?;
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::GateCreature { city, unit } => {
            city_of(g, h, *city)?;
            in_range("unit type", unit.idx() as i32, d.units.len())?;
            if let Some(why) = g.city_gate_creature_refusal(*city, *unit) {
                return Err(cannot(crate::view::planar_gate::refusal_text(g, why)));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::RazeCity { city } => {
            city_of(g, h, *city)?;
            if let Some(r) = g.player_raze_own_refusal(h, *city) {
                return Err(cannot(crate::view::armageddon::raze_own_refusal_text(r)));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::CityWaypoint { city, to } => {
            city_of(g, h, *city)?;
            if let Some(WaypointTo::Plot(x, y)) = to {
                on_map(g, *x, *y)?;
            }
            g.city_check_waypoint(h, *city, to.and_then(|t| t.resolve(g))).map_err(cannot)?;
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::Engage { by, to, squad, declare_war } => {
            let dest = on_map(g, to.0, to.1)?;
            let from = match by {
                EngageBy::Army(a) => {
                    army_of(g, h, *a)?;
                    if g.army_is_fleet(*a) {
                        return Err(cannot("a fleet fights the duel, not in battles"));
                    }
                    g.army_plot(*a).ok_or_else(|| cannot("the group is not on the map"))?
                }
                EngageBy::Units(units) => {
                    selection_of(g, h, units)?;
                    not_worker_locked(g, units)?;
                    g.unit_plot(units[0])
                }
                EngageBy::From(x, y) => on_map(g, *x, *y)?,
            };
            // The order is given on what the player sees (G5).
            if !g.plot_is_visible(dest, team) {
                return Err(cannot("you cannot see that plot"));
            }
            let ((fx, fy), (tx, ty)) = (g.map.xy(from), g.map.xy(dest));
            if g.step_distance(fx, fy, tx, ty) != 1 {
                return Err(cannot("an attack is on a plot next to the attackers"));
            }
            if g.plot_is_water(dest) {
                return Err(cannot("a battle at sea is a duel: move there instead"));
            }
            // Card: False Colours (docs/CARDS.md): units under false colours attack the civ at peace
            // there without the question; their battle's defenders are its units (the war is
            // declared at the battle).
            let colours = g.player_false_colours_team(h, from, dest);
            // The raid war (docs/RAIDS.md, 13.14): an attack on a city of its other side asks to
            // turn it into a war. The rules refuse the attack until then, so its attackers are
            // picked after the declaration (`engage`); here, some unit of the plot must be able to
            // attack at all.
            let mine: Vec<UnitId> = match by {
                EngageBy::Units(units) => units.clone(),
                _ => g.map.plots[from].units.iter().copied().filter(|&u| g.units[u].owner == h).collect(),
            };
            match raid_city_order(g, h, &mine, dest, *declare_war, colours)? {
                RaidOrder::No => {}
                RaidOrder::Ask(c) => return Ok(Plan::Confirm(c)),
                RaidOrder::Cancel => return Ok(Plan::Noop),
                RaidOrder::Declare(t) => {
                    if !mine.iter().any(|&u| g.unit_can_attack(u) && g.unit_can_move(u) && !g.unit_is_suicide(u)) {
                        return Err(cannot("no unit there can attack that plot now"));
                    }
                    return Ok(Plan::Apply(Action::Engage { by: by.clone(), from, to: dest, squad: *squad, war: Some(t) }));
                }
            }
            // selectionListMove's DECLAREWARMOVE: the first unit there whose attack needs a war asks.
            let rival = g.map.plots[from].units.iter().filter(|&&u| g.units[u].owner == h).find_map(|&u| g.unit_get_declare_war_move(u, dest)).filter(|_| colours.is_none());
            let mut war = None;
            if let Some(rival) = rival {
                match declare_war {
                    None => return Ok(Plan::Confirm(Confirm::DeclareWar { team: rival, move_anyway: false, standing: crate::view::casus_belli::declare_lines(g, h, rival) })),
                    Some(true) => war = Some(rival),
                    Some(false) => return Ok(Plan::Noop),
                }
            }
            let test = war.or(colours).map_or(WarTest::AtWar, WarTest::DeclareWar);
            let pool = g.engage_attackers(h, from, dest, test);
            if pool.is_empty() {
                return Err(cannot("no unit there can attack that plot now"));
            }
            if g.engage_defenders(dest, h, &pool, test).is_empty() {
                return Err(cannot("there is nobody to fight there"));
            }
            Plan::Apply(Action::Engage { by: by.clone(), from, to: dest, squad: *squad, war })
        }

        Command::SquadMove { unit, squad, cell } => {
            unit_of(g, h, *unit)?;
            if let Some(s) = *squad {
                squad_of(g, h, s)?;
            }
            let dest = squad.map_or(ffh_core::army::SquadDest::New, ffh_core::army::SquadDest::Squad);
            g.squad_move_check(h, *unit, dest, *cell).map_err(cannot)?;
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::SquadAuto { squad } => {
            squad_of(g, h, *squad)?;
            g.squad_auto_check(h, *squad).map_err(cannot)?;
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::SquadSort { squads } => {
            let Some(&first) = squads.first() else { return Err(invalid("field `squads`: none")) };
            for &s in squads {
                squad_of(g, h, s)?;
                g.squad_auto_check(h, s).map_err(cannot)?;
            }
            let (_, layouts, _) = squad_at(g, h, first)?;
            if squads.iter().any(|&s| !layouts.iter().any(|l| l.squad == Some(s))) {
                return Err(cannot("the squads must stand on one plot"));
            }
            Plan::Apply(Action::Army(cmd.clone()))
        }

        Command::DoTask { city, task, data1, data2, option, alt, shift, ctrl } => {
            city_of(g, h, *city)?;
            let c = *city;
            match *task {
                TaskType::TASK_RAZE | TaskType::TASK_DISBAND | TaskType::TASK_GIFT => {
                    return Err(invalid(format!("{} is only sent by its popup", names::name(d, *task))));
                }
                TaskType::TASK_HURRY => {
                    let hurry = HurryType::from_usize(in_range("hurry", *data1, d.hurries.len())?);
                    if !g.city_can_hurry(c, hurry, false) {
                        return Err(cannot(crate::view::reasons::hurry_refusal(g, c, hurry).unwrap_or_else(|| format!("{} cannot be used in {}.", names::display(d, hurry), crate::view::city_name(g, c)))));
                    }
                }
                TaskType::TASK_CONSCRIPT => {
                    let requested = if *data1 == -1 { None } else { Some(UnitType::from_usize(in_range("unit", *data1, d.units.len())?)) };
                    g.city_draft(c).select(requested).map_err(|r| cannot(crate::view::reasons::draft_reason(g, c, r)))?;
                }
                TaskType::TASK_SET_EMPHASIZE => {
                    in_range("emphasize", *data1, d.emphasizes.len())?;
                    if g.city_is_governed(c) {
                        return Err(cannot("a governed city's emphasis is its governor's"));
                    }
                }
                TaskType::TASK_CHANGE_SPECIALIST => {
                    // The city screen's specialist +/- buttons (WIDGET_CHANGE_SPECIALIST with
                    // iData2 = 1 or -1, CvMainInterface.py), shown as updateCitizenButtons does.
                    let s = SpecialistType::from_usize(in_range("specialist", *data1, d.specialists.len())?);
                    let (plus, minus) = specialist_buttons(g, c, s);
                    match *data2 {
                        1 if !plus => return Err(cannot(format!("no more {} possible", names::display(d, s)))),
                        -1 if !minus => return Err(cannot(format!("no {} to remove", names::display(d, s)))),
                        1 | -1 => {}
                        other => return Err(invalid(format!("field `data2`: the change is 1 or -1 (the +/- buttons), got {other}"))),
                    }
                }
                TaskType::TASK_CHANGE_WORKING_PLOT | TaskType::TASK_CLEAR_WORKING_OVERRIDE => {
                    // handleCityScreenPlotPicked / RightPicked: a plot of the city that we own.
                    let i = in_range("city plot index", *data1, g.city_num_city_plots(c) as usize)?;
                    let owned = g.city_index_plot(c, i).is_some_and(|p| g.map.plots[p].owner == Some(h));
                    if !owned {
                        return Err(cannot("not a plot of ours"));
                    }
                }
                TaskType::TASK_LIBERATE => {
                    // The liberate button and the FREE_COLONY popup send iData1 = 0
                    // (`liberate(bConquest = false)`); 1 is the conquest path of acquireCity.
                    if *data1 != 0 {
                        return Err(invalid(format!("field `data1`: must be 0 for TASK_LIBERATE, got {data1}")));
                    }
                    if g.city_liberation_player(c, false).is_none() {
                        return Err(cannot("nobody to liberate the city to"));
                    }
                }
                TaskType::TASK_RALLY_PLOT => {
                    on_map(g, *data1, *data2)?;
                }
                TaskType::TASK_SET_AUTOMATED_PRODUCTION | TaskType::TASK_CLEAR_ORDERS => not_governed(g, c)?,
                TaskType::TASK_SET_AUTOMATED_CITIZENS | TaskType::TASK_CLEAR_RALLY_PLOT => {}
                _ => return Err(invalid("field `task`: unknown task")),
            }
            Plan::Apply(Action::DoTask { city: c, task: *task, data1: *data1, data2: *data2, option: *option, alt: *alt, shift: *shift, ctrl: *ctrl })
        }

        Command::Research { tech, shift } => {
            if let Some(t) = tech {
                if let Some(r) = g.player_ever_research_refusal(h, *t) {
                    return Err(cannot(crate::view::reasons::ever_research_text(g, h, *t, r)));
                }
            }
            Plan::Apply(Action::Research { tech: *tech, shift: *shift })
        }


        Command::UpdateCivics { civics } => {
            let mut v = g.players[h].civics.clone();
            let mut seen: Vec<CivicOptionType> = Vec::new();
            for &c in civics {
                let o = d.civics[c].civic_option_type.ok_or_else(|| invalid(format!("{} has no civic option", names::name(d, c))))?;
                if seen.contains(&o) {
                    return Err(invalid(format!("two civics for {}", names::name(d, o))));
                }
                seen.push(o);
                if v[o] != Some(c) {
                    if let Some(r) = g.player_civic_refusal(h, c) {
                        return Err(cannot(format!("{}: {}.", names::display(d, c), crate::view::reasons::civic_refusal_text(g, r))));
                    }
                }
                v[o] = Some(c);
            }
            if let Some(r) = g.player_revolution_refusal(h, Some(&v)) {
                return Err(cannot(crate::view::reasons::revolution_refusal_text(g, r)));
            }
            Plan::Apply(Action::Revolution { civics: v })
        }

        Command::PercentChange { commerce, change } => {
            // The slider buttons send +/- COMMERCE_PERCENT_CHANGE_INCREMENTS (CvMainInterface.py).
            let step = d.defines.commerce_percent_change_increments;
            if *change != step && *change != -step {
                return Err(invalid(format!("field `change`: must be {step} or -{step} (COMMERCE_PERCENT_CHANGE_INCREMENTS), got {change}")));
            }
            if !g.player_is_commerce_flexible(h, *commerce) {
                return Err(cannot(format!("{} is not adjustable", names::display(d, *commerce))));
            }
            Plan::Apply(Action::PercentChange { commerce: *commerce, change: *change })
        }

        Command::Convert { religion } => {
            if let Some(r) = g.player_convert_refusal(h, *religion) {
                return Err(cannot(crate::view::reasons::convert_refusal_text(g, r)));
            }
            Plan::Apply(Action::Convert { religion: *religion })
        }

        Command::DeclareWar { team: t } => {
            in_range("team", t.0 as i32, g.num_teams())?;
            if let Some(r) = g.team_declare_war_refusal(team, *t) {
                return Err(cannot(crate::view::reasons::war_refusal_text(g, team, *t, r)));
            }
            Plan::Apply(Action::DeclareWar { team: *t })
        }

        Command::DeclareRaid { team: t } => {
            in_range("team", t.0 as i32, g.num_teams())?;
            if let Some(r) = g.team_declare_raid_refusal(team, *t) {
                return Err(cannot(crate::view::reasons::war_refusal_text(g, team, *t, r)));
            }
            Plan::Apply(Action::DeclareRaid { team: *t })
        }

        Command::DemandCapitulation { team: t } => {
            in_range("team", t.0 as i32, g.num_teams())?;
            if let Some(why) = crate::view::capitulation::refusal(g, team, *t) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::DemandCapitulation { team: *t })
        }

        Command::ProposeDeal { to, give, get } => {
            // The diplomacy screen offers only the trade tables' items (`view::diplo`); the AI
            // answers with `AI_considerOffer(eHuman, pTheirList = give, pOurList = get)`, which
            // the exe asks before it sends the implementDeal message.
            crate::view::diplo::check_deal(g, h, *to, give, get)?;
            let accept = g.controller(*to).consider_offer(g, *to, h, give, get);
            if !accept {
                return Ok(Plan::Declined);
            }
            Plan::Apply(Action::ImplementDeal { to: *to, give: give.clone(), get: get.clone() })
        }

        Command::CancelDeal { deal } => {
            if !g.deals.contains(*deal) {
                return Err(CmdErr::Gone);
            }
            let dl = &g.deals[*deal];
            if dl.first_player != h && dl.second_player != h {
                return Err(CmdErr::NotOwner);
            }
            if g.deal_is_uncancelable_vassal_deal(*deal, Some(h)) {
                return Err(cannot(VASSAL_PERMANENT));
            }
            if !g.deal_is_cancelable(*deal, Some(h)) {
                let turns = g.deal_turns_to_cancel(*deal, Some(h));
                return Err(cannot(if turns > 0 { format!("the deal may be cancelled in {turns} turns") } else { "the deal may not be cancelled".to_string() }));
            }
            Plan::Apply(Action::CancelDeal { deal: *deal })
        }

        Command::FormVassal { cities } => {
            crate::view::vassals::check_cities(g, h, cities).map_err(invalid)?;
            if let Some(r) = g.player_form_vassal_refusal(h, cities) {
                return Err(cannot(crate::view::vassals::refusal_text(g, r)));
            }
            Plan::Apply(Action::FormVassal { cities: cities.clone() })
        }

        Command::VassalMandate { vassal, mandate } => {
            let Some(m) = ffh_core::vassals::VassalMandate::from_u8(*mandate) else {
                return Err(invalid(format!("unknown vassal mandate {mandate}")));
            };
            let targets = match vassal {
                Some(v) => {
                    if !g.player_is_master_of(h, *v) {
                        return Err(cannot("That civilization is not your vassal."));
                    }
                    vec![*v]
                }
                None => {
                    let vs = g.player_vassals(h);
                    if vs.is_empty() {
                        return Err(cannot("You have no vassals."));
                    }
                    vs
                }
            };
            Plan::Apply(Action::VassalMandate { vassals: targets, mandate: m })
        }

        Command::VassalOffense { vassal, war, raid } => {
            if war.is_none() && raid.is_none() {
                return Err(invalid("specify war and/or raid"));
            }
            let targets = match vassal {
                Some(v) => {
                    if !g.player_is_master_of(h, *v) {
                        return Err(cannot("That civilization is not your vassal."));
                    }
                    vec![*v]
                }
                None => {
                    let vs = g.player_vassals(h);
                    if vs.is_empty() {
                        return Err(cannot("You have no vassals."));
                    }
                    vs
                }
            };
            Plan::Apply(Action::VassalOffense { vassals: targets, war: *war, raid: *raid })
        }

        Command::VassalWaypoint { vassal, kind, target } => {
            use ffh_core::vassals::VassalWaypoint as W;
            let wp = match kind.as_str() {
                "none" => W::None,
                "assault" => W::Assault(CityId(u32::try_from(target.ok_or_else(|| invalid("missing target city"))?).map_err(|_| invalid("bad city id"))?)),
                "defend" => W::Defend(CityId(u32::try_from(target.ok_or_else(|| invalid("missing target city"))?).map_err(|_| invalid("bad city id"))?)),
                "support" => W::Support(ArmyId(u32::try_from(target.ok_or_else(|| invalid("missing target group"))?).map_err(|_| invalid("bad army id"))?)),
                "raid" => W::Raid(CityId(u32::try_from(target.ok_or_else(|| invalid("missing target city"))?).map_err(|_| invalid("bad city id"))?)),
                other => return Err(invalid(format!("unknown waypoint kind {other:?}"))),
            };
            let targets = match vassal {
                Some(v) => {
                    if let Some(why) = g.player_vassal_waypoint_refusal(h, *v, wp) {
                        return Err(cannot(why));
                    }
                    vec![*v]
                }
                None => {
                    let vs = g.player_vassals(h);
                    if vs.is_empty() {
                        return Err(cannot("You have no vassals."));
                    }
                    if let Some(why) = g.player_vassal_waypoint_refusal(h, vs[0], wp) {
                        return Err(cannot(why));
                    }
                    vs
                }
            };
            Plan::Apply(Action::VassalWaypoint { vassals: targets, waypoint: wp })
        }

        Command::VassalTransferCity { vassal, city } => {
            if let Some(why) = g.player_transfer_city_to_vassal_refusal(h, *vassal, *city) {
                return Err(cannot(why));
            }
            Plan::Apply(Action::VassalTransferCity { vassal: *vassal, city: *city })
        }

        Command::Event { triggered, event } => {
            if !ctx.events.contains(triggered) {
                return Err(CmdErr::Gone);
            }
            let Some(data) = g.player_get_event_triggered(h, *triggered) else { return Err(CmdErr::Gone) };
            if !d.event_triggers[data.trigger].events.contains(event) {
                return Err(invalid(format!("{} is not an option of this event", names::name(d, *event))));
            }
            if let Some(r) = g.player_event_refusal(h, *event, data) {
                return Err(cannot(crate::view::reasons::event_refusal_text(g, h, r)));
            }
            Plan::Apply(Action::Event { triggered: *triggered, event: *event })
        }

        Command::Vote { vote, choice } => {
            let Some(pending) = decision::pending_votes(g, h).into_iter().find(|v| v.vote == *vote) else {
                return Err(if g.vote_triggered(*vote).is_some() { cannot("this vote is not waiting for you") } else { CmdErr::Gone });
            };
            if !pending.choices.contains(choice) {
                return Err(cannot("this choice is not offered for this vote"));
            }
            Plan::Apply(Action::Vote { vote: *vote, choice: *choice })
        }

        Command::Election { selection, option } => {
            // The human's open election popups are the selections ffh-core kept for it.
            let Some(e) = decision::pending_elections(g, h).into_iter().find(|e| e.selection == *selection) else {
                return Err(CmdErr::Gone);
            };
            if let Some(i) = option {
                if *i >= e.options.len() {
                    return Err(invalid(format!("field `option`: the election has {} resolutions (0..{}), or none", e.options.len(), e.options.len())));
                }
            }
            Plan::Apply(Action::Election { selection: *selection, option: *option })
        }

        Command::SetOption { option, value } => {
            const ALLOWED: [PlayerOptionType; 4] = [
                PlayerOptionType::PLAYEROPTION_STACK_ATTACK,
                PlayerOptionType::PLAYEROPTION_QUICK_MOVES,
                PlayerOptionType::PLAYEROPTION_NO_UNIT_CYCLING,
                PlayerOptionType::PLAYEROPTION_WAIT_END_TURN,
            ];
            if !ALLOWED.contains(option) {
                return Err(cannot(format!("{} cannot be changed here", names::display(d, *option))));
            }
            Plan::Apply(Action::SetOption { option: *option, value: *value })
        }

        Command::AutoMoves => Plan::Apply(Action::AutoMoves),

        Command::EndTurn { force, declare_war } => {
            let p = decision::pending(g, h, ctx.events);
            // A pending world spell with a valid target is cast before the turn ends (docs/CARDS.md,
            // "World rituals"): refused even when forced.
            if let Some(due) = &p.cast_due {
                return Err(cannot(due.reason.clone()));
            }
            if !p.specialties.is_empty() { return Err(cannot("Choose a city perk before ending the turn.")); }
            let ready = p.ready_groups.len();
            if !force && (p.popups() > 0 || ready > 0) {
                return Ok(Plan::Confirm(Confirm::EndTurn {
                    events: p.events.len(),
                    votes: p.votes.len(),
                    elections: p.elections.len(),
                    research: p.research_needed,
                    ready_units: ready,
                    crusade_calls: p.crusade_calls.len(),
                }));
            }
            // The raid war's cap (docs/RAIDS.md, 13.14): asked even when forced.
            let over = g.player_raid_wars_over_cap(h);
            if !over.is_empty() && !declare_war {
                let standing = crate::view::raid_war::cap_standing_lines(g, h, &over);
                return Ok(Plan::Confirm(Confirm::RaidCap { wars: over, lines: crate::view::raid_war::over_cap_lines(g, h), standing }));
            }
            Plan::Apply(Action::EndTurn { drop_events: !p.events.is_empty(), close_elections: p.elections.iter().map(|e| e.selection).collect() })
        }

        Command::AutoPlay { turns } => {
            if !(1..=10_000).contains(turns) {
                // 0 is the stop, sent while the AI autoplay runs (transport `running_reply`).
                return Err(invalid("field `turns`: expected 1..=10000 (0 stops a running autoplay)"));
            }
            Plan::Apply(Action::AutoPlay { turns: *turns })
        }

        Command::SetArmageddon { value } => {
            if !(0..=100).contains(value) {
                return Err(invalid("field `value`: expected 0..=100 (percent of the counter's limit)"));
            }
            Plan::Apply(Action::SetArmageddon { value: *value })
        }

        Command::SetPlan { orders } => {
            if let Some(t) = orders.target {
                in_range("target", t.0 as i32, g.num_teams())?;
            }
            Plan::Apply(Action::SetPlan { plan: Box::new(grand_plan::order(g, h, orders).map_err(cannot)?) })
        }

        Command::ChooseSpecialty { city, option } => {
            if !g.cities.contains(*city) { return Err(CmdErr::Gone); }
            if g.cities[*city].owner != h { return Err(cannot("this city is not yours")); }
            if g.cities[*city].specialty.is_some() || *option >= g.cities[*city].specialty_options.len() { return Err(cannot("choose one of the offered perks")); }
            Plan::Apply(Action::ChooseSpecialty { city: *city, option: *option })
        }
        Command::CrusadeAnswer { crusade, strength } => {
            let id = CrusadeId(*crusade);
            let Some(c) = g.crusade(id) else { return Err(CmdErr::Gone) };
            let Some(call) = c.calls.iter().find(|x| x.player == h) else { return Err(cannot("you were not called to this crusade")) };
            if call.answer.is_some() || call.settled {
                return Err(cannot("this call is answered already"));
            }
            let pledge = match strength {
                None => Pledge::Refuse,
                Some(s) if *s >= 1 => Pledge::Strength(*s),
                Some(s) => return Err(invalid(format!("field `strength`: at least 1, or null to refuse, got {s}"))),
            };
            Plan::Apply(Action::CrusadeAnswer { crusade: id, pledge })
        }

        Command::CrusadeLend { crusade, units } => {
            let id = CrusadeId(*crusade);
            if g.crusade(id).is_none() {
                return Err(CmdErr::Gone);
            }
            lendable_units(g, h, units)?;
            g.crusade_can_lend(id, h).map_err(|e| cannot(lend_error(e)))?;
            Plan::Apply(Action::CrusadeLend { crusade: id, units: units.clone() })
        }

        Command::CastAt { unit, spell, target, confirmed } => {
            unit_of(g, h, *unit)?;
            let info = &d.spells[*spell];
            let Some(kind) = info.target else {
                return Err(invalid(format!("{} has no target: it is cast with do_command COMMAND_CAST", names::name(d, *spell))));
            };
            let t = target.resolve(g)?;
            if !crate::view::cards::target_is_kind(t, kind) {
                return Err(invalid(format!("field `target`: {} is cast at a {}", names::name(d, *spell), crate::view::cards::target_kind_name(kind))));
            }
            if selection::is_busy(g, &[*unit]) || !g.unit_can_cast_untargeted(*unit, *spell, false) {
                return Err(cannot(format!("{} cannot be cast by this unit now", names::display(d, *spell))));
            }
            if !g.unit_spell_targets(*unit, *spell).contains(&t) {
                return Err(cannot(format!("that is not a valid target of {}", names::display(d, *spell))));
            }
            // A pending world spell (docs/CARDS.md, "World rituals") is due before the turn ends:
            // its cast needs no confirmation.
            let pending = info.ritual_charge.is_some_and(|r| g.player_world_ritual_pending(h, r));
            if !confirmed {
                if (info.global || info.once) && !pending {
                    return Ok(Plan::Confirm(Confirm::CastGlobal { spell: *spell }));
                }
                if info.causes_war {
                    if let Some(team) = target_war_team(g, h, t) {
                        return Ok(Plan::Confirm(Confirm::CastWar { spell: *spell, teams: vec![team], may: Vec::new() }));
                    }
                }
            }
            Plan::Apply(Action::CastAt { unit: *unit, spell: *spell, target: t })
        }

        Command::Place { spell, target } => {
            if !d.spells[*spell].place_on_charge {
                return Err(invalid(format!("{} is not placed: it is cast by a unit", names::name(d, *spell))));
            }
            let t = target.resolve(g)?;
            if !g.player_can_place(h, *spell) {
                return Err(cannot(format!("{} cannot be placed now: no cast is pending", names::display(d, *spell))));
            }
            if !g.player_place_targets(h, *spell).contains(&t) {
                return Err(cannot(format!("that is not a valid target of {}", names::display(d, *spell))));
            }
            Plan::Apply(Action::Place { spell: *spell, target: t })
        }

        Command::ProposeLoan { to, lend, target, defend, strength, duration, give, get, units } => {
            in_range("player", to.0 as i32, g.num_players())?;
            if !g.is_civ_player_slot(*to) {
                return Err(invalid("field `to`: not a civilization"));
            }
            in_range("team", target.0 as i32, g.num_teams())?;
            if *to == h {
                return Err(invalid("field `to`: yourself"));
            }
            if !g.player_can_contact(h, *to) {
                return Err(cannot(format!("no contact with {}", crate::view::player_name(g, *to))));
            }
            let (lender, borrower) = if *lend { (h, *to) } else { (*to, h) };
            let mission = if *defend { LoanMission::Defend } else { LoanMission::Attack };
            let terms = LoanTerms { lender, borrower, target: *target, mission, strength: *strength, duration: *duration };
            g.loan_check(&terms).map_err(|e| cannot(loan_error(e)))?;
            if !give.is_empty() || !get.is_empty() {
                crate::view::diplo::check_deal(g, h, *to, give, get)?;
            }
            if !units.is_empty() {
                if !lend {
                    return Err(invalid("field `units`: only when you lend"));
                }
                lendable_units(g, h, units)?;
                let sum: i32 = units.iter().map(|&u| g.crusade_unit_force(u)).sum();
                if sum < *strength {
                    return Err(cannot(format!("the units have only {}% of the strength agreed", sum as i64 * 100 / *strength as i64)));
                }
            }
            let (lender_gives, borrower_gives) = if *lend { (give.clone(), get.clone()) } else { (get.clone(), give.clone()) };
            let proposal = LoanProposal { terms, from: h, lender_gives, borrower_gives };
            match g.controller(*to).consider_loan(g, *to, &proposal) {
                LoanAnswer::Accept => Plan::Apply(Action::AgreeLoan { proposal, units: units.clone() }),
                LoanAnswer::Refuse => Plan::Declined,
                LoanAnswer::Counter(c) => {
                    let human_lends = c.terms.lender == h;
                    let (give, get) = if human_lends { (c.lender_gives, c.borrower_gives) } else { (c.borrower_gives, c.lender_gives) };
                    // The units the human picked, while they still cover the strength asked.
                    let picked: i32 = units.iter().map(|&u| g.crusade_unit_force(u)).sum();
                    let units = if human_lends && picked >= c.terms.strength { units.clone() } else { Vec::new() };
                    Plan::Confirm(Confirm::LoanCounter {
                        to: *to,
                        lend: human_lends,
                        target: c.terms.target,
                        defend: c.terms.mission == LoanMission::Defend,
                        strength: c.terms.strength,
                        strength_text: crate::view::crusade::strength_text(g, h, c.terms.strength),
                        duration: c.terms.duration,
                        give,
                        get,
                        units,
                    })
                }
            }
        }
    })
}

/// Units the human lends: given, distinct, its own, each lendable.
fn lendable_units(g: &Game, h: PlayerId, units: &[UnitId]) -> Result<(), CmdErr> {
    if units.is_empty() {
        return Err(invalid("field `units`: no unit"));
    }
    for (i, &u) in units.iter().enumerate() {
        unit_of(g, h, u)?;
        if units[..i].contains(&u) {
            return Err(invalid(format!("field `units`: unit {} twice", u.0)));
        }
        if !g.crusade_unit_lendable(u) {
            return Err(cannot(format!("the {} cannot be lent (only combat land units, not summoned, not aboard a ship or carrying units, not in another civilization's city)", names::display(g.d, g.units[u].unit_type))));
        }
    }
    Ok(())
}

/// Why lending is refused, for people.
fn lend_error(e: LendError) -> String {
    match e {
        LendError::NoSuchCrusade => "no such crusade".into(),
        LendError::Dissolving => "the crusade is ending".into(),
        LendError::NotAllowed => "you cannot lend to this crusade (you are its target, its target's vassal or master, or a Host)".into(),
        LendError::NotALoanLender => "a loan's general takes units only through an agreed loan".into(),
        LendError::NotLendable(_) => "a unit cannot be lent".into(),
        LendError::NoUnits => "no unit".into(),
    }
}

/// Why a loan cannot be made, for people.
pub(crate) fn loan_error(e: LoanError) -> String {
    match e {
        LoanError::NotAllowed => "no loan between these two (same team, a Host, no contact, or at war with each other)".into(),
        LoanError::NotAtWar => "the borrower is not at war with that team".into(),
        LoanError::BadTerms => "terms out of range (strength, duration or target)".into(),
        LoanError::CannotLend(l) => format!("the lender cannot lend against that team: {}", lend_error(l)),
        LoanError::NotEnoughUnits => "the lender cannot spare that much strength".into(),
        LoanError::BadPayment => "a payment item cannot be traded".into(),
        LoanError::NoGeneral => "no general can be called against that team".into(),
    }
}

/// The city screen's specialist buttons for `s` in city `c` (CvMainInterface.py
/// `updateCitizenButtons`): `(plus, minus)`, whether the + and - buttons are shown, which is
/// what `do_task TASK_CHANGE_SPECIALIST` with `data2` 1 / -1 accepts. + needs
/// `isSpecialistValid(s, 1)` and room (automated citizens, or fewer than the population plus
/// the free specialists); - a specialist to remove (with automated citizens the larger of the
/// count and the forced count).
pub fn specialist_buttons(g: &Game, c: CityId, s: SpecialistType) -> (bool, bool) {
    let city = &g.cities[c];
    let count = if city.citizens_automated { city.specialist_count[s].max(city.force_specialist_count[s]) } else { city.specialist_count[s] };
    let room = city.citizens_automated || count < city.population + g.city_total_free_specialists(c);
    (g.city_is_specialist_valid(c, s, 1) && room, count > 0)
}

/// The wars `units` would start by casting `spell` where they stand, each those of them that can
/// cast it: the teams it declares war on, and those it only may (`Game::unit_cast_wars`). FfH
/// asked for the spells its data marks `bCausesWar` only, by a scan of its own that missed some of
/// them and warned of wars that never came.
fn cast_wars(g: &Game, units: &[UnitId], spell: SpellType) -> (Vec<TeamId>, Vec<TeamId>) {
    let (mut teams, mut may) = (Vec::new(), Vec::new());
    for w in units.iter().filter(|&&u| g.unit_can_cast(u, spell, false)).flat_map(|&u| g.unit_cast_wars(u, spell)) {
        let list = if w.certain { &mut teams } else { &mut may };
        if !list.contains(&w.team) {
            list.push(w.team);
        }
    }
    may.retain(|t| !teams.contains(t));
    (teams, may)
}

/// The team a `bCausesWar` spell cast at target `t` would start a war with (the CONFIRMCASTWAR
/// question of a spell cast at a distance): the team owning the target (a plot's or a city's
/// owner, a unit's, a player's) when it is another team, not our vassal and not at war with us.
fn target_war_team(g: &Game, h: PlayerId, t: SpellTarget) -> Option<TeamId> {
    let team = g.players[h].team;
    let owner = match t {
        SpellTarget::Plot(p) => g.map.plots[p].owner,
        SpellTarget::City(c) => g.cities.get(c).map(|city| city.owner),
        SpellTarget::Unit(u) => g.units.get(u).map(|unit| unit.owner),
        SpellTarget::Player(p) => Some(p),
        SpellTarget::Choice(_) => None,
    }?;
    let other = g.players[owner].team;
    (other != team && !g.teams[other].vassal[team] && !g.teams[other].at_war[team]).then_some(other)
}

// ---------------------------------------------------------------------------------------------
// Application: the CvNet*::Execute ports
// ---------------------------------------------------------------------------------------------

/// `selectionListGameNetMessage(GAMEMESSAGE_JOIN_GROUP)` unless the selection mirrors a group:
/// the head leaves its group for a new one and the others join it. Returns the group.
fn join_selection(g: &mut Game, units: &[UnitId]) -> Option<GroupId> {
    if let Some(grp) = selection::mirrors_group(g, units) {
        return Some(grp);
    }
    let head = units[0];
    // CvNetJoinGroup(head, -1): joinGroup(NULL) makes a new group; then joinGroup(head's group)
    // for every selected unit (the head's own message is a no-op).
    g.unit_join_group(head, None, true);
    let grp = g.units.get(head)?.group?;
    for &u in &units[1..] {
        if g.units.contains(u) {
            g.unit_join_group(u, Some(grp), true);
        }
    }
    g.units.get(head)?.group
}

/// Orders `units` of `h` to plot (`x`, `y`): each party of the selection ([`selection::parties`])
/// goes there itself. An attack on the next plot is one battle, as the preview shows it: the party
/// with the strongest squad attacks, and the others follow only if no visible enemy is left there.
fn move_selection(g: &mut Game, h: PlayerId, units: &[UnitId], x: i32, y: i32, append: bool) {
    let mut parties = selection::parties(g, h, units);
    let to = g.map.plot_xy(x, y).filter(|_| parties.len() > 1);
    let mut attack = None;
    if let Some(to) = to {
        let from = g.unit_plot(units[0]);
        let ((fx, fy), busy) = (g.map.xy(from), append && units.iter().any(|&u| g.units[u].group.is_some_and(|gr| !g.groups[gr].mission_queue.is_empty())));
        if !busy && g.plot_distance(fx, fy, x, y) == 1 && g.plot_is_visible_enemy_unit(to, h) {
            let i = selection::attacking_party(g, h, &parties, to);
            parties.swap(0, i);
            attack = Some(to);
        }
    }
    for (i, party) in parties.iter().enumerate() {
        if i > 0 && attack.is_some_and(|to| g.plot_is_visible_enemy_unit(to, h)) {
            break;
        }
        order_party(g, h, party, MissionType::MISSION_MOVE_TO, x, y, 0, append);
    }
}

/// One party's order: its units that are left join into one group, which gets the mission.
fn order_party(g: &mut Game, h: PlayerId, party: &[UnitId], mission: MissionType, data1: i32, data2: i32, flags: i32, append: bool) {
    let left: Vec<UnitId> = party.iter().copied().filter(|&u| g.units.get(u).is_some_and(|x| x.owner == h)).collect();
    if left.is_empty() {
        return;
    }
    if let Some(grp) = join_selection(g, &left) {
        // selectionListGameNetMessage(PUSH_MISSION, ..) -> CvNetPushMission.
        g.group_push_mission(grp, mission, data1, data2, flags, append, true, None, None, None);
    }
}

/// Gives the parties of the selection `units` of `h` a mission: each that can start it (all of
/// them were checked together before).
fn mission_selection(g: &mut Game, h: PlayerId, units: &[UnitId], mission: MissionType, data1: i32, data2: i32, flags: i32, append: bool) {
    if mission == MissionType::MISSION_MOVE_TO {
        return move_selection(g, h, units, data1, data2, append);
    }
    let parties = selection::parties(g, h, units);
    let several = parties.len() > 1;
    let team = g.players[h].team;
    for party in parties {
        let party: Vec<UnitId> = party.into_iter().filter(|&u| g.units.get(u).is_some_and(|x| x.owner == h)).collect();
        if party.is_empty() || several && !selection::can_start_mission(g, &party, mission, data1, data2, mission_plot(g, team, &party, append), false) {
            continue;
        }
        order_party(g, h, &party, mission, data1, data2, flags, append);
    }
}

/// The largest army of `h` on `plot` (most units there, then the lowest id), if any.
fn largest_army_on(g: &Game, h: PlayerId, plot: PlotIdx) -> Option<ArmyId> {
    let mut counts: Vec<(ArmyId, i32)> = Vec::new();
    for &u in &g.map.plots[plot].units {
        let Some(a) = g.units[u].army.filter(|&a| g.units[u].owner == h && g.armies.contains(a) && g.armies[a].owner == h && !g.army_is_fleet(a)) else { continue };
        match counts.iter_mut().find(|(b, _)| *b == a) {
            Some((_, n)) => *n += 1,
            None => counts.push((a, 1)),
        }
    }
    counts.into_iter().max_by(|(a, n), (b, m)| n.cmp(m).then(b.cmp(a))).map(|(a, _)| a)
}

/// The `engage` command after `validate` (docs/ENGAGEMENTS.md): the war declaration, the
/// launching group (the army's; the group of the selection's party with the squad given, else with
/// the strongest; else the group of the largest army on the plot, else of the squad's first unit or
/// the pool's), then one engagement through
/// `group_attack_force` (`MOVE_DIRECT_ATTACK`: the plot is next to it; a refusal changes nothing)
/// with the squad given (else the strongest). When the launching group took the plot, the
/// selection's other parties follow it.
fn engage(g: &mut Game, h: PlayerId, by: &EngageBy, from: PlotIdx, to: PlotIdx, squad: Option<SquadId>, war: Option<TeamId>) {
    let team = g.players[h].team;
    if let Some(t) = war {
        g.team_declare_war(team, t, false, None);
    }
    let pool = g.engage_attackers(h, from, to, WarTest::AtWar);
    let mut follow = Vec::new();
    let launcher = match by {
        EngageBy::Army(a) => g.armies.get(*a).and_then(|a| a.group),
        EngageBy::Units(units) => {
            let mut parties = selection::parties(g, h, units);
            let of_squad = squad.and_then(|s| parties.iter().position(|p| p.iter().any(|&u| pool.contains(&u) && g.units[u].squad == Some(s))));
            let i = of_squad.unwrap_or_else(|| if parties.len() > 1 { selection::attacking_party(g, h, &parties, to) } else { 0 });
            let party = parties.remove(i);
            follow = parties;
            join_selection(g, &party)
        }
        EngageBy::From(..) => {
            let army = largest_army_on(g, h, from);
            let first = squad.and_then(|s| pool.iter().copied().find(|&u| g.units[u].squad == Some(s))).or(pool.first().copied());
            army.and_then(|a| g.armies[a].group).or_else(|| first.and_then(|u| g.units[u].group))
        }
    };
    let Some(grp) = launcher.filter(|&gr| g.groups.contains(gr)) else { return };
    if squad.is_none() {
        // Alertness: an attack ordered on a plot the player sees, as a move's mission records it.
        g.groups[grp].last_plot_visible = g.plot_is_visible(to, team);
    }
    let (x, y) = g.map.xy(to);
    let _ = g.group_attack_force(grp, x, y, ffh_core::defs::MOVE_DIRECT_ATTACK, squad);
    if g.groups.contains(grp) && g.group_plot(grp) == Some(to) {
        for party in follow {
            order_party(g, h, &party, MissionType::MISSION_MOVE_TO, x, y, 0, false);
        }
    }
}

/// What an order the raid war refuses becomes ([`raid_city_order`], [`raid_mission_order`]).
enum RaidOrder {
    /// The raid war is not what is in the way: the order as it is.
    No,
    /// The question (`declare_war` unanswered).
    Ask(Confirm),
    /// Yes: declare war on this team (the raid war becomes a war), then the order.
    Declare(TeamId),
    /// No: nothing.
    Cancel,
}

/// An order of `units` of human `h` onto `plot`, when it holds a city of a raid war's other side
/// (docs/RAIDS.md, 13.14; not under false colours), as `declare_war` answers its question. A
/// refused declaration is the refusal.
fn raid_city_order(g: &Game, h: PlayerId, units: &[UnitId], plot: PlotIdx, declare_war: Option<bool>, colours: Option<TeamId>) -> Result<RaidOrder, CmdErr> {
    let Some((team, city)) = crate::view::raid_war::city_target(g, h, units, plot).filter(|_| colours.is_none()) else { return Ok(RaidOrder::No) };
    raid_answer(g, h, team, declare_war, || Confirm::RaidCity { team, city, text: crate::view::raid_war::city_attack_text(g, city, team), standing: crate::view::casus_belli::declare_lines(g, h, team) })
}

/// A Pillage or a Bombard (`mission`) of `units` of human `h` from `plot` that the rules refuse
/// (docs/RAIDS.md, 13.14), as `declare_war` answers the raid war's question when the raid war
/// alone refuses it for one of the units ([`crate::view::raid_war::mission_asks_war`]). A refused
/// declaration is the refusal.
fn raid_mission_order(g: &Game, h: PlayerId, units: &[UnitId], mission: MissionType, plot: PlotIdx, declare_war: Option<bool>) -> Result<RaidOrder, CmdErr> {
    let Some((team, city)) = crate::view::raid_war::mission_asks_war(g, units, mission, plot) else { return Ok(RaidOrder::No) };
    raid_answer(g, h, team, declare_war, || match city {
        Some(c) => Confirm::RaidCity { team, city: c, text: crate::view::raid_war::bombard_text(g, c, team), standing: crate::view::casus_belli::declare_lines(g, h, team) },
        None => Confirm::RaidPillage { team, text: crate::view::raid_war::pillage_text(g, team), standing: crate::view::casus_belli::declare_lines(g, h, team) },
    })
}

/// The raid war's question on `team` for human `h`, as `declare_war` answers it (`ask`: the
/// question); a refused declaration of war is the refusal.
fn raid_answer(g: &Game, h: PlayerId, team: TeamId, declare_war: Option<bool>, ask: impl FnOnce() -> Confirm) -> Result<RaidOrder, CmdErr> {
    let us = g.players[h].team;
    if let Some(r) = g.team_declare_war_refusal(us, team) {
        return Err(cannot(crate::view::reasons::war_refusal_text(g, us, team, r)));
    }
    Ok(match declare_war {
        None => RaidOrder::Ask(ask()),
        Some(true) => RaidOrder::Declare(team),
        Some(false) => RaidOrder::Cancel,
    })
}

/// canHandleAction's mission plot for `units` of team `team`: with shift (`append`) the group's
/// last mission plot if visible, else where the selection stands.
fn mission_plot(g: &Game, team: TeamId, units: &[UnitId], append: bool) -> PlotIdx {
    let plot = selection::plot(g, units);
    if let (true, Some(grp)) = (append, selection::mirrors_group(g, units)) {
        if let Some(last) = g.group_last_mission_plot(grp) {
            if g.plot_is_visible(last, team) {
                return last;
            }
        }
    }
    plot
}

/// Applies a validated action for `h`.
pub fn apply(g: &mut Game, h: PlayerId, action: &Action) {
    match action {
        Action::Move { units, x, y, append, war } => {
            if let Some(t) = war {
                // DECLAREWARMOVE OnOk button 0: CvNetChangeWar -> declareWar(eRival, false, NO_WARPLAN).
                let team = g.players[h].team;
                g.team_declare_war(team, *t, false, None);
            }
            move_selection(g, h, units, *x, *y, *append);
        }
        Action::Mission { units, mission, data1, data2, flags, append, war } => {
            if let Some(t) = war {
                // The raid war's question answered yes (docs/RAIDS.md, 13.14): the war first, then
                // the order, if it can start now (validation checked that it would).
                let team = g.players[h].team;
                g.team_declare_war(team, *t, false, None);
                let units: Vec<UnitId> = units.iter().copied().filter(|&u| g.units.get(u).is_some_and(|x| x.owner == h)).collect();
                if !units.is_empty() && selection::can_start_mission(g, &units, *mission, *data1, *data2, mission_plot(g, team, &units, *append), false) {
                    mission_selection(g, h, &units, *mission, *data1, *data2, *flags, *append);
                }
            } else {
                mission_selection(g, h, units, *mission, *data1, *data2, *flags, *append);
            }
        }
        Action::DoCommand { units, command, data1, data2, alt } => {
            // One CvNetDoCommand per selected unit.
            for &u in units {
                if !g.units.get(u).is_some_and(|unit| unit.owner == h) {
                    continue;
                }
                if *alt {
                    // UNOFFICIAL_PATCH: the type is read before the loop.
                    let unit_type = g.units[u].unit_type;
                    for lu in g.players[h].units.clone() {
                        // (Military State: the rules promote a commissioned army's soldiers.)
                        if *command == CommandType::COMMAND_PROMOTION && g.units.contains(lu) && g.unit_promotion_is_automatic(lu) {
                            continue;
                        }
                        if g.units.get(lu).is_some_and(|unit| unit.unit_type == unit_type) {
                            g.unit_do_command(lu, *command, *data1, *data2);
                        }
                    }
                } else {
                    if *command == CommandType::COMMAND_PROMOTION && g.unit_promotion_is_automatic(u) {
                        continue;
                    }
                    g.unit_do_command(u, *command, *data1, *data2);
                }
            }
        }
        Action::JoinGroup { unit, head } => {
            // CvNetJoinGroup: joinGroup(pHeadUnit->getGroup()) or joinGroup(NULL).
            let grp = head.and_then(|hd| g.units.get(hd)).and_then(|hu| hu.group);
            g.unit_join_group(*unit, grp, true);
        }
        Action::AutoMission { unit } => {
            if let Some(grp) = g.units[*unit].group {
                g.group_auto_mission(grp);
            }
        }
        Action::PushOrder { city, order, data, save, pop, append } => {
            g.city_push_order(*city, *order, *data, -1, *save, *pop, *append, false);
        }
        Action::PopOrder { city, index } => g.city_pop_order(*city, *index, false, false),
        Action::OrderFirst { city, index } => {
            g.city_order_first(*city, *index);
        }
        // Validated just before (`validate`); a refusal in the rules would change nothing.
        Action::Army(c) => {
            let _ = apply_army(g, h, c);
        }
        Action::Engage { by, from, to, squad, war } => engage(g, h, by, *from, *to, *squad, *war),
        Action::DoTask { city, task, data1, data2, option, alt, shift, ctrl } => {
            g.city_do_task(*city, *task, *data1, *data2, *option, *alt, *shift, *ctrl);
        }
        Action::Research { tech, shift } => {
            // CvNetResearch, iDiscover == 0.
            match tech {
                None => g.player_clear_research_queue(h),
                Some(t) => {
                    let team = g.players[h].team;
                    if (g.team_is_has_tech(team, Some(*t)) || g.players[h].researching_tech[*t]) && !shift {
                        g.player_clear_research_queue(h);
                    }
                    g.player_push_research(h, *t, !shift);
                }
            }
        }
        Action::Revolution { civics } => g.player_revolution(h, civics, false),
        Action::PercentChange { commerce, change } => g.player_change_commerce_percent(h, *commerce, *change),
        Action::Convert { religion } => g.player_convert(h, *religion),
        Action::DeclareWar { team } => {
            let my = g.players[h].team;
            g.team_declare_war(my, *team, false, None);
        }
        Action::DeclareRaid { team } => {
            let my = g.players[h].team;
            g.team_declare_raid(my, *team, false);
        }
        Action::DemandCapitulation { team } => {
            if let Some(q) = g.team_leader_player(*team) {
                g.player_demand_capitulation(h, q);
            }
        }
        // gDLL->sendImplementDealMessage -> CvGame::implementDeal(eWho, eOtherWho, .., bForce
        // = false); a gift or a demand is recorded first (ffh-core `tribute`).
        Action::ImplementDeal { to, give, get } => g.implement_proposal(h, *to, give, get),
        Action::CancelDeal { deal } => g.deal_kill(*deal, true),
        Action::FormVassal { cities } => {
            g.player_form_vassal(h, cities);
        }
        Action::VassalMandate { vassals, mandate } => {
            for &v in vassals {
                let _ = g.player_set_vassal_mandate(h, v, *mandate);
            }
        }
        Action::VassalOffense { vassals, war, raid } => {
            for &v in vassals {
                if let Some(w) = *war {
                    let _ = g.player_set_vassal_war_offense(h, v, w);
                }
                if let Some(r) = *raid {
                    let _ = g.player_set_vassal_raid_offense(h, v, r);
                }
            }
        }
        Action::VassalWaypoint { vassals, waypoint } => {
            for &v in vassals {
                let _ = g.player_set_vassal_waypoint(h, v, *waypoint);
            }
        }
        Action::VassalTransferCity { vassal, city } => {
            let _ = g.player_transfer_city_to_vassal(h, *vassal, *city);
        }
        Action::Event { triggered, event } => g.player_apply_event(h, *event, *triggered, true),
        Action::Vote { vote, choice } => g.cast_vote(h, *vote, *choice),
        // CvNetChooseElection::Execute: setVoteChosen(iSelection, iVoteId). The popup's "none"
        // sends nothing in C++ and leaves the selection unused; deleting it here is the same.
        Action::Election { selection, option } => g.set_vote_chosen(*option, *selection),
        Action::SetOption { option, value } => g.players[h].options[*option] = *value,
        Action::AutoMoves => g.player_set_auto_moves(h, true),
        Action::EndTurn { close_elections, .. } => {
            for &selection in close_elections {
                g.set_vote_chosen(None, selection);
            }
            g.player_set_end_turn(h, true)
        }
        Action::AutoPlay { turns } => g.set_ai_auto_play(*turns),
        Action::SetArmageddon { value } => {
            // Set, not changed: no game option doubles or blocks a debug value.
            let v = value * g.global_counter_limit / 100;
            g.global_counter = v;
            g.max_global_counter = g.max_global_counter.max(v);
            g.update_global_counter_commerce();
        }
        Action::SetPlan { plan } => grand_plan::give(g, h, (**plan).clone()),
        Action::ChooseSpecialty { city, option } => { g.city_choose_specialty(*city, *option); }
        Action::CrusadeAnswer { crusade, pledge } => {
            g.crusade_answer(*crusade, h, *pledge);
        }
        Action::CrusadeLend { crusade, units } => {
            // (validated: the rules refuse nothing here)
            let _ = g.crusade_lend(*crusade, h, units);
        }
        Action::AgreeLoan { proposal, units } => {
            let named = (!units.is_empty()).then_some(units.as_slice());
            let _ = g.loan_agree_with(proposal, named);
        }
        Action::CastAt { unit, spell, target } => {
            // As CvNetDoCommand(COMMAND_CAST), at the target (validated just before).
            if g.units.contains(*unit) {
                g.tel_cast_reason(*unit, "command", 0);
                g.unit_cast_at(*unit, *spell, *target);
            }
        }
        Action::Place { spell, target } => {
            // (validated just before)
            g.player_place(h, *spell, *target);
        }
        Action::BreakIce { unit, plot } => {
            // (validated just before)
            let _ = g.unit_break_ice(*unit, *plot);
        }
        Action::DoomAct { unit, defile } => {
            // (validated just before)
            let _ = g.unit_doom_act(*unit, *defile);
        }
    }
    // This game's armies follow the groups the command changed (docs/ARMIES.md).
    g.player_army_sync(h);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let d = ffh_data::global();
        let cmds = vec![
            Command::Move { units: vec![UnitId(3), UnitId(9)], x: 4, y: 5, append: true, declare_war: Some(false), confirm_end_siege: false },
            Command::Move { units: vec![UnitId(3)], x: 4, y: 5, append: false, declare_war: None, confirm_end_siege: false },
            Command::Mission { units: vec![UnitId(1)], mission: MissionType::MISSION_BUILD, data1: 2, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false },
            Command::DoCommand { units: vec![UnitId(1)], command: CommandType::COMMAND_CAST, data1: 7, data2: -1, alt: true, confirmed: false },
            Command::JoinGroup { unit: UnitId(1), head: None },
            Command::AutoMission { unit: UnitId(2) },
            Command::PushOrder { city: CityId(1), order: OrderType::ORDER_TRAIN, data: 4, alt: false, shift: true, ctrl: false },
            Command::PopOrder { city: CityId(1), index: 0 },
            Command::OrderFirst { city: CityId(1), index: 2, order: OrderType::ORDER_CONSTRUCT, data: 7 },
            Command::DoTask { city: CityId(1), task: TaskType::TASK_HURRY, data1: 0, data2: -1, option: false, alt: false, shift: false, ctrl: false },
            Command::ArmyForm { units: vec![UnitId(3), UnitId(4)] },
            Command::ArmySplit { units: vec![UnitId(3)] },
            Command::ArmyJoin { units: vec![UnitId(3)], army: ArmyId(2) },
            Command::ArmyGarrison { units: vec![UnitId(5)] },
            Command::ArmyRename { army: ArmyId(1), name: "The Iron Host".into() },
            Command::ArmyDisband { army: ArmyId(1) },
            Command::ArmyUpgrade { army: ArmyId(1) },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::None },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::Patrol(SeaId(2)) },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::Escort(ffh_core::army::EscortTarget::Army(ArmyId(3))) },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::Escort(ffh_core::army::EscortTarget::Group(GroupId(7))) },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::Escort(ffh_core::army::EscortTarget::Caravan(RouteId(2), 1)) },
            Command::ArmyMuster { army: ArmyId(1), units: vec![UnitType::from_usize(3), UnitType::from_usize(3), UnitType::from_usize(5)] },
            Command::ArmyMusterRemove { army: ArmyId(1), index: 2 },
            Command::ArmyCommission { army: ArmyId(1) },
            Command::ArmyDecommission { army: ArmyId(1) },
            Command::RaiseOutpost { city: CityId(3) },
            Command::EstablishRoute { unit: UnitId(4), city: CityId(2), cargo: [None, None] },
            Command::EstablishRoute { unit: UnitId(4), city: CityId(2), cargo: [Some(BonusType::from_usize(3)), None] },
            Command::DissolveRoute { route: RouteId(1) },
            Command::RefitRoute { unit: UnitId(4), route: RouteId(1), cargo: [None, Some(BonusType::from_usize(2))] },
            Command::Engage { by: EngageBy::Army(ArmyId(1)), to: (4, 5), squad: None, declare_war: None },
            Command::Engage { by: EngageBy::Units(vec![UnitId(3), UnitId(4)]), to: (4, 5), squad: Some(SquadId(2)), declare_war: Some(true) },
            Command::Engage { by: EngageBy::From(3, 5), to: (4, 5), squad: None, declare_war: Some(false) },
            Command::SquadMove { unit: UnitId(3), squad: Some(SquadId(2)), cell: Some(4) },
            Command::SquadMove { unit: UnitId(3), squad: None, cell: None },
            Command::SquadAuto { squad: SquadId(2) },
            Command::SquadSort { squads: vec![SquadId(2), SquadId(5)] },
            Command::GovernRole { city: CityId(2), role: CityRoleType::from_usize(1) },
            Command::GovernPriorities { roles: vec![] },
            Command::GovernCity { city: CityId(2), governed: true },
            Command::GovernCity { city: CityId(2), governed: false },
            Command::GovernPriorities { roles: vec![CityRoleType::from_usize(0), CityRoleType::from_usize(3)] },
            Command::EmpireOrder { city: CityId(2), order: OrderType::ORDER_TRAIN, data: 5 },
            Command::EmpireOrder { city: CityId(2), order: OrderType::ORDER_CONSTRUCT, data: 9 },
            Command::EmpireOrderRemove { city: CityId(2), index: 1 },
            Command::CitySally { city: CityId(2), posture: ffh_core::raid::Sally::Always },
            Command::CitySally { city: CityId(0), posture: ffh_core::raid::Sally::Never },
            Command::GateCreature { city: CityId(3), unit: UnitType::from_usize(4) },
            Command::RazeCity { city: CityId(3) },
            Command::CityWaypoint { city: CityId(2), to: Some(WaypointTo::Army(ArmyId(3))) },
            Command::CityWaypoint { city: CityId(2), to: Some(WaypointTo::Plot(14, 9)) },
            Command::CityWaypoint { city: CityId(2), to: None },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::Raid(CityId(4)) },
            Command::ArmyStation { army: ArmyId(1), station: ffh_core::army::Station::Muster(CityId(4)) },
            Command::BindSummon { units: vec![UnitId(3)], spell: Some(SpellType(4)) },
            Command::BindSummon { units: vec![UnitId(3)], spell: None },
            Command::BreakIce { unit: UnitId(4), x: 5, y: 6 },
            Command::DoomAct { unit: UnitId(4), defile: true },
            Command::Research { tech: None, shift: false },
            Command::Research { tech: Some(TechType(3)), shift: true },
            Command::UpdateCivics { civics: vec![CivicType(1), CivicType(5)] },
            Command::PercentChange { commerce: CommerceType::COMMERCE_GOLD, change: -10 },
            Command::Convert { religion: Some(ReligionType(2)) },
            Command::DeclareWar { team: TeamId(2) },
            Command::DeclareRaid { team: TeamId(2) },
            Command::DemandCapitulation { team: TeamId(2) },
            Command::ProposeDeal {
                to: PlayerId(1),
                give: vec![TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false }],
                get: vec![
                    TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false },
                    TradeData { item_type: TradeableItem::TRADE_GOLD, data: 30, offering: false, hidden: false },
                ],
            },
            Command::CancelDeal { deal: DealId(4) },
            Command::FormVassal { cities: vec![CityId(2), CityId(5), CityId(7)] },
            Command::VassalMandate { vassal: Some(PlayerId(1)), mandate: 2 },
            Command::VassalMandate { vassal: None, mandate: 0 },
            Command::VassalOffense { vassal: Some(PlayerId(1)), war: Some(false), raid: Some(true) },
            Command::VassalWaypoint { vassal: None, kind: "assault".into(), target: Some(4) },
            Command::VassalTransferCity { vassal: PlayerId(1), city: CityId(5) },
            Command::Event { triggered: TriggeredId(4), event: EventType(10) },
            Command::Vote { vote: VoteId(1), choice: PlayerVote::PLAYER_VOTE_NEVER },
            Command::Vote { vote: VoteId(1), choice: PlayerVote(3) },
            Command::Election { selection: VoteId(2), option: Some(1) },
            Command::Election { selection: VoteId(2), option: None },
            Command::SetOption { option: PlayerOptionType::PLAYEROPTION_QUICK_MOVES, value: false },
            Command::AutoMoves,
            Command::EndTurn { force: true, declare_war: false },
            Command::AutoPlay { turns: 3 },
            Command::SetArmageddon { value: 75 },
            Command::SetPlan { orders: Orders::default() },
            Command::SetPlan {
                orders: Orders {
                    route: grand_plan::route_named("domination"),
                    step: grand_plan::step_named("spike"),
                    target: Some(TeamId(1)),
                    unit: Some(UnitType(4)),
                    goal: Some(2),
                    turns: Some(40),
                    garrison: vec![(CityId(3), 2), (CityId(8), 4)],
                },
            },
            Command::ChooseSpecialty { city: CityId(3), option: 1 },
            Command::CrusadeAnswer { crusade: 2, strength: Some(800) },
            Command::CrusadeAnswer { crusade: 2, strength: None },
            Command::CrusadeLend { crusade: 0, units: vec![UnitId(4), UnitId(7)] },
            Command::ProposeLoan {
                to: PlayerId(1),
                lend: false,
                target: TeamId(2),
                defend: true,
                strength: 600,
                duration: 10,
                give: vec![TradeData { item_type: TradeableItem::TRADE_GOLD, data: 40, offering: false, hidden: false }],
                get: vec![],
                units: vec![],
            },
        ];
        let cmds: Vec<Command> = cmds
            .into_iter()
            .chain([
                Command::CastAt { unit: UnitId(4), spell: SpellType(3), target: TargetRef::Plot(5, 6), confirmed: false },
                Command::CastAt { unit: UnitId(4), spell: SpellType(3), target: TargetRef::City(CityId(2)), confirmed: true },
                Command::CastAt { unit: UnitId(4), spell: SpellType(3), target: TargetRef::Unit(UnitId(9)), confirmed: false },
                Command::CastAt { unit: UnitId(4), spell: SpellType(3), target: TargetRef::Player(PlayerId(1)), confirmed: false },
                Command::CastAt { unit: UnitId(4), spell: SpellType(3), target: TargetRef::Choice(7), confirmed: false },
                Command::Place { spell: SpellType(3), target: TargetRef::Choice(7) },
            ])
            .collect();
        let mut seen: Vec<&str> = Vec::new();
        for c in &cmds {
            let j = c.to_json();
            assert_eq!(&Command::from_json(d, &j).unwrap(), c, "{j}");
            let j2 = Json::parse(&j.to_string()).unwrap();
            assert_eq!(Command::from_json(d, &j2).unwrap().to_json(), j);
            assert!(!c.describe(d).is_empty());
            if !seen.contains(&c.name()) {
                seen.push(c.name());
            }
        }
        // Every command name is covered.
        assert_eq!(seen, COMMAND_NAMES);
    }

    #[test]
    fn decoding_accepts_names_and_reports_fields() {
        let d = ffh_data::global();
        let j = Json::parse(r#"{"id":1,"c":"mission","units":[5],"mission":"MISSION_BUILD","data1":"BUILD_ROAD"}"#).unwrap();
        let Command::Mission { mission, data1, data2, .. } = Command::from_json(d, &j).unwrap() else { panic!() };
        assert_eq!(mission, MissionType::MISSION_BUILD);
        assert_eq!(data1, d.t::<BuildType>("BUILD_ROAD").idx() as i32);
        assert_eq!(data2, -1);
        let j = Json::parse(r#"{"c":"push_order","city":1,"order":"ORDER_TRAIN","data":"UNIT_WARRIOR"}"#).unwrap();
        let Command::PushOrder { data, .. } = Command::from_json(d, &j).unwrap() else { panic!() };
        assert_eq!(data, d.t::<UnitType>("UNIT_WARRIOR").idx() as i32);
        let j = Json::parse(r#"{"c":"vote","vote":1,"choice":"NO_PLAYER_VOTE"}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `choice`")));
        let j = Json::parse(r#"{"c":"move","units":[1],"x":"a","y":2}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `x`")));
        let j = Json::parse(r#"{"c":"fly"}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("unknown command")));
        let j = Json::parse(r#"{"c":"propose_deal"}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `to`")));
        let j = Json::parse(r#"{"c":"propose_deal","to":1,"give":[{"item":"TRADE_GOLD","data":5}]}"#).unwrap();
        let Command::ProposeDeal { give, get, .. } = Command::from_json(d, &j).unwrap() else { panic!() };
        assert_eq!((give[0].item_type, give[0].data, get.len()), (TradeableItem::TRADE_GOLD, 5, 0));
        let j = Json::parse(r#"{"c":"propose_deal","to":1,"give":[{"item":"TRADE_NOTHING"}]}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `give`")));
        let j = Json::parse(r#"{"c":"propose_deal","to":1,"get":{"item":0}}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `get`")));
        // A misspelt member is refused, not taken for its default (P4 review); the envelope's
        // `id` and `k` are allowed.
        let j = Json::parse(r#"{"c":"end_turn","forse":true}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `forse`: unknown field")));
        let j = Json::parse(r#"{"id":"x","k":"cmd","c":"end_turn","force":true}"#).unwrap();
        assert_eq!(Command::from_json(d, &j), Ok(Command::EndTurn { force: true, declare_war: false }));
        // A crusade answer names its strength, or null to refuse; leaving it out is an error.
        let j = Json::parse(r#"{"c":"crusade_answer","crusade":1}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `strength`")));
        let j = Json::parse(r#"{"c":"crusade_answer","crusade":1,"strength":null}"#).unwrap();
        assert_eq!(Command::from_json(d, &j), Ok(Command::CrusadeAnswer { crusade: 1, strength: None }));
        let j = Json::parse(r#"{"c":"propose_loan","to":1,"lend":true,"target":2,"mission":"siege","strength":5,"duration":3}"#).unwrap();
        assert!(matches!(Command::from_json(d, &j), Err(CmdErr::Invalid(s)) if s.contains("field `mission`")));
        let names: Vec<&str> = COMMAND_FIELDS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, COMMAND_NAMES);
    }
}
