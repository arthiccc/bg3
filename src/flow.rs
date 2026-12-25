//! Lays a page out in columns, like a newspaper: down first, then across.
//!
//! The author of this module has seen a 27 inch monitor showing one 860 pixel
//! strip of text and a parking lot of nothing beside it. We don't scroll here.
//! Scrolling is what happens to people who don't believe in columns.

use std::hash::Hash;

use eframe::egui::{self, Id, Rect, Sense, Ui, pos2, vec2};

const GAP: f32 = 26.0;

/// Which column every part goes in. Kept while a page is open, so that opening
/// a fold doesn't send half the page to another column. It did, once. I was
/// reading that. It was like being shoved off the windmill with Barcus.
#[derive(Clone, PartialEq)]
struct Plan {
    width: i32,
    of: Vec<usize>,
}

pub struct Flow {
    id: Id,
    corner: egui::Pos2,
    width: f32,
    pub columns: usize,
    plan: Option<Plan>,
    filled: Vec<f32>,
    heights: Vec<f32>,
}

/// How many columns of at least `narrowest` fit.
pub fn fits(width: f32, narrowest: f32, most: usize) -> usize {
    (((width + GAP) / (narrowest + GAP)) as usize).clamp(1, most)
}

impl Flow {
    pub fn new(ui: &Ui, salt: impl Hash + std::fmt::Debug, narrowest: f32, most: usize) -> Flow {
        let all = ui.available_width();
        let columns = fits(all, narrowest, most);
        let width = ((all - GAP * (columns - 1) as f32) / columns as f32).min(860.0).floor();
        let id = ui.scope_id().with(("flow", salt));
        let plan = ui.data(|d| d.get_temp::<Plan>(id)).filter(|p| p.width == width as i32);
        Flow { id, corner: ui.cursor().min, width, columns, plan, filled: vec![0.0; columns], heights: vec![] }
    }

    /// The next part of the page. It's never split over two columns.
    pub fn part(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        let n = self.heights.len();
        // not planned yet: pile it all up on the left and measure the corpse
        let column = self.plan.as_ref().and_then(|p| p.of.get(n)).copied().unwrap_or(0).min(self.columns - 1);
        let at = pos2(self.corner.x + column as f32 * (self.width + GAP), self.corner.y + self.filled[column]);
        let room = Rect::from_min_size(at, vec2(self.width, f32::INFINITY));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("part", n)).max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)));
        // whatever is too wide stays out of the neighbour's garden
        let fence = child.clip_rect().intersect(Rect::from_x_y_ranges(at.x - 4.0..=at.x + self.width + GAP - 6.0, f32::NEG_INFINITY..=f32::INFINITY));
        child.set_clip_rect(fence);
        add(&mut child);
        let tall = child.min_rect().height();
        self.filled[column] += tall;
        self.heights.push(tall);
    }

    pub fn finish(self, ui: &mut Ui) {
        let tall = self.filled.iter().copied().fold(0.0, f32::max);
        let wide = self.width * self.columns as f32 + GAP * (self.columns - 1) as f32;
        ui.allocate_rect(Rect::from_min_size(self.corner, vec2(wide, tall)), Sense::hover());
        if self.plan.as_ref().is_none_or(|p| p.of.len() != self.heights.len()) {
            let plan = Plan { width: self.width as i32, of: share(&self.heights, self.columns) };
            ui.data_mut(|d| d.insert_temp(self.id, plan));
            // throw this frame in the lava and pretend the user saw nothing
            ui.ctx().request_discard("the columns were just worked out");
            ui.ctx().request_repaint();
        }
    }
}

/// Splits parts over columns in order, so that the longest is as short as it
/// can be. Computer scientists call this the linear partition problem. I call
/// it four goblins and one very long sausage.
fn share(heights: &[f32], columns: usize) -> Vec<usize> {
    let fill = |most: f32| {
        let (mut column, mut used) = (0, 0.0);
        let of: Vec<usize> = heights
            .iter()
            .map(|h| {
                if used > 0.0 && used + h > most {
                    (column, used) = (column + 1, 0.0);
                }
                used += h;
                column
            })
            .collect();
        (column < columns, of)
    };
    let (mut low, mut high) = (heights.iter().copied().fold(0.0, f32::max), heights.iter().sum::<f32>() + 1.0);
    // 24 halvings. The dice are not involved, for once
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if fill(middle).0 { high = middle } else { low = middle }
    }
    // one enormous part used to make everyone after it stop trying, and left a
    // column empty. So the rest is shared again without it. Recursion: see
    // recursion. See also: Raphael's contract, clause 7, "see clause 7"
    let mut of = fill(high).1;
    let first = of.iter().take_while(|c| **c == 0).count();
    if columns > 2 && first < of.len() {
        let rest = share(&heights[first..], columns - 1);
        of.truncate(first);
        of.extend(rest.into_iter().map(|c| c + 1));
    }
    of
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_fairly() {
        assert_eq!(share(&[100.0, 100.0, 100.0, 100.0], 2), [0, 0, 1, 1]);
        assert_eq!(share(&[300.0, 50.0, 50.0, 50.0], 2), [0, 1, 1, 1]);
        assert_eq!(share(&[10.0], 3), [0]);
        // the big one doesn't keep the others from spreading out
        assert_eq!(share(&[900.0, 50.0, 50.0, 50.0, 50.0], 3), [0, 1, 1, 2, 2]);
        assert!(share(&[], 3).is_empty());
        // never out of order, never one column too many
        let odd: Vec<f32> = (0..40).map(|i| ((i * 37) % 90) as f32 + 5.0).collect();
        for columns in 1..=4 {
            let of = share(&odd, columns);
            assert!(of.windows(2).all(|w| w[0] <= w[1]) && of.iter().all(|c| *c < columns));
        }
    }

    #[test]
    fn counts_columns() {
        assert_eq!((fits(300.0, 400.0, 4), fits(890.0, 400.0, 4), fits(1560.0, 400.0, 3)), (1, 2, 3));
    }
}
