use anyhow::Result;
use multiplayer_fps_common::{
    ClientMessage, ServerMessage, DEFAULT_PORT, Position, current_time_ms,
};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::time::{interval, Duration};
use tracing::{info, error, warn};

mod macroquad_game;

pub struct GameClient {
    socket: UdpSocket,
    server_addr: SocketAddr,
    username: String,
    player_id: Option<u32>,
    last_player_count: usize,
    sequence_number: Arc<AtomicU32>,
    connection_timeout: Duration,
    last_server_message: std::time::Instant,
}

impl GameClient {
    pub async fn new(server_addr: SocketAddr, username: String) -> Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0").await?;
        
        Ok(Self {
            socket,
            server_addr,
            username,
            player_id: None,
            last_player_count: 0,
            sequence_number: Arc::new(AtomicU32::new(0)),
            connection_timeout: Duration::from_secs(10),
            last_server_message: std::time::Instant::now(),
        })
    }
    
    pub async fn connect(&mut self) -> Result<()> {
        println!("Connecting to server...");
        
        let message = ClientMessage::Connect {
            username: self.username.clone(),
        };
        
        self.send_message(&message).await?;
        
        // Wait for connection response with timeout
        let mut buf = [0u8; 1024];
        let start_time = std::time::Instant::now();
        
        while start_time.elapsed() < self.connection_timeout {
            // Try to receive with a short timeout
            tokio::select! {
                result = self.socket.recv(&mut buf) => {
                    match result {
                        Ok(size) => {
                            if let Ok(ServerMessage::Connected { player_id }) = 
                                bincode::deserialize::<ServerMessage>(&buf[..size]) {
                                self.player_id = Some(player_id);
                                self.last_server_message = std::time::Instant::now();
                                info!("Connected to server with player ID: {}", player_id);
                                println!("Connected successfully as player {}", player_id);
                                return Ok(());
                            }
                        }
                        Err(e) => {
                            error!("Failed to receive connection response: {}", e);
                        }
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(100)) => {
                    // Retry connection
                    self.send_message(&message).await?;
                    print!(".");
                    io::stdout().flush()?;
                }
            }
        }
        
        Err(anyhow::anyhow!("Connection timeout - server may be unreachable"))
    }
    
    async fn send_message(&self, message: &ClientMessage) -> Result<()> {
        let data = bincode::serialize(message)?;
        self.socket.send_to(&data, self.server_addr).await?;
        Ok(())
    }
    
    pub async fn run_game_loop(&mut self) -> Result<()> {
        info!("Game started! Waiting for server updates...");
        println!("Connected! Game controls:");
        println!("   - Use WASD to move (when input handling is implemented)");
        println!("   - Mouse to aim and shoot (when input handling is implemented)");
        println!("   - Ctrl+C to quit");
        println!("\nServer updates:");
        
        // Start heartbeat to keep connection alive
        // We'll create a new socket for heartbeat instead of cloning
        let heartbeat_addr = self.server_addr;
        let heartbeat_seq = Arc::clone(&self.sequence_number);
        let heartbeat_player_id = self.player_id;
        
        tokio::spawn(async move {
            // Create a new UDP socket for heartbeat
            if let Ok(heartbeat_socket) = UdpSocket::bind("0.0.0.0:0").await {
                let mut heartbeat_interval = interval(Duration::from_secs(5));
                loop {
                    heartbeat_interval.tick().await;
                    
                    if let Some(_player_id) = heartbeat_player_id {
                        // Send a dummy move message as heartbeat
                        let heartbeat_msg = ClientMessage::Move {
                            position: Position::new(0.0, 0.0), // Will be ignored
                            angle: 0.0,
                            timestamp: current_time_ms(),
                            sequence: heartbeat_seq.fetch_add(1, Ordering::Relaxed),
                        };
                        
                        if let Ok(data) = bincode::serialize(&heartbeat_msg) {
                            let _ = heartbeat_socket.send_to(&data, heartbeat_addr).await;
                        }
                    }
                }
            }
        });
        
        // Main message loop
        let mut buf = [0u8; 1024];
        let mut last_stats_print = std::time::Instant::now();
        let mut total_messages = 0u64;
        let mut total_bytes = 0u64;
        
        loop {
            tokio::select! {
                // Handle incoming server messages
                result = self.socket.recv(&mut buf) => {
                    match result {
                        Ok(size) => {
                            self.last_server_message = std::time::Instant::now();
                            total_messages += 1;
                            total_bytes += size as u64;
                            
                            if let Ok(message) = bincode::deserialize::<ServerMessage>(&buf[..size]) {
                                self.handle_server_message(message).await;
                            } else {
                                warn!("Failed to deserialize message from server");
                            }
                        }
                        Err(e) => {
                            error!("Error receiving message: {}", e);
                            break;
                        }
                    }
                }
                
                // Periodic connection check and stats
                _ = tokio::time::sleep(Duration::from_secs(1)) => {
                    if self.last_server_message.elapsed() > Duration::from_secs(15) {
                        println!("WARNING: No server response for 15 seconds - connection may be lost");
                    }
                    
                    // Print stats every 10 seconds
                    if last_stats_print.elapsed() > Duration::from_secs(10) {
                        let elapsed = last_stats_print.elapsed().as_secs_f32();
                        let msg_rate = total_messages as f32 / elapsed;
                        let bandwidth = (total_bytes as f32 / elapsed) / 1024.0; // KB/s
                        
                        println!("Network stats: {:.1} msg/s, {:.2} KB/s", msg_rate, bandwidth);
                        
                        last_stats_print = std::time::Instant::now();
                        total_messages = 0;
                        total_bytes = 0;
                    }
                }
                
                // Timeout check
                _ = tokio::time::sleep(Duration::from_secs(30)) => {
                    if self.last_server_message.elapsed() > Duration::from_secs(30) {
                        println!("ERROR: Server connection timeout - exiting");
                        break;
                    }
                }
            }
        }
        
        // Send disconnect message before closing
        let disconnect_msg = ClientMessage::Disconnect;
        let _ = self.send_message(&disconnect_msg).await;
        
        Ok(())
    }
    
    async fn handle_server_message(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::GameStateUpdate(state) => {
                // Only print when player count changes to reduce spam
                if state.players.len() != self.last_player_count {
                    println!("\nPlayers online: {}", state.players.len());
                    
                    for (id, player) in &state.players {
                        let status_icon = if player.is_alive { "ALIVE" } else { "DEAD" };
                        let my_player = if Some(*id) == self.player_id { " (YOU)" } else { "" };
                        
                        println!("   {} Player {}: {} at ({:.1}, {:.1}) HP:{} Score:{}{}", 
                            status_icon, id, player.username, 
                            player.position.x, player.position.y,
                            player.health, player.score, my_player);
                    }
                    
                    self.last_player_count = state.players.len();
                }
                
                // Show projectile count if there are any
                if !state.projectiles.is_empty() {
                    println!("PROJECTILES: {} active", state.projectiles.len());
                }
                
                // Show my player's current stats
                if let Some(my_id) = self.player_id {
                    if let Some(my_player) = state.players.get(&my_id) {
                        if my_player.health < 100 {
                            println!("HEALTH: Your health: {}/100", my_player.health);
                        }
                        if my_player.score > 0 {
                            println!("SCORE: Your score: {}", my_player.score);
                        }
                    }
                }
            }
            
            ServerMessage::PlayerJoined { player } => {
                println!("JOIN: Player '{}' joined the game (ID: {})", player.username, player.id);
            }
            
            ServerMessage::PlayerLeft { player_id } => {
                println!("LEAVE: Player {} left the game", player_id);
            }
            
            ServerMessage::Connected { player_id } => {
                println!("CONNECTED: You are connected as player {}", player_id);
                self.player_id = Some(player_id);
            }
            
            ServerMessage::ProjectileHit { projectile_id: _, target_player_id, damage, new_health } => {
                if Some(target_player_id) == self.player_id {
                    println!("HIT: You were hit! -{} damage (Health: {})", damage, new_health);
                } else {
                    println!("HIT: Player {} was hit for {} damage", target_player_id, damage);
                }
            }
            
            ServerMessage::PlayerDied { player_id } => {
                if Some(player_id) == self.player_id {
                    println!("DEATH: You died! Respawning in 3 seconds...");
                } else {
                    println!("DEATH: Player {} was eliminated", player_id);
                }
            }
            
            ServerMessage::Error(err) => {
                println!("ERROR: Server error: {}", err);
            }
        }
    }
    
    // Future methods for when input handling is implemented by teammate
    #[allow(dead_code)]
    pub async fn send_move(&self, position: Position, angle: f32) -> Result<()> {
        let message = ClientMessage::Move {
            position,
            angle,
            timestamp: current_time_ms(),
            sequence: self.sequence_number.fetch_add(1, Ordering::Relaxed),
        };
        self.send_message(&message).await
    }
    
    #[allow(dead_code)]
    pub async fn send_shoot(&self, direction: f32) -> Result<()> {
        let message = ClientMessage::Shoot {
            direction,
            timestamp: current_time_ms(),
            sequence: self.sequence_number.fetch_add(1, Ordering::Relaxed),
        };
        self.send_message(&message).await
    }
}

fn main() -> Result<()> {
    // Check for command line argument to run macroquad directly
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "macroquad" {
        // This shouldn't be reached if we use the bin approach
        return Ok(());
    }
    if args.len() > 1 && args[1] == "multiplayer" {
        return run_multiplayer_tokio();
    }

    println!("Multiplayer FPS Client");
    println!("======================");
    println!("1. Start Macroquad game (local maze rendering)");
    println!("2. Connect to multiplayer server");

    print!("Choose option (1 or 2): ");
    io::stdout().flush()?;
    let mut choice = String::new();
    io::stdin().read_line(&mut choice)?;

    match choice.trim() {
        "1" => {
            println!("Starting Macroquad game...");
            println!("Use WASD to move, mouse to aim, ESC to quit");

            // Launch the macroquad binary
            let status = std::process::Command::new("cargo")
                .args(&["run", "--bin", "macroquad-game"])
                .status()?;

            if !status.success() {
                println!("Failed to start Macroquad game");
            }
            Ok(())
        }
        "2" => {
            println!("Starting multiplayer client...");
            run_multiplayer_tokio()
        }
        _ => {
            println!("Invalid choice. Please run again and choose 1 or 2.");
            Ok(())
        }
    }
}

#[tokio::main]
async fn run_multiplayer_tokio() -> Result<()> {
    run_multiplayer().await
}

async fn run_multiplayer() -> Result<()> {
    tracing_subscriber::fmt::init();

    // Get server IP with better UX
    print!("Enter server IP address (or press Enter for localhost): ");
    io::stdout().flush()?;
    let mut server_input = String::new();
    io::stdin().read_line(&mut server_input)?;

    let server_addr: SocketAddr = if server_input.trim().is_empty() {
        format!("127.0.0.1:{}", DEFAULT_PORT).parse()?
    } else {
        server_input.trim().parse()
            .unwrap_or_else(|_| {
                println!("WARNING: Invalid IP format, using localhost");
                format!("127.0.0.1:{}", DEFAULT_PORT).parse().unwrap()
            })
    };

    // Get username with validation
    let username = loop {
        print!("Enter your username (3-20 characters): ");
        io::stdout().flush()?;
        let mut username = String::new();
        io::stdin().read_line(&mut username)?;
        let username = username.trim().to_string();

        if username.len() >= 3 && username.len() <= 20 && username.chars().all(|c| c.is_alphanumeric() || c == '_') {
            break username;
        } else {
            println!("ERROR: Username must be 3-20 characters, alphanumeric or underscore only");
        }
    };

    println!("\nStarting client...");
    println!("Connecting to server at {}", server_addr);

    let mut client = GameClient::new(server_addr, username).await?;

    match client.connect().await {
        Ok(()) => {
            println!("\nConnection successful! Starting game...");
            client.run_game_loop().await?;
        }
        Err(e) => {
            println!("\nERROR: Failed to connect to server: {}", e);
            println!("Make sure the server is running and reachable");
            std::process::exit(1);
        }
    }

    println!("\nGoodbye!");
    Ok(())
}