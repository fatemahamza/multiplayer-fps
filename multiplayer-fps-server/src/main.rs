use anyhow::Result;
use multiplayer_fps_common::{
    circle_intersects_circle, current_time_ms, point_in_circle, ClientMessage, GameState, Maze,
    MazeDifficulty, Player, Position, Projectile, ServerMessage, DEFAULT_PORT, PLAYER_RADIUS,
    PROJECTILE_DAMAGE,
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

pub struct GameServer {
    socket: Arc<UdpSocket>,
    players: Arc<RwLock<HashMap<u32, (Player, SocketAddr, Instant)>>>,
    projectiles: Arc<RwLock<Vec<Projectile>>>,
    next_player_id: Arc<RwLock<u32>>,
    next_projectile_id: Arc<RwLock<u32>>,
    maze: Arc<RwLock<Maze>>,
    player_history: Arc<RwLock<HashMap<u32, Vec<PlayerSnapshot>>>>, // For lag compensation
    last_tick: Arc<RwLock<Instant>>,
}

impl GameServer {
    pub async fn new(port: u16) -> Result<Self> {
        let socket = UdpSocket::bind(format!("0.0.0.0:{}", port)).await?;
        info!("Server listening on port {}", port);

        // Create maze based on environment or default to medium difficulty
        let difficulty = std::env::var("MAZE_DIFFICULTY")
            .map(|d| match d.as_str() {
                "easy" => MazeDifficulty::Easy,
                "hard" => MazeDifficulty::Hard,
                _ => MazeDifficulty::Medium,
            })
            .unwrap_or(MazeDifficulty::Medium);

        let maze = Maze::generate(25, 25, difficulty);
        info!(
            "Generated {:?} maze ({}x{})",
            maze.difficulty, maze.width, maze.height
        );

        Ok(Self {
            socket: Arc::new(socket),
            players: Arc::new(RwLock::new(HashMap::new())),
            projectiles: Arc::new(RwLock::new(Vec::new())),
            next_player_id: Arc::new(RwLock::new(1)),
            next_projectile_id: Arc::new(RwLock::new(1)),
            maze: Arc::new(RwLock::new(maze)),
            player_history: Arc::new(RwLock::new(HashMap::new())),
            last_tick: Arc::new(RwLock::new(Instant::now())),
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

                // Send immediate confirmation to the new player
                let confirmation = ServerMessage::Connected { player_id };

                // Send confirmation multiple times for reliability
                for attempt in 1..=3 {
                    GameServer::send_to_client_static(&confirmation, client_addr, &socket).await;
                    if attempt < 3 {
                        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
                    }
                }

                // Create the updated game state
                let current_projectiles = projectiles.read().await.clone();
                let mut force_game_players = HashMap::new();
                let mut force_addresses = Vec::new();

                for (id, (player, addr, _)) in players_write.iter() {
                    force_game_players.insert(*id, player.clone());
                    force_addresses.push(*addr);
                }

                let force_game_state = GameState {
                    players: force_game_players,
                    projectiles: current_projectiles,
                    level: 1,
                    timestamp: current_time_ms(),
                };

                let force_message = ServerMessage::GameStateUpdate(force_game_state);

                // Send this message multiple times to each client to ensure delivery
                for (i, addr) in force_addresses.iter().enumerate() {
                    for attempt in 1..=10 {
                        GameServer::send_to_client_static(&force_message, *addr, &socket).await;
                        tokio::time::sleep(tokio::time::Duration::from_millis(2)).await;
                    }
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

                // Find the player and update last_seen time
                if let Some((player_id, (player, _, last_seen))) = players_write
                    .iter_mut()
                    .find(|(_, (_, addr, _))| *addr == client_addr)
                {
                    let player_id = *player_id;
                    let maze_read = maze.read().await;

                    // Validate the new position
                    if maze_read.is_valid_position(&position) {
                        player.position = position.clone();
                        player.angle = angle;
                        *last_seen = Instant::now(); // Update last seen time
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
                let mut players_write = players.write().await;

                // Find the shooting player and update last_seen time
                if let Some((player_id, (player, _, last_seen))) = players_write
                    .iter_mut()
                    .find(|(_, (_, addr, _))| *addr == client_addr)
                {
                    let player_id = *player_id;
                    let projectile_position = player.position.clone();
                    *last_seen = Instant::now(); // Update last seen time

                    // Generate projectile ID and use correct argument order
                    let projectile_id = {
                        let mut next_id = next_projectile_id.write().await;
                        let id = *next_id;
                        *next_id += 1;
                        id
                    };

                    // Correct argument order for Projectile::new
                    let projectile = Projectile::new(
                        projectile_id,       // Projectile ID (1st argument)
                        projectile_position, // Position (2nd argument)
                        direction,           // Direction (3rd argument)
                        player_id,           // Owner ID (4th argument)
                    );

                    // Add to projectiles list
                    let mut projectiles_write = projectiles.write().await;
                    projectiles_write.push(projectile.clone());
                    drop(projectiles_write);
                }

                drop(players_write);
            }

            ClientMessage::Disconnect => {
                let mut players_write = players.write().await;

                // Find and remove the player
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

                    // Send updated game state to all remaining players
                    if !players_write.is_empty() {
                        let mut game_players = HashMap::new();
                        let mut addresses = Vec::new();

                        for (id, (player, addr, _)) in players_write.iter() {
                            game_players.insert(*id, player.clone());
                            addresses.push(*addr);
                        }

                        let current_projectiles = projectiles.read().await.clone();

                        let updated_state = GameState {
                            players: game_players,
                            projectiles: current_projectiles,
                            level: 1,
                            timestamp: current_time_ms(),
                        };

                        let state_message = ServerMessage::GameStateUpdate(updated_state);

                        // Send reliable update to remaining players
                        for addr in addresses {
                            for _ in 1..=3 {
                                GameServer::send_to_client_static(&state_message, addr, &socket)
                                    .await;
                                tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;
                            }
                        }
                    }
                }

                drop(players_write);
            }
        }
    }
    async fn get_historical_position(&self, player_id: u32, timestamp: u64) -> Option<Position> {
        let history = self.player_history.read().await;
        if let Some(player_history) = history.get(&player_id) {
            // Find the closest historical position to the timestamp
            let mut best_match = None;
            let mut best_diff = u64::MAX;

            for snapshot in player_history {
                let diff = if snapshot.timestamp > timestamp {
                    snapshot.timestamp - timestamp
                } else {
                    timestamp - snapshot.timestamp
                };

                if diff < best_diff {
                    best_diff = diff;
                    best_match = Some(snapshot.position.clone());
                }
            }

            best_match
        } else {
            None
        }
    }

    async fn game_tick(
        players: Arc<RwLock<HashMap<u32, (Player, SocketAddr, Instant)>>>,
        projectiles: Arc<RwLock<Vec<Projectile>>>,
        socket: Arc<UdpSocket>,
        maze: Arc<RwLock<Maze>>,
        last_tick: Arc<RwLock<Instant>>,
    ) {
        let now = Instant::now();
        
        // TIMEOUT DETECTION - Add this at the very beginning
        {
            let mut players_write = players.write().await;
            let timeout_duration = Duration::from_secs(10); // 10 second timeout
            let mut timed_out_players = Vec::new();
            
            // Find players who haven't been seen recently
            for (player_id, (player, addr, last_seen)) in players_write.iter() {
                if now.duration_since(*last_seen) > timeout_duration {
                    timed_out_players.push((*player_id, player.username.clone()));
                }
            }
            
            // Remove timed out players and send notifications
            for (player_id, username) in timed_out_players {
                println!("[SERVER] Player {} '{}' timed out", player_id, username);
                players_write.remove(&player_id);
                
                // Send PlayerLeft message to remaining players
                let disconnect_msg = ServerMessage::PlayerLeft { player_id };
                for (_, (_, addr, _)) in players_write.iter() {
                    Self::send_to_client_static(&disconnect_msg, *addr, &socket).await;
                }
            }
            
            drop(players_write);
        }
        
        let dt = {
            let mut last = last_tick.write().await;
            let delta = now.duration_since(*last).as_secs_f32();
            *last = now;
            delta
        };

        // CRITICAL: Read players first to get current count
        let players_read = players.read().await;
        let current_player_count = players_read.len();
        drop(players_read);

        // Only proceed if we have players
        if current_player_count == 0 {
            return;
        }

        // Update projectiles and handle collisions
        let mut projectiles_write = projectiles.write().await;
        let mut players_write = players.write().await;
        let maze_read = maze.read().await;

        // Track hits for this frame
        let mut hits = Vec::new();
        let mut deaths = Vec::new();

        // Update projectile positions and check for collisions
        projectiles_write.retain_mut(|projectile| {
            projectile.update(dt);

            // Check wall collision
            if !maze_read.is_valid_position(&projectile.position) {
                return false; // Remove projectile that hit wall
            }

            // Check player collision
            for (player_id, (player, _, _)) in players_write.iter_mut() {
                if *player_id != projectile.owner_id && player.is_alive {
                    if point_in_circle(&projectile.position, &player.position, PLAYER_RADIUS) {
                        // Hit detected!
                        let old_health = player.health;
                        player.take_damage(projectile.damage);

                        hits.push((*player_id, projectile.id, old_health, player.health));

                        // Check if player died
                        if !player.is_alive {
                            deaths.push(*player_id);
                            // Award point to shooter
                            if let Some((shooter, _, _)) = players_write.get_mut(&projectile.owner_id)
                            {
                                shooter.score += 1;
                            }
                        }

                        return false; // Remove projectile that hit player
                    }
                }
            }

            // Remove expired projectiles
            !projectile.is_expired()
        });

        drop(maze_read);

        // Send hit notifications
        for (target_id, projectile_id, _old_health, new_health) in hits {
            let hit_message = ServerMessage::ProjectileHit {
                projectile_id,
                target_player_id: target_id,
                damage: PROJECTILE_DAMAGE,
                new_health,
            };
            Self::broadcast_to_all_static(&hit_message, &players_write, &socket).await;
        }

        // Send death notifications and respawn
        for dead_player_id in deaths {
            let death_message = ServerMessage::PlayerDied {
                player_id: dead_player_id,
            };
            Self::broadcast_to_all_static(&death_message, &players_write, &socket).await;

            // Respawn player after 3 seconds (in a real game, you'd handle this more elegantly)
            if let Some((player, _, _)) = players_write.get_mut(&dead_player_id) {
                tokio::time::sleep(Duration::from_secs(3)).await;
                let maze = maze.read().await;
                let spawn_pos = maze.get_random_spawn_point();
                player.respawn(spawn_pos);
                drop(maze);
            }
        }

        let mut game_players = HashMap::new();
        let mut addresses = Vec::new();

        // Collect ALL players and their addresses
        for (id, (player, addr, _)) in players_write.iter() {
            game_players.insert(*id, player.clone());
            addresses.push(*addr);
        }

        let projectiles_clone = projectiles_write.clone();

        let game_state = GameState {
            players: game_players,
            projectiles: projectiles_clone,
            level: 1,
            timestamp: current_time_ms(),
        };

        drop(players_write);
        drop(projectiles_write);

        // BROADCAST TO ALL CLIENTS
        let message = ServerMessage::GameStateUpdate(game_state);
        for (i, addr) in addresses.iter().enumerate() {
            Self::send_to_client_static(&message, *addr, &socket).await;
        }
    }

    async fn cleanup_old_history(player_history: Arc<RwLock<HashMap<u32, Vec<PlayerSnapshot>>>>) {
        let mut history = player_history.write().await;
        let cutoff_time = current_time_ms() - 2000; // Keep 2 seconds of history

        for (_, snapshots) in history.iter_mut() {
            snapshots.retain(|s| s.timestamp > cutoff_time);
        }
    }

    async fn send_to_client(&self, message: &ServerMessage, addr: SocketAddr) {
        Self::send_to_client_static(message, addr, &self.socket).await;
    }

    async fn broadcast_to_all(&self, message: &ServerMessage) {
        let players = self.players.read().await;
        Self::broadcast_to_all_static(message, &players, &self.socket).await;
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

    async fn broadcast_to_others(&self, message: &ServerMessage, exclude_player_id: u32) {
        let players = self.players.read().await;
        for (&player_id, (_, addr, _)) in players.iter() {
            if player_id != exclude_player_id {
                Self::send_to_client_static(message, *addr, &self.socket).await;
            }
        }
    }

    async fn send_to_client_static(
        message: &ServerMessage,
        client_addr: SocketAddr,
        socket: &UdpSocket,
    ) {
        match bincode::serialize(message) {
            Ok(data) => {
                match message {
                    ServerMessage::GameStateUpdate(state) => {
                        println!(
                            "[UDP] Sending GameState with {} players to {} (size: {} bytes)",
                            state.players.len(),
                            client_addr,
                            data.len()
                        );
                        for (id, player) in &state.players {
                            println!("[UDP]   Player {}: '{}'", id, player.username);
                        }
                    }
                    _ => {}
                }

                match socket.send_to(&data, client_addr).await {
                    Ok(bytes_sent) => {
                        println!(
                            "[UDP] Successfully sent {} bytes to {}",
                            bytes_sent, client_addr
                        );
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
    println!("Set MAZE_DIFFICULTY environment variable to 'easy', 'medium', or 'hard'");
    println!("Example: MAZE_DIFFICULTY=hard cargo run --bin multiplayer-fps-server");

    let server = GameServer::new(port).await?;
    server.run().await
}