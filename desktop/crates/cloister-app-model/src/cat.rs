//! Your Cat (GLOSSARY "Reward", ADR 0006): the companion who lives in your Garden. It responds
//! to what you did and never to what you didn't: no pose is negative, and after a Fell Off day
//! or a Breach it is simply asleep or away. The backend works out its pose in one derivation
//! (`public.garden` for yours, the cloister view for each Friend's, `fixtures/receipts/poses.json`);
//! some screens have a pose of their own. The skin draws placeholder art from [`CatArt::key`],
//! so the commissioned art can drop in by the same keys.
//!
//! Each Friend appears in the cloister as their Cat ([`cat`]), in the pose the backend worked
//! out. The art is placeholder for now, keyed by pose, so the designed Cat can be dropped in
//! without changing any logic. After a Fell Off day it is simply out of view.

use cloister_sync::{Cat, Device, Pose};

use crate::notice::Notice;

/// The longest name the backend keeps.
pub const CAT_NAME_MAX: usize = 40;

/// Where the Cat is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatScene {
    /// A Deep Session is running.
    DeepSession,
    /// A Block has just ended.
    Ended,
    /// The Garden screen.
    Garden,
    /// The ritual kiosk at "Shutdown complete".
    Kiosk,
}

/// The art to draw, keyed for the placeholder and the commissioned art alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatArt {
    /// Asleep in a corner, breathing slowly.
    AsleepInCorner,
    /// Waking and coming over.
    Waking,
    /// Curling up for the night.
    CurledUp,
    /// Ears up: a Friend rang the Bell.
    Belled,
    Asleep,
    Calm,
    /// Out of view.
    Away,
    Idle,
}

impl CatArt {
    pub fn key(self) -> &'static str {
        match self {
            CatArt::AsleepInCorner => "asleep_in_corner",
            CatArt::Waking => "waking",
            CatArt::CurledUp => "curled_up",
            CatArt::Belled => "belled",
            CatArt::Asleep => "asleep",
            CatArt::Calm => "calm",
            CatArt::Away => "away",
            CatArt::Idle => "idle",
        }
    }

    /// Whether it breathes in a slow loop (sleeping poses).
    pub fn breathing(self) -> bool {
        matches!(
            self,
            CatArt::AsleepInCorner | CatArt::Asleep | CatArt::CurledUp
        )
    }
}

/// The Cat as a screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatView {
    /// Its name, or "Your Cat".
    pub name: String,
    pub art: CatArt,
    /// What a screen reader says: "Pumpkin is asleep in the corner."
    pub description: String,
}

/// The Cat on `scene`, from the backend's `cat`.
pub fn cat_view(scene: CatScene, cat: &Cat) -> CatView {
    let art = match (scene, cat.pose) {
        (CatScene::DeepSession, _) => CatArt::AsleepInCorner,
        (CatScene::Ended, _) => CatArt::Waking,
        (CatScene::Kiosk, _) => CatArt::CurledUp,
        (CatScene::Garden, Pose::Deep) => CatArt::AsleepInCorner,
        (CatScene::Garden, Pose::Belled) => CatArt::Belled,
        (CatScene::Garden, Pose::Asleep) => CatArt::Asleep,
        (CatScene::Garden, Pose::Calm) => CatArt::Calm,
        (CatScene::Garden, Pose::Away) => CatArt::Away,
        (CatScene::Garden, Pose::Idle) => CatArt::Idle,
    };
    posed_cat_view(cat, art)
}

/// The Cat in `art`, whatever the screen: a Cat that reacted ([`crate::CatCompanion`]) is
/// described by the pose it is in now.
pub fn posed_cat_view(cat: &Cat, art: CatArt) -> CatView {
    let name = cat.name.clone().unwrap_or_else(|| "Your Cat".to_string());
    let doing = match art {
        CatArt::AsleepInCorner => "is asleep in the corner",
        CatArt::Waking => "wakes and comes over",
        CatArt::CurledUp => "curls up for the night",
        CatArt::Belled => "has its ears up: a Friend rang the Bell",
        CatArt::Asleep => "is asleep",
        CatArt::Calm => "is settled and calm",
        CatArt::Away => "is out exploring",
        CatArt::Idle => "is wandering the Garden",
    };
    CatView {
        description: format!("{name} {doing}."),
        name,
        art,
    }
}

/// The account the Cat's name is kept in (the signed-in [`Device`]; a fake in tests).
/// `Ok(Some(code))` is a refusal; `Err` means the backend couldn't be reached.
pub trait CatAccount {
    fn set_cat_name(&self, name: Option<&str>) -> Result<Option<String>, String>;
}

impl CatAccount for Device {
    fn set_cat_name(&self, name: Option<&str>) -> Result<Option<String>, String> {
        match Device::set_cat_name(self, name) {
            Ok(cloister_sync::CommandOutcome::Accepted) => Ok(None),
            Ok(cloister_sync::CommandOutcome::Rejected { reason }) => Ok(Some(reason)),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Naming the Cat, in onboarding (a step you can skip) and on the Cat & Garden page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatNameForm {
    /// What is typed.
    pub name: String,
    opened: String,
}

impl CatNameForm {
    pub fn open(cat: &Cat) -> Self {
        let name = cat.name.clone().unwrap_or_default();
        CatNameForm {
            opened: name.clone(),
            name,
        }
    }

    pub fn is_changed(&self) -> bool {
        self.name.trim() != self.opened.trim()
    }

    /// Send the name (blank clears it). Returns what was recorded, or what is so.
    pub fn save(&mut self, account: &impl CatAccount) -> Notice {
        let name = self.name.trim().to_string();
        let too_long = || Notice::what_is_so("A Cat's name is at most 40 characters.");
        if name.chars().count() > CAT_NAME_MAX {
            return too_long();
        }
        let sent = (!name.is_empty()).then_some(name.as_str());
        match account.set_cat_name(sent) {
            Ok(None) => {
                self.opened = name.clone();
                self.name = name.clone();
                Notice::recorded(match sent {
                    Some(name) => format!("Your Cat is called {name}."),
                    None => "Your Cat has no name for now.".into(),
                })
            }
            Ok(Some(code)) if code == "invalid_cat_name" => too_long(),
            Ok(Some(code)) => Notice::refused(&code, &cloister_core::Details::default()),
            Err(_) => {
                Notice::what_is_so("The backend can't be reached. Your Cat's name stays as it was.")
            }
        }
    }
}

/// A Friend's Cat as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatRow {
    pub pose: Pose,
    /// The art's key: `cat-deep`, `cat-belled`, `cat-asleep`, `cat-calm`, `cat-away`, `cat-idle`.
    pub art: &'static str,
    /// "Ada's Cat: in a Deep Session"
    pub caption: String,
}

/// What a pose says, in a few words. `Deep` says nothing more about the session.
pub fn pose_words(pose: Pose) -> &'static str {
    match pose {
        Pose::Deep => "in a Deep Session",
        Pose::Belled => "ears up, someone rang the Bell",
        Pose::Asleep => "asleep",
        Pose::Calm => "calm, the day is closed",
        Pose::Away => "out of view",
        Pose::Idle => "around",
    }
}

pub fn cat(name: &str, pose: Pose) -> CatRow {
    named_cat(name, None, pose)
}

/// `name`'s Cat, called `cat_name` once they named it: "Ada's Cat, Pumpkin: asleep".
pub fn named_cat(name: &str, cat_name: Option<&str>, pose: Pose) -> CatRow {
    let whose = match cat_name {
        Some(cat_name) => format!("{name}'s Cat, {cat_name}"),
        None => format!("{name}'s Cat"),
    };
    CatRow {
        pose,
        art: match pose {
            Pose::Deep => "cat-deep",
            Pose::Belled => "cat-belled",
            Pose::Asleep => "cat-asleep",
            Pose::Calm => "cat-calm",
            Pose::Away => "cat-away",
            Pose::Idle => "cat-idle",
        },
        caption: format!("{whose}: {}", pose_words(pose)),
    }
}
