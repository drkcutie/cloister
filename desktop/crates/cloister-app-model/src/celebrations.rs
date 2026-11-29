//! Celebrations (ADR 0006): which one, if any, should play now. Four moments earn one: a
//! Deep Session ended (its new piece settles into the Garden), Shutdown complete (the lamps
//! light and the Cat settles), the Weekly Review (a look over the week's new pieces) and a
//! Milestone reached. Each plays at most once on each Device, never while a Block runs, and one
//! owed by work on another Device plays the next time this one opens.
//!
//! The backend keeps no celebration state: it gives the Garden's pieces and when each was
//! earned. What is owed is decided here from the pieces this Device has not celebrated yet,
//! by id, not by earn time, because a Deep Session recorded offline and synced late earns its
//! pieces at an earlier time than pieces already shown.

use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{DateTime, NaiveDate, Utc};
use cloister_sync::Garden;
use serde::{Deserialize, Serialize};

use crate::garden::{label, listed, piece_kind};

/// The four celebrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CelebrationKind {
    DeepSessionEnded,
    ShutdownComplete,
    WeeklyReview,
    MilestoneReached,
}

/// A piece a celebration reveals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevealedPiece {
    pub id: String,
    /// The art key (`piece_kind`).
    pub kind: String,
    /// "Climbing rose", "A Streak of 7".
    pub label: String,
}

/// A celebration to play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Celebration {
    pub kind: CelebrationKind,
    /// The pieces it reveals, in the order they were earned.
    pub pieces: Vec<RevealedPiece>,
    /// Shutdown complete: the ritual's date. Weekly Review: the Monday of its week.
    pub day: Option<NaiveDate>,
    /// Full motion, or a simple fade (the system's reduce-motion setting).
    pub motion: Motion,
    /// "A herb bed settles into your Garden."
    pub headline: String,
    /// The warm line under it: "Good, deep work."
    pub words: String,
    /// What a screen reader announces when it starts.
    pub announcement: String,
}

fn labels(pieces: &[RevealedPiece]) -> impl Iterator<Item = &str> {
    pieces.iter().map(|p| p.label.as_str())
}

fn capitalised(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The headline, the warm line and the screen-reader announcement.
fn words(
    kind: CelebrationKind,
    pieces: &[RevealedPiece],
    garden: &Garden,
) -> (String, String, String) {
    let cat = garden.cat.name.as_deref();
    let count = pieces.len();
    match kind {
        CelebrationKind::DeepSessionEnded => (
            if count == 1 {
                format!(
                    "{} settles into your Garden.",
                    capitalised(&listed(labels(pieces)))
                )
            } else {
                format!("{count} new pieces settle into your Garden.")
            },
            "Good, deep work.".into(),
            format!(
                "Deep Session ended. {} {} added to your Garden.",
                capitalised(&listed(labels(pieces))),
                if count == 1 { "was" } else { "were" }
            ),
        ),
        CelebrationKind::MilestoneReached => (
            format!("{}.", capitalised(&listed(labels(pieces)))),
            "A rare piece joins your Garden, and it stays for good.".into(),
            format!(
                "Milestone reached: {}. A rare piece was added to your Garden.",
                listed(labels(pieces))
            ),
        ),
        CelebrationKind::ShutdownComplete => (
            "Shutdown complete. The lamps are lit.".into(),
            format!(
                "{} settles in for the night. Well done today.",
                cat.unwrap_or("Your Cat")
            ),
            format!(
                "Shutdown complete. The lamps in your Garden are lit and {} settles in.",
                cat.unwrap_or("your Cat")
            ),
        ),
        CelebrationKind::WeeklyReview => (
            if count == 1 {
                "Your Garden grew by 1 piece this week.".into()
            } else {
                format!("Your Garden grew by {count} pieces this week.")
            },
            "A week of deep work, and every piece of it stays.".into(),
            format!(
                "Weekly Review. This week your Garden gained {}.",
                listed(labels(pieces))
            ),
        ),
    }
}

/// How a celebration moves: in full, or as a simple fade when the system asks for reduced
/// motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Motion {
    #[default]
    Full,
    Fade,
}

/// What is on screen now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    /// A Block is running: nothing celebrates.
    pub block_running: bool,
    /// A Deep Session waits for its Depth Rating: its celebration comes after.
    pub rating_pending: bool,
    /// The ritual of this local date was just completed ("Shutdown complete"), on this
    /// Device or another.
    pub ritual_completed: Option<NaiveDate>,
    /// The Weekly Review of the week starting this Monday is open.
    pub weekly_review: Option<NaiveDate>,
    /// The system asks for reduced motion: celebrations become simple fades.
    pub reduce_motion: bool,
}

impl Moment {
    /// The moment at `now` as this Device's `state` has it, for a screen that shows no running
    /// Block itself (the ritual kiosk): a Block runs (as the Today screen shows one, so not the
    /// Quit-Social Block), or the latest Deep Session that ended waits for its Depth Rating.
    pub fn in_state(state: &cloister_core::State, now: DateTime<Utc>) -> Moment {
        let block_running = state
            .blocks
            .iter()
            .any(|b| b.is_active(now) && !b.quit_social);
        let rating_pending = state
            .blocks
            .iter()
            .filter(|b| b.deep && b.ends_at <= now)
            .max_by_key(|b| b.ends_at)
            .is_some_and(|b| b.depth_rating.is_none());
        Moment {
            block_running,
            rating_pending,
            ..Moment::default()
        }
    }
}

/// What this Device has already celebrated, kept in a small JSON file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Celebrated {
    /// Every piece id already shown settling into the Garden (or seen when this Device first
    /// read the Garden).
    #[serde(default)]
    pieces: BTreeSet<String>,
    /// Ritual dates whose "Shutdown complete" has played.
    #[serde(default)]
    shutdowns: BTreeSet<NaiveDate>,
    /// Mondays of the weeks whose Weekly Review has played.
    #[serde(default)]
    weeks: BTreeSet<NaiveDate>,
}

fn reveal(id: &str, garden: &Garden) -> RevealedPiece {
    RevealedPiece {
        id: id.to_string(),
        kind: piece_kind(id).to_string(),
        label: label(id, garden),
    }
}

fn read(path: &std::path::Path) -> Option<Celebrated> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| serde_json::from_str(&text).unwrap_or_default())
}

/// This Device's celebrations.
#[derive(Debug, Clone)]
pub struct Celebrations {
    path: PathBuf,
    /// None until this Device first sees a Garden.
    celebrated: Option<Celebrated>,
}

impl Celebrations {
    /// The record kept at `path` (missing: nothing seen yet on this Device).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        Celebrations {
            celebrated: read(&path),
            path,
        }
    }

    /// `$CLOISTER_CELEBRATED`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        Self::open(
            std::env::var_os("CLOISTER_CELEBRATED")
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::devices::data_dir().join("celebrated.json")),
        )
    }

    /// The celebration owed now, if any, highest first: a Milestone reached, a Deep Session
    /// ended, Shutdown complete, the Weekly Review. The first Garden this Device sees is its
    /// starting point: what grew before is not replayed.
    pub fn owed(&mut self, moment: &Moment, garden: &Garden) -> Option<Celebration> {
        // The main window and the ritual kiosk are separate processes on one Device: what
        // either played since is in the file.
        self.celebrated = read(&self.path).or(self.celebrated.take());
        let Some(celebrated) = &self.celebrated else {
            self.celebrated = Some(Celebrated {
                pieces: garden.pieces.iter().map(|p| p.id.clone()).collect(),
                ..Celebrated::default()
            });
            self.save();
            return None;
        };
        if moment.block_running || moment.rating_pending {
            return None;
        }
        let is_milestone = |id: &str| garden.milestones.iter().any(|m| m.piece == id);
        let (milestones, growth): (Vec<RevealedPiece>, Vec<RevealedPiece>) = garden
            .pieces
            .iter()
            .filter(|p| !celebrated.pieces.contains(&p.id))
            .map(|p| reveal(&p.id, garden))
            .partition(|p| is_milestone(&p.id));
        let motion = if moment.reduce_motion {
            Motion::Fade
        } else {
            Motion::Full
        };
        let celebration = |kind, pieces: Vec<RevealedPiece>, day| {
            let (headline, words, announcement) = words(kind, &pieces, garden);
            Some(Celebration {
                kind,
                pieces,
                day,
                motion,
                headline,
                words,
                announcement,
            })
        };
        // A Milestone outranks a Deep Session ended; the new growth pieces play after it.
        if !milestones.is_empty() {
            return celebration(CelebrationKind::MilestoneReached, milestones, None);
        }
        if !growth.is_empty() {
            return celebration(CelebrationKind::DeepSessionEnded, growth, None);
        }
        if let Some(day) = moment
            .ritual_completed
            .filter(|d| !celebrated.shutdowns.contains(d))
        {
            return celebration(CelebrationKind::ShutdownComplete, vec![], Some(day));
        }
        if let Some(monday) = moment
            .weekly_review
            .filter(|d| !celebrated.weeks.contains(d) && !garden.this_week.is_empty())
        {
            let pieces = garden
                .this_week
                .iter()
                .map(|id| reveal(id, garden))
                .collect();
            return celebration(CelebrationKind::WeeklyReview, pieces, Some(monday));
        }
        None
    }

    /// `celebration` has played (or was dismissed): it never plays again on this Device.
    pub fn played(&mut self, celebration: &Celebration) {
        self.celebrated = read(&self.path).or(self.celebrated.take());
        let celebrated = self.celebrated.get_or_insert_with(Celebrated::default);
        celebrated
            .pieces
            .extend(celebration.pieces.iter().map(|p| p.id.clone()));
        match (celebration.kind, celebration.day) {
            (CelebrationKind::ShutdownComplete, Some(day)) => {
                celebrated.shutdowns.insert(day);
            }
            (CelebrationKind::WeeklyReview, Some(day)) => {
                celebrated.weeks.insert(day);
            }
            _ => {}
        }
        self.save();
    }

    fn save(&self) {
        let Some(celebrated) = &self.celebrated else {
            return;
        };
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string(celebrated).expect("the record serializes");
        let _ = std::fs::write(&self.path, text);
    }
}
