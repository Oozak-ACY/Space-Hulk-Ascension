//! The Floor Boss and the Exit Elevator: the Boss Room seals on entry and
//! holds only the Floor Boss, which chases slowly and fires rings of
//! bullets. Beating it reveals the Exit Elevator, and stepping into it
//! completes the slice — unless the player died on the same frame.

mod common;

use bevy::prelude::*;
use common::*;
use space_hulk_ascension::{
    combat::{DamageType, Hits},
    data::{BossData, Enemies, EnemyBehaviour, EnemyData},
    headless::FRAME,
    kinematics::Position,
    quests::{ActiveQuests, AttachQuest},
    run::AppState,
    world::{
        exit::ExitElevator,
        generator::{Direction, RoomKind},
        room::{RoomCleared, outward},
    },
};
use std::collections::{HashMap, VecDeque};

fn frames(seconds: f32) -> usize {
    (seconds / FRAME.as_secs_f32()).round() as usize
}

fn state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}

fn boss_data(app: &App) -> (EnemyData, BossData) {
    let id = tuning(app).floor_boss.enemy;
    let data = app.world().resource::<Enemies>().get(&id).unwrap().clone();
    let EnemyBehaviour::Boss(boss) = data.behaviour else {
        panic!("{id} is not a boss");
    };
    (data, boss)
}

/// The doors to walk through, in order, from the Start Room to the Boss Room.
fn path_to_boss(app: &App) -> Vec<Direction> {
    let floor = current_floor(app).floor().clone();
    let start = floor.start();
    let mut came_from = HashMap::new();
    let mut queue = VecDeque::from([start]);
    let boss = loop {
        let at = queue.pop_front().expect("the Boss Room is reachable");
        if floor.room(at).kind() == RoomKind::Boss {
            break at;
        }
        for side in Direction::ALL {
            if let Some(next) = floor.room(at).neighbour(side)
                && next != start
                && !came_from.contains_key(&next)
            {
                came_from.insert(next, (at, side));
                queue.push_back(next);
            }
        }
    };
    let mut path = Vec::new();
    let mut at = boss;
    while let Some(&(previous, side)) = came_from.get(&at) {
        path.push(side);
        at = previous;
    }
    path.reverse();
    path
}

/// Lets every spawn warning hatch.
fn wait_for_spawns(app: &mut App) {
    let warning = tuning(app).spawns.warning;
    step(app, frames(warning) + 2);
}

/// Waits out the spawn warnings, then kills everything in the Room.
fn win_fight(app: &mut App) {
    wait_for_spawns(app);
    for enemy in enemies(app) {
        request_damage(app, enemy.entity, 1_000.0, DamageType::Physical);
    }
    step(app, 2);
    assert!(!current_room(app).is_sealed(), "the Room did not clear");
}

/// Walks from the Start Room to the door of the Boss Room, winning every
/// fight on the way, and steps in.
fn enter_boss_room(app: &mut App) {
    let path = path_to_boss(app);
    let (last, before) = path.split_last().unwrap();
    for &side in before {
        walk_through_door(app, side);
        if current_room(app).is_sealed() {
            win_fight(app);
        }
    }
    walk_through_door(app, *last);
    assert_eq!(current_room(app).kind, RoomKind::Boss);
}

/// In the Boss Room with the Floor Boss active.
fn facing_the_boss(seed: u64) -> (App, EnemyState) {
    let mut app = app_in_run(seed);
    enter_boss_room(&mut app);
    wait_for_spawns(&mut app);
    let boss = only_enemy(&mut app);
    (app, boss)
}

fn elevators(app: &mut App) -> Vec<Vec2> {
    app.world_mut()
        .query_filtered::<&Position, With<ExitElevator>>()
        .iter(app.world())
        .map(|position| position.0)
        .collect()
}

fn kill_boss(app: &mut App, boss: Entity) {
    kill(app, boss);
    step(app, 1);
}

#[test]
fn entering_the_boss_room_seals_it_and_spawns_only_the_floor_boss() {
    for seed in [1, 7, 42] {
        let mut app = app_in_run(seed);
        enter_boss_room(&mut app);
        assert!(current_room(&mut app).is_sealed(), "seed {seed}");

        let boss_id = tuning(&app).floor_boss.enemy;
        let warnings = spawn_warnings(&mut app);
        assert_eq!(warnings.len(), 1, "seed {seed}: only the boss");
        assert_eq!(warnings[0].id, boss_id);

        wait_for_spawns(&mut app);
        let boss = only_enemy(&mut app);
        let (data, _) = boss_data(&app);
        assert_eq!(boss.id, boss_id);
        assert_eq!(boss.hp, data.max_hp);
    }
}

#[test]
fn the_floor_boss_chases_the_player_slowly() {
    let (mut app, boss) = facing_the_boss(1);
    let (data, _) = boss_data(&app);
    let player = player_position(&mut app);
    let before = boss.position.distance(player);

    step(&mut app, frames(1.0));
    let after = only_enemy(&mut app).position;
    assert!(after.distance(player) < before, "it closes in");
    assert!(
        after.distance(boss.position) <= data.speed * 1.0 + 1.0,
        "no faster than its speed"
    );
    assert!(data.speed < tuning(&app).player.move_speed / 2.0, "slow");
}

#[test]
fn the_floor_boss_fires_a_ring_of_bullets_one_aimed_at_the_player() {
    let (mut app, boss) = facing_the_boss(1);
    let (_, ring) = boss_data(&app);
    // Out of contact reach, and still.
    let interior = room_interior(&mut app);
    let away = if boss.position.x > interior.center().x {
        interior.min + Vec2::splat(10.0)
    } else {
        interior.max - Vec2::splat(10.0)
    };
    set_player_position(&mut app, away);

    let fired = step_counting_shots(&mut app, frames(ring.ring_interval) + 2);
    assert_eq!(fired.len(), ring.ring_bullets as usize, "one ring");
    assert!(fired.iter().all(|&frame| frame == fired[0]), "all at once");

    let bullets: Vec<_> = projectiles(&mut app)
        .into_iter()
        .filter(|p| p.projectile.hits == Hits::Player)
        .collect();
    assert_eq!(bullets.len(), ring.ring_bullets as usize);
    let boss_now = only_enemy(&mut app).position;
    let aim = (player_position(&mut app) - boss_now).normalize();
    let step_angle = std::f32::consts::TAU / ring.ring_bullets as f32;
    for bullet in &bullets {
        assert!((bullet.velocity.length() - ring.bullet_speed).abs() < 1e-3);
        assert_eq!(bullet.projectile.damage, ring.bullet_damage);
    }
    let mut angles: Vec<f32> = bullets
        .iter()
        .map(|b| aim.angle_to(b.velocity.normalize()))
        .collect();
    angles.sort_by(f32::total_cmp);
    assert!(
        angles.iter().any(|a| a.abs() < 0.05),
        "one bullet flies at the player: {angles:?}"
    );
    for pair in angles.windows(2) {
        assert!(
            (pair[1] - pair[0] - step_angle).abs() < 0.01,
            "evenly spaced"
        );
    }
}

#[test]
fn the_exit_elevator_appears_only_once_the_boss_is_defeated() {
    let mut app = app_in_run(1);
    assert!(elevators(&mut app).is_empty(), "not at the start");
    enter_boss_room(&mut app);
    assert!(
        elevators(&mut app).is_empty(),
        "not before the boss appears"
    );
    wait_for_spawns(&mut app);
    assert!(elevators(&mut app).is_empty(), "not while the boss lives");

    let mut cleared = MessageLog::<RoomCleared>::open(&app);
    let boss = only_enemy(&mut app).entity;
    kill_boss(&mut app, boss);

    assert!(!current_room(&mut app).is_sealed());
    assert_eq!(cleared.read(&app).len(), 1);
    assert_eq!(elevators(&mut app), vec![room_interior(&mut app).center()]);
}

#[test]
fn the_exit_elevator_waits_in_the_boss_room_after_leaving_it() {
    let (mut app, boss) = facing_the_boss(1);
    kill_boss(&mut app, boss.entity);
    let back = *doors(&mut app).iter().next().unwrap();
    // From beside the door, not the centre where the elevator stands.
    let interior = room_interior(&mut app);
    let near_door = interior.center()
        + outward(back) * (interior.half_size() * outward(back)).abs().max_element() * 0.8;
    set_player_position(&mut app, near_door);
    set_move_intent(&mut app, outward(back));
    step(&mut app, frames(1.0));
    set_move_intent(&mut app, Vec2::ZERO);
    assert_eq!(state(&app), AppState::InGame);
    assert_ne!(current_room(&mut app).kind, RoomKind::Boss);
    assert!(elevators(&mut app).is_empty(), "it stays in the Boss Room");
    walk_through_door(&mut app, back.opposite());
    assert_eq!(elevators(&mut app).len(), 1);
}

#[test]
fn stepping_into_the_exit_elevator_completes_the_slice() {
    let (mut app, boss) = facing_the_boss(1);
    kill_boss(&mut app, boss.entity);
    assert_eq!(state(&app), AppState::InGame);

    let elevator = elevators(&mut app)[0];
    set_player_position(&mut app, elevator);
    step(&mut app, 2);
    assert_eq!(state(&app), AppState::SliceComplete);

    // Gameplay stops there.
    let at = player_position(&mut app);
    set_move_intent(&mut app, Vec2::X);
    step(&mut app, frames(0.5));
    assert_eq!(player_position(&mut app), at);
}

#[test]
fn a_new_run_starts_from_slice_complete() {
    let (mut app, boss) = facing_the_boss(1);
    kill_boss(&mut app, boss.entity);
    let elevator = elevators(&mut app)[0];
    set_player_position(&mut app, elevator);
    step(&mut app, 2);

    start_run(&mut app, Some(2));
    step(&mut app, 1);
    assert_eq!(state(&app), AppState::InGame);
    assert_eq!(current_room(&mut app).kind, RoomKind::Start);
    assert!(elevators(&mut app).is_empty());
    assert_eq!(player_count(&mut app), 1);
}

#[test]
fn dying_on_the_frame_the_boss_dies_is_game_over_and_no_elevator() {
    let (mut app, boss) = facing_the_boss(1);
    let player = player(&mut app);
    request_damage(&mut app, boss.entity, 1_000.0, DamageType::Physical);
    request_damage(&mut app, player, 1_000.0, DamageType::Physical);
    step(&mut app, 3);

    assert!(enemies(&mut app).is_empty(), "the boss fell too");
    assert_eq!(state(&app), AppState::GameOver);
    assert!(elevators(&mut app).is_empty());
}

#[test]
fn beating_the_boss_counts_as_a_cleared_room_for_quests() {
    let mut app = app_in_run(1);
    enter_boss_room(&mut app);
    app.world_mut().write_message(AttachQuest {
        id: "relic_bolter_untouched".to_owned(),
    });
    wait_for_spawns(&mut app);
    let quest = |app: &mut App| {
        let player = player(app);
        app.world().get::<ActiveQuests>(player).unwrap().quests()[0].progress()
    };
    assert_eq!(quest(&mut app), 0);

    let boss = only_enemy(&mut app).entity;
    kill_boss(&mut app, boss);
    assert_eq!(quest(&mut app), 1);
}
