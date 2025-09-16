use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Connect { username: String },
    Move { position: Position, angle: f32 },
    Shoot { direction: f32 },
    Disconnect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Connected { player_id: u32 },
    GameStateUpdate(GameState),
    PlayerJoined { player: Player },
    PlayerLeft { player_id: u32 },
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub players: HashMap<u32, Player>,
    pub projectiles: Vec<Projectile>,
    pub level: u32,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u32,
    pub position: Position,
    pub velocity: Position,
    pub owner_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Maze {
    pub width: usize,
    pub height: usize,
    pub walls: Vec<Vec<bool>>,
    pub spawn_points: Vec<Position>,
}

impl Maze {
    pub fn new(width: usize, height: usize) -> Self {
        let walls = vec![vec![false; width]; height];
        let spawn_points = vec![
            Position { x: 1.0, y: 1.0 },
            Position { x: (width - 2) as f32, y: 1.0 },
            Position { x: 1.0, y: (height - 2) as f32 },
            Position { x: (width - 2) as f32, y: (height - 2) as f32 },
        ];
        Self { width, height, walls, spawn_points }
    }

    pub fn is_valid_position(&self, pos: &Position) -> bool {
        let x = pos.x as usize;
        let y = pos.y as usize;

        if x >= self.width || y >= self.height {
            return false;
        }

        !self.walls[y][x]
    }
}
