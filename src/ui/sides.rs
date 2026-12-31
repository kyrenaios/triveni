//! The layout of a row: the Sanskrit and the versions side by side, with their
//! first lines level; or some of them on top, across the whole width, and the
//! others side by side below; or all one below the other.

use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, prelude::*};
use std::cell::Cell;

/// The number in the margin, and the space after it.
pub const NUMBER: (i32, i32) = (44, 14);

/// Between two columns, and between what is on top and what is below.
pub const GAP: i32 = 24;
const BELOW: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Way {
    /// All side by side; the first has this share of the width.
    Beside(f64),
    /// So many of the first on top.
    OnTop(usize),
    #[default]
    Stacked,
}

/// The width of each of `n` columns in this one: the first has its share, if
/// any is given, the others the same each.
pub fn widths(width: i32, n: usize, share: Option<f64>) -> Vec<i32> {
    let room = (width - GAP * (n as i32 - 1)).max(0);
    if n < 2 {
        return vec![room; n];
    }
    let share = share.unwrap_or(1.0 / n as f64);
    let first = (room as f64 * share).round() as i32;
    let others = n as i32 - 1;
    let each = (room - first) / others;
    let mut out = vec![each; n];
    out[0] = room - each * others;
    out
}

/// The widths of `n` cells, by the bands that they are in from the top.
pub fn bands(width: i32, n: usize, way: Way) -> Vec<Vec<i32>> {
    let all = match way {
        Way::Beside(share) => vec![widths(width, n, Some(share))],
        Way::OnTop(top) => vec![widths(width, top.min(n), None), widths(width, n - top.min(n), None)],
        Way::Stacked => vec![vec![width]; n],
    };
    all.into_iter().filter(|b| !b.is_empty()).collect()
}

/// The order of the languages, of which the Sanskrit is the first, with
/// `top` before the others; and how many of them that is. None is on top
/// if it is not asked for, and the Sanskrit if that language is not here.
pub fn order(top: &str, langs: &[&str]) -> (Vec<usize>, usize) {
    let all = 0..langs.len();
    let top = if top.is_empty() || langs.contains(&top) { top } else { "sa" };
    let (mut first, rest): (Vec<usize>, Vec<usize>) = all.partition(|&i| langs[i] == top);
    let count = if rest.is_empty() { 0 } else { first.len() };
    first.extend(rest);
    (first, count)
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Sides {
        pub way: Cell<Way>,
        /// The first child is the number, in the margin.
        pub numbered: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Sides {
        const NAME: &'static str = "TriveniSides";
        type Type = super::Sides;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for Sides {}

    fn columns(widget: &gtk::Widget) -> Vec<gtk::Widget> {
        std::iter::successors(widget.first_child(), |w| w.next_sibling()).filter(|w| w.should_layout()).collect()
    }

    /// The height of a column this wide, and how much of it is above its
    /// first baseline.
    fn height(side: &gtk::Widget, width: i32) -> (i32, i32) {
        let (_, height, _, baseline) = side.measure(gtk::Orientation::Vertical, width);
        (height, if baseline < 0 { height } else { baseline })
    }

    /// Where each cell goes (x, y, width, height), the height of all, and the
    /// first baseline.
    fn arrange(all: &[gtk::Widget], width: i32, way: Way, numbered: bool) -> (Vec<(i32, i32, i32, i32)>, i32, i32) {
        if let (true, Some((number, cells))) = (numbered, all.split_first()) {
            let margin = NUMBER.0 + NUMBER.1;
            let (mut out, total, base) = arrange(cells, (width - margin).max(1), way, false);
            out.iter_mut().for_each(|p| p.0 += margin);
            let (tall, above) = height(number, NUMBER.0);
            out.insert(0, (0, (base - above).max(0), NUMBER.0, tall));
            return (out, total, base);
        }
        let (mut out, mut y, mut first) = (Vec::new(), 0, None);
        for band in bands(width, all.len(), way) {
            if way != Way::Stacked && y > 0 {
                y += BELOW;
            }
            let sizes: Vec<(i32, i32)> = band.iter().enumerate().map(|(i, &w)| height(&all[out.len() + i], w)).collect();
            let base = sizes.iter().map(|s| s.1).max().unwrap_or(0);
            let mut x = 0;
            for (&w, (tall, above)) in band.iter().zip(&sizes) {
                out.push((x, y + base - above, w, *tall));
                x += w + GAP;
            }
            first.get_or_insert(base);
            y += base + sizes.iter().map(|s| s.0 - s.1).max().unwrap_or(0);
        }
        (out, y, first.unwrap_or(0))
    }

    impl LayoutManagerImpl for Sides {
        fn request_mode(&self, _: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, widget: &gtk::Widget, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            // It takes the width it gets: to ask each cell for its natural
            // one would lay out all of its text on one line
            if orientation == gtk::Orientation::Horizontal {
                let n = if self.way.get() == Way::Stacked { 1 } else { columns(widget).len() as i32 };
                let least = n * 40 + (n - 1).max(0) * GAP;
                return (least, least, -1, -1);
            }
            let (_, total, base) = arrange(&columns(widget), if for_size < 0 { 600 } else { for_size }, self.way.get(), self.numbered.get());
            (total, total, base, base)
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, _: i32, _: i32) {
            let all = columns(widget);
            for (side, (x, y, w, h)) in all.iter().zip(arrange(&all, width, self.way.get(), self.numbered.get()).0) {
                let to = gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32));
                side.allocate(w, h, -1, Some(to));
            }
        }
    }
}

glib::wrapper! {
    pub struct Sides(ObjectSubclass<imp::Sides>) @extends gtk::LayoutManager;
}

impl Sides {
    /// With `numbered`, the first child is the number in the margin.
    pub fn new(numbered: bool) -> Self {
        let sides: Self = glib::Object::new();
        sides.imp().numbered.set(numbered);
        sides
    }

    pub fn set(&self, way: Way) {
        if self.imp().way.replace(way) != way {
            self.layout_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_fill_the_width() {
        for n in 1..7 {
            assert_eq!(widths(1003, n, Some(0.32)).iter().sum::<i32>() + GAP * (n as i32 - 1), 1003);
            assert_eq!(widths(1003, n, None).iter().sum::<i32>() + GAP * (n as i32 - 1), 1003);
        }
        assert_eq!(widths(1000 + GAP, 2, Some(0.3)), [300, 700]);
        assert!(widths(10, 3, Some(0.5)).iter().all(|w| *w >= 0));
    }

    #[test]
    fn what_is_on_top_has_the_whole_width() {
        assert_eq!(bands(1000, 3, Way::OnTop(1)), [vec![1000], vec![488, 488]]);
        assert_eq!(bands(1000, 1, Way::OnTop(1)), [vec![1000]]);
        assert_eq!(bands(1000, 3, Way::Stacked), [[1000], [1000], [1000]]);
    }

    #[test]
    fn any_language_can_be_on_top() {
        let langs = ["sa", "en", "bo", "zh", "zh"];
        assert_eq!(order("sa", &langs), (vec![0, 1, 2, 3, 4], 1));
        assert_eq!(order("bo", &langs), (vec![2, 0, 1, 3, 4], 1));
        assert_eq!(order("zh", &langs), (vec![3, 4, 0, 1, 2], 2));
        assert_eq!(order("", &langs), (vec![0, 1, 2, 3, 4], 0));
        // One that is not here, and nothing to put below
        assert_eq!(order("bo", &["sa", "en"]), (vec![0, 1], 1));
        assert_eq!(order("sa", &["sa"]), (vec![0], 0));
    }
}
