use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use smashforge_core::protocol::{
    decode_packet, encode_packet, ClientMessage, OnlineMode, ProtocolErrorCode, ServerMessage,
    DEFAULT_SERVER_PORT, DEFAULT_WS_PORT, PROTOCOL_VERSION,
};
use smashforge_core::{DetRng, FighterId, StageId, TICK_RATE};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::room::Room;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_ip: IpAddr,
    pub udp_port: u16,
    pub ws_port: u16,
    pub client_timeout_secs: u64,
    pub seed: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        let now_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5F01_2026);
        Self {
            bind_ip: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            udp_port: DEFAULT_SERVER_PORT,
            ws_port: DEFAULT_WS_PORT,
            client_timeout_secs: 15,
            seed: now_seed,
        }
    }
}

pub struct RunningServer {
    pub udp_addr: SocketAddr,
    pub ws_addr: SocketAddr,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl RunningServer {
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

enum ServerEvent {
    UdpPacket {
        addr: SocketAddr,
        bytes: Vec<u8>,
    },
    WsConnected {
        conn_id: u64,
        tx: mpsc::UnboundedSender<Vec<u8>>,
    },
    WsPacket {
        conn_id: u64,
        bytes: Vec<u8>,
    },
    WsDisconnected {
        conn_id: u64,
    },
}

enum Endpoint {
    Udp(SocketAddr),
    Ws {
        conn_id: u64,
        tx: mpsc::UnboundedSender<Vec<u8>>,
    },
}

struct ClientSession {
    client_id: u32,
    name: String,
    fighter_id: FighterId,
    room_code: Option<String>,
    ping_ms: u16,
    last_seen: Instant,
    endpoint: Endpoint,
}

struct ServerCore {
    udp_socket: Arc<UdpSocket>,
    next_client_id: u32,
    rng: DetRng,
    timeout: Duration,
    clients: HashMap<u32, ClientSession>,
    udp_index: HashMap<SocketAddr, u32>,
    ws_index: HashMap<u64, u32>,
    rooms: HashMap<String, Room>,
}

impl ServerCore {
    fn new(udp_socket: Arc<UdpSocket>, seed: u64, timeout_secs: u64) -> Self {
        Self {
            udp_socket,
            next_client_id: 1,
            rng: DetRng::new(seed),
            timeout: Duration::from_secs(timeout_secs.max(3)),
            clients: HashMap::new(),
            udp_index: HashMap::new(),
            ws_index: HashMap::new(),
            rooms: HashMap::new(),
        }
    }

    fn alloc_client_id(&mut self) -> u32 {
        let id = self.next_client_id;
        self.next_client_id = self.next_client_id.wrapping_add(1).max(1);
        id
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn send_to_client(&self, client_id: u32, msg: &ServerMessage) {
        let Some(client) = self.clients.get(&client_id) else {
            return;
        };
        let Ok(bytes) = encode_packet(msg) else {
            return;
        };
        match &client.endpoint {
            Endpoint::Udp(addr) => {
                let sock = Arc::clone(&self.udp_socket);
                let target = *addr;
                tokio::spawn(async move {
                    let _ = sock.send_to(&bytes, target).await;
                });
            }
            Endpoint::Ws { tx, .. } => {
                let _ = tx.send(bytes);
            }
        }
    }

    fn broadcast_room_state(&self, room_code: &str) {
        let Some(room) = self.rooms.get(room_code) else {
            return;
        };
        let msg = ServerMessage::RoomState(room.summary());
        for p in &room.players {
            self.send_to_client(p.client_id, &msg);
        }
    }

    fn handle_event(&mut self, event: ServerEvent) {
        match event {
            ServerEvent::UdpPacket { addr, bytes } => {
                let client_id = if let Some(&id) = self.udp_index.get(&addr) {
                    id
                } else {
                    let id = self.alloc_client_id();
                    self.udp_index.insert(addr, id);
                    self.clients.insert(
                        id,
                        ClientSession {
                            client_id: id,
                            name: format!("Jugador {id}"),
                            fighter_id: FighterId::NestorShores,
                            room_code: None,
                            ping_ms: 0,
                            last_seen: Instant::now(),
                            endpoint: Endpoint::Udp(addr),
                        },
                    );
                    id
                };
                if let Some(c) = self.clients.get_mut(&client_id) {
                    c.last_seen = Instant::now();
                }
                if let Ok(msg) = decode_packet::<ClientMessage>(&bytes) {
                    self.handle_client_message(client_id, msg);
                }
            }
            ServerEvent::WsConnected { conn_id, tx } => {
                let id = self.alloc_client_id();
                self.ws_index.insert(conn_id, id);
                self.clients.insert(
                    id,
                    ClientSession {
                        client_id: id,
                        name: format!("Jugador {id}"),
                        fighter_id: FighterId::NestorShores,
                        room_code: None,
                        ping_ms: 0,
                        last_seen: Instant::now(),
                        endpoint: Endpoint::Ws { conn_id, tx },
                    },
                );
            }
            ServerEvent::WsPacket { conn_id, bytes } => {
                let Some(&client_id) = self.ws_index.get(&conn_id) else {
                    return;
                };
                if let Some(c) = self.clients.get_mut(&client_id) {
                    c.last_seen = Instant::now();
                }
                if let Ok(msg) = decode_packet::<ClientMessage>(&bytes) {
                    self.handle_client_message(client_id, msg);
                }
            }
            ServerEvent::WsDisconnected { conn_id } => {
                if let Some(client_id) = self.ws_index.remove(&conn_id) {
                    self.disconnect_client(client_id);
                }
            }
        }
    }

    fn disconnect_client(&mut self, client_id: u32) {
        let Some(session) = self.clients.remove(&client_id) else {
            return;
        };
        match session.endpoint {
            Endpoint::Udp(addr) => {
                self.udp_index.remove(&addr);
            }
            Endpoint::Ws { conn_id, .. } => {
                self.ws_index.remove(&conn_id);
            }
        }
        if let Some(code) = session.room_code {
            self.leave_room_internal(client_id, &code);
        }
    }

    fn leave_room_internal(&mut self, client_id: u32, code: &str) {
        let remove_room = self
            .rooms
            .get_mut(code)
            .map(|r| r.remove_player(client_id))
            .unwrap_or(false);
        if remove_room {
            self.rooms.remove(code);
        } else {
            self.broadcast_room_state(code);
        }
    }

    fn unique_room_code(&mut self) -> String {
        for _ in 0..64 {
            let candidate = Room::generate_code(&mut self.rng);
            if !self.rooms.contains_key(&candidate) {
                return candidate;
            }
        }
        format!("S{:03}", self.rooms.len() % 1000)
    }

    fn handle_client_message(&mut self, client_id: u32, msg: ClientMessage) {
        match msg {
            ClientMessage::Hello {
                protocol_version,
                player_name,
                fighter_id,
            } => {
                if protocol_version != PROTOCOL_VERSION {
                    self.send_to_client(
                        client_id,
                        &ServerMessage::Error {
                            code: ProtocolErrorCode::VersionMismatch,
                            message: format!(
                                "Versión incompatible (servidor v{PROTOCOL_VERSION}, cliente v{protocol_version})"
                            ),
                        },
                    );
                    return;
                }
                if let Some(c) = self.clients.get_mut(&client_id) {
                    let clean = player_name.trim();
                    if !clean.is_empty() {
                        c.name = clean.chars().take(18).collect();
                    }
                    c.fighter_id = fighter_id;
                }
                self.send_to_client(
                    client_id,
                    &ServerMessage::Welcome {
                        client_id,
                        protocol_version: PROTOCOL_VERSION,
                    },
                );
            }

            ClientMessage::CreateRoom {
                stage_id,
                mode,
                max_players,
                stocks,
                items_enabled,
                fighter_id,
            } => {
                if let Some(old_code) = self
                    .clients
                    .get_mut(&client_id)
                    .and_then(|c| c.room_code.take())
                {
                    self.leave_room_internal(client_id, &old_code);
                }
                let code = self.unique_room_code();
                let name = self
                    .clients
                    .get(&client_id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| format!("Jugador {client_id}"));
                let room = Room::new(
                    code.clone(),
                    client_id,
                    name,
                    fighter_id,
                    stage_id,
                    mode,
                    max_players,
                    stocks,
                    items_enabled,
                );
                self.rooms.insert(code.clone(), room);
                if let Some(c) = self.clients.get_mut(&client_id) {
                    c.fighter_id = fighter_id;
                    c.room_code = Some(code.clone());
                }
                self.broadcast_room_state(&code);
            }

            ClientMessage::JoinRoom {
                room_code,
                fighter_id,
            } => {
                let code = room_code.trim().to_uppercase();
                if !self.rooms.contains_key(&code) {
                    self.send_to_client(
                        client_id,
                        &ServerMessage::Error {
                            code: ProtocolErrorCode::RoomNotFound,
                            message: format!("No existe la sala {code}"),
                        },
                    );
                    return;
                }
                if let Some(old_code) = self
                    .clients
                    .get_mut(&client_id)
                    .and_then(|c| c.room_code.take())
                {
                    if old_code != code {
                        self.leave_room_internal(client_id, &old_code);
                    }
                }
                let (name, ping_ms) = self
                    .clients
                    .get(&client_id)
                    .map(|c| (c.name.clone(), c.ping_ms))
                    .unwrap_or_else(|| (format!("Jugador {client_id}"), 0));

                match self
                    .rooms
                    .get_mut(&code)
                    .expect("room checked")
                    .add_player(client_id, name, fighter_id, ping_ms)
                {
                    Ok(_) => {
                        if let Some(c) = self.clients.get_mut(&client_id) {
                            c.fighter_id = fighter_id;
                            c.room_code = Some(code.clone());
                        }
                        self.broadcast_room_state(&code);
                    }
                    Err(err_code) => {
                        let msg = match err_code {
                            ProtocolErrorCode::RoomFull => "La sala está llena".into(),
                            ProtocolErrorCode::MatchAlreadyStarted => {
                                "La partida ya comenzó".into()
                            }
                            _ => "No se pudo entrar a la sala".into(),
                        };
                        self.send_to_client(
                            client_id,
                            &ServerMessage::Error {
                                code: err_code,
                                message: msg,
                            },
                        );
                    }
                }
            }

            ClientMessage::QuickMatch { mode, fighter_id } => {
                if let Some(old_code) = self
                    .clients
                    .get_mut(&client_id)
                    .and_then(|c| c.room_code.take())
                {
                    self.leave_room_internal(client_id, &old_code);
                }

                let existing_code = self
                    .rooms
                    .values()
                    .find(|r| r.mode == mode && r.can_join())
                    .map(|r| r.code.clone());

                if let Some(code) = existing_code {
                    self.handle_client_message(
                        client_id,
                        ClientMessage::JoinRoom {
                            room_code: code,
                            fighter_id,
                        },
                    );
                } else {
                    let max_players = match mode {
                        OnlineMode::FreeForAll => 3,
                        OnlineMode::OneVsOne | OnlineMode::SuddenDeath => 2,
                    };
                    self.handle_client_message(
                        client_id,
                        ClientMessage::CreateRoom {
                            stage_id: StageId::TarimaCaracas,
                            mode,
                            max_players,
                            stocks: if mode == OnlineMode::SuddenDeath { 1 } else { 3 },
                            items_enabled: true,
                            fighter_id,
                        },
                    );
                }
            }

            ClientMessage::SelectFighter { fighter_id } => {
                let code = self.clients.get(&client_id).and_then(|c| c.room_code.clone());
                if let Some(c) = self.clients.get_mut(&client_id) {
                    c.fighter_id = fighter_id;
                }
                if let Some(code) = code {
                    if let Some(r) = self.rooms.get_mut(&code) {
                        r.set_fighter(client_id, fighter_id);
                    }
                    self.broadcast_room_state(&code);
                }
            }

            ClientMessage::SelectStage { stage_id } => {
                let Some(code) = self.clients.get(&client_id).and_then(|c| c.room_code.clone())
                else {
                    return;
                };
                if let Some(r) = self.rooms.get_mut(&code) {
                    if r.host_client_id != client_id {
                        self.send_to_client(
                            client_id,
                            &ServerMessage::Error {
                                code: ProtocolErrorCode::NotHost,
                                message: "Solo el anfitrión puede cambiar la arena".into(),
                            },
                        );
                        return;
                    }
                    if !r.in_match() {
                        r.stage_id = stage_id;
                    }
                }
                self.broadcast_room_state(&code);
            }

            ClientMessage::SetReady { ready } => {
                let Some(code) = self.clients.get(&client_id).and_then(|c| c.room_code.clone())
                else {
                    return;
                };
                let all_ready = self
                    .rooms
                    .get_mut(&code)
                    .map(|r| r.set_ready(client_id, ready))
                    .unwrap_or(false);
                self.broadcast_room_state(&code);
                if all_ready {
                    self.launch_room_match(&code);
                }
            }

            ClientMessage::StartMatch => {
                let Some(code) = self.clients.get(&client_id).and_then(|c| c.room_code.clone())
                else {
                    return;
                };
                let is_host = self
                    .rooms
                    .get(&code)
                    .is_some_and(|r| r.host_client_id == client_id);
                if !is_host {
                    self.send_to_client(
                        client_id,
                        &ServerMessage::Error {
                            code: ProtocolErrorCode::NotHost,
                            message: "Solo el anfitrión puede iniciar la partida".into(),
                        },
                    );
                    return;
                }
                self.launch_room_match(&code);
            }

            ClientMessage::InputFrame { seq, input, .. } => {
                if let Some(code) = self.clients.get(&client_id).and_then(|c| c.room_code.clone()) {
                    if let Some(r) = self.rooms.get_mut(&code) {
                        r.record_input(client_id, seq, input);
                    }
                }
            }

            ClientMessage::SendSticker { sticker_id } => {
                if let Some(code) = self.clients.get(&client_id).and_then(|c| c.room_code.clone()) {
                    if let Some(r) = self.rooms.get_mut(&code) {
                        r.trigger_sticker(client_id, sticker_id);
                    }
                }
            }

            ClientMessage::Ping {
                nonce,
                client_time_ms,
            } => {
                self.send_to_client(
                    client_id,
                    &ServerMessage::Pong {
                        nonce,
                        client_time_ms,
                        server_time_ms: Self::now_ms(),
                    },
                );
            }

            ClientMessage::LeaveRoom => {
                if let Some(code) = self
                    .clients
                    .get_mut(&client_id)
                    .and_then(|c| c.room_code.take())
                {
                    self.leave_room_internal(client_id, &code);
                }
            }
        }
    }

    fn launch_room_match(&mut self, code: &str) {
        let seed = self.rng.next_u64();
        let start_msgs = match self.rooms.get_mut(code) {
            Some(r) => match r.start_match(seed) {
                Ok(msgs) => msgs,
                Err(_) => return,
            },
            None => return,
        };
        for (cid, msg) in start_msgs {
            self.send_to_client(cid, &msg);
        }
        self.broadcast_room_state(code);
    }

    fn tick_60hz(&mut self) {
        let codes: Vec<String> = self
            .rooms
            .iter()
            .filter(|(_, r)| r.in_match())
            .map(|(k, _)| k.clone())
            .collect();

        for code in codes {
            let messages = match self.rooms.get_mut(&code) {
                Some(r) => r.step_match_tick(),
                None => continue,
            };
            for (cid, msg) in messages {
                self.send_to_client(cid, &msg);
            }
        }
    }

    fn sweep_timeouts(&mut self) {
        let now = Instant::now();
        let expired: Vec<u32> = self
            .clients
            .values()
            .filter(|c| matches!(c.endpoint, Endpoint::Udp(_)) && now.duration_since(c.last_seen) > self.timeout)
            .map(|c| c.client_id)
            .collect();
        for cid in expired {
            self.disconnect_client(cid);
        }
    }
}

/// Inspect the initial HTTP request line on the WebSocket TCP port:
/// if it is a plain HTTP health-check (e.g. Render / Koyeb / browser GET /), return 200 OK.
/// Otherwise upgrade cleanly to a binary WebSocket connection.
async fn handle_tcp_connection(
    mut stream: TcpStream,
    conn_id: u64,
    event_tx: mpsc::UnboundedSender<ServerEvent>,
) {
    // Peek full HTTP request headers (Render / Cloudflare proxies easily send >1 KB of headers
    // before `Upgrade: websocket` and `Sec-WebSocket-Key:`).
    let mut peek_buf = [0u8; 8192];
    let n;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return;
        }
        match tokio::time::timeout(rem, stream.peek(&mut peek_buf)).await {
            Ok(Ok(read_n)) if read_n > 0 => {
                if peek_buf[..read_n].windows(4).any(|w| w == b"\r\n\r\n")
                    || read_n == peek_buf.len()
                {
                    n = read_n;
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            _ => return,
        }
    }
    let head = String::from_utf8_lossy(&peek_buf[..n]).to_ascii_lowercase();
    let is_ws_upgrade = head.contains("sec-websocket-key:")
        || (head.contains("upgrade:") && head.contains("websocket"));
    if (head.starts_with("get ") || head.starts_with("head ")) && !is_ws_upgrade {
        let body = "SMASH FORGE Server OK";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            if head.starts_with("head ") { "" } else { body }
        );
        let _ = stream.write_all(resp.as_bytes()).await;
        let _ = stream.shutdown().await;
        return;
    }

    let Ok(ws_stream) = tokio_tungstenite::accept_async(stream).await else {
        return;
    };
    let (mut ws_sink, mut ws_read) = ws_stream.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Vec<u8>>();

    if event_tx
        .send(ServerEvent::WsConnected {
            conn_id,
            tx: out_tx,
        })
        .is_err()
    {
        return;
    }

    let writer = tokio::spawn(async move {
        while let Some(bytes) = out_rx.recv().await {
            if ws_sink.send(WsMessage::Binary(bytes.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = ws_read.next().await {
        match msg {
            WsMessage::Binary(data) => {
                if event_tx
                    .send(ServerEvent::WsPacket {
                        conn_id,
                        bytes: data.to_vec(),
                    })
                    .is_err()
                {
                    break;
                }
            }
            WsMessage::Close(_) => break,
            _ => {}
        }
    }

    writer.abort();
    let _ = event_tx.send(ServerEvent::WsDisconnected { conn_id });
}

/// Start the dual UDP + WebSocket authoritative 60Hz SMASH FORGE server.
pub async fn start_server(config: ServerConfig) -> std::io::Result<RunningServer> {
    let udp_bind = SocketAddr::new(config.bind_ip, config.udp_port);
    let ws_bind = SocketAddr::new(config.bind_ip, config.ws_port);

    let udp_socket = Arc::new(UdpSocket::bind(udp_bind).await?);
    let udp_addr = udp_socket.local_addr()?;

    let tcp_listener = TcpListener::bind(ws_bind).await?;
    let ws_addr = tcp_listener.local_addr()?;

    let (event_tx, mut event_rx) = mpsc::unbounded_channel::<ServerEvent>();
    let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();

    // UDP receiver task
    let udp_rx_sock = Arc::clone(&udp_socket);
    let udp_tx = event_tx.clone();
    let udp_task = tokio::spawn(async move {
        let mut buf = vec![0u8; 4096];
        loop {
            match udp_rx_sock.recv_from(&mut buf).await {
                Ok((len, addr)) if len > 0 => {
                    if udp_tx
                        .send(ServerEvent::UdpPacket {
                            addr,
                            bytes: buf[..len].to_vec(),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    });

    // WebSocket + HTTP health-check listener task
    let ws_tx = event_tx.clone();
    let ws_task = tokio::spawn(async move {
        let mut next_conn_id: u64 = 1;
        while let Ok((stream, _)) = tcp_listener.accept().await {
            let _ = stream.set_nodelay(true);
            let cid = next_conn_id;
            next_conn_id = next_conn_id.wrapping_add(1).max(1);
            tokio::spawn(handle_tcp_connection(stream, cid, ws_tx.clone()));
        }
    });

    // Main authoritative 60 Hz actor loop
    let mut core = ServerCore::new(udp_socket, config.seed, config.client_timeout_secs);
    tokio::spawn(async move {
        let mut tick_interval = tokio::time::interval(Duration::from_nanos(1_000_000_000 / TICK_RATE as u64));
        tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut sweep_interval = tokio::time::interval(Duration::from_secs(1));
        sweep_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = &mut shutdown_rx => break,
                maybe_ev = event_rx.recv() => {
                    match maybe_ev {
                        Some(ev) => core.handle_event(ev),
                        None => break,
                    }
                }
                _ = tick_interval.tick() => {
                    core.tick_60hz();
                }
                _ = sweep_interval.tick() => {
                    core.sweep_timeouts();
                }
            }
        }
        udp_task.abort();
        ws_task.abort();
    });

    Ok(RunningServer {
        udp_addr,
        ws_addr,
        shutdown_tx: Some(shutdown_tx),
    })
}

/// Detect local Wi-Fi/LAN IPv4 without sending any network traffic.
pub fn detect_lan_ip() -> Option<IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    Some(sock.local_addr().ok()?.ip())
}
