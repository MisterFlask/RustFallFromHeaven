//! Military State through the human's command layer and views (docs/MUSTER.md, sections 4 to 10;
//! the protocol in docs/HUMAN.md): `army_commission` and `army_decommission` with the rules'
//! refusals, the squad commands and the promote command refused for a commissioned army, the
//! Military screen's head (commissions, the soldiers' curve, each with its calculation) under and
//! outside the civic, a commissioned army's card, the Muster dialog of a muster from the pool,
//! the finance lines, the city screen's pool line, the civics preview's commission lines and the
//! keyword, and a muster from the pool delivered over a few turns of a game that cannot end
//! (`common::STEADY`). Every situation is built by hand.

mod common;

use std::sync::Arc;

use ffh_core::army::{Station, SQUADS_DEALT};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, CmdErr, CmdOk, Command, Ctx, Plan};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::json::Json;
use ffh_play::view::{self, Viewer};
use ffh_play::{Phase, Session, SessionOptions, Stop};

const H: PlayerId = PlayerId(0);

/// A duel after `game_init`: player 0's capital founded where its settler stood, and an army of
/// seven Warriors of its own there (more than one squad). Returns the game, the capital and that
/// army.
fn game() -> (Game, CityId, ArmyId) {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let settler = g.players[H].units.iter().copied().find(|&u| g.d.units[g.units[u].unit_type].found).expect("a settler");
    let (x, y) = (g.units[settler].x, g.units[settler].y);
    g.unit_kill(settler, false, None);
    let c = g.player_init_city(H, x, y, true, true);
    let w = warrior(&g);
    let ids: Vec<UnitId> = (0..7).map(|_| g.player_init_unit(H, w, x, y, None, None)).collect();
    let a = g.army_form(H, &ids).expect("an army");
    g.player_army_sync(H);
    (g, c, a)
}

fn warrior(g: &Game) -> UnitType {
    g.d.t::<UnitType>("UNIT_WARRIOR")
}

fn military_state(g: &Game) -> CivicType {
    g.d.t::<CivicType>("CIVIC_MILITARY_STATE")
}

/// Player 0 may adopt Military State (its technology known).
fn learn(g: &mut Game) {
    if let Some(tech) = g.d.civics[military_state(g)].tech_prereq {
        let t = g.players[H].team;
        g.team_set_has_tech(t, tech, true, Some(H), false, false);
    }
}

/// Player 0 adopts Military State (as a revolution leaves it).
fn adopt(g: &mut Game) {
    learn(g);
    let ms = military_state(g);
    g.player_set_civics(H, g.d.civics[ms].civic_option_type.unwrap(), Some(ms));
}

/// Validates `cmd` for the human and applies it (then the army sync, as after every command).
fn run(g: &mut Game, cmd: &Command) -> Result<(), CmdErr> {
    match command::validate(g, H, cmd, &Ctx { events: &[] })? {
        Plan::Apply(a) => {
            command::apply(g, H, &a);
            g.player_army_sync(H);
            Ok(())
        }
        other => panic!("{cmd:?}: {other:?}"),
    }
}

fn refused(r: Result<(), CmdErr>) -> String {
    match r {
        Err(CmdErr::Cannot(s)) | Err(CmdErr::Invalid(s)) => s,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn arr(j: &Json, key: &str) -> Vec<Json> {
    j.get(key).and_then(Json::as_arr).unwrap_or_else(|| panic!("`{key}` in {j}")).to_vec()
}

fn text<'a>(j: &'a Json, key: &str) -> &'a str {
    j.get(key).and_then(Json::as_str).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn int(j: &Json, key: &str) -> i64 {
    j.get(key).and_then(Json::as_i64).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn flag(j: &Json, key: &str) -> bool {
    j.get(key).and_then(Json::as_bool).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn lines(j: &Json, key: &str) -> Vec<String> {
    arr(j, key).iter().map(|l| l.as_str().unwrap().to_string()).collect()
}

/// The Military screen.
fn screen(g: &Game) -> Json {
    view::armies::screen(&Viewer::new(g, H, false))
}

/// The Military screen's card of army `a`.
fn card(g: &Game, a: ArmyId) -> Json {
    arr(&screen(g), "armies").into_iter().find(|j| int(j, "id") == a.0 as i64).expect("the army's card")
}

#[test]
fn the_commands_and_their_refusals() {
    let (mut g, _, a) = game();
    // Outside the civic: the rules' refusal, and no commission on the card.
    assert_eq!(refused(run(&mut g, &Command::ArmyCommission { army: a })), "Requires Military State.");
    assert_eq!(refused(run(&mut g, &Command::ArmyDecommission { army: a })), "Not an army.");
    assert_eq!(card(&g, a).get("commission"), Some(&Json::Null));
    assert!(!flag(&card(&g, a), "commissioned"));
    adopt(&mut g);
    // Adopting it formed the largest squad into an army (ours: seven units).
    assert!(g.armies[a].commissioned);
    assert_eq!(refused(run(&mut g, &Command::ArmyCommission { army: a })), "Already an army.");
    run(&mut g, &Command::ArmyDecommission { army: a }).unwrap();
    assert!(!g.armies[a].commissioned);
    let c = card(&g, a).get("commission").cloned().unwrap();
    assert!(!flag(&c, "commissioned") && c.get("refusal") == Some(&Json::Null), "{c}");
    run(&mut g, &Command::ArmyCommission { army: a }).unwrap();
    assert!(g.armies[a].commissioned);
    let c = card(&g, a).get("commission").cloned().unwrap();
    assert!(flag(&c, "commissioned"), "{c}");
    assert!(flag(&card(&g, a), "commissioned"));
    // Another's army; an army that is gone.
    let theirs = g.armies.iter().map(|(id, _)| id).find(|&b| g.armies[b].owner != H);
    if let Some(b) = theirs {
        assert!(matches!(run(&mut g, &Command::ArmyCommission { army: b }), Err(CmdErr::NotOwner)));
    }
    assert!(matches!(run(&mut g, &Command::ArmyDecommission { army: ArmyId(99_999) }), Err(CmdErr::Gone)));
    // The protocol's form.
    let d = ffh_data::global();
    for (line, want) in [(r#"{"c":"army_commission","army":2}"#, Command::ArmyCommission { army: ArmyId(2) }), (r#"{"c":"army_decommission","army":2}"#, Command::ArmyDecommission { army: ArmyId(2) })] {
        let cmd = Command::from_json(d, &Json::parse(line).unwrap()).unwrap();
        assert_eq!(cmd, want, "{line}");
        assert_eq!(Command::from_json(d, &cmd.to_json()).unwrap(), want);
    }
}

#[test]
fn the_squad_and_promote_commands_refuse_a_commissioned_army() {
    let (mut g, _, a) = game();
    adopt(&mut g);
    assert!(g.armies[a].commissioned);
    g.player_squad_sync(H);
    let units = g.army_units(a);
    let dealt = units.iter().find_map(|&u| g.units[u].squad.filter(|&s| g.squad_is_dealt(s))).expect("the army's dealt squad");
    let reserve = units.iter().copied().find(|&u| g.units[u].squad.is_none()).expect("a unit in reserve (7 units, one squad of 5 places)");
    let member = units.iter().copied().find(|&u| g.units[u].squad == Some(dealt)).unwrap();
    assert_eq!(refused(run(&mut g, &Command::SquadAuto { squad: dealt })), SQUADS_DEALT);
    assert_eq!(refused(run(&mut g, &Command::SquadSort { squads: vec![dealt] })), SQUADS_DEALT);
    assert_eq!(refused(run(&mut g, &Command::SquadMove { unit: reserve, squad: Some(dealt), cell: None })), SQUADS_DEALT);
    assert_eq!(refused(run(&mut g, &Command::SquadMove { unit: member, squad: None, cell: None })), SQUADS_DEALT);
    // The views mark it dealt.
    let squads = arr(&card(&g, a), "squads");
    assert_eq!(squads.len(), 1, "one squad, the next battle's: {squads:?}");
    assert!(flag(&squads[0], "dealt"));
    let us = view::squads::unit_squad(&g, member);
    assert!(flag(&us, "dealt"), "{us}");
    // Promotions: automatic, so the command refuses and the actions offer none.
    assert!(g.unit_promotion_is_automatic(member));
    g.unit_set_experience(member, 17, -1);
    g.unit_test_promotion_ready(member);
    assert!(!flag(&view::unit_json(&Viewer::new(&g, H, false), member), "promo_ready"));
    let pr = g.d.promotions.keys().next().unwrap();
    let cmd = Command::DoCommand { units: vec![member], command: CommandType::COMMAND_PROMOTION, data1: pr.idx() as i32, data2: -1, alt: false, confirmed: false };
    assert_eq!(refused(run(&mut g, &cmd)), command::AUTOMATIC_PROMOTIONS);
    assert_eq!(command::AUTOMATIC_PROMOTIONS, "Promotions are automatic in an army.");
    for k in g.d.promotions.keys() {
        assert!(!ffh_play::selection::can_do_command(&g, &[member], CommandType::COMMAND_PROMOTION, k.idx() as i32, -1, true));
    }
    let actions = view::units::actions(&Viewer::new(&g, H, false), &[member]);
    assert!(!actions.iter().any(|j| j.get("kind").and_then(Json::as_str) == Some("promotion")), "{actions:?}");
    assert_eq!(view::reasons::command_refusal(&g, &[member], CommandType::COMMAND_PROMOTION, pr.idx() as i32, -1), command::AUTOMATIC_PROMOTIONS);
}

#[test]
fn the_screen_head_and_cards_under_and_outside_the_civic() {
    let (mut g, c, a) = game();
    // Outside: no armies cap line; the soldiers' line, with its calculation.
    let s = screen(&g);
    assert_eq!(s.get("commissions"), Some(&Json::Null));
    let soldiers = s.get("soldiers").cloned().unwrap();
    let t = g.player_soldier_tally(H);
    assert_eq!(text(&soldiers, "text"), format!("Soldiers: {} counted. Allowance: {}. Upkeep: +{} gold per turn.", t.counted, t.allowance, t.cost));
    assert_eq!(lines(&soldiers, "calc"), g.player_soldier_upkeep_calc(H));
    assert!(lines(&soldiers, "calc")[0].starts_with("Soldiers: "));
    // The place reads by the city, never by coordinates.
    let name = view::city_name(&g, c);
    assert_eq!(text(&card(&g, a), "place"), format!("in {name}"));
    // Under the civic: `Armies: 1 / 2` with the cap's calculation.
    adopt(&mut g);
    let s = screen(&g);
    let cm = s.get("commissions").cloned().unwrap();
    let (used, cap) = (g.player_commissions(H), g.player_commission_cap(H));
    assert_eq!(text(&cm, "text"), format!("Armies: {used} / {cap}"));
    assert_eq!(lines(&cm, "calc"), ["Armies: 2 + 1 city / 3 = 2."]);
    // The soldiers' calculation counts the army out (Warfare: 4 squads x 4 = 16).
    let calc = lines(s.get("soldiers").unwrap(), "calc");
    assert!(calc.iter().any(|l| l.starts_with("In armies (16 places each): ")), "{calc:?}");
    // Its card: formal army, the next battle's squad.
    let j = card(&g, a);
    assert!(flag(&j, "commissioned"));
    assert_eq!(arr(&j, "squads").len(), 1);
    // Moved out of the city: `near <city>`.
    let plot = g.city_plot(c);
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let out = g.map.plot_ids().find(|&q| q != plot && g.plot_distance(g.map.xy(q).0, g.map.xy(q).1, cx, cy) == 1 && !g.plot_is_water(q) && !g.plot_is_impassable(q)).expect("land next to the capital");
    let (ox, oy) = g.map.xy(out);
    for u in g.army_units(a) {
        g.unit_set_xy(u, ox, oy, false);
    }
    g.player_army_sync(H);
    assert_eq!(text(&card(&g, a), "place"), format!("near {name}"));
    // A view is pure.
    let before = g.save();
    let _ = screen(&g);
    assert!(before == g.save());
}

#[test]
fn the_muster_dialog_of_a_muster_from_the_pool() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    // Before the civic: paid by the city, no pool fields.
    let m = view::armies::muster(&Viewer::new(&g, H, false), a).unwrap();
    assert_eq!(text(&m, "paid_by"), format!("Paid by: {}.", view::city_name(&g, c)));
    assert!(!flag(&m, "pool"));
    assert_eq!(m.get("places"), Some(&Json::Null));
    adopt(&mut g);
    assert!(g.armies[a].commissioned);
    g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 20);
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w, w] }).unwrap();
    assert_eq!(g.armies[a].station, Station::Muster(c));
    let m = view::armies::muster(&Viewer::new(&g, H, false), a).unwrap();
    assert!(flag(&m, "pool"));
    assert_eq!(text(&m, "paid_by"), "Paid by: the pool. Every city gives 30% of its production.");
    assert_eq!(text(&m, "places"), "Places: 9 of 16.");
    let calc = lines(&m, "pool_calc");
    assert_eq!(calc, g.player_muster_pool_calc(H));
    assert!(calc.last().unwrap().starts_with("Pool: "), "{calc:?}");
    // Picks by position, with the rules' turns.
    let picks = arr(&m, "picks");
    assert_eq!(picks.iter().map(|p| int(p, "index")).collect::<Vec<_>>(), [0, 1]);
    assert!(picks.iter().all(|p| int(p, "turns") > 0), "{picks:?}");
    // No pick in the city's queue; the city screen's pool line.
    assert!(g.cities[c].order_queue.iter().all(|o| o.muster.is_none()));
    let city = view::city::city(&Viewer::new(&g, H, false), c).unwrap();
    let levy = g.city_muster_levy(c);
    assert!(levy > 0);
    assert_eq!(int(city.get("production").unwrap(), "muster_pool"), levy as i64);
    // Past the army's places: the whole command is refused.
    let many = vec![w; 12];
    assert_eq!(refused(run(&mut g, &Command::ArmyMuster { army: a, units: many })), "An army covers 16 places. This army and its orders hold 9.");
    assert_eq!(g.armies[a].muster_picks.len(), 2);
    // A pick taken off by its position.
    run(&mut g, &Command::ArmyMusterRemove { army: a, index: 1 }).unwrap();
    assert_eq!(g.armies[a].muster_picks.len(), 1);
}

#[test]
fn the_finance_lines_show_the_curve() {
    let (mut g, _, _) = game();
    let gp = view::gold_parts(&g, H);
    assert_eq!(int(&gp, "soldiers"), 0);
    assert_eq!(gp.get("soldiers_calc"), Some(&Json::Null));
    // Forty Warriors in a squad of their own outside the capital: past the allowance.
    let c = g.players[H].cities[0];
    let plot = g.city_plot(c);
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let out = g.map.plot_ids().find(|&q| q != plot && g.plot_distance(g.map.xy(q).0, g.map.xy(q).1, cx, cy) == 2 && !g.plot_is_water(q) && !g.plot_is_impassable(q)).expect("land near the capital");
    let (x, y) = g.map.xy(out);
    let w = warrior(&g);
    let ids: Vec<UnitId> = (0..40).map(|_| g.player_init_unit(H, w, x, y, None, None)).collect();
    g.army_form(H, &ids).unwrap();
    g.player_army_sync(H);
    let t = g.player_soldier_tally(H);
    assert!(t.over > 0, "{t:?}");
    let gp = view::gold_parts(&g, H);
    let curve = int(&gp, "soldiers");
    assert!(curve > 0 && curve <= int(&gp, "units"), "{gp}");
    let calc = lines(&gp, "soldiers_calc");
    assert_eq!(calc[..g.player_soldier_upkeep_calc(H).len()], g.player_soldier_upkeep_calc(H)[..]);
    assert!(calc.iter().any(|l| l.starts_with("Past it: ") && l.contains("gold per turn")), "{calc:?}");
}

#[test]
fn the_civics_preview_says_what_adopting_and_leaving_do() {
    let (mut g, _, _) = game();
    learn(&mut g);
    let ms = military_state(&g);
    let p = view::player::civics(&Viewer::new(&g, H, false), &[ms]);
    let proposed = p.get("proposed").cloned().unwrap();
    let n = g.player_commissions_on_adoption(H);
    assert!(n >= 1);
    assert_eq!(text(&proposed, "commission_change"), format!("{n} {} will be formed.", if n == 1 { "army" } else { "armies" }));
    // Its help names the armies cap and the keyword; no free units percent.
    let help = view::help::civic::effects_without_requirements(g.d, ms);
    assert!(help.contains("[KW=KEYWORD_COMMISSION]Armies[\\KW]: 2 + 1 per 3 cities."), "{help}");
    assert!(!help.to_lowercase().contains("free unit"), "{help}");
    let entry = view::data::data(g.d).get("tables").and_then(|t| t.get("CivicType")).and_then(Json::as_arr).unwrap()[ms.idx()].clone();
    let keys: Vec<&str> = entry.get("reminders").and_then(Json::as_arr).unwrap().iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_COMMISSION"]);
    // Its strategy text says what the effects already list: not shown twice.
    assert_eq!(entry.get("strategy"), Some(&Json::Null));
    // The keyword's reminder: one line per rule, its numbers the defines'.
    let k = g.d.t::<KeywordType>("KEYWORD_COMMISSION");
    let r = view::keywords::reminder(g.d, k);
    let df = &g.d.defines;
    assert_eq!(r.lines().count(), 5, "{r}");
    assert!(r.contains(&format!("Covers {} squads (up to {} places)", df.commission_squads, df.commission_squads * df.engagement_squad_places)), "{r}");
    assert!(r.contains(&format!("every city gives {}% of its production", df.muster_pool_percent)), "{r}");
    // Leaving it: every army is dissolved.
    adopt(&mut g);
    let held = g.player_commissions(H);
    assert!(held >= 1);
    let option = g.d.civics[ms].civic_option_type.unwrap();
    let other = g.d.civics.keys().find(|&c| c != ms && g.d.civics[c].civic_option_type == Some(option)).unwrap();
    let p = view::player::civics(&Viewer::new(&g, H, false), &[other]);
    let proposed = p.get("proposed").cloned().unwrap();
    assert_eq!(text(&proposed, "commission_change"), format!("{held} {} will be dissolved.", if held == 1 { "army" } else { "armies" }));
    // No change of the civic: no line.
    let p = view::player::civics(&Viewer::new(&g, H, false), &[ms]);
    assert_eq!(p.get("proposed").unwrap().get("commission_change"), Some(&Json::Null));
}

/// A duel that cannot end, at the human's first control point, its capital founded.
fn session(seed: u32) -> Session {
    let ng = common::steady_duel(seed);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let settler = s.g.players[s.human].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).expect("a settler");
    ok(&mut s, Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    s
}

fn ok(s: &mut Session, c: Command) {
    match s.execute(&c) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{c:?} -> {other:?}"),
    }
    if s.auto_moves_due() {
        assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    }
}

#[test]
fn a_unit_mustered_from_the_pool_joins_its_army_in_a_steady_game() {
    for seed in [3, 17] {
        let mut s = session(seed);
        let h = s.human;
        let c = s.g.players[h].cities[0];
        // Military State, an army of the human's in the capital given a commission by command,
        // and production enough for the pool to give something.
        let ms = s.g.d.t::<CivicType>("CIVIC_MILITARY_STATE");
        if let Some(tech) = s.g.d.civics[ms].tech_prereq {
            let t = s.g.players[h].team;
            s.g.team_set_has_tech(t, tech, true, Some(h), false, false);
        }
        s.g.player_set_civics(h, s.g.d.civics[ms].civic_option_type.unwrap(), Some(ms));
        let (x, y) = (s.g.cities[c].x, s.g.cities[c].y);
        let w = warrior(&s.g);
        let ids: Vec<UnitId> = (0..3).map(|_| s.g.player_init_unit(h, w, x, y, None, None)).collect();
        let a = s.g.army_form(h, &ids).unwrap();
        s.g.player_army_sync(h);
        // (Ten free Engineers: +20 production that the turn keeps.)
        let engineer = s.g.d.t::<SpecialistType>("SPECIALIST_ENGINEER");
        s.g.city_change_free_specialist_count(c, engineer, 10);
        // (The city's own order: the pool takes its share of what the city makes.)
        ok(&mut s, Command::PushOrder { city: c, order: OrderType::ORDER_TRAIN, data: w.idx() as i32, alt: false, shift: false, ctrl: false });
        if !s.g.armies[a].commissioned {
            for b in s.g.players[h].armies.clone() {
                if b != a && s.g.armies.get(b).is_some_and(|ar| ar.commissioned) {
                    ok(&mut s, Command::ArmyDecommission { army: b });
                }
            }
            ok(&mut s, Command::ArmyCommission { army: a });
        }
        assert!(s.g.armies[a].commissioned);
        let before = s.g.army_units(a);
        let turns = s.g.army_muster_turns(a, w);
        assert!(turns > 0, "seed {seed}: the pool gives something");
        ok(&mut s, Command::ArmyMuster { army: a, units: vec![w] });
        assert_eq!(s.g.armies[a].station, Station::Muster(c));
        let hud = s.query(&ffh_play::query::Query::View).unwrap();
        let me_mp = hud.get("me").unwrap().get("muster_pool").unwrap();
        assert!(int(me_mp, "levy_percent") > 0, "seed {seed}: {me_mp}");
        for _ in 0..turns + 3 {
            if s.g.armies[a].station == Station::None {
                break;
            }
            if s.phase() != Phase::Human(h) {
                assert_eq!(s.advance(&mut |_| {}), Stop::Human);
            }
            ok(&mut s, Command::EndTurn { force: true, declare_war: false });
            assert_eq!(s.advance(&mut |_| {}), Stop::Human);
        }
        assert_eq!(s.g.armies[a].station, Station::None, "seed {seed}: the muster completed (progress {}, levy {}%)", s.g.armies[a].muster_progress, s.g.players[h].muster_levy_percent);
        let now = s.g.army_units(a);
        let new: Vec<UnitId> = now.iter().copied().filter(|u| !before.contains(u)).collect();
        assert_eq!(new.len(), 1, "seed {seed}: one unit joined: {before:?} -> {now:?}");
        assert_eq!(s.g.units[new[0]].unit_type, w);
        assert!(s.g.armies[a].muster_picks.is_empty());
    }
}

#[test]
fn mage_inside_commissioned_army_can_be_promoted_with_whole_army_selected() {
    let (mut g, c, a) = game();
    adopt(&mut g);
    assert!(g.armies[a].commissioned);
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let adept_ty = g.d.t::<UnitType>("UNIT_ADEPT");
    let adept = g.player_init_unit(H, adept_ty, x, y, None, None);
    g.army_join(H, &[adept], a).unwrap();
    g.units[adept].experience = 10;
    g.unit_test_promotion_ready(adept);
    g.player_army_sync(H);
    assert!(g.units[adept].promotion_ready);
    assert!(!g.unit_promotion_is_automatic(adept));
    assert!(flag(&view::unit_json(&Viewer::new(&g, H, false), adept), "promo_ready"));
    let all = g.army_units(a);
    assert!(all.contains(&adept) && all.iter().any(|&u| g.unit_promotion_is_automatic(u)));
    // Whole army selected: promotions are offered for the mage and apply only to the mage.
    let actions = view::units::actions(&Viewer::new(&g, H, false), &all);
    let promo = actions
        .iter()
        .find(|j| j.get("kind").and_then(Json::as_str) == Some("promotion") && j.get("enabled").and_then(Json::as_bool) == Some(true))
        .expect("whole commissioned army offers promotions for its mage");
    assert_eq!(promo.get("training").and_then(Json::as_str), Some("primary sphere"));
    let pr = promo.get("promotion").and_then(Json::as_i64).unwrap() as i32;
    let pr_ty = PromotionType::from_usize(pr as usize);
    assert!(!g.units[adept].has_promotion[pr_ty]);
    let cmd = Command::DoCommand { units: all.clone(), command: CommandType::COMMAND_PROMOTION, data1: pr, data2: -1, alt: false, confirmed: false };
    run(&mut g, &cmd).unwrap();
    assert!(g.units[adept].has_promotion[pr_ty]);
}

#[test]
fn unit_panel_exposes_muster_and_commission_actions_and_hud_summary() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 20);
    // Before Military State: Muster… is offered on the unit panel in a friendly city, no Commission.
    let units = g.army_units(a);
    let acts = view::units::actions(&Viewer::new(&g, H, false), &units);
    assert!(acts.iter().any(|j| j.get("army").and_then(Json::as_str) == Some("muster") && flag(j, "enabled")), "{acts:?}");
    assert!(!acts.iter().any(|j| matches!(j.get("army").and_then(Json::as_str), Some("commission" | "decommission"))));
    // Under Military State: Remove commission is offered on the commissioned army, and starting a
    // pool muster exposes End muster, Armies pool summary, and HUD muster_pool summary.
    adopt(&mut g);
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w, w] }).unwrap();
    let acts = view::units::actions(&Viewer::new(&g, H, false), &g.army_units(a));
    assert!(acts.iter().any(|j| j.get("army").and_then(Json::as_str) == Some("decommission") && flag(j, "enabled")));
    assert!(acts.iter().any(|j| j.get("army").and_then(Json::as_str) == Some("end_muster") && flag(j, "enabled")));
    let scr = screen(&g);
    let pool = scr.get("pool").expect("pool summary on Military screen");
    assert!(int(pool, "levy_percent") > 0, "{pool}");
    assert_eq!(arr(pool, "queue").len(), 1);
    let card_a = card(&g, a);
    assert_eq!(int(&card_a, "places"), 7);
    assert_eq!(int(&card_a, "commission_places"), g.player_commission_places(H) as i64);
    let summary = view::armies::pool_summary(&Viewer::new(&g, H, false));
    assert!(int(&summary, "levy_percent") > 0, "{summary}");
    // Muster dialog options carry standalone unit_turns and places.
    let m = view::armies::muster(&Viewer::new(&g, H, false), a).unwrap();
    let wo = arr(&m, "options").into_iter().find(|o| int(o, "type") == w.idx() as i64).unwrap();
    assert_eq!(int(&wo, "unit_turns"), g.army_muster_unit_turns(a, w) as i64);
    assert_eq!(int(&wo, "places"), 1);
}

#[test]
fn a_shared_archetype_can_be_chosen_for_one_soldier_without_spending_the_others_pick() {
    let (mut g, _, a) = game();
    let ids = g.army_units(a);
    let (first, second) = (ids[0], ids[1]);
    // Identical drafts guarantee an overlap without depending on a particular roll.
    g.units[second].ai_birthmark = g.units[first].ai_birthmark;
    let xp = g.py_get_experience_needed(1, H);
    for u in [first, second] {
        g.unit_set_experience(u, xp, -1);
        g.unit_test_promotion_ready(u);
    }
    let ready = |g: &Game, u| flag(&view::unit_json(&Viewer::new(g, H, false), u), "promo_ready");
    assert!(ready(&g, first) && ready(&g, second));
    let options = g.unit_promotion_options(second);
    assert_eq!(options.len(), 3);
    let group = g.units[first].group;
    for (u, choice) in [(first, options[0]), (second, options[1])] {
        let reply = view::units::group(&Viewer::new(&g, H, false), &[u]).unwrap();
        let action = arr(&reply, "actions").into_iter().find(|j| text(j, "kind") == "promotion" && int(j, "promotion") == choice.idx() as i64).unwrap();
        let cmd = Command::from_json(g.d, action.get("cmd").unwrap()).unwrap();
        run(&mut g, &cmd).unwrap();
        assert!(!ready(&g, u));
        assert!(g.units[u].has_promotion[choice]);
        assert_eq!(g.units[u].group, group);
        if u == first {
            assert!(ready(&g, second));
            assert_eq!(g.unit_promotion_options(second), options);
        }
    }
    assert!(!g.units[second].has_promotion[options[0]]);
}

#[test]
fn promotion_menu_ai_and_unit_card_agree_about_the_same_career() {
    let (mut g, _, a) = game();
    let u = g.army_units(a)[0];
    let d = g.d;
    g.unit_set_experience(u, 17, -1);
    g.unit_test_promotion_ready(u);
    let mut picks = Vec::new();
    for label in ["archetype", "specialty"] {
        let v = Viewer::new(&g, H, false);
        let actions = view::units::actions(&v, &[u]);
        assert!(flag(&view::unit_json(&v, u), "promo_ready"));
        let offers: Vec<_> = actions.iter().filter(|a| a.get("kind").and_then(Json::as_str) == Some("promotion")).collect();
        assert_eq!(offers.len(), 3, "{label}");
        let chosen = ffh_ai::units::best_promotion(&g, u).unwrap();
        assert!(offers.iter().all(|o| o.get("training").and_then(Json::as_str) == Some(label)));
        assert!(offers.iter().any(|o| o.get("promotion").and_then(Json::as_i64) == Some(chosen.idx() as i64)));
        for &p in &g.unit_training_options(u) {
            let help = view::help::promotion::effects(d, p);
            assert!(!help.contains("TXT_KEY_"),"{help}");
            assert_eq!(help.contains("Each level"), label == "archetype");
        }
        g.unit_promote(u, Some(chosen), None);
        picks.push(chosen);
    }
    let v = Viewer::new(&g, H, false);
    let unit = view::units::unit_details(&v,u);
    assert!(!flag(&unit, "promo_ready"));
    let career = unit.get("career").unwrap();
    assert_eq!(career.get("primary").and_then(Json::as_i64), Some(picks[0].idx() as i64));
    assert_eq!(career.get("secondary").and_then(Json::as_i64), Some(picks[1].idx() as i64));
    assert!(career.get("growth").and_then(Json::as_str).unwrap().contains('%'));
    assert!(ffh_ai::units::best_promotion(&g, u).is_none());
}
