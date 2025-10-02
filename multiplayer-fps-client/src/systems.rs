use macroquad::prelude::*;
use multiplayer_fps_common::{Maze, MazeDifficulty, Player, Position};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct ShotResult {
    pub hit_wall: bool,
    pub hit_position: (f32, f32),
    pub distance: f32,
    pub direction: f32,
}

#[derive(Debug, Clone)]
pub struct LocalShot {
    pub start_pos: (f32, f32),
    pub end_pos: (f32, f32),
    pub created_at: f32,
    pub duration: f32,
}

pub struct ShootingSystem {
    pub shots: Vec<LocalShot>,
    pub last_shot_time: f32,
    pub shot_cooldown: f32,
    pub max_shot_distance: f32,
}

impl ShootingSystem {
    pub fn new() -> Self {
        Self {
            shots: Vec::new(),
            last_shot_time: 0.0,
            shot_cooldown: 0.3,
            max_shot_distance: 15.0,
        }
    }

    pub fn can_shoot(&self) -> bool {
        get_time() as f32 - self.last_shot_time > self.shot_cooldown
    }

    pub fn try_shoot(
        &mut self,
        player: &PlayerSystem,
        maze_manager: &MazeManager,
    ) -> Option<ShotResult> {
        if !self.can_shoot() {
            return None;
        }

        let current_time = get_time() as f32;
        self.last_shot_time = current_time;

        let shot_direction = player.angle;
        let max_end_x = player.x + shot_direction.cos() * self.max_shot_distance;
        let max_end_y = player.y + shot_direction.sin() * self.max_shot_distance;

        let hit_result = self.raycast((player.x, player.y), (max_end_x, max_end_y), maze_manager);

        let (hit_pos, hit_wall, distance) = match hit_result {
            Some(hit_point) => {
                let dist =
                    ((hit_point.0 - player.x).powi(2) + (hit_point.1 - player.y).powi(2)).sqrt();
                (hit_point, true, dist)
            }
            None => ((max_end_x, max_end_y), false, self.max_shot_distance),
        };

        let local_shot = LocalShot {
            start_pos: (player.x, player.y),
            end_pos: hit_pos,
            created_at: current_time,
            duration: 0.15,
        };

        self.shots.push(local_shot);

        Some(ShotResult {
            hit_wall,
            hit_position: hit_pos,
            distance,
            direction: shot_direction,
        })
    }

    fn raycast(
        &self,
        start: (f32, f32),
        end: (f32, f32),
        maze_manager: &MazeManager,
    ) -> Option<(f32, f32)> {
        let dx = end.0 - start.0;
        let dy = end.1 - start.1;
        let distance = (dx * dx + dy * dy).sqrt();

        if distance < 0.001 {
            return None;
        }

        let step_x = dx / distance;
        let step_y = dy / distance;
        let steps = (distance / 0.1) as i32;

        for i in 0..steps {
            let t = i as f32 * 0.1;
            let check_x = start.0 + step_x * t;
            let check_y = start.1 + step_y * t;

            let grid_x = check_x as usize;
            let grid_y = check_y as usize;

            if grid_x >= 25 || grid_y >= 25 || maze_manager.is_wall(grid_x, grid_y) {
                return Some((check_x, check_y));
            }
        }

        None
    }

    pub fn update(&mut self) {
        let current_time = get_time() as f32;
        self.shots
            .retain(|shot| current_time - shot.created_at < shot.duration);
    }
}

pub struct PlayerSystem {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub radius: f32,
    pub speed: f32,
    pub rot_speed: f32,
    pub is_alive: bool,
    pub health: i32,
}

impl PlayerSystem {
    pub fn new() -> Self {
        Self {
            x: 2.0,
            y: 2.0,
            angle: 0.0,
            radius: 0.4,
            speed: 5.0,
            rot_speed: 3.0,
            is_alive: true,
            health: 100,
        }
    }

    pub fn update(&mut self, maze_manager: &MazeManager) {
        if !self.is_alive {
            return; // Can't move when dead
        }

        let dt = get_frame_time();
        let old_x = self.x;
        let old_y = self.y;
        let mut new_x = self.x;
        let mut new_y = self.y;

        if is_key_down(KeyCode::W) {
            new_x += self.angle.cos() * self.speed * dt;
            new_y += self.angle.sin() * self.speed * dt;
        }
        if is_key_down(KeyCode::S) {
            new_x -= self.angle.cos() * self.speed * dt;
            new_y -= self.angle.sin() * self.speed * dt;
        }
        if is_key_down(KeyCode::A) {
            new_x += (self.angle - std::f32::consts::PI / 2.0).cos() * self.speed * dt;
            new_y += (self.angle - std::f32::consts::PI / 2.0).sin() * self.speed * dt;
        }
        if is_key_down(KeyCode::D) {
            new_x += (self.angle + std::f32::consts::PI / 2.0).cos() * self.speed * dt;
            new_y += (self.angle + std::f32::consts::PI / 2.0).sin() * self.speed * dt;
        }

        if is_key_down(KeyCode::Left) {
            self.angle -= self.rot_speed * dt;
        }
        if is_key_down(KeyCode::Right) {
            self.angle += self.rot_speed * dt;
        }

        let corrected_pos =
            self.check_collision_with_sliding((old_x, old_y), (new_x, new_y), maze_manager);
        self.x = corrected_pos.0;
        self.y = corrected_pos.1;
    }

    pub fn take_damage(&mut self, damage: i32) {
        self.health -= damage;
        if self.health <= 0 {
            self.health = 0;
            self.is_alive = false;
            println!("[PLAYER] You died!");
        }
    }

    pub fn respawn(&mut self, spawn_pos: Position) {
        self.x = spawn_pos.x;
        self.y = spawn_pos.y;
        self.health = 100;
        self.is_alive = true;
        println!("[PLAYER] Respawned at ({:.1}, {:.1})", self.x, self.y);
    }

    fn check_collision_with_sliding(
        &self,
        old_pos: (f32, f32),
        new_pos: (f32, f32),
        maze_manager: &MazeManager,
    ) -> (f32, f32) {
        let min_grid_x = ((new_pos.0 - self.radius).floor() as i32).max(0) as usize;
        let max_grid_x = ((new_pos.0 + self.radius).ceil() as i32).min(24) as usize;
        let min_grid_y = ((new_pos.1 - self.radius).floor() as i32).max(0) as usize;
        let max_grid_y = ((new_pos.1 + self.radius).ceil() as i32).min(24) as usize;

        let mut corrected_x = new_pos.0;
        let mut corrected_y = new_pos.1;
        let mut any_collision = false;

        for grid_y in min_grid_y..=max_grid_y {
            for grid_x in min_grid_x..=max_grid_x {
                if maze_manager.is_wall(grid_x, grid_y) {
                    let wall_min_x = grid_x as f32;
                    let wall_max_x = (grid_x + 1) as f32;
                    let wall_min_y = grid_y as f32;
                    let wall_max_y = (grid_y + 1) as f32;

                    let current_player_min_x = corrected_x - self.radius;
                    let current_player_max_x = corrected_x + self.radius;
                    let current_player_min_y = corrected_y - self.radius;
                    let current_player_max_y = corrected_y + self.radius;

                    if current_player_min_x < wall_max_x
                        && current_player_max_x > wall_min_x
                        && current_player_min_y < wall_max_y
                        && current_player_max_y > wall_min_y
                    {
                        any_collision = true;
                        let x_overlap = (current_player_max_x - wall_min_x)
                            .min(wall_max_x - current_player_min_x);
                        let y_overlap = (current_player_max_y - wall_min_y)
                            .min(wall_max_y - current_player_min_y);

                        if x_overlap < y_overlap {
                            if corrected_x < wall_min_x + 0.5 {
                                corrected_x = wall_min_x - self.radius - 0.001;
                            } else {
                                corrected_x = wall_max_x + self.radius + 0.001;
                            }
                        } else {
                            if corrected_y < wall_min_y + 0.5 {
                                corrected_y = wall_min_y - self.radius - 0.001;
                            } else {
                                corrected_y = wall_max_y + self.radius + 0.001;
                            }
                        }
                    }
                }
            }
        }

        if any_collision {
            let (slide_x, slide_y) = self.calculate_sliding_movement(
                old_pos,
                (corrected_x, corrected_y),
                new_pos,
                maze_manager,
            );
            corrected_x = slide_x;
            corrected_y = slide_y;
        }

        (corrected_x, corrected_y)
    }

    fn calculate_sliding_movement(
        &self,
        old_pos: (f32, f32),
        corrected_pos: (f32, f32),
        intended_pos: (f32, f32),
        maze_manager: &MazeManager,
    ) -> (f32, f32) {
        let x_only_pos = (intended_pos.0, old_pos.1);
        if !self.has_collision(x_only_pos, maze_manager) {
            return x_only_pos;
        }

        let y_only_pos = (old_pos.0, intended_pos.1);
        if !self.has_collision(y_only_pos, maze_manager) {
            return y_only_pos;
        }

        corrected_pos
    }

    fn has_collision(&self, pos: (f32, f32), maze_manager: &MazeManager) -> bool {
        let grid_x = pos.0 as usize;
        let grid_y = pos.1 as usize;

        if grid_x >= 25 || grid_y >= 25 {
            return true;
        }

        maze_manager.is_wall(grid_x, grid_y)
    }
}

pub struct MazeManager {
    pub current_maze: Maze,
    pub difficulty: MazeDifficulty,
}

impl MazeManager {
    pub fn new() -> Self {
        // Random difficulty selection for each game
        let difficulties = [
            MazeDifficulty::Easy,
            MazeDifficulty::Medium,
            MazeDifficulty::Hard,
        ];
        let random_index = (get_time() * 1000.0) as usize % 3;
        let selected_difficulty = difficulties[random_index].clone();

        let maze = Maze::generate(25, 25, selected_difficulty.clone());

        println!(
            "[MAZE] Generated random {:?} difficulty maze for this game!",
            selected_difficulty
        );

        Self {
            current_maze: maze,
            difficulty: selected_difficulty,
        }
    }

    pub fn new_with_difficulty(difficulty: MazeDifficulty) -> Self {
        let maze = Maze::generate(25, 25, difficulty.clone());
        println!("[MAZE] Using server's {:?} difficulty maze", difficulty);

        Self {
            current_maze: maze,
            difficulty,
        }
    }

    pub fn new_with_maze(maze: Maze) -> Self {
        println!("[MAZE] Using exact maze from server with {:?} difficulty", maze.difficulty);

        Self {
            difficulty: maze.difficulty.clone(),
            current_maze: maze,
        }
    }

    pub fn is_wall(&self, x: usize, y: usize) -> bool {
        if x >= self.current_maze.width || y >= self.current_maze.height {
            return true;
        }
        self.current_maze.walls[y][x]
    }

    pub fn is_valid_position(&self, pos: &Position) -> bool {
        self.current_maze.is_valid_position(pos)
    }

    pub fn is_valid_position_with_radius(&self, pos: &Position, radius: f32) -> bool {
        self.current_maze.is_valid_position_with_radius(pos, radius)
    }

    pub fn get_spawn_position(&self) -> Position {
        self.current_maze.get_random_spawn_point()
    }

    pub fn get_difficulty_name(&self) -> &str {
        match self.difficulty {
            MazeDifficulty::Easy => "EASY",
            MazeDifficulty::Medium => "MEDIUM",
            MazeDifficulty::Hard => "HARD",
        }
    }

    pub fn get_difficulty_color(&self) -> Color {
        match self.difficulty {
            MazeDifficulty::Easy => Color::new(0.2, 0.9, 0.5, 1.0),
            MazeDifficulty::Medium => Color::new(1.0, 0.7, 0.2, 1.0),
            MazeDifficulty::Hard => Color::new(1.0, 0.3, 0.4, 1.0),
        }
    }

    pub fn render_first_person_view(
        &self,
        player: &PlayerSystem,
        other_players: &HashMap<u32, Player>,
    ) {
        let fov = std::f32::consts::PI / 2.0;
        let num_rays = (screen_width() / 1.5) as i32; // Higher resolution
        let ray_angle_step = fov / num_rays as f32;

        // Enhanced gradient sky with atmospheric fog
        let time = (get_time() * 0.2) as f32;
        for y in 0..(screen_height() / 2.0) as i32 {
            let t = y as f32 / (screen_height() / 2.0);
            
            let (r, g, b) = match self.difficulty {
                MazeDifficulty::Easy => {
                    // Bright cyan to light blue sky
                    let r = (120.0 + t * 80.0 + time.sin() * 10.0) as u8;
                    let g = (180.0 + t * 60.0 + time.cos() * 10.0) as u8;
                    let b = (255.0 - t * 50.0) as u8;
                    (r, g, b)
                },
                MazeDifficulty::Medium => {
                    // Orange/amber sky
                    let r = (200.0 + t * 40.0) as u8;
                    let g = (120.0 + t * 60.0) as u8;
                    let b = (40.0 + t * 30.0) as u8;
                    (r, g, b)
                },
                MazeDifficulty::Hard => {
                    // Purple/dark violet sky
                    let r = (80.0 + t * 60.0) as u8;
                    let g = (40.0 + t * 40.0) as u8;
                    let b = (140.0 + t * 80.0) as u8;
                    (r, g, b)
                }
            };
            
            draw_rectangle(0.0, y as f32, screen_width(), 1.0, Color::from_rgba(r, g, b, 255));
        }

        // Enhanced gradient floor with depth
        for y in (screen_height() / 2.0) as i32..screen_height() as i32 {
            let t = (y as f32 - screen_height() / 2.0) / (screen_height() / 2.0);
            let depth_factor = t * t; // Non-linear for better depth perception
            
            let (r, g, b) = match self.difficulty {
                MazeDifficulty::Easy => {
                    // Grass-like green floor
                    let r = (20.0 + depth_factor * 30.0) as u8;
                    let g = (60.0 + depth_factor * 40.0) as u8;
                    let b = (30.0 + depth_factor * 20.0) as u8;
                    (r, g, b)
                },
                MazeDifficulty::Medium => {
                    // Sandy/desert floor
                    let r = (80.0 + depth_factor * 60.0) as u8;
                    let g = (70.0 + depth_factor * 50.0) as u8;
                    let b = (40.0 + depth_factor * 30.0) as u8;
                    (r, g, b)
                },
                MazeDifficulty::Hard => {
                    // Dark stone floor
                    let r = (30.0 + depth_factor * 20.0) as u8;
                    let g = (25.0 + depth_factor * 15.0) as u8;
                    let b = (40.0 + depth_factor * 25.0) as u8;
                    (r, g, b)
                }
            };
            
            draw_rectangle(0.0, y as f32, screen_width(), 1.0, Color::from_rgba(r, g, b, 255));
        }

        // Cast rays with depth buffer for proper rendering order
        let mut wall_distances: Vec<(i32, RayHit)> = Vec::new();
        
        for i in 0..num_rays {
            let ray_angle = player.angle - fov / 2.0 + i as f32 * ray_angle_step;
            let ray_hit = self.cast_ray(player.x, player.y, ray_angle);

            if ray_hit.hit {
                wall_distances.push((i, ray_hit));
            }
        }

        // Render walls
        for (i, ray_hit) in wall_distances {
            self.render_wall_column(i, num_rays, ray_hit);
        }

        // Render players on top of walls
        self.render_players(player, other_players, fov);
    }

    fn cast_ray(&self, start_x: f32, start_y: f32, angle: f32) -> RayHit {
        let mut x = start_x;
        let mut y = start_y;
        let dx = angle.cos() * 0.02;
        let dy = angle.sin() * 0.02;
        let mut distance = 0.0;
        let mut wall_type = WallType::Vertical;

        while distance < 20.0 {
            let prev_x = x;
            x += dx;
            y += dy;
            distance += 0.02;

            let grid_x = x as usize;
            let grid_y = y as usize;

            if grid_x >= 25 || grid_y >= 25 || self.is_wall(grid_x, grid_y) {
                if (x as i32) != (prev_x as i32) {
                    wall_type = WallType::Vertical;
                } else {
                    wall_type = WallType::Horizontal;
                }
                return RayHit {
                    distance,
                    wall_type,
                    hit: true,
                };
            }
        }

        RayHit {
            distance,
            wall_type,
            hit: false,
        }
    }

    fn render_players(
        &self,
        player: &PlayerSystem,
        other_players: &HashMap<u32, Player>,
        fov: f32,
    ) {
        let mut visible_players: Vec<(&u32, &Player, f32, f32, f32)> = Vec::new();

        // Collect and sort players by distance (far to near)
        for (id, other_player) in other_players {
            if !other_player.is_alive {
                continue;
            }

            let dx = other_player.position.x - player.x;
            let dy = other_player.position.y - player.y;
            let distance = (dx * dx + dy * dy).sqrt();

            if distance > 15.0 || distance < 0.1 {
                continue;
            }

            let angle_to_player = dy.atan2(dx);
            let relative_angle = angle_to_player - player.angle;

            let mut normalized_angle = relative_angle;
            while normalized_angle > std::f32::consts::PI {
                normalized_angle -= 2.0 * std::f32::consts::PI;
            }
            while normalized_angle < -std::f32::consts::PI {
                normalized_angle += 2.0 * std::f32::consts::PI;
            }

            if normalized_angle.abs() <= fov / 2.0 {
                visible_players.push((id, other_player, distance, normalized_angle, other_player.angle));
            }
        }

        // Sort by distance (farthest first)
        visible_players.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());

        // Render each visible player
        for (_, other_player, distance, normalized_angle, player_angle) in visible_players {
            let screen_x = (normalized_angle / fov + 0.5) * screen_width();
            let screen_y = screen_height() / 2.0;
            
            // Size based on distance
            let sprite_height = (300.0 / distance).min(400.0).max(80.0);
            let sprite_width = sprite_height * 0.6;
            
            // Brightness/fog effect
            let brightness = (1.0 - (distance / 15.0)).max(0.4);
            
            // Draw player sprite with more detail
            self.render_player_sprite(
                screen_x,
                screen_y,
                sprite_width,
                sprite_height,
                brightness,
                player_angle,
            );
        }
    }

    fn render_player_sprite(
        &self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        brightness: f32,
        angle: f32,
    ) {
        // Body (main rectangle)
        let body_width = width * 0.7;
        let body_height = height * 0.65;
        let body_x = x - body_width / 2.0;
        let body_y = y - body_height / 2.0;
        
        // Glow/outline effect
        let glow_color = Color::new(1.0, 0.2, 0.3, brightness * 0.4);
        draw_rectangle(
            body_x - 4.0,
            body_y - 4.0,
            body_width + 8.0,
            body_height + 8.0,
            glow_color,
        );
        
        // Main body with gradient effect
        let body_color = Color::new(
            brightness * 0.9,
            brightness * 0.1,
            brightness * 0.15,
            1.0,
        );
        draw_rectangle(body_x, body_y, body_width, body_height, body_color);
        
        // Darker gradient on bottom half
        let shadow_color = Color::new(
            brightness * 0.6,
            brightness * 0.05,
            brightness * 0.1,
            1.0,
        );
        draw_rectangle(
            body_x,
            body_y + body_height * 0.5,
            body_width,
            body_height * 0.5,
            shadow_color,
        );
        
        // Head
        let head_size = width * 0.45;
        let head_x = x;
        let head_y = y - height * 0.4;
        
        // Head glow
        draw_circle(head_x, head_y, head_size + 3.0, glow_color);
        
        // Head
        let head_color = Color::new(
            brightness * 0.95,
            brightness * 0.15,
            brightness * 0.2,
            1.0,
        );
        draw_circle(head_x, head_y, head_size, head_color);
        
        // Face/visor effect
        let visor_color = Color::new(
            brightness * 0.3,
            brightness * 0.05,
            brightness * 0.1,
            1.0,
        );
        draw_rectangle(
            x - head_size * 0.6,
            head_y - head_size * 0.2,
            head_size * 1.2,
            head_size * 0.4,
            visor_color,
        );
        
        // Eyes (menacing glow)
        let eye_color = Color::new(1.0, 0.3, 0.3, brightness);
        let eye_size = head_size * 0.15;
        draw_circle(x - head_size * 0.25, head_y, eye_size, eye_color);
        draw_circle(x + head_size * 0.25, head_y, eye_size, eye_color);
        
        // Weapon indicator (direction facing)
        let weapon_length = width * 0.8;
        let weapon_x = x + angle.cos() * weapon_length;
        let weapon_y = y + angle.sin() * weapon_length * 0.3; // Compressed in screen space
        
        let weapon_color = Color::new(
            brightness * 0.7,
            brightness * 0.7,
            brightness * 0.8,
            brightness * 0.9,
        );
        draw_line(x, y, weapon_x, weapon_y, width * 0.15, weapon_color);
        
        // Weapon tip glow
        let tip_glow = Color::new(1.0, 0.5, 0.2, brightness * 0.6);
        draw_circle(weapon_x, weapon_y, width * 0.12, tip_glow);
        
        // Outline for better visibility
        draw_rectangle_lines(body_x, body_y, body_width, body_height, 2.0, Color::new(1.0, 1.0, 1.0, brightness * 0.3));
        draw_circle_lines(head_x, head_y, head_size, 2.0, Color::new(1.0, 1.0, 1.0, brightness * 0.3));
    }

    fn render_wall_column(&self, ray_index: i32, total_rays: i32, ray_hit: RayHit) {
        let screen_x = (ray_index as f32 / total_rays as f32) * screen_width();
        let column_width = (screen_width() / total_rays as f32) + 1.5;

        let wall_height = (screen_height() * 0.7 / ray_hit.distance).min(screen_height() * 0.95);
        let wall_top = (screen_height() - wall_height) / 2.0;

        // Enhanced lighting with distance fog
        let base_brightness = (1.0 - (ray_hit.distance / 15.0)).max(0.2);
        let brightness = match ray_hit.wall_type {
            WallType::Vertical => base_brightness * 1.1, // Vertical walls brighter
            WallType::Horizontal => base_brightness * 0.75, // Horizontal walls darker
        };

        // Get base wall colors based on difficulty
        let (base_r, base_g, base_b) = match self.difficulty {
            MazeDifficulty::Easy => (0.2, 0.9, 0.5),    // Bright green/cyan
            MazeDifficulty::Medium => (1.0, 0.6, 0.2),  // Orange
            MazeDifficulty::Hard => (0.7, 0.2, 0.9),    // Purple/magenta
        };

        // Apply brightness and create main wall color
        let r = (base_r * brightness * 255.0) as u8;
        let g = (base_g * brightness * 255.0) as u8;
        let b = (base_b * brightness * 255.0) as u8;

        // Main wall
        let wall_color = Color::from_rgba(r, g, b, 255);
        draw_rectangle(screen_x, wall_top, column_width, wall_height, wall_color);

        // Add vertical stripe texture for depth
        let texture_offset = (ray_index % 4) as f32;
        if texture_offset < 1.0 {
            let stripe_brightness = brightness * 0.85;
            let stripe_r = (base_r * stripe_brightness * 255.0) as u8;
            let stripe_g = (base_g * stripe_brightness * 255.0) as u8;
            let stripe_b = (base_b * stripe_brightness * 255.0) as u8;
            let stripe_color = Color::from_rgba(stripe_r, stripe_g, stripe_b, 255);
            draw_rectangle(screen_x, wall_top, column_width, wall_height, stripe_color);
        }

        // Highlight on top edge (ceiling line)
        let highlight_brightness = brightness * 1.3;
        let highlight_r = (base_r * highlight_brightness * 255.0).min(255.0) as u8;
        let highlight_g = (base_g * highlight_brightness * 255.0).min(255.0) as u8;
        let highlight_b = (base_b * highlight_brightness * 255.0).min(255.0) as u8;
        let highlight_color = Color::from_rgba(highlight_r, highlight_g, highlight_b, 200);
        draw_rectangle(screen_x, wall_top, column_width, wall_height * 0.05, highlight_color);

        // Shadow on bottom edge (floor line)
        let shadow_brightness = brightness * 0.4;
        let shadow_r = (base_r * shadow_brightness * 255.0) as u8;
        let shadow_g = (base_g * shadow_brightness * 255.0) as u8;
        let shadow_b = (base_b * shadow_brightness * 255.0) as u8;
        let shadow_color = Color::from_rgba(shadow_r, shadow_g, shadow_b, 200);
        draw_rectangle(
            screen_x,
            wall_top + wall_height * 0.95,
            column_width,
            wall_height * 0.05,
            shadow_color,
        );

        // Edge highlighting for corners (vertical walls only)
        if matches!(ray_hit.wall_type, WallType::Vertical) {
            if ray_index > 0 && ray_index < total_rays - 1 {
                let edge_color = Color::from_rgba(
                    ((brightness * 255.0 * 1.2) as u8).min(255),
                    ((brightness * 255.0 * 1.2) as u8).min(255),
                    ((brightness * 255.0 * 1.2) as u8).min(255),
                    100,
                );
                draw_line(
                    screen_x,
                    wall_top,
                    screen_x,
                    wall_top + wall_height,
                    1.0,
                    edge_color,
                );
            }
        }
    }
}

struct RayHit {
    distance: f32,
    wall_type: WallType,
    hit: bool,
}

#[derive(Clone, Copy)]
enum WallType {
    Vertical,
    Horizontal,
}

pub struct Systems {
    pub player: PlayerSystem,
    pub shooting: ShootingSystem,
    pub maze: MazeManager,
    pub other_players: HashMap<u32, Player>,
    pub game_over: bool,
    pub winner: Option<String>,
}

impl Systems {
    pub fn new() -> Self {
        Self {
            player: PlayerSystem::new(),
            shooting: ShootingSystem::new(),
            maze: MazeManager::new(),
            other_players: HashMap::new(),
            game_over: false,
            winner: None,
        }
    }

    pub fn update(&mut self) -> bool {
        self.player.update(&self.maze);
        self.shooting.update();
        false
    }

    pub fn render_first_person_view(&self) {
        self.maze
            .render_first_person_view(&self.player, &self.other_players);
    }

    pub fn set_game_over(&mut self, winner_name: String) {
        self.game_over = true;
        self.winner = Some(winner_name);
    }
}
