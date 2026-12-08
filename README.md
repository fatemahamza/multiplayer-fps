# Multiplayer FPS — Maze Wars in Rust

A multiplayer first-person maze shooter inspired by the classic **Maze Wars**, built in Rust with a client–server architecture over UDP.

## Features

- **Client–server over UDP** — a central server keeps the game state; clients connect from any machine by IP
- **10+ players** per server, with a lobby (minimum 2 players, 10-second countdown)
- **Last player standing** — one-hit elimination
- **3 maze difficulties** (Easy, Medium, Hard), each harder with more dead ends
- **Raycast 3D view** of walls and other players, in the style of the original game
- **Mini map** showing your position and the whole maze
- **FPS counter** on screen; the game targets 50+ fps
- **Lag compensation** on the server using player position history

## Tech stack

Rust · Tokio · UDP sockets · Macroquad (rendering) · Serde + Bincode (network messages)

## Getting started

Requires Rust.

```bash
# Start the server (default port 8080)
cargo run -p multiplayer-fps-server

# Start a client (same or another machine)
cargo run -p multiplayer-fps-client
```

The client opens a menu where you enter the server address (e.g. `192.168.1.34:8080`) and a username, then joins the lobby.

## Controls

| Key | Action |
|---|---|
| W / S | Move forward / back |
| A / D | Strafe left / right |
| ← / → | Turn |
| Space or left click | Shoot |
| Esc | Leave lobby / game |

## Project structure

```
├── multiplayer-fps-server/   # UDP game server, game state, lobby, lag compensation
├── multiplayer-fps-client/   # rendering, input, UI, networking
└── multiplayer-fps-common/   # shared types, messages, maze generation
```

## Team

Built at [Reboot01](https://reboot01.com) by **Fatema Hamza**, **Zainab Madan** and **Haneen Budalama**.
