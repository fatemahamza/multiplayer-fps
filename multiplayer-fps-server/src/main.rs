use anyhow::Result;
use multiplayer_fps_common::{ClientMessage, ServerMessage, GameState, Player, Maze, DEFAULT_PORT};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};
use tracing::{info, warn, error};

pub struct GameServer {
    socket: Arc<UdpSocket>,
    players: Arc<RwLock<HashMap<u32, (Player, SocketAddr)>>>,
    next_player_id: Arc<RwLock<u32>>,
    maze: Maze,
}

impl GameServer {
    pub async fn new(port: u16) -> Result<Self> {
        let socket = UdpSocket::bind(format!("0.0.0.0:{}", port)).await?;
        info!("Server listening on port {}", port);
        
        // Create a simple maze for level 1
        let maze = Maze::new(20, 20);
        
        Ok(Self {
            socket: Arc::new(socket),
            players: Arc::new(RwLock::new(HashMap::new())),
            next_player_id: Arc::new(RwLock::new(1)),
            maze,
        })
    }
    
    pub async fn run(&self) -> Result<()> {
        let socket_clone = Arc::clone(&self.socket);
        
        // Start game loop
        let game_loop_players = Arc::clone(&self.players);
        let game_loop_socket = Arc::clone(&self.socket);
        tokio::spawn(async move {
            let mut ticker = interval(Duration::from_millis(16)); // ~60 FPS
            loop {
                ticker.tick().await;
                Self::game_tick(game_loop_players.clone(), game_loop_socket.clone()).await;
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
                
                let spawn_pos = self.maze.spawn_points[0].clone(); // Simple spawn for now
                let player = Player {
                    id: player_id,
                    username: username.clone(),
                    position: spawn_pos,
                    angle: 0.0,
                    health: 100,
                    score: 0,
                    is_alive: true,
                };
                
                self.players.write().await.insert(player_id, (player.clone(), addr));
                
                let response = ServerMessage::Connected { player_id };
                self.send_to_client(&response, addr).await;
                
                // Notify other players
                let join_message = ServerMessage::PlayerJoined { player: player.clone() };
                self.broadcast_to_others(&join_message, player_id).await;
                
                info!("Player {} connected from {}", username, addr);
            }
            ClientMessage::Move { position, angle } => {
                // Find the player and update their position
                let mut players = self.players.write().await;
                for (_, (player, player_addr)) in players.iter_mut() {
                    if *player_addr == addr {
                        // Validate the move (check collision with maze)
                        if self.maze.is_valid_position(&position) {
                            player.position = position;
                            player.angle = angle;
                        }
                        break;
                    }
                }
            }
            ClientMessage::Shoot { direction } => {
                // TODO: Create projectile
                // Find the shooting player and create a projectile
                info!("Player at {} is shooting in direction {}", addr, direction);
            }
            ClientMessage::Disconnect => {
                // Remove player
                let mut players = self.players.write().await;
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
                    let disconnect_message = ServerMessage::PlayerLeft { player_id };
                    self.broadcast_to_all(&disconnect_message).await;
                    info!("Player {} disconnected", player_id);
                }
            }
        }
    }
    
    async fn game_tick(
        players: Arc<RwLock<HashMap<u32, (Player, SocketAddr)>>>,
        socket: Arc<UdpSocket>
    ) {
        let players_read = players.read().await;
        if players_read.is_empty() {
            return;
        }
        
        // Create game state
        let mut game_players = HashMap::new();
        let mut addresses = Vec::new();
        
        for (id, (player, addr)) in players_read.iter() {
            game_players.insert(*id, player.clone());
            addresses.push(*addr);
        }
        
        let game_state = GameState {
            players: game_players.clone(),
            projectiles: vec![], // TODO: Implement projectiles
            level: 1,
        };

        drop(players_read);

        // Send to all connected clients
        let message = ServerMessage::GameStateUpdate(game_state);
        for addr in addresses {
            Self::send_to_client_static(&message, addr, &socket).await;
        }
    }
    
    async fn send_to_client(&self, message: &ServerMessage, addr: SocketAddr) {
        Self::send_to_client_static(message, addr, &self.socket).await;
    }
    
    async fn broadcast_to_all(&self, message: &ServerMessage) {
        let players = self.players.read().await;
        for (_, addr) in players.values() {
            Self::send_to_client_static(message, *addr, &self.socket).await;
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
    
    let server = GameServer::new(port).await?;
    server.run().await
}