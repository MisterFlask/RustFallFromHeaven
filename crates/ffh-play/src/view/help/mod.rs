//! Help texts: what a tech, a building, a unit, a promotion, ... does, as Civ4 markup for the
//! page (ports of C++ `CvGameTextMgr`, which the exe shows in its tooltips and pedia).
//!
//! The texts are built from the info tables, so they follow the rules as the data changes. Each
//! line is Civ4 markup (`[ICON_BULLET]`, `[COLOR_X]..[COLOR_REVERT]`, `[ICON_FOOD]`, ...) and
//! lines are joined by `[NEWLINE]`; the page renders it (`markup.js`). Text keys are looked up in
//! the vendored English (`data/text/en.tsv`: FfH2's text over the stock BtS/Civ4 text it
//! inherits, plus the few keys the port adds, tools/vendor_xml.py); a test checks that every key
//! the help code names has text there.
//!
//! * [`tech`]: what researching a tech brings the human (C++ `setTechHelp`, in the player's
//!   context: its own units and buildings, only what it cannot do yet).
//! * [`civ`]: what a civilization, a leader and a trait bring (C++ `parseCivInfos`,
//!   `parseLeaderTraits`, `parseTraits`; the new-game screen).
//! * The static help of the info tables, sent as `effects` with the data ([`effects_of`]):
//!   [`building`], [`unit`], [`promotion`], [`spell`], [`civic`], [`religion`], [`project`],
//!   [`specialist`], [`process`], [`bonus`], and [`civ`]'s traits, leaders and civilizations.

pub mod bonus;
pub mod building;
pub mod civ;
pub mod civic;
pub mod process;
pub mod project;
pub mod promotion;
pub mod religion;
pub mod specialist;
pub mod spell;
pub mod tech;
pub mod unit;

use std::borrow::Cow;

use ffh_data::*;

use crate::names;

/// A `getText` argument.
pub(crate) enum Arg<'a> {
    N(i32),
    S(&'a str),
}

/// The static help of entry `i` of table `kind` (a `names::KINDS` kind, `BuildingType`, ...): what
/// it does, as Civ4 markup; None for a kind without help or an entry with nothing to say.
pub fn effects_of(d: &GameData, kind: &str, i: usize) -> Option<String> {
    let t = match kind {
        "BuildingType" => building::effects(d, BuildingType::from_usize(i)),
        "UnitType" => unit::effects(d, UnitType::from_usize(i)),
        "PromotionType" => promotion::effects(d, PromotionType::from_usize(i)),
        "SpellType" => spell::effects(d, SpellType::from_usize(i)),
        "CivicType" => civic::effects(d, CivicType::from_usize(i)),
        "ReligionType" => religion::effects(d, ReligionType::from_usize(i)),
        "ProjectType" => project::effects(d, ProjectType::from_usize(i)),
        "SpecialistType" => specialist::effects(d, SpecialistType::from_usize(i)),
        "ProcessType" => process::effects(d, ProcessType::from_usize(i)),
        "BonusType" => bonus::effects(d, BonusType::from_usize(i)),
        // A great person's card (docs/CARDS.md); the other techs' help is the player's (`techs`).
        "TechType" => tech::card_effects(d, TechType::from_usize(i)),
        // (The page shows an entry's `effects` under its name.)
        "TraitType" => {
            let t = TraitType::from_usize(i);
            civ::without_name(civ::trait_help(d, t, None), &crate::names::display(d, t))
        }
        "CivilizationType" => {
            let c = CivilizationType::from_usize(i);
            civ::without_name(civ::civ_help(d, c), &crate::names::display(d, c))
        }
        "LeaderHeadType" => {
            let l = LeaderHeadType::from_usize(i);
            let help = civ::leader_help(d, l, d.civilizations.keys().find(|&c| d.civilizations[c].leaders[l]));
            civ::without_name(help, &crate::names::display(d, l))
        }
        _ => return None,
    };
    (!t.is_empty()).then_some(t)
}

/// What a unit's or a promotion's first strikes, withdrawal, collateral damage, Blitz and combat
/// limit mean in a formation battle under engagement combat (docs/ENGAGEMENTS.md: speed, a
/// withdrawal in place of a killing hit, a splash, one more battle a turn, a limit per target on
/// attack), as lines
/// the page appends to the entry's `effects` when engagements are on (the data's
/// `effects_engagement`); None when the entry has none of them.
pub fn engagement_notes(d: &GameData, kind: &str, i: usize) -> Option<String> {
    let lines = engagement_note_lines(d, kind, i);
    if lines.is_empty() {
        return None;
    }
    let mut out = vec![txt(d, "TXT_KEY_ENGAGE_HELP_HEAD", &[])];
    out.extend(lines.into_iter().map(|(_, l)| l));
    Some(out.join(NEWLINE))
}

/// The lines of [`engagement_notes`] without its head, each with its text key (the unit card keeps
/// the Blitz line only: its keywords say the rest). A missile's strike splashes nothing (its unit
/// help says what it does), and a ship fights no formation battle.
pub(crate) fn engagement_note_lines(d: &GameData, kind: &str, i: usize) -> Vec<(&'static str, String)> {
    const BOTH: &str = "TXT_KEY_ENGAGE_HELP_WITHDRAWAL";
    let (first_strikes, withdrawal, collateral, blitz, limit) = match kind {
        "UnitType" => {
            let u = &d.units[UnitType::from_usize(i)];
            // Ships fight duels at sea, never a formation battle (docs/NAVAL.md).
            if u.domain_type == Some(DomainType::DOMAIN_SEA) {
                return Vec::new();
            }
            // The type's own chance is for one side (`unit_withdrawal_probability` attacking,
            // `unit_get_withdrawl_prob_defensive` defending); a promotion's is for both.
            let promoted: i32 = u.free_promotions.iter_enumerated().filter(|(_, &free)| free).map(|(p, _)| d.promotions[p].withdrawal_change).sum();
            let withdrawal = match (u.withdrawal_probability + promoted > 0, u.withdrawl_prob_defensive + promoted > 0) {
                (true, true) => Some(BOTH),
                (true, false) => Some("TXT_KEY_ENGAGE_HELP_WITHDRAWAL_ATTACK"),
                (false, true) => Some("TXT_KEY_ENGAGE_HELP_WITHDRAWAL_DEFENSE"),
                (false, false) => None,
            };
            let limited = u.combat_limit < d.defines.max_hit_points && u.attack_rating() > 0 && !u.only_defensive;
            let blitz = u.free_promotions.iter_enumerated().any(|(p, &free)| free && d.promotions[p].blitz);
            (u.first_strikes + u.chance_first_strikes > 0, withdrawal, u.collateral_damage > 0 && !u.suicide, blitz, limited)
        }
        "PromotionType" => {
            let p = &d.promotions[PromotionType::from_usize(i)];
            (p.first_strikes_change + p.chance_first_strikes_change > 0, (p.withdrawal_change > 0).then_some(BOTH), p.collateral_damage_change > 0, p.blitz, p.combat_limit != 0)
        }
        _ => return Vec::new(),
    };
    // A row's attack pattern takes the place of its collateral splash (`ffh_battle::spread`).
    let patterned = kind == "UnitType" && d.engage_patterns(UnitType::from_usize(i)).iter().any(|&p| p != AttackPattern::Single);
    let splash = if patterned { "TXT_KEY_ENGAGE_HELP_COLLATERAL_PATTERN" } else { "TXT_KEY_ENGAGE_HELP_COLLATERAL" };
    let mut lines = Vec::new();
    for (has, key, args) in [
        (first_strikes, "TXT_KEY_ENGAGE_HELP_FIRST_STRIKES", vec![Arg::N(d.defines.engagement_first_strike_speed)]),
        (withdrawal.is_some(), withdrawal.unwrap_or(BOTH), Vec::new()),
        (collateral, splash, Vec::new()),
        (blitz, "TXT_KEY_ENGAGE_HELP_BLITZ", Vec::new()),
        (limit, "TXT_KEY_ENGAGE_HELP_COMBAT_LIMIT", Vec::new()),
    ] {
        if has {
            lines.push((key, txt(d, key, &args)));
        }
    }
    lines
}

/// Civ4 `getText` placeholders: `%d1` (a number), `%D1` (a number with its sign), `%s1` and
/// `%F1` (text), each with an optional grammatical suffix (`%s1_unit`, `%d1_Num`), `%%`, and the
/// plural form `[NUM1:Route:Routes]` (the first word when argument 1 is 1, else the second).
pub(crate) fn fill(t: &str, args: &[Arg]) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    loop {
        let pct = rest.find('%');
        let num = rest.find("[NUM");
        let at = match (pct, num) {
            (Some(p), Some(n)) => p.min(n),
            (Some(p), None) => p,
            (None, Some(n)) => n,
            (None, None) => break,
        };
        out.push_str(&rest[..at]);
        if Some(at) == num {
            // `[NUMn:singular:plural]`.
            let tail = &rest[at + 4..];
            let digit = tail.as_bytes().first().copied().unwrap_or(0);
            if let (true, Some(end)) = ((b'1'..=b'9').contains(&digit) && tail.as_bytes().get(1) == Some(&b':'), tail.find(']')) {
                let forms: Vec<&str> = tail[2..end].split(':').collect();
                let n = match args.get((digit - b'1') as usize) {
                    Some(Arg::N(n)) => *n,
                    _ => 0,
                };
                out.push_str(if n.abs() == 1 { forms[0] } else { forms.get(1).copied().unwrap_or(forms[0]) });
                rest = &tail[end + 1..];
            } else {
                out.push_str("[NUM");
                rest = tail;
            }
            continue;
        }
        let tail = &rest[at + 1..];
        let b = tail.as_bytes();
        if b.first() == Some(&b'%') {
            out.push('%');
            rest = &tail[1..];
        } else if b.len() >= 2 && matches!(b[0], b'd' | b'D' | b's' | b'F') && (b'1'..=b'9').contains(&b[1]) {
            match (b[0], args.get((b[1] - b'1') as usize)) {
                (b'D', Some(Arg::N(n))) => out.push_str(&format!("{n:+}")),
                (_, Some(Arg::N(n))) => out.push_str(&n.to_string()),
                (_, Some(Arg::S(s))) => {
                    let s = after_article(&out, s);
                    if takes_an(&s) {
                        a_to_an(&mut out);
                    }
                    out.push_str(&s);
                }
                (_, None) => {}
            }
            // The suffix is a word that may hold underscores (`%s1_great_person`).
            let mut len = 2;
            if b.get(2) == Some(&b'_') {
                let word = b[3..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
                let word = b[3..3 + word].iter().rposition(|c| c.is_ascii_alphanumeric()).map_or(0, |i| i + 1);
                if word > 0 {
                    len += 1 + word;
                }
            }
            rest = &tail[len..];
        } else {
            out.push('%');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

/// `the <name>`, with one article for a name that has its own ("The Dragon's Hoard").
pub(crate) fn the(name: &str) -> String {
    format!("the {}", name.strip_prefix("The ").unwrap_or(name))
}

/// Whether `name` (markup tags before it passed over) takes "an": it begins with a vowel, but not
/// with the sound of "University" or "Eurabatres".
fn takes_an(name: &str) -> bool {
    let mut s = name;
    while let Some((_, rest)) = s.strip_prefix('[').and_then(|t| t.split_once(']')) {
        s = rest;
    }
    let you = ["Eu", "Unic", "Uniq", "Unit", "Univ"];
    s.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']) && !you.iter().any(|y| s.starts_with(y))
}

/// `a Wolf`, `an Adept`, `a Dragon's Hoard`: a name (which may begin with markup tags) with its
/// article, in place of its own "The".
pub(crate) fn with_article(name: &str) -> String {
    let name = without_the(name);
    format!("{} {name}", if takes_an(&name) { "an" } else { "a" })
}

/// Turns the article "a" that `out` ends with (markup tags after it passed over) into "an".
fn a_to_an(out: &mut String) {
    let mut head = out.as_str();
    while let Some(open) = head.strip_suffix(']').and_then(|h| h.rfind('[')) {
        head = &head[..open];
    }
    let Some(before) = head.strip_suffix("a ").or_else(|| head.strip_suffix("A ")) else { return };
    if !before.ends_with(|c: char| c.is_alphanumeric() || c == '\'') {
        let at = before.len() + 1;
        out.insert(at, 'n');
    }
}

/// Name `s` as it follows `out`: without its own "The" after a "the" or an "a" (the markup tags
/// between them passed over): "Requires the [LINK=literal]" and "The Dragon's Hoard".
fn after_article<'a>(out: &str, s: &'a str) -> Cow<'a, str> {
    let mut head = out;
    while let Some(open) = head.strip_suffix(']').and_then(|h| h.rfind('[')) {
        head = &head[..open];
    }
    let article = ["the ", "The ", "a ", "A "].iter().find_map(|a| head.strip_suffix(*a));
    if !article.is_some_and(|h| !h.ends_with(|c: char| c.is_alphanumeric() || c == '\'')) {
        return Cow::Borrowed(s);
    }
    without_the(s)
}

/// Name `s` (markup tags before it passed over) without its own "The".
fn without_the(s: &str) -> Cow<'_, str> {
    let mut at = 0;
    while s[at..].starts_with('[') {
        let Some(end) = s[at..].find(']') else { break };
        at += end + 1;
    }
    match s[at..].strip_prefix("The ") {
        Some(rest) if at == 0 => Cow::Borrowed(rest),
        Some(rest) => Cow::Owned(format!("{}{rest}", &s[..at])),
        None => Cow::Borrowed(s),
    }
}

/// A text key filled with `args` (C++ `gDLL->getText(key, ..)`). Every key the help code names
/// is in the vendored text (`help_text_keys_exist`); a missing one would read as the key itself.
pub(crate) fn txt(d: &GameData, key: &str, args: &[Arg]) -> String {
    fill(names::text(d, key), args)
}

/// A requirement: `txt` without the warning colour C++ gives it (`unwarned`).
pub(crate) fn req(d: &GameData, key: &str, args: &[Arg]) -> String {
    fill(unwarned(names::text(d, key)), args)
}

/// `t` without its enclosing `[COLOR_WARNING_TEXT]` or `[COLOR_RED]` .. `[COLOR_REVERT]`. C++'s
/// tooltips list only the requirements the city, unit or player does not meet, in that colour; the
/// static help lists every requirement, none known to be unmet, so it writes them uncoloured. The
/// closing tag goes only when it closes that colour: "[COLOR_WARNING_TEXT]Requires[SPACE]" leaves
/// it open for a list (C++ closes it after the list, `ENDCOLR`, which the static help leaves out).
pub(crate) fn unwarned(t: &str) -> &str {
    const REVERT: &str = "[COLOR_REVERT]";
    let Some(rest) = t.strip_prefix("[COLOR_WARNING_TEXT]").or_else(|| t.strip_prefix("[COLOR_RED]")) else { return t };
    let reverts = rest.matches(REVERT).count();
    let opens = rest.matches("[COLOR_").count() - reverts;
    match rest.strip_suffix(REVERT) {
        Some(inner) if reverts > opens => inner,
        _ => rest,
    }
}

/// A help text on one line, for after a name: "[ICON_BULLET]A[NEWLINE][ICON_BULLET]B" -> "A; B".
pub(crate) fn one_line(t: &str) -> String {
    t.split("[NEWLINE]").map(|l| l.replace("[ICON_BULLET]", "").trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("; ")
}

/// Line break of the help texts (C++ `NEWLINE`).
pub(crate) const NEWLINE: &str = "[NEWLINE]";

/// An attack pattern's name marked as its keyword, whose reminder says what else it hits and for
/// how much (`Single` has none).
pub(crate) fn pattern_mark(p: AttackPattern) -> String {
    let token = p.token();
    format!("[KW=KEYWORD_{token}]{}[\\KW]", token.to_lowercase())
}

/// `text` in a Civ4 text colour (C++ `SETCOLR .. ENDCOLR` with `TEXT_COLOR(name)`).
pub(crate) fn color(name: &str, text: &str) -> String {
    format!("[{name}]{text}[COLOR_REVERT]")
}

/// A line that ends in a list (C++ `setListHelp`): `start`, then `items` as a sentence lists them
/// ("A, B, and C"); nothing for an empty list.
pub(crate) fn list_help(buf: &mut String, start: &str, items: &[String]) {
    if !items.is_empty() {
        buf.push_str(start);
        buf.push_str(&names::and_list(items));
    }
}

/// [`list_help`] of items with a number each, one line for each run of the same number (`start` of
/// it); an item with 0 is left out.
pub(crate) fn grouped_help(buf: &mut String, start: &dyn Fn(i32) -> String, items: impl IntoIterator<Item = (i32, String)>) {
    let mut runs: Vec<(i32, Vec<String>)> = Vec::new();
    for (n, item) in items.into_iter().filter(|x| x.0 != 0) {
        match runs.last_mut() {
            Some((m, run)) if *m == n => run.push(item),
            _ => runs.push((n, vec![item])),
        }
    }
    for (n, run) in &runs {
        list_help(buf, &start(*n), run);
    }
}

/// The unit combats that can have promotion `p` when a city gives it, as ` (Mounted Units only)`;
/// empty when every one can. (A city gives its free promotion only to a unit of those, and never to
/// one without a unit combat or a career, as golems are: `city_add_production_experience`.)
pub(crate) fn free_promotion_combats(d: &GameData, p: PromotionType) -> String {
    let of = &d.promotions[p].unit_combat;
    if of.iter().all(|&can| can) {
        return String::new();
    }
    let names: Vec<String> = d.unit_combats.keys().filter(|&uc| of[uc]).map(|uc| crate::names::display(d, uc).into_owned()).collect();
    format!(" ({} only)", crate::names::and_list(&names))
}

/// The markup icon of each yield (C++ `getYieldInfo(i).getChar()`).
pub(crate) const YIELD_ICONS: [&str; YieldType::NUM] = ["[ICON_FOOD]", "[ICON_PRODUCTION]", "[ICON_COMMERCE]"];

/// The markup icon of each commerce (C++ `getCommerceInfo(i).getChar()`).
pub(crate) const COMMERCE_ICONS: [&str; CommerceType::NUM] = ["[ICON_GOLD]", "[ICON_RESEARCH]", "[ICON_CULTURE]", "[ICON_ESPIONAGE]"];

/// C++ `setYieldChangeHelp` / `setCommerceChangeHelp`: "start: +1⚒, +2¤" (`percent`: "+10%⚒"),
/// on a new bulleted line when `new_line`; nothing when every change is 0.
pub(crate) fn changes_help(buf: &mut String, start: &str, space: &str, end: &str, changes: &[i32], icons: &[&str], percent: bool, new_line: bool) {
    let mut started = false;
    for (i, &n) in changes.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let sign = if n > 0 { "+" } else { "" };
        let pct = if percent { "%" } else { "" };
        if !started {
            if new_line {
                buf.push_str(NEWLINE);
                buf.push_str("[ICON_BULLET]");
            }
            buf.push_str(&format!("{start}{space}{sign}{n}{pct}{}", icons[i]));
        } else {
            buf.push_str(&format!(", {sign}{n}{pct}{}", icons[i]));
        }
        started = true;
    }
    if started {
        buf.push_str(end);
    }
}

/// A help buffer built as C++ builds one (each line starts with `NEWLINE`), without its leading
/// line break.
pub(crate) fn finish(buf: String) -> String {
    match buf.strip_prefix(NEWLINE) {
        Some(rest) => rest.to_string(),
        None => buf,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line for each run of one number, its list as a sentence has it (the entity audit, F1737).
    #[test]
    fn grouped_lists_read_as_sentences() {
        let mut b = String::new();
        let items = [(1, "A"), (0, "X"), (1, "B"), (2, "C"), (2, "D"), (2, "E"), (1, "F")];
        grouped_help(&mut b, &|n| format!("|+{n} from "), items.map(|(n, s)| (n, s.to_string())));
        assert_eq!(b, "|+1 from A and B|+2 from C, D, and E|+1 from F");
        let mut none = String::new();
        list_help(&mut none, "Can Train ", &[]);
        assert_eq!(none, "");
    }

    #[test]
    fn placeholders_are_filled() {
        assert_eq!(fill("[ICON_BULLET]%D1%% Tile Defense", &[Arg::N(25)]), "[ICON_BULLET]+25% Tile Defense");
        assert_eq!(fill("%D1% heal rate", &[Arg::N(-10)]), "-10% heal rate");
        assert_eq!(fill("+%d1%F2 in nearby cities", &[Arg::N(1), Arg::S("[ICON_HAPPY]")]), "+1[ICON_HAPPY] in nearby cities");
        assert_eq!(fill("Must be level %d1_Num to enter", &[Arg::N(15)]), "Must be level 15 to enter");
        assert_eq!(fill("Spawns %s1_unit barbarian units", &[Arg::S("Skeleton")]), "Spawns Skeleton barbarian units");
        assert_eq!(fill("by 75%, then %s2", &[]), "by 75%, then ");
        assert_eq!(fill("by a [COLOR_UNIT_TEXT]%s1_great_person[COLOR_REVERT]", &[Arg::S("Great Sage")]), "by a [COLOR_UNIT_TEXT]Great Sage[COLOR_REVERT]");
        assert_eq!(fill("%s1_Name_ and", &[Arg::S("X")]), "X_ and");
    }

    /// "a" before a name is "an" where the name begins with a vowel sound (the audit's F1352), in
    /// every help text of every table.
    #[test]
    fn the_article_fits_the_name() {
        let by = "Can only be used by a [LINK=literal]%s1_unit[\\LINK].";
        assert_eq!(fill(by, &[Arg::S("Air Elemental")]), "Can only be used by an [LINK=literal]Air Elemental[\\LINK].");
        assert_eq!(fill(by, &[Arg::S("Wraith")]), "Can only be used by a [LINK=literal]Wraith[\\LINK].");
        assert_eq!(fill("A %s1 grows", &[Arg::S("[COLOR_X]Ancient Forest[COLOR_REVERT]")]), "An [COLOR_X]Ancient Forest[COLOR_REVERT] grows");
        assert_eq!(fill("Requires a %s1", &[Arg::S("University")]), "Requires a University");
        assert_eq!(fill("Pagoda %s1", &[Arg::S("Inn")]), "Pagoda Inn");
        assert_eq!(with_article("Undead"), "an Undead");
        assert_eq!(with_article("[LINK=literal]Ice Elemental[\\LINK]"), "an [LINK=literal]Ice Elemental[\\LINK]");
        assert_eq!(with_article("Unicorn"), "a Unicorn");
        let d = ffh_data::global();
        let spell = |s: &str| effects_of(d, "SpellType", d.t::<SpellType>(s).idx()).unwrap();
        for (s, user) in [("SPELL_CHAIN_LIGHTNING", "an [LINK=literal]Air Elemental"), ("SPELL_FROST_LANCE", "an [LINK=literal]Ice Elemental"), ("SPELL_SOLAR_WRATH", "an [LINK=literal]Aurealis")] {
            let t = spell(s);
            assert!(t.contains(&format!("Can only be used by {user}")), "{t}");
        }
        for k in crate::names::KINDS {
            for i in 0..(k.count)(d) {
                let Some(t) = effects_of(d, k.kind, i) else { continue };
                // The lines built here: "a" then a linked or coloured name.
                for tag in [" a [LINK=literal]", " a [COLOR_UNIT_TEXT]", " a [COLOR_BUILDING_TEXT]"] {
                    for (at, _) in t.match_indices(tag) {
                        assert!(!takes_an(&t[at + tag.len()..]), "{} {}: {t}", k.kind, (k.name)(d, i));
                    }
                }
            }
        }
    }

    #[test]
    fn a_name_with_its_own_article_gets_no_second_one() {
        let hoard = || [Arg::S("The Dragon's Hoard")];
        assert_eq!(fill("Requires the [LINK=literal]%s1[\\LINK] promotion", &hoard()), "Requires the [LINK=literal]Dragon's Hoard[\\LINK] promotion");
        assert_eq!(fill("Adds the %s1 promotion", &[Arg::S("[COLOR_X]The Draw[COLOR_REVERT]")]), "Adds the [COLOR_X]Draw[COLOR_REVERT] promotion");
        assert_eq!(fill("Can Construct %s1", &hoard()), "Can Construct The Dragon's Hoard");
        assert_eq!(fill("Bathe %s1", &hoard()), "Bathe The Dragon's Hoard");
        // An "a" takes the place of the name's own article too (the audit's F1514).
        assert_eq!(fill("Requires a [LINK=literal]%s1[\\LINK] building", &hoard()), "Requires a [LINK=literal]Dragon's Hoard[\\LINK] building");
        assert_eq!(fill("A %s1 grows", &[Arg::S("The Orchard")]), "An Orchard grows");
        assert_eq!(with_article("The Mithril Golem"), "a Mithril Golem");
        assert_eq!(with_article("[COLOR_X]The Iron Orchard[COLOR_REVERT]"), "an [COLOR_X]Iron Orchard[COLOR_REVERT]");
        assert_eq!(the("The Fey Court"), "the Fey Court");
        assert_eq!(the("Bannor"), "the Bannor");
        // No help text of any table doubles it.
        let d = ffh_data::global();
        for k in crate::names::KINDS {
            for i in 0..(k.count)(d) {
                let Some(t) = effects_of(d, k.kind, i) else { continue };
                let mut plain = String::new();
                let mut tag = false;
                for c in t.replace(NEWLINE, " / ").chars() {
                    match c {
                        '[' => tag = true,
                        ']' => tag = false,
                        c if !tag => plain.push(c),
                        _ => {}
                    }
                }
                assert!(!plain.contains(" the The ") && !plain.contains(" a The "), "{} {}: {t}", k.kind, (k.name)(d, i));
            }
        }
    }

    /// Every help text of every table reads as text: no unfilled placeholder (`%s1`, `%D2`, ...), no
    /// text key, no plural form left, no leading line break.
    #[test]
    fn every_help_text_is_filled() {
        let d = ffh_data::global();
        let mut n = 0;
        for k in crate::names::KINDS {
            for i in 0..(k.count)(d) {
                let Some(t) = effects_of(d, k.kind, i) else { continue };
                let at = format!("{} {}: {t}", k.kind, (k.name)(d, i));
                let placeholder = t.as_bytes().windows(3).any(|w| w[0] == b'%' && matches!(w[1], b's' | b'd' | b'D' | b'F') && w[2].is_ascii_digit());
                assert!(!placeholder, "an unfilled placeholder in {at}");
                assert!(!t.contains("TXT_KEY_"), "a text key in {at}");
                assert!(!t.contains("[NUM"), "a plural form in {at}");
                assert!(!t.starts_with(NEWLINE), "a leading line break in {at}");
                n += 1;
            }
        }
        assert!(n > 0);
    }

    /// A tooltip titles an entry with its name: its effects do not begin with it again (the audit's
    /// F1277).
    #[test]
    fn no_help_text_repeats_the_name_above_it() {
        let d = ffh_data::global();
        for k in crate::names::KINDS {
            for i in 0..(k.count)(d) {
                let Some(t) = effects_of(d, k.kind, i) else { continue };
                let name = k.display(d, i);
                let first = t.split(NEWLINE).next().unwrap_or("");
                for color in ["COLOR_HIGHLIGHT_TEXT", "COLOR_ALT_HIGHLIGHT_TEXT"] {
                    assert_ne!(first, format!("[{color}]{name}[COLOR_REVERT]"), "{} {}: {t}", k.kind, (k.name)(d, i));
                }
                assert_ne!(first, &*name, "{} {}: {t}", k.kind, (k.name)(d, i));
            }
        }
        // The rest is all there: a leader's alignment and traits.
        let l = d.t::<LeaderHeadType>("LEADER_CARDITH");
        let t = effects_of(d, "LeaderHeadType", l.idx()).unwrap();
        assert!(t.starts_with("Alignment") && t.contains("Expansive"), "{t}");
    }

    #[test]
    fn plural_forms_follow_the_number() {
        let t = "[ICON_BULLET]%D1_Change Trade [NUM1:Route:Routes] per City";
        assert_eq!(fill(t, &[Arg::N(1)]), "[ICON_BULLET]+1 Trade Route per City");
        assert_eq!(fill(t, &[Arg::N(2)]), "[ICON_BULLET]+2 Trade Routes per City");
        assert_eq!(fill(t, &[Arg::N(-1)]), "[ICON_BULLET]-1 Trade Route per City");
        // Not a plural form: kept.
        assert_eq!(fill("[NUMBER] [NUM1]", &[Arg::N(1)]), "[NUMBER] [NUM1]");
    }

    #[test]
    fn yield_changes_read_as_civ4_writes_them() {
        let mut b = String::new();
        changes_help(&mut b, "Farm", ": ", "", &[1, 0, 2], &YIELD_ICONS, false, true);
        assert_eq!(b, "[NEWLINE][ICON_BULLET]Farm: +1[ICON_FOOD], +2[ICON_COMMERCE]");
        let mut b = String::new();
        changes_help(&mut b, "", "", " in all cities", &[0, -10, 0, 0], &COMMERCE_ICONS, true, false);
        assert_eq!(b, "-10%[ICON_RESEARCH] in all cities");
        let mut b = String::new();
        changes_help(&mut b, "x", "", "end", &[0, 0, 0], &YIELD_ICONS, false, true);
        assert!(b.is_empty());
    }

    /// Every text key the view code names (a `"TXT_KEY_.."` literal under `src/view/`) has text in
    /// the vendored English, so no help line reads as a key. Scans the source rather than the
    /// lookups, so a line no info entry triggers yet (`TXT_KEY_SPELL_CORPORATION_PREREQ`) counts.
    #[test]
    fn help_text_keys_exist() {
        fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    rs_files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let d = ffh_data::global();
        let mut files = Vec::new();
        rs_files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/view"), &mut files);
        let (mut n, mut missing) = (0, Vec::new());
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap();
            for (at, _) in src.match_indices("\"TXT_KEY_") {
                let key: String = src[at + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                // A bare prefix (`contains("TXT_KEY_")`) is not a key.
                if key == "TXT_KEY_" || src[at + 1 + key.len()..].chars().next() != Some('"') {
                    continue;
                }
                n += 1;
                if names::text(d, &key) == key {
                    missing.push(format!("{key} ({})", f.display()));
                }
            }
        }
        assert!(n > 500, "only {n} text keys found under src/view");
        assert!(missing.is_empty(), "text keys without text: {missing:?}");
    }
}
