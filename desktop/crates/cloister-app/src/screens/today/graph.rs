//! The graph tile (#69, doc 60 round 6, "Ignition"): four tabs, Today · Week · Month · Year,
//! and the graph's ⓘ, then
//!
//! - **Today**: today's Deep Hours as one big figure, a line saying how far it is from this
//!   Device's Daily Target (ADR 0012), and the Ignition bar: an hour segment up to the target
//!   (or past it, in brass), labelled under it. When today meets the target while Today is open,
//!   a light runs down the segments, the bar lifts, embers rise past the figure and the
//!   dachshund appears and hops (`goal-met`, ADR 0011), then holds its proud still.
//! - **Week, Month, Year**: the total, then a tally row per day, week or month (an hour a mark,
//!   groups of five crossed in brass), a brass dot on a day that met the target.
//!
//! The Streak and the cloister glance stay under it. The model's `GraphTile` and
//! `TodayMotion` decide all of it; the tab shown is this Device's remembered choice.
//!
//! The tabs are gpui-kit's underline `TabBar`; the bar, the tally marks and the embers are
//! hand-drawn because no component draws them (doc 60).

use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use cloister_app_model::{
    FigureFrame, GraphPeriod, GraphRow, GraphTile, GraphView, HourSegment, Info, TodayGraph,
};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::MainView;
use super::{motion, tile};
use crate::dachshund;
use crate::theme::{depth, radius, space, today, Palette, Type, MONO};

/// The Today figure's size, and its "h" and "m".
const TODAY_FIGURE: f32 = 44.;
const TODAY_UNIT: f32 = 18.;
/// The Ignition bar's height and the gap between its segments.
const BAR: Pixels = px(14.);
const SEGMENT_GAP: Pixels = px(4.);
/// The hour labels under the bar: their size and the room each is centred in.
const MARK_TEXT: Pixels = px(11.);
const MARK_ROOM: f32 = 80.;
/// The dachshund beside the figure once the target is met.
const DOG: Pixels = px(64.);
/// A tally row's label and figure columns, its mark height and stroke.
const ROW_LABEL: Pixels = px(36.);
const ROW_FIGURE: Pixels = px(44.);

/// The light running down the segments: each lights `LIGHT_STEP` after the last, for `LIGHT`.
const LIGHT_STEP: f32 = 0.09;
const LIGHT: f32 = 0.9;
/// Embers, and how long each rises.
const EMBERS: usize = 40;
const EMBER_RISE: f32 = 1.6;

/// Which play of the target moment `elapsed` into it at `now` is, so the dachshund's clip
/// starts from its first frame each time.
pub fn play_of(now: Instant, elapsed: Duration) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (now - elapsed).hash(&mut h);
    h.finish()
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    graph: &GraphTile,
    period: GraphPeriod,
    total_figure: Option<FigureFrame>,
    streak_figure: Option<FigureFrame>,
    ignition: Option<(u64, Duration)>,
    p: &Palette,
    cx: &mut Context<MainView>,
) -> Div {
    let body = match graph.view(period).zip(total_figure) {
        Some((view, figure)) => tallies(view, figure, p),
        None => today_view(&graph.today, ignition, p),
    };
    tile::tile(p)
        .gap(space::S3)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(tabs(period, cx))
                .child(tile::info("info-graph", graph.info, p)),
        )
        .child(body)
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

/// Today · Week · Month · Year: choosing one remembers it on this Device.
fn tabs(period: GraphPeriod, cx: &mut Context<MainView>) -> TabBar {
    TabBar::new("graph-tabs")
        .underline()
        .small()
        .selected_index(
            GraphPeriod::ALL
                .iter()
                .position(|p| *p == period)
                .unwrap_or(0),
        )
        .children(GraphPeriod::ALL.map(|each| {
            Tab::new()
                .label(each.label())
                .when(each == period, |t| t.font_weight(FontWeight::SEMIBOLD))
        }))
        .on_click(cx.listener(|this, ix: &usize, _, cx| {
            if let Some(&period) = GraphPeriod::ALL.get(*ix) {
                this.graph_period.set(period);
                cx.notify();
            }
        }))
}

// ---- Today ----------------------------------------------------------------------------------

/// The figure, the line, the bar; the dachshund once the target is met; embers while the
/// target moment plays. `ignition`: which play, and how far along it is.
fn today_view(t: &TodayGraph, ignition: Option<(u64, Duration)>, p: &Palette) -> Div {
    let at = ignition.map(|(_, at)| at.as_secs_f32());
    let segments = t.segments.len();
    // The light reaches the end of the bar here; the bar lifts and the line comes in then.
    let flare = segments as f32 * LIGHT_STEP;
    // GPUI lines boxes up by their edges, not their baselines: the small unit is lifted by the
    // difference in the two sizes' descents so it sits on the figure's baseline.
    let unit = |text: &str| {
        Type::Figure(TODAY_UNIT)
            .apply(div())
            .pb(px((TODAY_FIGURE - TODAY_UNIT) * 0.2))
            .text_color(p.ink_3)
            .child(text.to_string())
    };
    let figure = div()
        .flex()
        .items_end()
        .child(
            Type::Figure(TODAY_FIGURE)
                .apply(div())
                .text_color(p.ink)
                .child(t.hours.clone()),
        )
        .child(unit("h"))
        .child(div().w(space::S1))
        .child(
            Type::Figure(TODAY_FIGURE)
                .apply(div())
                .text_color(p.ink)
                .child(t.minutes.clone()),
        )
        .child(unit("m"));
    let dog = t.met.then(|| {
        // It appears with the moment (fading in as it starts its hop), else it is just there.
        let appear = at.map_or(1., |s| (s / 0.26).min(1.));
        div()
            .flex_none()
            .size(DOG)
            .opacity(appear)
            .child(dachshund::played(
                &dachshund::GOAL_MET,
                ignition,
                dachshund::GOAL_MET_LENGTH,
            ))
    });
    let line_in = at.map_or(1., |s| ((s - flare) / 0.4).clamp(0., 1.));
    let line = Type::Body
        .apply(div())
        .font_family(crate::theme::SERIF)
        .text_size(px(16.))
        .line_height(px(21.))
        .when(t.met, |d| d.italic().text_color(p.brass))
        .when(!t.met, |d| d.text_color(p.ink_2))
        .opacity(line_in)
        .child(t.line.clone());
    // The bar lifts 3 px as the light reaches its end, and settles.
    let lift = at.map_or(0., |s| {
        let k = ((s - flare + 0.1) / 0.7).clamp(0., 1.);
        3. * (k * std::f32::consts::PI).sin()
    });
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .justify_center()
        .gap(space::S2)
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .gap(space::S2)
                .child(figure)
                .children(dog),
        )
        .child(line)
        .child(
            div()
                .relative()
                .top(px(-lift))
                .mt(space::S4)
                .child(bar(&t.segments, at, p))
                .child(marks(t, p)),
        )
        .children(at.map(|s| embers(s, flare, p)))
}

/// The Ignition bar: a segment per hour, filled as worked (depth 4 when whole, depth 3 for the
/// hour you're in, brass past the target), the target's hours over a sunk track.
fn bar(segments: &[HourSegment], at: Option<f32>, p: &Palette) -> Div {
    div()
        .flex()
        .gap(SEGMENT_GAP)
        .h(BAR)
        .children(segments.iter().enumerate().map(|(i, s)| {
            let fill = if s.past_target {
                p.brass
            } else if s.filled < 60 {
                depth(3)
            } else {
                depth(4)
            };
            // The light: brass, then the flame, then back, this segment's turn.
            let fill = at.map_or(fill, |t| {
                light(fill, (t - i as f32 * LIGHT_STEP) / LIGHT, p)
            });
            div()
                .flex_1()
                .relative()
                .h_full()
                .rounded(radius::SMALL)
                .when(!s.past_target, |d| d.bg(p.sunk))
                .when(s.filled > 0, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(relative(f32::from(s.filled) / 60.))
                            .rounded(radius::SMALL)
                            .bg(fill),
                    )
                })
        }))
}

/// `base` as the light passes over it at `k` (0 to 1 through its turn): brass at 0.3, the
/// flame at 0.5, back to `base` by the end.
fn light(base: Hsla, k: f32, p: &Palette) -> Hsla {
    let mix = |a: Hsla, b: Hsla, t: f32| a.blend(b.opacity(t.clamp(0., 1.)));
    match k {
        k if !(0. ..1.).contains(&k) => base,
        k if k < 0.3 => mix(base, p.brass, k / 0.3),
        k if k < 0.5 => mix(p.brass, p.art.flame, (k - 0.3) / 0.2),
        k => mix(p.art.flame, base, (k - 0.5) / 0.5),
    }
}

/// "0", "1", ... "6h target" under the bar, each at its hour; the target's in brass.
fn marks(t: &TodayGraph, p: &Palette) -> Div {
    let hours = t.segments.len().max(1) as f32;
    let last = t.marks.len().saturating_sub(1);
    let target = t.marks.iter().position(|m| m.target);
    div()
        .relative()
        .h(px(18.))
        .mt(space::S1)
        .children(t.marks.iter().enumerate().filter_map(|(i, m)| {
            // The target's label is long: it takes the room of the hours either side of it.
            if i > 0 && target.is_some_and(|at| at.abs_diff(i) == 1) {
                return None;
            }
            let text = div()
                .font_family(MONO)
                .text_size(MARK_TEXT)
                .text_color(if m.target { p.brass } else { p.ink_3 })
                .when(m.target, |d| d.font_weight(FontWeight::MEDIUM))
                .child(m.text.clone());
            let at = m.hour as f32 / hours;
            let placed = div().absolute().top_0();
            Some(if i == 0 {
                placed.left_0().child(text)
            } else if i == last && m.hour as f32 >= hours {
                placed.right_0().child(text)
            } else {
                placed
                    .left(relative(at))
                    .ml(px(-MARK_ROOM / 2.))
                    .w(px(MARK_ROOM))
                    .flex()
                    .justify_center()
                    .child(text)
            })
        }))
}

/// Embers rising off the bar past the figure, `at` seconds into the moment, from the flare.
fn embers(at: f32, flare: f32, p: &Palette) -> Div {
    let p = *p;
    div().absolute().inset_0().child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                for i in 0..EMBERS {
                    let r = |salt: u32| hash01(i as u32, salt);
                    let start = flare - 0.15 + r(1) * 0.45;
                    let k = (at - start) / (EMBER_RISE * (0.7 + 0.5 * r(2)));
                    if !(0. ..1.).contains(&k) {
                        continue;
                    }
                    let ease = 1. - (1. - k).powi(2);
                    let x = r(3) * w + (r(4) - 0.5) * 40. * ease;
                    // From the bar, near the bottom, up through the figure.
                    let y = h - 28. - ease * h * (0.55 + 0.35 * r(5));
                    let size = 2. + 4. * r(6);
                    let color = if r(7) < 0.5 { p.brass } else { p.art.flame };
                    let fade = if k < 0.15 {
                        k / 0.15
                    } else {
                        1. - (k - 0.15) / 0.85
                    };
                    let b = Bounds {
                        origin: point(
                            bounds.origin.x + px(x - size / 2.),
                            bounds.origin.y + px(y - size / 2.),
                        ),
                        size: size2(size),
                    };
                    window.paint_quad(
                        fill(b, color.opacity(fade.clamp(0., 1.))).corner_radii(px(size / 2.)),
                    );
                }
            },
        )
        .size_full(),
    )
}

fn size2(s: f32) -> Size<Pixels> {
    size(px(s), px(s))
}

/// A fixed pseudo-random 0..1 for ember `i`, so each frame draws the same embers.
fn hash01(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.
}

// ---- Week, Month, Year ----------------------------------------------------------------------

/// The total ("6 of 15 Deep Hours this week"), then a tally row each.
fn tallies(view: &GraphView, figure: FigureFrame, p: &Palette) -> Div {
    let year = view.period == GraphPeriod::Year;
    let groups = view
        .rows
        .iter()
        .map(|r| (r.minutes / 300) + 1)
        .max()
        .unwrap_or(1) as f32;
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(space::S2)
        .child(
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
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .justify_between()
                .children(
                    view.rows
                        .iter()
                        .enumerate()
                        .map(|(i, r)| row(view.period, i, r, groups, year, p)),
                ),
        )
}

/// One row: its label, its tally, its figure; highlighted when it holds today, empty when to
/// come, its hover text after a short rest.
fn row(
    period: GraphPeriod,
    i: usize,
    r: &GraphRow,
    groups: f32,
    small: bool,
    p: &Palette,
) -> Stateful<Div> {
    let p2 = *p;
    let minutes = r.minutes;
    let met = r.target_met;
    let label_color = if r.rest_day || r.future {
        p.ink_3
    } else {
        p.ink_2
    };
    let id = SharedString::from(format!("graph-row-{}-{i}", period.label()));
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(space::S2)
        .px(space::S1)
        .rounded(radius::SMALL)
        .when(r.today, |d| d.bg(p.brass_tint))
        .when(r.future, |d| d.opacity(0.5))
        .child(
            div()
                .w(ROW_LABEL)
                .flex_none()
                .font_family(MONO)
                .text_size(MARK_TEXT)
                .text_color(label_color)
                .when(r.today, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(r.label.clone()),
        )
        .child(
            div().flex_1().h(px(if small { 14. } else { 20. })).child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        tally(bounds, minutes, met, groups, small, &p2, window)
                    },
                )
                .size_full(),
            ),
        )
        .child(
            div()
                .w(ROW_FIGURE)
                .flex_none()
                .flex()
                .justify_end()
                .font_family(MONO)
                .text_size(MARK_TEXT)
                .text_color(p.ink_2)
                .when(!r.future, |d| d.child(r.figure.clone())),
        )
        .when_some(r.hover.clone(), |d, text| {
            d.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
}

/// An hour a stroke, the fifth of each group crossing the four before it in brass; a half
/// stroke for a last half hour; a brass dot when the day met the Daily Target. The marks are
/// spaced to fit the longest row (`groups` of five).
fn tally(
    bounds: Bounds<Pixels>,
    minutes: i64,
    met: bool,
    groups: f32,
    small: bool,
    p: &Palette,
    window: &mut Window,
) {
    let (x0, y0) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let h = f32::from(bounds.size.height);
    let w = f32::from(bounds.size.width) - 12.;
    let (gap, group_gap) = if small { (4.6, 7.) } else { (6.5, 9.) };
    let unit = (w / (groups * (4. * gap + group_gap))).min(1.);
    let (gap, group_gap) = (gap * unit, group_gap * unit);
    let group_w = 4. * gap + group_gap;
    let stroke = if small { 1.7 } else { 2.2 };
    let line = |window: &mut Window, a: (f32, f32), b: (f32, f32), color: Hsla| {
        let mut path = PathBuilder::stroke(px(stroke));
        path.move_to(point(px(x0 + a.0), px(y0 + a.1)));
        path.line_to(point(px(x0 + b.0), px(y0 + b.1)));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    let whole = minutes / 60;
    let at = |k: i64| (k % 5, 2. + (k / 5) as f32 * group_w);
    for k in 0..whole {
        let (j, gx) = at(k);
        if j < 4 {
            let x = gx + j as f32 * gap;
            line(window, (x, 1.), (x, h - 1.), depth(4));
        } else {
            line(
                window,
                (gx - gap * 0.5, h * 0.78),
                (gx + 3.5 * gap, h * 0.2),
                p.brass,
            );
        }
    }
    if minutes % 60 >= 30 {
        let (j, gx) = at(whole);
        if j < 4 {
            let x = gx + j as f32 * gap;
            line(window, (x, h * 0.5), (x, h - 1.), depth(4));
        }
    }
    if met {
        let last = (whole - 1).max(0);
        let (j, gx) = at(last);
        let x = gx + (j.min(3) + 1) as f32 * gap + 3.;
        let r = 3.;
        let b = Bounds {
            origin: point(px(x0 + x - r), px(y0 + 1.)),
            size: size2(2. * r),
        };
        window.paint_quad(fill(b, p.brass).corner_radii(px(r)));
    }
}
