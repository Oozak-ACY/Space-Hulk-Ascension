//! The HUD band and the pause, dialogue and Run end (Game over, Slice
//! complete) overlays, pinned to the world camera.

use super::camera::{HUD_HEIGHT, VIEW_HEIGHT, VIEW_WIDTH, WorldCamera};
use crate::{
    combat::{Arsenal, Health},
    data::{Encounters, Quests, Tuning, WeaponProfile, Weapons},
    player::{DodgeRoll, Player},
    psyche::Psyche,
    quests::ActiveQuests,
    run::{AppState, Depth},
    schedule::GameSystemSet,
    world::encounter::Dialogue,
};
use bevy::{prelude::*, sprite::Anchor, text::TextBounds};

const HUD_BACKGROUND: Color = Color::srgb(0.059, 0.063, 0.075);
const OVERLAY: Color = Color::srgba(0.0, 0.0, 0.0, 0.6);
const TEXT: Color = Color::srgb(0.85, 0.85, 0.85);
const TEXT_SIZE: f32 = 16.0;
/// The two-line Psyche readout at the HUD's right end, and the Active
/// Quests under the HUD at the play area's top-left.
const SMALL_TEXT_SIZE: f32 = 10.0;
const HP_TRACK: Color = Color::srgb(0.157, 0.165, 0.188);
const HP: Color = Color::srgb(0.878, 0.314, 0.314);
const HP_GAUGE_SIZE: Vec2 = Vec2::new(64.0, 4.0);
const ROLL_TRACK: Color = Color::srgb(0.157, 0.165, 0.188);
const ROLL_CHARGING: Color = Color::srgb(0.420, 0.447, 0.494);
const ROLL_READY: Color = Color::srgb(0.624, 0.827, 0.561);
const ROLL_GAUGE_SIZE: Vec2 = Vec2::new(48.0, 4.0);
const HEAT_TRACK: Color = Color::srgb(0.157, 0.165, 0.188);
const HEAT: Color = Color::srgb(1.0, 0.604, 0.235);
const OVERHEAT: Color = Color::srgb(1.0, 0.231, 0.122);
const HEAT_GAUGE_SIZE: Vec2 = Vec2::new(64.0, 4.0);
const PIP: Color = Color::srgb(0.890, 0.776, 0.408);
const PIP_SPENT: Color = Color::srgb(0.157, 0.165, 0.188);
/// The weapon name of a Living Weapon that has Evolved.
const EVOLVED: Color = Color::srgb(1.0, 0.843, 0.0);
/// The weapon name of a Living Weapon whose spirit sleeps.
const DORMANT: Color = Color::srgb(0.420, 0.447, 0.494);
/// Ammo pips share the heat gauge's place; they shrink to fit a large magazine.
const PIP_GAP: f32 = 1.0;
const HUD_MARGIN: f32 = 8.0;
/// From the HP label's left edge to the gauge's.
const HP_GAUGE_OFFSET: f32 = 24.0;
/// From the HUD's left edge to the ROLL label's.
const ROLL_OFFSET: f32 = 100.0;
/// From the ROLL label's left edge to the gauge's.
const ROLL_GAUGE_OFFSET: f32 = 44.0;
/// From the HUD's left edge to the weapon name's.
const WEAPON_OFFSET: f32 = 212.0;
/// From the weapon name's left edge to the heat gauge's.
const HEAT_GAUGE_OFFSET: f32 = 96.0;
/// Dialogue text wraps at this width, px.
const DIALOGUE_WIDTH: f32 = 400.0;
const Z_HUD: f32 = 900.0;

#[derive(Component)]
struct PauseOverlay;

#[derive(Component)]
struct RunEndOverlay;

#[derive(Component)]
struct RunEndText;

/// Empties as the player loses HP.
#[derive(Component)]
struct HpGaugeFill;

/// Fills as the Dodge Roll cooldown elapses.
#[derive(Component)]
struct RollGaugeFill;

#[derive(Component)]
struct WeaponName;

/// Fills as the weapon heats up and drains through the overheat lockout;
/// for a weapon that reloads, fills through the reload.
#[derive(Component)]
struct WeaponGaugeFill;

/// One round of the magazine in hand, by its index; hidden for a weapon that
/// overheats and while reloading.
#[derive(Component)]
struct AmmoPip(u32);

/// Each Active Quest's title and progress.
#[derive(Component)]
struct QuestReadout;

/// Psyche's value over its Psyche State's name.
#[derive(Component)]
struct PsycheReadout;

#[derive(Component)]
struct DialogueOverlay;

#[derive(Component)]
struct DialogueText;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PostStartup, spawn_hud).add_systems(
        Update,
        (
            show_pause_overlay,
            show_run_end,
            show_dialogue,
            (
                fill_hp_gauge,
                fill_roll_gauge,
                show_weapon,
                show_psyche,
                show_quests,
            )
                .in_set(GameSystemSet::RenderSync),
        ),
    );
}

fn spawn_hud(
    camera: Single<Entity, With<WorldCamera>>,
    weapons: Res<Weapons>,
    mut commands: Commands,
) {
    let largest_magazine = weapons
        .iter()
        .filter_map(|(_, data)| data.profile.magazine())
        .max()
        .unwrap_or(0);
    let view = Vec2::new(VIEW_WIDTH as f32, VIEW_HEIGHT as f32);
    let below_hud = Vec2::new(view.x, view.y - HUD_HEIGHT);
    commands
        .entity(*camera)
        .insert(Visibility::default())
        .with_children(|camera| {
            camera
                .spawn((
                    Sprite::from_color(HUD_BACKGROUND, Vec2::new(view.x, HUD_HEIGHT)),
                    Transform::from_xyz(0.0, (view.y - HUD_HEIGHT) / 2.0, Z_HUD),
                ))
                .with_children(|band| {
                    let left = -view.x / 2.0 + HUD_MARGIN;
                    band.spawn((
                        Text2d::new("HP"),
                        TextFont {
                            font_size: FontSize::Px(TEXT_SIZE),
                            ..default()
                        },
                        TextColor(TEXT),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(left, 0.0, 1.0),
                    ));
                    let hp = left + HP_GAUGE_OFFSET;
                    band.spawn((
                        Sprite::from_color(HP_TRACK, HP_GAUGE_SIZE),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(hp, 0.0, 1.0),
                    ));
                    band.spawn((
                        HpGaugeFill,
                        Sprite::from_color(HP, HP_GAUGE_SIZE),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(hp, 0.0, 2.0),
                    ));

                    let roll = left + ROLL_OFFSET;
                    band.spawn((
                        Text2d::new("ROLL"),
                        TextFont {
                            font_size: FontSize::Px(TEXT_SIZE),
                            ..default()
                        },
                        TextColor(TEXT),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(roll, 0.0, 1.0),
                    ));
                    let gauge = roll + ROLL_GAUGE_OFFSET;
                    band.spawn((
                        Sprite::from_color(ROLL_TRACK, ROLL_GAUGE_SIZE),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(gauge, 0.0, 1.0),
                    ));
                    band.spawn((
                        RollGaugeFill,
                        Sprite::from_color(ROLL_READY, ROLL_GAUGE_SIZE),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(gauge, 0.0, 2.0),
                    ));

                    let weapon = left + WEAPON_OFFSET;
                    band.spawn((
                        WeaponName,
                        Text2d::default(),
                        TextFont {
                            font_size: FontSize::Px(TEXT_SIZE),
                            ..default()
                        },
                        TextColor(TEXT),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(weapon, 0.0, 1.0),
                    ));
                    let heat = weapon + HEAT_GAUGE_OFFSET;
                    band.spawn((
                        Sprite::from_color(HEAT_TRACK, HEAT_GAUGE_SIZE),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(heat, 0.0, 1.0),
                    ));
                    band.spawn((
                        WeaponGaugeFill,
                        Sprite::from_color(HEAT, HEAT_GAUGE_SIZE),
                        Anchor::CENTER_LEFT,
                        Transform::from_xyz(heat, 0.0, 2.0).with_scale(Vec3::new(0.0, 1.0, 1.0)),
                    ));
                    for index in 0..largest_magazine {
                        band.spawn((
                            AmmoPip(index),
                            Sprite::from_color(PIP, Vec2::ONE),
                            Anchor::CENTER_LEFT,
                            Transform::from_xyz(heat, 0.0, 3.0),
                            Visibility::Hidden,
                        ));
                    }
                    band.spawn((
                        PsycheReadout,
                        Text2d::default(),
                        TextFont {
                            font_size: FontSize::Px(SMALL_TEXT_SIZE),
                            ..default()
                        },
                        TextColor(TEXT),
                        TextLayout::justify(Justify::Right),
                        Anchor::CENTER_RIGHT,
                        Transform::from_xyz(view.x / 2.0 - HUD_MARGIN, 0.0, 1.0),
                    ));
                });
            camera.spawn((
                QuestReadout,
                Text2d::default(),
                TextFont {
                    font_size: FontSize::Px(SMALL_TEXT_SIZE),
                    ..default()
                },
                TextColor(TEXT),
                Anchor::TOP_LEFT,
                Transform::from_xyz(
                    -view.x / 2.0 + HUD_MARGIN,
                    view.y / 2.0 - HUD_HEIGHT - HUD_MARGIN / 2.0,
                    Z_HUD,
                ),
            ));
            camera
                .spawn((
                    PauseOverlay,
                    Sprite::from_color(OVERLAY, below_hud),
                    Transform::from_xyz(0.0, -HUD_HEIGHT / 2.0, Z_HUD),
                    Visibility::Hidden,
                ))
                .with_child((
                    Text2d::new("PAUSED\npress P or Esc"),
                    TextFont {
                        font_size: FontSize::Px(TEXT_SIZE),
                        ..default()
                    },
                    TextColor(TEXT),
                    TextLayout::justify(Justify::Center),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                ));
            camera
                .spawn((
                    DialogueOverlay,
                    Sprite::from_color(OVERLAY, below_hud),
                    Transform::from_xyz(0.0, -HUD_HEIGHT / 2.0, Z_HUD),
                    Visibility::Hidden,
                ))
                .with_child((
                    DialogueText,
                    Text2d::default(),
                    TextFont {
                        font_size: FontSize::Px(TEXT_SIZE),
                        ..default()
                    },
                    TextColor(TEXT),
                    TextLayout::justify(Justify::Center),
                    TextBounds::new_horizontal(DIALOGUE_WIDTH),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                ));
            camera
                .spawn((
                    RunEndOverlay,
                    Sprite::from_color(OVERLAY, below_hud),
                    Transform::from_xyz(0.0, -HUD_HEIGHT / 2.0, Z_HUD),
                    Visibility::Hidden,
                ))
                .with_child((
                    RunEndText,
                    Text2d::default(),
                    TextFont {
                        font_size: FontSize::Px(TEXT_SIZE),
                        ..default()
                    },
                    TextColor(TEXT),
                    TextLayout::justify(Justify::Center),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                ));
        });
}

fn show_pause_overlay(
    time: Res<Time<Virtual>>,
    mut overlay: Single<&mut Visibility, With<PauseOverlay>>,
) {
    **overlay = if time.is_paused() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
}

/// The Run is over, by death or by the Exit Elevator: how it ended, how
/// deep it got, and how to start the next.
fn show_run_end(
    state: Res<State<AppState>>,
    depth: Option<Res<Depth>>,
    mut overlay: Single<&mut Visibility, With<RunEndOverlay>>,
    mut text: Single<&mut Text2d, With<RunEndText>>,
) {
    let headline = match state.get() {
        AppState::GameOver => Some("YOU DIED"),
        AppState::SliceComplete => Some("THE ELEVATOR DESCENDS\nslice complete"),
        AppState::InGame | AppState::Dialogue => None,
    };
    **overlay = if headline.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let (Some(headline), Some(depth)) = (headline, depth) {
        let message = format!(
            "{headline}\nreached Floor {}\npress Enter for a new Run",
            depth.floor
        );
        if text.0 != message {
            text.0 = message;
        }
    }
}

fn fill_hp_gauge(
    player: Option<Single<&Health, With<Player>>>,
    mut fill: Single<&mut Transform, With<HpGaugeFill>>,
) {
    if let Some(health) = player {
        fill.scale.x = health.fraction();
    }
}

fn fill_roll_gauge(
    tuning: Res<Tuning>,
    player: Option<Single<&DodgeRoll, With<Player>>>,
    mut fill: Single<(&mut Transform, &mut Sprite), With<RollGaugeFill>>,
) {
    let Some(roll) = player else {
        return;
    };
    let tuning = &tuning.player.dodge_roll;
    let (transform, sprite) = &mut *fill;
    transform.scale.x = roll.cooldown_progress(tuning);
    sprite.color = if roll.is_ready(tuning) {
        ROLL_READY
    } else {
        ROLL_CHARGING
    };
}

/// A HUD bar's fill: stretched along x and tinted.
type Fill<'a> = (&'a mut Transform, &'a mut Sprite);

/// The weapon in hand: its name (OVERHEAT in its place while locked out,
/// tinted once Evolved or Dormant), then its heat, its rounds left as pips,
/// or its reload progress.
fn show_weapon(
    catalog: Res<Weapons>,
    player: Option<Single<&Arsenal, With<Player>>>,
    mut name: Single<(&mut Text2d, &mut TextColor), With<WeaponName>>,
    mut fill: Single<Fill, (With<WeaponGaugeFill>, Without<AmmoPip>)>,
    mut pips: Query<(&AmmoPip, Fill, &mut Visibility), Without<WeaponGaugeFill>>,
) {
    let Some(arsenal) = player else {
        return;
    };
    let weapon = arsenal.active();
    let data = catalog.get(weapon.id()).expect("weapon id in weapons.ron");
    let overheated = weapon.is_overheated();
    let (label, colour) = if overheated {
        ("OVERHEAT".to_owned(), OVERHEAT)
    } else if weapon.is_dormant() {
        (data.name.to_uppercase(), DORMANT)
    } else if weapon.stage() > 1 {
        (data.name.to_uppercase(), EVOLVED)
    } else {
        (data.name.to_uppercase(), TEXT)
    };
    let (text, text_colour) = &mut *name;
    if text.0 != label {
        text.0 = label;
    }
    text_colour.0 = colour;

    let (transform, sprite) = &mut *fill;
    let rounds = weapon.rounds(data).filter(|_| !weapon.is_reloading());
    match data.profile {
        WeaponProfile::Overheat(_) => {
            transform.scale.x = weapon.heat_fraction(data);
            sprite.color = if overheated { OVERHEAT } else { HEAT };
        }
        WeaponProfile::Reload(_) => {
            transform.scale.x = weapon.reload_progress(data);
            sprite.color = PIP;
        }
    }

    let magazine = data.profile.magazine().unwrap_or(0);
    let pip_width = if magazine > 0 {
        (HEAT_GAUGE_SIZE.x + PIP_GAP) / magazine as f32 - PIP_GAP
    } else {
        0.0
    };
    let left = transform.translation.x;
    for (pip, (mut pip_transform, mut pip_sprite), mut visibility) in &mut pips {
        let Some(rounds) = rounds.filter(|_| pip.0 < magazine) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        pip_sprite.custom_size = Some(Vec2::new(pip_width, HEAT_GAUGE_SIZE.y));
        pip_sprite.color = if pip.0 < rounds { PIP } else { PIP_SPENT };
        pip_transform.translation.x = left + pip.0 as f32 * (pip_width + PIP_GAP);
    }
}

/// Each Active Quest as its title and progress, e.g. "Clear 3 Rooms 1/3".
fn show_quests(
    catalog: Res<Quests>,
    player: Option<Single<&ActiveQuests, With<Player>>>,
    mut readout: Single<&mut Text2d, With<QuestReadout>>,
) {
    let text = player.map_or_else(String::new, |quests| {
        quests
            .quests()
            .iter()
            .map(|quest| {
                let data = catalog.get(quest.id()).expect("quest id in quests.ron");
                format!("{}  {}/{}", data.title, quest.progress(), data.target)
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    if readout.0 != text {
        readout.0 = text;
    }
}

fn show_psyche(psyche: Res<Psyche>, mut readout: Single<&mut Text2d, With<PsycheReadout>>) {
    let text = format!(
        "PSYCHE {:+}\n{}",
        psyche.value(),
        psyche.state().name().to_uppercase()
    );
    if readout.0 != text {
        readout.0 = text;
    }
}

/// The NPC's name and words over its numbered choices.
fn show_dialogue(
    state: Res<State<AppState>>,
    dialogue: Option<Res<Dialogue>>,
    catalog: Res<Encounters>,
    mut overlay: Single<&mut Visibility, With<DialogueOverlay>>,
    mut text: Single<&mut Text2d, With<DialogueText>>,
) {
    let Some(dialogue) = dialogue.filter(|_| *state.get() == AppState::Dialogue) else {
        **overlay = Visibility::Hidden;
        return;
    };
    **overlay = Visibility::Inherited;
    let encounter = catalog
        .get(dialogue.encounter())
        .expect("encounter id in encounters.ron");
    let mut message = format!(
        "{}\n\n{}\n",
        encounter.name.to_uppercase(),
        encounter.prompt
    );
    for (i, choice) in encounter.choices.iter().enumerate() {
        message += &format!("\n{}  {}", i + 1, choice.label);
    }
    message += "\nE  Leave";
    if text.0 != message {
        text.0 = message;
    }
}
