//! Marches: a map planned before it is drawn (docs/MAPGEN.md, "Marches").
//!
//! The layout stage ([`layout`]) decides who is next to whom, in the units the rules use (how far
//! supply reaches past a border, how far ships range from a port, how large a named sea is), and
//! only then draws the terrain to fit. The map script (this file) carries a layout into the game.

pub mod layout;
