//! Placeholder drawing following the three-quarter view rules (spec v3 §7):
//! sprites anchored at the feet, draw order sorted by Y, the top wall
//! showing its front face and the other walls only their top edge.
//! Weapons and bolts sit at chest height, bolts over a ground shadow.

use crate::{
    combat::{HitFlash, Hits, HurtInvulnerability, Projectile},
    data::Tuning,
    enemies::{Enemy, boss::Boss, gunner::Gunner},
    kinematics::{Position, Velocity},
    player::{AimIntent, Player},
    schedule::GameSystemSet,
    world::{
        director::SpawnWarning,
        encounter::Npc,
        exit::ExitElevator,
        pickup::WeaponPickup,
        room::{Door, Room, outward},
    },
};
use bevy::{prelude::*, sprite::Anchor};

const FLOOR: Color = Color::srgb(0.106, 0.110, 0.129);
const FLOOR_GRID: Color = Color::srgb(0.129, 0.137, 0.161);
const WALL_EDGE: Color = Color::srgb(0.227, 0.239, 0.271);
const WALL_FACE: Color = Color::srgb(0.302, 0.322, 0.357);
const MORTAL: Color = Color::srgb(0.624, 0.827, 0.561);
const RUSHER: Color = Color::srgb(0.753, 0.224, 0.169);
const GUNNER: Color = Color::srgb(0.612, 0.341, 0.659);
const BOSS: Color = Color::srgb(0.482, 0.067, 0.122);
/// The Floor Boss about to fire a ring.
const BOSS_CHARGING: Color = Color::srgb(1.0, 0.420, 0.208);
const ELEVATOR: Color = Color::srgb(0.302, 0.663, 0.796);
const SURVIVOR: Color = Color::srgb(0.839, 0.749, 0.522);
/// A survivor already dealt with.
const SURVIVOR_SPENT: Color = Color::srgb(0.420, 0.388, 0.322);
const AIM_WARNING: Color = Color::srgba(1.0, 0.2, 0.2, 0.7);
const FLASH: Color = Color::WHITE;
const WEAPON: Color = Color::srgb(0.420, 0.447, 0.494);
const LAS_BOLT: Color = Color::srgb(1.0, 0.478, 0.361);
const ENEMY_BULLET: Color = Color::srgb(1.0, 0.851, 0.302);
const SHADOW: Color = Color::srgba(0.0, 0.0, 0.0, 0.35);
const DOOR_OPEN: Color = Color::srgb(0.180, 0.310, 0.231);
const DOOR_SEALED: Color = Color::srgb(0.651, 0.180, 0.141);
const SPAWN_WARNING: Color = Color::srgba(1.0, 0.2, 0.2, 0.6);

const FLOOR_GRID_STEP: f32 = 16.0;
/// Side and bottom walls show only this much of their top edge.
const WALL_TOP_EDGE: f32 = 3.0;
const MORTAL_SIZE: Vec2 = Vec2::new(10.0, 16.0);
const ENEMY_SIZE: Vec2 = Vec2::new(12.0, 14.0);
const BOSS_SIZE: Vec2 = Vec2::new(28.0, 34.0);
/// A weapon lying on the floor, gleaming.
const PICKUP: Color = Color::srgb(0.890, 0.776, 0.408);
const PICKUP_SIZE: Vec2 = Vec2::new(12.0, 4.0);
/// Lying wounded on the floor.
const SURVIVOR_SIZE: Vec2 = Vec2::new(16.0, 6.0);
/// Times per second the player blinks while invulnerable after a hit.
const HURT_BLINK_RATE: f32 = 20.0;
/// Height above the feet where weapons are held and bolts fly.
const CHEST_HEIGHT: f32 = 9.0;
const WEAPON_SIZE: Vec2 = Vec2::new(8.0, 2.0);
const LAS_BOLT_SIZE: Vec2 = Vec2::new(6.0, 2.0);
const ENEMY_BULLET_SIZE: Vec2 = Vec2::new(3.0, 3.0);
/// The aim warning: a thin line from the gunner's chest along its locked aim.
const AIM_WARNING_SIZE: Vec2 = Vec2::new(48.0, 1.0);
const SHADOW_SIZE: Vec2 = Vec2::new(4.0, 1.0);
const SPAWN_WARNING_SIZE: Vec2 = Vec2::new(12.0, 4.0);
/// Times per second a spawn warning blinks.
const SPAWN_WARNING_BLINK_RATE: f32 = 10.0;
/// In front of or behind its holder.
const WEAPON_DEPTH: f32 = 0.0001;

const Z_FLOOR: f32 = 0.0;
const Z_FLOOR_GRID: f32 = 0.1;
const Z_WALLS: f32 = 1.0;
const Z_DOORS: f32 = 1.5;
/// On the floor, under every actor.
const Z_SPAWN_WARNINGS: f32 = 2.0;
/// Actors are drawn between these depths, lower on screen in front.
const Z_ACTORS: f32 = 10.0;
const Y_SORT_SCALE: f32 = 0.001;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            draw_new_rooms,
            draw_new_doors,
            colour_doors,
            draw_new_spawn_warnings,
            draw_new_players,
            draw_npcs,
            draw_new_pickups,
            draw_new_elevators,
            draw_new_enemies,
            draw_new_projectiles,
            sync_positions,
            blink_spawn_warnings,
            lay_elevators_on_the_floor,
            point_weapons,
            show_aim_warnings,
            flash_when_hit,
            glow_while_charging,
            blink_while_invulnerable,
        )
            .chain()
            .in_set(GameSystemSet::RenderSync),
    );
}

fn draw_new_rooms(
    rooms: Query<(Entity, &Room), Added<Room>>,
    tuning: Res<Tuning>,
    mut commands: Commands,
) {
    let wall = tuning.room.wall_thickness;
    for (entity, room) in &rooms {
        let interior = room.interior;
        let (min, max, size) = (interior.min, interior.max, interior.size());
        let rect = |color: Color, centre: Vec2, size: Vec2, z: f32| {
            (
                Sprite::from_color(color, size),
                Transform::from_translation(centre.extend(z)),
            )
        };

        let mut parts = vec![
            rect(FLOOR, interior.center(), size, Z_FLOOR),
            // Top wall: its tall front face, capped by its top edge.
            rect(
                WALL_FACE,
                Vec2::new(interior.center().x, max.y + wall / 2.0),
                Vec2::new(size.x + 2.0 * wall, wall),
                Z_WALLS,
            ),
            rect(
                WALL_EDGE,
                Vec2::new(interior.center().x, max.y + wall - 1.0),
                Vec2::new(size.x + 2.0 * wall, 2.0),
                Z_WALLS + 0.1,
            ),
            // Side and bottom walls: only their thin top edge, against the floor.
            rect(
                WALL_EDGE,
                Vec2::new(min.x - WALL_TOP_EDGE / 2.0, interior.center().y),
                Vec2::new(WALL_TOP_EDGE, size.y),
                Z_WALLS,
            ),
            rect(
                WALL_EDGE,
                Vec2::new(max.x + WALL_TOP_EDGE / 2.0, interior.center().y),
                Vec2::new(WALL_TOP_EDGE, size.y),
                Z_WALLS,
            ),
            rect(
                WALL_EDGE,
                Vec2::new(interior.center().x, min.y - WALL_TOP_EDGE / 2.0),
                Vec2::new(size.x + 2.0 * WALL_TOP_EDGE, WALL_TOP_EDGE),
                Z_WALLS,
            ),
        ];
        let mut x = min.x + FLOOR_GRID_STEP;
        while x < max.x {
            parts.push(rect(
                FLOOR_GRID,
                Vec2::new(x, interior.center().y),
                Vec2::new(1.0, size.y),
                Z_FLOOR_GRID,
            ));
            x += FLOOR_GRID_STEP;
        }
        let mut y = min.y + FLOOR_GRID_STEP;
        while y < max.y {
            parts.push(rect(
                FLOOR_GRID,
                Vec2::new(interior.center().x, y),
                Vec2::new(size.x, 1.0),
                Z_FLOOR_GRID,
            ));
            y += FLOOR_GRID_STEP;
        }

        commands
            .entity(entity)
            .insert((Transform::default(), Visibility::default()))
            .with_children(|room| {
                for part in parts {
                    room.spawn(part);
                }
            });
    }
}

/// A door is a slab across its wall, at the wall's middle: the top wall's
/// full face, the other walls' top edge.
fn draw_new_doors(
    doors: Query<(Entity, &Door, &ChildOf), Added<Door>>,
    rooms: Query<&Room>,
    tuning: Res<Tuning>,
    mut commands: Commands,
) {
    for (entity, door, holder) in &doors {
        let Ok(room) = rooms.get(holder.parent()) else {
            continue;
        };
        let out = outward(door.side);
        let thickness = if out == Vec2::Y {
            tuning.room.wall_thickness
        } else {
            WALL_TOP_EDGE
        };
        let half = room.interior.half_size();
        let centre =
            room.interior.center() + out * ((half * out).abs().max_element() + thickness / 2.0);
        let size = if out.x == 0.0 {
            Vec2::new(tuning.room.door_width, thickness)
        } else {
            Vec2::new(thickness, tuning.room.door_width)
        };
        commands.entity(entity).insert((
            Sprite::from_color(door_colour(room), size),
            Transform::from_translation(centre.extend(Z_DOORS)),
            Visibility::default(),
        ));
    }
}

fn door_colour(room: &Room) -> Color {
    if room.is_sealed() {
        DOOR_SEALED
    } else {
        DOOR_OPEN
    }
}

/// Doors turn red while their Room is sealed.
fn colour_doors(
    rooms: Query<(&Room, &Children), Changed<Room>>,
    mut doors: Query<&mut Sprite, With<Door>>,
) {
    for (room, children) in &rooms {
        for &child in children {
            if let Ok(mut sprite) = doors.get_mut(child) {
                sprite.color = door_colour(room);
            }
        }
    }
}

/// A marker on the floor where an enemy is about to appear.
fn draw_new_spawn_warnings(warnings: Query<Entity, Added<SpawnWarning>>, mut commands: Commands) {
    for entity in &warnings {
        commands.entity(entity).insert((
            Sprite::from_color(SPAWN_WARNING, SPAWN_WARNING_SIZE),
            Transform::default(),
            Visibility::default(),
        ));
    }
}

fn blink_spawn_warnings(mut warnings: Query<(&SpawnWarning, &mut Transform, &mut Visibility)>) {
    for (warning, mut transform, mut visibility) in &mut warnings {
        // Under the actors, whatever Y-sorting did.
        transform.translation.z = Z_SPAWN_WARNINGS;
        let hidden = ((warning.left() * SPAWN_WARNING_BLINK_RATE) as u32).is_multiple_of(2);
        *visibility = if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

/// NPCs dim once they have nothing more to offer.
fn draw_npcs(npcs: Query<(Entity, &Npc), Changed<Npc>>, mut commands: Commands) {
    for (entity, npc) in &npcs {
        let color = if npc.is_spent() {
            SURVIVOR_SPENT
        } else {
            SURVIVOR
        };
        commands.entity(entity).insert((
            Sprite::from_color(color, SURVIVOR_SIZE),
            Anchor::BOTTOM_CENTER,
            Transform::default(),
        ));
    }
}

fn draw_new_pickups(pickups: Query<Entity, Added<WeaponPickup>>, mut commands: Commands) {
    for entity in &pickups {
        commands.entity(entity).insert((
            Sprite::from_color(PICKUP, PICKUP_SIZE),
            Anchor::BOTTOM_CENTER,
            Transform::default(),
        ));
    }
}

/// The Exit Elevator's platform, as wide as the reach that takes it.
fn draw_new_elevators(
    elevators: Query<Entity, Added<ExitElevator>>,
    tuning: Res<Tuning>,
    mut commands: Commands,
) {
    let size = Vec2::splat(tuning.floor_boss.elevator_radius * 2.0);
    for entity in &elevators {
        commands.entity(entity).insert((
            Sprite::from_color(ELEVATOR, size),
            Transform::default(),
            Visibility::default(),
        ));
    }
}

/// The platform lies on the floor, under the player standing on it.
fn lay_elevators_on_the_floor(mut elevators: Query<&mut Transform, With<ExitElevator>>) {
    for mut transform in &mut elevators {
        // Under the actors, whatever Y-sorting did.
        transform.translation.z = Z_SPAWN_WARNINGS;
    }
}

/// The colour a sprite returns to when it stops flashing.
#[derive(Component)]
struct BaseColor(Color);

/// Points at the aim, pivoting at the chest.
#[derive(Component)]
struct WeaponSprite;

fn draw_new_players(players: Query<Entity, Added<Player>>, mut commands: Commands) {
    for entity in &players {
        commands
            .entity(entity)
            .insert((
                Sprite::from_color(MORTAL, MORTAL_SIZE),
                BaseColor(MORTAL),
                Anchor::BOTTOM_CENTER,
                Transform::default(),
            ))
            .with_child((
                WeaponSprite,
                Sprite::from_color(WEAPON, WEAPON_SIZE),
                Anchor::CENTER_LEFT,
                Transform::from_xyz(0.0, CHEST_HEIGHT, WEAPON_DEPTH),
            ));
    }
}

/// Shows a gunner's locked aim while its aim warning lasts.
#[derive(Component)]
struct AimWarningSprite;

fn draw_new_enemies(
    enemies: Query<(Entity, Has<Gunner>, Has<Boss>), Added<Enemy>>,
    mut commands: Commands,
) {
    for (entity, is_gunner, is_boss) in &enemies {
        let (color, size) = match (is_gunner, is_boss) {
            (_, true) => (BOSS, BOSS_SIZE),
            (true, false) => (GUNNER, ENEMY_SIZE),
            (false, false) => (RUSHER, ENEMY_SIZE),
        };
        let mut enemy = commands.entity(entity);
        enemy.insert((
            Sprite::from_color(color, size),
            BaseColor(color),
            Anchor::BOTTOM_CENTER,
            Transform::default(),
        ));
        if is_gunner {
            enemy.with_child((
                AimWarningSprite,
                Sprite::from_color(AIM_WARNING, AIM_WARNING_SIZE),
                Anchor::CENTER_LEFT,
                Transform::from_xyz(0.0, CHEST_HEIGHT, WEAPON_DEPTH),
                Visibility::Hidden,
            ));
        }
    }
}

fn show_aim_warnings(
    gunners: Query<&Gunner>,
    mut lines: Query<(&ChildOf, &mut Transform, &mut Visibility), With<AimWarningSprite>>,
) {
    for (holder, mut transform, mut visibility) in &mut lines {
        let Ok(gunner) = gunners.get(holder.parent()) else {
            continue;
        };
        match gunner.aim_warning() {
            Some(direction) => {
                transform.rotation = Quat::from_rotation_z(direction.to_angle());
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

fn flash_when_hit(mut actors: Query<(&HitFlash, &BaseColor, &mut Sprite)>) {
    for (flash, base, mut sprite) in &mut actors {
        sprite.color = if flash.is_active() { FLASH } else { base.0 };
    }
}

/// The Floor Boss glows before each ring, unless a hit is flashing it.
fn glow_while_charging(mut bosses: Query<(&Boss, &HitFlash, &mut Sprite)>) {
    for (boss, flash, mut sprite) in &mut bosses {
        if boss.is_charging() && !flash.is_active() {
            sprite.color = BOSS_CHARGING;
        }
    }
}

fn blink_while_invulnerable(mut players: Query<(&HurtInvulnerability, &mut Visibility)>) {
    for (invulnerability, mut visibility) in &mut players {
        let hidden = invulnerability.is_active()
            && ((invulnerability.0 * HURT_BLINK_RATE) as u32).is_multiple_of(2);
        *visibility = if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

/// A shadow on the ground, the bolt or bullet itself at chest height.
fn draw_new_projectiles(
    projectiles: Query<(Entity, &Projectile, &Velocity), Added<Projectile>>,
    mut commands: Commands,
) {
    for (entity, projectile, velocity) in &projectiles {
        let (color, size) = match projectile.hits {
            Hits::Enemies => (LAS_BOLT, LAS_BOLT_SIZE),
            Hits::Player => (ENEMY_BULLET, ENEMY_BULLET_SIZE),
        };
        commands
            .entity(entity)
            .insert((
                Sprite::from_color(SHADOW, SHADOW_SIZE),
                Transform::default(),
            ))
            .with_child((
                Sprite::from_color(color, size),
                Transform::from_xyz(0.0, CHEST_HEIGHT, 0.0)
                    .with_rotation(Quat::from_rotation_z(velocity.0.to_angle())),
            ));
    }
}

/// Held in front of the body, except when aiming up the screen.
fn point_weapons(
    players: Query<&AimIntent, With<Player>>,
    mut weapons: Query<(&ChildOf, &mut Transform), With<WeaponSprite>>,
) {
    for (holder, mut transform) in &mut weapons {
        let Ok(aim) = players.get(holder.parent()) else {
            continue;
        };
        if aim.direction == Vec2::ZERO {
            continue;
        }
        transform.rotation = Quat::from_rotation_z(aim.direction.to_angle());
        transform.translation.z = if aim.direction.y > 0.0 {
            -WEAPON_DEPTH
        } else {
            WEAPON_DEPTH
        };
    }
}

/// Feet on whole pixels; lower on screen is drawn in front.
fn sync_positions(mut actors: Query<(&Position, &mut Transform)>) {
    for (position, mut transform) in &mut actors {
        let feet = position.0.round();
        transform.translation = feet.extend(Z_ACTORS - feet.y * Y_SORT_SCALE);
    }
}
