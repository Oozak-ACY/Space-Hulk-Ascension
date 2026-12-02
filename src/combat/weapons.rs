//! The player's Arsenal and held fire → shot requests, paced by each
//! weapon's interval and its overheat or reload profile.

use crate::{
    combat::DamageType,
    data::{Tuning, WeaponData, WeaponProfile, Weapons},
    kinematics::Position,
    player::{AimIntent, DodgeRoll},
    schedule::GameSystemSet,
};
use bevy::prelude::*;

/// The fire button is held. Unlike the Dodge Roll, it stays set until released.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FireIntent(pub bool);

/// A weapon switch was asked for. Consumed on the next frame of play.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SwitchIntent(pub Option<WeaponSwitch>);

/// Which weapon to put in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponSwitch {
    /// The weapon in this slot, from 0; an empty slot is ignored.
    Slot(usize),
    /// The next slot, wrapping around.
    Next,
    /// The previous slot, wrapping around.
    Previous,
}

/// The reload button was pressed. Consumed on the next frame of play.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReloadIntent(pub bool);

/// A shot leaving a weapon, before the projectile exists and before spread
/// is rolled. Shot modifiers (Blessings) will hook in between this and the
/// projectile spawner.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct ShotRequest {
    pub shooter: Entity,
    /// The weapon id it leaves; enemies fire without one.
    pub weapon: Option<String>,
    pub hits: Hits,
    pub origin: Vec2,
    /// Unit length; the aim before spread.
    pub direction: Vec2,
    /// px/s.
    pub speed: f32,
    /// Degrees either side of the aim.
    pub spread: f32,
    pub damage: f32,
    pub damage_type: DamageType,
    pub radius: f32,
}

/// Who a shot can hurt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hits {
    /// The player's shots.
    Enemies,
    /// Enemy bullets.
    Player,
}

/// One weapon the player carries and its state; its stats are the
/// [`WeaponData`] under `id`.
#[derive(Debug, Clone, PartialEq)]
pub struct Weapon {
    id: String,
    /// Seconds until the next shot may leave. Held fire carries up to one
    /// frame of overshoot into the next interval, so the rhythm stays even.
    until_next_shot: f32,
    heat: f32,
    /// Seconds of overheat lockout left; 0 when not overheated.
    lockout_left: f32,
    /// Rounds fired from the current magazine.
    spent: u32,
    /// Seconds of reload left; 0 when not reloading.
    reload_left: f32,
    /// Evolution stage, from 1.
    stage: usize,
    /// A Living Weapon whose spirit sleeps after its quest failed.
    dormant: bool,
}

impl Weapon {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            until_next_shot: 0.0,
            heat: 0.0,
            lockout_left: 0.0,
            spent: 0,
            reload_left: 0.0,
            stage: 1,
            dormant: false,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// From 0 to the profile's max heat. Drains from max to 0 over the lockout.
    pub fn heat(&self) -> f32 {
        self.heat
    }

    /// Heat from 0 to 1 of the profile's max heat; 0 for a weapon that reloads.
    pub fn heat_fraction(&self, data: &WeaponData) -> f32 {
        match data.profile {
            WeaponProfile::Overheat(overheat) => self.heat / overheat.max_heat,
            WeaponProfile::Reload(_) => 0.0,
        }
    }

    /// Locked out after reaching max heat.
    pub fn is_overheated(&self) -> bool {
        self.lockout_left > 0.0
    }

    /// Rounds left in the magazine; `None` for a weapon that overheats.
    pub fn rounds(&self, data: &WeaponData) -> Option<u32> {
        data.profile
            .magazine()
            .map(|magazine| magazine.saturating_sub(self.spent))
    }

    pub fn is_reloading(&self) -> bool {
        self.reload_left > 0.0
    }

    /// From 0 as a reload starts to 1 as it ends; 0 when not reloading.
    pub fn reload_progress(&self, data: &WeaponData) -> f32 {
        match data.profile {
            WeaponProfile::Reload(reload) if self.is_reloading() => {
                1.0 - self.reload_left / reload.reload
            }
            _ => 0.0,
        }
    }

    /// Its Evolution stage, from 1.
    pub fn stage(&self) -> usize {
        self.stage
    }

    /// A Living Weapon whose spirit went to sleep when its quest failed.
    pub fn is_dormant(&self) -> bool {
        self.dormant
    }

    /// Each shot's damage at its current stage, before Resistances.
    pub fn damage(&self, data: &WeaponData) -> f32 {
        data.damage * data.damage_multiplier(self.stage)
    }

    /// Advances to the next stage, if it has one and its spirit is awake.
    pub(crate) fn evolve(&mut self, data: &WeaponData) {
        if self.dormant {
            return;
        }
        self.stage = (self.stage + 1).min(data.stage_count());
    }

    pub(crate) fn fall_dormant(&mut self) {
        self.dormant = true;
    }

    fn cool(&mut self, dt: f32, data: &WeaponData) {
        // Never more than a frame of overshoot, so a weapon left resting
        // (holstered) fires once when drawn, not in a burst.
        self.until_next_shot = (self.until_next_shot - dt).max(-dt);
        match data.profile {
            WeaponProfile::Overheat(overheat) => {
                if self.is_overheated() {
                    self.lockout_left = (self.lockout_left - dt).max(0.0);
                    self.heat = overheat.max_heat * self.lockout_left / overheat.lockout;
                } else {
                    self.heat = (self.heat - overheat.cooling * dt).max(0.0);
                }
            }
            WeaponProfile::Reload(_) => {
                if self.is_reloading() {
                    self.reload_left = (self.reload_left - dt).max(0.0);
                    if !self.is_reloading() {
                        self.spent = 0;
                    }
                }
            }
        }
    }

    /// Starts reloading a magazine that is not full and not already reloading.
    fn start_reload(&mut self, data: &WeaponData) {
        if let WeaponProfile::Reload(reload) = data.profile
            && self.spent > 0
            && !self.is_reloading()
        {
            self.reload_left = reload.reload;
        }
    }

    /// Fires if the interval has elapsed and the weapon is neither locked
    /// out nor reloading. The last round of a magazine starts the reload.
    fn try_fire(&mut self, data: &WeaponData) -> bool {
        if self.until_next_shot > 0.0 || self.is_overheated() || self.is_reloading() {
            return false;
        }
        self.until_next_shot += data.interval;
        match data.profile {
            WeaponProfile::Overheat(overheat) => {
                self.heat += overheat.heat_per_shot;
                if self.heat >= overheat.max_heat {
                    self.heat = overheat.max_heat;
                    self.lockout_left = overheat.lockout;
                }
            }
            WeaponProfile::Reload(reload) => {
                self.spent += 1;
                if self.spent >= reload.magazine {
                    self.start_reload(data);
                }
            }
        }
        true
    }

    /// Not firing this frame: drop the overshoot, so a fresh press fires at
    /// once but never in a burst.
    fn rest(&mut self) {
        self.until_next_shot = self.until_next_shot.max(0.0);
    }
}

/// Every weapon the player carries, in slot order, and which is in hand.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Arsenal {
    weapons: Vec<Weapon>,
    active: usize,
}

impl Arsenal {
    /// Carrying only `weapon`, in hand.
    pub fn new(weapon: Weapon) -> Self {
        Self {
            weapons: vec![weapon],
            active: 0,
        }
    }

    /// In slot order: the first is slot 1.
    pub fn weapons(&self) -> &[Weapon] {
        &self.weapons
    }

    /// The weapon in hand.
    pub fn active(&self) -> &Weapon {
        &self.weapons[self.active]
    }

    pub fn holds(&self, id: &str) -> bool {
        self.weapons.iter().any(|weapon| weapon.id == id)
    }

    pub(crate) fn get_mut(&mut self, id: &str) -> Option<&mut Weapon> {
        self.weapons.iter_mut().find(|weapon| weapon.id == id)
    }

    /// Adds `weapon` in the next slot and puts it in hand.
    pub(crate) fn add(&mut self, weapon: Weapon) {
        self.weapons.push(weapon);
        self.active = self.weapons.len() - 1;
    }

    fn switch(&mut self, to: WeaponSwitch) {
        let count = self.weapons.len();
        self.active = match to {
            WeaponSwitch::Slot(slot) if slot < count => slot,
            WeaponSwitch::Slot(_) => self.active,
            WeaponSwitch::Next => (self.active + 1) % count,
            WeaponSwitch::Previous => (self.active + count - 1) % count,
        };
    }

    fn active_mut(&mut self) -> &mut Weapon {
        &mut self.weapons[self.active]
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_message::<ShotRequest>().add_systems(
        Update,
        (switch_and_reload, cool_weapons, pull_triggers)
            .chain()
            .in_set(GameSystemSet::ShotModification),
    );
}

/// Switches and reloads asked for. A press while paused is dropped.
fn switch_and_reload(
    time: Res<Time<Virtual>>,
    catalog: Res<Weapons>,
    mut arsenals: Query<(&mut Arsenal, &mut SwitchIntent, &mut ReloadIntent)>,
) {
    for (mut arsenal, mut switch, mut reload) in &mut arsenals {
        let switch = switch.0.take();
        let reload = std::mem::take(&mut reload.0);
        if time.is_paused() {
            continue;
        }
        if let Some(to) = switch {
            arsenal.switch(to);
        }
        if reload {
            let weapon = arsenal.active_mut();
            let data = catalog.get(&weapon.id).expect("weapon id in weapons.ron");
            weapon.start_reload(data);
        }
    }
}

/// Every carried weapon cools and reloads, in hand or not.
fn cool_weapons(time: Res<Time>, catalog: Res<Weapons>, mut arsenals: Query<&mut Arsenal>) {
    let dt = time.delta_secs();
    for mut arsenal in &mut arsenals {
        for weapon in &mut arsenal.weapons {
            let data = catalog.get(&weapon.id).expect("weapon id in weapons.ron");
            weapon.cool(dt, data);
        }
    }
}

/// Anything that holds an Arsenal and can pull its trigger.
type Shooter<'a> = (
    Entity,
    &'a FireIntent,
    &'a AimIntent,
    &'a Position,
    Option<&'a DodgeRoll>,
    &'a mut Arsenal,
);

/// Held fire shoots the weapon in hand toward the aim, except while paused
/// or Dodge Rolling.
fn pull_triggers(
    time: Res<Time<Virtual>>,
    tuning: Res<Tuning>,
    catalog: Res<Weapons>,
    mut shooters: Query<Shooter>,
    mut shots: MessageWriter<ShotRequest>,
) {
    let roll_tuning = &tuning.player.dodge_roll;
    for (shooter, fire, aim, position, roll, mut arsenal) in &mut shooters {
        let weapon = arsenal.active_mut();
        let rolling = roll.is_some_and(|roll| roll.is_rolling(roll_tuning));
        let data = catalog.get(&weapon.id).expect("weapon id in weapons.ron");
        if !fire.0 || time.is_paused() || rolling || !weapon.try_fire(data) {
            weapon.rest();
            continue;
        }
        shots.write(ShotRequest {
            shooter,
            weapon: Some(weapon.id.clone()),
            hits: Hits::Enemies,
            origin: position.0,
            // Aiming at one's own feet shoots toward the camera.
            direction: aim.direction.try_normalize().unwrap_or(Vec2::NEG_Y),
            speed: data.speed,
            spread: data.spread,
            damage: weapon.damage(data),
            damage_type: data.damage_type,
            radius: data.projectile_radius,
        });
    }
}
