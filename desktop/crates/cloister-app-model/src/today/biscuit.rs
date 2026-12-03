//! Biscuit's tile on Today (#62; doc 59 R7, doc 56's states table): the Dachshund as a body
//! double. It keeps you company at work, with one line in their voice that is rewritten only
//! when their state changes, never on a timer. Never in refusals or enforcement copy (ADR 0007).
//!
//! The Lottie segments don't exist yet, so each state names the closest pose the rig already
//! draws ([`CatArt`]).

use cloister_core::Length;

use crate::cat::CatArt;

/// Their name until you give them one.
pub const DEFAULT_NAME: &str = "Biscuit";

/// Biscuit's state on Today (doc 56's segments).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiscuitMood {
    /// `idle`: awake and breathing, nothing else going on.
    Idle,
    /// `perk`: "Ready when you are", while Begin is hovered.
    Perk,
    /// `missing-you`: after a Fell Off day, until the next Begin.
    MissingYou,
    /// `curled-up`: the Shutdown Ritual is done, through Evening Lockdown.
    CurledUp,
    /// `rest-day`: a Rest Day.
    RestDay,
}

/// Biscuit's tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiscuitTile {
    /// Their name, or "Biscuit" until you name them.
    pub name: String,
    pub mood: BiscuitMood,
    /// The pose that stands in for the mood's segment.
    pub art: CatArt,
    /// One line in their voice.
    pub line: String,
    /// How long they are and what today added, as the backend works it out (ADR 0007):
    /// "33.8 cm long · +1.5 today".
    pub length: String,
    after_shutdown: bool,
    /// What the line is about within the mood (which Slot, say), so a new subject is a change.
    about: Option<String>,
}

impl BiscuitTile {
    /// Biscuit while Begin is (or isn't) hovered: awake, they perk up. Begin isn't offered
    /// after Shutdown Time, so then nothing changes.
    pub fn begin_hovered(&self, hovered: bool) -> BiscuitTile {
        match self.mood {
            BiscuitMood::Idle if hovered && !self.after_shutdown => BiscuitTile {
                mood: BiscuitMood::Perk,
                line: "Ready when you are.".into(),
                ..self.clone()
            },
            _ => self.clone(),
        }
    }
}

/// What Biscuit's state comes from, as Today works it out.
pub(super) struct BiscuitDay {
    /// The name you gave them, if any.
    pub name: Option<String>,
    /// Their length as the Garden last said.
    pub length: Length,
    /// Your latest Receipt is Fell Off and nothing has begun since.
    pub missing_you: bool,
    pub rest_day: bool,
    /// After Shutdown Time (Begin isn't offered).
    pub after_shutdown: bool,
    /// The Shutdown Ritual is done for tonight.
    pub ritual_done: bool,
    /// When the next Workday starts, "9:00 AM", if one is set.
    pub next_start: Option<String>,
    /// Today's next deep Slot that hasn't started.
    pub next_deep: Option<NextDeep>,
}

/// Today's next deep Slot that hasn't started.
pub(super) struct NextDeep {
    pub slot_id: String,
    /// Its label, or "Deep work".
    pub label: String,
}

/// Biscuit on Today.
pub(super) fn biscuit(day: BiscuitDay) -> BiscuitTile {
    let mut about = None;
    let (mood, art, line) = if day.rest_day {
        // Stand-in: no sunbathing pose yet; Asleep (lying long on the bed) is closest.
        (
            BiscuitMood::RestDay,
            CatArt::Asleep,
            "Rest Day. Enjoy it.".to_string(),
        )
    } else if day.after_shutdown && day.ritual_done {
        let line = match day.next_start {
            Some(at) => format!("Night. See you at {at}."),
            None => "Night.".into(),
        };
        (BiscuitMood::CurledUp, CatArt::CurledUp, line)
    } else if day.missing_you {
        // Stand-in: no ears-down pose yet; Calm (settled, eye half shut) is closest.
        (
            BiscuitMood::MissingYou,
            CatArt::Calm,
            "I missed you yesterday. Today's fresh.".to_string(),
        )
    } else {
        let line = match day.next_deep {
            _ if day.after_shutdown => "Time to wind down.".into(),
            Some(next) => {
                about = Some(next.slot_id);
                format!("{} is next.", next.label)
            }
            None => "Ready when you are.".into(),
        };
        (BiscuitMood::Idle, CatArt::Idle, line)
    };
    BiscuitTile {
        name: day.name.unwrap_or_else(|| DEFAULT_NAME.to_string()),
        mood,
        art,
        line,
        length: length_words(day.length),
        after_shutdown: day.after_shutdown,
        about,
    }
}

/// "33.8 cm long · +1.5 today". The length always has its tenth, so the figure doesn't change
/// width as it grows; today's growth drops a ".0" ("+1 today", "+0 today").
fn length_words(length: Length) -> String {
    let cm = |mm: i64| format!("{}.{}", mm / 10, mm % 10);
    let today = cm(length.today_mm);
    let today = today.strip_suffix(".0").unwrap_or(&today);
    format!("{} cm long · +{today} today", cm(length.mm))
}

/// Biscuit's voice on Today: it keeps the line it said until Biscuit's state changes, so it is
/// never rewritten on a timer (doc 59 R7). Keep one for as long as Today is
/// shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BiscuitVoice {
    said: Option<(VoiceState, String)>,
}

/// What a line was said for: any change to it is a change of Biscuit's state.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VoiceState {
    mood: BiscuitMood,
    after_shutdown: bool,
    /// What the line was about within the mood (which Slot, say).
    about: Option<String>,
}

impl BiscuitVoice {
    /// The line to show for `tile`: the one already said, unless the state changed.
    pub fn say(&mut self, tile: &BiscuitTile) -> String {
        let state = VoiceState {
            mood: tile.mood,
            after_shutdown: tile.after_shutdown,
            about: tile.about.clone(),
        };
        match &self.said {
            Some((said_for, line)) if *said_for == state => line.clone(),
            _ => {
                self.said = Some((state, tile.line.clone()));
                tile.line.clone()
            }
        }
    }
}

/// Clicks closer together than this calm Biscuit down.
pub const BISCUIT_CALMS_WITHIN: std::time::Duration = std::time::Duration::from_secs(4);

/// What Biscuit does when clicked: motion only, never a reward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiscuitClick {
    /// A happy wiggle: the first click after a quiet while.
    Wiggle,
    /// A tail wag: clicked again soon after.
    TailWag,
    /// An ear flick: the calmest, for every click after that while they keep coming.
    EarFlick,
}

/// Biscuit answering clicks on their tile. Gives nothing: no Deep Hours, no length, no Garden
/// piece, and nothing is sent anywhere.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BiscuitClicks {
    /// The last click, and how many came close together up to it.
    last: Option<(std::time::Instant, u32)>,
}

impl BiscuitClicks {
    /// A click at `now`: how Biscuit reacts, or None under reduce-motion (a still pose).
    pub fn click(&mut self, now: std::time::Instant, reduce_motion: bool) -> Option<BiscuitClick> {
        let run = match self.last {
            Some((at, run)) if now.saturating_duration_since(at) < BISCUIT_CALMS_WITHIN => run + 1,
            _ => 0,
        };
        self.last = Some((now, run));
        if reduce_motion {
            return None;
        }
        Some(match run {
            0 => BiscuitClick::Wiggle,
            1 => BiscuitClick::TailWag,
            _ => BiscuitClick::EarFlick,
        })
    }
}
