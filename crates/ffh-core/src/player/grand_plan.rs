//! An AI player's grand plan: how it means to win ([`Route`]) and what it is doing about it now
//! ([`Step`]). The rules never read it. It is saved with the player, because a plan that is not
//! remembered is not a plan: `ffh-ai` (`grand_plan.rs`; docs/AI.md, "The grand plan") writes it.

use ffh_data::UnitType;

use crate::ids::{CityId, TeamId};

/// How a player means to win.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Route {
    /// None chosen (a human, a vassal, the barbarians, the first turns).
    #[default]
    None,
    /// Domination or conquest: one war after another.
    Domination,
    /// A lifeboat of its own: the Tower of Mastery, the Altar, the most cultured city.
    BuildLifeboat,
    /// Somebody else's lifeboat, taken once the counter is at 100.
    SeizeLifeboat,
    /// The demonic victory: no mortal holds a lifeboat at the end.
    Doom,
    /// The Elohim's: the turn limit before the counter reaches 100.
    HoldBack,
    /// The same end for the highest score beside them.
    Outlast,
}

/// What a player is doing now.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// The economy, until something better offers.
    #[default]
    BuildUp,
    /// Settling land that is still free.
    Expand,
    /// A war on [`GrandPlan::target`] with massed [`GrandPlan::unit`]: its technology, the army,
    /// the war.
    Spike,
    /// Holding what wins the game: no wars of expansion.
    Secure,
    /// Losing a war: peace first.
    Survive,
}

/// What somebody outside the AI told it to do (`ffh-play`'s `set_plan`: a language model, a script):
/// the AI plays the parts given here and decides the others itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanOrder {
    pub route: Option<Route>,
    /// Never [`Step::Survive`]. A [`Step::Spike`]'s war is the plan's own (`target`, `unit`, `goal`,
    /// `until`).
    pub step: Option<Step>,
    /// The least garrison of these cities, whatever the step (`ffh_ai::grand_plan::ordered_garrison`).
    pub garrison: Vec<(CityId, i32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrandPlan {
    pub route: Route,
    /// The game turn the route was chosen.
    pub route_since: i32,
    pub step: Step,
    /// The game turn the step began; a spike's war, the turn it was declared.
    pub since: i32,
    /// A spike ends on this turn if it has got no further.
    pub until: i32,
    /// The team a spike is for; after it, the team to make peace with.
    pub target: Option<TeamId>,
    /// The attacker a spike masses.
    pub unit: Option<UnitType>,
    /// The cities a spike's war is for.
    pub goal: i32,
    /// The spike's war has begun.
    pub at_war: bool,
    /// No new spike before this turn.
    pub rest_until: i32,
    /// The parts of the plan ordered from outside.
    pub order: PlanOrder,
    /// The turn the last order (or part of one) ended by itself, and why.
    pub order_ended: Option<(i32, String)>,
}
