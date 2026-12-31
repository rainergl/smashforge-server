use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StageId {
    TarimaCaracas,
    CumbreAvila,
    ColiseoAurora,
}

impl StageId {
    pub const ALL: [StageId; 3] = [
        StageId::TarimaCaracas,
        StageId::CumbreAvila,
        StageId::ColiseoAurora,
    ];

    pub fn spec(self) -> StageSpec {
        match self {
            StageId::TarimaCaracas => StageSpec {
                id: self,
                name: "Tarima Caracas",
                subtitle: "Gran Estadio 2.5D · Bajos Interactivos",
                theme: StageTheme::Concert,
                light_dir: 0.42,
                width: 3400.0,
                height: 1760.0,
                center_x: 1700.0,
                center_y: 980.0,
                blast_zone: BlastZone {
                    left: -460.0,
                    right: 3860.0,
                    top: -520.0,
                    bottom: 2040.0,
                },
                hazards: vec![
                    StageHazard::Subwoofer {
                        x: 870.0,
                        y: 1128.0,
                        radius: 148.0,
                        period: 260,
                        phase: 0,
                        dir_x: 0.62,
                        dir_y: -1.0,
                        bounce_anim: 0.0,
                    },
                    StageHazard::Subwoofer {
                        x: 2530.0,
                        y: 1128.0,
                        radius: 148.0,
                        period: 260,
                        phase: 130,
                        dir_x: -0.62,
                        dir_y: -1.0,
                        bounce_anim: 0.0,
                    },
                ],
                platforms: vec![
                    Platform::solid("main", 780.0, 1140.0, 1840.0, 155.0, true),
                    Platform::solid("wing_l", 240.0, 1110.0, 460.0, 115.0, true),
                    Platform::solid("wing_r", 2700.0, 1110.0, 460.0, 115.0, true),
                    Platform::passthrough("left_low", 920.0, 920.0, 300.0, 22.0, None),
                    Platform::passthrough("right_low", 2180.0, 920.0, 300.0, 22.0, None),
                    Platform::passthrough("center_mid", 1565.0, 870.0, 270.0, 22.0, None),
                    Platform::passthrough("wing_plat_l", 350.0, 895.0, 260.0, 22.0, None),
                    Platform::passthrough("wing_plat_r", 2790.0, 895.0, 260.0, 22.0, None),
                    Platform::passthrough(
                        "top_gantry",
                        1550.0,
                        670.0,
                        300.0,
                        22.0,
                        Some(MoveSpec {
                            axis: MoveAxis::X,
                            amp: 380.0,
                            speed: 0.013,
                            phase: 0.0,
                        }),
                    ),
                ],
                spawns: [
                    SpawnPoint { x: 1475.0, y: 1092.0, facing: 1 },
                    SpawnPoint { x: 1925.0, y: 1092.0, facing: -1 },
                    SpawnPoint { x: 1700.0, y: 822.0, facing: -1 },
                    SpawnPoint { x: 1070.0, y: 872.0, facing: 1 },
                ],
            },
            StageId::CumbreAvila => StageSpec {
                id: self,
                name: "Cumbre del Ávila",
                subtitle: "Gran Cumbre · Trampolín y Viento",
                theme: StageTheme::Avila,
                light_dir: -0.48,
                width: 3400.0,
                height: 1780.0,
                center_x: 1700.0,
                center_y: 990.0,
                blast_zone: BlastZone {
                    left: -460.0,
                    right: 3860.0,
                    top: -520.0,
                    bottom: 2060.0,
                },
                hazards: vec![
                    StageHazard::Spring {
                        x: 1700.0,
                        y: 1038.0,
                        w: 126.0,
                        power: 23.5,
                        bounce_anim: 0.0,
                    },
                    StageHazard::Wind {
                        period: 420,
                        active_len: 145,
                        force: 0.34,
                    },
                ],
                platforms: vec![
                    Platform::solid("island_l", 640.0, 1150.0, 840.0, 148.0, true),
                    Platform::solid("island_r", 1920.0, 1150.0, 840.0, 148.0, true),
                    Platform::solid("outer_l", 160.0, 1060.0, 380.0, 100.0, true),
                    Platform::solid("outer_r", 2860.0, 1060.0, 380.0, 100.0, true),
                    Platform::passthrough(
                        "center_bridge",
                        1525.0,
                        1045.0,
                        350.0,
                        24.0,
                        Some(MoveSpec {
                            axis: MoveAxis::Y,
                            amp: 82.0,
                            speed: 0.017,
                            phase: 0.0,
                        }),
                    ),
                    Platform::passthrough("gym_l", 850.0, 935.0, 340.0, 22.0, None),
                    Platform::passthrough("gym_r", 2210.0, 935.0, 340.0, 22.0, None),
                    Platform::passthrough("summit_top", 1530.0, 740.0, 340.0, 22.0, None),
                ],
                spawns: [
                    SpawnPoint { x: 1320.0, y: 1102.0, facing: 1 },
                    SpawnPoint { x: 2080.0, y: 1102.0, facing: -1 },
                    SpawnPoint { x: 1700.0, y: 692.0, facing: 1 },
                    SpawnPoint { x: 1010.0, y: 887.0, facing: 1 },
                ],
            },
            StageId::ColiseoAurora => StageSpec {
                id: self,
                name: "Coliseo Aurora",
                subtitle: "Gran Arena Competitiva · Sin Trampas",
                theme: StageTheme::Aurora,
                light_dir: 0.32,
                width: 3400.0,
                height: 1760.0,
                center_x: 1700.0,
                center_y: 980.0,
                blast_zone: BlastZone {
                    left: -460.0,
                    right: 3860.0,
                    top: -520.0,
                    bottom: 2040.0,
                },
                hazards: vec![],
                platforms: vec![
                    Platform::solid("main", 680.0, 1140.0, 2040.0, 158.0, true),
                    Platform::passthrough(
                        "wing_l",
                        280.0,
                        965.0,
                        280.0,
                        24.0,
                        Some(MoveSpec {
                            axis: MoveAxis::Y,
                            amp: 76.0,
                            speed: 0.016,
                            phase: 0.0,
                        }),
                    ),
                    Platform::passthrough(
                        "wing_r",
                        2840.0,
                        965.0,
                        280.0,
                        24.0,
                        Some(MoveSpec {
                            axis: MoveAxis::Y,
                            amp: 76.0,
                            speed: 0.016,
                            phase: std::f32::consts::PI,
                        }),
                    ),
                    Platform::passthrough("mid_l", 960.0, 930.0, 340.0, 22.0, None),
                    Platform::passthrough("mid_r", 2100.0, 930.0, 340.0, 22.0, None),
                    Platform::passthrough("top_c", 1520.0, 755.0, 360.0, 22.0, None),
                ],
                spawns: [
                    SpawnPoint { x: 1475.0, y: 1092.0, facing: 1 },
                    SpawnPoint { x: 1925.0, y: 1092.0, facing: -1 },
                    SpawnPoint { x: 1700.0, y: 1092.0, facing: -1 },
                    SpawnPoint { x: 1120.0, y: 882.0, facing: 1 },
                ],
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StageTheme {
    Concert,
    Avila,
    Aurora,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlastZone {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpawnPoint {
    pub x: f32,
    pub y: f32,
    pub facing: i8, // -1 or +1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveAxis {
    X,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoveSpec {
    pub axis: MoveAxis,
    pub amp: f32,
    pub speed: f32,
    pub phase: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Platform {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub base_x: f32,
    pub base_y: f32,
    pub dx: f32,
    pub dy: f32,
    pub w: f32,
    pub h: f32,
    pub solid: bool,
    pub ledges: bool,
    pub movement: Option<MoveSpec>,
}

impl Platform {
    pub fn solid(id: &str, x: f32, y: f32, w: f32, h: f32, ledges: bool) -> Self {
        Self {
            id: id.to_string(),
            x,
            y,
            base_x: x,
            base_y: y,
            dx: 0.0,
            dy: 0.0,
            w,
            h,
            solid: true,
            ledges,
            movement: None,
        }
    }

    pub fn passthrough(
        id: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        movement: Option<MoveSpec>,
    ) -> Self {
        Self {
            id: id.to_string(),
            x,
            y,
            base_x: x,
            base_y: y,
            dx: 0.0,
            dy: 0.0,
            w,
            h,
            solid: false,
            ledges: false,
            movement,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StageHazard {
    Subwoofer {
        x: f32,
        y: f32,
        radius: f32,
        period: u32,
        phase: u32,
        dir_x: f32,
        dir_y: f32,
        bounce_anim: f32,
    },
    Spring {
        x: f32,
        y: f32,
        w: f32,
        power: f32,
        bounce_anim: f32,
    },
    Wind {
        period: u32,
        active_len: u32,
        force: f32,
    },
}

#[derive(Debug, Clone)]
pub struct StageSpec {
    pub id: StageId,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub theme: StageTheme,
    pub light_dir: f32,
    pub width: f32,
    pub height: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub blast_zone: BlastZone,
    pub hazards: Vec<StageHazard>,
    pub platforms: Vec<Platform>,
    pub spawns: [SpawnPoint; 4],
}
