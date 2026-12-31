//! The Sidar's own rules (this game's, not FFH2's; docs/PORTING.md, "The Sidar are ghosts"), by
//! two fields of a civilization in `civilizations.jsonc`:
//!
//! * **Fade** (`fades`). A unit that starts its owner's turn in the owner's borders becomes Hidden,
//!   unless it attacked or cast a spell since the last one. For `INTO_THE_MIST_TURNS` turns after
//!   Into the Mist it does so anywhere. City guards do not fade.
//! * **Shades** (`shade_level`). A living unit of that level or more that is killed by harm comes
//!   back as a Shade in the capital at the start of its owner's next turn, with at most
//!   [`MAX_SHADES`] Shades not settled at a time, those on their way counted. Heroes return as
//!   heroes do (unit/fallen.rs).
//! * **Settled Shades cannot be captured.** A city remembers which of its specialists are Shades
//!   ([`crate::city::City::shades`]); when it changes hands or is destroyed they settle in the
//!   capital instead.

use crate::game::Game;
use crate::ids::*;
use crate::log::{LogMark, LogTag};
use ffh_data::*;

/// The most Shades a player has that are not settled in a city (Wane's limit too).
pub const MAX_SHADES: i32 = 4;

/// A player's Sidar state, added by save format 121 ([`crate::player::Player::sidar`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SidarState {
    /// The game turn from which its units fade in its own borders only again (Into the Mist).
    pub mist_until: i32,
    /// Shades of the killed, due at the start of its next turn.
    pub shades_due: i32,
}

/// The specialists of a city that are settled Shades, by type, added by save format 121.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettledShades(pub Vec<(SpecialistType, i32)>);

impl SettledShades {
    fn add(&mut self, s: SpecialistType, n: i32) {
        match self.0.iter_mut().find(|e| e.0 == s) {
            Some(e) => e.1 += n,
            None => self.0.push((s, n)),
        }
    }

    /// The city has `n` specialists `s` left: no more of them are Shades.
    pub(crate) fn keep_at_most(&mut self, s: SpecialistType, n: i32) {
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == s) {
            e.1 = e.1.min(n.max(0));
        }
        self.0.retain(|e| e.1 > 0);
    }
}

impl Game {
    fn player_civ_info(&self, p: PlayerId) -> Option<&'static CivilizationInfo> {
        let d = self.d;
        self.player_get_civilization_type(p).map(|c| &d.civilizations[c])
    }

    /// Whether Into the Mist still makes player `p`'s units fade anywhere.
    pub fn player_in_the_mist(&self, p: PlayerId) -> bool {
        self.game_turn() < self.players[p].sidar.mist_until
    }

    /// Whether unit `u` becomes Hidden as its owner's turn starts. Read before the turn clears what
    /// it did in the last one.
    pub(crate) fn unit_fades(&self, u: UnitId) -> bool {
        let unit = &self.units[u];
        let p = unit.owner;
        self.player_civ_info(p).is_some_and(|c| c.fades)
            && !unit.made_attack
            && !unit.has_casted
            && !unit.death_delay
            && !self.unit_is_city_guard(u)
            && self.d.units[unit.unit_type].equipment_promotion.is_none()
            && (self.player_in_the_mist(p) || self.unit_plot_opt(u).is_some_and(|q| self.map.plots[q].owner == Some(p)))
    }

    /// The player that unit `u`, dying now, comes back to as a Shade; `None` when it does not. Read
    /// in `unit_kill`, as its fallen record is.
    pub(crate) fn unit_returns_as_shade(&self, u: UnitId) -> Option<PlayerId> {
        let d = self.d;
        let unit = &self.units[u];
        let p = unit.lent.as_ref().map_or(unit.owner, |l| l.lender);
        let least = self.player_civ_info(p).map_or(0, |c| c.shade_level);
        if least <= 0 || unit.level < least || !self.players[p].alive {
            return None;
        }
        let combat = self.unit_get_unit_combat_type(u);
        let beast = combat.is_some_and(|c| c == d.t::<UnitCombatType>("UNITCOMBAT_ANIMAL") || c == d.t::<UnitCombatType>("UNITCOMBAT_BEAST"));
        if !self.unit_is_dead(u)
            || !self.unit_is_alive(u)
            || beast
            || unit.duration > 0
            || unit.battle_summon
            || unit.has_promotion[d.t::<PromotionType>("PROMOTION_ILLUSION")]
            || Some(unit.unit_type) == self.caravan_unit_type()
            || self.unit_is_city_guard(u)
            || self.unit_is_hero(u)
        {
            return None;
        }
        (self.player_unsettled_shades(p) < MAX_SHADES).then_some(p)
    }

    /// Player `p`'s Shades that are not settled in a city, those on their way counted.
    pub fn player_unsettled_shades(&self, p: PlayerId) -> i32 {
        let shade = self.d.t::<UnitClassType>("UNITCLASS_SHADE");
        self.players[p].unit_class_count[shade] + self.players[p].sidar.shades_due
    }

    /// A unit called `name` of player `p` was killed: its Shade is due.
    pub(crate) fn player_add_shade_due(&mut self, p: PlayerId, name: &str) {
        self.players[p].sidar.shades_due += 1;
        let turn = self.game_turn();
        self.log.msg(turn, Some(p), || format!("{name} was killed. It returns to the capital as a Shade next turn."));
    }

    /// Where player `p`'s Shades go: its capital, else its largest city.
    fn player_shade_city(&self, p: PlayerId) -> Option<CityId> {
        self.player_get_capital_city(p).or_else(|| self.players[p].cities.iter().copied().rev().max_by_key(|&c| self.cities[c].population))
    }

    /// At the start of player `p`'s turn: the Shades due appear (they wait while it has no city).
    pub fn player_do_shades(&mut self, p: PlayerId) {
        if self.players[p].sidar.shades_due <= 0 {
            return;
        }
        let Some(c) = self.player_shade_city(p) else { return };
        let (x, y) = (self.cities[c].x, self.cities[c].y);
        let class = self.d.t::<UnitClassType>("UNITCLASS_SHADE");
        let shade = self.d.t::<UnitType>("UNIT_SHADE");
        for _ in 0..std::mem::take(&mut self.players[p].sidar.shades_due) {
            // (Wane may have filled the places since.)
            if self.players[p].unit_class_count[class] < MAX_SHADES {
                self.player_init_unit(p, shade, x, y, Some(UnitAIType::UNITAI_SCIENTIST), None);
            }
        }
    }

    /// Unit `u` settles in city `c` as `s`: a Shade of a civilization with them is remembered.
    pub(crate) fn city_note_settled(&mut self, c: CityId, u: UnitId, s: SpecialistType) {
        let shade = self.d.t::<UnitClassType>("UNITCLASS_SHADE");
        let ours = self.player_civ_info(self.cities[c].owner).is_some_and(|i| i.shade_level > 0);
        if ours && self.d.units[self.units[u].unit_type].unit_class_type == Some(shade) {
            self.cities[c].shades.add(s, 1);
        }
    }

    /// City `c`, about to change hands or be destroyed, loses its settled Shades: returned, for
    /// [`Self::player_settle_shades`] once the city is gone.
    pub(crate) fn city_take_shades(&mut self, c: CityId) -> SettledShades {
        let shades = std::mem::take(&mut self.cities[c].shades);
        for &(s, n) in &shades.0 {
            self.city_change_free_specialist_count(c, s, -n);
        }
        shades
    }

    /// `shades` of player `p`'s lost city `from` settle in its capital (lost with its last city).
    pub(crate) fn player_settle_shades(&mut self, p: PlayerId, shades: SettledShades, from: &str) {
        let n: i32 = shades.0.iter().map(|e| e.1).sum();
        if n == 0 {
            return;
        }
        let Some(c) = self.player_shade_city(p) else { return };
        for (s, n) in shades.0 {
            self.city_change_free_specialist_count(c, s, n);
            self.cities[c].shades.add(s, n);
        }
        let (from, to) = (self.d.text.name(from).to_owned(), self.d.text.name(&self.cities[c].name).to_owned());
        let (turn, at) = (self.game_turn(), (self.cities[c].x, self.cities[c].y));
        let shades = if n == 1 { "Shade settles" } else { "Shades settle" };
        self.log.msg_marked(turn, Some(p), at, LogMark::Event, LogTag::None, || format!("{from} is lost. Its {n} {shades} in {to}."));
    }
}
