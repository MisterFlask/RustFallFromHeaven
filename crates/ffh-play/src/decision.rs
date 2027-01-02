//! Decisions and pending items (design §2.3).
//!
//! * A [`Decision`] is a **blocking** question a rules call asks the human (the C++ popups whose
//!   "no answer" would lose information): free tech, keep/raze/gift a conquered city, keep or
//!   disband an acquired city, take control of a new
//!   civilization, offer, religion. It is answered inside the rules call through the session's
//!   `Answerer`.
//! * [`Pending`] lists what the human answers at a control point with a journaled command: the
//!   **deferred** popups (events, votes, elections, research, idle cities), plus promotions and
//!   ready groups. Everything but the deferred event ids is derived from `Game`.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::*;
use ffh_data::*;

use crate::json::Json;
use crate::names;
use ffh_core::controller::{CaptureVassalOffer, ConqueredCityChoice, ConqueredCityQuestion, KeepLosses};

/// What a blocking decision is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionKind {
    /// C++ BUTTONPOPUP_CHOOSETECH with `iDiscover > 0`: the options are techs.
    FreeTech,
    /// C++ BUTTONPOPUP_RAZECITY (a human's conquest): keep, then raze when `can_raze`, then
    /// give to `gift_to` (the liberation player) when it is offered.
    KeepCity { city: CityId, can_raze: bool, gift_to: Option<PlayerId> },
    /// C++ BUTTONPOPUP_DISBANDCITY (a city that came by culture, a spell or an event): option 0
    /// keeps it, 1 disbands it.
    DisbandCity { city: CityId },
    /// FfH's "take control" popup after the Mercurian Gate: option 0 plays
    /// `player` from now on, 1 keeps the human's civilization.
    TakeControl { player: PlayerId },
    /// A deal offered to the human (C++ diplomacy screen): option 0 accepts, 1 refuses.
    Offer { from: PlayerId },
    /// Not in C++ (docs/CRUSADE.md): the human's pick in a crusade's spoils draft; the options
    /// are the offered cities, then "stop" (take the rest of the budget as wealth).
    Draft { crusade: u32 },
    /// Not in C++: an allied loan offered to the human: option 0 accepts, 1 refuses.
    Loan { from: PlayerId },
    /// Not in C++ (the cards, docs/CARDS.md): the free promotion of a unit trained in a city with
    /// a Spire of the Archmagi; the options are promotions.
    FreePromotion { unit: UnitId },
    /// Not in C++ (the cards): the resource a just-built Agares's Well gives its city; the options
    /// are resources.
    FreeBonus { city: CityId },
    /// Two random results from the exploration's rolled tier.
    LairOutcome { unit: UnitId },
}

impl DecisionKind {
    /// The protocol name (`status.decision.kind`, journal `answer` lines).
    pub fn name(&self) -> &'static str {
        match self {
            DecisionKind::FreeTech => "free_tech",
            DecisionKind::KeepCity { .. } => "keep_city",
            DecisionKind::DisbandCity { .. } => "disband_city",
            DecisionKind::TakeControl { .. } => "take_control",
            DecisionKind::Offer { .. } => "offer",
            DecisionKind::Draft { .. } => "draft",
            DecisionKind::Loan { .. } => "loan",
            DecisionKind::FreePromotion { .. } => "free_promotion",
            DecisionKind::FreeBonus { .. } => "free_bonus",
            DecisionKind::LairOutcome { .. } => "lair_outcome",
        }
    }
}

/// One button of a decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionOption {
    /// Stable key: a type name (`TECH_X`), or `keep` / `raze` / `gift` / `disband` / `yes` / `no` / `accept` / `refuse`.
    pub key: String,
    pub label: String,
    /// What this choice brings, shown with the button (an event's effects, a tech's help, a cost).
    pub help: String,
    /// The rules behind the choice, shown only as the button's tooltip (screens keep rules
    /// reminders out of their text).
    pub tip: String,
    /// Why a disabled option is refused, shown first, in red (empty when it is not refused).
    pub reason: String,
    pub enabled: bool,
}

impl DecisionOption {
    fn new(key: impl Into<String>, label: impl Into<String>) -> DecisionOption {
        DecisionOption { key: key.into(), label: label.into(), help: String::new(), tip: String::new(), reason: String::new(), enabled: true }
    }
}

/// Where a decision happens, for the client to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DecisionContext {
    pub plot: Option<(i32, i32)>,
    pub city: Option<CityId>,
    pub unit: Option<UnitId>,
    pub other_player: Option<PlayerId>,
}

/// A blocking question (design §3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// Session-local id (answers name it; not stable across save/load).
    pub id: u32,
    pub player: PlayerId,
    pub kind: DecisionKind,
    pub title: String,
    pub text: String,
    pub options: Vec<DecisionOption>,
    /// The advisor's pick (index into `options`), if it has one.
    pub advisor: Option<usize>,
    pub context: DecisionContext,
    /// The keywords the decision names, whose reminder text the client shows as chips beside it
    /// (docs/PLAY_DESIGN.md, "Keywords and reminder text"; empty for most).
    pub keywords: Vec<KeywordType>,
}

impl Decision {
    /// Is `i` an enabled option?
    pub fn is_valid(&self, i: usize) -> bool {
        self.options.get(i).is_some_and(|o| o.enabled)
    }

    /// The option taken when the answer is "advisor" (or not a valid option): the advisor's pick,
    /// else the first enabled option.
    pub fn default_option(&self) -> usize {
        self.advisor.filter(|&i| self.is_valid(i)).or_else(|| self.options.iter().position(|o| o.enabled)).unwrap_or(0)
    }

    /// Resolves the `TXT_KEY_*` tokens of the title, the text and the options' labels and help
    /// (ffh-core keeps some names as text keys: city names, ...); the option keys stay as they
    /// are.
    pub fn resolve_keys(&mut self, d: &GameData) {
        let resolve = |s: &mut String| {
            if let std::borrow::Cow::Owned(t) = names::resolve_keys(d, s) {
                *s = t;
            }
        };
        resolve(&mut self.title);
        resolve(&mut self.text);
        for o in &mut self.options {
            resolve(&mut o.label);
            resolve(&mut o.help);
            resolve(&mut o.tip);
            resolve(&mut o.reason);
        }
    }

    pub fn to_json(&self) -> Json {
        let c = &self.context;
        crate::jobj! {
            "id" => self.id,
            "player" => self.player,
            "kind" => self.kind.name(),
            "title" => self.title.as_str(),
            "text" => self.text.as_str(),
            "options" => Json::Arr(self.options.iter().map(|o| crate::jobj! {
                "key" => o.key.as_str(), "label" => o.label.as_str(), "help" => o.help.as_str(), "tip" => o.tip.as_str(), "reason" => o.reason.as_str(), "enabled" => o.enabled,
            }).collect()),
            "advisor" => self.advisor,
            "reminders" => crate::view::keywords::reminders(ffh_data::global(), self.keywords.clone()),
            "context" => crate::jobj! {
                "plot" => c.plot.map(|(x, y)| crate::jarr![x, y]),
                "city" => c.city,
                "unit" => c.unit,
                "other_player" => c.other_player,
            },
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Decision builders: the options each blocking popup offers, and how an answer maps back.
// ---------------------------------------------------------------------------------------------

/// Free tech: the techs `canResearch(eTech, false)` accepts (`launchChooseTechPopup`).
pub fn free_tech_options(g: &Game, p: PlayerId) -> Vec<TechType> {
    g.d.techs.keys().filter(|&t| g.player_can_research(p, t)).collect()
}

pub fn free_tech(g: &Game, p: PlayerId, techs: &[TechType], advisor: Option<TechType>) -> Decision {
    let d = g.d;
    let options: Vec<DecisionOption> = techs
        .iter()
        .map(|&t| {
            let mut o = DecisionOption::new(names::name(d, t), names::display(d, t));
            o.help = free_tech_help(g, p, t);
            o
        })
        .collect();
    // The keywords the options' help marks (a sphere's Mana), their reminders beside it.
    let keywords = crate::view::keywords::expand(d, options.iter().flat_map(|o| crate::view::keywords::in_text(d, &o.help)));
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::FreeTech,
        title: "Free technology".into(),
        text: "Choose a technology to receive for free.".into(),
        options,
        advisor: advisor.and_then(|a| techs.iter().position(|&t| t == a)),
        context: DecisionContext::default(),
        keywords,
    }
}

/// What a free tech is worth (its cost and the turns it would take to research) and what it
/// brings (the research screens' help, [`crate::view::help::tech`]).
fn free_tech_help(g: &Game, p: PlayerId, t: TechType) -> String {
    let team = g.players[p].team;
    let cost = g.team_get_research_cost(team, t) - g.teams[team].research_progress[t];
    let worth = format!("[ICON_BULLET]Worth {cost}[ICON_RESEARCH] ({} turns of research)", g.player_get_research_turns_left(p, t, true));
    let help = crate::view::help::tech::tech_help(g, p, t);
    if help.is_empty() {
        worth
    } else {
        format!("{worth}[NEWLINE]{help}")
    }
}

fn city_context(g: &Game, c: CityId, other: Option<PlayerId>) -> DecisionContext {
    let city = &g.cities[c];
    DecisionContext { plot: Some((city.x, city.y)), city: Some(c), unit: None, other_player: other }
}

/// The title of the conqueror's question, for every option set.
pub const KEEP_CITY_TITLE: &str = "Captured city";

/// The conqueror's question (docs/VASSALS.md, sections 5.1 and 5.9; BUTTONPOPUP_RAZECITY,
/// `launchRazeCityPopup`), asked about city `c` as it stands, before the conquest's losses: keep
/// (option 0), raze (when offered), return the city to its liberation player (when offered),
/// form a new vassal of it (when shown: disabled with its reason when refused), and give it to each
/// vassal of `q.give_to`. Each option's effect is its `help`, shown under its label. The options
/// are those offered, in that order ([`keep_city_choice`] maps an answer back).
pub fn keep_city(g: &Game, p: PlayerId, c: CityId, q: &ConqueredCityQuestion, advisor: ConqueredCityChoice) -> Decision {
    let d = g.d;
    let city = &g.cities[c];
    let mut keep = DecisionOption::new("keep", "Keep");
    keep.help = keep_losses_text(g, &q.keep_losses);
    let mut options = vec![keep];
    if q.can_raze {
        let mut o = DecisionOption::new("raze", "Raze");
        o.help = "The city is destroyed.".into();
        options.push(o);
    }
    if let Some(to) = q.gift_to {
        let mut o = DecisionOption::new("gift", format!("Return it to {}", crate::view::player_name(g, to)));
        o.help = keep_losses_text(g, &q.keep_losses);
        o.tip = "The city goes back to the civilization with the most culture in it, a teammate, vassal or open-borders partner of yours.".into();
        options.push(o);
    }
    let civ = g.player_get_civilization_type(city.owner);
    let adjective = civ.map(|civ| d.text.name(&d.civilizations[civ].adjective_key).to_string()).unwrap_or_default();
    match q.form_vassal {
        CaptureVassalOffer::Hidden => {}
        CaptureVassalOffer::Offered | CaptureVassalOffer::Refused(_) => {
            let mut o = DecisionOption::new("form", format!("Form {} Dominion", crate::view::help::with_article(&adjective)));
            o.help = format!("{} Passes now to a new {adjective} Dominion of yours.", intact_text(g, &q.keep_losses));
            if let CaptureVassalOffer::Refused(r) = q.form_vassal {
                o.enabled = false;
                o.reason = r.text(d);
            }
            options.push(o);
        }
    }
    for &v in &q.give_to {
        let vciv = g.player_get_civilization_type(v).map(|x| d.civ_people(x).to_string()).unwrap_or_default();
        let mut o = DecisionOption::new(format!("give:{}", v.0), format!("Give to {} of the {vciv}", g.player_get_name(v)));
        o.help = format!("{} Passes to this Dominion now.", intact_text(g, &q.keep_losses));
        options.push(o);
    }
    let key = match advisor {
        ConqueredCityChoice::Keep => "keep".to_string(),
        ConqueredCityChoice::Raze => "raze".to_string(),
        ConqueredCityChoice::Gift => "gift".to_string(),
        ConqueredCityChoice::FormVassal => "form".to_string(),
        ConqueredCityChoice::GiveTo(v) => format!("give:{}", v.0),
    };
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::KeepCity { city: c, can_raze: q.can_raze, gift_to: q.gift_to },
        title: KEEP_CITY_TITLE.into(),
        text: format!("You have captured {} (size {}).{}", city.name, city.population, city_contents(g, c)),
        advisor: options.iter().position(|o| o.key == key && o.enabled),
        options,
        context: city_context(g, c, Some(city.owner)),
        keywords: Vec::new(),
    }
}

/// What Form and Give lose: `Nothing is lost.`, or the buildings no capture keeps
/// (`Lost in any capture: Palace.`).
fn intact_text(g: &Game, l: &KeepLosses) -> String {
    if l.never_capture.is_empty() {
        "Nothing is lost.".to_string()
    } else {
        let names: Vec<String> = l.never_capture.iter().map(|&b| names::display(g.d, b).into_owned()).collect();
        format!("Lost in any capture: {}.", names.join(", "))
    }
}

/// What Keep costs a conquered city, bare: `Lost: 1 population, Alchemy Lab. May be lost: Library
/// (kept 50%). Lost in any capture: Palace. Occupation: 4 turns.` (the parts that apply; `Nothing is lost.`).
pub fn keep_losses_text(g: &Game, l: &KeepLosses) -> String {
    let d = g.d;
    let mut parts: Vec<String> = Vec::new();
    let mut lost: Vec<String> = Vec::new();
    if l.population > 0 {
        lost.push(format!("{} population", l.population));
    }
    lost.extend(l.no_version.iter().map(|&b| names::display(d, b).into_owned()));
    if !lost.is_empty() {
        parts.push(format!("Lost: {}.", lost.join(", ")));
    }
    if !l.at_risk.is_empty() {
        let names: Vec<String> = l.at_risk.iter().map(|&(b, kept)| format!("{} (kept {kept}%)", names::display(d, b))).collect();
        parts.push(format!("May be lost: {}.", names.join(", ")));
    }
    if !l.never_capture.is_empty() {
        let names: Vec<String> = l.never_capture.iter().map(|&b| names::display(d, b).into_owned()).collect();
        parts.push(format!("Lost in any capture: {}.", names.join(", ")));
    }
    if l.occupation_turns > 0 {
        parts.push(format!("Occupation: {} turns.", l.occupation_turns));
    }
    if parts.is_empty() {
        "Nothing is lost.".to_string()
    } else {
        parts.join(" ")
    }
}

/// What a captured or joining city holds, for the keep/raze question: its buildings (wonders
/// first) and the religions it is the holy city of (`[NEWLINE]`-led; empty when it has none).
fn city_contents(g: &Game, c: CityId) -> String {
    let d = g.d;
    let city = &g.cities[c];
    let wonder = |b: BuildingType| d.buildings[b].building_class_type.is_some_and(|k| d.building_classes[k].max_global_instances > 0 || d.building_classes[k].max_player_instances > 0);
    let mut built: Vec<BuildingType> = d.buildings.keys().filter(|&b| city.num_real_building[b] > 0).collect();
    built.sort_by_key(|&b| !wonder(b));
    let mut out = String::new();
    if !built.is_empty() {
        let names: Vec<String> = built.iter().map(|&b| if wonder(b) { format!("[COLOR_HIGHLIGHT_TEXT]{}[COLOR_REVERT]", names::display(d, b)) } else { names::display(d, b).into_owned() }).collect();
        out.push_str(&format!("[NEWLINE]Buildings: {}.", names.join(", ")));
    }
    let holy: Vec<String> = d.religions.keys().filter(|&r| g.city_is_holy_city(c, r)).map(|r| names::display(d, r).into_owned()).collect();
    if !holy.is_empty() {
        out.push_str(&format!("[NEWLINE]The holy city of {}.", names::and_list(&holy)));
    }
    out
}

/// The popup button chosen in a [`keep_city`] decision.
pub fn keep_city_choice(d: &Decision, option: usize) -> ConqueredCityChoice {
    match d.options.get(option).map(|o| o.key.as_str()) {
        Some("raze") => ConqueredCityChoice::Raze,
        Some("gift") => ConqueredCityChoice::Gift,
        Some("form") => ConqueredCityChoice::FormVassal,
        Some(k) if k.starts_with("give:") => match k[5..].parse::<u8>() {
            Ok(v) => ConqueredCityChoice::GiveTo(PlayerId(v)),
            Err(_) => ConqueredCityChoice::Keep,
        },
        _ => ConqueredCityChoice::Keep,
    }
}

/// BUTTONPOPUP_DISBANDCITY (`launchDisbandCityPopup`): keep (button 0) or disband (button 1).
pub fn disband_city(g: &Game, p: PlayerId, c: CityId, advisor_disbands: bool) -> Decision {
    let city = &g.cities[c];
    let mut disband = DecisionOption::new("disband", "Disband");
    disband.tip = "The city is removed.".into();
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::DisbandCity { city: c },
        title: "Keep the city?".into(),
        text: format!("{} (size {}) has joined your civilization. Keep it or disband it?{}", city.name, city.population, city_contents(g, c)),
        options: vec![DecisionOption::new("keep", "Keep"), disband],
        advisor: Some(advisor_disbands as usize),
        context: city_context(g, c, city.previous_owner),
        keywords: Vec::new(),
    }
}

/// One civilization's line in the take-control popup: its cities, its army (the units that fight on
/// land, without the cities' guards), its technologies, and how it can win when Armageddon ends.
fn standing(g: &Game, p: PlayerId) -> String {
    let pl = &g.players[p];
    let army = pl.units.iter().filter(|&&u| {
        !g.units[u].death_delay && g.unit_can_fight(u) && !g.unit_is_city_guard(u) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
    });
    let techs = g.teams[pl.team].has_tech.raw.iter().filter(|&&t| t).count();
    let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut s = format!(
        "{}: {}, {}, {}.",
        names::resolve_keys(g.d, &g.player_get_civilization_description(p)),
        count(pl.cities.len(), "city", "cities"),
        count(army.count(), "land combat unit", "land combat units"),
        count(techs, "technology", "technologies"),
    );
    if !g.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
        s.push_str(if g.player_demonic_only(p) { " When Armageddon ends: Demonic victory only." } else { " When Armageddon ends: Mortal victory only." });
    }
    s
}

/// The take-control popup of the Mercurian Gate (TXT_KEY_POPUP_CONTROL_MERCURIANS), Hyborem's
/// Contract and a broken seal: yes (button 0) or no (button 1).
pub fn take_control(g: &Game, p: PlayerId, new: PlayerId, advisor_takes: bool) -> Decision {
    let name = crate::view::player_name(g, new);
    let mut yes = DecisionOption::new("yes", "Yes");
    yes.tip = format!("You play {name} from now on; the AI plays your current civilization.");
    // The popup's text by the civilization that appeared (CvEventManager.py).
    let civ = g.player_get_civilization_type(new).map(|c| g.d.type_name(c));
    let text = match civ {
        Some("CIVILIZATION_MERCURIANS") => names::text(g.d, "TXT_KEY_POPUP_CONTROL_MERCURIANS").to_string(),
        Some("CIVILIZATION_INFERNAL") => format!("You have completed Hyborem's Contract. You may play {} instead of your civilization.", g.player_nation(new)),
        _ => format!("You have broken the seal. You may play the {} instead of your civilization.", names::resolve_keys(g.d, &g.player_get_civilization_description(new))),
    };
    let war = g.at_war(g.players[p].team, g.players[new].team);
    let text = format!(
        "{text}\n\n{}\n\n{}{}\n\nIf you accept, the AI plays your civilization for the rest of the game.",
        standing(g, new),
        standing(g, p),
        if war { "\n\nThe two are at war." } else { "" },
    );
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::TakeControl { player: new },
        title: "Take control?".into(),
        text,
        options: vec![yes, DecisionOption::new("no", "No")],
        advisor: Some(if advisor_takes { 0 } else { 1 }),
        context: DecisionContext { other_player: Some(new), ..Default::default() },
        keywords: Vec::new(),
    }
}

/// A deal offered to the human.
pub fn offer(g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData], advisor_accepts: bool) -> Decision {
    let items = |v: &[TradeData]| if v.is_empty() { "nothing".to_string() } else { v.iter().map(|t| trade_item_text(g, t)).collect::<Vec<_>>().join(", ") };
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::Offer { from },
        title: format!("Offer from {}", crate::view::player_name(g, from)),
        text: format!("They give: {}. You give: {}.", items(they_give), items(we_give)),
        options: vec![DecisionOption::new("accept", "Accept"), DecisionOption::new("refuse", "Refuse")],
        advisor: Some(if advisor_accepts { 0 } else { 1 }),
        context: DecisionContext { other_player: Some(from), ..Default::default() },
        keywords: Vec::new(),
    }
}

/// A crusade's spoils draft (docs/CRUSADE.md): one option per offered city (key: the city id),
/// then `stop`. A city worth more than `budget` is paid for from the treasury (the overdraw).
pub fn draft(g: &Game, p: PlayerId, crusade: u32, budget: i32, offered: &[(CityId, i32)], advisor: Option<CityId>) -> Decision {
    let mut options: Vec<DecisionOption> = offered
        .iter()
        .map(|&(c, v)| {
            let over = (v - budget).max(0);
            let mut o = DecisionOption::new(format!("city_{}", c.0), format!("{} (worth {})", crate::view::city_name(g, c), v));
            if over > 0 {
                o.help = format!("costs {over} gold from the treasury");
                o.enabled = g.players[p].gold >= over;
            }
            o
        })
        .collect();
    options.push(DecisionOption::new("stop", "Take the rest as wealth"));
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::Draft { crusade },
        title: "Crusade spoils".into(),
        text: format!("Your share left: {budget} gold. Pick a city or take the rest as wealth."),
        advisor: Some(advisor.and_then(|a| offered.iter().position(|&(c, _)| c == a)).unwrap_or(offered.len())),
        options,
        context: DecisionContext::default(),
        keywords: Vec::new(),
    }
}

/// An allied loan offered to the human (docs/CRUSADE.md, "Allied loans").
pub fn loan(g: &Game, p: PlayerId, proposal: &ffh_core::crusade::loan::LoanProposal, advisor_accepts: bool) -> Decision {
    let t = &proposal.terms;
    let items = |v: &[TradeData]| if v.is_empty() { "nothing".to_string() } else { v.iter().map(|x| trade_item_text(g, x)).collect::<Vec<_>>().join(", ") };
    let lends = t.lender == p;
    let enemy = g.team_get_leader_id(t.target).map_or_else(|| format!("team {}", t.target.0), |l| crate::view::player_name(g, l));
    let mission = match t.mission {
        ffh_core::crusade::loan::LoanMission::Attack => format!("attack {enemy}"),
        ffh_core::crusade::loan::LoanMission::Defend => format!("defend the borrower against {enemy}"),
    };
    let (give, get) = if lends { (&proposal.lender_gives, &proposal.borrower_gives) } else { (&proposal.borrower_gives, &proposal.lender_gives) };
    let keywords = if lends { g.d.ty::<KeywordType>(crate::view::casus_belli::KEYWORD).into_iter().collect() } else { Vec::new() };
    let mut accept = DecisionOption::new("accept", "Accept");
    accept.tip = "Anything paid each turn runs as long as the loan.".into();
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::Loan { from: proposal.from },
        title: format!("Troops: {} proposes a loan", crate::view::player_name(g, proposal.from)),
        text: format!(
            "You {} troops worth {} for {} turns, to {mission}. You give: {}. You get: {}.{}",
            if lends { "lend" } else { "borrow" },
            crate::view::crusade::strength_text(g, p, t.strength),
            t.duration,
            items(give),
            items(get),
            if lends { format!(" Your advisor picks the units you send. {}", crate::view::casus_belli::lending_lines(g).join(" ")) } else { String::new() }
        ),
        options: vec![accept, DecisionOption::new("refuse", "Refuse")],
        advisor: Some(if advisor_accepts { 0 } else { 1 }),
        context: DecisionContext { other_player: Some(proposal.from), ..Default::default() },
        keywords,
    }
}

/// The cards' free promotion (the Spire of the Archmagi, docs/CARDS.md): one option per
/// promotion unit `u` may take.
pub fn free_promotion(g: &Game, p: PlayerId, u: UnitId, options: &[PromotionType], advisor: Option<PromotionType>) -> Decision {
    let d = g.d;
    let unit = &g.units[u];
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::FreePromotion { unit: u },
        title: "Free promotion".into(),
        text: format!("{} starts with one of these promotions, without experience.", g.unit_get_name(u)),
        options: options
            .iter()
            .map(|&pr| {
                let mut o = DecisionOption::new(names::name(d, pr), names::display(d, pr));
                o.help = crate::view::help::promotion::effects(d, pr);
                o
            })
            .collect(),
        advisor: advisor.and_then(|a| options.iter().position(|&x| x == a)),
        context: DecisionContext { plot: Some((unit.x, unit.y)), city: None, unit: Some(u), other_player: None },
        keywords: Vec::new(),
    }
}

/// The cards' free resource (Agares's Well, docs/CARDS.md): one option per resource city `c` may
/// gain.
pub fn free_bonus(g: &Game, p: PlayerId, c: CityId, b: BuildingType, options: &[BonusType], advisor: Option<BonusType>) -> Decision {
    let d = g.d;
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::FreeBonus { city: c },
        title: format!("{}: choose a resource", names::display(d, b)),
        text: format!("{} has one of the resource you choose while it has {}.", g.cities[c].name, names::display(d, b)),
        options: options
            .iter()
            .map(|&x| {
                let mut o = DecisionOption::new(names::name(d, x), names::display(d, x));
                o.help = crate::view::help::bonus::effects(d, x);
                o
            })
            .collect(),
        advisor: advisor.and_then(|a| options.iter().position(|&x| x == a)),
        context: city_context(g, c, None),
        keywords: Vec::new(),
    }
}

/// A blocking choice shared by ordinary, epic and event-triggered lair explorations.
pub fn lair_outcome(g: &Game, p: PlayerId, u: UnitId, tier: ffh_core::ffh::lairs::LairTier, options: &[ffh_core::ffh::lairs::LairOutcome], advisor: usize) -> Decision {
    use ffh_core::ffh::lairs::{lair_destroy_chance, lair_outcome_replaces_lair, LairOutcome, LairTier};
    let category = match tier {
        LairTier::BigBad => "Big bad",
        LairTier::Bad => "Bad",
        LairTier::Neutral => "Neutral",
        LairTier::Good => "Good",
        LairTier::BigGood => "Big good",
    };
    let unit = &g.units[u];
    // The Depths event explores a lair that was destroyed when the depths were found.
    let lair_here = g.lair_explore_kind(g.unit_plot(u)).is_some();
    Decision {
        id: 0,
        player: p,
        kind: DecisionKind::LairOutcome { unit: u },
        title: format!("Explore Lair: {category}"),
        text: "Choose one of two random results. Only the chosen result takes effect.".into(),
        options: options.iter().enumerate().map(|(i, outcome)| {
            let label = match *outcome {
                LairOutcome::Result(key) => crate::view::explore::lair_label(g, p, tier, key),
                LairOutcome::Monster { monster, henchman, promotion, count } => format!(
                    "Barbarian: {}; promotion: {}; henchmen: {} {}",
                    names::display(g.d, monster), names::display(g.d, promotion), count, names::display(g.d, henchman),
                ),
            };
            let mut o = DecisionOption::new(format!("result_{i}"), label);
            let chance = lair_destroy_chance(tier, outcome.key());
            o.help = if !lair_here {
                String::new()
            } else if lair_outcome_replaces_lair(tier, outcome.key()) {
                "Lair replaced by a cage.".into()
            } else {
                match chance {
                    0 => "Lair remains.".into(),
                    100 => "Lair destroyed.".into(),
                    _ => format!("Lair destroyed: {chance}% chance."),
                }
            };
            o
        }).collect(),
        advisor: Some(advisor).filter(|&i| i < options.len()),
        context: DecisionContext { plot: Some((unit.x, unit.y)), city: None, unit: Some(u), other_player: None },
        keywords: Vec::new(),
    }
}

/// A trade item as the diplomacy screen names it.
fn trade_item_text(g: &Game, t: &TradeData) -> String {
    let d = g.d;
    let data = t.data.max(0) as usize;
    match t.item_type {
        TradeableItem::TRADE_RESOURCES if data < d.bonuses.len() => names::display(d, BonusType::from_usize(data)).into_owned(),
        TradeableItem::TRADE_CITIES if g.cities.contains(CityId(data as u32)) => crate::view::city_name(g, CityId(data as u32)),
        TradeableItem::TRADE_GOLD => format!("{} gold", t.data),
        TradeableItem::TRADE_GOLD_PER_TURN => format!("{} gold per turn", t.data),
        TradeableItem::TRADE_PEACE_TREATY => "a peace treaty".into(),
        TradeableItem::TRADE_OPEN_BORDERS => "open borders".into(),
        TradeableItem::TRADE_DEFENSIVE_PACT => "a defensive pact".into(),
        TradeableItem::TRADE_PERMANENT_ALLIANCE => "a permanent alliance".into(),
        TradeableItem::TRADE_MAPS => "the world map".into(),
        TradeableItem::TRADE_VASSAL => "Tributary status".into(),
        TradeableItem::TRADE_SURRENDER => "capitulation (Tributary status)".into(),
        _ => {
            let name = TradeableItem::NAMES.get(t.item_type.0 as usize).copied().unwrap_or("TRADE_?");
            format!("{} {}", name.trim_start_matches("TRADE_").to_lowercase().replace('_', " "), t.data)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pending items (deferred popups and other things waiting for the human)
// ---------------------------------------------------------------------------------------------

/// A deferred event popup (C++ BUTTONPOPUP_EVENT).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingEvent {
    pub triggered: TriggeredId,
    pub trigger: EventTriggerType,
    pub text: String,
    /// The trigger's events in order (disabled ones are shown greyed, as the popup does).
    pub options: Vec<EventOption>,
    pub city: Option<CityId>,
    pub plot: Option<(i32, i32)>,
}

/// One button of an event popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventOption {
    pub event: EventType,
    /// `canDoEvent`.
    pub enabled: bool,
    /// Why it cannot be chosen (the check of `canDoEvent` that fails), as a sentence.
    pub why: Option<String>,
    /// What it does, from the `EventInfo` fields (the help text `CvGameTextMgr::setEventHelp`
    /// would show is not ported) and the trigger's callback.
    pub effects: Vec<String>,
    /// The trait it names in `effects` (gained, or kept when the player has it): the client shows
    /// the trait's help with the option.
    pub gains: Option<TraitType>,
}

/// A summary of an event's effects for player `p` (gold with inflation and tech cost, techs,
/// units, buildings, promotions, happiness and health, culture, attitude, population, ...).
pub fn event_effects(g: &Game, p: PlayerId, event: EventType, data: &EventTriggeredData) -> Vec<String> {
    let d = g.d;
    let e = &d.events[event];
    let mut out = Vec::new();
    let signed = |n: i32| format!("{n:+}");
    let (gold, gold_max) = (g.player_get_event_cost(p, event, data.other_player, false), g.player_get_event_cost(p, event, data.other_player, true));
    if gold != 0 || gold_max != 0 {
        out.push(if gold == gold_max { format!("{} gold", signed(gold)) } else { format!("{}..{} gold", signed(gold), signed(gold_max)) });
    }
    if e.tech_percent != 0 {
        let tech = g.player_get_best_event_tech(p, event, data.other_player).map_or_else(|| "a tech".to_string(), |t| names::display(d, t).into_owned());
        out.push(format!("{}% of {tech}", e.tech_percent));
    }
    // The unit and the building of a class are those of the civilization whose city gets them.
    let receiver = if e.other_player_city_effect && !e.city_effect { data.other_player } else { Some(p) };
    let civ = receiver.and_then(|q| g.player_get_civilization_type(q));
    if let (Some(class), n) = (e.unit_class, e.num_units) {
        if n != 0 {
            let name = civ.and_then(|c| d.civ_unit(c, class)).map_or_else(|| names::display(d, class), |unit| names::display(d, unit));
            out.push(format!("{n} x {name}"));
        }
    }
    if let Some(class) = e.building_class {
        if e.building_change != 0 {
            let name = civ.and_then(|c| d.civ_building(c, class)).map_or_else(|| names::display(d, class), |building| names::display(d, building));
            out.push(format!("{} {name}", if e.building_change > 0 { "build" } else { "lose" }));
        }
    }
    if let Some(promo) = e.unit_promotion {
        out.push(format!("promotion {}", names::display(d, promo)));
    }
    // The player's units of a class or a unit combat, those it has and those it gets later.
    for (class, promo) in e.unit_class_promotion.iter_enumerated() {
        if let Some(promo) = *promo {
            out.push(format!("promotion {} for every {}, present and future", names::display(d, promo), names::display(d, class)));
        }
    }
    for (combat, promo) in e.unit_combat_promotion.iter_enumerated() {
        if let Some(promo) = *promo {
            out.push(format!("promotion {} for all {}, present and future", names::display(d, promo), names::display(d, combat)));
        }
    }
    if e.unit_experience != 0 {
        out.push(format!("{} experience", signed(e.unit_experience)));
    }
    let lasting = |n: i32, what: &str| {
        if e.happy_turns > 0 {
            format!("{} {what} for {} turns", signed(n), e.happy_turns)
        } else {
            format!("{} {what}", signed(n))
        }
    };
    if e.happy != 0 {
        out.push(lasting(e.happy, "happiness"));
    }
    if e.health != 0 {
        out.push(lasting(e.health, "health"));
    }
    if e.hurry_anger != 0 {
        out.push(format!("{} hurry anger", signed(e.hurry_anger)));
    }
    for (n, what) in [
        (e.culture, "culture"),
        (e.food, "food"),
        (e.food_percent, "% food"),
        (e.population_change, "population"),
        (e.espionage_points, "espionage"),
        (e.free_unit_support, "unit support"),
        (e.global_counter, "Armageddon counter"),
    ] {
        if n != 0 {
            out.push(format!("{} {what}", signed(n)));
        }
    }
    if e.revolt_turns > 0 {
        out.push(format!("{} turns of revolt", e.revolt_turns));
    }
    if e.our_attitude_modifier != 0 || e.attitude_modifier != 0 {
        out.push(format!("attitude {}", signed(e.our_attitude_modifier + e.attitude_modifier)));
    }
    if e.golden_age {
        out.push("golden age".into());
    }
    if e.declare_war {
        out.push("war".into());
    }
    if e.disband_unit {
        out.push("the unit is lost".into());
    }
    if let Some(f) = e.feature.filter(|_| e.feature_change != 0) {
        out.push(format!("{} {}", if e.feature_change > 0 { "add" } else { "remove" }, names::display(d, f)));
    }
    if let Some(i) = e.improvement.filter(|_| e.improvement_change != 0) {
        out.push(format!("{} {}", if e.improvement_change > 0 { "add" } else { "remove" }, names::display(d, i)));
    }
    if let Some(b) = e.bonus.filter(|_| e.bonus_change != 0) {
        out.push(format!("{} {}", if e.bonus_change > 0 { "add" } else { "remove" }, names::display(d, b)));
    }
    if let Some(r) = e.route.filter(|_| e.route_change != 0) {
        out.push(format!("{} {}", if e.route_change > 0 { "add" } else { "remove" }, names::display(d, r)));
    }
    if let Some(b) = e.bonus_revealed {
        out.push(format!("reveal {}", names::display(d, b)));
    }
    if let Some(b) = e.bonus_gift {
        out.push(format!("gift of {}", names::display(d, b)));
    }
    if !e.python_help.is_empty() {
        let help = names::text(d, &e.python_help);
        if !help.is_empty() && help != e.python_help {
            out.push(help.to_string());
        }
    }
    out.extend(scripted_effects(g, p, &e.python_callback));
    out
}

/// What the event callback `callback` (FfH's Python, ported to `ffh::random_events_a`) does for `p`.
/// The callbacks of the events the rules still fire (docs/PORTING.md, "No random events"); nothing
/// for another one, never its name.
fn scripted_effects(g: &Game, p: PlayerId, callback: &str) -> Vec<String> {
    let d = g.d;
    let whisper = |n: i32| -> Vec<String> {
        // The city the callback takes.
        let Some(c) = g.cf_get_ashen_veil_city(n) else { return Vec::new() };
        let city = crate::view::city_name(g, c);
        vec![match g.player_get_civilization_type(g.cities[c].owner) {
            Some(civ) => format!("Take control of {city} ({})", names::display(d, civ)),
            None => format!("Take control of {city}"),
        }]
    };
    let one = |s: &str| vec![s.to_string()];
    match callback {
        "applyExploreLairDepths1" => one("50%: Big bad lair result; 50%: Big good lair result (choose one of two)"),
        "applyExploreLairDwarfVsLizardmen1" => {
            let (axemen, lizardmen) = dwarves_and_lizardmen(g);
            vec![format!("Gain 2 {axemen}; 3 barbarian {lizardmen} appear on an adjacent tile")]
        }
        "applyExploreLairDwarfVsLizardmen2" => {
            let (axemen, lizardmen) = dwarves_and_lizardmen(g);
            vec![format!("Gain 2 {lizardmen}; 3 barbarian {axemen} appear on an adjacent tile")]
        }
        "applyExploreLairPortal1" => one("The unit moves to a random empty land tile (an unowned one if any)"),
        "applyHyboremsWhisper1" => whisper(1),
        "applyHyboremsWhisper2" => whisper(2),
        "applyHyboremsWhisper3" => whisper(3),
        "doPickAlignment1" => one("Your alignment becomes Good"),
        "doPickAlignment2" => one("Your alignment becomes Neutral"),
        "doPickAlignment3" => one("Your alignment becomes Evil"),
        "doTraitInsane" => {
            // The civilization's own trait (none that cannot be chosen is lost) and those a card gave
            // (Legacy of Kings) stay too.
            let insane = d.t::<TraitType>("TRAIT_INSANE");
            let player = &g.players[p];
            let stays = |t: TraitType| player.card_traits.contains(&t) || (player.traits[t] && !d.traits[t].selectable);
            let others = d.traits.keys().filter(|&t| t != insane && stays(t));
            let kept: Vec<String> = std::iter::once(insane).chain(others).map(|t| names::display(d, t).into_owned()).collect();
            vec![format!("Lose your traits except {}; gain 3 random traits", names::and_list(&kept))]
        }
        _ => {
            let Some(gained) = scripted_trait(d, callback) else { return Vec::new() };
            let player = &g.players[p];
            // The trait the player holds now can be chosen too: the choice that changes nothing.
            let verb = if player.traits[gained] { "Keep" } else { "Gain" };
            let mut out = vec![format!("{verb} the {} trait", names::display(d, gained))];
            if !callback.starts_with("doTrait") {
                return out;
            }
            // The Adaptive swap (`do_trait`): the traits it replaces.
            let permanent = g.player_get_leader_type(p).and_then(|l| d.leader_heads[l].permanent_trait);
            let lost: Vec<String> = d
                .traits
                .keys()
                .filter(|&t| t != gained && player.traits[t] && d.traits[t].selectable && permanent != Some(t) && !player.card_traits.contains(&t))
                .map(|t| names::display(d, t).into_owned())
                .collect();
            if !lost.is_empty() {
                out.push(format!("Lose: {}", lost.join(", ")));
            }
            out
        }
    }
}

/// The one trait the event callback `callback` gives: an Adaptive choice's (`doTraitX`; Insane's are
/// random) or Letum Frigus's.
fn scripted_trait(d: &GameData, callback: &str) -> Option<TraitType> {
    match callback {
        "doTraitInsane" => None,
        "doLetumFrigus3" => d.ty::<TraitType>("TRAIT_AGGRESSIVE"),
        _ => d.ty::<TraitType>(&format!("TRAIT_{}", callback.strip_prefix("doTrait")?.to_uppercase())),
    }
}

/// The Axemen and the Lizardmen of the lair's event with their promotions: both sides' have the
/// weapons of the barbarians' techs (`explore_lair_dwarf_vs_lizardmen`).
fn dwarves_and_lizardmen(g: &Game) -> (String, String) {
    let d = g.d;
    let armed = |tech: &str, promotion: &str| {
        let known = g.player_is_has_tech(g.barbarian_player(), d.t::<TechType>(tech));
        known.then(|| names::display(d, d.t::<PromotionType>(promotion)).into_owned())
    };
    let dwarven = names::display(d, d.t::<PromotionType>("PROMOTION_DWARF"));
    let axemen = match armed("TECH_BRONZE_WORKING", "PROMOTION_BRONZE_WEAPONS") {
        Some(weapons) => format!("Axemen ({dwarven}, {weapons})"),
        None => format!("Axemen ({dwarven})"),
    };
    let lizardmen = match armed("TECH_HUNTING", "PROMOTION_POISONED_BLADE") {
        Some(blade) => format!("Lizardmen ({blade})"),
        None => "Lizardmen".to_string(),
    };
    (axemen, lizardmen)
}

/// What an event trigger's own callback does once the player answers, whichever option it takes
/// (`player_set_trigger_fired`). The Godslayer's is the only one the rules still fire; nothing for
/// another one.
fn trigger_effects(callback: &str) -> Vec<String> {
    match callback {
        "doGodslayer" => vec![
            "Gain the Godslayer; it appears on a random empty land tile (unowned, and on an island under 8 tiles, if possible)".to_string(),
            // A forced end turn drops the popup unanswered (`Action::EndTurn`).
            "If you end the turn without an answer, you do not get it".to_string(),
        ],
        _ => Vec::new(),
    }
}

/// A diplomatic vote waiting for the human (C++ BUTTONPOPUP_DIPLOVOTE).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingVote {
    pub vote: VoteId,
    pub source: VoteSourceType,
    pub resolution: VoteType,
    pub text: String,
    /// The popup's buttons (`launchDiploVotePopup`).
    pub choices: Vec<PlayerVote>,
    /// Already given its extra turn (`NO_PLAYER_VOTE_CHECKED`): abstains if unanswered this turn.
    pub last_turn: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingSpecialty { pub city: CityId, pub name: String, pub options: Vec<crate::view::perks::Perk> }
impl PendingSpecialty {
    fn to_json(&self) -> Json { crate::jobj! {
        "city" => self.city, "name" => self.name.as_str(),
        "options" => Json::Arr(self.options.iter().enumerate().map(|(i, perk)| {
            let mut j = perk.to_json();
            j.set("option", i);
            j
        }).collect()),
    } }
}
/// Everything the human answers or acts on at a control point (design §3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    pub specialties: Vec<PendingSpecialty>,
    pub events: Vec<PendingEvent>,
    pub votes: Vec<PendingVote>,
    /// The secretary general's elections waiting for the human (BUTTONPOPUP_CHOOSEELECTION).
    pub elections: Vec<PendingElection>,
    pub research_needed: bool,
    pub idle_cities: Vec<CityId>,
    pub promotions_ready: Vec<UnitId>,
    pub ready_groups: Vec<GroupId>,
    /// Groups the human cannot order that the AI moves (automated or FfH AI-controlled) waiting
    /// for orders ([`ai_groups_waiting`]). The session moves them before the human has control,
    /// so this is empty at a control point (kept for clients and the soak's invariants).
    pub ai_groups_idle: Vec<GroupId>,
    /// Not in C++ (docs/CRUSADE.md): crusade calls waiting for the human's answer
    /// (`crusade_answer`; unanswered at the deadline, a call counts as refused).
    pub crusade_calls: Vec<PendingCall>,
    /// Not in C++ (docs/CARDS.md, "World rituals"): the world spell whose cast is due before the
    /// turn may end, with the reason the end of the turn is refused ([`cast_due`]).
    pub cast_due: Option<CastDue>,
    /// Not in C++ (docs/RAIDS.md, 13.14): the raid wars that ending the turn now makes wars, as
    /// the end-turn question says them (`view::raid_war::over_cap_lines`).
    pub raid_cap: Vec<String>,
    /// Not in C++ (docs/VASSALS.md, section 7): the capitulations the human can demand now. An
    /// offer, not a question the turn waits for: [`Pending::popups`] does not count them.
    pub capitulations: Vec<crate::view::capitulation::Due>,
}

/// A pending world spell with a valid target: the turn does not end before it is cast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CastDue {
    pub spell: SpellType,
    /// `Before ending the turn: cast The Cull.` (`place Wellspring.` for a placed spell).
    pub reason: String,
    /// The end-turn button's line: `Cast The Cull first.` (`Place Wellspring first.`).
    pub label: String,
}

/// The world spell player `p` must cast (or place) before its turn ends (`Game::player_world_cast_due`).
pub fn cast_due(g: &Game, p: PlayerId) -> Option<CastDue> {
    let spell = g.player_world_cast_due(p)?;
    let name = crate::names::display(g.d, spell);
    let verb = if g.d.spells[spell].place_on_charge { "place" } else { "cast" };
    let verb_cap = if g.d.spells[spell].place_on_charge { "Place" } else { "Cast" };
    Some(CastDue { spell, reason: format!("Before ending the turn: {verb} {name}."), label: format!("{verb_cap} {name} first.") })
}

/// The commands that settle the world spell `spell` due before `p`'s turn ends
/// ([`cast_due`]), in the order to try them: its placement at each of its targets, or its cast by
/// each unit that can, at that unit's first target. The automatic players (the random bot, the
/// soak's AI-as-human) run the first one the session accepts, as a human runs one from the map.
pub fn cast_due_commands(g: &Game, p: PlayerId, spell: SpellType) -> Vec<crate::command::Command> {
    use crate::command::{Command, TargetRef};
    if g.d.spells[spell].place_on_charge {
        return g.player_place_targets(p, spell).into_iter().map(|t| Command::Place { spell, target: TargetRef::of(g, t) }).collect();
    }
    let mut cmds = Vec::new();
    for &u in &g.players[p].units {
        if g.units.contains(u) && g.unit_plot_opt(u).is_some() && g.unit_can_cast_untargeted(u, spell, false) {
            if let Some(&t) = g.unit_spell_targets(u, spell).first() {
                cmds.push(Command::CastAt { unit: u, spell, target: TargetRef::of(g, t), confirmed: true });
            }
        }
    }
    cmds
}

/// A crusade call waiting for the human's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingCall {
    pub crusade: u32,
    /// The council that called it (`None`: called otherwise).
    pub source: Option<VoteSourceType>,
    pub target: TeamId,
    /// Strength the human is expected to deliver by the deadline.
    pub obligation: i32,
    /// Strength the human can lend now.
    pub lendable: i32,
    /// Pledges are settled at the start of this turn.
    pub deadline: i32,
    /// Last turn of the crusade.
    pub end: i32,
}

/// The crusade calls waiting for `p`'s answer.
pub fn pending_crusade_calls(g: &Game, p: PlayerId) -> Vec<PendingCall> {
    let mut out = Vec::new();
    for c in &g.crusades {
        if c.dissolving {
            continue;
        }
        if let Some(call) = c.calls.iter().find(|x| x.player == p && x.answer.is_none() && !x.settled) {
            out.push(PendingCall {
                crusade: c.id.0,
                source: match c.kind {
                    ffh_core::crusade::CrusadeKind::Council(vs) => Some(vs),
                    _ => None,
                },
                target: c.target,
                obligation: call.obligation,
                lendable: g.crusade_military_strength(p),
                deadline: c.deadline_turn,
                end: c.end_turn,
            });
        }
    }
    out
}

impl Pending {
    /// Deferred popups still open (the end-turn gate's events, votes, elections and research).
    pub fn popups(&self) -> usize {
        self.specialties.len() + self.events.len() + self.votes.len() + self.elections.len() + self.research_needed as usize + self.crusade_calls.len()
    }

    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "specialties" => Json::Arr(self.specialties.iter().map(PendingSpecialty::to_json).collect()),
            "events" => Json::Arr(self.events.iter().map(|e| crate::jobj! {
                "triggered" => e.triggered,
                "trigger" => Json::idx(e.trigger),
                "text" => e.text.as_str(),
                "options" => Json::Arr(e.options.iter().map(|o| crate::jobj! {
                    "event" => Json::idx(o.event),
                    "enabled" => o.enabled,
                    "why" => o.why.as_deref(),
                    "effects" => Json::Arr(o.effects.iter().map(Json::from).collect()),
                    // Whose help the client shows, as a spell's target carries it.
                    "info" => o.gains.map(|t| crate::jarr!["TraitType", Json::idx(t)]),
                }).collect()),
                "city" => e.city,
                "plot" => e.plot.map(|(x, y)| crate::jarr![x, y]),
            }).collect()),
            "votes" => Json::Arr(self.votes.iter().map(|v| crate::jobj! {
                "vote" => v.vote,
                "source" => Json::idx(v.source),
                "resolution" => Json::idx(v.resolution),
                "text" => v.text.as_str(),
                "choices" => Json::Arr(v.choices.iter().map(|c| Json::Int(c.0 as i64)).collect()),
                "last_turn" => v.last_turn,
            }).collect()),
            "elections" => Json::Arr(self.elections.iter().map(|e| crate::jobj! {
                "selection" => e.selection,
                "source" => Json::idx(e.source),
                "options" => Json::Arr(e.options.iter().map(|o| crate::jobj! {
                    "vote" => Json::idx(o.vote),
                    "text" => o.text.as_str(),
                }).collect()),
            }).collect()),
            "research_needed" => self.research_needed,
            "idle_cities" => self.idle_cities.clone(),
            "promotions_ready" => self.promotions_ready.clone(),
            "ready_groups" => self.ready_groups.clone(),
            "ai_groups_idle" => self.ai_groups_idle.clone(),
            "capitulations" => Json::Arr(self.capitulations.iter().map(|c| crate::jobj! {
                "team" => c.team,
                "city" => c.city,
                "text" => c.text.as_str(),
                "lines" => Json::Arr(c.lines.iter().map(|l| Json::from(l.as_str())).collect()),
            }).collect()),
            "crusade_calls" => Json::Arr(self.crusade_calls.iter().map(|c| crate::jobj! {
                "crusade" => c.crusade,
                "source" => c.source.map(Json::idx),
                "target" => c.target,
                "obligation" => c.obligation,
                "lendable" => c.lendable,
                "deadline" => c.deadline,
                "end" => c.end,
            }).collect()),
            "cast_due" => self.cast_due.as_ref().map(|c| crate::jobj! { "spell" => Json::idx(c.spell), "reason" => c.reason.as_str(), "label" => c.label.as_str() }),
            "raid_cap" => Json::Arr(self.raid_cap.iter().map(|l| Json::from(l.as_str())).collect()),
        }
    }
}

/// Would `launchEventPopup` show the popup for triggered data `id` of `p`: the data exists and
/// at least one of the trigger's events can be done (else the popup is dropped unshown).
pub fn event_available(g: &Game, p: PlayerId, id: TriggeredId) -> bool {
    g.player_get_event_triggered(p, id).is_some_and(|data| g.d.event_triggers[data.trigger].events.iter().any(|&e| g.player_can_do_event(p, e, data)))
}

/// The event popup for triggered data `id` of `p` as `launchEventPopup` builds it, with each
/// option enabled as `canDoEvent` says now (`None` when the data is gone). An open popup stays
/// listed when no option can be done at the moment.
pub fn pending_event(g: &Game, p: PlayerId, id: TriggeredId) -> Option<PendingEvent> {
    let data = g.player_get_event_triggered(p, id)?;
    let trigger = &g.d.event_triggers[data.trigger];
    let options = trigger
        .events
        .iter()
        .map(|&event| {
            let why = g.player_event_refusal(p, event, data).map(|r| crate::view::reasons::event_refusal_text(g, p, r));
            let mut effects = event_effects(g, p, event, data);
            effects.extend(trigger_effects(&trigger.python_callback));
            let gains = scripted_trait(g.d, &g.d.events[event].python_callback);
            EventOption { event, enabled: why.is_none(), why, effects, gains }
        })
        .collect();
    let plot = (data.plot_x != ffh_core::defs::INVALID_PLOT_COORD && data.plot_y != ffh_core::defs::INVALID_PLOT_COORD).then_some((data.plot_x, data.plot_y));
    Some(PendingEvent { triggered: id, trigger: data.trigger, text: data.text.clone(), options, city: data.city, plot })
}

/// The buttons of the DIPLOVOTE popup for `p` (`CvDLLButtonPopup::launchDiploVotePopup`): in a
/// team vote, the alive eligible teams (only the first eligible master and `p`'s own team for a
/// vassal of an eligible team), plus ABSTAIN unless `p` is such a vassal (or no team was offered);
/// otherwise YES, NO, NEVER (if `canDefyResolution`) and ABSTAIN.
pub fn vote_choices(g: &Game, p: PlayerId, data: &VoteTriggeredData) -> Vec<PlayerVote> {
    let vote = data.vote_option.vote;
    let source = data.vote_source;
    let team = g.players[p].team;
    let mut vassal_of = None;
    let mut eligible = false;
    let mut out = Vec::new();
    if g.is_team_vote(vote) {
        for t in g.civ_team_ids() {
            if g.team_is_alive(t) && g.is_team_vote_eligible(t, source) && g.teams[team].vassal[t] {
                vassal_of = Some(t);
                break;
            }
        }
        for t in g.civ_team_ids() {
            if g.team_is_alive(t) && g.is_team_vote_eligible(t, source) && (vassal_of.is_none() || vassal_of == Some(t) || t == team) {
                out.push(PlayerVote::for_team(t));
                eligible = true;
            }
        }
    } else {
        out.push(PlayerVote::PLAYER_VOTE_YES);
        out.push(PlayerVote::PLAYER_VOTE_NO);
        if g.player_can_defy_resolution(p, source, &data.vote_option) {
            out.push(PlayerVote::PLAYER_VOTE_NEVER);
        }
        eligible = true;
    }
    if vassal_of.is_none() || !eligible {
        out.push(PlayerVote::PLAYER_VOTE_ABSTAIN);
    }
    out
}

/// The votes waiting for `p`: triggered votes of a source `p` votes in, not yet answered.
pub fn pending_votes(g: &Game, p: PlayerId) -> Vec<PendingVote> {
    let mut out = Vec::new();
    if !g.is_civ_player_slot(p) {
        return out;
    }
    for data in &g.votes_triggered {
        if !g.player_is_voting_member(p, data.vote_source) {
            continue;
        }
        let v = g.player_vote(p, data.id);
        if v != PlayerVote::NO_PLAYER_VOTE && v != PlayerVote::NO_PLAYER_VOTE_CHECKED {
            continue;
        }
        out.push(PendingVote {
            vote: data.id,
            source: data.vote_source,
            resolution: data.vote_option.vote,
            text: data.vote_option.text.clone(),
            choices: vote_choices(g, p, data),
            last_turn: v == PlayerVote::NO_PLAYER_VOTE_CHECKED,
        });
    }
    out
}

/// An election waiting for the human secretary general (C++ BUTTONPOPUP_CHOOSEELECTION,
/// `launchChooseElectionPopup`): one button per resolution of the selection, then "none".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingElection {
    pub selection: VoteId,
    pub source: VoteSourceType,
    /// The resolutions (`aVoteOptions`): the answer is an index, or none.
    pub options: Vec<ElectionOption>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElectionOption {
    pub vote: VoteType,
    /// The option's text as the popup shows it (`szText`: the resolution, the votes needed).
    pub text: String,
}

/// The elections waiting for the human `p`: the vote selections ffh-core keeps because a human
/// secretary general's controller deferred them (an AI secretary's selection is decided and
/// deleted at once, and an empty one is never kept), while `p` is a human (FfH can move the
/// human to another slot; the popup goes with the human).
pub fn pending_elections(g: &Game, p: PlayerId) -> Vec<PendingElection> {
    if !g.players[p].human {
        return Vec::new();
    }
    let d = g.d;
    g.vote_selections
        .iter()
        .map(|vs| PendingElection {
            selection: vs.id,
            source: vs.vote_source,
            options: vs
                .vote_options
                .iter()
                .map(|o| ElectionOption { vote: o.vote, text: if o.text.is_empty() { names::display(d, o.vote).into_owned() } else { o.text.clone() } })
                .collect(),
        })
        .collect()
}

/// The research popup is due: no current research and something can be researched.
pub fn research_needed(g: &Game, p: PlayerId) -> bool {
    g.game_state != GameStateType::GAMESTATE_OVER
        && g.player_get_current_research(p).is_none()
        && g.d.techs.keys().any(|t| g.player_can_research(p, t))
}

/// A group the AI would move (automated, or holding an FfH AI-controlled unit).
pub fn is_ai_group(g: &Game, grp: GroupId) -> bool {
    g.group_is_automated(grp) || g.group_is_ai_control(grp)
}

/// The AI-moved groups of `p` waiting for their next orders (ready, with moves left): the exe's
/// next frames would move them (`AI_unitUpdate` runs every frame of the human's turn), so the
/// session runs `update()` until there are none (`session::phase`).
pub fn ai_groups_waiting(g: &Game, p: PlayerId) -> Vec<GroupId> {
    g.players[p].groups.iter().copied().filter(|&grp| g.group_ready_to_move(grp, true) && is_ai_group(g, grp)).collect()
}

/// Group `grp` waits for the human's orders: C++ `readyToMove(bAny = true)` (what
/// `hasReadyUnit(true)` and the end-turn gate count), not an AI-moved group (C++ moves those in
/// `AI_unitUpdate`).
pub fn is_ready_group(g: &Game, grp: GroupId) -> bool {
    g.group_ready_to_move(grp, true) && !is_ai_group(g, grp)
}

/// Groups ready for orders ([`is_ready_group`]).
pub fn ready_groups(g: &Game, p: PlayerId) -> Vec<GroupId> {
    g.players[p].groups.iter().copied().filter(|&grp| is_ready_group(g, grp)).collect()
}

/// A group Civ4's group cycle selects: C++ `CvSelectionGroup::readyToSelect()` (`bAny = false`:
/// every unit can move, `canAllMove`), as `CvPlayer::cycleSelectionGroups`, `cyclePlotUnits(..,
/// bAuto)` and `CvMap::findSelectionGroup` test it, without the AI-moved groups. A stack in which one unit has moved all its moves is ready (`ready_groups`) but not
/// selectable; only `updateSelectionList`'s "does the selected group still wait" check uses
/// `readyToSelect(true)`.
pub fn is_selectable_group(g: &Game, grp: GroupId) -> bool {
    g.group_ready_to_select(grp, false) && !is_ai_group(g, grp)
}

/// [`Pending`] for `p`, with the open event popups in `events` (the session's launched ones).
pub fn pending(g: &Game, p: PlayerId, events: &[TriggeredId]) -> Pending {
    let pl = &g.players[p];
    Pending {
        specialties: pl.cities.iter().filter(|&&c| !g.cities[c].specialty_options.is_empty()).map(|&c| PendingSpecialty {
            city: c, name: crate::view::city_name(g, c),
            options: g.cities[c].specialty_options.iter().map(|&(s, class, mana)| crate::view::perks::describe(g, s, class, mana)).collect(),
        }).collect(),
        events: events.iter().filter_map(|&id| pending_event(g, p, id)).collect(),
        votes: pending_votes(g, p),
        elections: pending_elections(g, p),
        research_needed: research_needed(g, p),
        // An outpost builds nothing (docs/NAVAL.md, 9.2): never idle.
        idle_cities: pl.cities.iter().copied().filter(|&c| !g.city_is_production(c) && !g.cities[c].production_automated && !g.cities[c].outpost).collect(),
        promotions_ready: pl.units.iter().copied().filter(|&u| g.units[u].promotion_ready).collect(),
        ready_groups: ready_groups(g, p),
        ai_groups_idle: ai_groups_waiting(g, p),
        crusade_calls: pending_crusade_calls(g, p),
        cast_due: cast_due(g, p),
        raid_cap: crate::view::raid_war::over_cap_lines(g, p),
        capitulations: crate::view::capitulation::due(g, p),
    }
}

