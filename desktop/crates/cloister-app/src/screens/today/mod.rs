//! Today: home, as a one-screen bento (`docs/design/59-today-is-useful-at-a-glance.md`,
//! layout A). A one-line header (the date beside the day line, the Shutdown countdown under
//! its end), then a grid of tiles that fits the window with no page scroll:
//!
//! ```text
//!   Up next  Up next  Loose Ends  plan
//!   Biscuit  Deep Hrs graph       plan
//! ```
//!
//! Below 900 px wide it is two columns, and only then does the page scroll. A running Deep
//! Session takes over Today instead (`session.rs`). The app model's `TodayPage` decides
//! everything; this only draws.
//!
//! Each tile is its own part (`up_next`, `plan`, `deep_hours`, ...), so a ticket adds or fills a
//! tile without touching the others.

mod biscuit;
mod deep_hours;
mod graph;
mod header;
mod loose_ends;
mod motion;
mod plan;
mod tile;
mod up_next;

pub use biscuit::Biscuit;
use std::time::Instant;

use cloister_app_model::{Figure, FigureFrame, LooseEndLine, TodayPage, View, WarningKind};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{rating, sidebar, MainView};
use crate::theme::{space, today, Palette, PaletteExt};
use crate::ui;

/// Where each tile sits: (column, row, columns spanned, rows spanned), 1-based grid lines.
struct Place(i16, i16, u16, u16);

/// The bento's places in its four-column and its two-column form.
struct Layout {
    cols: u16,
    rows: u16,
    up_next: Place,
    loose_ends: Place,
    plan: Place,
    biscuit: Place,
    deep_hours: Place,
    graph: Place,
}

const WIDE: Layout = Layout {
    cols: 4,
    rows: 2,
    up_next: Place(1, 1, 2, 1),
    loose_ends: Place(3, 1, 1, 1),
    plan: Place(4, 1, 1, 2),
    biscuit: Place(1, 2, 1, 1),
    deep_hours: Place(2, 2, 1, 1),
    graph: Place(3, 2, 1, 1),
};

const NARROW: Layout = Layout {
    cols: 2,
    rows: 4,
    up_next: Place(1, 1, 2, 1),
    plan: Place(1, 2, 1, 2),
    deep_hours: Place(2, 2, 1, 1),
    loose_ends: Place(2, 3, 1, 1),
    biscuit: Place(1, 4, 1, 1),
    graph: Place(2, 4, 1, 1),
};

fn place(el: Div, at: &Place) -> Div {
    let Place(col, row, cols, rows) = *at;
    el.col_start(col)
        .col_span(cols)
        .row_start(row)
        .row_span(rows)
}

pub fn render(
    this: &mut MainView,
    view: &View,
    page: &TodayPage,
    key: &'static str,
    window: &mut Window,
    cx: &mut Context<MainView>,
) -> Div {
    let p = cx.palette();
    let narrow = f32::from(window.viewport_size().width) < today::TWO_COLUMNS_BELOW;

    // What changed since the last page starts moving; Today draws again until it's still.
    let now = Instant::now();
    this.today_motion
        .see(page, now, crate::cat::reduce_motion());
    if this.today_motion.moving(now) {
        window.request_animation_frame();
    }
    let changing = &this.today_motion;
    let period = this.graph_period.period();
    let drawn = Drawn {
        deep_hours: changing.figure(Figure::DeepHours, &page.deep_hours.figure, now),
        graph_total: page
            .graph
            .view(period)
            .map(|v| changing.figure(Figure::Graph(period), &v.figure, now)),
        ignition: changing
            .ignition(now)
            .map(|at| (graph::play_of(now, at), at)),
        streak: page
            .graph
            .streak
            .as_ref()
            .map(|s| changing.figure(Figure::Streak, &s.figure, now)),
        loose_ends: changing.loose_ends(&page.loose_ends.items, now),
    };
    // The now tick where it is drawn: gliding to where it is after a jump.
    let glided;
    let page = match changing.now_at(page.plan.now_at, now) {
        at if at == page.plan.now_at => page,
        at => {
            let mut drawn = page.clone();
            drawn.plan.now_at = at;
            glided = drawn;
            &glided
        }
    };
    // Tiles rise in reading order, after the header.
    let rise = |i: usize, el: Div| motion::rise(key, &i.to_string(), i, el);
    let layout = if narrow { &NARROW } else { &WIDE };

    let grid = div()
        .grid()
        .grid_cols(layout.cols)
        .grid_rows(layout.rows)
        .gap(space::S4)
        // Two columns scroll with the page: each row a tile's height.
        .when(narrow, |d| {
            d.flex_none()
                .h(today::NARROW_ROW * layout.rows as f32 + space::S4 * (layout.rows - 1) as f32)
        })
        .when(!narrow, |d| d.flex_1().min_h_0())
        .child(rise(
            1,
            place(up_next::render(view, page, &p, cx), &layout.up_next),
        ))
        .child(rise(
            2,
            place(
                loose_ends::render(&page.loose_ends, drawn.loose_ends, &p),
                &layout.loose_ends,
            ),
        ))
        .child(rise(
            3,
            place(plan::render(&page.plan, &p, cx), &layout.plan),
        ))
        .child(rise(
            4,
            place(
                biscuit::render(this, &page.biscuit, &p, cx),
                &layout.biscuit,
            ),
        ))
        .child(rise(
            5,
            place(
                deep_hours::render(&page.deep_hours, drawn.deep_hours, &p),
                &layout.deep_hours,
            ),
        ))
        .child(rise(
            6,
            place(
                graph::render(
                    &page.graph,
                    period,
                    drawn.graph_total,
                    drawn.streak,
                    drawn.ignition,
                    &p,
                    cx,
                ),
                &layout.graph,
            ),
        ));

    let column = div()
        .w_full()
        .when(!narrow, |d| d.h_full())
        .px(space::S6)
        .py(space::S6)
        .flex()
        .flex_col()
        .gap(space::S4)
        .child(rise(0, header::render(page, &p)))
        .children(strip(this, view, page, &p, cx).map(|s| motion::rise(key, "strip", 0, s)))
        .child(grid);

    let side = sidebar::render(this, view, cx);
    div().size_full().flex().child(side).child(
        div()
            .id("today")
            .flex_1()
            .min_w_0()
            .h_full()
            .when(narrow, |d| d.overflow_y_scroll())
            .child(column),
    )
}

/// What `TodayMotion` says to draw now, taken before the tiles borrow the view.
struct Drawn {
    deep_hours: FigureFrame,
    /// The Week's, Month's or Year's total; Today has none.
    graph_total: Option<FigureFrame>,
    streak: Option<FigureFrame>,
    /// Today's Daily Target met while Today is open: which play, and how far along.
    ignition: Option<(u64, std::time::Duration)>,
    loose_ends: Vec<LooseEndLine>,
}

/// What's wrong, and the latest notice: above the tiles, and only when there is something.
fn strip(
    this: &mut MainView,
    view: &View,
    page: &TodayPage,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Option<Div> {
    let notice = this.cloister.read(cx).notice.clone();
    let warnings = warnings(this, view, page, p, cx);
    if warnings.is_empty() && notice.is_none() {
        return None;
    }
    Some(
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::S2)
            .children(warnings)
            .children(notice.map(|n| {
                div()
                    .id("notice")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cloister.update(cx, |c, cx| c.dismiss_notice(cx));
                    }))
                    .child(ui::notice(p, &n))
            })),
    )
}

/// One notice per warning; a Depth Rating owed brings its prompt, so it can be given here.
fn warnings(
    this: &mut MainView,
    view: &View,
    page: &TodayPage,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Vec<Div> {
    let mut out = vec![];
    for warning in &page.warnings {
        out.push(ui::notice(
            p,
            &cloister_app_model::Notice::what_is_so(&warning.text),
        ));
        if warning.kind == WarningKind::DepthRatingOwed {
            if let Some(prompt) = &view.rating {
                out.push(rating::card(this, prompt, cx));
            }
        }
    }
    out
}
