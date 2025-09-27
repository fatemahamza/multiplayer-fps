use multiplayer_fps_client::game::run_game;

#[macroquad::main("Multiplayer FPS - Macroquad Game")]
async fn main() {
    run_game().await;
}