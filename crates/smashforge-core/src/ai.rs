use serde::{Deserialize, Serialize};

use crate::engine::MatchEngine;
use crate::input::ResolvedInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CpuLevel {
    Easy,
    Normal,
    Hard,
}

impl MatchEngine {
    /// Deterministic CPU AI faithfully matching SMASH FORGE's Easy / Normal / Hard + Training logic.
    pub(crate) fn compute_ai(&mut self, idx: usize) -> ResolvedInput {
        let mut inp = ResolvedInput::default();

        let mut min_safe_x = f32::INFINITY;
        let mut max_safe_x = f32::NEG_INFINITY;
        let mut floor_y = f32::NEG_INFINITY;
        for p in &self.platforms {
            if p.solid {
                min_safe_x = min_safe_x.min(p.x);
                max_safe_x = max_safe_x.max(p.x + p.w);
                floor_y = floor_y.max(p.y);
            }
        }
        min_safe_x += 20.0;
        max_safe_x -= 20.0;
        let stage_center = self.stage_center_x;

        let (fx, fy, fvy, jumps_left, grounded, cd_up, cd_neutral, ult_meter) = {
            let f = &self.fighters[idx];
            (
                f.x,
                f.y,
                f.vy,
                f.jumps_left,
                f.grounded,
                f.cooldowns.up,
                f.cooldowns.neutral,
                f.ult_meter,
            )
        };

        let over_any_platform = self
            .platforms
            .iter()
            .any(|p| fx >= p.x - 10.0 && fx <= p.x + p.w + 10.0 && fy <= p.y + 40.0);

        if self.config.training {
            if fy > floor_y + 20.0 || fx < min_safe_x || fx > max_safe_x || !over_any_platform {
                if fx < stage_center {
                    inp.right = true;
                    inp.move_x = 1.0;
                } else {
                    inp.left = true;
                    inp.move_x = -1.0;
                }
                if fvy > 1.0 && jumps_left > 0 {
                    inp.jump = true;
                    inp.just_jump = true;
                }
            }
            return inp;
        }

        let aggression = match self.config.cpu_level {
            CpuLevel::Easy => 0.045,
            CpuLevel::Normal => 0.085,
            CpuLevel::Hard => 0.14,
        };

        // 1. Smart off-stage recovery
        if fx < min_safe_x
            || fx > max_safe_x
            || fy > floor_y + 25.0
            || (!over_any_platform && fy > floor_y - 40.0)
        {
            if fx < stage_center {
                inp.right = true;
                inp.move_x = 1.0;
            } else {
                inp.left = true;
                inp.move_x = -1.0;
            }
            if fvy > 1.5 && jumps_left > 0 {
                inp.jump = true;
                inp.just_jump = true;
            } else if fvy > 2.5 && jumps_left == 0 && cd_up == 0.0 {
                inp.up = true;
                inp.just_up_special = true;
            }
            return inp;
        }

        // 2. Chase & combat nearest opponent
        let Some(target_idx) = self.find_nearest_opponent(idx, fx, fy) else {
            return inp;
        };
        let (tx, ty, target_attacking) = {
            let t = &self.fighters[target_idx];
            (t.x, t.y, t.attack_timer > 0)
        };
        let dx = tx - fx;
        let dy = ty - fy;
        let dist = dx.hypot(dy);

        if dx.abs() > 76.0 {
            if dx > 0.0 {
                inp.right = true;
                inp.move_x = 1.0;
            } else {
                inp.left = true;
                inp.move_x = -1.0;
            }
        }

        if dy < -90.0 && jumps_left > 0 && self.rng.chance(0.07) {
            inp.jump = true;
            inp.just_jump = true;
        }

        if ult_meter >= 100.0 && dist < 520.0 && self.rng.chance(aggression * 1.4) {
            inp.just_ultimate = true;
            return inp;
        }

        if dist < 115.0 && self.rng.chance(aggression * 1.7) {
            if dy < -40.0 {
                inp.up = true;
            } else if dy > 40.0 && !grounded {
                inp.down = true;
            }
            inp.just_attack = true;
        } else if dist > 140.0
            && dist < 520.0
            && cd_neutral == 0.0
            && self.rng.chance(aggression * 0.72)
        {
            self.fighters[idx].facing = if dx >= 0.0 { 1 } else { -1 };
            inp.just_special = true;
        } else if self.config.cpu_level == CpuLevel::Hard
            && dist < 135.0
            && target_attacking
            && self.rng.chance(0.22)
        {
            inp.shield = true;
            inp.just_shield = true;
        }

        inp
    }
}
