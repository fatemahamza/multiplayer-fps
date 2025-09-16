use anyhow::Result;
use multiplayer_fps_common::{ClientMessage, ServerMessage, DEFAULT_PORT};
use std::io::{self, Write};
use std::net::SocketAddr;
use tokio::net::UdpSocket;
use tracing::{info, error, warn};

pub struct GameClient {
    socket: UdpSocket,
    server_addr: SocketAddr,
    username: String,
    player_id: Option<u32>,
    last_player_count: usize,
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
        })
    }
    
    pub async fn connect(&mut self) -> Result<()> {
        let message = ClientMessage::Connect {
            username: self.username.clone(),
        };
        
        self.send_message(&message).await?;
        
        // Wait for connection response
        let mut buf = [0u8; 1024];
        match self.socket.recv(&mut buf).await {
            Ok(size) => {
                if let Ok(ServerMessage::Connected { player_id }) = 
                    bincode::deserialize::<ServerMessage>(&buf[..size]) {
                    self.player_id = Some(player_id);
                    info!("Connected to server with player ID: {}", player_id);
                    return Ok(());
                }
            }
            Err(e) => {
                error!("Failed to receive connection response: {}", e);
            }
        }
        
        Err(anyhow::anyhow!("Failed to connect to server"))
    }
    
    async fn send_message(&self, message: &ClientMessage) -> Result<()> {
        let data = bincode::serialize(message)?;
        self.socket.send_to(&data, self.server_addr).await?;
        Ok(())
    }
    
    pub async fn run_game_loop(&mut self) -> Result<()> {
        info!("Game started! Waiting for server updates...");
        println!("Connected! You should see player count updates below:");
        
        // For now, just a simple message loop
        let mut buf = [0u8; 1024];
        loop {
            tokio::select! {
                // Handle incoming server messages
                result = self.socket.recv(&mut buf) => {
                    match result {
                        Ok(size) => {
                            if let Ok(message) = bincode::deserialize::<ServerMessage>(&buf[..size]) {
                                match message {
                                    ServerMessage::GameStateUpdate(state) => {
                                        // Only print when player count changes
                                        if state.players.len() != self.last_player_count {
                                            println!("Players online: {}", state.players.len());
                                            for (id, player) in &state.players {
                                                println!("  - Player {}: {} at ({:.1}, {:.1})", 
                                                    id, player.username, player.position.x, player.position.y);
                                            }
                                            self.last_player_count = state.players.len();
                                        }
                                    }
                                    ServerMessage::PlayerJoined { player } => {
                                        println!("Player '{}' joined the game", player.username);
                                    }
                                    ServerMessage::PlayerLeft { player_id } => {
                                        println!("Player {} left the game", player_id);
                                    }
                                    ServerMessage::Connected { player_id } => {
                                        println!("You are connected as player {}", player_id);
                                    }
                                    ServerMessage::Error(err) => {
                                        println!("Server error: {}", err);
                                    }
                                    other => {
                                        println!("Received: {:?}", other);
                                    }
                                }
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
                // Add a timeout so it doesn't hang forever
                _ = tokio::time::sleep(tokio::time::Duration::from_secs(30)) => {
                    println!("No message from server for 30 seconds, checking connection...");
                }
            }
        }
        
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    
    // Get server IP
    print!("Enter IP Address: ");
    io::stdout().flush()?;
    let mut server_input = String::new();
    io::stdin().read_line(&mut server_input)?;
    let server_addr: SocketAddr = server_input.trim()
        .parse()
        .unwrap_or_else(|_| format!("127.0.0.1:{}", DEFAULT_PORT).parse().unwrap());
    
    // Get username
    print!("Enter Name: ");
    io::stdout().flush()?;
    let mut username = String::new();
    io::stdin().read_line(&mut username)?;
    let username = username.trim().to_string();
    
    println!("Debug: Username is '{}'", username); // Debug line
    println!("Starting...");
    
    let mut client = GameClient::new(server_addr, username).await?;
    client.connect().await?;
    client.run_game_loop().await?;
    
    Ok(())
}