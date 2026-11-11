//! The Floor and its Rooms: generation, doors, sealing and clearing, the
//! director that fills fight Rooms with enemies, and Encounter Room NPCs.

pub mod director;
pub mod encounter;
pub mod generator;
pub mod room;

use bevy::prelude::*;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((room::plugin, director::plugin, encounter::plugin));
}
