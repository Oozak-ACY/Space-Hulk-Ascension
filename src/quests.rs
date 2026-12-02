//! Active Quests: objectives the player holds, defined in `quests.ron`.
//! Each frame's events advance some and fail others; when both happen to the
//! same quest in one frame, the failure wins. What completing or failing a
//! quest does is decided by its source.

use crate::{
    combat::{Arsenal, DamageTaken},
    data::{QuestData, Quests, Weapons},
    player::Player,
    psyche::{Psyche, PsycheShifted, ShiftPsyche, apply_shifts},
    schedule::GameSystemSet,
    world::room::{RoomCleared, holds_fight},
};
use bevy::prelude::*;
use serde::Deserialize;

/// Who gave a quest; decides what completing and failing it do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum QuestSource {
    /// The Living Weapon with this weapon id: it Evolves on completion and
    /// goes Dormant on failure.
    LivingWeapon(String),
}

/// What advances a quest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum QuestObjective {
    /// Each cleared Combat or Boss Room.
    ClearRooms,
}

/// Any one of a quest's fail triggers ends it in failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum QuestFailTrigger {
    /// The player took damage.
    TookDamage,
    /// Psyche went from this value or above to below it; also fails a quest
    /// attached while Psyche is already below it.
    PsycheCrossedBelow(i32),
}

/// What completing a quest gives, on top of what its source does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct QuestReward {
    /// Psyche shift on completion.
    #[serde(default)]
    pub psyche: i32,
}

/// One quest the player holds and how far along it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveQuest {
    id: String,
    progress: u32,
}

impl ActiveQuest {
    /// Its quest id in `quests.ron`.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn progress(&self) -> u32 {
        self.progress
    }
}

/// Every Active Quest the player holds, in the order they were attached.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq)]
pub struct ActiveQuests(Vec<ActiveQuest>);

impl ActiveQuests {
    pub fn quests(&self) -> &[ActiveQuest] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Gives the player the quest under `id`, unless they already hold it.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct AttachQuest {
    pub id: String,
}

/// A quest reached its target and was rewarded.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct QuestCompleted {
    pub id: String,
}

/// One of a quest's fail triggers fired; its source paid the cost.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct QuestFailed {
    pub id: String,
}

pub(crate) fn plugin(app: &mut App) {
    let quests = Quests::bundled().expect("bundled quests.ron is valid");
    app.insert_resource(quests)
        .add_message::<AttachQuest>()
        .add_message::<QuestCompleted>()
        .add_message::<QuestFailed>()
        .add_systems(
            Update,
            evaluate_quests
                .after(apply_shifts)
                .in_set(GameSystemSet::EventEvaluation),
        );
}

/// What happened this frame that quests care about.
struct FrameEvents {
    took_damage: bool,
    /// Every Psyche change, as (from, to).
    shifts: Vec<(i32, i32)>,
    rooms_cleared: u32,
    /// Psyche now, for quests attached this frame.
    psyche: i32,
}

impl FrameEvents {
    fn fails(&self, trigger: QuestFailTrigger, just_attached: bool) -> bool {
        match trigger {
            QuestFailTrigger::TookDamage => self.took_damage,
            QuestFailTrigger::PsycheCrossedBelow(threshold) => {
                (just_attached && self.psyche < threshold)
                    || self
                        .shifts
                        .iter()
                        .any(|&(from, to)| from >= threshold && to < threshold)
            }
        }
    }

    fn progress(&self, objective: QuestObjective) -> u32 {
        match objective {
            QuestObjective::ClearRooms => self.rooms_cleared,
        }
    }
}

enum Outcome {
    Failed,
    Completed,
}

type QuestHolder<'a> = (Entity, &'a mut ActiveQuests, &'a mut Arsenal);

/// Attaches new quests, then checks every held quest against this frame's
/// events: fail triggers first, so a failure beats progress made in the
/// same frame.
#[allow(clippy::too_many_arguments)]
fn evaluate_quests(
    catalog: Res<Quests>,
    weapons: Res<Weapons>,
    psyche: Res<Psyche>,
    mut attach: MessageReader<AttachQuest>,
    mut damage: MessageReader<DamageTaken>,
    mut psyche_shifts: MessageReader<PsycheShifted>,
    mut cleared: MessageReader<RoomCleared>,
    player: Option<Single<QuestHolder, With<Player>>>,
    mut completed: MessageWriter<QuestCompleted>,
    mut failed: MessageWriter<QuestFailed>,
    mut shift_psyche: MessageWriter<ShiftPsyche>,
) {
    // Read everything even with no player, so nothing stale reaches a later Run.
    let attached: Vec<String> = attach.read().map(|request| request.id.clone()).collect();
    let damaged: Vec<Entity> = damage.read().map(|taken| taken.target).collect();
    let shifts: Vec<(i32, i32)> = psyche_shifts
        .read()
        .map(|shifted| (shifted.from, shifted.to))
        .collect();
    let rooms_cleared = cleared.read().filter(|room| holds_fight(room.kind)).count() as u32;
    let Some(player) = player else {
        return;
    };
    let (entity, mut quests, mut arsenal) = player.into_inner();
    let events = FrameEvents {
        took_damage: damaged.contains(&entity),
        shifts,
        rooms_cleared,
        psyche: psyche.value(),
    };

    let first_new = quests.0.len();
    for id in attached {
        if catalog.get(&id).is_some() && !quests.0.iter().any(|quest| quest.id == id) {
            quests.0.push(ActiveQuest { id, progress: 0 });
        }
    }

    let mut index = 0;
    quests.0.retain_mut(|quest| {
        let just_attached = index >= first_new;
        index += 1;
        let data = catalog.get(&quest.id).expect("quest id in quests.ron");
        let outcome = if data
            .fail_triggers
            .iter()
            .any(|&trigger| events.fails(trigger, just_attached))
        {
            Some(Outcome::Failed)
        } else {
            quest.progress += events.progress(data.objective);
            (quest.progress >= data.target).then_some(Outcome::Completed)
        };
        match outcome {
            None => true,
            Some(Outcome::Failed) => {
                fail(data, &mut arsenal);
                failed.write(QuestFailed {
                    id: quest.id.clone(),
                });
                false
            }
            Some(Outcome::Completed) => {
                complete(data, &mut arsenal, &weapons);
                if data.reward.psyche != 0 {
                    shift_psyche.write(ShiftPsyche {
                        amount: data.reward.psyche,
                    });
                }
                completed.write(QuestCompleted {
                    id: quest.id.clone(),
                });
                false
            }
        }
    });
}

/// A Living Weapon Evolves.
fn complete(data: &QuestData, arsenal: &mut Arsenal, weapons: &Weapons) {
    match &data.source {
        QuestSource::LivingWeapon(id) => {
            let stats = weapons.get(id).expect("weapon id in weapons.ron");
            if let Some(weapon) = arsenal.get_mut(id) {
                weapon.evolve(stats);
            }
        }
    }
}

/// A Living Weapon's spirit goes Dormant. Re-offering its quest on the next
/// Floor waits for multi-Floor Runs.
fn fail(data: &QuestData, arsenal: &mut Arsenal) {
    match &data.source {
        QuestSource::LivingWeapon(id) => {
            if let Some(weapon) = arsenal.get_mut(id) {
                weapon.fall_dormant();
            }
        }
    }
}
