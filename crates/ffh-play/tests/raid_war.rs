//! The raid war as the human sees and commands it (docs/RAIDS.md, 13.14; the protocol in
//! docs/HUMAN.md, "Raid wars"): Foreign affairs' `Declare a raid` and its question, the relation
//! and its state line, `Declare war` in a raid war, the trade screen's peace, the end-turn
//! question when the cap would be crossed (on every path: the command forced or not, as the
//! button and the keys send it), the question of an order onto a city of the other side and the
//! war it declares, Pillage and Bombard offered with the war they declare and their question,
//! the orders still refused, the messages; on the staged saves (`stage raid-war|
//! raid-war-on|raid-war-over|raid-war-raided|raid-war-quiet`). Each text exactly as the player
//! reads it, and none restating the keyword's reminder.

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdErr, CmdOk, Command, Confirm, EngageBy};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::view::{self, Viewer};
use ffh_play::{Json, Session, SessionOptions};

/// The staged save `kind`, loaded, with the stage's reply.
fn staged(kind: &str) -> (Session, Json) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("ffh-raid-war-{kind}-{}-{n}", std::process::id()));
    let fixture = ffh_play::stage::raid_war(&root, kind).unwrap();
    let (bytes, sidecar) = ffh_play::save::read_bundle(std::path::Path::new(&fixture.req::<String>("save").unwrap())).unwrap();
    let s = Session::load(&bytes, sidecar.as_ref(), Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    (s, fixture)
}

fn text<'a>(j: &'a Json, key: &str) -> &'a str {
    j.get(key).and_then(Json::as_str).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn strs(j: &Json, key: &str) -> Vec<String> {
    j.get(key).and_then(Json::as_arr).unwrap_or_else(|| panic!("`{key}` in {j}")).iter().map(|l| l.as_str().unwrap().to_string()).collect()
}

/// Foreign affairs' row of player `p`.
fn row(s: &Session, p: PlayerId) -> Json {
    let j = view::player::players(&Viewer::new(&s.g, s.human, false));
    j.get("players").and_then(Json::as_arr).unwrap().iter().find(|r| r.get("id") == Some(&Json::from(p))).cloned().unwrap()
}

fn the(s: &Session, t: TeamId) -> String {
    view::raid_war::the(&s.g, t)
}

fn teams(s: &Session, st: &Json) -> (TeamId, TeamId, PlayerId) {
    let rival: PlayerId = st.req("rival").unwrap();
    (s.g.players[s.human].team, s.g.players[rival].team, rival)
}

/// The units of the stage's army `i` (three each, in order).
fn army_units(st: &Json, i: usize) -> Vec<UnitId> {
    let all: Vec<UnitId> = st.req("units").unwrap();
    all[i * 3..i * 3 + 3].to_vec()
}

fn messages(s: &Session) -> Vec<String> {
    s.messages().iter().map(|m| m.text.clone()).collect()
}

/// The keyword's fragments and reminder sentences: no text but the declaration's question
/// restates them (tests/keywords.rs lists the fragments).
fn restates(g: &ffh_core::game::Game, t: &str) -> bool {
    let k = g.d.t::<KeywordType>("KEYWORD_RAID_WAR");
    let reminder = view::keywords::reminder(g.d, k).to_lowercase();
    let lower = t.to_lowercase();
    let sentences = reminder.lines().flat_map(|l| l.split(". ")).map(|s| s.trim_end_matches('.').to_string()).filter(|s| s.len() > 20);
    let fragments = ["a limited border conflict", "escalates to full war", "pillages its land", "no war weariness", "10-turn truce"].map(String::from);
    sentences.chain(fragments).any(|f| lower.contains(&f))
}

#[test]
fn the_reminder_holds_the_defines_numbers() {
    let d = ffh_data::global();
    let r = view::keywords::reminder(d, d.t::<KeywordType>("KEYWORD_RAID_WAR"));
    let df = &d.defines;
    assert!(r.contains(&format!("more than {} squads in its territory", df.raid_war_squads)), "{r}");
    assert!(r.contains("Escalates to full war"), "{r}");
    assert!(r.contains(&format!("after {} turns with no squads", df.raid_war_quiet_turns)), "{r}");
    assert!(r.contains(&format!("{}-turn truce", df.raid_war_truce_turns)), "{r}");
    assert!(r.ends_with(&format!("Declaring without a Casus Belli grants the defender one until {} turns after the raid war ends.", df.casus_belli_raid_turns)), "{r}");
    assert_eq!(view::keywords::name(d, d.t::<KeywordType>("KEYWORD_RAID_WAR")), "Raid war");
}

#[test]
fn a_raid_is_declared_from_foreign_affairs_with_its_rules_and_cascade() {
    let (mut s, st) = staged("raid-war");
    let (us, them, rival) = teams(&s, &st);
    let r = row(&s, rival);
    assert_eq!(r.get("war").and_then(Json::as_bool), Some(false));
    assert_eq!(r.get("raid_war"), Some(&Json::Null));
    let raid = r.get("raid_declare").unwrap();
    assert_eq!(raid.get("enabled").and_then(Json::as_bool), Some(true), "{raid}");
    assert_eq!(raid.get("why"), Some(&Json::Null));
    // The head line only: the rule is the keyword's reminder, in its own box.
    assert_eq!(strs(raid, "lines"), vec![format!("Raid war on {}.", the(&s, them))]);
    for t in strs(raid, "lines") {
        assert!(!restates(&s.g, &t), "{t}");
    }
    // A duel: nobody else is drawn in.
    assert_eq!(raid.get("drawn"), Some(&Json::Null));
    assert_eq!(raid.get("pacts").and_then(Json::as_str), Some("Their defensive pact partners may join them, as raid wars."));
    let keys: Vec<&str> = raid.get("reminders").and_then(Json::as_arr).unwrap().iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_RAID_WAR"]);
    // Declared: a raid war, the human the raider, the message to both.
    match s.execute(&Command::DeclareRaid { team: them }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("declare_raid -> {other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them) && s.g.teams[us].at_war[them]);
    let line = format!("The {} declared a raid war on the {}.", s.g.raid_war_team_name(us), s.g.raid_war_team_name(them));
    assert!(messages(&s).contains(&line), "{:?}", messages(&s));
    let r = row(&s, rival);
    assert_eq!(r.get("war").and_then(Json::as_bool), Some(true));
    assert_eq!(r.get("raid_declare"), Some(&Json::Null));
    let rel = r.get("raid_war").unwrap();
    assert_eq!(text(rel, "side"), "raider");
    assert_eq!(text(rel, "label"), "Raid war");
    assert_eq!(text(rel, "text"), format!("Raid war · squads on their land 0 of {0} · theirs on yours 0 of {0} · quiet turns 0 of {1}", s.g.d.defines.raid_war_squads, s.g.d.defines.raid_war_quiet_turns));
    // Declare war stays offered: it turns the raid war into a war.
    assert_eq!(r.get("can_declare_war").and_then(Json::as_bool), Some(true));
    assert_eq!(text(&r, "war_escalates"), format!("The raid war on {} becomes a war.", the(&s, them)));
    // A second raid is refused with the reason.
    match s.execute(&Command::DeclareRaid { team: them }) {
        Err(CmdErr::Cannot(why)) => assert!(why.starts_with("At war with ") && why.ends_with(" already."), "{why}"),
        other => panic!("{other:?}"),
    }
    // The command's protocol form.
    let j = Json::parse(&format!(r#"{{"c":"declare_raid","team":{}}}"#, them.0)).unwrap();
    assert_eq!(Command::from_json(s.g.d, &j), Ok(Command::DeclareRaid { team: them }));
    for t in [text(rel, "text"), text(&r, "war_escalates")] {
        assert!(!restates(&s.g, t), "{t}");
    }
}

#[test]
fn the_row_counts_the_squads_and_the_trade_screen_names_the_peace() {
    let (s, st) = staged("raid-war-on");
    let (_, _, rival) = teams(&s, &st);
    let d = &s.g.d.defines;
    let rel = row(&s, rival).get("raid_war").unwrap().clone();
    assert_eq!(text(&rel, "state"), format!("squads on their land 2 of {0} · theirs on yours 0 of {0} · quiet turns 0 of {1}", d.raid_war_squads, d.raid_war_quiet_turns));
    assert_eq!(rel.get("over").and_then(Json::as_bool), Some(false));
    // Peace in a raid war is an ordinary treaty, named for it (once they talk: a leader at war
    // refuses to for some turns, as in a war).
    let t = view::diplo::trade(&Viewer::new(&s.g, s.human, false), rival).unwrap();
    assert!(t.get("raid_war").is_some_and(|r| *r != Json::Null), "{t}");
    let items: Vec<Json> = ["we_give", "they_give"].iter().flat_map(|k| t.get(k).and_then(Json::as_arr).unwrap().to_vec()).collect();
    let labels: Vec<&str> = items.iter().filter(|i| i.get("item") == Some(&Json::idx(TradeableItem::TRADE_PEACE_TREATY))).map(|i| text(i, "label")).collect();
    assert_eq!(labels, ["Peace (ends the raid war)", "Peace (ends the raid war)"]);
    assert!(!restates(&s.g, labels[0]));
    // Two squads: ending the turn asks nothing of the cap.
    assert!(s.pending().raid_cap.is_empty());
}

/// A Raiders leader's side may have more squads abroad; the other side's limit stays.
#[test]
fn a_raiders_leader_sees_its_own_limit_and_the_rivals() {
    let (mut s, st) = staged("raid-war-over");
    let (us, _, rival) = teams(&s, &st);
    let raiders = s.g.d.t::<TraitType>("TRAIT_RAIDERS");
    assert!(!s.pending().raid_cap.is_empty());
    let h = s.human;
    s.g.player_set_has_trait(h, raiders, true);
    let cap = s.g.team_raid_war_squads(us);
    assert_eq!(cap, s.g.d.defines.raid_war_squads + s.g.d.traits[raiders].raid_war_squads);
    let rel = row(&s, rival).get("raid_war").unwrap().clone();
    let state = format!("squads on their land 3 of {cap} · theirs on yours 0 of {} ·", s.g.d.defines.raid_war_squads);
    assert!(text(&rel, "state").starts_with(&state), "{rel}");
    assert_eq!(rel.get("over").and_then(Json::as_bool), Some(false));
    assert!(s.pending().raid_cap.is_empty(), "three squads are in the limit");
}

#[test]
fn ending_the_turn_over_the_cap_asks_first_on_every_path() {
    let (mut s, st) = staged("raid-war-over");
    let (us, them, rival) = teams(&s, &st);
    let cap = s.g.d.defines.raid_war_squads;
    let line = format!("Ending the turn declares war on {}: 3 squads on their land (a raid allows {cap}).", the(&s, them));
    assert_eq!(s.pending().raid_cap, vec![line.clone()]);
    assert_eq!(row(&s, rival).get("raid_war").unwrap().get("over").and_then(Json::as_bool), Some(true));
    assert!(!restates(&s.g, &line));
    // The button and Enter send `end_turn` (the gate first: units wait for orders), then forced
    // once the gate is answered; Shift+Enter sends it forced: each asks.
    match s.execute(&Command::EndTurn { force: false, declare_war: false }) {
        Ok(CmdOk::NeedsConfirm(Confirm::EndTurn { .. } | Confirm::RaidCap { .. })) => {}
        other => panic!("end_turn -> {other:?}"),
    }
    for j in [r#"{"c":"end_turn","force":true}"#, r#"{"c":"end_turn","force":true,"declare_war":false}"#] {
        let cmd = Command::from_json(s.g.d, &Json::parse(j).unwrap()).unwrap();
        match s.execute(&cmd) {
            Ok(CmdOk::NeedsConfirm(Confirm::RaidCap { wars, lines, standing })) => {
                assert_eq!(wars, vec![(them, 3)]);
                assert_eq!(lines, vec![line.clone()]);
                // The raider holds no casus belli (docs/RAIDS.md, section 14).
                assert_eq!(standing, vec!["No casus belli: war weariness 100%.".to_string(), "Their defensive pact partners may join them.".to_string()]);
                let c = Confirm::RaidCap { wars, lines, standing }.to_json();
                assert_eq!(text(&c, "kind"), "raid_cap");
            }
            other => panic!("{j} -> {other:?}"),
        }
        assert!(s.g.team_in_raid_war(us, them), "nothing changed");
    }
    // Yes: the turn ends, and the rules make it a war at the turn's end.
    let yes = Command::from_json(s.g.d, &Json::parse(r#"{"c":"end_turn","force":true,"declare_war":true}"#).unwrap()).unwrap();
    assert_eq!(yes, Command::EndTurn { force: true, declare_war: true });
    match s.execute(&yes) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    s.advance(&mut |_| {});
    assert!(s.g.team_at_full_war(us, them));
    let msg = format!("The {} have 3 squads on the land of the {} (a raid allows {cap}). The raid war is now a war.", s.g.raid_war_team_name(us), s.g.raid_war_team_name(them));
    assert!(messages(&s).contains(&msg), "{:?}", messages(&s));
}

#[test]
fn an_order_onto_a_city_of_the_raid_war_asks_then_declares_war_and_goes_on() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    let city: CityId = st.req("city").unwrap();
    let (cx, cy): (i32, i32) = (st.req("cx").unwrap(), st.req("cy").unwrap());
    let armies: Vec<ArmyId> = st.req("armies").unwrap();
    let want = format!("Attacking {} declares war on {}. A raid attacks no city.", view::city_name(&s.g, city), the(&s, them));
    assert!(!restates(&s.g, &want));
    let units: Vec<UnitId> = army_units(&st, 1);
    // A move, a go-to mission and an attack each ask.
    let asks = |s: &mut Session, cmd: Command| match s.execute(&cmd) {
        Ok(CmdOk::NeedsConfirm(Confirm::RaidCity { team, city: c, text: t, standing })) => {
            assert_eq!((team, c), (them, city));
            assert_eq!(t, want);
            assert_eq!(standing, vec!["No casus belli: war weariness 100%.".to_string(), "Their defensive pact partners may join them.".to_string()]);
            let j = Confirm::RaidCity { team, city: c, text: t, standing }.to_json();
            assert_eq!(text(&j, "kind"), "raid_city");
        }
        other => panic!("{cmd:?} -> {other:?}"),
    };
    asks(&mut s, Command::Move { units: units.clone(), x: cx, y: cy, append: false, declare_war: None, confirm_end_siege: false });
    asks(&mut s, Command::Mission { units: units.clone(), mission: MissionType::MISSION_MOVE_TO, data1: cx, data2: cy, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    asks(&mut s, Command::Engage { by: EngageBy::Army(armies[1]), to: (cx, cy), squad: None, declare_war: None });
    // No: nothing.
    match s.execute(&Command::Move { units: units.clone(), x: cx, y: cy, append: false, declare_war: Some(false), confirm_end_siege: false }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them));
    // Yes to the attack: a war, and the battle is fought.
    match s.execute(&Command::Engage { by: EngageBy::Army(armies[1]), to: (cx, cy), squad: None, declare_war: Some(true) }) {
        Ok(CmdOk::Applied { battle, .. }) => assert!(battle.is_some(), "no battle"),
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_at_full_war(us, them));
}

#[test]
fn a_move_onto_the_city_declares_war_and_the_units_go() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    let (cx, cy): (i32, i32) = (st.req("cx").unwrap(), st.req("cy").unwrap());
    let units: Vec<UnitId> = army_units(&st, 1);
    let before: Vec<(i32, i32, i32)> = units.iter().map(|&u| (s.g.units[u].x, s.g.units[u].y, s.g.units[u].damage)).collect();
    match s.execute(&Command::Move { units: units.clone(), x: cx, y: cy, append: false, declare_war: Some(true), confirm_end_siege: false }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_at_full_war(us, them));
    // The order went on: the units fought (moved, hurt or killed) or the guard did.
    let after: Vec<Option<(i32, i32, i32)>> = units.iter().map(|&u| s.g.units.get(u).map(|x| (x.x, x.y, x.damage))).collect();
    let guard: UnitId = st.req("guard").unwrap();
    assert!(after.iter().zip(&before).any(|(a, b)| *a != Some(*b)) || !s.g.units.contains(guard) || s.g.units[guard].damage > 0, "nothing happened");
}

/// The `mission` command of `m` (no data) for `units`, answering the raid war's question with
/// `declare_war`.
fn mission(units: &[UnitId], m: MissionType, declare_war: Option<bool>) -> Command {
    Command::Mission { units: units.to_vec(), mission: m, data1: -1, data2: -1, flags: 0, append: false, declare_war, confirm_end_siege: false }
}

/// The group action of mission `m` for `units`.
fn mission_action(s: &Session, units: &[UnitId], m: MissionType) -> Option<Json> {
    let j = view::units::group(&Viewer::new(&s.g, s.human, false), units).unwrap();
    j.get("actions").and_then(Json::as_arr).unwrap().iter().find(|a| a.get("mission") == Some(&Json::idx(m))).cloned()
}

/// The stage's plot of army `i`.
fn army_plot(s: &Session, st: &Json, i: usize) -> PlotIdx {
    let at = st.get("at").and_then(Json::as_arr).unwrap()[i].as_arr().unwrap();
    s.g.map.plot_xy(at[0].as_i64().unwrap() as i32, at[1].as_i64().unwrap() as i32).unwrap()
}

#[test]
fn pillage_and_bombard_are_offered_saying_they_declare_war() {
    let (s, st) = staged("raid-war-on");
    let (_, them, _) = teams(&s, &st);
    let units: Vec<UnitId> = army_units(&st, 0);
    let line = format!("Declares war on {}.", the(&s, them));
    assert!(!restates(&s.g, &line));
    for m in [MissionType::MISSION_PILLAGE, MissionType::MISSION_BOMBARD] {
        let a = mission_action(&s, &units, m).unwrap_or_else(|| panic!("the {m:?} action"));
        assert_eq!(a.get("enabled").and_then(Json::as_bool), Some(true), "{a}");
        assert_eq!(text(&a, "help"), line);
        assert_eq!(a.get("war"), Some(&Json::from(them)));
        assert_eq!(a.get("why"), None, "{a}");
    }
    // On fields without a road (the second army, on a cottage): the fields' reason, as in a war.
    let pillage = mission_action(&s, &army_units(&st, 1), MissionType::MISSION_PILLAGE).expect("the pillage action on fields");
    assert_eq!(pillage.get("enabled").and_then(Json::as_bool), Some(false));
    assert_eq!(text(&pillage, "why"), "Fields are raided, not pillaged.");
}

#[test]
fn a_pillage_asks_then_declares_war_and_pillages() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    let units: Vec<UnitId> = army_units(&st, 0);
    let plot = army_plot(&s, &st, 0);
    assert!(s.g.map.plots[plot].route_type.is_some(), "the stage's road");
    let want = format!("Pillaging here declares war on {}. A raid pillages nothing.", the(&s, them));
    assert!(!restates(&s.g, &want));
    match s.execute(&mission(&units, MissionType::MISSION_PILLAGE, None)) {
        Ok(CmdOk::NeedsConfirm(Confirm::RaidPillage { team, text: t, standing })) => {
            assert_eq!(team, them);
            assert_eq!(t, want);
            assert_eq!(standing, vec!["No casus belli: war weariness 100%.".to_string(), "Their defensive pact partners may join them.".to_string()]);
            let j = Confirm::RaidPillage { team, text: t, standing }.to_json();
            assert_eq!(text(&j, "kind"), "raid_pillage");
        }
        other => panic!("pillage -> {other:?}"),
    }
    // The protocol form of the answer.
    let ids = units.iter().map(|u| u.0.to_string()).collect::<Vec<_>>().join(",");
    let j = Json::parse(&format!(r#"{{"c":"mission","units":[{ids}],"mission":"MISSION_PILLAGE","declare_war":true}}"#)).unwrap();
    assert_eq!(Command::from_json(s.g.d, &j), Ok(mission(&units, MissionType::MISSION_PILLAGE, Some(true))));
    // No: nothing.
    match s.execute(&mission(&units, MissionType::MISSION_PILLAGE, Some(false))) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them));
    assert!(s.g.map.plots[plot].route_type.is_some());
    // Yes: a war, and the road is pillaged (the mine is fields).
    match s.execute(&mission(&units, MissionType::MISSION_PILLAGE, Some(true))) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_at_full_war(us, them));
    assert_eq!(s.g.map.plots[plot].route_type, None);
}

#[test]
fn no_question_where_the_raid_war_is_not_all_that_refuses() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    // Fields without a road: the ordinary refusal, no question, no war.
    match s.execute(&mission(&army_units(&st, 1), MissionType::MISSION_PILLAGE, Some(true))) {
        Err(CmdErr::Cannot(why)) => assert_eq!(why, "Fields are raided, not pillaged."),
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them));
    // No moves left: no question either.
    let units: Vec<UnitId> = army_units(&st, 0);
    for &u in &units {
        let full = s.g.unit_max_moves(u);
        s.g.units[u].moves = full;
    }
    for m in [MissionType::MISSION_PILLAGE, MissionType::MISSION_BOMBARD] {
        // The reason told is the moves, not the raid war: with moves the order asks. (The
        // command's refusal explains the selection's first unit, which for the Bombard is an
        // Axeman that does not bombard; the action's reason below is the Catapult's.)
        match s.execute(&mission(&units, m, Some(true))) {
            Err(CmdErr::Cannot(why)) => assert!(m == MissionType::MISSION_BOMBARD || why.ends_with("has no moves left."), "{m:?}: {why}"),
            other => panic!("{m:?} -> {other:?}"),
        }
        assert!(s.g.team_in_raid_war(us, them), "{m:?}");
        let a = mission_action(&s, &units, m).unwrap_or_else(|| panic!("the {m:?} action"));
        assert_eq!(a.get("enabled").and_then(Json::as_bool), Some(false), "{a}");
        assert!(text(&a, "why").ends_with("has no moves left."), "{a}");
        assert_eq!(a.get("war"), None, "{a}");
    }
}

#[test]
fn a_refused_declaration_is_the_refusal() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    s.g.teams[us].force_peace[them] = true;
    let r = s.g.team_declare_war_refusal(us, them).expect("refused");
    let why = view::reasons::war_refusal_text(&s.g, us, them, r);
    let units: Vec<UnitId> = army_units(&st, 0);
    for m in [MissionType::MISSION_PILLAGE, MissionType::MISSION_BOMBARD] {
        let a = mission_action(&s, &units, m).unwrap_or_else(|| panic!("the {m:?} action"));
        assert_eq!(a.get("enabled").and_then(Json::as_bool), Some(false));
        assert_eq!(text(&a, "why"), why);
        for answer in [None, Some(true)] {
            match s.execute(&mission(&units, m, answer)) {
                Err(CmdErr::Cannot(w)) => assert_eq!(w, why),
                other => panic!("{m:?} -> {other:?}"),
            }
        }
        assert!(s.g.team_in_raid_war(us, them));
    }
}

#[test]
fn a_bombard_asks_then_declares_war_and_bombards() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    let city: CityId = st.req("city").unwrap();
    let units: Vec<UnitId> = army_units(&st, 0);
    let cat = units[2];
    let want = format!("Bombarding {} declares war on {}. A raid attacks no city.", view::city_name(&s.g, city), the(&s, them));
    assert!(!restates(&s.g, &want));
    match s.execute(&mission(&units, MissionType::MISSION_BOMBARD, None)) {
        Ok(CmdOk::NeedsConfirm(Confirm::RaidCity { team, city: c, text: t, .. })) => {
            assert_eq!((team, c), (them, city));
            assert_eq!(t, want);
        }
        other => panic!("bombard -> {other:?}"),
    }
    match s.execute(&mission(&units, MissionType::MISSION_BOMBARD, Some(false))) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them));
    assert_eq!(s.g.units[cat].attacks_made, 0);
    match s.execute(&mission(&units, MissionType::MISSION_BOMBARD, Some(true))) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_at_full_war(us, them));
    assert!(s.g.units[cat].made_attack && s.g.units[cat].attacks_made == 1, "the catapult bombarded");
}

#[test]
fn a_go_to_with_the_answer_is_the_move() {
    let (mut s, st) = staged("raid-war-on");
    let (us, them, _) = teams(&s, &st);
    let (cx, cy): (i32, i32) = (st.req("cx").unwrap(), st.req("cy").unwrap());
    let units: Vec<UnitId> = army_units(&st, 1);
    let go = |declare_war| Command::Mission { units: units.clone(), mission: MissionType::MISSION_MOVE_TO, data1: cx, data2: cy, flags: 0, append: false, declare_war, confirm_end_siege: false };
    match s.execute(&go(Some(false))) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them));
    match s.execute(&go(Some(true))) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_at_full_war(us, them));
}

#[test]
fn a_raid_declared_on_the_human_reaches_it_with_its_leader_and_the_row() {
    let (s, st) = staged("raid-war-raided");
    let (us, them, rival) = teams(&s, &st);
    let line = format!("The {} declared a raid war on the {}.", s.g.raid_war_team_name(them), s.g.raid_war_team_name(us));
    assert!(messages(&s).contains(&line), "{:?}", messages(&s));
    // The leader's declaration (the moment a war declared on you opens).
    assert!(s.message_store().moments_total() >= 1);
    let rel = row(&s, rival).get("raid_war").unwrap().clone();
    assert_eq!(text(&rel, "side"), "raided");
    let d = &s.g.d.defines;
    assert_eq!(text(&rel, "state"), format!("squads on their land 0 of {0} · theirs on yours 2 of {0} · quiet turns 0 of {1}", d.raid_war_squads, d.raid_war_quiet_turns));
    let brief = view::players_brief(&Viewer::new(&s.g, s.human, false));
    let me = brief.as_arr().unwrap().iter().find(|r| r.get("id") == Some(&Json::from(rival))).unwrap().clone();
    assert_eq!(me.get("raid_war").and_then(Json::as_bool), Some(true));
    assert_eq!(me.get("war").and_then(Json::as_bool), Some(true));
}

#[test]
fn the_quiet_end_says_the_truce_and_the_row_reads_peace() {
    let (s, st) = staged("raid-war-quiet");
    let (us, them, rival) = teams(&s, &st);
    let (a, b) = (s.g.raid_war_team_name(us), s.g.raid_war_team_name(them));
    let d = &s.g.d.defines;
    let end = format!("The raid war between the {a} and the {b} ends: no squad on the other's land and no patrol off its ports for {} turns. Truce for {} turns.", d.raid_war_quiet_turns, d.raid_war_truce_turns);
    let ms = messages(&s);
    assert!(ms.contains(&end), "{ms:?}");
    // Told once: the quiet end's line alone, not the treaty's too.
    assert_eq!(ms.iter().filter(|m| **m == end || **m == format!("The {a} and the {b} ended their raid war.")).count(), 1, "{ms:?}");
    let r = row(&s, rival);
    assert_eq!(r.get("war").and_then(Json::as_bool), Some(false));
    assert_eq!(r.get("raid_war"), Some(&Json::Null));
    let until = s.g.teams[us].truce_until[them];
    assert_eq!(r.get("truce_until").and_then(Json::as_i64), Some(until as i64));
    let raid = r.get("raid_declare").unwrap();
    assert_eq!(raid.get("enabled").and_then(Json::as_bool), Some(false));
    let why = text(raid, "why");
    assert!(why.starts_with("A truce with ") && why.ends_with(&format!(" holds until turn {until}.")), "{why}");
}

#[test]
fn the_cascade_draws_the_targets_vassal_in_as_a_raid_war_and_the_war_escalates_it() {
    let (mut s, st) = staged("raid-war");
    let (us, them, rival) = teams(&s, &st);
    // A vassal of the rival's, met by both.
    let g = &mut s.g;
    let civ = g.player_get_civilization_type(rival).unwrap();
    let leader = ffh_core::ffh::cards::sundering::faction_leader(g, civ, &[]).expect("a free leader");
    let v = g.add_player(leader, civ);
    let site = g.map.plot_ids().find(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].owner.is_none() && g.map.plots[q].units.is_empty() && g.player_can_found(v, g.map.xy(q).0, g.map.xy(q).1, false)).expect("a site");
    let (x, y) = g.map.xy(site);
    g.player_init_city(v, x, y, true, true);
    let vt = g.players[v].team;
    g.team_meet(us, vt, false);
    g.team_meet(them, vt, false);
    g.team_assign_vassal(them, vt, false);
    assert!(g.teams[vt].vassal[them]);
    let label = format!("the {}", g.player_get_civilization_short_description(v));
    let label = if g.setup.players[v.idx()].civ_description.is_empty() || g.setup.players[v.idx()].civ_description == g.player_get_civilization_short_description(v) { label } else { g.setup.players[v.idx()].civ_description.clone() };
    let raid = row(&s, rival).get("raid_declare").unwrap().clone();
    assert_eq!(text(&raid, "drawn"), format!("Drawn in, as raid wars: {label}."));
    match s.execute(&Command::DeclareRaid { team: them }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_in_raid_war(us, them) && s.g.team_in_raid_war(us, vt), "the vassal enters as a raid war");
    // Declaring war on the rival now escalates both pairs: the war's preview names the vassal.
    let r = row(&s, rival);
    let against: Vec<&str> = r.get("war_against").and_then(Json::as_arr).unwrap().iter().filter_map(Json::as_str).collect();
    assert_eq!(against, [label.as_str()]);
    match s.execute(&Command::DeclareWar { team: them }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert!(s.g.team_at_full_war(us, them) && s.g.team_at_full_war(us, vt));
}
