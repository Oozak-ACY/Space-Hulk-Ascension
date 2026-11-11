//! The Encounter Room's survivor: talking to them pauses the game on a
//! choice that shifts Psyche, and they can be dealt with only once.

mod common;

use bevy::prelude::*;
use common::*;
use space_hulk_ascension::{
    combat::DamageType,
    data::{EncounterChoice, Encounters},
    kinematics::Position,
    psyche::{Psyche, PsycheShifted},
    run::AppState,
    world::{
        encounter::{Dialogue, DialogueChoice, InteractIntent, Npc},
        generator::{Direction, RoomKind},
    },
};

fn state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}

fn psyche(app: &App) -> i32 {
    app.world().resource::<Psyche>().value()
}

fn only_npc(app: &mut App) -> (Npc, Vec2) {
    let mut all: Vec<(Npc, Vec2)> = app
        .world_mut()
        .query::<(&Npc, &Position)>()
        .iter(app.world())
        .map(|(npc, position)| (npc.clone(), position.0))
        .collect();
    assert_eq!(all.len(), 1, "expected exactly one NPC");
    all.remove(0)
}

/// Presses E, then lets the frame after it settle any change of state.
fn interact(app: &mut App) {
    let player = player(app);
    app.world_mut().get_mut::<InteractIntent>(player).unwrap().0 = true;
    step(app, 2);
}

fn choose(app: &mut App, choice: DialogueChoice) {
    app.world_mut().write_message(choice);
    step(app, 2);
}

/// A Run walked into an Encounter Room next to the Start Room, standing by
/// its survivor; and the door back.
fn by_the_survivor() -> (App, Direction) {
    let (seed, side) = seeds_next_to(RoomKind::Encounter).next().unwrap();
    let mut app = app_in_run(seed);
    walk_through_door(&mut app, side);
    let (_, at) = only_npc(&mut app);
    set_player_position(&mut app, at + Vec2::new(10.0, 0.0));
    (app, side.opposite())
}

fn survivor_choices(app: &App) -> Vec<EncounterChoice> {
    let id = tuning(app).encounters.npc;
    app.world()
        .resource::<Encounters>()
        .get(&id)
        .unwrap()
        .choices
        .clone()
}

/// The first choice whose Psyche shift has the sign of `sign`.
fn choice_index(app: &App, sign: i32) -> usize {
    survivor_choices(app)
        .iter()
        .position(|choice| choice.psyche.signum() == sign)
        .expect("a choice of that sign")
}

#[test]
fn the_encounter_room_holds_a_survivor_and_no_fight() {
    let (mut app, _) = by_the_survivor();
    assert_eq!(current_room(&mut app).kind, RoomKind::Encounter);
    assert!(!current_room(&mut app).is_sealed());
    let (npc, _) = only_npc(&mut app);
    assert_eq!(npc.encounter(), tuning(&app).encounters.npc);
    assert!(!npc.is_spent());
    step(&mut app, 60);
    assert!(enemies(&mut app).is_empty());
}

#[test]
fn pressing_e_by_the_survivor_opens_a_dialogue_that_pauses_gameplay() {
    let (mut app, _) = by_the_survivor();
    interact(&mut app);
    assert_eq!(state(&app), AppState::Dialogue);
    let dialogue = app.world().resource::<Dialogue>().clone();
    assert_eq!(dialogue.encounter(), tuning(&app).encounters.npc);

    set_move_intent(&mut app, Vec2::X);
    let before = player_position(&mut app);
    step(&mut app, 30);
    assert_eq!(
        player_position(&mut app),
        before,
        "walked during the dialogue"
    );
}

#[test]
fn pressing_e_away_from_the_survivor_does_nothing() {
    let (mut app, _) = by_the_survivor();
    let (_, at) = only_npc(&mut app);
    let range = tuning(&app).encounters.interact_range;
    set_player_position(&mut app, at + Vec2::new(range + 10.0, 0.0));
    interact(&mut app);
    assert_eq!(state(&app), AppState::InGame);
}

#[test]
fn helping_the_survivor_raises_psyche_once() {
    let (mut app, back) = by_the_survivor();
    let help = choice_index(&app, 1);
    let amount = survivor_choices(&app)[help].psyche;
    let mut shifted = MessageLog::<PsycheShifted>::open(&app);

    interact(&mut app);
    choose(&mut app, DialogueChoice::Pick(help));
    assert_eq!(state(&app), AppState::InGame);
    assert_eq!(psyche(&app), amount);
    assert_eq!(
        shifted.read(&app),
        vec![PsycheShifted {
            from: 0,
            to: amount
        }]
    );
    assert!(only_npc(&mut app).0.is_spent());

    // Not again, not even after leaving and coming back.
    interact(&mut app);
    assert_eq!(state(&app), AppState::InGame);
    walk_through_door(&mut app, back);
    walk_through_door(&mut app, back.opposite());
    let (npc, at) = only_npc(&mut app);
    assert!(npc.is_spent());
    set_player_position(&mut app, at);
    interact(&mut app);
    assert_eq!(state(&app), AppState::InGame);
    assert_eq!(psyche(&app), amount);
}

#[test]
fn harvesting_the_survivor_lowers_psyche_and_heals() {
    let (mut app, _) = by_the_survivor();
    let harvest = choice_index(&app, -1);
    let choice = survivor_choices(&app)[harvest].clone();
    assert!(choice.heal > 0.0, "harvesting heals");
    let player = player(&mut app);
    request_damage(&mut app, player, 50.0, DamageType::Physical);
    step(&mut app, 1);
    let hurt = player_health(&mut app).current();
    assert!(hurt < tuning(&app).player.max_hp);

    interact(&mut app);
    choose(&mut app, DialogueChoice::Pick(harvest));
    assert_eq!(psyche(&app), choice.psyche);
    assert_eq!(
        player_health(&mut app).current(),
        (hurt + choice.heal).min(tuning(&app).player.max_hp)
    );
}

#[test]
fn leaving_the_dialogue_keeps_the_survivor_for_later() {
    let (mut app, _) = by_the_survivor();
    interact(&mut app);
    choose(&mut app, DialogueChoice::Leave);
    assert_eq!(state(&app), AppState::InGame);
    assert_eq!(psyche(&app), 0);
    assert!(!only_npc(&mut app).0.is_spent());

    interact(&mut app);
    assert_eq!(state(&app), AppState::Dialogue);
}

#[test]
fn e_while_paused_does_nothing() {
    use space_hulk_ascension::pause::PauseRequest;
    let (mut app, _) = by_the_survivor();
    app.world_mut().write_message(PauseRequest::Toggle);
    step(&mut app, 1);
    interact(&mut app);
    assert_eq!(state(&app), AppState::InGame);

    // Nor once unpaused: the press was dropped, not queued.
    app.world_mut().write_message(PauseRequest::Toggle);
    step(&mut app, 3);
    assert_eq!(state(&app), AppState::InGame);
}

#[test]
fn a_new_run_during_a_dialogue_ignores_its_answer() {
    let (mut app, _) = by_the_survivor();
    let help = choice_index(&app, 1);
    interact(&mut app);
    assert_eq!(state(&app), AppState::Dialogue);

    app.world_mut().write_message(DialogueChoice::Pick(help));
    start_run(&mut app, Some(3));
    step(&mut app, 2);
    assert_eq!(state(&app), AppState::InGame);
    assert_eq!(psyche(&app), 0, "the old Run's choice shifted the new Run");
    assert!(app.world().get_resource::<Dialogue>().is_none());
}
