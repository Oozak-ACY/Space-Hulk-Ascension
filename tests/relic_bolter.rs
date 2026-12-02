//! The Relic Bolter: a Living Weapon lying in the Start Room. Picking it up
//! gives the player a second, reloading weapon and attaches its Active Quest
//! — clear Rooms without taking damage — which Evolves the weapon on success
//! and puts its spirit to sleep on failure.

mod common;

use bevy::prelude::*;
use common::*;
use space_hulk_ascension::{
    combat::{Arsenal, DamageType, ReloadIntent, ShotRequest, SwitchIntent, WeaponSwitch},
    data::{Quests, ReloadData, WeaponData, WeaponProfile},
    headless::FRAME,
    psyche::{Psyche, ShiftPsyche},
    quests::{ActiveQuests, QuestCompleted, QuestFailTrigger, QuestFailed},
    world::{
        generator::{RoomId, RoomKind},
        pickup::WeaponPickup,
        room::RoomCleared,
    },
};

const RELIC_BOLTER: &str = "relic_bolter";

fn frames(seconds: f32) -> usize {
    (seconds / FRAME.as_secs_f32()).round() as usize
}

fn bolter(app: &App) -> WeaponData {
    weapon_data(app, RELIC_BOLTER)
}

fn reload(weapon: &WeaponData) -> ReloadData {
    match weapon.profile {
        WeaponProfile::Reload(reload) => reload,
        WeaponProfile::Overheat(_) => panic!("the Relic Bolter reloads"),
    }
}

fn arsenal(app: &mut App) -> Arsenal {
    let player = player(app);
    app.world().get::<Arsenal>(player).unwrap().clone()
}

fn quests(app: &mut App) -> ActiveQuests {
    let player = player(app);
    app.world().get::<ActiveQuests>(player).unwrap().clone()
}

fn pickups(app: &mut App) -> Vec<(String, Vec2)> {
    app.world_mut()
        .query::<(&WeaponPickup, &space_hulk_ascension::kinematics::Position)>()
        .iter(app.world())
        .map(|(pickup, position)| (pickup.weapon().to_owned(), position.0))
        .collect()
}

fn psyche(app: &App) -> i32 {
    app.world().resource::<Psyche>().value()
}

fn shift(app: &mut App, amount: i32) {
    app.world_mut().write_message(ShiftPsyche { amount });
    step(app, 1);
}

fn switch(app: &mut App, to: WeaponSwitch) {
    let player = player(app);
    app.world_mut().get_mut::<SwitchIntent>(player).unwrap().0 = Some(to);
    step(app, 1);
}

fn press_reload(app: &mut App) {
    let player = player(app);
    app.world_mut().get_mut::<ReloadIntent>(player).unwrap().0 = true;
}

/// Walks onto the Relic Bolter in the Start Room, then steps one more frame
/// so the quest it attaches is evaluated.
fn pick_up_bolter(app: &mut App) {
    let (_, at) = pickups(app)
        .into_iter()
        .find(|(id, _)| id == RELIC_BOLTER)
        .expect("the Relic Bolter lies in the Start Room");
    set_player_position(app, at);
    step(app, 2);
}

/// A Run with the Relic Bolter picked up, standing back in the middle.
fn run_with_bolter() -> App {
    let mut app = app_in_run(1);
    pick_up_bolter(&mut app);
    set_player_position(&mut app, Vec2::ZERO);
    app
}

/// Announces a cleared fight Room, as the Room would on its last kill.
fn clear_room(app: &mut App, kind: RoomKind) {
    app.world_mut().write_message(RoomCleared {
        room: RoomId(0),
        kind,
    });
    step(app, 2);
}

fn quest_target(app: &App) -> u32 {
    let id = bolter(app).living.expect("a Living Weapon").quest;
    app.world().resource::<Quests>().get(&id).unwrap().target
}

// --- Pickup and switching ---------------------------------------------------

#[test]
fn the_relic_bolter_lies_in_the_start_room_away_from_the_player() {
    let mut app = app_in_run(1);
    let lying = pickups(&mut app);
    assert_eq!(lying.len(), 1);
    assert_eq!(lying[0].0, RELIC_BOLTER);
    assert!(lying[0].1.distance(player_position(&mut app)) > 20.0);

    step(&mut app, 10);
    let held = arsenal(&mut app);
    assert_eq!(held.weapons().len(), 1, "not picked up by standing still");
    assert_eq!(held.active().id(), "laspistol");
}

#[test]
fn walking_over_the_relic_bolter_picks_it_up_and_puts_it_in_hand() {
    let mut app = app_in_run(1);
    pick_up_bolter(&mut app);
    assert!(pickups(&mut app).is_empty());
    let held = arsenal(&mut app);
    let ids: Vec<&str> = held.weapons().iter().map(|w| w.id()).collect();
    assert_eq!(ids, ["laspistol", RELIC_BOLTER]);
    assert_eq!(held.active().id(), RELIC_BOLTER);
}

#[test]
fn the_player_switches_weapons_by_slot_or_by_wheel() {
    let mut app = run_with_bolter();
    switch(&mut app, WeaponSwitch::Slot(0));
    assert_eq!(arsenal(&mut app).active().id(), "laspistol");
    switch(&mut app, WeaponSwitch::Slot(1));
    assert_eq!(arsenal(&mut app).active().id(), RELIC_BOLTER);
    switch(&mut app, WeaponSwitch::Slot(5));
    assert_eq!(arsenal(&mut app).active().id(), RELIC_BOLTER, "no slot 6");
    switch(&mut app, WeaponSwitch::Next);
    assert_eq!(arsenal(&mut app).active().id(), "laspistol", "wraps around");
    switch(&mut app, WeaponSwitch::Previous);
    assert_eq!(arsenal(&mut app).active().id(), RELIC_BOLTER);
}

#[test]
fn shots_leave_the_weapon_in_hand() {
    let mut app = run_with_bolter();
    let mut shots = MessageLog::<ShotRequest>::open(&app);
    set_aim_intent(&mut app, Vec2::X);
    set_fire_intent(&mut app, true);
    step(&mut app, 1);
    let fired = shots.read(&app);
    assert_eq!(fired.len(), 1);
    let data = bolter(&app);
    assert_eq!(fired[0].weapon.as_deref(), Some(RELIC_BOLTER));
    assert_eq!(fired[0].damage, data.damage);
    assert_eq!(fired[0].speed, data.speed);
    assert_eq!(fired[0].spread, data.spread);
    assert_eq!(fired[0].damage_type, DamageType::Physical);
}

#[test]
fn a_weapon_left_holstered_does_not_burst_when_drawn_with_fire_held() {
    let mut app = run_with_bolter();
    step(&mut app, frames(2.0));
    set_aim_intent(&mut app, Vec2::X);
    set_fire_intent(&mut app, true);
    let player = player(&mut app);
    app.world_mut().get_mut::<SwitchIntent>(player).unwrap().0 = Some(WeaponSwitch::Slot(0));
    let interval = weapon_data(&app, "laspistol").interval;
    let shots = step_counting_shots(&mut app, frames(interval) - 1);
    assert_eq!(shots, [0], "one shot per interval, even after a long rest");
}

#[test]
fn a_new_run_puts_the_relic_bolter_back_in_the_start_room() {
    let mut app = run_with_bolter();
    start_run(&mut app, Some(1));
    step(&mut app, 1);
    assert_eq!(arsenal(&mut app).weapons().len(), 1);
    assert_eq!(pickups(&mut app).len(), 1);
    assert!(quests(&mut app).is_empty());
}

// --- Reloading --------------------------------------------------------------

#[test]
fn the_relic_bolter_empties_its_magazine_then_reloads_by_itself() {
    let mut app = run_with_bolter();
    let data = bolter(&app);
    let reload = reload(&data);
    set_aim_intent(&mut app, Vec2::X);
    set_fire_intent(&mut app, true);

    let magazine_time = data.interval * reload.magazine as f32;
    let shots = step_counting_shots(&mut app, frames(magazine_time + reload.reload + 0.1));
    let first_magazine = shots
        .iter()
        .filter(|&&frame| frame < frames(magazine_time))
        .count();
    assert_eq!(first_magazine, reload.magazine as usize);

    // The last shot of the magazine starts the reload; the next leaves once it ends.
    let last = shots[reload.magazine as usize - 1];
    let next = shots[reload.magazine as usize];
    let gap = (next - last) as f32 * FRAME.as_secs_f32();
    assert!(
        (gap - reload.reload).abs() <= FRAME.as_secs_f32() * 1.5,
        "{gap} s between the last round and the reloaded magazine"
    );
}

#[test]
fn reload_shows_its_progress_and_refills_the_magazine() {
    let mut app = run_with_bolter();
    let data = bolter(&app);
    let reload = reload(&data);
    set_aim_intent(&mut app, Vec2::X);
    set_fire_intent(&mut app, true);
    step(&mut app, 1);
    set_fire_intent(&mut app, false);
    let weapon = arsenal(&mut app).active().clone();
    assert_eq!(weapon.rounds(&data), Some(reload.magazine - 1));
    assert!(!weapon.is_reloading());

    press_reload(&mut app);
    step(&mut app, 1);
    step(&mut app, frames(reload.reload / 2.0));
    let weapon = arsenal(&mut app).active().clone();
    assert!(weapon.is_reloading());
    let progress = weapon.reload_progress(&data);
    assert!((progress - 0.5).abs() < 0.05, "half way: {progress}");

    step(&mut app, frames(reload.reload / 2.0) + 1);
    let weapon = arsenal(&mut app).active().clone();
    assert!(!weapon.is_reloading());
    assert_eq!(weapon.rounds(&data), Some(reload.magazine));
}

#[test]
fn no_shot_leaves_while_reloading() {
    let mut app = run_with_bolter();
    let reload = reload(&bolter(&app));
    set_aim_intent(&mut app, Vec2::X);
    set_fire_intent(&mut app, true);
    step(&mut app, 1);
    set_fire_intent(&mut app, false);
    press_reload(&mut app);
    step(&mut app, 1);

    set_fire_intent(&mut app, true);
    let shots = step_counting_shots(&mut app, frames(reload.reload) - 5);
    assert!(shots.is_empty(), "fired while reloading: {shots:?}");
}

#[test]
fn reloading_a_full_magazine_does_nothing() {
    let mut app = run_with_bolter();
    press_reload(&mut app);
    step(&mut app, 1);
    assert!(!arsenal(&mut app).active().is_reloading());
}

// --- The quest --------------------------------------------------------------

#[test]
fn picking_up_the_relic_bolter_attaches_its_quest() {
    let mut app = app_in_run(1);
    assert!(quests(&mut app).is_empty());
    pick_up_bolter(&mut app);

    let quest_id = bolter(&app).living.unwrap().quest;
    let held = quests(&mut app);
    assert_eq!(held.quests().len(), 1);
    assert_eq!(held.quests()[0].id(), quest_id);
    assert_eq!(held.quests()[0].progress(), 0);

    let data = app
        .world()
        .resource::<Quests>()
        .get(&quest_id)
        .unwrap()
        .clone();
    assert_eq!(data.target, 3);
    assert!(data.fail_triggers.contains(&QuestFailTrigger::TookDamage));
    assert!(
        data.fail_triggers
            .contains(&QuestFailTrigger::PsycheCrossedBelow(-20))
    );
}

#[test]
fn each_cleared_combat_or_boss_room_advances_the_quest() {
    let mut app = run_with_bolter();
    clear_room(&mut app, RoomKind::Combat);
    assert_eq!(quests(&mut app).quests()[0].progress(), 1);
    clear_room(&mut app, RoomKind::Boss);
    assert_eq!(quests(&mut app).quests()[0].progress(), 2);
}

#[test]
fn clearing_a_real_combat_room_advances_the_quest() {
    let (seed, side) = seeds_next_to(RoomKind::Combat).next().unwrap();
    let mut app = app_in_run(seed);
    pick_up_bolter(&mut app);
    walk_through_door(&mut app, side);
    let warning = tuning(&app).spawns.warning;
    step(&mut app, frames(warning) + 2);
    // Out of harm's way while the Room is emptied.
    let player = player(&mut app);
    app.world_mut()
        .get_mut::<space_hulk_ascension::combat::HurtInvulnerability>(player)
        .unwrap()
        .0 = 10.0;
    for enemy in enemies(&mut app) {
        kill(&mut app, enemy.entity);
    }
    step(&mut app, 2);
    assert!(!current_room(&mut app).is_sealed());
    assert_eq!(quests(&mut app).quests()[0].progress(), 1);
}

#[test]
fn completing_the_quest_evolves_the_relic_bolter_and_raises_psyche() {
    let mut app = run_with_bolter();
    let mut completed = MessageLog::<QuestCompleted>::open(&app);
    let target = quest_target(&app);
    for _ in 0..target {
        clear_room(&mut app, RoomKind::Combat);
    }
    assert_eq!(completed.read(&app).len(), 1);
    step(&mut app, 1);

    assert!(quests(&mut app).is_empty(), "the quest is done with");
    let data = bolter(&app);
    let weapon = arsenal(&mut app).active().clone();
    assert_eq!(weapon.stage(), 2);
    assert!(!weapon.is_dormant());
    let multiplier = data.living.unwrap().stages[1].damage_multiplier;
    assert!(multiplier > 1.0);
    assert_eq!(weapon.damage(&bolter(&app)), data.damage * multiplier);
    assert_eq!(psyche(&app), 10);

    // Evolved shots hit harder.
    let mut shots = MessageLog::<ShotRequest>::open(&app);
    set_aim_intent(&mut app, Vec2::X);
    set_fire_intent(&mut app, true);
    step(&mut app, 1);
    assert_eq!(shots.read(&app)[0].damage, data.damage * multiplier);
}

fn assert_failed(app: &mut App, failed: &mut MessageLog<QuestFailed>) {
    assert_eq!(failed.read(app).len(), 1, "the quest failed once");
    assert!(quests(app).is_empty(), "a failed quest is removed");
    let weapon = arsenal(app)
        .weapons()
        .iter()
        .find(|w| w.id() == RELIC_BOLTER)
        .unwrap()
        .clone();
    assert!(weapon.is_dormant());
    assert_eq!(weapon.stage(), 1);
}

#[test]
fn taking_damage_fails_the_quest_and_the_relic_bolter_goes_dormant() {
    let mut app = run_with_bolter();
    let mut failed = MessageLog::<QuestFailed>::open(&app);
    clear_room(&mut app, RoomKind::Combat);
    let player = player(&mut app);
    request_damage(&mut app, player, 5.0, DamageType::Physical);
    step(&mut app, 2);
    assert_failed(&mut app, &mut failed);

    // A failed quest no longer advances or rewards.
    for _ in 0..3 {
        clear_room(&mut app, RoomKind::Combat);
    }
    assert_eq!(psyche(&app), 0);
    assert_eq!(arsenal(&mut app).active().stage(), 1);
}

#[test]
fn damage_taken_before_the_pickup_does_not_count() {
    let mut app = app_in_run(1);
    let player = player(&mut app);
    request_damage(&mut app, player, 5.0, DamageType::Physical);
    step(&mut app, 2);
    pick_up_bolter(&mut app);
    assert_eq!(quests(&mut app).quests().len(), 1);
}

#[test]
fn psyche_crossing_below_the_threshold_fails_the_quest() {
    let mut app = run_with_bolter();
    let mut failed = MessageLog::<QuestFailed>::open(&app);
    shift(&mut app, -20);
    step(&mut app, 1);
    assert!(failed.read(&app).is_empty(), "-20 is not below -20");
    assert_eq!(quests(&mut app).quests().len(), 1);

    shift(&mut app, -1);
    step(&mut app, 1);
    assert_failed(&mut app, &mut failed);
}

#[test]
fn picking_it_up_below_the_threshold_fails_the_quest_at_once() {
    let mut app = app_in_run(1);
    let mut failed = MessageLog::<QuestFailed>::open(&app);
    shift(&mut app, -25);
    assert_eq!(psyche(&app), -25);
    pick_up_bolter(&mut app);
    assert_failed(&mut app, &mut failed);
}

#[test]
fn failure_wins_over_progress_in_the_same_frame() {
    let mut app = run_with_bolter();
    let mut failed = MessageLog::<QuestFailed>::open(&app);
    let mut completed = MessageLog::<QuestCompleted>::open(&app);
    let target = quest_target(&app);
    for _ in 1..target {
        clear_room(&mut app, RoomKind::Combat);
    }

    // The last Room falls in the very frame the player is hurt.
    let player = player(&mut app);
    request_damage(&mut app, player, 5.0, DamageType::Physical);
    app.world_mut().write_message(RoomCleared {
        room: RoomId(0),
        kind: RoomKind::Combat,
    });
    step(&mut app, 2);

    assert!(completed.read(&app).is_empty());
    assert_failed(&mut app, &mut failed);
    assert_eq!(psyche(&app), 0);
}
