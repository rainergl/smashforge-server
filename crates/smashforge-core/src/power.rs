use serde::{Deserialize, Serialize};

/// All 14 modular power archetypes from SMASH FORGE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerType {
    MusicNotes,
    FreezeFlash,
    Transform,
    DashStrike,
    Projectile,
    Beam,
    Teleport,
    Shockwave,
    MeteorSlam,
    Summon,
    GravityWell,
    Counter,
    Barrage,
    RecoveryBoost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerSlot {
    Neutral,
    Up,
    Ultimate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerConfig {
    pub kind: PowerType,
    pub name: String,
    pub color: u32, // 0xRRGGBB
    pub damage: f32,
    pub knockback: f32,
    pub speed: f32,
    pub size: f32,
    pub cooldown: f32,
    pub banner: String,
}

impl PowerConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: PowerType,
        name: &str,
        color: u32,
        damage: f32,
        knockback: f32,
        speed: f32,
        size: f32,
        cooldown: f32,
        banner: &str,
    ) -> Self {
        Self {
            kind,
            name: name.to_string(),
            color,
            damage,
            knockback,
            speed,
            size,
            cooldown,
            banner: banner.to_string(),
        }
    }

    pub fn scaled(&self, is_ult: bool, transformed: bool) -> Self {
        let power_scale = if is_ult { 1.24 } else { 1.0 };
        let tf_mult = if transformed { 1.2 } else { 1.0 };
        Self {
            damage: (self.damage * power_scale * tf_mult).round(),
            knockback: self.knockback * if is_ult { 1.18 } else { 1.0 },
            ..self.clone()
        }
    }
}
