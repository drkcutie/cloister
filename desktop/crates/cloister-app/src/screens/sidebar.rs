//! The sidebar beside every screen except the running Deep Session: the wordmark, the
//! screens (from the model's `Navigation::sidebar`, each with its Phosphor icon, filled when
//! selected; Settings is one of them), this week's Deep Hours and, when signed in, whether
//! this Device is online, then your Cat in its spot at the bottom (#51).
//!
//! Built on gpui-kit's `Sidebar`: the wordmark is its header, the screens a `SidebarMenu`,
//! this week's record a [`Record`] (our own `SidebarItem`, so it scrolls with the screens),
//! and the sync status and the Cat its footer. Colours come from the theme (`theme.rs`).

use cloister_app_model::{format, View};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarItem, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{Collapsible, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::icons::Phosphor;
use crate::theme::{radius, space, PaletteExt, Type};
use crate::ui;

/// The sidebar's width.
const WIDTH: Pixels = px(240.);
/// What the sidebar's own 12 px inset leaves to reach the design's 20 px edge, so every row's
/// content lines up 32 px in (20 + the row's `S3`).
const INSET: Pixels = px(8.);
/// Between the wordmark, the screens and the record.
const GAP: Pixels = px(28.);

/// Where a screen's column sits in the space beside the sidebar (#55). It is always centred
/// across; a page that is taller than the window starts at the top and scrolls.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// Centred top to bottom while it fits.
    Centre,
    /// From the top: screens whose height changes under the pointer (Settings' tabs) or
    /// that are worked in like a sheet (the Schedule).
    Top,
}

/// `content` with the sidebar on its left; the content scrolls. When `key` changes the
/// content arrives ([`ui::fade_in`]); the sidebar stays still.
pub fn with_sidebar(
    this: &mut MainView,
    view: &View,
    key: impl Into<ElementId>,
    align: Align,
    content: Div,
    cx: &mut Context<MainView>,
) -> Div {
    div()
        .size_full()
        .flex()
        .child(render(this, view, cx))
        .child(
            div()
                .id("screen-scroll")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .w_full()
                        .min_h(relative(1.))
                        .flex()
                        .flex_col()
                        .when(align == Align::Centre, |d| d.justify_center())
                        .child(ui::fade_in(key, content)),
                ),
        )
}

pub fn render(this: &mut MainView, view: &View, cx: &mut Context<MainView>) -> AnyElement {
    // The teal panel's own colours (`theme::Side`).
    let p = cx.palette().on_side();
    let sync = this.cloister.read(cx).sync_status();
    let entries = this.nav.sidebar().into_iter().map(|entry| {
        let screen = entry.screen;
        let icon_color = if entry.selected { p.accent } else { p.ink_3 };
        let mut label = StyleRefinement::default();
        if entry.selected {
            label = label.font_weight(FontWeight::SEMIBOLD);
        }
        SidebarMenuItem::new(entry.label)
            .icon(
                Icon::new(Phosphor(entry.icon, entry.weight()))
                    .with_size(px(20.))
                    .text_color(icon_color),
            )
            .active(entry.selected)
            .cursor_pointer()
            .label_style(label)
            // 40 px rows (the component's own are 28): `min_h` holds over its fixed height.
            .min_h(px(40.))
            .rounded(radius::NAV)
            .px(space::S3)
            .gap_x(space::S3)
            .text_size(px(15.))
            .on_click(cx.listener(move |this, _, window, cx| this.show(screen, window, cx)))
    });
    let screens = SidebarMenu::new()
        .children(entries)
        .px(INSET)
        .pt(GAP - px(12.))
        .gap(px(2.));
    let record = Record {
        deep_hours: format::hours(view.deep_hours_this_week).into(),
        quit_social_ends: view.quit_social_ends.map(|ends| {
            let zone = this.cloister.read(cx).today().zone();
            format!("Ends {}.", format::day(ends, &zone)).into()
        }),
    };
    let footer = div()
        .w_full()
        .px(INSET)
        .pb(px(16.))
        .flex()
        .flex_col()
        .gap(GAP)
        .children(sync.map(|s| {
            div().px(space::S3).child(ui::status(
                &p,
                s.label(),
                s == cloister_sync::SyncStatus::Online,
            ))
        }))
        // The Cat's spot: always the very bottom, left-aligned with the entries.
        .child(
            div()
                .px(space::S3)
                .child(this.cat_figure(56., "sidebar", cx)),
        );
    Sidebar::<Block>::new("sidebar")
        .collapsible(SidebarCollapsible::None)
        .w(WIDTH)
        .header(
            div()
                .pt(px(16.))
                .px(INSET + space::S3)
                .child(ui::wordmark(&p, 26.)),
        )
        .child(Block::Screens(Box::new(screens)))
        .child(Block::Record(record))
        .footer(footer)
        .into_any_element()
}

/// What the sidebar's scrolling part holds: the screens, then this week's record.
#[derive(Clone)]
enum Block {
    Screens(Box<SidebarMenu>),
    Record(Record),
}

impl Collapsible for Block {
    fn collapsed(self, collapsed: bool) -> Self {
        match self {
            Block::Screens(menu) => Block::Screens(Box::new(menu.collapsed(collapsed))),
            record => record,
        }
    }

    fn is_collapsed(&self) -> bool {
        match self {
            Block::Screens(menu) => menu.is_collapsed(),
            Block::Record(_) => false,
        }
    }
}

impl SidebarItem for Block {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        match self {
            Block::Screens(menu) => menu.render(id, window, cx).into_any_element(),
            Block::Record(record) => record.render(cx).into_any_element(),
        }
    }
}

/// This week's Deep Hours and, while one runs, when the Quit-Social Block ends. Not a menu:
/// nothing here is clicked, so it is drawn as type, not as a gpui-kit row.
#[derive(Clone)]
struct Record {
    deep_hours: SharedString,
    quit_social_ends: Option<SharedString>,
}

impl Record {
    fn render(self, cx: &App) -> Div {
        let p = cx.palette().on_side();
        div()
            .pt(GAP)
            .px(INSET + space::S3)
            .flex()
            .flex_col()
            .gap(GAP)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(ui::eyebrow(&p, "Deep Hours"))
                    .child(
                        Type::Figure(20.)
                            .apply(div())
                            .text_color(p.accent)
                            .child(self.deep_hours),
                    )
                    .child(
                        Type::Label
                            .apply(div())
                            .font_weight(FontWeight::NORMAL)
                            .text_color(p.ink_2)
                            .child("this week"),
                    ),
            )
            .children(self.quit_social_ends.map(|ends| {
                div()
                    .flex()
                    .flex_col()
                    .gap(space::S2)
                    .child(ui::tag(&p, "Quit-Social Block"))
                    .child(
                        Type::Label
                            .apply(div())
                            .font_weight(FontWeight::NORMAL)
                            .text_color(p.ink_2)
                            .child(ends),
                    )
            }))
    }
}
