//! The Floor and its Rooms: generation, doors, sealing and clearing, the
//! director that fills fight Rooms with enemies, Encounter Room NPCs,
//! weapons lying on the floor, and the Exit Elevator behind the Floor Boss.

pub mod director;
pub mod encounter;
pub mod exit;
pub mod generator;
pub mod pickup;
pub mod room;

use bevy::prelude::*;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((
        room::plugin,
        director::plugin,
        encounter::plugin,
        pickup::plugin,
    ));
}
