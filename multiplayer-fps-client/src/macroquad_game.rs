use macroquad::prelude::*;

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
        let player_aabb = AABB::from_circle(new_pos.0, new_pos.1, radius);
        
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

struct SimpleMaze {
    width: usize,
    height: usize,
    walls: Vec<Vec<bool>>,
}

impl SimpleMaze {
    fn new() -> Self {
        let mut walls = vec![vec![false; 25]; 25];
        
        // Create border walls
        for x in 0..25 {
            walls[0][x] = true;
            walls[24][x] = true;
        }
        for y in 0..25 {
            walls[y][0] = true;
            walls[y][24] = true;
        }
        
        // Add some interior walls for testing
        for x in 5..20 {
            walls[5][x] = true;
            walls[19][x] = true;
        }
        for y in 5..20 {
            walls[y][5] = true;
            walls[y][19] = true;
        }
        
        // Add some scattered obstacles
        walls[10][10] = true;
        walls[10][11] = true;
        walls[11][10] = true;
        walls[15][15] = true;
        
        Self {
            width: 25,
            height: 25,
            walls,
        }
    }
    
    fn is_wall(&self, x: usize, y: usize) -> bool {
        if x >= self.width || y >= self.height {
            return true;
        }
        self.walls[y][x]
    }
    
    fn is_valid_position(&self, x: f32, y: f32) -> bool {
        let grid_x = x as usize;
        let grid_y = y as usize;
        !self.is_wall(grid_x, grid_y)
    }
}

// Player state for local movement
struct LocalPlayer {
    x: f32,
    y: f32,
    angle: f32,
    radius: f32,
    speed: f32,
    rot_speed: f32,
}

impl LocalPlayer {
    fn new() -> Self {
        Self {
            x: 2.0,
            y: 2.0,
            angle: 0.0,
            radius: 0.8,
            speed: 5.0,
            rot_speed: 3.0,
        }
    }
    
    fn update(&mut self, maze: &SimpleMaze) {
        let dt = get_frame_time();
        let mut new_x = self.x;
        let mut new_y = self.y;

        // First-person style movement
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

        // Rotation with arrow keys
        if is_key_down(KeyCode::Left) {
            self.angle -= self.rot_speed * dt;
        }
        if is_key_down(KeyCode::Right) {
            self.angle += self.rot_speed * dt;
        }

        // Simple collision detection - check if new position is valid
        if maze.is_valid_position(new_x, self.y) {
            self.x = new_x;
        }
        if maze.is_valid_position(self.x, new_y) {
            self.y = new_y;
        }
    }

    fn update_with_collision(&mut self, maze: &SimpleMaze, collision_system: &CollisionSystem) {
        let dt = get_frame_time();
        let old_x = self.x;
        let old_y = self.y;
        let mut new_x = self.x;
        let mut new_y = self.y;

        // Calculate intended movement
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

        // Handle rotation
        if is_key_down(KeyCode::Left) {
            self.angle -= self.rot_speed * dt;
        }
        if is_key_down(KeyCode::Right) {
            self.angle += self.rot_speed * dt;
        }

        // Apply collision detection with sliding
        let corrected_pos = collision_system.check_collision_with_sliding(
            maze,
            (old_x, old_y),
            (new_x, new_y),
            self.radius,
        );

        self.x = corrected_pos.0;
        self.y = corrected_pos.1;
    }
}

// Raycasting result for first-person rendering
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

// Camera for smooth following
struct Camera {
    x: f32,
    y: f32,
    target_x: f32,
    target_y: f32,
    smoothing: f32,
}

impl Camera {
    fn new() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            target_x: 0.0,
            target_y: 0.0,
            smoothing: 8.0,
        }
    }
    
    fn follow(&mut self, target_x: f32, target_y: f32) {
        self.target_x = target_x;
        self.target_y = target_y;
        
        let dt = get_frame_time();
        self.x += (self.target_x - self.x) * self.smoothing * dt;
        self.y += (self.target_y - self.y) * self.smoothing * dt;
    }
    
    fn world_to_screen(&self, world_x: f32, world_y: f32, tile_size: f32) -> (f32, f32) {
        let screen_x = (world_x - self.x) * tile_size + screen_width() / 2.0;
        let screen_y = (world_y - self.y) * tile_size + screen_height() / 2.0;
        (screen_x, screen_y)
    }
}

// Raycasting functions for first-person view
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

fn render_first_person_view(maze: &SimpleMaze, player: &LocalPlayer) {
    let fov = std::f32::consts::PI / 2.0;
    let num_rays = (screen_width() / 2.0) as i32;
    let ray_angle_step = fov / num_rays as f32;

    // Sky gradient
    let sky_gradient = [
        (0.0, Color::from_rgba(0, 17, 34, 255)),
        (0.5, Color::from_rgba(0, 0, 17, 255)),
    ];

    // Draw sky
    for y in 0..(screen_height() / 2.0) as i32 {
        let t = y as f32 / (screen_height() / 2.0);
        let color = Color::from_rgba(
            (sky_gradient[0].1.r as f32 * (1.0 - t) + sky_gradient[1].1.r as f32 * t) as u8,
            (sky_gradient[0].1.g as f32 * (1.0 - t) + sky_gradient[1].1.g as f32 * t) as u8,
            (sky_gradient[0].1.b as f32 * (1.0 - t) + sky_gradient[1].1.b as f32 * t) as u8,
            255,
        );
        draw_rectangle(0.0, y as f32, screen_width(), 1.0, color);
    }

    // Draw floor
    for y in (screen_height() / 2.0) as i32..screen_height() as i32 {
        draw_rectangle(0.0, y as f32, screen_width(), 1.0, Color::from_rgba(0, 0, 0, 255));
    }

    // Cast rays and render walls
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

fn render_minimap(maze: &SimpleMaze, player: &LocalPlayer) {
    let minimap_size = 150.0;
    let minimap_x = screen_width() - minimap_size - 10.0;
    let minimap_y = 10.0;

    draw_rectangle(minimap_x, minimap_y, minimap_size, minimap_size, Color::from_rgba(0, 0, 0, 200));
    draw_rectangle_lines(minimap_x, minimap_y, minimap_size, minimap_size, 2.0, GREEN);

    let cell_size = minimap_size / maze.width as f32;

    for y in 0..maze.height {
        for x in 0..maze.width {
            if maze.is_wall(x, y) {
                draw_rectangle(
                    minimap_x + x as f32 * cell_size,
                    minimap_y + y as f32 * cell_size,
                    cell_size,
                    cell_size,
                    GREEN,
                );
            }
        }
    }

    let player_minimap_x = minimap_x + player.x * cell_size;
    let player_minimap_y = minimap_y + player.y * cell_size;

    draw_circle(player_minimap_x, player_minimap_y, 3.0, YELLOW);

    let direction_length = 8.0;
    let end_x = player_minimap_x + player.angle.cos() * direction_length;
    let end_y = player_minimap_y + player.angle.sin() * direction_length;
    draw_line(player_minimap_x, player_minimap_y, end_x, end_y, 2.0, YELLOW);
}

pub async fn run_macroquad_game() {
    let maze = SimpleMaze::new();
    let mut player = LocalPlayer::new();
    let collision_system = CollisionSystem::new(1.0); // Create collision system
    
    loop {
        // Use improved collision detection
        player.update_with_collision(&maze, &collision_system);

        // Render first-person view
        clear_background(BLACK);

        render_first_person_view(&maze, &player);
        render_minimap(&maze, &player);
        render_first_person_ui(&player);

        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        next_frame().await;
    }
}

fn render_first_person_ui(player: &LocalPlayer) {
    let info_x = 10.0;
    let info_y = 10.0;
    let info_width = 200.0;
    let info_height = 110.0;

    draw_rectangle(info_x, info_y, info_width, info_height, Color::from_rgba(0, 0, 0, 180));
    draw_rectangle_lines(info_x, info_y, info_width, info_height, 1.0, GREEN);

    draw_text("First-Person 2D Maze", info_x + 5.0, info_y + 20.0, 16.0, GREEN);
    draw_text("WITH COLLISION SLIDING", info_x + 5.0, info_y + 35.0, 14.0, YELLOW);

    draw_text(
        &format!("Player: ({:.1}, {:.1})", player.x, player.y),
        info_x + 5.0,
        info_y + 55.0,
        14.0,
        WHITE,
    );

    let angle_degrees = player.angle.to_degrees();
    draw_text(
        &format!("Angle: {:.0}°", angle_degrees),
        info_x + 5.0,
        info_y + 70.0,
        14.0,
        WHITE,
    );

    draw_text(&format!("FPS: {}", get_fps()), info_x + 5.0, info_y + 90.0, 14.0, WHITE);

    let controls_x = 10.0;
    let controls_y = screen_height() - 120.0;
    let controls_width = 200.0;
    let controls_height = 110.0;

    draw_rectangle(controls_x, controls_y, controls_width, controls_height, Color::from_rgba(0, 0, 0, 180));
    draw_rectangle_lines(controls_x, controls_y, controls_width, controls_height, 1.0, GREEN);

    let controls = [
        "WASD - Move",
        "Arrow Keys - Look",
        "Now with wall sliding!",
        "Try moving into walls",
        "ESC - Exit",
    ];

    for (i, control) in controls.iter().enumerate() {
        draw_text(
            control,
            controls_x + 5.0,
            controls_y + 20.0 + (i as f32 * 18.0),
            14.0,
            LIGHTGRAY,
        );
    }
}