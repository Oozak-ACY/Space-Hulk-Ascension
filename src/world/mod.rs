//! The Floor and its Rooms: generation, doors, sealing and clearing, the
//! director that fills fight Rooms with enemies, Encounter Room NPCs and
//! weapons lying on the floor.

pub mod director;
pub mod encounter;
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
