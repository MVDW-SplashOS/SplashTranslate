//! The window on a display without anybody at it. With
//! `SPLASH_TRANSLATE_DATA=<dir with splash-translate/>` (Dutch to English and
//! back, Japanese to English) it translates too.

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use splash_translate_app::{gui, ui};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn settle(ms: u64) {
    until(ms, || false);
}

fn until(ms: u64, done: impl Fn() -> bool) -> bool {
    let ctx = glib::MainContext::default();
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        while ctx.iteration(false) {}
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    false
}

/// `SPLASH_SHOTS=<dir>`: keep pictures of the windows.
fn shot(w: &impl IsA<gtk::Widget>, name: &str) {
    if let Some(dir) = std::env::var_os("SPLASH_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        settle(400);
        w.queue_draw();
        assert!((0..40).any(|_| {
            settle(50);
            ui::screenshot(w, &path)
        }));
    }
}

/// Warnings and criticals from GTK fail the test.
fn strict() {
    glib::log_set_writer_func(|level, fields| {
        if matches!(level, glib::LogLevel::Critical | glib::LogLevel::Warning) {
            let msg = fields.iter().find(|f| f.key() == "MESSAGE").and_then(|f| f.value_str()).unwrap_or("").to_string();
            // the test display has no portals
            if !["portal", "Vulkan", "EGL", "a11y", "accessib", "dconf"].iter().any(|s| msg.contains(s)) {
                eprintln!("GTK complained: {msg}");
                std::process::abort();
            }
        }
        glib::LogWriterOutput::Handled
    });
}

fn act(w: &gui::Window, name: &str) {
    WidgetExt::activate_action(&w.window, name, None).unwrap_or_else(|_| panic!("no action {name}"));
}

fn text(v: &gtk::TextView) -> String {
    let b = v.buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).to_string()
}

fn page(w: &gui::Window) -> String {
    w.pages.visible_child_name().unwrap().to_string()
}

fn main() {
    strict();
    let home = std::env::temp_dir().join(format!("splash-translate-home-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config")).unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
    let models = std::env::var_os("SPLASH_TRANSLATE_DATA");
    std::env::set_var("XDG_DATA_HOME", models.clone().unwrap_or(home.join(".local/share").into()));
    adw::init().expect("a display");
    let app = adw::Application::builder().application_id("com.splashos.Translate.Test").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_startup(gui::startup);
    app.register(gio::Cancellable::NONE).unwrap();
    let w = gui::activate(&app);
    assert!(Rc::ptr_eq(&w, &gui::activate(&app)), "one window");
    settle(500);
    shot(&w.window, "empty");
    w.bar.choose("nl", "en");
    let sign = gio::File::for_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sign.png"));
    let write = |s: &str| w.source.buffer().set_text(s);
    if std::env::args().any(|a| a == "download") {
        downloading(&w);
    } else if models.is_none() {
        write("Waar is het station?");
        settle(700);
        assert!(!w.bar.ready() && text(&w.target).is_empty());
        shot(&w.window, "missing");
        w.open(&sign);
        assert!(until(5000, || page(&w) == "picture"));
        assert!(!w.bar.ready());
        act(&w, "win.close-picture");
        assert_eq!((page(&w).as_str(), text(&w.source).as_str()), ("text", "Waar is het station?"));
    } else {
        translating(&w, &sign);
    }
    write(&"a".repeat(20_001));
    settle(600);
    assert!(text(&w.target).is_empty());
    act(&w, "win.clear");
    settle(200);
    assert!(text(&w.source).is_empty());
    // not a picture
    w.open(&gio::File::for_path(file!()));
    settle(300);
    assert_eq!(page(&w), "text");
    w.window.destroy();
    settle(300);
    assert_eq!(Rc::strong_count(&w), 1, "let go");
    assert!(app.windows().is_empty());
    let _ = std::fs::remove_dir_all(home);
    println!("gui: passed{}", if models.is_some() { "" } else { ", without models" });
}

/// `gui download`: with the internet, 13 MB.
fn downloading(w: &Rc<gui::Window>) {
    // the list of languages first
    assert!(until(20000, || w.bar.translator.shelf.languages().len() > 30));
    w.bar.choose("el", "en");
    w.source.buffer().set_text("Καλημέρα, πού είναι ο σταθμός;");
    settle(500);
    assert!(!w.bar.ready());
    w.bar.download();
    settle(700);
    shot(&w.window, "downloading");
    assert!(until(60000, || w.bar.ready()));
    assert!(until(20000, || text(&w.target).to_lowercase().contains("station")), "{}", text(&w.target));
}

fn translating(w: &Rc<gui::Window>, sign: &gio::File) {
    let write = |s: &str| w.source.buffer().set_text(s);
    let says = |s: &str| text(&w.target).to_lowercase().contains(s);
    write("Waar is het station?\n\nIk wil graag twee koffie.");
    assert!(until(20000, || says("station")), "{}", text(&w.target));
    assert!(says("coffee") && says("\n\n"), "{}", text(&w.target));
    shot(&w.window, "text");
    act(w, "win.copy");
    let c = w.window.clipboard();
    let copied = glib::MainContext::default().block_on(c.read_text_future()).unwrap().unwrap();
    assert_eq!(copied, text(&w.target));

    // only the last of what is typed fast counts
    for s in ["De", "De hond", "De hond slaapt."] {
        write(s);
        settle(30);
    }
    assert!(until(20000, || says("dog")));
    settle(500);
    assert!(says("sleep"), "{}", text(&w.target));

    // which language is it?
    w.bar.choose("auto", "en");
    write("東京の天気は今日もとても良いです。");
    assert!(until(20000, || says("tokyo")), "{}", text(&w.target));
    shot(&w.window, "detected");
    // one that is not here
    write("Hyvää huomenta, mitä sinulle kuuluu tänään? Minulla on kaikki hyvin.");
    assert!(until(5000, || !w.bar.ready() && text(&w.target).is_empty()));
    shot(&w.window, "detected-missing");
    write("Het regent vandaag de hele dag.");
    assert!(until(20000, || says("rain")), "{}", text(&w.target));
    assert!(w.bar.ready());

    // a picture
    w.open(sign);
    assert!(until(20000, || !w.found.borrow().is_empty()));
    assert!(w.found.borrow().iter().any(|f| f.text.to_lowercase().contains("dog")), "{:?}", w.found.borrow());
    shot(&w.window, "picture");
    act(w, "win.as-text");
    assert_eq!(page(w), "text");
    assert!(text(&w.source).to_lowercase().contains("hond"));
    assert!(until(20000, || says("dog")));
    // pasted, and away again
    let t = gdk::Texture::from_file(sign).unwrap();
    c.set_texture(&t);
    act(w, "win.paste");
    assert!(until(20000, || page(w) == "picture" && !w.found.borrow().is_empty()));
    act(w, "win.close-picture");
    assert_eq!(page(w), "text");
    w.window.set_default_size(380, 640);
    settle(300);
    shot(&w.window, "narrow");

    let d = splash_translate_ui::manage(&w.bar, &w.window);
    settle(600);
    shot(&w.window, "languages");
    d.force_close();
    settle(400);
}
