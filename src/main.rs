use gtk::prelude::*;
use splash_translate_app::{gui, ui, APP_ID};

fn main() -> gtk::glib::ExitCode {
    let app = ui::application(APP_ID, gtk::gio::ApplicationFlags::HANDLES_OPEN);
    app.connect_startup(gui::startup);
    app.connect_activate(|app| drop(gui::activate(app)));
    app.connect_open(|app, files, _| {
        let w = gui::activate(app);
        if let Some(f) = files.first() {
            w.open(f);
        }
    });
    app.run()
}
