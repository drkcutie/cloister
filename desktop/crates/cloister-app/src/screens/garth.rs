//! Garth: your courtyard, every piece it has grown from your Deep Hours, in the order each was
//! earned, with its Milestones and what grew this week. The backend works it out, so it is the
//! same on every Device; the page logic is in cloister-app-model ([`GarthScreen`]).
//!
//! The art is placeholder, keyed by piece kind ([`piece_kind`]): flat shapes in the Day and
//! Night palettes, with the lanterns lit and the sky dark at Night. The commissioned kit (#25)
//! replaces [`piece_art`] without touching the rest. Tones are allowed here and only here
//! (illustrated surfaces, ADR 0006), never on controls.
//!
//! [`GarthScreen`]: cloister_app_model::GarthScreen
//! [`piece_kind`]: cloister_app_model::piece_kind

use cloister_app_model::{Notice, PieceTile, WeekGrowth};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::theme::{depth, radius, space, Palette, PaletteExt, Type};
use crate::ui;

const TILE: f32 = 96.;

pub fn render(this: &mut MainView, cx: &mut Context<MainView>) -> Div {
    let p = cx.palette();
    let state = this.cloister.read(cx);
    let zone = state.today().zone();
    let night = state.night();
    let signed_in = state.signed_in_device().is_some();
    let column = div()
        .px(space::S12)
        .py(px(44.))
        .max_w(px(960.))
        .flex()
        .flex_col()
        .gap(px(28.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S2)
                .child(ui::eyebrow(&p, "Garth"))
                .child(
                    Type::Display
                        .apply(div())
                        .text_size(px(48.))
                        .line_height(px(52.))
                        .child("Your Garth"),
                ),
        );
    if !signed_in {
        return column.child(ui::notice(
            &p,
            &Notice::what_is_so(
                "This Device isn't signed in. Your Garth lives with your account: sign in with cloister-device sign-in, then reopen Cloister.",
            ),
        ));
    }
    let page = this.garth_screen.page(&zone);
    column
        .children(this.garth_screen.notice.as_ref().map(|n| ui::notice(&p, n)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::S1)
                .child(Type::Body.apply(div()).child(page.summary.clone()))
                .child(label(&p, page.next_piece.clone()))
                .children(page.this_week.clone().map(|w| label(&p, w))),
        )
        .child(
            // Your Cat lives here, in the pose the backend worked out.
            div()
                .flex()
                .items_center()
                .gap(space::S4)
                .child(crate::cat::figure(&p, night, &page.cat, 88., "garth"))
                .child(label(&p, page.cat.description.clone())),
        )
        .child(courtyard(&p, night, &page.pieces))
        .when(!page.milestones.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(ui::eyebrow(&p, "Milestones"))
                    .children(page.milestones.iter().map(|m| label(&p, m.clone()))),
            )
        })
}

pub(super) fn label(p: &Palette, text: String) -> Div {
    Type::Label
        .apply(div())
        .font_weight(FontWeight::NORMAL)
        .text_color(p.ink_2)
        .child(text)
}

/// The courtyard: a band of sky (pale by Day, dark with a few stars at Night), then the pieces
/// on the cloister's flagged ground, enclosed by its walk.
pub(super) fn courtyard(p: &Palette, night: bool, pieces: &[PieceTile]) -> Div {
    let sky = div()
        .h(px(40.))
        .relative()
        .bg(if night { hex(0x0A1211) } else { depth(1) })
        .when(night, |d| {
            d.children(
                [(40., 10.), (180., 22.), (420., 8.), (610., 18.)].map(|(x, y)| {
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .size(px(3.))
                        .bg(p.brass_on_deep)
                }),
            )
        });
    let ground = div()
        .p(space::S4)
        .min_h(px(TILE + 32.))
        .flex()
        .flex_wrap()
        .gap(space::S3)
        .bg(p.surface)
        .children(pieces.iter().map(|piece| tile(p, night, piece)));
    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(p.line)
        .rounded(radius::CARD)
        .overflow_hidden()
        .child(sky)
        .child(ground)
}

/// The Weekly Review's look at the Garth (story 23): what it gained this week, laid in the
/// courtyard, or a line saying nothing new grew.
pub(crate) fn week_growth(p: &Palette, night: bool, growth: &WeekGrowth) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::S3)
        .child(ui::eyebrow(p, "Your Garth this week"))
        .child(
            Type::Body
                .apply(div())
                .text_color(p.ink_2)
                .child(growth.line.clone()),
        )
        .when(!growth.pieces.is_empty(), |d| {
            d.child(courtyard(p, night, &growth.pieces))
        })
}

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

/// One piece: its placeholder art over its name and the day it was earned. This week's
/// pieces carry a brass line.
fn tile(p: &Palette, night: bool, piece: &PieceTile) -> Div {
    div()
        .w(px(TILE))
        .flex()
        .flex_col()
        .gap(space::S1)
        .child(
            div()
                .size(px(TILE))
                .relative()
                .bg(p.sunk)
                .border_1()
                .border_color(if piece.new_this_week || piece.milestone {
                    p.brass
                } else {
                    p.line
                })
                .rounded(radius::CONTROL)
                .children(piece_art(p, night, &piece.kind)),
        )
        .child(
            Type::Label
                .apply(div())
                .text_size(px(12.))
                .child(piece.label.clone()),
        )
        .child(
            Type::Label
                .apply(div())
                .text_size(px(11.))
                .font_weight(FontWeight::NORMAL)
                .text_color(p.ink_3)
                .child(piece.earned.clone()),
        )
}

/// A rectangle at (x, y), w by h, inside a 96px tile.
fn part(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Div {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .bg(color)
}

/// Placeholder art for a piece kind, in the current palette. Unknown kinds (a newer kit than
/// this build knows) get a plain stone, so a piece is never missing.
pub(crate) fn piece_art(p: &Palette, night: bool, kind: &str) -> Vec<Div> {
    let stone = if night { hex(0x5E6B68) } else { hex(0xB9B3A6) };
    let wood = if night { hex(0x5A4630) } else { hex(0x8A6A44) };
    let leaf = if night { depth(3) } else { depth(2) };
    let water = if night { depth(4) } else { depth(1) };
    let flame = if night { p.brass_on_deep } else { p.brass_tint };
    match kind {
        "flagstone" => vec![
            part(14., 52., 32., 20., stone),
            part(50., 52., 32., 20., stone),
            part(30., 30., 36., 18., stone),
        ],
        "herb_bed" => vec![
            part(12., 60., 72., 14., wood),
            part(18., 44., 12., 16., leaf),
            part(42., 40., 12., 20., leaf),
            part(66., 46., 12., 14., leaf),
        ],
        "bench" => vec![
            part(14., 48., 68., 8., wood),
            part(18., 56., 6., 18., wood),
            part(72., 56., 6., 18., wood),
        ],
        "lantern" => vec![
            part(46., 30., 4., 44., stone),
            part(38., 18., 20., 16., stone),
            part(42., 22., 12., 8., flame).when(night, |d| d.border_2().border_color(p.brass)),
        ],
        "climbing_rose" => vec![
            part(44., 14., 6., 62., wood),
            part(34., 24., 10., 10., leaf),
            part(52., 36., 10., 10., p.brass),
            part(34., 50., 10., 10., p.brass),
            part(52., 60., 10., 10., leaf),
        ],
        "birdbath" => vec![
            part(26., 34., 44., 10., stone),
            part(30., 30., 36., 4., water),
            part(44., 44., 8., 26., stone),
        ],
        "lemon_tree" => vec![
            part(44., 46., 8., 30., wood),
            part(26., 16., 44., 34., leaf).rounded_full(),
            part(38., 26., 8., 8., p.brass).rounded_full(),
            part(54., 34., 8., 8., p.brass).rounded_full(),
        ],
        "sundial" => vec![
            part(24., 30., 48., 48., stone).rounded_full(),
            part(46., 34., 4., 22., p.ink_3),
        ],
        "archway" => vec![
            part(20., 22., 12., 54., stone),
            part(64., 22., 12., 54., stone),
            part(20., 14., 56., 12., stone),
        ],
        "well" => vec![
            part(22., 34., 52., 40., stone).rounded_full(),
            part(32., 42., 32., 24., water).rounded_full(),
            part(20., 16., 56., 6., wood),
        ],
        "olive_tree" => vec![
            part(44., 44., 8., 32., wood),
            part(20., 20., 34., 28., leaf).rounded_full(),
            part(42., 12., 34., 30., leaf).rounded_full(),
        ],
        "fountain" => vec![
            part(16., 54., 64., 18., stone),
            part(22., 50., 52., 6., water),
            part(44., 22., 8., 30., stone),
            part(38., 16., 20., 8., water),
        ],
        "milestone" => vec![
            part(22., 18., 52., 58., p.brass_tint),
            part(26., 22., 44., 50., p.brass),
            part(36., 32., 24., 30., flame),
        ],
        _ => vec![part(26., 40., 44., 30., stone)],
    }
}
