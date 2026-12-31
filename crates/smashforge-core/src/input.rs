use serde::{Deserialize, Serialize};

/// Compact 3-byte network input sent every frame (60 Hz) per player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetInput {
    pub buttons: u16,
    /// Quantized horizontal analog stick (`-127..=127`), 0 when neutral/digital.
    pub move_x_i8: i8,
}

impl NetInput {
    pub const BTN_LEFT: u16 = 1 << 0;
    pub const BTN_RIGHT: u16 = 1 << 1;
    pub const BTN_UP: u16 = 1 << 2;
    pub const BTN_DOWN: u16 = 1 << 3;
    pub const BTN_JUMP: u16 = 1 << 4;
    pub const BTN_ATTACK: u16 = 1 << 5;
    pub const BTN_SPECIAL: u16 = 1 << 6;
    pub const BTN_UP_SPECIAL: u16 = 1 << 7;
    pub const BTN_ULTIMATE: u16 = 1 << 8;
    pub const BTN_SHIELD: u16 = 1 << 9;
    pub const BTN_TAUNT: u16 = 1 << 10;

    #[inline]
    pub const fn empty() -> Self {
        Self {
            buttons: 0,
            move_x_i8: 0,
        }
    }

    #[inline]
    pub fn set(&mut self, mask: u16, pressed: bool) {
        if pressed {
            self.buttons |= mask;
        } else {
            self.buttons &= !mask;
        }
    }

    #[inline]
    pub const fn has(self, mask: u16) -> bool {
        (self.buttons & mask) != 0
    }

    #[inline]
    pub fn set_analog_x(&mut self, x: f32) {
        let clamped = x.clamp(-1.0, 1.0);
        self.move_x_i8 = (clamped * 127.0).round() as i8;
    }

    #[inline]
    pub fn analog_x(self) -> f32 {
        if self.move_x_i8 != 0 {
            (self.move_x_i8 as f32 / 127.0).clamp(-1.0, 1.0)
        } else {
            let r = if self.has(Self::BTN_RIGHT) { 1.0 } else { 0.0 };
            let l = if self.has(Self::BTN_LEFT) { 1.0 } else { 0.0 };
            r - l
        }
    }

    /// Resolve held state + rising edges deterministically from `prev_buttons`.
    #[inline]
    pub fn resolve(self, prev_buttons: u16) -> ResolvedInput {
        let pressed = self.buttons & !prev_buttons;
        ResolvedInput {
            left: self.has(Self::BTN_LEFT),
            right: self.has(Self::BTN_RIGHT),
            up: self.has(Self::BTN_UP),
            down: self.has(Self::BTN_DOWN),
            move_x: self.analog_x(),
            jump: self.has(Self::BTN_JUMP),
            attack: self.has(Self::BTN_ATTACK),
            special: self.has(Self::BTN_SPECIAL),
            up_special: self.has(Self::BTN_UP_SPECIAL),
            ultimate: self.has(Self::BTN_ULTIMATE),
            shield: self.has(Self::BTN_SHIELD),
            just_jump: (pressed & Self::BTN_JUMP) != 0,
            just_attack: (pressed & Self::BTN_ATTACK) != 0,
            just_special: (pressed & Self::BTN_SPECIAL) != 0,
            just_up_special: (pressed & Self::BTN_UP_SPECIAL) != 0,
            just_ultimate: (pressed & Self::BTN_ULTIMATE) != 0,
            just_shield: (pressed & Self::BTN_SHIELD) != 0,
            just_down: (pressed & Self::BTN_DOWN) != 0,
            just_taunt: (pressed & Self::BTN_TAUNT) != 0,
        }
    }
}

/// Expanded per-frame input consumed by combat physics and AI.
#[derive(Debug, Clone, Copy, Default)]
pub struct ResolvedInput {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub move_x: f32,
    pub jump: bool,
    pub attack: bool,
    pub special: bool,
    pub up_special: bool,
    pub ultimate: bool,
    pub shield: bool,
    pub just_jump: bool,
    pub just_attack: bool,
    pub just_special: bool,
    pub just_up_special: bool,
    pub just_ultimate: bool,
    pub just_shield: bool,
    pub just_down: bool,
    pub just_taunt: bool,
}
