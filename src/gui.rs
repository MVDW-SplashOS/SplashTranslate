//! The window: what it says on one side, what it means on the other.

use crate::picture::Picture;
use crate::{ui, APP_ID};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use splash_translate_ui::translate::{langs, ocr, Found, Translator};
use splash_translate_ui::{label, manage, Bar, AUTO, STYLE};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub fn startup(app: &adw::Application) {
    ui::style(&[STYLE, include_str!("style.css")].concat());
    ui::about!(app, APP_ID, "Translate");
    let a = app.clone();
    ui::action(app, app, "app", "quit", &["<Control>q"], move || a.windows().iter().for_each(|w| w.close()));
    app.set_accels_for_action("window.close", &["<Control>w"]);
}

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

pub fn activate(app: &adw::Application) -> Rc<Window> {
    let w = WINDOW.with_borrow(|w| w.clone()).unwrap_or_else(|| {
        let w = Window::new(app);
        WINDOW.set(Some(w.clone()));
        // not `destroy`: that waits for us to let go
        app.connect_window_removed(|_, gone| {
            if WINDOW.with_borrow(|w| w.as_ref().is_some_and(|w| w.window.upcast_ref::<gtk::Window>() == gone)) {
                WINDOW.take();
            }
        });
        w
    });
    w.window.present();
    w
}

pub struct Window {
    pub window: adw::ApplicationWindow,
    pub bar: Rc<Bar>,
    pub source: gtk::TextView,
    pub target: gtk::TextView,
    pub pages: gtk::Stack,
    pub picture: Picture,
    /// what was found in the picture
    pub found: RefCell<Vec<Found>>,
    app: adw::Application,
    hint: gtk::Label,
    says: gtk::Label,
    status: gtk::Label,
    spinner: gtk::Spinner,
    copy: gtk::Button,
    clear: gtk::Button,
    toasts: adw::ToastOverlay,
    texture: RefCell<Option<gdk::Texture>>,
    /// raised when what is being done is not wanted any more
    turn: Cell<u32>,
    wait: RefCell<Option<glib::SourceId>>,
}

/// More than this is a book.
const MOST: i32 = 20_000;

fn text_of(v: &gtk::TextView) -> String {
    let b = v.buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).to_string()
}

fn pane(view: &gtk::TextView, over: Option<&gtk::Label>, foot: &gtk::Box) -> gtk::Box {
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(view).build();
    let top = gtk::Overlay::builder().child(&scroll).build();
    if let Some(l) = over {
        top.add_overlay(l);
    }
    foot.add_css_class("foot");
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["pane"]).overflow(gtk::Overflow::Hidden).hexpand(true).vexpand(true).build();
    b.append(&top);
    b.append(foot);
    b
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Window> {
        let bar = Bar::new(Arc::new(Translator::default()), false);
        let view = |editable: bool, name: &str| {
            let v = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).top_margin(16).bottom_margin(16).left_margin(16).right_margin(16).editable(editable).cursor_visible(editable).accepts_tab(false).build();
            v.update_property(&[gtk::accessible::Property::Label(name)]);
            v
        };
        let (source, target) = (view(true, "Text"), view(false, "Translation"));
        let hint = gtk::Label::builder().label("Type or paste text, or drop a picture here").wrap(true).xalign(0.0).yalign(0.0).halign(gtk::Align::Start).valign(gtk::Align::Start).margin_top(16).margin_start(16).margin_end(16).can_target(false).css_classes(["hint"]).build();
        let flat = |icon: &str, tip: &str, action: &str| gtk::Button::builder().icon_name(icon).tooltip_text(tip).action_name(action).css_classes(["flat", "circular"]).build();
        let foot = |l: &gtk::Label, all: &[&gtk::Widget]| {
            let b = gtk::Box::builder().spacing(4).build();
            l.set_hexpand(true);
            l.set_xalign(0.0);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.add_css_class("dim-label");
            b.append(l);
            all.iter().for_each(|w| b.append(*w));
            b
        };
        let (says, status) = (gtk::Label::new(None), gtk::Label::new(None));
        let clear = flat("edit-clear-symbolic", "Clear", "win.clear");
        let left = pane(&source, Some(&hint), &foot(&says, &[flat("edit-paste-symbolic", "Paste", "win.paste").upcast_ref(), clear.upcast_ref()]));
        let copy = flat("edit-copy-symbolic", "Copy the Translation", "win.copy");
        let spinner = gtk::Spinner::new();
        let right = pane(&target, None, &foot(&status, &[spinner.upcast_ref(), copy.upcast_ref()]));
        let both = gtk::Box::builder().spacing(12).homogeneous(true).build();
        both.append(&left);
        both.append(&right);

        let picture = Picture::default();
        let original = gtk::ToggleButton::builder().label("Original").tooltip_text("Without the Translations").build();
        let p = picture.clone();
        original.connect_toggled(move |b| p.set_original(b.is_active()));
        let pill = |l: &str, a: &str| gtk::Button::builder().label(l).action_name(a).build();
        let under = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
        under.append(&original);
        under.append(&pill("As Text", "win.as-text"));
        under.append(&pill("Close", "win.close-picture"));
        let with_picture = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        with_picture.append(&picture);
        with_picture.append(&under);
        let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).vexpand(true).build();
        pages.add_named(&both, Some("text"));
        pages.add_named(&with_picture, Some("picture"));

        let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_start(12).margin_end(12).margin_bottom(12).margin_top(6).build();
        all.append(&bar.widget);
        all.append(&pages);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&all));

        let menu = gio::Menu::new();
        menu.append(Some("_Languages"), Some("win.languages"));
        menu.append(Some("_About Translate"), Some("app.about"));
        let header = adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("Translate", "")).build();
        header.pack_start(&gtk::Button::builder().icon_name("image-x-generic-symbolic").tooltip_text("Translate a Picture").action_name("win.open").build());
        header.pack_start(&gtk::Button::builder().icon_name("camera-photo-symbolic").tooltip_text("Translate with the Camera").action_name("win.camera").build());
        header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).tooltip_text("Main Menu").primary(true).build());
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&toasts));
        let window = adw::ApplicationWindow::builder().application(app).title("Translate").default_width(920).default_height(560).width_request(360).height_request(360).content(&view).build();
        // on a narrow window under each other
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 640px").unwrap());
        narrow.add_setter(&both, "orientation", Some(&gtk::Orientation::Vertical.to_value()));
        window.add_breakpoint(narrow);

        let w = Rc::new(Window {
            window, bar, source, target, pages, picture, app: app.clone(), hint, says, status, spinner, copy, clear, toasts,
            found: RefCell::default(), texture: RefCell::default(), turn: Cell::new(0), wait: RefCell::default(),
        });
        w.actions();
        let weak = Rc::downgrade(&w);
        w.source.buffer().connect_changed(move |_| {
            if let Some(w) = weak.upgrade() {
                w.typed();
            }
        });
        let weak = Rc::downgrade(&w);
        w.bar.connect_changed(move || {
            if let Some(w) = weak.upgrade() {
                w.again();
            }
        });
        w.drops(&all);
        w.typed();
        w.source.grab_focus();
        w
    }

    fn actions(self: &Rc<Self>) {
        let on = |name: &str, keys: &[&str], f: fn(&Rc<Window>)| {
            let weak = Rc::downgrade(self);
            ui::action(&self.app, &self.window, "win", name, keys, move || {
                if let Some(w) = weak.upgrade() {
                    f(&w);
                }
            });
        };
        on("clear", &[], |w| {
            w.source.buffer().set_text("");
            w.source.grab_focus();
        });
        on("paste", &["<Control><Shift>v"], |w| w.paste());
        on("copy", &["<Control><Shift>c"], |w| {
            w.window.clipboard().set_text(&text_of(&w.target));
            w.say("Copied");
        });
        on("open", &["<Control>o"], |w| w.choose());
        on("camera", &[], |w| {
            if let Err(e) = gio::Subprocess::newv(&["splash-camera".as_ref(), "--translate".as_ref()], gio::SubprocessFlags::NONE) {
                w.say(&format!("The Camera did not start: {}", e.message()));
            }
        });
        on("languages", &[], |w| {
            manage(&w.bar, &w.window);
        });
        on("close-picture", &["Escape"], |w| w.close_picture());
        on("as-text", &[], |w| {
            let all = w.found.borrow();
            let text = all.iter().map(|f| f.block.text.as_str()).collect::<Vec<_>>().join("\n");
            drop(all);
            w.close_picture();
            w.source.buffer().set_text(&text);
        });
        self.window.action_set_enabled("win.as-text", false);
    }

    fn say(&self, what: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(what).use_markup(false).build());
    }

    // ---- text ----

    fn typed(self: &Rc<Self>) {
        let b = self.source.buffer();
        let empty = b.char_count() == 0;
        self.hint.set_visible(empty);
        self.clear.set_visible(!empty);
        if let Some(id) = self.wait.take() {
            id.remove();
        }
        if self.pages.visible_child_name().as_deref() == Some("picture") {
            return;
        }
        if empty {
            return self.translate();
        }
        // not after every letter
        let weak = Rc::downgrade(self);
        self.wait.replace(Some(glib::timeout_add_local_once(Duration::from_millis(250), move || {
            if let Some(w) = weak.upgrade() {
                w.wait.take();
                w.translate();
            }
        })));
    }

    fn done(&self, text: &str, status: &str) {
        self.target.buffer().set_text(text);
        self.status.set_label(status);
        self.spinner.set_spinning(false);
        self.copy.set_sensitive(!text.is_empty());
    }

    fn translate(self: &Rc<Self>) {
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        let text = text_of(&self.source);
        let (from, to) = self.bar.languages();
        if text.trim().is_empty() {
            self.says.set_label("");
            self.bar.set_detected(None);
            return self.done("", "");
        }
        if self.source.buffer().char_count() > MOST {
            self.says.set_label("");
            return self.done("", "This is too long: at most 20,000 letters at once");
        }
        self.spinner.set_spinning(true);
        let (t, weak) = (self.bar.translator.clone(), Rc::downgrade(self));
        glib::spawn_future_local(async move {
            let (t2, text2) = (t.clone(), text.clone());
            let auto = from == AUTO;
            let from = if auto { gio::spawn_blocking(move || t2.detect(&text2)).await.ok().flatten().map(String::from) } else { Some(from) };
            let Some(w) = weak.upgrade().filter(|w| w.turn.get() == turn) else { return };
            let Some(from) = from else {
                w.says.set_label("");
                return w.done("", "Choose the language: this is too little to tell");
            };
            let code = langs::LANGUAGES.iter().find(|l| l.0 == from).map(|l| l.0);
            w.says.set_label(&if auto { format!("{} detected", langs::name(&from)) } else { String::new() });
            w.bar.set_detected(code.filter(|_| auto && from != to));
            if !t.shelf.missing(&from, &to).is_empty() {
                return w.done("", "");
            }
            let (f, to2) = (from.clone(), to.clone());
            let r = gio::spawn_blocking(move || t.translate(&f, &to2, &text)).await.unwrap_or_else(|_| Err("That did not work".into()));
            if w.turn.get() == turn {
                match r {
                    Ok(s) => w.done(&s, if from == to { "It is in this language already" } else { "" }),
                    Err(e) => w.done("", &e),
                }
            }
        });
    }

    fn again(self: &Rc<Self>) {
        if self.pages.visible_child_name().as_deref() == Some("picture") {
            self.look();
        } else {
            self.translate();
        }
    }

    // ---- pictures ----

    fn drops(self: &Rc<Self>, on: &gtk::Box) {
        let d = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
        d.set_types(&[gdk::FileList::static_type(), gdk::Texture::static_type()]);
        let (a, b) = (on.clone(), on.clone());
        d.connect_enter(move |_, _, _| {
            a.add_css_class("drop-here");
            gdk::DragAction::COPY
        });
        d.connect_leave(move |_| b.remove_css_class("drop-here"));
        let (weak, on2) = (Rc::downgrade(self), on.clone());
        d.connect_drop(move |_, v, _, _| {
            on2.remove_css_class("drop-here");
            let Some(w) = weak.upgrade() else { return false };
            if let Ok(t) = v.get::<gdk::Texture>() {
                w.show(t);
            } else if let Some(f) = v.get::<gdk::FileList>().ok().and_then(|l| l.files().into_iter().next()) {
                w.open(&f);
            } else {
                return false;
            }
            true
        });
        d.set_propagation_phase(gtk::PropagationPhase::Capture);
        on.add_controller(d);
    }

    fn paste(self: &Rc<Self>) {
        let c = self.window.clipboard();
        let (weak, c2) = (Rc::downgrade(self), c.clone());
        let picture = c.formats().contains_type(gdk::Texture::static_type());
        glib::spawn_future_local(async move {
            if picture {
                if let (Ok(Some(t)), Some(w)) = (c2.read_texture_future().await, weak.upgrade()) {
                    w.show(t);
                }
            } else if let (Ok(Some(t)), Some(w)) = (c2.read_text_future().await, weak.upgrade()) {
                w.close_picture();
                w.source.buffer().set_text(&t);
            }
        });
    }

    fn choose(self: &Rc<Self>) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Pictures"));
        for m in ["image/png", "image/jpeg", "image/tiff"] {
            filter.add_mime_type(m);
        }
        let d = gtk::FileDialog::builder().title("Translate a Picture").default_filter(&filter).build();
        let weak = Rc::downgrade(self);
        d.open(Some(&self.window), gio::Cancellable::NONE, move |r| {
            if let (Ok(f), Some(w)) = (r, weak.upgrade()) {
                w.open(&f);
            }
        });
    }

    pub fn open(self: &Rc<Self>, f: &gio::File) {
        let (weak, f) = (Rc::downgrade(self), f.clone());
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || gdk::Texture::from_file(&f)).await;
            let Some(w) = weak.upgrade() else { return };
            match r {
                Ok(Ok(t)) => w.show(t),
                _ => w.say("This picture cannot be opened"),
            }
        });
    }

    pub fn show(self: &Rc<Self>, t: gdk::Texture) {
        self.picture.show(Some(t.clone()));
        self.texture.replace(Some(t));
        self.pages.set_visible_child_name("picture");
        self.bar.set_detected(None);
        self.bar.set_pictures(true);
        self.look();
    }

    fn close_picture(self: &Rc<Self>) {
        if self.texture.take().is_none() {
            return;
        }
        self.turn.set(self.turn.get() + 1);
        self.found.replace(Vec::new());
        self.window.action_set_enabled("win.as-text", false);
        self.pages.set_visible_child_name("text");
        self.picture.show(None);
        self.bar.set_pictures(false);
        self.typed();
    }

    /// Reads and translates the picture.
    fn look(self: &Rc<Self>) {
        let turn = self.turn.get() + 1;
        self.turn.set(turn);
        self.picture.set_labels(Vec::new());
        self.found.replace(Vec::new());
        self.window.action_set_enabled("win.as-text", false);
        let Some(texture) = self.texture.borrow().clone().filter(|_| self.bar.ready()) else { return };
        let ((from, to), t, weak) = (self.bar.languages(), self.bar.translator.clone(), Rc::downgrade(self));
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || {
                let mut d = gdk::TextureDownloader::new(&texture);
                d.set_format(gdk::MemoryFormat::R8g8b8);
                let (data, stride) = d.download_bytes();
                let p = ocr::Picture { width: texture.width() as usize, height: texture.height() as usize, stride, data: &data };
                // a photo can be of a whole page
                const MOST: usize = 1600;
                if from == AUTO { t.see_any(None, &to, &p, MOST).map(|r| r.1) } else { t.see(&from, &to, &p, MOST) }
            })
            .await
            .unwrap_or_else(|_| Err("That did not work".into()));
            let Some(w) = weak.upgrade().filter(|w| w.turn.get() == turn) else { return };
            match r {
                Ok(all) => {
                    if all.is_empty() {
                        w.say("There is nothing to translate in this picture");
                    }
                    w.picture.set_labels(all.iter().map(|f| label(f, &w.picture)).collect());
                    w.window.action_set_enabled("win.as-text", !all.is_empty());
                    w.found.replace(all);
                }
                Err(e) => w.say(&e),
            }
        });
    }
}
