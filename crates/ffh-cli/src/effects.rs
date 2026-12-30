//! `ffh effects`: what each entity of the data does, and which of its fields do nothing: an
//! instrument of the audit (docs/AUDIT.md, check 3).
//!
//!   ffh effects [--table T[,T2..]] [--entity E[,E2..]] [--jobs N] [--out FILE]
//!               [--per-key N] [--no-ablate] [--diff-lines N] [--timeout SECONDS]
//!
//! For each entity (a row of a table), one constructed game ([`base`]) is prepared so that the
//! entity can be used, the entity is used through the real rules functions ([`act`]), and the
//! state is observed ([`observe`]). One JSON line per entity (`--out`, else stdout) holds:
//!
//! 1. `diff`: the observations with and without the entity (Python hooks and other hardcoded
//!    effects show here), of the state right after, of units trained then, of battles, and of the
//!    state some turns later.
//! 2. `keys`: for each key the row sets, the same scenario replayed on data loaded without that
//!    key ([`Patch`]). A key whose removal changes no observation does nothing, or needs a
//!    condition the scenario lacks.
//!
//! Every replay is its own process: the rules cache data in statics (`ffh::dispatch`, the card
//! rules), which take one `GameData` a process, and a panic or an endless loop ends one replay
//! only. The scenario is written down once, from the unchanged data ([`Plan`]), so a removed key
//! cannot change what the instrument itself does: every difference comes from the rules.
//!
//! What a key's result means (`keys.K.r`):
//!   effective  an observation of the rules changed: `phase` and `by` say where
//!   stored     only the field that stores the value changed: nothing observed reads it (the game's
//!              own state, [`STATE`], is no such field: a key that changes gold is effective)
//!   none       nothing changed
//!   default    the row reads the same without the key: its value is the default
//!   breaks     the game panics or hangs without the key
//!   skipped    not tried, `why` says the reason (text, art, AI only, `--per-key`, or the rules
//!              do not let the entity be used here: `refused`)
//!
//! `control` lists observations that differ between two replays of the same data (none expected:
//! the rules are deterministic); they are left out of the entity's comparisons.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ffh_core::controller::Controller;
use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::preview::PreviewInput;
use ffh_core::engagement::WarTest;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::setup::GameSetup;
use ffh_core::structs::{EventTriggeredData, VoteSelectionSubData, VoteTriggeredData};
use ffh_data::jsonc::{self, Value};
use ffh_data::*;

/// The tables whose rows are used, in the order they run. A table not here has no way to be used
/// in one constructed game (game speeds, handicaps, world sizes) or holds no rules of its own.
const TABLES: &[&str] = &[
    "civics", "buildings", "units", "promotions", "spells", "techs", "traits", "projects", "civilizations", "leader_heads",
    "improvements", "bonuses", "religions", "specialists", "events", "event_triggers", "features", "terrains", "routes",
    "builds", "processes", "hurries", "votes", "unit_classes", "building_classes",
];

/// Leaders' rows are personalities, read by the AI: a few leaders a key are enough.
const LEADERS_PER_KEY: usize = 3;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

/// How many game turns the scenario plays after the entity is used.
const TURNS: i32 = 5;

// ------------------------------------------------------------------------------------- the data

/// The data directory without its texts: no rule reads them, and they are half of a load's time.
struct NoText<'a>(&'a dyn DataSource);

impl DataSource for NoText<'_> {
    fn read(&self, rel: &str) -> Result<Vec<u8>, String> {
        if rel.starts_with("text/") {
            return Err(format!("{rel}: left out"));
        }
        self.0.read(rel)
    }

    fn list_dir(&self, rel: &str) -> Vec<String> {
        self.0.list_dir(rel)
    }
}

/// Loads the data with `patches`; a panic of the loader is an error.
fn load(patches: &[Patch]) -> Result<GameData, String> {
    let dir = default_data_dir();
    let src = dir_source(&dir);
    let src = NoText(&src);
    match catch_unwind(AssertUnwindSafe(|| GameData::load_patched(&src, patches))) {
        Ok(Ok(d)) => Ok(d),
        Ok(Err(e)) => Err(e.0),
        Err(_) => Err(format!("the loader panics: {}", last_panic())),
    }
}

/// A table's rows as written, the cards' after the table's own (`GameData`'s order).
type Rows = Vec<(String, Vec<Value>)>;

fn raw_rows() -> Result<Rows, String> {
    let dir = default_data_dir();
    let src = dir_source(&dir);
    let read = |rel: &str| -> Result<Value, String> {
        let bytes = src.read(&format!("json/{rel}"))?;
        let text = String::from_utf8(bytes).map_err(|e| format!("{rel}: {e}"))?;
        jsonc::parse(&text).map_err(|e| format!("{rel}: {e}"))
    };
    let mut rows: Rows = Vec::new();
    for t in TABLES {
        let Value::Arr(list) = read(&format!("{t}.jsonc"))? else { return Err(format!("{t}: not a list")) };
        rows.push((t.to_string(), list));
    }
    let mut cards: Vec<String> = src.list_dir("json/cards").into_iter().filter(|n| n.ends_with(".jsonc")).collect();
    cards.sort();
    for c in cards {
        let Value::Obj(members) = read(&format!("cards/{c}"))? else { continue };
        for (table, val) in members {
            if let (Some((_, list)), Value::Arr(add)) = (rows.iter_mut().find(|(t, _)| *t == table), val) {
                list.extend(add);
            }
        }
    }
    Ok(rows)
}

fn type_of(row: &Value) -> &str {
    row.get("type").and_then(Value::as_str).unwrap_or("")
}

macro_rules! row_debug {
    ($d:expr, $table:expr, $i:expr, $($t:ident),+) => {
        $( if $table == stringify!($t) {
            return $d.$t.iter().nth($i).map(|e| format!("{e:?}"));
        } )+
    };
}

/// Row `name` of `table` as the loader made it.
fn row_text(d: &GameData, table: &str, name: &str) -> Option<String> {
    let i = usize::try_from(d.reg.info_type_for_string(name)).ok()?;
    row_debug!(
        d, table, i, civics, buildings, units, promotions, spells, techs, traits, projects, civilizations, leader_heads,
        improvements, bonuses, religions, specialists, events, event_triggers, features, terrains, routes, builds,
        processes, hurries, votes, unit_classes, building_classes
    );
    None
}

/// Why key `key` is never removed: it holds no rule.
fn skip_reason(table: &str, key: &str) -> Option<&'static str> {
    const TEXT: &[&str] = &[
        "description", "short_description", "adjective", "civilopedia", "strategy", "help", "button", "hotkeys", "advisor",
        "card_suit", "python_help", "world_news_texts", "trigger_texts", "male_names", "female_names", "cities",
        "unique_names", "unit_name", "py_target_label", "keywords", "show_plot", "house_perk_family", "display_when_disabled",
    ];
    const AI: &[&str] = &["flavors", "tech_flavors", "default_unit_ai", "unit_ais", "not_unit_ais", "allow_ai"];
    if key == "type" {
        return Some("the entity's own name");
    }
    if TEXT.contains(&key) {
        return Some("text or art");
    }
    if key.starts_with("advanced_start") {
        return Some("advanced start, which the game does not have");
    }
    // (`ai_control`, a promotion's, and `ai_playable` are rules.)
    if AI.contains(&key) || (key.starts_with("ai_") && key != "ai_control" && key != "ai_playable") {
        return Some("read by the AI only");
    }
    if table == "leader_heads" && (key.ends_with("_threshold") || key.ends_with("_rand") || key.ends_with("_rands") || key.contains("contact_")) {
        return Some("read by the AI only");
    }
    None
}

// ------------------------------------------------------------------------------------- the plan

/// What the scenario does for one entity, as text: written from the unchanged data, read back by
/// every replay.
#[derive(Clone, Default, Debug, PartialEq)]
struct Plan {
    /// Player 0's civilization and leader (else the Bannor under Capria, a leader without a trait
    /// of combat).
    civ: Option<String>,
    leader: Option<String>,
    /// Techs no player starts with here: those the entity's row names, and the entity itself.
    absent: Vec<String>,
    /// The unit that casts or is promoted, and where it stands (`city`, `coast`, `field`,
    /// `work`, `water`); a building or unit is made in the city `place` names.
    actor: Option<String>,
    place: String,
    /// The conditions made true before the entity is used (`tech X`, `building Y`; [`step`]).
    steps: Vec<String>,
    /// What stands around that the entity's own fields name (a resource for a production bonus).
    around: Vec<String>,
    /// How the entity is used ([`act`]).
    act: Vec<String>,
}

impl Plan {
    fn to_text(&self) -> String {
        let mut s = String::new();
        for (k, v) in [("civ", &self.civ), ("leader", &self.leader), ("actor", &self.actor)] {
            if let Some(v) = v {
                let _ = writeln!(s, "{k}\t{v}");
            }
        }
        let _ = writeln!(s, "place\t{}", self.place);
        for (k, list) in [("absent", &self.absent), ("step", &self.steps), ("around", &self.around), ("act", &self.act)] {
            for v in list {
                let _ = writeln!(s, "{k}\t{v}");
            }
        }
        s
    }

    fn from_text(s: &str) -> Plan {
        let mut p = Plan::default();
        for line in s.lines() {
            let Some((k, v)) = line.split_once('\t') else { continue };
            let v = v.to_string();
            match k {
                "civ" => p.civ = Some(v),
                "leader" => p.leader = Some(v),
                "actor" => p.actor = Some(v),
                "place" => p.place = v,
                "absent" => p.absent.push(v),
                "step" => p.steps.push(v),
                "around" => p.around.push(v),
                "act" => p.act.push(v),
                _ => {}
            }
        }
        p
    }

    /// Adds a condition; `false` when it is there already (it did not help).
    fn add(&mut self, line: &str) -> bool {
        if let Some(civ) = line.strip_prefix("civ ") {
            if self.civ.as_deref() == Some(civ) {
                return false;
            }
            self.civ = Some(civ.to_string());
            self.leader = None;
            return true;
        }
        if let Some(place) = line.strip_prefix("place ") {
            if self.place == place {
                return false;
            }
            self.place = place.to_string();
            return true;
        }
        if self.steps.iter().any(|s| s == line) {
            return false;
        }
        // One level, counter or city count: the last asked for.
        if let Some((kind, _)) = line.split_once(' ') {
            if matches!(kind, "level" | "counter" | "cities" | "alignment" | "state" | "unitlevel") {
                self.steps.retain(|s| s.split_once(' ').map(|(k, _)| k) != Some(kind));
            }
        }
        self.steps.push(line.to_string());
        true
    }
}

/// Every type name in `v` (its strings and the keys of its objects), in order, without repeats.
fn names_in(d: &GameData, v: &Value) -> Vec<(&'static str, String)> {
    fn walk(d: &GameData, v: &Value, out: &mut Vec<(&'static str, String)>) {
        let mut take = |s: &str| {
            if let Some(e) = d.reg.entry(s) {
                if !out.iter().any(|(_, n)| n == s) {
                    out.push((e.class, s.to_string()));
                }
            }
        };
        match v {
            Value::Str(s) => take(s),
            Value::Arr(items) => items.iter().for_each(|i| walk(d, i, out)),
            Value::Obj(members) => {
                for (k, i) in members {
                    let on = !matches!(i, Value::Bool(false) | Value::Int(0));
                    if on {
                        if let Some(e) = d.reg.entry(k) {
                            if !out.iter().any(|(_, n)| n == k) {
                                out.push((e.class, k.clone()));
                            }
                        }
                    }
                    walk(d, i, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(d, v, &mut out);
    out
}

/// The civilization whose own unit (building) of its class is `name`: player 0's default first,
/// then the first with a leader.
fn civ_with(d: &GameData, name: &str) -> Option<CivilizationType> {
    let bannor = d.ty::<CivilizationType>("CIVILIZATION_BANNOR");
    let has = |c: CivilizationType| {
        if let Some(u) = d.ty::<UnitType>(name) {
            return d.units[u].unit_class_type.is_some_and(|k| d.civ_unit(c, k) == Some(u));
        }
        if let Some(b) = d.ty::<BuildingType>(name) {
            return d.buildings[b].building_class_type.is_some_and(|k| d.civ_building(c, k) == Some(b));
        }
        false
    };
    let led = |c: CivilizationType| d.civilizations[c].leaders.iter().any(|&l| l);
    bannor.into_iter().chain(d.civilizations.keys().filter(|&c| led(c))).find(|&c| has(c))
}

/// The number in `text` right after `word(`.
fn id_in(text: &str, word: &str) -> Option<usize> {
    let at = text.find(&format!("{word}("))? + word.len() + 1;
    let digits: String = text[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// The number after `need: ` in a refusal's debug text.
fn need_in(text: &str) -> Option<i64> {
    let at = text.find("need: ")? + 6;
    let digits: String = text[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

macro_rules! named_step {
    ($d:expr, $why:expr, $t:ident, $kind:expr) => {
        if let Some(i) = id_in($why, stringify!($t)) {
            if i < $d.reg.count::<$t>() {
                return Some(format!("{} {}", $kind, $d.type_name($t::from_usize(i))));
            }
        }
    };
}

/// The condition that lifts refusal `why` (the debug text of the rules' own refusal value), as a
/// line for [`Plan::add`]; `None` when the scenario has no way to.
fn step_for(d: &GameData, table: &str, name: &str, why: &str) -> Option<String> {
    // A promotion's refusal names the promotion itself first.
    let why = match (table, why.split_once("Acquire(")) {
        ("promotions", Some((_, rest))) => rest.split_once(", ").map_or(rest, |(_, r)| r),
        _ => why,
    };
    let has = |w: &str| why.contains(w);
    if has("NotCivUnit") || has("NotCivBuilding") || has("WorldUnitNotOwnCiv") || has("UpgradeCivUnit") {
        return civ_with(d, name).map(|c| format!("civ {}", d.type_name(c)));
    }
    // Conditions that only ask for something to be absent.
    for w in ["UnderCivic", "AlreadyConverted", "Exclusive", "Obsolete", "Immune", "LaterStage", "Upgrade(", "HeroAlive", "GameOption", "HasBuilding"] {
        if has(w) && !has("ObsoletePrereq") {
            return None;
        }
    }
    if has("BlockedAlignment") {
        return Some("alignment ALIGNMENT_NEUTRAL".into());
    }
    named_step!(d, why, CivilizationType, "civ");
    named_step!(d, why, TechType, "tech");
    if has("UnitReligion") {
        named_step!(d, why, ReligionType, "unitreligion");
    }
    if has("StateReligion") || table == "civics" {
        named_step!(d, why, ReligionType, "state");
    }
    if has("NoStateReligion") {
        return Some("state RELIGION_FELLOWSHIP_OF_LEAVES".into());
    }
    if has("StateReligion(None)") {
        return Some("state RELIGION_FELLOWSHIP_OF_LEAVES".into());
    }
    named_step!(d, why, ReligionType, "religion");
    if has("PromotionInStack") {
        named_step!(d, why, PromotionType, "stackpromotion");
    }
    named_step!(d, why, PromotionType, "promotion");
    if has("UnitInStack") {
        named_step!(d, why, UnitType, "stackunit");
    }
    named_step!(d, why, UnitType, "ownunit");
    if let Some(i) = id_in(why, "UnitClassType") {
        if let Some(u) = d.unit_classes.keys().nth(i).and_then(|c| d.unit_classes[c].default_unit_index) {
            return Some(format!("ownunit {}", d.type_name(u)));
        }
    }
    if has("RitualCharge") {
        named_step!(d, why, ProjectType, "ritual");
    }
    named_step!(d, why, ProjectType, "project");
    if let Some(i) = id_in(why, "BuildingClassType") {
        let n = need_in(why).unwrap_or(1);
        if i < d.reg.count::<BuildingClassType>() {
            return Some(format!("bclass {} {n}", d.type_name(BuildingClassType::from_usize(i))));
        }
    }
    named_step!(d, why, BuildingType, "building");
    named_step!(d, why, BonusType, "bonus");
    named_step!(d, why, CivicType, "civic");
    named_step!(d, why, TraitType, "trait");
    named_step!(d, why, ImprovementType, "improvement");
    named_step!(d, why, FeatureType, "feature");
    named_step!(d, why, AlignmentType, "alignment");
    if has("GlobalCounter") {
        return need_in(why).map(|n| format!("counter {n}"));
    }
    if has("Cities {") {
        return need_in(why).map(|n| format!("cities {n}"));
    }
    if has("UnitLevel {") {
        return need_in(why).map(|n| format!("unitlevel {n}"));
    }
    if has("Coast") || has("NotCoastal") || has("Water") {
        return Some("place coast".into());
    }
    if has("SlaveTrade") {
        return Some("slavetrade".into());
    }
    if let Some(n) = id_in(why, "Level") {
        return Some(format!("level {n}"));
    }
    if has("NotReady") {
        return Some("experience 400".into());
    }
    if why.trim_matches(|c: char| c == '(' || c == ')').ends_with("City") || has("NotInCity") {
        return Some("place city".into());
    }
    None
}

/// Refusals that only say when a spell works: in battles, or as an aura.
fn works_elsewhere(why: &str) -> bool {
    ["BattleOnly", "Aura", "WonderOnly", "Placed"].contains(&why)
}

/// Row `row` of `table` as a scenario, and why the rules still refuse the entity in it (`None`:
/// they do not).
fn make_plan(d: &'static GameData, table: &str, name: &str, row: &Value) -> (Plan, Option<String>) {
    let mut p = Plan { place: "city".into(), ..Plan::default() };
    let refs = |key: &str| row.get(key).map(|v| names_in(d, v)).unwrap_or_default();
    let first = |key: &str| refs(key).into_iter().next().map(|(_, n)| n);
    let default_actor = |combat: &str| -> &'static str {
        match combat {
            "UNITCOMBAT_RECON" => "UNIT_HUNTER",
            "UNITCOMBAT_ARCHER" => "UNIT_ARCHER",
            "UNITCOMBAT_MOUNTED" => "UNIT_HORSEMAN",
            "UNITCOMBAT_SIEGE" => "UNIT_CATAPULT",
            "UNITCOMBAT_ADEPT" => "UNIT_ADEPT",
            "UNITCOMBAT_DISCIPLE" => "UNIT_DISCIPLE_THE_ORDER",
            "UNITCOMBAT_ANIMAL" => "UNIT_WOLF",
            "UNITCOMBAT_NAVAL" => "UNIT_TRIREME",
            "UNITCOMBAT_BEAST" => "UNIT_HILL_GIANT",
            _ => "UNIT_AXEMAN",
        }
    };
    let class_unit = |class: &str| -> Option<String> {
        let class = d.ty::<UnitClassType>(class)?;
        d.unit_classes[class].default_unit_index.map(|u| d.type_name(u).to_string())
    };
    match table {
        "civics" => p.act.push(format!("civic {name}")),
        "units" => {
            if let Some(u) = d.ty::<UnitType>(name) {
                if d.units[u].domain_type == Some(DomainType::DOMAIN_SEA) {
                    p.place = "water".into();
                }
            }
            for key in ["prereq_or_bonuses", "bonus_type", "prereq_bonuses"] {
                for (class, n) in refs(key).into_iter().take(3) {
                    if class == BonusType::CLASS {
                        p.add(&format!("bonus {n}"));
                        if key == "prereq_or_bonuses" {
                            break;
                        }
                    }
                }
            }
            p.act.push(format!("unit {name}"));
        }
        "buildings" => {
            for (class, n) in refs("prereq_bonuses").into_iter().take(4) {
                if class == BonusType::CLASS {
                    p.add(&format!("bonus {n}"));
                }
            }
            if row.get("prereq_building_classes_any").is_some() {
                for (_, n) in refs("prereq_building_classes_any").into_iter().take(3) {
                    p.add(&format!("bclass {n} 1"));
                }
            }
            p.act.push(format!("building {name}"));
        }
        "projects" => p.act.push(format!("project {name}")),
        "techs" => {
            p.absent.push(name.to_string());
            for key in ["and_pre_reqs", "or_pre_reqs"] {
                // (One of the alternatives: with more, leaving one out would change nothing.)
                for (class, n) in refs(key).into_iter().take(if key == "or_pre_reqs" { 1 } else { 9 }) {
                    if class == TechType::CLASS {
                        p.add(&format!("tech {n}"));
                    }
                }
            }
            if let Some(r) = first("prereq_religion") {
                p.add(&format!("state {r}"));
            }
            p.act.push(format!("tech {name}"));
        }
        "promotions" => {
            p.place = "field".into();
            let combat = first("unit_combats").unwrap_or_default();
            p.actor = Some(default_actor(&combat).to_string());
            if combat == "UNITCOMBAT_NAVAL" {
                p.place = "water".into();
            }
            if let Some(u) = first("unit_classes").and_then(|c| class_unit(&c)) {
                p.actor = Some(u);
            }
            p.add("experience 400");
            for key in ["promotion_prereq", "promotion_prereq_and", "promotion_prereq_or1"] {
                if let Some(n) = first(key) {
                    p.add(&format!("promotion {n}"));
                }
            }
            p.act.push(format!("promotion {name}"));
        }
        "traits" => p.act.push(format!("trait {name}")),
        "civilizations" => {
            p.civ = Some(name.to_string());
            p.act.push("start".into());
        }
        "leader_heads" => {
            let civ = d.ty::<LeaderHeadType>(name).and_then(|l| d.civilizations.keys().find(|&c| d.civilizations[c].leaders[l]));
            p.civ = civ.map(|c| d.type_name(c).to_string());
            p.leader = Some(name.to_string());
            p.act.push("start".into());
        }
        "spells" => {
            let combat = first("unit_combat_prereq");
            p.actor = Some(match (&combat, first("unit_prereq"), first("unit_class_prereq")) {
                (_, Some(u), _) => u,
                (_, None, Some(c)) => class_unit(&c).unwrap_or_else(|| "UNIT_ADEPT".into()),
                (Some(c), None, None) => default_actor(c).to_string(),
                _ => "UNIT_ADEPT".into(),
            });
            let in_city = row.get("in_city_only").is_some()
                || ["create_building_type", "building_prereq", "spread_religion", "change_population", "ritual_charge"].iter().any(|k| row.get(k).is_some());
            p.place = if in_city { "city" } else if row.get("improvement_prereq").is_some() || row.get("feature_or_prereq1").is_some() { "work" } else { "field" }.into();
            if let Some(a) = p.actor.as_deref().and_then(|a| d.ty::<UnitType>(a)) {
                if d.units[a].domain_type == Some(DomainType::DOMAIN_SEA) {
                    p.place = "water".into();
                }
            }
            for (key, kind) in [
                ("civilization_prereq", "civ"), ("tech_prereq", "tech"), ("state_religion_prereq", "state"), ("religion_prereq", "unitreligion"),
                ("building_prereq", "building"), ("improvement_prereq", "improvement"), ("feature_or_prereq1", "feature"), ("ritual_charge", "ritual"),
                ("promotion_prereq1", "promotion"), ("promotion_prereq2", "promotion"), ("promotion_in_stack_prereq", "stackpromotion"),
                ("unit_in_stack_prereq", "stackunit"), ("remove_promotion_type1", "afflict"), ("remove_promotion_type2", "afflict"),
                ("remove_promotion_type3", "afflict"),
            ] {
                if let Some(n) = first(key) {
                    p.add(&format!("{kind} {n}"));
                }
            }
            if let Some(c) = first("building_class_owned_prereq") {
                p.add(&format!("bclass {c} 1"));
            }
            if let Some(n) = row.get("caster_min_level").and_then(Value::as_i64) {
                p.add(&format!("level {n}"));
            }
            if row.get("prereq_slave_trade").is_some() {
                p.add("slavetrade");
            }
            p.act.push(format!("cast {name}"));
        }
        "religions" => p.act.push(format!("religion {name}")),
        "specialists" => p.act.push(format!("specialist {name}")),
        "improvements" => {
            for (class, n) in refs("bonus_type_structs").into_iter().take(1) {
                if class == BonusType::CLASS {
                    p.around.push(format!("plotbonus {n}"));
                }
            }
            p.act.push(format!("improvement {name}"));
        }
        "bonuses" => {
            // The improvement that connects it: the first that gives it, not a unique place.
            let via = d.ty::<BonusType>(name).and_then(|b| d.improvements.keys().find(|&i| d.improvements[i].improvement_bonus[b].bonus_trade && !d.improvements[i].unique));
            p.act.push(match via {
                Some(i) => format!("bonus {name} {}", d.type_name(i)),
                None => format!("bonus {name}"),
            });
        }
        "features" | "terrains" | "routes" | "builds" | "hurries" | "votes" => {
            p.act.push(format!("{} {name}", match table {
                "features" => "feature",
                "terrains" => "terrain",
                "routes" => "route",
                "builds" => "build",
                "hurries" => "hurry",
                _ => "vote",
            }));
        }
        "processes" => p.act.push(format!("process {name}")),
        "events" => {
            let e = d.ty::<EventType>(name);
            let t = d.event_triggers.keys().find(|&t| e.is_some_and(|e| d.event_triggers[t].events.contains(&e)));
            // An event no trigger offers is another event's follow-up: any trigger's data serves.
            let t = t.or(d.event_triggers.keys().next());
            if let Some(t) = t {
                p.act.push(format!("event {name} {}", d.type_name(t)));
            }
        }
        "event_triggers" => p.act.push(format!("trigger {name}")),
        "unit_classes" => {
            if let Some(u) = class_unit(name) {
                p.act.push(format!("unit {u}"));
            }
        }
        "building_classes" => {
            let b = d.ty::<BuildingClassType>(name).and_then(|c| d.building_classes[c].default_building_index);
            if let Some(b) = b {
                p.act.push(format!("building {}", d.type_name(b)));
            }
        }
        _ => {}
    }
    // A tech the row names is no starting tech, or a condition on it would always hold.
    if table != "leader_heads" {
        for (class, n) in names_in(d, row) {
            if class == TechType::CLASS && !p.absent.contains(&n) {
                p.absent.push(n);
            }
        }
    }
    around(d, table, row, &mut p);
    if p.act.is_empty() {
        return (p, Some("nothing uses it (no default unit or building, no trigger)".into()));
    }

    let mut last = None;
    for _ in 0..24 {
        let why = match catch_unwind(AssertUnwindSafe(|| {
            let s = scene(d, &p, None);
            refusal(&s, s.at(&p.place).1, table, name)
        })) {
            Ok(w) => w,
            Err(_) => return (p, Some(format!("the scenario panics: {}", last_panic()))),
        };
        let Some(why) = why else { return (p, None) };
        if works_elsewhere(&why) {
            return (p, None);
        }
        last = Some(why.clone());
        match step_for(d, table, name, &why) {
            Some(line) if p.add(&line) => {}
            _ => break,
        }
    }
    (p, last)
}

/// The conditions the entity's own fields name (module comment, `Plan::around`): the resources of
/// a production bonus, the buildings of a happiness bonus, the techs of a yield change.
fn around(d: &GameData, table: &str, row: &Value, p: &mut Plan) {
    const KEYS: &[&str] = &[
        "building_happiness", "bonus_", "feature_", "terrain_", "tech_", "route_", "specialist_", "religion_changes",
        "production_traits", "prereq", "or_pre_reqs", "and_pre_reqs", "city_heal_tech", "civic", "free_specialist", "state_religion",
        "buildings_required", "religions_required", "bonuses_required", "features_required", "improvements_required",
        "terrains_required", "units_required", "routes_required", "damage_type_attacks", "building_class", "unit_class",
        "shared_training", "heal_building_class",
    ];
    // Prerequisites of these tables are found by asking the rules.
    let asked = matches!(table, "units" | "buildings" | "projects" | "civics" | "promotions" | "spells" | "techs");
    let Some(members) = row.as_obj() else { return };
    for (key, v) in members {
        if !KEYS.iter().any(|k| key.starts_with(k)) || (asked && (key.contains("prereq") || key.contains("pre_reqs"))) {
            continue;
        }
        // What the entity is or gives, not what it needs.
        if matches!(key.as_str(), "bonus_type" | "feature_type" | "route_type" | "building_class" | "unit_class" | "building_change" | "civic_option_type" | "bonus_class_type" | "tech_types") {
            continue;
        }
        // One of a list of alternatives: with more, leaving one out would change nothing.
        let most = if key.starts_with("or_") { 1 } else { 6 };
        for (class, n) in names_in(d, v).into_iter().take(most) {
            let line = match class {
                c if c == TechType::CLASS => format!("tech {n}"),
                c if c == BonusType::CLASS => format!("bonus {n}"),
                c if c == BuildingClassType::CLASS => format!("bclass {n} 2"),
                c if c == BuildingType::CLASS => format!("building {n}"),
                c if c == TraitType::CLASS => format!("trait {n}"),
                c if c == SpecialistType::CLASS => format!("specialist {n}"),
                c if c == ReligionType::CLASS => format!("state {n}"),
                c if c == CivicType::CLASS => format!("civic {n}"),
                c if c == RouteType::CLASS => format!("ground {n}"),
                c if c == ImprovementType::CLASS => format!("ground {n}"),
                c if c == FeatureType::CLASS || c == TerrainType::CLASS => format!("ground {n}"),
                c if c == UnitClassType::CLASS => match d.ty::<UnitClassType>(&n).and_then(|c| d.unit_classes[c].default_unit_index) {
                    Some(u) => format!("ownunit {}", d.type_name(u)),
                    None => continue,
                },
                c if c == CivilizationType::CLASS => {
                    p.add(&format!("civ {n}"));
                    continue;
                }
                c if c == LeaderHeadType::CLASS => {
                    if let Some(c) = d.ty::<LeaderHeadType>(&n).and_then(|l| d.civilizations.keys().find(|&c| d.civilizations[c].leaders[l])) {
                        p.civ = Some(d.type_name(c).to_string());
                        p.leader = Some(n);
                    }
                    continue;
                }
                c if c == AlignmentType::CLASS => format!("alignment {n}"),
                _ => continue,
            };
            if !p.around.contains(&line) && !p.steps.contains(&line) && p.around.len() < 24 {
                p.around.push(line);
            }
        }
    }
    if let Some(n) = row.get("prereq_global_counter").and_then(Value::as_i64) {
        if !asked && n > 0 {
            p.around.push(format!("counter {n}"));
        }
    }
}

// ------------------------------------------------------------------------------------ the scene

/// The controller of every player: units rest, cities train warriors, research takes the first
/// tech it can. It decides nothing the entity's fields could change.
struct Still;

impl Controller for Still {
    fn name(&self) -> &str {
        "still"
    }

    fn play_turn(&self, g: &mut Game, p: PlayerId) {
        for grp in g.players[p].groups.clone() {
            if g.groups.contains(grp) && g.groups[grp].activity_type == ActivityType::ACTIVITY_AWAKE {
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_SLEEP);
            }
        }
        for c in g.players[p].cities.clone() {
            if g.cities.contains(c) {
                self.choose_production(g, c);
            }
        }
    }

    fn choose_production(&self, g: &mut Game, c: CityId) {
        if let Some(u) = g.d.ty::<UnitType>("UNIT_WARRIOR") {
            if g.cities[c].order_queue.is_empty() && g.city_can_train(c, u, false, false, false, false) {
                g.city_push_order(c, OrderType::ORDER_TRAIN, u.i(), -1, false, false, true, false);
            }
        }
    }

    fn choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        g.d.techs.keys().find(|&t| g.player_can_research(p, t))
    }
}

/// The constructed game: one landmass in an ocean; player 0 with three cities, a field army beside
/// enemies of every kind, a siege army beside an enemy city; player 1 at war with it, player 2 at
/// peace with it, and barbarians.
struct Scene {
    g: Game,
    /// Player 0's cities: the capital (large, unhappy, on a river), one on the coast, a small one.
    c0: CityId,
    c1: CityId,
    c2: CityId,
    /// Player 1's capital and player 2's city.
    e0: CityId,
    f0: CityId,
    /// A plot the capital works; player 0's field army; its siege army; its water plot.
    work: PlotIdx,
    field: PlotIdx,
    siege: PlotIdx,
    water: PlotIdx,
    /// The enemies next to the field army (people, beasts, engines) and the enemy ship.
    foes: [PlotIdx; 3],
    foe_water: PlotIdx,
    /// One plot of each ground around the capital.
    ground: Vec<PlotIdx>,
    actor: Option<UnitId>,
    /// The units the entity made or changed.
    focus: Vec<UnitId>,
}

impl Scene {
    fn copy(&self) -> Scene {
        let mut g = self.g.scratch_copy();
        wake(&mut g);
        Scene { g, foes: self.foes, ground: self.ground.clone(), focus: self.focus.clone(), ..*self }
    }

    /// Where the plan's units stand and which city makes things.
    fn at(&self, place: &str) -> (PlotIdx, CityId) {
        match place {
            "coast" => (self.g.city_plot(self.c1), self.c1),
            "field" => (self.field, self.c0),
            "work" => (self.work, self.c0),
            "water" => (self.water, self.c1),
            _ => (self.g.city_plot(self.c0), self.c0),
        }
    }
}

/// A copied game's controllers are null: gives it the scene's.
fn wake(g: &mut Game) {
    let still = Arc::new(Still);
    for p in g.player_ids() {
        g.controllers[p] = still.clone();
    }
    g.autorun = true;
}

const BASE_TECHS: &[&str] = &[
    "TECH_ANCIENT_CHANTS", "TECH_AGRICULTURE", "TECH_CRAFTING", "TECH_EXPLORATION", "TECH_MINING", "TECH_FISHING", "TECH_CALENDAR",
    "TECH_ANIMAL_HUSBANDRY", "TECH_HUNTING", "TECH_EDUCATION", "TECH_MYSTICISM", "TECH_MASONRY", "TECH_BRONZE_WORKING", "TECH_WARFARE",
    "TECH_MILITARY_STRATEGY",
];

/// The capital's plots: offset, terrain, plot type, feature, improvement, resource.
#[rustfmt::skip]
const GROUND: &[(i32, i32, &str, bool, &str, &str, &str)] = &[
    (-1, -1, "TERRAIN_GRASS",  false, "",                        "IMPROVEMENT_FARM",       "BONUS_WHEAT"),
    ( 0, -1, "TERRAIN_PLAINS", true,  "",                        "IMPROVEMENT_MINE",       "BONUS_IRON"),
    ( 1, -1, "TERRAIN_GRASS",  false, "",                        "IMPROVEMENT_COTTAGE",    ""),
    (-1,  0, "TERRAIN_PLAINS", false, "",                        "IMPROVEMENT_PASTURE",    "BONUS_HORSE"),
    ( 1,  0, "TERRAIN_GRASS",  false, "",                        "",                       ""),
    (-1,  1, "TERRAIN_GRASS",  false, "FEATURE_JUNGLE",          "",                       ""),
    ( 0,  1, "TERRAIN_PLAINS", false, "",                        "IMPROVEMENT_TOWN",       ""),
    ( 1,  1, "TERRAIN_GRASS",  false, "",                        "IMPROVEMENT_WINERY",     "BONUS_WINE"),
    (-2, -1, "TERRAIN_DESERT", false, "FEATURE_FLOOD_PLAINS",    "",                       ""),
    (-2,  0, "TERRAIN_GRASS",  true,  "FEATURE_FOREST",          "",                       ""),
    (-2,  1, "TERRAIN_TUNDRA", false, "",                        "IMPROVEMENT_CAMP",       "BONUS_DEER"),
    ( 2, -1, "TERRAIN_GRASS",  false, "FEATURE_FOREST_ANCIENT",  "",                       ""),
    ( 2,  0, "TERRAIN_PLAINS", false, "",                        "IMPROVEMENT_WORKSHOP",   ""),
    ( 2,  1, "TERRAIN_MARSH",  false, "",                        "",                       ""),
    (-1, -2, "TERRAIN_PLAINS", true,  "",                        "IMPROVEMENT_WINDMILL",   ""),
    ( 0, -2, "TERRAIN_GRASS",  true,  "",                        "IMPROVEMENT_QUARRY",     "BONUS_MARBLE"),
    ( 1, -2, "TERRAIN_GRASS",  false, "",                        "IMPROVEMENT_PLANTATION", "BONUS_SILK"),
    (-1,  2, "TERRAIN_DESERT", true,  "",                        "IMPROVEMENT_MINE",       "BONUS_GOLD"),
    ( 0,  2, "TERRAIN_GRASS",  false, "",                        "IMPROVEMENT_MANA_FIRE",  "BONUS_MANA_FIRE"),
    ( 1,  2, "TERRAIN_SNOW",   false, "",                        "",                       ""),
];

/// Sets one plot's ground by type name; an empty or unknown name leaves that part out.
fn set_ground(g: &mut Game, q: PlotIdx, name: &str) {
    let d = g.d;
    if let Some(t) = d.ty::<TerrainType>(name) {
        g.plot_set_terrain_type(q, t, true);
    } else if let Some(f) = d.ty::<FeatureType>(name) {
        g.plot_set_feature_type(q, Some(f));
    } else if let Some(b) = d.ty::<BonusType>(name) {
        g.plot_set_bonus_type(q, Some(b));
    } else if let Some(i) = d.ty::<ImprovementType>(name) {
        g.plot_set_improvement_type(q, Some(i));
    } else if let Some(r) = d.ty::<RouteType>(name) {
        g.plot_set_route_type(q, Some(r), true);
    }
}

/// A unit by type name, whole and awake.
fn put_unit(g: &mut Game, p: PlayerId, name: &str, q: PlotIdx) -> Option<UnitId> {
    let ty = g.d.ty::<UnitType>(name)?;
    let (x, y) = g.map.xy(q);
    let u = g.player_init_unit(p, ty, x, y, None, None);
    g.units.contains(u).then_some(u)
}

/// The scenario's game before any of the plan's conditions. `start`: also records the game as the
/// rules start it on a generated map, before the constructed one replaces it (starting techs,
/// units and places; the resources and features the generator puts down).
fn base(d: &'static GameData, plan: &Plan, start: Option<&mut Obs>) -> Scene {
    let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_DUEL", 7);
    let civ0 = plan.civ.as_deref().unwrap_or("CIVILIZATION_BANNOR");
    let others = ["CIVILIZATION_HIPPUS", "CIVILIZATION_MALAKIM", "CIVILIZATION_ELOHIM"].into_iter().filter(|c| *c != civ0);
    for (slot, name) in std::iter::once(civ0).chain(others).take(3).enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = match (slot, &plan.leader) {
            (0, Some(l)) => Some(d.t::<LeaderHeadType>(l)),
            (0, None) if name == "CIVILIZATION_BANNOR" => Some(d.t::<LeaderHeadType>("LEADER_CAPRIA")),
            _ => d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]),
        };
    }
    let mut g = Game::new(d, setup);
    g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    g.map_script = Arc::new(FractalMapScript::default());
    wake(&mut g);
    g.game_init();
    if let Some(o) = start {
        observe_start(o, &g);
    }

    for p in g.player_ids() {
        g.player_kill_cities(p);
        for u in g.players[p].units.clone() {
            if g.units.contains(u) {
                g.unit_kill(u, false, None);
            }
        }
        g.player_army_sync(p);
        g.player_squad_sync(p);
    }
    g.delves.clear();
    g.ritual_sight.clear();

    // The land, x 2..=21 and y 2..=11, in an ocean.
    let (np, nt) = (g.num_players(), g.num_teams());
    for p in g.player_ids() {
        // (A tile of the generated map, which goes.)
        g.player_set_starting_plot(p, None, false);
    }
    g.map = Map::new(d, &MapInitData { grid_w: 24, grid_h: 14, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let land = (2..=11).contains(&y) && (2..=21).contains(&x);
        g.plot_set_plot_type(q, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(q, if land { grass } else { coast }, false);
    }
    let at = |g: &Game, x: i32, y: i32| g.map.plot_xy(x, y).expect("a plot of the scene");
    let capital = (6, 6);
    let mut ground = vec![at(&g, capital.0, capital.1)];
    for &(dx, dy, terrain, hills, _, _, _) in GROUND {
        let q = at(&g, capital.0 + dx, capital.1 + dy);
        if hills {
            g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
        }
        if let Some(t) = d.ty::<TerrainType>(terrain) {
            g.plot_set_terrain_type(q, t, false);
        }
        ground.push(q);
    }
    let foes = [at(&g, 10, 7), at(&g, 10, 6), at(&g, 10, 8)];
    g.plot_set_plot_type(foes[0], PlotType::PLOT_HILLS, false);
    g.map_recalculate_areas();
    g.map_generate_seas();
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
    g.update_plot_groups();

    for (p, x, y) in [(P0, 6, 6), (P1, 16, 6), (P2, 20, 3)] {
        let q = at(&g, x, y);
        g.player_set_starting_plot(p, Some(q), false);
    }
    let teams: Vec<TeamId> = [P0, P1, P2].iter().map(|&p| g.players[p].team).collect();
    for (k, &t) in teams.iter().enumerate() {
        for name in BASE_TECHS {
            if !plan.absent.iter().any(|a| a == name) {
                if let Some(tech) = d.ty::<TechType>(name) {
                    g.team_set_has_tech(t, tech, true, Some(PlayerId(k as u8)), false, false);
                }
            }
        }
        // The entity itself, if the civilization starts with it.
        for name in &plan.absent {
            if let Some(tech) = d.ty::<TechType>(name) {
                g.team_set_has_tech(t, tech, false, None, false, false);
            }
        }
    }

    let barb = g.barbarian_player();
    let mut cities = Vec::new();
    for (p, x, y, pop) in [(P0, 6, 6, 14), (P0, 9, 2, 8), (P0, 3, 10, 3), (P1, 16, 6, 10), (P1, 18, 10, 4), (P2, 20, 3, 8), (barb, 12, 10, 3)] {
        let c = g.player_init_city(p, x, y, true, true);
        g.city_set_population(c, pop);
        g.city_change_culture(c, p, 40, true, true);
        cities.push(c);
    }
    let (c0, c1, c2, e0, f0) = (cities[0], cities[1], cities[2], cities[3], cities[5]);
    for &(dx, dy, _, _, feature, improvement, bonus) in GROUND {
        let q = at(&g, capital.0 + dx, capital.1 + dy);
        for name in [feature, bonus, improvement, "ROUTE_ROAD"] {
            set_ground(&mut g, q, name);
        }
        g.plot_set_owner(q, Some(P0), false, true);
    }
    let q = g.city_plot(c0);
    g.plot_set_w_of_river(q, true, Some(CardinalDirectionType::CARDINALDIRECTION_SOUTH));
    set_ground(&mut g, foes[0], "FEATURE_FOREST");
    let (work, field, siege, water, foe_water) = (at(&g, 7, 6), at(&g, 9, 7), at(&g, 15, 7), at(&g, 9, 1), at(&g, 10, 1));
    g.plot_set_owner(field, Some(P0), false, true);
    set_ground(&mut g, water, "BONUS_FISH");
    g.update_plot_groups();
    // Every specialist of the great people's kinds works in the capital.
    for s in ["SPECIALIST_PRIEST", "SPECIALIST_ARTIST", "SPECIALIST_SCIENTIST", "SPECIALIST_MERCHANT", "SPECIALIST_ENGINEER"] {
        if let Some(s) = d.ty::<SpecialistType>(s) {
            g.city_change_free_specialist_count(c0, s, 1);
        }
    }
    for p in [P0, P1, P2] {
        g.players[p].gold = 3000;
    }
    for (i, &t) in teams.iter().enumerate() {
        for &u in &teams[i + 1..] {
            g.team_meet(t, u, false);
        }
    }
    g.team_declare_war(teams[0], teams[1], false, None);
    g.team_sign_open_borders(teams[0], teams[2]);

    let home = g.city_plot(c0);
    let troops: [(PlayerId, PlotIdx, &[&str]); 9] = [
        (P0, home, &["UNIT_HUNTER", "UNIT_HORSEMAN", "UNIT_CATAPULT", "UNIT_ADEPT", "UNIT_DISCIPLE_THE_ORDER", "UNIT_WOLF", "UNIT_HILL_GIANT", "UNIT_SETTLER"]),
        (P0, work, &["UNIT_WORKER"]),
        (P0, field, &["UNIT_AXEMAN", "UNIT_ARCHER"]),
        (P0, siege, &["UNIT_AXEMAN", "UNIT_CATAPULT", "UNIT_ADEPT"]),
        (P0, water, &["UNIT_TRIREME"]),
        (P1, foes[0], &["UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_HORSEMAN", "UNIT_HUNTER", "UNIT_ADEPT"]),
        (barb, foes[1], &["UNIT_SKELETON", "UNIT_WOLF", "UNIT_HILL_GIANT"]),
        (P1, foes[2], &["UNIT_CATAPULT", "UNIT_DISCIPLE_THE_ORDER", "UNIT_WOOD_GOLEM"]),
        (P1, foe_water, &["UNIT_TRIREME"]),
    ];
    for (p, q, names) in troops {
        for name in names {
            let _ = put_unit(&mut g, p, name, q);
        }
    }
    let enemy_city = g.city_plot(e0);
    let _ = put_unit(&mut g, P1, "UNIT_ARCHER", enemy_city);
    let theirs = g.city_plot(f0);
    let _ = put_unit(&mut g, P2, "UNIT_ARCHER", theirs);

    let mut s = Scene { g, c0, c1, c2, e0, f0, work, field, siege, water, foes, foe_water, ground, actor: None, focus: Vec::new() };
    if let Some(name) = &plan.actor {
        let (q, _) = s.at(&plan.place);
        s.actor = put_unit(&mut s.g, P0, name, q);
        s.focus.extend(s.actor);
    }
    for q in [field, siege, foes[0], foes[2]] {
        form(&mut s.g, q);
    }
    s
}

/// Makes the units on `q` that can be one army an army, so that they fight as squads.
fn form(g: &mut Game, q: PlotIdx) {
    let Some(&first) = g.map.plots[q].units.first() else { return };
    let owner = g.units[first].owner;
    let units: Vec<UnitId> = g.map.plots[q].units.iter().copied().filter(|&u| g.units[u].owner == owner && g.units[u].army.is_none() && g.unit_is_army_unit(u)).collect();
    if units.len() > 1 {
        let _ = g.army_form(owner, &units);
    }
    g.player_army_sync(owner);
    g.player_squad_sync(owner);
}

/// [`base`] with the plan's conditions met.
fn scene(d: &'static GameData, plan: &Plan, start: Option<&mut Obs>) -> Scene {
    let mut s = base(d, plan, start);
    for line in plan.around.iter().chain(&plan.steps) {
        step(&mut s, line);
    }
    s
}

/// Player 0 has religion `r` in its two large cities, its holy city the capital.
fn give_religion(s: &mut Scene, r: ReligionType) {
    if !s.g.is_religion_founded(r) {
        s.g.make_religion_founded(r, P0);
        s.g.set_holy_city(r, Some(s.c0), false);
    }
    for c in [s.c0, s.c1] {
        s.g.city_set_has_religion(c, r, true, false, false);
    }
}

/// Makes one condition true (`Plan::steps`).
fn step(s: &mut Scene, line: &str) {
    let d = s.g.d;
    let mut words = line.split(' ');
    let kind = words.next().unwrap_or("");
    let name = words.next().unwrap_or("");
    let n: i32 = name.parse().unwrap_or(0);
    let count: i32 = words.next().and_then(|w| w.parse().ok()).unwrap_or(1);
    let here = s.actor.filter(|&u| s.g.units.contains(u)).map_or(s.work, |u| s.g.unit_plot(u));
    let team = s.g.players[P0].team;
    match kind {
        "tech" => {
            if let Some(t) = d.ty::<TechType>(name) {
                s.g.team_set_has_tech(team, t, true, Some(P0), false, false);
            }
        }
        "religion" | "state" => {
            if let Some(r) = d.ty::<ReligionType>(name) {
                give_religion(s, r);
                if kind == "state" {
                    s.g.player_convert(P0, Some(r));
                }
            }
        }
        "unitreligion" => {
            if let (Some(r), Some(u)) = (d.ty::<ReligionType>(name), s.actor) {
                s.g.units[u].religion = Some(r);
            }
        }
        "building" => {
            if let Some(b) = d.ty::<BuildingType>(name) {
                for c in [s.c0, s.c1] {
                    s.g.city_set_num_real_building(c, b, 1);
                }
            }
        }
        "bclass" => {
            let b = d.ty::<BuildingClassType>(name).and_then(|class| {
                let civ = s.g.player_get_civilization_type(P0)?;
                d.civ_building(civ, class).or(d.building_classes[class].default_building_index)
            });
            if let Some(b) = b {
                for c in s.g.players[P0].cities.clone().into_iter().take(count.max(2) as usize) {
                    s.g.city_set_num_real_building(c, b, 1);
                }
            }
        }
        "bonus" => {
            if let Some(b) = d.ty::<BonusType>(name) {
                for t in [d.bonuses[b].tech_reveal, d.bonuses[b].tech_city_trade].into_iter().flatten() {
                    s.g.team_set_has_tech(team, t, true, Some(P0), false, false);
                }
                for c in [s.c0, s.c1] {
                    s.g.city_change_free_bonus(c, b, 1);
                }
            }
        }
        "plotbonus" => {
            if let Some(b) = d.ty::<BonusType>(name) {
                for t in [d.bonuses[b].tech_reveal, d.bonuses[b].tech_city_trade].into_iter().flatten() {
                    s.g.team_set_has_tech(team, t, true, Some(P0), false, false);
                }
                s.g.plot_set_bonus_type(s.work, Some(b));
                s.g.plot_set_bonus_type(s.water, Some(b));
            }
        }
        "civic" => {
            if let Some(c) = d.ty::<CivicType>(name) {
                if let Some(o) = d.civics[c].civic_option_type {
                    s.g.player_set_civics(P0, o, Some(c));
                }
            }
        }
        "trait" => {
            if let Some(t) = d.ty::<TraitType>(name) {
                s.g.player_set_has_trait(P0, t, true);
            }
        }
        "promotion" => {
            if let (Some(p), Some(u)) = (d.ty::<PromotionType>(name), s.actor) {
                s.g.unit_set_has_promotion(u, p, true);
            }
        }
        "stackpromotion" => {
            if let (Some(p), Some(u)) = (d.ty::<PromotionType>(name), put_unit(&mut s.g, P0, "UNIT_WARRIOR", here)) {
                s.g.unit_set_has_promotion(u, p, true);
            }
        }
        // A promotion the spell takes away: on the caster's companions and on the enemies.
        "afflict" => {
            if let Some(p) = d.ty::<PromotionType>(name) {
                let mut units = s.g.map.plots[here].units.clone();
                units.extend(s.g.map.plots[s.foes[0]].units.iter().copied());
                for u in units {
                    if s.g.units.contains(u) {
                        s.g.unit_set_has_promotion(u, p, true);
                    }
                }
            }
        }
        "stackunit" => {
            let _ = put_unit(&mut s.g, P0, name, here);
        }
        "ownunit" => {
            let q = s.g.city_plot(s.c0);
            let sea = d.ty::<UnitType>(name).is_some_and(|u| d.units[u].domain_type == Some(DomainType::DOMAIN_SEA));
            let _ = put_unit(&mut s.g, P0, name, if sea { s.water } else { q });
        }
        "level" => {
            if let Some(u) = s.actor {
                s.g.unit_set_level(u, n);
            }
        }
        "experience" => {
            if let Some(u) = s.actor {
                s.g.unit_set_experience(u, n, -1);
                s.g.unit_set_promotion_ready(u, true);
            }
        }
        "unitlevel" => s.g.players[P0].highest_unit_level = n,
        "counter" => {
            let now = s.g.get_global_counter();
            s.g.change_global_counter(n - now);
        }
        "cities" => {
            for (x, y) in [(6, 10), (12, 4), (13, 8), (3, 3), (9, 10), (12, 2), (15, 10), (18, 2), (21, 8), (2, 7)] {
                if s.g.players[P0].cities.len() as i32 >= n {
                    break;
                }
                s.g.player_init_city(P0, x, y, true, true);
            }
        }
        "alignment" => {
            if let Some(a) = d.ty::<AlignmentType>(name) {
                s.g.players[P0].alignment = Some(a);
            }
        }
        "improvement" | "feature" => set_ground(&mut s.g, here, name),
        "ground" => {
            for q in [s.work, s.field, s.foes[1]] {
                set_ground(&mut s.g, q, name);
            }
        }
        "specialist" => {
            if let Some(sp) = d.ty::<SpecialistType>(name) {
                s.g.city_change_free_specialist_count(s.c0, sp, 1);
            }
        }
        "project" => {
            if let Some(p) = d.ty::<ProjectType>(name) {
                s.g.team_change_project_count(team, p, 1);
            }
        }
        "ritual" => {
            if let Some(r) = d.ty::<ProjectType>(name) {
                if d.projects[r].world_ritual {
                    s.g.players[P0].world_ritual_pending = Some(r);
                } else {
                    s.g.cities[s.c0].ritual_charges.push(r);
                }
            }
        }
        "slavetrade" => {
            for v in d.vote_sources.keys() {
                if let Some(c) = d.vote_sources[v].civic {
                    if let Some(o) = d.civics[c].civic_option_type {
                        s.g.player_set_civics(P0, o, Some(c));
                    }
                }
                s.g.players[P0].loyal_member[v] = true;
                s.g.slave_trade[v] = true;
                if s.g.player_is_slave_trade(P0) {
                    break;
                }
            }
        }
        _ => {}
    }
}

/// Why the rules refuse the entity in this scene, as the debug text of their refusal; `None` when
/// they allow it.
fn refusal(s: &Scene, city: CityId, table: &str, name: &str) -> Option<String> {
    let (g, d) = (&s.g, s.g.d);
    match table {
        "units" => {
            let u = d.ty::<UnitType>(name)?;
            let why = g.city_train_refusal(city, u, false, false, false, false).map(|r| format!("{r:?}"))?;
            // Never trained, only upgraded to: an upgrade's check of the city asks for the rest of
            // its prerequisites.
            if why.starts_with("MinLevel") || why.contains("NoProductionCost") {
                return g.city_upgrade_refusal_as(city, u, false, false, true, true, None).map(|r| format!("{r:?}"));
            }
            Some(why)
        }
        "buildings" => {
            let b = d.ty::<BuildingType>(name)?;
            g.city_construct_refusal(city, b, false, false, false).map(|r| format!("{r:?}"))
        }
        "projects" => {
            let p = d.ty::<ProjectType>(name)?;
            g.city_create_refusal(city, p, false, false).map(|r| format!("{r:?}"))
        }
        "civics" => {
            let c = d.ty::<CivicType>(name)?;
            g.player_civic_refusal(P0, c).map(|r| format!("{r:?}"))
        }
        "techs" => {
            let t = d.ty::<TechType>(name)?;
            if let Some(r) = g.player_ever_research_refusal(P0, t) {
                return Some(format!("{r:?}"));
            }
            (!g.player_can_research(P0, t)).then(|| "NotResearchable".to_string())
        }
        "promotions" => {
            let p = d.ty::<PromotionType>(name)?;
            g.unit_promote_refusal(s.actor?, Some(p), None).map(|r| format!("{r:?}"))
        }
        "spells" => {
            let sp = d.ty::<SpellType>(name)?;
            g.unit_cast_refusal(s.actor?, sp, false).map(|r| format!("{r:?}"))
        }
        _ => None,
    }
}

impl Scene {
    /// Player 0's newest unit of type `ty`.
    fn newest(&self, ty: UnitType) -> Option<UnitId> {
        self.g.players[P0].units.iter().copied().filter(|&u| self.g.units[u].unit_type == ty).max()
    }
}

/// Uses the entity through the rules (`Plan::act`). The lines say how it went.
fn act(s: &mut Scene, plan: &Plan) -> Vec<String> {
    let d = s.g.d;
    let mut how: Vec<String> = Vec::new();
    for line in &plan.act {
        let mut words = line.split(' ');
        let kind = words.next().unwrap_or("");
        let name = words.next().unwrap_or("");
        let with = words.next().unwrap_or("");
        let team = s.g.players[P0].team;
        let (_, city) = s.at(&plan.place);
        match kind {
            // The game starts with it: [`base`] did it.
            "start" => how.push("the game starts with it".into()),
            "civic" => {
                if let Some(c) = d.ty::<CivicType>(name) {
                    if let Some(o) = d.civics[c].civic_option_type {
                        s.g.player_set_civics(P0, o, Some(c));
                        how.push("adopted".into());
                    }
                }
            }
            "unit" => {
                if let Some(u) = d.ty::<UnitType>(name) {
                    s.g.city_push_order(city, OrderType::ORDER_TRAIN, u.i(), -1, false, false, false, true);
                    s.g.city_pop_order(city, 0, true, false);
                    match s.newest(u) {
                        Some(made) => {
                            s.focus.push(made);
                            how.push("trained in a city".into());
                        }
                        None => how.push("its order left no unit".into()),
                    }
                    let q = if plan.place == "water" { s.water } else { s.field };
                    if let Some(made) = put_unit(&mut s.g, P0, name, q) {
                        s.focus.push(made);
                        how.push("placed with the field army".into());
                    }
                    form(&mut s.g, q);
                }
            }
            "building" => {
                if let Some(b) = d.ty::<BuildingType>(name) {
                    s.g.city_push_order(city, OrderType::ORDER_CONSTRUCT, b.i(), -1, false, false, false, true);
                    s.g.city_pop_order(city, 0, true, false);
                    if s.g.cities.contains(city) && s.g.cities[city].num_real_building[b] == 0 {
                        s.g.city_set_num_real_building(city, b, 1);
                        how.push("given to a city (its order left no building)".into());
                    } else {
                        how.push("constructed in a city".into());
                    }
                }
            }
            "project" => {
                if let Some(p) = d.ty::<ProjectType>(name) {
                    s.g.city_push_order(city, OrderType::ORDER_CREATE, p.i(), -1, false, false, false, true);
                    s.g.city_pop_order(city, 0, true, false);
                    how.push("completed in a city".into());
                    if s.g.player_grant_world_ritual_pending(P0).is_some() || s.g.players[P0].world_ritual_pending.is_some() {
                        let fired = s.g.player_fire_world_spell(P0, None);
                        how.push(if fired { "its world spell took effect" } else { "its world spell waits for a target" }.into());
                    }
                }
            }
            "tech" => {
                if let Some(t) = d.ty::<TechType>(name) {
                    s.g.team_set_has_tech(team, t, true, Some(P0), true, false);
                    how.push("researched first of all".into());
                }
            }
            "trait" => {
                if let Some(t) = d.ty::<TraitType>(name) {
                    s.g.player_set_has_trait(P0, t, true);
                    how.push("given to player 0".into());
                }
            }
            "promotion" => {
                if let Some(p) = d.ty::<PromotionType>(name) {
                    let mut units: Vec<UnitId> = s.actor.into_iter().collect();
                    for q in [s.field, s.g.city_plot(s.c0), s.water] {
                        units.extend(s.g.map.plots[q].units.iter().copied().filter(|&u| s.g.units[u].owner == P0));
                    }
                    let mut n = 0;
                    for u in units {
                        if s.g.units.contains(u) && !s.g.unit_is_city_guard(u) {
                            s.g.unit_set_has_promotion(u, p, true);
                            n += 1;
                        }
                    }
                    how.push(format!("given to {n} units"));
                }
            }
            "cast" => {
                if let (Some(sp), Some(u)) = (d.ty::<SpellType>(name), s.actor) {
                    match s.g.unit_cast_refusal(u, sp, false) {
                        None => {
                            let target = s.g.unit_spell_targets(u, sp).first().copied();
                            match target {
                                Some(t) => {
                                    s.g.unit_cast_at(u, sp, t);
                                    how.push(format!("cast at {}", kind_of(&format!("{t:?}"))));
                                }
                                None => {
                                    s.g.unit_cast(u, sp);
                                    how.push("cast".into());
                                }
                            }
                        }
                        Some(why) => {
                            let why = format!("{why:?}");
                            how.push(match why.as_str() {
                                "BattleOnly" => "its caster fights with it".to_string(),
                                "Aura" => "its caster has it as an aura".to_string(),
                                _ => format!("not cast: {why}"),
                            });
                        }
                    }
                }
            }
            "religion" => {
                if let Some(r) = d.ty::<ReligionType>(name) {
                    s.g.player_found_religion(P0, Some(r), r, true);
                    give_religion(s, r);
                    s.g.city_set_has_religion(s.f0, r, true, false, false);
                    s.g.player_convert(P0, Some(r));
                    how.push("founded, spread, and adopted".into());
                }
            }
            "specialist" => {
                if let Some(sp) = d.ty::<SpecialistType>(name) {
                    s.g.city_change_free_specialist_count(s.c0, sp, 2);
                    how.push("two in the capital".into());
                }
            }
            "improvement" | "feature" | "terrain" | "route" => {
                for q in [s.work, s.field, s.foes[1], s.water] {
                    set_ground(&mut s.g, q, name);
                }
                s.g.update_plot_groups();
                how.push("on a worked plot, under both armies, and on water".into());
            }
            "bonus" => {
                if let Some(b) = d.ty::<BonusType>(name) {
                    for q in [s.work, s.water] {
                        s.g.plot_set_bonus_type(q, Some(b));
                        set_ground(&mut s.g, q, with);
                    }
                    set_ground(&mut s.g, s.work, "ROUTE_ROAD");
                    s.g.update_plot_groups();
                    s.g.city_change_free_bonus(s.c1, b, 1);
                    how.push("on worked plots, connected".into());
                }
            }
            "build" => {
                if let Some(b) = d.ty::<BuildType>(name) {
                    let worker = s.g.map.plots[s.work].units.iter().copied().find(|&u| s.g.units[u].owner == P0);
                    let mut done = false;
                    if let Some(u) = worker {
                        for _ in 0..60 {
                            if !s.g.units.contains(u) || !s.g.unit_can_build(u, s.work, b, false) {
                                break;
                            }
                            s.g.units[u].moves = 0;
                            if s.g.unit_build(u, b) {
                                done = true;
                                break;
                            }
                        }
                    }
                    how.push(if done { "built by a worker" } else { "not buildable on the worked plot" }.into());
                }
            }
            "process" => {
                if let Some(p) = d.ty::<ProcessType>(name) {
                    s.g.city_push_order(s.c0, OrderType::ORDER_MAINTAIN, p.i(), -1, false, false, false, true);
                    how.push("the capital's production".into());
                }
            }
            "hurry" => {
                if let (Some(h), Some(u)) = (d.ty::<HurryType>(name), d.ty::<UnitType>("UNIT_AXEMAN")) {
                    s.g.city_push_order(s.c0, OrderType::ORDER_TRAIN, u.i(), -1, false, false, false, true);
                    how.push(if s.g.city_can_hurry(s.c0, h, false) { "hurried a unit" } else { "hurried a unit (without the civic for it)" }.into());
                    s.g.city_hurry(s.c0, h);
                }
            }
            "vote" => {
                if let (Some(v), Some(src)) = (d.ty::<VoteType>(name), d.vote_sources.keys().next()) {
                    for p in [P0, P1, P2] {
                        s.g.players[p].loyal_member[src] = true;
                        if let Some(c) = d.vote_sources[src].civic {
                            if let Some(o) = d.civics[c].civic_option_type {
                                s.g.player_set_civics(p, o, Some(c));
                            }
                        }
                    }
                    let vote_option = VoteSelectionSubData { vote: v, player: Some(P1), city: Some(s.c2), other_player: Some(P2), text: String::new() };
                    let data = VoteTriggeredData { id: VoteId(0), vote_source: src, vote_option };
                    s.g.process_vote(&data, 1);
                    how.push("passed".into());
                }
            }
            "event" | "trigger" => {
                let trigger = d.ty::<EventTriggerType>(if kind == "event" { with } else { name });
                if let Some(t) = trigger {
                    let (x, y) = s.g.map.xy(s.work);
                    let id = s.g.player_init_triggered_data(P0, t, false, Some(s.c0), x, y, Some(P1), Some(s.e0), None, None, None, None);
                    match (kind, id) {
                        ("trigger", Some(id)) => {
                            let data = s.g.players[P0].events_triggered.iter().find(|e| e.id == id).cloned();
                            how.push(format!("triggered: {}", data.map_or(String::new(), |e| cut(&format!("{e:?}"), 300))));
                        }
                        ("trigger", None) => how.push("the rules find nothing to trigger it on".into()),
                        (_, id) => {
                            how.push(if id.is_some() { "chosen when its trigger fired" } else { "chosen (its trigger does not fire here)" }.into());
                            let id = id.unwrap_or_else(|| {
                                let unit = s.g.map.plots[s.field].units.iter().copied().find(|&u| s.g.units[u].owner == P0);
                                let religion = s.g.player_get_state_religion(P0);
                                let data = EventTriggeredData {
                                    id: TriggeredId(0),
                                    trigger: t,
                                    turn: s.g.game_turn(),
                                    player: P0,
                                    city: Some(s.c0),
                                    plot_x: x,
                                    plot_y: y,
                                    unit,
                                    other_player: Some(P1),
                                    other_player_city: Some(s.e0),
                                    religion,
                                    corporation: None,
                                    building: None,
                                    text: String::new(),
                                    global_text: String::new(),
                                };
                                s.g.player_add_event_triggered(P0, data)
                            });
                            if let Some(e) = d.ty::<EventType>(name) {
                                s.g.player_apply_event(P0, e, id, true);
                            }
                        }
                    }
                }
            }
            _ => how.push(format!("unknown act {line}")),
        }
    }
    s.focus.sort();
    s.focus.dedup();
    how
}

/// The variant name of a debug text (`Plot(PlotIdx(5))`: `Plot`).
fn kind_of(s: &str) -> &str {
    s.split(['(', ' ', '{']).next().unwrap_or(s)
}

// ----------------------------------------------------------------------------- the observations

/// Named values, in the order they were asked. A name with `()` is a rule asked of the game, one
/// without is a stored field.
#[derive(Default)]
struct Obs {
    list: Vec<(String, String)>,
}

impl Obs {
    fn put(&mut self, who: &str, what: &str, f: &dyn Fn() -> String) {
        let v = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| "panics".to_string());
        self.list.push((format!("{who}.{what}"), v));
    }

    /// The fields of a struct's debug text, each its own value.
    fn fields(&mut self, who: &str, text: &str) {
        let inner = text.split_once('{').map_or(text, |(_, r)| r);
        let inner = inner.trim_end().strip_suffix('}').unwrap_or(inner);
        for part in split_top(inner) {
            if let Some((k, v)) = part.split_once(": ") {
                self.list.push((format!("{who}.{}", k.trim()), v.to_string()));
            }
        }
    }
}

impl Obs {
    /// Numbers the names that repeat: observations are compared by name, and of two with one name
    /// only the last would be.
    fn unique(mut self) -> Obs {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (k, _) in &mut self.list {
            let n = seen.entry(k.clone()).or_insert(0);
            *n += 1;
            if *n > 1 {
                *k = format!("({n}) {k}");
            }
        }
        self
    }
}

/// `s` cut at its commas outside brackets and quotes.
fn split_top(s: &str) -> Vec<&str> {
    let (mut depth, mut start, mut quoted, mut escaped) = (0i32, 0usize, false, false);
    let mut out = Vec::new();
    for (i, b) in s.bytes().enumerate() {
        if quoted {
            match b {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => quoted = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = s[start..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// Asks `$g` each of the listed questions about `$args`.
macro_rules! ask {
    ($o:expr, $g:expr, $who:expr, $args:tt, [$($f:ident),+ $(,)?]) => {
        $( $o.put($who, concat!(stringify!($f), "()"), &|| format!("{:?}", $g.$f $args)); )+
    };
}

/// Stored fields of the game itself.
macro_rules! keep {
    ($o:expr, $g:expr, [$($f:ident),+ $(,)?]) => {
        $( $o.put("game", stringify!($f), &|| format!("{:?}", $g.$f)); )+
    };
}

fn unit_name(g: &Game, u: UnitId) -> String {
    let unit = &g.units[u];
    format!("p{} unit#{} {}", unit.owner.0, u.0, g.d.type_name(unit.unit_type))
}

fn plot_name(g: &Game, q: PlotIdx) -> String {
    let (x, y) = g.map.xy(q);
    format!("plot {x},{y}")
}

fn type_list<T: InfoId>(d: &GameData, items: impl Iterator<Item = T>) -> String {
    let names: Vec<&str> = items.map(|t| d.type_name(t)).collect();
    format!("[{}]", names.join(", "))
}

/// The game as the rules start it, on a generated map.
fn observe_start(o: &mut Obs, g: &Game) {
    let plots = |f: &dyn Fn(PlotIdx) -> String| g.map.plot_ids().map(f).collect::<Vec<_>>().join(", ");
    o.put("start", "terrains()", &|| format!("[{}]", plots(&|q| format!("{:?}{:?}", g.map.plots[q].plot_type, g.map.plots[q].terrain_type))));
    o.put("start", "features()", &|| format!("[{}]", plots(&|q| format!("{:?}", g.map.plots[q].feature_type))));
    o.put("start", "bonuses()", &|| format!("[{}]", plots(&|q| format!("{:?}", g.map.plots[q].bonus_type))));
    o.put("start", "improvements()", &|| format!("[{}]", plots(&|q| format!("{:?}", g.map.plots[q].improvement_type))));
    for p in g.player_ids() {
        let who = format!("start p{}", p.0);
        o.put(&who, "units()", &|| type_list(g.d, g.players[p].units.iter().map(|&u| g.units[u].unit_type)));
        o.put(&who, "place()", &|| format!("{:?}", (g.players[p].starting_x, g.players[p].starting_y)));
        o.put(&who, "techs()", &|| type_list(g.d, g.d.techs.keys().filter(|&t| g.player_is_has_tech(p, t))));
        o.put(&who, "squads()", &|| format!("{:?}", g.squads.iter().filter(|(_, s)| format!("{s:?}").contains(&format!("{p:?}"))).count()));
        o.fields(&who, &format!("{:?}", g.players[p]));
    }
    o.put("start", "inactive_triggers()", &|| type_list(g.d, g.inactive_triggers.iter().copied()));
}

/// Everything asked of a scene: the stored fields of every player, team, city, unit and plot, and
/// what the rules answer about them.
fn observe(s: &Scene, focus: (&str, &str)) -> Obs {
    let mut out = Obs::default();
    let o = &mut out;
    let g = &s.g;
    let d = g.d;
    ask!(o, g, "game", (), [
            armageddon_timer_turns, armageddon_turn_limit, armageddon_began, armageddon_turns_left,
            most_cultured_city, contract_project, infernal_player, mortal_winners, demonic_winners,
            averted_winners, carcosa_garrison_unit, squad_places, commission_places, city_specialty_manas,
            doom_clock_turns, doom_clock_calc, doom_event_turns, doom_tally, doom_events, doom_needed, doom_final, doom_locked, doom_averted, doom_over, winter_turns, winter_turns_left, engage_assault_battles, engage_squad_slots, planar_gate_rate, planar_gate_limit, wild_gate_limit, wild_gate_creature,
            py_is_victory_test, grace_bound, world_rituals, num_players, num_teams, barbarian_player,
            barbarian_team, num_civ_players, num_civ_teams, game_turn, max_turns, max_city_elimination,
            target_score, game_speed_type, calendar, num_human_players, is_network_multi_player,
            is_game_multi_player, is_simultaneous_team_turns, barbarian_first_turn, barbarian_band_size,
            python_is_bonus_ignore_latitudes, game_turn_year, is_free_trade, is_no_nukes,
            circumnavigation_available, count_civ_players_alive, count_civ_players_ever_alive,
            count_civ_teams_alive, count_civ_teams_ever_alive, count_human_players_alive, count_total_civ_power,
            count_total_nuke_units, count_num_human_game_turn_active, num_civ_cities, is_team_game,
            golden_age_length, best_land_unit_rating, world_score_shares, can_train_nukes, cultural_victory_valid,
            cultural_victory_culture_level, get_global_counter, get_max_global_counter, sea_range_cache_stale,
            outpost_raise_cost, outpost_net_cache_stale, at_turn_boundary, sea_control_stale, caravan_unit_type,
            trade_stale, trade_unsound, gift_tier, gift_steps,
    ]);
    keep!(o, g, [
        global_counter, max_global_counter, trade_routes, free_trade_count, no_nukes_count, num_cities, total_population,
        event_triggered, gambling_ring, no_bonus, slave_trade, smuggling_ring, unit_created_count, unit_class_created_count,
        building_class_created_count, project_created_count, force_civic_count, vote_outcome, religion_game_turn_founded,
        special_unit_valid, special_building_valid, religion_slot_taken, holy_city, great_people_born, plot_extra_yields,
        plot_extra_costs, vote_source_religions, inactive_triggers, shrine_building, doom, armageddon, area_effects, delves, wild_gates,
        ritual_sight, winner, game_state, best_land_unit, player_score, deals,
    ]);
    for r in d.religions.keys() {
        ask!(o, g, &format!("game {}", d.type_name(r)), (r), [
            is_religion_founded, get_holy_city, count_religion_levels, calculate_religion_percent,
            is_religion_disabled,
        ]);
    }

    for p in g.player_ids() {
        let who = format!("p{}", p.0);
        o.fields(&who, &format!("{:?}", g.players[p]));
        if p == P2 {
            continue;
        }
        ask!(o, g, &who, (p), [
            player_altar_stage, player_mastery_towers, player_sides, player_commission_civic, player_commission_cap,
            player_commissions_on_adoption, player_commission_cap_calc, player_commissions, fleet_patrol_seas,
            player_pool_musters, player_muster_pool_full, player_muster_pool_calc, player_squad_places,
            squad_bodies_to_sort, player_commission_places, player_soldier_tally, player_soldier_curve_cost,
            player_planar_gates, player_gate_creatures, player_gate_creature_limit, player_soldier_upkeep_calc, player_waypoint_units, player_num_city_guards, player_unit_rush_gold,
            player_is_crusade_host, player_is_host_slot, player_doom_sight, player_is_elohim, legion_civ_choices,
            player_no_war_weariness, player_border_stops_enemies, player_conquest_keeps_all,
            player_naval_capture_percent, py_calculate_score, player_storm, player_world_ritual,
            player_world_ritual_net_completions, player_world_cast_due, is_civ_player_slot, player_governing_civic,
            player_civics_govern, player_governed_cities, player_governor_diagnoses, player_get_num_outposts,
            player_num_real_cities, player_get_capital_city, player_get_num_government_centers,
            player_count_num_coastal_cities, player_count_total_culture, player_get_num_settlements,
            player_is_anarchy, player_get_religion_anarchy_length, player_is_state_religion,
            player_get_state_religion, player_is_no_non_state_religion_spread, player_can_change_religion,
            player_count_holy_cities, player_count_total_has_religion, player_count_headquarters,
            player_is_gambling_ring, player_is_slave_trade, player_is_smuggling_ring,
            player_is_no_diplomacy_with_enemies, player_can_receive_trade_city,
            player_count_potential_foreign_trade_cities_connected, player_calculate_unit_cost_breakdown,
            player_calculate_unit_cost, player_calculate_unit_supply, player_calculate_unit_supply_breakdown,
            player_calculate_pre_inflated_costs, player_calculate_inflation_rate, player_calculate_inflated_costs,
            player_calculate_base_net_gold, player_calculate_gold_rate, player_calculate_total_commerce,
            player_get_total_maintenance, player_is_research, player_get_current_research,
            player_is_current_research_repeat, player_is_no_research_available, player_is_golden_age,
            player_get_golden_age_length, player_is_no_foreign_trade, player_is_no_corporations,
            player_is_no_foreign_corporations, player_is_military_food_production,
            player_is_no_unhealthy_population, player_is_building_only_healthy,
            player_get_war_weariness_percent_anger, player_inspiration_next_turn, player_get_starting_plot,
            player_get_handicap_type, player_get_civilization_type, player_get_leader_type, player_is_barbarian,
            player_is_minor_civ, player_get_name, player_get_civilization_description,
            player_get_civilization_short_description, player_get_civilization_adjective, player_is_pirate,
            player_has_auto_unit, player_is_turn_done, player_get_real_population,
            player_units_required_for_golden_age, player_units_golden_age_ready,
            player_get_domestic_great_general_rate_modifier, player_can_pop_rush,
            player_get_improvement_upgrade_rate, player_raid_wars_over_cap, player_route_limit,
            player_coastal_route_extra, player_routes_used, player_routes, player_master, player_vassals,
            player_vassal_resources_sent, player_vassal_resources_received, player_vassal_tribute_percent,
            player_vassal_tribute_total_sent_x100, player_vassal_tribute_total_received_x100,
            player_vassal_single_tribute_calc, player_vassal_tribute_calc, player_vassal_field_target,
            player_vassal_field_soldiers, player_vassal_military_status, player_workers_automated,
        ]);
        o.put(&who, "player_great_people_threshold()", &|| format!("{:?}", g.player_great_people_threshold(p, false)));
        o.put(&who, "player_calculate_score()", &|| format!("{:?}", g.player_calculate_score(p, true, false)));
        o.put(&who, "player_get_best_route()", &|| format!("{:?}", g.player_get_best_route(p, None)));
        o.put(&who, "player_get_growth_threshold()", &|| format!("{:?}", g.player_get_growth_threshold(p, 8)));
        for c in (0..CommerceType::NUM).map(CommerceType::from_usize) {
            ask!(o, g, &format!("{who} {}", d.type_name(c)), (p, c), [
            player_get_commerce_rate, player_is_commerce_flexible, player_vassal_tribute_out_x100,
            player_vassal_tribute_in_x100,
            ]);
        }
        for y in (0..YieldType::NUM).map(YieldType::from_usize) {
            ask!(o, g, &format!("{who} {}", d.type_name(y)), (p, y), [player_calculate_total_yield]);
        }
        for sp in d.specialists.keys() {
            let who = format!("{who} {}", d.type_name(sp));
            ask!(o, g, &who, (p, sp), [player_is_specialist_valid]);
            o.put(&who, "yields()", &|| format!("{:?}", [YieldType::YIELD_FOOD, YieldType::YIELD_PRODUCTION, YieldType::YIELD_COMMERCE].map(|y| g.player_specialist_yield(p, sp, y))));
            o.put(&who, "commerces()", &|| format!("{:?}", (0..CommerceType::NUM).map(|c| g.player_specialist_commerce(p, sp, CommerceType::from_usize(c))).collect::<Vec<_>>()));
        }
        for h in d.hurries.keys() {
            ask!(o, g, &format!("{who} {}", d.type_name(h)), (p, h), [player_can_hurry]);
        }
        for q in [P0, P1] {
            if p != q {
                ask!(o, g, &format!("{who} with p{}", q.0), (p, q), [
            player_can_contact, player_can_trade_network_with, player_get_num_trade_bonus_imports,
            player_can_have_trade_routes_with, gifts_value, tribute_relations, demand_pause, demands_value,
            player_is_master_of,
                ]);
            }
        }
        o.put(&who, "civics allowed()", &|| type_list(d, d.civics.keys().filter(|&c| g.player_can_do_civics(p, Some(c)))));
        o.put(&who, "civic upkeep()", &|| format!("{:?}", d.civics.keys().map(|c| g.player_get_single_civic_upkeep(p, Some(c), true)).collect::<Vec<_>>()));
        o.put(&who, "civic anger()", &|| format!("{:?}", d.civics.keys().map(|c| g.player_get_civic_percent_anger(p, c, false)).collect::<Vec<_>>()));
        o.put(&who, "research allowed()", &|| type_list(d, d.techs.keys().filter(|&t| g.player_can_research(p, t))));
        o.put(&who, "research costs()", &|| format!("{:?}", d.techs.keys().map(|t| g.team_get_research_cost(g.players[p].team, t)).collect::<Vec<_>>()));
        o.put(&who, "research bonus()", &|| format!("{:?}", d.techs.keys().map(|t| g.player_tech_research_bonus_percent(p, t)).collect::<Vec<_>>()));
        o.put(&who, "bonuses had()", &|| format!("{:?}", d.bonuses.keys().map(|b| g.player_get_num_available_bonuses(p, b)).collect::<Vec<_>>()));
        o.put(&who, "religions allowed()", &|| type_list(d, d.religions.keys().filter(|&r| g.player_can_do_religion(p, r))));
        o.put(&who, "unit costs()", &|| format!("{:?}", d.units.keys().map(|u| g.player_get_production_needed_unit(p, u)).collect::<Vec<_>>()));
        o.put(&who, "unit modifiers()", &|| format!("{:?}", d.units.keys().map(|u| g.player_get_production_modifier_unit(p, u)).collect::<Vec<_>>()));
        o.put(&who, "building costs()", &|| format!("{:?}", d.buildings.keys().map(|b| g.player_get_production_needed_building(p, b)).collect::<Vec<_>>()));
        o.put(&who, "building modifiers()", &|| format!("{:?}", d.buildings.keys().map(|b| g.player_get_production_modifier_building(p, b)).collect::<Vec<_>>()));
        o.put(&who, "project costs()", &|| format!("{:?}", d.projects.keys().map(|b| g.player_get_production_needed_project(p, b)).collect::<Vec<_>>()));
        o.put(&who, "project modifier()", &|| g.player_get_production_modifier_project(p).to_string());
    }

    for t in g.team_ids() {
        let who = format!("team{}", t.0);
        o.fields(&who, &format!("{:?}", g.teams[t]));
        ask!(o, g, &who, (t), [
            team_has_contract, team_sides, team_squad_places, team_is_crusade_host, team_peak_movement,
            team_strait_crossing, is_civ_team_slot, team_sea_exempt, team_sea_range, team_has_sailing,
            raid_war_team_name, team_label, team_has_met_human, team_is_a_vassal, team_is_alive, team_is_ever_alive,
            team_is_human, team_is_barbarian, team_is_minor_civ, team_get_leader_id, team_get_secretary_id,
            team_get_handicap_type, team_get_name, team_is_turn_active, team_get_assets, team_get_defensive_power,
            team_get_enemy_power, team_get_num_nuke_units, team_count_total_culture, team_is_map_trading,
            team_is_gold_trading, team_is_open_borders_trading, team_is_defensive_pact_trading,
            team_is_permanent_alliance_trading, team_is_vassal_state_trading, team_is_river_trade,
            team_is_bridge_building, team_is_irrigation, team_is_ignore_irrigation, team_is_water_work,
            team_is_extra_water_see_from, team_master, team_bloc_leader, team_has_vassals, team_leader_player,
        ]);
        for u in g.team_ids() {
            if t != u && t.0 < 2 {
                ask!(o, g, &format!("{who} with team{}", u.0), (t, u), [
            team_casus_belli, team_war_standing, team_declare_war_standing, team_war_weariness_percent,
            team_pacts_answer, team_defensive_power_against, team_is_port_team, team_war_kind, team_in_raid_war,
            team_at_full_war, team_raid_side, team_declare_raid_refusal, team_can_declare_raid,
            team_raid_squads_abroad, team_bloc_raid_squads_abroad, team_raid_quiet_turns_left, team_has_truce,
            team_can_declare_war, team_declare_war_refusal, team_wars_after_declaring, team_can_contact,
            team_can_sign_defensive_pact, team_is_free_trade, team_is_open_borders, team_is_parent,
            team_ai_is_chosen_war, team_ai_is_sneak_attack_preparing, team_ai_is_sneak_attack_ready,
            team_ai_share_war, team_is_stolen_visibility, at_war, team_same_bloc,
                ]);
            }
        }
    }

    for (c, city) in g.cities.iter() {
        let who = format!("p{} city#{}", city.owner.0, c.0);
        o.fields(&who, &format!("{city:?}"));
        if city.owner == P2 {
            continue;
        }
        ask!(o, g, &who, (c), [
            city_is_lifeboat, city_is_lifeboat_site, city_is_carcosa, city_raze_protected, city_garrison_units,
            city_muster_levy, city_is_any_headquarters, city_has_active_world_wonder, city_corporation_count,
            city_is_government_center, city_maintenance, city_calculate_distance_maintenance,
            city_calculate_distance_maintenance_times100, city_calculate_num_cities_maintenance_times100,
            city_calculate_colony_maintenance_times100, city_calculate_corporation_maintenance_times100,
            city_calculate_base_maintenance_times100, city_is_power, city_is_area_clean_power, city_is_dirty_power,
            city_natural_defense, city_guard_muster_change, city_has_population_commerce,
            city_count_num_water_plots, city_count_num_river_plots, city_can_join, city_food_turns_left,
            city_no_military_percent_anger, city_culture_percent_anger, city_religion_percent_anger,
            city_war_weariness_percent_anger, city_largest_city_happiness, city_vassal_happiness,
            city_vassal_unhappiness, city_happy_level, city_visible_population, city_total_free_specialists,
            city_extra_population, city_extra_specialists, city_extra_free_specialists,
            city_total_good_building_health, city_total_bad_building_health, city_good_health,
            city_growth_threshold, city_real_population, city_great_people_rate,
            city_total_great_people_rate_modifier, city_military_happiness, city_flat_defy_resolution_anger_length,
            city_is_no_unhappiness, city_is_no_unhealthy_population, city_is_building_only_healthy,
            city_commerce_happiness, city_is_specialist_forced, city_current_state_religion_happiness,
            city_base_plot_radius, city_num_city_plots, city_ai_is_emphasize_avoid_growth,
            city_ai_is_emphasize_avoid_angry_citizens, city_ai_is_emphasize_avoid_unhealthy_citizens,
            city_ai_is_emphasize_great_people, city_ai_stop_growth, city_guard_units, city_guard_defense,
            city_guard_type, city_guard_cap, city_old_squad, city_guard_muster, city_has_planar_gate, city_gate_creature, city_gate_calc, city_guard_calc,
            city_is_world_wonders_maxed, city_is_team_wonders_maxed, city_is_national_wonders_maxed,
            city_is_buildings_maxed, city_is_production, city_is_production_limited, city_is_production_unit,
            city_is_production_building, city_is_production_project, city_is_production_process,
            city_production_unit, city_production_unit_ai, city_production_building, city_production_project,
            city_production_process, city_general_production_turns_left, city_is_food_production, city_production,
            city_production_needed, city_production_turns_left, city_production_modifier, city_conscript_unit,
            city_conscript_population, city_conscript_min_city_population, city_flat_conscript_anger_length,
            city_can_conscript, city_production_left, city_flat_hurry_anger_length, city_max_hurry_population,
            city_is_unhappy_production, city_investment_garrison, city_investment_besiegers,
            city_investment_required, city_is_invested, city_siege_counts, city_siege_state, city_specialty_classes,
            city_population_growth, city_specialty_draft_ready, city_is_occupation, city_lead_orders,
            city_lead_order_refusal, city_is_auto_raze, city_find_population_rank, city_handicap_type,
            city_civilization_type, city_personality_type, city_is_barbarian, city_is_human, city_is_capital,
            city_is_disorder, city_is_any_holy_city, city_religion_count, city_plot, city_area, city_water_area,
            city_rally_plot, city_team, city_culture_threshold, city_count_total_culture_times100,
            city_find_highest_culture, city_revolt_test_probability, city_wonder, city_stronghold_staff,
            city_is_stronghold, city_stronghold_garrison, city_never_lost, city_first_battle_this_turn,
            city_guard_ranged_resist, city_defender_defense, city_besiegers, city_is_besieged,
            city_legion_cost_percent, city_legion_civ, city_can_pack_up, city_pack_up_refusal, city_head_ritual,
            city_ritual_in_progress, city_head_world_ritual, city_world_ritual_in_progress, city_is_governed,
            city_role, city_role_proposal, city_is_port, city_is_outpost, city_outpost_full, city_outpost_starved,
            outpost_home_ports, outpost_lane, city_countryside, city_sally_squads, city_raiders, city_raid_state,
            city_raid_calc, city_seas, city_harbour, city_is_route_coastal, city_origin_limit, city_origin_used,
            city_routes_from, city_routes_into, city_origin_refusal, route_offers, city_route_trade_x100,
        ]);
        ask!(o, g, &who, (c, false), [city_total_defense, city_defense_modifier, city_food_difference, city_hurry_cost_modifier, city_hurry_cost]);
        ask!(o, g, &who, (c, false, 0), [city_unhealthy_population, city_bad_health, city_health_rate, city_food_consumption]);
        ask!(o, g, &who, (c, 0), [
            city_overcrowding_percent_anger, city_hurry_percent_anger, city_conscript_percent_anger, city_defy_resolution_percent_anger,
            city_unhappy_level, city_angry_population, city_extra_production_difference, city_guard_bombard_pct,
        ]);
        for k in (0..CommerceType::NUM).map(CommerceType::from_usize) {
            ask!(o, g, &format!("{who} {}", d.type_name(k)), (c, k), [
            city_commerce_happiness_by_type, city_ai_is_emphasize_commerce, city_find_commerce_rate_rank,
            city_commerce_rate, city_commerce_rate_times100, city_base_commerce_rate,
            city_base_commerce_rate_times100, city_total_commerce_rate_modifier, city_extra_specialist_commerce,
            ]);
        }
        for y in (0..YieldType::NUM).map(YieldType::from_usize) {
            let who = format!("{who} {}", d.type_name(y));
            ask!(o, g, &who, (c, y), [
            city_best_yield_available, city_ai_is_emphasize_yield, city_find_base_yield_rate_rank,
            city_find_yield_rate_rank, city_yield_rate, city_route_trade_yield,
            ]);
            ask!(o, g, &who, (c, y, 0), [city_base_yield_rate_modifier]);
        }
        for h in d.hurries.keys() {
            let who = format!("{who} {}", d.type_name(h));
            ask!(o, g, &who, (c, h), [
            city_hurry_gold, city_unit_rush_gold, city_hurry_population, city_hurry_production,
            city_hurry_anger_length, city_specialty_can_hurry,
            ]);
            ask!(o, g, &who, (c, h, false), [city_can_hurry]);
        }
        for r in d.religions.keys() {
            ask!(o, g, &format!("{who} {}", d.type_name(r)), (c, r), [
            city_religion_happiness, city_is_holy_city, city_has_shrine,
            ]);
        }
        for sp in d.specialists.keys() {
            ask!(o, g, &format!("{who} {}", d.type_name(sp)), (c, sp, 1), [city_is_specialist_valid]);
        }
        o.put(&who, "bonuses had()", &|| format!("{:?}", d.bonuses.keys().map(|b| g.city_num_bonuses(c, b)).collect::<Vec<_>>()));
        o.put(&who, "building happiness()", &|| format!("{:?}", d.buildings.keys().map(|b| g.city_building_happiness(c, b)).collect::<Vec<_>>()));
        o.put(&who, "building health()", &|| format!("{:?}", d.buildings.keys().map(|b| g.city_building_health(c, b)).collect::<Vec<_>>()));
        if city.owner != P0 {
            continue;
        }
        o.put(&who, "trains()", &|| type_list(d, d.units.keys().filter(|&u| g.city_can_train(c, u, false, false, false, false))));
        o.put(&who, "constructs()", &|| type_list(d, d.buildings.keys().filter(|&b| g.city_can_construct(c, b, false, false, false))));
        o.put(&who, "creates()", &|| type_list(d, d.projects.keys().filter(|&p| g.city_can_create(c, p, false, false))));
        o.put(&who, "maintains()", &|| type_list(d, d.processes.keys().filter(|&p| g.city_can_maintain(c, p, false))));
        o.put(&who, "unit modifiers()", &|| format!("{:?}", d.units.keys().map(|u| g.city_production_modifier_unit(c, u)).collect::<Vec<_>>()));
        o.put(&who, "building modifiers()", &|| format!("{:?}", d.buildings.keys().map(|u| g.city_production_modifier_building(c, u)).collect::<Vec<_>>()));
        o.put(&who, "project modifiers()", &|| format!("{:?}", d.projects.keys().map(|u| g.city_production_modifier_project(c, u)).collect::<Vec<_>>()));
    }

    let places: Vec<PlotIdx> = [s.work, s.field, s.siege, s.water, s.foe_water, g.city_plot(s.c0), g.city_plot(s.c1), g.city_plot(s.e0), g.city_plot(s.f0)]
        .into_iter()
        .chain(s.foes)
        .collect();
    let mut asked: Vec<UnitId> = s.focus.clone();
    // One unit of each type beside them (a worker and a settler have no combat type to tell them
    // apart by).
    let mut kinds: BTreeSet<UnitType> = BTreeSet::new();
    for (u, unit) in g.units.iter() {
        if unit.owner == P0 && !s.focus.contains(&u) && !g.unit_is_city_guard(u) && kinds.insert(unit.unit_type) {
            asked.push(u);
        }
    }
    for (u, unit) in g.units.iter() {
        let who = unit_name(g, u);
        o.fields(&who, &format!("{unit:?}"));
        if !asked.contains(&u) && unit.owner != P1 {
            continue;
        }
        ask!(o, g, &who, (u), [
            unit_promotion_is_automatic, unit_is_fleet_unit, unit_army_domain, unit_is_recon, unit_is_army_unit,
            unit_is_hero, unit_garrison_city, unit_fought_this_turn, unit_in_squads, unit_squad_body,
            unit_squad_place_cost, unit_squad_places, unit_waypoint_eta, unit_is_city_guard, unit_guard_city,
            unit_is_siege_hungry, unit_is_starving, unit_siege_hold, unit_attack_damage_type, unit_bombard_range,
            unit_engage_large, unit_engage_size, unit_battle_magic, unit_battle_kit, unit_damage_vs_guards,
            unit_has_attack_left, unit_appearance, unit_attack_engages, unit_engages_on_land, unit_engage_row_order,
            unit_engage_kind, unit_engage_anti_flank, unit_engage_max_hp, unit_engage_speed, unit_engage_accuracy,
            unit_engage_evasion, unit_engage_crit, unit_engage_rows, unit_engage_best_row, unit_engage_actions,
            unit_engage_flanks, unit_battle_spell, unit_battle_spells, unit_engage_spell, unit_innate_spell,
            engage_innate_magic_x100, unit_innate_magic_calc, unit_engage_battle_spells, unit_engage_armor,
            unit_engage_piercing, unit_engage_pursuit, unit_guard_growth, unit_known_summons, unit_bound_summon,
            unit_command_count, unit_battle_summons, unit_summon_places, unit_is_familiar, familiar_bind_target,
            unit_legion_city_to_choose, unit_buy_out_price, unit_buy_out_targets, unit_has_false_colours,
            unit_powder_charge_city, unit_can_unpack, unit_in_pillar_of_dawn, unit_is_repair_target,
            unit_break_ice_targets, unit_can_hold_site, unit_doom_acting, doom_unit_guards, unit_can_use_boats, unit_is_in_boats, unit_embarked_moves,
            unit_embarked_step_cost, unit_sea_range_applies, unit_is_out_of_sea_range, unit_is_warship,
            unit_sea_wear_percent, unit_founds_outposts, unit_raid_city, unit_sea_strength_x100, unit_is_caravan,
            unit_in_route, unit_can_establish_route, unit_establish_origin_refusal, unit_can_scrap,
            unit_scrap_refusal, unit_is_automated, unit_is_waiting, unit_auras, unit_is_fighting, unit_is_attacking,
            unit_is_defending, unit_is_combat, unit_can_fight, unit_can_attack, unit_air_base_combat_str,
            unit_air_combat_limit, unit_can_air_attack, unit_get_attack_plot, unit_can_range_strike,
            unit_range_strike_refusal, unit_wounds_calc, unit_summon_count, unit_is_alive, unit_is_ai_control,
            unit_is_boarding, unit_is_double_fortify_bonus, unit_is_fear, unit_is_flying, unit_is_held,
            unit_is_wild_animal, unit_is_immortal, unit_is_immune_to_capture,
            unit_is_immune_to_defensive_strike, unit_is_immune_to_fear, unit_is_immune_to_magic,
            unit_is_invisible_from_promotion, unit_is_see_invisible, unit_is_target_weakest_unit,
            unit_is_target_weakest_unit_counter, unit_is_twincast, unit_is_water_walking,
            unit_get_withdrawl_prob_defensive, unit_get_spell_caster_xp, unit_attack_rating, unit_defense_rating,
            unit_rating, unit_force, unit_force_calc, unit_get_extra_spell_move, unit_is_group_head, unit_plot_opt,
            unit_plot, unit_area, unit_on_map, unit_get_recon_plot, unit_get_team, unit_get_name,
            unit_ai_is_city_ai_type, unit_ai_get_origin_plot, unit_get_discovery_tech, unit_can_build_route,
            unit_get_build_type, unit_must_land, unit_can_unload, unit_unload_refusal, unit_can_unload_all,
            unit_get_invisible_type, unit_get_num_see_invisible_types, unit_visibility_range, unit_base_moves,
            unit_max_moves, unit_moves_left, unit_can_move, unit_has_moved, unit_always_invisible,
            unit_can_move_impassable, unit_can_move_all_terrain, unit_flat_movement_cost, unit_ignore_terrain_cost,
            unit_is_never_invisible, unit_special_cargo, unit_domain_cargo, unit_is_full, unit_has_cargo,
            unit_can_cargo_all_move, unit_get_cargo_units, unit_get_immobile_timer, unit_is_cargo,
            unit_get_open_plot, unit_is_ready_for_upgrade, unit_ready_for_upgrade_refusal,
            unit_get_civilization_type, unit_get_special_unit_type, unit_get_unit_combat_type, unit_get_domain_type,
            unit_is_barbarian, unit_is_human, unit_air_range, unit_nuke_range, unit_is_animal,
            unit_is_no_bad_goodies, unit_is_only_defensive, unit_is_no_capture, unit_is_rival_territory,
            unit_is_military_happiness, unit_is_counter_spy, unit_is_spy, unit_is_found,
            unit_is_golden_age, unit_max_hit_points, unit_curr_hit_points, unit_is_hurt, unit_is_dead,
            unit_is_fortifyable, unit_fortify_modifier, unit_experience_needed, unit_attack_xp_value,
            unit_defense_xp_value, unit_max_xp_value, unit_first_strikes, unit_chance_first_strikes,
            unit_max_first_strikes, unit_immune_to_first_strikes, unit_no_defensive_bonus,
            unit_ignore_building_defense, unit_is_nuke_immune, unit_max_interception_probability,
            unit_curr_interception_probability, unit_evasion_probability, unit_withdrawal_probability,
            unit_collateral_damage, unit_collateral_damage_limit, unit_collateral_damage_max_units,
            unit_city_attack_modifier, unit_city_defense_modifier, unit_animal_combat_modifier,
            unit_hills_attack_modifier, unit_hills_defense_modifier, unit_bombard_rate, unit_air_bomb_base_rate,
            unit_air_bomb_curr_rate, unit_is_blitz, unit_is_amphib, unit_is_river, unit_is_enemy_route,
            unit_is_always_heal, unit_is_hills_double_move, unit_get_extra_combat_percent, unit_get_unit_class_type,
            unit_can_acquire_promotion_any, unit_is_suicide, unit_get_drop_range, unit_career, unit_uses_training,
            unit_is_training_caster, unit_training_options, unit_promotion_options, unit_is_worker,
            unit_worker_order_refusal, unit_is_worker_locked,
        ]);
        o.put(&who, "stats()", &|| format!("{:?}", StatType::ALL.map(|k| g.unit_stat(u, k))));
        ask!(o, g, &who, (u, true), [unit_work_rate, engage_magic_x100, unit_best_upgrade]);
        o.put(&who, "unit combat modifiers()", &|| format!("{:?}", d.unit_combats.keys().map(|k| g.unit_unit_combat_modifier(u, k)).collect::<Vec<_>>()));
        o.put(&who, "terrain modifiers()", &|| {
            format!("{:?}", d.terrains.keys().map(|k| (g.unit_is_terrain_double_move(u, k), g.unit_terrain_attack_modifier(u, k), g.unit_terrain_defense_modifier(u, k))).collect::<Vec<_>>())
        });
        o.put(&who, "feature modifiers()", &|| {
            format!("{:?}", d.features.keys().map(|k| (g.unit_is_feature_double_move(u, k), g.unit_feature_attack_modifier(u, k), g.unit_feature_defense_modifier(u, k))).collect::<Vec<_>>())
        });
        o.put(&who, "domain modifiers()", &|| format!("{:?}", d.domains.keys().map(|k| g.unit_domain_modifier(u, k)).collect::<Vec<_>>()));
        o.put(&who, "damage resists()", &|| format!("{:?}", d.damages.keys().map(|k| g.unit_get_damage_type_resist(u, k)).collect::<Vec<_>>()));
        if !asked.contains(&u) {
            continue;
        }
        o.put(&who, "promotions allowed()", &|| type_list(d, d.promotions.keys().filter(|&p| g.unit_can_acquire_promotion(u, p))));
        o.put(&who, "spells()", &|| type_list(d, d.spells.keys().filter(|&p| g.unit_cast_refusal_fresh(u, p).is_none())));
        if !s.focus.contains(&u) {
            continue;
        }
        o.put(&who, "upgrades()", &|| type_list(d, d.units.keys().filter(|&t| g.unit_can_upgrade(u, Some(t), true))));
        o.put(&who, "upgrade prices()", &|| format!("{:?}", d.units.keys().map(|t| g.unit_upgrade_price(u, t)).collect::<Vec<_>>()));
        o.put(&who, "discover research()", &|| format!("{:?}", g.unit_get_discover_research(u, g.player_get_current_research(P0))));
        for &q in &places {
            let who = format!("{who} at {}", plot_name(g, q));
            ask!(o, g, &who, (u, q), [
            unit_assault_count, unit_assault_left, unit_assault_spent, unit_heals_at, engage_applies,
            unit_rebirth_font, unit_walks_on_water, unit_can_use_canal, unit_heals_as_in_city_at,
            unit_harbor_blocked, unit_can_climb, unit_on_climbed_peak, unit_slowed_by_forest, unit_turn_moves_at,
            unit_false_colours_team, lair_bad_outcomes, lair_neutral_outcomes, lair_good_outcomes,
            lair_explore_odds, unit_break_ice_refusal, unit_needs_boats, unit_in_boats_at, unit_sea_no_heal_at,
            unit_raid_war_city_at, unit_raid_war_attack_refusal, unit_raid_war_pillage_refusal, unit_can_hold,
            unit_can_sleep, unit_sleep_refusal, unit_can_fortify, unit_fortify_refusal, unit_can_air_patrol,
            unit_can_sea_patrol, unit_can_heal, unit_heal_refusal, unit_can_sentry, unit_sentry_refusal,
            unit_heal_rate, unit_heal_turns, unit_can_airlift, unit_can_nuke, unit_can_paradrop, unit_can_air_bomb,
            unit_bombard_target, unit_can_bombard, unit_bombard_refusal, unit_bombard_asks_war, unit_can_pillage,
            unit_pillage_refusal, unit_pillage_asks_war, unit_pillage_reason, unit_air_strike_target,
            unit_can_air_strike, unit_at_plot, unit_sabotage_cost, unit_destroy_cost, unit_steal_plans_cost,
            unit_can_discover, unit_discover_refusal, unit_get_hurry_production, unit_get_trade_gold,
            unit_get_great_work_culture, unit_can_great_work, unit_great_work_refusal, unit_get_declare_war_move,
            unit_will_reveal_by_move, unit_can_move_through, unit_should_load_on_move, unit_can_load,
            unit_potential_war_action, unit_can_give_experience,
            ]);
            ask!(o, g, &who, (u, q, false), [unit_can_hurry, unit_can_trade, unit_can_found, unit_can_golden_age]);
            o.put(&who, "joins()", &|| type_list(d, d.specialists.keys().filter(|&k| g.unit_can_join(u, q, Some(k)))));
            o.put(&who, "spreads()", &|| type_list(d, d.religions.keys().filter(|&k| g.unit_can_spread(u, q, Some(k), true))));
            o.put(&who, "constructs()", &|| type_list(d, d.buildings.keys().filter(|&k| g.unit_can_construct(u, q, Some(k), true))));
            o.put(&who, "builds()", &|| type_list(d, d.builds.keys().filter(|&k| g.unit_can_build(u, q, k, true))));
            o.put(&who, "strength()", &|| format!("{:?}", g.unit_max_combat_str(u, Some(q), None, None)));
            for other in g.map.plots[q].units.iter().copied().filter(|&v| v != u && g.units[v].owner != P0).take(3) {
                o.put(&who, &format!("strength against {}()", unit_name(g, other)), &|| format!("{:?}", g.unit_max_combat_str(u, Some(q), Some(other), None)));
            }
        }
    }

    for q in g.map.plot_ids() {
        let plot = &g.map.plots[q];
        let near = places.contains(&q) || s.ground.contains(&q);
        if !near && plot.owner.is_none() && plot.improvement_type.is_none() {
            continue;
        }
        let who = plot_name(g, q);
        o.fields(&who, &format!("{plot:?}"));
        if !near {
            continue;
        }
        ask!(o, g, &who, (q), [
            lifeboat_holder, plot_is_carcosa_bridge, plot_siege_turns, engage_arms_attacker_first_round,
            plot_engagement_defense, plot_claim_owner, plot_is_land_bridge, plot_is_canal, plot_is_strait,
            plot_canal_connected, lair_explore_kind, plot_is_sea_ice, plot_storm_strikes, plot_delve_end,
            plot_land_mana, plot_water_area, plot_second_water_area, plot_is_adjacent_to_land,
            plot_is_adjacent_to_water, plot_get_nearest_land_area, plot_get_nearest_land_plot, plot_get_latitude,
            plot_is_lake, plot_is_fresh_water, plot_is_river, plot_is_river_side, plot_has_coast_at_se_corner,
            plot_is_potential_irrigation, plot_can_have_potential_irrigation, plot_has_yield, plot_get_team,
            plot_is_owned, plot_is_barbarian, plot_is_ownership_score, plot_is_force_unowned,
            plot_is_adjacent_owned, plot_calculate_cultural_owner, plot_count_total_culture,
            plot_find_highest_culture_team, plot_find_highest_culture_player, plot_is_city_radius,
            plot_is_occupation, plot_is_being_worked, plot_get_owner_plot_group, plot_is_visible_to_civ_team,
            plot_is_visible_to_watching_human, plot_is_unimprovable, plot_is_unworkable, plot_lair_spawn_unit,
            plot_is_water, plot_is_flatlands, plot_is_hills, plot_is_peak, plot_is_impassable, plot_is_pirate_cove,
            plot_is_route, plot_is_unit, plot_get_num_animal_units, plot_is_fighting, plot_get_extra_move_path_cost,
            plot_see_through_level, plot_is_fields, plot_sea,
        ]);
        ask!(o, g, &who, (q, g.players[P0].team), [
            specialty_fast_plot, engage_defender_defense, plot_next_to_enemy_city, plot_fog_hides,
            plot_on_outpost_lane, plot_outpost_cut_off, plot_is_outside_borders_of, plot_count_friendly_culture,
            plot_calculate_team_culture_percent, plot_is_trade_network_impassable, plot_is_river_network,
            plot_is_network_terrain, plot_is_bonus_network, plot_is_trade_network, plot_is_visible,
            plot_is_adjacent_visible, plot_is_adjacent_nonvisible, plot_get_revealed_team,
            plot_is_adjacent_revealed, plot_is_adjacent_nonrevealed, plot_get_non_obsolete_bonus_type,
            plot_count_num_air_units, plot_air_unit_space_available, plot_see_from_level, plot_raid_war_city,
            plot_sea_closed,
        ]);
        ask!(o, g, &who, (q, P0), [
            plot_calculate_culture_percent, plot_is_within_culture_range, plot_get_num_culture_range_cities,
            plot_is_player_city_radius, plot_is_best_adjacent_found, plot_get_plot_group, plot_is_pirate_cove_valid,
            plot_get_num_defenders, plot_is_visible_enemy_unit, plot_is_visible_other_unit,
        ]);
        ask!(o, g, &who, (q, None, false), [plot_defense_modifier]);
        ask!(o, g, &who, (q, true), [plot_is_irrigation_available]);
        o.put(&who, "yields()", &|| format!("{:?}", [YieldType::YIELD_FOOD, YieldType::YIELD_PRODUCTION, YieldType::YIELD_COMMERCE].map(|y| g.plot_calculate_yield(q, y))));
        o.put(&who, "builds()", &|| type_list(d, d.builds.keys().filter(|&b| g.player_can_build(P0, q, b, false))));
        o.put(&who, "build times()", &|| format!("{:?}", d.builds.keys().map(|b| g.plot_get_build_time(q, b)).collect::<Vec<_>>()));
        o.put(&who, "improvements allowed()", &|| type_list(d, d.improvements.keys().filter(|&i| g.plot_can_have_improvement(q, i, Some(g.players[P0].team), false))));
        o.put(&who, "features allowed()", &|| type_list(d, d.features.keys().filter(|&f| g.plot_can_have_feature(q, Some(f)))));
        o.put(&who, "bonuses allowed()", &|| type_list(d, d.bonuses.keys().filter(|&b| g.plot_can_have_bonus(q, Some(b), false))));
        o.put(&who, "bonus known()", &|| format!("{:?}", g.plot_get_bonus_type(q, Some(g.players[P0].team))));
        if let Some(&u) = s.focus.first().or(g.map.plots[s.field].units.first()) {
            if g.units.contains(u) {
                o.put(&who, "movement cost()", &|| format!("{:?}", g.plot_movement_cost(q, u, s.field)));
            }
        }
    }
    observe_entity(o, s, focus);
    out
}

/// What the rules answer about the entity itself (costs, limits, gates).
fn observe_entity(o: &mut Obs, s: &Scene, (table, name): (&str, &str)) {
    let g = &s.g;
    let d = g.d;
    let team = g.players[P0].team;
    match table {
        "units" => {
            let Some(u) = d.ty::<UnitType>(name) else { return };
            for c in [s.c0, s.c1, s.c2] {
                let who = format!("it in city#{}", c.0);
                ask!(o, g, &who, (c, u), [
            city_waypoint_turns, city_unlocked_unit_bonus, city_offers_unit, city_training_source,
            city_is_food_production_unit, city_first_unit_order, city_production_needed_unit,
            city_production_modifier_unit, city_legion_unit_civ, city_train_unit_entry,
                ]);
                ask!(o, g, &who, (c, u, false, false, false, false), [city_train_refusal]);
            }
            for p in [P0, P1] {
                ask!(o, g, &format!("it for p{}", p.0), (p, u), [
            player_unit_base_cost, player_is_over_train_unit_limit, player_civic_unit_cost_modifier,
            player_earthmother_golem, player_get_production_needed_unit, player_get_production_modifier_unit,
                ]);
                if let Some(k) = d.units[u].unit_class_type {
                    ask!(o, g, &format!("it for p{}", p.0), (p, k), [
            player_is_production_maxed_unit_class, player_is_over_unit_class_limit, player_get_unit_extra_cost,
            player_hero_class_alive,
                    ]);
                }
            }
        }
        "buildings" => {
            let Some(b) = d.ty::<BuildingType>(name) else { return };
            for c in [s.c0, s.c1, s.c2] {
                let who = format!("it in city#{}", c.0);
                ask!(o, g, &who, (c, b), [
            city_num_building, city_num_active_building, city_is_valid_building_location,
            city_building_location_refusal, city_building_health, city_building_good_health,
            city_building_bad_health, city_building_happiness, city_first_building_order,
            city_production_needed_building, city_production_modifier_building,
                ]);
                ask!(o, g, &who, (c, b, false, false, false), [city_construct_refusal]);
            }
            for p in [P0, P1] {
                ask!(o, g, &format!("it for p{}", p.0), (p, b), [
            player_count_num_buildings, player_get_num_building, player_get_production_needed_building,
            player_get_production_modifier_building, player_any_building_classes, player_is_building_free,
                ]);
            }
        }
        "projects" => {
            let Some(b) = d.ty::<ProjectType>(name) else { return };
            for c in [s.c0, s.c1] {
                let who = format!("it in city#{}", c.0);
                ask!(o, g, &who, (c, b), [
            city_first_project_order, city_production_needed_project, city_production_modifier_project,
                ]);
                ask!(o, g, &who, (c, b, false, false), [city_create_refusal]);
            }
            ask!(o, g, "it for p0", (P0, b), [
            player_world_ritual_pending, player_world_ritual_city, player_world_ritual_paused,
            player_is_production_maxed_project, player_get_production_needed_project,
            ]);
            ask!(o, g, "it", (b), [
            project_is_ritual, project_is_world_ritual, world_ritual_spell,
            ]);
        }
        "civics" => {
            let Some(c) = d.ty::<CivicType>(name) else { return };
            // Anarchy is a turn at least, and at this game's speed every length is that turn: asked
            // at the slowest speed too.
            let mut slow = g.scratch_copy();
            slow.setup.game_speed = d.t::<GameSpeedType>("GAMESPEED_MARATHON");
            for p in [P0, P1, P2] {
                let who = format!("it for p{}", p.0);
                ask!(o, g, &who, (p, c), [
            py_cannot_do_civic, player_is_civic, player_civic_refusal, player_civic_refusals, player_can_see_civic,
                ]);
                ask!(o, g, &who, (p, Some(c), true), [player_get_single_civic_upkeep]);
                // The anarchy of adopting it from nothing, and of dropping it.
                if let Some(k) = d.civics[c].civic_option_type {
                    let mut civics = g.players[p].civics.clone();
                    civics[k] = if civics[k] == Some(c) { d.civics.keys().find(|&x| x != c && d.civics[x].civic_option_type == Some(k)) } else { Some(c) };
                    ask!(o, g, &who, (p, &civics), [player_get_civic_anarchy_length]);
                    ask!(o, slow, &format!("{who} at marathon speed"), (p, &civics), [player_get_civic_anarchy_length]);
                }
            }
        }
        "techs" => {
            let Some(t) = d.ty::<TechType>(name) else { return };
            for p in [P0, P1] {
                ask!(o, g, &format!("it for p{}", p.0), (p, t), [
            player_research_modifier_parts, player_can_ever_research, player_ever_research_refusal,
            player_can_research, player_get_queue_position, player_get_tech_free_unit, player_is_has_tech,
            player_inspiration_chain, player_is_inspired, player_inspiration_percent,
            player_tech_research_bonus_percent,
                ]);
            }
            ask!(o, g, "it for team0", (team, t), [
            team_holds_wonder, team_get_research_cost, team_tech_research_bonus_percent, team_get_research_left,
            ]);
        }
        "bonuses" => {
            let Some(b) = d.ty::<BonusType>(name) else { return };
            for p in [P0, P1] {
                ask!(o, g, &format!("it for p{}", p.0), (p, b), [
            player_ai_base_bonus_val, player_ai_corporation_bonus_val, player_bonus_on_own_landmass,
            player_get_num_available_bonuses, player_get_num_tradeable_bonuses, player_has_bonus,
            player_count_owned_bonuses, player_cargo_copies, player_has_bonus_apart_from_caravans,
            player_palace_mana_bonuses,
                ]);
            }
            for c in [s.c0, s.c1, s.c2] {
                ask!(o, g, &format!("it in city#{}", c.0), (c, b), [
            city_is_no_bonus, city_num_bonuses, city_has_bonus, city_is_corporation_bonus,
                ]);
            }
        }
        "religions" => {
            let Some(r) = d.ty::<ReligionType>(name) else { return };
            for p in [P0, P1] {
                ask!(o, g, &format!("it for p{}", p.0), (p, r), [
            player_can_do_religion, player_religion_refusal, player_has_holy_city, player_get_religion_population,
                ]);
            }
        }
        "promotions" => {
            let Some(p) = d.ty::<PromotionType>(name) else { return };
            for u in s.watched() {
                ask!(o, g, &format!("it for {}", unit_name(g, u)), (u, p), [
            unit_promotion_stacks, unit_can_acquire_promotion, unit_acquire_promotion_refusal,
            unit_is_promotion_valid, unit_promotion_valid_refusal,
                ]);
            }
        }
        "spells" => {
            let Some(sp) = d.ty::<SpellType>(name) else { return };
            for u in s.watched() {
                let who = format!("it for {}", unit_name(g, u));
                ask!(o, g, &who, (u, sp), [
            py_can_cast, py_cast_unmet, py_spell_targets, unit_can_spell_automate, unit_cast_refusal_fresh,
            unit_can_create_unit, unit_create_unit_refusal, unit_can_add_promotion, unit_can_create_building,
            unit_create_building_refusal, unit_can_create_feature, unit_can_create_improvement, unit_can_dispel,
            unit_can_immobile, unit_can_push, unit_can_remove_promotion, unit_can_spread_religion,
            unit_spell_targets,
                ]);
                ask!(o, g, &who, (u, sp, false), [unit_cast_refusal]);
            }
        }
        "improvements" => {
            let Some(i) = d.ty::<ImprovementType>(name) else { return };
            o.put("it", "improvement_upgrade_time()", &|| format!("{:?}", g.improvement_upgrade_time(i)));
            for q in s.ground.iter().copied().chain([s.field, s.water]).chain(s.foes) {
                let who = format!("it on {}", plot_name(g, q));
                ask!(o, g, &who, (q, i, Some(team), false), [plot_can_have_improvement]);
                o.put(&who, "yield change()", &|| {
                    format!("{:?}", [YieldType::YIELD_FOOD, YieldType::YIELD_PRODUCTION, YieldType::YIELD_COMMERCE].map(|y| g.plot_calculate_improvement_yield_change(q, i, y, Some(P0), false, false)))
                });
            }
        }
        "event_triggers" => {
            let Some(t) = d.ty::<EventTriggerType>(name) else { return };
            for p in [P0, P1] {
                ask!(o, g, &format!("it for p{}", p.0), (p, t), [player_get_event_trigger_weight]);
            }
        }
        "events" => {
            let Some(e) = d.ty::<EventType>(name) else { return };
            for data in &g.players[P0].events_triggered {
                ask!(o, g, &format!("it from trigger#{}", data.id.0), (P0, e, data), [player_can_do_event]);
            }
        }
        _ => {}
    }
}

impl Scene {
    /// The units asked about a promotion or spell: the actor, the field army, the capital's.
    fn watched(&self) -> Vec<UnitId> {
        let g = &self.g;
        let mut units: Vec<UnitId> = self.focus.iter().copied().filter(|&u| g.units.contains(u)).collect();
        for q in [self.field, g.city_plot(self.c0), self.water] {
            for &u in &g.map.plots[q].units {
                if g.units[u].owner == P0 && !g.unit_is_city_guard(u) && !units.contains(&u) {
                    units.push(u);
                }
            }
        }
        units
    }
}

/// The rules' refusal of the entity with each condition of the plan left out in turn: a
/// prerequisite the rules check shows as the refusal its absence gives.
fn observe_gates(d: &'static GameData, plan: &Plan, focus: (&str, &str), bare: &Scene) -> Obs {
    let mut o = Obs::default();
    for left_out in 0..=plan.steps.len() {
        let who = plan.steps.get(left_out).map_or("with every condition".to_string(), |l| format!("without {l}"));
        o.put("gate", &format!("{who}()"), &|| {
            let mut s = bare.copy();
            for (i, line) in plan.around.iter().map(|l| (usize::MAX, l)).chain(plan.steps.iter().enumerate()) {
                if i != left_out {
                    step(&mut s, line);
                }
            }
            gate_text(&s, plan, focus)
        });
    }
    // The conditions around it: a trigger's or an event's prerequisites.
    if matches!(focus.0, "events" | "event_triggers" | "techs" | "builds" | "improvements" | "bonuses" | "religions") {
        for left_out in 0..plan.around.len() {
            o.put("gate", &format!("without {}()", plan.around[left_out]), &|| {
                let mut s = bare.copy();
                for (i, line) in plan.around.iter().enumerate().chain(plan.steps.iter().map(|l| (usize::MAX, l))) {
                    if i != left_out {
                        step(&mut s, line);
                    }
                }
                gate_text(&s, plan, focus)
            });
        }
    }
    if plan.civ.is_some() && !matches!(focus.0, "civilizations" | "leader_heads") {
        o.put("gate", "for another civilization()", &|| {
            let other = Plan { civ: None, leader: None, ..plan.clone() };
            gate_text(&scene(d, &other, None), plan, focus)
        });
    }
    o
}

/// The gate of the entity in `s`: the rules' refusal, or for a table without one what they answer
/// about it.
fn gate_text(s: &Scene, plan: &Plan, (table, name): (&str, &str)) -> String {
    let d = s.g.d;
    match table {
        "event_triggers" => match d.ty::<EventTriggerType>(name) {
            Some(t) => {
                let mut s = s.copy();
                let weight = s.g.player_get_event_trigger_weight(P0, t);
                let id = s.g.player_init_triggered_data(P0, t, false, None, -1, -1, None, None, None, None, None, None);
                let data = id.and_then(|id| s.g.players[P0].events_triggered.iter().find(|e| e.id == id).cloned());
                format!("weight {weight}, on {data:?}")
            }
            None => String::new(),
        },
        "buildings" => {
            let Some(b) = d.ty::<BuildingType>(name) else { return String::new() };
            format!("{:?}", [s.c0, s.c1, s.c2].map(|c| s.g.city_construct_refusal(c, b, false, false, false)))
        }
        "builds" => {
            let Some(b) = d.ty::<BuildType>(name) else { return String::new() };
            let asks = |q: PlotIdx| (s.g.player_can_build(P0, q, b, false), s.g.plot_get_build_time(q, b));
            format!("{:?}", s.ground.iter().copied().chain([s.field, s.water]).map(asks).collect::<Vec<_>>())
        }
        "improvements" => {
            let Some(i) = d.ty::<ImprovementType>(name) else { return String::new() };
            let team = s.g.players[P0].team;
            let asks = |q: PlotIdx| {
                let yields = [YieldType::YIELD_FOOD, YieldType::YIELD_PRODUCTION, YieldType::YIELD_COMMERCE].map(|y| s.g.plot_calculate_improvement_yield_change(q, i, y, Some(P0), false, false));
                (s.g.plot_can_have_improvement(q, i, Some(team), false), yields)
            };
            format!("{:?}", s.ground.iter().copied().chain([s.field, s.water]).map(asks).collect::<Vec<_>>())
        }
        "bonuses" => {
            let Some(b) = d.ty::<BonusType>(name) else { return String::new() };
            let mut s = s.copy();
            act(&mut s, plan);
            let team = s.g.players[P0].team;
            format!("{:?}", (s.g.plot_get_bonus_type(s.work, Some(team)), s.g.player_get_num_available_bonuses(P0, b), s.g.city_num_bonuses(s.c0, b)))
        }
        _ => format!("{:?}", refusal(s, s.at(&plan.place).1, table, name)),
    }
}

/// Units of every kind trained in player 0's cities: free experience and promotions.
fn observe_trained(s: &Scene) -> Obs {
    let mut o = Obs::default();
    let mut s = s.copy();
    for (name, c) in [
        ("UNIT_WARRIOR", s.c0), ("UNIT_ARCHER", s.c0), ("UNIT_HORSEMAN", s.c0), ("UNIT_HUNTER", s.c0), ("UNIT_ADEPT", s.c0),
        ("UNIT_CATAPULT", s.c0), ("UNIT_DISCIPLE_THE_ORDER", s.c0), ("UNIT_SETTLER", s.c0), ("UNIT_WORKER", s.c0),
        ("UNIT_TRIREME", s.c1), ("UNIT_WARRIOR", s.c2),
    ] {
        let Some(ty) = s.g.d.ty::<UnitType>(name) else { continue };
        if !s.g.cities.contains(c) {
            continue;
        }
        let who = format!("{name} trained in city#{}", c.0);
        let made = catch_unwind(AssertUnwindSafe(|| {
            s.g.city_push_order(c, OrderType::ORDER_TRAIN, ty.i(), -1, false, false, false, true);
            s.g.city_pop_order(c, 0, true, false);
        }));
        if made.is_err() {
            o.list.push((format!("{who}.()"), "panics".into()));
            continue;
        }
        if let Some(u) = s.newest(ty) {
            o.fields(&who, &format!("{:?}", s.g.units[u]));
        }
    }
    o
}

/// Previews and battles, each on its own copy of the scene.
fn observe_fights(s: &Scene) -> Obs {
    let mut o = Obs::default();
    let barb = s.g.barbarian_player();
    let city = s.g.city_plot(s.e0);
    for (what, p, from, to, fight) in [
        ("p0 attacks people", P0, s.field, s.foes[0], true),
        ("p0 attacks beasts", P0, s.field, s.foes[1], true),
        ("p0 attacks engines", P0, s.field, s.foes[2], true),
        ("p0 attacks a city", P0, s.siege, city, true),
        ("people attack p0", P1, s.foes[0], s.field, true),
        ("engines attack p0", P1, s.foes[2], s.field, false),
        ("beasts attack p0", barb, s.foes[1], s.field, true),
    ] {
        let preview = PreviewInput::new(p, from, to);
        match catch_unwind(AssertUnwindSafe(|| s.g.engage_preview(&preview))) {
            Ok(Ok(v)) => {
                let who = format!("{what} (preview)");
                o.fields(&who, &format!("{v:?}"));
            }
            Ok(Err(e)) => o.list.push((format!("{what} (preview).()"), e.to_string())),
            Err(_) => o.list.push((format!("{what} (preview).()"), "panics".into())),
        }
        if fight {
            let done = catch_unwind(AssertUnwindSafe(|| battle(s, what, p, from, to)));
            match done {
                Ok(x) => o.list.extend(x.list),
                Err(_) => o.list.push((format!("{what}.()"), "panics".into())),
            }
        }
    }
    // At sea a duel.
    let done = catch_unwind(AssertUnwindSafe(|| {
        let mut o = Obs::default();
        let mut s = s.copy();
        let ours = s.focus.iter().copied().chain(s.g.map.plots[s.water].units.iter().copied()).find(|&u| s.g.units.contains(u) && s.g.units[u].owner == P0 && s.g.unit_plot(u) == s.water);
        if let Some(grp) = ours.and_then(|u| s.g.units[u].group) {
            let (x, y) = s.g.map.xy(s.foe_water);
            s.g.group_attack(grp, x, y, 0);
            after_battle(&mut o, &s, "p0 attacks a ship", &[s.water, s.foe_water]);
        }
        o
    }));
    match done {
        Ok(x) => o.list.extend(x.list),
        Err(_) => o.list.push(("p0 attacks a ship.()".into(), "panics".into())),
    }
    o
}

fn battle(s: &Scene, what: &str, p: PlayerId, from: PlotIdx, to: PlotIdx) -> Obs {
    let mut o = Obs::default();
    let mut s = s.copy();
    // The log of a battle is written for a human's battle.
    s.g.players[P1].human = true;
    s.g.players[P0].human = true;
    let ready = s.g.engage_attackers(p, from, to, WarTest::AtWar);
    // The entity's own unit leads if it can attack.
    let lead = s.focus.iter().copied().find(|u| ready.contains(u)).or(ready.first().copied());
    let Some(lead) = lead else {
        o.list.push((format!("{what}.()"), "nobody can attack".into()));
        return o;
    };
    let squad = s.g.units[lead].squad;
    let Some(grp) = s.g.units[lead].group else { return o };
    let (x, y) = s.g.map.xy(to);
    let before = s.g.battle_report_next;
    let made = s.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, squad);
    o.list.push((format!("{what}.order()"), format!("{made:?}")));
    for r in s.g.battle_reports.iter().filter(|r| r.id >= before) {
        o.fields(&format!("{what}, battle {}", r.id - before + 1), &format!("{r:?}"));
    }
    s.g.players[P0].human = false;
    s.g.players[P1].human = false;
    after_battle(&mut o, &s, what, &[from, to]);
    o
}

fn after_battle(o: &mut Obs, s: &Scene, what: &str, plots: &[PlotIdx]) {
    let g = &s.g;
    for &q in plots {
        let units = &g.map.plots[q].units;
        o.list.push((format!("{what}, then {}.units()", plot_name(g, q)), type_list(g.d, units.iter().map(|&u| g.units[u].unit_type))));
        for &u in units {
            o.fields(&format!("{what}, then {}", unit_name(g, u)), &format!("{:?}", g.units[u]));
        }
    }
    for p in [P0, P1] {
        o.list.push((format!("{what}, then p{}.gold()", p.0), g.players[p].gold.to_string()));
    }
    o.list.push((format!("{what}, then the counter.()"), g.global_counter.to_string()));
}

/// Plays [`TURNS`] turns: nobody moves, cities work.
fn play(s: &mut Scene) {
    let until = s.g.game_turn() + TURNS;
    for _ in 0..TURNS * 4 {
        if s.g.game_turn() >= until {
            break;
        }
        s.g.update();
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// The observation of all the game stores, asked at the end of a replay.
const SAVED: &str = "the saved game";

/// Stored fields that are the game's own state, not a modifier waiting for a rule to read it: gold
/// handed out, damage done, a promotion given. A key that changes one has done something.
const STATE: &[&str] = &[
    // A player's and a team's.
    "gold", "golden_age_turns", "overflow_research", "total_population", "anarchy_turns", "combat_experience", "revolution_timer",
    "researching_tech", "alignment", "great_people_created", "strike_turns", "sanctuary_timer", "temp_player_timer", "disable_production",
    "disable_research", "disable_spellcasting", "feat_accomplished", "ai_memory_count", "ai_attitude_extra", "alive", "civics", "traits",
    "last_state_religion", "cities", "research_progress", "has_tech", "tech_count", "project_count", "at_war", "war_weariness", "has_met",
    "open_borders",
    // A city's.
    "population", "food", "food_kept", "culture", "occupation_timer", "hurry_anger_timer", "happiness_timer", "espionage_health_counter",
    "defense_damage", "num_real_building", "has_religion", "free_specialist_count", "great_people_progress", "unit_production",
    "building_production", "project_production", "num_revolts", "overflow_production", "ritual_charges",
    // A unit's.
    "damage", "moves", "experience", "level", "has_promotion", "immobile_timer", "religion", "duration", "promotion_ready",
    "spell_caster_xp", "has_casted", "unit_type", "x", "y",
    // A plot's.
    "owner", "plot_type", "terrain_type", "feature_type", "bonus_type", "improvement_type", "route_type", "temp_terrain_timer",
    "upgrade_progress", "plot_counter", "units",
];

/// The phases of a replay, in order.
const PHASES: [&str; 6] = ["start", "gate", "now", "trained", "fight", "turns"];

/// Replays the plan and hands each phase's observations to `sink`, which says whether to go on.
/// `used`: with the entity used (else the same game without it). Returns how it was used.
fn replay(d: &'static GameData, plan: &Plan, focus: (&str, &str), used: bool, sink: &mut dyn FnMut(&'static str, Obs) -> bool) -> Vec<String> {
    let mut start = Obs::default();
    let bare = base(d, plan, Some(&mut start));
    if !sink("start", start.unique()) {
        return Vec::new();
    }
    if !sink("gate", observe_gates(d, plan, focus, &bare).unique()) {
        return Vec::new();
    }
    let mut s = bare;
    for line in plan.around.iter().chain(&plan.steps) {
        step(&mut s, line);
    }
    let how = if used { act(&mut s, plan) } else { Vec::new() };
    s.focus.retain(|&u| s.g.units.contains(u));
    if !sink("now", observe(&s, focus).unique()) || !sink("trained", observe_trained(&s).unique()) || !sink("fight", observe_fights(&s).unique()) {
        return how;
    }
    play(&mut s);
    s.focus.retain(|&u| s.g.units.contains(u));
    let mut o = observe(&s, focus);
    // Whatever else the game stores, after everything the scenario did.
    o.list.push((SAVED.into(), format!("{:016x}", fnv(&s.g.save()))));
    sink("turns", o.unique());
    how
}

// ------------------------------------------------------------------------------- the comparison

/// A longer text cut to `n` characters.
fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut t: String = s.chars().take(n).collect();
    t.push_str("..");
    t
}

/// How `b` differs from `a`, short: the changed entries of two lists (named by the type list of
/// that length), else both values from where they part.
fn delta(d: &GameData, a: &str, b: &str) -> String {
    const CLASSES: &[&str] = &[
        UnitType::CLASS, PromotionType::CLASS, SpellType::CLASS, BuildingType::CLASS, TechType::CLASS, UnitClassType::CLASS,
        BuildingClassType::CLASS, LeaderHeadType::CLASS, BonusType::CLASS, ImprovementType::CLASS, ProjectType::CLASS,
        EventType::CLASS, EventTriggerType::CLASS, FeatureType::CLASS, TerrainType::CLASS, TraitType::CLASS, BuildType::CLASS,
        CivicType::CLASS, ReligionType::CLASS, SpecialistType::CLASS, UnitCombatType::CLASS, CivicOptionType::CLASS,
    ];
    let list = |s: &str| -> Option<Vec<String>> {
        let inner = s.strip_prefix('[')?.strip_suffix(']')?;
        Some(split_top(inner).into_iter().map(str::to_string).collect())
    };
    if let (Some(x), Some(y)) = (list(a), list(b)) {
        if x.len() == y.len() && x.len() > 3 {
            let names = CLASSES.iter().map(|c| d.reg.names_of(c)).find(|n| n.len() == x.len());
            let changed: Vec<usize> = (0..x.len()).filter(|&i| x[i] != y[i]).collect();
            let shown: Vec<String> = changed
                .iter()
                .take(6)
                .map(|&i| {
                    let name = names.map_or_else(|| format!("[{i}]"), |n| n[i].clone());
                    if x.len() > 12 || names.is_some() {
                        format!("{name}: {} -> {}", cut(&x[i], 60), cut(&y[i], 60))
                    } else {
                        format!("[{i}]: {} -> {}", cut(&x[i], 60), cut(&y[i], 60))
                    }
                })
                .collect();
            let more = if changed.len() > shown.len() { format!(", and {} more", changed.len() - shown.len()) } else { String::new() };
            return format!("{}{more}", shown.join(", "));
        }
        if x.len() + y.len() > 3 {
            let gone: Vec<&String> = x.iter().filter(|i| !y.contains(i)).collect();
            let new: Vec<&String> = y.iter().filter(|i| !x.contains(i)).collect();
            if gone.len() + new.len() > 0 {
                let mut parts: Vec<String> = new.iter().take(6).map(|i| format!("+{}", cut(i, 60))).collect();
                parts.extend(gone.iter().take(6).map(|i| format!("-{}", cut(i, 60))));
                let more = (gone.len() + new.len()).saturating_sub(parts.len());
                if more > 0 {
                    parts.push(format!("and {more} more"));
                }
                return parts.join(", ");
            }
        }
    }
    if a.len().max(b.len()) <= 90 {
        return format!("{a} -> {b}");
    }
    let same = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let from = same.saturating_sub(30);
    let part = |s: &str| cut(&s.chars().skip(from).collect::<String>(), 80);
    format!("..{} -> ..{}", part(a), part(b))
}

/// The lines of one phase's difference: what the entity changed. Unit ids are the game's own, the
/// same in both games up to the entity's use.
fn diff_lines(d: &GameData, before: &Obs, after: &Obs, limit: usize) -> (Vec<String>, usize) {
    let old: HashMap<&str, &str> = before.list.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let new: HashSet<&str> = after.list.iter().map(|(k, _)| k.as_str()).collect();
    // A unit, city or battle only one of the games has: one line, not its every value.
    let whose = |k: &str| k.split_once('.').map_or(k, |(w, _)| w).to_string();
    let old_who: HashSet<String> = before.list.iter().map(|(k, _)| whose(k)).collect();
    let new_who: HashSet<String> = after.list.iter().map(|(k, _)| whose(k)).collect();
    const TOLD: &[&str] = &["stats()", "unit_get_name()", "unit_max_moves()", "level", "experience", "population", "spells()", "yields()", "city_refusal()"];
    let mut lines = Vec::new();
    let mut said: HashSet<String> = HashSet::new();
    for (k, v) in &after.list {
        let w = whose(k);
        match old.get(k.as_str()) {
            Some(a) if *a == v.as_str() => {}
            Some(a) => lines.push(format!("{k}: {}", delta(d, a, v))),
            None if !old_who.contains(&w) => {
                if said.insert(w.clone()) {
                    lines.push(format!("+ {w}"));
                }
                if TOLD.iter().any(|t| k.ends_with(&format!(".{t}"))) {
                    lines.push(format!("  {k}: {}", cut(v, 200)));
                }
            }
            None => lines.push(format!("+ {k}: {}", cut(v, 120))),
        }
    }
    for (k, v) in &before.list {
        let w = whose(k);
        if new.contains(k.as_str()) {
            continue;
        }
        if !new_who.contains(&w) {
            if said.insert(w.clone()) {
                lines.push(format!("- {w}"));
            }
        } else {
            lines.push(format!("- {k}: {}", cut(v, 120)));
        }
    }
    let total = lines.len();
    lines.truncate(limit);
    (lines, total)
}

/// One phase of the unchanged data's replay, as a file keeps it: name and hash of each value.
struct BasePhase {
    hashes: HashMap<String, u64>,
}

/// Compares a phase with the unchanged data's: the names that differ.
fn differing(base: &BasePhase, mine: &Obs, ignore: &HashSet<String>) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for (k, v) in &mine.list {
        seen.insert(k.as_str());
        if ignore.contains(k) {
            continue;
        }
        if base.hashes.get(k) != Some(&fnv(v.as_bytes())) {
            names.push(k.clone());
        }
    }
    let mut lost: Vec<String> = base.hashes.keys().filter(|k| !seen.contains(k.as_str()) && !ignore.contains(*k)).map(|k| format!("(gone) {k}")).collect();
    lost.sort();
    names.extend(lost);
    names
}

/// The part of a name after the thing it is about, by which stored fields are known.
fn field_of(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(_, f)| f)
}

// --------------------------------------------------------------------------------- the children

static PANIC: Mutex<String> = Mutex::new(String::new());

/// The last panic of this process (its message and place), kept instead of printed.
fn last_panic() -> String {
    PANIC.lock().map(|p| p.clone()).unwrap_or_default()
}

fn quiet_panics() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let at = info.location().map_or(String::new(), |l| format!(" ({}:{})", l.file(), l.line()));
        if let Ok(mut p) = PANIC.lock() {
            *p = format!("{}{at}", cut(&msg, 200));
        }
    }));
}

fn leak(d: GameData) -> &'static GameData {
    Box::leak(Box::new(d))
}

fn write_file(path: &Path, text: &str) {
    if let Err(e) = std::fs::write(path, text) {
        eprintln!("ffh effects: {}: {e}", path.display());
        std::process::exit(3);
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(","))
}

/// The unchanged data's run of one entity: writes the plan (`plan`), the observations' hashes
/// (`base`), the entity's row (`row`) and the JSON of its difference (`json`) into `dir`.
fn child_base(table: &str, name: &str, dir: &Path, diff_max: usize) {
    let d = leak(load(&[]).unwrap_or_else(|e| die(&e)));
    let rows = raw_rows().unwrap_or_else(|e| die(&e));
    let row = rows.iter().find(|(t, _)| t == table).and_then(|(_, r)| r.iter().find(|r| type_of(r) == name)).unwrap_or_else(|| die("no such entity"));
    write_file(&dir.join("row"), &row_text(d, table, name).unwrap_or_default());
    let (plan, why) = make_plan(d, table, name, row);
    write_file(&dir.join("plan"), &plan.to_text());

    // Without the entity: the same game with it unused; for a civilization or leader, the
    // default civilization's.
    let start = plan.act.iter().any(|a| a == "start");
    let other = Plan { civ: None, leader: None, ..plan.clone() };
    let mut before: BTreeMap<&'static str, Obs> = BTreeMap::new();
    let without = catch_unwind(AssertUnwindSafe(|| {
        replay(d, if start { &other } else { &plan }, (table, name), false, &mut |phase, o| {
            before.insert(phase, o);
            true
        })
    }));
    if without.is_err() {
        before.clear();
    }
    let mut text = String::new();
    let mut after: BTreeMap<&'static str, Obs> = BTreeMap::new();
    let done = catch_unwind(AssertUnwindSafe(|| {
        replay(d, &plan, (table, name), true, &mut |phase, o| {
            let _ = writeln!(text, "#{phase}");
            for (k, v) in &o.list {
                let _ = writeln!(text, "{:016x}\t{}", fnv(v.as_bytes()), k.replace('\n', " "));
            }
            after.insert(phase, o);
            true
        })
    }));
    let (how, broke) = match done {
        Ok(how) => (how, None),
        Err(_) => (Vec::new(), Some(format!("the scenario panics: {}", last_panic()))),
    };
    write_file(&dir.join("base"), &text);

    let mut json = format!("{{\"table\":{},\"entity\":{}", json_str(table), json_str(name));
    let _ = write!(json, ",\"applied\":{}", broke.is_none() && !plan.act.is_empty());
    let _ = write!(json, ",\"how\":{}", json_list(&how));
    if let Some(why) = broke.or(why) {
        let _ = write!(json, ",\"refused\":{}", json_str(&why));
    }
    let lines: Vec<String> = plan.to_text().lines().map(|l| l.replace('\t', " ")).collect();
    let _ = write!(json, ",\"plan\":{}", json_list(&lines));
    json.push_str(",\"diff\":{");
    let mut first = true;
    for phase in PHASES {
        let (Some(a), Some(b)) = (before.get(phase), after.get(phase)) else { continue };
        let (lines, total) = diff_lines(d, a, b, diff_max);
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(json, "{}:{{\"n\":{total},\"lines\":{}}}", json_str(phase), json_list(&lines));
    }
    json.push('}');
    write_file(&dir.join("json"), &json);
}

fn die(msg: &str) -> ! {
    eprintln!("ffh effects: {msg}");
    std::process::exit(3)
}

fn read_base(dir: &Path) -> HashMap<String, BasePhase> {
    let text = std::fs::read_to_string(dir.join("base")).unwrap_or_else(|e| die(&format!("base: {e}")));
    let mut out: HashMap<String, BasePhase> = HashMap::new();
    let mut phase = String::new();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix('#') {
            phase = p.to_string();
            out.insert(phase.clone(), BasePhase { hashes: HashMap::new() });
        } else if let Some((h, k)) = line.split_once('\t') {
            if let (Ok(h), Some(b)) = (u64::from_str_radix(h, 16), out.get_mut(&phase)) {
                b.hashes.insert(k.to_string(), h);
            }
        }
    }
    out
}

/// One replay on data without `key` (an empty `key`: the same data, the control). Writes `out`
/// into `dir`: the result's word, then its details, one a line.
fn child_key(table: &str, name: &str, key: &str, dir: &Path) {
    let patches = if key.is_empty() { Vec::new() } else { vec![Patch::remove(table, name, key)] };
    let out = dir.join("out");
    let d = match load(&patches) {
        Ok(d) => leak(d),
        Err(e) => return write_file(&out, &format!("breaks\n{}", e.replace('\n', " "))),
    };
    let row = std::fs::read_to_string(dir.join("row")).unwrap_or_default();
    if !key.is_empty() && row_text(d, table, name).is_some_and(|r| r == row) {
        return write_file(&out, "default");
    }
    let plan = Plan::from_text(&std::fs::read_to_string(dir.join("plan")).unwrap_or_else(|e| die(&format!("plan: {e}"))));
    let ignore: HashSet<String> = std::fs::read_to_string(dir.join("ignore")).unwrap_or_default().lines().map(|n| n.strip_prefix("(gone) ").unwrap_or(n).to_string()).collect();
    let base = read_base(dir);
    let mut stored: Vec<String> = Vec::new();
    let mut stored_fields: HashSet<String> = HashSet::new();
    let mut found: Option<(&'static str, Vec<String>)> = None;
    let mut all: Vec<String> = Vec::new();
    let done = catch_unwind(AssertUnwindSafe(|| {
        replay(d, &plan, (table, name), true, &mut |phase, o| {
            let Some(b) = base.get(phase) else { return false };
            let names = differing(b, &o, &ignore);
            if key.is_empty() {
                all.extend(names);
                return true;
            }
            // Fields that store the value: remembered, and no effect by themselves. A field that
            // differs later without having differed at once is one, and so is the game's own state
            // ([`STATE`]). The saved game alone says that something is stored, not that it is read.
            let (told, kept): (Vec<String>, Vec<String>) = names.into_iter().partition(|n| {
                let field = field_of(n);
                let at_once = phase == "now" || phase == "start";
                n != SAVED && (n.ends_with(')') || STATE.contains(&field) || (!at_once && !stored_fields.contains(field)))
            });
            for n in kept {
                if n != SAVED {
                    stored_fields.insert(field_of(&n).to_string());
                    stored.push(n);
                } else if stored.is_empty() {
                    stored.push(n);
                }
            }
            if told.is_empty() {
                return true;
            }
            found = Some((phase, told));
            false
        })
    }));
    let text = if done.is_err() {
        format!("breaks\n{}", last_panic().replace('\n', " "))
    } else if key.is_empty() {
        format!("control\n{}", all.join("\n"))
    } else if let Some((phase, names)) = found {
        let shown: Vec<String> = names.iter().take(6).map(|n| n.replace('\n', " ")).collect();
        format!("effective\n{phase}\n{}\n{}", names.len(), shown.join("\n"))
    } else if !stored.is_empty() {
        let shown: Vec<String> = stored.iter().take(6).map(|n| n.replace('\n', " ")).collect();
        format!("stored\n{}", shown.join("\n"))
    } else {
        "none".to_string()
    };
    write_file(&out, &text);
}

// ----------------------------------------------------------------------------------- the parent

struct Options {
    tables: Vec<String>,
    entities: Vec<String>,
    jobs: usize,
    out: Option<PathBuf>,
    per_key: usize,
    ablate: bool,
    diff_lines: usize,
    timeout: Duration,
}

fn effects_usage() -> ! {
    eprintln!("usage: ffh effects [--table T[,T2..]] [--entity E[,E2..]] [--jobs N] [--out FILE] [--per-key N] [--no-ablate] [--diff-lines N] [--timeout SECONDS]");
    eprintln!("       tables: {}", TABLES.join(" "));
    std::process::exit(2)
}

/// One entity's work: which keys are replayed and which are not, with the reason.
struct Job {
    table: String,
    entity: String,
    keys: Vec<String>,
    skipped: Vec<(String, String)>,
}

/// `ffh effects` (module comment).
pub fn cmd_effects(args: &[String]) {
    // The child processes of the parent below.
    match args.first().map(String::as_str) {
        Some("--child-base") if args.len() == 5 => {
            quiet_panics();
            return child_base(&args[1], &args[2], Path::new(&args[3]), args[4].parse().unwrap_or(150));
        }
        Some("--child-key") if args.len() == 5 => {
            quiet_panics();
            return child_key(&args[1], &args[2], &args[3], Path::new(&args[4]));
        }
        _ => {}
    }

    let mut opt = Options {
        tables: Vec::new(),
        entities: Vec::new(),
        jobs: std::thread::available_parallelism().map_or(1, |n| n.get()),
        out: None,
        per_key: 0,
        ablate: true,
        diff_lines: 150,
        timeout: Duration::from_secs(60),
    };
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--no-ablate" {
            opt.ablate = false;
            i += 1;
            continue;
        }
        let Some(v) = args.get(i + 1) else { effects_usage() };
        let number = || v.parse::<usize>().unwrap_or_else(|_| effects_usage());
        match args[i].as_str() {
            "--table" => opt.tables.extend(v.split(',').map(|t| t.trim_end_matches(".jsonc").to_string())),
            "--entity" => opt.entities.extend(v.split(',').map(str::to_string)),
            "--jobs" => opt.jobs = number().max(1),
            "--out" => opt.out = Some(PathBuf::from(v)),
            "--per-key" => opt.per_key = number(),
            "--diff-lines" => opt.diff_lines = number(),
            "--timeout" => opt.timeout = Duration::from_secs(number().max(1) as u64),
            _ => effects_usage(),
        }
        i += 2;
    }
    if let Some(t) = opt.tables.iter().find(|t| !TABLES.contains(&t.as_str())) {
        eprintln!("ffh effects: no scenario for table {t}");
        effects_usage();
    }

    let began = Instant::now();
    let rows = raw_rows().unwrap_or_else(|e| die(&e));
    let jobs = plan_jobs(&opt, &rows);
    if jobs.is_empty() {
        die("no such entity");
    }
    let replays: usize = jobs.iter().map(|j| j.keys.len()).sum();
    eprintln!("ffh effects: {} entities, {replays} keys to replay, {} at a time", jobs.len(), opt.jobs);

    let tmp = std::env::temp_dir().join(format!("ffh-effects-{}", std::process::id()));
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let out: Box<dyn std::io::Write + Send> = match &opt.out {
        Some(p) => Box::new(std::fs::File::create(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())))),
        None => Box::new(std::io::stdout()),
    };
    let sink = Mutex::new(out);
    // The lines come out in the jobs' order whatever the threads do.
    let ready: Mutex<(usize, BTreeMap<usize, String>)> = Mutex::new((0, BTreeMap::new()));
    std::thread::scope(|scope| {
        for worker in 0..opt.jobs.min(jobs.len()) {
            let (jobs, next, done, sink, ready, opt) = (&jobs, &next, &done, &sink, &ready, &opt);
            let dir = tmp.join(worker.to_string());
            scope.spawn(move || {
                if let Err(e) = std::fs::create_dir_all(&dir) {
                    die(&format!("{}: {e}", dir.display()));
                }
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(k) else { break };
                    let line = catch_unwind(AssertUnwindSafe(|| run_job(job, &dir, opt)))
                        .unwrap_or_else(|_| format!("{{\"table\":{},\"entity\":{},\"applied\":false,\"refused\":\"the instrument panics\"}}", json_str(&job.table), json_str(&job.entity)));
                    let mut r = ready.lock().expect("no worker panics holding it");
                    r.1.insert(k, line);
                    while let Some(line) = { let at = r.0; r.1.remove(&at) } {
                        r.0 += 1;
                        let mut w = sink.lock().expect("no worker panics holding it");
                        if writeln!(w, "{line}").and_then(|_| w.flush()).is_err() {
                            die("cannot write the output");
                        }
                    }
                    drop(r);
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if n % 50 == 0 {
                        eprintln!("ffh effects: {n}/{} entities, {:.0} s", jobs.len(), began.elapsed().as_secs_f64());
                    }
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&tmp);
    eprintln!("ffh effects: done in {:.0} s", began.elapsed().as_secs_f64());
}

/// Which entities run, and for each which of its keys are replayed. With `--per-key N` a key that
/// many entities set is replayed for N of them, spread over the table.
fn plan_jobs(opt: &Options, rows: &Rows) -> Vec<Job> {
    let mut jobs = Vec::new();
    for (table, list) in rows {
        if !opt.tables.is_empty() && !opt.tables.contains(table) {
            continue;
        }
        let wanted: Vec<&Value> = list.iter().filter(|r| !type_of(r).is_empty() && (opt.entities.is_empty() || opt.entities.iter().any(|e| e == type_of(r)))).collect();
        let limit = if table == "leader_heads" && opt.per_key == 0 && opt.entities.is_empty() { LEADERS_PER_KEY } else { opt.per_key };
        // Per key, the entities that set it to something (an empty text or list is a default).
        let empty = |v: &Value| match v {
            Value::Null => true,
            Value::Str(s) => s.is_empty() || s == "NONE",
            Value::Arr(a) => a.is_empty(),
            Value::Obj(o) => o.is_empty(),
            _ => false,
        };
        let mut holders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for r in &wanted {
            for (k, v) in r.as_obj().unwrap_or(&[]) {
                if !empty(v) && skip_reason(table, k).is_none() {
                    holders.entry(k).or_default().push(type_of(r));
                }
            }
        }
        let mut chosen: HashMap<&str, HashSet<&str>> = HashMap::new();
        for (k, names) in &holders {
            let n = names.len();
            let pick: HashSet<&str> = if limit == 0 || n <= limit { names.iter().copied().collect() } else { (0..limit).map(|i| names[i * n / limit]).collect() };
            chosen.insert(k, pick);
        }
        for r in &wanted {
            let name = type_of(r);
            let mut job = Job { table: table.clone(), entity: name.to_string(), keys: Vec::new(), skipped: Vec::new() };
            for (k, v) in r.as_obj().unwrap_or(&[]) {
                if let Some(why) = skip_reason(table, k) {
                    job.skipped.push((k.clone(), why.to_string()));
                } else if empty(v) {
                    job.skipped.push((k.clone(), "empty".to_string()));
                } else if !opt.ablate {
                    job.skipped.push((k.clone(), "--no-ablate".to_string()));
                } else if !chosen.get(k.as_str()).is_some_and(|c| c.contains(name)) {
                    job.skipped.push((k.clone(), "--per-key: other entities stand for it".to_string()));
                } else {
                    job.keys.push(k.clone());
                }
            }
            jobs.push(job);
        }
    }
    jobs
}

/// Runs this program with `args`; an error says how it ended.
fn run_child(args: &[&str], timeout: Duration) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(exe)
        .arg("effects")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("the process ended with {status}")),
            Ok(None) if began.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("still running after {} s", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(4)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// How [`act`] says that the rules did not let the entity be used.
const NOT_USED: &[&str] = &["not cast: ", "the rules find nothing to trigger it on", "not buildable on the worked plot"];

/// One entity: its unchanged run, the control, then a replay for each key. Returns its JSON line.
fn run_job(job: &Job, dir: &Path, opt: &Options) -> String {
    for f in ["plan", "base", "row", "json", "ignore", "out"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let at = dir.to_string_lossy().to_string();
    let max = opt.diff_lines.to_string();
    let base = run_child(&["--child-base", &job.table, &job.entity, &at, &max], opt.timeout * 4);
    let mut json = match (base, std::fs::read_to_string(dir.join("json"))) {
        (Ok(()), Ok(j)) => j,
        (b, _) => {
            let why = b.err().unwrap_or_else(|| "no result".into());
            return format!("{{\"table\":{},\"entity\":{},\"applied\":false,\"refused\":{}}}", json_str(&job.table), json_str(&job.entity), json_str(&why));
        }
    };
    let replay = |key: &str| -> Vec<String> {
        let _ = std::fs::remove_file(dir.join("out"));
        match run_child(&["--child-key", &job.table, &job.entity, key, &at], opt.timeout) {
            Ok(()) => std::fs::read_to_string(dir.join("out")).unwrap_or_default().lines().map(str::to_string).collect(),
            Err(e) => vec!["breaks".into(), e],
        }
    };
    let applied = json.contains("\"applied\":true");
    // Not used after all: what its keys would do then was not tried. (Its prerequisites were.)
    let idle = NOT_USED.iter().any(|w| json.contains(&format!("\"{w}")));
    let mut keys: Vec<String> = Vec::new();
    if !job.keys.is_empty() && applied {
        let control = replay("");
        if control.first().map(String::as_str) != Some("control") {
            let _ = write!(json, ",\"refused_keys\":{}", json_str(&format!("the control replay fails: {}", control.join(" "))));
        } else {
            let names = &control[1..];
            if !names.is_empty() {
                write_file(&dir.join("ignore"), &names.join("\n"));
                let shown: Vec<String> = names.iter().take(20).cloned().collect();
                let _ = write!(json, ",\"control\":{}", json_list(&shown));
            }
            for key in &job.keys {
                let r = replay(key);
                let word = r.first().map_or("breaks", String::as_str);
                let rest = r.get(1..).unwrap_or(&[]);
                keys.push(match word {
                    "effective" => format!(
                        "{}:{{\"r\":\"effective\",\"phase\":{},\"n\":{},\"by\":{}}}",
                        json_str(key),
                        json_str(rest.first().map_or("", String::as_str)),
                        rest.get(1).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0),
                        json_list(rest.get(2..).unwrap_or(&[]))
                    ),
                    "stored" => format!("{}:{{\"r\":\"stored\",\"by\":{}}}", json_str(key), json_list(rest)),
                    "none" if idle => format!("{}:{{\"r\":\"skipped\",\"why\":\"the entity could not be used\"}}", json_str(key)),
                    "none" | "default" => format!("{}:{{\"r\":\"{word}\"}}", json_str(key)),
                    _ => format!("{}:{{\"r\":\"breaks\",\"why\":{}}}", json_str(key), json_str(&rest.join(" "))),
                });
            }
        }
    } else {
        for key in &job.keys {
            keys.push(format!("{}:{{\"r\":\"skipped\",\"why\":\"the entity could not be used\"}}", json_str(key)));
        }
    }
    for (key, why) in &job.skipped {
        keys.push(format!("{}:{{\"r\":\"skipped\",\"why\":{}}}", json_str(key), json_str(why)));
    }
    let _ = write!(json, ",\"keys\":{{{}}}}}", keys.join(","));
    json
}
