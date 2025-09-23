use multiplayer_fps_client::macroquad_game;

#[macroquad::main("Multiplayer FPS - Macroquad Game")]
async fn main() {
    macroquad_game::run_macroquad_game().await;
}