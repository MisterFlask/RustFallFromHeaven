//! Casus belli as the human sees it (docs/RAIDS.md, section 14; docs/HUMAN.md, "Casus belli"):
//! Foreign affairs' row (the casus belli either way, the standing of a war of conquest), the war
//! question's lines and who joins, the raid declaration's lines, the line of a war declared on
//! the human, the text view, the keyword's reminder; on the staged saves (`stage casus-belli-*`,
//! `raid-war*`). Each text exactly as the player reads it, and none restating a keyword's
//! reminder.

use std::collections::BTreeSet;
use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::Query;
use ffh_play::view::{self, Viewer};
use ffh_play::{Json, Session, SessionOptions};

/// The staged save `kind` (a `casus-belli-*` or a `raid-war*` stage), loaded, with the stage's
/// reply.
fn staged(kind: &str) -> (Session, Json) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("ffh-casus-belli-{kind}-{}-{n}", std::process::id()));
    let fixture = if kind.starts_with("raid-war") { ffh_play::stage::raid_war(&root, kind) } else { ffh_play::stage::casus_belli(&root, kind) }.unwrap();
    let (bytes, sidecar) = ffh_play::save::read_bundle(std::path::Path::new(&fixture.req::<String>("save").unwrap())).unwrap();
    let s = Session::load(&bytes, sidecar.as_ref(), Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    (s, fixture)
}

fn rival(s: &Session, st: &Json) -> (PlayerId, TeamId, TeamId) {
    let rival: PlayerId = st.req("rival").unwrap();
    (rival, s.g.players[s.human].team, s.g.players[rival].team)
}

/// Foreign affairs' row of player `p`.
fn row(s: &Session, p: PlayerId) -> Json {
    let j = view::player::players(&Viewer::new(&s.g, s.human, false));
    j.get("players").and_then(Json::as_arr).unwrap().iter().find(|r| r.get("id") == Some(&Json::from(p))).cloned().unwrap()
}

/// The `view`'s brief entry of player `p`.
fn brief(s: &Session, p: PlayerId) -> Json {
    let j = view::players_brief(&Viewer::new(&s.g, s.human, false));
    j.as_arr().unwrap().iter().find(|r| r.get("id") == Some(&Json::from(p))).cloned().unwrap()
}

fn strs(j: &Json, key: &str) -> Vec<String> {
    j.get(key).and_then(Json::as_arr).unwrap_or_else(|| panic!("`{key}` in {j}")).iter().map(|l| l.as_str().unwrap().to_string()).collect()
}

fn text_at<'a>(j: &'a Json, path: &[&str]) -> &'a str {
    let mut at = j;
    for k in path {
        at = at.get(k).unwrap_or_else(|| panic!("`{k}` in {at}"));
    }
    at.as_str().unwrap_or_else(|| panic!("{path:?}: {at}"))
}

/// Every keyword's reminder sentences and the fragments of the two keywords these lines sit
/// beside (tests/keywords.rs lists them all): no line here may hold one.
fn restates(g: &ffh_core::game::Game, t: &str) -> Option<String> {
    let lower = t.to_lowercase();
    let mut bad: Vec<String> = Vec::new();
    for k in g.d.keywords.keys() {
        let r = view::keywords::reminder(g.d, k).to_lowercase();
        for line in r.lines() {
            bad.extend(line.split(". ").map(|s| s.trim_end_matches('.').to_string()).filter(|s| s.len() > 20));
        }
    }
    bad.extend(["a limited border conflict", "escalates to full war", "pillages its trading post", "no war weariness", "10-turn truce"].map(String::from));
    bad.extend(["a justified cause for war", "your defensive pacts stay intact", "pact partners do not join", "defending side always has"].map(String::from));
    bad.into_iter().find(|f| lower.contains(f.as_str()))
}

fn check_lines(g: &ffh_core::game::Game, lines: &[String]) {
    for l in lines {
        assert!(restates(g, l).is_none(), "{l:?} restates a reminder: {:?}", restates(g, l));
    }
}

fn view_against(s: &Session, us: TeamId, them: TeamId) -> BTreeSet<TeamId> {
    view::player::war_parties(&s.g, us, them, None, ffh_core::raid_war::WarKind::War).0.into_iter().collect()
}

#[test]
fn the_reminder_holds_the_defines_numbers() {
    let d = ffh_data::global();
    let k = d.t::<KeywordType>(view::casus_belli::KEYWORD);
    assert_eq!(view::keywords::name(d, k), "Casus belli");
    let r = view::keywords::reminder(d, k);
    let pct = d.defines.war_weariness_justified_percent;
    assert_eq!(
        r,
        format!(
            "A justified cause for war against a civilization.\nWith Casus Belli: {pct}% war weariness, your defensive pacts stay intact, and the target's pact partners do not join.\nWithout Casus Belli: full war weariness, your defensive pacts break, and the target's pact partners join.\nThe defending side always has {pct}% war weariness."
        )
    );
}

#[test]
fn the_raided_human_holds_a_casus_belli_and_the_raider_sees_theirs() {
    let (s, st) = staged("casus-belli-raided");
    let (p, _, _) = rival(&s, &st);
    let r = row(&s, p);
    let cb = r.get("casus_belli").unwrap();
    assert_eq!(text_at(cb, &["ours", "text"]), "Casus belli: raided (while the raid war lasts)");
    assert_eq!(text_at(cb, &["ours", "cause"]), "raided");
    assert_eq!(cb.get("ours").unwrap().get("until"), Some(&Json::Null));
    assert_eq!(cb.get("theirs"), Some(&Json::Null));
    let keys: Vec<&str> = cb.get("reminders").and_then(Json::as_arr).unwrap().iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_CASUS_BELLI"]);
    assert_eq!(r.get("standing"), Some(&Json::Null), "a raid war has no standing");
    check_lines(&s.g, &[text_at(cb, &["ours", "text"]).to_string()]);

    let (mut s, st) = staged("casus-belli-raider");
    let (p, us, them) = rival(&s, &st);
    let cb = row(&s, p).get("casus_belli").cloned().unwrap();
    assert_eq!(cb.get("ours"), Some(&Json::Null));
    assert_eq!(text_at(&cb, &["theirs", "text"]), "Their casus belli: raided (while the raid war lasts)");
    // After the raid war's peace: until a turn.
    s.g.team_make_peace(us, them, false);
    let until = s.g.game_turn() + s.g.d.defines.casus_belli_raid_turns;
    let cb = row(&s, p).get("casus_belli").cloned().unwrap();
    assert_eq!(text_at(&cb, &["theirs", "text"]), format!("Their casus belli: raided (until turn {until})"));
    assert_eq!(cb.get("theirs").unwrap().get("until"), Some(&Json::from(until)));
}

#[test]
fn the_war_question_says_the_casus_belli_and_the_pacts() {
    // Raided: justified; the pacts line is the same whatever the rival holds.
    let (s, st) = staged("casus-belli-raided");
    let (p, us, them) = rival(&s, &st);
    let lines = strs(&row(&s, p), "declare_standing");
    assert_eq!(lines, ["Casus belli (raided): war weariness 50%.", "Their defensive pacts do not apply."]);
    check_lines(&s.g, &lines);
    // No pact partner is named: who joins is the vassal rules' only.
    let partner: TeamId = st.req("partner_team").unwrap();
    assert!(!view_against(&s, us, them).contains(&partner));
    assert_eq!(row(&s, p).get("war_against").and_then(Json::as_arr).map(|a| a.len()), Some(0));

    // The raider holding a pact: unprovoked, the partners' line, its pacts end.
    let (s, st) = staged("casus-belli-raider");
    let (p, us, them) = rival(&s, &st);
    let lines = strs(&row(&s, p), "declare_standing");
    assert_eq!(lines, ["No casus belli: war weariness 100%.", "Their defensive pact partners may join them.", "Your defensive pacts end."]);
    check_lines(&s.g, &lines);
    let partner: TeamId = st.req("partner_team").unwrap();
    assert!(!view_against(&s, us, them).contains(&partner), "the rules bring it in, the question does not name it");
    assert!(s.g.team_wars_after_declaring(us, them)[partner]);
    assert_eq!(row(&s, p).get("war_against").and_then(Json::as_arr).map(|a| a.len()), Some(0));

    // No pacts (a duel): the same lines but your own pacts'.
    let (s, st) = staged("raid-war-raided");
    let (p, _, _) = rival(&s, &st);
    assert_eq!(strs(&row(&s, p), "declare_standing"), ["Casus belli (raided): war weariness 50%.", "Their defensive pacts do not apply."]);
    let (s, st) = staged("raid-war-on");
    let (p, _, _) = rival(&s, &st);
    assert_eq!(strs(&row(&s, p), "declare_standing"), ["No casus belli: war weariness 100%.", "Their defensive pact partners may join them."]);
}

/// What the human sees of the game: every Foreign affairs row (the war question's lines and the
/// raid declaration's JSON among them), the `view`'s brief list and the text view.
fn seen(s: &Session) -> (String, String, String) {
    let v = Viewer::new(&s.g, s.human, false);
    let text = s.query(&Query::Text).unwrap().get("text").and_then(Json::as_str).unwrap().to_string();
    (view::player::players(&v).to_string(), view::players_brief(&v).to_string(), text)
}

/// Sets or clears the defensive pact between teams `a` and `b` (the flags both ways).
fn set_pact(s: &mut Session, a: TeamId, b: TeamId, on: bool) {
    s.g.team_set_defensive_pact(a, b, on);
    s.g.team_set_defensive_pact(b, a, on);
}

#[test]
fn other_civilizations_pacts_are_not_shown() {
    // Without a casus belli: the human's war ended in peace; one copy gives the rival a pact.
    let base = |with: bool| {
        let (mut s, st) = staged("casus-belli-war");
        let (_, us, them) = rival(&s, &st);
        s.g.team_make_peace(us, them, false);
        let ally: TeamId = st.req("ally_team").unwrap();
        let partner: TeamId = st.req("partner_team").unwrap();
        if with {
            set_pact(&mut s, them, partner, true);
            set_pact(&mut s, ally, partner, true);
        }
        let row = row(&s, st.req("rival").unwrap());
        assert!(!strs(&row, "declare_standing").is_empty() && row.get("raid_declare") != Some(&Json::Null), "{row}");
        seen(&s)
    };
    assert_eq!(base(false), base(true));
    // With one (the raided human after its peace): one copy takes the rival's pact away.
    let raided = |with: bool| {
        let (mut s, st) = staged("casus-belli-raided");
        let (_, us, them) = rival(&s, &st);
        s.g.team_make_peace(us, them, false);
        let partner: TeamId = st.req("partner_team").unwrap();
        set_pact(&mut s, them, partner, with);
        seen(&s)
    };
    assert_eq!(raided(false), raided(true));
}

#[test]
fn after_a_declaration_the_row_shows_the_standing() {
    let declare = |s: &mut Session, them: TeamId| match s.execute(&Command::DeclareWar { team: them }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("declare_war -> {other:?}"),
    };
    // The raider declares: unprovoked.
    let (mut s, st) = staged("casus-belli-raider");
    let (p, _, them) = rival(&s, &st);
    declare(&mut s, them);
    let r = row(&s, p);
    let st_j = r.get("standing").unwrap();
    assert_eq!(text_at(st_j, &["text"]), "Unprovoked: war weariness 100%");
    assert_eq!(text_at(st_j, &["name"]), "unprovoked");
    assert_eq!(st_j.get("percent"), Some(&Json::from(100)));
    assert_eq!(r.get("casus_belli"), Some(&Json::Null), "used by the war");
    // The raided declares: justified.
    let (mut s, st) = staged("casus-belli-raided");
    let (p, _, them) = rival(&s, &st);
    declare(&mut s, them);
    assert_eq!(text_at(&row(&s, p), &["standing", "text"]), "Casus belli (raided): war weariness 50%");
    check_lines(&s.g, &["Unprovoked: war weariness 100%".into(), "Casus belli (raided): war weariness 50%".into()]);
}

#[test]
fn a_war_declared_on_the_human_says_it_defends() {
    let (s, st) = staged("casus-belli-defending");
    let (p, _, _) = rival(&s, &st);
    assert_eq!(text_at(&row(&s, p), &["standing", "text"]), "Defending: war weariness 50%");
    let line = "Declared without a casus belli. You are defending: war weariness 50%.";
    assert_eq!(text_at(&brief(&s, p), &["declared_on_us"]), line);
    check_lines(&s.g, &[line.to_string(), "Defending: war weariness 50%".to_string()]);
    // With one: the rival was raided by the human, then declares.
    let (mut s, st) = staged("raid-war-on");
    let (p, us, them) = rival(&s, &st);
    s.g.team_declare_war(them, us, false, None);
    let line = "Declared with a casus belli (raided). You are defending: war weariness 50%.";
    assert_eq!(text_at(&brief(&s, p), &["declared_on_us"]), line);
    check_lines(&s.g, &[line.to_string()]);
    // Nothing at peace.
    let (s, st) = staged("raid-war");
    let (p, _, _) = rival(&s, &st);
    assert_eq!(brief(&s, p).get("declared_on_us"), Some(&Json::Null));
}

#[test]
fn the_raid_declaration_says_a_reprisal_and_the_pacts() {
    // The raided human after the raid war's peace: a reprisal, the rival's pacts do not apply.
    let (mut s, st) = staged("casus-belli-raided");
    let (p, us, them) = rival(&s, &st);
    s.g.team_make_peace(us, them, false);
    let raid = row(&s, p).get("raid_declare").cloned().unwrap();
    let lines = strs(&raid, "lines");
    assert_eq!(lines[1..], ["Casus belli: raided.", "Their defensive pacts do not apply."]);
    assert_eq!(raid.get("pacts"), Some(&Json::Null));
    let keys: Vec<&str> = raid.get("reminders").and_then(Json::as_arr).unwrap().iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_RAID_WAR", "KEYWORD_CASUS_BELLI"]);
    check_lines(&s.g, &lines[1..]);
    // The raider after its peace: no casus belli; its own pacts end, the rival's partners answer.
    let (mut s, st) = staged("casus-belli-raider");
    let (p, us, them) = rival(&s, &st);
    s.g.team_make_peace(us, them, false);
    let raid = row(&s, p).get("raid_declare").cloned().unwrap();
    assert_eq!(strs(&raid, "lines")[1..], ["Your defensive pacts end."]);
    assert_eq!(raid.get("pacts").and_then(Json::as_str), Some("Their defensive pact partners may join them, as raid wars."));
}

/// A lender at peace: the row names the cause, and the lent unit's plot is in its owner's sight.
#[test]
fn the_row_shows_the_casus_belli_lending_gave_and_the_map_what_the_lent_unit_sees() {
    let (s, st) = staged("casus-belli-lent");
    let cb = row(&s, st.req("rival").unwrap()).get("casus_belli").cloned().unwrap();
    let until = s.g.game_turn() + s.g.d.defines.casus_belli_lent_turns;
    assert_eq!(text_at(&cb, &["theirs", "text"]), format!("Their casus belli: lent units (until turn {until})"));
    let [x, y] = st.req::<Vec<i32>>("at").unwrap()[..] else { panic!("no plot") };
    assert!(s.g.plot_is_visible(s.g.map.plot_xy(x, y).unwrap(), s.g.players[s.human].team));
}

#[test]
fn the_text_view_shows_the_standing_and_the_casus_belli() {
    let text = |s: &Session| s.query(&Query::Text).unwrap().get("text").and_then(Json::as_str).unwrap().to_string();
    let (s, st) = staged("casus-belli-war");
    let (p, _, _) = rival(&s, &st);
    let t = text(&s);
    assert!(t.contains(&format!("{} ({}, unprovoked)", view::player_name(&s.g, p), p.0)), "{t}");
    let (s, st) = staged("casus-belli-raided");
    let (p, _, _) = rival(&s, &st);
    let t = text(&s);
    assert!(t.contains(&format!("Casus belli: {} ({}, raided, while the raid war lasts)", view::player_name(&s.g, p), p.0)), "{t}");
    let (s, st) = staged("casus-belli-raider");
    let (p, _, _) = rival(&s, &st);
    let t = text(&s);
    assert!(t.contains(&format!("Casus belli against you: {} ({}, raided, while the raid war lasts)", view::player_name(&s.g, p), p.0)), "{t}");
}
