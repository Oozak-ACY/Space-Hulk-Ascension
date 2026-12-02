//! The Floor Boss: chases slowly like a rusher (it carries a
//! [`super::rusher::ContactCooldown`]) and, every interval, glows for a
//! moment then fires a ring of bullets, the first aimed at the player.

use super::Enemy;
use crate::{
    combat::{Hits, ShotRequest},
    data::{BossData, Enemies, EnemyBehaviour},
    kinematics::Position,
    player::Player,
};
use bevy::prelude::*;

/// A Floor Boss's ring cycle.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Boss {
    /// Seconds until the next ring.
    until_ring: f32,
    /// Seconds before a ring that it shows the warning.
    warning: f32,
}

impl Boss {
    /// Its first ring comes one interval after it appears.
    pub(super) fn new(data: &BossData) -> Self {
        Self {
            until_ring: data.ring_interval,
            warning: data.ring_warning,
        }
    }

    /// About to fire a ring: the warning shows.
    pub fn is_charging(&self) -> bool {
        self.until_ring <= self.warning
    }
}

/// When its interval runs out, fires `ring_bullets` bullets evenly around
/// itself, the first straight at the player.
pub(crate) fn fire_rings(
    time: Res<Time>,
    catalog: Res<Enemies>,
    player: Single<&Position, With<Player>>,
    mut bosses: Query<(Entity, &Enemy, &Position, &mut Boss), Without<Player>>,
    mut shots: MessageWriter<ShotRequest>,
) {
    let dt = time.delta_secs();
    for (shooter, enemy, position, mut boss) in &mut bosses {
        let data = catalog.get(enemy.id()).expect("enemy id in enemies.ron");
        let EnemyBehaviour::Boss(ring) = &data.behaviour else {
            panic!("{} has a Boss component but is no boss", enemy.id());
        };
        boss.until_ring -= dt;
        if boss.until_ring > 0.0 {
            continue;
        }
        boss.until_ring += ring.ring_interval;
        // Standing on the player, it aims toward the camera.
        let aim = (player.0 - position.0)
            .try_normalize()
            .unwrap_or(Vec2::NEG_Y);
        let spacing = std::f32::consts::TAU / ring.ring_bullets as f32;
        for index in 0..ring.ring_bullets {
            shots.write(ShotRequest {
                shooter,
                weapon: None,
                hits: Hits::Player,
                origin: position.0,
                direction: Vec2::from_angle(spacing * index as f32).rotate(aim),
                speed: ring.bullet_speed,
                spread: 0.0,
                damage: ring.bullet_damage,
                damage_type: ring.bullet_damage_type,
                radius: ring.bullet_radius,
            });
        }
    }
}
