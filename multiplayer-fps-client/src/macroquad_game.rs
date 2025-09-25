use macroquad::prelude::*;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::thread;
use multiplayer_fps_common::{DEFAULT_PORT, ClientMessage, ServerMessage};
use tokio::net::UdpSocket;
use anyhow::Result;
use std::time::Duration;

#[derive(PartialEq)]
enum GameState {
    Menu,
    Connecting,
    Playing,
}

#[derive(PartialEq, Clone)]
enum ConnectionStatus {
    Connecting,
    Connected,
    Failed(String),
}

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
        maze: &SimpleMaze,
        collision_system: &CollisionSystem,
        player: &LocalPlayer,
    ) -> Option<ShotResult> {
        if !self.can_shoot() {
            return None;
        }

        let current_time = get_time() as f32;
        self.last_shot_time = current_time;

        let shot_direction = player.angle;
        let max_end_x = player.x + shot_direction.cos() * self.max_shot_distance;
        let max_end_y = player.y + shot_direction.sin() * self.max_shot_distance;

        let hit_result = collision_system.raycast(maze, (player.x, player.y), (max_end_x, max_end_y));

        let (hit_pos, hit_wall, distance) = match hit_result {
            Some(hit_point) => {
                let dist = ((hit_point.0 - player.x).powi(2) + (hit_point.1 - player.y).powi(2)).sqrt();
                (hit_point, true, dist)
            }
            None => ((max_end_x, max_end_y), false, self.max_shot_distance)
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

    pub fn update(&mut self) {
        let current_time = get_time() as f32;
        self.shots.retain(|shot| current_time - shot.created_at < shot.duration);
    }

    pub fn render_minimap_shots(&self, minimap_x: f32, minimap_y: f32, minimap_size: f32, maze_size: f32) {
        let current_time = get_time() as f32;
        let scale = minimap_size / maze_size;
        
        for shot in &self.shots {
            let age = current_time - shot.created_at;
            let alpha = ((shot.duration - age) / shot.duration).max(0.0);
            
            let start_minimap = (
                minimap_x + shot.start_pos.0 * scale,
                minimap_y + shot.start_pos.1 * scale,
            );
            let end_minimap = (
                minimap_x + shot.end_pos.0 * scale,
                minimap_y + shot.end_pos.1 * scale,
            );

            let trail_color = Color::new(1.0, 0.2, 0.0, alpha);
            draw_line(start_minimap.0, start_minimap.1, end_minimap.0, end_minimap.1, 2.0, trail_color);

            if shot.end_pos.0 != shot.start_pos.0 || shot.end_pos.1 != shot.start_pos.1 {
                draw_circle(end_minimap.0, end_minimap.1, 2.0, Color::new(1.0, 1.0, 0.0, alpha));
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct AABB {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl AABB {
    pub fn new(center_x: f32, center_y: f32, width: f32, height: f32) -> Self {
        let half_width = width / 2.0;
        let half_height = height / 2.0;
        Self {
            min_x: center_x - half_width,
            min_y: center_y - half_height,
            max_x: center_x + half_width,
            max_y: center_y + half_height,
        }
    }

    pub fn from_circle(center_x: f32, center_y: f32, radius: f32) -> Self {
        Self {
            min_x: center_x - radius,
            min_y: center_y - radius,
            max_x: center_x + radius,
            max_y: center_y + radius,
        }
    }

    pub fn intersects(&self, other: &AABB) -> bool {
        self.min_x < other.max_x &&
        self.max_x > other.min_x &&
        self.min_y < other.max_y &&
        self.max_y > other.min_y
    }

    pub fn get_overlap(&self, other: &AABB) -> (f32, f32) {
        let x_overlap = (self.max_x - other.min_x).min(other.max_x - self.min_x);
        let y_overlap = (self.max_y - other.min_y).min(other.max_y - self.min_y);
        (x_overlap, y_overlap)
    }
}

pub struct CollisionSystem {
    tile_size: f32,
}

impl CollisionSystem {
    pub fn new(tile_size: f32) -> Self {
        Self { tile_size }
    }

    fn get_wall_aabb(&self, grid_x: usize, grid_y: usize) -> AABB {
        let world_x = grid_x as f32 + 0.5;
        let world_y = grid_y as f32 + 0.5;
        AABB::new(world_x, world_y, 1.0, 1.0)
    }

    pub fn check_collision_with_sliding(
        &self,
        maze: &SimpleMaze,
        old_pos: (f32, f32),
        new_pos: (f32, f32),
        radius: f32,
    ) -> (f32, f32) {
        let min_grid_x = ((new_pos.0 - radius).floor() as i32).max(0) as usize;
        let max_grid_x = ((new_pos.0 + radius).ceil() as i32).min(maze.width as i32 - 1) as usize;
        let min_grid_y = ((new_pos.1 - radius).floor() as i32).max(0) as usize;
        let max_grid_y = ((new_pos.1 + radius).ceil() as i32).min(maze.height as i32 - 1) as usize;

        let mut corrected_x = new_pos.0;
        let mut corrected_y = new_pos.1;
        let mut any_collision = false;

        for grid_y in min_grid_y..=max_grid_y {
            for grid_x in min_grid_x..=max_grid_x {
                if maze.is_wall(grid_x, grid_y) {
                    let wall_aabb = self.get_wall_aabb(grid_x, grid_y);
                    let current_player_aabb = AABB::from_circle(corrected_x, corrected_y, radius);
                    
                    if current_player_aabb.intersects(&wall_aabb) {
                        any_collision = true;
                        
                        let (x_overlap, y_overlap) = current_player_aabb.get_overlap(&wall_aabb);
                        
                        if x_overlap < y_overlap {
                            if corrected_x < wall_aabb.min_x + 0.5 {
                                corrected_x = wall_aabb.min_x - radius - 0.001;
                            } else {
                                corrected_x = wall_aabb.max_x + radius + 0.001;
                            }
                        } else {
                            if corrected_y < wall_aabb.min_y + 0.5 {
                                corrected_y = wall_aabb.min_y - radius - 0.001;
                            } else {
                                corrected_y = wall_aabb.max_y + radius + 0.001;
                            }
                        }
                    }
                }
            }
        }

        if any_collision {
            let (slide_x, slide_y) = self.calculate_sliding_movement(
                maze, old_pos, (corrected_x, corrected_y), new_pos, radius
            );
            corrected_x = slide_x;
            corrected_y = slide_y;
        }

        (corrected_x, corrected_y)
    }

    fn calculate_sliding_movement(
        &self,
        maze: &SimpleMaze,
        old_pos: (f32, f32),
        corrected_pos: (f32, f32),
        intended_pos: (f32, f32),
        radius: f32,
    ) -> (f32, f32) {
        let x_only_pos = (intended_pos.0, old_pos.1);
        if !self.has_collision(maze, x_only_pos, radius) {
            return x_only_pos;
        }

        let y_only_pos = (old_pos.0, intended_pos.1);
        if !self.has_collision(maze, y_only_pos, radius) {
            return y_only_pos;
        }

        corrected_pos
    }

    fn has_collision(&self, maze: &SimpleMaze, pos: (f32, f32), radius: f32) -> bool {
        let player_aabb = AABB::from_circle(pos.0, pos.1, radius);
        
        let min_grid_x = ((pos.0 - radius).floor() as i32).max(0) as usize;
        let max_grid_x = ((pos.0 + radius).ceil() as i32).min(maze.width as i32 - 1) as usize;
        let min_grid_y = ((pos.1 - radius).floor() as i32).max(0) as usize;
        let max_grid_y = ((pos.1 + radius).ceil() as i32).min(maze.height as i32 - 1) as usize;

        for grid_y in min_grid_y..=max_grid_y {
            for grid_x in min_grid_x..=max_grid_x {
                if maze.is_wall(grid_x, grid_y) {
                    let wall_aabb = self.get_wall_aabb(grid_x, grid_y);
                    if player_aabb.intersects(&wall_aabb) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn raycast(&self, maze: &SimpleMaze, start: (f32, f32), end: (f32, f32)) -> Option<(f32, f32)> {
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
            
            if grid_x >= maze.width || grid_y >= maze.height || maze.is_wall(grid_x, grid_y) {
                return Some((check_x, check_y));
            }
        }

        None
    }
}

pub struct SimpleMaze {
    pub width: usize,
    pub height: usize,
    pub walls: Vec<Vec<bool>>,
}

impl SimpleMaze {
    pub fn new() -> Self {
        let mut walls = vec![vec![false; 25]; 25];
        
        for x in 0..25 {
            walls[0][x] = true;
            walls[24][x] = true;
        }
        for y in 0..25 {
            walls[y][0] = true;
            walls[y][24] = true;
        }
        
        for x in 5..20 {
            walls[5][x] = true;
            walls[19][x] = true;
        }
        for y in 5..20 {
            walls[y][5] = true;
            walls[y][19] = true;
        }
        
        walls[10][10] = true;
        walls[10][11] = true;
        walls[11][10] = true;
        walls[15][15] = true;
        
        for x in 8..17 {
            walls[12][x] = false;
        }
        walls[12][7] = true;
        walls[12][17] = true;
        
        Self { width: 25, height: 25, walls }
    }
    
    pub fn is_wall(&self, x: usize, y: usize) -> bool {
        if x >= self.width || y >= self.height {
            return true;
        }
        self.walls[y][x]
    }
    
    pub fn is_valid_position(&self, x: f32, y: f32) -> bool {
        let grid_x = x as usize;
        let grid_y = y as usize;
        !self.is_wall(grid_x, grid_y)
    }
}

// Player state for local movement
pub struct LocalPlayer {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub radius: f32,
    pub speed: f32,
    pub rot_speed: f32,
}

impl LocalPlayer {
    pub fn new() -> Self {
        Self {
            x: 2.0,
            y: 2.0,
            angle: 0.0,
            radius: 0.4,
            speed: 5.0,
            rot_speed: 3.0,
        }
    }
    
    pub fn update_with_collision(&mut self, maze: &SimpleMaze, collision_system: &CollisionSystem) {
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

        let corrected_pos = collision_system.check_collision_with_sliding(
            maze, (old_x, old_y), (new_x, new_y), self.radius,
        );

        self.x = corrected_pos.0;
        self.y = corrected_pos.1;
    }
}

// Shooting input handling
pub fn handle_shooting_input(
    player: &LocalPlayer,
    shooting_system: &mut ShootingSystem,
    maze: &SimpleMaze,
    collision_system: &CollisionSystem,
) -> Option<ShotResult> {
    let should_shoot = is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Space);
    if should_shoot {
        shooting_system.try_shoot(maze, collision_system, player)
    } else {
        None
    }
}

// Crosshair for first-person aiming
pub fn render_crosshair(shooting_system: &ShootingSystem) {
    let center_x = screen_width() / 2.0;
    let center_y = screen_height() / 2.0;
    let size = 10.0;
    let thickness = 2.0;

    let crosshair_color = if shooting_system.can_shoot() { WHITE } else { ORANGE };

    draw_line(center_x - size, center_y, center_x + size, center_y, thickness, crosshair_color);
    draw_line(center_x, center_y - size, center_x, center_y + size, thickness, crosshair_color);
    draw_circle(center_x, center_y, 2.0, RED);

    if !shooting_system.can_shoot() {
        let current_time = get_time() as f32;
        let time_since_shot = current_time - shooting_system.last_shot_time;
        let progress = (time_since_shot / shooting_system.shot_cooldown).min(1.0);
        
        let radius = 20.0;
        let segments = 32;
        let angle_per_segment = 2.0 * std::f32::consts::PI / segments as f32;
        let progress_segments = (progress * segments as f32) as i32;
        
        for i in 0..progress_segments {
            let angle1 = i as f32 * angle_per_segment - std::f32::consts::PI / 2.0;
            let angle2 = (i + 1) as f32 * angle_per_segment - std::f32::consts::PI / 2.0;
            
            let x1 = center_x + angle1.cos() * radius;
            let y1 = center_y + angle1.sin() * radius;
            let x2 = center_x + angle2.cos() * radius;
            let y2 = center_y + angle2.sin() * radius;
            
            draw_line(x1, y1, x2, y2, 3.0, YELLOW);
        }
    }
}

pub fn render_minimap_with_shooting(maze: &SimpleMaze, player: &LocalPlayer, shooting_system: &ShootingSystem) {
    let minimap_size = 160.0;
    let minimap_x = screen_width() - minimap_size - 10.0;
    let minimap_y = 10.0;

    draw_rectangle(minimap_x, minimap_y, minimap_size, minimap_size, Color::from_rgba(0, 0, 0, 220));
    draw_rectangle_lines(minimap_x, minimap_y, minimap_size, minimap_size, 2.0, GREEN);

    let cell_size = minimap_size / maze.width as f32;

    for y in 0..maze.height {
        for x in 0..maze.width {
            if maze.is_wall(x, y) {
                draw_rectangle(
                    minimap_x + x as f32 * cell_size,
                    minimap_y + y as f32 * cell_size,
                    cell_size, cell_size, DARKGREEN,
                );
            }
        }
    }

    shooting_system.render_minimap_shots(minimap_x, minimap_y, minimap_size, maze.width as f32);

    let player_minimap_x = minimap_x + player.x * cell_size;
    let player_minimap_y = minimap_y + player.y * cell_size;
    let radius_pixels = player.radius * cell_size;

    draw_circle_lines(player_minimap_x, player_minimap_y, radius_pixels, 1.0, Color::from_rgba(255, 0, 0, 100));
    draw_circle(player_minimap_x, player_minimap_y, 4.0, YELLOW);

    let direction_length = 12.0;
    let end_x = player_minimap_x + player.angle.cos() * direction_length;
    let end_y = player_minimap_y + player.angle.sin() * direction_length;
    
    let aim_color = if shooting_system.can_shoot() { YELLOW } else { ORANGE };
    let line_thickness = if shooting_system.can_shoot() { 3.0 } else { 2.0 };
    
    draw_line(player_minimap_x, player_minimap_y, end_x, end_y, line_thickness, aim_color);
    draw_circle(end_x, end_y, 2.0, aim_color);
}

pub fn render_shooting_ui(player: &LocalPlayer, shooting_system: &ShootingSystem) {
    let info_x = 10.0;
    let info_y = 10.0;
    let info_width = 260.0;
    let info_height = 140.0;

    draw_rectangle(info_x, info_y, info_width, info_height, Color::from_rgba(0, 0, 0, 200));
    draw_rectangle_lines(info_x, info_y, info_width, info_height, 2.0, GREEN);

    draw_text("MAZE WARS - SHOOTING DEMO", info_x + 5.0, info_y + 20.0, 16.0, GREEN);
    draw_text(&format!("Position: ({:.1}, {:.1})", player.x, player.y), info_x + 5.0, info_y + 40.0, 14.0, WHITE);

    let angle_degrees = player.angle.to_degrees();
    draw_text(&format!("Facing: {:.0}°", angle_degrees), info_x + 5.0, info_y + 60.0, 14.0, WHITE);

    let can_shoot = shooting_system.can_shoot();
    let status_text = if can_shoot { "READY TO FIRE" } else { "RELOADING..." };
    let status_color = if can_shoot { GREEN } else { ORANGE };
    
    draw_text(&format!("Weapon: {}", status_text), info_x + 5.0, info_y + 80.0, 14.0, status_color);

    if !can_shoot {
        let current_time = get_time() as f32;
        let time_since_shot = current_time - shooting_system.last_shot_time;
        let progress = (time_since_shot / shooting_system.shot_cooldown).min(1.0);
        
        let bar_width = 150.0;
        let bar_height = 8.0;
        let bar_x = info_x + 5.0;
        let bar_y = info_y + 100.0;
        
        draw_rectangle(bar_x, bar_y, bar_width, bar_height, DARKGRAY);
        draw_rectangle(bar_x, bar_y, bar_width * progress, bar_height, ORANGE);
        draw_rectangle_lines(bar_x, bar_y, bar_width, bar_height, 1.0, WHITE);
    }

    draw_text(&format!("FPS: {}", get_fps()), info_x + 5.0, info_y + 120.0, 14.0, WHITE);
}

pub fn render_controls_ui() {
    let controls_x = 10.0;
    let controls_y = screen_height() - 110.0;
    let controls_width = 260.0;
    let controls_height = 100.0;

    draw_rectangle(controls_x, controls_y, controls_width, controls_height, Color::from_rgba(0, 0, 0, 200));
    draw_rectangle_lines(controls_x, controls_y, controls_width, controls_height, 1.0, GREEN);

    let controls = [
        "WASD - Move around maze", "Arrow Keys - Turn/Look", "LEFT CLICK / SPACE - Shoot",
        "Watch minimap for shot trails!", "ESC - Exit game",
    ];

    for (i, control) in controls.iter().enumerate() {
        draw_text(control, controls_x + 5.0, controls_y + 15.0 + (i as f32 * 16.0), 13.0, LIGHTGRAY);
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

fn cast_ray(maze: &SimpleMaze, start_x: f32, start_y: f32, angle: f32) -> RayHit {
    let mut x = start_x;
    let mut y = start_y;
    let dx = angle.cos() * 0.02;
    let dy = angle.sin() * 0.02;
    let mut distance = 0.0;
    let mut wall_type = WallType::Vertical;

    while maze.is_valid_position(x, y) && distance < 20.0 {
        let prev_x = x;
        x += dx;
        y += dy;
        distance += 0.02;

        if !maze.is_valid_position(x, y) {
            if (x as i32) != (prev_x as i32) {
                wall_type = WallType::Vertical;
            } else {
                wall_type = WallType::Horizontal;
            }
            return RayHit { distance, wall_type, hit: true };
        }
    }

    RayHit { distance, wall_type, hit: false }
}

fn render_first_person_view(maze: &SimpleMaze, player: &LocalPlayer) {
    let fov = std::f32::consts::PI / 2.0;
    let num_rays = (screen_width() / 2.0) as i32;
    let ray_angle_step = fov / num_rays as f32;

    for y in 0..(screen_height() / 2.0) as i32 {
        let t = y as f32 / (screen_height() / 2.0);
        let color = Color::from_rgba(
            (30.0 * (1.0 - t)) as u8, (50.0 * (1.0 - t)) as u8, (80.0 * (1.0 - t)) as u8, 255,
        );
        draw_rectangle(0.0, y as f32, screen_width(), 1.0, color);
    }

    for y in (screen_height() / 2.0) as i32..screen_height() as i32 {
        draw_rectangle(0.0, y as f32, screen_width(), 1.0, Color::from_rgba(20, 20, 20, 255));
    }

    for i in 0..num_rays {
        let ray_angle = player.angle - fov / 2.0 + i as f32 * ray_angle_step;
        let ray_hit = cast_ray(maze, player.x, player.y, ray_angle);

        if ray_hit.hit {
            render_wall_column(i, num_rays, ray_hit);
        }
    }
}

fn render_wall_column(ray_index: i32, total_rays: i32, ray_hit: RayHit) {
    let screen_x = (ray_index as f32 / total_rays as f32) * screen_width();
    let column_width = screen_width() / total_rays as f32 + 1.0;

    let wall_height = (screen_height() * 0.6 / ray_hit.distance).min(screen_height() * 0.8);
    let wall_top = (screen_height() - wall_height) / 2.0;

    let base_brightness = (1.0 - (ray_hit.distance / 15.0)).max(0.3);
    let brightness = match ray_hit.wall_type {
        WallType::Vertical => base_brightness,
        WallType::Horizontal => base_brightness * 0.8,
    };

    let green_value = (brightness * 255.0) as u8;
    let top_color = Color::from_rgba(0, (green_value as f32 * 0.9) as u8, 0, 255);
    let mid_color = Color::from_rgba(0, green_value, 0, 255);
    let bottom_color = Color::from_rgba(0, (green_value as f32 * 0.7) as u8, 0, 255);

    let third = wall_height / 3.0;
    draw_rectangle(screen_x, wall_top, column_width, third, top_color);
    draw_rectangle(screen_x, wall_top + third, column_width, third, mid_color);
    draw_rectangle(screen_x, wall_top + 2.0 * third, column_width, third, bottom_color);

    if wall_height > 30.0 && ray_index % 4 == 0 {
        let texture_color = Color::from_rgba(0, (green_value as f32 * 0.6) as u8, 0, 80);
        draw_line(screen_x, wall_top, screen_x, wall_top + wall_height, 1.0, texture_color);
    }
}

pub async fn run_macroquad_game() {
    let mut game_state = GameState::Menu;
    let mut username = String::new();
    let mut server_ip = String::new();
    let mut cursor_pos = 0; // 0 for username, 1 for server_ip
    let mut connect_start_time: Option<f64> = None;
    let connection_status = Arc::new(Mutex::new(ConnectionStatus::Connecting));

    let maze = SimpleMaze::new();
    let mut player = LocalPlayer::new();
    let collision_system = CollisionSystem::new(1.0);
    let mut shooting_system = ShootingSystem::new();

    loop {
        match game_state {
            GameState::Menu => {
                clear_background(BLACK);

                // Draw menu UI
                render_menu(&username, &server_ip, cursor_pos);

                // Handle menu input
                if let Some(input_char) = get_char_pressed() {
                    if input_char.is_alphanumeric() || input_char == '_' || input_char == '.' {
                        if cursor_pos == 0 && username.len() < 20 {
                            username.push(input_char);
                        } else if cursor_pos == 1 && server_ip.len() < 50 {
                            server_ip.push(input_char);
                        }
                    }
                }

                if is_key_pressed(KeyCode::Backspace) {
                    if cursor_pos == 0 && !username.is_empty() {
                        username.pop();
                    } else if cursor_pos == 1 && !server_ip.is_empty() {
                        server_ip.pop();
                    }
                }

                if is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::Down) {
                    cursor_pos = (cursor_pos + 1) % 2;
                }

                if is_key_pressed(KeyCode::Up) {
                    cursor_pos = if cursor_pos == 0 { 1 } else { 0 };
                }

                if is_key_pressed(KeyCode::Enter) {
                    if !username.is_empty() && username.len() >= 3 {
                        // Move to connecting state and start real connection
                        game_state = GameState::Connecting;
                        connect_start_time = Some(get_time());

                        // Start connection in background thread
                        let final_server_ip = if server_ip.is_empty() {
                            "127.0.0.1".to_string()
                        } else {
                            server_ip.clone()
                        };

                        let username_clone = username.clone();
                        let status_clone = Arc::clone(&connection_status);

                        thread::spawn(move || {
                            let rt = tokio::runtime::Runtime::new().unwrap();
                            rt.block_on(async {
                                match attempt_connection(final_server_ip, username_clone).await {
                                    Ok(_) => {
                                        *status_clone.lock().unwrap() = ConnectionStatus::Connected;
                                    }
                                    Err(e) => {
                                        *status_clone.lock().unwrap() = ConnectionStatus::Failed(e.to_string());
                                    }
                                }
                            });
                        });
                    }
                }

                if is_key_pressed(KeyCode::Escape) {
                    break;
                }
            }

            GameState::Connecting => {
                clear_background(BLACK);

                // Check connection status
                let status = {
                    let guard = connection_status.lock().unwrap();
                    guard.clone()
                };

                match status {
                    ConnectionStatus::Connecting => {
                        render_connecting_screen(&username, &server_ip, "Connecting to server...");

                        // Timeout after 10 seconds
                        if let Some(start_time) = connect_start_time {
                            if get_time() - start_time > 10.0 {
                                *connection_status.lock().unwrap() = ConnectionStatus::Failed("Connection timeout".to_string());
                            }
                        }
                    }
                    ConnectionStatus::Connected => {
                        render_connecting_screen(&username, &server_ip, "Connected! Starting game...");

                        // Auto-transition to playing after showing success message
                        if let Some(start_time) = connect_start_time {
                            if get_time() - start_time > 1.0 {  // Show success for 1 second
                                game_state = GameState::Playing;
                                connect_start_time = None;
                            }
                        }
                    }
                    ConnectionStatus::Failed(error) => {
                        let error_msg = format!("Connection failed: {}", error);
                        render_connecting_screen(&username, &server_ip, &error_msg);

                        // Show error for 3 seconds, then go back to menu
                        if let Some(start_time) = connect_start_time {
                            if get_time() - start_time > 3.0 {
                                game_state = GameState::Menu;
                                connect_start_time = None;
                                *connection_status.lock().unwrap() = ConnectionStatus::Connecting; // Reset status
                            }
                        }
                    }
                }

                // Allow escape to go back
                if is_key_pressed(KeyCode::Escape) {
                    game_state = GameState::Menu;
                    connect_start_time = None;
                    *connection_status.lock().unwrap() = ConnectionStatus::Connecting; // Reset status
                }
            }

            GameState::Playing => {
                player.update_with_collision(&maze, &collision_system);

                if let Some(shot_result) = handle_shooting_input(&player, &mut shooting_system, &maze, &collision_system) {
                    println!("SHOT FIRED! Hit wall: {}, Distance: {:.1}", shot_result.hit_wall, shot_result.distance);
                }

                shooting_system.update();

                clear_background(BLACK);

                render_first_person_view(&maze, &player);

                render_crosshair(&shooting_system);

                render_minimap_with_shooting(&maze, &player, &shooting_system);

                render_playing_ui(&player, &shooting_system, &username);

                if is_key_pressed(KeyCode::Escape) {
                    game_state = GameState::Menu;
                }
            }
        }

        next_frame().await;
    }
}

fn render_menu(username: &str, server_ip: &str, cursor_pos: usize) {
    let center_x = screen_width() / 2.0;
    let center_y = screen_height() / 2.0;

    // Title
    draw_text("MULTIPLAYER FPS", center_x - 120.0, center_y - 120.0, 32.0, GREEN);

    // Username input
    let username_y = center_y - 40.0;
    draw_text("Username:", center_x - 200.0, username_y, 20.0, WHITE);

    let username_color = if cursor_pos == 0 { YELLOW } else { WHITE };
    let username_bg_color = if cursor_pos == 0 { Color::new(0.2, 0.2, 0.0, 1.0) } else { Color::new(0.1, 0.1, 0.1, 1.0) };

    draw_rectangle(center_x - 100.0, username_y - 25.0, 200.0, 30.0, username_bg_color);
    draw_rectangle_lines(center_x - 100.0, username_y - 25.0, 200.0, 30.0, 2.0, username_color);
    draw_text(username, center_x - 95.0, username_y, 20.0, username_color);

    // Server IP input
    let server_y = center_y + 20.0;
    draw_text("Server IP (empty for localhost):", center_x - 200.0, server_y, 20.0, WHITE);

    let server_color = if cursor_pos == 1 { YELLOW } else { WHITE };
    let server_bg_color = if cursor_pos == 1 { Color::new(0.2, 0.2, 0.0, 1.0) } else { Color::new(0.1, 0.1, 0.1, 1.0) };

    draw_rectangle(center_x - 100.0, server_y - 25.0, 200.0, 30.0, server_bg_color);
    draw_rectangle_lines(center_x - 100.0, server_y - 25.0, 200.0, 30.0, 2.0, server_color);
    let display_ip = if server_ip.is_empty() { "127.0.0.1" } else { server_ip };
    draw_text(display_ip, center_x - 95.0, server_y, 20.0, server_color);

    // Instructions
    draw_text("Press TAB to switch fields", center_x - 100.0, center_y + 80.0, 16.0, LIGHTGRAY);
    draw_text("Press ENTER to connect", center_x - 90.0, center_y + 100.0, 16.0, LIGHTGRAY);
    draw_text("Press ESC to exit", center_x - 70.0, center_y + 120.0, 16.0, LIGHTGRAY);

    // Validation message
    if !username.is_empty() && username.len() < 3 {
        draw_text("Username must be at least 3 characters", center_x - 150.0, center_y + 150.0, 16.0, RED);
    }
}

fn render_connecting_screen(username: &str, server_ip: &str, status_message: &str) {
    let center_x = screen_width() / 2.0;
    let center_y = screen_height() / 2.0;

    // Determine color based on message content
    let message_color = if status_message.contains("Connected") {
        GREEN
    } else if status_message.contains("failed") || status_message.contains("timeout") {
        RED
    } else {
        YELLOW
    };

    draw_text(status_message, center_x - 140.0, center_y - 40.0, 20.0, message_color);
    draw_text(&format!("Username: {}", username), center_x - 100.0, center_y, 16.0, WHITE);
    let display_ip = if server_ip.is_empty() { "127.0.0.1" } else { server_ip };
    draw_text(&format!("Server: {}:{}", display_ip, DEFAULT_PORT), center_x - 100.0, center_y + 20.0, 16.0, WHITE);

    // Animated dots only when connecting
    if status_message.contains("Connecting") {
        let time = get_time() as f32;
        let dots = match ((time * 2.0) as i32) % 4 {
            0 => "",
            1 => ".",
            2 => "..",
            _ => "...",
        };
        draw_text(&format!("Please wait{}", dots), center_x - 60.0, center_y + 50.0, 16.0, LIGHTGRAY);
    }

    draw_text("Press ESC to go back", center_x - 90.0, center_y + 80.0, 14.0, LIGHTGRAY);
}

fn render_playing_ui(player: &LocalPlayer, shooting_system: &ShootingSystem, username: &str) {
    let info_x = 10.0;
    let info_y = 10.0;
    let info_width = 260.0;
    let info_height = 160.0;

    draw_rectangle(info_x, info_y, info_width, info_height, Color::from_rgba(0, 0, 0, 200));
    draw_rectangle_lines(info_x, info_y, info_width, info_height, 2.0, GREEN);

    draw_text("MULTIPLAYER FPS", info_x + 5.0, info_y + 20.0, 16.0, GREEN);
    draw_text(&format!("Player: {}", username), info_x + 5.0, info_y + 40.0, 14.0, YELLOW);
    draw_text(&format!("Position: ({:.1}, {:.1})", player.x, player.y), info_x + 5.0, info_y + 60.0, 14.0, WHITE);

    let angle_degrees = player.angle.to_degrees();
    draw_text(&format!("Facing: {:.0}°", angle_degrees), info_x + 5.0, info_y + 80.0, 14.0, WHITE);

    let can_shoot = shooting_system.can_shoot();
    let status_text = if can_shoot { "READY TO FIRE" } else { "RELOADING..." };
    let status_color = if can_shoot { GREEN } else { ORANGE };

    draw_text(&format!("Weapon: {}", status_text), info_x + 5.0, info_y + 100.0, 14.0, status_color);

    if !can_shoot {
        let current_time = get_time() as f32;
        let time_since_shot = current_time - shooting_system.last_shot_time;
        let progress = (time_since_shot / shooting_system.shot_cooldown).min(1.0);

        let bar_width = 150.0;
        let bar_height = 8.0;
        let bar_x = info_x + 5.0;
        let bar_y = info_y + 120.0;

        draw_rectangle(bar_x, bar_y, bar_width, bar_height, DARKGRAY);
        draw_rectangle(bar_x, bar_y, bar_width * progress, bar_height, ORANGE);
        draw_rectangle_lines(bar_x, bar_y, bar_width, bar_height, 1.0, WHITE);
    }

    draw_text(&format!("FPS: {}", get_fps()), info_x + 5.0, info_y + 140.0, 14.0, WHITE);

    // Show connection status
    draw_text("Status: Connected", info_x + 150.0, info_y + 40.0, 12.0, GREEN);

    // Controls
    let controls_x = 10.0;
    let controls_y = screen_height() - 90.0;
    let controls_width = 260.0;
    let controls_height = 80.0;

    draw_rectangle(controls_x, controls_y, controls_width, controls_height, Color::from_rgba(0, 0, 0, 200));
    draw_rectangle_lines(controls_x, controls_y, controls_width, controls_height, 1.0, GREEN);

    let controls = [
        "WASD - Move", "Arrows - Turn", "CLICK/SPACE - Shoot", "ESC - Menu",
    ];

    for (i, control) in controls.iter().enumerate() {
        draw_text(control, controls_x + 5.0, controls_y + 15.0 + (i as f32 * 16.0), 13.0, LIGHTGRAY);
    }
}

// Simplified GameClient for connection testing
struct SimpleGameClient {
    socket: UdpSocket,
    server_addr: SocketAddr,
    username: String,
}

impl SimpleGameClient {
    async fn new(server_addr: SocketAddr, username: String) -> Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0").await?;

        Ok(Self {
            socket,
            server_addr,
            username,
        })
    }

    async fn connect(&mut self) -> Result<()> {
        println!("Connecting to server...");

        let message = ClientMessage::Connect {
            username: self.username.clone(),
        };

        self.send_message(&message).await?;

        // Wait for connection response with timeout
        let mut buf = [0u8; 1024];
        let timeout_duration = Duration::from_secs(5);

        let result = tokio::time::timeout(timeout_duration, self.socket.recv(&mut buf)).await;

        match result {
            Ok(Ok(size)) => {
                if let Ok(ServerMessage::Connected { player_id }) =
                    bincode::deserialize::<ServerMessage>(&buf[..size]) {
                    println!("Connected successfully as player {}", player_id);
                    return Ok(());
                }
            }
            Ok(Err(e)) => return Err(anyhow::anyhow!("Socket error: {}", e)),
            Err(_) => return Err(anyhow::anyhow!("Connection timeout")),
        }

        Err(anyhow::anyhow!("Failed to receive connection confirmation"))
    }

    async fn send_message(&self, message: &ClientMessage) -> Result<()> {
        let data = bincode::serialize(message)?;
        self.socket.send_to(&data, self.server_addr).await?;
        Ok(())
    }
}

async fn attempt_connection(server_ip: String, username: String) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server_addr: SocketAddr = format!("{}:{}", server_ip, DEFAULT_PORT).parse()?;

    println!("Attempting to connect to {} with username '{}'", server_addr, username);

    let mut client = SimpleGameClient::new(server_addr, username).await?;

    // Attempt connection
    client.connect().await?;

    println!("Successfully connected to server!");

    // Send disconnect message to clean up
    let disconnect_msg = ClientMessage::Disconnect;
    let _ = client.send_message(&disconnect_msg).await;

    Ok(())
}

