use glib::translate::from_glib_none;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib};

glib::wrapper! {
    pub struct HiddenWindow(ObjectSubclass<imp::HiddenWindow>)
        @extends gtk::Window, gtk::Bin, gtk::Container, gtk::Widget;
}

impl HiddenWindow {
    pub fn new(width: i32, height: i32) -> Self {
        let window: Self = glib::Object::new();
        window.set_default_size(width, height);
        window.set_app_paintable(true);
        let visual = WidgetExt::screen(&window).and_then(|screen| screen.rgba_visual());
        WidgetExt::set_visual(&window, visual.as_ref());
        window
    }

    pub fn resize_to(&self, width: i32, height: i32) {
        self.set_default_size(width, height);
        self.allocate_default_size();
    }

    fn allocate_default_size(&self) {
        let (width, height) = self.default_size();
        let _ = self.preferred_size();
        self.size_allocate(&gtk::Allocation::new(0, 0, width, height));
    }
}

unsafe extern "C" fn show(widget: *mut gtk::ffi::GtkWidget) {
    let window: HiddenWindow = unsafe {
        let base_class = glib::gobject_ffi::g_type_class_peek(gtk::ffi::gtk_widget_get_type())
            as *const gtk::ffi::GtkWidgetClass;
        if let Some(base_show) = (*base_class).show {
            base_show(widget);
        }
        let window: gtk::Widget = from_glib_none(widget);
        window.unsafe_cast()
    };
    window.realize();
    window.allocate_default_size();
    window.map();
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct HiddenWindow;

    #[glib::object_subclass]
    impl ObjectSubclass for HiddenWindow {
        const NAME: &'static str = "MutualzzHiddenWindow";
        type Type = super::HiddenWindow;
        type ParentType = gtk::Window;

        fn class_init(class: &mut Self::Class) {
            let widget_class = std::ptr::from_mut(class).cast::<gtk::ffi::GtkWidgetClass>();
            unsafe { (*widget_class).show = Some(show) };
        }
    }

    impl ObjectImpl for HiddenWindow {}

    impl WidgetImpl for HiddenWindow {
        fn realize(&self) {
            let object = self.obj();
            let (width, height) = object.default_size();
            object.set_allocation(&gtk::Allocation::new(0, 0, width, height));
            let window = gdk::Window::new(
                None,
                &gdk::WindowAttr {
                    window_type: gdk::WindowType::Offscreen,
                    x: Some(0),
                    y: Some(0),
                    width,
                    height,
                    wclass: gdk::WindowWindowClass::InputOutput,
                    visual: object.visual(),
                    event_mask: gdk::EventMask::ALL_EVENTS_MASK,
                    ..Default::default()
                },
            );
            object.set_window(window.clone());
            object.register_window(&window);
            object.set_realized(true);
            if let Some(child) = object.child() {
                child.set_parent_window(&window);
            }
        }

        fn map(&self) {
            let object = self.obj();
            object.set_mapped(true);
            if let Some(child) = object.child().filter(|child| child.get_visible()) {
                child.map();
            }
            if let Some(window) = object.window() {
                window.show();
            }
        }

        fn size_allocate(&self, allocation: &gtk::Allocation) {
            let object = self.obj();
            object.set_allocation(allocation);
            if let Some(window) = object.window() {
                window.move_resize(0, 0, allocation.width(), allocation.height());
            }
            if let Some(child) = object.child() {
                child.size_allocate(&gtk::Allocation::new(
                    0,
                    0,
                    allocation.width(),
                    allocation.height(),
                ));
            }
        }
    }

    impl ContainerImpl for HiddenWindow {
        fn check_resize(&self) {
            self.obj().allocate_default_size();
        }
    }

    impl BinImpl for HiddenWindow {}

    impl WindowImpl for HiddenWindow {}
}
