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
}

impl LocalPlayer {
    fn new() -> Self {
        Self {
            x: 2.0,
            y: 2.0,
            angle: 0.0,
            radius: 0.4,
            speed: 5.0,
        }
    }
    
    fn update(&mut self, maze: &SimpleMaze) {
        let dt = get_frame_time();
        let mut new_x = self.x;
        let mut new_y = self.y;
        
        // Handle WASD movement
        if is_key_down(KeyCode::W) {
            new_y -= self.speed * dt;
        }
        if is_key_down(KeyCode::S) {
            new_y += self.speed * dt;
        }
        if is_key_down(KeyCode::A) {
            new_x -= self.speed * dt;
        }
        if is_key_down(KeyCode::D) {
            new_x += self.speed * dt;
        }
        
        // Simple collision detection - check if new position is valid
        if maze.is_valid_position(new_x, self.y) {
            self.x = new_x;
        }
        if maze.is_valid_position(self.x, new_y) {
            self.y = new_y;
        }
        
        // Mouse aiming
        let (mouse_x, mouse_y) = mouse_position();
        let screen_center_x = screen_width() / 2.0;
        let screen_center_y = screen_height() / 2.0;
        self.angle = (mouse_y - screen_center_y).atan2(mouse_x - screen_center_x);
    }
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

pub async fn run_macroquad_game() {
    let maze = SimpleMaze::new();
    let mut player = LocalPlayer::new();
    let mut camera = Camera::new();
    let tile_size = 30.0;
    
    loop {
        // Update
        player.update(&maze);
        camera.follow(player.x, player.y);
        
        // Render
        clear_background(Color::from_hex(0x1a1a1a));
        
        // Draw maze
        render_maze(&maze, &camera, tile_size);
        
        // Draw player
        render_player(&player, &camera, tile_size);
        
        // Draw UI
        render_ui(&player);
        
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