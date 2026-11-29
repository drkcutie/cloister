//! Sound for celebrations (ADR 0006): each of the four celebrations has its own sound, keyed by
//! [`Sound::id`] so the designed set (#25) drops in by the same keys. Sound is on by default,
//! one switch on the Cat & Garden page turns it off, and the setting is kept per Device. Nothing
//! sounds while a Block is running.
//!
//! The model decides whether and what to play; the audio itself sits behind [`SoundOutput`]
//! (the skin's adapter plays through the system's default output, so it follows the system
//! volume and mute; tests use a fake and never play sound).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::celebrations::{Celebration, CelebrationKind, Moment};

/// A sound of Cloister's own set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    /// A Deep Session ended: its new piece, a stone settling into the Garden.
    StoneSettles,
    /// "Shutdown complete": a soft bell as the lamps light.
    ShutdownBell,
    /// The Weekly Review: a slow look over the week's new pieces.
    LookBack,
    /// A Milestone reached: a larger, rarer chime.
    MilestoneChime,
}

impl Sound {
    pub const ALL: [Sound; 4] = [
        Sound::StoneSettles,
        Sound::ShutdownBell,
        Sound::LookBack,
        Sound::MilestoneChime,
    ];

    /// The key its file is found by, for the placeholders and the designed set alike.
    pub fn id(self) -> &'static str {
        match self {
            Sound::StoneSettles => "stone_settles",
            Sound::ShutdownBell => "shutdown_bell",
            Sound::LookBack => "look_back",
            Sound::MilestoneChime => "milestone_chime",
        }
    }

    /// The sound `kind` of celebration plays.
    pub fn of(kind: CelebrationKind) -> Sound {
        match kind {
            CelebrationKind::DeepSessionEnded => Sound::StoneSettles,
            CelebrationKind::ShutdownComplete => Sound::ShutdownBell,
            CelebrationKind::WeeklyReview => Sound::LookBack,
            CelebrationKind::MilestoneReached => Sound::MilestoneChime,
        }
    }
}

/// Plays a sound (the skin's audio adapter; a fake in tests).
pub trait SoundOutput {
    fn play(&self, sound: Sound);
}

/// This Device's sound setting, kept in a small JSON file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Setting {
    #[serde(default = "on")]
    on: bool,
}

fn on() -> bool {
    true
}

/// Whether Cloister sounds on this Device, and what each celebration plays.
#[derive(Debug, Clone)]
pub struct Sounds {
    path: PathBuf,
    on: bool,
}

impl Sounds {
    /// The setting kept at `path` (missing or unreadable: on, the default).
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let on = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Setting>(&text).ok())
            .is_none_or(|s| s.on);
        Sounds { path, on }
    }

    /// `$CLOISTER_SOUND_SETTING`, else a file in the user's data directory.
    pub fn from_env() -> Self {
        Self::open(
            std::env::var_os("CLOISTER_SOUND_SETTING")
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::devices::data_dir().join("sound.json")),
        )
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// The switch on the Cat & Garden page: applies at once, on this Device only.
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string(&Setting { on }).expect("the setting serializes");
        let _ = std::fs::write(&self.path, text);
    }

    /// The sound `celebration` plays now, if any: none with sound off or while a Block runs.
    pub fn sound_for(&self, celebration: &Celebration, moment: &Moment) -> Option<Sound> {
        (self.on && !moment.block_running).then(|| Sound::of(celebration.kind))
    }

    /// Play `celebration`'s sound through `output`, if it sounds now. Returns what played.
    pub fn play(
        &self,
        celebration: &Celebration,
        moment: &Moment,
        output: &impl SoundOutput,
    ) -> Option<Sound> {
        let sound = self.sound_for(celebration, moment)?;
        output.play(sound);
        Some(sound)
    }
}
