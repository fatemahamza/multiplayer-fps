use std::net::SocketAddr;

use crate::game::{ConnectionStatus, Game, GameState};
use crate::systems::{ShootingSystem, Systems};
use macroquad::prelude::*;
use multiplayer_fps_common::DEFAULT_PORT;

pub struct UI;

// Modern color palette
const PRIMARY: Color = Color::new(0.4, 0.7, 1.0, 1.0); // Bright blue
const SECONDARY: Color = Color::new(0.9, 0.3, 0.6, 1.0); // Hot pink
const ACCENT: Color = Color::new(0.3, 0.95, 0.7, 1.0); // Mint green
const SUCCESS: Color = Color::new(0.2, 0.9, 0.5, 1.0); // Green
const WARNING: Color = Color::new(1.0, 0.7, 0.2, 1.0); // Orange
const DANGER: Color = Color::new(1.0, 0.3, 0.4, 1.0); // Red
const BG_DARK: Color = Color::new(0.08, 0.08, 0.12, 1.0); // Dark blue-gray
const BG_CARD: Color = Color::new(0.12, 0.12, 0.18, 0.95); // Card background
const TEXT_PRIMARY: Color = Color::new(0.95, 0.95, 1.0, 1.0); // Almost white
const TEXT_SECONDARY: Color = Color::new(0.7, 0.7, 0.8, 1.0); // Light gray

impl UI {
    pub fn new() -> Self {
        Self
    }

    fn draw_gradient_bg(&self) {
        let w = screen_width();
        let h = screen_height();

        // Animated gradient background
        let time = (get_time() * 0.3) as f32;
        let color1 = Color::new(
            0.05 + time.sin() * 0.02,
            0.08,
            0.15 + time.cos() * 0.03,
            1.0,
        );
        let color2 = Color::new(
            0.08,
            0.05 + time.cos() * 0.02,
            0.12 + time.sin() * 0.03,
            1.0,
        );

        draw_rectangle(0.0, 0.0, w, h, color1);
        draw_rectangle(0.0, h * 0.5, w, h * 0.5, color2);
    }

    fn draw_card(&self, x: f32, y: f32, w: f32, h: f32, glow_color: Option<Color>) {
        // Glow effect
        if let Some(glow) = glow_color {
            let mut glow_transparent = glow;
            glow_transparent.a = 0.2;
            draw_rectangle(x - 3.0, y - 3.0, w + 6.0, h + 6.0, glow_transparent);
        }

        // Main card
        draw_rectangle(x, y, w, h, BG_CARD);

        // Subtle border
        draw_rectangle_lines(x, y, w, h, 2.0, Color::new(1.0, 1.0, 1.0, 0.1));
    }

    fn draw_button(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        is_hovered: bool,
        color: Color,
    ) {
        let bg_color = if is_hovered {
            Color::new(color.r * 1.2, color.g * 1.2, color.b * 1.2, 1.0)
        } else {
            color
        };

        // Button glow
        if is_hovered {
            let mut glow = bg_color;
            glow.a = 0.3;
            draw_rectangle(x - 4.0, y - 4.0, w + 8.0, h + 8.0, glow);
        }

        // Button background
        draw_rectangle(x, y, w, h, bg_color);

        // Button border
        draw_rectangle_lines(x, y, w, h, 2.0, Color::new(1.0, 1.0, 1.0, 0.3));

        // Text
        let text_width = measure_text(text, None, 20, 1.0).width;
        draw_text(
            text,
            x + (w - text_width) / 2.0,
            y + h / 2.0 + 7.0,
            20.0,
            TEXT_PRIMARY,
        );
    }

    fn draw_input_field(
        &self,
        text: &str,
        placeholder: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        is_focused: bool,
    ) {
        let border_color = if is_focused {
            PRIMARY
        } else {
            Color::new(1.0, 1.0, 1.0, 0.2)
        };
        let bg_color = if is_focused {
            Color::new(0.15, 0.15, 0.22, 1.0)
        } else {
            Color::new(0.1, 0.1, 0.15, 1.0)
        };

        // Focus glow
        if is_focused {
            let mut glow = PRIMARY;
            glow.a = 0.3;
            draw_rectangle(x - 2.0, y - 2.0, w + 4.0, h + 4.0, glow);
        }

        draw_rectangle(x, y, w, h, bg_color);
        draw_rectangle_lines(x, y, w, h, 2.0, border_color);

        let display_text = if text.is_empty() { placeholder } else { text };
        let text_color = if text.is_empty() {
            TEXT_SECONDARY
        } else {
            TEXT_PRIMARY
        };

        draw_text(display_text, x + 12.0, y + h / 2.0 + 7.0, 18.0, text_color);

        // Blinking cursor
        if is_focused && ((get_time() * 2.0) as i32) % 2 == 0 {
            let cursor_x = x + 12.0 + measure_text(text, None, 18, 1.0).width;
            draw_line(cursor_x, y + 8.0, cursor_x, y + h - 8.0, 2.0, PRIMARY);
        }
    }

    pub fn render_menu(&self, game: &Game) {
        self.draw_gradient_bg();

        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        // Title with glow effect
        let title = "MAZE BATTLE";
        let title_size = 64.0;
        let title_width = measure_text(title, None, title_size as u16, 1.0).width;

        // Title glow
        let glow_time = get_time() as f32;
        let glow_color = Color::new(
            0.4 + (glow_time * 2.0).sin() * 0.2,
            0.7 + (glow_time * 2.5).cos() * 0.2,
            1.0,
            0.5,
        );
        draw_text(
            title,
            center_x - title_width / 2.0 - 2.0,
            center_y - 180.0,
            title_size,
            glow_color,
        );

        // Main title
        draw_text(
            title,
            center_x - title_width / 2.0,
            center_y - 182.0,
            title_size,
            PRIMARY,
        );

        // Subtitle
        let subtitle = "Last Player Standing";
        let subtitle_width = measure_text(subtitle, None, 20, 1.0).width;
        draw_text(
            subtitle,
            center_x - subtitle_width / 2.0,
            center_y - 130.0,
            20.0,
            SECONDARY,
        );

        // Main card
        let card_w = 500.0;
        let card_h = 400.0;
        let card_x = center_x - card_w / 2.0;
        let card_y = center_y - 80.0;

        self.draw_card(card_x, card_y, card_w, card_h, Some(PRIMARY));

        // Username field
        draw_text(
            "Player Name",
            card_x + 20.0,
            card_y + 40.0,
            16.0,
            TEXT_SECONDARY,
        );
        self.draw_input_field(
            &game.username,
            "Enter your name...",
            card_x + 20.0,
            card_y + 50.0,
            card_w - 40.0,
            45.0,
            game.cursor_pos == 0,
        );

        // Server IP field
        draw_text(
            "Server Address",
            card_x + 20.0,
            card_y + 120.0,
            16.0,
            TEXT_SECONDARY,
        );
        let display_ip = if game.server_ip.is_empty() {
            ""
        } else {
            &game.server_ip
        };
        self.draw_input_field(
            display_ip,
            "localhost (default)",
            card_x + 20.0,
            card_y + 130.0,
            card_w - 40.0,
            45.0,
            game.cursor_pos == 1,
        );

        // Game rules section
        let rules_y = card_y + 200.0;
        draw_text("GAME RULES", card_x + 20.0, rules_y, 18.0, ACCENT);

        let rules = [
            "Random difficulty each match",
            "One life - no respawns",
            "Last survivor wins",
        ];

        for (i, rule) in rules.iter().enumerate() {
            draw_text(
                rule,
                card_x + 30.0,
                rules_y + 25.0 + (i as f32 * 22.0),
                15.0,
                TEXT_SECONDARY,
            );
        }

        // Validation message
        if !game.username.is_empty() && game.username.len() < 3 {
            let error_msg = "Username must be at least 3 characters";
            let error_width = measure_text(error_msg, None, 14, 1.0).width;
            draw_text(
                error_msg,
                center_x - error_width / 2.0,
                card_y + card_h + 20.0,
                14.0,
                DANGER,
            );
        }

        // Controls hint
        let hint_y = screen_height() - 60.0;
        draw_text(
            "TAB - Switch fields",
            center_x - 200.0,
            hint_y,
            14.0,
            TEXT_SECONDARY,
        );
        draw_text("ENTER - Join", center_x - 50.0, hint_y, 14.0, SUCCESS);
        draw_text("ESC - Exit", center_x + 80.0, hint_y, 14.0, DANGER);
    }

    pub fn render_lobby(&self, game: &Game) {
        self.draw_gradient_bg();
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        // Title
        let title = "MAZE BATTLE";
        let title_width = measure_text(title, None, 56, 1.0).width;
        draw_text(
            title,
            center_x - title_width / 2.0,
            center_y - 160.0,
            56.0,
            PRIMARY,
        );

        // Status card
        let card_w = 450.0;
        let card_h = 300.0;
        let card_x = center_x - card_w / 2.0;
        let card_y = center_y - 100.0;
        self.draw_card(card_x, card_y, card_w, card_h, Some(ACCENT));

        // Status message without icon
        let status_text = game.lobby_message.clone();
        let status_width = measure_text(&status_text, None, 24, 1.0).width;
        draw_text(
            &status_text,
            card_x + (card_w - status_width) / 2.0,
            card_y + 60.0,
            24.0,
            TEXT_PRIMARY,
        );

        // Player info
        draw_text(
            &format!("Player: {}", game.username),
            card_x + 40.0,
            card_y + 120.0,
            20.0,
            ACCENT,
        );
        if let Some(player_id) = game.my_player_id {
            draw_text(
                &format!("ID: #{}", player_id),
                card_x + 40.0,
                card_y + 145.0,
                16.0,
                TEXT_SECONDARY,
            );
        }

        // Animated waiting indicator
        if game.lobby_message.contains("Waiting for") {
            let time = get_time() as f32;
            let dots = match ((time * 2.0) as i32) % 4 {
                0 => ".",
                1 => "..",
                2 => "...",
                _ => "....",
            };
            let wait_text = format!("Searching for players {}", dots);
            let wait_width = measure_text(&wait_text, None, 18, 1.0).width;
            draw_text(
                &wait_text,
                card_x + (card_w - wait_width) / 2.0,
                card_y + 200.0,
                18.0,
                WARNING,
            );
        }

        // Leave button hint
        draw_text(
            "Press ESC to leave",
            center_x - 70.0,
            screen_height() - 40.0,
            14.0,
            TEXT_SECONDARY,
        );
    }
    pub fn render_countdown(&self, game: &Game) {
        self.draw_gradient_bg();

        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        // Large countdown number with pulsing effect
        if game.countdown_time > 0 {
            let pulse = 1.0 + ((get_time() * 8.0).sin() * 0.15);
            let count_size = 120.0 * pulse;
            let count_text = game.countdown_time.to_string();
            let count_width = measure_text(&count_text, None, count_size as u16, 1.0).width;

            // Glow
            let glow_color = if game.countdown_time <= 3 {
                DANGER
            } else {
                WARNING
            };
            let mut glow = glow_color;
            glow.a = 0.6;
            draw_text(
                &count_text,
                center_x - count_width / 2.0 - 4.0,
                center_y - 4.0,
                (count_size) as f32,
                glow,
            );

            // Main number
            draw_text(
                &count_text,
                center_x - count_width / 2.0,
                center_y,
                (count_size) as f32,
                glow_color,
            );
        }

        // Status text
        draw_text(
            "MATCH STARTING",
            center_x - 140.0,
            center_y - 140.0,
            32.0,
            PRIMARY,
        );

        // Player count
        let status_width = measure_text(&game.lobby_message, None, 20, 1.0).width;
        draw_text(
            &game.lobby_message,
            center_x - status_width / 2.0,
            center_y + 80.0,
            20.0,
            TEXT_PRIMARY,
        );

        // Ready messages
        let messages = [
            ("Prepare for combat", SUCCESS),
            ("Fight to survive", DANGER),
        ];

        for (i, (msg, color)) in messages.iter().enumerate() {
            let full_msg = format!("{}", msg);
            let msg_width = measure_text(&full_msg, None, 18, 1.0).width;
            draw_text(
                &full_msg,
                center_x - msg_width / 2.0,
                center_y + 120.0 + (i as f32 * 30.0),
                18.0,
                *color,
            );
        }

        // Flashing get ready
        if game.countdown_time <= 3 && ((get_time() * 4.0) as i32) % 2 == 0 {
            let ready_text = "GET READY!";
            let ready_width = measure_text(ready_text, None, 28, 1.0).width;
            draw_text(
                ready_text,
                center_x - ready_width / 2.0,
                center_y + 180.0,
                28.0,
                ACCENT,
            );
        }
    }

    pub fn render_connecting(&self, game: &Game) {
        self.draw_gradient_bg();

        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        let status = {
            let guard = game.connection_status.lock().unwrap();
            guard.clone()
        };

        if let Some(start_time) = game.connect_start_time {
            let elapsed = get_time() - start_time;
            draw_text(
                &format!("Connecting... {:.1}s", elapsed),
                center_x - 80.0,
                center_y - 40.0,
                20.0,
                TEXT_PRIMARY,
            );
        }

        // Connection card
        let card_w = 450.0;
        let card_h = 250.0;
        let card_x = center_x - card_w / 2.0;
        let card_y = center_y - card_h / 2.0;

        let (status_message, message_color) = match &status {
            ConnectionStatus::Connecting => ("Joining the arena...", PRIMARY),
            ConnectionStatus::Connected => ("Connected successfully!", SUCCESS),
            ConnectionStatus::Failed(error) => (error.as_str(), DANGER),
        };

        self.draw_card(card_x, card_y, card_w, card_h, Some(message_color));

        // Status with icon
        let status_text = format!("{}", status_message);
        let status_width = measure_text(&status_text, None, 22, 1.0).width;
        draw_text(
            &status_text,
            card_x + (card_w - status_width) / 2.0,
            card_y + 60.0,
            22.0,
            message_color,
        );

        // Player info
        draw_text(
            &format!("Player: {}", game.username),
            card_x + 40.0,
            card_y + 110.0,
            18.0,
            TEXT_PRIMARY,
        );

        let display_ip = if game.server_ip.is_empty() {
            "127.0.0.1"
        } else {
            &game.server_ip
        };
        draw_text(
            &format!("Server: {}:{}", display_ip, DEFAULT_PORT),
            card_x + 40.0,
            card_y + 135.0,
            16.0,
            TEXT_SECONDARY,
        );

        // Animated loading
        if matches!(status, ConnectionStatus::Connecting) {
            let time = get_time() as f32;
            let spinner = match ((time * 4.0) as i32) % 4 {
                0 => "◐",
                1 => "◓",
                2 => "◑",
                _ => "◒",
            };

            let loading_text = format!("{} Please wait...", spinner);
            let loading_width = measure_text(&loading_text, None, 16, 1.0).width;
            draw_text(
                &loading_text,
                card_x + (card_w - loading_width) / 2.0,
                card_y + 180.0,
                16.0,
                PRIMARY,
            );
        }

        // Back hint
        draw_text(
            "Press ESC to go back",
            center_x - 80.0,
            screen_height() - 40.0,
            14.0,
            TEXT_SECONDARY,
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
        // Top-left info card
        let info_x = 15.0;
        let info_y = 15.0;
        let info_width = 320.0;
        let info_height = 210.0;

        self.draw_card(info_x, info_y, info_width, info_height, Some(PRIMARY));

        // Alive players with icon
        let alive_color = if alive_players <= 3 { DANGER } else { ACCENT };
        draw_text(
            "SURVIVORS",
            info_x + 12.0,
            info_y + 28.0,
            14.0,
            TEXT_SECONDARY,
        );
        draw_text(
            &format!("{}/{}", alive_players, total_players),
            info_x + 12.0,
            info_y + 52.0,
            26.0,
            alive_color,
        );

        // Player info
        draw_text(
            &format!("{}", username),
            info_x + 12.0,
            info_y + 85.0,
            16.0,
            TEXT_PRIMARY,
        );
        if let Some(player_id) = my_player_id {
            draw_text(
                &format!("ID: #{}", player_id),
                info_x + 220.0,
                info_y + 85.0,
                14.0,
                TEXT_SECONDARY,
            );
        }

        // Map difficulty
        let difficulty_name = systems.maze.get_difficulty_name();
        let difficulty_color = systems.maze.get_difficulty_color();
        draw_text(
            &format!("{}", difficulty_name),
            info_x + 12.0,
            info_y + 110.0,
            15.0,
            difficulty_color,
        );

        // Health status
        if systems.player.is_alive {
            let health_color = if systems.player.health > 75 {
                SUCCESS
            } else if systems.player.health > 25 {
                WARNING
            } else {
                DANGER
            };

            draw_text(
                "HEALTH",
                info_x + 12.0,
                info_y + 138.0,
                14.0,
                TEXT_SECONDARY,
            );
            draw_text(
                &format!("{}/100", systems.player.health),
                info_x + 100.0,
                info_y + 138.0,
                18.0,
                health_color,
            );

            // Modern health bar
            let health_bar_width = 290.0;
            let health_bar_height = 12.0;
            let health_bar_x = info_x + 12.0;
            let health_bar_y = info_y + 150.0;
            let health_percentage = systems.player.health as f32 / 100.0;

            // Background
            draw_rectangle(
                health_bar_x,
                health_bar_y,
                health_bar_width,
                health_bar_height,
                Color::new(0.1, 0.1, 0.1, 1.0),
            );

            // Health fill with gradient effect
            draw_rectangle(
                health_bar_x,
                health_bar_y,
                health_bar_width * health_percentage,
                health_bar_height,
                health_color,
            );

            // Shine effect
            draw_rectangle(
                health_bar_x,
                health_bar_y,
                health_bar_width * health_percentage,
                health_bar_height * 0.4,
                Color::new(1.0, 1.0, 1.0, 0.2),
            );

            // Border
            draw_rectangle_lines(
                health_bar_x,
                health_bar_y,
                health_bar_width,
                health_bar_height,
                2.0,
                Color::new(1.0, 1.0, 1.0, 0.3),
            );
        } else {
            draw_text("ELIMINATED", info_x + 12.0, info_y + 145.0, 18.0, DANGER);
        }

        // Weapon status
        if systems.player.is_alive {
            let can_shoot = systems.shooting.can_shoot();
            let status_text = if can_shoot { "READY" } else { "RELOADING" };
            let status_color = if can_shoot { SUCCESS } else { WARNING };

            draw_text(
                &format!("{}", status_text),
                info_x + 12.0,
                info_y + 185.0,
                16.0,
                status_color,
            );

            // Reload bar
            if !can_shoot {
                let current_time = get_time() as f32;
                let time_since_shot = current_time - systems.shooting.last_shot_time;
                let progress = (time_since_shot / systems.shooting.shot_cooldown).min(1.0);

                let bar_width = 180.0;
                let bar_height = 8.0;
                let bar_x = info_x + 130.0;
                let bar_y = info_y + 175.0;

                draw_rectangle(
                    bar_x,
                    bar_y,
                    bar_width,
                    bar_height,
                    Color::new(0.1, 0.1, 0.1, 1.0),
                );
                draw_rectangle(bar_x, bar_y, bar_width * progress, bar_height, WARNING);
                draw_rectangle_lines(
                    bar_x,
                    bar_y,
                    bar_width,
                    bar_height,
                    1.0,
                    Color::new(1.0, 1.0, 1.0, 0.3),
                );
            }
        }

        // Controls card (bottom-left)
        let controls_x = 15.0;
        let controls_y = screen_height() - 105.0;
        let controls_width = 240.0;
        let controls_height = 90.0;

        self.draw_card(
            controls_x,
            controls_y,
            controls_width,
            controls_height,
            None,
        );

        let controls = [
            ("WASD", "Move", systems.player.is_alive),
            ("Arrows", "Turn", systems.player.is_alive),
            ("Click/Space", "Shoot", systems.player.is_alive),
            ("ESC", "Menu", true),
        ];

        for (i, (key, action, enabled)) in controls.iter().enumerate() {
            let color = if *enabled {
                TEXT_PRIMARY
            } else {
                Color::new(0.3, 0.3, 0.3, 1.0)
            };
            draw_text(
                key,
                controls_x + 12.0,
                controls_y + 22.0 + (i as f32 * 18.0),
                13.0,
                color,
            );
            draw_text(
                action,
                controls_x + 100.0,
                controls_y + 22.0 + (i as f32 * 18.0),
                13.0,
                TEXT_SECONDARY,
            );
        }

        // FPS counter (top-right corner)
        // FPS counter (top-left, next to info card)
        // FPS counter inside the info card at the bottom
        let fps_text = format!("FPS: {}", get_fps());
        draw_text(
            &fps_text,
            info_x + 12.0,
            info_y + info_height - 15.0,
            16.0,
            ACCENT,
        );
    }

    pub fn render_minimap(&self, systems: &Systems) {
        let minimap_size = 180.0;
        let minimap_x = screen_width() - minimap_size - 15.0;
        let minimap_y = 15.0;

        self.draw_card(
            minimap_x,
            minimap_y,
            minimap_size,
            minimap_size,
            Some(SECONDARY),
        );

        let cell_size = minimap_size / 25.0;

        let wall_color = match systems.maze.difficulty {
            multiplayer_fps_common::MazeDifficulty::Easy => Color::new(0.2, 0.6, 0.3, 1.0),
            multiplayer_fps_common::MazeDifficulty::Medium => Color::new(0.6, 0.4, 0.2, 1.0),
            multiplayer_fps_common::MazeDifficulty::Hard => Color::new(0.4, 0.2, 0.6, 1.0),
        };

        // Draw maze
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
        let player_minimap_x = minimap_x + systems.player.x * cell_size;
        let player_minimap_y = minimap_y + systems.player.y * cell_size;

        if systems.player.is_alive {
            // Player dot with glow
            let glow_color = Color::new(0.4, 0.95, 0.7, 0.5);
            draw_circle(player_minimap_x, player_minimap_y, 6.0, glow_color);
            draw_circle(player_minimap_x, player_minimap_y, 4.0, ACCENT);

            // Direction indicator
            let direction_length = 14.0;
            let end_x = player_minimap_x + systems.player.angle.cos() * direction_length;
            let end_y = player_minimap_y + systems.player.angle.sin() * direction_length;
            draw_line(
                player_minimap_x,
                player_minimap_y,
                end_x,
                end_y,
                3.0,
                ACCENT,
            );
        } else {
            draw_circle(player_minimap_x, player_minimap_y, 6.0, DARKGRAY);
            draw_text(
                "✗",
                player_minimap_x - 4.0,
                player_minimap_y + 4.0,
                14.0,
                DANGER,
            );
        }

        // Draw other players
        for (_, other_player) in &systems.other_players {
            if other_player.is_alive {
                let other_x = minimap_x + other_player.position.x * cell_size;
                let other_y = minimap_y + other_player.position.y * cell_size;

                // Enemy dot with glow
                let glow_color = Color::new(1.0, 0.3, 0.4, 0.5);
                draw_circle(other_x, other_y, 6.0, glow_color);
                draw_circle(other_x, other_y, 4.0, DANGER);

                // Direction
                let direction_length = 12.0;
                let other_end_x = other_x + other_player.angle.cos() * direction_length;
                let other_end_y = other_y + other_player.angle.sin() * direction_length;
                draw_line(other_x, other_y, other_end_x, other_end_y, 2.0, DANGER);
            }
        }
    }

    pub fn render_crosshair(&self, shooting: &ShootingSystem) {
        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;
        let size = 12.0;
        let thickness = 2.5;

        let crosshair_color = if shooting.can_shoot() {
            ACCENT
        } else {
            WARNING
        };

        // Outer glow
        let mut glow = crosshair_color;
        glow.a = 0.3;
        draw_line(
            center_x - size - 2.0,
            center_y,
            center_x + size + 2.0,
            center_y,
            thickness + 2.0,
            glow,
        );
        draw_line(
            center_x,
            center_y - size - 2.0,
            center_x,
            center_y + size + 2.0,
            thickness + 2.0,
            glow,
        );

        // Main crosshair
        draw_line(
            center_x - size,
            center_y,
            center_x - 3.0,
            center_y,
            thickness,
            crosshair_color,
        );
        draw_line(
            center_x + 3.0,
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
            center_y - 3.0,
            thickness,
            crosshair_color,
        );
        draw_line(
            center_x,
            center_y + 3.0,
            center_x,
            center_y + size,
            thickness,
            crosshair_color,
        );

        // Center dot
        draw_circle(center_x, center_y, 2.5, crosshair_color);
        draw_circle(center_x, center_y, 1.5, Color::new(0.0, 0.0, 0.0, 0.5));
    }

    pub fn render_game_over(&self, game: &Game) {
        self.draw_gradient_bg();

        // Overlay
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::from_rgba(0, 0, 0, 180),
        );

        let center_x = screen_width() / 2.0;
        let center_y = screen_height() / 2.0;

        if let Some(ref winner_name) = game.winner_name {
            if winner_name == &game.username {
                // Victory screen
                let title = "VICTORY!";
                let title_width = measure_text(title, None, 64, 1.0).width;

                // Animated glow
                let pulse = 1.0 + ((get_time() * 3.0).sin() * 0.2);
                let glow = Color::new(1.0, 0.84, 0.0, (0.6 * pulse) as f32);
                draw_text(
                    title,
                    center_x - title_width / 2.0 - 3.0,
                    center_y - 80.0,
                    64.0,
                    glow,
                );

                draw_text(
                    title,
                    center_x - title_width / 2.0,
                    center_y - 83.0,
                    64.0,
                    Color::new(1.0, 0.84, 0.0, 1.0),
                );

                let subtitle = "You are the last survivor!";
                let subtitle_width = measure_text(subtitle, None, 24, 1.0).width;
                draw_text(
                    subtitle,
                    center_x - subtitle_width / 2.0,
                    center_y - 20.0,
                    24.0,
                    ACCENT,
                );
            } else {
                // Defeat screen
                let title = "ELIMINATED";
                let title_width = measure_text(title, None, 56, 1.0).width;

                draw_text(
                    title,
                    center_x - title_width / 2.0,
                    center_y - 80.0,
                    56.0,
                    DANGER,
                );

                let winner_text = format!("{} wins!", winner_name);
                let winner_width = measure_text(&winner_text, None, 22, 1.0).width;
                draw_text(
                    &winner_text,
                    center_x - winner_width / 2.0,
                    center_y - 20.0,
                    22.0,
                    TEXT_PRIMARY,
                );
            }
        }

        // Game over card
        let card_w = 500.0;
        let card_h = 180.0;
        let card_x = center_x - card_w / 2.0;
        let card_y = center_y + 20.0;

        self.draw_card(card_x, card_y, card_w, card_h, Some(PRIMARY));

        // Stats
        draw_text(
            "FINAL STANDINGS",
            card_x + 20.0,
            card_y + 35.0,
            18.0,
            TEXT_SECONDARY,
        );
        draw_text(
            &format!(
                "{}/{} Players Survived",
                game.alive_players, game.total_players
            ),
            card_x + 20.0,
            card_y + 65.0,
            22.0,
            TEXT_PRIMARY,
        );

        // Continue prompt with animation
        let continue_text = "Press ENTER or SPACE to continue";
        let continue_width = measure_text(continue_text, None, 18, 1.0).width;
        let blink = ((get_time() * 2.0) as i32) % 2 == 0;
        if blink {
            draw_text(
                continue_text,
                card_x + (card_w - continue_width) / 2.0,
                card_y + 110.0,
                18.0,
                ACCENT,
            );
        }

        // Thanks message
        if let Some(game_over_time) = game.game_over_time {
            let elapsed = get_time() - game_over_time;
            if elapsed > 3.0 {
                let thanks = "Thanks for playing Maze Battle!";
                let thanks_width = measure_text(thanks, None, 16, 1.0).width;
                draw_text(
                    thanks,
                    card_x + (card_w - thanks_width) / 2.0,
                    card_y + 145.0,
                    16.0,
                    TEXT_SECONDARY,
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

                // Validate IP format before attempting connection
                if let Err(_) = format!("{}:{}", server_ip, DEFAULT_PORT).parse::<SocketAddr>() {
                    println!("[ERROR] Invalid IP address format: {}", server_ip);
                    *game.connection_status.lock().unwrap() =
                        ConnectionStatus::Failed("Invalid IP address format".to_string());
                    return;
                }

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
                                println!("[ERROR] Connection failed: {}", e);
                                let error_msg = if e.to_string().contains("No route to host") {
                                    format!("Cannot reach server - check IP address")
                                } else if e.to_string().contains("Connection refused") {
                                    format!("Server not running on that address")
                                } else {
                                    e.to_string()
                                };
                                *status_clone.lock().unwrap() = ConnectionStatus::Failed(error_msg);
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
