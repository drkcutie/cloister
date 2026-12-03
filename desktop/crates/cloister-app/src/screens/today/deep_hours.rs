//! The Deep Hours tile: today only, as one big figure against today's Planned Deep Minutes
//! ("Deep Hours today ⓘ", "1.5", "of 3 planned"). No percentages, no meter; the week's total
//! lives in the graph tile.

use cloister_app_model::DeepHoursTile;
use gpui_kit::*;

use super::tile;
use crate::theme::{space, Palette, Type};

pub fn render(t: &DeepHoursTile, p: &Palette) -> Div {
    tile::tile(p)
        .justify_between()
        .child(tile::title("info-deep-hours", t.title, Some(t.info), p))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(Type::Figure(48.).apply(div()).child(t.figure.clone()))
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(t.against.clone()),
                ),
        )
}
