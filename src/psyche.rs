//! Psyche: the player's single spiritual scalar, clamped to its limits and
//! read as a Psyche State through the brackets in `tuning.ron`. Every change
//! goes through a [`ShiftPsyche`] request and is announced as [`PsycheShifted`].

use crate::{
    data::{PsycheTuning, Tuning},
    run::StartRun,
    schedule::GameSystemSet,
};
use bevy::prelude::*;
use serde::Deserialize;

/// A named bracket of Psyche, from the highest to the lowest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum PsycheState {
    Sanctified,
    Epiphany,
    Zealous,
    /// Where every Run starts.
    Lucid,
    Fractured,
    Abyssal,
    Possessed,
}

impl PsycheState {
    pub const ALL: [PsycheState; 7] = [
        Self::Sanctified,
        Self::Epiphany,
        Self::Zealous,
        Self::Lucid,
        Self::Fractured,
        Self::Abyssal,
        Self::Possessed,
    ];

    /// Its name as the HUD shows it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sanctified => "Sanctified",
            Self::Epiphany => "Epiphany",
            Self::Zealous => "Zealous",
            Self::Lucid => "Lucid",
            Self::Fractured => "Fractured",
            Self::Abyssal => "Abyssal",
            Self::Possessed => "Possessed",
        }
    }
}

/// The player's Psyche for this Run.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Psyche {
    value: i32,
    /// Lowest it can go; Augmentics will raise it toward 0.
    min_limit: i32,
    /// Highest it can go; Augmentics will lower it toward 0.
    max_limit: i32,
    /// Scales every loss of Psyche; neutral (1) until Classes change it.
    loss_multiplier: f32,
    state: PsycheState,
}

impl Psyche {
    /// A fresh Run's Psyche.
    pub fn new(tuning: &PsycheTuning) -> Self {
        Self {
            value: tuning.start,
            min_limit: tuning.min,
            max_limit: tuning.max,
            loss_multiplier: tuning.loss_multiplier,
            state: tuning.state_of(tuning.start),
        }
    }

    pub fn value(&self) -> i32 {
        self.value
    }

    pub fn state(&self) -> PsycheState {
        self.state
    }

    pub fn min_limit(&self) -> i32 {
        self.min_limit
    }

    pub fn max_limit(&self) -> i32 {
        self.max_limit
    }

    /// Moves by `amount` (losses scaled by the loss multiplier), clamped to
    /// the limits; the Psyche State follows the new value.
    fn shift(&mut self, amount: i32, tuning: &PsycheTuning) {
        let amount = if amount < 0 {
            (amount as f32 * self.loss_multiplier).round() as i32
        } else {
            amount
        };
        self.value = self
            .value
            .saturating_add(amount)
            .clamp(self.min_limit, self.max_limit);
        self.state = tuning.state_of(self.value);
    }
}

/// Asks to move Psyche by `amount`: up toward the Emperor, down toward Chaos.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShiftPsyche {
    pub amount: i32,
}

/// Psyche changed from one value to another.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsycheShifted {
    pub from: i32,
    pub to: i32,
}

pub(crate) fn plugin(app: &mut App) {
    let psyche = Psyche::new(&app.world().resource::<Tuning>().psyche);
    app.insert_resource(psyche)
        .add_message::<ShiftPsyche>()
        .add_message::<PsycheShifted>()
        .add_systems(
            Update,
            (
                reset_on_new_run.in_set(GameSystemSet::InputAndIntent),
                apply_shifts.in_set(GameSystemSet::EventEvaluation),
            ),
        );
}

pub(crate) fn reset_on_new_run(
    mut requests: MessageReader<StartRun>,
    tuning: Res<Tuning>,
    mut psyche: ResMut<Psyche>,
) {
    if requests.read().last().is_some() {
        *psyche = Psyche::new(&tuning.psyche);
    }
}

/// Applies each shift in turn, announcing the ones that changed anything.
pub(crate) fn apply_shifts(
    tuning: Res<Tuning>,
    mut requests: MessageReader<ShiftPsyche>,
    mut psyche: ResMut<Psyche>,
    mut shifted: MessageWriter<PsycheShifted>,
) {
    for request in requests.read() {
        let from = psyche.value;
        psyche.shift(request.amount, &tuning.psyche);
        if psyche.value != from {
            shifted.write(PsycheShifted {
                from,
                to: psyche.value,
            });
        }
    }
}
