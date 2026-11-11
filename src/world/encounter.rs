//! Encounter Rooms: an NPC stands in the middle; pressing E nearby opens a
//! dialogue (the Dialogue state, so gameplay waits) whose choices shift
//! Psyche and may heal. Each Encounter can be used once per Run.

use super::room::{CurrentFloor, RoomEntered, RoomScoped};
use crate::{
    combat::Health,
    data::{Encounters, Tuning},
    kinematics::Position,
    player::Player,
    psyche::ShiftPsyche,
    run::{AppState, RunScoped, StartRun},
    schedule::GameSystemSet,
    world::generator::RoomKind,
};
use bevy::prelude::*;

/// The E button was pressed. Consumed on the next frame of play.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InteractIntent(pub bool);

/// An NPC the player can talk to; its lines and choices are the
/// [`crate::data::EncounterData`] under `encounter`.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Npc {
    encounter: String,
    spent: bool,
}

impl Npc {
    /// Its encounter id.
    pub fn encounter(&self) -> &str {
        &self.encounter
    }

    /// Already dealt with: it has nothing more to offer.
    pub fn is_spent(&self) -> bool {
        self.spent
    }
}

/// The conversation in progress while in [`AppState::Dialogue`].
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Dialogue {
    npc: Entity,
    encounter: String,
}

impl Dialogue {
    /// The NPC being talked to.
    pub fn npc(&self) -> Entity {
        self.npc
    }

    /// Its encounter id.
    pub fn encounter(&self) -> &str {
        &self.encounter
    }
}

/// The player's answer to the open dialogue.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogueChoice {
    /// Takes the choice at this index of the encounter's choices.
    Pick(usize),
    /// Walks away; the NPC stays for later.
    Leave,
}

pub(crate) fn plugin(app: &mut App) {
    app.add_message::<DialogueChoice>().add_systems(
        Update,
        (
            (
                close_on_new_run,
                // A new Run in the same frame closes the dialogue unanswered.
                answer_dialogue.run_if(in_state(AppState::Dialogue)),
            )
                .chain()
                .after(crate::run::start_run)
                .in_set(GameSystemSet::InputAndIntent),
            open_dialogue.in_set(GameSystemSet::PhysicsAndCombat),
        ),
    );
}

/// On entering an Encounter Room, its NPC stands in the middle.
pub(super) fn place_npcs(
    mut entered: MessageReader<RoomEntered>,
    tuning: Res<Tuning>,
    floor: If<Res<'_, CurrentFloor>>,
    mut commands: Commands,
) {
    let Some(entered) = entered.read().last() else {
        return;
    };
    if entered.kind != RoomKind::Encounter {
        return;
    }
    commands.spawn((
        Npc {
            encounter: tuning.encounters.npc.clone(),
            spent: floor.is_encounter_spent(entered.room),
        },
        Position(Vec2::ZERO),
        RoomScoped,
        RunScoped,
    ));
}

/// E within reach of an NPC with something to offer starts talking to it.
/// A press while paused is dropped, so unpausing never opens a dialogue.
fn open_dialogue(
    time: Res<Time<Virtual>>,
    tuning: Res<Tuning>,
    player: Single<(&Position, &mut InteractIntent), With<Player>>,
    npcs: Query<(Entity, &Npc, &Position)>,
    mut state: ResMut<NextState<AppState>>,
    mut commands: Commands,
) {
    let (at, mut intent) = player.into_inner();
    if !std::mem::take(&mut intent.0) || time.is_paused() {
        return;
    }
    let range = tuning.encounters.interact_range;
    let nearest = npcs
        .iter()
        .filter(|(_, npc, position)| !npc.spent && position.0.distance(at.0) <= range)
        .min_by(|(_, _, a), (_, _, b)| a.0.distance(at.0).total_cmp(&b.0.distance(at.0)));
    if let Some((npc, data, _)) = nearest {
        commands.insert_resource(Dialogue {
            npc,
            encounter: data.encounter.clone(),
        });
        state.set(AppState::Dialogue);
    }
}

/// A pick shifts Psyche, heals, and spends the NPC; either answer ends the
/// dialogue and play resumes.
#[allow(clippy::too_many_arguments)]
fn answer_dialogue(
    mut choices: MessageReader<DialogueChoice>,
    dialogue: Option<Res<Dialogue>>,
    catalog: Res<Encounters>,
    mut floor: ResMut<CurrentFloor>,
    mut npcs: Query<&mut Npc>,
    mut player: Single<(&mut Health, &mut InteractIntent), With<Player>>,
    mut shifts: MessageWriter<ShiftPsyche>,
    mut state: ResMut<NextState<AppState>>,
    mut commands: Commands,
) {
    // Read even when there is nothing to answer, so a stale answer never
    // reaches a later dialogue.
    let Some(&choice) = choices.read().last() else {
        return;
    };
    let Some(dialogue) = dialogue else {
        return;
    };
    let encounter = catalog
        .get(&dialogue.encounter)
        .expect("encounter id in encounters.ron");
    match choice {
        DialogueChoice::Pick(index) => {
            let Some(picked) = encounter.choices.get(index) else {
                return;
            };
            shifts.write(ShiftPsyche {
                amount: picked.psyche,
            });
            player.0.heal(picked.heal);
            if let Ok(mut npc) = npcs.get_mut(dialogue.npc) {
                npc.spent = true;
            }
            let room = floor.current();
            floor.spend_encounter(room);
        }
        DialogueChoice::Leave => {}
    }
    // An E pressed during the dialogue must not reopen it.
    player.1.0 = false;
    commands.remove_resource::<Dialogue>();
    state.set(AppState::InGame);
}

fn close_on_new_run(mut requests: MessageReader<StartRun>, mut commands: Commands) {
    if requests.read().last().is_some() {
        commands.remove_resource::<Dialogue>();
    }
}
