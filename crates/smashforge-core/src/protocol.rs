use serde::{Deserialize, Serialize};

use crate::engine::{FighterSlotSpec, MatchConfig, MatchSnapshot};
use crate::fighter::FighterId;
use crate::input::NetInput;
use crate::stage::StageId;

pub const PROTOCOL_VERSION: u16 = 2;
pub const PACKET_MAGIC: [u8; 2] = *b"SF";
pub const DEFAULT_SERVER_PORT: u16 = 7878;
pub const DEFAULT_WS_PORT: u16 = 7879;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnlineMode {
    OneVsOne,
    FreeForAll,
    SuddenDeath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtocolErrorCode {
    VersionMismatch,
    RoomNotFound,
    RoomFull,
    MatchAlreadyStarted,
    NotHost,
    InvalidState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPlayerInfo {
    pub client_id: u32,
    pub slot_index: u8,
    pub name: String,
    pub fighter_id: FighterId,
    pub level: u8,
    pub ready: bool,
    pub is_cpu: bool,
    pub ping_ms: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSummary {
    pub code: String,
    pub host_client_id: u32,
    pub stage_id: StageId,
    pub mode: OnlineMode,
    pub max_players: u8,
    pub stocks: u8,
    pub items_enabled: bool,
    pub in_match: bool,
    pub players: Vec<RoomPlayerInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerMatchStats {
    pub slot_index: u8,
    pub fighter_id: FighterId,
    pub kos: u8,
    pub stocks_left: u8,
    pub final_damage: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Hello {
        protocol_version: u16,
        player_name: String,
        fighter_id: FighterId,
    },
    CreateRoom {
        stage_id: StageId,
        mode: OnlineMode,
        max_players: u8,
        stocks: u8,
        items_enabled: bool,
        fighter_id: FighterId,
    },
    JoinRoom {
        room_code: String,
        fighter_id: FighterId,
    },
    QuickMatch {
        mode: OnlineMode,
        fighter_id: FighterId,
    },
    SelectFighter {
        fighter_id: FighterId,
    },
    SelectStage {
        stage_id: StageId,
    },
    SetReady {
        ready: bool,
    },
    StartMatch,
    /// Sent up to 60 Hz during active matches.
    InputFrame {
        seq: u32,
        client_frame: u32,
        input: NetInput,
    },
    SendSticker {
        sticker_id: u8,
    },
    Ping {
        nonce: u32,
        client_time_ms: u64,
    },
    LeaveRoom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome {
        client_id: u32,
        protocol_version: u16,
    },
    RoomState(RoomSummary),
    MatchStart {
        seed: u64,
        config: MatchConfig,
        slots: Vec<FighterSlotSpec>,
        your_slot: u8,
    },
    StateSnapshot {
        server_frame: u32,
        ack_input_seq: u32,
        state_hash: u64,
        snapshot: Box<MatchSnapshot>,
    },
    MatchFinished {
        winner_slot: u8,
        stats: Vec<PlayerMatchStats>,
    },
    Pong {
        nonce: u32,
        client_time_ms: u64,
        server_time_ms: u64,
    },
    Error {
        code: ProtocolErrorCode,
        message: String,
    },
}

#[derive(Debug)]
pub enum CodecError {
    TooShort,
    BadMagic,
    Postcard(postcard::Error),
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "packet too short"),
            Self::BadMagic => write!(f, "invalid SMASH FORGE packet magic"),
            Self::Postcard(e) => write!(f, "binary codec error: {e}"),
        }
    }
}

impl std::error::Error for CodecError {}

/// Serialize any protocol message into a compact binary UDP datagram prefixed with `b"SF"`.
pub fn encode_packet<T: Serialize>(msg: &T) -> Result<Vec<u8>, CodecError> {
    let payload = postcard::to_stdvec(msg).map_err(CodecError::Postcard)?;
    let mut out = Vec::with_capacity(2 + payload.len());
    out.extend_from_slice(&PACKET_MAGIC);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Deserialize a binary UDP datagram prefixed with `b"SF"`.
pub fn decode_packet<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, CodecError> {
    if bytes.len() < 2 {
        return Err(CodecError::TooShort);
    }
    if bytes[0..2] != PACKET_MAGIC {
        return Err(CodecError::BadMagic);
    }
    postcard::from_bytes(&bytes[2..]).map_err(CodecError::Postcard)
}
