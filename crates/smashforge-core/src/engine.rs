use serde::{Deserialize, Serialize};

use crate::ai::CpuLevel;
use crate::combat::{
    ActiveSticker, ArenaItem, Beam, FighterState, GravityWell, Projectile, Shockwave, Summon,
    COMBAT_STICKERS, DT,
};
use crate::events::{AnimState, AttackKind, PowerAnimKind, SoundEvent, VfxEvent};
use crate::fighter::FighterId;
use crate::input::NetInput;
use crate::protocol::PlayerMatchStats;
use crate::rng::DetRng;
use crate::stage::{BlastZone, MoveAxis, Platform, SpawnPoint, StageHazard, StageId, StageTheme};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterSlotSpec {
    pub fighter_id: FighterId,
    pub is_cpu: bool,
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchConfig {
    pub stage_id: StageId,
    pub stocks: u8,
    pub time_limit_secs: f32,
    pub training: bool,
    pub sudden_death: bool,
    pub items_enabled: bool,
    pub cpu_level: CpuLevel,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            stage_id: StageId::TarimaCaracas,
            stocks: 3,
            time_limit_secs: 180.0,
            training: false,
            sudden_death: false,
            items_enabled: true,
            cpu_level: CpuLevel::Normal,
        }
    }
}

/// Compact per-fighter state sent in 60 Hz online snapshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FighterSnapshot {
    pub slot_index: u8,
    pub fighter_id: FighterId,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing: i8,
    pub visual_yaw: f32,
    pub grounded: bool,
    pub damage: u16,
    pub stocks: u8,
    pub kos: u8,
    pub eliminated: bool,
    pub ult_meter: f32,
    pub shield_hp: f32,
    pub shielding: bool,
    pub invuln: u16,
    pub freeze_timer: u16,
    pub transform_timer: u16,
    pub power_buff_timer: u16,
    pub speed_buff_timer: u16,
    pub flash_timer: u8,
    pub anim_state: AnimState,
    pub anim_time: f32,
    pub run_cycle: f32,
    pub smooth_tilt: f32,
    pub squash_x: f32,
    pub squash_y: f32,
    pub cd_neutral: f32,
    pub cd_up: f32,
    pub cd_ultimate: f32,
    pub sticker: Option<ActiveSticker>,
    // Datos exactos del golpe en curso, para que la animación coincida con el impacto.
    pub attack_kind: Option<AttackKind>,
    pub power_anim_kind: PowerAnimKind,
    pub attack_prog: f32,
    pub double_jump_prog: f32,
    pub dodge_prog: f32,
    pub tumble_spin: f32,
    pub level: u8,
}

/// Complete authoritative frame snapshot sent from server to clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchSnapshot {
    pub frame: u32,
    pub countdown: u16,
    pub time_left: f32,
    pub hitstop: u8,
    pub shake: f32,
    pub camera_punch: f32,
    pub wind_force: f32,
    pub finished: bool,
    pub winner_slot: Option<u8>,
    pub fighters: Vec<FighterSnapshot>,
    pub platform_positions: Vec<(f32, f32)>,
    pub projectiles: Vec<Projectile>,
    pub beams: Vec<Beam>,
    pub shockwaves: Vec<Shockwave>,
    pub gravity_wells: Vec<GravityWell>,
    pub summons: Vec<Summon>,
    pub items: Vec<ArenaItem>,
    pub sound_events: Vec<SoundEvent>,
    pub vfx_events: Vec<VfxEvent>,
}

/// Deterministic 60 Hz SMASH FORGE match simulation engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchEngine {
    pub config: MatchConfig,
    pub stage_theme: StageTheme,
    pub stage_width: f32,
    pub stage_height: f32,
    pub stage_center_x: f32,
    pub stage_center_y: f32,
    pub blast_zone: BlastZone,
    pub spawns: [SpawnPoint; 4],

    pub platforms: Vec<Platform>,
    pub hazards: Vec<StageHazard>,
    pub wind_force: f32,

    pub rng: DetRng,
    pub time_left: f32,
    pub frame: u32,
    pub hitstop: u8,
    pub shake: f32,
    pub camera_punch: f32,
    pub finished: bool,
    pub winner_slot: Option<u8>,
    pub countdown: u16,

    pub fighters: Vec<FighterState>,
    pub projectiles: Vec<Projectile>,
    pub beams: Vec<Beam>,
    pub shockwaves: Vec<Shockwave>,
    pub gravity_wells: Vec<GravityWell>,
    pub summons: Vec<Summon>,
    pub items: Vec<ArenaItem>,
    pub next_item_id: u32,
    pub next_item_frame: u32,

    /// Per-tick event queues (cleared at the start of every `step`).
    pub sound_events: Vec<SoundEvent>,
    pub vfx_events: Vec<VfxEvent>,
}

impl MatchEngine {
    pub fn new(config: MatchConfig, slots: &[FighterSlotSpec], seed: u64) -> Self {
        let stage = config.stage_id.spec();
        let mut rng = DetRng::new(seed);
        let fighters = slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let sp = stage.spawns[i % stage.spawns.len()];
                let init_t = rng.next_f32() * 4.0;
                FighterState::new(
                    i as u8,
                    slot.fighter_id,
                    slot.is_cpu,
                    slot.level,
                    sp.x,
                    sp.y,
                    sp.facing,
                    config.stocks,
                    config.sudden_death,
                    config.training,
                    init_t,
                )
            })
            .collect();

        let countdown = if config.training { 0 } else { 105 };
        let time_left = config.time_limit_secs;

        Self {
            config,
            stage_theme: stage.theme,
            stage_width: stage.width,
            stage_height: stage.height,
            stage_center_x: stage.center_x,
            stage_center_y: stage.center_y,
            blast_zone: stage.blast_zone,
            spawns: stage.spawns,
            platforms: stage.platforms,
            hazards: stage.hazards,
            wind_force: 0.0,
            rng,
            time_left,
            frame: 0,
            hitstop: 0,
            shake: 0.0,
            camera_punch: 0.0,
            finished: false,
            winner_slot: None,
            countdown,
            fighters,
            projectiles: Vec::new(),
            beams: Vec::new(),
            shockwaves: Vec::new(),
            gravity_wells: Vec::new(),
            summons: Vec::new(),
            items: Vec::new(),
            next_item_id: 1,
            next_item_frame: 135,
            sound_events: Vec::with_capacity(16),
            vfx_events: Vec::with_capacity(24),
        }
    }

    #[inline]
    pub fn pan_of(&self, x: f32) -> f32 {
        let span = (self.stage_width * 0.42).max(400.0);
        ((x - self.stage_center_x) / span).clamp(-0.75, 0.75)
    }

    /// Trigger a combat sticker (also enters brief taunt animation when grounded & idle).
    pub fn trigger_sticker(&mut self, slot_index: u8, sticker_id: u8) {
        let Some(&(text, bg_color)) = COMBAT_STICKERS.get(sticker_id as usize) else {
            return;
        };
        let Some(f) = self.fighters.get_mut(slot_index as usize) else {
            return;
        };
        if f.eliminated {
            return;
        }
        let fx = f.x;
        f.sticker = Some(ActiveSticker {
            text: text.to_string(),
            bg_color,
            life: 135,
            max_life: 135,
        });
        if f.grounded && f.attack_timer == 0 && f.hitstun == 0 && f.freeze_timer == 0 {
            f.taunt_timer = 50;
        }
        let pan = self.pan_of(fx);
        self.sound_events.push(SoundEvent::StickerPop { pan });
    }

    /// Advance the match by exactly one deterministic 1/60s tick.
    /// `inputs` is indexed by fighter slot; missing slots default to empty input.
    pub fn step(&mut self, inputs: &[NetInput]) {
        self.sound_events.clear();
        self.vfx_events.clear();
        self.frame = self.frame.wrapping_add(1);

        if self.shake > 0.0 {
            self.shake *= 0.85;
            if self.shake < 0.25 {
                self.shake = 0.0;
            }
        }
        if self.camera_punch > 0.0 {
            self.camera_punch *= 0.86;
            if self.camera_punch < 0.002 {
                self.camera_punch = 0.0;
            }
        }

        self.update_platforms();

        if self.countdown > 0 {
            match self.countdown {
                105 => self.sound_events.push(SoundEvent::CountTick { step: 3 }),
                70 => self.sound_events.push(SoundEvent::CountTick { step: 2 }),
                35 => self.sound_events.push(SoundEvent::CountTick { step: 1 }),
                1 => self.sound_events.push(SoundEvent::CountGo),
                _ => {}
            }
            for f in self.fighters.iter_mut().filter(|f| !f.eliminated) {
                f.anim_time += DT;
            }
            self.countdown -= 1;
            return;
        }

        if self.hitstop > 0 {
            self.hitstop -= 1;
            return;
        }

        if self.finished {
            if let Some(ws) = self.winner_slot {
                if let Some(w) = self.fighters.get_mut(ws as usize) {
                    w.anim_time += DT;
                    w.anim_state = AnimState::Victory;
                    w.visual_yaw += (0.22 - w.visual_yaw) * 0.14;
                }
            }
            return;
        }

        if !self.config.training && self.config.time_limit_secs > 0.0 {
            self.time_left = (self.time_left - DT).max(0.0);
            if self.time_left <= 0.0 {
                self.finish_by_timeout();
                return;
            }
        }

        self.update_hazards();
        self.update_items();

        let fighter_count = self.fighters.len();
        for idx in 0..fighter_count {
            if self.fighters[idx].eliminated {
                continue;
            }
            let resolved = if self.fighters[idx].is_cpu {
                self.compute_ai(idx)
            } else {
                let raw = inputs.get(idx).copied().unwrap_or_default();
                let prev = self.fighters[idx].prev_buttons;
                self.fighters[idx].prev_buttons = raw.buttons;
                raw.resolve(prev)
            };
            self.update_fighter(idx, resolved);
        }

        // Separación física suave entre cuerpos (pushbox estilo Smash / inspiracion 2) para evitar atravesarse como fantasmas
        for i in 0..fighter_count {
            for j in (i + 1)..fighter_count {
                let (fi, fj) = (&self.fighters[i], &self.fighters[j]);
                if fi.eliminated
                    || fj.eliminated
                    || fi.dodge_timer > 0
                    || fj.dodge_timer > 0
                    || fi.dash_strike_timer > 0
                    || fj.dash_strike_timer > 0
                    || fi.anim_state == AnimState::Tumble
                    || fj.anim_state == AnimState::Tumble
                {
                    continue;
                }
                let min_sep = (fi.w + fj.w) * 0.44;
                let max_dy = (fi.h + fj.h) * 0.44;
                let dx = fj.x - fi.x;
                let dy = (fj.y - fi.y).abs();
                if dy < max_dy && dx.abs() < min_sep {
                    let dir = if dx.abs() < 0.01 {
                        if fi.facing >= 0 { 1.0 } else { -1.0 }
                    } else {
                        dx.signum()
                    };
                    let push = ((min_sep - dx.abs()) * 0.34).min(7.5);
                    self.fighters[i].x -= dir * push * 0.5;
                    self.fighters[j].x += dir * push * 0.5;
                }
            }
        }

        self.update_projectiles();
        self.update_beams();
        self.update_shockwaves();
        self.update_gravity_wells();
        self.update_summons();

        if !self.config.training {
            let alive: Vec<usize> = self
                .fighters
                .iter()
                .enumerate()
                .filter(|(_, f)| !f.eliminated)
                .map(|(i, _)| i)
                .collect();
            if alive.len() <= 1 {
                self.finished = true;
                self.winner_slot = Some(alive.first().copied().unwrap_or(0) as u8);
                self.sound_events.push(SoundEvent::Victory);
            }
        }
    }

    fn update_platforms(&mut self) {
        let f = self.frame as f32;
        for p in &mut self.platforms {
            let prev_x = p.x;
            let prev_y = p.y;
            if let Some(m) = p.movement {
                let offset = (f * m.speed + m.phase).sin() * m.amp;
                match m.axis {
                    MoveAxis::X => p.x = p.base_x + offset,
                    MoveAxis::Y => p.y = p.base_y + offset,
                }
            }
            p.dx = p.x - prev_x;
            p.dy = p.y - prev_y;
        }
    }

    fn finish_by_timeout(&mut self) {
        let mut order: Vec<usize> = (0..self.fighters.len()).collect();
        order.sort_by(|&a, &b| {
            let fa = &self.fighters[a];
            let fb = &self.fighters[b];
            fb.stocks
                .cmp(&fa.stocks)
                .then_with(|| fb.kos.cmp(&fa.kos))
                .then_with(|| fa.damage.cmp(&fb.damage))
        });
        self.finished = true;
        self.winner_slot = order.first().copied().map(|i| i as u8);
        self.sound_events.push(SoundEvent::Victory);
    }

    /// Build a compact network snapshot for the current frame.
    pub fn snapshot(&self) -> MatchSnapshot {
        MatchSnapshot {
            frame: self.frame,
            countdown: self.countdown,
            time_left: self.time_left,
            hitstop: self.hitstop,
            shake: self.shake,
            camera_punch: self.camera_punch,
            wind_force: self.wind_force,
            finished: self.finished,
            winner_slot: self.winner_slot,
            fighters: self
                .fighters
                .iter()
                .map(|f| FighterSnapshot {
                    slot_index: f.slot_index,
                    fighter_id: f.fighter_id,
                    x: f.x,
                    y: f.y,
                    vx: f.vx,
                    vy: f.vy,
                    facing: f.facing,
                    visual_yaw: f.visual_yaw,
                    grounded: f.grounded,
                    damage: f.damage,
                    stocks: f.stocks,
                    kos: f.kos,
                    eliminated: f.eliminated,
                    ult_meter: f.ult_meter,
                    shield_hp: f.shield_hp,
                    shielding: f.shielding,
                    invuln: f.invuln,
                    freeze_timer: f.freeze_timer,
                    transform_timer: f.transform_timer,
                    power_buff_timer: f.power_buff_timer,
                    speed_buff_timer: f.speed_buff_timer,
                    flash_timer: f.flash_timer,
                    anim_state: f.anim_state,
                    anim_time: f.anim_time,
                    run_cycle: f.run_cycle,
                    smooth_tilt: f.smooth_tilt,
                    squash_x: f.squash_x,
                    squash_y: f.squash_y,
                    cd_neutral: f.cooldowns.neutral as f32,
                    cd_up: f.cooldowns.up as f32,
                    cd_ultimate: f.cooldowns.ultimate as f32,
                    sticker: f.sticker.clone(),
                    attack_kind: f.attack_kind,
                    power_anim_kind: f.power_anim_kind,
                    attack_prog: if f.attack_timer > 0 {
                        1.0 - f.attack_timer as f32 / f.attack_duration.max(1) as f32
                    } else if f.dash_strike_timer > 0 {
                        0.5
                    } else {
                        0.0
                    },
                    double_jump_prog: if f.double_jump_timer > 0 {
                        1.0 - f.double_jump_timer as f32 / 20.0
                    } else {
                        0.0
                    },
                    dodge_prog: if f.dodge_timer > 0 {
                        1.0 - f.dodge_timer as f32 / 14.0
                    } else {
                        0.0
                    },
                    tumble_spin: f.tumble_spin,
                    level: f.level,
                })
                .collect(),
            platform_positions: self.platforms.iter().map(|p| (p.x, p.y)).collect(),
            projectiles: self.projectiles.clone(),
            beams: self.beams.clone(),
            shockwaves: self.shockwaves.clone(),
            gravity_wells: self.gravity_wells.clone(),
            summons: self.summons.clone(),
            items: self.items.clone(),
            sound_events: self.sound_events.clone(),
            vfx_events: self.vfx_events.clone(),
        }
    }

    /// Build post-match scoreboard stats.
    pub fn match_stats(&self) -> Vec<PlayerMatchStats> {
        self.fighters
            .iter()
            .map(|f| PlayerMatchStats {
                slot_index: f.slot_index,
                fighter_id: f.fighter_id,
                kos: f.kos,
                stocks_left: f.stocks,
                final_damage: f.damage,
            })
            .collect()
    }

    /// Fast deterministic FNV-1a 64-bit state hash to detect any online desync immediately.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |bytes: &[u8]| {
            for &b in bytes {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix(&self.frame.to_le_bytes());
        mix(&self.countdown.to_le_bytes());
        mix(&[self.hitstop, u8::from(self.finished)]);
        for f in &self.fighters {
            mix(&f.x.to_bits().to_le_bytes());
            mix(&f.y.to_bits().to_le_bytes());
            mix(&f.vx.to_bits().to_le_bytes());
            mix(&f.vy.to_bits().to_le_bytes());
            mix(&f.damage.to_le_bytes());
            mix(&[f.stocks, f.kos, u8::from(f.eliminated), f.jumps_left]);
            mix(&f.freeze_timer.to_le_bytes());
            mix(&f.transform_timer.to_le_bytes());
        }
        mix(&(self.projectiles.len() as u32).to_le_bytes());
        mix(&(self.items.len() as u32).to_le_bytes());
        h
    }
}
