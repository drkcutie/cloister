//! Design tokens, defined once. Every colour, size, radius and duration on screen comes from
//! here (spec #1, "UI and design system"). Corners are soft, from the radius tokens; enclosure
//! is drawn with tone and a 1px line, or for tiles a faint soft lift (ADR 0009): no hard
//! shadows, blur or gradients, and no red anywhere. Tonal gradients
//! and grain are allowed only on illustrated surfaces (the Garden, the Cat, the celebration
//! layer; ADR 0006), never on controls.

use std::borrow::Cow;
use std::time::Duration;

use gpui_kit::component::Theme as KitTheme;
use gpui_kit::*;

/// The colours of one theme. Day runs from Workday Start to Shutdown Time; Night covers
/// Evening Lockdown and Rest Days.
#[derive(Clone, Copy)]
pub struct Palette {
    pub ground: Hsla,
    pub surface: Hsla,
    /// Sunk and raised areas ("what is so" notices). The sidebar has its own, [`Side`].
    pub sunk: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub ink_2: Hsla,
    pub ink_3: Hsla,
    /// Depth 4 by day.
    pub accent: Hsla,
    /// Records and eyebrows.
    pub brass: Hsla,
    pub brass_tint: Hsla,
    /// Brass on a Depth 5 band.
    pub brass_on_deep: Hsla,
    /// Text on Depth 3 to 5.
    pub on_deep: Hsla,
    /// The illustrated surfaces' colours.
    pub art: Art,
    /// The sidebar's own colours: a deep teal panel beside every screen.
    pub side: Side,
}

/// The sidebar panel's colours. Its warm figures (Deep Hours, the selected screen's icon) take
/// the dachshund's coat, so the brand colour lives beside every screen.
#[derive(Clone, Copy)]
pub struct Side {
    pub ground: Hsla,
    /// The selected screen's row.
    pub selected: Hsla,
    pub ink: Hsla,
    pub ink_2: Hsla,
    /// The dog's gold: Deep Hours, labels, the selected screen's icon.
    pub gold: Hsla,
    pub line: Hsla,
}

/// The colours of the illustrated surfaces only (the Cat, the Garden's pieces and sky, the
/// celebration layer; ADR 0006), by Day and Night. Never on controls.
#[derive(Clone, Copy)]
pub struct Art {
    /// The Cat's coat, and its darker markings.
    pub fur: Hsla,
    pub fur_shade: Hsla,
    /// What the Cat sleeps on.
    pub cushion: Hsla,
    /// The band of sky over the Garden.
    pub sky: Hsla,
    pub stone: Hsla,
    pub wood: Hsla,
    pub leaf: Hsla,
    pub water: Hsla,
    /// A lantern's flame.
    pub flame: Hsla,
    /// The celebration's lamp posts.
    pub lamp_post: Hsla,
}

impl Global for Palette {}

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

/// The Day ink: the logo's deep navy-teal outline. Also dark text on light depths, and the hue
/// of the soft lift.
const DAY_INK: u32 = 0x022634;

/// The soft lift a tile stands on (ADR 0009): a faint, wide shadow in the Day ink's hue, never
/// hard or coloured.
pub fn lift() -> Vec<BoxShadow> {
    let ink = |alpha| hex(DAY_INK).opacity(alpha);
    vec![
        BoxShadow {
            color: ink(0.04),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: ink(0.06),
            offset: point(px(0.), px(8.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

impl Palette {
    pub fn day() -> Self {
        Palette {
            // Warm paper: cream pages, caramel-tinted lines; ink is the logo's deep navy-teal outline.
            ground: hex(0xF4EEE4),
            surface: hex(0xFCF9F4),
            sunk: hex(0xEADFCF),
            line: hex(0xDCCFBD),
            ink: hex(DAY_INK),
            ink_2: hex(0x3B5961),
            ink_3: hex(0x4A646B),
            accent: depth(4),
            brass: hex(0x8C5222),
            brass_tint: hex(0xF1E2CC),
            brass_on_deep: hex(0xFED372),
            on_deep: hex(0xFCF9F4),
            art: Art {
                fur: hex(0xEFA966),
                fur_shade: hex(0xB9773F),
                cushion: hex(0xEADFCF),
                sky: depth(1),
                stone: hex(0xB9B3A6),
                wood: hex(0x8A6A44),
                leaf: depth(2),
                water: depth(1),
                flame: hex(0xEFE7D3),
                lamp_post: hex(0x5E6B68),
            },
            side: Side {
                ground: depth(5),
                selected: hex(0x095256),
                ink: hex(0xF4EEE4),
                ink_2: hex(0xBFD9D3),
                gold: hex(0xFED372),
                line: hex(0x0E4A4E),
            },
        }
    }

    /// Evening Lockdown and Rest Days. The app settles into it at Shutdown Time.
    pub fn night() -> Self {
        Palette {
            ground: hex(0x071A1B),
            surface: hex(0x0C2426),
            sunk: hex(0x113032),
            line: hex(0x1C4346),
            ink: hex(0xE4EFEC),
            ink_2: hex(0xA7C2BC),
            ink_3: hex(0xA7C2BC),
            accent: depth(2),
            brass: hex(0xE8C66A),
            brass_tint: hex(0x1C4346),
            brass_on_deep: hex(0xE8C66A),
            // Cream, not the night ink: E4EFEC on teal (Depth 3) is 4.0:1, this is 4.5:1.
            on_deep: hex(0xFCF9F4),
            art: Art {
                fur: hex(0xD99A5E),
                fur_shade: hex(0x9A6436),
                cushion: hex(0x16393B),
                sky: hex(0x04121A),
                stone: hex(0x5E6B68),
                wood: hex(0x5A4630),
                leaf: depth(3),
                water: depth(4),
                flame: hex(0xE8C66A),
                lamp_post: hex(0x5E6B68),
            },
            side: Side {
                ground: hex(0x05282A),
                selected: hex(0x0B3B3E),
                ink: hex(0xE4EFEC),
                ink_2: hex(0xA7C2BC),
                gold: hex(0xE8C66A),
                line: hex(0x134447),
            },
        }
    }

    /// This palette as the sidebar's content sees it: its ink, labels and accent remapped onto
    /// the teal panel, so the shared pieces (wordmark, eyebrow, status, tag) read on it.
    pub fn on_side(&self) -> Palette {
        let s = self.side;
        Palette {
            ground: s.ground,
            surface: s.selected,
            sunk: s.selected,
            line: s.line,
            ink: s.ink,
            ink_2: s.ink_2,
            ink_3: s.ink_2,
            accent: s.gold,
            brass: s.gold,
            brass_tint: s.selected,
            ..*self
        }
    }
}

impl Palette {
    /// `from` blended toward `to` by `t` (0 to 1), colour by colour.
    pub fn mix(from: &Palette, to: &Palette, t: f32) -> Palette {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: Hsla, b: Hsla| -> Hsla {
            let (a, b) = (a.to_rgb(), b.to_rgb());
            Rgba {
                r: a.r + (b.r - a.r) * t,
                g: a.g + (b.g - a.g) * t,
                b: a.b + (b.b - a.b) * t,
                a: a.a + (b.a - a.a) * t,
            }
            .into()
        };
        Palette {
            ground: lerp(from.ground, to.ground),
            surface: lerp(from.surface, to.surface),
            sunk: lerp(from.sunk, to.sunk),
            line: lerp(from.line, to.line),
            ink: lerp(from.ink, to.ink),
            ink_2: lerp(from.ink_2, to.ink_2),
            ink_3: lerp(from.ink_3, to.ink_3),
            accent: lerp(from.accent, to.accent),
            brass: lerp(from.brass, to.brass),
            brass_tint: lerp(from.brass_tint, to.brass_tint),
            brass_on_deep: lerp(from.brass_on_deep, to.brass_on_deep),
            on_deep: lerp(from.on_deep, to.on_deep),
            art: Art {
                fur: lerp(from.art.fur, to.art.fur),
                fur_shade: lerp(from.art.fur_shade, to.art.fur_shade),
                cushion: lerp(from.art.cushion, to.art.cushion),
                sky: lerp(from.art.sky, to.art.sky),
                stone: lerp(from.art.stone, to.art.stone),
                wood: lerp(from.art.wood, to.art.wood),
                leaf: lerp(from.art.leaf, to.art.leaf),
                water: lerp(from.art.water, to.art.water),
                flame: lerp(from.art.flame, to.art.flame),
                lamp_post: lerp(from.art.lamp_post, to.art.lamp_post),
            },
            side: Side {
                ground: lerp(from.side.ground, to.side.ground),
                selected: lerp(from.side.selected, to.side.selected),
                ink: lerp(from.side.ink, to.side.ink),
                ink_2: lerp(from.side.ink_2, to.side.ink_2),
                gold: lerp(from.side.gold, to.side.gold),
                line: lerp(from.side.line, to.side.line),
            },
        }
    }
}

/// The depth ramp: one hue, five depths. Also the Depth Rating scale. Built on the brand's
/// three official colours: seagrass `#5AAA95` (2), teal `#087F8C` (3) and dark teal `#095256` (4).
/// 1 selected rows and tints, 2 shallow fill, 3 focus ring, 4 commit actions and Deep Hours,
/// 5 hero bands and the committed state.
pub fn depth(level: u8) -> Hsla {
    hex(match level {
        1 => 0xCFE6E0,
        2 => 0x5AAA95,
        3 => 0x087F8C,
        4 => 0x095256,
        _ => 0x063B3E,
    })
}

/// Ink on a depth swatch: dark on 1 and 2, light on 3 to 5 (WCAG AA either way).
pub fn ink_on_depth(level: u8, palette: &Palette) -> Hsla {
    if level <= 2 {
        hex(DAY_INK)
    } else {
        palette.on_deep
    }
}

/// Spacing on a 4px base (the full scale; not every step is used yet).
#[allow(dead_code)]
pub mod space {
    use gpui_kit::{px, Pixels};
    pub const S1: Pixels = px(4.);
    pub const S2: Pixels = px(8.);
    pub const S3: Pixels = px(12.);
    pub const S4: Pixels = px(16.);
    pub const S6: Pixels = px(24.);
    pub const S8: Pixels = px(32.);
    pub const S12: Pixels = px(48.);
    pub const S16: Pixels = px(64.);
    /// Minimum touch / click target.
    pub const TARGET: Pixels = px(48.);
}

/// Corner radii: soft containers, no pills or circles (ADR 0009). Something nested inside a
/// card takes the next radius down, so inner corners stay half the outer.
pub mod radius {
    use gpui_kit::{px, Pixels};
    /// Bands and the Depth Rating.
    pub const NONE: Pixels = px(0.);
    /// Check boxes and other square controls of 24px or less, so they stay squares.
    pub const SMALL: Pixels = px(4.);
    /// Buttons, fields, tags, notices, and anything nested inside a card.
    pub const CONTROL: Pixels = px(8.);
    /// Sidebar rows: a selected row is a soft block, like a control.
    pub const NAV: Pixels = px(8.);
    /// Cards, panels and list containers.
    pub const CARD: Pixels = px(16.);
}

/// Today's bento (doc 59): the fixed sizes of its pieces.
pub mod today {
    use gpui_kit::{px, Pixels};

    /// Narrower than this (px), the bento is two columns and the page scrolls (R6 Q3).
    pub const TWO_COLUMNS_BELOW: f32 = 900.;
    /// A row's height in the two-column form, where the page scrolls.
    pub const NARROW_ROW: Pixels = px(240.);

    /// How far the day line sits below the header's top, so its band meets the date's middle.
    pub const DAY_LINE_DROP: Pixels = px(18.);
    /// The day line's band.
    pub const DAY_LINE: Pixels = px(8.);
    /// The now tick: standing over the band by [`NOW_TICK_OVER`] above and below.
    pub const NOW_TICK_HEIGHT: Pixels = px(16.);
    pub const NOW_TICK_WIDTH: Pixels = px(2.);
    pub const NOW_TICK_OVER: Pixels = px(4.);

    /// A plan row's padding above and below, and its time column.
    pub const SLOT_ROW_PAD: Pixels = px(10.);
    pub const SLOT_TIME: Pixels = px(104.);
    /// The "Deep" tag's height.
    pub const TAG: Pixels = px(20.);

    /// A Friend's initial under the graph: a small square, and its letter.
    pub const INITIAL: Pixels = px(20.);
    pub const INITIAL_TEXT: Pixels = px(11.);
    /// Biscuit's figure in their tile, px square.
    pub const BISCUIT: f32 = 112.;
    /// About a Loose End's row height (px), for one folding away to close up from. GPUI can't
    /// measure a row to animate its height, so a fold eases its max height down from this.
    pub const LOOSE_END_ROW: f32 = 40.;

    /// Figure sizes (`Type::Figure`): Deep Hours today, Up next's countdown and its deep Slot's
    /// time, the Streak, the graph's total, the Shutdown Time under the day line, and the day
    /// line's other times and a plan row's time.
    pub const DEEP_HOURS_FIGURE: f32 = 48.;
    pub const COUNTDOWN_FIGURE: f32 = 40.;
    pub const SLOT_TIME_FIGURE: f32 = 14.;
    pub const STREAK_FIGURE: f32 = 28.;
    pub const GRAPH_TOTAL_FIGURE: f32 = 22.;
    pub const SHUTDOWN_FIGURE: f32 = 13.;
    pub const SMALL_FIGURE: f32 = 12.;
}

/// Motion. Timers tick with no animation. Controls move only to answer the pointer (a press
/// sinks, #55), and an arriving screen rises a few px. The four
/// celebrations (ADR 0006) are the exception, on illustrated surfaces only; under the system's
/// reduce-motion setting each becomes a plain [`FADE`].
pub mod motion {
    use super::Duration;
    /// A new piece settling into the Garden (a Deep Session ended), ease-out.
    pub const PIECE_SETTLES: Duration = Duration::from_millis(1400);
    /// The Garden's lamps lighting one after another at "Shutdown complete", each.
    pub const LAMP_LIGHTS: Duration = Duration::from_millis(700);
    /// The gap between one lamp and the next.
    pub const LAMP_STAGGER: Duration = Duration::from_millis(350);
    /// The Weekly Review's look over the week's pieces, per piece.
    pub const LOOK_BACK: Duration = Duration::from_millis(500);
    /// A Milestone: larger and slower than a piece settling.
    pub const MILESTONE: Duration = Duration::from_millis(2400);
    /// The Cat's slow breathing loop while it sleeps (one breath).
    pub const BREATH: Duration = Duration::from_millis(4200);
    /// The Cat's idle loop: three breaths, two blinks and a tail flick (#51).
    pub const CAT_IDLE: Duration = Duration::from_millis(12_600);
    /// The Cat perking up toward a hovered main button, ease-out.
    pub const CAT_PERK: Duration = Duration::from_millis(180);
    /// The Cat settling down to sleep (and back to its resting pose), ease-in-out.
    pub const CAT_SETTLE: Duration = Duration::from_millis(900);
    /// The Cat waking and stretching, through a long stretch onto its feet.
    pub const CAT_WAKE: Duration = Duration::from_millis(1400);
    /// The Cat curling up for the night, ease-out.
    pub const CAT_CURL: Duration = Duration::from_millis(1100);
    /// State changes, ease-out.
    pub const FADE: Duration = Duration::from_millis(240);
    /// A screen, tab or step arriving: it fades in as it rises [`RISE`] px (#55), ease-out.
    pub const ARRIVE: Duration = Duration::from_millis(220);
    /// How far an arriving screen rises, in px.
    pub const RISE: f32 = 6.;
    /// An ⓘ's meaning forming like a cloud: puffs billow out of the ⓘ one after another,
    /// the body condenses between them, then the words come through.
    pub const TIP_GROW: Duration = Duration::from_millis(650);
    /// ...and the same in reverse, back into the ⓘ, when the pointer leaves: quicker.
    pub const TIP_SHRINK: Duration = Duration::from_millis(420);
    /// How far past full size a puff swells before it settles: ease-out-back's c1.
    pub const TIP_OVERSHOOT: f32 = 1.4;
    /// How far a pressed button sinks, in px: a key going down, not a scale (#55).
    pub const PRESS_DEPTH: f32 = 1.5;
    /// The press going down: a stiff spring with no overshoot, about 70 ms.
    pub const PRESS_DOWN: Duration = Duration::from_millis(90);
    /// The release springing back, passing its rest a hair before it settles.
    pub const PRESS_UP: Duration = Duration::from_millis(220);
    /// The release spring's damping ratio (below 1 overshoots).
    pub const PRESS_UP_DAMPING: f32 = 0.45;
    /// Hold to commit, linear. Mirrors `cloister_app_model::Hold::DURATION`, which drives it.
    #[allow(dead_code)]
    pub const SINK: Duration = Duration::from_millis(2000);
    /// Day to Night (and back at Workday Start), ease-out.
    pub const SETTLE: Duration = Duration::from_millis(600);
}

pub const SERIF: &str = "EB Garamond";
pub const SANS: &str = "Source Sans 3";
pub const MONO: &str = "Source Code Pro";

/// The type scale. Each style sets family, weight, size and line height on an element.
#[derive(Clone, Copy)]
pub enum Type {
    /// EB Garamond 500 52/56.
    Display,
    /// EB Garamond 500 34/38.
    Title,
    /// EB Garamond 400 30/38. The Intent is the only serif input.
    Intent,
    /// EB Garamond 500 32/36: Up next's main line.
    Headline,
    /// Source Sans 3 600 20/28.
    Heading,
    /// Source Sans 3 400 16/24.
    Body,
    /// Source Sans 3 400 14/20: a plan row's label.
    BodySmall,
    /// Source Sans 3 500 13/20.
    Label,
    /// Source Sans 3 400 12/16: a note under a row.
    Caption,
    /// Source Sans 3 500 11/20: a tag's word ("Deep").
    Tag,
    /// Source Sans 3 600 12/16, capitals (the only capitals).
    Eyebrow,
    /// Source Sans 3 600 14/20, capitals with a little air: a Today tile's title.
    TileTitle,
    /// Source Code Pro 500 64/64.
    Timer,
    /// Source Code Pro 500, any size: figures.
    Figure(f32),
}

impl Type {
    pub fn apply<E: Styled>(self, el: E) -> E {
        let (family, weight, size, line) = match self {
            Type::Display => (SERIF, FontWeight::MEDIUM, 52., 56.),
            Type::Title => (SERIF, FontWeight::MEDIUM, 34., 38.),
            Type::Intent => (SERIF, FontWeight::NORMAL, 30., 38.),
            Type::Headline => (SERIF, FontWeight::MEDIUM, 32., 36.),
            Type::Heading => (SANS, FontWeight::SEMIBOLD, 20., 28.),
            Type::Body => (SANS, FontWeight::NORMAL, 16., 24.),
            Type::BodySmall => (SANS, FontWeight::NORMAL, 14., 20.),
            Type::Label => (SANS, FontWeight::MEDIUM, 13., 20.),
            Type::Caption => (SANS, FontWeight::NORMAL, 12., 16.),
            Type::Tag => (SANS, FontWeight::MEDIUM, 11., 20.),
            Type::Eyebrow => (SANS, FontWeight::SEMIBOLD, 12., 16.),
            Type::TileTitle => (SANS, FontWeight::SEMIBOLD, 14., 20.),
            Type::Timer => (MONO, FontWeight::MEDIUM, 64., 64.),
            Type::Figure(size) => (MONO, FontWeight::MEDIUM, size, size * 1.25),
        };
        el.font_family(family)
            .font_weight(weight)
            .text_size(px(size))
            .line_height(px(line))
    }
}

/// Load the bundled fonts (OFL; licences next to them in `assets/fonts`).
pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/EBGaramond-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/EBGaramond-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceSans3-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceSans3-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceSans3-Semibold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceCodePro-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceCodePro-Medium.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("cloister-app: loading fonts failed: {e}");
    }
}

/// Install the Day palette and align gpui-kit's own theme (used by the text input) with it.
pub fn install(cx: &mut App) {
    use_palette(cx, Palette::day());
}

/// Make `palette` the one every screen draws with, and redraw.
///
/// gpui-kit's theme is edited through `Theme::update`, which keeps its colours and its
/// component tokens (what a sidebar, a tab or a primary button actually paints with) in step.
pub fn use_palette(cx: &mut App, palette: Palette) {
    cx.set_global(palette);
    KitTheme::update(cx, |kit| {
        kit.font_family = SANS.into();
        kit.font_size = px(16.);
        kit.mono_font_family = MONO.into();
        kit.radius = radius::CONTROL;
        kit.radius_lg = radius::CARD;
        kit.shadow = false;
        kit.background = palette.ground;
        kit.foreground = palette.ink;
        kit.muted_foreground = palette.ink_3;
        kit.border = palette.line;
        kit.input = palette.ink;
        kit.ring = depth(3);
        kit.caret = palette.ink;
        kit.selection = depth(1);
        // gpui-kit's components: primary is the commit colour, links are plain ink, underlined.
        kit.primary = depth(4);
        kit.primary_hover = depth(5);
        kit.primary_active = depth(5);
        kit.primary_foreground = palette.on_deep;
        kit.link = palette.ink;
        kit.link_hover = palette.ink_2;
        kit.link_active = palette.ink_2;
        // The sidebar (#47): sunk, with no line of its own; the selected screen sits on the
        // surface tone in ink, the others are ink_2.
        kit.sidebar = palette.side.ground;
        kit.sidebar_foreground = palette.side.ink_2;
        kit.sidebar_border = palette.side.ground;
        kit.sidebar_accent = palette.side.selected;
        kit.sidebar_accent_foreground = palette.side.ink;
        kit.sidebar_primary = palette.side.gold;
        kit.sidebar_primary_foreground = palette.side.ground;
        // Tabs (Settings): ink_2, the selected and a hovered one ink. The underline under the
        // selected tab is the theme's primary.
        kit.tab_foreground = palette.ink_2;
        kit.tab_active_foreground = palette.ink;
        kit.tab_bar = palette.ground;
        kit.tab_active = palette.ground;
    });
}

/// Settle from the palette now showing into Day or Night over [`motion::SETTLE`], ease-out.
/// Hold the returned task: dropping it stops the settle where it is.
pub fn settle(cx: &mut App, night: bool) -> Task<()> {
    let from = cx.palette();
    let to = if night {
        Palette::night()
    } else {
        Palette::day()
    };
    let start = std::time::Instant::now();
    let ease = ease_out_quint();
    cx.spawn(async move |cx| loop {
        let t = (start.elapsed().as_secs_f32() / motion::SETTLE.as_secs_f32()).min(1.0);
        let palette = Palette::mix(&from, &to, ease(t));
        cx.update(|cx| use_palette(cx, palette));
        if t >= 1.0 {
            break;
        }
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
    })
}

pub trait PaletteExt {
    fn palette(&self) -> Palette;
}

impl PaletteExt for App {
    fn palette(&self) -> Palette {
        *self.global::<Palette>()
    }
}
