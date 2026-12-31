use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use smashforge_core::{
    decode_packet, encode_packet, ClientMessage, FighterId, NetInput, OnlineMode, ServerMessage,
    StageId, PROTOCOL_VERSION,
};
use smashforge_server::{start_server, ServerConfig};
use tokio::net::UdpSocket;
use tokio_tungstenite::tungstenite::Message as WsMessage;

async fn recv_udp_msg(sock: &UdpSocket) -> ServerMessage {
    let mut buf = vec![0u8; 8192];
    let (n, _) = tokio::time::timeout(Duration::from_secs(3), sock.recv_from(&mut buf))
        .await
        .expect("UDP recv timeout")
        .expect("UDP recv io error");
    decode_packet::<ServerMessage>(&buf[..n]).expect("decode UDP ServerMessage")
}

async fn send_udp_msg(sock: &UdpSocket, target: SocketAddr, msg: &ClientMessage) {
    let bytes = encode_packet(msg).expect("encode UDP ClientMessage");
    sock.send_to(&bytes, target).await.expect("UDP send");
}

#[tokio::test]
async fn live_udp_two_player_room_combat_and_ping() {
    let mut server = start_server(ServerConfig {
        bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        udp_port: 0,
        ws_port: 0,
        client_timeout_secs: 10,
        seed: 2026,
    })
    .await
    .expect("start server");

    let p1 = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let p2 = UdpSocket::bind("127.0.0.1:0").await.unwrap();

    // 1. Handshake & Ping
    send_udp_msg(
        &p1,
        server.udp_addr,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            player_name: "NestorPlayer".into(),
            fighter_id: FighterId::NestorShores,
        },
    )
    .await;
    assert!(matches!(
        recv_udp_msg(&p1).await,
        ServerMessage::Welcome { .. }
    ));

    send_udp_msg(
        &p1,
        server.udp_addr,
        &ClientMessage::Ping {
            nonce: 77,
            client_time_ms: 12345,
        },
    )
    .await;
    assert!(matches!(
        recv_udp_msg(&p1).await,
        ServerMessage::Pong {
            nonce: 77,
            client_time_ms: 12345,
            ..
        }
    ));

    // 2. P1 creates private room
    send_udp_msg(
        &p1,
        server.udp_addr,
        &ClientMessage::CreateRoom {
            stage_id: StageId::TarimaCaracas,
            mode: OnlineMode::OneVsOne,
            max_players: 2,
            stocks: 3,
            items_enabled: false,
            fighter_id: FighterId::NestorShores,
        },
    )
    .await;
    let room_code = match recv_udp_msg(&p1).await {
        ServerMessage::RoomState(summary) => {
            assert_eq!(summary.code.len(), 4);
            assert_eq!(summary.players.len(), 1);
            summary.code
        }
        other => panic!("expected RoomState, got {other:?}"),
    };

    // 3. P2 connects and joins room by code
    send_udp_msg(
        &p2,
        server.udp_addr,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            player_name: "JampieroPlayer".into(),
            fighter_id: FighterId::JampieroFisico,
        },
    )
    .await;
    assert!(matches!(
        recv_udp_msg(&p2).await,
        ServerMessage::Welcome { .. }
    ));

    send_udp_msg(
        &p2,
        server.udp_addr,
        &ClientMessage::JoinRoom {
            room_code: room_code.clone(),
            fighter_id: FighterId::JampieroFisico,
        },
    )
    .await;
    let p1_room = recv_udp_msg(&p1).await;
    let p2_room = recv_udp_msg(&p2).await;
    assert!(matches!(p1_room, ServerMessage::RoomState(r) if r.players.len() == 2));
    assert!(matches!(p2_room, ServerMessage::RoomState(r) if r.players.len() == 2));

    // 4. Host starts the match
    send_udp_msg(&p1, server.udp_addr, &ClientMessage::StartMatch).await;

    let mut p1_started = false;
    let mut p2_started = false;
    for _ in 0..4 {
        if !p1_started {
            if let ServerMessage::MatchStart { your_slot, .. } = recv_udp_msg(&p1).await {
                assert_eq!(your_slot, 0);
                p1_started = true;
            }
        }
        if !p2_started {
            if let ServerMessage::MatchStart { your_slot, .. } = recv_udp_msg(&p2).await {
                assert_eq!(your_slot, 1);
                p2_started = true;
            }
        }
        if p1_started && p2_started {
            break;
        }
    }
    assert!(p1_started && p2_started);

    // 5. Exchange live 60Hz inputs + sticker and verify snapshots arrive with ack_input_seq
    let mut move_right = NetInput::empty();
    move_right.set(NetInput::BTN_RIGHT | NetInput::BTN_SPECIAL, true);
    send_udp_msg(
        &p1,
        server.udp_addr,
        &ClientMessage::InputFrame {
            seq: 1,
            client_frame: 1,
            input: move_right,
        },
    )
    .await;
    send_udp_msg(&p1, server.udp_addr, &ClientMessage::SendSticker { sticker_id: 0 }).await;

    let mut saw_acked_snap = false;
    for _ in 0..30 {
        if let ServerMessage::StateSnapshot {
            server_frame,
            ack_input_seq,
            snapshot,
            ..
        } = recv_udp_msg(&p1).await
        {
            assert_eq!(snapshot.fighters.len(), 2);
            if server_frame >= 1 && ack_input_seq == 1 {
                saw_acked_snap = true;
                break;
            }
        }
    }
    assert!(saw_acked_snap, "Expected authoritative StateSnapshot acknowledging input seq 1");
    server.shutdown();
}

#[tokio::test]
async fn cross_transport_udp_vs_websocket_same_match() {
    let mut server = start_server(ServerConfig {
        bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        udp_port: 0,
        ws_port: 0,
        client_timeout_secs: 10,
        seed: 9999,
    })
    .await
    .expect("start server");

    // Player 1 via native UDP
    let p1_udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    send_udp_msg(
        &p1_udp,
        server.udp_addr,
        &ClientMessage::QuickMatch {
            mode: OnlineMode::OneVsOne,
            fighter_id: FighterId::NestorShores,
        },
    )
    .await;
    assert!(matches!(
        recv_udp_msg(&p1_udp).await,
        ServerMessage::RoomState(r) if r.players.len() == 1
    ));

    // Player 2 via WebSocket (same format used by Render/Koyeb free cloud tier!)
    let ws_url = format!("ws://{}", server.ws_addr);
    let (mut ws_stream, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .expect("WS connect");
    let qm_bytes = encode_packet(&ClientMessage::QuickMatch {
        mode: OnlineMode::OneVsOne,
        fighter_id: FighterId::JampieroFisico,
    })
    .unwrap();
    ws_stream
        .send(WsMessage::Binary(qm_bytes.into()))
        .await
        .unwrap();

    // Both clients should see 2 players in the same auto-paired room
    assert!(matches!(
        recv_udp_msg(&p1_udp).await,
        ServerMessage::RoomState(r) if r.players.len() == 2
    ));
    let ws_msg = match tokio::time::timeout(Duration::from_secs(3), ws_stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
    {
        WsMessage::Binary(b) => decode_packet::<ServerMessage>(&b).unwrap(),
        other => panic!("expected binary ws frame, got {other:?}"),
    };
    assert!(matches!(ws_msg, ServerMessage::RoomState(r) if r.players.len() == 2));

    // Both mark Ready -> auto-starts the match!
    send_udp_msg(
        &p1_udp,
        server.udp_addr,
        &ClientMessage::SetReady { ready: true },
    )
    .await;
    let ready_bytes = encode_packet(&ClientMessage::SetReady { ready: true }).unwrap();
    ws_stream
        .send(WsMessage::Binary(ready_bytes.into()))
        .await
        .unwrap();

    let mut ws_got_snapshot = false;
    for _ in 0..20 {
        if let Some(Ok(WsMessage::Binary(b))) =
            tokio::time::timeout(Duration::from_secs(3), ws_stream.next())
                .await
                .unwrap()
        {
            if let Ok(ServerMessage::StateSnapshot { snapshot, .. }) = decode_packet(&b) {
                assert_eq!(snapshot.fighters.len(), 2);
                assert_eq!(snapshot.fighters[0].fighter_id, FighterId::NestorShores);
                assert_eq!(snapshot.fighters[1].fighter_id, FighterId::JampieroFisico);
                ws_got_snapshot = true;
                break;
            }
        }
    }
    assert!(ws_got_snapshot, "WebSocket player should receive live 60Hz snapshots against UDP rival");
    server.shutdown();
}

#[tokio::test]
async fn http_healthcheck_returns_200_for_free_cloud_tiers() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut server = start_server(ServerConfig {
        bind_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
        udp_port: 0,
        ws_port: 0,
        client_timeout_secs: 10,
        seed: 55,
    })
    .await
    .expect("start server");

    let mut stream = tokio::net::TcpStream::connect(server.ws_addr).await.unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .unwrap();
    let mut resp = String::new();
    stream.read_to_string(&mut resp).await.unwrap();
    assert!(resp.starts_with("HTTP/1.1 200 OK"), "unexpected response: {resp}");
    assert!(resp.contains("SMASH FORGE Server OK"));
    server.shutdown();
}
