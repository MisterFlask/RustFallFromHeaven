//! A game that opens with chosen situations under way, each built by hand with the rules' own
//! calls: a vassal, trade routes, a raid of the human's, a raid on the human, and a seal that is
//! failing ([`SITUATIONS`]). Turn 4 of a Small world with four other civilizations, one for each of
//! the first four; the human is the Bannor.
//!
//! The cities of the situations are founded near the human's capital, so that all of them are in
//! reach. A seed whose land has no room for them is passed over for the next one.

use ffh_core::army::Station;
use ffh_core::deck::doom::{DoomCard, DoomState};
use ffh_core::deck::doom_cards::CARDS;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::raid::RaidState;
use ffh_data::*;

use crate::json::{FieldError, Json};
use crate::session::Session;
use crate::view::city_name;

/// The situations: their keys and names.
const SITUATIONS: [(&str, &str); 5] = [
    ("vassal", "You have a vassal"),
    ("trade", "You have trade routes"),
    ("raid", "You are raiding a city"),
    ("raided", "A city of yours is being raided"),
    ("seal", "A seal is failing"),
];

/// Cities of the situations stand at least this far apart, and at most [`FAR`] from the capital.
const APART: i32 = 5;
const FAR: i32 = 16;

/// What the game opens with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scenario {
    pub vassal: bool,
    pub trade: bool,
    pub raid: bool,
    pub raided: bool,
    /// The failing seal: its card and the stage of it.
    pub seal: Option<(String, usize)>,
}

/// A situation in the game: what the opening message says of it, and where it is.
struct Note {
    what: &'static str,
    text: String,
    at: (i32, i32),
    /// The human's units there, to select.
    units: Vec<UnitId>,
}

/// Card `c`'s name at `stage`.
fn seal_name(d: &GameData, c: &DoomCard, stage: usize) -> String {
    let key = if c.stages.len() > 1 { format!("TXT_KEY_{}_{}", c.key, stage + 1) } else { format!("TXT_KEY_{}", c.key) };
    d.text.get(&key).to_string()
}

pub fn situations_json() -> Json {
    Json::Arr(SITUATIONS.iter().map(|&(k, n)| crate::jobj! { "type" => k, "name" => n }).collect())
}

/// Every seal, by the Armageddon counter it fails at: `{type: DOOM_X:STAGE, name, threshold}`.
pub fn seals_json(d: &GameData) -> Json {
    let mut all: Vec<(i32, String, String)> = CARDS.iter().flat_map(|c| c.stages.iter().enumerate().map(move |(i, &t)| (t, format!("{}:{i}", c.key), seal_name(d, c, i)))).collect();
    all.sort_by_key(|s| s.0);
    Json::Arr(all.into_iter().map(|(t, k, n)| crate::jobj! { "type" => k, "name" => n, "threshold" => t }).collect())
}

impl Scenario {
    /// `{with: ["vassal", ..], seal?: "DOOM_X:STAGE"}`: `seal` is read (and needed) with `"seal"`.
    pub fn from_json(j: &Json) -> Result<Scenario, FieldError> {
        let with: Vec<String> = j.req("with")?;
        if let Some(w) = with.iter().find(|w| !SITUATIONS.iter().any(|s| s.0 == w.as_str())) {
            return Err(FieldError::new("with", format!("unknown situation {w:?}")));
        }
        let has = |k: &str| with.iter().any(|w| w == k);
        let seal = if has("seal") {
            let key: String = j.req("seal")?;
            let found = key.split_once(':').and_then(|(c, i)| Some((c, i.parse::<usize>().ok()?))).filter(|&(c, i)| CARDS.iter().any(|x| x.key == c && i < x.stages.len()));
            let (c, i) = found.ok_or_else(|| FieldError::new("seal", format!("unknown seal {key:?}")))?;
            Some((c.to_string(), i))
        } else {
            None
        };
        Ok(Scenario { vassal: has("vassal"), trade: has("trade"), raid: has("raid"), raided: has("raided"), seal })
    }

    /// The game at the human's turn, and its situations: `[{what, text, x, y, units}]`.
    pub fn build(&self) -> Result<(Session, Json), String> {
        let mut why = String::new();
        for seed in [11, 3, 5, 7, 9, 13, 15, 17, 2, 4, 6, 8] {
            match self.build_seed(seed) {
                Ok((s, notes)) => {
                    let notes = notes.into_iter().map(|n| crate::jobj! { "what" => n.what, "text" => n.text, "x" => n.at.0, "y" => n.at.1, "units" => n.units }).collect();
                    return Ok((s, Json::Arr(notes)));
                }
                Err(e) => why = e,
            }
        }
        Err(format!("no world has room for the situations ({why})"))
    }

    fn build_seed(&self, seed: u32) -> Result<(Session, Vec<Note>), String> {
        let mut s = crate::stage::played_game(None, seed, 4, 4, "WORLDSIZE_SMALL", Some("CIVILIZATION_BANNOR"), &[])?;
        let h = s.human;
        let g = &mut s.g;
        let others: Vec<PlayerId> = g.civ_player_ids().filter(|&p| p != h && g.players[p].alive).collect();
        let &[vassal, trader, target, raider] = others.as_slice() else { return Err("not four other civilizations".into()) };
        let ht = g.players[h].team;
        for &p in &others {
            g.team_meet(ht, g.players[p].team, false);
        }
        let capital = g.player_get_capital_city(h).ok_or("no capital")?;
        let sites = sites(g, h, capital, 4)?;
        let mut notes = Vec::new();
        // The human's second city: an origin for a route, a city to give, the city that is raided.
        let second = found(g, h, sites[0], 4);
        if self.vassal {
            notes.push(make_vassal(g, h, vassal, sites[1])?);
        }
        if self.trade {
            notes.push(make_routes(g, h, trader, capital, second, sites[2])?);
        }
        if let Some((card, stage)) = &self.seal {
            notes.push(make_seal(g, h, card, *stage)?);
        }
        if self.raid {
            let c = found(g, target, sites[3], 5);
            let (at, units) = make_raid(g, h, c)?;
            notes.push(Note { what: "raid", text: format!("Your army raids {} ({}).", city_name(g, c), g.player_get_name(target)), at, units });
        }
        if self.raided {
            let (at, _) = make_raid(g, raider, second)?;
            // Soldiers to answer it with.
            let a = army(g, h, g.city_plot(second), "UNIT_AXEMAN", 3)?;
            let units = g.army_units(a);
            notes.push(Note { what: "raided", text: format!("An army of {} raids your city {}.", g.player_get_name(raider), city_name(g, second)), at, units });
        }
        reveal(g, ht, capital);
        self.check(g, h, target, second)?;
        // The battles the starting squads fought before this turn are no news.
        g.battle_reports.clear();
        // Nor is an event of those turns still to be answered (one only put off comes back).
        for e in std::mem::take(&mut g.players[h].event_popups) {
            let Some(data) = g.player_get_event_triggered(h, e.triggered).cloned() else { continue };
            if let Some(&choice) = g.d.event_triggers[data.trigger].events.iter().find(|&&x| g.player_can_do_event(h, x, &data)) {
                g.player_apply_event(h, choice, e.triggered, true);
            }
        }
        // No research or production to choose first.
        if let Some(t) = g.d.techs.keys().find(|&t| g.player_can_research(h, t)) {
            g.player_push_research(h, t, true);
        }
        for c in g.players[h].cities.clone() {
            if !g.city_is_production(c) {
                if let Some(u) = g.d.units.keys().find(|&u| g.city_can_train(c, u, false, false, false, false)) {
                    g.city_push_order(c, OrderType::ORDER_TRAIN, u.idx() as i32, -1, false, false, false, false);
                }
            }
        }
        notes.sort_by_key(|n| SITUATIONS.iter().position(|s| s.0 == n.what));
        Ok((s, notes))
    }

    /// Every situation still holds once all of them are built.
    fn check(&self, g: &Game, h: PlayerId, target: PlayerId, second: CityId) -> Result<(), String> {
        let routes = g.player_routes(h);
        if self.trade && (routes.len() < 2 || routes.iter().any(|&r| !g.routes[r].is_open())) {
            return Err("a trade route closed".into());
        }
        if self.seal.is_some() && !g.doom.slots.iter().any(|s| s.running()) {
            return Err("the seal's event is over".into());
        }
        if self.raid && !g.players[target].cities.iter().any(|&c| g.city_raid_state(c) == RaidState::Overrun) {
            return Err("the human's raid is over".into());
        }
        if self.raided && g.city_raid_state(second) != RaidState::Overrun {
            return Err("the raid on the human is over".into());
        }
        Ok(())
    }
}

/// `n` city sites on the capital's landmass, the nearest first.
fn sites(g: &Game, h: PlayerId, capital: CityId, n: usize) -> Result<Vec<PlotIdx>, String> {
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let area = g.map.plots[g.city_plot(capital)].area;
    let far = |g: &Game, a: PlotIdx, b: (i32, i32)| {
        let (x, y) = g.map.xy(a);
        g.plot_distance(x, y, b.0, b.1)
    };
    let mut land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| g.map.plots[q].area == area && far(g, q, (cx, cy)) <= FAR).collect();
    land.sort_by_key(|&q| (far(g, q, (cx, cy)), q));
    let cities: Vec<(i32, i32)> = g.cities.iter().map(|(_, c)| (c.x, c.y)).collect();
    let mut out: Vec<PlotIdx> = Vec::new();
    for q in land {
        let (x, y) = g.map.xy(q);
        // Land on most sides: a countryside to raid, and a way in.
        let open = ring(g, q).into_iter().filter(|&r| !g.plot_is_water(r) && !g.plot_is_impassable(r)).count() >= 5;
        let apart = cities.iter().all(|&c| far(g, q, c) >= APART) && out.iter().all(|&o| far(g, q, g.map.xy(o)) >= APART);
        if open && apart && g.map.plots[q].units.is_empty() && g.player_can_found(h, x, y, false) {
            out.push(q);
            if out.len() == n {
                return Ok(out);
            }
        }
    }
    Err(format!("{} city sites of {n}", out.len()))
}

/// Reveals to `team` the country the situations are in, around the `capital`.
fn reveal(g: &mut Game, team: TeamId, capital: CityId) {
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        if g.plot_distance(x, y, cx, cy) <= FAR + 2 {
            g.plot_set_revealed(q, team, true, false, None, true);
        }
    }
}

/// The eight tiles around `q`.
fn ring(g: &Game, q: PlotIdx) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(q);
    (0..DirectionType::NUM).filter_map(|i| g.plot_direction(x, y, DirectionType::from_usize(i))).collect()
}

/// A city of `p`'s on `q` with cottages around it.
fn found(g: &mut Game, p: PlayerId, q: PlotIdx, population: i32) -> CityId {
    let (x, y) = g.map.xy(q);
    let c = g.player_init_city(p, x, y, true, true);
    let cottage = g.d.t::<ImprovementType>("IMPROVEMENT_COTTAGE");
    for r in ring(g, q) {
        let plot = &g.map.plots[r];
        if plot.owner == Some(p) && plot.improvement_type.is_none() && plot.bonus_type.is_none() && !g.plot_is_water(r) && !g.plot_is_impassable(r) {
            g.plot_set_feature_type(r, None);
            g.plot_set_improvement_type(r, Some(cottage));
        }
        g.plot_update_working_city(r);
    }
    g.city_set_population(c, population);
    g.city_assign_working_plots(c);
    c
}

/// `n` new units of `unit` of `p` on `at`, in one army.
fn army(g: &mut Game, p: PlayerId, at: PlotIdx, unit: &str, n: usize) -> Result<ArmyId, String> {
    let (x, y) = g.map.xy(at);
    let ty = g.d.t::<UnitType>(unit);
    let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p, ty, x, y, None, None)).collect();
    g.army_form(p, &units).map_err(|e| format!("army: {e}"))
}

/// `v` is the human's vassal, with a city at `site` and an army there.
fn make_vassal(g: &mut Game, h: PlayerId, v: PlayerId, site: PlotIdx) -> Result<Note, String> {
    found(g, v, site, 4);
    let (ht, vt) = (g.players[h].team, g.players[v].team);
    g.team_assign_vassal(ht, vt, false);
    if !g.teams[vt].vassal[ht] {
        return Err("no vassal".into());
    }
    let n = g.player_vassal_field_target(v).max(3) as usize;
    army(g, v, site, "UNIT_AXEMAN", n)?;
    Ok(Note { what: "vassal", text: format!("{} is your vassal.", g.player_get_name(v)), at: g.map.xy(site), units: Vec::new() })
}

/// Trade with `t`, who has a city at `site`: a route of the human's from the capital to it and one
/// from the second city to the capital, both running; `t`'s route into the capital; and a Caravan
/// of the human's in the second city, with a route free from there to `t`'s.
fn make_routes(g: &mut Game, h: PlayerId, t: PlayerId, capital: CityId, second: CityId, site: PlotIdx) -> Result<Note, String> {
    let far = found(g, t, site, 5);
    let (ht, tt) = (g.players[h].team, g.players[t].team);
    reveal(g, ht, capital);
    reveal(g, tt, capital);
    g.team_set_open_borders(ht, tt, true);
    g.team_set_open_borders(tt, ht, true);
    let caravan = g.caravan_unit_type().ok_or("no Caravan")?;
    let send = |g: &mut Game, p: PlayerId, from: CityId, to: CityId| {
        let u = g.player_init_unit(p, caravan, g.cities[from].x, g.cities[from].y, None, None);
        g.unit_establish_route(u, to, [None, None]).map_err(|e| format!("a route: {e:?}"))
    };
    let ours = [send(g, h, capital, far)?, send(g, h, second, capital)?];
    send(g, t, far, capital)?;
    for _ in 0..40 {
        if ours.iter().all(|&r| g.routes[r].arrived) {
            break;
        }
        g.player_move_caravans(h);
        g.player_move_caravans(t);
    }
    if ours.iter().any(|&r| !g.routes[r].arrived) {
        return Err("a caravan did not arrive".into());
    }
    for _ in 0..4 {
        g.player_update_routes(h);
        g.player_update_routes(t);
    }
    g.players[h].trade_routes += 1;
    g.cities[second].extra_trade_routes += 1;
    let (x, y) = (g.cities[second].x, g.cities[second].y);
    let u = g.player_init_unit(h, caravan, x, y, None, None);
    if let Some(r) = g.unit_establish_refusal(u, far, [None, None]) {
        return Err(format!("no third route: {r:?}"));
    }
    let text = format!("Your routes: {} to {} ({}), and {} to {}. A new Caravan in {} can open a third.", city_name(g, capital), city_name(g, far), g.player_get_name(t), city_name(g, second), city_name(g, capital), city_name(g, second));
    Ok(Note { what: "trade", text, at: (x, y), units: vec![u] })
}

/// `p` raids city `c`: a raid war declared, an army on the city's countryside under the order
/// Raid, and the city's first raid step taken. Returns the army's tile and units.
fn make_raid(g: &mut Game, p: PlayerId, c: CityId) -> Result<((i32, i32), Vec<UnitId>), String> {
    let owner = g.cities[c].owner;
    let (pt, ot) = (g.players[p].team, g.players[owner].team);
    if let Some(r) = g.team_declare_raid_refusal(pt, ot) {
        return Err(format!("the raid is refused: {r:?}"));
    }
    // Nobody drives the raiders off: the city is overrun.
    let plot = g.city_plot(c);
    g.city_remove_guards(c);
    for u in g.map.plots[plot].units.clone() {
        if g.units.contains(u) && g.unit_can_fight(u) && Some(g.units[u].unit_type) != g.caravan_unit_type() {
            g.unit_kill(u, false, None);
        }
    }
    let at = ring(g, plot).into_iter().find(|&q| g.plot_in_countryside(q, c) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty()).ok_or("no countryside to raid")?;
    g.team_declare_raid(pt, ot, false);
    let a = army(g, p, at, "UNIT_AXEMAN", 3)?;
    g.army_set_station(p, a, Station::Raid(c)).map_err(|e| format!("the Raid order: {e}"))?;
    g.player_do_raids(owner);
    Ok((g.map.xy(at), g.army_units(a)))
}

/// The seal of `card` at `stage` fails near the capital, the events before it over. Its guards are
/// gone and a Champion of the human's stands on it, so that it can be broken or (unless its
/// creatures must be killed instead) restored at once.
fn make_seal(g: &mut Game, h: PlayerId, card: &str, stage: usize) -> Result<Note, String> {
    let d = g.d;
    let card = CARDS.iter().find(|c| c.key == card).ok_or("no such seal")?;
    let threshold = card.stages[stage];
    if !g.doom.dealt {
        g.doom_deal();
    }
    let capital = g.player_get_capital_city(h).ok_or("no capital")?;
    let (cx, cy) = (g.cities[capital].x, g.cities[capital].y);
    let roads: Vec<PlotIdx> = g.routes.iter().flat_map(|(_, r)| r.path.clone()).collect();
    let free = |g: &Game, q: PlotIdx| {
        let plot = &g.map.plots[q];
        let ground = match card.site_ok {
            Some(ok) => ok(g, q),
            None => !g.plot_is_water(q) && !g.plot_is_impassable(q),
        };
        ground && plot.units.is_empty() && plot.plot_city.is_none() && plot.improvement_type.is_none() && plot.bonus_type.is_none() && !roads.contains(&q)
    };
    let site = g
        .map
        .plot_ids()
        .filter(|&q| free(g, q))
        .map(|q| (g.map.xy(q), q))
        .map(|((x, y), q)| (g.plot_distance(x, y, cx, cy), q))
        .filter(|&(far, _)| (2..=8).contains(&far))
        .min()
        .ok_or("no tile for the seal")?
        .1;
    let i = g.doom_put(card.key, stage, site);
    for slot in g.doom.slots.iter_mut().filter(|s| s.threshold < threshold && s.card.is_some()) {
        slot.state = DoomState::Cleansed;
    }
    g.global_counter = g.global_counter_limit * threshold / 100;
    g.doom_start(i);
    for u in g.doom.slots[i].guards.clone() {
        if g.units.contains(u) && !g.doom.slots[i].units.contains(&u) {
            g.unit_kill(u, false, None);
        }
    }
    let (x, y) = g.map.xy(site);
    let champion = g.player_init_unit(h, d.t::<UnitType>("UNIT_CHAMPION"), x, y, None, None);
    if let Some(r) = g.unit_doom_act_refusal(champion, true) {
        return Err(format!("{}: the seal cannot be broken: {r:?}", card.key));
    }
    let what = if card.kill { "It can be broken there; it is restored by killing what came out of it." } else { "It can be restored or broken." };
    Ok(Note { what: "seal", text: format!("{}: your Champion stands at the failing seal. {what}", seal_name(d, card, stage)), at: (x, y), units: vec![champion] })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{CmdOk, Command};
    use crate::session::Stop;

    fn all(seal: &str) -> Scenario {
        let with: Vec<String> = SITUATIONS.iter().map(|s| s.0.to_string()).collect();
        Scenario::from_json(&crate::jobj! { "with" => with, "seal" => seal }).unwrap()
    }

    /// Every seal, with every other situation: each holds as the game opens ([`Scenario::check`]),
    /// the seal can be broken (and restored, unless it is a kill), and the turn ends.
    #[test]
    fn every_seal_opens_with_every_situation() {
        let seals = seals_json(ffh_data::global());
        for seal in seals.as_arr().unwrap() {
            let key = seal.get("type").and_then(Json::as_str).unwrap();
            let (mut s, notes) = all(key).build().unwrap_or_else(|e| panic!("{key}: {e}"));
            let notes = notes.as_arr().unwrap();
            assert_eq!(notes.len(), SITUATIONS.len(), "{key}");
            assert!(!Json::Arr(notes.to_vec()).to_string().contains("TXT_KEY"), "{key}: {notes:?}");
            // As the host opens it: what moves by itself (Wrath's Enraged) moves first.
            assert!(matches!(s.advance(&mut |_| {}), Stop::Human), "{key}");
            let (g, h) = (&s.g, s.human);
            assert!(g.team_ids().any(|t| g.teams[t].vassal[g.players[h].team]), "{key}: a vassal");
            let raided = |mine: bool| g.cities.iter().any(|(c, x)| (x.owner == h) == mine && g.city_raid_state(c) == RaidState::Overrun);
            assert!(raided(true) && raided(false), "{key}: the raids");
            assert!(g.player_routes(h).len() == 2 && g.doom.slots.iter().any(|s| s.running()), "{key}");
            for n in notes {
                let (x, y): (i32, i32) = (n.req("x").unwrap(), n.req("y").unwrap());
                for u in n.req::<Vec<UnitId>>("units").unwrap() {
                    assert!(g.units.contains(u) && g.units[u].owner == h && g.plot_distance(g.units[u].x, g.units[u].y, x, y) <= 1, "{key}: {n}");
                }
            }
            let site = notes.iter().find(|n| n.get("what").and_then(Json::as_str) == Some("seal")).unwrap();
            let q = g.map.plot_xy(site.req("x").unwrap(), site.req("y").unwrap()).unwrap();
            let u = *g.map.plots[q].units.iter().find(|&&u| g.units[u].owner == h).unwrap();
            let card = CARDS.iter().find(|c| key.starts_with(c.key)).unwrap();
            assert_eq!(g.unit_doom_act_refusal(u, false).is_some(), card.kill, "{key}");
            let end = s.execute(&Command::EndTurn { force: true, declare_war: false });
            assert!(matches!(end, Ok(CmdOk::Applied { .. })), "{key}: {end:?}");
            assert!(matches!(s.advance(&mut |_| {}), Stop::Human), "{key}");
        }
    }

    #[test]
    fn each_situation_alone() {
        for (what, _) in SITUATIONS {
            let sc = Scenario::from_json(&crate::jobj! { "with" => vec![what.to_string()], "seal" => "DOOM_BLIGHT:0" }).unwrap();
            let (s, notes) = sc.build().unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(notes.as_arr().unwrap().len(), 1, "{what}");
            assert_eq!(s.g.doom.slots.iter().any(|x| x.running()), what == "seal", "{what}");
        }
        assert!(Scenario::from_json(&crate::jobj! { "with" => vec!["dance".to_string()] }).is_err());
        assert!(Scenario::from_json(&crate::jobj! { "with" => vec!["seal".to_string()], "seal" => "DOOM_X:0" }).is_err());
    }
}
