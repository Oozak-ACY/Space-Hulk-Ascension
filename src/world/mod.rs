//! The Floor and its Rooms: generation, doors, sealing and clearing, and
//! the director that fills fight Rooms with enemies.

pub mod director;
pub mod generator;
pub mod room;

use bevy::prelude::*;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((room::plugin, director::plugin));
}
