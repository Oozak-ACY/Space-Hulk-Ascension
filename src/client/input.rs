//! Keyboard and mouse → intents and requests. Key codes are physical
//! positions, so WASD on QWERTY is ZQSD on AZERTY.

use super::camera::{ScreenCamera, WorldCamera, cursor_to_world};
use crate::{
    combat::{FireIntent, ReloadIntent, SwitchIntent, WeaponSwitch},
    kinematics::Position,
    pause::PauseRequest,
    player::{AimIntent, DodgeIntent, MoveIntent, Player},
    run::{AppState, StartRun},
    schedule::GameSystemSet,
    world::encounter::{DialogueChoice, InteractIntent},
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    window::{PrimaryWindow, WindowFocused},
};

const UP: [KeyCode; 2] = [KeyCode::KeyW, KeyCode::ArrowUp];
const DOWN: [KeyCode; 2] = [KeyCode::KeyS, KeyCode::ArrowDown];
const LEFT: [KeyCode; 2] = [KeyCode::KeyA, KeyCode::ArrowLeft];
const RIGHT: [KeyCode; 2] = [KeyCode::KeyD, KeyCode::ArrowRight];
const PAUSE: [KeyCode; 2] = [KeyCode::KeyP, KeyCode::Escape];
const DODGE_ROLL_KEY: KeyCode = KeyCode::Space;
const DODGE_ROLL_BUTTON: MouseButton = MouseButton::Right;
const FIRE_BUTTON: MouseButton = MouseButton::Left;
const NEW_RUN: KeyCode = KeyCode::Enter;
/// Talks to an NPC; in a dialogue, walks away.
const INTERACT: KeyCode = KeyCode::KeyE;
const RELOAD: KeyCode = KeyCode::KeyR;
/// Puts the weapon in slot 1, 2… in hand. Physical keys: the top row.
const WEAPON_SLOTS: [KeyCode; 2] = [KeyCode::Digit1, KeyCode::Digit2];
/// Trackpad scrolling switches one weapon per this many pixels.
const SCROLL_PIXELS_PER_SWITCH: f32 = 40.0;
/// Picks a dialogue's first, second… choice. Physical keys: the top row.
const CHOICES: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            write_move_intent,
            write_aim_intent,
            write_dodge_intent,
            write_fire_intent,
            request_pause,
            request_new_run.run_if(run_is_over),
            write_interact_intent.run_if(in_state(AppState::InGame)),
            write_switch_intent.run_if(in_state(AppState::InGame)),
            write_reload_intent.run_if(in_state(AppState::InGame)),
            answer_dialogue.run_if(in_state(AppState::Dialogue)),
        )
            .in_set(GameSystemSet::InputAndIntent),
    );
}

fn write_move_intent(keys: Res<ButtonInput<KeyCode>>, mut intents: Query<&mut MoveIntent>) {
    let axis = |negative, positive| {
        keys.any_pressed(positive) as i8 as f32 - keys.any_pressed(negative) as i8 as f32
    };
    let direction = Vec2::new(axis(LEFT, RIGHT), axis(DOWN, UP)).normalize_or_zero();
    for mut intent in &mut intents {
        intent.0 = direction;
    }
}

/// Aims at the cursor; keeps the last aim while the cursor is off the canvas.
fn write_aim_intent(
    window: Single<&Window, With<PrimaryWindow>>,
    screen_camera: Single<(&Camera, &GlobalTransform), With<ScreenCamera>>,
    world_camera: Single<&Transform, With<WorldCamera>>,
    mut players: Query<(&Position, &mut AimIntent), With<Player>>,
) {
    let Some(target) = window
        .cursor_position()
        .and_then(|cursor| cursor_to_world(cursor, *screen_camera, &world_camera))
    else {
        return;
    };
    for (position, mut aim) in &mut players {
        aim.direction = target - position.0;
    }
}

/// Only sets the intent: gameplay clears it once read.
fn write_dodge_intent(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut intents: Query<&mut DodgeIntent>,
) {
    if keys.just_pressed(DODGE_ROLL_KEY) || buttons.just_pressed(DODGE_ROLL_BUTTON) {
        for mut intent in &mut intents {
            intent.0 = true;
        }
    }
}

/// Held: firing continues for as long as the button is down.
fn write_fire_intent(buttons: Res<ButtonInput<MouseButton>>, mut intents: Query<&mut FireIntent>) {
    let held = buttons.pressed(FIRE_BUTTON);
    for mut intent in &mut intents {
        intent.0 = held;
    }
}

fn request_pause(
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: MessageReader<WindowFocused>,
    mut pause: MessageWriter<PauseRequest>,
) {
    if keys.any_just_pressed(PAUSE) {
        pause.write(PauseRequest::Toggle);
    }
    if focus.read().any(|change| !change.focused) {
        pause.write(PauseRequest::Pause);
    }
}

/// The Run ended, in Game over or Slice complete.
fn run_is_over(state: Res<State<AppState>>) -> bool {
    matches!(state.get(), AppState::GameOver | AppState::SliceComplete)
}

fn request_new_run(keys: Res<ButtonInput<KeyCode>>, mut start_run: MessageWriter<StartRun>) {
    if keys.just_pressed(NEW_RUN) {
        start_run.write(StartRun { seed: None });
    }
}

/// Only sets the intent: gameplay clears it once read.
fn write_interact_intent(keys: Res<ButtonInput<KeyCode>>, mut intents: Query<&mut InteractIntent>) {
    if keys.just_pressed(INTERACT) {
        for mut intent in &mut intents {
            intent.0 = true;
        }
    }
}

fn answer_dialogue(keys: Res<ButtonInput<KeyCode>>, mut choices: MessageWriter<DialogueChoice>) {
    if let Some(index) = CHOICES.iter().position(|&key| keys.just_pressed(key)) {
        choices.write(DialogueChoice::Pick(index));
    } else if keys.just_pressed(INTERACT) {
        choices.write(DialogueChoice::Leave);
    }
}

/// 1/2 pick a slot; each wheel notch (or so many pixels of trackpad
/// scrolling) steps through them. Gameplay clears it once read.
fn write_switch_intent(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    mut pixels: Local<f32>,
    mut intents: Query<&mut SwitchIntent>,
) {
    let mut steps = 0.0;
    for scroll in wheel.read() {
        match scroll.unit {
            MouseScrollUnit::Line => steps += scroll.y.signum(),
            MouseScrollUnit::Pixel => {
                *pixels += scroll.y;
                let whole = (*pixels / SCROLL_PIXELS_PER_SWITCH).trunc();
                *pixels -= whole * SCROLL_PIXELS_PER_SWITCH;
                steps += whole;
            }
        }
    }
    let switch = if let Some(slot) = WEAPON_SLOTS.iter().position(|&key| keys.just_pressed(key)) {
        WeaponSwitch::Slot(slot)
    } else if steps > 0.0 {
        WeaponSwitch::Previous
    } else if steps < 0.0 {
        WeaponSwitch::Next
    } else {
        return;
    };
    for mut intent in &mut intents {
        intent.0 = Some(switch);
    }
}

/// Only sets the intent: gameplay clears it once read.
fn write_reload_intent(keys: Res<ButtonInput<KeyCode>>, mut intents: Query<&mut ReloadIntent>) {
    if keys.just_pressed(RELOAD) {
        for mut intent in &mut intents {
            intent.0 = true;
        }
    }
}
