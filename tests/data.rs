//! Every bundled data file parses and holds the spec v3 §9.1 values.

use space_hulk_ascension::{
    combat::DamageType,
    data::{Enemies, EnemyBehaviour, Quests, Tuning, WeaponProfile, Weapons},
    quests::{QuestFailTrigger, QuestObjective, QuestSource},
};

#[test]
fn bundled_tuning_parses_and_holds_spec_values() {
    let tuning = Tuning::bundled().expect("tuning.ron must parse");

    let player = &tuning.player;
    assert_eq!(player.move_speed, 110.0);
    assert_eq!(player.snappiness, 25.0);
    assert_eq!(player.max_hp, 100.0);
    assert_eq!(player.hurt_invulnerability, 0.6);
    assert_eq!(player.radius, 5.0);
    let roll = &player.dodge_roll;
    assert_eq!(roll.speed, 260.0);
    assert_eq!(roll.duration, 0.25);
    assert_eq!(roll.invincibility, 0.30);
    assert_eq!(roll.cooldown, 0.8);
    assert_eq!(player.starting_weapon, "laspistol");

    assert_eq!(tuning.room.interior_width, 464.0);
    assert_eq!(tuning.room.interior_height, 224.0);
    assert_eq!(tuning.room.wall_thickness, 8.0);

    let floor = &tuning.floor;
    assert_eq!((floor.min_rooms, floor.max_rooms), (8, 12));
    assert_eq!((floor.grid_width, floor.grid_height), (9, 8));
    assert_eq!(floor.expansion_chance, 0.5);
    assert_eq!(floor.encounter_rooms, 1);

    assert_eq!(tuning.max_frame_delta, 0.05);

    assert!(
        tuning.player.resistances.is_empty(),
        "a Mortal resists nothing"
    );
    assert_eq!(tuning.combat.max_resistance, 0.75);

    let juice = &tuning.juice;
    assert_eq!(
        (juice.shake_on_hit, juice.shake_on_kill, juice.shake_on_hurt),
        (1.0, 3.0, 6.0)
    );
    assert_eq!((juice.freeze_on_kill, juice.freeze_on_hurt), (0.040, 0.080));
    assert_eq!(juice.knockback, 60.0);

    assert_eq!(tuning.spawns.min_distance, 100.0);
}

#[test]
fn bundled_enemies_parse_and_hold_spec_values() {
    let enemies = Enemies::bundled().expect("enemies.ron must parse");

    let rusher = enemies
        .get("cultist_rusher")
        .expect("the rusher is defined");
    assert_eq!(rusher.max_hp, 30.0);
    assert_eq!(rusher.speed, 70.0);
    let EnemyBehaviour::Rusher(contact) = rusher.behaviour else {
        panic!("the rusher is a Rusher");
    };
    assert_eq!(contact.damage, 10.0);
    assert!(contact.cooldown > 0.0);

    let gunner = enemies
        .get("cultist_gunner")
        .expect("the gunner is defined");
    assert_eq!(gunner.max_hp, 25.0);
    assert_eq!(gunner.speed, 50.0);
    let EnemyBehaviour::Gunner(shooting) = gunner.behaviour else {
        panic!("the gunner is a Gunner");
    };
    assert_eq!(shooting.range, 120.0);
    assert!(shooting.range_tolerance > 0.0 && shooting.range_tolerance < shooting.range);
    assert!(shooting.strafe_switch_min > 0.0);
    assert!(shooting.strafe_switch_max >= shooting.strafe_switch_min);
    assert_eq!(shooting.interval, 1.2);
    assert_eq!(shooting.aim_warning, 0.35);
    assert_eq!(shooting.bullet_speed, 160.0);
    assert_eq!(shooting.bullet_damage, 6.0);
}

#[test]
fn room_fights_are_tuned() {
    let tuning = Tuning::bundled().unwrap();
    let enemies = Enemies::bundled().unwrap();
    let spawns = &tuning.spawns;
    assert_eq!(spawns.warning, 0.6);
    assert!(0 < spawns.min_enemies && spawns.min_enemies <= spawns.max_enemies);
    for id in ["cultist_rusher", "cultist_gunner"] {
        assert!(
            enemies.get(id).unwrap().spawn_weight > 0.0,
            "{id} never spawns"
        );
    }
    let room = &tuning.room;
    assert!(
        room.door_width > 2.0 * tuning.player.radius,
        "the player fits no door"
    );
    assert!(room.arrival_inset >= 0.0);
}

#[test]
fn bundled_weapons_parse_and_hold_spec_values() {
    let weapons = Weapons::bundled().expect("weapons.ron must parse");

    let laspistol = weapons.get("laspistol").expect("the laspistol is defined");
    assert_eq!(laspistol.name, "Laspistol");
    assert_eq!(laspistol.damage, 10.0);
    assert_eq!(laspistol.damage_type, DamageType::Energy);
    assert_eq!(laspistol.interval, 0.20);
    assert_eq!(laspistol.speed, 360.0);
    assert_eq!(laspistol.spread, 4.0);
    let WeaponProfile::Overheat(overheat) = laspistol.profile else {
        panic!("the laspistol overheats");
    };
    assert_eq!(overheat.heat_per_shot, 15.0);
    assert_eq!(overheat.max_heat, 100.0);
    assert_eq!(overheat.cooling, 40.0);
    assert_eq!(overheat.lockout, 1.0);
    assert!(laspistol.living.is_none());

    let bolter = weapons
        .get("relic_bolter")
        .expect("the Relic Bolter is defined");
    assert_eq!(bolter.name, "Relic Bolter");
    assert_eq!(bolter.damage, 18.0);
    assert_eq!(bolter.interval, 0.25);
    assert_eq!(bolter.speed, 300.0);
    assert_eq!(bolter.spread, 6.0);
    let WeaponProfile::Reload(reload) = bolter.profile else {
        panic!("the Relic Bolter reloads");
    };
    assert_eq!(reload.magazine, 12);
    assert_eq!(reload.reload, 1.6);
    let living = bolter.living.as_ref().expect("a Living Weapon");
    assert_eq!(living.stages.len(), 2);
    assert_eq!(living.stages[0].damage_multiplier, 1.0);
}

#[test]
fn the_relic_bolter_quest_holds_the_spec_values() {
    let weapons = Weapons::bundled().unwrap();
    let quests = Quests::bundled().expect("quests.ron must parse");
    let id = &weapons
        .get("relic_bolter")
        .unwrap()
        .living
        .as_ref()
        .unwrap()
        .quest;
    let quest = quests.get(id).expect("the Relic Bolter's quest is defined");
    assert_eq!(
        quest.source,
        QuestSource::LivingWeapon("relic_bolter".into())
    );
    assert_eq!(quest.objective, QuestObjective::ClearRooms);
    assert_eq!(quest.target, 3);
    assert_eq!(
        quest.fail_triggers,
        [
            QuestFailTrigger::TookDamage,
            QuestFailTrigger::PsycheCrossedBelow(-20)
        ]
    );
    assert_eq!(quest.reward.psyche, 10);
}

#[test]
fn the_start_relic_is_a_living_weapon() {
    let tuning = Tuning::bundled().unwrap();
    let weapons = Weapons::bundled().unwrap();
    let relic = weapons
        .get(&tuning.start_relic.weapon)
        .expect("the start relic is defined");
    assert!(relic.living.is_some());
    assert!(tuning.start_relic.pickup_radius > 0.0);
}

#[test]
fn the_starting_weapon_exists() {
    let tuning = Tuning::bundled().unwrap();
    let weapons = Weapons::bundled().unwrap();
    assert!(weapons.get(&tuning.player.starting_weapon).is_some());
}

#[test]
fn psyche_brackets_hold_the_spec_values() {
    use space_hulk_ascension::psyche::PsycheState::*;
    let psyche = Tuning::bundled().unwrap().psyche;
    assert_eq!((psyche.start, psyche.min, psyche.max), (0, -100, 100));
    assert_eq!(psyche.loss_multiplier, 1.0, "neutral in M1");
    assert_eq!(
        psyche.brackets,
        vec![
            (Sanctified, 85),
            (Epiphany, 50),
            (Zealous, 20),
            (Lucid, -19),
            (Fractured, -49),
            (Abyssal, -84),
        ]
    );
    assert_eq!(psyche.lowest, Possessed);
}

#[test]
fn every_psyche_state_has_a_side_and_every_side_its_enemies() {
    use space_hulk_ascension::{allegiance::Side, psyche::PsycheState};
    let allegiance = Tuning::bundled().unwrap().allegiance;
    for state in PsycheState::ALL {
        assert!(
            allegiance.follows.contains_key(&state),
            "{state:?} has no Side"
        );
    }
    for side in [Side::Imperium, Side::Unaligned, Side::Chaos] {
        assert!(
            allegiance.hostile.contains_key(&side),
            "{side:?} has no enemies listed"
        );
    }
}

#[test]
fn the_encounter_npc_offers_help_and_harvest() {
    use space_hulk_ascension::data::Encounters;
    let tuning = Tuning::bundled().unwrap();
    let encounters = Encounters::bundled().expect("encounters.ron must parse");
    let survivor = encounters
        .get(&tuning.encounters.npc)
        .expect("the Encounter Room's NPC is defined");
    assert!(
        survivor
            .choices
            .iter()
            .any(|c| c.psyche > 0 && c.heal == 0.0)
    );
    assert!(
        survivor
            .choices
            .iter()
            .any(|c| c.psyche < 0 && c.heal > 0.0)
    );
    assert!(tuning.encounters.interact_range > 0.0);
}

#[test]
fn bundled_floor_boss_is_a_boss_never_sent_into_combat_rooms() {
    let tuning = Tuning::bundled().unwrap();
    let enemies = Enemies::bundled().unwrap();
    let boss = enemies
        .get(&tuning.floor_boss.enemy)
        .expect("the Floor Boss is in enemies.ron");
    assert_eq!(boss.spawn_weight, 0.0);
    let EnemyBehaviour::Boss(ring) = boss.behaviour else {
        panic!("the Floor Boss has the Boss behaviour");
    };
    assert!(ring.ring_bullets > 0);
    assert!(0.0 < ring.ring_warning && ring.ring_warning < ring.ring_interval);
    assert!(tuning.floor_boss.elevator_radius > 0.0);
    let rusher = enemies.get("cultist_rusher").unwrap();
    assert!(boss.max_hp > 10.0 * rusher.max_hp, "high HP");
    assert!(boss.speed < rusher.speed, "slow");
}
