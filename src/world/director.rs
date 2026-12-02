//! The director fills a sealed Room with enemies: it picks their types by
//! spawn weight, places them away from the player, and shows a spawn warning
//! where each will appear before it becomes active.

use super::{
    generator::RoomKind,
    room::{Room, RoomEntered, RoomScoped},
};
use crate::{
    allegiance::Allegiance,
    data::{Enemies, EnemyData, Tuning},
    enemies::{self, AiRng, SpawnRng},
    kinematics::Position,
    player::Player,
    run::RunScoped,
    schedule::GameSystemSet,
};
use bevy::prelude::*;

/// An enemy of type `id` about to appear here. Bullets and enemies ignore it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct SpawnWarning {
    id: String,
    /// Seconds until the enemy appears.
    left: f32,
}

impl SpawnWarning {
    /// The enemy id it warns of.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Seconds until the enemy appears.
    pub fn left(&self) -> f32 {
        self.left
    }
}

/// Tries at a spot far enough from the player before settling for the farthest.
const SPAWN_TRIES: usize = 40;

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        hatch_spawn_warnings.in_set(GameSystemSet::PhysicsAndCombat),
    );
}

/// On entering a sealed Room, rolls how many enemies it holds and which —
/// among the types hostile to the player's Allegiance, by spawn weight —
/// and warns where each will appear. A Boss Room holds the Floor Boss
/// alone, whatever the player's Allegiance: it always guards the exit.
#[allow(clippy::too_many_arguments)]
pub(super) fn fill_sealed_rooms(
    mut entered: MessageReader<RoomEntered>,
    tuning: Res<Tuning>,
    catalog: Res<Enemies>,
    allegiance: Res<Allegiance>,
    mut rng: ResMut<SpawnRng>,
    room: Single<&Room>,
    player: Single<&Position, With<Player>>,
    mut commands: Commands,
) {
    if entered.read().last().is_none() || !room.is_sealed() {
        return;
    }
    let spawns = &tuning.spawns;
    if room.kind == RoomKind::Boss {
        let id = &tuning.floor_boss.enemy;
        let data = catalog.get(id).expect("floor boss id in enemies.ron");
        let at = place(
            &mut rng.0,
            room.interior.inflate(-data.radius),
            player.0,
            spawns.min_distance,
        );
        warn_of(&mut commands, id, at, spawns.warning);
        return;
    }
    // Sorted, so a seed replays whatever the catalog's map order.
    let mut pool: Vec<(&str, &EnemyData)> = catalog
        .iter()
        .filter(|(_, data)| {
            data.spawn_weight > 0.0
                && tuning
                    .allegiance
                    .is_hostile(data.faction, allegiance.side())
        })
        .collect();
    pool.sort_by_key(|(id, _)| *id);
    // With no enemy to send, the Room clears at once instead of soft-locking.
    let Some(&fallback) = pool.last() else {
        return;
    };
    let total: f32 = pool.iter().map(|(_, data)| data.spawn_weight).sum();
    let count = rng
        .0
        .u32(spawns.min_enemies as u32..=spawns.max_enemies as u32);
    for _ in 0..count {
        let mut roll = rng.0.f32() * total;
        let (id, data) = pool
            .iter()
            .copied()
            .find(|(_, data)| {
                roll -= data.spawn_weight;
                roll < 0.0
            })
            .unwrap_or(fallback);
        let at = place(
            &mut rng.0,
            room.interior.inflate(-data.radius),
            player.0,
            spawns.min_distance,
        );
        warn_of(&mut commands, id, at, spawns.warning);
    }
}

/// An enemy of type `id` will appear at `at` in `warning` seconds.
fn warn_of(commands: &mut Commands, id: &str, at: Vec2, warning: f32) {
    commands.spawn((
        SpawnWarning {
            id: id.to_owned(),
            left: warning,
        },
        Position(at),
        RoomScoped,
        RunScoped,
    ));
}

/// A random spot in `walkable` at least `min_distance` from `player`, or
/// the farthest one tried.
fn place(rng: &mut fastrand::Rng, walkable: Rect, player: Vec2, min_distance: f32) -> Vec2 {
    let mut best = walkable.center();
    for _ in 0..SPAWN_TRIES {
        let candidate = walkable.min + Vec2::new(rng.f32(), rng.f32()) * walkable.size();
        if candidate.distance(player) > best.distance(player) {
            best = candidate;
        }
        if best.distance(player) >= min_distance {
            break;
        }
    }
    best
}

/// Once its warning runs out, the enemy appears in its place.
fn hatch_spawn_warnings(
    time: Res<Time>,
    catalog: Res<Enemies>,
    mut rng: ResMut<AiRng>,
    mut warnings: Query<(Entity, &mut SpawnWarning, &Position)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut warning, position) in &mut warnings {
        warning.left -= dt;
        if warning.left > 0.0 {
            continue;
        }
        commands.entity(entity).despawn();
        enemies::spawn(&mut commands, &catalog, &mut rng.0, &warning.id, position.0);
    }
}
