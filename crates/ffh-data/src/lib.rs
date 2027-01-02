//! FFH2 game data: loads `data/json/*.jsonc` (JSON with comments) into typed info tables.
//!
//! The tables are a port of the DLL's `CvInfos.cpp`; the data began as FFH2 0.41's XML.
//! Field names mirror the C++ members (`m_iMoves` -> `moves`,
//! `m_piYieldChange` -> `yield_change`), so ported rules code maps
//! `kInfo.getMoves()` to `info.moves`.

pub mod defines;
pub mod defines_gen;
pub mod enums;
pub mod idx;
pub mod infos;
pub mod jsonc;
pub mod registry;
pub mod text;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub use defines::{DefineMap, DefineVal};
pub use defines_gen::Defines;
pub use enums::*;
pub use idx::{opt_from_i32, opt_to_i32, Idx, IdxVec};
pub use infos::*;
pub use registry::{Ctx, InfoId, Rd, Registry};
pub use text::Text;
use jsonc::Value;

/// Declares every info table: field, id type, info type, reader fn. Its data file is
/// `json/<field>.jsonc`.
macro_rules! game_data {
    ($( $field:ident : $id:ty => $info:ty, $read:path; )*) => {
        /// All static game data. Load once, then share as `&'static GameData`.
        pub struct GameData {
            pub reg: Registry,
            pub define_map: DefineMap,
            pub defines: Defines,
            pub text: Text,
            /// The lines each civilization's leaders have for each other civilization
            /// (`text/barks.md`, Markdown; empty when absent). Presentation only: ffh-play reads it.
            pub barks: String,
            /// Non-fatal data problems found while loading (unknown types etc.).
            pub warnings: Vec<String>,
            $( pub $field: IdxVec<$id, $info>, )*
            /// Derived at load (not in the data files): the promotions with `promotion_combat_mod > 0`, in id
            /// order. `CvUnit::maxCombatStr` only reads those, so it scans this short list
            /// instead of every promotion.
            pub combat_mod_promotions: Vec<PromotionType>,
            /// Derived at load: the buildings with an effect on the units
            /// they unlock (`unlocked_unit_*`), in id order.
            pub unlocking_buildings: Vec<BuildingType>,
            /// Derived at load: the buildings with `population_commerce`, in id order.
            pub population_commerce_buildings: Vec<BuildingType>,
            /// Derived at load: the buildings with `guard_muster_change`, in id order.
            pub guard_muster_buildings: Vec<BuildingType>,
            /// Derived at load: the promotions that are races, in id order.
            pub races: Vec<PromotionType>,
            /// Derived at load: the buildings with a `guard_unit`, in id order.
            pub guard_unit_buildings: Vec<BuildingType>,
            /// Derived at load (docs/SIEGES.md): the default guard type, the unit type of
            /// `city_guard` rank 1 (a city with no building's `guard_unit` has guards of it).
            pub default_guard_unit: Option<UnitType>,
            /// Derived at load: the buildings with a `bonus_yield_change`, in id order.
            pub bonus_yield_buildings: Vec<BuildingType>,
            /// Derived at load: the buildings with `train_units` (the cards', docs/CARDS.md), in
            /// id order.
            pub train_unit_buildings: Vec<BuildingType>,
            /// Derived at load: the buildings with `rebirth_range` (the Font of Rebirth), in id
            /// order.
            pub rebirth_buildings: Vec<BuildingType>,
            /// Derived at load: the improvements with `claim_range` (the Trading Post), in id
            /// order.
            pub claim_improvements: Vec<ImprovementType>,
            /// Derived at load: for each tech, the improvements that raise the research rate on it
            /// and by how many percent (`ImprovementInfo::tech_research_bonus`), in improvement id
            /// order.
            pub tech_research_bonuses: IdxVec<TechType, Vec<(ImprovementType, i32)>>,
            /// Set at load: how many improvements are the game's own; the great-person cards'
            /// come after them (docs/CARDS.md). Map generation draws nothing for a card's
            /// improvement that never appears, so the cards leave the generated maps as they were.
            pub own_improvements: usize,
            /// Derived at load (docs/CARDS.md, "New data keys"): the promotions with battle magic
            /// (`PromotionInfo::magic`), in id order.
            pub magic_promotions: Vec<PromotionType>,
            /// Career entries only. Stable data order for offers and ability lookups.
            pub training_promotions: Vec<PromotionType>,
            /// Optional abilities that an explicitly learned card teaches a unit.
            pub card_promotions: Vec<PromotionType>,
            /// Derived at load (docs/CARDS.md, "New data keys"): the promotions with a battle kit
            /// (`PromotionInfo::kit`), in id order.
            pub kit_promotions: Vec<PromotionType>,
            /// Derived at load: the spells [`GameData::engage_battle_spells`] can pick (an
            /// illusion, a charm, a heal or an attack, and not a Wonder's outcome), in id order.
            /// It reads only these instead of every spell, for each fighter of each battle plan.
            pub battle_spells: Vec<SpellType>,
            /// Derived at load: the aura spells (`SpellInfo::aura`), in id order.
            pub aura_spells: Vec<SpellType>,
            /// Derived at load: the battle summons (`SpellInfo::battle_summon`), in id order
            /// ([`GameData::battle_summons`] reads only these: a squad's places ask it per unit).
            pub battle_summon_spells: Vec<SpellType>,
            /// Derived at load: the promotions with a battle value the engagement reads per
            /// fighter or per pair (`damage_vs`, `resist_vs`, `armor_piercing`, `pursuit`,
            /// `attack_damage_type`, `first_melee_pattern`, `heal_behind`, `damage_vs_guards`,
            /// `naval_damage_vs`), in id order. Those reads scan this short list instead of every
            /// promotion.
            pub battle_promotions: Vec<PromotionType>,
            /// Derived at load: for each unit type, the unit classes it upgrades to
            /// (`UnitInfo::upgrade_unit_class`), in class id order.
            pub upgrade_classes: IdxVec<UnitType, Vec<UnitClassType>>,
        }

        /// (data file, registry class) for every info table, in load order.
        pub const INFO_FILES: &[(&str, &str)] = &[ $( (concat!(stringify!($field), ".jsonc"), <$id as InfoId>::CLASS), )* ];

        impl GameData {
            fn load_tables(docs: &Docs, reg: Registry, define_map: DefineMap, text: Text) -> GameData {
                let mut warnings = Vec::new();
                $(
                    let $field: IdxVec<$id, $info> = {
                        let file = concat!(stringify!($field), ".jsonc");
                        let doc = docs.get(file);
                        let cx = Ctx::new(&reg, file);
                        let mut v = IdxVec::new();
                        for e in entries(doc) {
                            cx.set_entry(e.get("type").and_then(Value::as_str).unwrap_or(""));
                            let rd = Rd::new(e, &cx);
                            v.push($read(&rd));
                            rd.check_unread();
                        }
                        warnings.extend(cx.warnings.into_inner());
                        v
                    };
                )*
                let defines = Defines::from_map(&define_map);
                // (derived tables are filled by `GameData::derive`)
                GameData { reg, define_map, defines, text, barks: String::new(), warnings, $( $field, )* combat_mod_promotions: Vec::new(), unlocking_buildings: Vec::new(), population_commerce_buildings: Vec::new(), guard_muster_buildings: Vec::new(), races: Vec::new(), guard_unit_buildings: Vec::new(), default_guard_unit: None, bonus_yield_buildings: Vec::new(), train_unit_buildings: Vec::new(), rebirth_buildings: Vec::new(), claim_improvements: Vec::new(), tech_research_bonuses: IdxVec::new(), own_improvements: 0, magic_promotions: Vec::new(), training_promotions: Vec::new(), card_promotions: Vec::new(), kit_promotions: Vec::new(), battle_spells: Vec::new(), aura_spells: Vec::new(), battle_summon_spells: Vec::new(), battle_promotions: Vec::new(), upgrade_classes: IdxVec::new() }
            }

            /// Everything loaded, one `(name, Debug text)` line per table entry, in a fixed order
            /// (the registry and the defines sorted): two loads compare line by line, to show a
            /// change of the data's format or of the loader left the game's data as it was.
            pub fn dump(&self) -> Vec<(String, String)> {
                let mut out = Vec::new();
                for class in self.reg.classes() {
                    out.push((format!("reg.{class}"), format!("{:?}", self.reg.names_of(class))));
                }
                let mut defines: Vec<_> = self.define_map.map.iter().map(|(k, v)| (k.clone(), format!("{v:?}"))).collect();
                defines.sort();
                for (k, v) in defines {
                    out.push((format!("define.{k}"), v));
                }
                out.push(("defines".to_string(), format!("{:?}", self.defines)));
                $(
                    for (i, e) in self.$field.iter().enumerate() {
                        out.push((format!("{}[{}]", stringify!($field), i), format!("{e:?}")));
                    }
                )*
                out.push(("combat_mod_promotions".to_string(), format!("{:?}", self.combat_mod_promotions)));
                out.push(("unlocking_buildings".to_string(), format!("{:?}", self.unlocking_buildings)));
                out.push(("tech_research_bonuses".to_string(), format!("{:?}", self.tech_research_bonuses)));
                out.push(("warnings".to_string(), format!("{:?}", self.warnings)));
                out
            }
        }
    };
}

game_data! {
    // ---- BasicInfos ----
    alignments: AlignmentType => AlignmentInfo, basic::read_alignment;
    attitudes: AttitudeType => AttitudeInfo, basic::read_attitude;
    calendars: CalendarType => CalendarInfo, basic::read_calendar;
    damages: DamageType => DamageInfo, basic::read_damage;
    denials: DenialType => DenialInfo, basic::read_denial;
    domains: DomainType => DomainInfo, basic::read_domain;
    invisibles: InvisibleType => InvisibleInfo, basic::read_invisible;
    memories: MemoryType => MemoryInfo, basic::read_memory;
    months: MonthType => MonthInfo, basic::read_month;
    seasons: SeasonType => SeasonInfo, basic::read_season;
    unit_ais: UnitAIType => UnitAIInfo, basic::read_unit_ai;
    unit_combats: UnitCombatType => UnitCombatInfo, basic::read_unit_combat;
    // ---- Terrain ----
    yields: YieldType => YieldInfo, terrain::read_yield;
    terrains: TerrainType => TerrainInfo, terrain::read_terrain;
    features: FeatureType => FeatureInfo, terrain::read_feature;
    bonus_classes: BonusClassType => BonusClassInfo, terrain::read_bonus_class;
    bonuses: BonusType => BonusInfo, terrain::read_bonus;
    improvements: ImprovementType => ImprovementInfo, terrain::read_improvement;
    routes: RouteType => RouteInfo, terrain::read_route;
    // ---- GameInfo ----
    commerces: CommerceType => CommerceInfo, game::read_commerce;
    game_speeds: GameSpeedType => GameSpeedInfo, game::read_game_speed;
    worlds: WorldSizeType => WorldInfo, game::read_world;
    climates: ClimateType => ClimateInfo, game::read_climate;
    sea_levels: SeaLevelType => SeaLevelInfo, game::read_sea_level;
    handicaps: HandicapType => HandicapInfo, game::read_handicap;
    game_options: GameOptionType => GameOptionInfo, game::read_game_option;
    goodies: GoodyType => GoodyInfo, game::read_goody;
    hurries: HurryType => HurryInfo, game::read_hurry;
    culture_levels: CultureLevelType => CultureLevelInfo, game::read_culture_level;
    victories: VictoryType => VictoryInfo, game::read_victory;
    processes: ProcessType => ProcessInfo, game::read_process;
    emphasizes: EmphasizeType => EmphasizeInfo, game::read_emphasize;
    specialists: SpecialistType => SpecialistInfo, civics::read_specialist;
    religions: ReligionType => ReligionInfo, civics::read_religion;
    corporations: CorporationType => CorporationInfo, civics::read_corporation;
    civic_options: CivicOptionType => CivicOptionInfo, civics::read_civic_option;
    civics: CivicType => CivicInfo, civics::read_civic;
    votes: VoteType => VoteInfo, civics::read_vote;
    vote_sources: VoteSourceType => VoteSourceInfo, civics::read_vote_source;
    espionage_missions: EspionageMissionType => EspionageMissionInfo, civics::read_espionage_mission;
    projects: ProjectType => ProjectInfo, civics::read_project;
    // ---- Technologies ----
    techs: TechType => TechInfo, civics::read_tech;
    // ---- Buildings ----
    special_buildings: SpecialBuildingType => SpecialBuildingInfo, building::read_special_building;
    building_classes: BuildingClassType => BuildingClassInfo, building::read_building_class;
    buildings: BuildingType => BuildingInfo, building::read_building;
    // ---- Civilizations ----
    traits: TraitType => TraitInfo, civ::read_trait;
    civilizations: CivilizationType => CivilizationInfo, civ::read_civilization;
    leader_heads: LeaderHeadType => LeaderHeadInfo, civ::read_leader_head;
    diplomacies: DiploCommentType => DiplomacyInfo, game::read_diplomacy;
    // ---- Units ----
    special_units: SpecialUnitType => SpecialUnitInfo, unit::read_special_unit;
    unit_classes: UnitClassType => UnitClassInfo, unit::read_unit_class;
    promotions: PromotionType => PromotionInfo, unit::read_promotion;
    builds: BuildType => BuildInfo, unit::read_build;
    units: UnitType => UnitInfo, unit::read_unit;
    spells: SpellType => SpellInfo, unit::read_spell;
    automates: AutomateType => AutomateInfo, unit::read_automate;
    commands: CommandType => CommandInfo, unit::read_command;
    missions: MissionType => MissionInfo, unit::read_mission;
    // ---- Events ----
    events: EventType => EventInfo, event::read_event;
    event_triggers: EventTriggerType => EventTriggerInfo, event::read_event_trigger;
    // ---- This game's own rules (not FFH2's) ----
    city_roles: CityRoleType => CityRoleInfo, governor::read_city_role;
    tech_lanes: TechLaneType => TechLaneInfo, tech_lane::read_tech_lane;
    sea_names: SeaNameType => SeaNameInfo, sea::read_sea_names;
    // Presentation: the keywords and their reminder texts (docs/PLAY_DESIGN.md).
    keywords: KeywordType => KeywordInfo, keyword::read_keyword;
}

/// Type lists of `global_types.jsonc` (key, registry class): types the data names that are
/// no table's entries.
pub const GLOBAL_TYPE_LISTS: &[(&str, &str)] = &[
    ("flavor_types", "FlavorTypes"),
    ("art_style_types", "ArtStyleTypes"),
    ("city_size_types", "CitySizeTypes"),
    ("contact_types", "ContactTypes"),
    ("diplomacy_power_types", "DiplomacyPowerTypes"),
    ("direction_types", "DirectionTypes"),
    // The automate entries have no `type`; C++ names them from this list.
    ("automate_types", "AutomateInfo"),
];

/// The defines files, in load order (a later file's value replaces an earlier one's).
pub const DEFINES_FILES: &[&str] = &["global_defines.jsonc", "global_defines_alt.jsonc", "python_callback_defines.jsonc", "rules_defines.jsonc"];

struct Docs {
    docs: Vec<(String, Value)>,
}

impl Docs {
    fn get(&self, file: &str) -> &Value {
        &self.docs.iter().find(|(f, _)| f == file).expect("document not loaded").1
    }
}

/// The entries of a table's file: the items of its top-level list.
fn entries(doc: &Value) -> &[Value] {
    doc.as_arr().unwrap_or(&[])
}

#[derive(Debug)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

/// Abstract read-only source of game data files (`json/*.jsonc`, `json/cards/*.jsonc`,
/// `text/en.tsv`, `text/barks.md`). Paths use `/` separators relative to the data root.
pub trait DataSource {
    fn read(&self, rel: &str) -> Result<Vec<u8>, String>;
    fn list_dir(&self, rel: &str) -> Vec<String>;
}

struct DirSource<'a>(&'a Path);

impl DirSource<'_> {
    fn path(&self, rel: &str) -> PathBuf {
        let mut p = self.0.to_path_buf();
        for c in rel.split('/') {
            if !c.is_empty() {
                p.push(c);
            }
        }
        p
    }
}

impl DataSource for DirSource<'_> {
    fn read(&self, rel: &str) -> Result<Vec<u8>, String> {
        let p = self.path(rel);
        std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
    }

    fn list_dir(&self, rel: &str) -> Vec<String> {
        let p = self.path(rel);
        match std::fs::read_dir(&p) {
            Ok(rd) => rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().to_str().map(str::to_string)).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// The great-person deck's cards (docs/DECKS.md, "The deck as built"): one file per card, each an
/// object whose members are info tables (a table's file name without `.jsonc`: `techs`, `units`,
/// `promotions`, `buildings`, `spells`, ...) holding the entries the card adds, plus `text`, an
/// object of the card's English text (TXT_KEY -> string). The entries are appended to their
/// tables after the tables' own (and the building variants), the files in name order, so the
/// game's own types keep their ids.
pub const CARDS_DIR: &str = "cards";

/// Appends every card file's entries to their tables (see [`CARDS_DIR`]); returns the cards' text.
fn add_card_files(docs: &mut [(String, Value)], src: &dyn DataSource) -> Result<Vec<(String, String)>, LoadError> {
    let mut names: Vec<String> = src.list_dir(&format!("json/{CARDS_DIR}")).into_iter().filter(|n| n.ends_with(".jsonc")).collect();
    names.sort();
    let mut text = Vec::new();
    for name in names {
        let rel = format!("{CARDS_DIR}/{name}");
        let doc = read_doc(src, &rel)?;
        let Value::Obj(members) = doc else {
            return Err(LoadError(format!("{rel}: expected an object of tables")));
        };
        for (key, val) in members {
            if key == "text" {
                let Value::Obj(lines) = val else {
                    return Err(LoadError(format!("{rel}: text must be an object")));
                };
                for (k, v) in lines {
                    let Some(v) = v.as_str() else {
                        return Err(LoadError(format!("{rel}: text {k} is not a string")));
                    };
                    text.push((k, v.to_string()));
                }
                continue;
            }
            let file = format!("{key}.jsonc");
            let Some((_, Value::Arr(entries))) = docs.iter_mut().find(|(f, _)| *f == file) else {
                return Err(LoadError(format!("{rel}: {key} is no info table")));
            };
            let Value::Arr(added) = val else {
                return Err(LoadError(format!("{rel}: {key} must be a list of entries")));
            };
            entries.extend(added);
        }
    }
    Ok(text)
}

/// How many entries the card files of the default data directory add to `table` (a table's file
/// name without `.jsonc`): what tests that count a table's entries subtract, to count the
/// game's own (docs/CARDS.md).
pub fn card_entry_count(table: &str) -> usize {
    let dir = default_data_dir().join("json").join(CARDS_DIR);
    let Ok(rd) = std::fs::read_dir(&dir) else { return 0 };
    rd.filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".jsonc"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| jsonc::parse(&text).ok())
        .map(|v| v.get(table).and_then(Value::as_arr).map_or(0, |a| a.len()))
        .sum()
}

fn read_doc(src: &dyn DataSource, rel: &str) -> Result<Value, LoadError> {
    let full = format!("json/{rel}");
    let bytes = src.read(&full).map_err(LoadError)?;
    let text = String::from_utf8(bytes).map_err(|e| LoadError(format!("{full}: {e}")))?;
    jsonc::parse(&text).map_err(|e| LoadError(format!("{full}: {e}")))
}

/// One change to the data as loaded ([`GameData::load_patched`]).
#[derive(Clone, Debug)]
pub struct Patch {
    /// The table's file name without `.jsonc` (`civics`).
    pub table: String,
    /// The entry's `type`.
    pub entry: String,
    /// The entry's top-level key.
    pub key: String,
    /// The key's new value; `None` removes it, so that its reader takes the default.
    pub value: Option<Value>,
}

impl Patch {
    pub fn remove(table: &str, entry: &str, key: &str) -> Patch {
        Patch { table: table.into(), entry: entry.into(), key: key.into(), value: None }
    }

    pub fn set(table: &str, entry: &str, key: &str, value: Value) -> Patch {
        Patch { table: table.into(), entry: entry.into(), key: key.into(), value: Some(value) }
    }

    fn apply(&self, docs: &mut [(String, Value)]) -> Result<(), LoadError> {
        let err = |what: &str| LoadError(format!("patch {}/{}/{}: {what}", self.table, self.entry, self.key));
        let file = format!("{}.jsonc", self.table);
        let Some((_, Value::Arr(list))) = docs.iter_mut().find(|(f, _)| *f == file) else { return Err(err("no such table")) };
        let entry = list.iter_mut().find(|e| e.get("type").and_then(Value::as_str) == Some(self.entry.as_str()));
        let Some(Value::Obj(members)) = entry else { return Err(err("no such entry")) };
        let at = members.iter().position(|(k, _)| *k == self.key);
        match (at, &self.value) {
            (Some(i), Some(v)) => members[i].1 = v.clone(),
            (Some(i), None) => drop(members.remove(i)),
            (None, Some(v)) => members.push((self.key.clone(), v.clone())),
            (None, None) => return Err(err("no such key")),
        }
        Ok(())
    }
}

/// The data directory as a [`DataSource`].
pub fn dir_source(dir: &Path) -> impl DataSource + '_ {
    DirSource(dir)
}

impl GameData {
    /// Loads everything from a data directory containing `json/` and `text/`.
    pub fn load(data_dir: &Path) -> Result<GameData, LoadError> {
        GameData::load_from_source(&DirSource(data_dir))
    }

    /// Loads everything from an arbitrary [`DataSource`] providing `json/` and `text/`.
    pub fn load_from_source(src: &dyn DataSource) -> Result<GameData, LoadError> {
        GameData::load_patched(src, &[])
    }

    /// [`GameData::load_from_source`] with some keys of some entries changed after the cards are
    /// merged in: how the audit's checks (docs/AUDIT.md) ask what a field does. A patch that names
    /// no table, entry or present key is an error, so a check cannot pass by changing nothing.
    pub fn load_patched(src: &dyn DataSource, patches: &[Patch]) -> Result<GameData, LoadError> {
        let mut docs = Vec::new();
        for (file, _) in INFO_FILES {
            let doc = read_doc(src, file)?;
            if doc.as_arr().is_none() {
                return Err(LoadError(format!("{file}: expected a list of entries")));
            }
            docs.push((file.to_string(), doc));
        }
        let own_improvements = docs.iter().find(|(f, _)| f == "improvements.jsonc").and_then(|(_, v)| v.as_arr().map(|a| a.len())).unwrap_or(0);
        let card_text = add_card_files(&mut docs, src)?;
        for patch in patches {
            patch.apply(&mut docs)?;
        }
        let docs = Docs { docs };

        // Pass 1: register every type name.
        let mut reg = Registry::new();
        for (file, class) in INFO_FILES {
            let names = entries(docs.get(file)).iter().map(|e| e.get("type").and_then(Value::as_str).unwrap_or("").to_string()).collect();
            reg.register_class(class, names);
        }
        let gt = read_doc(src, "global_types.jsonc")?;
        for (list, class) in GLOBAL_TYPE_LISTS {
            if let Some(l) = gt.get(list).and_then(Value::as_arr) {
                let names = l.iter().map(|c| c.as_str().unwrap_or("").to_string()).collect();
                reg.register_class(class, names);
            }
        }

        // Defines (text defines resolve through the registry).
        let mut define_map = DefineMap::default();
        for f in DEFINES_FILES {
            define_map.read_file(&read_doc(src, f)?, &reg);
        }

        let mut text = match src.read("text/en.tsv") {
            Ok(b) => Text::parse_tsv(&String::from_utf8_lossy(&b)),
            Err(_) => Text::default(),
        };
        for (k, v) in card_text {
            text.insert(&k, &v);
        }

        // Pass 2: typed tables.
        let mut gd = GameData::load_tables(&docs, reg, define_map, text);
        gd.own_improvements = own_improvements;
        gd.barks = src.read("text/barks.md").ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        for (name, a, b) in &gd.reg.duplicates {
            gd.warnings.push(format!("type {name} registered as both {a} and {b}"));
        }
        gd.check_enum_orders();
        gd.derive();
        Ok(gd)
    }

    /// Fills the derived tables (not in the data files) from the loaded ones.
    fn derive(&mut self) {
        self.combat_mod_promotions =
            self.promotions.keys().filter(|&p| self.promotions[p].promotion_combat_mod > 0).collect();
        self.training_promotions = self.promotions.keys().filter(|&p| self.promotions[p].training.is_some()).collect();
        self.card_promotions = self.promotions.keys().filter(|&p| {
            let info = &self.promotions[p];
            info.min_level != -1 && info.tech_prereq.is_some_and(|t| self.techs[t].card.is_some())
        }).collect();
        self.magic_promotions = self.promotions.keys().filter(|&p| self.promotions[p].magic.any()).collect();
        self.kit_promotions = self.promotions.keys().filter(|&p| self.promotions[p].kit.any()).collect();
        self.battle_promotions = self.promotions.keys().filter(|&p| Self::is_battle_promotion(&self.promotions[p])).collect();
        self.upgrade_classes = IdxVec::from_fn(self.units.len(), |u| self.unit_classes.keys().filter(|&c| self.units[u].upgrade_unit_class[c]).collect());
        self.check_perk_traits();
        self.derive_engagements();
        // (After `derive_engagements`, which marks the Wonders' outcomes.)
        self.battle_spells = self.spells.keys().filter(|&s| Self::is_battle_spell(&self.spells[s])).collect();
        self.aura_spells = self.spells.keys().filter(|&s| self.spells[s].aura).collect();
        self.battle_summon_spells = self.spells.keys().filter(|&s| self.spells[s].battle_summon).collect();
        self.tech_research_bonuses = IdxVec::from_elem(Vec::new(), self.techs.len());
        for i in self.improvements.keys() {
            let info = &self.improvements[i];
            if let Some(t) = info.tech_research_bonus.filter(|_| info.tech_research_percent > 0) {
                self.tech_research_bonuses[t].push((i, info.tech_research_percent));
            }
        }
        self.derive_buildings();
        self.check_keyword_marks();
    }

    /// Warnings for a perk trait (docs/ROLLED_PERKS.md) with a bad tier or family, selectable,
    /// or held by a leader or a civilization as its own trait: nothing applies a perk since
    /// Houses were removed (2026-11-28), so none may reach a player.
    fn check_perk_traits(&mut self) {
        for t in self.traits.keys() {
            let info = &self.traits[t];
            if info.house_perk_tier == 0 {
                continue;
            }
            let name = &info.base.type_;
            if !(1..=3).contains(&info.house_perk_tier) {
                self.warnings.push(format!("{name}: house_perk_tier {} is not 1 to 3", info.house_perk_tier));
                continue;
            }
            if info.selectable || info.house_perk_family.is_empty() {
                self.warnings.push(format!("{name}: a perk trait is not selectable and has a house_perk_family"));
            }
        }
        let mut held: Vec<(&str, TraitType)> = Vec::new();
        for l in self.leader_heads.iter() {
            held.extend(l.has_trait.keys().filter(|&t| l.has_trait[t]).chain(l.permanent_trait).map(|t| (l.base.type_.as_str(), t)));
        }
        for c in self.civilizations.iter() {
            held.extend(c.civ_trait.map(|t| (c.base.type_.as_str(), t)));
        }
        let bad: Vec<String> = held
            .into_iter()
            .filter(|&(_, t)| self.traits[t].is_perk())
            .map(|(who, t)| format!("{who}: the perk trait {} as its own trait", self.traits[t].base.type_))
            .collect();
        self.warnings.extend(bad);
    }

    /// Warns about a `[KW=X]` mark in the text that names no keyword (docs/DATA.md, "Keywords").
    fn check_keyword_marks(&mut self) {
        let mut bad: Vec<String> = Vec::new();
        for (key, text) in self.text.entries() {
            for name in keyword_marks(text) {
                if self.reg.lookup::<KeywordType>(name).is_none() {
                    bad.push(format!("text {key}: [KW={name}] names no keyword"));
                }
            }
        }
        bad.sort();
        self.warnings.extend(bad);
    }

    /// The buildings' derived fields: guard units passed on by class, and the lists of buildings
    /// with each of this game's own effects.
    fn derive_buildings(&mut self) {
        // Shared training may query the same class across every city in an empire.
        for b in self.buildings.keys() {
            if let Some(class) = self.buildings[b].building_class_type {
                self.building_classes[class].buildings.push(b);
            }
        }
        // A building class whose default building sets a guard_unit (Palaces) passes it to every
        // building of that class without one of its own.
        for b in self.buildings.keys() {
            if self.buildings[b].guard_unit.is_none() {
                if let Some(def) = self.buildings[b].building_class_type.and_then(|c| self.building_classes[c].default_building_index) {
                    self.buildings[b].guard_unit = self.buildings[def].guard_unit;
                }
            }
        }
        let list = |f: &dyn Fn(&BuildingInfo) -> bool| self.buildings.keys().filter(|&b| f(&self.buildings[b])).collect::<Vec<_>>();
        self.unlocking_buildings = list(&|b| {
            b.unlocked_unit_experience != 0 || b.unlocked_unit_production_modifier != 0 || b.unlocked_unit_promotion.is_some()
        });
        self.population_commerce_buildings = list(&|b| b.population_commerce.iter().any(|&v| v != 0));
        self.guard_muster_buildings = list(&|b| b.guard_muster_change != 0);
        self.guard_unit_buildings = list(&|b| b.guard_unit.is_some());
        self.races = self.promotions.keys().filter(|&p| self.promotions[p].race).collect();
        // City guards (docs/SIEGES.md): one default guard type (rank 1); a building's guard_unit
        // must be a guard type.
        let defaults: Vec<UnitType> = self.units.keys().filter(|&u| self.units[u].city_guard == 1).collect();
        if defaults.len() != 1 {
            self.warnings.push(format!("city guards: {} unit types of city_guard rank 1 (expected exactly one)", defaults.len()));
        }
        self.default_guard_unit = defaults.first().copied();
        for &b in &self.guard_unit_buildings {
            if let Some(u) = self.buildings[b].guard_unit.filter(|&u| self.units[u].city_guard <= 0) {
                self.warnings.push(format!("{}: guard_unit {} is no guard type (city_guard 0)", self.buildings[b].base.type_, self.units[u].base.type_));
            }
        }
        self.bonus_yield_buildings = list(&|b| b.bonus_yield_change.iter().any(|y| y.iter().any(|&v| v != 0)));
        self.train_unit_buildings = list(&|b| !b.train_units.is_empty());
        self.rebirth_buildings = list(&|b| b.rebirth_range > 0 && b.rebirth_promotion.is_some());
        self.claim_improvements = self.improvements.keys().filter(|&i| self.improvements[i].claim_range > 0).collect();
        // A card's build (docs/CARDS.md): the units that can do its `same_builders_as` build.
        for build in self.builds.keys() {
            if let Some(like) = self.builds[build].same_builders_as {
                for info in self.units.iter_mut() {
                    if info.builds[like] {
                        info.builds[build] = true;
                    }
                }
            }
        }
    }

    /// The `train_units` entry of building `b` for unit `u` (the cards', docs/CARDS.md).
    pub fn train_unit_entry(&self, b: BuildingType, u: UnitType) -> Option<&TrainUnit> {
        self.buildings[b].train_units.iter().find(|t| t.unit == u)
    }

    /// The building `u` needs (`prereq_building`, `prereq_building_class`) is `b` (`b` unlocks
    /// `u`).
    pub fn building_unlocks_unit(&self, b: BuildingType, u: UnitType) -> bool {
        let info = &self.units[u];
        info.prereq_building == Some(b)
            || (info.prereq_building_class.is_some() && info.prereq_building_class == self.buildings[b].building_class_type)
    }

    /// Engagement combat's checks the resolver relies on: every type that fights land battles has
    /// a stat sheet (docs/UNIT_STATS.md), rows and a rank preference (docs/ENGAGEMENTS.md).
    fn derive_engagements(&mut self) {
        let mut warnings = Vec::new();
        // A Wonder's outcomes are cast through it only (docs/ENGAGEMENTS.md, "Battle spells").
        let outcomes: Vec<SpellType> = self.spells.iter().flat_map(|s| s.battle_wonder.iter().map(|&(o, _)| o)).collect();
        for o in outcomes {
            self.spells[o].wonder_outcome = true;
            let info = &self.spells[o];
            if !info.battle_wonder.is_empty() || !info.battle_only {
                warnings.push(format!("{}: a battle_wonder outcome must be battle_only and no wonder itself", info.base.type_));
            }
        }
        // The battle summons (docs/ENGAGEMENTS.md, "Summons").
        let summons: Vec<SpellType> = self.spells.keys().filter(|&s| self.spell_summons_in_battle(s)).collect();
        for s in summons {
            self.spells[s].battle_summon = true;
        }
        for (u, info) in self.units.iter_enumerated() {
            if !self.type_engages_on_land(u) {
                continue;
            }
            if info.stats.is_none() {
                warnings.push(format!("{}: a land unit without stats", info.base.type_));
            }
            if info.stats.is_some_and(|s| s[StatType::Attack.idx()] > 0 || s[StatType::Defense.idx()] > 0) && info.battle_stats[0] == 0 {
                warnings.push(format!("{}: a unit that fights without battle_stats", info.base.type_));
            }
            if info.engage_rows.is_none() {
                warnings.push(format!("{}: a land unit without engage_rows", info.base.type_));
            }
            if info.engage_row_order.is_none() {
                warnings.push(format!("{}: a land unit without engage_row_order", info.base.type_));
            }
        }
        self.warnings.extend(warnings);
    }

    /// Whether spell `s` is a battle summon (`SpellInfo::battle_summon`): it creates a temporary
    /// unit (`create_unit_type` without `permanent_unit_create`) of a land type with a stat sheet
    /// that fights ([`UnitInfo::fights`]) and is not a missile (`bSuicide`).
    fn spell_summons_in_battle(&self, s: SpellType) -> bool {
        let info = &self.spells[s];
        let Some(t) = info.create_unit_type else { return false };
        let ty = &self.units[t];
        !info.permanent_unit_create && self.type_engages_on_land(t) && ty.stats.is_some() && !ty.suicide && ty.fights()
    }

    /// A battle summon's might, to choose a caster's strongest summon: its type's attack and
    /// defence (the stat sheet's) plus its typed attack points, then its HP.
    pub fn battle_summon_strength(&self, s: SpellType) -> (i32, i32) {
        let Some(t) = self.spells[s].create_unit_type else { return (0, 0) };
        let typed: i32 = self.units[t].damage_type_attack.iter().sum();
        (self.unit_stat(t, StatType::Attack) + self.unit_stat(t, StatType::Defense) + typed, self.unit_stat(t, StatType::Hp))
    }

    /// The battle summons a unit of type `unit_type` holding the promotions `has_promotion` accepts
    /// knows (docs/ENGAGEMENTS.md, "Summons"): the battle summon spells whose promotion, unit,
    /// unit class, unit combat and religion prerequisites it meets (as its battle spells,
    /// [`Self::engage_battle_spells`]) and whose civilization prerequisite is `civ`'s, the
    /// strongest first ([`Self::battle_summon_strength`], then the lower id).
    pub fn battle_summons(&self, unit_type: UnitType, has_promotion: impl Fn(PromotionType) -> bool, religion: Option<ReligionType>, civ: Option<CivilizationType>) -> Vec<SpellType> {
        let info = &self.units[unit_type];
        let mut out: Vec<SpellType> = self
            .battle_summon_spells
            .iter()
            .copied()
            .filter(|&s| {
                let spell = &self.spells[s];
                spell.battle_summon
                    && spell.promotion_prereq1.map_or(true, &has_promotion)
                    && spell.promotion_prereq2.map_or(true, &has_promotion)
                    && spell.unit_prereq.map_or(true, |t| t == unit_type)
                    && spell.unit_class_prereq.map_or(true, |c| info.unit_class_type == Some(c))
                    && spell.unit_combat_prereq.map_or(true, |c| info.unit_combat_type == Some(c))
                    && spell.religion_prereq.map_or(true, |r| religion == Some(r))
                    && spell.civilization_prereq.map_or(true, |c| civ == Some(c))
            })
            .collect();
        out.sort_by_key(|&s| (std::cmp::Reverse(self.battle_summon_strength(s)), s));
        out
    }

    /// Whether units of a type can take part in a land engagement once they have strength: a land
    /// domain (`DOMAIN_LAND`, or `DOMAIN_IMMOBILE`: Guardian Vines). Ships never defend a land plot
    /// and air units never engage. The type's own strength is not asked: whether a unit fights is
    /// decided per unit (C++ `CvUnit::canFight`, on `baseCombatStr` / `baseCombatStrDefense`,
    /// which promotions raise: equipment, Great Commander, Heroic Strength).
    pub fn type_engages_on_land(&self, u: UnitType) -> bool {
        matches!(self.units[u].domain_type, Some(DomainType::DOMAIN_LAND) | Some(DomainType::DOMAIN_IMMOBILE))
    }

    /// The damage spell a unit casts in a battle (docs/ENGAGEMENTS.md, "Battle spells"): the
    /// `attack` of [`Self::engage_battle_spells`]; its prerequisites on the caster are
    /// `PromotionPrereq1` and `PromotionPrereq2` among its promotions, `UnitPrereq`,
    /// `UnitClassPrereq` and `UnitCombatPrereq` its type's, `ReligionPrereq` its `religion`.
    /// `None`: it knows none (a caster casts the magic bolt).
    pub fn engage_damage_spell(&self, unit_type: UnitType, has_promotion: impl Fn(PromotionType) -> bool, religion: Option<ReligionType>) -> Option<SpellType> {
        self.engage_battle_spells(unit_type, has_promotion, religion).attack
    }

    /// A damage spell's output in a battle, to choose a caster's strongest: its power times `100 +`
    /// what its pattern adds when every extra target is there (a splash and a VOLLEY, PIERCE or
    /// CLEAVE two, a SWEEP three, a TRAMPLE one, each at its percentage).
    pub fn battle_spell_output(&self, x: &SpellInfo) -> i64 {
        let d = &self.defines;
        let extra = match x.battle_pattern {
            None => 2 * d.engagement_splash_percent,
            Some(AttackPattern::Single) => 0,
            Some(AttackPattern::Volley) => 2 * d.engagement_volley_percent,
            Some(AttackPattern::Pierce) => 2 * d.engagement_pierce_percent,
            Some(AttackPattern::Sweep) => 3 * d.engagement_sweep_percent,
            Some(AttackPattern::Cleave) => 2 * d.engagement_cleave_percent,
            Some(AttackPattern::Trample) => d.engagement_trample_percent,
        };
        x.battle_power_or_default() as i64 * (100 + extra.max(0)) as i64
    }

    /// A caster's battle spells (docs/ENGAGEMENTS.md, "Battle spells"), of the spells whose
    /// promotion, unit, unit class, unit combat and religion prerequisites it meets (not a Wonder's
    /// outcomes): its damage spell (`iDamage > 0`, `battle_only`, a `battle_power` or a
    /// `battle_wonder`, and no heal or charm), a Wonder first, then the strongest by
    /// [`Self::battle_spell_output`], then `iDamage`, then the lower id; its heal (`battle_heal`),
    /// the strongest; its charms and hexes (`battle_charm`), all but those of a lower
    /// [`Self::spell_tier`] than its damage spell, the highest tier first, then by id.
    pub fn engage_battle_spells(&self, unit_type: UnitType, has_promotion: impl Fn(PromotionType) -> bool, religion: Option<ReligionType>) -> BattleSpells<SpellType> {
        let mut out = BattleSpells::default();
        // Its battle magic (docs/CARDS.md): the spells its promotions teach (`battle_spell`),
        // whatever their own prerequisites, and whether it casts damage spells only.
        let magic = self.unit_battle_magic(unit_type, &has_promotion);
        for s in self.known_battle_spells(unit_type, &has_promotion, religion) {
            let spell = &self.spells[s];
            if spell.battle_illusions.is_some() {
                let count = |x: SpellType| self.spells[x].battle_illusions.map_or(0, |i| i.count);
                if out.illusions.map_or(true, |b| count(s) > count(b)) {
                    out.illusions = Some(s);
                }
            } else if spell.battle_charm.is_some() {
                out.charms.push(s);
            } else if spell.battle_heal > 0 {
                if out.heal.map_or(true, |b| spell.battle_heal > self.spells[b].battle_heal) {
                    out.heal = Some(s);
                }
            } else if spell.damage > 0 || spell.battle_only || spell.battle_power > 0 || !spell.battle_wonder.is_empty() {
                let key = |x: &SpellInfo| (!x.battle_wonder.is_empty(), self.battle_spell_output(x), x.damage);
                if out.attack.map_or(true, |b| key(spell) > key(&self.spells[b])) {
                    out.attack = Some(s);
                }
            }
        }
        // No charm of a lower sphere tier than its damage spell (an archmage with Firestorm does not
        // spend an action on Hold the Line); the strongest sphere's charms first, then the lower id.
        let floor = out.attack.map_or(0, |a| self.spell_tier(a));
        out.charms.retain(|&s| self.spell_tier(s) >= floor);
        out.charms.sort_by_key(|&s| (std::cmp::Reverse(self.spell_tier(s)), s));
        if magic.damage_only {
            out.charms.clear();
            out.heal = None;
        }
        out
    }

    /// The battle spells a unit of type `unit_type` holding the promotions `has_promotion` accepts,
    /// of religion `religion`, knows, in id order: those whose promotion, unit, unit class, unit
    /// combat and religion prerequisites it meets, and the one its promotions teach
    /// (`battle_spell`, docs/CARDS.md), whatever its own; never a Wonder's outcome (only of the
    /// kinds [`Self::engage_battle_spells`] sorts: `battle_spells`).
    fn known_battle_spells<'a>(&'a self, unit_type: UnitType, has_promotion: &'a impl Fn(PromotionType) -> bool, religion: Option<ReligionType>) -> impl Iterator<Item = SpellType> + 'a {
        let info = &self.units[unit_type];
        let taught = self.unit_battle_magic(unit_type, has_promotion).spell;
        self.battle_spells.iter().copied().filter(move |&s| {
            let spell = &self.spells[s];
            let meets = spell.promotion_prereq1.map_or(true, has_promotion)
                && spell.promotion_prereq2.map_or(true, has_promotion)
                && spell.unit_prereq.map_or(true, |t| t == unit_type)
                && spell.unit_class_prereq.map_or(true, |c| info.unit_class_type == Some(c))
                && spell.unit_combat_prereq.map_or(true, |c| info.unit_combat_type == Some(c))
                && spell.religion_prereq.map_or(true, |r| religion == Some(r));
            (meets && !spell.taught_only || taught == Some(s)) && !spell.wonder_outcome
        })
    }

    /// The innate spell of a unit of type `unit_type` holding the promotions `has_promotion`
    /// accepts, of religion `religion`, when it casts nothing with its actions (docs/ENGAGEMENTS.md,
    /// "Battle spells": the caller checks that it has no SPELL action and no strike spell): of the
    /// damage spells, heals, charms and hexes it knows ([`Self::known_battle_spells`]; not
    /// illusions), the highest [`Self::spell_tier`]; within a tier a charm or hex, then a damage
    /// spell (a Wonder among them), then a heal; then the lower id. A unit that casts damage spells
    /// only (an Evoker's `damage_only`) has no charm, hex or heal. `None`: it knows none.
    pub fn engage_innate_spell(&self, unit_type: UnitType, has_promotion: impl Fn(PromotionType) -> bool, religion: Option<ReligionType>) -> Option<SpellType> {
        let damage_only = self.unit_battle_magic(unit_type, &has_promotion).damage_only;
        self.known_battle_spells(unit_type, &has_promotion, religion)
            .filter_map(|s| {
                let x = &self.spells[s];
                let rank = if x.battle_illusions.is_some() {
                    return None;
                } else if x.battle_charm.is_some() {
                    0
                } else if x.battle_heal > 0 {
                    2
                } else {
                    1
                };
                (rank == 1 || !damage_only).then_some((std::cmp::Reverse(self.spell_tier(s)), rank, s))
            })
            .min()
            .map(|(_, _, s)| s)
    }

    /// Whether promotion `p` has a value of [`Self::battle_promotions`]. Keep in step with the
    /// ten per-fighter and per-pair battle reads of promotions: a new battle field is added here.
    fn is_battle_promotion(p: &PromotionInfo) -> bool {
        p.damage_vs.iter().any(|&v| v != 0)
            || p.resist_vs.iter().any(|&v| v != 0)
            || p.armor_piercing
            || p.pursuit
            || p.bodyguard
            || p.attack_damage_type.is_some()
            || p.first_melee_pattern.is_some()
            || p.heal_behind != 0
            || p.damage_vs_guards != 0
            || p.naval_damage_vs.iter().any(|&v| v != 0)
    }

    /// Whether [`GameData::engage_battle_spells`] can pick `spell` for some caster: not a Wonder's
    /// outcome (cast through the Wonder only), and of one of the kinds it sorts into
    /// [`BattleSpells`] (an illusion, a charm, a heal, an attack). The list `battle_spells`. Keep
    /// in step with the if-chain of `engage_battle_spells`: a new battle kind is added here.
    fn is_battle_spell(spell: &SpellInfo) -> bool {
        !spell.wonder_outcome
            && (spell.battle_illusions.is_some()
                || spell.battle_charm.is_some()
                || spell.battle_heal > 0
                || spell.damage > 0
                || spell.battle_only
                || spell.battle_power > 0
                || !spell.battle_wonder.is_empty())
    }

    /// The battle magic of a unit of type `unit_type` holding the promotions `has_promotion`
    /// accepts (docs/CARDS.md, "New data keys"): its type's and its promotions', summed
    /// ([`BattleMagic::plus`]).
    pub fn unit_battle_magic(&self, unit_type: UnitType, has_promotion: impl Fn(PromotionType) -> bool) -> BattleMagic {
        let mut m = self.units[unit_type].magic;
        for &p in &self.magic_promotions {
            if has_promotion(p) {
                m = m.plus(&self.promotions[p].magic);
            }
        }
        m
    }

    /// The battle kit of a unit of type `unit_type` holding the promotions `has_promotion` accepts
    /// (docs/CARDS.md, "New data keys"): its type's and its promotions', summed
    /// ([`BattleKit::plus`]).
    pub fn unit_battle_kit(&self, unit_type: UnitType, has_promotion: impl Fn(PromotionType) -> bool) -> BattleKit {
        let mut k = self.units[unit_type].kit;
        for &p in &self.kit_promotions {
            if has_promotion(p) {
                k = k.plus(&self.promotions[p].kit);
            }
        }
        k
    }

    /// A spell's tier: the deepest of its promotion prerequisites in their lines (Fire III is 3:
    /// Fire II, then Fire I, below it), 0 without one.
    pub fn spell_tier(&self, s: SpellType) -> i32 {
        let info = &self.spells[s];
        [info.promotion_prereq1, info.promotion_prereq2].into_iter().flatten().map(|p| self.promotion_line_tier(p)).max().unwrap_or(0)
    }

    /// A promotion's place in its line: 1, plus 1 for each promotion below it (`prereq_promotion`).
    /// Channeling is below no line: some spheres' first ranks name Channeling I there, the others in
    /// `prereq_and`, and every sphere's rank I is 1.
    pub fn promotion_line_tier(&self, p: PromotionType) -> i32 {
        let mut tier = 1;
        let mut at = p;
        while let Some(below) = self.promotions[at].prereq_promotion.filter(|&q| !self.type_name(q).starts_with("PROMOTION_CHANNELING")) {
            if tier >= 10 {
                break;
            }
            tier += 1;
            at = below;
        }
        tier
    }

    // A unit type's values in a formation battle: its stat sheet, its rows and its rank preference
    // (`stats`, `engage_rows`, `engage_row_order` in units.jsonc); nothing (0, no action) for a
    // type without them. The rules ask through `Game::unit_engage_*`.

    /// A unit type's stat `s` (its sheet's; 0 for a type without one).
    pub fn unit_stat(&self, t: UnitType, s: StatType) -> i32 {
        self.units[t].stats.map_or(0, |sheet| sheet[s.idx()])
    }

    /// What a unit type does from each row, front first, before the extra actions: its
    /// `engage_rows` (no action from any row for a type without them).
    pub fn engage_rows(&self, t: UnitType) -> [RowActions; ROWS] {
        self.units[t].engage_rows.unwrap_or_default()
    }

    /// A unit type's attack pattern from each row (`engage_rows`' `pattern`; docs/UNIT_ROLES.md).
    pub fn engage_patterns(&self, t: UnitType) -> [AttackPattern; ROWS] {
        self.units[t].engage_patterns
    }

    /// A unit type's rank preference: the rows in the order the auto formation tries them
    /// (`engage_row_order`; front, middle, rear for a type without one).
    pub fn engage_row_order(&self, t: UnitType) -> [usize; ROWS] {
        self.units[t].engage_row_order.unwrap_or([0, 1, 2])
    }

    /// A unit type's kind: what it does from the row it prefers ([`rows_kind`]), which the auto
    /// formation sorts by.
    pub fn engage_kind(&self, t: UnitType) -> ActionKind {
        rows_kind(&self.engage_rows(t), &self.engage_row_order(t))
    }

    /// A unit type's best row: the one of its rows ([`Self::engage_rows`]) with the most actions
    /// (the first such), where a tier 4 unit or a hero gets its extra actions.
    pub fn engage_best_row(&self, t: UnitType) -> usize {
        rows_best_row(&self.engage_rows(t))
    }

    /// The extra actions in its best row of a unit of type `t`: `ENGAGEMENT_EXTRA_ACTIONS` for a
    /// type of tier `ENGAGEMENT_EXTRA_ACTION_TIER` or above and for a hero (`hero`: the unit has
    /// the Hero promotion), else 0.
    pub fn engage_extra_actions(&self, t: UnitType, hero: bool) -> i32 {
        if hero || self.units[t].tier >= self.defines.engagement_extra_action_tier {
            self.defines.engagement_extra_actions
        } else {
            0
        }
    }

    /// What a unit of type `t` does from each row in a battle: its rows ([`Self::engage_rows`])
    /// with its extra actions ([`Self::engage_extra_actions`]) in its best row.
    pub fn engage_actions(&self, t: UnitType, hero: bool) -> [RowActions; ROWS] {
        rows_with_extra_actions(self.engage_rows(t), self.engage_extra_actions(t, hero))
    }

    /// A flanker: one of a unit type's rows ([`Self::engage_rows`]) charges, so anti-flank units
    /// in its reach are taken first.
    pub fn engage_flanks(&self, t: UnitType) -> bool {
        rows_charge(&self.engage_rows(t))
    }

    /// Verifies that data-defined tables whose order is hard-coded in C++ enums match.
    fn check_enum_orders(&mut self) {
        fn check(w: &mut Vec<String>, reg: &Registry, class: &str, names: &[&str]) {
            let got = reg.names_of(class);
            for (i, n) in names.iter().enumerate() {
                if got.get(i).map(|s| s.as_str()) != Some(*n) {
                    w.push(format!("{class}[{i}] is {:?} but C++ enum expects {n}", got.get(i)));
                }
            }
        }
        let w = &mut self.warnings;
        check(w, &self.reg, "DomainInfo", DomainType::NAMES);
        check(w, &self.reg, "UnitAIInfo", UnitAIType::NAMES);
        check(w, &self.reg, "YieldInfo", YieldType::NAMES);
        check(w, &self.reg, "CommerceInfo", CommerceType::NAMES);
        check(w, &self.reg, "MissionInfo", MissionType::NAMES);
        check(w, &self.reg, "CommandInfo", CommandType::NAMES);
        check(w, &self.reg, "AutomateInfo", AutomateType::NAMES);
        check(w, &self.reg, "GameOptionInfo", GameOptionType::NAMES);
        check(w, &self.reg, "MemoryInfo", MemoryType::NAMES);
        check(w, &self.reg, "AttitudeInfo", AttitudeType::NAMES);
        check(w, &self.reg, "DenialInfo", DenialType::NAMES);
        check(w, &self.reg, "DirectionTypes", DirectionType::NAMES);
        check(w, &self.reg, "AlignmentInfo", AlignmentType::NAMES);
        check(w, &self.reg, "DamageInfo", DamageType::NAMES);
        check(w, &self.reg, "CalendarInfo", CalendarType::NAMES);
        check(w, &self.reg, "WorldInfo", WorldSizeType::NAMES);
        check(w, &self.reg, "ContactTypes", ContactType::NAMES);
        check(w, &self.reg, "DiplomacyPowerTypes", DiplomacyPowerType::NAMES);
        check(w, &self.reg, "CitySizeTypes", CitySizeType::NAMES);
    }

    /// Typed lookup of a type name (C++ `GC.getInfoTypeForString` + cast).
    pub fn ty<T: InfoId>(&self, name: &str) -> Option<T> {
        self.reg.lookup::<T>(name)
    }

    /// Like [`Self::ty`] but panics if the name is unknown: for names hard-coded in ported rules.
    pub fn t<T: InfoId>(&self, name: &str) -> T {
        self.reg.lookup::<T>(name).unwrap_or_else(|| panic!("unknown {} type {name}", T::CLASS))
    }

    /// Civilization `civ`'s nation as a sentence names it, with the article it takes: `Hell`,
    /// `the Kuriotate`. (A label uses the bare name, `short_description_key`.)
    pub fn civ_nation(&self, civ: CivilizationType) -> String {
        format!("{}{}", self.civ_article(civ), self.text.name(&self.civilizations[civ].short_description_key))
    }

    /// The article civilization `civ`'s nation takes in a sentence: `the ` or nothing.
    pub fn civ_article(&self, civ: CivilizationType) -> &'static str {
        if self.civilizations[civ].article { "the " } else { "" }
    }

    /// Civilization `civ`'s people, plural, without an article: `Infernals`, `Kuriotes`.
    pub fn civ_people(&self, civ: CivilizationType) -> &str {
        self.text.name(&self.civilizations[civ].people_key)
    }

    /// Is `unit` one of civilization `civ`'s fighters (`fighter_promotion`,
    /// `fighter_cost_percent`): a land unit with an attack or a defence. A world unit (a hero)
    /// only when it is the civilization's own: its hero, or one it starts with (Lucian).
    pub fn civ_fighter(&self, civ: CivilizationType, unit: UnitType) -> bool {
        let info = &self.units[unit];
        if info.domain_type != Some(DomainType::DOMAIN_LAND) && info.city_guard == 0 {
            return false;
        }
        if info.attack_rating() <= 0 && info.defense_rating() <= 0 {
            return false;
        }
        let c = &self.civilizations[civ];
        match info.unit_class_type {
            Some(k) if self.unit_classes[k].max_global_instances != -1 => c.hero == Some(unit) || c.civilization_free_units_class[k] > 0,
            _ => true,
        }
    }

    /// What `civ`'s fighter promotion makes `unit` worth in power, in percent (100: nothing): its
    /// HP and attack percentages multiplied, as the AI's power is attack x health.
    pub fn civ_fighter_power_percent(&self, civ: CivilizationType, unit: UnitType) -> i32 {
        match self.civilizations[civ].fighter_promotion {
            Some(pr) if self.civ_fighter(civ, unit) => self.promotion_power_percent(pr),
            _ => 100,
        }
    }

    /// [`Self::civ_fighter_power_percent`] of the promotion `pr`.
    pub fn promotion_power_percent(&self, pr: PromotionType) -> i32 {
        let pct = |s: StatType| 100 + self.promotions[pr].stat_changes[s.idx()].percent;
        pct(StatType::Hp) * pct(StatType::Attack) / 100
    }

    /// What the race a unit type starts with takes off its power, in percent (100: nothing): the
    /// goblins' weakness. (A stronger race is left out, as its civilization's units all have it.)
    pub fn unit_race_power_percent(&self, unit: &UnitInfo) -> i32 {
        self.races.iter().filter(|&&pr| unit.free_promotions[pr]).map(|&pr| self.promotion_power_percent(pr)).min().unwrap_or(100).min(100)
    }

    /// C++ `GC.getCivilizationInfo(civ).getCivilizationUnits(class)`: the civ's unit for a
    /// unit class (`None` = this civ cannot have it).
    pub fn civ_unit(&self, civ: CivilizationType, class: UnitClassType) -> Option<UnitType> {
        self.civilizations[civ].civilization_units(class, self.unit_classes[class].default_unit_index)
    }

    /// C++ `GC.getCivilizationInfo(civ).getCivilizationBuildings(class)`.
    pub fn civ_building(&self, civ: CivilizationType, class: BuildingClassType) -> Option<BuildingType> {
        self.civilizations[civ].civilization_buildings(class, &self.building_classes)
    }

    /// Type string of an index (C++ `getType()`).
    pub fn type_name<T: InfoId>(&self, t: T) -> &str {
        self.reg.type_name(t)
    }
}

/// Default data directory: `<repo>/data`.
pub fn default_data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("FFH_DATA_DIR") {
        return PathBuf::from(d);
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("data")
}

static GLOBAL: OnceLock<GameData> = OnceLock::new();

/// Installs pre-loaded game data for [`global`] (used by `ffh-web` on `wasm32-unknown-unknown`,
/// where `std::fs` is unavailable). Returns the installed reference, or the existing one if
/// already initialized.
pub fn init_global(data: GameData) -> &'static GameData {
    let _ = GLOBAL.set(data);
    GLOBAL.get().expect("GLOBAL initialized")
}

/// Loads the default data once per process and returns a `'static` reference.
pub fn global() -> &'static GameData {
    GLOBAL.get_or_init(|| GameData::load(&default_data_dir()).expect("failed to load game data"))
}
