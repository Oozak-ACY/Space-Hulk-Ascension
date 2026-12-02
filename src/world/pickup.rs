//! Weapons lying on the floor. The Start Room holds the Floor's Living Weapon
//! until the player carries it; walking over a pickup takes it, and a Living
//! Weapon attaches its quest.

use super::{
    generator::RoomKind,
    room::{RoomEntered, RoomScoped},
};
use crate::{
    combat::{Arsenal, Weapon},
    data::{Tuning, Weapons},
    kinematics::Position,
    player::{Player, controller::move_player},
    quests::AttachQuest,
    run::RunScoped,
    schedule::GameSystemSet,
};
use bevy::prelude::*;

/// A weapon lying in the Room, taken by walking over it.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct WeaponPickup {
    weapon: String,
}

impl WeaponPickup {
    /// Its weapon id.
    pub fn weapon(&self) -> &str {
        &self.weapon
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        pick_up_weapons
            .after(move_player)
            .in_set(GameSystemSet::PhysicsAndCombat),
    );
}

/// On entering the Start Room, its relic lies there unless the player
/// already carries it.
pub(super) fn place_start_relic(
    mut entered: MessageReader<RoomEntered>,
    tuning: Res<Tuning>,
    players: Query<&Arsenal, With<Player>>,
    mut commands: Commands,
) {
    let Some(entered) = entered.read().last() else {
        return;
    };
    let relic = &tuning.start_relic;
    if entered.kind != RoomKind::Start || players.iter().any(|held| held.holds(&relic.weapon)) {
        return;
    }
    commands.spawn((
        WeaponPickup {
            weapon: relic.weapon.clone(),
        },
        Position(relic.offset()),
        RoomScoped,
        RunScoped,
    ));
}

/// Walking over a weapon puts it in hand; a Living Weapon attaches its quest.
fn pick_up_weapons(
    tuning: Res<Tuning>,
    catalog: Res<Weapons>,
    pickups: Query<(Entity, &WeaponPickup, &Position)>,
    player: Option<Single<(&Position, &mut Arsenal), With<Player>>>,
    mut attach: MessageWriter<AttachQuest>,
    mut commands: Commands,
) {
    let Some(player) = player else {
        return;
    };
    let (at, mut arsenal) = player.into_inner();
    let reach = tuning.player.radius + tuning.start_relic.pickup_radius;
    for (entity, pickup, position) in &pickups {
        if position.0.distance(at.0) > reach || arsenal.holds(&pickup.weapon) {
            continue;
        }
        commands.entity(entity).despawn();
        arsenal.add(Weapon::new(pickup.weapon.clone()));
        let data = catalog
            .get(&pickup.weapon)
            .expect("weapon id in weapons.ron");
        if let Some(living) = &data.living {
            attach.write(AttachQuest {
                id: living.quest.clone(),
            });
        }
    }
}
