//! The Deep Hours tile: today only, as one big figure against today's Planned Deep Minutes
//! ("Deep Hours today ⓘ", "1.5", "of 3 planned"). No percentages, no meter; the week's total
//! lives in the graph tile.

use cloister_app_model::{DeepHoursTile, FigureFrame};
use gpui_kit::*;

use super::{motion, tile};
use crate::theme::{space, today, Palette, Type};

/// `figure` is the big figure as drawn now: counting up when it changes.
pub fn render(t: &DeepHoursTile, figure: FigureFrame, p: &Palette) -> Div {
    tile::tile(p)
        .justify_between()
        .child(tile::title("info-deep-hours", t.title, Some(t.info), p))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(motion::figure(today::DEEP_HOURS_FIGURE, figure, p.ink, p))
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(t.against.clone()),
                ),
        )
}
