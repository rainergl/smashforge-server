pub mod ai;
pub mod combat;
pub mod engine;
pub mod events;
pub mod fighter;
pub mod input;
pub mod power;
pub mod protocol;
pub mod rng;
pub mod stage;

pub use ai::CpuLevel;
pub use combat::{ArenaItem, FighterState, ItemKind, DT, TICK_RATE};
pub use engine::{FighterSlotSpec, FighterSnapshot, MatchConfig, MatchEngine, MatchSnapshot};
pub use events::{AnimState, AttackKind, PowerAnimKind, SoundEvent, VfxEvent};
pub use fighter::{FighterClass, FighterId, FighterSpec, PLAYER_COLORS};
pub use input::{NetInput, ResolvedInput};
pub use power::{PowerConfig, PowerSlot, PowerType};
pub use protocol::{
    decode_packet, encode_packet, ClientMessage, OnlineMode, RoomSummary, ServerMessage,
    DEFAULT_SERVER_PORT, DEFAULT_WS_PORT, PROTOCOL_VERSION,
};
pub use rng::DetRng;
pub use stage::{StageId, StageSpec, StageTheme};

#[cfg(test)]
mod tests {
    use super::*;

    fn two_player_slots(cpu_p2: bool) -> Vec<FighterSlotSpec> {
        vec![
            FighterSlotSpec {
                fighter_id: FighterId::NestorShores,
                is_cpu: false,
                level: 1,
            },
            FighterSlotSpec {
                fighter_id: FighterId::JampieroFisico,
                is_cpu: cpu_p2,
                level: 1,
            },
        ]
    }

    #[test]
    fn deterministic_simulation_matches_bit_for_bit() {
        let cfg = MatchConfig {
            stage_id: StageId::TarimaCaracas,
            stocks: 3,
            time_limit_secs: 180.0,
            training: false,
            sudden_death: false,
            items_enabled: true,
            cpu_level: CpuLevel::Hard,
        };
        let slots = vec![
            FighterSlotSpec {
                fighter_id: FighterId::NestorShores,
                is_cpu: true,
                level: 2,
            },
            FighterSlotSpec {
                fighter_id: FighterId::JampieroFisico,
                is_cpu: true,
                level: 2,
            },
            FighterSlotSpec {
                fighter_id: FighterId::NestorShores,
                is_cpu: true,
                level: 2,
            },
        ];

        let mut engine_a = MatchEngine::new(cfg.clone(), &slots, 0xCAFE_BABE_1234);
        let mut engine_b = MatchEngine::new(cfg, &slots, 0xCAFE_BABE_1234);

        for _ in 0..1800 {
            engine_a.step(&[]);
            engine_b.step(&[]);
            assert_eq!(
                engine_a.state_hash(),
                engine_b.state_hash(),
                "Desync detected at frame {}",
                engine_a.frame
            );
        }
    }

    #[test]
    fn three_hit_combo_deals_damage_and_knockback() {
        let cfg = MatchConfig {
            training: true,
            items_enabled: false,
            ..MatchConfig::default()
        };
        let mut engine = MatchEngine::new(cfg, &two_player_slots(false), 42);
        // Place fighters face-to-face on main stage
        engine.fighters[0].x = 1650.0;
        engine.fighters[0].y = 1090.0;
        engine.fighters[0].facing = 1;
        engine.fighters[0].invuln = 0;
        engine.fighters[1].x = 1710.0;
        engine.fighters[1].y = 1090.0;
        engine.fighters[1].facing = -1;
        engine.fighters[1].invuln = 0;

        let mut atk = NetInput::empty();
        atk.set(NetInput::BTN_ATTACK, true);

        // Press attack on frame 1, release on frame 2, let active frames connect
        engine.step(&[atk, NetInput::empty()]);
        for _ in 0..10 {
            engine.step(&[NetInput::empty(), NetInput::empty()]);
        }

        assert!(
            engine.fighters[1].damage > 0,
            "Expected P2 to take melee damage"
        );
        assert!(
            engine.fighters[1].vx > 0.0,
            "Expected P2 to be knocked right"
        );
    }

    #[test]
    fn jampiero_dash_strike_and_transforms_into_tiger() {
        let cfg = MatchConfig {
            training: true,
            items_enabled: false,
            ..MatchConfig::default()
        };
        let slots = two_player_slots(false);
        let mut engine = MatchEngine::new(cfg, &slots, 7);
        engine.fighters[0].x = 1650.0;
        engine.fighters[0].y = 1090.0;
        engine.fighters[0].facing = 1;
        engine.fighters[0].invuln = 0;
        engine.fighters[1].x = 1730.0;
        engine.fighters[1].y = 1090.0;
        engine.fighters[1].facing = -1;
        engine.fighters[1].invuln = 0;

        // Trigger Jampiero's Tigre Humanoide ultimate
        engine.fighters[1].ult_meter = 100.0;
        let mut ult = NetInput::empty();
        ult.set(NetInput::BTN_ULTIMATE, true);
        engine.step(&[NetInput::empty(), ult]);
        assert!(
            engine.fighters[1].transform_timer > 400,
            "Jampiero's ultimate should activate Tigre Humanoide transformation"
        );
    }

    #[test]
    fn nestor_music_notes_spawn_and_hit_opponent() {
        let cfg = MatchConfig {
            training: true,
            items_enabled: false,
            ..MatchConfig::default()
        };
        let mut engine = MatchEngine::new(cfg, &two_player_slots(false), 99);
        engine.fighters[0].x = 1450.0;
        engine.fighters[0].y = 1090.0;
        engine.fighters[0].facing = 1;
        engine.fighters[0].invuln = 0;
        engine.fighters[1].x = 1780.0;
        engine.fighters[1].y = 1090.0;
        engine.fighters[1].facing = -1;
        engine.fighters[1].invuln = 0;

        let mut spec = NetInput::empty();
        spec.set(NetInput::BTN_SPECIAL, true);
        engine.step(&[spec, NetInput::empty()]);
        assert_eq!(engine.projectiles.len(), 3, "Notas Musicales spawns 3 notes");

        for _ in 0..45 {
            engine.step(&[NetInput::empty(), NetInput::empty()]);
        }
        assert!(
            engine.fighters[1].damage > 0,
            "Music notes should travel across stage and hit P2"
        );
    }

    #[test]
    fn nestor_bloody_roar_alien_phase2_and_beast_drive() {
        let cfg = MatchConfig {
            training: true,
            items_enabled: false,
            ..MatchConfig::default()
        };
        let mut engine = MatchEngine::new(cfg, &two_player_slots(false), 42);
        engine.fighters[0].x = 1520.0;
        engine.fighters[0].y = 1090.0;
        engine.fighters[0].facing = 1;
        engine.fighters[0].invuln = 0;
        engine.fighters[1].x = 1820.0;
        engine.fighters[1].y = 1090.0;
        engine.fighters[1].facing = -1;
        engine.fighters[1].invuln = 0;

        // 0. Pure 4-button rule: pressing Ultimate BEFORE 100% does NOT hijack into Up-Special!
        engine.fighters[0].ult_meter = 60.0;
        let mut early_ult = NetInput::empty();
        early_ult.set(NetInput::BTN_ULTIMATE, true);
        engine.step(&[early_ult, NetInput::empty()]);
        assert_eq!(engine.fighters[0].transform_timer, 0, "Ultimate must not trigger before 100%");
        assert_eq!(engine.fighters[0].attack_timer, 0, "Uncharged Ultimate must NOT hijack into Up-Special");
        // Release button for 1 frame before next press
        engine.step(&[NetInput::empty(), NetInput::empty()]);

        // 1. Activate Néstor Modo Alien (Phase 2) at 100%
        engine.fighters[0].ult_meter = 100.0;
        let mut ult = NetInput::empty();
        ult.set(NetInput::BTN_ULTIMATE, true);
        engine.step(&[ult, NetInput::empty()]);
        assert!(
            engine.fighters[0].transform_timer >= 580,
            "Néstor ultimate should activate Modo Alien Phase 2"
        );

        // Wait for transform attack frames to end
        for _ in 0..35 {
            engine.step(&[NetInput::empty(), NetInput::empty()]);
        }

        // 2. Neutral attack in Modo Alien upgrades to Onda Calígulas (4 piercing notes!) even if UP is held!
        let mut spec = NetInput::empty();
        spec.set(NetInput::BTN_SPECIAL, true);
        spec.set(NetInput::BTN_UP, true);
        engine.step(&[spec, NetInput::empty()]);
        assert_eq!(engine.projectiles.len(), 4, "Onda Calígulas spawns 4 piercing notes");
        assert!(engine.projectiles[0].pierce, "Onda Calígulas notes must pierce");

        // 3. Pressing Ultimate again while already transformed stays pure (does NOT cancel transform!)
        for _ in 0..45 {
            engine.step(&[NetInput::empty(), NetInput::empty()]);
        }
        let prev_timer = engine.fighters[0].transform_timer;
        let mut re_ult = NetInput::empty();
        re_ult.set(NetInput::BTN_ULTIMATE, true);
        engine.step(&[re_ult, NetInput::empty()]);
        assert!(engine.fighters[0].transform_timer >= prev_timer.saturating_sub(2), "Pure Button 4 must not cancel Phase 2");
    }

    #[test]
    fn binary_protocol_roundtrip_and_compact_input_size() {
        let mut inp = NetInput::empty();
        inp.set(NetInput::BTN_RIGHT | NetInput::BTN_JUMP, true);
        inp.set_analog_x(0.85);

        let msg = ClientMessage::InputFrame {
            seq: 120,
            client_frame: 3600,
            input: inp,
        };
        let encoded = encode_packet(&msg).expect("encode input frame");
        assert!(
            encoded.len() <= 16,
            "Input packet must stay ultra-compact for 60Hz UDP (got {} bytes)",
            encoded.len()
        );
        let decoded: ClientMessage = decode_packet(&encoded).expect("decode input frame");
        match decoded {
            ClientMessage::InputFrame {
                seq,
                client_frame,
                input,
            } => {
                assert_eq!(seq, 120);
                assert_eq!(client_frame, 3600);
                assert_eq!(input, inp);
            }
            other => panic!("unexpected message: {other:?}"),
        }

        // Snapshot roundtrip check
        let engine = MatchEngine::new(MatchConfig::default(), &two_player_slots(true), 12345);
        let snap_msg = ServerMessage::StateSnapshot {
            server_frame: 1,
            ack_input_seq: 1,
            state_hash: engine.state_hash(),
            snapshot: Box::new(engine.snapshot()),
        };
        let snap_bytes = encode_packet(&snap_msg).expect("encode snapshot");
        let _decoded_snap: ServerMessage = decode_packet(&snap_bytes).expect("decode snapshot");
    }

    #[test]
    fn sudden_death_match_finishes_with_ko_and_winner() {
        let cfg = MatchConfig {
            stage_id: StageId::ColiseoAurora,
            stocks: 1,
            sudden_death: true,
            items_enabled: false,
            cpu_level: CpuLevel::Hard,
            ..MatchConfig::default()
        };
        let slots = vec![
            FighterSlotSpec {
                fighter_id: FighterId::JampieroFisico,
                is_cpu: true,
                level: 1,
            },
            FighterSlotSpec {
                fighter_id: FighterId::NestorShores,
                is_cpu: true,
                level: 1,
            },
        ];
        let mut engine = MatchEngine::new(cfg, &slots, 777);
        assert_eq!(engine.fighters[0].damage, 150);
        assert_eq!(engine.fighters[0].stocks, 1);

        // Simulate up to 60 seconds (3600 ticks) of sudden death CPU battle
        for _ in 0..3600 {
            engine.step(&[]);
            if engine.finished {
                break;
            }
        }
        assert!(engine.finished, "Sudden death battle should finish cleanly");
        assert!(engine.winner_slot.is_some());
    }
}
