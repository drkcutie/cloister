//! The graph tile: Week · Month · Year (doc 59, R9 to R11). The switch and the graph's ⓘ, the
//! period's total, the squares (shaded on the depth ramp, Rest Days outlined, today ringed in
//! brass, each with its hover text), then the Streak with its ⓘ and the cloister glance. The
//! model's `GraphTile` decides all of it; the period shown is this Device's remembered choice.
//! On arrival the squares fill in one after another (#68); the total and the Streak count up
//! when they change.

use cloister_app_model::{Arrive, FigureFrame, GraphCell, GraphPeriod, GraphTile, GraphView, Info};
use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::MainView;
use super::{motion, tile};
use crate::theme::{depth, ink_on_depth, radius, space, today, Palette, Type};

pub fn render(
    graph: &GraphTile,
    period: GraphPeriod,
    total_figure: FigureFrame,
    streak_figure: Option<FigureFrame>,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Div {
    let view = graph.view(period);
    tile::tile(p)
        .gap(space::S2)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(switch(period, cx))
                .child(tile::info("info-graph", graph.info, p)),
        )
        .child(total(view, total_figure, p))
        .child(squares(view, p))
        .child(div().flex_1())
        .children(graph.streak.as_ref().zip(streak_figure).map(|(s, figure)| {
            div()
                .flex()
                .items_baseline()
                .gap(space::S2)
                .child(motion::figure(today::STREAK_FIGURE, figure, p.brass, p))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::S1)
                        .child(Type::Label.apply(div()).text_color(p.ink_2).child(s.label))
                        .child(tile::info("info-streak", Info::Streak, p)),
                )
        }))
        .children(graph.cloister.as_ref().map(|g| {
            div()
                .flex()
                .items_center()
                .gap(space::S2)
                .child(
                    div()
                        .flex()
                        .gap(space::S1)
                        .children(g.initials.iter().map(|i| {
                            div()
                                .size(today::INITIAL)
                                .rounded(radius::SMALL)
                                .bg(p.sunk)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(today::INITIAL_TEXT)
                                .text_color(p.ink_2)
                                .child(i.clone())
                        })),
                )
                .child(
                    Type::Label
                        .apply(div())
                        .text_color(p.ink_2)
                        .child(g.text.clone()),
                )
        }))
}

/// Week · Month · Year: choosing one remembers it on this Device.
fn switch(period: GraphPeriod, cx: &mut Context<MainView>) -> ButtonGroup {
    ButtonGroup::new("graph-period")
        .outline()
        .xsmall()
        .children(GraphPeriod::ALL.map(|each| {
            Button::new(SharedString::from(format!("graph-{}", each.label())))
                .cursor_pointer()
                .label(each.label())
                .selected(each == period)
        }))
        .on_click(cx.listener(|this, clicked: &Vec<usize>, _, cx| {
            if let Some(&i) = clicked.first() {
                this.graph_period.set(GraphPeriod::ALL[i]);
                cx.notify();
            }
        }))
}

/// "6 of 15 Deep Hours this week": the figure large, its words after it.
fn total(view: &GraphView, figure: FigureFrame, p: &Palette) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(space::S2)
        .child(motion::figure(today::GRAPH_TOTAL_FIGURE, figure, p.ink, p))
        .child(
            Type::Label
                .apply(div())
                .text_color(p.ink_2)
                .child(view.label.clone()),
        )
}

/// How tall a square is in each period.
fn square_height(period: GraphPeriod) -> Pixels {
    match period {
        GraphPeriod::Week => today::SQUARE_WEEK,
        GraphPeriod::Month => today::SQUARE_MONTH,
        GraphPeriod::Year => today::SQUARE_YEAR,
    }
}

fn squares(view: &GraphView, p: &Palette) -> Div {
    let small = |text: &str| {
        div()
            .flex_1()
            .text_center()
            .text_size(today::SQUARE_NAME_TEXT)
            .text_color(p.ink_3)
            .child(text.to_string())
    };
    let mut places: Vec<Option<(usize, &GraphCell)>> = vec![None; view.lead];
    places.extend(view.cells.iter().enumerate().map(Some));
    let height = square_height(view.period);
    let gap = if view.period == GraphPeriod::Month {
        today::SQUARE_MONTH_GAP
    } else {
        space::S1
    };
    let rows = places.chunks(view.columns).map(|row| {
        let mut row: Vec<Div> = row
            .iter()
            .map(|place| match place {
                Some((i, cell)) => square(*i, cell, view.period, height, p),
                None => div().flex_1().h(height),
            })
            .collect();
        // A short last row keeps the columns' widths.
        row.resize_with(view.columns, || div().flex_1().h(height));
        div().flex().gap(gap).children(row)
    });
    div()
        .flex()
        .flex_col()
        .gap(gap)
        .when(!view.heading.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .gap(gap)
                    .children(view.heading.iter().map(|h| small(h))),
            )
        })
        .children(rows)
        // The Week names its days under the squares.
        .when(view.period == GraphPeriod::Week, |d| {
            d.child(
                div()
                    .flex()
                    .gap(gap)
                    .children(view.cells.iter().map(|c| small(&c.name))),
            )
        })
}

/// One square: its shade on the depth ramp (the sunk tone for none), outlined on a Rest Day,
/// ringed in brass today, empty while still to come; its hover text after a short rest.
/// On arrival (and when the period changes) it fills in, `i`th in reading order.
fn square(i: usize, cell: &GraphCell, period: GraphPeriod, height: Pixels, p: &Palette) -> Div {
    let level = cell.shade.level();
    let fill = if cell.future || (cell.rest_day && level == 0) {
        transparent_black()
    } else if level == 0 {
        p.sunk
    } else {
        depth(level)
    };
    let id = SharedString::from(format!("graph-{}", cell.date));
    let inner = div()
        .id(id)
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::SMALL)
        .bg(fill)
        .when(cell.rest_day || cell.future, |d| {
            d.border_1().border_color(p.sunk)
        })
        .when(cell.today, |d| d.border_2().border_color(p.brass))
        // A Month's squares carry their day, a Year's their month.
        .when(period != GraphPeriod::Week, |d| {
            d.child(
                div()
                    .font_family(crate::theme::MONO)
                    .text_size(today::SQUARE_FIGURE_TEXT)
                    .text_color(if level >= 3 {
                        ink_on_depth(level, p)
                    } else {
                        p.ink_3
                    })
                    .child(cell.name.clone()),
            )
        })
        .when_some(cell.hover.clone(), |d, text| {
            d.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        });
    let fill = SharedString::from(format!("graph-fill-{}-{}", period.label(), cell.date));
    div().flex_1().min_w_0().h(height).child(motion::arrive(
        fill,
        Arrive::Square(i),
        div().size_full().child(inner),
        |el, t| el.opacity(t),
    ))
}
