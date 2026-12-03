//! Today's motion, "Arrive & change" (doc 59, R6 Q4): Today moves when something arrives or
//! changes, once, and then is still. Only the Dachshund moves all the time.
//!
//! [`TodayMotion`] watches the pages Today draws and says what is changing and how far along it
//! is: a figure counting up to its new value then flashing brass. Under the system's
//! reduce-motion setting nothing changes in motion: everything is simply there.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::{GraphPeriod, LooseEndRow, TodayPage};

/// The figures on Today that count up when they change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Figure {
    /// "Deep Hours today": the Deep Hours tile's big figure.
    DeepHours,
    /// The graph's total for a period.
    Graph(GraphPeriod),
    /// The Streak's figure.
    Streak,
}

/// A figure as it is drawn now: its text, and how much brass is in it (0 is plain ink, 1 is
/// brass).
#[derive(Debug, Clone, PartialEq)]
pub struct FigureFrame {
    pub text: String,
    pub brass: f32,
}

/// A Loose End as the tile draws it: an open one, or one let go folding away where it was.
#[derive(Debug, Clone, PartialEq)]
pub struct LooseEndLine {
    pub row: LooseEndRow,
    /// Set while it folds away.
    pub fold: Option<Fold>,
}

/// How far a let-go Loose End has folded: it fades first, then its row closes up. Both run
/// from 1 (as it was) to 0 (gone).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fold {
    pub opacity: f32,
    /// Its row's height, as a part of its full height.
    pub height: f32,
}

/// What Today's motion remembers between the pages it is shown.
#[derive(Debug, Default)]
pub struct TodayMotion {
    /// The figures as last seen; None before the first page.
    figures: Option<HashMap<Figure, String>>,
    counts: HashMap<Figure, Count>,
    /// The open Loose Ends as last seen.
    loose_ends: Vec<LooseEndRow>,
    /// Let go ones folding away, with where they were in the list.
    folds: Vec<Folding>,
    /// Where the now tick was last seen, on the day line from 0 to 1.
    now_at: Option<f32>,
    /// The now tick gliding from where it was.
    glide: Option<Glide>,
    /// Whether today had met the Daily Target, as last seen.
    met: Option<bool>,
    /// When today met the Daily Target while Today was open: the bar lights up (#69).
    ignited: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
struct Glide {
    from: f32,
    since: Instant,
}

#[derive(Debug, Clone)]
struct Folding {
    row: LooseEndRow,
    at: usize,
    since: Instant,
}

/// A figure counting from one value to another, since a moment.
#[derive(Debug, Clone)]
struct Count {
    from: String,
    since: Instant,
}

impl TodayMotion {
    /// A changed figure counts to its new value, ease-out.
    pub const COUNT: Duration = Duration::from_millis(650);
    /// Then it flashes brass and fades back to ink.
    pub const FLASH: Duration = Duration::from_millis(700);
    /// A let-go Loose End fades over this...
    const FOLD_FADE: Duration = Duration::from_millis(250);
    /// ...and its row closes up over this, after [`Self::FOLD_CLOSE_AFTER`].
    const FOLD_CLOSE: Duration = Duration::from_millis(300);
    const FOLD_CLOSE_AFTER: Duration = Duration::from_millis(150);
    /// A let-go Loose End folding away, from start to gone.
    pub const FOLD: Duration = Duration::from_millis(450);
    /// The now tick gliding to where it is, ease-out.
    pub const GLIDE: Duration = Duration::from_millis(900);
    /// The least move of the now tick that glides, as a part of the day (about a minute of
    /// an eight-hour day): it creeps every second, which is too small to see and would never
    /// stop.
    const GLIDE_AT_LEAST: f32 = 0.002;
    /// The Daily Target met: the light runs down the bar, it flares, embers rise and the
    /// Dachshund hops (its clip is 2.5 s), from start to still.
    pub const IGNITION: Duration = Duration::from_millis(2600);

    /// Today draws `page` at `now`. What changed since the last page starts moving, unless
    /// motion is reduced. The first page only arrives.
    pub fn see(&mut self, page: &TodayPage, now: Instant, reduce_motion: bool) {
        let figures = figures(page);
        if let Some(seen) = &self.figures {
            for (figure, value) in &figures {
                match seen.get(figure) {
                    Some(was) if was != value && !reduce_motion => {
                        self.counts.insert(
                            *figure,
                            Count {
                                from: was.clone(),
                                since: now,
                            },
                        );
                    }
                    _ => {}
                }
            }
        }
        let first = self.figures.is_none();
        self.figures = Some(figures);
        self.counts
            .retain(|_, c| !reduce_motion && now < c.since + Self::COUNT + Self::FLASH);

        let open = &page.loose_ends.items;
        if !first && !reduce_motion {
            for (at, row) in self.loose_ends.iter().enumerate() {
                if !open.iter().any(|o| o.id == row.id) {
                    self.folds.push(Folding {
                        row: row.clone(),
                        at,
                        since: now,
                    });
                }
            }
        }
        self.loose_ends = open.clone();

        let now_at = page.plan.now_at;
        if let (Some(was), Some(is)) = (self.now_at, now_at) {
            let gliding = self.glide.is_some_and(|g| now < g.since + Self::GLIDE);
            if !gliding && !reduce_motion && (is - was).abs() >= Self::GLIDE_AT_LEAST {
                self.glide = Some(Glide {
                    from: was,
                    since: now,
                });
            }
        }
        if now_at.is_none() || reduce_motion {
            self.glide = None;
        }
        self.glide = self.glide.filter(|g| now < g.since + Self::GLIDE);
        self.now_at = now_at;
        self.folds.retain(|f| {
            !reduce_motion && now < f.since + Self::FOLD && !open.iter().any(|o| o.id == f.row.id)
        });

        let met = page.graph.today.met;
        if self.met == Some(false) && met && !reduce_motion {
            self.ignited = Some(now);
        }
        if !met || reduce_motion {
            self.ignited = None;
        }
        self.ignited = self.ignited.filter(|i| now < *i + Self::IGNITION);
        self.met = Some(met);
    }

    /// How long ago today met the Daily Target, while its moment is still playing at `now`.
    pub fn ignition(&self, now: Instant) -> Option<Duration> {
        self.ignited
            .filter(|i| now < *i + Self::IGNITION)
            .map(|i| now.saturating_duration_since(i))
    }

    /// Where the now tick is drawn at `now`, when it is on the day line at `at`.
    pub fn now_at(&self, at: Option<f32>, now: Instant) -> Option<f32> {
        let at = at?;
        let Some(glide) = self.glide else {
            return Some(at);
        };
        let t = ease_out_quart(fraction(
            now.saturating_duration_since(glide.since),
            Self::GLIDE,
        ));
        Some(glide.from + (at - glide.from) * t)
    }

    /// The open Loose Ends, `open`, with those let go folding away where they were, at `now`.
    pub fn loose_ends(&self, open: &[LooseEndRow], now: Instant) -> Vec<LooseEndLine> {
        let mut lines: Vec<LooseEndLine> = open
            .iter()
            .map(|row| LooseEndLine {
                row: row.clone(),
                fold: None,
            })
            .collect();
        let mut folds: Vec<&Folding> = self.folds.iter().collect();
        folds.sort_by_key(|f| f.at);
        for f in folds {
            let elapsed = now.saturating_duration_since(f.since);
            if elapsed >= Self::FOLD {
                continue;
            }
            let fade = ease_out_quart(fraction(elapsed, Self::FOLD_FADE));
            let close = ease_out_quart(fraction(
                elapsed.saturating_sub(Self::FOLD_CLOSE_AFTER),
                Self::FOLD_CLOSE,
            ));
            let line = LooseEndLine {
                row: f.row.clone(),
                fold: Some(Fold {
                    opacity: 1. - fade,
                    height: 1. - close,
                }),
            };
            lines.insert(f.at.min(lines.len()), line);
        }
        lines
    }

    /// Whether anything is still moving at `now` (so Today draws again next frame).
    pub fn moving(&self, now: Instant) -> bool {
        self.counts
            .values()
            .any(|c| now < c.since + Self::COUNT + Self::FLASH)
            || self.folds.iter().any(|f| now < f.since + Self::FOLD)
            || self.glide.is_some_and(|g| now < g.since + Self::GLIDE)
            || self.ignition(now).is_some()
    }

    /// `figure`, whose value is `value`, as it is drawn at `now`.
    pub fn figure(&self, figure: Figure, value: &str, now: Instant) -> FigureFrame {
        let still = FigureFrame {
            text: value.to_string(),
            brass: 0.,
        };
        let Some(count) = self.counts.get(&figure) else {
            return still;
        };
        let elapsed = now.saturating_duration_since(count.since);
        if elapsed < Self::COUNT {
            let t = ease_out_quart(fraction(elapsed, Self::COUNT));
            return FigureFrame {
                text: between(&count.from, value, t),
                brass: 0.,
            };
        }
        let flash = fraction(elapsed - Self::COUNT, Self::FLASH);
        FigureFrame {
            text: value.to_string(),
            brass: 1. - ease_out_quart(flash),
        }
    }
}

fn figures(page: &TodayPage) -> HashMap<Figure, String> {
    let mut out = HashMap::new();
    out.insert(Figure::DeepHours, page.deep_hours.figure.clone());
    for period in GraphPeriod::ALL {
        if let Some(view) = page.graph.view(period) {
            out.insert(Figure::Graph(period), view.figure.clone());
        }
    }
    if let Some(streak) = &page.graph.streak {
        out.insert(Figure::Streak, streak.figure.clone());
    }
    out
}

/// A figure part of the way, `t`, from `from` to `to`, written as they are: to one decimal
/// place with no ".0" when either has one, else whole. Words that aren't numbers don't count.
fn between(from: &str, to: &str, t: f32) -> String {
    let (Ok(a), Ok(b)) = (from.parse::<f64>(), to.parse::<f64>()) else {
        return to.to_string();
    };
    let v = a + (b - a) * f64::from(t);
    if from.contains('.') || to.contains('.') {
        let text = format!("{v:.1}");
        text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
    } else {
        format!("{}", v.round())
    }
}

/// How far `elapsed` is through `of`, 0 to 1.
fn fraction(elapsed: Duration, of: Duration) -> f32 {
    if of.is_zero() {
        return 1.;
    }
    (elapsed.as_secs_f32() / of.as_secs_f32()).clamp(0., 1.)
}

fn ease_out_quart(t: f32) -> f32 {
    1. - (1. - t).powi(4)
}

/// Today arriving: what rises, draws or fills in, and when. Each plays once, from the moment
/// Today is shown; under reduce-motion Today draws none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrive {
    /// A tile (the header first, then the tiles in reading order) rising a few px as it fades
    /// in, one after another.
    Tile(usize),
    /// A Slot on the day line drawing from its start to its end, left to right.
    Segment(usize),
    /// One of the graph's squares filling in, in reading order, once its tile has risen.
    Square(usize),
}

impl Arrive {
    /// When it starts, after Today is shown, and how long it takes.
    fn timing(self) -> (Duration, Duration) {
        let ms = Duration::from_millis;
        let n = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        match self {
            Arrive::Tile(i) => (ms(55) * n(i), ms(340)),
            Arrive::Segment(k) => (ms(150) + ms(60) * n(k), ms(500)),
            Arrive::Square(k) => (ms(380) + ms(15) * n(k), ms(300)),
        }
    }

    /// From Today being shown to its end.
    pub fn total(self) -> Duration {
        let (delay, length) = self.timing();
        delay + length
    }

    /// How far along it is, 0 to 1, ease-out, `elapsed` after Today was shown.
    pub fn progress(self, elapsed: Duration) -> f32 {
        let (delay, length) = self.timing();
        ease_out_quart(fraction(elapsed.saturating_sub(delay), length))
    }
}
