//! Save bundles (design §2.6): `<name>.ffhsave` holds plain `Game::save()` bytes (loadable by any
//! tool); `<name>.ffhsess` is a small JSON sidecar with the session's own state: the human, the
//! journal, the latest messages and report, the AutoMoves rule's state. The rules' state, a
//! human's deferred event popups included (`Player::event_popups`), is all in `Game`.
//! Autosaves are a ring of the last N turn boundaries in `<dir>/auto/`.

#[cfg(test)]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ffh_core::ids::PlayerId;
use ffh_core::log::LogEntry;

use crate::json::{FieldError, Json};

/// Sidecar format version.
pub const SIDECAR_VERSION: i64 = 1;

/// The session part of a save.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sidecar {
    /// The human player; in an observed game, the player the view follows.
    pub human: PlayerId,
    /// An observed game (an AI-only game watched by an observer; absent: false).
    pub observe: bool,
    /// Observed: the turns still to play when it was saved (a multi-turn autoplay; absent: 0).
    pub to_play: i32,
    /// The game's settings (`NewGame`, type names; absent: unknown), quoted by flags.
    pub setup: Option<Json>,
    /// The journal of the session that saved (for bug reports).
    pub journal: Option<String>,
    /// Lines that journal had when saving.
    pub journal_line: usize,
    /// The human's latest messages.
    pub messages_tail: Vec<LogEntry>,
    /// The latest leader moments (absent: none). Presentation only.
    pub moments_tail: Vec<Json>,
    /// The session's AutoMoves rule already fired at this control point (absent: false).
    pub auto_moves_tried: bool,
    /// A testing aid was used in this game (`UiState::assisted`; absent: false).
    pub assisted: bool,
    /// The turn report's snapshot, taken at the human's end of turn and not yet diffed (a save
    /// at a turn boundary; absent: none). Presentation only.
    pub report_snapshot: Option<Json>,
    /// The last turn report (absent: none). Presentation only.
    pub report: Option<Json>,
}

pub fn log_entry_json(e: &LogEntry) -> Json {
    let j = crate::jobj! { "t" => e.turn, "player" => e.player, "text" => e.text.as_str() };
    let j = match e.at {
        Some((x, y)) => j.with("at", crate::jarr![x, y]),
        None => j,
    };
    crate::report::entry_fields(j, e)
}

/// Reads [`log_entry_json`]: the message with its plot, mark and tag.
pub fn log_entry_from(j: &Json) -> Result<LogEntry, FieldError> {
    let at = match j.opt_value("at")? {
        Some(a) => match (a.at(0).and_then(Json::as_i64), a.at(1).and_then(Json::as_i64)) {
            (Some(x), Some(y)) => Some((x as i32, y as i32)),
            _ => None,
        },
        None => None,
    };
    let mut e = LogEntry { at, ..LogEntry::new(j.req("t")?, j.opt("player")?, j.req("text")?) };
    crate::report::entry_fields_from(j, &mut e);
    Ok(e)
}

impl Sidecar {
    pub fn to_json(&self) -> Json {
        crate::jobj! {
            "v" => SIDECAR_VERSION,
            "human" => self.human,
            "observe" => self.observe,
            "to_play" => self.to_play,
            "setup" => self.setup.clone(),
            "journal" => self.journal.as_deref(),
            "journal_line" => self.journal_line,
            "messages_tail" => Json::Arr(self.messages_tail.iter().map(log_entry_json).collect()),
            "moments_tail" => Json::Arr(self.moments_tail.clone()),
            "auto_moves_tried" => self.auto_moves_tried,
            "assisted" => self.assisted,
            "report_snapshot" => self.report_snapshot.clone(),
            "report" => self.report.clone(),
        }
    }

    pub fn from_json(j: &Json) -> Result<Sidecar, String> {
        let e = |e: FieldError| e.to_string();
        match j.req::<i64>("v").map_err(e)? {
            SIDECAR_VERSION => {}
            v => return Err(format!("sidecar version {v} is not supported (expected {SIDECAR_VERSION})")),
        }
        // `pending_events` (the event popups, before they were saved in `Game`) is ignored: the
        // save of such a sidecar has an older format, which `Game::load` refuses.
        let messages_tail = j.req_arr("messages_tail").map_err(e)?.iter().map(log_entry_from).collect::<Result<_, _>>().map_err(e)?;
        Ok(Sidecar {
            human: j.req("human").map_err(e)?,
            observe: j.get_or("observe", false).map_err(e)?,
            to_play: j.get_or("to_play", 0i32).map_err(e)?,
            setup: j.opt_value("setup").map_err(e)?.filter(|v| !v.is_null()).cloned(),
            journal: j.opt("journal").map_err(e)?,
            journal_line: j.req("journal_line").map_err(e)?,
            messages_tail,
            moments_tail: j.opt_value("moments_tail").map_err(e)?.and_then(Json::as_arr).map(<[Json]>::to_vec).unwrap_or_default(),
            auto_moves_tried: j.get_or("auto_moves_tried", false).map_err(e)?,
            assisted: j.get_or("assisted", false).map_err(e)?,
            report_snapshot: j.opt_value("report_snapshot").map_err(e)?.filter(|v| !v.is_null()).cloned(),
            report: j.opt_value("report").map_err(e)?.filter(|v| !v.is_null()).cloned(),
        })
    }
}

/// Where a save bundle was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavePaths {
    pub save: PathBuf,
    pub sidecar: PathBuf,
}

/// A save name as given by a client: 1-64 characters of `[A-Za-z0-9_.-]`, not starting with a
/// dot (no path separators, so no way out of the saves directory).
pub fn sanitize_name(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if ok {
        Ok(name)
    } else {
        Err(format!("invalid save name {name:?}: use 1-64 of A-Z a-z 0-9 _ . - (not starting with '.')"))
    }
}

/// Writes `path` atomically (temporary file + rename).
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("")));
    crate::platform::fs::write(&tmp, bytes)?;
    crate::platform::fs::rename(&tmp, path)
}

/// Writes `<dir>/<name>.ffhsave` and `<dir>/<name>.ffhsess`.
pub fn write_bundle(dir: &Path, name: &str, save: &[u8], sidecar: &Sidecar) -> io::Result<SavePaths> {
    let name = sanitize_name(name).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    crate::platform::fs::create_dir_all(dir)?;
    let paths = SavePaths { save: dir.join(format!("{name}.ffhsave")), sidecar: dir.join(format!("{name}.ffhsess")) };
    write_atomic(&paths.save, save)?;
    write_atomic(&paths.sidecar, sidecar.to_json().to_pretty().as_bytes())?;
    Ok(paths)
}

/// Reads a save and its sidecar (if there is one next to it).
pub fn read_bundle(save: &Path) -> Result<(Vec<u8>, Option<Sidecar>), String> {
    let bytes = crate::platform::fs::read(save).map_err(|e| format!("{}: {e}", save.display()))?;
    let sidecar_path = save.with_extension("ffhsess");
    let sidecar = match crate::platform::fs::read(&sidecar_path) {
        Ok(b) => {
            let j = Json::parse_bytes(&b).map_err(|e| format!("{}: {e}", sidecar_path.display()))?;
            Some(Sidecar::from_json(&j).map_err(|e| format!("{}: {e}", sidecar_path.display()))?)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", sidecar_path.display())),
    };
    Ok((bytes, sidecar))
}

/// The autosave of `turn`: `<dir>/auto/T{turn:04}`; then keeps only the newest `keep` autosaves.
pub fn autosave(dir: &Path, turn: i32, save: &[u8], sidecar: &Sidecar, keep: usize) -> io::Result<SavePaths> {
    let auto = dir.join("auto");
    let paths = write_bundle(&auto, &format!("T{turn:04}"), save, sidecar)?;
    let mut saves: Vec<PathBuf> = crate::platform::fs::read_dir_paths(&auto)?
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "ffhsave") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('T')))
        .collect();
    // T0001 < T0002 < ... < T9999 < T10000 by (length, name).
    saves.sort_by_key(|p| {
        let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        (n.len(), n)
    });
    while saves.len() > keep.max(1) {
        let old = saves.remove(0);
        let _ = crate::platform::fs::remove_file(&old.with_extension("ffhsess"));
        let _ = crate::platform::fs::remove_file(&old);
    }
    Ok(paths)
}

/// The `saves` query: the manual saves of the game's directory and its autosaves, by name
/// (`{dir, saves: [{name, path, auto, sidecar}]}`; no directory: an empty list).
pub fn list_json(dir: Option<&Path>) -> Json {
    let Some(dir) = dir else { return crate::jobj! { "dir" => Json::Null, "saves" => Json::arr() } };
    let mut saves = Vec::new();
    for (sub, prefix) in [(dir.to_path_buf(), ""), (dir.join("auto"), "auto/"), (dir.join(crate::flag::FLAGS_DIR), "flags/")] {
        let Ok(entries) = crate::platform::fs::read_dir_paths(&sub) else { continue };
        let mut found: Vec<PathBuf> = entries.into_iter().filter(|p| p.extension().is_some_and(|e| e == "ffhsave")).collect();
        found.sort();
        for p in found {
            let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // When the file was written (seconds since 1970; null when the file system does not
            // say): the load screen sorts and dates the saves by it. Presentation only.
            let modified = crate::platform::fs::modified_secs(&p);
            saves.push(crate::jobj! {
                "name" => format!("{prefix}{name}"),
                "path" => p.display().to_string(),
                "auto" => prefix == "auto/",
                "flag" => prefix == "flags/",
                "sidecar" => crate::platform::fs::exists(&p.with_extension("ffhsess")),
                "modified" => modified,
            });
        }
    }
    crate::jobj! { "dir" => dir.display().to_string(), "saves" => Json::Arr(saves) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_core::log::{LogMark, LogTag, RitualNews};

    #[test]
    fn names_are_sanitized() {
        assert!(sanitize_name("before-war_2.v1").is_ok());
        for bad in ["", ".hidden", "../x", "a/b", "a\\b", "C:x", "x y", &"a".repeat(65)] {
            assert!(sanitize_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sidecar_round_trip_and_autosave_ring() {
        let s = Sidecar {
            human: PlayerId(0),
            observe: false,
            to_play: 0,
            setup: None,
            journal: Some("saves/journal.jsonl".into()),
            journal_line: 12,
            messages_tail: vec![
                LogEntry { at: Some((4, 5)), ..LogEntry::new(3, Some(0), "hi \"there\"".into()) },
                LogEntry { at: Some((1, 2)), mark: LogMark::Loss, tag: LogTag::Battle(9), ..LogEntry::new(3, Some(0), "lost".into()) },
                LogEntry { tag: LogTag::Ritual(RitualNews::Abandoned), ..LogEntry::new(4, Some(0), "news".into()) },
                LogEntry { tag: LogTag::Doom(ffh_core::log::DoomNews::Act), ..LogEntry::new(4, Some(0), "doom".into()) },
            ],
            moments_tail: vec![crate::jobj! { "t" => 3, "player" => 1, "comment" => 2, "text" => "Hail" }],
            auto_moves_tried: true,
            assisted: true,
            report_snapshot: Some(crate::jobj! { "turn" => 3 }),
            report: None,
        };
        assert_eq!(Sidecar::from_json(&Json::parse(&s.to_json().to_string()).unwrap()).unwrap(), s);
        // Optional members of version 1 read as their defaults.
        let old = Json::parse(r#"{"v":1,"human":0,"pending_events":[[0,4]],"journal":null,"journal_line":3,"messages_tail":[]}"#).unwrap();
        let old = Sidecar::from_json(&old).unwrap();
        assert!(!old.auto_moves_tried && !old.assisted);
        assert!(old.report_snapshot.is_none() && old.report.is_none());
        assert_eq!(old.journal_line, 3, "an older sidecar's `pending_events` is ignored");
        // A message saved without a mark or tag reads as an event with none.
        let old_msg = Json::parse(r#"{"t":2,"player":0,"text":"Axeman destroyed Warrior","at":[1,1]}"#).unwrap();
        let old_msg = log_entry_from(&old_msg).unwrap();
        assert_eq!((old_msg.mark, old_msg.tag), (LogMark::Event, LogTag::None));

        let dir = std::env::temp_dir().join(format!("ffh-play-save-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for t in [1, 2, 3, 10] {
            autosave(&dir, t, b"FFH2SAVE", &s, 2).unwrap();
        }
        let mut left: Vec<String> = fs::read_dir(dir.join("auto")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["T0003.ffhsave", "T0003.ffhsess", "T0010.ffhsave", "T0010.ffhsess"]);
        let (bytes, side) = read_bundle(&dir.join("auto/T0010.ffhsave")).unwrap();
        assert_eq!(bytes, b"FFH2SAVE");
        assert_eq!(side, Some(s));
        assert!(write_bundle(&dir, "../escape", b"x", &Sidecar::default()).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
