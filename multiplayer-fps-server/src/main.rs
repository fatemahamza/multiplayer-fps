use anyhow::Result;
use multiplayer_fps_common::{
    current_time_ms, ClientMessage, GameState, Maze, MazeDifficulty, Player, Position, Projectile,
    ServerMessage, DEFAULT_PORT, MAX_HEALTH, PLAYER_RADIUS,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration, Instant};
use tracing::{error, info, warn};

// Player state history for lag compensation
#[derive(Clone)]
struct PlayerSnapshot {
    position: Position,
    angle: f32,
    timestamp: u64,
}

#[derive(Debug, Clone, PartialEq, Copy)]
pub enum GamePhase {
    WaitingForPlayers,
    Countdown,
    InProgress,
    GameOver,
}

pub struct GameServer {
    socket: Arc<UdpSocket>,
    players: Arc<RwLock<HashMap<u32, (Player, SocketAddr, Instant)>>>,
    projectiles: Arc<RwLock<Vec<Projectile>>>,
    next_player_id: Arc<RwLock<u32>>,
    next_projectile_id: Arc<RwLock<u32>>,
    maze: Arc<RwLock<Maze>>,
    player_history: Arc<RwLock<HashMap<u32, Vec<PlayerSnapshot>>>>,
    last_tick: Arc<RwLock<Instant>>,
    game_phase: Arc<RwLock<GamePhase>>,
    countdown_start: Arc<RwLock<Option<Instant>>>,
    min_players: usize,
    countdown_duration: Duration,
}

impl GameServer {
    pub async fn new(port: u16) -> Result<Self> {
        let socket = UdpSocket::bind(format!("0.0.0.0:{}", port)).await?;
        info!("Server listening on port {}", port);

        // Generate random difficulty for each server instance
        let difficulties = [
            MazeDifficulty::Easy,
            MazeDifficulty::Medium,
            MazeDifficulty::Hard,
        ];
        let random_seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let difficulty_index = (random_seed % 3) as usize;
        let selected_difficulty = difficulties[difficulty_index].clone();

        let maze = Maze::generate(25, 25, selected_difficulty.clone());

        Ok(Self {
            socket: Arc::new(socket),
            players: Arc::new(RwLock::new(HashMap::new())),
            projectiles: Arc::new(RwLock::new(Vec::new())),
            next_player_id: Arc::new(RwLock::new(1)),
            next_projectile_id: Arc::new(RwLock::new(1)),
            maze: Arc::new(RwLock::new(maze)),
            player_history: Arc::new(RwLock::new(HashMap::new())),
            last_tick: Arc::new(RwLock::new(Instant::now())),
            game_phase: Arc::new(RwLock::new(GamePhase::WaitingForPlayers)),
            countdown_start: Arc::new(RwLock::new(None)),
            min_players: 2,
            countdown_duration: Duration::from_secs(10),
        })
    }

    pub async fn run(&self) -> Result<()> {
        let socket_clone = Arc::clone(&self.socket);

        // Start game loop
        let game_loop_players = Arc::clone(&self.players);
        let game_loop_projectiles = Arc::clone(&self.projectiles);
        let game_loop_socket = Arc::clone(&self.socket);
        let game_loop_maze = Arc::clone(&self.maze);
        let game_loop_last_tick = Arc::clone(&self.last_tick);
        let game_loop_phase = Arc::clone(&self.game_phase);
        let game_loop_countdown = Arc::clone(&self.countdown_start);
        let min_players = self.min_players;
        let countdown_duration = self.countdown_duration;

        tokio::spawn(async move {
            let mut ticker = interval(Duration::from_millis(16)); // ~60 FPS
            loop {
                ticker.tick().await;
                Self::game_tick(
                    game_loop_players.clone(),
                    game_loop_projectiles.clone(),
                    game_loop_socket.clone(),
                    game_loop_maze.clone(),
                    game_loop_last_tick.clone(),
                    game_loop_phase.clone(),
                    game_loop_countdown.clone(),
                    min_players,
                    countdown_duration,
                )
                .await;
            }
        });

        // Start cleanup task for old player history
        let cleanup_history = Arc::clone(&self.player_history);
        tokio::spawn(async move {
            let mut cleanup_ticker = interval(Duration::from_secs(5));
            loop {
                cleanup_ticker.tick().await;
                Self::cleanup_old_history(cleanup_history.clone()).await;
            }
        });

        // Handle incoming messages
        let mut buf = [0u8; 1024];
        loop {
            match socket_clone.recv_from(&mut buf).await {
                Ok((size, addr)) => {
                    if let Ok(message) = bincode::deserialize::<ClientMessage>(&buf[..size]) {
                        GameServer::handle_client_message(
                            message,
                            addr,
                            self.players.clone(),
                            self.projectiles.clone(),
                            self.socket.clone(),
                            self.maze.clone(),
                            self.next_projectile_id.clone(),
                            self.game_phase.clone(),
                        )
                        .await;
                    } else {
                        warn!("Failed to deserialize message from {}", addr);
                    }
                }
                Err(e) => {
                    error!("Error receiving UDP message: {}", e);
                }
            }
        }
    }

    async fn handle_client_message(
        message: ClientMessage,
        client_addr: SocketAddr,
        players: Arc<RwLock<HashMap<u32, (Player, SocketAddr, Instant)>>>,
        projectiles: Arc<RwLock<Vec<Projectile>>>,
        socket: Arc<UdpSocket>,
        maze: Arc<RwLock<Maze>>,
        next_projectile_id: Arc<RwLock<u32>>,
        game_phase: Arc<RwLock<GamePhase>>,
    ) {
        match message {
            ClientMessage::Connect { username } => {
                let mut players_write = players.write().await;

                // Find next available player ID
                let mut player_id = 1u32;
                while players_write.contains_key(&player_id) {
                    player_id += 1;
                }

                // Get spawn position
                let spawn_position = {
                    let maze_read = maze.read().await;
                    maze_read.get_random_spawn_point()
                };

                // Create new player
                let new_player = Player::new(player_id, username.clone(), spawn_position);

                // Add player to the game
                players_write.insert(player_id, (new_player.clone(), client_addr, Instant::now()));

                // Check current game phase
                let current_phase = *game_phase.read().await;
                let player_count = players_write.len();

                println!(
                    "[LOBBY] Player '{}' joined. Players: {}/{} minimum (Phase: {:?})",
                    username, player_count, 2, current_phase
                );

                let maze_difficulty = {
                    let maze_read = maze.read().await;
                    maze_read.difficulty.clone()
                };

                // Send immediate confirmation to the new player
                let confirmation = ServerMessage::Connected {
                    player_id,
                    maze_difficulty,
                };
                for attempt in 1..=3 {
                    GameServer::send_to_client_static(&confirmation, client_addr, &socket).await;
                    if attempt < 3 {
                        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
                    }
                }

                // Send lobby status based on current phase and player count
                let lobby_message = match current_phase {
                    GamePhase::WaitingForPlayers => {
                        if player_count >= 2 {
                            format!(
                                "LOBBY: {} players ready - starting countdown soon!",
                                player_count
                            )
                        } else {
                            format!(
                                "LOBBY: Waiting for {} more players to start",
                                2 - player_count
                            )
                        }
                    }
                    GamePhase::Countdown => "COUNTDOWN: Match starting soon!".to_string(),
                    GamePhase::InProgress => "Match: In progress".to_string(),
                    GamePhase::GameOver => "LOBBY: Game ended, waiting for new Match".to_string(),
                };

                let status_msg = ServerMessage::Error(lobby_message);
                GameServer::send_to_client_static(&status_msg, client_addr, &socket).await;

                // Broadcast player joined message to other players
                let joined_message = ServerMessage::PlayerJoined {
                    player: new_player.clone(),
                };
                for (_, (_, other_addr, _)) in players_write.iter() {
                    if *other_addr != client_addr {
                        GameServer::send_to_client_static(&joined_message, *other_addr, &socket)
                            .await;
                    }
                }

                if matches!(current_phase, GamePhase::InProgress) {
                    let current_projectiles = projectiles.read().await.clone();
                    let mut game_players = HashMap::new();

                    for (id, (player, _, _)) in players_write.iter() {
                        game_players.insert(*id, player.clone());
                    }

                    let game_state = GameState {
                        players: game_players,
                        projectiles: current_projectiles,
                        level: 1,
                        timestamp: current_time_ms(),
                    };

                    let state_message = ServerMessage::GameStateUpdate(game_state);
                    GameServer::send_to_client_static(&state_message, client_addr, &socket).await;
                }

                drop(players_write);
            }

            ClientMessage::Move {
                position,
                angle,
                timestamp: _,
                sequence: _,
            } => {
                let mut players_write = players.write().await;

                if let Some((_player_id, (player, _, last_seen))) = players_write
                    .iter_mut()
                    .find(|(_, (_, addr, _))| *addr == client_addr)
                {
                    let maze_read = maze.read().await;

                    // Validate the new position and only update if player is alive
                    if player.is_alive && maze_read.is_valid_position(&position) {
                        player.position = position.clone();
                        player.angle = angle;
                        *last_seen = Instant::now();
                    }

                    drop(maze_read);
                }

                drop(players_write);
            }

            ClientMessage::Shoot {
                direction,
                timestamp: _,
                sequence: _,
            } => {
                // Only allow shooting if game is in progress
                let current_phase = *game_phase.read().await;
                if current_phase != GamePhase::InProgress {
                    println!(
                        "[SERVER] Player attempted to shoot during {:?} phase - blocked",
                        current_phase
                    );
                    return;
                }

                let mut players_write = players.write().await;

                if let Some((player_id, (player, _, last_seen))) = players_write
                    .iter_mut()
                    .find(|(_, (_, addr, _))| *addr == client_addr)
                {
                    let shooter_id = *player_id;

                    // Only allow shooting if player is alive
                    if !player.is_alive {
                        println!("[SERVER] Dead player {} attempted to shoot", shooter_id);
                        drop(players_write);
                        return;
                    }

                    let projectile_position = player.position.clone();
                    *last_seen = Instant::now();

                    let projectile_id = {
                        let mut next_id = next_projectile_id.write().await;
                        let id = *next_id;
                        *next_id += 1;
                        id
                    };

                    let projectile =
                        Projectile::new(projectile_id, projectile_position, direction, shooter_id);

                    println!(
                        "[SERVER] Player {} fired projectile {} in direction {:.2}",
                        shooter_id, projectile_id, direction
                    );

                    let maze_read = maze.read().await;
                    let hit_result = Self::perform_hitscan(
                        &projectile.position,
                        direction,
                        shooter_id,
                        &players_write,
                        &*maze_read,
                    )
                    .await;
                    drop(maze_read);

                    if let Some((target_id, hit_pos)) = hit_result {
                        println!(
                            "[SERVER] HITSCAN HIT! Player {} hit player {} at ({:.1}, {:.1})",
                            shooter_id, target_id, hit_pos.x, hit_pos.y
                        );

                        if let Some((target_player, _, _)) = players_write.get_mut(&target_id) {
                            target_player.health = 0;
                            target_player.is_alive = false;

                            if let Some((shooter_player, _, _)) = players_write.get_mut(&shooter_id)
                            {
                                shooter_player.score += 1;
                                println!(
                                    "[SERVER] Player {} eliminated player {}! New score: {}",
                                    shooter_id, target_id, shooter_player.score
                                );
                            }

                            let hit_message = ServerMessage::ProjectileHit {
                                projectile_id,
                                target_player_id: target_id,
                                damage: MAX_HEALTH,
                                new_health: 0,
                            };
                            Self::broadcast_to_all_static(&hit_message, &players_write, &socket)
                                .await;

                            let death_message = ServerMessage::PlayerDied {
                                player_id: target_id,
                            };
                            Self::broadcast_to_all_static(&death_message, &players_write, &socket)
                                .await;

                            let alive_players: Vec<_> = players_write
                                .values()
                                .filter(|(player, _, _)| player.is_alive)
                                .collect();

                            if alive_players.len() == 1 {
                                let winner = alive_players[0].0.clone();

                                *game_phase.write().await = GamePhase::GameOver;

                                let victory_msg = ServerMessage::Error(format!(
                                    "VICTORY: {} wins the Match!",
                                    winner.username
                                ));
                                Self::broadcast_to_all_static(
                                    &victory_msg,
                                    &players_write,
                                    &socket,
                                )
                                .await;
                            } else if alive_players.is_empty() {
                                *game_phase.write().await = GamePhase::GameOver;

                                let draw_msg = ServerMessage::Error(
                                    "DRAW: All players eliminated!".to_string(),
                                );
                                Self::broadcast_to_all_static(&draw_msg, &players_write, &socket)
                                    .await;
                            }
                        }
                    } else {
                        println!(
                            "[SERVER] Player {} missed with projectile {}",
                            shooter_id, projectile_id
                        );
                    }
                }

                drop(players_write);
            }

            ClientMessage::Disconnect => {
                let mut players_write = players.write().await;

                if let Some((player_id, (player, _))) = players_write
                    .iter()
                    .find(|(_, (_, addr, _))| *addr == client_addr)
                    .map(|(id, (p, a, _))| (*id, (p.clone(), *a)))
                {
                    players_write.remove(&player_id);
                    // Send PlayerLeft message to remaining players
                    let disconnect_msg = ServerMessage::PlayerLeft { player_id };
                    for (_, (_, addr, _)) in players_write.iter() {
                        GameServer::send_to_client_static(&disconnect_msg, *addr, &socket).await;
                    }
                }

                drop(players_write);
            }
        }
    }

    async fn perform_hitscan(
        start_pos: &Position,
        direction: f32,
        shooter_id: u32,
        players: &HashMap<u32, (Player, SocketAddr, Instant)>,
        maze: &Maze,
    ) -> Option<(u32, Position)> {
        let max_range = 15.0;
        let step_size = 0.1;
        let steps = (max_range / step_size) as i32;

        let dx = direction.cos() * step_size;
        let dy = direction.sin() * step_size;

        let mut current_pos = start_pos.clone();

        for _step in 0..steps {
            current_pos.x += dx;
            current_pos.y += dy;

            // Check wall collision
            if !maze.is_valid_position(&current_pos) {
                break; // Hit wall, stop raycast
            }

            // Check player collision
            for (player_id, (player, _, _)) in players {
                if *player_id != shooter_id && player.is_alive {
                    let distance = current_pos.distance_to(&player.position);
                    if distance <= PLAYER_RADIUS {
                        return Some((*player_id, current_pos.clone()));
                    }
                }
            }
        }

        None // No hit
    }

    async fn game_tick(
        players: Arc<RwLock<HashMap<u32, (Player, SocketAddr, Instant)>>>,
        _projectiles: Arc<RwLock<Vec<Projectile>>>,
        socket: Arc<UdpSocket>,
        _maze: Arc<RwLock<Maze>>,
        last_tick: Arc<RwLock<Instant>>,
        game_phase: Arc<RwLock<GamePhase>>,
        countdown_start: Arc<RwLock<Option<Instant>>>,
        min_players: usize,
        countdown_duration: Duration,
    ) {
        let now = Instant::now();

        // TIMEOUT DETECTION
        {
            let mut players_write = players.write().await;
            let timeout_duration = Duration::from_secs(15);
            let mut timed_out_players = Vec::new();

            for (player_id, (player, _addr, last_seen)) in players_write.iter() {
                if now.duration_since(*last_seen) > timeout_duration {
                    timed_out_players.push((*player_id, player.username.clone()));
                }
            }

            for (player_id, username) in timed_out_players {
                println!("[SERVER] Player {} '{}' timed out", player_id, username);
                players_write.remove(&player_id);

                let disconnect_msg = ServerMessage::PlayerLeft { player_id };
                for (_, (_, addr, _)) in players_write.iter() {
                    Self::send_to_client_static(&disconnect_msg, *addr, &socket).await;
                }
            }

            drop(players_write);
        }

        // GAME PHASE MANAGEMENT
        let mut current_phase = *game_phase.read().await;
        let players_read = players.read().await;
        let player_count = players_read.len();
        drop(players_read);

        match current_phase {
            GamePhase::WaitingForPlayers => {
                if player_count >= min_players {
                    println!("[LOBBY] Starting countdown with {} players", player_count);
                    *game_phase.write().await = GamePhase::Countdown;
                    *countdown_start.write().await = Some(now);
                    current_phase = GamePhase::Countdown;

                    // Broadcast countdown start
                    let status_msg =
                        ServerMessage::Error("COUNTDOWN: Match starts in 10 seconds!".to_string());
                    let players_read = players.read().await;
                    for (_, (_, addr, _)) in players_read.iter() {
                        Self::send_to_client_static(&status_msg, *addr, &socket).await;
                    }
                    drop(players_read);
                } else {
                    // Send periodic lobby updates every 2 seconds
                    let last_update = *last_tick.read().await;
                    if now.duration_since(last_update).as_secs() >= 2 {
                        let lobby_msg = format!(
                            "LOBBY: Waiting for {} more players to start",
                            min_players - player_count
                        );
                        let status_message = ServerMessage::Error(lobby_msg);

                        let players_read = players.read().await;
                        for (_, (_, addr, _)) in players_read.iter() {
                            Self::send_to_client_static(&status_message, *addr, &socket).await;
                        }
                        drop(players_read);

                        *last_tick.write().await = now;
                    }
                    return; // Don't send game state updates during waiting phase
                }
            }
            GamePhase::Countdown => {
                if player_count < min_players {
                    println!("[LOBBY] Not enough players, canceling countdown");
                    *game_phase.write().await = GamePhase::WaitingForPlayers;
                    *countdown_start.write().await = None;

                    let status_msg = ServerMessage::Error(format!(
                        "LOBBY: Waiting for {} more players",
                        min_players - player_count
                    ));
                    let players_read = players.read().await;
                    for (_, (_, addr, _)) in players_read.iter() {
                        Self::send_to_client_static(&status_msg, *addr, &socket).await;
                    }
                    drop(players_read);
                    return; // Don't send game state updates
                } else if let Some(start_time) = *countdown_start.read().await {
                    let elapsed = now.duration_since(start_time);
                    if elapsed >= countdown_duration {
                        *game_phase.write().await = GamePhase::InProgress;
                        current_phase = GamePhase::InProgress;

                        let start_msg = ServerMessage::Error("Match STARTED".to_string());
                        let players_read = players.read().await;
                        for (_, (_, addr, _)) in players_read.iter() {
                            Self::send_to_client_static(&start_msg, *addr, &socket).await;
                        }
                        drop(players_read);
                        // Now fall through to send game state
                    } else {
                        // Send countdown updates every second
                        let remaining = (countdown_duration - elapsed).as_secs() + 1;
                        let last_update = *last_tick.read().await;

                        if now.duration_since(last_update).as_secs() >= 1 {
                            let countdown_msg = ServerMessage::Error(format!(
                                "COUNTDOWN: Match starts in {} seconds!",
                                remaining
                            ));
                            let players_read = players.read().await;
                            for (_, (_, addr, _)) in players_read.iter() {
                                Self::send_to_client_static(&countdown_msg, *addr, &socket).await;
                            }
                            drop(players_read);
                            *last_tick.write().await = now;
                        }
                        return; // Don't send game state during countdown
                    }
                }
            }
            GamePhase::InProgress => {
                // Check for winner
                let players_read = players.read().await;
                let alive_players: Vec<_> = players_read
                    .values()
                    .filter(|(player, _, _)| player.is_alive)
                    .collect();

                if alive_players.len() <= 1 && player_count > 1 {
                    if let Some((winner, _, _)) = alive_players.first() {
                        let victory_msg = ServerMessage::Error(format!(
                            "VICTORY: {} wins the Match!",
                            winner.username
                        ));
                        for (_, (_, addr, _)) in players_read.iter() {
                            Self::send_to_client_static(&victory_msg, *addr, &socket).await;
                        }
                    }
                    *game_phase.write().await = GamePhase::GameOver;
                }
                drop(players_read);
                // Fall through to send game state
            }
            GamePhase::GameOver => {
                return; // Don't send updates during game over
            }
        }

        // ONLY send game state updates if in InProgress phase
        if !matches!(current_phase, GamePhase::InProgress) {
            return;
        }

        // Update last tick time
        *last_tick.write().await = now;

        // Send game state update
        let players_read = players.read().await;
        let current_player_count = players_read.len();

        if current_player_count > 0 {
            let mut game_players = HashMap::new();
            let mut addresses = Vec::new();

            for (id, (player, addr, _)) in players_read.iter() {
                game_players.insert(*id, player.clone());
                addresses.push(*addr);
            }

            let game_state = GameState {
                players: game_players,
                projectiles: Vec::new(),
                level: 1,
                timestamp: current_time_ms(),
            };

            drop(players_read);

            let message = ServerMessage::GameStateUpdate(game_state);
            for addr in addresses {
                Self::send_to_client_static(&message, addr, &socket).await;
            }
        }
    }

    async fn cleanup_old_history(player_history: Arc<RwLock<HashMap<u32, Vec<PlayerSnapshot>>>>) {
        let mut history = player_history.write().await;
        let cutoff_time = current_time_ms() - 2000;

        for (_, snapshots) in history.iter_mut() {
            snapshots.retain(|s| s.timestamp > cutoff_time);
        }
    }

    async fn broadcast_to_all_static(
        message: &ServerMessage,
        players: &HashMap<u32, (Player, SocketAddr, Instant)>,
        socket: &UdpSocket,
    ) {
        for (_, (_, addr, _)) in players.iter() {
            Self::send_to_client_static(message, *addr, socket).await;
        }
    }

    async fn send_to_client_static(
        message: &ServerMessage,
        client_addr: SocketAddr,
        socket: &UdpSocket,
    ) {
        match bincode::serialize(message) {
            Ok(data) => {
                match socket.send_to(&data, client_addr).await {
                    Ok(_bytes_sent) => {
                        if matches!(message, ServerMessage::GameStateUpdate(_)) {
                            // Only log game state updates occasionally to reduce spam
                        } else {
                            println!("[UDP] Sent to {}: {:?}", client_addr, message);
                        }
                    }
                    Err(e) => {
                        println!("[UDP] FAILED to send to {}: {}", client_addr, e);
                    }
                }
            }
            Err(e) => {
                println!("[UDP] Serialization failed: {}", e);
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let port = std::env::args()
        .nth(1)
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);

    println!("Starting multiplayer FPS server on port {}", port);
    println!("Game Mode: Last Player Standing Wins");
    println!("Lobby System: Minimum 2 players, 10 second countdown");
    println!("ONE HIT ELIMINATION - no respawns");
    println!("Map: Random difficulty each server instance");
    println!("Ready for players to join the Match!");

    let server = GameServer::new(port).await?;
    server.run().await
}
