//! Bundled data files, compiled into the binary (ADR 0003, WASM first) and
//! deserialized into resources.

use crate::{
    allegiance::{Faction, Side},
    combat::{DamageType, Resistances},
    psyche::PsycheState,
    quests::{QuestFailTrigger, QuestObjective, QuestReward, QuestSource},
};
use bevy::{platform::collections::HashMap, prelude::*};
use serde::Deserialize;

const TUNING_RON: &str = include_str!("../assets/tuning.ron");
const WEAPONS_RON: &str = include_str!("../assets/weapons.ron");
const ENEMIES_RON: &str = include_str!("../assets/enemies.ron");
const ENCOUNTERS_RON: &str = include_str!("../assets/encounters.ron");
const QUESTS_RON: &str = include_str!("../assets/quests.ron");

/// Global balance values from `assets/tuning.ron`.
#[derive(Resource, Debug, Clone, Deserialize)]
pub struct Tuning {
    pub player: PlayerTuning,
    pub room: RoomTuning,
    pub floor: FloorTuning,
    pub combat: CombatTuning,
    pub spawns: SpawnTuning,
    pub psyche: PsycheTuning,
    pub allegiance: AllegianceTuning,
    pub encounters: EncounterTuning,
    pub start_relic: StartRelicTuning,
    pub floor_boss: FloorBossTuning,
    pub juice: JuiceTuning,
    /// Longest frame the gameplay clock will advance by, in seconds.
    pub max_frame_delta: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlayerTuning {
    pub move_speed: f32,
    pub snappiness: f32,
    pub max_hp: f32,
    pub hurt_invulnerability: f32,
    pub radius: f32,
    /// Weapon id in `weapons.ron` every Run starts with.
    pub starting_weapon: String,
    pub dodge_roll: DodgeRollTuning,
    #[serde(default)]
    pub resistances: Resistances,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CombatTuning {
    /// The most of any damage type a Resistance can ignore, however stacked.
    pub max_resistance: f32,
}

/// Where enemies appear in a Room.
#[derive(Debug, Clone, Deserialize)]
pub struct SpawnTuning {
    /// Enemies never appear closer than this to the player, px.
    pub min_distance: f32,
    /// Seconds an enemy's spawn warning shows before the enemy acts.
    pub warning: f32,
    /// Enemies per fight Room, rolled between these; their types are picked
    /// by each enemy's spawn weight.
    pub min_enemies: usize,
    pub max_enemies: usize,
}

/// Psyche's start, limits and the brackets that name its Psyche States.
#[derive(Debug, Clone, Deserialize)]
pub struct PsycheTuning {
    pub start: i32,
    pub min: i32,
    pub max: i32,
    /// Scales every loss of Psyche; 1 is neutral.
    pub loss_multiplier: f32,
    /// Each Psyche State from the highest down, with the lowest value it
    /// covers.
    pub brackets: Vec<(PsycheState, i32)>,
    /// The Psyche State below every bracket.
    pub lowest: PsycheState,
}

impl PsycheTuning {
    /// The Psyche State a Psyche `value` falls in.
    pub fn state_of(&self, value: i32) -> PsycheState {
        self.brackets
            .iter()
            .find(|(_, from)| value >= *from)
            .map_or(self.lowest, |(state, _)| *state)
    }
}

/// Which Side each Psyche State belongs to, and who each Side fights.
#[derive(Debug, Clone, Deserialize)]
pub struct AllegianceTuning {
    /// The Side an unlocked Allegiance takes in each Psyche State.
    pub follows: HashMap<PsycheState, Side>,
    /// The enemy factions hostile to each Side; the director spawns only these.
    pub hostile: HashMap<Side, Vec<Faction>>,
}

impl AllegianceTuning {
    /// The Side an unlocked Allegiance takes in `state`.
    ///
    /// # Panics
    ///
    /// If `tuning.ron` maps no Side to it; the bundled data is checked by tests.
    pub fn side_for(&self, state: PsycheState) -> Side {
        *self
            .follows
            .get(&state)
            .unwrap_or_else(|| panic!("tuning.ron maps no Side to {state:?}"))
    }

    /// Whether enemies of `faction` fight a player on `side`.
    pub fn is_hostile(&self, faction: Faction, side: Side) -> bool {
        self.hostile
            .get(&side)
            .is_some_and(|factions| factions.contains(&faction))
    }
}

/// Encounter Rooms and talking to their NPCs.
#[derive(Debug, Clone, Deserialize)]
pub struct EncounterTuning {
    /// Encounter id in `encounters.ron` every Encounter Room holds.
    pub npc: String,
    /// How close to an NPC the player must be to talk to it, px.
    pub interact_range: f32,
}

/// The Living Weapon lying in every Start Room until the player holds it.
#[derive(Debug, Clone, Deserialize)]
pub struct StartRelicTuning {
    /// Weapon id in `weapons.ron`.
    pub weapon: String,
    /// Where it lies, px from the Start Room's centre.
    pub offset: (f32, f32),
    /// The player picks it up within this distance plus their own radius, px.
    pub pickup_radius: f32,
}

impl StartRelicTuning {
    pub fn offset(&self) -> Vec2 {
        Vec2::new(self.offset.0, self.offset.1)
    }
}

/// The Floor Boss guarding the Boss Room and the Exit Elevator it reveals.
#[derive(Debug, Clone, Deserialize)]
pub struct FloorBossTuning {
    /// Enemy id in `enemies.ron` the Boss Room holds, alone.
    pub enemy: String,
    /// The player steps into the Exit Elevator within this distance plus
    /// their own radius, px.
    pub elevator_radius: f32,
}

/// Screen shake (px), freeze frames (s), hit flashes (s) and knockback.
#[derive(Debug, Clone, Deserialize)]
pub struct JuiceTuning {
    pub shake_on_hit: f32,
    pub shake_on_kill: f32,
    pub shake_on_hurt: f32,
    /// Shake lost per second.
    pub shake_decay: f32,
    pub freeze_on_kill: f32,
    pub freeze_on_hurt: f32,
    /// How long a hit enemy flashes white.
    pub hit_flash: f32,
    /// How long the hurt player flashes white.
    pub hurt_flash: f32,
    /// Speed a hit adds to an enemy along the shot, px/s.
    pub knockback: f32,
    /// Exponential decay rate of knockback speed, 1/s.
    pub knockback_decay: f32,
}

/// Dodge Roll timings, in seconds from the start of the roll.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct DodgeRollTuning {
    /// px/s while rolling.
    pub speed: f32,
    /// How long the roll moves the player.
    pub duration: f32,
    /// How long the player cannot be hurt.
    pub invincibility: f32,
    /// How long until the next roll can start.
    pub cooldown: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomTuning {
    pub interior_width: f32,
    pub interior_height: f32,
    pub wall_thickness: f32,
    /// Width of wall a door opens, px.
    pub door_width: f32,
    /// How far inside the wall a player arrives through a door, px.
    pub arrival_inset: f32,
}

/// Floor generation: how many Rooms, on how large a grid.
#[derive(Debug, Clone, Deserialize)]
pub struct FloorTuning {
    pub min_rooms: usize,
    pub max_rooms: usize,
    /// Grid size in Rooms.
    pub grid_width: i32,
    pub grid_height: i32,
    /// Chance that a Room grows a neighbour in each direction; lower means
    /// sparser, more branching Floors.
    pub expansion_chance: f32,
    /// Encounter Rooms per Floor, placed on spare dead ends first.
    pub encounter_rooms: usize,
}

impl RoomTuning {
    pub fn interior_size(&self) -> Vec2 {
        Vec2::new(self.interior_width, self.interior_height)
    }
}

impl Tuning {
    /// Parses the bundled `tuning.ron`.
    pub fn bundled() -> Result<Self, ron::error::SpannedError> {
        ron::from_str(TUNING_RON)
    }
}

/// Every weapon from `assets/weapons.ron`, by weapon id.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct Weapons(HashMap<String, WeaponData>);

#[derive(Debug, Clone, Deserialize)]
pub struct WeaponData {
    /// Shown on the HUD.
    pub name: String,
    pub damage: f32,
    pub damage_type: DamageType,
    /// Seconds between shots while fire is held.
    pub interval: f32,
    /// Projectile speed, px/s.
    pub speed: f32,
    /// Degrees either side of the aim each shot may stray (±spread).
    pub spread: f32,
    pub projectile_radius: f32,
    pub profile: WeaponProfile,
    /// Set for a Living Weapon: the quest it attaches and its stages.
    #[serde(default)]
    pub living: Option<LivingWeaponData>,
}

impl WeaponData {
    /// The damage multiplier at Evolution `stage` (1 is the first); a
    /// weapon that never Evolves stays at 1.
    pub fn damage_multiplier(&self, stage: usize) -> f32 {
        self.living
            .as_ref()
            .and_then(|living| living.stages.get(stage.saturating_sub(1)))
            .map_or(1.0, |stage| stage.damage_multiplier)
    }

    /// How many stages it has; 1 unless it is a Living Weapon.
    pub fn stage_count(&self) -> usize {
        self.living
            .as_ref()
            .map_or(1, |living| living.stages.len().max(1))
    }
}

/// What stops a weapon firing forever.
#[derive(Debug, Clone, Copy, Deserialize)]
pub enum WeaponProfile {
    Overheat(OverheatData),
    Reload(ReloadData),
}

impl WeaponProfile {
    /// Rounds per magazine; `None` for a weapon that overheats.
    pub fn magazine(&self) -> Option<u32> {
        match self {
            Self::Reload(reload) => Some(reload.magazine),
            Self::Overheat(_) => None,
        }
    }
}

/// A magazine that empties and must be reloaded.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ReloadData {
    /// Rounds per magazine.
    pub magazine: u32,
    /// Seconds to reload; starts by itself once the magazine is empty.
    pub reload: f32,
}

/// A weapon with a dormant spirit and its own quest.
#[derive(Debug, Clone, Deserialize)]
pub struct LivingWeaponData {
    /// Quest id in `quests.ron` attached when it is picked up.
    pub quest: String,
    /// Stage 1, then each Evolution in turn.
    pub stages: Vec<EvolutionStage>,
}

/// What a Living Weapon is like at one of its stages.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct EvolutionStage {
    /// Scales the weapon's damage at this stage.
    pub damage_multiplier: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct OverheatData {
    pub heat_per_shot: f32,
    /// Reaching it overheats the weapon.
    pub max_heat: f32,
    /// Heat lost per second.
    pub cooling: f32,
    /// Seconds unable to fire after overheating; heat is 0 afterwards.
    pub lockout: f32,
}

impl Weapons {
    /// Parses the bundled `weapons.ron`.
    pub fn bundled() -> Result<Self, ron::error::SpannedError> {
        ron::from_str(WEAPONS_RON)
    }

    pub fn get(&self, id: &str) -> Option<&WeaponData> {
        self.0.get(id)
    }

    /// Every weapon with its id, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &WeaponData)> {
        self.0.iter().map(|(id, data)| (id.as_str(), data))
    }
}

/// Every enemy type from `assets/enemies.ron`, by enemy id.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct Enemies(HashMap<String, EnemyData>);

#[derive(Debug, Clone, Deserialize)]
pub struct EnemyData {
    pub name: String,
    pub max_hp: f32,
    /// Top speed, px/s.
    pub speed: f32,
    /// Exponential approach rate toward the wanted velocity, 1/s.
    pub steering: f32,
    /// Collision circle at the feet, px.
    pub radius: f32,
    #[serde(default)]
    pub resistances: Resistances,
    /// Relative odds the director picks it for a Room; 0 never.
    #[serde(default)]
    pub spawn_weight: f32,
    /// Who it fights for; the director spawns it only against Sides this
    /// faction is hostile to.
    pub faction: Faction,
    pub behaviour: EnemyBehaviour,
}

/// How an enemy fights.
#[derive(Debug, Clone, Copy, Deserialize)]
pub enum EnemyBehaviour {
    /// Charges the player and hurts on contact.
    Rusher(ContactData),
    /// Keeps its distance, strafes, and fires telegraphed bullets.
    Gunner(GunnerData),
    /// Chases slowly, hurts on contact and fires telegraphed rings of bullets.
    Boss(BossData),
}

impl EnemyBehaviour {
    /// How it hurts on contact, if it does.
    pub fn contact(&self) -> Option<ContactData> {
        match self {
            Self::Rusher(contact) => Some(*contact),
            Self::Boss(boss) => Some(boss.contact),
            Self::Gunner(_) => None,
        }
    }
}

/// How a Floor Boss hurts on contact and fires its rings.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BossData {
    pub contact: ContactData,
    /// Seconds from one ring to the next; the first comes one interval
    /// after it appears.
    pub ring_interval: f32,
    /// Seconds before each ring that it shows it is about to fire.
    pub ring_warning: f32,
    /// Bullets per ring, evenly spaced, the first aimed at the player.
    pub ring_bullets: u32,
    /// px/s.
    pub bullet_speed: f32,
    /// Damage of each bullet, before Resistances.
    pub bullet_damage: f32,
    pub bullet_damage_type: DamageType,
    /// Collision circle, px.
    pub bullet_radius: f32,
}

/// How a gunner keeps its distance and shoots.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct GunnerData {
    /// Distance it keeps from the player, px.
    pub range: f32,
    /// How far from its range it strafes rather than approaching or
    /// backing off, px; it blends between the two across this band.
    pub range_tolerance: f32,
    /// Fewest seconds between switches of strafing direction.
    pub strafe_switch_min: f32,
    /// Most seconds between switches of strafing direction.
    pub strafe_switch_max: f32,
    /// Seconds from one aim warning to the next.
    pub interval: f32,
    /// Seconds the aim warning shows before the shot; the shot's direction
    /// is locked when the warning starts.
    pub aim_warning: f32,
    /// px/s.
    pub bullet_speed: f32,
    /// Damage of each bullet, before Resistances.
    pub bullet_damage: f32,
    pub bullet_damage_type: DamageType,
    /// Collision circle, px.
    pub bullet_radius: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ContactData {
    pub damage: f32,
    pub damage_type: DamageType,
    /// Seconds before this enemy's contact can hurt again.
    pub cooldown: f32,
    /// Speed the enemy bounces back with after hurting, px/s.
    pub recoil: f32,
}

impl Enemies {
    /// Parses the bundled `enemies.ron`.
    pub fn bundled() -> Result<Self, ron::error::SpannedError> {
        ron::from_str(ENEMIES_RON)
    }

    pub fn get(&self, id: &str) -> Option<&EnemyData> {
        self.0.get(id)
    }

    /// Every enemy type with its id, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &EnemyData)> {
        self.0.iter().map(|(id, data)| (id.as_str(), data))
    }
}

/// Every Encounter from `assets/encounters.ron`, by encounter id.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct Encounters(HashMap<String, EncounterData>);

/// An NPC the player can talk to once, and the choices it offers.
#[derive(Debug, Clone, Deserialize)]
pub struct EncounterData {
    /// Shown as the dialogue's title.
    pub name: String,
    /// What the dialogue says before the choices.
    pub prompt: String,
    pub choices: Vec<EncounterChoice>,
}

/// One answer an Encounter offers.
#[derive(Debug, Clone, Deserialize)]
pub struct EncounterChoice {
    /// Shown as the option.
    pub label: String,
    /// Psyche shift on choosing it.
    pub psyche: i32,
    /// HP the player regains on choosing it.
    #[serde(default)]
    pub heal: f32,
}

impl Encounters {
    /// Parses the bundled `encounters.ron`.
    pub fn bundled() -> Result<Self, ron::error::SpannedError> {
        ron::from_str(ENCOUNTERS_RON)
    }

    /// The Encounter under `id`, if `encounters.ron` defines it.
    pub fn get(&self, id: &str) -> Option<&EncounterData> {
        self.0.get(id)
    }
}

/// Every quest from `assets/quests.ron`, by quest id.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct Quests(HashMap<String, QuestData>);

/// What a quest asks, what ends it, and what it gives.
#[derive(Debug, Clone, Deserialize)]
pub struct QuestData {
    /// Shown on the HUD.
    pub title: String,
    /// Who gave it; decides what completion and failure do.
    pub source: QuestSource,
    pub objective: QuestObjective,
    /// Progress needed to complete it.
    pub target: u32,
    /// Any one of these fails it.
    pub fail_triggers: Vec<QuestFailTrigger>,
    pub reward: QuestReward,
}

impl Quests {
    /// Parses the bundled `quests.ron`.
    pub fn bundled() -> Result<Self, ron::error::SpannedError> {
        ron::from_str(QUESTS_RON)
    }

    /// The quest under `id`, if `quests.ron` defines it.
    pub fn get(&self, id: &str) -> Option<&QuestData> {
        self.0.get(id)
    }
}
