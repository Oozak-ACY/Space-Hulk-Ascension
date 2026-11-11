//! Allegiance: which side the player is on, and so which factions hunt them
//! (ADR 0002). It follows the Psyche State through the mapping in
//! `tuning.ron` unless an event locks it; only Penance unlocks it.

use crate::{
    data::Tuning,
    psyche::{Psyche, apply_shifts},
    run::StartRun,
    schedule::GameSystemSet,
};
use bevy::prelude::*;
use serde::Deserialize;

/// The side an Allegiance takes; which Factions it fights comes from data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Side {
    Imperium,
    Unaligned,
    Chaos,
}

/// Who an enemy fights for; hostility to each [`Side`] lives in `tuning.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Faction {
    Imperium,
    Chaos,
    Xenos,
}

/// The player's Allegiance for this Run.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Allegiance {
    side: Side,
    /// What locked it (e.g. "HereticAstartes"); `None` follows Psyche State.
    locked_by: Option<String>,
}

impl Allegiance {
    pub fn side(&self) -> Side {
        self.side
    }

    pub fn is_locked(&self) -> bool {
        self.locked_by.is_some()
    }

    pub fn locked_by(&self) -> Option<&str> {
        self.locked_by.as_deref()
    }
}

/// Fixes the Allegiance to `side` whatever Psyche does, until unlocked.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct LockAllegiance {
    pub side: Side,
    /// What locks it, e.g. "HereticAstartes".
    pub by: String,
}

/// Lets the Allegiance follow Psyche State again (a Penance Quest's reward).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlockAllegiance;

pub(crate) fn plugin(app: &mut App) {
    let allegiance = fresh(
        app.world().resource::<Tuning>(),
        app.world().resource::<Psyche>(),
    );
    app.insert_resource(allegiance)
        .add_message::<LockAllegiance>()
        .add_message::<UnlockAllegiance>()
        .add_systems(
            Update,
            (
                reset_on_new_run
                    .after(crate::psyche::reset_on_new_run)
                    .in_set(GameSystemSet::InputAndIntent),
                (apply_locks, follow_psyche)
                    .chain()
                    .after(apply_shifts)
                    .in_set(GameSystemSet::EventEvaluation),
            ),
        );
}

/// Unlocked, on the side the Psyche State maps to.
fn fresh(tuning: &Tuning, psyche: &Psyche) -> Allegiance {
    Allegiance {
        side: tuning.allegiance.side_for(psyche.state()),
        locked_by: None,
    }
}

fn reset_on_new_run(
    mut requests: MessageReader<StartRun>,
    tuning: Res<Tuning>,
    psyche: Res<Psyche>,
    mut allegiance: ResMut<Allegiance>,
) {
    if requests.read().last().is_some() {
        *allegiance = fresh(&tuning, &psyche);
    }
}

/// Applies this frame's unlock, then its lock: when both come at once, the
/// lock wins.
fn apply_locks(
    mut locks: MessageReader<LockAllegiance>,
    mut unlocks: MessageReader<UnlockAllegiance>,
    mut allegiance: ResMut<Allegiance>,
) {
    // A lock and an unlock in the same frame: the lock wins.
    if unlocks.read().last().is_some() {
        allegiance.locked_by = None;
    }
    if let Some(lock) = locks.read().last() {
        allegiance.side = lock.side;
        allegiance.locked_by = Some(lock.by.clone());
    }
}

fn follow_psyche(tuning: Res<Tuning>, psyche: Res<Psyche>, mut allegiance: ResMut<Allegiance>) {
    if allegiance.is_locked() {
        return;
    }
    let side = tuning.allegiance.side_for(psyche.state());
    if allegiance.side != side {
        allegiance.side = side;
    }
}
