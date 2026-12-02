//! The Exit Elevator: it appears in the middle of the Boss Room once the
//! Floor Boss is beaten, and stepping into it completes the slice. Death
//! comes first: a player who fell on the frame the boss did never sees it.

use super::{
    generator::RoomKind,
    room::{CurrentFloor, Room, RoomCleared, RoomEntered, RoomScoped},
};
use crate::{
    combat::Health,
    data::Tuning,
    kinematics::Position,
    player::Player,
    run::{AppState, RunScoped},
};
use bevy::prelude::*;

/// The way off the Floor, in the cleared Boss Room.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ExitElevator;

/// Whether the player is still alive this frame: fatal damage not cancelled
/// by death interception leaves them at 0 HP, and the Run is lost.
pub(super) fn player_alive(player: Option<Single<&Health, With<Player>>>) -> bool {
    player.is_some_and(|health| !health.is_dead())
}

/// Beating the Floor Boss, or walking back into its cleared Room, puts the
/// Exit Elevator in the middle of it.
pub(super) fn place_exit_elevator(
    mut entered: MessageReader<RoomEntered>,
    mut cleared: MessageReader<RoomCleared>,
    floor: If<Res<'_, CurrentFloor>>,
    room: Single<&Room>,
    elevators: Query<(), With<ExitElevator>>,
    mut commands: Commands,
) {
    let boss_entered_cleared = entered
        .read()
        .any(|entered| entered.kind == RoomKind::Boss && floor.is_cleared(entered.room));
    let boss_beaten = cleared.read().any(|cleared| cleared.kind == RoomKind::Boss);
    if !(boss_entered_cleared || boss_beaten)
        || room.kind != RoomKind::Boss
        || !elevators.is_empty()
    {
        return;
    }
    commands.spawn((
        ExitElevator,
        Position(room.interior.center()),
        RoomScoped,
        RunScoped,
    ));
}

/// Stepping into the Exit Elevator completes the slice.
pub(super) fn take_exit_elevator(
    tuning: Res<Tuning>,
    player: Single<&Position, With<Player>>,
    elevators: Query<&Position, With<ExitElevator>>,
    mut state: ResMut<NextState<AppState>>,
) {
    let reach = tuning.player.radius + tuning.floor_boss.elevator_radius;
    if elevators.iter().any(|at| at.0.distance(player.0) <= reach) {
        state.set(AppState::SliceComplete);
    }
}
