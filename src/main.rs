mod format;
mod market;
mod skins;
mod state;
mod ui;

use gtk4::Application;
use gtk4::glib;
use gtk4::prelude::*;

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id("com.example.HamsterCombat4")
        .build();

    app.connect_startup(|_| ui::setup_css());

    app.connect_activate(|app| {
        let mut st = match state::load() {
            Ok(Some(s)) => s,
            Ok(None) => state::GameState::new(),
            Err(err) => {
                eprintln!("Could not load save ({err}). Starting a new game.");
                state::GameState::new()
            }
        };
        // Grant offline autoclicker income and refill energy.
        st.apply_offline(state::now_secs());

        let market = market::Market::new();
        ui::App::build(app, st, market);
    });

    app.run()
}
