use macroquad::prelude::*;
use multiplayer_fps_common::Player;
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

    pub fn try_shoot(&mut self, player: &PlayerSystem) -> Option<ShotResult> {
        if !self.can_shoot() {
            return None;
        }

        let current_time = get_time() as f32;
        self.last_shot_time = current_time;

        let shot_direction = player.angle;
        let max_end_x = player.x + shot_direction.cos() * self.max_shot_distance;
        let max_end_y = player.y + shot_direction.sin() * self.max_shot_distance;

        let hit_result = self.raycast((player.x, player.y), (max_end_x, max_end_y));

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

    fn raycast(&self, start: (f32, f32), end: (f32, f32)) -> Option<(f32, f32)> {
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

            if grid_x >= 25 || grid_y >= 25 || SimpleMaze::is_wall_static(grid_x, grid_y) {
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
        }
    }

    pub fn update(&mut self) {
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

        let corrected_pos = self.check_collision_with_sliding((old_x, old_y), (new_x, new_y));
        self.x = corrected_pos.0;
        self.y = corrected_pos.1;
    }

    fn check_collision_with_sliding(&self, old_pos: (f32, f32), new_pos: (f32, f32)) -> (f32, f32) {
        let min_grid_x = ((new_pos.0 - self.radius).floor() as i32).max(0) as usize;
        let max_grid_x = ((new_pos.0 + self.radius).ceil() as i32).min(24) as usize;
        let min_grid_y = ((new_pos.1 - self.radius).floor() as i32).max(0) as usize;
        let max_grid_y = ((new_pos.1 + self.radius).ceil() as i32).min(24) as usize;

        let mut corrected_x = new_pos.0;
        let mut corrected_y = new_pos.1;
        let mut any_collision = false;

        for grid_y in min_grid_y..=max_grid_y {
            for grid_x in min_grid_x..=max_grid_x {
                if SimpleMaze::is_wall_static(grid_x, grid_y) {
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
            let (slide_x, slide_y) =
                self.calculate_sliding_movement(old_pos, (corrected_x, corrected_y), new_pos);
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
    ) -> (f32, f32) {
        let x_only_pos = (intended_pos.0, old_pos.1);
        if !self.has_collision(x_only_pos) {
            return x_only_pos;
        }

        let y_only_pos = (old_pos.0, intended_pos.1);
        if !self.has_collision(y_only_pos) {
            return y_only_pos;
        }

        corrected_pos
    }

    fn has_collision(&self, pos: (f32, f32)) -> bool {
        let grid_x = pos.0 as usize;
        let grid_y = pos.1 as usize;

        if grid_x >= 25 || grid_y >= 25 {
            return true;
        }

        SimpleMaze::is_wall_static(grid_x, grid_y)
    }
}

pub struct SimpleMaze;

impl SimpleMaze {
    pub fn is_wall_static(x: usize, y: usize) -> bool {
        // Border walls
        if x == 0 || x == 24 || y == 0 || y == 24 {
            return true;
        }

        // Inner walls
        if (x >= 5 && x < 20 && (y == 5 || y == 19)) || (y >= 5 && y < 20 && (x == 5 || x == 19)) {
            return true;
        }

        // Specific wall blocks
        if (x == 10 && y == 10)
            || (x == 10 && y == 11)
            || (x == 11 && y == 10)
            || (x == 15 && y == 15)
        {
            return true;
        }

        false
    }

    pub fn render_first_person_view(&self, player: &PlayerSystem, other_players: &HashMap<u32, Player>) {
        let fov = std::f32::consts::PI / 2.0;
        let num_rays = (screen_width() / 2.0) as i32;
        let ray_angle_step = fov / num_rays as f32;

        // Draw sky and floor
        for y in 0..(screen_height() / 2.0) as i32 {
            let t = y as f32 / (screen_height() / 2.0);
            let color = Color::from_rgba(
                (30.0 * (1.0 - t)) as u8,
                (50.0 * (1.0 - t)) as u8,
                (80.0 * (1.0 - t)) as u8,
                255,
            );
            draw_rectangle(0.0, y as f32, screen_width(), 1.0, color);
        }

        for y in (screen_height() / 2.0) as i32..screen_height() as i32 {
            draw_rectangle(
                0.0,
                y as f32,
                screen_width(),
                1.0,
                Color::from_rgba(20, 20, 20, 255),
            );
        }

        // Cast rays
        for i in 0..num_rays {
            let ray_angle = player.angle - fov / 2.0 + i as f32 * ray_angle_step;
            let ray_hit = self.cast_ray(player.x, player.y, ray_angle);

            if ray_hit.hit {
                self.render_wall_column(i, num_rays, ray_hit);
            }
        }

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

            if grid_x >= 25 || grid_y >= 25 || Self::is_wall_static(grid_x, grid_y) {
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
        for (_, other_player) in other_players {
            let dx = other_player.position.x - player.x;
            let dy = other_player.position.y - player.y;
            let distance = (dx * dx + dy * dy).sqrt();

            if distance > 15.0 {
                continue; // Too far away
            }

            // Calculate angle relative to player's view
            let angle_to_player = dy.atan2(dx);
            let relative_angle = angle_to_player - player.angle;

            // Normalize angle to [-PI, PI]
            let mut normalized_angle = relative_angle;
            while normalized_angle > std::f32::consts::PI {
                normalized_angle -= 2.0 * std::f32::consts::PI;
            }
            while normalized_angle < -std::f32::consts::PI {
                normalized_angle += 2.0 * std::f32::consts::PI;
            }

            // Check if player is within field of view
            if normalized_angle.abs() <= fov / 2.0 {
                // Calculate screen position
                let screen_x = (normalized_angle / fov + 0.5) * screen_width();
                let screen_y = screen_height() / 2.0;

                // Calculate size based on distance
                let sprite_size = (50.0 / distance).min(150.0).max(35.0);

                // Calculate brightness
                let brightness = (1.0 - (distance / 15.0)).max(0.3);
                let red_value = (brightness * 255.0) as u8;
                let color = Color::from_rgba(red_value, 0, 0, 255);

                // Draw the player as a circle
                draw_circle(screen_x, screen_y, sprite_size, color);
            }
        }
    }

    fn render_wall_column(&self, ray_index: i32, total_rays: i32, ray_hit: RayHit) {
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
        let color = Color::from_rgba(0, green_value, 0, 255);

        draw_rectangle(screen_x, wall_top, column_width, wall_height, color);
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

// Main systems container
pub struct Systems {
    pub player: PlayerSystem,
    pub shooting: ShootingSystem,
    pub maze: SimpleMaze,
    pub other_players: HashMap<u32, Player>,
}

impl Systems {
    pub fn new() -> Self {
        Self {
            player: PlayerSystem::new(),
            shooting: ShootingSystem::new(),
            maze: SimpleMaze,
            other_players: HashMap::new(),
        }
    }

    pub fn update(&mut self) {
        self.player.update();

        // Handle shooting input
        if is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Space) {
            if let Some(shot_result) = self.shooting.try_shoot(&self.player) {
                println!("Shot fired! Distance: {:.1}", shot_result.distance);
            }
        }

        self.shooting.update();
    }

    pub fn render_first_person_view(&self) {
        self.maze.render_first_person_view(&self.player, &self.other_players);
    }
}
