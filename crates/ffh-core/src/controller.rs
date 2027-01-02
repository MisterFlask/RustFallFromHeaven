//! Player controllers: the boundary between rules and decision-making.
//!
//! The C++ rules code calls `AI_*` functions synchronously whenever an AI player
//! must decide something (raze a conquered city, pick an event option, choose
//! research, ...). Here every player has a [`Controller`]; rules code calls
//! `Game::controller(p)` and invokes the matching method. Controllers take
//! `&self` so they can be called re-entrantly while the game is `&mut`
//! borrowed; per-player AI memory belongs in game state (see `Player::ai`).
//!
//! The defaults implement simple, deterministic behaviour so the rules engine
//! runs without the AI crate (useful for tests).

use std::sync::Arc;

use crate::game::Game;
use crate::ids::*;
use crate::structs::*;
use ffh_data::*;

pub trait Controller: Send + Sync {
    fn name(&self) -> &str {
        "default"
    }

    /// Play one turn for player `p` (C++ `AI_unitUpdate`, `AI_doTurnPre/Post`, city
    /// orders, research, civics, diplomacy...). Called while the player's turn is active.
    fn play_turn(&self, _g: &mut Game, _p: PlayerId) {}

    /// C++ `CvCityAI::AI_chooseProduction`: push at least one order if the queue is empty.
    fn choose_production(&self, _g: &mut Game, _c: CityId) {}

    /// This game's governors (docs/GOVERNORS.md): what the governors of player `p`'s governed
    /// cities do on their own besides production, in its turn processing.
    fn govern_cities(&self, _g: &mut Game, _p: PlayerId) {}

    /// This game's governors (docs/GOVERNORS.md): player `p` hands cities to governors or takes
    /// them back ([`Game::player_set_city_governed`], the human's command too). Called after its
    /// civics change and in its turn processing, before its cities produce. Default: nothing.
    fn choose_city_governance(&self, _g: &mut Game, _p: PlayerId) {}

    /// This game's governors: whether the owner of city `c`, just gained (founded, captured,
    /// traded, flipped, raised from an outpost), hands it to a governor at once (a city gained is
    /// run by hand). Not asked under a governed civic. Default: no.
    fn govern_gained_city(&self, _g: &Game, _c: CityId) -> bool {
        false
    }

    /// The research choice of `CvPlayer::chooseTech(0)`: for a human the BUTTONPOPUP_CHOOSETECH
    /// popup (`None` = not answered now; the popup's answer arrives later as `CvNetResearch`),
    /// for an AI player `CvPlayerAI::AI_chooseResearch` (`chooseTech` deletes an AI player's
    /// popup, see `player_choose_tech`, so the rules ask only humans here). Also the default of
    /// [`Controller::ai_choose_research`] and [`Controller::choose_free_tech`].
    fn choose_research(&self, _g: &Game, _p: PlayerId) -> Option<TechType> {
        None
    }

    /// C++ `CvPlayerAI::AI_chooseResearch` as `CvPlayer::doResearch` calls it for every player,
    /// humans included, when research is empty after turn 4 (no popup: C++ silently picks
    /// the AI's tech for a human too). Default: [`Controller::choose_research`].
    fn ai_choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.choose_research(g, p)
    }

    /// C++ `CvPlayerAI::AI_chooseFreeTech` (free tech from great person/goody/etc.).
    fn choose_free_tech(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.choose_research(g, p)
    }

    /// C++ `CvPlayerAI::AI_conquerCity`: true = raze. Called before the city is kept. Also the
    /// default of [`Controller::conquered_city_choice`] and [`Controller::disband_acquired_city`].
    fn raze_conquered_city(&self, _g: &Game, _p: PlayerId, _c: CityId) -> bool {
        false
    }

    /// What player `p` does with city `c`, which it is conquering (docs/VASSALS.md, section 5;
    /// FFH2's BUTTONPOPUP_RAZECITY, `CvDLLButtonPopup::launchRazeCityPopup` / `OnOkClicked`).
    /// Asked once, before anything is lost: `c` is still its old owner's, with its full
    /// population and buildings; `q` holds the options offered and what Keep would cost. A
    /// human is asked whenever more than Keep is offered; an AI only when Form a Dominion is offered or a
    /// vassal could be given the city, and of its answer only Form and Give are taken (its raze
    /// decision stays [`Controller::raze_conquered_city`], after the losses). An answer that is
    /// not offered keeps the city. Default: raze when `q.can_raze` and
    /// [`Controller::raze_conquered_city`] says so, else keep.
    fn conquered_city_choice(&self, g: &Game, p: PlayerId, c: CityId, q: &ConqueredCityQuestion) -> ConqueredCityChoice {
        if q.can_raze && self.raze_conquered_city(g, p, c) {
            ConqueredCityChoice::Raze
        } else {
            ConqueredCityChoice::Keep
        }
    }

    /// The human's BUTTONPOPUP_DISBANDCITY (`launchDisbandCityPopup`): city `c` came to human
    /// `p` without conquest or trade (a culture flip, an FfH spell or event); true = disband it
    /// (button 1, TASK_DISBAND), false = keep it (button 0). Default:
    /// [`Controller::raze_conquered_city`].
    fn disband_acquired_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.raze_conquered_city(g, p, c)
    }

    /// C++ `CvPlayerAI::AI_chooseEvent`: pick one of the trigger's events (None = no choice).
    fn choose_event(&self, _g: &Game, _p: PlayerId, _t: &EventTriggeredData, options: &[EventType]) -> Option<EventType> {
        options.first().copied()
    }

    /// The secretary general's election: for an AI secretary `CvTeamAI::AI_chooseElection`
    /// (`setVoteChosen` at once: `None` deletes the selection); for a human secretary the
    /// BUTTONPOPUP_CHOOSEELECTION popup, answered with `CvNetChooseElection` (`setVoteChosen`),
    /// so `None` from a human's controller keeps the selection (`Game::vote_selections`) until
    /// the human answers through `Game::set_vote_chosen`. Index into `vs.vote_options`.
    fn choose_election(&self, _g: &Game, _p: PlayerId, _vs: &VoteSelectionData) -> Option<usize> {
        None
    }

    /// C++ `CvPlayerAI::AI_diploVote`.
    fn diplo_vote(&self, _g: &Game, _p: PlayerId, _vote: &VoteSelectionSubData, _source: VoteSourceType) -> PlayerVote {
        PlayerVote::PLAYER_VOTE_ABSTAIN
    }

    /// C++ `CvPlayerAI::AI_captureUnit`: keep a captured unit?
    fn keep_captured_unit(&self, _g: &Game, _p: PlayerId, _unit: UnitType, _plot: PlotIdx) -> bool {
        true
    }

    /// C++ `CvPlayerAI::AI_acceptUnit`: accept a gifted unit?
    fn accept_unit(&self, _g: &Game, _p: PlayerId, _unit: UnitId) -> bool {
        true
    }

    /// C++ `CvPlayerAI::AI_considerOffer` / deal evaluation: accept the trade?
    fn consider_offer(&self, _g: &Game, _p: PlayerId, _from: PlayerId, _they_give: &[TradeData], _we_give: &[TradeData]) -> bool {
        false
    }

    /// Not in C++: [`Controller::consider_offer`]'s answer with what decided it, for the
    /// diplomacy screen, which shows a human the answer while it puts a deal together. It must
    /// agree with `consider_offer` and record nothing. Default: `consider_offer`'s answer alone.
    fn judge_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> OfferVerdict {
        OfferVerdict { accept: self.consider_offer(g, p, from, they_give, we_give), ..OfferVerdict::default() }
    }

    /// Not in C++: the points player `p` puts on trade item `item` in a deal with `other`, what
    /// it is worth to the side that receives it (`p` itself when `p_gets`) as
    /// [`Controller::judge_offer`] weighs a deal; `None` for an item `p` puts no price on.
    /// Default: `None`.
    fn trade_value(&self, _g: &Game, _p: PlayerId, _other: PlayerId, _item: &TradeData, _p_gets: bool) -> Option<i32> {
        None
    }

    /// Not in C++: the rule by which player `p` gives `item` to `other` at no price, as bare
    /// rules text (`"defensive pact with the target"`), or `None` when it has a price or `p` has
    /// no such rule. The diplomacy screen greys the item and shows the reason beside it; a deal
    /// that holds the item gets the same reason from [`Controller::judge_offer`]. Default: `None`.
    fn trade_refusal(&self, _g: &Game, _p: PlayerId, _other: PlayerId, _item: &TradeData) -> Option<String> {
        None
    }

    /// Not in C++: how [`Controller::trade_value`] of `item` is made up, as bare rules text with
    /// its numbers (`"Settler 220 + 100 turns x 41 + wonders 0."`), for the value's tooltip on the
    /// diplomacy screen; `None` when the item's kind says it all. Default: `None`.
    fn trade_note(&self, _g: &Game, _p: PlayerId, _other: PlayerId, _item: &TradeData, _p_gets: bool) -> Option<String> {
        None
    }

    /// C++ `CvPlayerAI::AI_getAttitude(ePlayer)`: player `p`'s attitude towards `towards`.
    /// Rules code reads it in a few places (FfH event trigger `PrereqCivilizationPleased`;
    /// AI memory bookkeeping); team attitude (`CvTeamAI::AI_getAttitude`) averages members.
    fn attitude(&self, _g: &Game, _p: PlayerId, _towards: PlayerId) -> AttitudeType {
        AttitudeType::ATTITUDE_CAUTIOUS
    }

    /// FfH's "take control" popup (Python `CvEventManager` with the `reassignPlayer` callback of
    /// `CvScreensInterface`): human `p`
    /// built the Mercurian Gate, completed Hyborem's Contract (`new`: the Infernals) or broke the seal
    /// that brought `new` (`Game::ev_offer_control`); true = play it from
    /// now on (`reassignPlayerAdvanced(p, new, -1)`, button 0), false = keep playing `p`. Only
    /// humans are asked. Default: false.
    fn take_control(&self, _g: &Game, _p: PlayerId, _new: PlayerId) -> bool {
        false
    }

    /// C++ `CvSelectionGroupAI::AI_update` for a human player's group that the AI moves: an
    /// automated group (`AUTOMATE_BUILD`, `NETWORK`, `CITY`, `EXPLORE`, `RELIGION`,
    /// `TERRAFORMING`) or one with an FfH AI-controlled unit (`isAIControl`, e.g. an enraged
    /// unit). Called by the human's `play_turn` (the human branch of `CvPlayerAI::AI_unitUpdate`)
    /// for each such group in cycle order until one returns true (the group is busy: wait for
    /// the next update). An implementation must leave a group it was given with a mission or
    /// without moves (`MISSION_SKIP` as the fallback), or the human's turn waits for it.
    fn update_automated_group(&self, _g: &mut Game, _grp: GroupId) -> bool {
        false
    }

    /// Not in C++ (docs/CRUSADE.md): `p` is called to crusade `c`: pledge a strength or refuse.
    /// Asked every turn until it answers (`None` = not yet; no answer by the deadline counts as
    /// a refusal). Default: `None`.
    fn crusade_pledge(&self, _g: &Game, _p: PlayerId, _c: crate::crusade::CrusadeId) -> Option<crate::crusade::Pledge> {
        None
    }

    /// Not in C++: `p`'s pick in crusade `c`'s draft, with `budget` gold of its share left, from
    /// `offered` (city, value): a city (one worth more than the budget is paid for from the
    /// treasury: the overdraw), or `None` to stop and take the rest as wealth. Default: the most
    /// valuable city the budget covers.
    fn crusade_draft_pick(&self, _g: &Game, _p: PlayerId, _c: crate::crusade::CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        offered.iter().filter(|&&(_, v)| v <= budget).max_by_key(|&&(c, v)| (v, std::cmp::Reverse(c))).map(|&(c, _)| c)
    }

    /// Not in C++: `p` is offered loan `proposal` (as lender or borrower): accept, refuse or
    /// counter. Default: refuse.
    fn consider_loan(&self, _g: &Game, _p: PlayerId, _proposal: &crate::crusade::loan::LoanProposal) -> crate::crusade::loan::LoanAnswer {
        crate::crusade::loan::LoanAnswer::Refuse
    }

    /// Not in C++: lender `p` picks the units of an agreed loan (at least `terms.strength`;
    /// short of it the rules pick strongest-first). Default: strongest first.
    fn choose_loan_units(&self, g: &Game, p: PlayerId, terms: &crate::crusade::loan::LoanTerms) -> Vec<UnitId> {
        g.loan_default_units(p, terms.strength)
    }

    /// Choose one of two rolled results in the exploration's tier. Only the chosen result
    /// takes effect. An invalid index falls back to the first offer.
    fn choose_lair_outcome(&self, _g: &Game, _p: PlayerId, _u: UnitId, _tier: crate::ffh::lairs::LairTier, _options: &[crate::ffh::lairs::LairOutcome]) -> usize {
        0
    }

    /// Not in C++ (the cards, docs/CARDS.md): the free promotion unit `u`, just trained in a
    /// city with `free_promotion_choices` (the Spire of the Archmagi), takes: one of `options`
    /// (never empty). Default: `None`, the first.
    fn choose_free_promotion(&self, _g: &Game, _p: PlayerId, _u: UnitId, _options: &[PromotionType]) -> Option<PromotionType> {
        None
    }

    /// This game's commissions (docs/MUSTER.md, section 8): the promotion unit `u`, a soldier of
    /// a commissioned army whose promotions are automatic, takes now. Default: `None`, its first
    /// career choice (`Game::player_commission_promotions`; a choice it cannot take counts as none).
    /// A card promotion is taken only when chosen here.
    fn choose_promotion(&self, _g: &Game, _u: UnitId) -> Option<PromotionType> {
        None
    }

    /// Not in C++ (the cards): the resource building `b`, just built in city `c`, gives its city
    /// (`free_bonus_choices`: Agares's Well): one of `options` (never empty). Default: `None`, the
    /// first.
    fn choose_free_bonus(&self, _g: &Game, _p: PlayerId, _c: CityId, _b: BuildingType, _options: &[BonusType]) -> Option<BonusType> {
        None
    }

    /// Not in C++ (docs/SPECIALTIES.md): which of city `c`'s offers (`specialty_options`, never
    /// empty) an AI city takes as its permanent perk. Default: `None`, the rules' simple preference.
    fn choose_specialty(&self, _g: &Game, _c: CityId) -> Option<usize> {
        None
    }

    /// The C++ AI entry points inside the rules' own turn processing (`// AI:` notes at each
    /// site), for a controller that plays them where the C++ does (the C++ AI port, ffh-cppai).
    /// Called on the controller of the player concerned (for a team, its leader). Default:
    /// nothing; ffh-ai takes these decisions in `play_turn`.
    fn hook(&self, _g: &mut Game, _h: AiHook) {}

    /// C++ `CvCityAI::AI_assignWorkingPlots` for city `c` of this controller's player, called
    /// first by `city_assign_working_plots`: true = done (the rules' governor is skipped).
    /// Default: false (the governor assigns the citizens).
    fn assign_working_plots(&self, _g: &mut Game, _c: CityId) -> bool {
        false
    }
}

/// Where the rules call into the C++ AI ([`Controller::hook`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AiHook {
    /// `CvPlayer::doTurn`, BETTER AI block (non-human players): per-city
    /// `AI_calculateNeeded*`, `AI_doFavoriteReligion`, `AI_doTowerMastery`.
    PlayerTurnSephi(PlayerId),
    /// `CvPlayer::doTurn`: `AI_doTurnPre()`.
    PlayerTurnPre(PlayerId),
    /// `CvPlayer::doTurn`: `AI_doTurnPost()`.
    PlayerTurnPost(PlayerId),
    /// `CvPlayer::doTurnUnits`: `AI_doTurnUnitsPre()`.
    PlayerTurnUnitsPre(PlayerId),
    /// `CvPlayer::doTurnUnits`: `AI_doTurnUnitsPost()`.
    PlayerTurnUnitsPost(PlayerId),
    /// `CvCity::doTurn`: `AI_doTurn()`.
    CityTurn(CityId),
    /// `CvTeam::doTurn`: the AI part of `AI_doTurnPost()` (area strategies, `AI_doWar`).
    TeamTurnPost(TeamId),
    /// `CvTeamAI::AI_updateAreaStragies()` called by rules code.
    TeamAreaStrategies(TeamId),
    /// `CvGame::updateMoves`, BETTER AI end-of-turn spellcasting (non-human players).
    EndTurnSpells(PlayerId),
    /// `CvSelectionGroup::groupAttack`, BETTER AI spells before an attack on an adjacent plot.
    GroupAttackSpells(GroupId),
    /// `pUnit->AI_update()` of a summon that acts at once (summon suicide mode).
    UnitUpdate(UnitId),
    /// `CvTeam::setHasTech`: `AI_nowHasTech(eTech)` for each member player.
    NowHasTech(PlayerId, TechType),
    /// `CvPlayer::changeGoldPerTurnByPlayer`: `AI_doCommerce()` (non-human).
    DoCommerce(PlayerId),
    /// `CvGame::setInitialItems`: `AI_updateFoundValues()`.
    UpdateFoundValues(PlayerId),
    /// FfH Python `onBeginPlayerTurn`: `cf.warScript(iPlayer)` for non-human players.
    WarScript(PlayerId),
    /// `CvUnit::doTurn`, BETTER AI: `AI_chooseGroupflag()` for a non-human, non-barbarian unit
    /// whose group flag is GROUPFLAG_NONE.
    ChooseGroupflag(UnitId),
    /// FfH Python `onUnitBuilt` (Sephi): the UnitAI of a new unit of a non-human, non-barbarian
    /// player (adepts, devouts, priests of leaves).
    UnitBuilt(UnitId),
}

/// The answer to [`Controller::conquered_city_choice`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ConqueredCityChoice {
    /// Button 0: `chooseProduction`, `cityAcquiredAndKept`; the conquest's losses.
    Keep,
    /// Button 1: TASK_RAZE.
    Raze,
    /// Button 2: `cityAcquiredAndKept`, then TASK_GIFT to the liberation player; the conquest's
    /// losses.
    Gift,
    /// Not in FFH2 (docs/VASSALS.md, section 5): the city passes at once, intact, to a new
    /// vassal of the old owner's civilization.
    FormVassal,
    /// Not in FFH2: give the city at once to this vassal of ours, of the old owner's
    /// civilization; nothing is lost.
    GiveTo(PlayerId),
}

/// Whether Form a Dominion is offered for a conquered city ([`Game::player_capture_vassal_offer`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CaptureVassalOffer {
    /// Not offered, and not shown.
    Hidden,
    /// Offered.
    Offered,
    /// Shown, refused for this reason.
    Refused(CaptureVassalRefusal),
}

/// Why Form a Dominion is not offered for a conquered city ([`Game::player_capture_vassal_refusal`]),
/// in the order the rule checks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CaptureVassalRefusal {
    /// The game option No Vassal States (hidden).
    Off,
    /// The old owner is the barbarians or has no civilization (hidden).
    NoCivilization,
    /// The conqueror is a crusade Host (hidden).
    CrusadeHost,
    /// The conqueror's team has the most culture in the city: nothing is lost anyway (hidden).
    Recapture,
    /// The conqueror's team has a living Dominion of that civilization: Give is the option
    /// (hidden).
    HasDominion,
    /// The city is Carcosa, which changes hands only by conquest (shown, refused).
    Carcosa,
    /// The city is a lifeboat, and the civilization wins only the demonic way (shown, refused).
    Lifeboat,
    /// The conqueror's team is a vassal (shown, refused).
    AVassal,
    /// No leader would be free for a new civilization of this civilization (shown, refused).
    NoLeader(CivilizationType),
}

impl CaptureVassalRefusal {
    /// Is the option shown (refused, with [`CaptureVassalRefusal::text`])? The others hide it.
    pub fn shown(&self) -> bool {
        matches!(self, CaptureVassalRefusal::Carcosa | CaptureVassalRefusal::Lifeboat | CaptureVassalRefusal::AVassal | CaptureVassalRefusal::NoLeader(_))
    }

    /// The refusal as the game prints it (the hidden ones are not printed by the game).
    pub fn text(&self, d: &GameData) -> String {
        match *self {
            CaptureVassalRefusal::Off => "Vassals are switched off in this game.".to_string(),
            CaptureVassalRefusal::NoCivilization => "The city has no civilization to be a Dominion of.".to_string(),
            CaptureVassalRefusal::CrusadeHost => "Crusade Hosts can't make vassals.".to_string(),
            CaptureVassalRefusal::Recapture => "The city is retaken: nothing is lost.".to_string(),
            CaptureVassalRefusal::HasDominion => "A Dominion of that civilization can be given the city.".to_string(),
            CaptureVassalRefusal::Carcosa => "Carcosa cannot be given away.".to_string(),
            CaptureVassalRefusal::Lifeboat => crate::armageddon::LIFEBOAT_BY_CONQUEST.to_string(),
            CaptureVassalRefusal::AVassal => "A vassal cannot form a Dominion.".to_string(),
            CaptureVassalRefusal::NoLeader(civ) => format!("No leader of the {} is free to rule it.", d.civ_people(civ)),
        }
    }
}

/// What Keep (or Return) would cost a conquered city ([`ConqueredCityQuestion::keep_losses`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeepLosses {
    /// Population lost (0 or 1).
    pub population: i32,
    /// Buildings that may be lost, each with the percent chance it is kept
    /// (`conquest_probability`).
    pub at_risk: Vec<(BuildingType, i32)>,
    /// Buildings lost in any capture (`never_capture`; Form and Give lose them too).
    pub never_capture: Vec<BuildingType>,
    /// Buildings of a class the conqueror's civilization (its founder's too, for a Tolerant
    /// leader) has none of: always lost. Form and Give keep them.
    pub no_version: Vec<BuildingType>,
    /// The occupation turns the city would start with.
    pub occupation_turns: i32,
}

/// The question [`Controller::conquered_city_choice`] is asked, about a city as it stands before
/// the conquest's losses ([`Game::player_conquered_city_question`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConqueredCityQuestion {
    /// Raze is offered.
    pub can_raze: bool,
    /// Return is offered, to this player (the liberation player: the city's highest culture, a
    /// teammate, open-borders partner or vassal of ours).
    pub gift_to: Option<PlayerId>,
    /// Form a Dominion: offered, refused with a reason, or hidden.
    pub form_vassal: CaptureVassalOffer,
    /// The Dominions of ours of the old owner's civilization the city may be given to.
    pub give_to: Vec<PlayerId>,
    /// What Keep would cost.
    pub keep_losses: KeepLosses,
}

impl ConqueredCityQuestion {
    /// Is `choice` one of the options offered?
    pub fn offers(&self, choice: ConqueredCityChoice) -> bool {
        match choice {
            ConqueredCityChoice::Keep => true,
            ConqueredCityChoice::Raze => self.can_raze,
            ConqueredCityChoice::Gift => self.gift_to.is_some(),
            ConqueredCityChoice::FormVassal => self.form_vassal == CaptureVassalOffer::Offered,
            ConqueredCityChoice::GiveTo(v) => self.give_to.contains(&v),
        }
    }

    /// More than Keep is shown.
    pub fn has_choice(&self) -> bool {
        self.can_raze || self.gift_to.is_some() || self.form_vassal != CaptureVassalOffer::Hidden || !self.give_to.is_empty()
    }
}

/// What a player makes of an offer ([`Controller::judge_offer`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfferVerdict {
    pub accept: bool,
    /// When value decided: what it gets minus what it gives, in its trade points
    /// ([`Controller::trade_value`]); the answer is yes from 0 up.
    pub margin: Option<i32>,
    /// Why, when it was not (or not only) a matter of value: "they are preparing a war on you".
    pub why: Option<String>,
}

impl Game {
    /// Calls [`Controller::hook`] on the controller of player `p`.
    pub fn ai_hook(&mut self, p: PlayerId, h: AiHook) {
        let c = self.controller(p);
        c.hook(self, h);
    }

    /// [`Game::ai_hook`] for team `t` (its leader's controller; nothing for a team without one).
    pub fn ai_hook_team(&mut self, t: TeamId, h: AiHook) {
        if let Some(p) = self.team_get_leader_id(t) {
            self.ai_hook(p, h);
        }
    }

    /// C++ `CvPlayerAI::AI_getAttitude(ePlayer, bForced)`: the `bForced` overrides are rules
    /// (a teammate, or the master of our non-capitulated vassal team, is FRIENDLY; anything
    /// involving the barbarians is FURIOUS); otherwise the controller's attitude.
    pub fn player_ai_get_attitude(&self, p: PlayerId, towards: PlayerId, forced: bool) -> AttitudeType {
        if forced {
            let team = self.players[p].team;
            let their_team = self.players[towards].team;
            if team == their_team || (self.teams[team].vassal[their_team] && !self.teams[team].capitulated) {
                return AttitudeType::ATTITUDE_FRIENDLY;
            }
            if self.player_is_barbarian(p) || self.player_is_barbarian(towards) {
                return AttitudeType::ATTITUDE_FURIOUS;
            }
        }
        self.controller(p).attitude(self, p, towards)
    }
}

/// Controller with all-default behaviour.
#[derive(Default)]
pub struct NullController;

impl Controller for NullController {
    fn name(&self) -> &str {
        "null"
    }
}

pub type ControllerRef = Arc<dyn Controller>;

pub fn null_controller() -> ControllerRef {
    Arc::new(NullController)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::GameSetup;

    /// Answers only the AI-side questions the new hooks default to.
    struct Razes;

    impl Controller for Razes {
        fn choose_research(&self, _g: &Game, _p: PlayerId) -> Option<TechType> {
            Some(TechType(3))
        }

        fn raze_conquered_city(&self, _g: &Game, _p: PlayerId, _c: CityId) -> bool {
            true
        }
    }

    /// The P7 hooks default to the decisions they split from, so an AI (or a controller that
    /// predates them) behaves as before; the human-only popups default to "no answer" / "no".
    #[test]
    fn new_hooks_default_to_the_old_decisions() {
        let d = ffh_data::global();
        let g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 3));
        let (p, c) = (PlayerId(0), CityId(0));
        let r = Razes;
        assert_eq!(r.ai_choose_research(&g, p), Some(TechType(3)));
        assert!(r.disband_acquired_city(&g, p, c));
        let q = |can_raze: bool, gift_to: Option<PlayerId>| ConqueredCityQuestion { can_raze, gift_to, form_vassal: CaptureVassalOffer::Hidden, give_to: Vec::new(), keep_losses: KeepLosses::default() };
        assert_eq!(r.conquered_city_choice(&g, p, c, &q(true, Some(PlayerId(1)))), ConqueredCityChoice::Raze);
        assert_eq!(r.conquered_city_choice(&g, p, c, &q(false, Some(PlayerId(1)))), ConqueredCityChoice::Keep, "no raze button");
        assert!(!r.take_control(&g, p, PlayerId(1)));
        let n = NullController;
        assert_eq!(n.ai_choose_research(&g, p), None);
        assert!(!n.disband_acquired_city(&g, p, c));
        assert_eq!(n.conquered_city_choice(&g, p, c, &q(true, None)), ConqueredCityChoice::Keep);
    }
}
