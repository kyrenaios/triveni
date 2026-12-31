//! Invisible strips to drag, to resize what is beside them.

use super::Ui;
use adw::prelude::*;
use triveni::settings::Settings;
use std::cell::Cell;
use std::rc::Rc;

/// How wide a strip is, in pixels.
pub const WIDTH: i32 = 10;

pub fn grip(tip: &str) -> gtk::Box {
    let grip = gtk::Box::builder().width_request(WIDTH).css_classes(["grip"]).tooltip_text(tip).build();
    grip.set_cursor_from_name(Some("col-resize"));
    grip
}

/// As the grip is dragged, `set` gets where the pointer is across the window;
/// a double click calls `reset`.
pub fn connect(ui: &Rc<Ui>, grip: &gtk::Box, set: fn(&Ui, &mut Settings, f64), reset: fn(&mut Settings, Settings)) {
    let drag = gtk::GestureDrag::new();
    let moved = Rc::new(Cell::new(false));
    let (weak, dragging) = (Rc::downgrade(ui), moved.clone());
    drag.connect_drag_update(move |drag, dx, _| {
        let (Some(ui), Some(grip), Some((x, _))) = (weak.upgrade(), drag.widget(), drag.start_point()) else { return };
        // A click that shakes a little is no drag
        if !dragging.get() && dx.abs() < 3.0 {
            return;
        }
        dragging.set(true);
        grip.add_css_class("dragging");
        // The grip moves along: only the window stays put
        let at = gtk::graphene::Point::new((x + dx) as f32, 0.0);
        if let Some(at) = grip.compute_point(&ui.window, &at) {
            let mut settings = ui.settings.borrow().clone();
            set(&ui, &mut settings, at.x() as f64);
            if *ui.settings.borrow() != settings {
                ui.settings.replace(settings);
                ui.relayout();
            }
        }
    });
    let weak = Rc::downgrade(ui);
    drag.connect_drag_end(move |drag, _, _| {
        if let Some(grip) = drag.widget() {
            grip.remove_css_class("dragging");
        }
        if moved.replace(false)
            && let Some(ui) = weak.upgrade()
        {
            ui.settings.borrow().save();
        }
    });
    grip.add_controller(drag);

    let click = gtk::GestureClick::new();
    let weak = Rc::downgrade(ui);
    click.connect_pressed(move |_, count, _, _| {
        if count == 2
            && let Some(ui) = weak.upgrade()
        {
            reset(&mut ui.settings.borrow_mut(), Settings::default());
            ui.settings.borrow().save();
            ui.relayout();
        }
    });
    grip.add_controller(click);
}
