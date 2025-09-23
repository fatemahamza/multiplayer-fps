use macroquad::prelude::*;


pub async fn run_macroquad_game() {
    loop {
        clear_background(LIGHTGRAY);

        // Draw a simple rectangle
        draw_rectangle(screen_width() / 2.0 - 50.0, screen_height() / 2.0 - 50.0, 100.0, 100.0, RED);

        // Draw some text
        draw_text("Hello Macroquad!", 20.0, 20.0, 30.0, DARKGRAY);
        draw_text("Press ESC to exit", 20.0, 50.0, 20.0, DARKGRAY);

        // Exit on ESC
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        next_frame().await;
    }
}