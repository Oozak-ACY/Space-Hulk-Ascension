//! Rooms: one fixed screen of play each (ADR 0001). The player is always in
//! one Room of the Run's Floor, and walking into an open door moves them to
//! the neighbouring Room. A fight Room seals on entry and unlocks once
//! cleared, and a cleared Room stays cleared.

use super::{
    director::SpawnWarning,
    generator::{Direction, Floor, RoomId, RoomKind},
};
use crate::{
    combat::{Hits, Projectile},
    data::Tuning,
    enemies::Enemy,
    kinematics::{Position, Velocity},
    player::{DodgeRoll, MoveIntent, Player},
    run::RunScoped,
    schedule::GameSystemSet,
};
use bevy::prelude::*;

/// The Room the player is in. Moving to another Room replaces this entity,
/// along with its [`Door`] children.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Room {
    /// Which Room of the [`CurrentFloor`] it is.
    pub id: RoomId,
    pub kind: RoomKind,
    /// The walkable floor inside the walls, in gameplay coordinates.
    pub interior: Rect,
    sealed: bool,
}

impl Room {
    /// Its doors are locked until the fight inside is won.
    pub fn is_sealed(&self) -> bool {
        self.sealed
    }
}

/// A door in the current Room's wall, to the neighbouring Room on `side`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Door {
    /// The wall it is in.
    pub side: Direction,
}

/// Belongs to the current Room: shots, enemies, NPCs. Left behind (despawned)
/// when the player moves to another Room.
#[derive(Component, Debug, Default)]
pub struct RoomScoped;

/// The Run's Floor, which of its Rooms are cleared, which Encounters are
/// used up, and where the player is.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct CurrentFloor {
    floor: Floor,
    cleared: Vec<bool>,
    encounters_spent: Vec<bool>,
    current: RoomId,
}

impl CurrentFloor {
    /// The player starts in the Start Room; only fight Rooms need clearing.
    pub fn new(floor: Floor) -> Self {
        Self {
            cleared: floor
                .rooms()
                .iter()
                .map(|room| !holds_fight(room.kind()))
                .collect(),
            encounters_spent: vec![false; floor.rooms().len()],
            current: floor.start(),
            floor,
        }
    }

    /// The generated layout.
    pub fn floor(&self) -> &Floor {
        &self.floor
    }

    /// The Room the player is in.
    pub fn current(&self) -> RoomId {
        self.current
    }

    /// Won, or never held a fight.
    pub fn is_cleared(&self, id: RoomId) -> bool {
        self.cleared[id.0]
    }

    /// The Encounter in Room `id` was already used this Run.
    pub fn is_encounter_spent(&self, id: RoomId) -> bool {
        self.encounters_spent[id.0]
    }

    pub(crate) fn spend_encounter(&mut self, id: RoomId) {
        self.encounters_spent[id.0] = true;
    }
}

/// Whether Rooms of this kind seal and fill with enemies until cleared.
pub fn holds_fight(kind: RoomKind) -> bool {
    matches!(kind, RoomKind::Combat | RoomKind::Boss)
}

/// Unit vector out of a Room through its wall on `side`, in gameplay
/// coordinates: North is up the screen.
pub fn outward(side: Direction) -> Vec2 {
    match side {
        Direction::North => Vec2::Y,
        Direction::East => Vec2::X,
        Direction::South => Vec2::NEG_Y,
        Direction::West => Vec2::NEG_X,
    }
}

/// The player walked into a Room, at the start of the Run or through a door.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomEntered {
    pub room: RoomId,
    pub kind: RoomKind,
}

/// The last enemy of a fight Room fell: its doors unlock.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomCleared {
    pub room: RoomId,
    pub kind: RoomKind,
}

/// How close to the wall, px, the player counts as walking into it; clamping
/// at the wall puts them exactly on it.
const AT_WALL: f32 = 1e-3;

pub(crate) fn plugin(app: &mut App) {
    app.add_message::<RoomEntered>()
        .add_message::<RoomCleared>()
        .add_systems(
            Update,
            (
                walk_through_doors,
                super::director::fill_sealed_rooms,
                super::encounter::place_npcs,
                super::pickup::place_start_relic,
                clear_rooms,
                (
                    super::exit::place_exit_elevator,
                    super::exit::take_exit_elevator,
                )
                    .chain()
                    .run_if(super::exit::player_alive),
            )
                .chain()
                .in_set(GameSystemSet::WorldReaction),
        );
}

/// Spawns the Room `id` of `floor` with its doors, sealed if it holds a
/// fight not yet won.
pub(crate) fn spawn_room(
    commands: &mut Commands,
    floor: &CurrentFloor,
    id: RoomId,
    tuning: &Tuning,
) {
    let cell = floor.floor.room(id);
    commands
        .spawn((
            Room {
                id,
                kind: cell.kind(),
                interior: Rect::from_center_size(Vec2::ZERO, tuning.room.interior_size()),
                sealed: !floor.is_cleared(id),
            },
            RunScoped,
        ))
        .with_children(|room| {
            for side in Direction::ALL {
                if cell.neighbour(side).is_some() {
                    room.spawn(Door { side });
                }
            }
        });
}

/// Half the Rect's extent along the axis `direction` points along.
fn reach(rect: Rect, direction: Vec2) -> f32 {
    (rect.half_size() * direction).abs().max_element()
}

type Walker<'a> = (
    &'a mut Position,
    &'a Velocity,
    &'a MoveIntent,
    &'a DodgeRoll,
);

/// Walking or Dodge Rolling against an open door, within its width, takes
/// the player to the neighbouring Room, at the door they came through.
/// Everything [`RoomScoped`] stays behind.
#[allow(clippy::too_many_arguments)]
fn walk_through_doors(
    tuning: Res<Tuning>,
    mut floor: If<ResMut<'_, CurrentFloor>>,
    room: Single<(Entity, &Room)>,
    doors: Query<&Door>,
    player: Single<Walker, With<Player>>,
    left_behind: Query<Entity, With<RoomScoped>>,
    mut entered: MessageWriter<RoomEntered>,
    mut commands: Commands,
) {
    let (room_entity, room) = *room;
    if room.sealed {
        return;
    }
    let (mut position, velocity, intent, roll) = player.into_inner();
    let rolling = roll.is_rolling(&tuning.player.dodge_roll);
    let radius = tuning.player.radius;
    let walkable = room.interior.inflate(-radius);
    let offset = position.0 - walkable.center();
    let Some(side) = doors.iter().map(|door| door.side).find(|&side| {
        let out = outward(side);
        let along = offset.dot(out);
        let across = (offset - out * along).length();
        along >= reach(walkable, out) - AT_WALL
            && across <= tuning.room.door_width / 2.0 - radius
            // Not the dying drift of a walk that already stopped.
            && (intent.0.dot(out) > 0.0 || rolling && velocity.0.dot(out) > 0.0)
    }) else {
        return;
    };
    let next = floor
        .floor
        .room(room.id)
        .neighbour(side)
        .expect("a door leads to a neighbouring Room");

    commands.entity(room_entity).despawn();
    for entity in &left_behind {
        commands.entity(entity).despawn();
    }
    floor.current = next;
    spawn_room(&mut commands, &floor, next, &tuning);

    let back = outward(side.opposite());
    position.0 = room.interior.center()
        + back * (reach(room.interior, back) - radius - tuning.room.arrival_inset);
    entered.write(RoomEntered {
        room: next,
        kind: floor.floor.room(next).kind(),
    });
}

/// Enemies, and enemies about to appear.
type Fighting = Or<(With<Enemy>, With<SpawnWarning>)>;

/// A sealed Room with no enemy left, nor about to appear, is cleared: its
/// doors unlock and enemy bullets still flying vanish.
fn clear_rooms(
    mut floor: If<ResMut<'_, CurrentFloor>>,
    mut room: Single<&mut Room>,
    enemies: Query<(), Fighting>,
    projectiles: Query<(Entity, &Projectile)>,
    mut cleared: MessageWriter<RoomCleared>,
    mut commands: Commands,
) {
    if !room.sealed || !enemies.is_empty() {
        return;
    }
    room.sealed = false;
    floor.cleared[room.id.0] = true;
    for (entity, projectile) in &projectiles {
        if projectile.hits == Hits::Player {
            commands.entity(entity).despawn();
        }
    }
    cleared.write(RoomCleared {
        room: room.id,
        kind: room.kind,
    });
}
