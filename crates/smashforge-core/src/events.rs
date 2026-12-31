use serde::{Deserialize, Serialize};

use crate::stage::StageTheme;

/// Audio cues emitted deterministically by `MatchEngine` during a tick.
/// The Bevy client consumes these to synthesize spatial audio without coupling simulation to sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SoundEvent {
    CountTick { step: u8 },
    CountGo,
    Jump { pan: f32, heavy: bool },
    AirJump { pan: f32, heavy: bool },
    Land { impact: f32, surface: StageTheme, heavy: bool, pan: f32 },
    Step { surface: StageTheme, heavy: bool, pan: f32 },
    Skid { pan: f32 },
    FastFall { pan: f32 },
    DropThrough { pan: f32 },
    Dodge { pan: f32 },
    LedgeGrab { pan: f32 },
    ShieldUp { pan: f32 },
    ShieldBlock { hp_ratio: f32, pan: f32 },
    ShieldBreak { pan: f32 },
    Whiff { kind: AttackKind, tiger: bool, pan: f32 },
    HitLight { pan: f32, launch_speed: f32 },
    HitMedium { pan: f32, launch_speed: f32 },
    HitHeavy { pan: f32, launch_speed: f32 },
    MusicNotes { is_ult: bool, pan: f32 },
    CameraFlash { is_ult: bool, pan: f32 },
    IceFreeze { pan: f32 },
    IceShatter { pan: f32 },
    TigerRoar { pan: f32 },
    MeatDash { pan: f32 },
    GlamWarp { pan: f32 },
    Beam { pan: f32 },
    Counter { pan: f32 },
    RecoveryBoost { pan: f32 },
    UltReady { pan: f32 },
    SubwooferBoom { pan: f32 },
    SpringBounce { pan: f32 },
    ItemSpawn { pan: f32 },
    ItemHeal { pan: f32 },
    ItemPower { pan: f32 },
    TntBlast { pan: f32 },
    StickerPop { pan: f32 },
    Ko { pan: f32 },
    Respawn { pan: f32 },
    Victory,
}

/// Visual feedback events emitted deterministically by `MatchEngine` for the client renderer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum VfxEvent {
    Burst { x: f32, y: f32, color: u32, count: u8 },
    FootDust { x: f32, y: f32, vx: f32, count: u8 },
    Popup { x: f32, y: f32, text: String, color: u32 },
    JumpRing { x: f32, y: f32, max_r: f32, color: u32 },
    WindRibbon { x: f32, y: f32, r: f32, grow: f32, color: u32, thick: f32 },
    Afterimage { x: f32, y: f32, w: f32, h: f32, facing: i8, color: u32 },
    KoFlash { x: f32, y: f32, angle: f32, color: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttackKind {
    Jab,
    Combo2,
    Combo3,
    Forward,
    Up,
    Down,
    Dash,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerAnimKind {
    Neutral,
    Up,
    Ultimate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimState {
    Idle,
    Run,
    Jump,
    DoubleJump,
    Fall,
    Land,
    Attack,
    Power,
    Shield,
    Dodge,
    Ledge,
    Hitstun,
    Tumble,
    Frozen,
    Taunt,
    Victory,
}
