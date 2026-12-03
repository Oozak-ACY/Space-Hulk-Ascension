//! Enemies: spawning them, moving them, and how each kind fights.

pub mod boss;
pub mod contact;
pub mod gunner;

use crate::{
    combat::{Health, HitFlash, Hits, ShotRequest},
    data::{BulletData, Enemies, EnemyBehaviour, Tuning},
    kinematics::{Position, Velocity},
    run::RunScoped,
    schedule::GameSystemSet,
    world::room::Room,
    world::room::RoomScoped,
};
use bevy::prelude::*;

/// An enemy; its stats are the [`crate::data::EnemyData`] under `id`.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Enemy {
    id: String,
}

impl Enemy {
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Speed from being shot or from recoil, px/s, on top of the enemy's own
/// movement; decays over time.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Knockback(pub Vec2);

/// Puts an enemy of type `id` at `position`.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct SpawnEnemy {
    pub id: String,
    pub position: Vec2,
}

/// Rolls where enemies appear; reseeded from the Run seed so a Run replays exactly.
#[derive(Resource, Debug)]
pub struct SpawnRng(pub fastrand::Rng);

impl Default for SpawnRng {
    fn default() -> Self {
        Self(fastrand::Rng::with_seed(0))
    }
}

/// Rolls enemies' choices (when a gunner switches strafing direction…);
/// reseeded from the Run seed so a Run replays exactly.
#[derive(Resource, Debug)]
pub struct AiRng(pub fastrand::Rng);

impl Default for AiRng {
    fn default() -> Self {
        Self(fastrand::Rng::with_seed(0))
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_message::<SpawnEnemy>()
        .init_resource::<SpawnRng>()
        .init_resource::<AiRng>()
        .add_systems(
            Update,
            (
                spawn_enemies.in_set(GameSystemSet::InputAndIntent),
                (
                    contact::chase,
                    gunner::steer,
                    move_enemies,
                    separate_enemies,
                    contact::touch,
                    gunner::shoot,
                    boss::fire_rings,
                )
                    .chain()
                    .in_set(GameSystemSet::PhysicsAndCombat),
            ),
        );
}

fn spawn_enemies(
    mut requests: MessageReader<SpawnEnemy>,
    catalog: Res<Enemies>,
    mut rng: ResMut<AiRng>,
    mut commands: Commands,
) {
    for request in requests.read() {
        spawn(
            &mut commands,
            &catalog,
            &mut rng.0,
            &request.id,
            request.position,
        );
    }
}

/// Puts an active enemy of type `id` at `position`.
pub(crate) fn spawn(
    commands: &mut Commands,
    catalog: &Enemies,
    rng: &mut fastrand::Rng,
    id: &str,
    position: Vec2,
) {
    let data = catalog.get(id).expect("enemy id in enemies.ron");
    let mut enemy = commands.spawn((
        Enemy { id: id.to_owned() },
        Health::new(data.max_hp),
        data.resistances.clone(),
        HitFlash::default(),
        Position(position),
        Velocity::default(),
        Knockback::default(),
        RoomScoped,
        RunScoped,
    ));
    match data.behaviour {
        EnemyBehaviour::Rusher(_) => enemy.insert(contact::ContactCooldown::default()),
        EnemyBehaviour::Gunner(gunner) => enemy.insert(gunner::Gunner::new(&gunner, rng)),
        EnemyBehaviour::Boss(boss) => {
            enemy.insert((contact::ContactCooldown::default(), boss::Boss::new(&boss)))
        }
    };
}

/// A bullet at the player, fired from `origin` along `direction` (unit length).
pub(crate) fn enemy_bullet(
    bullet: &BulletData,
    shooter: Entity,
    origin: Vec2,
    direction: Vec2,
) -> ShotRequest {
    ShotRequest {
        shooter,
        weapon: None,
        hits: Hits::Player,
        origin,
        direction,
        speed: bullet.speed,
        spread: 0.0,
        damage: bullet.damage,
        damage_type: bullet.damage_type,
        radius: bullet.radius,
    }
}

/// Each enemy's own velocity plus its knockback, kept inside the Room.
pub(crate) fn move_enemies(
    time: Res<Time>,
    tuning: Res<Tuning>,
    catalog: Res<Enemies>,
    room: Single<&Room>,
    mut enemies: Query<(&Enemy, &Velocity, &mut Knockback, &mut Position)>,
) {
    let dt = time.delta_secs();
    let decay = (-tuning.juice.knockback_decay * dt).exp();
    for (enemy, velocity, mut knockback, mut position) in &mut enemies {
        let data = catalog.get(&enemy.id).expect("enemy id in enemies.ron");
        position.0 += (velocity.0 + knockback.0) * dt;
        knockback.0 *= decay;
        let walkable = room.interior.inflate(-data.radius);
        position.0 = position.0.clamp(walkable.min, walkable.max);
    }
}

/// Overlapping enemies are pushed apart, each by half the overlap, so groups
/// never stack. Two on the very same spot part along X.
pub(crate) fn separate_enemies(
    catalog: Res<Enemies>,
    room: Single<&Room>,
    mut enemies: Query<(&Enemy, &mut Position)>,
) {
    let mut pairs = enemies.iter_combinations_mut();
    while let Some([(a, mut at_a), (b, mut at_b)]) = pairs.fetch_next() {
        let radius_a = catalog.get(a.id()).expect("enemy id in enemies.ron").radius;
        let radius_b = catalog.get(b.id()).expect("enemy id in enemies.ron").radius;
        let offset = at_b.0 - at_a.0;
        let overlap = radius_a + radius_b - offset.length();
        if overlap <= 0.0 {
            continue;
        }
        let apart = offset.try_normalize().unwrap_or(Vec2::X) * overlap / 2.0;
        at_a.0 = (at_a.0 - apart).clamp(room.interior.min + radius_a, room.interior.max - radius_a);
        at_b.0 = (at_b.0 + apart).clamp(room.interior.min + radius_b, room.interior.max - radius_b);
    }
}
