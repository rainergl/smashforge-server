use std::net::{IpAddr, Ipv4Addr};

use smashforge_core::{DEFAULT_SERVER_PORT, DEFAULT_WS_PORT};
use smashforge_server::{detect_lan_ip, start_server, ServerConfig};

fn parse_u16_env(key: &str) -> Option<u16> {
    std::env::var(key).ok()?.parse::<u16>().ok()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut cfg = ServerConfig::default();

    // Cloud PaaS compatibility (Render / Koyeb / Railway pass PORT automatically for WS/HTTP).
    if let Some(p) = parse_u16_env("PORT") {
        cfg.ws_port = p;
    }
    if let Some(p) = parse_u16_env("SMASH_UDP_PORT") {
        cfg.udp_port = p;
    }
    if let Some(p) = parse_u16_env("SMASH_WS_PORT") {
        cfg.ws_port = p;
    }

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--udp-port" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse::<u16>() {
                    cfg.udp_port = p;
                }
                i += 2;
            }
            "--ws-port" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse::<u16>() {
                    cfg.ws_port = p;
                }
                i += 2;
            }
            "--host" if i + 1 < args.len() => {
                if let Ok(ip) = args[i + 1].parse::<IpAddr>() {
                    cfg.bind_ip = ip;
                }
                i += 2;
            }
            "--help" | "-h" => {
                println!(
                    "SMASH FORGE Server (Rust 60Hz)\n  --host <IP>       IP de escucha (default 0.0.0.0)\n  --udp-port <PORT> Puerto UDP binario (default {DEFAULT_SERVER_PORT})\n  --ws-port <PORT>  Puerto WebSocket/HTTP (default {DEFAULT_WS_PORT})"
                );
                return Ok(());
            }
            _ => i += 1,
        }
    }

    let mut running = start_server(cfg).await?;
    let lan_ip = detect_lan_ip().unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

    println!("=============================================================");
    println!("  SMASH FORGE — Servidor Online Autoritativo (Rust 60 Hz)");
    println!("=============================================================");
    println!("  PC Local (UDP)        : 127.0.0.1:{}", running.udp_addr.port());
    println!("  PC Local (WebSocket)  : ws://127.0.0.1:{}", running.ws_addr.port());
    println!("  Wi-Fi LAN (UDP)       : {}:{}", lan_ip, running.udp_addr.port());
    println!("  Wi-Fi LAN (WebSocket) : ws://{}:{}", lan_ip, running.ws_addr.port());
    println!("  Salud HTTP (nube)     : http://{}:{}", lan_ip, running.ws_addr.port());
    println!("=============================================================");
    println!("  Presiona Ctrl+C para detener el servidor.");

    tokio::signal::ctrl_c().await?;
    println!("\nDeteniendo SMASH FORGE Server...");
    running.shutdown();
    Ok(())
}
