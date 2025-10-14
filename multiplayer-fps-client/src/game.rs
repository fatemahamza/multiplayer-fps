use crate::systems::{MazeManager, Systems};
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
    Lobby,
    Countdown,
    Playing,
    GameOver,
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
    pub my_player_id: Option<u32>,
    pub total_players: usize,
    pub alive_players: usize,
    pub winner_name: Option<String>,
    pub game_over_time: Option<f64>,
    pub lobby_message: String,
    pub countdown_time: u64,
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
            total_players: 0,
            alive_players: 0,
            winner_name: None,
            game_over_time: None,
            lobby_message: "Connecting to lobby...".to_string(),
            countdown_time: 0,
        }
    }

    pub async fn run(&mut self) {
        let mut systems = Systems::new();
        let ui = UI::new();

        println!(
            "[GAME] Map difficulty: {}",
            systems.maze.get_difficulty_name()
        );

        loop {
            // Update
            match self.state {
                GameState::Menu => {
                    ui.handle_menu_input(self).await;
                }
                GameState::Connecting => {
                    self.handle_connecting_state().await;
                }
                GameState::Lobby => {
                    self.handle_lobby_exit().await;

                    systems.update();

                    if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                        let messages = client.try_receive_messages();
                        for message in messages {
                            match message {
                                ServerMessage::Info(msg) => {
                                    if msg.starts_with("LOBBY:") {
                                        self.lobby_message = msg.clone();
                                        println!("[LOBBY] {}", msg);
                                    } else if msg.starts_with("COUNTDOWN:") {
                                        if let Some(seconds_str) = msg.split_whitespace().nth(4) {
                                            if let Ok(seconds) = seconds_str.parse::<u64>() {
                                                self.countdown_time = seconds;
                                            }
                                        }
                                        self.lobby_message = msg;
                                        self.state = GameState::Countdown;
                                        println!("[COUNTDOWN] game starting soon!");
                                    } else {
                                        println!("[LOBBY] Server message: {}", msg);
                                    }
                                }
                                ServerMessage::Connected { player_id, maze } => {
                                    self.my_player_id = Some(player_id);
                                    println!(
                                        "[LOBBY] Assigned player ID: {} with {:?} difficulty",
                                        player_id, maze.difficulty
                                    );

                                    systems.maze = MazeManager::new_with_maze(maze);
                                }
                                ServerMessage::PlayerJoined { player } => {
                                    println!(
                                        "[LOBBY] Player '{}' joined the lobby",
                                        player.username
                                    );
                                }
                                ServerMessage::PlayerLeft { player_id } => {
                                    println!("[LOBBY] Player {} left the lobby", player_id);
                                }
                                ServerMessage::GameStateUpdate(_game_state) => {
                                    println!("[LOBBY] Ignoring game state update while in lobby");
                                }
                                _ => {
                                    println!("[LOBBY] Received other message: {:?}", message);
                                }
                            }
                        }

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
                GameState::Countdown => {
                    self.handle_lobby_exit().await;

                    systems.update();

                    if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                        let messages = client.try_receive_messages();
                        for message in messages {
                            match message {
                                ServerMessage::Info(msg) => {
                                    if msg.starts_with("COUNTDOWN:") {
                                        if let Some(seconds_str) = msg.split_whitespace().nth(4) {
                                            if let Ok(seconds) = seconds_str.parse::<u64>() {
                                                self.countdown_time = seconds;
                                            }
                                        }
                                        self.lobby_message = msg;
                                    } else if msg.starts_with("Match STARTED") {
                                        self.state = GameState::Playing;
                                    }
                                }
                                _ => {}
                            }
                        }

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
                GameState::Playing => {
                    systems.update();

                    if (is_mouse_button_pressed(MouseButton::Left)
                        || is_key_pressed(KeyCode::Space))
                        && systems.player.is_alive
                    {
                        if systems.shooting.can_shoot() {
                            if let Some(shot_result) =
                                systems.shooting.try_shoot(&systems.player, &systems.maze)
                            {
                                println!(
                                    "[CLIENT] Shot fired from ({:.2}, {:.2}) angle {:.2}",
                                    systems.player.x, systems.player.y, systems.player.angle
                                );

                                if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                                    println!(
                                        "[CLIENT] Sending shoot command with angle {:.2}",
                                        systems.player.angle
                                    );
                                    if let Err(e) = client.send_shoot(systems.player.angle).await {
                                        println!("[NETWORK] Failed to send shoot command: {}", e);
                                    }
                                }
                            }
                        } else {
                            println!("[SHOOT] Weapon still reloading...");
                        }
                    }

                    if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                        let messages = client.try_receive_messages();
                        for message in messages {
                            match message {
                                ServerMessage::GameStateUpdate(game_state) => {
                                    let alive_count =
                                        game_state.players.values().filter(|p| p.is_alive).count();
                                    self.total_players = game_state.players.len();
                                    self.alive_players = alive_count;

                                    // LOCAL VICTORY CHECK - Don't rely only on server message
                                    if alive_count == 1 && game_state.players.len() > 1 {
                                        for (_, player) in &game_state.players {
                                            if player.is_alive {
                                                println!(
                                                    "[CLIENT] Victory detected locally! Winner: {}",
                                                    player.username
                                                );
                                                self.winner_name = Some(player.username.clone());
                                                self.game_over_time = Some(get_time());
                                                self.state = GameState::GameOver;
                                                break;
                                            }
                                        }
                                    }

                                    if self.my_player_id.is_none() {
                                        self.my_player_id = client.player_id;
                                    }

                                    if let Some(my_id) = client.player_id {
                                        if let Some(my_player) = game_state.players.get(&my_id) {
                                            systems.player.health = my_player.health;
                                            systems.player.is_alive = my_player.is_alive;
                                        }
                                    }

                                    systems.other_players.clear();
                                    for (player_id, player) in game_state.players {
                                        if Some(player_id) != client.player_id && player.is_alive {
                                            systems.other_players.insert(player_id, player);
                                        }
                                    }
                                }

                                ServerMessage::Connected { player_id, maze: _ } => {
                                    println!("[NETWORK] Connected as player {}", player_id);
                                    self.my_player_id = Some(player_id);
                                }

                                ServerMessage::PlayerLeft { player_id } => {
                                    println!("[NETWORK] Player {} left the game", player_id);
                                    systems.other_players.remove(&player_id);
                                }

                                ServerMessage::ProjectileHit {
                                    target_player_id,
                                    damage,
                                    new_health,
                                    ..
                                } => {
                                    if Some(target_player_id) == self.my_player_id {
                                        println!(
                                            "[COMBAT] You were hit! -{} damage, health: {}",
                                            damage, new_health
                                        );
                                        systems.player.health = new_health;
                                        if new_health <= 0 {
                                            systems.player.is_alive = false;
                                        }
                                    } else {
                                        println!(
                                            "[COMBAT] Player {} was hit for {} damage",
                                            target_player_id, damage
                                        );
                                    }
                                }

                                ServerMessage::PlayerDied { player_id } => {
                                    if Some(player_id) == self.my_player_id {
                                        println!("[COMBAT] You have been eliminated!");
                                        systems.player.is_alive = false;
                                        systems.player.health = 0;
                                    } else {
                                        println!("[COMBAT] Player {} was eliminated", player_id);
                                        systems.other_players.remove(&player_id);

                                        if self.alive_players == 1 && systems.player.is_alive {
                                            println!("[VICTORY] You are the winner!");
                                            self.winner_name = Some(self.username.clone());
                                            self.game_over_time = Some(get_time());
                                            self.state = GameState::GameOver;
                                        }
                                    }
                                }

                                ServerMessage::PlayerJoined { player } => {
                                    println!(
                                        "[NETWORK] Player '{}' joined (ID: {})",
                                        player.username, player.id
                                    );
                                }

                                ServerMessage::Info(msg) => {
                                    if msg.starts_with("VICTORY:") {
                                        if let Some(winner_part) = msg.strip_prefix("VICTORY: ") {
                                            if let Some(winner_name) =
                                                winner_part.strip_suffix(" wins the Match!")
                                            {
                                                self.winner_name = Some(winner_name.to_string());
                                                self.game_over_time = Some(get_time());
                                                self.state = GameState::GameOver;
                                            }
                                        }
                                    } else {
                                        println!("[SERVER] {}", msg);
                                    }
                                }

                                _ => {}
                            }
                        }

                        if systems.player.is_alive {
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
                GameState::GameOver => {
                    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                        self.state = GameState::Menu;
                        self.winner_name = None;
                        self.game_over_time = None;
                        self.my_player_id = None;

                        if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                            let disconnect_msg = ClientMessage::Disconnect;
                            let data = bincode::serialize(&disconnect_msg).unwrap();
                            let _ = client.socket.send_to(&data, client.server_addr);
                        }
                        *self.network_client.lock().unwrap() = None;

                        systems = Systems::new();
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
                GameState::Lobby => {
                    ui.render_lobby(self);
                }
                GameState::Countdown => {
                    ui.render_countdown(self);
                }
                GameState::Playing => {
                    if systems.player.is_alive {
                        systems.render_first_person_view();
                        ui.render_crosshair(&systems.shooting);
                        ui.render_minimap(&systems);
                        ui.render_hud(
                            &systems,
                            &self.username,
                            self.my_player_id,
                            self.alive_players,
                            self.total_players,
                        );
                    } else {
                        let center_x = screen_width() / 2.0;
                        let center_y = screen_height() / 2.0;

                        clear_background(Color::from_rgba(40, 10, 10, 255));

                        draw_text("ELIMINATED", center_x - 90.0, center_y - 60.0, 40.0, RED);
                        draw_text(
                            "You have been eliminated from the match!",
                            center_x - 180.0,
                            center_y - 20.0,
                            18.0,
                            LIGHTGRAY,
                        );
                        draw_text(
                            &format!("Players remaining: {}", self.alive_players),
                            center_x - 90.0,
                            center_y + 10.0,
                            18.0,
                            YELLOW,
                        );
                        draw_text(
                            "Waiting for game to end...",
                            center_x - 90.0,
                            center_y + 40.0,
                            16.0,
                            LIGHTGRAY,
                        );

                        draw_text(
                            "Press ESC to return to menu",
                            center_x - 100.0,
                            center_y + 80.0,
                            14.0,
                            ORANGE,
                        );

                        if is_key_pressed(KeyCode::Escape) {
                            if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                                let disconnect_msg = ClientMessage::Disconnect;
                                let data = bincode::serialize(&disconnect_msg).unwrap();
                                let _ = client.socket.send_to(&data, client.server_addr);
                            }
                            *self.network_client.lock().unwrap() = None;
                            self.state = GameState::Menu;
                            self.my_player_id = None;
                            systems = Systems::new();
                        }
                    }
                }
                GameState::GameOver => {
                    ui.render_game_over(self);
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
                self.state = GameState::Lobby;
                self.connect_start_time = None;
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

    async fn handle_lobby_exit(&mut self) {
        if is_key_pressed(KeyCode::Escape) {
            println!("[LOBBY] Leaving lobby...");

            if let Some(client) = self.network_client.lock().unwrap().as_ref() {
                let disconnect_msg = ClientMessage::Disconnect;
                let data = bincode::serialize(&disconnect_msg).unwrap();
                let _ = client.socket.send_to(&data, client.server_addr);
            }

            *self.network_client.lock().unwrap() = None;

            self.state = GameState::Menu;
            self.my_player_id = None;
            self.lobby_message = "Connecting to lobby...".to_string();
        }
    }
}

pub async fn run_game() {
    let mut game = Game::new();
    game.run().await;
}

pub struct NetworkClient {
    pub socket: Arc<std::net::UdpSocket>,
    pub server_addr: SocketAddr,
    pub player_id: Option<u32>,
}

impl NetworkClient {
    pub async fn new(server_addr: SocketAddr, username: String) -> Result<Self, anyhow::Error> {
        println!(
            "[NETWORK] Creating new network client for server: {}",
            server_addr
        );

        let socket = if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            sock
        } else if let Ok(sock) = std::net::UdpSocket::bind("127.0.0.1:0") {
            println!("[NETWORK] Fallback: bound to 127.0.0.1");
            sock
        } else {
            let sock = std::net::UdpSocket::bind("[::]:0")
                .or_else(|_| std::net::UdpSocket::bind("0.0.0.0:0"))?;
            println!("[NETWORK] Fallback: bound to IPv6/IPv4");
            sock
        };

        socket.set_read_timeout(Some(std::time::Duration::from_millis(500)))?;
        let socket = Arc::new(socket);

        println!("[NETWORK] Local socket bound to: {:?}", socket.local_addr());

        let message = ClientMessage::Connect {
            username: username.clone(),
        };
        let data = bincode::serialize(&message)?;

        println!("[NETWORK] Attempting connection with retries...");

        // Retry connection up to 10 times
        for attempt in 1..=10 {
            println!("[NETWORK] Connection attempt {}/10", attempt);

            // Send connection request
            match socket.send_to(&data, server_addr) {
                Ok(_) => println!("[NETWORK] Sent connection request"),
                Err(e) => {
                    println!(
                        "[NETWORK] Failed to send: {} (error code: {})",
                        e,
                        e.raw_os_error().unwrap_or(0)
                    );
                    if e.raw_os_error() == Some(65) {
                        println!("[NETWORK] Error 65: No route to host - check server IP and network connection");
                        return Err(anyhow::anyhow!(
                            "No route to host - verify server IP address"
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    continue;
                }
            }

            // Wait for response with timeout
            let mut buf = [0u8; 1024];
            match socket.recv_from(&mut buf) {
                Ok((size, _)) => {
                    if let Ok(ServerMessage::Connected { player_id, maze: _ }) =
                        bincode::deserialize::<ServerMessage>(&buf[..size])
                    {
                        println!("[NETWORK] Connected successfully as player {}", player_id);
                        socket.set_nonblocking(true)?;
                        return Ok(Self {
                            socket,
                            server_addr,
                            player_id: Some(player_id),
                        });
                    }
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    println!("[NETWORK] Attempt {} timed out, retrying...", attempt);
                    continue;
                }
                Err(e) => {
                    println!(
                        "[NETWORK] Error on attempt {}: {} (code: {})",
                        attempt,
                        e,
                        e.raw_os_error().unwrap_or(0)
                    );
                }
            }

            std::thread::sleep(std::time::Duration::from_millis(200));
        }

        println!("[NETWORK] Failed to connect after all attempts");
        Err(anyhow::anyhow!(
            "Failed to connect to server after 10 attempts"
        ))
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

    pub async fn send_shoot(&self, direction: f32) -> Result<(), anyhow::Error> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        let message = ClientMessage::Shoot {
            direction,
            timestamp,
            sequence: 0,
        };
        let data = bincode::serialize(&message)?;

        if let Err(e) = self.socket.send_to(&data, self.server_addr) {
            println!("[NETWORK] Error sending shoot command: {}", e);
            return Err(e.into());
        }

        println!("[NETWORK] Shoot command sent to server");
        Ok(())
    }

    pub fn try_receive_messages(&self) -> Vec<ServerMessage> {
        let mut buf = [0u8; 1024];
        let mut messages = Vec::new();

        // Keep reading until no more messages available
        loop {
            match self.socket.recv_from(&mut buf) {
                Ok((size, _)) => {
                    if let Ok(message) = bincode::deserialize::<ServerMessage>(&buf[..size]) {
                        messages.push(message);
                    }
                }
                Err(e) => {
                    use std::io::ErrorKind;
                    if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut {
                        // No more messages available
                        break;
                    } else {
                        println!("[UDP] Unexpected error: {}", e);
                        break;
                    }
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

// Add to game.rs
pub async fn test_connection(server_ip: String) -> Result<bool, Box<dyn std::error::Error>> {
    let server_addr: SocketAddr = format!("{}:{}", server_ip, DEFAULT_PORT).parse()?;
    let socket = std::net::UdpSocket::bind("0.0.0.0:0")?;
    socket.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;

    // Send a simple ping
    let test_message = ClientMessage::Connect {
        username: "TEST_CONNECTION".to_string(),
    };
    let data = bincode::serialize(&test_message)?;

    socket.send_to(&data, server_addr)?;

    let mut buf = [0u8; 1024];
    match socket.recv_from(&mut buf) {
        Ok(_) => {
            println!("[TEST] Server is reachable!");
            Ok(true)
        }
        Err(e) => {
            println!("[TEST] Server not reachable: {}", e);
            Ok(false)
        }
    }
}
