//! Biscuit's tile (#62; doc 59 R7, doc 56's states): the Dachshund as a body double. Their name
//! and one line in their voice, which the model's [`BiscuitVoice`] rewrites only when their
//! state changes. No figure is drawn.

use std::time::Instant;

use cloister_app_model::{BiscuitTile, BiscuitVoice};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::MainView;
use super::tile;
use crate::theme::{space, Palette, Type};

/// What the tile keeps while the app runs: the line Biscuit last said, and since when Begin is
/// hovered.
#[derive(Default)]
pub struct Biscuit {
    voice: BiscuitVoice,
    begin_hovered: Option<Instant>,
}

impl Biscuit {
    /// Begin is hovered, or no longer is.
    pub fn begin_hovered(&mut self, hovered: bool) {
        match (hovered, self.begin_hovered) {
            (true, None) => self.begin_hovered = Some(Instant::now()),
            (false, _) => self.begin_hovered = None,
            _ => {}
        }
    }
}

pub fn render(this: &mut MainView, biscuit: &BiscuitTile, p: &Palette) -> Div {
    let state = &mut this.biscuit;
    let tile = biscuit.begin_hovered(state.begin_hovered.is_some());
    let line = state.voice.say(&tile);
    tile::tile(p)
        .justify_between()
        .child(tile::title("biscuit-title", &tile.name, None, p))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(Type::Body.apply(div()).text_color(p.ink_2).child(line))
                .child(length(&tile.length, p)),
        )
}

/// "33.8 cm long · +1.5 today", today's growth in brass (doc 59's prototype).
fn length(words: &str, p: &Palette) -> Div {
    let (long, today) = words.split_once(" · ").unwrap_or((words, ""));
    Type::Label
        .apply(div())
        .flex()
        .gap(space::S1)
        .text_color(p.ink_2)
        .child(long.to_string())
        .when(!today.is_empty(), |d| {
            d.child("·")
                .child(div().text_color(p.brass).child(today.to_string()))
        })
}
