//! Compara el motor en Rust con partidas grabadas del juego original (src/engine/physics.js).
//! Mismas teclas, cuadro por cuadro: posición, daño y vidas deben coincidir.

use smashforge_core::{FighterId, FighterSlotSpec, MatchConfig, MatchEngine, NetInput, StageId};

#[test]
fn el_combate_coincide_con_el_original() {
    let data = include_str!("datos/original.txt");
    let mut engine: Option<MatchEngine> = None;
    let (mut name, mut frame, mut total, mut worst) = (String::new(), 0, 0, 0.0f32);
    let mut failures = Vec::new();
    let mut skip = false;
    for line in data.lines() {
        if let Some(h) = line.strip_prefix("# ") {
            let v: Vec<usize> = h.split(' ').map(|n| n.parse().unwrap()).collect();
            let id = |i: usize| [FighterId::NestorShores, FighterId::JampieroFisico][i];
            let slot = |i: usize| FighterSlotSpec { fighter_id: id(i), is_cpu: false, level: 1 };
            let cfg = MatchConfig {
                stage_id: StageId::ALL[v[0]],
                items_enabled: false,
                sudden_death: v[3] == 1,
                ..MatchConfig::default()
            };
            engine = Some(MatchEngine::new(cfg, &[slot(v[1]), slot(v[2])], 1));
            (name, frame, skip) = (h.to_string(), 0, false);
            continue;
        }
        if skip {
            continue;
        }
        let e = engine.as_mut().unwrap();
        let v: Vec<f32> = line.split(' ').map(|n| n.parse().unwrap()).collect();
        let inp = |b: f32| {
            let mut i = NetInput::empty();
            i.buttons = b as u16;
            i
        };
        e.step(&[inp(v[0]), inp(v[1])]);
        frame += 1;
        total += 1;
        for (k, f) in e.fighters.iter().enumerate() {
            let o = &v[2 + k * 4..6 + k * 4];
            let d = (f.x - o[0]).abs().max((f.y - o[1]).abs());
            worst = worst.max(d);
            if d > 1.0 || f.damage as f32 != o[2] || f.stocks as f32 != o[3] {
                failures.push(format!(
                    "partida [{name}] cuadro {frame} luchador {k}: rust=({:.2},{:.2},{}%,{}) original={o:?}",
                    f.x, f.y, f.damage, f.stocks
                ));
                skip = true;
                break;
            }
        }
    }
    println!("{total} cuadros comparados, mayor diferencia {worst:.3} px");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
