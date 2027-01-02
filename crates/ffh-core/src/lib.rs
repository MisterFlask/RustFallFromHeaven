//! FFH2 rules engine: a deterministic, rules-faithful port of the FFH2 0.41 DLL
//! (CvGame, CvPlayer, CvTeam, CvCity, CvUnit, CvPlot, CvSelectionGroup, CvMap, ...)
//! and the rules parts of its Python (spells, events, custom functions).
//!
//! See `CLAUDE.md` for porting conventions.

pub mod area;
pub mod armageddon;
pub mod army;
pub mod capitulation;
pub mod casus_belli;
pub mod governors;
pub mod city;
pub mod controller;
pub mod council;
pub mod crusade;
pub mod horde;
pub mod deal;
pub mod deck;
pub mod dominion;
pub mod defs;
pub mod engagement;
pub mod ffh;
pub mod found_value;
pub mod game;
pub mod governor;
pub mod group;
pub mod ids;
pub mod log;
pub mod mana;
pub mod map;
pub mod mapgen;
pub mod mapscript;
pub mod naval;
pub mod outposts;
pub mod path;
pub mod player;
pub mod plot;
pub mod plot_group;
pub mod raid;
pub mod raid_war;
pub mod rng;
pub mod save;
pub mod seas;
pub mod setup;
pub mod sidar;
pub mod slab;
pub mod structs;
pub mod team;
pub mod telemetry;
pub mod trade;
pub mod tribute;
#[cfg(test)]
mod test_world;
pub mod unit;
pub mod utils;
pub mod vassals;
pub mod workers;

pub use controller::{AiHook, Controller, ControllerRef, NullController};
pub use game::Game;
pub use ids::*;
pub use setup::{GameSetup, PlayerSetup, SlotStatus};
pub use ffh_data::{self as data, GameData, Idx, IdxVec};
