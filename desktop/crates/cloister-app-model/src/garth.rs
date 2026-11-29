//! The Garth screen: your courtyard, every piece it has grown in the order each was earned,
//! with its Milestones and what grew this week. The backend works the Garth out (ADR 0004,
//! ADR 0006); this turns it into what the screen shows. The skin draws each piece's art from
//! its kind ([`piece_kind`]).

use cloister_sync::{Device, Garth};

use crate::cat::{cat_view, CatScene, CatView};
use crate::format::{day, hours, Zone};
use crate::notice::Notice;

/// Minutes of deep work per growth piece (`fixtures/garth`).
const PIECE_MINUTES: u32 = 60;

/// The account the screen reads (the signed-in [`Device`]; a fake in tests). `Err` means the
/// backend couldn't be reached.
pub trait GarthAccount {
    fn garth(&self) -> Result<Garth, String>;
}

impl GarthAccount for Device {
    fn garth(&self) -> Result<Garth, String> {
        Device::garth(self).map_err(|e| e.to_string())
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

/// What the Garth screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GarthPage {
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
    /// Your Cat, living in the Garth, in the pose the backend worked out.
    pub cat: CatView,
}

/// The Garth screen's state: the backend's last Garth and the last notice.
#[derive(Debug, Clone, Default)]
pub struct GarthScreen {
    garth: Garth,
    pub notice: Option<Notice>,
}

pub(crate) fn label(id: &str, garth: &Garth) -> String {
    if let Some(m) = garth.milestones.iter().find(|m| m.piece == id) {
        return format!("A Streak of {}", m.streak);
    }
    let words = piece_kind(id).replace('_', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 piece".into()
    } else {
        format!("{n} pieces")
    }
}

impl GarthScreen {
    /// Re-read the Garth from the backend. Offline, the last one read stays.
    pub fn refresh(&mut self, account: &impl GarthAccount) {
        match account.garth() {
            Ok(garth) => {
                self.garth = garth;
                self.notice = None;
            }
            Err(_) => {
                self.notice = Some(Notice::what_is_so(
                    "Offline, still enforcing. Your Garth shows what it held when last online.",
                ))
            }
        }
    }

    /// The Garth as last read from the backend.
    pub fn garth(&self) -> &Garth {
        &self.garth
    }

    pub fn page(&self, zone: &Zone) -> GarthPage {
        let g = &self.garth;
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
        GarthPage {
            cat: cat_view(CatScene::Garth, &g.cat),
            summary: if pieces.is_empty() {
                "Your Garth grows a piece with every Deep Hour, and never loses one.".into()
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
}
