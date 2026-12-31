//! A column of rows that makes and measures only those in view: a page has
//! hundreds of paragraphs in scripts that are slow to lay out. (GtkListView
//! keeps 200 rows ready, more than most pages have.) What is out of view
//! counts with the height it had last, or the mean of the others.

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};
use std::cell::{Cell, RefCell};

/// The space around the rows.
#[derive(Clone, Copy, Default)]
pub struct Margins {
    pub top: i32,
    pub bottom: i32,
    pub side: i32,
}

/// The rows in view, from the one at `anchor`, whose top is at `y`: each with
/// its top. `height` measures a row. The rows fill the view as far as they can.
fn place(n: usize, view: i32, m: Margins, anchor: (usize, i32), to_end: bool, height: &mut dyn FnMut(usize) -> i32) -> Vec<(usize, i32)> {
    if n == 0 {
        return Vec::new();
    }
    let first = anchor.0.min(n - 1);
    let mut placed = std::collections::VecDeque::new();
    let mut top = anchor.1;
    let mut below = top;
    let mut next = first;
    while next < n && (below < view || to_end) {
        placed.push_back((next, below));
        below += height(next);
        next += 1;
    }
    // The end of the text belongs at the end of the view, or below it
    if next == n && (below + m.bottom < view || to_end) {
        let by = view - m.bottom - below;
        placed.iter_mut().for_each(|p| p.1 += by);
        top += by;
        below += by;
    }
    let mut before = first;
    while before > 0 && top > 0 {
        before -= 1;
        top -= height(before);
        placed.push_front((before, top));
    }
    // And its beginning at the top, or above it
    if before == 0 && top > m.top {
        let by = top - m.top;
        placed.iter_mut().for_each(|p| p.1 -= by);
        below -= by;
        while next < n && below < view {
            placed.push_back((next, below));
            below += height(next);
            next += 1;
        }
    }
    placed.into()
}

mod imp {
    use super::*;

    pub type Build = Box<dyn Fn(usize) -> gtk::Widget>;

    #[derive(Default)]
    pub struct Item {
        pub widget: Option<gtk::Widget>,
        pub height: Option<i32>,
    }

    pub struct Rows {
        pub adjustments: [RefCell<Option<gtk::Adjustment>>; 2],
        pub handler: RefCell<Option<glib::SignalHandlerId>>,
        pub build: RefCell<Option<Build>>,
        pub items: RefCell<Vec<Item>>,
        pub margins: Cell<Margins>,
        pub most: Cell<i32>,
        /// A row, and where its top is in the view.
        pub anchor: Cell<(usize, i32)>,
        /// Show the end of the last row.
        pub to_end: Cell<bool>,
        pub value: Cell<f64>,
        /// The adjustment is being set from here.
        pub setting: Cell<bool>,
        pub view: Cell<i32>,
    }

    impl Default for Rows {
        fn default() -> Self {
            Rows {
                adjustments: Default::default(),
                handler: Default::default(),
                build: Default::default(),
                items: Default::default(),
                margins: Default::default(),
                most: Cell::new(i32::MAX),
                anchor: Default::default(),
                to_end: Default::default(),
                value: Default::default(),
                setting: Default::default(),
                view: Default::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Rows {
        const NAME: &'static str = "TriveniRows";
        type Type = super::Rows;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::Scrollable,);
    }

    impl ObjectImpl for Rows {
        fn properties() -> &'static [glib::ParamSpec] {
            static ALL: std::sync::OnceLock<Vec<glib::ParamSpec>> = std::sync::OnceLock::new();
            ALL.get_or_init(|| {
                ["hadjustment", "vadjustment", "hscroll-policy", "vscroll-policy"]
                    .map(glib::ParamSpecOverride::for_interface::<gtk::Scrollable>)
                    .to_vec()
            })
        }

        fn set_property(&self, _: usize, value: &glib::Value, spec: &glib::ParamSpec) {
            match spec.name() {
                "hadjustment" => {
                    self.adjustments[0].replace(value.get().unwrap_or(None));
                }
                "vadjustment" => self.follow(value.get().unwrap_or(None)),
                // It has but one way
                _ => {}
            }
        }

        fn property(&self, _: usize, spec: &glib::ParamSpec) -> glib::Value {
            match spec.name() {
                "hadjustment" => self.adjustments[0].borrow().to_value(),
                "vadjustment" => self.adjustments[1].borrow().to_value(),
                _ => gtk::ScrollablePolicy::Minimum.to_value(),
            }
        }

        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_overflow(gtk::Overflow::Hidden);
        }

        fn dispose(&self) {
            self.follow(None);
            self.clear();
        }
    }

    impl ScrollableImpl for Rows {}

    impl WidgetImpl for Rows {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            let m = self.margins.get();
            let whole = width.min(self.most.get());
            let (x, inner) = ((width - whole) / 2 + m.side, (whole - 2 * m.side).max(1));
            let n = self.items.borrow().len();
            let placed = place(n, height, m, self.anchor.get(), self.to_end.replace(false), &mut |i| {
                let tall = self.widget(i).measure(gtk::Orientation::Vertical, inner).1;
                self.items.borrow_mut()[i].height = Some(tall);
                tall
            });
            let items = self.items.borrow();
            let shown = placed.first().map_or(0, |p| p.0)..placed.last().map_or(0, |p| p.0 + 1);
            for (_, item) in items.iter().enumerate().filter(|(i, _)| !shown.contains(i)) {
                if let Some(w) = &item.widget {
                    w.set_child_visible(false);
                }
            }
            let tall = |i: usize| items[i].height.unwrap_or(0);
            for &(i, y) in &placed {
                if let Some(w) = &items[i].widget {
                    w.set_child_visible(true);
                    let to = gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32));
                    w.allocate(inner, tall(i), -1, Some(to));
                }
            }
            if let Some(&at) = placed.iter().find(|&&(i, y)| y + tall(i) > 0).or(placed.last()) {
                self.anchor.set(at);
            }
            drop(items);
            self.view.set(height);
            let (row, y) = self.anchor.get();
            let value = (self.above(row) - y).max(0) as f64;
            let upper = (self.above(n) + m.bottom).max(height) as f64;
            let page = height as f64;
            self.value.set(value);
            self.setting.set(true);
            if let Some(a) = self.adjustments[1].borrow().clone() {
                a.configure(value, 0.0, upper, page * 0.1, page * 0.9, page);
            }
            if let Some(a) = self.adjustments[0].borrow().clone() {
                a.configure(0.0, 0.0, width as f64, 1.0, 1.0, width as f64);
            }
            self.setting.set(false);
        }
    }

    impl Rows {
        /// The height of all before row `n`, as far as it is known.
        pub fn above(&self, n: usize) -> i32 {
            let items = self.items.borrow();
            let known: Vec<i32> = items.iter().filter_map(|i| i.height).collect();
            let mean = known.iter().sum::<i32>() / known.len().max(1) as i32;
            self.margins.get().top + items[..n].iter().map(|i| i.height.unwrap_or(mean)).sum::<i32>()
        }

        /// The widget of a row, made if it is not yet.
        pub fn widget(&self, i: usize) -> gtk::Widget {
            if let Some(w) = &self.items.borrow()[i].widget {
                return w.clone();
            }
            let made = self.build.borrow().as_ref().expect("rows have a maker")(i);
            made.set_parent(&*self.obj());
            self.items.borrow_mut()[i].widget = Some(made.clone());
            made
        }

        pub fn clear(&self) {
            for item in self.items.take() {
                if let Some(w) = item.widget {
                    w.unparent();
                }
            }
        }

        fn follow(&self, adjustment: Option<gtk::Adjustment>) {
            if let (Some(old), Some(id)) = (self.adjustments[1].take(), self.handler.take()) {
                old.disconnect(id);
            }
            if let Some(a) = &adjustment {
                let weak = self.obj().downgrade();
                let id = a.connect_value_changed(move |a| {
                    if let Some(rows) = weak.upgrade() {
                        rows.imp().scrolled(a);
                    }
                });
                self.handler.replace(Some(id));
            }
            self.adjustments[1].replace(adjustment);
        }

        fn scrolled(&self, a: &gtk::Adjustment) {
            if self.setting.get() || self.items.borrow().is_empty() {
                return;
            }
            let value = a.value();
            let by = value - self.value.replace(value);
            if value >= a.upper() - a.page_size() - 0.5 && by > a.page_size() * 2.0 {
                self.anchor.set((self.items.borrow().len() - 1, 0));
                self.to_end.set(true);
            } else if by.abs() > a.page_size() * 2.0 {
                // Far away: not by way of all the rows between
                let n = self.items.borrow().len();
                let row = (0..n).rev().find(|&i| self.above(i) as f64 <= value).unwrap_or(0);
                self.anchor.set((row, self.above(row) - value as i32));
            } else {
                let (row, y) = self.anchor.get();
                // In whole pixels, and none lost
                let whole = by.round();
                self.value.set(value - (by - whole));
                self.anchor.set((row, y - whole as i32));
            }
            self.obj().queue_allocate();
        }
    }
}

glib::wrapper! {
    pub struct Rows(ObjectSubclass<imp::Rows>) @extends gtk::Widget, @implements gtk::Scrollable, gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Rows {
    pub fn new(margins: Margins) -> Self {
        let rows: Self = glib::Object::new();
        rows.imp().margins.set(margins);
        rows
    }

    /// Show `n` rows, which `build` makes as they come into view. `at` is one
    /// of them and where its top is in the view.
    pub fn fill(&self, n: usize, at: (usize, i32), build: impl Fn(usize) -> gtk::Widget + 'static) {
        let imp = self.imp();
        imp.clear();
        imp.build.replace(Some(Box::new(build)));
        imp.items.replace((0..n).map(|_| Default::default()).collect());
        imp.anchor.set(at);
        self.queue_allocate();
    }

    /// The widest the rows get.
    pub fn set_most(&self, width: i32) {
        if self.imp().most.replace(width) != width {
            self.queue_allocate();
        }
    }

    pub fn most(&self) -> i32 {
        self.imp().most.get()
    }

    /// The row at the top of the view, and where its top is.
    pub fn anchor(&self) -> (usize, i32) {
        self.imp().anchor.get()
    }

    /// Bring a row into view, a third of the way down.
    pub fn show_row(&self, i: usize) {
        if i >= self.imp().items.borrow().len() {
            return;
        }
        self.imp().anchor.set((i, self.imp().view.get() / 3));
        self.queue_allocate();
    }

    /// The widget of a row.
    pub fn row(&self, i: usize) -> Option<gtk::Widget> {
        // Counted first: making the row changes the list
        let n = self.imp().items.borrow().len();
        (i < n).then(|| self.imp().widget(i))
    }

    /// The rows made so far.
    pub fn made(&self) -> Vec<(usize, gtk::Widget)> {
        self.imp().items.borrow().iter().enumerate().filter_map(|(i, item)| Some((i, item.widget.clone()?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: Margins = Margins { top: 10, bottom: 20, side: 0 };

    #[test]
    fn only_the_rows_in_view_are_measured() {
        let mut asked = Vec::new();
        let placed = place(1000, 100, M, (500, -5), false, &mut |i| {
            asked.push(i);
            40
        });
        assert_eq!(placed, [(500, -5), (501, 35), (502, 75)]);
        assert_eq!(asked, [500, 501, 502]);
        // Scrolled up a little
        assert_eq!(place(1000, 100, M, (500, 30), false, &mut |_| 40), [(499, -10), (500, 30), (501, 70)]);
    }

    #[test]
    fn the_text_ends_where_the_view_does() {
        assert_eq!(place(10, 100, M, (0, 50), false, &mut |_| 40), [(0, 10), (1, 50), (2, 90)]);
        assert_eq!(place(10, 100, M, (9, 0), false, &mut |_| 40), [(8, 0), (9, 40)]);
        assert_eq!(place(10, 100, M, (9, 0), true, &mut |_| 300), [(9, -220)]);
        // One shorter than the view is at its top
        assert_eq!(place(1, 100, M, (0, -30), false, &mut |_| 40), [(0, 10)]);
        assert!(place(0, 100, M, (0, 0), false, &mut |_| 40).is_empty());
    }
}
