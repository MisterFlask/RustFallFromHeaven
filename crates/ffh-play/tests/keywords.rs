//! Keywords and reminder text (docs/PLAY_DESIGN.md, "Keywords and reminder text"): an entity's
//! rules text does not restate a keyword's reminder text. Over every project's and every spell's
//! payload (the data's `effects`, `help` and `strategy`, the production list's ritual line) no
//! reminder sentence and no fragment listed for a keyword below appears; every project has its
//! reminders; every `[KW=...]` mark of the text names a keyword. The reference pages (the World
//! Spells concept, the help topic) keep their prose and are not checked.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::human::AdvisorAnswerer;
use ffh_play::{Json, Session, SessionOptions};

/// What each keyword's reminder says, as distinctive fragments a rules text must not hold
/// (lowercase; matched without case).
const FRAGMENTS: &[(&str, &[&str])] = &[
    ("KEYWORD_RITUAL", &["switching production loses all progress", "progress is lost if the city switches", "switches to building something else", "hurried with gold", "cannot be hurried", "production is lost", "first build", "off the head of the queue", "reveals this city's tile", "visible to every player"]),
    ("KEYWORD_WORLD_RITUAL", &["limit 1 in progress per player", "one in progress per player", "cost doubles after each completion", "doubles the next cost", "doubles its next cost", "all players are notified", "every player is told"]),
    // The Armageddon counter (docs/CARDS.md, section 4).
    ("KEYWORD_ARMAGEDDON_COUNTER", &["100 over [turns=600]", "raised or lowered by"]),
    // The Armageddon ending (docs/ARMAGEDDON_ENDING.md).
    ("KEYWORD_ARMAGEDDON", &["the counter no longer changes", "a timer of [turns=100]", "held by a neutral garrison"]),
    ("KEYWORD_LIFEBOAT", &["a city that survives armageddon", "a razed lifeboat is gone for good", "only by conquest", "counts for its master"]),
    ("KEYWORD_ENDLESS_WINTER", &["where he ascended", "ends for good if", "wins alone"]),
    ("KEYWORD_ARMAGEDDON_CARD", &["up to eight in a game", "unless it is restored"]),
    ("KEYWORD_CLEANSE", &["for 3 turns: the seal holds"]),
    ("KEYWORD_DEFILE", &["for 3 turns: the seal breaks"]),
    ("KEYWORD_CORRUPT", &["the units the seal lets loose"]),
    ("KEYWORD_PROPHESIED_HEROES", &["for each seal you restored this way"]),
    ("KEYWORD_CORRUPTED", &["all the civilization's new units"]),
    ("KEYWORD_WILD_GATE", &["it only stores charge", "creatures of its own", "loses the ashen veil"]),
    ("KEYWORD_AVERTED", &["more than half of the game's"]),
    // Trade (docs/TRADE.md, section 9).
    // Inspiration (docs/PORTING.md, "Inspiration").
    ("KEYWORD_INSPIRED", &["still needed to reach it", "research done is kept"]),
    ("KEYWORD_ROUTE", &["two caravans travel the route", "generating commerce each turn while alive", "originate 1 route (more with certain buildings)", "respawn at the origin city"]),
    // Engagement combat (docs/ENGAGEMENTS.md, "The rules"): the unit card's action kinds, attack
    // patterns, splash and large units.
    ("KEYWORD_STRIKE", &["front unit of an enemy lane", "knock the target back"]),
    ("KEYWORD_CHARGE", &["on open ground", "highest-threat enemy for its remaining hp"]),
    ("KEYWORD_STAB", &["hits any enemy unit"]),
    ("KEYWORD_SHOOT", &["back unit of an enemy lane", "preferring adjacent lanes"]),
    ("KEYWORD_SPELL", &["never misses or crits", "magic vs. magic defense"]),
    ("KEYWORD_BOMBARD", &["never crits"]),
    ("KEYWORD_HEAL", &["the most injured ally", "wasted if no ally is injured"]),
    ("KEYWORD_VOLLEY", &["corresponding target in each adjacent lane"]),
    ("KEYWORD_PIERCE", &["every other unit in the target's lane"]),
    ("KEYWORD_SWEEP", &["every other unit in the target's row"]),
    ("KEYWORD_CLEAVE", &["front unit in each adjacent lane"]),
    ("KEYWORD_TRAMPLE", &["nearest unit behind the target"]),
    ("KEYWORD_SPLASH", &["directly in front of, behind, and beside"]),
    ("KEYWORD_LARGE", &["occupies two adjacent cells", "takes 2 squad slots"]),
    ("KEYWORD_WITHDRAWAL", &["rolls its withdrawal chance", "retreat alive"]),
    ("KEYWORD_COMBAT_LIMIT", &["cannot damage a target past the limit", "will not target enemies already at or below"]),
    ("KEYWORD_INNATE", &["once as the battle opens, for no action", "attack as magic"]),
    // The map's stack tags (docs/HD2D.md, section 9b).
    ("KEYWORD_FORCE", &["max(base atk, base def)", "sum of its units"]),
    ("KEYWORD_THREAT", &["undefended city counts as 0", "at least 2× yours"]),
    // The raid war (docs/RAIDS.md, section 13).
    // Barbarian bands (docs/BARBARIANS.md).
    ("KEYWORD_BAND", &["spawn together and fight as one squad", "every [speed=band:40] turns"]),
    ("KEYWORD_RAID_WAR", &["a limited border conflict", "escalates to full war", "pillages its trading post", "no war weariness", "10-turn truce"]),
    // Casus belli (docs/RAIDS.md, section 14).
    ("KEYWORD_CASUS_BELLI", &["a justified cause for war", "your defensive pacts stay intact", "pact partners do not join", "defending side always has"]),
    // City guards (docs/SIEGES.md).
    ("KEYWORD_GUARD", &["every city has 5 guards", "set by its wall building", "defend when no other squad", "grow with city defence", "returns every 2 turns"]),
    // Mana (docs/PORTING.md, "Mana needs no node").
    ("KEYWORD_MANA", &["counts for the owner of its plot", "needs no improvement and no route", "its plot can't be improved"]),
    // Military State's armies (docs/MUSTER.md, section 5).
    ("KEYWORD_COMMISSION", &["dissolved back into squads at will", "do not count against the soldier allowance", "promoted automatically"]),
    // Auras (docs/PORTING.md, "Spells without micromanagement").
    ("KEYWORD_AURA", &["on the caster's tile gain", "until your next turn"]),
    ("KEYWORD_AMBUSH", &["outside a city", "two random enemy units swap places", "averages over many swaps"]),
    ("KEYWORD_BOUND_SUMMON", &["moves with it", "at full health", "returns at the start"]),
    // Strongholds (docs/CARDS.md, section 1).
    ("KEYWORD_STRONGHOLD", &["barbarian city that holds a wonder", "only by capture", "never revolts to culture", "refill its garrison", "tier i to iii"]),
];

/// The forbidden pieces of every keyword: its fragments and each sentence of its reminder text.
fn forbidden(d: &GameData) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for k in d.keywords.keys() {
        let ty = d.keywords[k].base.type_.clone();
        let reminder = ffh_play::view::keywords::reminder(d, k);
        for line in reminder.lines() {
            for s in line.split(". ").map(|s| s.trim_end_matches('.').to_lowercase()).filter(|s| s.len() > 20) {
                out.push((ty.clone(), s));
            }
        }
        let listed = FRAGMENTS.iter().find(|(t, _)| *t == ty).unwrap_or_else(|| panic!("{ty}: list its fragments in FRAGMENTS"));
        out.extend(listed.1.iter().map(|f| (ty.clone(), f.to_string())));
    }
    out
}

fn check(what: &str, text: &str, bad: &[(String, String)]) {
    let lower = ffh_play::names::resolve_keys(ffh_data::global(), text).to_lowercase();
    for (k, f) in bad {
        assert!(!lower.contains(f.as_str()), "{what}: its rules text restates {k}'s reminder ({f:?}): {text}");
    }
}

fn table<'a>(data: &'a Json, kind: &str) -> &'a [Json] {
    data.get("tables").and_then(|t| t.get(kind)).and_then(Json::as_arr).unwrap_or(&[])
}

#[test]
fn rules_text_does_not_restate_reminder_text() {
    let d = ffh_data::global();
    let bad = forbidden(d);
    let data = ffh_play::view::data::data(d);
    for kind in ["ProjectType", "SpellType"] {
        let entries = table(data, kind);
        assert!(!entries.is_empty(), "{kind}");
        for e in entries {
            let ty = e.get("type").and_then(Json::as_str).unwrap_or("?");
            for field in ["effects", "help", "strategy"] {
                if let Some(t) = e.get(field).and_then(Json::as_str) {
                    check(&format!("{ty} {field}"), t, &bad);
                }
            }
            if kind == "ProjectType" {
                let keys: Vec<&str> = e.get("reminders").and_then(Json::as_arr).unwrap_or(&[]).iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
                assert!(keys.contains(&"KEYWORD_RITUAL"), "{ty}: every project is a Ritual: {keys:?}");
            }
        }
    }
    // The production list's line of every world ritual, in a city of a steady game.
    let ng = common::steady_duel(5);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    s.advance(&mut |_| {});
    let h = s.human;
    let (x, y) = s.g.players[h].units.iter().map(|&u| (s.g.units[u].x, s.g.units[u].y)).next().unwrap();
    let c = s.g.player_init_city(h, x, y, true, true);
    for p in d.projects.keys().filter(|&p| d.projects[p].world_ritual) {
        let line = ffh_play::view::rituals::rules_line(&s.g, c, p);
        check(&format!("{} production line", d.projects[p].base.type_), &line, &bad);
        assert!(line.contains("Next cost: "), "{line}");
    }
    let _: CityId = c;
}

#[test]
fn every_keyword_mark_names_a_keyword() {
    let d = ffh_data::global();
    assert!(!d.warnings.iter().any(|w| w.contains("[KW=")), "{:?}", d.warnings);
    let mut marks = 0;
    for (key, text) in d.text.entries() {
        for name in keyword_marks(text) {
            marks += 1;
            assert!(d.ty::<KeywordType>(name).is_some(), "{key}: [KW={name}] names no keyword");
        }
    }
    assert!(marks >= 2, "the World Spells concept marks its keywords: {marks}");
}

/// The Guard reminder's numbers are the defines: `CITY_GUARDS` guards, one back every
/// 100 / `GUARD_MUSTER_PERCENT` turns at `GUARD_MUSTER_HP_PERCENT` HP, a conquered city's squad at
/// `GUARD_CONQUEST_HP_PERCENT`; a hand-over's line.
#[test]
fn the_guard_reminder_holds_the_defines_numbers() {
    let d = ffh_data::global();
    let k = d.t::<KeywordType>("KEYWORD_GUARD");
    let r = ffh_play::view::keywords::reminder(d, k);
    let df = &d.defines;
    assert!(df.guard_muster_percent > 0 && 100 % df.guard_muster_percent == 0, "{}", df.guard_muster_percent);
    assert!(r.contains(&format!("up to {}", df.city_guards)), "{r}");
    assert!(r.contains(&format!("A fallen guard returns every {} turns at {}% HP unless the city is besieged.", 100 / df.guard_muster_percent, df.guard_muster_hp_percent)), "{r}");
    assert!(r.contains(&format!("A conquered city gets a full squad at {}% HP.", df.guard_conquest_hp_percent)), "{r}");
    assert!(r.contains("A city that revolts or changes sides by a spell, card, vote, or event gets a full squad at full HP."), "{r}");
    assert!(r.contains("A city given, traded, liberated, or passed to a vassal keeps its guards as they are."), "{r}");
    assert!(r.contains("Killing a guard gives no battle experience and creates no unit."), "{r}");
    assert_eq!(r.lines().count(), 9, "one rule a line: {r}");
    assert_eq!(ffh_play::view::keywords::name(d, k), "Guard");
}

/// The Band reminder's numbers are the BARBARIAN_BAND_* defines (the page shows the game
/// speed's), and a lair of non-animals names the keyword where an animal den does not.
#[test]
fn the_band_reminder_holds_the_defines_numbers() {
    let d = ffh_data::global();
    let k = d.t::<KeywordType>("KEYWORD_BAND");
    let r = ffh_play::view::keywords::reminder(d, k);
    let df = &d.defines;
    assert!(r.contains(&format!("Starts at {} units", df.barbarian_band_size)), "{r}");
    assert!(r.contains(&format!("+1 every [SPEED=band:{}] turns", df.barbarian_band_turns)), "{r}");
    assert!(r.contains(&format!("up to {}.", df.barbarian_band_max.min(df.engagement_squad_places))), "{r}");
    assert_eq!(ffh_play::view::keywords::name(d, k), "Band");
    let data = ffh_play::view::data::data(d);
    let imps = table(data, "ImprovementType");
    let mut lairs = 0;
    for (i, e) in imps.iter().enumerate() {
        let Some(u) = d.improvements[ImprovementType::from_usize(i)].spawn_unit_type else { continue };
        let effects = e.get("effects").and_then(Json::as_str).unwrap_or("");
        let keys: Vec<&str> = e.get("reminders").and_then(Json::as_arr).unwrap_or(&[]).iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
        let ty = e.get("type").and_then(Json::as_str).unwrap_or("?");
        if d.units[u].animal {
            assert!(!keys.contains(&"KEYWORD_BAND") && effects.contains("units until eliminated"), "{ty}: {effects}");
        } else {
            lairs += 1;
            assert!(keys.contains(&"KEYWORD_BAND") && effects.contains("Band[\\KW] of "), "{ty}: {effects} {keys:?}");
        }
    }
    assert!(lairs > 0);
}

/// Text shows the current game's numbers, never "at Normal speed" (docs/PLAY_DESIGN.md, 4.10), by tags
/// the page knows: its kinds are the view's `speed`.
#[test]
fn no_text_gives_a_number_for_the_normal_speed() {
    // (The speeds' own names and help, the new game's options, and a list of another game's changes.)
    const KEPT: [&str; 6] = ["TXT_KEY_GAMESPEED_", "TXT_KEY_GAME_OPTION_CHALLENGE_", "TXT_KEY_BTS_RULES_CHANGES_", "TXT_KEY_MISC_SWITCH_TO_NORMAL", "TXT_KEY_REPLAY_NORMAL_SPEED", "TXT_KEY_UNIT_SLAVE_STRATEGY"];
    let tsv = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/text/en.tsv")).unwrap();
    let data = ffh_play::view::data::data(ffh_data::global()).to_string();
    let rows = tsv.lines().filter(|l| !KEPT.iter().any(|k| l.starts_with(k)));
    let bad: Vec<&str> = rows.clone().filter(|l| l.to_lowercase().contains("normal speed")).map(|l| l.split('\t').next().unwrap()).collect();
    assert!(bad.is_empty(), "{bad:?}");
    const KINDS: [&str; 12] = ["hurry", "anger", "growth", "construct", "train", "discover", "great_work", "great_people", "golden_age", "band", "chance", "adaptive"];
    for text in rows.chain([data.as_str()]) {
        for tag in text.split("[SPEED=").skip(1) {
            let (kind, n) = tag.split(']').next().unwrap().split_once(':').unwrap();
            assert!(KINDS.contains(&kind) && (n.starts_with("%d") || n.parse::<u32>().is_ok()), "[SPEED={kind}:{n}]");
        }
    }
}
