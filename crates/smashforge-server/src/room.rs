use smashforge_core::ai::CpuLevel;
use smashforge_core::protocol::{
    OnlineMode, ProtocolErrorCode, RoomPlayerInfo, RoomSummary, ServerMessage,
};
use smashforge_core::{
    DetRng, FighterId, FighterSlotSpec, MatchConfig, MatchEngine, NetInput, StageId,
};

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug, Clone)]
pub struct RoomPlayer {
    pub client_id: u32,
    pub slot_index: u8,
    pub name: String,
    pub fighter_id: FighterId,
    pub level: u8,
    pub ready: bool,
    pub ping_ms: u16,
    pub latest_input: NetInput,
    pub last_input_seq: u32,
}

#[derive(Debug)]
pub struct ActiveMatch {
    pub engine: MatchEngine,
    pub seed: u64,
    pub finished_broadcasted: bool,
    pub post_match_ticks: u16,
}

#[derive(Debug)]
pub struct Room {
    pub code: String,
    pub host_client_id: u32,
    pub stage_id: StageId,
    pub mode: OnlineMode,
    pub max_players: u8,
    pub stocks: u8,
    pub items_enabled: bool,
    pub players: Vec<RoomPlayer>,
    pub active_match: Option<ActiveMatch>,
}

impl Room {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        code: String,
        host_client_id: u32,
        host_name: String,
        fighter_id: FighterId,
        stage_id: StageId,
        mode: OnlineMode,
        max_players: u8,
        stocks: u8,
        items_enabled: bool,
    ) -> Self {
        let clamped_max = max_players.clamp(2, 4);
        let clamped_stocks = stocks.clamp(1, 5);
        Self {
            code,
            host_client_id,
            stage_id,
            mode,
            max_players: clamped_max,
            stocks: clamped_stocks,
            items_enabled,
            players: vec![RoomPlayer {
                client_id: host_client_id,
                slot_index: 0,
                name: host_name,
                fighter_id,
                level: 1,
                ready: false,
                ping_ms: 0,
                latest_input: NetInput::empty(),
                last_input_seq: 0,
            }],
            active_match: None,
        }
    }

    pub fn generate_code(rng: &mut DetRng) -> String {
        let mut s = String::with_capacity(4);
        for _ in 0..4 {
            let idx = rng.gen_usize(CODE_ALPHABET.len());
            s.push(CODE_ALPHABET[idx] as char);
        }
        s
    }

    pub fn in_match(&self) -> bool {
        self.active_match.is_some()
    }

    pub fn can_join(&self) -> bool {
        !self.in_match() && (self.players.len() as u8) < self.max_players
    }

    pub fn add_player(
        &mut self,
        client_id: u32,
        name: String,
        fighter_id: FighterId,
        ping_ms: u16,
    ) -> Result<u8, ProtocolErrorCode> {
        if self.in_match() {
            return Err(ProtocolErrorCode::MatchAlreadyStarted);
        }
        if let Some(existing) = self.players.iter().find(|p| p.client_id == client_id) {
            return Ok(existing.slot_index);
        }
        if (self.players.len() as u8) >= self.max_players {
            return Err(ProtocolErrorCode::RoomFull);
        }
        let slot = self.next_free_slot();
        self.players.push(RoomPlayer {
            client_id,
            slot_index: slot,
            name,
            fighter_id,
            level: 1,
            ready: false,
            ping_ms,
            latest_input: NetInput::empty(),
            last_input_seq: 0,
        });
        Ok(slot)
    }

    fn next_free_slot(&self) -> u8 {
        for slot in 0..4u8 {
            if !self.players.iter().any(|p| p.slot_index == slot) {
                return slot;
            }
        }
        self.players.len() as u8
    }

    /// Remove a player from the room. Returns `true` if the room is now empty and should be dropped.
    pub fn remove_player(&mut self, client_id: u32) -> bool {
        if let Some(pos) = self.players.iter().position(|p| p.client_id == client_id) {
            let removed = self.players.remove(pos);
            if let Some(active) = self.active_match.as_mut() {
                if let Some(f) = active.engine.fighters.get_mut(removed.slot_index as usize) {
                    // Hand over disconnected player's slot to CPU so remaining players finish cleanly.
                    f.is_cpu = true;
                }
            }
        }
        if self.players.is_empty() {
            self.active_match = None;
            return true;
        }
        if self.host_client_id == client_id {
            self.host_client_id = self.players[0].client_id;
        }
        // Re-pack slots cleanly if still in lobby
        if !self.in_match() {
            for (i, p) in self.players.iter_mut().enumerate() {
                p.slot_index = i as u8;
            }
        }
        false
    }

    pub fn set_fighter(&mut self, client_id: u32, fighter_id: FighterId) {
        if self.in_match() {
            return;
        }
        if let Some(p) = self.players.iter_mut().find(|p| p.client_id == client_id) {
            p.fighter_id = fighter_id;
        }
    }

    pub fn set_ready(&mut self, client_id: u32, ready: bool) -> bool {
        if self.in_match() {
            return false;
        }
        if let Some(p) = self.players.iter_mut().find(|p| p.client_id == client_id) {
            p.ready = ready;
        }
        self.players.len() >= 2 && self.players.iter().all(|p| p.ready)
    }

    pub fn update_ping(&mut self, client_id: u32, ping_ms: u16) {
        if let Some(p) = self.players.iter_mut().find(|p| p.client_id == client_id) {
            p.ping_ms = ping_ms;
        }
    }

    pub fn record_input(&mut self, client_id: u32, seq: u32, input: NetInput) {
        if let Some(p) = self.players.iter_mut().find(|p| p.client_id == client_id) {
            if seq > p.last_input_seq || p.last_input_seq == 0 {
                p.last_input_seq = seq;
                p.latest_input = input;
            }
        }
    }

    pub fn trigger_sticker(&mut self, client_id: u32, sticker_id: u8) {
        let Some(slot) = self
            .players
            .iter()
            .find(|p| p.client_id == client_id)
            .map(|p| p.slot_index)
        else {
            return;
        };
        if let Some(active) = self.active_match.as_mut() {
            active.engine.trigger_sticker(slot, sticker_id);
        }
    }

    pub fn summary(&self) -> RoomSummary {
        RoomSummary {
            code: self.code.clone(),
            host_client_id: self.host_client_id,
            stage_id: self.stage_id,
            mode: self.mode,
            max_players: self.max_players,
            stocks: self.stocks,
            items_enabled: self.items_enabled,
            in_match: self.in_match(),
            players: self
                .players
                .iter()
                .map(|p| RoomPlayerInfo {
                    client_id: p.client_id,
                    slot_index: p.slot_index,
                    name: p.name.clone(),
                    fighter_id: p.fighter_id,
                    level: p.level,
                    ready: p.ready,
                    is_cpu: false,
                    ping_ms: p.ping_ms,
                })
                .collect(),
        }
    }

    pub fn start_match(&mut self, seed: u64) -> Result<Vec<(u32, ServerMessage)>, ProtocolErrorCode> {
        if self.players.is_empty() {
            return Err(ProtocolErrorCode::InvalidState);
        }

        // Pack slots deterministically 0..N
        for (i, p) in self.players.iter_mut().enumerate() {
            p.slot_index = i as u8;
            p.latest_input = NetInput::empty();
            p.last_input_seq = 0;
        }

        let mut slots: Vec<FighterSlotSpec> = self
            .players
            .iter()
            .map(|p| FighterSlotSpec {
                fighter_id: p.fighter_id,
                is_cpu: false,
                level: p.level,
            })
            .collect();

        // If host launches solo (for quick online server test), add CPU opponent(s) cleanly.
        let min_fighters = match self.mode {
            OnlineMode::FreeForAll => 3,
            OnlineMode::OneVsOne | OnlineMode::SuddenDeath => 2,
        };
        let mut cpu_pick = 0usize;
        while slots.len() < min_fighters {
            let fighter_id = FighterId::ALL[(slots.len() + cpu_pick) % FighterId::ALL.len()];
            cpu_pick += 1;
            slots.push(FighterSlotSpec {
                fighter_id,
                is_cpu: true,
                level: 1,
            });
        }

        let config = MatchConfig {
            stage_id: self.stage_id,
            stocks: self.stocks,
            time_limit_secs: 180.0,
            training: false,
            sudden_death: self.mode == OnlineMode::SuddenDeath,
            items_enabled: self.items_enabled,
            cpu_level: CpuLevel::Normal,
        };

        let engine = MatchEngine::new(config.clone(), &slots, seed);
        self.active_match = Some(ActiveMatch {
            engine,
            seed,
            finished_broadcasted: false,
            post_match_ticks: 0,
        });

        let messages = self
            .players
            .iter()
            .map(|p| {
                (
                    p.client_id,
                    ServerMessage::MatchStart {
                        seed,
                        config: config.clone(),
                        slots: slots.clone(),
                        your_slot: p.slot_index,
                    },
                )
            })
            .collect();

        Ok(messages)
    }

    /// Advance the authoritative 60 Hz match tick if a match is active.
    pub fn step_match_tick(&mut self) -> Vec<(u32, ServerMessage)> {
        let Some(active) = self.active_match.as_mut() else {
            return Vec::new();
        };

        let slot_count = active.engine.fighters.len();
        let mut inputs = vec![NetInput::empty(); slot_count];
        for p in &self.players {
            if let Some(slot) = inputs.get_mut(p.slot_index as usize) {
                *slot = p.latest_input;
            }
        }

        active.engine.step(&inputs);
        let frame = active.engine.frame;
        let state_hash = active.engine.state_hash();
        let snapshot = active.engine.snapshot();

        let mut out = Vec::with_capacity(self.players.len() * 2);
        for p in &self.players {
            out.push((
                p.client_id,
                ServerMessage::StateSnapshot {
                    server_frame: frame,
                    ack_input_seq: p.last_input_seq,
                    state_hash,
                    snapshot: Box::new(snapshot.clone()),
                },
            ));
        }

        if active.engine.finished {
            if !active.finished_broadcasted {
                active.finished_broadcasted = true;
                let winner_slot = active.engine.winner_slot.unwrap_or(0);
                let stats = active.engine.match_stats();
                for p in &self.players {
                    out.push((
                        p.client_id,
                        ServerMessage::MatchFinished {
                            winner_slot,
                            stats: stats.clone(),
                        },
                    ));
                }
            }
            active.post_match_ticks = active.post_match_ticks.saturating_add(1);
            if active.post_match_ticks >= 180 {
                // Return room cleanly to lobby after 3s of victory pose
                self.active_match = None;
                for p in &mut self.players {
                    p.ready = false;
                }
                let summary = self.summary();
                for p in &self.players {
                    out.push((p.client_id, ServerMessage::RoomState(summary.clone())));
                }
            }
        }

        out
    }
}
