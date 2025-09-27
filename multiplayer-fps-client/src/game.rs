use crate::systems::Systems;
use crate::ui::UI;
use macroquad::prelude::*;
use multiplayer_fps_common::{ClientMessage, Player, Position, ServerMessage, DEFAULT_PORT};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(PartialEq)]
pub enum GameState {
    Menu,
    Connecting,
    Playing,
}

#[derive(PartialEq, Clone)]
pub enum ConnectionStatus {
    Connecting,
    Connected,
    Failed(String),
}

pub struct Game {
    pub state: GameState,
    pub username: String,
    pub server_ip: String,
    pub cursor_pos: usize,
    pub connect_start_time: Option<f64>,
    pub connection_status: Arc<Mutex<ConnectionStatus>>,
    pub network_client: Arc<Mutex<Option<NetworkClient>>>,
    pub my_player_id: Option<u32>, // Store our player ID separately for easier access
}

impl Game {
    pub fn new() -> Self {
        Self {
            state: GameState::Menu,
            username: String::new(),
            server_ip: String::new(),
            cursor_pos: 0,
            connect_start_time: None,
            connection_status: Arc::new(Mutex::new(ConnectionStatus::Connecting)),
            network_client: Arc::new(Mutex::new(None)),
            my_player_id: None,
        }
    }
    pub async fn run(&mut self) {
        let mut systems = Systems::new();
        let ui = UI::new();

        println!("[GAME] Starting game loop...");

        loop {
            // Update
            match self.state {
                GameState::Menu => {
                    ui.handle_menu_input(self).await;
                }
                GameState::Connecting => {
                    self.handle_connecting_state().await;
                }
                GameState::Playing => {
                    systems.update();

                    // In the Playing state
                    if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                        // Process ALL pending messages
                        let messages = client.try_receive_messages();
                        for message in messages {
                            match message {
                                ServerMessage::GameStateUpdate(game_state) => {
                                    println!("[NETWORK] === GameState Update Received ===");
                                    println!(
                                        "  Total players in state: {}",
                                        game_state.players.len()
                                    );
                                    println!("  My player ID: {:?}", client.player_id);

                                    for (id, player) in &game_state.players {
                                        println!(
                                            "  Player {}: '{}' at ({:.1}, {:.1})",
                                            id,
                                            player.username,
                                            player.position.x,
                                            player.position.y
                                        );
                                    }

                                    if self.my_player_id.is_none() {
                                        self.my_player_id = client.player_id;
                                    }

                                    // Don't clear - just update existing players and add new ones
                                    for (player_id, player) in game_state.players {
                                        if Some(player_id) != client.player_id {
                                            systems.other_players.insert(player_id, player);
                                        }
                                    }

                                    println!(
                                        "  Final other_players count: {}",
                                        systems.other_players.len()
                                    );
                                    println!("[NETWORK] === End GameState Update ===");
                                }

                                ServerMessage::Connected { player_id } => {
                                    println!("[NETWORK] Connected as player {}", player_id);
                                    self.my_player_id = Some(player_id);
                                }

                                ServerMessage::PlayerLeft { player_id } => {
                                    println!("[NETWORK] Player {} left", player_id);
                                    systems.other_players.remove(&player_id);
                                    println!(
                                        "[NETWORK] Removed player {}, remaining players: {}",
                                        player_id,
                                        systems.other_players.len()
                                    );
                                }

                                _ => {}
                            }
                        }

                        // Send position update
                        if let Err(e) = client
                            .send_position(
                                Position::new(systems.player.x, systems.player.y),
                                systems.player.angle,
                            )
                            .await
                        {
                            println!("[NETWORK] Failed to send position: {}", e);
                        }
                    }
                }
            }

            // Check if the window is being closed
            if macroquad::input::is_quit_requested() {
                // Send disconnect message
                if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                    let disconnect_msg = ClientMessage::Disconnect;
                    let data = bincode::serialize(&disconnect_msg).unwrap();
                    let _ = client.socket.send_to(&data, client.server_addr);

                    // Give it a moment to send
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                return; // Exit the game loop
            }

            // Render
            clear_background(BLACK);
            match self.state {
                GameState::Menu => ui.render_menu(self),
                GameState::Connecting => ui.render_connecting(self),
                GameState::Playing => {
                    systems.render_first_person_view();
                    ui.render_crosshair(&systems.shooting);
                    ui.render_minimap(&systems);
                    ui.render_hud(&systems, &self.username, self.my_player_id);
                }
            }

            next_frame().await;
        }
    }
    async fn handle_connecting_state(&mut self) {
        let status = {
            let guard = self.connection_status.lock().unwrap();
            guard.clone()
        };

        match status {
            ConnectionStatus::Connecting => {
                println!("[CONNECTION] Still connecting...");
                if let Some(start_time) = self.connect_start_time {
                    if get_time() - start_time > 10.0 {
                        println!("[CONNECTION] Connection timeout");
                        *self.connection_status.lock().unwrap() =
                            ConnectionStatus::Failed("Connection timeout".to_string());
                    }
                }
            }
            ConnectionStatus::Connected => {
                println!("[CONNECTION] Connected successfully!");
                if let Some(start_time) = self.connect_start_time {
                    if get_time() - start_time > 1.0 {
                        println!("[CONNECTION] Transitioning to playing state");
                        self.state = GameState::Playing;
                        self.connect_start_time = None;
                    }
                }
            }
            ConnectionStatus::Failed(ref error) => {
                println!("[CONNECTION] Connection failed: {}", error);
                if let Some(start_time) = self.connect_start_time {
                    if get_time() - start_time > 3.0 {
                        println!("[CONNECTION] Returning to menu");
                        self.state = GameState::Menu;
                        self.connect_start_time = None;
                        *self.connection_status.lock().unwrap() = ConnectionStatus::Connecting;
                    }
                }
            }
        }

        if is_key_pressed(KeyCode::Escape) {
            println!("[CONNECTION] ESC pressed, returning to menu");
            self.state = GameState::Menu;
            self.connect_start_time = None;
            *self.connection_status.lock().unwrap() = ConnectionStatus::Connecting;
        }
    }
}

pub async fn run_game() {
    println!("[GAME] Initializing game...");
    let mut game = Game::new();
    game.run().await;
}

pub struct NetworkClient {
    pub socket: Arc<std::net::UdpSocket>, // Changed from tokio::net::UdpSocket
    pub server_addr: SocketAddr,
    pub player_id: Option<u32>,
}

impl NetworkClient {
    pub async fn new(server_addr: SocketAddr, username: String) -> Result<Self, anyhow::Error> {
        println!(
            "[NETWORK] Creating new network client for server: {}",
            server_addr
        );

        let socket = std::net::UdpSocket::bind("0.0.0.0:0")?;
        socket.set_nonblocking(true)?;
        let socket = Arc::new(socket);

        let message = ClientMessage::Connect {
            username: username.clone(),
        };
        let data = bincode::serialize(&message)?;

        println!("[NETWORK] Sending connection request...");
        socket.send_to(&data, server_addr)?;

        let mut buf = [0u8; 1024];
        println!("[NETWORK] Waiting for server response...");

        // Block until we get a response
        socket.set_nonblocking(false)?;
        let (size, _) = socket.recv_from(&mut buf)?;
        socket.set_nonblocking(true)?;

        if let Ok(ServerMessage::Connected { player_id }) =
            bincode::deserialize::<ServerMessage>(&buf[..size])
        {
            println!("[NETWORK] Connected successfully as player {}", player_id);
            Ok(Self {
                socket,
                server_addr,
                player_id: Some(player_id),
            })
        } else {
            println!("[NETWORK] Failed to connect - invalid response from server");
            Err(anyhow::anyhow!("Failed to connect"))
        }
    }

    pub async fn send_position(&self, position: Position, angle: f32) -> Result<(), anyhow::Error> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        let message = ClientMessage::Move {
            position,
            angle,
            timestamp,
            sequence: 0,
        };
        let data = bincode::serialize(&message)?;

        if let Err(e) = self.socket.send_to(&data, self.server_addr) {
            println!("[NETWORK] Error sending position: {}", e);
            return Err(e.into());
        }

        Ok(())
    }

    pub fn try_receive_messages(&self) -> Vec<ServerMessage> {
        let mut buf = [0u8; 1024];
        let mut messages = Vec::new();

        match self.socket.recv_from(&mut buf) {
            Ok((size, _)) => {
                println!("[UDP] Player received {} bytes", size);
                if let Ok(message) = bincode::deserialize::<ServerMessage>(&buf[..size]) {
                    println!("[UDP] Successfully deserialized message");
                    messages.push(message);
                } else {
                    println!("[UDP] Failed to deserialize message");
                }
            }
            Err(e) => {
                // This is normal when no messages are waiting
                use std::io::ErrorKind;
                if e.kind() != ErrorKind::WouldBlock {
                    println!("[UDP] Unexpected error: {}", e);
                }
            }
        }

        messages
    }
}

pub async fn establish_real_connection(
    server_ip: String,
    username: String,
) -> Result<NetworkClient, Box<dyn std::error::Error + Send + Sync>> {
    println!(
        "[CONNECTION] Establishing connection to {} as '{}'",
        server_ip, username
    );

    let server_addr: SocketAddr = format!("{}:{}", server_ip, DEFAULT_PORT).parse()?;
    let client = NetworkClient::new(server_addr, username).await?;

    println!("[CONNECTION] Connection established successfully");
    Ok(client)
}
