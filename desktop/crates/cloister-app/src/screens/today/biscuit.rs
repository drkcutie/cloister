//! Biscuit's tile (#62; doc 59 R7, doc 56's states): the Dachshund as a body double. Their name,
//! their pose for the day's state, and one line in their voice, which the model's
//! [`BiscuitVoice`] rewrites only when their state changes. Clicking them plays a wiggle, a tail
//! wag or an ear flick (calmer on repeats, a still pose under reduce-motion) and gives nothing.
//!
//! The Lottie segments aren't made yet, so each state is drawn with the rig's closest pose
//! (`cat_rig.rs`); Perk is the idle pose with the existing perk-up motion.

use std::time::Instant;

use cloister_app_model::{
    idle_motion, BiscuitClick, BiscuitClicks, BiscuitMood, BiscuitTile, BiscuitVoice, CatFrame,
    CatMoment, Glance,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::MainView;
use super::tile;
use crate::theme::{space, Palette, Type};

/// The figure's size in the tile, px square.
const FIGURE: f32 = 112.;

/// What the tile keeps while the app runs: the line Biscuit last said, their clicks, and since
/// when Begin is hovered (for the perk's ease-in).
#[derive(Default)]
pub struct Biscuit {
    voice: BiscuitVoice,
    clicks: BiscuitClicks,
    clicked: Option<(BiscuitClick, Instant)>,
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

pub fn render(
    this: &mut MainView,
    biscuit: &BiscuitTile,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Div {
    let state = &mut this.biscuit;
    let tile = biscuit.begin_hovered(state.begin_hovered.is_some());
    let line = state.voice.say(&tile);
    let reduce_motion = crate::cat::reduce_motion();
    let moment = CatMoment {
        deep_session: false,
        reduce_motion,
    };
    let perked = (tile.mood == BiscuitMood::Perk && !reduce_motion)
        .then_some(state.begin_hovered)
        .flatten();
    let frame = CatFrame {
        art: tile.art,
        tween: None,
        perked: perked.map(|_| Glance::Right),
        perked_since: perked,
        idle: idle_motion(tile.art, moment),
    };
    let clicked = state.clicked.filter(|_| !reduce_motion);

    let figure = div()
        .id("biscuit")
        .role(Role::Image)
        .aria_label(SharedString::from(format!("{}: {line}", tile.name)))
        .flex_none()
        .size(px(FIGURE))
        .overflow_hidden()
        .cursor_pointer()
        .on_click(cx.listener(|this, _, _, cx| {
            let now = Instant::now();
            let state = &mut this.biscuit;
            if let Some(click) = state.clicks.click(now, crate::cat::reduce_motion()) {
                state.clicked = Some((click, now));
                cx.notify();
            }
        }))
        .child(crate::cat_rig::animated_with(
            p,
            frame,
            clicked,
            FIGURE,
            "today-biscuit",
        ));

    tile::tile(p)
        .justify_between()
        .child(tile::title("biscuit-title", &tile.name, None, p))
        .child(div().flex().justify_center().child(figure))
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
