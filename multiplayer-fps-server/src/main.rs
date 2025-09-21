use anyhow::Result;
use multiplayer_fps_common::{
    ClientMessage, ServerMessage, GameState, Player, Maze, Projectile, MazeDifficulty,
    Position, DEFAULT_PORT, PLAYER_RADIUS, current_time_ms, circle_intersects_circle,
    point_in_circle, PROJECTILE_DAMAGE,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration, Instant};
use tracing::{info, warn, error};

// Player state history for lag compensation
#[derive(Clone)]
struct PlayerSnapshot {
    position: Position,
    angle: f32,
    timestamp: u64,
}

pub struct GameServer {
    socket: Arc<UdpSocket>,
    players: Arc<RwLock<HashMap<u32, (Player, SocketAddr)>>>,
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
        info!("Generated {:?} maze ({}x{})", maze.difficulty, maze.width, maze.height);
        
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
                ).await;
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
                        self.handle_client_message(message, addr).await;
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
    
    async fn handle_client_message(&self, message: ClientMessage, addr: SocketAddr) {
        match message {
            ClientMessage::Connect { username } => {
                let player_id = {
                    let mut next_id = self.next_player_id.write().await;
                    let id = *next_id;
                    *next_id += 1;
                    id
                };
                
                let maze = self.maze.read().await;
                let spawn_pos = maze.get_random_spawn_point();
                let player = Player::new(player_id, username.clone(), spawn_pos);
                
                self.players.write().await.insert(player_id, (player.clone(), addr));
                
                // Initialize player history
                self.player_history.write().await.insert(player_id, Vec::new());
                
                let response = ServerMessage::Connected { player_id };
                self.send_to_client(&response, addr).await;
                
                // Notify other players
                let join_message = ServerMessage::PlayerJoined { player: player.clone() };
                self.broadcast_to_others(&join_message, player_id).await;
                
                info!("Player '{}' (ID: {}) connected from {}", username, player_id, addr);
            }
            
            ClientMessage::Move { position, angle, timestamp, sequence: _ } => {
                let mut players = self.players.write().await;
                let maze = self.maze.read().await;
                
                for (player_id, (player, player_addr)) in players.iter_mut() {
                    if *player_addr == addr {
                        // Validate the move with improved collision detection
                        if maze.is_valid_position_with_radius(&position, PLAYER_RADIUS) {
                            player.position = position.clone();
                            player.angle = angle;
                            player.last_update = timestamp;
                            
                            // Store in history for lag compensation
                            let snapshot = PlayerSnapshot {
                                position: position.clone(),
                                angle,
                                timestamp,
                            };
                            
                            if let Ok(mut history) = self.player_history.try_write() {
                                if let Some(player_history) = history.get_mut(player_id) {
                                    player_history.push(snapshot);
                                    // Keep only last 1 second of history
                                    let cutoff_time = current_time_ms() - 1000;
                                    player_history.retain(|s| s.timestamp > cutoff_time);
                                }
                            }
                        } else {
                            // Position invalid, send correction
                            let error_msg = ServerMessage::Error(
                                "Invalid position - collision detected".to_string()
                            );
                            self.send_to_client(&error_msg, *player_addr).await;
                        }
                        break;
                    }
                }
            }
            
            ClientMessage::Shoot { direction, timestamp, sequence: _ } => {
                let mut players = self.players.write().await;
                let mut projectiles = self.projectiles.write().await;
                let mut next_proj_id = self.next_projectile_id.write().await;
                
                // Find the shooting player
                for (player_id, (player, player_addr)) in players.iter() {
                    if *player_addr == addr && player.is_alive {
                        // Get historical position for lag compensation
                        let shoot_position = self.get_historical_position(*player_id, timestamp).await
                            .unwrap_or(player.position.clone());
                        
                        // Create projectile slightly in front of player to avoid self-collision
                        let offset_distance = PLAYER_RADIUS + 0.1;
                        let start_pos = Position {
                            x: shoot_position.x + direction.cos() * offset_distance,
                            y: shoot_position.y + direction.sin() * offset_distance,
                        };
                        
                        let projectile = Projectile::new(*next_proj_id, start_pos, direction, *player_id);
                        *next_proj_id += 1;
                        
                        projectiles.push(projectile);
                        info!("Player {} fired projectile in direction {:.2}", player_id, direction);
                        break;
                    }
                }
            }
            
            ClientMessage::Disconnect => {
                let mut players = self.players.write().await;
                let mut player_history = self.player_history.write().await;
                let mut disconnected_player_id = None;
                
                players.retain(|&player_id, (_, player_addr)| {
                    if *player_addr == addr {
                        disconnected_player_id = Some(player_id);
                        false
                    } else {
                        true
                    }
                });
                
                if let Some(player_id) = disconnected_player_id {
                    player_history.remove(&player_id);
                    let disconnect_message = ServerMessage::PlayerLeft { player_id };
                    self.broadcast_to_all(&disconnect_message).await;
                    info!("Player {} disconnected", player_id);
                }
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
        players: Arc<RwLock<HashMap<u32, (Player, SocketAddr)>>>,
        projectiles: Arc<RwLock<Vec<Projectile>>>,
        socket: Arc<UdpSocket>,
        maze: Arc<RwLock<Maze>>,
        last_tick: Arc<RwLock<Instant>>,
    ) {
        let now = Instant::now();
        let dt = {
            let mut last = last_tick.write().await;
            let delta = now.duration_since(*last).as_secs_f32();
            *last = now;
            delta
        };
        
        // Update projectiles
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
            for (player_id, (player, _)) in players_write.iter_mut() {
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
                            if let Some((shooter, _)) = players_write.get_mut(&projectile.owner_id) {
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
            let death_message = ServerMessage::PlayerDied { player_id: dead_player_id };
            Self::broadcast_to_all_static(&death_message, &players_write, &socket).await;
            
            // Respawn player after 3 seconds (in a real game, you'd handle this more elegantly)
            if let Some((player, _)) = players_write.get_mut(&dead_player_id) {
                tokio::time::sleep(Duration::from_secs(3)).await;
                let maze = maze.read().await;
                let spawn_pos = maze.get_random_spawn_point();
                player.respawn(spawn_pos);
                drop(maze);
            }
        }
        
        // Create and send game state if there are players
        if !players_write.is_empty() {
            let mut game_players = HashMap::new();
            let mut addresses = Vec::new();
            
            for (id, (player, addr)) in players_write.iter() {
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
            
            // Send to all connected clients
            let message = ServerMessage::GameStateUpdate(game_state);
            for addr in addresses {
                Self::send_to_client_static(&message, addr, &socket).await;
            }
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
        players: &HashMap<u32, (Player, SocketAddr)>,
        socket: &UdpSocket
    ) {
        for (_, (_, addr)) in players.iter() {
            Self::send_to_client_static(message, *addr, socket).await;
        }
    }
    
    async fn broadcast_to_others(&self, message: &ServerMessage, exclude_player_id: u32) {
        let players = self.players.read().await;
        for (&player_id, (_, addr)) in players.iter() {
            if player_id != exclude_player_id {
                Self::send_to_client_static(message, *addr, &self.socket).await;
            }
        }
    }
    
    async fn send_to_client_static(message: &ServerMessage, addr: SocketAddr, socket: &UdpSocket) {
        if let Ok(data) = bincode::serialize(message) {
            if let Err(e) = socket.send_to(&data, addr).await {
                warn!("Failed to send to {}: {}", addr, e);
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