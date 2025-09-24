use macroquad::prelude::*;

// Simple maze structure for rendering (doesn't need the full common lib yet)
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
            radius: 0.4,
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

        // Rotation with arrow keys or mouse
        if is_key_down(KeyCode::Left) {
            self.angle -= self.rot_speed * dt;
        }
        if is_key_down(KeyCode::Right) {
            self.angle += self.rot_speed * dt;
        }

        // Mouse look disabled for now - use arrow keys instead
        // Uncomment and modify below if you want mouse look:
        /*
        let (mouse_x, _mouse_y) = mouse_position();
        let screen_center_x = screen_width() / 2.0;
        let mouse_delta_x = mouse_x - screen_center_x;

        if mouse_delta_x.abs() > 1.0 {
            self.angle += mouse_delta_x * 0.001;
            // Would need to reset mouse position to center here
        }
        */

        // Simple collision detection - check if new position is valid
        if maze.is_valid_position(new_x, self.y) {
            self.x = new_x;
        }
        if maze.is_valid_position(self.x, new_y) {
            self.y = new_y;
        }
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
            // Determine wall orientation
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
    let fov = std::f32::consts::PI / 2.0; // 90 degrees
    let num_rays = (screen_width() / 2.0) as i32; // More rays for smoother walls
    let ray_angle_step = fov / num_rays as f32;

    // Sky gradient
    let sky_gradient = [
        (0.0, Color::from_rgba(0, 17, 34, 255)),  // Dark blue
        (0.5, Color::from_rgba(0, 0, 17, 255)),   // Darker blue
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

    // Calculate wall height based on distance
    let wall_height = (screen_height() * 0.6 / ray_hit.distance).min(screen_height() * 0.8);
    let wall_top = (screen_height() - wall_height) / 2.0;

    // Calculate brightness based on distance and wall type
    let base_brightness = (1.0 - (ray_hit.distance / 15.0)).max(0.3);
    let brightness = match ray_hit.wall_type {
        WallType::Vertical => base_brightness,
        WallType::Horizontal => base_brightness * 0.8,
    };

    let green_value = (brightness * 255.0) as u8;

    // Create gradient for more realistic effect
    let top_color = Color::from_rgba(0, (green_value as f32 * 0.9) as u8, 0, 255);
    let mid_color = Color::from_rgba(0, green_value, 0, 255);
    let bottom_color = Color::from_rgba(0, (green_value as f32 * 0.7) as u8, 0, 255);

    // Draw wall column with gradient effect
    let third = wall_height / 3.0;
    draw_rectangle(screen_x, wall_top, column_width, third, top_color);
    draw_rectangle(screen_x, wall_top + third, column_width, third, mid_color);
    draw_rectangle(screen_x, wall_top + 2.0 * third, column_width, third, bottom_color);

    // Add subtle texture lines
    if wall_height > 30.0 && ray_index % 4 == 0 {
        let texture_color = Color::from_rgba(0, (green_value as f32 * 0.6) as u8, 0, 80);
        draw_line(screen_x, wall_top, screen_x, wall_top + wall_height, 1.0, texture_color);
    }
}

fn render_minimap(maze: &SimpleMaze, player: &LocalPlayer) {
    let minimap_size = 150.0;
    let minimap_x = screen_width() - minimap_size - 10.0;
    let minimap_y = 10.0;

    // Draw minimap background
    draw_rectangle(minimap_x, minimap_y, minimap_size, minimap_size, Color::from_rgba(0, 0, 0, 200));
    draw_rectangle_lines(minimap_x, minimap_y, minimap_size, minimap_size, 2.0, GREEN);

    let cell_size = minimap_size / maze.width as f32;

    // Draw maze walls on minimap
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

    // Draw player on minimap
    let player_minimap_x = minimap_x + player.x * cell_size;
    let player_minimap_y = minimap_y + player.y * cell_size;

    draw_circle(player_minimap_x, player_minimap_y, 3.0, YELLOW);

    // Draw player direction
    let direction_length = 8.0;
    let end_x = player_minimap_x + player.angle.cos() * direction_length;
    let end_y = player_minimap_y + player.angle.sin() * direction_length;
    draw_line(player_minimap_x, player_minimap_y, end_x, end_y, 2.0, YELLOW);
}

pub async fn run_macroquad_game() {
    let maze = SimpleMaze::new();
    let mut player = LocalPlayer::new();
    
    loop {
        // Update
        player.update(&maze);

        // Render first-person view
        clear_background(BLACK);

        // Render first-person 2D view
        render_first_person_view(&maze, &player);

        // Render minimap
        render_minimap(&maze, &player);

        // Draw UI
        render_first_person_ui(&player);

        // Exit condition
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        next_frame().await;
    }
}

fn render_maze(maze: &SimpleMaze, camera: &Camera, tile_size: f32) {
    // Only render visible tiles for performance
    let tiles_per_screen_x = (screen_width() / tile_size) as i32 + 2;
    let tiles_per_screen_y = (screen_height() / tile_size) as i32 + 2;
    
    let start_x = (camera.x - tiles_per_screen_x as f32 / 2.0).max(0.0) as usize;
    let end_x = (camera.x + tiles_per_screen_x as f32 / 2.0).min(maze.width as f32) as usize;
    let start_y = (camera.y - tiles_per_screen_y as f32 / 2.0).max(0.0) as usize;
    let end_y = (camera.y + tiles_per_screen_y as f32 / 2.0).min(maze.height as f32) as usize;
    
    for y in start_y..end_y {
        for x in start_x..end_x {
            let (screen_x, screen_y) = camera.world_to_screen(x as f32, y as f32, tile_size);
            
            if maze.is_wall(x, y) {
                // Wall tile - make it look more interesting
                draw_rectangle(screen_x, screen_y, tile_size, tile_size, Color::from_hex(0x404040));
                // Add border for better visibility
                draw_rectangle_lines(screen_x, screen_y, tile_size, tile_size, 1.0, Color::from_hex(0x606060));
            } else {
                // Floor tile - subtle grid
                draw_rectangle_lines(screen_x, screen_y, tile_size, tile_size, 0.5, Color::from_hex(0x2a2a2a));
            }
        }
    }
}

fn render_player(player: &LocalPlayer, camera: &Camera, tile_size: f32) {
    let (screen_x, screen_y) = camera.world_to_screen(player.x, player.y, tile_size);
    let radius = player.radius * tile_size;
    
    // Player body
    draw_circle(screen_x, screen_y, radius, RED);
    
    // Player direction indicator
    let indicator_length = radius * 1.5;
    let end_x = screen_x + player.angle.cos() * indicator_length;
    let end_y = screen_y + player.angle.sin() * indicator_length;
    draw_line(screen_x, screen_y, end_x, end_y, 3.0, YELLOW);
    
    // Player border for better visibility
    draw_circle_lines(screen_x, screen_y, radius, 2.0, WHITE);
}

fn render_first_person_ui(player: &LocalPlayer) {
    // Info panel in top-left
    let info_x = 10.0;
    let info_y = 10.0;
    let info_width = 200.0;
    let info_height = 90.0;

    // Draw info background
    draw_rectangle(info_x, info_y, info_width, info_height, Color::from_rgba(0, 0, 0, 180));
    draw_rectangle_lines(info_x, info_y, info_width, info_height, 1.0, GREEN);

    // Title
    draw_text("First-Person 2D Maze", info_x + 5.0, info_y + 20.0, 16.0, GREEN);

    // Player position
    draw_text(
        &format!("Player: ({:.1}, {:.1})", player.x, player.y),
        info_x + 5.0,
        info_y + 40.0,
        14.0,
        WHITE,
    );

    // Player angle in degrees
    let angle_degrees = player.angle.to_degrees();
    draw_text(
        &format!("Angle: {:.0}°", angle_degrees),
        info_x + 5.0,
        info_y + 55.0,
        14.0,
        WHITE,
    );

    // FPS
    draw_text(&format!("FPS: {}", get_fps()), info_x + 5.0, info_y + 75.0, 14.0, WHITE);

    // Controls panel in bottom-left
    let controls_x = 10.0;
    let controls_y = screen_height() - 100.0;
    let controls_width = 200.0;
    let controls_height = 90.0;

    // Draw controls background
    draw_rectangle(controls_x, controls_y, controls_width, controls_height, Color::from_rgba(0, 0, 0, 180));
    draw_rectangle_lines(controls_x, controls_y, controls_width, controls_height, 1.0, GREEN);

    let controls = [
        "WASD - Move",
        "Arrow Keys / Mouse - Look",
        "Simple 2D sprites in 3D space",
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

fn render_ui(player: &LocalPlayer) {
    // FPS counter
    draw_text(&format!("FPS: {}", get_fps()), 10.0, 30.0, 20.0, WHITE);
    
    // Player position
    draw_text(
        &format!("Position: ({:.1}, {:.1})", player.x, player.y),
        10.0,
        55.0,
        20.0,
        WHITE,
    );
    
    // Player angle in degrees
    let angle_degrees = player.angle.to_degrees();
    draw_text(
        &format!("Angle: {:.1}°", angle_degrees),
        10.0,
        80.0,
        20.0,
        WHITE,
    );
    
    // Controls
    let controls = [
        "Controls:",
        "WASD - Move",
        "Mouse - Aim", 
        "ESC - Exit",
    ];
    
    for (i, control) in controls.iter().enumerate() {
        draw_text(
            control,
            10.0,
            screen_height() - 100.0 + (i as f32 * 20.0),
            16.0,
            LIGHTGRAY,
        );
    }
    
    // Crosshair
    let (mouse_x, mouse_y) = mouse_position();
    draw_line(mouse_x - 10.0, mouse_y, mouse_x + 10.0, mouse_y, 2.0, GREEN);
    draw_line(mouse_x, mouse_y - 10.0, mouse_x, mouse_y + 10.0, 2.0, GREEN);
}