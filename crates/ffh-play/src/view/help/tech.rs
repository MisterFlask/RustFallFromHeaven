//! What researching a tech brings the human: C++ `CvGameTextMgr::setTechHelp` with player
//! context (the civilization's units and buildings) and "Leads to". For prospective research
//! list what the player cannot do yet. Once known, retain the effects for the discovery
//! dialog and later reference. The screens add the name, cost and tips themselves.

use ffh_core::ffh::events::religion_tech_gift;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::unit::training::promotion_pick_combats;
use ffh_core::utils::{is_world_unit_class, is_world_wonder_class};
use ffh_data::*;

use super::{changes_help, color, finish, list_help, txt, Arg, COMMERCE_ICONS, NEWLINE, YIELD_ICONS};
use crate::names;

/// What tech `t` gives player `p`, as the help lists it: the player's own
/// units and buildings, and those of the civilizations whose cities it holds as a Tolerant leader
/// ("Can Train", "Can Construct"), the rituals of both ("Can Create"), none of them one it can
/// never have ([`Never`]), the
/// worker's builds ("Can ..."), the civics ("Enables"), the religions the first to discover it founds (which the help leaves unnamed
/// with "pick religion") and the mana spheres that count from it (`BonusInfo::tech_free`: "Mana
/// that counts"). The research screens draw them as icons.
pub struct Unlocks {
    pub units: Vec<UnitType>,
    pub buildings: Vec<BuildingType>,
    pub projects: Vec<ProjectType>,
    pub builds: Vec<BuildType>,
    pub civics: Vec<CivicType>,
    pub religions: Vec<ReligionType>,
    pub mana: Vec<BonusType>,
}

/// The mana spheres that count for the owner of their plot from tech `t` (`tech_free`; docs/PORTING.md,
/// "Mana needs no node"), by name.
pub fn mana_of(d: &GameData, t: TechType) -> Vec<BonusType> {
    let mut out: Vec<BonusType> = d.bonuses.keys().filter(|&b| d.bonuses[b].tech_free == Some(t)).collect();
    out.sort_by_key(|&b| names::display(d, b).into_owned());
    out
}

/// The resources tech `t` lets a team connect (`tech_city_trade`) that nothing else in its help
/// names: not those it reveals, nor those whose improvement it gives, nor the mana spheres.
fn connected_by(d: &GameData, t: TechType) -> Vec<BonusType> {
    if d.techs[t].disable {
        return Vec::new();
    }
    let built_with_it = |x: BonusType| {
        d.builds.keys().any(|bd| d.builds[bd].tech_prereq == Some(t) && d.builds[bd].improvement.is_some_and(|i| d.improvements[i].improvement_bonus[x].bonus_trade))
    };
    d.bonuses
        .keys()
        .filter(|&x| {
            let info = &d.bonuses[x];
            info.tech_city_trade == Some(t) && info.tech_free.is_none() && info.tech_reveal != Some(t) && !built_with_it(x)
        })
        .collect()
}

/// The player's unit of a class (C++ `getCivilizationUnits` of the active civ).
fn civ_unit(g: &Game, p: PlayerId, class: UnitClassType) -> Option<UnitType> {
    let d = g.d;
    match g.player_get_civilization_type(p) {
        Some(c) => d.civilizations[c].civilization_units(class, d.unit_classes[class].default_unit_index),
        None => d.unit_classes[class].default_unit_index,
    }
}

/// The player's building of a class (C++ `getCivilizationBuildings` of the active civ).
fn civ_building(g: &Game, p: PlayerId, class: BuildingClassType) -> Option<BuildingType> {
    let d = g.d;
    match g.player_get_civilization_type(p) {
        Some(c) => d.civilizations[c].civilization_buildings(class, &d.building_classes),
        None => d.building_classes[class].default_building_index,
    }
}

/// The civilizations other than `p`'s own whose units and buildings some city of `p` makes: the
/// founders of a Tolerant leader's captured cities (`city_civilization_type`).
fn foreign_civs(g: &Game, p: PlayerId) -> Vec<CivilizationType> {
    let own = g.player_get_civilization_type(p);
    let mut out: Vec<CivilizationType> = Vec::new();
    for &c in g.players[p].cities.iter().filter(|&&c| !g.cities[c].outpost) {
        let civ = g.city_civilization_type(c);
        if Some(civ) != own && !out.contains(&civ) {
            out.push(civ);
        }
    }
    out
}

/// What a player's cities can never make, whatever it researches, for as long as its leader and the
/// cities it holds stay what they are: the one test of the technology help and of the lists the server
/// sends the tech inspector ([`Unlocks`]). What it only lacks now (a technology, a resource, a
/// state religion it could adopt) is not barred.
pub struct Never<'a> {
    g: &'a Game,
    p: PlayerId,
    own: Option<CivilizationType>,
    /// The founders of a Tolerant leader's captured cities ([`foreign_civs`]).
    founders: Vec<CivilizationType>,
}

impl<'a> Never<'a> {
    pub fn new(g: &'a Game, p: PlayerId) -> Self {
        Never { g, p, own: g.player_get_civilization_type(p), founders: foreign_civs(g, p) }
    }

    /// `religion` as its state religion: removed by a game option, or barred to its leader.
    fn state_religion(&self, religion: Option<ReligionType>) -> bool {
        let (g, p) = (self.g, self.p);
        religion.is_some_and(|r| g.player_get_state_religion(p) != Some(r) && (g.is_religion_disabled(r) || g.player_religion_barred(p, r).is_some()))
    }

    /// Unit `u`, of a class its cities make: nothing gives it, a game option bars it (Duin), or its
    /// state religion is barred.
    pub fn unit(&self, u: UnitType) -> bool {
        let info = &self.g.d.units[u];
        info.unobtainable || self.g.unit_barring_option(u).is_some() || self.state_religion(info.state_religion)
    }

    /// Building `b`, of a class its cities make: its state religion is barred, its leader lacks the
    /// trait it needs (the Command Post's Organized) or has the one that bars it (a temple).
    pub fn building(&self, b: BuildingType) -> bool {
        let info = &self.g.d.buildings[b];
        self.state_religion(info.state_religion)
            || info.prereq_trait.is_some_and(|t| !self.g.players[self.p].traits[t])
            || self.g.building_barring_trait(self.p, b).is_some()
    }

    /// A content row of civilization `civ` alone (a civic, a spell): it is another's.
    fn civ_row(&self, civ: Option<CivilizationType>) -> bool {
        civ.is_some() && civ != self.own
    }

    /// `project`: another civilization's, but for one (not a world ritual) of the founder of a
    /// captured city (`city_project_civilization`), or barred to its own (Genesis to the Illians),
    /// or by a game option (the Elegy without the Armageddon counter).
    pub fn project(&self, project: ProjectType) -> bool {
        let info = &self.g.d.projects[project];
        if self.own.is_some() && self.g.project_barred_civilization(project) == self.own || self.g.project_barring_option(project).is_some() {
            return true;
        }
        self.civ_row(info.prereq_civilization) && (info.world_ritual || !info.prereq_civilization.is_some_and(|c| self.founders.contains(&c)))
    }
}

/// The projects some city of `p` may create as far as civilizations and game options go ([`Never::project`]).
pub fn civ_projects(g: &Game, p: PlayerId) -> Vec<ProjectType> {
    let never = Never::new(g, p);
    g.d.projects.keys().filter(|&pr| !never.project(pr)).collect()
}

/// [`Unlocks`] of tech `t` for player `p`.
pub fn unlocks(g: &Game, p: PlayerId, t: TechType) -> Unlocks {
    let d = g.d;
    let known = g.teams[g.players[p].team].has_tech[t];
    let never = Never::new(g, p);
    // Of each class the player's own, then the founders' (never their heroes and world wonders,
    // which stay their civilization's).
    let founders = &never.founders;
    let class_units = |class: UnitClassType| -> Vec<UnitType> {
        let mut out: Vec<UnitType> = civ_unit(g, p, class).into_iter().collect();
        for &civ in founders.iter().filter(|_| !is_world_unit_class(d, class)) {
            if let Some(u) = d.civ_unit(civ, class).filter(|&u| !out.contains(&u) && d.units[u].prereq_civ.map_or(true, |x| x == civ)) {
                out.push(u);
            }
        }
        out
    };
    let class_buildings = |class: BuildingClassType| -> Vec<BuildingType> {
        let mut out: Vec<BuildingType> = civ_building(g, p, class).into_iter().collect();
        for &civ in founders.iter().filter(|_| !is_world_wonder_class(d, class)) {
            if let Some(b) = d.civ_building(civ, class).filter(|&b| !out.contains(&b) && d.buildings[b].prereq_civ.map_or(true, |x| x == civ)) {
                out.push(b);
            }
        }
        out
    };
    let units = d
        .unit_classes
        .keys()
        .filter(|&class| !g.player_is_production_maxed_unit_class(p, class))
        .flat_map(class_units)
        .filter(|&u| {
            let ui = &d.units[u];
            (ui.prereq_and_tech == Some(t) || ui.prereq_and_techs.contains(&t)) && !never.unit(u) && (known || !g.player_can_train(p, u, false, false, false))
        })
        .collect();
    let buildings = d
        .building_classes
        .keys()
        .filter(|&class| !g.player_is_production_maxed_building_class(p, class, false))
        .flat_map(class_buildings)
        .filter(|&bl| {
            let bi = &d.buildings[bl];
            (bi.prereq_and_tech == Some(t) || bi.prereq_and_techs.contains(&Some(t))) && !never.building(bl) && (known || !g.player_can_construct(p, bl, false, true, false))
        })
        .collect();
    let projects = d
        .projects
        .keys()
        .filter(|&pr| {
            d.projects[pr].tech_prereq == Some(t) && !never.project(pr) && !g.player_is_production_maxed_project(p, pr) && (known || !g.player_can_create(p, pr, false, true))
        })
        .collect();
    // C++ `buildImprovementString`: a build without its own tech is allowed by its feature techs
    // (the chop of a forest).
    let builds = d
        .builds
        .keys()
        .filter(|&build| {
            let bi = &d.builds[build];
            match bi.tech_prereq {
                None => bi.feature_tech.iter().any(|&f| f == Some(t)),
                Some(x) => x == t,
            }
        })
        .collect();
    let civics = d.civics.keys().filter(|&x| d.civics[x].tech_prereq == Some(t) && !never.civ_row(d.civics[x].prereq_civilization)).collect();
    let religions = if known || g.count_known_tech_num_teams(t) == 0 {
        d.religions.keys().filter(|&r| (known || !g.religion_slot_taken[r]) && !g.is_religion_disabled(r) && d.religions[r].tech_prereq == Some(t)).collect()
    } else {
        Vec::new()
    };
    Unlocks { units, buildings, projects, builds, civics, religions, mana: mana_of(d, t) }
}

// ---------------------------------------------------------------------------------------------
// Great-person cards (docs/CARDS.md).

/// A card's suit for people: its great person's class, without "Great" ("Sage", "Bard").
pub fn suit_name(d: &GameData, suit: UnitClassType) -> String {
    let name = names::display(d, suit);
    name.strip_prefix("Great ").unwrap_or(&name).to_string()
}

/// The lines that say what card tech `t` is to the player: a Wonder (docs/CARDS.md, section 1;
/// the code's "True Wonder", a name the player is not shown), with where one comes from: it
/// starts the game in a stronghold (the keyword, whose reminder holds the stronghold's rules).
/// Plus its faith if any. Its band is not shown: that is the tier of the stronghold, named there.
fn card_lines(d: &GameData, t: TechType, b: &mut String, _known: Option<&dyn Fn(TechType) -> bool>) {
    let info = &d.techs[t];
    let Some(card) = &info.card else { return };
    if ffh_core::deck::is_true_wonder(d, t) {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]Wonder. Starts the game in a [KW=KEYWORD_STRONGHOLD]Stronghold[\\KW]; cannot be built.");
    }
    if let Some(r) = card.religion {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Gaining it spreads {} to three of your cities.", names::display(d, r)));
    }
}

/// The line of the mana spheres `mana` that count from a tech: "Mana that counts: Air Mana, ..."
/// (the Mana keyword marked); nothing for none.
fn mana_line(d: &GameData, mana: &[BonusType], b: &mut String) {
    if mana.is_empty() {
        return;
    }
    let names: Vec<String> = mana.iter().map(|&m| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, m))).collect();
    b.push_str(NEWLINE);
    b.push_str(&format!("[ICON_BULLET][KW=KEYWORD_MANA]Mana[\\KW] that counts: {}", names.join(", ")));
}

/// The start of the line of the units a tech allows as upgrades only.
const CAN_UPGRADE_TO: &str = "[ICON_BULLET]Can Upgrade to ";

/// `units` split into those that only an upgrade makes (with a minimum level: no city trains them,
/// `TrainRefusal::MinLevel`) and the others.
fn upgrades_and_trained(d: &GameData, units: &[UnitType]) -> (Vec<UnitType>, Vec<UnitType>) {
    units.iter().copied().partition(|&u| d.units[u].min_level > 0)
}

/// What card `t` unlocks, by the content that names it as its tech (units, buildings, builds,
/// civics, projects, processes, promotions, spells), whoever plays it. A Wonder's own building
/// (`deck::wonder_building`) is not one of them: it stands in the Wonder's city and is never
/// built.
fn card_unlocks(d: &GameData, t: TechType, b: &mut String) {
    let mut list = |what: &str, colour: &str, items: Vec<String>| {
        list_help(b, &format!("{NEWLINE}{what}"), &items.iter().map(|x| color(colour, x)).collect::<Vec<_>>());
    };
    let units: Vec<UnitType> = d.units.keys().filter(|&u| d.units[u].prereq_and_tech == Some(t) || d.units[u].prereq_and_techs.contains(&t)).collect();
    let (upgrades, trained) = upgrades_and_trained(d, &units);
    let unit_names = |units: Vec<UnitType>| -> Vec<String> { units.into_iter().map(|u| names::display(d, u).into_owned()).collect() };
    list(&txt(d, "TXT_KEY_TECH_CAN_TRAIN", &[]), "COLOR_UNIT_TEXT", unit_names(trained));
    list(CAN_UPGRADE_TO, "COLOR_UNIT_TEXT", unit_names(upgrades));
    list(
        &txt(d, "TXT_KEY_TECH_CAN_CONSTRUCT", &[]),
        "COLOR_BUILDING_TEXT",
        d.buildings
            .keys()
            .filter(|&x| d.buildings[x].prereq_and_tech == Some(t) || d.buildings[x].prereq_and_techs.contains(&Some(t)))
            .filter(|&x| ffh_core::deck::wonder_building(d, t) != Some(x))
            .map(|x| names::display(d, x).into_owned())
            .collect(),
    );
    for build in d.builds.keys().filter(|&x| d.builds[x].tech_prereq == Some(t)) {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_MISC_CAN_BUILD_IMPROVEMENT", &[Arg::S(&names::display(d, build))]));
    }
    mana_line(d, &mana_of(d, t), b);
    let mut list = |what: &str, items: Vec<String>| {
        list_help(b, &format!("{NEWLINE}{what}"), &items.iter().map(|x| color("COLOR_HIGHLIGHT_TEXT", x)).collect::<Vec<_>>());
    };
    list(&txt(d, "TXT_KEY_MISC_ENABLES", &[]), d.civics.keys().filter(|&x| d.civics[x].tech_prereq == Some(t)).map(|x| names::display(d, x).into_owned()).collect());
    list(&txt(d, "TXT_KEY_TECH_CAN_CREATE", &[]), d.projects.keys().filter(|&x| d.projects[x].tech_prereq == Some(t)).map(|x| names::display(d, x).into_owned()).collect());
    list(&txt(d, "TXT_KEY_MISC_CAN_BUILD", &[]), d.processes.keys().filter(|&x| d.processes[x].tech_prereq == Some(t)).map(|x| names::display(d, x).into_owned()).collect());
    list(&txt(d, "TXT_KEY_MISC_ENABLES", &[]), d.promotions.keys().filter(|&x| d.promotions[x].tech_prereq == Some(t)).map(|x| names::display(d, x).into_owned()).collect());
    list("[ICON_BULLET]Enables spell ", d.spells.keys().filter(|&x| d.spells[x].tech_prereq == Some(t)).map(|x| names::display(d, x).into_owned()).collect());
}

/// What a great person's card is and gives (docs/CARDS.md), whoever holds it: its suit, band,
/// needs, who draws it, its faith, what it unlocks and its own help. The data's `effects` of a
/// card tech (the unit panel's card, the cards the player knows); empty for another tech.
pub fn card_effects(d: &GameData, t: TechType) -> String {
    let info = &d.techs[t];
    if info.card.is_none() {
        return String::new();
    }
    let mut b = String::new();
    card_lines(d, t, &mut b, None);
    card_unlocks(d, t, &mut b);
    let help = names::text(d, &info.base.help);
    if !info.base.help.is_empty() && help != info.base.help && !help.trim().is_empty() {
        b.push_str(NEWLINE);
        b.push_str(help);
    }
    finish(b)
}

/// The help of tech `t` for player `p` (Civ4 markup, lines joined by `[NEWLINE]`; empty when the
/// tech brings nothing to list).
pub fn tech_help(g: &Game, p: PlayerId, t: TechType) -> String {
    tech_help_with(g, p, t, &unlocks(g, p, t))
}

/// [`tech_help`] with the tech's [`unlocks`] already worked out.
pub fn tech_help_with(g: &Game, p: PlayerId, t: TechType, un: &Unlocks) -> String {
    let d = g.d;
    let pl = &g.players[p];
    let team = pl.team;
    let info = &d.techs[t];
    let mut b = String::new();
    let known = g.teams[team].has_tech[t];
    // On a learned tech the label describes the first-discovery rule, not a reward due now.
    let show_first = known || g.count_known_tech_num_teams(t) == 0;
    // A great person's card (docs/CARDS.md): what it is, and which of its needs the team knows.
    card_lines(d, t, &mut b, Some(&|x| g.team_is_has_tech(team, Some(x))));

    // Not in FFH2: the unique features that multiply research on it from inside the team's borders.
    for &(imp, pct) in &d.tech_research_bonuses[t] {
        let held = if g.team_holds_improvement(team, imp) { " (held)" } else { "" };
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]{:+}% [ICON_RESEARCH] with {} inside your borders{}", pct, names::display(d, imp), held));
    }

    // Obsolete buildings (those some city of the player's has), resources, special buildings.
    for bl in d.buildings.keys().filter(|&bl| d.buildings[bl].obsolete_tech == Some(t)) {
        if pl.cities.iter().any(|&c| g.city_num_building(c, bl) > 0) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_TECH_OBSOLETES", &[Arg::S(&names::display(d, bl))]));
        }
    }
    for bonus in d.bonuses.keys().filter(|&x| d.bonuses[x].tech_obsolete == Some(t)) {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_TECH_OBSOLETES", &[Arg::S(&names::display(d, bonus))]));
    }
    for sb in d.special_buildings.keys().filter(|&x| d.special_buildings[x].obsolete_tech == Some(t)) {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_TECH_OBSOLETES_NO_LINK", &[Arg::S(&names::display(d, sb))]));
    }

    // C++ `buildMoveString`: the moves a route gains.
    let denom = d.defines.move_denominator;
    for r in d.routes.keys() {
        let change = d.routes[r].tech_movement_change[t];
        let cost = d.routes[r].movement_cost + g.teams[team].route_change[r] - if known { change } else { 0 };
        let diff = denom / cost.max(1) - denom / (cost + change).max(1);
        if diff != 0 {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_UNIT_MOVEMENT", &[Arg::N(-diff), Arg::S(&names::display(d, r))]));
        }
    }
    // The free unit and the free techs of the first to discover it.
    if let Some(u) = g.player_get_tech_free_unit(p, t).filter(|_| show_first) {
        b.push_str(NEWLINE);
        b.push_str(&txt(
            d,
            "TXT_KEY_TECH_FIRST_RECEIVES",
            &[Arg::S(&names::display(d, u))],
        ));
    }
    if info.feature_production_modifier != 0 {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_FEATURE_PRODUCTION_MODIFIER", &[Arg::N(info.feature_production_modifier)]));
    }
    if info.worker_speed_modifier != 0 {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_UNIT_WORKERS_FASTER", &[Arg::N(info.worker_speed_modifier)]));
    }
    if info.trade_routes != 0 {
        b.push_str(NEWLINE);
        b.push_str(&crate::view::trade::help_line(crate::view::trade::HelpKey::Routes, info.trade_routes));
    }
    if info.health != 0 {
        let icon = if info.health > 0 { "[ICON_HEALTHY]" } else { "[ICON_UNHEALTHY]" };
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_MISC_HEALTH_ALL_CITIES", &[Arg::N(info.health.abs()), Arg::S(icon)]));
    }
    if info.happiness != 0 {
        let icon = if info.happiness > 0 { "[ICON_HAPPY]" } else { "[ICON_UNHAPPY]" };
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_MISC_HAPPINESS_ALL_CITIES", &[Arg::N(info.happiness.abs()), Arg::S(icon)]));
    }
    if info.squad_places_change != 0 {
        let n = info.squad_places_change;
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]{:+} squad {}", n, if n.abs() == 1 { "place" } else { "places" }));
    }
    if info.sea_range_change != 0 {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]{:+} range at sea for your ships and units in boats", info.sea_range_change));
    }
    if info.first_free_techs > 0 && show_first {
        b.push_str(NEWLINE);
        b.push_str(&if info.first_free_techs == 1 {
            txt(d, "TXT_KEY_TECH_FIRST_FREE_TECH", &[])
        } else {
            txt(d, "TXT_KEY_TECH_FIRST_FREE_TECHS", &[Arg::N(info.first_free_techs)])
        });
    }

    // A prospective tech only lists rules the team would gain.
    let flags: [(bool, bool, &str); 9] = [
        (info.extra_water_see_from, g.team_is_extra_water_see_from(team), "TXT_KEY_UNIT_EXTRA_SIGHT"),
        (info.map_centering, g.teams[team].map_centering, "TXT_KEY_MISC_CENTERS_MAP"),
        (info.map_visible, false, "TXT_KEY_MISC_REVEALS_MAP"),
        (info.map_trading, g.team_is_map_trading(team), "TXT_KEY_MISC_ENABLES_MAP_TRADING"),
        (info.gold_trading, g.team_is_gold_trading(team), "TXT_KEY_MISC_ENABLES_GOLD_TRADING"),
        (info.open_borders_trading, g.team_is_open_borders_trading(team), "TXT_KEY_MISC_ENABLES_OPEN_BORDERS"),
        (info.defensive_pact_trading, g.team_is_defensive_pact_trading(team), "TXT_KEY_MISC_ENABLES_DEFENSIVE_PACTS"),
        // Only with permanent alliances on (C++).
        (
            info.permanent_alliance_trading && g.is_option(GameOptionType::GAMEOPTION_PERMANENT_ALLIANCES),
            g.team_is_permanent_alliance_trading(team),
            "TXT_KEY_MISC_ENABLES_PERM_ALLIANCES",
        ),
        (info.bridge_building, g.team_is_bridge_building(team), "TXT_KEY_MISC_ENABLES_BRIDGE_BUILDING"),
    ];
    for (gives, has, key) in flags {
        if gives && (known || !has) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, key, &[]));
        }
    }
    // Movement rules granted by research and cards.
    for (gives, line) in [
        (t == d.t("TECH_SAILING"), "Land units can cross water in small boats without a transport"),
        (info.peak_movement, "Your land units can enter peaks (3 moves); on a peak they get +50% defence and sight 3"),
        (info.strait_crossing, "Your land units can enter a one-plot strait (a water plot with land on two opposite sides) as if it were land"),
        (
            !info.forest_paths.is_empty(),
            "In your borders: your units move through forest and jungle as through open ground; units at war with you that start their turn there have 1 move less (never below 1)",
        ),
    ] {
        if gives {
            b.push_str(NEWLINE);
            b.push_str("[ICON_BULLET]");
            b.push_str(line);
        }
    }
    for (gives, has, key) in [
        (info.irrigation, g.team_is_irrigation(team), "TXT_KEY_MISC_SPREAD_IRRIGATION"),
        (info.ignore_irrigation, g.team_is_ignore_irrigation(team), "TXT_KEY_MISC_IRRIGATION_ANYWHERE"),
        (info.water_work, g.team_is_water_work(team), "TXT_KEY_MISC_WATER_WORK"),
        // C++ shows this one only when vassal states are *off* (`isOption(GAMEOPTION_NO_VASSAL_STATES)`,
        // a BtS slip); here it shows when they are on, which is when it is true.
        (
            info.vassal_state_trading && !g.is_option(GameOptionType::GAMEOPTION_NO_VASSAL_STATES),
            g.team_is_vassal_state_trading(team),
            "TXT_KEY_MISC_ENABLES_VASSAL_STATES",
        ),
    ] {
        if gives && (known || !has) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, key, &[]));
        }
    }

    // C++ `buildImprovementString`: the builds it allows.
    for &build in &un.builds {
        b.push_str(NEWLINE);
        b.push_str(&txt(d, "TXT_KEY_MISC_CAN_BUILD_IMPROVEMENT", &[Arg::S(&names::display(d, build))]));
    }
    for dom in d.domains.keys() {
        let n = info.domain_extra_moves[dom];
        if n != 0 {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_MISC_EXTRA_MOVES", &[Arg::N(n), Arg::S(&names::display(d, dom))]));
        }
    }
    for k in 0..CommerceType::NUM {
        if info.commerce_flexible[k] && (known || !g.team_is_commerce_flexible(team, CommerceType::from_usize(k))) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_MISC_ADJUST_COMMERCE_RATE", &[Arg::S(COMMERCE_ICONS[k])]));
        }
    }
    for terrain in d.terrains.keys() {
        if info.terrain_trade[terrain] && (known || !g.team_is_terrain_trade(team, terrain)) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_MISC_ENABLES_ON_TERRAIN", &[Arg::S("[ICON_TRADE]"), Arg::S(&names::display(d, terrain))]));
        }
    }
    if info.river_trade && (known || !g.team_is_river_trade(team)) {
        b.push_str(NEWLINE);
        let rivers = txt(d, "TXT_KEY_MISC_RIVERS", &[]);
        b.push_str(&txt(d, "TXT_KEY_MISC_ENABLES_ON_TERRAIN", &[Arg::S("[ICON_TRADE]"), Arg::S(&rivers)]));
    }
    for sb in d.special_buildings.keys() {
        let s = &d.special_buildings[sb];
        if s.tech_prereq == Some(t) {
            b.push_str(NEWLINE);
            b.push_str(&txt(d, "TXT_KEY_MISC_CAN_CONSTRUCT_BUILDING", &[Arg::S(&names::display(d, sb))]));
        }
        if s.tech_prereq_anyone == Some(t) {
            b.push_str(NEWLINE);
            b.push_str(&txt(
                d,
                "TXT_KEY_MISC_CAN_CONSTRUCT_BUILDING_ANYONE",
                &[Arg::S(&names::display(d, sb))],
            ));
        }
    }
    // C++ `buildYieldChangeString`: what it adds to an improvement.
    for imp in d.improvements.keys() {
        changes_help(&mut b, &names::display(d, imp), ": ", "", &d.improvements[imp].tech_yield_changes[t], &YIELD_ICONS, false, true);
    }

    // Lists: resources revealed, civics enabled.
    let start = |key: &str| format!("{NEWLINE}{}", txt(d, key, &[]));
    let reveals: Vec<String> = d.bonuses.keys().filter(|&x| d.bonuses[x].tech_reveal == Some(t)).map(|x| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, x))).collect();
    list_help(&mut b, &start("TXT_KEY_MISC_REVEALS"), &reveals);
    let connects = connected_by(d, t);
    if !connects.is_empty() {
        let list: Vec<String> = connects.iter().map(|&x| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, x))).collect();
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Can connect: {}", list.join(", ")));
    }
    // This game's (docs/PORTING.md, "Mana needs no node"): the mana spheres that count from it.
    mana_line(d, &un.mana, &mut b);
    // The spheres that wait for it beside their own technology (Fire and Death: `plot_land_mana`).
    let waiting: Vec<String> = d
        .bonuses
        .keys()
        .filter(|&x| d.bonuses[x].tech_city_trade == Some(t) && d.bonuses[x].tech_free.is_some_and(|own| own != t))
        .map(|x| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, x)))
        .collect();
    if !waiting.is_empty() {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]Required for {} to count", names::and_list(&waiting)));
    }
    let civics: Vec<String> = un.civics.iter().map(|&x| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, x))).collect();
    list_help(&mut b, &start("TXT_KEY_MISC_ENABLES"), &civics);

    // The units, buildings and projects it allows.
    let unit_names = |units: Vec<UnitType>| -> Vec<String> { units.into_iter().map(|x| color("COLOR_UNIT_TEXT", &names::display(d, x))).collect() };
    let (upgrades, trained) = upgrades_and_trained(d, &un.units);
    list_help(&mut b, &start("TXT_KEY_TECH_CAN_TRAIN"), &unit_names(trained));
    list_help(&mut b, &format!("{NEWLINE}{CAN_UPGRADE_TO}"), &unit_names(upgrades));
    let buildings: Vec<String> = un.buildings.iter().map(|&x| color("COLOR_BUILDING_TEXT", &names::display(d, x))).collect();
    list_help(&mut b, &start("TXT_KEY_TECH_CAN_CONSTRUCT"), &buildings);
    let projects: Vec<String> = un.projects.iter().map(|&x| color("COLOR_PROJECT_TEXT", &names::display(d, x))).collect();
    list_help(&mut b, &start("TXT_KEY_TECH_CAN_CREATE"), &projects);
    let processes: Vec<String> = d.processes.keys().filter(|&x| d.processes[x].tech_prereq == Some(t)).map(|x| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, x))).collect();
    list_help(&mut b, &start("TXT_KEY_MISC_CAN_BUILD"), &processes);
    // The religions the first to discover it founds.
    let founds: Vec<String> = un.religions.iter().map(|&r| color("COLOR_HIGHLIGHT_TEXT", &names::display(d, r))).collect();
    list_help(&mut b, &start("TXT_KEY_MISC_FIRST_DISCOVER_FOUNDS"), &founds);
    // Founded by another already: the disciple every later learner gets (`ev_tech_acquired`).
    if let Some((_, u)) = religion_tech_gift(d, t).filter(|&(r, _)| !known && g.is_religion_founded(r)) {
        b.push_str(NEWLINE);
        b.push_str(&format!("[ICON_BULLET]On learning: receive a free {} in one of your cities", color("COLOR_UNIT_TEXT", &names::display(d, u))));
    }
    // `ev_tech_acquired`: the Pact brings the Infernals once (never after the counter has).
    if d.ty::<TechType>("TECH_INFERNAL_PACT") == Some(t) && !known && show_first && !g.infernals_ever() {
        b.push_str(NEWLINE);
        b.push_str("[ICON_BULLET]First to learn it: Hyborem and the Infernals enter the game, with your technologies and at war with your enemies. You may choose to play as them");
    }
    let mut incorporates: Vec<String> = Vec::new();
    for c in d.corporations.keys() {
        if (!known && g.is_corporation_founded(c)) || d.corporations[c].tech_prereq != Some(t) || !show_first {
            continue;
        }
        incorporates.push(color("COLOR_HIGHLIGHT_TEXT", &names::display(d, c)));
    }
    list_help(&mut b, &start("TXT_KEY_MISC_FIRST_DISCOVER_INCORPORATES"), &incorporates);
    let mut enables: Vec<String> = Vec::new();
    // Only what some unit can choose: the careers replaced most of the old tree.
    for pr in d.promotions.keys().filter(|&x| d.promotions[x].tech_prereq == Some(t) && !promotion_pick_combats(d, x).is_empty()) {
        enables.push(color("COLOR_HIGHLIGHT_TEXT", &names::display(d, pr)));
    }
    list_help(&mut b, &start("TXT_KEY_MISC_ENABLES"), &enables);
    // ffh-play's: the spells it allows (FfH2's help leaves them out).
    let mut spells: Vec<String> = Vec::new();
    let never = Never::new(g, p);
    for s in d.spells.keys().filter(|&x| d.spells[x].tech_prereq == Some(t) && !never.civ_row(d.spells[x].civilization_prereq)) {
        spells.push(color("COLOR_HIGHLIGHT_TEXT", &names::display(d, s)));
    }
    list_help(&mut b, &format!("{NEWLINE}[ICON_BULLET]Enables spell "), &spells);

    // Include newly researchable successors on the discovery screen.
    let mut leads: Vec<String> = Vec::new();
    for o in d.techs.keys() {
        if g.teams[team].has_tech[o] || (!known && g.player_can_research(p, o)) || d.techs[o].disable {
            continue;
        }
        if d.techs[o].prereq_or_techs.contains(&t) || d.techs[o].prereq_and_techs.contains(&t) {
            leads.push(color("COLOR_TECH_TEXT", &names::display(d, o)));
        }
    }
    // (The text begins with its own line break.)
    list_help(&mut b, &txt(d, "TXT_KEY_MISC_LEADS_TO", &[]), &leads);

    // The XML help.
    let help = names::text(d, &info.base.help);
    if !info.base.help.is_empty() && help != info.base.help && !help.trim().is_empty() {
        b.push_str(NEWLINE);
        b.push_str(help);
    }

    if g.player_can_research(p, t) {
        // The units that can be used up to add research to it (the player's own).
        for u in d.units.keys() {
            let ui = &d.units[u];
            let own = ui.unit_class_type.and_then(|c| civ_unit(g, p, c)) == Some(u);
            if own && (ui.base_discover > 0 || ui.discover_multiplier > 0) && g.get_discovery_tech(u, p) == Some(t) {
                b.push_str(NEWLINE);
                b.push_str(&txt(d, "TXT_KEY_TECH_GREAT_PERSON_DISCOVER", &[Arg::S(&names::display(d, u))]));
            }
        }
    }
    // FfH: a tech of a state religion.
    if let Some(r) = info.prereq_religion.filter(|&r| g.player_get_state_religion(p) != Some(r)) {
        b.push_str(NEWLINE);
        b.push_str(&color("COLOR_NEGATIVE_TEXT", &txt(d, "TXT_KEY_TECH_PREREQ_RELIGION", &[Arg::S(&names::display(d, r))])));
    }
    finish(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::setup::GameSetup;

    /// A tech does not promise to found a religion a game option removed.
    #[test]
    fn a_removed_religion_is_not_promised() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7));
        g.game_init();
        let p = PlayerId(0);
        for (tech, religion, option) in [
            ("TECH_HONOR", "RELIGION_THE_EMPYREAN", GameOptionType::GAMEOPTION_NO_RELIGION_5),
            ("TECH_DECEPTION", "RELIGION_COUNCIL_OF_ESUS", GameOptionType::GAMEOPTION_NO_RELIGION_6),
        ] {
            let t = d.t::<TechType>(tech);
            assert_eq!(unlocks(&g, p, t).religions, [d.t::<ReligionType>(religion)], "{tech}");
            g.setup.options[option] = true;
            assert!(unlocks(&g, p, t).religions.is_empty(), "{tech}");
        }
    }

    /// A game of the Elohim (Tolerant) and the Calabim, player 0 with a city of its own.
    fn elohim() -> (Game, CityId) {
        let d = ffh_data::global();
        let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
        for (slot, name) in ["CIVILIZATION_ELOHIM", "CIVILIZATION_CALABIM"].into_iter().enumerate() {
            let civ = d.t::<CivilizationType>(name);
            setup.players[slot].civ = Some(civ);
            setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
        }
        let mut g = Game::new(d, setup);
        g.game_init();
        let q = g.unit_plot(g.players[PlayerId(0)].units[0]);
        let (x, y) = g.map.xy(q);
        let c = g.player_init_city(PlayerId(0), x, y, true, true);
        (g, c)
    }

    /// A tech lists what a Tolerant leader's captured city can make with it, and the building of
    /// its founder that it makes obsolete; never the founder's hero.
    #[test]
    fn a_tolerant_leaders_captured_city_adds_its_founders_unlocks() {
        let (mut g, c) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let (law, manor) = (d.t::<TechType>("TECH_CODE_OF_LAWS"), d.t::<BuildingType>("BUILDING_GOVERNORS_MANOR"));
        let (vampire, losha) = (d.t::<UnitType>("UNIT_VAMPIRE"), d.t::<UnitType>("UNIT_LOSHA"));
        let tech_of = |u: UnitType| d.units[u].prereq_and_tech.expect("a tech");
        g.players[p].assimilation = true;
        assert!(!unlocks(&g, p, law).buildings.contains(&manor));
        assert!(!unlocks(&g, p, tech_of(vampire)).units.contains(&vampire));
        let courthouse = unlocks(&g, p, law).buildings;
        g.cities[c].civ = Some(d.t::<CivilizationType>("CIVILIZATION_CALABIM"));
        let after = unlocks(&g, p, law).buildings;
        assert!(after.contains(&manor) && courthouse.iter().all(|b| after.contains(b)), "{after:?}");
        assert!(unlocks(&g, p, tech_of(vampire)).units.contains(&vampire));
        assert!(!unlocks(&g, p, tech_of(losha)).units.contains(&losha), "a hero stays its civilization's");
        assert!(tech_help(&g, p, law).contains(&*names::display(d, manor)));
        g.cities[c].outpost = true;
        assert!(!unlocks(&g, p, law).buildings.contains(&manor), "an outpost builds nothing");
    }

    /// A Tolerant leader's captured city also creates its founder's rituals, never its world
    /// ritual (the entity audit, F1590).
    #[test]
    fn a_tolerant_leaders_captured_city_adds_its_founders_rituals() {
        let (mut g, c) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let illians = d.t::<CivilizationType>("CIVILIZATION_ILLIANS");
        let (hand, philosophy) = (d.t::<ProjectType>("PROJECT_THE_WHITE_HAND"), d.t::<TechType>("TECH_PHILOSOPHY"));
        let listed = |g: &Game| tech_help(g, p, philosophy).contains(&*names::display(d, hand));
        g.players[p].assimilation = true;
        assert!(!listed(&g));
        g.cities[c].civ = Some(illians);
        assert!(listed(&g), "{}", tech_help(&g, p, philosophy));
        let world = d.projects.keys().find(|&r| d.projects[r].world_ritual && d.projects[r].prereq_civilization == Some(illians)).expect("the Illian world ritual");
        assert!(!civ_projects(&g, p).contains(&world), "a world ritual is its owner's");
        g.cities[c].outpost = true;
        assert!(!listed(&g), "an outpost creates nothing");
    }

    /// Commune with Nature promises Genesis to all but the Illians, whom the rules bar from it (the
    /// entity audit, F1585).
    #[test]
    fn a_barred_ritual_is_not_promised() {
        let (mut g, c) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let (genesis, commune) = (d.t::<ProjectType>("PROJECT_GENESIS"), d.t::<TechType>("TECH_COMMUNE_WITH_NATURE"));
        let listed = |g: &Game| tech_help(g, p, commune).contains(&*names::display(d, genesis));
        assert!(listed(&g), "{}", tech_help(&g, p, commune));
        let illians = d.t::<CivilizationType>("CIVILIZATION_ILLIANS");
        g.setup.players[0].civ = Some(illians);
        assert_eq!(g.project_barred_civilization(genesis), Some(illians));
        assert!(g.py_cannot_create(c, genesis, false, true));
        assert!(!listed(&g), "{}", tech_help(&g, p, commune));
        // The inspector's chips are the same list, before the tech and after it (F1855).
        for known in [false, true] {
            let team = g.players[p].team;
            g.teams[team].has_tech[commune] = known;
            g.setup.players[0].civ = Some(illians);
            assert!(!unlocks(&g, p, commune).projects.contains(&genesis), "known: {known}");
            g.setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
            assert!(unlocks(&g, p, commune).projects.contains(&genesis), "known: {known}");
        }
    }

    /// The Hallowing is not promised in a game without the Armageddon counter, nor Duin in one
    /// without Duin: the options bar them.
    #[test]
    fn what_a_game_option_bars_is_not_promised() {
        let (mut g, _) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let (hallowing, wise) = (d.t::<ProjectType>("PROJECT_HALLOWING_OF_THE_ELOHIM"), d.t::<TechType>("TECH_WAY_OF_THE_WISE"));
        let duin = d.t::<UnitType>("UNIT_DUIN");
        for off in [false, true] {
            g.setup.options[GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER] = off;
            assert_eq!(unlocks(&g, p, wise).projects.contains(&hallowing), !off, "counter off: {off}");
            g.setup.options[d.t::<GameOptionType>("GAMEOPTION_NO_DUIN")] = off;
            assert_eq!(unlocks(&g, p, d.units[duin].prereq_and_tech.unwrap()).units.contains(&duin), !off, "no Duin: {off}");
        }
    }

    /// The Command Post is Organized leaders' alone, whatever Military Strategy allows (the entity
    /// audit, F1854).
    #[test]
    fn a_building_of_a_trait_is_promised_to_its_leaders_alone() {
        let (mut g, _) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let (post, organized, t) = (d.t::<BuildingType>("BUILDING_COMMAND_POST"), d.t::<TraitType>("TRAIT_ORGANIZED"), d.t::<TechType>("TECH_MILITARY_STRATEGY"));
        assert_eq!(d.buildings[post].prereq_trait, Some(organized));
        let team = g.players[p].team;
        for (known, has) in [(false, false), (false, true), (true, false), (true, true)] {
            g.teams[team].has_tech[t] = known;
            g.players[p].traits[organized] = has;
            assert_eq!(unlocks(&g, p, t).buildings.contains(&post), has, "known: {known}");
            assert_eq!(tech_help(&g, p, t).contains(&*names::display(d, post)), has, "known: {known}");
        }
    }

    /// No tech promises what needs a state religion its player can never adopt: an agnostic
    /// leader's, one the leader's weight bars, one a game option removed (the entity audit, F1859).
    #[test]
    fn a_religion_the_leader_can_never_adopt_promises_nothing() {
        let (mut g, _) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let (priesthood, law) = (d.t::<TechType>("TECH_PRIESTHOOD"), d.t::<TechType>("TECH_RELIGIOUS_LAW"));
        let faiths = |g: &Game| -> Vec<ReligionType> { unlocks(g, p, priesthood).units.iter().filter_map(|&u| d.units[u].state_religion).collect() };
        let (veil, order) = (d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"), d.t::<ReligionType>("RELIGION_THE_ORDER"));
        let basilica = d.t::<BuildingType>("BUILDING_BASILICA");
        assert!(faiths(&g).contains(&veil) && faiths(&g).contains(&order), "{:?}", faiths(&g));
        assert!(unlocks(&g, p, law).buildings.contains(&basilica));

        g.setup.options[GameOptionType::GAMEOPTION_NO_RELIGION_5] = true;
        let empyrean = d.t::<ReligionType>("RELIGION_THE_EMPYREAN");
        assert!(g.is_religion_disabled(empyrean) && !faiths(&g).contains(&empyrean));

        let own = g.players[p].personality_type;
        g.players[p].personality_type = Some(d.t::<LeaderHeadType>("LEADER_HYBOREM"));
        assert_eq!(faiths(&g), [veil], "every other religion is barred to Hyborem");
        g.players[p].personality_type = own;

        g.players[p].agnostic = true;
        assert!(faiths(&g).is_empty(), "{:?}", faiths(&g));
        assert!(!unlocks(&g, p, law).buildings.contains(&basilica));
        // The trait by name bars the temples as well, which need no state religion.
        let (forests, temple, agnostic) = (d.t::<TechType>("TECH_WAY_OF_THE_FORESTS"), d.t::<BuildingType>("BUILDING_TEMPLE_OF_LEAVES"), d.t::<TraitType>("TRAIT_AGNOSTIC"));
        assert!(unlocks(&g, p, forests).buildings.contains(&temple));
        g.players[p].traits[agnostic] = true;
        assert!(!unlocks(&g, p, forests).buildings.contains(&temple));
    }

    /// Infernal Pact says that its first learner brings the Infernals, until they have come (the
    /// entity audit, F1589).
    #[test]
    fn infernal_pact_says_it_brings_the_infernals() {
        let (mut g, _) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let line = |g: &Game, t: &str| tech_help(g, p, d.t::<TechType>(t)).contains("Hyborem and the Infernals enter the game");
        assert!(line(&g, "TECH_INFERNAL_PACT") && !line(&g, "TECH_PHILOSOPHY"));
        g.infernals_new_player(None, false);
        assert!(!line(&g, "TECH_INFERNAL_PACT"), "they came already");
    }

    /// Knowledge of the Ether says that Fire and Death mana wait for it (the entity audit, F1588).
    #[test]
    fn a_tech_names_the_mana_that_waits_for_it() {
        let (g, _) = elohim();
        let d = g.d;
        let ether = d.t::<TechType>("TECH_KNOWLEDGE_OF_THE_ETHER");
        for t in d.techs.keys() {
            let help = tech_help(&g, PlayerId(0), t);
            let line = help.split(NEWLINE).find(|l| l.starts_with("[ICON_BULLET]Required for "));
            assert_eq!(line.is_some(), t == ether, "{}: {help}", names::name(d, t));
            if let Some(l) = line {
                assert!(l.contains("Death Mana") && l.contains("Fire Mana") && l.ends_with(" to count"), "{l}");
            }
        }
    }

    /// Optics and Astronomy each add to the range at sea.
    #[test]
    fn the_techs_of_the_range_at_sea_say_so() {
        let (g, _) = elohim();
        let d = g.d;
        for t in d.techs.keys() {
            let n = d.techs[t].sea_range_change;
            assert_eq!(tech_help(&g, PlayerId(0), t).contains(&format!("{n:+} range at sea for your ships and units in boats")), n != 0, "{}", names::name(d, t));
        }
        assert!(["TECH_OPTICS", "TECH_ASTRONOMY"].iter().all(|t| d.techs[d.t::<TechType>(t)].sea_range_change != 0));
    }

    /// A tech names the resources it alone lets be connected (Incense: the Plantation is Calendar's).
    #[test]
    fn a_tech_names_the_resources_it_lets_be_connected() {
        let (g, _) = elohim();
        let d = g.d;
        for (tech, bonus) in [
            ("TECH_PHILOSOPHY", "BONUS_INCENSE"),
            ("TECH_BRONZE_WORKING", "BONUS_COPPER"),
            ("TECH_IRON_WORKING", "BONUS_IRON"),
            ("TECH_KNOWLEDGE_OF_THE_ETHER", "BONUS_REAGENTS"),
        ] {
            let help = tech_help(&g, PlayerId(0), d.t::<TechType>(tech));
            let name = names::display(d, d.t::<BonusType>(bonus));
            assert!(help.split(NEWLINE).any(|l| l.contains("Can connect: ") && l.contains(&*name)), "{tech}: {help}");
        }
        // Calendar's own plantations and the mana spheres are not listed.
        for t in d.techs.keys() {
            assert!(connected_by(d, t).iter().all(|&x| d.bonuses[x].tech_free.is_none() && d.bonuses[x].tech_reveal != Some(t)), "{}", names::name(d, t));
        }
    }

    /// Once a religion is founded, its tech tells a later learner of the disciple the rule gives,
    /// and learning it gives that unit.
    #[test]
    fn a_later_learner_is_told_of_the_free_disciple() {
        let (mut g, _) = elohim();
        let (d, p) = (g.d, PlayerId(0));
        let t = d.t::<TechType>("TECH_CORRUPTION_OF_SPIRIT");
        let (r, disciple) = religion_tech_gift(d, t).expect("a religion's tech");
        let line = |g: &Game| tech_help(g, p, t).contains("On learning: receive a free ");
        assert!(!line(&g), "not founded yet: the founder's line says it");
        g.religion_game_turn_founded[r] = 0;
        assert!(g.is_religion_founded(r) && line(&g), "{}", tech_help(&g, p, t));
        let count = |g: &Game| g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == disciple).count();
        let before = count(&g);
        let team = g.players[p].team;
        g.team_set_has_tech(team, t, true, Some(p), false, false);
        assert_eq!(count(&g), before + 1);
        assert!(!line(&g), "learned: nothing more to come");
    }

    /// A unit with a minimum level is trained by no city: a tech names it as an upgrade (the
    /// entity audit, F1771).
    #[test]
    fn an_upgrade_only_unit_is_not_said_to_be_trained() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7));
        g.game_init();
        let p = PlayerId(0);
        let train = txt(d, "TXT_KEY_TECH_CAN_TRAIN", &[]);
        let line = |help: &str, start: &str| help.split(NEWLINE).find(|l| l.starts_with(start)).unwrap_or_default().to_string();
        let mut upgrades = 0;
        for t in d.techs.keys() {
            let help = tech_help(&g, p, t);
            let (trained, upgraded) = (line(&help, &train), line(&help, CAN_UPGRADE_TO));
            for u in unlocks(&g, p, t).units {
                let name = color("COLOR_UNIT_TEXT", &names::display(d, u));
                let wrong = if d.units[u].min_level > 0 { &trained } else { &upgraded };
                assert!(!wrong.contains(&name), "{name}: {help}");
                upgrades += usize::from(upgraded.contains(&name));
            }
        }
        assert!(upgrades > 0, "some tech allows an upgrade");
    }

    /// A tech does not promise a promotion of the old tree that no unit can choose any more.
    #[test]
    fn a_promotion_no_unit_can_choose_is_not_promised() {
        let d = ffh_data::global();
        let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7));
        g.game_init();
        let help = |t: &str| tech_help(&g, PlayerId(0), d.t::<TechType>(t));
        for (tech, promotion) in [
            ("TECH_WARFARE", "PROMOTION_CITY_RAIDER1"),
            ("TECH_WARFARE", "PROMOTION_CITY_GARRISON1"),
            ("TECH_ANIMAL_HUSBANDRY", "PROMOTION_SUBDUE_ANIMAL"),
            ("TECH_CORRUPTION_OF_SPIRIT", "PROMOTION_SUNDERED"),
        ] {
            let name = names::display(d, d.t::<PromotionType>(promotion));
            assert!(!help(tech).contains(&*name), "{tech}: {name}: {}", help(tech));
        }
        // The casters that do not channel (the Host Illusionist, the Lich) still can.
        let name = names::display(d, d.t::<PromotionType>("PROMOTION_MOBILITY1"));
        assert!(help("TECH_HORSEBACK_RIDING").contains(&*name), "{}", help("TECH_HORSEBACK_RIDING"));
    }
}
