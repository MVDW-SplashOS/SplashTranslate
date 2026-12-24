//! A picture with the translations over it.

use gtk::{gdk, glib, graphene, gsk, prelude::*, subclass::prelude::*};
use splash_translate_ui::{paint, Label};
use std::cell::{Cell, RefCell};

#[derive(Default)]
pub struct Imp {
    texture: RefCell<Option<gdk::Texture>>,
    labels: RefCell<Vec<Label>>,
    original: Cell<bool>,
}

#[glib::object_subclass]
impl ObjectSubclass for Imp {
    const NAME: &'static str = "SplashTranslatedPicture";
    type Type = Picture;
    type ParentType = gtk::Widget;
}
impl ObjectImpl for Imp {}
impl WidgetImpl for Imp {
    fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
        (0, 0, -1, -1)
    }

    fn snapshot(&self, s: &gtk::Snapshot) {
        let w = self.obj();
        let (Some(t), width, height) = (self.texture.borrow().clone(), w.width() as f32, w.height() as f32) else { return };
        let k = (width / t.width() as f32).min(height / t.height() as f32).min(2.0);
        let (tw, th) = (t.width() as f32 * k, t.height() as f32 * k);
        let r = graphene::Rect::new((width - tw) / 2.0, (height - th) / 2.0, tw, th);
        s.push_rounded_clip(&gsk::RoundedRect::from_rect(r, 12.0));
        s.append_scaled_texture(&t, gsk::ScalingFilter::Trilinear, &r);
        if !self.original.get() {
            paint(s, &self.labels.borrow(), r.x(), r.y(), k);
        }
        s.pop();
    }
}

glib::wrapper! {
    pub struct Picture(ObjectSubclass<Imp>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Picture {
    fn default() -> Self {
        glib::Object::builder().property("hexpand", true).property("vexpand", true).build()
    }
}

impl Picture {
    pub fn show(&self, t: Option<gdk::Texture>) {
        self.imp().texture.replace(t);
        self.set_labels(Vec::new());
    }

    pub fn set_labels(&self, l: Vec<Label>) {
        self.imp().labels.replace(l);
        self.queue_draw();
    }

    /// Without the translations.
    pub fn set_original(&self, on: bool) {
        self.imp().original.set(on);
        self.queue_draw();
    }
}
