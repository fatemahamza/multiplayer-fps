use crate::game::{ConnectionStatus, Game, GameState};
use crate::systems::{ShootingSystem, Systems};
use macroquad::prelude::*;
use multiplayer_fps_common::DEFAULT_PORT;

pub struct UI;

impl UI {
    pub fn new() -> Self {
        Self
    }

    pub fn render_menu(&self, game: &Game) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        // Title
        draw_text(
            "MULTIPLAYER FPS",
            center_x - 120.0,
            center_y - 120.0,
            32.0,
            GREEN,
        );

        // Subtitle
        draw_text(
            "Last Player Standing Wins!",
            center_x - 100.0,
            center_y - 110.0,
            16.0,
            ORANGE,
        );

        // Username input
        let username_y = center_y - 40.0;
        draw_text("Username:", center_x - 200.0, username_y, 20.0, WHITE);

        let username_color = if game.cursor_pos == 0 { YELLOW } else { WHITE };
        let username_bg_color = if game.cursor_pos == 0 {
            Color::new(0.2, 0.2, 0.0, 1.0)
        } else {
            Color::new(0.1, 0.1, 0.1, 1.0)
        };

        draw_rectangle(
            center_x - 100.0,
            username_y - 25.0,
            200.0,
            30.0,
            username_bg_color,
        );
        draw_rectangle_lines(
            center_x - 100.0,
            username_y - 25.0,
            200.0,
            30.0,
            2.0,
            username_color,
        );
        draw_text(
            &game.username,
            center_x - 95.0,
            username_y,
            20.0,
            username_color,
        );

        // Server IP input
        let server_y = center_y + 20.0;
        draw_text(
            "Server IP (empty for localhost):",
            center_x - 200.0,
            server_y,
            20.0,
            WHITE,
        );

        let server_color = if game.cursor_pos == 1 { YELLOW } else { WHITE };
        let server_bg_color = if game.cursor_pos == 1 {
            Color::new(0.2, 0.2, 0.0, 1.0)
        } else {
            Color::new(0.1, 0.1, 0.1, 1.0)
        };

        draw_rectangle(
            center_x - 100.0,
            server_y - 25.0,
            200.0,
            30.0,
            server_bg_color,
        );
        draw_rectangle_lines(
            center_x - 100.0,
            server_y - 25.0,
            200.0,
            30.0,
            2.0,
            server_color,
        );
        let display_ip = if game.server_ip.is_empty() {
            "127.0.0.1"
        } else {
            &game.server_ip
        };
        draw_text(display_ip, center_x - 95.0, server_y, 20.0, server_color);

        // Game rules
        draw_text(
            "GAME RULES:",
            center_x - 50.0,
            center_y + 80.0,
            16.0,
            YELLOW,
        );
        draw_text(
            "• Random map difficulty each game",
            center_x - 120.0,
            center_y + 100.0,
            14.0,
            LIGHTGRAY,
        );
        draw_text(
            "• One life only - no respawns",
            center_x - 120.0,
            center_y + 120.0,
            14.0,
            LIGHTGRAY,
        );
        draw_text(
            "• Last player standing wins",
            center_x - 120.0,
            center_y + 140.0,
            14.0,
            LIGHTGRAY,
        );

        // Instructions
        draw_text(
            "Press TAB to switch fields",
            center_x - 100.0,
            center_y + 170.0,
            16.0,
            LIGHTGRAY,
        );
        draw_text(
            "Press ENTER to join Match",
            center_x - 90.0,
            center_y + 190.0,
            16.0,
            LIGHTGRAY,
        );
        draw_text(
            "Press ESC to exit",
            center_x - 70.0,
            center_y + 210.0,
            16.0,
            LIGHTGRAY,
        );

        // Validation message
        if !game.username.is_empty() && game.username.len() < 3 {
            draw_text(
                "Username must be at least 3 characters",
                center_x - 150.0,
                center_y + 240.0,
                16.0,
                RED,
            );
        }
    }

    pub fn render_lobby(&self, game: &Game) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        clear_background(BLACK);

        // Title
        draw_text(
            "MULTIPLAYER FPS",
            center_x - 120.0,
            center_y - 100.0,
            32.0,
            RED,
        );

        // Subtitle
        draw_text(
            "Last Player Standing",
            center_x - 90.0,
            center_y - 70.0,
            16.0,
            ORANGE,
        );

        draw_text(
            &game.lobby_message,
            center_x - 120.0,
            center_y - 20.0,
            20.0,
            WHITE,
        );

        draw_text(
            &format!("Player: {}", game.username),
            center_x - 80.0,
            center_y + 10.0,
            16.0,
            GREEN,
        );

        if let Some(player_id) = game.my_player_id {
            draw_text(
                &format!("ID: {}", player_id),
                center_x - 30.0,
                center_y + 30.0,
                14.0,
                LIGHTGRAY,
            );
        }

        if game.lobby_message.contains("Waiting for") {
            let time = get_time() as f32;
            let dots = match ((time * 2.0) as i32) % 4 {
                0 => "",
                1 => ".",
                2 => "..",
                _ => "...",
            };
            draw_text(
                &format!("Waiting for more players{}", dots),
                center_x - 100.0,
                center_y + 60.0,
                16.0,
                ORANGE,
            );
        }

        draw_text(
            "Press ESC to leave",
            center_x - 60.0,
            center_y + 150.0,
            14.0,
            DARKGRAY,
        );
    }

    pub fn render_countdown(&self, game: &Game) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        clear_background(BLACK);

        if game.countdown_time > 0 {
            draw_text(
                &game.countdown_time.to_string(),
                center_x - 30.0,
                center_y - 50.0,
                80.0,
                RED,
            );
        }

        draw_text(
            "MATCH STARTING",
            center_x - 90.0,
            center_y - 120.0,
            28.0,
            YELLOW,
        );

        draw_text(
            &game.lobby_message,
            center_x - 150.0,
            center_y + 20.0,
            18.0,
            WHITE,
        );

        draw_text(
            &format!("Player: {}", game.username),
            center_x - 60.0,
            center_y + 50.0,
            16.0,
            GREEN,
        );

        draw_text(
            "Prepare for combat",
            center_x - 70.0,
            center_y + 80.0,
            16.0,
            ORANGE,
        );
        draw_text(
            "Fight to survive",
            center_x - 60.0,
            center_y + 100.0,
            14.0,
            LIGHTGRAY,
        );

        if game.countdown_time <= 3 {
            let warning_color = if ((get_time() * 4.0) as i32) % 2 == 0 {
                RED
            } else {
                YELLOW
            };
            draw_text(
                "GET READY!",
                center_x - 60.0,
                center_y + 130.0,
                20.0,
                warning_color,
            );
        }
    }
    pub fn render_connecting(&self, game: &Game) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        let status = {
            let guard = game.connection_status.lock().unwrap();
            guard.clone()
        };

        let (status_message, message_color) = match &status {
            ConnectionStatus::Connecting => ("Joining the game...", YELLOW),
            ConnectionStatus::Connected => ("Connected! Entering arena...", GREEN),
            ConnectionStatus::Failed(error) => (error.as_str(), RED),
        };

        draw_text(
            status_message,
            center_x - 140.0,
            center_y - 40.0,
            20.0,
            message_color,
        );
        draw_text(
            &format!("player: {}", game.username),
            center_x - 100.0,
            center_y,
            16.0,
            WHITE,
        );

        let display_ip = if game.server_ip.is_empty() {
            "127.0.0.1"
        } else {
            &game.server_ip
        };
        draw_text(
            &format!("Arena: {}:{}", display_ip, DEFAULT_PORT),
            center_x - 100.0,
            center_y + 20.0,
            16.0,
            WHITE,
        );

        if matches!(status, ConnectionStatus::Connecting) {
            let time = get_time() as f32;
            let dots = match ((time * 2.0) as i32) % 4 {
                0 => "",
                1 => ".",
                2 => "..",
                _ => "...",
            };
            draw_text(
                &format!("Please wait{}", dots),
                center_x - 60.0,
                center_y + 50.0,
                16.0,
                LIGHTGRAY,
            );
        }

        draw_text(
            "Press ESC to go back",
            center_x - 90.0,
            center_y + 80.0,
            14.0,
            LIGHTGRAY,
        );
    }

    pub fn render_hud(
        &self,
        systems: &Systems,
        username: &str,
        my_player_id: Option<u32>,
        alive_players: usize,
        total_players: usize,
    ) {
        let info_x = 10.0;
        let info_y = 10.0;
        let info_width = 320.0;
        let info_height = 200.0;

        draw_rectangle(
            info_x,
            info_y,
            info_width,
            info_height,
            Color::from_rgba(0, 0, 0, 200),
        );
        draw_rectangle_lines(info_x, info_y, info_width, info_height, 2.0, RED);

        draw_text(
            &format!("Alive: {}/{}", alive_players, total_players),
            info_x + 5.0,
            info_y + 40.0,
            16.0,
            if alive_players <= 3 { RED } else { YELLOW },
        );

        draw_text(
            &format!("player: {}", username),
            info_x + 5.0,
            info_y + 60.0,
            14.0,
            YELLOW,
        );

        if let Some(player_id) = my_player_id {
            draw_text(
                &format!("ID: {}", player_id),
                info_x + 200.0,
                info_y + 60.0,
                14.0,
                YELLOW,
            );
        }

        let difficulty_name = systems.maze.get_difficulty_name();
        let difficulty_color = systems.maze.get_difficulty_color();
        draw_text(
            &format!("Map: {}", difficulty_name),
            info_x + 5.0,
            info_y + 80.0,
            14.0,
            difficulty_color,
        );

        let health_color = if systems.player.health > 75 {
            GREEN
        } else if systems.player.health > 25 {
            ORANGE
        } else {
            RED
        };

        let status_text = if systems.player.is_alive {
            format!("Health: {}/100", systems.player.health)
        } else {
            "ELIMINATED".to_string()
        };

        draw_text(
            &status_text,
            info_x + 5.0,
            info_y + 100.0,
            14.0,
            if systems.player.is_alive {
                health_color
            } else {
                RED
            },
        );

        if systems.player.is_alive {
            let health_bar_width = 200.0;
            let health_bar_height = 15.0;
            let health_bar_x = info_x + 5.0;
            let health_bar_y = info_y + 110.0;

            let health_percentage = systems.player.health as f32 / 100.0;

            draw_rectangle(
                health_bar_x,
                health_bar_y,
                health_bar_width,
                health_bar_height,
                DARKGRAY,
            );
            draw_rectangle(
                health_bar_x,
                health_bar_y,
                health_bar_width * health_percentage,
                health_bar_height,
                health_color,
            );
            draw_rectangle_lines(
                health_bar_x,
                health_bar_y,
                health_bar_width,
                health_bar_height,
                2.0,
                WHITE,
            );
        }

        if systems.player.is_alive {
            let can_shoot = systems.shooting.can_shoot();
            let status_text = if can_shoot {
                "READY TO FIRE"
            } else {
                "RELOADING..."
            };
            let status_color = if can_shoot { GREEN } else { ORANGE };

            draw_text(
                &format!("Weapon: {}", status_text),
                info_x + 5.0,
                info_y + 140.0,
                14.0,
                status_color,
            );

            if !can_shoot {
                let current_time = get_time() as f32;
                let time_since_shot = current_time - systems.shooting.last_shot_time;
                let progress = (time_since_shot / systems.shooting.shot_cooldown).min(1.0);

                let bar_width = 150.0;
                let bar_height = 8.0;
                let bar_x = info_x + 5.0;
                let bar_y = info_y + 160.0;

                draw_rectangle(bar_x, bar_y, bar_width, bar_height, DARKGRAY);
                draw_rectangle(bar_x, bar_y, bar_width * progress, bar_height, ORANGE);
                draw_rectangle_lines(bar_x, bar_y, bar_width, bar_height, 1.0, WHITE);
            }
        }

        draw_text(
            &format!("FPS: {}", get_fps()),
            info_x + 5.0,
            info_y + 180.0,
            14.0,
            WHITE,
        );

        let controls_x = 10.0;
        let controls_y = screen_height() - 90.0;
        let controls_width = 320.0;
        let controls_height = 80.0;

        draw_rectangle(
            controls_x,
            controls_y,
            controls_width,
            controls_height,
            Color::from_rgba(0, 0, 0, 200),
        );
        draw_rectangle_lines(
            controls_x,
            controls_y,
            controls_width,
            controls_height,
            1.0,
            RED,
        );

        let controls = [
            "WASD - Move",
            "Arrows - Turn",
            "CLICK/SPACE - Shoot",
            "ESC - Menu",
        ];
        for (i, control) in controls.iter().enumerate() {
            let control_color = if systems.player.is_alive || i >= 3 {
                LIGHTGRAY
            } else {
                DARKGRAY
            };

            draw_text(
                control,
                controls_x + 5.0,
                controls_y + 15.0 + (i as f32 * 16.0),
                13.0,
                control_color,
            );
        }
    }

    pub fn render_minimap(&self, systems: &Systems) {
        let minimap_size = 160.0;
        let minimap_x = screen_width() - minimap_size - 10.0;
        let minimap_y = 10.0;

        draw_rectangle(
            minimap_x,
            minimap_y,
            minimap_size,
            minimap_size,
            Color::from_rgba(0, 0, 0, 220),
        );
        draw_rectangle_lines(minimap_x, minimap_y, minimap_size, minimap_size, 2.0, RED);

        let cell_size = minimap_size / 25.0;

        let wall_color = match systems.maze.difficulty {
            multiplayer_fps_common::MazeDifficulty::Easy => DARKGREEN,
            multiplayer_fps_common::MazeDifficulty::Medium => Color::from_rgba(139, 69, 19, 255), // Brown
            multiplayer_fps_common::MazeDifficulty::Hard => Color::from_rgba(75, 0, 130, 255), // Indigo
        };

        for y in 0..25 {
            for x in 0..25 {
                if systems.maze.is_wall(x, y) {
                    draw_rectangle(
                        minimap_x + x as f32 * cell_size,
                        minimap_y + y as f32 * cell_size,
                        cell_size,
                        cell_size,
                        wall_color,
                    );
                }
            }
        }

        // Draw local player
        if systems.player.is_alive {
            let player_minimap_x = minimap_x + systems.player.x * cell_size;
            let player_minimap_y = minimap_y + systems.player.y * cell_size;

            draw_circle(player_minimap_x, player_minimap_y, 4.0, YELLOW);

            let direction_length = 12.0;
            let end_x = player_minimap_x + systems.player.angle.cos() * direction_length;
            let end_y = player_minimap_y + systems.player.angle.sin() * direction_length;

            draw_line(
                player_minimap_x,
                player_minimap_y,
                end_x,
                end_y,
                3.0,
                YELLOW,
            );
        } else {
            let player_minimap_x = minimap_x + systems.player.x * cell_size;
            let player_minimap_y = minimap_y + systems.player.y * cell_size;

            draw_circle(player_minimap_x, player_minimap_y, 6.0, DARKGRAY);
            draw_text(
                "X",
                player_minimap_x - 3.0,
                player_minimap_y + 3.0,
                12.0,
                RED,
            );
        }

        // Draw other players (only alive ones)
        for (_, other_player) in &systems.other_players {
            if other_player.is_alive {
                let other_x = minimap_x + other_player.position.x * cell_size;
                let other_y = minimap_y + other_player.position.y * cell_size;

                draw_circle(other_x, other_y, 4.0, RED);
                let direction_length = 12.0;
                let other_end_x = other_x + other_player.angle.cos() * direction_length;
                let other_end_y = other_y + other_player.angle.sin() * direction_length;
                draw_line(other_x, other_y, other_end_x, other_end_y, 2.0, RED);
            }
        }
    }

    pub fn render_crosshair(&self, shooting: &ShootingSystem) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;
        let size = 10.0;
        let thickness = 2.0;

        let crosshair_color = if shooting.can_shoot() { WHITE } else { ORANGE };

        draw_line(
            center_x - size,
            center_y,
            center_x + size,
            center_y,
            thickness,
            crosshair_color,
        );
        draw_line(
            center_x,
            center_y - size,
            center_x,
            center_y + size,
            thickness,
            crosshair_color,
        );
        draw_circle(center_x, center_y, 2.0, RED);
    }

    pub fn render_game_over(&self, game: &Game) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        // Background overlay
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::from_rgba(0, 0, 0, 180),
        );

        if let Some(ref winner_name) = game.winner_name {
            if winner_name == &game.username {
                // Victory screen
                draw_text("VICTORY!", center_x - 140.0, center_y - 60.0, 48.0, GOLD);
                draw_text(
                    "You won the match",
                    center_x - 140.0,
                    center_y - 20.0,
                    20.0,
                    YELLOW,
                );
            } else {
                // Defeat screen
                draw_text("GAME OVER", center_x - 100.0, center_y - 60.0, 48.0, RED);
                draw_text(
                    &format!("{} wins the Match!", winner_name),
                    center_x - 120.0,
                    center_y - 20.0,
                    20.0,
                    LIGHTGRAY,
                );
            }
        }

        draw_text(
            &format!(
                "Final standings: {}/{} players",
                game.alive_players, game.total_players
            ),
            center_x - 120.0,
            center_y + 20.0,
            18.0,
            WHITE,
        );

        draw_text(
            "Press ENTER or SPACE to return to menu",
            center_x - 140.0,
            center_y + 60.0,
            16.0,
            YELLOW,
        );

        // Show game time if available
        if let Some(game_over_time) = game.game_over_time {
            let elapsed = get_time() - game_over_time;
            if elapsed > 3.0 {
                draw_text(
                    "Thanks for playing!",
                    center_x - 70.0,
                    center_y + 90.0,
                    14.0,
                    LIGHTGRAY,
                );
            }
        }
    }

    pub async fn handle_menu_input(&self, game: &mut Game) {
        if let Some(input_char) = get_char_pressed() {
            if input_char.is_alphanumeric() || input_char == '_' || input_char == '.' {
                if game.cursor_pos == 0 && game.username.len() < 20 {
                    game.username.push(input_char);
                } else if game.cursor_pos == 1 && game.server_ip.len() < 50 {
                    game.server_ip.push(input_char);
                }
            }
        }

        if is_key_pressed(KeyCode::Backspace) {
            if game.cursor_pos == 0 && !game.username.is_empty() {
                game.username.pop();
            } else if game.cursor_pos == 1 && !game.server_ip.is_empty() {
                game.server_ip.pop();
            }
        }

        if is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::Down) {
            game.cursor_pos = (game.cursor_pos + 1) % 2;
        }

        if is_key_pressed(KeyCode::Up) {
            game.cursor_pos = if game.cursor_pos == 0 { 1 } else { 0 };
        }

        if is_key_pressed(KeyCode::Enter) {
            if !game.username.is_empty() && game.username.len() >= 3 {
                game.state = GameState::Connecting;
                game.connect_start_time = Some(get_time());

                let server_ip = if game.server_ip.is_empty() {
                    "127.0.0.1".to_string()
                } else {
                    game.server_ip.clone()
                };

                let username = game.username.clone();
                let status_clone = game.connection_status.clone();
                let client_storage = game.network_client.clone();

                std::thread::spawn(move || {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(async {
                        match crate::game::establish_real_connection(server_ip, username).await {
                            Ok(client) => {
                                *client_storage.lock().unwrap() = Some(client);
                                *status_clone.lock().unwrap() = ConnectionStatus::Connected;
                            }
                            Err(e) => {
                                *status_clone.lock().unwrap() =
                                    ConnectionStatus::Failed(e.to_string());
                            }
                        }
                    });
                });
            }
        }

        if is_key_pressed(KeyCode::Escape) {
            std::process::exit(0);
        }
    }
}
