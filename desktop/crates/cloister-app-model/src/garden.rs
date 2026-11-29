//! The Garden screen: every piece it has grown in the order each was earned,
//! with its Milestones and what grew this week. The backend works the Garden out (ADR 0004,
//! ADR 0006); this turns it into what the screen shows. The skin draws each piece's art from
//! its kind ([`piece_kind`]).

use cloister_sync::{Device, Garden};

use crate::cat::{cat_view, CatScene, CatView};
use crate::format::{day, hours, Zone};
use crate::notice::Notice;

/// Minutes of deep work per growth piece (`fixtures/garden`).
const PIECE_MINUTES: u32 = 60;

/// The account the screen reads (the signed-in [`Device`]; a fake in tests). `Err` means the
/// backend couldn't be reached.
pub trait GardenAccount {
    fn garden(&self) -> Result<Garden, String>;
}

impl GardenAccount for Device {
    fn garden(&self) -> Result<Garden, String> {
        Device::garden(self).map_err(|e| e.to_string())
    }
}

/// The art key of piece `id`: its kind, without the lap (`flagstone_2` is a `flagstone`, every
/// Milestone piece a `milestone`).
pub fn piece_kind(id: &str) -> &str {
    match id.rsplit_once('_') {
        Some((kind, lap)) if !lap.is_empty() && lap.bytes().all(|b| b.is_ascii_digit()) => kind,
        _ => id,
    }
}

/// One piece as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceTile {
    pub id: String,
    /// The art key ([`piece_kind`]).
    pub kind: String,
    /// "Climbing rose", "A Streak of 7".
    pub label: String,
    /// "Mon 12 Jan": the day it was earned.
    pub earned: String,
    pub milestone: bool,
    /// Earned this week (the Weekly Review's growth).
    pub new_this_week: bool,
}

/// What the Garden screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GardenPage {
    /// In the order they were earned.
    pub pieces: Vec<PieceTile>,
    /// "5 pieces from 8h 20m of deep work."
    pub summary: String,
    /// "40m of deep work to the next piece."
    pub next_piece: String,
    /// "3 pieces this week.", or None when nothing has grown this week.
    pub this_week: Option<String>,
    /// "A Streak of 7, reached Tue 13 Jan."
    pub milestones: Vec<String>,
    /// Your Cat, living in the Garden, in the pose the backend worked out.
    pub cat: CatView,
}

/// The Garden screen's state: the backend's last Garden and the last notice.
#[derive(Debug, Clone, Default)]
pub struct GardenScreen {
    garden: Garden,
    pub notice: Option<Notice>,
}

pub(crate) fn label(id: &str, garden: &Garden) -> String {
    if let Some(m) = garden.milestones.iter().find(|m| m.piece == id) {
        return format!("A Streak of {}", m.streak);
    }
    let words = piece_kind(id).replace('_', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// "a herb bed", "an olive tree", "a Streak of 7".
fn with_article(label: &str) -> String {
    let mut chars = label.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if label.starts_with("A Streak") {
        return format!("a{}", &label[1..]);
    }
    let lower: String = first.to_lowercase().chain(chars).collect();
    let article = if "aeiou".contains(first.to_ascii_lowercase()) {
        "an"
    } else {
        "a"
    };
    format!("{article} {lower}")
}

/// "a flagstone", "a flagstone and a herb bed", "a flagstone, a bench and a herb bed": the
/// labels of `pieces` in a sentence.
pub(crate) fn listed<'a>(pieces: impl IntoIterator<Item = &'a str>) -> String {
    let names: Vec<String> = pieces.into_iter().map(with_article).collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 piece".into()
    } else {
        format!("{n} pieces")
    }
}

/// What the Weekly Review shows of the Garden's growth this week (the Garden's `this_week`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekGrowth {
    /// "Your Garden grew by 2 pieces this week." (as on Android)
    pub line: String,
    /// The pieces earned this week, in the order they were earned.
    pub pieces: Vec<PieceTile>,
}

/// The Garden's growth this week, for the Weekly Review (story 23).
pub fn week_growth(g: &Garden, zone: &Zone) -> WeekGrowth {
    let pieces: Vec<PieceTile> = page_of(g, zone)
        .pieces
        .into_iter()
        .filter(|p| p.new_this_week)
        .collect();
    let line = if pieces.is_empty() {
        "No new pieces this week. Every Deep Hour adds one, and none are ever taken out."
            .to_string()
    } else {
        format!("Your Garden grew by {} this week.", count(pieces.len()))
    };
    WeekGrowth { line, pieces }
}

impl GardenScreen {
    /// Re-read the Garden from the backend. Offline, the last one read stays.
    pub fn refresh(&mut self, account: &impl GardenAccount) {
        match account.garden() {
            Ok(garden) => {
                self.garden = garden;
                self.notice = None;
            }
            Err(_) => {
                self.notice = Some(Notice::what_is_so(
                    "Offline, still enforcing. Your Garden shows what it held when last online.",
                ))
            }
        }
    }

    /// The Garden as last read from the backend.
    pub fn garden(&self) -> &Garden {
        &self.garden
    }

    pub fn page(&self, zone: &Zone) -> GardenPage {
        page_of(&self.garden, zone)
    }
}

/// What a Garden screen shows of `g`: yours, or a Friend's they share.
pub(crate) fn page_of(g: &Garden, zone: &Zone) -> GardenPage {
    let pieces: Vec<PieceTile> = g
        .pieces
        .iter()
        .map(|p| PieceTile {
            id: p.id.clone(),
            kind: piece_kind(&p.id).to_string(),
            label: label(&p.id, g),
            earned: day(p.earned_at, zone),
            milestone: g.milestones.iter().any(|m| m.piece == p.id),
            new_this_week: g.this_week.contains(&p.id),
        })
        .collect();
    let deep = chrono::Duration::minutes(g.deep_minutes.into());
    let to_next = PIECE_MINUTES - g.deep_minutes % PIECE_MINUTES;
    GardenPage {
        cat: cat_view(CatScene::Garden, &g.cat),
        summary: if pieces.is_empty() {
            "Your Garden grows a piece with every Deep Hour, and never loses one.".into()
        } else {
            format!("{} from {} of deep work.", count(pieces.len()), hours(deep))
        },
        next_piece: format!(
            "{} of deep work to the next piece.",
            hours(chrono::Duration::minutes(to_next.into()))
        ),
        this_week: (!g.this_week.is_empty())
            .then(|| format!("{} this week.", count(g.this_week.len()))),
        milestones: g
            .milestones
            .iter()
            .map(|m| {
                let date = m.date.format("%a %-d %b");
                format!("A Streak of {}, reached {date}.", m.streak)
            })
            .collect(),
        pieces,
    }
}
