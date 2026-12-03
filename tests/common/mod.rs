//! Helpers that drive the headless game app the way a player would.

#![allow(dead_code)]

use bevy::{
    ecs::message::{MessageCursor, Messages},
    prelude::*,
};
use space_hulk_ascension::{
    combat::{Arsenal, DamageRequest, DamageType, FireIntent, Health, Projectile, Weapon},
    data::{Tuning, WeaponData, Weapons},
    enemies::{Enemy, SpawnEnemy, gunner::Gunner},
    headless,
    kinematics::{Position, Velocity},
    player::{AimIntent, DodgeIntent, DodgeRoll, MoveIntent, Player},
    run::{AppState, StartRun},
    world::{
        director::SpawnWarning,
        generator::{Direction, RoomKind, generate_floor},
        room::{CurrentFloor, Door, Room, outward},
    },
};
use std::collections::{HashMap, HashSet, VecDeque};

/// A headless app with a Run started from `seed`, the player in the
/// quiet Start Room.
pub fn app_in_run(seed: u64) -> App {
    let mut app = headless::app();
    start_run(&mut app, Some(seed));
    app
}

pub fn start_run(app: &mut App, seed: Option<u64>) {
    app.world_mut().write_message(StartRun { seed });
    app.update();
}

pub fn step(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

pub fn tuning(app: &App) -> Tuning {
    app.world().resource::<Tuning>().clone()
}

pub fn player(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<Player>>()
        .single(app.world())
        .expect("exactly one player")
}

pub fn player_count(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<(), With<Player>>()
        .iter(app.world())
        .count()
}

pub fn player_position(app: &mut App) -> Vec2 {
    let player = player(app);
    app.world().get::<Position>(player).unwrap().0
}

pub fn set_move_intent(app: &mut App, direction: Vec2) {
    let player = player(app);
    app.world_mut().get_mut::<MoveIntent>(player).unwrap().0 = direction;
}

pub fn set_aim_intent(app: &mut App, direction: Vec2) {
    let player = player(app);
    app.world_mut()
        .get_mut::<AimIntent>(player)
        .unwrap()
        .direction = direction;
}

/// Presses the Dodge Roll button for the next frame.
pub fn request_dodge_roll(app: &mut App) {
    let player = player(app);
    app.world_mut().get_mut::<DodgeIntent>(player).unwrap().0 = true;
}

pub fn dodge_roll_state(app: &mut App) -> DodgeRoll {
    let player = player(app);
    *app.world().get::<DodgeRoll>(player).unwrap()
}

/// Holds (or releases) the fire button.
pub fn set_fire_intent(app: &mut App, held: bool) {
    let player = player(app);
    app.world_mut().get_mut::<FireIntent>(player).unwrap().0 = held;
}

/// The weapon in the player's hand.
pub fn player_weapon(app: &mut App) -> Weapon {
    let player = player(app);
    app.world().get::<Arsenal>(player).unwrap().active().clone()
}

pub fn weapon_data(app: &App, id: &str) -> WeaponData {
    app.world()
        .resource::<Weapons>()
        .get(id)
        .expect("weapon in weapons.ron")
        .clone()
}

pub fn room_interior(app: &mut App) -> Rect {
    current_room(app).interior
}

/// The Room the player is in.
pub fn current_room(app: &mut App) -> Room {
    app.world_mut()
        .query::<&Room>()
        .single(app.world())
        .expect("exactly one room")
        .clone()
}

pub fn current_floor(app: &App) -> CurrentFloor {
    app.world().resource::<CurrentFloor>().clone()
}

/// The sides of the current Room that have a door.
pub fn doors(app: &mut App) -> HashSet<Direction> {
    app.world_mut()
        .query::<&Door>()
        .iter(app.world())
        .map(|door| door.side)
        .collect()
}

/// Walks from the Room's centre straight into the door on `side` until the
/// player is in another Room, then lets go of the controls.
pub fn walk_through_door(app: &mut App, side: Direction) {
    let from = current_floor(app).current();
    let centre = room_interior(app).center();
    set_player_position(app, centre);
    set_move_intent(app, outward(side));
    for _ in 0..600 {
        app.update();
        if current_floor(app).current() != from {
            set_move_intent(app, Vec2::ZERO);
            return;
        }
    }
    panic!("walked into the {side:?} door but never left the Room");
}

#[derive(Debug, Clone)]
pub struct SpawnWarningState {
    pub id: String,
    pub position: Vec2,
}

/// Where cultists are about to appear.
pub fn spawn_warnings(app: &mut App) -> Vec<SpawnWarningState> {
    app.world_mut()
        .query::<(&SpawnWarning, &Position)>()
        .iter(app.world())
        .map(|(warning, position)| SpawnWarningState {
            id: warning.id().to_owned(),
            position: position.0,
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct ProjectileState {
    pub entity: Entity,
    pub projectile: Projectile,
    pub position: Vec2,
    pub velocity: Vec2,
}

pub fn projectiles(app: &mut App) -> Vec<ProjectileState> {
    app.world_mut()
        .query::<(Entity, &Projectile, &Position, &Velocity)>()
        .iter(app.world())
        .map(|(entity, projectile, position, velocity)| ProjectileState {
            entity,
            projectile: projectile.clone(),
            position: position.0,
            velocity: velocity.0,
        })
        .collect()
}

pub fn only_projectile(app: &mut App) -> ProjectileState {
    let mut all = projectiles(app);
    assert_eq!(all.len(), 1, "expected exactly one projectile");
    all.remove(0)
}

/// Steps `frames` frames; returns the index of each frame that fired a shot.
pub fn step_counting_shots(app: &mut App, frames: usize) -> Vec<usize> {
    let mut seen: HashSet<Entity> = projectiles(app).iter().map(|p| p.entity).collect();
    let mut fired = Vec::new();
    for frame in 0..frames {
        app.update();
        for projectile in projectiles(app) {
            if seen.insert(projectile.entity) {
                fired.push(frame);
            }
        }
    }
    fired
}

pub const RUSHER: &str = "cultist_rusher";
pub const GUNNER: &str = "cultist_gunner";

pub fn gunner(app: &App, entity: Entity) -> Gunner {
    app.world().get::<Gunner>(entity).expect("a gunner").clone()
}

pub fn despawn(app: &mut App, entity: Entity) {
    app.world_mut().despawn(entity);
}

#[derive(Debug, Clone)]
pub struct EnemyState {
    pub entity: Entity,
    pub id: String,
    pub position: Vec2,
    pub hp: f32,
}

pub fn enemies(app: &mut App) -> Vec<EnemyState> {
    app.world_mut()
        .query::<(Entity, &Enemy, &Position, &Health)>()
        .iter(app.world())
        .map(|(entity, enemy, position, health)| EnemyState {
            entity,
            id: enemy.id().to_owned(),
            position: position.0,
            hp: health.current(),
        })
        .collect()
}

pub fn only_enemy(app: &mut App) -> EnemyState {
    let mut all = enemies(app);
    assert_eq!(all.len(), 1, "expected exactly one enemy");
    all.remove(0)
}

/// Spawns an enemy, which acts from the next frame on.
pub fn spawn_enemy(app: &mut App, id: &str, position: Vec2) -> Entity {
    app.world_mut().write_message(SpawnEnemy {
        id: id.to_owned(),
        position,
    });
    app.update();
    let spawned = enemies(app);
    spawned
        .iter()
        .find(|enemy| enemy.id == id)
        .map(|enemy| enemy.entity)
        .expect("the enemy spawned")
}

pub fn despawn_enemies(app: &mut App) {
    let all: Vec<Entity> = enemies(app).iter().map(|e| e.entity).collect();
    for entity in all {
        app.world_mut().despawn(entity);
    }
}

pub fn player_health(app: &mut App) -> Health {
    let player = player(app);
    *app.world().get::<Health>(player).unwrap()
}

pub fn set_player_position(app: &mut App, position: Vec2) {
    let player = player(app);
    app.world_mut().get_mut::<Position>(player).unwrap().0 = position;
}

/// Asks for `amount` of `damage_type` damage to `target`, applied on the next frame.
pub fn request_damage(app: &mut App, target: Entity, amount: f32, damage_type: DamageType) {
    app.world_mut().write_message(DamageRequest {
        target,
        amount,
        damage_type,
        weapon: None,
    });
}

/// Every message of type `M` written since the log was opened or last read.
pub struct MessageLog<M: Message> {
    cursor: MessageCursor<M>,
}

impl<M: Message + Clone> MessageLog<M> {
    /// Starts after the messages already written.
    pub fn open(app: &App) -> Self {
        Self {
            cursor: app.world().resource::<Messages<M>>().get_cursor_current(),
        }
    }

    pub fn read(&mut self, app: &App) -> Vec<M> {
        let messages = app.world().resource::<Messages<M>>();
        self.cursor.read(messages).cloned().collect()
    }
}

/// Seeds whose Start Room has a door to a Room of `kind`, with that door.
pub fn seeds_next_to(kind: RoomKind) -> impl Iterator<Item = (u64, Direction)> {
    let tuning = Tuning::bundled().unwrap();
    (0..).flat_map(move |seed| {
        let floor = generate_floor(seed, &tuning.floor);
        let start = floor.room(floor.start()).clone();
        Direction::ALL
            .into_iter()
            .filter(move |&side| {
                start
                    .neighbour(side)
                    .is_some_and(|id| floor.room(id).kind() == kind)
            })
            .map(move |side| (seed, side))
    })
}

/// Kills `enemy` outright, on the next frame.
pub fn kill(app: &mut App, enemy: Entity) {
    request_damage(app, enemy, 1_000.0, DamageType::Physical);
    step(app, 1);
}

/// Frames the stepped clock takes to cover `seconds`, to the nearest frame.
pub fn frames(seconds: f32) -> usize {
    (seconds / headless::FRAME.as_secs_f32()).round() as usize
}

pub fn state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}

/// The doors to walk through, in order, from the Start Room to the Boss Room.
pub fn path_to_boss(app: &App) -> Vec<Direction> {
    let floor = current_floor(app).floor().clone();
    let start = floor.start();
    let mut came_from = HashMap::new();
    let mut queue = VecDeque::from([start]);
    let boss = loop {
        let at = queue.pop_front().expect("the Boss Room is reachable");
        if floor.room(at).kind() == RoomKind::Boss {
            break at;
        }
        for side in Direction::ALL {
            if let Some(next) = floor.room(at).neighbour(side)
                && next != start
                && !came_from.contains_key(&next)
            {
                came_from.insert(next, (at, side));
                queue.push_back(next);
            }
        }
    };
    let mut path = Vec::new();
    let mut at = boss;
    while let Some(&(previous, side)) = came_from.get(&at) {
        path.push(side);
        at = previous;
    }
    path.reverse();
    path
}

/// Lets every spawn warning hatch.
pub fn wait_for_spawns(app: &mut App) {
    let warning = tuning(app).spawns.warning;
    step(app, frames(warning) + 2);
}

/// Waits out the spawn warnings, then kills everything in the Room.
pub fn win_fight(app: &mut App) {
    wait_for_spawns(app);
    for enemy in enemies(app) {
        request_damage(app, enemy.entity, 1_000.0, DamageType::Physical);
    }
    step(app, 2);
    assert!(!current_room(app).is_sealed(), "the Room did not clear");
}

/// Walks from the Start Room to the door of the Boss Room, winning every
/// fight on the way, and steps in.
pub fn enter_boss_room(app: &mut App) {
    let path = path_to_boss(app);
    let (last, before) = path.split_last().unwrap();
    for &side in before {
        walk_through_door(app, side);
        if current_room(app).is_sealed() {
            win_fight(app);
        }
    }
    walk_through_door(app, *last);
    assert_eq!(current_room(app).kind, RoomKind::Boss);
}
