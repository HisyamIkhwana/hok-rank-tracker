#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod assets;
mod hotkeys;
mod model;
mod server;
mod ui;

use std::sync::{Arc, RwLock};

use gpui::App;
use gpui_platform::application;

use model::load_state;

fn main() {
    let shared = Arc::new(RwLock::new(load_state()));

    server::start(shared.clone());
    hotkeys::start(shared.clone());

    application().run(move |cx: &mut App| {
        ui::open_window(cx, shared.clone());
    });
}
