use serde::{Deserialize, Serialize};

use crate::events::{AnimState, AttackKind, PowerAnimKind, SoundEvent, VfxEvent};
use crate::fighter::{FighterId, FighterPowers, FighterStats, PLAYER_COLORS};
use crate::input::ResolvedInput;
use crate::power::{PowerConfig, PowerSlot, PowerType};
use crate::stage::StageHazard;

pub const TICK_RATE: u32 = 60;
pub const DT: f32 = 1.0 / 60.0;
pub const GRAVITY: f32 = 0.68;
pub const MAX_FALL: f32 = 17.5;
pub const FAST_FALL: f32 = 21.5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputBuffer {
    pub jump: u8,
    pub attack: u8,
    pub special: u8,
    pub up_special: u8,
    pub ultimate: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerCooldowns {
    pub neutral: f64,
    pub up: f64,
    pub ultimate: f64,
}

impl PowerCooldowns {
    pub fn get(&self, slot: PowerSlot) -> f64 {
        match slot {
            PowerSlot::Neutral => self.neutral,
            PowerSlot::Up => self.up,
            PowerSlot::Ultimate => self.ultimate,
        }
    }

    pub fn set(&mut self, slot: PowerSlot, val: f32) {
        // f64 y decimales exactos: la recarga termina en el mismo cuadro que en el original.
        let val = (val as f64 * 1000.0).round() / 1000.0;
        match slot {
            PowerSlot::Neutral => self.neutral = val,
            PowerSlot::Up => self.up = val,
            PowerSlot::Ultimate => self.ultimate = val,
        }
    }

    pub fn tick(&mut self) {
        self.neutral = (self.neutral - 1.0 / 60.0).max(0.0);
        self.up = (self.up - 1.0 / 60.0).max(0.0);
        self.ultimate = (self.ultimate - 1.0 / 60.0).max(0.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveSticker {
    pub text: String,
    pub bg_color: u32,
    pub life: u16,
    pub max_life: u16,
}

pub const COMBAT_STICKERS: [(&str, u32); 4] = [
    ("¡DURO!", 0xF97316),
    ("¡BARRAS!", 0x0EA5E9),
    ("¡FRÍO!", 0x06B6D4),
    ("¡FÁCIL!", 0xEAB308),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FighterState {
    pub slot_index: u8,
    pub fighter_id: FighterId,
    pub player_color: u32,
    pub is_cpu: bool,
    pub label: String,
    pub level: u8,
    pub stats: FighterStats,
    pub powers: FighterPowers,
    pub accent_color: u32,
    pub aura_color: u32,

    // Spatial kinematics
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub w: f32,
    pub h: f32,
    pub facing: i8,
    pub grounded: bool,
    pub was_grounded: bool,
    pub coyote_timer: u8,
    pub input_buf: InputBuffer,
    pub prev_buttons: u16,
    pub standing_platform: Option<usize>,
    pub drop_through_timer: u8,
    pub jumps_left: u8,

    // Match score & life
    pub damage: u16,
    pub stocks: u8,
    pub kos: u8,
    pub eliminated: bool,

    // Combat states
    pub hitstun: u16,
    pub freeze_timer: u16,
    pub invuln: u16,
    pub shielding: bool,
    pub shield_hp: f32,
    pub shield_broken: u16,
    pub dodge_timer: u8,
    pub dodge_cooldown: u8,
    pub ledge_grab_timer: u8,
    pub ledge_cooldown: u8,
    pub ledge_side: i8,

    // Attacks, 3-hit combo, buffs & powers
    pub attack_timer: u8,
    pub attack_duration: u8,
    pub attack_kind: Option<AttackKind>,
    pub combo_step: u8,
    pub combo_window: u8,
    pub attack_hit_mask: u8,
    pub cooldowns: PowerCooldowns,
    pub ult_meter: f32,
    pub counter_timer: u8,
    pub counter_power: Option<PowerConfig>,
    pub transform_timer: u16,
    pub transform_color: Option<u32>,
    pub power_buff_timer: u16,
    pub speed_buff_timer: u16,
    pub meteor_active: bool,
    pub meteor_power: Option<PowerConfig>,
    pub dash_strike_timer: u8,
    pub dash_power: Option<PowerConfig>,
    pub last_hit_by: Option<u8>,
    pub last_hit_timer: u16,
    pub respawn_sfx_timer: u8,
    pub sticker: Option<ActiveSticker>,

    // Animation & juice state (consumed directly by Bevy 3D renderer)
    pub anim_state: AnimState,
    pub anim_time: f32,
    pub visual_yaw: f32,
    pub double_jump_timer: u8,
    pub land_timer: u8,
    pub taunt_timer: u8,
    pub tumble_spin: f32,
    pub power_anim_kind: PowerAnimKind,
    pub run_cycle: f32,
    pub last_step_beat: i32,
    pub step_dust_cooldown: u8,
    pub was_shielding: bool,
    pub was_fast_falling: bool,
    pub pre_land_vy: f32,
    pub was_ult_ready: bool,
    pub smooth_tilt: f32,
    pub squash_x: f32,
    pub squash_y: f32,
    pub flash_timer: u8,
}

impl FighterState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        slot_index: u8,
        fighter_id: FighterId,
        is_cpu: bool,
        level: u8,
        spawn_x: f32,
        spawn_y: f32,
        spawn_facing: i8,
        stocks: u8,
        sudden_death: bool,
        training: bool,
        initial_anim_time: f32,
    ) -> Self {
        let spec = fighter_id.spec();
        let scale = spec.stats.scale;
        let clamped_level = level.clamp(1, 5);
        Self {
            slot_index,
            fighter_id,
            player_color: PLAYER_COLORS[(slot_index as usize) % PLAYER_COLORS.len()],
            is_cpu,
            label: if is_cpu {
                format!("CPU {}", slot_index + 1)
            } else {
                format!("J{}", slot_index + 1)
            },
            level: clamped_level,
            stats: spec.stats,
            powers: spec.powers,
            accent_color: spec.accent_color,
            aura_color: spec.aura_color,
            x: spawn_x,
            y: spawn_y,
            vx: 0.0,
            vy: 0.0,
            w: (70.0 * scale).round(),
            h: (96.0 * scale).round(),
            facing: if spawn_facing >= 0 { 1 } else { -1 },
            grounded: false,
            was_grounded: false,
            coyote_timer: 0,
            input_buf: InputBuffer::default(),
            prev_buttons: 0,
            standing_platform: None,
            drop_through_timer: 0,
            jumps_left: spec.stats.max_jumps,
            damage: if sudden_death { 150 } else { 0 },
            stocks: if training {
                99
            } else if sudden_death {
                1
            } else {
                stocks
            },
            kos: 0,
            eliminated: false,
            hitstun: 0,
            freeze_timer: 0,
            invuln: 45,
            shielding: false,
            shield_hp: 100.0,
            shield_broken: 0,
            dodge_timer: 0,
            dodge_cooldown: 0,
            ledge_grab_timer: 0,
            ledge_cooldown: 0,
            ledge_side: 0,
            attack_timer: 0,
            attack_duration: 0,
            attack_kind: None,
            combo_step: 0,
            combo_window: 0,
            attack_hit_mask: 0,
            cooldowns: PowerCooldowns::default(),
            ult_meter: if training || sudden_death { 100.0 } else { 50.0 },
            counter_timer: 0,
            counter_power: None,
            transform_timer: 0,
            transform_color: None,
            power_buff_timer: 0,
            speed_buff_timer: 0,
            meteor_active: false,
            meteor_power: None,
            dash_strike_timer: 0,
            dash_power: None,
            last_hit_by: None,
            last_hit_timer: 0,
            respawn_sfx_timer: 0,
            sticker: None,
            anim_state: AnimState::Idle,
            anim_time: initial_anim_time,
            visual_yaw: if spawn_facing >= 0 { 1.02 } else { -1.02 },
            double_jump_timer: 0,
            land_timer: 0,
            taunt_timer: 0,
            tumble_spin: 0.0,
            power_anim_kind: PowerAnimKind::Neutral,
            run_cycle: 0.0,
            last_step_beat: 0,
            step_dust_cooldown: 0,
            was_shielding: false,
            was_fast_falling: false,
            pre_land_vy: 0.0,
            was_ult_ready: training || sudden_death,
            smooth_tilt: 0.0,
            squash_x: 1.0,
            squash_y: 1.0,
            flash_timer: 0,
        }
    }

    #[inline]
    pub fn is_heavy(&self) -> bool {
        self.stats.weight >= 115.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectileKind {
    Energy,
    MusicNote { glyph_index: u8 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Projectile {
    pub owner: u8,
    pub kind: ProjectileKind,
    pub x: f32,
    pub y: f32,
    pub base_y: f32,
    pub vx: f32,
    pub vy: f32,
    pub wave_amp: f32,
    pub wave_freq: f32,
    pub phase: f32,
    pub age: u16,
    pub radius: f32,
    pub damage: f32,
    pub kb: f32,
    pub color: u32,
    pub life: u16,
    pub pierce: bool,
    pub hit_mask: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Beam {
    pub owner: u8,
    pub x: f32,
    pub y: f32,
    pub dir: i8,
    pub length: f32,
    pub thickness: f32,
    pub damage: f32,
    pub kb: f32,
    pub color: u32,
    pub life: u16,
    pub max_life: u16,
    pub hit_mask: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shockwave {
    pub owner: Option<u8>,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub max_radius: f32,
    pub damage: f32,
    pub kb: f32,
    pub color: u32,
    pub freeze_duration: u16,
    pub banner: String,
    pub life: u16,
    pub max_life: u16,
    pub hit_mask: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GravityWell {
    pub owner: u8,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub damage: f32,
    pub kb: f32,
    pub color: u32,
    pub life: u16,
    pub max_life: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summon {
    pub owner: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub damage: f32,
    pub kb: f32,
    pub speed: f32,
    pub color: u32,
    pub life: u16,
    pub fire_timer: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Arepa,
    Tnt,
    GoldMic,
    Espresso,
}

impl ItemKind {
    pub const fn color(self) -> u32 {
        match self {
            Self::Arepa => 0x4ADE80,
            Self::Tnt => 0xEF4444,
            Self::GoldMic => 0xFACC15,
            Self::Espresso => 0x38BDF8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaItem {
    pub id: u32,
    pub kind: ItemKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub landed: bool,
    pub armed: bool,
    pub owner: Option<u8>,
    pub fuse: u16,
    pub life: u16,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MeleeHitbox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub damage: f32,
    pub kb: f32,
    pub angle: f32,
    pub color: u32,
}

impl crate::engine::MatchEngine {
    pub(crate) fn update_fighter(&mut self, idx: usize, input: ResolvedInput) {
        let pan = self.pan_of(self.fighters[idx].x);
        let heavy_body = self.fighters[idx].is_heavy();
        let stage_theme = self.stage_theme;
        let training = self.config.training;

        {
            let f = &mut self.fighters[idx];
            f.anim_time += DT;
            f.was_grounded = f.grounded;
            f.was_shielding = f.shielding;

            if f.respawn_sfx_timer > 0 {
                f.respawn_sfx_timer -= 1;
                if f.respawn_sfx_timer == 0 {
                    self.sound_events.push(SoundEvent::Respawn { pan });
                }
            }

            // Perfil de pelea lateral nítido (~74.5°) para que puños, patadas y guardia se lean en silueta clara
            let target_yaw = if f.facing > 0 { 1.30 } else { -1.30 };
            f.visual_yaw += (target_yaw - f.visual_yaw) * 0.34;
            f.squash_x += (1.0 - f.squash_x) * 0.18;
            f.squash_y += (1.0 - f.squash_y) * 0.18;

            f.invuln = f.invuln.saturating_sub(1);
            f.flash_timer = f.flash_timer.saturating_sub(1);
            f.double_jump_timer = f.double_jump_timer.saturating_sub(1);
            f.land_timer = f.land_timer.saturating_sub(1);
            if f.taunt_timer > 0 {
                f.taunt_timer -= 1;
                if input.left
                    || input.right
                    || input.just_jump
                    || input.just_attack
                    || input.just_special
                    || input.just_up_special
                    || input.just_ultimate
                    || input.shield
                {
                    f.taunt_timer = 0;
                }
            }
            f.drop_through_timer = f.drop_through_timer.saturating_sub(1);
            f.dodge_cooldown = f.dodge_cooldown.saturating_sub(1);
            f.ledge_cooldown = f.ledge_cooldown.saturating_sub(1);
            f.step_dust_cooldown = f.step_dust_cooldown.saturating_sub(1);

            if f.combo_window > 0 {
                f.combo_window -= 1;
                if f.combo_window == 0 {
                    f.combo_step = 0;
                }
            }
            f.power_buff_timer = f.power_buff_timer.saturating_sub(1);
            f.speed_buff_timer = f.speed_buff_timer.saturating_sub(1);

            if let Some(st) = f.sticker.as_mut() {
                st.life = st.life.saturating_sub(1);
                if st.life == 0 {
                    f.sticker = None;
                }
            }
            if f.last_hit_timer > 0 {
                f.last_hit_timer -= 1;
                if f.last_hit_timer == 0 {
                    f.last_hit_by = None;
                }
            }

            if f.grounded {
                if let Some(pi) = f.standing_platform {
                    if let Some(p) = self.platforms.get(pi) {
                        f.x += p.dx;
                        f.y += p.dy;
                    }
                }
            }

            f.cooldowns.tick();

            if f.ult_meter < 100.0 {
                f.ult_meter = (f.ult_meter + if training { 1.15 } else { 0.28 }).min(100.0);
            }

            // 6-frame coyote time & 8-frame input buffer
            if f.grounded {
                f.coyote_timer = 6;
            } else {
                f.coyote_timer = f.coyote_timer.saturating_sub(1);
            }

            f.input_buf.jump = f.input_buf.jump.saturating_sub(1);
            f.input_buf.attack = f.input_buf.attack.saturating_sub(1);
            f.input_buf.special = f.input_buf.special.saturating_sub(1);
            f.input_buf.up_special = f.input_buf.up_special.saturating_sub(1);
            f.input_buf.ultimate = f.input_buf.ultimate.saturating_sub(1);

            if input.just_jump {
                f.input_buf.jump = 8;
            }
            if input.just_attack {
                f.input_buf.attack = 8;
            }
            if input.just_special {
                f.input_buf.special = 8;
            }
            if input.just_up_special {
                f.input_buf.up_special = 8;
            }
            if input.just_ultimate {
                f.input_buf.ultimate = 8;
            }

            let ult_ready_now = f.ult_meter >= 100.0;
            if ult_ready_now && !f.was_ult_ready && !f.is_cpu {
                self.sound_events.push(SoundEvent::UltReady { pan });
            }
            f.was_ult_ready = ult_ready_now;

            if f.transform_timer > 0 {
                f.transform_timer -= 1;
            }
            if f.counter_timer > 0 {
                f.counter_timer -= 1;
                f.vx *= 0.82;
                f.vy *= 0.82;
            }
        }

        // Shield-broken stun
        if self.fighters[idx].shield_broken > 0 {
            let f = &mut self.fighters[idx];
            f.shield_broken -= 1;
            f.vx *= 0.85;
            f.vy = (f.vy + GRAVITY).min(MAX_FALL);
            f.anim_state = AnimState::Hitstun;
            self.move_and_collide(idx);
            return;
        }

        // Frozen inside ice block
        if self.fighters[idx].freeze_timer > 0 {
            let shatter = {
                let f = &mut self.fighters[idx];
                f.freeze_timer -= 1;
                if input.just_jump || input.just_attack || input.just_special {
                    f.freeze_timer = f.freeze_timer.saturating_sub(6);
                }
                f.shielding = false;
                f.attack_timer = 0;
                f.anim_state = AnimState::Frozen;
                f.vx *= 0.92;
                f.vy = (f.vy + GRAVITY).min(MAX_FALL);
                f.freeze_timer == 0
            };
            self.move_and_collide(idx);
            self.check_blast_zone(idx);
            if shatter {
                let (fx, fy) = (self.fighters[idx].x, self.fighters[idx].y);
                let pan_now = self.pan_of(fx);
                self.vfx_events.push(VfxEvent::Burst {
                    x: fx,
                    y: fy,
                    color: 0xBAE6FD,
                    count: 12,
                });
                self.sound_events.push(SoundEvent::IceShatter { pan: pan_now });
            }
            return;
        }

        // Ledge hanging
        if self.fighters[idx].ledge_grab_timer > 0 {
            let f = &mut self.fighters[idx];
            f.ledge_grab_timer -= 1;
            f.vx = 0.0;
            f.vy = 0.0;
            f.anim_state = AnimState::Ledge;
            if input.just_jump || input.up {
                f.ledge_grab_timer = 0;
                f.ledge_cooldown = 32;
                f.vy = -f.stats.jump_power * 0.98;
                f.vx = (f.ledge_side as f32) * 5.2;
                f.jumps_left = f.stats.max_jumps.saturating_sub(1).max(1);
                self.sound_events.push(SoundEvent::Jump { pan, heavy: heavy_body });
            } else if input.just_down {
                f.ledge_grab_timer = 0;
                f.ledge_cooldown = 28;
                f.vy = 3.5;
                self.sound_events.push(SoundEvent::DropThrough { pan });
            } else if input.just_attack || input.just_special {
                f.ledge_grab_timer = 0;
                f.ledge_cooldown = 32;
                f.x += (f.ledge_side as f32) * 48.0;
                f.y -= 36.0;
                f.invuln = 16;
                self.sound_events.push(SoundEvent::Dodge { pan });
            }
            return;
        }

        // Air dodge / roll
        if self.fighters[idx].dodge_timer > 0 {
            {
                let f = &mut self.fighters[idx];
                f.dodge_timer -= 1;
                f.anim_state = AnimState::Dodge;
                if self.frame % 2 == 0 {
                    self.vfx_events.push(VfxEvent::Afterimage {
                        x: f.x,
                        y: f.y,
                        w: f.w,
                        h: f.h,
                        facing: f.facing,
                        color: 0xFFFFFF,
                    });
                }
                f.vx *= 0.93;
                f.vy *= 0.93;
            }
            self.move_and_collide(idx);
            return;
        }

        // Active dash strike (e.g., Batazo de Carne)
        if self.fighters[idx].dash_strike_timer > 0 {
            let maybe_box = {
                let f = &mut self.fighters[idx];
                f.dash_strike_timer -= 1;
                f.anim_state = AnimState::Attack;
                f.attack_kind = Some(AttackKind::Dash);
                f.dash_power.as_ref().map(|dp| {
                    if self.frame % 2 == 0 {
                        self.vfx_events.push(VfxEvent::Afterimage {
                            x: f.x,
                            y: f.y,
                            w: f.w,
                            h: f.h,
                            facing: f.facing,
                            color: dp.color,
                        });
                    }
                    MeleeHitbox {
                        x: f.x - f.w * 0.7,
                        y: f.y - f.h * 0.6,
                        w: f.w * 1.4 + dp.size * 0.6,
                        h: f.h * 1.2,
                        damage: dp.damage,
                        kb: dp.knockback,
                        angle: if f.facing > 0 {
                            -0.55
                        } else {
                            std::f32::consts::PI + 0.55
                        },
                        color: dp.color,
                    }
                })
            };
            if let Some(hbox) = maybe_box {
                self.check_melee_hitbox(idx, hbox);
            }
            self.move_and_collide(idx);
            if self.fighters[idx].dash_strike_timer == 0 {
                self.fighters[idx].vx *= 0.45;
                self.fighters[idx].vy *= 0.45;
            }
            return;
        }

        // Active meteor slam dive
        if self.fighters[idx].meteor_active {
            let maybe_box = {
                let f = &mut self.fighters[idx];
                let mp = f.meteor_power.clone();
                if let Some(mp) = mp {
                    f.vy = (f.vy + 1.2).max(mp.speed * 1.3);
                    f.vx *= 0.92;
                    f.anim_state = AnimState::Attack;
                    f.attack_kind = Some(AttackKind::Down);
                    if self.frame % 2 == 0 {
                        self.vfx_events.push(VfxEvent::Afterimage {
                            x: f.x,
                            y: f.y,
                            w: f.w,
                            h: f.h,
                            facing: f.facing,
                            color: mp.color,
                        });
                    }
                    Some((
                        MeleeHitbox {
                            x: f.x - f.w * 0.75,
                            y: f.y - f.h * 0.2,
                            w: f.w * 1.5,
                            h: f.h * 0.95,
                            damage: mp.damage * 0.7,
                            kb: mp.knockback * 0.95,
                            angle: std::f32::consts::FRAC_PI_2,
                            color: mp.color,
                        },
                        mp,
                    ))
                } else {
                    f.meteor_active = false;
                    None
                }
            };
            if let Some((hbox, mp)) = maybe_box {
                self.check_melee_hitbox(idx, hbox);
                self.move_and_collide(idx);
                if self.fighters[idx].grounded {
                    self.fighters[idx].meteor_active = false;
                    let (fx, fy, fh) = (
                        self.fighters[idx].x,
                        self.fighters[idx].y,
                        self.fighters[idx].h,
                    );
                    self.spawn_shockwave(Some(idx as u8), &mp, fx, fy + fh * 0.5, 0);
                    self.shake = self.shake.max(13.0);
                    self.camera_punch = self.camera_punch.max(0.08);
                    self.sound_events.push(SoundEvent::HitHeavy {
                        pan: self.pan_of(fx),
                        launch_speed: 22.0,
                    });
                }
            }
            self.check_blast_zone(idx);
            return;
        }

        // Hitstun knockback flight
        if self.fighters[idx].hitstun > 0 {
            {
                let f = &mut self.fighters[idx];
                f.hitstun -= 1;
                f.shielding = false;
                f.attack_timer = 0;
                let spd = f.vx.hypot(f.vy);
                if !f.grounded && spd > 9.5 {
                    f.anim_state = AnimState::Tumble;
                    f.tumble_spin += 0.28;
                } else {
                    f.anim_state = AnimState::Hitstun;
                }
                if input.left {
                    f.vx -= 0.16;
                }
                if input.right {
                    f.vx += 0.16;
                }
                f.vx *= 0.986;
                f.vy = (f.vy + GRAVITY * 0.85).min(MAX_FALL + 5.0);
            }
            self.move_and_collide(idx);
            self.check_blast_zone(idx);
            return;
        }

        let level_spd = 1.0 + (self.fighters[idx].level.saturating_sub(1) as f32) * 0.025;
        let tf_spd = if self.fighters[idx].transform_timer > 0 {
            match self.fighters[idx].fighter_id {
                FighterId::NestorShores => 1.22,
                FighterId::JampieroFisico => 1.26,
            }
        } else {
            1.0
        };
        let boost = tf_spd
            * (if self.fighters[idx].speed_buff_timer > 0 { 1.32 } else { 1.0 })
            * level_spd;
        let speed = self.fighters[idx].stats.speed * 1.16 * boost;

        // Shielding / Air Dodge
        {
            let f = &mut self.fighters[idx];
            if input.shield && f.attack_timer == 0 && f.counter_timer == 0 {
                if f.grounded {
                    f.shielding = true;
                    if !f.was_shielding {
                        self.sound_events.push(SoundEvent::ShieldUp { pan });
                    }
                    f.shield_hp = (f.shield_hp - 0.55).max(0.0);
                    f.vx *= 0.72;
                    if f.shield_hp <= 0.0 {
                        f.shielding = false;
                        f.shield_broken = 120;
                        f.vy = -12.0;
                        self.vfx_events.push(VfxEvent::Popup {
                            x: f.x,
                            y: f.y - 54.0,
                            text: "¡ESCUDO ROTO!".into(),
                            color: 0xEF4444,
                        });
                        self.sound_events.push(SoundEvent::ShieldBreak { pan });
                    } else if (input.left || input.right) && f.dodge_cooldown == 0 {
                        let dir = if input.right { 1 } else { -1 };
                        f.facing = dir;
                        f.vx = (dir as f32) * 13.5;
                        f.dodge_timer = 14;
                        f.invuln = 14;
                        f.dodge_cooldown = 36;
                        f.shielding = false;
                        self.sound_events.push(SoundEvent::Dodge { pan });
                    }
                } else if input.just_shield && f.dodge_cooldown == 0 {
                    let mut dx: f32 = (if input.right { 1.0 } else { 0.0 }) - (if input.left { 1.0 } else { 0.0 });
                    let mut dy: f32 = (if input.down { 1.0 } else { 0.0 }) - (if input.up { 1.0 } else { 0.0 });
                    let len = dx.hypot(dy);
                    if len > 0.0 {
                        dx /= len;
                        dy /= len;
                    }
                    f.vx = dx * 12.0;
                    f.vy = dy * 10.5;
                    f.dodge_timer = 14;
                    f.invuln = 15;
                    f.dodge_cooldown = 44;
                    self.sound_events.push(SoundEvent::Dodge { pan });
                }
            } else {
                f.shielding = false;
                f.shield_hp = (f.shield_hp + 0.35).min(100.0);
            }
        }

        // Movement, Jumps & 3-Attack System
        let mut power_to_trigger: Option<PowerSlot> = None;
        let mut start_melee = false;

        {
            let f = &mut self.fighters[idx];
            if !f.shielding && f.counter_timer == 0 {
                let accel = if f.grounded { 2.15 } else { 0.96 };
                let analog_mag = if input.move_x.abs() > 0.01 {
                    input.move_x.abs().clamp(0.45, 1.0)
                } else {
                    1.0
                };
                let target_max_spd = speed * analog_mag;

                if input.left && !input.right {
                    let turning = f.grounded && f.vx > 3.2;
                    let step_accel = if turning { accel * 1.4 } else { accel };
                    f.vx = (f.vx - step_accel).max(-target_max_spd);
                    if f.attack_timer == 0 {
                        f.facing = -1;
                    }
                    if turning {
                        self.vfx_events.push(VfxEvent::FootDust {
                            x: f.x,
                            y: f.y + f.h * 0.5,
                            vx: f.vx,
                            count: 4,
                        });
                        self.sound_events.push(SoundEvent::Skid { pan });
                    }
                } else if input.right && !input.left {
                    let turning = f.grounded && f.vx < -3.2;
                    let step_accel = if turning { accel * 1.4 } else { accel };
                    f.vx = (f.vx + step_accel).min(target_max_spd);
                    if f.attack_timer == 0 {
                        f.facing = 1;
                    }
                    if turning {
                        self.vfx_events.push(VfxEvent::FootDust {
                            x: f.x,
                            y: f.y + f.h * 0.5,
                            vx: f.vx,
                            count: 4,
                        });
                        self.sound_events.push(SoundEvent::Skid { pan });
                    }
                } else {
                    f.vx *= if f.grounded { 0.70 } else { 0.93 };
                    if f.vx.abs() < 0.15 {
                        f.vx = 0.0;
                    }
                }

                if input.just_down && f.grounded {
                    f.drop_through_timer = 15;
                    if let Some(pi) = f.standing_platform {
                        if self.platforms.get(pi).is_some_and(|p| !p.solid) {
                            self.sound_events.push(SoundEvent::DropThrough { pan });
                        }
                    }
                }

                // Jump & Multi-Jump with Coyote Time + Input Buffer
                let can_ground_jump = f.grounded || f.coyote_timer > 0;
                if f.input_buf.jump > 0 && (can_ground_jump || f.jumps_left > 0) {
                    let is_air_jump = !can_ground_jump;
                    let jump_mult = if f.speed_buff_timer > 0 { 1.14 } else { 1.0 };
                    // Final air jump gets a strong vertical recovery boost so the Jump button alone
                    // always handles comfortable recovery back to the stage (pure 4-button layout!)
                    let is_final_air_jump = is_air_jump && f.jumps_left <= 1;
                    let air_jump_mult = if is_final_air_jump {
                        1.06
                    } else if is_air_jump {
                        0.95
                    } else {
                        1.0
                    };
                    f.vy = -f.stats.jump_power * 1.13 * jump_mult * air_jump_mult;
                    f.grounded = false;
                    f.coyote_timer = 0;
                    f.standing_platform = None;
                    // Modo Alien (Néstor Fase 2) grants 4 total jumps (cosmic low-gravity mobility!)
                    let effective_max_jumps = if f.transform_timer > 0 && f.fighter_id == FighterId::NestorShores {
                        f.stats.max_jumps.saturating_add(1)
                    } else {
                        f.stats.max_jumps
                    };
                    f.jumps_left = if is_air_jump {
                        f.jumps_left.saturating_sub(1)
                    } else {
                        effective_max_jumps.saturating_sub(1)
                    };
                    f.input_buf.jump = 0;
                    f.squash_x = 0.78;
                    f.squash_y = 1.26;
                    if is_air_jump {
                        f.double_jump_timer = 20;
                        self.sound_events
                            .push(SoundEvent::AirJump { pan, heavy: heavy_body });
                        self.vfx_events.push(VfxEvent::JumpRing {
                            x: f.x,
                            y: f.y + f.h * 0.5,
                            max_r: 66.0,
                            color: f.accent_color,
                        });
                        self.vfx_events.push(VfxEvent::WindRibbon {
                            x: f.x,
                            y: f.y + f.h * 0.25,
                            r: 24.0,
                            grow: 54.0,
                            color: 0xFFFFFF,
                            thick: 5.5,
                        });
                    } else {
                        self.sound_events
                            .push(SoundEvent::Jump { pan, heavy: heavy_body });
                        self.vfx_events.push(VfxEvent::FootDust {
                            x: f.x,
                            y: f.y + f.h * 0.5,
                            vx: f.vx,
                            count: 6,
                        });
                    }
                }

                // Pure 4-Button Combat System (1 Button = 1 Single Pure Function!):
                //   1. BTN_ATTACK   -> Basic melee combo (1-2-3 + directional)
                //   2. BTN_SPECIAL  -> ALWAYS Unique Attack (NEVER hijacked by Up-Special in midair!)
                //   3. BTN_JUMP     -> Jump & multi-jump recovery
                //   4. BTN_ULTIMATE -> ONLY Bloody Roar Phase 2 Transformation at 100% (does nothing while charging!)
                if f.attack_timer == 0 {
                    if f.input_buf.ultimate > 0 {
                        f.input_buf.ultimate = 0;
                        if f.transform_timer == 0 && f.ult_meter >= 100.0 && f.cooldowns.ultimate == 0.0 {
                            power_to_trigger = Some(PowerSlot::Ultimate);
                        }
                    } else if f.input_buf.special > 0 {
                        if f.cooldowns.neutral == 0.0 {
                            f.input_buf.special = 0;
                            power_to_trigger = Some(PowerSlot::Neutral);
                        }
                    } else if f.input_buf.attack > 0 {
                        f.input_buf.attack = 0;
                        start_melee = true;
                    }
                }
            }
        }

        if let Some(slot) = power_to_trigger {
            self.trigger_power(idx, slot, input);
        } else if start_melee {
            self.start_melee_attack(idx, input);
        }

        // Active melee attack frames (sincronizados exactamente con el snap 1-frame de skeleton.rs!)
        let check_melee = {
            let f = &mut self.fighters[idx];
            if f.attack_timer > 0 {
                f.attack_timer -= 1;
                let progress = 1.0 - (f.attack_timer as f64) / (f.attack_duration.max(1) as f64);
                f.attack_kind != Some(AttackKind::Power) && (0.15..=0.70).contains(&progress)
            } else {
                false
            }
        };
        if check_melee {
            self.process_melee_hitbox(idx);
        }

        // Stage Wind Push (Cumbre del Ávila)
        if self.wind_force != 0.0 && !self.fighters[idx].shielding {
            let mult = if self.fighters[idx].grounded { 0.35 } else { 0.85 };
            self.fighters[idx].vx += self.wind_force * mult;
        }

        // Gravity & fast-fall
        {
            let f = &mut self.fighters[idx];
            let fast_falling = !f.grounded && input.down && f.vy > 0.0;
            if fast_falling && !f.was_fast_falling && f.vy > 6.5 {
                self.sound_events.push(SoundEvent::FastFall { pan });
            }
            f.was_fast_falling = fast_falling;
            // Modo Alien (Néstor Fase 2): lighter alien levitation gravity unless fast-falling!
            let alien_grav = if !fast_falling
                && f.transform_timer > 0
                && f.fighter_id == FighterId::NestorShores
            {
                0.86
            } else {
                1.0
            };
            let grav = GRAVITY * alien_grav * if fast_falling { 1.45 } else { 1.0 };
            let cap = if fast_falling { FAST_FALL } else { MAX_FALL };
            f.vy = (f.vy + grav).min(cap);
            f.pre_land_vy = f.vy;
        }

        self.move_and_collide(idx);

        // Landing impact juice & animation state selection
        {
            let f = &mut self.fighters[idx];
            if !f.was_grounded && f.grounded {
                let impact = (f.pre_land_vy / 16.0).clamp(0.25, 1.0);
                f.squash_x = 1.18 + impact * 0.16;
                f.squash_y = 0.84 - impact * 0.12;
                f.land_timer = if impact > 0.55 { 10 } else { 7 };
                f.double_jump_timer = 0;
                self.vfx_events.push(VfxEvent::FootDust {
                    x: f.x,
                    y: f.y + f.h * 0.5,
                    vx: f.vx,
                    count: if impact > 0.7 { 9 } else { 6 },
                });
                self.sound_events.push(SoundEvent::Land {
                    impact,
                    surface: stage_theme,
                    heavy: heavy_body,
                    pan,
                });
            }

            if f.attack_timer > 0 {
                f.anim_state = if f.attack_kind == Some(AttackKind::Power) {
                    AnimState::Power
                } else {
                    AnimState::Attack
                };
            } else if f.shielding {
                f.anim_state = AnimState::Shield;
            } else if !f.grounded {
                f.anim_state = if f.double_jump_timer > 0 {
                    AnimState::DoubleJump
                } else if f.vy < 1.0 {
                    AnimState::Jump
                } else {
                    AnimState::Fall
                };
            } else if f.vx.abs() > 0.9 {
                f.anim_state = AnimState::Run;
                // True stride-matched cadence (~2.5-2.9 full cycles/sec at sprint = 5-6 real footsteps/sec!)
                f.run_cycle += f.vx.abs() * 0.0058;
                let beat = (f.run_cycle * 2.0).floor() as i32;
                if beat != f.last_step_beat && f.vx.abs() > 2.4 {
                    f.last_step_beat = beat;
                    self.sound_events.push(SoundEvent::Step {
                        surface: stage_theme,
                        heavy: heavy_body,
                        pan,
                    });
                }
                if f.step_dust_cooldown == 0 && f.vx.abs() > 3.1 {
                    f.step_dust_cooldown = 7;
                    self.vfx_events.push(VfxEvent::FootDust {
                        x: f.x,
                        y: f.y + f.h * 0.5,
                        vx: f.vx,
                        count: 1,
                    });
                }
            } else if f.land_timer > 0 {
                f.anim_state = AnimState::Land;
            } else if f.taunt_timer > 0 {
                f.anim_state = AnimState::Taunt;
            } else {
                f.anim_state = AnimState::Idle;
            }

            let target_tilt = match f.anim_state {
                AnimState::Run => (f.vx / speed) * 0.12,
                AnimState::Jump | AnimState::Fall => (f.vx / speed) * 0.16,
                _ => 0.0,
            };
            f.smooth_tilt += (target_tilt - f.smooth_tilt) * 0.18;
        }

        self.check_ledge_grab(idx, input);
        self.check_blast_zone(idx);
    }

    pub(crate) fn start_melee_attack(&mut self, idx: usize, input: ResolvedInput) {
        let pan = self.pan_of(self.fighters[idx].x);
        let f = &mut self.fighters[idx];
        f.attack_hit_mask = 0;

        let kind;
        if input.up {
            kind = AttackKind::Up;
            f.attack_duration = 20;
            f.combo_step = 0;
            f.combo_window = 0;
        } else if input.down && !f.grounded {
            kind = AttackKind::Down;
            f.attack_duration = 22;
            f.combo_step = 0;
            f.combo_window = 0;
        } else if !f.grounded {
            // Ataque aéreo frontal: patada voladora dedicada en el aire!
            kind = AttackKind::Forward;
            f.attack_duration = 20;
            f.vx += (f.facing as f32) * 3.6;
            f.combo_step = 0;
            f.combo_window = 0;
        } else if f.vx.abs() > 4.8 && f.combo_window == 0 {
            kind = AttackKind::Forward;
            f.attack_duration = 21;
            f.vx += (f.facing as f32) * 5.8;
            f.combo_step = 1;
            f.combo_window = 36;
            self.vfx_events.push(VfxEvent::WindRibbon {
                x: f.x,
                y: f.y,
                r: 20.0,
                grow: 44.0,
                color: 0xE0F2FE,
                thick: 5.0,
            });
        } else {
            let next_step = if f.combo_window > 0 {
                (f.combo_step % 3) + 1
            } else {
                1
            };
            f.combo_step = next_step;
            match next_step {
                1 => {
                    // Golpe 1: Jab recto rápido con paso adelante que traba al rival para encadenar combo
                    kind = AttackKind::Jab;
                    f.attack_duration = 14;
                    f.combo_window = 38;
                    f.vx += (f.facing as f32) * 3.4;
                }
                2 => {
                    // Golpe 2: Cruzado izquierdo con giro de cintura preparando el remate
                    kind = AttackKind::Combo2;
                    f.attack_duration = 16;
                    f.combo_window = 40;
                    f.vx += (f.facing as f32) * 4.4;
                }
                _ => {
                    // Golpe 3: Patada Alta / Giratoria rematadora con gran alcance y empuje explosivo!
                    kind = AttackKind::Combo3;
                    f.attack_duration = 23;
                    f.combo_window = 0;
                    f.combo_step = 0;
                    f.vx += (f.facing as f32) * 6.4;
                    self.vfx_events.push(VfxEvent::WindRibbon {
                        x: f.x + (f.facing as f32) * 18.0,
                        y: f.y,
                        r: 26.0,
                        grow: 64.0,
                        color: 0xFDE047,
                        thick: 7.0,
                    });
                }
            }
        }

        f.attack_kind = Some(kind);
        f.attack_timer = f.attack_duration;
        if kind == AttackKind::Combo3 {
            f.squash_x = 1.32;
            f.squash_y = 0.80;
        } else {
            f.squash_x = 1.22;
            f.squash_y = 0.86;
        }
        self.sound_events.push(SoundEvent::Whiff {
            kind,
            tiger: f.transform_timer > 0,
            pan,
        });
    }

    pub(crate) fn process_melee_hitbox(&mut self, idx: usize) {
        let f = &self.fighters[idx];
        let level_atk = 1.0 + (f.level.saturating_sub(1) as f32) * 0.045;
        let buff_atk = if f.power_buff_timer > 0 { 1.42 } else { 1.0 };
        let tf_atk = if f.transform_timer > 0 {
            match f.fighter_id {
                FighterId::NestorShores => 1.22,
                FighterId::JampieroFisico => 1.32,
            }
        } else {
            1.0
        };
        let atk_mult = f.stats.attack_power * tf_atk * level_atk * buff_atk;
        let tf_kb = if f.transform_timer > 0 && f.fighter_id == FighterId::JampieroFisico {
            1.16
        } else {
            1.0
        };
        let kb_mult = (if f.power_buff_timer > 0 { 1.25 } else { 1.0 }) * tf_kb;
        let reach = f.w * 1.3;
        let pi = std::f32::consts::PI;

        let hbox = match f.attack_kind {
            Some(AttackKind::Up) => MeleeHitbox {
                x: f.x - f.w * 0.85,
                y: f.y - f.h * 1.12,
                w: f.w * 1.7,
                h: f.h * 0.92,
                damage: (9.0 * atk_mult).round(),
                kb: 1.02 * kb_mult,
                angle: -std::f32::consts::FRAC_PI_2 + (f.facing as f32) * 0.18,
                color: f.accent_color,
            },
            Some(AttackKind::Down) => MeleeHitbox {
                x: f.x - f.w * 0.74,
                y: f.y + f.h * 0.1,
                w: f.w * 1.48,
                h: f.h * 0.92,
                damage: (12.0 * atk_mult).round(),
                kb: 1.2 * kb_mult,
                angle: std::f32::consts::FRAC_PI_2,
                color: f.accent_color,
            },
            Some(AttackKind::Combo3) => MeleeHitbox {
                x: if f.facing > 0 { f.x - 4.0 } else { f.x - reach - 34.0 },
                y: f.y - f.h * 0.60,
                w: reach + 38.0,
                h: f.h * 1.10,
                damage: (13.0 * atk_mult).round(),
                kb: 1.44 * kb_mult,
                angle: if f.facing > 0 { -0.48 } else { pi + 0.48 },
                color: 0xFACC15,
            },
            Some(AttackKind::Combo2) => MeleeHitbox {
                x: if f.facing > 0 { f.x } else { f.x - reach - 18.0 },
                y: f.y - f.h * 0.46,
                w: reach + 18.0,
                h: f.h * 0.88,
                damage: (8.0 * atk_mult).round(),
                kb: 0.46 * kb_mult,
                angle: if f.facing > 0 { -0.18 } else { pi + 0.18 },
                color: 0x38BDF8,
            },
            Some(AttackKind::Forward) => MeleeHitbox {
                x: if f.facing > 0 { f.x } else { f.x - reach - 26.0 },
                y: f.y - f.h * 0.48,
                w: reach + 26.0,
                h: f.h * 0.94,
                damage: (11.0 * atk_mult).round(),
                kb: 1.18 * kb_mult,
                angle: if f.facing > 0 { -0.44 } else { pi + 0.44 },
                color: f.accent_color,
            },
            _ => MeleeHitbox {
                x: if f.facing > 0 { f.x } else { f.x - reach - 10.0 },
                y: f.y - f.h * 0.40,
                w: reach + 10.0,
                h: f.h * 0.80,
                damage: (6.0 * atk_mult).round(),
                kb: 0.36 * kb_mult,
                angle: if f.facing > 0 { -0.14 } else { pi + 0.14 },
                color: f.accent_color,
            },
        };
        self.check_melee_hitbox(idx, hbox);
    }

    pub(crate) fn check_melee_hitbox(&mut self, attacker_idx: usize, hbox: MeleeHitbox) {
        let count = self.fighters.len();
        for target_idx in 0..count {
            if target_idx == attacker_idx || self.fighters[target_idx].eliminated {
                continue;
            }
            let mask_bit = 1u8 << (target_idx as u8);
            if (self.fighters[attacker_idx].attack_hit_mask & mask_bit) != 0 {
                continue;
            }
            let t = &self.fighters[target_idx];
            let tx = t.x - t.w * 0.5;
            let ty = t.y - t.h * 0.5;
            if hbox.x < tx + t.w
                && hbox.x + hbox.w > tx
                && hbox.y < ty + t.h
                && hbox.y + hbox.h > ty
            {
                self.fighters[attacker_idx].attack_hit_mask |= mask_bit;
                self.apply_hit(
                    Some(attacker_idx as u8),
                    target_idx,
                    hbox.damage,
                    hbox.kb,
                    hbox.angle,
                    hbox.color,
                    0,
                );
            }
        }
    }

    pub(crate) fn trigger_power(&mut self, idx: usize, slot: PowerSlot, input: ResolvedInput) {
        let is_ult = slot == PowerSlot::Ultimate;
        let fighter_id = self.fighters[idx].fighter_id;
        let spec = fighter_id.spec();
        let power = self.fighters[idx].powers.by_slot(slot).clone();
        let transformed = self.fighters[idx].transform_timer > 0;
        let is_beast_drive = is_ult && transformed && power.kind == PowerType::Transform;
        let effective = power.scaled(is_ult, transformed);

        let (fx, fy, fw, fh, facing) = {
            let f = &mut self.fighters[idx];
            f.cooldowns.set(slot, if is_beast_drive { 1.2 } else { power.cooldown.max(0.4) });
            if is_beast_drive {
                // Bloody Roar Beast Drive consumes remaining Phase 2 energy for a dramatic finisher!
                f.transform_timer = 0;
                f.ult_meter = 0.0;
                f.invuln = f.invuln.max(24);
                self.vfx_events.push(VfxEvent::Popup {
                    x: f.x,
                    y: f.y - f.h * 0.98,
                    text: format!("¡{}!", spec.beast_drive_name.to_uppercase()),
                    color: spec.transform_color,
                });
                self.hitstop = self.hitstop.max(6);
                self.shake = self.shake.max(13.0);
                self.camera_punch = self.camera_punch.max(0.15);
            } else if is_ult {
                f.ult_meter = 0.0;
                self.vfx_events.push(VfxEvent::Popup {
                    x: f.x,
                    y: f.y - f.h * 0.95,
                    text: format!("¡{}!", power.name.to_uppercase()),
                    color: power.color,
                });
                self.shake = self.shake.max(11.0);
                self.camera_punch = self.camera_punch.max(0.13);
            } else {
                let label = if transformed && slot == PowerSlot::Neutral {
                    match fighter_id {
                        FighterId::NestorShores => "Onda Calígulas".to_string(),
                        FighterId::JampieroFisico => "Zarpa Ígnea".to_string(),
                    }
                } else {
                    power.name.clone()
                };
                self.vfx_events.push(VfxEvent::Popup {
                    x: f.x,
                    y: f.y - f.h * 0.85,
                    text: label,
                    color: if transformed { spec.transform_color } else { power.color },
                });
            }
            f.attack_hit_mask = 0;
            f.attack_kind = Some(AttackKind::Power);
            f.power_anim_kind = match slot {
                PowerSlot::Ultimate => PowerAnimKind::Ultimate,
                PowerSlot::Up => PowerAnimKind::Up,
                PowerSlot::Neutral => PowerAnimKind::Neutral,
            };
            f.attack_duration = if is_ult { 28 } else { 22 };
            f.attack_timer = f.attack_duration;
            f.squash_x = 1.18;
            f.squash_y = 0.88;
            (f.x, f.y, f.w, f.h, f.facing)
        };

        let pan = self.pan_of(fx);
        let owner = idx as u8;
        let dir_f = facing as f32;

        match power.kind {
            PowerType::MusicNotes => {
                // In Modo Alien (Phase 2), Notas Musicales evolves into Onda Calígulas (4 piercing mint-gold notes!)
                let alien_upgrade = transformed && fighter_id == FighterId::NestorShores;
                let count = if is_ult { 7 } else if alien_upgrade { 4 } else { 3 };
                for i in 0..count {
                    let fi = i as f32;
                    let half = (count - 1) as f32 * 0.5;
                    let spread = (fi - half) * if is_ult { 0.15 } else { 0.13 };
                    let speed = effective.speed * (if alien_upgrade { 1.12 } else { 1.0 }) * (0.9 + ((i % 3) as f32) * 0.12);
                    let start_y = fy - 10.0 + (fi - half) * 16.0;
                    let note_col = if alien_upgrade {
                        if i % 2 == 0 { 0x28E0B0 } else { 0xFFD60A }
                    } else if i % 2 == 0 {
                        effective.color
                    } else {
                        0xFFFFFF
                    };
                    self.projectiles.push(Projectile {
                        owner,
                        kind: ProjectileKind::MusicNote {
                            glyph_index: (i % 3) as u8,
                        },
                        x: fx + dir_f * (fw * 0.72 + fi * 12.0),
                        y: start_y,
                        base_y: start_y,
                        vx: dir_f * speed,
                        vy: spread * 5.8,
                        wave_amp: if is_ult { 20.0 } else if alien_upgrade { 16.0 } else { 13.0 },
                        wave_freq: 0.22 + ((i % 2) as f32) * 0.06,
                        phase: fi * 1.1,
                        age: 0,
                        radius: (effective.size * if is_ult { 1.2 } else if alien_upgrade { 1.12 } else { 1.0 }).max(16.0),
                        damage: effective.damage,
                        kb: effective.knockback * if alien_upgrade { 1.15 } else { 1.0 },
                        color: note_col,
                        life: if is_ult { 145 } else if alien_upgrade { 125 } else { 105 },
                        pierce: is_ult || alien_upgrade,
                        hit_mask: 0,
                    });
                }
                self.sound_events.push(SoundEvent::MusicNotes { is_ult: is_ult || alien_upgrade, pan });
            }
            PowerType::FreezeFlash => {
                let freeze_frames = if is_ult { 170 } else { 125 };
                let flash_x = fx + dir_f * (fw * 0.7);
                let mut sw_pow = effective.clone();
                sw_pow.size = sw_pow.size.max(135.0);
                if sw_pow.banner.is_empty() {
                    sw_pow.banner = "CENSURADO".into();
                }
                self.spawn_shockwave(Some(owner), &sw_pow, flash_x, fy - 4.0, freeze_frames);
                self.shake = self.shake.max(if is_ult { 11.0 } else { 7.0 });
                self.sound_events.push(SoundEvent::CameraFlash { is_ult, pan });
            }
            PowerType::Projectile => {
                self.projectiles.push(Projectile {
                    owner,
                    kind: ProjectileKind::Energy,
                    x: fx + dir_f * (fw * 0.65),
                    y: fy - 4.0,
                    base_y: fy - 4.0,
                    vx: dir_f * effective.speed,
                    vy: 0.0,
                    wave_amp: 0.0,
                    wave_freq: 0.0,
                    phase: 0.0,
                    age: 0,
                    radius: effective.size,
                    damage: effective.damage,
                    kb: effective.knockback,
                    color: effective.color,
                    life: 120,
                    pierce: is_ult,
                    hit_mask: 0,
                });
                self.sound_events.push(SoundEvent::MusicNotes { is_ult, pan });
            }
            PowerType::Barrage => {
                for a in [-0.22_f32, -0.07, 0.07, 0.22] {
                    let dir = if facing > 0 { a } else { std::f32::consts::PI - a };
                    self.projectiles.push(Projectile {
                        owner,
                        kind: ProjectileKind::Energy,
                        x: fx + dir_f * (fw * 0.55),
                        y: fy - 4.0,
                        base_y: fy - 4.0,
                        vx: dir.cos() * effective.speed,
                        vy: dir.sin() * effective.speed,
                        wave_amp: 0.0,
                        wave_freq: 0.0,
                        phase: 0.0,
                        age: 0,
                        radius: (effective.size * 0.8).max(10.0),
                        damage: effective.damage,
                        kb: effective.knockback,
                        color: effective.color,
                        life: 85,
                        pierce: false,
                        hit_mask: 0,
                    });
                }
                self.sound_events.push(SoundEvent::MusicNotes { is_ult, pan });
            }
            PowerType::Beam => {
                let length = 680.0 + effective.speed * 22.0;
                self.beams.push(Beam {
                    owner,
                    x: fx + dir_f * (fw * 0.5),
                    y: fy - 4.0,
                    dir: facing,
                    length,
                    thickness: effective.size * 1.5,
                    damage: effective.damage,
                    kb: effective.knockback,
                    color: effective.color,
                    life: 24,
                    max_life: 24,
                    hit_mask: 0,
                });
                self.fighters[idx].vx -= dir_f * 5.2;
                self.shake = self.shake.max(9.0);
                self.sound_events.push(SoundEvent::Beam { pan });
            }
            PowerType::Teleport => {
                let mut dx = (if input.right { 1.0 } else { 0.0 }) - (if input.left { 1.0 } else { 0.0 });
                let mut dy = (if input.down { 1.0 } else { 0.0 }) - (if input.up { 1.0 } else { 0.0 });
                if dx == 0.0 && dy == 0.0 {
                    dx = if slot == PowerSlot::Up { dir_f * 0.35 } else { dir_f };
                    dy = if slot == PowerSlot::Up { -1.0 } else { -0.15 };
                }
                let len = dx.hypot(dy).max(1.0);
                let dist = 175.0 + effective.speed * 7.0;
                self.vfx_events.push(VfxEvent::Afterimage {
                    x: fx,
                    y: fy,
                    w: fw,
                    h: fh,
                    facing,
                    color: effective.color,
                });
                self.vfx_events.push(VfxEvent::Burst {
                    x: fx,
                    y: fy,
                    color: effective.color,
                    count: 14,
                });
                let new_x = fx + (dx / len) * dist;
                let new_y = fy + (dy / len) * dist;
                {
                    let f = &mut self.fighters[idx];
                    f.x = new_x;
                    f.y = new_y;
                    f.vx = (dx / len) * 6.0;
                    f.vy = (dy / len) * 6.0 - 3.5;
                    f.invuln = f.invuln.max(16);
                }
                let mut sw_pow = effective.clone();
                sw_pow.size = (sw_pow.size * 1.35).max(68.0);
                self.spawn_shockwave(Some(owner), &sw_pow, new_x, new_y, 0);
                self.sound_events.push(SoundEvent::GlamWarp {
                    pan: self.pan_of(new_x),
                });
            }
            PowerType::DashStrike => {
                // In Modo Tigre (Phase 2), Embestida Feroz upgrades into Zarpa Ígnea (longer, faster, stronger!)
                let tiger_upgrade = transformed && fighter_id == FighterId::JampieroFisico;
                let up_bias = if slot == PowerSlot::Up || input.up {
                    -0.68
                } else {
                    -0.05
                };
                let spd_mult = if tiger_upgrade { 1.16 } else { 1.0 };
                let mut dash_pow = effective;
                if tiger_upgrade {
                    dash_pow.damage = (dash_pow.damage * 1.15).round();
                    dash_pow.knockback *= 1.18;
                }
                let f = &mut self.fighters[idx];
                f.vx = dir_f * (dash_pow.speed * 1.2 * spd_mult);
                f.vy = up_bias * dash_pow.speed * 1.12;
                f.dash_strike_timer = if tiger_upgrade { 18 } else { 15 };
                f.dash_power = Some(dash_pow);
                f.invuln = f.invuln.max(if tiger_upgrade { 18 } else { 14 });
                self.sound_events.push(SoundEvent::MeatDash { pan });
            }
            PowerType::Shockwave => {
                self.spawn_shockwave(Some(owner), &effective, fx, fy, 0);
                let clear_r = effective.size * 1.2;
                self.projectiles
                    .retain(|p| p.owner == owner || (p.x - fx).hypot(p.y - fy) > clear_r);
                self.shake = self.shake.max(8.0);
                self.sound_events.push(SoundEvent::HitHeavy {
                    pan,
                    launch_speed: 20.0,
                });
            }
            PowerType::MeteorSlam => {
                let f = &mut self.fighters[idx];
                f.vy = -12.0;
                f.vx = dir_f * 5.0;
                f.meteor_active = true;
                f.meteor_power = Some(effective);
                self.sound_events.push(SoundEvent::AirJump {
                    pan,
                    heavy: f.is_heavy(),
                });
            }
            PowerType::Transform => {
                if is_beast_drive {
                    // Bloody Roar BEAST DRIVE finishers!
                    match fighter_id {
                        FighterId::NestorShores => {
                            // Sinfonía Calígulas: 7-note piercing mint-gold fan + cosmic shockwave!
                            let count = 7;
                            for i in 0..count {
                                let fi = i as f32;
                                let half = (count - 1) as f32 * 0.5;
                                let spread = (fi - half) * 0.16;
                                let speed = 16.5 * (0.92 + ((i % 3) as f32) * 0.12);
                                let start_y = fy - 12.0 + (fi - half) * 18.0;
                                self.projectiles.push(Projectile {
                                    owner,
                                    kind: ProjectileKind::MusicNote {
                                        glyph_index: (i % 3) as u8,
                                    },
                                    x: fx + dir_f * (fw * 0.72 + fi * 12.0),
                                    y: start_y,
                                    base_y: start_y,
                                    vx: dir_f * speed,
                                    vy: spread * 6.0,
                                    wave_amp: 22.0,
                                    wave_freq: 0.24 + ((i % 2) as f32) * 0.05,
                                    phase: fi * 1.0,
                                    age: 0,
                                    radius: 26.0,
                                    damage: 16.0,
                                    kb: 1.52,
                                    color: if i % 2 == 0 { 0x28E0B0 } else { 0xFFD60A },
                                    life: 150,
                                    pierce: true,
                                    hit_mask: 0,
                                });
                            }
                            let mut sw = effective.clone();
                            sw.color = 0x28E0B0;
                            sw.damage = 14.0;
                            sw.knockback = 1.45;
                            sw.size = 135.0;
                            self.spawn_shockwave(Some(owner), &sw, fx, fy, 0);
                            self.sound_events.push(SoundEvent::MusicNotes { is_ult: true, pan });
                            self.sound_events.push(SoundEvent::SubwooferBoom { pan });
                        }
                        FighterId::JampieroFisico => {
                            // Furia del Tigre: blazing seismic tiger comet lunge + explosive roar blast!
                            let mut drive = effective.clone();
                            drive.color = 0xF97316;
                            drive.damage = 22.0;
                            drive.knockback = 1.62;
                            drive.speed = 21.0;
                            {
                                let f = &mut self.fighters[idx];
                                f.vx = dir_f * 24.5;
                                f.vy = -1.6;
                                f.dash_strike_timer = 19;
                                f.dash_power = Some(drive.clone());
                                f.attack_kind = Some(AttackKind::Dash);
                                f.invuln = f.invuln.max(22);
                            }
                            let mut sw = drive;
                            sw.damage = 14.0;
                            sw.size = 140.0;
                            self.spawn_shockwave(Some(owner), &sw, fx, fy, 0);
                            self.sound_events.push(SoundEvent::TigerRoar { pan });
                            self.sound_events.push(SoundEvent::MeatDash { pan });
                        }
                    }
                } else {
                    // Activate Phase 2 Transformation (10s base + extended by hits!)
                    let dur = 600;
                    {
                        let f = &mut self.fighters[idx];
                        f.transform_timer = dur;
                        f.transform_color = Some(spec.transform_color);
                        f.invuln = f.invuln.max(30);
                        // Refill air jumps cleanly when transforming into Modo Alien!
                        if fighter_id == FighterId::NestorShores {
                            f.jumps_left = f.jumps_left.max(f.stats.max_jumps);
                        }
                    }
                    self.hitstop = self.hitstop.max(6);
                    let mut sw_pow = effective.clone();
                    sw_pow.color = spec.transform_color;
                    sw_pow.damage = (effective.damage * 0.6).round();
                    sw_pow.size = 125.0;
                    self.spawn_shockwave(Some(owner), &sw_pow, fx, fy, 0);
                    self.vfx_events.push(VfxEvent::Burst {
                        x: fx,
                        y: fy,
                        color: spec.transform_color,
                        count: 20,
                    });
                    match fighter_id {
                        FighterId::NestorShores => {
                            self.sound_events.push(SoundEvent::GlamWarp { pan });
                            self.sound_events.push(SoundEvent::SubwooferBoom { pan });
                        }
                        FighterId::JampieroFisico => {
                            self.sound_events.push(SoundEvent::TigerRoar { pan });
                        }
                    }
                }
            }
            PowerType::Summon => {
                self.summons.retain(|s| s.owner != owner);
                self.summons.push(Summon {
                    owner,
                    x: fx + dir_f * 56.0,
                    y: fy - 44.0,
                    vx: 0.0,
                    vy: 0.0,
                    radius: (effective.size * 0.8).max(16.0),
                    damage: effective.damage,
                    kb: effective.knockback,
                    speed: effective.speed,
                    color: effective.color,
                    life: 480,
                    fire_timer: 28,
                });
                self.vfx_events.push(VfxEvent::Burst {
                    x: fx + dir_f * 56.0,
                    y: fy - 44.0,
                    color: effective.color,
                    count: 14,
                });
                self.sound_events.push(SoundEvent::GlamWarp { pan });
            }
            PowerType::GravityWell => {
                self.gravity_wells.push(GravityWell {
                    owner,
                    x: fx + dir_f * 150.0,
                    y: fy - 12.0,
                    radius: effective.size.max(95.0),
                    damage: effective.damage,
                    kb: effective.knockback,
                    color: effective.color,
                    life: 135,
                    max_life: 135,
                });
                self.sound_events.push(SoundEvent::GlamWarp { pan });
            }
            PowerType::Counter => {
                let f = &mut self.fighters[idx];
                f.counter_timer = 28;
                f.counter_power = Some(effective);
                self.sound_events.push(SoundEvent::Counter { pan });
            }
            PowerType::RecoveryBoost => {
                {
                    let f = &mut self.fighters[idx];
                    f.vy = -(15.5 + effective.speed * 0.35);
                    let horiz = (if input.right { 1.0 } else { 0.0 }) - (if input.left { 1.0 } else { 0.0 });
                    f.vx = if horiz != 0.0 { horiz * 8.5 } else { dir_f * 4.5 };
                    f.grounded = false;
                    f.standing_platform = None;
                    f.invuln = f.invuln.max(14);
                }
                let mut sw_pow = effective.clone();
                sw_pow.size = (effective.size * 1.25).max(76.0);
                self.spawn_shockwave(Some(owner), &sw_pow, fx, fy + fh * 0.4, 0);
                self.sound_events.push(SoundEvent::RecoveryBoost { pan });
            }
        }
    }

    pub(crate) fn spawn_shockwave(
        &mut self,
        owner: Option<u8>,
        power: &PowerConfig,
        x: f32,
        y: f32,
        freeze_duration: u16,
    ) {
        let life = if freeze_duration > 0 { 28 } else { 20 };
        self.shockwaves.push(Shockwave {
            owner,
            x,
            y,
            radius: 14.0,
            max_radius: power.size.max(65.0),
            damage: power.damage,
            kb: power.knockback,
            color: power.color,
            freeze_duration,
            banner: power.banner.clone(),
            life,
            max_life: life,
            hit_mask: 0,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_hit(
        &mut self,
        attacker: Option<u8>,
        target_idx: usize,
        damage: f32,
        kb_scale: f32,
        angle: f32,
        color: u32,
        freeze_duration: u16,
    ) {
        if self.fighters[target_idx].invuln > 0 || self.fighters[target_idx].eliminated {
            return;
        }
        let (tx, ty) = (self.fighters[target_idx].x, self.fighters[target_idx].y);
        let pan = self.pan_of(tx);

        // Counter stance deflection
        if self.fighters[target_idx].counter_timer > 0 {
            if let Some(cp) = self.fighters[target_idx].counter_power.clone() {
                self.fighters[target_idx].counter_timer = 0;
                self.fighters[target_idx].invuln = 22;
                self.vfx_events.push(VfxEvent::Popup {
                    x: tx,
                    y: ty - 60.0,
                    text: "¡CONTRAATAQUE!".into(),
                    color: cp.color,
                });
                self.sound_events.push(SoundEvent::Counter { pan });
                let mut ret_pow = cp.clone();
                ret_pow.damage = cp.damage.max(damage * 1.5).round();
                ret_pow.knockback = cp.knockback.max(kb_scale * 1.4);
                ret_pow.size = (cp.size * 1.2).max(115.0);
                self.spawn_shockwave(Some(target_idx as u8), &ret_pow, tx, ty, 0);
                self.hitstop = self.hitstop.max(6);
                return;
            }
        }

        // Shield block
        if self.fighters[target_idx].shielding {
            let f = &mut self.fighters[target_idx];
            f.shield_hp = (f.shield_hp - damage * 1.7).max(0.0);
            f.vx += angle.cos() * 5.0;
            self.vfx_events.push(VfxEvent::Burst {
                x: tx,
                y: ty,
                color: 0x93C5FD,
                count: 9,
            });
            self.sound_events.push(SoundEvent::ShieldBlock {
                hp_ratio: f.shield_hp / 100.0,
                pan,
            });
            if f.shield_hp <= 0.0 {
                f.shielding = false;
                f.shield_broken = 120;
                f.vy = -12.0;
                self.vfx_events.push(VfxEvent::Popup {
                    x: tx,
                    y: ty - 54.0,
                    text: "¡ESCUDO ROTO!".into(),
                    color: 0xEF4444,
                });
                self.sound_events.push(SoundEvent::ShieldBreak { pan });
            }
            return;
        }

        let was_frozen = self.fighters[target_idx].freeze_timer > 0;
        let armor_mult = if self.fighters[target_idx].transform_timer > 0 {
            0.78
        } else {
            1.0
        };
        let applied_dmg = (damage * armor_mult).round() as u16;

        {
            let f = &mut self.fighters[target_idx];
            f.damage = f.damage.saturating_add(applied_dmg).min(999);
            f.last_hit_by = attacker;
            f.last_hit_timer = 320;
            f.flash_timer = 10;
            f.squash_x = 1.34;
            f.squash_y = 0.70;
            f.ult_meter = (f.ult_meter + damage * 0.9).min(100.0);
        }

        if let Some(att) = attacker {
            if att as usize != target_idx {
                if let Some(af) = self.fighters.get_mut(att as usize) {
                    if af.transform_timer > 0 {
                        // Bloody Roar momentum: landing hits in Phase 2 extends transformation by +0.6s (cap 12s)!
                        af.transform_timer = af.transform_timer.saturating_add(36).min(720);
                    } else {
                        af.ult_meter = (af.ult_meter + damage * 1.35).min(100.0);
                    }
                }
            }
        }

        // Freeze hit
        if freeze_duration > 0 {
            let f = &mut self.fighters[target_idx];
            f.freeze_timer = f.freeze_timer.max(freeze_duration);
            f.vx = angle.cos() * 2.8;
            f.vy = -2.5;
            f.hitstun = 10;
            self.hitstop = self.hitstop.max(5);
            self.shake = self.shake.max(7.0);
            self.vfx_events.push(VfxEvent::Burst {
                x: tx,
                y: ty,
                color: 0xBAE6FD,
                count: 20,
            });
            self.vfx_events.push(VfxEvent::Popup {
                x: tx,
                y: ty - 54.0,
                text: "¡CONGELADO!".into(),
                color: 0xE0F2FE,
            });
            self.sound_events.push(SoundEvent::IceFreeze { pan });
            return;
        }

        let shatter_bonus = if was_frozen {
            self.fighters[target_idx].freeze_timer = 0;
            self.vfx_events.push(VfxEvent::Burst {
                x: tx,
                y: ty,
                color: 0xE0F2FE,
                count: 24,
            });
            self.vfx_events.push(VfxEvent::Popup {
                x: tx,
                y: ty - 60.0,
                text: "¡HIELO ROTO!".into(),
                color: 0xBAE6FD,
            });
            self.sound_events.push(SoundEvent::IceShatter { pan });
            1.28
        } else {
            1.0
        };

        // Classic Smash Bros. knockback scaled for 3400px panoramic arenas
        let pct = self.fighters[target_idx].damage as f32;
        let weight = self.fighters[target_idx].stats.weight.max(1.0);
        let raw_kb = (((((pct / 9.5 + (pct * damage) / 20.0) * (200.0 / (weight + 100.0)) * 1.45)
            + 16.0)
            * kb_scale
            * shatter_bonus)
            * 0.24
            + 5.0)
            * armor_mult;
        let launch_speed = raw_kb.min(42.0);

        {
            let f = &mut self.fighters[target_idx];
            // Modo Tigre light super-armor: resists hitstun from light pokes (< 8 dmg) while attacking!
            let tiger_super_armor = f.transform_timer > 0
                && f.fighter_id == FighterId::JampieroFisico
                && f.attack_timer > 0
                && damage < 8.0;
            if tiger_super_armor {
                f.vx += angle.cos() * (launch_speed * 0.25);
            } else {
                // Los golpes ligeros de combo (Jab / Combo2) a porcentaje bajo-medio traban al rival a distancia
                // de combo real en vez de mandarlo lejos antes de que entre la patada rematadora!
                let combo_linker = kb_scale <= 0.56 && launch_speed < 9.5;
                f.vx = angle.cos() * launch_speed * if combo_linker { 0.68 } else { 1.0 };
                let up_lift = if angle.sin() > 0.5 {
                    0.0
                } else if combo_linker {
                    0.95
                } else {
                    2.6
                };
                f.vy = angle.sin() * launch_speed - up_lift;
                if !combo_linker {
                    f.grounded = false;
                    f.standing_platform = None;
                }
                f.hitstun = if combo_linker {
                    ((launch_speed * 2.25).round() as u16).clamp(16, 26)
                } else {
                    ((launch_speed * 1.95).round() as u16).clamp(12, 60)
                };
            }
        }

        let heavy = damage >= 13.0 || launch_speed >= 18.0;
        let medium = !heavy && (damage >= 8.0 || launch_speed >= 10.5);
        self.hitstop = self.hitstop.max(if heavy { 7 } else if medium { 4 } else { 3 });
        self.shake = self.shake.max(if heavy { 12.0 } else if medium { 6.0 } else { 4.2 });
        if heavy {
            self.camera_punch = self.camera_punch.max(0.09);
        }

        self.sound_events.push(if heavy {
            SoundEvent::HitHeavy { pan, launch_speed }
        } else if medium {
            SoundEvent::HitMedium { pan, launch_speed }
        } else {
            SoundEvent::HitLight { pan, launch_speed }
        });
        self.vfx_events.push(VfxEvent::Burst {
            x: tx,
            y: ty,
            color,
            count: if heavy { 22 } else { 12 },
        });
        self.vfx_events.push(VfxEvent::Popup {
            x: tx,
            y: ty - 44.0,
            text: format!("+{applied_dmg}%"),
            color,
        });
    }

    pub(crate) fn move_and_collide(&mut self, idx: usize) {
        let f = &mut self.fighters[idx];
        let prev_bottom = f.y + f.h * 0.5;
        f.x += f.vx;
        f.y += f.vy;
        f.grounded = false;
        f.standing_platform = None;

        for (pi, p) in self.platforms.iter().enumerate() {
            let f_left = f.x - f.w * 0.5;
            let f_right = f.x + f.w * 0.5;
            let f_top = f.y - f.h * 0.5;
            let f_bottom = f.y + f.h * 0.5;

            let horiz_overlap = f_right > p.x && f_left < p.x + p.w;

            if horiz_overlap
                && f.vy >= 0.0
                && prev_bottom <= p.y + 18.0 + p.dy.abs()
                && f_bottom >= p.y
            {
                if !p.solid && f.drop_through_timer > 0 {
                    continue;
                }
                f.y = p.y - f.h * 0.5;
                f.vy = 0.0;
                f.grounded = true;
                f.standing_platform = Some(pi);
                f.jumps_left = f.stats.max_jumps;
                continue;
            }

            if p.solid && horiz_overlap && f_bottom > p.y + 10.0 && f_top < p.y + p.h {
                let overlap_left = f_right - p.x;
                let overlap_right = p.x + p.w - f_left;
                let overlap_bottom = p.y + p.h - f_top;
                let min_overlap = overlap_left.min(overlap_right).min(overlap_bottom);
                if (min_overlap - overlap_bottom).abs() < 0.001 && f.vy < 0.0 {
                    f.y = p.y + p.h + f.h * 0.5;
                    f.vy = 1.2;
                } else if (min_overlap - overlap_left).abs() < 0.001 {
                    f.x = p.x - f.w * 0.5;
                    f.vx = f.vx.min(0.0);
                } else {
                    f.x = p.x + p.w + f.w * 0.5;
                    f.vx = f.vx.max(0.0);
                }
            }
        }
    }

    pub(crate) fn check_ledge_grab(&mut self, idx: usize, input: ResolvedInput) {
        let f = &self.fighters[idx];
        if f.grounded || f.vy < 0.0 || f.ledge_cooldown > 0 || f.hitstun > 0 || input.down {
            return;
        }
        let (fx, fy, fw) = (f.x, f.y, f.w);
        let mut grabbed: Option<(f32, f32, i8)> = None;
        for p in &self.platforms {
            if !p.ledges {
                continue;
            }
            if ((fx + fw * 0.5) - p.x).abs() < 34.0 && (fy - p.y).abs() < 42.0 {
                grabbed = Some((p.x - fw * 0.5 - 4.0, p.y + 18.0, 1));
                break;
            }
            if ((fx - fw * 0.5) - (p.x + p.w)).abs() < 34.0 && (fy - p.y).abs() < 42.0 {
                grabbed = Some((p.x + p.w + fw * 0.5 + 4.0, p.y + 18.0, -1));
                break;
            }
        }
        if let Some((gx, gy, side)) = grabbed {
            let pan = self.pan_of(gx);
            let f = &mut self.fighters[idx];
            f.x = gx;
            f.y = gy;
            f.vx = 0.0;
            f.vy = 0.0;
            f.facing = side;
            f.ledge_side = side;
            f.ledge_grab_timer = 75;
            f.invuln = f.invuln.max(24);
            f.jumps_left = f.stats.max_jumps;
            self.sound_events.push(SoundEvent::LedgeGrab { pan });
        }
    }

    pub(crate) fn check_blast_zone(&mut self, idx: usize) {
        let f = &self.fighters[idx];
        let bz = self.blast_zone;
        if f.x < bz.left || f.x > bz.right || f.y < bz.top || f.y > bz.bottom {
            self.handle_ko(idx);
        }
    }

    pub(crate) fn handle_ko(&mut self, idx: usize) {
        let (fx, fy, color, last_hit_by, fighter_name) = {
            let f = &self.fighters[idx];
            (
                f.x,
                f.y,
                f.player_color,
                f.last_hit_by,
                f.fighter_id.spec().name,
            )
        };
        let clamped_x = fx.clamp(120.0, self.stage_width - 120.0);
        let clamped_y = fy.clamp(120.0, self.stage_height - 120.0);
        let angle = (self.stage_center_y - clamped_y).atan2(self.stage_center_x - clamped_x);

        self.vfx_events.push(VfxEvent::KoFlash {
            x: clamped_x,
            y: clamped_y,
            angle,
            color,
        });
        self.shake = 20.0;
        self.camera_punch = 0.14;
        self.sound_events.push(SoundEvent::Ko {
            pan: self.pan_of(clamped_x),
        });

        if let Some(att_idx) = last_hit_by {
            if att_idx as usize != idx {
                let mut cpu_sticker = None;
                if let Some(att) = self.fighters.get_mut(att_idx as usize) {
                    att.kos = att.kos.saturating_add(1);
                    att.ult_meter = (att.ult_meter + 24.0).min(100.0);
                    if att.is_cpu && self.rng.chance(0.65) {
                        let pick = self.rng.gen_usize(COMBAT_STICKERS.len());
                        cpu_sticker = Some((att_idx, pick as u8));
                    }
                }
                if let Some((slot, sticker_id)) = cpu_sticker {
                    self.trigger_sticker(slot, sticker_id);
                }
            }
        }

        if !self.config.training {
            self.fighters[idx].stocks = self.fighters[idx].stocks.saturating_sub(1);
            if self.fighters[idx].stocks == 0 {
                self.fighters[idx].eliminated = true;
                self.vfx_events.push(VfxEvent::Popup {
                    x: clamped_x,
                    y: clamped_y,
                    text: format!("{fighter_name} ¡ELIMINADO!"),
                    color,
                });
                return;
            }
        }

        let spawn = self.spawns[idx % self.spawns.len()];
        let f = &mut self.fighters[idx];
        f.x = spawn.x;
        f.y = spawn.y - 260.0;
        f.vx = 0.0;
        f.vy = 0.0;
        f.damage = if self.config.sudden_death { 150 } else { 0 };
        f.hitstun = 0;
        f.freeze_timer = 0;
        f.shield_hp = 100.0;
        f.shield_broken = 0;
        f.meteor_active = false;
        f.dash_strike_timer = 0;
        f.invuln = 115;
        f.jumps_left = f.stats.max_jumps;
        f.respawn_sfx_timer = 19; // ~320ms deterministic delay
        self.vfx_events.push(VfxEvent::Popup {
            x: f.x,
            y: f.y - 24.0,
            text: "K.O.!".into(),
            color,
        });
    }

    pub(crate) fn update_hazards(&mut self) {
        self.wind_force = 0.0;
        let bridge_pos = self
            .platforms
            .iter()
            .find(|p| p.id == "center_bridge")
            .map(|p| (p.x + p.w * 0.5, p.y));

        let hazard_count = self.hazards.len();
        for hi in 0..hazard_count {
            match self.hazards[hi] {
                StageHazard::Subwoofer {
                    x,
                    y,
                    radius,
                    period,
                    phase,
                    dir_x,
                    dir_y,
                    ref mut bounce_anim,
                } => {
                    *bounce_anim = (*bounce_anim - 0.08).max(0.0);
                    let cycle = (self.frame + phase) % period.max(1);
                    if cycle == 0 && self.frame > 10 {
                        *bounce_anim = 1.0;
                        let pan = self.pan_of(x);
                        self.sound_events.push(SoundEvent::SubwooferBoom { pan });
                        self.shake = self.shake.max(7.0);
                        self.shockwaves.push(Shockwave {
                            owner: None,
                            x,
                            y: y - 36.0,
                            radius: 14.0,
                            max_radius: radius,
                            damage: 0.0,
                            kb: 0.0,
                            color: 0x38BDF8,
                            freeze_duration: 0,
                            banner: String::new(),
                            life: 20,
                            max_life: 20,
                            hit_mask: 0, // La onda también empuja al expandirse, como en el original
                        });
                        self.vfx_events.push(VfxEvent::WindRibbon {
                            x,
                            y: y - 44.0,
                            r: 24.0,
                            grow: 96.0,
                            color: 0x38BDF8,
                            thick: 7.0,
                        });
                        for f in &mut self.fighters {
                            if f.eliminated || f.invuln > 0 {
                                continue;
                            }
                            if (f.x - x).hypot(f.y - (y - 36.0)) < radius {
                                f.damage = f.damage.saturating_add(6).min(999);
                                f.vx = dir_x * 14.5;
                                f.vy = dir_y * 16.5;
                                f.grounded = false;
                                f.standing_platform = None;
                                f.hitstun = f.hitstun.max(18);
                                f.squash_x = 0.80;
                                f.squash_y = 1.28;
                                self.vfx_events.push(VfxEvent::Popup {
                                    x: f.x,
                                    y: f.y - 48.0,
                                    text: "¡BAJO!".into(),
                                    color: 0x38BDF8,
                                });
                            }
                        }
                    }
                }
                StageHazard::Spring {
                    x,
                    y,
                    w,
                    power,
                    ref mut bounce_anim,
                } => {
                    *bounce_anim = (*bounce_anim - 0.08).max(0.0);
                    let (sx, sy) = bridge_pos.unwrap_or((x, y));
                    let mut triggered = false;
                    for f in &mut self.fighters {
                        if f.eliminated || f.vy < -2.0 {
                            continue;
                        }
                        let foot_y = f.y + f.h * 0.5;
                        if (f.x - sx).abs() < w * 0.56 && (foot_y - sy).abs() < 28.0 {
                            f.vy = -power;
                            f.grounded = false;
                            f.standing_platform = None;
                            f.jumps_left = f.stats.max_jumps;
                            f.squash_x = 0.72;
                            f.squash_y = 1.34;
                            triggered = true;
                            self.vfx_events.push(VfxEvent::WindRibbon {
                                x: sx,
                                y: sy - 10.0,
                                r: 24.0,
                                grow: 64.0,
                                color: 0xFACC15,
                                thick: 6.0,
                            });
                            self.vfx_events.push(VfxEvent::Popup {
                                x: f.x,
                                y: f.y - 44.0,
                                text: "¡IMPULSO!".into(),
                                color: 0xFACC15,
                            });
                        }
                    }
                    if triggered {
                        if let StageHazard::Spring { ref mut bounce_anim, .. } = self.hazards[hi] {
                            *bounce_anim = 1.0;
                        }
                        self.sound_events.push(SoundEvent::SpringBounce {
                            pan: self.pan_of(sx),
                        });
                    }
                }
                StageHazard::Wind {
                    period,
                    active_len,
                    force,
                } => {
                    let cyc = self.frame % period.max(1);
                    if cyc < active_len {
                        let dir = if (self.frame / period.max(1)) % 2 == 0 {
                            1.0
                        } else {
                            -1.0
                        };
                        self.wind_force = dir * force;
                    }
                }
            }
        }
    }

    pub(crate) fn update_items(&mut self) {
        if !self.config.items_enabled {
            return;
        }

        if self.frame >= self.next_item_frame && self.items.len() < 2 {
            self.spawn_random_item();
            let extra = self.rng.gen_usize(240) as u32;
            self.next_item_frame = self.frame + 560 + extra;
        }

        let mut i = self.items.len();
        while i > 0 {
            i -= 1;
            self.items[i].life = self.items[i].life.saturating_sub(1);

            if self.items[i].armed {
                {
                    let it = &mut self.items[i];
                    it.x += it.vx;
                    it.vy = (it.vy + GRAVITY * 0.65).min(MAX_FALL);
                    it.y += it.vy;
                    it.fuse = it.fuse.saturating_sub(1);
                    for p in &self.platforms {
                        if it.x > p.x
                            && it.x < p.x + p.w
                            && it.vy > 0.0
                            && it.y + 18.0 >= p.y
                            && it.y < p.y + 24.0
                        {
                            it.y = p.y - 18.0;
                            it.vy = -it.vy * 0.52;
                            it.vx *= 0.8;
                        }
                    }
                }

                let (ix, iy, owner, fuse) = (
                    self.items[i].x,
                    self.items[i].y,
                    self.items[i].owner,
                    self.items[i].fuse,
                );
                let hit_other = self.fighters.iter().enumerate().any(|(fi, f)| {
                    !f.eliminated
                        && owner != Some(fi as u8)
                        && (f.x - ix).hypot(f.y - iy) < 50.0
                });
                if hit_other || fuse == 0 {
                    let it = self.items.remove(i);
                    self.detonate_tnt(&it);
                    continue;
                }
            } else {
                // Gentle drop onto platform
                if !self.items[i].landed {
                    let it = &mut self.items[i];
                    it.vy = (it.vy + 0.35).min(7.0);
                    it.y += it.vy;
                    for p in &self.platforms {
                        if it.x >= p.x + 16.0
                            && it.x <= p.x + p.w - 16.0
                            && it.y + 24.0 >= p.y
                            && it.y < p.y + 24.0
                        {
                            it.y = p.y - 24.0;
                            it.vy = 0.0;
                            it.landed = true;
                            break;
                        }
                    }
                }

                // Pickup check
                let (ix, iy, kind) = (self.items[i].x, self.items[i].y, self.items[i].kind);
                let picker = self
                    .fighters
                    .iter()
                    .enumerate()
                    .find(|(_, f)| !f.eliminated && (f.x - ix).hypot(f.y - iy) < 54.0)
                    .map(|(fi, _)| fi);

                if let Some(fi) = picker {
                    let (fx, fy, facing) = (
                        self.fighters[fi].x,
                        self.fighters[fi].y,
                        self.fighters[fi].facing,
                    );
                    let pan = self.pan_of(fx);
                    match kind {
                        ItemKind::Arepa => {
                            let f = &mut self.fighters[fi];
                            let healed = f.damage.min(28);
                            f.damage = f.damage.saturating_sub(28);
                            self.sound_events.push(SoundEvent::ItemHeal { pan });
                            self.vfx_events.push(VfxEvent::Burst {
                                x: fx,
                                y: fy,
                                color: 0x4ADE80,
                                count: 16,
                            });
                            self.vfx_events.push(VfxEvent::Popup {
                                x: fx,
                                y: fy - 54.0,
                                text: if healed > 0 {
                                    format!("-{healed}% DAÑO")
                                } else {
                                    "¡AREPA!".into()
                                },
                                color: 0x4ADE80,
                            });
                            self.items.remove(i);
                            continue;
                        }
                        ItemKind::GoldMic => {
                            self.fighters[fi].power_buff_timer = 360;
                            self.sound_events.push(SoundEvent::ItemPower { pan });
                            self.vfx_events.push(VfxEvent::Burst {
                                x: fx,
                                y: fy,
                                color: 0xFACC15,
                                count: 18,
                            });
                            self.vfx_events.push(VfxEvent::Popup {
                                x: fx,
                                y: fy - 54.0,
                                text: "¡CHIMÓ x1.4!".into(),
                                color: 0xFACC15,
                            });
                            self.items.remove(i);
                            continue;
                        }
                        ItemKind::Espresso => {
                            self.fighters[fi].speed_buff_timer = 390;
                            self.sound_events.push(SoundEvent::ItemPower { pan });
                            self.vfx_events.push(VfxEvent::Burst {
                                x: fx,
                                y: fy,
                                color: 0x38BDF8,
                                count: 18,
                            });
                            self.vfx_events.push(VfxEvent::WindRibbon {
                                x: fx,
                                y: fy,
                                r: 20.0,
                                grow: 56.0,
                                color: 0x38BDF8,
                                thick: 5.0,
                            });
                            self.vfx_events.push(VfxEvent::Popup {
                                x: fx,
                                y: fy - 54.0,
                                text: "¡CAFÉ!".into(),
                                color: 0x38BDF8,
                            });
                            self.items.remove(i);
                            continue;
                        }
                        ItemKind::Tnt => {
                            let it = &mut self.items[i];
                            it.armed = true;
                            it.owner = Some(fi as u8);
                            it.fuse = 48;
                            it.vx = (facing as f32) * 13.5;
                            it.vy = -7.5;
                            self.sound_events.push(SoundEvent::Whiff {
                                kind: AttackKind::Forward,
                                tiger: false,
                                pan,
                            });
                            self.vfx_events.push(VfxEvent::Popup {
                                x: fx,
                                y: fy - 54.0,
                                text: "¡TNT LANZADA!".into(),
                                color: 0xEF4444,
                            });
                            continue;
                        }
                    }
                }
            }

            if self.items[i].life == 0 || self.items[i].y > self.blast_zone.bottom {
                self.items.remove(i);
            }
        }
    }

    fn spawn_random_item(&mut self) {
        let candidates: Vec<usize> = self
            .platforms
            .iter()
            .enumerate()
            .filter(|(_, p)| p.w >= 220.0)
            .map(|(i, _)| i)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let pick_plat = candidates[self.rng.gen_usize(candidates.len())];
        let p = &self.platforms[pick_plat];
        let x = p.x + 60.0 + self.rng.next_f32() * (p.w - 120.0).max(20.0);
        let y = p.y - 210.0;

        let pool = [
            ItemKind::Arepa,
            ItemKind::Tnt,
            ItemKind::GoldMic,
            ItemKind::Espresso,
        ];
        let kind = pool[self.rng.gen_usize(pool.len())];
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.wrapping_add(1);
        self.items.push(ArenaItem {
            id,
            kind,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            landed: false,
            armed: false,
            owner: None,
            fuse: 0,
            life: 900,
        });
        self.sound_events.push(SoundEvent::ItemSpawn {
            pan: self.pan_of(x),
        });
    }

    fn detonate_tnt(&mut self, it: &ArenaItem) {
        let pan = self.pan_of(it.x);
        self.sound_events.push(SoundEvent::TntBlast { pan });
        self.shake = self.shake.max(18.0);
        self.camera_punch = self.camera_punch.max(0.12);
        self.vfx_events.push(VfxEvent::Burst {
            x: it.x,
            y: it.y,
            color: 0xEF4444,
            count: 26,
        });
        self.vfx_events.push(VfxEvent::Burst {
            x: it.x,
            y: it.y,
            color: 0xFACC15,
            count: 18,
        });
        self.vfx_events.push(VfxEvent::WindRibbon {
            x: it.x,
            y: it.y,
            r: 32.0,
            grow: 130.0,
            color: 0xFEF08A,
            thick: 8.0,
        });
        let tnt_power = PowerConfig::new(
            PowerType::Shockwave,
            "TNT",
            0xEF4444,
            22.0,
            1.52,
            10.0,
            185.0,
            0.0,
            "",
        );
        self.spawn_shockwave(it.owner, &tnt_power, it.x, it.y, 0);
        self.vfx_events.push(VfxEvent::Popup {
            x: it.x,
            y: it.y - 44.0,
            text: "¡BOOM TNT!".into(),
            color: 0xFDE047,
        });
    }

    pub(crate) fn update_projectiles(&mut self) {
        let mut i = self.projectiles.len();
        while i > 0 {
            i -= 1;
            let (px, py, pvx, radius, damage, kb, color, owner, pierce) = {
                let p = &mut self.projectiles[i];
                p.x += p.vx;
                match p.kind {
                    ProjectileKind::MusicNote { .. } => {
                        p.age = p.age.saturating_add(1);
                        p.base_y += p.vy;
                        p.y = p.base_y
                            + ((p.age as f32) * p.wave_freq + p.phase).sin() * p.wave_amp;
                    }
                    ProjectileKind::Energy => {
                        p.y += p.vy;
                    }
                }
                p.life = p.life.saturating_sub(1);
                (
                    p.x, p.y, p.vx, p.radius, p.damage, p.kb, p.color, p.owner, p.pierce,
                )
            };

            let mut hit_any = false;
            let fcount = self.fighters.len();
            for fi in 0..fcount {
                if fi as u8 == owner || self.fighters[fi].eliminated {
                    continue;
                }
                // Los proyectiles perforantes (Sinfonía del Disco) golpean varias veces, como en el original.
                let f = &self.fighters[fi];
                if (f.x - px).hypot(f.y - py) < radius + f.w * 0.55 {
                    let angle = if pvx >= 0.0 {
                        -0.4
                    } else {
                        std::f32::consts::PI + 0.4
                    };
                    self.apply_hit(Some(owner), fi, damage, kb, angle, color, 0);
                    hit_any = true;
                    if !pierce {
                        break;
                    }
                }
            }

            let life = self.projectiles[i].life;
            if (hit_any && !pierce)
                || life == 0
                || px < self.blast_zone.left
                || px > self.blast_zone.right
            {
                self.projectiles.remove(i);
            }
        }
    }

    pub(crate) fn update_beams(&mut self) {
        let mut i = self.beams.len();
        while i > 0 {
            i -= 1;
            self.beams[i].life = self.beams[i].life.saturating_sub(1);
            let b = self.beams[i].clone();
            if b.life > 6 {
                let min_x = if b.dir > 0 { b.x } else { b.x - b.length };
                let max_x = if b.dir > 0 { b.x + b.length } else { b.x };
                let fcount = self.fighters.len();
                for fi in 0..fcount {
                    if fi as u8 == b.owner || self.fighters[fi].eliminated {
                        continue;
                    }
                    let bit = 1u8 << (fi as u8);
                    if (self.beams[i].hit_mask & bit) != 0 {
                        continue;
                    }
                    let f = &self.fighters[fi];
                    if f.x + f.w * 0.5 > min_x
                        && f.x - f.w * 0.5 < max_x
                        && (f.y - b.y).abs() < b.thickness * 0.65 + f.h * 0.45
                    {
                        self.beams[i].hit_mask |= bit;
                        let angle = if b.dir > 0 {
                            -0.35
                        } else {
                            std::f32::consts::PI + 0.35
                        };
                        self.apply_hit(Some(b.owner), fi, b.damage, b.kb, angle, b.color, 0);
                    }
                }
            }
            if self.beams[i].life == 0 {
                self.beams.remove(i);
            }
        }
    }

    pub(crate) fn update_shockwaves(&mut self) {
        let mut i = self.shockwaves.len();
        while i > 0 {
            i -= 1;
            {
                let s = &mut self.shockwaves[i];
                s.life = s.life.saturating_sub(1);
                s.radius = s.max_radius * (1.0 - (s.life as f32) / (s.max_life.max(1) as f32));
            }
            let s = self.shockwaves[i].clone();
            {
                let fcount = self.fighters.len();
                for fi in 0..fcount {
                    if s.owner == Some(fi as u8) || self.fighters[fi].eliminated {
                        continue;
                    }
                    let bit = 1u8 << (fi as u8);
                    if (self.shockwaves[i].hit_mask & bit) != 0 {
                        continue;
                    }
                    let f = &self.fighters[fi];
                    if (f.x - s.x).hypot(f.y - s.y) < s.radius + f.w * 0.45 {
                        self.shockwaves[i].hit_mask |= bit;
                        let angle = (f.y - s.y - 28.0).atan2(f.x - s.x);
                        self.apply_hit(
                            s.owner,
                            fi,
                            s.damage,
                            s.kb,
                            angle,
                            s.color,
                            s.freeze_duration,
                        );
                    }
                }
            }
            if self.shockwaves[i].life == 0 {
                self.shockwaves.remove(i);
            }
        }
    }

    pub(crate) fn update_gravity_wells(&mut self) {
        let mut i = self.gravity_wells.len();
        while i > 0 {
            i -= 1;
            self.gravity_wells[i].life = self.gravity_wells[i].life.saturating_sub(1);
            let g = self.gravity_wells[i].clone();
            for (fi, f) in self.fighters.iter_mut().enumerate() {
                if fi as u8 == g.owner || f.eliminated {
                    continue;
                }
                let dx = g.x - f.x;
                let dy = g.y - f.y;
                let dist = dx.hypot(dy);
                if dist < g.radius * 1.35 && dist > 6.0 {
                    f.vx += (dx / dist) * 0.78;
                    f.vy += (dy / dist) * 0.78;
                }
            }
            if g.life == 1 {
                let sw_pow = PowerConfig::new(
                    PowerType::Shockwave,
                    "Vórtice",
                    g.color,
                    g.damage,
                    g.kb,
                    10.0,
                    g.radius * 1.15,
                    0.0,
                    "",
                );
                self.spawn_shockwave(Some(g.owner), &sw_pow, g.x, g.y, 0);
                self.sound_events.push(SoundEvent::HitHeavy {
                    pan: self.pan_of(g.x),
                    launch_speed: 18.0,
                });
            }
            if self.gravity_wells[i].life == 0 {
                self.gravity_wells.remove(i);
            }
        }
    }

    pub(crate) fn update_summons(&mut self) {
        let mut i = self.summons.len();
        while i > 0 {
            i -= 1;
            self.summons[i].life = self.summons[i].life.saturating_sub(1);
            self.summons[i].fire_timer = self.summons[i].fire_timer.saturating_sub(1);

            let (owner, sx, sy) = (self.summons[i].owner, self.summons[i].x, self.summons[i].y);
            if let Some(target_idx) = self.find_nearest_opponent(owner as usize, sx, sy) {
                let (tx, ty) = (self.fighters[target_idx].x, self.fighters[target_idx].y);
                let desired_x = tx + if sx < tx { -180.0 } else { 180.0 };
                let desired_y = ty - 90.0 + ((self.frame as f32) * 0.1).sin() * 20.0;
                let s = &mut self.summons[i];
                s.vx = (s.vx + (desired_x - s.x) * 0.015) * 0.88;
                s.vy = (s.vy + (desired_y - s.y) * 0.015) * 0.88;
                s.x += s.vx;
                s.y += s.vy;

                if s.fire_timer == 0 {
                    s.fire_timer = 55;
                    let ang = (ty - s.y).atan2(tx - s.x);
                    let speed = s.speed + 2.5;
                    let (nx, ny, dmg, kb, col) = (s.x, s.y, s.damage, s.kb, s.color);
                    self.projectiles.push(Projectile {
                        owner,
                        kind: ProjectileKind::Energy,
                        x: nx,
                        y: ny,
                        base_y: ny,
                        vx: ang.cos() * speed,
                        vy: ang.sin() * speed,
                        wave_amp: 0.0,
                        wave_freq: 0.0,
                        phase: 0.0,
                        age: 0,
                        radius: 12.0,
                        damage: dmg,
                        kb,
                        color: col,
                        life: 95,
                        pierce: false,
                        hit_mask: 0,
                    });
                    self.sound_events.push(SoundEvent::MusicNotes {
                        is_ult: false,
                        pan: self.pan_of(nx),
                    });
                }
            }

            if self.summons[i].life == 0 {
                let s = self.summons.remove(i);
                self.vfx_events.push(VfxEvent::Burst {
                    x: s.x,
                    y: s.y,
                    color: s.color,
                    count: 12,
                });
            }
        }
    }

    pub(crate) fn find_nearest_opponent(&self, owner_idx: usize, x: f32, y: f32) -> Option<usize> {
        let mut best = None;
        let mut best_dist = f32::INFINITY;
        for (fi, f) in self.fighters.iter().enumerate() {
            if fi == owner_idx || f.eliminated {
                continue;
            }
            let d = (f.x - x).hypot(f.y - y);
            if d < best_dist {
                best_dist = d;
                best = Some(fi);
            }
        }
        best
    }
}
