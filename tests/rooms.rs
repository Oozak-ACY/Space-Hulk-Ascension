//! Rooms across the Floor: a Run starts in the Start Room of a Floor
//! generated from its seed, doors join neighbouring Rooms, and Combat Rooms
//! seal on entry, fill with cultists and open again once cleared.

mod common;

use bevy::prelude::*;
use common::*;
use space_hulk_ascension::{
    allegiance::{LockAllegiance, Side},
    combat::{DamageType, Hits, ShotRequest},
    data::{Enemies, Tuning},
    headless::FRAME,
    world::{
        generator::{Direction, RoomKind, generate_floor},
        room::{RoomCleared, RoomEntered, outward},
    },
};
use std::collections::HashSet;

fn frames(seconds: f32) -> usize {
    (seconds / FRAME.as_secs_f32()).round() as usize
}

/// A Run whose Start Room has a door to a Combat Room, and that door.
fn run_next_to_combat() -> (App, Direction) {
    let (seed, side) = seeds_next_to(RoomKind::Combat).next().unwrap();
    (app_in_run(seed), side)
}

/// Walks into the Combat Room through `side` and waits for its cultists.
fn enter_fight(app: &mut App, side: Direction) {
    walk_through_door(app, side);
    let warning = tuning(app).spawns.warning;
    step(app, frames(warning) + 2);
    assert!(!enemies(app).is_empty(), "no cultists appeared");
}

fn enemy_bullets(app: &mut App) -> usize {
    projectiles(app)
        .iter()
        .filter(|p| p.projectile.hits == Hits::Player)
        .count()
}

#[test]
fn a_run_starts_in_the_start_room_of_the_floor_generated_from_its_seed() {
    for seed in [1, 7, 42] {
        let mut app = app_in_run(seed);
        let floor = current_floor(&app);
        assert_eq!(*floor.floor(), generate_floor(seed, &tuning(&app).floor));
        assert_eq!(floor.current(), floor.floor().start());

        let room = current_room(&mut app);
        assert_eq!(room.id, floor.floor().start());
        assert_eq!(room.kind, RoomKind::Start);
        assert!(!room.is_sealed());
        assert_eq!(player_position(&mut app), room.interior.center());

        step(&mut app, frames(1.0));
        assert!(
            enemies(&mut app).is_empty(),
            "seed {seed}: enemies at the start"
        );
        assert!(spawn_warnings(&mut app).is_empty());
    }
}

#[test]
fn doors_appear_only_on_sides_with_a_neighbouring_room() {
    for seed in 0..20 {
        let mut app = app_in_run(seed);
        let floor = current_floor(&app);
        let start = floor.floor().room(floor.current());
        let expected: HashSet<Direction> = Direction::ALL
            .into_iter()
            .filter(|&side| start.neighbour(side).is_some())
            .collect();
        assert_eq!(doors(&mut app), expected, "seed {seed}");
    }
}

#[test]
fn a_wall_without_a_door_stops_the_player_even_in_its_middle() {
    let tuning = Tuning::bundled().unwrap();
    let (seed, side) = (0..)
        .find_map(|seed| {
            let floor = generate_floor(seed, &tuning.floor);
            let start = floor.room(floor.start());
            Direction::ALL
                .into_iter()
                .find(|&side| start.neighbour(side).is_none())
                .map(|side| (seed, side))
        })
        .unwrap();
    let mut app = app_in_run(seed);
    let start = current_floor(&app).current();

    set_move_intent(&mut app, outward(side));
    step(&mut app, frames(4.0));
    assert_eq!(current_floor(&app).current(), start);
}

#[test]
fn walking_into_an_open_door_moves_to_the_neighbour_arriving_at_the_opposite_door() {
    let mut checked = 0;
    for seed in 0..10 {
        let mut app = app_in_run(seed);
        let t = tuning(&app);
        let floor = current_floor(&app).floor().clone();
        for side in Direction::ALL {
            let Some(next) = floor.room(floor.start()).neighbour(side) else {
                continue;
            };
            start_run(&mut app, Some(seed));
            let mut entered = MessageLog::<RoomEntered>::open(&app);
            walk_through_door(&mut app, side);

            assert_eq!(current_floor(&app).current(), next);
            let room = current_room(&mut app);
            assert_eq!(room.id, next);
            assert_eq!(room.kind, floor.room(next).kind());
            assert_eq!(
                entered.read(&app),
                vec![RoomEntered {
                    room: next,
                    kind: floor.room(next).kind(),
                }]
            );

            // At the door it came through, just inside the wall.
            let back = outward(side.opposite());
            let half_extent = (room.interior.half_size() * back).abs().max_element();
            let arrival = room.interior.center()
                + back * (half_extent - t.player.radius - t.room.arrival_inset);
            let at = player_position(&mut app);
            assert!(
                at.distance(arrival) < 1e-3,
                "seed {seed}, {side:?}: arrived at {at}, expected {arrival}"
            );

            let expected: HashSet<Direction> = Direction::ALL
                .into_iter()
                .filter(|&d| floor.room(next).neighbour(d).is_some())
                .collect();
            assert_eq!(doors(&mut app), expected);
            checked += 1;
        }
    }
    assert!(checked >= 10, "only {checked} doors walked through");
}

#[test]
fn entering_an_uncleared_combat_room_seals_it_and_warns_where_cultists_will_appear() {
    let (mut app, side) = run_next_to_combat();
    let t = tuning(&app);
    walk_through_door(&mut app, side);

    let room = current_room(&mut app);
    assert_eq!(room.kind, RoomKind::Combat);
    assert!(room.is_sealed());
    let warnings = spawn_warnings(&mut app);
    assert!(
        (t.spawns.min_enemies..=t.spawns.max_enemies).contains(&warnings.len()),
        "{} cultists",
        warnings.len()
    );
    assert!(enemies(&mut app).is_empty(), "active before the warning");

    step(&mut app, frames(t.spawns.warning) - 2);
    assert!(
        enemies(&mut app).is_empty(),
        "active before the warning ran out"
    );
    assert_eq!(spawn_warnings(&mut app).len(), warnings.len());

    step(&mut app, 3);
    assert!(spawn_warnings(&mut app).is_empty());
    let mut active: Vec<String> = enemies(&mut app).into_iter().map(|e| e.id).collect();
    let mut warned: Vec<String> = warnings.into_iter().map(|w| w.id).collect();
    active.sort();
    warned.sort();
    assert_eq!(active, warned);
}

#[test]
fn cultists_appear_at_least_the_minimum_distance_from_the_player() {
    let mut rooms = 0;
    for (seed, side) in seeds_next_to(RoomKind::Combat).take(30) {
        let mut app = app_in_run(seed);
        let t = tuning(&app);
        walk_through_door(&mut app, side);
        let player = player_position(&mut app);
        let interior = current_room(&mut app).interior;
        for warning in spawn_warnings(&mut app) {
            let distance = warning.position.distance(player);
            assert!(
                distance >= t.spawns.min_distance,
                "seed {seed}: a {} {distance} px away",
                warning.id
            );
            assert!(interior.contains(warning.position));
        }
        rooms += 1;
    }
    assert_eq!(rooms, 30);
}

#[test]
fn the_director_picks_cultists_by_spawn_weight() {
    let catalog = Enemies::bundled().unwrap();
    let weight = |id: &str| catalog.get(id).unwrap().spawn_weight;
    let mut picked = Vec::new();
    for (seed, side) in seeds_next_to(RoomKind::Combat).take(40) {
        let mut app = app_in_run(seed);
        walk_through_door(&mut app, side);
        picked.extend(spawn_warnings(&mut app).into_iter().map(|w| w.id));
    }
    assert!(picked.iter().all(|id| weight(id) > 0.0));
    let rushers = picked.iter().filter(|id| *id == RUSHER).count() as f32;
    let expected = weight(RUSHER) / (weight(RUSHER) + weight(GUNNER));
    let share = rushers / picked.len() as f32;
    assert!(
        (share - expected).abs() < 0.12,
        "{share} rushers of {} cultists, expected about {expected}",
        picked.len()
    );
}

#[test]
fn a_sealed_room_cannot_be_left() {
    let (mut app, side) = run_next_to_combat();
    walk_through_door(&mut app, side);
    let room = current_floor(&app).current();

    set_move_intent(&mut app, outward(side.opposite()));
    step(&mut app, frames(1.5));
    assert_eq!(current_floor(&app).current(), room);
    assert!(current_room(&mut app).is_sealed());
}

#[test]
fn killing_the_last_cultist_clears_the_room() {
    let (mut app, side) = run_next_to_combat();
    enter_fight(&mut app, side);
    let room = current_floor(&app).current();
    let mut cleared = MessageLog::<RoomCleared>::open(&app);

    let mut cultists: Vec<Entity> = enemies(&mut app).iter().map(|e| e.entity).collect();
    let last = cultists.pop().unwrap();
    for cultist in cultists {
        kill(&mut app, cultist);
    }
    assert!(current_room(&mut app).is_sealed(), "cleared with one left");
    assert!(cleared.read(&app).is_empty());

    // An enemy bullet still in the air when the last cultist dies.
    let shooter = player(&mut app);
    app.world_mut().write_message(ShotRequest {
        shooter,
        weapon: None,
        hits: Hits::Player,
        origin: Vec2::new(0.0, -80.0),
        direction: Vec2::X,
        speed: 1.0,
        spread: 0.0,
        damage: 6.0,
        damage_type: DamageType::Physical,
        radius: 2.0,
    });
    step(&mut app, 1);
    assert!(enemy_bullets(&mut app) > 0);

    kill(&mut app, last);
    assert!(!current_room(&mut app).is_sealed(), "doors still sealed");
    assert!(current_floor(&app).is_cleared(room));
    assert_eq!(enemy_bullets(&mut app), 0, "enemy bullets left behind");
    assert_eq!(
        cleared.read(&app),
        vec![RoomCleared {
            room,
            kind: RoomKind::Combat,
        }]
    );

    // And its doors let the player out again.
    walk_through_door(&mut app, side.opposite());
    assert_eq!(
        current_floor(&app).current(),
        current_floor(&app).floor().start()
    );
}

#[test]
fn a_cleared_room_never_fills_again() {
    let (mut app, side) = run_next_to_combat();
    enter_fight(&mut app, side);
    let room = current_floor(&app).current();
    for cultist in enemies(&mut app) {
        kill(&mut app, cultist.entity);
    }
    walk_through_door(&mut app, side.opposite());

    let mut entered = MessageLog::<RoomEntered>::open(&app);
    walk_through_door(&mut app, side);
    assert_eq!(current_floor(&app).current(), room);
    assert_eq!(entered.read(&app).len(), 1);
    assert!(!current_room(&mut app).is_sealed());
    step(&mut app, frames(2.0));
    assert!(spawn_warnings(&mut app).is_empty());
    assert!(enemies(&mut app).is_empty());
}

#[test]
fn leaving_a_room_leaves_its_shots_behind() {
    let (mut app, side) = run_next_to_combat();
    enter_fight(&mut app, side);
    for cultist in enemies(&mut app) {
        kill(&mut app, cultist.entity);
    }
    // Slow shots of both sides, well off the player's way out.
    let shooter = player(&mut app);
    let aside = outward(side).perp() * 80.0;
    for hits in [Hits::Player, Hits::Enemies] {
        app.world_mut().write_message(ShotRequest {
            shooter,
            weapon: None,
            hits,
            origin: aside,
            direction: aside.normalize(),
            speed: 1.0,
            spread: 0.0,
            damage: 1.0,
            damage_type: DamageType::Physical,
            radius: 2.0,
        });
    }
    step(&mut app, 1);
    assert_eq!(projectiles(&mut app).len(), 2);

    walk_through_door(&mut app, side.opposite());
    assert!(projectiles(&mut app).is_empty());
}

#[test]
fn resting_against_a_door_never_walks_through_it() {
    let (mut app, side) = run_next_to_combat();
    enter_fight(&mut app, side);
    let room = current_floor(&app).current();

    // Push into the sealed door, then let go and stand there.
    let centre = room_interior(&mut app).center();
    set_player_position(&mut app, centre);
    set_move_intent(&mut app, outward(side.opposite()));
    step(&mut app, frames(3.0));
    set_move_intent(&mut app, Vec2::ZERO);
    step(&mut app, 2);

    for cultist in enemies(&mut app) {
        kill(&mut app, cultist.entity);
    }
    assert!(!current_room(&mut app).is_sealed());
    step(&mut app, frames(0.5));
    assert_eq!(
        current_floor(&app).current(),
        room,
        "drifted through the door"
    );
}

#[test]
fn a_dodge_roll_into_an_open_door_goes_through() {
    let (mut app, side) = run_next_to_combat();
    let start = current_floor(&app).current();
    let t = tuning(&app);
    // Just short of the door, standing still, rolling toward it.
    let interior = room_interior(&mut app);
    let out = outward(side);
    let reach = (interior.half_size() * out).abs().max_element() - t.player.radius;
    set_player_position(&mut app, interior.center() + out * (reach - 10.0));
    set_aim_intent(&mut app, out);
    request_dodge_roll(&mut app);
    step(&mut app, frames(t.player.dodge_roll.duration));
    assert_ne!(
        current_floor(&app).current(),
        start,
        "the roll stopped at the door"
    );
}

#[test]
fn a_room_with_no_enemy_hostile_to_the_player_clears_at_once() {
    let (mut app, side) = run_next_to_combat();
    // Fallen to Chaos: cultists are no longer enemies.
    app.world_mut().write_message(LockAllegiance {
        side: Side::Chaos,
        by: "test".into(),
    });
    step(&mut app, 1);
    let mut cleared = MessageLog::<RoomCleared>::open(&app);

    walk_through_door(&mut app, side);
    let room = current_floor(&app).current();
    assert!(
        !current_room(&mut app).is_sealed(),
        "soft-locked in a sealed Room"
    );
    assert!(spawn_warnings(&mut app).is_empty());
    assert_eq!(
        cleared.read(&app),
        vec![RoomCleared {
            room,
            kind: RoomKind::Combat,
        }]
    );
}

#[test]
fn the_director_spawns_only_enemies_hostile_to_the_allegiance() {
    let t = Tuning::bundled().unwrap();
    let catalog = Enemies::bundled().unwrap();
    let hostile = &t.allegiance.hostile[&Side::Unaligned];
    for (seed, side) in seeds_next_to(RoomKind::Combat).take(10) {
        let mut app = app_in_run(seed);
        walk_through_door(&mut app, side);
        for warning in spawn_warnings(&mut app) {
            let faction = catalog.get(&warning.id).unwrap().faction;
            assert!(hostile.contains(&faction), "{} is not hostile", warning.id);
        }
    }
}
