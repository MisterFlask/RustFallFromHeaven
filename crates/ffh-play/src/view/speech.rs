//! What a leader says (Civ4's diplomacy screen): the line an AI leader speaks to the human in a
//! diplomacy moment (`AI_DIPLOCOMMENT_*`), chosen from `diplomacies.jsonc` as the exe does,
//! with its `[CT_NAME]`-style placeholders filled in. Presentation only.
//!
//! The moments the client shows (design §5.1 "Diplomacy minimum"; docs/HUMAN.md "Diplomacy"):
//! * the leader opens the screen: first contact (`AI_DIPLOCOMMENT_FIRST_CONTACT`) and a war it
//!   declares on the human (`AI_DIPLOCOMMENT_DECLARE_WAR`), from the game log's diplomacy entries
//!   (`ffh_core::log::DiploEntry`, the `beginDiplomacy` calls of `CvTeam::makeHasMet` and
//!   `CvTeam::declareWar`), queued as the session's moments;
//! * the human opens it: the leader's greeting ([`greeting`], a port of
//!   `CvPlayerAI::AI_getGreeting`), or `AI_DIPLOCOMMENT_REFUSE_TO_TALK` when it will not talk
//!   (`AI_isWillingToTalk`, [`super::diplo::ai_willing_to_talk`]);
//! * its answer to a proposed deal, which the client picks from the deal and the answer (the
//!   `speech` query takes any `AI_DIPLOCOMMENT_*`).
//!
//! **Choosing a response.** The exe's choice is not in the DLL source. A response matches when
//! each of its filters (civilizations, leaders, attitudes towards the human, power relative to
//! the human) is empty or holds the AI's value; among the matching responses those naming the
//! AI's leader win, then those naming its civilization (FfH2 gives every leader its own lines
//! for the main moments, and a few moments keep the stock BtS lines for all, which would
//! otherwise drown the leader's own), and one of their lines is picked. The pick and the
//! greeting's chances (C++ `GC.getASyncRand()`, the interface's own generator) come from a
//! caller's `salt`, so a query stays pure.
//!
//! **Power** (`DiplomacyPowerTypes`, also not in the DLL): the AI is weaker when its power
//! (`CvPlayer::getPower`) is below 4/5 of the human's, stronger above 5/4 of it, else equal.
//!
//! **The civilizations' own lines** (not FfH2's): `data/text/barks.md` gives every civilization
//! lines for each other civilization at eleven moments ([`MOMENTS`]; [`Barks`]). Unless the game
//! is set to the vanilla experience (`NewGame::vanilla`), a leader picks from those of its
//! civilization for the human's civilization together with FfH2's own.
//! Preferred breakaway leaders use a neutral fallback for the displayed moments only when
//! neither source supplies a line, including contact with their own parent civilization.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::query::{invalid, QueryErr};
use crate::view::Viewer;

/// The interface's random numbers for one line (C++ `GC.getASyncRand()`): splitmix64 from the
/// caller's salt.
pub struct Async(u64);

impl Async {
    pub fn new(salt: u64) -> Async {
        Async(salt ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// A number in `0..n` (C++ `CvRandom::get(n)`).
    pub fn get(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if n == 0 {
            0
        } else {
            (z % n as u64) as u32
        }
    }
}

/// `ai`'s power relative to `other`'s (see the module docs).
pub fn power(g: &Game, ai: PlayerId, other: PlayerId) -> DiplomacyPowerType {
    let (ours, theirs) = (g.players[ai].power as i64, g.players[other].power as i64);
    if ours * 5 < theirs * 4 {
        DiplomacyPowerType::DIPLOMACYPOWER_WEAKER
    } else if ours * 4 > theirs * 5 {
        DiplomacyPowerType::DIPLOMACYPOWER_STRONGER
    } else {
        DiplomacyPowerType::DIPLOMACYPOWER_EQUAL
    }
}

/// C++ `CvPlayerAI::AI_getGreeting(ePlayer)`: what `ai` opens with when `other` contacts it.
/// Sometimes, with its interface random numbers, a word on its worst enemy (on trading with it),
/// its nukes, or its army; else `AI_DIPLOCOMMENT_GREETINGS`.
pub fn greeting(g: &Game, ai: PlayerId, other: PlayerId, rand: &mut Async) -> DiploCommentType {
    let d = g.d;
    let (team, their) = (g.players[ai].team, g.players[other].team);
    if their != team {
        let worst_enemy = g.teams[team].ai_worst_enemy;
        // As in C++, a random number is drawn only when the tests before it pass.
        if let Some(we) = worst_enemy.filter(|&we| we != their && g.teams[their].has_met[we]).filter(|_| rand.get(4) == 0) {
            let traded = g.player_ids().any(|p| g.players[p].alive && g.players[p].team == we && g.players[other].ai_peacetime_grant_value[p] + g.players[other].ai_peacetime_trade_value[p] > 0);
            return if traded && !g.at_war(their, we) { d.t("AI_DIPLOCOMMENT_WORST_ENEMY_TRADING") } else { d.t("AI_DIPLOCOMMENT_WORST_ENEMY") };
        } else if g.players[ai].num_nuke_units > 0 && rand.get(4) == 0 {
            return d.t("AI_DIPLOCOMMENT_NUKES");
        } else if g.players[other].power < g.players[ai].power && g.player_ai_get_attitude(ai, other, true) < AttitudeType::ATTITUDE_PLEASED && rand.get(4) == 0 {
            return d.t("AI_DIPLOCOMMENT_UNIT_BRAG");
        }
    }
    d.t("AI_DIPLOCOMMENT_GREETINGS")
}

/// The moments of `barks.md`: its heading, the comment it is said for, and for the greeting
/// whether it is the one for an annoyed or furious leader.
pub const MOMENTS: [(&str, &str, bool); 11] = [
    ("First contact", "AI_DIPLOCOMMENT_FIRST_CONTACT", false),
    ("Declares war", "AI_DIPLOCOMMENT_DECLARE_WAR", false),
    ("Refuses to talk", "AI_DIPLOCOMMENT_REFUSE_TO_TALK", false),
    ("Greeting (friendly)", "AI_DIPLOCOMMENT_GREETINGS", false),
    ("Greeting (hostile)", "AI_DIPLOCOMMENT_GREETINGS", true),
    ("Accepts a deal", "AI_DIPLOCOMMENT_ACCEPT", false),
    ("Thanks for a gift", "AI_DIPLOCOMMENT_THANKS", false),
    ("Turns down a deal", "AI_DIPLOCOMMENT_NO_DEAL", false),
    ("Agrees to peace", "AI_DIPLOCOMMENT_PEACE", false),
    ("Refuses peace", "AI_DIPLOCOMMENT_NO_PEACE", false),
    ("Rejects a demand", "AI_DIPLOCOMMENT_REJECT", false),
];

/// The civilizations' own lines (`data/text/barks.md`, `GameData::barks`): by speaker, listener,
/// comment and, for the greeting, hostility. The file is Markdown: `### Speaker → Listener`
/// sections (civilizations by their short names), `#### Moment` headings ([`MOMENTS`]), a line
/// per `- ` bullet; anything else is prose.
#[derive(Debug, Default)]
pub struct Barks {
    pub lines: BTreeMap<(CivilizationType, CivilizationType, DiploCommentType, bool), Vec<String>>,
    /// What did not read (an unknown civilization or moment, a line outside a moment).
    pub problems: Vec<String>,
}

impl Barks {
    pub fn parse(d: &GameData, md: &str) -> Barks {
        let civ = |name: &str| d.civilizations.keys().find(|&c| d.text.name(&d.civilizations[c].short_description_key) == name);
        let mut out = Barks::default();
        let mut pair: Option<(CivilizationType, CivilizationType)> = None;
        let mut moment: Option<(DiploCommentType, bool)> = None;
        for (n, l) in md.lines().enumerate() {
            let l = l.trim_end();
            if let Some(h) = l.strip_prefix("### ") {
                moment = None;
                pair = match h.split_once(" → ").map(|(a, b)| (civ(a.trim()), civ(b.trim()))) {
                    Some((Some(a), Some(b))) => Some((a, b)),
                    _ => {
                        out.problems.push(format!("line {}: unknown pair {h:?}", n + 1));
                        None
                    }
                };
            } else if let Some(h) = l.strip_prefix("#### ") {
                moment = MOMENTS.iter().find(|m| m.0 == h.trim()).map(|m| (d.t::<DiploCommentType>(m.1), m.2));
                if moment.is_none() || pair.is_none() {
                    out.problems.push(format!("line {}: moment {h:?} unknown or outside a pair", n + 1));
                }
            } else if let Some(t) = l.strip_prefix("- ") {
                match (pair, moment) {
                    (Some((a, b)), Some((c, hostile))) => out.lines.entry((a, b, c, hostile)).or_default().push(t.trim().to_string()),
                    _ if pair.is_some() => out.problems.push(format!("line {}: a line outside a moment", n + 1)),
                    _ => {}
                }
            } else if l.starts_with("## ") || l.starts_with("# ") {
                pair = None;
                moment = None;
            }
        }
        out
    }

    /// The lines of `speaker` to `listener` for `comment` (`hostile`: the annoyed or furious
    /// greeting).
    pub fn get(&self, speaker: CivilizationType, listener: CivilizationType, comment: DiploCommentType, hostile: bool) -> &[String] {
        self.lines.get(&(speaker, listener, comment, hostile)).map_or(&[], Vec::as_slice)
    }
}

/// The game data's [`Barks`], read once.
pub fn barks(d: &'static GameData) -> &'static Barks {
    static BARKS: OnceLock<Barks> = OnceLock::new();
    BARKS.get_or_init(|| Barks::parse(d, &d.barks))
}

/// A preferred minor leader's response when neither stock diplomacy nor civilization barks
/// has one. Keys are static because the selected line borrows the static game text.
fn minor_diplomacy_key(comment: &str) -> Option<&'static str> {
    Some(match comment {
        "AI_DIPLOCOMMENT_FIRST_CONTACT" => "TXT_KEY_MINOR_DIPLO_FIRST_CONTACT",
        "AI_DIPLOCOMMENT_GREETINGS" => "TXT_KEY_MINOR_DIPLO_GREETINGS",
        "AI_DIPLOCOMMENT_DECLARE_WAR" => "TXT_KEY_MINOR_DIPLO_DECLARE_WAR",
        "AI_DIPLOCOMMENT_REFUSE_TO_TALK" => "TXT_KEY_MINOR_DIPLO_REFUSE_TO_TALK",
        "AI_DIPLOCOMMENT_ACCEPT" => "TXT_KEY_MINOR_DIPLO_ACCEPT",
        "AI_DIPLOCOMMENT_THANKS" => "TXT_KEY_MINOR_DIPLO_THANKS",
        "AI_DIPLOCOMMENT_NO_DEAL" => "TXT_KEY_MINOR_DIPLO_NO_DEAL",
        "AI_DIPLOCOMMENT_PEACE" => "TXT_KEY_MINOR_DIPLO_PEACE",
        "AI_DIPLOCOMMENT_NO_PEACE" => "TXT_KEY_MINOR_DIPLO_NO_PEACE",
        "AI_DIPLOCOMMENT_REJECT" => "TXT_KEY_MINOR_DIPLO_REJECT",
        "AI_DIPLOCOMMENT_WORST_ENEMY" => "TXT_KEY_MINOR_DIPLO_WORST_ENEMY",
        "AI_DIPLOCOMMENT_WORST_ENEMY_TRADING" => "TXT_KEY_MINOR_DIPLO_WORST_ENEMY_TRADING",
        "AI_DIPLOCOMMENT_NUKES" => "TXT_KEY_MINOR_DIPLO_NUKES",
        "AI_DIPLOCOMMENT_UNIT_BRAG" => "TXT_KEY_MINOR_DIPLO_UNIT_BRAG",
        _ => return None,
    })
}

/// The lines `ai` may say to `other` for `comment` (see the module docs): FfH2's, and with
/// `own` also its civilization's own lines for `other`'s; empty when none fits.
pub fn lines(g: &Game, ai: PlayerId, other: PlayerId, comment: DiploCommentType, own: bool) -> Vec<&'static str> {
    let d = g.d;
    let leader = g.player_get_leader_type(ai);
    let civ = g.player_get_civilization_type(ai);
    let attitude = g.player_ai_get_attitude(ai, other, true);
    let power = power(g, ai, other);
    fn fits<I: Idx>(flags: &IdxVec<I, bool>, v: Option<I>) -> Option<bool> {
        if !flags.iter().any(|&b| b) {
            Some(false)
        } else if v.is_some_and(|v| flags[v]) {
            Some(true)
        } else {
            None
        }
    }
    let mut best: Option<(u8, Vec<&'static str>)> = None;
    for r in &d.diplomacies[comment].responses {
        let (Some(by_leader), Some(by_civ), Some(_), Some(_)) =
            (fits(&r.leader_head_types, leader), fits(&r.civilization_types, civ), fits(&r.attitude_types, Some(attitude)), fits(&r.diplomacy_power_types, Some(power)))
        else {
            continue;
        };
        let rank = 2 * by_leader as u8 + by_civ as u8;
        match &mut best {
            Some((b, _)) if *b > rank => {}
            Some((b, keys)) if *b == rank => keys.extend(r.diplomacy_text.iter().map(String::as_str)),
            _ => best = Some((rank, r.diplomacy_text.iter().map(String::as_str).collect())),
        }
    }
    let mut out: Vec<&'static str> = best.map(|(_, keys)| keys).unwrap_or_default().into_iter().map(|k| d.text.get(k)).collect();
    if let (true, Some(civ), Some(theirs)) = (own, civ, g.player_get_civilization_type(other)) {
        let hostile = comment == d.t::<DiploCommentType>("AI_DIPLOCOMMENT_GREETINGS") && attitude <= AttitudeType::ATTITUDE_ANNOYED;
        out.extend(barks(d).get(civ, theirs, comment, hostile).iter().map(String::as_str));
    }
    if out.is_empty() && leader.is_some_and(|l| d.leader_heads[l].preferred_breakaway) {
        if let Some(key) = minor_diplomacy_key(d.type_name(comment)) {
            out.push(d.text.get(key));
        }
    }
    out
}

/// The line `ai` says to `other` for `comment` (`own`: its civilization's own lines too), its
/// placeholders filled in (`None` when it has no line for them).
pub fn line(g: &Game, ai: PlayerId, other: PlayerId, comment: DiploCommentType, own: bool, rand: &mut Async) -> Option<String> {
    let texts = lines(g, ai, other, comment, own);
    if texts.is_empty() {
        return None;
    }
    Some(fill(g, ai, other, texts[rand.get(texts.len() as u32) as usize]))
}

/// `speech {with, comment, salt}`: `{with, comment, text}`, what the leader of `with` says to the
/// human for `comment`; with no comment, what it says when the human contacts it: its greeting
/// ([`greeting`]), or `AI_DIPLOCOMMENT_REFUSE_TO_TALK` when it will not talk. `text` is `null`
/// when it has no line for it. `own`: the civilizations' own lines too (not the vanilla
/// experience).
pub fn speech(v: &Viewer, with: PlayerId, comment: Option<DiploCommentType>, salt: i64, own: bool) -> Result<Json, QueryErr> {
    let g = v.g;
    if !g.is_civ_player_slot(with) || with == v.h || g.player_is_barbarian(with) || !v.player_met(with) || g.players[with].human || !g.players[with].alive {
        return Err(invalid(format!("field `with`: player {} is not a living AI civilization the human knows", with.0)));
    }
    let mut rand = Async::new(salt as u64);
    let comment = match comment {
        Some(c) => c,
        None if !super::diplo::ai_willing_to_talk(g, with, v.h) => g.d.t("AI_DIPLOCOMMENT_REFUSE_TO_TALK"),
        None => greeting(g, with, v.h, &mut rand),
    };
    let text = line(g, with, v.h, comment, own, &mut rand);
    Ok(crate::jobj! { "with" => with, "comment" => Json::idx(comment), "text" => text })
}

/// The best unit `ai` has (the strongest by combat strength, then the most expensive), for
/// `[OUR_BEST_UNIT]`.
fn best_unit(g: &Game, ai: PlayerId) -> Option<UnitType> {
    let d = g.d;
    g.players[ai].units.iter().filter(|&&u| g.units.contains(u)).map(|&u| g.units[u].unit_type).filter(|&t| d.units[t].attack_rating() > 0).max_by_key(|&t| (d.units[t].rating(), d.units[t].production_cost, std::cmp::Reverse(t)))
}

/// A line's placeholders: `[OUR_*]` are the speaking AI's, `[CT_*]` (the contact) the human's;
/// `[NEWLINE]` breaks the line; a `%s1` argument (none of the moments shown has one) and a
/// `[NUM1:he:she:..]` gender choice (the first form) are dropped to their plain forms.
pub fn fill(g: &Game, ai: PlayerId, other: PlayerId, text: &str) -> String {
    let d = g.d;
    let name = |p: PlayerId| crate::view::player_name(g, p);
    let civ_short = |p: PlayerId| crate::names::resolve_keys(d, &g.player_get_civilization_short_description(p)).into_owned();
    let civ_adj = |p: PlayerId| crate::names::resolve_keys(d, &g.player_get_civilization_adjective(p)).into_owned();
    // A nation with its article, its first letter a capital at a sentence's start ("The Kuriotate
    // thanks you", "peace with the Kuriotate"); bare after an adjective or a "the" ("Mighty Kuriotate").
    let nation = |p: PlayerId, before: &str| {
        let t = before.trim_end();
        let word = t.rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase();
        if t.is_empty() || t.ends_with(['.', '!', '?']) {
            ffh_core::log::capital(&g.player_nation(p))
        } else if t.ends_with(char::is_alphanumeric) && matches!(word.as_str(), "the" | "mighty" | "glorious" | "friendly" | "puny" | "warlike" | "superior") {
            civ_short(p)
        } else {
            g.player_nation(p)
        }
    };
    // "the glorious [OUR_EMPIRE]" is `the glorious Hippian empire`; without a "the" it is the nation.
    let empire = |p: PlayerId, before: &str| {
        let own = &g.setup.players[p.idx()].civ_description;
        let the = before.rsplit(['.', '!', '?']).next().unwrap_or("").split_whitespace().rev().take(2).any(|w| w.eq_ignore_ascii_case("the"));
        if !own.is_empty() {
            crate::names::resolve_keys(d, own).into_owned()
        } else if the {
            format!("{} empire", civ_adj(p))
        } else {
            nation(p, before)
        }
    };
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(at) = rest.find(['[', '%']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(arg) = tail.strip_prefix("%s1") {
            rest = arg;
            continue;
        }
        let Some(end) = tail.find(']').filter(|_| tail.starts_with('[')) else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
            continue;
        };
        let tag = &tail[1..end];
        let value = match tag {
            "CT_NAME" => name(other),
            "OUR_NAME" => name(ai),
            "CT_CIV_SHORT" => nation(other, &out),
            "OUR_CIV_SHORT" => nation(ai, &out),
            "CT_CIV_ADJ" => civ_adj(other),
            "OUR_CIV_ADJ" => civ_adj(ai),
            "CT_EMPIRE" => empire(other, &out),
            "OUR_EMPIRE" => empire(ai, &out),
            "NEWLINE" => "\n".into(),
            "OUR_STATE_RELIGION" => g.player_get_state_religion(ai).map_or_else(String::new, |r| d.text.name(&d.religions[r].adjective_key).to_string()),
            "OUR_BEST_UNIT" => best_unit(g, ai).map_or_else(|| "army".into(), |u| d.text.name(&d.units[u].base.description).to_string()),
            "OUR_WORST_ENEMY" => g.teams[g.players[ai].team].ai_worst_enemy.and_then(|t| g.team_get_leader_id(t)).map_or_else(String::new, |p| nation(p, &out)),
            _ if tag.starts_with("NUM1:") => tag.split(':').nth(1).unwrap_or("").to_string(),
            // Not a placeholder: kept as written.
            _ => tail[..=end].to_string(),
        };
        out.push_str(&value);
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_leader_has_its_own_lines_for_the_moments_shown() {
        let d = ffh_data::global();
        // FfH2's leaders (those its lines name) each have a first contact, a war declaration, a
        // refusal to talk and a greeting for every attitude.
        let named: Vec<LeaderHeadType> = d.leader_heads.keys().filter(|&l| d.diplomacies[d.t::<DiploCommentType>("AI_DIPLOCOMMENT_FIRST_CONTACT")].responses.iter().any(|r| r.leader_head_types[l])).collect();
        assert!(named.len() >= 60, "{} leaders with a first contact line", named.len());
        for c in ["AI_DIPLOCOMMENT_FIRST_CONTACT", "AI_DIPLOCOMMENT_DECLARE_WAR", "AI_DIPLOCOMMENT_REFUSE_TO_TALK", "AI_DIPLOCOMMENT_GREETINGS", "AI_DIPLOCOMMENT_ACCEPT", "AI_DIPLOCOMMENT_NO_DEAL"] {
            let info = &d.diplomacies[d.t::<DiploCommentType>(c)];
            for &l in &named {
                for a in d.attitudes.keys() {
                    let n: usize = info.responses.iter().filter(|r| r.leader_head_types[l] && (!r.attitude_types.iter().any(|&b| b) || r.attitude_types[a])).map(|r| r.diplomacy_text.len()).sum();
                    assert!(n > 0, "{c}: no line of {} at {}", d.reg.type_name(l), d.reg.type_name(a));
                }
            }
            for r in &info.responses {
                for k in &r.diplomacy_text {
                    assert_ne!(d.text.get(k), k.as_str(), "{c}: {k} has no text");
                }
            }
        }
    }

    /// A nation with an article (the Kuriotate), one without (Hell) and one named as its people
    /// were: each line that names a nation reads as a sentence.
    #[test]
    fn lines_name_a_nation_with_its_article() {
        let d = ffh_data::global();
        let mut setup = ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
        setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_KURIOTATES"));
        setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_INFERNAL"));
        setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_CARDITH"));
        setup.players[1].leader = Some(d.t::<LeaderHeadType>("LEADER_HYBOREM"));
        let mut g = Game::new(d, setup);
        g.game_init();
        let (k, h) = (PlayerId(0), PlayerId(1));
        assert_eq!(fill(&g, k, h, "[OUR_CIV_SHORT] thanks you. Peace with [CT_CIV_SHORT]? Mighty [OUR_CIV_SHORT] agrees."), "The Kuriotate thanks you. Peace with Hell? Mighty Kuriotate agrees.");
        assert_eq!(fill(&g, h, k, "The [OUR_EMPIRE] greets [CT_CIV_SHORT]. [OUR_EMPIRE] waits."), "The Infernal empire greets the Kuriotate. Hell waits.");
        let mut seen = 0;
        for (key, text) in d.text.entries() {
            if !["CIV_SHORT]", "_EMPIRE]"].iter().any(|t| text.contains(t)) || key.contains("_WB_") {
                continue;
            }
            seen += 1;
            for (a, b) in [(k, h), (h, k)] {
                let line = fill(&g, a, b, text);
                for bad in ["the Hell", "The Hell", "the the ", "of Kuriotate", "with Kuriotate", "on Kuriotate", "between Kuriotate"] {
                    assert!(!line.contains(bad), "{key}: {line}");
                }
            }
        }
        assert!(seen > 50, "{seen} lines name a nation");
    }

    #[test]
    fn barks_parse_by_pair_and_moment() {
        let d = ffh_data::global();
        let md = "# Barks\n\nSome prose.\n\n## Bannor\n\n### Bannor → Sheaim\n\n#### First contact\n- Repent, gate-opener.\n- The Order sees you.\n\n#### Greeting (hostile)\n- You again, [CT_NAME].\n\n### Bannor → Nowhere\n#### Declares war\n- Lost.\n";
        let b = Barks::parse(d, md);
        let (bannor, sheaim) = (d.t::<CivilizationType>("CIVILIZATION_BANNOR"), d.t::<CivilizationType>("CIVILIZATION_SHEAIM"));
        assert_eq!(b.get(bannor, sheaim, d.t("AI_DIPLOCOMMENT_FIRST_CONTACT"), false), ["Repent, gate-opener.", "The Order sees you."]);
        assert_eq!(b.get(bannor, sheaim, d.t("AI_DIPLOCOMMENT_GREETINGS"), true), ["You again, [CT_NAME]."]);
        assert!(b.get(bannor, sheaim, d.t("AI_DIPLOCOMMENT_GREETINGS"), false).is_empty());
        assert_eq!(b.problems.len(), 2, "{:?}", b.problems);
    }

    #[test]
    fn every_civilization_pair_has_its_own_lines() {
        let d = ffh_data::global();
        let b = barks(d);
        assert!(b.problems.is_empty(), "{:?}", &b.problems[..b.problems.len().min(10)]);
        // The civilizations that can be in a game: the playable ones, the Infernal and the
        // Mercurians.
        let civs: Vec<CivilizationType> = d
            .civilizations
            .keys()
            .filter(|&c| (d.civilizations[c].playable && !d.civilizations[c].base.graphical_only) || ["CIVILIZATION_INFERNAL", "CIVILIZATION_MERCURIANS"].contains(&d.type_name(c)))
            .filter(|&c| d.type_name(c) != "CIVILIZATION_RANDOM")
            .collect();
        assert_eq!(civs.len(), 21);
        for &a in &civs {
            for &l in civs.iter().filter(|&&l| l != a) {
                for m in MOMENTS {
                    let n = b.get(a, l, d.t(m.1), m.2).len();
                    assert!(n >= 2, "{} → {}: {}: {n} lines", d.type_name(a), d.type_name(l), m.0);
                }
            }
        }
        for t in b.lines.values().flatten() {
            let tokens: Vec<&str> = t.match_indices('[').map(|(i, _)| &t[i..t[i..].find(']').map_or(t.len(), |e| i + e + 1)]).collect();
            assert!(tokens.iter().all(|x| *x == "[CT_NAME]" || *x == "[OUR_NAME]"), "{t}");
        }
    }

    #[test]
    fn async_numbers_stay_in_range_and_vary() {
        let mut r = Async::new(7);
        let v: Vec<u32> = (0..64).map(|_| r.get(4)).collect();
        assert!(v.iter().all(|&x| x < 4));
        assert!((0..4).all(|x| v.contains(&x)));
        assert_eq!(Async::new(0).get(0), 0);
    }

    #[test]
    fn every_preferred_minor_can_address_its_parent_in_each_displayed_moment_without_using_game_rng() {
        let d = ffh_data::global();
        let mut g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1));
        g.game_init();
        let (other, ai) = (PlayerId(0), PlayerId(1));
        g.team_meet(g.players[other].team, g.players[ai].team, false);
        let preferred: Vec<LeaderHeadType> = d.leader_heads.keys().filter(|&l| d.leader_heads[l].preferred_breakaway).collect();
        assert_eq!(preferred.len(), 210);
        let moments: Vec<(&str, bool)> = MOMENTS.iter().map(|m| (m.1, m.2)).chain([
            ("AI_DIPLOCOMMENT_WORST_ENEMY", false),
            ("AI_DIPLOCOMMENT_WORST_ENEMY_TRADING", false),
            ("AI_DIPLOCOMMENT_NUKES", false),
            ("AI_DIPLOCOMMENT_UNIT_BRAG", false),
        ]).collect();
        for leader in preferred {
            let info = &d.leader_heads[leader];
            let civ = info.minor_leader_of.unwrap();
            let parent = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]).unwrap();
            g.setup.players[ai.idx()].leader = Some(leader);
            g.setup.players[ai.idx()].civ = Some(civ);
            g.players[ai].personality_type = Some(leader);
            g.players[ai].alignment = info.alignment;
            g.setup.players[other.idx()].civ = Some(civ);
            g.setup.players[other.idx()].leader = Some(parent);
            g.players[other].personality_type = Some(parent);
            g.players[other].alignment = d.leader_heads[parent].alignment;
            let seeds = (g.soren_rand.seed(), g.map_rand.seed());
            for &(moment, hostile) in &moments {
                g.players[ai].ai_attitude_extra[other] = if hostile { -100 } else { 100 };
                let comment = d.t::<DiploCommentType>(moment);
                for own in [false, true] {
                    let response = speech(&Viewer::new(&g, other, false), ai, Some(comment), 7, own).unwrap();
                    let text = response.get("text").and_then(Json::as_str).unwrap_or_else(|| panic!("{}: {moment}, own={own}", d.type_name(leader)));
                    assert!(!text.trim().is_empty() && text.trim() != "…" && text.trim() != "..." && !text.contains("TXT_KEY"), "{}: {moment}: {text}", d.type_name(leader));
                }
            }
            assert_eq!((g.soren_rand.seed(), g.map_rand.seed()), seeds, "{}: presentation queries preserve game RNG", d.type_name(leader));
        }
        assert_eq!(minor_diplomacy_key("AI_DIPLOCOMMENT_CURRENT_DEALS"), None, "unsupported moments gain no fallback");
    }
}
