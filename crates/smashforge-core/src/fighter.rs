use serde::{Deserialize, Serialize};

use crate::power::{PowerConfig, PowerSlot, PowerType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FighterId {
    NestorShores,
    JampieroFisico,
}

impl FighterId {
    pub const ALL: [FighterId; 2] = [
        FighterId::NestorShores,
        FighterId::JampieroFisico,
    ];

    pub const fn short_name(self) -> &'static str {
        match self {
            FighterId::NestorShores => "NÉSTOR",
            FighterId::JampieroFisico => "EL TIGRITO",
        }
    }

    pub fn spec(self) -> FighterSpec {
        match self {
            FighterId::NestorShores => FighterSpec {
                id: self,
                name: "NÉSTOR SHORES",
                title: "Estrella Urbana",
                class: FighterClass::Speedster,
                rarity: "RARO",
                card_color: 0x00B4E6,
                primary_color: 0xF1F5F9,
                secondary_color: 0x1E293B,
                accent_color: 0xFBBF24,
                aura_color: 0x38BDF8,
                model_glb: "models/nestor.glb",
                transform_glb: Some("models/nestor_alien.glb"),
                transform_name: "Modo Alien",
                transform_color: 0x28E0B0,
                transform_desc: "+22% velocidad, 4 saltos, gravedad alienígena ligera y Onda Calígulas perforante.",
                beast_drive_name: "Sinfonía Calígulas",
                beast_drive_desc: "Pulsa Especial (H) en Modo Alien: abanico de 7 ondas menta-oro + disco cósmico letal.",
                stats: FighterStats {
                    weight: 94.0,
                    speed: 8.2,
                    jump_power: 15.2,
                    max_jumps: 3,
                    attack_power: 1.06,
                    scale: 1.02,
                },
                powers: FighterPowers {
                    neutral: PowerConfig::new(
                        PowerType::MusicNotes,
                        "Notas Musicales",
                        0xFBBF24,
                        8.0,
                        0.9,
                        13.5,
                        20.0,
                        0.95,
                        "",
                    ),
                    up: PowerConfig::new(
                        PowerType::RecoveryBoost,
                        "Salto de Tarima",
                        0x38BDF8,
                        10.0,
                        1.0,
                        16.5,
                        62.0,
                        1.25,
                        "",
                    ),
                    ultimate: PowerConfig::new(
                        PowerType::Transform,
                        "Modo Alien",
                        0x28E0B0,
                        16.0,
                        1.45,
                        15.5,
                        50.0,
                        5.0,
                        "",
                    ),
                },
            },
            FighterId::JampieroFisico => FighterSpec {
                id: self,
                name: "EL TIGRITO",
                title: "Furia Calistenia",
                class: FighterClass::Attacker,
                rarity: "ÉPICO",
                card_color: 0xE11D48,
                primary_color: 0xB91C1C,
                secondary_color: 0x450A0A,
                accent_color: 0xF97316,
                aura_color: 0xFB923C,
                model_glb: "models/jampiero.glb",
                transform_glb: Some("models/jampiero_tiger.glb"),
                transform_name: "Modo Tigre",
                transform_color: 0xF97316,
                transform_desc: "+30% fuerza y empuje, súper armadura ligera y Zarpa Ígnea de mayor alcance.",
                beast_drive_name: "Furia del Tigre",
                beast_drive_desc: "Pulsa Especial (H) en Modo Tigre: embestida sísmica en llamas con gran remate K.O.",
                stats: FighterStats {
                    weight: 124.0,
                    speed: 7.2,
                    jump_power: 14.4,
                    max_jumps: 2,
                    attack_power: 1.28,
                    scale: 1.10,
                },
                powers: FighterPowers {
                    neutral: PowerConfig::new(
                        PowerType::DashStrike,
                        "Embestida Feroz",
                        0xF97316,
                        14.0,
                        1.26,
                        17.5,
                        46.0,
                        1.35,
                        "",
                    ),
                    up: PowerConfig::new(
                        PowerType::RecoveryBoost,
                        "Salto Calistenia",
                        0xFB923C,
                        11.0,
                        1.08,
                        17.0,
                        64.0,
                        1.3,
                        "",
                    ),
                    ultimate: PowerConfig::new(
                        PowerType::Transform,
                        "Modo Tigre",
                        0xF97316,
                        18.0,
                        1.5,
                        15.0,
                        52.0,
                        5.0,
                        "",
                    ),
                },
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FighterClass {
    Speedster,
    Attacker,
    Controller,
    Defender,
    Allrounder,
}

impl FighterClass {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Speedster => "Velocista",
            Self::Attacker => "Atacante",
            Self::Controller => "Control",
            Self::Defender => "Defensor",
            Self::Allrounder => "Versátil",
        }
    }

    pub const fn color(self) -> u32 {
        match self {
            Self::Speedster => 0x00C2FF,
            Self::Attacker => 0xEF4444,
            Self::Controller => 0xEC4899,
            Self::Defender => 0xA855F7,
            Self::Allrounder => 0xF59E0B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FighterStats {
    pub weight: f32,
    pub speed: f32,
    pub jump_power: f32,
    pub max_jumps: u8,
    pub attack_power: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FighterPowers {
    pub neutral: PowerConfig,
    pub up: PowerConfig,
    pub ultimate: PowerConfig,
}

impl FighterPowers {
    pub fn by_slot(&self, slot: PowerSlot) -> &PowerConfig {
        match slot {
            PowerSlot::Neutral => &self.neutral,
            PowerSlot::Up => &self.up,
            PowerSlot::Ultimate => &self.ultimate,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FighterSpec {
    pub id: FighterId,
    pub name: &'static str,
    pub title: &'static str,
    pub class: FighterClass,
    pub rarity: &'static str,
    pub card_color: u32,
    pub primary_color: u32,
    pub secondary_color: u32,
    pub accent_color: u32,
    pub aura_color: u32,
    pub model_glb: &'static str,
    pub transform_glb: Option<&'static str>,
    pub transform_name: &'static str,
    pub transform_color: u32,
    pub transform_desc: &'static str,
    pub beast_drive_name: &'static str,
    pub beast_drive_desc: &'static str,
    pub stats: FighterStats,
    pub powers: FighterPowers,
}

pub const PLAYER_COLORS: [u32; 4] = [0xEF4444, 0x3B82F6, 0x22C55E, 0xFACC15];
