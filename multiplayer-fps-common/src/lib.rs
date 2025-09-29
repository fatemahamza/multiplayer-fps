use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_PORT: u16 = 8080;
pub const PLAYER_RADIUS: f32 = 0.4;
pub const PROJECTILE_SPEED: f32 = 10.0;
pub const PROJECTILE_LIFETIME_MS: u64 = 2000;
pub const MAX_HEALTH: i32 = 100;
pub const PROJECTILE_DAMAGE: i32 = 25;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

impl Position {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance_to(&self, other: &Position) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn add(&self, other: &Position) -> Position {
        Position {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }

    pub fn multiply(&self, scalar: f32) -> Position {
        Position {
            x: self.x * scalar,
            y: self.y * scalar,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Connect {
        username: String,
    },
    Move {
        position: Position,
        angle: f32,
        timestamp: u64, // For lag compensation
        sequence: u32,  // For packet ordering
    },
    Shoot {
        direction: f32,
        timestamp: u64,
        sequence: u32,
    },
    Disconnect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Connected {
        player_id: u32,
        maze_difficulty: MazeDifficulty, // Add this
    },
    GameStateUpdate(GameState),
    PlayerJoined {
        player: Player,
    },
    PlayerLeft {
        player_id: u32,
    },
    ProjectileHit {
        projectile_id: u32,
        target_player_id: u32,
        damage: i32,
        new_health: i32,
    },
    PlayerDied {
        player_id: u32,
    },
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub players: HashMap<u32, Player>,
    pub projectiles: Vec<Projectile>,
    pub level: u32,
    pub timestamp: u64, // Server timestamp for lag compensation
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: u32,
    pub username: String,
    pub position: Position,
    pub angle: f32,
    pub health: i32,
    pub score: u32,
    pub is_alive: bool,
    pub last_update: u64, // For lag compensation
}

impl Player {
    pub fn new(id: u32, username: String, spawn_pos: Position) -> Self {
        Self {
            id,
            username,
            position: spawn_pos,
            angle: 0.0,
            health: MAX_HEALTH,
            score: 0,
            is_alive: true,
            last_update: current_time_ms(),
        }
    }

    pub fn take_damage(&mut self, damage: i32) {
        self.health = (self.health - damage).max(0);
        if self.health <= 0 {
            self.is_alive = false;
        }
    }

    pub fn respawn(&mut self, spawn_pos: Position) {
        self.position = spawn_pos;
        self.health = MAX_HEALTH;
        self.is_alive = true;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u32,
    pub position: Position,
    pub velocity: Position,
    pub owner_id: u32,
    pub created_at: u64,
    pub damage: i32,
}

impl Projectile {
    pub fn new(id: u32, start_pos: Position, direction: f32, owner_id: u32) -> Self {
        let velocity = Position {
            x: direction.cos() * PROJECTILE_SPEED,
            y: direction.sin() * PROJECTILE_SPEED,
        };

        Self {
            id,
            position: start_pos,
            velocity,
            owner_id,
            created_at: current_time_ms(),
            damage: PROJECTILE_DAMAGE,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.position.x += self.velocity.x * dt;
        self.position.y += self.velocity.y * dt;
    }

    pub fn is_expired(&self) -> bool {
        current_time_ms() - self.created_at > PROJECTILE_LIFETIME_MS
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MazeDifficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Maze {
    pub width: usize,
    pub height: usize,
    pub walls: Vec<Vec<bool>>,
    pub spawn_points: Vec<Position>,
    pub difficulty: MazeDifficulty,
}

impl Maze {
    pub fn new(width: usize, height: usize) -> Self {
        Self::generate(width, height, MazeDifficulty::Easy)
    }

    pub fn generate(width: usize, height: usize, difficulty: MazeDifficulty) -> Self {
        let mut walls = vec![vec![false; width]; height];
        let mut spawn_points = Vec::new();

        match difficulty {
            MazeDifficulty::Easy => {
                Self::generate_easy_maze(&mut walls, &mut spawn_points, width, height);
            }
            MazeDifficulty::Medium => {
                Self::generate_medium_maze(&mut walls, &mut spawn_points, width, height);
            }
            MazeDifficulty::Hard => {
                Self::generate_hard_maze(&mut walls, &mut spawn_points, width, height);
            }
        }

        Self {
            width,
            height,
            walls,
            spawn_points,
            difficulty,
        }
    }

    fn generate_easy_maze(
        walls: &mut Vec<Vec<bool>>,
        spawn_points: &mut Vec<Position>,
        width: usize,
        height: usize,
    ) {
        // Create border walls
        for x in 0..width {
            walls[0][x] = true;
            walls[height - 1][x] = true;
        }
        for y in 0..height {
            walls[y][0] = true;
            walls[y][width - 1] = true;
        }

        // Add some scattered walls for cover
        let wall_positions = [
            (5, 5),
            (15, 5),
            (5, 15),
            (15, 15),
            (10, 3),
            (10, 17),
            (3, 10),
            (17, 10),
        ];

        for &(x, y) in &wall_positions {
            if x < width && y < height {
                walls[y][x] = true;
            }
        }

        // Corner spawns
        spawn_points.extend([
            Position::new(2.0, 2.0),
            Position::new((width - 3) as f32, 2.0),
            Position::new(2.0, (height - 3) as f32),
            Position::new((width - 3) as f32, (height - 3) as f32),
        ]);
    }

    fn generate_medium_maze(
        walls: &mut Vec<Vec<bool>>,
        spawn_points: &mut Vec<Position>,
        width: usize,
        height: usize,
    ) {
        // Create border
        for x in 0..width {
            walls[0][x] = true;
            walls[height - 1][x] = true;
        }
        for y in 0..height {
            walls[y][0] = true;
            walls[y][width - 1] = true;
        }

        // Create rooms with corridors
        for y in (3..height - 3).step_by(4) {
            for x in (3..width - 3).step_by(6) {
                // Create small rooms
                for dy in 0..2 {
                    for dx in 0..2 {
                        if x + dx < width - 1 && y + dy < height - 1 {
                            walls[y + dy][x + dx] = true;
                        }
                    }
                }
            }
        }

        // Add center obstacles
        let center_x = width / 2;
        let center_y = height / 2;
        walls[center_y][center_x] = true;
        walls[center_y][center_x + 1] = true;
        walls[center_y + 1][center_x] = true;

        // Strategic spawn points
        spawn_points.extend([
            Position::new(2.0, 2.0),
            Position::new((width - 3) as f32, 2.0),
            Position::new(2.0, (height - 3) as f32),
            Position::new((width - 3) as f32, (height - 3) as f32),
            Position::new((width / 2) as f32, 2.0),
            Position::new(2.0, (height / 2) as f32),
        ]);
    }

    fn generate_hard_maze(
        walls: &mut Vec<Vec<bool>>,
        spawn_points: &mut Vec<Position>,
        width: usize,
        height: usize,
    ) {
        // Create border
        for x in 0..width {
            walls[0][x] = true;
            walls[height - 1][x] = true;
        }
        for y in 0..height {
            walls[y][0] = true;
            walls[y][width - 1] = true;
        }

        // Create complex maze structure
        for y in 2..height - 2 {
            for x in 2..width - 2 {
                // Create maze pattern
                if (x + y) % 3 == 0 && x % 2 == 0 {
                    walls[y][x] = true;
                }
                if x % 4 == 0 && y % 3 == 1 {
                    walls[y][x] = true;
                }
            }
        }

        // Ensure paths exist by clearing strategic corridors
        for y in (4..height - 4).step_by(6) {
            for x in 2..width - 2 {
                walls[y][x] = false;
            }
        }

        for x in (4..width - 4).step_by(6) {
            for y in 2..height - 2 {
                walls[y][x] = false;
            }
        }

        // Limited spawn points in hard mode
        spawn_points.extend([
            Position::new(2.0, 2.0),
            Position::new((width - 3) as f32, (height - 3) as f32),
            Position::new((width / 2) as f32, (height / 2) as f32 + 3.0),
            Position::new((width / 2) as f32 + 3.0, (height / 2) as f32),
        ]);
    }

    pub fn is_valid_position(&self, pos: &Position) -> bool {
        let x = pos.x as usize;
        let y = pos.y as usize;

        if x >= self.width || y >= self.height {
            return false;
        }

        !self.walls[y][x]
    }

    pub fn is_valid_position_with_radius(&self, pos: &Position, radius: f32) -> bool {
        // Check if a circular entity at position with given radius would collide
        let steps = 8; // Check 8 points around the circle
        for i in 0..steps {
            let angle = (i as f32) * 2.0 * std::f32::consts::PI / (steps as f32);
            let check_pos = Position {
                x: pos.x + angle.cos() * radius,
                y: pos.y + angle.sin() * radius,
            };
            if !self.is_valid_position(&check_pos) {
                return false;
            }
        }
        true
    }

    pub fn get_random_spawn_point(&self) -> Position {
        if self.spawn_points.is_empty() {
            Position::new(1.0, 1.0)
        } else {
            // Simple pseudo-random selection
            let index = (current_time_ms() % self.spawn_points.len() as u64) as usize;
            self.spawn_points[index].clone()
        }
    }
}

// Utility functions
pub fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

// Collision detection utilities
pub fn circle_intersects_circle(
    pos1: &Position,
    radius1: f32,
    pos2: &Position,
    radius2: f32,
) -> bool {
    pos1.distance_to(pos2) < (radius1 + radius2)
}

pub fn point_in_circle(point: &Position, circle_pos: &Position, radius: f32) -> bool {
    point.distance_to(circle_pos) <= radius
}
