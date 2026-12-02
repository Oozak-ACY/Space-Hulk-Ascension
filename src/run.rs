//! Run lifecycle: a "start Run" request clears every Run-scoped entity and
//! sets up a fresh Run; death ends it in Game over, the Exit Elevator in
//! Slice complete.

use crate::{
    combat::{
        Arsenal, FireIntent, Health, HitFlash, HurtInvulnerability, ReloadIntent, ShotRng,
        SwitchIntent, Weapon,
    },
    data::Tuning,
    enemies::{AiRng, SpawnRng},
    kinematics::{Position, Velocity},
    player::{AimIntent, DodgeIntent, DodgeRoll, MoveIntent, Player},
    quests::ActiveQuests,
    schedule::GameSystemSet,
    world::{
        encounter::InteractIntent,
        generator::generate_floor,
        room::{CurrentFloor, RoomEntered, spawn_room},
    },
};
use bevy::prelude::*;

/// Starts a new Run, from `seed` when given (to reproduce a Run) or a random one.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartRun {
    pub seed: Option<u64>,
}

/// Gameplay systems run only in game.
#[derive(States, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    InGame,
    /// Talking to an NPC: gameplay waits on the player's choice.
    Dialogue,
    /// The Run ended in death; a "start Run" request begins the next one.
    GameOver,
    /// The player took the Exit Elevator: the slice is won, and a "start
    /// Run" request begins the next Run.
    SliceComplete,
}

/// How deep the current Run has reached.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depth {
    /// From 1, the Floor the player is on.
    pub floor: u32,
}

/// The seed of the current Run.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunSeed(pub u64);

/// Mixed into the Run seed so spawns, enemy choices and shot spread draw
/// different numbers.
const SPAWN_STREAM: u64 = 0x5EED_5EED_5EED_5EED;
const AI_STREAM: u64 = 0xA1A1_A1A1_A1A1_A1A1;

/// Despawned when a new Run starts.
#[derive(Component, Debug, Default)]
pub struct RunScoped;

pub(crate) fn plugin(app: &mut App) {
    app.init_state::<AppState>()
        .add_message::<StartRun>()
        .add_systems(Update, start_run.in_set(GameSystemSet::InputAndIntent));
}

/// Generates the Run's Floor from its seed and puts a fresh Mortal in
/// the middle of its Start Room.
pub(crate) fn start_run(
    mut requests: MessageReader<StartRun>,
    run_scoped: Query<Entity, With<RunScoped>>,
    tuning: Res<Tuning>,
    mut state: ResMut<NextState<AppState>>,
    mut entered: MessageWriter<RoomEntered>,
    mut commands: Commands,
) {
    let Some(request) = requests.read().last() else {
        return;
    };
    state.set(AppState::InGame);
    commands.insert_resource(Depth { floor: 1 });
    for entity in &run_scoped {
        commands.entity(entity).despawn();
    }
    let seed = request.seed.unwrap_or_else(|| fastrand::u64(..));
    commands.insert_resource(RunSeed(seed));
    commands.insert_resource(ShotRng(fastrand::Rng::with_seed(seed)));
    commands.insert_resource(SpawnRng(fastrand::Rng::with_seed(seed ^ SPAWN_STREAM)));
    commands.insert_resource(AiRng(fastrand::Rng::with_seed(seed ^ AI_STREAM)));

    let floor = CurrentFloor::new(generate_floor(seed, &tuning.floor));
    let start = floor.current();
    spawn_room(&mut commands, &floor, start, &tuning);
    entered.write(RoomEntered {
        room: start,
        kind: floor.floor().room(start).kind(),
    });
    commands.insert_resource(floor);
    commands.spawn((
        Player,
        MoveIntent::default(),
        AimIntent::default(),
        DodgeIntent::default(),
        InteractIntent::default(),
        DodgeRoll::default(),
        (
            FireIntent::default(),
            SwitchIntent::default(),
            ReloadIntent::default(),
            Arsenal::new(Weapon::new(tuning.player.starting_weapon.clone())),
        ),
        ActiveQuests::default(),
        Health::new(tuning.player.max_hp),
        tuning.player.resistances.clone(),
        HurtInvulnerability::default(),
        HitFlash::default(),
        Position(Vec2::ZERO),
        Velocity::default(),
        RunScoped,
    ));
}
