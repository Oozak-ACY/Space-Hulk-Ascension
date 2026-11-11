//! Psyche: one clamped scalar, changed only through shift requests, read as
//! a Psyche State from data-defined brackets. Allegiance follows the Psyche
//! State unless something locks it.

mod common;

use common::*;
use space_hulk_ascension::{
    allegiance::{Allegiance, LockAllegiance, Side, UnlockAllegiance},
    psyche::{Psyche, PsycheShifted, PsycheState, ShiftPsyche},
};

fn psyche(app: &bevy::prelude::App) -> Psyche {
    app.world().resource::<Psyche>().clone()
}

fn allegiance(app: &bevy::prelude::App) -> Allegiance {
    app.world().resource::<Allegiance>().clone()
}

fn shift(app: &mut bevy::prelude::App, amount: i32) {
    app.world_mut().write_message(ShiftPsyche { amount });
    step(app, 1);
}

#[test]
fn a_run_starts_lucid_and_unaligned_at_zero() {
    let app = app_in_run(1);
    let psyche = psyche(&app);
    assert_eq!(psyche.value(), 0);
    assert_eq!(psyche.state(), PsycheState::Lucid);
    assert_eq!(allegiance(&app).side(), Side::Unaligned);
    assert!(!allegiance(&app).is_locked());
}

#[test]
fn a_shift_moves_psyche_and_announces_before_and_after() {
    let mut app = app_in_run(1);
    let mut shifted = MessageLog::<PsycheShifted>::open(&app);

    shift(&mut app, 12);
    shift(&mut app, -30);
    assert_eq!(psyche(&app).value(), -18);
    assert_eq!(
        shifted.read(&app),
        vec![
            PsycheShifted { from: 0, to: 12 },
            PsycheShifted { from: 12, to: -18 },
        ]
    );
}

#[test]
fn psyche_stays_within_its_limits() {
    let mut app = app_in_run(1);
    let t = tuning(&app).psyche;
    let mut shifted = MessageLog::<PsycheShifted>::open(&app);

    shift(&mut app, 500);
    assert_eq!(psyche(&app).value(), t.max);
    assert_eq!(
        shifted.read(&app),
        vec![PsycheShifted { from: 0, to: t.max }]
    );
    shift(&mut app, 1);
    assert_eq!(psyche(&app).value(), t.max);
    assert!(
        shifted.read(&app).is_empty(),
        "a shift that changes nothing announces nothing"
    );
    shift(&mut app, -1_000);
    assert_eq!(psyche(&app).value(), t.min);
    assert_eq!(
        shifted.read(&app),
        vec![PsycheShifted {
            from: t.max,
            to: t.min,
        }]
    );
}

#[test]
fn the_psyche_state_follows_the_brackets_even_across_several_at_once() {
    use PsycheState::*;
    // Each value is reached in one shift from 0, jumping brackets on the way.
    for (value, state) in [
        (100, Sanctified),
        (85, Sanctified),
        (84, Epiphany),
        (50, Epiphany),
        (49, Zealous),
        (20, Zealous),
        (19, Lucid),
        (-19, Lucid),
        (-20, Fractured),
        (-49, Fractured),
        (-50, Abyssal),
        (-84, Abyssal),
        (-85, Possessed),
        (-100, Possessed),
    ] {
        let mut app = app_in_run(1);
        shift(&mut app, value);
        assert_eq!(psyche(&app).state(), state, "at {value}");
    }

    // And straight back down from the top to the bottom.
    let mut app = app_in_run(1);
    shift(&mut app, 100);
    shift(&mut app, -200);
    assert_eq!(psyche(&app).state(), Possessed);
}

#[test]
fn allegiance_follows_the_psyche_state() {
    let mut app = app_in_run(1);
    let follows = tuning(&app).allegiance.follows;

    for amount in [90, -40, -40, -40, 60] {
        shift(&mut app, amount);
        let state = psyche(&app).state();
        assert_eq!(allegiance(&app).side(), follows[&state], "{state:?}");
    }
    let mut app = app_in_run(1);
    shift(&mut app, -60);
    assert_eq!(allegiance(&app).side(), Side::Chaos);
    shift(&mut app, 90);
    assert_eq!(allegiance(&app).side(), Side::Imperium);
}

#[test]
fn a_locked_allegiance_ignores_psyche_until_unlocked() {
    let mut app = app_in_run(1);
    app.world_mut().write_message(LockAllegiance {
        side: Side::Chaos,
        by: "HereticAstartes".into(),
    });
    step(&mut app, 1);
    assert_eq!(allegiance(&app).side(), Side::Chaos);
    assert_eq!(allegiance(&app).locked_by(), Some("HereticAstartes"));

    shift(&mut app, 90);
    assert_eq!(
        allegiance(&app).side(),
        Side::Chaos,
        "followed Psyche while locked"
    );

    app.world_mut().write_message(UnlockAllegiance);
    step(&mut app, 1);
    assert!(!allegiance(&app).is_locked());
    assert_eq!(allegiance(&app).side(), Side::Imperium);
}

#[test]
fn a_new_run_resets_psyche_and_allegiance() {
    let mut app = app_in_run(1);
    shift(&mut app, -90);
    app.world_mut().write_message(LockAllegiance {
        side: Side::Chaos,
        by: "test".into(),
    });
    step(&mut app, 1);

    start_run(&mut app, Some(2));
    assert_eq!(psyche(&app).value(), 0);
    assert_eq!(psyche(&app).state(), PsycheState::Lucid);
    assert_eq!(allegiance(&app).side(), Side::Unaligned);
    assert!(!allegiance(&app).is_locked());
}
